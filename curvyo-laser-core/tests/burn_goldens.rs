//! The Burns goldens of `specs/0166-stroke-burn` (criteria 7, 8, 10, 12, 14 to 16): the stroke loops
//! come from the geometry-core kernel with the shape and tolerance Stroke to path uses (0.01 mm,
//! `adrs.md` B12); each file is `write(GRBL, job)`, built twice and compared byte for byte, and
//! its burnt pieces are measured. `CURVYO_UPDATE_GOLDEN=1` rewrites the files; review the diff.

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::assert_is_empty
)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write;
use std::path::PathBuf;
use std::sync::Arc;

use curvyo_document_core::{
    DashPattern, Length, LineCap, LineJoin, Markers, Point, Tolerance, Vec2,
};
use curvyo_geometry_core::{
    Outline, StrokeShape, WidthPoint, WidthProfile, stroke_outline, variable_stroke_outline,
};
use curvyo_laser_core::job::{
    JobInput, LeafOutline, LeafStroke, MoveKind, PlanCache, PointUm, build_job,
};
use curvyo_laser_core::operations::OperationKind::{Cut, CutOut, Engrave, EngraveOutline, Score};
use curvyo_laser_core::settings::{Burn, CutLength, CutSettings, OperationOptions, Role, TabCount};
use job_fixtures::{Page, leaf, line, own, plain, rect, settings};
use serde_json::json;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/output/grbl")
}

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

fn loops(rings: &[Vec<curvyo_geometry_core::OffsetAnchor>]) -> Arc<[LeafOutline]> {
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

/// The stroke loops of `outline` in `stroke`, as Stroke to path makes them.
fn stroke_of(outline: &LeafOutline, stroke: &StrokeShape) -> Arc<[LeafOutline]> {
    let out = stroke_outline(
        &[Outline::new(&outline.anchors, outline.closed)],
        stroke,
        Tolerance::from_mm(0.01),
    )
    .unwrap();
    loops(out.outlines())
}

/// The 30 mm Taper both line of criterion 1 (4 mm at the widest), its centre line and loops.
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
    (centre, loops(out.outlines()))
}

/// A one-operation page of `kind` holding `outline` with `burn` and its stroke loops `loops`.
fn page_of(
    kind: curvyo_laser_core::operations::OperationKind,
    options: OperationOptions,
    outline: LeafOutline,
    burn: Burn,
    loops: Arc<[LeafOutline]>,
) -> Page {
    let mut page = Page::new();
    page.operation(
        kind,
        "Cut 1",
        own(kind, 80.0, 600, 1),
        options,
        vec![leaf(vec![outline])],
    );
    page.input.blocks[0].leaves[0].stroke = LeafStroke {
        burn,
        outlines: burn.stroke().then_some(loops),
        damaged: false,
    };
    page
}

/// The golden `name` of `input`; the burnt pieces (each run of burn moves) in µm.
fn golden(name: &str, input: &JobInput) -> Vec<Vec<PointUm>> {
    let built = build_job(input, &[], &mut PlanCache::default());
    let format = input.machine.values.output_format;
    let bytes = write(format, &built.job);
    let again = write(
        format,
        &build_job(input, &[], &mut PlanCache::default()).job,
    );
    assert_eq!(bytes, again, "two exports are byte-identical");
    let path = dir().join(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    let stored = std::fs::read(&path).unwrap_or_else(|_| panic!("missing golden {name}"));
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        String::from_utf8(stored).unwrap(),
        "{name} differs"
    );
    pieces(&built.job)
}

fn pieces(job: &curvyo_laser_core::job::Job) -> Vec<Vec<PointUm>> {
    let mut out: Vec<Vec<PointUm>> = Vec::new();
    let mut open = false;
    for (at, m) in job.moves.iter().enumerate() {
        if matches!(m.kind, MoveKind::Burn { .. }) {
            if !open {
                out.push(vec![at.checked_sub(1).map_or(m.to, |b| job.moves[b].to)]);
                open = true;
            }
            out.last_mut().unwrap().push(m.to);
        } else {
            open = false;
        }
    }
    out
}

fn length_mm(piece: &[PointUm]) -> f64 {
    piece.windows(2).map(|w| w[0].distance_mm(w[1])).sum()
}

/// The box of a piece in mm: (width, height).
fn size_mm(piece: &[PointUm]) -> (f64, f64) {
    let xs = piece.iter().map(|p| p.x);
    let ys = piece.iter().map(|p| p.y);
    let w = xs.clone().max().unwrap() - xs.min().unwrap();
    let h = ys.clone().max().unwrap() - ys.min().unwrap();
    #[allow(clippy::cast_precision_loss)]
    (w as f64 / 1000.0, h as f64 / 1000.0)
}

fn sizes(pieces: &[Vec<PointUm>]) -> Vec<(f64, f64)> {
    let mut out: Vec<_> = pieces.iter().map(|p| size_mm(p)).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= 0.01 && (a.1 - b.1).abs() <= 0.01
}

fn square_page(kind: curvyo_laser_core::operations::OperationKind, burn: Burn) -> Page {
    let square = rect(10.0, 10.0, 20.0, 20.0);
    let loops = stroke_of(&square, &shape(2.0, LineCap::Butt, LineJoin::Miter));
    page_of(kind, plain(), square, burn, loops)
}

/// Criterion 7: Stroke cuts the 22 and 18 mm squares (inner first), Both adds the 20 mm one.
#[test]
fn criterion_7_a_stroked_square_cuts_its_two_stroke_loops() {
    let stroke = golden(
        "burn_stroke_cut_rect.gcode",
        &square_page(Cut, Burn::Stroke).input,
    );
    assert_eq!(stroke.len(), 2, "{stroke:?}");
    assert!(near(size_mm(&stroke[0]), (18.0, 18.0)), "the hole first");
    assert!(near(size_mm(&stroke[1]), (22.0, 22.0)));
    let both = golden(
        "burn_both_cut_rect.gcode",
        &square_page(Cut, Burn::Both).input,
    );
    let got = sizes(&both);
    assert_eq!(got.len(), 3, "{got:?}");
    for (have, want) in got.iter().zip([18.0, 20.0, 22.0]) {
        assert!(near(*have, (want, want)), "{got:?}");
    }
    let path = pieces(
        &build_job(
            &square_page(Cut, Burn::Path).input,
            &[],
            &mut PlanCache::default(),
        )
        .job,
    );
    assert_eq!(path.len(), 1);
    assert!(near(size_mm(&path[0]), (20.0, 20.0)));
}

/// Criterion 7, Cut-out: the one outer contour of the stroke's area, never the inner loop; with
/// Both the outer contour of the union, also 22 mm.
#[test]
fn criterion_7_a_cut_out_with_stroke_cuts_the_outer_contour_only() {
    let square = rect(10.0, 10.0, 20.0, 20.0);
    let loops = stroke_of(&square, &shape(2.0, LineCap::Butt, LineJoin::Miter));
    let settings = own(CutOut, 80.0, 600, 1);
    let mut page = Page::new();
    page.cut_out(
        "Cut-out 1",
        settings.clone(),
        0.0,
        vec![vec![loops.to_vec()]],
    );
    let stroke = golden("burn_stroke_cut_out_rect.gcode", &page.input);
    assert_eq!(stroke.len(), 1, "{stroke:?}");
    assert!(near(size_mm(&stroke[0]), (22.0, 22.0)));
    let mut page = Page::new();
    page.cut_out(
        "Cut-out 1",
        settings,
        0.0,
        vec![vec![vec![square], loops.to_vec()]],
    );
    let both = pieces(&build_job(&page.input, &[], &mut PlanCache::default()).job);
    assert_eq!(both.len(), 1);
    assert!(near(size_mm(&both[0]), (22.0, 22.0)));
}

/// Criterion 8: an open 30 mm line with a 2 mm stroke is one closed loop: a stadium with round
/// caps, 64 mm with butt caps, the 32 x 2 mm rectangle with square caps.
#[test]
fn criterion_8_an_open_line_cuts_its_capped_outline() {
    let centre = line(Point::new(10.0, 20.0), Point::new(40.0, 20.0));
    let mut lengths = Vec::new();
    for (cap, name) in [
        (LineCap::Round, Some("burn_stroke_cut_line_round.gcode")),
        (LineCap::Butt, None),
        (LineCap::Square, None),
    ] {
        let loops = stroke_of(&centre, &shape(2.0, cap, LineJoin::Miter));
        let page = page_of(Cut, plain(), centre.clone(), Burn::Stroke, loops);
        let got = match name {
            Some(name) => golden(name, &page.input),
            None => pieces(&build_job(&page.input, &[], &mut PlanCache::default()).job),
        };
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].first(), got[0].last(), "closed");
        lengths.push(length_mm(&got[0]));
    }
    let round = 2.0 * 30.0 + 2.0 * std::f64::consts::PI;
    assert!((lengths[0] - round).abs() <= 0.05, "{lengths:?}");
    assert!((lengths[1] - 64.0).abs() <= 0.05, "{lengths:?}");
    assert!((lengths[2] - 68.0).abs() <= 0.05, "{lengths:?}");
}

/// Criterion 10: the taper with Burns untouched (Stroke, the built-in default) cuts its closed
/// outline; Path its centre line as before; Both both.
#[test]
fn criterion_10_a_taper_cuts_its_outline_by_default() {
    let (centre, loops) = taper();
    let default = golden(
        "burn_default_cut_taper.gcode",
        &page_of(Cut, plain(), centre.clone(), Burn::Stroke, loops.clone()).input,
    );
    let stroke = golden(
        "burn_stroke_cut_taper.gcode",
        &page_of(Cut, plain(), centre.clone(), Burn::Stroke, loops.clone()).input,
    );
    assert_eq!(default, stroke);
    assert_eq!(stroke.len(), 1);
    assert_eq!(stroke[0].first(), stroke[0].last(), "closed");
    assert!(
        near(size_mm(&stroke[0]), (30.0, 4.0)),
        "{:?}",
        size_mm(&stroke[0])
    );
    let path = golden(
        "burn_path_cut_taper.gcode",
        &page_of(Cut, plain(), centre.clone(), Burn::Path, loops.clone()).input,
    );
    assert_eq!(path.len(), 1);
    assert_eq!(path[0].len(), 2, "the centre line");
    let both = golden(
        "burn_both_cut_taper.gcode",
        &page_of(Cut, plain(), centre, Burn::Both, loops).input,
    );
    assert_eq!(both.len(), 2);
}

/// Criterion 12: four automatic tabs make gaps in both stroke loops by the same rules.
#[test]
fn criterion_12_tabs_cut_gaps_in_the_stroke_loops() {
    let options = OperationOptions {
        cut: CutSettings {
            tab_count: TabCount::new(4).unwrap(),
            tab_width: CutLength::tab_of_mm(1.0).unwrap(),
            tab_skip_inner: false,
        },
        ..plain()
    };
    let square = rect(10.0, 10.0, 20.0, 20.0);
    let loops = stroke_of(&square, &shape(2.0, LineCap::Butt, LineJoin::Miter));
    let page = page_of(Cut, options, square, Burn::Stroke, loops);
    let got = golden("burn_stroke_cut_tabs.gcode", &page.input);
    // Four gaps per loop; each loop's start lies inside a piece, so five pieces per loop.
    assert_eq!(got.len(), 10, "{got:?}");
    let total: f64 = got.iter().map(|p| length_mm(p)).sum();
    let want = 4.0 * 18.0 + 4.0 * 22.0 - 8.0;
    assert!((total - want).abs() <= 0.05, "{total} vs {want}");
}

/// Score with Stroke scores every loop (no tabs on Score).
#[test]
fn score_with_stroke_scores_both_loops() {
    let got = pieces(
        &build_job(
            &square_page(Score, Burn::Stroke).input,
            &[],
            &mut PlanCache::default(),
        )
        .job,
    );
    assert_eq!(got.len(), 2);
}

/// Criterion 9: Stroke without stroke loops burns nothing; Both then burns the path.
#[test]
fn criterion_9_stroke_without_a_stroke_burns_nothing() {
    let square = rect(10.0, 10.0, 20.0, 20.0);
    let none: Arc<[LeafOutline]> = Arc::from(Vec::new());
    let mut page = page_of(Cut, plain(), square.clone(), Burn::Stroke, none);
    page.input.blocks[0].leaves[0].stroke.outlines = None;
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    assert!(pieces(&built.job).is_empty());
    page.input.blocks[0].leaves[0].stroke.burn = Burn::Both;
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    assert_eq!(pieces(&built.job).len(), 1);
    let _ = (Vec2::ZERO, square);
}

/// Criterion 20: a damaged own value runs nothing in that operation.
#[test]
fn criterion_20_a_damaged_own_burn_runs_nothing() {
    let mut page = square_page(Cut, Burn::Stroke);
    page.input.blocks[0].leaves[0].stroke.damaged = true;
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    assert!(pieces(&built.job).is_empty());
}

/// An Engrave (or Engrave + Outline) page of the stroked 20 mm square of criterion 14 with `burn`,
/// interval 0.1 mm, no overscan.
fn engrave_page(kind: curvyo_laser_core::operations::OperationKind, burn: Burn) -> Page {
    let square = rect(10.0, 10.0, 20.0, 20.0);
    let loops = stroke_of(&square, &shape(2.0, LineCap::Butt, LineJoin::Miter));
    let main = json!({"power_pct": 30.0, "speed_mm_min": 6000, "passes": 1, "interval_mm": 0.1});
    let value = if kind == EngraveOutline {
        json!({"main": main, "outline": {"power_pct": 15.0, "speed_mm_min": 3000, "passes": 1}})
    } else {
        json!({ "main": main })
    };
    let read = settings(kind, value);
    let mut page = Page::new();
    page.operation(kind, "Engrave 1", read, plain(), vec![leaf(vec![square])]);
    page.input.blocks[0].leaves[0].stroke = LeafStroke {
        burn,
        outlines: burn.stroke().then_some(loops),
        damaged: false,
    };
    page
}

/// The burnt length of each run of `role` in `job`, mm: hatch lines and traced loops alike.
fn burnt_mm(job: &curvyo_laser_core::job::Job, role: Role) -> f64 {
    job.moves
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.kind, MoveKind::Burn { role: r, .. } if r == role))
        .map(|(at, m)| {
            at.checked_sub(1)
                .map_or(0.0, |b| job.moves[b].to.distance_mm(m.to))
        })
        .sum()
}

/// The hatched area of `job`: burnt hatch length times the 0.1 mm interval.
fn hatched_mm2(job: &curvyo_laser_core::job::Job) -> f64 {
    burnt_mm(job, Role::Main) * 0.1
}

fn within(have: f64, want: f64, share: f64) -> bool {
    (have - want).abs() <= want * share
}

/// Criterion 14: Stroke hatches the 160 mm2 band, nothing inside the 18 mm hole; Path the 400 mm2
/// square as before.
#[test]
fn criterion_14_engrave_with_stroke_hatches_the_band() {
    let input = engrave_page(Engrave, Burn::Stroke).input;
    golden("burn_stroke_engrave_rect.gcode", &input);
    let job = build_job(&input, &[], &mut PlanCache::default()).job;
    let area = hatched_mm2(&job);
    assert!(within(area, 160.0, 0.02), "{area}");
    // The square runs 10 to 30 mm, its stroke band 9 to 31 mm around the 11 to 29 mm hole.
    let hole = |p: PointUm| {
        let inside = |v: i64| v > 11_010 && v < 28_990;
        inside(p.x) && inside(p.y)
    };
    for (at, m) in job.moves.iter().enumerate() {
        if matches!(m.kind, MoveKind::Burn { .. }) {
            let from = job.moves[at - 1].to;
            let mid = PointUm {
                x: i64::midpoint(from.x, m.to.x),
                y: i64::midpoint(from.y, m.to.y),
            };
            assert!(
                !hole(mid) && !hole(m.to) && !hole(from),
                "{from:?} to {:?}",
                m.to
            );
        }
    }
    let path = build_job(
        &engrave_page(Engrave, Burn::Path).input,
        &[],
        &mut PlanCache::default(),
    )
    .job;
    let area = hatched_mm2(&path);
    assert!(within(area, 400.0, 0.02), "{area}");
}

/// Criterion 15: Both runs two hatches, 400 + 160 = 560 mm2; the 76 mm2 overlap burns twice,
/// nothing is merged.
#[test]
fn criterion_15_both_engraves_two_hatches() {
    let input = engrave_page(Engrave, Burn::Both).input;
    golden("burn_both_engrave_rect.gcode", &input);
    let job = build_job(&input, &[], &mut PlanCache::default()).job;
    let area = hatched_mm2(&job);
    assert!(within(area, 560.0, 0.02), "{area}");
    // Twice-burnt overlap: the sum exceeds the union (484 mm2) by the 76 mm2 overlap.
    assert!(within(area - 484.0, 76.0, 0.15), "{area}");
}

/// Criterion 16: Engrave + Outline with Stroke hatches the band and traces the 22 and 18 mm loops
/// (88 + 72 mm); with Both the 20 mm path loop is traced as well and both hatches run.
#[test]
fn criterion_16_engrave_outline_traces_the_stroke_loops() {
    let input = engrave_page(EngraveOutline, Burn::Stroke).input;
    golden("burn_stroke_outline_rect.gcode", &input);
    let job = build_job(&input, &[], &mut PlanCache::default()).job;
    let area = hatched_mm2(&job);
    assert!(within(area, 160.0, 0.02), "{area}");
    let traced = burnt_mm(&job, Role::Outline);
    assert!((traced - 160.0).abs() <= 0.05, "{traced}");
    let both = build_job(
        &engrave_page(EngraveOutline, Burn::Both).input,
        &[],
        &mut PlanCache::default(),
    )
    .job;
    let area = hatched_mm2(&both);
    assert!(within(area, 560.0, 0.02), "{area}");
    let traced = burnt_mm(&both, Role::Outline);
    assert!((traced - 240.0).abs() <= 0.05, "{traced}");
}
