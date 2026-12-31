//! Tester acceptance cases for `specs/0166-stroke-burn`, written from the specification at the
//! core job level: the job built from a page, written as GRBL, read back by the tester's own reader
//! (`tester_grbl_0029`), so lengths, boxes and hatch areas are measured on the file.
//!
//! Covered here: criteria 7 (rectangle with a 2 mm miter stroke on Cut: Stroke, Both, Path),
//! 8 (round, butt and square caps of a 30 mm line), 9 (an item without a stroke burns nothing and
//! warns; Both burns its Path), 10 (taper with the
//! values Stroke, Path and Both given explicitly), 12 (hole loop before outer loop; four tabs on the
//! outer loop), 14 to 16 (Engrave kinds: hatch areas of 160, 400 and 560 mm2, hole not hatched,
//! traced loops on Engrave + Outline).
//!
//! Not covered here (no core seam; they need the session, the browser or the document layer):
//! criteria 1 (the canvas-versus-G-code proof), 4 to 6 and 13 (settings, own values, undo names),
//! 11 (Stroke to path move for move: the core takes the loops from the caller), 17 to 19 (views,
//! Toolpath, canvas, Frame), 20 to 21 (save, reopen, `format_version` 71), 22 (budgets, see
//! `stroke_burn_budget.rs` in `curvyo-editor-wasm/tests`), and criteria 9b and 7's Cut-out rows: the
//! session counts the dash warn (`plan.md` B8) and builds the Cut-out item from the strokes (the
//! core's Cut-out item has no stroke field), so they are in
//! `curvyo-editor-wasm/src/session/output/tests/burn_0166_tester.rs`.

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::similar_names,
    missing_docs
)]

mod job_fixtures;
mod tester_grbl_0029;

use std::sync::Arc;

use curvyo_document_core::{DashPattern, Length, LineCap, LineJoin, Markers, Point, Tolerance};
use curvyo_geometry_core::{
    Outline, StrokeShape, WidthPoint, WidthProfile, stroke_outline, variable_stroke_outline,
};
use curvyo_laser_core::job::{
    GateFacts, LeafOutline, LeafStroke, PlanCache, Timeline, build_job, gate, write,
};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::operations::OperationKind::{Cut, Engrave, EngraveOutline};
use curvyo_laser_core::settings::{Burn, CutLength, CutSettings, OperationOptions, TabCount};
use job_fixtures::{Page, leaf, line, own, own_engrave, plain, rect};
use tester_grbl_0029::{Kind, Program, Seg, read};

/// A point in mm.
type Pt = (f64, f64);
/// A bounding box (min x, min y, max x, max y) in mm.
type Bx = (f64, f64, f64, f64);

/// Lengths and positions, mm (criterion tolerance 0.01 mm, summed over a path).
const TOL: f64 = 0.02;
/// Positions of a piece's box, mm.
const POS: f64 = 0.01;

fn shape(width: f64, cap: LineCap, join: LineJoin) -> StrokeShape {
    StrokeShape {
        width: Length::from_mm(width),
        join,
        cap,
        dash: DashPattern::default(),
        markers: Markers::default(),
        dash_fit: false,
    }
}

fn loops_of(rings: &[Vec<curvyo_geometry_core::OffsetAnchor>]) -> Arc<[LeafOutline]> {
    rings
        .iter()
        .map(|ring| LeafOutline {
            anchors: ring
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect(),
            closed: true,
        })
        .collect()
}

/// The stroke loops of `outline` in `stroke`, the same kernel and tolerance Stroke to path uses.
fn stroke_of(outline: &LeafOutline, stroke: &StrokeShape) -> Arc<[LeafOutline]> {
    let out = stroke_outline(
        &[Outline::new(&outline.anchors, outline.closed)],
        stroke,
        Tolerance::from_mm(0.01),
    )
    .unwrap();
    loops_of(out.outlines())
}

/// The 30 mm line of criterion 10 with the taper (0 to 4 mm at the middle to 0): its centre line
/// and the closed loops of its variable stroke.
fn taper() -> (LeafOutline, Arc<[LeafOutline]>) {
    let centre = line(Point::new(10.0, 20.0), Point::new(40.0, 20.0));
    let profile = WidthProfile::new(
        vec![
            WidthPoint::new(1, 0.0, 0.0, false).unwrap(),
            WidthPoint::new(2, 0.5, 1.0, false).unwrap(),
            WidthPoint::new(3, 1.0, 0.0, false).unwrap(),
        ],
        false,
    )
    .unwrap();
    let out = variable_stroke_outline(
        Outline::new(&centre.anchors, false),
        &shape(4.0, LineCap::Butt, LineJoin::Miter),
        &profile,
        Tolerance::from_mm(0.01),
    )
    .unwrap();
    (centre, loops_of(out.outlines()))
}

/// A one-operation page of `kind` whose one item holds `outline`, with the item's stroke set to
/// `burn` and the stroke loops `loops` (None when the value burns the path only).
fn page_of(
    kind: OperationKind,
    settings: curvyo_laser_core::settings::SettingsRead,
    options: OperationOptions,
    outline: LeafOutline,
    burn: Burn,
    loops: Option<Arc<[LeafOutline]>>,
) -> Page {
    let mut page = Page::new();
    page.operation(kind, "Op 1", settings, options, vec![leaf(vec![outline])]);
    page.input.blocks[0].leaves[0].stroke = LeafStroke {
        burn,
        outlines: loops,
        damaged: false,
    };
    page
}

/// The options of tabs: count `count`, width `width` mm, the inner loops included.
fn tabs_options(count: u64, width: f64) -> OperationOptions {
    OperationOptions {
        cut: CutSettings {
            tab_count: TabCount::new(count).unwrap(),
            tab_width: CutLength::tab_of_mm(width).unwrap(),
            tab_skip_inner: false,
        },
        ..plain()
    }
}

/// The built job's measured output and the Checks lines (cause text and count).
struct Out {
    program: Program,
    issues: Vec<(String, usize)>,
}

fn run(page: &Page) -> Out {
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    let format = page.input.machine.values.output_format;
    let bytes = write(format, &built.job);
    let program = read(&bytes.unwrap()).unwrap();
    let timeline = Timeline::of(&built.job);
    let checks = gate(&page.input, &built, &timeline, &GateFacts::default());
    let issues = checks
        .issues
        .iter()
        .map(|i| (format!("{:?}", i.cause), i.count))
        .collect();
    Out { program, issues }
}

/// The bed height of the fixture page (400 x 300 mm, bottom-left origin): the GRBL file measures y
/// up from the bottom, so y is mirrored back to the document's y, which runs down.
const BED_H: f64 = 300.0;

fn mm(p: (i64, i64)) -> Pt {
    (p.0 as f64 / 1000.0, BED_H - p.1 as f64 / 1000.0)
}

fn dist(a: Pt, b: Pt) -> f64 {
    libm::hypot(a.0 - b.0, a.1 - b.1)
}

fn burn_total(p: &Program) -> f64 {
    p.segs
        .iter()
        .filter(|s| s.kind == Kind::Burn)
        .map(Seg::length_mm)
        .sum()
}

/// Consecutive burn moves, split at every travel move (file order).
fn chunks(p: &Program) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    for s in &p.segs {
        if s.kind == Kind::Burn {
            if cur.is_empty() {
                cur.push(mm(s.from));
            }
            cur.push(mm(s.to));
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The pieces of the file: chunks, with a last chunk that wraps onto the first joined to it (a
/// closed path that starts inside a run is burnt as two runs with no gap between them).
fn pieces(p: &Program) -> Vec<Vec<Pt>> {
    let mut c = chunks(p);
    if c.len() >= 2 && dist(*c[c.len() - 1].last().unwrap(), c[0][0]) <= 0.001 {
        let last = c.pop().unwrap();
        let mut joined = last;
        joined.extend_from_slice(&c[0][1..]);
        c[0] = joined;
    }
    c
}

fn bbox(c: &[Pt]) -> Bx {
    let mut b = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in c {
        b.0 = b.0.min(q.0);
        b.1 = b.1.min(q.1);
        b.2 = b.2.max(q.0);
        b.3 = b.3.max(q.1);
    }
    b
}

fn is_closed(c: &[Pt]) -> bool {
    dist(c[0], *c.last().unwrap()) <= 0.01
}

fn box_is(b: Bx, want: Bx) -> bool {
    (b.0 - want.0).abs() <= POS
        && (b.1 - want.1).abs() <= POS
        && (b.2 - want.2).abs() <= POS
        && (b.3 - want.3).abs() <= POS
}

fn has_box(pieces: &[Vec<Pt>], want: Bx) -> bool {
    pieces.iter().any(|c| box_is(bbox(c), want))
}

/// The 2 mm miter stroke of the 20 x 20 mm square at (20, 20): outer box 19..41, inner 21..39.
const OUTER22: Bx = (19.0, 19.0, 41.0, 41.0);
const INNER18: Bx = (21.0, 21.0, 39.0, 39.0);
const SQUARE20: Bx = (20.0, 20.0, 40.0, 40.0);

fn square() -> LeafOutline {
    rect(20.0, 20.0, 20.0, 20.0)
}

fn miter2() -> StrokeShape {
    shape(2.0, LineCap::Butt, LineJoin::Miter)
}

// ---- criterion 7: a 20 x 20 mm rectangle with a 2 mm miter stroke on Cut -----------------------

#[test]
fn c7_cut_stroke_burns_the_outer_22_and_inner_18_loops_not_the_20_path() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        square(),
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    let p = &out.program;
    let closed = pieces(p);
    assert_eq!(
        closed.len(),
        2,
        "Stroke burns two closed loops, got {}",
        closed.len()
    );
    assert!(
        has_box(&closed, OUTER22),
        "outer 22 x 22 mm loop missing: {:?}",
        closed.iter().map(|c| bbox(c)).collect::<Vec<_>>()
    );
    assert!(has_box(&closed, INNER18), "inner 18 x 18 mm loop missing");
    assert!(
        !has_box(&closed, SQUARE20),
        "the 20 x 20 mm path must not burn with Stroke"
    );
    assert!(
        (burn_total(p) - 160.0).abs() <= TOL,
        "burn length 88 + 72 = 160 mm, got {}",
        burn_total(p)
    );
}

#[test]
fn c7_cut_both_burns_outer_inner_and_the_path() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        square(),
        Burn::Both,
        Some(loops),
    );
    let out = run(&page);
    let closed = pieces(&out.program);
    assert_eq!(
        closed.len(),
        3,
        "Both burns three closed loops, got {}",
        closed.len()
    );
    assert!(has_box(&closed, OUTER22) && has_box(&closed, INNER18) && has_box(&closed, SQUARE20));
    assert!(
        (burn_total(&out.program) - 240.0).abs() <= TOL,
        "80 + 160 = 240 mm, got {}",
        burn_total(&out.program)
    );
}

#[test]
fn c7_cut_path_burns_only_the_20_mm_square() {
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        square(),
        Burn::Path,
        None,
    );
    let out = run(&page);
    let closed = pieces(&out.program);
    assert_eq!(closed.len(), 1, "Path burns one loop, got {}", closed.len());
    assert!(has_box(&closed, SQUARE20));
    assert!(
        (burn_total(&out.program) - 80.0).abs() <= TOL,
        "80 mm, got {}",
        burn_total(&out.program)
    );
}

/// Criterion 12: the hole loop runs before the outer loop (`0029` criterion 22).
#[test]
fn c12_stroke_inner_loop_runs_before_the_outer_loop() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        square(),
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    let closed = pieces(&out.program);
    let inner = closed.iter().position(|c| box_is(bbox(c), INNER18));
    let outer = closed.iter().position(|c| box_is(bbox(c), OUTER22));
    assert!(
        inner.is_some() && outer.is_some() && inner < outer,
        "inner loop index {inner:?} must precede outer {outer:?}"
    );
}

// ---- criterion 8: caps of an open 30 mm line with a 2 mm stroke, Stroke --------------------------

fn line_stroke_length(cap: LineCap) -> (usize, f64) {
    let centre = line(Point::new(10.0, 20.0), Point::new(40.0, 20.0));
    let stroke = shape(2.0, cap, LineJoin::Round);
    let loops = stroke_of(&centre, &stroke);
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        centre,
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    (pieces(&out.program).len(), burn_total(&out.program))
}

#[test]
fn c8_round_cap_line_is_one_stadium_of_66_28_mm() {
    let (n, len) = line_stroke_length(LineCap::Round);
    assert_eq!(n, 1, "one closed stadium, got {n} pieces");
    let want = 2.0 * 30.0 + 2.0 * std::f64::consts::PI;
    assert!(
        (len - want).abs() <= 0.05,
        "2 x 30 + 2 pi = {want:.2} mm, got {len:.3}"
    );
}

#[test]
fn c8_butt_cap_line_is_64_mm() {
    let (n, len) = line_stroke_length(LineCap::Butt);
    assert_eq!(n, 1);
    assert!(
        (len - 64.0).abs() <= 0.05,
        "2 x 30 + 2 x 2 = 64 mm, got {len:.3}"
    );
}

#[test]
fn c8_square_cap_line_is_the_68_mm_rectangle() {
    let (n, len) = line_stroke_length(LineCap::Square);
    assert_eq!(n, 1);
    assert!(
        (len - 68.0).abs() <= 0.05,
        "32 x 2 mm rectangle = 68 mm, got {len:.3}"
    );
}

// ---- criterion 9: an item without a stroke burns nothing under Stroke and warns -----------------

#[test]
fn c9_item_without_stroke_under_stroke_burns_nothing_and_warns_once() {
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        square(),
        Burn::Stroke,
        None,
    );
    let out = run(&page);
    assert!(
        burn_total(&out.program) < 0.01,
        "no stroke, nothing burns; got {} mm",
        burn_total(&out.program)
    );
    assert_eq!(
        out.issues.len(),
        1,
        "one Checks line for one item without a stroke; Checks: {:?}",
        out.issues
    );
    assert_eq!(out.issues[0].1, 1, "the count is 1 item");
}

#[test]
fn c9_item_without_stroke_under_both_burns_its_path() {
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        square(),
        Burn::Both,
        None,
    );
    let out = run(&page);
    assert!(
        (burn_total(&out.program) - 80.0).abs() <= TOL,
        "Both burns the path of an item without a stroke: 80 mm, got {}",
        burn_total(&out.program)
    );
}

// ---- criterion 10: the 30 mm taper, Burns given explicitly -------------------------------------

#[test]
fn c10_taper_with_path_burns_the_centre_line_only() {
    let (centre, loops) = taper();
    let _ = loops;
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        centre,
        Burn::Path,
        None,
    );
    let out = run(&page);
    let all = pieces(&out.program);
    assert_eq!(all.len(), 1, "one centre line, got {}", all.len());
    assert!(!is_closed(&all[0]), "the centre line is open");
    let b = bbox(&all[0]);
    assert!(
        (b.0 - 10.0).abs() <= POS && (b.2 - 40.0).abs() <= POS,
        "x 10..40, got {b:?}"
    );
    assert!(
        b.3 - b.1 <= POS,
        "a centre line has no height, got {}",
        b.3 - b.1
    );
    assert!((burn_total(&out.program) - 30.0).abs() <= TOL);
}

#[test]
fn c10_taper_with_stroke_burns_one_closed_outline_of_the_taper() {
    let (centre, loops) = taper();
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        centre,
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    let all = pieces(&out.program);
    assert_eq!(all.len(), 1, "one closed outline, got {}", all.len());
    assert!(is_closed(&all[0]), "the stroke outline is closed");
    let b = bbox(&all[0]);
    assert!(
        (b.0 - 10.0).abs() <= 0.05 && (b.2 - 40.0).abs() <= 0.05,
        "x 10..40, got {b:?}"
    );
    assert!(
        (b.3 - b.1 - 4.0).abs() <= 0.05,
        "widest 4 mm, got {}",
        b.3 - b.1
    );
}

#[test]
fn c10_taper_with_both_burns_the_outline_and_the_centre_line() {
    let (centre, loops) = taper();
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        plain(),
        centre,
        Burn::Both,
        Some(loops),
    );
    let out = run(&page);
    let all = pieces(&out.program);
    assert_eq!(all.len(), 2, "outline and centre line, got {}", all.len());
    assert_eq!(all.iter().filter(|c| is_closed(c)).count(), 1);
    assert_eq!(all.iter().filter(|c| !is_closed(c)).count(), 1);
}

// ---- criterion 12: four tabs on the outer loop of a stroke ---------------------------------

/// Gaps of the file: laser-off travel between two burnt moves of at least 0.05 mm.
fn gaps(p: &Program) -> Vec<(Pt, Pt)> {
    let s = &p.segs;
    let mut out = Vec::new();
    for i in 1..s.len().saturating_sub(1) {
        let (before, mid, after) = (s[i - 1], s[i], s[i + 1]);
        if mid.kind == Kind::Travel
            && before.kind == Kind::Burn
            && after.kind == Kind::Burn
            && mid.length_mm() >= 0.05
        {
            out.push((mm(mid.from), mm(mid.to)));
        }
    }
    out
}

#[test]
fn c12_four_tabs_on_the_outer_stroke_loop_make_four_2_mm_gaps() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        Cut,
        own(Cut, 80.0, 600, 1),
        tabs_options(4, 2.0),
        square(),
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    let on_outer: Vec<_> = gaps(&out.program)
        .into_iter()
        .filter(|(a, b)| (dist(*a, *b) - 2.0).abs() <= 0.005)
        .filter(|(a, b)| {
            let m = (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1));
            let inside =
                m.0 >= 19.0 - POS && m.0 <= 41.0 + POS && m.1 >= 19.0 - POS && m.1 <= 41.0 + POS;
            let edge = (m.0 - 19.0).abs() <= POS
                || (m.0 - 41.0).abs() <= POS
                || (m.1 - 19.0).abs() <= POS
                || (m.1 - 41.0).abs() <= POS;
            inside && edge
        })
        .collect();
    assert_eq!(
        on_outer.len(),
        4,
        "four tabs on the outer 22 mm loop, got {}",
        on_outer.len()
    );
}

// ---- criteria 14 to 16: the Engrave kinds --------------------------------------------------

/// The hatch area of a job: burnt length times the interval (0.1 mm), in mm2.
fn hatch_area(p: &Program) -> f64 {
    burn_total(p) * 0.1
}

/// Whether any burn move's midpoint lies strictly inside the 18 x 18 mm hole (21..39).
fn burns_into_hole(p: &Program) -> bool {
    p.segs.iter().filter(|s| s.kind == Kind::Burn).any(|s| {
        let a = mm(s.from);
        let b = mm(s.to);
        let m = (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1));
        m.0 > 21.0 + POS && m.0 < 39.0 - POS && m.1 > 21.0 + POS && m.1 < 39.0 - POS
    })
}

#[test]
fn c14_engrave_stroke_hatches_the_160_mm2_band_and_not_the_hole() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        Engrave,
        own_engrave(Engrave, 80.0, 600, 0.1),
        plain(),
        square(),
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    let area = hatch_area(&out.program);
    assert!(
        (area - 160.0).abs() <= 160.0 * 0.02,
        "hatch length x interval = 160 mm2 within 2 %, got {area:.2}"
    );
    assert!(
        !burns_into_hole(&out.program),
        "no hatch line may cross the 18 x 18 mm hole"
    );
}

#[test]
fn c14_engrave_path_still_hatches_the_400_mm2_square() {
    let page = page_of(
        Engrave,
        own_engrave(Engrave, 80.0, 600, 0.1),
        plain(),
        square(),
        Burn::Path,
        None,
    );
    let out = run(&page);
    let area = hatch_area(&out.program);
    assert!(
        (area - 400.0).abs() <= 400.0 * 0.02,
        "Path hatches the 400 mm2 square, got {area:.2}"
    );
}

#[test]
fn c15_engrave_both_hatches_fill_and_stroke_without_merging() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        Engrave,
        own_engrave(Engrave, 80.0, 600, 0.1),
        plain(),
        square(),
        Burn::Both,
        Some(loops),
    );
    let out = run(&page);
    let area = hatch_area(&out.program);
    assert!(
        (area - 560.0).abs() <= 560.0 * 0.02,
        "400 + 160 = 560 mm2 within 2 % (two hatches, overlap burns twice), got {area:.2}"
    );
}

#[test]
fn c16_engrave_outline_with_stroke_traces_the_22_and_18_loops() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        EngraveOutline,
        own_engrave(EngraveOutline, 80.0, 600, 0.1),
        plain(),
        square(),
        Burn::Stroke,
        Some(loops),
    );
    let out = run(&page);
    let closed = pieces(&out.program);
    assert!(has_box(&closed, OUTER22), "outer 22 mm loop traced");
    assert!(has_box(&closed, INNER18), "inner 18 mm loop traced");
    assert!(
        !has_box(&closed, SQUARE20),
        "the 20 mm path is not traced with Stroke"
    );
}

#[test]
fn c16_engrave_outline_with_both_also_traces_the_20_mm_path() {
    let loops = stroke_of(&square(), &miter2());
    let page = page_of(
        EngraveOutline,
        own_engrave(EngraveOutline, 80.0, 600, 0.1),
        plain(),
        square(),
        Burn::Both,
        Some(loops),
    );
    let out = run(&page);
    let closed = pieces(&out.program);
    assert!(
        has_box(&closed, SQUARE20),
        "the 20 mm path loop is traced with Both"
    );
    assert!(has_box(&closed, OUTER22) && has_box(&closed, INNER18));
}
