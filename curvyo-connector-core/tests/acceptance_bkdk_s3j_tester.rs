//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 3 in the connector
//! core: S3j-C2 and S3j-C11 (the translation with the kind's key, whole text against the goldens
//! of `machine-formats-core`), S3j-C1 and S3j-C10 (dialect keys, spindle jobs only), S3j-C6 and
//! S3j-C13 (outputs refused by name with their line). Written from specification.md before the
//! implementation was read; every expectation is a whole text or a whole answer.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use common::{chunk, job_id, sha256_hex};
use curvyo_connector_core::canonical::{CanonicalFacts, Family, dialect_keys};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, Machine, Message, Options, Peer, RejectReason, Role,
};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn machine(family: Family) -> Machine {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: None,
    }));
    m
}

fn canonical(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/canonical/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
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

fn rejected(messages: &[Message]) -> Option<(RejectReason, Option<(u32, String)>)> {
    messages.iter().find_map(|m| match m {
        Message::JobRejected { reason, detail, .. } => {
            Some((*reason, detail.as_ref().map(|d| (d.line, d.text.clone()))))
        }
        _ => None,
    })
}

fn lines_without_comments(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(';') && !l.starts_with('('))
        .map(str::to_owned)
        .collect()
}

#[test]
fn s3j_c2_c10_the_dialect_keys_are_the_kinds_own_and_nothing_else() {
    // slice 4 (S4-C9): the Smoothie kind also lists its laser key
    assert_eq!(
        dialect_keys(Family::Smoothie),
        ["mill-smoothie", "laser-smoothie"]
    );
    assert_eq!(dialect_keys(Family::Duet), ["mill-duet"]);
}

#[test]
fn s3j_c2_a_canonical_spindle_job_is_translated_to_the_smoothie_golden() {
    let mut m = machine(Family::Smoothie);
    let answer = send(
        &mut m,
        &canonical("hello_mill.ngc"),
        Dialect::Rs274ngc,
        None,
    );
    assert_eq!(rejected(&answer), None, "{answer:?}");
    let got = m.held_job().expect("a held job").text.to_string();
    assert_eq!(
        lines_without_comments(&got),
        lines_without_comments(&canonical("hello_mill.mill-smoothie.gcode"))
    );
    assert_eq!(got, canonical("hello_mill.mill-smoothie.gcode"));
}

#[test]
fn s3j_c11_a_canonical_spindle_job_is_translated_to_the_duet_golden() {
    let mut m = machine(Family::Duet);
    let answer = send(
        &mut m,
        &canonical("hello_mill.ngc"),
        Dialect::Rs274ngc,
        None,
    );
    assert_eq!(rejected(&answer), None, "{answer:?}");
    let got = m.held_job().expect("a held job").text.to_string();
    assert_eq!(
        lines_without_comments(&got),
        lines_without_comments(&canonical("hello_mill.mill-duet.gcode"))
    );
    assert_eq!(got, canonical("hello_mill.mill-duet.gcode"));
}

#[test]
fn s3j_c2_c11_dialect_text_is_held_unchanged() {
    for (family, dir, name) in [
        (
            Family::Smoothie,
            "smoothie_jobs",
            "cnc_smoothie_tool_change.gcode",
        ),
        (
            Family::Smoothie,
            "smoothie_jobs",
            "cnc_smoothie_drill_peck.gcode",
        ),
        (Family::Duet, "duet_jobs", "cnc_duet_tool_change.g"),
        (Family::Duet, "duet_jobs", "cnc_duet_two_parts.g"),
    ] {
        let text = common::fixture(&format!("{dir}/{name}"));
        let mut m = machine(family);
        let answer = send(&mut m, &text, Dialect::Gcode, Some(JobMode::Spindle));
        assert_eq!(rejected(&answer), None, "{name}: {answer:?}");
        assert_eq!(m.held_job().unwrap().text.to_string(), text, "{name}");
    }
}

#[test]
fn s3j_c1_c10_a_laser_job_is_a_mode_mismatch_with_the_words() {
    // slice 4 (S4-C11): Smoothieware takes laser jobs with `laser-smoothie`; the Duet does not
    let (family, words) = (Family::Duet, "Duet takes spindle jobs only for now");
    let mut m = machine(family);
    let answer = send(
        &mut m,
        "G21\nG1 X1 Y1 S100\nM2\n",
        Dialect::Gcode,
        Some(JobMode::Laser),
    );
    assert_eq!(
        rejected(&answer),
        Some((RejectReason::ModeMismatch, Some((0, words.to_owned())))),
        "{family:?}: {answer:?}"
    );
    assert!(m.held_job().is_none());
}

#[test]
fn s3j_c6_c13_every_output_word_m62_to_m68_is_refused_with_its_line_and_the_name() {
    for (family, name) in [(Family::Smoothie, "Smoothieware"), (Family::Duet, "Duet")] {
        for word in [
            "M62 P1",
            "M63 P1",
            "M64 P1",
            "M65 P1",
            "M67 E0 Q50",
            "M68 E0 Q50",
        ] {
            let text = format!(
                "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\n{word}\nG0 X10 Y10\nM5\nM2\n"
            );
            let mut m = machine(family);
            let answer = send(&mut m, &text, Dialect::Rs274ngc, None);
            let (reason, detail) =
                rejected(&answer).unwrap_or_else(|| panic!("{word}: {answer:?}"));
            assert_eq!(reason, RejectReason::NotCanonical, "{word}");
            assert_eq!(
                detail.map(|d| d.1),
                Some(format!("Line 5: {name} takes no outputs yet")),
                "{family:?} {word}"
            );
            assert!(m.held_job().is_none(), "{family:?} {word}");
        }
    }
}

#[test]
fn s3j_c6_c13_a_job_without_an_output_block_is_not_affected() {
    for family in [Family::Smoothie, Family::Duet] {
        let text =
            "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\nM5\nM2\n";
        let mut m = machine(family);
        let answer = send(&mut m, text, Dialect::Rs274ngc, None);
        assert_eq!(rejected(&answer), None, "{family:?}: {answer:?}");
        assert!(m.held_job().is_some());
    }
}

// ---- round 2: the add-on marker and the guide scenarios C and D (S3j-C5, S3j-C6, S3j-C13)

#[test]
fn s3j_c6_c13_an_addon_marker_is_refused_by_name_with_its_line_and_no_job_is_held() {
    let job = "(curvyo canonical 1 spindle)\nG21\nG90\nM3 S12000\n(curvyo addon air 50)\nG1 X5 F300\nM5\nM2\n";
    for (family, name) in [(Family::Smoothie, "Smoothieware"), (Family::Duet, "Duet")] {
        let mut m = machine(family);
        let out = send(&mut m, job, Dialect::Rs274ngc, None);
        let (reason, detail) = rejected(&out).unwrap_or_else(|| panic!("{name}: {out:?}"));
        assert_eq!(reason, RejectReason::NotCanonical, "{name}");
        let (line, text) = detail.expect("a line and a text");
        assert_eq!(line, 5, "{name}");
        assert_eq!(text, format!("Line 5: {name} takes no add-on switches yet"));
        assert!(m.held_job().is_none(), "{name}");
    }
}

#[test]
fn s3j_c5_scenarios_c_and_d_are_refused_at_the_first_change_with_their_label() {
    use machine_formats_core::gcode::{
        ChangeDescription, Coord, Dialect as Mill, MachineConfig, Measure, SpindleSection, Xy,
    };
    use machine_formats_core::units::{PlateMm, ProbeFeedMmMin, SpinDownS};
    let text = canonical("hello_mill.ngc");
    let change_line = 1 + text.lines().position(|l| l.ends_with("M6")).unwrap();
    let cases = [
        (
            "Tool length sensor",
            Measure::Sensor {
                at_mm: Xy::new(-100.0, -50.0).unwrap(),
                top_z_mm: Coord::new(-20.0).unwrap(),
            },
        ),
        (
            "Plate on the workpiece",
            Measure::PlateOnStock {
                at_mm: None,
                thickness_mm: PlateMm::new(10.0).unwrap(),
            },
        ),
    ];
    for (family, name, key) in [
        (Family::Smoothie, "Smoothieware", "mill-smoothie"),
        (Family::Duet, "Duet", "mill-duet"),
    ] {
        for (letter, measure) in &cases {
            let mut section = SpindleSection::new(Mill::parse(key).unwrap());
            section.change = Some(ChangeDescription {
                safe_z_mm: Coord::new(-5.0).unwrap(),
                change_at_mm: Some(Xy::new(-10.0, -10.0).unwrap()),
                spin_down_s: SpinDownS::new(3.0).unwrap(),
                measure: *measure,
                probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
                max_probe_travel_mm: Coord::new(45.0).unwrap(),
                route_mm: Vec::new(),
            });
            let mut m = machine(family);
            m.set_machine_config(Some(curvyo_connector_core::canonical::StoredConfig {
                config: MachineConfig {
                    spindle: Some(section),
                    laser: None,
                    outputs: Vec::new(),
                },
                base: "b1".to_owned(),
            }));
            let out = send(&mut m, &text, Dialect::Rs274ngc, None);
            let (reason, detail) = rejected(&out).unwrap_or_else(|| panic!("{name} {letter}"));
            assert_eq!(reason, RejectReason::NotCanonical);
            assert_eq!(
                detail.expect("detail").1,
                format!("Line {change_line}: the {letter} change is not for {name} yet"),
                "{name}"
            );
            assert!(m.held_job().is_none());
        }
    }
}

// ---- round 3: the wire value `wait: "draining"` (additive), the Touch plate label (S3j-C5, S3j-C16)

#[test]
fn s3j_c16_the_draining_wait_is_the_golden_and_an_unknown_wait_is_other() {
    use curvyo_connector_core::{Progress, State, Wait, decode, encode};
    let message = Message::Status {
        state: State::Running,
        job: Some(Progress {
            job_id: job_id(),
            line: 3,
            lines: 6,
            elapsed_ms: 1500,
            from_line: None,
            entering: false,
        }),
        position: None,
        alarm: None,
        detail: None,
        pause_pending: true,
        requested_by: None,
        job_name: None,
        sent_by: None,
        homed: false,
        machine_position: None,
        work_offset: None,
        frame_id: None,
        target: None,
        tool_change: None,
        addon_failure: None,
        hook_armed: false,
        stopped_at: None,
        wait: Some(Wait::Draining),
        change: None,
        exit_after_job: false,
        stopped_by: None,
    };
    let golden = common::fixture("messages/status_running_draining.json");
    assert_eq!(encode(&message).unwrap(), golden);
    assert_eq!(decode(&golden).unwrap(), message);
    // An older app knows no "draining": it reads the value as Other (a plain pause).
    let future = golden.replace("draining", "something_newer");
    let Message::Status { wait, .. } = decode(&future).unwrap() else {
        panic!()
    };
    assert_eq!(wait, Some(Wait::Other));
}

#[test]
fn s3j_c5_scenario_b_touch_plate_is_refused_at_the_first_change_with_its_label() {
    use machine_formats_core::gcode::{
        ChangeDescription, Coord, Dialect as Mill, MachineConfig, Measure, SpindleSection, Xy,
    };
    use machine_formats_core::units::{PlateMm, ProbeFeedMmMin, SpinDownS};
    let text = canonical("hello_mill.ngc");
    let change_line = 1 + text.lines().position(|l| l.ends_with("M6")).unwrap();
    for (family, name, key) in [
        (Family::Smoothie, "Smoothieware", "mill-smoothie"),
        (Family::Duet, "Duet", "mill-duet"),
    ] {
        let mut section = SpindleSection::new(Mill::parse(key).unwrap());
        section.change = Some(ChangeDescription {
            safe_z_mm: Coord::new(-5.0).unwrap(),
            change_at_mm: Some(Xy::new(-10.0, -10.0).unwrap()),
            spin_down_s: SpinDownS::new(3.0).unwrap(),
            measure: Measure::Plate {
                at_mm: Xy::new(-100.0, -50.0).unwrap(),
                thickness_mm: PlateMm::new(10.0).unwrap(),
            },
            probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
            max_probe_travel_mm: Coord::new(45.0).unwrap(),
            route_mm: Vec::new(),
        });
        let mut m = machine(family);
        m.set_machine_config(Some(curvyo_connector_core::canonical::StoredConfig {
            config: MachineConfig {
                spindle: Some(section),
                laser: None,
                outputs: Vec::new(),
            },
            base: "b1".to_owned(),
        }));
        let out = send(&mut m, &text, Dialect::Rs274ngc, None);
        let (reason, detail) = rejected(&out).unwrap_or_else(|| panic!("{name}: {out:?}"));
        assert_eq!(reason, RejectReason::NotCanonical);
        assert_eq!(
            detail.expect("detail"),
            (
                u32::try_from(change_line).expect("a line number"),
                format!("Line {change_line}: the Touch plate change is not for {name} yet")
            )
        );
        assert!(m.held_job().is_none());
    }
}
