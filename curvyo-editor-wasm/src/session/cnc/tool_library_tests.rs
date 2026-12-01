//! Session tests of `specs/0161-cnc-output` slice 5: the tool library in `tools/`, built-ins,
//! rename, Duplicate, the Feeds table, the page's Material, the stored copies with Save to
//! library, and damaged records.

use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use serde_json::{Value, json};

use super::super::Session;

const CNC: &str = "curvyo.cnc";

fn cnc(peer: u64) -> Session {
    let mut s = Session::new(peer);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn tool(s: &Session, id: &str) -> Value {
    view(s)["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn rect(s: &mut Session, x: f64, y: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + 40.0, o.y + y + 30.0),
    ))
}

fn profile(s: &mut Session, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_cnc_profile("outside", true).unwrap();
    s.selection.set(&[]);
    id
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

/// The host's `tools/` after the session's writes, as the next session reads it.
fn host_files(s: &mut Session, files: &mut Vec<Value>) -> String {
    let writes: Value = serde_json::from_str(&s.take_cnc_tool_writes_json()).unwrap();
    for w in writes.as_array().unwrap() {
        let name = format!("{}.json", w["id"].as_str().unwrap());
        files.retain(|f| f["name"] != name.as_str());
        if w["op"] == "write" {
            files.push(json!({"name": name, "text": w["text"]}));
        }
    }
    Value::Array(files.clone()).to_string()
}

/// A tool "Upcut 6" with an MDF row cutting at 1,200 mm/min.
fn upcut(s: &mut Session) -> String {
    let id = s.add_cnc_tool("flat", [9; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&id, "diameter_mm", "6"), Ok(true));
    assert_eq!(s.rename_cnc_tool(&id, "Upcut 6"), Ok(true));
    let row = s.add_cnc_tool_feed(&id).unwrap();
    assert_eq!(s.edit_cnc_tool_feed(&id, row, "material", "MDF"), Ok(true));
    assert_eq!(
        s.edit_cnc_tool_feed(&id, row, "feed_mm_min", "1200"),
        Ok(true)
    );
    id
}

/// Criteria 61 and 67: the Tools tab lists the built-ins, then the own tools by name; a tool
/// added on one page is offered on another page and, through `tools/`, in the next session.
#[test]
fn c61_c67_a_library_tool_is_on_every_page_and_in_the_next_session() {
    let mut s = cnc(161_501);
    let names: Vec<String> = view(&s)["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "Flat 3.175 mm",
            "Ball 3.175 mm",
            "V 90° 12.7 mm",
            "Drill 3 mm"
        ]
    );
    assert_eq!(
        s.edit_cnc_tool("builtin-flat-3-175", "diameter_mm", "6"),
        Err(String::new())
    );
    let steps = s.undo_len();
    let zed = s.add_cnc_tool("flat", [3; 16]).unwrap();
    assert_eq!(
        (s.undo_len(), undo_name(&mut s)),
        (steps + 1, "Add tool".to_owned())
    );
    assert_eq!(s.rename_cnc_tool(&zed, "Zed"), Ok(true));
    let alpha = s.add_cnc_tool("ball", [4; 16]).unwrap();
    assert_eq!(s.rename_cnc_tool(&alpha, "alpha"), Ok(true));
    let order: Vec<Value> = view(&s)["tools"].as_array().unwrap()[4..]
        .iter()
        .map(|t| t["name"].clone())
        .collect();
    assert_eq!(order, [json!("alpha"), json!("Zed")], "own tools by name");
    assert_eq!(
        s.edit_cnc_tool(&zed, "rpm", "0"),
        Err("Spindle is 1 to 100,000 rpm.".to_owned())
    );
    assert_eq!(
        s.edit_cnc_tool(&zed, "rpm", "30000"),
        Ok(true),
        "machine-free bounds"
    );
    let a = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[a]);
    assert_eq!(s.edit_cnc_setting(op, "tool", &zed), Ok(true));
    assert!(
        checks(&s)
            .contains(&"warn: Zed runs at 30000 rpm, over the machine's 12000 rpm.".to_owned())
    );
    // Another CNC page of the same project offers it.
    s.add_page_of_kind(CNC, None).unwrap();
    assert_eq!(tool(&s, &zed)["section"], "own");
    // A new session reads `tools/`.
    let mut files = Vec::new();
    let listed = host_files(&mut s, &mut files);
    let mut next = cnc(161_502);
    next.load_cnc_tools_json(&listed);
    assert_eq!(tool(&next, &zed)["name"], "Zed");
}

/// Criteria 61 and 62: Duplicate makes "<name> copy"; a renamed tool keeps its name when its
/// diameter changes, one that was not renamed follows it.
#[test]
fn c61_c62_duplicate_and_rename() {
    let mut s = cnc(161_503);
    let copy = s.duplicate_cnc_tool("builtin-v90-12-7", [5; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Duplicate tool");
    assert_eq!(tool(&s, &copy)["name"], "V 90° 12.7 mm copy");
    let id = s.add_cnc_tool("flat", [6; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&id, "diameter_mm", "6"), Ok(true));
    assert_eq!(tool(&s, &id)["name"], "Flat 6 mm");
    assert_eq!(s.rename_cnc_tool(&id, "Upcut 6"), Ok(true));
    assert_eq!(undo_name(&mut s), "Rename tool");
    assert_eq!(s.rename_cnc_tool(&id, ""), Ok(false), "empty reverts");
    assert_eq!(
        s.rename_cnc_tool(&id, &"x".repeat(41)),
        Err("Name is 1 to 40 characters.".to_owned())
    );
    assert_eq!(s.edit_cnc_tool(&id, "diameter_mm", "6.35"), Ok(true));
    assert_eq!(tool(&s, &id)["name"], "Upcut 6");
    let _ = s.undo();
    let _ = s.undo();
    assert_eq!(
        tool(&s, &id)["name"],
        "Flat 6 mm",
        "undo restores the library record"
    );
}

/// Criteria 63, 64 and 66: the Feeds rows, the page's Material with the warn check, and a
/// typed feed kept as an override over the material's row.
#[test]
fn c63_c64_c66_feeds_rows_the_page_material_and_typed_feeds() {
    let mut s = cnc(161_504);
    let id = upcut(&mut s);
    assert_eq!(undo_name(&mut s), "Edit tool");
    assert_eq!(tool(&s, &id)["feeds"][0]["material"], "MDF");
    let a = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[a]);
    assert_eq!(s.edit_cnc_setting(op, "tool", &id), Ok(true));
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(
        picker["cncMaterial"],
        json!({"value": "Default", "names": ["MDF"]})
    );
    let feeds = |s: &Session| String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert!(feeds(&s).contains("F800") && !feeds(&s).contains("F1200"));
    assert!(s.set_cnc_material("MDF"));
    assert_eq!(undo_name(&mut s), "Use material");
    assert!(feeds(&s).contains("F1200") && !feeds(&s).contains("F800"));
    // A tool without an MDF row runs Default and warns, Export not blocked.
    let b = rect(&mut s, 100.0, 20.0);
    let other = profile(&mut s, &[b]);
    // A new Profile takes the built-in Flat, which has no MDF row.
    assert_eq!(
        view(&s)["operations"][1]["numbers"]["tool"],
        "builtin-flat-3-175"
    );
    assert!(
        checks(&s)
            .contains(&"warn: Flat 3.175 mm has no feeds for MDF; Default is used.".to_owned())
    );
    assert_eq!(s.edit_cnc_setting(other, "tool", &id), Ok(true));
    // A typed Feed stays over the material's row; Reset to tool gives the MDF feed.
    assert_eq!(s.edit_cnc_setting(op, "feed_mm_min", "900"), Ok(true));
    assert!(s.set_cnc_material("Default"));
    assert!(s.set_cnc_material("MDF"));
    let row = |s: &Session| {
        view(s)["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == serde_json::to_value(op).unwrap())
            .cloned()
            .unwrap()
    };
    assert_eq!(row(&s)["numbers"]["feed_mm_min"], 900.0);
    assert_eq!(
        row(&s)["numbers"]["toolFeed"],
        1200.0,
        "the line under the typed field"
    );
    assert_eq!(s.edit_cnc_setting(op, "reset_to_tool", ""), Ok(true));
    assert_eq!(row(&s)["numbers"]["feed_mm_min"], 1200.0);
    // A material row renames, refuses a bad number and goes with its trash.
    assert_eq!(
        s.edit_cnc_tool_feed(&id, 0, "rpm", "0"),
        Err("Spindle is 1 to 100,000 rpm.".to_owned())
    );
    assert!(s.remove_cnc_tool_feed(&id, 0));
    assert!(
        checks(&s)
            .iter()
            .any(|c| c.starts_with("warn: Upcut 6 has no feeds for MDF"))
    );
}

/// Criterion 65: a deleted library tool stays on its pages as the stored copy ("In this
/// project"), Save to library brings it back; `default` gets a fresh id and its operations move.
#[test]
fn c65_stored_copies_survive_a_delete_and_save_to_library() {
    let mut s = cnc(161_505);
    let id = upcut(&mut s);
    let a = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[a]);
    assert_eq!(s.edit_cnc_setting(op, "tool", &id), Ok(true));
    assert!(s.remove_cnc_tool(&id));
    assert_eq!(undo_name(&mut s), "Delete tool");
    let copy = tool(&s, &id);
    assert_eq!(
        (copy["section"].as_str(), copy["name"].as_str()),
        (Some("project"), Some("Upcut 6"))
    );
    assert!(
        s.cnc_export().is_some(),
        "the page keeps working with the copy"
    );
    assert_eq!(s.save_cnc_tool_to_library(&id, [7; 16]), Some(id.clone()));
    assert_eq!(undo_name(&mut s), "Save to library");
    assert_eq!(tool(&s, &id)["section"], "own");
    // A copy whose id is no record id (a slice 1 page's `default`) gets a fresh id.
    let page = s.active_cnc().unwrap();
    let register =
        curvyo_cnc_core::write_tools(&[curvyo_cnc_core::Tool::default_with_id("default")]);
    let b = rect(&mut s, 100.0, 20.0);
    let old = profile(&mut s, &[b]);
    assert_eq!(s.edit_cnc_setting(old, "tool", "default"), Ok(true));
    s.recording_unguarded(|this| {
        this.document
            .set_process_register(page.id, curvyo_cnc_core::TOOLS_FIELD, Some(&register), "t")
            .unwrap()
    });
    assert_eq!(tool(&s, "default")["section"], "project");
    let fresh = s.save_cnc_tool_to_library("default", [8; 16]).unwrap();
    assert_ne!(fresh, "default");
    let numbers = |s: &Session| {
        view(s)["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == serde_json::to_value(old).unwrap())
            .unwrap()["numbers"]["tool"]
            .clone()
    };
    assert_eq!(numbers(&s), fresh.as_str());
    let _ = s.undo();
    assert_eq!(numbers(&s), "default", "one step");
}

/// Criteria 67 and 69: a damaged record is listed once and offered nowhere; an operation that
/// names an unknown tool without a copy runs with the built-in Flat with the notice.
#[test]
fn c67_c69_damaged_records_and_unknown_tools() {
    let mut s = cnc(161_506);
    let id = "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b";
    let files = json!([{"name": format!("{id}.json"), "text": "{\"format_version\": 1, \"id\": \"x\", \"kind\": \"cnc\"}"}]);
    s.load_cnc_tools_json(&files.to_string());
    let row = tool(&s, id);
    assert_eq!(
        (row["section"].as_str(), row["name"].as_str()),
        (Some("damaged"), Some("Damaged tool"))
    );
    let a = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[a]);
    let picks = view(&s)["operations"][0]["tools"].clone();
    assert!(picks.as_array().unwrap().iter().all(|t| t["id"] != id));
    let mut options = s.active_cnc().unwrap().operations[0]
        .options
        .clone()
        .unwrap();
    options["tool"] = json!("6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f");
    let map = options.as_object().unwrap().clone();
    s.recording_unguarded(|this| this.document.write_operation_options(op, &map).unwrap());
    let v = view(&s);
    assert_eq!(v["operations"][0]["numbers"]["tool"], "builtin-flat-3-175");
    assert_eq!(
        v["notice"],
        "Some stored values could not be read and show their defaults."
    );
}

/// CN25 (criterion 70 (b)): a Material pick that changes only the feeds takes them into the held
/// moves, the same moves a fresh build makes; a row with another step-down builds its passes anew.
#[test]
fn c70_a_material_pick_refeeds_the_held_moves_as_a_fresh_build_makes_them() {
    let mut s = cnc(161_570);
    let id = upcut(&mut s);
    let a = rect(&mut s, 20.0, 20.0);
    let b = rect(&mut s, 100.0, 20.0);
    let op = profile(&mut s, &[a, b]);
    assert_eq!(s.edit_cnc_setting(op, "tool", &id), Ok(true));
    let moves = |s: &Session| {
        let page = s.active_cnc().unwrap();
        let held = s.cnc_job(&page, super::job::CncBuild::Cached).job;
        let fresh = s.cnc_job(&page, super::job::CncBuild::Export).job;
        assert_eq!(
            held.moves, fresh.moves,
            "the held moves are a fresh build's"
        );
        held.moves.clone()
    };
    let feeds = |m: &[curvyo_cnc_core::Move]| -> Vec<Option<f64>> {
        m.iter()
            .map(|m| m.feed.map(curvyo_cnc_core::FeedMmMin::get))
            .collect()
    };
    let before = moves(&s);
    assert!(feeds(&before).contains(&Some(800.0)));
    assert!(s.set_cnc_material("MDF"));
    let after = moves(&s);
    assert_eq!(after.len(), before.len());
    assert!(feeds(&after).contains(&Some(1200.0)) && !feeds(&after).contains(&Some(800.0)));
    assert_eq!(
        s.edit_cnc_tool_feed(&id, 0, "step_down_mm", "0.5"),
        Ok(true)
    );
    assert!(moves(&s).len() > after.len(), "more passes");
}

/// Criterion 70: a Material pick, a tool edit and an operation's number write no node, so the
/// drawing read is kept; an object write still reads the drawing anew.
#[test]
fn c70_register_writes_keep_the_drawing_read_and_an_object_write_does_not() {
    let mut s = cnc(161_571);
    let id = upcut(&mut s);
    let a = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[a]);
    assert_eq!(s.edit_cnc_setting(op, "tool", &id), Ok(true));
    let read = s.document_read();
    assert!(s.set_cnc_material("MDF"));
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    assert_eq!(s.edit_cnc_tool(&id, "diameter_mm", "4"), Ok(true));
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    // An operation's numbers are no node either (criterion 32 (c)).
    assert_eq!(s.edit_cnc_setting(op, "side", "inside"), Ok(true));
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    rect(&mut s, 100.0, 20.0);
    let after = s.document_read();
    assert!(!std::sync::Arc::ptr_eq(&read, &after));
    assert_eq!(after.leaves.len(), read.leaves.len() + 1);
}

/// Criterion 70: a tool delete whose pages first take a copy of the tool, and the undo and redo
/// of Tools-tab steps (Save to library moving an operation to a fresh id among them), write no
/// node, so the drawing read is kept; each later read is checked against a fresh one, nodes too.
#[test]
fn c70_a_tool_delete_and_undo_redo_keep_the_drawing_read() {
    let mut s = cnc(161_572);
    let id = upcut(&mut s);
    let a = rect(&mut s, 20.0, 20.0);
    let op = profile(&mut s, &[a]);
    // The operation takes the tool without a Tools-tab step: the page has no copy of it yet.
    assert_eq!(s.edit_cnc_setting(op, "tool", &id), Ok(true));
    let page = s.active_cnc().unwrap();
    assert!(!page.copies.iter().any(|t| t.id == id));
    let read = s.document_read();
    let version = s.document.version();
    assert!(s.remove_cnc_tool(&id));
    assert_ne!(s.document.version(), version, "the copy was written");
    assert!(s.active_cnc().unwrap().copies.iter().any(|t| t.id == id));
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    assert_eq!(undo_name(&mut s), "Delete tool");
    let _ = s.undo();
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    let _ = s.redo();
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    // Save to library of a copy that is no record moves the operation in the same step.
    let page = s.active_cnc().unwrap();
    let register =
        curvyo_cnc_core::write_tools(&[curvyo_cnc_core::Tool::default_with_id("default")]);
    assert_eq!(s.edit_cnc_setting(op, "tool", "default"), Ok(true));
    s.recording_unguarded(|this| {
        this.document
            .set_process_register(page.id, curvyo_cnc_core::TOOLS_FIELD, Some(&register), "t")
            .unwrap()
    });
    let read = s.document_read();
    let fresh = s.save_cnc_tool_to_library("default", [9; 16]).unwrap();
    assert_ne!(fresh, "default");
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    let _ = s.undo();
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    let _ = s.redo();
    assert!(std::sync::Arc::ptr_eq(&read, &s.document_read()));
    // An object step's undo still reads anew.
    rect(&mut s, 100.0, 20.0);
    let drawn = s.document_read();
    assert!(!std::sync::Arc::ptr_eq(&read, &drawn));
    let _ = s.undo();
    assert_eq!(s.document_read().leaves.len(), drawn.leaves.len() - 1);
}

/// Criterion 32 (c): the held job after edits (a move that changes the order, a move into another
/// item's loop, a Side change, a move by less than a micrometre) has a fresh build's moves, and
/// its time and move ends are a fresh plan's: held cuts are reused only where their moves are.
#[test]
fn c32_the_held_run_after_edits_is_a_fresh_build_and_plan() {
    let mut s = cnc(161_573);
    let items: Vec<NodeId> = (0..6)
        .map(|i| {
            rect(
                &mut s,
                10.0 + 50.0 * f64::from(i % 3),
                10.0 + 45.0 * f64::from(i / 3),
            )
        })
        .collect();
    let op = profile(&mut s, &items);
    let same = |s: &Session, what: &str| {
        let page = s.active_cnc().unwrap();
        let held = s.cnc_job(&page, super::job::CncBuild::Cached);
        let fresh = s.cnc_job(&page, super::job::CncBuild::Export).job;
        assert_eq!(held.job.moves, fresh.moves, "{what}: the moves");
        let plans = super::plan::HeldPlans::default();
        let (total, ends) = plans.time(&fresh, &super::job::grbl_settings(&page.copy.values));
        // A moved cut keeps its plan, planned from where it lay: equal within rounding.
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
        assert!(near(held.total.get(), total), "{what}: the time");
        assert_eq!(held.move_end.len(), ends.len(), "{what}: the move ends");
        assert!(
            held.move_end
                .iter()
                .zip(ends.iter())
                .all(|(&a, &b)| near(a, b)),
            "{what}: the move ends"
        );
    };
    same(&s, "first");
    let shift = |s: &mut Session, id: NodeId, dx: f64, dy: f64, what: &str| {
        let _ = s
            .document
            .translate_objects(&[id], curvyo_document_core::Vec2::new(dx, dy));
        same(s, what);
    };
    shift(
        &mut s,
        items[0],
        120.0,
        50.0,
        "a move that changes the order",
    );
    shift(&mut s, items[4], -45.0, -40.0, "a move into another item");
    shift(&mut s, items[2], 0.000_4, 0.0, "a move under a micrometre");
    assert_eq!(s.edit_cnc_setting(op, "side", "inside"), Ok(true));
    same(&s, "a Side change");
    shift(&mut s, items[5], 3.0, 2.0, "a move after the Side change");
}
