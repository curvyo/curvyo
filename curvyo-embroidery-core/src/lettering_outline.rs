//! A text sewn in a Lettering operation (`specs/0160-embroidery` criteria 187 to 189,
//! `adrs.md` EM73, EM74): letter by letter in reading order, each letter's runs with where a trim
//! goes before them by the operation's Trim.

use curvyo_document_core::{Length, Tolerance, Vec2};
use curvyo_geometry_core::{BooleanOp, OffsetJoin, Outline, boolean, offset};

use crate::fill_ends::FillTargets;
use crate::item_runs::{KindRuns, LeftOut};
use crate::lettering::letter_runs;
use crate::operation::OpKind;
use crate::operation_settings::{EmbroiderySettings, LetteringTrim};
use crate::pattern_input::PatternInput;
use crate::plan::{ItemOutline, Lettering, PlanItem};
use crate::stitch_font_sew::{StitchText, stitch_text_runs};

/// The Max width of an outline letter's satin parts, mm: criterion 159's default, a constant
/// (EM74; a Max width field on Lettering is Later).
pub const LETTERING_MAX_WIDTH_MM: f64 = 8.0;
/// The tolerance of the wide and narrow split, mm (EM74).
const SPLIT_TOLERANCE_MM: f64 = 0.01;

/// The runs of `item` in a Lettering operation with the numbers `s`, entered nearest
/// `targets.start`: a non-text item is left out (criterion 187); a stitch font's text sews as
/// digitised, a single-line text as running stitch, an outline text by [`split_letter`] (EM73).
/// Each run's `joins` entry says whether a trim goes before it (criterion 188's Trim).
pub(crate) fn lettering_runs(
    s: EmbroiderySettings,
    item: &PlanItem,
    targets: FillTargets,
) -> KindRuns {
    let Some(lettering) = &item.lettering else {
        return KindRuns {
            left_out: Some(LeftOut::NotText),
            ..KindRuns::default()
        };
    };
    let trim = s.lettering_trim();
    let mut out = KindRuns {
        tied: true,
        ..KindRuns::default()
    };
    let mut at = targets.start;
    let mut gap = false;
    // A stitch font's letters are its laid glyphs (a space one without elements); an outline
    // or single-line font's are the outline counts (a space one of none).
    let count = lettering
        .stitch
        .as_ref()
        .map_or(lettering.letters.len(), |t| t.letters.len());
    let mut first = 0;
    for k in 0..count {
        let runs = if let Some(text) = &lettering.stitch {
            let letter = text.letters[k].clone();
            gap |= letter.is_empty();
            stitch_text_runs(
                &StitchText {
                    letters: vec![letter],
                },
                at,
            )
        } else {
            let end = (first + lettering.letters[k]).min(item.outlines.len());
            let outlines = &item.outlines[first.min(end)..end];
            first = end;
            gap |= outlines.is_empty();
            outline_letter_runs(item, outlines, lettering.single_line, at, s)
        };
        if runs.runs.is_empty() {
            continue;
        }
        let between = !out.runs.is_empty();
        let trimmed = match trim {
            LetteringTrim::BetweenLetters => between,
            LetteringTrim::BetweenWords => between && gap,
            LetteringTrim::Never => false,
        };
        out.joins.push(Some(trimmed));
        out.joins
            .extend(std::iter::repeat_n(Some(false), runs.runs.len() - 1));
        at = runs
            .runs
            .iter()
            .rev()
            .find_map(|r| r.last().copied())
            .or(at);
        out.too_wide |= runs.too_wide;
        out.runs.extend(runs.runs);
        gap = false;
    }
    out
}

/// One letter's runs of `outlines` from `at`: a single-line letter as running stitch, an outline
/// letter as Tatami on its wide part and Satin column on its narrow part (EM74).
fn outline_letter_runs(
    item: &PlanItem,
    outlines: &[ItemOutline],
    single_line: bool,
    at: Option<kurbo::Point>,
    s: EmbroiderySettings,
) -> KindRuns {
    let pattern = PatternInput::default();
    let sew = |kind: OpKind, outlines: Vec<ItemOutline>, at: Option<kurbo::Point>| {
        let letter = PlanItem {
            outlines,
            lettering: None,
            ..item.clone()
        };
        let one = Lettering {
            letters: vec![letter.outlines.len()],
            single_line,
            stitch: None,
        };
        let targets = FillTargets {
            start: at,
            end: None,
            travel: true,
        };
        letter_runs((kind, s, &pattern), &letter, &one, targets)
    };
    if single_line {
        return sew(OpKind::Running, outlines.to_vec(), at);
    }
    let (wide, narrow) = split_letter(outlines);
    let mut out = KindRuns::default();
    let mut here = at;
    if !wide.is_empty() {
        let runs = sew(OpKind::Tatami, wide, here);
        here = runs
            .runs
            .iter()
            .rev()
            .find_map(|r| r.last().copied())
            .or(here);
        out.runs.extend(runs.runs);
    }
    if !narrow.is_empty() {
        let runs = sew(OpKind::SatinColumn, narrow, here);
        out.too_wide |= runs.too_wide;
        out.runs.extend(runs.runs);
    }
    out
}

/// A letter's closed `outlines` split into the wide part, where a disc of
/// [`LETTERING_MAX_WIDTH_MM`] fits (offset in by half of it, then out again), and the narrow rest
/// (EM74); open outlines are left out.
#[must_use]
pub fn split_letter(outlines: &[ItemOutline]) -> (Vec<ItemOutline>, Vec<ItemOutline>) {
    let closed: Vec<&ItemOutline> = outlines.iter().filter(|o| o.closed).collect();
    if closed.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let views: Vec<Outline<'_>> = closed
        .iter()
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let tolerance = Tolerance::from_mm(SPLIT_TOLERANCE_MM);
    let half = LETTERING_MAX_WIDTH_MM / 2.0;
    let whole = || closed.iter().map(|o| (*o).clone()).collect::<Vec<_>>();
    let Ok(inner) = offset(&views, Length::from_mm(-half), OffsetJoin::Round, tolerance) else {
        return (Vec::new(), whole());
    };
    let inner: Vec<ItemOutline> = inner.outlines().iter().map(|o| anchored(o)).collect();
    let inner_views: Vec<Outline<'_>> = inner
        .iter()
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let Ok(grown) = offset(
        &inner_views,
        Length::from_mm(half),
        OffsetJoin::Round,
        tolerance,
    ) else {
        return (Vec::new(), whole());
    };
    let wide: Vec<ItemOutline> = grown.outlines().iter().map(|o| anchored(o)).collect();
    let wide_views: Vec<Outline<'_>> = wide
        .iter()
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let narrow = boolean(BooleanOp::Difference, &[&views, &wide_views], tolerance)
        .map(|r| {
            r.into_outlines()
                .into_iter()
                .filter(|ring| ring.len() > 2)
                .map(|ring| ItemOutline {
                    anchors: ring
                        .into_iter()
                        .map(|p| (p, Vec2::ZERO, Vec2::ZERO))
                        .collect(),
                    closed: true,
                })
                .collect()
        })
        .unwrap_or_default();
    (wide, narrow)
}

/// An offset outline as an item outline.
fn anchored(outline: &[curvyo_geometry_core::OffsetAnchor]) -> ItemOutline {
    ItemOutline {
        anchors: outline
            .iter()
            .map(|a| (a.point, a.handle_in, a.handle_out))
            .collect(),
        closed: true,
    }
}
