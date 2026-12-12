//! The Lettering operation in the core (`specs/0160-embroidery` criteria 187, 188, `adrs.md`
//! EM73, EM74): a text in a stitch font sews as digitised, an outline font as fill on its wide
//! parts and satin on its narrow parts, a single-line font as running stitch; a non-text item is
//! left out; Trim puts trims between words, between letters or nowhere.

#![allow(clippy::unwrap_used, missing_docs)]

#[path = "text_items/mod.rs"]
mod text_items;

use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ItemOutline, ItemSewing, LETTERING_MAX_WIDTH_MM, Mm,
    OpKind, PlanItem, PlanOperation, SewingOrder, StitchKind, StitchPlan, TRIM_ABOVE, ThreadColour,
    build_plan, edit_setting, split_letter,
};
use curvyo_text_core::LayoutOptions;
use text_items::{SANS, SINGLE_LINE, STITCH, text_item, text_item_with};

const CENTRE: Point = Point { x: 95.0, y: 145.0 };

fn op(kind: OpKind, items: Vec<PlanItem>, trim: Option<&str>) -> PlanOperation {
    let mut settings = EmbroiderySettings::default();
    if let Some(trim) = trim {
        settings = edit_setting(kind, settings, "trim", trim).unwrap();
    }
    PlanOperation {
        kind,
        settings,
        thread: ThreadColour::parse("#1F4E9C").unwrap(),
        items,
        sewing: SewingOrder::default(),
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

fn normal(plan: &StitchPlan) -> usize {
    plan.stitches
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .count()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(px, py)| (Point::new(px, py), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

#[test]
fn c187_lettering_is_a_kind_with_one_trim_option_stored_as_lettering() {
    assert_eq!(OpKind::parse("lettering"), Some(OpKind::Lettering));
    assert_eq!(OpKind::Lettering.label(), "Lettering");
    assert_eq!(OpKind::ALL.last(), Some(&OpKind::Lettering), "after Tartan");
    assert!(OpKind::Lettering.second_row());
    let stored = EmbroiderySettings::default().write(OpKind::Lettering, ThreadColour::default());
    assert_eq!(stored["trim"], "between_words", "always written");
    assert_eq!(stored.len(), 2, "trim and the thread only: {stored:?}");
    let mut damaged = stored.clone();
    damaged.insert("trim".into(), "sometimes".into());
    let (read, _, bad) = EmbroiderySettings::read(OpKind::Lettering, &damaged);
    assert_eq!(bad, 1, "an unknown trim is damage");
    assert_eq!(
        read,
        EmbroiderySettings::default(),
        "and reads as Between words"
    );
}

#[test]
fn c187_a_non_text_item_is_left_out_and_counted() {
    let square = PlanItem {
        outlines: vec![rect(10.0, 10.0, 20.0, 20.0)],
        stroke_width: Mm::saturating(1.0),
        width_points: Vec::new(),
        stacking: 0,
        guide: None,
        centre: None,
        sewing: ItemSewing::default(),
        lettering: None,
    };
    let text = text_item(SANS, "OIL", 15.0, (40.0, 150.0));
    let p = plan(&[op(OpKind::Lettering, vec![square, text], None)]);
    assert_eq!(p.not_text, vec![1]);
    assert!(p.blocks.iter().all(|b| b.item == 1), "only the text sews");
    assert!(normal(&p) > 50);
}

#[test]
fn c188_a_stitch_font_text_sews_as_in_any_other_operation() {
    let item = || text_item(STITCH, "HILO", 15.0, (60.0, 150.0));
    let lettering = plan(&[op(OpKind::Lettering, vec![item()], Some("never"))]);
    let tatami = plan(&[op(OpKind::Tatami, vec![item()], None)]);
    let points = |p: &StitchPlan| -> Vec<_> {
        p.stitches
            .iter()
            .filter(|s| s.kind == StitchKind::Normal)
            .map(|s| s.at)
            .collect()
    };
    assert_eq!(points(&lettering), points(&tatami), "as digitised");
}

#[test]
fn c188_em74_an_outline_letter_splits_into_a_wide_fill_and_narrow_satin() {
    // A 20 x 20 mm square is wide but for its corners, which a disc of 8 mm cannot reach.
    let (wide, narrow) = split_letter(&[rect(0.0, 0.0, 20.0, 20.0)]);
    assert_eq!(wide.len(), 1, "one rounded square");
    let near_corner = |p: Point| {
        [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]
            .iter()
            .any(|&(x, y)| (p.x - x).abs() <= 4.01 && (p.y - y).abs() <= 4.01)
    };
    assert!(
        narrow
            .iter()
            .flat_map(|o| o.anchors.iter())
            .all(|a| near_corner(a.0)),
        "{narrow:?}"
    );
    let (wide, narrow) = split_letter(&[rect(0.0, 0.0, 2.0, 20.0)]);
    assert!(
        wide.is_empty(),
        "no disc of {LETTERING_MAX_WIDTH_MM} mm fits"
    );
    assert_eq!(narrow.len(), 1);
    let l_shape = ItemOutline {
        anchors: [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 20.0),
            (12.0, 20.0),
            (12.0, 40.0),
            (10.0, 40.0),
            (10.0, 20.0),
            (0.0, 20.0),
        ]
        .iter()
        .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
        .collect(),
        closed: true,
    };
    // An L of a 20 x 20 mm block and a 2 mm wide, 20 mm long arm: the arm is narrow.
    let (wide, narrow) = split_letter(&[l_shape]);
    assert!(!wide.is_empty() && !narrow.is_empty());
    let top = narrow
        .iter()
        .flat_map(|o| o.anchors.iter())
        .map(|a| a.0.y)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (top - 40.0).abs() < 0.05,
        "the arm is in the narrow part: {top}"
    );
}

#[test]
fn c188_an_outline_text_and_a_single_line_text_sew_in_lettering() {
    let outline = plan(&[op(
        OpKind::Lettering,
        vec![text_item(SANS, "OIL", 15.0, (40.0, 150.0))],
        None,
    )]);
    assert!(normal(&outline) > 100, "{}", normal(&outline));
    let single = text_item(SINGLE_LINE, "nun", 20.0, (20.0, 150.0));
    let running = plan(&[op(OpKind::Running, vec![single.clone()], None)]);
    let lettering = plan(&[op(OpKind::Lettering, vec![single], Some("never"))]);
    assert_eq!(normal(&lettering), normal(&running), "as running stitch");
}

#[test]
fn c188_trim_between_words_between_letters_or_never() {
    let options = LayoutOptions {
        word_spacing: curvyo_text_core::Mm(6.0),
        ..LayoutOptions::default()
    };
    // Single-line letters: one run each, so every join between letters is one block entry.
    // The editor gives a space an empty letter (`with_word_gaps`); the test layout has none.
    let item = || {
        let mut item = text_item_with(SINGLE_LINE, "nu nu", 10.0, (20.0, 150.0), &options);
        item.lettering.as_mut().unwrap().letters.insert(2, 0);
        item
    };
    let sewn = |trim| trims(&plan(&[op(OpKind::Lettering, vec![item()], Some(trim))]));
    assert_eq!(sewn("between_words"), 1, "one word gap");
    assert_eq!(sewn("between_letters"), 3, "every join of four letters");
    assert_eq!(sewn("never"), 0, "jumps only");
}
