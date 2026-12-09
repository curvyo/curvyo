//! What a plotter or embroidery page's operations do to their items (`specs/0159-cutting-plotter`
//! `adrs.md` OV2 to OV4): the leaves each operation holds by the nearest rule, and each pair's
//! effect from the family's cache, a live item's from the frame's artwork.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::{ManufacturingSnapshot, ObjectSnapshot, OperationSnapshot, Vec2};
use curvyo_laser_core::job::LeafGeometry;
use curvyo_laser_core::operations::{ChainScope, OperationList};

use super::super::Session;
use super::super::output::effect_cache::{EffectCache, EffectKey};
use super::index::{IndexedLeaf, LeafSource};

/// Per operation in list order, the indexes of the leaves it holds (ascending): the nearest
/// assigned key of each leaf's chain decides, as on a laser page (lead decision 2026-11-29), so an
/// item assigned itself and through its group follows its own assignment only.
pub(in crate::session) fn family_members(
    operations: &[OperationSnapshot],
    leaves: &[IndexedLeaf],
) -> Vec<Vec<usize>> {
    let list = OperationList::new(operations, false);
    let mut members = vec![Vec::new(); operations.len()];
    for (index, leaf) in leaves.iter().enumerate() {
        let Some(assignment) = list.nearest(&leaf.chain, ChainScope::Whole) else {
            continue;
        };
        for at in assignment.operations {
            if let Some(slot) = members.get_mut(at) {
                slot.push(index);
            }
        }
    }
    members
}

/// How far outlines `to` lie from `from` when they are `from` moved and nothing else (within
/// 1e-9 mm per coordinate), else `None`.
pub(in crate::session) fn translation<'a>(
    from: impl Iterator<Item = (&'a [curvyo_geometry_core::OutlineTriple], bool)>,
    to: impl Iterator<Item = (&'a [curvyo_geometry_core::OutlineTriple], bool)>,
) -> Option<Vec2> {
    const EPS: f64 = 1e-9;
    let mut shift: Option<Vec2> = None;
    let mut to = to;
    for (a, closed) in from {
        let (b, b_closed) = to.next()?;
        if closed != b_closed || a.len() != b.len() {
            return None;
        }
        for (&(p, hi, ho), &(q, qi, qo)) in a.iter().zip(b) {
            let d = p.vector_to(q);
            let s = *shift.get_or_insert(d);
            let near = |u: Vec2, v: Vec2| (u.x - v.x).abs() <= EPS && (u.y - v.y).abs() <= EPS;
            if !near(d, s) || !near(hi, qi) || !near(ho, qo) {
                return None;
            }
        }
    }
    if to.next().is_some() {
        return None;
    }
    shift
}

/// One item's effect in one operation.
#[derive(Debug)]
pub(in crate::session) struct PlacedEffect<E> {
    /// The leaf's index in the page's leaves.
    pub(in crate::session) leaf: usize,
    /// The effect, from the leaf's committed or live input.
    pub(in crate::session) effect: Arc<E>,
    /// How far a move drag has carried the item: the held effect is drawn moved by it.
    pub(in crate::session) shift: Vec2,
}

/// The effects of a family page's operations, in list order.
#[derive(Debug)]
pub(in crate::session) struct Checked<E> {
    /// The leaves of the page.
    pub(in crate::session) leaves: Arc<[IndexedLeaf]>,
    /// Per operation in list order, its items' effects in leaf order (an operation of an unknown
    /// kind holds none).
    pub(in crate::session) ops: Vec<Vec<PlacedEffect<E>>>,
}

/// What reads a leaf's input: the operation, the leaf, its geometry and its live object.
pub(in crate::session) type InputOf<'a, I> = dyn Fn(&OperationSnapshot, &IndexedLeaf, &LeafGeometry, Option<&ObjectSnapshot>) -> Option<I>
    + 'a;

/// A family's cache with what makes and compares its inputs.
pub(in crate::session) struct Family<'a, I, E> {
    /// The cache.
    pub(in crate::session) cache: &'a RefCell<EffectCache<I, E>>,
    /// The input of a leaf with `geometry` in operation `op`, its object when it is live; `None`
    /// when the operation does nothing to it.
    pub(in crate::session) input: &'a InputOf<'a, I>,
    /// The input of an item of `op` that is no leaf (a CNC Face of the work area: the page
    /// rectangle), `None` for the others; its effect is placed after the operation's leaves,
    /// at the leaf index past the page's last.
    pub(in crate::session) ambient: &'a dyn Fn(&OperationSnapshot) -> Option<I>,
    /// The effect of an input.
    pub(in crate::session) build: &'a dyn Fn(&I) -> E,
    /// How far `to` lies from `from` when it is `from` moved and nothing else.
    pub(in crate::session) shift: &'a dyn Fn(&I, &I) -> Option<Vec2>,
}

/// The live leaves of `objects`: own items whose artwork differs from the drawing read's, by leaf
/// index, with the geometry the artwork gives them on the page.
fn live_leaves<'a>(
    session: &Session,
    manufacturing: &ManufacturingSnapshot,
    leaves: &[IndexedLeaf],
    objects: &'a [ObjectSnapshot],
) -> HashMap<usize, (LeafGeometry, &'a ObjectSnapshot)> {
    let read = session.document_read();
    let drawn: HashMap<_, &ObjectSnapshot> = read.drawn.iter().map(|o| (o.id(), o)).collect();
    let artwork: HashMap<_, &ObjectSnapshot> = objects.iter().map(|o| (o.id(), o)).collect();
    let Some(&map) = super::super::output::page_maps(session, manufacturing).first() else {
        return HashMap::new();
    };
    let mut live = HashMap::new();
    for (index, leaf) in leaves.iter().enumerate() {
        let (LeafSource::Own(_), Some([id])) = (leaf.source, leaf.chain.first().map(Vec::as_slice))
        else {
            continue;
        };
        let Some(&object) = artwork.get(id) else {
            continue;
        };
        if drawn.get(id).is_some_and(|d| *d == object) {
            continue;
        }
        if let Some(geometry) = super::super::output::leaf_geometry(object, map) {
            live.insert(index, (geometry, object));
        }
    }
    live
}

impl Session {
    /// The effects of `operations` on the leaves of `manufacturing`, each from `family`'s cache:
    /// reused while its input is equal, else built and counted. With `live` (the frame's artwork
    /// when it differs from the drawing read) a changed own item takes its input from there into
    /// its live slot, a moved one keeps its held effect with the move as its shift; without it
    /// every effect is the committed one (the job, the Toolpath view and the checks, OV6).
    pub(in crate::session) fn check_effects<I: PartialEq, E>(
        &self,
        manufacturing: &ManufacturingSnapshot,
        operations: &[OperationSnapshot],
        live: Option<&[ObjectSnapshot]>,
        family: &Family<'_, I, E>,
    ) -> Checked<E> {
        let leaves = self.output_leaves(manufacturing);
        let geometry = self.leaf_geometries(manufacturing, &leaves);
        let members = family_members(operations, &leaves);
        let live_leaves = live
            .map(|objects| live_leaves(self, manufacturing, &leaves, objects))
            .unwrap_or_default();
        let mut cache = family.cache.borrow_mut();
        cache.for_page(manufacturing.id);
        let mut seen = HashSet::new();
        let mut live_seen = HashSet::new();
        let mut ops = Vec::with_capacity(operations.len());
        for (op, members) in operations.iter().zip(&members) {
            let mut placed = Vec::new();
            for &index in members {
                let leaf = &leaves[index];
                let Some(input) = geometry[index]
                    .as_ref()
                    .and_then(|g| (family.input)(op, leaf, g, None))
                else {
                    continue;
                };
                let key: EffectKey = (op.id, leaf.chain.clone());
                let committed = cache.committed(&key, input, family.build);
                let mut effect = PlacedEffect {
                    leaf: index,
                    effect: committed,
                    shift: Vec2::ZERO,
                };
                if let Some((g, object)) = live_leaves.get(&index)
                    && let Some(live_input) = (family.input)(op, leaf, g, Some(object))
                {
                    let shift = cache
                        .committed_input(&key)
                        .and_then(|held| (family.shift)(held, &live_input));
                    if let Some(shift) = shift {
                        effect.shift = shift;
                    } else {
                        effect.effect = cache.live(&key, live_input, family.build);
                        live_seen.insert(key.clone());
                    }
                }
                seen.insert(key);
                placed.push(effect);
            }
            if let Some(input) = (family.ambient)(op) {
                let key: EffectKey = (op.id, Vec::new());
                placed.push(PlacedEffect {
                    leaf: leaves.len(),
                    effect: cache.committed(&key, input, family.build),
                    shift: Vec2::ZERO,
                });
                seen.insert(key);
            }
            ops.push(placed);
        }
        cache.retain(&seen, live.map(|_| &live_seen));
        Checked { leaves, ops }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Point, RectBounds};

    use super::super::super::Session;
    use super::*;

    #[test]
    fn an_item_assigned_itself_and_through_its_group_runs_only_in_its_own_operation() {
        let mut s = Session::new(159_201);
        s.resize_viewport(1200.0, 800.0);
        s.add_page_of_kind("curvyo.cutter", None).unwrap();
        let at = s.active_page().origin;
        let rect = |s: &mut Session, dx: f64| {
            s.document.create_rect(RectBounds::from_corners(
                Point::new(at.x + 10.0 + dx, at.y + 10.0),
                Point::new(at.x + 20.0 + dx, at.y + 20.0),
            ))
        };
        let (a, b) = (rect(&mut s, 0.0), rect(&mut s, 20.0));
        let group = s.document.group_objects(&[a, b]).unwrap();
        s.selection.set(&[group]);
        s.press_plotter_kind("cut", false).unwrap();
        s.selection.set(&[b]);
        let draw = s.press_plotter_kind("draw", false).unwrap();
        // `a` itself, not its group: a press on a grouped item assigns the group.
        s.document
            .set_operation_members(draw, &[vec![a]], true)
            .unwrap();
        s.document
            .set_operation_members(draw, &[vec![group]], false)
            .unwrap();
        let page = s.active_plotter().unwrap();
        let m = s.document.manufacturing(page.id).unwrap();
        let leaves = s.output_leaves(&m);
        let members = family_members(&page.operations, &leaves);
        let node = |i: usize| leaves[i].chain[0][0];
        let held: Vec<Vec<_>> = members
            .iter()
            .map(|m| m.iter().map(|&i| node(i)).collect())
            .collect();
        let cut = page
            .operations
            .iter()
            .position(|o| o.kind.as_deref() == Some("cut"));
        let draw = page
            .operations
            .iter()
            .position(|o| o.kind.as_deref() == Some("draw"));
        assert_eq!(held[cut.unwrap()], vec![b], "the group's Cut holds b only");
        assert_eq!(held[draw.unwrap()], vec![a], "a follows its own Draw");
    }
}
