//! The Node tool's `wasm-bindgen` surface (`specs/0002-path-node-editing`,
//! `specs/0006-path-merge-split-and-node-types`): node-kind conversion, line
//! and curve, join, split, insert and the contextual toolbar's enabled state.
//! A further `impl WasmSession` block (`wasm_api.rs` holds the struct);
//! strings and scalars only (ADR 0001 §5), every method a pass-through to
//! `Session`.

use curvyo_document_core::AnchorKind;
use curvyo_ui_core::{JoinBlock, NodeSplitOutcome, NodeToolbarState as SessionNodeToolbarState};

/// A count as JS reads it; a count past `u32::MAX` cannot occur in a real document.
fn saturating_u32(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// `"corner" | "symmetric" | "asymmetric"`
/// (`specs/0006-path-merge-split-and-node-types/adrs.md`: "the wasm
/// binding string (`"smooth"` in `wasm_api.rs`...) is not persisted and
/// is renamed outright" — the old `"smooth"` spelling is gone here too,
/// not kept as an accepted alias the way the on-disk tag is).
fn kind_from_str(name: &str) -> Result<AnchorKind, JsValue> {
    match name {
        "corner" => Ok(AnchorKind::Corner),
        "symmetric" => Ok(AnchorKind::Symmetric),
        "asymmetric" => Ok(AnchorKind::Asymmetric),
        other => Err(JsValue::from_str(&format!("unknown anchor kind: {other}"))),
    }
}

/// `wasm-bindgen`'s JS-facing mirror of [`curvyo_ui_core::NodeToolbarState`]
/// — a plain `bool`-fields struct needs no getter methods, unlike a type
/// `wasm-bindgen` can't expose by value. See that type's own doc comment
/// for why independent `bool`s, not an enum.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
pub struct NodeToolbarState {
    pub can_insert: bool,
    pub can_delete: bool,
    pub can_convert_to_corner: bool,
    pub can_convert_to_symmetric: bool,
    pub can_convert_to_asymmetric: bool,
    pub can_make_line: bool,
    pub can_make_curve: bool,
    pub can_join: bool,
    pub can_split: bool,
    pub clone_only: bool,
    pub generated_only: bool,
    /// Why Join is disabled (`specs/0053-node-marquee-selection/` criterion 19): 0 enabled,
    /// 1 not exactly two nodes, 2 not end nodes, 3 another reason (no reason line).
    pub join_block: u8,
    /// With `join_block` 2: how many of the selected nodes are not an end node.
    pub join_not_end: u32,
    /// Selected nodes and nodes in the editing set (criterion 23).
    pub selected_nodes: u32,
    pub total_nodes: u32,
    /// A segment, not nodes, is selected (criterion 23).
    pub segment_selected: bool,
}

impl From<SessionNodeToolbarState> for NodeToolbarState {
    fn from(state: SessionNodeToolbarState) -> Self {
        Self {
            can_insert: state.can_insert,
            can_delete: state.can_delete,
            can_convert_to_corner: state.can_convert_to_corner,
            can_convert_to_symmetric: state.can_convert_to_symmetric,
            can_convert_to_asymmetric: state.can_convert_to_asymmetric,
            can_make_line: state.can_make_line,
            can_make_curve: state.can_make_curve,
            can_join: state.can_join,
            can_split: state.can_split,
            clone_only: state.clone_only,
            generated_only: state.generated_only,
            join_block: match state.join_block {
                None => 0,
                Some(JoinBlock::Count(_)) => 1,
                Some(JoinBlock::NotEndNodes { .. }) => 2,
                Some(JoinBlock::Other) => 3,
            },
            join_not_end: match state.join_block {
                Some(JoinBlock::NotEndNodes { not_end, .. }) => saturating_u32(not_end),
                _ => 0,
            },
            selected_nodes: saturating_u32(state.selected_nodes),
            total_nodes: saturating_u32(state.total_nodes),
            segment_selected: state.segment_selected,
        }
    }
}

/// What a Reverse direction press did.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct ReverseResultView {
    /// How many paths were reversed.
    pub reversed: u32,
    /// How many paths were skipped for being locked.
    pub locked: u32,
    /// How many paths were skipped for being hidden.
    pub hidden: u32,
    /// How many members were skipped for not being plain paths.
    pub not_paths: u32,
}

/// What the Simplify bar shows (`0172` criteria 34 to 46).
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct SimplifyStateView {
    /// The bar is open.
    pub open: bool,
    /// The job is still running; Apply waits.
    pub working: bool,
    /// The tolerance in millimetres.
    pub tolerance_mm: f64,
    /// Nodes before.
    pub nodes_before: u32,
    /// Nodes after.
    pub nodes_after: u32,
    /// The largest deviation of the result, millimetres.
    pub max_deviation_mm: f64,
    /// Paths that lose no node.
    pub unchanged: u32,
    /// Of those, kept because the area would change.
    pub unchanged_area: u32,
    /// Of those, kept because the result would cross itself.
    pub unchanged_crossing: u32,
    /// Locked paths skipped.
    pub locked: u32,
    /// Hidden paths skipped.
    pub hidden: u32,
    /// Members that are not plain paths.
    pub not_paths: u32,
}

/// What a Simplify Apply did.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct SimplifyAppliedView {
    /// One step was written.
    pub applied: bool,
    /// Paths that lose no node.
    pub unchanged: u32,
    /// Locked paths skipped.
    pub locked: u32,
    /// Hidden paths skipped.
    pub hidden: u32,
    /// Members that are not plain paths.
    pub not_paths: u32,
}

/// What the Smart simplify bar shows (`0172` criteria 61 to 79).
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
pub struct SmartStateView {
    /// The bar is open.
    pub open: bool,
    /// The order is still being built; Apply waits.
    pub working: bool,
    /// The amount in percent.
    pub amount_percent: f64,
    /// Keep corners is on.
    pub keep_corners: bool,
    /// The corner angle in degrees.
    pub corner_degrees: f64,
    /// Nodes before.
    pub nodes_before: u32,
    /// Nodes after.
    pub nodes_after: u32,
    /// The largest deviation of the result, millimetres.
    pub max_deviation_mm: f64,
    /// Nodes left at the highest reachable amount.
    pub reachable_nodes: u32,
    /// Nodes left if every path went down to its floor.
    pub floor_nodes: u32,
    /// Protected corners the amount removes.
    pub corners_removed: u32,
    /// Keep corners is on and every node that could go is a corner.
    pub only_corners: bool,
    /// One path is selected: the Nodes field takes input.
    pub single_path: bool,
    /// No path has a node to spare.
    pub too_few: bool,
    /// Paths that lose no node.
    pub unchanged: u32,
    /// Locked paths skipped.
    pub locked: u32,
    /// Hidden paths skipped.
    pub hidden: u32,
    /// Members that are not plain paths.
    pub not_paths: u32,
}

/// What a Smart simplify Apply did.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct SmartAppliedView {
    /// One step was written.
    pub applied: bool,
    /// Protected corners that had to go.
    pub corners_removed: u32,
    /// Paths that lose no node.
    pub unchanged: u32,
    /// Locked paths skipped.
    pub locked: u32,
    /// Hidden paths skipped.
    pub hidden: u32,
    /// Members that are not plain paths.
    pub not_paths: u32,
}

/// What the Round corners bar shows.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct CornerRoundStateView {
    /// The bar is open.
    pub open: bool,
    /// The radius, or with Chamfer the distance, in millimetres.
    pub amount_mm: f64,
    /// Chamfer is on.
    pub chamfer: bool,
    /// Corners the press replaces.
    pub rounded: u32,
    /// Corners whose value had to shrink.
    pub limited: u32,
    /// The smallest reduced value in millimetres.
    pub smallest_limited_mm: f64,
    /// Corners whose fitting value is below 0.001 mm.
    pub too_short: u32,
    /// Selected nodes that are no corner to round.
    pub not_corners: u32,
    /// Selected objects that are no plain path.
    pub shapes_skipped: u32,
}

/// What a Round corners Apply did.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct CornerRoundAppliedView {
    /// One step was written.
    pub applied: bool,
    /// Corners replaced.
    pub rounded: u32,
    /// Corners whose value had to shrink.
    pub limited: u32,
    /// The smallest reduced value in millimetres.
    pub smallest_limited_mm: f64,
    /// Corners whose fitting value is below 0.001 mm.
    pub too_short: u32,
    /// Selected nodes that are no corner to round.
    pub not_corners: u32,
    /// Selected objects that are no plain path.
    pub shapes_skipped: u32,
}

/// What the Remove small paths bar shows.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct SmallPathsStateView {
    /// The bar is open.
    pub open: bool,
    /// The threshold in millimetres.
    pub threshold_mm: f64,
    /// Outlines the threshold removes.
    pub removed: u32,
    /// Outlines measured.
    pub total: u32,
    /// Objects left out because they or a holder are locked or hidden.
    pub locked_or_hidden: u32,
    /// Groups that go because no member is left.
    pub groups_emptied: u32,
}

/// What a Remove small paths Apply did.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct SmallPathsAppliedView {
    /// One step was written.
    pub applied: bool,
    /// Objects left out because they or a holder are locked or hidden.
    pub locked_or_hidden: u32,
    /// Groups removed because no member was left.
    pub groups_emptied: u32,
}

#[wasm_bindgen]
impl WasmSession {
    /// `0172` criterion 34: opens the Simplify bar over the selected paths; `false` when there is
    /// none.
    pub fn simplify_open(&mut self) -> bool {
        self.session.simplify_open()
    }

    /// Whether the Simplify bar is open (it closes itself when the tool or selection changes).
    pub fn simplify_is_open(&mut self) -> bool {
        self.session.simplify_is_open()
    }

    /// `0172` criterion 44: closes the bar, nothing is written.
    pub fn simplify_cancel(&mut self) {
        self.session.simplify_cancel();
    }

    /// `0172` criterion 35: the tolerance in millimetres (clamped to 0.001 to 10).
    pub fn simplify_set_tolerance(&mut self, millimetres: f64) {
        self.session.simplify_set_tolerance(millimetres);
    }

    /// `0172` criterion 45: runs one frame's budget of the job; `true` while more is left.
    pub fn simplify_step(&mut self) -> bool {
        self.session.simplify_step()
    }

    /// What the bar shows now.
    pub fn simplify_state(&mut self) -> SimplifyStateView {
        let state = self.session.simplify_state();
        SimplifyStateView {
            open: state.open,
            working: state.working,
            tolerance_mm: state.tolerance_mm,
            nodes_before: saturating_u32(state.nodes_before),
            nodes_after: saturating_u32(state.nodes_after),
            max_deviation_mm: state.max_deviation_mm,
            unchanged: saturating_u32(state.unchanged),
            unchanged_area: saturating_u32(state.unchanged_area),
            unchanged_crossing: saturating_u32(state.unchanged_crossing),
            locked: saturating_u32(state.locked),
            hidden: saturating_u32(state.hidden),
            not_paths: saturating_u32(state.not_paths),
        }
    }

    /// `0172` criterion 43: writes the previewed result as one step and closes the bar.
    pub fn simplify_apply(&mut self) -> SimplifyAppliedView {
        let outcome = self.session.simplify_apply();
        SimplifyAppliedView {
            applied: outcome.applied,
            unchanged: saturating_u32(outcome.unchanged),
            locked: saturating_u32(outcome.locked),
            hidden: saturating_u32(outcome.hidden),
            not_paths: saturating_u32(outcome.not_paths),
        }
    }

    /// `0172` criterion 61: opens the Smart simplify bar over the selected paths; `false` when
    /// there is none.
    pub fn smart_open(&mut self) -> bool {
        self.session.smart_open()
    }

    /// Whether the Smart simplify bar is open (it closes itself when the tool or selection changes).
    pub fn smart_is_open(&mut self) -> bool {
        self.session.smart_is_open()
    }

    /// `0172` criterion 59: closes the bar, nothing is written.
    pub fn smart_cancel(&mut self) {
        self.session.smart_cancel();
    }

    /// `0172` criterion 61: the amount in percent.
    pub fn smart_set_amount(&mut self, percent: f64) {
        self.session.smart_set_amount(percent);
    }

    /// `0172` criterion 62: the node count to leave (one path).
    pub fn smart_set_nodes(&mut self, nodes: u32) {
        self.session.smart_set_nodes(nodes as usize);
    }

    /// `0172` criteria 66, 67, 79: Keep corners and the corner angle.
    pub fn smart_set_corners(&mut self, keep: bool, degrees: f64) {
        self.session.smart_set_corners(keep, degrees);
    }

    /// `0172` criterion 64: runs one budget of the order job; `true` while more is left.
    pub fn smart_step(&mut self) -> bool {
        self.session.smart_step()
    }

    /// What the bar shows now.
    pub fn smart_state(&mut self) -> SmartStateView {
        let state = self.session.smart_state();
        SmartStateView {
            open: state.open,
            working: state.working,
            amount_percent: state.amount_percent,
            keep_corners: state.keep_corners,
            corner_degrees: state.corner_degrees,
            nodes_before: saturating_u32(state.nodes_before),
            nodes_after: saturating_u32(state.nodes_after),
            max_deviation_mm: state.max_deviation_mm,
            reachable_nodes: saturating_u32(state.reachable_nodes),
            floor_nodes: saturating_u32(state.floor_nodes),
            corners_removed: saturating_u32(state.corners_removed),
            only_corners: state.only_corners,
            single_path: state.single_path,
            too_few: state.too_few,
            unchanged: saturating_u32(state.unchanged),
            locked: saturating_u32(state.locked),
            hidden: saturating_u32(state.hidden),
            not_paths: saturating_u32(state.not_paths),
        }
    }

    /// `0172` criterion 73: writes the previewed result as one step and closes the bar.
    pub fn smart_apply(&mut self) -> SmartAppliedView {
        let outcome = self.session.smart_apply();
        SmartAppliedView {
            applied: outcome.applied,
            corners_removed: saturating_u32(outcome.corners_removed),
            unchanged: saturating_u32(outcome.unchanged),
            locked: saturating_u32(outcome.locked),
            hidden: saturating_u32(outcome.hidden),
            not_paths: saturating_u32(outcome.not_paths),
        }
    }

    /// `0172` criterion 90: opens the Round corners bar over the selected corner nodes; `false`
    /// with no corner node selected.
    pub fn corner_round_open(&mut self) -> bool {
        self.session.corner_round_open()
    }

    /// Whether a corner node is selected (the opener is enabled).
    #[must_use]
    pub fn corner_round_available(&self) -> bool {
        self.session.corner_round_available()
    }

    /// Whether the Round corners bar is open.
    pub fn corner_round_is_open(&mut self) -> bool {
        self.session.corner_round_is_open()
    }

    /// `0172` criterion 98: closes the bar, nothing is written.
    pub fn corner_round_cancel(&mut self) {
        self.session.corner_round_cancel();
    }

    /// The radius (or with Chamfer the distance) in millimetres, clamped to 0.01 to 1000.
    pub fn corner_round_set_amount(&mut self, millimetres: f64) {
        self.session.corner_round_set_amount(millimetres);
    }

    /// `0172` criterion 93: Chamfer on or off.
    pub fn corner_round_set_chamfer(&mut self, chamfer: bool) {
        self.session.corner_round_set_chamfer(chamfer);
    }

    /// What the bar shows now.
    pub fn corner_round_state(&mut self) -> CornerRoundStateView {
        let state = self.session.corner_round_state();
        CornerRoundStateView {
            open: state.open,
            amount_mm: state.amount_mm,
            chamfer: state.chamfer,
            rounded: saturating_u32(state.rounded),
            limited: saturating_u32(state.limited),
            smallest_limited_mm: state.smallest_limited_mm,
            too_short: saturating_u32(state.too_short),
            not_corners: saturating_u32(state.not_corners),
            shapes_skipped: saturating_u32(state.shapes_skipped),
        }
    }

    /// Writes the rounding as one step and closes the bar.
    pub fn corner_round_apply(&mut self) -> CornerRoundAppliedView {
        let done = self.session.corner_round_apply();
        CornerRoundAppliedView {
            applied: done.applied,
            rounded: saturating_u32(done.rounded),
            limited: saturating_u32(done.limited),
            smallest_limited_mm: done.smallest_limited_mm,
            too_short: saturating_u32(done.too_short),
            not_corners: saturating_u32(done.not_corners),
            shapes_skipped: saturating_u32(done.shapes_skipped),
        }
    }

    /// `0172` criterion 47: opens the Remove small paths bar over the selected objects; `false`
    /// with an empty selection.
    pub fn small_paths_open(&mut self) -> bool {
        self.session.small_paths_open()
    }

    /// Whether the Remove small paths bar is open (it closes itself when the tool or selection
    /// changes).
    pub fn small_paths_is_open(&mut self) -> bool {
        self.session.small_paths_is_open()
    }

    /// `0172` criterion 59: closes the bar, nothing is written.
    pub fn small_paths_cancel(&mut self) {
        self.session.small_paths_cancel();
    }

    /// `0172` criterion 48: the threshold in millimetres (clamped to 0.001 to 1000).
    pub fn small_paths_set_threshold(&mut self, millimetres: f64) {
        self.session.small_paths_set_threshold(millimetres);
    }

    /// What the bar shows now.
    pub fn small_paths_state(&mut self) -> SmallPathsStateView {
        let state = self.session.small_paths_state();
        SmallPathsStateView {
            open: state.open,
            threshold_mm: state.threshold_mm,
            removed: saturating_u32(state.removed),
            total: saturating_u32(state.total),
            locked_or_hidden: saturating_u32(state.locked_or_hidden),
            groups_emptied: saturating_u32(state.groups_emptied),
        }
    }

    /// `0172` criterion 55: writes the removal as one step and closes the bar.
    pub fn small_paths_apply(&mut self) -> SmallPathsAppliedView {
        let outcome = self.session.small_paths_apply();
        SmallPathsAppliedView {
            applied: outcome.applied,
            locked_or_hidden: saturating_u32(outcome.locked_or_hidden),
            groups_emptied: saturating_u32(outcome.groups_emptied),
        }
    }

    /// The node-kind conversion actions: `"corner"`, `"symmetric"` or
    /// `"asymmetric"` (`specs/0006-path-merge-split-and-node-types/
    /// specification.md` acceptance criteria 1, 2, 4, 5, 16).
    ///
    /// # Errors
    /// A `JsValue` if `kind` is none of those.
    pub fn convert_selected(&mut self, kind: &str) -> Result<(), JsValue> {
        self.session.convert_selected(kind_from_str(kind)?);
        Ok(())
    }

    /// Acceptance criterion 14's "make line".
    pub fn make_line(&mut self) {
        self.session.make_line();
    }

    /// Acceptance criterion 14's "make curve".
    pub fn make_curve(&mut self) {
        self.session.make_curve();
    }

    /// Acceptance criteria 8-11: the "Join" toolbar/context-menu button. Returns how many
    /// outlines moved into the surviving object besides the joined one (0 when none, or nothing
    /// was joined), for the Join notice (`specs/0055-compound-path-node-editing` criterion 5 c).
    pub fn join_selected(&mut self) -> u32 {
        saturating_u32(self.session.join_selected().unwrap_or(0))
    }

    /// `0172` criterion 28: whether Reverse direction acts on the selection now.
    #[must_use]
    pub fn reverse_enabled(&self) -> bool {
        self.session.reverse_enabled()
    }

    /// `0172` criteria 29 to 33: reverses the selected paths in one step and says what it
    /// skipped (`locked`, `hidden`, `not_paths`) for the notice.
    pub fn reverse_direction(&mut self) -> ReverseResultView {
        let outcome = self.session.reverse_direction();
        ReverseResultView {
            reversed: saturating_u32(outcome.reversed),
            locked: saturating_u32(outcome.locked),
            hidden: saturating_u32(outcome.hidden),
            not_paths: saturating_u32(outcome.not_paths),
        }
    }

    /// `0172` criterion 20: whether the path direction view is on (session-only).
    #[must_use]
    pub fn show_direction(&self) -> bool {
        self.session.show_direction()
    }

    /// `0172` criterion 20: switches the path direction view; nothing is written.
    pub fn set_show_direction(&mut self, on: bool) {
        self.session.set_show_direction(on);
    }

    /// `0172` criterion 23: `[x, y]` of the start ring within 16 px of the pointer (document
    /// millimetres), or an empty list: the "Starts here" chip's anchor.
    #[must_use]
    pub fn direction_start_near(&self, x: f64, y: f64) -> Vec<f64> {
        self.session
            .direction_start_near(curvyo_document_core::Point::new(x, y))
            .map_or_else(Vec::new, |p| vec![p.x, p.y])
    }

    /// Acceptance criteria 12-15: the "Split" toolbar/context-menu
    /// button. Returns `""` (nothing split), `"path"`, `"outline_in_two"` (an open outline of a
    /// compound path became two of it) or `"outline_opened"` (a closed outline of a compound path
    /// was opened), for the Split notice (`0055` criterion 6).
    pub fn split_selected(&mut self) -> String {
        match self.session.split_selected_outcome() {
            NodeSplitOutcome::None => "",
            NodeSplitOutcome::Path => "path",
            NodeSplitOutcome::OutlineInTwo => "outline_in_two",
            NodeSplitOutcome::OutlineOpened => "outline_opened",
        }
        .to_string()
    }

    /// The contextual toolbar's "Insert node" button: splits the
    /// currently selected segment at its midpoint.
    pub fn insert_selected(&mut self) {
        self.session.insert_selected();
    }

    /// Which contextual-toolbar buttons are currently enabled
    /// (`specification.md`'s UX notes: "Buttons disable (not hide) when
    /// nothing selected/applicable").
    #[must_use]
    pub fn node_toolbar_state(&self) -> NodeToolbarState {
        self.session.node_toolbar_state().into()
    }
}
