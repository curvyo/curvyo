# 7v46 Add page by a plus on the canvas, and a moved image on a laser page: UX notes

ux-engineer, 2026-12-16. Written against `specification.md` (Draft, criteria 1 to 28, Frage b84g
default A: one click per kind, Laser takes the machine last picked).

Read with: `docs/design-system.md` rows "Add page group (`0098`)", "Kind chip", "Kind chip places",
"Page activation", "Drag ghost", "Canvas context menu: Edit group (`0178`)", "Ruler" (wheel over
chrome); `specs/0098-page-kinds/ux-notes.md` §2 and §5; `specs/0178-canvas-context-menu/ux-notes.md`.
Built code read: `frontend/src/components/panel/AddPageGroup.tsx`, `frontend/src/components/PageFrames.tsx`
(the page label's `ViewToggle`), the context menu surface in `frontend/src/components/NodeToolbar.tsx`.

Rules applied: no new token, no new colour, no animation, no hint text, no notice after a success;
the plus reuses the page label's button look, the picker reuses the canvas context menu's look.
Every choice not fixed by a criterion is **(Proposal)**.

## 1. Where these notes differ from the criteria

1. **Size at strong zoom-out (criteria 1, 3, 4).** Criterion 4 keeps a 24 px minimum, criterion 3
   forbids overlapping a page. Far zoomed out the slot is smaller than 24 px on screen, so a 24 px
   plus would cover the neighbour pages and take their presses. **(Proposal)** The plus is
   `min(40 px, the slot's shorter side on screen)` (48 px on a coarse pointer) and is **not drawn**
   when that is under 24 px, as the page label goes below a 24 px frame (`0098` §5). It never grows
   with zoom-in. The product owner should restate criterion 4's last sentence to match.
2. **"Drawn on the canvas layer" (criterion 1)** is read as the screen-space page chrome overlay
   (`PageFrames.tsx`, where the page label and its toggles live), not the wgpu drawing. It stays
   out of the document, selection, exports and thumbnails as the criterion demands; a DOM button
   gives focus, tooltip and a press that never reaches the tools for free.
3. **Tab in the picker (criterion 7).** A menu normally keeps Tab out; here Tab and Shift+Tab move
   to the next and previous kind like Down and Up, stopping at the ends (no wrap, so Tab never
   leaves the picker by surprise). Escape is the way out.
4. **Not covered by the criteria:** resizing, rotating or skewing an image on a laser page. If the
   move fix covers them for free, they follow §6 with the look stretched or turned from the cached
   texture and remade after the release; otherwise they stay as built. The lead decides.

## 2. The plus (criteria 1 to 5, 17, 19)

| Part | Value |
|---|---|
| Element | `<button type="button">`, last child of the `PageFrames` overlay, `pointer-events-auto`; position and size from the session's slot getter in screen pixels, centred on the slot |
| Size | 40 x 40 px (48 coarse), shrinks to the slot's shorter side on screen, hidden under 24 px (§1.1); the hit area is the button and nothing more (criterion 19) |
| Shape | 8 px radius (the toolbox card radius), `--toolbar-bg` ground (opaque, so it reads over pasteboard artwork), 1 px border `--toolbar-icon` at 25 % (the unpressed `ViewToggle` border) |
| Glyph | Lucide `Plus`, 24 px at 1.5 px absolute stroke (20 px under a 32 px button, 16 px under 28 px), `--toolbar-icon` |
| Hover | ground `--editor-accent-hover`; cursor `pointer` (criterion 5) |
| Open (picker shown) | `aria-expanded="true"`, ground `--toolbar-icon-active-bg`, glyph `--toolbar-icon-active-fg` |
| Focus | `focus-visible`: 2 px `--editor-accent` ring, 2 px offset; Tab order after the page labels' toggles |
| Name and tooltip | `aria-label` "Add page", `aria-haspopup="menu"`; Radix `Tooltip` "Add page", `side="bottom"`, standard delay, not shown while the picker is open |
| Shadow, motion | none; appears and moves instantly with the slot (criterion 3) |
| Dark theme | the tokens above; nothing else |

**Presses.** Left press (any tool active) opens the picker and nothing reaches the canvas
(criterion 5). Right-click does nothing (no context menu, no picker). Wheel and pinch over the plus
act on the canvas as over a ruler, so the plus never stops a zoom or pan.

**When it is not drawn.** Slot outside the view (criterion 4, no edge arrow), slot under 24 px on
screen, read-only view (criterion 17), and **(Proposal)** while a canvas drag runs (object, page,
marquee, row drag onto the canvas), so a dragged page frame never passes over it; it returns at the
release in the new slot. If the plus stops being drawn while the picker is open, the picker closes
and focus goes to the canvas.

**Placement in view (lead, 2026-12-17, Proposal):** at the usual zoom the slot starts past the
view's right edge (the page gap is about 30 mm), so a plus centred in the slot was never seen. The
plus is centred in the part of the slot that is in view; when none of it is, it sits in the gap
after the last page, 8 px from that page's edge, vertically centred on the slot's part in view
(`plusBox`, `edgeBefore` in `frontend/src/lib/addPagePlus.ts`). Hidden only when neither the gap nor
the slot is in view.

## 3. The picker (criteria 6 to 9)

Radix `DropdownMenu` anchored to the plus, `modal={false}` (wheel and pinch keep reaching the
canvas, criterion 8), content `updatePositionStrategy="always"` so it follows the plus while the
view moves (criterion 8: stays attached). Placement `side="right"`, `align="start"`, 4 px gap,
8 px collision padding (flips left or shifts at the viewport edge).

| Part | Value |
|---|---|
| Surface | The canvas context menu's: `bg-popover`, 8 px radius, 4 px padding, ring `foreground/10`, min width 160 px, max width 280 px; no heading (the trigger names it: `aria-labelledby` the plus) |
| Items | `role="menuitem"`, one per kind from the same list `AddPageGroup` gets (`workbenches` registry, criterion 6), in that order. Row 28 px (36 coarse), 8 px side padding, 5 px radius; kind glyph 16 px at 1.5 px (`glyphOf(kind.icon)`, the same glyph as the Kind chip), 8 px gap, kind word 14 px |
| Machine text | For a kind that takes a machine (Laser, Plotter, Embroidery, CNC): the machine it will use, right-aligned, 12 px `--panel-muted-fg`, at least 24 px from the word, truncated with an ellipsis (the place of the context menu's key text). It names the state, it is not a hint **(Proposal)** |
| Highlight | `data-highlighted:bg-muted` as the context menu; no separate selected look |
| Keys | Down / Up and Tab / Shift+Tab move (no wrap for Tab, §1.3), Home / End, Enter or Space picks, Escape closes with no change and focus returns to the plus, type-ahead on the word (Radix). While the picker holds focus, canvas keys do not run (as `0178`) |
| Outside press | Closes with no change and is swallowed: it does not deselect, start a stroke or activate a page (criterion 7) |
| First focus | The kind stored under `curvyo.addPage.kind`, else Drawing (criterion 9), for pointer and keyboard opening alike |
| Closes also when | another page becomes active (criterion 8), the plus stops being drawn (§2) |

**Machine rule (Frage b84g A).** The machine of a kind is the one the panel's group would preselect:
the profile marked `chosen` in that kind's list, else its first; a kind with an empty list adds a
page with no machine. Export `storedKind` / `storeKind` and the per-kind choice from
`AddPageGroup.tsx` (or a small shared module) and use them in both places, so the plus and the panel
can never disagree **(Proposal)**. A pick stores the kind under `curvyo.addPage.kind` (criterion 9).

## 4. After a pick (criteria 10 to 14)

One frame: the picker closes, the page exists and is active, rail, tabs, header chip, label and
status bar follow its kind ("Page activation" row), the polite announcement of page activation is
made once ("<name>, <kind> page, <n> of <total>"), the plus is at the next slot. No notice.

- **Focus:** the new page's row in the page list, as the panel's Add. If the page list is not on
  screen (another tab is open), focus goes to the canvas and the tab does not change **(Proposal)**.
- **View:** unchanged (tolerance 0) when the whole new page is in view. Otherwise **(Proposal)** a
  pan only, no zoom: the smallest pan that shows the whole page with 24 px margin; a page larger
  than the view at the current zoom is centred. Instant, no animation.

## 5. Keyboard and screen reader summary

| Key / event | Where | Result |
|---|---|---|
| Tab to the plus, Enter or Space | canvas chrome | opens the picker, focus on the remembered kind |
| Down, Up, Tab, Shift+Tab, Home, End | picker | move between kinds |
| Enter, Space | picker | adds that kind (§4) |
| Escape | picker | closes, focus back to the plus |
| Escape | plus focused, picker closed | the canvas's own Escape (nothing new) |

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

## 7. Design system changes

- Page kinds table: new rows "Add page plus (`7v46`)" and "Add page picker (`7v46`)" after "Add page
  group (`0098`)".
- Row "Drag ghost": one sentence for the laser page look (§6).
