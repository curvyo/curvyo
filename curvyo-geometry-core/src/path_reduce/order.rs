//! The removal order of one path: a prefix of it is the result at an amount (ADR 0110 decision 4).

use curvyo_document_core::Vec2;

use crate::path_simplify::{Simplified, SimplifiedNode, SimplifyOutline};

/// One removal: the node, its live neighbours at that moment, and the cubic that replaces the two
/// spans around it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Removal {
    pub outline: u32,
    pub node: u32,
    pub prev: u32,
    pub next: u32,
    /// The new handle of `prev` towards `next`, relative to it.
    pub handle_out: Vec2,
    /// The new handle of `next` towards `prev`, relative to it.
    pub handle_in: Vec2,
    /// The two-sided distance between the replaced stretch and the cubic, millimetres.
    pub deviation_mm: f64,
    /// The node was a protected corner.
    pub corner: bool,
}

/// What an outline needs to be rebuilt at any prefix.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OrderRing {
    pub outline: SimplifyOutline,
    /// Kind Corner in the result.
    pub kind: Vec<bool>,
    /// Turns by the corner angle or more.
    pub corner: Vec<bool>,
}

/// The sequence of removals of one path. The result at `k` removals is every node minus the first
/// `k` of the sequence, so a larger `k` always keeps a subset of the nodes of a smaller one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReductionOrder {
    pub(super) rings: Vec<OrderRing>,
    pub(super) removals: Vec<Removal>,
    pub(super) non_corner_nodes: usize,
    pub(super) keep_corners: bool,
}

impl ReductionOrder {
    /// The most removals the path can take: the highest reachable amount. Fixed nodes, the
    /// floors (2 nodes open, 3 closed), spans that would cross and corners that must outlive
    /// every other node end it.
    #[must_use]
    pub fn len(&self) -> usize {
        self.removals.len()
    }

    /// Whether nothing can be removed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.removals.is_empty()
    }

    /// The nodes of the path before any removal.
    #[must_use]
    pub fn nodes(&self) -> usize {
        self.rings.iter().map(|r| r.outline.anchors.len()).sum()
    }

    /// Removable nodes that are no protected corner (all of them without Keep corners).
    #[must_use]
    pub fn non_corner_nodes(&self) -> usize {
        self.non_corner_nodes
    }

    /// How many of the first `k` removals took a protected corner.
    #[must_use]
    pub fn corners_removed(&self, k: usize) -> usize {
        self.removals[..k.min(self.len())]
            .iter()
            .filter(|r| r.corner)
            .count()
    }

    /// The largest deviation of the result at `k` removals, millimetres (0 when `k` is 0).
    #[must_use]
    pub fn max_deviation_at(&self, k: usize) -> f64 {
        let (_, devs) = self.replay(k);
        devs.iter()
            .flat_map(|d| d.iter().copied())
            .fold(0.0, f64::max)
    }

    /// Whether the order was built with corners protected.
    #[must_use]
    pub const fn keeps_corners(&self) -> bool {
        self.keep_corners
    }

    /// Replays `k` removals: per outline whether a node lives, and the deviation of the span that
    /// starts at each live node.
    fn replay(&self, k: usize) -> (Vec<Vec<bool>>, Vec<Vec<f64>>) {
        let mut alive: Vec<Vec<bool>> = self
            .rings
            .iter()
            .map(|r| vec![true; r.outline.anchors.len()])
            .collect();
        let mut devs: Vec<Vec<f64>> = self
            .rings
            .iter()
            .map(|r| vec![0.0; r.outline.anchors.len()])
            .collect();
        for r in &self.removals[..k.min(self.len())] {
            let (o, node, prev) = (r.outline as usize, r.node as usize, r.prev as usize);
            alive[o][node] = false;
            devs[o][node] = 0.0;
            devs[o][prev] = r.deviation_mm;
        }
        (alive, devs)
    }

    /// The path after the first `k` removals, one entry per outline: `Unchanged` when none of them
    /// is its own. Every node carries the index of the source node it is.
    #[must_use]
    pub fn outlines_at(&self, k: usize) -> Vec<Simplified> {
        let k = k.min(self.len());
        let (alive, devs) = self.replay(k);
        let mut handles_out: Vec<Vec<Vec2>> = self
            .rings
            .iter()
            .map(|r| r.outline.anchors.iter().map(|a| a.2).collect())
            .collect();
        let mut handles_in: Vec<Vec<Vec2>> = self
            .rings
            .iter()
            .map(|r| r.outline.anchors.iter().map(|a| a.1).collect())
            .collect();
        let mut touched = vec![false; self.rings.len()];
        for r in &self.removals[..k] {
            let o = r.outline as usize;
            touched[o] = true;
            handles_out[o][r.prev as usize] = r.handle_out;
            handles_in[o][r.next as usize] = r.handle_in;
        }
        // A node's handle on a merged side is the last one written to it, in sequence order; a
        // later removal rewrites it, so the replay above ends on the live spans' handles.
        self.rings
            .iter()
            .enumerate()
            .map(|(o, ring)| {
                if !touched[o] {
                    return Simplified::Unchanged;
                }
                let nodes = (0..ring.outline.anchors.len())
                    .filter(|&i| alive[o][i])
                    .map(|i| SimplifiedNode {
                        source: Some(i),
                        point: ring.outline.anchors[i].0,
                        handle_in: handles_in[o][i],
                        handle_out: handles_out[o][i],
                        corner: ring.kind[i],
                    })
                    .collect();
                let deviation_mm = (0..ring.outline.anchors.len())
                    .filter(|&i| alive[o][i])
                    .map(|i| devs[o][i])
                    .fold(0.0, f64::max);
                Simplified::Nodes {
                    nodes,
                    deviation_mm,
                }
            })
            .collect()
    }
}
