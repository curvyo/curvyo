//! Session tests of `specs/3q0n` slice 9 (S9-C1, S9-C2, S9-C7, S9-C8, S9-C20, ADR qyhc): a page's
//! changer writes its job and plan, the plan's rows and holds, the refusals with their words, the
//! controller's macro writing today's `M6` text and one string for every failure code.

use curvyo_cnc_core::{
    ChangerPath, ChangerSetup, CncCopy, Drawbar, DrawbarDwellS, DrawbarWord, MachineXy, MachineZ,
    OutputFormat, Pocket, ProbeFeedMmMin, Sensor, SpinDownS, resize_anchor, write_copy,
};
use curvyo_connector_core::change_guide::{Actor, Failure, MeasureKind, Row};
use curvyo_document_core::{Length, Point, ProfileChange, RectBounds};

use super::super::Session;
use super::tool_change::{failure_text, row_label};

const CNC: &str = "curvyo.cnc";

pub(super) fn two_tool_page() -> Session {
    let mut s = Session::new(3_700_002);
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

pub(super) fn changer(pockets: u32) -> ChangerSetup {
    ChangerSetup {
        path: ChangerPath::Written,
        pockets: (1..=pockets)
            .map(|t| Pocket {
                tool: t,
                at: xy(-100.0 - 20.0 * f64::from(t - 1), -20.0),
                pick_z: MachineZ::new(-30.0).unwrap(),
            })
            .collect(),
        drawbar: Drawbar {
            word: DrawbarWord::Flood,
            dwell: DrawbarDwellS::new(1.5).unwrap(),
        },
        sensor: Sensor {
            at: xy(-30.0, -40.0),
            top: MachineZ::new(-50.0).unwrap(),
        },
        safe_z: MachineZ::new(-5.0).unwrap(),
        spin_down: SpinDownS::new(3.0).unwrap(),
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: Length::from_mm(55.0),
        route: vec![xy(-60.0, -10.0)],
    }
}

pub(super) fn describe(
    s: &mut Session,
    changer: Option<ChangerSetup>,
    format: Option<OutputFormat>,
) {
    let active = s.active_cnc().unwrap();
    let mut copy: CncCopy = active.copy.clone();
    copy.values.changer = changer.map(Box::new);
    if let Some(format) = format {
        copy.values.output_format = format;
    }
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

#[test]
fn s9_c02_a_page_with_a_changer_writes_the_magazine_moves_and_the_three_hold_plan() {
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    let export = s.cnc_export().unwrap();
    let text = String::from_utf8(export.bytes).unwrap();
    assert!(
        text.contains("(Tool is out of the holder: T1)\nM0\n"),
        "{text}"
    );
    assert!(text.contains("(Tool is in the holder: T2)\nM0\n"));
    let plan = export.plan.unwrap();
    assert!(plan.fits(&text), "every hold is an M0 line of the file");
    // The reference run of T1, then the change to T2 with three holds.
    assert_eq!(plan.changes.len(), 2);
    assert!(plan.changes[0].reference);
    let change = &plan.changes[1];
    assert_eq!(change.tool, 2);
    let rows: Vec<Vec<Row>> = change.holds.iter().map(|h| h.rows.clone()).collect();
    assert_eq!(
        rows,
        [
            vec![Row::Stopped, Row::AtPocketOut, Row::ToolOutOfHolder],
            vec![Row::AtPocketIn, Row::ToolInHolder],
            vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
        ]
    );
    assert!(matches!(
        change.measure.unwrap().kind,
        MeasureKind::ChangerSensor { .. }
    ));
}

#[test]
fn s9_c07_the_tool_rows_are_always_there_and_are_you_rows() {
    for row in [Row::ToolOutOfHolder, Row::ToolInHolder] {
        assert_eq!(row.actor(), Actor::You);
        assert!(row.resumes());
        assert_ne!(row_label(row), "");
    }
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    let views = s.cnc_change_views();
    let rows: Vec<Row> = views[1].rows.iter().map(|r| r.row).collect();
    assert!(rows.contains(&Row::ToolOutOfHolder) && rows.contains(&Row::ToolInHolder));
}

#[test]
fn s9_c01_a_job_tool_without_a_pocket_writes_nothing_and_says_which() {
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(1)), None);
    assert!(s.cnc_export().is_none());
    assert_eq!(
        s.cnc_change_refusal().as_deref(),
        Some("T2 is in no pocket of the magazine.")
    );
    let mut close = changer(2);
    close.pockets[1].at = xy(-100.4, -20.0);
    describe(&mut s, Some(close), None);
    assert!(s.cnc_export().is_none());
    assert_eq!(
        s.cnc_change_refusal().as_deref(),
        Some("Pocket 2 is within 1 mm of pocket 1.")
    );
}

#[test]
fn s9_c08_the_controller_macro_writes_the_m6_text_and_sends_no_plan() {
    let mut s = two_tool_page();
    let mut macro_changer = changer(2);
    macro_changer.path = ChangerPath::ControllerMacro;
    describe(
        &mut s,
        Some(macro_changer.clone()),
        Some(OutputFormat::GrblHal),
    );
    let export = s.cnc_export().unwrap();
    let text = String::from_utf8(export.bytes).unwrap();
    assert!(text.contains("M6"), "{text}");
    assert!(!text.contains("G53 G0 X-100"));
    assert!(
        export.plan.is_none(),
        "the controller's macro has no hold of ours"
    );
    // Another dialect: the macro is refused with words, nothing is written.
    describe(&mut s, Some(macro_changer), Some(OutputFormat::Grbl));
    assert!(s.cnc_export().is_none());
    assert_eq!(
        s.cnc_change_refusal().as_deref(),
        Some("The controller's changer macro needs grblHAL.")
    );
}

#[test]
fn s9_c20_every_failure_code_has_its_own_string() {
    let mut seen = Vec::new();
    for failure in Failure::every_code() {
        let [line, _] = failure_text(&failure);
        assert!(!line.is_empty(), "{failure:?} has no string");
        assert!(!seen.contains(&line), "{failure:?} shares its string");
        seen.push(line);
    }
    let [sensor, _] = failure_text(&Failure::SensorNotTriggered {
        text: "ALARM:5".into(),
        at: [
            curvyo_connector_core::Millimetres(288.0),
            curvyo_connector_core::Millimetres(15.0),
        ],
    });
    assert_eq!(
        sensor,
        "Sensor not triggered at X 288.000 Y 15.000. Jog to check the sensor, then Retry or Stop."
    );
    assert_eq!(
        failure_text(&Failure::ToolNotReleased)[0],
        "The old tool did not leave the spindle. Do not resume. Check the drawbar, then Stop"
    );
    assert!(!Failure::ToolNotReleased.retryable());
}

#[test]
fn s9_c14_the_pane_view_lists_the_legs_the_steps_and_says_when_it_did_not_check() {
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    let view: serde_json::Value =
        serde_json::from_str(&s.cnc_tool_change_view_json(0, None)).unwrap();
    assert_eq!(view["path"], "written");
    let legs: Vec<&str> = view["legs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        legs,
        [
            "T1 to pocket 1",
            "Pick T2 from pocket 2",
            "To waypoint 1",
            "To the sensor",
            "Back, leg 1"
        ]
    );
    let steps: Vec<(&str, &str)> = view["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|st| (st["label"].as_str().unwrap(), st["actor"].as_str().unwrap()))
        .collect();
    assert!(steps.contains(&("Tool is out of the holder", "you")));
    assert!(steps.contains(&("Tool is in the holder", "you")));
    assert_eq!(
        view["checks"],
        serde_json::json!(["Legs not checked: no work offset known."]),
        "no work offset: not checked, never silently clear"
    );
    assert_eq!(view["raise_to"], serde_json::Value::Null);
    // With an offset the check runs; a page without fixtures flags nothing.
    let view: serde_json::Value =
        serde_json::from_str(&s.cnc_tool_change_view_json(0, Some(vec![0.0, 0.0]))).unwrap();
    assert_eq!(view["checks"], serde_json::json!([]));
    // Beyond the last change there is no view.
    assert_eq!(s.cnc_tool_change_view_json(1, None), "null");
}

#[test]
fn s9_c16_the_controller_macro_pane_never_marks_a_step_done_itself() {
    let mut s = two_tool_page();
    let mut c = changer(2);
    c.path = ChangerPath::ControllerMacro;
    describe(&mut s, Some(c), Some(OutputFormat::GrblHal));
    let view: serde_json::Value =
        serde_json::from_str(&s.cnc_tool_change_view_json(0, None)).unwrap();
    assert_eq!(view["path"], "controller");
    let steps = view["steps"].as_array().unwrap();
    assert_ne!(steps.len(), 0);
    assert!(
        steps
            .iter()
            .all(|st| st["actor"] == "controller" && st["row"].is_null())
    );
    assert!(
        view["legs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["controller"] == true)
    );
}

#[test]
fn s9_c03_c04_a_fixture_across_a_leg_is_flagged_by_name_and_no_raise_is_offered() {
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    assert!(s.press_panel_tab("fixtures"));
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("pin"));
    s.pointer_down(Point::new(o.x + 150.0, o.y + 150.0), false);
    s.pointer_up(Point::new(o.x + 150.0, o.y + 150.0), false, false);
    s.end_fixture_placement();
    let height = s.active_cnc().unwrap().page.size.height.as_mm();
    // The pin sits at work (150, height - 150); the offset puts it at machine X -110 Y -20, on
    // the leg from pocket 1 to pocket 2.
    let offset = vec![-260.0, -20.0 - (height - 150.0)];
    let view: serde_json::Value =
        serde_json::from_str(&s.cnc_tool_change_view_json(0, Some(offset))).unwrap();
    let checks: Vec<&str> = view["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    assert!(
        checks
            .iter()
            .any(|c| c.starts_with("Leg 2 passes ") && c.ends_with("; its height is not known.")),
        "{checks:?}"
    );
    assert_eq!(
        view["raise_to"],
        serde_json::Value::Null,
        "an unknown top is never raised over"
    );
    // The job is still written (permit over refuse).
    assert!(s.cnc_export().is_some());
}

#[test]
fn s9_c04_the_stocks_known_top_flags_a_leg_and_raise_safe_z_is_written_for_that_change() {
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let at = |x: f64, y: f64| Point::new(o.x + x, o.y + h - y);
    let stock = s
        .document
        .create_rect(RectBounds::from_corners(at(100.0, 10.0), at(140.0, 40.0)));
    s.selection.set(&[stock]);
    assert!(s.toggle_stock());
    s.selection.set(&[]);
    // Work zero is the stock's top: Z -8 puts it 3 mm below the safe Z of -5, under the 5 mm rule.
    // The stock lies at machine X -150 to -110, Y -35 to -5, across the leg between the pockets.
    let offset = vec![-250.0, -45.0, -8.0];
    let view = |s: &Session| -> serde_json::Value {
        serde_json::from_str(&s.cnc_tool_change_view_json(0, Some(offset.clone()))).unwrap()
    };
    let before = view(&s);
    let checks: Vec<&str> = before["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    assert!(
        checks.contains(&"Leg 2 passes Stock less than 5 mm above its top."),
        "{checks:?}"
    );
    assert_eq!(before["raise_to"], -3.0);
    let text = |s: &Session| String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert!(!text(&s).contains("G53 G0 Z-3\n"));
    // The press raises that change; the check clears, the file and the plan carry the height.
    assert!(s.cnc_raise_safe_z(0, Some(offset.clone())));
    let after = view(&s);
    assert_eq!(after["raised"], -3.0);
    assert_eq!(after["raise_to"], serde_json::Value::Null);
    assert!(
        after["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| !c.as_str().unwrap().starts_with("Leg 2 passes"))
    );
    assert!(text(&s).contains("G53 G0 Z-3\n"));
    assert_eq!(s.cnc_export().unwrap().plan.unwrap().safe_z.0, -3.0);
    // Nothing is raised above the Z travel (machine Z ends at 0): top -2 would need +3.
    let high = vec![-250.0, -45.0, -2.0];
    let mut t = two_tool_page();
    describe(&mut t, Some(changer(2)), None);
    let stock = t
        .document
        .create_rect(RectBounds::from_corners(at(100.0, 10.0), at(140.0, 40.0)));
    t.selection.set(&[stock]);
    assert!(t.toggle_stock());
    let json: serde_json::Value =
        serde_json::from_str(&t.cnc_tool_change_view_json(0, Some(high.clone()))).unwrap();
    assert_eq!(json["raise_to"], serde_json::Value::Null);
    assert!(!t.cnc_raise_safe_z(0, Some(high)));
}

#[test]
fn s9_c17_the_play_bar_at_a_change_names_it_and_the_view_has_the_route_to_play() {
    let mut s = two_tool_page();
    assert_eq!(s.cnc_play_change(), None, "no changer, nothing to play");
    describe(&mut s, Some(changer(2)), None);
    assert_eq!(s.cnc_play_change(), None, "no play position");
    let page = s.active_cnc().unwrap();
    let job = s.cnc_job(&page, super::job::CncBuild::Cached);
    let t = super::tool_order::change_times(&job)[0];
    s.manufacturing.cnc.play = Some(t);
    assert_eq!(s.cnc_play_change(), Some(0));
    s.manufacturing.cnc.play = Some(t / 2.0);
    assert_eq!(s.cnc_play_change(), None, "between the changes");
    // With no controller the view is the description's: its legs and its steps, in order.
    let view: serde_json::Value =
        serde_json::from_str(&s.cnc_tool_change_view_json(0, None)).unwrap();
    assert!(view["legs"].as_array().unwrap().len() >= 4);
    assert_eq!(view["steps"][0]["row"], "stopped");
}
