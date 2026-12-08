//! Session tests of `specs/hhhm-cnc-materials` criteria 6 to 10: the cutter's flutes, flute form
//! and centre cutting on the tool row, the output group's cutter lines, and the machine's spindle
//! minimum.

use super::material_tests::{checks, cnc, profile, rect, undo_name, view};
use curvyo_document_core::NodeId;

use super::super::Session;

/// A page with a Profile on a new flat end mill of 6 mm, `edits` applied to the tool first.
fn page_with_tool(edits: &[(&str, &str)]) -> (Session, String, NodeId) {
    let mut s = cnc(6_001);
    let tool = s.add_cnc_tool("flat", [3; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&tool, "diameter_mm", "6"), Ok(true));
    for (field, text) in edits {
        assert_eq!(s.edit_cnc_tool(&tool, field, text), Ok(true), "{field}");
    }
    let item = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[item]);
    assert_eq!(s.edit_cnc_setting(op, "tool", &tool), Ok(true));
    (s, tool, op)
}

#[test]
fn c6_c7_the_tool_row_shows_flutes_form_and_a_missing_centre_cut() {
    let (mut s, tool, _) = page_with_tool(&[]);
    let line = |s: &Session| {
        let v = view(s);
        let row = v["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == tool.as_str());
        row.unwrap()["line2"].as_str().unwrap().to_owned()
    };
    assert_eq!(line(&s), "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down");
    assert_eq!(s.edit_cnc_tool(&tool, "flutes", "1"), Ok(true));
    assert_eq!(s.edit_cnc_tool(&tool, "flute_form", "upcut"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit tool");
    assert_eq!(s.edit_cnc_tool(&tool, "centre_cutting", "false"), Ok(true));
    assert_eq!(
        line(&s),
        "1 flute, upcut, no centre cut · 800 mm/min · 12,000 rpm · 1 mm down"
    );
    let v = view(&s);
    let numbers = &v["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == tool.as_str())
        .unwrap()["numbers"];
    assert_eq!(
        (
            numbers["flute_form"].as_str(),
            numbers["centre_cutting"].as_bool()
        ),
        (Some("upcut"), Some(false))
    );
    // A drill takes flutes but neither a form nor a centre cut; a V-bit takes a form only.
    let drill = s.add_cnc_tool("drill", [4; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&drill, "flutes", "3"), Ok(true));
    assert!(s.edit_cnc_tool(&drill, "flute_form", "upcut").is_err());
    let v_bit = s.add_cnc_tool("v_bit", [5; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&v_bit, "flute_form", "downcut"), Ok(true));
    assert!(s.edit_cnc_tool(&v_bit, "centre_cutting", "false").is_err());
}

#[test]
fn c8_a_flat_without_a_centre_cut_raises_the_warn_line_and_export_stays_open() {
    let (mut s, tool, _) = page_with_tool(&[]);
    let line = "Flat 6 mm has no centre cut: pre-drill or start off the part.";
    assert!(!checks(&s).iter().any(|c| c == line));
    assert_eq!(s.edit_cnc_tool(&tool, "centre_cutting", "false"), Ok(true));
    let all = checks(&s);
    assert_eq!(all.iter().filter(|c| *c == line).count(), 1, "{all:?}");
    let v = view(&s);
    let check = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["text"] == line)
        .unwrap();
    assert_eq!(check["severity"], "warn");
    assert!(s.cnc_export().is_some(), "Export is not blocked");
}

#[test]
fn c9_a_downcut_tool_deeper_than_twice_its_diameter_warns_and_no_number_changes() {
    let (mut s, tool, op) = page_with_tool(&[("flute_form", "downcut")]);
    let line = "Downcut 6 mm: chips pack at this depth.";
    assert!(
        !checks(&s).iter().any(|c| c == line),
        "10 mm is under 2 x 6"
    );
    let id = op;
    let before = s.cnc_export().unwrap().bytes;
    assert_eq!(s.edit_cnc_setting(id, "depth_mm", "13"), Ok(true));
    assert!(checks(&s).iter().any(|c| c == line));
    assert_eq!(s.edit_cnc_tool(&tool, "flute_form", "straight"), Ok(true));
    assert!(!checks(&s).iter().any(|c| c == line));
    assert_eq!(s.edit_cnc_setting(id, "depth_mm", "10"), Ok(true));
    assert_eq!(
        s.cnc_export().unwrap().bytes,
        before,
        "the form changes no number"
    );
}

#[test]
fn c10_the_machine_has_a_spindle_minimum_edited_alone_or_as_a_pair() {
    let mut s = cnc(6_002);
    let id = s
        .duplicate_machine("generic-grbl-router", [3; 16], 1)
        .unwrap();
    assert!(s.pick_cnc_profile(&id));
    let value = |s: &Session, key: &str| {
        let v = s.machines_view();
        let body = serde_json::to_value(&v).unwrap().to_string();
        assert!(body.contains(key), "{key} in {body}");
        s.manufacturing
            .cnc
            .find(&id)
            .map(|p| (p.values.spindle_min.get(), p.values.spindle_max.get()))
            .unwrap()
    };
    assert_eq!(value(&s, "spindle_min_rpm"), (0, 12_000));
    assert_eq!(
        s.set_machine_value(&id, "spindle_range_rpm", "2,000:24,000", 2),
        Ok(None)
    );
    assert_eq!(value(&s, "spindle_max_rpm"), (2_000, 24_000));
    // Min and max equal, a minimum above the maximum, out-of-range numbers: refused, nothing set.
    assert_eq!(
        s.set_machine_value(&id, "spindle_range_rpm", "5000:5000", 3),
        Ok(None)
    );
    assert_eq!(
        s.set_machine_value(&id, "spindle_min_rpm", "6000", 4),
        Err("Spindle min is at most max (5,000 rpm).".to_owned())
    );
    assert_eq!(
        s.set_machine_value(&id, "spindle_max_rpm", "100001", 5),
        Err("Spindle max is 1 to 100,000 rpm.".to_owned())
    );
    assert_eq!(
        s.set_machine_value(&id, "spindle_min_rpm", "100001", 6),
        Err("Spindle min is 0 to 100,000 rpm.".to_owned())
    );
    assert_eq!(value(&s, "spindle_min_rpm"), (5_000, 5_000));
    assert_eq!(
        s.set_machine_value(&id, "spindle_min_rpm", "0", 7),
        Ok(None)
    );
}
