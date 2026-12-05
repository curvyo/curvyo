# Plan for Node edit overhaul

Written 2026-12-05 against `specification.md` (Ready for slices 1 to 4), `adrs.md` (N1 to N10), ADR 0110 and
`ux-notes.md` (D1 to D8, section numbers `UX §`). Criteria are the spec's numbers (`AC n`). `R-EDIT-058` is
the requirement for the whole feature; `R-EDIT-001/013/014/016/020` are touched by slices 1 and 2.
Slice 5 (5a, 5b, 5c, optional 5d) is planned in full below (Frage 531 A answered 2026-12-06).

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

## Slice 5: The gaps (AC 81 to 99, Frage 531 A: 5a, 5b, 5c in this order)

Written 2026-12-06 against `specification.md` (criteria 81 to 99, Interplay, Frage 550), `adrs.md` N11 to N22 and
`ux-notes.md` 16 to 24 with D9 to D15 (`UX §` numbers). Three PRs, strictly in this order, each from `origin/main`
after the previous merge (`git fetch origin && git switch -c <branch> origin/main`, `projectatlas scan`). The
Frage 550 group (5d) is built only if the customer answers B or C; with A (the default) it is not started and
nothing else changes. Only the tester and docs tasks may overlap with nothing; **all code tasks run one after
the other in one checkout**, in the order given.

**Facts checked on `main` (2026-12-06)** (crate folders are top level, not under `crates/`)
- `curvyo-ui-core/src/node_tool.rs` is 2440 lines (debt entry in `docs/technical-debt.md`): slice 5 adds **no**
  code to it; new logic goes into new modules (`node_position.rs`, `node_tab.rs`, `node_divide_plan.rs`,
  `node_keep_shape_delete.rs`, `clean_up_plan.rs`, `corner_round_plan.rs`), only thin calls are added to it.
- `selection.rs`: `NodeSelection` wraps `SelectionKind::{None, Nodes(Vec<(NodeId, AnchorId)>), Segment}`, no
  `active` yet. `viewport.rs` is one file (with `viewport/tests.rs`); `reveal_pan` becomes `viewport/reveal.rs`.
- `session/key_table.rs`: `KeyState.nodes_selected` and `KeyAction::NudgeNodes` exist (slice 1); `tab_action`
  still acts in the Pen only; no `preview_open` fact, no `writes_document()`; Delete exists as `KeyAction::Delete`.
- `session/path_preview.rs`: `path_preview_held()` ORs `simplify`, `small_paths`, `smart` (fields in
  `session/mod.rs` lines ~666 to 905, 1043); `PathPreview` has `DEFAULT_SIMPLIFY_MM` 0.1 and `SIMPLIFY_RANGE_MM`
  in mm; `SimplifyPlan.unchanged` is a bare count (no reason per outline yet).
- `geometry-core/src/path_reduce/`: `span_fit::span_fit` is `pub`; `ReductionJob::deviation` (`job.rs:531`) is a
  private method (N14 moves it to a free `stretch_deviation`). Goldens exist in `tests/fixtures/node_edit/`
  (circle_200, heart_80, rounded_rect_120, trace_s_300: `.svg` plus `simplify_0.05`, `smart_30`, `smart_60`).
- `document-core`: `path_rewrite.rs::rewrite_outlines`, `small_path_removal.rs` (`remove_small_paths`, private
  `drop_outlines`, `renumber_outline_records`), `paths.rs::move_anchors`. `ui-core/src/small_paths.rs` holds the
  walk and skip rules Clean up reuses; `display_unit_text.rs` holds `parse_length` and the formatters.
- Frontend: `components/NodeToolbar.tsx`, `SimplifyBar.tsx`, `SmartSimplifyBar.tsx`, `RemoveSmallPathsBar.tsx`,
  hooks `useSimplify.ts`, `useSmartSimplify.ts`, `useSmallPaths.ts`, strings in `lib/nodeEditText.ts`.
- **Mismatch to settle in 5a.1:** UX §16 rounds inch to 4 decimals ("0.0039 in") but criterion 99 says "0.004 in".
  Default: the criterion wins for the test text (3 significant decimals trimmed, i.e. `format` of the existing
  display-unit helper); if the helper gives 0.0039, the test and the criterion's example are corrected by the
  lead, not weakened by the implementer (stop and report).

### 5a Position, Tab walk, display unit, findings (`story/node-position-tab`, AC 81 to 84, 95, 96, 98, 99)

Demo: the Node bar has X and Y fields (type 20, Enter: node moves, one step; several nodes move by the same
difference), Tab and Shift+Tab walk the nodes, Enter jumps into X; Simplify, Smart simplify and Remove small
paths fields use inches or cm when the document does; Simplify says "N unchanged: the area would change"; bars
reopen with the last value after Cancel.

**Affected:** `curvyo-ui-core` (`node_position.rs`, `node_tab.rs`, `viewport/reveal.rs` new; `selection.rs`,
`display_unit_text.rs`, `path_simplify_plan.rs`, `path_reduce_plan.rs`), `curvyo-editor-wasm` (`session/key_table.rs`,
`session/path_preview.rs`, `session/bar_memory.rs` new, `session/node_position.rs` new, `session/smart_preview.rs`,
`session/small_paths_preview.rs`, wasm bindings), `curvyo-geometry-core` (reason code on the simplify result only),
`frontend` (`NodeToolbar.tsx`, the three bars and hooks, `nodeEditText.ts`, new `PositionGroup.tsx`,
`useNodePosition.ts`).

Tasks (sequential):
- [ ] 5a.1 `[S]` **First task, AC 99.** Display unit in the three built bars: the session exports each length as
  display text and range in the unit and takes typed text through `parse_length`; stored values stay mm. Test first
  (`display_unit_text.rs` unit tests + `node_edit_simplify.test.ts`/`node_edit_small_paths.test.ts`): inches show
  the Simplify default "0.004 in" (see the mismatch above), typing "0.01in" gives 0.254 mm, "1,5" and "2 cm"
  parse, a value outside the range clamps and shows the limited tag; mm unchanged. (AC 99)
- [ ] 5a.2 `[S]` `session/bar_memory.rs` ("The values the operation bars reopen with"): tolerance, Smart amount and
  mode, Keep corners, Angle, Smaller than; written on every field change, read on open, kept after Apply **and**
  Cancel, never saved in the file or Preferences (N19). Test first (`node_bar_memory_0172.rs`): Smart Amount 55 %
  and Angle 20, Cancel, reopen shows 55 % and 20 with the same preview; a remembered Nodes count reopens clamped
  to the reachable range; with several paths the bar reopens in percent. Divide into and Round corners values are
  added by 5b.4 and 5c.5. (AC 96)
- [ ] 5a.3 `[S]` Simplify reason per outline: `geometry-core` returns a reason code (`AreaGuard`, `Crossing`) per
  unchanged outline; `SimplifyPlan` counts per reason; readout strings in `nodeEditText.ts` ("2 unchanged: the area
  would change", "1 unchanged: it would cross itself", one path "Unchanged: ..."); Smart readout gets "Reaches N
  nodes (crossing)" (UX 21.2). Test first: the `trace_s_300` fixture at 10 mm reports "Nodes 240 to 105" plus the
  area-guard item; the node count never exceeds the readout; goldens of slice 3 and 4 unchanged. (AC 95)
- [ ] 5a.4 `[S]` `key_table.rs`: `KeyState` gets `node_editing` and `preview_open`; new
  `KeyAction::writes_document()` list (Delete, NudgeNodes, Nudge; 5b and `0175` add theirs) turned into `Consume`
  while `preview_open`; the table's tests list every writing action. Test first: each writing key is consumed with
  a preview held and acts without; Undo/Redo unchanged (N21). (AC 98 keys)
- [ ] 5a.5 `[O]` `node_position.rs`: `shown(selection, document) -> (x, y)` centre of the world box of the selected
  anchors (handles ignored), `moves_for(axis, typed_mm)` the `move_anchors` list with the world delta mapped back by
  each path's inverse matrix; "equal to the shown text records nothing". Tests first: the numbers of AC 81 (12.5/40
  to 20/40; (10,10)+(30,50) shows 20/30, X 25 gives (15,10) and (35,50)); rotated and grouped path moves along the
  world axis; error at most 1e-9 mm; typed 1e7 + 1 refused for any node. (AC 81, 82)
- [ ] 5a.6 `[S]` `NodeSelection::active` (N12): set by click and Tab, lowest stored index for a marquee, cleared when
  it leaves the selection; Join keeps the ordered-pairs rule. Tests first in `selection.rs`; the Join tests stay
  green unchanged. (AC 83 premise)
- [ ] 5a.7 `[O]` `node_tab.rs` ("The node Tab and Shift+Tab select next") and `viewport/reveal.rs` (`reveal_pan`,
  zero inside, smallest delta that lands 24 px inside, never a zoom). Tests first: stored order on a 20-node path,
  wrap on closed, stop on open (reports "end"), never another path, nothing selected gives first of first and last
  of last, marquee start at the lowest index; `reveal_pan` for each edge and a corner. (AC 83)
- [ ] 5a.8 `[S]` Keys and session: `tab_action` Node branch (`StepNode(Direction)`, gates of N12), Enter in the Node
  tool with nodes selected focuses X (`KeyAction::FocusPosition`), Tab consumed with a button held, during a drag,
  and not under a bar (D11); session answers `Consumed`/`Ignored`; pan via `reveal_pan`; status text "Node 4 of 20".
  Test first (`node_tab_0172.rs`, driven through the key table): the table of gates (chip open, text field, bar
  open, Ctrl or Alt, repeat walks again, empty editing set leaves the canvas). (AC 83, 84, 98)
- [ ] 5a.9 `[S]` Session X/Y state (`x`, `y` texts, `enabled`, `invalid`) and setter in `session/node_position.rs`,
  one `move_anchors` commit "Move nodes", refusing under a preview (N21); wasm bindings. Test first
  (`node_position_0172.rs`): one History step, same text records nothing, "12.5+3" refused with no write (D9), Undo
  drops the typed text, a node paste or nudge refreshes the shown value. (AC 81, 82, 98)
- [ ] 5a.10 `[S]` Frontend: `PositionGroup` (X and Y inputs, 100 x 28 px, not a `ValueField`), `useNodePosition`
  (commit on Enter, Tab, outside press **before** the press acts; Escape restores and returns the focus), Node bar
  group 3 of UX 17, canvas `aria-description`, rail tooltip line, polite status region, 18 px ring on the active
  node while the walk is keyboard-driven (`curvyo-render-core`, reads `active`). Tests
  `frontend/tests/node_edit_position.test.ts`: invalid look and messages, dimmed with no node, names by unit,
  absent while a bar is open. (AC 82, 84, 98)
- [ ] 5a.11 `[S]` Keyboard-only session test: Tab, Enter, type X, Tab, type Y, Enter over 20 nodes, check each
  position (`node_keyboard_0172.rs`). (AC 84)
- [ ] 5a.12 `[H]` Docs: `docs/design-system.md` rows listed in UX 24 for 5a, spec status rows, plan checkboxes.

**Sequential:** 5a.1 first; 5a.2 and 5a.3 before 5a.10 (the same hooks); 5a.4 before 5a.8 and 5a.9; 5a.5 before
5a.9; 5a.6 and 5a.7 before 5a.8. No parallel code tasks.
**Risks:** `node_tool.rs` size (no growth); Tab is consumed only when it walks, otherwise the canvas must stay
leavable (WCAG 2.1.2, test it); focus return after Enter; `format_cursor` and X/Y must agree with the rulers.
**Gate:** full gate; CPU-time test unchanged (no new hot path); browser check by one agent (Tab, Enter, Escape).

### 5b Insert nodes, Delete keep shape, Clean up (`story/node-divide-clean-up`, AC 85 to 89, 96 and 98 for the new controls)

Demo: Divide into 3 and Insert nodes on a segment, Ctrl+Delete on an arc node keeps the arc, Clean up on an imported
file with duplicate nodes ("Nothing to clean up." on a second press).

**Affected:** `curvyo-geometry-core` (`segment_divide.rs`, `run_refit.rs`, `node_cleanup.rs` new; `path_reduce/` moves),
`curvyo-document-core` (`path_clean_up.rs` new; `small_path_removal.rs` split), `curvyo-ui-core`
(`node_divide_plan.rs`, `node_keep_shape_delete.rs`, `clean_up_plan.rs`), `curvyo-editor-wasm` (key table, session
exports), `frontend`, `tests/fixtures/node_edit/`.

- [ ] 5b.1 `[H]` Behaviour-preserving: `ReductionJob::deviation` becomes a free `pub(crate)
  path_reduce::stretch_deviation`; `span_fit` made visible to `run_refit`. Test first: all `path_reduce_*_0172` tests
  and the four goldens stay byte-identical. (N14 premise)
- [ ] 5b.2 `[H]` Behaviour-preserving: `remove_small_paths` and `drop_outlines`/`renumber_outline_records` split into an
  uncommitted half and the committing wrapper. Test first: `remove_small_paths_0172.rs` unchanged and green. (N15
  premise)
- [ ] 5b.3 `[O]` `segment_divide.rs`: parameters at equal arc length (`arclen`, `inv_arclen` at 1e-9 L), pieces by
  `subsegment` of the original cubic, straight segments split linearly. Tests first: 90 mm line into 3 gives 30 and
  60 mm within 1e-6; quarter circle into 4 gives four equal arcs within 1e-6 of the length, outline within 1e-6 mm;
  n = 2 on a curve is t = 0.5, on a line the middle; kinds Corner on a line, Asymmetric on a curve. (AC 85)
- [ ] 5b.4 `[S]` `node_divide_plan.rs` (selected segment or run of k nodes gives k-1 segments, ids minted, neighbours'
  handles shortened, new nodes selected and old selection kept) and session `insert_nodes` (one `rewrite_outlines`
  commit "Insert nodes"); Divide into value added to `bar_memory`. Test first: two segments with n = 3 add 4 nodes;
  refuses under a preview. (AC 85, 96, 98)
- [ ] 5b.5 `[O]` `run_refit.rs`: one cubic per joined run via `span_fit` and `stretch_deviation`, tangents from p's and
  q's own handles (chord rule for a zero handle), returns handles and deviation. Tests first: apex of a 5-node arc
  removed, outline within 0.05 mm; a square corner removed returns the true deviation; deterministic bytes over two
  runs. (AC 86)
- [ ] 5b.6 `[S]` `node_keep_shape_delete.rs` plan + `KeyAction::DeleteKeepShape` (Ctrl+Delete and Ctrl+Backspace,
  Cmd+Backspace on macOS, once per press, never on repeat, Node tool only, before the Ctrl-ignore line, added to
  `writes_document()`), one commit "Delete nodes, keep shape"; floors 2/3 refuse for the whole delete; notices
  ("Shape changed by up to 0.31 mm.", refusals). Test first (`node_keep_shape_delete_0172.rs`): plain Delete unchanged
  (Frage 532 A), a mixed selection deletes the others and reports "1 path kept its nodes.", a held key deletes once.
  (AC 86, 98)
- [ ] 5b.7 `[O]` `node_cleanup.rs`: runs measured to their first node (closed wrap included), zero-length segments (handles
  within 0.001 mm too), stray single-node paths, open end never merged, merging stops at the floor; squared
  distances only (N22). Tests first: chain of 5 points 0.0004 apart does not drift away; a looping curve with equal
  anchors and long handles stays; kinds, open/closed and outline within 0.001 mm; property test: a second pass
  changes nothing (seeded, no `HashMap` order). (AC 87, 88)
- [ ] 5b.8 `[O]` `document-core/src/path_clean_up.rs`: `Document::clean_up_paths(&[PathRewrite], &SmallPathRemoval)`, both
  checked before the first write, one commit `clean_up_paths`. Tests first: a compound path with a stray outline and
  a duplicate node in one step; failed check writes nothing; Undo restores both. (AC 87)
- [ ] 5b.9 `[S]` `clean_up_plan.rs` (walk and skip rules of `small_paths.rs`: compound members, group children, locked
  and hidden counted) and session `clean_up` ("Clean up", "Nothing to clean up.", skipped notice only, no success
  notice, no commit when empty). Test first: skip counts; second press makes no step. (AC 87, 88, 98)
- [ ] 5b.10 `[S]` Fixtures and golden: a DXF and an SVG with duplicate nodes in `tests/fixtures/node_edit/`
  (`duplicates.dxf`, `duplicates.svg`, `duplicates.clean_up.golden`), test
  `curvyo-editor-wasm/tests/clean_up_golden_0172.rs`: after Clean up no consecutive pair (closed: last/first)
  closer than 0.001 mm, result equals the golden (counts checked, not shown). (AC 89)
- [ ] 5b.11 `[S]` Frontend: Insert node renamed Insert nodes (`aria-disabled`, muted "Divides into 3 parts."), Divide into
  field (2 to 20, whole number, Up/Down), `SquareMinus` Delete keep shape, `CopyX` Clean up in Reduce (Node and Select
  bar, shown when the selection holds a path at any depth), context-menu entries, Node tool tooltip "Delete node
  (Delete)"; pen window unchanged. Tests `node_edit_divide_clean_up.test.ts`: field messages, dimmed reasons, absent
  under a bar. (AC 85 to 87, 98)
- [ ] 5b.12 `[H]` Docs rows (UX 24), spec rows, plan checkboxes.

**Sequential:** 5b.1 and 5b.2 first (and each before the task that uses them: 5b.5 after 5b.1, 5b.8 after 5b.2); the
rest in order; 5b.10 after 5b.9.
**Risks:** `rewrite_outlines` refuses reordered kept ids (a divide keeps all old ids); Ctrl+Backspace may be taken by
the browser outside a text field (browser check in Chrome and Firefox; Safari not available here, say so in the PR);
D13 resolved by criterion 85 (n = 2 at t = 0.5 on a curve, accepted behaviour unchanged).
**Gate:** full gate + wasm build of `geometry-core` and `document-core`; native/wasm determinism test for
`segment_divide`, `run_refit`, `node_cleanup` (as 4.4, `*_wasm_0172.rs`).

### 5c Round corners (`story/node-round-corners`, AC 90 to 94, 96, 98)

Demo: select corners, open Round corners, see the live preview, "Radius limited to 5 mm at 4 corners" on a 10 mm
square with r = 8, switch Chamfer, Apply, Undo.

**Affected:** `curvyo-geometry-core` (`corner_round.rs` new, public), `curvyo-ui-core` (`corner_round_plan.rs`),
`curvyo-editor-wasm` (`session/corner_preview.rs`, `path_preview.rs`, `bar_memory.rs`), `curvyo-render-core`
(reuses the live preview drawing), `frontend` (`RoundCornersBar.tsx`, `useRoundCorners.ts`, `NodeToolbar.tsx`).

- [ ] 5c.1 `[O]` `corner_round.rs`, straight neighbours: interior angle `180 - node_turn`, `d = r / tan(a/2)`, one cubic
  up to 90 degrees sweep, two (three nodes) up to 150, `libm` only, limit `d <= L/2` with the radius reduced to
  `L/2 tan(a/2)`. Tests first: arc within 0.0003 r of a circle at sweeps 30, 60, 90, 120, 150; 10 mm square with r = 8
  gives r = 5 at each corner; 10 x 40 rectangle gives r = 5; fitting radius under 0.001 mm skipped and counted.
  (AC 90, 91)
- [ ] 5c.2 `[O]` Curved neighbours: trim at arc length d (`inv_arclen`, `subsegment`, outline unchanged), G1 blend whose
  arms lie on the trimmed tangents, fallback to a third of the chord; two selected corners on one segment trimmed
  from the original in one `subsegment(t1..t2)`. Tests first: tangent angle error at most 0.01 degrees at both trim
  points; trimmed neighbours keep the old outline within 1e-9 mm; straight neighbours reproduce 5c.1. (AC 90)
- [ ] 5c.3 `[O]` Chamfer and skips: straight line between T1 and T2, trim nodes Corner, arc nodes Asymmetric, skips
  (not Corner, open end, deflection under 0.5 degrees, interior under 30 degrees) counted as "not corners". Tests
  first: chamfer distance d is the setback along each neighbour; each skip reason; a skipped corner stays untouched;
  native result equals the wasm result within 1e-9 mm (`corner_round_wasm_0172.rs`). (AC 92, 93)
- [ ] 5c.4 `[S]` `corner_round_plan.rs`: selection walk, ids (the corner's id to the trim point on the leaving neighbour,
  first node of a closed outline stays first, T1 and mid minted), width points keep their fractions, primitives
  skipped and counted, `rewrite_outlines` commits "Round corners" or "Chamfer corners". Tests first: ids stable,
  primitive in a mixed selection skipped and counted, compound members. (AC 90, 93, 94)
- [ ] 5c.5 `[S]` `session/corner_preview.rs` as the fourth slot (`path_preview_held`, `path_preview_close`, Undo and
  History-panel refusal, close on tool or selection change), synchronous, radius and Chamfer in `bar_memory`. Test
  first (`node_round_corners_0172.rs`): Escape writes nothing, Apply is one step, Undo closes without writing, value
  remembered after Cancel, Delete and nudge consumed under it. (AC 90, 93, 96, 98)
- [ ] 5c.6 `[O]` CPU-time test `curvyo-editor-wasm/tests/cpu_time/node_round_corners_0172.rs`: preview of 200 selected
  corners in 50 ms or less thread CPU time. (AC 90)
- [ ] 5c.7 `[S]` Frontend `RoundCornersBar` (Radius `ValueField` log track, Chamfer `Octagon` toggle relabelling the field
  "Distance", readout items of UX 20, Apply dimmed with "Nothing to round"), `Round corners…` opener `SquareRoundCorner`
  in the Nodes group and the context menu, dimmed "Select a corner node.". Tests `node_edit_round_corners.test.ts`:
  readout strings and plurals, chamfer relabel and accessible name, remembered value. (AC 90 to 93)
- [ ] 5c.8 `[H]` Optional refactorer pass (only if asked): the four preview `Option`s into one enum (N19). Docs rows (UX
  24), spec rows, plan checkboxes.

**Sequential:** 5c.1 to 5c.3 geometry before 5c.4; 5c.5 before 5c.6 and 5c.7.
**Risks:** the curved-neighbour "radius" is nominal (Proposal, vetoable at the demo); two corners on one segment;
cubic accuracy claim only for straight neighbours; `node_tool.rs` size (opener only).
**Gate:** full gate + wasm build of `geometry-core`.

### 5d Smart simplify "Stop at deviation" (`story/node-smart-stop`, AC 97; **only if Frage 550 is answered B or C**)

Default A: not started, no code, nothing in the plan is blocked by it. After B or C it runs after 5c (or earlier,
it touches only Smart simplify). B changes accepted behaviour (the default 30 % can reach less), C does not.
- [ ] 5d.1 `[O]` ADR 0110 amendment already written (N20); `reachable_within(limit)` on `ReductionOrder`, a cut on the finished
  order (no rebuild on limit change), deviations and limit rounded to 1e-9 mm (N22). Tests first: the 4-node circle of
  PR #588 with diagonal 75 mm stays at 4 nodes at 5 %, limit 0 reaches 3; slider stays nested across limit edits; the
  cut index equal on native and wasm. (AC 97)
- [ ] 5d.2 `[S]` `reduce_plan` reports which cut ended the range ("(deviation limit)" vs "(crossing)"), session field with Auto
  or Off default (B or C), per-path 5 % default and typed value for all, remembered. Test first: readout strings.
  (AC 97, 96)
- [ ] 5d.3 `[S]` Frontend "Stop at" field (UX 21.1), reset by empty text or Ctrl+Backspace. B only: the four `smart_30`
  and `smart_60` goldens are re-recorded **in this commit** and the PR names every changed anchor count; C leaves
  them unchanged. Tests `node_edit_smart_simplify.test.ts`. (AC 97)
**Risks:** B can break the AC 69 comparison on a fixture (record which). **Gate:** full gate, cross-target determinism
test extended by the limit.

## Validation beyond the tester
Goldens in `tests/fixtures/node_edit/` (slices 3, 4, 5b: duplicate-node DXF and SVG); native/wasm determinism tests (4.4, 5b, 5c, 5d: counting and selecting decisions of N22 at 1e-9 mm); CPU-time tests for AC 9, 24,
45, 64, 75, 90 (200 corners in 50 ms); property test that a second Clean up changes nothing (AC 88); browser check of Shift, arrows, Ctrl+L and the direction view by one agent driving one browser.
No new crate, dependency or `format_version` change in slices 1 to 5 (N9, ADR 0110 decision 10; `cargo deny` and a `Cargo.toml`/`Cargo.lock` diff check in the last task of each PR). Browser check (Tab, Enter, Ctrl+Backspace in Chrome and Firefox, Safari not available) by one agent driving one browser, after the tester, once per sub-slice that has keys (5a, 5b).
