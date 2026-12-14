//! The arm of the connector's input hook: while it is not armed, nothing the hook sends moves the
//! machine (`specs/3q0n` S6-C3 to S6-C6, ADR 2sak decision 5). Memory only, never persisted.

use super::{Machine, Output};
use crate::jog_arm::ArmClock;
use crate::message::{ErrorCode, Message};

/// Why the input hook is no longer armed (the word `admin.log` writes after `jog-disarmed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookDisarmCause {
    /// `curvyoctl jog disarm`.
    Command,
    /// Ten minutes without a jog.
    Expired,
    /// A job started, Hold, an alarm, a door or a lost controller.
    State,
    /// The controller reset (its position is not trusted any more).
    Reset,
    /// The hook's connection ended: the device was unplugged or the program stopped.
    DeviceGone,
}

impl HookDisarmCause {
    /// The word for `admin.log`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Expired => "expired",
            Self::State => "state",
            Self::Reset => "reset",
            Self::DeviceGone => "device-gone",
        }
    }
}

/// An armed input hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HookArm {
    clock: ArmClock,
    by: String,
}

/// Whether `message` moves the head or changes the work zero: what an unarmed hook may not send.
fn moves(message: &Message) -> bool {
    matches!(
        message,
        Message::Jog { .. }
            | Message::JogBy { .. }
            | Message::JogKeep
            | Message::MovePath { .. }
            | Message::Probe { .. }
            | Message::GoToPoint { .. }
            | Message::SetZero { .. }
    )
}

impl Machine {
    /// `ArmJog` took: the hook may move until it idles.
    pub(super) fn arm_hook(&mut self, by: String, out: &mut Output) {
        self.hook_arm = Some(HookArm {
            clock: ArmClock::arm(self.now),
            by,
        });
        out.messages.push(self.status());
    }

    /// The hook is disarmed for `cause`; nothing happens when it was not armed.
    pub(super) fn disarm_hook(&mut self, cause: HookDisarmCause, out: &mut Output) {
        if self.hook_arm.take().is_none() {
            return;
        }
        out.disarmed = Some(cause);
        if self.jog.as_ref().is_some_and(|run| run.by_hook) {
            self.cancel_jog(false, out);
        }
        out.messages.push(self.status());
    }

    /// The idle time of an arm is over at `now`.
    pub(super) fn hook_clock(&mut self, now: std::time::Duration, out: &mut Output) {
        if self.hook_arm.as_ref().is_some_and(|a| a.clock.expired(now)) {
            self.disarm_hook(HookDisarmCause::Expired, out);
        }
    }

    /// An unarmed input hook's move gets `NotArmed` and changes nothing; an armed one's renews
    /// the clock. True when it was refused.
    pub(super) fn hook_refused(
        &mut self,
        message: &Message,
        peer: &super::Peer,
        out: &mut Output,
    ) -> bool {
        if !peer.hook || !moves(message) {
            return false;
        }
        self.hook_clock(self.now, out);
        let now = self.now;
        if let Some(arm) = self.hook_arm.as_mut() {
            arm.clock.touch(now);
            return false;
        }
        Self::error(
            out,
            ErrorCode::NotArmed,
            "The jog device is not armed: run curvyoctl jog arm at the connector.",
        );
        true
    }

    /// `JogArm` as it stands.
    #[must_use]
    pub fn jog_arm(&self) -> Message {
        match &self.hook_arm {
            Some(arm) => Message::JogArm {
                armed: true,
                remaining_s: Some(
                    u32::try_from(arm.clock.remaining(self.now).as_secs()).unwrap_or(u32::MAX),
                ),
                by: Some(arm.by.clone()),
            },
            None => Message::JogArm {
                armed: false,
                remaining_s: None,
                by: None,
            },
        }
    }
}
