//! Session tests of `specs/0160-embroidery` slice 14 (criteria 158, 159, 164, `ux-notes.md` 27.1):
//! a text on an embroidery page sewn letter by letter, Max width shown while a Satin column holds
//! outline text, the too-wide warn check, and an edit of the text regenerating its stitches.

use curvyo_document_core::{ObjectSnapshot, Point};
use serde_json::Value;

use super::super::Session;
use super::super::keys::EscapeStep;
use super::super::text_tests::{click, load_wanted, session, type_text};
use super::super::{Tool, text_bar::TextSizeOutcome};

/// A session with the included fonts and an embroidery page, a text `string` in Source Sans 3
/// at `size` mm on the work-area centre, selected.
fn with_text(string: &str, size: f64) -> Session {
    let mut s = session();
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let c = s.active_embroidery().unwrap().centre();
    s.set_tool(Tool::Text);
    click(&mut s, Point::new(c.x - 30.0, c.y));
    type_text(&mut s, string);
    assert_eq!(s.escape(), EscapeStep::ClearedState);
    load_wanted(&mut s);
    assert!(matches!(s.set_text_size(size), TextSizeOutcome::Set));
    load_wanted(&mut s);
    assert_eq!(s.escape(), EscapeStep::LeftTool);
    assert_eq!(s.selection.ids().len(), 1);
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

#[test]
fn c158_a_text_item_is_sewn_letter_by_letter() {
    let mut s = with_text("Hi", 20.0);
    s.press_operation_kind("tatami_fill", false).unwrap();
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, super::job::PlanBuild::Export);
    // "H" one area, "i" two (stem and dot): three fill blocks, all of the one text item.
    assert!(job.plan.blocks.len() >= 3, "{}", job.plan.blocks.len());
    assert!(job.plan.blocks.iter().all(|b| b.item == 0));
    assert!(job.outline_text[0]);
    let text = s
        .objects()
        .iter()
        .find_map(|o| match o {
            ObjectSnapshot::Text(t) => Some(t.outline.as_ref().unwrap().glyph_outlines.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(text, vec![1, 2]);
}

#[test]
fn c159_max_width_shows_while_a_satin_column_holds_outline_text_and_a_wide_letter_warns() {
    let mut s = with_text("I", 60.0);
    let op = s.press_operation_kind("satin_column", false).unwrap();
    let v = view(&s);
    assert_eq!(v["operations"][0]["holdsOutlineText"], true);
    assert_eq!(v["operations"][0]["numbers"]["max_width_mm"], 8.0);
    assert_eq!(s.edit_embroidery_setting(op, "max_width_mm", "2"), Ok(true));
    let v = view(&s);
    let warn: Vec<&Value> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["text"] == "Satin column 1: letters wider than 2 mm are sewn at 2 mm.")
        .collect();
    assert_eq!(warn.len(), 1, "{}", v["checks"]);
    assert_eq!(warn[0]["severity"], "warn");
    assert_eq!(warn[0]["items"].as_array().unwrap().len(), 1);
    assert_eq!(v["exportAllowed"], true, "a state, never a block");
    assert_eq!(
        s.edit_embroidery_setting(op, "max_width_mm", "13"),
        Err("Max width is 1 to 12 mm.".to_owned())
    );
}

#[test]
fn c164_a_new_size_regenerates_the_texts_stitches() {
    let mut s = with_text("Hi", 20.0);
    s.press_operation_kind("satin_column", false).unwrap();
    let page = s.active_embroidery().unwrap();
    let before = s.embroidery_job(&page, super::job::PlanBuild::Cached).plan;
    let _ = s.stitch_regenerations_for_tests();
    assert!(matches!(s.set_text_size(30.0), TextSizeOutcome::Set));
    load_wanted(&mut s);
    let page = s.active_embroidery().unwrap();
    let after = s.embroidery_job(&page, super::job::PlanBuild::Cached).plan;
    assert!(s.stitch_regenerations_for_tests() > 0);
    assert_ne!(before.stitches, after.stitches);
    assert!(matches!(
        s.text_bar().font.as_str(),
        "Source Sans 3 Regular"
    ));
}
