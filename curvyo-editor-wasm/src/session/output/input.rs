//! The job input of the active laser page (`specs/0029` criteria 3, 11, 13, 20, 33; ADR 0064 §1):
//! the running fixture jobs as one block per kind, then the operations in run order, each with
//! the leaves the nearest rule runs in it, in page mm.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::{Affine, AssetHash, NodeId, OperationSnapshot};
use curvyo_laser_core::job::{
    BlockInput, BlockSource, CutOutItem, GateFacts, JobInput, LeafGeometry, LeafInput, LeafOutline,
    MachineInput, Ring, read_output_settings,
};
use curvyo_laser_core::operations::{
    KindRead, Leaf, LeafStatus, OperationKind, OperationList, leaf_status,
};
use curvyo_laser_core::settings::{OperationOptions, read_options, read_settings};
use curvyo_laser_core::{DefaultNumbers, GENERIC_LASER_ID};

use super::super::Session;
use super::super::manufacturing::ActiveCopy;
use super::super::operations::index::IndexedLeaf;
use super::leaf_burn::{
    BlockBurns, BurnFacts, LeafBurns, LeafObjects, cut_out_areas, cut_out_outlines_of,
};
use super::leaf_geometry::polygon;
use super::page_leaves::{geometry_of, page_clip_area, page_maps};

/// The job input of one laser page and the facts of its gate.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PageInput {
    /// The laser page.
    pub manufacturing: NodeId,
    /// The input.
    pub input: JobInput,
    /// The gate's facts beside the job.
    pub facts: GateFacts,
    /// Where each cut leaf's tabs are stored (`specs/0139`).
    pub cut_keys: Vec<super::cut_keys::CutKey>,
}

/// The page-mm geometry of each indexed leaf, for the leaf list it was built from.
#[derive(Debug, Default)]
pub(super) struct GeometryCache(std::cell::RefCell<Option<GeometryEntry>>);

#[derive(Debug)]
struct GeometryEntry {
    leaves: Arc<[IndexedLeaf]>,
    maps: Vec<Affine>,
    geometry: Arc<[Option<LeafGeometry>]>,
}

/// The id a check line selects for a leaf: the first node of its chain (a clone member selects
/// its clone, a placed page's member its source object).
pub(in crate::session) fn select_id(leaf: &IndexedLeaf) -> Option<NodeId> {
    leaf.chain
        .first()
        .and_then(|key| key.first().map(|id| id.node()))
}

impl Session {
    /// The page-mm geometry of each of `leaves`, from the cache while the leaves and maps hold.
    pub(in crate::session) fn leaf_geometries(
        &self,
        manufacturing: &curvyo_document_core::ManufacturingSnapshot,
        leaves: &Arc<[IndexedLeaf]>,
    ) -> Arc<[Option<LeafGeometry>]> {
        let maps = page_maps(self, manufacturing);
        let cache = &self.output.geometry.0;
        if let Some(entry) = cache.borrow().as_ref()
            && Arc::ptr_eq(&entry.leaves, leaves)
            && entry.maps == maps
        {
            return Arc::clone(&entry.geometry);
        }
        let read = self.document_read();
        let geometry: Arc<[Option<LeafGeometry>]> = leaves
            .iter()
            .map(|leaf| geometry_of(self, &read, manufacturing, &maps, leaf))
            .collect();
        *cache.borrow_mut() = Some(GeometryEntry {
            leaves: Arc::clone(leaves),
            maps,
            geometry: Arc::clone(&geometry),
        });
        geometry
    }

    /// The working image of `asset` the job decoded already, so the canvas draws that copy.
    pub(in crate::session) fn job_decoded_image(
        &self,
        asset: &AssetHash,
    ) -> Option<Arc<curvyo_image_core::WorkingImage>> {
        self.output.pixels.held(asset)
    }

    /// The working image of `asset` for the job (`pixels.rs`): the canvas's when decoded, else
    /// decoded once; `None` when its bytes cannot be read.
    pub(in crate::session) fn job_pixels(
        &self,
        asset: &AssetHash,
    ) -> Option<Arc<curvyo_image_core::WorkingImage>> {
        self.output
            .pixels
            .working(&self.document, asset, || self.decoded_working_image(asset))
    }

    /// The job input of the active laser page, `None` on another page or with its extension off.
    pub(super) fn page_input(&self) -> Option<PageInput> {
        let active = self.active_operations()?;
        let manufacturing = self.active_manufacturing()?;
        let copy = self.active_copy()?;
        let page = manufacturing.page.as_ref()?;
        let settings = read_output_settings(&manufacturing);
        let list = OperationList::new(&active.operations, active.cuts_last);
        let leaves = self.output_leaves(&manufacturing);
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let grid_parts: HashSet<NodeId> = self
            .grid_looks(&active.operations)
            .parts
            .into_keys()
            .collect();
        let statuses = leaf_statuses(&list, &leaves);
        let maps = page_maps(self, &manufacturing);
        let mut blocks = super::fixture_blocks::fixture_blocks(
            &self.running_fixture_runs(),
            maps.first().copied(),
        );
        let mut cut_keys = Vec::new();
        let read = self.document_read();
        let mut facts = BurnFacts::default();
        for (row, &at) in list.sequence().iter().enumerate() {
            let op = &active.operations[at];
            if !op.output {
                continue;
            }
            // The ring is the row's digit in the Operations tab (UX P26).
            let ring = Ring::Operation(u32::try_from(row + 1).unwrap_or(u32::MAX));
            let runs_here = |index: usize| {
                let LeafStatus::Assigned { running, .. } = &statuses[index] else {
                    return false;
                };
                running.contains(&at)
                    && (!op.grid
                        || select_id(&leaves[index]).is_some_and(|id| grid_parts.contains(&id)))
            };
            let rows: Vec<usize> = (0..leaves.len()).filter(|&i| runs_here(i)).collect();
            let objects = LeafObjects {
                read: &read,
                manufacturing: &manufacturing,
                maps: &maps,
            };
            let mut burns = LeafBurns::new(objects, None);
            let mut block = self.operation_block(
                op,
                copy.read.copy.values.defaults,
                rows.iter().copied(),
                (&leaves, &geometry, &statuses),
                &mut burns,
            );
            block.ring = ring;
            // The rows that gave a leaf, in the order `operation_block` pushed them.
            let used: Vec<usize> = rows
                .into_iter()
                .filter(|&at| select_id(&leaves[at]).is_some() && geometry[at].is_some())
                .collect();
            let cut = super::cut_keys::CutRows {
                leaves: &leaves,
                statuses: &statuses,
                used: &used,
            };
            self.cut_tabs_into(op, &mut block, &cut, &mut cut_keys);
            for item in &mut block.cut_out {
                item.path.damaged |= burns.facts.damaged_items.contains(&item.item);
            }
            facts.add(burns.facts);
            blocks.push(block);
        }
        self.retain_job_pixels(&blocks);
        super::leaf_burn::retain_stroke_areas(self, &read, &manufacturing, &maps, &leaves);
        Some(PageInput {
            manufacturing: manufacturing.id,
            input: JobInput {
                name: page.name.clone(),
                machine: machine_input(&copy),
                start: settings.start,
                start_damaged: settings.start_damaged,
                user_origin: settings.user_origin,
                anchor: settings.anchor,
                start_point: self.start_point_of(&settings),
                fixture_material: settings.fixture_material,
                reference_marks: settings.reference_marks,
                blocks,
            },
            facts: {
                let mut gate =
                    super::gate_facts::gate_facts(&active.operations, &list, &leaves, &statuses);
                gate.no_stroke = facts.no_stroke;
                gate.small_stroke_pieces = facts.small_pieces;
                gate
            },
            cut_keys,
        })
    }

    /// Keeps the working images the leaves of `blocks` name; unreadable ones stay held too, so
    /// they are not hashed and decoded again.
    fn retain_job_pixels(&self, blocks: &[BlockInput]) {
        let assets: HashSet<&AssetHash> = blocks
            .iter()
            .flat_map(|block| &block.leaves)
            .filter_map(|leaf| match &leaf.geometry {
                LeafGeometry::Image { asset, .. } => Some(asset),
                _ => None,
            })
            .collect();
        self.output.pixels.retain(&assets);
    }

    /// Operation `op`'s block with no leaves yet: its kind, settings (an absent register read
    /// from `defaults`, the active copy's pair, `specs/0150` criterion 15; the caller reads it
    /// once for all operations, since a page read per operation is quadratic), options and grid, ringed with the
    /// digit 0 (the caller sets the row's digit). An unknown kind's placeholder settings are
    /// never read: its block is damaged.
    pub(super) fn empty_block(
        &self,
        op: &OperationSnapshot,
        defaults: DefaultNumbers,
    ) -> BlockInput {
        let kind = KindRead::of(op.kind.as_deref());
        let (settings, options) = kind.known().map_or_else(
            || {
                (
                    read_settings(None, OperationKind::Cut, defaults),
                    Ok(OperationOptions::default()),
                )
            },
            |known| {
                (
                    read_settings(op.settings.as_ref(), known, defaults),
                    read_options(op.options.as_ref(), known),
                )
            },
        );
        BlockInput {
            id: op.id,
            ring: Ring::Operation(0),
            name: op.name.clone(),
            kind,
            source: BlockSource::Operation {
                settings,
                options,
                margin: op.margin,
                grid: op
                    .grid_part
                    .as_ref()
                    .and_then(|_| self.document.test_grid_of_derived_row(op.id)),
            },
            leaves: Vec::new(),
            cut_out: Vec::new(),
        }
    }

    /// The geometry a leaf of `node` burns with in a block that is not a Cut-out: in an Image
    /// block a picture with its pixels and held adjust (ADR 0077 §3, §4: the stored AI results
    /// are held for the job; one that cannot be read skips the picture as unreadable), in any
    /// other block its vector geometry.
    fn block_geometry(&self, node: NodeId, shape: LeafGeometry, rasters: bool) -> LeafGeometry {
        match shape {
            LeafGeometry::Image {
                frame,
                asset,
                mut adjust,
                ..
            } if rasters => {
                if let Some((held, strength)) = self.held_adjust_strength()
                    && held == node
                {
                    adjust.strength = strength;
                }
                let cache = self.adjust_pictures();
                let pixels = self
                    .job_pixels(&asset)
                    .filter(|_| self.hold_stored_results(&cache, &adjust));
                if let Some(pixels) = &pixels {
                    adjust.stale_results = cache.stale_results(&asset, pixels, &adjust);
                }
                LeafGeometry::Image {
                    pixels,
                    frame,
                    asset,
                    adjust,
                }
            }
            other if rasters => other,
            other => vector_geometry(other),
        }
    }

    /// The clip area of `leaf` on the page `burns` reads, `None` when it is not clipped or the
    /// block is built without the page's objects.
    fn leaf_clip_area(
        &self,
        burns: &LeafBurns<'_>,
        leaf: &IndexedLeaf,
    ) -> Option<Arc<curvyo_geometry_core::ClipArea>> {
        let objects = burns.objects()?;
        page_clip_area(
            self,
            objects.read,
            objects.manufacturing,
            objects.maps,
            leaf,
        )
    }

    /// A clipped leaf adds only its visible region to its Cut-out item (`specs/0067` criterion
    /// 18): `areas` cut by the leaf's clip area, the empty ones dropped.
    fn clip_cut_out_areas(
        &self,
        burns: &LeafBurns<'_>,
        leaf: &IndexedLeaf,
        areas: &mut Vec<Vec<LeafOutline>>,
    ) {
        let Some(area) = self.leaf_clip_area(burns, leaf) else {
            return;
        };
        for outlines in areas.iter_mut() {
            *outlines = curvyo_laser_core::job::clip_outlines(outlines, &area);
        }
        areas.retain(|outlines| !outlines.is_empty());
    }

    /// The block of operation `op` holding the leaves at `rows`, ringed with the digit 0 (the
    /// caller sets the row's digit).
    pub(super) fn operation_block(
        &self,
        op: &OperationSnapshot,
        defaults: DefaultNumbers,
        rows: impl Iterator<Item = usize>,
        (leaves, geometry, statuses): (&[IndexedLeaf], &[Option<LeafGeometry>], &[LeafStatus]),
        burns: &mut LeafBurns<'_>,
    ) -> BlockInput {
        let mut block = self.empty_block(op, defaults);
        burns.set_block(BlockBurns::of(self, op, &block));
        let kind = block.kind;
        let cut_out = kind.known() == Some(OperationKind::CutOut);
        // Only an Image operation reads pixels, so a page of pictures in no Image operation
        // decodes nothing for the job (`specs/0123` criterion 37 g); every other kind sees an
        // image as its frame rectangle and a gradient shape as its outlines (ADR 0069 §13).
        let rasters = kind.known() == Some(OperationKind::Image);
        let mut items: HashMap<NodeId, usize> = HashMap::new();
        for at in rows {
            let (Some(node), Some(shape)) = (select_id(&leaves[at]), geometry[at].clone()) else {
                continue;
            };
            let stacking = u32::try_from(at).unwrap_or(u32::MAX);
            let stroke = burns.stroke(self, leaves, statuses, at);
            if !cut_out {
                block.leaves.push(LeafInput {
                    node,
                    stacking,
                    geometry: self.block_geometry(node, shape, rasters),
                    cut: curvyo_laser_core::tabs::LeafTabs::default(),
                    path: curvyo_laser_core::tabs::LeafPath::default(),
                    stroke,
                    // A clipped leaf carries the area its clip groups leave (ADR 0109 §7).
                    clip: self.leaf_clip_area(burns, &leaves[at]),
                });
                continue;
            }
            let LeafStatus::Assigned { assignment, .. } = &statuses[at] else {
                continue;
            };
            let item = assignment.target.first().copied().unwrap_or(node);
            if stroke.damaged {
                burns.facts.damaged_items.push(item);
            }
            let mut areas = cut_out_areas(cut_out_outlines_of(shape), &stroke);
            self.clip_cut_out_areas(burns, &leaves[at], &mut areas);
            add_cut_out(&mut block.cut_out, &mut items, (item, stacking), areas);
        }
        block
    }
}

/// `geometry` as every kind but Image runs it (Frage 271 A): an image as the one closed ring of
/// its frame, a gradient-filled leaf as its outlines.
fn vector_geometry(geometry: LeafGeometry) -> LeafGeometry {
    match geometry {
        LeafGeometry::Image { frame, .. } => LeafGeometry::Outlines(vec![polygon(&frame, true)]),
        LeafGeometry::Gradient { outlines, .. } => LeafGeometry::Outlines(outlines),
        outlines @ LeafGeometry::Outlines(_) => outlines,
    }
}

/// The status of each of `leaves` under `list`.
pub(super) fn leaf_statuses(list: &OperationList, leaves: &[IndexedLeaf]) -> Vec<LeafStatus> {
    leaves
        .iter()
        .map(|leaf| {
            leaf_status(
                list,
                &Leaf {
                    chain: &leaf.chain,
                    hidden: leaf.hidden,
                    shape: leaf.shape,
                },
            )
        })
        .collect()
}

/// Adds a leaf's `areas` (by its Burns, `leaf_burn.rs`) to the Cut-out item `item` (its place in
/// `out` kept in `items`).
fn add_cut_out(
    out: &mut Vec<CutOutItem>,
    items: &mut HashMap<NodeId, usize>,
    (item, stacking): (NodeId, u32),
    areas: Vec<Vec<LeafOutline>>,
) {
    if let Some(&i) = items.get(&item) {
        out[i].leaves.extend(areas);
    } else {
        items.insert(item, out.len());
        out.push(CutOutItem {
            item,
            stacking,
            leaves: areas,
            cut: curvyo_laser_core::tabs::LeafTabs::default(),
            path: curvyo_laser_core::tabs::LeafPath::default(),
        });
    }
}

/// The machine of a laser page's job from its profile copy.
fn machine_input(copy: &ActiveCopy) -> MachineInput {
    let profile = &copy.read.copy;
    MachineInput {
        profile_id: profile
            .id
            .clone()
            .unwrap_or_else(|| GENERIC_LASER_ID.to_owned()),
        // The job runs with the active head's feed limit (`specs/qg91-machine-heads` adrs H3).
        values: profile.effective(),
        bed: copy.page,
        damaged: copy.read.output_format_damaged,
    }
}
