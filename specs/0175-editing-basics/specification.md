# Editing basics: copy, paste, duplicate, the move ghost and Node tool selection

Status: Draft (needs a check of what exists first, criterion 1; ADR and UX notes later)
Priority: Must
Origin: Customer (2026-12-06, translated, LightBurn habits): Ctrl+C and Ctrl+V of objects and Ctrl+D duplicate do not work; moving and scaling shows a ghost "shadow" of the old place that often disturbs; in the Node tool Alt+lasso does not work; copy nodes and paste them.
Depends on: `0087-image-clipboard-and-drop` (Done: Ctrl+V of a picture, Ctrl+C of an image object), `0172-node-edit-overhaul` (in main), `0067-clipping` (Done), `0020-undo-redo`, `0053-node-marquee-selection`.
Interplay: with `0172` slice 5 (section "Interplay with 0175 and 0176" there): this spec owns Ctrl+C, Ctrl+V, Ctrl+Shift+V, Ctrl+D and Alt on a lasso; `0172` owns Tab, Shift+Tab, Delete, Ctrl+Delete and the Node bar controls; Ctrl+D in the Node tool duplicates objects, never nodes; paste, duplicate and delete are refused while a `0172` preview bar is open.

## User value

As a maker I want the copy, paste and duplicate keys every drawing program has, a canvas without a ghost I did not ask for, and a Node tool that subtracts with Alt and pastes nodes, so that I do not leave the keyboard to do the basics.

## What exists (to be verified in slice 1, read 2026-12-06)

`0087` made Ctrl+V and Ctrl+C work for pictures (`clipboard_glue.rs`, image clipboard in `curvyo-editor-wasm`). I found no object copy of vectors, no Ctrl+D handler on the canvas (Ctrl+D appears only in list rows: fonts, fabrics, CNC tools), and no Node tool paste. Criterion 1 turns this into a fact before anything is built.

## Slices

| Slice | Delivers | Criteria |
|---|---|---|
| 1 | Copy, Paste and Duplicate of objects (Ctrl+C, Ctrl+V, Ctrl+D), in place | 1 to 8 |
| 2 | The move and scale ghost as a switch, off by default | 9 to 11 |
| 3 | Node tool: Alt+lasso subtracts (bug) | 12 to 13 |
| 4 | Node tool: copy nodes, Ctrl+V into the object, Ctrl+Shift+V as a new object | 14 to 19 |

## Acceptance criteria

### Slice 1: Copy, paste, duplicate

1. First step of slice 1: a short list in the PR of what Ctrl+C, Ctrl+V and Ctrl+D do today per object kind (path, primitive, text, group, image, generator object, clone) and which of them are broken; no code is changed before this list exists.
2. Given selected objects on the canvas, when Ctrl+C and then Ctrl+V are pressed, then copies appear at the original position (Frage 544 A, answered), selected, in the stacking order of the originals directly above them, and the originals are no longer selected.
3. Given selected objects, when Ctrl+D is pressed, then the same result as 2 without touching the clipboard.
4. Copies get new ids, keep style, operation assignment and group structure; a pasted clone stays a clone of its source (`0063`).
5. Paste into another page of the same document goes to the same position on that page; paste into another document keeps the position inside the page.
6. Ctrl+V with a picture or SVG text on the clipboard and no copied objects keeps the behaviour of `0087`; a copied object wins over an older picture only when it was copied later.
7. One Paste or Duplicate is one undo step; Edit-menu entries Copy, Paste, Duplicate show the same keys; macOS uses Cmd.
8. No key fires while a text field or the text tool's caret has focus.

### Slice 2: The ghost (Frage 545 A, answered)

9. Given the preference "Show the original while moving or scaling", when it is off (default), then moving or scaling an object shows only the moving object, no ghost at the old place.
10. When it is on, then the ghost shows as today.
11. The preference is stored per user (Preferences, not in the document) and applies to the Select tool's move, scale, rotate and skew.

### Slice 3: Alt+lasso in the Node tool

12. Given the Node tool with some nodes selected, when a lasso (or marquee) is drawn with Alt held, then the nodes inside are removed from the selection and the others stay selected; Shift adds, plain replaces (`0053`).
13. A marquee with Alt over nothing leaves the selection unchanged, and one lasso is one selection step.

### Slice 4: Copy and paste of nodes (Frage 544 covers copies, not this)

14. Given selected nodes in the Node tool, when Ctrl+C is pressed, then the nodes with their handles and the segments between them are copied.
15. When Ctrl+V is pressed in the Node tool, then the pasted nodes join the current object as an added subpath (nodes of an edited object stay; the pasted ones are selected), at the copied position.
16. When Ctrl+V is pressed in any other tool, then the copied nodes become a new path object at the copied position, selected.
17. When Ctrl+Shift+V is pressed in the Node tool, then the pasted nodes become a new object, even in the Node tool, and the Node tool then edits that new object.
18. Copied selections of whole objects and of nodes use one clipboard: the last copy wins.
19. Each paste is one undo step.

## Out of scope

- Paste in place with offset options, "Paste style", Paste in front/behind (later, Proposal).
- Moving the ghost to other tools (Pen, Shapes).
- Clipboard exchange with other programs for vectors (SVG text on the clipboard): a later slice of `0087`.

## Open questions

**Frage 544 (COPY-PLACE), answered A (customer 2026-12-06): Where do pasted and duplicated objects land?** A: Ctrl+V pastes where the copy was and Ctrl+D duplicates in place, both selected afterwards (LightBurn habit, default); B: offset 5 mm.

**Frage 545 (GHOST-SWITCH), answered A (customer 2026-12-06): Where is the ghost switch?** A: a Preferences switch "Show the original while moving or scaling", off by default (default); B: a switch in the Select tool's bar.

## UX notes

(ux-engineer: the Preferences row, the Edit menu entries.)

## Links

Requirements: R-EDIT-012, R-EDIT-058  PR: none yet
