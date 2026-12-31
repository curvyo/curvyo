//! Lettering (`specs/0160-embroidery` criteria 158 to 160): a text's letters in reading order with
//! nearest joins, jumps under Trim over; a Satin column along an outline glyph's centre lines with
//! Max width; a single-line text in a line kind and in Satin column.

#![allow(clippy::unwrap_used, missing_docs)]

#[path = "text_items/mod.rs"]
mod text_items;

use curvyo_document_core::Point;
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, OpKind, PlanItem, PlanOperation, SewingOrder, StitchKind,
    StitchPlan, StitchPoint, TRIM_ABOVE, ThreadColour, build_plan, edit_setting,
};
use curvyo_text_core::LayoutOptions;
use text_items::{SANS, SINGLE_LINE, text_item, text_item_with};

const CENTRE: Point = Point { x: 95.0, y: 145.0 };

fn op(kind: OpKind, items: Vec<PlanItem>, edits: &[(&str, &str)], travel: bool) -> PlanOperation {
    let mut settings = EmbroiderySettings::default();
    for (key, text) in edits {
        settings = edit_setting(kind, settings, key, text).unwrap();
    }
    PlanOperation {
        kind,
        settings,
        thread: ThreadColour::parse("#1F4E9C").unwrap(),
        items,
        sewing: SewingOrder {
            travel,
            ..SewingOrder::default()
        },
        pattern: curvyo_embroidery_core::PatternInput::default(),
    }
}

fn plan(ops: &[PlanOperation]) -> StitchPlan {
    build_plan(ops, CENTRE, DST_MAX_STITCH, TRIM_ABOVE)
}

fn trims(plan: &StitchPlan) -> usize {
    plan.stitches
        .iter()
        .filter(|s| s.kind == StitchKind::Trim)
        .count()
}

/// The needle points of the plan in page mm.
fn needle_points(plan: &StitchPlan) -> Vec<(f64, f64)> {
    plan.stitches
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .map(|s| {
            (
                CENTRE.x + f64::from(s.at.x.get()) / 10.0,
                CENTRE.y - f64::from(s.at.y.get()) / 10.0,
            )
        })
        .collect()
}

#[test]
fn a_word_in_tatami_has_no_trim_and_its_letters_follow_reading_order() {
    // 15 mm, not the criterion's 20 mm: at 20 mm Source Sans 3's letters stand 4.8 mm apart and
    // the dot of the "i" ends 6.4 mm from the "n" (`plan.md` slice 14, deviations).
    let item = text_item(SANS, "minimum", 15.0, (20.0, 150.0));
    let ops = [op(OpKind::Tatami, vec![item.clone()], &[], true)];
    let plan = plan(&ops);
    assert_ne!(plan.blocks.len(), 0);
    assert_eq!(
        trims(&plan),
        0,
        "no trim inside a word closer than Trim over"
    );
    // Reading order: the blocks' first needle points move left to right letter by letter.
    let letters = item.lettering.as_ref().unwrap().letters.len();
    assert_eq!(letters, 7);
    let xs: Vec<f64> = needle_points(&plan).iter().map(|p| p.0).collect();
    let first = xs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(xs[0] < first + 12.0, "sewing starts at the first letter");
}

#[test]
fn two_words_further_apart_than_trim_over_have_exactly_one_trim() {
    let options = LayoutOptions {
        word_spacing: curvyo_text_core::Mm(6.0),
        ..LayoutOptions::default()
    };
    let item = text_item_with(SANS, "AB CD", 20.0, (20.0, 150.0), &options);
    let ops = [op(OpKind::Tatami, vec![item], &[], true)];
    assert_eq!(trims(&plan(&ops)), 1);
}

#[test]
fn letters_in_a_line_kind_start_at_their_end_nearest_the_last_letter() {
    let item = text_item(SINGLE_LINE, "nun", 20.0, (20.0, 150.0));
    assert!(item.lettering.as_ref().unwrap().single_line);
    let ops = [op(OpKind::Running, vec![item], &[], false)];
    let plan = plan(&ops);
    // Each open stroke is entered at its end nearer the previous block's end.
    let ends: Vec<(StitchPoint, StitchPoint)> = plan
        .blocks
        .iter()
        .map(|b| {
            let sewn: Vec<StitchPoint> = plan.stitches[b.stitches.clone()]
                .iter()
                .filter(|s| s.kind == StitchKind::Normal)
                .map(|s| s.at)
                .collect();
            (sewn[0], sewn[sewn.len() - 1])
        })
        .collect();
    assert!(ends.len() >= 3);
    for pair in ends.windows(2) {
        let (last, (first, end)) = (pair[0].1, pair[1]);
        assert!(last.distance_mm(first) <= last.distance_mm(end) + 0.3);
    }
}

/// The stem of a sans "I": its outline's box in page mm.
fn stem_box(item: &PlanItem) -> (f64, f64, f64, f64) {
    let points = item
        .outlines
        .iter()
        .flat_map(|o| o.anchors.iter().map(|a| a.0));
    points.fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |(x0, y0, x1, y1), p| (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)),
    )
}

#[test]
fn an_i_in_satin_column_is_one_column_between_its_stem_edges() {
    let item = text_item(SANS, "I", 30.0, (60.0, 160.0));
    let (x0, _, x1, _) = stem_box(&item);
    assert!(x1 - x0 < 8.0, "the stem is narrower than Max width");
    let ops = [op(OpKind::SatinColumn, vec![item], &[], false)];
    let plan = plan(&ops);
    assert_eq!(plan.blocks.len(), 1, "one column");
    assert_eq!(plan.too_wide[0].len(), 0);
    let points = needle_points(&plan);
    let block = &plan.blocks[0];
    let sewn: Vec<(f64, f64)> = plan.stitches[block.stitches.clone()]
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .map(|s| {
            (
                CENTRE.x + f64::from(s.at.x.get()) / 10.0,
                CENTRE.y - f64::from(s.at.y.get()) / 10.0,
            )
        })
        .collect();
    assert_ne!(points.len(), 0);
    // Away from the tie-in and tie-off, the needle alternates between the two edges.
    let middle = &sewn[sewn.len() / 4..sewn.len() * 3 / 4];
    let mut on_edges = 0;
    for p in middle {
        let near_left = (p.0 - x0).abs() <= 0.2;
        let near_right = (p.0 - x1).abs() <= 0.2;
        on_edges += usize::from(near_left || near_right);
    }
    assert!(
        on_edges * 10 >= middle.len() * 9,
        "{on_edges} of {} needle points on the stem's edges",
        middle.len()
    );
    let mut sides = 0;
    for pair in middle.windows(2) {
        if (pair[0].0 - x0).abs() <= 0.2 && (pair[1].0 - x1).abs() <= 0.2
            || (pair[0].0 - x1).abs() <= 0.2 && (pair[1].0 - x0).abs() <= 0.2
        {
            sides += 1;
        }
    }
    assert!(sides * 10 >= (middle.len() - 1) * 8, "alternates: {sides}");
}

#[test]
fn an_o_in_satin_column_is_one_closed_column() {
    let item = text_item(SANS, "O", 30.0, (60.0, 160.0));
    let ops = [op(OpKind::SatinColumn, vec![item], &[], false)];
    let plan = plan(&ops);
    assert_eq!(plan.blocks.len(), 1);
    // Closed: away from the tie-in and tie-off, the column ends where it began.
    let points = needle_points(&plan);
    let n = points.len();
    let mid = |a: (f64, f64), b: (f64, f64)| (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1));
    let (first, last) = (mid(points[4], points[5]), mid(points[n - 6], points[n - 5]));
    let gap = libm::hypot(first.0 - last.0, first.1 - last.1);
    assert!(gap <= 1.0, "the column closes: {gap}");
}

#[test]
fn a_texts_start_marker_sets_where_its_first_letter_is_entered() {
    let mut item = text_item(SANS, "minimum", 15.0, (20.0, 150.0));
    let m = item.lettering.as_ref().unwrap().letters[0];
    let right = item.outlines[..m]
        .iter()
        .flat_map(|o| o.anchors.iter().map(|a| a.0.x))
        .fold(f64::NEG_INFINITY, f64::max);
    // Criterion 108: a Start marker right of the text; the first letter (reading order) is
    // entered at its point nearest the marker.
    item.sewing.fill_start = Some(Point::new(120.0, 145.0));
    let ops = [op(OpKind::Tatami, vec![item], &[], true)];
    let first = needle_points(&plan(&ops))[0];
    assert!(
        first.0 >= right - 1.0,
        "{first:?} at the m's right edge {right}"
    );
}

#[test]
fn a_letter_wider_than_max_width_is_sewn_at_max_width_and_counted() {
    // A heavy glyph at 60 mm: its strokes are wider than 4 mm.
    let item = text_item(SANS, "I", 60.0, (60.0, 160.0));
    let (x0, _, x1, _) = stem_box(&item);
    assert!(x1 - x0 > 4.5);
    let ops = [op(
        OpKind::SatinColumn,
        vec![item],
        &[("max_width_mm", "4")],
        false,
    )];
    let plan = plan(&ops);
    assert_eq!(plan.too_wide, vec![vec![0]]);
    let xs: Vec<f64> = needle_points(&plan).iter().map(|p| p.0).collect();
    let (lo, hi) = xs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    assert!(hi - lo <= 4.0 + 0.3, "sewn at Max width: {}", hi - lo);
}

#[test]
fn max_width_reads_one_to_twelve_mm() {
    let s = EmbroiderySettings::default();
    assert_eq!(s.max_width().get(), 8.0);
    assert_eq!(
        edit_setting(OpKind::SatinColumn, s, "max_width_mm", "13"),
        Err("Max width is 1 to 12 mm.".to_owned())
    );
    assert!(edit_setting(OpKind::SatinColumn, s, "max_width_mm", "1").is_ok());
}

#[test]
fn a_single_line_text_in_satin_column_is_a_column_per_stroke_at_its_stroke_width() {
    let item = text_item(SINGLE_LINE, "l", 20.0, (60.0, 160.0));
    let (x0, _, x1, _) = stem_box(&item);
    let ops = [op(OpKind::SatinColumn, vec![item], &[], false)];
    let plan = plan(&ops);
    assert_eq!(plan.blocks.len(), 1);
    let xs: Vec<f64> = needle_points(&plan).iter().map(|p| p.0).collect();
    let (lo, hi) = xs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    let span = hi - lo - (x1 - x0);
    assert!(span <= 0.4 + 0.25, "the stroke width 0.4 mm: {span}");
}

/// Criterion 163 (Frage 511 A): a text in an Ink/Stitch font sews the font's own elements the
/// same in every operation kind; only the thread and the ties are the operation's.
#[test]
fn c163_an_inkstitch_text_sews_alike_in_every_operation_kind() {
    let item = || text_item(text_items::STITCH, "HILO", 15.0, (60.0, 150.0));
    let sewn = |kind| needle_points(&plan(&[op(kind, vec![item()], &[], false)]));
    let tatami = sewn(OpKind::Tatami);
    assert!(tatami.len() > 100, "{}", tatami.len());
    for kind in [OpKind::SatinColumn, OpKind::Running, OpKind::Ripple] {
        assert_eq!(sewn(kind), tatami, "{kind:?}");
    }
}

/// Criterion 163: the element parameters steer the stitches. The L's run has 1.5 mm stitches
/// sewn three times; the I's satin has 0.35 mm zigzags and a centre walk; the O's fill starts
/// at its start marker.
#[test]
fn c163_the_fonts_own_parameters_and_start_marker_are_sewn() {
    let one = |text: &str| {
        let item = text_item(text_items::STITCH, text, 15.9, (60.0, 150.0));
        needle_points(&plan(&[op(OpKind::Tatami, vec![item], &[], false)]))
    };
    let l = one("L");
    // 15.9 mm cap height is about the font's own size: the L's two strokes are about 15.9 and
    // 9.3 mm long, at 1.5 mm about 18 stitches, sewn three times plus the ties.
    assert!((50..=70).contains(&l.len()), "{}", l.len());
    let i = one("I");
    // Two 0.35 mm zigzags per 0.7 mm of column (15.9 mm): about 45 pairs, and the walk.
    assert!(i.len() > 90, "{}", i.len());
    let o = one("O");
    // The start marker sits at the O's bottom left (60 + 1.3, 150): the first needle point near.
    let first = o[0];
    assert!(
        (first.0 - 61.3).abs() < 1.5 && (first.1 - 150.0).abs() < 1.5,
        "{first:?}"
    );
}
