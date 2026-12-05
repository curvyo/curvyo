# ADRs for the node edit overhaul

Status: Proposed 2026-12-05 (architect), written against the Draft `specification.md` of 2026-12-05
and `main` at `5e2279113` (`curvyo-geometry-core/src/{cubic_fit.rs,cubic_fit/safe_fit.rs,outline_refit.rs,
outline_refit/}`, `curvyo-document-core/src/{path_reverse.rs,path_stretch.rs,width_profile.rs,own_tabs.rs,
own_entries.rs,text_carrier.rs}`, `curvyo-ui-core/src/{node_tool.rs,select_tool/move_drag.rs,segment_bend.rs,
nudge.rs,pen_tool/freehand.rs}`, `curvyo-editor-wasm/src/session/{key_table.rs,nudge.rs,close_path.rs,
offset_view.rs}`, `curvyo-render-core/src/{live_preview.rs,move_axes.rs}`). Decisions marked
**(Proposal)** are the architect's and vetoable at the demo. **No new crate, no new dependency, no
`format_version` change** in slices 1 to 4 (and none expected in slice 5).

- [ADR 0110](../../docs/adr/0110-path-simplify-reduction-order-and-outline-rewrite.md) (new, Proposed):
  slices 3 and 4: simplify and smart reduction in `geometry-core`, the nested removal order, the
  deviation readout, the work budget, the session preview and the in-place `rewrite_outlines`
  command. Number to be reserved on `main`.
- [ADR 0095](../../docs/adr/0095-pencil-stroke-pipeline-pen-samples-to-a-fitted-centre-line-with-a-width-profile.md)
  decision 5 and amendment S2: the piece fit and its forced end tangents, reused unchanged.
- [ADR 0011](../../docs/adr/0011-workspace-and-crate-layout.md): `geometry-core` depends on
  `document-core`; so the spec's "simplify command in `document-core`" becomes geometry in
  `geometry-core`, orchestration in `ui-core`, the write in `document-core`.
- [ADR 0029](../../docs/adr/0029-live-pattern-fill.md) §5: `libm` for the bit-identical maths of the
  smart order (criterion 74).
- [ADR 0063](../../docs/adr/0063-centre-lines.md) amendment W: the worker pattern, rejected for now
  (ADR 0110 option B) and kept as the later route.
- [ADR 0001](../../docs/adr/0001-ui-framework-and-canvas-rendering.md) §5: the wasm boundary passes
  scalars and strings; the preview numbers and the direction toggle cross it that way.

## Decisions (dated notes, 2026-12-05)

- **N1 Axis lock, one function (slice 1).** `lock_axis`, `Axis` and `AXIS_TIE_EPSILON_MM` move from
  `ui-core/src/select_tool/move_drag.rs` to a new `ui-core/src/axis_lock.rs` ("The axis-locked
  displacement of every drag"); the Select move, the segment bend and the Node tool import it from
  there (a behaviour-preserving move, the slice's first commit; `Axis` stays exported from `lib.rs`).
  The node and handle lock lives in a new `ui-core/src/node_tool/axis_drag.rs`, not in
  `node_tool.rs` (past the size guide, `docs/technical-debt.md`); the slice also moves the Join rules
  out of `node_tool.rs` as that debt entry asks. Snapping under a lock follows the locked Select
  move (`MoveDrag::resolve`): the snap correction is added after the lock with its locked component
  zeroed, so only the free axis snaps (criterion 5). The handle lock (Frage 528 A) locks the
  handle end's displacement, then `resolve_handle_pair` as today. **Spec wording:** criterion 1's
  tie "within 1e-9 mm" is the function's `1e-12` today; one rule, so the criterion should cite the
  function, not a number.
- **N2 Arrow nudge routing (slice 1).** `KeyState` gains `nodes_selected: bool` (at least one node;
  a segment or a handle alone is false). In `key_table.rs` the arrow branch returns a new
  `KeyAction::NudgeNodes(Arrow)` when `tool == Node`, the same gate and modifiers as today and
  `nodes_selected`; `Ignore` in the Node tool otherwise (criterion 14), the Select/Offset branch
  unchanged. A pure `ui-core/src/node_nudge.rs` returns the `move_anchors` moves or the "too far"
  refusal (the `0044` bound and distances, read from `nudge.rs`, not copied); the session's
  `node_nudge` runs it with the existing `NudgeRun` so a held key is one step.
- **N3 Close path shown only when open (slice 1).** Hidden when the existing `ClosePathState` counts
  are all zero (`closable`, `skipped`, `closableOutlines`, `skippedOutlines`); the implementer
  confirms `skipped` counts only open paths, else the state gains `open: usize`. No logic beyond
  show/hide in TypeScript.
- **N4 Direction view is view state, not saved (slice 2).** A `show_direction` flag in the session,
  off at start, not in the document, not in app settings, not synced (rejected: a document property
  would sync to collaborators and touch the format; an app setting is a later one-line change with no
  format impact if the customer wants it to persist). Drawing is a pure `render-core/src/direction_marks.rs`
  (arrows at arc-length midpoints from the segment flattened by `lyon` to 0.25 px, the 400-arrow cap
  by distance to the viewport centre, start ring, end bar), fed by the session from the editing set.
  No new dependency (render-core has `lyon`).
- **N5 Reverse (slice 2).** New `Document::reverse_outlines(&[(NodeId, Vec<u32>)])` in `document-core`
  (pure document logic, no geometry), one commit `reverse_paths`. Per named outline: `reversed_anchors`;
  a closed outline then rotates so its old first node is first again (A B C D becomes A D C B), ids
  and kinds stay on their nodes. Width points: `position` becomes `1 - position`, ids and multipliers
  kept (refused in a shared document as `replace_stretch` refuses). Markers, dashes and text on path
  are not written: they read the direction. **Added (Proposal, spec criterion 32 should say it):** the
  operation records keyed by that outline stay at their physical place: own tab `at` and a closed
  outline's entry `start` become `WHOLE - x` (0 stays 0), tab lists re-sorted; a damaged register is
  left as it is; the entry `direction` of an open outline is kept as stored, so "as drawn" now
  follows the new direction (the reason to reverse). Locked and hidden members are skipped by the
  caller (`ui-core`), which also counts them for the notice.
- **N6 Remove small paths (slice 3).** Measure and plan in a pure `ui-core/src/small_paths.rs`
  (world bounding box by `kurbo`'s true curve extent after all transforms; primitives by their drawing
  outline; per outline of a compound path; groups by members). Write by a new
  `Document::remove_small_paths(&SmallPathRemoval { objects, outlines: Vec<(NodeId, Vec<u32>)>,
  empty_groups })`, one commit `remove_small_paths`. Dropping outlines of a compound path renumbers
  text carriers (`renumber_carried_outlines`, as Join does) **and** the `"<n>"` / `"<path>:<n>"`
  outline references of `tabs.` and `entry.` registers of that leaf (references to a dropped outline
  are removed), through one new crate-private `renumber_outline_records`. Join and Split do not do the
  latter today: new debt entry.
- **N7 Simplify and smart simplify.** ADR 0110. `ui-core` modules `path_simplify_plan.rs` and
  `path_reduce_plan.rs` walk the selection (skip and count locked, hidden, primitives, clones,
  text, images, generated objects), mint ids for new nodes, keep ids of surviving nodes, set kinds and
  build `OutlineRewrite`s. The freehand Douglas-Peucker stays the Pen's (it has no handles to keep).
- **N8 Preview, undo, popovers.** One `PathPreview` slot in the session for Simplify, Smart simplify
  and Remove small paths (ADR 0110 decision 8): no document write until Apply, one commit, one step;
  Undo/Redo refused while it exists; dropped on Cancel, Escape, tool or selection change.
- **N9 Format.** No `format_version` change: anchors, width points, existing record fields; the
  direction view is not stored.
- **N10 Slice 5 (direction only).** Typed X/Y and Tab: `move_anchors` and session selection. Divide,
  Clean up, round a corner, Ctrl+Delete: `rewrite_outlines`; the shape-keeping delete uses ADR 0110's
  `span_fit` (one cubic per joined run), not `fit_piece`; geometry in `geometry-core`. No new ADR
  expected unless a slice adds a stored field.

## Notes for the product owner (spec wording, no decision needed)

- Criterion 1: cite `lock_axis`, not "1e-9 mm" (N1).
- Criterion 32: add tabs and entry start points staying in place (N5).
- Criteria 45 and 64: the mechanism is the stepped job in the session (ADR 0110 decisions 9), not a
  worker.
- Criterion 68: "Max deviation" is the per-stretch distance, never below the Hausdorff distance
  (ADR 0110 decision 6).
- Criteria 65 and 71: a removal that would cross is skipped in the order, so the slider may stop
  short of 100 %; the readout names the reachable node count (ADR 0110 decision 4).
