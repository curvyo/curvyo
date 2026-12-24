# Plan for bkdk: canonical machine interface, slice 1 (LinuxCNC job, format `rs274ngc`)

Implementer, 2026-12-25 (steps 1 to 6 and two closing rounds, committed as wip commits). Branch `story/canonical-machine-interface`, cut after PR 752 (x0k2 slices 2 to 8, the
machine database) is on main: `origin/main` is an ancestor of this branch, and `curvyo-connector-core/src/turn/`,
`message/` and `machine_db/` are in the tree. The order is `adrs.md` C20; step 0 (the probe) is done, steps 1 to 5 are
built, step 6 is built and passed two closing rounds, step 7 is not built (Frage fssz C). Each step leaves the full gate green. Slice 1b has its own plan rows, written when it starts.

## Affected crates/modules
- `machine-formats-core` (new temporary workspace member, ADR g155, `0.1.0`, AGPL until the cut): the writers, the typed
  program, later the canonical text. No `curvyo-*` dependency; `forbid(unsafe_code)`; wasm32.
- `curvyo-cnc-core`: `gcode/` loses its writer files; keeps the generators, `OutputFormat` as the stored pick, the
  product facts (`can_send`, `pick_detail`, extension, `manual_change`), the frame writer and `checks.rs`.
- `curvyo-laser-core`: `job_write.rs`, `job_write_grbl.rs`, `job_write_addon.rs` move; ramp, ticks and frame stay.
- Later steps: `curvyo-connector-core` (intake, job store, map, LinuxCNC kind), `curvyo-connector-io` (LinuxCNC link,
  `halcmd getp`), `curvyo-app` and `curvyo-editor-wasm` (Send for LinuxCNC), `docs/`.

## Tasks

### Step 1: pay the debts in place, against today's goldens (no fixture change)
- [x] 1. `CHORD_TOLERANCE` public in the writer; `checks.rs` predicts chords with it; test that the predicted chord
  count equals the written count for two radii (fulfils S1-C5). Test: `checks::tests::s1_c5_*`.
- [x] 2. The guide's rows come from typed steps: the holds of a written job are the `Hold` steps of the sequence in
  file order, each at an `M0` line; the rows are mapped from `StepKind` only (fulfils S1-C4, first half). Test:
  `tests/guide_typed_steps_bkdk.rs`. The rows were already built from `StepKind` in `curvyo-editor-wasm`
  (`row_of_step`); the debt was the missing guard, so nothing but the test is added.
- [x] 3. A test that the generator arrives over every drill hole at its safe height (fulfils S1-C1 second half, S1-C14).
  Test: `tests/safe_before_drill_bkdk.rs`.

### Step 2: the member and the move behind `Program`
- [x] 4. Empty member `machine-formats-core`, `dependency-edges` entry (no `curvyo-*`), wasm32 build of it (fulfils S1-C4).
- [x] 5. CNC writer: `git mv` of the writer files and the dialect spellings; `CncJob` becomes the generator's
  wrapper of the crate's `Program`; every CNC golden byte for byte; the one sentence of S1-C4 reworded in this commit
  and in no other (fulfils S1-C1, S1-C4).
- [x] 6. Laser writer: `git mv` of the three writer files; every laser golden and the move-to-line map equal (fulfils S1-C2).
- [x] 7. API listing test of both crates: no dialect table, no writer left; `OutputFormat` maps to a dialect key;
  export, preview and send tests pass without edits (fulfils S1-C3).

### Step 3: the text form (invisible, no wire yet)
- [x] 8. Size and time test first, thread CPU time through `tests/cpu_time/` (copied, `rustix` as a unix dev-dependency), in
  both family crates: `canonical_budget.rs` (`cnc_grbl_adaptive`, `raster_grey_m4`); numbers reported, no limit
  asserted (fulfils S1-C19).
- [x] 9. The text and its refusals in `machine-formats-core/src/gcode/canonical/` (fulfils S1-C7 to S1-C12, S1-C41):
  - [x] 9a. Number grid, units newtypes, digit-based parse, half away from zero (S1-C7).
  - [x] 9b. Lexer: 255 bytes, ASCII, CR LF, `;`, nested parentheses, `/`, `N` words (S1-C41).
  - [x] 9c. Writer and parser with E1 (mode, version), word table, drops with warnings, refusals (S1-C8 to S1-C12);
    52 refuse goldens `tests/fixtures/refuse/`.
  - [x] 9d. E5 raster line, marker and the unmarked blocks (S1-C15, S1-C17).
- [x] 10. The translation core, first cut of step 4 (Proposal): canonical program to the typed programs the existing
  writers read, so the dialect bytes are the writers' own (fulfils S1-C6 second half, S1-C13 laser half, S1-C14 to S1-C17; the spindle half of S1-C13, M7 to M9, is step 4):
  - [x] 10a. CNC: `from_cnc` / `to_cnc` (`Drill` holes, tool changes, arcs); `curvyo-cnc-core` `canonical_job`,
    `write_canonical`.
  - [x] 10b. Laser: `SweepRun` carries its power, `LaserProgram.notes`; `laser/canonical/` (`from_laser`, `to_laser`);
    `curvyo-laser-core` `canonical_program`, `write_canonical`; air assist `M8`/`M9`, the pump flow as the add-on marker
    `(curvyo addon air <percent>)` (Proposal; outputs in slice 2).
  - [x] 10c. Round trip over every golden job: test shims `tests/support/round_trip.rs` in both crates, imported by the
    golden tests (S1-C6). Open: Generic arc chords differ by 1 micrometre (`docs/technical-debt.md`); the lead decided 2026-12-25: S1-C6 is amended.
  - [x] 10d. Laser goldens `tests/fixtures/canonical/` (names `<case>.<key>.s<max>.<ext>`, ADR bw87 decision 8) for S1-C13, S1-C15 to S1-C17 (`canonical_laser.rs`); the M3 twin
    `raster_grey_m3` (S1-C16) in `raster_goldens.rs`.

### Step 4: the translator
Entry `machine-formats-core::gcode::write_dialect` (ADR g155, 3vpj decision 3), in `gcode/canonical/translate.rs`
(own module; `block.rs` is at its size limit). It takes the parsed text, a dialect key (`mill-*`, `laser-*`) and the
controller's facts, and returns `Translation { text, line_map, warnings }` or a `Refusal` (the translation's refusals
are parse refusals' type, so one text function words both). The typed writers stay behind it, so the dialect bytes are
the writers' own (S1-C6, S1-C20).
- [x] 10e-1. Test first, then the typed program carries what the subset needs and a generator never fills: `Program`
  gets `extras` (dwell, pause, spindle off and on with direction, coolant), `start_reverse` and `work_offset`, and
  `origins` (instruction index + 1 per move, run, operation, extra and tail line); `Written.line_origins` names for
  every line the origin it came from (0 = none). Every CNC golden stays byte for byte (S1-C1). Fulfils S1-C10 (the
  words `G4`, `M0`, `M4`, `M5`, `M7` to `M9`, `G54` reach the text), S1-C13 spindle half.
- [x] 10e-2. The dialect table says which dialect has a word: `Rules.words` (`M4`, `M7` to `M9`); a block with a word
  the dialect lacks is refused naming dialect, word and line, `Reason::NotInDialect` ("Line 3: M4 is not in the
  mill-grblm3 dialect"), never dropped (S1-C13 last clause).
- [x] 10e-3. `write_dialect`: kind defaults (`Family`, `default_key`; the dialect's own change numbers as the
  generator's defaults), the tool table made from the program (`T<n>` named `T<n>`, speed from the next `M3 S`), the
  safe height and a hole's clear height taken from the program (S1-C14), `canned` takes its clear height from the
  hole's own moves, `G54` written, the warnings carried (S1-C11).
- [x] 10e-4. The line map. **Rule (Proposal, settles the two readings of C18):** every output line names the block its
  instruction starts on, 1-based line of the canonical text, or 0. Lines the writer adds name 0: header comments,
  preamble, `G54`, the maker's lines (none in slice 1), the footer and the dialect's end lines, a final raise that the
  program did not write. The lines of a `T<n> M6` (the dialect's own change: the manual pause lines, or `T n M6`
  with its offset) name the `T<n> M6` block, so Continue stays out of a change (3vpj decision 7); the lines of a canned
  cycle or a merged raster line all name their block; the lines a speed change or the first `M3 S` writes name the
  instruction that asked for it. Laser: the lines a move writes name its instruction, header and footer name 0.
  Fulfils S1-C18 (map), S1-C15 and S1-C16 (raster blocks one block).
- [x] 10e-5. Goldens in `tests/fixtures/canonical/`: `hello_mill.ngc` (two tools, a pocket, a canned drill cycle,
  hand-written, the only copy) with `hello_mill.<key>.ngc` and `.map` for the 12 `mill-` keys; `all_words.ngc` (every
  word of the subset but the outputs, one `M` per line, `G90`) with a golden or a `.txt` refusal per key, and
  `all_words_outputs.ngc` whose translation is refused with "output K is not mapped on this machine" (Proposal: the
  outputs get their own file, because one file with outputs would be refused by every key). Fulfils S1-C10, S1-C18.
- [x] 10e-6. The laser entry (`write_dialect` with a `laser-*` key): the `S` maximum from the facts, the air pump
  from the facts, the line map from the writer's per-move line spans. Existing laser goldens move to it unchanged
  (S1-C13 laser half, S1-C15 to S1-C17).

### Step 5: the connector
`curvyo-connector-core` gets the edge `machine-formats-core` (ADR g155; a core crate, pure, wasm32) and a module
`canonical/` (own responsibility: a canonical text in, the translated job and its block table out).
- [x] 11. Wire, additive minors, goldens first (fulfils S1-C38, S1-C21 wording): `Dialect::Rs274ngc`, `RejectReason::NotCanonical`,
  `JobRejected.detail { line, word, text }`, `JobAccepted.warnings`, `Welcome.formats { version, canonical }`,
  `ControllerInfo.dialect_keys`, `EntryPoint.block`; goldens in `tests/fixtures/messages/` named in ADR 3vpj decision 10
  (the `Paused` wait field is step 6); today's goldens unchanged and still parsed (an older client). The existing
  literals of `JobRejected`, `JobAccepted`, `ControllerInfo` and `Welcome` get the new field (compile fix only, no
  assertion changes).
- [x] 12. Intake (fulfils S1-C20, S1-C21, S1-C22): `Machine` takes the controller's facts (`Event::ControllerFacts`: family
  from the firmware name, `$30`), refuses `rs274ngc` before the first byte for a controller that took no facts
  (`DialectMismatch`), parses and translates once after the hash checks (`canonical/intake.rs`), the translated text is the
  job, `Held.sha256` hashes it, the E1 mode against `mode` field and controller (`ModeMismatch`), `NotCanonical` with
  detail. Tests: `tests/canonical_intake_bkdk.rs` (C21, C22), and in `curvyo-cnc-core` / `curvyo-laser-core`
  `tests/connector_canonical_bkdk.rs` the fixtures through the machine (C20: held text equals the dialect golden).
- [x] 13. Store, map and plan (fulfils S1-C23): `Blocks` (`jobs/<id>.blocks.json`: format, canonical sha, crate version,
  `base: null`, line map, change blocks) kept by the machine per job id, written and read by `curvyo-connector-io`
  `job_store.rs` and adopted after `restore`; `SubmitJobMap` block lines mapped to the first output line of the block
  (`Malformed` with today's text for a line that starts no block), `SubmitChangePlan` for a canonical job is
  `UnexpectedMessage`; the connector-built plan from `Translation.holds` (empty in slice 1, so none, as for the dialect
  text of the same job).
- [x] 14. Continue and the turn (fulfils S1-C24 to S1-C26): the stop line is kept; the lines of a change block are no entry candidates and a stop inside
  one is a stop at the tool change (adrs X7), `EntryPoint.block`; tests on the three spike fixtures' shapes (two parts, a tool change, a grey raster),
  every interrupted line against the dialect-text job, no map, and the turn on the translated text.

#### Step 5 as built (2026-12-24, implementer)
- Tests: S1-C20 `tests/canonical_bkdk.rs` (spindle golden, laser at `$30` 255) and the permanent hooks `connector_takes` in
  both crates' `tests/support/round_trip.rs` (about 146 CNC jobs and every plain laser job through the machine, byte for
  byte); S1-C21 and S1-C22 `canonical_bkdk.rs`; S1-C23 `canonical_bkdk.rs`; S1-C24 to S1-C26 `canonical_continue_bkdk.rs`
  (a generated two-tool job, every interrupted line against the dialect-text job; the turn on the restored text);
  S1-C38 `golden_canonical_bkdk.rs` with five new goldens; the block table in `job_store.rs`; S1-C39 no project file touched.
- **(Proposal)** `Dialect::ALL` keeps the three controller dialects (`rs274ngc` is a job format; `parse` knows it), so the
  TypeScript union of `ControllerInfo.dialect` is unchanged.
- **(Proposal)** The connector takes canonical jobs only after `Event::ControllerFacts` (GRBL controller, family and `$30`);
  without it `DialectMismatch` (Duet, Smoothie, LinuxCNC until step 6). A laser job with no `$30` (or 0, or above 65535) is refused (`NotCanonical`, adrs C18).
- **(Proposal)** A table (`jobs/<id>.blocks.json`) that does not fit its job's line count is dropped: that job continues as
  dialect text.
- Connector-built change plan: `Translation.holds` is empty in slice 1 (no described change), so no plan exists, as for the
  dialect text of the same job; building rows from holds is slice 1b (S1b-C9, S1b-C26). `SubmitChangePlan` is refused.
- Existing literals of `JobRejected`, `JobAccepted`, `Welcome` and `ControllerInfo` got the new field (compile fix only);
  the guards `p22` (dependency set) and `g_e_every_wire_dialect...` (exhaustive match) got one entry each.
- Not done: the `Paused` wait field (step 6), the frontend gate
  (`npm run build:wasm`, tsc, npm test) was not run: no TypeScript or wasm binding changed.
- Open: tool names of a multi-tool job (header and change pause read `T<n>`) until `SubmitJob.tools` (1b).

### Step 6: LinuxCNC by the file run
Decisions before the code **(Proposal each, vetoable at the demo)**: (a) `Controller::stop_only()` keeps meaning "file-source
controller" (link loss, open failure); a new default method `takes_jobs()` is true for LinuxCNC only and exempts the job
messages of S1-C27 in `refused_by_stop_only`; Duet and Smoothie stay fully refused. (b) A Start on a machine that is off or in
E-stop is answered at once from the polled facts (`WrongState`, "LinuxCNC is off", no `set` sent); a `NAK` after a `set` comes a
turn later, so the core gets `Event::StartRefused` (job back to `Ready`, nothing ran) and the asker sees the status detail
"Not started: No control of LinuxCNC" (the built look of `give_back`), not a second `Error` frame. (c) `halcmd getp` runs on the
link thread outside the hub lock (`linuxcnc/pin.rs`, spawn, poll, kill on timeout) and its answer enters the hub as
`Hub::pin_sample(Option<bool>)`; the Double tests call that directly. (d) The run file and the entry file are written by the
LinuxCNC controller itself (`<state>/linuxcnc/run-<id>.ngc`), through the `FileSystem` seam, so the file is on disk before
`set open` (the job store writes on its own thread); the extension is one constant, checked with `.gcode` on the simulator.
(e) Progress is `get program_line - 1` (lines done, as GRBL's count), `Event::Planner { blocks: 1 }` for LinuxCNC, so a
restart begins at the last motion line before the executing one. (f) An end that is not Done and not our Stop is
`Event::JobInterrupted` (list entry, Continue possible, `Done { Failed }` with the error text); E-stop or machine off during
a run is `Alarm` ("E-stop", "Machine off") and `AlarmCleared` when the state is back. (g) A link lost mid-run ends the job
interrupted at the last sample. (h) A Resume during the controller's tool-change wait is refused (`WrongState`), Pause is
a no-op there; the wait is `Paused` with `Status.wait = "tool_change"`.
- [x] 15. Plan rows, stale header lines fixed (this file).
- [x] 16. Modal reader of the LinuxCNC words, `modal/linuxcnc.rs` (units, distance, plane, work offset, tool, spindle and
  direction, feed, coolant, the canned cycle with `R` and `Q` between `G83` and `G80`, position as far as the text gives it);
  the Machine chooses it by a `match` on a family enum, no trait (fulfils S1-C33). Test: `curvyo-connector-core/src/modal/linuxcnc_tests.rs`
  with the four fixtures and the expectation table next to it (the `G98` return height is the LinuxCNC manual's, not
  verified here).
- [x] 17. The gate and the words: `takes_jobs`, the job messages pass, `Home`, `Jog`... stay `NotForController`; no INI answers
  "Jobs need the Curvyo adapter on the LinuxCNC host"; `ModeMismatch` carries "LinuxCNC takes spindle jobs only for now"
  in its `detail`; `ControllerInfo.dialect_keys` is `["mill-linuxcnc"]` and `ControllerFacts` is emitted (fulfils S1-C27,
  S1-C28). Tests: `curvyo-connector-io/tests/linuxcnc_bkdk_s1.rs`, `curvyo-connector-core/tests/linuxcnc_machine_bkdk.rs`.
- [x] 18. The run: `linuxcnc/run.rs` (verify before run, progress, pause, resume, abort, the end classified by `get error`,
  `get estop`, `get machine`), `rsh.rs` replies, `Event::StartRefused`, `Event::JobInterrupted`, the off and E-stop words
  as `ControllerWord`, `WrongState` (fulfils S1-C30, S1-C32, S1-C42).
- [x] 19. The M6 wait: `Event::ToolWait`, `Status.wait` (golden `status_paused_tool_wait.json`), `pin.rs`, `Hub::pin_sample`
  (fulfils S1-C31).
- [x] 20. Continue: the LinuxCNC entry lines (`restart::linuxcnc_entry`), the entry file, progress mapped back by the entry's
  offset, `MachinePosition` from `get abs_act_pos` and `get rel_act_pos`, a stop inside a canned cycle is refused
  (fulfils S1-C34).
- [x] 21. (built: `can_send`, body line, wait line, Resume/Start/Home/Frame causes; after the tester and reviews also the dialect-key and laser send causes of UX 1.3, `set_send_dialect_keys`; NOT built: the "no INI" send cause, the connector does not tell the app, S1-C38) App and frontend: `can_send` for `mill-linuxcnc`, `connector_speaks`, the body line "Tool change · Controller does
  this", the send causes, Home/Jog/Frame greyed "Not for LinuxCNC yet", the wait line, Resume greyed (fulfils S1-C29;
  `3q0n` S10a-C1 changes).
- [x] 22. Guides `docs/guides/connector-settings.md` and `connector-without-a-machine.md` for LinuxCNC jobs.
- [x] 23. (run 2026-12-24, see the report: Double tests, then `sim_linuxcnc` against the 2.9.9 simulator) Gate, then the simulator run of S1-C30 to S1-C32, S1-C34 (`.ngc` and `.gcode`), reported as run or not run.

### Step 7: not built (Frage fssz C): `curvyoctl send`, S1-C35 to S1-C37.

### Step 8: the gate and the PR
- [ ] 24. Full gate (the affected crates' nextest, fmt, clippy, wasm clippy, doc, frontend and `check_docs` ran green in closing round 2; the lead runs the whole workspace once before the push); `format_version` unchanged, no feature (S1-C39); no wall-time test, unit tests per rule, doc clean
  (S1-C40); spec `Status`, reader's notes in ADRs 0064 and g7d3; PR description by the lead.

## Validation
- The CNC fixtures (`curvyo-cnc-core/tests/fixtures`, 12 dialects) and the laser fixtures (`tests/fixtures/output`)
  are the goldens of steps 1 and 2. `git diff --stat -- '*/tests/fixtures/'` is empty after step 1 and lists only the
  seven `.nc` files with the reworded sentence after the CNC move.
- Timing tests measure thread CPU time. The *Simulator* criteria run on the LinuxCNC 2.9.9 simulator
  (`curvyo/machine-simulations`) and are the tester's list.

## Decisions marked (Proposal)
- `CHORD_TOLERANCE` is a plain `f64` in millimetres, named like `FLATTEN_TOLERANCE_MM`'s family; it is not the arc
  fitter's `CHORD_TOLERANCE_MM`.
- In step 2 `Program` is today's typed job (moves, runs, drills, speeds, marks) and the writer's move loop moves as it
  is; the instruction view that the canonical text needs (E1 to E5) is added in step 3 on top of it.

## Notes of steps 1 and 2 (kept for the final list below)
- Fixed after test and reviews: the laser program carries the whole `title` (the crate writes no product name,
  S1-C4); two broken doc links; a block-less non-travel move is skipped again as the old writer did.
- Reader's notes added to ADR 5r7c and 3q0n S7-C6 for the reworded sentence (S1-C4).
- Not applied (for the lead or architect): one commit for both steps instead of a commit per step (the tree is one
  uncommitted state, and the lead cuts it); `units.rs` moved whole, so the generator-only units widen the API to be
  published (add a C9 note or trim at the cut); `curvyo-laser-core/src/job_write.rs` stays as the format-to-dialect
  map; `Step` and the laser program use bare numbers and `gcode::Dialect` is not named `DialectKey` (public API
  shape, architect); `write` (~88 lines) and `changer_block` (~70) exceed 60 lines, justified: one linear emit
  sequence each, moved unchanged; raster memory of `program_of` not measured (S1-C19 budget test pending).
- Pure renames are not committed apart: `git log --follow` will lose some moved files; list them for the cut.

## Notes of step 3 (kept for the final list below)
- **Was red, decided by the lead 2026-12-25:** (1) `s1_c6_cnc_job_round_trips_strictly_in_all_twelve_dialects` (Generic chords, 1 um):
  chording from the grid values makes it pass but breaks three accepted golden tests (`s3_c4`, `s3_c01`, `c84_c91`:
  `cnc_generic_*` bytes), against S1-C1/S1-C3; the alternative is to amend S1-C6 for Generic `G1` lines. (2)
  `s1_c10_every_word_of_the_subset_parses_in_one_file` writes `M7 M8 M9` on one line; ADR bw87 decision 3 allows one
  instruction per line and the parser refuses with "one M word per line"; the test should use one line each.
- Applied after test and reviews: a hole after a cut is refused instead of rapided through the material, the hole starts
  level at the head's height, `R` above the safe height is refused (to_cnc); `R` at or below `Z`, a laser `S` above
  1000 (also in a raster line), `T` out of range, a second motion, a second `M`, `X` without a motion word, `S` on a
  spindle `G1`, `G98` alone, a repeated E1 line: own words and goldens; mode-missing names line 1 (S1-C8); the pump flow is
  the add-on marker `air` in slice 1 (Proposal); a final Z-only move is stripped only at the safe height; laser indexes
  are kept (no shift), a comment after `M2` is read; `peck_depths` of the generator calls the crate's; `expand_hole` takes
  `Mm`; helpers are `pub(crate)`, `Instruction` and `Reason` are `#[non_exhaustive]`; the laser module is split in
  `from_laser` and `to_laser`; goldens renamed after decision 8.
- Not applied: UX should 2 ("plasma is not a job mode"): S1-C8 says any first line other than the two E1 forms is "the job
  mode is missing". The writer's `at = [0; 3]` bug (a first move to 0 is dropped, `cnc_grbl_face_work_area.nc:7`) needs its
  own `fix/` PR and its goldens; the translator cannot work around it without breaking the byte round trip
  (`docs/technical-debt.md`). The foreign hole's clear height from the program (S1-C14) and `change_plan_*` from the typed
  program are step 4 and 5 (10e, 11). The `.map` line maps are step 4.
- `parse` (about 100 lines), `raster`, `Reverse::instruction`, `m_block` and `from_spindle_job` exceed 60 lines: each is one
  linear pass over lines or words, split further would cut the state they share; justified here.
- Spindle `M7`/`M8`/`M9` is refused in the translation ("cannot be translated yet"): the typed writers do not say coolant.

## Notes of step 5 (kept for the final list below)
- **Applied after the tester and two reviews (2026-12-24).** A stop inside a change block keeps its line and is a stop at the
  tool change (`entry_plan.rs`: the block spans join the plan's and the map's zones), so a stop in the `M0` hold offers
  nothing of the tool before it; `EntryPoint.block` is set only on a point the map names (the ceiling alone is today's
  line, equal to the dialect job's); a laser job with no usable `$30` is refused; a changed `$30` is told to the machine
  again (`take_settings`); grblHAL is translated as `mill-grblhal` / `laser-grblhal` (the banner's `GrblHAL`); every
  `Welcome` carries `formats`; `ControllerInfo.dialect_keys` lists the six keys of the GRBL family; a block table of another
  format is not read; one `Refused` type; module docs without "and"; `family_of` and `formats_of` are gone.
- **(Proposal)** The six keys are listed although slice 1 translates with the kind's default only (ADR 3vpj decision 2).
- **(Proposal)** `EntryPoint.block` only on a point of the map (no map: no block).
- **(Proposal)** A stop on the first line of a change block (`M5` before the pause) is a stop at the change; the dialect job's
  zone starts at the first change word (`M0`), so the two differ at those lines (S1-C24 "inside a change").
- Not verified: a real grblHAL banner (only the `banners.txt` line); a `$30` change on a real controller.
- Accepted behaviour changed: none in dialect text; a canonical laser job on a controller without `$30` was scaled to 1000,
  now refused (new in this slice).
- Existing tests got field additions only to compile (S1-C22): `JobRejected`, `JobAccepted`, `Welcome`, `ControllerInfo`
  literals in `curvyo-connector-io` tests (`acceptance_0118`, `0127`, `0133`, `0142`, `trust`) and the app's
  `connector_setup_tests.rs`; `grbl_replies.rs` matches `Reply::Banner(v, _)`.
- Files over 500 lines that grew: `machine/list.rs` (557), `hub.rs` (786), `message/mod.rs` (711): the additions are the
  canonical take, the block table adoption and the additive messages; splitting them is a refactor outside the story.
- The writer's start at 0,0,0 (`G0 X0 Y5` streamed as `G0 Y5`) is fixed on this branch (S1-C43); `s1_c6` of step 3 is amended (Generic `G1`, 1 um). Tool names of a multi-tool
  job. `Translation.holds` is not read in slice 1 (no plan is built from it; slice 1b).

## Notes of step 6 after tester and reviews, 2026-12-24 (kept for the final list below)
- **Gate in the hub.** `Hub::handle_message` now runs the stop-only gate itself, so the session, `sim_linuxcnc` and the
  tests meet one gate (the tester's rig drove `handle_message` and saw Home go to the job machine). A Stop with a held job
  (`Receiving`, `Ready`, `AwaitingLocalStart`) discards it and also sends `set abort` (S10a-C9). `RestartFromLine` is
  `NotForController` on LinuxCNC (S1-C27 does not list it); `SubmitChangePlan` stays with the machine (S1-C23 answers it).
- **Ends.** An end whose `get estop` or `get machine` was not read is `JobInterrupted` ("LinuxCNC did not report how the
  program ended"), never Done. A `set run` that is not answered, or a link lost after it, ends interrupted and sends
  `set abort`; only a `NAK` or a step before `set run` is "Not started". A `NAK` to Pause or Resume is
  `Event::CommandRefused`: the status detail says "No control of LinuxCNC", the state stays.
- **Run file.** Each open has its own name `run-<job>-<n>.ngc`; the previous file is removed after the new one is written.
  An external abort still counts as Done (IDLE, no error); another session could open a file between the check and
  `set run` (the check and the run are two lines; unverified, no lock in `linuxcncrsh`).
- **Continue.** The Z top comes from the INI (`[AXIS_Z]` or `[JOINT_2]` `MIN_LIMIT`/`MAX_LIMIT`, read when the link comes
  up, `Event::Travel`); without it, and without a change plan's safe Z, the row says "Retract height unknown" and no entry
  is written. The tool in the spindle (`get tool`, `Event::ControllerTool`) must be the job's at the line, else "Tool n is
  in the spindle, the job is at tool m". A refused start of the entry or an interruption before the line gives the job back.
  An active canned cycle is written as `G80` in the rebuilt state; `G98`/`G99` and `G64 P` are not restored (not in `Modal`).
  Not verified on the simulator: `halcmd` and `linuxcnc` are not installed on this host.
- **Tester rig changes (inputs, no assertion touched).** `acceptance_bkdk_s1_step6_tester.rs`: the INI got the X, Y, Z limits,
  the double answers `get joint_homed` with YES (the operator homes at the controller) and `get tool` with 1 (what a
  controller that ran `T1 M6` says), and S1-C34 stops after the first cut and continues at the line the list offers (line 1
  starts at the head position, which Continue refuses).
- **App.** Send greys with "This connector drives a LinuxCNC machine" (a GRBL page on a LinuxCNC connector) or "This
  connector drives a GRBL machine" and with "LinuxCNC takes spindle jobs only for now" (laser page) from
  `ControllerInfo.dialect_keys`; New tool, Workpiece moved and Unlock are greyed "Not for LinuxCNC yet"; the toolbar's Jog stays enabled (`0118` criteria 15 and 20, pinned by `jog_0118.test.ts`: it opens the pane, whose pad is greyed; changing it is the customer's). New words **(Proposal)**: "Tool n is in the spindle, the job is at tool m", "LinuxCNC did not report how the program ended", "LinuxCNC did not answer after the program was started".
- Not applied then, built in closing rounds 1 and 2: see "Closing round 1" and "Closing round 2" below.

## Notes of step 4 (kept for the final list below)
- `write_dialect(&Parsed, key, &Facts) -> Result<Translation, Refusal>` is the entry (`translate.rs`); `Family` and
  `default_key` are the kinds' defaults. The refusals are `Refusal` (a new `Reason::NotInDialect`, `UnknownDialect`,
  `DialectMode`), so one function words parse and translation refusals. **(Proposal)** against ADR g155's
  `TranslateError`.
- **(Proposal) Dialect words.** `Rules.words` says which dialect has `M4` and `M7` to `M9`. Not sourced from a
  controller document, only from the dialect files' comments: `mill-smoothie` has neither (its file: no `M6`, `M0`,
  `M2`; the spindle module takes `M3`/`M5`), `mill-duet` has no `M7` to `M9` (coolant is `M42`/`M106` there). Every
  other dialect has all of them, `mill-grblm3` as `mill-grbl` (the test of the twins). Unverified; the unknowns list of
  the spec names it.
- **(Proposal) The program's pause** `M0` is the dialect's own pause word (`M226` on Duet, `M600` on Smoothie).
- **(Proposal) A foreign file's gaps.** Safe height = the Z of the first `G0` with a Z (refused when there is none or it is at or below Z0); the tools are made
  from the `T<n> M6` blocks with no name and the speed of the next `M3`/`M4` (header `T<n>: T<n>`, pause comment
  `Tool change: T<n>`); change numbers are the generator's defaults (change height 30 mm, spin-up 3 s, no probe);
  the file's title is its first header comment (else "Canonical job"). A tool named in the generator's text
  therefore translates without its name until `SubmitJob.tools` (slice 1b): the S1-C20 byte equality holds for jobs
  of one tool and for the first line, not for the header and pause names of a multi-tool fixture (open for the lead).
- **(Proposal) The line map.** One entry per output line: the canonical line of the instruction that asked for it, 0
  for the title and header comments, the preamble, `G54`, and a raise the program did not write. The lines of a
  `T<n> M6` (manual pause, `M6`, offset, spin-up, return) name the `T<n> M6` block; the lines of the dialect's end name
  the program's own `M2`; the laser's closing `M5` names 0.
- A spindle `M5` followed by a move before a spindle word is refused ("a move with the spindle off cannot be
  translated yet"), and `G91` in a spindle job stays refused (step 3).
- The canned cycle takes its clear height from the cycle's own moves (the Z the head stood at), no longer from the
  header's safe height; every CNC golden is byte equal, because the generator stands at its safe height.
- `all_words.ngc` has no outputs and no `G0 X0 Y0` (the writer's known first-move-to-0 bug,
  `docs/technical-debt.md`); `all_words_outputs.ngc` holds the output words and every key refuses it. One file with
  both would be refused by every key.

### Step 4 after tester and reviews (2026-12-24)
- Applied (tests first, `translate_review_step4.rs`): a raise written before `M5` from below the safe height stays a
  move (the spindle no longer stops in the material); a word right after a tool change, or before the spindle start,
  is refused; a change takes the speed of the spindle word before its first move, else its tool's; a change below the
  safe height, a hole before the first Z move, a missing safe height or one at or below Z0, and an arc whose end radius
  differs by more than 5 um are refused; the hole-below text is "G81 below the safe height" (no tip); an unknown key and
  a key of the other mode are worded without "Line n"; `Translation.holds` carries the hold steps; dialect key
  spelling in ADR 3vpj and the spec follows the code; S1-C18 restated (change lines name the `T<n> M6` block), ADR bw87
  decision 9, `adrs.md` C18 and C23, ADR g155 note.
- Not applied: `Facts::default()` stays (the tester's acceptance tests call it); its doc now says a connector passes
  `$30`, so step 5 builds `Facts` from the controller. Tool names of a multi-tool job (S1-C20 for multi-tool fixtures)
  wait for the lead or product owner before step 5. The header line "Work zero: front left corner of the page"
  (`header.rs`) is false for a foreign job: left, a header-text change touches every CNC golden. The writer's start at
  0,0,0 blocked step 5 and the slice PR: fixed in `821eb7311` (S1-C43, closing round 1).
- Sizes justified: `gcode::write` (~105 lines) is the one linear emit sequence moved unchanged; `canonical/block.rs`
  (~500 lines) is one pass over a line's words.
- `s1_c6_cnc_job_round_trips_strictly_in_all_twelve_dialects` (Generic `G1`, 1 um) was red: S1-C6 is amended
  (lead, 2026-12-25) and the assertion follows.
- Unverified: the 5 um arc tolerance and the dialect words table (as step 4 above).

### Closing round 1 (2026-12-24)
- [x] Applied: architect M1 (an end whose `get error` was never drained is interrupted, not done), M2 (homed is a
  level: `Event::NotHomed`), M3 (`[TRAJ] LINEAR_UNITS`), M4 (unknown tool in the spindle refuses Continue), M5
  (`SubmitChangePlan` is not for LinuxCNC), M6 (`Wait::Other`), M7 (writer starts at an unknown position, own commit),
  M8 (dialect keys per controller kind), S1 start refusal while another session runs a program, S2 (`G64 P`, `G99` in
  the restart entry); UX: wait line names the `M6` line, NAK words on Pause/Resume, Send causes (no adapter, key not
  taken), connector words for a refused Start ("Not started: ..."), Set up and Jog tabs not built for LinuxCNC, Unlock
  and toolbar Jog greyed "Not for LinuxCNC yet", `drivesLinuxcnc` reads `dialect_keys` first, a stop inside a tool
  change greys Continue (UX 1.5 fallback).
- [x] (c) s1_c24 was a test-harness bug (the helper's machine spoke `Rs274ngc`, so Start answered WrongState); fixed.

### Closing round 2 (2026-12-25)
- [x] (a) S1-C6 amended and its assertion follows (round 1, verified: `s1_c6_*` passes, spec text "Amended 2026-12-25").
- [x] (b) S1-C23 text follows `job_map.rs` ("... or no mark of a laser job."): spec, ADR 3vpj and the tester's literal (round 1, verified).
- [x] (c) s1_c24: a test-harness bug (the helper's machine spoke `Rs274ngc`, so Start answered `WrongState`), no product fault; the three `canonical_continue_bkdk` tests and `s1_c24` pass.
- [x] (d) S1-C38: the six keys of the GRBL family are right (ADR 3vpj decision 2); `welcome_formats.json` lists them (round 1).
- (e) not this branch (`svg_export_property`, a bug on main).
- [x] (f) no INI refused with the adapter words; the eight motion messages `NotForController`; Continue answers `WrongState` "LinuxCNC is not homed" only while a joint is not homed; ux 1.2 and 1.3 words built; S1-C33 has its test (`modal/linuxcnc_tests.rs`); the spec drops "owner starts, member reads" (round 1, verified by the step 6 tester and `linuxcnc_machine_bkdk.rs`).
- [x] (g) musts M1 to M8 (round 1). Shoulds: `halcmd` is killed after 100 ms and runs outside the hub lock (`pin.rs`, `TIMEOUT`); a pause at the LinuxCNC screen ends the wait before it holds (`run/tests.rs`); the entry file writes `G80`, `G99` and `G64 P`; `SubmitChangePlan` is not for LinuxCNC; the table word "Confirm the tool change at the controller" is in ADR 3vpj and `connectorText.ts`; `Wait::Other` is the fallback variant (golden `status_paused_unknown_wait.json`). Round 2: module docs of this branch's new modules lose their "and" (15 files); `Run::take` is 38 lines (start phases in `run/open.rs`); `machine/mod.rs` 491 lines; `hub.rs` 658 lines (settings types in `hub/settings.rs`).
- [x] (h) Send's causes, greyed controls, NAK words, `machineControls.ts` by `dialect_keys`, design-system rows (round 1). Round 2: "Not received: <words>" for a refused Send job... and Send to machine (words travel in `JobRejected.detail`: `SendError::RejectedSaying`, `Resolution::RejectedSaying`, `ResolutionView` and `SendAnswer` keep `kind: "rejected"` with `text`); the table words for `ModeMismatch`, `DialectMismatch`, `NotForController`, `NotCanonical` of an older connector; tests `a_rejection_with_words_keeps_the_words`, `a_refusal_with_words_is_rejected_with_text`, `a_wrong_state_with_its_own_words_*`, `connector_texts.test.ts`. The toolbar's Jog stays enabled by `0118` criteria 15 and 20 (customer's call). The wait line names the `M6` line (decided in round 1).
- [x] (i) multi-tool names: S1-C20 narrowed in the spec until `SubmitJob.tools` (slice 1b); the header line "Work zero: front left corner of the page" waits for slice 1b (every CNC golden carries it); the writer's start at 0,0,0 is fixed (S1-C43, `821eb7311`).
- [x] (j) `units.rs` stays whole with the dated note in adrs.md C9 and C24; the bare numbers of the public shape are an entry in `docs/technical-debt.md` to pay before tag `v0.1.0`; the `--path` list is below.

### Closing round 3 (2026-12-25)
- [x] Items (a) to (d) and (f) to (j) were already applied in rounds 1 and 2 (see above); round 3 re-checked them against the
  code and ran the whole gate: no product or test change was needed. (e) is not this branch. Gate results: fmt, clippy,
  wasm clippy, doc, `check_docs`, frontend (build:wasm, tsc, build, npm test, oxlint) green; nextest of the seven affected crates
  13802 passed. The tester's gap (S1-C6's exemption allows any Generic `G1` line, not only chords) stays as it is.
- [x] 24. Full gate green for the affected crates; the lead runs the whole workspace once before the push.

### Known for the PR (final, slice 1)
- **Simulator run (tester, 2026-12-24, LinuxCNC 2.9.9, real connector)**: S1-C30, C32, C34 (continue from the stop line), C42 and the E-stop / machine-off words PASS; S1-C31's wait, Resume refusal and `halcmd` confirm PASS. Fixed after it, Double tests with the replies the simulator gave: the wait line is the first `M6` at or after the reported line (reported 14, `T2 M6` is 19; `Run::wait_line`, `run_file::m6_lines`); a pin TRUE for less than 1 s is no wait (the stock HAL loop's 0.4 s at the start; `WAIT_SETTLE`); a Stop in the wait now stops at the `M6`, outside the G83 cycle, which also removes the refusal of the stop line (cause of F3). Not changed: a Continue of a line the list does not offer (the tester's client typed 13 and 19) is the app's deliberate stale answer "This does not fit the current state."; waiting jobs survive a connector restart and are promoted or removed from the app's job list (`curvyoctl` has no list commands until step 7); `admin.log` has no job send/start line, `jobs.log` has "Sent by" and "Started by" (S1-C30 wording says admin.log: for the product owner); after Continue the first status reads the line before the entry (lines done, as everywhere). Not re-run on the simulator after the fixes; the app and browser checks and a laser job were not run.
- **Simulator round 2 (tester at deb1c750c, then the implementer, LinuxCNC 2.9.9, `sim_linuxcnc` ignored test with `CURVYO_SIM_STEP=waitcontinue|rival`)**: F7 (a Stop in the `M6` wait, then Continue from the offered line 17: the status stayed at the restart line through the whole entry and showed the wait at 16): the lines between the entry and `T2 M6` are no motion, so `get program_line` stayed in the entry (6) and `wait_line` had no job line to start from; now it starts at the job's first line (`from_line`) and the wait also ends the entry (`EntryReached`, then `Progress` 18 = UI 19, then `ToolWait`). Reproduced before and shown fixed on the simulator (Paused at 18, entering false); Double tests `a_wait_while_the_reported_line_is_still_in_the_entry_*` and `a_wait_before_any_line_moved_*` (the same fix shows the first `T1 M6` of a job at line 7 where it showed 0). F9 (the first Start after the operator's own session released control answered "No control of LinuxCNC"): another session's `set enable` takes control without a word (`get enable` says OFF, `set mode auto` is a NAK, also after that session closed, `set enable` takes it back); the connector enabled only at the link and after a NAK, and a Start the gate refused used up the flag. Now every Start sends `set enable EMCTOO` before its first `set` (never during a run; the `needs_enable` flag is gone); reproduced before, Running after on the simulator; Double test `every_start_takes_control_first_*`. F5/F8 are settled in the spec (S1-C30 `jobs.log`, S1-C42 detail "Not started: No control of LinuxCNC"); F4/F6 are as built for every controller. Not changed: Stop or Pause after another session took control mid-run stay a NAK (S1-C42, never `set enable` during a run).
- **Unverified**: the `M6` wait line (Double only after the fix); the default of `LINEAR_UNITS`; the 5 um arc tolerance and the dialect-words table (`Rules.words`: `mill-smoothie` and `mill-duet` lack coolant words); a real grblHAL banner; a `$30` change on a real controller; another session opening a file between the program check and `set run` (no lock in `linuxcncrsh`); the `G98` return height of the LinuxCNC manual. No mutation check was done.
- **Proposals** (vetoable at the demo): `Dialect::ALL` keeps three controller dialects; canonical jobs only after `ControllerFacts`; a block table that does not fit its job is dropped; the line-map rule (lines the writer adds name 0; a change's lines name the `T<n> M6` block); `Rules.words`; the pause is the dialect's own word; a foreign file's gaps (safe height, tool names, change numbers); `Reason::NotInDialect` and the translation's `Refusal` instead of `TranslateError`; `ControllerInfo.dialect_keys: Some([])` means "no jobs"; `Wait::Other`; the new words ("LinuxCNC is not homed", "Tool n is in the spindle, the job is at tool m", "LinuxCNC did not report how the program ended", "LinuxCNC did not answer after the program was started", "Not received: <words>" and the four fallback words); the app-side wait-line helper; `ClientError::Said`; toolbar Jog and Unlock greyed on LinuxCNC; air assist `M8`/`M9` and the add-on marker `(curvyo addon air <percent>)`.
- **Accepted behaviour changed**: S1-C6 allows 1 um on Generic `G1` lines (the `s1_c6_*` assertion and the shims follow); S1-C43 first move writes every axis (every CNC golden: 86 in `curvyo-cnc-core/tests/fixtures`, 22 in `machine-formats-core/tests/fixtures`, 11 lines in `curvyo-editor-wasm/tests/fixtures/cnc_page_v108_export.nc`, 1 in `cnc_page_v109_pockets.nc`, 5 copies in `curvyo-connector-core/tests/fixtures`); S1-C23's refusal text follows the code on main; 3q0n S10a-C9 widened (LinuxCNC takes Pause, Resume, Start, Continue and job messages), S10a-C1 `can_send` is true for LinuxCNC; a canonical laser job without `$30` is refused; Continue on LinuxCNC refuses an unknown tool and a machine not homed; `Wait` gained a variant (decode-only golden); the reworded sentence in seven `.nc` goldens (S1-C4); an end whose reads failed is interrupted, never Done; the tester's ux 1.2 grep reads label and value apart and the Jog toggle test accepts the LinuxCNC grey (inputs, not assertions of the tester's criteria).
- **Open, not this PR**: `svg_export_property` (item e, bug on main); `restart_line` before a passed tool change in a dialect job (architect M9, `fix/` PR); a LinuxCNC program aborted at its own screen ends as Done (`docs/technical-debt.md`); an older app can send dialect text to a LinuxCNC connector (accepted); bare numbers in the public shape and `units.rs` before tag `v0.1.0`; the header line "Work zero" and multi-tool names (slice 1b); step 7 (`curvyoctl send`) is not built (Frage fssz C); the Simulator checklist of S1-C30 to S1-C34 stays the tester's.
- **Sizes justified**: `hub.rs` 658 lines (the hub's one message route and its turn, a linear match; the settings moved out), `machine/list.rs` 557, `message/mod.rs` 711 (additive wire types), `gcode::write` ~105 lines (one linear emit sequence, moved unchanged), `canonical/block.rs` ~500, `parse` ~100, `raster`, `Reverse::instruction`, `m_block`, `from_spindle_job` over 60 lines (one pass each). `Run::take` and `machine/mod.rs` are under the limits now.
- **`--path` list for the cut** (adrs.md C24): `curvyo-cnc-core/src/gcode/{canned,chords,m6_change,manual_change,pass_starts,rules,text,writer,header,changer_write,setup_change}.rs`, `curvyo-cnc-core/src/gcode/dialects/*.rs`, `curvyo-cnc-core/src/units.rs`, `curvyo-laser-core/src/job_write.rs`, `job_write_addon.rs`, `job_write_grbl.rs`, `machine-formats-core/`. Not listed: `curvyo-cnc-core/src/gcode/mod.rs`. `git log --follow` loses the history of renamed files that are not in this list.
