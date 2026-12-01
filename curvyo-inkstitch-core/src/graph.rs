// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the networkx calls of `lib/stitches/meander_fill.py` and
// `lib/tiles.py` (`Graph`, `connected_components`, `shortest_path`, `all_simple_edge_paths`,
// `selfloop_edges`, `k_edge_augmentation`) with own code; see `NOTICE.md`.

//! An undirected graph of integer points: adjacency in insertion order (so every walk repeats),
//! components, a breadth-first shortest path and the first simple path up to a length.

use std::collections::BTreeMap;

/// A node: a point on the integer grid.
pub(crate) type Node = (i64, i64);

/// An undirected simple graph.
#[derive(Debug, Default, Clone)]
pub(crate) struct Graph {
    index: BTreeMap<Node, usize>,
    nodes: Vec<Node>,
    adjacency: Vec<Vec<usize>>,
    alive: Vec<bool>,
}

impl Graph {
    fn node(&mut self, n: Node) -> usize {
        if let Some(&i) = self.index.get(&n) {
            self.alive[i] = true;
            return i;
        }
        self.index.insert(n, self.nodes.len());
        self.nodes.push(n);
        self.adjacency.push(Vec::new());
        self.alive.push(true);
        self.nodes.len() - 1
    }

    /// Adds the edge `a`-`b` (once; a self-loop is not added, upstream removes them).
    pub(crate) fn add_edge(&mut self, a: Node, b: Node) {
        let (i, j) = (self.node(a), self.node(b));
        if i != j && !self.adjacency[i].contains(&j) {
            self.adjacency[i].push(j);
            self.adjacency[j].push(i);
        }
    }

    /// Removes the edge between the node indices `i` and `j`.
    pub(crate) fn remove_edge(&mut self, i: usize, j: usize) {
        self.adjacency[i].retain(|&k| k != j);
        self.adjacency[j].retain(|&k| k != i);
    }

    /// The point of node index `i`.
    pub(crate) fn point(&self, i: usize) -> Node {
        self.nodes[i]
    }

    /// The live node indices, in insertion order.
    pub(crate) fn live(&self) -> Vec<usize> {
        (0..self.nodes.len()).filter(|&i| self.alive[i]).collect()
    }

    /// Whether the graph has no node.
    pub(crate) fn is_empty(&self) -> bool {
        !self.alive.iter().any(|&a| a)
    }

    /// Removes nodes of degree at most 1 until none is left (upstream `_remove_dead_ends`).
    pub(crate) fn remove_dead_ends(&mut self) {
        loop {
            let dead: Vec<usize> = self
                .live()
                .into_iter()
                .filter(|&i| self.adjacency[i].len() <= 1)
                .collect();
            if dead.is_empty() {
                return;
            }
            for i in dead {
                for j in std::mem::take(&mut self.adjacency[i]) {
                    self.adjacency[j].retain(|&k| k != i);
                }
                self.alive[i] = false;
            }
        }
    }

    /// The connected components, each in breadth-first order from its first node.
    pub(crate) fn components(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.nodes.len()];
        let mut out = Vec::new();
        for start in self.live() {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut component = vec![start];
            let mut at = 0;
            while at < component.len() {
                for &j in &self.adjacency[component[at]] {
                    if !seen[j] {
                        seen[j] = true;
                        component.push(j);
                    }
                }
                at += 1;
            }
            out.push(component);
        }
        out
    }

    /// A shortest path from `from` to `to` by edges (networkx `shortest_path`, unweighted).
    pub(crate) fn shortest_path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut previous = vec![usize::MAX; self.nodes.len()];
        previous[from] = from;
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(i) = queue.pop_front() {
            if i == to {
                let mut path = vec![to];
                while *path.last()? != from {
                    path.push(previous[*path.last()?]);
                }
                path.reverse();
                return Some(path);
            }
            for &j in &self.adjacency[i] {
                if previous[j] == usize::MAX {
                    previous[j] = i;
                    queue.push_back(j);
                }
            }
        }
        None
    }

    /// The first simple path (as nodes) from `from` to `to` of more than `longer_than` and at most
    /// `cutoff` edges through nodes `allowed` keeps, depth first in adjacency order (networkx
    /// `all_simple_edge_paths` on a subgraph, its first path that is long enough).
    pub(crate) fn first_simple_path(
        &self,
        from: usize,
        to: usize,
        cutoff: usize,
        longer_than: usize,
        allowed: &dyn Fn(usize) -> bool,
    ) -> Option<Vec<usize>> {
        let mut path = vec![from];
        let mut on_path = vec![false; self.nodes.len()];
        on_path[from] = true;
        let mut stack: Vec<usize> = vec![0];
        while let Some(&cursor) = stack.last() {
            let at = *path.last()?;
            let neighbours = &self.adjacency[at];
            if cursor >= neighbours.len() || path.len() > cutoff {
                stack.pop();
                if let Some(left) = path.pop() {
                    on_path[left] = false;
                }
                if let Some(c) = stack.last_mut() {
                    *c += 1;
                }
                continue;
            }
            let next = neighbours[cursor];
            if next == to {
                if path.len() > longer_than {
                    path.push(to);
                    return Some(path);
                }
                if let Some(c) = stack.last_mut() {
                    *c += 1;
                }
                continue;
            }
            if on_path[next] || !allowed(next) {
                if let Some(c) = stack.last_mut() {
                    *c += 1;
                }
                continue;
            }
            on_path[next] = true;
            path.push(next);
            stack.push(0);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Graph {
        let mut g = Graph::default();
        g.add_edge((0, 0), (1, 0));
        g.add_edge((1, 0), (1, 1));
        g.add_edge((1, 1), (0, 1));
        g.add_edge((0, 1), (0, 0));
        g
    }

    #[test]
    fn a_square_has_a_long_way_round_and_no_dead_ends() {
        let mut g = square();
        g.add_edge((1, 1), (5, 5));
        g.remove_dead_ends();
        assert_eq!(g.live().len(), 4);
        assert_eq!(g.components().len(), 1);
        g.remove_edge(0, 1);
        assert_eq!(g.shortest_path(0, 1).map(|p| p.len()), Some(4));
        assert_eq!(
            g.first_simple_path(0, 1, 7, 1, &|_| true).map(|p| p.len()),
            Some(4)
        );
        assert_eq!(g.first_simple_path(0, 1, 2, 1, &|_| true), None);
    }
}
