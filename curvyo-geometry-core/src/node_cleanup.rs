//! The duplicate nodes, zero-length segments and stray points of an outline
//! (`specs/0172-node-edit-overhaul` criteria 87, 88, ADR note N15).
//!
//! Only squared distances are compared (no `sqrt` in a decision), so native and wasm decide alike.

use curvyo_document_core::{Point, Vec2};

/// Anchors and handles this close (millimetres) are the same.
pub const CLEAN_UP_MM: f64 = 0.001;

/// One node that stays: its place in the old outline and the handles it now has. The outgoing
/// handle is the one of the last node of the run it absorbed; the incoming handle is its own,
/// except where a run wraps over the start of a closed outline: the first node stays (the start
/// point of a cut does not move) and takes the incoming handle of the run's first node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeptNode {
    /// Index in the old outline.
    pub index: usize,
    /// The incoming handle, relative to the node.
    pub handle_in: Vec2,
    /// The outgoing handle, relative to the node.
    pub handle_out: Vec2,
}

/// What clean-up does to one outline.
#[derive(Debug, Clone, PartialEq)]
pub enum OutlineCleanup {
    /// Nothing to remove.
    Unchanged,
    /// The outline is a stray point: one node, or every node (and handle) within 0.001 mm of the
    /// first.
    Stray,
    /// The nodes that stay, in stored order, fewer than before.
    Merged(Vec<KeptNode>),
}

type Triple = (Point, Vec2, Vec2);

fn near(a: Point, b: Point) -> bool {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    dx * dx + dy * dy <= CLEAN_UP_MM * CLEAN_UP_MM
}

fn short(v: Vec2) -> bool {
    v.x * v.x + v.y * v.y <= CLEAN_UP_MM * CLEAN_UP_MM
}

/// Whether node `k` joins the run that starts at `first` and now ends at `last`: it lies within
/// 0.001 mm of the run's first node and the segment from `last` to it has zero length (both
/// handles of it within 0.001 mm of their anchors).
fn joins(nodes: &[(usize, Triple)], first: usize, last: usize, k: usize) -> bool {
    near(nodes[k].1.0, nodes[first].1.0) && short(nodes[last].1.2) && short(nodes[k].1.1)
}

/// One pass over the working outline: the merges of every run, the survivors' new out-handles.
/// Returns whether anything merged.
fn pass(nodes: &mut Vec<(usize, Triple)>, closed: bool) -> bool {
    let count = nodes.len();
    let floor = if closed { 3 } else { 2 };
    let mut budget = count.saturating_sub(floor);
    if budget == 0 {
        return false;
    }
    // A closed outline starts at the first node that is no duplicate of the one before it, so a
    // run never straddles the start (the last and first node are consecutive).
    let start = if closed {
        (0..count)
            .find(|&i| {
                let before = (i + count - 1) % count;
                !joins(nodes, before, before, i)
            })
            .unwrap_or(0)
    } else {
        0
    };
    let mut kept: Vec<(usize, Triple)> = Vec::with_capacity(count);
    let (mut first, mut last) = (start, start);
    let mut merged_any = false;
    for step in 1..=count {
        let k = (start + step) % count;
        let at_end = step == count;
        if !at_end && budget > 0 && joins(nodes, first, last, k) {
            last = k;
            budget -= 1;
            merged_any = true;
            continue;
        }
        // A run that wraps over the start of a closed outline stays as the first node.
        let mut node = if first > last { nodes[0] } else { nodes[first] };
        node.1.1 = nodes[first].1.1;
        node.1.2 = nodes[last].1.2;
        kept.push(node);
        first = k;
        last = k;
    }
    if merged_any {
        kept.sort_by_key(|(index, _)| *index);
        *nodes = kept;
    }
    merged_any
}

/// Cleans one outline of `anchors` (point, incoming handle, outgoing handle, handles relative to
/// the point). A run of nodes within 0.001 mm of its first node joined by zero-length segments
/// becomes its first node, which takes the last one's outgoing handle; a closed outline's last
/// and first node are consecutive, an open outline's ends are never joined to each other.
/// Merging stops at the floor of 2 (open) or 3 (closed) nodes. Runs until nothing more merges,
/// so a second clean-up of the result changes nothing.
#[must_use]
pub fn clean_outline(anchors: &[Triple], closed: bool) -> OutlineCleanup {
    let Some(first) = anchors.first() else {
        return OutlineCleanup::Unchanged;
    };
    if anchors.len() == 1
        || anchors
            .iter()
            .all(|(p, i, o)| near(*p, first.0) && short(*i) && short(*o))
    {
        return OutlineCleanup::Stray;
    }
    let mut nodes: Vec<(usize, Triple)> = anchors.iter().copied().enumerate().collect();
    let mut changed = false;
    while pass(&mut nodes, closed) {
        changed = true;
    }
    if !changed {
        return OutlineCleanup::Unchanged;
    }
    OutlineCleanup::Merged(
        nodes
            .into_iter()
            .map(|(index, triple)| KeptNode {
                index,
                handle_in: triple.1,
                handle_out: triple.2,
            })
            .collect(),
    )
}

#[cfg(test)]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
mod tests {
    use super::*;

    fn node(x: f64, y: f64) -> Triple {
        (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
    }

    fn kept(cleanup: &OutlineCleanup) -> Vec<usize> {
        match cleanup {
            OutlineCleanup::Merged(nodes) => nodes.iter().map(|n| n.index).collect(),
            other => panic!("{other:?}"),
        }
    }

    /// AC 87: a duplicate in the middle goes; the first of the run stays and takes the last's
    /// outgoing handle.
    #[test]
    fn the_first_of_a_run_stays_with_the_last_ones_out_handle() {
        let mut nodes = vec![
            node(0.0, 0.0),
            node(10.0, 0.0),
            node(10.0, 0.0),
            node(20.0, 5.0),
        ];
        nodes[2].2 = Vec2::new(3.0, 0.0);
        let result = clean_outline(&nodes, false);
        assert_eq!(kept(&result), vec![0, 1, 3]);
        let OutlineCleanup::Merged(list) = result else {
            unreachable!()
        };
        assert_eq!(list[1].handle_out, Vec2::new(3.0, 0.0));
    }

    /// AC 87: a chain of 5 points 0.0004 apart is measured to its first node and does not drift
    /// away: the points within 0.001 of the first merge, the rest start a new run.
    #[test]
    fn a_chain_does_not_drift() {
        let mut nodes = vec![node(0.0, 0.0)];
        nodes.extend((0..5).map(|k| node(0.0004 * f64::from(k), 0.0)));
        nodes.push(node(50.0, 0.0));
        let result = clean_outline(&nodes, false);
        let indices = kept(&result);
        assert!(indices.len() > 2, "{indices:?}");
        assert_eq!(indices[0], 0);
        assert_eq!(*indices.last().unwrap(), 6);
    }

    /// AC 87: equal anchors with long handles are a loop and stay; the wrap of a closed outline
    /// counts; an open outline's ends are not joined; strays go; the floor holds.
    #[test]
    fn loops_wrap_ends_strays_and_the_floor() {
        let mut looped = vec![
            node(0.0, 0.0),
            node(10.0, 0.0),
            node(10.0, 0.0),
            node(20.0, 0.0),
        ];
        looped[1].2 = Vec2::new(5.0, 5.0);
        looped[2].1 = Vec2::new(-5.0, 5.0);
        assert_eq!(clean_outline(&looped, false), OutlineCleanup::Unchanged);

        let wrapped = vec![
            node(0.0, 0.0),
            node(10.0, 0.0),
            node(10.0, 10.0),
            node(0.0004, 0.0),
        ];
        assert_eq!(kept(&clean_outline(&wrapped, true)).len(), 3);
        assert_eq!(clean_outline(&wrapped, false), OutlineCleanup::Unchanged);

        assert_eq!(
            clean_outline(&[node(1.0, 1.0)], false),
            OutlineCleanup::Stray
        );
        assert_eq!(
            clean_outline(
                &[node(1.0, 1.0), node(1.0003, 1.0), node(1.0, 1.0004)],
                true
            ),
            OutlineCleanup::Stray
        );
        // Three nodes, two of them equal: a closed outline keeps its floor of three.
        let triangle = vec![node(0.0, 0.0), node(0.0, 0.0), node(10.0, 0.0)];
        assert_eq!(clean_outline(&triangle, true), OutlineCleanup::Unchanged);
    }

    /// AC 88: a second pass over any result changes nothing (seeded, no hash order).
    #[test]
    fn a_second_pass_changes_nothing() {
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        for round in 0..300 {
            let count = 2 + round % 12;
            let mut x = 0.0;
            let nodes: Vec<Triple> = (0..count)
                .map(|_| {
                    // Steps of 0 or about 0.0005 mm, now and then a real step.
                    let step = match (next() * 4.0) as u32 {
                        0 => 0.0,
                        1 => 0.0005,
                        2 => 0.0009,
                        _ => 5.0,
                    };
                    x += step;
                    let handle = if next() < 0.7 {
                        Vec2::ZERO
                    } else {
                        Vec2::new(next(), next())
                    };
                    (Point::new(x, 0.0), handle, handle)
                })
                .collect();
            let closed = round % 2 == 0 && count >= 3;
            let first = clean_outline(&nodes, closed);
            let result: Vec<Triple> = match &first {
                OutlineCleanup::Merged(list) => list
                    .iter()
                    .map(|k| (nodes[k.index].0, k.handle_in, k.handle_out))
                    .collect(),
                OutlineCleanup::Stray => continue,
                OutlineCleanup::Unchanged => nodes.clone(),
            };
            assert_ne!(
                clean_outline(&result, closed),
                OutlineCleanup::Stray,
                "round {round}"
            );
            if !matches!(first, OutlineCleanup::Stray) {
                assert_eq!(
                    clean_outline(&result, closed),
                    OutlineCleanup::Unchanged,
                    "round {round}"
                );
            }
        }
    }
}
