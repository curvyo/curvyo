# 7v46 Add page by a plus on the canvas, and a moved image on a laser page: UX notes

ux-engineer, 2026-12-16; rewritten 2026-12-17 after the customer's feedback on PR #718 (the plus
was too small, the dropdown menu is not wanted, the machine could not be chosen or changed well).
Written against `specification.md` criteria 1 to 50 (6 to 8 replaced, 29 to 50 new; Frage b84g
superseded, Frage cgkx at its default A).

Read with: `docs/design-system.md` rows "Add page group (`0098`)", "Kind chip", "Kind chip places",
"Machine block (profile picker)", "Page activation", "Drag ghost", the Interaction conventions
"Inline delete confirm", "Armed action" and "List row"; `docs/ui-elements.md` §0 (sizes, states),
§5, §11, §12, §15. Built code read: `PageFrames.tsx` (label, `ViewToggle`), `AddPagePlus.tsx`,
`lib/addPagePlus.ts`, `InlinePickList.tsx`, `ui/rename-field.tsx`, `panel/PagesBlock.tsx` (row
rename, row trash), `panel/AddPageGroup.tsx`, `hooks/useDeleteArm.ts`, `workbench/MachinesTab.tsx`
(the Machine block's `InlinePickList`), `lib/pages.ts` (`PAGE_LABEL_TOP`).

Rules applied: no new token, no new colour, no popup, no animation, no hint text, no notice after
a success. Everything reuses a built look: the plus keeps its look, the list rows are List rows,
the machine lists are `InlinePickList`, Rename is `RenameField`, Delete is the Inline delete
confirm on `useDeleteArm`. Every choice not fixed by a criterion is **(Proposal)**.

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
   and criterion 32 wants the remembered kind focused first. Both hold only with roving focus: Tab
   goes plus, then the list, entering on the marked row (the remembered kind); Up and Down move
   between rows. This is the List row convention of the design system. With every row a Tab stop,
   Tab from the plus would land on Drawing, not on the remembered kind.
4. **Not covered by the criteria:** resizing, rotating or skewing an image on a laser page. If the
   move fix covers them for free, they follow §6 with the look stretched or turned from the cached
   texture and remade after the release; otherwise they stay as built. The lead decides.
5. **Plus centre while the list shows (criteria 2, 29). (Proposal)** The plus and the list are one
   block centred in the slot (§3.1), so the plus's centre equals the slot centre horizontally only.
   With the list hidden, criterion 2 holds as written.
6. **List height (criteria 29, 36). (Proposal)** A kind row cannot hold its word and a second line
   that is its own press target in 36 px. The machine line is a 24 px line of its own (36 coarse)
   under the kind row, and the list box has a 1 px border and 2 px padding. The size check of
   criterion 36 is therefore `64 + 4 + 6 + 36 x kinds + 24 x output kinds + 84` px (§3.1), not
   `64 + 4 + 36 x kinds`.
7. **Machine list rows (criteria 37, 42).** "Rows 44 px, check slot" is the design-system wording.
   The built Machine block is an `InlinePickList` (`MachinesTab.tsx`): rows of 36 px (44 coarse),
   the name at the left, the work area at the right, the current machine in the List row selected
   look. These notes follow the built list, so the three lists look alike.
8. **A press on the plus while the list shows** is not in the spec. **(Proposal)** It adds a page of
   the marked kind with the machine its row shows. This is the same as a press on the marked row:
   one press for the usual page.
9. **The machine remembered per kind (criterion 40).** Today the panel group starts from the
   session row's `chosen` profile and keeps a pick only in its own state. No stored key exists.
   **(Proposal)** A key per kind, `curvyo.addPage.machine.<kind>`, beside `curvyo.addPage.kind`,
   is written by a pick in either place. Both places read it first, then `chosen`, then the
   first of the list.
10. **Delete page (criterion 45).** The panel's page row trash is **not armed** in the code
    (`PagesBlock.tsx` deletes on the first press), and the design system says a reversible action
    never asks. The label's armed Delete is therefore a recorded exception at the customer's request
    (§7.5, design-system "Inline delete confirm"). The panel row stays as it is in this story.
11. **Rename by a double press on the name (criterion 47).** The first press of a double press
    activates an inactive page (the label press, `0099`). That breaks "renaming a page that is not
    active does not make it active". Only `Pencil` renames without activating.

## 2. The plus (criteria 1 to 5, 17, 19)

| Part | Value |
|---|---|
| Element | `<button type="button">` in the `PageFrames` overlay after the page frames, `pointer-events-auto`; position from the session's slot getter in screen pixels |
| Size | 64 x 64 px (72 coarse); shrinks to the slot's shorter side on screen; hidden under 24 px (§1.1). The hit area is the button and nothing more (criterion 19) |
| Shape | 8 px radius, `--toolbar-bg` ground (opaque, so it reads over pasteboard artwork), 1 px border `--toolbar-icon` at 25 % |
| Glyph | Lucide `Plus`, `--toolbar-icon`. 32 px at **2 px** absolute stroke when the button is 56 px or more **(Proposal: the one exception to the 1.5 px rule, so the larger plus does not read thin)**; 24 px at 1.5 px from 32 px; 20 px under 32 px; 16 px under 28 px |
| Hover | ground `--editor-accent-hover`; cursor `pointer` (criterion 5) |
| Focus | `focus-visible`: 2 px `--editor-accent` ring, 2 px offset |
| Name and tooltip | `aria-label` "Add page"; Radix `Tooltip` "Add page", `side="bottom"`, standard delay. No `aria-haspopup` and no `aria-expanded`: nothing opens |
| Disabled | none. Where it cannot act, it is not drawn |
| Shadow, motion | none; it appears and moves with the slot instantly (criterion 3) |

**Presses.** A left press never reaches the canvas tools: no drag, no marquee, no stroke
(criterion 5).
- **List shown:** the press adds the marked kind (§1.8).
- **List hidden:** the press fits the view to the slot (criterion 36), with no history step.
  - When the slot already has room for the list at the current zoom (gap mode, §3.1 room met once
    the slot is in view), the view takes the smallest pan that shows the whole slot with a 24 px
    margin.
  - Otherwise (the slot is too small on screen, the view is zoomed out), the view fits the slot
    rectangle as Fit page fits a page, zooming in or out, with a 24 px margin.
  - The change is instant. Focus stays on the plus, and the list appears around it.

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

**Placement in view (lead, 2026-12-17, Proposal):** at the usual zoom the slot starts past the
view's right edge (the page gap is about 30 mm). The plus is therefore centred in the part of the
slot that is in view. When none of the slot is in view, the plus sits in the gap after the last
page, 8 px from that page's edge, vertically centred on the part of the slot that is in view
(`plusBox`, `edgeBefore` in `frontend/src/lib/addPagePlus.ts`). It is hidden only when neither
the gap nor the slot is in view. **In gap mode there is never a list**: 176 px does not fit in a
page gap. A press fits the view to the slot, and then the list shows.

## 3. The Add page list (criteria 29 to 40; replaces the picker)

The Radix `DropdownMenu`, its trigger props, `pickerTarget` and the Tab rule of the old picker are
removed (criterion 35).

### 3.1 Room and placement

| Quantity | Fine pointer | Coarse pointer |
|---|---|---|
| Plus `P` | 64 | 72 |
| Gap plus to list | 4 | 4 |
| List box: border 1 + padding 2, each side | 6 in height, 176 outer width | same |
| Kind row | 36 x 170 | 44 x 170 |
| Machine line (output kinds only, §3.3) | 24 | 36 |
| Reserve `R` for an open machine list (when any kind has a machine) | 84 (4 gap, 2 rows of 36, 8 padding) | 100 (4, 2 rows of 44, 8) |

The block height is `H = P + 4 + 6 + rows`. With Drawing, Sketch and Laser on a fine pointer:
64 + 4 + 6 + 3 x 36 + 24 = 206 px, plus R = 84, so 290 px.

- **Room.** The list shows only when the part of the slot that is in view, inset by 8 px on every
  side, is at least 176 px wide and `H + R` px high. Otherwise the plus is drawn alone, as in §2
  (criterion 36). The list is never cut and never drawn over a page: it hides whole.
- **Placement.** The block `H + R` is centred in that inset visible part. The plus is centred
  horizontally over the list. The reserve lies under the list, so an open machine list grows
  downward and never moves the plus or the rows above it.
- **Follows** the slot in the same tick as the plus: pan, zoom, add, resize, delete, reorder, drag
  end, undo, redo (criterion 30). There is no animation.
- **When the slot is too small even after the fit** (a very small window), the plus stays alone. The
  panel's Add page is the way then.

### 3.2 Look

| Part | Value |
|---|---|
| Box | `role="group"`, `aria-label` "Add page"; 176 px wide; `--toolbar-bg`; 8 px radius; 1 px `--toolbar-icon` at 25 % border; 2 px padding. No shadow (it sits in the slot, it does not float) |
| Kind row | A `<button>` 170 x 36 (44 coarse), 5 px radius, 8 px side padding: the kind glyph 16 px at 1.5 px (`glyphOf(kind.icon)`, the Kind chip's glyph), 8 px gap, the kind word 14 px `--toolbar-icon`. The kinds of `kindOptions(workbenches.list)`, in registry order (the panel group's source, criterion 29) |
| Marked row (criterion 32) | The remembered kind (`curvyo.addPage.kind`, else Drawing): the List row selected look, `--value-fill` ground and a 3 px `--editor-accent` inset bar at the left; `aria-current="true"`. Hover does not change it |
| Hover | `--row-hover` on a row or a machine line; cursor `pointer` |
| Focus | 2 px `--editor-accent` ring, **inset** (`ring-inset`) |
| Accessible name | Kind row "Add <kind> page" (for example "Add Laser page"); tooltips none (the word is visible) |
| Disabled | none: a kind the panel group does not offer is absent (criterion 29) |

### 3.3 The machine line and its inline list (criteria 37 to 40)

Every output kind (Laser, Plotter, Embroidery, CNC) has one line under its kind row. The kind row
and the line are sibling buttons in one row container; no button sits inside another.

| Part | Value |
|---|---|
| Machine line | `<button>` 170 x 24 (36 coarse), 5 px radius, left padding 32 px (under the word), right padding 8 px: the machine's name 12 px `--panel-muted-fg`, truncated with an ellipsis, then `ChevronDown` 12 px muted 4 px after it (`ChevronUp` while open). `aria-label` "<Kind> machine: <name>", `aria-expanded`, `aria-controls` the list; tooltip the full name when it is cut |
| Which machine | `curvyo.addPage.machine.<kind>` (§1.9), else the profile marked `chosen`, else the first in the list, else the kind's predefined default (`0171` criterion 5) |
| Empty list (criterion 39) | The same 24 px line as plain text "No machines" in `--panel-muted-fg`, no chevron, not a button, not a stop; the kind row's `aria-description` "No machines". The kind row adds with the predefined default |
| Inline list | `InlinePickList` with the machine line as its `renderTrigger` and `closeOnOutside`. It opens under the line inside the box, 170 px wide, and pushes the rows below it down into the reserve. Rows: the machine name, with the work area as the `status` second line (11 px muted; there is no room at the right in 170 px). The shown machine is `selected` (List row selected look). The list opens with focus on that machine. Its height is the room down to the inset bottom of the visible slot minus the rows still below, at most 5 rows, at least 2 (guaranteed by R); past that it scrolls |
| A pick | Stores the machine for that kind (§1.9), closes the list and returns focus to the machine line, which now names the pick. **It adds no page** (Frage cgkx A). No notice |
| Closes on | a pick; Escape (focus to the line); a press on the line again; a press outside; another page becoming active (criterion 34); an add (criterion 14); the list hiding (§3.1). It does not close on pan or zoom |

### 3.4 Keyboard and focus

- **Tab** order: the plus, then the list as one stop (§1.3), entering on the marked row.
  Shift+Tab goes back.
- **Up / Down** move through every button in reading order: kind row, its machine line, next kind
  row. **Home / End** go to the first or last button. There is no wrap, and Left and Right do
  nothing.
- **Enter / Space** on a kind row adds the page (§4). On a machine line they open its list.
- **Inside the open machine list** the keys are `InlinePickList`'s: Up, Down, Home, End,
  first-letter type-ahead, Enter or Space to pick, Escape to close back to the line, Tab to close
  and leave.
- **Escape** on the list rows does nothing: it is consumed, so it does not reach the canvas's
  Escape (criterion 33).
- Canvas shortcuts (Delete, arrows, letters) do not run while focus is in the list, as in a panel
  field.

## 4. After a pick (criteria 10 to 14)

One frame:
- the page exists and is active;
- rail, tabs, header chip, label and status bar follow its kind ("Page activation" row);
- the polite page activation announcement is made once ("<name>, <kind> page, <n> of <total>");
- the plus and the list are at the next slot, and any open machine list is closed.

There is no notice. `curvyo.addPage.kind` stores the kind (criterion 32).

- **Focus:** the new page's row in the page list, as the panel's Add does. If the page list is not
  on screen (another tab is open), focus goes to the canvas and the tab does not change
  **(Proposal)**.
- **View:** unchanged (tolerance 0) when the whole new page is in view. Otherwise **(Proposal)** a
  pan only, no zoom: the smallest pan that shows the whole page with a 24 px margin. A page larger
  than the view at the current zoom is centred. The move is instant, with no animation.

## 5. Keyboard and screen reader summary

| Key / event | Where | Result |
|---|---|---|
| Tab | canvas chrome | the active page's label controls (§7.6), then the plus, then the Add page list (one stop) |
| Enter, Space | plus | list shown: adds the marked kind; list hidden: fits the view to the slot |
| Up, Down, Home, End | Add page list | move between kind rows and machine lines |
| Enter, Space | kind row | adds that kind with the machine shown |
| Enter, Space | machine line | opens the machine list, focus on the shown machine |
| Escape | open machine list | closes it, focus back to its line or button |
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
| List surface | 244 px wide, `--toolbar-bg`, 8 px radius, 1 px `--toolbar-icon` at 25 % border, `--panel-elevation-shadow` (it floats over artwork), 4 px padding, at most 5 rows (188 px, 228 coarse), then it scrolls |
| Place | Left edge on the button's left edge, top 4 px under the label line, over the page. It is moved left to stay 8 px inside the view; when the view below has less room than the list needs plus 8 px, it opens above the label instead. It moves with the page on pan and zoom |
| A pick (criterion 43, **Proposal**) | **Picking on an inactive page activates it first.** One handler runs, in this order: the existing `activate_page(id)` binding (activation is no history step; it does not pan while the frame is in view, and the label is in view), then `pick_output_profile(id)`, so there is exactly one step, "Pick profile". The wasm-bound `activate_page_in_place` does not exist; a page-id pick variant (criterion 43, the plan's choice) does the same in one call. The activation does not close this list: the rule "closes when another page becomes active" applies to the Add page list only, and the list closes on the pick anyway. **Opening the list does not activate**, and Escape or a press outside changes nothing. After the pick: the label shows the new name in the next frame, the panel's Machine block shows the same machine, and focus returns to the machine button. Size and layout follow the Machine block's pick (criterion 44). There is no notice |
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

- **Presses** on the plus, the list, the machine line, the label controls and the machine lists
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
  drawn, and neither the plus nor the list is drawn.
- **Not stored, not exported** (criteria 15, 16, 50): all of it is DOM chrome in `PageFrames`.

## 8. Tokens, themes and coarse pointer

**Tokens used:** `--toolbar-bg`, `--toolbar-icon`, `--toolbar-icon-active-bg` / `-fg`,
`--editor-accent`, `--editor-accent-hover`, `--row-hover`, `--value-fill`, `--panel-muted-fg`,
`--destructive` (the editor alias of `--field-invalid`), `--destructive-soft`,
`--panel-elevation-shadow`. There are no literal colours.

**Light (measured values from the colour table):**

| Pair | Contrast |
|---|---|
| `--toolbar-icon` on `--toolbar-bg` | 8.3:1 |
| `--panel-muted-fg` on `--toolbar-bg` | 5.0:1 |
| row text on `--value-fill` | 7.8:1 (muted 4.7:1) |
| label text on `--pasteboard-bg` | about 5.8:1 |
| white glyph on `--destructive` | 6.5:1 |
| `--toolbar-icon` on `--destructive-soft` | 8.2:1 |

**Dark:** a swap of the tokens above; **none is defined yet**. The `.dark` block in `index.css`
holds only the shadcn tokens, and it redefines `--destructive`. The armed fill must read
`var(--destructive)` from the editor's `:root` alias, as the existing armed trashes do, so a later
dark theme swaps it in one place. No hex value is set here.

**Coarse pointer** (`pointer: coarse`):

| Control | Size |
|---|---|
| Plus | 72 |
| Kind rows | 44 |
| Machine lines | 36 |
| Machine list rows | 44 |
| Reserve | 100 |
| Label hit areas | 32, bottom on the frame's top edge; the label does not move |
| Label visual boxes | 20 (unchanged) |

Widths and glyph sizes are unchanged.

## 9. Design system changes

- Page kinds table: the two "Add page plus (`7v46`)" rows and the two "Add page picker (`7v46`)"
  rows are replaced by one "Add page plus (`7v46`)" row and one "Add page list (`7v46`)" row; a new
  row "Page label controls (`7v46`)" follows.
- Interaction conventions, "Inline delete confirm": Delete page on the canvas page label is a
  recorded exception to "not for reversible actions".
