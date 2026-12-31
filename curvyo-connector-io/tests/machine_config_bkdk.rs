//! The machine config at a connector over the wire (`specs/bkdk-canonical-machine-interface`
//! S1b-C2 to S1b-C7, S1b-C28; ADR x7wr decisions 3, 4 and 6): the store in the state directory,
//! who may read and who may write, the pushes, the refusals with their paths, a stale `base`,
//! a file of a newer format, and Reset.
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

const FILE: &str = "machine-config.json";

fn config() -> Value {
    json!({
        "format": 1,
        "spindle": {
            "dialect": "mill-grbl",
            "header": ["G21", "(maker's header)"],
            "footer": ["M30"],
            "probe": {"on": false, "plate_mm": 10.0, "feed_mm_min": 50.0, "distance_mm": 25.0}
        }
    })
}

fn other_config() -> Value {
    json!({"format": 1, "laser": {"dialect": "laser-grbl", "header": ["M8"], "footer": ["M9"], "air": "none"}})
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

/// The next config answer or error, skipping the statuses and lists that arrive between.
fn next(connection: &mut Connection) -> Message {
    loop {
        let message = connection.recv_message(deadline()).unwrap();
        if matches!(
            message,
            Message::MachineConfig { .. } | Message::Error { .. }
        ) {
            return message;
        }
    }
}

fn ask(connection: &mut Connection, message: &Message) -> Message {
    connection.send(message).unwrap();
    next(connection)
}

fn get(connection: &mut Connection) -> (Option<Value>, Option<String>) {
    match ask(connection, &Message::GetMachineConfig) {
        Message::MachineConfig { config, base } => (config, base),
        other => panic!("{other:?}"),
    }
}

fn set(connection: &mut Connection, config: &Value, base: Option<&str>) -> Message {
    ask(
        connection,
        &Message::SetMachineConfig {
            config: config.clone(),
            base: base.map(str::to_owned),
        },
    )
}

fn stored(answer: &Message) -> (Value, String) {
    match answer {
        Message::MachineConfig {
            config: Some(config),
            base: Some(base),
        } => (config.clone(), base.clone()),
        other => panic!("{other:?}"),
    }
}

/// Every message that arrives within `wait`, the statuses and lists left out.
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

fn is_config(message: &Message) -> bool {
    matches!(message, Message::MachineConfig { .. })
}

#[test]
fn s1b_c02_an_owner_stores_the_config_and_the_file_the_base_the_log_and_a_restart_agree() {
    let (s, mut owner) = configured();
    assert_eq!(get(&mut owner), (None, None));
    let answer = set(&mut owner, &config(), None);
    let (value, base) = stored(&answer);
    assert_eq!(value, config());
    // The file is `machine-config.json`, pretty JSON and a newline, and `base` is its SHA-256.
    let text = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        s.dir.path(),
        FILE,
    ))
    .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), config());
    assert!(text.starts_with("{\n  \"format\": 1,\n"), "{text}");
    assert!(text.ends_with("}\n"), "{text}");
    assert_eq!(base, sha256(&text));
    assert!(
        !s.file("connector.toml").contains("header"),
        "not in connector.toml"
    );
    // One admin.log line with the client; it names no secret.
    let admin = s.file("admin.log");
    let lines: Vec<&str> = admin
        .lines()
        .filter(|l| l.contains("\tmachine-config-set\t"))
        .collect();
    assert_eq!(lines.len(), 1, "{admin}");
    assert!(lines[0].contains(CTL), "{}", lines[0]);
}

#[test]
fn s1b_c02_a_restart_answers_the_same_config_and_base() {
    let s = service();
    let (mut owner, token) = s.setup(20);
    let (_, base) = stored(&set(&mut owner, &config(), None));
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
    assert_eq!(get(&mut owner), (Some(config()), Some(base)));
}

#[test]
fn s1b_c02_a_second_store_on_the_current_base_replaces_the_first() {
    let (s, mut owner) = configured();
    let (_, first) = stored(&set(&mut owner, &config(), None));
    let (value, second) = stored(&set(&mut owner, &other_config(), Some(&first)));
    assert_eq!(value, other_config());
    assert_ne!(first, second);
    let text = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        s.dir.path(),
        FILE,
    ))
    .unwrap();
    assert_eq!(second, sha256(&text));
    let admin = s.file("admin.log");
    assert_eq!(
        admin.matches("\tmachine-config-set\t").count(),
        2,
        "{admin}"
    );
}

#[test]
fn s1b_c03_a_member_reads_and_follows_and_never_writes() {
    let (s, mut owner) = configured();
    let (_, mut member) = s.pair(&mut owner, "Phone", Role::Member);
    // No config yet: answered with both fields null.
    assert_eq!(get(&mut member), (None, None));
    // A member's write is refused, nothing changes, and no request waits for it.
    let refused = set(&mut member, &config(), None);
    assert_eq!(code_of(&refused), Some(ErrorCode::OwnerRequired));
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists());
    assert_eq!(get(&mut member), (None, None));
    // The owner stores; the member that asked gets the push.
    let (_, base) = stored(&set(&mut owner, &config(), None));
    let pushed = next(&mut member);
    assert_eq!(
        pushed,
        Message::MachineConfig {
            config: Some(config()),
            base: Some(base.clone())
        }
    );
    // And a later change again.
    let (_, second) = stored(&set(&mut owner, &other_config(), Some(&base)));
    assert_eq!(stored(&next(&mut member)).1, second);
}

#[test]
fn s1b_c03_a_connection_that_never_asked_gets_no_push_and_the_setter_gets_one_answer() {
    let (s, mut owner) = configured();
    let (_, mut idle) = s.pair(&mut owner, "Phone", Role::Member);
    let (_, mut watcher) = s.pair(&mut owner, "Tablet", Role::Member);
    assert_eq!(get(&mut watcher), (None, None));
    assert_eq!(get(&mut owner), (None, None));
    stored(&set(&mut owner, &config(), None));
    // The watcher hears of it; the idle member does not; the setter has the answer only.
    assert!(is_config(&next(&mut watcher)));
    assert!(
        quiet_for(&mut idle, Duration::from_millis(400))
            .iter()
            .all(|m| !is_config(m))
    );
    assert!(
        quiet_for(&mut owner, Duration::from_millis(400))
            .iter()
            .all(|m| !is_config(m))
    );
}

#[test]
fn s1b_c33_change_height_and_spin_up_out_of_range_are_refused_with_their_range() {
    let (s, mut owner) = configured();
    for (field, value, words) in [
        (
            "change_height_mm",
            0.2,
            "spindle.change_height_mm: 0.2 is outside 0.5 to 1000",
        ),
        (
            "spin_up_s",
            40.0,
            "spindle.spin_up_s: 40 is outside 0 to 30",
        ),
    ] {
        let mut bad = config();
        bad["spindle"][field] = json!(value);
        let Message::Error { code, message } = set(&mut owner, &bad, None) else {
            panic!();
        };
        assert_eq!(code, ErrorCode::InvalidConfig);
        assert!(message.starts_with(words), "{message}");
    }
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists());
}

#[test]
fn s1b_c04_a_config_that_breaks_a_rule_is_refused_with_its_path_and_nothing_is_stored() {
    let (s, mut owner) = configured();
    let mut unknown = config();
    unknown["spindle"]["changer"] = json!({"drawbar_wrd": "M8"});
    let answer = set(&mut owner, &unknown, None);
    assert_eq!(code_of(&answer), Some(ErrorCode::InvalidConfig));
    let Message::Error { message, .. } = answer else {
        panic!();
    };
    assert!(message.contains("spindle.changer"), "{message}");
    let mut range = config();
    range["spindle"]["change"] = json!({
        "safe_z_mm": -5.0, "spin_down_s": 100_000.0, "measure": "none",
        "probe_feed_mm_min": 50.0, "max_probe_travel_mm": 40.0
    });
    let Message::Error { code, message } = set(&mut owner, &range, None) else {
        panic!();
    };
    assert_eq!(code, ErrorCode::InvalidConfig);
    assert!(
        message.starts_with("spindle.change.spin_down_s: "),
        "{message}"
    );
    let mut newline = config();
    newline["spindle"]["header"] = json!(["G21\nG1 X1"]);
    let Message::Error { message, .. } = set(&mut owner, &newline, None) else {
        panic!();
    };
    assert!(message.starts_with("spindle.header[0]"), "{message}");
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists());
    assert!(!s.file("admin.log").contains("machine-config-set"));
    // The connection stays open and the config can still be stored.
    stored(&set(&mut owner, &config(), None));
}

#[test]
fn s1b_c04_a_doubtful_line_is_stored_as_typed() {
    let (s, mut owner) = configured();
    let mut doubtful = config();
    doubtful["spindle"]["header"] = json!(["G20 G91 G18", "(no such {name})", "caf\u{e9}"]);
    let (value, _) = stored(&set(&mut owner, &doubtful, None));
    assert_eq!(value, doubtful);
    assert!(s.file(FILE).contains("G20 G91 G18"));
}

#[test]
fn s1b_c05_a_stale_base_is_config_changed_then_the_current_config_and_nothing_is_stored() {
    let (s, mut first) = configured();
    let (_, mut second) = s.pair(&mut first, "Laptop 2", Role::Owner);
    let (_, base) = stored(&set(&mut first, &config(), None));
    // The second owner never saw it: base `null`.
    let bytes = s.file(FILE);
    first.send(&Message::GetMachineConfig).unwrap();
    let _ = next(&mut first);
    second
        .send(&Message::SetMachineConfig {
            config: other_config(),
            base: None,
        })
        .unwrap();
    let refusal = next(&mut second);
    assert_eq!(code_of(&refusal), Some(ErrorCode::ConfigChanged));
    let current = next(&mut second);
    assert_eq!(
        current,
        Message::MachineConfig {
            config: Some(config()),
            base: Some(base.clone())
        }
    );
    assert_eq!(s.file(FILE), bytes);
    // A base that never existed is stale too.
    let refusal = set(&mut second, &other_config(), Some(&sha256("nothing")));
    assert_eq!(code_of(&refusal), Some(ErrorCode::ConfigChanged));
    let _ = next(&mut second);
    // With the base it was told, the second owner's write goes through.
    let (value, _) = stored(&set(&mut second, &other_config(), Some(&base)));
    assert_eq!(value, other_config());
    // A stale base against a connector that holds nothing is stale as well.
    let admin = s.file("admin.log");
    assert_eq!(
        admin.matches("\tmachine-config-set\t").count(),
        2,
        "{admin}"
    );
}

#[test]
fn s1b_c05_a_stale_base_against_no_file_is_config_changed_with_both_fields_null() {
    let (_s, mut owner) = configured();
    let refusal = set(&mut owner, &config(), Some(&sha256("x")));
    assert_eq!(code_of(&refusal), Some(ErrorCode::ConfigChanged));
    assert_eq!(
        next(&mut owner),
        Message::MachineConfig {
            config: None,
            base: None
        }
    );
}

#[test]
fn s1b_c06_a_newer_format_in_a_set_is_invalid_config_with_the_numbers() {
    let (s, mut owner) = configured();
    let mut newer = config();
    newer["format"] = json!(3);
    let Message::Error { code, message } = set(&mut owner, &newer, None) else {
        panic!();
    };
    assert_eq!(code, ErrorCode::InvalidConfig);
    assert_eq!(
        message,
        "format: 3 was written by a newer version (this one reads 1 to 2)"
    );
    assert!(!curvyo_connector_io::machine_dir::path_of(s.dir.path(), FILE).exists());
}

#[test]
fn s1b_c06_a_stored_file_of_a_newer_format_is_answered_as_it_is_and_never_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let future = "{\"format\":3,\"outputs\":[{\"id\":1}]}";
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
    // Neither a first store nor one on the right base may replace it.
    for given in [None, base.as_deref()] {
        let Message::Error { code, message } = set(&mut owner, &config(), given) else {
            panic!();
        };
        assert_eq!(code, ErrorCode::InvalidConfig);
        assert!(message.contains("format 3"), "{message}");
    }
    assert_eq!(s.file(FILE), future);
}

#[test]
fn s1b_c02_a_file_that_is_no_config_is_kept_aside_and_the_connector_starts_with_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), FILE),
        "{not json",
    )
    .unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    assert_eq!(get(&mut owner), (None, None));
    assert_eq!(s.file("machine-config.json.damaged"), "{not json");
    stored(&set(&mut owner, &config(), None));
}

#[test]
fn s1b_c28_a_reset_keeps_the_config_and_a_client_reads_the_same_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let s = service_in(dir, Duration::from_mins(30));
    let (mut owner, _) = s.setup(20);
    let (_, base) = stored(&set(&mut owner, &config(), None));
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
    let exits = s.server.take_exits().unwrap();
    exits.recv_timeout(common::WAIT).unwrap();
    let Service { server, dir, .. } = s;
    server.wipe().unwrap();
    // Everything else is gone; the config is not.
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["machines".to_owned()]);
    // After the next setup a client reads the same config under the same base.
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
    assert_eq!(get(&mut owner), (Some(config()), Some(base)));
    assert_eq!(again.file(FILE), bytes);
}
