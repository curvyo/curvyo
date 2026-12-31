//! `curvyoctl tools print|apply`: moves the machine's tool table between a connector and a JSON
//! file (`specs/cac8` slice 4, C37, ADR nht4 decision 7).

use std::path::{Path, PathBuf};

use curvyo_connector_core::{ErrorCode, Message};
use curvyo_connector_io::client::ClientError;
use curvyo_connector_io::job_send::ConfigWrite;

use crate::connect::{self, Owner, client_error, refusal};
use crate::context::Context;
use crate::error::CtlError;
use crate::help::usage_of;

/// What `tools` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolsVerb {
    /// `print`.
    Print,
    /// `apply <file>`.
    Apply(PathBuf),
}

impl ToolsVerb {
    /// The verb a line names.
    ///
    /// # Errors
    /// A usage error.
    pub fn parse(words: &[String]) -> Result<Self, CtlError> {
        let usage = |text: &str| CtlError::Usage {
            text: text.to_owned(),
            usage: usage_of("tools"),
        };
        match words {
            [verb] if verb == "print" => Ok(Self::Print),
            [verb, file] if verb == "apply" => Ok(Self::Apply(PathBuf::from(file))),
            [verb] if verb == "apply" => Err(usage("tools apply needs <file>")),
            [verb, extra, ..] if verb == "print" => {
                Err(usage(&format!("unexpected argument {extra}")))
            }
            [verb, _, extra, ..] if verb == "apply" => {
                Err(usage(&format!("unexpected argument {extra}")))
            }
            [] => Err(usage("tools needs print or apply")),
            [other, ..] => Err(usage(&format!("unknown tools verb {other}"))),
        }
    }
}

/// The table and its `base` the connector holds, `None` for both while it holds none.
fn held(owner: &mut Owner) -> Result<(Option<serde_json::Value>, Option<String>), CtlError> {
    let who = owner.entry.name.clone();
    let answer = owner
        .connection
        .tool_table_get()
        .map_err(|e| client_error(e, &who, &owner.entry.address))?;
    match answer {
        Ok(Message::ToolTable { table, base }) => Ok((table, base)),
        Ok(other) => Err(CtlError::refused(format!("{who} refused: {other:?}"))),
        Err(code) => Err(refusal(code, &who, &owner.connection.greeting.version)),
    }
}

/// The words of a refused or stale store (UX notes 11.11).
fn stored(write: ConfigWrite, who: &str, version: &str) -> Result<(), CtlError> {
    match write {
        ConfigWrite::Stored(_) => Ok(()),
        ConfigWrite::Invalid(message) => Err(CtlError::refused(message)),
        ConfigWrite::Changed(_) => Err(CtlError::refused(
            "Changed by another owner. Nothing was stored.",
        )),
        ConfigWrite::Refused(ErrorCode::OwnerRequired) => Err(CtlError::refused("Owner required")),
        ConfigWrite::Refused(code) => Err(refusal(code, who, version)),
    }
}

fn read_table(file: &Path) -> Result<serde_json::Value, CtlError> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| CtlError::refused(format!("{}: {e}", file.display())))?;
    serde_json::from_str(&text)
        .map_err(|e| CtlError::refused(format!("{}: not JSON: {e}", file.display())))
}

/// `tools <verb>`.
///
/// # Errors
/// The refusal in words: not an owner (for `apply`), a rule the table breaks with its path, a
/// table changed by another owner in between, a connector too old.
pub fn tools(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    verb: &ToolsVerb,
) -> Result<String, CtlError> {
    // The file is read before the connector is dialled: an unreadable file needs no connection.
    let table = match verb {
        ToolsVerb::Apply(file) => Some(read_table(file)?),
        ToolsVerb::Print => None,
    };
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    let (held_table, base) = held(&mut owner)?;
    let Some(table) = table else {
        return match held_table {
            Some(held) => serde_json::to_string_pretty(&held)
                .map(|text| text + "\n")
                .map_err(|e| CtlError::refused(e.to_string())),
            None => Ok(String::new()),
        };
    };
    let who = owner.entry.name.clone();
    let write = owner
        .connection
        .tool_table_call(table, base)
        .map_err(|e| match e {
            ClientError::TimedOut => CtlError::refused(format!("no answer from {who}")),
            other => client_error(other, &who, &owner.entry.address),
        })?;
    stored(write, &who, &owner.connection.greeting.version).map(|()| String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_verbs_and_their_usage_errors() {
        assert_eq!(ToolsVerb::parse(&words("print")).unwrap(), ToolsVerb::Print);
        assert_eq!(
            ToolsVerb::parse(&words("apply t.json")).unwrap(),
            ToolsVerb::Apply("t.json".into())
        );
        for line in ["", "apply", "print x", "apply a b", "frob"] {
            assert_eq!(ToolsVerb::parse(&words(line)).unwrap_err().exit_code(), 2);
        }
    }

    #[test]
    fn a_member_and_a_race_get_the_words_of_the_ux_notes() {
        let words = |write| stored(write, "workshop-pi", "1").unwrap_err().to_string();
        assert_eq!(
            words(ConfigWrite::Refused(ErrorCode::OwnerRequired)),
            "Owner required"
        );
        assert_eq!(
            words(ConfigWrite::Changed(None)),
            "Changed by another owner. Nothing was stored."
        );
        assert_eq!(
            words(ConfigWrite::Invalid(
                "tools[1].number: 5 is used by tools[0]".into()
            )),
            "tools[1].number: 5 is used by tools[0]"
        );
    }
}
