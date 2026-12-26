//! Session tests of `specs/3q0n` slice 7 (S7-C1, C2, C4, C7, C11, C15, C18, C21, ADR 5r7c, bnmk):
//! a page's description writes its job and plan, the plan's rows per scenario, the string table's
//! safe wording and the dialects that ignore it.

use curvyo_cnc_core::{
    ChangeSetup, CncCopy, CncProfile, MachineXy, MachineZ, Measure, OutputFormat, PlateMm,
    ProbeFeedMmMin, SpinDownS, default_travel, resize_anchor, write_copy,
};
use curvyo_connector_core::change_guide::{
    Actor, ChangePlan, Failure, GuideView, Row, RowState, RowView,
};
use curvyo_document_core::{Length, Point, ProfileChange, RectBounds};

use super::super::Session;
use super::tool_change::{failure_text, play_line, row_label, strings_json};

const CNC: &str = "curvyo.cnc";

pub(super) fn two_tool_page() -> Session {
    let mut s = Session::new(3_700_001);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let o = s.active_cnc().unwrap().page.origin;
    let rect = |s: &mut Session, x: f64| {
        s.document.create_rect(RectBounds::from_corners(
            Point::new(o.x + x, o.y + 20.0),
            Point::new(o.x + x + 40.0, o.y + 50.0),
        ))
    };
    let (a, b) = (rect(&mut s, 20.0), rect(&mut s, 100.0));
    s.selection.set(&[a]);
    s.press_cnc_profile("outside", false).unwrap();
    s.selection.set(&[b]);
    let op2 = s.press_cnc_profile("outside", true).unwrap();
    let second = s.add_cnc_tool("flat", [3; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&second, "diameter_mm", "6"), Ok(true));
    assert_eq!(s.edit_cnc_setting(op2, "tool", &second), Ok(true));
    s.selection.set(&[]);
    s
}

fn xy(x: f64, y: f64) -> MachineXy {
    MachineXy::new(x, y).unwrap()
}

/// The description of scenario `measure` on a machine 60 mm tall: safe Z -5, change at -10 -10.
fn setup(measure: Measure) -> ChangeSetup {
    let safe_z = MachineZ::new(-5.0).unwrap();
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
        route: Vec::new(),
    }
}

fn describe(s: &mut Session, setup: Option<ChangeSetup>, format: Option<OutputFormat>) {
    rewrite_copy(s, |copy| {
        copy.values.change_setup = setup;
        if let Some(format) = format {
            copy.values.output_format = format;
        }
    });
}

/// Writes the active page's copy after `change` as a profile pick.
pub(super) fn rewrite_copy(s: &mut Session, change: impl FnOnce(&mut CncCopy)) {
    let active = s.active_cnc().unwrap();
    let mut copy: CncCopy = active.copy.clone();
    change(&mut copy);
    let map = write_copy(&copy);
    let contents = s.page_contents().unwrap_or_default();
    let ok = s.recording_unguarded(|this| {
        this.document
            .set_manufacturing_profile(
                active.id,
                &map,
                active.page.size,
                resize_anchor(&active.copy),
                ProfileChange::Pick,
                &contents,
            )
            .unwrap_or(false)
    });
    assert!(ok);
}

fn plate() -> Measure {
    Measure::Plate {
        at: xy(-100.0, -50.0),
        thickness: PlateMm::new(10.0).unwrap(),
    }
}

fn sensor() -> Measure {
    Measure::Sensor {
        at: xy(-30.0, -40.0),
        top: MachineZ::new(-50.0).unwrap(),
    }
}

fn rows(plan: &ChangePlan, change: usize, hold: usize) -> Vec<Row> {
    plan.changes[change].holds[hold].rows.clone()
}

#[test]
fn s7_c02_a_page_with_a_description_writes_the_new_order_and_one_without_writes_today() {
    let mut s = two_tool_page();
    let before = s.cnc_export().unwrap();
    assert!(before.plan.is_none());
    let today = String::from_utf8(before.bytes.clone()).unwrap();
    assert!(!today.contains("G53") && !today.contains("homed machine"));
    describe(&mut s, Some(setup(Measure::None)), None);
    let export = s.cnc_export().unwrap();
    let text = String::from_utf8(export.bytes).unwrap();
    assert!(
        text.contains("M5\nG4 P3\nG53 G0 Z-5\nG53 G0 X-10 Y-10\n"),
        "{text}"
    );
    assert!(text.contains("(Tool change needs a homed machine)"));
    let plan = export.plan.unwrap();
    assert_eq!(plan.changes.len(), 1);
    let m0 = text
        .lines()
        .position(|l| l == "M0")
        .map(|i| u32::try_from(i + 1).unwrap());
    assert_eq!(
        Some(plan.changes[0].holds[0].line),
        m0,
        "the plan names the M0 line"
    );
    assert!(plan.fits(&text));
    // The send carries the same bytes and the plan.
    s.set_send_link("paired");
    let sent_profile = s.save_cnc_profile([9; 16], 1).unwrap();
    s.set_machine_value(&sent_profile, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    s.set_send_link("paired");
    let sent = s.cnc_send_job().unwrap();
    assert_eq!(sent.plan, Some(plan));
    // Removing the description gives back today's bytes.
    describe(&mut s, None, None);
    assert_eq!(s.cnc_export().unwrap().bytes, before.bytes);
}

/// `specs/x0k2-continue-job` adrs X1: a sent CNC job carries the map of its operations with their
/// T numbers and the line of each pass start, on the lines of the sent text (the change's `M0`
/// lies between the operations of the two tools); an export carries none.
#[test]
fn x0k2_a_sent_job_carries_the_map_of_its_operations_and_pass_starts() {
    for described in [false, true] {
        let mut s = two_tool_page();
        if described {
            describe(&mut s, Some(setup(Measure::None)), None);
        }
        s.set_send_link("paired");
        let id = s.save_cnc_profile([9; 16], 1).unwrap();
        s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
            .unwrap();
        s.set_send_link("paired");
        assert!(
            s.cnc_export().unwrap().map.is_none(),
            "export carries no map"
        );
        let sent = s.cnc_send_job().unwrap();
        let map = sent.map.expect("a sent job has a map");
        let text = String::from_utf8(sent.bytes).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            map.fits(lines.len(), Some(curvyo_connector_core::JobMode::Spindle)),
            "{map:?}"
        );
        assert_eq!(map.operations.len(), 2, "{map:?}");
        assert_eq!(
            map.operations.iter().map(|o| o.tool).collect::<Vec<_>>(),
            [1, 2]
        );
        for op in &map.operations {
            assert_ne!(op.name, "");
            for &line in &op.passes {
                let at = lines[usize::try_from(line).unwrap() - 1];
                assert!(
                    at.starts_with("G1") || at.starts_with("G2") || at.starts_with("G3"),
                    "{at}"
                );
            }
        }
        let first_of_second = map.operations[1].passes[0];
        let m0 = lines
            .iter()
            .position(|l| *l == "M0")
            .map(|i| u32::try_from(i + 1).unwrap());
        if described {
            assert!(
                m0.is_some_and(|m0| m0 < first_of_second),
                "the change lies before op 2"
            );
        }
        assert!(
            map.operations[0]
                .passes
                .iter()
                .all(|&l| l < first_of_second)
        );
    }
}

#[test]
fn s7_c07_s7_c04_a_description_that_cannot_be_done_writes_no_job_file() {
    let mut s = two_tool_page();
    // Scenario D needs a stock: the page has none.
    describe(
        &mut s,
        Some(setup(Measure::OnStock {
            at: None,
            thickness: PlateMm::new(10.0).unwrap(),
        })),
        None,
    );
    assert!(s.cnc_export().is_none(), "no stock, no job file");
    // A safe Z above the machine's Z travel.
    let mut high = setup(Measure::None);
    high.safe_z = MachineZ::new(5.0).unwrap();
    describe(&mut s, Some(high), None);
    assert!(
        s.cnc_export().is_none(),
        "Safe Z is above the machine's Z travel"
    );
    describe(&mut s, Some(setup(Measure::None)), None);
    assert!(s.cnc_export().is_some());
}

#[test]
fn s7_c11_the_plan_lists_the_rows_of_each_scenario_in_order() {
    let mut s = two_tool_page();
    let first = [
        Row::Stopped,
        Row::ZSafe,
        Row::AtChangePosition,
        Row::SpindleOff,
        Row::MotorsHeld,
        Row::ToolIn,
    ];
    let with = |extra: &[Row], last: Row| {
        let mut v = first.to_vec();
        v.extend_from_slice(extra);
        v.push(last);
        v
    };
    describe(&mut s, Some(setup(Measure::None)), None);
    let plan = s.cnc_export().unwrap().plan.unwrap();
    assert_eq!(rows(&plan, 0, 0), with(&[Row::ZIsSet], Row::Release));
    describe(&mut s, Some(setup(plate())), None);
    let plan = s.cnc_export().unwrap().plan.unwrap();
    assert_eq!(
        rows(&plan, 0, 0),
        with(&[Row::ClipOn, Row::PlateInPlace], Row::Measure)
    );
    assert_eq!(
        rows(&plan, 0, 1),
        [Row::ProbeTouched, Row::ZSet, Row::ClipOff, Row::Release]
    );
    assert!(plan.changes[0].measure.is_some());
    describe(&mut s, Some(setup(sensor())), None);
    let plan = s.cnc_export().unwrap().plan.unwrap();
    assert_eq!(plan.changes.len(), 2, "the reference run and the change");
    assert!(plan.changes[0].reference);
    assert_eq!(
        rows(&plan, 0, 0),
        [Row::ProbeTouched, Row::LengthStored, Row::Release]
    );
    assert_eq!(rows(&plan, 1, 0), with(&[], Row::Measure));
    assert_eq!(
        rows(&plan, 1, 1),
        [Row::ProbeTouched, Row::LengthStored, Row::Release]
    );
    // Every row is Automatic or You by its kind, and the last row of a hold resumes.
    for change in &plan.changes {
        for hold in &change.holds {
            assert!(hold.rows.last().unwrap().resumes());
        }
    }
}

#[test]
fn s7_c21_a_dialect_outside_the_grbl_family_ignores_the_description() {
    let mut s = two_tool_page();
    describe(&mut s, Some(setup(plate())), Some(OutputFormat::Mach3));
    let export = s.cnc_export().unwrap();
    let text = String::from_utf8(export.bytes).unwrap();
    assert!(
        export.plan.is_none() && !text.contains("G53") && !text.contains("G38.2"),
        "{text}"
    );
}

#[test]
fn s7_c15_no_row_says_motors_locked_spindle_off_or_drives_held_as_a_fact() {
    let table: Vec<serde_json::Value> = serde_json::from_str(&strings_json()).unwrap();
    assert_eq!(table.len(), 19);
    let forbidden = ["motors locked", "spindle off", "drives held"];
    for entry in &table {
        let label = entry["label"].as_str().unwrap().to_lowercase();
        let chip = entry["chip"].as_str().unwrap();
        let row: Row = serde_json::from_value(entry["row"].clone()).unwrap();
        assert_eq!(row_label(row).to_lowercase(), label);
        assert_eq!(
            chip,
            if row.actor() == Actor::You {
                "You"
            } else {
                "Automatic"
            }
        );
        assert!(
            !forbidden.iter().any(|f| label.contains(f)),
            "{label}: the Automatic rows say none of them"
        );
    }
    for failure in [
        Failure::ProbeNoContact {
            text: "ALARM:5".into(),
        },
        Failure::ProbeClosed,
        Failure::NoReference,
        Failure::LengthNotStored,
    ] {
        let texts = failure_text(&failure).join(" ").to_lowercase();
        assert!(!forbidden.iter().any(|f| texts.contains(f)), "{texts}");
    }
}

#[test]
fn s7_c18_the_play_bar_line_has_the_guides_step_names_in_the_guides_order() {
    let view = GuideView {
        change: 0,
        tool: 2,
        reference: false,
        hold: None,
        rows: [Row::Stopped, Row::ZSafe, Row::ToolIn, Row::Release]
            .into_iter()
            .map(|row| RowView {
                row,
                state: RowState::Waiting,
            })
            .collect(),
        offered: false,
        ready: false,
        failure: None,
    };
    let line = play_line(&view, 2, Some(1));
    assert_eq!(
        line,
        "Tool change 1 of 2 · T1 → T2: Stopped · Z at safe height · Tool is in · Release"
    );
    let names: Vec<&str> = view.rows.iter().map(|r| row_label(r.row)).collect();
    assert!(line.ends_with(&names.join(" · ")));
}

#[test]
fn s7_c01_the_description_rides_the_page_copy_and_the_record() {
    let mut s = two_tool_page();
    describe(&mut s, Some(setup(plate())), None);
    let active = s.active_cnc().unwrap();
    assert_eq!(active.copy.values.change_setup, Some(setup(plate())));
    let _ = (CncProfile::clone, Length::from_mm(0.0));
}

#[test]
fn s7_c18_the_toolpath_play_bar_stands_at_a_change_with_the_guides_line() {
    let mut s = two_tool_page();
    describe(&mut s, Some(setup(Measure::None)), None);
    let page = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&page));
    s.set_play_position(0.0);
    assert!(s.toggle_play(0.0));
    assert!(!s.play_tick(5.0e6), "stops at the change");
    let line = s.play_view().unwrap().tool_line.unwrap();
    let labels: Vec<&str> = s.cnc_export().unwrap().plan.unwrap().changes[0]
        .holds
        .iter()
        .flat_map(|h| h.rows.iter())
        .map(|r| row_label(*r))
        .collect();
    assert_eq!(
        line,
        format!("Tool change 1 of 1 · T1 → T2: {}", labels.join(" · "))
    );
}
