# CNC stock on the canvas

Status: Slice 1 Done (PR #678); slice 2 (camera) Draft, waits for `0120` (Ready for slice 1 (2026-12-13: spec, `adrs.md` and `ux-notes.md` agree with the criteria; Fragen 19, 20 and 21 default A applied, not answered by the customer). Slice 2 (camera) stays Draft until `0120` exists.)
Priority: Should
Origin: Customer (request of 2026-12-12)

Customer, 2026-12-12 (translated): "CNC stock is not yet how I imagine it. I don't want to set it with sliders or fields but on the canvas. When an object is placed on the CNC page, I want to be able to convert it into stock. Then a material thickness has to be addable; that lives in the style properties. There should also be a feature to detect the stock material by camera, exactly like on the laser cutter." Everything below not in that quote is **(Proposal)**, vetoable at the demo.

## What the customer wants, in plain words

The stock (the board or block the mill cuts into) is a shape the maker draws or places on the page and marks as stock, like any other object. It is not a form in the Machines tab. Its thickness is typed in the Style properties of that shape. Later, a camera over the bed finds the real board and offers its outline as the stock.

## How it works today (`0161` slice 11, Done)

- A CNC page has an optional **Stock** record in the Machines tab (Machine block): a Stock switch, then Width, Length, X, Y, Thickness and Into the bed as Value fields (`0161` criteria 124 to 131; code `frontend/src/components/workbench/MachinesTab.tsx` `StockBlock`, `editCncStock`, `CncStock` in `frontend/src/lib/machinesView.ts`).
- The stock is always an axis-aligned rectangle, one per page, stored as `stock: { width_mm, length_mm, thickness_mm, x_mm, y_mm, into_bed_mm }`; it is drawn under the toolpath, limits Profile depth to Thickness plus Into the bed, drives the outside-stock warning and the height map. The G-code never changes because of it (criterion 129). It is not a fixture and not selectable (criterion 125).
- **No camera exists anywhere in the app today.** The laser camera is only a plan: `0120` camera-calibration is named in `0121`, `0123` and `0140` but has no spec folder and no code; `0121` slice 3 waits for it. The only camera in the app is the browser camera for test-grid photos (`0112` criterion 27). So "like on the laser cutter" has nothing to reuse yet (Frage 21).

## User stories

- As a maker I want to draw or place a shape on the CNC page and say "this is my stock" so that I place the job on the board by eye, on the canvas, not by typing numbers.
- As a maker I want to give the stock a thickness in the Style properties, where I already set the other properties of a selected object.
- As a maker with a camera over the bed I want the machine to find my board and offer its outline as the stock, as the laser page will do for its workpiece.

## Slice 1: stock from an object, thickness in Style properties

1. Given a CNC page with a selected closed path, rectangle, ellipse or other closed shape, then the Select bar has a **Stock** toggle (`aria-pressed`, last group of the bar) and the Select tool's context menu has the item **Convert to stock**; both are offered for exactly one closed path, one closed primitive (rectangle, ellipse, polygon, star) or the stock itself (then they read pressed and **Release stock**). For any other selection (several objects, an open path, a group, a clone, text, an image) they are not in the tree (hidden, not disabled, `docs/design-system.md`). A compound path, even with all outlines closed (a board with a cut-out), is not offered for now (hidden); a later revision may add it. Not offered on a laser, plotter or embroidery page. Test: the toggle and the menu item are present for a rectangle and absent for an open path, a compound path and a two-object selection.
2. Given **Convert to stock** (meaning: Frage 19), then in one undo step "Convert to stock" the object becomes the page's stock: it keeps its position and outline, is drawn as a board under the items and the toolpath (the material look of criterion 125), stays selectable and movable on the canvas, is moved to the back of its layer and out of any group, is drawn under every item, fixture and toolpath whatever its place in the Layers list (its Layers row reads "<name> · Stock"), and is no longer an item any operation can cut or assign (it leaves every operation's members and the cut set). Test: a Profile with a rectangle produces no moves for that rectangle after it is converted; undo restores it as an item with its operation membership.
3. Given a page that already has a stock and a second **Convert to stock** (Frage 20), then the new object replaces the stock in one step; the old stock becomes an ordinary object again at its place, with the style it had before it was converted. Test: two converts leave exactly one stock.
4. Given a stock on the canvas, when the maker selects it, then the stock is moved, scaled, rotated and node-edited like any object, but it is **picked on its outline only** (as a guide is): a press inside the board is a press on empty canvas (it deselects and a marquee can start there), and Ctrl+A leaves the stock out; other ways to select it are its Layers row, Tab and a marquee that encloses it; moving the stock never moves the parts on it. The stock is the outline as it is (a rotated rectangle or a free shape is allowed); the checks of `0161` use that outline. Test: a press inside the board deselects and a press on its outline selects it; a stock rotated 30 degrees raises "cuts outside the stock" for a Pocket that leaves the rotated outline and none for one inside.
5. Given a stock selected, then the **Style properties** show a **Thickness** field (0.1 mm to the Z travel, default 10 mm, a Value field as criterion 41 of `0161`, one undo step "Edit thickness") and **Into the bed** (0 to 2 mm, default 0.3 mm, as criterion 126, one undo step "Edit into the bed"); fill and stroke are not shown (the stock has the board look); a value out of range is refused with the range in the field message. With the stock selected together with other objects, the Style properties show the normal blocks for the others and no Stock block. Test: type 18 in Thickness, a Profile Depth of 20 mm gets the "cuts 1.7 mm into the bed" block check as before.
6. Given a stock, then everything `0161` slice 11 specified keeps its behaviour on the stock outline: Depth limit (126), outside-stock warn (127), height map and 3D start from the outline (128), the G-code is unchanged (129). Test: every golden of `0161` passes unchanged with the default 200 x 150 x 10 stock converted from a rectangle at the same place.
7. Given a stock, then the Material label "<Material> · <Thickness>" at its front-left corner (criterion 125) is kept; for a rotated or free outline the front-left corner is the outline vertex nearest the front-left corner of its bounding box (front = the bed's front; `aavx` criterion 7 uses the same point); the material name stays the page's **Material** pick (no second name).
8. Given a stock selected, then the action **Release stock** (in the same menu) turns it back into an ordinary object in one undo step "Release stock" (the toggle pressed again or the context-menu item); the page has no stock after it, and the object belongs to no operation (undoing the Convert, not Release, restores its membership). Test: convert then release gives the original object, no stock register.
9. Given the Machines tab of a CNC page, then it has no Stock switch and no Width, Length, X, Y, Thickness or Into the bed fields (see Removed). Test: the tab's tree has none of them.
10. Given a project saved with the old stock record (`stock: {...}`), when it is opened, then the record becomes a rectangle stock object at X, Y with Width, Length, Thickness, Into the bed, at the back of the bottom layer, and the page reads as before. The project format stays 110: the stock is the optional project-file feature `cnc.stock_object` v 1 (ADR dqvc), not a `format_version` bump; an older build opens such a file with no stock and cuts nothing different. Goldens `cnc_stock_object_v1.curvyo` (a converted rotated rectangle, Thickness 18) and `cnc_stock_object_damaged_v1.curvyo` are added, `cnc_page_v100.curvyo` is kept as the migration input, and a test opens the file with the feature removed (no stock, nothing cut). A stock object in a damaged file with a thickness outside its range reads as 10 mm with a notice.
11. Given the whole slice, then no network, no new dependency and no change to G-code output (the guard of criterion 6).

## Slice 2: detect the stock by camera (needs the laser camera, Frage 21)

12. Given a machine profile with a camera (the same profile entry, calibration and snapshot as the laser page's, once `0120` exists) and a CNC page, when the maker presses **Detect stock** (next to Convert to stock, only on a machine with a calibrated camera), then the app takes a snapshot, finds the closed outline of the board on the bed, and shows it as a preview over the page in bed millimetres. Press Accept, and the outline becomes the stock exactly as Convert to stock does (criteria 2 to 8), in one undo step "Detect stock"; Escape or Cancel changes nothing.
13. Given no board is found (no closed outline of at least 10 x 10 mm), then the app says "No stock found." and offers nothing else; no retry loop, no guessing.
14. Given the detected stock, then its thickness is not measured: it is the default (10 mm) until typed in the Style properties; the app says so in one line "Thickness is not measured." beside the preview **(Proposal)**.
15. Given the camera image, then it never leaves the machine (as `0112` criterion 33); the detection runs locally.
16. Accuracy, the detection method and the preview come from `0120`'s accuracy figure; this spec fixes them only as "the board outline within the calibration's stated accuracy". Test: with a synthetic snapshot of a 300 x 200 mm board and an identity bed map, the stock outline equals the board within 0.5 mm.

7a. Given a stock on the canvas, then the 3D preview panel of `aavx` shows that same stock as a closed board in 3D, with its label anchored to the board's corner; this spec adds nothing to the panel and `aavx` reads the stock from the page whichever way it was made.

## Removed or replaced (deleted in the same PR as slice 1)

- The Stock switch, Width, Length, X, Y, Thickness and Into the bed fields of the Machines tab, `StockBlock`, `editCncStock`, `CncStock` and its view code in `MachinesTab.tsx` and `machinesView.ts`, the matching wasm bindings, and the session's field editing and range messages for them.
- `0161` criteria 124 (the fields and their entry), the stored `stock: { ... }` record and its code in `curvyo-cnc-core` and the page model, replaced by a stock mark and thickness on an object; criteria 125 to 131 stay as behaviour on the outline. `0161` gets a revision line pointing here; `docs/requirements.md` R-MFG-CNC stock wording is updated.
- The design-system row "CNC stock" (it says the Document tab; the stock is in the Machines tab) is replaced by the Select bar toggle and the Stock block of the Style tab when slice 1 lands (UX owner).
- Tests of the removed fields; their acceptance tests become tests of criteria 5 and 6 above.

## Out of scope

- Several stock pieces per page, nesting parts onto the stock, auto-placing the job on the stock, a stock library, stock as a fixture, a stock of any bitmap, a stock with a non-flat top (stock of revolution: round stock stays with `bn46`).
- Measuring thickness by camera or touch probe, the camera itself (calibration, lens distortion, live view): that is `0120`.
- Camera stock on plotter, embroidery or laser pages.

## Questions for the customer

Frage 19 [t8ry] (STOCK-CONVERT, default A applied 2026-12-13, not answered by the customer): What "Convert to stock" does
- A: The object **becomes the stock**: it keeps its outline and place, is drawn as a board, leaves the cut set (no operation can cut it, so no toolpath for its own outline), and **Release stock** brings it back as a plain object (undo also does). The outline is the stock, any closed shape, not only a rectangle. An open path, a group of several objects, text and images cannot be converted (the action is not shown).
- B: Same, but the stock is the **bounding box** of the object (always a rectangle), the outline object remains as a plain vector next to it.
- C: Same as A, but the object is **copied**: the original stays an item, the stock is a new object on top of it.
- Recommendation: A. Default if unanswered: A.

Frage 20 [zae3] (STOCK-ONE, default A applied 2026-12-13, not answered by the customer): Pieces of stock per page
- A: One stock per page; converting a second object replaces it (the first turns back into a plain object).
- B: Several stock pieces per page (several boards on the bed), each with its own thickness; the checks use the union.
- Recommendation: A (the height map, depth limit and G-code origin work from one board; several boards need a rule for which one an operation cuts). Default if unanswered: A.

Frage 21 [kt2m] (STOCK-CAMERA, default A applied 2026-12-13, not answered by the customer): The laser camera does not exist yet
- A: Slice 1 now; slice 2 waits until the laser camera (`0120`) is specified and built, then the CNC page reuses it.
- B: Build the camera foundation (`0120`: bed calibration and snapshot) inside this feature for the CNC page first; the laser page reuses it later.
- C: Drop camera detection for now.
- Recommendation: A (camera calibration is its own large feature; slice 1 already gives the canvas stock). Default if unanswered: A.

## Links

Requirements: R-MFG-CNC-004 (`docs/requirements.md`)  Related: `aavx` (3D preview panel), `0161` slice 11, `0102`, `0121` slice 3, `0123`, `0140`, `bn46`, `hhhm`  PR: (none yet)
