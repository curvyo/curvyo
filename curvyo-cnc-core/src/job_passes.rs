//! The passes of one tool path (`specs/0161-cnc-output` criteria 8, 50, 52 and 57, `adrs.md` CN19,
//! CN18): a Profile loop's equal depth steps lifted over its tabs below the tab top, and a
//! V-carve path's passes clamped at the step-down.

use std::collections::HashMap;

use curvyo_geometry_core::{OrderPath, PointUm, order_paths};

use crate::job::{Emit, OperationLoops, pass_depth};
use crate::job_moves::MoveKind;
use crate::profile_toolpath::ItemLoops;
use crate::work::WorkPoint;

/// The tab lifts of one path: its stretches in µm of arc from its start, and the tab top's Z.
pub(crate) struct Tabs {
    stretches: Vec<(f64, f64)>,
    top: f64,
}

impl Tabs {
    /// The lifts over `stretches` up to `top`.
    pub(crate) const fn new(stretches: Vec<(f64, f64)>, top: f64) -> Self {
        Self { stretches, top }
    }

    fn over(&self, arc: f64) -> bool {
        self.stretches.iter().any(|&(a, b)| a <= arc && arc < b)
    }
}

/// The passes of one path `points` (a closed loop ends on its start) down to `depth_mm`; a pass
/// below the tab top rises to it over each tab stretch at the plunge feed, crosses at the feed and
/// goes back down (criterion 50).
pub(crate) fn push_loop(
    emit: &mut Emit<'_>,
    points: &[WorkPoint],
    n: u32,
    depth_mm: f64,
    tabs: &Tabs,
) {
    let Some(&start) = points.first() else {
        return;
    };
    for k in 1..=n {
        let z = -pass_depth(depth_mm, k, n);
        emit.push(MoveKind::Rapid, start.at_z(emit.safe), 0);
        if tabs.stretches.is_empty() || z >= tabs.top - 1e-9 {
            emit.push(MoveKind::Plunge, start.at_z(z), k);
            for p in &points[1..] {
                emit.push(MoveKind::Cut, p.at_z(z), k);
            }
        } else {
            lifted_pass(emit, points, z, tabs, k);
        }
        let end = points[points.len() - 1];
        emit.push(MoveKind::Rapid, end.at_z(emit.safe), 0);
    }
}

/// One pass at `z` along `points`, lifted to the tab top over `tabs`' stretches.
fn lifted_pass(emit: &mut Emit<'_>, points: &[WorkPoint], z: f64, tabs: &Tabs, pass: u32) {
    let mut lifted = tabs.over(0.0);
    let height = |lifted: bool| if lifted { tabs.top } else { z };
    emit.push(MoveKind::Plunge, points[0].at_z(height(lifted)), pass);
    let mut arc = 0.0;
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let length = 1_000.0 * from.distance(to);
        let mut cuts: Vec<f64> = tabs
            .stretches
            .iter()
            .flat_map(|&(start, end)| [start, end])
            .filter(|&cut| cut > 0.0 && cut >= arc && cut < arc + length)
            .collect();
        cuts.sort_by(f64::total_cmp);
        for cut in cuts {
            let share = (cut - arc) / length;
            let at = WorkPoint::mm(
                from.x() + (to.x() - from.x()) * share,
                from.y() + (to.y() - from.y()) * share,
                0.0,
            );
            emit.push(MoveKind::Cut, at.at_z(height(lifted)), pass);
            lifted = !lifted;
            emit.push(MoveKind::Plunge, at.at_z(height(lifted)), pass);
        }
        emit.push(MoveKind::Cut, to.at_z(height(lifted)), pass);
        arc += length;
    }
}

/// A V-carve's paths nearest-next, each in its passes: pass k at min(depth, k x step-down), as
/// many as its deepest point needs (criteria 52 and 57).
pub(crate) fn vcarve_moves(
    op: &OperationLoops<'_>,
    head: PointUm,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let mut paths = Vec::new();
    let mut depths: Vec<HashMap<PointUm, f64>> = Vec::new();
    for (item, loops) in op.items.iter().enumerate() {
        if let ItemLoops::Carve(carve) = loops {
            for path in &carve.paths {
                let points: Vec<PointUm> =
                    path.points.iter().map(|p| PointUm::of_mm(p.at)).collect();
                depths.push(
                    points
                        .iter()
                        .copied()
                        .zip(path.points.iter().map(|p| p.depth))
                        .collect(),
                );
                paths.push(OrderPath {
                    points,
                    closed: path.closed,
                    rank: (u32::try_from(item).unwrap_or(u32::MAX), 0),
                });
            }
        }
    }
    let (runs, end) = order_paths(&paths, head);
    let step = op.tool.step_down.get();
    for run in runs {
        let depth = &depths[run.index];
        let along: Vec<(WorkPoint, f64)> = run
            .points
            .iter()
            .map(|p| (emit.work(p.to_mm()), depth.get(p).copied().unwrap_or(0.0)))
            .collect();
        let deepest = along.iter().map(|a| a.1).fold(0.0, f64::max);
        if deepest <= 0.0 {
            continue;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a finite quotient of two positive depths, below a thousand passes
        let passes = ((deepest / step) - 1e-9).ceil().max(1.0) as u32;
        for k in 1..=passes {
            let cap = (f64::from(k) * step).min(deepest);
            let z = |d: f64| -d.min(cap);
            let (start, d0) = along[0];
            emit.push(MoveKind::Rapid, start.at_z(emit.safe), 0);
            emit.push(MoveKind::Plunge, start.at_z(z(d0)), k);
            for &(p, d) in &along[1..] {
                emit.push(MoveKind::Cut, p.at_z(z(d)), k);
            }
            let last = along[along.len() - 1].0;
            emit.push(MoveKind::Rapid, last.at_z(emit.safe), 0);
        }
    }
    (paths.len(), end)
}
