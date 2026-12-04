# Plan: cutting plotter, embroidery, CNC (draft, 2026-11-27)

Customer request of 2026-11-27: three new machine families, built one after the other, one PR at the
end (customer's choice, overrides "one PR per slice"). Branch `story/machine-families`. Implementation
on Opus. `cargo clean` done (418 GiB freed); the full gate runs once per family plus once before the PR.

Numbers: specs 0159 (plotter), 0160 (embroidery), 0161 (CNC); ADRs from 0097; Fragen from 416.

## 0. Shared groundwork (before the plotter, invisible)

- ADR 0097 "second machine family": what moves out of `curvyo-laser-core` (record envelope, library
  merge, machine profile envelope with a `family` field, material records per family) into
  `curvyo-library-core`; already planned in ADR 0038 / 0055 §7 and `docs/technical-debt.md`.
- Output page stays one page kind (`PageKind::Output`), new process ids `curvyo.cutter`,
  `curvyo.embroidery`, `curvyo.cnc` (ADR 0042 already foresees this).
- One project `format_version` bump per family (68, 69, 70 if nothing else merges first; after the rebase of 2026-11-29: plotter 72, embroidery 73, CNC 74, air per operation 75).
- A shared job timeline/simulation shape only where two families really share it (rule §5).

## 1. Cutting plotter (spec 0159, crates `curvyo-cutter-core`, device part in `curvyo-connector-io`)

What the research says:
- Cricut Maker 3: the host protocol is encrypted, no open driver; direct drive is not realistic. The
  honest route is export (SVG, at mat scale and mat origin) for Design Space. Custom firmware
  (CutcutGo, GRBL) exists but reflashes the machine.
- Open machines: HPGL (Vevor, USCutter, Skycut, Liyu, Roland via HP-GL/CAMM-GL), GPGL (Graphtec,
  Silhouette Cameo 4/5 and Portrait over USB; documented by the Inkscape Silhouette extension).

Slices:
1. Plotter output page: machine profiles (Cricut Maker 3, Silhouette Cameo 4/5, Portrait, a generic
   HPGL cutter, Graphtec), work area, **mats as fixtures** (12x12 in, 12x24 in, LightGrip, StandardGrip,
   StrongGrip, FabricGrip) with the **printed 1 in grid on/off** on the output page, matched to the mat
   (origin top left, cut area 11.5 x 11.5 in; exact offsets measured on your mat, see Frage 420).
2. Operations (tools): Cut (knife: fine-point, deep-point, rotary, knife blade with passes), Score/
   Crease ("falzen": scoring stylus, scoring wheel), Perforate (dashed cut), Draw/Write (pen; with
   single-line fonts from `0076`), Deboss, Engrave, Wavy, Foil. Per tool: pressure, speed, passes,
   blade offset (drag-knife corner compensation), overcut; tool change as a pause (clamp A/B).
3. Cutter materials: a material library like the laser's (per material and tool: pressure, speed,
   passes), synced like `0116`; a test cut (small square plus triangle) instead of a test grid.
4. Output: SVG/DXF export at mat scale for Cricut Design Space and Brother ScanNCut; HPGL and GPGL
   writers with golden files; sending over USB/serial through the connector for HPGL/GPGL machines.
5. Weed lines and weeding boxes (vinyl), kiss-cut vs. cut-through as a tool setting.

## 2. Embroidery (spec 0160, crate `curvyo-embroidery-core`)

What the research says:
- W6 EU7 (W6 N 5000 Exklusive / N 8000 Exklusive): field 150 x 250 mm, hoops 150 x 250 and 100 x 100
  (to be confirmed by you), files by USB stick; format probably JEF (Janome based), not confirmed.
- Ink/Stitch is GPL-3; Curvyo is AGPL-3.0-or-later, so a port with attribution is licence compatible
  (GPLv3 §13); pyembroidery (formats) is MIT. See Frage 422.

Slices:
1. Stitch model (stitches, jumps, trims, colour changes, stops, tie-in/tie-off) and an embroidery
   output page with hoops as fixtures (EU7 hoops), thread colours, stitch simulation (play, speed,
   stitch count, thread length, time).
2. Line stitches: running, bean, manual, zigzag, E-stitch, ripple.
3. Satin column (two rails or one path with variable width from `0110`), underlays (centre walk,
   contour, zigzag), pull compensation, short stitches.
4. Fills: tatami (angle, row spacing, max stitch length, staggers), offset/contour fill (the
   "Füllung mit Offset"), guided, meander, circular, linear gradient; fill underlay; end rows.
5. Stitch order, travel, jumps vs. trims, lock stitches, start/end points, path direction (R-MFG-EMB-005),
   right to left (see Frage 425).
6. Patterns: fill patterns and pattern stitches ("schöne Muster").
7. Embroidery fonts (lettering): a font format, a starter set, letters routed for few trims.
8. Formats: write JEF, DST, EXP, PES/PEC, VP3, XXX, U01 first; read the same; golden files each.
9. Embroidery materials: fabric presets (density, underlay, pull compensation, stabiliser), synced.

## 3. CNC (spec 0161, crate `curvyo-cnc-core`, simulator in `curvyo-connector-io`)

Slices:
1. CNC output page: machine profile (work area, spindle range, Z travel), stock (size, thickness,
   material), tool library (end mill flat/ball, V-bit with angle, drill; diameter, flutes, feeds).
2. Operations: Profile (inside/outside/on line, step-down, tabs from `0139`), Pocket (offset, step-over),
   Drill (peck), V-carve (medial axis, depth from bit angle; reuses `0117` centre lines). Toolpath preview.
3. G-code per dialect: GRBL (no M6: M5, retract, M0 pause, comment, re-zero), Mach3, Mach4 (M6 T,
   G43 H, canned cycles), LinuxCNC (M6 T, G43, G64 P, canned cycles); arcs as IJK only; golden files.
4. Tool changes: grouping by tool, change order, manual change with pause and probe (G38.2).
5. Simulation: a virtual GRBL controller in Rust (speaks the GRBL serial protocol to our connector,
   rejects unsupported codes like real GRBL, planner with acceleration for time) plus a 2.5D height-map
   of removed material with play/scrub and warnings (rapid into stock, out of bounds).

## Order and gates

0 -> 1 (plotter) -> 2 (embroidery) -> 3 (CNC); per family: PO spec, architect ADR, UX notes, plan,
build test-first, tester; full gate once per family; one PR with all three at the end.
Biggest risks: size (each family is several weeks of normal work), embroidery quality versus
Ink/Stitch, unverifiable hardware (Cricut only by export; no CNC; W6 file format unconfirmed).

## Customer answers (2026-11-27)

- 416 B, and CutcutGo supported too, but the customer does not reflash his machine (CutcutGo output is
  built and tested only against golden files and the GRBL simulator, never on hardware). B means a
  reverse-engineering slice of the Maker 3 host protocol; it needs USB captures from the customer's
  machine and may fail (encrypted protocol); the SVG export for Design Space is built either way.
- 417 A (Silhouette Cameo 4/5, Portrait over GPGL, generic HPGL); the customer has no other plotter,
  so only the Cricut is tested on hardware.
- 418 A (libraries for cutter materials, embroidery fabrics, CNC tools; synced).
- 419 A (mats from published sizes, matched to a photo of the customer's mat).
- 420 DST (the W6 EU7 reads DST); hoops 150 x 250 and 100 x 100 mm as default until confirmed.
- 421 C (port Ink/Stitch into its own crate marked GPL-3, attribution per file).
- 422 C and 423: lettering comes from the normal font library (TrueType and single-line fonts, plus
  Ink/Stitch fonts added to that library where their licence allows); no extra font things in the
  embroidery view. "Right to left" is read as stitch direction (423 A, default) (Proposal).
- 424 A (write and read JEF, DST, EXP, PES/PEC, VP3, XXX, U01).
- 425 A (GRBL, grblHAL, Mach3, Mach4, LinuxCNC).
- 426 C (virtual GRBL, planner time, 2.5D height map, plus a 3D view).
- 427 C (core of each family first; a branch push after each family to look at; one PR at the end).
- 430 LICENCE-CONSEQUENCE A: Curvyo stays AGPL for good, also for commercial use; the Ink/Stitch port is accepted.
- 431 MF-BRANCH-FILES A: files saved by branch-push builds may not open after the merge; format numbers are assigned at the final PR.
- 432 MF-EMB-READ A: an imported embroidery file becomes paths with a Manual stitch; viewing matters, editing is secondary.
- 433 MF-TOOLS-DIR A: an own `tools/` library for CNC tools, synced.
- MF-REC-KIND: default A (technical): the record key stays `kind` (`kind = "cutter"` etc.), ADR 0097.

## Order change (customer, 2026-11-27)

First an early end-to-end thin slice through all three families, then everything else:
1. Groundwork needed by the three MVPs only.
2. MVP plotter: output page, Cricut Maker 3 mat with grid toggle, Cut and Draw, SVG export for
   Design Space and an HPGL file.
3. MVP embroidery: output page, EU7 hoop, running stitch, tatami fill, simple satin, stitch preview,
   DST export.
4. MVP CNC: output page, stock and one tool, Profile inside/outside, GRBL G-code, virtual GRBL
   simulator with toolpath preview.
5. Branch push, customer tries the three MVPs.
6. Then the remaining slices of each family (order agreed after the MVP demo); one PR at the end.

## Customer feedback 2026-11-29

- [x] Machines tab: every machine row always unfolded; row fold state and its session memory
  removed (`machinesTabMemory.ts` keeps only the Name and "…" requests). Test: `machinesTabRows`, `machinesTabMemory`.
- [x] Armed delete of machine rows and work areas is the `0081` Inline delete confirm through the
  tab's one `useDeleteArm` (4 s, `--destructive-soft` row, filled trash). Test: `machinesTabRows`.
- [x] Add page on every machine row: `add_page_of_kind(section.process, row id)`, one step.
  Test: `machines::tests::a_rows_add_page_adds_a_page_of_that_machine_in_one_step`.
- [x] Family numbers through the laser's `SettingsNumberField` (chip text, Up/Down steps, silent
  revert). The laser rows have no slider (customer rule "plain fields, not sliders"). Test: `familyFields`.
- [x] Frage 438 A (customer 2026-11-29): every operation settings number of the four families is the
  panel's Value field with its fill bar (`SettingsValueField`): a drag commits once, Up/Down steps,
  the session's message; the bars end at the machine's max feed, Max speed and Z travel (view
  fields `max_speed_mm_min`, `maxSpeed`, `maxDepth`); design-system rule exception recorded.
  Tests: `familyFields`, `machine_families_0098`, `output_page::tests::the_family_bodies_carry_the_machine_limits_of_their_bars`.
- [x] Kind chips on a family page's assigned items under View: Operations, six family glyphs in
  `curvyo-render-core`. Tests: `operation_symbol::every_family_glyph_draws_in_ink`, `family_look::tests`.

## Order after PR #543

Customer 2026-11-29: Frage 437 A first, then every remaining slice of `0159` (P), `0160` (E) and `0161`
(C) one after another on this branch until he asks for the PR; UX polish of the new components at the very
end. Product owner's proposal (2026-11-29): the families advance in step, one small end-to-end slice at
a time. Slice numbers are the specs' numbers after the renumbering of 2026-11-29 (each spec's "Slices"
has the old-to-new map). A slice that brings a new operation is built only after the customer has
confirmed its one-line meaning (`CLAUDE.md` §3; Fragen 490 to 499, defaults A). Criteria are written
before each slice is Ready.

| # | Slice | Meaning in one line | Frage |
|---|---|---|---|
| 1 | P2 Operations view | Plotter items drawn as their Cut (red) or Draw (ink) line, live. | 437 A |
| 2 | E2 Operations view | Embroidery items drawn as their stitches in the thread colour, live, with a stitch cache. | 437 A |
| 3 | C2 Operations view | CNC Profiles drawn as the tool-width band on the tool-centre path, Outside and Inside visible, live. | 437 A |
| 4 | P3 tools 1 | Score/Crease and Perforate operations; blade offset and overcut on Cut. | 490 |
| 5 | E3 line stitches 1 | Bean, Manual and Zigzag stitch operations. | 492 |
| 6 | C3 pocket and drill | Profile on the line, Pocket and Drill operations; drill in the tool list. | 496 |
| 7 | P4 tools 2 | Deboss, Engrave, Wavy, Foil; blade kinds; tool change as a pause. | 491 |
| 8 | E4 line stitches 2 | E-stitch and Ripple operations. | 493 |
| 9 | C4 tabs and V-carve | Tabs on profiles and the V-carve operation; ball end mill and V-bit. | 497 |
| 10 | E5 satin columns | Two-rail and variable-width satin, underlays, pull compensation, short stitches. | 494 |
| 11 | E6 fills 1 | Contour fill, fill underlay, end rows, staggers. | 495 |
| 12 | E7 fills 2 | Guided, meander, circular and linear gradient fills. | 495 |
| 13 | P5 cutter materials | Material library per material and tool, synced; a test cut. | - |
| 14 | E8 fabrics | Fabric presets (density, underlay, pull compensation, stabiliser), synced. | - |
| 15 | C5 tool library | Tools and feeds per material in `tools/`, synced; tools can be renamed. | - |
| 16 | C6 tool changes | Several tools per job: grouping, change order, M0 pause, G38.2 probe. | - |
| 17 | E9 stitch order and direction | Travel, jumps versus trims, start and end points, path direction. | - |
| 18 | P6 GPGL machines | Silhouette Cameo 4/5, Portrait and Graphtec over GPGL (golden files). | - |
| 19 | E10 formats 1 | Write JEF, EXP, PES/PEC; the licence view. | - |
| 20 | C7 dialects | grblHAL, Mach3, Mach4, LinuxCNC; G2/G3 arcs, also in the virtual GRBL. | - |
| 21 | P7 DXF for ScanNCut | DXF at work-area scale for Brother ScanNCut. | - |
| 22 | E11 formats 2 | Write VP3, XXX, U01. | - |
| 23 | P8 CutcutGo | G-code for CutcutGo-flashed Cricut Maker (original Maker only, not the Maker 3), tested on the virtual GRBL only. | 502 |
| 24 | E12 read embroidery files | An imported DST (and slices 10, 11's formats) becomes paths with a Manual stitch (`0160` criteria 134 to 145). | 432 A |
| 25 | P9 send | HPGL and GPGL sent through the connector (`hpgl-serial`, `gpgl-usb`, protocol 1), against fake devices; CutcutGo through `grbl-serial` (`0159` criteria 92 to 103). | - |
| 26 | C8 machine controls | `0118` controls, Connection group and spindle mode on CNC pages (Start/Resume and Stop came with C6); Zero X Y and Z; re-zero in a tool-change pause (`0161` criteria 95 to 105). | - |
| 27 | C9 material simulation | 2.5D height map with play and scrub; warnings that need no stock (`0161` criteria 106 to 115). | 426 C |
| 28 | C10 3D view | The height map in a 3D view with play (`0161` criteria 116 to 123). | 510 |
| 29 | E13 patterns | Pattern stitches and fill patterns, cross stitch and tartan (`0160` criteria 146 to 157). | 498 C, 509 |
| 30 | E14 lettering | Text from the normal font library sewn as fill, satin or running stitch, routed for few trims; Ink/Stitch fonts in that library (`0160` criteria 158 to 169). | 422 C, 511 |
| 31 | P10 weeding | Weed lines, weeding box, kiss cut versus cut through (`0159` criteria 104 to 113). | 499 A |
| 32 | C11 stock (optional) | A stock block on the CNC page, its depth limit, check and warnings (`0161` criteria 124 to 131). | - |
| 32a | E15 stitch font catalogue | The Ink/Stitch fonts as a catalogue in the library from the fork `curvyo/embroidery-fonts`: each converted to an OTF outline font plus stitch data, previews and licence, only redistributable licences (ADR 0099); Install from the library, sews on embroidery pages, updates by pull request in the fork (`0160` criteria 170 to 182). Needs E14 and the fork (the customer creates it). | 513 C, 512 B |
| 33 | UX polish | Polish of the new components of all three families (UX review, one pass), with the plotter build's open point: the machine remembered per kind across sessions, not only for the session (`0159` `plan.md`, Deviations). | - |
| parked | P11 Maker 3 research | Starts only when the customer's USB captures arrive; exit criteria R1 to R4. | 429 A |
| not scheduled | print-then-cut | Registration marks (R-MFG-CUT-002, Could; ADR 0081). | - |

Why this order (Proposal): the Operations view first (customer); then the operation kinds, one per
family in turn, because they need the customer's meanings and give the most per slice; then the three
libraries together (materials, fabrics, tools), since tool changes need the tool library; then the
formats and dialects together, CutcutGo after the dialects (it runs on the virtual GRBL); then send and
the machine controls together; the simulation and 3D next; patterns, lettering and weeding last before
the optional stock. The Maker 3 research is not ranked: it needs captures.

Fragen for the new operations (asked as one batch, all default A; text in each spec's "Questions for
the customer (2026-11-29)"): 490 PLOT-SCORE-PERF, 491 PLOT-TOOLS-2, 499 PLOT-WEED (`0159`);
492 EMB-LINE-1, 493 EMB-LINE-2, 494 EMB-SATIN-COL, 495 EMB-FILLS, 498 EMB-PATTERNS (`0160`);
496 CNC-POCKET-DRILL, 497 CNC-TABS-VCARVE (`0161`). Next free Frage 503 (500 CNC-DRILL-TOOL answered A, 501 PLOT-MAT-DS and 502 PLOT-CUTCUTGO asked).

Row 32a (E15) added 2026-12-02 after Frage 513 C (product owner): last of the family slices, before the UX polish and the PR, so the fork exists by then; it stores nothing new in the project (no format bump, the architect confirms). Fragen 509 A, 511 A, 512 B and 513 C answered 2026-12-02; next free Frage 508.

Criteria for rows 24 to 32 written 2026-12-01 (product owner; Draft until the architect note and UX notes): Fragen 509 EMB-CROSS-TARTAN and 511 EMB-INKSTITCH-FONT (`0160`) and 510 CNC-3D-SCOPE (`0161`) asked, defaults A; next free Frage 506. Each slice that stores a new shape takes its own `format_version` bump (P9, P10, E13, E14, C11); E12, C8, C9 and C10 store nothing new. C8 needs P9 first (protocol 1).
