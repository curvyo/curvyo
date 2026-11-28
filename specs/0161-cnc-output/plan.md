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
