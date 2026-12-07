//! Session pins of the Test grid block (`specs/0112-test-grid-and-materials`, revision
//! 2026-12-07, criteria 34, 37, 38, 39): the grid's fields are read and written with the Select
//! tool, as the Style tab's block does; a mixed selection offers none.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    Direction, Document, DocumentSize, NewOutputPage, Point, Timestamp, pack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_ui_core::FontBlock;
use serde_json::Value;

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

fn session() -> Session {
    let d = Document::new(1);
    let laser = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let mut s = Session::open(5, &pack(&d, "grid-block").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_clock(|| Timestamp::from_secs(1_762_948_800));
    assert!(s.activate_page(&laser.id));
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(fonts_dir().join("index.json")).unwrap())
            .unwrap();
    let faces = index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
            )
        })
        .collect();
    s.set_font_list(FontBlock::Included, faces, Vec::new());
    s.set_tool(Tool::TestGrid);
    let _ = s.test_grid_press(None);
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes));
    }
    s.set_tool(Tool::Select);
    s.load_materials(&[], None);
    s.wipe_history();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.test_grid_view_json()).unwrap()
}

fn place(s: &mut Session) {
    let o = s.active_page().origin;
    s.set_tool(Tool::TestGrid);
    s.test_grid_press(Some(Point::new(o.x + 10.0, o.y + 10.0)))
        .unwrap();
    s.set_tool(Tool::Select);
}

#[test]
fn c34_c38_a_selected_grid_has_its_view_with_the_select_tool_and_the_tool_alone_has_a_draft() {
    let mut s = session();
    s.set_tool(Tool::TestGrid);
    let draft = view(&s);
    assert!(
        draft["group"].is_null() && draft["id"].is_null(),
        "no block before a press"
    );
    s.set_tool(Tool::Select);
    assert!(view(&s).is_null(), "Select tool, nothing selected: no view");
    place(&mut s);
    assert_eq!(s.tool(), Tool::Select, "a place returns to Select");
    let v = view(&s);
    assert!(!v["group"].is_null());
    assert_eq!(v["id"].as_str().unwrap().len(), 5);
    assert_eq!(v["columns"]["count"], 5);
}

#[test]
fn c37_a_commit_with_the_select_tool_is_one_edit_test_grid_step_and_undo_restores_it() {
    let mut s = session();
    place(&mut s);
    let before = s.undo_len();
    assert_eq!(s.set_test_grid_field("columns_count", "6"), Ok(true));
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Edit test grid")
    );
    assert_eq!(view(&s)["columns"]["count"], 6);
    let _ = s.undo();
    assert_eq!(view(&s)["columns"]["count"], 5);
    let _ = s.redo();
    assert_eq!(view(&s)["columns"]["count"], 6);
}

#[test]
fn c39_a_grid_with_other_objects_selected_has_no_view() {
    let mut s = session();
    place(&mut s);
    let o = s.active_page().origin;
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 200.0, o.y + 200.0), false);
    s.pointer_up(Point::new(o.x + 240.0, o.y + 230.0), false, false);
    s.set_tool(Tool::Select);
    let _ = s.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    assert!(view(&s).is_null(), "{}", s.test_grid_view_json());
}
