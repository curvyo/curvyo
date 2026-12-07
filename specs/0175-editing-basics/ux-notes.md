# 0175 Editing basics: UX notes

ux-engineer, 2026-12-06. Revision 1, written against `specification.md` (Draft, criteria 1 to 40,
Fragen 557 and 558 at their default A). Revision 1b (same day): Frage 558 answered **B**; images
follow the final criteria 13 and 14 and `adrs.md` E3 (section 2.1). Revision 1a (same day): the customer left the right-click
menu out of this story ("Only shortcuts. Split it out, it is polish."); the menu notes moved to
`specs/0178-canvas-context-menu/ux-notes.md`, which depends on this story. Revision 1c (2026-12-07,
`s4h2` amendment): the Node lasso's fill is the envelope (section 5.2, U3); it stays red.

Read with: `docs/design-system.md` conventions "No notice after a success", "Canvas notice slot",
"No operating tips by default", "Keyboard concept", "Marquee and lasso cursors", "Modifier keys
follow the keyboard", rows "Action notice", "Node marquee", "Marquee/lasso stroke weight", "Lasso
line dash pattern", "Marquee/lasso modifier-state legend", "Extensions group", "Properties panel:
File tab" (row "macOS"), "Properties panel: History tab" (row "Edit menu", withdrawn), the shortcut
table; `docs/ui-elements.md` §0 (Icon rule, States, Copy), §6, §15, §16;
`specs/0172-node-edit-overhaul/ux-notes.md` sections 17, 22, 23. Built code read:
`frontend/src/components/panel/FileTab.tsx`, `panel/ExtensionsGroup.tsx`, `panel/LayersTab.tsx`
(Duplicate), `curvyo-editor-wasm/src/session/key_table.rs`,
`curvyo-render-core/src/marquee_overlay.rs`.

Rules applied: keys only (customer 2026-12-06), no menu bar, no menu, no popup, no notice after a
success, notices only for what was skipped or refused, one accent, no new colour, no animation,
every button with a symbol, English sentence case. Every choice not fixed by a criterion is
**(Proposal)**, vetoable at the demo.

## 1. Where these notes differ from the criteria (for the PO)

U1, U6 and U8 (the menu's entries, the Duplicate glyph, the menu's Paste) moved to `0178`.

| # | Criterion | Spec text | These notes | Why |
|---|---|---|---|---|
| U0 | 11 | "Edit menu entries Copy, Paste, Duplicate show the same keys; Paste is greyed with nothing held" | **dropped**: no Edit menu and no other menu; the keys are the only route (section 2) | `0051` removed the menu bar; the customer left the right-click menu out of this story (2026-12-06, now `0178`) |
| U2 | 15 | the row "names itself so (checked, unchecked, `aria-checked`)" | a panel **toggle button** with `aria-pressed`, visible label "Show original while moving" (section 4) | switches were replaced by toggle buttons (`docs/ui-elements.md` §6, customer I12); the full sentence (about 290 px at 14 px) does not fit the 216 px label room of a 244 px panel toggle |
| U3 | 23 | the lasso "exactly as in the Select tool (`0014`: a free line closed by the straight line ...)" | the Select tool's lasso is an **open touch line** (`0014` criteria 16 to 20, green, selects what the line touches). The Node tool gets an **area lasso**: closed, even-odd inside, red like the node marquee (section 5). Superseded: the Select tool's lasso is a closed area since `s4h2` (`specs/s4h2-select-lasso-area/ux-notes.md`), green; amended 2026-12-07: the inside is the envelope, not even-odd (criterion 23) | a node is a point: a line rarely touches it, an area contains it. Same arming (Alt at the press), same cursor, same legend, same combine keys, so the hand does the same thing in both tools |
| U4 | 8 | the `0087` notice "nothing to paste" | text becomes **"Nothing to paste."** (the `0087` text "Nothing to paste: the clipboard has no image." is wrong once objects can be held) | the clipboard now holds objects and nodes too |
| U5 | 11, 40 | Ctrl+D "consumed so the bookmark dialog never opens"; in text edit Ctrl+D "belongs to the text" | in text edit mode the text editor **consumes Ctrl+D with no effect** (`preventDefault`); Ctrl+C and Ctrl+V keep their text meaning | the text editor has no Ctrl+D; unhandled, the browser opens its bookmark dialog over the text being typed |
| U7 | 27 (A) | the tooltip sentence "Alt: lasso. Your window manager may take Alt+drag; change it in its settings." | split: the Node tool's rail tooltip names "Alt+drag: lasso." on every platform; the window-manager sentence is a third line on **Linux only** (section 5.5) | the tooltip is 260 px wide; the sentence is useless on Windows and macOS |

## 2. Copy, Paste, Paste as new object, Duplicate: keys only

| Act | Keys (Linux, Windows, browser) | macOS | Button or menu |
|---|---|---|---|
| Copy | Ctrl+C | Cmd+C | none |
| Paste | Ctrl+V | Cmd+V | none |
| Paste as new object | Ctrl+Shift+V | Cmd+Shift+V | **none: a shortcut only** |
| Duplicate | Ctrl+D | Cmd+D | the existing Duplicate button of the Layers toolbar |

- **Discoverable** by the shortcut table of `docs/design-system.md` and the Layers tooltip below;
  nothing on the canvas lists them (no operating tips). The right-click route is `0178`.
- **Layers tab:** the Duplicate button's tooltip becomes "Duplicate (Ctrl+D)" ("Cmd+D" on macOS).
  Glyph, name and behaviour unchanged.
- **macOS native Edit menu:** unchanged: the predefined Undo, Redo, Cut, Copy, Paste, Select All
  act on a focused text field. On the canvas the page takes Cmd+C, Cmd+V, Cmd+Shift+V and Cmd+D
  first, as it already does for Cmd+Z and Cmd+A. **Check in the macOS build** that the predefined
  Copy and Paste items do not take Cmd+C and Cmd+V before the page when the canvas has focus. No
  items are added to that menu.

### 2.1 Images (Frage 558 B, criteria 13 and 14, `adrs.md` E3)

| Selection at Ctrl+C | What is copied | System clipboard | Ctrl+V |
|---|---|---|---|
| **Images only** (one or several, nothing else) | the `0087` picture copy, unchanged: the topmost selected image as PNG; the in-app clipboard is **emptied** | the PNG only, **no marker** | a new import **centred on the last canvas pointer**, as `0087` (trace mask back by fingerprint; size, rotation and adjustments do not carry over); Select tool, as `0087` |
| **Mixed** (at least one object that is not an image, also a group holding an image) | the object copy of criterion 2 for **everything**, images included | the marker only, **no PNG** | every copy **in place**, images with size, rotation, trace mask and adjustments (Frage 544 A); tool unchanged (section 3) |

- No notice after either copy (customer rule 2026-10-31; `0087` already has none).
- **Copy failure** (E3: the marker write is rejected, so the system clipboard still holds an
  older content): the in-app copy is forgotten (`clipboard_forget`) and a **refusal** shows in the
  canvas notice slot (`role="alert"`, 8 s): **"Could not copy. Nothing is on the clipboard from
  this copy."** (Proposal; it says what the maker must know: Ctrl+V will not paste this). The
  `0087` PNG failure keeps its own text "Could not copy the image: <short reason>.".
- Ctrl+D of an image is Duplicate, in place (criterion 4); unaffected by 552.

## 3. Selection, focus and feedback after Copy, Paste, Duplicate

| Act | Selection afterwards | Tool | Visible feedback (no notice) |
|---|---|---|---|
| Copy (objects or nodes) | unchanged | unchanged | none on screen; the screen reader region says it (section 8) |
| Paste of objects, Duplicate | the copies, previous selection dropped; in the Node tool the copies are the editing set with **no node selected** (criterion 40) | unchanged in every tool (criterion 35's rule for nodes, applied to objects too; Proposal; `0087`'s picture paste keeps its own rule) | the selection box on the copies, the new rows selected in the Layers tab, the History step "Paste" or "Duplicate" |
| Paste of nodes into the path (Node tool) | the pasted nodes; X and Y show their centre | Node | the node glyphs filled, the History step "Paste nodes" |
| Ctrl+Shift+V, or Ctrl+V of nodes outside a path | the new path; in the Node tool it is the editing set with **all its nodes selected** (criterion 34) | unchanged | the selection box or the selected nodes, the History step "Paste as new object" |

- **In place is invisible.** A paste or duplicate in place looks like no change except the box and
  the Layers rows; that is the customer's LightBurn habit (Frage 544 A) and stays. No flash, no
  offset, no notice.
- **Off screen** (Proposal): when every copy lies outside the visible canvas (a paste from another
  page or document whose view differs), the view pans by the smallest amount that brings the
  copies' box 24 px inside (the Tab walk's rule of `0172` 18.2), at once, never a zoom. A copy that
  is partly visible causes no pan.
- The focus stays on the canvas.

## 4. Preferences: "Show original while moving"

There is no Preferences surface today. The smallest one consistent with the design system is a
**Preferences group in the File tab**, the place of the only per-user app settings that exist
(Extensions group, export options), and no new tab, dialog or menu.

| Item | Spec |
|---|---|
| Place | File tab, **directly before the Extensions group** (after Quit on the desktop, after the workspace block in the browser), so nothing above it moves. In both builds |
| Heading | "Preferences", `SECTION_HEADING` (as "Extensions"), `section aria-label="Preferences"`, no caption line |
| Control | `ToggleButton look="panel"`, 244 x 28 (36 coarse), glyph **`Ghost`** (the customer's word for it; Proposal), label **"Show original while moving"**; pressed = on. Off on a fresh profile (criterion 15) |
| Tooltip | `side="left"`: "Show original while moving" / muted line "Also while scaling, rotating and skewing." (what the setting covers; a state, not a tip) |
| Name | `aria-label` = the visible label (WCAG 2.5.3); `aria-pressed`; `aria-description` "Also while scaling, rotating and skewing." |
| Kept | per user: desktop `preferences.toml` beside `extensions.toml` (architect names the file); browser `localStorage` key `curvyo.show-drag-original`, try/catch, unreadable gives off. Not in the document, no History step, no dirty mark, no notice (criterion 19) |
| Effect | the next frame, also during a running drag (criterion 19); nothing else on screen changes |
| Focus | Space or Enter toggles; a mouse press returns the focus to the canvas (toggle rule) |

Later preferences are added to this group, one toggle row each; when a second kind of control is
needed the group becomes its own tab (a customer question then).

## 5. Node tool lasso (Frage 557 A)

### 5.1 Before the press

- **Cursor.** Alt held, no button down, the pointer over the canvas where a press would start a
  marquee (no node, handle or segment of the editing set under it): the **lasso cursor** (the
  existing glyph: pointer arrow with a dashed squiggle, white halo under black, hotspot at the tip,
  `crosshair` fallback). Over a node, handle or segment the Node tool's own cursor stays even with
  Alt (Alt has no effect there, criterion 28), so the cursor never promises a lasso that the press
  will not make. In the frame Alt goes down or up, pointer at rest (key tracking by `code`).
- **Badges.** Ctrl held: the minus badge (as the node marquee, `0053`), also together with Alt.
  Shift: no badge (as today).
- Alt alone is `preventDefault`ed in the Node tool (criterion 26), so no browser or Windows menu
  takes the focus.

### 5.2 During the drag (the rubber band)

| Part | Look |
|---|---|
| Line | the whole drawn path, every loop of it (amended 2026-12-07, Proposal), 1.5 px screen-space, dashed 4 on / 3 off (row "Lasso line dash pattern"), in **`--marquee-contain`** (the node marquee's red; a point is inside or not, so there is no touch mode; the Select lasso is green since the amendment of `s4h2`, this one stays red) |
| Closing side | the straight line from the pointer back to the press point, the same line look, so the shape always reads closed |
| Fill | the **envelope** in `--marquee-contain-fill` (12 %), as the node marquee box (amended 2026-12-07, was the even-odd interior): every region the closed path separates from the outside, holes of overlapping, spiralling or self-crossing loops included, filled once with no gap and no double-alpha overlap; it shows exactly the area that selects |
| Pre-selection rings | on every node of the editing set inside the area, the node marquee's 18 px ring (`--hover-box`, 65 %, white casing), live per frame (`0053` row "Node marquee") |
| Legend | the modifier-state legend by the pointer: "5 nodes · Replace", "5 nodes · +Add", "5 nodes · −Remove" ("1 node", "0 nodes"), placement rules of the row (flips at the Node bar) |
| Cursor | the lasso cursor from the press to the release, also if Alt is let go mid-drag (the shape was decided at the press) |
| Draw order | above artwork and node glyphs, under the legend (DOM); as the node marquee |
| Drag threshold | 3 px from the press, as the marquee; under it the release is a click on nothing (clears the node selection, unchanged) |
| Points | stored at 2 screen px spacing at least, so a long lasso stays cheap (Proposal) |

Shift and Ctrl change only the legend word and the badge, live, and apply at the release
(criterion 24: none replaces, Shift adds, Ctrl removes, Ctrl wins). Escape cancels in the frame of
the key and restores the selection before the press (criterion 25).

### 5.3 After the release

The rings, line, fill and legend go in the release frame; the selected nodes show filled; the X and
Y fields follow. A selection change, no History step. No notice, also for 0 nodes.

### 5.4 Rail tooltip

The Node tool's muted line (`0172` 18.4) becomes: "Arrows nudge 1 mm, Shift 10 mm. Tab selects the
next node. Ctrl+A selects all. Alt+drag: lasso." (it names keys, as the line does today).

### 5.5 Linux: Alt+drag taken by the window manager

- **Under A (default):** on Linux only (desktop and browser), a third tooltip line, muted: "Some
  window managers take Alt+drag; change that in their settings." No other route (criterion 27).
  The rectangle marquee, Shift and Ctrl keep working there.
- **Visible fallback, only if the PO and the architect agree to put Frage 557 B to the customer**
  (it adds a Node bar control, which `0172` Interplay forbids without an amendment): a **Lasso**
  toggle, `ToggleButton look="icon"`, glyph `Lasso` (the Trace mask's Lasso: the same act), 28 x 28,
  in its own `role="group"` "Selection" as the **first** group of the Node bar (selection before
  node acts; the order of `0172` 17 shifts right by 40 px once, then stays). Pressed: the next press
  on nothing draws the lasso without Alt, the lasso cursor shows over empty canvas; it releases
  itself after that one gesture (release or Escape) and on a tool change. Name and tooltip "Lasso
  (Alt+drag)", `aria-pressed`. Escape with it pressed and no drag releases it (the cascade's "tool
  state" step, before clearing nodes). Not in the Pen window. Ctrl and Shift combine as with Alt.
  I do not recommend B before the customer has tried A after the Alt fix of criterion 26.
- Rejected: "a tap of Alt arms the lasso" (no chrome, but an invisible mode that the next drag
  springs on the maker; a lone Alt is also the key the fix of criterion 26 suppresses).

## 6. Notices

Canvas notice slot for everything a key causes. Status 3 s (5 s over 70 characters); hint 2 s;
refusal in the validation chip look, `role="alert"`, 8 s.

| When | Kind | Text |
|---|---|---|
| Ctrl+C or Ctrl+D, nothing selected (criteria 8, 29) | hint, 2 s | "Nothing selected." |
| Ctrl+V, nothing held, no picture (8, U4) | status | "Nothing to paste." |
| Ctrl+C of objects or nodes, the marker write rejected (13, E3; the in-app copy is forgotten) | refusal | "Could not copy. Nothing is on the clipboard from this copy." |
| Ctrl+C of images only, the PNG write failed (`0087`, unchanged) | refusal | "Could not copy the image: <short reason>." |
| Some selected objects locked or hidden (9) | status | "2 locked objects were not copied." / "…were not duplicated." / "1 hidden object was not copied." / "1 locked and 2 hidden objects were not duplicated." |
| All selected objects locked or hidden (9) | refusal | "Locked objects cannot be copied. Nothing was copied." / "Hidden objects cannot be duplicated. Nothing was changed." (mixed: "Locked and hidden objects …") |
| Paste into a locked, hidden or read-only target (9) | refusal | "The layer Cut is locked. Nothing was pasted." ("is hidden", "is read-only"; a read-only group: "This group is read-only. Nothing was pasted.") |
| Pen with an unfinished path, Ctrl+V or Ctrl+D (12) | hint, 2 s | "Finish the path (Enter) or cancel it (Esc) first." (existing text) |
| Node copy with single nodes left out (31) | status | "2 single nodes were not copied." ("1 single node was not copied.") |
| Node copy with no run of two (31) | hint, 3 s | "Select at least two connected nodes." |
| Paste of nodes into a locked or hidden path, read-only group (38) | refusal | "The path is locked. Nothing was pasted." ("is hidden"; "This group is read-only. Nothing was pasted.") |

**Silent, on purpose:**

- After every success (copy, paste, duplicate, node paste): no notice (customer rule 2026-10-31).
- **Paste and duplicate under an open `0172` bar** (criterion 37): consumed with no effect and
  **no notice**, as `0172` 22 decided for Delete, the arrows and Ctrl+Z. The open bar on screen is
  the reason, and a notice would sit over its readout. Ctrl+C works and is silent.
- Key repeat, Ctrl+V repeats and the `paste` event after a repeat: ignored, no notice.
- Ctrl+X: unhandled (no claim), no notice.

## 7. Keys and the conflict check

| Key | Meaning here | Checked against | Result |
|---|---|---|---|
| Ctrl+C (Cmd+C) | copy objects, or nodes in the Node tool | `key_table.rs`: no C binding (Ignore); `0087` image copy (`isCopyChord`, window capture): folded into the one key path (E3), which writes **either** the PNG (images only, no marker) **or** the marker (anything else, no PNG), never both (criterion 14); text edit sink owns it (`0074`); fields keep it (`keepsClipboard`); Shift+Ctrl+C (browser inspector) stays unhandled; `0172`: allowed under a bar | free on the canvas |
| Ctrl+V (Cmd+V) | paste objects, or nodes into the path (Node tool) | `0087` `paste` event (one paste per press; the event after a handled keydown or a repeat is ignored); text edit, fields, alert dialog keep it; Workspace tree Ctrl+V on a folder (tree focus only); `0172` bar: consumed, no effect | free on the canvas |
| Ctrl+Shift+V (Cmd+Shift+V) | paste nodes as a new object; with objects held, as Ctrl+V. **A shortcut only**, no button | `key_table.rs` and the frontend: no binding. Chrome and Firefox: "paste as plain text" in editable fields only, but a `paste` event still fires: it must not paste a second time. Safari: Cmd+Shift+V unbound (Paste and Match Style is Cmd+Opt+Shift+V). Windows: Win+V is the clipboard history, not this | free; **check in Chrome and Firefox** that one press gives one paste |
| Ctrl+D (Cmd+D) | duplicate objects (also in the Node tool, never nodes) | browser bookmark: `preventDefault` on the canvas, as the Fonts list does; Fonts, Preview grid, CNC tools, Fabrics, machine rows keep their Ctrl+D (list focus); Shift+Ctrl+D stays the Document tab; Alt+D (address bar) not involved; text edit: consumed, no effect (U5) | free on the canvas; **check Safari Cmd+D** is stopped by `preventDefault` |
| Alt (Node tool) | arms the lasso at the press | lone-Alt `preventDefault` list gains `node`; Alt+Arrow stays `0140` framing; Alt+Left/Right in the Layers list (list focus); Linux window managers (5.5) | as criterion 26 |
| Tab, Shift+Tab, Enter, Ctrl+Delete, Ctrl+Backspace (`0172`) | unchanged | no overlap with C, V, D. After a node paste the nodes are selected, so Tab walks from the last pasted node and Enter focuses X (criterion 39) | no clash |
| Ctrl+X | none | `0172` and this spec claim nothing; Workspace tree Ctrl+X marks (tree focus) | stays free on the canvas |

Gate (as every chord): canvas or a non-typing control focused, no drag, no entry chip, no IME
composition, no alert dialog, once per press (`repeat` consumed with no effect), Alt refused,
Shift refused except Ctrl+Shift+V. Sketch workbench: unhandled.

## 8. Accessibility

- **Screen reader** (visually hidden polite `role="status"` of the canvas, the Select all
  precedent): "Copied 3 objects.", "Copied 6 nodes.", "Pasted 3 objects.", "Duplicated 3
  objects.", "Pasted 6 nodes.", "Pasted a new path." Nothing is drawn for them; they exist because
  copy and an in-place paste have no visible change.
- **Keyboard:** every act of this story is a key; nothing needs the pointer except the lasso
  (below).
- **Preferences toggle:** one Tab stop in the File tab's order, `aria-pressed`, name equals the
  visible label, focus ring per §0 States.
- **Lasso:** a path-based gesture; the single-pointer alternative is the rectangle marquee, the
  keyboard ones Ctrl+A and the Tab walk (WCAG 2.5.1). The legend is `aria-hidden`; the node count
  after the release is in the status bar and the X/Y fields' description, as for the marquee.
- **Contrast:** the red line and fill are the node marquee's (3.2:1 on the canvas); the cursor has
  its white halo.
- **Notices:** status `role="status"`, refusals `role="alert"`; never colour alone.
- **Motion:** none (no flash on paste, no animated pan).
- **Hit targets:** panel toggle 28 px (36 coarse).

## 9. Strings (English, sentence case)

| Where | Text |
|---|---|
| Layers toolbar | tooltip "Duplicate (Ctrl+D)" (macOS "Duplicate (Cmd+D)") |
| Preferences | heading "Preferences"; toggle "Show original while moving"; muted "Also while scaling, rotating and skewing." |
| History steps | "Paste", "Duplicate", "Paste nodes", "Paste as new object" |
| Node rail tooltip | "… Ctrl+A selects all. Alt+drag: lasso."; Linux line "Some window managers take Alt+drag; change that in their settings." |
| Lasso legend | "5 nodes · Replace", "5 nodes · +Add", "5 nodes · −Remove", "1 node", "0 nodes" |
| Lasso toggle (557 B only) | name and tooltip "Lasso (Alt+drag)" |
| Notices | the texts of section 6 |
| Screen reader | the texts of section 8 |

Plurals as `penText.ts`. Sentences are written once in a new `lib/clipboardText.ts`; Rust sends
codes and counts (the `penText.ts` pattern).

## 10. States

| State | Keys |
|---|---|
| Nothing selected, nothing held | C, D: "Nothing selected."; V: "Nothing to paste." |
| Nothing selected, objects held | V pastes |
| Nodes held, Node tool, a path in the editing set | V into the path, Shift+V a new path |
| Nodes held, another tool | V and Shift+V make a new path (criterion 35) |
| Operation bar open | V, Shift+V, D consumed silently; C copies |
| Text being edited | C, V: the text's; D: consumed, no effect (U5) |
| Pen with an unfinished path | V, D: hint; C copies |
| Large selection (2,000 objects) | one step, no busy state unless the paste takes over 150 ms; then the canvas notice "Pasting…" (status) until done, `aria-busy` on the root (the Import precedent) |

## 11. For `docs/design-system.md` when built (list only; not edited now)

- **Shortcut table, new rows:** "Copy (objects; nodes in the Node tool): Ctrl+C"; "Paste: Ctrl+V";
  "Paste as new object: Ctrl+Shift+V (no button)"; "Duplicate in place: Ctrl+D"; "Select nodes by
  lasso: Alt at the press on nothing (Node tool); Shift adds, Ctrl removes".
- **Shortcut table, amended rows:** "Paste an image" (still centred on the pointer, for a picture
  from Curvyo or another program; a later Curvyo object copy wins by its marker; "Nothing to
  paste."; the "There is no object clipboard" sentence removed); "Copy an image" (**images only**:
  `0087` unchanged, PNG and no marker, the in-app clipboard emptied; **a mixed selection** is the
  object copy, images included, pasted in place, no PNG; the copy-failure refusal "Could not copy.
  Nothing is on the clipboard from this copy."); "Select nodes by box" (Alt arms the lasso, no
  longer "Alt nothing").
- **Keyboard concept:** remove Ctrl+D from "Reserved, not built"; add C, V, Shift+V, D to the
  chord class.
- **New rows:** "Preferences group" (File tab, section 4); "Node lasso" (section 5.2, beside
  "Node marquee"); "Lasso toggle" only if Frage 557 B.
- **Amended rows:** "Node marquee" (the lasso shares legend, rings and badge); "Marquee and lasso
  cursors" (also the Node tool, only where a press would start a marquee); "Extensions group"
  ("until a Preferences surface exists" becomes "after the Preferences group"); the Node tool rail
  tooltip; "Properties panel: Layers tab" (Duplicate tooltip with Ctrl+D).
- **ui-elements §0 "Common symbols", feature-specific line:** Show original while moving `Ghost`.
- **Interaction conventions, "Blue new, black old":** the ghost of the committed objects is a
  per-user preference, off by default.

## 12. Questions

None for the customer from these notes. U0, U2 to U5 and U7 go to the PO as criterion amendments.
The Preferences file name goes to the architect. Frage 557 B (section 5.5) is put to the customer
only if the PO and the architect agree; default A.
