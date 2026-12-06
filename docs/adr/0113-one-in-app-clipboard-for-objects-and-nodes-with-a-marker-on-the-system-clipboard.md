# ADR 0113: One in-app clipboard for objects and nodes, held per window, with a marker on the system clipboard

**Status:** Proposed 2026-12-06 (architect); number 0113 to be reserved on `main` (next free after
0112). Not `needs-customer`: no new crate, no new dependency, no `format_version` change, the
clipboard is never written to disk, and the only thing put on the system clipboard is a random
marker with no content (nothing leaves the machine). Spec `specs/0175-editing-basics` slices 1 and 4
(criteria 2 to 14, 29 to 40). **Frage 558 answered B by the customer on 2026-12-06**: the `0087`
image copy and picture paste stay exactly as they are; revised the same day (decision 4, the
image options, consequences). Extends
[ADR 0084](0084-document-library-index-read-only-sources-and-copy-import.md) §6 (the `Fragment` owned value and
`copy_roots`). Leaves the `0087` image clipboard (`specs/0087-image-clipboard-and-drop/adrs.md`
decisions 1, 2, 3 and 5) unchanged and supersedes its decision 7 (no own MIME type beside the PNG).
Uses [ADR 0015](0015-node-references-and-ancestor-resolved-state.md) (linked clones, `specs/0049`) and [ADR 0022](0022-texts-on-carriers-and-text-clones.md) (the removal rules
of a clone and of a text on path), [ADR 0096](0096-pen-window-a-second-webview-with-its-own-session-kept-equal-through-a-local-bridge.md)
(the pen window bridge).

## Context

Curvyo has no object copy and paste. What exists: `Document::duplicate_objects` (whole subtrees,
clip groups, clones, texts on path, placements; one commit), `Fragment` (ADR 0084: objects taken out
of one document as an owned value and inserted into another with `copy_roots`, stamped
`came_from`), the `0087` image clipboard (Ctrl+C writes the topmost image as PNG with
`navigator.clipboard.write`; Ctrl+V reads the page's `paste` event) and the in-session
`copy_adjustments` precedent. A `Session` is made per document (`WasmSession::open`), so a value
held by a session dies on a document switch; the pen window is a second webview with its own wasm
instance and session (ADR 0096).

The spec asks for: a snapshot at Ctrl+C (later edits of the originals do not change the paste),
paste in place, across pages and documents in the same app run, objects and nodes in one clipboard
where the last copy wins, also against a picture copied in another program, and nothing written to
disk. Frage 558 B adds: an image copied in Curvyo stays the `0087` copy (PNG on the system
clipboard) and pastes as the `0087` import centred on the last pointer position; only Curvyo's own
non-image objects (and nodes) paste in place.

## Options

**Where the clipboard lives.**
- **A. One clipboard per window, a shared handle every session of that window holds** (chosen):
  the frontend makes one `WasmClipboard` at start (`Rc<RefCell<Clipboard>>` inside) and hands it to
  each session it opens; a session without one (tests, library previews) has a private one. The
  key table and the Edit menu reach it through the session, so Rust decides every case.
- B. A `thread_local!` global in `curvyo-editor-wasm`: hidden state, shared by unrelated tests,
  invisible in signatures. Rejected.
- C. Moved from the old session to the new one on a document switch: breaks as soon as two sessions
  live at once (library preview, pen window) and loses the copy on any failed switch. Rejected.
- D. Kept in `document-core`: a clipboard is not document data and must outlive the document.
  Rejected; `document-core` only provides the owned copy and the paste command.

**What an object copy holds.**
- **A. A `Fragment` taken at Ctrl+C** (chosen): `Document::extract_clipboard(roots, placed)`, the
  ADR 0084 extraction with two differences: references that leave the copy (a linked clone whose
  original was not copied, a text on path whose carrier was not copied) are **kept as recorded
  source ids**, not repaired at extraction; and its paste writes no `came_from`. Snapshot semantics
  for free (a private copy), asset bytes owned (images, embedded fonts), placements baked as ADR
  0084 decision 6 does, and the same code for the same and another document.
- B. Copy the roots with `copy_roots` into a fresh empty `Document`: cost grows with the copy, not
  the source, but placed pages and the outside references need their own path. Kept as the
  fallback if the copy cost of A shows up in `0176`'s measurements (one `private_copy` per Ctrl+C).
- C. Ids plus the Loro frontiers, forked at paste: cheapest copy, but the source document must stay
  alive and a paste after closing it needs the handle kept anyway. Rejected for now.

**Last copy wins against the system clipboard.**
- **A. A marker in the system clipboard's text** (chosen): every Curvyo copy of objects or nodes
  writes the text `curvyo-copy:<16 hex digits>` (random, made by the frontend from
  `crypto.getRandomValues`, no content) with `navigator.clipboard.writeText` inside the key press.
  An `0087` image copy writes no marker (next option group).
- B. Compare clipboard timestamps: browsers expose none. Rejected.
- C. Put real content (SVG) on the system clipboard: out of scope (`0087` later slice), and it is
  data leaving Curvyo. Rejected for this spec.

**An image in the copy (Frage 558 B).**
- **A. Images alone take the `0087` path, anything mixed is an object copy** (chosen): a selection
  whose top-level units are all image objects is the `0087` copy, unchanged (PNG only, no marker,
  the in-app clipboard emptied); a selection with at least one other unit is an object copy of every
  unit, images included as image objects, with the marker and no PNG. One rule on the top-level
  units, one system clipboard item per copy, and the layout the user selected survives the paste.
- B. The marker in the same `ClipboardItem` as the PNG (the earlier default, Frage 558 A): rule (a)
  would then paste the image object in place, which the customer declined. Rejected.
- C. Mixed selection: the `0087` PNG of the topmost image (`0087` criterion 13 literally) and the
  other objects held without a marker: one system clipboard item cannot carry both, so Ctrl+V pastes
  either the picture or the rest and silently drops the other. Rejected.
- D. Mixed selection: an object copy of the non-image units only, the images dropped with a notice:
  breaks the selected layout and adds a notice for an ordinary copy. Rejected.

## Decision

1. **Clipboard value** (`curvyo-editor-wasm/src/session/clipboard.rs`, "The window's one clipboard
   of objects or nodes"): `enum Clipboard { Empty, Objects(ObjectCopy), Nodes(NodeCopy) }` plus the
   marker of the copy that filled it. `ObjectCopy` = the `Fragment` of decision 2, the source
   session's token (a number the shared handle gives each session it serves) and the source page's
   top-left corner in document mm. `NodeCopy` is decision 5's pure value. A copy replaces the whole
   value (one clipboard, criterion 29). It is never serialised to disk.
2. **Object copy** (`curvyo-document-core`, new `clipboard_take.rs` "The object clipboard's copy
   taken out of a document"): the roots are the selection's top-level units (a selected group as a
   whole, as Ctrl+D), locked and hidden ones removed and counted by the session (criterion 9). Style,
   operation assignment, name, group structure, clip groups and generator parameters come along
   because every register of a copied node does (`copy_roots`).
3. **Object paste** (new `clipboard_paste.rs`, "The paste of a clipboard copy into a document"):
   `Document::paste_clipboard(&Fragment, PasteTarget { offset, same_source, anchor_ids })`, one
   commit labelled `paste`, copies at the end of the drawing parent (the active layer; the Layers
   tab's target layer; "Initial Layer" made in the same step), assets inserted by hash under the asset
   budget ADR 0084 uses (refused whole over the budget), no `came_from`. Offset = target page corner minus the
   recorded source page corner (criterion 6; zero on the same page). Outside references resolve per
   paste: **same source session** and the referenced object still exists: a clone stays a clone of
   its original (criterion 5); a text on path goes back on its carrier, shifted by
   `DUPLICATE_TEXT_SHIFT` when the offset is zero, exactly as Duplicate. Otherwise the removal rule
   of ADR 0015 (`0049`) / ADR 0022 applies (the clone becomes a path, the text keeps its straight placement), as
   a fragment insert does. Anchor ids are minted by the target session's minter.
4. **Ctrl+C takes one path, Ctrl+V picks one source (Frage 558 B).**
   - **Ctrl+C in the Select tool** decides on the copy's top-level units (decision 2, locked and
     hidden removed): none: "Nothing selected.", clipboard untouched. **All image objects** (one or
     several; a group, clip group or clone holding an image is not an image object): the `0087` copy
     unchanged (the topmost image's PNG, its `ClipboardItem` holds `image/png` only, **no marker**,
     `0087` criteria 12 to 15 and its notices); the in-app clipboard becomes `Empty` at the key
     press, so a menu Paste cannot bring back an older copy. **No image, or images mixed with other
     units** (Proposal): an object copy of every unit, images included as image objects (transform,
     trace mask, adjustments), the marker written with `writeText`, no PNG.
   - **Ctrl+C in the Node tool**: a node copy (decision 5) and the marker; images play no part.
   - **Ctrl+V** (a pure function in `curvyo-ui-core` beside `paste_rank`): the keydown is not
     prevented, so the page's `paste` event follows; it passes the clipboard text and the best
     picture rank. Order: (a) the clipboard text equals the held copy's marker (clipboard not
     `Empty`): paste the held copy (objects in place, nodes per decision 6, `as_new` only here);
     (b) otherwise a picture or local files: the `0087` import unchanged, centred on the last canvas
     pointer position (view centre without one), its fingerprint mask memo included; (c) otherwise
     the notice "Nothing to paste.". There is **no fallback** to a held copy whose marker is no
     longer on the system clipboard: plain text copied elsewhere afterwards gives (c).
   - **A failed marker write** (the `writeText` promise rejects): the page calls
     `clipboard_forget(marker)`, which empties the clipboard only if it still holds that marker (a
     later copy is kept), and shows the copy failure notice (text: the UX notes). The menu Paste
     (`0178`) uses the held copy only and never reads the system clipboard (no permission prompt).
5. **Node copy** (`curvyo-ui-core/src/node_copy.rs`, "The subpaths a node copy takes from the
   selected nodes"): `NodeCopy { subpaths: Vec<(Vec<CopiedNode>, bool)> }`, `CopiedNode` = point in
   document mm, `handle_in` and `handle_out` as offsets, `AnchorKind`; runs per criteria 30 to 32;
   single nodes are counted, not copied. Bézier paths only: a Spiro or B-spline path, a primitive,
   a clone or a tiling instance contributes none. No source ids are kept.
6. **Node paste**: into the object, a new `Document::add_outlines(path, outlines, label)`
   (`curvyo-document-core`, over the crate-private `append_outlines`; appended last, so outline
   numbers that operation records and text carriers name do not move), commit `paste_nodes`.
   `rewrite_outlines` (ADR 0110) is **not** used: it rewrites existing outlines in place and cannot
   add an outline or set its closed flag. A target must be a Bézier path without a width profile;
   otherwise the paste makes a new object. As a new object (Ctrl+Shift+V and criterion 35):
   `create_outlines` with the Pen's default style inside a `Document::batch` labelled `paste_nodes`.
   Every pasted anchor gets a fresh minted id.
7. **Second window.** The pen window (ADR 0096) shares the clipboard over the bridge (Proposal, the
   last task of slice 1, cuttable): a copy sends the marker with either the node copy's values or
   the copied root ids and the Loro frontiers of the copy; the receiving window takes its own
   `extract_clipboard` from its equal document at that version on paste. A message type in
   `ui-core::window_bridge`, not a file format. Browser tabs do not share (separate wasm instances).

## Consequences

- No `format_version` change: a paste writes ordinary objects with existing registers; the clipboard
  and the marker are never saved. Determinism: ids from Loro and the session minter, order by
  stacking order; the marker is the only random value and never enters a document.
- The system clipboard loses its previous content on every Curvyo copy, as with any program's copy:
  the marker for objects and nodes, the PNG for an image copy (`0087`).
- An image never pastes in place by Ctrl+V when copied alone; copied with other objects it does.
  The mixed rule amends the second sentence of `0087` criterion 13 (a mixed selection no longer
  copies its one image as PNG) (Proposal, vetoable at the demo). `0087` decision 7's own MIME type
  beside the PNG is dropped.
- Ctrl+V after plain text was copied elsewhere shows "Nothing to paste." even with a held copy;
  the last copy wins exactly.
- A clone pasted into another document becomes a path silently (Proposal: no notice; `0137` has one
  for imports).
- Ctrl+C costs one `private_copy` of the source. If `0176` measures it as too slow on large
  documents, option B replaces the extraction without changing the clipboard value.
