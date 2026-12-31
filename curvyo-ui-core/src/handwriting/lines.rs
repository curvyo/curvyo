//! Groups written strokes into lines, each with its writing height and baseline (ADR 0095 W2).
//!
//! A stroke is its centre line flattened to points in document mm (y down). Pure: no clock,
//! the same strokes always give the same lines.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Length, Point};

use super::baseline::{Baseline, Fit, cap_height, clusters, fit, median, median_height};

/// A stroke lower than this share of the set's median height may be a mark (a dot, an umlaut,
/// an accent, a separate bar).
pub const MARK_HEIGHT: f64 = 0.5;
/// A mark's centre lies at most this share of its host's height above the host's top.
pub const MARK_REACH: f64 = 0.75;
/// A chain of marks alone joins the chain below whose top lies at most this many median heights
/// below it.
pub const ORPHAN_REACH: f64 = 1.5;
/// A mark's centre x lies in its host's x span widened by this many median heights each side.
pub const MARK_WIDEN: f64 = 0.25;
/// A bar's centre lies above this share of its host's height, from the host's top down (a t-bar
/// written apart from its stem).
pub const MARK_DEPTH: f64 = 0.4;
/// A dot's centre lies above this share of its host's height, from the host's top down: a dot
/// sits on its letter, never beside the upper part of a descender of the line above.
pub const DOT_DEPTH: f64 = 0.1;
/// A small bar whose ink comes this many median heights near a body stroke's ink touches it.
pub const MARK_TOUCH: f64 = 0.1;
/// A small stroke at least this many times as wide as high is a bar (a dot is not).
pub const BAR_LENGTH: f64 = 3.0;
/// A stroke lower than this share of the median height and at least [`RULE_WIDTH`] median heights
/// wide is a rule (an underline, Proposal).
pub const RULE_HEIGHT: f64 = 0.25;
/// See [`RULE_HEIGHT`].
pub const RULE_WIDTH: f64 = 2.0;
/// A rule below a line's baseline and at most this many H under it is kept by that line.
pub const RULE_REACH: f64 = 1.5;
/// Two main strokes chain when their boxes overlap vertically by this share of the smaller
/// height.
pub const CHAIN_OVERLAP: f64 = 0.5;
/// ... and their horizontal gap is at most this many median heights.
pub const CHAIN_GAP: f64 = 4.0;
/// Two baselines less than this many H apart are one line.
pub const LINE_SEPARATION: f64 = 0.8;
/// A lower anchor cluster starts a line of its own only when the median top of its strokes lies
/// below this share of the upper line's median top above its baseline (a descender reaches up
/// into its own line's body, the next line's letters do not).
pub const LOWER_TOP: f64 = 0.5;

/// One written line.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenLine {
    /// The indices of its strokes, marks and kept strokes included, by the left edge of their
    /// box.
    pub strokes: Vec<usize>,
    /// The indices of its marks (dots, umlauts, accents, separate bars), which set neither H nor
    /// the baseline.
    pub marks: Vec<usize>,
    /// The indices of the strokes it keeps that are not text (an underline): they set neither H
    /// nor the baseline, are not read and stay when the line is converted (Proposal).
    pub kept: Vec<usize>,
    /// The written height H.
    pub h: Length,
    /// The fitted baseline.
    pub baseline: Baseline,
}

/// A stroke's axis-aligned box.
#[derive(Debug, Clone, Copy, Default)]
struct Box2 {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Box2 {
    fn of(points: &[Point]) -> Option<Self> {
        let first = points.first()?;
        let mut b = Self {
            x0: first.x,
            x1: first.x,
            y0: first.y,
            y1: first.y,
        };
        for p in points {
            b.x0 = b.x0.min(p.x);
            b.x1 = b.x1.max(p.x);
            b.y0 = b.y0.min(p.y);
            b.y1 = b.y1.max(p.y);
        }
        Some(b)
    }
    fn height(&self) -> f64 {
        self.y1 - self.y0
    }
    fn cx(&self) -> f64 {
        f64::midpoint(self.x0, self.x1)
    }
    fn cy(&self) -> f64 {
        f64::midpoint(self.y0, self.y1)
    }
}

/// What the grouping steps share: the strokes, their boxes, which of them are rules, and the
/// set's median stroke height.
struct Grouping<'a> {
    strokes: &'a [Vec<Point>],
    b: &'a dyn Fn(usize) -> Box2,
    rule: &'a dyn Fn(usize) -> bool,
    m: f64,
}

/// The lines of `strokes`, top to bottom by their baseline at the ink's left edge; a stroke with
/// no point belongs to no line.
#[must_use]
pub fn group_lines(strokes: &[Vec<Point>]) -> Vec<WrittenLine> {
    let boxes: Vec<Option<Box2>> = strokes.iter().map(|s| Box2::of(s)).collect();
    let present: Vec<usize> = (0..strokes.len()).filter(|&i| boxes[i].is_some()).collect();
    if present.is_empty() {
        return Vec::new();
    }
    let b = |i: usize| boxes[i].unwrap_or_default();
    let m = median_height(present.iter().map(|&i| b(i).height()));
    let rule = |i: usize| {
        let sb = b(i);
        sb.height() < RULE_HEIGHT * m && sb.x1 - sb.x0 >= RULE_WIDTH * m
    };
    let g = Grouping {
        strokes,
        b: &b,
        rule: &rule,
        m,
    };
    let mut hosts = mark_hosts(&present, &g);
    let mains: Vec<usize> = present
        .iter()
        .copied()
        .filter(|i| hosts[*i].is_none())
        .collect();
    let mut chains: Vec<Vec<usize>> = chain(&mains, &b, m)
        .into_iter()
        .flat_map(|c| split_chain(c, &g))
        .collect();
    merge_chains(&mut chains, &g);
    adopt_orphans(&mut chains, &mut hosts, &g);
    attach_rules(&mut chains, &g);
    let left = present
        .iter()
        .map(|&i| b(i).x0)
        .fold(f64::INFINITY, f64::min);
    let mut lines: Vec<WrittenLine> = chains
        .into_iter()
        .map(|mains| {
            let marks: Vec<usize> = present
                .iter()
                .copied()
                .filter(|&i| hosts[i].is_some_and(|h| mains.contains(&h)))
                .collect();
            build_line(&g, mains, marks)
        })
        .collect();
    lines.sort_by(|p, q| p.baseline.y_at(left).total_cmp(&q.baseline.y_at(left)));
    lines
}

/// Per stroke index the stroke it is a mark of, `None` for a main stroke: a small stroke belongs
/// to the body stroke it touches when it is a bar (a crossbar), else to the nearest body stroke below it within
/// reach whose x span holds it (never to a stroke whose centre lies above it, so never to the
/// line above).
fn mark_hosts(present: &[usize], g: &Grouping) -> Vec<Option<usize>> {
    let (b, rule, m) = (g.b, g.rule, g.m);
    let small = |i: usize| b(i).height() < MARK_HEIGHT * m && !rule(i);
    let len = present.iter().max().map_or(0, |&i| i + 1);
    let mut hosts = vec![None; len];
    for &s in present.iter().filter(|&&s| small(s)) {
        let sb = b(s);
        let bar = sb.x1 - sb.x0 >= BAR_LENGTH * sb.height();
        let depth = if bar { MARK_DEPTH } else { DOT_DEPTH };
        let key = |t: usize| {
            let tb = b(t);
            let gap = (tb.y0 - sb.cy()).max(0.0);
            let dx = (tb.x0 - sb.cx()).max(sb.cx() - tb.x1).max(0.0);
            let fits = !small(t)
                && !rule(t)
                && tb.cy() > sb.cy()
                && sb.cy() <= tb.y0 + depth * tb.height()
                && gap <= MARK_REACH * tb.height()
                && dx <= MARK_WIDEN * m;
            fits.then_some(gap + dx)
        };
        let body = |t: usize| t != s && !small(t) && !rule(t);
        let touched = present
            .iter()
            .filter(|&&t| body(t))
            .map(|&t| (ink_distance(&g.strokes[s], &g.strokes[t]), t))
            .filter(|&(d, _)| bar && d <= MARK_TOUCH * m)
            // A bar on top of or across its letter before one it only grazes from below (a
            // T's bar on the baseline of the line above).
            .min_by_key(|&(d, t)| {
                let tb = b(t);
                let above = tb.cy() < sb.cy() - MARK_TOUCH * tb.height();
                (above, OrderedMm(d))
            })
            .map(|(_, t)| t);
        hosts[s] = touched.or_else(|| {
            present
                .iter()
                .filter_map(|&t| key(t).map(|k| (k, t)))
                .min_by(|p, q| p.0.total_cmp(&q.0))
                .map(|(_, t)| t)
        });
    }
    hosts
}

/// A distance in mm ordered by `total_cmp`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct OrderedMm(f64);

impl Eq for OrderedMm {}

impl PartialOrd for OrderedMm {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedMm {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The smallest distance from a point of `a` to the polyline `b`.
fn ink_distance(a: &[Point], b: &[Point]) -> f64 {
    let segment = |p: &Point, u: &Point, v: &Point| {
        let (dx, dy) = (v.x - u.x, v.y - u.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((p.x - u.x) * dx + (p.y - u.y) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        libm::hypot(p.x - u.x - t * dx, p.y - u.y - t * dy)
    };
    a.iter()
        .map(|p| match b {
            [] => f64::INFINITY,
            [only] => libm::hypot(p.x - only.x, p.y - only.y),
            _ => b
                .windows(2)
                .map(|w| segment(p, &w[0], &w[1]))
                .fold(f64::INFINITY, f64::min),
        })
        .fold(f64::INFINITY, f64::min)
}

/// The main strokes chained into groups by vertical overlap and horizontal nearness.
fn chain(mains: &[usize], b: &dyn Fn(usize) -> Box2, m: f64) -> Vec<Vec<usize>> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..mains.len()).collect();
    for p in 0..mains.len() {
        for q in p + 1..mains.len() {
            let (pb, qb) = (b(mains[p]), b(mains[q]));
            let overlap = pb.y1.min(qb.y1) - pb.y0.max(qb.y0);
            let gap = (qb.x0 - pb.x1).max(pb.x0 - qb.x1);
            if overlap >= 0.0
                && overlap >= CHAIN_OVERLAP * pb.height().min(qb.height())
                && gap <= CHAIN_GAP * m
            {
                let (rp, rq) = (root(&mut parent, p), root(&mut parent, q));
                parent[rp] = rq;
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut of_root: Vec<Option<usize>> = vec![None; mains.len()];
    for (i, &stroke) in mains.iter().enumerate() {
        let r = root(&mut parent, i);
        let g = *of_root[r].get_or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(stroke);
    }
    groups
}

/// Splits a chain whose anchors stand on two or more baselines at least [`LINE_SEPARATION`] H
/// apart (an ascender or descender reaching into the next line chained them): each stroke goes
/// to the line whose body band its upper part (one x-height from its top) overlaps most.
fn split_chain(chain: Vec<usize>, g: &Grouping) -> Vec<Vec<usize>> {
    let strokes = g.strokes;
    let c = clusters(strokes, &chain, g.m);
    let Some(start) = c.baseline_group() else {
        return vec![chain];
    };
    let across = |i: usize| strokes[i].iter().map(|p| p.y - c.slope * p.x);
    let tops: Vec<f64> = chain
        .iter()
        .map(|&i| across(i).fold(f64::INFINITY, f64::min))
        .collect();
    let bottoms: Vec<f64> = chain
        .iter()
        .map(|&i| across(i).fold(f64::NEG_INFINITY, f64::max))
        .collect();
    // (level, H, median top) of a cluster from its strokes' tops.
    let stats = |g: usize| {
        let level = c.groups[g].0;
        let mut up: Vec<f64> = c.groups[g].1.iter().map(|&k| level - tops[k]).collect();
        (level, cap_height(&up), median(&mut up).unwrap_or(0.0))
    };
    let mut levels = vec![stats(start)];
    for (g, group) in c.groups.iter().enumerate().skip(start + 1) {
        let (level, h, xh) = levels[levels.len() - 1];
        let mut own: Vec<f64> = group.1.iter().map(|&k| tops[k]).collect();
        let own_top = median(&mut own).unwrap_or(f64::NEG_INFINITY);
        if own.len() >= 2
            && group.0 - level >= LINE_SEPARATION * h
            && own_top > level - LOWER_TOP * xh
        {
            levels.push(stats(g));
        }
    }
    if levels.len() == 1 {
        return vec![chain];
    }
    let mut xhs: Vec<f64> = levels.iter().map(|l| l.2).collect();
    let xh = median(&mut xhs).unwrap_or(0.0);
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); levels.len()];
    for (k, &i) in chain.iter().enumerate() {
        let (lo, hi) = (tops[k], (tops[k] + xh).min(bottoms[k]));
        let score = |l: &(f64, f64, f64)| {
            let overlap = hi.min(l.0) - lo.max(l.0 - l.1);
            let off = (f64::midpoint(lo, hi) - (l.0 - 0.5 * l.1)).abs();
            (overlap, -off)
        };
        let best = (0..levels.len())
            .max_by(|&p, &q| {
                let (sp, sq) = (score(&levels[p]), score(&levels[q]));
                sp.0.total_cmp(&sq.0).then(sp.1.total_cmp(&sq.1))
            })
            .unwrap_or(0);
        out[best].push(i);
    }
    out.retain(|g| !g.is_empty());
    out
}

/// The fit of a chain's body strokes (its rules left out) and its x span.
fn chain_fit(c: &[usize], g: &Grouping) -> (Fit, f64, f64) {
    let (b, rule) = (g.b, g.rule);
    let body: Vec<usize> = c.iter().copied().filter(|&i| !rule(i)).collect();
    let f = fit(g.strokes, if body.is_empty() { c } else { &body }, g.m);
    let x0 = c.iter().map(|&i| b(i).x0).fold(f64::INFINITY, f64::min);
    let x1 = c.iter().map(|&i| b(i).x1).fold(f64::NEG_INFINITY, f64::max);
    (f, x0, x1)
}

/// Merges chains whose baselines, extended, lie less than [`LINE_SEPARATION`] H apart, until
/// no pair does.
fn merge_chains(chains: &mut Vec<Vec<usize>>, g: &Grouping) {
    loop {
        let fits: Vec<(Fit, f64, f64)> = chains.iter().map(|c| chain_fit(c, g)).collect();
        let pair = (0..chains.len())
            .flat_map(|p| (p + 1..chains.len()).map(move |q| (p, q)))
            .find(|&(p, q)| {
                let (fp, p0, p1) = fits[p];
                let (fq, q0, q1) = fits[q];
                let x = f64::midpoint(p0.max(q0), p1.min(q1));
                (fp.baseline.y_at(x) - fq.baseline.y_at(x)).abs() < LINE_SEPARATION * fp.h.max(fq.h)
            });
        let Some((p, q)) = pair else { return };
        let moved = chains.remove(q);
        chains[p].extend(moved);
    }
}

/// Makes the strokes of a chain of mark-sized strokes alone (the dots over a capital, which
/// stand too far above its top) marks of the nearest chain below whose x span holds them and
/// whose top lies within [`ORPHAN_REACH`] median heights below them (Proposal, beside W2).
fn adopt_orphans(chains: &mut Vec<Vec<usize>>, hosts: &mut [Option<usize>], g: &Grouping) {
    let (b, rule, m) = (g.b, g.rule, g.m);
    let small = |c: &[usize]| {
        c.iter()
            .all(|&i| b(i).height() < MARK_HEIGHT * m && !rule(i))
    };
    let mut k = 0;
    while k < chains.len() {
        if !small(&chains[k]) {
            k += 1;
            continue;
        }
        let orphan = chains[k].clone();
        let host_of = |s: usize| {
            let sb = b(s);
            chains
                .iter()
                .filter(|c| !small(c))
                .filter_map(|c| {
                    let x0 = c.iter().map(|&i| b(i).x0).fold(f64::INFINITY, f64::min);
                    let x1 = c.iter().map(|&i| b(i).x1).fold(f64::NEG_INFINITY, f64::max);
                    let top = c.iter().map(|&i| b(i).y0).fold(f64::INFINITY, f64::min);
                    let drop = top - sb.cy();
                    let inside = sb.cx() >= x0 - MARK_WIDEN * m && sb.cx() <= x1 + MARK_WIDEN * m;
                    (inside && drop > -MARK_HEIGHT * m && drop <= ORPHAN_REACH * m)
                        .then(|| (drop, c[0]))
                })
                .min_by(|p, q| p.0.total_cmp(&q.0))
                .map(|(_, host)| host)
        };
        let found: Vec<Option<usize>> = orphan.iter().map(|&s| host_of(s)).collect();
        if found.iter().all(Option::is_some) {
            for (&s, host) in orphan.iter().zip(found) {
                hosts[s] = host;
            }
            chains.remove(k);
        } else {
            k += 1;
        }
    }
}

/// Moves each chain of rules alone (an underline far enough below its line to stand apart) to
/// the nearest line above it whose x span it overlaps and whose baseline lies at most
/// [`RULE_REACH`] H above it.
fn attach_rules(chains: &mut Vec<Vec<usize>>, g: &Grouping) {
    let (b, rule) = (g.b, g.rule);
    let mut k = 0;
    while k < chains.len() {
        if !chains[k].iter().all(|&i| rule(i)) {
            k += 1;
            continue;
        }
        let (x0, x1) = chains[k]
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |acc, &i| {
                (acc.0.min(b(i).x0), acc.1.max(b(i).x1))
            });
        let rule_y = chains[k]
            .iter()
            .map(|&i| b(i).cy())
            .fold(f64::INFINITY, f64::min);
        let mid = f64::midpoint(x0, x1);
        let host = (0..chains.len())
            .filter(|&other| other != k && !chains[other].iter().all(|&i| rule(i)))
            .filter_map(|other| {
                let (line, left, right) = chain_fit(&chains[other], g);
                let below = rule_y - line.baseline.y_at(mid);
                let over = left <= x1 && x0 <= right;
                (over && below >= 0.0 && below <= RULE_REACH * line.h).then_some((below, other))
            })
            .min_by(|one, two| one.0.total_cmp(&two.0))
            .map(|(_, other)| other);
        if let Some(other) = host {
            let moved = chains.remove(k);
            let other = if other > k { other - 1 } else { other };
            chains[other].extend(moved);
        } else {
            k += 1;
        }
    }
}

/// The line of `mains` with its `marks`; the rules below its baseline are kept, not text.
fn build_line(g: &Grouping, mains: Vec<usize>, mut marks: Vec<usize>) -> WrittenLine {
    let (b, rule) = (g.b, g.rule);
    let (f, _, _) = chain_fit(&mains, g);
    let mut kept: Vec<usize> = mains
        .iter()
        .copied()
        .filter(|&i| rule(i) && b(i).cy() > f.baseline.y_at(b(i).cx()))
        .collect();
    if kept.len() == mains.len() {
        kept.clear();
    }
    let mut all: Vec<usize> = mains.into_iter().chain(marks.iter().copied()).collect();
    all.sort_by(|&p, &q| b(p).x0.total_cmp(&b(q).x0).then(p.cmp(&q)));
    marks.sort_unstable();
    kept.sort_unstable();
    let left = all.iter().map(|&i| b(i).x0).fold(f64::INFINITY, f64::min);
    let mut baseline = f.baseline;
    baseline.origin = Point::new(left, baseline.y_at(left));
    WrittenLine {
        strokes: all,
        marks,
        kept,
        h: Length::from_mm(f.h),
        baseline,
    }
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
