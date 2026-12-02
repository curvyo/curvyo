# Plan for the cutting plotter

## Groundwork (ADR 0097 §11 steps G1 to G3, done once for `0159`, `0160` and `0161`)

Invisible commits on `story/machine-families`; no criterion of slice 1 is met by them alone, they
are what M1 to M3 build on. The shared path order (`adrs.md` PL4) is a feature-local decision of
slice 1, not groundwork, and comes with M1.

### Affected crates/modules

- new: `curvyo-cutter-core`, `curvyo-embroidery-core`, `curvyo-cnc-core` (AGPL-3.0-or-later),
  `curvyo-inkstitch-core` (GPL-3.0-or-later, `LICENSE`, `NOTICE.md`, SPDX headers, no
  dependencies yet); workspace `Cargo.toml`, `deny.toml`.
- `curvyo-ui-core`: `extensions.rs` (registry), `history_names.rs`, `step_scope.rs`.
- `curvyo-editor-wasm`: `session/manufacturing/commands.rs` (Add page per family).
- `curvyo-library-core`: new `record_envelope`, `record_merge`, `record_kind`, `connection`.
- `curvyo-laser-core`: `record_envelope` and `library_merge` leave; `machine_profile_file` and
  `material_record_file` sort by `kind` first; `Connection` and `BaudRate` re-exported.

### Tasks

- [x] G1. Four crate skeletons with `#![forbid(unsafe_code)]`, each family with `manifest.rs`
  (`PROCESS_ID` `curvyo.cutter`, `curvyo.embroidery`, `curvyo.cnc`; words "Plotter",
  "Embroidery", "CNC" per the adrs.md files) and a compiled-in `Extension` in `EXTENSIONS`;
  `deny.toml` exceptions; wasm32 build of each (ADR 0097 §2, §7, §10; prepares AC 1).
- [x] G2. Built-in profiles in code per family (Cricut Maker 3 and Generic HPGL cutter; W6 EU7;
  Generic GRBL router) with id, name and page size; Add page of a family process takes its
  default built-in's size, writes no laser copy **(Proposal: the family copy is M1 to M3's)**, and
  commits as "Add plotter page", "Add embroidery page", "Add CNC page" (ADR 0097 §1, §11;
  prepares AC 1, 2).
- [x] G3. Record envelope, merge (taking read outcomes), `kind` dispatch and the `connection`
  value move into `curvyo-library-core`; the laser readers skip another family's record silently
  and an unknown kind as newer; laser goldens byte-identical (ADR 0097 §3, §4; prepares AC 2, 18).
  The family record readers and writers (`profile_file`, format 9) come with M1 to M3.

### Validation

- `git diff --exit-code -- curvyo-laser-core/tests/fixtures` empty after G3; the laser merge tests
  pass unchanged.
- `cargo build --target wasm32-unknown-unknown -p` each new crate; `cargo deny check licenses`.
- Full `CLAUDE.md` §7 gate once at the end.

## Slice 1: MVP (criteria 1 to 18)

### Affected crates/modules

- `curvyo-geometry-core`: new `point_um`, `path_nesting`, `path_order` (PL4); `curvyo-laser-core`
  `job_order` runs on them, `job_nesting` leaves, `PointUm` is re-exported.
- `curvyo-cutter-core`: `numbers`, `profile`, `profile_file` (format 9), `profile_copy`,
  `builtins`, `mat`, `mat_print`, `operation`, `job`, `cut_area`, `write_svg`, `write_hpgl`;
  goldens in `tests/fixtures/`, also compared on wasm32 (`tests/writer_goldens.rs`).
- `curvyo-editor-wasm`: new `session/plotter/` (`commands`, `operations`, `job`, `draw`,
  `export`, `view_json`, `tests`) and `wasm_plotter.rs`; hooks in Add page, the manufacturing
  view, the frame (mat under the page), the draw list (Toolpath view), Export job file, the
  machine library load and the library sync; `active_manufacturing` is the laser's only.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 72 (doc only, the records are opaque); test
  literals renumbered. Goldens `plotter_page_v72.curvyo`, `plotter_page_damaged_v72.curvyo` in
  `curvyo-editor-wasm/tests/fixtures/`.
- `curvyo-ui-core`: history names Set mat, Set grip, Mat grid, Edit default pressure, Edit max
  speed; step scopes.
- `frontend`: the shared output page of ADR 0098 (the panel is deleted), `MatLabels`,
  `AddPageGroup` machine list per family, icons Slice, Spool, Drill, `--mat-*` tokens.

### Tasks

- [x] M1a. path_order in geometry-core, laser moved onto it, laser goldens byte-identical (9).
- [x] M1b. cutter-core numbers, profile, record format 9 with merge, copy, built-ins (2, 8, 18).
- [x] M1c. mats: sizes, grips, field, cut area, sheet, notch, printing (3, 4, 5).
- [x] M1d. Cut and Draw settings with ranges and messages (7, 8).
- [x] M1e. job (flatten 0.0095 mm, order, passes), lengths and time (9, 10, 14, 15).
- [x] M1f. Design Space SVG and HPGL writers, goldens `cutter_mat12_cut_draw.svg`,
  `cutter_mat24_cut.svg`, `cutter_hpgl_square.plt`, `cutter_hpgl_cut_draw.plt` (11, 13 to 16).
- [x] M1g. session: Add page with copy and mats, Pick and Save as profile, defaults, Set mat
  resizing the page from the mat origin, Set grip, Mat grid (1 to 5, 8).
- [x] M1h. session: Cut and Draw assignment, Draw before Cut, Edit settings (7 to 9).
- [x] M1i. session: cut-area check, Toolpath view from the job's moves, Export job file under the
  laser name rule without a history step (6, 10, 11, 13, 16).
- [x] M1j. library load and sync of cutter records by their own merge (18).
- [x] M1k. format 72 with the two goldens (17).
- [x] M1l. frontend panel, mat labels, Add page machine list (1 to 11 visible).

### Revision 2026-11-28 (ADR 0098, `docs/design-drafts/2026-11-machine-families/ux-unify.md`)

- [x] U1. The page is the machine work area (the active mat's cut area, the mat drawn around it, `PAGE_ORIGIN_ON_MAT` maps to the mat for the SVG); writer goldens unchanged.
- [x] U2. The family panel is withdrawn and deleted: the page uses the laser's Operations tab
  (rows, unfolded body, output group with Export), Select-bar kinds, the Fixtures tab (Mat), the
  Machines tab, the page-label Toolpath toggle and the canvas play bar.
- [x] U3. The canvas play bar on the job's time (HPGL) or path length (Design Space, UX C14) with
  the head drawn (`curvyo-cutter-core` `PlayAxis`); Cuts last on by default (C12, the format-39
  `x.<process>.cuts_last` register, Draw in Marking before Cut in Cutting); Add page preselects the
  machine the last plotter page was added with (C3, U20).
- [x] U4. Every Machines-tab edit, add, duplicate, rename and delete is one undo step with the
  library journal (ADR 0098 decision 4; all four families).

### Deviations (Proposal, for the UX review)

- Draw moves in the Toolpath view use the laser's Score stroke (1.5 px ink, dotted) instead of a
  solid ink stroke; no run-ring digits yet.
- The remembered machine per kind (UX C3, U20) is kept for the session only; machine-choice.json
  holds the laser's pick alone (a per-kind shape would change that per-user file's format).

### Customer revision 2026-11-28 (lead-approved; `ux-unify.md` "Customer revision 2026-11-28")

- [x] R1. No mats: the mat drawing, mat fixtures, grips, the mat print, its labels and Set mat
  are deleted (`curvyo-cutter-core` `mat.rs`, `mat_print.rs`; the session's mat lists, labels and
  page extras). The page is a plain rectangle, the machine's work area (criteria 1, 3 to 5 as
  revised; the PO revises their text).
- [x] R2. **Lead decision 2026-11-28 (Proposal):** a cutter record holds named work areas
  (`work_areas`: name, width, height; 1 to 16, the first the default; `curvyo-library-core`
  `work_areas.rs`, shared with embroidery). Cricut Maker 3: "12 x 12 in mat" 292.1 x 292.1 mm and
  "12 x 24 in mat" 292.1 x 596.9 mm; Generic HPGL cutter: one 600 x 1000 mm. Record format 10
  (format 9 still reads, its mats become work areas). Edited in the Machines tab
  (`area_add`, `area.<i>.name|width|height|delete`), one undo step each.
- [x] R3. The page stores its work area as the process register `x.curvyo.cutter.work_area`
  (an index, absent for the first; project format stays 72: the register is new data in the
  existing register map, and formats 72 to 75 are new with this branch). The Document tab's Machine group
  has a Work area pick; a pick resizes the page from its origin corner in one step "Pick work
  area".
- [x] R4. Design Space SVG: the sheet is the work area plus 6.35 mm all round (`write_svg`
  `design_space_sheet`, `page_to_sheet`), so the 12 in mats write 12 x 12 in and 12 x 24 in; the
  writer goldens keep their bytes.
- [x] R6. **Lead decision 2026-11-28 (criterion 22, `0160` 23):** the register
  `x.<process>.work_area` holds the work area by name and size (`{name, width_mm, height_mm}`,
  written on Add page, Pick profile, Pick work area and Update pages), not by index. On read it
  matches the machine's list by name, else by size (1 µm); with neither the page keeps its size,
  no row is chosen and the Machine group shows "Work area no longer in the machine". An absent
  or damaged register reads as the first area (the v69/v70 goldens, which store an index).
  `session/work_area.rs`.
- [x] R5. The page grid of `0090` (`page.<id>.grid_*`) shows on a plotter page, no new grid code.
  Plotter pages have no Fixtures tab; the Machines tab shows on every page.
- Tests changed on purpose: `plotter/tests.rs` criteria 1, 2, 3, 5, 6, 11, 17;
  `tests/plotter_page_format.rs` (the v69 goldens are kept as branch files whose mat fixture is
  now ignored); `frontend/tests/plotter_0159.test.ts`; cutter-core `builtins`, `profile_copy`,
  `profile_file`, `cut_area`, `writer_goldens`.

### Validation

- `cargo nextest run -p curvyo-cutter-core -p curvyo-geometry-core -p curvyo-laser-core`;
  `git diff --exit-code -- curvyo-laser-core/tests/fixtures`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/plotter/)'` and `--test plotter_page_format`.
- `frontend/tests/plotter_0159.test.ts`; the full `CLAUDE.md` §7 gate once at the end.

## Slice 2: Operations view shows the operation's effect (criteria 23 to 30, Frage 437 A)

Shared with `0160` and `0161` slice 2 (`adrs.md` OV1 to OV8, PL12). Invisible core work and the
three families' looks are one slice on `story/machine-families-2`.

### Affected crates/modules

- `curvyo-cutter-core`: `job.rs` public `item_paths` and `order_job` (PL12); `build_job` maps
  and orders, goldens byte-identical.
- `curvyo-render-core`: `ToolpathStroke::Draw` (solid ink 1.5 px, OV8); `push_thick_line` public.
- `curvyo-editor-wasm`: new `session/output/effect_cache.rs` (OV3, OV4) and
  `session/operations/family_members.rs` (OV2, the nearest rule); new `session/plotter/effect.rs`
  (cache, look); `plotter/job.rs` assembles from the cache, Export builds fresh (OV6);
  `operations/family_look.rs` draws the effects (OV5); `output/toolpath.rs` ring labels for
  family pages.

### Tasks

- [x] P2.1 `item_paths` + `order_job` split, goldens byte-identical (24, OV1).
- [x] P2.2 One membership read, the nearest assigned operation (lead decision 2026-11-29; 25, OV2).
- [x] P2.3 Effect cache per (operation, leaf chain), value compare, live slot, move-drag
  translation, regeneration count for tests (28, 30, OV3, OV4).
- [x] P2.4 Operations view look: Cut red 1 device px, Draw ink 1.5 px, casings, list order;
  Not assigned / Output off muted, Show off hidden, nothing clipped (23, 25, 26, 27, 29, OV5).
- [x] P2.5 Toolpath view, play and summary assemble from the committed cache; Export fresh;
  cache equals fresh build on the golden design (24, OV6).
- [x] P2.6 Toolpath view: Draw solid ink, run-ring digits for plotter pages (27).
- [x] P2.7 Budgets (a) 100 ms, (b) 16 ms, (c) 16 ms in thread CPU time, release
  (`tests/family_effect_budgets.rs`, 30, OV7).

### Deviations and measurements

- PL12's `item_paths` returns `ItemPath` (points and whether closed), since a closed path's
  closing move needs it; `order_job` is public too, so the views assemble the job from the cache.
- The Draw line is straight pieces of 1.5 px without round joins (C17): invisible at that width.
- Clone members and placed-page members get their effect lines, but their artwork (the clone,
  the placed page) keeps its own drawing (open point for the lead).
- `render-core` gains `ToolpathStroke::Draw`, `fill_rings` and makes `push_thick_line` public.
- Budgets, release, thread CPU (`tests/family_effect_budgets.rs`, 2026-11-29): (a) 17 to 23 ms,
  (b) 6 to 7 ms, (c) move-drag step 10 to 14 ms, node-drag step 13 ms, frame after an assign 10
  to 15 ms (the press command itself, about 40 ms, is outside OV7's frame).
- Under the Node tool the artwork is never the drawing read as it is, so every frame runs the
  check (no held look); within budget, a performance point only.
- Tests changed on purpose: `plotter/tests.rs` (the job's `JobBuild::Export`).

### Validation

- `cargo nextest run -p curvyo-cutter-core`; `git diff --exit-code -- curvyo-cutter-core/tests/fixtures`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/plotter|family/)'`.
- `cargo nextest run --release -p curvyo-editor-wasm --test family_effect_budgets`.
- The full `CLAUDE.md` §7 gate once at the end.

## Slice 3: tools 1, Score and Perforate, blade offset, overcut (criteria 31 to 44, Frage 490 A)

`adrs.md` S1, S2, S4, PL13 to PL16, PL20; `ux-notes.md` 19. No Tools list (PL17 is slice 4):
no P3 criterion needs it; the Score wheel cell shows only for a stored `wheel`.

### Affected crates/modules

- `curvyo-geometry-core`: new `measured_polyline.rs`, the laser's `Measured` moved (S2); the
  laser re-exports it, `arc_of`/`fraction_of` become free functions in `cut_tabs.rs`.
- `curvyo-cutter-core`: `OpKind` Score and Perforate; new `operation_options.rs`, `perforate.rs`,
  `knife_path.rs`, `job_assemble.rs` (the assembly, `job.rs` passed 500 lines); `RunPath`
  pieces, `MoveKind::Lift`; writers per PL15 and PL16.
- `curvyo-render-core`: `Glyph::Perforate`.
- `curvyo-document-core`: format 76.
- `curvyo-editor-wasm`: `plotter/effect.rs` (input with the dash lengths, Score dots, Perforate
  dashes), `plotter/job.rs`, `plotter/operations.rs`, `plotter/view_json.rs`, `plotter/draw.rs`,
  `operations/family_view.rs` (bar, kinds, sections), `output_page.rs`, `family_look.rs`.
- `frontend`: `operationsView.ts`, `operationRows.ts`, `OperationGlyphs.tsx`, `FamilyBody.tsx`,
  `settingsTrack.ts`.

### Tasks

- [x] P3.1 Measured polyline moved to geometry-core, laser goldens byte-identical (S2).
- [x] P3.2 Kinds, bar order, press, insert before the cutting kinds (31, 37).
- [x] P3.3 Options with ranges, damage and messages (32 to 36, PL14).
- [x] P3.4 Dashes on the job's µm moves (33), knife path (34, 35), lifts (39).
- [x] P3.5 Writers: SVG groups, labels, colours, dash subpaths; HPGL runs per dash; goldens
  `cutter_mat12_score_perforate.svg`, `cutter_hpgl_score_perforate.plt`,
  `cutter_hpgl_blade_offset.plt`; slice 1 goldens unchanged (40 to 42).
- [x] P3.6 Operations view: Score dotted ink, Perforate red dashes with per-dash casing;
  Toolpath view without lifts (38, 39).
- [x] P3.7 Rows: line 3, unfolds per C22, Value fields, Score's Tool strip (36, 19.4).
- [x] P3.8 Format 76, goldens `plotter_page_v76.curvyo` and its damaged variant (43).
- [x] P3.9 Budgets (44) in `tests/family_effect_budgets.rs`, release, thread CPU.

### Deviations and measurements

- A closed Perforate path is entered at its dash nearest the entry node; the dashes stay where
  criterion 33 puts them (`order_paths` is untouched).
- Lengths: Score counts under "draw" in the total line (Proposal).
- M9 (no Add group in the Operations tab): nothing built. M14: Perforate's own colour `#E377C2`.
- Perforate rows read as the laser's Cut kind for the list's sections and reorder rule.
- The session does not refuse the hidden numbers on a Design Space page; the row does not offer
  them (as slice 1).
- Tests changed on purpose: `plotter_page_format.rs` (the v72 goldens are read only, their
  builders removed), every `CURRENT_FORMAT_VERSION, 75` pin to 76.
- Budgets (release, thread CPU, 2026-11-29): (a) 24 ms, (b) 6 ms, (c) move-drag step 13.6 to
  16.6 ms (at the edge of 16 ms: the plotter rebuilds its effect list on a drag, with no moved
  ranges as the CNC page has), (d) 29 ms.

### Validation

- `cargo nextest run -p curvyo-cutter-core -p curvyo-laser-core -p curvyo-geometry-core`;
  `git diff --exit-code -- '*/tests/fixtures'` for the existing goldens.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/plotter|family/)'`.
- `cargo test --release -p curvyo-editor-wasm --test family_effect_budgets p44 -- --nocapture`.

## Slice 4: tools 2, Deboss, Engrave, Wavy, Foil; blades; tool change (criteria 45 to 55, Frage 491 A)

`adrs.md` PL13, PL14, PL16 to PL20; `ux-notes.md` 20.

### Affected crates/modules

- `curvyo-cutter-core`: `OpKind` Wavy, Deboss, `EngraveLine` (`engrave_line`), Foil; new
  `picks.rs` (Blade, Foil Size), `tools.rs` (the Tools ids, `needed_tool`, `missing_tool`, the
  warn text, `kind_offered`), `clamps.rs` (clamp table, loads, changes, `CutterJob::tool_plan`);
  `profile.rs` (`tools`), `profile_file.rs` (record format 11), `profile_copy.rs` (`tools`),
  `builtins.rs`, `write_svg.rs` (labels, colours), `play.rs` (`op_start`); golden
  `cutter_mat12_tools2.svg`.
- `curvyo-render-core`: glyphs Wavy, Deboss, `EngraveLine`, Foil (`plotter_symbol.rs`); new
  `line_looks.rs` (pattern and wave lines); `ToolpathStroke` Wavy, Deboss, `EngraveLine`, Foil.
- `curvyo-document-core`: format 79.
- `curvyo-editor-wasm`: `plotter/operations.rs` (offered kinds, `missing_tool`, the gated page),
  `plotter/job.rs` (missing tools left out), `plotter/view_json.rs` (kinds, strips, line 3,
  warn checks, tool changes), new `plotter/play.rs` (tool line, stops), `plotter/effect.rs`
  (looks), `plotter/draw.rs`, `operations/family_view.rs` (bar from the tools),
  new `operations/family_kinds.rs` (the chip table, `family_look.rs` passed 500 lines),
  `output_page.rs`, `output/play.rs` (`tool_line`, stops), `machines/` (Tools field).
- `frontend`: kinds, glyphs, the strip from the session in `FamilyBody.tsx`, the Tools group in
  `MachineBody.tsx` (`ToggleButton` takes a glyph component), the play bar's tool line.

### Tasks

- [x] P4.1 Kinds, bar order, insertion (Wavy with the cutting kinds) (46, 47).
- [x] P4.2 Blade and Foil Size picks with damage (47, 48, 54).
- [x] P4.3 Tools: built-ins, record format 11, format 9/10 by output format, the page copy (45, 54).
- [x] P4.4 Missing tool: left out of the job, warn check, row line, Output-off look, Export not
  blocked (50).
- [x] P4.5 Design Space SVG labels and colours; slice 1 and 3 goldens unchanged; golden
  `cutter_mat12_tools2.svg` (49, 53).
- [x] P4.6 Clamps, loads, tool changes, play stops and the play bar's line, the total count (51).
- [x] P4.7 Looks in both views: Wavy wave, Deboss 3 px, Engrave dash-dot, Foil ribbon (52).
- [x] P4.8 Machines tab Tools field (45).
- [x] P4.9 Format 79, goldens `plotter_page_v79.curvyo` and its damaged variant (54).
- [x] P4.10 Budgets (55) in `tests/family_effect_budgets.rs`.

### Deviations (Proposal, for the UX and architect review)

- Perforate takes the Fine-point blade in clamp B; a Foil Size change is no tool change (the tip
  is the maker's); the Load line shows before Play and at the start of the axis.
- An HPGL page keeps a Cut's Blade and a Score's tool stored and unused (PL14): a Rotary Cut on
  HPGL runs as a drag-knife Cut, not as a missing tool. Deboss, Engrave, Wavy and Foil are always
  missing there.
- A missing-tool row on HPGL does not unfold (its strips are Design Space's).
- The tool line's play position is matched to a change's start on the axis within 1e-9.
- The Engrave dot is a 1.5 px piece, not a round cap.
- Tests changed on purpose: the bar-order assertions of slice 3 (`tools_tests.rs`), a Design
  Space Cut row now unfolds for its Blade strip (`tests.rs` criterion 8, `output_page.rs`), every
  Cut writes `blade` (`operation_options.rs`), the cutter record test reads format 11, every
  `CURRENT_FORMAT_VERSION, 78` pin to 79; the CNC v78 goldens are read-only formats before.

### Budgets (release, thread CPU, 2026-11-29)

- Criterion 55, 1,000 Deboss items: (a) first frame 14 to 17 ms (100), (b) still frame 4.6 to
  5.6 ms (16), (c) move-drag step 6.8 to 7.8 ms (16); the frame after a Tools switch 8 to 10 ms
  (16), no effect regenerated. Not budgeted, for the lead: the switch's library write and Update
  pages take about 84 ms together, and the Operations tab's view (it builds the plotter job for
  the bar's descriptions and the total) about 45 ms on this page.
- Criterion 55, follow-up (2026-11-29, `perf(curvyo-editor-wasm)`): each family's views now read
  the job held from the effect cache (`session/output/held_job.rs`: reused while every item's
  effect is the same cache entry and the numbers are equal; only Export builds fresh, OV6). The
  Operations tab's view after the Tools switch: 5.0 to 5.2 ms (16, now asserted in `p55`), was
  about 45 ms; the first read after an effect changes still assembles (42 to 46 ms). The switch
  itself (library write 39 ms, Update pages 40 ms) reads no view and is unchanged. Embroidery
  (20 Tatamis, `e33_a`): 0.4 ms. CNC (1,000 Profiles, `c32_a`): a held read 10.5 ms (was about
  840 ms on every read); the first read after a change still writes the G-code and plans its
  time, about 855 ms (finding for the lead).
- Slice 2 and 3 budgets unchanged within noise (30: 13, 4.6, 9.8 ms; 44: 21, 5.9, 7.7, 28 ms).

### Validation

- `cargo nextest run -p curvyo-cutter-core -p curvyo-render-core`; `git diff --exit-code --
  curvyo-cutter-core/tests/fixtures` for the existing goldens.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/plotter|family|machine/)'` and `--test
  plotter_page_format`.
- `cargo test --release -p curvyo-editor-wasm --test family_effect_budgets p55 -- --nocapture`.

## Slice 5: cutter materials and the test cut (criteria 56 to 66, Frage 418 A, Frage 501 A)

Branch `story/machine-families-2`. `adrs.md` L1 to L5 and PL21 to PL25, `ux-notes.md` 21.

### Affected crates/modules

- `curvyo-cutter-core`: new `material` (tools, ranges, the tool of an operation), `material_file`
  (format 6 record, merge), `material_link` (`op_settings.material`, the numbers run), `test_cut`
  (fields, damage, pressures, cell shapes, marks, the job operations of the cells); the job's
  operations carry the linked material's Design Space text for `write_svg`'s label. Goldens
  `tests/fixtures/materials/` (full, damaged, newer), `cutter_mat12_material.svg`,
  `cutter_hpgl_material.plt`, `cutter_hpgl_test_cut.plt`; the earlier goldens unchanged.
- `curvyo-document-core`: the `cells.<key>` register family (`ItemRecord::Cell`); the format 85
  note (`CURRENT_FORMAT_VERSION` stays 86).
- `curvyo-laser-core`: `reorder_family` (L3, with E8).
- `curvyo-editor-wasm`: `session/plotter/materials.rs` (the library in `materials/` and the
  Materials tab's commands), `material_view.rs` (the tab's rows), `material_ops.rs` (link, pick,
  numbers run, row part and line 3), `test_cut.rs` (the tool's press in the Test grid slot, the
  bar's fields, marks, Save as material), the job's links and cells (`job.rs`; a numbers-only
  change restamps the held job, `output/held_job.rs`); the `materials/` sync arms (L2) and the
  library journal kind `CutterMaterial`; `wasm_plotter.rs`; goldens `plotter_page_v86.curvyo`
  and its damaged variant; budgets.
- `curvyo-ui-core`: Materials between Operations and Machines on plotter pages; history names
  and free step scopes "Add test cut", "Edit test cut".
- `frontend`: the plotter Materials tab, the material pick on plotter rows, the Test cut tool in
  the Test grid slot, the Test cut bar with its pick table.

### Tasks

- [x] P5.1 Core: material record with goldens, ranges, tool per operation (56 to 58, 63).
- [x] P5.2 Core: link and the numbers run; Design Space label; test cut fields, cells and marks;
  writer goldens (59 to 62, 64).
- [x] P5.3 Session: cutter material library, Materials tab commands and view per machine (56,
  57, 63), sync arms (63).
- [x] P5.4 Session: material pick on operations, overrides, rows' line 3, export (58 to 60, 64).
- [x] P5.5 Session: Test cut tool, bar fields, marks, Save as material, job (61, 62, 64).
- [x] P5.6 Format goldens v86 with a link and a test cut, damaged variant (65).
- [x] P5.7 Frontend: Materials tab, pick, Test cut tool and bar (56 to 62).
- [x] P5.8 Budgets (66).
- [x] P5.9 Leftovers: the cells in the Cut look, the pick overlay, the test detail in the
  Materials tab, the inline Save target; the still-frame finding (61, 62, 66).

### Deviations and measurements

- **Format number:** P5's keys are described under 85 as reserved; the build writes 86 (E8 was
  built first), so the goldens are `plotter_page_v86.curvyo` and its damaged variant and the
  refusal test is a build of format 84 (numbers fixed at the final PR).
- **Pick kind:** a cutter material holds one set per tool (criterion 57), so a link always
  follows that set (Best); Second best is a mark of the test, not a link (Proposal).
- **Values last seen** (L5): the numbers follow the library live while the material is there;
  the link's name, `modified` and set follow it in the reserved commit of the material refresh
  at every Materials-tab step and at a save, so a file opened without the material runs with the
  latest numbers (criterion 65).
- **L4 guard:** the entries a resumed group held are applied only once the host has loaded both
  `materials/` and `machines/` in this session; before that they stay in the glue.
- **Leftovers built (2026-11-30):** a test cut's cells draw in the Cut look with the Cut chip
  (`PlotterPage::look_kind_of`); the `0146` pick overlay shows the Best and Second best cells of
  a selected test cut (`pick_marks`); the result table, the two picks, the pick line and Save as
  material are the test cut's detail at the head of the Materials tab while it is selected
  (`CutTestDetail`, Proposal: no test row of its own before it is saved), the canvas bar keeps the
  fields; the Save target is the house inline pick (`InlinePickList`), not a native `<select>`.
- **First Cut:** a new test cut takes Speed and Passes of the first Cut's own numbers, not the
  numbers a linked Cut runs with (Proposal).
- **Rows unfold** for the pick only while the machine has a material or the row is linked, so a
  machine without materials keeps the rows of slices 1 to 4 (Proposal, UX C34).
- **Test cut** reuses the Test grid tool (`Tool::TestGrid`) in its slot; the press, Enter and
  the free spot are the session's. The bar shows for a selection of cells of one test cut. Its
  "Material" control is the Save target (New material or Replace <name>), not a stored field
  (Proposal). A page with a running test cut builds its job from scratch (10 cells are 20 small
  paths). New test ids come from the laser's id stock (`next_test_id`).
- **Speed** of a set is checked against the page machine's Max speed in the tab; a linked
  operation runs at the set's speed clamped to it (architect finding 2).
- **Pick on several rows:** the session takes several operations in one step (tested); the
  unfolded row's pick sends only its own, since a body shows for one selected row.
- **Set delete** is one press on the set's trash, not armed (Proposal; undo restores it).
- **Tests changed on purpose:** `output_page.rs` tab test (Materials on plotter pages, criterion
  56); the material store's `move_row` takes the other families' ids (L3).
- Budgets (release, thread CPU, `family_effect_budgets` `p66`, 2026-11-30): (a) the tab with 200
  materials 1.1 to 1.2 ms (50); (b) a test cut of 10 cells 2.0 to 3.2 ms, a field edit 1.2 to
  2.5 ms (30); (c) the job's numbers after a set edit that 1,000 linked Cuts follow 0.8 to 1.9 ms
  over an unchanged read (16): the held job is restamped, not assembled. Finding for the lead: on
  that page of 1,000 operations the set edit's step with the link refresh takes 30 ms (the library step machinery, as
  any Machines or Fabrics tab step), a still frame 20 ms and the Operations view 50 ms before any
  material work.
- **Still-frame finding (2026-11-30):** no regression of criterion 30 (b): isolated, release, its
  page of one Cut with 1,000 items has a still frame of 5.1 ms (budget 16; the 12 to 25 ms seen
  first were measured while a debug build ran beside it). The 20 ms belong to the 66 (c) page, a
  different shape: 1,000 Cut operations of one item each; the frame and the Operations view scale
  with the number of operations (per operation a snapshot read, its options and settings parsed
  in the effect check, the job and the rows), not with slice 5. That page has no frame budget;
  for the lead (Proposal: a budget or a per-operation cache, not in this slice).

### Validation

- `cargo nextest run -p curvyo-cutter-core`; `git status curvyo-cutter-core/tests/fixtures`
  shows only the new goldens.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/plotter|cutter_material|test_cut/)'` and
  `--test plotter_page_format`; budgets in release.

## Slice 6: GPGL machines (criteria 67 to 75, Frage 417 A)

Branch `story/machine-families-2`. `adrs.md` S5 and PL26, `ux-notes.md` 22.

### Affected crates/modules

- `curvyo-cutter-core`: `option_range` split out of `operation_options` (PL26 "split first");
  `profile` (`OutputFormat::Gpgl`, `GpglSettings`, `carriages`), `builtins` (a table; four GPGL
  built-ins), `profile_file` (cutter record 12), `profile_copy` (`carriages`, `gpgl` on GPGL
  copies), `picks` (`Carriage`), `operation_options` (`carriage`), `clamps` (a slot per
  operation: the Maker 3's clamps or the GPGL carriages), `write_hpgl` (`units_of`), new
  `write_gpgl`; goldens `cutter_gpgl_square.gpgl`, `cutter_gpgl_two_carriages.gpgl`,
  `cutter_gpgl_blade_offset.gpgl`, `cutter_graphtec_square.gpgl`; test reader
  `tests/support/gpgl_read.rs`.
- `curvyo-document-core`: format 90 note and bump.
- `curvyo-editor-wasm`: `session/plotter/export.rs` (the GPGL arm and file type), `play.rs` (the
  carriages' load and change line), `view_json.rs` (Carriage strip, line 3 prefix, "Force n ·
  speed n"), `operations.rs` (Carriage edit, two-carriage pages only), `material_ops.rs`,
  `material_view.rs`, `test_cut.rs` (GPGL as HPGL through `sets_numbers`), `machines/` (the
  Carriages strip of an own GPGL machine); goldens `plotter_page_v90.curvyo` and its damaged
  variant; budget.
- `frontend`: the Carriage strip and the force line in a plotter row, the Carriages strip in the
  Machines tab.

### Tasks

- [x] P6.1 Core: profile values, four built-ins, record 12, copy keys (67, 69, 74).
- [x] P6.2 Core: `write_gpgl`, units, goldens and the test reader (70, 71, 73).
- [x] P6.3 Core: carriages in the clamp plan (69).
- [x] P6.4 Session: export, rows, play line, Carriage edit, Machines tab; GPGL as HPGL (68 to 72).
- [x] P6.5 Format 90 goldens with a Cameo 4 page, damaged variant (74).
- [x] P6.6 Frontend: Carriage strip, force line, Carriages strip (69).
- [x] P6.7 Budget (75).

### Sources (fetched 2026-11-30; read as documentation only, nothing copied)

- **Silhouette protocol notes:** `fablabnbg/inkscape-silhouette` `Commands.md` (branch `main`),
  which lists the commands of Graphtec's GP-GL reference marked "(G)" and USB captures of
  Silhouette Studio. Facts taken: ETX (0x03) ends a command; `Mx,y` move, `Dx,y,...` draw (G);
  `Jn` tool select (G); `!l[,n]` speed, l 1 to 10 at "Max speed x l / 10" (G); `FXn[,n]` force,
  "1 to something in thirties", the captures use 1 to 33; `FCp,q,n` cutter offset (G), the
  Cameo 4 capture writes `FC0,1,1` before `FC18,1,1`; `FN0` portrait; `\x,y` lower left and
  `Zx,y` upper right (G); the Cameo 4 Pro capture writes the tool number after `FX15,1`,
  `!10,1`, `FC18,1,1` with `J1`.
- **Step 0.05 mm and the axis order:** the captures' work areas, A4 `Z5910,4070` (295.5 x
  203.5 mm at 20 steps per mm) and the 24 x 24 in mat `Z12162,12162` (608.1 mm), and `TB71`'s
  "(y,x / unit 1/20 mm)": the first coordinate runs along the feed (page Y), the second along
  the carriage (page X). Pinned by `the_feed_coordinate_comes_first` (10 mm right, 40 mm down
  is `M800,200`).
- **Graphtec:** the CE6000 Plus brochure and data sheet (via a web search): GP-GL step 0.1,
  0.05, 0.025 or 0.01 mm, factory 0.1 mm; cutting area 584 mm x 50 m; top speed 900 mm/s.
- **Cut areas:** Silhouette's pages: Cameo 4 and 5 "12 in x 24 in with a cutting mat" (and the
  12 x 12 in mat), Cameo 5 top speed 400 mm/s; Portrait 3 the 8 x 12 in mat.

### Uncertain items (for the lead; Proposal until a machine or Graphtec's own reference confirms)

- The Graphtec force range 1 to 38 and its `!` levels 1 to 10 (the user manual PDF could not be
  read here); the Graphtec's axis order is taken from the Silhouette's (a Graphtec rebadge).
- Cameo 4 and Portrait 3 top speed 300 mm/s (Silhouette Studio's 1 to 30 cm/s); every GPGL
  built-in has 10 speed levels, so `speed_levels` does not differ by machine yet (finding 1 of
  the architect expected it to).
- The file holds only the job's commands: no `ESC EOT` (initialise) or `ESC ENQ` (status) and
  none of Silhouette Studio's queries, `TB50`, `TG` (mat) or `FW` (media); those belong to the
  sender of slice 9. Start `FN0`, `\0,0`, `Z<feed>,<carriage>` of the work area; end `M0,0`.
- `FC0,1,<tool>` is written on every operation (`adrs.md` PL26; FC is a machine setting that
  would carry over to later operations), so with Blade offset 0 the knife runs uncompensated, as
  on HPGL (Proposal; Silhouette Studio writes `FC18` for its own compensation).
- Cameo 5's Tool 1 holds 300 gf and Tool 2 5 kgf (Silhouette's page). **Lead decision
  2026-12-01 (Proposal):** on the Cameo 5 a Cut defaults to Tool 2 (`CutterValues::cut_carriage`,
  from the built-in, not stored: a page copy of the Cameo 5 has it, an own machine copied from it
  defaults to Tool 1). **Lead decision 2026-12-01, second (Proposal):** Perforate follows Cut
  and Draw takes the other carriage, so on the Cameo 5 Perforate is in Tool 2 and Draw in Tool 1
  (pens) and a Cut + Draw page needs no tool change ("Load: pen in Tool 1, blade in Tool 2.");
  Score stays on Tool 2 (`operation_options.rs` `carriage_of`, `clamps.rs`
  `on_the_cameo_5_cut_and_perforate_take_tool_2_and_draw_tool_1`). Other machines are unchanged.
- **For the PO, criterion 69 wording:** "default Tool 1 for Cut and Perforate" becomes "default
  Tool 1 for Cut and Perforate (on the Cameo 5, whose Tool 1 holds only 300 gf, Tool 2 for Cut
  and Perforate and Tool 1 for Draw)".

### Deviations (Proposal)

- `carriage` is written to `op_options` only once picked, so a page that never picks one stores
  what it stored (as format 89 writes only non-defaults); absent reads as the kind's default.
- `carriages` and `gpgl` are written to the page copy on GPGL copies only; the record always
  writes them (record 12).
- The file type is "Silhouette GPGL" at the Silhouette's 0.05 mm step, else "Graphtec GPGL", so
  a copy keeps its machine's word.
- The "Force n · speed n" line shows on every GPGL row, one-carriage pages too.
- `operation_options.rs` was split first (PL26): the option numbers and their ranges moved to
  `option_range.rs`, behaviour unchanged.
- **Tests changed on purpose:** criterion 2's profile list (`plotter/tests.rs`) now has the six
  built-ins (criterion 67 amends it); the cutter record tests write format 12.
- Budget (release, thread CPU, `family_effect_budgets` `p75`, 2026-11-30): the GPGL file of
  1,000 Cut items with Blade offset 0.25 mm and Overcut 1 mm, built and written, 6.3 ms (150).

### Validation

- `cargo nextest run -p curvyo-cutter-core`; `git status curvyo-cutter-core/tests/fixtures` shows
  only the four new GPGL goldens; the SVG and HPGL goldens are byte-identical (criterion 73).
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/gpgl|plotter::|machines::tests/)'` and
  `--test plotter_page_format_v90`; the budget in release with `--profile nightly`.

## Slice 7: DXF for the Brother ScanNCut (criteria 76 to 83)

Implementer, 2026-12-01. Branch `story/machine-families-2`.

### Affected crates/modules

- `curvyo-cutter-core`: `profile` (`OutputFormat::Dxf`; `sets_numbers` now Design Space and DXF,
  new `is_design_space`, `has_materials`, `set_text`), `builtins` (`BROTHER_SCANNCUT_SDX`),
  `tools` (Score not offered on DXF; the Maker's Tools list and picks on Design Space only),
  `material` (`operation_tool`: DXF as the open plotter), `profile_file` (record 13), new
  `write_dxf`; goldens `cutter_scanncut_cut_draw.dxf`, `cutter_scanncut_perforate.dxf`; test
  reader `tests/support/dxf_read.rs`.
- `curvyo-document-core`: format 93 note and bump.
- `curvyo-editor-wasm`: `session/plotter/export.rs` (the DXF arm, `file_type`), `view_json.rs`
  (line 3 "Set on the ScanNCut", no strip, no Material pick), `material_ops.rs` (no material on a
  DXF page), `play.rs` (clamps on Design Space only), `panel_tabs.rs` (no Materials tab on a DXF
  page); goldens `plotter_page_v93.curvyo` and its damaged variant; budget `p83`.

### Tasks

- [x] P7.1 Core: format, built-in, kinds offered, record 13 (76, 77, 82).
- [x] P7.2 Core: `write_dxf`, goldens and the test reader (78, 79, 81).
- [x] P7.3 Session: export, rows, no Materials tab, no material, no clamps line (77, 78, 80).
- [x] P7.4 Format 93 goldens with a ScanNCut page, damaged variant (82).
- [x] P7.5 Budget (83).

### Uncertain items (for the lead)

- **Work areas:** 296 x 296 and 296 x 601 mm are taken from the criterion; Brother's product
  pages refused automated fetches (HTTP 403), so the published cutting areas are not re-checked
  here (Proposal until checked by hand).
- **Route and version:** the customer has no ScanNCut; the file is the R12 form of criterion 78.
  At the demo the customer opens `cutter_scanncut_cut_draw.dxf` in Inkscape (criterion 79).

### Deviations (Proposal)

- Each path is written once (the ScanNCut sets the passes), as the Design Space SVG does; the
  knife numbers are not applied (`for_output(true)`), as on Design Space.
- A closed path is a `POLYLINE` with `70` 1 and without its repeated end point; an open one `70`
  0. The polyline's own point (`10`/`20`/`30`) is 0, as R12 writes it; Z is 0 throughout.
- Group codes are right-aligned in three columns, as AutoCAD writes R12; one `LTYPE`
  `CONTINUOUS`; the layer table's `70` is the layer count.
- Layer names compare case-insensitively when made unique (DXF's rule); a cut name keeps room
  for its `_n`. A kind other than Cut, Perforate and Draw (never offered on DXF, but kept when a
  page switches machine) writes colour 7.
- No clamps or tool line on a DXF page (one holder). A stored material link on a DXF page is
  kept and unused (no pick, no notice).
- The "single-line text" of the golden is "Hi" as open strokes in the core test (the core has no
  font); the session test exports a drawn square.
- **Tests changed on purpose:** the profile lists of criteria 2 and 67 (`plotter/tests.rs`,
  `gpgl_tests.rs`, `builtins.rs`) gain the ScanNCut (criterion 76 amends them); the cutter record
  tests write format 13; the damaged-copy test uses `fcm` as its unknown format, since `dxf` is
  now known.
- Budget (thread CPU, `family_effect_budgets` `p83`): release 14.7 ms (100), debug 49 ms.

### Validation

- `cargo nextest run -p curvyo-cutter-core`; `git status curvyo-cutter-core/tests/fixtures` shows
  only the two new DXF goldens; every earlier golden is byte-identical (criterion 81).
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/plotter::/)'` and `--test
  plotter_page_format_v93`; the budget with `--profile nightly`.

## Slice 8: CutcutGo (criteria 84 to 91, Frage 502 A)

Implementer, 2026-12-01. Branch `story/machine-families-2`. Tested on the virtual GRBL only,
never on a machine.

### Affected crates/modules

- `curvyo-cutter-core`: `profile` (`OutputFormat::CutcutGo`, `writes_pressure`, `has_clamps`),
  new `cutcutgo` (`CutcutgoSettings`), `builtins` (`CRICUT_MAKER_CUTCUTGO`), `clamps`
  (`Clamp::cutcutgo`, `cutcutgo_plan`), `profile_copy` (the `cutcutgo` map), `profile_file`
  (record 14), new `gcode_text` and `write_cutcutgo`; goldens `cutter_cutcutgo_cut_draw.nc`,
  `cutter_cutcutgo_perforate.nc`; `tests/cutcutgo_goldens.rs` with `curvyo-connector-core` as a
  dev-dependency (line check and the pure virtual GRBL).
- `curvyo-connector-io`: `tests/grbl_virtual_cnc.rs` streams both goldens to `Done { Completed }`.
- `curvyo-document-core`: format 95 note and bump.
- `curvyo-editor-wasm`: `plotter/export.rs`, `play.rs` (clamps line), `view_json.rs` (no
  Pressure), `material_view.rs` (no tests in line 2), `test_cut.rs` (no Test cut tool),
  `machines/fields.rs` and `values.rs` (Tool up Z, Tool down Z, Z feed, Left margin; no Default
  pressure); goldens `plotter_page_v95.curvyo` and its damaged variant; budget `p91`.
- `frontend`: a row without Pressure, material sets without Pressure, the Z pair.

### Tasks

- [x] P8.1 Core: format, built-in, settings, clamps, record 14, copy keys (84, 85, 90).
- [x] P8.2 Core: `gcode_text`, `write_cutcutgo`, goldens, line check, virtual GRBL positions
  (86, 87, 89).
- [x] P8.3 Connector: the goldens complete through the connector (87 b).
- [x] P8.4 Session and front end: rows, clamps line, no Test cut tool, Export, Machines tab
  fields (84, 85, 88).
- [x] P8.5 Format 95 goldens with a CutcutGo page, damaged variant (90).
- [x] P8.6 Budgets (91).

### Sources (fetched 2026-12-01; read for facts only, nothing copied)

- `virtualabs/cutcutgo` at `c4d2c5d4` (GitHub API): `cutcutgo.X/src/grbl/grbl/config.h` selects
  `DEFAULTS_GENERIC`; `defaults.h` there: mm reports (`DEFAULT_REPORT_INCHES 0`), X 11.76 and Y
  29.14 steps per mm, max rate 1500 mm/min on X, Y and Z, travel X 330, Y 9999, Z 100 mm, soft
  limits off, laser mode off, homing on with X homing in the positive direction, arc tolerance
  0.002 mm. The documentation (criterion 86's facts) adds `T0`/`T1`, the Z up and down example
  and the 40 mm left margin.

### Uncertain items (for the lead; the source does not settle them)

- **Origin and Y direction:** the source homes X only and names no work origin. Proposal: X is
  the page X plus the Left margin, Y is negative downwards from the work area's top edge
  (`cutcutgo_point`), the work origin at the work area's top-left corner minus the margin.
- **Top speed 25 mm/s** (the max rate of 1500 mm/min), so the default Speed is 25 mm/s and `F`
  1500; a higher Speed would be capped by GRBL. Proposal.
- Whether CutcutGo reads `T0`/`T1` as clamp A/B on the real machine is CutcutGo's; on the
  virtual GRBL a T word passes.

### Deviations (Proposal)

- The file: two comment lines (job and machine name), `G21 G90`, Tool up, then per operation a
  comment, its T word and per piece `G0`, Tool down, the `G1` moves with `F` on the first, Tool
  up; `G0 X0 Y0` and `M30` last. Lines end in LF.
- Ranges: Tool up Z and Tool down Z -50 to 50 mm, Z feed 1 to 1500 mm/min; messages "Z is -50 to
  50 mm.", "Z feed is 1 to 1500 mm/min.", besides the two of UX 24.1.
- The perforate golden runs on an own copy (Z feed 600 mm/min, margin 30 mm) and a 20 mm line:
  at the default 10 mm/min each dash takes two minutes of machine time, which the connector test
  would wait out.
- The virtual GRBL position test sets `$22=1 $20=1`, the travel of the work area plus the margin
  and Z 10 mm, unlocks with `$X` and puts the work origin with `G10 L2 P1` at the box's far X
  corner (GRBL's soft-limit box is negative space).
- `cutcutgo` is written to the page copy on CutcutGo copies only; the record always writes it.
- `session/machines/fields.rs` is 523 lines: one body function per family, the CutcutGo fields
  added to the plotter's; a split would cut one family's body in two (justified, not split).
- **Tests changed on purpose:** the profile lists (`plotter/tests.rs`, `gpgl_tests.rs`,
  `builtins.rs`) gain the CutcutGo Maker; record tests write format 14.
- Budgets (release, thread CPU, `p91`): the file of 1,000 Cut items 8.6 ms (100); the goldens on
  the virtual GRBL 0.16 s against 315 s and 0.39 s against 96 s of machine time.

### Validation

- `cargo nextest run -p curvyo-cutter-core`; `git status curvyo-cutter-core/tests/fixtures` shows
  only the two new `.nc` goldens; every earlier golden is byte-identical (criterion 89).
- `cargo nextest run -p curvyo-connector-io --test grbl_virtual_cnc`; `-p curvyo-editor-wasm
  --test plotter_page_format_v95`; the budgets with `--profile nightly`.

## Slice 9: send (criteria 92 to 103; adrs S6, PL29 to PL33)

### Affected crates/modules

- `curvyo-connector-core`: `message` (`Dialect`, `JobMode`, `SubmitJob.dialect/mode`,
  `ControllerInfo.dialect/mode`, `RejectReason::DialectMismatch/ModeMismatch`), `handshake`
  (protocol 1, close text from the constant), `assembly` (`JobShape`, ETX for GP-GL, commands per
  dialect), `config` (format 2, `hpgl-serial`, `gpgl-usb`, `FlowControl`, `usb_ids`), `machine`
  (`Machine::speaking`, the refusal before assembly), `job_list` (an entry keeps its dialect; a
  laser entry is stored as before); goldens `submit_job*.json`, `welcome*.json`,
  `errors/unsupported_protocol.json` re-cut, `submit_job_gpgl.json`, `welcome_hpgl.json`,
  `job_rejected_dialect_mismatch.json` new.
- `curvyo-connector-io`: `hpgl/controller.rs` and `gpgl/controller.rs` (pure, the third and
  fourth `Controller`), `usb_link.rs` (feature `usb`, `nusb`), `serial_link.rs` (flow control;
  no GRBL reset written to a cutter), `hub` (`SerialSettings.cutter`, `ControllerChoice::Usb`,
  `attach_usb`, "Cutter disconnected"), `supervisor` (the USB thread, or "This connector was
  built without USB support."), `server::choice_of`, `job_send` (`send_shaped`; a file from disk
  takes the controller's dialect and mode); `tests/plotter_send_0159.rs`.
- `curvyo-connector-server`: the `usb` feature on.
- `frontend`: the protocol texts of criterion 94.

### Tasks

- [x] P9.1 Core: protocol 1, dialect and mode, refusal, ETX byte rule, commands, goldens (94, 95).
- [x] P9.2 Core: `connector.toml` format 2 with the two kinds and `flow_control` (93).
- [x] P9.3 IO: HPGL controller, chunks, XON/XOFF, Pause, Stop `;PU;` (97).
- [x] P9.4 IO: GP-GL controller, ESC ENQ polls, not-ready words, Done after ready (98).
- [x] P9.5 IO: `usb_link.rs` with `nusb`, the hub and supervisor wiring, RTS/CTS port setting (93).
- [x] P9.6 IO: goldens end to end at the hub seam: HPGL with XOFF at 256 bytes, GP-GL with three
  not-ready polls, refusal, cutter lost (95, 100); CutcutGo on the virtual GRBL in spindle mode
  (existing `grbl_virtual_cnc`, now `gcode`/`spindle`).
- [x] P9.7 Front end: "older" and "newer than the app" (94).
- [x] P9.8 Session and front end: Send to machine on HPGL, GPGL and CutcutGo pages with the
  page's dialect and mode, Send greyed by connector type, Connection group, footer (92, 95, 96,
  99; ux-notes 25). `session/output/send_shape.rs` (the shape and its cause),
  `session/plotter/export.rs` (`plotter_send_job`), `session/plotter/send_tests.rs`; the app's
  `connector_send_page_job` and `send_tracked_open` carry the page's shape; the frontend tells the
  session the controller's dialect and mode (`set_send_controller`) and passes the job's shape.
- [x] P9.9 `examples/hpgl_fake.rs` on a pseudo-terminal and the pty end-to-end run (100 a):
  `tests/common/hpgl_fake.rs` (the fake, shared with the example), `tests/hpgl_pty_0159.rs`.
- [x] P9.10 Budgets (103): `curvyo-editor-wasm/tests/plotter_send_budget.rs`,
  `curvyo-connector-io/tests/hpgl_stream_budget.rs`.

### Deviations (Proposal)

- **Every sent job carries its page's shape:** laser `gcode`/`laser`, CNC and CutcutGo
  `gcode`/`spindle`, HPGL `hpgl`, GPGL `gpgl`. Before, the app labelled a page's job with the
  connector's own dialect, so the connector's refusal (criterion 95) could not happen. Send job...
  (a file from disk) keeps the connector's dialect.
- **Causes:** the shape cause greys Send on laser, CNC and plotter pages alike with the texts of
  UX 25.3 (cause `format_not_spoken`, its text the connector's kind). On CNC and plotter pages
  only the check, the shape and the address grey Send, as on CNC before; the pairing causes of
  the laser's `0125` table are not applied there (unchanged from slice 8 of `0161`; follow-up).
- **Connection group:** the laser's (address, port, baud, Test connection, Pair) on own HPGL,
  GPGL and CutcutGo rows; the cutter record already stored the connection, so no format change.
  UX 25.1's Flow control strip and the built-in's "Flow control XON/XOFF" line are not built:
  flow control is a `connector.toml` setting (criterion 93, architect PL30, criterion 102).
- **Footer:** the CNC toolbar (Start / Resume, Pause, Stop); HPGL and GPGL count commands
  (bar, counts line, Ready and Completed lines), Stopped reads "Stopped. The cutter finishes what
  it has already received.", and the GP-GL not-ready word ("Cutter not ready: unloaded.") stands
  in the Running line. `cnc_paused_line` answers only on a CNC page.
- **Fake cutter:** XOFF each time 256 bytes arrived since the last XON, XON after a hold of its own
  clock; the pty test asserts byte identity of every `.plt` golden and that XOFF was sent. The
  64-byte bound after XOFF stays a hub-seam assertion (P9.6): over a pty the operating system's
  buffers hold bytes in flight.
- Budgets (thread CPU): Send of 1,000 Cut items of 20 nodes 43 ms in release (150); the
  connector 37.5 ms per MB streamed in a debug build (50).

### Dependency (Proposal)

- `nusb = "=0.2.9"` in `curvyo-connector-io` behind the feature `usb` (on in
  `curvyo-connector-server`): Apache-2.0 OR MIT, pure Rust (no libusb), the USB access ADR 0097 §12
  names. It brings
  `io-kit-sys` and `mach2` on macOS only. `cargo deny check`: advisories, bans, licences and
  sources ok.

### Sources (fetched 2026-12-01; read for facts only, nothing copied)

- `fablabnbg/inkscape-silhouette` `Commands.md` (branch `main`): ESC ENQ (`\x1b\x05`) "Query
  Status", reply `"%d\x03"`, "0 ready, 1 moving, 2 empty tray", answered before initialise;
  ESC EOT initialise; `H` home (G); no abort command.
- The same repository's `silhouette/Graphtec.py` (GPLv2, read only for the ids and words): vendor
  `0x0b4d`; products CC200-20 `0x110a`, CC300-20 `0x111a`, Cameo `0x1121`, Portrait `0x1123`,
  Cameo 2 `0x112b`, Cameo 3 `0x112f`, Portrait 2 `0x1132`, Cameo 4 `0x1137`, 4 Plus `0x1138`,
  4 Pro `0x1139`, Portrait 3 `0x113a`, Portrait 4 `0x113f`, Cameo 5 `0x1140`, 5 Plus `0x1141`,
  Cameo Pro Mk II `0x1146` (the Cameo 5 Alpha's own vendor `0x3844` is left out); status words
  `0` ready, `1` moving, `2` unloaded. The not-ready line reads "Cutter not ready: unloaded.".
- **Stop on GP-GL (Proposal):** ETX ends a command cut off midway, then `M0,0` ETX moves to the
  origin with the tool up, the end every job of our writer has; the sources name no abort.

### Deviations and findings (Proposal)

- **File sends:** a job file sent from disk (`connector_send_job`, Send job) takes the dialect
  and mode the connector reported, so laser and CNC sending work unchanged; a page that knows its
  own dialect uses `send_shaped`.
- **Old guards:** the tester guards "fixtures unchanged since main" and "protocol stays 0"
  (`acceptance_0118`, `0127`, `0133`, `0064`, `trust`, `ctl_setup_0128`) now name the six
  protocol 1 re-cuts and protocol 1; for the tester to confirm.
- **A `Welcome` of protocol 0** still decodes (`dialect` defaults to `gcode`); a `SubmitJob`
  without `dialect` is malformed. A G-code `SubmitJob` without `mode` is `ModeMismatch`.
- **`list.json`** stays format 1: an entry stores `dialect` and `mode` only when they are not
  G-code for a laser.

### Validation

- `cargo nextest run -p curvyo-connector-core -p curvyo-connector-io -p curvyo-connector-server
  -p curvyo-connector-ctl --features curvyo-connector-io/usb`; `cargo deny check`.

## Slice 10: weeding (criteria 104 to 113; adrs S6, PL34 to PL36, Frage 499 A)

### Affected crates/modules

- `curvyo-cutter-core`: `weeding_options` (the six weeding keys, ranges, damage), `cut_depth`
  (Depth and Through pressure), `weeding` (boxes per design, merged where they meet, weed lines
  clipped to Gap), `operation_options` (Cut and Wavy read and write them), `job` (`JobItem.design`,
  `OperationRun::pressure`, `cuts_through`), `job_assemble` (`PathOperation.designs`, weed lines
  then boxes after the parts), `write_hpgl`, `write_gpgl` (the written pressure),
  `write_cutcutgo` (Tool down Z minus 0.5 mm), `write_svg` (" - Cut through"); goldens
  `cutter_hpgl_weeding.plt`, `cutter_gpgl_weeding.gpgl`, `cutter_mat12_weeding.svg`
  (`tests/weeding_goldens.rs`).
- `curvyo-document-core`: format 98.
- `curvyo-editor-wasm`: `session/plotter/job.rs` (design keys from each leaf's top-level node,
  in the held job's params), `effect.rs` (the weeding list in the Operations view),
  `weeding_row.rs` (Depth strip, Direction strip, line 3 words), `held_ops.rs` (`push_drawn`);
  `weeding_tests.rs`; `tests/plotter_page_format_v98.rs` with its two goldens;
  `tests/plotter_weeding_budget.rs`.
- `frontend`: `FamilyBody.tsx` (Depth strip, Through pressure, Weeding group), `settingsTrack.ts`.

### Tasks

- [x] P10.1 Core: weeding and Depth options with ranges, messages and damage (104, 108, 112).
- [x] P10.2 Core: boxes per design, merged; weed lines at Spacing clipped to Gap; pieces under
  2 mm dropped (105, 106).
- [x] P10.3 Core: the job cuts parts, weed lines, boxes with the operation's numbers and knife
  path; Cut through in HPGL, GPGL, `CutcutGo` and Design Space (107, 108).
- [x] P10.4 Core goldens, two exports byte-identical; earlier goldens unchanged (110, 111).
- [x] P10.5 Session: design keys, the Operations view's weeding list, the Toolpath through the job,
  rows and line 3 (104, 107 to 109).
- [x] P10.6 Format 98, goldens `plotter_page_v98` and its damaged variant (112).
- [x] P10.7 Front end: Depth strip, Through pressure, Weeding group (UX 26.1).
- [x] P10.8 Budgets (113): one move-drag step 1.6 ms (16), a Spacing change 8.8 ms (50), release.

### Deviations and findings (Proposal)

- **Criterion 106's test:** a 20 mm square in a 40 mm box at Spacing 10 mm has four lines each way
  (at 5, 15, 25, 35 mm); the two that cross the square run in two pieces, so the pieces are six
  each way, not four. The test asserts four lines and six pieces; the criterion's wording is for
  the product owner.
- **Clipping:** a weed line is clipped exactly against each part's segments grown by Gap (round
  ends) and the inside of its closed paths, even-odd per design, instead of an offset and boolean
  through `i_overlay` (PL34): the same set on a line, no polygon built. So a weed line runs
  through a letter's counter.
- **No per-design cache (PL34):** the budget holds without it; the weeding is computed from the
  held effects on each job build and each Operations view frame.
- **Validation messages** show whole numbers ("Margin is 0 to 50 mm.", UX 26.1); the older
  option numbers keep "0.20 to 50.00 mm".
- **`CutcutGo` line 3** on Cut through reads "Through, 25 mm/s, 1 ×" (no Pressure to name).
- **Unfolding:** every Cut and Wavy row unfolds for its Weeding group, also on DXF and Design Space
  pages (criterion 104 names no exception); the slice 6 and slice 4 tests say so now.
- `view_json.rs` is 507 lines (502 before); the row parts went to `weeding_row.rs`.

### Validation

- `cargo nextest run -p curvyo-cutter-core -p curvyo-editor-wasm`; the budget with
  `--release --profile nightly --test budget -E 'test(/p113/)'`; the full gate.
