//! Tester's acceptance tests for `specs/bkdk-canonical-machine-interface` slice 1b, step 2 over
//! the wire of a running connector (`adrs.md` C15, C16, C18, C21 step 2; ADR x7wr decisions 3,
//! 4 and 6): the store `machine-config.json`, the access rules, `base`, `ConfigChanged`, the
//! refusal texts, newer formats, Reset (S1b-C28). Written from the specification before the
//! implementation was read. Black-box: JSON messages in, JSON answers out.
//! S1b-C7 (an older connector answers `UnknownType`) is the app's behaviour and cannot run on
//! this build; see the report.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use curvyo_connector_core::{Message, Role};
use curvyo_connector_io::client::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

mod common;

use common::service::{CTL, Service, deadline, service, service_in};

const FULL: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/machine_config/config_v1.json");
const STOCK: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/machine_config/config_v1_stock.json");
const MARKER: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/machine_config/config_v1_laser_marker.json"
);
const EMPTY: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/machine_config/config_v1_empty.json");

fn golden(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn parse(v: &Value) -> Message {
    serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("does not decode: {v} ({e})"))
}

fn get() -> Message {
    parse(&json!({"type": "GetMachineConfig"}))
}

fn set_msg(config: &Value, base: Option<&str>) -> Message {
    parse(&json!({"type": "SetMachineConfig", "config": config, "base": base}))
}

/// The connection's next `MachineConfig` or `Error`, skipping anything else.
fn next_answer(c: &mut Connection) -> Value {
    loop {
        let message = c.recv_message(deadline()).unwrap();
        let v = serde_json::to_value(&message).unwrap();
        if matches!(v["type"].as_str(), Some("MachineConfig" | "Error")) {
            return v;
        }
    }
}

/// Sends `message` and returns the first `MachineConfig` or `Error` after it.
fn ask(c: &mut Connection, message: &Message) -> Value {
    c.send(message).unwrap();
    next_answer(c)
}

fn ask_set(c: &mut Connection, config: &Value, base: Option<&str>) -> Value {
    ask(c, &set_msg(config, base))
}

fn refused(v: &Value, code: &str) -> bool {
    v["type"] == "Error" && v["code"] == code
}

fn said(v: &Value, needle: &str) -> bool {
    v.to_string().contains(needle)
}

fn base_of(v: &Value) -> String {
    assert_eq!(v["type"], "MachineConfig", "{v}");
    v["base"].as_str().expect("a base").to_owned()
}

fn sha(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn stored_path(s: &Service) -> std::path::PathBuf {
    curvyo_connector_io::machine_dir::path_of(s.dir.path(), "machine-config.json")
}

fn stored(s: &Service) -> Option<Vec<u8>> {
    std::fs::read(stored_path(s)).ok()
}

/// S1b-C2: the owner's first store writes `machine-config.json` in the state directory (not in
/// `connector.toml`), answers the SHA-256 of the stored file, and the file is the config.
#[test]
fn c2_the_store_is_machine_config_json_and_base_is_the_hash_of_its_bytes() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let cfg = golden(FULL);
    let answer = ask_set(&mut owner, &cfg, None);
    let base = base_of(&answer);
    assert_eq!(answer["config"], cfg, "the answer echoes the config");
    let bytes = stored(&s).expect("machine-config.json exists after the store");
    assert_eq!(base, sha(&bytes), "base is the SHA-256 of the stored bytes");
    let text = String::from_utf8(bytes).unwrap();
    assert!(
        text.ends_with("}\n"),
        "pretty JSON and one newline: {text:?}"
    );
    assert!(!text.ends_with("\n\n"), "exactly one newline: {text:?}");
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), cfg);
    assert!(
        !s.file("connector.toml").contains("mill-grblhal"),
        "the config is not in connector.toml"
    );
    let names: Vec<String> = std::fs::read_dir(s.dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().all(|n| !n.contains("tmp")),
        "atomic write leaves no temp file: {names:?}"
    );
}

/// S1b-C2: the stored config and its base survive a restart of the connector.
#[test]
fn c2_the_stored_config_survives_a_restart() {
    let s = service();
    let (mut owner, token) = s.setup(20);
    let cfg = golden(FULL);
    let base = base_of(&ask_set(&mut owner, &cfg, None));
    let Service { server, dir, .. } = s;
    drop(server);
    let again = service_in(dir, Duration::from_mins(30));
    let mut back = again.login(&token);
    let got = ask(&mut back, &get());
    assert_eq!(got["config"], cfg);
    assert_eq!(base_of(&got), base);
}

/// S1b-C3: any paired client, a member included, reads the config; a connector that holds none
/// answers the message with no config and no base.
#[test]
fn c3_a_member_reads_the_config_and_an_empty_connector_answers_no_config() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let (_token, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    let empty = ask(&mut phone, &get());
    assert_eq!(empty["type"], "MachineConfig", "{empty}");
    assert!(empty.get("config").is_none_or(Value::is_null), "{empty}");
    assert!(empty.get("base").is_none_or(Value::is_null), "{empty}");
    let cfg = golden(FULL);
    let base = base_of(&ask_set(&mut owner, &cfg, None));
    let got = ask(&mut phone, &get());
    assert_eq!(got["config"], cfg);
    assert_eq!(base_of(&got), base);
}

/// S1b-C2: a store that answers `MachineConfig` pushes the same to a connection that has asked
/// for the config; the member is not asked again.
#[test]
fn c2_a_connection_that_asked_gets_the_pushed_change() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let (_token, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    let _ = ask(&mut phone, &get());
    let cfg = golden(MARKER);
    let base = base_of(&ask_set(&mut owner, &cfg, None));
    let pushed = next_answer(&mut phone);
    assert_eq!(pushed["type"], "MachineConfig", "{pushed}");
    assert_eq!(base_of(&pushed), base);
    assert_eq!(pushed["config"], cfg);
}

/// S1b-C2: one `admin.log` line per successful store, with the client's name.
#[test]
fn c2_each_successful_store_adds_one_admin_log_line_with_the_client() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let lines = |text: &str| text.lines().filter(|l| !l.trim().is_empty()).count();
    let before = lines(&s.file("admin.log"));
    let base = base_of(&ask_set(&mut owner, &golden(FULL), None));
    let after_text = s.file("admin.log");
    assert_eq!(lines(&after_text), before + 1, "{after_text}");
    let last = after_text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap();
    assert!(last.contains(CTL), "the client is named: {last}");
    let _ = ask_set(&mut owner, &golden(STOCK), Some(&base));
    assert_eq!(lines(&s.file("admin.log")), before + 2);
}

/// S1b-C3: a member's `SetMachineConfig` is `OwnerRequired`, changes nothing, and the member's
/// connection answers its next request at once.
#[test]
fn c3_a_member_cannot_store_and_nothing_waits() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let base = base_of(&ask_set(&mut owner, &golden(FULL), None));
    let before = stored(&s).unwrap();
    let (_token, mut phone) = s.pair(&mut owner, "Phone", Role::Member);
    let answer = ask_set(&mut phone, &golden(STOCK), Some(&base));
    assert!(refused(&answer, "OwnerRequired"), "{answer}");
    assert_eq!(stored(&s).unwrap(), before, "no state change");
    let got = ask(&mut phone, &get());
    assert_eq!(base_of(&got), base, "the next request is answered");
}

/// S1b-C3: an unpaired client gets no config and no store.
#[test]
fn c3_an_unpaired_client_is_refused_the_config() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let _ = ask_set(&mut owner, &golden(FULL), None);
    let mut stranger = s.insecure();
    let answer = ask(&mut stranger, &get());
    assert_eq!(answer["type"], "Error", "{answer}");
    assert!(answer.get("config").is_none(), "{answer}");
}

/// S1b-C4: a doubtful header or footer line is stored as typed and never refused.
#[test]
fn c4_doubtful_header_and_footer_lines_are_stored_as_typed() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let mut cfg = golden(FULL);
    let long = "X".repeat(300);
    cfg["spindle"]["header"] = json!(["G20 G91 G18 G19 G93", "ü{bogus}", long]);
    cfg["spindle"]["footer"] = json!(["M30 ;\u{7f}", "{name}"]);
    cfg["laser"]["header"] = json!(["G90 ünicode"]);
    let answer = ask_set(&mut owner, &cfg, None);
    assert_eq!(answer["type"], "MachineConfig", "{answer}");
    let got = ask(&mut owner, &get());
    assert_eq!(got["config"]["spindle"]["header"], cfg["spindle"]["header"]);
    assert_eq!(got["config"]["spindle"]["footer"], cfg["spindle"]["footer"]);
    assert_eq!(got["config"]["laser"]["header"], cfg["laser"]["header"]);
}

/// S1b-C4: two pockets within 1 mm are refused with the dotted path, the rule in words and
/// nothing stored; the same config with the pocket moved is accepted (positive control).
#[test]
fn c4_a_pocket_within_1_mm_of_another_is_refused_by_its_path() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let mut near = golden(FULL);
    near["spindle"]["changer"]["pockets"] = json!([
        {"tool": 1, "at_mm": [-100.0, -20.0], "pick_z_mm": -30.0},
        {"tool": 2, "at_mm": [-110.0, -20.0], "pick_z_mm": -30.0},
        {"tool": 3, "at_mm": [-120.0, -20.0], "pick_z_mm": -30.0},
        {"tool": 4, "at_mm": [-120.5, -20.0], "pick_z_mm": -30.0}
    ]);
    let mut far = near.clone();
    far["spindle"]["changer"]["pockets"][3]["at_mm"] = json!([-130.0, -20.0]);
    let accepted = ask_set(&mut owner, &far, None);
    let base = base_of(&accepted);
    let answer = ask_set(&mut owner, &near, Some(&base));
    assert!(refused(&answer, "InvalidConfig"), "{answer}");
    assert!(said(&answer, "spindle.changer.pockets.3"), "{answer}");
    assert!(said(&answer, "within 1 mm of pocket 2"), "{answer}");
    let got = ask(&mut owner, &get());
    assert_eq!(base_of(&got), base, "nothing stored");
    assert_eq!(got["config"], far);
}

/// S1b-C6 (refusal of an unknown field): a field the format does not know is refused by name,
/// and nothing is stored; a field is never dropped.
#[test]
fn c6_an_unknown_field_is_refused_by_name_and_nothing_is_stored() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let mut cfg = golden(FULL);
    cfg["spindle"]["changer"]["drawbar_wrd"] = json!({"word": "M8"});
    let answer = ask_set(&mut owner, &cfg, None);
    assert!(refused(&answer, "InvalidConfig"), "{answer}");
    assert!(said(&answer, "unknown field"), "{answer}");
    assert!(said(&answer, "drawbar_wrd"), "{answer}");
    assert!(stored(&s).is_none(), "nothing stored");
}

/// S1b-C6: a config of a format above the one the connector reads is refused with the words
/// of the criterion; nothing stored.
#[test]
fn c6_a_newer_format_is_refused_with_the_reads_text() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let mut cfg = golden(FULL);
    cfg["format"] = json!(3);
    let answer = ask_set(&mut owner, &cfg, None);
    assert!(refused(&answer, "InvalidConfig"), "{answer}");
    assert!(said(&answer, "written by a newer version"), "{answer}");
    assert!(said(&answer, "reads 1 to 2"), "{answer}");
    assert!(stored(&s).is_none(), "nothing stored");
}

/// S1b-C5: a stale `base` is `ConfigChanged`, nothing is stored, and the current config follows
/// on the same connection as the next message. A first store over a stored config (base null)
/// is also stale.
#[test]
fn c5_a_stale_base_is_config_changed_and_the_current_config_follows() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let a = golden(FULL);
    let b = golden(STOCK);
    let c = golden(MARKER);
    let base_a = base_of(&ask_set(&mut owner, &a, None));
    let null_now = ask_set(&mut owner, &b, None);
    assert!(refused(&null_now, "ConfigChanged"), "{null_now}");
    // The current config follows the refusal (S1b-C5); it is read here, not taken as the next answer.
    let current = next_answer(&mut owner);
    assert_eq!(base_of(&current), base_a, "{current}");
    let base_b = base_of(&ask_set(&mut owner, &b, Some(&base_a)));
    assert_ne!(base_a, base_b);
    let stale = ask_set(&mut owner, &c, Some(&base_a));
    assert!(refused(&stale, "ConfigChanged"), "{stale}");
    let follow = next_answer(&mut owner);
    assert_eq!(follow["type"], "MachineConfig", "{follow}");
    assert_eq!(base_of(&follow), base_b);
    assert_eq!(follow["config"], b);
    assert_eq!(
        sha(&stored(&s).unwrap()),
        base_b,
        "nothing stored by the refusal"
    );
}

/// S1b-C5: two owner connections never overwrite each other unseen: the second write on the
/// old base is refused and the first write stands.
#[test]
fn c5_two_owner_connections_do_not_overwrite_each_other() {
    let s = service();
    let (mut first, token) = s.setup(20);
    let mut second = s.login(&token);
    let base = base_of(&ask_set(&mut first, &golden(FULL), None));
    let late = ask_set(&mut second, &golden(STOCK), None);
    assert!(refused(&late, "ConfigChanged"), "{late}");
    let follow = next_answer(&mut second);
    assert_eq!(base_of(&follow), base);
    assert_eq!(follow["config"], golden(FULL));
}

/// S1b-C6 (downgraded connector): a stored config of a newer format is left untouched, is never
/// rewritten, and a store over it is refused.
#[test]
fn c6_a_newer_stored_file_is_left_untouched_and_never_rewritten() {
    let s = service();
    let (_owner, token) = s.setup(20);
    let mut newer = golden(FULL);
    newer["format"] = json!(3);
    let bytes = (serde_json::to_string_pretty(&newer).unwrap() + "\n").into_bytes();
    std::fs::write(stored_path(&s), &bytes).unwrap();
    let Service { server, dir, .. } = s;
    drop(server);
    let again = service_in(dir, Duration::from_mins(30));
    let mut back = again.login(&token);
    let _ = ask(&mut back, &get());
    assert_eq!(std::fs::read(stored_path(&again)).unwrap(), bytes);
    let answer = ask_set(&mut back, &golden(FULL), Some(&sha(&bytes)));
    assert_eq!(answer["type"], "Error", "{answer}");
    assert_eq!(
        std::fs::read(stored_path(&again)).unwrap(),
        bytes,
        "never rewritten"
    );
}

/// S1b-C28: a Reset keeps the stored config; a new setup on the same directory reads the same
/// `MachineConfig`, with the same base.
#[test]
fn c28_a_reset_keeps_the_stored_config() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let cfg = golden(FULL);
    let base = base_of(&ask_set(&mut owner, &cfg, None));
    let file_before = stored(&s).unwrap();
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
    assert!(
        exits.recv_timeout(Duration::from_secs(30)).is_ok(),
        "the connector leaves for the reset"
    );
    let Service { server, dir, .. } = s;
    server.wipe().unwrap();
    assert_eq!(
        std::fs::read(curvyo_connector_io::machine_dir::path_of(
            dir.path(),
            "machine-config.json"
        ))
        .unwrap(),
        file_before,
        "the file survives the wipe byte for byte"
    );
    let again = service_in(dir, Duration::from_mins(30));
    let (mut fresh, _) = again.setup(20);
    let got = ask(&mut fresh, &get());
    assert_eq!(got["config"], cfg);
    assert_eq!(base_of(&got), base);
}

/// S1b-C1 (stored shape): the configs of format 1 that hold fewer sections are stored and read
/// back unchanged, chained on their bases.
#[test]
fn c1_partial_format_1_configs_store_and_read_back_unchanged() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let mut base: Option<String> = None;
    let mut last = Value::Null;
    for cfg in [golden(EMPTY), golden(MARKER), golden(STOCK), golden(FULL)] {
        let answer = ask_set(&mut owner, &cfg, base.as_deref());
        base = Some(base_of(&answer));
        last = cfg;
    }
    let got = ask(&mut owner, &get());
    assert_eq!(got["config"], last);
    let text = String::from_utf8(stored(&s).unwrap()).unwrap();
    assert!(text.contains("\"format\": 1"), "{text}");
}

/// A config that is not an object, or a missing base, stores nothing.
#[test]
fn c3_a_malformed_config_body_is_refused_and_nothing_is_stored() {
    let s = service();
    let (mut owner, _) = s.setup(20);
    let answer = ask(
        &mut owner,
        &parse(&json!({"type": "SetMachineConfig", "config": "not an object", "base": null})),
    );
    assert_eq!(answer["type"], "Error", "{answer}");
    assert!(stored(&s).is_none(), "nothing stored");
}
