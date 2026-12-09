//! Session tests of `specs/0161-cnc-output` slices 12 to 14 (criteria 134, 136, 141, 147, 149;
//! UX 27.2, 28, 29): line 3 of a V-carve past its bit, a Pocket's Clearing and its fields, the
//! plunge points and the offset outline in the Operations view, the gone check.
#![allow(clippy::many_single_char_names)]

use curvyo_cnc_core::ItemLoops;
use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_313);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + h),
    ))
}

fn press(s: &mut Session, button: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_operation_kind(button, false).unwrap();
    s.selection.set(&[]);
    id
}

fn row(s: &Session, id: NodeId) -> Value {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == serde_json::to_value(id).unwrap())
        .cloned()
        .unwrap()
}

#[test]
fn c134_line_3_says_deeper_than_the_bit_while_the_switch_lets_it() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 100.0, 10.0);
    let carve = press(&mut s, "v_carve", &[a]);
    assert_eq!(s.edit_cnc_setting(carve, "go_deeper", "on"), Ok(true));
    assert_eq!(s.edit_cnc_setting(carve, "max_depth_mm", "20"), Ok(true));
    let line = row(&s, carve)["line3"].as_str().unwrap().to_owned();
    assert!(line.ends_with(", max 20 mm, deeper than the bit"), "{line}");
}

#[test]
fn c136_n58_the_clearing_pick_keeps_the_hidden_fields_and_line_3_follows() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let pocket = press(&mut s, "pocket", &[a]);
    assert_eq!(
        row(&s, pocket)["line3"],
        "Ø 3.175 mm, 3 mm deep, 3 levels, 40 %"
    );
    assert_eq!(
        s.edit_cnc_setting(pocket, "spacing_percent", "70"),
        Ok(true)
    );
    assert_eq!(s.edit_cnc_setting(pocket, "clearing", "adaptive"), Ok(true));
    assert_eq!(
        row(&s, pocket)["line3"],
        "Ø 3.175 mm, 3 mm deep, Adaptive 15 %"
    );
    assert_eq!(s.edit_cnc_setting(pocket, "clearing", "plunge"), Ok(true));
    let r = row(&s, pocket);
    assert_eq!(r["numbers"]["spacing_percent"], 70.0, "kept while hidden");
    assert_eq!(r["line3"], "Ø 3.175 mm, 3 mm deep, Plunge 70 %, finish");
    assert_eq!(
        s.edit_cnc_setting(pocket, "clearing", "spiral"),
        Err(String::new())
    );
}

#[test]
fn c141_plunge_points_are_rings_of_the_tool_and_the_output_line_counts_the_holes() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let pocket = press(&mut s, "pocket", &[a]);
    assert_eq!(s.edit_cnc_setting(pocket, "clearing", "plunge"), Ok(true));
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    let ItemLoops::Cleared(c) = &checked.ops[0][0].effect.loops else {
        panic!("cleared")
    };
    assert!(!c.holes.is_empty() && !c.paths.is_empty());
    let notes = view(&s)["notes"].clone();
    let line = notes[0].as_str().unwrap();
    assert!(
        line.starts_with(&format!(
            "Pocket 1: Plunge, {} holes, finish engagement at most ",
            c.holes.len()
        )),
        "{line}"
    );
}

#[test]
fn c147_c149_an_offset_draws_its_outline_and_a_vanished_item_warns() {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 30.0);
    let pocket = press(&mut s, "pocket", &[a]);
    assert_eq!(
        s.edit_cnc_setting(pocket, "offset_mm", "\u{2212}1"),
        Ok(true)
    );
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    assert_eq!(checked.ops[0][0].effect.offset_outline.len(), 1);
    assert_eq!(
        row(&s, pocket)["line3"],
        "Ø 3.175 mm, 3 mm deep, 3 levels, 40 %, offset \u{2212}1 mm"
    );
    assert_eq!(s.edit_cnc_setting(pocket, "offset_mm", "-20"), Ok(true));
    let checks = view(&s)["checks"].clone();
    let gone: Vec<&Value> = checks
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["text"] == "Pocket 1: 1 item is gone at this offset.")
        .collect();
    assert_eq!(gone.len(), 1, "{checks}");
    assert_eq!(gone[0]["severity"], "warn");
    assert_eq!(
        s.edit_cnc_setting(pocket, "offset_mm", "51"),
        Err("Offset is \u{2212}50 to 50 mm.".to_owned())
    );
}

#[test]
fn cn20_an_edit_of_a_field_its_clearing_never_reads_keeps_the_cut() {
    use curvyo_cnc_core::{OpKind, OperationSettings, Tool, ToolKind};
    let tools = [Tool::new_of(ToolKind::Flat, "t1")];
    let pocket = OperationSettings::new(OpKind::Pocket, &tools[0], 50.0);
    let edit =
        |s: &OperationSettings, field: &str, text: &str| s.edit(field, text, &tools, 50.0).unwrap();
    let plan = |s: &OperationSettings| super::cut_plan::cut_plan(s, &tools[0]);
    let adaptive = edit(&pocket, "clearing", "adaptive");
    for (field, text) in [
        ("step_over_pct", "60"),
        ("spacing_percent", "70"),
        ("pattern", "staggered"),
        ("finish", "off"),
    ] {
        assert_eq!(
            plan(&edit(&adaptive, field, text)),
            plan(&adaptive),
            "{field}"
        );
    }
    assert_ne!(
        plan(&edit(&adaptive, "engagement_percent", "20")),
        plan(&adaptive)
    );
    let plunge = edit(&pocket, "clearing", "plunge");
    assert_eq!(
        plan(&edit(&plunge, "engagement_percent", "20")),
        plan(&plunge)
    );
    assert_ne!(plan(&edit(&plunge, "spacing_percent", "70")), plan(&plunge));
}
