//! A Smoothieware controller in pure Rust, a test double in the virtual GRBL's style
//! (`specs/bkdk-canonical-machine-interface` S3j-C9, ADR fmbs): it takes the bytes a sender
//! writes and the time the caller lets pass, and returns what the board would print. Lines are
//! answered `ok` once queued (32 blocks), `?` reports the state, Ctrl-X and `M112` halt it
//! (every line then answers `!!`, the position is lost) until `M999`, `abort` empties the queue
//! and keeps the position, `M600` waits until `M601`, and the config console answers `cat`,
//! `config-get` and `config-set`. Motion goes through the virtual GRBL's public parse, arc and
//! planner functions; the moves it ran are logged with their times. No I/O and no clock of its
//! own: it builds for wasm32.
//!
//! **A double, not firmware.** Every word it speaks is the documentation as the ADR cites it
//! (smoothieware.org, "Supported G-codes", "Console commands", "Stopping Smoothie"); what the
//! pages do not say is an assumption named in `run.rs` and unverified against a real board.

mod console;
mod run;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use crate::virtual_grbl::{Block, GrblSettings, Modal, Seconds, Spindle};

/// Smoothieware's planner queue (`planner_queue_size`, "32 - Default optimal size").
pub const PLANNER_BLOCKS: usize = 32;

/// What runs now.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Running {
    from: [f64; 3],
    block: Block,
    /// The laser power the block burns at, as a fraction; `None` for a dark or spindle move.
    power: Option<f64>,
    duration: f64,
    elapsed: f64,
    exit_sq: f64,
}

/// One move the virtual Smoothie finished.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Executed {
    /// Where it ended (machine mm).
    pub target: [f64; 3],
    /// Whether the spindle turned while it ran.
    pub spindle_on: bool,
    /// The laser power it burned at, a fraction (`G1` with `S` above zero while the spindle is
    /// off, ADR zy8h; unverified against a board); `None` for a dark move.
    pub power: Option<f64>,
    /// When it ended, on the machine's run clock.
    pub at: Seconds,
}

/// One move that burned: where it ended and the power it burned at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burn {
    /// Where it ended (machine mm).
    pub target: [f64; 3],
    /// The power as the fraction the `S` word gave (Smoothieware's laser module, unverified).
    pub power: f64,
}

impl Burn {
    /// The log line of this burn: `burn to X1.000 Y0.000 at S0.500`.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "burn to X{:.3} Y{:.3} at S{:.3}",
            self.target[0], self.target[1], self.power
        )
    }
}

/// The virtual Smoothieware board.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // the board's independent states (halt, suspend, position).
pub struct VirtualSmoothie {
    settings: GrblSettings,
    config: String,
    rx: Vec<u8>,
    out: Vec<u8>,
    modal: Modal,
    /// Where the last queued block ends.
    planned: [f64; 3],
    queue: VecDeque<(Block, Option<f64>)>,
    running: Option<Running>,
    pos: [f64; 3],
    speed_sq: f64,
    spindle: (Spindle, f64),
    /// Seconds left of a `G4`.
    dwell: Option<f64>,
    /// `M600` suspended the job until `M601`.
    suspended: bool,
    /// Ctrl-X or `M112`: every line answers `!!` until `M999`.
    halted: bool,
    /// A halt lost the position ("Position lost - must re-home").
    position_lost: bool,
    busy: f64,
    /// Answer the n-th received line (counted from 1) with an `error` and do not run it.
    error_at_line: Option<usize>,
    /// Every move finished, in order.
    pub executed: Vec<Executed>,
    /// Every line received, without its newline.
    pub lines: Vec<String>,
}

impl VirtualSmoothie {
    /// A board just powered up with `config` as its config file text.
    #[must_use]
    pub fn new(config: &str) -> Self {
        Self {
            settings: GrblSettings::default(),
            config: config.to_owned(),
            rx: Vec::new(),
            out: Vec::new(),
            modal: Modal::default(),
            planned: [0.0; 3],
            queue: VecDeque::new(),
            running: None,
            pos: [0.0; 3],
            speed_sq: 0.0,
            spindle: (Spindle::Off, 0.0),
            dwell: None,
            suspended: false,
            halted: false,
            position_lost: false,
            busy: 0.0,
            error_at_line: None,
            executed: Vec::new(),
            lines: Vec::new(),
        }
    }

    /// Scripts an `error` for the `line`-th received line (from 1): it is not run.
    pub fn script_error_at_line(&mut self, line: usize) {
        self.error_at_line = Some(line);
    }

    /// The moves that burned, in the order they ran.
    #[must_use]
    pub fn burns(&self) -> Vec<Burn> {
        self.executed
            .iter()
            .filter_map(|e| {
                e.power.map(|power| Burn {
                    target: e.target,
                    power,
                })
            })
            .collect()
    }

    /// The burns as the demo prints them.
    #[must_use]
    pub fn burn_log(&self) -> Vec<String> {
        self.burns().iter().map(Burn::line).collect()
    }

    /// The head's machine position.
    #[must_use]
    pub fn position(&self) -> [f64; 3] {
        let Some(r) = self.running else {
            return self.pos;
        };
        let t = if r.duration > 0.0 {
            (r.elapsed / r.duration).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut p = r.from;
        for (axis, slot) in p.iter_mut().enumerate() {
            *slot += (r.block.target[axis] - r.from[axis]) * t;
        }
        p
    }

    /// Whether the board still knows where the head is (a halt loses it, `abort` does not).
    #[must_use]
    pub fn position_known(&self) -> bool {
        !self.position_lost
    }

    /// Whether the board is halted (`!!`) until `M999`.
    #[must_use]
    pub fn halted(&self) -> bool {
        self.halted
    }

    /// Whether `M600` holds the job until `M601`.
    #[must_use]
    pub fn suspended(&self) -> bool {
        self.suspended
    }

    /// The spindle as it stands.
    #[must_use]
    pub fn spindle(&self) -> (Spindle, f64) {
        self.spindle
    }

    /// The config file text as the board holds it.
    #[must_use]
    pub fn config(&self) -> &str {
        &self.config
    }

    /// Whether moves are queued or running, or a dwell runs.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.running.is_some() || !self.queue.is_empty() || self.dwell.is_some()
    }

    /// Whether the line buffer is empty and the planner has room (the virtual Duet feeds its
    /// file reader by this).
    pub(crate) fn has_room(&self) -> bool {
        self.rx.is_empty() && self.planner_free()
    }

    /// Whether nothing is buffered, queued or running.
    pub(crate) fn drained(&self) -> bool {
        self.rx.is_empty() && !self.moving()
    }

    /// The seconds the machine spent moving or dwelling.
    #[must_use]
    pub fn busy_time(&self) -> Seconds {
        Seconds::new(self.busy)
    }

    fn print(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
        self.out.extend_from_slice(b"\r\n");
    }

    /// Takes what the board printed since the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Bytes from the sender: `?` and Ctrl-X act at once, the rest fills the line buffer.
    pub fn receive(&mut self, bytes: &[u8]) {
        for &b in bytes {
            match b {
                b'?' => self.report(),
                0x18 => self.halt(),
                _ => self.rx.push(b),
            }
        }
    }

    /// Ctrl-X and `M112`: everything stops at once, the position is lost.
    fn halt(&mut self) {
        self.pos = self.position();
        self.running = None;
        self.queue.clear();
        self.dwell = None;
        self.planned = self.pos;
        self.spindle = (Spindle::Off, 0.0);
        self.suspended = false;
        self.halted = true;
        self.position_lost = true;
    }

    fn state_word(&self) -> &'static str {
        if self.halted {
            "Alarm"
        } else if self.suspended {
            "Hold"
        } else if self.moving() {
            "Run"
        } else {
            "Idle"
        }
    }

    /// The `?` report: `<Idle|MPos:...|WPos:...|F:...>`.
    fn report(&mut self) {
        let p = self.position();
        let w = self.modal.coords.to_work(p);
        let feed = self.modal.feed.unwrap_or(0.0);
        let text = format!(
            "<{}|MPos:{:.4},{:.4},{:.4}|WPos:{:.4},{:.4},{:.4}|F:{feed:.1}>",
            self.state_word(),
            p[0],
            p[1],
            p[2],
            w[0],
            w[1],
            w[2]
        );
        self.print(&text);
    }

    fn planner_free(&self) -> bool {
        self.queue.len() + usize::from(self.running.is_some()) < PLANNER_BLOCKS
    }
}
