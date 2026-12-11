//! A multi-pass Pocket as the job runs it (`specs/0161-cnc-output` criteria 152 and 153,
//! `adrs.md` CN57, CN58): one unit per pass, an earlier Clear pass split at an Edge radius
//! pass's corner, and the Edge radius pass's contours on the area inset by the ball's radius.

use crate::clearing::{Clearing, inset_rings};
use crate::job::JobOperation;
use crate::operation_options::OperationSettings;
use crate::pocket::PocketRings;
use crate::pocket_passes::PassKind;
use crate::profile_toolpath::{ItemLoops, ItemOutline, ToolLoop};
use crate::tools::{Tool, ToolKind};
use crate::units::{Depth, LeaveMm, PocketOffset};

/// How much deeper than an Edge radius pass's corner top an earlier pass must reach before its
/// corner is reserved, in mm (CN58).
const RESERVE_TOLERANCE_MM: f64 = 0.001;

/// The part of a pass one job unit runs (CN57, CN58).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassUnit {
    /// The pass, by index in the Pocket's list (0 is pass 1).
    pub pass: usize,
    /// The depth below Z 0 its levels start at, in mm: 0, or an Edge radius pass's corner top.
    pub top_mm: f64,
    /// The depth of its last level, in mm.
    pub bottom_mm: f64,
    /// Whether it is an Edge radius pass's contours (criterion 153).
    pub edge: bool,
}

impl OperationSettings {
    /// Pass `index` of a Pocket as the numbers of a one-pass Pocket: what its tool's numbers are
    /// resolved from and its unit is made of; an Edge radius pass runs at the operation's Depth.
    /// `None` past the end.
    #[must_use]
    pub fn pass_settings(&self, index: usize) -> Option<Self> {
        let pass = self.pass_list().into_iter().nth(index)?;
        let mut out = self.clone();
        out.passes = Vec::new();
        out.unit = None;
        out.pass_name = pass.name;
        out.pass_kind = pass.kind;
        out.tool = pass.tool;
        out.pocket = pass.pocket;
        out.step_down = pass.step_down;
        out.feed = pass.feed;
        out.plunge = pass.plunge;
        if pass.kind == PassKind::Clear {
            out.depth = pass.depth;
        }
        Some(out)
    }
}

/// The units of a Pocket `depth` deep whose passes, in list order, are `passes` (each from
/// [`OperationSettings::pass_settings`] with the tool it runs): an Edge radius pass on a ball
/// end mill of radius `r_b` is one unit of contours on the area inset by `r_b`, its levels from
/// `depth - r_b` to `depth` (an Edge radius pass on another tool runs nothing: the page's check
/// names it); a Clear pass is one unit to its floor, or, where a later Edge radius pass rounds
/// the corner and the pass reaches below `depth - r_b`, two: down to `depth - r_b` on its area,
/// then on with its area inset by a further `r_b`, so the corner stays for the ball (CN58).
#[must_use]
pub fn pass_units(
    passes: &[(OperationSettings, Tool)],
    depth: Depth,
) -> Vec<(OperationSettings, Tool)> {
    let d = depth.get();
    let mut out = Vec::with_capacity(passes.len() + 1);
    for (index, (s, tool)) in passes.iter().enumerate() {
        let unit = |top_mm: f64, bottom_mm: f64, edge: bool| PassUnit {
            pass: index,
            top_mm,
            bottom_mm,
            edge,
        };
        if s.pass_kind == PassKind::Edge {
            if tool.kind != ToolKind::Ball {
                continue;
            }
            let mut e = s.clone();
            e.depth = depth;
            e.pocket.clearing = Clearing::Rings;
            // invariant: 0 lies within both ranges
            e.pocket.offset = PocketOffset::new(0.0).unwrap_or_else(|| unreachable!());
            e.pocket.leave = LeaveMm::new(0.0).unwrap_or_else(|| unreachable!());
            e.unit = Some(unit((d - tool.radius_mm()).max(0.0), d, true));
            out.push((e, tool.clone()));
            continue;
        }
        let reserve = passes[index + 1..]
            .iter()
            .filter(|(s, t)| s.pass_kind == PassKind::Edge && t.kind == ToolKind::Ball)
            .map(|(_, t)| t.radius_mm())
            .fold(0.0, f64::max);
        let floor = s.pocket.floor_mm(s.depth.get());
        let at = d - reserve;
        match Depth::new(at) {
            Some(upper_depth) if reserve > 0.0 && floor > at + RESERVE_TOLERANCE_MM => {
                let mut upper = s.clone();
                upper.depth = upper_depth;
                upper.unit = Some(unit(0.0, at, false));
                out.push((upper, tool.clone()));
                let mut lower = s.clone();
                let inset = (s.pocket.offset.get() - reserve).max(PocketOffset::MIN);
                lower.pocket.offset = PocketOffset::new(inset).unwrap_or(s.pocket.offset);
                lower.unit = Some(unit(at, floor, false));
                out.push((lower, tool.clone()));
            }
            _ => {
                let mut whole = s.clone();
                whole.unit = Some(unit(0.0, floor, false));
                out.push((whole, tool.clone()));
            }
        }
    }
    out
}

/// One job operation a multi-pass Pocket runs as.
#[derive(Debug, Clone, PartialEq)]
pub struct PassOperation {
    /// Its numbers (with their unit), tool and items.
    pub operation: JobOperation,
    /// Its unit, by index in the units of [`pass_units`].
    pub unit: usize,
    /// The Pocket's item it runs; `None` for every item.
    pub item: Option<usize>,
}

/// The job operations of the multi-pass Pocket `op` whose units are `units`: each item's units
/// in list order before the next item, items in stacking order (criterion 152; the order of the
/// items is a Proposal); with Group by tool (`group`) one job operation per unit with every item,
/// for [`crate::grouped_order`].
#[must_use]
pub fn pass_operations(
    op: &JobOperation,
    units: &[(OperationSettings, Tool)],
    group: bool,
) -> Vec<PassOperation> {
    let of = |unit: usize, items: Vec<Vec<ItemOutline>>, item: Option<usize>| {
        let (settings, tool) = &units[unit];
        PassOperation {
            operation: JobOperation {
                settings: settings.clone(),
                tool: tool.clone(),
                items,
                own_tabs: Vec::new(),
            },
            unit,
            item,
        }
    };
    if group {
        return (0..units.len())
            .map(|u| of(u, op.items.clone(), None))
            .collect();
    }
    op.items
        .iter()
        .enumerate()
        .flat_map(|(i, item)| (0..units.len()).map(move |u| (u, i, item)))
        .map(|(u, i, item)| of(u, vec![item.clone()], Some(i)))
        .collect()
}

/// What an Edge radius pass's ball of `radius` makes of the item of `outlines`: one contour on
/// each ring of the area inset by `radius`, the walls of islands too (criterion 153, CN58).
#[must_use]
pub fn edge_item(outlines: &[ItemOutline], radius: f64) -> ItemLoops {
    if outlines.iter().any(|o| !o.closed) {
        return ItemLoops::OpenPath;
    }
    let clear = inset_rings(outlines, radius);
    let rings: Vec<ToolLoop> = clear
        .iter()
        .map(|points| ToolLoop {
            points: points.clone(),
            outer: curvyo_geometry_core::signed_area_mm2(points) > 0.0,
            closed: true,
            lifts: Vec::new(),
        })
        .collect();
    let links = vec![false; rings.len().saturating_sub(1)];
    ItemLoops::Rings(PocketRings {
        rings,
        links,
        clear,
    })
}

/// The passes 2 to n of a Clear pass that follows an Edge radius pass of radius R on a Pocket
/// `depth` deep and reaches into its round: deeper than `depth` - R and nearer the wall than R
/// (UX N65, Proposal); each with that R. `passes` as for [`pass_units`].
#[must_use]
pub fn into_edge(passes: &[(OperationSettings, Tool)], depth: Depth) -> Vec<(usize, f64)> {
    let d = depth.get();
    let mut out = Vec::new();
    let mut round: Option<f64> = None;
    for (index, (s, tool)) in passes.iter().enumerate() {
        if s.pass_kind == PassKind::Edge {
            if tool.kind == ToolKind::Ball {
                round = Some(round.map_or(tool.radius_mm(), |r| r.max(tool.radius_mm())));
            }
            continue;
        }
        if let Some(r) = round {
            let floor = s.pocket.floor_mm(s.depth.get());
            let wall = s.pocket.leave.get() - s.pocket.offset.get();
            if floor > d - r + RESERVE_TOLERANCE_MM && wall < r - RESERVE_TOLERANCE_MM {
                out.push((index, r));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "pocket_units_tests.rs"]
mod tests;
