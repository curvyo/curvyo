//! `GrblController`: the [`Controller`] for GRBL 1.1 (`specs/0127` G2 to G17, G28, G29): identify,
//! polling, the loss watchdog and the job commands. GRBL's replies are read in `replies`.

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
    /// An alarm came while the Home command's `$H` was in flight: its `ok` ends nothing.
    pub(super) home_alarmed: bool,
    pub(super) stream: Option<Stream>,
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
            home_alarmed: false,
            stream: None,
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
                self.info = Some(ControllerInfo {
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
                    settings: Some(self.settings.to_wire()),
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
            Reply::Banner(_) => self.on_banner(),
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
        }
    }

    pub(super) fn owed_bytes(&self) -> usize {
        self.owed.iter().map(|owed| owed.bytes()).sum()
    }

    fn start(&mut self, job: Option<&Job>, at: Duration) {
        let Some(job) = job else {
            return;
        };
        if self.stop.is_some() {
            // A stop is still being confirmed; its end decides, never a new stream.
            return;
        }
        if self.write.is_some() {
            // A settings write in flight is milliseconds, but the job machine already took the
            // start: it ends as a failed job rather than waiting for a stream that never comes.
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::WRITE_IN_FLIGHT.to_owned(),
            });
            return;
        }
        let mode = self.guarded_laser_mode(&self.settings);
        let refusal = match (mode, self.word.as_deref()) {
            (None, _) => Some(texts::LASER_MODE_UNKNOWN.to_owned()),
            (_, Some(word)) if BUSY_WORDS.contains(&word) => {
                Some(format!("Controller state: {word}"))
            }
            _ => None,
        };
        if let Some(detail) = refusal {
            // Second guard behind the job machine's refusal of `SubmitJob` (G34, G4).
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail,
            });
            return;
        }
        if mode == Some(false) {
            // Lasering without GRBL's laser mode is refused before the first byte (Frage 240 B).
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::LASER_MODE_OFF.to_owned(),
            });
            return;
        }
        match prepare(&job.text) {
            Err(refused) => self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::failed_at(refused.line, refused.cause.text()),
            }),
            Ok(lines) => {
                let stream = self.addon_stream(Stream::new(lines, at), &job.text);
                self.begin(stream);
            }
        }
    }

    /// `stream` held for the add-on hooks when the connector drives any: the job's markers of a
    /// configured add-on wait for their `set`; a marker of another id passes as the comment it is,
    /// with a terminal line.
    pub(super) fn addon_stream(&mut self, mut stream: Stream, text: &str) -> Stream {
        use curvyo_connector_core::addon::{MarkerRead, read_marker};
        if self.addon_ids.is_empty() {
            return stream;
        }
        let mut markers = std::collections::BTreeMap::new();
        for (line, raw) in (1_u32..).zip(text.lines()) {
            match read_marker(raw.trim()) {
                MarkerRead::Marker { id, value } if self.addon_ids.contains(&id) => {
                    markers.insert(line, (id, value));
                }
                MarkerRead::Line => {}
                MarkerRead::Marker { .. } | MarkerRead::Bad => self.notices.push(format!(
                    "Job line {line}: add-on marker not configured, passed on"
                )),
            }
        }
        stream.hold_for_addons(markers);
        stream
    }

    /// Streams the prepared `lines`: a job's or a frame's.
    pub(super) fn begin_stream(&mut self, lines: Vec<String>, at: Duration) {
        self.begin(Stream::new(lines, at));
    }

    /// Streams `stream`: a job's, a frame's or a restart's.
    pub(super) fn begin(&mut self, mut stream: Stream) {
        self.spindle_off = false;
        self.clearing_length = false;
        if self.tool_length {
            // A tool length the connector set was not cleared yet: before the first motion.
            self.write_g49();
            self.clearing_length = false;
        }
        // A job that sets its own offset gets the same `G49` at its clean end.
        self.tool_length = stream.sets_tool_length();
        // The plan the job machine announced belongs to this one stream; a frame or a job
        // without a plan clears it.
        self.change_planned = self.next_ranges.is_some();
        self.change_ranges = self.next_ranges.take().unwrap_or_default();
        self.parked = false;
        self.offsets_pending = false;
        // A probe may have left GRBL relative: `G90` before the first line of any stream.
        self.restore_absolute();
        stream.fill(self.owed_bytes(), &mut self.out);
        self.relative |= stream.take_sent_relative();
        if stream.drained() {
            stream.finished_at_report = Some(self.reports);
        }
        if stream.answered() > 0 {
            self.events.push(Event::Progress {
                line: stream.answered(),
                elapsed_ms: 0,
            });
        }
        self.stream = Some(stream);
    }

    /// Starts the stop of G12 for the maker's Stop (`failure` `None`) or a failing job; also for
    /// the Home command's homing, which GRBL ends by the reset alone (G9).
    pub(super) fn begin_stop(&mut self, failure: Option<String>, at: Duration) {
        if self.stop.is_some() {
            return;
        }
        self.fresh = None;
        if self.recheck.take().is_some() {
            // A restart that waits for its `$$` wrote nothing that moves: it ends at once.
            self.events.push(Event::Stopped);
            return;
        }
        let (held, homing, hold_sent) = match self.stream.as_ref() {
            // GRBL stands Idle in a tool change's hold: the reset goes out at once (CN41).
            Some(stream) => (
                matches!(stream.hold, Hold::Held { .. }) || stream.change_reported(),
                stream.system_in_flight() || self.word.as_deref() == Some("Home"),
                matches!(stream.hold, Hold::Requested(_)),
            ),
            None if self.home_in_flight() => (false, true, false),
            // The pulse block or a jog that did not settle: hold, then reset, as for a stream.
            None if self.pulsing() || self.jogging() => (false, false, false),
            None => return,
        };
        self.start_stop((held, homing, hold_sent), failure, at);
    }

    /// The stop of G12 from what GRBL holds: `(held, homing, hold_sent)` as [`Stop::start`].
    pub(super) fn start_stop(
        &mut self,
        (held, homing, hold_sent): (bool, bool, bool),
        failure: Option<String>,
        at: Duration,
    ) {
        let limits = (self.timing.hold, self.timing.banner);
        self.stop = Some(Stop::start(
            held,
            homing,
            hold_sent,
            failure,
            limits,
            at,
            &mut self.out,
        ));
    }
}

impl Controller for GrblController {
    fn info(&self) -> Option<ControllerInfo> {
        self.info.clone()
    }

    fn command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        if self.closed || self.identify.is_some() {
            return Vec::new();
        }
        self.now = at;
        if let Some(stream) = self.stream.as_mut() {
            stream.tick(at);
        }
        match command {
            ControllerCommand::Start { .. } => self.start(job, at),
            ControllerCommand::StartAt {
                from_line,
                entry,
                target,
                homed,
                ..
            } => {
                let start = crate::grbl::restart::StartAt {
                    from_line: *from_line,
                    entry,
                    target: *target,
                    homed: *homed,
                };
                self.start_at(job, &start);
            }
            ControllerCommand::Pause => self.pause(at),
            ControllerCommand::Resume => self.resume(),
            ControllerCommand::ResumePlanned { to_safe_z } => {
                if !self.resume_planned(*to_safe_z) {
                    self.resume();
                }
            }
            ControllerCommand::ChangeRanges(ranges) => self.change_ranges(ranges),
            ControllerCommand::ChangeLine(line) => self.change_line(line),
            ControllerCommand::ChangeOffsets => self.change_offsets(),
            ControllerCommand::ChangeReplay { first, safe_z, .. } => {
                let _ = self.change_replay(*first, *safe_z);
            }
            ControllerCommand::Stop => self.begin_stop(None, at),
            ControllerCommand::Unlock => self.unlock(),
            ControllerCommand::Home => self.home(),
            ControllerCommand::Frame { homed, .. } => self.frame(job, *homed, at),
            ControllerCommand::Jog { .. }
            | ControllerCommand::JogHold { .. }
            | ControllerCommand::JogCancel => self.jog_command(command, at),
            ControllerCommand::SetZero { axes } => self.zero_command(*axes),
            ControllerCommand::ReadPoints => self.read_points_command(),
            ControllerCommand::SetPoint { key, how } => self.set_point_command(*key, *how),
            ControllerCommand::MovePath { legs, homed } => self.move_path_command(legs, *homed, at),
            ControllerCommand::GoTo { target, feed } => self.go_to(*target, feed.0, at),
            ControllerCommand::Pulse { power, length } => self.gate(
                Gated::Pulse {
                    power: *power,
                    length: *length,
                },
                at,
            ),
            ControllerCommand::Probe {
                axis,
                direction,
                travel,
                feed,
            } => self.gate(
                Gated::Probe(ProbeAsk {
                    axis: *axis,
                    direction: *direction,
                    travel: *travel,
                    feed: feed.0,
                }),
                at,
            ),
            ControllerCommand::Fire { s, dwell_ms } => self.gate(
                Gated::Fire {
                    s: *s,
                    dwell_ms: *dwell_ms,
                },
                at,
            ),
            ControllerCommand::ReadSettings => self.read_settings(),
            ControllerCommand::WriteSettings { rows, .. } => self.write_settings(rows),
        }
        std::mem::take(&mut self.events)
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        if self.closed {
            return Advance::default();
        }
        self.now = at;
        let lines = self.lines.push(read);
        self.during_homing(at);
        let answered = lines.iter().any(|l| l.starts_with('<'));
        if self.stale(at) && !answered {
            // Judged before anything else is read, so no status of a stale link goes out. During
            // the stop's reset it ends as the unconfirmed stop it is.
            if self.stop.as_ref().is_some_and(Stop::confirms) {
                self.unconfirmed();
            } else {
                self.give_up(LOST.to_owned(), true);
            }
            return self.take();
        }
        if let Some(stream) = self.stream.as_mut() {
            stream.tick(at);
        }
        for line in &lines {
            if self.closed {
                break;
            }
            self.on_line(line, at);
        }
        if !self.closed && self.homing_capped(at) {
            // Judged after the step's input is read: an `ok` in the same step wins (HC5).
            return self.take();
        }
        if !self.closed {
            self.on_time(at);
        }
        let owed = self.owed_bytes();
        if !self.closed
            && self.stop.is_none()
            && let Some(stream) = self.stream.as_mut()
        {
            let before = stream.answered();
            stream.fill(owed, &mut self.out);
            self.relative |= stream.take_sent_relative();
            if stream.answered() != before {
                let (line, elapsed_ms) = (stream.answered(), stream.elapsed_ms());
                self.events.push(Event::Progress { line, elapsed_ms });
            }
            if stream.drained() && stream.finished_at_report.is_none() {
                stream.finished_at_report = Some(self.reports);
            }
        }
        if !self.closed {
            self.note_homing(at);
            self.note_arrival();
        }
        self.take()
    }

    fn set_locked_points(&mut self, keys: Vec<curvyo_connector_core::PointKey>) {
        self.locked_points = keys;
    }

    fn set_addons(&mut self, ids: Vec<String>) {
        self.addon_ids = ids;
        if self.addon_ids.is_empty()
            && let Some(stream) = self.stream.as_mut()
        {
            stream.skip_addons();
        }
    }

    fn addon_wait(&self) -> Option<crate::grbl::stream::AddonWait> {
        self.stream.as_ref().and_then(Stream::addon_wait)
    }

    fn addon_passed(&mut self) {
        let owed = self.owed_bytes();
        if let Some(stream) = self.stream.as_mut() {
            stream.addon_passed();
            stream.fill(owed, &mut self.out);
            self.relative |= stream.take_sent_relative();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grbl::identify::RESET;

    /// A start that reaches the controller while a settings write is in flight ends as a failed
    /// job, not silently, and no byte of the job goes out.
    #[test]
    fn a_start_during_a_settings_write_fails_visibly_and_streams_nothing() {
        use curvyo_connector_core::{Dialect, Job, JobKind, JobMode};
        let mut c = GrblController::new("/dev/ttyUSB0", 115_200, Timing::default(), Duration::ZERO);
        c.identify = None;
        c.state = "Idle".to_owned();
        c.settings.set(32, "1");
        c.out.clear();
        c.write_settings(&[]);
        let sent_by_write = std::mem::take(&mut c.out);
        assert_eq!(sent_by_write, b"$$\n");
        let job = Job {
            job_id: curvyo_connector_core::Uuid::nil(),
            name: "a.gcode".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Laser),
            text: "G21\nG1 X5 F300 S100\n".into(),
        };
        let events = c.command(
            &ControllerCommand::Start { job_id: job.job_id },
            Some(&job),
            Duration::ZERO,
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFailedWith { .. })),
            "{events:?}"
        );
        assert!(c.stream.is_none());
        assert!(c.out.is_empty(), "no job byte went out");
    }

    #[test]
    fn the_first_byte_is_the_soft_reset() {
        let mut c = GrblController::new("/dev/ttyUSB0", 115_200, Timing::default(), Duration::ZERO);
        assert_eq!(c.advance(&[], Duration::ZERO).write, [RESET]);
        assert!(c.info().is_none());
    }
}
