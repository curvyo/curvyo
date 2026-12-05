# Plan for Node edit overhaul

Written 2026-12-05 against `specification.md` (Ready for slices 1 to 4), `adrs.md` (N1 to N10), ADR 0110 and
`ux-notes.md` (D1 to D8, section numbers `UX §`). Criteria are the spec's numbers (`AC n`). `R-EDIT-058` is
the requirement for the whole feature; `R-EDIT-001/013/014/016/020` are touched by slices 1 and 2.
Slice 5 is an outline only (Frage 531 decides after slice 4).

**One checkout, one branch at a time.** Slices are strictly sequential: each branch starts from `origin/main`
after the previous PR is merged (`git fetch origin && git switch -c story/<slug> origin/main`, then
`projectatlas scan`). Inside a slice, tasks run one after the other in the order given (Rust gate affected
crates only; full gate once before the push). Only docs tasks could run in parallel; none are planned.

**Model per task** (CLAUDE.md §4): `[H]` Haiku = behaviour-preserving moves, status rows, CI watching;
`[S]` Sonnet medium = session and frontend wiring, `ui-core` orchestration; `[O]` Opus medium = core logic
(geometry, document commands). Tests of tasks marked `[O]` are written by the same model first.

**Test conventions.** Unit tests next to the code in `*-core` (`#[cfg(test)]`). Session/integration tests in
`curvyo-editor-wasm/tests/<name>_0172.rs` (the tester later adds `acceptance_0172_*` files; the implementer
does not write those). Timing tests in `curvyo-editor-wasm/tests/cpu_time/` measure thread CPU time
(CLAUDE.md §5). Frontend tests are `node:test` files `frontend/tests/node_edit_*.test.ts` (run by
`npm test`). Goldens live in `tests/fixtures/node_edit/` (new folder; slices 3 and 4 only).

**Facts checked in the code (2026-12-05, `main` at `5e2279113`)**
- `lock_axis`, `Axis`, `AXIS_TIE_EPSILON_MM` (1e-12) are in `curvyo-ui-core/src/select_tool/move_drag.rs`, `pub(crate)`;
  `Axis` is re-exported from `lib.rs`. `node_tool.rs` is 2410 lines (debt entry `docs/technical-debt.md`
  "node_tool.rs is past the size limit"); `live_drag(cursor, shift)` is at line 612, `resolve_handle_pair` is
  used at line 636, `join_check`/`join_selected` at 876/907.
- `key_table.rs`: `KeyState` has no `nodes_selected`; the arrow branch (line 246) yields `KeyAction::Nudge(Arrow)`
  for Select/Offset only. `session/nudge.rs` has `nudge_selection`/`nudge_in_run` over `NudgeRun`
  (`ui-core/src/nudge.rs`: `nudge`, `nudge_with_artwork`).
- **N3 check (done): `closable_counts` counts only open outlines.** `close_path_set` drops any outline with
  `outline.closed || anchors.is_empty()` (`curvyo-ui-core/src/close_path.rs:62`), so `skipped` and
  `skipped_outlines` are "open but too short" and `closable`/`closable_outlines` "open and long enough". Hence
  "no open path" is exactly `closable + skipped + closable_outlines + skipped_outlines == 0`; **no `open` field
  is added to `ClosePathState` / `ClosePathStateView`** (`session/close_path.rs`, `wasm_pen.rs:55`). A test pins
  the zero case for a closed path, a primitive, a clone and a closed compound (AC 16).
- `path_reverse.rs` has only `reversed_anchors` (pure list reversal, no command). Frontend:
  `components/NodeToolbar.tsx`, `ClosePathGroup.tsx`, `lib/penText.ts` (`closeDimmed` at line 200).
- `geometry-core`: `cubic_fit.rs` + `cubic_fit/safe_fit.rs`, `outline_refit.rs` + `outline_refit/{crossings,ring}.rs`
  (all `pub(crate)` pieces ADR 0110 reuses). Render: `render-core/src/{move_axes,live_preview}.rs`.

---

## Slice 1: Axis lock, nudge, Close path only when open (AC 1 to 19)

Branch `story/node-move-lock-nudge`. Demo: drag a node with Shift (axis, badge, readout), drag a handle with
Shift, nudge nodes with the arrows, select a closed rectangle and see no Close path group.

**Affected:** `curvyo-ui-core` (`axis_lock.rs` new, `node_tool/axis_drag.rs` new, `node_tool/join.rs` new via move,
`node_nudge.rs` new, `select_tool/move_drag.rs`, `segment_bend.rs`, `node_tool.rs`), `curvyo-editor-wasm`
(`session/key_table.rs`, `session/nudge.rs` or new `session/node_nudge.rs`, `session/move_indicators.rs`, wasm
bindings), `curvyo-render-core` (`move_axes.rs` reuse only), `frontend` (`NodeToolbar.tsx`, `ClosePathGroup.tsx`,
`lib/penText.ts`, rail tooltip), docs.

Tasks (all sequential):
- [x] 1.1 `[H]` Behaviour-preserving move of `lock_axis`, `Axis`, `AXIS_TIE_EPSILON_MM` to
  `curvyo-ui-core/src/axis_lock.rs` (doc comment "The axis-locked displacement of every drag"); Select move and
  `segment_bend.rs` import it; `Axis` still exported. Test first: the existing `lock_axis` unit tests move with
  it and stay green unchanged. (N1; AC 1 premise, AC 8)
- [x] 1.2 `[H]` Move the Join rules out of `node_tool.rs` into `node_tool/join.rs` as the debt entry asks, so the
  new code does not grow the oversize file; tests unchanged. Update `docs/technical-debt.md` row. (N1)
- [x] 1.3 `[O]` `node_tool/axis_drag.rs`: node-drag displacement = `lock_axis` of the move from the press point
  (axis re-chosen every move, tie keeps the previous axis, no latch); all selected nodes move by the locked d;
  handles keep offsets; snap correction added after the lock with the locked component zeroed
  (`MoveDrag::resolve` pattern). `live_drag(cursor, shift)` takes Shift only after the drag threshold
  (Shift at the press stays "add to selection"). Tests first (unit): 50,50 to 80,53 gives 80,50, then to 82,90
  gives 50,90 (AC 1); handles/other nodes unchanged (AC 2); Shift at press vs on move (AC 3); snap target 0.3 mm off
  the locked row ignored (AC 5); net displacement < 1e-9 writes nothing (AC 7). (AC 1, 2, 3, 5, 7)
- [x] 1.4 `[O]` Handle drag lock (Frage 528 A): lock the handle end's displacement, then `resolve_handle_pair`
  unchanged. Test first: Symmetric node, out-handle (+10,+10) dragged with Shift to (+25,+12) gives out (+25,+10),
  in (-25,-10). (AC 4)
- [x] 1.5 `[S]` Session wiring: `Session` passes Shift (pointer move + window key events; WebKitGTK corrects at the
  next move as `0031` AC 13); draw the Select tool's origin axes, Lock badge and "Δ x, y mm" readout for node and
  handle drags through `session/move_indicators.rs` / `render-core/move_axes.rs` (no copy); all cleared on release,
  Escape and Shift up; one commit (`move_anchors` / `set_handle`) on release, Escape writes nothing; marquee and
  bend unchanged. Session test `node_axis_lock_0172.rs`: badge/axes present while locked, gone after Shift up,
  Escape, release; single history step. (AC 6, 7, 8)
- [x] 1.6 `[O]` CPU-time test `cpu_time/node_axis_lock_0172.rs`: 5000-node path, 1 node selected, scripted locked
  moves, thread CPU time per frame under 20 ms (50 fps). Written before any optimisation; fix only if red. (AC 9)
- [x] 1.7 `[S]` `ui-core/src/node_nudge.rs`: pure function returning the `move_anchors` moves or the "too far"
  refusal, reading the `0044` distances (1 mm, 10 mm) and the 1e7 mm bound from `nudge.rs` (no copied constants);
  handles go with nodes; compound-path outline nodes work (AC 12). Tests first: right/down signs, Shift 10 mm,
  ±1e7 refusal gives no move, a selected segment or handle only gives nothing. (AC 10, 12, 13)
- [x] 1.8 `[S]` `key_table.rs`: `KeyState.nodes_selected`; `KeyAction::NudgeNodes(Arrow)` in the Node tool with the
  Select gate and modifier rule (Ctrl/Alt/Cmd not consumed); Node tool, no node selected: `Ignore`, objects do not
  move; Select/Offset branch untouched. Session `node_nudge` uses `NudgeRun` so a held key is one step, each
  auto-repeat moves again; the "Δ 3.0, 0.0 mm" readout and the "Too far from the document..." notice as the
  Select nudge. Unit tests in `key_table.rs` (gate truth table) and session test `node_nudge_0172.rs` (one step per
  held key, compound outline, no-node case, Select tool unchanged). (AC 10 to 15)
- [x] 1.9 `[S]` Close path: `closePathShown(state)` in `lib/penText.ts` (sum of the four counts > 0, per the N3
  check above); `NodeToolbar.tsx` renders `ClosePathGroup` only when shown and puts it **last** in the bar, its
  leading divider part of the group; no `hidden`/placeholder. Focus rule (UX §3): a keyboard press
  (`event.detail === 0`) sets a flag, `NodeToolbar` focuses the last button of its context bar in a layout effect
  when the group unmounts; mouse keeps today's rule. Rail tooltip second line per criterion 19 / UX §11. Frontend
  tests first in `frontend/tests/node_edit_close_path.test.ts`: `closePathShown` for all-zero, 2-node open (shown,
  `closeDimmed` true), 3-node open, closed plus open mix; render test (existing test helper) that the group is
  absent for a closed rectangle path, an ellipse primitive, a closed compound. Rust: unit test in
  `close_path.rs` that closed outlines never reach the counts (pins the N3 fact). (AC 16 to 19)
- [x] 1.10 `[S]` Docs: `docs/design-system.md` rows (UX §14 slice 1 items: Close path group moved last,
  "Bend readout and badge" shared, Node rail tooltip, shortcut rows "Keep a node or handle drag on one axis" and
  "Nudge nodes"); spec criterion 1 wording (cite `lock_axis`) and criterion 32 are the PO's, not mine.

**Risks:** Shift key delivery on WebKitGTK (no key-up) is the known `0031` workaround; reuse, test the correction.
Moving `lock_axis` touches the Select tool, so 1.1 runs its tests first. `node_tool.rs` stays over 500 lines; 1.2
reduces it, the PR states the remaining debt.
**Gate:** `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --message-format=short -- -D warnings`;
`cargo nextest run --workspace --status-level fail`; `RUSTDOCFLAGS="-D warnings" cargo doc -q --workspace --no-deps`;
`cd frontend && npm run build:wasm && npx tsc -b --noEmit && npm test && npx oxlint`. During work only
`-p curvyo-ui-core -p curvyo-editor-wasm`. No dependency, no `format_version` change. Browser check (one agent):
Shift drag and arrows in the Node tool, Close path absent on a closed shape.

## Slice 2: Direction view and Reverse (AC 20 to 33)

Branch `story/node-direction-reverse`. Demo: toggle "Show path direction" (arrows, start ring, end bar, "Starts
here" chip) in the Node and Select tools; Reverse direction on paths, compound paths, with markers/tabs/width
stops following as specified; Ctrl+Z restores.

**Affected:** `curvyo-document-core` (`path_reverse.rs`: `reverse_outlines`; `width_profile.rs`, `own_tabs.rs`,
`own_entries.rs` read), `curvyo-ui-core` (`reverse_plan.rs` new: selection walk, skips and counts),
`curvyo-render-core` (`direction_marks.rs` new), `curvyo-editor-wasm` (session `show_direction`, wasm bindings,
context menu), `frontend` (`NodeToolbar.tsx` Direction group, Select bar groups, `lib/nodeEditText.ts` new,
`--direction-mark` token), docs.

Tasks:
- [x] 2.1 `[O]` `Document::reverse_outlines(&[(NodeId, Vec<u32>)])`, one commit `reverse_paths` (N5). Tests first
  (unit, document-core): open A B C becomes C B A with kinds and handle swap staying on the same physical node
  (AC 29); closed square A B C D becomes A D C B, A first and in place (AC 30); reverse twice equals original within
  1e-12 mm, golden anchor round trip through undo (AC 33); compound: only outlines holding a selected node reverse
  when nodes are selected, all outlines otherwise, fill and relation unchanged under both fill rules (AC 31);
  shape identical within 1e-9 mm. (AC 29, 30, 31, 33)
- [x] 2.2 `[O]` Things that follow or stay (AC 32): width points `position` to `1 - position` (refused in a shared
  document as `replace_stretch` refuses); own-tab `at` and closed-outline entry `start` become `WHOLE - x`, lists
  re-sorted, damaged register left; open outline entry `direction` kept as stored. Tests first: width stops 0.1/0.9
  swap to 0.9/0.1 keeping widths; closed path with tab at 12 of 100 mm has it at 88 mm and the same plane point
  within 1e-6 mm; markers/dashes/text-on-path need no write (assert unchanged records). (AC 32)
- [x] 2.3 `[S]` `ui-core/reverse_plan.rs`: walk the selection (groups at any depth), skip and count locked/hidden
  members, non-paths; returns the outline list for 2.1. Session command `reverse_direction` (Node and Select
  tools), notice codes only when something was skipped ("1 locked path skipped", Rust sends code and count).
  Session test `node_reverse_0172.rs`: atomic one step for many paths, primitives only gives no write and
  disabled state, Ctrl+Z. (AC 28, 29, 33)
- [x] 2.4 `[O]` `render-core/direction_marks.rs`, pure: arrow placement rules UX §5.2 (one per segment at least
  24 px at its arc-length midpoint; runs of short segments every 96 px starting 48 px in, runs under 48 px none;
  long segment with off-screen midpoint gets its arrow at the middle of its visible part); 400-arrow cap nearest the
  viewport centre; 26 px start ring (2 px), 26 x 3 px end bar for open paths only; chevron 10 px; flatten by
  `lyon` to 0.25 px. Tests first: three 100 mm segments at 100 % give three arrows first to last; zoomed so
  midpoints are off screen gives one per visible part; 300 nodes of 0.5 mm give about one arrow per 96 px;
  compound has own ring per outline; cap keeps start marks. (AC 21, 22, 24, 26)
- [x] 2.5 `[S]` Session: `show_direction` flag (default false, not in the document, settings or sync, reset on
  restart, N4); feeds the editing set (Node) or selected paths (Select) to `direction_marks`; follows live drag,
  bend and nudge in the same frame; independent of stroke markers (`0018`); hidden while an operation bar is open
  (slice 3). Draw order per UX §5.1. 600 ms "Starts here" chip within 16 px of a start ring (hint-chip surface,
  never during a drag). Session test `node_direction_view_0172.rs`: flag off at a fresh session, no history step,
  no document diff after toggling. (AC 20, 23, 25, 27)
- [x] 2.6 `[O]` CPU-time test `cpu_time/node_direction_marks_0172.rs`: 5000-node path pan frames under 20 ms
  thread CPU. (AC 24)
- [x] 2.7 `[S]` Frontend: Direction group (Show path direction `Navigation2`, `aria-pressed`; Reverse direction
  `ArrowRightLeft`, dimmed `aria-disabled` with "Select a path.") in the Node bar position 3 and the Select bar when
  the selection has a path; context menu entries (UX §2.2, no toggle in the menu); `lib/nodeEditText.ts` for notice
  sentences; `--direction-mark` token. Vitest-style tests `frontend/tests/node_edit_direction.test.ts`: enabled
  rules, text/plural helpers. The Pen window gets the Direction group only. (AC 20, 28)
- [x] 2.8 `[S]` Docs: design-system rows "Direction marks", "Starts here chip", token row; spec criterion 32 gets
  the tabs/entry sentence (PO). `docs/technical-debt.md`: no new entry in this slice.

**Risks:** the entry/tab record registers (own_tabs/own_entries) have shared-document and damaged-register
cases; copy `replace_stretch`'s refusals exactly. Arrow density rules are Proposals; keep constants in one
`const` block so the demo veto is a one-line change. Draw order versus existing overlays (nodes on top).
**Gate:** full gate as slice 1. Golden/round-trip: anchors golden in `curvyo-document-core/tests/` (undo
round trip). Browser check: toggle at three zoom levels, Reverse on a compound path with a hole.

## Slice 3: Simplify and Remove small paths (AC 34 to 60)

Two PRs on two branches in this order (the spec allows two when it grows): **3a** `story/node-simplify`
(AC 34 to 46, 57 to 60 for Simplify) then **3b** `story/node-remove-small-paths` (AC 47 to 56, 57 to 60 for it).
3a builds the shared bar shell and the preview slot; 3b reuses them. ADR 0110 gets its number reserved and
status set to Accepted on 3a's branch (docs commit, architect).

### 3a Simplify (`story/node-simplify`)
Demo: select a traced path, Ctrl+L or the Simplify button, move the Tolerance, see old black outline plus the new
hollow outline with 4 px nodes and "Nodes 240 to 38, Max deviation 0.070 mm", Apply (one step "Simplify"), Cancel.

**Affected:** `curvyo-geometry-core` (`node_turn.rs`, `path_simplify.rs` new; `outline_refit/crossings.rs` gains a
per-ring `closed` flag, `refit_outlines` passes `true`; `cubic_fit` items stay `pub(crate)`), `curvyo-ui-core`
(`path_simplify_plan.rs` new), `curvyo-document-core` (`rewrite_outlines`, `OutlineRewrite`, `NewAnchor` reuse),
`curvyo-render-core` (`live_preview` reuse, node squares), `curvyo-editor-wasm` (`PathPreview` slot, key table
`preview_open`, history panel refusal, stepped export), `frontend` (`SimplifyBar.tsx` new, `OperationBar` shell,
`lib/nodeEditText.ts`), `tests/fixtures/node_edit/`.

Tasks:
- [x] 3a.1 `[O]` `geometry-core/node_turn.rs`: turning angle of a node (zero handle takes the chord), `is_corner(angle)`.
  Tests first: right angle, straight pass, 34.9 vs 35 degrees, zero-length handle. (AC 38)
- [x] 3a.2 (as built: `step(budget)` counts source segments, fit fractions 0.8/0.45/0.25, see the ADR 0110 amendment) `[O]` `path_simplify.rs`: `SimplifyJob { new, step(units), finish }` and `simplify_outlines` (ADR 0110
  decision 2: cut at corners/ends/closed first node, `fit_piece_between` at 0.9 tol, two-way check, cut and refit up
  to three times else keep the original nodes, 2000-point run cap, crossing/turn/area guard reusing
  `crossing_nodes`). Source index per output node for kept ids. Tests first (unit): circle r=50 mm of 200 segments at
  0.05 mm gives at most 8 nodes; rectangle with 10 collinear nodes per side gives exactly 4; 1000 collinear nodes give
  2; star 5 corners + 20 mid nodes keeps the 5 corners within 1e-9 mm and at most 10 nodes; open ends and a closed
  path's first node unmoved; node count never rises, else `Unchanged` byte-identical; Hausdorff at most tolerance
  + 1e-6 mm measured on both flattened to 0.001 mm; step budget independence (result the same for budgets 1 and
  unlimited). (AC 36 to 41)
- [x] 3a.3 (`PathRewrite`/`OutlineRewrite`, no width profile field) `[O]` `Document::rewrite_outlines(&[OutlineRewrite], label)` (ADR 0110 decision 7): check everything
  before the first write, keep surviving ids, delete/insert, one commit, id/style/transform/name/stack place unchanged,
  refusals as `replace_stretch`, kinds Corner/Asymmetric. Tests first: ids of kept nodes stable, one undo step restores
  anchors and kinds exactly, refusal leaves the document untouched, width points keep fractions. (AC 40, 43)
- [x] 3a.4 `[S]` `ui-core/path_simplify_plan.rs`: selection walk (groups, compound outlines refit separately; skip and
  count locked, hidden, primitives, clones, text, images, code, generated), mint ids, build `OutlineRewrite`s,
  counts "unchanged"/"skipped". Test first on a document with a group + compound + primitive + locked path. (AC 41, 42)
- [x] 3a.5 (Ctrl+Z, Escape, arrows and Delete are handled in `path_preview_key`/`history_key`, not in `KeyState`) `[S]` Session `PathPreview` slot (N8): holds job, options, document version, rewrites, numbers; stepped
  export (about 8 ms CPU budget) called per animation frame; no document write until Apply; Apply commits one
  `rewrite_outlines` "Simplify" (rebuilds without writing if the version moved); dropped on Cancel/Escape/tool change/
  selection change/Undo/Redo; key table `preview_open` consumes Ctrl+Z/Ctrl+Shift+Z and the history panel refuses
  undo/redo; arrow keys and node/handle/segment presses do nothing while open. Node selection cleared on Apply.
  Session test `node_simplify_0172.rs`: no write before Apply, one step after, Cancel/Escape/undo write nothing,
  version change no-write rebuild, "unchanged" counts. (AC 43 to 45, 59, 60, 78 for this bar)
- [x] 3a.6 (5000 nodes about 15 to 21 ms; 100000 nodes steps about 1 ms; see the report for the last step) `[O]` CPU-time tests `cpu_time/node_simplify_0172.rs`: 5000 nodes Apply and each refresh 200 ms or less;
  100000 nodes: every stepped call under one frame, cancel responsive; native and wasm paths. (AC 45)
- [x] 3a.7 `[S]` Render: old outline black, new outline as Live preview outline (1.5 px `--preview-new`, white casing
  over fill), 4 px node squares; editing-set nodes/handles/direction marks not drawn while the bar is open. (AC 46)
- [~] 3a.8 (built; the browser check of Ctrl+L in Chrome, Firefox and Safari is not done; the field is in mm, not the display unit) `[S]` Frontend: shared `OperationBar` shell (UX §6.1: replaces tool bar, focus rules, Enter/Ctrl+Enter/
  Escape, busy Apply, debounced `role="status"`), `SimplifyBar` (Tolerance value field, default 0.1 mm stored in mm,
  range 0.001 to 10, log track, readout "Nodes 240 to 38" / "Max deviation 0.070 mm" / "2 unchanged"), the Reduce group
  (Simplify… `Waypoints`) in Node and Select bar, context menu items, Ctrl+L chord at canvas scope with
  `preventDefault` (ignored in text fields, text edit, drag, chip open, repeat); notices only for skipped/unchanged.
  Tests first in `frontend/tests/node_edit_simplify.test.ts`: tolerance clamp and "limited" tag, readout formatting,
  notice sentence builder, Ctrl+L gate. **Browser check (Chrome, Firefox, Safari/Cmd+L) that Ctrl+L reaches the
  page**; where a browser keeps it, button and context menu remain (documented in the PR). (AC 34, 35, 44)
- [x] 3a.9 (goldens `*.simplify_0.05.golden` next to the SVGs in `tests/fixtures/node_edit/`) `[S]` Fixtures + golden: `tests/fixtures/node_edit/{circle_200,rounded_rect_120,trace_s_300,heart_80}.svg`
  (reused by slice 4); a golden of `simplify_outlines` output for each at 0.05 mm (anchors, within 1e-9 mm). (AC 36, 58)
- [x] 3a.10 `[S]` Docs: ADR 0110 number/status, `docs/adr/index.md` (already modified in the working tree; merge, not
  overwrite), design-system rows "Operation bar", "Simplify bar", shortcut "Simplify (Ctrl+L)", requirements row.

### 3b Remove small paths (`story/node-remove-small-paths`)
Demo: Ctrl+A, Remove small paths, Smaller than 0.5 mm: specks drawn at 35 % with a hollow outline, "Removes 14 of
212 paths", Apply, Ctrl+Z restores them in place.

**Affected:** `curvyo-ui-core` (`small_paths.rs` new), `curvyo-document-core` (`remove_small_paths`,
`renumber_outline_records` crate-private), `curvyo-editor-wasm` (preview, notice codes), `frontend`
(`RemoveSmallPathsBar.tsx`, Reduce group), docs (`technical-debt.md`: Join/Split do not renumber `tabs.`/`entry.`
records).

Tasks:
- [x] 3b.1 `[O]` `small_paths.rs`: world bbox by `kurbo` true extent after all transforms; diagonal measure;
  per outline of a compound path; groups by members (never removed for size, empty group removed); primitives by
  their drawing outline; skip text/images/code/generated/fixtures/guides/clones; locked/hidden skipped and counted
  (`0050` rules). Tests first: 0.3 and 0.4 mm squares and a 200 mm line at 0.5 mm: only the first goes; diagonal equal
  to the threshold within 1e-9 mm stays (strict); single-node path goes at any threshold; compound with all outlines
  small removes the object; one outline left stays compound. (AC 49 to 54, 56)
- [x] 3b.2 `[O]` `Document::remove_small_paths(&SmallPathRemoval)`: one commit, stack positions and groups restored
  by one undo; renumber text carriers (`renumber_carried_outlines`) and the `tabs.`/`entry.` outline references
  (`renumber_outline_records`, references to dropped outlines removed). Tests first: undo restores exactly; carriers
  and tab/entry records of a compound after dropping outline 1 point at the right outlines. (AC 51, 55)
- [x] 3b.3 (own slot `small_paths` beside `simplify`, shared key/close helpers; no job, the plan is computed per threshold change) `[S]` Session: preview slot for the removal set, preview colours (35 % original + 1.5 px
  `--preview-new`), nothing on an empty selection (button dimmed "Select objects, or Select all (Ctrl+A) first."), selection
  after Apply = survivors, notices only for skipped/empty group. Session test `node_remove_small_0172.rs`. (AC 47, 50, 55, 59)
- [x] 3b.4 `[S]` Frontend `RemoveSmallPathsBar` (Smaller than, default 0.5 mm, range 0.001 to 1000, log track,
  readout "Removes 14 of 212 paths", "3 locked or hidden skipped", "Nothing smaller than 0.500 mm"), Reduce group
  button (`BrushCleaning`) in Node and Select bar, history label. Tests `frontend/tests/node_edit_small_paths.test.ts`.
  (AC 47, 48, 60)
- [x] 3b.5 `[H]` Docs rows and debt entry; spec status for slice 3.

**Risks (slice 3):** (a) fit quality gate "both-ways within tolerance" can leave more nodes than the circle test expects:
tune the cut rule, never the test. (b) `crossing_nodes` signature change touches `outline_refit`; its goldens must stay
unchanged (run the blob/merge and brush tests after 3a.2). (c) Ctrl+L in browsers. (d) CPU time on wasm vs native.
(e) no `format_version` change expected (AC 57); verify with the format snapshot test in the gate.
**Gate:** full gate for each PR; extra: `cargo test -p curvyo-geometry-core outline_refit` and the pencil/blob goldens
after 3a.2; nightly profile not needed (no test over 10 s; check 3a.6 duration).

## Slice 4: Smart simplify (AC 61 to 80)

Branch `story/node-smart-simplify`. Demo: Smart simplify bar, Amount slider 30 % default, Nodes field, Keep corners
and Angle, readout with real max deviation and "Reaches 40 nodes"; subset-stable slider; Apply one step.

**Affected:** `curvyo-geometry-core` (`path_reduce/{mod,job,order,span_fit}.rs`, `libm` already in the workspace per
ADR 0029), `curvyo-ui-core` (`path_reduce_plan.rs`), `curvyo-editor-wasm` (`PathPreview` order variant, slider
replay), `frontend` (`SmartSimplifyBar.tsx`), `tests/fixtures/node_edit/` goldens.

Tasks:
- [x] 4.1 `[O]` `span_fit.rs`: single cubic through p and q with fixed end tangents, least-squares arm lengths on chord
  parameters, two Newton passes, fallback to a third of the chord; libm only. Tests first: exact for a cubic source;
  degenerate arms fall back; deterministic bytes across two runs. (AC 74 premise)
- [x] 4.2 (as built: one order per path, see the ADR 0110 amendment; 6000 segment cap per removal) `[O]` `ReductionJob`/`ReductionOrder` (ADR 0110 decisions 3, 4, 5): deviation-area cost with 8 samples per
  original segment, heap key `(class, cost, original index)` with `total_cmp`, lazy deletion by generation, re-cost of
  two neighbours, crossing check on a span grid (blocked nodes re-costed), floors 2/3, `reachable()`, `outlines_at(k)`,
  `corners_removed(k)`. Tests first: ten amounts from 10 % to reachable maximum, survivor ids nested (AC 65); star with
  5 corners and 20 mid nodes keeps corners at any amount leaving 5 or more nodes, at 3 nodes corners go cheapest first
  and the count is reported (AC 66); Keep corners off ranks by cost only (AC 67); 12-corner polygon at 35 vs 25
  degrees (AC 79); 3-node and 4-node paths (AC 76); open ends and closed first node fixed, count only falls (AC 70);
  no `HashMap` iteration (grep in review). (AC 62, 65 to 67, 70, 76, 79)
- [x] 4.3 (AC 69 holds on the rounded rectangle only: data in the spec under criterion 69) `[O]` Readout metrics: per-stretch two-sided max deviation (flattened to 0.001 mm), worst over the
  selection, never below the whole-outline Hausdorff (test asserts `readout >= hausdorff - 1e-9`). Fixture comparison
  test: for the four fixtures at equal node counts, area difference of smart is at most that of Simplify (AC 69); if a
  fixture cannot hold, the test records which and the PR says why. Golden anchors of each fixture at 30 % and 60 %
  (1e-9 mm). (AC 68, 69)
- [x] 4.4 (`tests/path_reduce_wasm_0172.rs`, run on wasm32 with `wasm-bindgen-test-runner`) `[O]` Cross-target determinism: native test and the wasm test (existing wasm test harness) compare anchors
  and node order within 1e-9 mm on the fixtures. (AC 74)
- [x] 4.5 (`reduce_plan` in `path_reduce_plan.rs`, on `SimplifyInput`) `[S]` `ui-core/path_reduce_plan.rs`: selection walk as 3a.4, per-path rule n - round(n x / 100) with floors,
  Nodes field mapping (single path exact N; several total read-only), builds `OutlineRewrite`s with kinds Corner/
  Asymmetric. Reuses 3a.3's `rewrite_outlines` label "Smart simplify". Unit tests: amount to count rounding, N to
  amount, 0 % "Nothing to do", compound/group/locked/primitive rules. (AC 61 to 63, 71, 73)
- [x] 4.6 (`session/smart_preview.rs`; selection change closes the bar by the shared validate) `[S]` Session: order built once on bar open (stepped job, "Working..." and busy Apply, cancellable), the
  slider replays a prefix; Keep corners/Angle changes rebuild the order; selection change closes the bar; Undo/Redo
  consumed as in 3a.5; only surviving nodes drawn (removed ones not shown). Session test `node_smart_simplify_0172.rs`.
  (AC 64, 72, 73, 77, 78)
- [x] 4.7 (5000 nodes: order 110 ms, a slider move under 0.2 ms; 200 x 100: 205 ms; 100000 nodes: worst step 9 ms) `[O]` CPU-time tests `cpu_time/node_smart_simplify_0172.rs`: order 500 ms or less for 5000 nodes, slider
  replay 50 ms or less per move, 200 paths x 100 nodes open in 2 s or less and cancellable. (AC 64, 75)
- [x] 4.8 `[S]` Frontend `SmartSimplifyBar`: Amount (percent, slider 0 to 100, default 30), Nodes, Keep corners
  toggle (`Square`), Angle (5 to 90, default 35, only when Keep corners), readouts "Nodes 240 to 168", "Max deviation
  0.120 mm", "Reaches 40 nodes", "2 corners had to be removed.", "Too few nodes to reduce.", "All nodes are corners at
  25°."; Reduce group button `Gauge`. Tests `frontend/tests/node_edit_smart_simplify.test.ts`: field sync, snapping on
  4-node path, readout strings. (AC 61, 63, 68, 76, 79)
- [x] 4.9 (no dependency change; `cargo deny` not run by the implementer, the lead runs the gate) `[H]` Verify AC 80: `cargo deny check` and `git diff --stat -- '*Cargo.toml' Cargo.lock` show no dependency
  change (`libm` already present); docs rows "Smart simplify bar"; spec Done rows.

**Risks:** determinism across wasm/native (libm everywhere, explicit `mul_add`); AC 69 may fail for one fixture
(say which in the PR); heap re-costing complexity for 100000 nodes (stepped job, test in 4.7); reachable maximum
below 100 % must be visible in the bar. **Gate:** full gate + `cargo deny check` + wasm build of `geometry-core`.

## Slice 5 (outline only, starts after Frage 531)
5a typed X/Y fields and Tab/Shift+Tab (`move_anchors`, session selection; AC 81 to 84), 5b Divide into n, Ctrl+Delete
shape keeping (`span_fit` from 4.1), Clean up with `rewrite_outlines` and a DXF/SVG duplicate-node golden in
`tests/fixtures/node_edit/` (AC 85 to 89), 5c Corner radius bar with chamfer switch (AC 90 to 94). One PR each, Sonnet
for wiring, Opus for geometry; a full plan is written after Frage 531 and the demo of slice 4.

## Validation beyond the tester
Goldens in `tests/fixtures/node_edit/` (slices 3, 4); native/wasm determinism test (4.4); CPU-time tests for AC 9, 24,
45, 64, 75; browser check of Shift, arrows, Ctrl+L and the direction view by one agent driving one browser.
No new crate, dependency or `format_version` change in slices 1 to 4 (N9, ADR 0110 decision 10).
