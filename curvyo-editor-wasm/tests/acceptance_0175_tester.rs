//! Independent tester acceptance tests for `specs/0175-editing-basics/` slices 1 and 2 (criteria
//! 2 to 14 and 15 to 21): copy, paste and duplicate per object kind, across pages and documents,
//! the key rules, the empty and locked cases, the picture rules of Frage 558 B and the ghost
//! preference. Written from the specification and the public `Session` API before the
//! implementation was read.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]
#![allow(
    unused_variables,
    unused_must_use,
    clippy::many_single_char_names,
    clippy::fn_params_excessive_bools,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
#![allow(clippy::float_cmp, clippy::doc_markdown, clippy::similar_names)]

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use curvyo_document_core::{
    Affine, AnchorId, Color, Document, FontKind, Length, NewAnchor, NewImage, NodeId,
    ObjectSnapshot, Point, RectBounds, StyleEdit, TextSnapshot, Timestamp, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{
    EscapeStep, KeyHint, KeyInput, KeyOutcome, Session, SharedClipboard, Tool,
};
use curvyo_ui_core::{FontBlock, TextInput};
use serde_json::Value;

const TOL: f64 = 0.001;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn fill(d: &Document, id: NodeId, r: u8) {
    d.edit_style(&[id], &StyleEdit::FillEnabled(true)).unwrap();
    d.edit_style(&[id], &StyleEdit::FillColor(Color { r, g: 10, b: 20 }))
        .unwrap();
}

fn rect(d: &Document, x: f64, y: f64, r: u8) -> NodeId {
    let id = d.create_rect(RectBounds {
        origin: pt(x, y),
        width: Length::from_mm(30.0),
        height: Length::from_mm(30.0),
    });
    fill(d, id, r);
    id
}

fn triangle(d: &Document, x: f64, first: u64) -> NodeId {
    let id = d.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, first), pt(x, 20.0)),
            NewAnchor::corner(AnchorId::new(1, first + 1), pt(x + 40.0, 20.0)),
            NewAnchor::corner(AnchorId::new(1, first + 2), pt(x + 20.0, 60.0)),
        ],
        true,
    );
    fill(d, id, 77);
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

fn key(s: &mut Session, k: &str, ctrl: bool, shift: bool, alt: bool, repeat: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key: k,
        ctrl,
        shift,
        alt,
        repeat,
        ..KeyInput::default()
    })
}

fn chord(s: &mut Session, k: &str) -> KeyOutcome {
    // These criteria describe the place with no pointer over the canvas; with one, Ctrl+V and
    // Ctrl+D centre on it (addendum 2026-12-08, `clipboard_keys_tests.rs`).
    s.pointer_leave();
    key(s, k, true, false, false, false)
}

fn select_all(s: &mut Session) {
    chord(s, "a");
}

fn notice_text(s: &mut Session) -> String {
    let t = s.take_clipboard_notice();
    if t.is_empty() {
        return String::new();
    }
    let v: Value = serde_json::from_str(&t).unwrap();
    v["text"].as_str().unwrap_or_default().to_owned()
}

fn leaf_box(d: &Document, id: NodeId) -> (Point, Point) {
    let leaves = if d.is_group(id) {
        d.leaves_of(id)
    } else {
        vec![id]
    };
    let (mut lo, mut hi) = (
        pt(f64::INFINITY, f64::INFINITY),
        pt(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for leaf in leaves {
        let (a, b) = curvyo_ui_core::object_outline_bounds(&d.object(leaf).unwrap());
        lo = pt(lo.x.min(a.x), lo.y.min(a.y));
        hi = pt(hi.x.max(b.x), hi.y.max(b.y));
    }
    (lo, hi)
}

fn same_box(a: (Point, Point), b: (Point, Point), shift: Vec2) -> bool {
    (a.0.x + shift.x - b.0.x).abs() < TOL
        && (a.0.y + shift.y - b.0.y).abs() < TOL
        && (a.1.x + shift.x - b.1.x).abs() < TOL
        && (a.1.y + shift.y - b.1.y).abs() < TOL
}

fn ids(d: &Document) -> HashSet<NodeId> {
    d.object_ids().into_iter().collect()
}

fn anchor_ids(d: &Document) -> HashSet<AnchorId> {
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .flat_map(|p| p.all_anchors().map(|a| a.id).collect::<Vec<_>>())
        .collect()
}

fn origin_of(d: &Document, id: NodeId) -> Option<NodeId> {
    d.clone_links().get(&id).map(|&(o, _)| o)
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

fn click_at(s: &mut Session, at: Point, shift: bool) {
    s.pointer_hover(at, shift, false);
    s.pointer_down(at, shift);
    s.pointer_up(at, shift, false);
}

/// Clicks the first point and shift-clicks the others.
fn pick(s: &mut Session, at: &[Point]) {
    for (i, p) in at.iter().enumerate() {
        click_at(s, *p, i > 0);
    }
    assert!(s.selected_object_count() >= at.len(), "picked {at:?}");
}

fn copy_paste(s: &mut Session) -> bool {
    assert_eq!(chord(s, "c"), KeyOutcome::CopiedMarker);
    assert_eq!(chord(s, "v"), KeyOutcome::PasteArmed);
    s.paste_held()
}

// ---- criteria 2, 3, 4, 5: every kind pastes in place with new ids, one step -------------------

#[test]
fn acceptance_0175_tester_each_kind_pastes_in_place_with_new_ids_and_style_in_one_step() {
    let d = Document::new(1);
    let tri = triangle(&d, 20.0, 1);
    let r = rect(&d, 100.0, 20.0, 200);
    let a = rect(&d, 150.0, 20.0, 1);
    let b = rect(&d, 190.0, 20.0, 2);
    let group = d.group_objects(&[a, b]).unwrap();
    let content = rect(&d, 250.0, 20.0, 3);
    let clip = d.create_rect(RectBounds {
        origin: pt(260.0, 30.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
    fill(&d, clip, 4);
    let cg = d.set_clip(&[content, clip]).unwrap();
    let img = image(&d, 300.0);
    let originals = [tri, r, group, cg, img];
    let want: Vec<_> = originals.iter().map(|&o| leaf_box(&d, o)).collect();
    let mut s = open(&d);
    select_all(&mut s);
    let before = doc_of(&s);
    let (old_ids, old_anchors) = (ids(&before), anchor_ids(&before));
    let steps = s.undo_len();
    assert!(copy_paste(&mut s));
    assert_eq!(s.undo_len(), steps + 1, "copy no step, paste one step");
    let after = doc_of(&s);
    let new: Vec<NodeId> = after
        .object_ids()
        .into_iter()
        .filter(|i| !old_ids.contains(i))
        .collect();
    assert!(new.len() >= 7, "7 leaves pasted: {}", new.len());
    assert!(
        anchor_ids(&after).difference(&old_anchors).count() > 0,
        "new anchor ids"
    );
    // Every old object is untouched and every copy lies where a source lies.
    for id in &new {
        assert!(!old_ids.contains(id));
        let bx = leaf_box(&after, *id);
        assert!(
            want.iter().any(|w| same_box(*w, bx, Vec2::new(0.0, 0.0)))
                || after.is_group(*id)
                || want
                    .iter()
                    .any(|w| bx.0.x >= w.0.x - TOL && bx.1.x <= w.1.x + TOL),
            "copy {id:?} {bx:?} not at a source place"
        );
    }
    // Fill colours of the copies are the sources' (style preserved).
    let fills = |d: &Document| -> Vec<String> {
        let mut v: Vec<String> = d
            .object_ids()
            .into_iter()
            .filter_map(|id| match d.object(id)? {
                ObjectSnapshot::Path(p) => Some(format!("{:?}", p.style.fill)),
                ObjectSnapshot::Primitive(p) => Some(format!("{:?}", p.style.fill)),
                _ => None,
            })
            .collect();
        v.sort();
        v
    };
    let f = fills(&after);
    let f_before = fills(&before);
    assert_eq!(f.len(), f_before.len() * 2, "every filled leaf doubled");
    for x in &f_before {
        assert_eq!(
            f.iter().filter(|y| *y == x).count(),
            2 * f_before.iter().filter(|y| *y == x).count(),
            "style of {x} kept"
        );
    }
    // Neither a clone nor a library import.
    for id in &new {
        assert!(origin_of(&after, *id).is_none(), "a paste is not a clone");
    }
    // The clip group stays a clip group in the copy.
    let clip_groups = after
        .object_ids()
        .into_iter()
        .filter_map(|id| after.parent_group(id))
        .filter(|&g| after.is_clip_group(g))
        .collect::<HashSet<_>>();
    assert_eq!(clip_groups.len(), 2, "original and copied clip group");
    // Images: asset shared, a second image object.
    let images = after
        .object_ids()
        .into_iter()
        .filter(|&id| matches!(after.object(id), Some(ObjectSnapshot::Image(_))))
        .count();
    assert_eq!(images, 2);
    // Undo: one step removes every copy.
    s.undo();
    assert_eq!(ids(&doc_of(&s)), old_ids);
    s.redo();
    assert_eq!(doc_of(&s).object_ids().len(), after.object_ids().len());
}

#[test]
fn acceptance_0175_tester_stacking_order_is_kept_and_copies_land_on_top() {
    let d = Document::new(1);
    let a = rect(&d, 20.0, 20.0, 1);
    let _b = rect(&d, 60.0, 20.0, 2);
    let c = rect(&d, 100.0, 20.0, 3);
    let mut s = open(&d);
    // Select a and c only (not b).
    pick(&mut s, &[pt(35.0, 35.0), pt(115.0, 35.0)]);
    assert!(copy_paste(&mut s));
    let after = doc_of(&s);
    let order: Vec<f64> = after
        .object_ids()
        .into_iter()
        .map(|id| leaf_box(&after, id).0.x)
        .collect();
    assert_eq!(order.len(), 5);
    assert!(
        (order[3] - 20.0).abs() < TOL && (order[4] - 100.0).abs() < TOL,
        "the copies sit on top, a below c: {order:?}"
    );
    assert_eq!(s.selected_object_count(), 2, "the copies are selected");
}

// ---- criterion 4: Duplicate ---------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_duplicate_is_one_step_selects_copies_and_undo_restores_the_selection() {
    let d = Document::new(1);
    let a = rect(&d, 20.0, 20.0, 1);
    let b = rect(&d, 70.0, 20.0, 2);
    let _c = rect(&d, 120.0, 20.0, 3);
    let mut s = open(&d);
    pick(&mut s, &[pt(35.0, 35.0), pt(85.0, 35.0)]);
    let steps = s.undo_len();
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    assert_eq!(s.undo_len(), steps + 1);
    let after = doc_of(&s);
    assert_eq!(after.object_ids().len(), 5);
    let order: Vec<f64> = after
        .object_ids()
        .into_iter()
        .map(|id| leaf_box(&after, id).0.x)
        .collect();
    // Each copy directly above its original.
    assert_eq!(order.len(), 5);
    let pos = |x: f64| order.iter().position(|v| (v - x).abs() < TOL).unwrap();
    assert_eq!(
        pos(20.0) + 1,
        order.iter().rposition(|v| (v - 20.0).abs() < TOL).unwrap()
    );
    assert_eq!(s.selected_object_count(), 2);
    assert_eq!(s.clipboard_marker(), "", "the clipboard is untouched");
    s.undo();
    assert_eq!(doc_of(&s).object_ids().len(), 3);
    assert_eq!(
        s.selected_object_count(),
        2,
        "the earlier selection is back"
    );
    s.redo();
    assert_eq!(
        s.selected_object_count(),
        2,
        "redo brings the copies back selected"
    );
    assert_eq!(doc_of(&s).object_ids().len(), 5);
}

#[test]
fn acceptance_0175_tester_duplicate_of_a_generator_object_stays_editable() {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 900.0);
    s.set_tool(Tool::Generators);
    s.set_generator_kind("curvyo.generators/gear");
    assert!(s.place_generated(120.0, 80.0));
    assert_eq!(s.tool(), Tool::Select);
    let before = doc_of(&s).object_ids().len();
    let want = {
        let d = doc_of(&s);
        d.object_ids()
            .into_iter()
            .map(|id| leaf_box(&d, id))
            .collect::<Vec<_>>()
    };
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    let d = doc_of(&s);
    assert_eq!(d.object_ids().len(), before * 2);
    let panel: Value = serde_json::from_str(&s.generated_panel_json()).unwrap();
    assert_eq!(panel["label"], "Gear", "the copy still edits as a gear");
    assert_eq!(panel["known"], true);
    for id in d.object_ids() {
        let bx = leaf_box(&d, id);
        assert!(want.iter().any(|w| same_box(*w, bx, Vec2::new(0.0, 0.0))));
    }
    // Copy and paste of the generated object.
    assert!(copy_paste(&mut s));
    let panel: Value = serde_json::from_str(&s.generated_panel_json()).unwrap();
    assert_eq!(panel["label"], "Gear");
    assert_eq!(doc_of(&s).object_ids().len(), before * 3);
}

// ---- criterion 5: clones ---------------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_clone_stays_a_clone_while_its_original_exists_else_becomes_a_path() {
    let d = Document::new(1);
    let original = triangle(&d, 20.0, 1);
    let clone = d.linked_clone(&[original], &[]).unwrap()[0];
    d.translate_objects(&[clone], Vec2::new(100.0, 0.0))
        .unwrap();
    let mut s = open(&d);
    pick(&mut s, &[pt(140.0, 35.0)]);
    assert!(copy_paste(&mut s));
    let after = doc_of(&s);
    let copy = after
        .object_ids()
        .into_iter()
        .find(|i| *i != original && *i != clone)
        .unwrap();
    assert_eq!(
        origin_of(&after, copy),
        Some(original),
        "still a clone of the same original"
    );
    assert!(same_box(
        leaf_box(&after, clone),
        leaf_box(&after, copy),
        Vec2::new(0.0, 0.0)
    ));

    // Another document: the clone becomes an ordinary path.
    let shared = SharedClipboard::new();
    let mut first = open(&d);
    first.use_clipboard(shared.clone());
    pick(&mut first, &[pt(140.0, 35.0)]);
    chord(&mut first, "c");
    let mut other = Session::new(5);
    other.resize_viewport(1600.0, 1000.0);
    other.use_clipboard(shared);
    chord(&mut other, "v");
    assert!(other.paste_held());
    let od = doc_of(&other);
    assert_eq!(od.object_ids().len(), 1);
    assert!(od.clone_links().is_empty());
    assert!(od.path(od.object_ids()[0]).is_some(), "an ordinary path");

    // Original deleted after the copy: the pasted clone becomes a path.
    let d2 = Document::new(1);
    let o2 = triangle(&d2, 20.0, 1);
    let c2 = d2.linked_clone(&[o2], &[]).unwrap()[0];
    d2.translate_objects(&[c2], Vec2::new(100.0, 0.0)).unwrap();
    let mut s2 = open(&d2);
    pick(&mut s2, &[pt(140.0, 35.0)]);
    chord(&mut s2, "c");
    pick(&mut s2, &[pt(40.0, 35.0)]);
    s2.delete_selected();
    assert!(doc_of(&s2).object(o2).is_none(), "the original is gone");
    s2.key_down(KeyInput {
        key: "Escape",
        ..KeyInput::default()
    });
    chord(&mut s2, "v");
    assert!(s2.paste_held());
    let d3 = doc_of(&s2);
    assert!(
        d3.clone_links().is_empty(),
        "the pasted copy of a clone whose original is gone is an ordinary path"
    );
}

// ---- criterion 6: pages --------------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_paste_on_another_page_keeps_the_offset_even_outside_the_page() {
    let d = Document::new(1);
    let r = rect(&d, -500.0, -300.0, 9);
    let mut s = open(&d);
    pick(&mut s, &[pt(-485.0, -285.0)]);
    let a = s.active_page();
    chord(&mut s, "c");
    let b_id = s.add_page();
    let b = s.active_page();
    assert_eq!(b.id, b_id);
    chord(&mut s, "v");
    assert!(s.paste_held());
    let doc = doc_of(&s);
    let lefts: Vec<f64> = doc
        .object_ids()
        .into_iter()
        .map(|id| leaf_box(&doc, id).0.x)
        .collect();
    let want = -500.0 + (b.origin.x - a.origin.x);
    assert!(
        lefts.iter().any(|x| (x - want).abs() < TOL),
        "{lefts:?} has {want}"
    );
    let tops: Vec<f64> = doc
        .object_ids()
        .into_iter()
        .map(|id| leaf_box(&doc, id).0.y)
        .collect();
    let want_y = -300.0 + (b.origin.y - a.origin.y);
    assert!(
        tops.iter().any(|y| (y - want_y).abs() < TOL),
        "{tops:?} has {want_y}"
    );
    // Back on page A: the same place on the canvas.
    assert!(s.activate_page(&a.id));
    chord(&mut s, "v");
    assert!(s.paste_held());
    let doc = doc_of(&s);
    let at_source = doc
        .object_ids()
        .into_iter()
        .filter(|&id| {
            (leaf_box(&doc, id).0.x + 500.0).abs() < TOL
                && (leaf_box(&doc, id).0.y + 300.0).abs() < TOL
        })
        .count();
    assert_eq!(at_source, 2, "original and the paste on A");
}

// ---- criterion 7: other documents -----------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_an_image_travels_into_another_document_with_its_bytes() {
    let d = Document::new(1);
    let r = rect(&d, 150.0, 20.0, 5);
    let i = image(&d, 20.0);
    let want_img = leaf_box(&d, i);
    let shared = SharedClipboard::new();
    let mut first = open(&d);
    first.use_clipboard(shared.clone());
    pick(&mut first, &[pt(40.0, 40.0), pt(165.0, 35.0)]);
    assert_eq!(
        chord(&mut first, "c"),
        KeyOutcome::CopiedMarker,
        "mixed selection: object copy"
    );
    let mut other = Session::new(8);
    other.resize_viewport(1600.0, 1000.0);
    other.use_clipboard(shared);
    chord(&mut other, "v");
    assert!(other.paste_held());
    let od = doc_of(&other);
    assert_eq!(od.object_ids().len(), 2);
    let img = od
        .object_ids()
        .into_iter()
        .find(|&id| matches!(od.object(id), Some(ObjectSnapshot::Image(_))))
        .expect("the image arrived");
    assert!(same_box(want_img, leaf_box(&od, img), Vec2::new(0.0, 0.0)));
    // The saved target document keeps working: pack and reopen it.
    let reopened = Session::open(3, &other.pack("0.1.0").unwrap());
    assert!(
        reopened.is_ok(),
        "the target document with the image reopens"
    );
}

// ---- criterion 8, 9: empty, nothing selected, locked, hidden ---------------------------------------------

#[test]
fn acceptance_0175_tester_empty_clipboard_and_nothing_selected_change_nothing() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0, 1);
    let mut s = open(&d);
    let steps = s.undo_len();
    let before = ids(&doc_of(&s));
    // Ctrl+V with an empty clipboard.
    assert_eq!(chord(&mut s, "v"), KeyOutcome::PasteArmed);
    assert!(!s.paste_held());
    assert_eq!(s.paste_source("", 0), "nothing");
    assert_eq!(s.undo_len(), steps);
    assert_eq!(ids(&doc_of(&s)), before);
    // Copy something, drop the selection: Ctrl+C and Ctrl+D hint and leave the clipboard.
    select_all(&mut s);
    chord(&mut s, "c");
    let marker = s.clipboard_marker();
    assert_ne!(marker.len(), 0);
    key(&mut s, "Escape", false, false, false, false);
    assert_eq!(
        chord(&mut s, "c"),
        KeyOutcome::Hint(KeyHint::NothingSelected)
    );
    assert_eq!(
        chord(&mut s, "d"),
        KeyOutcome::Hint(KeyHint::NothingSelected)
    );
    assert_eq!(s.clipboard_marker(), marker);
    assert_eq!(s.undo_len(), steps);
    // Ctrl+V with nothing selected works.
    chord(&mut s, "v");
    assert!(s.paste_held());
    assert_eq!(doc_of(&s).object_ids().len(), 2);
}

#[test]
fn acceptance_0175_tester_locked_and_hidden_targets_are_refused_without_a_step() {
    let d = Document::new(1);
    let layer = d.new_layer(None);
    let a = rect(&d, 0.0, 0.0, 1);
    d.move_nodes(&curvyo_document_core::MovePlan {
        nodes: vec![a],
        target: curvyo_document_core::MoveTarget::FrontOf(Some(layer)),
    })
    .unwrap();
    d.rename_node(layer, "Cut").unwrap();
    for (word, locked) in [("locked", true), ("hidden", false)] {
        let source = Document::new(7);
        rect(&source, 40.0, 40.0, 3);
        let shared = SharedClipboard::new();
        let mut from = open(&source);
        from.use_clipboard(shared.clone());
        select_all(&mut from);
        chord(&mut from, "c");
        let target = &d;
        if locked {
            target.set_node_locked(&[layer], true).unwrap();
        } else {
            target.set_node_locked(&[layer], false).unwrap();
            target.set_node_visible(&[layer], false).unwrap();
        }
        let mut s = open(target);
        s.use_clipboard(shared);
        let steps = s.undo_len();
        let n = doc_of(&s).object_ids().len();
        chord(&mut s, "v");
        assert!(!s.paste_held(), "{word}");
        let t = notice_text(&mut s);
        assert!(
            t.contains(&format!("The layer Cut is {word}")),
            "{word}: {t}"
        );
        assert_eq!(s.undo_len(), steps);
        assert_eq!(doc_of(&s).object_ids().len(), n);
    }
}

// ---- criterion 11: keys ----------------------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_modifier_variants_are_unhandled_and_repeats_act_once() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0, 1);
    let mut s = open(&d);
    select_all(&mut s);
    for k in ["c", "v", "d"] {
        assert_eq!(
            key(&mut s, k, true, false, true, false),
            KeyOutcome::Ignored,
            "Ctrl+Alt+{k}"
        );
    }
    assert_eq!(
        key(&mut s, "C", true, true, false, false),
        KeyOutcome::Ignored,
        "Shift+Ctrl+C"
    );
    assert_eq!(
        key(&mut s, "D", true, true, false, false),
        KeyOutcome::Ignored,
        "Shift+Ctrl+D"
    );
    assert_eq!(
        key(&mut s, "c", false, false, false, false),
        KeyOutcome::Ignored,
        "plain c"
    );
    assert_eq!(s.clipboard_marker(), "");
    assert_eq!(
        key(&mut s, "V", true, true, false, false),
        KeyOutcome::PasteArmed,
        "Ctrl+Shift+V"
    );
    // Mac matches the typed character.
    let m = s.key_down(KeyInput {
        key: "d",
        ctrl: true,
        mac: true,
        ..KeyInput::default()
    });
    assert_eq!(m, KeyOutcome::Duplicated);
    // One keydown and ten repeats give one copy and one step.
    let steps = s.undo_len();
    let n = doc_of(&s).object_ids().len();
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    for _ in 0..10 {
        let o = key(&mut s, "d", true, false, false, true);
        assert_ne!(o, KeyOutcome::Duplicated);
        assert_ne!(
            o,
            KeyOutcome::Ignored,
            "a repeat is consumed so the bookmark dialog stays shut"
        );
    }
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(doc_of(&s).object_ids().len(), n + 1);
    // Repeats of copy and paste write nothing.
    s.set_copy_marker("curvyo-copy:aaaaaaaaaaaaaaaa");
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    s.set_copy_marker("curvyo-copy:bbbbbbbbbbbbbbbb");
    for k in ["c", "v"] {
        for _ in 0..10 {
            let o = key(&mut s, k, true, false, false, true);
            assert_ne!(o, KeyOutcome::CopiedMarker);
            assert_ne!(o, KeyOutcome::PasteArmed);
        }
    }
    assert_eq!(
        s.clipboard_marker(),
        "curvyo-copy:aaaaaaaaaaaaaaaa",
        "repeats do not copy again"
    );
    assert_eq!(s.undo_len(), steps + 1);
}

#[test]
fn acceptance_0175_tester_dom_blocked_and_pen_and_sketch_rules() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0, 1);
    let mut s = open(&d);
    select_all(&mut s);
    chord(&mut s, "c");
    for k in ["c", "v", "d"] {
        let o = s.key_down(KeyInput {
            key: k,
            ctrl: true,
            dom_blocked: true,
            ..KeyInput::default()
        });
        assert_eq!(o, KeyOutcome::Ignored, "a focused field keeps Ctrl+{k}");
    }
    assert_eq!(doc_of(&s).object_ids().len(), 1);
    // Pen with an unfinished path: V and D hint, C allowed.
    s.set_tool(Tool::Pen);
    for p in [pt(300.0, 300.0), pt(360.0, 300.0)] {
        s.pointer_hover(p, false, false);
        s.pointer_down(p, false);
        s.pointer_up(p, false, false);
    }
    let steps = s.undo_len();
    assert_eq!(
        chord(&mut s, "v"),
        KeyOutcome::Hint(KeyHint::FinishPenFirst)
    );
    assert_eq!(
        chord(&mut s, "d"),
        KeyOutcome::Hint(KeyHint::FinishPenFirst)
    );
    assert_eq!(s.undo_len(), steps);
    assert_ne!(
        chord(&mut s, "c"),
        KeyOutcome::Hint(KeyHint::FinishPenFirst)
    );
}

// ---- criterion 13, 14: the picture rules --------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_last_copy_wins_between_marker_picture_text_and_failed_write() {
    let d = Document::new(1);
    rect(&d, 20.0, 20.0, 1);
    let mut s = open(&d);
    select_all(&mut s);
    s.set_copy_marker("curvyo-copy:0000000000000001");
    chord(&mut s, "c");
    // marker equal: held, wins even with a picture rank (older picture replaced by the marker).
    assert_eq!(s.paste_source("curvyo-copy:0000000000000001", 2), "held");
    // a stale marker text and a picture: the picture.
    assert_eq!(s.paste_source("curvyo-copy:0000000000000002", 2), "picture");
    // plain text copied elsewhere: nothing (no fallback to the held copy).
    assert_eq!(s.paste_source("hello", 0), "nothing");
    // a failed marker write forgets the copy.
    s.clipboard_forget("curvyo-copy:0000000000000001");
    assert_eq!(s.paste_source("curvyo-copy:0000000000000001", 0), "nothing");
    assert_eq!(s.paste_source("", 2), "picture");
    assert!(!s.paste_held());
}

#[test]
fn acceptance_0175_tester_image_alone_is_the_picture_copy_and_a_group_with_an_image_is_an_object_copy()
 {
    let d = Document::new(1);
    let i = image(&d, 20.0);
    let j = image(&d, 80.0);
    let g = d
        .group_objects(&[image(&d, 140.0), rect(&d, 200.0, 20.0, 1)])
        .unwrap();
    let mut s = open(&d);
    s.set_copy_marker("curvyo-copy:abababababababab");
    pick(&mut s, &[pt(40.0, 40.0), pt(100.0, 40.0)]);
    assert_eq!(
        chord(&mut s, "c"),
        KeyOutcome::CopiedImage,
        "several images alone: 0087"
    );
    assert_eq!(s.clipboard_marker(), "");
    assert!(!s.paste_held());
    pick(&mut s, &[pt(215.0, 35.0)]);
    assert_eq!(
        chord(&mut s, "c"),
        KeyOutcome::CopiedMarker,
        "a group holding an image: object copy"
    );
    assert_eq!(s.clipboard_marker(), "curvyo-copy:abababababababab");
    chord(&mut s, "v");
    assert!(s.paste_held());
    // A second image alone empties the in-app clipboard again.
    pick(&mut s, &[pt(40.0, 40.0)]);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedImage);
    assert_eq!(s.clipboard_marker(), "");
    assert_eq!(s.paste_source("curvyo-copy:abababababababab", 2), "picture");
}

// ---- criterion 40: text -----------------------------------------------------------------------------------------

static NOW: AtomicU64 = AtomicU64::new(1_996_000_000);

fn clock() -> Timestamp {
    Timestamp::from_secs(NOW.fetch_add(3, Ordering::SeqCst))
}

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

fn included_faces() -> Vec<(String, String, String, u32, FontKind)> {
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(fonts_dir().join("index.json")).unwrap())
            .unwrap();
    index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let kind = if f["kind"] == "single_line" {
                FontKind::SingleLine
            } else {
                FontKind::Outline
            };
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
                kind,
            )
        })
        .collect()
}

fn load(s: &mut Session) {
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
}

fn fresh() -> Session {
    let mut s = Session::new(80);
    s.set_clock(clock);
    s.resize_viewport(1200.0, 800.0);
    s.set_font_list_with_kinds(FontBlock::Included, included_faces(), Vec::new());
    load(&mut s);
    s
}

fn click(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

fn texts(s: &Session) -> Vec<TextSnapshot> {
    let d = doc_of(s);
    d.object_ids()
        .into_iter()
        .filter_map(|id| match d.object(id) {
            Some(ObjectSnapshot::Text(t)) => Some(*t),
            _ => None,
        })
        .collect()
}

/// A text "Ring" at (100, 260), selected with the Select tool.
fn text_scene(s: &mut Session) {
    s.set_tool(Tool::Text);
    click(s, pt(100.0, 260.0));
    assert!(s.text_editing());
    s.text_input(TextInput::Insert("Ring".to_owned()));
    load(s);
    assert_eq!(s.escape(), EscapeStep::ClearedState);
    load(s);
    s.set_text_size(10.0);
    s.set_tool(Tool::Select);
    click(s, pt(105.0, 257.0));
    assert_eq!(s.selected_object_count(), 1, "the text is selected");
}

#[test]
fn acceptance_0175_tester_text_copies_pastes_and_duplicates_in_place_and_ctrl_d_is_swallowed_while_editing()
 {
    let mut s = fresh();
    text_scene(&mut s);
    let placement = format!("{:?}", texts(&s)[0].placement);
    let font = format!("{:?}", texts(&s)[0].font);
    assert!(copy_paste(&mut s));
    let t = texts(&s);
    assert_eq!(t.len(), 2);
    assert!(
        t.iter().all(|x| format!("{:?}", x.placement) == placement),
        "same place"
    );
    assert!(
        t.iter().all(|x| format!("{:?}", x.font) == font),
        "the font reference is kept"
    );
    assert!(t.iter().all(|x| x.string == "Ring"));
    // Ctrl+D not in edit mode duplicates.
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    assert_eq!(texts(&s).len(), 3);
    // Enter edit mode: Ctrl+D is consumed with no effect; C and V keep their text meaning.
    s.set_tool(Tool::Text);
    let at = pt(105.0, 257.0);
    click(&mut s, at);
    assert!(s.text_editing(), "the caret is in the text");
    let steps = s.undo_len();
    let n = doc_of(&s).object_ids().len();
    let o = chord(&mut s, "d");
    assert_ne!(
        o,
        KeyOutcome::Ignored,
        "consumed so the bookmark dialog never opens"
    );
    assert_ne!(o, KeyOutcome::Duplicated);
    assert_eq!(doc_of(&s).object_ids().len(), n);
    assert_eq!(s.undo_len(), steps);
    for k in ["c", "v"] {
        let o = chord(&mut s, k);
        assert!(
            !matches!(
                o,
                KeyOutcome::CopiedMarker | KeyOutcome::PasteArmed | KeyOutcome::Duplicated
            ),
            "Ctrl+{k} keeps its text meaning: {o:?}"
        );
    }
    assert_eq!(doc_of(&s).object_ids().len(), n);
}

fn drag(s: &mut Session, from: Point, to: Point) {
    s.pointer_hover(from, false, false);
    s.pointer_down(from, false);
    for i in 1..=8 {
        let f = f64::from(i) / 8.0;
        s.pointer_hover(
            pt(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f),
            false,
            false,
        );
    }
    s.pointer_up(to, false, false);
}

#[test]
fn acceptance_0175_tester_text_on_path_returns_to_its_carrier_shifted_five_mm_and_goes_straight_on_another_page()
 {
    let mut s = fresh();
    s.set_tool(Tool::Ellipse);
    drag(&mut s, pt(50.0, 50.0), pt(150.0, 150.0));
    s.set_tool(Tool::Text);
    click(&mut s, pt(100.0, 260.0));
    s.text_input(TextInput::Insert("Ring".to_owned()));
    load(&mut s);
    s.escape();
    load(&mut s);
    s.set_text_size(10.0);
    s.set_tool(Tool::Select);
    click(&mut s, pt(105.0, 257.0));
    assert_eq!(s.selected_object_count(), 1);
    // Put the text on the circle with the Text path route.
    let _ = s.text_path_press();
    click(&mut s, pt(150.0, 100.0));
    let on_path: Vec<TextSnapshot> = texts(&s)
        .into_iter()
        .filter(|t| t.on_path.is_some())
        .collect();
    assert_eq!(on_path.len(), 1, "the text sits on the circle");
    let carrier = on_path[0].on_path.as_ref().unwrap().carrier.node;
    let p0 = on_path[0].on_path.as_ref().unwrap().values.position.as_mm();
    s.set_tool(Tool::Select);
    click(&mut s, pt(100.0, 46.0));
    assert_eq!(s.selected_object_count(), 1);
    chord(&mut s, "c");
    // Same document, in place: back on the carrier, 5 mm along.
    chord(&mut s, "v");
    assert!(s.paste_held());
    let all = texts(&s);
    assert_eq!(all.len(), 2);
    let pasted = all
        .iter()
        .filter(|t| {
            t.on_path
                .as_ref()
                .is_some_and(|p| (p.values.position.as_mm() - p0).abs() > 1.0)
        })
        .count();
    assert_eq!(pasted, 1, "the paste lies 5 mm along the carrier");
    for t in &all {
        assert_eq!(t.on_path.as_ref().unwrap().carrier.node, carrier);
    }
    let len = 2.0 * std::f64::consts::PI * 50.0;
    let q = all
        .iter()
        .map(|t| t.on_path.as_ref().unwrap().values.position.as_mm())
        .collect::<Vec<_>>();
    let shift = (q[1] - q[0]).abs().rem_euclid(len);
    assert!(
        (shift - 5.0).abs() < 0.05 || (len - shift - 5.0).abs() < 0.05,
        "5 mm along: {q:?}"
    );
    // Another page: a straight text, no carrier.
    s.add_page();
    chord(&mut s, "v");
    assert!(s.paste_held());
    let straight = texts(&s)
        .into_iter()
        .filter(|t| t.on_path.is_none())
        .count();
    assert_eq!(
        straight, 1,
        "on another page the text keeps its straight placement"
    );
}

// ---- slice 2: the ghost preference ----------------------------------------------------------------------------------

fn dragged(d: &Document, at: Point, on: bool) -> (u64, Session) {
    let mut s = open(d);
    s.set_show_drag_ghost(on);
    select_all(&mut s);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_hover(pt(at.x + 10.0, at.y + 5.0), false, false);
    s.pointer_hover(pt(at.x + 20.0, at.y + 10.0), false, false);
    let _ = s.draw_list();
    (s.drag_ghost_builds(), s)
}

#[test]
fn acceptance_0175_tester_no_ghost_is_built_when_off_for_any_kind_and_one_when_on() {
    let mut docs: Vec<(&str, Document, Point)> = Vec::new();
    let d = Document::new(1);
    triangle(&d, 20.0, 1);
    docs.push(("path", d, pt(40.0, 30.0)));
    let d = Document::new(1);
    rect(&d, 20.0, 20.0, 1);
    docs.push(("rect", d, pt(35.0, 35.0)));
    let d = Document::new(1);
    image(&d, 20.0);
    docs.push(("image", d, pt(40.0, 40.0)));
    let d = Document::new(1);
    let a = rect(&d, 20.0, 20.0, 1);
    let b = rect(&d, 60.0, 20.0, 2);
    d.group_objects(&[a, b]).unwrap();
    docs.push(("group", d, pt(35.0, 35.0)));
    let d = Document::new(1);
    let c = rect(&d, 20.0, 20.0, 1);
    let k = d.create_rect(RectBounds {
        origin: pt(30.0, 30.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
    fill(&d, k, 4);
    d.set_clip(&[c, k]).unwrap();
    docs.push(("clip", d, pt(35.0, 35.0)));
    for (name, d, at) in &docs {
        let (off, s) = dragged(d, *at, false);
        assert_eq!(off, 0, "{name}: no ghost built while off");
        drop(s);
        let (on, _s) = dragged(d, *at, true);
        assert!(on >= 1, "{name}: ghost built while on");
    }
    let fresh = Session::new(1);
    assert!(!fresh.show_drag_ghost(), "off on a fresh profile");
}

#[test]
fn acceptance_0175_tester_the_preference_survives_garbage_keeps_unknown_keys_and_never_enters_the_document()
 {
    let mut s = Session::new(1);
    s.load_preferences("");
    assert!(!s.show_drag_ghost());
    s.load_preferences("format = 1\nshow_drag_ghost = \"yes\"\n");
    assert!(!s.show_drag_ghost(), "a value of the wrong type is off");
    s.load_preferences("format = 1\nshow_drag_ghost = true\n[other]\nkept = \"x\"\nfuture = 3\n");
    assert!(s.show_drag_ghost());
    let before = s.pack("0.1.0").unwrap();
    s.set_show_drag_ghost(false);
    s.set_show_drag_ghost(true);
    assert_eq!(s.pack("0.1.0").unwrap(), before, "not part of the document");
    let text = s.preferences_text();
    assert!(text.contains("kept"), "{text}");
    assert!(text.contains("future"), "{text}");
    let mut t = Session::new(2);
    t.load_preferences(&text);
    assert!(t.show_drag_ghost(), "written text reads back");
    let golden = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-ui-core/tests/fixtures/preferences_v1.toml"),
    )
    .unwrap();
    let mut g = Session::new(3);
    g.load_preferences(&golden);
    let again = g.preferences_text();
    let mut h = Session::new(4);
    h.load_preferences(&again);
    assert_eq!(
        g.show_drag_ghost(),
        h.show_drag_ghost(),
        "golden text round-trips"
    );
}
