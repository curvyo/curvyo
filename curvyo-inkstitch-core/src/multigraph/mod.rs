// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the networkx `MultiGraph` that `lib/stitches/tatami_fill.py` builds
// its fill stitch and travel graphs on; see `NOTICE.md`.
//
// The two searches (`search.rs`) transliterate networkx 3.4.2 under BSD-3-Clause; its notice
// is in that file.

//! An undirected multigraph with nodes at exact points and keyed parallel edges, iterated in
//! networkx's insertion order (`adrs.md` EM39).

mod search;

use std::cell::RefCell;
use std::collections::BTreeMap;

use search::{Tables, UNSEEN};

use kurbo::Point;

/// A node's index, in insertion order.
pub(crate) type NodeId = usize;

/// An edge's key: upstream's strings (`segment`, `outline`, `extra`, `initial`, `travel`,
/// `collapsed`), networkx's automatic integers and upstream's numbered copies of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Segment,
    Outline,
    Extra,
    Initial,
    Travel,
    Collapsed,
    /// A networkx automatic key (`eulerize`'s added edges).
    Auto(u32),
    /// `segment-<n>`, `outline-<n>`, `extra-<n>`, `initial-<n>` (`graph_make_valid`).
    SegmentCopy(u32),
    OutlineCopy(u32),
    ExtraCopy(u32),
    InitialCopy(u32),
    /// `segment-start<i>`, `outline-start<i>` (`find_stitch_path` without underpath).
    SegmentStart(u32),
    OutlineStart(u32),
}

impl Key {
    /// Upstream `PathEdge.is_segment`: the key starts with `segment`.
    pub(crate) const fn is_segment(self) -> bool {
        matches!(
            self,
            Self::Segment | Self::SegmentCopy(_) | Self::SegmentStart(_)
        )
    }
}

/// An edge's data: the outline it runs along, if any, and its weight (networkx counts a missing
/// weight as 1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct EdgeData {
    pub(crate) outline: Option<usize>,
    pub(crate) weight: Option<f64>,
}

/// A node: its point and, on an outline, which one and how far along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Node {
    pub(crate) point: Point,
    pub(crate) outline: Option<usize>,
    pub(crate) projection: f64,
}

/// The keyed edges between a node and one neighbour, in insertion order.
type Keys = Vec<(Key, EdgeData)>;

/// The exact bits of a point, -0.0 read as 0.0 (Python's float tuples compare by value).
pub(crate) fn point_key(p: Point) -> (u64, u64) {
    let bits = |v: f64| if v == 0.0 { 0_u64 } else { v.to_bits() };
    (bits(p.x), bits(p.y))
}

/// A networkx `MultiGraph` of points.
#[derive(Debug, Clone, Default)]
pub(crate) struct MultiGraph {
    nodes: Vec<Node>,
    lookup: BTreeMap<(u64, u64), NodeId>,
    adj: Vec<Vec<(NodeId, Keys)>>,
    /// The weighted search's tables, kept between searches (a value counts only in its round).
    search: RefCell<Tables>,
}

impl MultiGraph {
    /// The number of nodes.
    pub(crate) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the graph has no edge (networkx `is_empty`).
    pub(crate) fn has_no_edge(&self) -> bool {
        self.adj.iter().all(Vec::is_empty)
    }

    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub(crate) fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The node at `p`, if there is one.
    pub(crate) fn find(&self, p: Point) -> Option<NodeId> {
        self.lookup.get(&point_key(p)).copied()
    }

    /// The node at `p`, added untagged when missing (networkx `add_node`).
    pub(crate) fn add_node(&mut self, p: Point) -> NodeId {
        if let Some(id) = self.find(p) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            point: p,
            outline: None,
            projection: 0.0,
        });
        self.lookup.insert(point_key(p), id);
        self.adj.push(Vec::new());
        id
    }

    /// The node at `p` with its outline and projection set (networkx `add_node` with data).
    pub(crate) fn add_tagged(&mut self, p: Point, outline: usize, projection: f64) -> NodeId {
        let id = self.add_node(p);
        self.nodes[id].outline = Some(outline);
        self.nodes[id].projection = projection;
        id
    }

    /// The neighbours of `v` with their keyed edges, in networkx's order.
    pub(crate) fn neighbours(&self, v: NodeId) -> &[(NodeId, Keys)] {
        &self.adj[v]
    }

    fn slot(&self, u: NodeId, v: NodeId) -> Option<usize> {
        self.adj[u].iter().position(|(n, _)| *n == v)
    }

    /// The keyed edges between `u` and `v`.
    pub(crate) fn keys(&self, u: NodeId, v: NodeId) -> &[(Key, EdgeData)] {
        self.slot(u, v).map_or(&[], |i| &self.adj[u][i].1)
    }

    pub(crate) fn has_edge(&self, u: NodeId, v: NodeId) -> bool {
        self.slot(u, v).is_some()
    }

    pub(crate) fn has_key(&self, u: NodeId, v: NodeId, key: Key) -> bool {
        self.keys(u, v).iter().any(|(k, _)| *k == key)
    }

    /// Adds the edge `u`-`v` under `key`, or replaces that edge's data (networkx `add_edge`).
    pub(crate) fn add_edge(&mut self, u: NodeId, v: NodeId, key: Key, data: EdgeData) {
        let sides: &[(NodeId, NodeId)] = if u == v { &[(u, v)] } else { &[(u, v), (v, u)] };
        for &(a, b) in sides {
            match self.slot(a, b) {
                Some(i) => {
                    let keys = &mut self.adj[a][i].1;
                    match keys.iter_mut().find(|(k, _)| *k == key) {
                        Some(entry) => entry.1 = data,
                        None => keys.push((key, data)),
                    }
                }
                None => self.adj[a].push((b, vec![(key, data)])),
            }
        }
    }

    /// Removes the edge `u`-`v` under `key`; the neighbour goes when its last edge does.
    pub(crate) fn remove_edge(&mut self, u: NodeId, v: NodeId, key: Key) -> bool {
        let sides: &[(NodeId, NodeId)] = if u == v { &[(u, v)] } else { &[(u, v), (v, u)] };
        let mut removed = false;
        for &(a, b) in sides {
            if let Some(i) = self.slot(a, b) {
                let keys = &mut self.adj[a][i].1;
                if let Some(k) = keys.iter().position(|(k, _)| *k == key) {
                    keys.remove(k);
                    removed = true;
                }
                if keys.is_empty() {
                    self.adj[a].remove(i);
                }
            }
        }
        removed
    }

    /// The number of edge ends at `v`, a loop counted twice.
    pub(crate) fn degree(&self, v: NodeId) -> usize {
        self.adj[v]
            .iter()
            .map(|(n, keys)| if *n == v { 2 * keys.len() } else { keys.len() })
            .sum()
    }

    /// Every edge once, as networkx `edges(keys=True, data=True)` yields it: by node, then
    /// neighbour, then key, each oriented from the node met first.
    pub(crate) fn edges(&self) -> Vec<(NodeId, NodeId, Key, EdgeData)> {
        let mut done = vec![false; self.nodes.len()];
        let mut out = Vec::new();
        for (n, nbrs) in self.adj.iter().enumerate() {
            for (nbr, keys) in nbrs {
                if !done[*nbr] {
                    out.extend(keys.iter().map(|&(k, d)| (n, *nbr, k, d)));
                }
            }
            done[n] = true;
        }
        out
    }

    /// A copy as networkx `copy()` and `MultiGraph(G)` make it: the same nodes, the edges added
    /// again node by node, so each node lists the neighbours before it in node order first.
    pub(crate) fn copy(&self) -> Self {
        let mut g = Self {
            nodes: self.nodes.clone(),
            lookup: self.lookup.clone(),
            adj: vec![Vec::new(); self.nodes.len()],
            search: RefCell::default(),
        };
        for (u, nbrs) in self.adj.iter().enumerate() {
            for (v, keys) in nbrs {
                for &(k, d) in keys {
                    g.add_edge(u, *v, k, d);
                }
            }
        }
        g
    }

    /// The subgraph of the nodes `keep` (in node order), with their edges in the same order.
    pub(crate) fn subgraph(&self, keep: &[bool]) -> Self {
        let mut g = Self::default();
        let mut new_id = vec![UNSEEN; self.nodes.len()];
        for (id, node) in self.nodes.iter().enumerate() {
            if keep[id] {
                new_id[id] = g.add_tagged_node(*node);
            }
        }
        for (u, nbrs) in self.adj.iter().enumerate() {
            if !keep[u] {
                continue;
            }
            g.adj[new_id[u]] = nbrs
                .iter()
                .filter(|(v, _)| keep[*v])
                .map(|(v, keys)| (new_id[*v], keys.clone()))
                .collect();
        }
        g
    }

    fn add_tagged_node(&mut self, node: Node) -> NodeId {
        let id = self.add_node(node.point);
        self.nodes[id] = node;
        id
    }

    /// The connected components, each as a node mask, in order of their first node.
    pub(crate) fn components(&self) -> Vec<Vec<bool>> {
        let mut seen = vec![false; self.nodes.len()];
        let mut out = Vec::new();
        for first in 0..self.nodes.len() {
            if seen[first] {
                continue;
            }
            let mut mask = vec![false; self.nodes.len()];
            let mut stack = vec![first];
            seen[first] = true;
            mask[first] = true;
            while let Some(v) = stack.pop() {
                for (w, _) in &self.adj[v] {
                    if !seen[*w] {
                        seen[*w] = true;
                        mask[*w] = true;
                        stack.push(*w);
                    }
                }
            }
            out.push(mask);
        }
        out
    }

    /// Every node has an even degree and the graph is connected (networkx `is_eulerian`).
    pub(crate) fn is_eulerian(&self) -> bool {
        (0..self.nodes.len()).all(|v| self.degree(v).is_multiple_of(2))
            && self.components().len() == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn weighted(w: f64) -> EdgeData {
        EdgeData {
            outline: None,
            weight: Some(w),
        }
    }

    #[test]
    fn neighbours_keep_insertion_order_and_a_copy_lists_earlier_nodes_first() {
        let mut g = MultiGraph::default();
        let (a, b, c) = (
            g.add_node(p(0.0, 0.0)),
            g.add_node(p(1.0, 0.0)),
            g.add_node(p(2.0, 0.0)),
        );
        g.add_edge(b, c, Key::Segment, EdgeData::default());
        g.add_edge(b, a, Key::Outline, EdgeData::default());
        g.add_edge(b, a, Key::Extra, EdgeData::default());
        let order: Vec<NodeId> = g.neighbours(b).iter().map(|(n, _)| *n).collect();
        assert_eq!(order, vec![c, a]);
        let copy = g.copy();
        let order: Vec<NodeId> = copy.neighbours(b).iter().map(|(n, _)| *n).collect();
        assert_eq!(order, vec![a, c]);
        assert_eq!(g.degree(b), 3);
        assert!(g.remove_edge(b, a, Key::Outline));
        assert!(g.has_edge(a, b));
        assert!(g.remove_edge(a, b, Key::Extra));
        assert!(!g.has_edge(a, b));
        assert_eq!(g.find(p(-0.0, 0.0)), Some(a));
    }

    #[test]
    fn the_weighted_search_takes_the_lightest_path_and_the_hop_search_the_shortest() {
        let mut g = MultiGraph::default();
        let ids: Vec<NodeId> = (0..4).map(|i| g.add_node(p(f64::from(i), 0.0))).collect();
        g.add_edge(ids[0], ids[3], Key::Travel, weighted(10.0));
        g.add_edge(ids[0], ids[1], Key::Travel, weighted(1.0));
        g.add_edge(ids[1], ids[2], Key::Travel, weighted(1.0));
        g.add_edge(ids[2], ids[3], Key::Travel, weighted(1.0));
        assert_eq!(g.shortest_weighted(ids[0], ids[3]), Some(ids.clone()));
        assert_eq!(g.shortest_hops(ids[0], ids[3]), Some(vec![ids[0], ids[3]]));
        let lone = g.add_node(p(9.0, 9.0));
        assert_eq!(g.shortest_weighted(ids[0], lone), None);
        assert_eq!(g.components().len(), 2);
    }
}
