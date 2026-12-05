//! Memoises the area each leaf's stroke paints, in document space, on its exact source snapshot
//! (`specs/0166-stroke-burn` `adrs.md` B9): the one result the job and the Operations view read.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::{
    AnchorId, AnchorKind, Angle, CurveKind, DashPattern, Markers, NewAnchor, NodeId,
    ObjectSnapshot, PathSnapshot, SubpathSnapshot,
};
use curvyo_geometry_core::{OffsetAnchor, OutlineTriple};

/// The closed loops of one stroke area: outer loops positive, holes negative.
pub(super) type StrokeLoops = Arc<[Vec<OffsetAnchor>]>;

/// How many results each leaf id keeps, least recently used first out (the `WidthOutlines`
/// pattern: a clone's members draw under their original's ids).
const KEPT_PER_LEAF: usize = 8;

#[derive(Debug)]
struct Entry {
    source: ObjectSnapshot,
    result: Option<StrokeLoops>,
}

/// The memo: the latest results per leaf id, newest last.
#[derive(Debug, Default)]
pub(super) struct StrokeAreas {
    entries: HashMap<NodeId, Vec<Entry>>,
}

impl StrokeAreas {
    /// The memoised result for `source`, `None` on a miss.
    #[allow(clippy::option_option)] // a miss differs from a kept "no stroke"
    fn cached(&mut self, source: &ObjectSnapshot) -> Option<Option<StrokeLoops>> {
        let kept = self.entries.get_mut(&source.id())?;
        let at = kept.iter().position(|entry| entry.source == *source)?;
        let entry = kept.remove(at);
        let result = entry.result.clone();
        kept.push(entry);
        Some(result)
    }

    /// Keeps `result` for `source`.
    fn keep(&mut self, source: &ObjectSnapshot, result: Option<StrokeLoops>) {
        let kept = self.entries.entry(source.id()).or_default();
        if kept.len() >= KEPT_PER_LEAF {
            kept.remove(0);
        }
        kept.push(Entry {
            source: source.clone(),
            result,
        });
    }

    /// Forgets every leaf not in `ids`.
    pub(in crate::session) fn retain(&mut self, ids: &HashSet<NodeId>) {
        self.entries.retain(|id, _| ids.contains(id));
    }
}

/// The outlines a leaf's stroke follows, as the job burns its path (`job_subpaths`, so a
/// `job: false` part never burns, ADR 0091 P6); none for an image, a dimension or a mark.
pub(super) fn stroked_outlines(object: &ObjectSnapshot) -> Vec<(Vec<OutlineTriple>, bool)> {
    match object {
        ObjectSnapshot::Primitive(primitive) => {
            let drawn = curvyo_document_core::drawing_outline_of_rotated(
                &primitive.shape,
                primitive.rotation,
            );
            let anchors = drawn
                .anchors
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            vec![(anchors, drawn.closed)]
        }
        ObjectSnapshot::Image(_)
        | ObjectSnapshot::Dimension(_)
        | ObjectSnapshot::RegistrationMark(_) => Vec::new(),
        _ => object.drawn_path().map_or_else(Vec::new, |path| {
            path.job_subpaths()
                .map(|sub| {
                    let anchors = sub
                        .anchors
                        .iter()
                        .map(|a| (a.point, a.handle_in, a.handle_out))
                        .collect();
                    (anchors, sub.closed)
                })
                .collect()
        }),
    }
}

/// Whether `object` is a path with a width profile that draws a stroke: its built-in Burns is
/// Stroke (Frage 465 B, `adrs.md` B4).
pub(super) fn profiled_stroke(object: &ObjectSnapshot) -> bool {
    object
        .drawn_path()
        .is_some_and(|path| !path.width_points.is_empty())
        && curvyo_ui_core::draws_stroke(object.style())
}

impl super::Session {
    /// The area `object`'s stroke paints, document space, as Stroke to path makes it (markers
    /// off, `0018` Question 5); `None` when it paints nothing or has no outline.
    pub(super) fn stroke_loops(&self, object: &ObjectSnapshot) -> Option<StrokeLoops> {
        if !curvyo_ui_core::draws_stroke(object.style()) {
            return None;
        }
        let profiled: Option<PathSnapshot> = object
            .drawn_path()
            .filter(|path| !path.width_points.is_empty())
            .cloned();
        if let Some(found) = self.stroke_areas.borrow_mut().cached(object) {
            return found;
        }
        let result = {
            let outlines = stroked_outlines(object);
            let artwork = |path: &PathSnapshot| self.width_artwork(path);
            curvyo_ui_core::stroke_area(
                object.style(),
                &outlines,
                false,
                profiled.as_ref(),
                &artwork,
            )
            .ok()
            .flatten()
            .filter(|rings| !rings.is_empty())
            .map(StrokeLoops::from)
        };
        // The artwork lookup above borrows the width memo, never this one.
        self.stroke_areas.borrow_mut().keep(object, result.clone());
        result
    }

    /// The stroke area of `object` as one closed path under its id, for the Operations view
    /// (`adrs.md` B11).
    pub(super) fn stroke_shape(&self, object: &ObjectSnapshot) -> Option<ObjectSnapshot> {
        let rings = self.stroke_loops(object)?;
        let anchors = |ring: &Vec<OffsetAnchor>| -> Vec<NewAnchor> {
            ring.iter()
                .zip(0_u64..)
                .map(|(a, n)| NewAnchor {
                    id: AnchorId::new(0, n),
                    point: a.point,
                    handle_in: a.handle_in,
                    handle_out: a.handle_out,
                    kind: if a.smooth {
                        AnchorKind::Asymmetric
                    } else {
                        AnchorKind::Corner
                    },
                })
                .collect()
        };
        let mut style = object.style().clone();
        style.fill.enabled = false;
        style.stroke.dash = DashPattern::default();
        style.stroke.markers = Markers::default();
        let path = PathSnapshot {
            id: object.id(),
            closed: true,
            style,
            anchors: anchors(rings.first()?),
            extra_subpaths: rings[1..]
                .iter()
                .map(|ring| SubpathSnapshot {
                    closed: true,
                    anchors: anchors(ring),
                })
                .collect(),
            curve_kind: CurveKind::Bezier,
            spiro_transform: None,
            width_points: Vec::new(),
            paint_runs: Vec::new(),
            series_extent: None,
            rotation: Angle::from_radians(0.0),
        };
        Some(ObjectSnapshot::Path(path))
    }
}
