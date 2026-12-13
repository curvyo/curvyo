# CNC 3D preview panel

Status: Slices 1 and 2 Done (PR #678) (Ready for slice 1 (2026-12-13: spec, `adrs.md` and `ux-notes.md` agree with the criteria; Fragen 23 and 24 default A applied, not answered by the customer). Slice 2 is Ready too: its criteria are testable and Frage 23 is answered.)
Priority: Should
Origin: Customer (request of 2026-12-12)

Customer, 2026-12-12 (translated): the 3D view should be a preview panel in the Operations tab, like the font preview; he does not like that the canvas changes so much when switching to 3D, "the preview panel is perfect for this"; the existing Play bar stays where it is for the 2D view and the new panel gets its own Play with a timeline; the 3D button must always be findable (today Material must be switched on first); in the 3D view the "Stock · 30.6 mm" label does not move with the material and the stock block is open on one side; "the material removal resolution is still too low, 5x finer would be great if performance allows". Everything not in that quote is **(Proposal)**, vetoable at the demo.

## User value

As a maker preparing a CNC job I want to look at the cut material in 3D in a pane next to my operations, without my canvas changing, so that I check depth, order and finish before I cut, on a board that looks like a board.

## How it works today (`0161` slices 9 to 11, Done)

- The play bar of the Toolpath view has a **Material** toggle (criterion 106) and, only when Material is on, a **3D** toggle (116) that replaces the whole canvas by the surface; criteria 117 to 123 specify orbit, tiles and budgets (code: the 3D view in `frontend`, `wgpu` on WebGL 2, CN47).
- The map is a grid of **0.25 mm** cells, coarsened to 0.5 or 1 mm above **4 million** cells (107); budgets (115, 123, thread or main-thread CPU time, Proposal): full map of a 300 x 300 mm area (1.44 million cells) 300 ms for the golden and 1,500 ms for 1,000 Profile items; Play frame 8 ms; scrub 50 ms; 2D draw 16 ms; 3D orbit, Play frame and entering 3D 16, 16 and 300 ms.
- Bugs seen: the stock label stays at its screen place while the surface is turned; the stock block has one open side wall.

## Slice 1: the panel with its own Play, a closed stock, a label that sticks

1. Given a CNC page with at least one operation, when the Operations tab is open, then its top row has a **3D preview** toggle (28 px, `aria-pressed`) that opens the canvas area's side pane **3D preview**, a new pane kind like the font preview's (split, divider, Full view, Close; opening it closes any other pane). It needs no Material switch, no Toolpath view and no stock: the toggle is in the tree as soon as the page has a CNC operation, and absent on a page with none and on every other page kind (hidden, not disabled). The pane is at least 360 px wide and the drawing at least 652 px (the play bar's 152 px left edge, its 488 px and 12; review 2026-12-13, was 600); when a split would leave the drawing narrower the pane opens Full. Without WebGL 2 the toggle is greyed in place (`aria-disabled`, tooltip "3D needs WebGL 2"). Test: the toggle is present with one Profile and Material off, absent on an empty CNC page and on a laser page.
2. Given the panel open, then the pane shows the page's height map (criterion 106 to 109, the same map and builder, 112) as the lit, shaded surface of criterion 116 with the toolpath (cutting red, rapids dashed), the warnings' markers (110) and the tool at the play position; the **canvas stays exactly as it is**: the pane lies over the right part of the canvas area, and zoom, scroll, origin, tool rail and canvas content are unchanged. Test: opening, closing and orbiting the panel leaves the canvas state and the session's canvas view unchanged.
3. Given the panel, then it has **its own** Play, slider with a time readout, and the "Removed: 12.4 cm³" readout, driven by the same virtual GRBL time as the play bar but with **its own play position**: the panel's Play and slider never move the 2D play bar, and the play bar never moves the panel. The one exception is a check's "line n" button in the Output group: it is a "go to" and moves the 2D bar as before and, while the pane is open, also the pane's position; a marker pressed inside the pane moves only the pane. Test: Play in the panel leaves the play bar's time at its value, and the reverse.
4. Given the 2D play bar (criteria 11, 106 to 111), then it stays where it is and works as before; its **3D toggle is removed**, and so is the canvas 3D mode behind it (see Removed); the CNC bar's minimum width shrinks from 520 to 488 px with the toggle's reserved slot. The Material toggle stays for the 2D map. Test: the play bar's tree has no 3D toggle.
5. Given the panel, then orbit, zoom, pan, Reset view and the keyboard of criterion 117 work inside the panel only (pointer events of the panel never reach the canvas; a press on a canvas tool needs no leaving of 3D any more). Test: the camera tests of 121 pass with the panel as owner.
6. Given a page with a stock (`5mrn`, or the Stock record of `0161` until it lands), then the panel draws it as a **closed board**: a prism with a top, **all side walls** (four for a rectangle, one per outline edge for a rotated or free outline of `5mrn`) and no open side at any orbit angle; the cut material is shown on the top face and the walls stay uncut at the stock's edge (cuts that leave the outline lower the walls' tops, never open them). Test: a unit test over the wall index generation counts the walls for a rectangle (4) and for a 6-sided outline (6) and finds every wall edge shared by two faces, the walls' bottom loops closed (no bottom face is drawn); a screenshot at the demo (the same stock seen from front, back, left and right).
7. Given the stock's label "Stock · 30.6 mm" (criterion 125 of `0161`), then in the panel it is anchored to the **stock's front-left top corner in 3D space**, projected every frame, so it moves, turns and scales with the board when the view orbits or zooms and stays next to that corner; for a rotated or free outline the corner is the outline vertex nearest the front-left corner of its bounding box (`5mrn` criterion 7, front = the bed's front). The label keeps the same text as on the canvas and is hidden while the board's projected width is under 80 px. Test: the projection of the anchor is unit-tested for two orbit angles and a zoom (the label's screen point equals the projected corner within 1 pixel).
8. Given a page without a stock, then the panel draws the work area's outline at Z = 0 and the material as a **closed slab** over the work area as deep as the deepest cut (top, side walls and the surface of criterion 106, material assumed everywhere), with no label; no side is open (customer's complaint, Proposal B of the UX review). Test: the wall test of criterion 6 passes on the slab.
9. Given an operation selected in the Operations tab, then the panel highlights the moves of the selected operation rows (several allowed, not an unfolded body) (a thin brighter line) and dims the others **(Proposal)**; no selection highlights nothing. Test: the highlight set equals the selected operation's move range.
10. Given the panel, then its open or closed state, split share, camera and play position are session state per page (another page kind hides the pane; coming back shows it as it was); nothing changes in the project format. Test: reload restores the closed panel and the default view.
11. Given the budgets (numbers Proposal, the architect confirms them), then in the panel: orbit or zoom within 16 ms per frame (main-thread CPU time), a Play frame's tile rebuild and draw within 16 ms, opening the panel (levels and atlas upload) within 300 ms, all on the map of criterion 115 (the same numbers as 123); a closed panel costs nothing per frame (no draw, no tile upload, the map is built only as the 2D map or the panel needs it). Test: the 123 timing tests run against the panel, thread CPU time, never wall time.
12. Given the tests, then the closed-board mesh, the label anchor, the separate play positions and the panel's presence rules are unit-tested; the look is checked at the demo (Pocket, Profile and V-carve on one page with a stock).

## Slice 2: five times finer material removal

13. Given a CNC page, then the height map's cell is **0.05 mm** (**Proposal**: 5 times finer per axis, 25 times the cells of 0.25 mm) wherever the budgets hold, and the cell grows only as far as the budgets of criterion 16 force it; the map still says within 0.01 mm plus half a cell of the exact swept surface (107). Criterion 107 of `0161` gets a revision line pointing here.
14. Given the adaptive rule, then the cell is chosen per page from the work area and the job: the **finest cell of 0.05, 0.1, 0.15, 0.2 or 0.25 mm** whose full map still meets the build budget of criterion 16 and whose cell count stays at or below a cap (**Proposal**: 16 million cells, for memory; the architect sets the cap and the storage, f32 or f16, and the tile atlas for the panel); a larger area gets a coarser cell, never a refused page. Test: a 100 x 100 mm area gets 0.05 mm (4 million cells), a 300 x 300 mm area gets the finest cell under the cap and the budgets, and the rule is a pure function with a table test.
15. Given a cell finer than 0.25 mm, then the panel and the 2D map show it (a Pocket's wall of 0.2 mm detail, a V-carve's tip and a 0.5 mm ball groove are visibly cleaner than at 0.25 mm: checked at the demo), the 3D tiles of criterion 119 keep their triangle bound by their stride (the bound coarsens the calmest tiles first, so at a fine cell the 3D gain shows where the budget leaves full detail and when zoomed in; the 2D map and the readouts always use the full cell), and the readouts (depth under the pointer, "Removed") agree with the coarse map within the tolerance of 107. Test: the volume test of 108 and the groove test hold at the chosen cell, and the same job at two cell sizes gives volumes within 1 %.
16. Given budgets (Proposal, thread CPU time; the architect confirms), then a 100 x 100 mm area at 0.05 mm (4 million cells) builds the golden of criterion 68 within 300 ms and the job of 1,000 Profile items within 1,500 ms  a Play frame within 8 ms; a scrub within 50 ms; the 2D map and the panel draw within 16 ms per frame. The numbers of 115 are for 1.44 million cells at 0.25 mm; they do not scale with the cell count: a sweep visits cells about 25 times as often at 0.05 mm for the same job whatever the area, so the cell rule (criterion 14, `adrs.md` PV4) picks the finest cell whose map stays within 1,500 ms; a Play frame on a heavy move may run slower than its speed (Frage 24), the map never lags the tool. If these cannot hold at 0.05 mm on the reference input, the finest cell that does is built and the PR says so with the measured numbers; the customer decides whether to loosen a budget **(Frage 23)**.
17. Given the finer map, then the project format does not change (the cell is derived at run time, not stored), no new dependency and no change to G-code output.

## Removed or replaced (deleted in the same PR as slice 1)

- The canvas **3D toggle** of the play bar (`0161` criterion 116) and the canvas 3D mode: its state, the swap of the canvas for the surface, the leaving of 3D on a tool press (117's last sentence), the tests of the toggle (121's toggle state) the toggle's reserved slot (N45) and the 520 px bar width, and any code only they used. The design-system rows "CNC play bar" and "3D view" are rewritten when slice 1 lands (UX owner). The surface renderer, tiles, camera math and the warnings' markers are kept and are used by the panel.
- `0161` criteria 116 and 117 get a revision line pointing here; the canvas stays a 2D canvas in every state. `docs/requirements.md` 3D wording is updated.

## Out of scope

- A second 3D mode on the canvas, a separate window, stereo or VR; rendering the stock with a texture or wood grain; a cutaway or section view.
- A second map in the panel (a different tool path than the page's), comparing two jobs, exporting the 3D view as an image or a mesh.
- The stock itself on the canvas, its Convert action and the camera: `5mrn` (the panel shows whatever stock the page has).

## Questions for the customer

Frage 23 [zqgm] (CNC-3D-FINE, default A applied 2026-12-13, not answered by the customer): Slower first build against a finer map
- A: Build at the finest cell that holds the budgets of criterion 16 and report the measured numbers in the PR.
- B: Always 0.05 mm, whatever it costs (large areas take several seconds, the page shows a "Building map" state).
- Recommendation: A. Default if unanswered: A (the question is only open if the measured finest cell is coarser than 0.15 mm on a 300 x 300 mm area).

Frage 24 [w0sd] (CNC-PLAY-FINE, default A applied 2026-12-13, not answered by the customer): Play on a fine map
- A: Keep the finest cell; on heavy moves Play runs slower than its speed (the map never lags the tool).
- B: Pick a coarser cell whenever Play could not keep its speed.
- Recommendation: A (the build already holds its budget; only Play slows, and only on heavy moves). Default if unanswered: A.

## UX notes

See `ux-notes.md` in this folder.

## Links

Requirements: R-MFG-CNC (3D wording)  Related: `0161` slices 9 to 11 (criteria 106 to 123), `5mrn` (stock on the canvas), font preview  PR: (none yet)
