// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the networkx `eulerize` that `lib/stitches/tatami_fill.py`
// (`graph_make_valid`) calls; see `NOTICE.md`.
//
// The odd nodes, their pair paths and the automatic keys follow networkx 3.4.2
// `networkx/algorithms/euler.py` `eulerize`. The matching is Curvyo's own (`adrs.md` EM39):
// exact up to 16 odd nodes instead of networkx's blossom `max_weight_matching`. The parts that
// follow networkx: Copyright (C) 2004-2024, NetworkX Developers (Aric Hagberg, Dan Schult, Pieter
// Swart); all rights reserved; BSD-3-Clause:
//
// Redistribution and use in source and binary forms, with or without modification, are permitted
// provided that the following conditions are met: (1) Redistributions of source code must retain
// the above copyright notice, this list of conditions and the following disclaimer.
// (2) Redistributions in binary form must reproduce the above copyright notice, this list of
// conditions and the following disclaimer in the documentation and/or other materials provided
// with the distribution. (3) Neither the name of the NetworkX Developers nor the names of its
// contributors may be used to endorse or promote products derived from this software without
// specific prior written permission. THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO
// EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
// CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF
// THE POSSIBILITY OF SUCH DAMAGE.

//! The edges that make a connected multigraph Eulerian: hop-shortest paths between its odd
//! nodes, paired so the added edges are fewest.

use crate::multigraph::{EdgeData, Key, MultiGraph, NodeId};

/// Up to this many odd nodes the pairing is exact; beyond, the nearest pairs go first.
const EXACT_ODD_NODES: usize = 16;

/// The edges networkx `eulerize` adds to `graph`, each as its two nodes and its automatic key, in
/// the order networkx's `edges()` yields them on the result.
pub(crate) fn eulerize(graph: &MultiGraph) -> Vec<(NodeId, NodeId, u32)> {
    let mut g = graph.copy();
    let odd: Vec<NodeId> = (0..g.len())
        .filter(|&v| !g.degree(v).is_multiple_of(2))
        .collect();
    if odd.is_empty() {
        return Vec::new();
    }
    let n = odd.len();
    let mut paths = vec![vec![None; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            paths[i][j] = g.shortest_hops(odd[i], odd[j]);
        }
    }
    let hops = |i: usize, j: usize| {
        let (a, b) = (i.min(j), i.max(j));
        paths[a][b].as_ref().map_or(usize::MAX / 4, Vec::len)
    };
    let pairs = if n <= EXACT_ODD_NODES {
        exact_pairs(n, &hops)
    } else {
        nearest_pairs(n, &hops)
    };
    for (i, j) in pairs {
        let Some(path) = paths[i.min(j)][i.max(j)].clone() else {
            continue;
        };
        for w in path.windows(2) {
            let key = new_edge_key(&g, w[0], w[1]);
            g.add_edge(w[0], w[1], Key::Auto(key), EdgeData::default());
        }
    }
    g.edges()
        .into_iter()
        .filter_map(|(u, v, k, _)| match k {
            Key::Auto(key) => Some((u, v, key)),
            _ => None,
        })
        .collect()
}

/// networkx `new_edge_key`: the number of edges between `u` and `v`, raised past any taken.
fn new_edge_key(g: &MultiGraph, u: NodeId, v: NodeId) -> u32 {
    let keys = g.keys(u, v);
    let mut key = u32::try_from(keys.len()).unwrap_or(u32::MAX);
    while keys.iter().any(|(k, _)| *k == Key::Auto(key)) {
        key += 1;
    }
    key
}

/// The pairing of `n` odd nodes with the fewest path nodes in total: the lowest unpaired node
/// takes each partner in node order, the first best on a tie.
fn exact_pairs(n: usize, hops: &dyn Fn(usize, usize) -> usize) -> Vec<(usize, usize)> {
    let full = (1_usize << n) - 1;
    let mut best = vec![usize::MAX; full + 1];
    let mut choice = vec![(0, 0); full + 1];
    best[full] = 0;
    for mask in (0..full).rev() {
        let Some(i) = (0..n).find(|&i| mask & (1 << i) == 0) else {
            continue;
        };
        for j in i + 1..n {
            if mask & (1 << j) != 0 {
                continue;
            }
            let next = mask | (1 << i) | (1 << j);
            if best[next] == usize::MAX {
                continue;
            }
            let total = best[next] + hops(i, j);
            if total < best[mask] {
                best[mask] = total;
                choice[mask] = (i, j);
            }
        }
    }
    let mut out = Vec::new();
    let mut mask = 0;
    while mask != full && best[mask] != usize::MAX {
        let (i, j) = choice[mask];
        out.push((i, j));
        mask |= (1 << i) | (1 << j);
    }
    out
}

/// The pairing of many odd nodes: the pairs with the fewest path nodes first, then node order.
fn nearest_pairs(n: usize, hops: &dyn Fn(usize, usize) -> usize) -> Vec<(usize, usize)> {
    let mut all: Vec<(usize, usize, usize)> = (0..n)
        .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
        .map(|(i, j)| (hops(i, j), i, j))
        .collect();
    all.sort_unstable();
    let mut used = vec![false; n];
    let mut out = Vec::new();
    for (_, i, j) in all {
        if !used[i] && !used[j] {
            used[i] = true;
            used[j] = true;
            out.push((i, j));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Point;

    #[test]
    fn a_path_of_three_edges_gets_its_two_ends_joined_along_it() {
        let mut g = MultiGraph::default();
        let ids: Vec<NodeId> = (0..4)
            .map(|i| g.add_node(Point::new(f64::from(i), 0.0)))
            .collect();
        for w in ids.windows(2) {
            g.add_edge(w[0], w[1], Key::Segment, EdgeData::default());
        }
        let added = eulerize(&g);
        assert_eq!(added, vec![(0, 1, 1), (1, 2, 1), (2, 3, 1)]);
    }

    #[test]
    fn the_exact_pairing_takes_the_fewest_path_nodes() {
        // Odd nodes 0..4 on a line: pairing (0,1),(2,3) beats (0,2),(1,3) and (0,3),(1,2).
        let at = |i: usize, j: usize| j - i + 1;
        assert_eq!(exact_pairs(4, &at), vec![(0, 1), (2, 3)]);
        assert_eq!(nearest_pairs(4, &at), vec![(0, 1), (2, 3)]);
    }
}
