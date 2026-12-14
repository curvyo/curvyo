//! The vocabulary of a test run: lines, events, actions, endings, phases.
//!
//! S4b-C4 and C6 to C10 of `specs/3q0n-machine-setup-and-jog` (ADR k08s decision 2); the machine
//! that takes them is `setup_test_run`.

use crate::setup_assistant::Target;

/// One line of the safety checklist (S4b-C4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckLine {
    /// Nothing is in the pattern's area.
    Clear,
    /// The spindle is off and Z is at the top (a mill).
    SpindleOff,
    /// A hand is on the emergency stop.
    HandOnStop,
    /// The start point is marked on the machine.
    Marked,
    /// The pattern fits from where the head stands (only while the position is unknown).
    Fits,
}

/// What the maker answers after a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Write and run the next level.
    Faster,
    /// End the run; the level stays.
    Keep,
    /// Go back one level and end.
    Slower,
    /// Run the same level again, nothing written.
    RunAgain,
}

/// The answer of the Return check: did the head come back to the mark?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Return {
    /// Yes.
    Yes,
    /// No: a lost step, which acts as Slower for the level.
    No,
    /// Not sure: the same level again or Keep, never Faster.
    NotSure,
}

/// What the machine's state is (only the facts the run needs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    /// Idle or Ready: a run may start and a path may move.
    Ready,
    /// Anything else that forbids a start (a job, homing, jogging).
    Busy,
    /// Feed hold or door: ends a run.
    Hold,
    /// Alarm: ends a run.
    Alarm,
}

/// How the connector answered a write of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteResult {
    /// Every row was written.
    Ok,
    /// A locked row was skipped.
    Locked {
        /// Whether any other row of the write went through.
        any_written: bool,
    },
    /// The controller refused a row.
    Refused {
        /// Whether any row went through before the refusal.
        any_written: bool,
    },
    /// No answer: the link failed during the write.
    Failed,
}

/// What the run's events are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEvent {
    /// A checklist line is ticked or cleared.
    Confirm(CheckLine, bool),
    /// Run level 1: write it and run the pattern.
    RunLevel,
    /// The write the run asked for was answered.
    Written(WriteResult),
    /// The pattern ended by itself.
    PathEnded,
    /// The path was refused or stopped by the connector, not by the run.
    PathStopped,
    /// The maker answers the Return check.
    ReturnCheck(Return),
    /// The maker presses Faster, Keep, Slower or Run again.
    Answer(Choice),
    /// Stop on screen.
    Stop,
    /// The pane lost the focus.
    FocusLost,
    /// The machine's state changed.
    StateChanged(Fact),
    /// The connection is lost.
    Lost,
    /// Restore previous values.
    Restore,
}

/// What the session has to do.
#[derive(Debug, Clone, PartialEq)]
pub enum RunAction {
    /// Write these rows through the settings Write; the answer is [`RunEvent::Written`].
    Write(Vec<(Target, f64)>),
    /// Send the pattern.
    Move,
    /// Cancel the jog (`0x85`) and wait until the machine stands, before any write.
    Cancel,
    /// The run is over.
    End(Ending),
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Keep: the level stays.
    Kept,
    /// Slower: the level before stays.
    Slower,
    /// The Return check said No: acted as Slower.
    LostStep,
    /// Stop (or a Hold, an Alarm, a lost focus): the earlier values were restored.
    Stopped,
    /// A locked row stopped the stepping.
    Locked,
    /// The controller refused a row.
    Refused,
    /// The connection was lost; nothing was restored.
    Lost,
    /// Restore previous values was done.
    Restored,
    /// The restore did not go through.
    RestoreFailed,
}

/// Where the run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Before a run: the checklist is being confirmed.
    Setup,
    /// A write is on its way.
    Writing,
    /// The pattern runs.
    Moving,
    /// A level ran: the Return check and the choice.
    Answering,
    /// The run is over (the ladder stays until the next run).
    Ended,
}

/// What the ladder says of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rung {
    /// Not answered yet.
    Pending,
    /// The head came back.
    Yes,
    /// A lost step.
    No,
    /// Not sure.
    NotSure,
    /// The run stopped on it.
    Stopped,
}
