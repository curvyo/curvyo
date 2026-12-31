//! Thread CPU time of selecting texts together with other objects and grouping them
//! (`specs/0176-performance-interaction` criterion 5): a generated document of the default size of
//! Frage PERF-PROJECT (500 objects, about 50 000 nodes, 24 of them texts), the selection made
//! through the entry points of the UI (rubber band, Shift+rubber band, Ctrl+A, Ctrl+G). The test
//! prints the table of `docs/guides/editor-performance.md` ("Selecting texts and grouping them") and asserts
//! the budgets of criterion 6: the frame after a selection of 24 texts and 100 outlines at most
//! 16 ms, Group at most 50 ms and, with the read kept across the commit, at most 10 ms for the
//! 124 objects; and the release of a drag of all 500 at most 50 ms (criteria 8 and 14). Release
//! build:
//!
//! ```text
//! cargo nextest run --release --profile nightly --workspace --no-capture \
//!     -E 'package(curvyo-editor-wasm) & test(/^selection_text_cpu_time::/)'
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    missing_docs
)]

mod cpu_time;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{
    Affine, AnchorId, AnchorKind, Document, FontKind, FontRef, Length, ObjectSnapshot, Point,
    TextLayoutValues, Timestamp, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{EscapeStep, KeyInput, Session, Tool};
use curvyo_ui_core::{FontBlock, TextInput};
use serde_json::Value;

const TEXTS: usize = 24;
const OTHERS_SELECTED: usize = 100;
const OTHERS: usize = 476;
const NODES_PER_PATH: u64 = 105;
const RUNS: usize = 5;
/// Group of the 24 texts and 100 outlines: what the read kept across the commit reaches, with
/// headroom (`docs/guides/editor-performance.md`).
const GROUP_BUDGET_MS: f64 = 10.0;
/// The release of a drag of all 500 objects: criterion 8, tightened from 294 ms by criterion 14
/// once a move writes one placement per path (ADR s5nn; about 10 ms measured).
const DROP_ALL_BUDGET_MS: f64 = 50.0;

static NOW: AtomicU64 = AtomicU64::new(1_990_000_000);

fn clock() -> Timestamp {
    Timestamp::from_secs(NOW.fetch_add(3, Ordering::SeqCst))
}

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn key(s: &mut Session, k: &str, ctrl: bool) {
    let _ = s.key_down(KeyInput {
        key: k,
        ctrl,
        ..KeyInput::default()
    });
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

fn load_fonts(s: &mut Session) {
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
}

fn with_fonts(mut s: Session) -> Session {
    s.set_clock(clock);
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list_with_kinds(FontBlock::Included, included_faces(), Vec::new());
    load_fonts(&mut s);
    s
}

/// The face the Text tool picks by default, as a reference a generated text can carry.
fn default_font() -> FontRef {
    let mut s = with_fonts(Session::new(79));
    s.set_tool(Tool::Text);
    s.pointer_hover(pt(10.0, 10.0), false, false);
    s.pointer_down(pt(10.0, 10.0), false);
    s.pointer_up(pt(10.0, 10.0), false, false);
    assert!(s.text_editing());
    s.text_input(TextInput::Insert("A".to_owned()));
    load_fonts(&mut s);
    assert_eq!(s.escape(), EscapeStep::ClearedState);
    let doc = unpack(77, &s.pack("0.1.0").unwrap()).unwrap();
    doc.object_ids()
        .into_iter()
        .find_map(|id| match doc.object(id) {
            Some(ObjectSnapshot::Text(t)) => Some(t.font),
            _ => None,
        })
        .unwrap()
}

/// A closed outline of `NODES_PER_PATH` smooth nodes around `centre`.
fn ring(document: &Document, first_anchor: u64, centre: Point, radius: f64) {
    let anchors: Vec<_> = (0..NODES_PER_PATH)
        .map(|n| {
            let angle = std::f64::consts::TAU * n as f64 / NODES_PER_PATH as f64;
            let r = radius * (1.0 + 0.1 * libm::sin(angle * 7.0));
            let handle = Vec2::new(-libm::sin(angle) * 0.05, libm::cos(angle) * 0.05);
            curvyo_document_core::NewAnchor {
                id: AnchorId::new(1, first_anchor + n),
                point: Point::new(
                    centre.x + r * libm::cos(angle),
                    centre.y + r * libm::sin(angle),
                ),
                handle_in: Vec2::new(-handle.x, -handle.y),
                handle_out: handle,
                kind: AnchorKind::Asymmetric,
            }
        })
        .collect();
    let _ = document.create_path(&anchors, true);
}

/// 24 texts in a column at x 0 (12 mm apart), 100 outlines in a block at x 100 to 180, 376 more
/// outlines in a block at x 200 to 440: 500 objects, about 50 000 nodes, everything inside 450 x
/// 300 mm.
fn project(font: &FontRef, texts: usize) -> Vec<u8> {
    let document = Document::new(1);
    for i in 0..texts {
        document
            .create_text(
                &format!("Label {i:02}"),
                font,
                Length::from_mm(8.0),
                Affine::new(1.0, 0.0, 0.0, 1.0, 0.0, 12.0 * i as f64 + 10.0),
                &TextLayoutValues::DEFAULT,
            )
            .unwrap();
    }
    let mut anchor = 0;
    for n in 0..OTHERS_SELECTED {
        let (c, r) = ((n % 10) as f64, (n / 10) as f64);
        ring(&document, anchor, pt(104.0 + 8.0 * c, 4.0 + 8.0 * r), 3.0);
        anchor += NODES_PER_PATH;
    }
    for n in 0..OTHERS - OTHERS_SELECTED {
        let (c, r) = ((n % 25) as f64, (n / 25) as f64);
        ring(&document, anchor, pt(204.0 + 10.0 * c, 4.0 + 10.0 * r), 4.0);
        anchor += NODES_PER_PATH;
    }
    pack(&document, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> Session {
    let mut s = Session::open(2, bytes).unwrap();
    s.set_clock(clock);
    s.set_font_list_with_kinds(FontBlock::Included, included_faces(), Vec::new());
    s.show_default_view();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    load_fonts(&mut s);
    s
}

/// One frame as the host draws it, the GPU upload left out.
fn frame(s: &mut Session) -> Duration {
    cpu_time_of(|| {
        let mut list = s.frame_draw_list();
        let _ = s.frame_images(&mut list);
        list.triangle_count()
    })
    .1
}

/// What the panels read after a selection change.
fn panels(s: &Session) -> Duration {
    cpu_time_of(|| {
        let _ = s.select_bar_state();
        let _ = s.style_scope();
    })
    .1
}

fn rubber_band(s: &mut Session, a: Point, b: Point, shift: bool) -> Duration {
    cpu_time_of(|| {
        s.pointer_hover(a, shift, false);
        s.pointer_down(a, shift);
        s.pointer_hover(b, shift, false);
        s.pointer_up(b, shift, false);
    })
    .1
}

/// The ms of each step of one run.
#[derive(Default, Clone, Copy)]
struct Run {
    /// The selection change itself: the gesture (press, move, release) or Ctrl+A.
    change: f64,
    /// The first frame after it (selection box, handles, text boxes) minus a frame at rest.
    first_frame: f64,
    /// The second frame after it (anything cached by the first is warm).
    second_frame: f64,
    /// `select_bar_state` and `style_scope`, read by the panels.
    panels: f64,
    /// Ctrl+G.
    group: f64,
    /// The first frame after Group.
    group_frame: f64,
    /// The first frame after the selection change, whole.
    frame: f64,
    /// The release of a drag of the selection by 5 mm (the move's commit).
    drop: f64,
}

#[derive(Clone, Copy)]
enum Case {
    /// `k` texts by rubber band, then the 100 outlines added by Shift+rubber band.
    Texts(usize),
    /// Ctrl+A: 500 objects, every text among them.
    SelectAll,
}

fn run(bytes: &[u8], case: Case) -> Run {
    let mut s = opened(bytes);
    // Warm: the first frames decode, shape and tessellate everything once.
    let _ = frame(&mut s);
    let rest = frame(&mut s);
    let mut out = Run::default();
    let expected = match case {
        Case::Texts(k) => {
            if k > 0 {
                let a = pt(-5.0, -20.0);
                let b = pt(60.0, 12.0 * k as f64 + 9.0);
                let _ = rubber_band(&mut s, a, b, false);
                assert_eq!(s.selected_object_count(), k, "the band catches {k} texts");
            }
            // The step that is measured: the 100 outlines join the k texts.
            out.change = ms(rubber_band(&mut s, pt(100.0, 0.0), pt(185.0, 85.0), k > 0));
            k + OTHERS_SELECTED
        }
        Case::SelectAll => {
            out.change = ms(cpu_time_of(|| key(&mut s, "a", true)).1);
            TEXTS + OTHERS
        }
    };
    assert_eq!(s.selected_object_count(), expected);
    let first = frame(&mut s);
    out.frame = ms(first);
    out.first_frame = ms(first.saturating_sub(rest));
    out.second_frame = ms(frame(&mut s).saturating_sub(rest));
    out.panels = ms(panels(&s));
    out.group = ms(cpu_time_of(|| key(&mut s, "g", true)).1);
    assert_eq!(s.selected_object_count(), expected, "the group's leaves");
    out.group_frame = ms(frame(&mut s).saturating_sub(rest));
    out.drop = ms(drag_drop(&mut s));
    assert_eq!(
        s.selected_object_count(),
        expected,
        "the drag keeps the selection"
    );
    out
}

/// A drag of the selection by its first outline's right-most node, 5 mm to the right in 5 steps;
/// the release, which commits the move, is measured.
fn drag_drop(s: &mut Session) -> Duration {
    let (from, to) = (pt(107.0, 4.0), pt(112.0, 4.0));
    let before = s.undo_len();
    s.pointer_hover(from, false, false);
    s.pointer_down(from, false);
    for step in 1..=5 {
        s.pointer_hover(pt(107.0 + f64::from(step), 4.0), false, false);
    }
    let drop = cpu_time_of(|| s.pointer_up(to, false, false)).1;
    assert_eq!(s.undo_len(), before + 1, "the drag moved the selection");
    drop
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
fn the_cost_of_selecting_texts_and_grouping_them() {
    let font = default_font();
    let bytes = project(&font, TEXTS);
    let bytes_without_texts = project(&font, 0);
    let doc = unpack(1, &bytes).unwrap();
    let objects = doc.object_ids().len();
    assert_eq!(objects, TEXTS + OTHERS, "500 objects");
    println!(
        "document: {objects} objects ({TEXTS} texts), {} nodes, {RUNS} runs per row, median, \
         thread CPU ms (frame 1, 2 and G over a frame at rest; frame = the first \
         frame after the selection, whole; drop = release of a 5 mm drag of the group)",
        OTHERS as u64 * NODES_PER_PATH
    );
    println!(
        "{:<36} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "selection", "change", "frame 1", "frame 2", "panels", "Ctrl+G", "frame", "frame", "drop"
    );
    let mut budget = None;
    let mut drop_all = f64::INFINITY;
    let cases = [
        ("100 outlines, no text", Case::Texts(0)),
        ("1 text + 100 outlines", Case::Texts(1)),
        ("10 texts + 100 outlines", Case::Texts(10)),
        ("24 texts + 100 outlines", Case::Texts(TEXTS)),
        ("Ctrl+A (24 texts + 476 outlines)", Case::SelectAll),
    ];
    for (name, case) in cases {
        let runs: Vec<Run> = (0..RUNS).map(|_| run(&bytes, case)).collect();
        let m = |f: fn(&Run) -> f64| median(runs.iter().map(f).collect());
        println!(
            "{name:<36} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1}",
            m(|r| r.change),
            m(|r| r.first_frame),
            m(|r| r.second_frame),
            m(|r| r.panels),
            m(|r| r.group),
            m(|r| r.group_frame),
            m(|r| r.frame),
            m(|r| r.drop),
        );
        // A debug build checks no time (`.config/nextest.toml`); the release run of the
        // performance job does.
        assert!(
            cfg!(debug_assertions) || m(|r| r.group) <= 50.0,
            "{name}: Group costs at most 50 ms (criterion 6)"
        );
        if matches!(case, Case::Texts(TEXTS)) {
            budget = Some((m(|r| r.change + r.frame), m(|r| r.group)));
        }
        if matches!(case, Case::SelectAll) {
            drop_all = m(|r| r.drop);
        }
    }
    assert!(
        cfg!(debug_assertions) || drop_all <= DROP_ALL_BUDGET_MS,
        "the drop of all 500 objects costs {drop_all:.1} ms, at most {DROP_ALL_BUDGET_MS} \
         (criteria 8 and 14)"
    );
    let (selection, group) = budget.unwrap();
    assert!(
        cfg!(debug_assertions) || selection <= 16.0,
        "the selection of 24 texts and 100 outlines and its first frame cost {selection:.1} ms, \
         at most 16 (criterion 6)"
    );
    assert!(
        cfg!(debug_assertions) || group <= GROUP_BUDGET_MS,
        "Group of 124 objects costs {group:.1} ms, at most {GROUP_BUDGET_MS} (criterion 6)"
    );

    // Where the Ctrl+G time goes: the same group written to a bare document (no session), and the
    // session's availability check, for 24 texts + 100 outlines.
    let mut doc_only = Vec::new();
    let mut availability = Vec::new();
    let mut no_texts = Vec::new();
    for _ in 0..RUNS {
        let mut s = opened(&bytes_without_texts);
        let _ = frame(&mut s);
        let _ = rubber_band(&mut s, pt(100.0, 0.0), pt(185.0, 85.0), false);
        assert_eq!(s.selected_object_count(), OTHERS_SELECTED);
        no_texts.push(ms(cpu_time_of(|| key(&mut s, "g", true)).1));
        let doc = unpack(1, &bytes).unwrap();
        let ids: Vec<_> = doc
            .object_ids()
            .into_iter()
            .take(TEXTS + OTHERS_SELECTED)
            .collect();
        // The first call after opening reads the lazily loaded snapshot; the group is measured
        // after one read, as a session has made one.
        let _ = doc.object_ids();
        doc_only.push(ms(cpu_time_of(|| doc.group_objects(&ids).unwrap()).1));
        let mut s = opened(&bytes);
        let _ = frame(&mut s);
        let _ = rubber_band(
            &mut s,
            pt(-5.0, -20.0),
            pt(60.0, 12.0 * TEXTS as f64 + 9.0),
            false,
        );
        let _ = rubber_band(&mut s, pt(100.0, 0.0), pt(185.0, 85.0), true);
        availability.push(ms(cpu_time_of(|| s.grouping_availability()).1));
    }
    println!(
        "Ctrl+G split (24 texts + 100 outlines): Document::group_objects alone {:.1}, \
         grouping_availability {:.1}; \
         Ctrl+G of 100 outlines in the same document without its 24 texts {:.1}",
        median(doc_only),
        median(availability),
        median(no_texts)
    );
}
