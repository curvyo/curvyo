# Plan for CNC output

## Slice 1: MVP (criteria 1 to 20)

### Affected crates/modules

- `curvyo-cnc-core` (CN1): `units` (`ToolDiameter`, `Depth`, `StepDown`, `FeedMmMin`,
  `AccelMmS2`, `Rpm`, `Flutes`), `work` (`page_to_work`, `work_to_page`, CN10), `profile`,
  `profile_file` (record format 9, kind `cnc`), `profile_copy`, `builtins`, `stock`, `tools`,
  `operation`, `profile_toolpath`, `job`, `checks`, `write_grbl`; goldens in `tests/fixtures/`.
- `curvyo-connector-core`: new `virtual_grbl` (`codes`, `settings`, `parse`, `planner`, `status`,
  `system`, the responder); the line check moves from connector-io's `grbl::prepare` into
  `gcode_line` (re-exported unchanged).
- `curvyo-connector-io`: `examples/grbl_virtual.rs`; `SerialSettings::spindle` and
  `GrblController::with_spindle`; `tests/grbl_virtual_cnc.rs`. `curvyo-connector-server`:
  `--spindle`.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 74; `Document::set_process_register` (the
  `x.curvyo.cnc.tools` register of CN2); history labels. Test literals renumbered.
- `curvyo-editor-wasm`: new `session/cnc/` (`commands`, `operations`, `job`, `draw`, `export`,
  `view_json`, `tests`) and `wasm_cnc.rs`; hooks in Add page (the generic family page path is
  gone), the manufacturing view, the frame (stock under the page), the draw list, Export job file,
  the machine library load and the library sync; `curvyo-connector-core` becomes a normal
  dependency (the planner). Goldens `cnc_page_v74.curvyo`, `cnc_page_damaged_v74.curvyo`.
- `curvyo-ui-core`: history names and step scopes of the stock, tools and machine fields.
- `frontend`: the shared output page of ADR 0098 (the panel is deleted), `lib/cncView.ts`, the
  CNC machine list of Add page and the CNC commands with Send in `useWorkbenches`.

### Tasks

- [x] C1. Units, work coordinates, Generic GRBL router, record format 9 with merge, copy (2).
- [x] C2. Stock fixture with ranges and messages; tool list register with ranges (3, 4).
- [x] C3. Profile settings in `op_options` and `op_settings`, passes in whole micrometres (5, 8).
- [x] C4. Profile toolpath: filled region offset by the radius with round joins, open path and too
  narrow reported, holes first then nearest-next, Climb and Conventional in work coordinates
  (6, 7, 9).
- [x] C5. GRBL writer and goldens `cnc_grbl_profile_outside.nc`, `cnc_grbl_profile_inside.nc`,
  `cnc_grbl_two_parts.nc`, byte-identical, line rules (12 to 14).
- [x] C6. Virtual GRBL responder, error and alarm table, settings, status, hold, reset, homing,
  jog, character counting, 15-block planner, `plan_time` (15 to 18).
- [x] C7. `grbl_virtual` example; the two-parts golden through the grbl-serial controller to
  `Done { Completed }` with `--spindle` (13, 15, 19).
- [x] C8. Session: Add page with the copy and the stock, Pick, Save as profile, connector address,
  machine fields, stock, tools (1 to 4).
- [x] C9. Session: Profile outside and inside, settings, checks (outside the stock, outside the
  work area, another tool, too narrow, open path), Toolpath view with band, dots, head and play,
  time from `plan_time`, Export `<project> - <page>.nc`, Send with Export's bytes (4 to 14, 18, 19).
- [x] C10. Library load and sync of CNC records (2); format 74 with the two goldens (20).
- [x] C11. Frontend panel and Add page machine list (1 to 12, 19 visible).

### Revision 2026-11-28 (ADR 0098, `docs/design-drafts/2026-11-machine-families/ux-unify.md`)

- [x] U1. The page is the machine work area (the work area, unchanged); writer goldens unchanged.
- [x] U2. The family panel is withdrawn and deleted: the page uses the laser's Operations tab
  (rows, unfolded body, output group with Export and Send), Select-bar kinds, the Fixtures tab (Stock), the Tools tab, the
  Machines tab, the page-label Toolpath toggle and the canvas play bar on the planner's time with the Z readout.
- [x] U3. The stock label "Plywood · 10 mm" at the stock's origin corner while it is at least
  80 device px wide (UX unify 2.2, U15), the `0102` board label.

### Deviations (Proposal, for the UX and architect review)

- **Connector spindle mode.** The grbl-serial controller refuses every job while GRBL reports
  `$32=0` (Frage 240 B), and a router runs with laser mode off. `curvyo-connector-server
  --serial <port> --spindle` treats `$32=0` as expected; without the flag the laser guard is
  unchanged. The service mode (`connector.toml`) has no such field yet. This changes accepted
  behaviour only behind the new flag; the architect may prefer the `dialect` of ADR 0097 §8.
- The line check lives in `curvyo-connector-io`, not in connector-core as CN4 says; it moved into
  `curvyo-connector-core::gcode_line` so the virtual GRBL and the goldens share it.
- Holes are found by nesting (even-odd) for every item; the item's own fill rule is not read
  (CN11 says its fill rule). Same result for every ordinary drawing.
- The plunge goes from the safe height to the pass depth at the plunge feed (criterion 12 read
  literally); no rapid down to a clearance plane first.
- The Tool pick is a Choice strip of the page's tools, not the material pick look. Tools cannot be
  renamed yet (the name follows the diameter, UX N2).
- The 0118 machine controls footer (Pause, Stop, Home, Jog) is not shown on CNC pages yet. The
  connector address is set on a saved profile (a built-in has none), not the 0064 Connection group.
- The Toolpath view draws the tool band on the first pass only (passes share the drawn path, UX
  N7) and has no arrowheads.
- The virtual GRBL treats `G2`/`G3` as straight moves to their end (the writer writes none), runs
  a hold as an immediate stop with GRBL's deceleration time, and ignores `$C` check mode.
- Planner time: the whole program is planned between spindle changes (infinite look-ahead); the
  virtual GRBL replans its 15 queued blocks as GRBL does; criterion 18's test asserts within 1 %.

### Customer revision 2026-11-28 (lead-approved; `ux-unify.md` "Customer revision 2026-11-28")

- [x] R1. No stock (not a fixture, not an MVP feature): `curvyo-cnc-core` `stock.rs`, the stock
  fixture, its label, its drawing and `edit_cnc_stock` are deleted. Depth stays on the operation;
  a new operation is 10 mm deep (`DEFAULT_DEPTH_MM`, the MVP's number) and a depth goes up to the
  machine's Z travel.
- [x] R2. CN10 without stock: work zero is the page's front-left corner, Z 0 the top of the
  material as the maker sets it at the machine; `page_to_work` takes the page height, and a CNC
  page resizes about that corner. **G-code output changes:** the header drops the "Stock" line and
  reads "Work zero: front left corner of the page, Z 0 on top of the material"; the three GRBL
  goldens are updated for that header only (their moves are unchanged on a 150 mm high page).
- [x] R3. CNC fixtures are the laser's: the Fixtures tab and fixture mechanism of `0102`/`0113`
  run on CNC pages too (`fixtures::holds_fixtures`); a CNC machine record holds no sets, so a CNC
  page has job fixtures only (`SetsHome::NoSets`, no laser profile hint). Superseded by R5.
- [x] R5. **Lead decision 2026-11-28 (criterion 22, sets included):** a CNC record holds the
  laser's named fixture sets. CNC record format 10 adds `fixture_sets` (format 9 still reads,
  without sets; ADR 0097 §4: a family's record version moves on its own); the sets are read and
  written by the laser's code (`curvyo_laser_core::{read_fixture_sets, write_fixture_sets}`, new
  public functions), so `curvyo-cnc-core` depends on `curvyo-laser-core` **(Proposal, architect
  review: a new core-to-core path dependency, no new crate or external dependency)**. The session's
  set mirror (`fixtures/profile_sets.rs`) finds the owning record in the laser or the CNC library
  (`SetsHome::Editable` for a user CNC record, `ReadOnly` for an unknown one, `NoSets` on the
  built-in router); Add page, Pick profile and Save as on a CNC page take and give the sets as on
  a laser page; set edits, undo, redo, a failed write and alignment work on CNC records.
- [x] R6. **Lead decision 2026-11-29 (supersedes R5's dependency):** ADR 0097 decision 2, no
  family crate depends on another. `curvyo_cnc_core::{read_record, write_record,
  merge_cnc_record}` take the set reader and writer as plain function parameters (`ReadSets`,
  `WriteSets`, no trait); `curvyo-editor-wasm` passes the laser's in (`session/cnc/mod.rs`), and
  cnc-core's own tests use a test double. The shared limit `MAX_RECORD_BYTES` (256 KiB) moves to
  `curvyo-library-core` next to the record envelope; laser-core and cnc-core re-export it. The
  `curvyo-cnc-core -> curvyo-laser-core` dependency is gone; record texts are unchanged.
- [x] R4. The CNC kind glyph is the customer's drawing (`CncMachine`,
  `frontend/src/workbenches/CncMachineIcon.tsx`); `Drill` stays the Tools tab's glyph.
- Tests changed on purpose: `cnc/tests.rs` criteria 3 (now the fixtures test), 5, 7/10, 11 and
  the stock label test (deleted); `tests/cnc_page_format.rs` (v71 goldens kept, their stock
  fixture now ignored); `tests/fixtures/cnc_grbl_*.nc`; `frontend/tests/cnc_0161.test.ts`;
  `acceptance_0098_tester.rs` (the CNC glyph name).

### Validation

- `cargo nextest run -p curvyo-cnc-core -p curvyo-connector-core`; `cargo nextest run -p
  curvyo-connector-io -E 'binary(grbl_virtual_cnc)'`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/cnc/)'` and `--test cnc_page_format`.
- `frontend/tests/cnc_0161.test.ts`; the full `CLAUDE.md` §7 gate once at the end.

## Slice 2: Operations view shows the tool band (criteria 24 to 32, Frage 437 A)

Shared mechanics in `0159` `plan.md` slice 2 (OV1 to OV8); this adds CN12 and CN13.

### Affected crates/modules

- `curvyo-cnc-core`: `job.rs` public `job_from_loops` (`OperationLoops`); `build_job` calls
  `profile_loops` per item, then it; G-code goldens byte-identical (CN12).
- `curvyo-render-core`: public `fill_rings` (even-odd, real alpha); `curvyo-cnc-core`: public
  `band_rings`, `BAND_TOLERANCE_MM`.
- `curvyo-editor-wasm`: new `session/cnc/effect.rs` (band cache and look); `cnc/job.rs`
  assembles from the cache, Export builds fresh; `cnc/draw.rs` Toolpath band from the cached
  rings (no wedge gaps at convex corners) and arrowheads.

### Tasks

- [x] C2.0 Probe in release: 1,000 x (`profile_loops` + `stroke_outline`) on the 20-node item
  (CN13).
- [x] C2.1 `job_from_loops` split, goldens byte-identical (26, CN12).
- [x] C2.2 Nearest-assigned-operation membership (lead decision 2026-11-29; 28).
- [x] C2.3 Band cache: compares outlines, Side and tool diameter only (29, 32).
- [x] C2.4 Look: band between the item and its offset by the diameter (lead decision, CN13), in
  `--tool-band`; item outline ink 1 px and centre loop `--cut` 1 px over casings; holes inside
  bands; open path Output-off look; too narrow in the block look (24, 25, 27, 28, 30).
- [x] C2.5 Toolpath view and checks from the committed cache; Export fresh (26).
- [x] C2.6 Toolpath view: arrowhead at each path start; band from the cached rings (31).
- [x] C2.7 Budgets (a) 100 ms, (b) 16 ms, (c) 16 ms, (d) 100 ms, release (32, CN13).

### The band after the probe (CN13)

- C2.0 probe, release, thread CPU, 2026-11-29: 1,000 x (`profile_loops` + `stroke_outline` of
  the loop) took about 590 ms (`profile_loops` 22 to 24 ms), far over CN13's 80 ms. Lead decision
  2026-11-29 (`adrs.md` CN13 note): the band is the region between the item and its offset by the
  diameter (`band_rings`), filled even-odd (`fill_rings`).
- An item's drawn layers are held with its cut per zoom and place; a drawn line skips points
  within a quarter device pixel of its chord; a Profile's side and diameter are read once per
  check.
- Budgets after the lead decision of 2026-11-29 (the held overlay by reference): the frame
  appends the held lists once, straight into the list it submits (`Session::draw_into`); the
  lists are held per Profile, so an edit of one operation draws only its list again; a move drag
  keeps the held list and translates the moved cuts' vertex ranges as it appends them; the band
  rings are thinned at the display tolerance (a quarter device pixel) before the fill, 360 to
  120 vertices per item. Casings stay: each 1 px line keeps its own 3 px casing (UX 17.1).
  Release, thread CPU, `-j1`, two runs: (a) 80 to 84 ms (budget 100), (b) 6.0 to 6.4 ms (16),
  (c) move-drag step 7.7 to 8.3 ms and a Side change of one item 10.8 ms (16), (d) 71 to 75 ms
  (100).
- The Toolpath view's band keeps the per-segment pieces with round join pieces (no wedge gaps),
  not the cached rings.

### Validation

- `cargo nextest run -p curvyo-cnc-core`; `git diff --exit-code -- curvyo-cnc-core/tests/fixtures`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/cnc|family/)'`.
- `cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test family_effect_budgets -j1`.

## Slice 3: pocket and drill (criteria 33 to 47, Fragen 496 A, 500 A)

### Affected crates/modules

- `curvyo-cnc-core`: `operation.rs` (kinds Profile, Pocket, Drill; Side `OnLine`),
  `operation_options.rs` (new: the numbers per kind, ranges, damage), `tools.rs` (Kind Flat or
  Drill, the pick filter), `units.rs` (`StepOverPct`, `Peck`), `profile_toolpath.rs` (On the
  line), `pocket.rs` (new, CN15), `drill.rs` (new, CN16), `job.rs` (per-kind dispatch),
  `checks.rs` (the drill warn text), `write_grbl.rs` (a drill's header line); goldens
  `cnc_grbl_profile_on_line.nc`, `cnc_grbl_pocket.nc`, `cnc_grbl_drill_peck.nc`.
- `curvyo-connector-core`: the virtual GRBL tests add `G82`/`G83` (error 20) and run the new
  goldens to their end (criterion 44); `curvyo-connector-io`'s line check takes them too.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 78; test literals renumbered.
- `curvyo-editor-wasm`: `session/cnc/` (press per kind, edit, rows, body, effect per kind, the
  Toolpath readout "peck n of m"), `family_view.rs`/`output_page.rs` kinds, `family_look.rs` chips;
  goldens `cnc_page_v78.curvyo` and `cnc_page_damaged_v78.curvyo` (v74 frozen as the format before).
- `curvyo-render-core`: glyphs Profile on the line, Pocket, Drill (`family_symbol`).
- `frontend`: kinds, labels and glyphs, the CNC body per kind, the Tools tab add bar per kind,
  `settingsTrack` for Step-over and Peck.

### Tasks

- [x] P3.0 Probe in release: one 100 x 100 mm Pocket, 3.175 mm, 40 % (CN21).
- [x] P3.1 Tool Kind Flat or Drill, the name, the pick filter, a missing kind reads as Flat (35).
- [x] P3.2 Operation kinds and numbers per kind, ranges and damage; Side On the line (34, 36, 37, 41).
- [x] P3.3 On the line: the outlines themselves, open paths too (34).
- [x] P3.4 Pocket rings outside in, the last ring at -r, links, checks (a) to (c), islands (36, 39).
- [x] P3.5 Drill points, pecks as `G0`/`G1`, the warn check (37, 38, 39).
- [x] P3.6 Goldens, line check, virtual GRBL runs, `G82`/`G83` error 20; slice 1 goldens unchanged
  (38, 44, 45).
- [x] P3.7 Session: Select-bar kinds, names per kind, rows, Value fields, Tool pick by kind, the
  one-tool block (33, 35, 40, 41).
- [x] P3.8 Operations view per kind: On the line band, Pocket cleared area and rings, Drill discs
  and crosses; Toolpath readout (42, 43).
- [x] P3.9 Format 78 and the goldens (46).
- [x] P3.10 Budgets (47).

### Probe and budgets (CN21; release, thread CPU, `-j1`)

- P3.0, `pocket_rings` alone: one 100 x 100 mm square, 3.175 mm, 40 %: 39 rings in 0.22 to
  0.57 ms; a 100 mm circle (7,272 ring points) 3.3 ms. Far under the 20 ms condition.
- Criterion 47: (a) one 100 mm Pocket built and drawn 0.6 ms (budget 25); (b) first frame of
  1,000 Drill items 22 ms (100); (c) a frame without an edit 7.1 ms (16); (d) one move-drag step of
  a Drill item 9.2 ms (16), of a Pocket item 0.24 ms (25); (e) a Step-over change on 20 Pockets
  8.4 ms (500). Slice 2's 32 (a) to (d) unchanged within noise (87, 7.0, 9.5 and 11.2, 77 ms).

### Deviations (Proposal, for the UX and architect review)

- **Rings from the item.** Ring k is one offset of the item's own outlines by r + k x Step-over
  (erosions by discs compose), not an offset of ring k - 1 (CN15); pieces are found per level
  and visited depth first, so every piece's rings finish before the next. The last ring at -r is
  an offset of the piece itself, as CN15 says.
- **Ring starts.** Ring 0 starts at its first node as the offsetter gives it, ring k + 1 at its
  node nearest ring k's start; the job enters a Pocket item there (not at the node nearest the
  head), so the cache's rings and links equal the job's whatever the Direction.
- **Drill discs.** Each item's disc is filled once; discs of two items of one Drill that overlap
  darken where they overlap (N22 asks for one union per operation; the held lists are per item).
  **Lead decision 2026-11-29 (Proposal):** accepted, overlapping Drill discs are filled per item
  and may darken where they overlap.
- **Larger than the drill.** An item counts when it is closed and its bounding box is wider than
  the drill plus 0.01 mm both ways.
- **On the line** runs in the Outside direction; a drill's G-code header reads "Tool: Drill 5 mm"
  (no flutes). A new Drill tool is 3 mm (Proposal); a Drill row's line 3 reads "no peck" for Peck 0.
- **Tool pick.** A stored tool the kind does not take reads as the first tool it takes (damage);
  deleting a tool moves each operation to the first remaining tool its kind takes.
- The embroidery v73 and v77 goldens are read-only "format before" goldens too since format 78
  (same fix as the plotter v76 ones).
- The add bar unfolds the new tool and moves focus to its Diameter field (UX 18.5; fixed with
  `0159` slice 4).
- Tests changed on purpose: a stored tool without `kind` no longer counts as damage (criterion
  46); `add_cnc_tool` takes a kind; `ProfileSettings` is `OperationSettings` in `grbl_goldens.rs`;
  the `machine_families_0098.test.ts` CNC bodies carry `kind`; the format literals 77 to 78.

### Validation

- `cargo nextest run -p curvyo-cnc-core -p curvyo-connector-core`; `cargo nextest run -p
  curvyo-connector-io -E 'binary(grbl_virtual_cnc)'`; `git diff --exit-code --
  curvyo-cnc-core/tests/fixtures/cnc_grbl_profile_* curvyo-cnc-core/tests/fixtures/cnc_grbl_two_parts.nc`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/cnc|family/)'` and `--test cnc_page_format`.
- `cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test family_effect_budgets -j1`.

## Views without G-code (perf, before slice 4)

The Operations tab, the output group and play of a CNC page wrote the whole job's G-code and ran
the virtual GRBL's planner over its text on the first read after any change (about 855 ms for
1,000 Profile items, 830,000 moves); a plotter page's first read after an item change took 42 to
46 ms in `nearest_order`.

- `curvyo-geometry-core::path_order`: `nearest_order` searches the starts in a grid of square
  cells from the head's cell outwards; the order is the scan's (a property test against the scan
  of every start), so every laser, plotter, embroidery and CNC golden is unchanged.
- `session/cnc/plan.rs` (new): the time from the job's moves with the virtual GRBL's planner
  (`block`, `durations`), at the written micrometre. Every travel (a rapid in X or Y) and every cut
  between two travels runs from rest to rest; a cut's plan is held by its steps relative to its
  start, so an unchanged or only moved item is not planned again. Only Export and Send write
  G-code (`export.rs`); Export plans no time.
- **Deviation (Proposal):** the view's time runs from rest to rest at each travel, the file's
  planner blends the junctions there: the view's time is never under the file's and within 1 % of
  it (two Profiles of criterion 18's test: 553.37 s against 552.92 s, 0.08 %).
- `write_grbl_mapped` (cnc-core) had no user left; removed in slice 4 (C4.8), `write_grbl` writes
  the same bytes.
- Budgets (release, thread CPU, `family_effect_budgets`): the Operations tab's first read after a
  move of one of 1,000 Profile items 41 ms (budget 50 ms; was about 855 ms), of one of 1,000
  plotter Cut items 8.7 ms (budget 16 ms; was 42 to 46 ms).

## Slice 4: tabs and V-carve (criteria 48 to 60, Frage 497 A)

### Affected crates/modules

- `curvyo-geometry-core`: `carve_axis.rs` (new), `medial_axis.rs` (`Ends`), `medial_axis/corners.rs`
  (new), `outline_tabs.rs` (new, the laser's spans and handle rules with the shortest piece a
  parameter).
- `curvyo-document-core`: `own_tabs.rs` (new: `PathFraction`, `OwnTab<W>`, the `tabs.<key>` codec
  with the family's width reader and writer, `LeafTabs<W>`, outline references); format 81.
- `curvyo-laser-core`: `cut_tabs.rs` and `cut_item_records.rs` on both (1 mm piece, `CutLength`);
  every laser golden byte-identical.
- `curvyo-cnc-core`: `tools.rs` (Ball, V-bit), `units.rs` (`TabCount`, `TabWidth`, `TabHeight`,
  `AngleDeg`, `TipMm`), `operation.rs` (V-carve, `takes_on`), `operation_options.rs` (tabs, Max
  depth), `profile_tabs.rs` (new), `vcarve.rs` (new), `job.rs`, `job_passes.rs` (new: lifted and
  clamped passes), `checks.rs`, `write_grbl.rs` (headers); goldens `cnc_grbl_tabs.nc`,
  `cnc_grbl_vcarve_rect.nc`, `cnc_grbl_vcarve_ring.nc`.
- `curvyo-render-core`: the V-carve glyph.
- `curvyo-editor-wasm`: `session/cnc/` (`effect.rs` cache input and looks, `tabs.rs` (new) own
  tabs from the register and the selected items' tab outlines, `job.rs`, `view_json.rs` rows and
  checks), the Select-bar kind; `session/operations/tab_outlines.rs` (the outline family-neutral:
  `FamilyWidth`, the shortest piece, the laser's path part) and `tabs.rs` (the handle edits on
  either family), `family_view.rs` (Tabs toggle and chip); goldens `cnc_page_v81.curvyo` and its
  damaged variant.
- `frontend`: the V-carve kind and glyph, the CNC body's Tabs block and Max depth, the Tools tab's
  Ball and V-bit with Angle and Tip, the bars of the new numbers.

### Tasks

- [x] C4.0 Probe in release (CN21): carve axis of the rectangle 0.33 ms, ring 0.80 ms, 120°
  hexagon 0.38 ms (every obtuse corner reached), a 200-node letter 2.0 ms (condition 20 ms).
- [x] C4.1 Carve axis into the corners, centre lines unchanged (52).
- [x] C4.2 Tabs and own tabs moved down, the laser on them byte-identical (51, S3).
- [x] C4.3 Ball end mill and V-bit, names, fields, cut width at Z 0, tool picks (48, 54).
- [x] C4.4 Tabs on a Profile: placement, lifts over Width + D below the tab top (49, 50).
- [x] C4.5 V-carve depths, capped contour, passes, uncut middle (52, 53).
- [x] C4.6 GRBL goldens, line check, virtual GRBL; earlier goldens unchanged (57, 58).
- [x] C4.7 Session: kind, rows, Value fields, cache input, looks, checks (52 to 55).
- [x] C4.8 Tab handles on CNC pages: drag, add, delete, width chip, own tabs, back to the
  operation's (session only, see Open), undo names, one tool diameter milled between two lifts
  (51); the handle outline family-neutral.
- [x] C4.9 Format 81 and the goldens (59).
- [x] C4.10 Budgets (60 a to d).
- [x] C4.11 Lead decisions of criterion 51 (2026-11-30): the shortest piece between two tabs is
  twice the tool's diameter (built in C4.8); "back to the operation's tabs" from the Select bar;
  own tabs whose lifts leave a tool path nothing to cut give the warn line "1 path is covered by
  tabs and cuts nothing." (`0139` criterion 10; the count selects the items, Export not blocked).

### Budgets (release, thread CPU, `family_effect_budgets`)

- Criterion 60: (a) the job of 1,000 Profile items with Count 4 41 ms (150); (b) one V-carve
  letter of 200 nodes built and drawn 19.4 ms (25), the job of a 20-letter text 129 ms (300);
  (c) a frame without an edit 0.20 ms (16); (d) one tab handle drag step, the selected
  square among 400 Profile items, 2.4 ms (16); the laser's `0139` 25 (b) 0.47 ms (16). Slices 2 and 3 unchanged within
  noise (32 a 82 ms, 47 b 22 ms).
- Rerun of 60 b on a quiet machine (2026-11-30, `uptime` load 0.06 to 0.14, release, `-j1`, two
  runs): one letter 19.2 and 20.4 ms (25), the 20-letter job 127 and 121 ms (300).

### Deviations (Proposal, for the UX and architect review)

- **Corners split for carving.** A fan of triangles at a corner has no end triangle, so the raw
  axis missed two corners of the 100 x 10 mm rectangle and every corner of the hexagon (CN18
  assumed it reaches every convex corner). In carve mode each convex corner turning by 20° or more
  gets two points 0.05 mm from it on its edges before triangulating; centre lines are unchanged.
- **V-carve passes** run per path: as many as its deepest point needs at the V-bit's step-down.
- **A V-carve without a V-bit** (the page has none) runs nothing and blocks Export with "V-carve 1
  needs a V-bit. Add one in the Tools tab."; its stored tool reads without damage.
- **Ball end mill and V-bit bands** Outside and Inside lie between the tool-centre offsets
  r - w/2 and r + w/2; with tabs the band is the stroke of the cut pieces, round-ended (UX 19.2).
- **G-code header** of a V-bit: "Tool: V-bit 90 deg, 12.7 mm, tip 0 mm" (the degree sign is no
  ASCII).
- **The Tools tab's add bar** order is Flat, Ball, V-bit, Drill.
- **The handles' shortest piece on a mill** (criterion 51, CN19) is twice the tool's diameter
  between two tabs on the outline: each lift is Width + D long on the tool path (criterion 50),
  so this leaves one diameter milled between two lifts, which "at least the tool diameter of
  cutting between them" asks; D on the outline would let two lifts touch and merge.
- **CNC handles read** cnc-core's `outline_spans` over the cached leaf geometry (the inputs the
  cut cache places its lifts from), not the cut cache itself; only Profiles with Output on show
  handles, as on a laser page.
- **"Back to the operation's tabs" on a CNC page** (criterion 51, lead decision): the CNC rows
  have no item part, and the laser's Select bar holds only the Tabs toggle, so the action is a
  28 px `RotateCcw` button "Operation's tabs" right after the Tabs toggle, shown while a selected
  Profile item has own tabs (`OperationsView::tabs_back`); it is the laser pill's Operation's
  segment (`set_selection_tabs_own(op, false)`, one step "Back to the operation's") (Proposal,
  for the UX review).
- **Covered paths on a mill** come from the lifts, not the outline: own tabs that keep their
  gaps on the outline can still leave a tool path nothing to cut once each lift is Width + D long
  (a small item, or one made smaller after its tabs were set); `OperationReport::covered` lists
  one entry per such path.
- Tests changed on purpose: the slice 3 Select-bar test lists V-carve last; `add_cnc_tool` takes
  `ball` and `v_bit`; `first_tool_for` takes a side; `JobOperation` gains `own_tabs`; the
  embroidery v80 goldens are read-only formats before since format 81; the format literals 80
  to 81.

### Validation

- `cargo nextest run -p curvyo-geometry-core -p curvyo-cnc-core -p curvyo-laser-core
  -p curvyo-document-core`; `git diff --exit-code -- '*/tests/fixtures/*'` for every earlier golden.
- `cargo nextest run -p curvyo-connector-core -E 'test(/c44_c57/)'`; `-p curvyo-connector-io -E
  'binary(grbl_virtual_cnc)'`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/slice4_tests/)'` and `--test cnc_page_format`.
- `cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test
  family_effect_budgets -j1`.

## Slice 5: tool library (criteria 61 to 70, Fragen 418 A, 433 A)

Branch `story/machine-families-2`. `adrs.md` CN22 to CN25, `ux-notes.md` 20, the library rules
L1 to L5 of `specs/0159-cutting-plotter/adrs.md`.

### Affected crates/modules

- `curvyo-cnc-core`: `tools.rs` (a tool's `named` and `feeds`, stored on the copies),
  `tool_feeds.rs` (rows, material lookup without case, Default fallback, the warn text),
  `tool_builtins.rs` (four built-ins, `default` reads as Flat 3.175 mm), `tool_file.rs` (record
  format 1 in `tools/`, read, write, merge); goldens `tests/fixtures/tools/`,
  `cnc_grbl_material_feeds.nc`.
- `curvyo-document-core`: `LibraryKind::Tool`, the `tools` map, `MAX_TOOL_TEXT_BYTES` (list
  format stays 2); `CURRENT_FORMAT_VERSION` 87.
- `curvyo-ui-core`: history names and scopes `use_cnc_material`, `save_tool_to_library`; the
  tool arrival notices.
- `curvyo-app`: `tools.rs` (list, write, remove `tools/<id>.json`).
- `curvyo-connector-core`, `curvyo-connector-io`: the MDF golden on the virtual GRBL.
- `curvyo-editor-wasm`: `session/cnc/tool_library.rs` (records, host writes),
  `tool_commands.rs` (the Tools tab's steps, the journal kind `CncTool`, Save to library, the
  page's Material), `tool_page.rs` (the page's tools: built-ins, library live, stored copies, the
  material's rows; the copies' refresh at a tool step and at a save; rows, the Material pick,
  the checks); the `tools` sync arms; `wasm_cnc.rs`; goldens `cnc_page_v87.curvyo` and its
  damaged variant; budgets.
- `frontend`: `cncToolsFile.ts` (host), `CncToolsTab.tsx` (sections, rename, Duplicate, sync,
  Feeds), the Material pick in the Machine group.

### Tasks

- [x] C5.1 Core: tool name and feeds, built-ins, record format 1 with goldens, merge (61 to 63,
  67).
- [x] C5.2 Core: material lookup, warn text, MDF GRBL golden on the virtual GRBL (64, 68).
- [x] C5.3 Library list `tools` map, host commands, browser prefix, sync arms (67).
- [x] C5.4 Session: library, Tools tab steps, Duplicate, rename, Feeds rows, undo in session
  (61 to 63).
- [x] C5.5 Session: page tools (built-ins, live, copies), Material pick, overrides, checks, Save
  to library with the `default` remap, copies refreshed (64 to 66).
- [x] C5.6 Format 87, goldens v87 and damaged (69).
- [x] C5.7 Frontend: Tools tab sections and Feeds, Material pick (61 to 65).
- [x] C5.8 Budgets (70).

### Deviations (Proposal, for the UX and architect review)

- **Order of own tools** by name (criterion 61, the lead's brief), not the UX notes' creation
  order.
- **Record shape:** `tool` holds the stored tool entry (kind, numbers, `name` with `named`,
  `feeds`), the envelope keys beside it; CN22's top-level `named` and `feeds` live inside `tool`
  so the record and the page copy share one writer. Keys are sorted (canonical text).
- **Copies** are never dropped: a copy follows the library while the library has it, a library
  tool an operation uses gains one; a tool deleted from the library stays a copy ("In this
  project"). The refresh is one reserved commit at a Tools-tab step and at a save.
- **`default`**: a page without a copy of it runs the built-in Flat under the id `default` (not
  a pick of its own); Save to library of a stored `default` gives a fresh id and moves its
  operations in the same step.
- **One tool per job** stays: criterion 68's golden is a Profile and a Drill on one tool with an
  MDF row; a tool without the row is covered by the session test (warn, Default feeds).
- **Spindle over the machine's maximum:** a warn check "<tool> runs at N rpm, over the machine's
  M rpm." (not blocking); the record accepts 1 to 100,000 rpm.
- **"V-carve needs a V-bit"** is no longer reachable (the built-in V-bit is always there); the
  check stays for pages whose tools hold none.
- **Built-in rows** show the numbers as plain lines; their Feeds block shows Default only.
- **Tests changed on purpose:** the slice 1 to 4 tests that indexed the page's tool list or
  edited the `default` tool now name the tool (built-ins come first, a built-in is read-only);
  criterion 4's delete now keeps the copy ("Delete tool", UX M14); the v74 to v81 goldens list
  their page tools under "In this project".

### Budgets (release, thread CPU, `family_effect_budgets`, 2026-11-30)

- 70 (a) Tools tab with 200 tools 1.0 ms (50).
- 70 (b) Material pick on 1,000 Profile items, the step and the whole CNC view: 33 ms (50; was
  61 to 74 ms). The pick writes only the page's register, so the drawing read is kept
  (`Session::keeping_read`), and a change of feeds alone takes the new feeds into the held moves
  and plans the time again instead of assembling the job (`HeldJob::job_patched`, CN25 (b)).
- 70 (c) a tool edit that 1,000 linked items follow 62 to 64 ms (100; was 109 to 111 ms) and
  32 (d) the same diameter change 70 to 75 ms (100; was 109 to 118 ms, 77 ms at slice 4): the
  copy refresh ran as a second commit after the step, so the next frame read the whole drawing
  again (about 30 ms); it now runs inside the step and, like the step's marker, keeps the read.
- 32 (c) the Operations tab's first read after a move: 34 to 35 ms (50; was 44 to 53 ms). Of
  830,000 moves only the cuts whose moves changed are planned again: a cut with the same moves
  from the same head as last time keeps its plan without reading its steps (`HeldPlans`); the
  nesting of the 1,000 tool loops tries only loops whose box holds the inner loop's corner
  (`curvyo-geometry-core` `outline_nesting`, about 2 ms); lengths, times per operation and the
  work-area check are read once per run (`RunFacts`); the Tabs toggle reads the selected outlines
  once. The order and the moves are still assembled whole (about 13 ms; Export builds fresh).
- 32 (b) the Operations tab's view again 6.6 ms (16; was 12 to 16 ms); 32 (c) a Side change of one
  item 10 to 11 ms (16; was 13 ms): an operation's numbers write no node, so the read is kept.
- A tool delete whose pages first take their copy, and the undo and redo of a Tools-tab step, keep
  the drawing read too (`Session::history_step`, criterion 70).
- Thin, unchanged by this slice: 32 (a) 83 to 88 ms (100), 60 (b) a V-carve letter 19 to 21 ms
  (25), `0160` 93 a 100 mm Circular centre drag 20 to 22 ms (25).

### Validation

- `cargo nextest run -p curvyo-cnc-core -p curvyo-document-core`; `--test tool_records`,
  `--test slice5_goldens`; `git status curvyo-cnc-core/tests/fixtures` shows only new goldens.
- `cargo nextest run -p curvyo-connector-core -E 'test(/c44_c57_c68/)'`; `-p curvyo-connector-io
  --test grbl_virtual_cnc`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/tool_library_tests|cnc/)'` and
  `--test cnc_page_format`; budgets in release.

## Slice 6: tool changes (criteria 71 to 83, Fragen 425 A, 500 A)

Branch `story/machine-families-2`. `adrs.md` CN26 to CN32, `ux-notes.md` 21.

### GRBL 1.1 facts (`gnea/grbl` v1.1h, read by the architect 2026-11-30, CN28)

- `M0` (`grbl/gcode.c`, `PROGRAM_FLOW_PAUSED`): `protocol_buffer_synchronize()`, then
  `EXEC_FEED_HOLD` and `protocol_execute_realtime()`; the report reads `Hold:0`, `~` resumes and
  the `ok` of the `M0` line comes after the resume. `M0` leaves the spindle as it is.
- Jogging (`doc/markdown/jogging.md`): "A jog command will only be accepted when Grbl is in
  either the 'Idle' or 'Jog' states"; in Hold it answers an error.
- `G38.2` to `G38.5` (`gcode.c`, `motion_control.c` `mc_probe_cycle`): synchronise, alarm 4
  (`ALARM_PROBE_FAIL_INITIAL`) when the probe is already in the state it seeks (G38.2/G38.3
  triggered, G38.4/G38.5 not), the move stops at the change, `[PRB:x,y,z:1]` in machine
  coordinates (`:0` without contact), alarm 5 (`ALARM_PROBE_FAIL_CONTACT`) without contact for
  G38.2 and G38.4 only (`doc/csv/alarm_codes_en_US.csv`).
- `G10 L2 P<n>` sets system n to the axis words; `G10 L20 P<n>` sets it so the current position
  reads the axis words (`WCS = MPos - G92 - TLO - value`); `P0` is the active system.
- `G28`/`G30` move through the optional intermediate point to the stored position;
  `G28.1`/`G30.1` store the current machine position; `G53` moves in machine coordinates for its
  block; `G92` sets the offset so the position reads the axis words, `G92.1` clears it;
  `G43.1 Z` sets the dynamic tool length offset, `G49` clears it. `G4 P` is in seconds.
- Extended ASCII bytes (0x80 to 0xFF) are real-time commands and never enter the line buffer
  (`serial.c`); unknown ones are dropped.

### Affected crates/modules

- `curvyo-connector-core`: `virtual_grbl/parse.rs` (codes in tenths, `L`, the new codes),
  `coords.rs` (offsets, new), `probe.rs` (new), `run.rs` (`M0` hold, the probe's end),
  `status.rs` (WCO and WPos from the offsets), `planner.rs` (`plan_time` with probes, pauses and
  offsets); `message.rs` `Progress.line` doc comment (lines GRBL answered).
- `curvyo-connector-io`: `examples/grbl_virtual.rs --probe-z`; `tests/grbl_virtual_cnc.rs` (the
  new goldens on the virtual GRBL through the connector, two pauses per change).
- `curvyo-cnc-core`: `tool_runs.rs` (run order, tool numbers, notices), `tool_change.rs` (the
  steps of one change, the profile's change fields), `job.rs`/`job_moves.rs` (`CncJob.runs`),
  `write_grbl.rs` (header per tool, the manual change, `%` in comments), `profile.rs`,
  `profile_file.rs` (record format 11), `profile_copy.rs`, `checks.rs` (`other_tools` goes, the
  stick-out line); goldens `cnc_grbl_tool_change.nc`, `cnc_grbl_tool_change_probe.nc`,
  `cnc_grbl_tool_order.nc`.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 88.
- `curvyo-editor-wasm`: `session/cnc` (registers `group_by_tool`, `tool_order`, steps, the job
  in run order, tool numbers on line 3, the output group's tool list and stick-out line, the
  total "+ n tool changes", play stops), the Machines tab's change and probe fields, goldens
  `cnc_page_v88.curvyo` and its damaged variant, budgets.
- `frontend`: the Group by tool switch and the Tool order list, the play bar line, the Probe
  toggle and fields, the CNC footer (Start/Resume, Pause, Stop) and the Paused line.

### Tasks

- [x] C6.1 Virtual GRBL: codes in tenths, offsets (`G10`, `G28`, `G30`, `G53`, `G92`, `G43.1`),
  `G38.2` to `G38.5` with alarms 4 and 5, `M0` hold, extended real-time bytes, `--probe-z` (78).
- [x] C6.2 Core: run order, tool numbers, Tool order resolution (72 to 74).
- [x] C6.3 Core: the change steps and the GRBL words, probe, header, comments (75, 76).
- [x] C6.4 Core: profile fields and record format 11 (82).
- [x] C6.5 Goldens, the one-tool guard, the goldens on the virtual GRBL (80, 81); through the
  connector with two pauses per change (79).
- [x] C6.6 Session: the block goes, registers and steps, job in run order, view (71 to 74, 77).
- [x] C6.7 Format 88, goldens v88 and damaged (82).
- [x] C6.8 Machines tab fields; frontend: switch, order list, play bar, footer (75, 76, 79).
- [x] C6.9 Budgets (83).

### Deviations (Proposal, for the UX and architect review)

- **Commits:** the C6 core (`curvyo-cnc-core`) carries the minimal session changes that let it
  build (the block goes, the header's change values, the runs kept through a feed patch); the
  session, format 88 and the frontend follow in the next commit.
- **Retract steps** are written only when Z changes (the writer's "only the changed axes"): the
  operation before a change already ends at the safe height, so the change starts `M5`,
  `G0 Z30`; after a probed change the spindle start ends at the safe height already.
- **Trace reference:** criterion 80's virtual GRBL runs check the final work position, the
  pauses and the zero after each probe (`virtual_grbl/tests_c6.rs`); no move-by-move trace with
  `tool_change::positions` (CN26), whose plate the preview does not know.
- **Toolpath view:** the probe is not drawn as a dot (criterion 77); the play bar's line and
  the stops are as the plotter's.
- **Connection group:** the CNC machine's body keeps its Connector field (slice 1) as the one
  place a CNC address is entered (UX M17); no port or baud rate for CNC yet.
- **Probe toggle** is the Machines tab's switch (`ToggleButton`, Lucide `ArrowDownToLine`); the
  Plate, Distance and Probe feed fields show while it is on.
- **Footer:** the CNC footer keeps the 0132 job list beside Start / Resume, Pause and Stop; the
  Paused line is read from the text of the job this app sent last (`Session::cnc_paused_line`).
- **Unknown Tool order ids** count as damaged values (the page's notice); an id of a tool the
  page holds but no operation uses is dropped silently.
- **Virtual GRBL:** probe alarms lock as `$X` unlocks (no `ok` for the alarmed line); `M1` is
  read and ignored; Toggle Spindle Stop (0x9E) in a hold stops the spindle until the resume.
- **Tests changed on purpose:** the slice 1 and 3 session tests and the v78 and v81 goldens'
  readers now expect two tools to export (criterion 71) and line 3's tool numbers (criterion
  72); the format assertions of earlier tester files move from 87 to 88 as at every bump.

### Budgets (release, thread CPU, `family_effect_budgets`, 2026-11-30)

- 83 (a) the job of 1,000 Profile items of 20 nodes over five tools, grouped: 33 to 39 ms (150).
- 83 (b) a Group by tool switch 51 ms, a Tool order drag 51 ms (100): the step, the job rebuilt
  from the cached loops in its new order with its time (the Operations tab's view) and the
  frame, with the Toolpath view off as criterion 32 (b) measures.
- 83 (c) a frame without an edit 5.9 ms (16).
- For the architect: a frame with the Toolpath view on draws every move of the job each frame,
  84 to 93 ms for these 1,000 items whether or not anything changed (not a slice 6 cost, and
  no budget names it); the switch plus that frame takes about 118 ms.
- Done 2026-11-30 (lead decision, Proposal): the Toolpath view of plotter, embroidery and CNC
  pages is held per job and view scale (`curvyo-editor-wasm/src/session/output/
  held_toolpath.rs`), each layer with per-move vertex ends, so a still or scrubbed frame copies
  it cut at the head; the pale look is drawn once when play starts. The CNC view draws a
  deeper pass only where it leaves the first pass's XY path (it was drawn exactly over it), 830k
  moves to 81k segments. Release, quiet machine, one test thread: 83 (c) Toolpath frame without
  an edit 11.5 to 14.3 ms (16), a scrub frame 13.9 ms (16), the Group by tool switch with the
  view on 83 ms (100); 32 b 12.1 ms; plotter 30 b 7.4 ms; embroidery 33 a 1.9 ms, a play frame
  0.9 ms. The laser view already served still frames from its cached list (a pan rebuilds it).
  One held layer per job, not per operation: a full rebuild after the switch fits the budget.
- Thin, unchanged: 32 (a) 83 ms (100), 70 (b) 29 ms, 70 (c) 61 ms, 32 (d) 73 ms.

### Validation

- `cargo nextest run -p curvyo-connector-core` (`tests_c6`), `-p curvyo-cnc-core`
  (`slice6_goldens`, the one-tool guard in every golden test), `-p curvyo-connector-io --test
  grbl_virtual_cnc` (criterion 79 end to end).
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/slice6|cnc/)'`, `--test cnc_page_format`;
  budgets in release (`family_effect_budgets`, `c83`).

## Slice 7: dialects (criteria 84 to 94, Frage 425 A)

Branch `story/machine-families-2`. `adrs.md` CN33 to CN39, `ux-notes.md` 22.

### Sources of each dialect's codes (read 2026-12-01)

- **GRBL 1.1** (`gnea/grbl` v1.1h, `doc/csv/error_codes_en_US.csv`, `gcode.c`,
  `motion_control.c`): as slice 6; arc errors 32 (no axis word in the plane), 33 (invalid
  target: the end off the circle by over 0.005 mm and 0.1 % of the radius, or over 0.5 mm; a
  radius-form arc to where it starts), 34 (arc radius), 35 (no offset in the plane), 36 (unused
  words); `mc_arc` chords from `$12` with 12 small-angle steps between exact ones.
- **grblHAL** (`grblHAL/core` `README.md`, build 20261129): G0 to G3, G4, G17, G21, G40, G49,
  G80, G81, G83, G90, G91.1, G94, G98, G99, M3, M5, M6 (manual or ATC, "driver/configuration
  dependent"), M30; no `G64` (only `G61`); `G43` is configuration dependent, so none is written
  (criterion 86). **Uncertain:** the README marks the `Q` word "driver/configuration dependent"
  while it lists `G83`; a build without `Q` would refuse the peck line. `G4 P` in seconds as GRBL.
- **Mach3** (Mach3 mill G-code programming guide, machsupport.com; forum reports for the
  dwell): `G4 P` is seconds by default, milliseconds when "G04 Dwell in ms" is ticked in General
  Config, so the header says "Dwell P in seconds: Mach3's default setting". The arc centre mode
  (IJ incremental or absolute) is also a setting (Configure > State), so the file writes `G91.1`.
  **Uncertain:** the default could not be read from Mach3's own manual (the PDF did not extract).
- **Mach4** (MachMotion "Mach4 G-code and M-code reference"; Mach4 Mill G-code manual 1.0,
  whose PDF did not extract): `G4 P` "in milliseconds with no decimal point; if a decimal point
  is used, then P specifies seconds", so the dwell is written with a point (`G4 P3.0`); `G43 H`,
  `M6` with `T` in or before the block, `G64` constant velocity, `G81`, `G83` with `Q` and `R`,
  `G98`, `G90.1`/`G91.1`. **Uncertain:** the spec's "seconds on Mach4" holds only with the
  point; the glossary of the same page says seconds.
- **LinuxCNC** (G-code reference, linuxcnc.org/docs/html, updated 2026-11-28): `G4 P` seconds;
  `G64 P` blending tolerance; `G43` without `H` takes the loaded tool (`T1 M6 G43`); incremental
  arc centres by default, end radius error over 0.5 mm, or over 0.005 mm and 0.1 %; `G83` pecks
  `Q` from the `R` plane, retracts to `R` and re-enters 0.254 mm above the last depth; under
  `G98` the cycle ends at the Z before it when that is above `R`.

### Affected crates/modules

- `curvyo-cnc-core`: `profile.rs` (`OutputFormat` with five dialects, `can_send`),
  `profile_file.rs` (record format 12), `job_moves.rs` (`Move.arc`, `ArcTo`, `DrillCycle`, arc
  lengths), `job.rs` (`fit_arcs` after the moves, `build_job_flat`), `arc_fit.rs` (new),
  `write_grbl.rs` becomes `gcode/` (`mod.rs`, `text.rs`, `rules.rs`, `manual_change.rs`,
  `m6_change.rs`, `canned.rs`); goldens re-cut, old ones in `tests/fixtures/flattened/`, twelve
  dialect goldens and `cnc_grbl_arcs.nc`; `tests/support/gcode_read.rs` (test reader).
- `curvyo-connector-core`: `virtual_grbl/arc.rs` (new, public `arc_segments`), `parse.rs`
  (`G2`/`G3` in both forms with GRBL's checks), `planner.rs`, `mod.rs`, `settings.rs` (`$12`),
  `system.rs` (`$G`), `codes.rs`.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 92.
- `curvyo-editor-wasm`: `session/cnc/arcs.rs` (new), `draw.rs` and `plan.rs` (the chords),
  `export.rs` (dialect, Send only on GRBL and grblHAL), the Machines tab's Output pick and the
  fields per dialect; goldens `cnc_page_v92.curvyo` and its damaged variant; budgets.

### Tasks

- [x] C7.0 (lead decision 2026-12-01, Proposal, `0159`): on the Cameo 5 Perforate follows Cut
  into Tool 2 and Draw takes Tool 1 (`0159` `plan.md`).
- [x] C7.1 The writer moved to `gcode/` with the GRBL text byte-identical (fit off); then the
  rule table and the dialects (84 to 87).
- [x] C7.2 `arc_fit.rs` test-first; criterion 60 (a)'s job with fitting timed first (88, 94).
- [x] C7.3 The re-cut: old goldens to `flattened/`, the comparison both ways, the permanent
  fit-against-flat check in every one-tool golden test and the dialect goldens (88).
- [x] C7.4 The test reader and the dialect goldens read back (91).
- [x] C7.5 The virtual GRBL's arcs, errors and planner; the arc goldens streamed (89).
- [x] C7.6 Session: chords in the Toolpath view and the planner, export per dialect, Send gate
  (90, 92); Machines tab Output pick and fields per dialect (84, UX 22).
- [x] C7.7 Format 92, record format 12, goldens v92 and damaged (93).
- [x] C7.8 Budgets (94).

### Deviations (Proposal, for the UX and architect review)

- **The rectangle of criterion 88** writes four arcs and five `G1` lines per pass: the loop is
  entered on its last corner (the nearest point to the head), so that corner's first chord stays
  a `G1` before the loop and the corner's rest is the fourth arc. Loop starts are not moved.
  Lead decision 2026-12-01 (Proposal): a closed loop entered partway around a corner keeps that
  first chord as `G1` (5 `G1` + 4 arcs per pass for the 50 x 30 rectangle); the PO rewords the spec.
- **A closed circle's fit** takes its candidate through the first point and the points at a
  third and two thirds (first, middle and last are one point there); a sweep over 180 degrees
  is split on its bisector into two equal arcs.
- **The work-area check** (criterion 10) reads an arc by its end and the north, south, east and
  west points it passes, since an arc bulges past its ends (`checks.rs`).
- **Tab tops** (cuts at constant Z over a tab) may be fitted: only moves that change Z stay lines.
- **`G83` pecks count from `R`** in every controller's reference (LinuxCNC, Mach), so a canned
  hole pecks at -1.5, -3.5, -5.5 and -6 mm where the GRBL moves peck at -2, -4 and -6 mm.
  Criterion 91's comparison checks each hole's plunge point, its final depth and that no peck
  goes deeper than the Peck (finding 1 reads "peck depths"; flagged for the architect).
- **`G91.1` on Mach3 and Mach4** in the preamble (beyond criterion 85's list): both controllers
  make the arc centre mode a setting, and an absolute setting would cut every arc wrong.
- **Mach dwell with a point** (`G4 P3.0`): Mach4 reads a `P` without a point as milliseconds.
- **After an `M6` change** the four dialects rapid to the safe height again after the dwell (the
  controller may have moved Z); before it, the rapid to the safe height writes no line when the
  head is already there (as GRBL's change since slice 6).
- **The cycle's `F`** is always written on the `G83`/`G81` line; the plunge after the cycle then
  keeps it modally.
- **The Toolpath view** draws arcs as GRBL's chords at `$12` 0.002 mm and the planner times them
  at the machine's `$12`; the head moves along the chords.
- **Machines tab:** on a dialect that does not send, the Connector field is absent (the UX's
  Connection group); Change height and the probe fields only on GRBL; values are kept.
- **Numbers without a float formatter:** `number` rounds to the micrometre (half away from zero)
  and writes the digits itself, and the writer holds the last X, Y, Z and F in micrometres; every
  golden stayed byte-identical. The file of 1,000 items (450,000 moves) took 425 ms to write and
  takes 32 ms (criterion 94 (c)); the old GRBL writer took 700 ms for the flattened job.
- **Fits are held** (`ArcFits`, `job_from_loops` takes it; the session keeps one beside its
  plans): a run takes the fit it had in the job before or in an earlier pass when its points are
  the same, so the passes of a loop are fitted once and an edit fits only the runs it changed
  (the fit of 830,000 moves fell from about 120 ms to 10 ms; criterion 32 (c) rebuilds the whole
  job on a move). For the architect: a public parameter of
  `job_from_loops`.
- **The connector's virtual GRBL test clock** (`grbl_virtual_cnc.rs`) runs 0.2 s per 5 ms poll
  (was 0.05 s): GRBL runs an arc as chords of about 0.3 mm on a 6 mm hole, slower on the machine
  clock than the flattened lines, and the two-parts job outran the 20 s wait.
- **Tests changed on purpose:** the GRBL goldens are re-cut once (criterion 88); the slice 1 to
  5 golden tests read the job's arcs as chords (`support/one_tool.rs` `chords`) for their
  geometric checks; the record tests write format 12; the format assertions move to 92.

### Budgets (release, thread CPU, `family_effect_budgets`, 2026-12-01)

- 94 (a) = 60 (a) the job of 1,000 Profile items with Count 4, arcs fitted: 47 to 49 ms (150;
  CN39's 120 ms condition holds).
- 94 (b) arc fitting of one 10,000-node path: 0.3 ms (30). 94 (c) a dialect pick's text of
  1,000 items (450,000 moves): 21 to 24 ms (100).
- **Over or at budget after C7, fixed (perf):** 32 (c) the Operations tab's first read after a
  move was 47 to 58 ms (50), 83 (b) a Group by tool switch with the Toolpath view on 94 to 106 ms
  (100). Timed by phase: the straight job of 830,000 moves 18 to 20 ms before the fit made it
  430,000 (10 to 12 ms), and the work-area check 10 ms (a list per move). Now the cuts are fitted
  as they are made (`arc_fit::Fitter`: each run of cuts is fitted, or takes its held fit, when it
  ends, so the straight job is never held whole), and the check allocates nothing and reads an
  arc's angles only when its whole circle leaves the area. The moved item's runs are fitted again
  (under 1 ms; a translated fit would leave the written micrometre grid the fit is decided on);
  the unmoved items' runs keep their fit; the view writes no G-code. Goldens byte-identical.
- After (release, thread CPU, quiet machine, six runs): 32 (c) 37 to 41 ms (50); 83 (b) a Group
  by tool switch 48 to 60 ms, a Tool order drag 49 to 60 ms, with the Toolpath view on 82 to
  91 ms (100); 32 (a) 80 to 89 ms, 32 (d) 75 to 79 ms, 60 (a) 42 to 43 ms, 70 (b) 24 ms, 70 (c)
  57 to 60 ms, 83 (a) 37 to 47 ms, 94 (c) 25 ms; plotter 30 c 6.9 to 7.7 ms, embroidery 33 a
  frames 0.7 to 0.9 ms.
- Thin, not changed here: the Toolpath view frame without an edit (32 b, 83 c) 11.4 to 13.7 ms
  with single runs at 16 to 19 ms (16), flaky before this change too; `0160` 45 a Manual of
  10,000 nodes rebuilt 27 to 39 ms (16; 11.5 ms in `0160` `plan.md`), failing before this change
  too: slice 7 touched no embroidery path (only the `cnc_fits` field in `family_look.rs`), so an
  earlier regression, for the lead.

### Validation

- `cargo nextest run -p curvyo-cnc-core` (`slice7_goldens`, the fit check in every golden test),
  `-p curvyo-connector-core` (`tests_c7`), `-p curvyo-connector-io --test grbl_virtual_cnc`.
- `cargo nextest run -p curvyo-editor-wasm` (`cnc_page_format_v92`, session tests); budgets in
  release (`family_effect_budgets`, `c60_a`, `c94`).

## Slice 8: machine controls (criteria 95 to 105)

Branch `story/machine-families-3`. `adrs.md` CN40 to CN43, `ux-notes.md` 23.

### Affected crates/modules

- `curvyo-connector-core`: `jog.rs` (`JogAxis::Z`, `JogStep` 0.01 mm), `message.rs` (`SetZero`,
  `ZeroAxes`, `Status.tool_change`), `machine/zero.rs` (new: `SetZero` per state, the hold at a
  tool change), `machine/` (jog and Home from the hold and back to it), `frame_text.rs` (the
  spindle word list), `config.rs` (`spindle` in `grbl-serial`), `gcode_line.rs`
  (`change_height`), golden messages.
- `curvyo-connector-io`: `grbl/tool_hold.rs` (new: the hold at `M0`, the resume line),
  `grbl/zero.rs` (new: `G10 L20`), `grbl/jog.rs` (Z, `$112`, `M5` first), `grbl/stream.rs`,
  the hub's `jobs.log` line of the added line, `server.rs` (config `spindle`), the fake head's Z.
- `curvyo-cnc-core`: `frame.rs` (new: the frame text, rectangle and hull), goldens
  `cnc_frame_rectangle.nc`, `cnc_frame_hull.nc`; `curvyo-geometry-core`: a public convex hull.
- `curvyo-editor-wasm`: the CNC frame view, bytes and head ring; the family Send's pairing
  causes; the footer's control set (`controls`).
- `curvyo-app`: `zero_xy` and `zero_z`; frontend: the CNC footer, jog pad Z column, Zero X Y
  and Zero Z, the CNC step row, the Connection group in the CNC machine body.

### Tasks

- [x] C8.1 Core: `JogAxis::Z`, `JogStep::Hundredth`, `SetZero` per state, the hold flag through
  Jog and Home, `Status.tool_change`; goldens (96, 97, 99, 103).
- [x] C8.2 Config `spindle`, mode-aware frame check, `ModeMismatch` both ways (101, 104).
- [x] C8.3 GRBL: Z jog with `$112` and `M5`, `G10 L20`, the hold at `M0` and its resume line in
  `jobs.log` (96, 97, 99).
- [x] C8.4 End to end on the virtual GRBL: Zero X Y, the hold with a Z jog and Zero Z, the frame
  goldens, the mode refusals; the hold budget (97 to 99, 101, 103, 105).
- [x] C8.5 `curvyo-cnc-core` `frame.rs` and its goldens; budget (98, 105).
- [x] C8.6 Session and app: CNC frame, family Send pairing causes, footer control set, zero
  commands; frontend pad and Connection group (95, 96, 97, 100, 102).

### Deviations (Proposal, for the UX and architect review)

- **The spindle key was not in `connector.toml` yet**: `[controller]` of `grbl-serial` takes
  `spindle = true` (left out when false, so every config golden stays byte-identical); the
  service ORs nothing in, the key is the setting. `curvyo-connector-ctl` has no port flags (it
  applies a whole `connector.toml`), so its "switch" is the key in the applied file; `0169` is
  not built, so its launch form has no switch yet.
- **`SetZero` is an owner's motion** (the `Jog` row of the access table): a member's app has
  no pad. It is refused while jogging ("Jogging.") and answers nothing on success (the work
  position comes with the next report).
- **The hold** (`grbl/tool_hold.rs`): the stream stops at a line that is exactly `M0` (case
  ignored) and reports `ChangeHeld` at the first `Idle` report after every line before it was
  answered with nothing else owed. Zero X Y, Zero Z, Jog and Home are taken then; a Stop resets
  at once (GRBL is Idle). A Stop pressed during a jog of the hold ends the jog first (as on the
  laser); a second Stop stops the job. `Status.tool_change` carries the comment (empty without
  one) through the hold's jog and Home, so the app enables the pad from the status alone.
- **The change height is read backwards** from the `M0` to the motion word in force
  (`gcode_line::change_height`), so a hold costs the lines since the last motion word, not the
  whole job; a `Z` on a `G53` or `G91` line counts none.
- **The added line** is written to `jobs.log` as `Added line: G90 G0 Z30` (and the terminal)
  through an event the job machine ignores (`Event::LineAdded`).
- **0.01 mm jogs at 100 mm/min** (`JogStep::Hundredth`), capped as every step by `$110` to
  `$112`. A Z jog is not clamped by the travel box (X and Y only); GRBL's soft limits refuse one
  beyond `$132`.
- **Readout:** the laser footer had no position readout, only the work offset warning. A CNC
  pad shows "X 10.00 Y 0.00 Z −2.00" (the work position) under its step row, and a CNC page does
  not show "Work offset on the controller" (Zero sets it on purpose).
- **The frame** traces both ends of every cut and where each plunge goes down, with the
  quarter points an arc passes; it starts at the corner nearest the work zero and writes `F` on
  every `G1` (the spindle word list asks for it). It uses the cached job (as the Toolpath view).
- **Send greyed for the pairing** on CNC and plotter pages: the laser's causes (`not_paired`,
  `no_longer_paired`, `key_changed`, `browser`) after the connector's kind; `cnc_send_job` and
  `plotter_send_job` refuse the same way.
- **The output group names its control set** (`controls`: `full` on a laser page, `cnc`, `job`; no shell source names the laser), so a plotter
  page keeps the job-only footer and a CNC page gets the full one.
- **`convex_hull` is public in `curvyo-geometry-core`** (moved out of `stroke_shapes`), as CN40
  says; one implementation for the stroke boxes and the frame.
- **Tests changed on purpose:** slice 7's grblHAL check reads the Connection group instead of
  the Connector field (criterion 100); the slice 1 send test and the plotter send tests tell the
  session they are paired; the output view contract fixtures gain `"controls": "full"`;
  `grbl_virtual_cnc.rs` takes its pty helpers from `tests/common/virtual_pty.rs`.

### Budgets (thread CPU)

- 105 (a) the frame text of 1,000 Profile items (Count 4): measured in release by
  `family_effect_budgets` `c60_a` (20 ms each shape): rectangle 3.2 ms, hull 12.2 ms
  (2026-12-01).
- 105 (b) the hold: 34 µs per held line (1 ms), debug build, `grbl_hold_budget_0161`.
- Gate 2026-12-01: fmt, clippy, nextest (20,382 passed), doc, wasm build, tsc, npm test (1,955), oxlint green.

### Validation

- `cargo nextest run -p curvyo-connector-core` (`machine_controls_0161`, frame and change height
  units), `-p curvyo-connector-io` (`grbl_controls_0161` on the pty, `grbl_hold_budget_0161`),
  `-p curvyo-cnc-core` (`c98` frame goldens), `-p curvyo-editor-wasm` (`slice8_tests`),
  `-p curvyo-app` (`c97`); `frontend/tests/machine_controls_0161.test.ts`.

## Slice 9: material simulation (criteria 106 to 115)

Branch `story/machine-families-3`. `adrs.md` CN44 to CN46, `ux-notes.md` 24.

### Affected crates/modules

- `curvyo-cnc-core`: `height_map/` (new, pure): `grid.rs` (cells, tiles, `CellZ`, `Volume`),
  `shape.rs` (`ToolShape`), `sweep.rs` (one move stamped), `job.rs` (segments, tools, play
  position), `build.rs` (the build in steps, warnings), `checkpoints.rs`, `play.rs` (Play and
  scrub); `gcode/mod.rs` `move_lines` (the line of each move, for the warnings); golden
  `height_map_tool_kinds.txt`.
- `curvyo-editor-wasm`: `session/cnc/material.rs` (new: the toggle, the build stepped per
  frame, the map at the play position, the readouts, the warnings), the map drawn under the
  Toolpath view from held tile lists; the play view's `material` fields; the checks.
- Frontend: the CNC play bar (two lines, 520 px, Material toggle, the reserved 3D slot,
  "Removed"), the build step in the frame loop, the warning's line button, the tokens.

### Tasks

- [x] C9.1 Core: grid, tool shapes, sweep per kind against the exact surface, the volumes of
  108, the scrub equality of 109 (also with the copies capped), the warnings of 110 on
  hand-made segments and none on built jobs of every kind (criterion 68's among them), each
  move's G-code line, golden (107 to 110, 113).
- [x] C9.2 Session: Material per page, the build ticked off the frame path, the map at the
  play time from the Toolpath view's chords (one builder), "Removed", the depth readout, the
  warnings with their line and marker, a press moving the slider (106, 109 to 112, 114).
- [x] C9.3 The map drawn under the toolpath, the bands left out while Material is on (106).
- [x] C9.4 Frontend: the play bar's two lines, Material and the reserved 3D slot, "Removed",
  the busy look, the warning's line button and the markers, the depth tokens.
- [x] C9.5 Budgets (115).

### Deviations (Proposal, for the UX and architect review)

- **`CellZ`, not `Depth`:** `units.rs` already has `Depth` (an operation's depth, 0.1 to
  1,000 mm); the cell's Z newtype over `f32` is `CellZ`.
- **`ToolShape::Vee` carries the radius** besides the half angle and tip, since its profile
  ends at the tool's radius.
- **Warnings read cells half a cell inside the tool's reach:** an arc fitted within its
  tolerance (a centre 0.01 mm off between passes) otherwise leaves a sliver at the groove's
  edge that reads as a 3 mm deep cut on the third pass.
- **One warning per move and kind;** at most 1,000 of each kind are kept (markers); the
  output group lists the first of each kind (a job with hundreds of rapids would flood it).
- **The build counts cell visits, not time:** core has no clock; a tick is 800,000 cell
  visits (`TICK_VISITS`, about 4 ms in release, worst tick 5.8 ms of CN45's 8 ms; 1.2 million
  gave 6.2 ms average and 7.8 to 8.3 ms worst on the 1,000-item page). The ticks are the
  laser's pending-job ticks (`job_pending`, `advance_job`, `useJobTicks`): the host needs no
  second loop.
- **The map builds with Material off too,** so the warnings are listed on any CNC page (a
  warning's line turns Material on, N49). Proposal.
- **The play position is the tool marker's** (`head_fraction`, by time within a move, along
  its chords by length), and the map's chords are the Toolpath view's (`arcs.rs`, `$12` 0.002
  mm), the same the planner times.
- **The depth readout** is the live readout chip at the pointer (`live_readout`), "0.00 mm"
  over uncut material, none during a press.
- **Markers are DOM buttons over the canvas** (as the ring labels), `tabIndex -1`, the check
  text as tooltip and name; a press does what the check's line does (`cnc_show_move`).
- **The 3D slot** is an empty 28 px span until C10.
- **The map is drawn from held tile lists of the Toolpath view (lead decision 2026-12-01),
  not CN46's R32F atlas:** each tile's cut cells as row runs of one ramp step, in page mm,
  redrawn only when the tile changes. C10's 3D view needs the atlas; it comes then.

### Budgets (release, thread CPU, `family_effect_budgets` `c115`, 2026-12-01)

- Criterion 68's golden on 300 x 300 mm: map 1.8 ms (300), Play frame 0.01 ms (8), scrub
  0.8 ms (50).
- 1,000 Profile items of 20 nodes, depth 3 mm: map 192 ms (1,500), Play frame of 1/600 of the
  job 0.9 ms (8), scrub 3.0 ms (50).
- In the session (`c115_b`, the page of criterion 32 a): the map in 97 ticks, 604 ms in all;
  the worst tick 7.1 ms (8); a frame with the map 6.4 ms, a Play frame 5.6 ms (16); the first
  frame with the map 49 ms (all tiles drawn once, not budgeted).
- Not of this slice: `c32_a`'s first Operations view frame measured 116 to 125 ms against
  100 ms on this machine; nothing of slice 9 runs on that path. Found and fixed with slice 10
  (below): 81 to 85 ms.

- Gate 2026-12-02: fmt, clippy, nextest, doc, wasm build, tsc, npm test (1,957), oxlint green
  (the 0158 timed test `s04` timed out once under a parallel run and passed alone).

### Validation

- `cargo nextest run -p curvyo-cnc-core` (`height_map_0161`, the sweep and grid units),
  `-p curvyo-editor-wasm` (`slice9_tests`, `map_tiles`); `frontend/tests/material_0161.test.ts`;
  release `cargo test -p curvyo-editor-wasm --test budget c115`.

## Slice 10: 3D view (criteria 116 to 123, Frage 510 open, default A)

Branch `story/machine-families-3`. `adrs.md` CN47, `ux-notes.md` 25.

### Affected crates/modules

- `curvyo-cnc-core`: `height_map/levels.rs` (new, pure): the level per tile (one quad when its
  vertices' cells lie within 0.01 mm, else a stride), the 2-million-triangle bound, the changed
  tiles, the vertex-to-cell and atlas index math the shader mirrors.
- `curvyo-ui-core`: `orbit_view.rs` (new, pure): orbit, zoom toward the pointer's hit on Z = 0,
  pan, reset, the perspective and view matrices in `f64` handed over as `f32`, projection.
- `curvyo-editor-wasm`: `session/cnc/view3d.rs` (toggle, cameras, the frame handed to the GPU:
  changed tiles, instances by stride, lines once per job, the tool), `session/cnc/tool_mesh.rs`
  (the `ToolShape` revolved), `gpu_mesh3d.rs` and `gpu_mesh3d_shader.rs` (a second set of
  pipelines on the existing device, the R32F atlas as a 2D array texture), `Gpu::draw_3d`, the
  render switch in `wasm_render.rs`, the wasm calls; a tool press (`set_tool`) and Material off
  leave 3D; the markers projected by the camera.
- Frontend: the 3D toggle (`Rotate3d`) in the play bar's C9 slot, `ThreeDView.tsx` (the input
  layer with Reset view), `PageFrames` in 3D (the active page's label at the top-left, the play
  bar stuck to the bottom, no ring labels).

### Tasks

- [x] C10.0 `c32_a` regression (lead brief): measured 122 to 126 ms at HEAD and 110 to 129 ms
  at `b55d0645^` (before C8): older than slices 8 and 9. Cause: `933d9757` (`0160` criterion
  145) stopped the active layer reading the whole document, so the first frame after opening
  the page paid that read (43 ms of the frame, timed with a non-LTO probe build). Fix (own perf
  commit): opening a page reads the document once (`activate_page`, held until it changes);
  81 to 85 ms. No output changes (goldens untouched); `page_activation_budget` green.
- [x] C10.1 Core: levels per tile, the bound, changed tiles and their neighbours, vertex-to-cell
  and atlas texel math (119, 121).
- [x] C10.2 Core: the orbit camera, its limits, zoom toward a point, pan, reset (117, 121).
- [x] C10.3 Session: the 3D toggle with Material and the Toolpath view, leaving it by a tool or
  Material off, the camera's drag, wheel, keys and Reset view, the frame (atlas once, then the
  changed tiles), the tool at the play position, the markers in 3D (116 to 118, 122).
- [x] C10.4 GPU: the surface displaced from the atlas per tile and stride, the lines with dashed
  rapids and a depth pull, the lit tool; the shader validated for GLSL ES 3.00 on the host (119).
- [x] C10.5 Frontend: the toggle, the 3D input layer, Reset view, the page label and play bar in
  3D (116, 117).
- [x] C10.6 Budgets (123).

### Deviations (Proposal, for the UX and architect review)

- **The calmest tiles coarsen first** (CN47 says the busiest): over the bound, tiles of the
  finest stride go to the next one in order of their height spread, so the detail lost is the
  least; strides of neighbouring busy tiles differ by one step at most.
- **A tile's flatness reads the cells its vertices read**, including the next tile's first
  column and row, so a one-quad tile meets its neighbours exactly.
- **The atlas is 2,048 cells wide, as tall as the tiles need and at least two layers**, so WebGL
  makes it an array texture; a grid of over 1,024 tiles takes a second layer (CN46's 2,048 ×
  2,048 holds 1,024 tiles; a long work area can have more).
- **Normals come from the cells up to four cells away** (the stride, at most 4), dashes of the
  rapids are measured at the target's depth, the tool is drawn three diameters tall.
- **The rulers stay** in 3D (UX 25.1 replaces them): hiding them resizes the canvas, and the
  2D view must return exactly as it was. The page label sits at the view's top-left.
- **The orbit pivots about the camera's target**, which starts at the work area's centre
  (criterion 117, CN47) and moves with a pan or a zoom toward the pointer, as in 3D tools;
  Reset view returns it to the centre.
- **Mesh3d::new is about 100 lines** (pipelines, layouts and buffers of one view; the vertex
  layouts, bind layout and index buffers are split out), over the ~60-line guideline.
- **No busy look on the 3D toggle:** entering 3D chooses the levels in one frame (29 to 37 ms on
  the 1,000-item page), far below UX 25.3's 150 ms.
- **The look is not checked here** (no browser in this run): criterion 121's screenshot at the
  demo (Pocket, Profile and V-carve on one page) is open.

### Budgets (release, thread CPU, `family_effect_budgets` `c115_b`, 2026-12-02)

- The page of criterion 32 (a) with its map: entering 3D (levels and the atlas's tiles) 29 to
  37 ms (300), an orbit frame 3.0 ms, a zoom frame 2.8 ms, a Play frame 3.4 ms (16 each).
- `c115`'s worst build tick measured once 9.7 ms against 8 ms, then 6.5 to 7.4 ms (slice 9's
  budget, not changed here).

- Gate 2026-12-02: fmt, clippy, nextest (20,415), doc, wasm build, tsc, npm test, oxlint green.
  The whole release `budget` binary run once single-threaded: 10 budgets fail the same way
  before this slice (`0029` c36d, `0101` c29b, `frame_phase_cost`, `generators_cpu_time`,
  `image_copy_budget`, `into_slot_budget`, `plotter_send_budget` p103); `0101` c29a flakes at
  11 to 15 ms in both binaries.

### Validation

- `cargo nextest run -p curvyo-cnc-core` (`levels`), `-p curvyo-ui-core` (`orbit_view`),
  `-p curvyo-editor-wasm` (`slice10_tests`, `tool_mesh`, `gpu_mesh3d_shader`);
  `frontend/tests/material_0161.test.ts`; release `cargo test -p curvyo-editor-wasm --test
  budget c115_b c32_a`.

## Slice 11: stock (criteria 124 to 131)

Branch `story/machine-families-3`. `adrs.md` CN48, `ux-notes.md` 26.

### Affected crates/modules

- `curvyo-cnc-core`: `stock.rs` (new, pure: `Stock`, its defaults, ranges, field edit, read with
  damage, write, label, the tool-inside-the-stock test); `checks.rs` (`outside_stock`,
  `into_bed_mm` and their texts); `height_map/grid.rs` (`Grid::with_stock`: material only on the
  stock's cells, every other cell starting at its bottom; the removed volume down to the bottom;
  no depth readout off the stock), `checkpoints.rs` (a restored tile goes back to its start, not
  to the top), `build.rs` (`WarningKind::CutIntoBed`), `job.rs` (`MapSegment::operation`).
- `curvyo-document-core`: format 100 (doc comment only; the register is opaque).
- `curvyo-ui-core`: the step names "Stock" and "Edit stock".
- `curvyo-editor-wasm`: `session/cnc/stock.rs` (new: the switch, the fields, the values kept while
  off, the board corners, label and snap points), `CncPage::stock` and `depth_limit_mm`, the
  checks in `job.rs` and `view_json.rs`, the map's grid and build key in `material.rs`, the board
  in the page's layer (`fixtures/draw.rs`, the `0102` board look), the label
  (`fixtures/labels.rs`), the snap points (`fixtures/snap.rs`); `wasm_cnc.rs`.
- Frontend: the Stock block in the Machine group (`MachinesTab.tsx`), the stock label
  (`FixtureLabels.tsx`).

### Tasks

- [x] C11.1 Core: the stock, its ranges and messages, read and write with damage, the label
  (124, 125, 130).
- [x] C11.2 Core: the Depth limit and its block text, the cut outside the stock (126, 127).
- [x] C11.3 Core: the map from the stock, the removed volume to its bottom, Rapid into material
  on the stock only, Cut into the bed once per operation (128).
- [x] C11.4 Session: the switch and fields with their steps and messages, the kept values, the
  Depth limit of a typed Depth and its bar, the checks and Export/Send blocked, the map rebuilt
  on a stock change (124, 126 to 128).
- [x] C11.5 The board under the items in the page's layer, its label, its snap points, not a
  fixture (125).
- [x] C11.6 Format 100, goldens `cnc_page_v100.curvyo` and its damaged variant, the G-code
  guard over every earlier CNC golden with the stock on (129, 130).
- [x] C11.7 Frontend: the Stock switch and fields, the label.
- [x] C11.8 Budgets (131).

### Deviations (Proposal, for the UX and architect review)

- **Format 100, not 99:** 99 was taken by `0160` L6 (the stitch font kind) on this branch.
- **Cut into the bed follows CN48 (lead decision 2026-12-02, UX polish; supersedes the first
  reading of criterion 128):** a cutting move warns only when it goes more than 0.01 mm below the
  stock's bottom minus Into the bed, the first of each operation; a through-cut within Into the bed
  does not warn. The allowance is part of the map's grid, so changing it builds the map again. The
  product owner rewords criterion 128 to match.
- **Off the stock the map starts at its bottom:** the 3D view then shows the stock's sides and the
  ground; the 2D map draws its uncut ground over the stock only and leaves every cell off it
  plain, also one a tool cut below the bottom.
- **A damaged stock reads as the whole default stock** (criterion 130 "read as the defaults").
- **The stock's corners and centre snap as fixture points** (N54), while the Fixtures snapping
  switch is on.
- **The look and the label are not checked here** (no browser in this run).

### Validation

- `cargo nextest run -p curvyo-cnc-core stock c126 c128`, `-p curvyo-editor-wasm --lib
  stock_tests`, `--test all cnc_page_format_v100` (`CURVYO_WRITE_FIXTURES=1` for the goldens);
  release `cargo test -p curvyo-editor-wasm --release --test budget c131`.

## Slice 12: V-carve depth limit (criteria 132 to 135; ADR CN49, CN50)

### Tasks

- [x] **132** `CuttingLength` (0.1 to 100 mm), `Tool.cutting_length` (V-bits only; new V-bit and the
  built-in 12.7 mm; a stored V-bit without it reads its Diameter), the Tools tab field after
  Diameter and the built-in's plain line; tool record format 2 for V-bit records only (CN50):
  `tool_file.rs` writes 1 or 2, refuses the key in format 1, `newer.json` is now format 3.
- [x] **133** `OperationSettings::depth_limit`: the field range of Max depth is the bit's cutting
  length (or the Z travel with Go deeper); the default is the smaller of 3 mm and the length; a
  stored value above it is kept and `deeper_than_bit_text` warns (never a read clamp).
- [x] **134** `go_deeper` on the V-carve options (always written, off by default), the toggle under
  Max depth, the warn text.
- [x] **135** Guard: every cnc-core, editor-wasm and document-core test passes; the only golden that
  moved is `tests/fixtures/tools/v_bit.json` (now format 2 with the key); `c48_c52` expected the
  Z travel (60.0) as the limit and now 12.7.
- [x] CN49 splits, done 2026-12-09 before slice 13 as their own refactor commit with every golden
  byte-identical: the Pocket's options in `pocket_options.rs`, the V-carve's depth limit in
  `vcarve_options.rs`, the tests of `tools.rs` in `tools_tests.rs` (`tools.rs` 463 lines).
- [x] 2026-12-09, reconciled with the range model (`specs/hhhm-cnc-materials`): the tool record is
  now format 3 (flutes, flute form, centre cutting) and still writes `cutting_length_mm` on V-bits;
  a format 1 V-bit still reads its Diameter (`tests/tool_records.rs`). Line 3 of a V-carve gains
  ", deeper than the bit" while the switch lets it pass the cutting length (UX 27.2, N55). Slice
  12 shipped in commit f840d7529 and takes no number of its own (CN56): `go_deeper` rides 109.

### Validation

`cargo nextest run --workspace -E 'package(curvyo-cnc-core) or package(curvyo-editor-wasm) or
package(curvyo-document-core)'`, `npm test`, `tsc`. Not run: `build:wasm`, a browser look at the
toggle and the field.

## Slices 13 and 14: Clearing and Pocket offset (criteria 136 to 150; ADR CN49, CN51 to CN56, CN59)

Branch `story/cnc-pocket-clearing`, 2026-12-09. Slice 15 (criteria 151 to 158) is not built: the
customer wants it after the demo of slice 14 (Frage 521 A).

### Affected crates/modules

- `curvyo-cnc-core`: `clearing/` (new, pure, wasm32): `mod.rs` (Clearing, Pattern, ClearPlan,
  the offset area, the dispatch), `cleared_map.rs` (the bit raster of CN52),
  `adaptive.rs` and `adaptive_walk.rs` (the entry helix, the walk, the walls' contours),
  `plunge.rs` and `plunge_finish.rs` (the grid and the finish); `pocket_options.rs` (the new
  keys), `job_clearing.rs` (the moves of an Adaptive or Plunge item), `job.rs`, `job_moves.rs`
  (report: gone, holes, finish engagement), `checks.rs` (`gone_text`, `plunge_line`), `units.rs`
  (EngagementPct, SpacingPct, LeaveMm, PocketOffset). New edge: `libm` (workspace dependency,
  already in the lock file).
- `curvyo-document-core`: format 109 (doc comment only).
- `curvyo-editor-wasm`: `session/cnc/effect.rs` (cache key with the clearing, Offset, Leave;
  plunge points as rings, the offset outline), `view_json.rs` (fields, line 3, "levels", the gone
  check, the Plunge line), `output/` (`notes`).
- Frontend: the Pocket's fields in `FamilyBody.tsx`, the signed bar in `SettingsNumberFields.tsx`,
  the tracks in `settingsTrack.ts`, the notes in `OutputGroup.tsx`.

### Tasks

- [x] **147, 148** Offset: `pocket_area` offsets the region before the tool (round joins, 0.01 mm);
  Offset 0 skips it (every earlier golden byte-identical); Gone with the warn check.
- [x] **136, 145** Clearing pick and the keys of CN56, always written with their defaults; a
  missing key reads its default, a damaged one its default with a notice.
- [x] **138, 139, 140** Plunge: grid anchored at the region's centre, holes as `G1 Z` at the
  plunge feed with a retract (no canned cycle), Staggered, Leave; the finish keeps the Rings'
  ring pieces that meet uncut material on the `ClearedMap`; its largest engagement is reported.
- [x] **137** Adaptive: helix entry at the widest point, the engagement-limited walk over the
  `ClearedMap`, links at depth only through cleared material inside the region, then the walls'
  contours (the Rings' first rings).
- [x] **141** Operations view: the band, plunge points as rings of the tool; the Toolpath view,
  height map and 3D view from the same moves.
- [x] **142** Goldens `cnc_grbl_adaptive.nc`, `cnc_grbl_plunge.nc` (50 x 50 mm with an island,
  6 mm flat, 12 mm deep, step-down 6 mm), read back by the test-only reader; Generic writes the
  Adaptive without `G2`/`G3`, its chords within 0.01 mm of the arcs.
- [x] **143** (hhhm amendment): a Plunge on a flat end mill without a centre cut keeps the
  existing warn line of `centre_cut_line` and its holes are written (never a refusal).
- [x] **149, 150** The offset outline in the operation's colour; `offset_mm` under 109.
- [x] **146** Budgets in `tests/cnc_clearing_budget.rs` (release, thread CPU).
- [x] N59 "3 levels" on a Pocket's count line and line 3.
- [x] Format 109, goldens `cnc_page_v109.curvyo` and `cnc_page_damaged_v109.curvyo`.

### Reconciliation (2026-12-08 changes after the spec)

- **Range model:** the clearings take the numbers the page resolves (`operation_numbers`: Typed,
  Tool, Material, Default) through the job's tool; nothing reads a material row of a tool kind.
- **Centre cutting:** criterion 143's "no check is made" is closed by the hhhm amendment: the
  existing `centre_cut_line` already warns on every Pocket of a flat end mill without a centre
  cut, so a Plunge on one is warned and still written (customer rule "permit over refuse").
- **Dialects:** the new moves are plain `Move`s through the one writer: no dialect code; the
  plunges never become a canned cycle (`job.drills` stays `None` for a Pocket).
- **Format:** one bump, 109, for slices 13 and 14 (`go_deeper` of slice 12 shipped under 108); no
  record format changes (the keys live in the project's `op_options`); the CNC record stays 14,
  the tool record 3.

### Deviations (Proposal, for the UX and architect review)

- **Leave:** one key, default 0 for every Pocket (criterion 138's 0.3 mm for Plunge would need
  a second default of the same key). On Rings and Adaptive it stays on walls and floor (the last
  level at Depth - Leave); on Plunge it keeps the holes off the walls and the finish takes it.
- **Pecks:** a Plunge hole goes to the Depth in one plunge. CN55's pecks apply only to a tool with
  a Cutting length, and no tool a Pocket takes (flat, ball) has one in these slices.
- **Grid:** spread evenly over the region's box, at most Spacing apart, so the outer holes reach
  the walls (anchored at the centre as CN55 says); with a grid fixed at Spacing the strip left at
  the walls raised the finish's engagement to 100 %.
- **Adaptive walk:** when no direction within the turn limit (±δ/r) cuts within the engagement,
  the walk takes a wider turn (up to ±90°) instead of stopping; a restart that only the other
  milling direction reaches cuts that way round; material no walk reaches is plunged over. Near
  the walls the engagement is counted cell by cell with half a cell of padding, elsewhere on 128
  samples of the tool's leading edge. The band's outer half cell is left to the walls' contours.
- **Engagement test:** measured on the test's own raster (0.02 mm cells, the swept area on 0.01
  mm), not the height map (finding 4's alternative): steps of the walk's δ, the helix and the
  plunges cut without being measured (they are no sideways cut).
- **Readout:** the Toolpath readout does not name the phase ("Pocket 1, plunge"); not built.
- **Signed bar:** a `signed` flag on the track (only the Pocket's Offset), not a prop of the
  field.
- **Cache key:** a Rings Pocket's cut ignores the direction and the other clearings' fields
  (CN20), so editing them keeps the cached rings.
- **Determinism (CN52):** the clearings' lengths (`clearing::dist`, the capsule) and the helix
  use `libm`; no golden moved. `frontend/tests/cncWasm.test.ts` checks that the wasm build writes
  the bytes of the native `cnc_page_v109_pockets.nc`. `Vec2::length` and geometry-core's flatten
  still use std `hypot` (technical debt).

### Budgets (release, thread CPU, 2026-12-09)

- Adaptive 100 x 100 mm, 6 mm, 15 %: first 770 to 1 009 ms (over 800 ms); after the rework
  (the nearest uncut cell found per row from the words around the point instead of every set
  bit, a capsule's numbers computed once per cut instead of per row, a start's discs counted in
  distance order until one meets no material) 478, 497, 492, 479 and 489 ms over five runs (62 % of the budget), the same toolpath (no golden moved). The cell is
  D / 100 (0.06 mm). The budget test prints the walk's steps, restarts and trials and a curved
  case (a 100 mm circle with a 30 mm island). In wasm one Engagement edit of the 100 mm pocket
  rebuilds it in about 1.2 s of CPU (`frontend/tests/cncWasm.test.ts`, printed).
- Plunge with its finish: about 150 ms against 400 ms; a new Spacing rebuilds all in the same time
  (no per-item cache of the area and rings), under the 200 ms.
- Criterion 137's test: Adaptive's area within 0.01 mm of Rings', peak engagement 0.165 (target
  0.15 + 0.05); Adaptive cuts 3,562 mm and rapids 518 mm, Rings 888 and 140 mm (reported: the
  path is longer than Rings', not shorter as the criterion hoped).

### Validation

- `cargo nextest run --workspace -E 'package(curvyo-cnc-core) or package(curvyo-editor-wasm)'`;
  release `cargo test -p curvyo-cnc-core --release --test all slice13` (the Adaptive golden,
  criterion 137 and the Generic check take 10 s or more in debug and are in the nightly list;
  the Plunge golden stays in the gate); release `cargo test -p curvyo-editor-wasm --release
  --test budget cnc_clearing_budget`; `frontend/tests/acceptance_0161_slice13.test.ts`.


## Slice 15: Pocket passes with several tools (criteria 151 to 158; ADR CN56 to CN59; UX 30)

Branch `story/machine-maintenance-heads-notices` (shared with zxzg, qg91 and bjx3), 2026-12-11.
Frage 521 A (customer: the Edge radius is the ball's own radius), Frage 522 default A ("levels").

### Affected crates/modules

- `curvyo-cnc-core`: `pocket_passes.rs` (new: `PassKind`, `PocketPass`, a Pocket's pass list,
  its stored entries, the pass edits), `pocket_units.rs` (new: a multi-pass Pocket expanded into
  job units per pass, the corner reserve of CN58, the Edge contour), `tool_runs.rs` (the CN57
  grouping with order constraints), `operation_options.rs` (the passes, pass 1's name and kind,
  pass 1's typed step-down), `operation_passes.rs` (levels of a unit), `job.rs` and
  `job_pocket.rs` (levels from a unit's top), `checks.rs` (the edge texts).
- `curvyo-document-core`: format 110 (doc comment only; the number qg91 took on this branch).
- `curvyo-editor-wasm`: `session/cnc/job.rs` (the units per pass and item, pass names for the
  readout), `effect.rs` (each item's cut holds the loops of every unit), `pocket_passes.rs`
  (new: the pass commands), `view_json.rs` / `pass_view.rs` (new: the pass rows, line 3, the
  checks, the output line).
- Frontend: `PocketPasses.tsx` (new: the pass list), `FamilyBody.tsx` (hands the Pocket's rows
  to it), the API types.

### Tasks (build order; tests first)

- [x] **151, 156** Model: `PocketPass` (name, tool, kind, depth, the Pocket options, typed
  step-down, feed, plunge); pass 1 is the operation's own numbers (plus `pass_name`,
  `pass_kind`), passes 2 to n are `passes` (always written, `[]` on a one-pass Pocket; an `edge`
  entry without `depth_mm`). Tests: a one-pass Pocket's options read and write as before plus
  the three keys; an entry round-trips; a damaged entry reads its defaults and counts; a stray
  `depth_mm` on an edge entry is ignored; a missing `passes` reads `[]`.
- [x] **151** Edits: Add pass (copies the last, names Rough, Floor, Edge, Pass 4), Delete pass,
  Move pass (by index), Rename pass (1 to 40 characters), Edit pass (a field of pass k, the
  ranges of the Pocket's fields; Depth up to the operation's). Tests per edit.
- [x] **153, 158** Units: a multi-pass Pocket expands to one unit per pass; an Edge pass with a
  ball end mill is one contour per level on the area offset by -r_b from floor + R to the floor;
  every earlier Clear pass deeper than floor + R splits into an upper unit (down to floor + R)
  and a lower unit on the area offset by a further -r_b; an Edge pass without a ball end mill
  is skipped with "Pocket 1, Edge: needs a ball end mill.". Tests: levels and offsets of the
  units; the exact profile of criterion 153's example (quarter round R 3 within 0.05 mm, floor
  flat within 0.02 mm, an 8 mm ball gives R 4).
- [x] **152** Order: without Group by tool each item's passes in list order before the next
  item; with it the CN57 ready-run grouping. Tests: the two examples of criterion 152; a
  single-pass job keeps `run_order`.
- [x] **155** Golden `cnc_grbl_pocket_rounded.nc` (criterion 153's example), read back by the
  test-only reader; every earlier golden unchanged.
- [x] **156** Format 110 extended: `cnc_page_v110.curvyo` and `cnc_page_damaged_v110.curvyo`
  (a three-pass Pocket; a damaged entry), a v109 file reads one pass.
- [x] **154** Wasm: units in the job (tool changes as slice 6), the readout names the pass
  ("Pocket 1, Edge"), the output line "Pocket 1: 3 passes, 2 tools", line 3 "3 passes, 2
  tools, 10 mm deep", the warn checks (needs a ball end mill; N65 a Clear pass after an Edge
  pass reaching into its round), each item's cut caches every unit's loops, the band of all.
- [x] **151, 153, 158** Frontend: + Pass, the pass list (rows, fold, rename, armed trash,
  Alt+Up / Alt+Down), the fields per kind, the read-only edge radius line, ball end mills only
  in an Edge pass's tool pick.
- [x] **157** Budgets in `curvyo-editor-wasm/tests/budget.rs` (release, thread CPU): the Edge
  path of a 100 x 100 mm pocket within 300 ms, a three-pass build within 1.5 s.

### Deviations (Proposal, for the UX and architect review)

- **Pass 1's name and kind** are stored on the Pocket as `pass_name` and `pass_kind` (always
  written, as every Pocket key, CN56), so pass 1 can be renamed and an Edge radius pass can move
  to the top; pass 1's typed Step-down is `step_down_mm` in `op_settings`, written only when typed
  (as the feeds), so a one-pass file is unchanged but for the three keys.
- **Pass 1's Depth is the operation's Depth**: its pass row has no Depth field; a pass moved to
  the top runs at the operation's Depth.
- **Edge radius pass** rounds the wall at Offset 0: its stored Offset, Clearing and Leave are kept
  (hidden, N58) but not used; switched to Edge radius a pass takes the page's first ball end mill
  when its tool is none. A lone Edge radius pass (one pass) runs as one.
- **Corner reserve (CN58):** an earlier Clear pass is split into two units at floor + R, each with
  its own equal levels (the upper ends exactly at floor + R), rather than the pass's equal levels
  plus an added one.
- **Item order** without Group by tool: each item's passes in list order, the items in stacking
  order (not nearest-next, which would need the head position before the moves are built).
- **Operations view band** of a multi-pass item: the band of the unit that clears the largest area,
  not the union of all passes' bands.
- **N65 trigger:** a Clear pass after an Edge radius pass that reaches deeper than floor + R with
  its wall (Leave - Offset) nearer than R.
- **Criterion 153's test** measures the exact lowest Z along a line across the wall from each
  move's tool shape (finding 4's alternative), not the height map's fine grid; the golden's
  profile is quarter round R 3 within 0.05 mm, floor flat within 0.02 mm, R 4 with an 8 mm ball.
- **Readout** (criterion 154): " · Pocket 1, Edge" at the end of the play readout.
- **Height map** step-down warnings keep reading the page tool's step-down (as before), not a
  pass's typed one.

### Validation

- `cargo nextest run --workspace -E 'package(curvyo-cnc-core) | package(curvyo-editor-wasm) |
  package(curvyo-document-core)'`; release `cargo test -p curvyo-editor-wasm --release --test
  budget -- cnc_passes_budget::`; the frontend gate.
