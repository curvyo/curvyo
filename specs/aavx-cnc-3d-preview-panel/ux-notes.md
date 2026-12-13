# UX notes: CNC 3D preview panel (`aavx`)

ux-engineer, 2026-12-12. Slice 1, plus the look checks of slice 2. **(Proposal)** throughout, vetoable at the demo. No new token or colour. `Rotate3d` moves from the play bar to the Operations tab. No popup, hint label or success notice.

## 1. Principle: the font preview's pane, not a box inside the tab

The font preview (`0077`) is not drawn inside the Fonts tab. It is the canvas area's **one side pane** (`sidePaneStore`, kinds font-preview, library-page, library-browser, before-after, licences), opened by a 28 px toggle in the tab. The 280 px panel is too narrow for a 3D view.

The 3D preview is therefore a **new pane kind `cnc-3d`**, opened from the Operations tab, with the font preview's split, divider, Full view and Close. Opening it closes any other open pane, by construction. The drawing keeps its zoom and top-left origin; the pane lies over the canvas, which is not resized (criterion 2).

## 2. The toggle in the Operations tab (criteria 1, 4)

- **Where:** the Operations tab's top row on a CNC page.
  - The row holds "Material for all" (when shown), 4 px, then the toggle at the right. Without "Material for all", the toggle stands alone at the right.
  - This matches the Fonts tab's search row: field, 4, Preview.
  - The toggle's place never depends on the rows, the selection or Material.
- **Look:** 28 x 28, `Rotate3d` 16 px at 1.5 px, name and tooltip "3D preview", `aria-pressed`, `aria-controls` (the pane). The pressed look is the font preview toggle's.
- **Presence:**
  - In the tree whenever the page has at least one CNC operation.
  - Absent on an empty CNC page and on every other page kind ("Hidden, not disabled").
  - Needs no Material, no Toolpath view and no stock.
- **Without WebGL 2:** greyed in place, `aria-disabled`, keeping its Tab stop. The tooltip has two lines, "3D preview" / "3D needs WebGL 2" (the recorded `0161` 25.1 exception).
- **Busy:** after 150 ms of a map or mesh build, `LoaderCircle` turns in its place with `aria-busy`. The old surface stays drawn until the new one replaces it.
- **Never opens by itself.** Selecting an operation or pressing Play does not open it.

## 3. The pane (criteria 1, 2, 10)

- **Region:** `role="region"`, "3D preview". Split right of the drawing at 35 % of the canvas area, with a 1 px `--toolbar-icon` at 25 % line on its left edge.
- **Divider:** the `SplitDivider` (7 px hit, `col-resize`, 3 px accent on hover, drag and focus, Left and Right 16 px, double-click resets), named "3D preview width".
- **Minimum sizes:**
  - The pane is at least 360 px wide.
  - The drawing is at least **652 px** (T1): the play bar's left edge at 152 px, the CNC play bar's 488 px (section 6) and 12 (review U3, 2026-12-13; was 600).
  - When a split would leave the drawing narrower, the pane opens Full, and the Full view button is not in the tree (the `0077` rule, with this kind's own drawing minimum).
- **Full view / Split view:** the `0077` buttons and rules. In Full view the drawing is hidden and `inert`, not unmounted.
- **State, per page, session only:** open or closed, split share, Full, camera and the pane's play position. Nothing is saved in the project and nothing is a History step. Another page kind hides the pane; coming back to the CNC page shows it as it was.

**Layout, top to bottom:**

- **Header:** the `0077` header frame: `--panel-bg`, 8 px padding, 1 px bottom line, one 28 px row. In it:
  - the subject line (12 px muted, ellipsis): "<page name> · 3 operations";
  - 8, **Reset view** (`RotateCcw`, "Reset view (Home)"; it moves here from the canvas overlay);
  - 4, Full view, 4, **Close** ("Close 3D preview").
- **Surface:** fills the rest of the pane. `role="application"`, `aria-roledescription` "3D view", name "Material in 3D", one Tab stop, 2 px accent focus ring inside its edge. It has the `--canvas-bg` ground.
- **Footer:** the pane's play area, section 4. It is always present and keeps its height.

## 4. The pane's own Play (criteria 3, 9)

- **Footer frame:** `--panel-bg`, 1 px top line (`--toolbar-icon` at 25 %), 8 px padding, the play bar's controls and looks.
- **From 520 px of pane width**, two lines:
  - line 1: Play / Pause, 10, slider ("3D run position"), 10, readout "2 min 3 s of 7 min 40 s · Z −5.00 mm";
  - line 2: the tool-change text at the left, "Removed: 12.4 cm³" at the right.
- **Under 520 px**, three lines: Play with the slider; then the readout at the left and "Removed" at the right; then the tool-change text.
- **No Material and no 3D toggle.** "Removed" is always shown, because the pane always shows material.
- **Own position:** the pane's Play, slider and keys never move the 2D play bar, and the 2D bar never moves the pane. The two can play at the same time.
  - Slider keys: `playKeys` (arrows 1 %, Page Up and Down 10 %, Home, End); tool changes stop Play.
  - Closing the pane pauses its Play and keeps the position.
- **Disabled, not hidden** (the play bar's recorded exception): while the job has no move, Play and the slider are greyed and the readout is empty.
- **Edits:** an edit rebuilds the map; Play pauses (built).
- **Warnings (T2, M5):**
  - A marker press **inside the pane** moves the pane's position.
  - A check's "line 412" text button in the Output group moves the 2D bar as today. While the pane is open, it also moves the pane's position. It is a "go to", not a play control.
- **Highlight (criterion 9):**
  - The selected operation rows' cutting moves are drawn at full `--cut`; the other cutting moves at 35 %; rapids unchanged.
  - With no row selected everything is full.

## 5. Camera, keys, focus (criterion 5)

- **Mouse and keys** as `0161` 25.3, but only on the surface:
  - Drag orbits (5° to 90° elevation); Shift or middle drag pans; the wheel zooms to the pointer (0.1× to 50×).
  - Arrows orbit 15°, + and − zoom 1.25×, Home resets.
  - Cursors `grab`, `grabbing`, `move`.
  - The start view is the front, 45° above, the stock (else the work area) fitted with a 10 % margin.
- **Containment:** pointer and wheel events never reach the canvas, and keys the surface takes never nudge the selection. The tool rail works as always; nothing has to leave 3D.
- **Escape:**
  - inside the pane: first cancels a running drag (the camera returns to its place at the press), else closes the pane;
  - outside the pane: never closes it (T3), unlike the font preview, because the pane is meant to stay open while you work.
- **Focus:**
  - Opened by a key: the focus goes to the surface. Opened by a mouse press: it stays on the toggle.
  - Closed with the focus inside: the focus goes to the toggle when the Operations tab is shown, else to the canvas.
- **Tab order:** Reset view, Full view, Close, surface, Play, slider.
- **Reduced motion:** no camera tweens. Reset is instant in any case.

## 6. The 2D play bar after this slice (criterion 4)

- The 3D toggle and its reserved slot (N45) go. Material stays.
- The CNC bar's minimum becomes **488 px** (520 less the 32 px slot; T4).
- Line 2 and "Removed" are unchanged.
- The canvas never switches to 3D.

## 7. The board, the label, the states (criteria 6, 7, 8)

- **Board:** a closed prism of the stock outline (`5mrn`): top, bottom and every side wall, lit as 25.2. The top carries the depth colours. The walls are uncut `--toolbar-bg`, darker by the light only. Through-cuts show the `--canvas-bg` ground.
- **Label:** "Plywood · 18 mm", the canvas text, 11 px ink with a 2 px white halo (`--selection-casing`), `aria-hidden`, not hit, not a Tab stop.
  - Anchor: the projected top point of `5mrn` S8 (the outline point nearest the front-left corner). The label's left edge sits 4 px right of it and its baseline 4 px above it, so from the start view it sits on the top face.
  - When that point is hidden, it moves to the nearest visible top corner without animation.
  - It is hidden while the board's projected width is under 80 px.
  - The surface's accessible description ends with the label text.
- **No stock (criterion 8):** the work-area outline at Z = 0 (1 device px ink), the surface over the work area, no board walls and no label (T5, M6).
- **No operation left** (the last one deleted or undone while open): the pane closes and the focus goes to the canvas, because the toggle has left the tree.
- **No move but operations exist:** the surface shows the uncut board or sheet; Play is disabled.
- **No WebGL 2** (the pane was opened before the failure, or the context is lost): the surface shows one centred 14 px muted line, "3D needs WebGL 2." Header and footer stay.
- **Slice 2:** no new UI. The finer cells are judged at the demo, as criterion 15 says.

## 8. Decisions for veto (Proposal)

- **T1** The drawing minimum is 652 px for this pane kind; below it the pane opens Full.
- **T2** Markers move the pane; a check's "line n" moves both while the pane is open.
- **T3** Escape outside the pane does not close it.
- **T4** The 2D CNC bar shrinks to 488 px.
- **T5** Without stock there are no walls (as criterion 8).

## 9. Mismatches for the product owner

- **M1 (criterion 1):** the font preview is a canvas-area side pane opened from its tab, not a panel inside the tab, and it has no "collapsed" state (open, closed, Split or Full). Reword: "the Operations tab has a **3D preview** toggle; it opens the canvas area's side pane as the font preview's Preview toggle does (split, divider, Full view, Close)". The test is unchanged, on the toggle.
- **M2 (all):** the tab is called **Operations** in the UI and the design system, not "Operation".
- **M3 (criterion 2):** "the canvas stays exactly as it is". Add: "the pane lies over the right part of the canvas area; zoom, scroll and origin are unchanged".
- **M4 (criterion 1):** add the drawing minimum (T1) and the WebGL 2 greyed exception.
- **M5 (criterion 3):** the Output checks' "line n" button (`0161` 24.3) moves "the slider". Say which: T2.
- **M6 (criterion 8):** without stock the material is an open sheet, which is the look the customer called "open on one side". Choose:
  - A: as written (open sheet);
  - B: a closed slab over the work area, as deep as the deepest cut.

  Recommendation B. Default A, the spec as it stands. The lead may put this to the customer.
- **M7 (criterion 7):** "front-left top corner" needs `5mrn` S8 for a rotated or free outline.
- **M8 (criterion 9):** "selected in the Operation tab" means the selected operation rows (several allowed), not an unfolded body.
- **M9 (Removed):** also remove N45's reserved slot and the 520 px width; the design-system rows "CNC play bar" and "3D view" are rewritten when this slice lands (UX owner).
