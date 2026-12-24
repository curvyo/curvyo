//! Session tests of `specs/0161-cnc-output` slice 1: Add page, profile, the laser's fixtures,
//! tools, Profile outside and inside, the checks, the Toolpath view and its time, Export and Send.
#![allow(clippy::many_single_char_names)]

use super::{read_record, write_record};
use curvyo_connector_core::virtual_grbl::plan_time;
use curvyo_document_core::{Direction, DocumentSize, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;
use super::job::grbl_settings;

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_001);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

/// A rectangle from `(x, y)` page mm, `w` x `h` mm.
fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + h),
    ))
}

fn assign(s: &mut Session, side: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_cnc_profile(side, false).unwrap();
    s.selection.set(&[]);
    id
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn checks(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{}: {}",
                c["severity"].as_str().unwrap(),
                c["text"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn criterion_1_2_add_page_is_the_work_area_with_the_generic_grbl_router() {
    let mut s = Session::new(161_002);
    let steps = s.undo_len();
    s.add_page_of_kind(CNC, None).unwrap();
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s), "Add CNC page");
    let page = s.active_cnc().unwrap();
    assert_eq!(page.page.size, DocumentSize::from_mm(300.0, 300.0));
    let v = view(&s);
    assert_eq!(v["profile"]["name"], "Generic GRBL router");
    assert_eq!(v["profile"]["output"], "GRBL");
    assert_eq!(v["profile"]["safeHeight"], 5.0);
    assert!(s.active_manufacturing().is_none(), "no laser tools");
    let before = s.active_cnc().unwrap().page.size;
    let _ = s.set_document_side(crate::session::DocumentSide::Width, "200");
    assert_eq!(s.active_cnc().unwrap().page.size, before, "not editable");
}

#[test]
fn criterion_2_save_as_profile_writes_a_cnc_record_with_the_connector() {
    let mut s = cnc();
    let id = s.save_cnc_profile([7; 16], 1_700_000_000_000).unwrap();
    // ADR 0098: the connector address is a Machines-tab field of the record.
    assert_eq!(
        s.set_machine_value(&id, "connector", "127.0.0.1:7447", 1_700_000_000_001),
        Ok(None)
    );
    let record = s.manufacturing.cnc.find(&id).unwrap().clone();
    let text = write_record(&record);
    assert!(text.contains("\"kind\": \"cnc\""));
    let read = read_record(&curvyo_laser_core::record_file_name(&id), &text).unwrap();
    assert_eq!(read.values.connection.connector_address, "127.0.0.1:7447");
    assert_eq!(view(&s)["profile"]["connector"], "127.0.0.1:7447");
}

/// Customer revision 2026-11-28: a CNC page has no stock; its Fixtures tab is the laser's (on the
/// built-in router the Generic laser's line saying how to get sets, browser pass 3), and a job pin
/// placed there is a fixture of the page that never reaches the G-code.
#[test]
fn a_cnc_page_has_no_stock_and_the_lasers_fixtures() {
    let mut s = cnc();
    let m = s.active_output_page().unwrap();
    assert!(m.fixtures.is_empty(), "no stock fixture");
    assert!(view(&s).get("stock").is_none());
    assert!(s.press_panel_tab("fixtures"));
    let fixtures = s.fixtures_view().expect("the laser's Fixtures tab");
    assert!(fixtures.sets.is_empty() && !fixtures.can_add_set);
    assert_eq!(
        fixtures.profile_hint.as_deref(),
        Some(
            "Fixture sets are kept in a machine profile. Save this machine as a profile to add sets."
        ),
        "the Generic laser's line under Machine sets"
    );
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    assign(&mut s, "outside", &[a]);
    let before = s.export_job("Parts.curvyo").unwrap().bytes;
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("pin"));
    s.pointer_down(Point::new(o.x + 150.0, o.y + 150.0), false);
    s.pointer_up(Point::new(o.x + 150.0, o.y + 150.0), false, false);
    s.end_fixture_placement();
    assert_eq!(s.fixtures_view().unwrap().job_fixtures.len(), 1);
    assert_eq!(s.export_job("Parts.curvyo").unwrap().bytes, before);
    let text = String::from_utf8(before).unwrap();
    assert!(
        text.contains("(Work zero: front left corner of the page, Z 0 on top of the material)")
    );
    assert!(!text.contains("Stock"));
}

/// Criterion 22: a CNC machine holds fixture sets as a laser profile does: Save as takes the
/// page's sets into the record, a set edit writes the record (format 10) and a second page on
/// that machine starts with its sets; the built-in router holds none.
#[test]
fn criterion_22_a_cnc_machine_holds_fixture_sets_like_the_laser() {
    let mut s = cnc();
    assert!(!s.fixture_sets_editable(), "the built-in holds no sets");
    let id = s.save_cnc_profile([9; 16], 1).unwrap();
    assert!(s.fixture_sets_editable());
    let fixtures = s.fixtures_view().unwrap();
    assert!(fixtures.can_add_set);
    let set = s.add_fixture_set().unwrap();
    assert!(s.rename_fixture_set(set, "Spoilboard"));
    let record = s.manufacturing.cnc.find(&id).unwrap().clone();
    assert_eq!(record.fixture_sets.len(), 1);
    assert_eq!(record.fixture_sets[0].name, "Spoilboard");
    let text = write_record(&record);
    assert!(text.contains("\"format_version\": 14") && text.contains("Spoilboard"));
    // Undo of the rename takes the record back, redo forward again.
    let name = |s: &Session| {
        s.manufacturing.cnc.find(&id).unwrap().fixture_sets[0]
            .name
            .clone()
    };
    s.undo();
    assert_eq!(name(&s), "Set 1");
    s.redo();
    assert_eq!(name(&s), "Spoilboard");
    s.add_page_of_kind(curvyo_cnc_core::PROCESS_ID, Some(&id))
        .unwrap();
    let second = s.fixtures_view().unwrap();
    assert_eq!(second.sets.len(), 1);
    assert_eq!(second.sets[0].name, "Spoilboard");
    // Back on the built-in router the page's mirror is empty.
    assert!(s.pick_cnc_profile(curvyo_cnc_core::GENERIC_GRBL_ROUTER.id));
    assert_eq!(s.fixtures_view().unwrap().sets.len(), 0, "no sets");
}

#[test]
fn criterion_4_71_one_default_tool_ranges_and_two_tools_change_in_one_job() {
    let mut s = cnc();
    let v = view(&s);
    assert_eq!(v["tools"][0]["name"], "Flat 3.175 mm");
    assert_eq!(
        v["tools"][0]["line2"],
        "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down"
    );
    let first = v["tools"][0]["id"].as_str().unwrap().to_owned();
    let second = s.add_cnc_tool("flat", [3; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Add tool");
    assert!(s.edit_cnc_tool(&second, "diameter_mm", "30").is_err());
    assert_eq!(s.edit_cnc_tool(&second, "diameter_mm", "6"), Ok(true));
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let b = rect(&mut s, 100.0, 20.0, 40.0, 30.0);
    assign(&mut s, "outside", &[a]);
    s.selection.set(&[b]);
    let op2 = s.press_cnc_profile("outside", true).unwrap();
    assert_eq!(s.edit_cnc_setting(op2, "tool", &second), Ok(true));
    // Slice 6 (criterion 71): two tools no longer block; the file changes tool once.
    assert!(checks(&s).iter().all(|c| !c.contains("One tool per job")));
    let file = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert_eq!(file.matches("\nM0\n").count(), 1, "{file}");
    // Since slice 5 (criterion 65, UX M14): deleting a used library tool keeps Profile 2 on its
    // stored copy, listed under "In this project"; a built-in cannot be deleted.
    assert!(s.remove_cnc_tool(&second));
    assert_eq!(undo_name(&mut s), "Delete tool");
    let v = view(&s);
    assert_eq!(v["operations"][1]["numbers"]["tool"], second.as_str());
    let copy = v["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == second.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        (copy["section"].as_str(), copy["name"].as_str()),
        (Some("project"), Some("Flat 6 mm"))
    );
    assert!(!s.remove_cnc_tool(&first), "a built-in stays");
}

#[test]
fn criterion_5_profile_has_side_depth_tool_direction_and_the_tools_feeds() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let op = assign(&mut s, "outside", &[a]);
    assert_eq!(undo_name(&mut s), "Assign to Profile 1");
    let v = view(&s);
    let n = &v["operations"][0]["numbers"];
    assert_eq!(n["side"], "outside");
    assert_eq!(n["direction"], "conventional");
    assert_eq!(n["depth_mm"], 10.0);
    assert_eq!(n["feed_mm_min"], 800.0);
    assert_eq!(
        v["operations"][0]["line3"],
        "Ø 3.175 mm, 10 mm deep, 10 passes, 800 mm/min"
    );
    assert_eq!(
        s.edit_cnc_setting(op, "depth_mm", "61"),
        Err("Depth is 0.1 to 60.0 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(op, "feed_mm_min", "600"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit settings");
    let v = view(&s);
    assert!(
        v["operations"][0]["line3"]
            .as_str()
            .unwrap()
            .ends_with("600 mm/min typed")
    );
}

#[test]
fn criteria_7_10_too_narrow_and_outside_the_work_area_block_export() {
    let mut s = cnc();
    let slot = rect(&mut s, 20.0, 20.0, 30.0, 2.0);
    assign(&mut s, "inside", &[slot]);
    assert!(
        checks(&s).contains(&"block: Profile 1: 1 item is too narrow for this tool.".to_owned())
    );
    assert!(s.cnc_export().is_none());
    let mut s = cnc();
    let off = rect(&mut s, 280.0, 20.0, 50.0, 30.0);
    assign(&mut s, "outside", &[off]);
    assert!(
        checks(&s).contains(&"block: 1 item lies outside the 300 × 300 mm work area.".to_owned())
    );
    assert!(s.cnc_export().is_none());
}

#[test]
fn criteria_11_12_14_18_19_the_view_the_file_and_the_send_agree() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let op = assign(&mut s, "outside", &[a]);
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "3"), Ok(true));
    let steps = s.undo_len();
    let job = s.export_job("Parts.curvyo").unwrap();
    assert_eq!(job.name, "Parts - CNC 1.nc");
    assert_eq!(job.extension, "nc");
    assert_eq!(s.undo_len(), steps, "no step");
    assert_eq!(
        s.export_job("Parts.curvyo").unwrap().bytes,
        job.bytes,
        "byte-identical"
    );
    let text = String::from_utf8(job.bytes.clone()).unwrap();
    assert!(text.contains("G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\n"));
    let values = s.active_cnc().unwrap().copy.values;
    let planned = plan_time(&text, &grbl_settings(&values)).total.get();
    let v = view(&s);
    // The view plans each travel and cut from rest to rest (`plan.rs`): within 1 % of the file.
    let shown = v["play"]["length"].as_f64().unwrap();
    assert!(
        shown >= planned - 1e-9 && shown <= planned * 1.01,
        "{shown} {planned}"
    );
    assert!(v["total"]["time"].as_str().unwrap().starts_with("About "));
    // The Toolpath view draws the moves.
    let page_id = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&page_id));
    assert!(
        s.cnc_toolpath(s.view())
            .is_some_and(|l| !l.triangles.is_empty())
    );
    let readout: Value = serde_json::from_str(&s.set_cnc_play(planned / 2.0)).unwrap();
    assert!(readout["text"].as_str().unwrap().contains(" · Z "));
    // Send needs a saved profile with a connector address; it sends Export's bytes.
    assert!(s.cnc_send_job().is_none());
    let id = s.save_cnc_profile([9; 16], 1).unwrap();
    s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    // Paired, as the frontend tells the session (`0125` S3; greyed otherwise since slice 8).
    s.set_send_link("paired");
    let sent = s.cnc_send_job().unwrap();
    assert_eq!(sent.bytes, job.bytes);
    assert_eq!(sent.address, "127.0.0.1:7447");
}

/// The view plans each operation from rest to rest (`plan.rs`); the file's planner runs the job
/// as one plan. The view's time is never under the file's and stays within 1 % of it here.
#[test]
fn criterion_18_the_view_time_of_two_operations_is_within_a_percent_of_the_file_s() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let b = rect(&mut s, 100.0, 20.0, 40.0, 40.0);
    let _ = assign(&mut s, "outside", &[a]);
    let _ = assign(&mut s, "inside", &[b]);
    let text = String::from_utf8(s.export_job("Parts.curvyo").unwrap().bytes).unwrap();
    let values = s.active_cnc().unwrap().copy.values;
    let file = plan_time(&text, &grbl_settings(&values)).total.get();
    let shown = view(&s)["play"]["length"].as_f64().unwrap();
    eprintln!("two operations: view {shown} s, file {file} s");
    assert!(
        shown >= file - 1e-9 && shown <= file * 1.01,
        "{shown} {file}"
    );
}

#[test]
fn criterion_6_inner_holes_run_before_their_outline_in_the_file() {
    let mut s = cnc();
    let outer = rect(&mut s, 20.0, 20.0, 60.0, 60.0);
    let inner = rect(&mut s, 40.0, 40.0, 20.0, 20.0);
    assign(&mut s, "outside", &[outer]);
    assign(&mut s, "inside", &[inner]);
    let page = s.active_cnc().unwrap();
    let job = s.cnc_job(&page, super::job::CncBuild::Export);
    assert_eq!(job.job.reports.len(), 2);
    assert!(job.job.reports.iter().all(|r| r.loops == 1));
}

/// `0161` N5: Reset to tool clears a typed Feed and a typed Plunge in one step; one undo brings
/// both typed values back.
#[test]
fn reset_to_tool_is_one_step_for_feed_and_plunge() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let op = assign(&mut s, "outside", &[a]);
    assert_eq!(s.edit_operation_field(op, "feed_mm_min", "600"), Ok(true));
    assert_eq!(s.edit_operation_field(op, "plunge_mm_min", "200"), Ok(true));
    let numbers = |s: &Session| {
        let n = view(s)["operations"][0]["numbers"].clone();
        (n["feed_mm_min"].as_f64(), n["plunge_mm_min"].as_f64())
    };
    let typed = numbers(&s);
    let steps = s.undo_len();
    assert_eq!(s.edit_operation_field(op, "reset_to_tool", ""), Ok(true));
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(undo_name(&mut s), "Edit settings");
    assert_eq!(numbers(&s), (Some(800.0), Some(300.0)), "the tool's feeds");
    s.undo();
    assert_eq!(numbers(&s), typed, "one undo brings both back");
}

/// The Toolpath view's frames read a held job view (`held_view.rs`): held while nothing
/// changes, built anew after a document edit and after an edit of a library tool, which is the
/// session's, not the document's.
#[test]
fn criterion_32_b_the_held_job_view_follows_a_setting_and_a_library_tool_edit() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let op = assign(&mut s, "outside", &[a]);
    let tool = s.add_cnc_tool("flat", [7; 16]).unwrap();
    let held = |s: &Session| s.held_cnc_job(&s.active_cnc().unwrap());
    let fresh = |s: &Session| {
        let page = s.active_cnc().unwrap();
        s.cnc_job(&page, super::job::CncBuild::Cached)
            .job
            .moves
            .clone()
    };
    let before = held(&s);
    assert!(std::sync::Arc::ptr_eq(&before, &held(&s)), "held");
    assert_eq!(s.edit_cnc_setting(op, "tool", &tool), Ok(true));
    let set = held(&s);
    assert!(!std::sync::Arc::ptr_eq(&before, &set));
    assert_eq!(set.job.moves, fresh(&s));
    assert_eq!(s.edit_cnc_tool(&tool, "diameter_mm", "8"), Ok(true));
    let edited = held(&s);
    assert_ne!(edited.job.moves, set.job.moves);
    assert_eq!(edited.job.moves, fresh(&s));
}
