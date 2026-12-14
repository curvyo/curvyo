//! The test run as a pure state machine from events to actions.
//!
//! S4b-C4 and C6 to C10 of `specs/3q0n-machine-setup-and-jog` (ADR k08s decision 2). The session
//! feeds it what happened (a press, a write answered, the path ended, the state changed) and does
//! what it answers (write rows, move, cancel); the previous values live in the run only.

use crate::setup_assistant::Target;
use crate::setup_test_events::{
    CheckLine, Choice, Ending, Fact, Phase, Return, RunAction, RunEvent, Rung, WriteResult,
};
use crate::setup_test_levels::Level;

/// What a write is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Level,
    Back(Ending),
    Restore(Ending),
}

/// One test run of one profile; session state only.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // independent facts of the run, read one by one
pub struct TestRun {
    mill: bool,
    levels: Vec<Level>,
    above_cap: bool,
    before: Vec<(Target, f64)>,
    position_known: bool,
    ready: bool,
    checked: Vec<CheckLine>,
    phase: Phase,
    purpose: Purpose,
    stopping: bool,
    index: usize,
    returned: Option<Return>,
    ladder: Vec<Rung>,
    holds: bool,
    kept: bool,
    blocked: Option<Ending>,
    ending: Option<Ending>,
}

impl TestRun {
    /// A run over `levels` of a machine; `before` are the rows' values on the controller now
    /// (what Stop restores), `position_known` that the head's place is known (homed, travel
    /// known), `ready` that the machine stands in Idle or Ready.
    #[must_use]
    #[allow(clippy::fn_params_excessive_bools)] // four independent facts of the machine
    pub fn new(
        mill: bool,
        levels: Vec<Level>,
        above_cap: bool,
        before: Vec<(Target, f64)>,
        position_known: bool,
        ready: bool,
    ) -> Self {
        Self {
            mill,
            levels,
            above_cap,
            before,
            position_known,
            ready,
            checked: Vec::new(),
            phase: Phase::Setup,
            purpose: Purpose::Level,
            stopping: false,
            index: 0,
            returned: None,
            ladder: Vec::new(),
            holds: false,
            kept: false,
            blocked: None,
            ending: None,
        }
    }

    /// Takes the levels, the caps and the values from before the run of `fresh` (built from the
    /// latest read), keeping the ladder and the ticks. False, nothing taken, while a run is on
    /// or the controller holds a level of it.
    pub fn refresh_from(&mut self, fresh: &TestRun) -> bool {
        if !matches!(self.phase, Phase::Setup | Phase::Ended) || self.holds {
            return false;
        }
        self.mill = fresh.mill;
        self.levels.clone_from(&fresh.levels);
        self.above_cap = fresh.above_cap;
        self.before.clone_from(&fresh.before);
        self.position_known = fresh.position_known;
        true
    }

    /// Where the run stands.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The levels up to the cap.
    #[must_use]
    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    /// The index of the level that runs or ran last.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// The ladder: one rung per level tried.
    #[must_use]
    pub fn ladder(&self) -> &[Rung] {
        &self.ladder
    }

    /// The controller holds a level of this run that Stop or Keep has not settled.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.holds
    }

    /// How the last run ended.
    #[must_use]
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    /// The answer of the Return check of the current level.
    #[must_use]
    pub fn returned(&self) -> Option<Return> {
        self.returned
    }

    /// The values from before the run, for the rows of the levels.
    #[must_use]
    pub fn before(&self) -> &[(Target, f64)] {
        &self.before
    }

    /// Whether `line` is ticked.
    #[must_use]
    pub fn is_checked(&self, line: CheckLine) -> bool {
        self.checked.contains(&line)
    }

    /// The lines this run asks for (S4b-C4).
    #[must_use]
    pub fn lines(&self) -> Vec<CheckLine> {
        let mut lines = vec![CheckLine::Clear];
        if self.mill {
            lines.push(CheckLine::SpindleOff);
        }
        lines.push(CheckLine::HandOnStop);
        lines.push(CheckLine::Marked);
        if !self.position_known {
            lines.push(CheckLine::Fits);
        }
        lines
    }

    /// Why Run level 1 is not taken now, in words; `None` when it is.
    #[must_use]
    pub fn run_refusal(&self) -> Option<&'static str> {
        if !matches!(self.phase, Phase::Setup | Phase::Ended) {
            return Some("Running");
        }
        if self.levels.is_empty() {
            return Some("No level to run");
        }
        if self.holds {
            return Some("Restore previous values first");
        }
        if !self.ready {
            return Some("The machine is not ready");
        }
        if !self.lines().iter().all(|l| self.is_checked(*l)) {
            return Some("Not everything confirmed");
        }
        None
    }

    /// Why Faster is not offered now, in words; `None` when it is.
    #[must_use]
    pub fn faster_refusal(&self) -> Option<&'static str> {
        if self.phase != Phase::Answering || self.returned != Some(Return::Yes) {
            return Some("Not answered yet");
        }
        if let Some(Ending::Locked) = self.blocked {
            return Some("Locked at the connector");
        }
        if self.blocked.is_some() {
            return Some("The last level was not written");
        }
        if self.above_cap {
            return Some("Already above the assistant's highest value");
        }
        if self.index + 1 >= self.levels.len() {
            return Some("That is the highest the assistant goes");
        }
        None
    }

    fn stopped(&mut self, rung: Rung) {
        let open = |r: &&mut Rung| matches!(**r, Rung::Pending | Rung::Yes | Rung::NotSure);
        if let Some(r) = self.ladder.get_mut(self.index).filter(open) {
            *r = rung;
        }
    }

    fn end(&mut self, ending: Ending) -> Vec<RunAction> {
        self.phase = Phase::Ended;
        self.ending = Some(ending);
        self.checked.clear();
        self.stopping = false;
        vec![RunAction::End(ending)]
    }

    fn restore_rows(&self) -> Vec<(Target, f64)> {
        let rows: Vec<Target> = self
            .levels
            .first()
            .map(|l| l.values.iter().map(|v| v.0).collect())
            .unwrap_or_default();
        self.before
            .iter()
            .filter(|(t, _)| rows.contains(t))
            .copied()
            .collect()
    }

    fn write(&mut self, purpose: Purpose, rows: Vec<(Target, f64)>) -> Vec<RunAction> {
        if rows.is_empty() {
            return match purpose {
                Purpose::Level => Vec::new(),
                Purpose::Back(e) | Purpose::Restore(e) => {
                    self.holds = false;
                    self.end(e)
                }
            };
        }
        self.phase = Phase::Writing;
        self.purpose = purpose;
        vec![RunAction::Write(rows)]
    }

    /// Stop, a Hold or Alarm, a lost focus, the path stopped by the connector.
    fn stop(&mut self, cancel: bool) -> Vec<RunAction> {
        match self.phase {
            Phase::Setup | Phase::Ended => Vec::new(),
            Phase::Writing => {
                if self.purpose == Purpose::Level {
                    self.stopping = true;
                }
                Vec::new()
            }
            Phase::Moving | Phase::Answering => {
                let mut actions = Vec::new();
                if self.phase == Phase::Moving && cancel {
                    actions.push(RunAction::Cancel);
                }
                self.stopped(Rung::Stopped);
                if self.holds && !self.kept {
                    let rows = self.restore_rows();
                    actions.extend(self.write(Purpose::Restore(Ending::Stopped), rows));
                } else {
                    actions.extend(self.end(Ending::Stopped));
                }
                actions
            }
        }
    }

    fn slower(&mut self, ending: Ending) -> Vec<RunAction> {
        let rows = if self.index == 0 {
            self.restore_rows()
        } else {
            self.levels[self.index - 1].values.clone()
        };
        self.write(Purpose::Back(ending), rows)
    }

    fn written(&mut self, result: &WriteResult) -> Vec<RunAction> {
        let went = match *result {
            WriteResult::Ok => true,
            WriteResult::Locked { any_written } | WriteResult::Refused { any_written } => {
                any_written
            }
            WriteResult::Failed => self.purpose == Purpose::Level,
        };
        match self.purpose {
            Purpose::Level => {
                self.holds |= went;
                if self.stopping {
                    self.stopped(Rung::Stopped);
                    if self.holds {
                        let rows = self.restore_rows();
                        return self.write(Purpose::Restore(Ending::Stopped), rows);
                    }
                    return self.end(Ending::Stopped);
                }
                match result {
                    WriteResult::Ok => {
                        self.phase = Phase::Moving;
                        vec![RunAction::Move]
                    }
                    WriteResult::Failed => self.end(Ending::Lost),
                    WriteResult::Locked { .. } | WriteResult::Refused { .. } => {
                        let ending = if matches!(result, WriteResult::Locked { .. }) {
                            Ending::Locked
                        } else {
                            Ending::Refused
                        };
                        self.step_failed(ending)
                    }
                }
            }
            Purpose::Back(ending) => match result {
                WriteResult::Ok => {
                    self.holds = false;
                    self.end(ending)
                }
                WriteResult::Failed => self.end(Ending::Lost),
                WriteResult::Locked { .. } => self.end(Ending::Locked),
                WriteResult::Refused { .. } => self.end(Ending::Refused),
            },
            Purpose::Restore(ending) => match result {
                WriteResult::Ok => {
                    self.holds = false;
                    self.end(ending)
                }
                _ => self.end(Ending::RestoreFailed),
            },
        }
    }

    /// A level could not be written: back to the answers of the level before, or the end.
    fn step_failed(&mut self, ending: Ending) -> Vec<RunAction> {
        self.ladder.pop();
        if self.index == 0 {
            return self.end(ending);
        }
        self.index -= 1;
        self.returned = Some(Return::Yes);
        self.phase = Phase::Answering;
        self.blocked = Some(ending);
        self.ending = Some(ending);
        vec![RunAction::End(ending)]
    }

    fn answer(&mut self, choice: Choice) -> Vec<RunAction> {
        if self.phase != Phase::Answering {
            return Vec::new();
        }
        match (choice, self.returned) {
            (Choice::Faster, Some(Return::Yes)) if self.faster_refusal().is_none() => {
                self.index += 1;
                self.returned = None;
                self.blocked = None;
                self.ladder.push(Rung::Pending);
                let rows = self.levels[self.index].values.clone();
                self.write(Purpose::Level, rows)
            }
            (Choice::Keep, Some(Return::Yes | Return::NotSure)) => {
                self.kept = true;
                self.holds = false;
                self.end(Ending::Kept)
            }
            (Choice::Slower, Some(Return::Yes)) => self.slower(Ending::Slower),
            (Choice::RunAgain, Some(Return::NotSure)) => {
                self.returned = None;
                self.phase = Phase::Moving;
                if let Some(r) = self.ladder.get_mut(self.index) {
                    *r = Rung::Pending;
                }
                vec![RunAction::Move]
            }
            _ => Vec::new(),
        }
    }

    fn start(&mut self) -> Vec<RunAction> {
        if self.run_refusal().is_some() {
            return Vec::new();
        }
        self.index = 0;
        self.returned = None;
        self.blocked = None;
        self.ending = None;
        self.kept = false;
        self.stopping = false;
        self.ladder = vec![Rung::Pending];
        let rows = self.levels[0].values.clone();
        self.write(Purpose::Level, rows)
    }

    fn return_check(&mut self, answer: Return) -> Vec<RunAction> {
        if self.phase != Phase::Answering || self.returned.is_some() {
            return Vec::new();
        }
        let rung = match answer {
            Return::Yes => Rung::Yes,
            Return::No => Rung::No,
            Return::NotSure => Rung::NotSure,
        };
        if let Some(r) = self.ladder.get_mut(self.index) {
            *r = rung;
        }
        self.returned = Some(answer);
        if answer == Return::No {
            return self.slower(Ending::LostStep);
        }
        Vec::new()
    }
}

/// Takes `event`: the state changes (or not, when the event is refused) and the actions follow.
pub fn step(run: &mut TestRun, event: RunEvent) -> Vec<RunAction> {
    match event {
        RunEvent::Confirm(line, on) => {
            if matches!(run.phase, Phase::Setup | Phase::Ended) && run.lines().contains(&line) {
                run.checked.retain(|l| *l != line);
                if on {
                    run.checked.push(line);
                }
            }
            Vec::new()
        }
        RunEvent::RunLevel => run.start(),
        RunEvent::Written(result) if run.phase == Phase::Writing => run.written(&result),
        RunEvent::PathEnded if run.phase == Phase::Moving => {
            run.phase = Phase::Answering;
            Vec::new()
        }
        RunEvent::Written(_) | RunEvent::PathEnded => Vec::new(),
        RunEvent::PathStopped => run.stop(false),
        RunEvent::ReturnCheck(answer) => run.return_check(answer),
        RunEvent::Answer(choice) => run.answer(choice),
        RunEvent::Stop | RunEvent::FocusLost => run.stop(true),
        RunEvent::StateChanged(fact) => {
            run.ready = fact == Fact::Ready;
            if matches!(fact, Fact::Hold | Fact::Alarm) {
                run.stop(true)
            } else {
                Vec::new()
            }
        }
        RunEvent::Lost => match run.phase {
            Phase::Setup | Phase::Ended => Vec::new(),
            _ => {
                // A write in flight may have gone through: the level counts as held.
                run.holds |= run.phase == Phase::Writing && run.purpose == Purpose::Level;
                run.stopped(Rung::Stopped);
                run.end(Ending::Lost)
            }
        },
        RunEvent::Restore => match run.phase {
            Phase::Ended if run.holds => {
                let rows = run.restore_rows();
                run.write(Purpose::Restore(Ending::Restored), rows)
            }
            Phase::Moving | Phase::Answering => run.stop(true),
            _ => Vec::new(),
        },
    }
}

#[cfg(test)]
#[path = "setup_test_run_tests.rs"]
mod tests;
