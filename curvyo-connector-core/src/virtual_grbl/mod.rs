//! A GRBL 1.1 controller in pure Rust (`specs/0161-cnc-output` criteria 15 to 18, `adrs.md`
//! CN5): it takes the bytes a sender writes and the time the caller lets pass, and returns what
//! GRBL would print. A 128-byte character-counting receive buffer, a 15-block planner, `ok` and
//! `error:<n>`, status reports, feed hold, resume, soft reset, `$` settings, homing, alarms, the
//! `M0` pause, the probe, the coordinate offsets (criterion 78) and the moves it ran with their
//! times. No I/O and no clock of its own: it builds for wasm32.

mod arc;
pub mod codes;
mod coords;
mod execute;
mod parse;
mod planner;
mod probe;
mod realtime;
mod run;
mod settings;
mod status;
mod system;

use std::collections::VecDeque;

pub use arc::arc_segments;
pub use coords::{Coords, SYSTEMS};
pub use parse::{Action, Modal, Motion, Spindle, parse_line};
pub use planner::{Block, PlanTime, Seconds, block, durations, junction_max_sq, plan_time};
pub use probe::{ProbeEnd, ProbeKind, Scene, probe};
pub use settings::GrblSettings;

use crate::gcode_line::MAX_LINE;

/// GRBL's receive buffer in bytes.
pub const RX_SIZE: usize = 128;
/// The blocks GRBL's planner holds (`[OPT:V,15,128]`).
pub const PLANNER_BLOCKS: usize = 15;
/// The version the banner names.
pub const VERSION: &str = "1.1h";
/// How long the virtual homing cycle takes.
pub const HOMING_SECONDS: f64 = 1.0;

/// What runs now.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Running {
    from: [f64; 3],
    block: Block,
    jog: bool,
    duration: f64,
    elapsed: f64,
    exit_sq: f64,
}

/// One move the virtual GRBL finished (criterion 17).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Executed {
    /// Where it ended (machine mm).
    pub target: [f64; 3],
    /// Whether the spindle turned while it ran.
    pub spindle_on: bool,
    /// When it ended, on the machine's run clock.
    pub at: Seconds,
}

/// The virtual GRBL 1.1.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // GRBL's own independent flags (lock, alarm, pause, door).
pub struct VirtualGrbl {
    settings: GrblSettings,
    rx: Vec<u8>,
    out: Vec<u8>,
    modal: Modal,
    /// The parser's position: where the last queued block ends.
    planned: [f64; 3],
    /// The queued moves and whether each is a jog.
    queue: VecDeque<(Block, bool)>,
    running: Option<Running>,
    pos: [f64; 3],
    speed_sq: f64,
    spindle: (Spindle, f64),
    locked: bool,
    critical: bool,
    /// Seconds left until a feed hold is complete.
    hold: Option<f64>,
    /// The safety door (`0x84`) was opened: GRBL stands in `Door` until the cycle start.
    door: bool,
    homing: Option<f64>,
    dwell: Option<f64>,
    reports: u32,
    busy: f64,
    /// What the probe touches: a plate at a machine Z, walls, a hole; nothing: it never touches.
    scene: Scene,
    /// The last probe's contact point and whether it touched: what `$#` prints as `[PRB:]`.
    last_prb: ([f64; 3], bool),
    /// An `M0` holds: no line is taken and its `ok` waits for the cycle start.
    paused: bool,
    /// The probe move that runs: its kind and where it ends; its line is answered at the end.
    probing: Option<(ProbeKind, ProbeEnd)>,
    /// The spindle as it was before Toggle Spindle Stop in a hold.
    spindle_stopped: Option<(Spindle, f64)>,
    /// The scripted true steps per mm of each axis (a test double: the machine's real scale, which
    /// may differ from `$100` to `$102`); `None`: the settings are true.
    true_steps: Option<[f64; 3]>,
    /// A scripted refusal (a test double): a line that starts with the text answers
    /// `error:<code>` and does nothing else.
    scripted_error: Option<(String, u16)>,
    /// Every move finished, in order.
    pub executed: Vec<Executed>,
    /// What a sender did wrong: an overflowed buffer, a real-time byte inside a line.
    pub faults: Vec<String>,
    /// Every line received, without its newline.
    pub lines: Vec<String>,
}

impl VirtualGrbl {
    /// A machine just powered up with `settings`: it prints its banner, locked when homing is
    /// on.
    #[must_use]
    pub fn new(settings: GrblSettings) -> Self {
        let mut grbl = Self {
            locked: settings.homing(),
            settings,
            rx: Vec::new(),
            out: Vec::new(),
            modal: Modal::default(),
            planned: [0.0; 3],
            queue: VecDeque::new(),
            running: None,
            pos: [0.0; 3],
            speed_sq: 0.0,
            spindle: (Spindle::Off, 0.0),
            critical: false,
            hold: None,
            door: false,
            homing: None,
            dwell: None,
            reports: 0,
            busy: 0.0,
            scene: Scene::default(),
            last_prb: ([0.0; 3], false),
            paused: false,
            probing: None,
            spindle_stopped: None,
            true_steps: None,
            scripted_error: None,
            executed: Vec::new(),
            faults: Vec::new(),
            lines: Vec::new(),
        };
        grbl.banner();
        grbl
    }

    /// The settings.
    #[must_use]
    pub fn settings(&self) -> &GrblSettings {
        &self.settings
    }

    /// The head's machine position.
    #[must_use]
    pub fn position(&self) -> [f64; 3] {
        status::position_of(self)
    }

    /// Scripts the machine's true steps per mm (S11-C12): what the head really moves is the
    /// steps the controller counts at `$100` to `$102` divided by these.
    pub fn script_true_steps(&mut self, steps_per_mm: [f64; 3]) {
        self.true_steps = Some(steps_per_mm);
    }

    /// Scripts a refusal: every later line that starts with `prefix` (GRBL strips blanks first: `M5S0`) answers `error:<code>` and
    /// is not run (a test double for an `error:` on the last line of a block).
    pub fn script_error(&mut self, prefix: &str, code: u16) {
        self.scripted_error = Some((prefix.to_owned(), code));
    }

    /// Raises alarm `code` at once (a test double: a hard limit or a fault during a dwell).
    pub fn raise_alarm(&mut self, code: u16) {
        self.alarm(code);
    }

    /// Where the head really stands in mm: the controller's position scaled by `$100` to `$102`
    /// over the scripted true steps per mm (the position itself when none is scripted).
    #[must_use]
    pub fn actual_position(&self) -> [f64; 3] {
        let at = self.position();
        let Some(truth) = self.true_steps else {
            return at;
        };
        [100_u16, 101, 102]
            .map(|n| n - 100)
            .map(|i| at[usize::from(i)] * self.settings.get(100 + i) / truth[usize::from(i)])
    }

    /// A written `$100` to `$102` keeps the step count, so the position in mm follows the setting
    /// (as GRBL's does).
    fn rescale_steps(&mut self, n: u16, before: f64) {
        let after = self.settings.get(n);
        if self.true_steps.is_none() || !(100..=102).contains(&n) || after <= 0.0 {
            return;
        }
        let i = usize::from(n - 100);
        self.pos[i] *= before / after;
        self.planned[i] = self.pos[i];
    }

    /// Puts the probe plate's top at machine Z `z` (`None`: no plate).
    pub fn set_probe_z(&mut self, z: Option<f64>) {
        self.scene = Scene::plate(z);
    }

    /// Puts a scripted workpiece under the probe (S16-C13): walls, a top, a hole.
    pub fn set_probe_scene(&mut self, scene: Scene) {
        self.scene = scene;
    }

    /// The coordinate offsets.
    #[must_use]
    pub fn coords(&self) -> Coords {
        self.modal.coords
    }

    /// Whether the parser is in the absolute distance mode (`G90`), not `G91`.
    #[must_use]
    pub fn absolute(&self) -> bool {
        self.modal.absolute
    }

    /// The spindle as it stands.
    #[must_use]
    pub fn spindle(&self) -> (Spindle, f64) {
        self.spindle
    }

    /// Whether the machine is in an alarm.
    #[must_use]
    pub fn alarmed(&self) -> bool {
        self.locked || self.critical
    }

    /// The seconds the machine spent moving or dwelling.
    #[must_use]
    pub fn busy_time(&self) -> Seconds {
        Seconds::new(self.busy)
    }

    /// Whether moves are queued or running.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.running.is_some()
            || !self.queue.is_empty()
            || self.dwell.is_some()
            || self.probing.is_some()
    }

    fn print(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
        self.out.extend_from_slice(b"\r\n");
    }

    fn banner(&mut self) {
        self.print("");
        self.print(&format!("Grbl {VERSION} ['$' for help]"));
        if self.locked {
            self.print("[MSG:'$H'|'$X' to unlock]");
        }
    }

    /// Takes what GRBL printed since the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Bytes from the sender: real-time bytes act at once (every byte from 0x80 on is one, as in
    /// GRBL 1.1; unknown ones are dropped), the rest fills the receive buffer.
    pub fn receive(&mut self, bytes: &[u8]) {
        for &b in bytes {
            let partial = self.rx.last().is_some_and(|last| *last != b'\n');
            if matches!(b, b'?' | b'!' | b'~' | 0x18 | 0x85) && partial {
                self.faults
                    .push(format!("real-time byte {b:#04x} inside a line"));
            }
            match b {
                b'?' => status::report(self),
                b'!' => self.feed_hold(),
                b'~' => self.cycle_start(),
                0x18 => self.reset(),
                0x84 => self.safety_door(),
                0x85 => self.jog_cancel(),
                0x9E => self.toggle_spindle_stop(),
                0x80..=0xFF => {}
                _ if self.rx.len() >= RX_SIZE => {
                    self.faults.push("receive buffer overflow".to_owned());
                }
                _ => self.rx.push(b),
            }
        }
    }

    fn speed_now(&self) -> f64 {
        self.running.map_or(0.0, |r| r.block.nominal)
    }

    fn planner_free(&self) -> bool {
        self.queue.len() + usize::from(self.running.is_some()) < PLANNER_BLOCKS
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bn46;
#[cfg(test)]
mod tests_c6;
#[cfg(test)]
mod tests_c7;
#[cfg(test)]
mod tests_s11;
#[cfg(test)]
mod tests_s4b;
#[cfg(test)]
mod tests_x0k2;
