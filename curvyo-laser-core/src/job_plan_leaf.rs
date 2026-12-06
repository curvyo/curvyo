//! The units one leaf runs in a block (ADR 0064 §4, §6; `specs/0166` `adrs.md` B5 to B7): its
//! path set and its stroke set by its Burns, as lines with their cut path step or as a hatch.

use crate::job_flatten::flat;
use crate::job_hatch::hatch;
use crate::job_input::{LeafGeometry, LeafInput, LeafOutline, PointUm};
use crate::job_numbers::BlockNumbers;
use crate::job_order::{Unit, UnitShape};
use crate::job_plan::{Units, index_u32};
use crate::job_plan_cuts::{Cuts, leaf_damaged, unit_cut};
use crate::job_raster_items::{RasterLeaf, frame_outline, raster_leaf};
use crate::job_sweep::Area;
use crate::operation_burn::{Burn, stroke_outline, takes_burn};
use crate::operation_kind::OperationKind;
use crate::operation_kind_run::{LeafShape, Lines, kind_run};

/// Where the units of a block's leaves go.
#[derive(Debug, Default)]
pub(crate) struct Sinks {
    /// The main run's units.
    pub main: Units,
    /// The outline run's units (Engrave + Outline).
    pub outline: Units,
    /// The hatch areas with Optimise ON (`specs/0174` J5), hatched by the block's sweep instead
    /// of each into its own unit.
    pub areas: Vec<Area>,
    /// Whether hatch areas go into `areas`.
    pub optimise: bool,
}

/// The units of one leaf: in an Image block an image or a gradient-filled leaf into `raster`
/// and nothing else (`specs/0123` criteria 1 to 3, 48); in every other block its lines into
/// `main` (or `outline` for the outlines of Engrave + Outline) and its hatch into `main`, an
/// image as its frame rectangle (Frage 271 A). In a block that takes Burns the path set runs
/// when Burns is Path or Both and the stroke loops when it is Stroke or Both (`specs/0166`
/// criteria 7 to 10); a leaf with Stroke and no stroke loops runs nothing (Frage 469 A).
pub(crate) fn leaf_units<'a>(
    leaf: &'a LeafInput,
    numbers: &BlockNumbers,
    sinks: &mut Sinks,
    raster: &mut Vec<RasterLeaf<'a>>,
    cuts: &mut Cuts,
) {
    let kind = numbers.kind;
    if kind == OperationKind::Image {
        raster_leaf(leaf, raster);
        return;
    }
    let (shape, outlines) = leaf_shape(&leaf.geometry);
    let burn = if takes_burn(kind) {
        if leaf.stroke.damaged {
            cuts.damaged.push(leaf.node);
            return;
        }
        leaf.stroke.burn
    } else {
        Burn::Path
    };
    let strokes: &[LeafOutline] = if burn.stroke() {
        leaf.stroke.outlines.as_deref().unwrap_or(&[])
    } else {
        &[]
    };
    let mut set: Vec<(u32, &LeafOutline)> = Vec::new();
    if burn.path() {
        set.extend(outlines.iter().enumerate().map(|(i, o)| (index_u32(i), o)));
    }
    set.extend(
        strokes
            .iter()
            .enumerate()
            .map(|(n, o)| (stroke_outline(n), o)),
    );
    if cuts.settings.is_some() && leaf_damaged(&leaf.cut, &leaf.path, &set, cuts.settings) {
        cuts.damaged.push(leaf.node);
        return;
    }
    if burn.path() {
        set_units(leaf, numbers, shape, &set[..outlines.len()], sinks, cuts);
    }
    if !strokes.is_empty() {
        let shape = LeafShape::Outlines {
            closed: strokes.len(),
            open: 0,
        };
        let from = if burn.path() { outlines.len() } else { 0 };
        set_units(leaf, numbers, shape, &set[from..], sinks, cuts);
    }
}

/// The units of one outline set of `leaf` (its path's or its stroke's), of `shape`.
fn set_units(
    leaf: &LeafInput,
    numbers: &BlockNumbers,
    shape: LeafShape,
    set: &[(u32, &LeafOutline)],
    sinks: &mut Sinks,
    cuts: &Cuts,
) {
    let kind = numbers.kind;
    let run = kind_run(kind, shape);
    let to_outline = kind == OperationKind::EngraveOutline && run.area;
    for &(index, item) in set {
        let wanted = match run.lines {
            Lines::None => false,
            Lines::All => true,
            Lines::Closed => item.closed,
        };
        if !wanted {
            continue;
        }
        let into = if to_outline {
            &mut sinks.outline
        } else {
            &mut sinks.main
        };
        push_line(into, leaf, index, item, cuts);
    }
    if !run.area {
        return;
    }
    if sinks.optimise {
        sinks.areas.push(Area {
            node: leaf.node,
            stacking: leaf.stacking,
            outline: set.first().map_or(0, |&(index, _)| index),
            rings: set.iter().filter_map(|(_, o)| flat(o)).collect(),
        });
    } else if let Some(unit) = hatch_unit(set, numbers, leaf.stacking) {
        sinks.main.push((leaf.node, unit));
    }
}

/// Pushes outline `item` (number `outline`) of `leaf` as a line unit, with its cut path step
/// when the block takes one.
fn push_line(into: &mut Units, leaf: &LeafInput, outline: u32, item: &LeafOutline, cuts: &Cuts) {
    if let Some(points) = flat(item) {
        let closed = item.closed && points.len() >= 3;
        let cut = unit_cut(cuts, &leaf.cut, &leaf.path, outline, &points, closed);
        into.push((
            leaf.node,
            Unit {
                shape: UnitShape::Path { closed, points },
                stacking: leaf.stacking,
                outline,
                cut,
            },
        ));
    }
}

/// One outline a leaf runs in a Cut block: its index and its flattened points with whether it
/// runs closed (`None` with fewer than two points).
pub type CutOutline = (u32, Option<(Vec<PointUm>, bool)>);

/// The outlines a leaf runs as in a Cut block by its Burns, flattened and rounded to µm as the
/// job writes them, with their outline index (`None` for one with fewer than two points) and
/// whether each runs closed: what its tab handles and start markers sit on (`specs/0139` adrs
/// L12, `specs/0166` criterion 12).
#[must_use]
pub fn cut_outlines(leaf: &LeafInput) -> Vec<CutOutline> {
    let (_, outlines) = leaf_shape(&leaf.geometry);
    let burn = leaf.stroke.burn;
    let strokes: &[LeafOutline] = if burn.stroke() {
        leaf.stroke.outlines.as_deref().unwrap_or(&[])
    } else {
        &[]
    };
    let path = outlines
        .iter()
        .enumerate()
        .filter(|_| burn.path())
        .map(|(i, o)| (index_u32(i), o));
    let stroke = strokes
        .iter()
        .enumerate()
        .map(|(n, o)| (stroke_outline(n), o));
    path.chain(stroke)
        .map(|(index, item)| {
            let flattened = flat(item).map(|points| {
                let closed = item.closed && points.len() >= 3;
                (points, closed)
            });
            (index, flattened)
        })
        .collect()
}

/// The shape a leaf runs as outside the raster and its outlines (an image's frame as one closed
/// outline, which every kind but Image runs as a rectangle; a gradient-filled leaf as its
/// outlines, the paint never counts there, `0101` criterion 24).
fn leaf_shape(geometry: &LeafGeometry) -> (LeafShape, Vec<LeafOutline>) {
    let counts = |outlines: &[LeafOutline]| {
        let closed = outlines.iter().filter(|o| o.closed).count();
        (closed, outlines.len() - closed)
    };
    match geometry {
        LeafGeometry::Image { frame, .. } => (LeafShape::Image, vec![frame_outline(frame)]),
        LeafGeometry::Outlines(outlines) => {
            let (closed, open) = counts(outlines);
            (LeafShape::Outlines { closed, open }, outlines.clone())
        }
        LeafGeometry::Gradient { outlines, .. } => {
            let (closed, open) = counts(outlines);
            (LeafShape::Gradient { closed, open }, outlines.clone())
        }
    }
}

/// The hatch unit of one outline set's area (criteria 14, 15), the crosshatch after it, numbered
/// by the set's first outline so a leaf's path hatch runs before its stroke hatch and the two are
/// never merged (`specs/0166` Frage 467 B); `None` when no line falls inside.
fn hatch_unit(set: &[(u32, &LeafOutline)], numbers: &BlockNumbers, stacking: u32) -> Option<Unit> {
    let rings: Vec<Vec<PointUm>> = set.iter().filter_map(|(_, o)| flat(o)).collect();
    let interval = i64::from(numbers.interval.hundredths()) * 10;
    let angle = numbers.options.scan_angle.degrees();
    let mut sets = vec![hatch(&rings, interval, angle)];
    if numbers.options.crosshatch {
        sets.push(hatch(&rings, interval, angle + 90.0));
    }
    sets.retain(|lines| !lines.is_empty());
    (!sets.is_empty()).then_some(Unit {
        shape: UnitShape::Hatch(sets),
        stacking,
        outline: set.first().map_or(0, |&(index, _)| index),
        cut: None,
    })
}
