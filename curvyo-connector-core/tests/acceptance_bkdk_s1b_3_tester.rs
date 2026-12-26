//! Tester's acceptance tests for `specs/bkdk-canonical-machine-interface` slice 1b, step 3:
//! translation with the stored config and `SubmitJob.tools` (S1b-C9 to S1b-C12, S1b-C21, S1b-C26,
//! S1b-C29). Written from the specification and `ux-notes.md` before the implementation was read.
//! Black-box: the config and the job go in as wire JSON or typed messages, the translated text is
//! read from `held_job()`, the Continue entries from the `JobList` message.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig};
use curvyo_connector_core::machine_config;
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, Machine, Message, Options, Output, Peer, Role, State,
};
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    common::fixture(&format!("canonical/{name}"))
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn send_as(m: &mut Machine, peer: Peer, message: Message) -> Output {
    m.handle(Event::Message(message, peer))
}

fn send(m: &mut Machine, message: Message) -> Output {
    send_as(m, owner(), message)
}

fn parse(v: Value) -> Message {
    let text = v.to_string();
    serde_json::from_value(v).unwrap_or_else(|e| panic!("does not decode: {text} ({e})"))
}

fn json_of(m: &Message) -> Value {
    serde_json::to_value(m).unwrap()
}

/// A connected controller of `family` that drives `mode`, with `$30` = `s_max` (None: no maximum).
fn machine_of(family: Family, mode: JobMode, s_max: Option<u32>) -> Machine {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(mode));
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts { family, s_max }));
    m
}

fn machine(mode: JobMode, s_max: u32) -> Machine {
    machine_of(Family::Grbl, mode, Some(s_max))
}

/// Stores `config` as the connector's config, as the hub does after a `SetMachineConfig`: the
/// config is read with the crate's reader and its base is the SHA-256 of its file text.
fn store(m: &mut Machine, config: &Value) {
    let read =
        machine_config::read(config).unwrap_or_else(|e| panic!("{config} is not read: {}", e.0));
    let (file, _) = machine_config::file_text(&read).unwrap_or_else(|e| panic!("no file: {}", e.0));
    m.set_machine_config(Some(StoredConfig {
        config: read,
        base: sha256_hex(&file),
    }));
}

fn job(text: &str, dialect: Dialect, mode: Option<JobMode>, tools: Option<Value>) -> Message {
    // The wire form, built from the committed golden of the `SubmitJob` of slice 1 so the
    // struct's fields need not be named here; `tools` is the only addition.
    let mut v: Value = serde_json::from_str(&fixture_message("submit_job_rs274ngc.json")).unwrap();
    v["dialect"] = serde_json::to_value(dialect).unwrap();
    v["kind"] = serde_json::to_value(JobKind::Job).unwrap();
    v["mode"] = mode.map_or(Value::Null, |m| serde_json::to_value(m).unwrap());
    v["bytes"] = json!(text.len() as u64);
    v["sha256"] = json!(sha256_hex(text));
    if let Some(tools) = tools {
        v["tools"] = tools;
    }
    parse(v)
}

fn fixture_message(name: &str) -> String {
    common::fixture(&format!("messages/{name}"))
}

/// Announces the job and sends its one chunk; every message the machine answered.
fn upload_with(
    m: &mut Machine,
    dialect: Dialect,
    mode: Option<JobMode>,
    text: &str,
    tools: Option<Value>,
) -> Vec<Message> {
    let mut out = send(m, job(text, dialect, mode, tools)).messages;
    out.extend(send(m, common::chunk(0, text)).messages);
    out
}

fn upload(m: &mut Machine, dialect: Dialect, mode: Option<JobMode>, text: &str) -> Vec<Message> {
    upload_with(m, dialect, mode, text, None)
}

fn accepted(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

/// The refusal's words, the detail's text or the error's message, every one the answer carries.
fn refusal_words(messages: &[Message]) -> Vec<String> {
    messages
        .iter()
        .filter_map(|m| match m {
            Message::JobRejected { detail, .. } => {
                let reason = json_of(m)["reason"].to_string();
                let text = detail.as_ref().map(|d| d.text.clone()).unwrap_or_default();
                Some(format!("{reason} {text}"))
            }
            Message::Error { message, .. } => Some(message.clone()),
            _ => None,
        })
        .collect()
}

fn held(m: &Machine) -> String {
    m.held_job()
        .unwrap_or_else(|| panic!("no held job; state {:?}", m.state()))
        .text
        .to_string()
}

fn run_to_the_end(m: &mut Machine) {
    let out = send(
        m,
        Message::Start {
            job_id: common::job_id(),
        },
    );
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, curvyo_connector_core::ControllerCommand::Start { .. })),
        "{out:?}"
    );
    m.handle(Event::Progress {
        line: 10,
        elapsed_ms: 500,
    });
    m.handle(Event::JobFinished { elapsed_ms: 900 });
}

/// Tool table of `hello_mill.ngc` (T1 and T2 are its two tools).
fn tools_table() -> Value {
    json!([
        {"number": 1, "name": "Drill 3 mm", "description": "Drill 3 mm, 2 flutes", "rpm": 12000},
        {"number": 2, "name": "Ball 3 mm", "description": "Ball 3 mm, 2 flutes", "rpm": 8000}
    ])
}

/// A spindle section with a described change and a manual pause with probe, the shape of the
/// `config_v1.json` golden (no changer). No header or footer lines.
fn described_change() -> Value {
    json!({
        "dialect": "mill-grbl",
        "change": {
            "safe_z_mm": -5.0,
            "change_at_mm": [-20.0, -30.0],
            "spin_down_s": 3.0,
            "measure": {"sensor": {"at_mm": [-30.0, -40.0], "top_z_mm": -45.0}},
            "probe_feed_mm_min": 50.0,
            "max_probe_travel_mm": 40.0,
            "route_mm": [[-20.0, -60.0]]
        },
        "probe": {"on": true, "plate_mm": 12.5, "feed_mm_min": 60.0, "distance_mm": 30.0}
    })
}

fn config_with_spindle(spindle: &Value) -> Value {
    json!({"format": 1, "spindle": spindle})
}

fn is_move(line: &str) -> bool {
    ["G0 ", "G1 ", "G00 ", "G01 ", "G2 ", "G3 "]
        .iter()
        .any(|p| line.starts_with(p))
}

fn position_of(lines: &[&str], wanted: &str) -> usize {
    let found: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == wanted)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "`{wanted}` must be written exactly once: {found:?}"
    );
    found[0]
}

// ---------------------------------------------------------------------------------------------
// S1b-C9: header and footer lines
// ---------------------------------------------------------------------------------------------

/// S1b-C9: header lines sit after the dialect's start-up lines and before the first move, footer
/// lines after the last move, one per row, exactly as typed.
#[test]
fn c9_header_lines_follow_the_start_up_lines_and_footer_follows_the_last_move() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({
            "dialect": "mill-grbl",
            "header": ["(maker header one)", "(maker header two)"],
            "footer": ["(maker footer one)"]
        })),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    let lines: Vec<&str> = text.lines().collect();
    let h1 = position_of(&lines, "(maker header one)");
    let h2 = position_of(&lines, "(maker header two)");
    let f1 = position_of(&lines, "(maker footer one)");
    assert_eq!(h2, h1 + 1, "header rows keep their order, one per row");
    let first_move = lines.iter().position(|l| is_move(l)).expect("a move");
    let last_move = lines.iter().rposition(|l| is_move(l)).expect("a move");
    let start_up = lines
        .iter()
        .position(|l| l.starts_with("G21"))
        .expect("the dialect's start-up G21 line");
    assert!(start_up < h1, "header after the start-up lines: {lines:?}");
    assert!(h2 < first_move, "header before the first move");
    assert!(f1 > last_move, "footer after the last move");
}

/// S1b-C9: `{tool}` and `{rpm}` are replaced by the translator; every other text is written
/// unchanged, `{foo}` included. The values are the job's own tool and its program speed.
#[test]
fn c9_tool_and_rpm_tokens_are_filled_and_other_braces_stay_as_typed() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({
            "dialect": "mill-grbl",
            "header": ["(tool {tool} at {rpm} rpm)", "(keep {foo} as typed)"]
        })),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(
        !text.contains("{tool}") && !text.contains("{rpm}"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "(keep {foo} as typed)"), "{text}");
    let filled = text
        .lines()
        .find(|l| l.starts_with("(tool ") && l.ends_with(" rpm)"))
        .unwrap_or_else(|| panic!("no filled tool line: {text}"));
    let parts: Vec<&str> = filled
        .trim_matches(|c| c == '(' || c == ')')
        .split(' ')
        .collect();
    assert_eq!(parts.len(), 5, "{filled}");
    let tool: u32 = parts[1]
        .parse()
        .unwrap_or_else(|_| panic!("tool not a number: {filled}"));
    let rpm: u32 = parts[3]
        .parse()
        .unwrap_or_else(|_| panic!("rpm not a number: {filled}"));
    assert!(tool == 1 || tool == 2, "a tool of the job: {filled}");
    assert!(
        rpm == 12000 || rpm == 8000,
        "a speed of the program: {filled}"
    );
}

/// S1b-C9 (laser): `{s_max}` is replaced by the `S` maximum the job translates with ($30 = 1000).
#[test]
fn c9_s_max_is_replaced_in_a_laser_job_header_and_footer() {
    let mut m = machine(JobMode::Laser, 1000);
    store(
        &mut m,
        &json!({
            "format": 1,
            "laser": {"dialect": "laser-grbl", "header": ["(max S {s_max})"], "footer": ["(end S {s_max})"]}
        }),
    );
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("raster_grey_m4.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(text.lines().any(|l| l == "(max S 1000)"), "{text}");
    assert!(text.lines().any(|l| l == "(end S 1000)"), "{text}");
    assert!(!text.contains("{s_max}"), "{text}");
}

/// S1b-C9 (spindle, `{s_max}`): the 3q0n S3-C6 golden keeps `{s_max}` as typed in a spindle job
/// (plan step 3 decision). The spec's "replaced" is read for laser jobs only; this asserts the plan.
#[test]
fn c9_s_max_in_a_spindle_header_stays_as_typed_per_3q0n_s3_c6() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl", "header": ["(spindle {s_max})"]})),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    assert!(held(&m).lines().any(|l| l == "(spindle {s_max})"));
}

/// S1b-C9 with the job's own rows: a header line that is not printable ASCII is stored as typed
/// (S1b-C4 is the store) and the translation that would write it is refused (plan step 3 decision,
/// Proposal: "a translated text with a byte outside printable ASCII is refused `NotAscii`").
#[test]
fn c9_a_non_ascii_header_is_stored_and_the_job_that_writes_it_is_refused() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl", "header": ["(caf\u{e9})"]})),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(
        !accepted(&told),
        "a non-ASCII translation is not taken: {told:?}"
    );
    let words = refusal_words(&told);
    assert!(
        words.iter().any(|w| w.to_lowercase().contains("ascii")),
        "the refusal names the byte problem: {words:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// S1b-C11: no config means the slice 1 defaults
// ---------------------------------------------------------------------------------------------

/// S1b-C11: a connector that holds no config translates a canonical job with the defaults of
/// slice 1, byte for byte the kind's default dialect.
#[test]
fn c11_no_config_streams_the_slice_one_text_and_completes() {
    let mut m = machine(JobMode::Spindle, 1000);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    assert_eq!(held(&m), fixture("hello_mill.mill-grbl.gcode"));
    run_to_the_end(&mut m);
    assert!(matches!(m.state(), State::Done { .. }), "{:?}", m.state());
}

/// S1b-C11: a config that holds only a laser section leaves a spindle job at the defaults.
#[test]
fn c11_a_laser_only_config_leaves_a_spindle_job_at_the_defaults() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &json!({"format": 1, "laser": {"dialect": "laser-grbl", "header": ["(laser only)"]}}),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    assert_eq!(held(&m), fixture("hello_mill.mill-grbl.gcode"));
}

/// S1b-C10 (last clause): a machine with a spindle section but no tool-change description and no
/// lines writes the same bytes as a machine with no config.
#[test]
fn c10_a_spindle_section_without_a_description_writes_the_bytes_of_no_config() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl"})),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    assert_eq!(held(&m), fixture("hello_mill.mill-grbl.gcode"));
}

/// S1b-C11 (laser): a laser job with no config at $30 = 255 is the slice 1 golden.
#[test]
fn c11_a_laser_job_with_no_config_keeps_the_slice_one_bytes() {
    let mut m = machine(JobMode::Laser, 255);
    let told = upload(
        &mut m,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("raster_grey_m4.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
    assert_eq!(held(&m), fixture("raster_grey_m4.laser-grbl.s255.gcode"));
}

// ---------------------------------------------------------------------------------------------
// S1b-C10: the tool-change description and SubmitJob.tools
// ---------------------------------------------------------------------------------------------

/// S1b-C10: a described change streams the tool comments of the job's table: the header names the
/// tool with its description, the pause with its name ("Tool change: T2 <name>", 3q0n goldens).
#[test]
fn c10_a_described_change_names_each_tool_from_the_jobs_table() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(&mut m, &config_with_spindle(&described_change()));
    let told = upload_with(
        &mut m,
        Dialect::Rs274ngc,
        None,
        &fixture("hello_mill.ngc"),
        Some(tools_table()),
    );
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(
        text.lines().any(|l| l == "(T2: Ball 3 mm, 2 flutes)"),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.contains("Tool change: T2 Ball 3 mm")),
        "the pause names T2 with its name: {text}"
    );
    assert_ne!(
        text,
        fixture("hello_mill.mill-grbl.gcode"),
        "the change is written"
    );
    assert!(!text.contains('{'), "no token left: {text}");
}

/// S1b-C10: a tool that the job table does not list is named `T<n>` (x7wr decision 5, plan).
#[test]
fn c10_a_tool_missing_from_the_table_is_named_t_n() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(&mut m, &config_with_spindle(&described_change()));
    let only_one = json!([{"number": 1, "name": "Drill 3 mm", "description": "Drill 3 mm, 2 flutes", "rpm": 12000}]);
    let told = upload_with(
        &mut m,
        Dialect::Rs274ngc,
        None,
        &fixture("hello_mill.ngc"),
        Some(only_one),
    );
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(
        text.lines().any(|l| l.contains("Tool change: T2")),
        "{text}"
    );
    assert!(
        !text.contains("Ball 3 mm"),
        "a name the table does not hold: {text}"
    );
    assert!(!text.contains("Ball 3 mm"), "{text}");
}

/// S1b-C10 (wire, plan step 4): `SubmitJob` without `tools` still decodes (an older client), and
/// the table round-trips with its number, name, description and rpm.
#[test]
fn c10_submit_job_tools_decode_and_round_trip_and_the_field_is_optional() {
    let without = parse(json!({
        "type": "SubmitJob",
        "job_id": "67e55044-10b1-426f-9247-bb680e5fe0c8",
        "name": "hello_mill.ngc",
        "kind": "Job",
        "dialect": "rs274ngc",
        "mode": null,
        "bytes": 330,
        "sha256": "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd",
        "step_um": null
    }));
    assert_eq!(json_of(&without)["type"], "SubmitJob");
    assert!(json_of(&without).get("tools").is_none_or(Value::is_null));

    let with = parse(json!({
        "type": "SubmitJob",
        "job_id": "67e55044-10b1-426f-9247-bb680e5fe0c8",
        "name": "hello_mill.ngc",
        "kind": "Job",
        "dialect": "rs274ngc",
        "mode": null,
        "bytes": 330,
        "sha256": "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd",
        "step_um": null,
        "tools": [
            {"number": 2, "name": "Ball 3 mm", "description": "Ball 3 mm, 2 flutes", "rpm": 8000},
            {"number": 1}
        ]
    }));
    let back = json_of(&with);
    assert_eq!(back["tools"][0]["number"], 2);
    assert_eq!(back["tools"][0]["name"], "Ball 3 mm");
    assert_eq!(back["tools"][0]["description"], "Ball 3 mm, 2 flutes");
    assert_eq!(back["tools"][0]["rpm"], 8000);
    assert_eq!(back["tools"][1]["number"], 1);
    assert_eq!(parse(back.clone()), with, "round trip");
}

/// S1b-C10 / C12 (core): a job of an older client with no `tools` table is accepted with a config
/// that names tools; the tool lines are `T<n>` (defaults for the table).
#[test]
fn c10_a_job_without_a_table_still_takes_a_described_change() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(&mut m, &config_with_spindle(&described_change()));
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    assert!(held(&m).lines().any(|l| l.contains("Tool change: T2")));
}

// ---------------------------------------------------------------------------------------------
// S1b-C12 (core side): the next job streams the newest stored line. The owners' messages, the
// stale base and the push to the other owner are the connector's session (see the io test file).
// ---------------------------------------------------------------------------------------------

#[test]
fn c12_the_next_job_streams_the_newest_stored_line() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl", "header": ["(line one)"]})),
    );
    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl", "header": ["(line two)"]})),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(text.lines().any(|l| l == "(line two)"), "{text}");
    assert!(!text.contains("(line one)"), "{text}");
}

// ---------------------------------------------------------------------------------------------
// S1b-C21: laser S scaled with the controller's $30
// ---------------------------------------------------------------------------------------------

/// S1b-C21: a laser `S` is scaled with the controller's `$30`: 255 at $30 = 1000 is 1000, and
/// every other value of the $30 = 255 golden is scaled by 1000/255 (rounded).
#[test]
fn c21_a_laser_s_scales_with_dollar_30_against_the_255_golden() {
    let mut big = machine(JobMode::Laser, 1000);
    store(
        &mut big,
        &json!({"format": 1, "laser": {"dialect": "laser-grbl"}}),
    );
    let told = upload(
        &mut big,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("raster_grey_m4.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
    let scaled = held(&big);

    let golden = fixture("raster_grey_m4.laser-grbl.s255.gcode");
    let s_of = |text: &str| -> Vec<u32> {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .filter_map(|w| w.strip_prefix('S'))
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    let at_255 = s_of(&golden);
    let at_1000 = s_of(&scaled);
    assert!(!at_255.is_empty(), "the golden holds S words");
    // The raster may split a run differently at another scale, so the lines are not compared one
    // by one: every S of the $30 = 255 text has its scaled value (within 1) in the $30 = 1000 text.
    for a in &at_255 {
        let expected = f64::from(*a) * 1000.0 / 255.0;
        assert!(
            at_1000
                .iter()
                .any(|b| (f64::from(*b) - expected).abs() <= 1.0),
            "S{a} at $30=255 has no S{expected:.1} at $30=1000: {at_1000:?}\n{scaled}"
        );
    }
    assert!(
        at_1000.iter().all(|b| *b <= 1000),
        "no S above $30: {at_1000:?}"
    );
    assert!(
        at_1000.contains(&1000),
        "the full power is $30: {at_1000:?}"
    );
}

/// S1b-C21: a controller that reports no maximum refuses a laser job with the words of
/// `ux-notes.md` ("The controller reports no S maximum"), nothing held; a spindle job is not refused.
#[test]
fn c21_a_controller_without_a_maximum_refuses_a_laser_job_in_the_ux_words() {
    for s_max in [None, Some(0), Some(65_536)] {
        let mut m = machine_of(Family::Grbl, JobMode::Laser, s_max);
        let told = upload(
            &mut m,
            Dialect::Rs274ngc,
            Some(JobMode::Laser),
            &fixture("raster_grey_m4.ngc"),
        );
        assert!(!accepted(&told), "{s_max:?}: {told:?}");
        let words = refusal_words(&told);
        assert!(
            words
                .iter()
                .any(|w| w.contains("The controller reports no S maximum")),
            "{s_max:?}: the ux-notes words: {words:?}"
        );
        assert!(m.held_job().is_none(), "{s_max:?}");
    }
    let mut spindle = machine_of(Family::Grbl, JobMode::Spindle, None);
    let told = upload(
        &mut spindle,
        Dialect::Rs274ngc,
        None,
        &fixture("hello_mill.ngc"),
    );
    assert!(accepted(&told), "a spindle job needs no maximum: {told:?}");
}

/// S1b-C21 (plan step 5): `laser-grbl` with analog air writes no `M67` (adrs.md: the translator must
/// not write `M67` for `laser-grbl`). The grblHAL side is not checked here: no air-word job could be
/// built black-box in this step (reported as a gap).
#[test]
fn c21_laser_grbl_with_analog_air_writes_no_m67() {
    let mut grbl = machine(JobMode::Laser, 255);
    store(
        &mut grbl,
        &json!({"format": 1, "laser": {"dialect": "laser-grbl", "air": {"analog": {"output": 2, "default_flow_pct": 80}}}}),
    );
    let told = upload(
        &mut grbl,
        Dialect::Rs274ngc,
        Some(JobMode::Laser),
        &fixture("raster_grey_m4.ngc"),
    );
    assert!(accepted(&told), "{told:?}");
    assert!(!held(&grbl).contains("M67"), "laser-grbl writes no M67");
}

// ---------------------------------------------------------------------------------------------
// S1b-C29: a held job keeps its translation
// ---------------------------------------------------------------------------------------------

/// S1b-C29: a job held with header A keeps A after the config is changed to B; the streamed text
/// is the held text, the job runs to its end.
#[test]
fn c29_a_held_job_keeps_the_translation_made_when_it_was_assembled() {
    let mut m = machine(JobMode::Spindle, 1000);
    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl", "header": ["(first line)"]})),
    );
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(accepted(&told), "{told:?}");
    let held_text = held(&m);
    assert!(held_text.lines().any(|l| l == "(first line)"));

    store(
        &mut m,
        &config_with_spindle(&json!({"dialect": "mill-grbl", "header": ["(second line)"]})),
    );
    assert_eq!(
        held(&m),
        held_text,
        "the held text does not follow the config"
    );
    assert!(!held(&m).contains("(second line)"));

    run_to_the_end(&mut m);
    assert!(matches!(m.state(), State::Done { .. }), "{:?}", m.state());
}

// ---------------------------------------------------------------------------------------------
// Job-time refusals (plan step 9)
// ---------------------------------------------------------------------------------------------

/// S1b-C23 / plan step 9: a stored dialect key the controller family lacks refuses the job, the
/// refusal names the key; a key the connector does not know is refused with "newer connector".
#[test]
fn refusals_a_dialect_key_the_controller_lacks_and_an_unknown_key() {
    let mut lacks = machine(JobMode::Spindle, 1000);
    store(
        &mut lacks,
        &config_with_spindle(&json!({"dialect": "mill-grblhal", "header": ["(x)"]})),
    );
    let told = upload(
        &mut lacks,
        Dialect::Rs274ngc,
        None,
        &fixture("hello_mill.ngc"),
    );
    assert!(
        !accepted(&told),
        "a key GRBL 1.1 lacks is refused: {told:?}"
    );
    assert!(
        refusal_words(&told)
            .iter()
            .any(|w| w.contains("mill-grblhal")),
        "{told:?}"
    );

    let mut unknown = machine(JobMode::Spindle, 1000);
    unknown.set_config_unreadable(true);
    let told = upload(
        &mut unknown,
        Dialect::Rs274ngc,
        None,
        &fixture("hello_mill.ngc"),
    );
    assert!(!accepted(&told), "an unknown key is not taken: {told:?}");
    assert!(
        refusal_words(&told)
            .iter()
            .any(|w| w.contains("newer connector")),
        "{told:?}"
    );
}

/// S1b-C6 (job side): a stored config of a newer format refuses canonical jobs with "needs a newer
/// connector", and a dialect-text job of the same machine is still taken.
#[test]
fn refusals_a_newer_stored_config_refuses_canonical_jobs_and_takes_dialect_text() {
    let mut m = machine(JobMode::Spindle, 1000);
    m.set_config_newer(true);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(!accepted(&told), "{told:?}");
    assert!(
        refusal_words(&told)
            .iter()
            .any(|w| w.contains("needs a newer connector")),
        "{told:?}"
    );
    let text = upload(
        &mut m,
        Dialect::Gcode,
        Some(JobMode::Spindle),
        &fixture("hello_mill.mill-grbl.gcode"),
    );
    assert!(accepted(&text), "dialect text still taken: {text:?}");
}

/// S1b-C4 / plan step 9: a scenario D plate on the workpiece with no touch point is refused with
/// "a plate on the workpiece needs its touch point in the machine config" (plan decision), either
/// at the store or at the job that writes the change.
#[test]
fn refusals_a_plate_on_the_workpiece_without_a_touch_point() {
    let config = config_with_spindle(&json!({
        "dialect": "mill-grbl",
        "change": {
            "safe_z_mm": -5.0,
            "change_at_mm": [-20.0, -30.0],
            "spin_down_s": 3.0,
            "measure": {"plate_on_stock": {"thickness_mm": 10.0}},
            "probe_feed_mm_min": 50.0,
            "max_probe_travel_mm": 40.0,
            "route_mm": [[-20.0, -60.0]]
        },
        "probe": {"on": false, "plate_mm": 12.5, "feed_mm_min": 60.0, "distance_mm": 30.0}
    }));
    if let Err(refusal) = machine_config::read(&config) {
        // The store itself refuses it: the cause must name the touch point.
        assert!(refusal.0.contains("touch point"), "{}", refusal.0);
        return;
    }
    let mut m = machine(JobMode::Spindle, 1000);
    store(&mut m, &config);
    let told = upload(&mut m, Dialect::Rs274ngc, None, &fixture("hello_mill.ngc"));
    assert!(!accepted(&told), "{told:?}");
    assert!(
        refusal_words(&told)
            .iter()
            .any(|w| w.contains("touch point")),
        "{told:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// S1b-C26: a described change, interrupted at every output line
// ---------------------------------------------------------------------------------------------

fn restart_of(m: &Machine) -> Option<(Value, Value)> {
    let list = json_of(&m.job_list());
    list["waiting"]
        .as_array()?
        .iter()
        .find(|row| !row["interrupted_at"].is_null())
        .map(|row| (row["restart_line"].clone(), row["restart_cause"].clone()))
}

/// S1b-C26: a described tool-change job, sent as canonical text and interrupted at every output
/// line, is offered the same restart as the same translated text sent as dialect text (S1-C24,
/// with the config). A line inside the change restarts before it, on both paths alike.
#[test]
fn c26_a_described_change_job_restarts_where_its_dialect_text_restarts_at_every_line() {
    let mut canon = machine(JobMode::Spindle, 1000);
    store(&mut canon, &config_with_spindle(&described_change()));
    let told = upload_with(
        &mut canon,
        Dialect::Rs274ngc,
        None,
        &fixture("hello_mill.ngc"),
        Some(tools_table()),
    );
    assert!(accepted(&told), "{told:?}");
    let translated = held(&canon);
    let line_count = translated.lines().count() as u32;
    assert!(line_count > 40, "a real job: {line_count} lines");

    // Neither side is sent a `SubmitJobMap` (the map's passes are canonical lines of the job and
    // the app's, not this crate's, to count; the connector-io test `grbl_continue_bkdk_s1b` runs
    // both with the map and a bench), so both restart from the text's own lines and must agree.
    let mut moved = 0;
    for line in 1..=line_count {
        let mut a = machine(JobMode::Spindle, 1000);
        store(&mut a, &config_with_spindle(&described_change()));
        upload_with(
            &mut a,
            Dialect::Rs274ngc,
            None,
            &fixture("hello_mill.ngc"),
            Some(tools_table()),
        );
        let _ = send(
            &mut a,
            Message::Start {
                job_id: common::job_id(),
            },
        );
        a.handle(Event::Progress {
            line,
            elapsed_ms: 100,
        });
        a.handle(Event::ControllerLost);

        let mut d = machine(JobMode::Spindle, 1000);
        upload(&mut d, Dialect::Gcode, Some(JobMode::Spindle), &translated);
        let _ = send(
            &mut d,
            Message::Start {
                job_id: common::job_id(),
            },
        );
        d.handle(Event::Progress {
            line,
            elapsed_ms: 100,
        });
        d.handle(Event::ControllerLost);

        // not vacuous: both jobs are listed as interrupted with a restart line at every stop
        assert!(restart_of(&a).is_some(), "line {line}: no restart row");
        if restart_of(&a).is_some_and(|(at, _)| at != json!(1)) {
            moved += 1;
        }
        assert_eq!(
            restart_of(&a),
            restart_of(&d),
            "line {line} of {line_count}: the canonical job's restart differs from the dialect text's"
        );
    }
    assert!(moved > 10, "restarts past the head are compared: {moved}");
}
