# 7v46 Add page by a plus on the canvas, and a moved image on a laser page: UX notes

ux-engineer, 2026-12-16; rewritten 2026-12-17 after the customer's feedback on PR #718 (the plus
was too small, the dropdown menu is not wanted, the machine could not be chosen or changed well).
Written against `specification.md` criteria 1 to 50 (6 to 8 replaced, 29 to 50 new; Frage b84g
superseded). **Revised again 2026-12-17** to the customer's approved mockup
`mockup-add-page-list.png` (the built list under the plus was rejected): one box, the plus on the
box's grey without a tile, a flat list of Drawing, Sketch and one row per configured machine, one
press adds (Frage cgkx B). Machine lines, inline machine lists and the per-kind remembered machine
are gone. §2, §3 and §5 are rewritten; §1.6, §1.7 (for the list) and §1.9 are withdrawn in place.
The label controls (§7) and the image drag (§6) are unchanged. Criterion numbers below are those of
the spec before this revision; the product owner aligns them.

Read with: `docs/design-system.md` rows "Add page group (`0098`)", "Kind chip", "Kind chip places",
"Machine block (profile picker)", "Page activation", "Drag ghost", the Interaction conventions
"Inline delete confirm", "Armed action" and "List row"; `docs/ui-elements.md` §0 (sizes, states),
§5, §11, §12, §15. Built code read: `PageFrames.tsx` (label, `ViewToggle`), `AddPagePlus.tsx`,
`lib/addPagePlus.ts`, `InlinePickList.tsx`, `ui/rename-field.tsx`, `panel/PagesBlock.tsx` (row
rename, row trash), `panel/AddPageGroup.tsx`, `hooks/useDeleteArm.ts`, `workbench/MachinesTab.tsx`
(the Machine block's `InlinePickList`), `lib/pages.ts` (`PAGE_LABEL_TOP`).

Rules applied: no new token, no popup, no animation, no hint text, no notice after a success. The
one new colour, the list's grey hover, is a mix of two existing tokens (§3.2). Rename is
`RenameField`, Delete is the Inline delete confirm on `useDeleteArm`, the label's machine list is
`InlinePickList`. Every choice not fixed by a criterion or the mockup is **(Proposal)**.

## 1. Where these notes differ from the criteria

1. **Size at strong zoom-out (criteria 1, 3, 4).** The plus is `min(64 px, the slot's shorter side
   on screen)` (72 px on a coarse pointer) and is **not drawn** when that is under 24 px, as the
   page label goes below a 24 px frame (`0098` §5). It never grows with zoom-in. Criterion 4 now
   says the same; kept here under this number because criterion 4 and `adrs.md` cite §1.1.
2. **"Drawn on the canvas layer" (criteria 1, 29, 41)** is read as the screen-space page chrome
   overlay (`PageFrames.tsx`, where the page label and its toggles live), not the wgpu drawing. It
   stays out of the document, selection, exports and thumbnails; DOM buttons give focus, tooltip
   and a press that never reaches the tools.
3. **The list is one Tab stop (criterion 33). (Proposal)** Criterion 33 makes every row a Tab stop
   and criterion 32 wants the remembered row focused first. Both hold only with roving focus: Tab
   goes plus, then the list, entering on the marked row (the remembered last row, §3.4); Up and
   Down move between rows. This is the List row convention of the design system. With every row a
   Tab stop, Tab from the plus would land on Drawing, not on the remembered row.
4. **Not covered by the criteria:** resizing, rotating or skewing an image on a laser page. If the
   move fix covers them for free, they follow §6 with the look stretched or turned from the cached
   texture and remade after the release; otherwise they stay as built. The lead decides.
5. **Plus centre while the list shows (criteria 2, 29).** *Changed 2026-12-17 to the mockup:* the
   box sits at the slot's top-left corner, level with the last page's top (§3.1), so the plus is
   not at the slot centre while the box shows. With the plus alone, criterion 2 holds as written.
6. **List height (criteria 29, 36).** *Withdrawn 2026-12-17* (no machine lines, no reserve). The
   size check is now `16 + 64 + 6 + min(rows, 10) x 32` px (§3.1), from the approved mockup.
7. **Machine list rows (criteria 37, 42).** *Withdrawn 2026-12-17 for the Add page list* (it has no
   machine list). It still holds for the label's machine list (§7.3): an `InlinePickList` with
   rows of 36 px (44 coarse), name at the left, work area at the right, as the Machines tab's
   Machine block. The Add page list's machine rows show the name only (the mockup), so the two
   machine lists no longer look alike.
8. **A press on the plus while the list shows** is not in the spec. **(Proposal)** It adds the
   page of the marked row (§3.4): the remembered last row, or Drawing when nothing is remembered.
   This is the same as a press on the marked row: one press for the usual page.
9. **The machine remembered per kind (criterion 40).** *Withdrawn 2026-12-17* (Frage cgkx B: a row
   adds at once, there is no machine to choose before the add). The key
   `curvyo.addPage.machine.<kind>` is removed; the panel's Add page group goes back to its
   behaviour on `main`. What the list remembers is the last row (§3.4).
10. **Delete page (criterion 45).** The panel's page row trash is **not armed** in the code
    (`PagesBlock.tsx` deletes on the first press), and the design system says a reversible action
    never asks. The label's armed Delete is therefore a recorded exception at the customer's request
    (§7.5, design-system "Inline delete confirm"). The panel row stays as it is in this story.
11. **Rename by a double press on the name (criterion 47).** The first press of a double press
    activates an inactive page (the label press, `0099`). That breaks "renaming a page that is not
    active does not make it active". Only `Pencil` renames without activating.

## 2. The plus (criteria 1 to 5, 17, 19)

The plus has two forms: **in the box**, the top part of the Add page box when the list shows
(§3), and **alone**, its own tile when the list does not fit or in gap mode. Both are one
`<button type="button">` in the `PageFrames` overlay after the page frames, `pointer-events-auto`,
placed from the session's slot getter in screen pixels.

| Part | In the box (list shown) | Alone (list hidden) |
|---|---|---|
| Size | 216 x 64 px (216 x 72 coarse), the box's inner width; the hit area is this button and nothing more (criterion 19) **(Proposal: the full row width, not 64 x 64, so the target is as wide as the rows)** | 64 x 64 px (72 coarse); shrinks to the slot's shorter side on screen; not drawn under 24 px (§1.1) |
| Ground | **None of its own** (customer, mockup): it shows the box's `--toolbar-bg`; no tile, no border | as built: `--toolbar-bg`, 8 px radius, 1 px `--toolbar-icon` at 25 % border, no shadow |
| Glyph | Lucide `Plus` 32 px at **2 px** absolute stroke, `--toolbar-icon`, centred in the 64 px (the one exception to the 1.5 px rule) | as in the box from 56 px; 24 px at 1.5 px from 32 px; 20 px under 32 px; 16 px under 28 px |
| Hover | the list's row hover ground (§3.2), 5 px radius; cursor `pointer` (criterion 5) | the same hover ground over the whole tile |
| Focus | `focus-visible`: 2 px `--editor-accent` ring, **inset** | 2 px `--editor-accent` ring, 2 px offset |
| Name and tooltip | `aria-label` "Add page"; Radix `Tooltip` "Add page", `side="bottom"`, standard delay. No `aria-haspopup` and no `aria-expanded`: nothing opens | same |
| Disabled, shadow, motion | none; where it cannot act it is not drawn; it moves with the slot instantly (criterion 3) | same |

**Presses.** A left press never reaches the canvas tools: no drag, no marquee, no stroke
(criterion 5).
- **In the box:** the press adds the marked row's page (§1.8, §3.4).
- **Alone:** the press fits the view to the slot (criterion 36), with no history step.
  - When the slot already has room for the box at the current zoom (gap mode, §3.1 room met once
    the slot is in view), the view takes the smallest pan that shows the whole slot with a 24 px
    margin.
  - Otherwise (the slot is too small on screen, the view is zoomed out), the view fits the slot
    rectangle as Fit page fits a page, zooming in or out, with a 24 px margin.
  - The change is instant. Focus stays on the plus, which is now the top of the box.

A right-click does nothing (no context menu). Wheel and pinch over the plus act on the canvas, as
they do over a ruler.

**When it is not drawn:**
- the slot is outside the view (criterion 4; no edge arrow);
- the slot is under 24 px on screen;
- a read-only view (criterion 17);
- **(Proposal)** while a canvas drag runs (object, page, marquee, or a row dragged onto the canvas).
  It returns at the release, in the new slot.

When the plus stops being drawn, the list goes with it, and focus held in either goes to the
canvas.

**Placement of the plus alone (lead, 2026-12-17, Proposal):** at the usual zoom the slot starts
past the view's right edge (the page gap is about 30 mm). The plus alone is therefore centred in
the part of the slot that is in view. When none of the slot is in view, it sits in the gap after
the last page, 8 px from that page's edge, vertically centred on the part of the slot that is in
view (`plusBox`, `edgeBefore` in `frontend/src/lib/addPagePlus.ts`). It is hidden only when neither
the gap nor the slot is in view. **In gap mode there is never a list**: 232 px does not fit in a
page gap. A press fits the view to the slot, and then the box shows.

## 3. The Add page box (criteria 29 to 40; replaces the picker and the first list)

The Radix `DropdownMenu`, its trigger props, `pickerTarget` and the Tab rule of the old picker are
removed (criterion 35). The first list's machine lines, their `InlinePickList`s, the reserve `R`
and `curvyo.addPage.machine.<kind>` are removed too (Frage cgkx B).

### 3.1 Room and placement

The box is the plus and a flat list in one surface, from the approved mockup
(`mockup-add-page-list.png`, measured at 1:1).

| Quantity | Fine pointer | Coarse pointer |
|---|---|---|
| Box padding, each side | 8 | 8 |
| Box outer width | 232 (216 inner) | 232 |
| Plus `P` (in the box) | 64 | 72 |
| Gap plus to first row | 6 | 6 |
| Row `r` | 32 | 44 |
| Rows visible at most | 10 | 10 |

The box height is `H = 8 + P + 6 + min(n, 10) x r + 8`, with `n` the number of rows (§3.3).
Examples on a fine pointer: Drawing, Sketch and five machines (mockup A, `n` = 7):
8 + 64 + 6 + 224 + 8 = 310 px. Twelve rows (mockup B): 8 + 64 + 6 + 320 + 8 = 406 px, and two rows
scroll. The tallest box is 406 px fine and 534 px coarse (8 + 72 + 6 + 440 + 8 = 534).

- **Room.** Let `V` be the part of the slot that lies in view at least 8 px inside the view's
  edges. The box shows only when `V` is at least 232 px wide and `H` px high. Otherwise the plus is drawn alone, as in §2
  (criterion 36). The box is never cut, never shows fewer rows than `min(n, 10)` to fit, and is
  never drawn over a page: it hides whole.
- **Placement (mockup, Proposal for the clamping):** the box's top-left corner lies on the slot's
  top-left corner, so its top is level with the last page's top, as in the mockup. When that
  corner is outside `V`, the box moves right and down just enough to lie inside `V`. The plus is centred horizontally in the box.
- **Slot past the view's right edge (Proposal, customer 2026-12-17):** when the slot starts past the
  view's right edge and the last page is in view, the box stands in the gap after that page, 8 px
  from it, as far right as the view allows (8 px inside the edge). It is never drawn over a page: with
  no room beside the page, or too little height, the plus is alone; with the last page out of view
  too, nothing is drawn.
- **After "fit slot"** the slot is kept clear of the tool rail (128 px) and the floating top toolbar
  (64 px from the canvas top), so the whole plus row shows.
- **Follows** the slot in the same tick: pan, zoom, add, resize, delete, reorder, drag end, undo,
  redo (criterion 30). There is no animation.
- **When the slot is too small even after the fit** (a very small window), the plus stays alone. The
  panel's Add page is the way then.

### 3.2 Look

Light theme, exact values:

| Part | Value |
|---|---|
| Box | `role="group"`, `aria-label` "Add page"; 232 px wide; `--toolbar-bg` (#DCDCE0); 8 px radius; 8 px padding; `--panel-elevation-shadow` (`0 2px 8px rgba(0, 0, 0, 0.24)`); **no border** |
| Row list | A plain container of buttons under the plus (no `listbox` role: a row is an action, not a choice): `max-height` 10 rows (320 px, 440 coarse), `overflow-y: auto`, `overscroll-behavior: contain`, `scrollbar-width: thin` (the panel's thin scrollbar, no colour of its own; the mockup's 6 px #9A9AA0 thumb is that native look). Rows are 216 px wide; the thin scrollbar overlays or takes its width from the rows, never from the box padding |
| Row | A `<button>` 216 x 32 (44 coarse), 5 px radius, 8 px side padding: glyph 16 px at 1.5 px absolute stroke, `--toolbar-icon`; 8 px gap; text 14 px `--toolbar-icon` (#3A3A3F), one line, end ellipsis |
| Row hover (and the plus's hover) | `color-mix(in srgb, var(--toolbar-icon) 12%, var(--toolbar-bg))` = **#C9C9CD** in light (the mockup's #C8C8CE within one step per channel); no new token. Cursor `pointer`. `--toolbar-icon` text on it 6.8:1 |
| Marked row (criterion 32) | The remembered last row (§3.4): the List row selected look, `--value-fill` ground and a 3 px `--editor-accent` inset bar at the left; `aria-current="true"`. Hover does not change it. (Mockup A's grey Ortur LM3 row is the hover look: it has no bar.) |
| Focus | 2 px `--editor-accent` ring, **inset** (`ring-inset`) |
| Tooltip | none while the text fits; the full text (`side="right"`) when it is cut |
| Disabled | none: a kind or machine that cannot be added has no row |

### 3.3 The rows

One flat list, never a menu or popup. Order:
1. **Drawing** (`PenTool`, text "Drawing"), name "Add Drawing page".
2. **Sketch** (`DraftingCompass`, text "Sketch"), name "Add Sketch page".
3. **One row per configured machine**, family by family in registry order (Laser `Zap`, Plotter
   `Slice`, Embroidery `Spool`, CNC `CncMachine`, the kind glyph of `glyphOf(kind.icon)`), and
   inside a family in the Machines tab's order. The text is the machine name only. Name
   "Add <Kind> page, machine <name>" (for example "Add Laser page, machine Ortur LM3"; spec
   criterion 33), because the glyph is the only visible sign of the kind.

**(Proposal, customer 2026-12-17: "if there is no machine, it does not show")** "Configured" means the maker's own machines only: the Machines tab's rows with `builtin` false (`machines_view_json`), of the section whose process is the kind's id; the row id is the profile id `add_page_of_kind` takes (the Machines tab's own Add page passes it). The predefined machines do not get rows. With no own machine the list is Drawing and Sketch. A kind with no own machine has **no row**. A kind whose workbench is not
registered or is switched off has no rows (criterion 29). Rows follow the library live: a machine
added, renamed or deleted in the Machines tab changes its row in the same frame.

### 3.4 Press, remembered row and keyboard

- **One press on a row adds the page at once** (Frage cgkx B): `add_page_of_kind(kind, profile)`
  with that row's machine (Drawing and Sketch without one). It is one history step, as the panel's
  Add. Nothing opens, nothing is chosen first.
- **Remembered last row (Proposal):** a press on a row (or on the plus) stores the row in
  `curvyo.addPage.row`, per OS user, not in the file: the kind for Drawing and Sketch, the kind and
  machine id for a machine row. It also writes `curvyo.addPage.kind`, so the panel's Add page group
  starts on the same kind as on `main`. When the stored row is gone (machine deleted or hidden,
  family off), the kind's first row is marked instead (spec criterion 32); when that kind has no
row or nothing is stored, **Drawing**.
- **Marked row:** the remembered row has the marked look (§3.2), is the plus's target (§1.8) and
  takes first focus.
- **Tab** order: the plus, then the row list as **one stop** (§1.3, roving `tabIndex`), entering
  on the marked row. Shift+Tab goes back.
- **Up / Down** move one row, **Home / End** to the first or last row; no wrap; Left and Right do
  nothing. **Enter / Space** add the focused row's page. A repeated keydown (`event.repeat`) adds
  nothing more.
- **Scrolling follows focus:** every focus move scrolls the row into view
  (`scrollIntoView({ block: "nearest" })`, instant). When the box appears, the marked row is
  scrolled into view, also when it is row 11 or later.
- **Wheel:** over the row list with more than 10 rows, a plain wheel scrolls the list and never the
  canvas; Ctrl+wheel and pinch zoom the canvas. Over a list without overflow and over the plus,
  wheel and pinch act on the canvas.
- **Escape** on the rows does nothing: it is consumed, so it does not reach the canvas's Escape
  (criterion 33). Canvas shortcuts (Delete, arrows, letters) do not run while focus is in the list,
  as in a panel field.

## 4. After a pick (criteria 10 to 14)

One frame:
- the page exists and is active;
- rail, tabs, header chip, label and status bar follow its kind ("Page activation" row);
- the polite page activation announcement is made once ("<name>, <kind> page, <n> of <total>");
- the plus and the box are at the next slot, the pressed row marked.

There is no notice. `curvyo.addPage.row` and `curvyo.addPage.kind` store the row (§3.4,
criterion 32).

- **Focus:** the new page's row in the page list, as the panel's Add does. If the page list is not
  on screen (another tab is open), focus goes to the canvas and the tab does not change
  **(Proposal)**.
- **View:** unchanged (tolerance 0) when the whole new page is in view. Otherwise **(Proposal)** a
  pan only, no zoom: the smallest pan that shows the whole page with a 24 px margin. A page larger
  than the view at the current zoom is centred. The move is instant, with no animation.

## 5. Keyboard and screen reader summary

| Key / event | Where | Result |
|---|---|---|
| Tab | canvas chrome | the active page's label controls (§7.6), then the plus, then the Add page rows (one stop) |
| Enter, Space | plus | box shown: adds the marked row's page; plus alone: fits the view to the slot |
| Up, Down, Home, End | Add page rows | move between rows; the list scrolls with focus |
| Enter, Space | Add page row | adds that row's page at once (Drawing, Sketch, or the kind with that machine) |
| Escape | label machine list | closes it, focus back to the machine button |
| Enter, Space | label machine button | opens the page's machine list (§7.3) |
| Enter, Space | label Rename | opens the rename field (§7.4) |
| Enter, Space (twice, 400 ms apart) | label Delete | arms, then deletes (§7.5) |
| Escape | armed Delete | disarms (consumed) |
| Enter / Escape | rename field | commits / cancels, focus back to Rename |

## 6. Image drag on a laser page (criteria 21 to 28)

This is the existing design-system row **"Drag ghost"**, which the laser page does not follow
today: every Select drag draws the moved objects **as themselves**, picture included, and leaves
the `--drag-ghost` outline at the start. No new look.

| Moment | What the maker sees |
|---|---|
| Press and drag | The picture, in exactly the look its page showed before the press (Laser (auto) grey look, the operation's dots, the adjusted look of `0135`), moves with the pointer together with its selection frame; content and frame corners coincide (criterion 21). The look is the already made texture **moved as it is**: no lower-quality stand-in, no remake per pointer move (criteria 23, 28). The ghost outline (the image frame in `--drag-ghost` over the white casing) stays at the start. Snapping, axis lock, readout and badges as on a drawing page |
| Groups, clones, multi-selection | Every picture moves live with its own look; paths and texts as today (criteria 24, 25); Ctrl copy: originals stay, copies drawn at the pointer, no ghost (row "Drag ghost") |
| Release | The picture stays where it was dropped in the moved look; if the look is remade for the new place (dots aligned to the new position), the new one replaces the moved one in one frame. Never a bare frame, the old place, or a flash (criterion 22). No busy mark |
| Escape | Picture, frame and selection return to the start in that frame, the ghost disappears, the look is the one from before the press (not remade), no history step (criterion 27) |
| Drawing page, cross-page drag | Unchanged (criterion 26) |

## 7. The page label controls (criteria 41 to 49)

### 7.1 Order, sizes and height

The label in order: name, kind chip, Operations view and Toolpath view toggles (laser and other
output pages, as built), then the new controls: **machine button** (output pages only), **Rename**,
**Delete page**. The label's gap of 6 px (`gap-1.5`) stays between every part. The spec calls the
machine button the "machine pill". In the design system it is called the **machine button**, so it
is not confused with the canvas symbol pill (`0164`); it uses the 5 px control radius, not a full
one.

| Part | Fine pointer | Coarse pointer |
|---|---|---|
| Hit area of each control | 24 px high (Rename and Delete 24 x 24), centred on the label line | 32 px high (32 x 32), bottom on the frame's top edge |
| Visual box | 20 px high, 5 px radius (the `ViewToggle` inner box) | 20 px, the same |
| Glyph | 16 px at 1.5 px (`GLYPH`) | 16 px |
| Label line | 16 px (`PAGE_LABEL_HEIGHT`), 4 px above the frame (`PAGE_LABEL_GAP`) | unchanged |

The label keeps its place (20 px above the frame, the customer's rule in `PAGE_LABEL_TOP`). On a
fine pointer the 24 px hit areas, centred on the label line, end exactly at the frame's top edge.
On a coarse pointer **(Proposal)** the 32 px hit areas also end at the frame's top edge and reach
12 px above the label line instead: they are not centred, and the visual box stays 20 px centred
on the label line. No control ever takes a press inside a page.

**Rest look of Rename and Delete:** the unpressed `ViewToggle` look, which is a transparent ground,
a 1 px `--toolbar-icon` at 25 % border, and `--toolbar-icon` glyphs. **Hover:**
`--editor-accent-hover`. **Focus:** 2 px `--editor-accent` ring on the hit area. Cursor `pointer`.
There is no disabled state: a control that cannot act is not drawn.

### 7.2 Hide order on narrow frames (criterion 41)

`W` is the frame's screen width; the label is never wider than `W`. Under 96 px none of the new
controls is drawn (and the chip's word goes, as built). At 96 px and more, a pure function
(`labelControls`, `lib/pages.ts`, **Proposal**) takes:
- `W`;
- the measured name width (12 px UI font, semibold when active or home);
- the chip width (16 + 3 + the word);
- the number of view toggles;
- the measured machine-name width;
- whether the page can be deleted (more than one page);
- the pointer kind.

It returns the controls to draw and the width of the machine text.

| Width term | Fine | Coarse |
|---|---|---|
| Name floor (about 4 characters and "…" at 12 px, fixed so the rule needs no font) | 36 | 36 |
| Each gap | 6 | 6 |
| View toggle | 24 | 24 (unchanged in this story) |
| Machine button with text | 4 + 16 + 4 + text + 4 + 12 + 4 = 44 + text; text at most 160, floor 48 | same |
| Machine button, glyph only | 24 | 32 |
| Rename, Delete | 24 each | 32 each |

The function tries these steps in order and takes the first that fits; the name always takes what
is left over and truncates:
1. Name floor, the chip, the toggles, the machine button with its full text, Rename, Delete.
2. As 1, with the machine text truncated, down to its 48 px floor.
3. Delete hidden. The machine text takes the room it gains, up to its full width.
4. Rename hidden as well.
5. The machine button shows only its glyph, with no text and no chevron.
6. No new controls.

For a drawing or sketch page, steps 1, 3, 4 and 6 apply, without a machine button. With one page,
Delete is absent at every width (criterion 46).

Example on a fine pointer: a laser page with two toggles, the chip "Laser" (49 px) and a machine
name 100 px wide. With the name at its 36 px floor, the steps are:

| Frame width `W` | Step |
|---|---|
| 361 px and more | 1: every control, full machine text |
| 309 to 360 | 2: machine text from 100 down to 48 px |
| 279 to 308 | 3: Delete hidden |
| 249 to 278 | 4: Rename hidden |
| 181 to 248 | 5: glyph-only machine button |
| 96 to 180 | 6: no new control |

The existing parts alone need 151 px.

The overflow of the existing parts on such narrow frames is built behaviour and not changed here.

### 7.3 Machine button and its list (criteria 42 to 44)

| Part | Value |
|---|---|
| Button | 20 px box (hit area per §7.1), 5 px radius, the rest look of §7.1, 4 px left padding: Lucide `Factory` 16 px (the Machines tab glyph), 4 px, the machine name 12 px `--toolbar-icon` (truncated per §7.2), 4 px, `ChevronDown` 12 px (`ChevronUp` while open), 4 px right padding. `aria-label` "Machine: <name>", `aria-expanded`, `aria-controls`. Tooltip "Machine: <name>"; for a deleted machine (criterion 44) a second line "Not in your machines" in muted text, also the button's `aria-description` |
| Open | the pressed look: `--toolbar-icon-active-bg` ground and border, `--toolbar-icon-active-fg` glyphs and text |
| List | `InlinePickList` with the button as its `renderTrigger` and `closeOnOutside`, rows as the Machine block's (`MachinesTab.tsx`): the name at the left, the work area at the right (tabular), 36 px (44 coarse), the page's machine `selected` and focused on open. The family's machines, in the Machine block's order |
| List surface | 244 px wide, `--toolbar-bg`, 8 px radius, 1 px `--toolbar-icon` at 25 % border, `--panel-elevation-shadow` (it floats over artwork), 4 px padding, at most 5 rows (188 px, 228 coarse), then it scrolls. **Stacking (2026-12-17, Proposal):** it is drawn above the Add page box; on a narrow last page it may overlap the box, which stays where it is and keeps working where it is not covered |
| Place | Left edge on the button's left edge, top 4 px under the label line, over the page. It is moved left to stay 8 px inside the view; when the view below has less room than the list needs plus 8 px, it opens above the label instead. It moves with the page on pan and zoom |
| A pick (criterion 43, **Proposal**) | **Picking on an inactive page activates it first.** One handler runs, in this order: the existing `activate_page(id)` binding (activation is no history step; it does not pan while the frame is in view, and the label is in view), then `pick_output_profile(id)`, so there is exactly one step, "Pick profile". The wasm-bound `activate_page_in_place` does not exist; a page-id pick variant (criterion 43, the plan's choice) does the same in one call. The activation does not close this list; it closes on the pick anyway. **Opening the list does not activate**, and Escape or a press outside changes nothing. After the pick: the label shows the new name in the next frame, the panel's Machine block shows the same machine, and focus returns to the machine button. Size and layout follow the Machine block's pick (criterion 44). There is no notice |
| Closes on | a pick; Escape (focus to the button); a press on the button again; a press outside; the page set changing; the frame going under 96 px or out of view (focus to the canvas) |
| Read-only (criterion 49) | The name as static 12 px text after the chip: no glyph, border, chevron, tooltip or Tab stop |

### 7.4 Rename (criterion 47)

| Part | Value |
|---|---|
| Button | `Pencil`, §7.1 sizes and look, name and tooltip "Rename page" |
| Opens | A press on `Pencil` (or Enter or Space on it). A double press on the name text does the same, but its first press activates an inactive page (§1.11). Renaming from `Pencil` does not change the active page |
| Field | `RenameField` at `height={20}`, 14 px, 1 px `--editor-accent` border, the old name selected, `aria-label` "Name of <name>". Width `max(96 px, name width + 16 px)`, at most `max(W, 96 px)`; a long name scrolls inside the field, so the caret is never cut. While it is open, the chip, the toggles and the three controls are not drawn, so the field has the label's whole width |
| Rules | The page row's own: Enter commits `rename_page(id, name)` (one step), Escape cancels, blur commits a valid name, and a blank name is refused (the field closes and the old name stays). Pan and zoom do not close it. The field takes canvas keys only as text |
| Focus after | the `Pencil` of that label; the canvas if `Pencil` is no longer drawn |

### 7.5 Delete page, armed (criteria 45, 46)

The Inline delete confirm, on `useDeleteArm`, at the customer's request (§1.10):

| Part | Value |
|---|---|
| Rest | `Trash2`, §7.1 sizes and look, name and tooltip "Delete page"; the button carries `data-arm-trash` and the label `data-arm-zone` with the page id |
| Armed | the 20 px box is filled `--destructive` with a white `Trash2` (the armed look of `toggleClass`, `looks.ts`). Behind the whole label (name to Delete) lies a `--destructive-soft` layer, 5 px radius, inset 2 px above and below and 4 px left and right, drawn absolutely, so nothing moves (**Proposal**; the label has no ground of its own). Name and tooltip "Press again to delete <name>"; the shared polite status repeats it |
| Timing | A second press within 400 ms is ignored; a second press after that deletes with `delete_page(id)`. It disarms silently after 4 s, on Escape (consumed), on any other press, when focus leaves the label, and when the page set changes. One armed trash in the app at a time. A repeated keydown (`event.repeat`) is ignored. No transition over 120 ms; none under `prefers-reduced-motion` |
| Inactive page | Arming does not activate it; the armed look shows on its own label |
| After the delete | The label goes, and the pages behind close the gap. When the deleted page was active, the neighbour becomes active and the page activation announcement is made. Focus goes to the canvas. No notice. One undo restores the page |
| One page | Not drawn (criterion 46). When the second page is deleted, the remaining label's Delete goes in the same frame. A refusal from the core disarms and changes nothing else |

### 7.6 Shared rules (criteria 48 to 50)

- **Presses** on the plus, the Add page rows, the label controls and the label's machine list
  stop at the control (`stopPropagation` on `pointerdown`). They cause no drag, marquee, stroke or
  deselect with any tool. A right-click does nothing. Wheel and pinch reach the canvas. A press on
  the name text is the label's own press, as before.
- **Keys** on a focused label control are the control's own: canvas shortcuts (Delete,
  Backspace, arrows, letters) do not run, so Delete on the focused Delete page button never deletes
  the canvas selection. Escape is consumed only where it closes, cancels or disarms something.
- **Tab order (Proposal, for 200 pages):** the new controls are Tab stops on the active page only
  (`tabIndex` 0); on the other pages they are `-1`, as the page row's name button does. They are
  reached by pointer or by activating the page first. The view toggles stay as built.
- **Large documents (Proposal):** label controls are rendered only for pages whose frame
  intersects the view; no control or tooltip is mounted for pages that are off screen.
- **Read-only views (criterion 49):** the machine name is text only, Rename and Delete are not
  drawn, and neither the plus nor the box is drawn.
- **Not stored, not exported** (criteria 15, 16, 50): all of it is DOM chrome in `PageFrames`.

## 8. Tokens, themes and coarse pointer

**Tokens used:** `--toolbar-bg`, `--toolbar-icon`, `--toolbar-icon-active-bg` / `-fg`,
`--editor-accent`, `--editor-accent-hover`, `--value-fill`, `--panel-muted-fg`,
`--destructive` (the editor alias of `--field-invalid`), `--destructive-soft`,
`--panel-elevation-shadow`; the Add page hover is the mix
`color-mix(in srgb, var(--toolbar-icon) 12%, var(--toolbar-bg))`. There are no literal colours.

**Two hovers side by side (recorded, Proposal):** the Add page box hovers grey (the customer's
mockup), the label controls next to it keep the control hover `--editor-accent-hover` (blue). The
box is a list surface with its own approved look; the label controls stay as accepted.

**Light (measured values from the colour table):**

| Pair | Contrast |
|---|---|
| `--toolbar-icon` on `--toolbar-bg` (#3A3A3F on #DCDCE0) | 8.3:1 |
| `--toolbar-icon` on the Add page hover (#C9C9CD) | 6.8:1 |
| `--panel-muted-fg` on `--toolbar-bg` | 5.0:1 |
| row text on `--value-fill` | 7.8:1 (muted 4.7:1) |
| label text on `--pasteboard-bg` | about 5.8:1 |
| white glyph on `--destructive` | 6.5:1 |
| `--toolbar-icon` on `--destructive-soft` | 8.2:1 |

**Dark:** a swap of the tokens above; **none is defined yet**. The Add page box needs no dark value
of its own: its ground, ink, shadow and hover mix all follow the dark `--toolbar-bg`,
`--toolbar-icon` and `--panel-elevation-shadow` when they are defined. The `.dark` block in `index.css`
holds only the shadcn tokens, and it redefines `--destructive`. The armed fill must read
`var(--destructive)` from the editor's `:root` alias, as the existing armed trashes do, so a later
dark theme swaps it in one place. No hex value is set here.

**Coarse pointer** (`pointer: coarse`):

| Control | Size |
|---|---|
| Plus (alone 72 x 72, in the box 216 x 72) | 72 |
| Add page rows (10 visible: 440) | 44 |
| Label machine list rows | 44 |
| Label hit areas | 32, bottom on the frame's top edge; the label does not move |
| Label visual boxes | 20 (unchanged) |

Widths and glyph sizes are unchanged.

## 9. Design system changes

- Page kinds table: the rows "Add page plus (`7v46`)" and "Add page list (`7v46`)" are rewritten to
  the approved mockup (2026-12-17); a row "Page label controls (`7v46`)" follows.
- Interaction conventions, "Inline delete confirm": Delete page on the canvas page label is a
  recorded exception to "not for reversible actions".
