# ADRs for the node edit overhaul

Status: Proposed 2026-12-05 (architect), slice 5 notes N11 to N22 added 2026-12-06; written against the Draft `specification.md` of 2026-12-05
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
- **N10 Slice 5 (direction only).** Superseded by the slice 5 notes N11 to N22 below.

## Slice 5 decisions (dated notes, 2026-12-06)

Written against `ae9ebbe9e` (slices 1 to 4 merged, PR #588) and the Specified slice 5 (criteria 81
to 98, Interplay, Frage 550). **No new crate, no new dependency, no `format_version` change, no new
ADR**: every write is an existing command or `rewrite_outlines` over existing anchor fields; the
deviation stop is an amendment to ADR 0110 (2026-12-06). No new code goes into `node_tool.rs`
(over the size guide, `docs/technical-debt.md`).

**5a Numbers and keys**

- **N11 X/Y fields.** A pure `ui-core/src/node_position.rs` ("The shown position of the selected
  anchors and the moves that type a new one"): the centre of the world bounding box of the
  selected anchors (each anchor through its path's world matrix; handles ignored), in the frame
  the cursor readout uses (`display_unit_text::format_cursor`, `0015`); and for a typed axis value
  the `move_anchors` moves, the world delta mapped into each path's local space by the inverse of
  its world matrix (as `node_tool`'s drag maps it today), so rotated and grouped paths move along
  the world axis. Parsing is `display_unit_text::parse_length` (number with point or comma, a
  `mm`/`cm`/`in` suffix in any case), the range +-1e7 mm checked there. "Typed minus shown": a text
  equal to the shown (3-decimal) text records nothing; any other value moves the **exact** centre
  onto the typed value. One `move_anchors` commit, history name "Move nodes" (as the nudge). The
  session exports one state (`x`, `y` texts, `enabled`) and one setter; TypeScript keeps no
  number logic.
- **N12 Tab order and the key table gate.** `tab_action` in `key_table.rs` gains a Node branch:
  `tool == Node`, not `dom_blocked` (the `0044` gate: any text field or bar), no `button_held`,
  no `operation_in_flight`, no `entry_open`, no Ctrl or Alt, and a new `KeyState` fact
  `node_editing` (the editing set has a path) give `KeyAction::StepNode(Direction)` (Shift is
  back; repeats allowed); otherwise `Ignore` as today. The session answers `Consumed` when the step
  selected a node or sat at an open end, `Ignored` when there was nothing to walk (criterion 83:
  Tab then leaves the canvas). The walk is a pure `ui-core/src/node_tab.rs` ("The node Tab and
  Shift+Tab select next"). The **active node** becomes an explicit `NodeSelection::active` (a
  click and Tab set it to their node; a marquee sets it to its selected node with the lowest
  stored index; it is cleared when it leaves the selection), not the last entry of the ordered
  pairs, because Join's "first selected" rule owns that order. The pan is a pure
  `reveal_pan(screen point, canvas size, 24 px)` in `ui-core/src/viewport/`: the smallest
  delta, zero when inside; the session's `reveal_point` (centres) stays for its own callers.

**5b Insert, delete, clean up**

- **N13 Divide into.** Geometry in a new `geometry-core/src/segment_divide.rs` ("The equal
  arc-length split of one cubic segment"): the parameters `t_i` where the arc length from the
  start is `i L / n` (kurbo `arclen` and `inv_arclen` at an accuracy of `1e-9 L`), and the pieces as
  `CubicBez::subsegment(t_(i-1)..t_i)` of the **original** cubic (de Casteljau, so the outline is
  unchanged to rounding; no cumulative re-splitting). A straight segment (both handles zero or on
  the chord within 1e-9 mm) is split linearly and the new nodes are Corner; on a curve they are
  Asymmetric. `ui-core/src/node_divide_plan.rs` reads the selected segments (a selected segment, or
  consecutive selected nodes of one outline), mints ids, shortens the neighbours' handles and
  builds `PathRewrite`s; one `rewrite_outlines` commit `insert_nodes` ("Insert nodes").
- **N14 Ctrl+Delete (Delete, keep shape).** One cubic per joined run, not `fit_piece`:
  `fit_piece` may return several cubics (new nodes), the criterion removes nodes. New
  `geometry-core/src/run_refit.rs` ("The cubic that replaces a run of deleted nodes"): samples the
  original stretch p..q at 8 points per source segment as `path_reduce` does, fits with
  `path_reduce::span_fit` (made `pub(crate)`) with p's outgoing and q's incoming tangent of
  **their own handles** (zero handle: the chord rule of `node_turn`), so the segments beyond p and
  q are untouched, and returns the new handles of p and q and the deviation. The deviation is
  `ReductionJob::deviation`, moved behaviour-preserving to a free `pub(crate)
  path_reduce::stretch_deviation` (first commit), so Ctrl+Delete and the Smart readout use one
  two-sided, upper-bound measure (flattened 0.001 mm, +0.002 mm). The notice fires above 0.05 mm
  with that number. Node ids: every surviving node keeps its id; only p's out-handle and q's
  in-handle change (`rewrite_outlines` writes only changed fields). Plan in
  `ui-core/src/node_keep_shape_delete.rs`; one commit `delete_keep_shape` ("Delete nodes, keep
  shape"); below the floor (2 open, 3 closed) it refuses for the whole delete. A closed outline's
  first node may go here (the delete is the maker's), unlike simplify.
- **N15 Clean up.** Detection is geometry in `geometry-core/src/node_cleanup.rs` ("The duplicate
  nodes, zero-length segments and stray points of an outline"): squared distances against
  `0.001 mm`^2 (no `sqrt` in the decision), a run measured to its **first** node, the closed wrap
  included, an open outline's end node never merged away; merging stops at the floor (an outline
  that would drop below 2 or 3 distinct nodes is a stray if all its nodes are within 0.001 mm of
  one another, otherwise it keeps one duplicate). Writing needs node rewrites **and** removal of
  stray paths and stray outlines of compound paths in **one** step, so a new
  `document-core/src/path_clean_up.rs` adds `Document::clean_up_paths(&[PathRewrite],
  &SmallPathRemoval)`, one commit `clean_up_paths`: it checks both before the first write, writes
  the rewrites first (outline numbers still valid), then drops outlines and objects through the
  same crate-private `drop_outlines` / `renumber_outline_records` as `remove_small_paths` (both
  commands are split into an uncommitted half and their committing wrapper, behaviour-preserving).
  Plan and counts in `ui-core/src/clean_up_plan.rs` (walk and skip rules of `small_paths.rs`). The
  "second Clean up changes nothing" rule is a property test on the geometry module.

**5c Round a corner node**

- **N16 Construction, straight neighbours (criterion 90 confirmed).** Interior angle `a = 180 -
  node_turn` (one rule with slices 3 and 4). Trim points at `d = r / tan(a/2)` along each
  neighbour; sweep `s = 180 - a`; up to 90 degrees one cubic with arms `k = 4/3 tan(s/4) r`
  (radial error 2.7e-4 r, within 0.0003 r), from 90 to 150 degrees two cubics meeting at the arc
  midpoint (three nodes). `libm` for `tan` and `atan2`, never `std` trig.
- **N17 Curved neighbour: the G1 blend (criterion 90 confirmed with this definition).** `a` is the
  angle between the corner's arriving and leaving tangents (`node_turn` directions), `d` as above;
  each curved neighbour is trimmed at **arc length d** from the corner (`inv_arclen`, then
  `subsegment`, its outline unchanged), a straight one at `d` along it. The blend is one cubic from
  T1 to T2 whose arms lie exactly on the tangents of the trimmed neighbours at T1 and T2 (G1 by
  construction, angle error is rounding only), both arms `4/3 tan(s'/4) R` with `s'` the angle
  between those two tangents and `R = |T1 T2| / (2 sin(s'/2))`, so it is the circular arc when
  both neighbours are straight; arms on rays that do not converge (`s'` below 0.5 degrees or the
  tangents pointing apart) fall back to a third of the chord. One cubic for curved neighbours at
  any sweep up to 150 degrees (the circle accuracy is promised for straight neighbours only).
- **N18 Chamfer, limits, skips.** Chamfer: the same T1 and T2 joined by a straight segment, `d`
  typed directly. Limit: `d <= L/2` of the shorter neighbour (arc length for a curve); the radius
  is reduced to `L/2 * tan(a/2)`; below 0.001 mm the corner is skipped ("too short"). Skips: not
  kind Corner, an open end, deflection below 0.5 degrees, interior below 30 degrees. Two selected
  corners on one segment are trimmed from the original segment in one `subsegment(t1..t2)`. Ids:
  the corner's id goes to the trim point on its **leaving** neighbour (a closed outline's first
  node stays first; `rewrite_outlines` refuses reordered kept ids); T1 and a mid node are minted.
  Kinds: arc nodes Asymmetric; chamfer trim nodes Corner (they are corners, see PO note).
  Width points keep their fractions (ADR 0110 amendment 3a). Geometry in
  `geometry-core/src/corner_round.rs` ("The rounded or chamfered replacement of corner nodes of an
  outline", public), plan in `ui-core/src/corner_round_plan.rs`, one `rewrite_outlines` commit
  `round_corners` or `chamfer_corners`.
- **N19 Preview slot.** A `session/corner_preview.rs` with a fourth `Option` beside `simplify`,
  `small_paths`, `smart`, included in `path_preview_held()` and `path_preview_close()`: that pair
  is the one slot ADR 0110 decision 8 names, so Undo refusal, history-panel refusal, the drawing of
  marks and the close-on-tool/selection rules apply unchanged. Synchronous (200 corners in 50 ms
  needs no job). Values the bars remember (criterion 96) live in one session struct beside the
  slot, not in the preview, so Cancel keeps them; nothing is stored in the file or Preferences. A
  refactor of the four fields into one enum is allowed (refactorer), not required.

**Smart stop, interplay, determinism**

- **N20 Frage 550 B: Stop at deviation. Not built (Frage 550 answered A, customer 2026-12-06); kept for the record.** ADR 0110 amendment 2026-12-06: a cut on the finished
  `ReductionOrder`, not a skip in the job: `reachable_within(limit) = index of the first removal
  whose own deviation exceeds the limit`. Every live span at a shorter prefix is one of those
  removals, so the shown deviation never exceeds the limit; the order is not rebuilt when the
  field changes (the slider stays nested across limit edits). The slider's top is
  `min(len, cut)`, and `path_reduce_plan.rs` reports which one ended it ("(deviation limit)"
  versus the crossing wording). The limit is per path: unset means 5 % of that path's world
  bounding-box diagonal; a typed value applies to every path. Option C is the same code with the
  default off; option A builds nothing.
- **N21 Interplay with `0175`: one gate, two surfaces.** The fact is the session's
  `path_preview_held()`. Keys: `KeyState` gains `preview_open`; `decide` runs the table and then
  turns any document-writing action (`Delete`, `DeleteKeepShape`, `NudgeNodes`, `Nudge`, and
  `0175`'s `Duplicate`, `Paste` when it adds them) into `Consume` while it is set, one
  `KeyAction::writes_document()` list tested in the table's tests; Undo and Redo keep their
  existing close-and-consume in `history_key`. Buttons and fields: every writing session export
  (X/Y setter, Insert nodes, Delete keep shape, Clean up, and `0175`'s paste/duplicate entry points)
  refuses when the fact is set, and the Node bar state carries `preview_open` so TypeScript dims
  them (criterion 98). Ctrl+D in the Node tool maps to the object duplicate in `0175`'s branch;
  Ctrl+Delete is a new `KeyAction::DeleteKeepShape` before the line that ignores Ctrl keys, Node
  tool only.
- **N22 Determinism.** Only Smart simplify promises identical orders (criterion 74); the deviation
  cut compares the stored deviation and the limit both rounded to 1e-9 mm, so a value at the limit
  cannot cut at a different index on desktop and wasm. Slice 5 decisions that count, skip or
  select (clean-up distance, skip angles, the radius limit, the stop index, Tab order) use
  `+ - * /`, `sqrt` and `libm` with the explicit tolerances above, never `std` trig, `hypot` or
  `kurbo::flatten` (`powf`); positions from `arclen`/`subsegment` agree within 1e-9 mm across
  platforms, which is all criteria 85 and 90 ask. No `HashMap` iteration order in any result.

## Notes for the product owner (spec wording, no decision needed)

- Criterion 1: cite `lock_axis`, not "1e-9 mm" (N1).
- Criterion 32: add tabs and entry start points staying in place (N5).
- Criteria 45 and 64: the mechanism is the stepped job in the session (ADR 0110 decisions 9), not a
  worker.
- Criterion 68: "Max deviation" is the per-stretch distance, never below the Hausdorff distance
  (ADR 0110 decision 6).
- Criteria 65 and 71: a removal that would cross is skipped in the order, so the slider may stop
  short of 100 %; the readout names the reachable node count (ADR 0110 decision 4).
- Criterion 82: no `0015` field evaluates arithmetic ("12.5+3"); they take a number with a unit
  suffix (`parse_length`). Drop the example, or arithmetic for every field is its own story (N11).
- Criterion 86: "the same cubic fit as Simplify (`fit_piece`)" should read "one cubic per joined
  run (`span_fit` of Smart simplify)", measured by the Smart readout's two-sided deviation (N14).
- Criterion 93: chamfer trim nodes are Corner, arc nodes Asymmetric (N18).
- Interplay "No document change under a preview": arrows (node and object nudge) are consumed too,
  as the rule's title says (N21, Proposal).
