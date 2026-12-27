//! `specs/bkdk-canonical-machine-interface` slice 4 step L4 in the connector core: the family
//! table's laser columns, the keys each family lists, which rows ask for `$30` and the
//! refusal of a key at a controller that does not take it (S4-C9 connector half, S4-C11 keys and
//! mode rules, S4-C15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, dialect_keys, row};
use curvyo_connector_core::machine_config::{self, Known};
use curvyo_connector_core::machine_db::{Kind, default_key};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, Machine, Message, Options, Peer, RejectReason, Role,
};
use machine_formats_core::gcode::{LaserSection, MachineConfig};
use machine_formats_core::laser::Dialect as LaserDialect;

fn fixture(name: &str) -> String {
    common::fixture(&format!("canonical/{name}"))
}

const SMOOTHIE_GOLDEN: &str = include_str!(
    "../../machine-formats-core/tests/fixtures/canonical/raster_grey_m4.laser-smoothie.s255.gcode"
);
const FLUIDNC_GOLDEN: &str = include_str!(
    "../../machine-formats-core/tests/fixtures/canonical/raster_grey_m4.laser-fluidnc.s255.gcode"
);

fn machine(family: Family, s_max: Option<u32>, key: Option<LaserDialect>) -> Machine {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Laser))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts { family, s_max }));
    m.set_machine_config(key.map(|dialect| StoredConfig {
        config: MachineConfig {
            spindle: None,
            laser: Some(LaserSection::new(dialect)),
            outputs: Vec::new(),
        },
        base: "b1".to_owned(),
    }));
    m
}

fn upload(m: &mut Machine, text: &str) -> Vec<Message> {
    let mut out = m.handle(Event::Message(
        Message::SubmitJob {
            job_id: common::job_id(),
            name: "job.ngc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
        },
        Peer::new("Laptop", Role::Owner),
    ));
    out.messages.extend(
        m.handle(Event::Message(
            common::chunk(0, text),
            Peer::new("Laptop", Role::Owner),
        ))
        .messages,
    );
    out.messages
}

fn refusal(messages: &[Message]) -> (RejectReason, String) {
    messages
        .iter()
        .find_map(|m| match m {
            Message::JobRejected {
                reason, detail: d, ..
            } => Some((
                *reason,
                d.as_ref().map_or(String::new(), |d| d.text.clone()),
            )),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no refusal in {messages:?}"))
}

fn held(m: &Machine) -> String {
    m.held_job().expect("a held job").text.to_string()
}

#[test]
fn s4_c11_the_laser_columns_per_family() {
    let table = [
        (Family::Grbl, true, true),
        (Family::GrblHal, true, true),
        (Family::LinuxCnc, false, false),
        (Family::Smoothie, true, false),
        (Family::Duet, false, false),
    ];
    for (family, laser, laser_continue) in table {
        let r = row(family);
        assert_eq!(
            (r.laser, r.laser_continue),
            (laser, laser_continue),
            "{}",
            r.name
        );
    }
}

#[test]
fn s4_c11_only_smoothieware_takes_either_mode_and_a_job_of_either_is_taken() {
    for family in [
        Family::Grbl,
        Family::GrblHal,
        Family::LinuxCnc,
        Family::Smoothie,
        Family::Duet,
    ] {
        assert_eq!(
            row(family).takes_either_mode,
            family == Family::Smoothie,
            "{}",
            row(family).name
        );
    }
    // a machine started as a spindle machine still takes the laser job, by its E1 line
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(Family::Smoothie);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Smoothie,
        s_max: None,
    }));
    let told = upload(&mut m, &fixture("raster_grey_m4.ngc"));
    assert!(
        told.iter()
            .any(|m| matches!(m, Message::JobAccepted { .. })),
        "{told:?}"
    );
    assert_eq!(held(&m), SMOOTHIE_GOLDEN);
}

#[test]
fn s4_c9_each_family_lists_the_laser_keys_it_takes_and_nobody_lists_marlin() {
    let has = |family, key: &str| dialect_keys(family).iter().any(|k| k == key);
    assert!(has(Family::Grbl, "laser-fluidnc"));
    assert!(!has(Family::GrblHal, "laser-fluidnc"));
    assert!(has(Family::Smoothie, "laser-smoothie"));
    assert!(!has(Family::Grbl, "laser-smoothie"));
    assert!(!has(Family::Duet, "laser-smoothie"));
    for family in [
        Family::Grbl,
        Family::GrblHal,
        Family::LinuxCnc,
        Family::Smoothie,
        Family::Duet,
    ] {
        assert!(!has(family, "laser-marlin"), "{}", row(family).name);
    }
    // nothing that was listed before is gone
    assert!(has(Family::Grbl, "laser-grbl") && has(Family::GrblHal, "laser-grblhal"));
    assert_eq!(dialect_keys(Family::Duet), ["mill-duet"]);
}

#[test]
fn s4_c9_a_key_a_controller_does_not_take_is_refused_at_set_and_at_every_job() {
    for (family, controller, key) in [
        (Family::Grbl, "GRBL", LaserDialect::Marlin),
        (Family::Smoothie, "Smoothieware", LaserDialect::Marlin),
        (Family::GrblHal, "grblHAL", LaserDialect::FluidNc),
        (Family::Grbl, "GRBL", LaserDialect::Smoothie),
    ] {
        let config = MachineConfig {
            spindle: None,
            laser: Some(LaserSection::new(key)),
            outputs: Vec::new(),
        };
        let keys = dialect_keys(family);
        let known = Known {
            travel: None,
            dialect_keys: Some(&keys),
            controller,
        };
        let told = machine_config::check(&config, &known).unwrap_err().0;
        assert_eq!(
            told,
            format!(
                "laser.dialect: {} is not for a {controller} controller",
                key.key()
            )
        );
        let mut m = machine(family, Some(255), Some(key));
        let (reason, text) = refusal(&upload(&mut m, &fixture("raster_grey_m4.ngc")));
        assert_eq!(reason, RejectReason::NotCanonical);
        assert_eq!(text, told);
        assert!(m.held_job().is_none());
    }
}

#[test]
fn s4_c11_a_smoothie_laser_job_is_translated_with_its_own_key_and_needs_no_maximum() {
    for config_key in [None, Some(LaserDialect::Smoothie)] {
        let mut m = machine(Family::Smoothie, None, config_key);
        let told = upload(&mut m, &fixture("raster_grey_m4.ngc"));
        assert!(
            told.iter()
                .any(|m| matches!(m, Message::JobAccepted { .. })),
            "{told:?}"
        );
        assert_eq!(held(&m), SMOOTHIE_GOLDEN);
    }
}

#[test]
fn s4_c11_the_mode_rule_holds_for_the_families_without_a_laser_key() {
    for (family, name) in [(Family::Duet, "Duet"), (Family::LinuxCnc, "LinuxCNC")] {
        let mut m = machine(family, Some(255), None);
        let (reason, text) = refusal(&upload(&mut m, &fixture("raster_grey_m4.ngc")));
        assert_eq!(reason, RejectReason::ModeMismatch, "{name}");
        assert_eq!(text, format!("{name} takes spindle jobs only for now"));
    }
}

#[test]
fn s4_c15_dollar_30_is_asked_only_for_a_controller_scaled_row() {
    let missing = "The controller reports no S maximum";
    // GRBL and grblHAL rows, and FluidNC (GRBL's `$30`), need it
    for (family, key) in [
        (Family::Grbl, None),
        (Family::GrblHal, None),
        (Family::Grbl, Some(LaserDialect::FluidNc)),
    ] {
        let mut m = machine(family, None, key);
        assert_eq!(
            refusal(&upload(&mut m, &fixture("raster_grey_m4.ngc"))),
            (RejectReason::NotCanonical, missing.to_owned()),
            "{key:?}"
        );
    }
    // FluidNC with `$30` is the golden, to the byte
    let mut m = machine(Family::Grbl, Some(255), Some(LaserDialect::FluidNc));
    let told = upload(&mut m, &fixture("raster_grey_m4.ngc"));
    assert!(
        told.iter()
            .any(|m| matches!(m, Message::JobAccepted { .. })),
        "{told:?}"
    );
    assert_eq!(held(&m), FLUIDNC_GOLDEN);
}

#[test]
fn s4_c9_the_database_names_the_three_laser_keys_and_nothing_else_new() {
    for (controller, key) in [
        ("grbl", "laser-grbl"),
        ("grblhal", "laser-grblhal"),
        ("fluidnc", "laser-fluidnc"),
        ("smoothieware", "laser-smoothie"),
        ("marlin", "laser-marlin"),
    ] {
        assert_eq!(
            default_key(Kind::Laser, controller),
            Some(key),
            "{controller}"
        );
    }
    for controller in ["linuxcnc", "duet", "ruida", "redline", "nonsense", ""] {
        assert_eq!(default_key(Kind::Laser, controller), None, "{controller}");
    }
    // a mill is never mapped to the new controllers' laser keys, nor FluidNC and Marlin to a mill key
    for controller in ["fluidnc", "marlin"] {
        assert_eq!(default_key(Kind::Cnc, controller), None, "{controller}");
    }
}
