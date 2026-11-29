//! What the Operations view draws of a leaf in an operation that takes Burns (`specs/0166`
//! criterion 17, `adrs.md` B11): the leaf's own or operation's value, its centre line or edge
//! and its stroke area, never the fill-plus-outline pair.

use std::collections::{BTreeMap, HashSet};

use curvyo_document_core::{ItemRecord, NodeId, ObjectSnapshot, OperationSnapshot};
use curvyo_laser_core::operations::{KindRead, OperationKind};
use curvyo_laser_core::settings::{
    Burn, built_in_burn, burn_of, read_options, read_own_burn, takes_burn,
};

use super::super::Session;
use super::super::stroke_areas::{profiled_stroke, stroked_outlines};
use super::look::looked_ids;

/// The Burns an operation runs a leaf with before the leaf's built-in default is known: the
/// leaf's own value or the operation's (`specs/0166` B11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) struct BurnPick {
    kind: OperationKind,
    set: Option<Burn>,
    /// The leaf's own value is damaged: it runs nothing there.
    damaged: bool,
}

/// The Burns of one operation: its own and its items' own values, as stored.
#[derive(Debug, Default)]
pub(in crate::session) struct OpBurns {
    operation: Option<Burn>,
    own: BTreeMap<String, serde_json::Value>,
}

/// The stroke area of a leaf as one closed path under its id (`stroke_areas.rs`).
pub(super) type StrokeShapes<'a> = dyn Fn(&ObjectSnapshot) -> Option<ObjectSnapshot> + 'a;

/// The Burns pick of the leaf with membership key text `key` in an operation of `kind`.
pub(super) fn burn_pick(kind: OperationKind, burns: &OpBurns, key: &str) -> BurnPick {
    let own = burns.own.get(key).map(read_own_burn);
    BurnPick {
        kind,
        set: own.and_then(Result::ok).or(burns.operation),
        damaged: own.is_some_and(|read| read.is_err()),
    }
}

/// `object` without its width profile: its centre line or closed edge, what Path burns
/// (`specs/0166` B11; the Operations view never draws the fill-plus-outline pair).
pub(super) fn centre(object: &ObjectSnapshot) -> ObjectSnapshot {
    match object {
        ObjectSnapshot::Path(path) if !path.width_points.is_empty() => {
            let mut path = path.clone();
            path.width_points.clear();
            ObjectSnapshot::Path(path)
        }
        other => other.clone(),
    }
}

/// The shapes `object` burns in one operation by `pick`: its centre when the path burns, its
/// stroke area from `strokes` when the stroke burns (`None` without one); nothing when the
/// item's own value is damaged.
pub(super) fn burn_parts(
    object: &ObjectSnapshot,
    pick: BurnPick,
    strokes: &StrokeShapes<'_>,
) -> (Option<ObjectSnapshot>, Option<ObjectSnapshot>) {
    if pick.damaged {
        return (None, None);
    }
    let built_in = built_in_burn(pick.kind, profiled_stroke(object));
    let burn = burn_of(None, pick.set, built_in);
    (
        burn.path().then(|| centre(object)),
        if burn.stroke() { strokes(object) } else { None },
    )
}

/// The shapes `object` burns in one operation by `pick` (Path its centre, Stroke its stroke
/// area from `strokes`, Both both); empty when it burns nothing there (Frage 469 A). A Cut-out
/// with Both burns the outer contour of the union of the two areas, as the job does
/// (`specs/0166` criterion 7).
pub(super) fn burn_shapes(
    object: &ObjectSnapshot,
    pick: BurnPick,
    session: &Session,
) -> Vec<ObjectSnapshot> {
    let (path, stroke) = burn_parts(object, pick, &|o| session.stroke_shape(o));
    if pick.kind == OperationKind::CutOut
        && let (Some(path), Some(stroke)) = (&path, &stroke)
    {
        return session.cut_out_union(path, stroke).into_iter().collect();
    }
    path.into_iter().chain(stroke).collect()
}

/// The outlines of `list` as kernel operands.
fn operand(
    list: &[(Vec<curvyo_geometry_core::OutlineTriple>, bool)],
) -> Vec<curvyo_geometry_core::Outline<'_>> {
    list.iter()
        .map(|(anchors, closed)| curvyo_geometry_core::Outline::new(anchors, *closed))
        .collect()
}

/// The outer contours of the union of `path`'s area and `stroke`'s (one closed path each), as
/// one path under `path`'s id and style: what a Cut-out with Both runs of a leaf, margin aside
/// (`specs/0166` criterion 7, `operation_cut_out.rs`); `None` when the kernel refuses them.
/// Memoised by `Session::cut_out_union`.
pub(in crate::session) fn union_shape(
    path: &ObjectSnapshot,
    stroke: &ObjectSnapshot,
) -> Option<ObjectSnapshot> {
    use curvyo_document_core::{
        AnchorId, Length, NewAnchor, PathSnapshot, SubpathSnapshot, Tolerance,
    };
    let own = stroked_outlines(path);
    let loops = stroked_outlines(stroke);
    let (own, loops) = (operand(&own), operand(&loops));
    let contours = curvyo_laser_core::operations::cut_out_contours(
        &[&own, &loops],
        Length::from_mm(0.0),
        Tolerance::from_mm(curvyo_laser_core::job::FLATTEN_MM),
    )
    .ok()?;
    let anchors = |contour: &Vec<curvyo_document_core::Point>| -> Vec<NewAnchor> {
        contour
            .iter()
            .zip(0_u64..)
            .map(|(&at, n)| NewAnchor::corner(AnchorId::new(0, n), at))
            .collect()
    };
    let (first, rest) = contours.split_first()?;
    let ObjectSnapshot::Path(template) = stroke else {
        return None;
    };
    Some(ObjectSnapshot::Path(PathSnapshot {
        id: path.id(),
        closed: true,
        style: path.style().clone(),
        anchors: anchors(first),
        extra_subpaths: rest
            .iter()
            .map(|contour| SubpathSnapshot {
                closed: true,
                anchors: anchors(contour),
            })
            .collect(),
        ..template.clone()
    }))
}

impl Session {
    /// The Burns of each of `operations` (`specs/0166` B11).
    pub(super) fn op_burns(&self, operations: &[OperationSnapshot]) -> Vec<OpBurns> {
        operations
            .iter()
            .map(|op| {
                let Some(kind) = KindRead::of(op.kind.as_deref())
                    .known()
                    .filter(|&k| takes_burn(k))
                else {
                    return OpBurns::default();
                };
                OpBurns {
                    operation: read_options(op.options.as_ref(), kind)
                        .ok()
                        .and_then(|o| o.burn),
                    own: self
                        .document
                        .operation_records(op.id, ItemRecord::Burn)
                        .unwrap_or_default(),
                }
            })
            .collect()
    }

    /// The ids of the active laser page's items its Operations view draws by their looks, while
    /// it does: the canvas leaves their width profiles unexpanded (`specs/0166` B11).
    pub(in crate::session) fn burn_looked_ids(&self) -> Option<HashSet<NodeId>> {
        if !self.operations_view_on() {
            return None;
        }
        Some(looked_ids(&self.operation_look_table()?))
    }
}
