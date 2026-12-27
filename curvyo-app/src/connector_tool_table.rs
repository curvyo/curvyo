//! How the app stores the machine's tool table on its connector (`specs/cac8` slice 4, C21 to
//! C23): one `SetToolTable` over a fresh connection, the answer read. The table itself arrives
//! on the watcher, which asks `GetToolTable` once per connection.

use curvyo_connector_io::client::{Connection, DEFAULT_PORT};
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::connector_machine_config::{ConfigAnswer, answer_of};
use crate::device_keys::OpenStore;

/// The answer of the connector to `table` stored on `base` over `connection`: `Stored` and
/// `Changed` carry a `ToolTable` message, `Unsupported` is a connector that predates the table.
pub(crate) fn run(connection: &mut Connection, table: Value, base: Option<String>) -> ConfigAnswer {
    answer_of(connection.tool_table_call(table, base))
}

/// Stores `table` on the connector at `address` on `base` (`null` for the first store), over a
/// fresh connection.
// Step 7 (the Tools tab) registers it in `main.rs` and calls it from the page: the host test
// `every_command_the_page_invokes_is_registered_in_the_host` allows no command the page never calls.
#[allow(dead_code)]
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_tool_table_command(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    table: Value,
    base: Option<String>,
) -> ConfigAnswer {
    let record = match load_record(&app, &open, &profile_id) {
        Ok(record) => record,
        Err(error) => return ConfigAnswer::Failed { error },
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id),
    ) {
        Ok((mut connection, _status)) => run(&mut connection, table, base),
        Err(e) => ConfigAnswer::Failed { error: e.into() },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use curvyo_connector_core::{ErrorCode, Message};
    use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect, open_paired_on};
    use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
    use curvyo_connector_io::job_send::ConfigWrite;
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

    fn table(number: u64) -> Value {
        json!({ "format": 1, "tools": [{ "number": number, "name": "Flat 3 mm", "tool_id": "t-1" }] })
    }

    fn base_of(answer: &ConfigAnswer) -> Option<String> {
        match answer {
            ConfigAnswer::Stored { config } => match config.as_ref() {
                Message::ToolTable { base, .. } => base.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    /// C22: the first store goes on a `null` base; a second on the same `null` is stale and
    /// answers the current table; the one on the new `base` is stored.
    #[test]
    fn c22_a_store_goes_on_a_null_base_and_a_stale_base_is_told() {
        let (_server, _dir, mut connection) = connected();
        let base = base_of(&run(&mut connection, table(5), None));
        assert!(base.is_some());
        match run(&mut connection, table(6), None) {
            ConfigAnswer::Changed {
                config: Some(current),
            } => match *current {
                Message::ToolTable {
                    table: Some(held),
                    base: held_base,
                } => {
                    assert_eq!(held, table(5));
                    assert_eq!(held_base, base);
                }
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
        assert_ne!(base_of(&run(&mut connection, table(6), base)), None);
    }

    /// C35: a rule that breaks is refused with the path first and nothing stored.
    #[test]
    fn c35_a_rule_is_refused_with_its_path() {
        let (_server, _dir, mut connection) = connected();
        let both = json!({ "format": 1, "tools": [
            { "number": 5, "name": "A" }, { "number": 5, "name": "B" }] });
        match run(&mut connection, both, None) {
            ConfigAnswer::Invalid { message } => {
                assert!(
                    message.starts_with("tools[1].number: 5 is used by tools[0]"),
                    "{message}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    /// C21, C23: a connector that predates the table (`UnknownType`) and a member's store are
    /// answered in the session's words, not as failures.
    #[test]
    fn c21_c23_unknown_type_is_unsupported_and_a_member_is_owner_required() {
        assert_eq!(
            answer_of(Ok(ConfigWrite::Refused(ErrorCode::UnknownType))),
            ConfigAnswer::Unsupported
        );
        assert_eq!(
            answer_of(Ok(ConfigWrite::Refused(ErrorCode::OwnerRequired))),
            ConfigAnswer::OwnerRequired
        );
    }
}
