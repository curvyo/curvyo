#![allow(
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::manual_assert,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::float_cmp,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 7 (manual tool change), for the written G-code of
//! scenarios A (manual), B (touch plate), C (tool length sensor) and D (plate on the workpiece),
//! GRBL and grblHAL: the safety order of every change (S7-C2, C3, C5 to C8), the check of the
//! description (S7-C4, C7), today's bytes without a description (S7-C2) and the record (S7-C1).
//! Written from the specification and ADRs 5r7c and bnmk before the implementation's tests were
//! read (playbook: tester).

use curvyo_cnc_core::{
    ChangeSetup, GENERIC_GRBL_ROUTER, GcodeHeader, HoldKind, ItemOutline, JobOperation,
    MachineTravel, MachineXy, MachineZ, Measure, OpKind, OperationSettings, OutputFormat, PlateMm,
    ProbeFeedMmMin, RecordError, Scenario, SetupError, SetupWrite, SpinDownS, StockTop, Tool,
    ToolChange, WorkXy, build_job, builtin_tool, default_travel, read_record, write_gcode,
    write_gcode_setup, write_record,
};
use curvyo_document_core::{DocumentSize, Length, Point, Vec2};
use serde_json::{Value, json};

const SAFE: f64 = -5.0;
const FEED: f64 = 50.0;
const FORMATS: [OutputFormat; 2] = [OutputFormat::Grbl, OutputFormat::GrblHal];
/// The twins write the description too (`uses_change_setup`), without goldens of their own.
const TWINS: [OutputFormat; 2] = [OutputFormat::GrblM3, OutputFormat::GrblStm];
const SCENARIOS: [Scenario; 4] = [
    Scenario::Manual,
    Scenario::Plate,
    Scenario::Sensor,
    Scenario::PlateOnStock,
];

fn xy(x: f64, y: f64) -> MachineXy {
    MachineXy::new(x, y).unwrap()
}

fn travel() -> MachineTravel {
    MachineTravel::grbl(DocumentSize::from_mm(400.0, 300.0), Length::from_mm(60.0))
}

fn stock() -> StockTop {
    StockTop {
        min: WorkXy::new(0.0, 0.0).unwrap(),
        max: WorkXy::new(200.0, 150.0).unwrap(),
    }
}

fn setup(s: Scenario, thickness: f64, spin_down: f64, max_travel: Option<f64>) -> ChangeSetup {
    let safe_z = MachineZ::new(SAFE).unwrap();
    let t = PlateMm::new(thickness).unwrap();
    let measure = match s {
        Scenario::Manual => Measure::None,
        Scenario::Plate => Measure::Plate {
            at: xy(-100.0, -50.0),
            thickness: t,
        },
        Scenario::Sensor => Measure::Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        Scenario::PlateOnStock => Measure::OnStock {
            at: None,
            thickness: t,
        },
    };
    let plate = if matches!(s, Scenario::Plate | Scenario::PlateOnStock) {
        thickness
    } else {
        0.0
    };
    ChangeSetup {
        safe_z,
        change_at: Some(xy(-10.0, -10.0)),
        spin_down: SpinDownS::new(spin_down).unwrap(),
        measure,
        probe_feed: ProbeFeedMmMin::new(FEED).unwrap(),
        max_probe_travel: max_travel
            .map_or_else(|| default_travel(safe_z, -60.0, plate), Length::from_mm),
        route: if s == Scenario::Sensor {
            vec![xy(-60.0, -10.0), xy(-60.0, -40.0)]
        } else {
            Vec::new()
        },
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn hole(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = 0.552_284_749_830_793_4 * r;
    let a = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            a(cx + r, cy, Vec2::new(0.0, k)),
            a(cx, cy + r, Vec2::new(-k, 0.0)),
            a(cx - r, cy, Vec2::new(0.0, -k)),
            a(cx, cy - r, Vec2::new(k, 0.0)),
        ],
        closed: true,
    }
}

fn op(kind: OpKind, tool: Tool, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 60.0);
    settings.tool.clone_from(&tool.id);
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

/// `tools` operations with different tools: Drill 3, Flat 3.175, Ball 3.175 (1 to 3 changes of 0
/// to 2).
fn ops(tools: usize) -> Vec<JobOperation> {
    let all = vec![
        op(
            OpKind::Drill,
            builtin_tool("builtin-drill-3").unwrap(),
            (0..3)
                .map(|i| vec![hole(100.0 + 15.0 * f64::from(i), 40.0, 1.5)])
                .collect(),
        ),
        op(
            OpKind::Profile,
            builtin_tool("builtin-flat-3-175").unwrap(),
            vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        ),
        op(
            OpKind::Profile,
            builtin_tool("builtin-ball-3-175").unwrap(),
            vec![vec![rect(20.0, 70.0, 50.0, 30.0)]],
        ),
    ];
    all.into_iter().take(tools).collect()
}

fn header_of<'a>(
    ops: &'a [JobOperation],
    change: &'a ToolChange,
    page: &'a str,
) -> GcodeHeader<'a> {
    GcodeHeader {
        page,
        tool: &ops[0].tool,
        safe: Length::from_mm(5.0),
        change,
        program: Box::leak(Box::new(curvyo_library_core::ProgramLines::default())),
    }
}

fn write_with(s: &ChangeSetup, format: OutputFormat, tools: usize, probe_flag: bool) -> SetupWrite {
    let ops = ops(tools);
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let mut change = ToolChange::default_for(safe, Length::from_mm(60.0));
    change.probe = probe_flag;
    write_gcode_setup(
        &job,
        &header_of(&ops, &change, "Tool changes"),
        s,
        Some(&stock()),
        format,
        job.runs[0].tool.rpm,
    )
}

fn spin_up_dwell() -> String {
    let change = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(60.0));
    format!("G4 P{}", curvyo_cnc_core::number(change.spin_up.get()))
}

// ---- line helpers ----

fn is_comment(l: &str) -> bool {
    l.starts_with('(') || l.is_empty()
}

fn word_of(l: &str, c: char) -> Option<f64> {
    l.split_whitespace()
        .find(|w| w.starts_with(c))
        .and_then(|w| w[1..].parse().ok())
}

fn is_motion(l: &str) -> bool {
    let mut it = l.split_whitespace();
    let first = it.next().unwrap_or("");
    let first = if first == "G53" {
        it.next().unwrap_or("")
    } else {
        first
    };
    matches!(first, "G0" | "G1" | "G2" | "G3" | "G00" | "G01")
}

fn moves_xy(l: &str) -> bool {
    !is_comment(l) && is_motion(l) && (word_of(l, 'X').is_some() || word_of(l, 'Y').is_some())
}

fn is_g53(l: &str) -> bool {
    l.starts_with("G53")
}

fn is_probe(l: &str) -> bool {
    l.contains("G38")
}

/// Expected number of `M0` holds of one change in scenario `s`.
fn holds_per_change(s: Scenario) -> usize {
    if s == Scenario::Manual { 1 } else { 2 }
}

/// Asserts the safety order of every tool change of `text` (S7-C2, S7-C3): between each change's
/// `M5` and the first work-Z plunge after its spin-up, `M5`, the dwell and the hold order, Z to
/// the machine safe height before any XY move, the spin-up dwell after `M3`.
fn assert_changes_safe(text: &str, s: Scenario, spin_down: f64, label: &str) -> usize {
    let lines: Vec<&str> = text.lines().collect();
    let dwell = format!("G4 P{}", curvyo_cnc_core::number(spin_down));
    let up = spin_up_dwell();
    let safe_line = format!("G53 G0 Z{}", curvyo_cnc_core::number(SAFE));
    let mut changes = 0;
    for (i, l) in lines.iter().enumerate() {
        // the last M5 of a file is the job's end: no M3 follows it
        if *l != "M5" || !lines[i..].iter().any(|x| x.starts_with("M3 ")) {
            continue;
        }
        changes += 1;
        assert_eq!(lines[i + 1], dwell, "{label}: dwell right after M5");
        let mut at_safe = false;
        let mut holds = 0;
        let mut m3 = None;
        for (j, l) in lines.iter().enumerate().skip(i + 1) {
            if is_comment(l) {
                continue;
            }
            if *l == "M0" {
                holds += 1;
                assert!(m3.is_none(), "{label}: hold after the spindle restarted");
            }
            if l.starts_with("M3 ") {
                assert_eq!(
                    holds,
                    holds_per_change(s),
                    "{label}: M3 only after the last hold"
                );
                assert_eq!(lines[j + 1], up, "{label}: spin-up dwell after M3");
                m3 = Some(j);
            }
            if *l == "M5" {
                panic!("{label}: second M5 inside a change");
            }
            if *l == safe_line {
                at_safe = true;
                continue;
            }
            let z_motion = is_motion(l) && word_of(l, 'Z').is_some() && !is_g53(l);
            if is_probe(l) || z_motion {
                if m3.is_some() && !is_probe(l) {
                    break; // the first plunge back to the work
                }
                at_safe = false;
            }
            if moves_xy(l) {
                assert!(
                    at_safe,
                    "{label}: XY move below the safe Z: {l} (line {})",
                    j + 1
                );
            }
            if is_g53(l) && word_of(l, 'Z').is_some() {
                assert_eq!(
                    word_of(l, 'Z'),
                    Some(SAFE),
                    "{label}: G53 Z only to the safe Z"
                );
            }
            // before the hold's M0 nothing may move to a work position
            if holds == 0 && !is_g53(l) && is_motion(l) {
                panic!("{label}: a work-coordinate move before the first hold: {l}");
            }
        }
        assert!(m3.is_some(), "{label}: the spindle starts again");
    }
    changes
}

#[test]
fn every_change_of_every_scenario_and_dialect_stops_retracts_holds_and_restarts_in_order() {
    for format in FORMATS {
        for s in SCENARIOS {
            for tools in [2, 3] {
                for spin_down in [0.0, 0.5, 3.0, 12.0] {
                    let w = write_with(&setup(s, 10.0, spin_down, None), format, tools, false);
                    let label = format!("{format:?} {s:?} tools={tools} down={spin_down}");
                    let changes = assert_changes_safe(&w.text, s, spin_down, &label);
                    assert_eq!(changes, tools - 1, "{label}: one change per tool switch");
                    let m0 = w.text.lines().filter(|l| *l == "M0").count();
                    let reference = usize::from(s == Scenario::Sensor);
                    assert_eq!(
                        m0,
                        (tools - 1) * holds_per_change(s) + reference,
                        "{label}: no stray M0\n{}",
                        w.text
                    );
                    assert_eq!(w.holds.len(), m0, "{label}: one WrittenHold per M0");
                    let lines: Vec<&str> = w.text.lines().collect();
                    for h in &w.holds {
                        assert_eq!(lines[h.line as usize - 1], "M0", "{label}: hold line");
                    }
                    assert!(
                        w.holds.windows(2).all(|p| p[0].line < p[1].line),
                        "{label}: holds in file order"
                    );
                    assert!(
                        w.text.contains("(Tool change needs a homed machine)"),
                        "{label}: homed header (S7-C23)"
                    );
                }
            }
        }
    }
}

#[test]
fn spindle_is_off_before_anything_moves_to_the_change_and_not_started_before_the_last_hold() {
    for format in FORMATS {
        for s in SCENARIOS {
            let w = write_with(&setup(s, 10.0, 3.0, None), format, 2, false);
            let lines: Vec<&str> = w.text.lines().collect();
            let m5 = lines.iter().position(|l| *l == "M5").unwrap();
            let first_g53_after = lines
                .iter()
                .enumerate()
                .skip(m5)
                .find(|(_, l)| is_g53(l))
                .unwrap()
                .0;
            assert!(
                m5 + 1 < first_g53_after,
                "{s:?}: M5, dwell, then the retract"
            );
            // no spindle start between that M5 and the last hold
            let last_hold = w.holds.last().unwrap().line as usize - 1;
            assert!(
                lines[m5..last_hold]
                    .iter()
                    .all(|l| !l.starts_with("M3 ") && !l.starts_with("M4")),
                "{s:?}: spindle starts between M5 and the last hold"
            );
        }
    }
}

#[test]
fn a_change_without_a_change_position_and_with_a_route_still_retracts_first() {
    for format in FORMATS {
        for s in [Scenario::Plate, Scenario::Sensor, Scenario::PlateOnStock] {
            let mut d = setup(s, 6.35, 2.0, None);
            d.change_at = None;
            d.route = vec![xy(-20.0, -20.0), xy(-40.0, -20.0), xy(-40.0, -30.0)];
            let w = write_with(&d, format, 2, false);
            assert_changes_safe(&w.text, s, 2.0, &format!("{format:?} {s:?} no change_at"));
        }
    }
}

#[test]
fn scenario_c_starts_with_a_reference_run_that_retracts_before_moving_and_never_with_the_spindle_on()
 {
    for format in FORMATS {
        let w = write_with(&setup(Scenario::Sensor, 0.0, 3.0, None), format, 2, false);
        let lines: Vec<&str> = w.text.lines().collect();
        let first_hold = lines.iter().position(|l| *l == "M0").unwrap();
        assert!(
            lines[..first_hold].iter().all(|l| !l.starts_with("M3 ")),
            "spindle on during the reference run"
        );
        assert!(
            lines[..first_hold].contains(&"G49"),
            "stale offset cleared first"
        );
        let first_motion = lines[..first_hold]
            .iter()
            .position(|l| !is_comment(l) && is_motion(l))
            .unwrap();
        assert_eq!(
            lines[first_motion], "G53 G0 Z-5",
            "the first motion is the retract"
        );
        let mut at_safe = false;
        for l in &lines[..first_hold] {
            if *l == "G53 G0 Z-5" {
                at_safe = true;
            } else if is_probe(l) {
                at_safe = false;
            }
            if moves_xy(l) {
                assert!(at_safe, "reference run XY below safe: {l}");
            }
        }
        assert_eq!(w.holds[0].kind, HoldKind::Reference);
        assert!(
            w.holds[0].measure.is_some(),
            "the reference run is replayable"
        );
    }
}

#[test]
fn every_probe_is_incremental_bounded_slow_and_never_hides_a_failure() {
    for format in FORMATS {
        for s in SCENARIOS {
            for (thickness, max) in [
                (10.0, None),
                (6.35, Some(20.0)),
                (0.0, Some(1.0)),
                (50.0, Some(5.0)),
            ] {
                let d = setup(s, thickness, 3.0, max);
                let w = write_with(&d, format, 3, false);
                let lines: Vec<&str> = w.text.lines().collect();
                let probes: Vec<usize> = lines
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l.contains("G38") || l.contains("G37") || l.contains("G39"))
                    .map(|(i, _)| i)
                    .collect();
                let want = match s {
                    Scenario::Manual => 0,
                    Scenario::Sensor => 3,
                    _ => 2,
                };
                assert_eq!(probes.len(), want, "{s:?} probes");
                assert!(
                    !w.text.contains("G38.3") && !w.text.contains("G38.5"),
                    "no hidden failure"
                );
                for i in probes {
                    let l = lines[i];
                    assert!(l.starts_with("G91 G38.2 Z-"), "{l}");
                    let travel = -word_of(l, 'Z').unwrap();
                    let feed = word_of(l, 'F').unwrap();
                    assert!(travel > 0.0, "bounded travel in {l}");
                    assert!(
                        (travel - d.max_probe_travel.as_mm()).abs() < 1e-6,
                        "the configured max distance in {l}"
                    );
                    assert!(feed <= FEED + 1e-9 && feed > 0.0, "feed in {l}");
                    assert_eq!(lines[i + 1], "G90", "absolute again at once");
                    // X, Y never in a probe line
                    assert!(word_of(l, 'X').is_none() && word_of(l, 'Y').is_none());
                }
            }
        }
    }
}

#[test]
fn b_and_d_set_the_work_z_from_the_plate_thickness_once_per_probe_and_c_never_sets_a_value() {
    for format in FORMATS {
        for (s, thickness) in [(Scenario::Plate, 10.0), (Scenario::PlateOnStock, 6.35)] {
            let w = write_with(&setup(s, thickness, 3.0, None), format, 3, false);
            let lines: Vec<&str> = w.text.lines().collect();
            let g10: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.starts_with("G10"))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(g10.len(), 2, "{s:?}: one G10 per change");
            for i in g10 {
                assert_eq!(
                    lines[i],
                    format!("G10 L20 P0 Z{}", curvyo_cnc_core::number(thickness))
                );
                assert!(
                    is_probe(lines[i - 2]) && lines[i - 1] == "G90",
                    "G10 right after the probe"
                );
                assert_eq!(lines[i + 1], "G53 G0 Z-5", "retract right after the G10");
            }
        }
        let c = write_with(&setup(Scenario::Sensor, 0.0, 3.0, None), format, 3, false);
        assert!(
            !c.text.contains("G43") && !c.text.contains("G10") && !c.text.contains("G92"),
            "C writes no length value"
        );
        assert!(
            c.text
                .contains("(Set Z again: no tool length offset without the Curvyo connector)")
        );
        let a = write_with(&setup(Scenario::Manual, 0.0, 3.0, None), format, 3, false);
        assert!(!a.text.contains("G38") && !a.text.contains("G10") && !a.text.contains("G43"));
    }
}

#[test]
fn the_measure_range_of_a_hold_holds_only_the_measuring_lines() {
    for format in FORMATS {
        for s in [Scenario::Plate, Scenario::Sensor, Scenario::PlateOnStock] {
            let w = write_with(&setup(s, 10.0, 3.0, None), format, 3, false);
            let lines: Vec<&str> = w.text.lines().collect();
            let with: Vec<_> = w.holds.iter().filter(|h| h.measure.is_some()).collect();
            assert!(!with.is_empty(), "{s:?}: a measure range");
            for h in with {
                let r = h.measure.clone().unwrap();
                let body: Vec<&str> = (*r.start()..=*r.end())
                    .map(|n| lines[n as usize - 1])
                    .collect();
                assert!(
                    body.iter().any(|l| is_probe(l)),
                    "{s:?}: the probe is in the range"
                );
                for l in &body {
                    assert!(
                        !matches!(*l, "M0" | "M3" | "M5") && !l.starts_with("M3 "),
                        "{s:?}: {l} in a replayed range"
                    );
                    assert!(
                        is_comment(l)
                            || is_g53(l)
                            || is_probe(l)
                            || *l == "G90"
                            || l.starts_with("G10")
                            || moves_xy(l),
                        "{s:?}: unexpected replay line {l}"
                    );
                }
                let first_xy = body.iter().position(|l| moves_xy(l)).unwrap();
                let probe = body.iter().position(|l| is_probe(l)).unwrap();
                assert!(
                    first_xy < probe,
                    "{s:?}: a retry moves to the plate or sensor before the probe"
                );
                assert!(
                    body[..first_xy]
                        .iter()
                        .all(|l| is_comment(l) || **l == *"G53 G0 Z-5"),
                    "{s:?}: only the safe-Z retract may precede the XY move: {body:?}"
                );
            }
        }
    }
}

#[test]
fn a_legacy_probe_flag_is_ignored_when_a_description_is_present() {
    for format in FORMATS {
        for s in SCENARIOS {
            let d = setup(s, 10.0, 3.0, None);
            let off = write_with(&d, format, 2, false).text;
            let on = write_with(&d, format, 2, true).text;
            assert_eq!(off, on, "{s:?}: ToolChange.probe must not double the probe");
        }
    }
}

#[test]
fn a_profile_without_a_description_writes_todays_bytes_and_other_dialects_ignore_one() {
    let ops = ops(2);
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    for (format, file, page) in [
        (
            OutputFormat::Grbl,
            "cnc_grbl_tool_change.nc",
            "Tool changes",
        ),
        (
            OutputFormat::GrblHal,
            "cnc_grblhal_tool_change.nc",
            "Slice 7",
        ),
    ] {
        let text = write_gcode(
            &job,
            &header_of(&ops, &change, page),
            format,
            job.runs[0].tool.rpm,
        );
        let want = std::fs::read_to_string(format!(
            "{}/tests/fixtures/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert!(text == want, "{file}: today's bytes");
        assert!(!text.contains("G53") && !text.contains("homed machine"));
    }
    for format in OutputFormat::ALL {
        if FORMATS.contains(&format) || TWINS.contains(&format) {
            continue;
        }
        let plain = write_gcode(
            &job,
            &header_of(&ops, &change, "Tool changes"),
            format,
            job.runs[0].tool.rpm,
        );
        for s in SCENARIOS {
            let w = write_gcode_setup(
                &job,
                &header_of(&ops, &change, "Tool changes"),
                &setup(s, 10.0, 3.0, None),
                Some(&stock()),
                format,
                job.runs[0].tool.rpm,
            );
            assert!(
                w.text == plain,
                "{format:?} {s:?}: the description is ignored"
            );
            assert!(w.holds.is_empty());
        }
    }
}

#[test]
fn the_writer_is_deterministic() {
    for s in SCENARIOS {
        let d = setup(s, 10.0, 3.0, None);
        assert_eq!(
            write_with(&d, OutputFormat::Grbl, 3, false),
            write_with(&d, OutputFormat::Grbl, 3, false)
        );
    }
}

// ---- the check (S7-C4, S7-C7) ----

#[test]
fn a_good_description_passes_the_check_and_each_bad_value_names_the_number() {
    let t = travel();
    for s in SCENARIOS {
        setup(s, 10.0, 3.0, None).check(&t, Some(&stock())).unwrap();
    }
    // safe Z
    let mut d = setup(Scenario::Manual, 0.0, 3.0, None);
    d.safe_z = MachineZ::new(0.0).unwrap();
    d.check(&t, None).unwrap();
    d.safe_z = MachineZ::new(0.5).unwrap();
    let e = d.check(&t, None).unwrap_err();
    assert!(matches!(e, SetupError::SafeZ { above: true, .. }), "{e:?}");
    assert!(
        e.to_string().contains("0.500") && e.to_string().contains("above"),
        "{e}"
    );
    d.safe_z = MachineZ::new(-60.5).unwrap();
    let e = d.check(&t, None).unwrap_err();
    assert!(matches!(e, SetupError::SafeZ { above: false, .. }), "{e:?}");
    // change position, plate, sensor, route
    let mut d = setup(Scenario::Manual, 0.0, 3.0, None);
    d.change_at = Some(xy(5.0, -10.0));
    assert!(matches!(
        d.check(&t, None),
        Err(SetupError::Position { axis: 'X', .. })
    ));
    d.change_at = Some(xy(-10.0, -301.0));
    let e = d.check(&t, None).unwrap_err();
    assert!(matches!(e, SetupError::Position { axis: 'Y', .. }), "{e:?}");
    assert!(
        e.to_string().contains("-301"),
        "the number is in the words: {e}"
    );
    let mut d = setup(Scenario::Plate, 10.0, 3.0, None);
    d.measure = Measure::Plate {
        at: xy(-401.0, -50.0),
        thickness: PlateMm::new(10.0).unwrap(),
    };
    assert!(matches!(
        d.check(&t, None),
        Err(SetupError::Position { axis: 'X', .. })
    ));
    let mut d = setup(Scenario::Sensor, 0.0, 3.0, None);
    d.measure = Measure::Sensor {
        at: xy(-30.0, 1.0),
        top: MachineZ::new(-50.0).unwrap(),
    };
    assert!(matches!(
        d.check(&t, None),
        Err(SetupError::Position { axis: 'Y', .. })
    ));
    let mut d = setup(Scenario::Sensor, 0.0, 3.0, None);
    d.route.push(xy(-500.0, 0.0));
    assert!(matches!(
        d.check(&t, None),
        Err(SetupError::Position { .. })
    ));
    // sensor top at or above the safe Z, or below the travel
    for top in [SAFE, -4.0, -61.0] {
        let mut d = setup(Scenario::Sensor, 0.0, 3.0, None);
        d.measure = Measure::Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(top).unwrap(),
        };
        assert_eq!(d.check(&t, None), Err(SetupError::SensorTop), "top {top}");
    }
}

#[test]
fn the_probe_travel_must_be_positive_and_never_reach_below_the_machine() {
    let t = travel();
    let limit = default_travel(MachineZ::new(SAFE).unwrap(), -60.0, 10.0).as_mm();
    assert!((limit - 45.0).abs() < 1e-9);
    for ok in [1.0, 45.0] {
        setup(Scenario::Plate, 10.0, 3.0, Some(ok))
            .check(&t, None)
            .unwrap();
    }
    for bad in [0.0, -3.0, 45.01, 100.0, 1e9] {
        let e = setup(Scenario::Plate, 10.0, 3.0, Some(bad))
            .check(&t, None)
            .unwrap_err();
        assert!(matches!(e, SetupError::Travel { .. }), "{bad}: {e:?}");
    }
    // a sensor has no plate: the limit is the whole way down
    setup(Scenario::Sensor, 0.0, 3.0, Some(55.0))
        .check(&t, None)
        .unwrap();
    assert!(
        setup(Scenario::Sensor, 0.0, 3.0, Some(55.5))
            .check(&t, None)
            .is_err()
    );
    // D bounds the same way
    assert!(
        setup(Scenario::PlateOnStock, 10.0, 3.0, Some(46.0))
            .check(&t, Some(&stock()))
            .is_err()
    );
}

#[test]
fn a_travel_read_from_the_controller_replaces_the_default_box() {
    // $130..$132 of a small machine: 200 x 150 x 40
    let t = MachineTravel::sized([200.0, 150.0, 40.0]);
    let mut d = setup(Scenario::Manual, 0.0, 3.0, None);
    d.safe_z = MachineZ::new(-5.0).unwrap();
    d.change_at = Some(xy(-250.0, -10.0));
    assert!(d.check(&t, None).is_err(), "-250 is outside 0..-200");
    d.change_at = Some(xy(-190.0, -140.0));
    d.check(&t, None).unwrap();
    d.safe_z = MachineZ::new(-41.0).unwrap();
    assert!(d.check(&t, None).is_err(), "below a 40 mm Z travel");
    // a nonsense reading never panics the check and never widens the box
    let t = MachineTravel::sized([f64::NAN, f64::INFINITY, -40.0]);
    let _ = setup(Scenario::Manual, 0.0, 3.0, None).check(&t, None);
}

#[test]
fn nothing_the_description_needs_can_be_a_non_finite_or_out_of_range_guess() {
    assert!(MachineZ::new(f64::NAN).is_none() && MachineZ::new(f64::INFINITY).is_none());
    assert!(
        MachineXy::new(f64::NAN, 0.0).is_none() && MachineXy::new(0.0, f64::NEG_INFINITY).is_none()
    );
    assert!(WorkXy::new(f64::NAN, 0.0).is_none());
    assert!(PlateMm::new(-0.1).is_none() && PlateMm::new(50.1).is_none());
    assert!(ProbeFeedMmMin::new(9.9).is_none() && ProbeFeedMmMin::new(500.1).is_none());
    assert!(ProbeFeedMmMin::new(0.0).is_none());
    assert!(SpinDownS::new(-1.0).is_none() && SpinDownS::new(30.1).is_none());
}

#[test]
fn scenario_d_needs_a_stock_and_a_touch_point_on_it() {
    let t = travel();
    let d = setup(Scenario::PlateOnStock, 10.0, 3.0, None);
    assert_eq!(d.check(&t, None), Err(SetupError::NoStock));
    assert_eq!(
        SetupError::NoStock.to_string(),
        "Plate on the workpiece needs a stock on this page."
    );
    let mut d = d;
    for (x, ok) in [(0.0, true), (200.0, true), (200.1, false), (-0.1, false)] {
        d.measure = Measure::OnStock {
            at: Some(WorkXy::new(x, 75.0).unwrap()),
            thickness: PlateMm::new(10.0).unwrap(),
        };
        assert_eq!(d.check(&t, Some(&stock())).is_ok(), ok, "x {x}");
    }
    // the default point is the stock's centre and writes it
    let d = setup(Scenario::PlateOnStock, 10.0, 3.0, None);
    let w = write_with(&d, OutputFormat::Grbl, 2, false);
    assert!(w.text.contains("G0 X100 Y75\n"), "{}", w.text);
}

// ---- the record (S7-C1) ----

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn record(d: Option<ChangeSetup>) -> (String, Value) {
    let mut p = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut p.id);
    p.values.change_setup = d;
    let t = write_record(&p, |_| json!([]));
    let v: Value = serde_json::from_str(&t).unwrap();
    (t, v)
}

fn read(t: &str) -> Result<curvyo_cnc_core::CncProfile, RecordError> {
    read_record(&format!("{ID}.json"), t, |_| Some(Vec::new()))
}

#[test]
fn the_record_carries_a_description_only_when_there_is_one_and_reads_back_exactly() {
    let (plain, pv) = record(None);
    assert!(!plain.contains("change_setup"));
    assert!(
        pv["format_version"].as_u64().unwrap() < 18,
        "no description, no bump"
    );
    for s in SCENARIOS {
        let d = setup(s, 10.0, 3.0, None);
        let (t, v) = record(Some(d.clone()));
        assert_eq!(v["format_version"], 18, "{s:?}");
        assert_eq!(read(&t).unwrap().values.change_setup, Some(d), "{s:?}");
        // a value out of its range, a wrong type or an unknown key damages, never guesses
        for (key, bad) in [
            ("safe_z_mm", json!("deep")),
            ("probe_feed_mm_min", json!(0)),
            ("probe_feed_mm_min", json!(9000)),
            ("spin_down_s", json!(-2)),
            ("scenario", json!("changer")),
            ("route_mm", json!([[1.0]])),
            ("surprise", json!(1)),
        ] {
            let mut v = v.clone();
            v["change_setup"][key] = bad;
            assert_eq!(
                read(&v.to_string()),
                Err(RecordError::Damaged),
                "{s:?} {key}"
            );
        }
    }
    // a description in a record that claims to be older is damaged
    let (t, _) = record(Some(setup(Scenario::Plate, 10.0, 3.0, None)));
    let old = t.replace("\"format_version\": 18", "\"format_version\": 16");
    assert_eq!(read(&old), Err(RecordError::Damaged));
}

#[test]
fn the_grbl_twins_that_write_a_description_write_it_just_as_safely() {
    for format in TWINS {
        for s in SCENARIOS {
            let w = write_with(&setup(s, 10.0, 3.0, None), format, 3, false);
            let label = format!("{format:?} {s:?}");
            assert_eq!(assert_changes_safe(&w.text, s, 3.0, &label), 2);
            assert!(!w.text.contains("G38.3"), "{label}");
        }
    }
}
