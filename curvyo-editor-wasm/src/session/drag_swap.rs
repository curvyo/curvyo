//! What a Select-tool drag draws (customer 2026-10-27, `specs/0009-unified-object-editing` note
//! of that date): the objects the drag moves are drawn as themselves where a release would put
//! them, and the outlines of the committed ones stay behind as the ghost.

use std::collections::HashMap;

use curvyo_document_core::{Affine, NodeId, ObjectSnapshot, ViewTransform};
use curvyo_render_core::DrawList;
use curvyo_ui_core::LiveEdit;

use super::Session;

/// The objects one frame of a drag replaces in the artwork.
#[derive(Default)]
pub(super) struct DragSwap {
    /// The objects as a release would leave them, each with the id of the committed object it
    /// replaces (in a copy: of the original it is copied from).
    moved: Vec<ObjectSnapshot>,
    /// Whether the moved objects are copies: they then go right above their originals, which
    /// stay drawn as themselves and need no ghost.
    copy: bool,
    /// The tiling instances among the moved objects: they follow their source in their own
    /// cells and leave no ghost (`specs/0069-tiling` criterion 29, ux-notes 2026-11-02).
    unghosted: std::collections::HashSet<NodeId>,
}

/// How a Select drag moves the dot pictures the Operations look caches for the committed page
/// (`specs/7v46` ADR item 6): per picture node, `moved placement ∘ committed placement⁻¹` in
/// document mm. Empty without a drag and for every export, which never read it.
#[derive(Debug, Default, Clone)]
pub(in crate::session) struct PictureDrag {
    /// The map of each moved image or picture clone.
    pub(in crate::session) deltas: HashMap<NodeId, Affine>,
    /// Whether the drag copies: the originals' dots stay and moved copies are added.
    pub(in crate::session) copy: bool,
}

/// What places `object` on the page: an image's placement, a picture clone's composed matrix.
fn placement_of(object: &ObjectSnapshot) -> Option<Affine> {
    match object {
        ObjectSnapshot::Image(image) => Some(image.placement),
        ObjectSnapshot::Clone(clone) if clone.is_picture() => Some(clone.chain.composed),
        _ => None,
    }
}

impl DragSwap {
    /// The map of the dot pictures this frame's moved images and picture clones, against
    /// `committed` (the objects as the document holds them).
    pub(super) fn picture_drag(&self, committed: &[ObjectSnapshot]) -> PictureDrag {
        let mut drag = PictureDrag {
            copy: self.copy,
            ..PictureDrag::default()
        };
        let before: HashMap<NodeId, Affine> = self
            .moved
            .iter()
            .filter(|moved| placement_of(moved).is_some())
            .filter_map(|moved| {
                let was = committed.iter().find(|o| o.id() == moved.id())?;
                Some((moved.id(), placement_of(was)?))
            })
            .collect();
        for moved in &self.moved {
            let (Some(now), Some(was)) = (placement_of(moved), before.get(&moved.id())) else {
                continue;
            };
            if let Some(back) = was.inverse() {
                drag.deltas.insert(moved.id(), now.compose(back));
            }
        }
        drag
    }

    /// Whether the frame has nothing in flight.
    pub(super) fn is_empty(&self) -> bool {
        self.moved.is_empty()
    }

    /// `objects` (the artwork, in tree order) with the moved objects in place of the committed
    /// ones, or in a copy right above them, as `duplicate_objects` places a copy.
    pub(super) fn apply_to(&self, objects: &mut Vec<ObjectSnapshot>) {
        let moved: HashMap<NodeId, &ObjectSnapshot> = self
            .moved
            .iter()
            .map(|object| (object.id(), object))
            .collect();
        if self.copy {
            let mut with_copies = Vec::with_capacity(objects.len() + moved.len());
            for object in objects.drain(..) {
                let copy = moved.get(&object.id()).copied().cloned();
                with_copies.push(object);
                with_copies.extend(copy);
            }
            *objects = with_copies;
        } else {
            for slot in objects.iter_mut() {
                if let Some(new) = moved.get(&slot.id()) {
                    *slot = (*new).clone();
                }
            }
        }
    }

    /// Adds the tiling instances a Node drag edits: drawn as themselves, without a ghost.
    pub(super) fn add_tiling_instances(&mut self, instances: Vec<ObjectSnapshot>) {
        self.unghosted
            .extend(instances.iter().map(ObjectSnapshot::id));
        self.moved.extend(instances);
    }

    /// The ghost: the outlines of the committed objects the drag moves, from `committed` (the
    /// document read). A copy leaves no ghost.
    pub(super) fn ghost(&self, committed: &[ObjectSnapshot], view: ViewTransform) -> DrawList {
        self.ghost_objects(committed)
            .map(|old| curvyo_render_core::build_drag_ghost(&old, view))
            .unwrap_or_default()
    }

    /// The committed objects the ghost outlines, from `committed` (the document read); `None`
    /// for a copy, which leaves no ghost, and without a drag.
    fn ghost_objects(&self, committed: &[ObjectSnapshot]) -> Option<Vec<ObjectSnapshot>> {
        if self.copy || self.moved.is_empty() {
            return None;
        }
        let moved: std::collections::HashSet<NodeId> = self
            .moved
            .iter()
            .map(ObjectSnapshot::id)
            .filter(|id| !self.unghosted.contains(id))
            .collect();
        Some(
            committed
                .iter()
                .filter(|object| moved.contains(&object.id()))
                .cloned()
                .collect(),
        )
    }
}

/// The ghost of the last drag frame: the objects it outlines, the view's scale and the list.
pub(super) type GhostMemo = Option<(Vec<ObjectSnapshot>, u64, DrawList)>;

impl Session {
    /// The ghost of `swap` over `committed`, a clip group's leaves by their visible part
    /// (`specs/0067-clipping` criterion 9). The outlines read the committed objects and the
    /// view's scale alone, so the list of the frame before is drawn again while a drag goes on.
    pub(super) fn drag_ghost_list(
        &self,
        swap: &DragSwap,
        committed: &[ObjectSnapshot],
        view: ViewTransform,
    ) -> DrawList {
        let mut memo = self.drag_ghost.borrow_mut();
        let Some(old) = swap.ghost_objects(committed) else {
            *memo = None;
            return DrawList::default();
        };
        let old = self.ghost_shown(old);
        let scale = view.scale().to_bits();
        if let Some((held, held_scale, list)) = memo.as_ref()
            && *held_scale == scale
            && *held == old
        {
            return list.clone();
        }
        self.ghost_builds.set(self.ghost_builds.get() + 1);
        let list = curvyo_render_core::build_drag_ghost(&old, view);
        *memo = Some((old, scale, list.clone()));
        list
    }

    /// This frame's [`DragSwap`]: the Select tool's live edit (`live`) with the clones and the
    /// texts on path that follow it (`0049` criterion 11, `0080` criterion 24), or a text on path
    /// dragged along its carrier.
    pub(super) fn drag_swap_in(
        &self,
        objects: &[ObjectSnapshot],
        live: Option<&LiveEdit>,
    ) -> DragSwap {
        let mut swap = DragSwap::default();
        // A Linked clone drop leaves the originals where they started; its ghost travels
        // (`specs/0100` criterion 2).
        let live = live.filter(|_| {
            !matches!(
                self.clone_drop_mode(),
                super::DropMode::Clone | super::DropMode::Nothing
            )
        });
        if let Some(live) = live {
            swap.copy = live.copy;
            swap.moved.extend(live.objects.iter().cloned());
            // A copy moves nothing that follows the originals.
            if !live.copy {
                let followers = self.clone_previews_in(objects, &live.objects, true);
                let held = self.own_placement_clones();
                swap.unghosted = followers
                    .iter()
                    .map(ObjectSnapshot::id)
                    .filter(|id| {
                        matches!(
                            held.get(id),
                            Some(curvyo_document_core::Hold::Translation { .. })
                        )
                    })
                    .collect();
                swap.moved.extend(followers);
                swap.moved
                    .extend(self.text_path_followers(objects, &live.objects));
            }
        }
        if let Some(text) = self.text_path_live() {
            swap.moved.push(ObjectSnapshot::Text(Box::new(text)));
        }
        swap
    }

    /// This frame's [`DragSwap`] with the tiling instances a Node drag edits (`paths`, the
    /// Node tool's live paths) drawn as themselves (`0069` criterion 29), the blue layer of the
    /// other clones behind a Node drag and whether a live edit is in the frame
    /// ([`Session::clone_layers`]).
    pub(super) fn frame_swap(
        &self,
        view: ViewTransform,
        objects: &[ObjectSnapshot],
        live: Option<&LiveEdit>,
        paths: &[curvyo_document_core::PathSnapshot],
    ) -> (DragSwap, DrawList, bool) {
        let mut swap = self.drag_swap_in(objects, live);
        let (blue, previewing, tiled) = self.clone_layers(view, objects, paths, live.is_some());
        swap.add_tiling_instances(tiled);
        (swap, blue, previewing)
    }
}
