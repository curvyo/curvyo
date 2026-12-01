// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces networkx `shortest_path` as `lib/stitches/tatami_fill.py` calls it;
// see `NOTICE.md`.
//
// These two searches transliterate networkx 3.4.2 (`bidirectional_dijkstra` in
// `networkx/algorithms/shortest_paths/weighted.py`, `_bidirectional_pred_succ` in
// `networkx/algorithms/shortest_paths/unweighted.py`), so their ties fall as upstream's:
// Copyright (C) 2004-2024, NetworkX Developers (Aric Hagberg, Dan Schult, Pieter Swart); all
// rights reserved; BSD-3-Clause:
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

//! The multigraph's two searches, lightest path and fewest edges, with networkx's tie order.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::{EdgeData, Key, MultiGraph, NodeId};

/// "Not reached" and "the search's root" in the breadth-first predecessor tables.
pub(super) const UNSEEN: usize = usize::MAX;
pub(super) const ROOT: usize = usize::MAX - 1;

/// The two directions' final distances, tentative distances and predecessors, each entry valid
/// when its stamp is the current round.
#[derive(Debug, Clone, Default)]
pub(super) struct Tables {
    round: u32,
    dists: [Vec<(u32, f64)>; 2],
    seen: [Vec<(u32, f64)>; 2],
    pred: [Vec<usize>; 2],
}

impl Tables {
    pub(super) fn start(&mut self, n: usize) {
        for dir in 0..2 {
            if self.dists[dir].len() < n {
                self.dists[dir].resize(n, (0, 0.0));
                self.seen[dir].resize(n, (0, 0.0));
                self.pred[dir].resize(n, UNSEEN);
            }
        }
        self.round = self.round.wrapping_add(1);
        if self.round == 0 {
            for dir in 0..2 {
                self.dists[dir].fill((0, 0.0));
                self.seen[dir].fill((0, 0.0));
            }
            self.round = 1;
        }
    }

    fn dist(&self, dir: usize, v: NodeId) -> Option<f64> {
        let (stamp, d) = self.dists[dir][v];
        (stamp == self.round).then_some(d)
    }

    fn seen(&self, dir: usize, v: NodeId) -> Option<f64> {
        let (stamp, d) = self.seen[dir][v];
        (stamp == self.round).then_some(d)
    }

    /// The chain of predecessors in direction `dir` from `w` back to its root, root first.
    fn chain(&self, dir: usize, w: NodeId) -> Vec<NodeId> {
        let mut out = vec![w];
        let mut at = w;
        while self.pred[dir][at] != ROOT {
            at = self.pred[dir][at];
            out.push(at);
        }
        out.reverse();
        out
    }
}

/// A search's heap entry, ordered as Python's `(distance, count)` tuples, smallest first.
#[derive(PartialEq)]
struct Entry(f64, u64, NodeId);

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

impl MultiGraph {
    /// The lightest weight of the edges between `v` and `w` (networkx's multigraph weight).
    fn weight(keys: &[(Key, EdgeData)]) -> f64 {
        keys.iter()
            .map(|(_, d)| d.weight.unwrap_or(1.0))
            .fold(f64::INFINITY, f64::min)
    }

    /// The chain of `pred` from `w` back to its root, root first.
    fn chain(pred: &[usize], w: NodeId) -> Vec<NodeId> {
        let mut out = vec![w];
        let mut at = w;
        while pred[at] != ROOT {
            at = pred[at];
            out.push(at);
        }
        out.reverse();
        out
    }

    /// The lightest path from `source` to `target` by edge weight, networkx
    /// `bidirectional_dijkstra` with its tie order; `None` without one.
    pub(crate) fn shortest_weighted(&self, source: NodeId, target: NodeId) -> Option<Vec<NodeId>> {
        if source == target {
            return Some(vec![source]);
        }
        let mut t = self.search.borrow_mut();
        t.start(self.nodes.len());
        let round = t.round;
        let mut fringe = [BinaryHeap::new(), BinaryHeap::new()];
        let mut count = 0_u64;
        for (dir, root) in [(0, source), (1, target)] {
            t.seen[dir][root] = (round, 0.0);
            t.pred[dir][root] = ROOT;
            fringe[dir].push(Entry(0.0, count, root));
            count += 1;
        }
        let mut final_dist = f64::INFINITY;
        let mut final_path: Vec<NodeId> = Vec::new();
        let mut dir = 1;
        while !fringe[0].is_empty() && !fringe[1].is_empty() {
            dir = 1 - dir;
            let Some(Entry(dist, _, v)) = fringe[dir].pop() else {
                break;
            };
            if t.dist(dir, v).is_some() {
                continue;
            }
            t.dists[dir][v] = (round, dist);
            if t.dist(1 - dir, v).is_some() {
                return Some(final_path);
            }
            for (w, keys) in &self.adj[v] {
                let w = *w;
                if t.dist(dir, w).is_some() {
                    continue;
                }
                let length = dist + Self::weight(keys);
                if t.seen(dir, w).is_none_or(|seen| length < seen) {
                    t.seen[dir][w] = (round, length);
                    fringe[dir].push(Entry(length, count, w));
                    count += 1;
                    t.pred[dir][w] = v;
                    if let (Some(a), Some(b)) = (t.seen(0, w), t.seen(1, w)) {
                        let total = a + b;
                        if final_path.is_empty() || final_dist > total {
                            final_dist = total;
                            let mut path = t.chain(0, w);
                            let mut back = t.chain(1, w);
                            back.reverse();
                            path.extend(back.into_iter().skip(1));
                            final_path = path;
                        }
                    }
                }
            }
        }
        None
    }

    /// A path from `source` to `target` with the fewest edges, networkx
    /// `bidirectional_shortest_path` with its tie order; `None` without one.
    pub(crate) fn shortest_hops(&self, source: NodeId, target: NodeId) -> Option<Vec<NodeId>> {
        if source == target {
            return Some(vec![source]);
        }
        let n = self.nodes.len();
        let mut pred = vec![UNSEEN; n];
        let mut succ = vec![UNSEEN; n];
        pred[source] = ROOT;
        succ[target] = ROOT;
        let mut forward = vec![source];
        let mut reverse = vec![target];
        let mut meet = None;
        'search: while !forward.is_empty() && !reverse.is_empty() {
            if forward.len() <= reverse.len() {
                for v in std::mem::take(&mut forward) {
                    for (w, _) in &self.adj[v] {
                        if pred[*w] == UNSEEN {
                            forward.push(*w);
                            pred[*w] = v;
                        }
                        if succ[*w] != UNSEEN {
                            meet = Some(*w);
                            break 'search;
                        }
                    }
                }
            } else {
                for v in std::mem::take(&mut reverse) {
                    for (w, _) in &self.adj[v] {
                        if succ[*w] == UNSEEN {
                            succ[*w] = v;
                            reverse.push(*w);
                        }
                        if pred[*w] != UNSEEN {
                            meet = Some(*w);
                            break 'search;
                        }
                    }
                }
            }
        }
        let w = meet?;
        let mut path = Self::chain(&pred, w);
        let mut at = w;
        while succ[at] != ROOT {
            at = succ[at];
            path.push(at);
        }
        Some(path)
    }
}
