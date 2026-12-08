//! Session tests of `specs/hhhm-cnc-materials` criteria 2 to 5, 11 to 16, 18, 20: the Materials
//! group's commands, the page's pick and stored copy, the numbers an operation runs with and their
//! Source and Reason lines, and the output group's lines.

use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use serde_json::{Value, json};

use super::super::Session;

const CNC: &str = "curvyo.cnc";

pub(super) fn cnc(peer: u64) -> Session {
    let mut s = Session::new(peer);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

pub(super) fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

pub(super) fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

pub(super) fn rect(s: &mut Session, x: f64, y: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + 40.0, o.y + y + 30.0),
    ))
}

pub(super) fn profile(s: &mut Session, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_cnc_profile("outside", true).unwrap();
    s.selection.set(&[]);
    id
}

pub(super) fn checks(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect()
}

pub(super) fn gcode(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

/// The material row `id` of the Materials group.
pub(super) fn material(s: &Session, id: &str) -> Value {
    view(s)["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The customer's mill as the page's machine: 2,000 to 24,000 rpm, `feed` mm/min on every axis.
pub(super) fn mill(s: &mut Session, feed: f64) {
    let mut profile = curvyo_cnc_core::GENERIC_GRBL_ROUTER.profile();
    profile.id = "6a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b".to_owned();
    profile.values.name = "Mill".to_owned();
    profile.values.spindle_min = curvyo_cnc_core::Rpm::new(2_000).unwrap();
    profile.values.spindle_max = curvyo_cnc_core::Rpm::new(24_000).unwrap();
    profile.values.max_rate = [curvyo_cnc_core::FeedMmMin::new(feed).unwrap(); 3];
    let id = profile.id.clone();
    s.manufacturing.cnc.put(profile);
    assert!(s.pick_cnc_profile(&id));
}

/// "MDF": an own material with the numbers of the MDF / HDF starter.
pub(super) fn mdf(s: &mut Session, random: u8) -> String {
    let id = s.add_cnc_material([random; 16]).unwrap();
    assert_eq!(s.rename_cnc_material(&id, "MDF"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "cutting", "250:500"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "fz", "0.05:0.6"), Ok(true));
    id
}

/// A Profile on a rectangle with the built-in Flat 3.175 mm; its row of the view.
pub(super) fn flat_profile(s: &mut Session) -> (NodeId, Value) {
    let a = rect(s, 20.0, 20.0);
    let op = profile(s, &[a]);
    let row = view(s)["operations"][0].clone();
    (op, row)
}

fn numbers(s: &Session) -> Value {
    view(s)["operations"][0]["numbers"].clone()
}

/// Criteria 11, 13, 15, 16, 18: a page on a material runs the numbers calculated for its cutter
/// on the customer's mill, shows their Source, the Reason and the real cutting speed, and the S
/// word and the feed are written; undo returns to the Default numbers.
#[test]
fn c11_c16_a_page_on_a_material_runs_its_calculated_numbers_with_their_source() {
    let mut s = cnc(900_001);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 1);
    let (_, row) = flat_profile(&mut s);
    assert_eq!(row["numbers"]["rpmLine"], "Default");
    assert!(gcode(&s).contains("F800") && gcode(&s).contains("S12000"));
    assert!(s.use_cnc_material("MDF", &id));
    assert_eq!(undo_name(&mut s), "Use material");
    let n = numbers(&s);
    assert_eq!(
        (
            &n["rpm"],
            &n["feed_mm_min"],
            &n["plunge_mm_min"],
            &n["stepDown_mm"]
        ),
        (
            &json!(24_000),
            &json!(2_943.0),
            &json!(1_177.0),
            &json!(1.588)
        )
    );
    assert_eq!(
        [&n["feedLine"], &n["plungeLine"], &n["rpmLine"]],
        ["Material"; 3]
    );
    assert_eq!(n["stepDownLine"], "Default · 50 % of diameter");
    assert_eq!(
        n["rpmReasons"],
        json!(["Spindle-limited: cutting speed 239 m/min, below the material's range."])
    );
    assert_eq!(n["cuts"], "Cuts at 239 m/min, 0.061 mm per tooth");
    assert_eq!(n["window"], "Window 0.050 to 0.095 mm for 3.175 mm");
    let g = gcode(&s);
    assert!(g.contains("F2943") && g.contains("S24000"), "{g}");
    let _ = s.undo();
    assert_eq!(numbers(&s)["feed_mm_min"], 800.0);
    assert!(gcode(&s).contains("F800"));
}

/// Criteria 11, 16: a typed feed stays over a material change and Reset returns to the source behind.
#[test]
fn c16_a_typed_number_stays_an_override_and_reset_is_labelled_by_its_source() {
    let mut s = cnc(900_002);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 2);
    let (op, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF", &id));
    assert_eq!(s.edit_cnc_setting(op, "feed_mm_min", "900"), Ok(true));
    let n = numbers(&s);
    assert_eq!(n["feed_mm_min"], 900.0);
    assert_eq!(n["feedLine"], "Typed · Material 2,943");
    assert_eq!(n["resetLabel"], "Reset to material");
    assert!(gcode(&s).contains("F900"));
    assert!(s.use_cnc_material("Default", ""));
    let n = numbers(&s);
    assert_eq!(
        n["feed_mm_min"], 900.0,
        "typed stays when the material changes"
    );
    assert_eq!(n["feedLine"], "Typed · Default 800");
    assert_eq!(n["resetLabel"], "Reset to tool");
    assert!(s.use_cnc_material("MDF", &id));
    assert_eq!(s.edit_cnc_setting(op, "reset_to_tool", ""), Ok(true));
    assert_eq!(numbers(&s)["feed_mm_min"], 2_943.0);
}

/// Criterion 16: the tool's own row of the page's material wins over the material.
#[test]
fn c16_the_tools_own_row_wins_over_the_material() {
    let mut s = cnc(900_003);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 3);
    let tool = s.add_cnc_tool("flat", [7; 16]).unwrap();
    let index = s.add_cnc_tool_feed(&tool).unwrap();
    assert_eq!(
        s.edit_cnc_tool_feed(&tool, index, "material", "MDF"),
        Ok(true)
    );
    assert_eq!(
        s.edit_cnc_tool_feed(&tool, index, "feed_mm_min", "1200"),
        Ok(true)
    );
    let (op, _) = flat_profile(&mut s);
    assert_eq!(s.edit_cnc_setting(op, "tool", &tool), Ok(true));
    assert!(s.use_cnc_material("MDF", &id));
    let n = numbers(&s);
    assert_eq!(
        (n["feed_mm_min"].clone(), n["feedLine"].clone()),
        (json!(1200.0), json!("Tool"))
    );
    assert!(n["cuts"].is_null(), "no calculation for the tool's own row");
    assert!(gcode(&s).contains("F1200"));
    assert!(s.remove_cnc_tool_feed(&tool, index));
    assert_eq!(numbers(&s)["feed_mm_min"], 2_943.0);
}

/// Criterion 16, `0161` criterion 64: a Material name no CNC material stands for gives Default
/// and the line of at most 70 characters.
#[test]
fn c16_a_tool_row_name_without_a_cnc_material_runs_default_and_says_so() {
    let mut s = cnc(900_004);
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("Birch", ""));
    assert_eq!(numbers(&s)["feed_mm_min"], 800.0);
    let lines = checks(&s);
    assert!(
        lines
            .iter()
            .any(|l| l == "Flat 3.175 mm has no feeds for Birch; Default is used."),
        "{lines:?}"
    );
    assert!(lines.iter().all(|l| l.chars().count() <= 70));
}

/// Criteria 13, 14: on the built-in router (500 mm/min) the calculated numbers are limited; the
/// row and the output group say so, Export stays open.
#[test]
fn c13_c14_a_machine_limit_is_named_on_the_row_and_in_the_output_group() {
    let mut s = cnc(900_005);
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF / HDF", "builtin-mdf"));
    let n = numbers(&s);
    // 12,000 rpm is the router's maximum: 312.5 m/min wants 31,330 rpm, it cuts at 120 m/min.
    assert_eq!(
        (n["rpm"].clone(), n["feed_mm_min"].clone()),
        (json!(12_000), json!(500.0))
    );
    assert_eq!(
        n["feedReasons"][0],
        "Feed-limited: machine allows 500 mm/min."
    );
    assert!(
        n["feedReasons"][1]
            .as_str()
            .unwrap()
            .starts_with("Feed per tooth 0.021 mm is under")
    );
    let lines = checks(&s);
    for line in [
        "Spindle-limited: cutting speed 120 m/min, below the material's range.",
        "Feed per tooth 0.021 mm is under the window: rubbing and burning risk.",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line} in {lines:?}");
    }
    assert!(
        !lines.iter().any(|l| l.starts_with("Feed-limited")),
        "a row line only"
    );
    assert_eq!(view(&s)["exportAllowed"], true);
}

/// Criteria 1, 11: editing the material changes every operation that follows it in the same
/// frame, one step "Edit material"; the range text names the range and writes nothing.
#[test]
fn c1_c11_editing_the_material_changes_its_operations_at_once_and_undoes() {
    let mut s = cnc(900_006);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 5);
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF", &id));
    assert_eq!(s.edit_cnc_material(&id, "fz_max", "0.06"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit material");
    assert_eq!(numbers(&s)["feed_mm_min"], 2_520.0);
    assert!(gcode(&s).contains("F2520"));
    let _ = s.undo();
    assert_eq!(numbers(&s)["feed_mm_min"], 2_943.0);
    assert_eq!(
        s.edit_cnc_material(&id, "cutting_min", "600"),
        Err("Cutting speed min is at most max (500 m/min).".to_owned())
    );
    assert_eq!(
        s.edit_cnc_material(&id, "fz", "0.0001:0.6"),
        Err("Feed per tooth is 0.001 to 2 mm.".to_owned())
    );
    assert_eq!(s.edit_cnc_material(&id, "note", "dry"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "depth", "1"), Err(String::new()));
}

/// Criterion 20: the page stores a copy; a material gone from the library keeps running as "Not in
/// your library" and Save to library puts it back; nothing is converted on read.
#[test]
fn c20_a_material_that_is_gone_leaves_the_stored_numbers_running() {
    let mut s = cnc(900_007);
    mill(&mut s, 50_000.0);
    let id = mdf(&mut s, 6);
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF", &id));
    assert!(s.remove_cnc_material(&id));
    assert_eq!(undo_name(&mut s), "Delete material");
    assert_eq!(numbers(&s)["feed_mm_min"], 2_943.0);
    let row = material(&s, &id);
    assert_eq!(
        (row["section"].clone(), row["line2"].clone()),
        (json!("project"), json!("Not in your library"))
    );
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(picker["cncMaterials"]["missing"]["id"], id.as_str());
    assert!(s.save_cnc_material_to_library(&id));
    assert_eq!(undo_name(&mut s), "Save to library");
    assert_eq!(material(&s, &id)["section"], "own");
    // A new session on the saved project, without the library, still runs the copy; its machine
    // is the page's copy of the mill.
    let bytes = s.pack_for_save().unwrap();
    let mut other = Session::open(900_008, &bytes).unwrap();
    let page = other
        .document
        .manufacturings()
        .into_iter()
        .find_map(|m| m.page)
        .unwrap();
    assert!(other.activate_page(&page.id));
    assert_eq!(
        view(&other)["operations"][0]["numbers"]["feed_mm_min"],
        2_943.0
    );
    assert_eq!(material(&other, &id)["section"], "project");
}

/// Criteria 3, 4: two own materials of one name are both listed and each can be picked.
#[test]
fn c4_the_pick_lists_every_material_with_its_id_and_two_of_one_name_both_pick() {
    let mut s = cnc(900_009);
    mill(&mut s, 50_000.0);
    let a = mdf(&mut s, 8);
    let b = s.duplicate_cnc_material(&a, [9; 16]).unwrap();
    assert_eq!(s.rename_cnc_material(&b, "MDF"), Ok(true));
    assert_eq!(s.edit_cnc_material(&b, "fz_max", "0.06"), Ok(true));
    let tool = s.add_cnc_tool("flat", [10; 16]).unwrap();
    let i = s.add_cnc_tool_feed(&tool).unwrap();
    assert_eq!(
        s.edit_cnc_tool_feed(&tool, i, "material", "Birch"),
        Ok(true)
    );
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    let options: Vec<&Value> = picker["cncMaterials"]["options"]
        .as_array()
        .unwrap()
        .iter()
        // The starters are listed first (`material_starter_tests`).
        .filter(|o| !o["key"].as_str().unwrap().starts_with("builtin-"))
        .collect();
    let keys: Vec<&str> = options.iter().map(|o| o["key"].as_str().unwrap()).collect();
    assert_eq!(keys.len(), 3, "{options:?}");
    assert!(
        keys.contains(&a.as_str()) && keys.contains(&b.as_str()) && keys.contains(&"name:Birch")
    );
    let (_, _) = flat_profile(&mut s);
    assert!(s.use_cnc_material("MDF", &b));
    assert_eq!(numbers(&s)["feed_mm_min"], 2_520.0);
    assert!(s.use_cnc_material("MDF", &a));
    assert_eq!(numbers(&s)["feed_mm_min"], 2_943.0);
    // A tool-row name carries no id and drops the copy.
    assert!(s.use_cnc_material("Birch", ""));
    assert_eq!(numbers(&s)["feed_mm_min"], 800.0);
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(picker["cncMaterial"]["value"], "Birch");
    assert_eq!(picker["cncMaterials"]["valueKey"], "name:Birch");
}

/// Criteria 3 to 5: add, rename, edit, the ranges line and the result line, Duplicate, armed
/// delete, each one step.
#[test]
fn c4_c5_the_materials_group_commands_and_the_result_line() {
    let mut s = cnc(900_010);
    mill(&mut s, 50_000.0);
    let id = s.add_cnc_material([11; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Add material");
    let row = material(&s, &id);
    assert_eq!(
        (
            row["name"].clone(),
            row["line2"].clone(),
            row["note"].clone()
        ),
        (
            json!("Material 1"),
            json!("300–500 m/min · 0.025–0.100 mm"),
            json!("")
        )
    );
    assert_eq!(
        s.rename_cnc_material(&id, " "),
        Err("Name is 1 to 40 characters.".to_owned())
    );
    assert_eq!(s.rename_cnc_material(&id, "MDF"), Ok(true));
    assert_eq!(undo_name(&mut s), "Rename material");
    assert_eq!(s.edit_cnc_material(&id, "cutting", "250:500"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "fz", "0.05:0.6"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "note", "dry"), Ok(true));
    let row = material(&s, &id);
    assert_eq!(row["line2"], "250–500 m/min · 0.050–0.600 mm");
    assert_eq!(
        row["result"],
        "= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm"
    );
    // The first operation's tool names the line.
    let big = s.add_cnc_tool("flat", [12; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&big, "diameter_mm", "6"), Ok(true));
    assert_eq!(s.edit_cnc_tool(&big, "flutes", "1"), Ok(true));
    let (op, _) = flat_profile(&mut s);
    assert_eq!(s.edit_cnc_setting(op, "tool", &big), Ok(true));
    assert_eq!(
        material(&s, &id)["result"],
        "= 16,579 rpm, 1,865 mm/min for Flat 6 mm"
    );
    let copy = s.duplicate_cnc_material(&id, [13; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Duplicate material");
    assert_eq!(material(&s, &copy)["name"], "MDF copy");
    assert!(s.remove_cnc_material(&copy));
    assert_eq!(material(&s, &copy), Value::Null);
    let _ = s.undo();
    assert_eq!(
        material(&s, &copy)["name"],
        "MDF copy",
        "undo brings a deleted material back"
    );
}

/// Criterion 2: the library loads from `materials/`, skips other families, lists damaged and
/// newer ones, and every write is a `materials/` write.
#[test]
fn c2_the_library_loads_from_materials_and_writes_there() {
    let mut s = cnc(900_011);
    let id = mdf(&mut s, 15);
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    let text = writes
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|w| w["op"] == "write" && w["id"] == id.as_str())
        .map(|w| w["text"].as_str().unwrap().to_owned())
        .unwrap();
    assert!(text.contains("\"kind\": \"cnc\"") && text.contains("\"format_version\": 8"));
    let newer = text
        .replace("\"format_version\": 8", "\"format_version\": 9")
        .replace(&id, "2a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    let damaged = text
        .replace("    250,\n    500\n", "    600,\n    500\n")
        .replace(&id, "3a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    let files = json!([
        {"name": format!("{id}.json"), "text": text},
        {"name": "2a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b.json", "text": newer},
        {"name": "3a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b.json", "text": damaged},
    ]);
    let mut next = cnc(900_012);
    next.load_materials_json(&files.to_string(), None);
    let rows: Vec<Value> = view(&next)["materials"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["section"] != "starter")
        .cloned()
        .collect();
    let sections: Vec<&str> = rows
        .iter()
        .map(|r| r["section"].as_str().unwrap())
        .collect();
    assert_eq!(sections, ["own", "newer", "damaged"]);
    assert_eq!(rows[0]["name"], "MDF");
    assert_eq!(rows[2]["line2"], "A minimum is above its maximum.");
    assert!(
        next.materials().load_notices().is_empty(),
        "{:?}",
        next.materials().load_notices()
    );
}
