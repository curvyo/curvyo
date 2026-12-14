//! The failures of a controller's changer, from the controller's words (`specs/3q0n` slice 9,
//! ADR qyhc decision 3).
//!
//! ASSUMPTION, NOT VERIFIED: nothing here has been seen from a real or simulated grblHAL changer.
//! The ADR lists them as assumptions to check on the machine simulator (issue #55, SIM-T4):
//! that an ATC comes from a plugin or a `tc.macro` file, that its failures arrive as `error:` or
//! `ALARM:` lines with a text, and what that text says for an empty pocket and a tool that did not
//! leave the spindle. Only `ALARM:4` and `ALARM:5` are GRBL 1.1's documented probe alarms. The
//! table is ours to fill from SIM-T4; until then an unknown text is [`Failure::ChangerStopped`],
//! which offers Stop only. These are unit-tested as our parsing, not as controller behaviour.

use super::view::Failure;
use crate::millimetres::Millimetres;

/// What the controller said and where it stands, in the words the table matches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangerContext<'a> {
    /// The T number the change picks.
    pub tool: u32,
    /// The sensor's machine X and Y, when the description names it.
    pub sensor: Option<[Millimetres; 2]>,
    /// The controller's line: `error:..` or `ALARM:..` with its text.
    pub text: &'a str,
}

/// The failure of a changer line that failed.
#[must_use]
pub fn classify(ctx: ChangerContext<'_>) -> Failure {
    let lower = ctx.text.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if has(&["alarm:4", "alarm:5"])
        || (has(&["sensor", "probe"]) && has(&["not triggered", "no contact", "not found"]))
    {
        let at = ctx.sensor.unwrap_or([Millimetres(0.0); 2]);
        return Failure::SensorNotTriggered {
            text: ctx.text.to_owned(),
            at,
        };
    }
    if has(&["pocket"]) && has(&["empty", "no tool", "missing"]) {
        return Failure::PocketEmpty { tool: ctx.tool };
    }
    if has(&[
        "not released",
        "did not release",
        "still in spindle",
        "drawbar",
    ]) && has(&["fail", "not", "error"])
    {
        return Failure::ToolNotReleased;
    }
    Failure::ChangerStopped {
        text: ctx.text.to_owned(),
    }
}
