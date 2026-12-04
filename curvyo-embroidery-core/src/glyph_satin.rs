//! A Satin column on one letter of an outline font (`specs/0160-embroidery` criterion 159,
//! `adrs.md` EM55): the glyph's centre lines with their local widths (`specs/0117`, Join tips on,
//! no part kept filled for being thick), each branch one column held to the operation's Max
//! width, the columns joined nearest-next inside the glyph.

use curvyo_geometry_core::{CentreOptions, CentreSkeleton, Outline, WidthPoint};
use curvyo_inkstitch_core::{Mm, satin_column};

use crate::fill_ends::FillTargets;
use crate::item_runs::{KindRuns, item_runs_toward};
use crate::operation::OpKind;
use crate::operation_settings::EmbroiderySettings;
use crate::pattern_input::PatternInput;
use crate::plan::{ItemOutline, ItemSewing, PlanItem};
use crate::satin_rails::column_of;

/// How much wider than Max width a column may be before it counts as clamped (rounding).
const WIDTH_TOLERANCE_MM: f64 = 0.01;

/// The columns of one glyph and whether a part was wider than Max width.
#[derive(Debug, Default)]
pub(crate) struct GlyphColumns {
    /// The needle points of each column in sewing order, page mm, without ties.
    pub(crate) runs: Vec<Vec<kurbo::Point>>,
    /// A part of the glyph was wider than Max width and is sewn at Max width.
    pub(crate) too_wide: bool,
}

/// One centre path as a one-path Satin column item: its width held to `max` (mm) point by point.
fn column_item(path: &curvyo_geometry_core::CentrePath, max: f64) -> (PlanItem, bool) {
    let width = path.width.as_mm();
    let positions: Vec<f64> = path.profile.positions().collect();
    let widest = width * path.profile.max_multiplier();
    let too_wide = widest > max + WIDTH_TOLERANCE_MM;
    let cap = if width > 0.0 { max / width } else { 1.0 };
    let width_points: Vec<WidthPoint> = positions
        .iter()
        .zip(0_u128..)
        .filter_map(|(&at, id)| {
            let m = path.profile.sample(at)?.min(cap);
            WidthPoint::new(id, at, m, path.closed)
        })
        .collect();
    let stroke = if width_points.is_empty() {
        width.min(max)
    } else {
        width
    };
    let item = PlanItem {
        outlines: vec![ItemOutline {
            anchors: path.anchors.clone(),
            closed: path.closed,
        }],
        stroke_width: Mm::saturating(stroke),
        width_points,
        stacking: 0,
        guide: None,
        centre: None,
        sewing: ItemSewing::default(),
        lettering: None,
    };
    (item, too_wide)
}

/// The columns of the glyph drawn by `outlines` (closed contours, page mm) sewn with `s`, the
/// first entered nearest `from`. A part no centre line describes (a round dot) is filled with
/// the default Tatami (Proposal).
pub(crate) fn glyph_columns(
    outlines: &[ItemOutline],
    s: EmbroiderySettings,
    from: Option<kurbo::Point>,
) -> GlyphColumns {
    let views: Vec<Outline<'_>> = outlines
        .iter()
        .filter(|o| o.closed)
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let Ok(skeleton) = CentreSkeleton::build(&views) else {
        return GlyphColumns::default();
    };
    let options = CentreOptions {
        thick_parts: None,
        ..CentreOptions::default()
    };
    let lines = skeleton.finish(&options, &[]);
    let max = s.max_width().get();
    let spacing = s.zigzag_spacing().get();
    let mut out = GlyphColumns::default();
    let mut parts: Vec<Vec<kurbo::Point>> = Vec::new();
    for path in &lines.paths {
        let (item, too_wide) = column_item(path, max);
        out.too_wide |= too_wide;
        if let Some(column) = column_of(&item, spacing) {
            let run = satin_column(&column, &s.satin_column());
            if run.len() >= 2 {
                parts.push(run);
            }
        }
    }
    for region in &lines.filled {
        let item = PlanItem {
            outlines: region
                .iter()
                .map(|ring| ItemOutline {
                    anchors: ring.clone(),
                    closed: true,
                })
                .collect(),
            stroke_width: Mm::saturating(0.0),
            width_points: Vec::new(),
            stacking: 0,
            guide: None,
            centre: None,
            sewing: ItemSewing::default(),
            lettering: None,
        };
        let KindRuns { runs, .. } = item_runs_toward(
            OpKind::Tatami,
            EmbroiderySettings::default(),
            &item,
            FillTargets::default(),
            &PatternInput::default(),
        );
        parts.extend(runs.into_iter().filter(|r| r.len() >= 2));
    }
    out.runs = nearest_chain(parts, from);
    out
}

/// `parts` in nearest-next order from `from` (else the first part as it is), each run turned
/// so it starts at its end nearer the previous run's end.
pub(crate) fn nearest_chain(
    mut parts: Vec<Vec<kurbo::Point>>,
    from: Option<kurbo::Point>,
) -> Vec<Vec<kurbo::Point>> {
    let mut out = Vec::with_capacity(parts.len());
    let mut at = from;
    while !parts.is_empty() {
        let Some(here) = at else {
            let first = parts.remove(0);
            at = first.last().copied();
            out.push(first);
            continue;
        };
        let mut best = (0, false, f64::INFINITY);
        for (k, run) in parts.iter().enumerate() {
            let (Some(&a), Some(&b)) = (run.first(), run.last()) else {
                continue;
            };
            let (da, db) = (here.distance(a), here.distance(b));
            if da < best.2 - 1e-9 {
                best = (k, false, da);
            }
            if db < best.2 - 1e-9 {
                best = (k, true, db);
            }
        }
        let mut run = parts.remove(best.0);
        if best.1 {
            run.reverse();
        }
        at = run.last().copied();
        out.push(run);
    }
    out
}
