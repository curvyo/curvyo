//! The group the Select tool works in, and what the tools see and draw there (`specs/0023-groups`).
//!
//! The context is a stack of entered groups, view state like the selection: not saved and not
//! undone. It is read lazily, so a group a peer deleted or an undo removed falls back to the
//! nearest group that still exists (criterion 20). Everything the tools work on
//! ([`Session::objects`]) is the leaves inside the context; the whole document is only drawn
//! ([`Session::render_objects`]), with the outside dimmed. The Group and Ungroup commands are in
//! `grouping.rs`.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

use curvyo_document_core::{NodeId, ObjectSnapshot};
use curvyo_render_core::dim_outside;
use curvyo_ui_core::{Units, context_announcement};

use super::object_cache::DocumentRead;
use super::{Session, Tool};

/// The objects and units of one context at one document read.
#[derive(Debug, Clone)]
struct Held {
    /// The whole document's objects this entry was made from (compared by identity).
    all: Arc<[ObjectSnapshot]>,
    /// What the canvas draws of the whole document (`specs/0050-layers-and-objects-panel`
    /// criteria 24 and 27).
    drawn: Arc<[ObjectSnapshot]>,
    context: Option<NodeId>,
    objects: Arc<[ObjectSnapshot]>,
    /// The objects of the context a press, a marquee or a lasso may hit: without the hidden and
    /// locked ones (criteria 19 and 20).
    pickable: Arc<[ObjectSnapshot]>,
    units: Arc<Units>,
    /// The whole document with the outside of the context dimmed, made when first drawn.
    dimmed: Option<Arc<[ObjectSnapshot]>>,
}

/// The cache of [`Held`]: valid while the document read and the context are the ones it was
/// made for, so a frame and the events between two frames build it once.
#[derive(Debug, Default)]
pub(super) struct ContextCache {
    held: RefCell<Option<Held>>,
}

impl Session {
    /// The read of the document with every node's effective flags, read once per
    /// document version. A Select or Node-tool drag keeps its first read for its whole life
    /// (`specs/0031` criterion 17).
    pub(super) fn document_read(&self) -> Arc<DocumentRead> {
        let drag = (self.tool == Tool::Select && self.select.drag_in_flight())
            || (self.tool == Tool::Node && self.node.drag_in_flight());
        self.object_cache.read(&self.document, drag, &self.fonts)
    }

    /// Runs `write`, which commits only to manufacturings (process registers, operations) or the
    /// root's edit marker, keeping the read of the document it ran on: such a write changes no
    /// node, so the next read would be the same (`specs/0161-cnc-output` criterion 70).
    pub(super) fn keeping_read<R>(&mut self, write: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.document.version();
        let result = write(self);
        self.object_cache
            .keep_across(&before, self.document.version());
        result
    }

    /// The objects of the context a press may hit: [`Session::objects`] without the hidden and
    /// locked ones (`specs/0050-layers-and-objects-panel` criteria 19 and 20), a Spiro by its
    /// curve or, without solution, by its control polygon.
    pub(super) fn pickable_objects(&self) -> Arc<[ObjectSnapshot]> {
        let pickable = self.held_context().pickable;
        if pickable.iter().any(|object| {
            object
                .drawn_path()
                .is_some_and(|path| path.curve_kind == curvyo_document_core::CurveKind::Spiro)
        }) {
            self.spiro_pick_objects(&pickable).into()
        } else {
            pickable
        }
    }

    /// Each Spiro path among the stored pickable objects by id, as its control nodes: the Node
    /// tool and the Pen edit these, not the curve [`Session::pickable_objects`] hits.
    pub(super) fn spiro_controls(
        &self,
    ) -> std::collections::HashMap<NodeId, curvyo_document_core::PathSnapshot> {
        self.held_context()
            .pickable
            .iter()
            .filter_map(|object| match object {
                ObjectSnapshot::Path(path)
                    if path.curve_kind == curvyo_document_core::CurveKind::Spiro =>
                {
                    Some((path.id, path.clone()))
                }
                _ => None,
            })
            .collect()
    }

    /// The whole cached read of the document: the objects with the direct clones of each and an
    /// index by id (`specs/0049-linked-clone`).
    pub(super) fn object_read(&self) -> Arc<curvyo_document_core::ObjectRead> {
        let drag = (self.tool == Tool::Select && self.select.drag_in_flight())
            || (self.tool == Tool::Node && self.node.drag_in_flight());
        Arc::clone(
            &self
                .object_cache
                .read(&self.document, drag, &self.fonts)
                .clones,
        )
    }

    /// The objects the tools work on: the leaves inside the entered group, or every leaf at the
    /// root. Everything outside the entered group is inert (criterion 15).
    pub(super) fn objects(&self) -> Arc<[ObjectSnapshot]> {
        self.held_context().objects
    }

    /// The effectively visible leaves of the whole page, locked ones included: what a Segment
    /// erase is cut against (`specs/0158-pen-display` slice 3 criterion 26).
    pub(super) fn drawn_objects(&self) -> Arc<[ObjectSnapshot]> {
        self.held_context().drawn
    }

    /// The grouping of the leaves under the context.
    pub(super) fn units(&self) -> Arc<Units> {
        self.held_context().units
    }

    /// The objects to draw: the effectively visible leaves of the document with their opacity,
    /// with everything outside the entered group dimmed on top (criterion 15 and
    /// `specs/0050-layers-and-objects-panel` criterion 27).
    pub(super) fn render_objects(&self) -> Arc<[ObjectSnapshot]> {
        let held = self.held_context();
        if let Some(previewed) = self.previewed_drawn() {
            let inside: HashSet<NodeId> = held.objects.iter().map(ObjectSnapshot::id).collect();
            return match held.context {
                None => previewed,
                Some(_) => dim_outside(&previewed, &|id| inside.contains(&id)).into(),
            };
        }
        if held.context.is_none() {
            return held.drawn;
        }
        if let Some(dimmed) = held.dimmed {
            return dimmed;
        }
        let inside: HashSet<NodeId> = held.objects.iter().map(ObjectSnapshot::id).collect();
        let dimmed: Arc<[ObjectSnapshot]> =
            dim_outside(&held.drawn, &|id| inside.contains(&id)).into();
        if let Some(entry) = self.context_cache.held.borrow_mut().as_mut() {
            entry.dimmed = Some(Arc::clone(&dimmed));
        }
        dimmed
    }

    fn held_context(&self) -> Held {
        let read = self.document_read();
        let all = Arc::clone(&read.leaves);
        let context = self.context_group();
        if let Some(held) = self.context_cache.held.borrow().as_ref()
            && Arc::ptr_eq(&held.all, &all)
            && held.context == context
        {
            return held.clone();
        }
        let units = Arc::new(
            Units::build(&self.document, context)
                .with_inert(Arc::clone(&read.inert))
                .with_clips(self.clip_mask(&read, context)),
        );
        let objects = match context {
            // Placed pages are objects of the root, under the drawing (`specs/0100` criterion 17).
            None => {
                let frames = self.document.placed_page_objects();
                if frames.is_empty() {
                    Arc::clone(&all)
                } else {
                    frames.into_iter().chain(all.iter().cloned()).collect()
                }
            }
            Some(group) => {
                let leaves: HashSet<NodeId> = self.document.leaves_of(group).into_iter().collect();
                all.iter()
                    .filter(|object| leaves.contains(&object.id()))
                    .cloned()
                    .collect()
            }
        };
        // A CNC page's stock is picked on its outline only, as a guide is, and last, under every
        // item (`specs/5mrn-cnc-stock-on-canvas` criterion 4, UX S5); it is drawn as its board,
        // not by its own style (criterion 2).
        let stocks = self.stock_nodes();
        let pickable: Arc<[ObjectSnapshot]> = if read.guides.is_empty() {
            units.pickable(&objects).into_owned().into()
        } else {
            // A guide has no drawn fill, so its line is its only hit area
            // (`specs/0046-document-shapes` criterion 7).
            units
                .pickable(&objects)
                .iter()
                .map(|object| {
                    let mut picked = object.clone();
                    if read.guides.contains(&object.id()) {
                        picked.style_mut().fill.enabled = false;
                    }
                    picked
                })
                .collect()
        };
        // A page's sketch is fixed: no press, marquee or lasso takes it (ADR 0043 §2).
        let pickable: Arc<[ObjectSnapshot]> = if pickable.iter().any(|o| {
            matches!(o, ObjectSnapshot::Sketch(_)) && self.document.is_fixed_sketch(o.id())
        }) {
            pickable
                .iter()
                .filter(|o| {
                    !(matches!(o, ObjectSnapshot::Sketch(_))
                        && self.document.is_fixed_sketch(o.id()))
                })
                .cloned()
                .collect()
        } else {
            pickable
        };
        let (pickable, drawn): (Arc<[ObjectSnapshot]>, Arc<[ObjectSnapshot]>) = if stocks.is_empty()
        {
            (pickable, Arc::clone(&read.drawn))
        } else {
            let (stock, rest): (Vec<ObjectSnapshot>, Vec<ObjectSnapshot>) = pickable
                .iter()
                .cloned()
                .partition(|o| stocks.contains(&o.id()));
            let pickable = stock
                .into_iter()
                .map(|mut o| {
                    o.style_mut().fill.enabled = false;
                    o
                })
                .chain(rest)
                .collect();
            let drawn = read
                .drawn
                .iter()
                .filter(|o| !stocks.contains(&o.id()))
                .cloned()
                .collect();
            (pickable, drawn)
        };
        let held = Held {
            all,
            drawn,
            context,
            objects,
            pickable,
            units,
            dimmed: None,
        };
        *self.context_cache.held.borrow_mut() = Some(held.clone());
        held
    }

    /// The group the Select tool works in: the innermost entered group that still exists, `None`
    /// at the document root (criterion 20).
    pub(super) fn context_group(&self) -> Option<NodeId> {
        // A group that became hidden or locked is left too
        // (`specs/0050-layers-and-objects-panel` criterion 14). Nothing is read at the root.
        self.context.iter().rev().copied().find(|&group| {
            self.document.is_group(group) && !self.document_read().inert.contains(&group)
        })
    }

    /// The entered groups from the outermost to the innermost, as the document holds them now.
    pub(super) fn context_chain(&self) -> Vec<NodeId> {
        let Some(group) = self.context_group() else {
            return Vec::new();
        };
        let mut chain = self.document.ancestor_groups(group);
        chain.reverse();
        chain.push(group);
        chain
    }

    /// How many groups deep the Select tool is: 0 at the document root. The host shows the
    /// indicator "Open groups" with one crumb per level (criterion 16).
    #[must_use]
    pub fn context_depth(&self) -> usize {
        self.context_chain().len()
    }

    /// Brings the session in line with the context before an event is dispatched: a group that is
    /// gone is left (the context falls back to the nearest one that exists and a screen reader is
    /// told) and new objects go into the entered group. Reads nothing from the document at the
    /// root, so a drawing tool pays nothing for groups.
    pub(super) fn sync_context(&mut self) {
        self.sync_sketch();
        let live = self.context_group();
        if self.context.last().copied() != live {
            let chain = self.context_chain();
            let announce = !self.context.is_empty();
            self.context = chain;
            if announce {
                self.context_announcement = Some(context_announcement(self.context.len(), false));
            }
        }
        // A selected object that became hidden or locked leaves the selection, and the
        // selection decides the active layer (`specs/0050-layers-and-objects-panel` criteria 14
        // and 35).
        self.drop_inert_selection();
        self.follow_selection_with_active_layer();
        self.document.set_draw_parent(self.draw_parent(live));
        // A drawing tool's first object in a document with no layer makes the Initial Layer
        // (`specs/0050-layers-and-objects-panel` criterion 35, customer feedback 2026-10-14).
        self.document.set_draw_into_initial_layer(matches!(
            self.tool,
            Tool::Pen | Tool::Rectangle | Tool::Ellipse | Tool::PolygonStar
        ));
    }

    /// Tells the Select tool which leaves belong together in the current context. Called before
    /// every Select-tool event that selects, toggles, copies or opens by object.
    pub(super) fn sync_select_units(&mut self) {
        self.sync_context();
        let units = self.units();
        self.select.set_units(units);
        self.select.set_pickable(Some(self.pickable_objects()));
        // A CNC page's stock is picked on its outline only, selected or not (criterion 4).
        self.select
            .set_outline_only(self.stock_nodes().into_iter().collect());
        // The key object is only meaningful while its unit is selected
        // (`specs/0061-align-and-distribute/` UX notes).
        self.drop_detached_key_object();
    }

    /// Makes `chain` the entered groups and starts from an empty selection and no hover.
    fn set_context(&mut self, chain: Vec<NodeId>, entered: bool) {
        self.context = chain;
        self.document
            .set_draw_parent(self.draw_parent(self.context.last().copied()));
        self.selection.clear();
        self.select.forget_press();
        self.hovered_object = None;
        self.command_refusal = None;
        self.node.cancel_drag();
        self.node.clear_selection();
        let units = self.units();
        self.select.set_units(units);
        self.select.set_pickable(Some(self.pickable_objects()));
        self.context_announcement = Some(context_announcement(self.context.len(), entered));
    }

    /// Enters `group` (a double-click on it, or Enter with it selected): it becomes the context,
    /// and `leaf`, the leaf under the pointer, selects the object of the new context that holds
    /// it; without `leaf` nothing is selected (criterion 15).
    pub(super) fn enter_group(&mut self, group: NodeId, leaf: Option<NodeId>) -> bool {
        if !self.document.is_group(group) {
            return false;
        }
        let mut chain = self.document.ancestor_groups(group);
        chain.reverse();
        chain.push(group);
        self.set_context(chain, true);
        if let Some(leaf) = leaf {
            let members = self.units().leaves_with(&leaf).to_vec();
            self.selection.set(&members);
        }
        true
    }

    /// Enter with exactly one group selected: enters it with nothing selected (criterion 15).
    /// Returns whether it did.
    pub(super) fn enter_selected_group(&mut self) -> bool {
        let units = self.units();
        let selected = units.selected(self.selection.ids());
        match selected.as_slice() {
            [unit] if unit.is_group => self.enter_group(unit.id, None),
            _ => false,
        }
    }

    /// Leaves the innermost entered group (Escape with nothing selected, a double-click on empty
    /// canvas): the context moves up one level. With `select_left` the group just left becomes
    /// the selection (Escape, criterion 17). Returns whether there was a group to leave.
    pub(super) fn leave_group(&mut self, select_left: bool) -> bool {
        let Some(left) = self.context_group() else {
            return false;
        };
        let mut chain = self.context_chain();
        chain.pop();
        self.set_context(chain, false);
        if select_left {
            let members = self.units().leaves_of_unit(left);
            self.selection.set(&members);
        }
        true
    }

    /// A crumb of the indicator: makes the context the first `level` entered groups (0 is the
    /// document root, which leaves every level at once). Returns whether the context changed.
    pub fn leave_to_level(&mut self, level: usize) -> bool {
        let mut chain = self.context_chain();
        if level >= chain.len() {
            return false;
        }
        chain.truncate(level);
        self.set_context(chain, false);
        true
    }

    /// What a screen reader should hear about the context, once (entering and leaving a group,
    /// and a context that fell back).
    pub fn take_context_announcement(&mut self) -> String {
        // The fallback after an undo, a redo or an open, not only before the next event.
        self.sync_context();
        self.context_announcement.take().unwrap_or_default()
    }
}
