//! The node tool's state machine (acceptance criteria 7-14).
//!
//! Selection ([`NodeSelection`]) persists across calls; a drag's
//! in-flight geometry is ephemeral (ADR 0009 §2) and collapses into one
//! [`curvyo_document_core::Document::move_anchors`] or
//! `set_handle` commit on release.

use curvyo_document_core::{
    AnchorKind, Document, HandleSlot, NodeId, PathSnapshot, Point, Tolerance, Vec2,
    resolve_handle_pair,
};
use curvyo_geometry_core::{nearest_point_on_segment, subdivide_at_parameter};

mod axis_drag;
mod join;

pub use axis_drag::LiveNodeMove;
pub use join::JoinBlock;

use axis_drag::{DragLock, NO_DISPLACEMENT_MM};

use crate::axis_lock::Axis;
use crate::hit_test::{Hit, hit_test};
use crate::segment_bend::{BendResolution, SegmentBend};
use crate::{AnchorIdMinter, Modifiers, NodeLasso, NodeMarquee, NodeSelection, SelectionCombine};

/// The three hit-test tolerances the node tool needs — 8px node, 16px
/// handle, 4px segment per `docs/design-system.md` (the handle radius
/// doubled from the node's own 2026-10-05, alongside the handle glyph's
/// doubled visual size — matching the customer's "hard to hit" report:
/// a visual-only size change would look right but still feel exactly as
/// hard to hit), converted to document millimetres by the caller before
/// any of these methods are called (ADR 0002 §3: every geometric
/// comparison takes an explicit `Tolerance`; this crate never reads a
/// screen pixel itself).
#[derive(Debug, Clone, Copy)]
pub struct HitTolerances {
    /// Bounds node hits.
    pub point: Tolerance,
    /// Bounds handle hits — wider than `point`, see this type's own doc
    /// comment.
    pub handle: Tolerance,
    /// Bounds segment hits.
    pub segment: Tolerance,
    /// The drag threshold (3 px): a press on a segment starts a bend only once the pointer has
    /// moved farther than this from the press (`0031` criterion 3).
    pub drag_threshold: Tolerance,
}

/// Which of the node-tool's contextual-toolbar actions apply right now
/// (`specification.md`'s UX notes: "Buttons disable (not hide) when
/// nothing selected/applicable"). Computed fresh from the current
/// selection by [`NodeTool::toolbar_state`], never stored.
///
/// Independent `bool`s rather than an enum: these map 1:1 to the toolbar
/// buttons `specification.md` names, each disabled on its own condition
/// (e.g. make-line and make-curve are each other's negation *given* a
/// segment is selected, but become simultaneously `false` together when
/// it isn't) — collapsing them into one flags enum would just re-derive
/// the same booleans at every call site.
///
/// `can_convert_to_smooth` is renamed `can_convert_to_symmetric`, and
/// `can_convert_to_asymmetric`/`can_join`/`can_split` are new
/// (`specs/0006-path-merge-split-and-node-types/adrs.md`; acceptance
/// criteria 1, 2, 8, 12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct NodeToolbarState {
    /// Insert: a segment is selected (splits it at its midpoint — the
    /// toolbar button has no pointer position to hit-test against,
    /// unlike acceptance criterion 12's double-click).
    pub can_insert: bool,
    /// Delete: at least one node is selected.
    pub can_delete: bool,
    /// Make corner: at least one node is selected. Stays enabled
    /// regardless of the selected node(s)' current kind — a multi-
    /// selection can mix kinds, and converting a node to the kind it
    /// already has is a no-op (acceptance criterion 16), not a state to
    /// guard against.
    pub can_convert_to_corner: bool,
    /// Make symmetric: see `can_convert_to_corner`. Renamed from
    /// `can_convert_to_smooth` (criterion 1's label-only rename).
    pub can_convert_to_symmetric: bool,
    /// Make asymmetric: see `can_convert_to_corner` (criterion 2).
    pub can_convert_to_asymmetric: bool,
    /// Make line: a segment is selected and it is not already a line
    /// (acceptance criterion 14's explicit disable example).
    pub can_make_line: bool,
    /// Make curve: a segment is selected and it is already a line.
    pub can_make_curve: bool,
    /// The selection holds linked clones only: the bar holds the sentence that a clone has no
    /// nodes (`specs/0049-linked-clone` criterion 26).
    pub clone_only: bool,
    /// The selection holds generated objects only: the bar holds the sentence that they have no
    /// nodes (`specs/0141-parametric-generators` UX notes §8).
    pub generated_only: bool,
    /// Join: the current selection is exactly two endpoint nodes of
    /// open paths (same path or two different objects), not the two
    /// ends of a 2-anchor open path (acceptance criterion 8).
    pub can_join: bool,
    /// Split: the current selection is exactly one node, either an
    /// interior node of an open path or any node of a closed path
    /// (acceptance criterion 12).
    pub can_split: bool,
    /// Why Join is disabled, for its tooltip's reason line (`specs/0053-node-marquee-
    /// selection/` criterion 19); `None` when Join is enabled.
    pub join_block: Option<JoinBlock>,
    /// How many nodes are selected (criterion 23).
    pub selected_nodes: usize,
    /// How many nodes the editing set has (criterion 23).
    pub total_nodes: usize,
    /// Whether a segment, not nodes, is selected (criterion 23: "Segment, 120 nodes").
    pub segment_selected: bool,
}

/// What [`NodeTool::split_selected`] did (`specs/0055-compound-path-node-editing` criterion 6):
/// on a compound path the result stays one object, so the host says what happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeSplitOutcome {
    /// Nothing was split.
    #[default]
    None,
    /// An ordinary path was split or opened (`0006` criteria 13 and 14).
    Path,
    /// An open outline of a compound path became two outlines of it.
    OutlineInTwo,
    /// A closed outline of a compound path was opened.
    OutlineOpened,
}

/// The node tool's state: its persistent [`NodeSelection`] plus whatever
/// drag is currently in flight.
#[derive(Debug, Default)]
pub struct NodeTool {
    selection: NodeSelection,
    drag: Drag,
}

#[derive(Debug, Default)]
enum Drag {
    #[default]
    None,
    /// Dragging one or more selected nodes, possibly across several path
    /// objects at once (acceptance criteria 8, 10;
    /// `specs/0006-path-merge-split-and-node-types/adrs.md`'s architect
    /// review: "Drag stays multi-path... a plain press on any contained
    /// node keeps the selection, whether it spans one path or several").
    Nodes {
        down_at: Point,
        starts: Vec<(NodeId, curvyo_document_core::AnchorId, Point)>,
        /// The anchor under the press, the grid probe (`specs/0090-grid` criterion 11).
        pressed: (NodeId, curvyo_document_core::AnchorId),
        /// The drag threshold and the axis of a Shift lock (`0172` criteria 1, 3).
        lock: DragLock,
    },
    /// Dragging one handle (acceptance criterion 9). `down_at` and
    /// `start_value` (the dragged slot's own value at press time) are
    /// recorded so the commit on release writes `start_value` moved by
    /// the press→release displacement — never the absolute pointer
    /// position (architect review: a press within hit tolerance but off
    /// the handle's exact tip would otherwise relocate it to wherever
    /// the click landed, even with no drag at all). `kind` and *both*
    /// starting handle values are cached too (an anchor's kind and its
    /// handles cannot change while one continuous drag gesture holds it,
    /// so caching them here is exact, not stale) so
    /// [`NodeTool::live_drag`] can call
    /// [`curvyo_document_core::resolve_handle_pair`] — the exact
    /// function [`curvyo_document_core::Document::set_handle`] itself
    /// calls to commit — rather than recomputing the mirror rule
    /// independently.
    Handle {
        path: NodeId,
        anchor: curvyo_document_core::AnchorId,
        slot: HandleSlot,
        down_at: Point,
        start_value: Vec2,
        kind: AnchorKind,
        start_handle_in: Vec2,
        start_handle_out: Vec2,
        /// The drag threshold and the axis of a Shift lock (`0172` criterion 4).
        lock: DragLock,
        /// Where the handle end was at the press (the origin axes pass through it).
        end_at: Point,
    },
    /// Bending a segment: a press on it that has not left the drag threshold is only a click
    /// (`specs/0031-segment-drag-bending`).
    Bend(Box<SegmentBend>),
    /// A press on nothing: a click until it leaves the drag threshold, then a node marquee
    /// (`specs/0053-node-marquee-selection/` criteria 1, 12).
    Marquee(NodeMarquee),
    /// A press on nothing with Alt held at the press: a click until it leaves the drag
    /// threshold, then a lasso (`specs/0175-editing-basics/` criterion 23).
    Lasso(NodeLasso),
}

/// What [`NodeTool::live_drag`] resolves a drag in flight to — mirrors
/// the two shapes [`NodeTool::pointer_up`] can commit (acceptance
/// criteria 8, 9, 10), built by the exact same resolution helpers
/// (`NodeTool::resolve_node_positions`/`resolve_handle_value`, and —
/// for a handle drag — `curvyo_document_core::resolve_handle_pair`
/// itself) so a live preview and the eventual commit can never disagree
/// — the same discipline `curvyo_ui_core::PenTool::pending_anchor` uses
/// for the pen tool's own live preview.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveNodeDrag {
    /// One or more selected nodes, each at its live (not yet committed)
    /// position — acceptance criteria 8, 10, possibly spanning several
    /// path objects at once (`specs/0006-.../adrs.md`'s architect
    /// review). Handles are not listed: they are stored relative to
    /// their own anchor (`specs/0002-path-node-editing/adrs.md` decision
    /// 2), so moving the anchor's `point` alone already keeps them
    /// correct, with no separate value to resolve.
    Nodes {
        /// Each selected node's path, id and live position.
        positions: Vec<(NodeId, curvyo_document_core::AnchorId, Point)>,
    },
    /// One anchor's live (not yet committed) `(handle_in, handle_out)`
    /// pair — acceptance criterion 9. Already fully resolved by
    /// [`curvyo_document_core::resolve_handle_pair`] (mirrored for a
    /// `Smooth` anchor, the other side passed through unchanged for a
    /// `Corner` one): the caller assigns both fields directly, with no
    /// slot/mirror logic of its own to get wrong.
    Handle {
        /// The handle's path.
        path: NodeId,
        /// The handle's own anchor.
        anchor: curvyo_document_core::AnchorId,
        /// The anchor's live `handle_in`.
        handle_in: Vec2,
        /// The anchor's live `handle_out`.
        handle_out: Vec2,
    },
    /// A segment bend (`0031`): the live handles of the two ends of the dragged segment and the
    /// shape of every segment the bend changes, resolved by the same function the release
    /// commits with.
    Bend(BendResolution),
}

/// What [`NodeTool::pointer_down`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerDownOutcome {
    /// Nothing was hit; a click or a node marquee began. The selection is unchanged until the
    /// release (`specs/0053-node-marquee-selection/` criterion 12).
    Missed,
    /// A node (or the start of a multi-node drag) was hit.
    Node,
    /// A handle was hit; a handle drag began.
    Handle,
    /// A segment was hit and is now the selection.
    Segment,
}

/// What [`NodeTool::pointer_up`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerUpOutcome {
    /// No drag was in flight.
    NoOp,
    /// Acceptance criteria 8, 10: one or more nodes were moved, one
    /// commit for the whole drag.
    NodesMoved,
    /// Acceptance criterion 9: one handle was moved.
    HandleMoved,
    /// `0031` criterion 18: a segment was bent, one `bend_segment` commit.
    SegmentBent,
    /// `0053` criterion 5: a node marquee combined its box with the node selection. No commit.
    NodesSelected,
}

impl NodeTool {
    /// A tool with nothing selected and no drag in flight.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The current selection.
    #[must_use]
    pub const fn selection(&self) -> &NodeSelection {
        &self.selection
    }

    /// Replaces the node selection by `pairs`, leaving the segment selection (undo restores the
    /// nodes a step had selected, by anchor id).
    pub fn select_nodes(&mut self, pairs: Vec<(NodeId, curvyo_document_core::AnchorId)>) {
        self.selection.select_nodes(pairs);
    }

    /// Makes `pair` the active node (where Tab goes on from) when it is selected.
    pub fn set_active_node(&mut self, pair: (NodeId, curvyo_document_core::AnchorId)) {
        self.selection.set_active(pair);
    }

    /// Selects exactly this node and makes it the active one (the node Tab walk).
    pub fn select_single_node(&mut self, path: NodeId, anchor: curvyo_document_core::AnchorId) {
        self.selection.select_single_node(path, anchor);
    }

    /// Selects every anchor of `paths` in document order, replacing the selection and dropping
    /// a segment selection (`specs/0053-node-marquee-selection/` criterion 22; the order is
    /// [`crate::editing_set_anchors`]'s). With one path it is `primitive-shapes`' "object to
    /// path" (criterion 17 there): a converted primitive is at once editable with every node
    /// selected.
    pub fn select_all(&mut self, paths: &[PathSnapshot]) {
        let all: Vec<(NodeId, curvyo_document_core::AnchorId)> = crate::editing_set_anchors(paths)
            .map(|(path, anchor)| (path, anchor.id))
            .collect();
        self.selection.apply(SelectionCombine::Replace, &all);
    }

    /// Escape, step 2 of `specs/0010-edit-interaction-polish/` criterion 42: cancels
    /// the node or handle drag in flight, writing nothing, and keeps the
    /// selection (criterion 45: one step per key). Returns whether there was a
    /// drag.
    pub fn cancel_drag(&mut self) -> bool {
        !matches!(std::mem::take(&mut self.drag), Drag::None)
    }

    /// Whether a node or handle drag is in flight.
    #[must_use]
    pub const fn drag_in_flight(&self) -> bool {
        !matches!(self.drag, Drag::None)
    }

    /// Escape, step 3 of criterion 42 for the Node tool (criterion 45): clears
    /// the node and segment selection, leaving the path itself as it is.
    /// Returns whether anything was selected (`specs/0002-path-node-editing`'s
    /// "Escape with nothing selected is a no-op" still holds for this call).
    pub fn clear_selection(&mut self) -> bool {
        let had_selection = !self.selection.is_empty();
        self.selection.clear();
        had_selection
    }

    /// Acceptance criteria 7, 8, 9, 10, 14: the maker pressed the mouse
    /// button down at `point`. Updates selection and/or begins a drag.
    ///
    /// `specs/0006-path-merge-split-and-node-types/specification.md`
    /// acceptance criterion 7: shift-clicking a node on a different path
    /// than the ones already selected adds it (`toggle_node` no longer
    /// restricts this to one path). A *plain* click keeps the current
    /// selection whenever the clicked node is already part of it —
    /// regardless of which path it belongs to — rather than collapsing a
    /// cross-path selection down to just the clicked node
    /// (`specs/0006-.../adrs.md`'s architect review: "Rejected: collapsing
    /// a cross-path selection on a plain press. It breaks AC 10 across
    /// paths"). Only a click on a node that is *not* already selected
    /// replaces the selection with that one node. A press that hits nothing changes no
    /// selection: it starts a click or a node marquee, decided at the release
    /// (`specs/0053-node-marquee-selection/` criteria 1, 12). Alt has no meaning here
    /// (criterion 13).
    pub fn pointer_down(
        &mut self,
        paths: &[PathSnapshot],
        point: Point,
        tolerances: HitTolerances,
        shift: bool,
    ) -> PointerDownOutcome {
        self.pointer_down_with_alt(paths, point, tolerances, shift, false)
    }

    /// [`NodeTool::pointer_down`] with the Alt key as it was at the press: on nothing it arms a
    /// lasso instead of the marquee (`specs/0175-editing-basics/` criterion 23); on a node,
    /// handle or segment it has no effect (criterion 28).
    pub fn pointer_down_with_alt(
        &mut self,
        paths: &[PathSnapshot],
        point: Point,
        tolerances: HitTolerances,
        shift: bool,
        alt: bool,
    ) -> PointerDownOutcome {
        match hit_test(
            paths,
            &self.selection,
            point,
            tolerances.point,
            tolerances.handle,
            tolerances.segment,
        ) {
            Some(Hit::Handle { path, anchor, slot }) => {
                self.begin_handle_drag(paths, path, anchor, slot, point, tolerances.drag_threshold);
                PointerDownOutcome::Handle
            }
            Some(Hit::Node { path, anchor }) => {
                if shift {
                    self.selection.toggle_node(path, anchor);
                } else if !self.selection.contains_node(anchor) {
                    self.selection.select_single_node(path, anchor);
                }
                self.begin_node_drag(paths, point, (path, anchor), tolerances.drag_threshold);
                PointerDownOutcome::Node
            }
            Some(Hit::Segment { path, start, end }) => {
                self.selection.select_segment(path, start, end);
                // The press may turn into a bend once the pointer leaves the drag threshold;
                // until then it is the click it always was (`0031` criteria 1 and 2).
                if let Some(snapshot) = paths.iter().find(|p| p.id == path)
                    && let Some(bend) = SegmentBend::begin(
                        snapshot,
                        start,
                        end,
                        point,
                        tolerances.drag_threshold,
                        tolerances.segment,
                    )
                {
                    self.drag = Drag::Bend(Box::new(bend));
                }
                PointerDownOutcome::Segment
            }
            None => {
                self.drag = if alt {
                    Drag::Lasso(NodeLasso::new(point, tolerances.drag_threshold))
                } else {
                    Drag::Marquee(NodeMarquee::new(point))
                };
                PointerDownOutcome::Missed
            }
        }
    }

    /// Begins a drag of every currently selected node, resolved against
    /// whichever of `paths`' snapshots each one belongs to — the drag can
    /// span several path objects at once, exactly like the resulting
    /// commit (`specs/0006-.../adrs.md`'s architect review: "Drag stays
    /// multi-path, as decided above... a plain press on any contained
    /// node keeps the selection, whether it spans one path or several").
    /// A selected node that no longer resolves (deleted since selection,
    /// `ADR 0009 §2`) is silently excluded from `starts`, not dragged.
    fn begin_node_drag(
        &mut self,
        paths: &[PathSnapshot],
        down_at: Point,
        pressed: (NodeId, curvyo_document_core::AnchorId),
        threshold: Tolerance,
    ) {
        let starts = self
            .selection
            .node_pairs()
            .iter()
            .filter_map(|&(path, anchor_id)| {
                paths
                    .iter()
                    .find(|p| p.id == path)
                    .and_then(|snapshot| snapshot.anchor(anchor_id))
                    .map(|a| (path, anchor_id, a.point))
            })
            .collect();
        self.drag = Drag::Nodes {
            down_at,
            starts,
            pressed,
            lock: DragLock::new(down_at, threshold),
        };
    }

    /// Records the handle's current value (and its anchor's kind, for
    /// [`NodeTool::live_drag`]'s mirror preview) at press time, so the
    /// commit on release can move it *relative to that starting value*
    /// rather than writing wherever the pointer happens to end up (see
    /// [`Drag::Handle`]'s own doc comment for why that distinction
    /// matters). Falls back to [`Vec2::ZERO`]/[`AnchorKind::Corner`] if
    /// `path`/`anchor` cannot be resolved in `paths` — the subsequent
    /// `set_handle` call on release will refuse against the live document
    /// anyway.
    fn begin_handle_drag(
        &mut self,
        paths: &[PathSnapshot],
        path: NodeId,
        anchor: curvyo_document_core::AnchorId,
        slot: HandleSlot,
        down_at: Point,
        threshold: Tolerance,
    ) {
        let found = paths
            .iter()
            .find(|p| p.id == path)
            .and_then(|snapshot| snapshot.anchor(anchor));
        let start_handle_in = found.map_or(Vec2::ZERO, |a| a.handle_in);
        let start_handle_out = found.map_or(Vec2::ZERO, |a| a.handle_out);
        let start_value = match slot {
            HandleSlot::In => start_handle_in,
            HandleSlot::Out => start_handle_out,
        };
        let kind = found.map_or(AnchorKind::Corner, |a| a.kind);
        self.drag = Drag::Handle {
            path,
            anchor,
            slot,
            down_at,
            start_value,
            kind,
            start_handle_in,
            start_handle_out,
            lock: DragLock::new(down_at, threshold),
            end_at: found.map_or(down_at, |a| a.point.translated(start_value)),
        };
    }

    /// Acceptance criteria 8, 10's shared resolution: `starts` (each
    /// selected node's id and position at press time), moved by the
    /// press→release `displacement` (axis-locked or not, `0172` criterion 1).
    /// The one place this formula lives — both [`NodeTool::pointer_up`]
    /// (the commit) and [`NodeTool::live_drag`] (the preview) call it, so
    /// they cannot independently drift apart.
    fn resolve_node_positions(
        starts: &[(NodeId, curvyo_document_core::AnchorId, Point)],
        displacement: Vec2,
    ) -> Vec<(NodeId, curvyo_document_core::AnchorId, Point)> {
        starts
            .iter()
            .map(|&(path, id, p)| (path, id, p.translated(displacement)))
            .collect()
    }

    /// Acceptance criterion 9's shared resolution: `start_value` (the
    /// handle's value at press time), moved by the press→release
    /// `displacement`. The one place this formula lives — both
    /// [`NodeTool::pointer_up`] and [`NodeTool::live_drag`] call it.
    fn resolve_handle_value(start_value: Vec2, displacement: Vec2) -> Vec2 {
        Vec2::new(
            start_value.x + displacement.x,
            start_value.y + displacement.y,
        )
    }

    /// What the node tool's drag in flight (if any) would commit if
    /// released at `cursor` right now — for the renderer's live preview
    /// (acceptance criteria 8, 9, 10's "update live during the drag").
    /// Resolved by the exact same helpers [`NodeTool::pointer_up`] itself
    /// calls (`resolve_node_positions`/`resolve_handle_value`, both
    /// private: this crate's own internal resolution, not part of its
    /// public surface), so the preview and the eventual commit can never
    /// The displacement of the node or handle drag in flight with the raw pointer at `cursor`,
    /// axis-locked when Shift is held past the drag threshold (`0172` criteria 1, 4), with
    /// `snap_offset` added after the lock and its locked component dropped (criterion 5), and
    /// the axis in force. `None` for every other gesture.
    fn drag_displacement(
        &self,
        cursor: Point,
        shift: bool,
        snap_offset: Vec2,
    ) -> Option<(Vec2, Option<Axis>)> {
        match &self.drag {
            Drag::Nodes { lock, .. } | Drag::Handle { lock, .. } => {
                Some(lock.displacement(cursor, shift, snap_offset))
            }
            _ => None,
        }
    }

    /// What the node or handle drag in flight would commit as a displacement: for the origin
    /// axes, the Lock badge and the "Δ x, y mm" readout. `None` when no such drag runs or the
    /// pointer has not left the drag threshold.
    #[must_use]
    pub fn live_node_move(
        &self,
        cursor: Point,
        shift: bool,
        snap_offset: Vec2,
    ) -> Option<LiveNodeMove> {
        let (lock, origin) = match &self.drag {
            Drag::Nodes {
                lock,
                starts,
                pressed,
                ..
            } => (
                lock,
                starts
                    .iter()
                    .find(|&&(path, anchor, _)| (path, anchor) == *pressed)
                    .map_or(lock.down_at(), |&(_, _, start)| start),
            ),
            Drag::Handle { lock, end_at, .. } => (lock, *end_at),
            _ => return None,
        };
        if !lock.armed_at(cursor) {
            return None;
        }
        let (offset, axis) = lock.displacement(cursor, shift, snap_offset);
        Some(LiveNodeMove {
            origin,
            offset,
            axis,
        })
    }

    /// Raw moved anchor or handle positions for geometric snapping; with `shift` the positions
    /// of the axis-locked drag, so a target is measured where the node would be.
    #[must_use]
    pub fn snapping_points(
        &self,
        paths: &[PathSnapshot],
        cursor: Point,
        shift: bool,
    ) -> Vec<(NodeId, curvyo_document_core::AnchorId, Point)> {
        let Some((displacement, _)) = self.drag_displacement(cursor, shift, Vec2::ZERO) else {
            return Vec::new();
        };
        match &self.drag {
            Drag::Nodes { starts, .. } => Self::resolve_node_positions(starts, displacement),
            Drag::Handle {
                path,
                anchor,
                start_value,
                ..
            } => paths
                .iter()
                .find(|p| p.id == *path)
                .and_then(|p| p.anchor(*anchor))
                .map(|a| {
                    vec![(
                        *path,
                        *anchor,
                        a.point
                            .translated(Self::resolve_handle_value(*start_value, displacement)),
                    )]
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Whether the current Spiro controls still match those frozen at the start of a drag.
    #[must_use]
    pub fn spiro_drag_sources_match(&self, paths: &[PathSnapshot]) -> bool {
        match &self.drag {
            Drag::Nodes { starts, .. } => starts.iter().all(|(id, anchor_id, position)| {
                paths
                    .iter()
                    .find(|path| path.id == *id)
                    .is_some_and(|path| {
                        path.curve_kind != curvyo_document_core::CurveKind::Spiro
                            || path
                                .anchor(*anchor_id)
                                .is_some_and(|anchor| anchor.point == *position)
                    })
            }),
            Drag::Handle {
                path: id,
                anchor: anchor_id,
                kind,
                start_handle_in,
                start_handle_out,
                ..
            } => paths
                .iter()
                .find(|path| path.id == *id)
                .is_some_and(|path| {
                    path.curve_kind != curvyo_document_core::CurveKind::Spiro
                        || path.anchor(*anchor_id).is_some_and(|anchor| {
                            anchor.kind == *kind
                                && anchor.handle_in == *start_handle_in
                                && anchor.handle_out == *start_handle_out
                        })
                }),
            _ => true,
        }
    }

    /// The pressed anchor's raw moved position during a node drag, the grid probe
    /// (`specs/0090-grid` criterion 11). `None` for any other gesture, or when the press
    /// deselected that anchor (Shift), so it does not move.
    #[must_use]
    pub fn snapping_pressed_point(&self, cursor: Point, shift: bool) -> Option<Point> {
        let Drag::Nodes {
            starts, pressed, ..
        } = &self.drag
        else {
            return None;
        };
        let (displacement, _) = self.drag_displacement(cursor, shift, Vec2::ZERO)?;
        starts
            .iter()
            .find(|&&(path, anchor, _)| (path, anchor) == *pressed)
            .map(|&(_, _, start)| start.translated(displacement))
    }

    /// Whether an anchor or handle gesture has left its exact press position.
    #[must_use]
    pub fn snapping_moved(&self, cursor: Point) -> bool {
        match &self.drag {
            Drag::Nodes { down_at, .. } | Drag::Handle { down_at, .. } => *down_at != cursor,
            _ => false,
        }
    }

    /// Whether the active gesture moves a handle rather than anchors.
    #[must_use]
    pub const fn snapping_handles_only(&self) -> bool {
        matches!(self.drag, Drag::Handle { .. })
    }

    /// disagree. `None` when no drag is in flight.
    #[must_use]
    pub fn live_drag(&self, cursor: Point, shift: bool) -> Option<LiveNodeDrag> {
        self.live_drag_snapped(cursor, shift, Vec2::ZERO)
    }

    /// [`NodeTool::live_drag`] with the raw pointer and the snapping correction apart: with
    /// Shift past the drag threshold a node or handle drag is limited to one axis first and the
    /// correction is added after, its locked component dropped (`0172` criteria 1, 4, 5). A bend
    /// reads `cursor` moved by the correction, as before.
    #[must_use]
    pub fn live_drag_snapped(
        &self,
        cursor: Point,
        shift: bool,
        snap_offset: Vec2,
    ) -> Option<LiveNodeDrag> {
        match &self.drag {
            Drag::None | Drag::Marquee(_) | Drag::Lasso(_) => None,
            Drag::Bend(bend) => bend
                .resolve(cursor.translated(snap_offset), shift)
                .map(LiveNodeDrag::Bend),
            Drag::Nodes { starts, .. } => {
                let (displacement, _) = self.drag_displacement(cursor, shift, snap_offset)?;
                Some(LiveNodeDrag::Nodes {
                    positions: Self::resolve_node_positions(starts, displacement),
                })
            }
            Drag::Handle {
                path,
                anchor,
                slot,
                start_value,
                kind,
                start_handle_in,
                start_handle_out,
                ..
            } => {
                let (displacement, _) = self.drag_displacement(cursor, shift, snap_offset)?;
                let value = Self::resolve_handle_value(*start_value, displacement);
                // The exact same function `Document::set_handle` itself
                // calls to commit — not a re-derivation of its mirror
                // rule.
                let (handle_in, handle_out) =
                    resolve_handle_pair(*kind, *slot, value, *start_handle_in, *start_handle_out);
                Some(LiveNodeDrag::Handle {
                    path: *path,
                    anchor: *anchor,
                    handle_in,
                    handle_out,
                })
            }
        }
    }

    /// The pointer moved to `point` with `shift` as given: a bend in flight records it (the drag
    /// threshold, once left, stays left; Shift decides the axis lock), and a marquee in flight
    /// arms at `drag_threshold` and refreshes the anchors of `paths` inside its box. A no-op for
    /// every other drag and when none runs.
    pub fn pointer_moved(
        &mut self,
        paths: &[PathSnapshot],
        point: Point,
        shift: bool,
        drag_threshold: Tolerance,
    ) {
        match &mut self.drag {
            Drag::Bend(bend) => bend.pointer_moved(point, shift),
            Drag::Marquee(marquee) => marquee.pointer_moved(paths, point, drag_threshold),
            Drag::Lasso(lasso) => lasso.pointer_moved(paths, point),
            Drag::Nodes { lock, .. } | Drag::Handle { lock, .. } => lock.note(point, shift),
            Drag::None => {}
        }
    }

    /// The node marquee in flight, armed or not (`specs/0053-node-marquee-selection/`
    /// criteria 2, 10).
    #[must_use]
    pub const fn marquee(&self) -> Option<&NodeMarquee> {
        match &self.drag {
            Drag::Marquee(marquee) => Some(marquee),
            _ => None,
        }
    }

    /// The node lasso in flight, armed or not (`specs/0175-editing-basics/` criteria 23, 25).
    #[must_use]
    pub const fn lasso(&self) -> Option<&NodeLasso> {
        match &self.drag {
            Drag::Lasso(lasso) => Some(lasso),
            _ => None,
        }
    }

    /// The maker released the mouse button at `point` with `modifiers` held, ending whatever
    /// drag [`NodeTool::pointer_down`] began. Commits a node, handle or bend drag as exactly
    /// one command. A marquee commits nothing (`specs/0053-node-marquee-selection/`
    /// criterion 17): armed, its box combines with the selection by Shift and Ctrl (criterion
    /// 5; the caller has passed the release point to [`NodeTool::pointer_moved`] first);
    /// not armed, it is a click on nothing that clears the node and segment selection unless
    /// Shift or Ctrl is held (criterion 12). Alt is ignored.
    pub fn pointer_up(
        &mut self,
        document: &Document,
        point: Point,
        modifiers: Modifiers,
    ) -> PointerUpOutcome {
        self.pointer_up_snapped(document, point, Vec2::ZERO, modifiers)
    }

    /// [`NodeTool::pointer_up`] with the raw release point and the snapping correction apart:
    /// with Shift past the drag threshold a node or handle drag commits the axis-locked
    /// displacement plus the correction of the free axis (`0172` criteria 1, 4, 5, 7). A
    /// displacement under 1e-9 mm of a locked drag writes nothing.
    pub fn pointer_up_snapped(
        &mut self,
        document: &Document,
        raw: Point,
        snap_offset: Vec2,
        modifiers: Modifiers,
    ) -> PointerUpOutcome {
        let displacement = self.drag_displacement(raw, modifiers.shift, snap_offset);
        let point = raw.translated(snap_offset);
        match std::mem::take(&mut self.drag) {
            Drag::None => PointerUpOutcome::NoOp,
            Drag::Marquee(marquee) => {
                if marquee.armed() {
                    let combine = SelectionCombine::from_modifiers(modifiers.shift, modifiers.ctrl);
                    self.selection.apply(combine, marquee.inside());
                    return PointerUpOutcome::NodesSelected;
                }
                if !modifiers.shift && !modifiers.ctrl {
                    self.selection.clear();
                }
                PointerUpOutcome::NoOp
            }
            Drag::Lasso(lasso) => {
                if lasso.armed() {
                    let combine = SelectionCombine::from_modifiers(modifiers.shift, modifiers.ctrl);
                    self.selection.apply(combine, lasso.inside());
                    return PointerUpOutcome::NodesSelected;
                }
                if !modifiers.shift && !modifiers.ctrl {
                    self.selection.clear();
                }
                PointerUpOutcome::NoOp
            }
            Drag::Bend(mut bend) => {
                if bend.commit(document, point) {
                    PointerUpOutcome::SegmentBent
                } else {
                    PointerUpOutcome::NoOp
                }
            }
            Drag::Nodes { starts, .. } => {
                let (displacement, axis) = displacement.unwrap_or((Vec2::ZERO, None));
                // A press and release at the exact same point writes
                // nothing (`specs/0002-path-node-editing/adrs.md`'s dated
                // architect-review note): under ADR 0009 §3, `point` is
                // an LWW register, so re-writing the same value is still
                // a *new* operation with a newer clock — it can beat a
                // collaborator's real concurrent move of the same node
                // on merge, and it would put an empty step into slice
                // 5's undo for every selecting click. Exact equality,
                // not a geometric `Tolerance` (CLAUDE.md §5): a pixel-
                // jitter threshold against hand tremor is a separate
                // ux-engineer decision, not part of this rule.
                if displacement == Vec2::ZERO
                    || (axis.is_some() && displacement.length() < NO_DISPLACEMENT_MM)
                {
                    return PointerUpOutcome::NoOp;
                }
                let mut moves = Self::resolve_node_positions(&starts, displacement);
                for (path, _, position) in &mut moves {
                    if let Some(matrix) = document
                        .path(*path)
                        .and_then(|snapshot| snapshot.spiro_transform)
                    {
                        let Some(inverse) = matrix.inverse_representable() else {
                            return PointerUpOutcome::NoOp;
                        };
                        *position = inverse.apply_point(*position);
                    }
                }
                let _ = document.move_anchors(&moves);
                PointerUpOutcome::NodesMoved
            }
            Drag::Handle {
                path,
                anchor,
                slot,
                start_value,
                kind: _,
                start_handle_in: _,
                start_handle_out: _,
                lock: _,
                down_at: _,
                end_at: _,
            } => {
                let (displacement, axis) = displacement.unwrap_or((Vec2::ZERO, None));
                // Same zero-movement rule as the node-drag branch above,
                // and for the same reason.
                if displacement == Vec2::ZERO
                    || (axis.is_some() && displacement.length() < NO_DISPLACEMENT_MM)
                {
                    return PointerUpOutcome::NoOp;
                }
                let mut value = Self::resolve_handle_value(start_value, displacement);
                if let Some(matrix) = document
                    .path(path)
                    .and_then(|snapshot| snapshot.spiro_transform)
                {
                    let Some(inverse) = matrix.inverse_representable() else {
                        return PointerUpOutcome::NoOp;
                    };
                    value = inverse.apply_vector(value);
                }
                let _ = document.set_handle(path, anchor, slot, value);
                PointerUpOutcome::HandleMoved
            }
        }
    }

    /// Acceptance criterion 11: converts every currently selected node to `kind`, on however
    /// many paths, as one commit (`specs/0053-node-marquee-selection/` criterion 20). A no-op
    /// when no node is selected.
    pub fn convert_selected(&self, document: &Document, kind: AnchorKind) {
        let pairs = self.selection.node_pairs();
        if pairs.is_empty() {
            return;
        }
        let _ = document.convert_anchor_kind(pairs, kind);
    }

    /// Acceptance criterion 13: deletes every currently selected node, on however many paths,
    /// as one commit (`specs/0053-node-marquee-selection/` criterion 18), then clears the
    /// selection (the deleted ids can no longer resolve). A no-op when no node is selected.
    pub fn delete_selected(&mut self, document: &Document) {
        let pairs = self.selection.node_pairs();
        if pairs.is_empty() {
            return;
        }
        document.delete_anchors(pairs);
        self.selection.clear();
    }

    /// Acceptance criterion 14: switches the selected segment to a
    /// straight line. A no-op when the selection is not a segment.
    pub fn make_line(&self, document: &Document) {
        if let Some((path, start, end)) = self.selection_segment() {
            let _ = document.set_segment_line(path, start, end);
        }
    }

    /// Acceptance criterion 14: switches the selected segment to a
    /// curve. A no-op when the selection is not a segment.
    pub fn make_curve(&self, document: &Document) {
        if let Some((path, start, end)) = self.selection_segment() {
            let _ = document.set_segment_curve(path, start, end);
        }
    }

    fn selection_segment(
        &self,
    ) -> Option<(
        NodeId,
        curvyo_document_core::AnchorId,
        curvyo_document_core::AnchorId,
    )> {
        let path = self.selection.path()?;
        let (start, end) = self.selection.segment()?;
        Some((path, start, end))
    }

    /// Which contextual-toolbar actions apply right now, computed from
    /// this tool's current selection against `document`'s live state —
    /// the facade (`curvyo-editor-wasm`'s `Session`) just calls this
    /// rather than re-deriving the same booleans itself.
    ///
    /// `paths` is the editing set: it gives the node count and the end-node test of
    /// [`NodeTool::join_check`].
    #[must_use]
    pub fn toolbar_state(&self, document: &Document, paths: &[PathSnapshot]) -> NodeToolbarState {
        let has_nodes = !self.selection.nodes().is_empty();
        let segment_is_line = self
            .selection
            .path()
            .zip(self.selection.segment())
            .and_then(|(path, (start, end))| {
                let snapshot = document.path(path)?;
                let start_anchor = snapshot.anchor(start)?;
                let end_anchor = snapshot.anchor(end)?;
                Some(start_anchor.handle_out == Vec2::ZERO && end_anchor.handle_in == Vec2::ZERO)
            });
        let join_block = self.join_check(document, paths).err();
        // A Spiro or B-spline point is a corner or smooth: it has no handles to make
        // asymmetric (`specs/0110` UX review U10).
        let on_curve = self.selection.node_pairs().iter().any(|(path, _)| {
            document
                .path(*path)
                .is_some_and(|path| !path.curve_kind.is_bezier())
        });
        NodeToolbarState {
            can_insert: segment_is_line.is_some(),
            can_delete: has_nodes,
            can_convert_to_corner: has_nodes,
            can_convert_to_symmetric: has_nodes,
            can_convert_to_asymmetric: has_nodes && !on_curve,
            can_make_line: segment_is_line == Some(false),
            can_make_curve: segment_is_line == Some(true),
            clone_only: false,
            generated_only: false,
            can_join: join_block.is_none(),
            can_split: self.can_split(document),
            join_block,
            selected_nodes: self.selection.node_pairs().len(),
            total_nodes: crate::editing_set_anchors(paths).count(),
            segment_selected: self.selection.segment().is_some(),
        }
    }

    /// Acceptance criteria 12-15: Split. A no-op (no commit, and
    /// `minter` is not advanced) when the current selection is not
    /// exactly one node, or [`Document::split_at_anchor`] itself refuses.
    /// On success, selects exactly one of the two resulting coincident
    /// nodes (`specs/0010-edit-interaction-polish/` criterion 50, superseding
    /// `0006` criterion 15): the new second node, the copy that keeps the
    /// original outgoing handle (the first node of the new path object for
    /// an open path, the new first node of the opened path for a closed
    /// one), which is the one `minter` just minted an id for. A press at the
    /// shared position then hits it ([`hit_test`]'s tie rule) and a drag
    /// moves that node only.
    ///
    /// Returns what the split did, for the notice of a compound path
    /// (`specs/0055-compound-path-node-editing` criterion 6).
    pub fn split_selected(
        &mut self,
        minter: &mut AnchorIdMinter,
        document: &Document,
    ) -> NodeSplitOutcome {
        let [(path, anchor)] = self.selection.node_pairs() else {
            return NodeSplitOutcome::None;
        };
        let (path, anchor) = (*path, *anchor);
        let Some(before) = document.path(path) else {
            return NodeSplitOutcome::None;
        };
        let outline_closed = before.outline_of(anchor).is_some_and(|o| o.closed);
        let new_id = minter.mint();
        let Ok((first, second)) = document.split_at_anchor(path, anchor, new_id) else {
            return NodeSplitOutcome::None;
        };
        let second_node = if second.1 == new_id { second } else { first };
        self.selection
            .select_single_node(second_node.0, second_node.1);
        match (before.is_compound(), outline_closed) {
            (false, _) => NodeSplitOutcome::Path,
            (true, false) => NodeSplitOutcome::OutlineInTwo,
            (true, true) => NodeSplitOutcome::OutlineOpened,
        }
    }

    /// Whether [`NodeTool::split_selected`] would do anything right now
    /// (acceptance criterion 12): the current selection is exactly one
    /// node, and `document.check_split` — the same refusal rule
    /// `Document::split_at_anchor` itself runs — accepts it (see
    /// [`NodeTool::join_check`]'s own doc comment for why this checks the
    /// document-core rule rather than a local copy of it).
    #[must_use]
    pub fn can_split(&self, document: &Document) -> bool {
        let [(path, anchor)] = self.selection.node_pairs() else {
            return false;
        };
        document.check_split(*path, *anchor)
    }

    /// Acceptance criterion 12: double-clicking a point on a segment
    /// (not on an existing node) inserts a new corner node there,
    /// splitting the segment with the path's visible shape unchanged at
    /// the instant of insertion. A no-op (returns `None`) when `point`
    /// does not land on a segment.
    ///
    /// Double-click detection itself is the frontend's job
    /// (`specs/0002-path-node-editing/adrs.md`'s `PenTool` doc comment makes
    /// the same point) — this is a direct action the caller invokes once
    /// it has decided a double-click landed on a segment.
    pub fn insert_at(
        &mut self,
        minter: &mut AnchorIdMinter,
        document: &Document,
        paths: &[PathSnapshot],
        point: Point,
        tolerances: HitTolerances,
    ) -> Option<NodeId> {
        // Hit-test with an empty selection (handles never hittable) and
        // the real node tolerance, so a double-click close enough to an
        // existing node to plausibly mean "that node" is read as a node
        // hit and refused here — never silently read as "the segment
        // underneath it" just because this crate used a laxer tolerance
        // than the one the maker's click was actually judged against.
        let Hit::Segment { path, start, end } = hit_test(
            paths,
            &NodeSelection::new(),
            point,
            tolerances.point,
            tolerances.handle,
            tolerances.segment,
        )?
        else {
            return None;
        };
        let snapshot = paths.iter().find(|p| p.id == path)?;
        if snapshot.curve_kind != curvyo_document_core::CurveKind::Bezier {
            return None;
        }
        let start_anchor = snapshot.anchor(start)?;
        let end_anchor = snapshot.anchor(end)?;

        let (t, _, _) = nearest_point_on_segment(
            start_anchor.point,
            start_anchor.handle_out,
            end_anchor.handle_in,
            end_anchor.point,
            point,
            tolerances.segment,
        );
        let subdivision = subdivide_at_parameter(
            start_anchor.point,
            start_anchor.handle_out,
            end_anchor.handle_in,
            end_anchor.point,
            t,
        );
        let new_anchor = curvyo_document_core::NewAnchor {
            id: minter.mint(),
            point: subdivision.new_point,
            handle_in: subdivision.new_handle_in,
            handle_out: subdivision.new_handle_out,
            kind: AnchorKind::Corner,
        };
        document
            .insert_anchor(
                path,
                start,
                new_anchor,
                subdivision.prev_out,
                subdivision.next_in,
            )
            .ok()?;
        // A prior single click (e.g. the first half of the double-click
        // that landed here) may have selected this same segment as
        // `(start, end)`; that pair is no longer adjacent once the new
        // anchor sits between them, so a selection referencing it would
        // resolve to a stale, visually wrong overlay. Clear it, matching
        // `insert_on_selected_segment`'s and `delete_selected`'s own rule
        // that a structural change invalidates whatever it touches.
        self.selection.clear();
        Some(path)
    }

    /// The contextual toolbar's "Insert node" action
    /// (`specification.md`'s UX notes list it alongside Delete/convert/
    /// make-line/make-curve). Unlike [`NodeTool::insert_at`] this has no
    /// pointer position to hit-test against — the toolbar button only
    /// knows the current selection — so it splits the selected segment at
    /// its midpoint (`t = 0.5`), the same well-defined default Inkscape's
    /// own "insert node" toolbar action uses. A no-op (returns `None`)
    /// when the selection is not a segment.
    pub fn insert_on_selected_segment(
        &mut self,
        minter: &mut AnchorIdMinter,
        document: &Document,
        paths: &[PathSnapshot],
    ) -> Option<NodeId> {
        let (path, start, end) = self.selection_segment()?;
        let snapshot = paths.iter().find(|p| p.id == path)?;
        if snapshot.curve_kind != curvyo_document_core::CurveKind::Bezier {
            return None;
        }
        let start_anchor = snapshot.anchor(start)?;
        let end_anchor = snapshot.anchor(end)?;

        let subdivision = subdivide_at_parameter(
            start_anchor.point,
            start_anchor.handle_out,
            end_anchor.handle_in,
            end_anchor.point,
            0.5,
        );
        let new_anchor = curvyo_document_core::NewAnchor {
            id: minter.mint(),
            point: subdivision.new_point,
            handle_in: subdivision.new_handle_in,
            handle_out: subdivision.new_handle_out,
            kind: AnchorKind::Corner,
        };
        document
            .insert_anchor(
                path,
                start,
                new_anchor,
                subdivision.prev_out,
                subdivision.next_in,
            )
            .ok()?;
        // The old (start, end) pair is no longer adjacent, so the segment
        // selection can no longer resolve — clear it rather than leave it
        // dangling, matching `delete_selected`'s same choice.
        self.selection.clear();
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorId, NewAnchor, Vec2};

    use super::*;

    const TOLERANCES: HitTolerances = HitTolerances {
        point: Tolerance::from_mm(2.0),
        handle: Tolerance::from_mm(4.0),
        segment: Tolerance::from_mm(1.0),
        drag_threshold: Tolerance::from_mm(0.5),
    };

    /// Every path of `document`, as the session's editing set would give them.
    fn editing_set(document: &Document) -> Vec<PathSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.path(id))
            .collect()
    }

    fn open_two_node_path(document: &Document, a: AnchorId, b: AnchorId) -> NodeId {
        document.create_path(
            &[
                NewAnchor::corner(a, Point::new(0.0, 0.0)),
                NewAnchor::corner(b, Point::new(20.0, 0.0)),
            ],
            false,
        )
    }

    /// AC7: clicking a node selects it.
    #[test]
    fn ac7_clicking_a_node_selects_it() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];

        let mut tool = NodeTool::new();
        let outcome = tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Node);
        assert_eq!(tool.selection().nodes(), &[a]);
    }

    /// AC8: dragging a selected node moves it (and only it) to the
    /// release point; handles stay unchanged relative to it.
    #[test]
    fn ac8_dragging_a_node_moves_it_with_its_handles_unchanged() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::new(-3.0, 0.0),
                    handle_out: Vec2::new(3.0, 0.0),
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor::corner(b, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        let outcome = tool.pointer_up(&document, Point::new(5.0, 7.0), Modifiers::NONE);
        assert_eq!(outcome, PointerUpOutcome::NodesMoved);

        let snapshot = document.path(path).expect("exists");
        let moved = &snapshot.anchors[0];
        assert_eq!(moved.point, Point::new(5.0, 7.0));
        assert_eq!(moved.handle_in, Vec2::new(-3.0, 0.0));
        assert_eq!(moved.handle_out, Vec2::new(3.0, 0.0));
    }

    /// `specs/0090-grid` criterion 11: the grid probe of a node drag is the pressed anchor, not
    /// a guess among the selected ones.
    #[test]
    fn snapping_pressed_point_follows_the_pressed_anchor() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(20.0, 0.0), TOLERANCES, true);
        tool.pointer_up(&document, Point::new(20.0, 0.0), Modifiers::NONE);
        assert_eq!(tool.selection().nodes().len(), 2);
        let paths = vec![document.path(path).expect("exists")];
        assert_eq!(
            tool.snapping_pressed_point(Point::new(1.0, 1.0), false),
            None
        );
        tool.pointer_down(&paths, Point::new(19.0, 0.5), TOLERANCES, false);
        assert_eq!(
            tool.snapping_pressed_point(Point::new(24.0, 3.5), false),
            Some(Point::new(25.0, 3.0))
        );
    }

    /// The bug this run fixes: AC8/10's "update live during the drag"
    /// had no accessor at all — `live_drag` is `None` with nothing
    /// pressed, and resolves to the live (not yet committed) position
    /// while a node drag is in flight, matching exactly what
    /// `pointer_up` would commit at the same release point.
    #[test]
    fn live_drag_reports_the_live_node_position_mid_drag() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        assert_eq!(
            tool.live_drag(Point::new(0.0, 0.0), false),
            None,
            "nothing pressed"
        );

        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        assert_eq!(
            tool.live_drag(Point::new(5.0, 7.0), false),
            Some(LiveNodeDrag::Nodes {
                positions: vec![(path, a, Point::new(5.0, 7.0))],
            }),
            "mid-drag, before release"
        );

        // The commit, at the same release point, must match.
        tool.pointer_up(&document, Point::new(5.0, 7.0), Modifiers::NONE);
        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors[0].point, Point::new(5.0, 7.0));
        assert_eq!(
            tool.live_drag(Point::new(5.0, 7.0), false),
            None,
            "released: no drag in flight any more"
        );
    }

    /// AC9: dragging one handle of a smooth node mirrors the opposite
    /// one; dragging one handle of a corner node leaves the other alone.
    #[test]
    fn ac9_smooth_handle_drag_mirrors_the_opposite_handle() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::new(-5.0, 0.0),
                    handle_out: Vec2::new(5.0, 0.0),
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor::corner(b, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        // Select the node first (handles are only hittable once selected).
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);

        let paths = vec![document.path(path).expect("exists")];
        let outcome = tool.pointer_down(&paths, Point::new(5.0, 0.0), TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Handle);
        tool.pointer_up(&document, Point::new(3.0, 4.0), Modifiers::NONE);

        let snapshot = document.path(path).expect("exists");
        let anchor = &snapshot.anchors[0];
        assert_eq!(anchor.handle_out, Vec2::new(3.0, 4.0));
        assert_eq!(anchor.handle_in, Vec2::new(-3.0, -4.0));
    }

    #[test]
    fn ac9_corner_handle_drag_leaves_the_other_handle_alone() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::new(-5.0, 0.0),
                    handle_out: Vec2::new(5.0, 0.0),
                    kind: AnchorKind::Corner,
                },
                NewAnchor::corner(b, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);

        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(5.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(3.0, 4.0), Modifiers::NONE);

        let snapshot = document.path(path).expect("exists");
        let anchor = &snapshot.anchors[0];
        assert_eq!(anchor.handle_out, Vec2::new(3.0, 4.0));
        assert_eq!(anchor.handle_in, Vec2::new(-5.0, 0.0), "untouched");
    }

    /// The bug this run fixes, for AC9's handle drag: a smooth anchor's
    /// live preview mirrors the opposite handle, matching
    /// `Document::set_handle`'s own rule — not just the eventual commit.
    #[test]
    fn live_drag_mirrors_a_smooth_anchors_opposite_handle() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::new(-5.0, 0.0),
                    handle_out: Vec2::new(5.0, 0.0),
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor::corner(b, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);

        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(5.0, 0.0), TOLERANCES, false);
        assert_eq!(
            tool.live_drag(Point::new(3.0, 4.0), false),
            Some(LiveNodeDrag::Handle {
                path,
                anchor: a,
                handle_in: Vec2::new(-3.0, -4.0),
                handle_out: Vec2::new(3.0, 4.0),
            }),
            "mid-drag: the opposite handle's live mirror must already show, not just on release"
        );

        // The commit, at the same release point, must match.
        tool.pointer_up(&document, Point::new(3.0, 4.0), Modifiers::NONE);
        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors[0].handle_out, Vec2::new(3.0, 4.0));
        assert_eq!(snapshot.anchors[0].handle_in, Vec2::new(-3.0, -4.0));
    }

    /// Same bug, the corner-node half: no mirror is previewed either,
    /// matching `pointer_up`'s own "untouched" commit.
    #[test]
    fn live_drag_does_not_mirror_a_corner_anchors_handle() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::new(-5.0, 0.0),
                    handle_out: Vec2::new(5.0, 0.0),
                    kind: AnchorKind::Corner,
                },
                NewAnchor::corner(b, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);

        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(5.0, 0.0), TOLERANCES, false);
        assert_eq!(
            tool.live_drag(Point::new(3.0, 4.0), false),
            Some(LiveNodeDrag::Handle {
                path,
                anchor: a,
                handle_in: Vec2::new(-5.0, 0.0),
                handle_out: Vec2::new(3.0, 4.0),
            }),
        );
    }

    /// AC10: shift-click adds to the selection; dragging any one of the
    /// selected nodes moves every selected node by the same offset.
    #[test]
    fn ac10_multi_selected_nodes_move_by_the_same_offset() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let c = AnchorId::new(1, 3);
        let path = document.create_path(
            &[
                NewAnchor::corner(a, Point::new(0.0, 0.0)),
                NewAnchor::corner(b, Point::new(10.0, 0.0)),
                NewAnchor::corner(c, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);

        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(20.0, 0.0), TOLERANCES, true);
        assert_eq!(tool.selection().nodes(), &[a, c]);

        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(20.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(25.0, 5.0), Modifiers::NONE);

        let snapshot = document.path(path).expect("exists");
        let by_id = |id: AnchorId| snapshot.anchors.iter().find(|x| x.id == id).unwrap().point;
        assert_eq!(by_id(a), Point::new(5.0, 5.0));
        assert_eq!(by_id(c), Point::new(25.0, 5.0));
        assert_eq!(by_id(b), Point::new(10.0, 0.0), "not selected, untouched");
    }

    /// AC11: converting a corner to smooth pulls out mirrored handles;
    /// converting smooth to corner leaves handles exactly where they are.
    #[test]
    fn ac11_convert_corner_to_smooth_and_back() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let c = AnchorId::new(1, 3);
        let path = document.create_path(
            &[
                NewAnchor::corner(a, Point::new(0.0, 0.0)),
                NewAnchor::corner(b, Point::new(10.0, 0.0)),
                NewAnchor::corner(c, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);

        tool.convert_selected(&document, AnchorKind::Symmetric);
        let snapshot = document.path(path).expect("exists");
        let middle = &snapshot.anchors[1];
        assert_eq!(middle.kind, AnchorKind::Symmetric);
        assert_eq!(middle.handle_in, middle.handle_out.negated());

        tool.convert_selected(&document, AnchorKind::Corner);
        let snapshot = document.path(path).expect("exists");
        let middle = &snapshot.anchors[1];
        assert_eq!(middle.kind, AnchorKind::Corner);
    }

    /// AC12: double-clicking a segment point inserts a corner node there,
    /// splitting the segment without changing the visible shape.
    #[test]
    fn ac12_insert_at_splits_the_segment() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let mut minter = AnchorIdMinter::new(1);

        let result = tool.insert_at(
            &mut minter,
            &document,
            &paths,
            Point::new(10.0, 0.0),
            TOLERANCES,
        );
        assert_eq!(result, Some(path));

        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors.len(), 3);
        // The nearest-point search is accurate to a fixed small epsilon,
        // not bit-exact: compare with an explicit tolerance.
        let inserted = snapshot.anchors[1].point;
        assert!((inserted.x - 10.0).abs() < 1e-4 && inserted.y.abs() < 1e-4);
        assert_eq!(snapshot.anchors[1].kind, AnchorKind::Corner);
    }

    /// A segment selected (e.g. by an earlier click at the same point —
    /// the first half of a double-click) before `insert_at` splits it is
    /// no longer adjacent afterwards, so the selection is cleared rather
    /// than left dangling.
    #[test]
    fn insert_at_clears_a_stale_segment_selection_it_just_split() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let mut minter = AnchorIdMinter::new(1);

        let outcome = tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Segment);
        assert_eq!(tool.selection().segment(), Some((a, b)));

        tool.insert_at(
            &mut minter,
            &document,
            &paths,
            Point::new(10.0, 0.0),
            TOLERANCES,
        );
        assert!(
            tool.selection().is_empty(),
            "inserting a node away from the path does not select it"
        );
    }

    /// The contextual toolbar's "Insert node" button: splits the selected
    /// segment at its midpoint, with no pointer position involved.
    #[test]
    fn insert_on_selected_segment_splits_at_the_midpoint() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let mut minter = AnchorIdMinter::new(1);

        tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        assert_eq!(tool.selection().segment(), Some((a, b)));

        let paths = vec![document.path(path).expect("exists")];
        let result = tool.insert_on_selected_segment(&mut minter, &document, &paths);
        assert_eq!(result, Some(path));
        assert!(
            tool.selection().is_empty(),
            "stale segment selection cleared"
        );

        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors.len(), 3);
        assert_eq!(snapshot.anchors[1].point, Point::new(10.0, 0.0));
        assert_eq!(snapshot.anchors[1].kind, AnchorKind::Corner);
    }

    /// A no-op when nothing is selected, or a node (not a segment) is.
    #[test]
    fn insert_on_selected_segment_is_a_no_op_without_a_segment_selection() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let mut minter = AnchorIdMinter::new(1);

        let result = tool.insert_on_selected_segment(&mut minter, &document, &paths);
        assert_eq!(result, None);
        assert_eq!(document.path(path).expect("exists").anchors.len(), 2);
    }

    #[test]
    fn insert_at_on_an_existing_node_is_a_no_op() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let mut minter = AnchorIdMinter::new(1);

        let result = tool.insert_at(
            &mut minter,
            &document,
            &paths,
            Point::new(0.0, 0.0),
            TOLERANCES,
        );
        assert_eq!(result, None);
        assert_eq!(document.path(path).expect("exists").anchors.len(), 2);
    }

    /// AC13: deleting selected nodes joins the remaining neighbours; the
    /// selection then can no longer resolve.
    #[test]
    fn ac13_delete_selected_removes_the_nodes_and_clears_selection() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let c = AnchorId::new(1, 3);
        let path = document.create_path(
            &[
                NewAnchor::corner(a, Point::new(0.0, 0.0)),
                NewAnchor::corner(b, Point::new(10.0, 0.0)),
                NewAnchor::corner(c, Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);

        tool.delete_selected(&document);
        assert!(
            tool.selection().is_empty(),
            "deleting the selected nodes also clears the selection"
        );
        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors.len(), 2);
    }

    /// AC14: clicking a segment selects it distinctly from either node;
    /// make-line/make-curve switch it without moving the endpoints.
    #[test]
    fn ac14_select_segment_and_make_line_then_curve() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::ZERO,
                    handle_out: Vec2::new(5.0, 0.0),
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor {
                    id: b,
                    point: Point::new(20.0, 0.0),
                    handle_in: Vec2::new(-5.0, 0.0),
                    handle_out: Vec2::ZERO,
                    kind: AnchorKind::Symmetric,
                },
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let outcome = tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Segment);
        assert_eq!(tool.selection().segment(), Some((a, b)));
        assert_eq!(tool.selection().nodes(), &[]);

        tool.make_line(&document);
        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors[0].handle_out, Vec2::ZERO);
        assert_eq!(snapshot.anchors[1].handle_in, Vec2::ZERO);
        assert_eq!(
            snapshot.anchors[0].point,
            Point::new(0.0, 0.0),
            "endpoint unmoved"
        );
        assert_eq!(
            snapshot.anchors[1].point,
            Point::new(20.0, 0.0),
            "endpoint unmoved"
        );

        tool.make_curve(&document);
        let snapshot = document.path(path).expect("exists");
        assert_ne!(snapshot.anchors[0].handle_out, Vec2::ZERO);
        assert_ne!(snapshot.anchors[1].handle_in, Vec2::ZERO);
    }

    // Note: a plain click (press and release at the exact same point) is
    // a zero-delta move, and `pointer_up` commits it like any other move
    // rather than special-casing it as a no-op — AC8's own acceptance
    // test (`ac8_zero_delta_drag_is_a_well_defined_no_move` in
    // `tests/acceptance_0002.rs`) pins this as "still a valid move
    // commit... not a no-op that skips writing". See this run's report
    // for an open conflict against a later review note that asked for
    // the opposite.

    /// Escape mid-drag is one step (`specs/0010-edit-interaction-polish/`
    /// criteria 42 and 45): it cancels the drag and keeps the selection; the
    /// release that would otherwise end the drag is then a no-op and the node
    /// never moves.
    #[test]
    fn escape_mid_drag_cancels_only_the_drag_and_keeps_the_selection() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();

        // Select the node first, then start a second, real drag on it.
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        assert!(tool.drag_in_flight());

        assert!(tool.cancel_drag(), "a drag was in flight to cancel");
        assert!(!tool.drag_in_flight());
        assert!(
            tool.selection().contains_node(a),
            "criterion 45: the selection is kept"
        );
        assert!(!tool.cancel_drag(), "nothing more to cancel");

        let outcome = tool.pointer_up(&document, Point::new(50.0, 50.0), Modifiers::NONE);
        assert_eq!(outcome, PointerUpOutcome::NoOp, "the drag was cancelled");
        let snapshot = document.path(path).expect("exists");
        assert_eq!(snapshot.anchors[0].point, Point::new(0.0, 0.0), "unmoved");
    }

    /// Criterion 45: with a node or segment selected the next step clears it
    /// (the path stays); with none selected there is nothing left to clear.
    #[test]
    fn clearing_the_selection_is_a_no_op_once_nothing_is_selected() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);

        assert!(tool.clear_selection());
        assert!(tool.selection().is_empty(), "the selection is cleared");
        assert!(!tool.clear_selection());
        assert!(document.path(path).is_some(), "the path itself stays");
    }

    /// A segment selection counts as "selected" for the same step.
    #[test]
    fn a_segment_selection_is_cleared_by_the_same_step() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let outcome = tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Segment);
        tool.pointer_up(&document, Point::new(10.0, 0.0), Modifiers::NONE);
        assert!(tool.clear_selection());
        assert!(tool.selection().is_empty());
    }

    /// `0053` criterion 12 (rewritten from "clears at the press", `adrs.md` decision 2): a
    /// click on empty space clears at the release, and Shift or Ctrl keeps the selection.
    #[test]
    fn clicking_empty_space_clears_the_selection() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);
        assert!(!tool.selection().is_empty(), "clicking the node selects it");

        let far = Point::new(1000.0, 1000.0);
        for held in [Modifiers::new(true, false), Modifiers::new(false, true)] {
            tool.pointer_down(&paths, far, TOLERANCES, held.shift);
            tool.pointer_up(&document, far, held);
            assert_eq!(tool.selection().nodes(), vec![a], "{held:?} keeps it");
        }

        let outcome = tool.pointer_down(&paths, far, TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Missed);
        assert!(!tool.selection().is_empty(), "nothing changes at the press");
        assert_eq!(
            tool.pointer_up(&document, far, Modifiers::NONE),
            PointerUpOutcome::NoOp
        );
        assert!(
            tool.selection().is_empty(),
            "clicking empty space clears the selection at the release"
        );
    }

    /// `0053` criteria 1, 5 and 9 through the tool: press on nothing, move past the threshold,
    /// release; Replace, Add and Remove; no commit.
    #[test]
    fn a_node_marquee_combines_its_box_with_the_selection() {
        let document = Document::new(1);
        let p1 = open_two_node_path(&document, AnchorId::new(1, 1), AnchorId::new(1, 2));
        let p2 = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(2, 1), Point::new(20.0, 0.0)),
                NewAnchor::corner(AnchorId::new(2, 2), Point::new(40.0, 0.0)),
            ],
            false,
        );
        let paths = editing_set(&document);
        let steps = document.own_step_count();
        let mut tool = NodeTool::new();
        let drag = |tool: &mut NodeTool, from: Point, to: Point, held: Modifiers| {
            tool.pointer_down(&paths, from, TOLERANCES, held.shift);
            tool.pointer_moved(&paths, to, held.shift, TOLERANCES.drag_threshold);
            tool.pointer_up(&document, to, held)
        };
        let outcome = drag(
            &mut tool,
            Point::new(15.0, -5.0),
            Point::new(25.0, 5.0),
            Modifiers::NONE,
        );
        assert_eq!(outcome, PointerUpOutcome::NodesSelected);
        assert_eq!(
            tool.selection().node_pairs(),
            &[(p1, AnchorId::new(1, 2)), (p2, AnchorId::new(2, 1))],
            "P1's last node, then P2's first (criterion 9)"
        );
        drag(
            &mut tool,
            Point::new(-5.0, -5.0),
            Point::new(5.0, 5.0),
            Modifiers::new(true, false),
        );
        assert_eq!(tool.selection().node_pairs().len(), 3, "Shift adds");
        drag(
            &mut tool,
            Point::new(15.0, -5.0),
            Point::new(25.0, 5.0),
            Modifiers::new(true, true),
        );
        assert_eq!(
            tool.selection().node_pairs(),
            &[(p1, AnchorId::new(1, 1))],
            "Ctrl removes and wins over Shift"
        );
        assert_eq!(document.own_step_count(), steps, "criterion 17: no commit");
    }

    /// `0053` criterion 11: Escape during a marquee drops it; the selection is untouched and
    /// the release that follows does nothing.
    #[test]
    fn escape_cancels_a_node_marquee() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let path = open_two_node_path(&document, a, AnchorId::new(1, 2));
        let paths = editing_set(&document);
        let mut tool = NodeTool::new();
        tool.select_nodes(vec![(path, a)]);
        tool.pointer_down(&paths, Point::new(-5.0, -5.0), TOLERANCES, false);
        tool.pointer_moved(
            &paths,
            Point::new(30.0, 5.0),
            false,
            TOLERANCES.drag_threshold,
        );
        assert!(tool.marquee().is_some_and(NodeMarquee::armed));
        assert!(tool.cancel_drag());
        assert_eq!(tool.marquee(), None);
        assert_eq!(
            tool.pointer_up(&document, Point::new(30.0, 5.0), Modifiers::NONE),
            PointerUpOutcome::NoOp
        );
        assert_eq!(tool.selection().node_pairs(), &[(path, a)]);
    }

    /// `0053` criterion 19: the reason Join is disabled.
    #[test]
    fn join_check_names_why_join_is_disabled() {
        let document = Document::new(1);
        let line = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 3), Point::new(20.0, 0.0)),
            ],
            false,
        );
        let pair = open_two_node_path(&document, AnchorId::new(2, 1), AnchorId::new(2, 2));
        let paths = editing_set(&document);
        let mut tool = NodeTool::new();
        assert_eq!(tool.join_check(&document, &paths), Err(JoinBlock::Count(0)));
        tool.select_nodes(vec![
            (line, AnchorId::new(1, 1)),
            (line, AnchorId::new(1, 2)),
        ]);
        assert_eq!(
            tool.join_check(&document, &paths),
            Err(JoinBlock::NotEndNodes { not_end: 1, of: 2 })
        );
        tool.select_nodes(vec![
            (pair, AnchorId::new(2, 1)),
            (pair, AnchorId::new(2, 2)),
        ]);
        assert_eq!(tool.join_check(&document, &paths), Err(JoinBlock::Other));
        tool.select_nodes(vec![
            (line, AnchorId::new(1, 3)),
            (pair, AnchorId::new(2, 1)),
        ]);
        assert_eq!(tool.join_check(&document, &paths), Ok(()));
        let state = tool.toolbar_state(&document, &paths);
        assert!(state.can_join && state.join_block.is_none());
        assert_eq!((state.selected_nodes, state.total_nodes), (2, 5));
    }

    /// Acceptance criterion 1: the existing two-kind toggle is renamed
    /// at the toolbar-state surface (`can_convert_to_smooth` →
    /// `can_convert_to_symmetric`), with the identical enablement rule.
    #[test]
    fn toolbar_state_exposes_symmetric_and_asymmetric_and_join_split() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path = open_two_node_path(&document, a, b);
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);

        let state = tool.toolbar_state(&document, &editing_set(&document));
        assert!(state.can_convert_to_corner);
        assert!(state.can_convert_to_symmetric);
        assert!(state.can_convert_to_asymmetric);
        // A 2-anchor open path's one endpoint: Join is disabled (would
        // need the *other* endpoint too), Split is disabled (an
        // endpoint, not an interior/closed node).
        assert!(!state.can_join);
        assert!(!state.can_split);
    }

    /// AC8/AC10/AC11: selecting the two ends of one open path enables
    /// Join; triggering it closes the path and selects only the merged
    /// node.
    #[test]
    fn join_selected_closes_one_open_path_and_selects_the_merged_node() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let c = AnchorId::new(1, 3);
        let path = document.create_path(
            &[
                NewAnchor::corner(a, Point::new(0.0, 0.0)),
                NewAnchor::corner(b, Point::new(10.0, 0.0)),
                NewAnchor::corner(c, Point::new(5.0, 10.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(5.0, 10.0), TOLERANCES, true);
        assert_eq!(tool.selection().nodes(), &[a, c]);
        assert!(
            tool.toolbar_state(&document, &editing_set(&document))
                .can_join
        );

        tool.join_selected(&document);

        let snapshot = document.path(path).expect("exists");
        assert!(snapshot.closed);
        assert_eq!(snapshot.anchors.len(), 2);
        assert_eq!(tool.selection().nodes().len(), 1, "only the merged node");
        let merged_id = tool.selection().nodes()[0];
        assert!(snapshot.anchors.iter().any(|anchor| anchor.id == merged_id));
    }

    /// `specs/0006-path-merge-split-and-node-types/specification.md`
    /// acceptance criterion 7: clicking a node on one path, then shift-
    /// clicking a node on a *different* visible path, selects both
    /// together — the behaviour `NodeSelection::toggle_node` now
    /// supports directly (it used to reset to a fresh single-node
    /// selection on any path change). Both paths are "visible" in the
    /// sense criterion 6 means: `NodeTool` hit-tests and renders every
    /// path handed to it, regardless of any outer object selection
    /// (unchanged, pre-existing behaviour this slice's own `adrs.md`
    /// relies on rather than re-implementing).
    #[test]
    fn ac7_shift_click_a_node_on_a_different_path_selects_both_together() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path_one = open_two_node_path(&document, a, b);
        let c = AnchorId::new(2, 1);
        let d = AnchorId::new(2, 2);
        let path_two = document.create_path(
            &[
                NewAnchor::corner(c, Point::new(0.0, 50.0)),
                NewAnchor::corner(d, Point::new(20.0, 50.0)),
            ],
            false,
        );

        let mut tool = NodeTool::new();
        let paths = vec![
            document.path(path_one).expect("exists"),
            document.path(path_two).expect("exists"),
        ];
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_down(&paths, Point::new(0.0, 50.0), TOLERANCES, true);

        assert_eq!(
            tool.selection().node_pairs(),
            &[(path_one, a), (path_two, c)],
            "both nodes selected together, across the two different paths (AC 7)"
        );
        assert_eq!(
            tool.selection().path(),
            None,
            "no single common path — a genuine cross-path selection"
        );

        // AC 9 (via AC 8's shared rule): both are endpoint nodes of open
        // paths, so Join applies to this selection too.
        assert!(
            tool.toolbar_state(&document, &editing_set(&document))
                .can_join
        );
    }

    /// Architect review of the AC 6/7 follow-up
    /// (`specs/0006-path-merge-split-and-node-types/adrs.md`): "Rejected:
    /// collapsing a cross-path selection on a plain press. It breaks
    /// AC 10 across paths." A plain (non-shift) click on a node that is
    /// already part of a cross-path selection must keep the whole
    /// selection — not reset it to just the clicked node — so a
    /// following drag moves every selected node, on every path it spans,
    /// as one `Document::move_anchors` commit.
    #[test]
    fn plain_click_on_a_cross_path_selected_node_keeps_the_whole_selection_and_drags_it_as_one_commit()
     {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let b = AnchorId::new(1, 2);
        let path_one = open_two_node_path(&document, a, b);
        let c = AnchorId::new(2, 1);
        let d = AnchorId::new(2, 2);
        let path_two = document.create_path(
            &[
                NewAnchor::corner(c, Point::new(0.0, 50.0)),
                NewAnchor::corner(d, Point::new(20.0, 50.0)),
            ],
            false,
        );

        let mut tool = NodeTool::new();
        let paths = vec![
            document.path(path_one).expect("exists"),
            document.path(path_two).expect("exists"),
        ];
        // Build a cross-path selection the same way AC 7's own test does.
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_down(&paths, Point::new(0.0, 50.0), TOLERANCES, true);
        assert_eq!(
            tool.selection().node_pairs(),
            &[(path_one, a), (path_two, c)],
            "cross-path selection built as in AC 7"
        );

        // A *plain* click (no shift) back on one of the two already-
        // selected nodes must not collapse the selection to just that
        // node.
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        assert_eq!(
            tool.selection().node_pairs(),
            &[(path_one, a), (path_two, c)],
            "a plain press on an already-contained node keeps the whole \
             cross-path selection, whether it spans one path or several"
        );

        // Dragging from there moves both selected nodes, on both paths,
        // as one commit.
        let outcome = tool.pointer_up(&document, Point::new(3.0, 4.0), Modifiers::NONE);
        assert_eq!(outcome, PointerUpOutcome::NodesMoved);

        let moved_one = document.path(path_one).expect("exists");
        let moved_two = document.path(path_two).expect("exists");
        assert_eq!(
            moved_one.anchors[0].point,
            Point::new(3.0, 4.0),
            "path one's selected node moved by the drag offset"
        );
        assert_eq!(
            moved_two.anchors[0].point,
            Point::new(3.0, 54.0),
            "path two's selected node moved by the same offset, even \
             though the press landed on path one's node"
        );
    }

    /// A three-node open path with its middle node at (10, 0), and the Node
    /// tool with that node selected.
    fn open_path_with_the_middle_selected() -> (Document, NodeId, NodeTool) {
        let document = Document::new(1);
        let path = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 3), Point::new(20.0, 0.0)),
            ],
            false,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(10.0, 0.0), Modifiers::NONE);
        (document, path, tool)
    }

    fn all_paths(document: &Document) -> Vec<curvyo_document_core::PathSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.path(id))
            .collect()
    }

    /// Criteria 50 to 52: splitting an interior node of an open path makes
    /// two objects and selects exactly one node, the first node of the new
    /// second object (the copy that keeps the outgoing handle); the other
    /// coincident node is not selected.
    #[test]
    fn split_selected_on_an_interior_node_selects_only_the_second_node() {
        let (document, path, mut tool) = open_path_with_the_middle_selected();
        let mut minter = AnchorIdMinter::new(9);
        assert!(
            tool.toolbar_state(&document, &editing_set(&document))
                .can_split
        );

        tool.split_selected(&mut minter, &document);

        let ids = document.object_ids();
        assert_eq!(ids.len(), 2, "two separate objects now");
        let second = *ids.iter().find(|id| **id != path).expect("the new object");
        let new_first = document.path(second).expect("exists").anchors[0].id;
        assert_eq!(
            tool.selection().node_pairs(),
            &[(second, new_first)],
            "exactly the new second object's first node"
        );
        assert!(
            !tool.selection().contains_node(AnchorId::new(1, 2)),
            "the first node, left on the original, is not selected"
        );
        // Criterion 52: one selected end node, so Split and Join are off.
        let state = tool.toolbar_state(&document, &editing_set(&document));
        assert!(!state.can_split && !state.can_join);
        assert!(state.can_convert_to_corner && state.can_delete);
    }

    /// Criterion 50: a press at the shared position hits the selected node
    /// (the tie goes to it), keeps the selection, and a drag moves that node
    /// only: the end of one piece at (10, 8), the other still at (10, 0),
    /// without any prior click on empty canvas (criterion 51).
    #[test]
    fn after_a_split_a_drag_at_the_shared_point_moves_only_the_selected_end() {
        let (document, path, mut tool) = open_path_with_the_middle_selected();
        let mut minter = AnchorIdMinter::new(9);
        tool.split_selected(&mut minter, &document);
        let selected_before = tool.selection().node_pairs().to_vec();

        let paths = all_paths(&document);
        let outcome = tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        assert_eq!(outcome, PointerDownOutcome::Node);
        assert_eq!(
            tool.selection().node_pairs(),
            selected_before,
            "the press hit the selected node and kept the selection"
        );
        tool.pointer_up(&document, Point::new(10.0, 8.0), Modifiers::NONE);

        let original = document.path(path).expect("exists");
        assert_eq!(
            original.anchors.last().expect("anchor").point,
            Point::new(10.0, 0.0)
        );
        let other = document
            .object_ids()
            .into_iter()
            .find(|id| *id != path)
            .and_then(|id| document.path(id))
            .expect("the new object");
        assert_eq!(other.anchors[0].point, Point::new(10.0, 8.0));
        assert_eq!(
            other.anchors[1].point,
            Point::new(20.0, 0.0),
            "the rest stays"
        );
    }

    /// Criterion 51 for a closed path: the new first node of the opened path
    /// is the selected one and the drag moves it alone.
    #[test]
    fn split_selected_on_a_closed_path_node_selects_the_new_first_node_only() {
        let document = Document::new(1);
        let (a, b, c) = (
            AnchorId::new(1, 1),
            AnchorId::new(1, 2),
            AnchorId::new(1, 3),
        );
        let path = document.create_path(
            &[
                NewAnchor::corner(a, Point::new(0.0, 0.0)),
                NewAnchor::corner(b, Point::new(10.0, 0.0)),
                NewAnchor::corner(c, Point::new(5.0, 10.0)),
            ],
            true,
        );
        let paths = vec![document.path(path).expect("exists")];
        let mut tool = NodeTool::new();
        let mut minter = AnchorIdMinter::new(9);
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(0.0, 0.0), Modifiers::NONE);
        assert!(
            tool.toolbar_state(&document, &editing_set(&document))
                .can_split
        );

        tool.split_selected(&mut minter, &document);

        let snapshot = document.path(path).expect("exists");
        assert!(!snapshot.closed);
        assert_eq!(snapshot.anchors.len(), 4);
        let new_first = snapshot.anchors[0].id;
        assert_ne!(new_first, a, "the new copy leads the opened path");
        assert_eq!(tool.selection().node_pairs(), &[(path, new_first)]);
        assert!(
            !tool.selection().contains_node(a),
            "the old node is not selected"
        );

        let paths = vec![snapshot];
        tool.pointer_down(&paths, Point::new(0.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(-3.0, 4.0), Modifiers::NONE);
        let moved = document.path(path).expect("exists");
        assert_eq!(moved.anchors[0].point, Point::new(-3.0, 4.0));
        assert_eq!(
            moved.anchors.last().expect("anchor").point,
            Point::new(0.0, 0.0)
        );
    }

    /// The new second node keeps the original outgoing handle; the first
    /// node's is retracted (`0006` criteria 13, 14, unchanged): the selected
    /// node is the one that carries the handle.
    #[test]
    fn the_selected_node_after_a_split_keeps_the_original_outgoing_handle() {
        let document = Document::new(1);
        let (a, b, c) = (
            AnchorId::new(1, 1),
            AnchorId::new(1, 2),
            AnchorId::new(1, 3),
        );
        let mut middle = NewAnchor::corner(b, Point::new(10.0, 0.0));
        middle.handle_out = Vec2::new(3.0, 2.0);
        for closed in [false, true] {
            let path = document.create_path(
                &[
                    NewAnchor::corner(a, Point::new(0.0, 0.0)),
                    middle,
                    NewAnchor::corner(c, Point::new(20.0, 5.0)),
                ],
                closed,
            );
            let paths = vec![document.path(path).expect("exists")];
            let mut tool = NodeTool::new();
            let mut minter = AnchorIdMinter::new(9);
            tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
            tool.pointer_up(&document, Point::new(10.0, 0.0), Modifiers::NONE);
            tool.split_selected(&mut minter, &document);
            let [(selected_path, selected)] = tool.selection().node_pairs() else {
                panic!("one selected node");
            };
            let snapshot = document.path(*selected_path).expect("exists");
            let node = snapshot
                .anchors
                .iter()
                .find(|n| n.id == *selected)
                .expect("node");
            assert_eq!(node.handle_out, Vec2::new(3.0, 2.0), "closed {closed}");
            assert_eq!(node.handle_in, Vec2::ZERO, "closed {closed}");
        }
    }

    /// Split then Re-Join is no longer one click (criterion 52): pull the
    /// selected end away, shift-click the other end, and Join restores one
    /// object.
    #[test]
    fn split_then_rejoin_restores_one_object() {
        let (document, _, mut tool) = open_path_with_the_middle_selected();
        let mut minter = AnchorIdMinter::new(9);
        tool.split_selected(&mut minter, &document);
        assert_eq!(document.object_ids().len(), 2);
        assert!(
            !tool
                .toolbar_state(&document, &editing_set(&document))
                .can_join,
            "one selected node cannot be joined"
        );

        // Pull the selected end away, then select the end left at (10, 0).
        let paths = all_paths(&document);
        tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, false);
        tool.pointer_up(&document, Point::new(10.0, 8.0), Modifiers::NONE);
        let paths = all_paths(&document);
        tool.pointer_down(&paths, Point::new(10.0, 0.0), TOLERANCES, true);
        tool.pointer_up(&document, Point::new(10.0, 0.0), Modifiers::NONE);
        assert!(
            tool.toolbar_state(&document, &editing_set(&document))
                .can_join,
            "two selected ends"
        );

        tool.join_selected(&document);
        assert_eq!(document.object_ids().len(), 1, "back to one object");
    }

    /// `0053` criteria 18 and 20, the cross-path bug of `adrs.md` decision 4: a node selection
    /// on two paths is deleted and converted in one step each.
    #[test]
    fn delete_and_convert_act_on_a_selection_across_two_paths() {
        let document = Document::new(1);
        let line = |tag: u64| {
            document.create_path(
                &[
                    NewAnchor::corner(AnchorId::new(tag, 0), Point::new(0.0, 0.0)),
                    NewAnchor::corner(AnchorId::new(tag, 1), Point::new(10.0, 0.0)),
                    NewAnchor::corner(AnchorId::new(tag, 2), Point::new(20.0, 0.0)),
                ],
                false,
            )
        };
        let (p, q) = (line(7), line(8));
        let mut tool = NodeTool::new();
        tool.select_nodes(vec![(p, AnchorId::new(7, 1)), (q, AnchorId::new(8, 1))]);

        let before = document.own_step_count();
        tool.convert_selected(&document, AnchorKind::Symmetric);
        assert_eq!(document.own_step_count(), before + 1);
        for path in [p, q] {
            assert_eq!(
                document.path(path).unwrap().anchors[1].kind,
                AnchorKind::Symmetric
            );
        }

        tool.delete_selected(&document);
        assert_eq!(document.own_step_count(), before + 2);
        assert!(tool.selection().is_empty());
        for path in [p, q] {
            assert_eq!(document.path(path).unwrap().anchors.len(), 2);
        }
    }

    /// `0053` criterion 22: select all takes every node of every path in document order and
    /// drops a segment selection.
    #[test]
    fn select_all_takes_every_node_in_document_order() {
        let document = Document::new(1);
        let a = open_two_node_path(&document, AnchorId::new(1, 1), AnchorId::new(1, 2));
        let b = open_two_node_path(&document, AnchorId::new(2, 1), AnchorId::new(2, 2));
        let paths = vec![document.path(a).unwrap(), document.path(b).unwrap()];
        let mut tool = NodeTool::new();
        tool.select_nodes(vec![(b, AnchorId::new(2, 2))]);
        tool.select_all(&paths);
        assert_eq!(
            tool.selection().node_pairs(),
            &[
                (a, AnchorId::new(1, 1)),
                (a, AnchorId::new(1, 2)),
                (b, AnchorId::new(2, 1)),
                (b, AnchorId::new(2, 2)),
            ]
        );
        tool.select_all(&[]);
        assert!(tool.selection().is_empty());
    }
}
