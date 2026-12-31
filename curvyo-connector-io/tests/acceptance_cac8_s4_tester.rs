//! Tester's acceptance tests of spec `cac8` slice 4 at the connector's wire (criteria 22, 23, 28, 35, 36):
//! whole-file and whole-message comparisons against literals written from the specification, before the
//! implementation's own tests were read beyond their signatures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

mod common;

use std::time::Duration;

use common::service::{Service, deadline, service, service_config, service_in};
use curvyo_connector_core::{ErrorCode, Message, Role};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired};
use curvyo_connector_io::server::RunningServer;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FILE: &str = "tool-table.json";

/// The file the connector must write for [`one_row`]: pretty, two spaces, one final newline.
const ONE_ROW_FILE: &str = "{\n  \"format\": 1,\n  \"tools\": [\n    {\n      \"number\": 5,\n      \"name\": \"Flat 3 mm\",\n      \"tool_id\": \"builtin-flat-3-175\",\n      \"length_mm\": 25.0\n    }\n  ]\n}\n";

fn one_row() -> Value {
    json!({"format": 1, "tools": [
        {"number": 5, "name": "Flat 3 mm", "tool_id": "builtin-flat-3-175", "length_mm": 25.0}
    ]})
}

fn two_rows() -> Value {
    json!({"format": 1, "tools": [
        {"number": 5, "name": "Flat 3 mm", "tool_id": "builtin-flat-3-175", "length_mm": 25.0},
        {"number": 7, "name": "Drill 2 mm"}
    ]})
}

fn sha(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn next_table(c: &mut Connection) -> Message {
    loop {
        let m = c.recv_message(deadline()).unwrap();
        if matches!(m, Message::ToolTable { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

fn ask(c: &mut Connection, m: &Message) -> Message {
    c.send(m).unwrap();
    next_table(c)
}

fn set(c: &mut Connection, table: &Value, base: Option<&str>) -> Message {
    ask(
        c,
        &Message::SetToolTable {
            table: table.clone(),
            base: base.map(str::to_owned),
        },
    )
}

fn rig() -> (Service, Connection) {
    let s = service();
    let (owner, _) = s.setup(20);
    (s, owner)
}

/// C22, C28, C36: the first store answers the whole table with the SHA-256 of the file's bytes; the
/// file is exactly the literal; one `admin.log` line names the client, the tool number and the field.
#[test]
fn c22_first_store_whole_file_whole_answer_one_log_line() {
    let (s, mut owner) = rig();
    assert_eq!(
        ask(&mut owner, &Message::GetToolTable),
        Message::ToolTable {
            table: None,
            base: None
        }
    );
    let answer = set(&mut owner, &one_row(), None);
    assert_eq!(s.file(FILE), ONE_ROW_FILE);
    assert_eq!(
        answer,
        Message::ToolTable {
            table: Some(one_row()),
            base: Some(sha(ONE_ROW_FILE))
        }
    );
    let admin = s.file("admin.log");
    let lines: Vec<Vec<&str>> = admin
        .lines()
        .filter(|l| l.contains("tool-table"))
        .map(|l| l.split('\t').collect())
        .collect();
    assert_eq!(lines.len(), 1, "{admin}");
    let fields = &lines[0];
    assert!(fields.contains(&"tool-table-set"), "{fields:?}");
    assert!(
        fields.iter().any(|f| f.contains("curvyoctl@test")),
        "{fields:?}"
    );
    assert!(fields.iter().any(|f| f.contains("T5")), "{fields:?}");
}

/// C22: an edit of one field is logged with its tool number and field name, a deleted row as removed.
#[test]
fn c22_every_change_is_one_log_line_naming_number_and_field() {
    let (s, mut owner) = rig();
    let Message::ToolTable { base, .. } = set(&mut owner, &two_rows(), None) else {
        panic!()
    };
    let mut edited = two_rows();
    edited["tools"][0]["length_mm"] = json!(30.0);
    let Message::ToolTable { base, .. } = set(&mut owner, &edited, base.as_deref()) else {
        panic!()
    };
    let mut gone = edited.clone();
    gone["tools"].as_array_mut().unwrap().pop();
    set(&mut owner, &gone, base.as_deref());
    let admin = s.file("admin.log");
    let logged: Vec<&str> = admin
        .lines()
        .filter(|l| l.contains("tool-table-set"))
        .collect();
    assert_eq!(logged.len(), 3, "{admin}");
    assert!(
        logged[1].contains("T5") && logged[1].contains("length_mm"),
        "{}",
        logged[1]
    );
    assert!(logged[2].contains("T7"), "{}", logged[2]);
}

/// C22 (second client sees the push), C23: a push is the whole `ToolTable`; the setter's own answer is
/// the answer, not a second message.
#[test]
fn c22_second_client_sees_the_push_whole() {
    let (s, mut owner) = rig();
    let (_, mut second) = s.pair(&mut owner, "Phone", Role::Member);
    ask(&mut second, &Message::GetToolTable);
    set(&mut owner, &one_row(), None);
    assert_eq!(
        next_table(&mut second),
        Message::ToolTable {
            table: Some(one_row()),
            base: Some(sha(ONE_ROW_FILE))
        }
    );
}

/// C22: two owners; the second one's set with the old base is refused `ConfigChanged` and then the
/// current table follows; the file is the first's, byte for byte.
#[test]
fn c22_stale_base_is_config_changed_then_the_current_table_and_nothing_stored() {
    let (s, mut first) = rig();
    let (_, mut second) = s.pair(&mut first, "Laptop 2", Role::Owner);
    ask(&mut second, &Message::GetToolTable);
    set(&mut first, &one_row(), None);
    // second asked, so the first's store is pushed to it before its own set
    assert!(matches!(
        next_table(&mut second),
        Message::ToolTable { table: Some(_), .. }
    ));
    let refusal = set(&mut second, &two_rows(), None);
    assert!(
        matches!(
            refusal,
            Message::Error {
                code: ErrorCode::ConfigChanged,
                ..
            }
        ),
        "{refusal:?}"
    );
    assert_eq!(
        next_table(&mut second),
        Message::ToolTable {
            table: Some(one_row()),
            base: Some(sha(ONE_ROW_FILE))
        }
    );
    assert_eq!(s.file(FILE), ONE_ROW_FILE);
}

/// C23: a member reads, a member's set is `OwnerRequired`, the state does not change.
#[test]
fn c23_member_set_is_owner_required_and_changes_nothing() {
    let (s, mut owner) = rig();
    set(&mut owner, &one_row(), None);
    let (_, mut member) = s.pair(&mut owner, "Phone", Role::Member);
    assert_eq!(
        ask(&mut member, &Message::GetToolTable),
        Message::ToolTable {
            table: Some(one_row()),
            base: Some(sha(ONE_ROW_FILE))
        }
    );
    let Message::Error { code, .. } = set(&mut member, &two_rows(), Some(&sha(ONE_ROW_FILE)))
    else {
        panic!()
    };
    assert_eq!(code, ErrorCode::OwnerRequired);
    assert_eq!(s.file(FILE), ONE_ROW_FILE);
}

/// C35: one case per rule, the refusal text starts with the dotted path, nothing is stored and no log line
/// is written; the one text the spec words is compared whole.
#[test]
fn c35_one_case_per_rule_refuses_with_the_path_and_stores_nothing() {
    let row = |extra: Value| {
        let mut r = json!({"number": 1, "name": "A"});
        for (k, v) in extra.as_object().unwrap() {
            r[k] = v.clone();
        }
        r
    };
    let cases: Vec<(&str, Value, &str)> = vec![
        (
            "number 0",
            json!({"format":1,"tools":[row(json!({"number":0}))]}),
            "tools[0].number",
        ),
        (
            "number 100",
            json!({"format":1,"tools":[row(json!({"number":100}))]}),
            "tools[0].number",
        ),
        (
            "number 1.5",
            json!({"format":1,"tools":[row(json!({"number":1.5}))]}),
            "tools[0].number",
        ),
        (
            "number repeats",
            json!({"format":1,"tools":[row(json!({"number":5})), row(json!({"number":5,"name":"B"}))]}),
            "tools[1].number: 5 is used by tools[0]",
        ),
        (
            "name empty",
            json!({"format":1,"tools":[row(json!({"name":""}))]}),
            "tools[0].name",
        ),
        (
            "name 41 chars",
            json!({"format":1,"tools":[row(json!({"name":"x".repeat(41)}))]}),
            "tools[0].name",
        ),
        (
            "tool_id repeats",
            json!({"format":1,"tools":[row(json!({"tool_id":"a"})), row(json!({"number":2,"tool_id":"a"}))]}),
            "tools[1].tool_id",
        ),
        (
            "length 501",
            json!({"format":1,"tools":[row(json!({"length_mm":501.0}))]}),
            "tools[0].length_mm",
        ),
        (
            "length -1",
            json!({"format":1,"tools":[row(json!({"length_mm":-1.0}))]}),
            "tools[0].length_mm",
        ),
        (
            "feed 0",
            json!({"format":1,"tools":[row(json!({"feed_mm_min":0.0}))]}),
            "tools[0].feed_mm_min",
        ),
        (
            "plunge 0",
            json!({"format":1,"tools":[row(json!({"plunge_mm_min":0.0}))]}),
            "tools[0].plunge_mm_min",
        ),
        (
            "rpm 0",
            json!({"format":1,"tools":[row(json!({"spindle_rpm":0}))]}),
            "tools[0].spindle_rpm",
        ),
        (
            "step-down 0",
            json!({"format":1,"tools":[row(json!({"step_down_mm":0.0}))]}),
            "tools[0].step_down_mm",
        ),
        (
            "100 rows",
            json!({"format":1,"tools":(0..100).map(|i| json!({"number": (i % 99) + 1, "name": format!("T{i}")})).collect::<Vec<_>>()}),
            "tools",
        ),
    ];
    let (s, mut owner) = rig();
    for (what, table, want) in cases {
        let Message::Error { code, message } = set(&mut owner, &table, None) else {
            panic!("{what}: not refused");
        };
        assert_eq!(code, ErrorCode::InvalidConfig, "{what}");
        if want.contains(':') {
            assert_eq!(message, want, "{what}");
        } else {
            assert!(message.starts_with(want), "{what}: {message}");
        }
        assert!(
            !curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists(),
            "{what}: stored"
        );
    }
    assert!(!s.file("admin.log").contains("tool-table-set"));
}

/// C35: a number that no pocket holds is valid (a connector without a config), and 99 rows are valid.
#[test]
fn c35_a_number_without_a_pocket_and_99_rows_are_accepted() {
    let (_s, mut owner) = rig();
    let rows: Vec<Value> = (1..=99)
        .map(|n| json!({"number": n, "name": format!("Tool {n}")}))
        .collect();
    let table = json!({"format": 1, "tools": rows});
    assert!(matches!(
        set(&mut owner, &table, None),
        Message::ToolTable { table: Some(_), .. }
    ));
}

/// C36: a restart answers the same table and the same base; the bytes of the file are unchanged.
#[test]
fn c36_restart_keeps_table_and_base() {
    let s = service();
    let (mut owner, token) = s.setup(20);
    set(&mut owner, &one_row(), None);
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
    assert_eq!(
        ask(&mut owner, &Message::GetToolTable),
        Message::ToolTable {
            table: Some(one_row()),
            base: Some(sha(ONE_ROW_FILE))
        }
    );
    assert_eq!(
        std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(dir.path(), FILE))
            .unwrap(),
        ONE_ROW_FILE
    );
}

/// C36: an unreadable file is moved to `.damaged` byte for byte, the connector holds none and takes a new
/// table; a file of a newer format is answered as it is and never rewritten.
#[test]
fn c36_damaged_is_set_aside_and_newer_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), FILE),
        "{\"format\": 1, \"tools\": [",
    )
    .unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    assert_eq!(
        ask(&mut owner, &Message::GetToolTable),
        Message::ToolTable {
            table: None,
            base: None
        }
    );
    assert_eq!(
        s.file("tool-table.json.damaged"),
        "{\"format\": 1, \"tools\": ["
    );
    set(&mut owner, &one_row(), None);
    assert_eq!(s.file(FILE), ONE_ROW_FILE);

    let dir = tempfile::tempdir().unwrap();
    let future = "{\"format\":9,\"tools\":[],\"x\":true}";
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), FILE),
        future,
    )
    .unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    assert_eq!(
        ask(&mut owner, &Message::GetToolTable),
        Message::ToolTable {
            table: Some(serde_json::from_str(future).unwrap()),
            base: Some(sha(future))
        }
    );
    assert!(matches!(
        set(&mut owner, &one_row(), Some(&sha(future))),
        Message::Error { .. }
    ));
    assert_eq!(s.file(FILE), future);
}

/// C36: a Reset keeps `tool-table.json` byte for byte and nothing else of the state stays.
#[test]
fn c36_reset_keeps_the_table_file() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    set(&mut owner, &one_row(), None);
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
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["machines".to_owned()]);
    assert_eq!(
        std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(dir.path(), FILE))
            .unwrap(),
        ONE_ROW_FILE
    );
}

/// C21 (round 3): the app's watcher asks for the table once per connect. On the real service the
/// answer is the only `ToolTable` event before the owner's later change; a second ask would show as a
/// second event with the same content in front of the push (one connection keeps its order). A
/// connector that knows the table is never reported as an older one.
#[test]
fn c21_the_watcher_gets_one_table_event_per_connect_then_every_push() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;

    use curvyo_connector_io::watch::{WatchEvent, watch};

    let s = service();
    let (mut owner, token) = s.setup(20);
    let stop = Arc::new(AtomicBool::new(false));
    let (events, seen) = channel();
    let watcher = {
        let (stop, address, spki) = (Arc::clone(&stop), s.address(), s.server.spki());
        std::thread::spawn(move || {
            watch(
                &address,
                spki,
                &token,
                Duration::from_millis(20),
                &stop,
                &|| true,
                |e| {
                    let _ = events.send(e);
                },
            );
        })
    };
    let mut tables = Vec::new();
    let next_table_event = |seen: &std::sync::mpsc::Receiver<WatchEvent>| loop {
        match seen.recv_timeout(Duration::from_secs(25)).unwrap() {
            WatchEvent::ToolTable(m) => return m,
            WatchEvent::ToolTableUnsupported => {
                panic!("a connector that knows the table was called older")
            }
            _ => {}
        }
    };
    tables.push(next_table_event(&seen));
    let stored = set(&mut owner, &one_row(), None);
    tables.push(next_table_event(&seen));
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    assert_eq!(
        tables[0],
        Message::ToolTable {
            table: None,
            base: None
        }
    );
    assert_eq!(
        tables[1], stored,
        "the second event is the push of the owner's store, not a repeated answer"
    );
}
