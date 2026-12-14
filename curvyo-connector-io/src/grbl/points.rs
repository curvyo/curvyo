//! The points GRBL keeps: `$#` and `$G` read, one point line written, and every write on a work
//! zero (Zero X Y, Zero Z, Set work zero here, typed values, the probe's Apply) only after a `$G`
//! read names the active system (`specs/3q0n` S4c-C1 to C5, C16, S16-C8, ADR sznq).
//! One operation in flight at a time; it ends with its `ok`, an `error:<n>`, the limit, a reset,
//! an alarm or a lost link.

use std::time::Duration;

use curvyo_connector_core::{
    AxesPick, Event, PointKey, PointSet, PointsTable, WriteOutcome, ZeroAxes, point_line,
    read_points,
};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::texts;

/// The lines and the limit of every step.
const HASH_LINE: &[u8] = b"$#\n";
const GCODE_LINE: &[u8] = b"$G\n";
const LIMIT: Duration = Duration::from_secs(5);
const NO_ACTIVE: &str = "Active system not known";
const NOT_READ: &str = "The controller did not answer the points.";

/// Where the operation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// `$G` before a write on a work zero: which system is active.
    Active,
    /// The write's own line.
    Line,
    /// `$#`.
    Hash,
    /// `$G`.
    Gcode,
}

/// What the operation is for.
#[derive(Debug, Clone, PartialEq)]
enum Goal {
    /// A read the app asked for.
    Read,
    /// A write on a point row; the reads after it carry its outcome. `active_only`: the client
    /// meant the active system, and `key` is the one it takes for active.
    Set {
        outcome: WriteOutcome,
        line: String,
        key: PointKey,
        active_only: bool,
    },
    /// Zero X Y or Zero Z: a `$G` read, then `G10 L20 P<n>` on the active system.
    Zero(ZeroAxes),
}

/// The operation in flight.
#[derive(Debug, Clone)]
pub(super) struct Points {
    goal: Goal,
    step: Step,
    hash: String,
    gcode: String,
    deadline: Duration,
}

impl GrblController {
    /// Whether nothing of the connector's own holds the link, so a points line may go out.
    fn points_blocked(&self) -> bool {
        self.stream_owns_link()
            || self.stop.is_some()
            || self.home_in_flight()
            || self.jogging()
            || self.pulsing()
            || self.recheck.is_some()
            || self.read.is_some()
            || self.write.is_some()
            || self.points.is_some()
            || self.alarmed
    }

    fn send_points(&mut self, line: &[u8]) -> bool {
        if self.owed_bytes() + line.len() > self.rx_size {
            return false;
        }
        self.out.extend_from_slice(line);
        self.owed.push_back(Owed::Points(line.len()));
        true
    }

    fn start_points(&mut self, goal: Goal, step: Step, line: &[u8]) -> bool {
        if !self.send_points(line) {
            return false;
        }
        self.points = Some(Points {
            goal,
            step,
            hash: String::new(),
            gcode: String::new(),
            deadline: self.now + LIMIT,
        });
        true
    }

    /// `ControllerCommand::ReadPoints`: `$#`, then `$G`, only while the controller stands Idle.
    pub(super) fn read_points_command(&mut self) {
        let word = if self.state.is_empty() {
            "unknown"
        } else {
            &self.state
        };
        if self.points_blocked() || self.state != "Idle" {
            self.events
                .push(Event::PointsRefused(format!("Controller state: {word}")));
            return;
        }
        if !self.start_points(Goal::Read, Step::Hash, HASH_LINE) {
            self.events.push(Event::PointsRefused(
                "The controller's buffer is full".into(),
            ));
        }
    }

    /// `ControllerCommand::SetPoint`: the line of `how` on `key`, then a read.
    pub(super) fn set_point_command(&mut self, key: PointKey, how: PointSet) {
        let line = match point_line(key, how) {
            Ok(line) => line,
            Err(e) => {
                self.points_done(
                    WriteOutcome::Refused {
                        text: e.to_string(),
                    },
                    String::new(),
                    PointsTable::default(),
                );
                return;
            }
        };
        if self.points_blocked() || self.state != "Idle" {
            self.events.push(Event::PointsRefused(format!(
                "Controller state: {}",
                if self.state.is_empty() {
                    "unknown"
                } else {
                    &self.state
                }
            )));
            return;
        }
        let mut bytes = line.clone().into_bytes();
        bytes.push(b'\n');
        let on_zero = key.system().is_some()
            && matches!(
                how,
                PointSet::Here { .. } | PointSet::Values { .. } | PointSet::ActiveValues { .. }
            );
        let goal = Goal::Set {
            outcome: WriteOutcome::Written,
            line,
            key,
            active_only: matches!(how, PointSet::ActiveValues { .. }),
        };
        // A write on a work zero waits for `$G`: the line goes out only once the active system
        // is known (S4c-C16, S16-C8).
        let (step, first) = if on_zero {
            (Step::Active, GCODE_LINE)
        } else {
            (Step::Line, bytes.as_slice())
        };
        if !self.start_points(goal, step, first) {
            self.events.push(Event::PointsRefused(
                "The controller's buffer is full".into(),
            ));
        }
    }

    /// Zero X Y or Zero Z: reads `$G` first and writes the line of the active system. Nothing is
    /// written while another motion or write owns the link.
    pub(super) fn zero_command(&mut self, axes: ZeroAxes) {
        if self.points_blocked_for_zero() {
            return;
        }
        self.start_points(Goal::Zero(axes), Step::Active, GCODE_LINE);
    }

    /// The same busy rule as the line Zero wrote before: a stream that is only at a tool change's
    /// hold does not block it.
    fn points_blocked_for_zero(&self) -> bool {
        self.stream_owns_link()
            || self.stop.is_some()
            || self.home_in_flight()
            || self.jogging()
            || self.pulsing()
            || self.write.is_some()
            || self.points.is_some()
            || self.alarmed
    }

    /// A line of GRBL's printed text while an operation waits for `$#` or `$G`.
    pub(super) fn on_points_line(&mut self, text: &str) {
        let Some(op) = self.points.as_mut() else {
            return;
        };
        match op.step {
            Step::Hash => {
                op.hash.push_str(text);
                op.hash.push('\n');
            }
            Step::Gcode | Step::Active => {
                op.gcode.push_str(text);
                op.gcode.push('\n');
            }
            Step::Line => {}
        }
    }

    /// The owed `ok` or `error:<n>` of a points line arrived.
    pub(super) fn on_points_answer(&mut self, code: Option<u16>) {
        let Some(mut op) = self.points.take() else {
            return;
        };
        if let Some(code) = code {
            self.on_points_error(op, code);
            return;
        }
        match op.step {
            Step::Active => self.active_read(op),
            Step::Line => {
                op.step = Step::Hash;
                self.continue_points(op, HASH_LINE);
            }
            Step::Hash => {
                op.step = Step::Gcode;
                self.continue_points(op, GCODE_LINE);
            }
            Step::Gcode => self.points_finish(op),
        }
    }

    fn continue_points(&mut self, mut op: Points, line: &[u8]) {
        op.deadline = self.now + LIMIT;
        if self.send_points(line) {
            self.points = Some(op);
        } else {
            self.points_fail(&op.goal, NOT_READ);
        }
    }

    fn on_points_error(&mut self, mut op: Points, code: u16) {
        // The line was refused: the points are read anyway, so the answer carries the table.
        if let (Goal::Set { outcome, .. }, Step::Line) = (&mut op.goal, op.step) {
            *outcome = WriteOutcome::Refused {
                text: texts::write_error(code),
            };
            op.step = Step::Hash;
            self.continue_points(op, HASH_LINE);
            return;
        }
        self.points_fail(&op.goal, &format!("The controller answered error:{code}."));
    }

    /// The last answer of the operation arrived.
    fn points_finish(&mut self, op: Points) {
        let scale = if self.settings.reports_inches() {
            25.4
        } else {
            1.0
        };
        let mut table = read_points(&op.hash, &op.gcode, scale);
        table.homing = self.settings.homing_enabled();
        match op.goal {
            Goal::Read => self.events.push(Event::PointsRead(table)),
            Goal::Set { outcome, line, .. } => self.points_done(outcome, line, table),
            Goal::Zero(axes) => self.write_zero_line(axes, table.active),
        }
    }

    /// The active system as `scale` reads `gcode`, the answer of `$G`.
    fn active_of(&self, gcode: &str) -> Option<PointKey> {
        let scale = if self.settings.reports_inches() {
            25.4
        } else {
            1.0
        };
        read_points("", gcode, scale).active
    }

    /// `$G` before a write was answered: Zero writes the active system's line; a row write goes
    /// out unless the active system is unknown or the client meant another one, which is
    /// refused with words and only read.
    fn active_read(&mut self, mut op: Points) {
        let active = self.active_of(&op.gcode);
        op.gcode.clear();
        let Goal::Set {
            outcome,
            line,
            key,
            active_only,
        } = &mut op.goal
        else {
            if let Goal::Zero(axes) = op.goal {
                self.write_zero_line(axes, active);
            }
            return;
        };
        let refused = match active {
            None => Some(format!("{NO_ACTIVE}, not written.")),
            Some(found) if *active_only && found != *key => {
                Some(format!("{found} is active, not {key}: not written."))
            }
            Some(_) => None,
        };
        if let Some(text) = refused {
            *outcome = WriteOutcome::Refused { text };
            op.step = Step::Hash;
            self.continue_points(op, HASH_LINE);
            return;
        }
        let mut bytes = line.clone().into_bytes();
        bytes.push(b'\n');
        op.step = Step::Line;
        self.continue_points(op, &bytes);
    }

    fn write_zero_line(&mut self, axes: ZeroAxes, active: Option<PointKey>) {
        let Some(key) = active else {
            self.zero_refused();
            return;
        };
        if self.locked_points.contains(&key) {
            // A lock on the active system's key blocks the pad's Zero as it blocks a Set.
            self.notices
                .push(format!("Zero refused: {key} is locked at the connector"));
            self.events.push(Event::ZeroRefused(format!(
                "{key} is locked at the connector, locked, not changed."
            )));
            return;
        }
        let picked = match axes {
            ZeroAxes::Xy => AxesPick::XY,
            ZeroAxes::Z => AxesPick::Z,
        };
        let Ok(line) = point_line(key, PointSet::Here { axes: picked }) else {
            return;
        };
        let mut bytes = line.into_bytes();
        bytes.push(b'\n');
        if self.owed_bytes() + bytes.len() > self.rx_size {
            return;
        }
        self.out.extend_from_slice(&bytes);
        self.owed.push_back(Owed::Line(bytes.len()));
    }

    /// Zero without a `$G` answer: no line, the cause on the terminal and in the status.
    fn zero_refused(&mut self) {
        self.notices.push(format!("Zero refused: {NO_ACTIVE}"));
        self.events
            .push(Event::ZeroRefused(format!("{NO_ACTIVE}.")));
    }

    fn points_done(&mut self, outcome: WriteOutcome, line: String, points: PointsTable) {
        self.events.push(Event::PointsDone {
            outcome,
            line,
            points,
        });
    }

    /// Ends the operation without an answer from the controller: a read says why, a write is
    /// `Refused`, Zero names the cause on the terminal.
    fn points_fail(&mut self, goal: &Goal, sentence: &str) {
        match goal {
            Goal::Read => self.events.push(Event::PointsNotRead(sentence.to_owned())),
            Goal::Set { line, .. } => self.points_done(
                WriteOutcome::Refused {
                    text: sentence.to_owned(),
                },
                line.clone(),
                PointsTable::default(),
            ),
            Goal::Zero(_) => self.zero_refused(),
        }
    }

    /// A reset, an alarm or the lost link ended the operation.
    pub(super) fn end_points(&mut self, sentence: &str) {
        if let Some(op) = self.points.take() {
            self.points_fail(&op.goal, sentence);
        }
    }

    /// The limit of the step in flight passed.
    pub(super) fn points_time(&mut self, at: Duration) {
        if self.points.as_ref().is_some_and(|op| at >= op.deadline) {
            self.owed.retain(|o| !matches!(o, Owed::Points(_)));
            self.end_points(texts::POINTS_TIMEOUT);
        }
    }
}
