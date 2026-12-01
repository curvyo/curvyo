//! Session tests of `specs/0159-cutting-plotter` slice 5: the plotter Materials tab, the
//! material pick with its overrides and lines, the Design Space label, the Test cut tool, its
//! bar, marks and Save as material, and the cutter records beside the other families'.

use curvyo_cutter_core::{CRICUT_MAKER_3, GENERIC_HPGL_CUTTER};
use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;
use super::PlotterPage;

const PLOTTER: &str = "curvyo.cutter";

fn page(profile: &str) -> Session {
    let mut s = Session::new(159_501);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(profile) || profile == CRICUT_MAKER_3.id);
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.plotter_view_json()).unwrap()
}

fn tab(s: &Session) -> Value {
    serde_json::from_str(&s.cutter_materials_view_json()).unwrap()
}

fn row<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn square(s: &mut Session, left: f64) -> NodeId {
    let at = s.active_plotter().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(at.x + left, at.y + 150.0),
        Point::new(at.x + left + 40.0, at.y + 190.0),
    ))
}

fn assign(s: &mut Session, kind: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_plotter_kind(kind, true).unwrap();
    s.selection.set(&[]);
    id
}

/// "Vinyl" with a Drag knife set of 40 %, 20 mm/s, 1 pass.
fn vinyl(s: &mut Session) -> String {
    let id = s.add_cutter_material("Vinyl", "0.08", [1; 16]).unwrap();
    assert!(s.add_cutter_set(&id, "drag_knife"));
    // The machine's default Pressure is already 40 %.
    assert!(
        s.edit_cutter_material(&id, "drag_knife.pressure", "40")
            .is_ok()
    );
    assert_eq!(
        s.edit_cutter_material(&id, "drag_knife.speed", "20"),
        Ok(true)
    );
    id
}

/// Criteria 56 and 57: the tab lists the page machine's materials; New material, a set, the
/// ranges, Design Space's body; each edit one step.
#[test]
fn c56_c57_the_tab_holds_the_machines_materials_with_sets() {
    let mut s = page(GENERIC_HPGL_CUTTER.id);
    assert_eq!(tab(&s)["nextName"], "Material 1");
    assert_eq!(
        s.add_cutter_material("Vinyl", "12", [1; 16]),
        Err("Thickness is 0.01 to 10.00 mm.".to_owned())
    );
    let id = vinyl(&mut s);
    assert_eq!(undo_name(&mut s), "Edit material");
    let t = tab(&s);
    assert_eq!(t["hpgl"], true);
    assert_eq!(t["rows"][0]["name"], "Vinyl");
    assert_eq!(t["rows"][0]["line2"], "1 set · 0 tests");
    assert_eq!(t["rows"][0]["thickness"], "0.08");
    assert_eq!(t["rows"][0]["sets"][0]["pressure"], 40);
    let free: Vec<&str> = t["rows"][0]["freeTools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["label"].as_str().unwrap())
        .collect();
    assert_eq!(free, ["Scoring tool", "Pen"]);
    assert_eq!(
        s.edit_cutter_material(&id, "drag_knife.speed", "900"),
        Err("Speed is 1 to 800 mm/s.".to_owned())
    );
    assert!(!s.add_cutter_set(&id, "drag_knife"), "one set per tool");
    s.undo();
    assert_eq!(tab(&s)["rows"][0]["sets"][0]["speed"], 200, "undone");
    // A material of another machine is not listed (`0028` criterion 23).
    assert!(s.pick_plotter_profile(CRICUT_MAKER_3.id));
    let t = tab(&s);
    assert_eq!(t["rows"].as_array().unwrap().len(), 0);
    assert_eq!(t["hpgl"], false);
    let ds = s.add_cutter_material("Cardstock", "", [2; 16]).unwrap();
    assert_eq!(
        s.edit_cutter_material(&ds, "design_space_setting", &"x".repeat(61)),
        Err("Design Space setting is at most 60 characters.".to_owned())
    );
    assert_eq!(
        s.edit_cutter_material(&ds, "design_space_setting", "Medium Cardstock - 80 lb"),
        Ok(true)
    );
    assert_eq!(tab(&s)["rows"][0]["line2"], "Medium Cardstock - 80 lb");
}

/// Criteria 58 and 59: a Cut linked to "Vinyl" writes its set; a set edit follows in the same
/// frame; a typed Passes stays as an override; no set reads "No <tool> set in <material>".
#[test]
fn c58_c59_a_linked_cut_runs_with_the_set_of_its_tool() {
    let mut s = page(GENERIC_HPGL_CUTTER.id);
    let id = vinyl(&mut s);
    let a = square(&mut s, 20.0);
    let b = square(&mut s, 80.0);
    let cut = assign(&mut s, "cut", &[a]);
    let draw = assign(&mut s, "draw", &[b]);
    let steps = s.undo_len();
    assert!(s.use_cutter_material(&[cut, draw], &id));
    assert_eq!(s.undo_len(), steps + 1, "one step for both rows");
    assert_eq!(undo_name(&mut s), "Use material");
    let force = |p: u64| {
        GENERIC_HPGL_CUTTER
            .profile()
            .values
            .force
            .force_of(curvyo_cutter_core::PressurePct::new(p).unwrap())
    };
    let hpgl = s.plotter_export().unwrap().text;
    assert!(hpgl.contains("VS2;"), "20 mm/s");
    assert!(hpgl.contains(&format!("FS{};", force(40))));
    let v = view(&s);
    assert_eq!(row(&v, "Cut 1")["numbers"]["pressure"], 40);
    assert_eq!(row(&v, "Cut 1")["numbers"]["material"]["value"], "Vinyl");
    assert_eq!(row(&v, "Draw 1")["line3"], "No Pen set in Vinyl");
    assert_eq!(row(&v, "Draw 1")["unfolds"], true);
    assert_eq!(
        s.edit_cutter_material(&id, "drag_knife.pressure", "50"),
        Ok(true)
    );
    let hpgl = s.plotter_export().unwrap().text;
    assert!(
        hpgl.contains(&format!("FS{};", force(50))),
        "the set edit follows"
    );
    assert_eq!(s.edit_plotter_setting(cut, "passes", "2"), Ok(true));
    let v = view(&s);
    assert_eq!(row(&v, "Cut 1")["numbers"]["passes"], 2);
    assert_eq!(
        row(&v, "Cut 1")["numbers"]["material"]["overrides"][0],
        "passes"
    );
    assert_eq!(
        row(&v, "Cut 1")["numbers"]["material"]["currentId"],
        id.as_str()
    );
    assert_eq!(
        s.edit_cutter_material(&id, "drag_knife.passes", "3"),
        Ok(true)
    );
    assert_eq!(
        row(&view(&s), "Cut 1")["numbers"]["passes"],
        2,
        "the override stays"
    );
    // A pick clears the overrides; own numbers drop the link.
    assert!(s.use_cutter_material(&[cut], &id));
    assert_eq!(row(&view(&s), "Cut 1")["numbers"]["passes"], 3);
    assert!(s.use_cutter_material(&[cut], ""));
    assert_eq!(
        row(&view(&s), "Cut 1")["numbers"]["material"]["value"],
        "Own numbers"
    );
    // A deleted material keeps the numbers last seen.
    assert!(s.use_cutter_material(&[cut], &id));
    // L5: the values last seen follow a set edit, so the stored state is the latest set.
    assert!(
        s.edit_cutter_material(&id, "drag_knife.pressure", "60")
            .is_ok()
    );
    assert!(s.delete_cutter_material(&id));
    let v = view(&s);
    assert_eq!(row(&v, "Cut 1")["numbers"]["material"]["missing"], true);
    assert_eq!(row(&v, "Cut 1")["numbers"]["pressure"], 60);
}

/// Criterion 60: on a Design Space page the pick shows, line 3 names the setting and the group
/// label gains it; an unlinked operation keeps its label.
#[test]
fn c60_design_space_rows_and_labels_name_the_setting() {
    let mut s = page(CRICUT_MAKER_3.id);
    let id = s.add_cutter_material("Cardstock", "", [3; 16]).unwrap();
    assert_eq!(
        s.edit_cutter_material(&id, "design_space_setting", "Medium Cardstock - 80 lb"),
        Ok(true)
    );
    let a = square(&mut s, 20.0);
    let b = square(&mut s, 80.0);
    let cut = assign(&mut s, "cut", &[a]);
    assert!(s.use_cutter_material(&[cut], &id));
    assign(&mut s, "draw", &[b]);
    let v = view(&s);
    assert_eq!(
        row(&v, "Cut 1")["line3"],
        "Set in Design Space: Medium Cardstock - 80 lb"
    );
    assert_eq!(
        row(&v, "Draw 1")["unfolds"],
        true,
        "every row unfolds for the pick"
    );
    assert_eq!(s.edit_plotter_setting(cut, "blade", "rotary"), Ok(true));
    assert_eq!(
        row(&view(&s), "Cut 1")["line3"],
        "Rotary blade · Set in Design Space: Medium Cardstock - 80 lb"
    );
    let svg = s.plotter_export().unwrap().text;
    assert!(svg.contains("inkscape:label=\"Cut 1 - Rotary blade - Medium Cardstock - 80 lb\""));
    assert!(svg.contains("inkscape:label=\"Draw 1\""));
}

/// Criteria 61 and 62: the Test cut tool places five cells at the press, one step; the bar's
/// fields rebuild them; marks; Save as material writes the Drag knife set and the test.
#[test]
fn c61_c62_the_test_cut_tool_places_cells_and_saves_the_best() {
    let mut s = page(CRICUT_MAKER_3.id);
    assert!(!s.test_cut_tool_available(), "Design Space has its own");
    assert!(s.pick_plotter_profile(GENERIC_HPGL_CUTTER.id));
    assert!(s.test_cut_tool_available());
    let at = s.active_plotter().unwrap().page.origin;
    let steps = s.undo_len();
    let op = s
        .test_grid_press(Some(Point::new(at.x + 10.0, at.y + 10.0)))
        .unwrap();
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s), "Add test cut");
    let v = view(&s);
    let r = row(&v, "Test cut 1");
    assert_eq!(r["line2"], "Test cut · 5 cells");
    assert_eq!(r["line3"], "20 to 60 %, 200 mm/s, 1 ×");
    let bar: Value = serde_json::from_str(&s.test_cut_view_json()).unwrap();
    assert_eq!(bar["pressures"], serde_json::json!([20, 30, 40, 50, 60]));
    assert_eq!(s.selection.ids().len(), 10, "the cells are selected");
    let force = |p: u64| {
        format!(
            "FS{};",
            GENERIC_HPGL_CUTTER
                .profile()
                .values
                .force
                .force_of(curvyo_cutter_core::PressurePct::new(p).unwrap())
        )
    };
    let hpgl = s.plotter_export().unwrap().text;
    let forces: Vec<&str> = hpgl.lines().filter(|l| l.starts_with("FS")).collect();
    assert_eq!(
        forces,
        [20, 30, 40, 50, 60]
            .map(force)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        s.edit_test_cut(op, "cells", "11"),
        Err("Cells is 1 to 10.".to_owned())
    );
    assert_eq!(s.edit_test_cut(op, "cells", "3"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit test cut");
    let bar: Value = serde_json::from_str(&s.test_cut_view_json()).unwrap();
    assert_eq!(bar["pressures"], serde_json::json!([20, 40, 60]));
    assert_eq!(s.selection.ids().len(), 6);
    assert!(s.mark_test_cut(op, "best", 1));
    let bar: Value = serde_json::from_str(&s.test_cut_view_json()).unwrap();
    assert_eq!(bar["bestLine"], "Best: 40 %, 200 mm/s, 1 ×");
    let id = s
        .save_test_cut_as_material(op, "Vinyl", "", "", [4; 16])
        .unwrap();
    assert_eq!(undo_name(&mut s), "Save as material");
    let t = tab(&s);
    assert_eq!(t["rows"][0]["sets"][0]["tool"], "drag_knife");
    assert_eq!(t["rows"][0]["sets"][0]["pressure"], 40);
    let test_id = bar["testId"].as_str().unwrap();
    assert_eq!(t["rows"][0]["sets"][0]["source"], format!("Test {test_id}"));
    assert_eq!(t["rows"][0]["line2"], "1 set · 1 test");
    assert!(s.mark_test_cut(op, "best", 2));
    assert_eq!(
        s.save_test_cut_as_material(op, "", "", &id, [5; 16]),
        Ok(id)
    );
    assert_eq!(tab(&s)["rows"][0]["sets"][0]["pressure"], 60, "Replace");
}

/// Criterion 63 and `adrs.md` L1: cutter, laser and fabric records share `materials/`; each
/// reader skips the others silently, and the cutter material syncs as a material item.
#[test]
fn c63_records_load_beside_the_other_families() {
    let mut s = page(GENERIC_HPGL_CUTTER.id);
    let id = vinyl(&mut s);
    let text = s.manufacturing.plotter.materials.text(&id).unwrap();
    let fabric = include_str!(
        "../../../../curvyo-embroidery-core/tests/fixtures/fabrics/own_every_field.json"
    );
    let fabric_id = "3f2a9c1e-7b4d-4e8a-9c0b-5d6e7f8a9b0c";
    let damaged = text.replace("\"pressure_pct\": 40", "\"pressure_pct\": 400");
    let damaged_id = "9a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b";
    let damaged = damaged.replace(&id, damaged_id);
    s.load_materials(
        &[
            (format!("{id}.json"), text.clone()),
            (format!("{fabric_id}.json"), fabric.to_owned()),
            (format!("{damaged_id}.json"), damaged),
        ],
        None,
    );
    assert!(
        s.materials().listed().is_empty(),
        "the laser library skips both"
    );
    assert_eq!(s.materials().load_notices(), [] as [String; 0]);
    let fabrics: Value = serde_json::from_str(&s.fabrics_view_json()).unwrap();
    assert_eq!(
        fabrics["rows"].as_array().unwrap().len(),
        7,
        "one own fabric"
    );
    let t = tab(&s);
    assert_eq!(t["rows"][0]["name"], "Vinyl");
    assert_eq!(t["rows"][1]["name"], "Damaged material");
    assert_eq!(t["rows"][1]["line2"], "Pressure is 1 to 100 %.");
    let items = s.library_items();
    assert!(items.iter().any(|(_, i, t)| *i == id && *t == text));
}

/// Criterion 61 on the real paths: the tool's pointer press in the Test grid slot, then the
/// Toolpath view with a play position draws the cells.
#[test]
fn c61_the_tool_press_and_the_toolpath_view_draw_the_cells() {
    let mut s = page(GENERIC_HPGL_CUTTER.id);
    let at = s.active_plotter().unwrap().page.origin;
    s.set_tool(super::super::Tool::TestGrid);
    let press = Point::new(at.x + 30.0, at.y + 30.0);
    s.pointer_down(press, false);
    s.pointer_up(press, false, false);
    assert_eq!(s.tool, super::super::Tool::Select);
    assert_eq!(row(&view(&s), "Test cut 1")["line2"], "Test cut · 5 cells");
    let page_id = s.active_plotter().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&page_id));
    s.set_play_position(0.5);
    let list = s.frame_draw_list();
    assert_ne!(list.triangles.len(), 0);
    let v = view(&s);
    assert_eq!(v["exportAllowed"], true);
}

/// UX 21.3, 21.4: a test cut's cells draw in the Cut look in the Operations view, and the Best
/// and Second best cells of the selected test cut show in the pick overlay.
#[test]
fn c61_c62_the_cells_draw_as_cuts_and_their_picks_show_on_the_canvas() {
    let mut s = page(GENERIC_HPGL_CUTTER.id);
    let at = s.active_plotter().unwrap().page.origin;
    let op = s
        .test_grid_press(Some(Point::new(at.x + 10.0, at.y + 10.0)))
        .unwrap();
    let page = s.active_plotter().unwrap();
    let checked = s.plotter_effects(&page, None).unwrap();
    let cut = page.operations.iter().position(|o| o.id == op).unwrap();
    assert_eq!(
        checked.ops[cut].len(),
        10,
        "each cell's square and triangle run"
    );
    assert_eq!(
        PlotterPage::look_kind_of(&page.operations[cut]),
        Some(curvyo_cutter_core::OpKind::Cut)
    );
    assert!(s.pick_marks().is_empty(), "nothing marked yet");
    assert!(s.mark_test_cut(op, "best", 2));
    assert!(s.mark_test_cut(op, "second", 4));
    let marks = s.pick_marks();
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[0].kinds, vec!["best"]);
    assert_eq!(marks[1].kinds, vec!["second_best"]);
    let scale = s.view().scale();
    assert!(
        (marks[0].width - 10.0 * scale).abs() < 1e-6,
        "the cell's square"
    );
    assert!(
        (marks[1].x - marks[0].x - 28.0 * scale).abs() < 1e-6,
        "two cells further"
    );
    s.selection.set(&[]);
    assert!(s.pick_marks().is_empty(), "only on a selected test cut");
}
