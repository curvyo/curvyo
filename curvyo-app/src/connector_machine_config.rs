//! How the app stores a machine config on its connector (`specs/bkdk-canonical-machine-interface`
//! S1b-C2, S1b-C4, S1b-C5, S1b-C14, S1b-C18): one `SetMachineConfig` over a fresh connection, the
//! answer read. The config itself arrives on the watcher.

use curvyo_connector_core::{ErrorCode, Message};
use curvyo_connector_io::client::{ClientError, Connection, DEFAULT_PORT};
use curvyo_connector_io::job_send::ConfigWrite;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::connector_link::LinkError;
use crate::device_keys::OpenStore;

/// How a store ended, in the words the session's `machine_config_answer` takes (and the tool
/// table's answer: `config` then holds the `ToolTable` message).
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ConfigAnswer {
    /// Stored: the `MachineConfig` the connector holds now.
    Stored { config: Box<Message> },
    /// A rule broke: the connector's words, led by the field's path.
    Invalid { message: String },
    /// The `base` was stale: the current `MachineConfig`, when it followed.
    Changed { config: Option<Box<Message>> },
    /// Only an owner may.
    OwnerRequired,
    /// The connector predates the config.
    Unsupported,
    /// The connection failed.
    Failed { error: LinkError },
}

/// The answer of the connector to `config` stored on `base` over `connection`.
pub(crate) fn run(
    connection: &mut Connection,
    config: Value,
    base: Option<String>,
) -> ConfigAnswer {
    answer_of(connection.machine_config_call(config, base))
}

/// How a store ended, in the session's words; the tool table's store ends the same way
/// (`connector_tool_table`), with the `ToolTable` message in place of the `MachineConfig`.
pub(crate) fn answer_of(result: Result<ConfigWrite, ClientError>) -> ConfigAnswer {
    match result {
        Ok(ConfigWrite::Stored(config)) => ConfigAnswer::Stored {
            config: Box::new(config),
        },
        Ok(ConfigWrite::Invalid(message)) => ConfigAnswer::Invalid { message },
        Ok(ConfigWrite::Changed(config)) => ConfigAnswer::Changed {
            config: config.map(Box::new),
        },
        Ok(ConfigWrite::Refused(ErrorCode::OwnerRequired)) => ConfigAnswer::OwnerRequired,
        Ok(ConfigWrite::Refused(ErrorCode::UnknownType)) => ConfigAnswer::Unsupported,
        Ok(ConfigWrite::Refused(code)) => ConfigAnswer::Failed {
            error: LinkError::other(&format!("{code:?}")),
        },
        Err(e) => ConfigAnswer::Failed { error: e.into() },
    }
}

/// Stores `config` on the connector at `address` on `base` (`null` for the first store), over a
/// fresh connection.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_machine_config_command(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    config: Value,
    base: Option<String>,
) -> ConfigAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return ConfigAnswer::Failed { error },
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((mut connection, _status)) => run(&mut connection, config, base),
        Err(e) => ConfigAnswer::Failed { error: e.into() },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect, open_paired_on};
    use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
    use curvyo_connector_io::pin_verifier::PinMode;
    use curvyo_connector_io::server::{RunningServer, ServerConfig};
    use serde_json::json;

    use super::*;

    fn connected() -> (RunningServer, tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let server = RunningServer::start(&ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
            }),
            require_local_start: false,
            connector_name: "Test connector".to_owned(),
            issue_code: false,
        })
        .unwrap();
        let address = server.addr().to_string();
        let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
            .unwrap()
            .pair(
                &server.current_code().unwrap(),
                "test app",
                Instant::now() + CONNECT_TIMEOUT,
            )
            .unwrap();
        let (connection, _) = open_paired_on(
            &address,
            DEFAULT_PORT,
            record.spki,
            &record.token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        (server, dir, connection)
    }

    fn base_of(answer: &ConfigAnswer) -> Option<String> {
        match answer {
            ConfigAnswer::Stored { config } => match config.as_ref() {
                Message::MachineConfig { base, .. } => base.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    /// S1b-C18 and S1b-C5: Move stores on `base: null`; a second store on the same `null` is
    /// stale and answers the current config; the one on the new `base` is stored.
    #[test]
    fn s1b_c18_move_stores_on_a_null_base_and_a_stale_base_is_told() {
        let (_server, _dir, mut connection) = connected();
        let config =
            json!({ "format": 1, "spindle": { "dialect": "mill-grbl", "header": ["G21"] } });
        let stored = run(&mut connection, config.clone(), None);
        let base = base_of(&stored);
        assert!(base.is_some());
        let mut other = config.clone();
        other["spindle"]["header"] = json!(["G20"]);
        match run(&mut connection, other.clone(), None) {
            ConfigAnswer::Changed {
                config: Some(current),
            } => match *current {
                Message::MachineConfig {
                    config: Some(held),
                    base: held_base,
                } => {
                    assert_eq!(held["spindle"]["header"], json!(["G21"]));
                    assert_eq!(held_base, base);
                }
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
        let again = run(&mut connection, other, base);
        assert_ne!(base_of(&again), None);
    }

    /// S1b-C4: a rule that breaks is refused with the field named.
    #[test]
    fn s1b_c4_an_unknown_field_is_refused_with_its_name() {
        let (_server, _dir, mut connection) = connected();
        let config =
            json!({ "format": 1, "spindle": { "dialect": "mill-grbl", "drawbar_wrd": 1 } });
        match run(&mut connection, config, None) {
            ConfigAnswer::Invalid { message } => {
                assert!(message.contains("drawbar_wrd"), "{message}");
            }
            other => panic!("{other:?}"),
        }
    }
}
