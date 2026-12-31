//! `curvyoctl jog arm|disarm|status`: the connector's jog device may move the machine only while
//! it is armed, and only `curvyoctl` on the connector's own computer arms it (`specs/3q0n` S6-C7,
//! ADR 2sak decision 6).

use curvyo_connector_core::{ErrorCode, Message};

use crate::connect::{self, refusal};
use crate::context::Context;
use crate::error::CtlError;
use crate::help::usage_of;

/// What `jog` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JogVerb {
    /// `arm`.
    Arm,
    /// `disarm`.
    Disarm,
    /// `status`.
    Status,
}

impl JogVerb {
    /// The verb a line names.
    ///
    /// # Errors
    /// A usage error.
    pub fn parse(words: &[String]) -> Result<Self, CtlError> {
        let usage = |text: &str| CtlError::Usage {
            text: text.to_owned(),
            usage: usage_of("jog"),
        };
        match words {
            [] => Err(usage("jog needs arm, disarm or status")),
            [word] => match word.as_str() {
                "arm" => Ok(Self::Arm),
                "disarm" => Ok(Self::Disarm),
                "status" => Ok(Self::Status),
                other => Err(usage(&format!("unknown jog verb {other}"))),
            },
            [_, extra, ..] => Err(usage(&format!("unexpected argument {extra}"))),
        }
    }
}

/// "9:41" for a number of seconds.
fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// `jog <verb>`.
///
/// # Errors
/// The refusal in words: not an owner, not on the connector's own computer, no answer.
pub fn jog(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    verb: JogVerb,
) -> Result<String, CtlError> {
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    let who = owner.entry.name.clone();
    let message = match verb {
        JogVerb::Arm => Message::ArmJog,
        JogVerb::Disarm => Message::DisarmJog,
        JogVerb::Status => Message::GetJogArm,
    };
    match connect::request(&mut owner.connection, &message, &who)? {
        Message::JogArm {
            armed: true,
            remaining_s,
            by,
        } => Ok(format!(
            "Jog device armed by {}, disarms in {} without a jog\n",
            by.unwrap_or_default(),
            clock(remaining_s.unwrap_or(0))
        )),
        Message::JogArm { armed: false, .. } => Ok("Jog device not armed\n".to_owned()),
        Message::Error {
            code: ErrorCode::ArmLocalOnly,
            ..
        } => Err(CtlError::refused(format!(
            "{who} is armed only on its own computer: run curvyoctl jog arm there"
        ))),
        Message::Error { code, .. } => Err(refusal(code, &who, &owner.connection.greeting.version)),
        other => Err(CtlError::refused(format!("{who} refused: {other:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s6_c10_the_verbs_parse_and_the_rest_is_a_usage_error() {
        let words = |text: &str| {
            text.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(JogVerb::parse(&words("arm")).unwrap(), JogVerb::Arm);
        assert_eq!(JogVerb::parse(&words("disarm")).unwrap(), JogVerb::Disarm);
        assert_eq!(JogVerb::parse(&words("status")).unwrap(), JogVerb::Status);
        for bad in ["", "go", "arm now"] {
            assert_eq!(
                JogVerb::parse(&words(bad)).unwrap_err().exit_code(),
                2,
                "{bad}"
            );
        }
        assert_eq!(clock(581), "9:41");
    }
}
