//! How the job machine takes `SetZero` and the hold at a tool change, through which a jog, Zero
//! and Home are taken (`specs/0161-cnc-output` criteria 97, 99; adrs CN40, CN41).

use super::{BUSY_WORDS, ControllerCommand, Machine, Output};
use crate::jog::ZeroAxes;
use crate::message::{ErrorCode, State};

/// The comment of the tool change whose `M0` is the line after `answered` lines of `text`: the
/// line before it without its brackets and a closing full stop ("Tool change: T2 Drill 3 mm"),
/// empty when that line is no comment.
#[must_use]
pub fn change_comment(text: &str, answered: u32) -> String {
    let answered = usize::try_from(answered).unwrap_or(usize::MAX);
    answered
        .checked_sub(1)
        .and_then(|before| text.lines().nth(before))
        .map(str::trim)
        // A `(comment)`, or a `;comment` as the Smoothieware and Duet dialects write it.
        .and_then(|line| {
            line.strip_prefix('(')
                .and_then(|line| line.strip_suffix(')'))
                .or_else(|| line.strip_prefix(';'))
        })
        .map(|comment| comment.trim().trim_end_matches('.').to_owned())
        .unwrap_or_default()
}

impl Machine {
    /// Whether the job holds at a tool change (also while a jog or Home of the hold runs).
    pub(super) fn in_change_hold(&self) -> bool {
        self.change_hold.is_some()
    }

    /// What `Status.tool_change` carries.
    pub(super) fn shown_tool_change(&self) -> Option<String> {
        self.change_hold.clone()
    }

    /// The controller holds the job at a tool change's `M0`: `Running` becomes `Paused` with the
    /// comment before the `M0` (criterion 99).
    pub(super) fn on_change_held(&mut self, out: &mut Output) {
        let comment = self
            .held
            .as_ref()
            .map(|h| change_comment(&h.job.text, h.line))
            .unwrap_or_default();
        self.hold_at_change(comment, out);
    }

    /// The hold at a tool change shows `comment` as its words.
    pub(super) fn hold_at_change(&mut self, comment: String, out: &mut Output) {
        if self.state != State::Running || self.stop_pending {
            return;
        }
        self.change_hold = Some(comment);
        let answered = self.held.as_ref().map_or(0, |h| h.line);
        self.set(State::Paused, out);
        self.guide_hold_reached(answered, out);
    }

    /// `SetZero`: written in the states a jog is taken in (`specs/0118` criterion 8) and during
    /// the hold at a tool change, refused with the cause otherwise. Nothing moves, so the state
    /// stays; the new work position comes with the next report.
    pub(super) fn set_zero(&mut self, axes: ZeroAxes, out: &mut Output) {
        let busy_word = self
            .word
            .as_deref()
            .filter(|word| BUSY_WORDS.contains(word))
            .map(|word| format!("Controller state: {word}."));
        let refusal = match self.state {
            State::Idle | State::Ready | State::Done { .. } => busy_word,
            State::Paused if self.in_change_hold() => busy_word,
            State::Alarm => Some("Alarm.".to_owned()),
            State::Homing => Some("Homing.".to_owned()),
            State::Jogging => Some("Jogging.".to_owned()),
            State::Running | State::Paused => Some("A job is running.".to_owned()),
            State::Receiving => Some("A job is arriving.".to_owned()),
            State::AwaitingLocalStart => Some(self.waiting_words().to_owned()),
            State::Framing => Some("Framing.".to_owned()),
            State::Focusing => Some("Focus point.".to_owned()),
            State::Pulsing => Some("Pulse.".to_owned()),
            State::NoController => Some("No controller.".to_owned()),
        };
        if let Some(message) = refusal {
            Self::error(out, ErrorCode::WrongState, &message);
            return;
        }
        if axes == ZeroAxes::Z {
            self.note_z_write();
        }
        out.commands.push(ControllerCommand::SetZero { axes });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c99_the_comment_is_the_line_before_the_m0() {
        let job = "G0 Z30\n(Tool change: T2 Drill 3 mm.)\nM0\nM3 S12000\n";
        assert_eq!(change_comment(job, 2), "Tool change: T2 Drill 3 mm");
        assert_eq!(change_comment(job, 1), "");
        assert_eq!(change_comment(job, 0), "");
        assert_eq!(change_comment(job, 9), "");
    }

    #[test]
    fn s3j_c5_a_semicolon_comment_before_a_pause_word_is_read_too() {
        let text = "G21\n;Tool change: T3 Drill\nM600\nG0 X1\n";
        assert_eq!(change_comment(text, 2), "Tool change: T3 Drill");
        assert_eq!(change_comment(text, 3), "");
    }
}
