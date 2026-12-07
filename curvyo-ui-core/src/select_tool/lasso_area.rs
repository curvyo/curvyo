//! Which selection units a closed lasso area selects (`specs/s4h2-select-lasso-area/`
//! criteria 7 to 14, 19).
//!
//! A unit (a leaf, or a group as one object) is selected when the lasso's closed outline touches
//! ANY of its outlines (within [`LINE_TOLERANCE`]) or EVERY one of its outlines lies inside the
//! closed envelope of the lasso (`LassoEnvelope`: holes of overlapping or self-crossing loops
//! are inside, adrs L8). A container the loop lies inside without crossing is never selected,
//! because its outline points are outside the envelope. Outlines are flattened once when the gesture starts; one
//! pointer event then costs a box test per unit and exact tests only where boxes overlap.

use curvyo_document_core::{NodeId, ObjectSnapshot, Point, Tolerance, Vec2};
use curvyo_geometry_core::{LassoEnvelope, OutlineTriple, flatten_outline};

use crate::lasso_polygon::{chords_touch, edges, line_bounds};
use crate::units::Units;

/// How far from the lasso line an outline may lie and still count as crossing it (criterion 12).
pub(crate) const LINE_TOLERANCE: Tolerance = Tolerance::from_mm(0.001);

/// The tolerance outlines are flattened at (the spec's 0.01 mm).
const FLATTEN_TOLERANCE: Tolerance = Tolerance::from_mm(0.01);

/// One flattened outline.
#[derive(Debug, Clone, PartialEq)]
struct Flat {
    points: Vec<Point>,
    closed: bool,
}

/// One selectable unit: its id (a leaf, or the group), its flattened outlines and their extent.
#[derive(Debug, Clone, PartialEq)]
struct AreaUnit {
    id: NodeId,
    /// `[min_x, max_x, min_y, max_y]` of every outline point.
    extent: [f64; 4],
    outlines: Vec<Flat>,
}

/// The candidates of a lasso gesture, read once at the press: the document does not change under
/// a drag.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LassoArea {
    units: Vec<AreaUnit>,
}

impl LassoArea {
    /// The units of the context that may be hit: the leaves of `pickable` (not hidden, not
    /// locked), grouped by `units`, plus the clip leaves of the clip groups among `all`; in the
    /// order their first leaf appears. A unit whose artwork is not ready is left out, as the
    /// marquee does.
    pub(crate) fn build(
        pickable: &[ObjectSnapshot],
        all: &[ObjectSnapshot],
        units: &Units,
        artwork: &crate::VariableArtworkLookup<'_>,
    ) -> Self {
        let mut built: Vec<(NodeId, Option<Vec<Flat>>)> = Vec::new();
        let mut at: std::collections::HashMap<NodeId, usize> = std::collections::HashMap::new();
        let mut add = |unit: NodeId, outlines: Option<Vec<Flat>>, create: bool| {
            let index = match at.get(&unit) {
                Some(&index) => index,
                None if create => {
                    at.insert(unit, built.len());
                    built.push((unit, Some(Vec::new())));
                    built.len() - 1
                }
                None => return,
            };
            match (&mut built[index].1, outlines) {
                (Some(held), Some(more)) => held.extend(more),
                (slot, None) => *slot = None,
                (None, Some(_)) => {}
            }
        };
        let clips = units.clip_mask();
        for leaf in pickable.iter().filter(|leaf| !clips.is_clip(leaf.id())) {
            let outlines = leaf_flat_outlines(leaf, units, artwork);
            add(units.unit_of(leaf.id()), outlines, true);
        }
        for clip in all.iter().filter(|leaf| clips.is_clip(leaf.id())) {
            let unit = units.unit_of(clip.id());
            if units.is_inert(clip.id()) || units.is_inert(unit) {
                continue;
            }
            add(unit, own_flat_outlines(clip, artwork), false);
        }
        let units = built
            .into_iter()
            .filter_map(|(id, outlines)| {
                let outlines: Vec<Flat> = outlines?;
                let extent = extent_of(&outlines)?;
                Some(AreaUnit {
                    id,
                    extent,
                    outlines,
                })
            })
            .collect();
        Self { units }
    }

    /// The units the closed `line` selects, in the order of [`LassoArea::build`] (criteria 7 to
    /// 12, 20 to 24); `envelope` is the envelope of that same `line`. Fewer than three points
    /// enclose no area: only crossing counts then.
    pub(crate) fn units_in(&self, line: &[Point], envelope: &LassoEnvelope) -> Vec<NodeId> {
        let Some(bounds) = line_bounds(line, LINE_TOLERANCE) else {
            return Vec::new();
        };
        let grow = LINE_TOLERANCE.as_mm();
        let edge_list: Vec<([f64; 4], Point, Point)> = edges(line)
            .map(|(a, b)| {
                (
                    [
                        a.x.min(b.x) - grow,
                        a.x.max(b.x) + grow,
                        a.y.min(b.y) - grow,
                        a.y.max(b.y) + grow,
                    ],
                    a,
                    b,
                )
            })
            .collect();
        self.units
            .iter()
            .filter(|unit| {
                let [min_x, max_x, min_y, max_y] = unit.extent;
                if max_x < bounds.min.x
                    || min_x > bounds.max.x
                    || max_y < bounds.min.y
                    || min_y > bounds.max.y
                {
                    return false;
                }
                let near: Vec<&([f64; 4], Point, Point)> = edge_list
                    .iter()
                    .filter(|(b, _, _)| {
                        b[1] >= min_x - grow
                            && b[0] <= max_x + grow
                            && b[3] >= min_y - grow
                            && b[2] <= max_y + grow
                    })
                    .collect();
                unit_touches(unit, &near)
                    || unit
                        .outlines
                        .iter()
                        .all(|o| o.points.first().is_some_and(|&p| envelope.contains(p)))
            })
            .map(|unit| unit.id)
            .collect()
    }
}

/// Whether a chord of an outline of `unit` touches one of the `near` lasso edges.
fn unit_touches(unit: &AreaUnit, near: &[&([f64; 4], Point, Point)]) -> bool {
    if near.is_empty() {
        return false;
    }
    let grow = LINE_TOLERANCE.as_mm();
    unit.outlines.iter().any(|outline| {
        let points = &outline.points;
        let count = points.len();
        let chords = if outline.closed && count > 2 {
            count
        } else {
            count.saturating_sub(1).max(usize::from(count == 1))
        };
        (0..chords).any(|i| {
            let (p, q) = (points[i], points[(i + 1) % count]);
            let (min_x, max_x) = (p.x.min(q.x) - grow, p.x.max(q.x) + grow);
            let (min_y, max_y) = (p.y.min(q.y) - grow, p.y.max(q.y) + grow);
            near.iter().any(|(b, a, c)| {
                b[1] >= min_x
                    && b[0] <= max_x
                    && b[3] >= min_y
                    && b[2] <= max_y
                    && chords_touch(*a, *c, p, q, LINE_TOLERANCE)
            })
        })
    })
}

fn extent_of(outlines: &[Flat]) -> Option<[f64; 4]> {
    let mut points = outlines.iter().flat_map(|o| o.points.iter());
    let first = points.next()?;
    let mut extent = [first.x, first.x, first.y, first.y];
    for p in points {
        extent = [
            extent[0].min(p.x),
            extent[1].max(p.x),
            extent[2].min(p.y),
            extent[3].max(p.y),
        ];
    }
    Some(extent)
}

/// What a leaf shows as outlines in its context: the visible part of a leaf of a clip group that
/// is not entered, else its own outlines. `None` when its artwork is not ready.
fn leaf_flat_outlines(
    leaf: &ObjectSnapshot,
    units: &Units,
    artwork: &crate::VariableArtworkLookup<'_>,
) -> Option<Vec<Flat>> {
    if let Some(visible) = units.clip_mask().visible_outlines(leaf) {
        return Some(
            visible
                .into_iter()
                .filter(|(points, _)| points.iter().all(|p| p.x.is_finite() && p.y.is_finite()))
                .map(|(points, closed)| Flat { points, closed })
                .collect(),
        );
    }
    own_flat_outlines(leaf, artwork)
}

fn own_flat_outlines(
    leaf: &ObjectSnapshot,
    artwork: &crate::VariableArtworkLookup<'_>,
) -> Option<Vec<Flat>> {
    let triples = outline_triples(leaf, artwork)?;
    let flat: Vec<Flat> = triples
        .iter()
        .filter(|(anchors, _)| {
            anchors
                .iter()
                .all(|(p, _, _)| p.x.is_finite() && p.y.is_finite())
        })
        .map(|(anchors, closed)| Flat {
            points: flatten_outline(anchors, *closed, FLATTEN_TOLERANCE),
            closed: *closed,
        })
        .filter(|flat| !flat.points.is_empty())
        .collect();
    if flat.is_empty() {
        let (min, max) = crate::object_bounds::object_outline_bounds(leaf);
        return Some(vec![Flat {
            points: vec![min, Point::new(max.x, min.y), max, Point::new(min.x, max.y)],
            closed: true,
        }]);
    }
    Some(flat)
}

/// The outlines of one leaf as `(anchors, closed)`: a text's laid-out glyphs, an image's four
/// edges, a compound path's every subpath, a clone's picture, an evaluated curve, width-point
/// artwork. `None` when the artwork is not ready.
fn outline_triples(
    leaf: &ObjectSnapshot,
    artwork: &crate::VariableArtworkLookup<'_>,
) -> Option<Vec<(Vec<OutlineTriple>, bool)>> {
    if let Some(extent) = leaf
        .drawn_path()
        .and_then(|path| path.series_extent.as_ref())
    {
        return Some(vec![(
            extent
                .0
                .iter()
                .map(|&p| (p, Vec2::ZERO, Vec2::ZERO))
                .collect(),
            true,
        )]);
    }
    if let Some(path) = leaf
        .drawn_path()
        .filter(|path| !path.width_points.is_empty())
    {
        let computed = artwork(path)?;
        let (fill, outline) = computed.as_ref().clone();
        let mut all = outline_triples(&ObjectSnapshot::Path(fill), artwork)?;
        if let Some(outline) = outline {
            all.extend(outline_triples(&ObjectSnapshot::Path(outline), artwork)?);
        }
        return Some(all);
    }
    if crate::hit_test_object::needs_curve_evaluation(leaf) {
        return crate::evaluate_object(leaf)
            .ok()
            .and_then(|evaluated| outline_triples(&evaluated, artwork));
    }
    if let Some(picture) = leaf.picture() {
        let mut all = Vec::new();
        for part in picture {
            all.extend(outline_triples(part, artwork)?);
        }
        return Some(all);
    }
    Some(match leaf {
        ObjectSnapshot::Text(_) => crate::clip::clip_outlines(leaf)
            .into_iter()
            .map(|anchors| (anchors, true))
            .collect(),
        ObjectSnapshot::Image(image) => crate::image_frame::frame_outline(image),
        ObjectSnapshot::RegistrationMark(mark) => outline_triples(
            &ObjectSnapshot::Path(curvyo_document_core::mark_path(mark)),
            artwork,
        )?,
        _ => crate::boolean::outlines_of(leaf),
    })
}

#[cfg(test)]
#[path = "lasso_area_tests.rs"]
mod tests;
