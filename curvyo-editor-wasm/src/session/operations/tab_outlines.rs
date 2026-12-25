//! The outlines whose tabs have handles (`specs/0139` criteria 2, 4, 5; adrs L12; `0161`
//! criterion 51, `adrs.md` CN19): one family-neutral outline of a selected item with the tabs it
//! shows and its family's width rules, read from the laser page's job here or from the CNC page's
//! items (`cnc/tabs.rs`).

use std::collections::HashMap;

use curvyo_cnc_core::TabWidth;
use curvyo_document_core::{NodeId, Point};
use curvyo_laser_core::job::{BlockSource, PointUm, cut_out_outlines, cut_outlines};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{CutLength, PathOptions, cuts_through};
use curvyo_laser_core::tabs::{
    LeafPath, LeafTabs, MIN_PIECE_UM, Measured, OutlineEntry, TabSpan, automatic, outline_ref,
};

use super::super::Session;

/// Handles show only on at most this many selected outlines (C5).
pub(in crate::session) const MAX_OUTLINES: usize = 50;

/// A tab width of either family: the laser's `CutLength` (0.1 to 20 mm) or the mill's
/// [`TabWidth`] (1 to 50 mm), each stored through its own codec.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::session) enum FamilyWidth {
    /// A laser page's.
    Laser(CutLength),
    /// A CNC page's.
    Mill(TabWidth),
}

impl FamilyWidth {
    /// In mm.
    pub(in crate::session) fn mm(self) -> f64 {
        match self {
            Self::Laser(w) => w.mm(),
            Self::Mill(w) => w.get(),
        }
    }

    /// In µm of arc, as the spans measure it.
    pub(super) fn um(self) -> f64 {
        self.mm() * 1000.0
    }

    /// The stored width, for the register's writer.
    pub(super) fn stored(self) -> f64 {
        match self {
            Self::Laser(w) => curvyo_laser_core::tabs::tab_width_mm(w),
            Self::Mill(w) => w.get(),
        }
    }

    /// `mm` typed as a width of the same family.
    ///
    /// # Errors
    /// The family's range text.
    pub(super) fn typed(self, mm: f64) -> Result<Self, &'static str> {
        match self {
            Self::Laser(_) => CutLength::typed_tab(mm).map(Self::Laser),
            Self::Mill(_) => TabWidth::new(mm)
                .map(Self::Mill)
                .ok_or("Width is 1 to 50 mm."),
        }
    }

    /// The reader of a stored width of the same family.
    pub(super) fn reader(self) -> fn(f64) -> Option<Self> {
        match self {
            Self::Laser(_) => |mm| curvyo_laser_core::tabs::tab_width_of_mm(mm).map(Self::Laser),
            Self::Mill(_) => |mm| TabWidth::new(mm).map(Self::Mill),
        }
    }
}

/// What only a laser outline has: its path options and where the job enters it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct LaserPart {
    /// The operation's path options.
    pub path: PathOptions,
    /// The outline's set start (closed) or fixed direction (open); `None` for Automatic.
    pub entry: Option<OutlineEntry>,
    /// Where the job enters a closed outline, as an arc (the Automatic marker, C7).
    pub entered: Option<f64>,
}

/// One outline of a selected item in the operation whose tabs it shows.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct TabOutline {
    /// The operation.
    pub op: NodeId,
    /// The membership key text of the item's target.
    pub key: String,
    /// The outline reference in the item's record.
    pub reference: String,
    /// The outline in page µm.
    pub measured: Measured,
    /// Its tabs in centre order.
    pub spans: Vec<TabSpan>,
    /// The own width of each tab, `None` for the operation's.
    pub widths: Vec<Option<FamilyWidth>>,
    /// Whether the item has own tabs in the operation.
    pub own: bool,
    /// The operation's tab width.
    pub width: FamilyWidth,
    /// The shortest piece left between two tabs on the outline, in µm: 1 mm on the laser, twice
    /// the tool's diameter on the mill (its lifts are Width + D long, CN19).
    pub min_piece: f64,
    /// The page origin in document mm (page µm + origin = document).
    pub origin: Point,
    /// A laser outline's path part; `None` on a CNC page.
    pub laser: Option<LaserPart>,
}

impl TabOutline {
    pub(super) fn to_document(&self, arc: f64) -> Point {
        let (x, y) = self.measured.point_at(arc);
        Point::new(x / 1000.0 + self.origin.x, y / 1000.0 + self.origin.y)
    }

    pub(super) fn to_page_um(&self, point: Point) -> (f64, f64) {
        (
            (point.x - self.origin.x) * 1000.0,
            (point.y - self.origin.y) * 1000.0,
        )
    }

    /// The set start or fixed direction of a laser outline.
    pub(super) fn entry(&self) -> Option<OutlineEntry> {
        self.laser.as_ref().and_then(|l| l.entry)
    }

    /// Where the laser's job enters it.
    pub(super) fn entered(&self) -> Option<f64> {
        self.laser.as_ref().and_then(|l| l.entered)
    }
}

impl Session {
    /// The placed line of every Cut and Cut-out of the page's job (`specs/0139` criterion 2).
    pub(super) fn placed_lines(&self) -> HashMap<NodeId, String> {
        let Some((job, _)) = self.settled_job() else {
            return HashMap::new();
        };
        job.input
            .blocks
            .iter()
            .zip(&job.built.plans)
            .filter_map(|(block, plan)| {
                let curvyo_laser_core::job::BlockSource::Operation {
                    options: Ok(options),
                    ..
                } = &block.source
                else {
                    return None;
                };
                let text = curvyo_laser_core::tabs::placed_text(
                    options.cut.tab_count,
                    &plan.as_ref()?.placed,
                )?;
                Some((block.id, text))
            })
            .collect()
    }

    /// The outlines of the selected items with their tabs, in the operation `only` or each in its
    /// first operation with tabs (C2), at most [`MAX_OUTLINES`]: on a CNC page its Profiles',
    /// else the laser page's Cuts and Cut-outs.
    pub(in crate::session) fn tab_outlines(&self, only: Option<NodeId>) -> Vec<TabOutline> {
        if self.selection.ids().is_empty() {
            return Vec::new();
        }
        if let Some(page) = self.active_cnc() {
            return self.cnc_tab_outlines(&page, only);
        }
        self.laser_tab_outlines(only)
    }

    /// The laser page's outlines of the selected items, each in the operation `only` or its first
    /// Cut or Cut-out of the run order.
    pub(super) fn laser_tab_outlines(&self, only: Option<NodeId>) -> Vec<TabOutline> {
        let selected = self.selection.ids();
        // Only Cut and Cut-out blocks have cut keys: no job is built for a page without them.
        if selected.is_empty()
            || !self
                .active_operations()
                .is_some_and(|active| active.any_cuts_through())
        {
            return Vec::new();
        }
        // The job the views read (stale while a big raster edit is worked, `0029` 37 d).
        let Some((job, _)) = self.settled_job() else {
            return Vec::new();
        };
        let Some(origin) = self
            .active_manufacturing()
            .and_then(|m| m.page.clone().map(|page| page.origin))
        else {
            return Vec::new();
        };
        let is_selected = |node: NodeId| {
            selected.contains(&node)
                || self
                    .document
                    .node_chain(node)
                    .iter()
                    .any(|id| selected.contains(id))
        };
        let mut out = Vec::new();
        let mut taken: Vec<NodeId> = Vec::new();
        for key in &job.cut_keys {
            if only.is_some_and(|op| op != key.op)
                || taken.contains(&key.node)
                || !is_selected(key.node)
            {
                continue;
            }
            let Some(found) = key_outlines(&job, key, origin) else {
                continue;
            };
            if only.is_none() {
                taken.push(key.node);
            }
            out.extend(found);
            if out.len() >= MAX_OUTLINES {
                out.truncate(MAX_OUTLINES);
                return out;
            }
        }
        out
    }
}

/// The flattened outlines of one cut leaf (or Cut-out item) of a job, with their outline index.
type Rings = Vec<(u32, Option<(Vec<PointUm>, bool)>)>;

/// The outlines of the leaf (or Cut-out item) `key` names in `job` with their tabs; `None` when
/// its block is no Cut or Cut-out, or its record is damaged (it runs nothing).
fn key_outlines(
    job: &super::super::output::PageJob,
    key: &super::super::output::CutKey,
    origin: Point,
) -> Option<Vec<TabOutline>> {
    let (at, block) = job
        .input
        .blocks
        .iter()
        .enumerate()
        .find(|(_, b)| b.id == key.op)?;
    let BlockSource::Operation {
        options: Ok(options),
        margin,
        ..
    } = &block.source
    else {
        return None;
    };
    let kind = block.kind.known().filter(|&k| cuts_through(k))?;
    let (rings, tabs, path): (Rings, &LeafTabs, &LeafPath) = if kind == OperationKind::CutOut {
        let item = block.cut_out.get(key.at)?;
        let margin = curvyo_document_core::Length::from_mm(margin.as_mm());
        let rings = cut_out_outlines(&item.leaves, margin)
            .into_iter()
            .enumerate()
            .map(|(i, r)| (u32::try_from(i).unwrap_or(u32::MAX), r.map(|p| (p, true))))
            .collect();
        (rings, &item.cut, &item.path)
    } else {
        let leaf = block.leaves.get(key.at)?;
        (cut_outlines(leaf), &leaf.cut, &leaf.path)
    };
    if matches!(tabs, LeafTabs::Damaged) || path.damaged {
        return None;
    }
    let plan = job.built.plans.get(at).and_then(Option::as_ref);
    let settings = options.cut;
    let mut out = Vec::new();
    for (outline, ring) in rings {
        let Some((points, closed)) = ring else {
            continue;
        };
        let measured = Measured::new(points, closed);
        let (spans, widths) = laser_spans(&measured, tabs, outline, plan, key.node, settings);
        let reference = if kind == OperationKind::CutOut {
            outline.to_string()
        } else {
            outline_ref(&key.below, outline)
        };
        let entry = path
            .entry(outline)
            .filter(|e| matches!(e, OutlineEntry::Start(_)) == measured.closed());
        let entered = plan
            .and_then(|plan| {
                plan.starts
                    .iter()
                    .find(|s| s.node == key.node && s.outline == outline)
            })
            .filter(|_| measured.closed())
            .map(|s| {
                let at = s.at;
                measured.nearest((um(at.x), um(at.y))).0
            });
        out.push(TabOutline {
            op: key.op,
            key: key.key.clone(),
            reference,
            measured,
            spans,
            widths,
            own: !matches!(tabs, LeafTabs::Operation),
            width: FamilyWidth::Laser(settings.tab_width),
            min_piece: MIN_PIECE_UM,
            origin,
            laser: Some(LaserPart {
                path: options.path,
                entry,
                entered,
            }),
        });
    }
    Some(out)
}

/// The tabs a laser outline `outline` of a leaf of `node` shows and the own width of each: its
/// own tabs, else the automatic ones where the job's `plan` placed any (Skip inner shapes).
fn laser_spans(
    measured: &Measured,
    tabs: &LeafTabs,
    outline: u32,
    plan: Option<&std::sync::Arc<curvyo_laser_core::job::Plan>>,
    node: NodeId,
    settings: curvyo_laser_core::settings::CutSettings,
) -> (Vec<TabSpan>, Vec<Option<FamilyWidth>>) {
    if let Some(own) = tabs.own(outline) {
        let spans = curvyo_laser_core::tabs::own_spans(measured, own, settings.tab_width);
        (
            spans,
            own.iter()
                .map(|t| t.width.map(FamilyWidth::Laser))
                .collect(),
        )
    } else {
        // Skip inner shapes: the job's marks say whether this outline got any.
        let placed = plan.is_some_and(|plan| {
            plan.marks
                .iter()
                .any(|m| m.node == node && m.outline == outline && !m.gaps.is_empty())
        });
        let spans = if placed || !settings.tab_skip_inner {
            automatic(
                measured.length(),
                settings.tab_count,
                settings.tab_width,
                measured.closed(),
            )
        } else {
            Vec::new()
        };
        let widths = vec![None; spans.len()];
        (spans, widths)
    }
}

fn um(value: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let v = value as f64;
    v
}
