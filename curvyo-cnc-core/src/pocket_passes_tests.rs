use serde_json::json;

use super::*;
use crate::clearing::Clearing;

fn tools() -> Vec<Tool> {
    let mut ball = Tool::new_of(ToolKind::Ball, "ball6");
    ball.diameter = crate::units::ToolDiameter::new(6.0).unwrap();
    vec![
        Tool::default_with_id("flat"),
        ball,
        Tool::new_of(ToolKind::VBit, "v"),
    ]
}

fn pocket() -> OperationSettings {
    let t = tools();
    let mut s = OperationSettings::new(OpKind::Pocket, &t[0], 60.0);
    s.depth = Depth::new(10.0).unwrap();
    s
}

fn read(s: &OperationSettings) -> (OperationSettings, usize) {
    OperationSettings::read(OpKind::Pocket, &s.options(), &s.settings(), &tools(), 60.0)
}

#[test]
fn c151_c156_a_one_pass_pocket_writes_an_empty_list_and_reads_back() {
    let s = pocket();
    let options = s.options();
    assert_eq!(options["passes"], json!([]));
    assert_eq!(options["pass_name"], json!("Rough"));
    assert_eq!(options["pass_kind"], json!("clear"));
    assert_eq!(read(&s), (s.clone(), 0));
    // A file before slice 15 holds none of the three keys: one pass, no damage.
    let mut old = options.clone();
    for key in ["passes", "pass_name", "pass_kind"] {
        old.remove(key);
    }
    let (got, damaged) =
        OperationSettings::read(OpKind::Pocket, &old, &s.settings(), &tools(), 60.0);
    assert_eq!((got, damaged), (s, 0));
}

#[test]
fn c151_add_pass_copies_the_last_and_names_it_by_its_place() {
    let s = pocket().add_pass();
    assert_eq!(s.passes.len(), 1);
    assert_eq!(s.passes[0].name, "Floor");
    assert_eq!(s.passes[0].tool, "flat");
    let s = s.add_pass().add_pass();
    let names: Vec<String> = s.pass_list().into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Rough", "Floor", "Edge", "Pass 4"]);
}

#[test]
fn c156_every_key_of_a_pass_round_trips_and_an_edge_entry_has_no_depth() {
    let t = tools();
    let s = pocket().add_pass().add_pass();
    let s = s.edit_pass(1, "offset_mm", "-0.5", &t, 60.0).unwrap();
    let s = s.edit_pass(1, "clearing", "adaptive", &t, 60.0).unwrap();
    let s = s.edit_pass(1, "depth_mm", "8", &t, 60.0).unwrap();
    let s = s.edit_pass(1, "step_down_mm", "2", &t, 60.0).unwrap();
    let s = s.edit_pass(1, "feed_mm_min", "900", &t, 60.0).unwrap();
    let s = s.edit_pass(2, "kind", "edge", &t, 60.0).unwrap();
    // Switched to Edge, the pass takes the page's ball end mill.
    assert_eq!(s.passes[1].tool, "ball6");
    let entries = s.passes_value();
    assert!(entries[1].get("depth_mm").is_none());
    assert_eq!(entries[0]["depth_mm"], json!(8.0));
    assert_eq!(entries[0]["plunge_mm_min"], Value::Null);
    assert_eq!(entries[0]["clearing"], json!("adaptive"));
    assert_eq!(read(&s), (s.clone(), 0));
    assert_eq!(s.passes[1].edge_radius(&t), Some(3.0));
    let reset = s.edit_pass(1, "reset_to_tool", "", &t, 60.0).unwrap();
    assert_eq!(
        (reset.passes[0].step_down, reset.passes[0].feed),
        (None, None)
    );
    assert_eq!(s.pass_tools(), 2);
}

#[test]
fn c156_damaged_entries_read_their_defaults_and_a_stray_depth_is_ignored() {
    let s = pocket().add_pass();
    let mut options = s.options();
    options.insert(
        "passes".into(),
        json!([
            { "name": "", "tool": "gone", "kind": "spiral", "depth_mm": 99, "clearing": "x",
              "step_down_mm": "deep" },
            { "kind": "edge", "tool": "flat", "depth_mm": 4 },
        ]),
    );
    let (got, damaged) =
        OperationSettings::read(OpKind::Pocket, &options, &s.settings(), &tools(), 60.0);
    // name, tool, kind, clearing, step-down: five damaged; the depth reads as the operation's.
    assert_eq!(damaged, 5);
    assert_eq!(got.passes[0].name, "Floor");
    assert_eq!(got.passes[0].tool, "flat");
    assert_eq!(got.passes[0].depth.get(), 10.0);
    assert_eq!(got.passes[0].pocket.clearing, Clearing::Rings);
    // An Edge pass keeps a stored tool that is no ball end mill (criterion 158), never rewritten.
    assert_eq!(got.passes[1].kind, PassKind::Edge);
    assert_eq!(got.passes[1].tool, "flat");
    assert_eq!(got.passes[1].edge_radius(&tools()), None);
}

#[test]
fn c151_c158_pass_edits_keep_their_ranges_and_tool_kinds() {
    let t = tools();
    let s = pocket().add_pass();
    assert_eq!(
        s.edit_pass(1, "depth_mm", "11", &t, 60.0),
        Err("Depth is 0.1 to 10.0 mm.".to_owned())
    );
    // A Pocket takes no V-bit; an Edge pass only ball end mills.
    assert_eq!(s.edit_pass(1, "tool", "v", &t, 60.0), Err(String::new()));
    let edge = s.edit_pass(1, "kind", "edge", &t, 60.0).unwrap();
    assert_eq!(
        edge.edit_pass(1, "tool", "flat", &t, 60.0),
        Err(String::new())
    );
    assert_eq!(
        s.edit_pass(1, "name", &"x".repeat(41), &t, 60.0),
        Err("Name is 1 to 40 characters.".to_owned())
    );
    let renamed = s.edit_pass(0, "name", " Hog ", &t, 60.0).unwrap();
    assert_eq!(renamed.pass_name, "Hog");
    // Pass 1's Depth is the operation's: it takes the later passes down with it.
    let shallow = s.edit_pass(0, "depth_mm", "4", &t, 60.0).unwrap();
    assert_eq!(
        (shallow.depth.get(), shallow.passes[0].depth.get()),
        (4.0, 4.0)
    );
    assert_eq!(s.edit_pass(2, "name", "x", &t, 60.0), Err(String::new()));
}

#[test]
fn c151_delete_and_move_work_by_index() {
    let t = tools();
    let s = pocket().add_pass().add_pass();
    let s = s.edit_pass(2, "kind", "edge", &t, 60.0).unwrap();
    assert_eq!(pocket().delete_pass(0), None);
    let fewer = s.delete_pass(1).unwrap();
    let names: Vec<String> = fewer.pass_list().into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Rough", "Edge"]);
    let moved = s.move_pass(2, 0).unwrap();
    assert_eq!(moved.pass_name, "Edge");
    assert_eq!(moved.pass_kind, PassKind::Edge);
    assert_eq!(moved.tool, "ball6");
    assert_eq!(moved.passes[0].name, "Rough");
    assert_eq!(s.move_pass(0, 0), None);
    assert_eq!(s.move_pass(3, 0), None);
}

#[test]
fn c151_a_pocket_holds_at_most_sixteen_passes() {
    let mut s = pocket();
    for _ in 0..20 {
        s = s.add_pass();
    }
    assert_eq!(s.pass_list().len(), MAX_PASSES);
    assert_eq!(s.add_pass(), s, "Add pass at the cap changes nothing");
    // A file with more: the first 15 stored entries are read, the rest is one damaged value.
    let mut options = s.options();
    let entry = options["passes"][0].clone();
    let list = options["passes"].as_array_mut().unwrap();
    list.extend([entry.clone(), entry]);
    let (back, damaged) =
        OperationSettings::read(OpKind::Pocket, &options, &s.settings(), &tools(), 60.0);
    assert_eq!(back.pass_list().len(), MAX_PASSES);
    assert_eq!(damaged, 1);
    assert_eq!(read(&s).1, 0, "exactly sixteen is no damage");
}
