//! `specs/3q0n-machine-setup-and-jog` slice 9 (S9-C1 to S9-C4, S9-C8, ADR qyhc): the changer
//! description, its record and copy, the goldens of path 1 (the written moves) and path 2 (the
//! controller's `T<n> M6`), the safe-Z rule over every golden line and the route check.
//! `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    ChangerError, ChangerPath, ChangerSetup, Drawbar, DrawbarDwellS, DrawbarWord, FlagKind,
    GcodeHeader, HoldKind, LegKind, MachineTravel, MachineXy, MachineZ, Obstacle, OpKind,
    OutputFormat, Pocket, ProbeFeedMmMin, RouteCheck, Sensor, SpinDownS, ToolChange, build_job,
    builtin_tool, change_legs, raised_safe_z, route_check,
};
use curvyo_document_core::{DocumentSize, Length};
use round_trip::{
    connector_ledger, write_gcode, write_gcode_changer, write_gcode_changer_raised,
    write_gcode_changer_within,
};

use crate::slice7_goldens::{circle, golden, op, rect, tool_change};

const SAFE_Z: f64 = -5.0;

fn travel() -> MachineTravel {
    MachineTravel::grbl(DocumentSize::from_mm(400.0, 300.0), Length::from_mm(60.0))
}

fn xy(x: f64, y: f64) -> MachineXy {
    MachineXy::new(x, y).unwrap()
}

fn pocket(tool: u32, x: f64) -> Pocket {
    Pocket {
        tool,
        at: xy(x, -20.0),
        pick_z: MachineZ::new(-30.0).unwrap(),
    }
}

/// A changer with `n` pockets at X -100, -120 ... and the sensor at X -30 Y -40.
pub(crate) fn changer(n: u32) -> ChangerSetup {
    ChangerSetup {
        path: ChangerPath::Written,
        pockets: (1..=n)
            .map(|t| pocket(t, -100.0 - 20.0 * f64::from(t - 1)))
            .collect(),
        drawbar: Drawbar {
            word: DrawbarWord::Flood,
            dwell: DrawbarDwellS::new(1.5).unwrap(),
        },
        sensor: Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        safe_z: MachineZ::new(SAFE_Z).unwrap(),
        spin_down: SpinDownS::new(3.0).unwrap(),
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: Length::from_mm(55.0),
        route: vec![xy(-60.0, -10.0)],
    }
}

fn three_tools() -> Vec<curvyo_cnc_core::JobOperation> {
    let mut ops = tool_change();
    ops.push(op(
        OpKind::Profile,
        builtin_tool("builtin-ball-3-175").unwrap(),
        vec![vec![rect(90.0, 20.0, 30.0, 20.0), circle(50.0, 90.0, 5.0)]],
    ));
    ops
}

fn write(ops: &[curvyo_cnc_core::JobOperation], c: &ChangerSetup, format: OutputFormat) -> String {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "ATC",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode_changer(&job, &header, c, None, format, job.runs[0].tool.rpm)
        .unwrap()
        .text
}

/// S1b-C10, coverage gap 8: a job with the written changer of a magazine is taken by the connector
/// holding the same config, byte for byte, on GRBL and grblHAL.
#[test]
fn s1b_c10_the_connector_takes_a_changer_job() {
    for format in [OutputFormat::Grbl, OutputFormat::GrblHal] {
        let before = connector_ledger();
        let _ = write(&three_tools(), &changer(3), format);
        assert_eq!(
            connector_ledger(),
            (before.0 + 1, before.1),
            "{format:?}: the changer job was not taken by the connector"
        );
    }
}

#[test]
fn s9_c01_refusals_name_the_field() {
    let t = travel();
    assert_eq!(changer(3).check(&t), Ok(()));
    let mut c = changer(3);
    c.pockets[1].at = xy(-500.0, -20.0);
    assert_eq!(c.check(&t), Err(ChangerError::PocketOutside { pocket: 2 }));
    let mut c = changer(3);
    c.pockets[2].at = xy(-120.4, -20.0);
    assert_eq!(
        c.check(&t),
        Err(ChangerError::PocketsClose {
            pocket: 3,
            other: 2
        })
    );
    assert_eq!(
        ChangerError::PocketsClose {
            pocket: 3,
            other: 2
        }
        .to_string(),
        "Pocket 3 is within 1 mm of pocket 2."
    );
    let mut c = changer(3);
    c.safe_z = MachineZ::new(10.0).unwrap();
    assert!(c.check(&t).unwrap_err().to_string().contains("above"));
    let mut c = changer(2);
    c.sensor.at = xy(50.0, 0.0);
    assert!(matches!(
        c.check(&t),
        Err(ChangerError::Setup(curvyo_cnc_core::SetupError::Position {
            what: "Sensor position",
            ..
        }))
    ));
    let mut c = changer(2);
    c.pockets[0].pick_z = MachineZ::new(-3.0).unwrap();
    assert_eq!(c.check(&t), Err(ChangerError::PickHeight { pocket: 1 }));
    assert_eq!(
        changer(2).check_tools(&[1, 2, 3]),
        Err(ChangerError::NoPocket { tool: 3 })
    );
}

fn record_of(profile: &curvyo_cnc_core::CncProfile) -> (String, String) {
    let name = curvyo_library_core::record_file_name(&profile.id);
    (
        name,
        curvyo_cnc_core::write_record(profile, |_| serde_json::json!([])),
    )
}

#[test]
fn s9_c01_the_record_holds_the_changer_as_format_19_and_reads_back() {
    let mut profile = curvyo_cnc_core::GENERIC_GRBL_ROUTER.profile();
    profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
    let (name, plain) = record_of(&profile);
    assert!(!plain.contains("changer"), "no changer, as before");
    profile.values.changer = Some(Box::new(changer(3)));
    let (_, text) = record_of(&profile);
    assert!(text.contains("\"format_version\": 19"), "{text}");
    let read = curvyo_cnc_core::read_record(&name, &text, |_| Some(Vec::new())).unwrap();
    assert_eq!(read.values.changer, profile.values.changer);
    assert_eq!(record_of(&read).1, text, "read, write is the identity");
    let older = text.replace("\"format_version\": 19", "\"format_version\": 18");
    assert_eq!(
        curvyo_cnc_core::read_record(&name, &older, |_| Some(Vec::new())),
        Err(curvyo_cnc_core::RecordError::Damaged),
        "a changer below 19 is damaged"
    );
    let newer = text.replace("\"format_version\": 19", "\"format_version\": 21");
    assert_eq!(
        curvyo_cnc_core::read_record(&name, &newer, |_| Some(Vec::new())),
        Err(curvyo_cnc_core::RecordError::Newer)
    );
    let damaged = text.replace("\"M8\"", "\"M9\"");
    assert_eq!(
        curvyo_cnc_core::read_record(&name, &damaged, |_| Some(Vec::new())),
        Err(curvyo_cnc_core::RecordError::Damaged)
    );
}

#[test]
fn s9_c01_the_page_copy_holds_the_changer_and_a_damaged_one_reads_as_none() {
    let mut copy = curvyo_cnc_core::CncCopy::of(&curvyo_cnc_core::GENERIC_GRBL_ROUTER.profile());
    assert!(!curvyo_cnc_core::write_copy(&copy).contains_key("changer"));
    copy.values.changer = Some(Box::new(changer(3)));
    let map = curvyo_cnc_core::write_copy(&copy);
    let read = curvyo_cnc_core::read_copy(Some(&map));
    assert_eq!(
        (read.copy.values.changer.clone(), read.damaged),
        (copy.values.changer.clone(), 0)
    );
    let mut map = map;
    map.insert("changer".into(), serde_json::json!({"path": "written"}));
    let read = curvyo_cnc_core::read_copy(Some(&map));
    assert_eq!((read.copy.values.changer, read.damaged), (None, 1));
}

#[test]
fn s9_c02_goldens_for_two_and_three_tools() {
    let two = write(&tool_change(), &changer(2), OutputFormat::Grbl);
    golden("cnc_grbl_atc_route.nc", &two);
    let three = write(&three_tools(), &changer(3), OutputFormat::Grbl);
    golden("cnc_grbl_atc_route_3.nc", &three);
}

#[test]
fn s9_c02_the_order_of_one_change() {
    let text = write(&tool_change(), &changer(2), OutputFormat::Grbl);
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| *l == "M5").unwrap();
    let want = [
        "M5",
        "G4 P3",
        "G53 G0 Z-5",
        "G53 G0 X-100 Y-20",
        "G53 G0 Z-30",
        "M8",
        "G4 P1.5",
        "(Tool is out of the holder: T1)",
        "M0",
        "G53 G0 Z-5",
        "G53 G0 X-120 Y-20",
        "G53 G0 Z-30",
        "M9",
        "G4 P1.5",
        "(Tool is in the holder: T2)",
        "M0",
        "G53 G0 Z-5",
        "G53 G0 X-60 Y-10",
        "G53 G0 X-30 Y-40",
        "G91 G38.2 Z-55 F50",
        "G90",
        "G53 G0 Z-5",
        "(Set Z again: no tool length offset)",
        "M0",
        "G53 G0 X-60 Y-10",
    ];
    assert_eq!(&lines[at..at + want.len()], &want);
    assert!(lines[at + want.len()].starts_with("M3 S"));
}

/// The machine position the golden's `G53` lines and its `M5` end track: every XY move must be
/// made with Z at or above the safe Z, no line mixes XY and Z, and a pocket is entered by Z only.
fn assert_safe_z(text: &str) {
    let mut z: Option<f64> = None;
    let mut in_change = false;
    for line in text.lines() {
        let word = |c: char| {
            line.split_whitespace()
                .find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()))
        };
        if line == "M5" {
            in_change = true;
        }
        if line.starts_with("M3 S") {
            in_change = false;
        }
        if !in_change || !line.starts_with("G53 G0") {
            continue;
        }
        let (has_xy, new_z) = (word('X').is_some() || word('Y').is_some(), word('Z'));
        assert!(!(has_xy && new_z.is_some()), "XY and Z in one line: {line}");
        if has_xy {
            assert!(
                z.is_some_and(|z| z >= SAFE_Z - 1e-9),
                "XY below the safe Z: {line}"
            );
        }
        if let Some(v) = new_z {
            z = Some(v);
        }
    }
}

#[test]
fn s9_c03_every_xy_move_of_a_change_is_at_the_safe_z() {
    for (ops, n) in [(tool_change(), 2), (three_tools(), 3)] {
        assert_safe_z(&write(&ops, &changer(n), OutputFormat::Grbl));
    }
    let bad = "M5\nG53 G0 Z-40\nG53 G0 X-100 Y-20\n";
    assert!(std::panic::catch_unwind(|| assert_safe_z(bad)).is_err());
}

fn wall(top: Option<f64>) -> Obstacle {
    // A fixture across the way from the old pocket to the new one at X -110.
    Obstacle::boxed(
        "Clamp 1",
        [-112.0, -30.0],
        [-108.0, -10.0],
        2.0,
        top.map(|t| MachineZ::new(t).unwrap()),
    )
}

#[test]
fn s9_c03_c04_the_route_check_flags_never_refuses() {
    let c = changer(2);
    let legs = change_legs(&c, &c.pockets[0], &c.pockets[1]);
    let kinds: Vec<LegKind> = legs.iter().map(|l| l.kind).collect();
    assert_eq!(
        kinds,
        [
            LegKind::BackToPocket(1),
            LegKind::ToPocket(2),
            LegKind::Waypoint(1),
            LegKind::ToSensor,
            LegKind::Back(1)
        ]
    );
    // No work offset: legs are not checked.
    assert_eq!(route_check(&legs, c.safe_z, None), RouteCheck::NotChecked);
    // An unknown top is flagged, with no raise on offer.
    let RouteCheck::Checked(flags) = route_check(&legs, c.safe_z, Some(&[wall(None)])) else {
        panic!("checked")
    };
    // The legs from pocket 1 to pocket 2 and on to the waypoint both pass it.
    assert_eq!(flags.iter().map(|f| f.leg).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(flags[0].kind, FlagKind::HeightUnknown);
    assert_eq!(flags[0].fixture, "Clamp 1");
    assert_eq!(raised_safe_z(&flags), None);
    // A known top within 5 mm of the safe Z is flagged and a raise is offered.
    let RouteCheck::Checked(flags) = route_check(&legs, c.safe_z, Some(&[wall(Some(-8.0))])) else {
        panic!("checked")
    };
    assert_eq!(flags[0].kind, FlagKind::TooLow { top: -8.0 });
    assert_eq!(raised_safe_z(&flags), Some(-3.0));
    // A top well below the safe Z is clear.
    let RouteCheck::Checked(flags) = route_check(&legs, c.safe_z, Some(&[wall(Some(-30.0))]))
    else {
        panic!("checked")
    };
    assert_eq!(flags, Vec::new());
    // A fixture off the route is never flagged.
    let far = Obstacle::boxed("Far", [0.0, 0.0], [10.0, 10.0], 2.0, None);
    assert_eq!(
        route_check(&legs, c.safe_z, Some(&[far])),
        RouteCheck::Checked(Vec::new())
    );
}

#[test]
fn s9_c02_the_holds_name_their_lines_and_the_measure_lines() {
    let safe = Length::from_mm(5.0);
    let ops = three_tools();
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "ATC",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let w = write_gcode_changer(
        &job,
        &header,
        &changer(3),
        None,
        OutputFormat::Grbl,
        job.runs[0].tool.rpm,
    )
    .unwrap();
    let kinds: Vec<HoldKind> = w.holds.iter().map(|h| h.kind).collect();
    assert_eq!(
        kinds,
        [
            HoldKind::Reference,
            HoldKind::ToolOut,
            HoldKind::ToolIn,
            HoldKind::Measure,
            HoldKind::ToolOut,
            HoldKind::ToolIn,
            HoldKind::Measure
        ]
    );
    let lines: Vec<&str> = w.text.lines().collect();
    for h in &w.holds {
        assert_eq!(lines[h.line as usize - 1], "M0");
        assert_eq!(
            h.measure.is_some(),
            matches!(h.kind, HoldKind::Measure | HoldKind::Reference)
        );
        if let (HoldKind::Measure, Some(m)) = (h.kind, &h.measure) {
            assert!(
                lines[*m.start() as usize - 1..*m.end() as usize]
                    .iter()
                    .any(|l| l.starts_with("G91 G38.2"))
            );
        }
    }
}

#[test]
fn s9_c08_the_controller_macro_writes_the_m6_text_of_today() {
    let mut c = changer(2);
    c.path = ChangerPath::ControllerMacro;
    let ops = tool_change();
    let text = write(&ops, &c, OutputFormat::GrblHal);
    assert!(text.contains("M6"), "{text}");
    assert!(!text.contains("G53 G0 X-100"));
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "ATC",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let today = write_gcode(&job, &header, OutputFormat::GrblHal, job.runs[0].tool.rpm);
    assert!(
        text == today,
        "the macro path writes what grblHAL wrote before"
    );
    golden("cnc_grblhal_atc_m6.nc", &text);
}

#[test]
fn s9_c04_a_raised_safe_z_is_written_for_that_change_only_and_the_probe_still_reaches() {
    let safe = Length::from_mm(5.0);
    let ops = three_tools();
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "ATC",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let c = changer(3);
    let raised = std::collections::BTreeMap::from([(1, MachineZ::new(-3.0).unwrap())]);
    let text = |r: &std::collections::BTreeMap<usize, MachineZ>| {
        write_gcode_changer_raised(
            &job,
            &header,
            &c,
            None,
            r,
            OutputFormat::Grbl,
            job.runs[0].tool.rpm,
        )
        .unwrap()
        .text
    };
    let none = std::collections::BTreeMap::new();
    let (plain, higher) = (text(&none), text(&raised));
    let count = |t: &str, word: &str| {
        t.lines()
            .filter(|l| l.split(" F").next() == Some(word))
            .count()
    };
    assert_eq!(count(&plain, "G53 G0 Z-3"), 0);
    assert!(
        count(&higher, "G53 G0 Z-3") >= 3,
        "the retracts of the second change"
    );
    assert!(
        count(&higher, "G53 G0 Z-5") > 0,
        "the first change keeps its own"
    );
    assert_eq!(
        count(&higher, "G53 G0 Z-5") + count(&higher, "G53 G0 Z-3"),
        count(&plain, "G53 G0 Z-5")
    );
    // The probe starts 2 mm higher, so it may go 2 mm further down.
    assert_eq!(
        count(&plain, "G91 G38.2 Z-55"),
        3,
        "the reference run and two changes"
    );
    assert_eq!(count(&higher, "G91 G38.2 Z-55"), 2);
    assert_eq!(count(&higher, "G91 G38.2 Z-57"), 1);
    // A Z that is not higher changes nothing.
    let lower = std::collections::BTreeMap::from([(1, MachineZ::new(-9.0).unwrap())]);
    assert_eq!(text(&lower), plain);
}

#[test]
fn s9_c04_a_raised_safe_z_above_the_top_of_the_z_travel_is_written_at_the_top() {
    let safe = Length::from_mm(5.0);
    let ops = three_tools();
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "ATC",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let c = changer(3);
    let raised = std::collections::BTreeMap::from([(1, MachineZ::new(40.0).unwrap())]);
    let write = |top: f64| {
        write_gcode_changer_within(
            &job,
            &header,
            &c,
            None,
            (&raised, top),
            OutputFormat::Grbl,
            job.runs[0].tool.rpm,
        )
        .unwrap()
        .text
    };
    let count = |t: &str, word: &str| {
        t.lines()
            .filter(|l| l.split(" F").next() == Some(word))
            .count()
    };
    let text = write(-3.0);
    assert_eq!(
        count(&text, "G53 G0 Z40"),
        0,
        "nothing above the top is written"
    );
    assert!(
        count(&text, "G53 G0 Z-3") >= 3,
        "the change is raised to the top"
    );
    // the probe reaches as far as the clamped raise needs, no further
    assert_eq!(count(&text, "G91 G38.2 Z-57"), 1);
    // a top higher than the raise leaves the raise as it is
    assert!(count(&write(60.0), "G53 G0 Z40") >= 3);
}
