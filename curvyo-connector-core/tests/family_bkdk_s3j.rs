//! `specs/bkdk-canonical-machine-interface` slice 3 step Q1 in the connector core: the two new
//! families' keys, refusals and table (S3j-C2 keys, S3j-C5, S3j-C6, S3j-C10, S3j-C13, S3j-C16).
//! The twin goldens (a canonical job translated to the bytes of `cnc_smoothie_*` and
//! `cnc_duet_*`) are proved in `curvyo-cnc-core`'s round trip, which offers every golden to a
//! connector of the format's family.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, dialect_keys, row};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, Machine, Message, Options, Peer, RejectReason, Role,
};
use machine_formats_core::gcode::{
    ChangeDescription, Coord, Dialect as Mill, MachineConfig, Measure, SpindleSection, Xy,
};
use machine_formats_core::units::{PlateMm, ProbeFeedMmMin, SpinDownS};

const NEW: [(Family, &str, &str); 2] = [
    (Family::Smoothie, "Smoothieware", "mill-smoothie"),
    (Family::Duet, "Duet", "mill-duet"),
];

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn machine(family: Family, config: Option<MachineConfig>) -> Machine {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(1000),
    }));
    m.set_machine_config(config.map(|config| StoredConfig {
        config,
        base: "b1".to_owned(),
    }));
    m
}

fn upload(m: &mut Machine, text: &str, mode: Option<JobMode>) -> Vec<Message> {
    let mut out = m.handle(Event::Message(
        Message::SubmitJob {
            job_id: common::job_id(),
            name: "job.ngc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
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
    out.messages.extend(
        m.handle(Event::Message(common::chunk(0, text), owner()))
            .messages,
    );
    out.messages
}

fn refusal(messages: &[Message]) -> (RejectReason, u32, String) {
    messages
        .iter()
        .find_map(|m| match m {
            Message::JobRejected {
                reason,
                detail: Some(d),
                ..
            } => Some((*reason, d.line, d.text.clone())),
            Message::JobRejected { reason, .. } => Some((*reason, 0, String::new())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no refusal in {messages:?}"))
}

fn accepted(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

fn fixture(name: &str) -> String {
    common::fixture(&format!("canonical/{name}"))
}

#[test]
fn s3j_c2_each_new_family_lists_its_one_key() {
    for (family, _, key) in NEW {
        // slice 4 added `laser-smoothie` after the mill key (S4-C9)
        assert_eq!(dialect_keys(family)[0], key);
    }
}

#[test]
fn s3j_c2_a_spindle_job_is_taken_with_the_kinds_default_key() {
    for (family, _, _) in NEW {
        let mut m = machine(family, None);
        assert!(accepted(&upload(&mut m, &fixture("hello_mill.ngc"), None)));
        let held = m.held_job().expect("a held job").text.to_string();
        assert!(held.contains("M3 S12000"), "{held}");
    }
}

#[test]
fn s3j_c2_the_duet_job_starts_in_cnc_mode_and_the_smoothie_job_does_not() {
    let mut duet = machine(Family::Duet, None);
    upload(&mut duet, &fixture("hello_mill.ngc"), None);
    let held = duet.held_job().unwrap().text.to_string();
    assert!(held.lines().any(|l| l == "M453"), "{held}");
    let mut smoothie = machine(Family::Smoothie, None);
    upload(&mut smoothie, &fixture("hello_mill.ngc"), None);
    let held = smoothie.held_job().unwrap().text.to_string();
    assert!(!held.lines().any(|l| l == "M453"));
    assert!(
        held.lines().any(|l| l.starts_with(';')),
        "semicolon comments"
    );
}

#[test]
fn s3j_c2_a_laser_job_is_refused_for_its_mode_with_the_controllers_words() {
    // slice 4 (S4-C11): Smoothieware takes a laser job with `laser-smoothie`; the Duet does not
    for (family, name, _) in &NEW[1..] {
        let (family, name) = (*family, *name);
        let mut m = machine(family, None);
        let (reason, _, text) = refusal(&upload(
            &mut m,
            &fixture("air_pump.ngc"),
            Some(JobMode::Laser),
        ));
        assert_eq!(reason, RejectReason::ModeMismatch, "{name}");
        assert_eq!(text, format!("{name} takes spindle jobs only for now"));
    }
}

#[test]
fn s3j_c6_and_c13_an_output_is_refused_by_name_with_its_line_and_no_byte_taken() {
    for (family, name, _) in NEW {
        let mut m = machine(family, None);
        let (reason, line, text) = refusal(&upload(&mut m, &fixture("relay_hook.ngc"), None));
        assert_eq!(reason, RejectReason::NotCanonical);
        assert_eq!(line, 7, "{name}");
        assert_eq!(text, format!("Line 7: {name} takes no outputs yet"));
        assert!(m.held_job().is_none(), "{name}: nothing is held");
    }
}

#[test]
fn s3j_c6_a_job_without_an_output_is_not_affected() {
    let plain = fixture("relay_hook.ngc")
        .replace("M64 P2", "G4 P0")
        .replace("M65 P2", "G4 P0");
    for (family, _, _) in NEW {
        let mut m = machine(family, None);
        assert!(accepted(&upload(&mut m, &plain, None)));
    }
}

fn plate_config(measure: Measure) -> MachineConfig {
    let mut section = SpindleSection::new(Mill::Smoothie);
    section.change = Some(ChangeDescription {
        safe_z_mm: Coord::new(-5.0).unwrap(),
        change_at_mm: Some(Xy::new(-10.0, -10.0).unwrap()),
        spin_down_s: SpinDownS::new(3.0).unwrap(),
        measure,
        probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel_mm: Coord::new(45.0).unwrap(),
        route_mm: Vec::new(),
    });
    MachineConfig {
        spindle: Some(section),
        laser: None,
        outputs: Vec::new(),
    }
}

#[test]
fn s3j_c5_a_measuring_change_needs_the_guide_and_is_refused_at_its_line() {
    let text = fixture("hello_mill.ngc");
    let first_change = 1 + text
        .lines()
        .position(|l| l.ends_with("M6"))
        .expect("a tool change");
    let plate = Measure::Plate {
        at_mm: Xy::new(-100.0, -50.0).unwrap(),
        thickness_mm: PlateMm::new(10.0).unwrap(),
    };
    for (family, name, key) in NEW {
        let mut config = plate_config(plate);
        config.spindle.as_mut().unwrap().dialect = Mill::parse(key).unwrap();
        let mut m = machine(family, Some(config));
        let (reason, line, words) = refusal(&upload(&mut m, &text, None));
        assert_eq!(reason, RejectReason::NotCanonical, "{name}");
        assert_eq!(line as usize, first_change, "{name}");
        assert_eq!(
            words,
            format!("Line {line}: the Touch plate change is not for {name} yet")
        );
        assert!(m.held_job().is_none());
    }
}

#[test]
fn s3j_c5_the_operators_own_zeroing_and_a_job_without_a_change_are_not_refused() {
    for (family, _, key) in NEW {
        let mut config = plate_config(Measure::None);
        config.spindle.as_mut().unwrap().dialect = Mill::parse(key).unwrap();
        let mut m = machine(family, Some(config));
        assert!(accepted(&upload(&mut m, &fixture("hello_mill.ngc"), None)));
        let mut config = plate_config(Measure::Sensor {
            at_mm: Xy::new(-100.0, -50.0).unwrap(),
            top_z_mm: Coord::new(-20.0).unwrap(),
        });
        config.spindle.as_mut().unwrap().dialect = Mill::parse(key).unwrap();
        let mut m = machine(family, Some(config));
        let no_change =
            "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG1 X10 F300\nM5\n";
        assert!(accepted(&upload(&mut m, no_change, None)));
    }
}

#[test]
fn s3j_c16_the_table_keeps_the_columns_of_the_old_checks() {
    for family in [Family::Grbl, Family::GrblHal] {
        let r = row(family);
        assert!(r.outputs && r.laser);
        assert!(!r.homed_at_controller && !r.names_travel && !r.tool_from_controller);
    }
    let l = row(Family::LinuxCnc);
    assert_eq!(l.name, "LinuxCNC");
    assert!(!l.outputs && !l.laser && l.homed_at_controller && l.tool_from_controller);
}
