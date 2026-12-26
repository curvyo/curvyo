//! `specs/3q0n-machine-setup-and-jog` slice 7 (S7-C1 to S7-C8, S7-C21, ADR 5r7c): the
//! tool-change description, its check and the goldens of scenarios A to D per dialect.
//! `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    ChangeSetup, GcodeHeader, HoldKind, MachineTravel, MachineXy, MachineZ, Measure, OutputFormat,
    PlateMm, ProbeFeedMmMin, Scenario, SetupError, SetupWrite, SpinDownS, StockTop, ToolChange,
    WorkXy, build_job, default_travel,
};
use curvyo_document_core::{DocumentSize, Length};
use round_trip::{write_gcode, write_gcode_setup};

use crate::slice7_goldens::{golden, tool_change};

fn travel() -> MachineTravel {
    MachineTravel::grbl(DocumentSize::from_mm(400.0, 300.0), Length::from_mm(60.0))
}

fn stock() -> StockTop {
    StockTop {
        min: WorkXy::new(0.0, 0.0).unwrap(),
        max: WorkXy::new(200.0, 150.0).unwrap(),
    }
}

fn xy(x: f64, y: f64) -> MachineXy {
    MachineXy::new(x, y).unwrap()
}

/// The description of scenario `s`: A, B, C or D.
pub(crate) fn setup(s: Scenario) -> ChangeSetup {
    let safe_z = MachineZ::new(-5.0).unwrap();
    let thickness = PlateMm::new(10.0).unwrap();
    let measure = match s {
        Scenario::Manual => Measure::None,
        Scenario::Plate => Measure::Plate {
            at: xy(-100.0, -50.0),
            thickness,
        },
        Scenario::Sensor => Measure::Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        Scenario::PlateOnStock => Measure::OnStock {
            at: None,
            thickness,
        },
    };
    let plate = match measure {
        Measure::Plate { thickness, .. } | Measure::OnStock { thickness, .. } => thickness.get(),
        _ => 0.0,
    };
    ChangeSetup {
        safe_z,
        change_at: Some(xy(-10.0, -10.0)),
        spin_down: SpinDownS::new(3.0).unwrap(),
        measure,
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: default_travel(safe_z, -60.0, plate),
        route: if s == Scenario::Sensor {
            vec![xy(-60.0, -10.0)]
        } else {
            Vec::new()
        },
    }
}

pub(crate) fn write_with(setup: &ChangeSetup, format: OutputFormat) -> SetupWrite {
    let ops = tool_change();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Tool changes",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode_setup(
        &job,
        &header,
        setup,
        Some(&stock()),
        format,
        job.runs[0].tool.rpm,
    )
}

const SCENARIOS: [(Scenario, &str); 4] = [
    (Scenario::Manual, "a"),
    (Scenario::Plate, "b"),
    (Scenario::Sensor, "c"),
    (Scenario::PlateOnStock, "d"),
];

#[test]
fn s7_c02_goldens_per_scenario_and_dialect() {
    // GRBL-M3 and GRBL-STM are GRBL's twins and write the description too (plan.md, slice 7
    // decision 15): their goldens pin those bytes.
    for (format, prefix) in [
        (OutputFormat::Grbl, "cnc_grbl"),
        (OutputFormat::GrblHal, "cnc_grblhal"),
        (OutputFormat::GrblM3, "cnc_grblm3"),
        (OutputFormat::GrblStm, "cnc_grblstm"),
    ] {
        for (scenario, letter) in SCENARIOS {
            let w = write_with(&setup(scenario), format);
            golden(&format!("{prefix}_toolchange_{letter}.nc"), &w.text);
        }
    }
}

/// S1b-C10, coverage gap 1 and 8: the connector takes every scenario golden (A to D) of every
/// GRBL dialect, byte for byte; none is skipped, and the stock's centre of scenario D is the touch
/// point stored in the config.
#[test]
fn s1b_c10_the_connector_takes_every_scenario_golden() {
    for format in [
        OutputFormat::Grbl,
        OutputFormat::GrblHal,
        OutputFormat::GrblM3,
        OutputFormat::GrblStm,
    ] {
        for (scenario, letter) in SCENARIOS {
            let before = round_trip::connector_ledger();
            let _ = write_with(&setup(scenario), format);
            let after = round_trip::connector_ledger();
            assert_eq!(
                after,
                (before.0 + 1, before.1),
                "scenario {letter} ({format:?}) was not taken by the connector"
            );
        }
    }
}

#[test]
fn s7_c02_a_profile_without_a_description_writes_todays_bytes() {
    let ops = tool_change();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Tool changes",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&job, &header, OutputFormat::Grbl, job.runs[0].tool.rpm);
    assert!(text.contains("G0 Z30\n(Tool change: T2 Flat 3.175 mm)\nM0\n"));
    assert!(!text.contains("G53") && !text.contains("homed machine"));
    let want = std::fs::read_to_string(format!(
        "{}/tests/fixtures/cnc_grbl_tool_change.nc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(text == want, "today's golden");
}

#[test]
fn s7_c02_the_order_of_a_change_is_m5_dwell_retract_position_hold() {
    let w = write_with(&setup(Scenario::Manual), OutputFormat::Grbl);
    let lines: Vec<&str> = w.text.lines().collect();
    let m5 = lines.iter().rposition(|l| *l == "M5").unwrap();
    // the last M5 is the job's end; the change is the first one
    let m5 = lines.iter().position(|l| *l == "M5").unwrap().min(m5);
    assert_eq!(
        &lines[m5..m5 + 6],
        [
            "M5",
            "G4 P3",
            "G53 G0 Z-5",
            "G53 G0 X-10 Y-10",
            "(Tool change: T2 Flat 3.175 mm)",
            "M0"
        ]
    );
    assert_eq!(w.holds.len(), 1);
    assert_eq!(lines[w.holds[0].line as usize - 1], "M0");
}

#[test]
fn s7_c03_no_xy_move_happens_below_the_safe_z_between_m5_and_the_spin_up() {
    for (format, key) in [
        (OutputFormat::Grbl, "grbl"),
        (OutputFormat::GrblHal, "grblhal"),
    ] {
        for (scenario, letter) in SCENARIOS {
            let w = write_with(&setup(scenario), format);
            let mut in_change = false;
            let mut safe = false;
            for line in w.text.lines() {
                if line == "M5" {
                    in_change = true;
                    safe = false;
                }
                if line.starts_with("M3 S") {
                    in_change = false;
                }
                if !in_change {
                    continue;
                }
                let moves_xy = line.contains(" X") || line.contains(" Y");
                let sets_safe = line.starts_with("G53 G0 Z-5");
                if sets_safe {
                    safe = true;
                }
                if moves_xy && (line.starts_with("G53") || line.starts_with("G0 X")) {
                    assert!(safe, "{key} {letter}: {line} before the safe Z");
                }
            }
        }
    }
}

#[test]
fn s7_c04_the_check_refuses_with_the_number_and_the_words() {
    let t = travel();
    let mut s = setup(Scenario::Manual);
    s.safe_z = MachineZ::new(3.0).unwrap();
    assert_eq!(
        s.check(&t, None).unwrap_err().to_string(),
        "Safe Z 3.000 is above the machine's Z travel (-60 to 0 mm)."
    );
    s.safe_z = MachineZ::new(-61.0).unwrap();
    assert!(matches!(
        s.check(&t, None),
        Err(SetupError::SafeZ { above: false, .. })
    ));
    let mut s = setup(Scenario::Plate);
    s.measure = Measure::Plate {
        at: xy(-500.0, 0.0),
        thickness: PlateMm::new(10.0).unwrap(),
    };
    let refused = s.check(&t, None).unwrap_err();
    assert!(
        matches!(
            refused,
            SetupError::Position {
                what: "Plate position",
                axis: 'X',
                ..
            }
        ),
        "{refused:?}"
    );
    assert_eq!(
        refused.to_string(),
        "X -500.000 is outside the travel (-400 to 0 mm)."
    );
    let mut s = setup(Scenario::Manual);
    s.change_at = Some(xy(5.0, 0.0));
    assert!(s.check(&t, None).is_err());
    for (scenario, _) in SCENARIOS {
        let ok = setup(scenario).check(&t, Some(&stock()));
        assert_eq!(ok, Ok(()), "{scenario:?}");
    }
}

#[test]
fn s7_c07_scenario_d_needs_a_stock_and_a_point_on_it() {
    let t = travel();
    let s = setup(Scenario::PlateOnStock);
    assert_eq!(s.check(&t, None), Err(SetupError::NoStock));
    assert_eq!(
        SetupError::NoStock.to_string(),
        "Plate on the workpiece needs a stock on this page."
    );
    let mut s = s;
    s.measure = Measure::OnStock {
        at: Some(WorkXy::new(500.0, 5.0).unwrap()),
        thickness: PlateMm::new(10.0).unwrap(),
    };
    assert_eq!(s.check(&t, Some(&stock())), Err(SetupError::OutsideStock));
    let w = write_with(&setup(Scenario::PlateOnStock), OutputFormat::Grbl);
    assert!(w.text.contains("G0 X100 Y75\n"), "{}", w.text);
}

#[test]
fn s7_c05_scenario_b_probes_incrementally_and_sets_the_plate_thickness() {
    let w = write_with(&setup(Scenario::Plate), OutputFormat::Grbl);
    let lines: Vec<&str> = w.text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("G91 G38.2"))
        .unwrap();
    assert_eq!(lines[at], "G91 G38.2 Z-45 F50");
    assert_eq!(
        &lines[at - 1..at + 4],
        [
            "G53 G0 X-100 Y-50",
            "G91 G38.2 Z-45 F50",
            "G90",
            "G10 L20 P0 Z10",
            "G53 G0 Z-5"
        ]
    );
    assert_eq!(w.holds.len(), 2);
    assert_eq!(w.holds[0].kind, HoldKind::Change);
    assert_eq!(w.holds[1].kind, HoldKind::Measure);
    assert!(w.holds[1].measure.is_some());
    assert!(
        w.text
            .contains("(Tool change: T2 Flat 3.175 mm. Fit the probe clip.)")
    );
    assert!(w.text.contains("(Tool change needs a homed machine)"));
}

#[test]
fn s7_c06_scenario_c_holds_no_offset_value_and_probes_the_reference_first() {
    let w = write_with(&setup(Scenario::Sensor), OutputFormat::Grbl);
    assert!(!w.text.contains("G43"), "no tool length value in the file");
    assert!(w.text.contains("G49\n"), "the stale offset is cleared");
    assert!(w.text.contains("(Set Z again: no tool length offset)"));
    assert_eq!(w.holds[0].kind, HoldKind::Reference);
    assert_eq!(w.holds[0].tool, 1);
    let first_spindle = w.text.find("M3 S").unwrap();
    assert!(
        w.text.find("G38.2").unwrap() < first_spindle,
        "reference before the spindle"
    );
    assert!(
        w.text.contains("G53 G0 X-60 Y-10\nG53 G0 X-30 Y-40\n"),
        "route then sensor"
    );
    assert_eq!(w.holds.len(), 3);
}

#[test]
fn s7_c08_every_probe_line_has_a_feed_and_a_travel() {
    for (scenario, _) in SCENARIOS.iter().skip(1) {
        let w = write_with(&setup(*scenario), OutputFormat::Grbl);
        let probes: Vec<&str> = w.text.lines().filter(|l| l.contains("G38.2")).collect();
        assert_ne!(probes.len(), 0);
        for p in probes {
            assert!(p.starts_with("G91 G38.2 Z-") && p.contains(" F"), "{p}");
        }
    }
    let mut s = setup(Scenario::Plate);
    s.max_probe_travel = Length::from_mm(0.0);
    assert!(
        s.check(&travel(), None).is_err(),
        "no probe without a travel"
    );
    assert_eq!(
        default_travel(MachineZ::new(-5.0).unwrap(), -60.0, 10.0).as_mm(),
        45.0
    );
}

#[test]
fn s7_c21_other_dialects_ignore_the_description() {
    let s = setup(Scenario::Plate);
    for format in OutputFormat::ALL {
        let w = write_with(&s, format);
        if format.uses_change_setup() {
            assert!(!w.holds.is_empty(), "{format:?}");
        } else {
            assert!(w.holds.is_empty() && !w.text.contains("G53"), "{format:?}");
        }
    }
}

fn record_of(profile: &curvyo_cnc_core::CncProfile) -> (String, String) {
    let name = curvyo_library_core::record_file_name(&profile.id);
    (
        name,
        curvyo_cnc_core::write_record(profile, |_| serde_json::json!([])),
    )
}

#[test]
fn s7_c01_the_record_holds_the_description_as_format_18_and_reads_back() {
    let mut profile = curvyo_cnc_core::GENERIC_GRBL_ROUTER.profile();
    profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
    let (name, plain) = record_of(&profile);
    assert!(
        plain.contains("\"format_version\": 14"),
        "no description, as before"
    );
    assert!(!plain.contains("change_setup"));
    for (scenario, _) in SCENARIOS {
        profile.values.change_setup = Some(setup(scenario));
        let (_, text) = record_of(&profile);
        assert!(text.contains("\"format_version\": 18"), "{text}");
        let read = curvyo_cnc_core::read_record(&name, &text, |_| Some(Vec::new())).unwrap();
        assert_eq!(read.values.change_setup, profile.values.change_setup);
        assert_eq!(record_of(&read).1, text, "read, write is the identity");
        let older = text.replace("\"format_version\": 18", "\"format_version\": 17");
        assert_eq!(
            curvyo_cnc_core::read_record(&name, &older, |_| Some(Vec::new())),
            Err(curvyo_cnc_core::RecordError::Damaged),
            "a description below 18 is damaged"
        );
        let newer = text.replace("\"format_version\": 18", "\"format_version\": 21");
        assert_eq!(
            curvyo_cnc_core::read_record(&name, &newer, |_| Some(Vec::new())),
            Err(curvyo_cnc_core::RecordError::Newer)
        );
    }
    profile.values.change_setup = Some(setup(Scenario::Plate));
    let (_, text) = record_of(&profile);
    let damaged = text.replace("\"scenario\": \"plate\"", "\"scenario\": \"laser\"");
    assert_eq!(
        curvyo_cnc_core::read_record(&name, &damaged, |_| Some(Vec::new())),
        Err(curvyo_cnc_core::RecordError::Damaged)
    );
}

#[test]
fn s7_c01_the_page_copy_holds_the_description_and_a_damaged_one_reads_as_none() {
    let mut copy = curvyo_cnc_core::CncCopy::of(&curvyo_cnc_core::GENERIC_GRBL_ROUTER.profile());
    let plain = curvyo_cnc_core::write_copy(&copy);
    assert!(
        !plain.contains_key("change_setup"),
        "a page without one stores what it stored"
    );
    for (scenario, _) in SCENARIOS {
        copy.values.change_setup = Some(setup(scenario));
        let map = curvyo_cnc_core::write_copy(&copy);
        let read = curvyo_cnc_core::read_copy(Some(&map));
        assert_eq!(
            (read.copy.values.change_setup.clone(), read.damaged),
            (copy.values.change_setup.clone(), 0)
        );
    }
    let mut map = curvyo_cnc_core::write_copy(&copy);
    map.insert(
        "change_setup".into(),
        serde_json::json!({"scenario": "plate"}),
    );
    let read = curvyo_cnc_core::read_copy(Some(&map));
    assert_eq!((read.copy.values.change_setup, read.damaged), (None, 1));
    let record = curvyo_cnc_core::GENERIC_GRBL_ROUTER.profile();
    assert!(!curvyo_cnc_core::differs(
        &curvyo_cnc_core::CncCopy::of(&record),
        &record
    ));
    let mut other = curvyo_cnc_core::CncCopy::of(&record);
    other.values.change_setup = Some(setup(Scenario::Manual));
    assert!(curvyo_cnc_core::differs(&other, &record));
}
