//! What Smart simplify writes at an amount: the removals each path takes from its order, and the
//! rewrites and numbers that come of them (`specs/0172-node-edit-overhaul` criteria 61 to 63, 71,
//! 73, 76; ADR 0110 decision 4).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::cast_precision_loss)]

use curvyo_geometry_core::{ReductionOrder, Simplified};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::path_simplify_plan::{SimplifyInput, SimplifyPlan};

/// The most nodes a path has to keep: 2 for an open outline, 3 for a closed one (a smaller outline
/// keeps what it has).
#[must_use]
pub fn floor_nodes(nodes: usize, closed: bool) -> usize {
    nodes.min(if closed { 3 } else { 2 })
}

/// The removals an amount asks of a path of `nodes` nodes whose order can take `reachable`:
/// `round(nodes x / 100)`, never more than the order has (criterion 62).
#[must_use]
pub fn removals_for(nodes: usize, percent: f64, reachable: usize) -> usize {
    if !percent.is_finite() || nodes == 0 {
        return 0;
    }
    let wanted = (nodes as f64 * percent.clamp(0.0, 100.0) / 100.0).round();
    // invariant: wanted is between 0 and nodes, so it fits a usize.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wanted = wanted as usize;
    wanted.min(reachable)
}

/// The amount that leaves `target` of `nodes` nodes, in percent (criterion 62: a typed node count
/// sets the amount, and it rounds back to that count).
#[must_use]
pub fn amount_for_nodes(nodes: usize, target: usize) -> f64 {
    if nodes == 0 {
        return 0.0;
    }
    (nodes.saturating_sub(target) as f64 / nodes as f64 * 100.0).clamp(0.0, 100.0)
}

/// What an amount comes to over the selection.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReducePlan {
    /// The rewrites and numbers, as for Simplify.
    pub plan: SimplifyPlan,
    /// Nodes removed in all paths.
    pub removed: usize,
    /// Protected corners among them ("2 corners had to be removed").
    pub corners_removed: usize,
    /// Nodes left if every path took all it can (the reachable maximum).
    pub reachable_nodes: usize,
    /// Nodes left if every path went to its floor.
    pub floor_nodes: usize,
    /// Nodes no path may lose when Keep corners is on and every removable node is a corner.
    pub only_corners: bool,
}

impl SimplifyInput {
    /// The plan of `percent` over the selection: each path (`groups`, from
    /// [`path_groups`](Self::path_groups)) takes its own `round(n x / 100)` removals from its
    /// `orders` entry.
    #[must_use]
    pub fn reduce_plan(
        &self,
        orders: &[ReductionOrder],
        percent: f64,
        minter: &mut AnchorIdMinter,
    ) -> ReducePlan {
        let mut results: Vec<Simplified> = Vec::new();
        let mut reduce = ReducePlan::default();
        let mut removable = 0;
        let mut non_corner = 0;
        for (group, order) in self.path_groups().iter().zip(orders) {
            let nodes = order.nodes();
            let k = removals_for(nodes, percent, order.len());
            results.extend(order.outlines_at(k));
            reduce.removed += k;
            reduce.corners_removed += order.corners_removed(k);
            reduce.reachable_nodes += nodes - order.len();
            reduce.floor_nodes += self.outlines[group.clone()]
                .iter()
                .map(|o| floor_nodes(o.anchors.len(), o.closed))
                .sum::<usize>();
            removable += nodes
                - self.outlines[group.clone()]
                    .iter()
                    .map(|o| floor_nodes(o.anchors.len(), o.closed).min(o.anchors.len()))
                    .sum::<usize>();
            non_corner += order.non_corner_nodes();
        }
        reduce.only_corners = removable > 0 && non_corner == 0;
        reduce.plan = self.plan(&results, minter);
        reduce
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::unwrap_used)]
mod tests {
    use curvyo_document_core::{AnchorId, Document, NewAnchor, NodeId, Point};
    use curvyo_geometry_core::{ReductionOptions, reduce_order};

    use super::*;

    fn wavy(document: &Document, first: u64, count: u64, closed: bool) -> NodeId {
        let anchors: Vec<NewAnchor> = (0..count)
            .map(|k| {
                NewAnchor::corner(
                    AnchorId::new(1, first + k),
                    Point::new(k as f64 * 0.1, libm::sin(k as f64 * 0.1)),
                )
            })
            .collect();
        document.create_path(&anchors, closed)
    }

    fn orders(input: &SimplifyInput) -> Vec<ReductionOrder> {
        input
            .path_groups()
            .iter()
            .map(|g| {
                reduce_order(
                    input.outlines[g.clone()].to_vec(),
                    ReductionOptions {
                        corner_degrees: 35.0,
                        keep_corners: true,
                    },
                )
            })
            .collect()
    }

    /// AC 62: n - round(n x / 100), with the floors, and a node count maps to an amount that
    /// rounds back to it.
    #[test]
    fn amount_and_count_round_both_ways() {
        assert_eq!(removals_for(100, 30.0, 200), 30);
        assert_eq!(removals_for(7, 50.0, 200), 4);
        assert_eq!(removals_for(100, 100.0, 95), 95);
        assert_eq!(removals_for(100, f64::NAN, 95), 0);
        for n in [4_usize, 7, 33, 240, 5000] {
            for target in 2..=n {
                let amount = amount_for_nodes(n, target);
                assert_eq!(n - removals_for(n, amount, n), target, "{n} -> {target}");
            }
        }
        assert_eq!(floor_nodes(5, true), 3);
        assert_eq!(floor_nodes(5, false), 2);
        assert_eq!(floor_nodes(2, true), 2);
    }

    /// AC 63, 71: 0 % is nothing to do; a group's paths, a compound and a primitive follow the
    /// Simplify rules; a path with fewer than 4 nodes cannot lose any.
    #[test]
    fn groups_compounds_locked_and_small_paths() {
        let document = Document::new(1);
        let a = wavy(&document, 1000, 200, false);
        let b = wavy(&document, 2000, 3, true);
        let locked = wavy(&document, 3000, 50, false);
        document.set_node_locked(&[locked], true).unwrap();
        let input = SimplifyInput::collect(&document, &[a, b, locked], &[]);
        assert_eq!((input.locked, input.not_paths), (1, 0));
        assert_eq!(input.path_groups().len(), 2);
        let orders = orders(&input);
        let mut minter = AnchorIdMinter::new(9);
        let none = input.reduce_plan(&orders, 0.0, &mut minter);
        assert_eq!(none.removed, 0);
        assert_eq!(none.plan.rewrites, vec![]);
        let some = input.reduce_plan(&orders, 30.0, &mut minter);
        assert_eq!(some.removed, 60);
        assert_eq!(some.plan.nodes_after, 203 - 60);
        assert_eq!(some.plan.unchanged, 1);
        assert_eq!(some.plan.rewrites.len(), 1);
        let before = document.own_steps().len();
        document
            .rewrite_outlines(&some.plan.rewrites, "smart_simplify")
            .unwrap();
        assert_eq!(document.own_steps().len(), before + 1);
        assert_eq!(document.path(a).unwrap().anchors.len(), 140);
        assert_eq!(document.path(b).unwrap().anchors.len(), 3);
    }
}
