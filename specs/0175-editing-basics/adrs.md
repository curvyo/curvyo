# ADRs for editing basics

Status: Proposed 2026-12-06 (architect), written against the Draft `specification.md` of 2026-12-06
and revised the same day for the customer's answers (Frage 557 A, **Frage 558 B**; section "Customer
answers" below) and `main` at `ab053dccc` (`curvyo-editor-wasm/src/session/
{key_table.rs,keys.rs,image_clipboard.rs,drag_swap.rs,draw.rs,node_marquee.rs,layers_toolbar.rs}`,
`curvyo-editor-wasm/src/clipboard_glue.rs`, `curvyo-document-core/src/{objects.rs,fragment.rs,
fragment_insert.rs,copy_roots.rs,path_create.rs,path_rewrite.rs,subpath_codec.rs,text_carrier.rs}`,
`curvyo-ui-core/src/{node_tool.rs,node_marquee.rs,select_tool/gesture.rs,hit_test_object.rs}`,
`curvyo-render-core/src/live_preview.rs`, `frontend/src/hooks/{useImageClipboard.ts,
useEditorSession.ts}`). Decisions marked **(Proposal)** are the architect's and vetoable at the demo.
**No new crate, no new dependency, no `format_version` change** (the clipboard is never saved). One
new per-user file, `preferences.toml` (E8), with a golden.

- [ADR 0113](../../docs/adr/0113-one-in-app-clipboard-for-objects-and-nodes-with-a-marker-on-the-system-clipboard.md)
  (new, Proposed): slices 1 and 4: where the clipboard lives, what an object copy holds, the marker
  on the system clipboard, the Ctrl+C split between the `0087` image copy and the object copy, the
  Ctrl+V order, the node copy value and its two pastes, the pen window. Number to be reserved on
  `main`.
- `0087` `adrs.md` decisions 1, 2, 3 and 5: the picture paste and the image copy, unchanged (Frage
  558 B); its decision 7 (own MIME type beside the PNG) is superseded by ADR 0113 decision 4.
- [ADR 0084](../../docs/adr/0084-document-library-index-read-only-sources-and-copy-import.md) §6:
  `Fragment` and `copy_roots`, reused for the object copy; the paste writes no `came_from`.
- [ADR 0015](../../docs/adr/0015-node-references-and-ancestor-resolved-state.md) and
  [ADR 0022](../../docs/adr/0022-texts-on-carriers-and-text-clones.md): the removal rules a paste
  applies to a clone or a text on path whose reference cannot be kept.
- [ADR 0096](../../docs/adr/0096-pen-window-a-second-webview-with-its-own-session-kept-equal-through-a-local-bridge.md):
  the bridge the pen window shares the clipboard over (ADR 0113 decision 7).
- [ADR 0110](../../docs/adr/0110-path-simplify-reduction-order-and-outline-rewrite.md): its
  `rewrite_outlines` is not used for the node paste (ADR 0113 decision 6 says why).
- [ADR 0034](../../docs/adr/0034-extension-contract-compiled-in.md) §6: the per-user file pattern
  (`extensions.toml`, desktop file or browser `localStorage`) the preferences file copies.
- `0172` `adrs.md` N21: the one preview gate (`path_preview_held()`, `writes_document`) this spec
  adds its actions to.

## Decisions (dated notes, 2026-12-06)

- **E1 Keys (criteria 11, 12, 37, 40).** `KeyAction` gains `Copy`, `Paste { as_new: bool }` and
  `Duplicate`; `writes_document` adds `Paste` and `Duplicate` (never `Copy`), so `decide` consumes
  them under an operation bar with no further code (N21). Matched on `input.key` (the typed
  character, case-insensitive, so a German layout works) with `ctrl`; Alt makes all three `Ignore`;
  Shift is allowed only on V (`as_new`). `KeyState` gains `text_editing` (the canvas text editor's
  caret): all three `Ignore` then, as with `dom_blocked`, an open entry or a drag. Copy does not
  need the rest of `gate_open` (a Pen path in progress allows it); Paste and Duplicate with the Pen
  open return the existing `Hint(FinishPenFirst)`. A repeat returns `Consume` for all three. The
  Sketch workbench returns `Ignore`. Ctrl+D always prevents the default when the gate lets it
  through, also with nothing selected (new `KeyHint::NothingSelected`), so the bookmark dialog never
  opens; with the gate closed (text field, list row) it is `Ignore` and the row keeps its meaning.
- **E2 Ctrl+V reaches the `paste` event.** `Paste` yields a new `KeyOutcome::PasteArmed`, which the
  page does **not** `preventDefault`, so the browser fires `paste`; a repeat or a closed gate is
  `Consume`d, so no `paste` follows (criterion 11's "one copy for ten repeats" by construction). The
  `paste` handler calls one session export with the clipboard text and the picture rank; ADR 0113
  decision 4 picks the source and the session clears the armed `as_new`. A `paste` event with
  nothing armed (a browser or native menu) is a plain Ctrl+V.
- **E3 One copy handler (revised for Frage 558 B).** `useImageClipboard`'s own capture-phase copy
  chord is folded into the key path: `Copy` yields `KeyOutcome::Copied(CopyKind)` with
  `CopyKind::{Image, Marker(String)}`, decided by the session per ADR 0113 decision 4 (all top-level
  units images: `Image`, the in-app clipboard emptied; otherwise the object or node copy is held
  with the marker the page passed in). The page prevents the default and writes **either** the
  `0087` PNG item (`image/png` only, the existing code) **or** the marker with `writeText`, never
  both in one item. A rejected marker write calls `clipboard_forget(marker)` and shows the copy
  failure notice. The `paste` half of the hook stays the system-clipboard reader.
- **E4 Ctrl+D (criteria 4, 40).** One session function serves Ctrl+D and the Layers tab's Duplicate:
  `duplicate_layer_target`'s body becomes `duplicate_roots(targets)` (sources with minted anchor
  ids, `duplicate_objects` with zero offset, copies selected); the button passes `panel_targets()`,
  the key the selection's top-level units minus locked and hidden ones (counted for criterion 9).
  In the Node tool the roots are the editing set's objects, never nodes; afterwards the node
  selection is dropped and the tool edits the copies. While the text editor has the caret Ctrl+D
  never reaches the table's action (E1 `text_editing`).
- **E5 Refusals and the menu.** Every session export of the three commands (keys, Edit menu,
  bridge) refuses while `path_preview_held()` (N21), `in_read_only_group()` (paste only; copy reads),
  a locked or hidden target layer or path (criteria 9, 38). The `0178` context menu (there is no
  Edit menu): Copy and Duplicate call the same functions; Paste uses the held copy only (ADR 0113
  decision 4), greyed when `Empty`.
- **E6 Node paste target (criteria 33, 35).** The path of the editing set holding the most recently
  selected node, else the topmost selected path; it must be a Bézier path (`CurveKind::Bezier`),
  unlocked, visible, outside a read-only group and without width points, else the paste is a new
  object (ADR 0113 decision 6). Pasted anchors are selected (`NodeSelection` set to their fresh ids),
  so `0172`'s X/Y, Tab, Clean up and Corner radius read them unchanged.
- **E7 The ghost switch is a session flag (criteria 16 to 22).** `Session::show_drag_ghost: bool`,
  `false` at construction, set by `set_show_drag_ghost(bool)`; the frontend sets it on every session
  it opens and on every change, so a running drag picks it up on the next frame. In `draw.rs` the
  whole ghost block (both the Spiro branch with `spiro_selection_objects` and the plain
  `swap.ghost_shown`) is skipped when the flag is off: no `build_drag_ghost` call, no clone of the
  committed objects (criterion 22). The clone-drop, row-drag, fixture and generator ghosts call
  `build_drag_ghost` from their own modules and are not gated. A release never reads the flag.
- **E8 Preferences store (criterion 19).** New `curvyo-ui-core/src/preferences.rs` ("The per-user
  preferences file `preferences.toml`"): format 1, one key `show_drag_ghost` (absent: `false`);
  unreadable or damaged text gives the defaults; unknown keys are kept on write so a newer build's
  keys survive. Desktop: `curvyo-app/src/preferences_file.rs` reads and writes it in
  `app_config_dir()` like `extensions_file.rs`; browser: `localStorage` key `curvyo.preferences`
  behind try/catch in `platform/host.ts`. Golden `curvyo-ui-core/tests/fixtures/preferences_v1.toml`
  (written and read back). Never in the document, history or sync. The pen window reads the file
  when it opens (Proposal). Where the row sits is the UX notes'.
- **E9 Node tool lasso, Frage 557 A (criteria 23 to 28).** Finding for the PO: the Select tool's
  lasso is a **touch line** (`hit_test_objects_along_with_artwork`, legend "Touch (line)"), not an
  enclosure; criterion 23's result (anchors inside, even-odd) is right for nodes, so the reuse is the
  gesture, not the hit rule, and "exactly as in the Select tool" should say so. Build: a
  behaviour-preserving first commit moves the line recording of `select_tool/gesture.rs`
  `LassoDrag` (dead zone, point spacing, `line_to`) into `ui-core/src/lasso_line.rs` ("The freehand
  line a lasso records from its press"); the Select tool uses it unchanged. A new
  `ui-core/src/node_lasso.rs` ("Which anchors of the editing set a closed lasso line encloses")
  holds the line and the enclosed anchors, refreshed per pointer event like `NodeMarquee` (bounding
  box prefilter, even-odd crossing count over the line closed back to the press, an anchor within
  `BOX_TOLERANCE`-style 0.001 mm of the line counts inside). `node_tool.rs` (past the size guide)
  gains only `Drag::Lasso(NodeLasso)` and the Alt test at a press on nothing; a press on a node,
  handle or segment ignores Alt. The release combines through the existing
  `SelectionCombine::from_modifiers` (Ctrl wins). Overlay `MarqueeOverlay::Lasso` with the closing
  segment drawn; legend and minus badge from `node_marquee.rs`.
- **E10 Alt reaches the page and Linux.** `"node"` joins the lone-Alt `preventDefault` tool list in
  `useEditorSession.ts`; the lasso cursor shows while Alt is held over nothing with no drag (as
  `select_cursor.rs`). KDE, xfwm and older GNOME take Alt+drag before the webview sees any event,
  so the app can neither prevent nor detect it: no in-app workaround (Frage 557 answered A), only
  the tooltip of criterion 27.
- **E11 Determinism and format.** Copies' tree ids come from Loro, anchor ids from the session
  minter, order from the stacking order; node runs walk path order; the lasso test uses `+ - * /`
  only. No `format_version` change: pasted objects use existing registers, the clipboard and marker
  are never saved, `preferences.toml` is a per-user file with its own format number.

## Customer answers (2026-12-06)

- **Frage 557 (Node lasso): answered A**, as designed (E9, E10).
- **Frage 558 (IMAGE-PASTE): answered B.** `0087` stays as it is: an image copied alone with Ctrl+C
  is the `0087` PNG copy (no marker, never in the same clipboard item as one) and Ctrl+V of a
  picture is the `0087` import centred on the last pointer position; Curvyo's own non-image objects
  and nodes paste in place. Ctrl+V order: (a) the marker matches: the held copy; (b) otherwise a
  picture or files: `0087`; (c) otherwise "Nothing to paste." (no fallback to the held copy). A
  selection mixing images and other objects is one object copy with the marker, images included,
  pasted in place (Proposal; amends `0087` criterion 13's mixed case). ADR 0113 decision 4, E3.

## Spec wording for the PO (no customer decision)

1. Criterion 23: the Select lasso is a touch line (E9); say "the Select tool's lasso gesture" and
   keep the enclosure result.
2. Criteria 3 and 6: a pasted text on path whose carrier was not copied goes back on its carrier
   +5 mm only for a paste on the same page of the same document; across pages or documents it keeps
   its straight placement (ADR 0113 decision 3). A clone pasted into another document becomes a
   path (criterion 5's "unless it was a clone" holds within the document).
3. Criteria 30 and 33: nodes of Spiro and B-spline paths are not copied; a target with another
   curve kind or a width profile gets a new object instead (E6).
4. Criterion 11: the `0178` menu Paste pastes the held copy only (ADR 0113 decision 4; there is no
   Edit menu).
5. Criterion 13 (Frage 558 B): the order loses rule (c) "a held copy"; it is (a) marker matches,
   (b) picture or files, (c) "Nothing to paste."; the test "a failed marker write still pastes by
   (c)" becomes "a failed marker write: the copy failure notice, then Ctrl+V gives the picture or
   'Nothing to paste.'"; add "plain text copied elsewhere after a Curvyo copy: 'Nothing to paste.'".
6. Criterion 14 (Frage 558 B): a selection of images only is the `0087` copy unchanged (topmost
   image's PNG, no marker) and empties the in-app clipboard; Ctrl+V imports it centred on the
   pointer. A selection mixing images and other objects is an object copy of all (marker, no PNG)
   and pastes in place (Proposal). Drop "What Ctrl+V does then is Frage 558" and close the Frage as B.
   `0087` criterion 13's second sentence ("a selection with other objects and exactly one image
   copies that image") gets a pointer to this rule.
