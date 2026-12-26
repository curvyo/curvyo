//! Tester's round-3 acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b "no
//! fallback" (Frage r4q1 and ndek, 2026-12-26), at the connector's core. Written from
//! specification.md (S1b-C20, S1b-C32 to S1b-C36) before the implementation was read.
//!
//! Each of the three cases that the connector's translation carries (change raised over a
//! fixture, stock centre, laser home) is sent to a connector that holds the moved machine's
//! config as canonical text, and the held text must equal the dialect golden byte for byte.
//! A refusal is checked by its exact words and its line, and no byte is held.
//!
//! Seam limits (reported, not built): the connector stand-in is `Machine`, not a stream to the
//! virtual GRBL; `CANONICAL_VERSIONS` is a constant, so a version-1 connector is not started over
//! the wire. The travel-top refusal of E6 needs a travel the stand-in cannot be given here.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, sha256_hex};
use curvyo_connector_core::machine_config;
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, JobTool, Machine, Message, Options, Peer, Role, Uuid,
};
use machine_formats_core::gcode::MachineConfig;

const CHANGE_RAISED_NGC: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/change_raised.ngc");
const CHANGE_RAISED_CONFIG: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/change_raised.config.json");
const CHANGE_RAISED_GCODE: &str = include_str!(
    "../../machine-formats-core/tests/fixtures/canonical/change_raised.mill-grbl.gcode"
);
const STOCK_CENTRE_NGC: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/stock_centre.ngc");
const STOCK_CENTRE_CONFIG: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/stock_centre.config.json");
const STOCK_CENTRE_GCODE: &str = include_str!(
    "../../machine-formats-core/tests/fixtures/canonical/stock_centre.mill-grbl.gcode"
);
const LASER_HOME_NGC: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/laser_home.ngc");
const LASER_HOME_GCODE: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/laser_home.laser-grbl.gcode");

/// A config read the way the connector reads a stored file (S1b-C6, S1b-C23).
fn config(json: &str) -> MachineConfig {
    let value: serde_json::Value = serde_json::from_str(json).expect("the config is JSON");
    machine_config::read(&value).expect("the config is valid")
}

fn tool(number: u32, rpm: u32) -> JobTool {
    JobTool {
        number,
        name: None,
        description: None,
        rpm: Some(rpm),
    }
}

fn two_spindle_tools() -> Vec<JobTool> {
    vec![tool(1, 12000), tool(2, 8000)]
}

/// What the connector did with a canonical job: its messages, and the held text if it holds one.
struct Taken {
    messages: Vec<Message>,
    held: Option<String>,
}

/// Sends `text` as a canonical job to a connector that holds `config` for a machine of `family`
/// (its controller reports `$30` 1000 for a laser), in `mode`.
fn send(
    text: &str,
    config: MachineConfig,
    family: Family,
    mode: JobMode,
    tools: Vec<JobTool>,
) -> Taken {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(mode))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(1000),
    }));
    m.set_machine_config(Some(StoredConfig {
        config,
        base: "base".to_owned(),
    }));
    let peer = Peer::new("Laptop", Role::Owner);
    let id = Uuid::from_u128(33);
    m.handle(Event::Message(
        Message::SubmitJob {
            job_id: id,
            name: "job.ngc".into(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools,
        },
        peer.clone(),
    ));
    let out = m.handle(Event::Message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: text.to_owned(),
        },
        peer,
    ));
    Taken {
        messages: out.messages,
        held: m.held_job().map(|job| job.text.to_string()),
    }
}

/// The refusal words of a refused job: the detail's text.
fn refusal_text(taken: &Taken) -> String {
    taken
        .messages
        .iter()
        .find_map(|m| match m {
            Message::JobRejected {
                detail: Some(d), ..
            } => Some(d.text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no refusal with a text: {:?}", taken.messages))
}

fn accepted(taken: &Taken) -> bool {
    taken
        .messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

// ---- S1b-C32 and S1b-C34 and S1b-C35: the held text is the dialect golden, byte for byte ----

#[test]
fn s1b_c32_the_raised_change_job_is_held_as_the_dialect_golden_byte_for_byte() {
    let taken = send(
        CHANGE_RAISED_NGC,
        config(CHANGE_RAISED_CONFIG),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(accepted(&taken), "the connector takes the job");
    assert_eq!(
        taken.held.as_deref(),
        Some(CHANGE_RAISED_GCODE),
        "the held text is the golden"
    );
}

#[test]
fn s1b_c34_the_stock_centre_job_is_held_as_the_dialect_golden_byte_for_byte() {
    let taken = send(
        STOCK_CENTRE_NGC,
        config(STOCK_CENTRE_CONFIG),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(accepted(&taken), "the connector takes the job");
    assert_eq!(
        taken.held.as_deref(),
        Some(STOCK_CENTRE_GCODE),
        "the held text is the golden"
    );
}

#[test]
fn s1b_c35_the_laser_home_job_is_held_as_the_dialect_golden_byte_for_byte() {
    let laser = config(r#"{"format":1,"laser":{"dialect":"laser-grbl"}}"#);
    let taken = send(
        LASER_HOME_NGC,
        laser,
        Family::Grbl,
        JobMode::Laser,
        Vec::new(),
    );
    assert!(accepted(&taken), "the connector takes the job");
    assert_eq!(
        taken.held.as_deref(),
        Some(LASER_HOME_GCODE),
        "the held text is the golden"
    );
}

// ---- S1b-C32: a raised change the moved machine's changer cannot take is refused by name ----

#[test]
fn s1b_c32_a_raised_change_without_a_changer_is_refused_on_its_line_and_no_byte_is_held() {
    // The stock centre's config has no changer with written moves.
    let taken = send(
        CHANGE_RAISED_NGC,
        config(STOCK_CENTRE_CONFIG),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(!accepted(&taken), "not taken");
    assert_eq!(
        refusal_text(&taken),
        "Line 11: a raised change needs a changer with written moves"
    );
    assert_eq!(taken.held, None, "no byte is held");
}

// ---- S1b-C32: the safe Z is checked against the changer and never clamped ----

#[test]
fn s1b_c32_a_safe_z_below_the_changers_safe_z_is_refused_on_its_line_and_never_clamped() {
    // The changer's safe Z is -5 in the config; the job's E6 says -20, which is below it.
    let text = CHANGE_RAISED_NGC.replace("change_safe_z -3", "change_safe_z -20");
    let taken = send(
        &text,
        config(CHANGE_RAISED_CONFIG),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(!accepted(&taken), "not taken");
    assert_eq!(
        refusal_text(&taken),
        "Line 11: change safe Z -20 is below the changer's safe Z (Z -5)"
    );
    assert_eq!(taken.held, None, "no byte is held, nothing is clamped");
}

#[test]
fn s1b_c32_a_safe_z_at_the_changers_safe_z_is_taken_as_the_golden() {
    // At the limit (-5 is the changer's safe Z) the rule does not refuse: the job is taken.
    let text = CHANGE_RAISED_NGC.replace("change_safe_z -3", "change_safe_z -5");
    let taken = send(
        &text,
        config(CHANGE_RAISED_CONFIG),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(accepted(&taken), "the limit is taken");
    assert!(taken.held.is_some(), "a text is held");
}

// ---- S1b-C33: a change height and spin-up of the profile reach the held text ----

#[test]
fn s1b_c33_a_spin_up_of_7_s_changes_the_second_start_dwell_in_the_held_text_only() {
    let json = CHANGE_RAISED_CONFIG.replacen(
        "\"spindle\": {",
        "\"spindle\": {\n    \"change_height_mm\": 45.0,\n    \"spin_up_s\": 7.0,",
        1,
    );
    let taken = send(
        CHANGE_RAISED_NGC,
        config(&json),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(accepted(&taken), "the connector takes the job");
    let held = taken.held.expect("a text is held");
    // The spin-up dwell of the second tool is the golden's `G4 P3` after `M3 S8000`; the other
    // lines do not move. The change height is not written in the golden's changer path.
    let expected = CHANGE_RAISED_GCODE.replace("M3 S8000\nG4 P3\n", "M3 S8000\nG4 P7\n");
    assert_eq!(held, expected, "only the spin-up dwell differs");
}

#[test]
fn s1b_c33_the_change_height_and_spin_up_outside_their_ranges_are_refused_with_their_paths() {
    let low = CHANGE_RAISED_CONFIG.replacen(
        "\"spindle\": {",
        "\"spindle\": {\n    \"change_height_mm\": 0.2,",
        1,
    );
    let value: serde_json::Value = serde_json::from_str(&low).unwrap();
    assert_eq!(
        machine_config::read(&value).unwrap_err().to_string(),
        "spindle.change_height_mm: 0.2 is outside 0.5 to 1000"
    );
    let slow = CHANGE_RAISED_CONFIG.replacen(
        "\"spindle\": {",
        "\"spindle\": {\n    \"spin_up_s\": 40,",
        1,
    );
    let value: serde_json::Value = serde_json::from_str(&slow).unwrap();
    assert_eq!(
        machine_config::read(&value).unwrap_err().to_string(),
        "spindle.spin_up_s: 40 is outside 0 to 30"
    );
}

#[test]
fn s1b_c33_a_default_change_height_and_spin_up_are_not_written_and_the_config_keeps_format_1() {
    let value = serde_json::to_value(config(CHANGE_RAISED_CONFIG)).unwrap();
    let spindle = &value["spindle"];
    assert!(spindle.get("change_height_mm").is_none(), "{value}");
    assert!(spindle.get("spin_up_s").is_none(), "{value}");
    assert_eq!(value["format"], 1);
}

// ---- S1b-C34: a plate on the workpiece needs a touch point, stored or as E7; neither is refused ----

#[test]
fn s1b_c34_a_plate_job_with_neither_a_stored_point_nor_e7_is_refused_by_name_and_no_byte_is_held() {
    // The stock centre's config stores no touch point; the job's E7 line is taken out.
    let text: String = STOCK_CENTRE_NGC
        .lines()
        .filter(|l| !l.starts_with("(curvyo stock_centre"))
        .flat_map(|l| [l, "\n"])
        .collect();
    let taken = send(
        &text,
        config(STOCK_CENTRE_CONFIG),
        Family::Grbl,
        JobMode::Spindle,
        two_spindle_tools(),
    );
    assert!(!accepted(&taken), "not taken");
    let words = refusal_text(&taken);
    let rest = words
        .strip_prefix("Line ")
        .and_then(|r| {
            r.strip_suffix(
                ": a plate on the workpiece needs its touch point in the machine config or the job's stock centre",
            )
        })
        .unwrap_or_else(|| panic!("the refusal names the plate: {words}"));
    assert!(
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == ','),
        "a line number: {words}"
    );
    assert_eq!(taken.held, None, "no byte is held");
}
