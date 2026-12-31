//! The machine's tool table at a connector over the wire (`specs/cac8` slice 4 criteria 22, 23, 28 and 36;
//! ADR nht4): the store in the state directory, who reads and who writes, the pushes, a stale `base`, a
//! damaged file, a file of a newer format, the `admin.log` line and Reset.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::service::{
    CTL, Service, code_of, deadline, fake_config, service, service_config, service_in,
};
use curvyo_connector_core::{ErrorCode, Message, Role};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired};
use curvyo_connector_io::server::RunningServer;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FILE: &str = "tool-table.json";

fn table() -> Value {
    json!({"format": 1, "tools": [
        {"number": 5, "name": "Flat 3 mm", "tool_id": "t-1", "length_mm": 25.0, "feed_mm_min": 800.0,
         "plunge_mm_min": 300.0, "spindle_rpm": 12000, "step_down_mm": 1.5}
    ]})
}

fn longer() -> Value {
    json!({"format": 1, "tools": [
        {"number": 5, "name": "Flat 3 mm", "tool_id": "t-1", "length_mm": 30.0, "feed_mm_min": 800.0,
         "plunge_mm_min": 300.0, "spindle_rpm": 12000, "step_down_mm": 1.5},
        {"number": 7, "name": "Drill 2 mm"}
    ]})
}

fn configured() -> (Service, Connection) {
    let s = service();
    let (owner, _) = s.setup(20);
    (s, owner)
}

fn sha256(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// The next table answer or error, skipping the statuses and lists that arrive between.
fn next(connection: &mut Connection) -> Message {
    loop {
        let message = connection.recv_message(deadline()).unwrap();
        if matches!(message, Message::ToolTable { .. } | Message::Error { .. }) {
            return message;
        }
    }
}

fn ask(connection: &mut Connection, message: &Message) -> Message {
    connection.send(message).unwrap();
    next(connection)
}

fn get(connection: &mut Connection) -> (Option<Value>, Option<String>) {
    match ask(connection, &Message::GetToolTable) {
        Message::ToolTable { table, base } => (table, base),
        other => panic!("{other:?}"),
    }
}

fn set(connection: &mut Connection, table: &Value, base: Option<&str>) -> Message {
    ask(
        connection,
        &Message::SetToolTable {
            table: table.clone(),
            base: base.map(str::to_owned),
        },
    )
}

fn stored(answer: &Message) -> (Value, String) {
    match answer {
        Message::ToolTable {
            table: Some(table),
            base: Some(base),
        } => (table.clone(), base.clone()),
        other => panic!("{other:?}"),
    }
}

fn quiet_for(connection: &mut Connection, wait: Duration) -> Vec<Message> {
    let until = Instant::now() + wait;
    let mut seen = Vec::new();
    while let Ok(message) = connection.recv_message(until) {
        if !matches!(message, Message::Status { .. } | Message::JobList { .. }) {
            seen.push(message);
        }
    }
    seen
}

#[test]
fn c22_an_owner_stores_the_table_and_the_file_the_base_and_the_log_agree() {
    let (s, mut owner) = configured();
    assert_eq!(get(&mut owner), (None, None));
    let (value, base) = stored(&set(&mut owner, &table(), None));
    assert_eq!(value, table());
    let text = s.file(FILE);
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), table());
    assert!(text.starts_with("{\n  \"format\": 1,\n"), "{text}");
    assert_eq!(base, sha256(&text));
    // The config file is not touched by a table.
    assert!(
        !curvyo_connector_io::machine_dir::path_of(s.dir.path(), "machine-config.json").exists()
    );
    // C36: one line, with the client, the number and the field.
    let admin = s.file("admin.log");
    let lines: Vec<&str> = admin
        .lines()
        .filter(|l| l.contains("\ttool-table-set\t"))
        .collect();
    assert_eq!(lines.len(), 1, "{admin}");
    assert!(lines[0].contains(CTL), "{}", lines[0]);
    assert!(lines[0].contains("T5 added"), "{}", lines[0]);
    // A second store names the field that changed.
    stored(&set(&mut owner, &longer(), Some(&base)));
    let admin = s.file("admin.log");
    let last = admin
        .lines()
        .rfind(|l| l.contains("\ttool-table-set\t"))
        .unwrap();
    assert!(
        last.contains("T5 length_mm") && last.contains("T7 added"),
        "{last}"
    );
    assert!(!last.contains("T5 name"), "{last}");
}

#[test]
fn c22_a_restart_answers_the_same_table_and_base() {
    let s = service();
    let (mut owner, token) = s.setup(20);
    let (_, base) = stored(&set(&mut owner, &table(), None));
    drop(owner);
    let Service { server, dir, .. } = s;
    server.shutdown();
    let again = RunningServer::start_service(&service_config(dir.path(), Duration::ZERO)).unwrap();
    let mut owner = open_paired(
        &again.addr().to_string(),
        again.spki(),
        &token,
        CONNECT_TIMEOUT,
    )
    .unwrap()
    .0;
    assert_eq!(get(&mut owner), (Some(table()), Some(base)));
}

#[test]
fn c22_a_member_reads_and_follows_and_never_writes() {
    let (s, mut owner) = configured();
    let (_, mut member) = s.pair(&mut owner, "Phone", Role::Member);
    assert_eq!(get(&mut member), (None, None));
    let refused = set(&mut member, &table(), None);
    assert_eq!(code_of(&refused), Some(ErrorCode::OwnerRequired));
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists());
    assert_eq!(get(&mut member), (None, None));
    let (_, base) = stored(&set(&mut owner, &table(), None));
    assert_eq!(
        next(&mut member),
        Message::ToolTable {
            table: Some(table()),
            base: Some(base.clone())
        }
    );
    let (_, second) = stored(&set(&mut owner, &longer(), Some(&base)));
    assert_eq!(stored(&next(&mut member)).1, second);
}

#[test]
fn c23_the_push_reaches_every_asking_client_and_the_setter_has_the_answer_only() {
    let (s, mut owner) = configured();
    let (_, mut idle) = s.pair(&mut owner, "Phone", Role::Member);
    let (_, mut watcher) = s.pair(&mut owner, "Tablet", Role::Member);
    assert_eq!(get(&mut watcher), (None, None));
    assert_eq!(get(&mut owner), (None, None));
    stored(&set(&mut owner, &table(), None));
    assert!(matches!(next(&mut watcher), Message::ToolTable { .. }));
    for quiet in [&mut idle, &mut owner] {
        assert!(
            quiet_for(quiet, Duration::from_millis(400))
                .iter()
                .all(|m| !matches!(m, Message::ToolTable { .. }))
        );
    }
}

#[test]
fn c23_a_stale_base_is_config_changed_then_the_current_table_and_nothing_is_stored() {
    let (s, mut first) = configured();
    let (_, mut second) = s.pair(&mut first, "Laptop 2", Role::Owner);
    let (_, base) = stored(&set(&mut first, &table(), None));
    let bytes = s.file(FILE);
    let refusal = set(&mut second, &longer(), None);
    assert_eq!(code_of(&refusal), Some(ErrorCode::ConfigChanged));
    assert_eq!(
        next(&mut second),
        Message::ToolTable {
            table: Some(table()),
            base: Some(base.clone())
        }
    );
    assert_eq!(s.file(FILE), bytes);
    let (value, _) = stored(&set(&mut second, &longer(), Some(&base)));
    assert_eq!(value, longer());
    // Against nothing stored, a base is stale too, with both fields null.
    let (_s2, mut owner) = configured();
    let refusal = set(&mut owner, &table(), Some(&sha256("x")));
    assert_eq!(code_of(&refusal), Some(ErrorCode::ConfigChanged));
    assert_eq!(
        next(&mut owner),
        Message::ToolTable {
            table: None,
            base: None
        }
    );
}

#[test]
fn c35_a_table_that_breaks_a_rule_is_refused_with_its_path_and_nothing_is_stored() {
    let (s, mut owner) = configured();
    let mut bad = table();
    bad["tools"][0]["length_mm"] = json!(501.0);
    let Message::Error { code, message } = set(&mut owner, &bad, None) else {
        panic!();
    };
    assert_eq!(code, ErrorCode::InvalidConfig);
    assert!(message.starts_with("tools[0].length_mm"), "{message}");
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists());
    assert!(!s.file("admin.log").contains("tool-table-set"));
}

#[test]
fn c28_a_file_that_is_no_table_is_kept_aside_and_the_connector_starts_with_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), FILE),
        "{not json",
    )
    .unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    assert_eq!(get(&mut owner), (None, None));
    assert_eq!(s.file("tool-table.json.damaged"), "{not json");
    assert!(s.file("admin.log").contains("\ttool-table-dropped\t"));
    stored(&set(&mut owner, &table(), None));
}

#[test]
fn c28_a_stored_file_of_a_newer_format_is_answered_as_it_is_and_never_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let future = "{\"format\":3,\"tools\":[{\"number\":1,\"pocket_kind\":\"x\"}]}";
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), FILE),
        future,
    )
    .unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    let (value, base) = get(&mut owner);
    assert_eq!(value, Some(serde_json::from_str(future).unwrap()));
    assert_eq!(base, Some(sha256(future)));
    for given in [None, base.as_deref()] {
        let Message::Error { code, message } = set(&mut owner, &table(), given) else {
            panic!();
        };
        assert_eq!(code, ErrorCode::InvalidConfig);
        assert!(message.contains("format"), "{message}");
    }
    assert_eq!(s.file(FILE), future);
}

#[test]
fn c28_a_reset_keeps_the_table_and_a_client_reads_the_same_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    let (_, base) = stored(&set(&mut owner, &table(), None));
    let bytes = s.file(FILE);
    let answer = owner
        .request(
            &Message::Reset {
                connector_name: "workshop-laser".into(),
            },
            deadline(),
        )
        .unwrap();
    assert_eq!(answer, Message::ResetDone);
    s.server
        .take_exits()
        .unwrap()
        .recv_timeout(common::WAIT)
        .unwrap();
    let Service { server, dir, .. } = s;
    server.wipe().unwrap();
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["machines".to_owned()]);
    let again = service_in(dir, Duration::from_mins(30));
    let mut c = again.insecure();
    let Message::ConfigApplied {
        token: Some(token), ..
    } = again.apply(&mut c, fake_config(20))
    else {
        panic!();
    };
    let token = curvyo_connector_io::token::Token::from_hex(token.expose()).unwrap();
    let mut owner = again.login(&token);
    assert_eq!(get(&mut owner), (Some(table()), Some(base)));
    assert_eq!(again.file(FILE), bytes);
}
