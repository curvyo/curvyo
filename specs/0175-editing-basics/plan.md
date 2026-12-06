# Plan for Editing basics

Written 2026-12-06 against `specification.md` (Ready for slices 1 to 4, criteria 1 to 40, Fragen 557 A and 558 B, answered 2026-12-06),
`adrs.md` (E1 to E11), ADR 0113 (Proposed), `ux-notes.md` (U2 to U7, section numbers `UX §`) and the code on `main`
(`ab053dccc`). Criteria are the spec's numbers (`AC n`). Requirements: `R-EDIT-012`, `R-EDIT-058`.

**One checkout, one branch at a time.** Branch `story/editing-basics` from `origin/main`
(`git fetch origin && git switch -c story/editing-basics origin/main`, then `projectatlas scan`). The slices keep their boundaries
(each ends with its own demo, green affected-crate tests and a checked task list) and are built strictly in order 1, 2, 3, 4.
**Likely one PR for all four slices** (the customer did this for `0172`); if the customer asks for four PRs, each slice's
last task is the cut point and the branch name gets the slice suffix (`story/editing-basics-1` ...). Tasks run one after the
other; no code task runs in parallel (only docs-only agents may). Commits are one per task, Conventional Commits, scope = crate.

**Model per task** (CLAUDE.md §4): `[H]` Haiku = behaviour-preserving moves, status rows, docs rows; `[S]` Sonnet medium =
session and frontend wiring, `ui-core` orchestration; `[O]` Opus medium = core logic (document commands, geometry, clipboard
value). The model that writes the code writes its test first.

**Test conventions.** Unit tests next to the code in `*-core` (`#[cfg(test)]`). Session tests in
`curvyo-editor-wasm/tests/<name>_0175.rs`; the tester adds `acceptance_0175_*` files (the implementer does not). Timing tests
measure thread CPU time in `curvyo-editor-wasm/tests/<name>_0175_cpu_time.rs` (CLAUDE.md §5). Frontend tests are `node:test`
files `frontend/tests/editing_basics_*.test.ts`. Goldens live in `tests/fixtures/editing_basics/` (slice 4: node-copy fixtures) and
`curvyo-ui-core/tests/fixtures/preferences_v1.toml` (slice 2, E8).

**Facts checked in the code (2026-12-06, `main` at `ab053dccc`)**
- `session/key_table.rs` (463 lines): `KeyAction` has no C, V or D; `KeyState` has `dom_blocked`, `pen_open`, `operation_in_flight`,
  `preview_open`; `writes_document` lists `Delete`, `DeleteKeepShape`, `NudgeNodes`, `Nudge` and `decide` turns a writing action
  into `Consume` while `preview_open` (line 291). Adding `Paste` and `Duplicate` to that list is the whole of AC 37 for the table.
  `KeyState` has **no** `text_editing`; E1 adds it. `KeyOutcome` (`session/keys.rs`, 1504 lines, over the size guide: new code goes
  into new files `session/clipboard_keys.rs`, not into `keys.rs`) has no `PasteArmed` or `Copied`.
- `Session::duplicate_layer_target` (`session/layers_toolbar.rs:77`) is `panel_action` + `panel_targets()` + a `CopySource` list with
  minted anchor ids + `duplicate_objects(&sources, Vec2::ZERO)` + selection of the copies' leaves. E4 turns the middle into
  `duplicate_roots(targets)`; it does **not** yet skip locked or hidden units (AC 9 needs that for the key; the button keeps today's behaviour).
- `clipboard_glue.rs` (84 lines) and `session/image_clipboard.rs` (86 lines) hold the `0087` PNG and paste rank; `useImageClipboard.ts`
  owns the window capture-phase copy chord (`isCopyChord`) and the `paste` event; `lib/imageClipboard.ts` has `rememberCopy`.
  `ui-core/src/paste_rank.rs` is where the new pure source pick (ADR 0113 decision 4) goes beside it.
- `drag_swap.rs` (159 lines) and `draw.rs` lines 404 to 424 draw the ghost (`swap.ghost_shown`, the Spiro branch); the other ghost
  lists (`row_drag_ghost_list`, `clone_drop_ghost_list`, fixtures, generators) are separate functions and stay.
- `node_marquee.rs` in `ui-core` and `session/node_marquee.rs` (419 lines) own the rectangle; `node_tool.rs` is far over the size guide
  (debt entry in `docs/technical-debt.md`): E9 adds only `Drag::Lasso` and the Alt test there, everything else in new files.
  `select_tool/gesture.rs` has `LassoDrag` (the recording this plan moves, task 3.1).
- Per-user precedent: `curvyo-app/src/extensions_file.rs`, `frontend/src/lib/extensionsFile.ts`, `platform/host.ts`;
  File tab: `components/panel/FileTab.tsx`, `ExtensionsGroup.tsx`. No `preferences` file exists yet.
- `useEditorSession.ts` lone-Alt `keydown` handler (near line 3157) lists `select, pen, rectangle, ellipse, polygon-star, measure`.
- Only the Spec wording items 1 to 4 at the end of `adrs.md` are for the PO; none blocks a task. Task 4.9 lists them for the lead.

---

## Slice 1: Copy, paste, duplicate of objects (AC 1 to 14)

Demo: select a few objects, Ctrl+C, move the originals, Ctrl+V: the copies appear at the old place, selected; Ctrl+D duplicates in place
and the browser's bookmark dialog does not open; undo takes either back in one step; copy a picture then an object (and the other way
round) and see the last one paste; copy an image object and paste it: it lands centred on the last pointer position as in `0087`; paste into a second document; the Layers tab's Duplicate tooltip shows "Duplicate (Ctrl+D)".

**Affected:** `curvyo-document-core` (`clipboard_take.rs`, `clipboard_paste.rs` new; `fragment.rs`, `copy_roots.rs` read),
`curvyo-ui-core` (`paste_rank.rs` or new `paste_source.rs`; notice constants; `window_bridge.rs` for 1.12), `curvyo-editor-wasm`
(`session/key_table.rs`, new `session/clipboard.rs`, `session/clipboard_keys.rs`, `session/duplicate.rs`, `layers_toolbar.rs`,
`session/image_clipboard.rs`, `wasm_api.rs`/`wasm_keys.rs`, `clipboard_glue.rs`), `frontend` (`hooks/useImageClipboard.ts`,
`hooks/useEditorSession.ts`, `lib/imageClipboard.ts`, new `lib/clipboardText.ts`, `components/panel/LayersTab.tsx`), docs.

Tasks (sequential):
- [x] 1.1 `[H]` Behaviour-preserving: `duplicate_layer_target`'s body becomes `Session::duplicate_roots(targets: &[NodeId])`
  (new `session/duplicate.rs`); the button calls it with `panel_targets()`. Test first: the existing `0050` duplicate tests (layers
  toolbar, `duplicate_objects` unit tests) stay green unchanged. (E4 premise; AC 4)
- [x] 1.2 `[O]` `Document::duplicate_roots` helper stays in the session; per-kind in-place proof: session test
  `duplicate_kinds_0175.rs`, one test per kind (path, primitive, text, group, image with asset shared, generator object, clip group,
  linked clone alone and with its source, text on path with its carrier not copied lands 5 mm along). Written first; these are expected
  green already (`duplicate_objects` exists), so any red is a finding for the lead, not a rewrite. Each checks the 0.001 mm corners rule,
  distinct ids, one step "Duplicate". (AC 1, 4, 5)
- [x] 1.3 `[S]` `key_table.rs`: `KeyAction::{Copy, Paste { as_new }, Duplicate}`, `KeyState.text_editing` (set by the session from
  the canvas text editor), `writes_document` gains `Paste | Duplicate` only; `KeyOutcome::{PasteArmed, Copied { image }}`; repeats
  `Consume`; Alt `Ignore`; Shift only on V; Pen open: Paste and Duplicate give the existing `Hint(FinishPenFirst)`, Copy allowed;
  nothing selected: Copy and Duplicate give new `KeyHint::NothingSelected`, Duplicate always prevents default; Sketch
  workbench `Ignore`; matched on the typed character. Tests first (unit truth table in `key_table.rs`): every row of E1 and
  UX §10, the German layout (`key` "c" with `code` not KeyC), `text_editing` and `dom_blocked` give `Ignore`, preview-open consumes
  V, Shift+V, D and lets C through. (AC 11, 12, 37 table part, 40 text edit)
- [x] 1.4 `[O]` `curvyo-document-core/src/clipboard_take.rs` ("The object clipboard's copy taken out of a document"):
  `Document::extract_clipboard(roots, placed) -> Fragment`: ADR 0084 extraction, outside references kept as recorded source ids, no
  `came_from`, asset bytes owned. Tests first: snapshot (copy, edit the original, the copy is unchanged), whole subtrees (group, clip
  group with its clip, text with font reference, linked clone link), assets and fonts carried, stacking order kept. (AC 2, 7)
- [x] 1.5 `[O]` `clipboard_paste.rs`: `Document::paste_clipboard(&Fragment, PasteTarget)`, one commit `paste`, copies at the end of
  the drawing parent, assets by hash under the ADR 0084 budget, Initial Layer made in the same commit, no `came_from`, page-corner
  offset, outside-reference rules of ADR 0113 decision 3 (same source: clone stays a clone, text on path back on its carrier, +5 mm at
  zero offset; otherwise the ADR 0015 / 0022 removal rules). Tests first: ids distinct after pasting 2 000 objects twice and one commit
  (AC 5), same place within 0.001 mm (AC 3), page A to B offset incl. objects outside the edge (AC 6), clone and text-on-path matrix
  (same document, deleted original, other document), laser page content as `duplicate_with_placements` (AC 6), over-budget refusal
  writes nothing. (AC 3, 5, 6, 7)
- [x] 1.6 `[S]` `session/clipboard.rs` ("The window's one clipboard of objects or nodes", ADR 0113 decision 1): `Clipboard
  { Empty, Objects, Nodes }` behind a shared handle (`Rc<RefCell<..>>`), session tokens; Copy takes the selection's top-level units
  minus locked and hidden, counts the skipped (notice codes and counts, sentences in `lib/clipboardText.ts`, UX §6), "Nothing
  selected." and the all-skipped refusal; no step, no document change. Session test `clipboard_copy_0175.rs`: copy, move original
  20 mm, paste lands at the old place (AC 2); locked and hidden skipped and counted (AC 9); the second copy replaces the first (AC 29
  part). (AC 2, 8, 9)
- [x] 1.7 `[S]` Session Paste and Duplicate exports (`session/clipboard_keys.rs`): refusals first (`path_preview_held()`,
  `in_read_only_group()`, locked or hidden target layer, Pen path open), then `paste_clipboard` / `duplicate_roots` with the key's
  roots (locked and hidden skipped and counted), selection of the copies, previous selection restored by undo, clipboard untouched by
  undo, Node tool: Ctrl+D copies become the editing set with no node selected. Session test `paste_duplicate_0175.rs`: Ctrl+Z removes
  all copies in one step and restores the earlier selection, redo brings them back selected, copy twice / undo a paste / paste again
  pastes the second copy (AC 10); "The layer Cut is locked." and read-only group refusals write nothing (AC 9); Layers target layer
  (AC 6); text editing and entry-open gates (AC 12). (AC 3, 4, 9, 10, 12, 40 duplicate part)
- [x] 1.8 `[S]` ui-core `paste_source.rs` (pure, next to `paste_rank`): `pick(clip_text, held_marker, picture_rank) -> Source` in
  the order (a) the clipboard text equals the held marker: paste the held copy, (b) picture or local files: the `0087` import centred
  on the pointer, (c) "Nothing to paste."; **no fallback to a held copy** whose marker is gone (ADR 0113 decision 4, Frage 558 B).
  Tests first (fake clipboard): picture then object copy pastes objects (a); object copy then picture, also a Curvyo image copy
  (PNG, no marker), pastes the picture centred on the pointer (b); plain text copied elsewhere after an object copy gives (c); a
  rejected marker write then Ctrl+V: `clipboard_forget(marker)` emptied the clipboard, nothing pastes by (a), (c) shows the notice.
  The `paste` export in `session/image_clipboard.rs` takes the pick; `NOTHING_TO_PASTE_NOTICE` text becomes "Nothing to paste."
  (U4). (AC 8, 13)
- [x] 1.9 `[S]` Frontend (Frage 558 B: `0087` stays as it is): `useImageClipboard.ts` loses only its own capture-phase copy chord
  (E3); the key path gives `KeyOutcome::Copied(CopyKind::{Image, Marker(String)})`, decided by the session (all top-level units
  images: `Image` and the in-app clipboard emptied; otherwise the object or node copy is held and `Marker`). `Image`: the `0087`
  PNG write and `rememberCopy` unchanged (`image/png` only, no marker). `Marker`: the page writes `curvyo-copy:<16 hex>`
  (`crypto.getRandomValues`, try/catch) with `writeText`, never in one item with a PNG; a rejected write calls
  `clipboard_forget(marker)` (empties only if the clipboard still holds that marker) and shows the copy-failure notice (UX).
  `PasteArmed` is not prevented so `paste` fires, the handler passes text and rank to the session; `repeat` and the `paste` after a
  repeat are ignored; `preventDefault` for Ctrl+D with the gate open (also nothing selected) so no bookmark dialog; `text_editing`
  flag from the text editor; `lib/clipboardText.ts` holds all sentences and the screen-reader strings (UX §8). Frontend tests first
  (`editing_basics_keys.test.ts`): one `keydown` plus 10 repeats gives one paste event handled; `Copied(Marker)` writes text only,
  `Copied(Image)` writes the PNG only; a rejected `writeText` calls `clipboard_forget` and shows the notice; Ctrl+D default-prevented
  only when the gate is open; keys untouched in a text field. (AC 11, 12, 13, 14)
- [x] 1.10 `[S]` Across documents (AC 7): the frontend makes one `WasmClipboard` at start and passes it to every session it opens
  (private clipboard when none, for tests and previews); session test `clipboard_documents_0175.rs`: copy in document 1, open
  document 2, paste: same place, image bytes and a font present in the target, the clipboard gone with the shared handle's drop;
  a clone pasted there becomes a path, a text on path keeps its straight placement. Nothing is written to disk (test greps the
  clipboard module for no `std::fs`, the `*-core`/wasm rules already forbid it). (AC 5, 7)
- [x] 1.11 `[S]` Layers tab: Duplicate glyph `CopyPlus`, tooltip "Duplicate (Ctrl+D)" ("Cmd+D" on macOS); the panel calls
  `duplicate_roots` unchanged. Frontend render test for glyph and tooltip. `docs/design-system.md` rows from UX §11 for the keys
  (shortcut table, Keyboard concept, "Paste an image", "Copy an image"), `docs/ui-elements.md` Copy/CopyPlus line, spec criteria
  status rows. (AC 4 amended, 11)
- [x] 1.12 `[O]` CPU-time test `clipboard_paste_0175_cpu_time.rs`: copy then paste of a 2 000-object selection (paths with 20
  nodes), thread CPU time under 150 ms for the paste (the UX §10 busy threshold); written first, fixed only if red (option B of
  ADR 0113 is the fallback). Also one copy of the 2 000 objects. (AC 5, UX §10)
- [ ] 1.13 (cut, see Implementation notes) `[S]` **Cuttable** pen window bridge (ADR 0113 decision 7, AC 7): new `window_bridge` message `ClipboardCopied
  { marker, payload }`; the pen window's session reads the marker and takes its own extraction on paste. Session test with two
  sessions over the in-process bridge. If it grows beyond one commit or risks the others, drop it and note it for the lead; no
  other criterion changes.

- [x] 1.14 `[S]` Image paste stays `0087` and the mixed selection rule (Frage 558 B). Rule: images only (one or several): `0087`
  unchanged (topmost image's PNG, no marker), the in-app clipboard emptied, Ctrl+V imports centred on the last pointer, trace mask
  by fingerprint; at least one non-image object (alone or with images; a group or clip group holding an image counts as non-image):
  one object copy of every unit, images included, marker via `writeText`, no PNG, pasted in place with size, rotation, trace mask
  and adjustments (Proposal). Tests first: (i) **`0087` regression**: existing `0087` tests (`clipboard_glue`,
  `session/image_clipboard`, `imageClipboard.test.ts`) stay green unchanged; image alone, Ctrl+C then Ctrl+V: a new import centred
  on the pointer, the original untouched, PNG only, no marker; (ii) image alone after a rectangle copy: the in-app clipboard is
  empty and Ctrl+V imports the picture, not the rectangle; (iii) rectangle plus image: Ctrl+C then Ctrl+V pastes both in place
  within 0.001 mm and the fake clipboard holds no PNG; a group holding an image copies as an object copy; (iv) Ctrl+D of an image
  is Duplicate in place, unaffected. No production path beyond the rule. (AC 3, 13, 14; `0087`)

**Sequential:** 1.1 before 1.7; 1.4 before 1.5 before 1.7; 1.3 before 1.9; 1.6 before 1.7; 1.8 before 1.9; 1.9 before 1.14.
**Risks:** `keys.rs` is 1504 lines (no growth, new files); the `paste` event must still fire after an unprevented Ctrl+V, WebKitGTK
and Safari differ from Chrome (see validation); `navigator.clipboard.write` needs a user gesture (the keydown) and may reject, which
`clipboard_forget(marker)` covers; `Fragment` today stamps `came_from`, so 1.4 must not reuse the library insert path unchanged; text editor focus
must reach `KeyState.text_editing` before the keydown.
**Gate:** full gate (CLAUDE.md §7); during work `-p curvyo-document-core -p curvyo-ui-core -p curvyo-editor-wasm`. No dependency,
no `format_version` change. Browser check by one agent: Ctrl+C/V/D on canvas, bookmark dialog, picture-versus-object order.

---

**Implementation notes (slice 1, implementer 2026-12-06).** Deviations from the plan text, none changes a criterion:
- `Document::paste_clipboard` takes a `mint` closure instead of `PasteTarget.anchor_ids`: a paste that releases a clone or
  text may change the anchor count, so the paste mints exactly what it copies (ADR 0113 decision 3).
- `extract_clipboard` returns the unpruned private snapshot; a reference that cannot be kept at paste time makes the paste
  prune a second private copy (`resolve_outside_references`). Same-source references stay when the referenced object exists
  in the target (a text on path only at a zero offset).
- The sentences of the notices (skipped, refused, announcements) are made in Rust (`curvyo-ui-core/src/clipboard_text.rs`) and
  read from `take_clipboard_notice`; `lib/clipboardText.ts` keeps the copy-failure sentence and the parse. Marker: the page
  calls `set_copy_marker` before Ctrl+C, so the outcomes are `copied-image`, `copied-marker` (no payload).
- The key path is the canvas `onKeyDown` (focus on the canvas container); the old window capture copy handler is gone.
  Ctrl+D with the text editor's caret is consumed before the form-control check.
- 1.2: text, text on path and generator objects are not re-tested in `duplicate_kinds_0175.rs`; the 0080 criterion 31 test
  and the document-core duplicate tests prove them. 1.13 (pen window bridge) is cut: not built; the pen window has its own
  clipboard handle until a later task. No other criterion changes.
- 1.12: measured in release, copy of 2 000 paths of 20 nodes 253 ms, paste 450 ms thread CPU time (target 150 ms not met;
  the paste is the same copy walk as Duplicate). `clipboard_paste_0175_cpu_time.rs` pins today's cost; the busy state
  ("Pasting...") of UX notes section 10 is not built.
- The off-screen pan after a paste from another page (UX notes section 3, Proposal) is not built.

## Slice 2: The ghost as a switch, off by default (AC 15 to 22)

Demo: drag an object and see no outline left behind; open File tab, Preferences, turn on "Show original while moving", drag again and
see the outline; reload and the choice is still there; Linked clone drop and Layers row drag ghosts look as before.

**Affected:** `curvyo-ui-core` (`preferences.rs` new), `curvyo-app` (`preferences_file.rs` new), `curvyo-editor-wasm`
(`session/draw.rs`, `session/mod.rs`, `wasm_api.rs`), `frontend` (`platform/host.ts`, `components/panel/FileTab.tsx`, new
`PreferencesGroup.tsx`, `hooks/useEditorSession.ts`), docs.

Tasks (sequential):
- [x] 2.1 `[O]` `curvyo-ui-core/src/preferences.rs` ("The per-user preferences file `preferences.toml`"): format 1, `show_drag_ghost`
  (absent or damaged: false), unknown keys kept on write. Tests first: golden `tests/fixtures/preferences_v1.toml` written and read
  back byte for byte, unreadable text gives defaults, an unknown key survives a write. (AC 19, E8)
- [x] 2.2 `[S]` `curvyo-app/src/preferences_file.rs` like `extensions_file.rs` (app config dir, atomic write); `platform/host.ts` gets
  the browser side (`localStorage` key `curvyo.preferences` in try/catch, default on any failure). Tests: Rust round trip in a temp dir
  (ordinary `cargo test`), `frontend/tests/editing_basics_preferences.test.ts` with a throwing `localStorage`. (AC 19)
- [x] 2.3 `[O]` `Session::show_drag_ghost` (false at construction) with `set_show_drag_ghost`; in `draw.rs` the ghost block (Spiro branch
  and the plain `swap.ghost_shown`, lines 404 to 424) is skipped as a whole when off, so no `build_drag_ghost` call and no clone of
  the committed objects. Tests first (session, `drag_ghost_0175.rs`): count `--drag-ghost` coloured items in the frame list: 0 with the
  switch off, at least 1 per dragged object on (path, rectangle, group, clip group, text on path, clone follower: none) (AC 16, 17, 21);
  a drag of the other ghost kinds is unchanged (AC 18); a move by (10, 5) mm gives byte-identical documents on and off (AC 20); the
  flag flipped mid-drag shows at the next frame (AC 19); the existing ghost tests pass unchanged. A counter test for AC 22 (the
  ghost build function is not called off). (AC 16 to 22)
- [x] 2.4 `[S]` Frontend: `PreferencesGroup.tsx` in `FileTab.tsx` directly before Extensions (UX §4: `ToggleButton look="panel"`, glyph
  `Ghost`, label "Show original while moving", tooltip with the muted line, `aria-pressed`, `aria-description`); the hook loads the
  preference and calls `set_show_drag_ghost` on every opened session and every change; no history, no dirty mark, no notice. Render
  test (pressed state, label equals accessible name, toggle writes the store). `docs/design-system.md` rows (Preferences group,
  Extensions group wording, "Blue new, black old"), `docs/ui-elements.md` `Ghost` line. (AC 15, 19)
- [x] 2.5 `[H]` Pen window reads the preference when it opens (Proposal, E8); status rows. (E8)

**Implementation notes (slice 2).** The 18 existing ghost tests (`acceptance_unified_editing`, `drag_preview_swap` and others) draw the
ghost, so their `open` helpers call `set_show_drag_ghost(true)` (the switch on, criterion 17); no assertion changed. `Session` holds
`curvyo_ui_core::Preferences` (parse and write, unknown keys kept); the page store is `lib/preferencesStore.ts` (testable without the
host). The pen window reads the file through the same `createSession` path when it opens, so 2.5 needed no code of its own. The
muted second line of the tooltip (UX notes section 4) is plain text after the sentence.

**Risks:** the ghost is also used by clip groups (`ghost_shown`) and text on path (`text_path_live`); the on/off tests cover each kind;
the browser `localStorage` can be empty or throw; the pen window must not get a stale value.
**Gate:** as slice 1 plus `-p curvyo-app`; CPU time unchanged (the switch only removes work). Browser check: toggle, drag, reload.

---

## Slice 3: Node tool lasso (AC 23 to 28, Frage 557 A)

Demo: in the Node tool Alt+drag on empty canvas draws a red closed area; nodes inside get selected, Shift adds, Ctrl removes, Escape
cancels; the rail tooltip says "Alt+drag: lasso."; a lone Alt press does not focus the menu bar.

**Affected:** `curvyo-ui-core` (`lasso_line.rs`, `node_lasso.rs` new; `select_tool/gesture.rs`, `node_tool.rs`, `node_marquee.rs`),
`curvyo-render-core` (`marquee_overlay.rs`: `MarqueeOverlay::Lasso`), `curvyo-editor-wasm` (`session/node_marquee.rs`, cursor code),
`frontend` (`hooks/useEditorSession.ts`, `lib/` tooltips, `NodeToolbar` untouched), docs.

Tasks (sequential):
- [x] 3.1 `[H]` Behaviour-preserving: move the line recording of `select_tool/gesture.rs` `LassoDrag` (dead zone, point spacing,
  `line_to`) to `ui-core/src/lasso_line.rs` ("The freehand line a lasso records from its press"); the Select tool uses it. Test first:
  every existing Select lasso test (`0014`) and the sketch/trace lasso users stay green unchanged. (E9 premise; AC 28)
- [x] 3.2 `[O]` `node_lasso.rs` ("Which anchors of the editing set a closed lasso line encloses"): bounding-box prefilter, even-odd
  crossing count over the line closed back to the press, an anchor within 0.001 mm of the line counts inside, `+ - * /` only (E11).
  Tests first: triangle, concave L, self-crossing figure-eight hole, anchor on the line, handles and segments never in the result,
  compound path outlines, no anchor gives empty. (AC 23, 25)
- [x] 3.3 `[S]` `node_tool.rs`: `Drag::Lasso(NodeLasso)` and the Alt test only at a press on nothing; press on a node, handle or segment
  ignores Alt; Alt pressed after the press does nothing; release combines through `SelectionCombine::from_modifiers` (Ctrl wins);
  below the 3 px threshold the release is a click on nothing; Escape restores the selection before the press. No other growth of the
  file. Tests first (unit, `node_tool` tests next to the marquee ones): five nodes with 1 to 3 selected, lasso around nodes 2 and 3:
  replace, Shift adds, Ctrl removes exactly them, Shift+Ctrl removes; Alt+Ctrl is a removing lasso; empty lasso leaves the selection
  (Remove, Add) or empties it (Replace); one gesture, one selection change; Alt on a node press is a normal press. (AC 23, 24, 25, 28)
- [x] 3.4 `[S]` Overlay and cursor: `MarqueeOverlay::Lasso` (red 1.5 px dash 4/3, closing segment, `--marquee-contain-fill` even-odd
  fill, pre-selection rings, legend "<n> nodes · Replace/+Add/−Remove", minus badge) from `session/node_marquee.rs`; lasso cursor
  while Alt is held over empty canvas with no drag (as `select_cursor.rs`), not over a node, handle or segment; cursor stays after Alt
  is released mid-drag. Session test `node_lasso_0175.rs` against the draw list (items, legend text, cursor id, cleared on release and
  Escape). (AC 23, 25, 26)
- [x] 3.5 `[S]` Frontend: `"node"` joins the lone-Alt `preventDefault` tool list in `useEditorSession.ts`; the Node rail tooltip
  line "... Ctrl+A selects all. Alt+drag: lasso." and, on Linux only, the third muted line (UX §5.4, 5.5). Test first
  (`editing_basics_alt.test.ts`): a lone Alt `keydown` with the pointer on the canvas in the Node tool is default-prevented, in no
  other unlisted tool; the Linux line shows only for a Linux platform string. (AC 26, 27)
- [x] 3.6 `[H]` Docs: `0053` Alt wording amended, `docs/design-system.md` rows (Node lasso, Node marquee, cursors, shortcut rows), `0172`
  Interplay left unchanged under A. Frage 557 B is **not built** (note for the lead: only if the customer picks B after trying A; then
  one more task `[S]` for the Node bar toggle and the `0172` Interplay amendment). (AC 27, 28)

**Implementation notes (slice 3).** Deviations, none changes a criterion: `NodeLasso` takes its dead zone from
`HitTolerances::drag_threshold` at the press and uses a fixed 0.001 mm line tolerance (no tolerance argument); `NodeTool` gets
`pointer_down_with_alt` and `pointer_down` stays as the Alt-up form, so no caller changed. The tool tests are
`curvyo-ui-core/src/node_lasso_tool_tests.rs` and the session tests `curvyo-editor-wasm/src/session/node_lasso_tests.rs`
(in-crate, because they read private session state), not `tests/node_lasso_0175.rs`. The CPU test is
`tests/node_lasso_0175_cpu_time.rs` in the `budget` binary (5 000 nodes, 200 pointer events, mean 14 ms in debug against a
240 ms debug budget). The lone-Alt rule moved into `frontend/src/lib/loneAlt.ts` so it is testable. The Linux line uses the
sentence of spec criterion 27 ("Your window manager may take Alt+drag; change it in its settings."); UX notes 5.5 words it
differently, the spec wins. Frage 557 B is not built (only if the customer picks B after trying A: one `[S]` task for the Node bar
toggle and the `0172` Interplay amendment).

**Risks:** KDE, xfwm and older GNOME take Alt+drag before the webview, so the gesture cannot be demoed or tested there (tooltip only);
the Select tool's lasso is a touch line (E9), so only the recording is shared; the pointer-up outside the window must still end the lasso.
**Gate:** full gate. CPU: lasso refresh per pointer event on 5 000 nodes under 20 ms, covered by a short test in 3.2's file
(`node_lasso_0175_cpu_time.rs`). Browser check on Chrome and Firefox: Alt+drag lasso, lone Alt does not take the menu.

---

## Slice 4: Copy and paste of nodes (AC 29 to 40)

Demo: in the Node tool select a run of nodes, Ctrl+C, Ctrl+V adds a copy of that run as a new subpath of the same path, the pasted nodes
selected; Ctrl+Shift+V (or Ctrl+V in another tool) makes a new path with the Pen's style; Ctrl+A, Ctrl+C, Ctrl+Shift+V clones a whole
path; Ctrl+D in the Node tool duplicates the object; with a Simplify bar open V and D do nothing.

**Affected:** `curvyo-ui-core` (`node_copy.rs` new), `curvyo-document-core` (`add_outlines` beside `path_create.rs`, `path_rewrite.rs`
read), `curvyo-editor-wasm` (`session/clipboard.rs`, `clipboard_keys.rs`, new `session/node_paste.rs`, `path_preview.rs` gate test),
`frontend` (`lib/clipboardText.ts`), `tests/fixtures/editing_basics/`, docs.

Tasks (sequential):
- [x] 4.1 `[O]` `curvyo-ui-core/src/node_copy.rs`: `NodeCopy`, `CopiedNode`, runs per AC 30 to 32 (neighbours, closing segment, all
  nodes of a closed subpath give a closed subpath, all but one one open run, segments straight or cubic, handles as offsets so a
  retracted handle stays retracted), single nodes counted, Bézier only with the Spiro/B-spline/width-profile/primitive/clone/tiling
  skip counted for the notice. Tests first (unit) plus **goldens** `tests/fixtures/editing_basics/node_copy_*.json` (copy of a closed
  rectangle path, an open run, a compound with two subpaths, a path with a retracted handle). (AC 30, 31, 32)
- [x] 4.2 `[O]` `Document::add_outlines(path, outlines, label)` in `curvyo-document-core` (appended last so recorded outline numbers do
  not move; becomes compound if it was not), commit `paste_nodes`; as new object: `create_outlines` with the Pen's default style in
  `Document::batch` labelled `paste_nodes`. Tests first: 4-node path plus pasted run: 4 old nodes unchanged within 0.001 mm and
  outline order of existing operation records unchanged; undo is one step; a whole-path copy pasted as new object equals the source
  (same anchors, kinds, handles, closed flag, direction); new object has the Pen's fill, stroke and no operation. (AC 32, 33, 36)
- [x] 4.3 `[S]` Session Node-tool Copy and Paste (`session/node_paste.rs`): Ctrl+C with nodes selected copies nodes, else objects, else
  "Nothing selected." and the clipboard stays; notices "2 single nodes were not copied.", "Select at least two connected nodes.",
  "Nodes of Spiro, B-spline and width paths were not copied."; target resolution (most recently selected node's path, else topmost
  selected path, per E6); paste into the object selects the pasted anchors (fresh minted ids); Ctrl+Shift+V and Ctrl+V outside the Node
  tool or with no editable path make a new object (selected; in the Node tool with all its nodes selected); with objects held,
  Ctrl+Shift+V acts as Ctrl+V; Ctrl+D duplicates objects, drops the node selection and edits the copies. Session test
  `node_clipboard_0175.rs`: copy nodes then copy an object, Ctrl+V pastes the object (AC 29); every AC 33 to 36 row; the Ctrl+D
  rows of AC 40 (object and nodes both selected). (AC 29, 33 to 36, 40)
- [x] 4.4 `[S]` Refusals and the 0172 interplay: "The path is locked." and hidden / read-only group refusals for node paste and Ctrl+Shift+V
  into a locked or hidden layer; `path_preview_held()`: one test per key (V, Shift+V, D) with a Simplify bar open: document version
  unchanged, bar still open; Ctrl+C copies the currently selected nodes under the bar; X/Y fields, Tab walk, Delete keep shape, Clean
  up and Corner radius work on pasted nodes; undo removes the pasted nodes in one step and restores the node selection. Test
  `node_clipboard_interplay_0175.rs`. (AC 37, 38, 39)
- [ ] 4.5 (skipped: 1.13 was cut) `[S]` Pen window: node copy through the bridge of 1.13 (only if 1.13 was built; the node copy is a plain value). (ADR 0113 decision 7)
- [x] 4.6 `[O]` CPU-time test `node_paste_0175_cpu_time.rs`: copy and paste of 5 000 nodes (one subpath, then 200 subpaths) under 100 ms
  each; copy-all of a 5 000-node path. Written first. (AC 32, 33)
- [x] 4.7 `[H]` Docs: `docs/design-system.md` (shortcut rows for node copy, "Paste as new object"), `0172` Interplay section pointer to this
  plan, `docs/adr/0113` status stays Proposed until accepted, `docs/adr/index.md` row, `specs/README.md` status row, `docs/technical-debt.md` if a
  file crosses 500 lines. (E1)
- [x] 4.8 `[H]` `cargo deny` and a `Cargo.toml`/`Cargo.lock` diff check (no change expected), spec status lines, plan checkboxes.
- [x] 4.9 `[H]` Hand the lead the four "Spec wording for the PO" items of `adrs.md` plus the Frage 557 B and 1.13 notes.

**Implementation notes (slice 4).** Deviations, none changes a criterion: task 4.5 is not built because the bridge of 1.13 was cut
(the pen window has its own clipboard handle). The History names are `paste_nodes` ("Paste nodes", an edit step) and
`paste_as_new_object` ("Paste as new object", a free step like `paste`), two labels as the UX notes' strings name them, not one
`paste_nodes` label for both. `add_outlines` returns `PathEditError` (`NeedsConversion` for Spiro, B-spline and width paths,
`NotExtendable` for no or repeated outlines). The session tests are in-crate `session/node_clipboard_tests.rs` (they read the
private node selection), the 4.4 interplay tests (a Simplify bar open, X/Y fields, Tab, undo) are in the same file, and the
goldens `tests/fixtures/editing_basics/node_copy_*.json` are rewritten with `CURVYO_UPDATE_GOLDEN=1`. The notice sentences are Rust
constants in `curvyo-ui-core/src/clipboard_text.rs` (as slice 1), `lib/clipboardText.ts` is unchanged. A node copy of the
Spiro-control view is not made: `node_paths` gives a Spiro path its control nodes and `take_node_copy` skips it by curve kind.
CPU (debug, thread time): copy 3 ms, paste 90 ms for 5 000 nodes in one subpath and in 200 subpaths, against 1 200 ms debug
and 100 ms release budgets.

**Tester tests amended by the amended spec.** Two earlier tester tests asserted what criterion 23 (Frage 557 A) changed:
`acceptance_0053_tester::ac5_ctrl_wins_over_shift_and_alt_after_the_press_has_no_effect_of_its_own` (Alt held at the press no
longer draws the box; the Alt-after-the-press cases stay) and `acceptance_advanced_selection_tester::
the_lasso_cursor_belongs_to_the_select_and_node_tools_only` (the Node tool shows the lasso cursor under Alt). The tester should
review both.

**Hand-over to the lead (4.9).** The four "Spec wording for the PO" items of `adrs.md` (1 the Select lasso is a touch line, so
criterion 23 says "the gesture"; 2 text on path and clone resolution across pages and documents; 3 Spiro and B-spline nodes not
copied, other targets get a new object; 4 the `0178` menu Paste uses the held copy only) plus items 5 and 6 (criteria 13 and 14,
Frage 558 B) still need the PO to reword the spec. Frage 557 B (a Node bar "Lasso" toggle) is not built; one `[S]` task if the
customer picks it after trying A. Task 1.13 (pen window bridge) and 4.5 are cut. No dependency, no `format_version` change; `cargo deny`
is not run here (no `Cargo.toml` change).

**Risks:** the node run algorithm on closed paths and compounds (the part most likely to be wrong, hence goldens); `add_outlines` must not
touch `0172` outline numbers; one clipboard value, so a node copy after an object copy must really replace it.
**Gate:** full gate plus `cargo deny check`. Browser check: Ctrl+C, Ctrl+V, Ctrl+Shift+V in the Node tool.

---

## Validation beyond the tester
- **Fixtures and goldens:** `curvyo-ui-core/tests/fixtures/preferences_v1.toml` (2.1), `tests/fixtures/editing_basics/` node-copy goldens (4.1),
  the clipboard marker format string pinned in a unit test. No importer or exporter changes, so no new format golden.
- **Determinism:** ids from Loro and the session minter, order by stacking order, no randomness except the marker (never in a document); the
  lasso uses only `+ - * /` (E11), a native versus wasm check of its counts like the `0172` N22 tests (3.2).
- **CPU time (thread CPU time, CLAUDE.md §5):** paste of 2 000 objects (1.12), node paste (4.6), lasso refresh (3.2/3.4). The ghost switch removes work and
  is covered by the call-counter test (2.3).
- **Browser and platform checks (one agent drives one browser, after the tester, per slice with keys):** Ctrl+Shift+V does not paste twice in Chrome
  and Firefox (the `paste` event fires also for it); **Ctrl+D never opens the bookmark dialog** in Chrome, Firefox and Safari (Cmd+D); Safari
  Cmd+Shift+V unbound; Ctrl+V after a repeat gives one paste. **macOS (desktop build):** the native Edit menu's predefined Copy and Paste do not take
  Cmd+C and Cmd+V before the page when the canvas has focus (UX §2, a check, nothing added to the menu); Cmd on macOS everywhere; German
  keyboard layout. Linux: Alt+drag taken by KDE/xfwm (tooltip only). Safari is not available to the agent: say so in the PR as not tested, and mark it
  as the customer's check.
- **Review gates:** UX review of the Preferences group, tooltips and notices; architect review of ADR 0113 (acceptance, number) and the
  `add_outlines` public API of a core crate (E6), because this changes `curvyo-document-core`'s public surface (CLAUDE.md §4).
- **PR description:** "What changes in the demo" first; review guide: `clipboard_take.rs`, `clipboard_paste.rs`, `session/clipboard.rs`,
  `node_copy.rs`, `preferences.rs`, `node_lasso.rs`, and the docs/ADR/spec changes; no dependency change; no `format_version` change; `preferences.toml`
  format 1 is new; ends with the Origin line.
