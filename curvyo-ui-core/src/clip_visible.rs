//! The visible box of each leaf of one clip group, computed once on demand and reused while its
//! outlines stay put or only move by one affine map (`specs/0067-clipping` criterion 9, ADR 0109
//! §5).

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use curvyo_document_core::{Affine, NodeId, ObjectSnapshot, Point, Vec2};
use curvyo_geometry_core::OutlineTriple;

use crate::clip::{clip_area_of, clip_outlines, leaf_outlines, pieces_box, visible_pieces_of};

/// The box a leaf of a clip group counts by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeafBox {
    /// The box of its visible part, corners `min` and `max` in document mm.
    Box(Point, Point),
    /// Nothing of it shows (a clip leaf, or a leaf wholly outside its clips): it stays in its
    /// unit but adds nothing to a box.
    Hidden,
}

/// One leaf of a clip group as read.
#[derive(Debug, Clone)]
pub struct VisibleMember {
    /// The leaf as laid out (a text's glyphs attached).
    pub leaf: ObjectSnapshot,
    /// The clips it is drawn inside, from its innermost clip group up to this group's clip.
    pub chain: Vec<ObjectSnapshot>,
    /// Whether it is the clip of a clip group nested in this one (never drawn).
    pub is_clip: bool,
}

/// How a leaf of the group counts, as computed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Counted {
    /// By the box of these visible pieces; the first `.1` of them are closed outlines, the
    /// rest open pieces.
    Pieces(Arc<Vec<Vec<Point>>>, usize),
    /// By nothing.
    Hidden,
    /// By its own box: the clip of a group where nothing shows (criterion 22c).
    Own,
}

#[derive(Debug, Clone)]
struct Boxes {
    leaves: HashMap<NodeId, Counted>,
    clip: Counted,
}

impl Boxes {
    fn moved(&self, delta: Vec2) -> Self {
        let leaves = self
            .leaves
            .iter()
            .map(|(&id, counted)| {
                let moved = match counted {
                    Counted::Pieces(pieces, closed) => Counted::Pieces(
                        Arc::new(
                            pieces
                                .iter()
                                .map(|piece| piece.iter().map(|p| p.translated(delta)).collect())
                                .collect(),
                        ),
                        *closed,
                    ),
                    other => other.clone(),
                };
                (id, moved)
            })
            .collect();
        Self {
            leaves,
            clip: self.clip.clone(),
        }
    }
}

/// The visible boxes of the leaves of one clip group: the inputs as read, the boxes computed on
/// first demand, once.
#[derive(Debug)]
pub struct GroupVisible {
    clip: ObjectSnapshot,
    members: Vec<VisibleMember>,
    /// Each member's index in `members`.
    index: HashMap<NodeId, usize>,
    /// Every input outline in one order (the clip, then each member and its chain): what
    /// [`GroupVisible::reuse`] compares.
    shape: Vec<Vec<OutlineTriple>>,
    /// The ids and clip flags of the inputs in that order.
    keys: Vec<(NodeId, bool)>,
    boxes: OnceLock<Boxes>,
}

impl GroupVisible {
    /// The visible boxes of the clip group of `clip` over `members`, not computed yet.
    #[must_use]
    pub fn new(clip: ObjectSnapshot, members: Vec<VisibleMember>) -> Self {
        let mut shape = clip_outlines(&clip);
        let mut keys = vec![(clip.id(), true)];
        for member in &members {
            keys.push((member.leaf.id(), member.is_clip));
            shape.extend(leaf_outlines(&member.leaf).into_iter().map(|(o, _)| o));
            for link in &member.chain {
                keys.push((link.id(), true));
            }
        }
        let index = members
            .iter()
            .enumerate()
            .map(|(at, member)| (member.leaf.id(), at))
            .collect();
        Self {
            clip,
            members,
            index,
            shape,
            keys,
            boxes: OnceLock::new(),
        }
    }

    /// The box `leaf` counts by, computed on first demand; `None` when it is neither this
    /// group's clip nor one of its members. A leaf given as a live edit that moved it by one
    /// affine map from the read (a drag of the whole group) counts by its visible pieces mapped
    /// the same way; one changed otherwise by its own box.
    #[must_use]
    pub fn leaf_box(&self, leaf: &ObjectSnapshot) -> Option<LeafBox> {
        Some(match self.counted(leaf)? {
            Counted::Own => {
                let (min, max) = crate::object_bounds::object_outline_bounds(leaf);
                LeafBox::Box(min, max)
            }
            Counted::Hidden => LeafBox::Hidden,
            Counted::Pieces(pieces, _) => {
                let held = self.index.get(&leaf.id()).map(|&at| &self.members[at].leaf);
                let found = match held.filter(|&held| held != leaf) {
                    None => pieces_box(&pieces),
                    Some(held) => {
                        let Some(map) = fitted_map(held, leaf) else {
                            // Not one affine move of the read (never in a Select drag): its own box.
                            let (min, max) = crate::object_bounds::object_outline_bounds(leaf);
                            return Some(LeafBox::Box(min, max));
                        };
                        let mapped: Vec<Vec<Point>> = pieces
                            .iter()
                            .map(|piece| piece.iter().map(|&p| map.apply_point(p)).collect())
                            .collect();
                        pieces_box(&mapped)
                    }
                };
                found.map_or(LeafBox::Hidden, |(min, max)| LeafBox::Box(min, max))
            }
        })
    }

    /// The outlines of the visible part of the member `leaf` as read, each with whether it is
    /// closed: `None` when it is not a member or counts by its own box (the clip of a group where
    /// nothing shows), empty when nothing of it shows.
    #[must_use]
    pub fn visible_outlines(&self, leaf: &ObjectSnapshot) -> Option<Vec<(Vec<Point>, bool)>> {
        match self.counted(leaf)? {
            Counted::Own => None,
            Counted::Hidden => Some(Vec::new()),
            Counted::Pieces(pieces, closed) => Some(
                pieces
                    .iter()
                    .enumerate()
                    .map(|(at, piece)| (piece.clone(), at < closed))
                    .collect(),
            ),
        }
    }

    /// The outlines of the visible part of the member `leaf` as drawn now, each with whether it
    /// is closed: those as read, mapped by the affine fit when `leaf` was moved as a whole since
    /// (a live drag). `None` when it is not a member, counts by its own box, or was changed
    /// otherwise; empty when nothing of it shows.
    #[must_use]
    pub fn shown_outlines(&self, leaf: &ObjectSnapshot) -> Option<Vec<(Vec<Point>, bool)>> {
        let Counted::Pieces(pieces, closed) = self.counted(leaf)? else {
            return self.visible_outlines(leaf);
        };
        let held = self.index.get(&leaf.id()).map(|&at| &self.members[at].leaf);
        let map = match held.filter(|&held| held != leaf) {
            None => None,
            Some(held) => Some(fitted_map(held, leaf)?),
        };
        Some(
            pieces
                .iter()
                .enumerate()
                .map(|(at, piece)| {
                    let piece = match &map {
                        Some(map) => piece.iter().map(|&p| map.apply_point(p)).collect(),
                        None => piece.clone(),
                    };
                    (piece, at < closed)
                })
                .collect(),
        )
    }

    /// How `leaf` counts, computed on first demand.
    pub(crate) fn counted(&self, leaf: &ObjectSnapshot) -> Option<Counted> {
        let boxes = self.boxes.get_or_init(|| self.compute());
        if leaf.id() == self.clip.id() {
            return Some(boxes.clip.clone());
        }
        boxes.leaves.get(&leaf.id()).cloned()
    }

    /// Whether the boxes are computed.
    #[must_use]
    pub fn is_computed(&self) -> bool {
        self.boxes.get().is_some()
    }

    /// `old` when every input outline of `next` is unchanged; `next` with `old`'s boxes moved
    /// when every input outline moved by one translation within 0.01 mm and `old` was
    /// computed; else `next`, not computed.
    #[must_use]
    pub fn reuse(old: &Arc<Self>, next: Self) -> Arc<Self> {
        let Some(delta) = old.translation_to(&next) else {
            return Arc::new(next);
        };
        if delta.x == 0.0 && delta.y == 0.0 {
            return Arc::clone(old);
        }
        if let Some(boxes) = old.boxes.get() {
            // `next` is new, so its cell is empty and the set cannot fail.
            let _ = next.boxes.set(boxes.moved(delta));
        }
        Arc::new(next)
    }

    /// The one translation that takes every input outline of `self` onto `next`'s, within
    /// the clip tolerance; `None` when the inputs differ otherwise.
    fn translation_to(&self, next: &Self) -> Option<Vec2> {
        if self.keys != next.keys || self.shape.len() != next.shape.len() {
            return None;
        }
        let tolerance = curvyo_geometry_core::CLIP_TOLERANCE.as_mm();
        let mut delta = None;
        for (old, new) in self.shape.iter().zip(&next.shape) {
            if old.len() != new.len() {
                return None;
            }
            for ((p, a, b), (q, c, d)) in old.iter().zip(new) {
                let step = *delta.get_or_insert(p.vector_to(*q));
                if p.translated(step).vector_to(*q).length() > tolerance
                    || (*a - *c).length() > tolerance
                    || (*b - *d).length() > tolerance
                {
                    return None;
                }
            }
        }
        Some(delta.unwrap_or(Vec2::ZERO))
    }

    fn compute(&self) -> Boxes {
        let mut areas = HashMap::new();
        let mut leaves = HashMap::with_capacity(self.members.len());
        for member in &self.members {
            if member.is_clip {
                leaves.insert(member.leaf.id(), Counted::Hidden);
                continue;
            }
            let key: Vec<NodeId> = member.chain.iter().map(ObjectSnapshot::id).collect();
            let area = areas.entry(key).or_insert_with(|| {
                let chain: Vec<&ObjectSnapshot> = member.chain.iter().collect();
                clip_area_of(&chain)
            });
            let (pieces, closed) = visible_pieces_of(&member.leaf, area);
            let counted = if pieces.iter().all(Vec::is_empty) {
                Counted::Hidden
            } else {
                Counted::Pieces(Arc::new(pieces), closed)
            };
            leaves.insert(member.leaf.id(), counted);
        }
        let clip = if leaves.values().all(|leaf| *leaf == Counted::Hidden) {
            // Nothing shows: the clip's own box, so the maker sees where it is (criterion 22c).
            Counted::Own
        } else {
            Counted::Hidden
        };
        Boxes { leaves, clip }
    }
}

/// The affine map that takes every outline point of `from` onto `to`'s within the clip
/// tolerance (a drag of the whole group); `None` when the outlines differ otherwise. A straight
/// outline gets a map that is right along its line, which is all its pieces need.
fn fitted_map(from: &ObjectSnapshot, to: &ObjectSnapshot) -> Option<Affine> {
    let (a, b) = (leaf_outlines(from), leaf_outlines(to));
    if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| x.0.len() != y.0.len()) {
        return None;
    }
    let pairs: Vec<(Point, Point)> = a
        .iter()
        .zip(&b)
        .flat_map(|(x, y)| x.0.iter().zip(&y.0).map(|(p, q)| (p.0, q.0)))
        .collect();
    let &(p0, q0) = pairs.first()?;
    let far = |pick: &dyn Fn(Point) -> f64| {
        pairs
            .iter()
            .copied()
            .max_by(|x, y| pick(x.0).total_cmp(&pick(y.0)))
    };
    let (p1, q1) = far(&|p| p0.vector_to(p).length())?;
    let u = p0.vector_to(p1);
    let map = if u.length() < 1e-9 {
        Affine::translation(p0.vector_to(q0))
    } else {
        let cross = |p: Point| {
            let w = p0.vector_to(p);
            (u.x * w.y - u.y * w.x).abs()
        };
        let (p2, q2) = far(&cross)?;
        let big_u = q0.vector_to(q1);
        let (v, big_v) = if cross(p2) < 1e-9 * u.length() {
            // Collinear: a map that is right on the line and turns its normal with it.
            (Vec2::new(-u.y, u.x), Vec2::new(-big_u.y, big_u.x))
        } else {
            (p0.vector_to(p2), q0.vector_to(q2))
        };
        let det = u.x * v.y - u.y * v.x;
        // [U V] [u v]^-1
        let (ia, ib, ic, id) = (v.y / det, -u.y / det, -v.x / det, u.x / det);
        let linear = Affine::new(
            big_u.x * ia + big_v.x * ib,
            big_u.y * ia + big_v.y * ib,
            big_u.x * ic + big_v.x * id,
            big_u.y * ic + big_v.y * id,
            0.0,
            0.0,
        );
        let moved = linear.apply_point(p0);
        Affine::new(
            linear.a,
            linear.b,
            linear.c,
            linear.d,
            q0.x - moved.x,
            q0.y - moved.y,
        )
    };
    let tolerance = curvyo_geometry_core::CLIP_TOLERANCE.as_mm();
    pairs
        .iter()
        .all(|&(p, q)| map.apply_point(p).vector_to(q).length() <= tolerance)
        .then_some(map)
}

#[cfg(test)]
#[path = "clip_visible_tests.rs"]
mod tests;
