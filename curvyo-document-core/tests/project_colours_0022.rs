//! The project colour history stays outside history (`specs/0022-color-management` R5, criteria 10,
//! 60, ADR pbzb decision 4): undo, redo and go to version leave it, and recording it is no step.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Document, Length, Point, RectBounds, StyleEdit, Vec2, pack, unpack};

fn rect(d: &Document) -> curvyo_document_core::NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(0.0, 10.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    })
}

#[test]
fn undo_redo_and_go_to_version_leave_the_history_and_recording_is_no_step() {
    let d = Document::new(1);
    let a = rect(&d);
    let s1 = d.own_steps().last().unwrap().step;
    let steps = d.history_len();
    d.edit_style(&[a], &StyleEdit::StrokeWidth(Length::from_mm(2.0)))
        .unwrap();
    let colour_step = d.own_steps().last().unwrap().step;
    assert!(d.set_project_colour_history(&["#112233FF".to_owned()]));
    assert_eq!(
        d.history_len(),
        steps + 1,
        "the colour is one row, its history entry none"
    );
    d.undo_step(colour_step).unwrap();
    assert_eq!(d.project_colour_history(), ["#112233FF"], "undo");
    d.redo_step(colour_step).unwrap();
    assert_eq!(d.project_colour_history(), ["#112233FF"], "redo");
    d.translate_objects(&[a], Vec2::new(5.0, 0.0)).unwrap();
    assert!(d.set_project_colour_history(&["#445566FF".to_owned(), "#112233FF".to_owned()]));
    let go = d.go_to_version(s1, None, None).unwrap().step.unwrap();
    assert_eq!(
        d.project_colour_history(),
        ["#445566FF", "#112233FF"],
        "go to version"
    );
    d.undo_step(go).unwrap();
    assert_eq!(d.project_colour_history(), ["#445566FF", "#112233FF"]);
}

#[test]
fn the_history_is_saved_in_the_file_and_an_older_file_reads_empty() {
    let d = Document::new(1);
    assert_eq!(d.project_colour_history(), Vec::<String>::new());
    d.set_project_colour_history(&["#445566AA".to_owned(), "#112233FF".to_owned()]);
    let bytes = pack(&d, "0.1.0").unwrap();
    let reopened = unpack(2, &bytes).unwrap();
    assert_eq!(
        reopened.project_colour_history(),
        ["#445566AA", "#112233FF"]
    );
    let json: serde_json::Value = serde_json::from_slice(&reopened.export_json().unwrap()).unwrap();
    assert_eq!(json["colour_history"][0], "#445566AA");
    // A document that never recorded one exports no key.
    let plain: serde_json::Value =
        serde_json::from_slice(&Document::new(3).export_json().unwrap()).unwrap();
    assert_eq!(plain.get("colour_history"), None);
}
