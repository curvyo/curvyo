//! What each leaf of a block burns of its stroke (`specs/0166-stroke-burn` criteria 4, 5, 9, 9b,
//! 10; `adrs.md` B4, B5, B8): its Burns by the nearest rule, its stroke loops in page mm, the
//! Cut-out areas they select, and the two warn facts.

use std::collections::BTreeMap;

use curvyo_document_core::{
    Affine, ItemRecord, ManufacturingSnapshot, NodeId, ObjectSnapshot, OperationSnapshot,
};
use curvyo_laser_core::job::{BlockInput, BlockSource, LeafGeometry, LeafOutline, LeafStroke};
use curvyo_laser_core::operations::{LeafStatus, OperationKind};
use curvyo_laser_core::settings::{Burn, built_in_burn, burn_of, read_own_burn, takes_burn};

use super::super::Session;
use super::super::object_cache::DocumentRead;
use super::super::operations::index::{IndexedLeaf, LeafSource};
use super::super::stroke_areas::{StrokeLoops, profiled_stroke};
use super::input::select_id;

/// The smallest piece a cut may leave without a warn, mm (`specs/0139` L10, Frage 468 A).
const MIN_PIECE_MM: f64 = 1.0;

/// Where the leaves of a page are read and mapped onto it.
pub(super) struct LeafObjects<'a> {
    pub(super) read: &'a DocumentRead,
    pub(super) manufacturing: &'a ManufacturingSnapshot,
    /// The page's own map, then each placement's.
    pub(super) maps: &'a [Affine],
}

/// The warn facts the leaves of the page's blocks leave (criteria 9, 9b), each item once, and
/// the Cut-out items whose own value is damaged (they run nothing, criterion 20).
#[derive(Debug, Default)]
pub(super) struct BurnFacts {
    pub(super) no_stroke: Vec<NodeId>,
    pub(super) small_pieces: Vec<NodeId>,
    pub(super) damaged_items: Vec<NodeId>,
}

/// What one block needs to resolve its leaves' Burns.
pub(super) struct BlockBurns {
    kind: OperationKind,
    operation: Option<Burn>,
    /// The items' own values by membership key text, as stored.
    own: BTreeMap<String, serde_json::Value>,
}

impl BurnFacts {
    /// Adds the facts of one more block, each item once.
    pub(super) fn add(&mut self, more: Self) {
        for id in more.no_stroke {
            push_once(&mut self.no_stroke, Some(id));
        }
        for id in more.small_pieces {
            push_once(&mut self.small_pieces, Some(id));
        }
    }
}

impl BlockBurns {
    /// The Burns of `block` (operation `op`); `None` for a kind that does not take it, a test
    /// grid's row or damaged options: every leaf burns its path.
    pub(super) fn of(
        session: &Session,
        op: &OperationSnapshot,
        block: &BlockInput,
    ) -> Option<Self> {
        let kind = block.kind.known().filter(|&k| takes_burn(k))?;
        if op.grid || op.grid_part.is_some() {
            return None;
        }
        let BlockSource::Operation {
            options: Ok(options),
            ..
        } = &block.source
        else {
            return None;
        };
        Some(Self {
            kind,
            operation: options.burn,
            own: session
                .document
                .operation_records(op.id, ItemRecord::Burn)
                .unwrap_or_default(),
        })
    }
}

/// The object a leaf's stroke is read from and its map onto the page; `None` for a placed
/// page's frame, a generated object's parts and a member that is not drawn (no stroke).
fn leaf_object<'a>(
    objects: &LeafObjects<'a>,
    leaf: &IndexedLeaf,
) -> Option<(&'a ObjectSnapshot, Affine)> {
    let own = *objects.maps.first()?;
    let placement_map = |placement: NodeId| {
        let at = objects
            .manufacturing
            .placements
            .iter()
            .position(|p| p.id == placement)?;
        objects.maps.get(at + 1).copied()
    };
    let read = objects.read;
    match leaf.source {
        LeafSource::Own(at) => Some((read.leaves.get(at)?, own)),
        LeafSource::CloneMember { clone, member } => {
            Some((read.leaves.get(clone)?.picture()?.get(member)?, own))
        }
        LeafSource::PlacedMember { index, placement } => {
            Some((read.leaves.get(index)?, placement_map(placement)?))
        }
        LeafSource::PlacedCloneMember {
            clone,
            member,
            placement,
        } => Some((
            read.leaves.get(clone)?.picture()?.get(member)?,
            placement_map(placement)?,
        )),
        LeafSource::GeneratedParts { .. } | LeafSource::NotDrawn | LeafSource::PlacedFrame(_) => {
            None
        }
    }
}

/// `loops` mapped by `map` into page mm.
fn mapped(loops: &StrokeLoops, map: Affine) -> std::sync::Arc<[LeafOutline]> {
    loops
        .iter()
        .map(|ring| LeafOutline {
            anchors: ring
                .iter()
                .map(|a| {
                    (
                        map.apply_point(a.point),
                        map.apply_vector(a.handle_in),
                        map.apply_vector(a.handle_out),
                    )
                })
                .collect(),
            closed: true,
        })
        .collect()
}

/// Whether some outer loop of `loops` (positive area) has a box whose longer side is under 1 mm
/// on the page (criterion 9b).
fn has_small_piece(loops: &StrokeLoops, map: Affine) -> bool {
    loops.iter().any(|ring| {
        let area: f64 = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(a, b)| a.point.x * b.point.y - b.point.x * a.point.y)
            .sum();
        if area <= 0.0 {
            return false;
        }
        let points: Vec<_> = ring.iter().map(|a| map.apply_point(a.point)).collect();
        let span = |f: fn(&curvyo_document_core::Point) -> f64| {
            let (lo, hi) = points
                .iter()
                .map(f)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                });
            hi - lo
        };
        span(|p| p.x).max(span(|p| p.y)) < MIN_PIECE_MM
    })
}

/// Resolves the Burns of the leaves of one block as it is built.
pub(super) struct LeafBurns<'a> {
    objects: Option<LeafObjects<'a>>,
    block: Option<BlockBurns>,
    pub(super) facts: BurnFacts,
}

impl<'a> LeafBurns<'a> {
    /// The page objects these burns read, for the clip area of a Cut-out item's leaf.
    pub(super) const fn objects(&self) -> Option<&LeafObjects<'a>> {
        self.objects.as_ref()
    }

    /// Burns for a block of `objects`' page.
    pub(super) fn new(objects: LeafObjects<'a>, block: Option<BlockBurns>) -> Self {
        Self {
            objects: Some(objects),
            block,
            facts: BurnFacts::default(),
        }
    }

    /// No Burns: every leaf burns its path (a block built without leaves).
    pub(super) fn none() -> Self {
        Self {
            objects: None,
            block: None,
            facts: BurnFacts::default(),
        }
    }

    /// Resolves the leaves of `block` from now on.
    pub(super) fn set_block(&mut self, block: Option<BlockBurns>) {
        self.block = block;
    }

    /// What the leaf at `at` burns of its stroke, its warn facts noted.
    pub(super) fn stroke(
        &mut self,
        session: &Session,
        leaves: &[IndexedLeaf],
        statuses: &[LeafStatus],
        at: usize,
    ) -> LeafStroke {
        let (Some(block), Some(objects)) = (&self.block, &self.objects) else {
            return LeafStroke::default();
        };
        let leaf = &leaves[at];
        let found = leaf_object(objects, leaf);
        let own = match &statuses[at] {
            LeafStatus::Assigned { assignment, .. } => {
                let key = curvyo_document_core::member_key_text(&assignment.target);
                match block.own.get(&key).map(read_own_burn) {
                    Some(Ok(burn)) => Some(burn),
                    Some(Err(_)) => {
                        return LeafStroke {
                            damaged: true,
                            ..LeafStroke::default()
                        };
                    }
                    None => None,
                }
            }
            _ => None,
        };
        let profiled = found.is_some_and(|(object, _)| profiled_stroke(object));
        let burn = burn_of(own, block.operation, built_in_burn(block.kind, profiled));
        let loops = if burn.stroke() {
            found.and_then(|(object, map)| Some((session.stroke_loops(object)?, map)))
        } else {
            None
        };
        let id = select_id(leaf);
        match &loops {
            None if burn == Burn::Stroke => push_once(&mut self.facts.no_stroke, id),
            Some((rings, map))
                if matches!(block.kind, OperationKind::Cut | OperationKind::CutOut)
                    && has_small_piece(rings, *map) =>
            {
                push_once(&mut self.facts.small_pieces, id);
            }
            _ => {}
        }
        LeafStroke {
            burn,
            outlines: loops.map(|(rings, map)| mapped(&rings, map)),
            damaged: false,
        }
    }
}

/// Keeps the stroke areas of the page's leaves only (`adrs.md` B9: retained to the page).
pub(super) fn retain_stroke_areas(
    session: &Session,
    read: &DocumentRead,
    manufacturing: &ManufacturingSnapshot,
    maps: &[Affine],
    leaves: &[IndexedLeaf],
) {
    let objects = LeafObjects {
        read,
        manufacturing,
        maps,
    };
    let ids: std::collections::HashSet<NodeId> = leaves
        .iter()
        .filter_map(|leaf| leaf_object(&objects, leaf))
        .map(|(object, _)| object.id())
        .collect();
    session.stroke_areas.borrow_mut().retain(&ids);
    session.cut_out_unions.borrow_mut().retain(&ids);
}

fn push_once(list: &mut Vec<NodeId>, id: Option<NodeId>) {
    if let Some(id) = id
        && !list.contains(&id)
    {
        list.push(id);
    }
}

/// The areas a Cut-out item's leaf of `outlines` adds to the item's union by its `stroke`
/// (`specs/0166` criterion 7): its path's when it burns the path, its stroke's when it burns the
/// stroke (an area each, so Both unions the two).
pub(super) fn cut_out_areas(
    outlines: Vec<LeafOutline>,
    stroke: &LeafStroke,
) -> Vec<Vec<LeafOutline>> {
    let mut out = Vec::new();
    if stroke.burn.path() {
        out.push(outlines);
    }
    if let Some(loops) = stroke.outlines.as_ref().filter(|_| stroke.burn.stroke()) {
        out.push(loops.to_vec());
    }
    out
}

/// The outlines of a leaf `shape` as a Cut-out runs them (an image counts by its frame).
pub(super) fn cut_out_outlines_of(shape: LeafGeometry) -> Vec<LeafOutline> {
    match shape {
        LeafGeometry::Outlines(outlines) | LeafGeometry::Gradient { outlines, .. } => outlines,
        LeafGeometry::Image { frame, .. } => vec![super::leaf_geometry::polygon(&frame, true)],
    }
}

/// One leaf an operation runs, as the Burns rows read it (`specs/0166` UX notes 2.3, 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct BurnLeaf {
    /// The membership key text of its target.
    pub(in crate::session) key: String,
    /// The nodes of its chain, nearest first: a selected one selects the leaf (a group selects
    /// its members).
    pub(in crate::session) nodes: Vec<NodeId>,
    /// Its own value, `Err` when damaged.
    pub(in crate::session) own: Option<Result<Burn, ()>>,
    /// Its built-in default.
    pub(in crate::session) built_in: Burn,
    /// Whether it has a stroke with an outline.
    pub(in crate::session) stroked: bool,
}

impl Session {
    /// The leaves operation `op` of the active laser page runs, with their Burns facts; empty
    /// for a kind that does not take Burns or another page.
    pub(in crate::session) fn burn_leaves(&self, op: NodeId) -> Vec<BurnLeaf> {
        let (Some(active), Some(manufacturing)) =
            (self.active_operations(), self.active_manufacturing())
        else {
            return Vec::new();
        };
        let Some(at_op) = active.operations.iter().position(|o| o.id == op) else {
            return Vec::new();
        };
        let operation = &active.operations[at_op];
        let block = self.empty_block(operation, self.active_defaults());
        let Some(burns) = BlockBurns::of(self, operation, &block) else {
            return Vec::new();
        };
        let list =
            curvyo_laser_core::operations::OperationList::new(&active.operations, active.cuts_last);
        let leaves = self.output_leaves(&manufacturing);
        let statuses = super::input::leaf_statuses(&list, &leaves);
        let read = self.document_read();
        let maps = super::page_leaves::page_maps(self, &manufacturing);
        let objects = LeafObjects {
            read: &read,
            manufacturing: &manufacturing,
            maps: &maps,
        };
        let mut out = Vec::new();
        for (leaf, status) in leaves.iter().zip(&statuses) {
            let LeafStatus::Assigned {
                assignment,
                running,
            } = status
            else {
                continue;
            };
            if !running.contains(&at_op) || select_id(leaf).is_none() {
                continue;
            }
            let nodes = leaf.chain.iter().flatten().copied().collect();
            let found = leaf_object(&objects, leaf);
            let key = curvyo_document_core::member_key_text(&assignment.target);
            out.push(BurnLeaf {
                own: burns
                    .own
                    .get(&key)
                    .map(|value| read_own_burn(value).map_err(|_| ())),
                key,
                nodes,
                built_in: built_in_burn(
                    burns.kind,
                    found.is_some_and(|(object, _)| profiled_stroke(object)),
                ),
                stroked: found.is_some_and(|(object, _)| self.stroke_loops(object).is_some()),
            });
        }
        out
    }
}
