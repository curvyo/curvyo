//! `GrblController`: the [`Controller`] for GRBL 1.1 (`specs/0127` G2 to G17, G28, G29): identify,
//! polling, the loss watchdog and the job commands. GRBL's replies are read in `replies`.

mod driver;
mod job;

use std::collections::VecDeque;
use std::time::Duration;

use curvyo_connector_core::{ControllerCommand, ControllerInfo, Event, Job, TravelBox};

use crate::controller::{Advance, Controller};
use crate::grbl::Timing;
use crate::grbl::focus::PulseRun;
use crate::grbl::fresh::Gated;
use crate::grbl::home::Owed;
use crate::grbl::identify::{Failure, Identify, Outcome};
use crate::grbl::jog::Jog;
use crate::grbl::prepare::prepare;
use crate::grbl::probe::ProbeAsk;
use crate::grbl::reply::{Lines, Reply, parse};
use crate::grbl::settings::Settings;
use crate::grbl::stop::{Stop, Tick};
use crate::grbl::stream::{Hold, Stream};
use crate::grbl::texts;

/// What the connector writes when it gives the controller up: reset, spindle off, air off.
pub const SAFETY: &[u8] = b"\x18M5\nM9\n";
/// The terminal line of a lost controller.
const LOST: &str = "Lost the controller: no answer to ? for 3 s";
/// The terminal line of a stop GRBL did not confirm (G12).
const UNCONFIRMED: &str = "Could not confirm the machine stopped (no GRBL banner within 3 s)";
/// GRBL states in which no job starts (G4): the door, check mode, sleep.
pub(super) const BUSY_WORDS: [&str; 3] = ["Door", "Check", "Sleep"];

/// GRBL 1.1 on one serial port.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)] // independent GRBL flags, each read on its own
pub struct GrblController {
    pub(super) port: String,
    baud: Option<u32>,
    /// The link is a network socket: no baud rate, and the terminal's lines do not name its
    /// address (`specs/0173` criterion 10).
    network: bool,
    pub(super) timing: Timing,
    lines: Lines,
    pub(super) identify: Option<Identify>,
    pub(super) info: Option<ControllerInfo>,
    /// The banner said `GrblHAL`: the family of a canonical translation (ADR 3vpj decision 3).
    hal: bool,
    pub(super) settings: Settings,
    /// GRBL's receive buffer as `Bf:` reported it at identify (empty then), else 128.
    pub(super) rx_size: usize,
    pub(super) out: Vec<u8>,
    pub(super) events: Vec<Event>,
    pub(super) notices: Vec<String>,
    close: Option<String>,
    closed: bool,
    pub(super) last_report: Duration,
    /// When the last `?` went out; `None` before the first.
    pub(super) last_poll: Option<Duration>,
    pub(super) reports: u64,
    /// A fire step or pulse that waits for a report read after it was asked for.
    pub(super) fresh: Option<crate::grbl::fresh::Gate>,
    /// The last report's accessory field shows the laser on.
    pub(super) report_laser_on: bool,
    pub(super) wco: [f64; 3],
    /// A report carried the work offset since the connector identified the controller.
    pub(super) wco_seen: bool,
    pub(super) position: Option<[f64; 3]>,
    /// The head's machine position as the last report showed it, when the report allows it.
    pub(super) mpos: Option<[f64; 3]>,
    /// The head's position in millimetres as the last report printed it, in the frame it used
    /// (`MPos` or `WPos`): what a jog's motion is measured in (`specs/3q0n` S4-C7).
    pub(super) sampled: Option<[f64; 3]>,
    /// The machine position and offset the job machine was last told.
    pub(super) told: (Option<[f64; 3]>, Option<[f64; 3]>),
    /// The travel box the job machine was last told.
    pub(super) told_travel: Option<TravelBox>,
    pub(super) word: Option<String>,
    pub(super) alarmed: bool,
    pub(super) alarm_code: Option<u16>,
    pub(super) locked: bool,
    /// Non-job lines (`M5`, `M9`, `$X`, the Home command's `$H`) whose answers are owed.
    pub(super) owed: VecDeque<Owed>,
    /// What the pin words of jobs and hand switches set, and what is owed them (S2b-C8, C13).
    pub(super) pin_track: crate::grbl::pins::Pins,
    /// A job that ended waits for its pins' off words: the events it ends with.
    pub(super) pin_end: Option<crate::grbl::pins::PinEnd>,
    /// An alarm came while the Home command's `$H` was in flight: its `ok` ends nothing.
    pub(super) home_alarmed: bool,
    pub(super) stream: Option<Stream>,
    /// The looped frame whose laps the stream carries (ADR zc4t decision 5).
    pub(super) lap: Option<crate::grbl::frame_lap::LapRun>,
    /// The job has a tool-change plan (`ChangeRanges`): its measuring lines, and whether the
    /// guide reads the reports.
    pub(super) change_planned: bool,
    pub(super) change_ranges: Vec<(u32, u32)>,
    /// What `ChangeRanges` said, taken by the next stream.
    pub(super) next_ranges: Option<Vec<(u32, u32)>>,
    /// A probe alarm was parked: GRBL's `Alarm` reports until the unlock are not a new alarm.
    pub(super) parked: bool,
    /// The guide's `$#` waits for its `ok`: `[TLO:]` lines belong to it.
    pub(super) offsets_pending: bool,
    /// A `G43` went out and neither `G49` nor a reset followed: the controller may hold a tool
    /// length offset the next job must not inherit (`specs/3q0n` S7-C6).
    pub(super) tool_length: bool,
    /// The `G49` of a job's end waits for its answer before the job counts as finished.
    pub(super) clearing_length: bool,
    /// The add-ons the connector drives by hooks (ADR gy9m R5); empty: markers pass as comments.
    addon_ids: Vec<String>,
    pub(super) stop: Option<Stop>,
    /// An alarm raised during the stop, shown after `Stopped` (G9).
    pub(super) deferred_alarm: bool,
    /// A reset the connector sent after an alarm; its banner is expected.
    pub(super) expect_banner: bool,
    /// When the unanswered `$H` went out; the homing cap counts from it (`specs/0142`).
    pub(super) homing_since: Option<Duration>,
    /// The jog that runs or is being cancelled (`specs/0118` J6).
    pub(super) jog: Option<Jog>,
    /// The last spindle word the connector wrote was its own `M5`: no job line since.
    pub(super) spindle_off: bool,
    /// Machine X and Y at the first report after a homing ended, for the travel box.
    pub(super) home_mpos: Option<[f64; 2]>,
    /// A homing ended and the next report shows where the head stands.
    pub(super) home_pending: bool,
    /// The go to point's pulse block GRBL runs (`specs/0118` 2d).
    pub(super) pulse: Option<PulseRun>,
    /// The probing leg GRBL runs (`specs/3q0n` slice 16).
    pub(super) probe: Option<crate::grbl::probe::ProbeLeg>,
    /// A line with `G91` went out and no `G90` was answered since: GRBL may stand relative
    /// (`grbl/distance.rs`).
    pub(super) relative: bool,
    /// A restart from a line moves to the work X and Y of its line (`specs/0118` 2e).
    pub(super) entering: Option<[f64; 2]>,
    /// A restart that waits for its `$$` answer before the first byte (`specs/0118` 38).
    pub(super) recheck: Option<crate::grbl::restart::Recheck>,
    /// The machine drives a spindle: laser mode off is expected (`specs/0161` criterion 19).
    pub(super) spindle: bool,
    /// The state word of the last status report ("Idle", "Run", ...).
    pub(super) state: String,
    /// The input pins of the last report (`Pn:`).
    pub(super) pins: String,
    /// The point rows locked at the connector when the last command came in.
    pub(super) locked_points: Vec<curvyo_connector_core::PointKey>,
    /// A settings read the app asked for waits for its `$$` (`specs/0174` J15).
    pub(super) read: Option<crate::grbl::settings_read::Read>,
    /// A settings write waits for its lines (ADR fv64).
    pub(super) write: Option<crate::grbl::settings_write::Write>,
    /// A points read or write waits for its lines (`specs/3q0n` slice 4c).
    pub(super) points: Option<crate::grbl::points::Points>,
    /// The time of the last step or command, for the limits of what is sent from deep inside.
    pub(super) now: Duration,
}

impl GrblController {
    /// The controller of a spindle machine (a CNC router): `$32=0` is no reason to refuse a job.
    #[must_use]
    pub fn with_spindle(mut self, spindle: bool) -> Self {
        self.spindle = spindle;
        self
    }

    /// The family a canonical job is translated for.
    fn family(&self) -> curvyo_connector_core::canonical::Family {
        if self.hal {
            curvyo_connector_core::canonical::Family::GrblHal
        } else {
            curvyo_connector_core::canonical::Family::Grbl
        }
    }

    /// What a canonical translation needs of this controller: its family and `$30`.
    pub(super) fn facts(&self) -> Event {
        Event::ControllerFacts(curvyo_connector_core::canonical::CanonicalFacts {
            family: self.family(),
            s_max: self.settings.s_max(),
        })
    }

    /// The laser mode as the job guards read it: always on for a spindle machine whose `$32`
    /// was read, so only a laser is refused with laser mode off (Frage 240 B).
    pub(super) fn guarded_laser_mode(&self, settings: &Settings) -> Option<bool> {
        settings.laser_mode().map(|on| on || self.spindle)
    }

    /// This controller's link is a TCP socket named `port` (`host:port`): the baud rate is not
    /// reported and the terminal's lines say "the network machine".
    #[must_use]
    pub fn on_network(mut self) -> Self {
        self.baud = None;
        self.network = true;
        self
    }

    /// Where the terminal's lines say the controller is.
    fn place(&self) -> &str {
        if self.network {
            "the network machine"
        } else {
            &self.port
        }
    }

    /// A controller on `port` opened at `at`: the soft reset is the first byte (G17).
    #[must_use]
    pub fn new(port: &str, baud: u32, timing: Timing, at: Duration) -> Self {
        let mut out = Vec::new();
        let identify = Identify::start(at, timing.identify, &mut out);
        Self {
            port: port.to_owned(),
            baud: Some(baud),
            network: false,
            timing,
            lines: Lines::default(),
            identify: Some(identify),
            info: None,
            hal: false,
            settings: Settings::default(),
            rx_size: crate::grbl::flow::RX_BUFFER,
            out,
            events: Vec::new(),
            notices: Vec::new(),
            close: None,
            closed: false,
            last_report: at,
            last_poll: None,
            reports: 0,
            fresh: None,
            report_laser_on: false,
            wco: [0.0; 3],
            wco_seen: false,
            position: None,
            mpos: None,
            sampled: None,
            told: (None, None),
            told_travel: None,
            word: None,
            alarmed: false,
            alarm_code: None,
            locked: false,
            owed: VecDeque::new(),
            pin_track: crate::grbl::pins::Pins::default(),
            pin_end: None,
            home_alarmed: false,
            stream: None,
            lap: None,
            change_planned: false,
            change_ranges: Vec::new(),
            next_ranges: None,
            parked: false,
            offsets_pending: false,
            tool_length: false,
            clearing_length: false,
            addon_ids: Vec::new(),
            stop: None,
            deferred_alarm: false,
            expect_banner: false,
            homing_since: None,
            jog: None,
            spindle_off: false,
            home_mpos: None,
            home_pending: false,
            pulse: None,
            probe: None,
            relative: false,
            entering: None,
            recheck: None,
            spindle: false,
            state: String::new(),
            pins: String::new(),
            locked_points: Vec::new(),
            read: None,
            write: None,
            points: None,
            now: at,
        }
    }

    pub(super) fn give_up(&mut self, notice: String, safety: bool) {
        // Nothing queued goes out ahead of the safety bytes, or at all.
        self.out.clear();
        // A lost controller is no place for off words: nothing is known of its pins.
        self.pin_end = None;
        self.pin_track.forget_values();
        self.pin_track.after_alarm = false;
        if safety {
            self.out.extend_from_slice(SAFETY);
        }
        self.close = Some(notice);
        self.closed = true;
        self.stream = None;
        self.stop = None;
        self.jog = None;
        self.pulse = None;
        self.probe = None;
        self.fresh = None;
        self.entering = None;
        self.recheck = None;
        self.end_settings(texts::READ_LOST);
        self.end_points(texts::POINTS_LOST);
    }

    fn on_identify(&mut self, outcome: Outcome, at: Duration) {
        match outcome {
            Outcome::Waiting => {}
            Outcome::Failed(failure) => {
                self.identify = None;
                let (detail, notice) = match failure {
                    Failure::Unsupported => (
                        texts::OLD_GRBL.to_owned(),
                        format!("{} (on {})", texts::OLD_GRBL, self.place()),
                    ),
                    Failure::NoAnswer { got } => {
                        let detail = texts::no_answer(&self.port);
                        let notice = match got {
                            Some(got) => format!("{detail} (got: {got})"),
                            None => detail.clone(),
                        };
                        (detail, notice)
                    }
                };
                self.events.push(Event::NoControllerDetail { detail });
                self.give_up(notice, false);
            }
            Outcome::Done(found) => {
                self.identify = None;
                self.settings = found.settings;
                self.events
                    .push(Event::HomingEnabled(self.settings.homing_enabled()));
                if let Some(free) = found.report.rx_free {
                    self.rx_size = free;
                }
                self.alarm_code = found.alarm;
                self.locked = found.locked;
                self.hal = found.hal;
                self.info = Some(ControllerInfo {
                    dialect_keys: Some(curvyo_connector_core::canonical::dialect_keys(
                        self.family(),
                    )),
                    name: "GRBL".to_owned(),
                    firmware: found.version.clone(),
                    dialect: curvyo_connector_core::Dialect::Gcode,
                    mode: Some(if self.spindle {
                        curvyo_connector_core::JobMode::Spindle
                    } else {
                        curvyo_connector_core::JobMode::Laser
                    }),
                    port: Some(self.port.clone()),
                    baud: self.baud,
                    settings: Some(self.settings.to_welcome()),
                });
                self.notices.push(format!(
                    "GRBL {} on {}: {}",
                    found.version,
                    self.place(),
                    self.settings.summary()
                ));
                let mode = self.guarded_laser_mode(&self.settings);
                if mode == Some(false) {
                    self.notices.push(texts::LASER_MODE_OFF.to_owned());
                }
                let unknown = mode.is_none();
                if unknown {
                    self.notices.push(texts::LASER_MODE_UNKNOWN.to_owned());
                }
                let laser_off = mode == Some(false);
                if let Some(blocks) = found.planner {
                    self.events.push(Event::Planner { blocks });
                }
                self.events.push(self.facts());
                self.events.push(Event::LaserModeOff(laser_off));
                self.events.push(Event::LaserModeUnknown(unknown));
                self.events.push(Event::ControllerConnected);
                self.last_poll = None;
                self.on_report(&found.report, at);
            }
        }
    }

    fn on_line(&mut self, line: &str, at: Duration) {
        let reply = parse(line);
        if let Some(identify) = self.identify.as_mut() {
            let outcome = identify.on_reply(reply, at, &mut self.out);
            self.on_identify(outcome, at);
            return;
        }
        match reply {
            Reply::Report(report) => self.on_report(&report, at),
            Reply::Ok => self.on_answer(None, at),
            Reply::Error(code) => self.on_answer(Some(code), at),
            Reply::Alarm(code) => self.on_alarm_line(code),
            Reply::Banner(..) => self.on_banner(),
            Reply::Setting(number, value) => {
                if let Some(recheck) = self.recheck.as_mut() {
                    recheck.set(number, &value);
                } else if let Some(read) = self.read.as_mut() {
                    read.set(number, &value);
                }
            }
            Reply::Message(text) if text.contains("to unlock") => self.locked = true,
            Reply::Other(text) => {
                self.on_change_line(&text);
                self.on_probe_line(&text);
                self.on_points_line(&text);
            }
            Reply::Message(_) => {}
        }
    }

    fn poll_period(&self) -> Duration {
        if self.holding() || self.pathing() {
            // A hold writes once per report (`specs/3q0n` S4-C7), a path one leg (S4b-C9).
            return self.timing.poll_fast.min(crate::grbl::jog::HOLD_SLICE);
        }
        if self.stream.is_some()
            || self.stop.is_some()
            || self.alarmed
            || self.home_in_flight()
            || self.jogging()
            || self.pulsing()
        {
            self.timing.poll_fast
        } else {
            self.timing.poll_slow
        }
    }

    fn on_time(&mut self, at: Duration) {
        if let Some(identify) = &self.identify {
            let outcome = identify.on_time(at);
            self.on_identify(outcome, at);
            return;
        }
        if let Some(stop) = self.stop.as_mut()
            && stop.on_time(at, &mut self.out) == Tick::Unconfirmed
        {
            self.unconfirmed();
            return;
        }
        if let Some(stream) = self.stream.as_mut()
            && let Hold::Requested(Some(until)) = stream.hold
            && at >= until
        {
            // GRBL did not confirm the pause: dropped (G29). Never one taken while `$H` ran: that
            // one waits for the `$H` to end and has no limit (`specs/0133` P4).
            stream.hold = Hold::Running;
        }
        self.fresh_time(at);
        self.jog_time(at);
        self.read_time(at);
        self.write_time(at);
        self.points_time(at);
        if self
            .last_poll
            .is_none_or(|last| at >= last + self.poll_period())
        {
            self.out.push(b'?');
            self.last_poll = Some(at);
        }
    }

    /// The stop's reset got no banner in time, or the link went stale while it waited (G12).
    fn unconfirmed(&mut self) {
        self.events.push(Event::StopUnconfirmed);
        self.give_up(UNCONFIRMED.to_owned(), true);
    }

    /// Whether no answer to `?` came for the loss limit (G15), in every phase after identify,
    /// the stop's wait for its banner included.
    fn stale(&self, at: Duration) -> bool {
        self.identify.is_none() && at.saturating_sub(self.last_report) >= self.timing.loss
    }

    fn take(&mut self) -> Advance {
        Advance {
            events: std::mem::take(&mut self.events),
            write: std::mem::take(&mut self.out),
            notices: std::mem::take(&mut self.notices),
            close: self.close.take(),
            reopen: None,
        }
    }

    pub(super) fn owed_bytes(&self) -> usize {
        self.owed.iter().map(|owed| owed.bytes()).sum()
    }
}

#[cfg(test)]
mod tests;
