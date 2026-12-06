//! Ctrl+C, Ctrl+V and Ctrl+D of objects on the session (`specs/0175-editing-basics` criteria 2,
//! 3, 4, 6, 7, 8, 10, 12, 13, 14): the snapshot, the place, undo, the empty cases, the last copy
//! and the image rule of Frage 558 B.

#![allow(clippy::unwrap_used, clippy::too_many_lines, missing_docs)]

use curvyo_document_core::{
    Affine, Document, Length, NewImage, NodeId, ObjectSnapshot, Point, RectBounds, pack, unpack,
};
use curvyo_editor_wasm::{KeyHint, KeyInput, KeyOutcome, Session, SharedClipboard, Tool};

const TOL: f64 = 0.001;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn rect(d: &Document, x: f64, y: f64) -> NodeId {
    let id = d.create_rect(RectBounds {
        origin: pt(x, y),
        width: Length::from_mm(30.0),
        height: Length::from_mm(30.0),
    });
    d.edit_style(
        &[id],
        &curvyo_document_core::StyleEdit::FillColor(curvyo_document_core::Color {
            r: 255,
            g: 0,
            b: 0,
        }),
    )
    .unwrap();
    id
}

fn open(d: &Document) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    s
}

fn doc_of(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

fn chord(s: &mut Session, key: &str, shift: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key,
        ctrl: true,
        shift,
        ..KeyInput::default()
    })
}

fn plain(s: &mut Session, key: &str, shift: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key,
        shift,
        ..KeyInput::default()
    })
}

fn select_all(s: &mut Session) {
    chord(s, "a", false);
}

fn steps(s: &mut Session) -> usize {
    s.history_len()
}

/// Whether the newest History row is called `name`.
fn last_step_is(s: &mut Session, name: &str) -> bool {
    let rows: serde_json::Value = serde_json::from_str(&s.history_rows_json(0, 1)).unwrap();
    rows.to_string().contains(&format!("\"{name}\""))
        || rows.to_string().contains(&format!("{name}\""))
}

/// The left edge of every rectangle, sorted.
fn lefts(d: &Document) -> Vec<f64> {
    let mut v: Vec<f64> = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.object(id))
        .map(|o| curvyo_ui_core::object_outline_bounds(&o).0.x)
        .collect();
    v.sort_by(f64::total_cmp);
    v
}

fn notice(s: &mut Session) -> serde_json::Value {
    let text = s.take_clipboard_notice();
    if text.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_str(&text).unwrap()
    }
}

/// Criterion 2: copy a rectangle, move the original 20 mm, paste: the copy is at the old place.
#[test]
fn a_copy_is_a_snapshot_and_pastes_at_the_old_place_selected_in_one_step() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    s.set_copy_marker("curvyo-copy:0123456789abcdef");
    let before = steps(&mut s);
    assert_eq!(chord(&mut s, "c", false), KeyOutcome::CopiedMarker);
    assert_eq!(steps(&mut s), before, "a copy writes no step");
    assert_eq!(s.clipboard_marker(), "curvyo-copy:0123456789abcdef");
    plain(&mut s, "ArrowRight", true);
    plain(&mut s, "ArrowRight", true);
    assert!(
        (lefts(&doc_of(&s))[0] - 40.0).abs() < TOL,
        "the original moved 20 mm"
    );
    assert_eq!(chord(&mut s, "v", false), KeyOutcome::PasteArmed);
    assert!(s.paste_held());
    let d = doc_of(&s);
    let lefts = lefts(&d);
    assert_eq!(lefts.len(), 2);
    assert!(
        (lefts[0] - 20.0).abs() < TOL,
        "the copy lies at the old place: {lefts:?}"
    );
    assert!(
        last_step_is(&mut s, "Paste"),
        "{}",
        s.history_rows_json(0, 2)
    );
    assert_eq!(s.selected_object_count(), 1, "the copy is selected");
}

/// Criterion 10: Ctrl+Z removes the copies in one step and restores the selection; the clipboard
/// is not an undo step: copy twice, undo a paste, paste again pastes the second copy.
#[test]
fn undo_removes_a_paste_in_one_step_and_the_clipboard_survives_it() {
    let d = Document::new(1);
    let a = rect(&d, 20.0, 20.0);
    rect(&d, 100.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    let _ = a;
    s.set_copy_marker("curvyo-copy:1111111111111111");
    chord(&mut s, "c", false);
    s.set_copy_marker("curvyo-copy:2222222222222222");
    chord(&mut s, "c", false);
    assert_eq!(s.clipboard_marker(), "curvyo-copy:2222222222222222");
    chord(&mut s, "v", false);
    assert!(s.paste_held());
    assert_eq!(doc_of(&s).object_ids().len(), 4);
    if chord(&mut s, "z", false) == KeyOutcome::UndoBusy {
        let _ = s.undo();
    }
    assert_eq!(
        doc_of(&s).object_ids().len(),
        2,
        "one step removed both copies"
    );
    assert_eq!(
        s.selected_object_count(),
        2,
        "the earlier selection is back"
    );
    chord(&mut s, "v", false);
    assert!(s.paste_held(), "the clipboard was not undone");
    assert_eq!(doc_of(&s).object_ids().len(), 4);
    if chord(&mut s, "Z", true) == KeyOutcome::RedoBusy {
        let _ = s.redo();
    }
    assert_eq!(
        doc_of(&s).object_ids().len(),
        4,
        "redo of nothing keeps the paste"
    );
}

/// Criterion 8: nothing selected shows the hint for Ctrl+C and Ctrl+D and leaves a held copy alone.
#[test]
fn nothing_selected_is_a_hint_and_keeps_the_held_copy() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    chord(&mut s, "c", false);
    let marker = s.clipboard_marker();
    s.key_down(KeyInput {
        key: "Escape",
        ..KeyInput::default()
    });
    assert_eq!(s.selected_object_count(), 0);
    let n = steps(&mut s);
    assert_eq!(
        chord(&mut s, "c", false),
        KeyOutcome::Hint(KeyHint::NothingSelected)
    );
    assert_eq!(
        chord(&mut s, "d", false),
        KeyOutcome::Hint(KeyHint::NothingSelected)
    );
    assert_eq!(steps(&mut s), n);
    assert_eq!(s.clipboard_marker(), marker);
}

/// Criterion 4: Ctrl+D duplicates in place, one step, the copies selected, the clipboard untouched.
#[test]
fn ctrl_d_duplicates_in_place_and_leaves_the_clipboard_alone() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    assert_eq!(s.clipboard_marker(), "");
    assert_eq!(chord(&mut s, "d", false), KeyOutcome::Duplicated);
    assert!(
        last_step_is(&mut s, "Duplicate"),
        "{}",
        s.history_rows_json(0, 2)
    );
    assert_eq!(doc_of(&s).object_ids().len(), 2);
    assert_eq!(
        s.clipboard_marker(),
        "",
        "no marker, nothing in the clipboard"
    );
    assert_eq!(s.selected_object_count(), 1);
}

/// Criterion 6: a paste on page B lies at the same offset from B's corner as the source had from A's.
#[test]
fn a_paste_on_another_page_keeps_the_offset_from_the_page_corner() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    chord(&mut s, "c", false);
    let first = s.active_page();
    s.add_page();
    let second = s.active_page();
    assert_ne!(first.id, second.id);
    chord(&mut s, "v", false);
    assert!(s.paste_held());
    let d = doc_of(&s);
    let lefts = lefts(&d);
    let want = 20.0 + (second.origin.x - first.origin.x);
    assert!(
        lefts.iter().any(|x| (x - want).abs() < TOL),
        "{lefts:?} has {want}"
    );
}

/// Criterion 7: the clipboard is the window's: a second session on the same handle pastes the
/// copy of the first (images and fonts travel with it); a session on another handle has none.
#[test]
fn the_copy_survives_into_another_document_of_the_same_window() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let shared = SharedClipboard::new();
    let mut first = open(&d);
    first.use_clipboard(shared.clone());
    select_all(&mut first);
    chord(&mut first, "c", false);
    let mut other = Session::new(5);
    other.resize_viewport(1600.0, 1000.0);
    other.use_clipboard(shared);
    chord(&mut other, "v", false);
    assert!(other.paste_held());
    assert_eq!(doc_of(&other).object_ids().len(), 1);
    assert!(
        (lefts(&doc_of(&other))[0] - 20.0).abs() < 1.0,
        "same place on the page"
    );
    let mut alone = Session::new(6);
    assert!(!alone.paste_held(), "another window shares nothing");
}

/// Criterion 13: the marker decides which source a paste takes; plain text elsewhere gives
/// nothing; a forgotten copy (rejected marker write) is never pasted.
#[test]
fn the_marker_picks_the_source_and_forgetting_it_pastes_nothing() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    s.set_copy_marker("curvyo-copy:abcdefabcdefabcd");
    chord(&mut s, "c", false);
    assert_eq!(s.paste_source("curvyo-copy:abcdefabcdefabcd", 2), "held");
    assert_eq!(
        s.paste_source("", 2),
        "picture",
        "a picture copied later wins"
    );
    assert_eq!(s.paste_source("some text", 0), "nothing");
    s.clipboard_forget("curvyo-copy:other");
    assert_eq!(
        s.clipboard_marker(),
        "curvyo-copy:abcdefabcdefabcd",
        "a later copy is kept"
    );
    s.clipboard_forget("curvyo-copy:abcdefabcdefabcd");
    assert_eq!(s.paste_source("curvyo-copy:abcdefabcdefabcd", 0), "nothing");
    assert!(!s.paste_held());
}

fn image(d: &Document, x: f64) -> NodeId {
    let png = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-image-core/tests/fixtures/images/png_rgba_8.png"),
    )
    .unwrap();
    d.add_images(&[NewImage {
        bytes: png.into(),
        placement: Affine::new(40.0, 0.0, 0.0, 40.0, x, 20.0),
        name: "x".into(),
    }])
    .unwrap()[0]
}

/// Criterion 14 (Frage 558 B): images alone are the `0087` picture copy and empty the in-app
/// clipboard; a rectangle plus an image is one object copy of both, pasted in place.
#[test]
fn images_alone_are_the_picture_copy_and_mixed_selections_are_object_copies() {
    // A rectangle copy first, then an image alone: the in-app clipboard is emptied.
    let d = Document::new(1);
    let r = rect(&d, 150.0, 20.0);
    let i = image(&d, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    assert_eq!(
        chord(&mut s, "c", false),
        KeyOutcome::CopiedMarker,
        "mixed: object copy"
    );
    chord(&mut s, "v", false);
    assert!(s.paste_held());
    let pasted = doc_of(&s);
    assert_eq!(pasted.object_ids().len(), 4, "both pasted");
    let images = pasted
        .object_ids()
        .into_iter()
        .filter(|&id| matches!(pasted.object(id), Some(ObjectSnapshot::Image(_))))
        .count();
    assert_eq!(images, 2, "the image pastes as an image object in place");
    let lefts = lefts(&pasted);
    assert!(
        (lefts[0] - 20.0).abs() < TOL && (lefts[1] - 20.0).abs() < TOL,
        "{lefts:?}"
    );
    // Now only an image: the picture copy, no marker, the held copy gone.
    let _ = (r, i);
    let only = Document::new(1);
    image(&only, 20.0);
    let mut s = open(&only);
    s.set_copy_marker("curvyo-copy:3333333333333333");
    let shared = SharedClipboard::new();
    s.use_clipboard(shared.clone());
    select_all(&mut s);
    // A rectangle copy made earlier in the same window.
    let mut earlier = open(&d);
    earlier.use_clipboard(shared);
    select_all(&mut earlier);
    earlier.set_copy_marker("curvyo-copy:4444444444444444");
    chord(&mut earlier, "c", false);
    assert_eq!(s.clipboard_marker(), "curvyo-copy:4444444444444444");
    assert_eq!(s.selected_object_count(), 1);
    assert_eq!(chord(&mut s, "c", false), KeyOutcome::CopiedImage);
    assert_eq!(s.clipboard_marker(), "", "the in-app clipboard is emptied");
    assert!(
        !s.paste_held(),
        "Ctrl+V then imports the picture, not the rectangle"
    );
    // Ctrl+D of an image is Duplicate, in place.
    assert_eq!(chord(&mut s, "d", false), KeyOutcome::Duplicated);
    assert_eq!(doc_of(&s).object_ids().len(), 2);
}

/// Criterion 12: an unfinished Pen path allows Copy and says "Finish the path" for the others.
#[test]
fn an_open_pen_path_refuses_paste_and_duplicate() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0);
    let mut s = open(&d);
    select_all(&mut s);
    chord(&mut s, "c", false);
    s.set_tool(Tool::Pen);
    for p in [pt(300.0, 300.0), pt(360.0, 300.0)] {
        s.pointer_hover(p, false, false);
        s.pointer_down(p, false);
        s.pointer_up(p, false, false);
    }
    assert_eq!(chord(&mut s, "c", false), KeyOutcome::CopiedMarker);
    assert_eq!(
        chord(&mut s, "v", false),
        KeyOutcome::Hint(KeyHint::FinishPenFirst)
    );
    assert_eq!(
        chord(&mut s, "d", false),
        KeyOutcome::Hint(KeyHint::FinishPenFirst)
    );
    let _ = notice(&mut s);
}
