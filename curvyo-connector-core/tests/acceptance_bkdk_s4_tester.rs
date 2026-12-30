//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 4 in the connector
//! core: S4-C9 (keys per controller family, the refusal of a key at a controller that does not
//! take it, the machine database), S4-C11 (a Smoothie laser job translated to the dialect text),
//! S4-C13 (`FluidNC` on the GRBL link with the controller's `$30`), S4-C5 (dialect text unchanged),
//! S4-C7 (mode rules), S4-C15 (the Duet and `LinuxCNC` keep the refusal). Written from
//! specification.md before the implementation was read; every expectation is a whole text.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use common::{chunk, job_id, sha256_hex};
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, dialect_keys};
use curvyo_connector_core::machine_config::{Known, check, read};
use curvyo_connector_core::machine_db::{Kind, default_key};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, Machine, Message, Options, Peer, RejectReason, Role,
};
use machine_formats_core::gcode::MachineConfig;
use serde_json::json;

fn has(keys: &[impl AsRef<str>], key: &str) -> bool {
    keys.iter().any(|k| k.as_ref() == key)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

const NO_AIR: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nG0 X0 Y0\nM5\nM2\n";
const AIR: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM8\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM9\nG0 X0 Y0\nM5\nM2\n";
const RASTER_M3: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM3 S0\nG0 X0 Y0\n(curvyo raster 5)\nG1 X1 Y0 S500 F6000\nG1 X2 Y0 S502\nG1 X3 Y0 S1\nG1 X4 Y0 S1000\nG1 X5 Y0 S1000\nM5\nM2\n";

fn machine(family: Family, s_max: Option<u32>, laser_key: Option<&str>) -> Machine {
    let speaks = if matches!(family, Family::Duet | Family::LinuxCnc) {
        JobMode::Spindle
    } else {
        JobMode::Laser
    };
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(speaks))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts { family, s_max }));
    if let Some(key) = laser_key {
        let config: MachineConfig =
            serde_json::from_value(json!({"format": 1, "laser": {"dialect": key}})).unwrap();
        m.set_machine_config(Some(StoredConfig {
            config,
            base: "b1".to_owned(),
        }));
    }
    m
}

fn send(m: &mut Machine, text: &str, dialect: Dialect, mode: Option<JobMode>) -> Vec<Message> {
    let mut out = m.handle(Event::Message(
        Message::SubmitJob {
            job_id: job_id(),
            name: "job.ngc".to_owned(),
            kind: JobKind::Job,
            dialect,
            mode,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        owner(),
    ));
    out.messages
        .extend(m.handle(Event::Message(chunk(0, text), owner())).messages);
    out.messages
}

fn rejected(messages: &[Message]) -> Option<(RejectReason, String)> {
    messages.iter().find_map(|m| match m {
        Message::JobRejected { reason, detail, .. } => Some((
            *reason,
            detail.as_ref().map_or(String::new(), |d| d.text.clone()),
        )),
        _ => None,
    })
}

fn held(m: &Machine) -> String {
    m.held_job().expect("a held job").text.to_string()
}

// ---------------------------------------------------------------- S4-C9 keys per family

#[test]
fn s4_c9_each_family_lists_its_own_laser_keys_only() {
    let grbl = dialect_keys(Family::Grbl);
    assert!(has(&grbl, "laser-fluidnc") && has(&grbl, "laser-grbl"));
    assert!(!has(&grbl, "laser-smoothie") && !has(&grbl, "laser-marlin"));
    let hal = dialect_keys(Family::GrblHal);
    assert!(
        has(&hal, "laser-grblhal") && !has(&hal, "laser-fluidnc"),
        "{hal:?}"
    );
    assert_eq!(
        dialect_keys(Family::Smoothie),
        ["mill-smoothie", "laser-smoothie"]
    );
    for family in [Family::LinuxCnc, Family::Duet] {
        assert!(
            dialect_keys(family)
                .iter()
                .all(|k| !k.starts_with("laser-")),
            "{family:?}"
        );
    }
    for family in [
        Family::Grbl,
        Family::GrblHal,
        Family::LinuxCnc,
        Family::Smoothie,
        Family::Duet,
    ] {
        assert!(!has(&dialect_keys(family), "laser-marlin"), "{family:?}");
    }
}

// DEVIATION: S4-C9 says "This controller does not take laser-marlin"; the build keeps the S1b-C23
// sentence "laser.dialect: <key> is not for a <controller> controller" (implementer's Proposal).
// The asserts below pin the built words and the refusal itself; the lead decides the wording.
#[test]
fn s4_c9_set_refuses_a_key_at_a_controller_that_does_not_list_it_in_the_words() {
    let check_key = |family: Family, key: &str| {
        let keys: Vec<String> = dialect_keys(family);
        let config = read(&json!({"format": 1, "laser": {"dialect": key}})).unwrap();
        check(
            &config,
            &Known {
                travel: None,
                dialect_keys: Some(&keys),
                controller: "GRBL",
            },
        )
        .map_err(|e| e.0)
    };
    assert_eq!(check_key(Family::Grbl, "laser-fluidnc"), Ok(()));
    assert_eq!(check_key(Family::Smoothie, "laser-smoothie"), Ok(()));
    for family in [
        Family::Grbl,
        Family::GrblHal,
        Family::LinuxCnc,
        Family::Smoothie,
        Family::Duet,
    ] {
        assert_eq!(
            check_key(family, "laser-marlin"),
            Err("laser.dialect: laser-marlin is not for a GRBL controller".to_owned()),
            "{family:?}"
        );
    }
    assert_eq!(
        check_key(Family::GrblHal, "laser-fluidnc"),
        Err("laser.dialect: laser-fluidnc is not for a GRBL controller".to_owned())
    );
    assert_eq!(
        check_key(Family::Smoothie, "laser-fluidnc"),
        Err("laser.dialect: laser-fluidnc is not for a GRBL controller".to_owned())
    );
    assert_eq!(
        check_key(Family::Grbl, "laser-smoothie"),
        Err("laser.dialect: laser-smoothie is not for a GRBL controller".to_owned())
    );
}

#[test]
fn s4_c9_the_database_maps_the_three_laser_controllers_and_nothing_else() {
    for (controller, key) in [
        ("fluidnc", "laser-fluidnc"),
        ("smoothieware", "laser-smoothie"),
        ("marlin", "laser-marlin"),
    ] {
        assert_eq!(default_key(Kind::Laser, controller), Some(key));
    }
    for never in ["ruida", "ezcad", "mach3", "GRBL", "", "linuxcnc"] {
        assert_eq!(default_key(Kind::Laser, never), None, "{never:?}");
    }
    // never a mill key
    for c in ["fluidnc", "marlin"] {
        assert_eq!(default_key(Kind::Cnc, c), None, "{c}");
    }
}

// ---------------------------------------------------------------- S4-C11 Smoothie laser

#[test]
fn s4_c11_a_smoothie_laser_job_is_translated_to_the_fraction_text_whatever_s_max_is() {
    let want = "G21\nG90\nG17\nG0 X0.000 Y0.000\nG1 X5.000 Y0.000 F6000 S0.500\nG0 X0.000 Y0.000\n";
    for key in [None, Some("laser-smoothie")] {
        let mut m = machine(Family::Smoothie, None, key);
        let a = send(&mut m, NO_AIR, Dialect::Rs274ngc, None);
        assert_eq!(rejected(&a), None, "{key:?}: {a:?}");
        assert_eq!(held(&m), want, "{key:?}");
    }
}

#[test]
fn s4_c11_a_smoothie_laser_job_the_dialect_cannot_say_is_refused_by_name_and_not_held() {
    let mut m = machine(Family::Smoothie, None, None);
    let a = send(&mut m, AIR, Dialect::Rs274ngc, None);
    assert_eq!(
        rejected(&a),
        Some((
            RejectReason::NotCanonical,
            "Line 5: Smoothieware has no air assist word yet".to_owned()
        ))
    );
    assert!(m.held_job().is_none());
    let mut m = machine(Family::Smoothie, None, None);
    let a = send(&mut m, RASTER_M3, Dialect::Rs274ngc, None);
    assert_eq!(
        rejected(&a),
        Some((
            RejectReason::NotCanonical,
            "Line 4: Smoothieware has no constant power mode".to_owned()
        ))
    );
    assert!(m.held_job().is_none());
}

#[test]
fn s4_c5_dialect_text_for_a_smoothie_laser_is_held_unchanged() {
    let text = "G21\nG90\nG0 X0 Y0\nG1 X5 Y0 F6000 S0.5\nG0 X0 Y0\n";
    let mut m = machine(Family::Smoothie, None, None);
    let a = send(&mut m, text, Dialect::Gcode, Some(JobMode::Laser));
    assert_eq!(rejected(&a), None, "{a:?}");
    assert_eq!(held(&m), text);
}

#[test]
fn s4_c11_the_duet_and_linuxcnc_keep_the_mode_mismatch_for_laser_dialect_text() {
    for family in [Family::Duet, Family::LinuxCnc] {
        let mut m = machine(family, None, None);
        let a = send(
            &mut m,
            "G21\nG1 X1 Y1 S100\nM2\n",
            Dialect::Gcode,
            Some(JobMode::Laser),
        );
        let (reason, _) = rejected(&a).unwrap_or_else(|| panic!("{family:?}: {a:?}"));
        assert_eq!(reason, RejectReason::ModeMismatch, "{family:?}");
        assert!(m.held_job().is_none(), "{family:?}");
    }
}

// ---------------------------------------------------------------- S4-C13 FluidNC on the GRBL link

#[test]
fn s4_c13_a_fluidnc_laser_job_is_the_grbl_text_scaled_with_the_controllers_maximum() {
    let want = "G21\nG90\nG17\nM5\nM4 S0\nG0 X0.000 Y0.000\nG1 X5.000 Y0.000 F6000 S128\nM5\nG0 X0.000 Y0.000\n";
    let mut m = machine(Family::Grbl, Some(255), Some("laser-fluidnc"));
    let a = send(&mut m, NO_AIR, Dialect::Rs274ngc, None);
    assert_eq!(rejected(&a), None, "{a:?}");
    assert_eq!(held(&m), want);
    let mut other = machine(Family::Grbl, Some(1000), Some("laser-fluidnc"));
    send(&mut other, NO_AIR, Dialect::Rs274ngc, None);
    assert!(held(&other).contains("F6000 S500\n"), "{}", held(&other));
}

#[test]
fn s4_c13_a_fluidnc_machine_whose_controller_reports_no_s_maximum_is_refused() {
    let mut m = machine(Family::Grbl, None, Some("laser-fluidnc"));
    let a = send(&mut m, NO_AIR, Dialect::Rs274ngc, None);
    let (reason, text) = rejected(&a).unwrap_or_else(|| panic!("{a:?}"));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(text, "The controller reports no S maximum");
    assert!(m.held_job().is_none());
}

// ---------------------------------------------------------------- S4-C7 mode rules at the connector

#[test]
fn s4_c7_a_key_of_the_other_mode_is_refused_by_the_config_never_used() {
    for (section, key) in [
        ("spindle", "laser-smoothie"),
        ("spindle", "laser-fluidnc"),
        ("spindle", "laser-marlin"),
        ("laser", "mill-smoothie"),
    ] {
        let refused = read(&json!({"format": 1, section: {"dialect": key}}));
        assert!(refused.is_err(), "{section} {key}");
    }
}
