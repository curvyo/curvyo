//! Independent tester acceptance tests for `specs/s4h2-select-lasso-area/` (criteria 1, 4 to 18)
//! at the `Session`: the Select tool's lasso as a closed area. Written from the specification
//! and the public `Session` API before the implementation was read. Millimetres throughout;
//! gestures are drawn by `pointer_hover` through the vertices, so the lasso polygon is exactly
//! the vertex list.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::similar_names,
    clippy::type_complexity,
    missing_docs
)]

use curvyo_document_core::{
    Affine, AnchorId, Document, EllipseFrame, FontKind, Length, NewAnchor, NewImage, NodeId,
    ObjectSnapshot, Point, RectBounds, StyleEdit, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_ui_core::{FontBlock, TextInput};
use image::ImageEncoder;
use std::path::PathBuf;
use std::sync::Arc;

type M = (bool, bool, bool);
const NONE: M = (false, false, false);
const ALT: M = (false, false, true);
const ALT_SHIFT: M = (true, false, true);
const ALT_CTRL: M = (false, true, true);
const ALT_SHIFT_CTRL: M = (true, true, true);

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn open(d: &Document) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1400.0, 1000.0);
    s.set_tool(Tool::Select);
    s
}

fn doc_of(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: pt(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn corners(tag: u64, pts: &[(f64, f64)]) -> Vec<NewAnchor> {
    pts.iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(tag, i as u64), pt(x, y)))
        .collect()
}

fn hold(s: &mut Session, at: Point, m: M) {
    s.modifiers_changed(m.0, m.1, m.2);
    s.pointer_hover(at, m.0, m.1);
}

/// Press at the first vertex with `press`, hover through the others with `release`, release.
fn gesture(s: &mut Session, verts: &[(f64, f64)], press: M, release: M, escape_midway: bool) {
    let v: Vec<Point> = verts.iter().map(|&(x, y)| pt(x, y)).collect();
    hold(s, v[0], press);
    s.pointer_down(v[0], press.0);
    for (i, p) in v.iter().enumerate().skip(1) {
        hold(s, *p, release);
        if escape_midway && i == v.len() / 2 {
            s.key_down(KeyInput {
                key: "Escape",
                ..KeyInput::default()
            });
        }
    }
    let last = *v.last().unwrap();
    s.pointer_up(last, release.0, release.1);
    hold(s, last, NONE);
}

fn lasso(s: &mut Session, verts: &[(f64, f64)]) {
    gesture(s, verts, ALT, ALT, false);
}

fn sel(s: &Session) -> Vec<String> {
    let mut v: Vec<String> = s
        .style_scope()
        .ids
        .iter()
        .map(|id| format!("{id:?}"))
        .collect();
    v.sort();
    v
}

fn ids_of(ids: &[NodeId]) -> Vec<String> {
    let mut v: Vec<String> = ids.iter().map(|id| format!("{id:?}")).collect();
    v.sort();
    v
}

fn square(x: f64, y: f64, a: f64) -> Vec<(f64, f64)> {
    vec![(x, y), (x + a, y), (x + a, y + a), (x, y + a)]
}

fn legend(s: &Session) -> String {
    s.live_readout().map(|r| r.text).unwrap_or_default()
}

fn key(s: &mut Session, k: &str) {
    s.key_down(KeyInput {
        key: k,
        ..KeyInput::default()
    });
}

/// A lasso held open (past the dead zone) for a legend read: press, move through `verts`.
fn open_lasso(s: &mut Session, verts: &[(f64, f64)], press: M, now: M) {
    let v: Vec<Point> = verts.iter().map(|&(x, y)| pt(x, y)).collect();
    hold(s, v[0], press);
    s.pointer_down(v[0], press.0);
    for p in v.iter().skip(1) {
        hold(s, *p, now);
    }
}

fn finish(s: &mut Session, at: (f64, f64)) {
    s.pointer_up(pt(at.0, at.1), false, false);
    hold(s, pt(at.0, at.1), NONE);
}

// ---- criteria 7 and 8: crossing, entirely inside, container -------------------------------------

#[test]
fn acceptance_s4h2_tester_c7_crossing_selects_only_the_crossed_rectangle() {
    let d = Document::new(1);
    let a = rect(&d, 0., 0., 20., 20.);
    let _b = rect(&d, 60., 0., 20., 20.);
    let mut s = open(&d);
    lasso(&mut s, &[(15., 5.), (30., 5.), (30., 15.)]);
    assert_eq!(sel(&s), ids_of(&[a]));
}

#[test]
fn acceptance_s4h2_tester_c8_entirely_inside_crossing_and_container() {
    let d = Document::new(1);
    let a = rect(&d, 0., 0., 20., 20.);
    let mut s = open(&d);
    lasso(&mut s, &[(-5., -5.), (25., -5.), (25., 25.), (-5., 25.)]);
    assert_eq!(sel(&s), ids_of(&[a]), "entirely inside");
    key(&mut s, "Escape");
    let mut s = open(&d);
    lasso(&mut s, &[(-5., -5.), (25., -5.), (19., 25.), (-5., 25.)]);
    assert_eq!(sel(&s), ids_of(&[a]), "cut by the moved corner: crossing");
    let mut s = open(&d);
    s.set_tool(Tool::Select);
    // Container: the loop lies inside the rectangle.
    lasso(&mut s, &[(5., 5.), (15., 5.), (15., 15.), (5., 15.)]);
    assert!(sel(&s).is_empty(), "container rule: {:?}", sel(&s));
}

#[test]
fn acceptance_s4h2_tester_c9_a_big_filled_background_is_never_selected_by_a_loop_inside_it() {
    let d = Document::new(1);
    let bg = rect(&d, 0., 0., 400., 300.);
    d.edit_style(&[bg], &StyleEdit::FillEnabled(true)).unwrap();
    let circle = d.create_ellipse(EllipseFrame {
        center: pt(100., 100.),
        rx: Length::from_mm(10.),
        ry: Length::from_mm(10.),
    });
    let mut s = open(&d);
    lasso(
        &mut s,
        &[(95., 95.), (125., 95.), (125., 125.), (95., 125.)],
    );
    assert_eq!(sel(&s), ids_of(&[circle]));
    // Crossing nothing: the plain lasso clears the selection.
    assert_eq!(s.selected_object_count(), 1);
    lasso(
        &mut s,
        &[(300., 200.), (330., 200.), (330., 230.), (300., 230.)],
    );
    assert!(sel(&s).is_empty(), "plain empty lasso clears");
    assert_eq!(s.selected_object_count(), 0);
}

// ---- criteria 10 and 11: concave and self-crossing ----------------------------------------------------

#[test]
fn acceptance_s4h2_tester_c10_c_shaped_lasso_leaves_the_notch_out() {
    let d = Document::new(1);
    let notch = rect(&d, 20., 15., 6., 6.);
    let inside = rect(&d, 2., 2., 6., 6.);
    let straddle = rect(&d, 7., 15., 6., 6.);
    let mut s = open(&d);
    let c = [
        (0., 0.),
        (40., 0.),
        (40., 10.),
        (10., 10.),
        (10., 30.),
        (40., 30.),
        (40., 40.),
        (0., 40.),
    ];
    lasso(&mut s, &c);
    let got = sel(&s);
    assert!(
        !got.contains(&format!("{notch:?}")),
        "the notch square is outside the area"
    );
    assert_eq!(got, ids_of(&[inside, straddle]));
}

#[test]
fn acceptance_s4h2_tester_c11_figure_eight_and_envelope_hole() {
    let d = Document::new(1);
    let left = rect(&d, 2., 18.5, 3., 3.);
    let right = rect(&d, 35., 18.5, 3., 3.);
    let _top = rect(&d, 18.5, 3., 3., 3.);
    let mut s = open(&d);
    lasso(&mut s, &[(0., 0.), (40., 40.), (40., 0.), (0., 40.)]);
    assert_eq!(
        sel(&s),
        ids_of(&[left, right]),
        "either loop; the top gap is outside"
    );
    // A pentagram: its middle pentagon is a hole of the even-odd area, and a tip is inside.
    // s4h2 amended 2026-12-07 (customer photo, criterion 11 new wording): the envelope has no
    // holes, so the middle pentagon is inside too; this assertion used to expect the tip only.
    let d = Document::new(1);
    let middle = rect(&d, 49., 49., 2., 2.);
    let tip = rect(&d, 49.5, 25.5, 1., 1.);
    let mut s = open(&d);
    let star: Vec<(f64, f64)> = (0..5)
        .map(|k| {
            let a = (-90.0 + 144.0 * f64::from(k)) * (core::f64::consts::PI / 180.0);
            (50. + 30. * libm::cos(a), 50. + 30. * libm::sin(a))
        })
        .collect();
    lasso(&mut s, &star);
    assert_eq!(
        sel(&s),
        ids_of(&[middle, tip]),
        "the hole of the pentagram is inside the envelope"
    );
}

// ---- criterion 12: tolerance, zoom independent ------------------------------------------------------------

#[test]
fn acceptance_s4h2_tester_c12_tolerance_is_0_001_mm_at_every_zoom() {
    for zoom in [0, 1, -1] {
        for (gap, selected) in [(0.0005, true), (0.005, false)] {
            let d = Document::new(1);
            let r = rect(&d, 0., 0., 20., 20.);
            let mut s = open(&d);
            for _ in 0..12 {
                match zoom {
                    1 if s.zoom_percent() < 800 => s.zoom_step(true, 700., 500.),
                    -1 if s.zoom_percent() > 25 => s.zoom_step(false, 700., 500.),
                    _ => {}
                }
            }
            if zoom == 1 {
                assert!(s.zoom_percent() >= 800, "{}", s.zoom_percent());
            }
            if zoom == -1 {
                assert!(s.zoom_percent() <= 25, "{}", s.zoom_percent());
            }
            // A strip lying wholly above the rectangle, `gap` mm off its top edge.
            lasso(
                &mut s,
                &[(-10., -gap), (30., -gap), (30., -10.), (-10., -10.)],
            );
            let want = if selected { ids_of(&[r]) } else { vec![] };
            assert_eq!(sel(&s), want, "zoom {zoom} gap {gap}");
        }
    }
}

// ---- criterion 13: hidden and locked ----------------------------------------------------------------------------

#[test]
fn acceptance_s4h2_tester_c13_hidden_and_locked_are_never_selected_counted_or_ringed() {
    let d = Document::new(1);
    let ok = rect(&d, 0., 0., 10., 10.);
    let hidden = rect(&d, 20., 0., 10., 10.);
    let locked = rect(&d, 40., 0., 10., 10.);
    let g1 = rect(&d, 60., 0., 10., 10.);
    let g2 = rect(&d, 80., 0., 10., 10.);
    let hidden_group = d.group_objects(&[g1, g2]).unwrap();
    let l1 = rect(&d, 100., 0., 10., 10.);
    let l2 = rect(&d, 120., 0., 10., 10.);
    let locked_group = d.group_objects(&[l1, l2]).unwrap();
    d.set_node_visible(&[hidden], false).unwrap();
    d.set_node_locked(&[locked], true).unwrap();
    d.set_node_visible(&[hidden_group], false).unwrap();
    d.set_node_locked(&[locked_group], true).unwrap();
    let mut s = open(&d);
    // Enclosing all (inside) and, in a second go, crossing the leftmost edges of each.
    let big = [(-5., -5.), (135., -5.), (135., 15.), (-5., 15.)];
    open_lasso(&mut s, &big, ALT, ALT);
    assert_eq!(
        legend(&s),
        "1 object \u{b7} Replace",
        "hidden and locked do not count"
    );
    finish(&mut s, (-5., 15.));
    assert_eq!(sel(&s), ids_of(&[ok]));
    // Crossing only.
    let mut s = open(&d);
    lasso(&mut s, &[(25., -5.), (125., -5.), (125., 5.), (25., 5.)]);
    assert!(sel(&s).is_empty(), "{:?}", sel(&s));
}

// ---- criterion 14: groups, clip groups, compound, text, image ----------------------------------------------

#[test]
fn acceptance_s4h2_tester_c14_group_is_one_object_and_needs_a_crossing_or_all_of_it_inside() {
    let d = Document::new(1);
    let a = rect(&d, 0., 0., 10., 10.);
    let b = rect(&d, 20., 0., 10., 10.);
    let g = d.group_objects(&[a, b]).unwrap();
    let mut s = open(&d);
    lasso(&mut s, &[(5., 5.), (15., 5.), (15., 15.), (5., 15.)]);
    let leaves = sel(&s);
    assert!(
        leaves == ids_of(&[g]) || leaves == ids_of(&[a, b]),
        "never a leaf alone: {leaves:?}"
    );
    // Encloses only leaf A, touches nothing: not the whole group inside.
    let mut s = open(&d);
    lasso(&mut s, &[(-5., -5.), (15., -5.), (15., 15.), (-5., 15.)]);
    assert!(sel(&s).is_empty(), "only one leaf of two inside");
    // Encloses both leaves.
    let mut s = open(&d);
    lasso(&mut s, &[(-5., -5.), (35., -5.), (35., 15.), (-5., 15.)]);
    assert!(!sel(&s).is_empty(), "both leaves enclosed");
}

#[test]
fn acceptance_s4h2_tester_c14_an_entered_group_offers_only_its_children() {
    let d = Document::new(1);
    let a = rect(&d, 0., 0., 10., 10.);
    let b = rect(&d, 20., 0., 10., 10.);
    let other = rect(&d, 100., 0., 10., 10.);
    let _g = d.group_objects(&[a, b]).unwrap();
    let mut s = open(&d);
    // Select the group with a lasso around it, then Enter.
    lasso(&mut s, &[(-5., -5.), (35., -5.), (35., 15.), (-5., 15.)]);
    key(&mut s, "Enter");
    assert_eq!(s.context_depth(), 1, "the group is entered");
    lasso(&mut s, &[(5., 5.), (15., 5.), (15., 15.), (5., 15.)]);
    assert_eq!(
        sel(&s),
        ids_of(&[a]),
        "the leaf alone inside the entered group"
    );
    // Objects outside the entered group are not candidates.
    lasso(&mut s, &[(95., -5.), (115., -5.), (115., 15.), (95., 15.)]);
    assert!(
        !sel(&s).contains(&format!("{other:?}")),
        "outside the context"
    );
}

#[test]
fn acceptance_s4h2_tester_c14_a_clip_group_is_what_is_visible() {
    let d = Document::new(1);
    let leaf = rect(&d, 0., 5., 70., 10.);
    let clip = rect(&d, 0., 0., 20., 20.);
    let g = d.set_clip(&[leaf, clip]).unwrap();
    // Inside the clipped-away part.
    let mut s = open(&d);
    lasso(&mut s, &[(35., 2.), (45., 2.), (40., 8.)]);
    assert!(sel(&s).is_empty(), "clipped-away part: {:?}", sel(&s));
    // Crossing the clip outline only.
    let mut s = open(&d);
    lasso(&mut s, &[(5., -5.), (15., -5.), (10., 2.)]);
    assert!(!sel(&s).is_empty(), "clip outline {g:?}");
    // Crossing the leaf where it is visible.
    let mut s = open(&d);
    lasso(&mut s, &[(8., 2.), (12., 2.), (10., 8.)]);
    assert!(!sel(&s).is_empty(), "visible leaf outline");
}

#[test]
fn acceptance_s4h2_tester_c14_compound_ring_hole_is_not_selected_from_inside() {
    let d = Document::new(1);
    let seed = d.create_path(&corners(9, &[(900., 900.), (901., 900.)]), false);
    let ring = d
        .replace_with_path(
            &[seed],
            seed,
            &[
                (
                    corners(4, &[(0., 0.), (40., 0.), (40., 40.), (0., 40.)]),
                    true,
                ),
                (
                    corners(5, &[(10., 10.), (30., 10.), (30., 30.), (10., 30.)]),
                    true,
                ),
            ],
            "boolean_difference",
        )
        .unwrap();
    d.edit_style(&[ring], &StyleEdit::FillEnabled(true))
        .unwrap();
    let mut s = open(&d);
    lasso(&mut s, &square(15., 15., 10.));
    assert!(sel(&s).is_empty(), "inside the hole: {:?}", sel(&s));
    lasso(&mut s, &square(2., 2., 5.));
    assert!(sel(&s).is_empty(), "inside the ring's fill: {:?}", sel(&s));
    lasso(&mut s, &[(5., 15.), (15., 15.), (15., 25.), (5., 25.)]);
    assert_eq!(sel(&s), ids_of(&[ring]), "crossing the hole's edge");
    lasso(&mut s, &square(-5., -5., 50.));
    assert_eq!(sel(&s), ids_of(&[ring]), "enclosing it");
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let px = vec![200u8; (w * h * 4) as usize];
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&px, w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

#[test]
fn acceptance_s4h2_tester_c14_image_has_four_box_edges() {
    let d = Document::new(1);
    let img = d
        .add_images(&[NewImage {
            bytes: Arc::from(png(4, 3)),
            placement: Affine::new(40., 0., 0., 30., 0., 0.),
            name: "i.png".to_owned(),
        }])
        .unwrap()[0];
    let mut s = open(&d);
    lasso(&mut s, &[(35., 10.), (50., 10.), (50., 20.), (35., 20.)]);
    // The style scope of an image is empty; the object count is the readout.
    assert_eq!(s.selected_object_count(), 1, "crossing one edge {img:?}");
    lasso(&mut s, &square(10., 10., 10.));
    assert_eq!(s.selected_object_count(), 0, "inside the box");
    lasso(&mut s, &square(-5., -5., 60.));
    assert_eq!(s.selected_object_count(), 1, "enclosing the box");
}

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

fn included_faces() -> Vec<(String, String, String, u32, FontKind)> {
    let index: serde_json::Value =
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

fn load_fonts(s: &mut Session) {
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
}

#[test]
fn acceptance_s4h2_tester_c14_text_is_its_glyph_outlines() {
    let mut s = Session::new(79);
    s.resize_viewport(1200.0, 800.0);
    s.set_font_list_with_kinds(FontBlock::Included, included_faces(), Vec::new());
    load_fonts(&mut s);
    s.set_tool(Tool::Text);
    s.pointer_hover(pt(100., 100.), false, false);
    s.pointer_down(pt(100., 100.), false);
    s.pointer_up(pt(100., 100.), false, false);
    s.text_input(TextInput::Insert("I".to_owned()));
    load_fonts(&mut s);
    s.escape();
    load_fonts(&mut s);
    s.set_tool(Tool::Select);
    let d = doc_of(&s);
    let id = d.object_ids()[0];
    let snap = d.object(id).unwrap();
    assert!(matches!(snap, ObjectSnapshot::Text(_)));
    assert!(matches!(snap, ObjectSnapshot::Text(_)));
    // Find the glyph by probing: thin horizontal slivers give its vertical extent, thin vertical
    // loops along the middle row give the stem's two edges (a loop selects only by crossing).
    let hit = |s: &mut Session, v: &[(f64, f64)]| {
        lasso(s, v);
        let n = s.selected_object_count();
        n == 1
    };
    let mut ys = Vec::new();
    let mut y = 70.0;
    while y < 130.0 {
        if hit(
            &mut s,
            &[(80., y), (140., y), (140., y + 0.01), (80., y + 0.01)],
        ) {
            ys.push(y);
        }
        y += 0.25;
    }
    assert!(!ys.is_empty(), "the sliver finds the glyph");
    let cy = f64::midpoint(ys[0], *ys.last().unwrap());
    let mut xs = Vec::new();
    let mut x = 90.0;
    while x < 130.0 {
        if hit(
            &mut s,
            &[
                (x, cy - 0.01),
                (x + 0.02, cy - 0.01),
                (x + 0.02, cy + 0.01),
                (x, cy + 0.01),
            ],
        ) {
            xs.push(x);
        }
        x += 0.05;
    }
    // Two clusters: the stem's left and right edge.
    let left = xs[0];
    let right = *xs.last().unwrap();
    assert!(right - left > 0.2, "two edges found: {xs:?}");
    let (lo, hi) = (
        pt(left - 3., ys[0] - 3.),
        pt(right + 3., *ys.last().unwrap() + 3.),
    );
    let cx = f64::midpoint(left, right);
    // Enclosing the whole text.
    lasso(
        &mut s,
        &[
            (lo.x - 5., lo.y - 5.),
            (hi.x + 5., lo.y - 5.),
            (hi.x + 5., hi.y + 5.),
            (lo.x - 5., hi.y + 5.),
        ],
    );
    assert_eq!(s.selected_object_count(), 1, "enclosing the text");
    // A sliver across the whole glyph crosses its outline.
    lasso(
        &mut s,
        &[
            (lo.x - 5., cy - 0.1),
            (hi.x + 5., cy - 0.1),
            (hi.x + 5., cy + 0.1),
            (lo.x - 5., cy + 0.1),
        ],
    );
    assert_eq!(s.selected_object_count(), 1, "crossing a glyph outline");
    // A tiny loop in the middle of the stem of an I (inside the glyph, crossing nothing).
    let e = (right - left) * 0.1;
    lasso(
        &mut s,
        &[
            (cx - e, cy - e),
            (cx + e, cy - e),
            (cx + e, cy + e),
            (cx - e, cy + e),
        ],
    );
    assert_eq!(
        s.selected_object_count(),
        0,
        "inside the stem: the container rule"
    );
}

// ---- criterion 15 and 16: combine and nothing ------------------------------------------------------------

fn five() -> (Document, Vec<NodeId>) {
    let d = Document::new(1);
    let r: Vec<NodeId> = (0..5)
        .map(|i| rect(&d, 30. * f64::from(i), 0., 10., 10.))
        .collect();
    (d, r)
}

/// A lasso around rectangles 1 and 2 only.
const AROUND_1_2: [(f64, f64); 4] = [(25., -5.), (75., -5.), (75., 15.), (25., 15.)];

fn with_selected(d: &Document, r: &[NodeId], pick: &[usize]) -> Session {
    let mut s = open(d);
    // Alt-lasso around exactly the picked (contiguous from 0) objects to build the selection.
    let _ = (r, pick);
    for (n, &i) in pick.iter().enumerate() {
        let x = 30. * i as f64;
        let verts = [(x - 5., -5.), (x + 15., -5.), (x + 15., 15.), (x - 5., 15.)];
        gesture(
            &mut s,
            &verts,
            ALT,
            if n == 0 { ALT } else { ALT_SHIFT },
            false,
        );
    }
    s
}

#[test]
fn acceptance_s4h2_tester_c15_combine_keys() {
    let (d, r) = five();
    // Start {r0, r1}.
    let mut s = with_selected(&d, &r, &[0, 1]);
    assert_eq!(sel(&s), ids_of(&[r[0], r[1]]));
    gesture(&mut s, &AROUND_1_2, ALT, ALT, false);
    assert_eq!(sel(&s), ids_of(&[r[1], r[2]]), "replace");
    let mut s = with_selected(&d, &r, &[0, 1]);
    gesture(&mut s, &AROUND_1_2, ALT, ALT_SHIFT, false);
    assert_eq!(sel(&s), ids_of(&[r[0], r[1], r[2]]), "shift adds");
    for release in [ALT_CTRL, ALT_SHIFT_CTRL] {
        let mut s = with_selected(&d, &r, &[0, 1]);
        gesture(&mut s, &AROUND_1_2, ALT, release, false);
        assert_eq!(
            sel(&s),
            ids_of(&[r[0]]),
            "ctrl removes strictly: {release:?}"
        );
    }
    // Ctrl never adds what was not selected.
    let mut s = with_selected(&d, &r, &[0]);
    gesture(&mut s, &AROUND_1_2, ALT, ALT_CTRL, false);
    assert_eq!(sel(&s), ids_of(&[r[0]]));
    // Alt in the press with Shift/Ctrl already down at the press.
    let mut s = with_selected(&d, &r, &[0, 1]);
    gesture(&mut s, &AROUND_1_2, ALT_SHIFT, ALT_SHIFT, false);
    assert_eq!(sel(&s), ids_of(&[r[0], r[1], r[2]]));
    let mut s = with_selected(&d, &r, &[0, 1]);
    gesture(&mut s, &AROUND_1_2, ALT_CTRL, ALT_CTRL, false);
    assert_eq!(sel(&s), ids_of(&[r[0]]));
}

#[test]
fn acceptance_s4h2_tester_c16_a_lasso_that_selects_nothing() {
    let (d, r) = five();
    let nothing = [(500., 500.), (560., 500.), (560., 560.)];
    let mut s = with_selected(&d, &r, &[0, 1]);
    gesture(&mut s, &nothing, ALT, ALT_SHIFT, false);
    assert_eq!(sel(&s), ids_of(&[r[0], r[1]]), "Shift keeps");
    gesture(&mut s, &nothing, ALT, ALT_CTRL, false);
    assert_eq!(sel(&s), ids_of(&[r[0], r[1]]), "Ctrl keeps");
    gesture(&mut s, &nothing, ALT, ALT_SHIFT_CTRL, false);
    assert_eq!(sel(&s), ids_of(&[r[0], r[1]]), "Ctrl+Shift keeps");
    gesture(&mut s, &nothing, ALT, ALT, false);
    assert!(sel(&s).is_empty(), "plain clears");
}

// ---- criterion 4 and 6: legend and sentence -------------------------------------------------------------------

#[test]
fn acceptance_s4h2_tester_c4_legend_wording_and_live_modifiers() {
    let (d, r) = five();
    let mut s = with_selected(&d, &r, &[0]);
    let around_1_2_3: [(f64, f64); 4] = [(25., -5.), (105., -5.), (105., 15.), (25., 15.)];
    open_lasso(&mut s, &around_1_2_3, ALT, ALT);
    let p = (25., 15.);
    assert_eq!(legend(&s), "3 objects \u{b7} Replace");
    hold(&mut s, pt(p.0, p.1), ALT_SHIFT);
    assert_eq!(legend(&s), "3 objects \u{b7} +Add");
    hold(&mut s, pt(p.0, p.1), ALT_CTRL);
    assert_eq!(legend(&s), "3 objects \u{b7} \u{2212}Remove");
    hold(&mut s, pt(p.0, p.1), ALT_SHIFT_CTRL);
    assert_eq!(legend(&s), "3 objects \u{b7} \u{2212}Remove");
    hold(&mut s, pt(p.0, p.1), ALT);
    assert_eq!(legend(&s), "3 objects \u{b7} Replace");
    finish(&mut s, p);
    assert!(
        legend(&s).is_empty(),
        "legend gone on release: {}",
        legend(&s)
    );
    // One and none.
    let mut s = open(&d);
    open_lasso(
        &mut s,
        &[(-5., -5.), (15., -5.), (15., 15.), (-5., 15.)],
        ALT,
        ALT,
    );
    assert_eq!(legend(&s), "1 object \u{b7} Replace");
    finish(&mut s, (-5., 15.));
    open_lasso(
        &mut s,
        &[(500., 500.), (560., 500.), (560., 560.)],
        ALT,
        ALT,
    );
    assert_eq!(legend(&s), "0 objects \u{b7} Replace");
    finish(&mut s, (560., 560.));
}

#[test]
fn acceptance_s4h2_tester_c6_screen_reader_sentences() {
    let (d, r) = five();
    let mut s = open(&d);
    lasso(&mut s, &[(-5., -5.), (105., -5.), (105., 15.), (-5., 15.)]);
    assert_eq!(s.take_lasso_announcement(), "Selected 4 objects.");
    assert_eq!(s.take_lasso_announcement(), "", "said once");
    lasso(&mut s, &[(-5., -5.), (15., -5.), (15., 15.), (-5., 15.)]);
    assert_eq!(s.take_lasso_announcement(), "Selected 1 object.");
    lasso(&mut s, &[(500., 500.), (560., 500.), (560., 560.)]);
    assert_eq!(s.take_lasso_announcement(), "Selection cleared.");
    let mut s = with_selected(&d, &r, &[0, 1, 2, 3]);
    let _ = s.take_lasso_announcement();
    gesture(
        &mut s,
        &[(25., -5.), (105., -5.), (105., 15.), (25., 15.)],
        ALT,
        ALT_CTRL,
        false,
    );
    assert_eq!(
        s.take_lasso_announcement(),
        "Removed 3 objects from the selection."
    );
}

// ---- criteria 17 and 18: one step, Escape ------------------------------------------------------------------------

#[test]
fn acceptance_s4h2_tester_c17_one_selection_change_and_no_document_step() {
    let (d, r) = five();
    let mut s = open(&d);
    let steps = s.undo_len();
    let doc_before = s.pack("0.1.0").unwrap();
    lasso(&mut s, &[(-5., -5.), (45., -5.), (45., 15.), (-5., 15.)]);
    assert_eq!(s.selected_object_count(), 2);
    // A box marquee over the same objects writes whatever it writes; the lasso the same.
    let lasso_delta = s.undo_len() - steps;
    let mut m = open(&d);
    let msteps = m.undo_len();
    m.pointer_hover(pt(-5., -5.), false, false);
    m.pointer_down(pt(-5., -5.), false);
    m.pointer_hover(pt(45., 15.), false, false);
    m.pointer_up(pt(45., 15.), false, false);
    assert_eq!(m.selected_object_count(), 2);
    assert_eq!(lasso_delta, m.undo_len() - msteps, "as the marquee");
    assert_eq!(
        s.pack("0.1.0").unwrap(),
        doc_before,
        "the document is untouched"
    );
    let _ = r;
}

#[test]
fn acceptance_s4h2_tester_c17_a_drag_inside_the_dead_zone_is_a_click() {
    let (d, r) = five();
    // Reference: an Alt click on the first rectangle's outline.
    let mut a = open(&d);
    hold(&mut a, pt(0., 5.), ALT);
    a.pointer_down(pt(0., 5.), false);
    a.pointer_up(pt(0., 5.), false, false);
    let want = sel(&a);
    // Same with 0.2 mm (< 3 px at any zoom of 25 % or more) of jitter.
    let mut b = open(&d);
    hold(&mut b, pt(0., 5.), ALT);
    b.pointer_down(pt(0., 5.), false);
    hold(&mut b, pt(0.2, 5.), ALT);
    assert!(
        legend(&b).is_empty(),
        "no lasso legend inside the dead zone"
    );
    b.pointer_up(pt(0.2, 5.), false, false);
    assert_eq!(sel(&b), want);
    assert_eq!(want, ids_of(&[r[0]]));
}

#[test]
fn acceptance_s4h2_tester_c18_escape_restores_exactly_and_clears_every_cue() {
    let (d, r) = five();
    let mut s = with_selected(&d, &r, &[0, 3]);
    let before = sel(&s);
    let _ = s.take_lasso_announcement();
    let steps = s.undo_len();
    let verts = [(25., -5.), (75., -5.), (75., 15.), (25., 15.), (30., 0.)];
    open_lasso(&mut s, &verts, ALT, ALT);
    assert_ne!(legend(&s), "", "legend while drawing");
    key(&mut s, "Escape");
    assert!(legend(&s).is_empty(), "legend vanishes with the key");
    assert_eq!(sel(&s), before, "selection untouched at once");
    finish(&mut s, (30., 0.));
    assert_eq!(sel(&s), before, "release after Escape changes nothing");
    assert_eq!(s.undo_len(), steps);
    assert_eq!(
        s.take_lasso_announcement(),
        "",
        "no sentence for a cancelled lasso"
    );
}

// ---- criterion 1 and the marquee, the Node tool ---------------------------------------------------------------

#[test]
fn acceptance_s4h2_tester_c1_alt_is_decided_at_the_press() {
    let (d, r) = five();
    // Alt after a plain press: still a box (Touch/Contain legend, not "objects").
    let mut s = open(&d);
    hold(&mut s, pt(-5., -5.), NONE);
    s.pointer_down(pt(-5., -5.), false);
    hold(&mut s, pt(40., 40.), ALT);
    let l = legend(&s);
    assert!(
        l.starts_with("Touch") || l.starts_with("Contain"),
        "box legend: {l}"
    );
    finish(&mut s, (40., 40.));
    // Alt pressed on an object (its outline): a lasso, never a move.
    let before = s.pack("0.1.0").unwrap();
    let mut s = open(&d);
    hold(&mut s, pt(0., 5.), ALT);
    s.pointer_down(pt(0., 5.), false);
    hold(&mut s, pt(-20., 40.), ALT);
    hold(&mut s, pt(-40., 60.), ALT);
    assert!(
        legend(&s).contains("object"),
        "lasso legend: {}",
        legend(&s)
    );
    finish(&mut s, (-40., 60.));
    assert_eq!(s.pack("0.1.0").unwrap(), before, "nothing moved");
    // Alt released mid-lasso stays a lasso.
    let mut s = open(&d);
    open_lasso(&mut s, &[(-5., -5.), (20., 40.)], ALT, NONE);
    assert!(legend(&s).contains("object"), "{}", legend(&s));
    finish(&mut s, (20., 40.));
    let _ = r;
}

#[test]
fn acceptance_s4h2_tester_marquee_touch_mode_still_selects_a_partly_covered_object() {
    let d = Document::new(1);
    let a = rect(&d, 0., 0., 20., 20.);
    // One direction touches (partial overlap selects), the other contains (it does not).
    let mut left_to_right = open(&d);
    left_to_right.pointer_hover(pt(10., -10.), false, false);
    left_to_right.pointer_down(pt(10., -10.), false);
    left_to_right.pointer_hover(pt(60., 10.), false, false);
    left_to_right.pointer_up(pt(60., 10.), false, false);
    let mut right_to_left = open(&d);
    right_to_left.pointer_hover(pt(60., -10.), false, false);
    right_to_left.pointer_down(pt(60., -10.), false);
    right_to_left.pointer_hover(pt(10., 10.), false, false);
    right_to_left.pointer_up(pt(10., 10.), false, false);
    let counts = (
        left_to_right.selected_object_count(),
        right_to_left.selected_object_count(),
    );
    assert!(
        counts == (1, 0) || counts == (0, 1),
        "touch vs contain: {counts:?}"
    );
    let touched = if counts.0 == 1 {
        &left_to_right
    } else {
        &right_to_left
    };
    assert_eq!(sel(touched), ids_of(&[a]));
}

#[test]
fn acceptance_s4h2_tester_node_tool_lasso_is_unchanged() {
    let d = Document::new(1);
    let _ = d.create_path(
        &corners(
            10,
            &[
                (150., 200.),
                (250., 200.),
                (250., 120.),
                (250., 280.),
                (400., 200.),
            ],
        ),
        false,
    );
    let mut s = Session::open(2, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1400., 1000.);
    s.set_tool(Tool::Node);
    gesture(
        &mut s,
        &[
            (100., 100.),
            (300., 100.),
            (300., 180.),
            (200., 180.),
            (200., 220.),
            (300., 220.),
            (300., 300.),
            (100., 300.),
        ],
        ALT,
        ALT,
        false,
    );
    assert_eq!(
        s.node_toolbar_state().selected_nodes,
        3,
        "Na, Nb, Nc; the notch node Nx stays out"
    );
}
