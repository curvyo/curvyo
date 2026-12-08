//! Session tests of `specs/hhhm-cnc-materials` criteria 12, 16, 18, 19, 20: the page's Safe range and
//! an operation's own position, the typed spindle speed, the depth per pass, a V-carve's one pass and
//! the `M3 S` line where two operations of one tool run at different speeds.

use serde_json::{Value, json};

use super::super::Session;
use super::material_tests::{checks, cnc, flat_profile, gcode, mdf, mill, undo_name, view};

fn numbers(s: &Session) -> Value {
    view(s)["operations"][0]["numbers"].clone()
}

/// A page on the customer's mill, an own MDF material and a Profile on a 6 mm one-flute cutter.
fn page_on_mdf() -> (Session, curvyo_document_core::NodeId) {
    let mut s = cnc(910_001);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 1);
    let tool = s.add_cnc_tool("flat", [7; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&tool, "diameter_mm", "6"), Ok(true));
    assert_eq!(s.edit_cnc_tool(&tool, "flutes", "1"), Ok(true));
    let (op, _) = flat_profile(&mut s);
    assert_eq!(s.edit_cnc_setting(op, "tool", &tool), Ok(true));
    assert!(s.use_cnc_material("MDF", &id));
    (s, op)
}

/// Criterion 12: the page's position is one step "Safe range", saved with the page, shown with the
/// two numbers it gives; undo returns it.
#[test]
fn c12_the_page_slider_moves_every_operation_that_follows_it_in_one_step() {
    let (mut s, _) = page_on_mdf();
    let n = numbers(&s);
    assert_eq!(
        (
            n["rpm"].clone(),
            n["feed_mm_min"].clone(),
            n["safeRange"].clone()
        ),
        (json!(16_579), json!(1_865.0), json!(25))
    );
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(picker["cncSafeRange"]["value"], 25);
    assert_eq!(
        picker["cncSafeRange"]["line"],
        "Flat 6 mm: 313 m/min, 0.113 mm per tooth"
    );
    assert_eq!(picker["cncSafeRange"]["window"], "Window 0.090 to 0.180 mm");
    assert!(s.set_cnc_safe_range(50));
    assert_eq!(undo_name(&mut s), "Safe range");
    let n = numbers(&s);
    assert_eq!(
        (n["rpm"].clone(), n["feed_mm_min"].clone()),
        (json!(19_894), json!(2_686.0))
    );
    assert!(!s.set_cnc_safe_range(50), "unchanged");
    assert!(!s.set_cnc_safe_range(101), "out of range");
    assert!(gcode(&s).contains("S19894"));
    let _ = s.undo();
    assert_eq!(numbers(&s)["rpm"], 16_579);
    // Saved with the page; a value that is no percent reads 25 with the damage notice.
    assert!(s.set_cnc_safe_range(75));
    let bytes = s.pack_for_save().unwrap();
    let mut other = Session::open(910_002, &bytes).unwrap();
    let page = other
        .document
        .manufacturings()
        .into_iter()
        .find_map(|m| m.page)
        .unwrap();
    assert!(other.activate_page(&page.id));
    assert_eq!(view(&other)["operations"][0]["numbers"]["safeRange"], 75);
}

/// Criterion 12: an operation may carry its own position, shown as "Typed · Page 25 %", Reset
/// returns it to the page's.
#[test]
fn c12_an_operation_can_override_the_page_position_and_reset_to_it() {
    let (mut s, op) = page_on_mdf();
    assert_eq!(numbers(&s)["safeRangeLine"], "Page");
    assert_eq!(s.edit_cnc_setting(op, "safe_range_pct", "50"), Ok(true));
    assert_eq!(undo_name(&mut s), "Safe range");
    let n = numbers(&s);
    assert_eq!(
        (
            n["rpm"].clone(),
            n["safeRange"].clone(),
            n["safeRangeLine"].clone(),
            n["safeRangeOwn"].clone()
        ),
        (
            json!(19_894),
            json!(50),
            json!("Typed · Page 25 %"),
            json!(true)
        )
    );
    assert_eq!(
        s.edit_cnc_setting(op, "safe_range_pct", "101"),
        Err("Safe range is 0 to 100 %.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(op, "safe_range_pct", ""), Ok(true));
    assert_eq!(
        undo_name(&mut s),
        "Safe range",
        "Reset to page is one step too"
    );
    assert_eq!(numbers(&s)["safeRangeLine"], "Page");
    assert_eq!(numbers(&s)["rpm"], 16_579);
}

/// Criteria 14, 16: a typed spindle speed is used as it is and never second-guessed; with a typed
/// feed too the Safe range is "Not used" and no result line shows.
#[test]
fn c16_a_typed_spindle_speed_is_used_as_it_is() {
    let (mut s, op) = page_on_mdf();
    assert_eq!(s.edit_cnc_setting(op, "rpm", "18000"), Ok(true));
    let n = numbers(&s);
    assert_eq!(
        (n["rpm"].clone(), n["rpmLine"].clone()),
        (json!(18_000), json!("Typed · Material 16,579"))
    );
    assert_eq!(
        n["feed_mm_min"], 1_865.0,
        "the feed is not recalculated for a typed speed"
    );
    assert!(gcode(&s).contains("S18000"));
    assert_eq!(s.edit_cnc_setting(op, "feed_mm_min", "1200"), Ok(true));
    let n = numbers(&s);
    assert_eq!(
        (n["safeRangeLine"].clone(), n["cuts"].clone()),
        (json!("Not used: typed numbers"), Value::Null)
    );
    assert_eq!(n["rpmReasons"], json!([]));
    assert_eq!(s.edit_cnc_setting(op, "reset_to_tool", ""), Ok(true));
    assert_eq!(numbers(&s)["rpm"], 16_579);
    // A typed speed over the machine's 24,000 rpm warns and is written as typed.
    assert_eq!(s.edit_cnc_setting(op, "rpm", "30000"), Ok(true));
    assert!(
        checks(&s)
            .iter()
            .any(|l| l.contains("runs at 30000 rpm, over the machine's 24000 rpm."))
    );
    assert!(gcode(&s).contains("S30000"));
}

/// Criterion 18: under a Material source the depth per pass is half the diameter; criterion 19: a
/// V-carve cuts its Max depth in one pass; with the Default numbers nothing changes.
#[test]
fn c18_c19_depth_per_pass_and_a_v_carve_in_one_pass() {
    let (mut s, op) = page_on_mdf();
    assert_eq!(numbers(&s)["stepDown_mm"], 3.0);
    assert_eq!(numbers(&s)["stepDownLine"], "Default · 50 % of diameter");
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "9"), Ok(true));
    assert_eq!(view(&s)["operations"][0]["passes"], 3);
    assert!(s.use_cnc_material("Default", ""));
    assert_eq!(numbers(&s)["stepDown_mm"], 1.0, "the tool's own step-down");
    assert!(s.use_cnc_material("MDF", &s.manufacturing.cnc.materials.sorted()[0].id.clone()));
    let v = s.add_cnc_tool("v_bit", [8; 16]).unwrap();
    let carve = {
        let item = super::material_tests::rect(&mut s, 20.0, 20.0);
        s.selection.set(&[item]);
        let id = s.press_cnc_profile("vcarve", true).unwrap();
        s.selection.set(&[]);
        id
    };
    assert_eq!(s.edit_cnc_setting(carve, "tool", &v), Ok(true));
    assert_eq!(s.edit_cnc_setting(carve, "max_depth_mm", "6"), Ok(true));
    let rows = view(&s)["operations"].clone();
    let n = &rows[1]["numbers"];
    assert_eq!(
        (n["stepDown_mm"].clone(), n["stepDownLine"].clone()),
        (json!(6.0), json!("Max depth · one pass"))
    );
    assert_eq!(rows[1]["passes"], 1);
}

/// Architect MR7: two operations of one tool at different speeds write `M3 S` between them with no
/// tool change; operations at one speed write the file as before.
#[test]
fn mr7_two_operations_of_one_tool_at_two_speeds_write_an_s_word_between_them() {
    let (mut s, op) = page_on_mdf();
    let a = super::material_tests::rect(&mut s, 80.0, 20.0);
    s.selection.set(&[a]);
    let second = s.press_cnc_profile("outside", true).unwrap();
    s.selection.set(&[]);
    let tool = view(&s)["operations"][0]["numbers"]["tool"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(s.edit_cnc_setting(second, "tool", &tool), Ok(true));
    let spindle = |s: &Session| {
        gcode(s)
            .lines()
            .filter(|l| l.starts_with("M3 S"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(spindle(&s), ["M3 S16579"], "one speed: the start only");
    assert_eq!(s.edit_cnc_setting(second, "safe_range_pct", "50"), Ok(true));
    assert_eq!(spindle(&s), ["M3 S16579", "M3 S19894"]);
    assert_eq!(
        gcode(&s).matches("M5").count(),
        1,
        "the spindle stops once, at the end: no tool change"
    );
    let _ = op;
}
