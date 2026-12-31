//! `curvyoctl hook add|remove`: enables an installed input hook by name, or removes it, by
//! changing `[[inputs]]` of the connector's configuration (`specs/3q0n` S6-C1, ADR 2sak
//! decision 2). The connector mints the hook's client and token; at most one hook per machine.

use curvyo_connector_core::{ErrorCode, InputConfig, MAX_INPUTS, Message};

use crate::connect::{self, refusal, request};
use crate::context::Context;
use crate::error::CtlError;
use crate::help::usage_of;

/// What `hook` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookVerb {
    /// `add <name> [--id <id>] [--arg <n>]...`.
    Add(InputConfig),
    /// `remove <id>`.
    Remove(String),
}

impl HookVerb {
    /// The verb a line names; `args` are the values of every `--arg`.
    ///
    /// # Errors
    /// A usage error.
    pub fn parse(words: &[String], id: Option<String>, args: &[String]) -> Result<Self, CtlError> {
        let usage = |text: &str| CtlError::Usage {
            text: text.to_owned(),
            usage: usage_of("hook"),
        };
        match words {
            [verb, name] if verb == "add" => {
                let numbers = args
                    .iter()
                    .map(|a| {
                        a.parse::<u64>()
                            .map_err(|_| usage("--arg needs a whole number"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let hook = InputConfig {
                    id: id.unwrap_or_else(|| name.clone()),
                    hook: name.clone(),
                    args: numbers,
                };
                curvyo_connector_core::check_inputs(std::slice::from_ref(&hook))
                    .map_err(|e| usage(&e.to_string()))?;
                Ok(Self::Add(hook))
            }
            [verb, id] if verb == "remove" => Ok(Self::Remove(id.clone())),
            [verb] if verb == "add" || verb == "remove" => {
                Err(usage(&format!("hook {verb} needs a name")))
            }
            [] => Err(usage("hook needs add or remove")),
            [other, ..] => Err(usage(&format!("unknown hook verb {other}"))),
        }
    }
}

/// `hook <verb>`.
///
/// # Errors
/// The refusal in words: more than one hook, not installed, a job in hand, not an owner.
pub fn hook(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    verb: &HookVerb,
) -> Result<String, CtlError> {
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    let who = owner.entry.name.clone();
    let id = owner.connection.machine();
    let Message::Config { mut config } =
        connect::call(&mut owner.connection, &Message::GetConfig, &who)?
    else {
        return Err(CtlError::refused(format!("{who} gave no configuration")));
    };
    let Some(machine) = config.machines.iter_mut().find(|m| m.id == id) else {
        return Err(CtlError::refused(format!("{who} has no such machine")));
    };
    let text = match verb {
        HookVerb::Add(input) => {
            if machine.inputs.iter().any(|i| i.id == input.id) {
                return Err(CtlError::refused(format!("{who} has {} already", input.id)));
            }
            if machine.inputs.len() >= MAX_INPUTS {
                return Err(CtlError::refused(format!(
                    "{who} has an input hook already: remove it first (curvyoctl hook remove <id>)"
                )));
            }
            machine.inputs.push(input.clone());
            format!(
                "Enabled {} as hook-{}; it moves nothing until: curvyoctl jog arm\n",
                input.hook, input.id
            )
        }
        HookVerb::Remove(id) => {
            let before = machine.inputs.len();
            machine.inputs.retain(|i| &i.id != id);
            if machine.inputs.len() == before {
                return Err(CtlError::refused(format!("{who} has no input hook {id}")));
            }
            format!("Removed hook-{id}\n")
        }
    };
    let message = Message::ApplyConfig {
        config,
        client_name: ctx.client_name(),
    };
    match request(&mut owner.connection, &message, &who)? {
        Message::ConfigApplied { .. } => Ok(text),
        Message::Error {
            code: ErrorCode::WrongState,
            message,
        } => Err(CtlError::refused(if owner.has_several() {
            format!("{who}: {message}")
        } else {
            format!("{who} is running a job; configuration not changed")
        })),
        Message::Error {
            code: ErrorCode::InvalidConfig,
            message,
        } => Err(CtlError::refused(format!("{who}: {message}"))),
        Message::Error { code, .. } => Err(refusal(code, &who, &owner.connection.greeting.version)),
        other => Err(CtlError::refused(format!("{who} refused: {other:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn s6_c10_add_takes_a_name_an_id_and_up_to_four_numbers() {
        let add = HookVerb::parse(&words("add jog-input"), None, &["2".into()]).unwrap();
        assert_eq!(
            add,
            HookVerb::Add(InputConfig {
                id: "jog-input".into(),
                hook: "jog-input".into(),
                args: vec![2]
            })
        );
        let named = HookVerb::parse(&words("add jog-input"), Some("dial".into()), &[]).unwrap();
        assert!(matches!(named, HookVerb::Add(i) if i.id == "dial"));
        assert_eq!(
            HookVerb::parse(&words("remove dial"), None, &[]).unwrap(),
            HookVerb::Remove("dial".into())
        );
        for (line, id, args) in [
            ("add", None, vec![]),
            ("add ../x", None, vec![]),
            ("add x", Some("Big".to_owned()), vec![]),
            ("add x", None, vec!["x".to_owned()]),
            ("add x", None, vec!["1".to_owned(); 5]),
            ("remove", None, vec![]),
            ("", None, vec![]),
            ("frob", None, vec![]),
        ] {
            let error = HookVerb::parse(&words(line), id, &args).unwrap_err();
            assert_eq!(error.exit_code(), 2, "{line}");
        }
    }
}
