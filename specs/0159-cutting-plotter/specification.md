# Cutting plotter: a plotter output page with a work area, Cut and Draw, Design Space SVG and HPGL

Status: Slice 1 Done (PR #543); later slices Draft (slice 1 MVP; later slices stay Draft until their criteria are written) (revised 2026-11-28, see Revision below; 2026-11-27; `adrs.md` and `ux-notes.md` in, UX mismatches applied as Proposals; earlier: Draft (2026-11-27; customer answers to Fragen 416 to 420 and 427 in; Fragen 428 A and 429 A (for now) answered 2026-11-27; waits for `adrs.md` (ADR 0097 written) and UX notes))
Priority: Should
Origin: Customer request 2026-11-27 (translated): three new machine families, cutting plotter first, built one after the other on `story/machine-families`, one PR at the end. Customer change of 2026-11-27: **first a thin end-to-end slice ("Durchstich") through all three families, then everything else.** Plan and answers: `docs/design-drafts/2026-11-machine-families/plan.md`. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Revision 2026-11-28 (customer, accepted behaviour change, his decision): **no mats**: a plotter page has a simple rectangular work area from the machine profile, a configurable grid is the existing per-page grid of `0090`, off by default, and the Machines tab is always visible on every page kind (criterion 20, shared with `0160` and `0161`). Customer addition 2026-11-28: **a plotter machine has several named work areas** (a mat is just a rectangle), so no new machine per mat (criteria 21 and 22). The mat criteria 3 to 5 are withdrawn, 1, 2, 6, 11, 13 and 17 are rewritten, criteria 19 (grid), 20 (Machines tab), 21 and 22 (work areas) are new. Plan `docs/design-drafts/2026-11-machine-families/ux-unify.md` is the UX side of the same revision.
Depends on: [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) (record envelope, library merge, the profile record's `kind` per family, materials per family in `curvyo-library-core`), `0098-page-kinds` (Add page and the output page), `0101` (operations and assignment), `0102-laser-fixtures` and `0113-fixture-sets-and-pins` (fixtures), `0029-laser-job-preview-and-output` (output group, Toolpath view, Export job file, one builder for file and view), `0150-operation-always-has-numbers`, `0076-single-line-fonts`, `0116-library-sync`.
Related: `0160-embroidery`, `0161-cnc-output` (its virtual GRBL tests the CutcutGo output), `0064-machine-connector`, `0139-laser-cut-path-options` (overcut), `0024` (SVG export).

## Order across the three families

Customer change 2026-11-27: 0159 slice 1, then `0160` slice 1, then `0161` slice 1 (the three MVPs, one "Durchstich"); after that every later slice of the three specs, in the order the lead sets. Frage 427 C still holds: a branch push after each family to look at, one PR at the end.

## User value

As a maker with a Cricut Maker 3 I want to lay out cut and draw work on a page that is my machine's work area, with a grid I set, and get a file that Design Space takes at the size I drew, so that I prepare everything in Curvyo and only press Go in Design Space. As a maker with an open plotter (Silhouette, Graphtec, a generic HPGL cutter) I want the same page to write the plotter's own file so I need no second program.

## What other tools do

Researched 2026-11-27 (lead's plan). Cricut Design Space: mats shown with their grid, but it re-lays out imported parts and owns the machine; the host protocol is encrypted. Silhouette Studio: GPGL, mats, registration marks, closed. Inkscape: HPGL export and the Silhouette extension (GPGL), no mat view, no per-tool settings. LightBurn: no plotters. **What we do better (Proposal):** one drawing feeds laser, plotter, embroidery and CNC pages; the page is the machine's work area with the page grid set to the maker's real mat or sheet; the preview and the file come from the same moves (as `0029`).

## Words

- **Plotter page:** an output page (`PageKind::Output`, ADR 0042) with process id `curvyo.cutter`. Add page offers it next to Laser (`0098`).
- **Work area:** a named rectangle (name, width, height) the machine can cut or draw in; a plotter profile holds a **Work areas** list, the first is the default; the page's active work area is the plotter page's size. Origin top left (Cricut convention) unless the profile says otherwise. **There are no mats (customer, 2026-11-28).**
- **Page grid:** the per-page grid of `0090` (spacing, subdivision, mode, origin corner), configurable like on any page; never part of the output.
- **Cut:** an operation whose items are cut along their outline by the blade.
- **Draw:** an operation whose items are drawn with a pen along their centre line.
- **Output format:** a field of the machine profile (as `0029` criterion 39 for the laser): `Design Space SVG`, `HPGL`, later `GPGL` and `CutcutGo`.

## Facts needed from the customer (not Fragen)

1. **Withdrawn 2026-11-28 (customer):** mat photos and border offsets; there are no mats.
2. The Design Space version he uses, and one check at the demo that an exported file lands at its drawn size (criterion 12).
3. **Withdrawn 2026-11-28 (customer):** the sheet's measured size and a 12 x 24 in mat photo.
4. For the research slice: USB captures of Design Space sending a small job to the Maker 3 (see slice 7).

## Slices

- **Slice 1: MVP** (criteria 1 to 22, below; 3 to 5 withdrawn): plotter page with the Cricut Maker 3 profiles and a generic HPGL profile, each with a rectangular work area, the page grid, Cut and Draw operations, path preview, export as Design Space SVG and as HPGL. One `format_version` bump, its number assigned at the final PR (Frage 431 A).
- **Slice 2: tools** (Later; criteria before Ready): Score/Crease (scoring stylus, scoring wheel), Perforate (dashed cut), Deboss, Engrave, Wavy, Foil; per tool pressure, speed, passes, blade offset (drag-knife corner compensation, in HPGL/GPGL only; Design Space does its own), overcut (reuses the overcut of `0139`); fine-point, deep-point, rotary, knife blade with passes; a tool change as a pause (clamp A/B).
- **Slice 3: cutter materials** (Later): a material library per material and tool (pressure, speed, passes) in the family records of ADR 0097, synced as `0116` (Frage 418 A); a test cut (small square with a triangle inside) instead of the laser's test grid; picks as `0146`.
- **Slice 4: more machines and formats** (Later): Silhouette Cameo 4/5 and Portrait over GPGL, Graphtec over GPGL (Frage 417 A; golden files only, the customer has none of them); DXF at mat scale for Brother ScanNCut; Silhouette work areas (12 x 12, 12 x 24, Portrait 8 x 12 in, published sizes) as plain profiles **(Proposal)**; **no mats** (customer, 2026-11-28).
- **Slice 5: CutcutGo** (Later; after `0161` slice 1): G-code output for Cricut machines running the CutcutGo firmware (Frage 416 B). The customer does not reflash his machine: built and tested only against golden files and the virtual GRBL of `0161`, never on hardware.
- **Slice 6: send** (Later): HPGL and GPGL sent over USB or serial through the connector (`0064`, `curvyo-connector-io`), tested against a fake device only.
- **Slice 7: research, Maker 3 direct drive** (Later; Frage 416 B; see below).
- **Slice 8: weeding** (Later): weed lines and weeding boxes for vinyl; kiss-cut versus cut-through as a Cut setting.
- **Later, not scheduled:** print-then-cut registration marks (R-MFG-CUT-002, Could). Matless cutting (Smart Materials) is withdrawn as a separate item: every plotter page is matless now (2026-11-28).

## Acceptance criteria

### Slice 1: MVP

Tolerances: positions and sizes 0.01 mm unless stated; flattening of curves at most 0.01 mm from the exact curve (as `0029`).

**Page, machine, work area, grid**

1. Given Add page, then it offers **Plotter** beside Drawing, Sketch and Laser (`0098`); a new plotter page takes the machine profile **Cricut Maker 3** by default (Proposal) and its first (default) work area, so its page is that **work area**, a plain rectangle, not editable by hand, origin top left (the profile may say otherwise, as the Generic HPGL cutter does), so the rulers, the panel positions and the export positions share one corner. Test: Add page, Plotter: a page of kind Output with process `curvyo.cutter`, 292.1 x 292.1 mm.
2. Given the machine profiles of the plotter family, then two exist built in: **Cricut Maker 3** (output format Design Space SVG; work areas "12 x 12 in mat" 292.1 x 292.1 mm (default) and "12 x 24 in mat" 292.1 x 596.9 mm, the published cut areas **(Proposal)**) and **Generic HPGL cutter** (output format HPGL; one work area 600 x 1000 mm (Proposal), origin bottom left). The separate profile "Cricut Maker 3 (long)" of the first draft of this revision does not exist. A plotter profile can be copied and edited like a laser profile (the record envelope of ADR 0097; the record key stays `kind = "cutter"`); a laser profile is never offered on a plotter page and the other way round. Test: the profile pick of a plotter page lists exactly the plotter profiles.
3. **Withdrawn 2026-11-28 (customer):** the mat fixtures (12 x 12 in and 12 x 24 in, grip pick, muted band). A plotter page has no mats.
4. **Withdrawn 2026-11-28 (customer):** the drawing of the mat (sheet, notch, printed field, cut area as nested areas; photos `cricut-mat-*.jpg` are no longer used by this spec).
5. **Withdrawn 2026-11-28 (customer):** the Mat grid switch and the mat printing (inch numbers, cm ruler, centre cross). Replaced by criterion 19 (the page grid).
6. Given an item outside the page (the work area), then the output group shows the check "Outside the work area" with the item count and Export is blocked, as the laser's work-area check (`0029`). An item partly outside counts as outside. Test: a 10 mm square moved 1 mm past the work area edge blocks Export.

**Operations**

7. Given a plotter page, then its Operations tab offers two operation kinds, **Cut** and **Draw** (one-line meanings in Frage 428), with assignment as on a laser page (`0101`). A Cut operation follows the outline of each item (a filled closed shape's outline, an open path itself, a text object's glyph outlines, a single-line font text (`0076`) its lines). A Draw operation follows the centre line of each item (a path itself whatever its fill; a single-line font text its strokes; a TrueType text its glyph outlines). Test: a filled circle and a single-line text in one Draw operation give one closed line and the text's strokes; the same items in Cut give the circle outline and the single-line strokes.
8. Given an operation, then it always has numbers (as `0150`): Cut has **Pressure** (1 to 100 %, default from the profile), **Speed** (mm/s, default from the profile) and **Passes** (1 to 10, default 1); Draw has Pressure and Speed. A value outside its range is refused with the range in the field message; each change is one undo step "Edit settings". In Design Space SVG output these numbers are not written (Design Space sets them): on a Design Space page the operation's numbers and the Machine block's Max speed, Default pressure and Default speed are **not shown and not editable**, but kept in storage, so a switch to an HPGL profile finds them **(Proposal, UX M5)**; the row has no unfold and no time. Test: Passes 11 is refused; an HPGL job writes the pressure and speed as in criterion 13.
9. Given several operations, then they run in list order, Draw before Cut by default for a new page (Proposal: a pen first, so a cut part does not move under the pen). Inside an operation the path order is the nearest-next order of `0029`.

**Preview**

10. Given the **Toolpath view** of the page (the toggle of `0029`), then it shows the job's moves from the same builder that writes the file: Cut lines red, Draw lines ink, travel thin dashed, an arrowhead at each path start and a numbered ring per operation, the total path length and, for HPGL, the time from length and speed. Test: the moves drawn equal the moves written (one builder, as `0029` criterion 9).

**Output**

11. Given a Maker 3 page (output format Design Space SVG), when Export job file is pressed, then the app saves one SVG per page named `<project> - <page>.svg`, the laser export's rule **(Proposal, UX M6/C15; the same rule for `.plt`, `.dst` and `.nc`)**, whose `width` and `height` are the **sheet's** size in `in`: the chosen work area plus 6.35 mm (0.25 in) on every side, that is a 12 x 12 in or 12 x 24 in sheet (`width="12in" height="12in"`) with a matching `viewBox`, each item at its position relative to the sheet's top-left corner (the work area's corner plus 6.35 mm in x and y), one group per operation named after it (`id` and `inkscape:label`: "Cut", "Draw", or the operation's name), all paths as strokes without fill, the Draw group in black and each Cut group in one colour. The grid is not written. Test: golden files `cutter_mat12_cut_draw.svg` and `cutter_mat24_cut.svg` in `curvyo-cutter-core/tests/fixtures/` (the names stay; they name the sheet, not a mat object).
12. Given that exported file imported into Design Space on the customer's computer, then each part has its drawn size within 0.1 mm (checked at the demo, fact 2). Whether Design Space keeps the positions depends on Design Space (it re-lays out parts that are not attached); the file keeps the positions so that Attach in Design Space restores them **(Proposal)**. Draw in Design Space is set by the maker on the Draw group (an SVG cannot carry it). If the size check fails, the fix is in the file's units, not in the drawing.
13. Given a Generic HPGL page, when Export job file is pressed, then the app saves `<project> - <page>.plt`: `IN;` then per operation `VS<speed in cm/s>;` and `FS<force>;` (force: Pressure mapped linearly onto the profile's force range, rounded to a whole number; Generic HPGL cutter 1 to 80 **(Proposal)**) and the paths as `PU x,y;` and `PD x,y,...;` in plotter units of 0.025 mm (40 per mm), integers, origin and axis as the profile says (bottom left, Y up by default), ending with `PU;` and `SP0;` (Proposal). Test: golden files `cutter_hpgl_square.plt` (a 50 mm square: corners at 0,0 and 2000,2000 units) and `cutter_hpgl_cut_draw.plt`.
14. Given Passes n on a Cut operation, then every path of it is written n times in a row, each pass on the same points. Test: Passes 2 doubles the `PD` runs of the golden square.
15. Given a flattened curve, then no written point lies more than 0.01 mm from the exact curve and consecutive equal points (after rounding to plotter units) are dropped.
16. Given an unchanged page, then two exports are byte-identical (no date, no random id).

**Format and libraries**

17. Given a project with a plotter page, then the file stores the page's process, profile copy (with its Work areas list), the page's active work area (name and size) and the plotter operations (the page grid is stored as on every page, `0090`) under a `format_version` assigned at the final PR (Frage 431 A; files saved by branch-push builds may not open after the merge); a build of the format before refuses it with the newer-version message; a file of the format before opens unchanged. Golden: `plotter_page_v<N>.curvyo` and a damaged variant `plotter_page_damaged_v<N>.curvyo` (work area width or height zero or negative, an empty Work areas list, pressure out of range: read as default with a notice).
18. Given plotter profiles in the library, then they sync across the maker's devices like laser profiles (`0116`), with the per-item sync toggle.
19. Given a plotter page, then its grid is the page grid of `0090` (shown switch, mode, base spacing, subdivision, angle, origin corner), configurable on that page like on any page; a new plotter page starts with the grid **off** (Proposal) and, when the maker switches it on, at 25.4 mm (1 in) spacing, subdivision 10 on Cricut profiles and 10 mm spacing on the Generic HPGL cutter, so a maker can set it to his own sheet or mat. The grid is never part of the output, and snapping to it follows `0060` (grid target on by default as `0090`). Test: with the grid switched on, an export is byte-identical to one with the grid off; changing spacing to 5 mm is one undo step of the grid and changes no item.
20. Given any page kind (Drawing, Sketch, Laser, Plotter, Embroidery, CNC), then the **Machines tab is always visible** and manages the machines of **all** kinds (laser, plotter, embroidery, CNC): list, add, copy, edit and delete, with the kind shown on each row; it is not limited to the active page's family. Picking a profile for the active output page offers only profiles of that page's family (criterion 2). Test: on a Drawing page the Machines tab lists the built-in laser, plotter, embroidery and CNC profiles; editing the work area of a plotter profile there changes a plotter page that uses it. Same criterion in `0160` (21) and `0161` (21) for their families; one tab, one implementation (UX: `ux-unify.md`).

21. Given a plotter profile in the Machines tab, then it holds a **Work areas** list: rows of name, width and height with add, rename, resize and delete (copy and reorder are Later); the first row is the default; at least one row stays (the last delete is refused with the reason); every size has a range (10 to 10000 mm) and is refused outside it. Built-ins as criterion 2. Each change is one undo step. Test: Maker 3 lists "12 x 12 in mat" and "12 x 24 in mat"; adding "A4 sheet" 210 x 297 mm lists it on every plotter page that uses this profile.
22. Given a plotter page, then a **Work area** picker sits next to the machine picker and lists the machine's work areas; picking one resizes the page to it in **one undo step**, anchored at the page's origin corner (top left on Cricut profiles, so items keep their position relative to it); an item left outside gets the check of criterion 6, nothing is moved or deleted. The choice is stored per page by name and size and matched against the profile by name, else by size; if neither matches, the page keeps its stored size and shows the notice "Work area no longer in the machine". Test: on Maker 3, picking "12 x 24 in mat" makes the page 292.1 x 596.9 mm in one undo step, and one undo restores 292.1 x 292.1 mm with the item positions unchanged.

### Slice 7: research, Maker 3 direct drive (exit criteria)

R1. Inputs: USB captures from the customer's Maker 3 while Design Space sends (a) one 20 mm square Cut and (b) the same square Draw, recorded with `usbmon` and Wireshark (fact 4). Without captures the slice does not start.
R2. Time-box: 3 working days of analysis **(Proposal)**. The result is a written finding in the spec folder (`research-maker3.md`): what the captures show, what is encrypted, what would be needed.
R3. Success means: Curvyo can make the Maker 3 cut a 20 mm square with nothing from Cricut shipped (no key, firmware or Design Space binary in the repo or the app, see Frage 429). Then a follow-up slice with its own criteria is drafted (send through the connector).
R4. Failure (encrypted beyond reach, or a Cricut key needed and Frage 429 stays A): nothing ships except the finding; Design Space SVG stays the route for the Maker 3, and the spec records the outcome.

## What changes accepted behaviour

- Add page gains the Plotter kind (`0098`); the profile record gains `kind = "cutter"` (ADR 0097); laser pages and files do not change.
- The output group, the Toolpath view and Export job file of `0029` serve plotter pages too; the laser's checks and numbers are untouched.

## Out of scope

- Driving the Maker 3 directly in slice 1 (slice 7 is research with an exit).
- Any Cricut key, firmware or Design Space binary in the repo or the app; reflashing the customer's machine.
- Registration marks, print-then-cut, matless cutting, weeding (slice 8), nesting (R-MFG-004).
- Bluetooth.

## Questions for the customer

Frage 428 (OP-MEANING-MVP): Meaning of the new MVP operations (all three families)
Answered 2026-11-27: A (customer).
- A: as written: **Cut** = the blade cuts along the outline; **Draw** = the pen follows the centre line; **Running stitch** = single straight stitches along the line; **Tatami fill** = the area filled with parallel, offset rows of stitches; **Satin** = a zigzag column along the line, as wide as its stroke; **Profile outside/inside** = the end mill runs around the outline, offset outward or inward by the tool radius.
- B: changes per operation (name them).
Recommendation A. Default if unanswered: A.

Frage 429 (CRICUT-KEY): What if the Maker 3 can only be driven with a key taken from Cricut's software?
Answered 2026-11-27: A, for now (customer).
- A: stop: write down the finding; Design Space SVG stays the route.
- B: Curvyo ships nothing of Cricut's but reads a key the maker enters from his own installation.
- C: keep researching without a time-box.
Recommendation A (legally clean, no dependency on Cricut's updates). Default if unanswered: A.

## Customer answers 2026-11-27 (machine families, all three specs)

- Frage 430 (LICENCE-CONSEQUENCE) A: Curvyo stays AGPL-3.0-or-later for good, commercial use included; the Ink/Stitch port as a GPL-3 crate is accepted.
- Frage 431 (MF-BRANCH-FILES) A: files saved by builds of the branch pushes may not open after the merge; the `format_version` numbers are assigned at the final PR.
- Frage 432 (MF-EMB-READ) A: an imported embroidery file becomes paths with a Manual stitch; viewing it is what matters, editing is secondary.
- Frage 433 (MF-TOOLS-DIR) A: CNC tools get their own `tools/` library, synced as `0116`.
- MF-REC-KIND: default A (technical, architect): the record key stays `kind` (`kind = "cutter"`, `"embroidery"`, `"cnc"`), no `family` key ([ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md)).

## UX notes

See [`ux-notes.md`](ux-notes.md) (mismatches M1 to M8 applied above as Proposals).

## Links

Requirements: R-MFG-001, R-MFG-002, R-MFG-003, R-MFG-CUT-001, R-MFG-CUT-003 to R-MFG-CUT-010, R-MAT-001, R-MAT-005. Plan: `docs/design-drafts/2026-11-machine-families/plan.md`. ADR: [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md). PR: -
