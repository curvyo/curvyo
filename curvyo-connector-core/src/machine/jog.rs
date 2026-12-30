//! How the job machine takes jog messages and jog events, and the dead-man clock
//! (`specs/0118` criteria 8, 10, 18, 19; adrs J3 to J5; `specs/3q0n` S4-C7).

use std::time::Duration;

use super::{BUSY_WORDS, ControllerCommand, Machine, Output, Peer};
use crate::jog::{Feed, JOG_DEAD_MAN, JogAxis, JogDirection};
use crate::message::{ErrorCode, Message, State};
use crate::millimetres::Millimetres;

/// The jog the controller runs, as the machine tracks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JogRun {
    /// A continuous jog that lives on keep-alives: the client whose keep-alives and release
    /// count (`specs/3q0n` S4-C7).
    hold: Option<Peer>,
    /// When a hold without a keep-alive is cancelled.
    deadline: Option<Duration>,
    /// Steps given to the controller: the one that runs and at most one queued behind it.
    steps: u8,
    /// The cancel was given; the machine waits for the controller to stand.
    cancelling: bool,
    /// The input hook started it: a disarm cancels it (S6-C5, C6).
    pub(super) by_hook: bool,
}

impl JogRun {
    /// A path run held by `peer`: it lives on keep-alives like a held jog.
    pub(super) fn held_by(peer: &Peer, now: Duration) -> Self {
        Self {
            hold: Some(peer.clone()),
            deadline: Some(now + JOG_DEAD_MAN),
            steps: 1,
            cancelling: false,
            by_hook: peer.hook,
        }
    }
}

impl Machine {
    /// `Jog`, `JogKeep` or `JogStop` from the client `peer`. While a hold runs, only its own
    /// client's messages count; another client's are refused and change nothing (S4-C7).
    pub(super) fn jog_message(&mut self, message: &Message, peer: &Peer, out: &mut Output) {
        if self.held_by_another(peer) {
            Self::error(out, ErrorCode::WrongState, "Another client holds the jog.");
            return;
        }
        match *message {
            Message::Jog {
                axis,
                direction,
                step,
                hold,
            } => self.jog(
                axis,
                direction,
                (step.distance(), step.feed()),
                hold,
                peer,
                out,
            ),
            Message::JogBy {
                axis,
                direction,
                distance,
                feed,
                hold,
            } => self.jog(axis, direction, (distance, feed), hold, peer, out),
            Message::JogKeep => {
                let now = self.now;
                if let Some(run) = self
                    .jog
                    .as_mut()
                    .filter(|r| r.hold.is_some() && !r.cancelling)
                {
                    run.deadline = Some(now + JOG_DEAD_MAN);
                }
            }
            // A release that arrives after the jog ended changes nothing (criterion 18).
            Message::JogStop => self.cancel_jog(false, out),
            _ => {}
        }
    }

    /// Whether a hold runs that another client than `peer` started.
    fn held_by_another(&self, peer: &Peer) -> bool {
        self.jog.as_ref().is_some_and(|run| {
            !run.cancelling && run.hold.as_ref().is_some_and(|holder| holder != peer)
        })
    }

    pub(super) fn refusal(&self) -> Option<String> {
        let busy_word = self
            .word
            .as_deref()
            .filter(|word| BUSY_WORDS.contains(word))
            .map(|word| format!("Controller state: {word}."));
        match self.state {
            State::Idle | State::Ready | State::Done { .. } => busy_word,
            // GRBL stands Idle in a tool change's hold and takes jogs (`specs/0161` 99).
            State::Paused if self.in_change_hold() => busy_word,
            State::Alarm => Some("Alarm.".to_owned()),
            State::Homing => Some("Homing.".to_owned()),
            State::Running | State::Paused => Some("A job is running.".to_owned()),
            State::Receiving => Some("A job is arriving.".to_owned()),
            State::AwaitingLocalStart => Some(self.waiting_words().to_owned()),
            State::Framing => Some("Framing.".to_owned()),
            State::Focusing => Some("Focus point.".to_owned()),
            State::Pulsing => Some("Pulse.".to_owned()),
            State::NoController => Some("No controller.".to_owned()),
            State::Jogging => None,
        }
    }

    fn jog(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        (distance, feed): (Millimetres, Feed),
        hold: bool,
        peer: &Peer,
        out: &mut Output,
    ) {
        if let Some(message) = self.refusal() {
            Self::error(out, ErrorCode::WrongState, &message);
            return;
        }
        if self.state == State::Jogging {
            self.jog_while_jogging(axis, direction, (distance, feed), hold, out);
            return;
        }
        self.motion_from = self.state;
        if hold {
            out.commands.push(ControllerCommand::JogHold {
                axis,
                direction,
                feed,
                homed: self.homed,
            });
        } else {
            out.commands.push(ControllerCommand::Jog {
                axis,
                direction,
                distance,
                feed,
                homed: self.homed,
            });
        }
        self.jog = Some(JogRun {
            hold: hold.then(|| peer.clone()),
            deadline: hold.then_some(self.now + JOG_DEAD_MAN),
            steps: 1,
            cancelling: false,
            by_hook: peer.hook,
        });
        self.set(State::Jogging, out);
    }

    /// A press during a jog: one more step is taken once, a held press or more steps are dropped
    /// (criterion 19; the hub answers with the status).
    fn jog_while_jogging(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        (distance, feed): (Millimetres, Feed),
        hold: bool,
        out: &mut Output,
    ) {
        let homed = self.homed;
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        if hold || run.hold.is_some() || run.cancelling || run.steps >= 2 {
            return;
        }
        run.steps += 1;
        out.commands.push(ControllerCommand::Jog {
            axis,
            direction,
            distance,
            feed,
            homed,
        });
    }

    /// Ends the jog now: without confirmation the machine is back at once, with it the machine
    /// waits for the controller to stand (`JogEnded`); `show` makes the wait read "Stopping".
    pub(super) fn cancel_jog(&mut self, show: bool, out: &mut Output) {
        let Some(run) = self.jog.as_mut().filter(|r| !r.cancelling) else {
            return;
        };
        run.cancelling = true;
        run.deadline = None;
        out.commands.push(ControllerCommand::JogCancel);
        if self.confirm {
            if show {
                self.stop_pending = true;
            }
            out.messages.push(self.status());
        } else {
            self.end_jog(None, out);
        }
    }

    /// The controller reports a state outside the jog (a door, check mode, sleep, a homing
    /// cycle): any jog ends at once with the cancel, and the state names the cause (S4-C7).
    pub(super) fn word_during_jog(&mut self, out: &mut Output) {
        let Some(word) = self.word.clone().filter(|_| self.state == State::Jogging) else {
            return;
        };
        if self.jog.as_ref().is_some_and(|r| !r.cancelling) {
            out.commands.push(ControllerCommand::JogCancel);
        }
        self.end_jog(Some(format!("Jog stopped: controller state {word}.")), out);
    }

    /// An alarm during a jog: the cancel goes out once, for a line the controller may still hold.
    pub(super) fn cancel_jog_for_alarm(&mut self, out: &mut Output) {
        if self.state == State::Jogging && self.jog.as_ref().is_some_and(|r| !r.cancelling) {
            out.commands.push(ControllerCommand::JogCancel);
        }
    }

    /// Back to the state the jog started from (`Idle`, `Ready` with the kept job, or `Done`).
    pub(super) fn end_jog(&mut self, detail: Option<String>, out: &mut Output) {
        self.jog = None;
        let back = match self.motion_from {
            State::Ready | State::Done { .. } if self.held.is_none() => State::Idle,
            state @ (State::Ready | State::Done { .. }) => state,
            State::Paused if self.in_change_hold() => State::Paused,
            _ => State::Idle,
        };
        match detail {
            Some(detail) => self.set_with(back, detail, false, out),
            None => self.set(back, out),
        }
    }

    /// The clock: a hold whose keep-alive is late is cancelled (criterion 18).
    pub(super) fn on_clock(&mut self, now: Duration, out: &mut Output) {
        self.now = now;
        self.hook_clock(now, out);
        self.pulse_clock(now, out);
        self.frame_loop_clock(now, out);
        let late = self
            .jog
            .as_ref()
            .is_some_and(|r| r.deadline.is_some_and(|deadline| now >= deadline));
        if late {
            self.cancel_jog(false, out);
        }
    }

    /// `JogEnded`, `JogFailed`, a confirmed stop or a reset while jogging.
    pub(super) fn on_jogging(&mut self, event: super::Event, out: &mut Output) {
        match event {
            super::Event::JogEnded | super::Event::Stopped | super::Event::ControllerReset => {
                self.end_jog(None, out);
            }
            super::Event::JogFailed { detail } => self.end_jog(Some(detail), out),
            _ => {}
        }
    }

    /// The positions of a report; the status goes out when one changed.
    pub(super) fn on_machine_position(
        &mut self,
        machine: Option<[Millimetres; 3]>,
        offset: Option<[Millimetres; 3]>,
        out: &mut Output,
    ) {
        let before = (self.mpos, self.wco);
        self.mpos = machine.or(self.mpos);
        self.wco = offset.or(self.wco);
        self.prove_restored(machine);
        if before != (self.mpos, self.wco) {
            out.messages.push(self.status());
        }
    }
}
