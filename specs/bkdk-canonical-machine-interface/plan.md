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
- **Sizes justified**: `hub.rs` 658 lines (the hub's one message route and its turn, a linear match; the settings moved out), `machine/list.rs` 557, `message/mod.rs` 711 (additive wire types), `gcode::write` ~105 lines (one linear emit sequence, moved unchanged), `canonical/block.rs` ~500, `canonical/to_cnc.rs` ~525 (one reverse pass; `Unsupported` moved out to `unsupported.rs`), `parse` ~100, `raster`, `Reverse::instruction`, `m_block`, `from_spindle_job` over 60 lines (one pass each). `Run::take` and `machine/mod.rs` are under the limits now.
- **`--path` list for the cut** (adrs.md C24): `curvyo-cnc-core/src/gcode/{canned,chords,m6_change,manual_change,pass_starts,rules,text,writer,header,changer_write,setup_change}.rs`, `curvyo-cnc-core/src/gcode/dialects/*.rs`, `curvyo-cnc-core/src/units.rs`, `curvyo-laser-core/src/job_write.rs`, `job_write_addon.rs`, `job_write_grbl.rs`, `machine-formats-core/`. Not listed: `curvyo-cnc-core/src/gcode/mod.rs`. `git log --follow` loses the history of renamed files that are not in this list.

# Slice 1b: the machine config held by the connector (`adrs.md` C15 to C22, C21 order)

Implementer, 2026-12-25. Slice 1's sections above stay. Each step leaves the full gate green; steps 1 to 4 are invisible (no wire, no UI),
the switch of step 5 comes last (C21).

## Slice 1b, step 1: the config type and the profile pairs (S1b-C1; ADR x7wr decisions 1, 2 and 7)

Affected: `machine-formats-core` (new `gcode/config/`: the type, its two sections, the format rules; serde derive, which ADR g155
decision 1 allows from slice 1b; `serde_json` only as a dev-dependency for the goldens **(Proposal)**: ADR g155 lists `thiserror` and `serde` only, so the architect confirms; the byte form is `serde_json::to_string_pretty` plus one `\n`, which step 2's `-io` writer must match), `curvyo-cnc-core`
(`machine_config.rs`: the `spindle` pair), `curvyo-laser-core` (`machine_config.rs`: the `laser` pair). No new crate, no trait, no wire,
no UI, no record or `format_version` change.

- [x] 1. (S1b-C1) The unit newtypes read and write as numbers (`Serialize`/`Deserialize` in the `mm_unit!` macro, out of range refused with
  the range); `Coord` (a finite mm value), `Xy` and `WorkXy`. Test first: range refusals, `[x, y]` spelling, non-finite refused.
- [x] 2. (S1b-C1) `MachineConfig` with `spindle` (dialect `mill-*` key, header and footer lines, tool-change description of scenarios A to D,
  the probe fields of the manual pause, the changer) and `laser` (dialect `laser-*` key, header and footer lines, the air choice); no maximum,
  no output map, no home first, no peck. Test first: a section's fields exactly (the JSON of a full config), defaults write today's bytes.
- [x] 3. (S1b-C1; x7wr decision 2) The format rules: `format` 1 (`FORMAT_NEWEST`), `MachineConfig::format()`, a reader of formats 1 to N, an unknown field
  refused with its name, a newer format worded "format: 3 was written by a newer version (this one reads 1 to 1)", `ConfigHeader` so the caller can
  read the number before the rest. Test first.
- [x] 4. (S1b-C1) Goldens `tests/fixtures/config/config_v1.json` (full) and `config_v1_stock.json`, `config_v1_laser_marker.json`, `config_v1_empty.json`: read then write gives the same
  bytes; a config that uses no field of a newer format is written at the lowest format that holds it.
- [x] 5. (S1b-C1; x7wr decision 7) `curvyo-cnc-core`: `config_from_profile` and `profile_with_config` for the `spindle` section over every scenario
  A to D, the changer, program lines and every `OutputFormat`; both directions lossless; the page copy (`CncValues`) and the record share them.
- [x] 6. (S1b-C1; x7wr decision 7) `curvyo-laser-core`: the same pair for the `laser` section: dialect, program lines and the air choice
  (`none`, analog, marker), the pump's values of the drive not in use kept.
- [x] 7. Checks: fmt, clippy, nextest of `machine-formats-core`, `curvyo-cnc-core` and `curvyo-laser-core`, doc, wasm32 check of the formats crate.

Step 1 as built (2026-12-25): `gcode::config/` in `machine-formats-core` (type, sections, `check_format`, `ConfigHeader`), goldens in
`tests/fixtures/config/`, tests `s1b_c01_*` in `machine-formats-core/tests/config_bkdk.rs`, `curvyo-cnc-core/tests/machine_config_bkdk.rs` and
`curvyo-laser-core/tests/machine_config_bkdk.rs`. **(Proposal)**: the pairs take `&CncValues` / `&ProfileValues` (record and page copy both), no `facts`
argument (nothing in the section needs it); a Hook drive with no add-on is the air choice `none` and a pump whose choice already equals the config's is
left untouched; `air_assist` (`M8`/`M9`) stays the profile's; the config's JSON spells measure as an externally tagged enum, units as plain numbers
with their range checked at read (`ProbeDistance` 1 to 1 000 mm is a new unit); `Coord` and `Xy` are bare-number wrappers (debt: "bare numbers before v0.1.0").
Open: the dotted-path `InvalidConfig` texts of C18 are step 2's (serde's messages name no path); round trip "over every 3q0n profile golden" is read as the
slice 7 scenarios A to D, the slice 9 changers, program lines, probe fields and all 12 output formats built in code (no profile file golden exists).

Review round (2026-12-25, implementer): applied the architect's must (a line break inside a header or footer line is refused on read with its dotted
path, `spindle.header[1]`), and should 2 to 8: an out-of-range probe distance is held at its bound (`ToolChange::clamped`'s rule) instead of becoming 25 mm,
an unknown output format and the laser's output and add-on id are `unreachable!()` under their invariants, "no air" removes only the pump, a laser section
without `air` reads as no pump, `PlateOnStock.at_mm` is a `WorkXy`, ADR g155 and x7wr carry the notes, `MachineConfig` says the caller reads `ConfigHeader`
first. Also the module docs, the plan's names and the translator note (no `M67` for `laser-grbl`, `adrs.md`).

### Known for the PR (slice 1b, step 1)

- Not verified: the wasm32 build of the formats crate (step 7 of this plan); no UI or wire exists yet.
- **(Proposal)**: a probe distance outside 1 to 1 000 mm is held at the nearest bound when a profile is written to the config; `ProbeDistance` rounds to
  micrometres, so that pair is lossless only on that grid; the probe section is always written (canonical form); `WorkXy` is its own public type.
- Not applied: architect may 11 (`Coord` rounding / `float_roundtrip`) is a note in ADR x7wr decision 3 for step 2 and changes no code now; UX may (frontend maps
  a newer-format refusal by its code, not its text) belongs to the wire and UI steps.
- Accepted behaviour changed: none.


## Slice 1b, step 2: the connector's store, Reset and messages (S1b-C2 to S1b-C7, S1b-C28; adrs.md C15, C16, C18, C21 step 2; ADR x7wr decisions 3, 4 and 6)

Implementer, 2026-12-25. S1b-C8 is not built (Frage 9xh5 C). Affected: `curvyo-connector-core` (new `machine_config.rs`: read raw JSON into the typed config with
dotted paths, the travel and dialect-key rules, the file bytes and `base`; wire: three messages, `ErrorCode::ConfigChanged`, access table, `KNOWN_TYPES`;
`Machine` refuses canonical jobs while the stored config is newer), `curvyo-connector-io` (`machine_config_store.rs`, `hub/machine_config.rs`,
`session/machine_config.rs`, `AdminEvent::MachineConfigSet`, `state_dir::empty` keeps the file), docs (Reset section of the service guide, ADR 0071 list of events).
No new crate. One dependency: `serde_path_to_error` 0.1 in `curvyo-connector-core` (already in `Cargo.lock` through axum; MIT OR Apache-2.0) **(Proposal)**,
because serde names no path. No trait, no UI, no TypeScript, no format change. Wire additions are additive: new goldens only.

- [x] 1. (S1b-C2, S1b-C3, S1b-C5) Wire: `GetMachineConfig`, `SetMachineConfig { config, base }`, `MachineConfig { config?, base? }` (the config is raw JSON on the wire,
  so a newer format or an unknown field reaches the handler and is answered `InvalidConfig` with its path, not a codec `Malformed`); `ErrorCode::ConfigChanged` at the end of
  `ALL`; the three names in `KNOWN_TYPES`; the access table (`GetMachineConfig` any paired client, `SetMachineConfig` an owner's). Test first: goldens
  `messages/get_machine_config.json`, `set_machine_config*.json`, `machine_config*.json`, `errors/codes_bkdk.json`, the access test, the `UnknownType` of an older connector (a type its codec does not know).
- [x] 2. (S1b-C4, S1b-C6) `machine_config::read` (raw JSON to the typed config: the header first, then the typed read with serde's path, the C18 words) and
  `machine_config::check` (positions against the travel the machine knows, safe Z against the Z travel, pockets within 1 mm, the dialect key against the controller's keys).
  Doubtful lines are never refused. Test first, one test per refusal of C18.
- [x] 3. (S1b-C2, S1b-C6) The store: `machine-config.json` as `to_string_pretty` plus `\n`, re-read before the hash is taken, `base` = SHA-256 hex of the bytes, written atomically
  before the answer, a newer file kept untouched. Test first: the bytes, a restart keeps config and base, a newer file is never rewritten.
- [x] 4. (S1b-C2, S1b-C3, S1b-C5, S1b-C6) The hub and the session: Get answers and subscribes, Set checks owner, content, base and file under one lock, answers, pushes to every other
  connection that asked, one `admin.log` line; a stale base is `ConfigChanged` followed by the current `MachineConfig`; a canonical job is refused with "This machine's config needs a newer connector" while the file is newer.
  Test first on the service harness: owner, member, a connection that never asked, two owners.
- [x] 5. (S1b-C28) Reset keeps `machine-config.json` (`state_dir::empty`, the wire `Reset` and `--reset` share it). Test: a Reset, a new setup on the same directory, the same `MachineConfig`.
- [x] 6. Docs (Reset in `docs/guides/connector-service-linux.md`, the event name in ADR 0071), checks: fmt, clippy, nextest of `curvyo-connector-core`, `curvyo-connector-io`,
  and every crate the new variants reach, doc.

Decisions **(Proposal)**: dotted paths name the real JSON fields (`spindle.change.safe_z_mm`, `spindle.change.change_at_mm.x`), which keeps C18's `spindle.change.safe_z` as a prefix; the one
exception is the pocket spacing, worded exactly as C18 (`spindle.changer.pockets.3: within 1 mm of pocket 2`, list indices from 0 like every other path; architect decision 2026-12-25); the travel is the machine's (`Event::Travel`, so LinuxCNC
and GRBL both give it); a `Set` is checked in the order owner, content, newer stored file, `base`; a stored file of a newer format is answered to `Get` as it is and every `Set` is refused with the
format words; a file that is not JSON or breaks a rule of its own format is kept as `machine-config.json.damaged` and the connector starts with none (`admin.log` says so); the caller of a `Set`
gets the answer and no second push; `ErrorCode::ALL` grows from 29 to 30 (the ADR's "27" is stale), and `golden_yccg_d2c.rs` narrows its slice to `28..29`.

Step 2 as built (2026-12-25): core `machine_config.rs` (`read`, `check`, `file_text`, `load`, `stored_newer`), wire in `message/mod.rs`, `reason.rs`, `codec.rs`, `access.rs`;
io `machine_config_store.rs`, `hub/machine_config.rs`, `session/machine_config.rs`, `AdminEvent::MachineConfigSet` and `MachineConfigDropped`, `state_dir::empty`. Tests: `curvyo-connector-core/tests/machine_config_bkdk.rs`
(S1b-C4, C6, the bytes of C2, the machine's refusal), `golden_machine_config_bkdk.rs` (goldens, S1b-C3 access, C5 code, C7), `curvyo-connector-io/tests/machine_config_bkdk.rs` (C2, C3, C4, C5, C6, C28 over the wire),
`state_dir.rs` unit test (C28). New goldens only: `messages/get_machine_config.json`, `set_machine_config.json`, `set_machine_config_first.json`, `machine_config.json`, `machine_config_none.json`,
`error_config_changed.json`, `errors/codes_bkdk.json`. Also **(Proposal)**: a config is canonical when stored (a missing `probe` is written with its defaults, a missing laser `air` as `"none"`), so the
answer can differ from what the owner sent in those fields; a non-object config is refused (serde would read a JSON array as a struct); the travel rules read the job machine's travel (`Machine::travel`), so
they apply to GRBL and LinuxCNC alike once the controller reported one, and not at all before; the `route_mm` points, `pick_z_mm` and a plate on the stock (work coordinates) are not checked against the travel.
Open: S1b-C7's app half (treat `UnknownType` as holding no config) and S1b-C28's button ("not offered again") are the app's, step 4; the older-connector answer is shown with the codec of this build (types it does not know).

### Known for the PR (slice 1b, step 2)

- Review round 2026-12-25 applied: pocket paths are indices from 0 (core test updated); `load` returns `ConfigRefusal`; only a missing file is "no config" (another read error is named in `admin.log`, nothing is moved);
  a queued push goes out before a Get or Set answer; `rebuild` re-applies the newer-config flag (unit test in `hub/machine_config.rs`, with the new getter `Machine::config_newer`, a public read-only addition to the
  core crate for the architect); `set_machine_config` is split into `accept_config` and the write; module docs are one sentence; ADR x7wr, adrs.md C16/C19 and ADR 0071 text corrected; tester's
  `c5_a_stale_base...` reads the follow-up `MachineConfig` it never read (test bug, no assertion weakened).
- Unverified: the Windows and macOS builds of `write_private` and `sync_dir` for the new file (nightly); the `-io` store was only run on Linux.
- For step 3 (the translator): check the dialect key at job time and do not assume `Set` checked positions; `pick_z_mm` (written under `G53`) and `route_mm` are not checked against the travel and need a Z-travel check there.
- Growth of `hub.rs`, `session.rs` and `message/mod.rs` is wiring only (a field, a match arm, a message); the logic sits in the four new modules. No debt entry.
- Not for this PR: `svg_export_property::ac146_ac152_strokes_as_paths` fails on main (text export rounding near 0.0005); it needs a `fix/` branch. Its `.proptest-regressions` change must stay out of this story's commit.
- Open: S1b-C7 app half and the S1b-C28 button (step 4).


## Slice 1b, step 3: translation with the config and `SubmitJob.tools` (S1b-C9 to S1b-C12, S1b-C21, S1b-C26, S1b-C29; adrs.md C12, C15, C21 step 3, C23; ADR x7wr decisions 1 and 5)

Implementer, 2026-12-25. Affected: `machine-formats-core` (`gcode/canonical/`: new `setup.rs` (`Setup`, `ToolEntry`), `plan.rs` (the typed steps of a described change or the changer from the spindle section), `spindle.rs` (the spindle half of `translate.rs`, which was 279 lines and would pass 500 with this step); `write_dialect_with` beside the unchanged `write_dialect`; `Dialect::uses_change_setup` and `has_controller_changer` move here from `curvyo-cnc-core`, whose `OutputFormat` delegates), `curvyo-connector-core` (`SubmitJob.tools`, `Machine::set_machine_config`, `canonize_with`, the job-time check of the section, `Blocks.base`), `curvyo-connector-io` (the hub tells the machine the config at start, after every `Set` and after every rebuild), tests in `curvyo-cnc-core` and `curvyo-laser-core` (the permanent round trip now also sends every golden through a connector that holds the matching config). No new crate, no dependency, no trait, no format change; one wire addition (`tools`, optional).

- [x] 1. (S1b-C11) The translator with no config is today's: `write_dialect` stays and calls the new entry with an empty `Setup`; every slice 1 golden and test passes unedited.
- [x] 2. (S1b-C9) Header and footer lines of the section after the dialect's start-up lines and after the last move, one per row, `{tool}` and `{rpm}` filled for a spindle job and `{s_max}` for a laser job. Test: the program-lines goldens of 3q0n for every mill dialect and `laser-grbl`, `laser-grblhal`, through the connector.
- [x] 3. (S1b-C10) The typed steps of scenarios A to D and the changer from the section (`plan.rs`), written by the existing writer; the pause's probe fields from `section.probe`. Test: the goldens `cnc_{grbl,grblhal,grblm3,grblstm}_toolchange_{a..d}.nc`, `cnc_*_tool_change*.nc` and the changer goldens through the connector, byte for byte; a cnc-core test that `plan.rs` makes the plan `plan::described` and `plan::changer` make.
- [x] 4. (S1b-C10) `SubmitJob.tools` on the wire (additive; golden): number, name, description, rpm; the table names the header's tool lines and the change pauses. Test: wire golden, the round trip.
- [x] 5. (S1b-C21) A laser `S` is scaled with the controller's `$30` (goldens for 1000 and 255); the air choice is `M67` only on `laser-grblhal`, markers on both. Test: connector goldens, `laser-grbl` with `analog` writes no `M67`.
- [~] 6. (S1b-C12) Two owners: a `Set` by one is pushed to the machine of the hub and the next job is translated with the new line; the second owner's write on the old `base` is `ConfigChanged` (step 2 built the refusal). Built: the hub tells the machine after start, `Set` and rebuild (`ConfigState::tell`). Open: no test over the service that a job after a `Set` uses the new line (the two-owner push and stale `base` are the tester's `machine_config_bkdk`); the core side is S1b-C29's test.
- [x] 7. (S1b-C29) A held job keeps its translation when the config changes. Test: hold, `Set`, start, the streamed text is the held text.
- [~] 8. (S1b-C26) A described tool-change job interrupted at every output line: the entry Continue proposes equals the dialect-text job's (the S1-C24 check, with the config). Test: `translate_config_bkdk.rs` (every line interrupted; a stop in a change is a stop at it or the entry after the measured new tool). Open: not compared line by line with a dialect-text job plus `SubmitChangePlan`.
- [x] 9. The job-time check of the section: the dialect key against the controller's keys, the positions, the route points and the pick heights against the travel (step 2 left the last two unchecked), every tool of the job in a pocket, a changer the dialect can write. Test: one refusal per case, with its words.

Decisions **(Proposal)**:
- `SubmitJob.tools` carries `name` as well as `description` (ADR x7wr decision 5 and the spec name `{ number, description?, rpm? }`): the goldens print two texts, `(T2: Flat 3.175 mm, 2 flutes)` in the header (the description) and `Tool change: T2 Flat 3.175 mm` in the pause (the name), and one string cannot be both. A tool the table does not list is named `T<n>`.
- The table's `rpm` is accepted and not used: the program's own `M3 S` words decide what is written, so a table that disagrees can never write another speed.
- A plate on the workpiece (scenario D) with no touch point in the config is refused ("a plate on the workpiece needs its touch point in the machine config", on the line of the first change): the stock's centre is job data the connector never gets. The goldens `_d` are proved with a config whose `at_mm` is that centre. **Superseded by the r4q1 section (no fallback, 2026-12-26).**
- A changer's per-change raise (S9-C4) is job data too; the connector writes the config's safe Z. The app's check of a keep-out stays in the app (S1b-C22). **Superseded by the r4q1 section (no fallback, 2026-12-26).**
- `{s_max}` stays as typed in a spindle job's lines: 3q0n S3-C6's golden says so, and S1b-C9's "`{s_max}` replaced" is read for a laser job, which has a maximum.
- The change height and the spin-up are not in the config (ADR x7wr decision 1): a canonical job gets 30 mm (or the safe height) and 3 s, so Send and Export differ where the profile changed them. The round trip only compares where they are the defaults. **Superseded by the r4q1 section (no fallback, 2026-12-26).**
- The block table records the `base` of the config held at assembly, also when the config has no section for the job's mode.
- A translated text with a byte outside printable ASCII (a header line typed with one) is refused `NotAscii`, as dialect text is.

### Review round of step 3 (2026-12-25)

Applied: the laser refusal reads "The controller reports no S maximum" (S1b-C21, ux-notes; slice 1's two tests that pinned the old words and adrs.md C18 follow); a macro changer wins over a description (`plan.rs` returns no plan, test `s1b_c10_a_changer_macro_wins_over_a_description...`); a stored file that names a dialect key this connector does not know is held (`Held.unreadable`, not moved aside) and the machine refuses canonical jobs with "This machine needs a newer connector" (S1b-C23); the changer-vs-dialect rules are checked on a `Set` too (`spindle.changer.path: ...`); the laser air marker is checked against the connector's add-ons when the job is taken (`Machine::set_addons`, told by the hub at start, after every config change and every rebuild); `ToolEntry` has a `ToolNo` and no `rpm`; position refusals read `...at_mm.x` and `route_mm.2.y` (one notation, adrs.md); `canonize_with` and `take` are under 60 lines again; the doc claim about the two copies of the change sequence is corrected; adrs.md C18 and ux-notes list the new words.

### Tasks added for the next steps (app, not built here)

- [ ] 4a. (S1b-C21, ux-notes 290) Send is greyed in place with "The controller reports no S maximum" for a laser job on a controller that reports none (the app reads it from the facts the connector sends).
- [ ] 4b. (S1b-C23) The app refuses a stored section the connector cannot read before Send with "This machine needs a newer connector" (the connector's refusal is the backstop, built).

### Known for the PR (slice 1b, step 3)

- **Ask the customer before step 5 (CLAUDE.md §3, architect must 3)**, three behaviour differences between Send and Export that a canonical job gets with the config: (1) a change's raise over a fixture (S9-C4) is job data and is dropped, so a change route can cross the fixture the maker raised it for; (2) the spin-up (3 s) and the change height (30 mm or the safe Z) are not in the config, so Send writes the defaults where the profile changed them; (3) a plate on the workpiece (scenario D) is refused without a touch point and Move never stores one. Defaults if unanswered: record them in the PR description, keep the refusals. **Superseded by the r4q1 section (no fallback, 2026-12-26).**
- **Tester's test left failing** (`acceptance_bkdk_s1b_3_tester.rs`, `refusals_a_dialect_key_the_controller_lacks_and_an_unknown_key`): its helper stores `mill-future` through `machine_config::read`, which refuses an unknown key (S1b-C6), so the half about the unknown key cannot be set up. The behaviour it asks for is built (file held, "This machine needs a newer connector", tests `a_stored_dialect_key_the_connector_does_not_know...` in the hub and `s1b_c23_a_config_this_connector_cannot_read...` in the core); the tester restates the setup with `set_config_unreadable(true)`.
- **Proposals**: the config refusals at Send lead with the field path (ux-notes); the new texts of adrs.md C18; `SubmitJob.tools` has `name`; `{s_max}` stays as typed in spindle lines (the product owner restates S1b-C9); `NotAscii` has no line.
- **Debt**: two copies of the change sequence (`machine-formats-core` `plan.rs` and `curvyo-cnc-core` `gcode/plan.rs`); the round trip compares bytes for every job, including a raise, a profile change height or spin-up and the stock centre (E6 to E8), so a divergence is caught. Retire when `curvyo-cnc-core` writes through the formats crate.
- **Open for the product owner**: the header line "Work zero: front left corner of the page" is still written into canonical jobs (every CNC golden carries it, S1b-C20 wants byte equality); the neutral wording the spec promised for slice 1b conflicts with that.
- **Not applied (may)**: passing the tool table to `submit` instead of `announced_tools` (a signature change through four functions for no behaviour); the two public `Held` types (different crates' modules, renaming is a separate refactor); the module docs of `setup.rs` and `spindle.rs` with "and" (reworded below only where it was one line); the empty change block of the let-else in `plan.rs` (unreachable after `check_tools`, the invariant is commented); the virtual-GRBL drive of the S1b-C26 test (tester's).
- **Size**: `machine/mod.rs` is 556 lines (549 before this step; the file is the machine's state, one field group added); splitting it is a refactorer's move, not this story's.
- Not verified: tester gaps unchanged (C10 byte goldens through the connector for every dialect, C12 hub wiring of a job after `Set`, C21 grblHAL `M67` on a real controller, C26 `SubmitChangePlan` comparison, job-time travel checks over the service).

## Slice 1b, step 4: the app's copy of the config, the Setup row and Move (S1b-C13 to S1b-C19, S1b-C22 to S1b-C24, S1b-C27; adrs.md C21 step 4, C22; Fragen vg4t B, 0wpc B, hcqq B, 9xh5 C)

Implementer, 2026-12-25. Affected: `curvyo-connector-core` (`machine_db::default_key`), `curvyo-connector-io` (`watch.rs` asks `GetMachineConfig`; `Connection::machine_config_call`), `curvyo-app` (`WatchView::MachineConfig`, command `connector_machine_config_command`), `curvyo-editor-wasm` (`session/machines/config_link/`: the link, the routing of rows, the block, Move, the view; Export grey; wasm exports), frontend wiring. Jobs are still sent as dialect text (step 5 switches).

- [x] 1. (S1b-C24) The database's default key per controller (`machine_db::default_key`); a machine made from the database starts at it. Test: cnc-core and laser-core `machine_config_bkdk` iterate every entry.
- [x] 2. (S1b-C13) The link holds what the connector said once per connection; an equal copy changes nothing, a push replaces the copy (own write returns twice, idempotent). Test: `config_link` `s1b_c13_*`.
- [x] 3. (S1b-C19) A differing copy: the owner gets the block and the copy stays; "Keep the connector's" takes it; a member takes it silently. Test: `s1b_c19_*`.
- [x] 4. (S1b-C14, S1b-C15, S1b-C27) Rows of ux-notes 2.1 on a moved connected machine are a `SetMachineConfig` and no History step; undo passes over such steps; offline edits are History steps as today. Test: `s1b_c14_*`, `s1b_c15_*`, `s1b_c27_*`.
- [x] 5. (S1b-C16, S1b-C17) Offer "Update n pages" after a taken config. Test: `s1b_c16/c17_*`.
- [x] 6. (S1b-C18) Move: plan JSON, keeps the other mode's section, unsupported greyed, member refused. Test: `s1b_c18_*`; app command test over `RunningServer` (`null` base, stale base).
- [x] 7. (S1b-C23) A newer format or an unreadable key locks the rows ("Needs a newer Curvyo to edit") and greys Export with "This machine needs a newer Curvyo". Test: `s1b_c23_*`.
- [x] 8. Watcher asks `GetMachineConfig` after the two earlier asks; an older connector's `UnknownType` is `MachineConfigUnsupported`. Test: `watch.rs` unit tests.
- [~] 9. (S1b-C22) The route checks run in the app on the page copy before Send and Export, as before; the copy is what Send writes in this step. Not new code; no new test.

Decisions **(Proposal)**:
- `curvyo-editor-wasm` gets a direct edge to `machine-formats-core` (the config types); no new crate.
- `default_key` has no entry for controllers without a dialect key (redline, buildbotics, carbide-motion): no key is invented.
- Write failures show under the Setup row, not per field.

### Known for the PR (slice 1b, step 4)

- Deferred to step 5: tasks 4a and 4b (Send greys "no S maximum" and "needs a newer connector"); the connector still takes dialect text.
- Built after the tester and the two reviews (2026-12-25): one `is_moved` for the undo (needs the section held; a member's undo passes over too); an edit that leaves the connector's section unchanged goes to the record; the copy and `base` come from the watcher's push only (the write answer sets the write state), one write in flight per machine with the next edit queued behind a stored one and dropped after any refusal; typed `ConfigWrite::Refused(ErrorCode)` across the crate edge; refusal causes (member, block, newer) instead of an empty message; Move busy, named, focus to Test connection, failure line as an alert that survives a dropped connection; the block as a named group with `dl` rows and "Keep <connector>'s setup"; the app waits for the role before taking the first answer (a member must not take silently by default).
- Not built, open for the lead or UX: the member look and `aria-readonly`/`aria-description` on the locked rows in the Machine pane, the field-level refusal look (ux-notes 2.4; the write failure still shows under the Setup row, the plan's Proposal, which the UX review rejects), the Set up tab's step line, the Setup row placement after Key in the trust block, the Program heading "<connector> · n", the "Not taken by <connector>" rows (2.6), the row-name wording of an invalid config (the connector's words with the field path pass through), the failure of an edit after a dropped connection (the link and its write state are gone with it), the failure kept across a remount.
- Not applied (architect): item 10 (`machine_db::default_key` and `OutputFormat::from_database_key` are in crates that must not depend on each other; the cnc/laser `machine_config_bkdk` tests compare them per database entry); item 11 (C22 stays `[~]`: not new code, a test of the unchanged route checks is the tester's); item 4 (step-3 test helper, the step-3 owner).
- An edit queued behind a stored write waits for its push; if the push never comes it stays queued until the connection ends.
- Known red: `acceptance_bkdk_s1b_3_tester.rs` `refusals_a_dialect_key_the_controller_lacks_and_an_unknown_key` (step 3, see above).

## Slice 1b, step 5 and 6: the switch and the notes (S1b-C20, S1b-C30, S1b-C31, S1b-C25, S1b-C21 4a, S1b-C23 4b; adrs.md C17, C21 steps 5 and 6, C22)

Implementer, 2026-12-25. Affected: `machine-formats-core` (`from_spindle_job_mapped`: the block each move starts), `curvyo-cnc-core` (`canonical_job_mapped`), `curvyo-connector-core` (`job_send.rs`: `job_messages_with_tools`, `canonical_lead`; `Formats` read by the clients), `curvyo-connector-io` (`Greeting.formats`; the tools reach `SubmitJob`), `curvyo-app` (`SendArgs.tools`; Send job... classifies the file), `curvyo-editor-wasm` (the session decides canonical text; exports), frontend wiring (tools, the cloud path), `docs/`. No new crate, no dependency, no trait, no format change, no project-file change.

- [x] 1. (S1b-C30, S1b-C31) One classifier `canonical_lead(text)` in `curvyo-connector-core`: the first line that is not blank and not `%` begins with `(curvyo canonical` gives the E1 version (or none when the word after it is no number); any other file is plain. Test: unit tests for blank and `%` lines first, an E1 line further down (plain), a comment `(curvyo ...)` that is not the E1 word, the version read.
- [x] 2. (S1b-C30) The clients read `Welcome.formats`: `Greeting.formats`; Send job... on the app host sends an E1 file as `rs274ngc` (mode from the file, the connector decides), refuses locally with the two words of ux-notes 1.4 when `formats.canonical` lacks the version or is absent, never as `gcode`; every other file as before. Test: `curvyo-app` and `curvyo-connector-io` tests over `RunningServer`; `hello_mill.ngc` against the virtual GRBL's `mill-grbl` golden bytes.
- [x] 3. (S1b-C30) The cloud path of Send job... (the browser build's transport) classifies with the same function (wasm export) and refuses the same way. Test: frontend `connectorTransport` test.
- [x] 4. (S1b-C20) `SubmitJob.tools` reaches the wire from the app: `job_messages_with_tools` (additive; `job_messages` stays), `send_measured`, `send_tracked_measured`, `SendArgs.tools`, the wasm `machine_job_messages`. Test: a golden of the message through `RunningServer`, the cloud `jobMessages` test.
- [x] 5. (S1b-C20) A CNC page whose machine is moved sends canonical text, the tools and no change plan; the map names the canonical blocks of each pass; the dialect text the connector will stream (Export's bytes, from the copy) is the text the guide reads for "Paused at line n". Test: `curvyo-editor-wasm` session tests: the bytes are canonical, a `Machine` holding `config_from_profile(page)` translates them to `cnc_export()`'s bytes, its mapped `JobMap` equals today's dialect-text map.
- [x] 6. (S1b-C20) A laser page whose machine is moved sends canonical text. Test: same, through a `Machine` with `$30` equal to the page's maximum power.
- [x] 7. (S1b-C20) The gating stays on the page's shape (G-code and mode); only the wire dialect changes. A machine that is not moved, an unreadable stored section or a connector without canonical capability sends dialect text from the copy as today. Test: one per case.
- [x] 8. (S1b-C21 4a, S1b-C23 4b) Send greyed in place with "The controller reports no S maximum" for a laser job on a controller that reports none, and with "This machine needs a newer connector" for a stored key the connector does not know. Test: session tests.
- [x] 9. (S1b-C25) The project file is untouched: no `format_version` and no feature change; every project round-trip test passes without edits. Test: the `curvyo-document-core` project tests and `git diff --stat` over the format files.
- [x] 10. (S1b-C25, C22) Notes in specs 3q0n and ADRs hg07, 5r7c, qyhc (the copy of a moved machine), 0039 and 0098 (R4's offer also follows a taken config); the guides; `docs/technical-debt.md`; `python3 scripts/check_docs.py`.

Decisions **(Proposal)**:
- "Moved" for the send is: the connector holds the section of the job's mode, whether or not the block of S1b-C19 stands (the connector translates with what it holds, so what Send writes is the connector's config; the block shows the difference).
- No job falls back to dialect text for a moved machine (Fragen r4q1 and ndek, the customer 2026-12-26: "That should not exist; if it cannot be expressed canonically we need a fitting extension"). The five jobs that used to fall back go canonical 2: a change raised over a fixture (E6), a profile change height or spin-up that is not the default (the spindle section's `change_height_mm` and `spin_up_s`), a plate on the workpiece without a touch point (E7), a laser job that homes first (E8) and a laser job with reference marks (the marks' lines are named in canonical lines). S1b-C32 to S1b-C36.

**Known for the PR (step 5 and 6):** the three Send/Export differences of step 3 (fixture raise dropped, spin-up and change height defaults, plate scenario D refused without a touch point) were not put to the customer; the defaults stand. The LinuxCNC simulator half of S1b-C20 is not run (Simulator). `acceptance_bkdk_s1b_3_tester::refusals_a_dialect_key_the_controller_lacks_and_an_unknown_key` stays red (tester's, untouched). Cloud `sendFile` check and the `tools` param have no frontend test yet. **Superseded by the r4q1 section (no fallback, 2026-12-26).**

### Review round of step 5 and 6 (2026-12-25)

Applied: a laser E1 line on a spindle controller (or the reverse) is refused `ModeMismatch` before the body is read (`mode_first` in `intake.rs`; the tester's test now passes, a fault of the E1 line itself keeps its words); the page's Send on a moved machine checks the copy's key when the job falls back to the copy's dialect text (S1b-C24, test `s1b_c24_a_fallback_job_...`); the lines the guide reads (`sent`) are kept only when the page's copy says what the connector holds, else none (after "Keep the connector's" the page copy still differs until "Update pages", UX 2.10) (S1b-C22 B, test `s1b_c22_a_copy_that_differs_...`; the guide `connector-without-a-machine.md` says so); the cloud `JobRejected.detail.text` reaches the operator (`connectorTransport.ts`); the change height and spin-up defaults are the cnc-core constants (`DEFAULT_CHANGE_HEIGHT_MM`, `DEFAULT_SPIN_UP_S`) and a golden proves a one-tool job with other values round-trips (`canonical_one_tool_bkdk.rs`); the Send job... golden is compared in full (`send_file_bkdk_s1b.rs`); 3q0n note and the notes of hg07, 5r7c and qyhc say what adrs.md C21 asks; spec G81 for the hello_mill golden (tester F3); ux-notes 2.6 states the order of the two Send causes; the `canonical_lead` doc says "literal prefix".

Not applied: (7) `fileCheck` required in the cloud transport: the tester's test `S1b-C31 the default when no check is wired is plain` pins the default, the lead decides between the two; (8) `from_spindle_job` is folded into `from_spindle_job_mapped` (no caller); folding `job_messages`, `job_texts`, `canonical_job` into the new versions is not: tester and integration tests call them (a signature change through ~15 test files for no behaviour), debt row; (9) no test of `hello_mill` against `mill-linuxcnc` is missing, the tester's `c30_hello_mill_translated_for_linuxcnc...` covers it, and no CNC send-path test against 3q0n goldens S3-C1/S3-C3/S7-C2 was added (the round trip to Export's bytes is what the existing session test compares); (10) the split of `send_job` (68 lines) and `connector_send.rs` (655 lines) is justified in the PR as one sequence each, a refactorer's move; (11), (13), (14) may: not applied. (6) is the product owner's: S1b-C20 names only the first hole for drill continue and the fallback cases narrow it; restate it or put it on the demo veto list. UX 3 (fallback cases are invisible to the operator, options A keep, B refuse, C send canonical and drop) is the customer's question; default A stands.

Tester's `acceptance_bkdk_s1b_3_tester::refusals_a_dialect_key_...` stays red, untouched: its setup stores `mill-future` through `machine_config::read`, which refuses an unknown key (S1b-C6), against the step-3 decision that such a file is held. The tester restates it with `set_config_unreadable(true)` or the lead moves it to its own fix.

**Known for the PR (review round of step 5 and 6):**
- **(Proposal)** F2: a file whose E1 line names another mode than the controller's is refused `ModeMismatch` before its body is read; the spec is silent on the precedence, the tester asked the lead. The product owner adds it to S1b-C30.
- **Superseded by the r4q1 section (no fallback, 2026-12-26):** `cnc_send_cause` now builds the whole job (G-code, map, canonical text) when a moved machine's section key is taken but the copy's key is not, to know whether the job falls back; Send generates twice then. Not measured; only on that rare path.
- Should 5's golden covers a one-tool job with a probe, a change height of 47 mm and a 9 s spin-up; a one-tool job with a changer is not covered.
- The ux-notes 2.6 line on the order of the two Send causes is the implementer's wording, for UX to confirm. The laser fallback (homing, marks) is not checked with the copy's key, as before. **Superseded by the r4q1 section: there is no fallback any more; a moved machine's job always goes canonical.**
- `rm -rf target/debug/incremental` freed 81 GB when the disk was full (a cache, it rebuilds).

### Closing round (slice 1b, 2026-12-26)

Built after the architect, UX and coverage reviews of the five wip commits and the product owner's edits of the spec (kept; scenario D
and the greyed-Send list there were changed where the architect's should 5 and must 1 and 2 needed it, marked "closing round" in the
spec).

**Applied.**
- Architect must 1 and 2 (default A of the pending customer question "Send while this page's copy differs from the connector's
  setup"; Frage ndek): Send is greyed "Reading the connector's setup" while a connector that announced dialect
  keys has not answered `GetMachineConfig`, "Saving the connector's setup" while a config write is on its way or queued, and "Update
  this page to the connector's setup" while the page's copy differs from the connector's section (CNC `cnc_send_cause`, laser
  `laser_canonical_cause`; `config_link/send.rs`). The causes are static strings (the connector's name is not in them, a
  **Proposal**). The cloud transport asks `GetMachineConfig` on a watched connection that announced canonical versions or dialect
  keys and emits the answer as the LAN does (`connectorTransport.ts`). An app before slice 1b is named in the spec.
- Architect must 3: the tester's red test restated with `set_config_unreadable(true)` (the one allowed tester edit, assertions
  untouched).
- Architect must 4: `canonize`, `write_dialect`, `job_messages`, `job_texts`, `canonical_job` are the former `_with`/`_mapped` forms
  (callers pass `Held::default()`, `Setup::default()`, `&[]`, `""`, `.0`). This touched call sites of tester files
  (`acceptance_bkdk_s1_step3_tester`, `acceptance_bkdk_s1_step4_tester`, `acceptance_bkdk_s1b_5_tester`) by arity only; no assertion
  changed.
- Architect should 5 (scenario D falls back for more than one tool when the touch point is the stock's centre; spec paragraph
  changed, **the product owner confirms**), 7 (a push that adds the mode's section to a connection that saw none is a first answer),
  8 (fallback tests: change height, spin-up, scenario D, laser homing, laser marks; the two defaults are defined once in
  `machine-formats-core` `change_steps.rs` and re-exported by `curvyo-cnc-core`, still `f64`), 6 (Send greyed while a write is on its
  way), 10 (a stored file with a readable header and a value this release refuses is held `unreadable`, never moved to `.damaged`),
  11 (the canonical block of `cnc_written` is `canonical_for_send`; `tell_machine_addons` moved to `hub/machine_config.rs`;
  `serde_path_to_error` is a workspace dependency).
- UX must 1 (`config_lock`: `ProgramView.locked`, `MachineFieldView.locked`, `aria-description` on the locked rows, the Program group
  is not editable while locked), 2 for the Program group (the typed text kept while the write is on its way or refused, `readOnly`,
  `aria-busy`, `aria-invalid`, the sentence under the field), 5 (Program heading from the session), 8 (a write that was on its way
  when the connection dropped becomes `Lost`, a late answer is ignored, `machine_config_write_json` outlives the link), 9 (the Move
  failure line is built from the session's write), the block rows (`this Curvyo x · workshop-pi y`, leaf rows in 2.1 order, equal
  counts show the first line that differs), the persistent polite region, and the ux-notes edits 3, 4, 6, 7 and the Keep label.
- Coverage gaps 1 (partly: the connector takes every scenario golden A to D of the four GRBL dialects and a changer job; a ledger per
  test thread counts taken and skipped), 3 (a job sent after a second store streams the second header, over the service), 7 (every
  dialect writes the maker's lines and nothing else), 8 (changer), and the fallback tests above.

**Not applied.** Each with its reason.
- Architect should 9 (`formats.version` equal): `Welcome.formats` is not plumbed through the LAN host into the link store; the guide
  lines are information, not a line sent. For the architect.
- Architect should 6's `SubmitJob.config_base` backstop: a wire change, for the architect.
- Architect should 11: the cloud `fileCheck` stays optional because the tester's test pins the default (the lead decides);
  `machine/mod.rs` (565 lines) is justified in the PR.
- Architect may (one `Held` rename, one enum for the three setters, module docs with "and", duplicate "needs a newer connector"
  strings, laser Send greyed for no S max on a fallback job).
- UX must 2 for entry fields (`FieldView`): only the refusal sentence is shown; the kept draft, `readOnly`, `aria-busy` and the 3 s
  alert of `changed` need `EntryField` to take a draft from outside. UX should "async Set up failure" in `ToolChangeSteps`, the §5
  design-system rows (the UX engineer's own docs task).
- Coverage (mandatory ones, not written): 2 (C26 through the virtual GRBL: `s1b_c26_a_job_with_a_described_change_is_interrupted_...`
  asserts more than five offered entries, so it is not vacuous, but the virtual GRBL drive and the three spike fixtures are not
  done), 5 (C22: with the copy equal to the section the route checks are the unchanged ones; no new test), 10 (C29 progress and
  "Interrupted at line n" after a config change), 14 (cloud `tools` reach `jobMessages`), gap 1's 3q0n goldens S3-C1, S3-C3, S7-C2
  through `Machine::handle` and the LinuxCNC half. Gap 4 already existed (`s1b_c21_an_analog_pump_is_m67_on_laser_grblhal...`).
  Gaps 6, 9, 11, 12, 13 (UI-level) are not written. 15: `git diff` shows no `format_version` change.

(The final list of slice 1b is at the end of this file, under closing round 4.)

### Closing round 2 (slice 1b, 2026-12-26)

Tester verdict: gate PASS, criteria PARTIAL. Fixed:
- C9 laser: the footer assertion is now `ends_with("\n255\n")` and no `{s_max}` is left anywhere (an unreplaced footer fails).
- C21: `$30 = 1000` is a full golden, `raster_grey_m4.laser-grbl.s1000.gcode` (connector-core fixtures), compared byte for byte like 255.
- C20 fallbacks: change height 45, spin-up 7 s and scenario D without a touch point assert that the sent bytes equal Export's bytes; the
  default two-tool canonical job asserts that the connector's translation equals Export's text.

Open, stated in the PR (not built): C20 and C26 are not streamed to the virtual GRBL for a moved machine; C30 LinuxCNC half is Simulator,
not run; scenario D change and the pending question "Send while the copy differs" (Frage ndek; built default A); `fileCheck`
optional (lead); architect should 9 and `config_base`; coverage gaps 2, 5, 6, 9 to 14 and the 3q0n goldens S3-C1, S3-C3, S7-C2.

### Closing round 3 (slice 1b, 2026-12-26)

Tester verdict after round 2: gate PASS, criteria PARTIAL (C9 laser half, C12, C26, C31). No product finding; tests only.
- C9 laser: the whole translated program is compared with a golden, `raster_grey_m4.laser-grbl.s255.header_footer.gcode`
  (the s255 golden plus the filled header line after `G17` and the filled footer `255` at the end; checked by `diff` against the
  s255 golden). The tester's `ends_with` and no-`{s_max}` assertions stay.
- C12: the whole wire after a second store is compared: `$I`, `$$`, then the `mill-grbl` golden's streamed lines with B's `G4P0.2`
  after `G21 G90 G17 G94`; the `G4P0.1` assertion stays.
- C31: the whole wire of the plain file is `$I`, `$$`, `G21`, `G0Z5`, `M5` (nothing added), instead of one 3-line window.
- C26 stays open: a virtual-GRBL drive was tried (`GrblBench`, described plate-less change, stop in the first pass, Continue). A stop
  before the first pass start offers no entry point (`restart_line` 1, "Starts at the head position"), and `ContinueJob` at line 1
  was refused without a message the bench shows; the bench needs a way to read the machine's answer first. The test was not kept.

### Closing round 4 (slice 1b, 2026-12-26)

The UX engineer's list of 2026-12-26 and the tester's open items, built; the lead's decisions applied.

**Built.**
- UX (a): the Set up steps of tool change and changer read the config link. `machine_change_view_json` carries `lock` (the rows'
  words) and `write` (the last write of the keys `tool_change` and `changer`); Next is not armed while the machine is locked, is
  busy while the write is on its way, a moved machine keeps its answers until the connector answered (a refusal keeps them), and
  the failure ("Changed by another owner. Nothing was stored.", the connector's words, "Not saved: Connection lost") stands in an
  alert line under the last step's actions (`useToolChangeSetup`, `ToolChangeSteps`; tests `round4_tests.rs`, `bkdk_s1b_closing4.test.ts`).
- UX (b): the Output format pick (and every pick) shows the connector's refusal under it (`MachineBody` `FieldView`).
- UX (c): Machines tab entry fields keep the typed text while the write is on its way or refused, are `readOnly` and `aria-busy`
  while it is on its way and `aria-invalid` after a refusal; `EntryField` takes `busy` and `keep` and the outcome `"pending"`. The
  field waits for the push of a stored write as for the write itself (`machine_config_write_json` says `writing` until the push
  arrived, `awaiting_key` in the link), so the old text does not flash back.
- UX (d): "Changed by another owner" and "Not saved: Connection lost" end after 3 s (`useWriteAlert`, `writeAlert`); a refusal of the
  connector stays until the next write. The typed text stays after "changed".
- UX (e), (f): the block is in the inline form frame, rows wrap in the `cac8` look with the spoken sentence `sr-only`; the "Needs a
  newer Curvyo to edit" line has `Info` 12 px. `docs/design-system.md` rows "Connector setup row" and "Rows the connector holds" say it.
- UX (g): while the block stands Send's cause is "Keep the connector's setup first" (**Proposal**); "Update this page to the
  connector's setup" stays for after Keep or a push.
- UX (h): one order of Send's causes for CNC and laser: waiting (Reading, Saving), the S maximum, the key, the copy
  (`config_wait_cause`, `config_copy_cause`; tests `s1b_c20_the_send_causes_of_a_cnc_page_come_in_one_order`, `s1b_c21_..._laser_page_...`).
  ux-notes 2.1 states it.
- S1b-C26 through the virtual GRBL (`grbl_continue_bkdk_s1b.rs`): the two-tool job of the S1-C24 check, placed inside the simulator's
  travel, with a described plate change (G53 moves, probe), canonical and as the dialect text the connector translates it to, is run and
  stopped after every output line; the offers are the same, and a stop in a change is a stop at it. **Cause of "the bench could not
  read the answer to ContinueJob at line 1":** the product carries the reason (`Error WrongState "Starts at the head position"`; read in
  the core and the bench, and `curvyo-app` `connector_restart::answer` turns a WrongState message into the refusal's cause; not run
  through a real service); `Bench::record` kept only statuses, so the answer was lost in the bench. The
  bench now keeps every answer (`Bench::answers`) and the test reads the refusal. The simulator also took `G10 L20 P0` for an
  error, which GRBL 1.1 accepts (P0 is the active system): fixed in the simulator. No product bug.
- S1b-C9: one whole-program golden per mill dialect that takes jobs, `hello_mill.<key>.header_footer.gcode` for `mill-grbl`,
  `mill-grblm3`, `mill-grblstm`, `mill-grblhal` (the filter-based check is replaced; the laser half keeps its golden).
- S1b-C20/C30: the hello_mill wire compare starts at the first byte (`\u{18}$I`, `$$`, then the golden), as the C12 test.
- `fileCheck` of the cloud transport is required (an E1 file never goes as G-code by default). The tester's test "S1b-C31 the
  default when no check is wired is plain" is changed to the required form with the lead's allowance; two older transport tests
  pass a plain check.
- Architect should 9 (guide lines kept only when `Welcome.formats` version equals this build's): about 100 lines over four
  places, so a debt row (`docs/technical-debt.md`, "The guide lines ... without comparing the formats version").

**Closing round 5 (UX must, tester's unproven criteria).**
- UX must (a): the last Set up step of a moved machine stays current until the connector stored the description. `useToolChangeSetup`
  exposes `moved` and `stage` (`idle`, `waiting`, `stored`, `failed`; the pure `nextStoreStage` in `machineConfigLink.ts`);
  `ToolChangeStep` keeps the key or click of its Next and calls `onDone` only when the stage turns `stored`. A refusal, "Changed by another
  owner" or a lost connection leaves the step open with the failure line and the kept answers; a second Next writes again.
  Tests: `nextStoreStage` cases in `bkdk_s1b_closing4.test.ts` (the hook and the step are not run in a browser).
- S1b-C26 (`grbl_continue_bkdk_s1b.rs`): every line is judged (the lines reached are exactly 1..=last line, each compared or a stop in a change; the
  earlier allowance of three unreached trailing lines was not needed and is removed); inside a change the restart is at or before the change and not before the dialect job's own
  restart line (the dialect restarts at the pass start; the canonical job at the change); the continue test follows the same stop on the
  dialect bench and compares the bytes the controller gets after Continue (the rebuilt state and the rest). File runtime about 1 s.
- S1b-C20 wire (`send_file_bkdk_s1b.rs`): a stored plate description over the service: the wire is the core's translation line by line
  up to the probe (`G53` moves, `G91 G38.2`); the virtual controller has no plate, so the probe alarms and the connector resets it.
- S1b-C31 cloud: `cloud_job_path_de_yccg.test.ts` sends an E1 file through `createCloudTransport` with a canonical check (SubmitJob
  `rs274ngc`), a refused one (no message, `NotCanonical` with the words) and a plain one (`gcode`).
- UX must (b): a failed write carries `at_ms` (`Write`, `WriteView`; set from `now_ms` in `machine_config_answer` and in
  `connector_config_lost(id, now_ms)`, which `takeConfigs` gives); `useWriteAlert` measures the 3 s from it with no mount-time stamp, so
  a remount neither shows the alert again nor announces it. Test: `s1b_c14_a_timed_failure_carries_the_time_of_its_answer`.
- UX should: the Next cause while writing is "Saving the connector's setup", a locked Next has the greyed two-line tooltip ("Next" / cause);
  the row name `dt` of the block is `aria-hidden` (spoken once); the Output format pick has `aria-describedby` on its refusal line and
  `aria-invalid` while it stands (`InlinePickList` takes `describedBy` and `invalid`). Source only, not run in a browser.
- Tester (a) S1b-C26 core test `c26_a_described_change_job_...`: it was green and not vacuous (56 of 56 stops list a restart row, equal on both
  sides; restarts past the head are counted). Neither side is sent a `SubmitJobMap` on purpose (the passes are the app's canonical lines);
  the map-fed comparison with in-change restarts differing on purpose is `grbl_continue_bkdk_s1b.rs`. A comment says so.
- Tester (c) S1b-C9: the goldens loop over the mill keys of `dialect_keys` for GRBL and grblHAL (four: `mill-grbl`, `mill-grblm3`,
  `mill-grblstm`, `mill-grblhal`), one file each (equal bytes where the writer gives them), and assert the looped keys equal the table's.
- Not done: the air wire (an analog or marker pump needs a laser simulator with
  add-ons, not in the service bench); the app's `connector_restart::answer` through a real service; the other review items stay in
  the list below.

### Known for the PR (final, slice 1b)

One list, complete.

- **Demo changes (accepted behaviour changed):** Send is greyed (was enabled) for a differing copy, a config not yet read and a write in
  flight; no job of a moved machine falls back to dialect text (r4q1): every one goes canonical 2, with E6 `change_safe_z`, E7
  `stock_centre` and E8 `home` in the program and `change_height_mm` and `spin_up_s` in the spindle section; a `.damaged` file is no
  longer made for a readable header; a connector write is no History step for a moved machine (0wpc B).
- **Customer question (architect):** "Send while this page's copy differs from the connector's setup": A grey (built), B send canonical
  with the checks on the connector's setup, C as built before; default A. Also not put to the customer: the three Send/Export
  differences of step 3 (fixture raise dropped, spin-up and change height defaults, plate scenario D refused without a touch point);
  the defaults stand.
- **Proposals:** the static Send causes ("Reading the connector's setup", "Saving the connector's setup", "Keep the connector's
  setup first", "Update this page to the connector's setup") and their one order; leaf rows of the block and their wording; the lock
  sentences ("workshop-pi holds another setup", "This app is a member"); a stored file with a refused value is held, not moved;
  the two defaults live in `machine-formats-core`; a file whose E1 line names another mode
  than the controller's is refused `ModeMismatch` before its body is read (the product owner adds it to S1b-C30); the 3 s alert.
- **Question for the lead (tester):** the footer's `{tool}` is the first run's tool, so `hello_mill.mill-grbl.header_footer.gcode`
  has `M201 P1` after T2 ran; S1b-C9 does not say which tool the footer names. Also: a spindle job keeps a literal `{s_max}` line
  in a header, accepted as a Proposal, and no test streams it to a real controller (GRBL probably answers an error).
- **Tester notes for the PR:** the Send tests edited with the lead's allowance (two older cloud tests pass a plain check, the acceptance
  test for the default is the required form); `stepFailure("lost")` stays until the next write while a field's lost alert ends after 3 s
  (a Settings-style failure line); two `ConfigChanged` answers in a row without a "writing" render share one 3 s stamp.
- **Not built (UX should/may):** locked Set up steps keep their cards and fields editable (only Next is unarmed; ux 2.3 asks for the read-only member look).
- **Not proven (tester):** the LinuxCNC half of S1b-C20/C30; the air choice and the analog pump on the wire; a real service for the app's restart answer; screen-reader behaviour; the browser build's file check beyond the transport test; the Next button of the steps (source and `nextStoreStage` only).
- **Not built (UX 2.4, pick):** an Output format pick snaps back to the old value until the push arrives and has no `aria-busy`
  (it has `aria-invalid` and `aria-describedby` while its refusal stands).
- **Not verified:** the LinuxCNC simulator half of S1b-C20 and C30; the browser/cloud path of `GetMachineConfig` (fake channel test
  only); the kept draft of fields and the block's announcement in a screen reader (source-level tests only, no browser run);
  the flash-free hand-over from a typed text to the pushed one (reasoned, not seen).
- **Not built:** `SubmitJob.config_base` backstop (architect should 6, a wire change); the formats-version check of the guide lines (debt row); folding `job_messages`, `job_texts`, `canonical_job` into the new versions (debt row); the architect's may list (one
  `Held` rename, one enum for the three setters, module docs with "and", duplicate "needs a newer connector" strings, laser Send
  greyed for no S maximum on a fallback job); `machine/mod.rs` (565 lines) and `connector_send.rs` (655 lines) and `send_job`
  (68 lines) are justified as one sequence each, a refactorer's move.
- **Coverage still open:** C22 with an equal copy (no new test), C29 progress and "Interrupted at line n" after a config change,
  cloud `tools` reach `jobMessages`, the 3q0n goldens S3-C1, S3-C3, S7-C2 through `Machine::handle`, UI-level gaps 6, 9, 11, 12, 13.
- **After r4q1 (no fallback):** a changer job ignores the change height but keeps the spin-up dwell (as the dialect writer does); the CNC
  send still builds the dialect text of a moved machine's job for the guide's "Paused at line" text only, never the wire; an older
  connector (canonical 1 only) is tested through the client's greeting only.
- **Tester files touched:** by arity only (`acceptance_bkdk_s1_step3_tester`, `_step4_tester`, `acceptance_bkdk_s1b_5_tester`); the
  setup of `acceptance_bkdk_s1b_3_tester::refusals_a_dialect_key...` restated with `set_config_unreadable(true)`; the S1b-C31 default
  test changed to the required form (lead's allowance); `connector_transport_yccg` and `cloud_job_path_de_yccg` pass a plain check.
- **Closing round 5:** a failed write carries `at_ms` (the 3 s alert counts from the answer, not from a mount); the Next cause and tooltip, the
  aria changes and the Set up step that stays open until the write is stored are source-tested only; the S1b-C9 dialect goldens for
  `mill-grblm3` and `mill-grblstm` have the bytes of `mill-grbl` because the golden job uses none of the words they differ in; the
  S1b-C26 core test feeds no `SubmitJobMap` to either side (the io test does).
- **Format:** no `format_version` change; no project file change.
- **Dependencies:** none new (`serde_path_to_error` is a workspace dependency since the closing round).
- **Simulator and bench (tests only):** `Bench::answers`; the virtual GRBL takes `G10 L20 P0`.

## Slice 1b, no fallback (r4q1; S1b-C32 to S1b-C36; adrs.md C25; ADR x7wr decisions 9 to 12; ADR bw87 note of 2026-12-26)

The customer answered Frage r4q1 "no fallback, extensions" (2026-12-26): a moved machine's job always goes canonical and the
connector translates it. Built test-first on `story/machine-config-at-connector`; the five cases are the five former fallbacks.
Rule (Proposal): a value of the profile record goes into the config (the lossless pair), a value of the page or the session is
job data in the canonical text; nothing goes into a new `SubmitJob` field.

Tasks (each names its criteria; two commits: the formats and connector side, then the app side with the goldens and docs):

- [x] **N1** `machine-formats-core` unit `ChangeHeightMm` (0.5 to 1000 mm, micrometres) and the two spindle fields `change_height_mm`
  and `spin_up_s`, each written only when not the default (S1b-C33). Tests: range, defaults, `config_v1*.json` keep their bytes.
- [x] **N2** The canonical grammar: version 2 for E6 `(curvyo change_safe_z <z>)`, E7 `(curvyo stock_centre <x> <y>)` and E8
  `(curvyo home)`; the writer writes the lowest version that holds the program; the parser refuses by name (the table of ADR bw87's
  note): `needs canonical 2`, wrong mode, twice, after the first move, E6 without `T<n> M6` on the next line, E6 before the first
  tool, malformed numbers (S1b-C32, C34, C35, C36). Tests: `canonical_text.rs` round trip and one `refuse/` golden per row.
- [x] **N3** The translator reads them: E6 raises the changer for that change only and grows the probe's travel by the same amount,
  with the three refusals and no clamp; E7 is the touch point of a plate on the workpiece without `at_mm` (a stored point wins);
  E8 is `$H` where the dialect writer puts it; the section's change height and spin-up are the dwell and height of every change
  kind that writes them (S1b-C32 to S1b-C35). `LaserContext.homes` is gone (the program says it).
- [x] **N4** `curvyo-cnc-core`: the pair carries `change_height_mm` and `spin_up_s` (45 mm and 7 s round trip), and `canonical_data`
  is the one place that says which raises and which stock centre a job's text carries (S1b-C32, C33, C34).
- [x] **N5** `curvyo-connector-core`: `CANONICAL_VERSIONS` is `[1, 2]`, the translation gets the Z travel's top (S1b-C32, C36).
- [x] **N6** The app, CNC: delete the `None` branches of `canonical_of` (raise, change values, scenario D) and S1b-C24's key check of a
  fallback job; the job carries E6 and E7 (S1b-C20, S1b-C24, S1b-C32, C34).
- [x] **N7** The app, laser: `canonical_job` replaces `canonical_text` (no `None` for a homing job), E8 for Start "Home, then machine
  origin", the marks named in the canonical lines instead of the dialect text (S1b-C20, S1b-C35, S1b-C36).
- [x] **N8** Send greyed "This machine needs a newer connector" from `Welcome.formats.canonical` for a version-2 job: `set_send_canonical`
  (session, wasm), `canonical` on the connection answer (app, transport) and the link entry (S1b-C36).
- [x] **N9** The goldens `change_raised`, `stock_centre`, `laser_home` and the tests that reach the connector with each of the five
  cases and compare its text with the dialect text byte for byte; the permanent round trips of `curvyo-cnc-core` and
  `curvyo-laser-core` now offer every job to the connector (a raise, a change height or spin-up and scenario D were skipped before)
  (S1b-C32 to S1b-C36).
- [x] **N10** `docs/guides` and `docs/technical-debt.md`: the config fields, and the debt rows the fallback left are gone.
- [x] **N11** The gate: fmt, clippy for the touched crates and wasm, nextest for the touched crates, the frontend checks.

## Slice 2: Outputs (S2-C1 to S2-C17; ADR 57jb; adrs.md C28; `ux-notes.md` section 7)

Written 2026-12-27. Criteria are read with the architect's defaults of C28 items 1 to 11 until the product owner restates
S2-C7, S2-C11, S2-C13 and S2-C15 (laser never refused by S2-C7; spindle refused only between two cutting moves; lowest unused
number from 1 for pins and hooks; no "Output k" restart words; "an older app ignores `value`"). No new crate, no trait, no
project record or `format_version` change, canonical stays version 1, hook protocol stays 1. Each step is one commit that leaves
the crates it touches green (fmt, clippy, nextest of those crates); the full gate runs once in step 7. Core logic: the failing
test or golden first.

Affected: `machine-formats-core` (config, canonical, writers, dialect tables), `curvyo-laser-core`, `curvyo-connector-core`,
`curvyo-connector-io`, `curvyo-editor-wasm`, `frontend` (thin), `docs/guides`.

- [x] **P1** Config format 2 (S2-C1, S2-C2; C28 placement and item 11). `machine-formats-core` `gcode/config/outputs.rs`: `OutputNo`
  (1 to 999), `OutputName`, `OutputKind`, `PinNo`, `OutputTarget::{Pin, Hook { id, safe }}`, `OutputEntry`, the list type with every
  rule and its dotted path in the type (repeat, pin above 15, hook id, two entries on one hook, `safe` on a pin or above 100,
  analog air that no entry holds, more than 16, an entry on the hook or pin of a format-1 air choice); `AirChoice::Output`;
  `FORMAT_NEWEST` 2; the lowest format that holds the config is written; "format: 2 was written by a newer version" kept for a
  reader of 1. Tests first: `config_bkdk.rs` per refusal path. Goldens `tests/fixtures/config/config_v2.json` and
  `config_v2_outputs_only.json` round trip; every format-1 golden keeps its bytes.
  *P1 as built (2026-12-27, implementer):* `outputs.rs` holds the types and every rule; entries are read from a plain stored form
  (`StoredEntry`) so each refusal carries its dotted path, then checked as a list (more than 16 first, then per entry, then repeats,
  hooks, pins, the format-1 air's device, the air output). `Percent` is `AirFlow` (same 0 to 100). `MachineConfig.outputs` is a new
  field: every literal got `outputs: Vec::new()` (compile fix only; the connector's per-mode `check_section` copy keeps the list).
  The connector's `refusal_of` passes a list or air-output refusal through without a `config:` prefix. Goldens `config_v2.json`,
  `config_v2_outputs_only.json`; format-1 goldens unchanged. Tests that used format 2 as "a newer format" (`acceptance_bkdk_s1b_1_tester`,
  `acceptance_bkdk_s1b_2_tester`, `machine_config_bkdk` in connector-core and -io) now use 3 and "reads 1 to 2": the only edit to
  tester files, forced by `FORMAT_NEWEST` 2 (S2-C1). **Interim until P3/P4:** an `AirChoice::Output` writes no air in the translator
  (`air_of`) and leaves the profile alone in `profile_with_config`; nothing writes format 2 before P7, and P3 replaces the first.
- [x] **P2** The switch and the writers (S2-C3, S2-C4, S2-C8 bytes). `gcode/switch.rs` (`Pin` or `Hook`, its lines), the dialect column
  `pin_outputs` (true for `mill-grblhal`, `laser-grblhal` only), `Extra::Switch`, `LaserBlock.switches`, `LaserProgram.end_switches`,
  `laser/grbl.rs` and `gcode/writer.rs` write them; the air stays in `LaserBlock.flow`. Goldens first: pin words per word and
  dialect (`M64 P3`, `M67 E1 Q50`), hook as `G4 P0` plus marker on every dialect; the existing air goldens do not change.
  *P2 as built (2026-12-27, implementer):* `gcode/switch.rs` holds `OutputWord` (M62 to M65, M67, M68) and `Switch::{Pin { word, pin, level },
  Hook { id, value }}` with `lines()` (one line for a pin; `G4 P0` and the marker for a hook, the same on every dialect, literal `G4 P0`
  also on Smoothie and Duet because the connector, not the controller, reads it). `Words.pin_outputs` is the dialect column (true for
  `mill-grblhal` only; `Dialect::pin_outputs()`); `laser::Dialect::pin_outputs()` is true for `laser-grblhal` only. Nothing reads the
  column yet: P3 refuses a pin word on a dialect without it. `Extra` lost `Copy` (its `Switch` holds a hook id); `Extra::Switch` is
  written by `Writer::extra`. `LaserBlock.switches` come after the block's air lines before its first move with the laser off (`M5`
  first under M3); `LaserProgram.end_switches` after the air pump's closing lines. Goldens `tests/fixtures/switch/` (spindle grbl and
  grblhal with all six words and a hook; laser M3 on both dialects, M4, air plus switch); `switch_bkdk.rs` also checks that every
  dialect writes the lines in order. The air goldens and the translated air bytes are unchanged; every other producer fills
  `switches: Vec::new()`. **Left:** nobody builds a `Switch` yet (P3 resolves the canonical word, P4 the app writer).
- [x] **P3** Canonical to switch (S2-C3 to S2-C5, S2-C7, S2-C8). `canonical/outputs.rs`: resolve `Instruction::Output` and the marker
  against the config's `outputs`; word/kind, `Q` 0 to 100 with its line, not mapped, "output 2 is a pin and mill-grbl writes no M64",
  the cannot-stop rule as C28 item 1 (laser never; spindle only between two cutting moves), a marker in a spindle job, `G4 P0` put
  before a marker that has none, `Translation.hooks`. Tests first: one golden per refusal in `tests/fixtures/` (`refuse/`), the
  accepted ones next to them; `air_pump_hook.gcode` still passes S2-C7.
  *P3 as built (2026-12-27, implementer):* `canonical/outputs.rs` resolves the body before the writers run (`resolve` over a `Route`:
  mode, dialect key, `pins`, the config's `outputs`, the laser's air output and drive) into `Resolved` (an `Action` per instruction
  index, the `G4 P0` lines it absorbs, `hooks`, and the first failure). `to_spindle_job_with` and `to_laser_program_with` (crate-private;
  the public functions pass `Resolved::none()` and keep today's behaviour) write a spindle `Extra::Switch` or a laser block's
  `switches` (before the next block's first move) and `end_switches`; the earlier refusal in the file wins (`Resolved::first`).
  Refusals, all `Line n:`: "output k is not mapped on this machine", "output k is digital and M67 sets an analog output" (word and
  kind), "Q 130 is outside 0 to 100" (rounded to whole percent inside), "output k is a pin and mill-grbl writes no M64" (the key and
  the word), "output k is on a hook and the machine cannot stop here" and "add-on id is on a hook ..." (C28 item 1: laser never, spindle
  only between two cutting moves, a rapid on either side or a job's start and end allows it). A marker is a hook switch in a spindle
  job and in a laser job, except `(curvyo addon air <v>)`, which stays the section's air pump and is still refused where the machine
  has none (**Proposal**: `air` is reserved, slice 1 text kept). A `G4 P0` right before a hook switch is absorbed, so the switch writes
  its own. The section's air `output` is the pin's `AirDrive::Analog` (laser-grblhal only) or the hook's `AirDrive::Marker`, and an
  `M67`/`M68` on that output sets the block's flow: the bytes equal the format-1 choice (tests `s2_c8_*`). `Translation.hooks` is
  `Vec<HookUse { id, line, output }>` in file order, the air pump's flow included. Goldens `tests/fixtures/outputs/` (spindle, laser,
  air through hook and pin) and `outputs/refuse/` (one .ngc and .txt per row; not in `fixtures/refuse/`, which the slice 1b tester
  runs with parse only). `air_pump_hook.gcode` and every slice 1 to 1b golden unchanged. **Left:** an output word before the spindle
  start or right after a tool change in a spindle job is refused as "an output change before the spindle start cannot be translated
  yet" (the writer's extra rule, as for `M7`); a fractional `Q` rounds to whole percent; LinuxCNC's refusal and `HookUse` against
  the announced add-ons are P5; `curvyo-editor-wasm` was not touched, so its wasm32 clippy and the frontend gate are not run here.
- [x] **P4** The app writer and the lossless pair (S2-C8, S2-C15, S2-C17). `curvyo-laser-core` `laser/canonical/from_laser.rs`
  (`AirWord` in place of `air_pump: bool`: `M68 E<n> Q<flow>` for a hook output, `M67` for a pin), `machine_config.rs` pair: the air's
  section field and its one `outputs` entry, other rows untouched, the lowest unused number from 1, kept once written; a profile
  with no air pump or nothing changed stays at format 1. Test first: the translated bytes of each drive equal today's goldens
  (the oracle), pair round trips with a foreign row present.
  *P4 as built (2026-12-27, implementer):* the app writer is `machine-formats-core/src/laser/canonical/from_laser.rs` (the plan's
  `curvyo-laser-core` path was wrong): `AirWord::{None, Marker, Output { output: OutputNo, on_hook }}` replaces `air_pump: bool`
  (`AirWord::marker_if` for the bool callers); a block's flow is `M68 E<n> Q<flow>` (hook, at a standstill) or `M67 E<n> Q<flow>`
  (pin, with the motion). `curvyo-laser-core`: `canonical_program_with` and `canonical_job_with` take an `AirWord`; `canonical_program`
  and `canonical_job` stay as the format-1 (marker) forms. `machine_config.rs`: `config_with_air_output(values, current)` is the owner's
  edit for a connector that reads format 2 (the number `current` gave the air, else the lowest unused from 1; its row's name and a hook's
  `safe` kept; other rows untouched; a pump `current` already holds, or no pump and no rows, gives `config_from_profile`'s format 1 back);
  `profile_with_config` reads an air output through its entry (a missing or digital entry leaves the pump); `air_word(config)` is what the
  job carries. The interim "air output leaves the profile alone" is gone. Oracle: `tests/support/round_trip.rs` `output_takes` translates every
  permanent-round-trip job with an air pump (hook and pin) as an output on a format-2 config and compares with today's bytes; pair tests in
  `tests/air_output_bkdk.rs`. **Left:** nothing calls `config_with_air_output` or `air_word` yet (P7 wires the send and the Drive edit, gated on
  `Welcome.formats.config`); a row of `current` on the pump's own hook or pin, or a 17th row, makes a config the type refuses on its path
  (not pre-checked); `curvyo-editor-wasm` untouched, so no wasm32 clippy or frontend gate here.

- [x] **P5** Connector core and wire (S2-C5, S2-C6, S2-C7 LinuxCNC, S2-C12, S2-C13). `canonical/intake.rs`: every output refused on
  LinuxCNC ("LinuxCNC takes no outputs yet"), `HookUse` against the announced add-ons (missing or not safe refused with its line
  and cause, a failed last call is not); `addon/config.rs`: kind `switch` (`flow = false`, 0 or 100 for `set`), `CONFIG_FORMAT` 11;
  messages `SetOutput { output, value }` (owner only; pin or unknown output `NotForController` or `InvalidConfig` naming `output`;
  `Busy` while a job runs or is held), `AddonEntry.value`, `Welcome.formats.config` (`[1, 2]`, absent is `[1]`); `access.rs` row.
  Tests first plus wire goldens for each additive item; a pre-slice reader ignores `value`; no new error code.
  *P5 as built (2026-12-27, implementer):* `curvyo-connector-core`: `canonical/intake.rs` refuses the first output word on LinuxCNC
  ("Line n: LinuxCNC takes no outputs yet", before translation, with or without a config) and checks `Translation.hooks` against
  `Held.addons` plus the new `Held.unavailable` (`Machine::set_unavailable(id, cause)`): an output on a hook that is not announced
  or whose hook cannot run is refused "Line n: output k: add-on <id> is not available (Hook missing)" (also "Hook not owned by
  root", "Hook writable by others", "Hook not executable", "Not configured on this connector"); a failed last call is not listed,
  so it is not refused; a hand-written marker (`output: None`) is not checked (qg91 criterion 42 as before). `addon/config.rs`
  kind `switch` (`flow = false` else `addons[i].flow`), `CONFIG_FORMAT` 11 only for a file with a switch; `addon/hand.rs`
  `hand_switch(config, addons, output, value, busy)` and `job_blocks_hand_switch(state)` are the pure rules of `SetOutput`
  (a pin `NotForController`; unknown output, add-on missing, value out of range or not 0/100 on an on/off output `InvalidConfig`
  naming `output` or `value`; `Busy` last; **(Proposal)** Ready, Idle and Done do not block, Running, Paused and every controller move do);
  `Message::SetOutput { output: u16, value: u8 }` (owner only, `access.rs` row, codec list), `AddonEntry.value: Option<u8>`,
  `Formats.config` (`[1, 2]`, absent reads as `[1]` through `Formats::config_versions`). Goldens: `messages/set_output.json`,
  `addons_switch.json`, `welcome_formats_config.json`, `config_switch/connector_switch.json`; an old-reader struct ignores `value`;
  no error code added. `curvyo-connector-io` `hub/addons.rs` tells the machine the unavailable add-ons (all "missing" while no hook
  folders are set) and sends `value: None` for now. Tests of other slices needed the format bump: "newer" examples 11 became 12
  (crx6, 3q0n, 0128 goldens), the `kind` refusal words ("is not air-pump or switch"), crx6_fixed's reloaded format is 10, and the S1b-C23
  newer-config example in `curvyo-editor-wasm` is format 3 (format 2 has been readable since P1). **Left:** nothing dispatches `SetOutput`
  yet (the hub's session answers it as it does any message it does not handle: P6 wires the call, `value` in `Addons`, `start` once, the
  `Busy` check with `job_blocks_hand_switch`); the S2-C6 check does not yet look at an analog output on an add-on without flow steps;
  the editor and frontend are untouched (P7), so no frontend gate here; wasm32 clippy of `curvyo-editor-wasm` is clean.
- [x] **P6** Connector io (S2-C10, S2-C11, S2-C12). `hub/addons/outputs.rs`: after the hook's `end`, `set <safe>` when above 0 at job end
  (done, stopped, failed), alarm or reset, link loss and the connector's start; `SetOutput` runs `start` when the add-on has had none
  since its last `end`, then `set`, then pushes `Addons` with `value`; hand-switched add-ons are owed `end` and safe at alarm and link
  loss; hook failures are log lines, never a blocked job end; Continue and Restart set each hook output's last value first (the
  modal reader keeps refusing every pin word, no new words). Tests first with a recording hook: order `end`, `set v` in each of the
  five cases. `hub/addons.rs` stays under 500 lines.
  *P6 as built (2026-12-27, implementer):* `curvyo-connector-io` `hub/addons/outputs.rs` (a child module of `hub/addons.rs`, which is 484
  lines now): after a job's `end` calls `set <safe>` follows for every hook output with a safe value above 0 (`addon::hook_safe_values`
  in core), in each case that ends a job (done, stopped, failed, alarm or reset, link lost: `job_ended` now also runs for a lost link,
  `turn` calls `addons_turn` with no controller and after dropping it) and once after the connector's start `end`; these calls live in
  their own queue, run after the job's own calls, and a failure is an `admin.log` `hook-failed` line, a notice and the add-on's cause,
  never a pause or a blocked end. `SetOutput` is answered in `handle_message` (`Hub::set_output`: owner only, `hand_switch` with
  `job_blocks_hand_switch` or an active job as `busy`, an add-on that cannot run is `InvalidConfig` "output k: add-on <id> is not
  available (<cause>)" **(Proposal)**); it queues `start` once per add-on since its last `end`, then `set`, and the success pushes
  `Addons` with `value` (also set by a job's `set`, `end` makes it 0, a failure leaves it). A hand-switched add-on gets `end` (failed)
  and its safe value when the state turns to Alarm or NoController. `Machine::machine_config()` is new. Continue and Restart already set
  every marker id's last value (`values_before`), the relay's as well; the S2-C11 test shows it, no new words. Tests
  `tests/hub_outputs_bkdk.rs` (recording hook, virtual GRBL): `s2_c10_*` (start, done, stopped, failed, alarm, lost link, failing hook),
  `s2_c11_*`, `s2_c12_*`. **Left:** the pin rule of S2-C11 ("Output k: a pin's state cannot be rebuilt") is the modal reader's existing
  word refusal, not retested here; a hand switch beside a hook-output job that has not started is allowed (Ready, Idle, Done); two
  tests (`acceptance_0118_tester::golden_old_fixtures_are_unchanged_since_main_and_round_trip`, `acceptance_0133_tester::golden_status_pause_pending_and_old_messages_byte_identical`)
  fail because P5 changed `curvyo-connector-core/tests/fixtures/config_failures_addons.txt` (the "is not air-pump or switch" words) and
  they compare fixtures with `main`: they need that file on their allowed-change list (lead or tester), the frontend and
  `curvyo-editor-wasm` are untouched (P7).
- [x] **P7** The app, the guide and the gate (S2-C9, S2-C14, S2-C16, S2-C17; `ux-notes.md` section 7). `curvyo-editor-wasm`
  `session/machines/outputs.rs` (rows, add, edit, inline delete, one `SetMachineConfig` carrying the connector's `outputs` with only
  the air's entry changed, the grey causes in the notes' order, hand switch, "Not switched: <cause>", member read-only), format 2 on
  Move only when `formats.config` has 2, the export warning for each hook output, `frontend` kind `switch` ("Switch, on/off") and
  the thin group view; `docs/guides/connector-without-a-machine.md` section "Hooks without hardware" with the two fixture hooks; one
  end-to-end test of S2-C16 on the virtual GRBL; `docs/technical-debt.md` rows kept; then the full gate of CLAUDE.md section 7 once.
  *P7 as built (2026-12-27, implementer):* **Session** `config_link/outputs.rs`: `machine_config_formats(id, json)` (what the app tells of
  `Welcome.formats.config`, default format 1), `machine_outputs_json(id, addons, job_state)` (rows with target, timing, safe, the control
  `switch` / `level` / `none`, the connector's `value`, the grey causes of 7.4 in the notes' order except LinuxCNC, the failure of a hook
  call, `add_greyed`, free hooks, the write's state), `machine_outputs_edit(id, command)` (add, edit, delete: one `SetMachineConfig` of the
  whole config with the changed `outputs`, format 2, checked first with `machine_config::read` so the refusal names its path; no History
  step; an air row keeps its number, kind and target and changes Name and Safe only, its delete is refused; a member or a format-1
  connector refused), `config_air_output_whole` (S2-C15: when the connector reads format 2, every edit of a laser machine and Move go
  through `config_with_air_output`, so the air is an output and a header edit no longer turns an air output back into a marker),
  `held_section` hands the `outputs` to the reader (an air output names its entry there). Send: a moved machine whose held air is an
  output carries it as `M68`/`M67` (`canonical_job_with`); the export check line "Output n runs on a connector hook: ..." replaces the two
  qg91 lines for such a machine (S2-C9). **Host:** `Connection::set_output_call`, the Tauri command `connector_set_output`
  (`curvyo-app/src/connector_output.rs`), `Welcome.formats.config` carried as `configFormats`. **Frontend:** `lib/outputsView.ts`,
  `components/machinePane/OutputsGroup.tsx` after Program, "Switch, on/off" in the Connection group, `AddonEntry.value`. **Proof:**
  `hub_outputs_bkdk.rs` `s2_c16_*` (the Curvyo laser job with air, the `M64 P2` / `M65 P2` file, the relay by hand and a stopped job, all on
  the GRBL simulator with the recording hook: `G4 P0` and no marker, no `M64`, no `M67`), `config_link/outputs_tests.rs`, the front-end
  test `acceptance_bkdk_s2_outputs.test.ts`. Guide: "Hooks without hardware" in `connector-without-a-machine.md`. **Left (also in
  `docs/technical-debt.md`):** the UX polish of 7.5 and 7.10 (EntryField and ToggleGroup, focus moves, the invalid-field look per path,
  "Drives Air pump" and the Pin cause on the strips, member line, busy until the push); Send is not greyed before the press for an
  output's cause (the connector's refusal is shown instead); no browser check was run, so the group was not seen in a window; a member's
  hand control is plain text from the session's `owner`, untested in a window; the LinuxCNC cause of 7.2 is not drawn.

### Validation (slice 2)

Wire goldens and config goldens in `tests/fixtures/`; the dialect goldens of today are the oracle for the air (S2-C8, S2-C17); the
connector's hook order by a recording hook; the end-to-end test of S2-C16 with the fixture hooks and the virtual GRBL's log (`G4 P0`,
no marker, no `M64`, no `M67`). No timing test is added. Not verified without hardware: pin state on alarm, pin words per board.
  **Built (Q8, 2026-12-27).** *Session:* `config_link/outputs.rs` `row_of` gives a pin the switch (digital) or the level field (analog),
  reads its value from `Addons.pins` (`machine_outputs_json(id, addons, job_state, pins)`, the fourth argument is new), greys a pin on a
  dialect without pin words ("mill-grbl writes no M64", `M68` analog) before the state, and `state_cause` replaces `job_cause`: Running
  "A job is running", Homing, Jogging, Framing, Focusing "Focus point", Pulsing "Pulse", Alarm, AwaitingLocalStart, and `Resuming`
  (this app's own Resume); Paused and Ready grey nothing and "A job is ready to start" is gone. `operations/family_view.rs` puts the
  mill row's `machine_output` into the body's `fields.machineOutput`. `curvyo-app` `connector_output.rs`: `Busy` reads "the machine is
  busy". *Frontend:* `lib/operationOutputView.ts` (decoder, pick rows, names), `components/panel/OperationOutputField.tsx` (the pick in
  the Head pick's look plus the fixed 88 px slot: "On" or the level field), wired in `OperationSettingsBlock` (after the last set, before
  Reset to material) and `FamilyBody` (after Step-down, before Tabs) through `useOperationSettings.machineOutput` and
  `machineOutputLevel`; `lib/addonsView.ts` keeps `pins` in the slot (`pinsAnswer`), `RESUMING`, `restorePauseText` and
  `isRestoreFailure`; `MachineControls` shows "Paused: relay not set back (cause)" with no "Resume without" after a failed restore.
  *Proof:* `curvyo-connector-io/tests/acceptance_bkdk_s2b_e2e.rs` (`s2b_c15_a` to `_e`, from the goldens of
  `curvyo-editor-wasm/tests/fixtures/operation_outputs/`): (a) relay set 100 at 0 executed moves and set 0 after the 5 moves of Cut 1,
  `G4P0` and no marker on the wire; (b) `M62 P3` before and `M63 P3` after Cut 1 on grblHAL; (c) the mill with the hook and with the
  pin; (d) a hold takes the relay and the pin by hand, Resume sets both back before the job goes on; (e) Stop leaves the relay's `end`
  call and the pin off (asserted strictly, the virtual GRBL's Stop did not end in an alarm here). Frontend tests:
  `frontend/tests/acceptance_bkdk_s2b_outputs.test.ts`. Guide: section "Outputs from operations"; design-system rows
  "Operation output (`bkdk` slice 2b)", "Outputs group", "Send to machine button" and "Machine add-ons" extended; debts under
  "What bkdk slice 2b leaves". **Decisions (Proposal).** (1) A failed restore is the restore's line when the id is a pin or after this
  app's own Resume (the connector's `addon_failure` has no word for it). (2) The line names the add-on id or "Output 3", not the
  output's name. (3) The Output row is 228 px wide on the laser too. (4) `Busy` of a hand switch reads "the machine is busy" for every
  cause. **Left.** The "Update the connector for outputs" sign for pins and holds (no sign exists in `Welcome`); the tool-change hold of
  S2b-C15 (d) is proven at a plain `M0` hold; the output's name in the pause line; no browser look at the Output row (no agent drove a
  browser); a component test of the row is not possible (the frontend tests run on pure functions).

### Open for the product owner (blocks the tester, not the build)

S2-C7, S2-C15, S2-C11, S2-C13 as restated in `adrs.md` C28; S2-C14 "A job is ready to start" beside "A job is running"; the connector
pushing `Addons` after every safe value and at job end (to be added to S2-C12).

### Slice 2, fix round 1 (implementer, 2026-12-27)

Closes the tester's D1 to D3 and the architect's and UX reviewer's findings. **Writer:** the air pump's flow now keeps its place among
the output changes of one stop (`Switch::Flow`, written through the machine's air drive), a trailing change is written with the end
(`LaserProgram.end_switches`) and the changes of the closing travel's block are written before the end, so no change is dropped
(D1, D2, D3: `Translation.hooks` and the text agree). A switch before `M3` or right after a tool change is written, not refused
(architect 3). **Intake:** every `HookUse` is checked, also a hand-written marker, and LinuxCNC refuses a marker like an output word
(architect 1); an air output on a hook gets the flow check of the marker (4). **Hook contract (architect 2):** the connector's safe
value after an `end` is `start` then `set <safe>` (ADR 57jb decision 4, the hooks guide); `OutputState.parked` is the add-ons it
started that way, so a hand switch does not start them again and an alarm owes them nothing; every successful call is answered by an
`Addons` push (10). **Types (5):** `HookUse.id` is `HookId`, `.output` `OutputNo`; `Switch` levels stay `u8` (debt row). **Invariants (6).**
**UX:** words for every refused edit, the control by kind, the pause and end words by add-on, the Outputs group (button, tooltips, level
field, air row, keys, line stays open until the answer), the design-system rows.

**Sizes justified (7):** `config_link/mod.rs` 518 (the session's config-link state and its one dispatch; the Outputs part is already in
`outputs.rs`), `canonical/to_cnc.rs` (one reverse pass, as in slice 1; this round removed lines), `hub.rs`, `message/mod.rs`,
`machine/mod.rs` (the wire types and the one message route grew by a variant each, additive); `resolve_output` ~70 lines (one linear
resolution of one word: lookup, kind check, level, target).

**For the lead / product owner (not decided here):** (a) S2-C12/S2-C10 "the safe value at the connector's own start": the tester's real
run saw no `set 30` at the start, only after a job; the hub test `s2_c10_start_ends_then_sets_the_safe_values` shows `end stopped`, then
`start` and `set <safe>` at the start, so the cause of the tester's run is not found here (a guess: a config the connector holds
without a section of the job mode, or a hook that was not usable then); to be re-run by the tester on this round. (b) S2-C7 "dwells and
pauses between cuts": the built rule looks at the nearest motion, so a hook change between two cuts with only a `G4` between is
refused. (c) Spec text of S2-C4, S2-C7, S2-C11, S2-C12, S2-C13, S2-C15 and the Status line still need the product owner's restatement
(adrs.md C28 items 1, 2, 3, 4, 6, 10).

### Slice 2, fix round 2 (implementer, 2026-12-27)

**Hook contract (architect MUST 1):** a job's gate sends no `start` to an add-on already started or parked since its last `end`, so `start` and `end`
stay paired (`hub/addons.rs`, the guide and ADR 57jb say so). **No silent state (MUST 2):** `gcode::Switch` is Pin | Hook again; the laser's flow
rides in `laser::BlockChange { Output(Switch), Flow(u8) }` (`LaserBlock.switches`, `end_switches`); `Action::Flow` stays the canonical
resolver's step. **Permit over refuse (MUST 3):** a dwell (not the switch's own `G4 P0`) or a pause on either side of a spindle hook change is a
stop (`may_stop`); golden `hook_between_cuts_dwell`. **Safe at first store (tester F3):** a config stored while the connector runs sets the safe values
of add-ons that are neither started nor parked. **S2-C11 (F1):** the generic refusal "Cannot rebuild the state before line n: M64" is the rule, spec
restated (Proposal), retested in `modal/tests.rs`. **Spec and ADR sync (F4, SHOULD 4):** S2-C4, C7, C11, C12, C15 and the Status line carry the built words;
57jb decision 2 and 4 describe the flow change, the closing block and `Held.unavailable`. **One rule in one place (SHOULD 6):** a rule message names its
own path when it starts with a dotted path and `: ` (no list of prefixes); the hook cause words come from `addon::cause_phrase` for the refusal and the
pane. **Nits:** `hub/addons/outputs.rs` is a real submodule file; `Words::ALL`, `HookUse.line` docs and the format comment fixed. **F5:** the tool-change
order is proved by `s2_c3_a_switch_right_after_a_tool_change_is_written_after_it` (a first change, which is translated). **UX 1 to 9:** see the
Outputs group (fixed lines from the row, word cells, tooltips, the armed row, a 128 px hand-control slot, Escape reverts a field first, 88 px fields,
`aria-disabled` while writing, 14 px failure icon, no prefix on "Changed by another owner", no hint after a switch's end failure); LinuxCNC cause is a debt row.
**Not decided here:** the air row's number stays the lowest unused one (ADR 57jb decision 3). `Switch::Pin.level`/`Hook.value` stay `u8` (debt row).

**Sizes named (SHOULD 5):** `machine_outputs_edit` (~93 lines, one linear apply of the three commands: add, edit, delete, with the format rule), `write_grbl_marked`
(70, one writer pass over header, blocks and end), `spindle()` (69, one section's lines in order) and `curvyo-connector-core/src/config.rs` (1040,
the one config type with its rules; slices 1 and 2 only added fields) grew this slice; each is one linear sequence, justified in the PR, split in a chore when the
machine-formats crate is cut out (bkdk step 5).

### Slice 2, fix round 3 (implementer, 2026-12-27)

**Architect:** MUST 1, a switch add-on gets 0 or 100 in every `set` (`addon::environment`: a level above 0 is 100), proved at the hub for a marker
in a job (`s2_c12_a_switch_add_on_gets_only_zero_or_one_hundred`, with an analog entry whose safe 50 gives `relay set 100`). SHOULD 2, a config stored
while the connector runs reaches the parked add-ons: a changed level is set again, safe 0 or a deleted hook row gives `end stopped`
(`parked_follow_config`; test `s2_c12_a_config_stored_while_running_reaches_the_parked_add_ons`); S2-C12 stands as restated. SHOULD 3, `set_output` takes
the role through `Hub::role_of` (foreground has no roles); the tester's member test stays green because the hub is also called without the table.
SHOULD 4, spec S2-C10 and `connector-without-a-machine.md` say `end`, `start`, `set v`. SHOULD 5, `air_word` returns `Option` and Send refuses with
"The connector's config names an air output it does not list" (no fallback); `air_word` test with a hand-built config. NIT 6, `BlockChange::Flow(u8)` is in the
debt row "Switch carries bare percent". NIT 7, the list below.
**UX:** Hook strip keeps the row's own hook (`hookStrip`); the row's failure sits last (`order-last`) so Edit and Delete keep their columns; tooltips and
`aria-description` are per focusable cell with name and cause on two lines (`greyedTip`); Add, Edit and Delete grey with the causes of their refusals
(`edit_greyed` in the group view, test `s2_c14_add_edit_and_delete_are_greyed_with_the_causes_of_their_refusals`); the line's changed and lost failures are
`--destructive` with `CircleAlert`, only the path refusal is `--field-invalid`; a cancelled line takes its failure with it (`dismissed`); "Not deleted" has its icon;
a member's readout is muted only for "Unknown"; the design-system row now says "Not saved: Connection lost" stands in the group's place (code kept, row changed).
**Tester coverage:** no seam added. C9 (export lines equal Send lines) has the in-crate tests only: no public builder of a laser page exists in `tests/`. C14 (the
component) has the pure-lib vitest and the wasm tests; no component test, no browser check. C11's pin-word refusal is the modal reader's own test. C17 is the gate.
The tester files naming format 2 as "newer than known" were not touched here (tester's files).

### Known for the PR (Slice 2: Outputs)

**Over-size files** (CLAUDE.md section 5; all grew by small additive steps, each justified): `curvyo-connector-core/src/config.rs` 1040 (the one config type with
its rules; slices 1 and 2 added fields), `curvyo-connector-core/src/message/mod.rs` 885 and `machine/mod.rs` 570 (wire types and the one route, one variant each),
`curvyo-connector-io/src/hub.rs` 718 (the hub's one dispatch), `machine-formats-core/src/gcode/canonical/to_cnc.rs` 557 (one reverse pass),
`curvyo-editor-wasm/src/session/machines/config_link/mod.rs` 518 (the config-link state and its one dispatch; the Outputs part is in `outputs.rs`),
tests `curvyo-connector-io/tests/hub_outputs_bkdk.rs` 842 and the tester files (one rig, one scenario each). **Over-size functions** (one linear sequence each):
`resolve_output` ~70, `machine_outputs_edit` ~93, `machine_outputs` ~87 (the view's greyed causes and rows in one read of the link), `write_grbl_marked` 70, `spindle()` 69. Split in a chore when the machine-formats crate is cut out (bkdk step 5).
**Proposals / changed accepted behaviour for the PR text:** S2-C4, C7, C10 to C12, C15 restated (permit over refuse for a dwell next to a hook change; the generic
pin-word restart refusal; order `end`, `start`, `set v`; the air row's number is the lowest unused one, ADR 57jb decision 3); a switch add-on gets 0 or 100
only; a config stored while running now also changes parked add-ons; Send is refused for a config whose air output has no entry; Add, Edit and Delete grey
in place with their refusal words. **Debt rows added or extended:** bare percent (`Switch`, `BlockChange::Flow`), the Outputs group's thin view, LinuxCNC cause.
**Not checked:** no browser check of the Outputs group (one agent drives the browser, none was asked); no component test for `OutputsGroup.tsx`; C9 and C11's pin
refusal have no tester test; Windows and macOS runs are nightly; wasm size not measured; the virtual GRBL ends a stopped job in Alarm (`end failed`), not a
slice 2 defect. `format_version` unchanged; the wire change is additive (`edit_greyed` is a new optional field of the pane's view, not of the wire).

## Slice 3: Smoothie and Duet jobs (S3j-C1 to S3j-C16; ADR fmbs; adrs.md C29; `ux-notes.md` section 8)

Written 2026-12-27, not built. Criteria are read with C29 items 1 to 14 until the product owner restates them: Pause and Stop on
Smoothie (item 1, demo Pause, Stop, Continue job), fixed Duet file names (item 4, S3j-C11), Done on Duet (item 5), the Duet Stop
(item 6), the Duet retract from `move.axes[].max` (item 7), `connector.toml` stays 11 and not 9 (item 8, S3j-C16), the export
check is the intake alone (item 9), the one-line window (item 10), S10c-C8's changed request bytes (item 14, to go into "Accepted
behaviour this slice changes"). Every firmware word is unverified (ADR fmbs); the doubles show only that Curvyo speaks the words it
chose, and each criterion resting on one says so in the PR. No new crate, trait or dependency; wire, `format_version`, config
format 2, canonical `[1, 2]` and `connector.toml` 11 stay. Each step is one commit (`git commit -s`, scope = crate) that leaves the
crates it touches green (fmt, clippy, nextest of those crates, `wasm32` build for `*-core`); the full gate runs once in step 8.
Core logic: the failing test or golden first. The oracle for "nothing else moves" (S3j-C16) is every GRBL and LinuxCNC golden and
the slice 1 to 2 acceptance tests, run unchanged after every step.

Affected: `machine-formats-core`, `curvyo-connector-core`, `curvyo-connector-io`, `curvyo-cnc-core`, `curvyo-editor-wasm`,
`frontend` (thin), `docs/guides`, `docs/technical-debt.md`.

- [x] **Q1** Family, dialect facts, family table and intake (S3j-C2 keys, S3j-C5 refusal, S3j-C6, S3j-C10 laser words, S3j-C11 and
  C13 refusals, S3j-C16). `machine-formats-core`: `Family::{Smoothie, Duet}`, `default_key` (`mill-smoothie`, `mill-duet`, `None`
  for a laser job), `Dialect::dwell_line(seconds)` (`G4 S<whole seconds, rounded up>` Smoothie, `G4 P<ms>` Duet, each other
  dialect's own) and `Dialect::mode_line()` (`M453` Duet). `curvyo-connector-core`: `canonical/family.rs` with `FamilyRow` and
  `row(Family)` replacing the nine `== Family::LinuxCnc` checks and `intake::family_name`; `dialect_keys` one key each;
  `check_linuxcnc_outputs` becomes `check_no_outputs` ("Line n: Smoothieware takes no outputs yet", "... Duet ..."); the laser
  `ModeMismatch` words; the guide-scenario refusal "Line n: tool change scenario D needs the change guide, which Smoothieware does
  not have yet". Tests first: `dwell_line` and `mode_line` per dialect, `default_key` per family and mode, one refusal golden per
  row, each fixture `cnc_smoothie_*.gcode` and `cnc_duet_*.g` translates from its canonical twin to its bytes with the new
  key. Behaviour-preserving for the existing families: the row's columns for Grbl, GrblHal and LinuxCnc reproduce every old check
  (the existing LinuxCNC tests are the oracle).
  **Built (Q1, 2026-12-26).** `Dialect::dwell_line` and `mode_line` (the writer's dwell now calls `Rules::dwell_line`, one source);
  `Family::{Smoothie, Duet}` and `default_key`; `canonical/family.rs` (`FamilyRow`, `row`, `Entry`) replaced eight
  `== Family::LinuxCnc` checks (restart x3, restart_run x2, canonical, intake x2) and `family_name`; the three LinuxCNC words
  ("is not homed", "did not report the tool", "takes spindle jobs only for now") are now built from `row().name`;
  `check_no_outputs`, `check_guide`; `dialect_keys` one key each. The cnc-core round trip (`support/round_trip.rs`,
  `family_of`) now offers every golden to a Smoothie and a Duet connector, which is the "canonical twin translates to the
  golden bytes" oracle. Tests: `curvyo-connector-core/tests/family_bkdk_s3j.rs`, `dialects/tests.rs`, `translate_bkdk.rs`.
  **Decisions (Proposal).** (1) `FamilyRow.entry` is built now with `Plain` mapped to `mill_entry` and `modal::Reader` maps
  Smoothie and Duet to GRBL's reader until Q2 gives them their own; nothing reaches either before Q4. (2) The guide refusal
  uses the adrs.md C29 words ("tool change scenario B needs the change guide, which Smoothieware does not have yet"), which
  differ from `ux-notes.md` 8.5 (scenario labels, "the Touch plate change is not for Smoothieware yet"): the architect's later
  table wins; the sentence is one `format!` in `intake.rs::check_guide` if the lead wants the label. (3) The refusal is a
  new column `refuses_measuring_change`, true for Smoothie and Duet only, because LinuxCNC (and S7-C21 of `3q0n`) ignores a
  described change today and S3j-C16 says nothing else moves; the round trip treats the refusal as the expected answer for a
  described plate or sensor on those two. The refusal needs a stored config and a tool change in the job.
  **Left for later steps:** the `Reader` and `plain_entry` (Q2), everything of the links.
- [x] **Q2** Readers and the entry (S3j-C7, S3j-C8's lines, S3j-C13's reader). `modal/plain.rs`: `Reader::{Smoothie, Duet}` take
  their own lines first (Smoothie `G4 S<s>` and `M600`; Duet `M453`, `G4 P<ms>` divided by 1000, `M226`), then GRBL's
  `Modal::line`; a Smoothie `G4 P` is refused by its word ("Cannot rebuild the state before line n: G4 P"). `restart/plain.rs`:
  `plain_entry(modal, retract, dialect)` writes `mill_entry`'s order with `dialect.dwell_line`, no `M7` to `M9`, and
  `dialect.mode_line()` first. Tests first: `modal/plain_tests.rs` with the four Smoothie and the four Duet fixtures and a
  hand-written expectation table next to each (units, distance, plane, work system, spindle and direction, feed, position as far
  as the text gives it, the dwell, a line inside a drill series, the line after the pause); `plain_entry` line by line for both
  dialects; the GRBL and LinuxCNC entry bytes unchanged. Reader choice by `match` on the family, no trait.
  **Built (Q2, 2026-12-26).** `modal/plain.rs` (`Reader::{Smoothie, Duet}`: own words first, then GRBL's `Modal::line`;
  `G4 S` on Smoothie, `G4 P`/1000 on Duet feed `spin_up` only right after a spindle start and never touch `S`; `M600`,
  `M453`, `M226` are no-ops of the owning reader and unknown words of the other; Smoothie `G4 P` and Duet `G4 S` are
  refused by "G4 P" / "G4 S"). `restart/plain.rs::plain_entry` over a shared `spindle_entry` (`mill_entry` is now one call of
  it, bytes unchanged); `Entry::Plain(Dialect)` carries the dialect, `restart_run` calls it. Fixtures copied to
  `tests/fixtures/{smoothie,duet}_jobs/`. Tests: `modal/plain_tests.rs` (hand table for both readers, units, refusals),
  `restart/plain.rs` tests (line-by-line entries, GRBL entry unchanged). **Decisions (Proposal).** (1) The entry writes no
  coolant lines and no `M9`; (2) a `G4` line with other words is refused by its dwell word; (3) the program-lines fixture
  is `HeadPosition` (a G91 start), as GRBL's is. **Left:** `entry_plan.rs` keeps its `LinuxCnc`-only branch (no guide on
  these rows); the entry is not reached by a link before Q4/Q6.
- [x] **Q3** The virtual Smoothie (S3j-C9's double, the double's own test). `curvyo-connector-core/src/virtual_smoothie/`: pure,
  no I/O, wasm32; line in, `ok` once queued (32 blocks), `?` status, Ctrl-X and halt with `!!`, `M999`, `M600` (waits), `config`,
  `config-get`, `config-set`, `abort`, an error at a chosen line, a log of the moves it ran with times; motion through the virtual
  GRBL's public parse, arc and planner functions (their visibility is the only change outside the new module). Tests first: the
  moves it ran equal the job's moves in order for the two-part fixture, `!!` answers, `M999` clears, `abort` keeps the position,
  Ctrl-X loses it, the error line.
  **Built.** `virtual_smoothie/{mod,run,console,tests}.rs`, no visibility change in `virtual_grbl` (parse, arc and planner
  functions were already `pub`). Tests (11, `s3j_c9_*`): moves run equal the two-part job's moves in order (oracle: GRBL's
  `parse_line` and `arc_segments` read independently), 32-block window, `?`, Ctrl-X and `M112` then `!!` and `M999` (position
  stays lost), `abort` keeps the position, `M600` waits and holds until a line `M601`, `G4 S` and `G4 P`, the error line,
  `cat`/`config-get`/`config-set sd`, refusal by name. **Decisions (Proposal).** "config" is the constructor's config text plus
  the three console words; the error line counts received lines from 1; a spindle word or `G4` waits for the queue to run empty
  (as the virtual GRBL's); `G4 P` is milliseconds; assumptions are listed in `run.rs` (all unverified). **Left:** the
  `smoothie_virtual` example (pty and TCP, `--real-time`, `--error-at-line`) is Q4's, with the link.
- [x] **Q4** The Smoothie link and the held-job Stop (S3j-C1, C3, C4, C5, C6, C8, C9; C29 items 1, 2, 3, 10, 11, 12). `curvyo-connector-io`:
  `smoothie/stream.rs` and `job.rs` (pure: one line in flight, the lines streamed are the golden less blank and comment-only lines
  and the held `M600`, `?` only when no job line is in flight, Done only on `Idle` after the last `ok`, `error` ends interrupted after
  `Idle`, `!!` or `ALARM` ends at once with `ControllerReset`, Pause drains and shows Paused at `Idle`, Stop of a Paused job sends `M5`,
  Stop while moving sends Ctrl-X then `M999` and `ControllerReset`, tool change holds at `M600` with the Paused line and the comment);
  `SmoothieController` takes jobs, reports `Planner { blocks: 32 }`, `ControllerFacts { family: Smoothie }`, `HomingEnabled(Some(false))`,
  `Travel(None)`, `dialect_keys`; Busy between a settings step and a run; the "Not started: Smoothieware is halted (!!)" word;
  `Controller::abort_held` (default: today's Stop), `hub/stop_only.rs::abort_for_held_job` calls it, Smoothie sends `abort`; the hub's
  `.speaking(Gcode, Some(Spindle)).of_family(Smoothie)` and `set_require_home` false; example `examples/smoothie_virtual.rs` (pty and
  TCP, `--real-time`, `--error-at-line`). Tests first: pure stream and job tests (window, `ok` handling, every ending), then
  `tests/smoothie_jobs_bkdk_s3j.rs` over the double: every fixture's streamed lines equal the golden minus the named lines, Pause,
  Resume, Stop (both kinds), Continue from a Paused-then-Stopped job and from an `error`, refusal of the `NotForController` list
  with no byte sent, outputs refused with no byte sent, settings Read and Write still pass against the same double (S10b). Split
  `smoothie/mod.rs` if it passes about 500 lines.
  **Built (Q4, 2026-12-26).** `curvyo-connector-io/src/smoothie/`: `stream.rs` (the golden less blank and comment-only lines and
  the held `M600`, lines as written, each line checked: a line that is no G-code word, holds `!`, `~`, `?` or a control character is
  refused before any byte with "Failed at line n: ..."), `job.rs` (`Run`: `?` gate before the first line, one line in flight, `?`
  only while none is, Done and Paused and the tool change on `Idle`, `error` ends interrupted after `Idle`, `!!`/`ALARM` ends at once
  with `Alarm: Halted` and `ControllerReset`, Stop of a Paused job `M5`, Stop while moving Ctrl-X then `M999` with `ControllerReset`,
  120 s answer limit), `jobs.rs` (the controller's side: Busy both ways, `?` position to `MachinePosition`/`Position`, the halted
  board asked once a second until `AlarmCleared`, quiet 500 ms after a halting Stop), `console::Lines`. `SmoothieController` takes
  jobs (`takes_jobs`), tells `ControllerFacts{Smoothie}`, `Planner{32}`, `HomingEnabled(Some(false))`, `Travel(None)` on link-up and
  `dialect_keys`. `Controller::abort_held` (default: today's Stop), `hub/stop_only.rs` calls it, Smoothie sends `abort`; hub
  `machine_for` speaks Gcode/Spindle as `Family::Smoothie`; the machine's require-home rule skips Smoothie
  (`machine/mod.rs::refuses_unhomed`); `machine/zero.rs::change_comment` reads a `;` comment too, so the pause line says
  "Tool change: T2 Flat 3.175 mm" for the Smoothie dialect. Example `examples/smoothie_virtual.rs` (pty, or `--tcp <port>`,
  `--real-time`, `--error-at-line`). Tests: `smoothie/stream.rs` and `job_tests.rs` (pure), `tests/smoothie_jobs_bkdk_s3j.rs`
  (hub over the double: streamed lines equal the golden, Done on Idle only, error, halt, halted start, Pause, both Stops, held
  Stop `abort`, tool change, outputs refused, canonical job, Pause-Stop-Continue with the entry line by line, the controller with
  the settings dialogue: Read and Write against the double, Busy both ways, the abort line; Continue after an `error` too). Two older tests changed for accepted behaviour (job messages are no longer refused on Smoothie):
  `acceptance_3q0n_s10bc_tester.rs::motion_refused` and `smoothie_3q0n_s10b.rs::s10b_c07_only_stop...` drop the job messages. (The "Accepted behaviour this slice changes" list should name this S10b change; the product owner to add.) The `FamilyRow` has no column for "never reports homed": the one check in `machine/mod.rs` is a Proposal for the architect.
  **Decisions (Proposal).** (1) The `?` gate before a start: a halted board is "Not started: Smoothieware is halted (!!)", a
  board that runs something "Controller state: <word>"; nothing is cleared for the operator (Unlock stays refused). (2) After a
  halting Stop the board's answers are ignored 500 ms and a start in that time is "Smoothieware is still stopping". (3) Entry of a
  Continue: the head must be `Idle` after the entry before the job goes on (`EntryReached`). (4) Settings are refused while a
  job runs ("Smoothieware is busy with a job"). **Unverified (the double speaks it, not a board):** `ok` on queue, `?` form (also
  the comma form of V1 is read), `!!` and `ALARM` words, Ctrl-X then `M999`, `abort`. **Left:** the `smoothie_virtual` example is
  run by hand only (no automated pty/TCP test); the virtual board cannot run the hand-typed `G91` plus absolute arc of
  `cnc_smoothie_program_lines.gcode` (it answers `error`), so that fixture is checked as a streamed prefix, and `tool_change`
  runs to Done; S3j-C14's app side (`can_send`, frontend table) is Q7's; the `3q0n` S10c Duet stop test is Q6's.
- [x] **Q5** The virtual Duet (S3j-C10 to C13's double). `curvyo-connector-core/src/virtual_duet/`: pure, no I/O, wasm32; an
  HTTP/1.1 server on bytes (keep-alive and close-after-each-response modes, `Content-Length` bodies): `rr_connect` with a session
  key and the `err` answers, `rr_upload`, `rr_download`, `rr_gcode` (`M32`, `M24`, `M25`, `M0`, `M112`), `rr_reply`, `rr_model` for
  `state.status`, `job` and `move.axes`, `M226` pausing, an unhomed switch, a read-back that differs, an error at a chosen line,
  a log of moves with times. Tests first: each request and answer by bytes, the status sequence of a job, `M0` only after `paused`,
  the logged moves equal the job's moves in order.
  **Built (Q5, 2026-12-27).** `curvyo-connector-core/src/virtual_duet/{mod,http,job,tests}.rs`: `VirtualDuet::new(keep_alive)`,
  `receive(bytes)` (HTTP/1.1 on bytes, `Content-Length` bodies, two requests in one write, a split body waits, chunked is
  `400`), `advance(seconds)`, `take_output`, `closed`/`accept` (close mode ends the connection after each response, the session
  stays), `requests` and `gcodes` logs (the status each `rr_gcode` line met), `executed()`. Routes: `rr_connect` (key, `err 1`
  password, `err 2` full, `without_session_key`, `expire_session` for the `401`), `rr_upload`, `rr_download` (`404`,
  `corrupt_readback`), `rr_gcode` (`M32`, `M24`, `M25`, `M0`, `M112`, `M999`), `rr_reply` (dropped after 1 s), `rr_model` for
  `state.status`, `job` (`filePosition`, `lastFileName`, `lastFileAborted`, `lastFileCancelled`) and `move.axes` (`set_unhomed`,
  `set_axes`). Motion is the virtual Smoothie's engine (two `pub(crate)` accessors added there); the reader feeds it a line at a
  time while it has room, `M453` and `M226` go in as blank lines so a scripted error line is the file's line number. `M226` pauses
  after the moves before it. Tests (20, `s3j_c10_*` to `s3j_c12_*`): each request by bytes, status sequence, `M0` met at `paused`,
  moves equal the job's in order, `M226`, error reply, reply drop, halt, both transport modes. **Decisions (Proposal).**
  (1) An engine `error:` line becomes an `Error:` reply and the file goes on (the link's Stop is the client's job, as the ADR
  says); (2) `M24` resumes at once, no `resuming`; (3) `lastFileName` is the full `0:/gcodes/...` path. **Unverified:** every
  Duet word (the wiki pages and the remembered `M`-codes, ADR fmbs). **Left:** an unhomed double only reports `homed:false`, it
  does not refuse moves; the `duet_virtual` example (TCP, `--real-time`, `--error-at-line`, `--unhomed`) is Q6's, with the link.
- [x] **Q6** The Duet link (S3j-C10 to C13; C29 items 4 to 7, 13, 14). `curvyo-connector-io`: `duet/http.rs` (one keep-alive stream,
  `Content-Length` only, session and `X-Session-Key`, one reconnect on `401`), `duet/response.rs` (the answers, with the words
  "The Duet answered in a form Curvyo does not read", password and session causes), `duet/run.rs` (idle check, upload to
  `0:/gcodes/curvyo-job.g`, read-back and compare, `M32`, wait up to 5 s for `processing`; poll `state.status`, `job`, `rr_reply`,
  `move.axes`; progress by the line-start table and the entry offset; Done only with `lastFileName`, neither `lastFileAborted` nor
  `lastFileCancelled`, and no `Error:` reply; Pause `M25`, Resume `M24`, Stop `M25` then `M0`, an `Error:` reply runs that Stop;
  interrupted after 10 s without an `rr_model` answer), `DuetController` takes jobs and reports `Planner { blocks: 20 }`,
  `ControllerFacts`, `Travel` from `move.axes`, `Homed` or `NotHomed`; `controller_link` reads 0 bytes as the end of the stream for the
  Duet endpoint only (a close with no request in flight reopens silently, `link(false)` keeps the run); Continue job through
  `curvyo-continue.g` (`WrongState` "Duet is not homed", the retract from `max`, else "Retract height unknown"); `abort_held` sends
  nothing; Stop with no job is `rr_gcode?gcode=M112` on the session stream (S10c-C8's request bytes and the test
  `s10c_c08_stop_is_one_request_and_names_the_host` change, recorded in the spec's accepted-behaviour table in this commit); the hub
  choice with `.of_family(Duet)`; example `examples/duet_virtual.rs` (TCP, `--real-time`, `--error-at-line`, `--unhomed`). Tests first:
  pure tests of `http.rs`, `response.rs`, `run.rs`, then `tests/duet_jobs_bkdk_s3j.rs` over the double in both transport modes
  (keep-alive and close), each fixture's uploaded bytes equal the golden `cnc_duet_*.g`, the refusal list, Stop and Pause paths, the
  `M226` pause line, a mismatch, a non-idle board, the unhomed Continue. Keep `duet/` under about 500 lines per file, or justify.
  **Built (Q6, 2026-12-27).** `curvyo-connector-io/src/duet/`: `http.rs` (the six requests with percent-encoded queries and
  `X-Session-Key`; a parser that reads responses split over any reads, `Content-Length` only, chunked or lengthless is
  "The Duet answered in a form Curvyo does not read"), `response.rs` (`rr_connect` `err` 1 "asks for a password" and 2 "no free
  session", `state.status`, `job`, `move.axes` with homed, the box, machine and user position, the `Error:` line, the `Fail` words),
  `client.rs` (the session: connect on the first request, one reconnect on `401`, one request in flight, 8 s answer limit (30 s
  upload), a request held while the board closes, `board_closed`), `run.rs` (gate: `state.status` idle and a baseline `job`;
  upload to `0:/gcodes/curvyo-job.g` (`curvyo-continue.g` for a Continue, `entry_file::entry_text` shared with LinuxCNC), read
  back and compare, `M32`, 5 s for `processing`; polls `state.status`, `rr_reply` (twice a cycle, the board drops it), `job`,
  `move.axes`; Done only on idle after processing, `lastFileName` the file, neither aborted nor cancelled, no `Error:`; Pause
  `M25`, Resume `M24`, Stop `M25` then `M0` once paused (`M0` at once when held), an `Error:` reply runs that Stop; `M226` at
  the line the reader stands after is `ChangeHeld` with Progress `line - 1` (the comment before it is the machine's);
  interrupted after 10 s without an `rr_model` answer), `jobs.rs` (priority Stop, run, axes poll every 2 s; Homed or NotHomed as a
  level, `Travel` and `MachinePosition` from `move.axes`), `mod.rs` (`DuetController` takes jobs, `Planner{20}`,
  `ControllerFacts{Duet}` once per real link-up, `dialect_keys`, `abort_held` sends nothing, a settings write is refused while a
  run is in flight). Seam: `Controller::board_closed` (default false) and `Hub::board_closed`; `controller_link` reopens at once
  and silently when the Duet endpoint reads 0 bytes and the controller says nothing is lost (a close that was announced by
  `Connection: close`, or none in flight), else the old path (`hub.lose`, which keeps the run); `Advance::reopen` for a timeout
  or an unreadable answer (the stream is closed and opened again, the controller stays). Hub `machine_for` has the Duet arm
  (`.speaking(Gcode, Spindle).of_family(Duet)`). `curvyo-connector-core` `virtual_duet`: `move.axes` gains `machinePosition` and
  `userPosition` (the double has no work offsets). Example `examples/duet_virtual.rs` (`--tcp`, `--real-time`,
  `--error-at-line`, `--unhomed`, plus `--close` for the other transport mode; smoke-tested by hand with two requests only).
  Tests: pure `http.rs`, `response.rs`, `client.rs`, `run_tests.rs`, `tests.rs`; `tests/duet_jobs_bkdk_s3j.rs` (hub over the
  double, both transport modes, the reopen as `controller_link` does it: fixtures uploaded as their golden, mismatch, refused
  upload, password, full sessions, halted board, Pause/Resume, Stop `M25` then `M0`, held-job Stop sends nothing, Stop with no
  job `M112`, `Error:` reply, `M226`, Pause-Stop-Continue entry file, unhomed Continue, lost and reopened link, 10 s silence, a
  fast board). Changed older tests are listed in the spec's accepted-behaviour table (S10c-C8), among them tester-owned
  `acceptance_3q0n_s10bc_tester.rs`. **Decisions (Proposal).** (1) `rr_connect` uses the default password `reprap`; a board with
  another is "The Duet asks for a password" (no password setting exists). (2) A Stop that finds the idle poll still connecting
  takes its place, so `M112` rides the first connect; a Stop behind a request in flight waits for its answer (at most 8 s).
  (3) `M32` lost with the connection is not asked again: the polls decide (5 s). (4) A job shorter than a poll can look like
  "did not start" unless the board names a last file that differs from the gate's. (5) The run polls `move.axes` for the head's
  place; without it Continue says "No position from the machine". **Unverified:** every Duet word, the 60-block planner,
  `rr_connect?password=reprap`, keep-alive across a reopen. **Left:** a Duet that stays unreachable during a run is not ended
  by the 10 s rule (no turn of the controller while the link is down); `config.g` over `rr_download` is not built; the 8 s Stop
  wait behind a hung poll; no automated test drives `duet_virtual` over a real socket; `duet/run.rs` is 643 lines (one state machine, no tests inside; its
  Stop/Ending/pause methods could move to `run/stop.rs` in a refactor, left for the lead's call).
- [x] **Q7** The app (S3j-C14; `ux-notes.md` 8.1 to 8.10). `curvyo-cnc-core` `gcode/dialects/{smoothie,duet}.rs`: `can_send` true
  (`3q0n` S10a-C1's tests change with it); `curvyo-editor-wasm` `session/output/send.rs`: the key cause matrix of 8.3 as one table key
  to controller name replacing the `mill-linuxcnc` checks, the spindle-only words, "This machine needs a newer connector" from
  `ControllerInfo.name` with `dialect_keys` absent, the output cause; the body line "Tool change · Manual"; the Machine pane Settings
  only by family; the job block's "Paused at line n: Tool change: T2 ..." and "Not started:" and "Failed at line n:" words;
  `frontend/src/lib/machineControls.ts`: Home, Jog, Frame and Unlock greyed "Not for Smoothieware yet" or "Not for Duet yet", Resume
  enabled at a change, the Smoothie Continue goes to the Workpiece step and the Duet's "Not homed" step, the Require Home row is not
  offered for a Smoothie connector (no code greys it; it is set in `connector.toml`); the design-system rows of 8.10 in `docs/design-system.md`. Tests first: the pure `send.rs` cause table per page and
  connector pair, the lib vitest for `machineControls.ts`, one wasm test per word; no browser check unless the lead asks for one.
  **Built (Q7).** `curvyo-cnc-core`: `can_send` true for `smoothie` and `duet` (the four dialect tests that listed it changed with
  it). `curvyo-editor-wasm`: `send.rs` holds one table `CONTROLLERS` (key to name) and the key cause is the matrix of 8.3 (`drives_cause`,
  replacing the `mill-linuxcnc` branch); the spindle-only words per controller (`spindle_only_cause`); `NEEDS_NEWER_CONNECTOR` (kept in
  `send/canonical.rs`, now shared) for a Smoothieware or Duet connector with no dialect keys, from the new `set_send_controller_name`
  (`ControllerInfo.name`, wasm setter and `useSendJob`); `fields.rs` `manual_change_field`: "Tool change · Manual" when the dialect
  sends; the pane's `Link.linuxcnc` became `settings_only` (all three controllers). Frontend: `machineControls.ts` `withoutMotion` and
  `notForController` replace `NOT_FOR_LINUXCNC` at every site (Home, Jog, Frame, Unlock, Continue's New tool and Workpiece moved, the
  Settings-only flag); `cannotHome` is true for Smoothieware (UX 8.6); `drivesLinuxcnc` stays for LinuxCNC's own causes. Resume at a
  change needs no code: the hold form carries `tool_change`, never `wait`. Tests: `tests/smoothie_duet_bkdk_s3j.test.ts`, two tests
  in `cnc/slice8_tests.rs` (matrix, spindle-only, older connector), the tool-change line in `change_setup_tests.rs`. Design-system
  rows of 8.10 (Controllers without Curvyo motion, Send button causes, Output format pick, Job list).
  **Left from Q7 (not built):** the output cause of 8.3 and 8.7 ("Output 1: Smoothieware takes no outputs yet" on Send and Export,
  the Outputs group's state row, Add output greyed) is not drawn, as LinuxCNC's is not (technical-debt, slice 2); the connector refuses
  at the press by name, so nothing drops silently. The job block's "Failed at line n", "Not started:" and "Paused at line n" words
  are the connector's own and drawn by the built code; no new word was added there. "Controller state: Processing" on a busy Duet
  depends on the connector putting that word in the status detail (not checked here). No browser check.
- [x] **Q8** The guide and the gate (S3j-C15, S3j-C16). `docs/guides/connector-without-a-machine.md` section "Smoothie and Duet
  without hardware" (commands, the demo path Send, Start, Pause, Stop, Continue job for each double, and the statement that both
  doubles are written from the firmware documentation and not from firmware); one end-to-end test per double (Send, Start, Done, the
  log equals the page's moves; the tool change fixture holds and continues; Pause then Stop then Continue); `docs/technical-debt.md`
  rows kept; spec `Status:` and the S3j-C16 correction (`connector.toml` 11); then the full gate of CLAUDE.md section 7 once, and
  `wasm32` builds of the `*-core` crates.
  **Built (Q8).** Guide section "Smoothie and Duet without hardware" in `docs/guides/connector-without-a-machine.md` (commands,
  `connector.toml`, the demo path per double, the not-firmware statement, the `machine-simulations` note). One new end-to-end
  test per double, `s3j_c15_a_sent_page_runs_to_done_and_the_boards_moves_are_the_pages_moves` in `smoothie_jobs_bkdk_s3j.rs` and
  `duet_jobs_bkdk_s3j.rs`: both fixtures sent, started, Done, and the board's executed moves contain the page's `G0`/`G1` end points
  in order (an arc's end is the board's own rounding, so after an arc X and Y match anything). The tool-change and
  Pause-Stop-Continue legs were already tests of Q4 and Q6 (`s3j_c5`, `s3j_c8` Smoothie; `s3j_c12`, `s3j_c13` Duet). Spec: S3j-C16
  corrected to `connector.toml` 11; `Status:` says built, PR pending (the lead sets `Done (PR #n)`). `docs/technical-debt.md` rows
  of slice 3 kept. **Left:** the guide's commands were not run end to end with the app; the output cause of Q7 stays undrawn.

### Slice 3, fix round 1 (implementer, 2026-12-27)

Tester F2: Duet `Planner` 60 to 20 (a stop at line 60 proposed line 1, "Starts at the head position"); test
`s3j_c13_a_stop_at_line_60_proposes_a_line_after_the_first_move`. F1: the guide applies the config with `curvyoctl` (no `--pair` on a
configured folder); the examples print the moves they run (F4). Architect 1 to 4, 6, 7: `FamilyRow.reports_homed` in place of the Smoothie
check, `guide` column removed, plain reader refuses `M7`/`M8`, `Dialect::dwell_line(Dwell)`, ADR fmbs and C29 corrected, debt rows.
Architect 5: `duet/run/end.rs` and `canonical/intake/checks.rs` split out; the rest justified in the debt file. UX 1 (older-connector cause
asked last), 2 and 3 (Duet words follow C29; ux-notes 8.4, 8.5, 8.9 follow), 6 (design system). **Left, for the lead:** F3 (the spec's
file-name wording vs ADR decision 4; the spec was not restated), UX 4 (scenario letter vs label: C29 and the tester's test
`s3j_c5` say the letter), UX 5 and architect 8 (debt rows), F5 (debt row), F6 (no tester test for scenario D, the modal hand tables,
the add-on marker refusal).

### Validation (slice 3)

Goldens: the eight dialect goldens of today are the oracle for the streamed lines and the uploaded bytes; hand-written expectation
tables next to the two readers; recording doubles for the entry lines and the held-job Stop. All firmware behaviour is
**unverified against real firmware** (ADR fmbs); nothing here proves a board agrees. No timing test is added; the `--real-time`
switch of the examples is for the customer's demo only. Not verifiable without hardware: the meaning of Smoothie's `ok`, the
buffer size, whether `?` is followed by `ok`, Duet keep-alive and the `M0`-after-`M25` Stop.

### Open for the product owner (blocks the tester, not the build)

Restate S3j-C4 and C8 and the demo (Pause, Stop, Continue job), C11 (fixed names), C12 (Done, Stop), C13 (retract source), C16
(`connector.toml` 11), C3 (one line in flight) and C2's "lines streamed" to C29 items 1 to 14; add S10c-C8 to "Accepted behaviour
this slice changes".

### Fix round 2 (slice 3)

Done: the spec's S3j-C3, C4, C5, C11, C12, C13 and C16 restated to C29's words (architect 1; F3, the retract deviation); the C29 Hub
row and the Require Home notes (architect 2, UX 4: the row is not offered for Smoothie, no code greys it); ux-notes 8.5's file names
(architect 3). Code: `restart/mill.rs` split (architect 4, `intake.rs` dropped from the size row), `Dialect::dwell_line` doc
(5), `head(modal, coolant_words)` and `modal::plain::read(Reader, ..)` (6); UX 1: a pending Pause reads "Pause after homing" only
unless the status says `wait: draining` (new additive `Wait` value, `Event::PauseDraining` from the Smoothie and Duet links; `pauseWaitsForHoming`), a vitest per controller and a core test; the 0133 tests stay unchanged; UX 2 (Proposal): the block reads Running from
the press (ux-notes 8.5 restated) and a Stop before `M32` ends Stopped with no interrupted row (`Event::StoppedBeforeStart`);
UX 3: the guide refusal names the Set up label ("Line n: the Touch plate change is not for Smoothieware yet"); the s3j_c5 tests
(`family_bkdk_s3j.rs`, the tester's `acceptance_bkdk_s3j_tester.rs`) and `round_trip.rs` follow the new words, the tester's
file only in its expected string and test name.
Not done, for the lead: architect 7 (the `ConnectionAborted` reopen in `Link::turn` needs a socket; only the `duet_virtual`
example over TCP proves it, say so in the PR); tester gaps C14, C15 (browser, curvyoctl pairing need a browser or credential
store the VM lacks) and C9 (pty: the `smoothie_virtual` example on a pty is a manual check); C7's arbitrary-line states are
covered by the developer's `modal/plain_tests.rs` (the reader is `pub(crate)`). F5 (Duet error line) stays accepted.

### Fix round 3 (slice 3, implementer, 2026-12-26)

Closed from the verify findings (architect 1 to 5, UX 1 to 6, tester gaps):
- Architect 1: the additive wire value `Status.wait: "draining"` (`Wait::Draining`) and its older-peers line are in ADR fmbs (e7py amend line,
  decisions 5 and 6, Older peers, Wire), the ADR index row, adrs.md C29 "Not touched" and S3j-C16.
- Architect 2 (lead decision): `require_home` on Smoothieware prints one Warn line at link-up (`Machine::require_home_is_inert`, printed in
  `Hub::rebuild`); test `curvyo-connector-io/tests/require_home_notice_bkdk_s3j.rs` (named on Smoothieware, silent when off and on the Duet).
- Architect 3: the size bullet of `docs/technical-debt.md` is corrected (see the list below). Architect 4: `position_of` and the Duet's
  `Axes.position` carry `[Millimetres; 3]` (the debt row's sentence about it is gone). Architect 5: one debt row (LinuxCNC ignores a plate
  or sensor description).
- UX 1: line 0 of a stopped job reads "Stopped" or "Stopped by <client>" (`connectorText.ts`; vitest in `job_end_words_s6.test.ts`). UX 2:
  `machineStep` and `continueCause` take "<name> is not homed" of the controller as "Not homed" (vitest in `smoothie_duet_bkdk_s3j.test.ts`).
  UX 3: the "Accepted behaviour this slice changes" rows of the spec carry the Tool change body line **(Proposal)**. UX 4: design-system rows.
  UX 5: ux-notes 8.5 and 8.9 follow the built words. UX 6: two comments say "a controller Curvyo does not move".
- Tester gaps: C9 serial half, `curvyo-connector-io/tests/smoothie_pty_bkdk_s3j.rs` (the connector as a service, `smoothie-serial` on a real
  pseudo-terminal, the virtual Smoothie behind it: a settings read and a sent job to Done). Architect 7 (`ConnectionAborted` reopen):
  `controller_link.rs` unit test over a loop-back stream of the virtual Duet, no socket needed. No seam was added anywhere. C7's modal
  tables stay the developer's `modal/plain_tests.rs` (the reader is `pub(crate)`; a seam would be API for a test only; the hub-level Continue
  tests of C8 and C13 reach it). C14 and C15 need a browser and a credential store: not testable here.

### Known for the PR (Slice 3: Smoothie and Duet jobs)

- **Over-size files, kept (reasons):** `curvyo-connector-io/src/duet/run.rs` 512 (one state machine, its end and Stop phases already in
  `run/end.rs`); `curvyo-editor-wasm/src/session/output/send.rs` 528 (the key-to-controller table and its cause functions, three copies in debt);
  `curvyo-connector-core/src/machine/event.rs` 501 (one enum of events, +2 events this slice); `curvyo-connector-core/src/restart/mod.rs` 503
  (519 before the slice, now smaller); `curvyo-connector-io/src/hub.rs` 724, `curvyo-connector-core/src/machine/mod.rs` 582 and
  `curvyo-editor-wasm/src/session/machines/fields.rs` 696 (over 500 before, wiring or one table, grown by a field or a match arm each; the hub's
  logic sits in `hub/*`); `curvyo-connector-core/src/virtual_duet/tests.rs` 510 (a test file); frontend `connectorText.ts` 757,
  `machineControls.ts` 518 and `MachineControls.tsx` 505 (tables of words and causes, over before). **Over-size functions:**
  `virtual_duet/http.rs` `receive` 63 and `respond` ~61 (one `match` on the request line), `smoothie/mod.rs` `command` 65 (one `match` on the
  command). All in the debt row "Sizes over the CLAUDE.md section 5 guides"; each is a table or one state machine.
- **Proposals (vetoable at the demo):** family table `FamilyRow` with `reports_homed`, `refuses_measuring_change`, `homed_at_controller`; the
  plain entry writes no coolant lines and no `M9`; the `?` gate and "Smoothieware is halted (!!)", "is still stopping" (500 ms), "Controller state:
  <word>"; Smoothie settings refused while a run is active; Duet default password `reprap`, a Stop behind a request waits at most 8 s;
  the two fixed Duet files `curvyo-job.g` and `curvyo-continue.g`; `Planner { blocks: 20 }`; the connector's words ("Failed at line n: ...",
  "Not started: ...", "The Duet did not answer", "Duet is halted", "The Duet ended the job early", "The Duet did not stop", "Smoothieware did not
  answer"); `Wait::Draining` and the Running-from-the-press block; a Stop before `M32` ends Stopped with no interrupted row (line 0 worded
  "Stopped"); the scenario's Set up label in the guide refusal; the body line "Tool change · Manual" (UX 3); the require_home Warn line; the
  `[Millimetres; 3]` positions; the debt rows.
- **Accepted behaviour changed:** `3q0n` S10a-C9, S10b-C7, S10c-C8 (job messages accepted on Smoothie and Duet), S10a-C1 `can_send` true for both,
  S10c-C8's changed Duet Stop request bytes (item 14, tests changed as listed in the spec), the Tool change body line (Proposal), Send and Export
  agree on the Smoothie and Duet text. Wire: additive only, `Status.wait: "draining"` and the two `dialect_keys`; an older app shows "Pause after
  homing" while a board drains.
- **Not checked / unverified:** every firmware word (the doubles are written from documentation, not from firmware; no simulator in
  `curvyo/machine-simulations` yet); S3j-C14 in a browser (Send to machine enablement and its greyed words) and S3j-C15 with a paired app (no
  credential store in the VM); the full gate was run by the implementer once at the end (see the commit), the tester's runs are rounds 1 to 3;
  the `smoothie_virtual` and `duet_virtual` examples on a pty are covered for Smoothie only by `smoothie_pty_bkdk_s3j.rs`, the Duet's
  over TCP by the tester's rig; a Duet Continue job on the real-time double takes over 40 s (a driver timeout, not a defect); the
  `ConnectionAborted` reopen is tested over a loop-back stream, not a Windows socket.

## Slice 4: Further G-code laser dialects (S4-C1 to S4-C15; ADR zy8h; adrs.md C30; `ux-notes.md` section 9)

Written 2026-12-27, not built. Read with adrs.md C30 (its eleven decisions restate S4-C2 to S4-C6, C9, C12 and the "Marlin has no
air words" example; where the spec text and C30 differ, C30 wins until the product owner restates). Every firmware word is
unverified (ADR zy8h); doubles show only that Curvyo speaks the words it chose, and each criterion resting on one says so in the
PR. No new crate, trait or dependency; wire, `format_version` (110), config format 2, canonical `[1, 2]` and `connector.toml` 11
stay. Each step is one commit (`git commit -s`, scope = crate) that leaves the crates it touches green (fmt, clippy, nextest of
those crates with `-E 'package(<crate>)'`, `wasm32` build for `*-core`); the full gate runs once in step 8. Core logic: the
failing test or golden first; every writer gets a golden (bytes, or a `.txt` refusal fixture). The oracle for "nothing else moves"
(S4-C1, S4-C15) is every existing laser golden and the slice 1 to 3 acceptance tests, run unchanged after every step.

Affected: `machine-formats-core`, `curvyo-connector-core`, `curvyo-connector-io`, `curvyo-laser-core`, `curvyo-document-core`,
`curvyo-editor-wasm`, `frontend` (thin), `docs/guides`, `docs/technical-debt.md`, `docs/design-system.md`.

- [x] **L1** The table, behaviour-preserving (S4-C1, S4-C7). `machine-formats-core`: `laser/dialects/{mod,grbl,grblhal}.rs` with
  `LaserRules` (columns of ADR zy8h decision 1 that GRBL and grblHAL need: `name`, `home`, `units`, `plane`, `power`, `modes`,
  `scale`, `air`, `pin_outputs`, `analog_air`, `hooks`), `PowerWords`, `Scale`, `Modes`, `AnalogAir`; `Dialect` and `ALL` move
  there; `Dialect::row()` one `match`; `laser/grbl.rs` renamed `laser/writer.rs` and reads the row (`write_grbl`,
  `write_grbl_marked` become the private `write_marked`; `laser::write`, `s_value`, `coordinate` keep names and bytes);
  `translate.rs::air_of` asks `analog_air` instead of `dialect == GrblHal`. Tests first: new `tests/laser_dialect_guard.rs` (no
  `M`, `$` or `G` word literal in `laser/writer.rs` and `translate.rs::laser` except `G0 G1 G90 G91` and the letters; it fails
  first because the words are still in the writer), a row test per GRBL and grblHAL column. Oracle: every `laser-grbl` and
  `laser-grblhal` golden and `canonical_laser.rs` byte-equal, unchanged.
  Built (L1): `laser/dialects/{mod,grbl,grblhal}.rs`, `laser/grbl.rs` renamed `writer.rs` (private `write_marked`, `write_grbl*` removed,
  no caller), `air_of` asks `analog_air`, `tests/laser_dialect_guard.rs` (failed first on 13 words). Only the columns the two rows
  read now exist (`home`, `units`, `plane`, `power`, `scale`, `air`, `pin_outputs`, `analog_air`); `name`, `modes`, `hooks`
  come with their first reader (L3), `Fraction`/`Fixed`/`Inline`/`Motion` and `Option` columns with L2 (no dead code under
  `-D warnings`). Gate part: fmt, clippy workspace, nextest of machine-formats-core, laser-core, connector-core (3433 pass,
  goldens unchanged).
- [x] **L2** The three new rows and the writer's power words (S4-C2, S4-C3, S4-C4 bytes, S4-C7). `laser/dialects/{smoothie,
  fluidnc,marlin}.rs`; `Dialect::{Smoothie, FluidNc, Marlin}` with keys, `parse`, `ALL` in the pick's order. `writer.rs`:
  `PowerWords::Inline` (`M3 I S0` / `M4 I S0`, no `M5`/`M3` around travels, end `M5 I`), `PowerWords::Motion` (no start,
  toggle or end word, `G1 ... S0` for an unburned stretch), `Scale::Fraction` (`S0.500`), `Scale::Fixed(255)`, `units` and
  `plane` off for Marlin, `{s_max}` fills per scale. Tests first: writer-level goldens in `tests/fixtures/` (`laser_fluidnc_*`,
  `laser_smoothie_*`, `laser_marlin_*`, from the program of the existing `laser-grbl` golden minus air for Smoothie), a comparison
  test that `laser-fluidnc` equals `laser-grbl` byte for byte and says which lines differ if not (S4-C3), the three facts of
  S4-C3 (Smoothie `S` fraction and no `M4`, Marlin integer 0 to 255 with inline words), `parse` of unknown `laser-xyz` and
  `mill-smoothie` for a laser job stay `UnknownDialect`/`DialectMode` (S4-C7). No refusal here (that is L3).
  Built (S4-C2 bytes, S4-C3, S4-C4 bytes, S4-C7): `laser/dialects/{smoothie,fluidnc,marlin}.rs`; `Dialect::{Smoothie, FluidNc,
  Marlin}` with keys and `ALL` in the pick's order. `PowerWords::{Inline, Motion}` with `start/mode/travel_off/end` helpers,
  `Scale::{Fixed, Fraction}` with `s_max`, `home`, `units`, `plane` and `air` are `Option` columns (Smoothie: no home, no air;
  Marlin: `G28`, no units or plane). `writer.rs` keeps the controller's `S` as `Option` (unknown until a start word sets it: Smoothie
  writes the first `S` itself). FluidNC's row is `grbl::ROW` itself. Tests first in `tests/laser_dialects.rs`: nine goldens
  `tests/fixtures/laser_<dialect>_{dynamic,constant}.gcode` (Smoothie has no constant one), the byte-for-byte FluidNC comparison
  naming differing lines, the Smoothie and Marlin facts, home words, `{s_max}` per scale, `UnknownDialect`/`DialectMode`.
  Obsolete code removed: the writer's `off` field and `Spindle`-only destructuring. `curvyo-laser-core` `format_of` returns
  `Option` (no profile holds the three yet, so a config naming one leaves the profile's pick unchanged until L6: not a silent
  product path, nothing writes such a config before the pick exists).
  **Left (by design, for L3):** `AnalogAir::Refuse` and `hooks` columns do not exist yet, so the three rows carry `analog_air: Drop`
  and the translation does not yet refuse air, constant power or homing on a row without the word (the writer skips the word,
  with an `invariant:` comment). Until L3 lands, do not route a job to these keys.
- [x] **L3** Refusals by name and the canonical goldens (S4-C2 canonical, S4-C4, S4-C5, S4-C6). `machine-formats-core`
  `gcode/canonical/translate.rs::laser`, `canonical/outputs.rs` (`Route.hooks`), `refusal.rs`: air on a row without `air`,
  analog air on `Refuse`, any output or marker on a row without `pin_outputs` and `hooks` ("<D> takes no outputs yet"; FluidNC
  keeps GRBL's marker, pin words get S2-C4's words), constant power on a row without it, a homing job on a row without `home`,
  each `NotCanonical` with the line and `row().name`, before any byte. Tests first, goldens in `tests/fixtures/canonical/` named
  in C30 (`air_pump.laser-{fluidnc,marlin}.gcode`, `air_pump.laser-smoothie.txt`, `air_no_pump.laser-smoothie.gcode`,
  `raster_grey_m3.laser-{fluidnc,marlin}.s255.gcode`, `raster_grey_m3.laser-smoothie.txt`, `raster_grey_m4.laser-{fluidnc,
  smoothie,marlin}.s255.gcode`, `laser_home.laser-{fluidnc,marlin}.gcode`, `laser_home.laser-smoothie.txt`), header and footer
  lines with `{s_max}` per dialect (S4-C4), a `SubmitJob` dialect-text job unchanged (S4-C5), `laser-grblhal` unchanged. The
  `.txt` refusals and the words of C18's rows are the table the tests quote.
  Built (S4-C2 canonical, S4-C4, S4-C5, S4-C6): `gcode/canonical/row_refusal.rs::first` runs in `translate.rs::laser` before the
  writer and wins ties and earlier lines over the writer's own refusal. New `Reason::DialectCannot` (text "<name> <what>", `Line n:`
  prefix as for all), `Parsed.home_line`, columns `name` and `hooks` and `AnalogAir::Refuse` (FluidNC, Smoothie, Marlin; `air_of`
  keeps the drive, the refusal reads it, so `Facts.air` is covered too). Refused by name: air assist (`M8`/`M9` or the pump marker)
  on a row without `air`; analog drive on `Refuse`; any marker or output word on a row with neither `hooks` nor `pin_outputs`, and
  the pump marker with a hook drive on such a row; `M3` on a row without a constant mode; `(curvyo home)` on a row without `home`.
  FluidNC keeps GRBL's marker and refuses a pin word with S2-C4's words. Tests first in `tests/laser_dialect_refusals.rs`, goldens
  in `tests/fixtures/canonical/`. **Deviations from C30's file list (Proposal):** `air_no_pump.ngc` has `M8`, so Smoothie cannot
  have `air_no_pump.laser-smoothie.gcode`; it is `air_no_pump.laser-smoothie.txt` (refusal) and the bytes golden is the new
  `no_air.laser-smoothie.gcode` (job `no_air.ngc`). Marlin reaches no hook, so `air_pump.laser-marlin.gcode` is
  `air_pump.laser-marlin.txt` ("Line 5: Marlin takes no outputs yet"); Marlin's M8/M9 bytes are `air_no_pump.laser-marlin.gcode`.
  `laser_home.laser-smoothie.txt` says Line 3 (the `(curvyo home)` line).
  **Left:** S4-C5's `SubmitJob` dialect-text job (passes through unchanged) belongs to L4/L7 (connector, not this crate); route
  jobs to the three keys is now safe from this crate's side. The wasm target clippy was not run (no change to editor-wasm).
- [x] **L4** Family, intake, database keys (S4-C9 connector half, S4-C11 first half, S4-C15). `curvyo-connector-core`:
  `intake.rs::s_max_of(mode, dialect, reported)` asks `$30` only for `Scale::Controller` (GRBL, grblHAL, FluidNC);
  `family.rs`: Smoothie `laser` true, new column `laser_continue` (Grbl, GrblHal true), `dialect_keys(Grbl)` + `laser-fluidnc`,
  `dialect_keys(Smoothie)` + `laser-smoothie`, `default_key(Laser, Smoothie)` = `laser-smoothie`; the S3j-C2 laser
  `ModeMismatch` stays for LinuxCNC and Duet only; Set refuses `laser-marlin` anywhere and `laser-fluidnc` on grblHAL with "This
  controller does not take laser-marlin"; `machine_db/default_key.rs` maps `fluidnc`, `smoothieware`, `marlin` (every other key
  `None`, the `cac8` "never GRBL" test keeps its meaning). Tests first: `family_bkdk_s4.rs` (per family and key), `s_max_of` per
  row, the list of changed old tests named in the PR (S3j-C2 sentence, `cac8` "not supported yet" list). Oracle: slices 1 to 3.
  **Built (L4):** formats `laser::Dialect::scales_to_controller()` and `default_key(Laser, Smoothie)` = `laser-smoothie`;
  connector `family.rs` columns `laser` (Smoothie true) and `laser_continue`; `dialect_keys` Grbl + `laser-fluidnc`, Smoothie +
  `laser-smoothie`; `intake.rs::s_max_of(mode, key, reported)` asks `$30` only for GRBL, grblHAL and FluidNC rows; `default_key`
  maps laser `fluidnc`, `smoothieware`, `marlin`. Tests `tests/family_bkdk_s4.rs`: columns, keys, Set and job refusal of
  `laser-marlin` anywhere and of a key at the wrong family, the Smoothie and FluidNC goldens byte for byte, `$30` rule. Changed old
  tests (list for the PR): `acceptance_bkdk_s3j_tester` (Smoothie keys list; the laser `ModeMismatch` loop is the Duet only),
  `family_bkdk_s3j` (same), `canonical_bkdk::s1_c38` (GRBL lists `laser-fluidnc`), `translate_bkdk` (Smoothie laser default key).
  The `cac8` CNC "not supported yet" list is unchanged (it maps mills; the laser side of it is L6). **Proposal:** the key refusal
  keeps S1b-C23's existing words ("laser.dialect: laser-marlin is not for a GRBL controller"), not the shorter sentence of S4-C9.
  **Left:** a Smoothie laser job sent as dialect text (not canonical) is not yet checked (L5/L7); the wasm Send cause
  "Smoothieware takes spindle jobs only for now" in `curvyo-editor-wasm/.../send.rs` and `curvyo-app/src/connector_send.rs` is L7.
- [x] **L5** Smoothie laser link and the two doubles (S4-C11, S4-C12, S4-C13). `curvyo-connector-core/src/virtual_smoothie/`
  learns the laser words (`G1` with `S` as a fraction, dark `G0`) and logs `burn to X Y at S`; `curvyo-connector-io/src/smoothie/job.rs`
  streams a laser job as slice 3 does (one line, next after `ok`, Pause, Stop as S3j-C4, Done only on Idle; Stop of a burning job
  follows S3j-C4, C30 decision 7); the hub's Continue gate answers `NotForController` "Not for laser jobs yet" via `laser_continue`.
  Tests first: stream equals the S4-C2 golden line by line; the double's burns equal the job's burns in order; an `error` at a
  chosen line ends the job interrupted with that line; a laser job on `mill-smoothie` and a spindle job on `laser-smoothie`
  refuse by the mode rule; the virtual GRBL receives the `laser-fluidnc` golden with its `$30` and runs to Done, and a
  controller with no `$30` is refused "The controller reports no S maximum" (S4-C13, the virtual GRBL needs no code unless
  its laser model lacks a word the golden uses). Doubles are written from documentation, not firmware (PR says so).
  **Built (L5):** `virtual_smoothie` takes laser power words: a bare `S` while the spindle is off does not wait for the queue, a
  feed move with `S` above zero and the spindle off burns at that fraction (`Executed.power`, `Burn`, `burns()`, `burn_log()`:
  "burn to X1.000 Y0.000 at S0.500"; the `smoothie_virtual` example prints the same). Stop of a burning job is slice 3's, unchanged
  (C30 decision 7). Hub: new family column `takes_either_mode` (Smoothieware): the machine does not report burn or cut, so a
  canonical job is taken by its E1 line and the config keys decide (S4-C7), and a dialect-text laser job is taken too (no longer
  `ModeMismatch`; LinuxCNC and the Duet keep it). `canonize` reads `controller = None` as "either". Continue job on a laser job where
  `laser_continue` is false answers `NotForController` "Not for laser jobs yet" (**Proposal**: checked before the other causes).
  Tests first: `virtual_smoothie/tests.rs` (burns equal the job's in order, error line, power word does not sync),
  `smoothie_jobs_bkdk_s3j.rs` (golden line by line, error at line, Stop, Continue gate), `smoothie_pty_bkdk_s3j.rs` (burn log over a
  pty), new `fluidnc_virtual_bkdk_s4.rs` (virtual GRBL gets the `laser-fluidnc` golden with `$30` 255 and runs to Done; `$30` 0 is
  refused "The controller reports no S maximum"; the virtual GRBL needed no code). Changed old test (list for the PR):
  `smoothie_jobs_bkdk_s3j::s3j_c1_a_laser_job_is_a_mode_mismatch` is now `..._is_taken_since_slice_4_...` (S4-C11 sentence).
  **Left:** the Smoothie TCP link of S4-C12 is the same controller as the pty one and is not run in a separate test; no unit test of
  the example's print. The wasm Send causes ("takes spindle jobs only for now" for Smoothie) are L7.

- [x] **L6** The app side: format, feature, config (S4-C8, S4-C9 app half). `curvyo-laser-core`: `OutputFormat::{Smoothie, FluidNc,
  Marlin}` (stored `smoothie`, `fluidnc`, `marlin`), record 17 `RECORD_FORMAT_DIALECTS` (older record with one of them is
  damaged), `job_write.rs` (`dialect`, `write_frame` GRBL's for FluidNC and none for the other two, `name`, `extension`,
  `file_type`, `hardware_tested` false, `has_analog_output` false), `machine_config.rs` (`dialect_of`, `format_of`),
  `machine_db_profile.rs::output_format_of`, `machine_profile_file.rs`. `curvyo-document-core`: feature `laser.gcode_dialects`
  v1, Readonly, `used` = a laser copy's `output_format` is one of the three, golden
  `tests/fixtures/laser_gcode_dialects_v1.curvyo` and its older-reading test (`docs/guides/format-features.md` steps 2 to 4);
  `laser.grblhal` unchanged. Tests first: round trip through the library record and a project file, older reading never
  exports as GRBL, `format_version` unchanged, golden of the feature, `Dialect::ALL` order equals the pick order.
  **Built (L6):** `OutputFormat::{Smoothie, FluidNc, Marlin}` (stored `smoothie`, `fluidnc`, `marlin`; `is_gcode_dialect`), `ALL` in the
  pick's order; record 17 (written only when the format is one of the three; the same keys in an older record are damaged, 18 is
  newer); `job_write.rs` (`dialect`, `name` "Smoothieware"/"FluidNC"/"Marlin", `file_type`, `write_frame` GRBL's for FluidNC and
  `None` for the other two), `machine_config.rs` (`format_of` is now total), `machine_db_profile.rs` (`smoothieware`, `fluidnc`,
  `marlin` map to their own format, never GRBL). `curvyo-document-core`: feature `laser.gcode_dialects` v1 Readonly, golden
  `tests/fixtures/laser_gcode_dialects_v1.curvyo` with its older-reading test; `laser.grblhal` unchanged; the manifest's
  `format_version` is compared equal to a GRBL project's. New tests: `curvyo-laser-core/tests/gcode_dialects_bkdk_s4.rs` (order equals
  `Dialect::ALL`, record and copy round trip, older record damaged, golden `format17_gcode_dialect.json`, frame only for FluidNC),
  `curvyo-document-core/tests/laser_gcode_dialects_format.rs`; the S1-C6 round trip helper takes the three formats (connector
  family per format; Marlin has no connector family). `curvyo-ui-core::connector_speaks` is true for Smoothie and FluidNC, false
  for Marlin (the per-controller causes are L7).
  Changed old tests (list for the PR): the "newer record" probes of `curvyo-laser-core` moved from format 17 to 18 (record 17 is
  known now; fixture `newer_format.json`); the cac8 "fluidnc/marlin/smoothieware are never a laser format" assertions now say they
  are their own formats and never GRBL (`machine_db_cac8`, `acceptance_cac8_slice3_tester`); `job_builder` (`OutputFormat::ALL`,
  `parse("marlin")`); `laser_output_goldens::c32` (the v48 golden's `marlin` spelling is a known format now, so one damaged
  value, not two; unknown-spelling damage stays covered by `machine_profile_copy` and the new test with "reprap"); in `curvyo-editor-wasm`
  `acceptance_0029_tester::c4c_c39` builds its page copy with the unknown spelling "reprap" instead of reading the v48 golden, and the
  newer-record probes (`acceptance_0026_tester`, `device_group_library_tests`) moved to format 18.
  **Left:** the wasm Send/Export wiring, key causes and UI (L7); the pick's `PickRowView` rows are L7.
- [x] **L7** Send, Export and the UI (S4-C5 app words, S4-C6, S4-C9, S4-C10; `ux-notes.md` 9.1 to 9.8).
  `curvyo-editor-wasm/src/session/output/send.rs` and `send/canonical.rs`: the GRBL-family key list (replaces the `grbl_family`
  prefix test; `laser-fluidnc` is GRBL family), `laser-smoothie` in `CONTROLLERS`, the key-cause matrix of 9.4 ("This connector
  drives a Smoothieware machine", "This machine needs a newer connector"), `NO_S_MAX` only for `Scale::Controller`, the
  refusal words of 9.5 shared with Export (one function, so Export and Send agree), the two `qg91` check lines off for the three
  dialects, Marlin `can_send` false. `frontend` (thin): `machineControls.ts` (`WITHOUT_MOTION` + `laser-smoothie`), the Output
  pick rows with `PickRowView.status_full` and per-machine `status`, Max power "Set by the dialect" showing "1 S" or "255 S",
  the machine pick entries for `fluidnc`, `smoothieware`, `marlin`, footer per 9.6. Tests first: Rust tests of the cause
  matrix and Export/Send agreement per dialect; vitest for the words and the greys (no new control, token, hint or success text).
  **Built (L7):** `machine-formats-core::laser::{Need, PumpDrive, Lack, lacks}` (one function over the rows; `Dialect::{name,
  stated_max}`; no table lacks dynamic power, so the sentence is not built (YAGNI) and Smoothieware's constant-power lack is the one
  S4-C6 case); `curvyo-laser-core::job::{format_lacks, job_refusals, lack_sentence, stated_max}` and `OutputFormat::can_send`
  (ui-core `connector_speaks` asks it). Editor-wasm: `send.rs` (`laser-smoothie` in `CONTROLLERS`, `GRBL_FAMILY` list replaces the
  prefix test, `send_laser_cause` = the 9.4 matrix, `send_key_cause` adds "needs a newer connector" for `laser-fluidnc` without
  `laser-grblhal` and for `laser-smoothie` on a Smoothie connector; `dialect_refusal` is the one cause Export, Output check, Send view
  and `send_job` share; Marlin has no Send view), `canonical.rs` (`NO_S_MAX` only for a key that scales to `$30`), `addon_send.rs` (the
  analog line is off for the three dialects, the hook line off for Smoothieware and Marlin; `FluidNC` keeps the hook line as GRBL),
  `machines/fields.rs` (pick rows with `status`, `status_full`, `conflicts`; Max power "Set by the dialect" showing 1 or 255), `machines/mod.rs`
  (no Connection group for Marlin, so no Machine pane toggle), `config_has_outputs`. Frontend: `machinesView.ts`, `machineControls.ts`
  (`laser-smoothie`), `MachineBody.tsx` (`OutputPick` with the conflict lines under it). Tests: `output/tests/dialects_bkdk_s4_tests.rs`
  (12 cases: Send enabled per dialect, the key matrix, Export and Send agree, air pump, pick rows, Max power, Marlin's group),
  `frontend/tests/laser_dialects_bkdk_s4.test.ts`, unit tests in the two crates. Changed old tests: `formats_edge_bkdk::s1_c3` (the file list
  gains `job_write_lacks.rs`). **(Proposal)** pick order is `Dialect::ALL` (GRBL, grblHAL, Smoothie, FluidNC, Marlin), not ux-notes' FluidNC first;
  "outputs" shows in a pick row only while the connector holds outputs for the machine (a job from the app has none); the pump line of a
  `FluidNC` hook stays as GRBL's. **Left:** the machine pick entries `fluidnc`, `smoothieware`, `marlin` were already pickable from L6 (no new test beyond
  L6's); the "Not for FluidNC yet" Continue cause (ux 9.6) is not built (FluidNC runs as GRBL, unchanged); the save dialog line and a
  browser check of the pick, the lines and the missing footer for Marlin are not run (tester checklist 9.10, L8); the Smoothie laser
  footer's Focus and Set origin absence follows the Settings-only pane and was not looked at.
- [x] **L8** Guide, debt, design system, spec, full gate (S4-C14, S4-C15). `docs/guides/connector-without-a-machine.md` new section
  "Laser dialects without hardware (bkdk slice 4)" (commands run once by hand against the built-in virtual GRBL and
  `smoothie_virtual`; says all three tables are documentation, neither double is the firmware); `docs/technical-debt.md`
  section "What bkdk slice 4 leaves" kept current; `docs/design-system.md` rows of ux-notes 9.9; spec "Accepted behaviour this
  slice changes" and the changed-test list; steps ticked and "Known for the PR" written. Run the full CLAUDE.md section 7 gate once
  into a file; every GRBL, LinuxCNC, Smoothie and Duet golden and slice 1 to 3 acceptance test passes unchanged.
  **Built (L8):** guide section "Laser dialects without hardware (bkdk slice 4)" (export per dialect, FluidNC on the virtual GRBL, Smoothie on
  `smoothie_virtual`, Marlin export only; says all three tables are documentation and neither double is firmware; names the tests
  `s4_c13`, `s4_c12`); debt section "What bkdk slice 4 leaves" gains the L7 leftovers; six design-system rows (Output format pick, Machine
  block, Send button, Controllers without motion, Machine add-ons, Machine pick) carry the slice 4 words; spec status, and the
  changed-test list under "Accepted behaviour this story changes". Full gate run once (fmt, clippy `--all-targets -D warnings`, nextest
  workspace 28238 of 28238, `cargo doc -D warnings`, `npm run build:wasm`, `tsc -b --noEmit`, `npm test`, oxlint warnings only) green; the
  editor-wasm `wasm32` clippy clean. All slice 1 to 3 goldens and acceptance tests pass with their assertions unchanged except the
  sentences listed in the spec. **Not done:** the tester's browser checklist (ux-notes 9.10), the guide steps were not driven through the
  app by hand (the two named tests cover the chains); the guide's section is not checked by a doc test.

Validation: the criteria map to steps as L1 S4-C1/C7, L2 S4-C2/C3/C4/C7, L3 S4-C2/C4/C5/C6, L4 S4-C9/C11/C15, L5
S4-C11/C12/C13, L6 S4-C8/C9, L7 S4-C5/C6/C9/C10, L8 S4-C14/C15. Browser and credential-store parts of S4-C10 and S4-C14 are
checked once in step 8 by the tester's checklist (ux-notes 9.10) if a browser is available, else reported as not checked.
**Open points for the lead (Proposal):** L1 and L2 could be one commit if the guard test and the rows are easier to review
together; ux-notes 9.x disagrees with C30 on FluidNC markers (C30 decision 6 wins, markers written as on `laser-grbl`).

### Known for the PR (Slice 4: Further G-code laser dialects)

**Over-size files** (CLAUDE.md section 5; all in `docs/technical-debt.md`, "What bkdk slice 4 leaves"; each grew by small additive steps, none split in
this slice): `curvyo-editor-wasm/src/session/machines/fields.rs` 756 (the one table of the machine's fields; dialect pick rows, Max power grey),
`curvyo-editor-wasm/src/session/output/send.rs` 612 (laser key matrix and dialect refusal), `curvyo-editor-wasm/src/session/output/view_json.rs` 504,
`curvyo-laser-core/src/lib.rs` 502 (re-export list), `curvyo-laser-core/src/machine_profile.rs` 963 (from 934: the three dialects of record 17), `curvyo-editor-wasm/src/session/machines/mod.rs` 533 (from 525: the pick's hidden sections), `curvyo-connector-core/src/machine/restart.rs` 503 (from 484: `laser_not_continuable`), and the
tester files (one rig per criterion group). **Over-size function:** `machine-formats-core/src/laser/writer.rs` `write_marked` 73 lines (one linear
write). Split in a `refactorer` chore when each is next touched.

**Final fix round (architect, ux, tester findings):** (1) The real Smoothie connector reports mode `spindle`; `send_shape_cause` now skips the mode
comparison when the connector takes `laser-smoothie` by key, and `send_job` no longer repeats the raw `shape_cause` (test
`s4_c10_a_smoothie_connector_reporting_spindle_still_takes_the_laser_page`; a GRBL connector reporting spindle is still refused). (2) One predicate
set: `addon_send::addon_check` and `job_write_lacks` ask the dialect table (`Dialect::drops_analog_air`, `takes_hook`, `lacks`), no
`is_gcode_dialect` guard. (3) `machine_formats_core::laser::write` and `curvyo_laser_core::job::{write, write_with_air, write_with_marks}` now
return a `Result` (`CannotWrite`: the dialect's name and the `Lack`s); constant power is never turned dynamic, a home or air word never dropped.
**Done as a typed refusal, not a debug_assert**, because the callers took a `Result` cheaply (translate, Send, Export; the rest are tests, fixed with
`.unwrap()`). Tests: `s4_c6_write_refuses_what_the_row_cannot_say_instead_of_dropping_it`, `write_refuses_a_job_the_dialect_cannot_write_instead_of_changing_it`.
(4) A pump marker on a dialect with no hook and no pump configured names the dialect ("Line 5: Marlin takes no outputs yet", was the generic "add-on air is
not mapped on this machine"). (5) Golden `curvyo-document-core/tests/fixtures/laser_output_unknown_format_v110.curvyo` (an unknown `output_format`),
read in `curvyo-document-core` and in `curvyo-editor-wasm/tests/unknown_output_format_golden.rs`. (6) Docs: design-system "Output format pick" lists the
Maintenance section as absent on Marlin; ux-notes 9.1 and 9.9 the same, both "open for the lead" remarks dropped, 9.10 step 1 asks to check the pick's
truncated line 2; two stale doc comments in `fields.rs`; debt rows updated. No new seam was needed.

**Proposals (vetoable at the demo):** pick order is `Dialect::ALL` (GRBL, grblHAL, Smoothieware, FluidNC, Marlin); a pick row stays pickable and names its
conflict (permit over refuse); "outputs" shows in a row only while the connector holds outputs; FluidNC writes GRBL's marker line; Marlin has no
"Export only" caption (the missing Send says it); Max power greyed "Set by the dialect" on Smoothieware and Marlin; Marlin's Maintenance section is absent
with the rest of the connection groups.
**Changed accepted behaviour for the PR text:** the pump marker refusal without a configured pump on Marlin (sentence above); the public writers
return `Result` (API change in two core crates, callers in tests got `.unwrap()`); ux-notes and the spec read S4-C9 "does not take laser-marlin" and
S4-C10 "Export only" as built; "Not for FluidNC yet" Continue cause dropped (FluidNC runs on a GRBL connector).
**Not checked:** no browser check (tester checklist 9.10, incl. the truncated pick line 2, Marlin's missing footer, the save dialog's type line);
the guide's literal commands are not run by a test (the connector binary against the virtual GRBL and `smoothie_virtual` were run by the tester,
`sim_S4_run.log`); the no-`$30` refusal on the virtual GRBL (covered at connector core); every firmware word of the three tables is from documentation,
neither double is firmware; Windows and macOS runs are nightly; wasm size not measured. `format_version` (110) unchanged; the wire change is additive.

## Slice 5: The other families' writers (S5-C1 to S5-C11; ADR myjw; adrs.md C31; `ux-notes.md` section 10)

Written 2026-12-27, not built. Read with adrs.md C31 (where C31 and the spec text differ, C31 wins until the product owner restates:
the plotter goldens stay in the cutter crate, S5-C1; `PlotterMachine` is smaller, S5-C2; embroidery readers move too, S5-C8). No Frage.
No new crate, trait or dependency, no wire, `Dialect`, config, record, `connector.toml` or `format_version` (110) change; an older
connector receives byte-equal text. Each step is one commit (`git commit -s`, scope = crate) that leaves the crates it touches green
(fmt, clippy `--all-targets`, `cargo nextest run --workspace -E 'package(<crate>)' --status-level fail`, `wasm32` build for
`machine-formats-core`); the full gate runs once in step 6. The oracle for "nothing moves" (S5-C1, S5-C5, S5-C7, S5-C10) is every existing
`cutter_*` and `embroidery_*` golden and import golden, run with unchanged fixtures and assertions after every step; only writer call lines change.
Affected: `machine-formats-core`, `curvyo-cutter-core`, `curvyo-embroidery-core`, `curvyo-editor-wasm` (`session/plotter/export.rs`,
`licences.rs`, `tests/family_effect_budgets.rs`), `docs/guides`, `docs/technical-debt.md`. Connector crates and frontend are not touched
(`git diff <before> -- frontend/src` stays empty, ux-notes 10.3).

- [x] **W1** Pin main's bytes first (S5-C3, S5-C7; tests only, writers untouched, so green). `curvyo-cutter-core/tests`: goldens taken
  from today's writers for what no fixture reaches: a CutcutGo Cut through, a Design Space sheet whose size has more than three decimals in
  mm (header `{:.3}` and the inch check), a GP-GL page on the Graphtec with two operations (`cutter_*` names, added to the existing
  goldens tests). `curvyo-embroidery-core/tests`: one literal stitch list written in all seven formats and compared with
  `tests/fixtures/embroidery/literal.<ext>` (bytes from main, reviewed once; step 5 moves this test and its fixtures into the formats crate
  with `git mv`, where each file is also read back). These are the before-and-after oracle for the moves.
  Built: `cutter_cutcutgo_cut_through.nc`, `cutter_sheet_decimals.svg` (304.80001 x 100.12345 mm: `12in` and `100.123mm`),
  `cutter_graphtec_two_cuts.gpgl` (two Cuts, own force, speed, passes); `curvyo-embroidery-core/tests/literal_goldens.rs` with
  `tests/fixtures/embroidery/literal.{dst,jef,exp,pes,vp3,xxx,u01}` from a typed-out stitch list. Left: the cut-through file is not run on
  the virtual GRBL (its $132 Z travel of 10 stops short of the 0.5 mm deeper Z-10.5; main behaves so today, a finding for the lead,
  not changed by a move). The read-back per format comes in W5.
- [x] **W2** The job types, HPGL and GP-GL (S5-C2, S5-C3, S5-C5 for these two, S5-C6 unchanged). Tests first, in `machine-formats-core`:
  `tests/plotter_goldens.rs` with `tests/fixtures/plotter/` from a hand-written `PlotterJob` (HPGL both origins and passes, GP-GL one and
  two carriages, a dashed path); they fail first (no module). Then `plotter/{mod,job}.rs`: `PlotterJob`, `PlotterOperation`,
  `PlotterPath`, `PointUm`, `Size`/`Mm`, `Kind`, `Speed`, `SpeedLevel`, `Force`, `Passes`, `Carriage`, `Clamp`, `PlotterMachine` (name, origin,
  GP-GL step, CutcutGo Z and margin; no bare `f64` except `Mm`); `git mv` of `write_hpgl.rs` and `write_gpgl.rs` to `plotter/{hpgl,gpgl}.rs`
  with edges rewritten and bodies kept; `gcode::text::micrometres` becomes `pub(crate)`. `curvyo-cutter-core`: new `plotter_job.rs`
  (`plotter_job`, `plotter_machine`; force from `force_of`, level from `speed_level`, carriage from `carriage_of`), `Cargo.toml` path
  dependency on `machine-formats-core`, the two modules and their re-exports removed, golden tests call the crate; `editor-wasm` `export.rs`
  and `family_effect_budgets.rs` (`UNITS_PER_MM`) switch for these two. Oracle: HPGL and GP-GL goldens and the W1 case byte-equal;
  `plotter_send_budget` and `family_effect_budgets` still pass (else the conversion borrows the pieces: debt row).
  Built: `machine-formats-core/src/plotter/{mod,job,hpgl,gpgl}.rs` (`git mv` of the two writers, bodies kept, edges rewritten),
  `tests/plotter_goldens.rs` with `tests/fixtures/plotter/` (HPGL both origins, repeated passes, dashed path, dropped duplicate points,
  GP-GL with both carriages and a 100 um step; numbers worked out by hand); `curvyo-cutter-core/src/plotter_job.rs`; the cutter golden
  tests call the crate through `tests/support/writers.rs`; `export.rs` and `family_effect_budgets.rs` switched; `gcode::text` is
  `pub(crate) mod` (the `micrometres` rule). All 9,329 tests of the three crates pass with unchanged fixtures (W1 cases included);
  `family_effect_budgets` and `plotter_send_budget` pass through the conversion. Left (Proposal): `PlotterOperation.tool` and `.material`
  are added in W4 with the label words, since only the Design Space writer reads them (no field is filled with a guess before then);
  `name` and `cut_through`, `clamp` are already filled for W3/W4.
- [x] **W3** CutcutGo and the text rule (S5-C3, S5-C4, S5-C5). Test first: the crate's CutcutGo golden (clamp B, cut through, margin) from
  a hand-written job. `git mv write_cutcutgo.rs` to `plotter/cutcutgo.rs`; it calls `gcode::text::push_micrometres` (`pub(crate)`) and
  `comment(Parens, ..)`; `curvyo-cutter-core/src/gcode_text.rs` deleted, `MAX_LINE` re-export gone and its test reads
  `gcode::MAX_LINE`; `Clamp::cutcutgo` and the tool words stay and enter through `plotter_job`; `cutcutgo_point` exported by the crate.
  The line check and the virtual GRBL run stay in `curvyo-cutter-core` (dev-dependency on the connector), reading the golden there.
  Oracle: every `cutter_cutcutgo_*.nc` byte-equal, so the two text rules gave equal bytes; if one golden byte moves the copy stays with the
  reason in the ADR (S5-C4's escape).
  Built: `plotter/cutcutgo.rs` (`write_cutcutgo(&PlotterJob, &PlotterMachine)`, `cutcutgo_point`), crate golden
  `cutcutgo_draw_and_cut_through.nc` from a hand-written job; `gcode_text.rs` and its `MAX_LINE` re-export deleted (tests read
  `gcode::MAX_LINE`); the cutter goldens (`cutter_cutcutgo_*.nc`, incl. the cut-through one) pass byte-equal, so the two text rules
  gave equal bytes and no copy stays. Added `Cutcutgo.through_um` (Proposal: the 0.5 mm Cut-through depth is a resolved number
  filled from `THROUGH_Z_UM`, not a constant in the writer). The line check and virtual GRBL run stay in `curvyo-cutter-core`.
- [x] **W4** DXF, Design Space and the guard (S5-C3, S5-C4, S5-C5, S5-C10). Test first: crate goldens for DXF (layers, `MAX_LAYER_CHARS`)
  and the Design Space SVG (tool and material label, `CUT_COLOURS`), and `curvyo-cutter-core/tests/writer_text_guard.rs` in `tests/all.rs`
  (no `IN;`, `PU`, `PD`, `\u{3}`, `POLYLINE`, `<svg` in `src/` literals; it fails while any writer text remains). New
  `curvyo-cutter-core/src/sheet.rs` (`design_space_sheet`, `page_to_sheet`, `SHEET_MARGIN_MM`, split out of `write_svg.rs` before its
  `git mv` to `plotter/design_space.rs`); `write_dxf.rs` to `plotter/dxf.rs`; the label's tool words ("Debossing tip", `Blade::tool_name`,
  foil size) move from `label_of` into `plotter_job`, the writer reads `tool` and `material` text only (ux-notes 10.1: the formats
  crate holds no second copy of a UI label). `curvyo-cutter-core` no longer exports any moved item; `export.rs` is final. Oracle: all 23
  fixtures unchanged, editor-wasm `plotter_page_format*`, `acceptance_0171_tester`, `gpgl_tests`, `send_tests` unchanged, connector tests of
  the three links unchanged (S5-C6, not edited, only run).
  Built: `plotter/{dxf,design_space}.rs` (`git mv` of `write_dxf.rs` and `write_svg.rs`; `write_dxf(&PlotterJob)`,
  `write_design_space(&PlotterJob)`, page or sheet size read from `job.size`), `PlotterOperation.tool` and `.material`
  (`Option<String>`, filled by `plotter_job`'s `tool_of`; the writer joins name, tool, material and "Cut through" only);
  `curvyo-cutter-core/src/sheet.rs`; crate goldens `tests/fixtures/plotter/{dxf_layers.dxf,design_space.svg}` from a hand-written
  job (generated once with `UPDATE_GOLDEN=1`, then read through by hand: layer names, colours 1/6/7, closed flag, Y up, labels,
  ids, `CUT_COLOURS`); `curvyo-cutter-core/tests/writer_text_guard.rs` (string literals in `src/` only). The 23 cutter fixtures are
  unchanged and pass through the conversion; `curvyo-editor-wasm` (8,871 tests, incl. `family_effect_budgets` DXF budget), crate
  tests, clippy (native and wasm32 for editor-wasm and the formats crate) are green. Left: the full gate and the connector-crate
  run come in W6; the guard checks literals line by line (a literal split over lines escapes it).
- [x] **W5** Embroidery moves, readers with writers (S5-C7, S5-C8; ux-notes 10.2). Tests first: move the W1 literal-list test into
  `machine-formats-core/tests/embroidery_goldens.rs` with its fixtures (`git mv`), adding a read-back per format; it fails first.
  Then `git mv` into `machine-formats-core/src/embroidery/`: `formats/*`, `read/mod.rs`, `thread_charts.rs`, `thread_match.rs`,
  `stitch_steps.rs`, `stitch.rs`, `ThreadColour`; `StitchJob<'a>` (today's `WriteInput`, public), `Format::{Dst, Jef, Exp, Pes, Vp3, Xxx,
  U01}` with `write` and `read` as one `match` each; `read_dst`, `DstRead`, `Extents`, `DstError` keep their names. `curvyo-embroidery-core`
  re-exports every moved item under its current path (callers unchanged), the `FileFormat` table keeps key and product columns and its
  `write`/`read` columns become `format: embroidery::Format` (g7d3), `job_file.rs` builds the `StitchJob`, `tests/format_guard.rs` in
  `tests/all.rs` (no `LA:`, `#PES`, `#PEC`, `%vsm%` in `src/` literals, no "readers excepted"). Licences, one pyembroidery entry
  (MIT, same source, commit, copyright): the 20 ported-file bullets and the MIT text move into `machine-formats-core/NOTICE.md` with the
  new paths (`pub const NOTICE`), `curvyo-embroidery-core/NOTICE.md` keeps its remaining bullet (`tests/fixtures/embroidery_import/`);
  `editor-wasm/src/licences.rs` lists the files of both notices in one entry, shows both notices, and its criterion 124 test
  reads both (it fails first if only the old notice is read). SPDX headers stay as they are until the cut (debt row "Before the cut").
  Oracle: every `embroidery_*` and import golden and round trip unchanged; embroidery tests in `curvyo-embroidery-core`,
  `curvyo-editor-wasm` and `curvyo-document-core` pass; wasm32 builds.
  Built: `machine-formats-core/src/embroidery/` (`git mv` of `formats/*`, `read/mod.rs`, `thread_charts.rs`, `thread_match.rs`,
  `stitch_steps.rs`, `stitch.rs`; new `mod.rs` with `StitchJob`, `Format::{write, read}` as one `match` each, `thread_colour.rs` with
  `ThreadColour`, `split` public from `stitch_steps`); the per-format `FACTS` rows are gone from the moved `mod.rs` files.
  `tests/embroidery_goldens.rs` (moved from `curvyo-embroidery-core/tests/literal_goldens.rs`, fixtures `git mv`, bytes unchanged) now
  also reads each golden back (two colour blocks, same points, End, not truncated). `curvyo-embroidery-core`: `formats.rs` is the
  table (`FileFormat.format: Format`), `stitch.rs`, `read.rs` and `operation.rs` re-export the moved items under their old paths,
  `job_file.rs` builds the `StitchJob`, `tests/format_guard.rs` (no `LA:`, `#PES`, `#PEC`, `%vsm%` literal in `src/`, readers included).
  Licences: 20 bullets and the MIT text in `machine-formats-core/NOTICE.md` (new paths, `embroidery::NOTICE`),
  `curvyo-embroidery-core/NOTICE.md` keeps the import-fixtures bullet; `licences.rs` lists both in the one pyembroidery entry and its
  criterion 124 test reads both. (Proposal) `JobError::NoWriter` and `OutputFormat::can_read` are deleted, since every format has a
  writer and a reader now (the `Option` columns were the only reason for them); the guard test in `extension_points_guard.rs` reads
  the new notice and paths. Left: the full gate and frontend run come in W6; SPDX headers unchanged until the cut.

- [x] **W6** Docs, the guide's commands and the gate (S5-C9, S5-C10, S5-C11). `docs/guides/connector-without-a-machine.md`: section
  "Plotters without hardware (bkdk slice 5)" (Export of each of the five formats, an HPGL page to `hpgl_fake --record`, a CutcutGo page
  to the virtual GRBL; says there is no GP-GL fake, embroidery has no link, no simulator is Graphtec, Silhouette, Cricut or Brother);
  its commands are run and the output checked against the goldens. `docs/guides/adding-a-machine-type.md` recipe C and the family list in
  `docs/guides/rust-workspace-blueprint.md` name the new paths; the crate README lists `gcode`, `laser`, `plotter`, `embroidery` and names
  Ruida, Epilog and xTool as `1n95` H to J, not built; `docs/technical-debt.md` rows updated to what is built; spec `Status:` line and
  this plan's boxes. Full gate once (CLAUDE.md section 7) into a file, then search it; tester checklist 10.3 (type lines and extensions,
  Design Space group labels, the Licences pyembroidery entry lists every file, empty `frontend/src` diff against the commit before W2).

  Built: `connector-without-a-machine.md` section "Plotters without hardware (bkdk slice 5)" (Export of the five formats against the
  goldens, `hpgl_fake --record`, CutcutGo on the virtual GRBL, no GP-GL fake, embroidery without a link); recipe C of
  `adding-a-machine-type.md` rewritten for the crate's paths (`embroidery/formats/<key>/`, `Format::{write, read}`, `NOTICE.md`,
  `format_guard.rs`); new `machine-formats-core/README.md` (four families, Ruida, Epilog, xTool named as `1n95` H to J, not built);
  the debt row "Before the cut" carries the list S5-C9 asks for; spec `Status:`. The blueprint and ADR g155 already named the
  four families (ADR step). Run: the three guide test commands (`p100_every_hpgl_golden`, `p100_every_gpgl_golden`,
  `p87_the_cutcutgo_goldens`: 4 passed) and the full gate green (fmt, clippy, nextest 28313 passed, doc, wasm32 clippy, frontend
  build:wasm, tsc, vitest, oxlint). The gate found two slice 1 guards red from W3 and W5: the manifest comment named a crate
  (reworded) and two producer words (`Curvyo CutcutGo job:`, the VP3 `PRODUCER`) were first declared markers in the guard's list (reverted in
  round 2: the caller words the title and the producer, the allow list is back to its slice 1 form; bytes unchanged); a laser-core rustdoc ambiguity (`write`) fixed. `git diff 41f5fc014 -- frontend/src` is empty.
  Left: the app steps and the real `hpgl_fake` plus connector run of guide step 2 were not driven by hand, and the browser tester
  checklist 10.3 (type lines, Design Space labels, Licences entry) is for the tester; the tester runs it.

**Out of scope.** Ruida, Epilog and xTool: no code exists, slices H to J of `specs/1n95-open-machine-connector`, not built here. The connector
taking a job by format name (1n95 slice E), a GP-GL fake cutter, any change to a language, unit, margin, force or builder rule, trimming
the crate's units, the cut itself, relabelling SPDX headers (the cut PR).

**Decisions (Proposal):** six steps; W1 pins bytes from main before any move, so every later golden is compared to what main wrote; three
plotter commits so no commit leaves the cutter crate half-moved; the notice splits by file (moved bullets go with their files) and the
Licences view reads both, which keeps one entry; no hint text, no success notice, no editor change.
**Risks:** W5 is large but mechanical (about 3,600 lines by `git mv`; if clippy or rustdoc finds dead code after the move, it is deleted in
the same step); `family_effect_budgets` may miss through the conversion's copy (resolution in the debt row).

### Known for the PR (Slice 5: The other families' writers)

**Over-size files** (CLAUDE.md section 5; debt rows in `docs/technical-debt.md`, "What bkdk slice 5 leaves"): `machine-formats-core/src/units.rs` 522
(trimmed to 190 lines by C32 (b1)), `curvyo-editor-wasm/tests/family_effect_budgets.rs` 2547 (one guard file of
slices 1 to 5, only its `UNITS_PER_MM` edge changed), and the tester file `curvyo-cutter-core/tests/acceptance_bkdk_s5_r2_tester.rs` 508 (the pins
of main's bytes, one table). **Over-size functions:** the moved writer bodies (`write_dxf` 80, `write_vp3` 75, `write_xxx` 65, `colour_block` 64, `write_gpgl` 62) are
split before the cut (C32 (d), same bytes); the 16 others stay a debt row for `curvyo/machine-formats`.

**Closing round (architect, ux, tester findings):**
(1) `PlotterJob::name` deleted (no writer read it; `plotter_job` keeps its `name` argument for `title`). (2) The " - Cut through" label part is
caller-worded: `PlotterOperation::depth: Option<String>`, filled from `Depth::Through.label()` in `plotter_job`; the writer joins tool, material and depth;
bytes unchanged (the 23 fixtures and `plotter_goldens` pass untouched); `cut_through` stays for the CutcutGo Z. Tests:
`the_design_space_depth_word_is_the_callers`, `the_depth_word_is_the_panels_label`. (3) ADR myjw names `units::{micrometres, mm_of_um}`, the PlotterJob
header and the `depth` row; the two private copies of slice 1 in `gcode/canonical` call `units` since C32 (a). (4) `units.rs` module doc says what the file holds.
(5) `wasm-bindgen-test 0.3` recorded in adrs.md C31 and ADR myjw. (6) The debt row says one thing: the plotter job's bare integers are a debt for the cut.
(7) `writer_text_guard` also scans `'...'` literals. (8) The W6 note restated. UX: `machine-formats-core/NOTICE.md` no longer promises the relicensing
(the licence wording is rewritten by the cut step; no SPDX header relabelled here); the fixtures bullet of `curvyo-embroidery-core/NOTICE.md` is relative
to its crate. Tester gap S5-C3/S5-C5: new `curvyo-cutter-core/tests/plotter_machine_pages.rs` pins the whole-page export of each of the eight built-in machines
(FNV-1a; Cameo 4 equals the `cutter_gpgl_square.gpgl` pin). No new seam was needed.

**C32 before the cut (built on this branch):** (a) one micrometre rule in `gcode/canonical`; (b) `units.rs` keeps the 11 units the writers read
and gains `Mm`, `Seconds`, `MmPerMin`, `Length`, `PerMille` as plain wrappers (`.0` is the old number, no byte moves); the 20 generator-only units
are `curvyo-cnc-core/src/generator_units.rs`; `Step`, `Extra`, the laser program (`power: PerMille`, `feed: MmPerMin`, `z: Length`), `MarkSpan.centres` and the
plotter job's integers are newtyped; `DrawbarOpen.word` is `DrawbarWord`; (c) `embroidery::WriteError`, `DstError` is the reader's; (d) the five long writer
bodies are split. Callers touched beyond the table: `curvyo-editor-wasm/src/session/output/send.rs` (the marks' centres read through `.0`) and the tester files
of `curvyo-laser-core` (literals wrapped, expectations unchanged).

**Proposals (vetoable at the demo):** `Cutcutgo::through_um` as a field of the formats crate's job type; `JobError::NoWriter` and `OutputFormat::can_read`
deleted (every format has both a writer and a reader); `PlotterJob::title` and `StitchJob::producer` worded by the caller; the micrometre rule in
`units.rs` for all three families; `PlotterOperation::depth`; the notice of the embroidery module split by file with the Licences view reading both (one entry).
**Changed accepted behaviour for the PR text:** none in any written byte. The shipped Notice sentence about a future licence is gone. The formats crate's public
API changes (`PlotterJob::name` never shipped; `NoWriter`, `can_read` removed).
**Dependency change for the PR review guide:** `machine-formats-core` dev-dependency `wasm-bindgen-test 0.3` on wasm32 only, MIT OR Apache-2.0, already in
`Cargo.lock` through the laser's tests; reason: CI compares the moved embroidery goldens in the wasm build. `Cargo.lock` gains the entry for the crate.
**Observation, not changed (lead decision 5):** CutcutGo Cut through writes Z -10.5 mm (Tool down -10 plus 0.5), while the virtual GRBL has `$132=10`; the
virtual GRBL still ran the job to Done (20 of 20 lines, no faults). No profile or limit change in this slice; the product owner decides whether one is due.
**Not checked:** browser checklist 10.3 (type lines and extensions, Design Space labels, the pyembroidery entry in Licences); the wasm32 Node run of the moved
embroidery goldens (CI); the app steps and a hand-driven `hpgl_fake` plus connector session of the guide; GP-GL has no fake cutter (its send rests on
`p100_every_gpgl_golden`); the embroidery `literal.*` goldens were written by the same code, the independent checks are the 71 pins of main's bytes and the
independent DST and EXP decoders. Not built: Ruida, Epilog, xTool, a GP-GL fake cutter, the cut itself. `format_version` unchanged; the wire is unchanged.

## The cut (g155 decision 6, step 5 to 7; implementer, 2026-12-27)

- [x] The crate leaves the workspace in the last commit of the branch, on the customer's order of 2026-12-27 (restating g155's
  "own `chore/` PR, shown first" by a dated note in the ADR).

### Known for the PR (the cut)

**Published:** https://github.com/curvyo/machine-formats, `main`, tag `v0.1.0` = `94bd52fb32699ba106c81c6b2c8208d575c5c4bc`,
MIT OR Apache-2.0, its own CI green (first push and tag by the lead on the customer's word). Compared with the workspace member
it differs in the manifest, the licence files, the SPDX lines of 20 embroidery files, README, NOTICE and the crate doc, a debt
list, and two tests. Authorship: one human author; 13 older commits of the public history have no `Signed-off-by` (the README
says so).

**Dependency change (CLAUDE.md section 3):** `machine-formats-core` is a git dependency
(`git = "https://github.com/curvyo/machine-formats", tag = "v0.1.0"`, workspace `Cargo.toml`) in place of six path
dependencies. Licence MIT OR Apache-2.0 (in `deny.toml`'s allow-list, so the AGPL exception row is deleted; `allow-git`
gains the URL). Reason: the customer's decision (Frage js0z A, ADR g155). `Cargo.lock`: one package, `source =` added, its
dev-dependencies `serde_json` and `wasm-bindgen-test` gone from the package's list; nothing else moved.

**The two tests that changed home:**
- S4-C14 (the guide has its section and names goldens) is `s4_c14_the_guide_has_its_section_and_names_the_goldens_of_the_crate_repository`
  in `curvyo-laser-core/tests/formats_edge_bkdk.rs`; the guide names the crate repository's goldens, not workspace paths.
- S5-C4's cross-crate half (no Curvyo crate defines `fn micrometres(` or `fn mm_of_um(`) is
  `s5_c4_no_curvyo_crate_defines_the_micrometre_rule` in `curvyo-cutter-core/tests/acceptance_bkdk_s5_tester.rs`.
  The scan allows the one pre-existing `mm_of_um` of `PointUm` (`curvyo-geometry-core/src/point_um.rs`).
- The tests that read the crate's own files from `curvyo-cnc-core` (S1-C3 "the writer files live in the formats crate", S1-C4
  no `curvyo-*` dependency, `forbid(unsafe_code)`, no product name outside the markers, the neutral pause sentence) cannot read a
  dependency's source; they are replaced by `s1_c4_machine_formats_core_is_a_git_dependency_at_a_tag_not_a_member`. The crate's
  own CI has the no-`curvyo-*` check and `forbid(unsafe_code)`; the product-name scan of the gcode and laser sources (S1-C4) and the "no word connector" source check are no longer
  run anywhere. The pause sentence's bytes are still covered: the copied `curvyo-connector-core/tests/fixtures/canonical/change_raised.mill-grbl.gcode`
  holds "(Set Z again: no tool length offset)" twice and connector-core r3 and connector-io s1b_6 compare against it.
- S5-C9 in `curvyo-cutter-core` no longer reads the crate's README or the "Before the cut" debt row (deleted here).

**Open before the push (lead, blocks the PR):** (1) CLAUDE.md section 6 has no `curvyo/machine-formats` line next to `vectrace` (g155 step 6); (2) delete `target/machine-formats-cut/` after the push (g155 step 1). Non-blocking: Renovate tag detection for cargo git dependencies is unverified (check on the first v0.1.1); the Licences view lists no MIT OR Apache-2.0 text of the crate, as for vectrace **(Proposal)**; `core-wasm32` building the crate as a git dependency is not run locally.

**Fixtures:** every golden a Curvyo test read from `machine-formats-core/tests/fixtures/` is copied from the tag `v0.1.0` into
`curvyo-connector-core/tests/fixtures/canonical/` (the `.ngc` inputs and the goldens of `hello_mill`, `change_raised`,
`stock_centre`, `laser_home`, `raster_grey_m4`) and `.../machine_config/` (the five `config_v*.json`; not `config/`, whose
files the connector's own format test enumerates). The other crates' tests read these copies by path.

**Licences view:** unchanged. `machine_formats_core::embroidery::NOTICE` is compiled into the crate (`include_str!` of its own
`NOTICE.md`), so the view needs no file of the dependency and still shows one pyembroidery entry with every ported file.

**CI:** `discover-core-crates` appends `machine-formats-core` by name (as `vectrace`); the crate's `dependency-edges` entry and its
wasm embroidery-goldens step are gone (its repository runs both); new step "One machine-formats-core in the lock file".
Renovate: group `machine-formats-core`.

**Not checked:** the CI jobs themselves (`discover-core-crates`, `core-wasm32 (machine-formats-core)` on a git dependency with
`cargo clippy -p`, the new lock step, Renovate's tag detection) have not run; the full gate is the lead's.

## Slice 2b: Outputs from operations and the wider hand switch (S2b-C1 to S2b-C16; ADR 0hq1; adrs.md C34; `ux-notes.md` section 11)

Written 2026-12-27, not built. Criteria are read with the architect's C34 items 1 to 6 until the product owner restates them: "the page's
copy" in S2b-C1, C2 and C5 reads "the config the session holds from the connector" (not connected: the row shows the number, Export of such a
job is refused by name); S2b-C11 for pins holds only while the controller has taken every sent line (so S2b-C15 (d) proves the pin at a CNC
tool-change hold, the hook in a feed hold); S2b-C15 (b) and (c) run the virtual GRBL with `--grblhal`; a pin with no controller answers
`WrongState`. No Frage. No crate change: `machine-formats-core` stays at v0.1.0 (nothing OPEN for the lead). No `format_version`, config,
canonical, hook protocol or error-code change; one new Readonly feature `machine.operation_output` v1; one additive wire field (`Addons.pins`);
one new workspace edge `curvyo-library-core` -> `machine-formats-core` (PR review guide). Each step is one commit (`git commit -s`, scope =
crate) that leaves the crates it touches green (fmt, clippy `--all-targets`, `cargo nextest run --workspace -E 'package(<crate>)' --status-level fail`);
the full gate runs once in step 8. Core logic: the failing test or golden first; every writer has a golden. Oracle for S2b-C16 after every step:
every existing golden and acceptance test of slices 1 to 5 and qg91 passes with unchanged fixtures.

Affected: `curvyo-library-core`, `curvyo-document-core`, `curvyo-laser-core`, `curvyo-cnc-core`, `curvyo-editor-wasm`,
`curvyo-connector-core`, `curvyo-connector-io`, `frontend` (thin), `docs/guides`, `docs/technical-debt.md`, `docs/design-system.md`.

- [x] **Q1** The stored field and its feature (S2b-C2, stored half of S2b-C1; ADR 0hq1 decision 1). Tests first: `curvyo-library-core`
  `operation_output` unit tests (read `{ n, pct }`, damaged key reads as damaged, write only when set, `pct` left out for digital;
  `words(&[OutputEntry])`: hook digital `M64`/`M65` with `safe`, hook analog `M68 Q<pct>`/`Q<safe>`, pin `M62`/`M63`, pin analog `M67 Q<pct>`/`Q0`,
  `Missing` for an unknown output); then `operation_output.rs`, the edge in `Cargo.toml`/`Cargo.lock` (no new external package; `cargo deny`
  once), `curvyo-laser-core` `operation_settings.rs` (`Stored.output`) and `curvyo-cnc-core` `OperationSettings.output` with
  `operation_options_read.rs`/`operation_options_write.rs`; `curvyo-document-core` `features.rs` `machine.operation_output` v1 Readonly and
  `features_used::machine_operation_output` over `any_operation` for laser and CNC pages. Goldens: `tests/fixtures/machine_operation_output_v1.curvyo`
  (plus a test that the same file with the key removed opens in an older reading); a file without the field is byte-equal; copy, paste,
  duplicate and Undo keep the key. Gate: `package(curvyo-library-core)`, `package(curvyo-laser-core)`, `package(curvyo-cnc-core)`,
  `package(curvyo-document-core)`; `wasm32` build of library-core.
  **Built (Q1, 2026-12-27).** `curvyo-library-core/src/operation_output.rs` (`OperationOutput { output, pct }`, `read`, `to_value`,
  `words`, `Missing`; exported as `OperationOutput`, `OutputMissing`, `OPERATION_OUTPUT_KEY`); the edge `curvyo-library-core` ->
  `machine-formats-core` (Cargo.lock one line; `cargo deny check` ok; the wasm32 build of library-core builds). Laser:
  `StoredSettings.output` and `SettingsDamage::BadOutput`, kept by Use material, Use pick and Use own numbers. CNC:
  `OperationSettings.output` read in `read_typed` (a damaged key reads as none and is counted, as the other typed values) and written by
  `settings()`. Document: feature `machine.operation_output` v1 Readonly, `features_used::machine_operation_output` over
  `any_operation` for laser and CNC; the every-feature test in `features_used.rs` holds one CNC `output`. Tests: `operation_output_tests.rs`
  (read, damage, write, the four word shapes, missing), the laser `operation_settings_tests.rs` and `operation_settings_rule_tests.rs`, the CNC
  `operation_options_tests.rs`, `curvyo-document-core/tests/machine_operation_output_format.rs` with the golden
  `machine_operation_output_v1.curvyo` (two laser operations, one without, one CNC), the older-reading test, and a no-key document lists no
  feature (so it is written as before). **Decisions (Proposal).** (1) An analog output without a stored `pct` is switched to 100 %.
  (2) A hook word is `M64`/`M65`/`M68` ("at once"), a pin word `M62`/`M63`/`M67` (queued with motion), as the plan said. (3) No edit
  API was added: the row's step "Edit output" is Q4; Undo is proved at document level with `write_operation_settings`.
  **Left for Q4:** "copy, paste, duplicate and Undo keep the key" at the editor level (no operation copy API exists in
  document-core; the settings are one opaque map, so the key rides along); the frontend is untouched.

- [x] **Q2** The laser body (S2b-C3 laser, S2b-C7 laser; decision 3). Goldens first in `curvyo-laser-core/tests/fixtures/`: laser hook digital,
  laser hook analog, laser pin digital, laser pin analog (on `laser-grblhal`), two operations in a row with the same pair (words once
  around both), a neighbour without output, and the air flow word order (flow, on word, moves, off word, next flow); they fail first.
  Then `job_write_outputs.rs` (`move_starts` walking `from_laser_program`'s body: travel, burn, mark, run-out, Z one instruction each, a sweep
  one `RasterLine` or one `Feed` per run, closing travel after `M5`; the inserts; the merge; the marks remap) and the optional pair per block
  in `job_write_canonical.rs`. A unit test per walk rule (a mismatch between program moves and body shows as a test, not as a shifted word).
  Gate: `package(curvyo-laser-core)`; a project without outputs writes today's bytes.
  **Built (Q2, 2026-12-27).** `curvyo-laser-core/src/job_write_outputs.rs` (`move_starts`, `place_outputs`, `Pair`; walk rules in its doc),
  `job_write_canonical.rs` (`canonical_program_outputs`, `canonical_job_outputs`, one optional `[Instruction; 2]` per block; the old entry
  points delegate with no pairs, so a job without outputs is byte-equal), exported as `job::{canonical_*_outputs, OutputPair}`. Tests:
  `src/job_write_outputs_tests.rs` (one span per move kind, flow words belong to no move, marks remap, no-motion block), `tests/job_write_outputs.rs`
  with goldens in `tests/fixtures/output/outputs/` (canonical text and bytes: hook digital and analog, pin digital and analog on `laser-grblhal`,
  same pair merged, flow order, pin refused on GRBL 1.1 with S2b-C4's words, last off word before the final `M5`; rewrite them with
  `CURVYO_WRITE_GOLDENS=1`). The guard `formats_edge_bkdk` lists the two new `job_write_outputs*` files. **Decisions (Proposal).** A laser
  pin is a with-motion word, so the on word acts at the block's first (travel) move and the off word at the next block's first move.
  **Left:** nothing in laser-core; the pairs come from the session (Q4); nothing obsolete to delete.

- [x] **Q3** The CNC body (S2b-C3 mill, S2b-C7). Goldens first in `curvyo-cnc-core/tests/fixtures/`: mill hook digital and analog, mill pin on
  `mill-grblhal`, two tools (off word stepped back over `ToolChange` and `SpindleOn`), same pair twice in a row, last operation's off word before
  the final `M5`; a test that `to_spindle_job` on each golden is never refused by S2-C7 (on word after the last rapid, off word after the last
  retract); a hand-written file keeps the refusal. Then `gcode/canonical_outputs.rs` on `from_spindle_job_mapped`'s `starts`, the `starts` remap for
  the job map and pass starts, wired in `gcode/canonical.rs`. Gate: `package(curvyo-cnc-core)`.
  **Built (Q3, 2026-12-27).** `curvyo-cnc-core/src/gcode/canonical_outputs.rs` (`place_outputs`, `OutputPair`) and
  `canonical_job_mapped_outputs` in `gcode/canonical.rs` (`canonical_job_mapped` delegates with no pairs, so a job without outputs is
  unchanged); one optional `[Instruction; 2]` per operation index. The on word stands before an operation's first non-rapid move, the
  off word right after its last move (before the next change or speed change, before the final `M5` for the last one); a move the
  writer dropped is recognised so the off word never lands past the next instruction; reference-mark moves get none; the `starts` are
  remapped (a first cutting move starts on its on word, so a pass start restarts it). Tests: `src/gcode/canonical_outputs_tests.rs`
  (walk rules), `tests/canonical_outputs_bkdk.rs` with goldens `tests/fixtures/cnc_output_*.nc` (hook digital and analog on `mill-grbl`,
  pin digital and analog on `mill-grblhal`, two tools, same pair, last off; rewrite with `CURVYO_WRITE_GOLDENS=1`); every golden is
  translated through `write_dialect` with a config, which is S2-C7's check (never refused); a hand-written hook between two feeds
  keeps "cannot stop here". `formats_edge_bkdk` lists the new files. **Decisions (Proposal).** Two operations in a row with the same
  pair carry the words once, except across a tool change (the output is off while the tool is swapped). **Left:** the pairs come from
  the session (Q4); the plan's "to_spindle_job on each golden" is checked through `write_dialect`, since `to_spindle_job` alone has no
  config and refuses any output word as unmapped. Nothing obsolete to delete. No crate change in `machine-formats-core`.
- [x] **Q4** The row, the checks, Send and Export (S2b-C1, S2b-C3 bytes at the dialect, S2b-C4, S2b-C5, S2b-C6; decisions 2 and 4; ux-notes 11.1 to 11.4).
  Tests first in `curvyo-editor-wasm/tests/`: the Output row model from the held config (pick list None then outputs with detail, an output Send would
  refuse still pickable with its reason, missing output "Output 2 · missing", not connected shows the number), "Edit output" is one History step and
  None removes the key, value outside 0 to 100 refused "0 to 100", no row on plotter or embroidery or without a config; Send and Export checks:
  S2b-C5 and S2b-C6 words with the operation named, S2b-C4 through `write_dialect` ("Operation Cut 1: output 2 is a pin and mill-grbl writes no M62"),
  offline Export of such a job refused by name, a job without output exports byte-equal to today. Goldens: the translated text per kind
  (laser hook on `laser-grbl`, laser pin on `laser-grblhal`, mill hook, mill pin) from the held config. Then `session/operations/output.rs`,
  `session/output/operation_outputs.rs`, `send.rs`, `export.rs`. Gate: `package(curvyo-editor-wasm)`.
  **Built (Q4, 2026-12-27).** `curvyo-editor-wasm/src/session/operations/output.rs` (`OutputFacts`, `OutputRowView`, `set_operation_machine_output`,
  `set_operation_machine_output_level`, the same names in wasm; the row is `settings.machine_output` on a laser operation and `machine_output` on a
  CNC row, where `output` stays the operation's own Output switch), `session/output/operation_outputs.rs` (the uses, the pairs, one translation through the connector's own
  `canonize`, a refusal cache), wired in `send.rs`, `export.rs`, `view_json.rs` (laser) and `cnc/export.rs`, `cnc/canonical_send.rs`,
  `cnc/view_json.rs` (mill). `curvyo-document-core`: `SettingsStep::EditOutput` ("edit_output"); `curvyo-ui-core`: step scope and name "Edit output".
  `curvyo-laser-core`: `canonical_job_with` deleted (no caller left; `canonical_job_outputs` is the one entry). Tests (first, all pass):
  `session/output/tests/operation_outputs_tests.rs` (laser: row and pick, one step, Undo/Redo, None removes the key, "0 to 100", missing and offline
  label, byte-equal export without outputs, goldens, the connector's translation of Send equals Export, C4, C5 offline, C6) and
  `session/cnc/operation_outputs_tests.rs` (mill: row, step, hook golden, pin on grblHAL golden, C4, C5). Goldens in
  `curvyo-editor-wasm/tests/fixtures/operation_outputs/` (laser hook digital and analog, laser pin digital and analog on `laser-grblhal`, mill
  hook, mill pin on `mill-grblhal`; rewrite with `CURVYO_WRITE_GOLDENS=1`). `connector_stand_in::connector_takes_with` takes the connector's add-ons.
  **Decisions (Proposal).** (1) Every refusal is the connector's own: the job is translated by `canonize` with the held config, so S2b-C4 and
  the LinuxCNC, Smoothie and Duet words are the crate's, the operation is named by the output of the refused line. (2) An operation with an
  output on a machine whose connector holds no config for the mode (offline) is refused with the S2b-C5 sentence, for Send and Export, instead of
  writing dialect text without the words (Frage r4q1); the ux-engineer owns the text. (3) A hook not announced reads "<connector> has no add-on
  <id>" (ux-notes 11.4), an unusable one the connector's words; both are the app's own check at Send and a warn line at Export (laser); `canonize`
  gets every hook announced so it never says it twice. (4) Export of a job with an output writes the connector's translation of the canonical text
  (header and footer from the held section), a job without one writes today's bytes. (5) The family `canonize` needs is read from the section's
  dialect key. (6) The pick's pin detail is `"<key> writes no M62"` (`M67` for an analog pin) from the dialect's `pin_outputs`, pinned to the
  translation's refusal by `s2b_c4_the_picks_detail_is_the_translations_own_refusal`. (7) An analog output is picked at 100 %.
  **Left.** The frontend row (Q8); the hook warn lines for a mill page; copy, paste and duplicate of an operation at editor level (no such API
  exists; the settings are one map so the key rides along, Undo and Redo are tested); the refusal cache is keyed on the document version, the
  laser job's generation, the config's `base` and the add-ons answer, so a connector `S` maximum is not part of it (the laser uses the copy's).
  Nothing is OPEN for the lead in `machine-formats-core`.
- [x] **Q5** Connector core: pin words, hand-switch rules, readout, grblHAL proof double (S2b-C10 rules, S2b-C11 rules, S2b-C13 shape; decisions 5, 6, 9).
  Tests first in `curvyo-connector-core`: `gcode_words::pin_word` (`M62`/`M64` 100, `M63`/`M65` 0, `M67`/`M68` Q); `hand.rs` (`HandSwitch::{Hook, Pin}`: Paused
  allowed, Running, Homing, Jogging, Alarm `Busy`, add-on call in flight or `addons.paused` `Busy`, pin without pin words `NotForController` with the
  key, no controller `WrongState`, member `OwnerRequired`); wire golden for `Addons.pins` (left out when empty, an older reader ignores it);
  `virtual_grbl` with `--grblhal`: banner `GrblHAL 1.1f ...`, `M62` to `M65`, `M67`, `M68` acted, pin states readable and logged, plain GRBL 1.1
  still answers `M62` with `error:20`. Then `addon/hand.rs`, `addon/wire.rs`, `gcode_words.rs`, `machine/event.rs`
  (`ControllerCommand::SetPin { line }`, `Event::PinAnswered { pin, error }`, `Controller::pins()` default empty; every other controller refuses `SetPin`),
  `virtual_grbl/{parse,mod}.rs`, `curvyo-connector-io/examples/grbl_virtual.rs` flag. Gate: `package(curvyo-connector-core)`, `package(curvyo-connector-io)` builds.
  **Built (Q5, 2026-12-27).** `gcode_words::pin_word` (public as `curvyo_connector_core::pin_word`; whole `P` or `E`, `Q` rounded and held to
  100, anything else `None`). `addon/hand.rs`: `HandSwitch::{Hook { addon, value }, Pin { output, line, value }}`, `HandNow { state,
  call_busy, held_mode }`, `hand_switch(config, addons, output, value, &HandNow)`, `hand_busy_cause` (Running "A job is running", Homing,
  Jogging, Framing, "Focus point", "Pulse", "A job is waiting for the button", Alarm; Paused now allowed) and the pin rule (no controller
  `WrongState`; key of the held mode, else the laser section, else the spindle section; "output 1 is a pin and mill-grbl writes no M64", `M68`
  for an analog pin; a config with no section says so). `addon/wire.rs`: `PinValue { output, value }` and `Message::Addons.pins` (left out when
  empty, golden `messages/addons_pins.json`, an older reader ignores it). `ControllerCommand::SetPin { line }` and `Event::PinAnswered { pin,
  error }`; `Controller::pins()` (default empty); every controller but GRBL answers `SetPin` with `pin_refused` ("<name> writes no pin
  word"). `virtual_grbl`: `VirtualGrbl::grblhal` (banner `GrblHAL 1.1f ['$' or '$HELP' for help]`, kept over a reset), `parse_line_for(.., hal)`
  with `M62` to `M65`, `M67`, `M68` (`Action::Output`; `M64`, `M65`, `M68` act at parse, `M62`, `M63`, `M67` when the next block starts or the
  moves are done, at once with nothing ahead), `pins()`, `pin_log`, `error:28` for a missing word and `error:3` out of range (**Not verified**:
  grblHAL's own numbers); plain GRBL 1.1 still answers every output word `error:20` (test). `grbl_virtual --grblhal` prints each pin change.
  Tests: `tests/hand_pins_bkdk_s2b.rs`, `virtual_grbl/tests_s2b.rs`, `pin_word_tests`, `controller::tests`; `outputs_connector_bkdk.rs` moved
  to the new `hand_switch` (its "a pin is never switched" and "Paused blocks" rows are what S2b-C10/C11 replace). **Decisions (Proposal).**
  (1) `call_busy` covers an add-on call in flight or served and a job that waits on a failed add-on, for a pin too. (2) The pin word needs
  the config's section dialect: a hand switch of a pin on a config with no section is `NotForController`. **Left (Q6, Q7).** The hub
  (`set_output`) refuses a hook while the state is Paused or a job is active with the slice 2 `Busy` sentence and answers a pin `NotForController`
  with the slice 2 sentence, passing `held_mode: None`;
  `Addons.pins` is always empty from the hub; GRBL answers `SetPin` with the refusal; no `Owed::Pin`, no off words at the job's end, no Resume
  restore. `parse.rs` is about 680 lines (was 578): one parser, split with the next change to it. Nothing obsolete to delete; no change in
  `machine-formats-core`, `curvyo-editor-wasm` or the frontend.
- [x] **Q6** GRBL pins and the job's end (S2b-C8 pins, S2b-C10, S2b-C13 values; decisions 5, 6, 8). Tests first in `curvyo-connector-io` against the virtual
  grblHAL: a pin by hand with no job writes the word and answers on `ok`, `error:n` leaves the value and gives the cause, a pin word only while nothing
  is in flight and nothing owed (else `Busy` "The controller is still taking the job's lines"), values tracked from the aux words of streamed lines and
  hand words and pushed in `Addons.pins` after `ok`, off words at Done, Stop and a failed job once Idle (`M65 P<n>` or `M68 E<n> Q0`, the air's analog pin
  too), none in Alarm or after a lost link, an `error:n` on an off word is a log line and the cause in the final status, a hand pin with no job is off at
  the next job's end. Then `grbl/pins.rs` (`Owed::Pin`, the values, the end set), `grbl/replies.rs` wiring, hub mapping pin to output through the config.
  Gate: `package(curvyo-connector-io)`.
  **Built (Q6, 2026-12-27).** `curvyo-connector-io/src/grbl/pins.rs` (`PinSet`, `Pins` tracker, `Owed::Pin { bytes, set, hand }`, `GrblController::set_pin`,
  `pins_cleared`, `end_with_pins`, `release_pin_end`; `Stream` notes the pin words it writes and the one an `ok` answers; `Controller::pins()` for GRBL).
  Hand word: written at once only when nothing is owed, no stop or jog runs and no job line is in flight, else `PinAnswered` with "The controller is
  still taking the job's lines"; `ok` records the value, `error:n` gives the controller's text and leaves the value. Values come from the `ok` of streamed
  words and hand words, a banner or a lost link forgets them. Off words (`M65 P<n>` or `M68 E<n> Q0`, immediate) for every pin whose last written word
  was above 0: at Done they go out before the job counts as done (the `G49` pattern), after a Stop or failed job once the reset's banner came, never in an
  alarm; the job's end waits for their answers, an `error:n` is a notice line "Pin n off: ..." and turns Done or Stopped into `JobFailedWith` with the
  cause (Proposal). A hand pin with no job stays owed to the next job's end. Hub: `Hub::set_output` (public, `OutputStart::{Done, Wait}`) writes a pin word
  through `ControllerCommand::SetPin`; `ok` is the `Addons.pins` push (`sync_pins` each turn, mapped by `addon::pin_values` through the config), a refusal
  is an `Error` (`Busy` for the busy sentence, else `NotForController`) to the asking connection only (`session.rs` `output_wait`); `handle_message` keeps
  the sync path. Tests (first): `tests/grbl_pins_bkdk_s2b.rs` (13, the controller against the in-process virtual grblHAL), `tests/hub_pins_bkdk_s2b.rs`
  (6, the hub), `addon::hand` `pin_values`. Gate: nextest of connector-core, -io, -server, -ctl (3491 pass), fmt and clippy workspace clean.
  **Decisions (Proposal).** (1) A Stop that ends in `ALARM:3` (the usual one for a reset during a move, as the virtual GRBL shows) gets no off word:
  S2b-C8 says none in an alarm, so the pin stays owed to the next job's end; whether an unlock should send it is for the customer to try. (2) A refused off
  word makes the final status a failure although the job ran. (3) Pins are keyed by number only; a digital P3 and an analog E3 on the same number would share
  one value. **Left (Q7, Q8).** A pin or a hook while Paused still answers the slice 2 `Busy` sentence in the hub (`held`); the notes of the job's value and the
  Resume restore are Q7. No `Owed::Pin` after a reset nobody asked
  for (banner): the pins are forgotten, the off words wait for the next end. The frontend row and the guide are Q8. Nothing obsolete to delete besides the
  hub's slice 2 "controller switches it" pin sentence (gone); `pin_refused` stays for the other controllers. No change in `machine-formats-core`.
- [x] **Q7** The hub: a hook while held and Resume restores the job's value (S2b-C8 hooks, S2b-C9, S2b-C11 hook, S2b-C12; decisions 5 and 7; ux-notes 11.5 and 11.6).
  Tests first in `curvyo-connector-io/tests/`: a hook `set` while Paused runs through the outputs queue with no second `start`, a failure is the entry's cause and
  no pause, Busy while Running or a call in flight; the first hand switch of an output in a hold notes the job's value (hook: last value or `safe`;
  pin: controller value or 0); Resume sets each differing output back first (hook by `set` with `resume_by`, pin by `SetPin`) and only then reaches the job
  machine, the new release point works in a plain feed hold that serves no wait; a failed restore keeps the job Paused with its cause and Resume retries;
  Stop while held takes the safe values (recording-hook order `end`, `start`, `set v`); Continue job from a point inside or after a hook operation sets the
  hook's last value first, after a pin word is refused "Cannot rebuild the state before line n: M62", before the first switch allowed; notes cleared at
  Resume, Stop and job end. Then `hub/addons/outputs.rs` (or `held.rs` if past 500 lines) and the `resume_by` release. Gate: `package(curvyo-connector-io)`.
  **Built (Q7, 2026-12-27).** `curvyo-connector-io/src/hub/addons/held.rs` (new, `HeldState`): at the first hand switch of an output in a hold the job's value
  is noted by output number (hook: the last value the connector set or its safe value; pin: the controller's value or 0). `switch_output` no longer answers
  the slice 2 "A job is running or held" sentence: a hook `set` in a hold is queued through the outputs queue (`own_reply`: a failure is the add-on's cause
  and a log line, no pause) with no second `start`; a pin goes through `write_pin`; `held_mode` is the held job's mode; `call_busy` (a call in flight,
  served, queued, a failed add-on pause or a Resume on its way) answers `Busy` "An add-on call is still running" in a hold. Skipped add-ons (owner's
  Resume without add-ons) answer `Busy` for a hook (Proposal). Resume: `addon_resume` sets `resume_by` when notes exist and answers the status; the new
  release point `held_resume` (in `addons_turn`, when nothing is in flight or queued and no wait is served, so it works in a plain feed hold) recomputes the
  outputs that differ from the noted job value, sets hooks back through the outputs queue and pins through `SetPin` (one at a time, answers in `finish_pin`),
  and only then applies the Resume to the job machine; the notes are cleared there and at the job's end. A failed restore (hook exit or time out, a pin's
  `error:n` or `Busy`) keeps the job Paused: `AddonFailure { id, cause }` is the pause cause of `Status` (`id` is the add-on for a hook and "output <n>"
  for a pin **(Proposal)**, Q8 shows the output's name), the Resume is over and the next one recomputes and retries. A second Resume while one is on its
  way is swallowed (it used to fall through to the job machine). Stop while held: `job_ended` takes S2b-C8's safe values as before and drops the notes (in an
  alarm the pin stays owed, Q6 decision 1). Continue job is untouched (S2-C11 rules, `modal` refuses `M62` to `M65`). Tests (first): `tests/hub_held_bkdk_s2b.rs`
  (10: hook in a hold without a second `start`, failing hook, Busy, pin in a hold, hook and pin restore at Resume, nothing to restore, failed hook and pin
  restore with retry, Stop while held); fixture hook `tests/fixtures/hooks/flaky`. Obsolete and gone: the hub's held guard and its sentence; the Paused-is-Busy
  assertion of `acceptance_bkdk_s2_tester.rs` `s2_c12_refusals_name_their_code_and_nothing_runs` (a tester test that S2b-C11 supersedes; only that block removed).
  **Left (Q8).** The frontend (row, "Resuming", "Paused: Relay not set back"). **Not verified:** a pin word in a feed hold is written only once the controller
  has answered every job line; the virtual GRBL holds the `ok` of a trailing `M5` behind the move, so a hold at a job's last words answers `Busy` until the
  hold ends (the test job ends on the move). A tool-change hold ends through the same `Resume` message (`guide_resume` after the hub's release) and has no test
  of its own here; S2b-C15 (d) in Q8 proves it. No change in `machine-formats-core`, `curvyo-connector-core` or the frontend.
- [x] **Q8** The Machine pane, the guide, the end to end proof and the gate (S2b-C14, S2b-C15, S2b-C16, S2b-C1 UI; ux-notes 11.5 to 11.10). Tests first: frontend
  tests for the Output row (pick, "On" or level field 88 px, "0 to 100"), the pin row's hand switch, the per-state causes ("A job is running", "Homing",
  "Jogging", "Framing", "Focus point", "Pulse", "Alarm", "Resuming"), "Not switched: the machine is busy" and "Not switched: error:20", Resume busy and
  "Paused: Relay not set back (exit 1)" with Resume enabled; `config_link/outputs.rs` `row_of` returns a switch for pins and drops "A job is ready to start".
  An acceptance test per S2b-C15 step (a) to (e) from the guide's commands (virtual GRBL laser with the relay hook: `relay set 100` before and
  `relay set 0` after the operation and none around the second; `--grblhal` with output 3 on pin 3: `M62 P3` and `M63 P3`; a mill page the same; hand
  switch at a CNC tool-change hold with two tools plus the relay in a feed hold, Resume order; Stop leaves relay safe and pin off). Then the
  frontend wiring, the guide section "Outputs from operations" in `docs/guides/connector-without-a-machine.md`, `docs/design-system.md` rows (ux-notes 11.9),
  the debt rows under "What bkdk slice 2b leaves", and `Status` text. Full gate once: fmt, clippy workspace, nextest workspace, rustdoc, `npm run build:wasm`,
  `tsc`, `npm test`, `oxlint`, `scripts/check_docs.py`.

### Open for the product owner (blocks the tester, not the build)

C34 items 1 to 6 (restate in `specification.md`), and for the ux-engineer: the Output row when not connected, the offline Export refusal text and the pin's
Busy cause in a feed hold ("The controller is still taking the job's lines"). Build proceeds on the architect's defaults.
### Closing round (Slice 2b, implementer, 2026-12-27)

Closed from three verify rounds and the lead's decisions L1 to L7:
- **Architect 1 to 8:** ADR 0hq1 decision 5 and adrs.md C34 name `HandSwitch::Pin { output, line }`, `PinAnswered { pin, error, busy }` (`busy` internal, not on the wire)
  and the newtypes `OutputNo`/`LevelPct`; the stale `Busy` debt row is narrowed; the three files over 500 lines and the CNC `dropped()` mirror are debt rows;
  `stored_output` returns `Option<Option<OperationOutput>>` (no dead `Mode`; `#[allow(clippy::option_option)]` with its reason: has the row, and what it stores);
  `pairs()` carries an `// invariant:` and a `debug_assert`; spec S2b-C8 reads "since the last job's end or since the link opened"; C34 items 1, 2 and 5 are marked answered.
- **UX 1 and 2 (L5):** "<Name> takes no outputs yet" is cause 1, first, for the pick's detail, every hand-switch row (hook and pin) and Add output, built without a change in
  `machine-formats-core`: the mill by the connector's family table (`family_of_key`, `row(family).outputs`), the laser by the public `lacks(dialect, Need { outputs })`
  (`config_link/no_outputs.rs`). The two causes that were already built ("writes no M62/M64") follow it.
- **UX 3 and 4:** the Output check has one line per operation whose output the machine lacks (`output/output_lines.rs`), laser and mill; the mill's line is a `warn`, as the laser's.
- **UX 5 (L4):** with no config held a stored output stays the selected last row of the pick, detail "Not connected" (Proposal); "Missing" only where a config is held and lacks it.
- **UX 6:** design-system "228px in the mill body and 240px on the laser". **L1:** the ignored tester test `s2b_c11_a_pin_is_switched_in_a_hold...` is deleted.
- **L7 (the customer's "Die Luftpumpe kann auch ein Wert sein"):** read and tested end to end, no gap and no change in code. The air pump as a hook output writes `(curvyo addon air 60)` at
  Export and `M68 E2 Q60` at Send, as an analog pin on grblHAL `M67 E4 Q60`; an operation's Output on an analog output writes its level (laser hook, mill pin, 60) and the row shows it
  (`l7_` tests). Recorded in `specification.md` "Customer questions".
- **Tester coverage:** F2 (S2b-C2 survives copy, paste, duplicate has no editor API) and F3 (a pin at an M0 hold end to end) name no seam that a real path needs; no seam was added.
  The one tester helper change of fix round 2 is accepted (L3); one `&` lint in `acceptance_bkdk_s2b_r3_tester.rs` `bytes` was fixed (by value).

### Known for the PR (Slice 2b: Outputs from operations and the wider hand switch)

**Over-size files** (CLAUDE.md section 5; the list and the split rule are in `docs/technical-debt.md` "What bkdk slice 2b leaves"): `curvyo-editor-wasm/src/session/machines/config_link/outputs.rs` 581
(the Outputs group's rows and edit in one read of the link), `.../config_link/mod.rs` 521, `.../operations/settings_view.rs` 633, `.../output/view_json.rs` 516,
`.../output/operation_outputs.rs` 502 (the refusal, translation and cache of one job's outputs; the check lines are split out into `output_lines.rs`),
`curvyo-connector-core/src/message/mod.rs` 890 (one variant per wire type), `curvyo-connector-io/src/hub.rs` 730, `hub/addons.rs` 534, `session.rs` 788,
`curvyo-connector-core/src/machine/event.rs` 519, `grbl/replies.rs` 504, `virtual_grbl/parse.rs` 652; tests: the tester files, one rig and one scenario each.
**Over-size functions:** `cnc/view_json.rs` `cnc_view` (117, one linear view), `output/view_json.rs` `output_group_view` (100, was 76 on main, one linear view), `config_link/outputs.rs` `machine_outputs` (about 110) and `row_of` (about 92),
`cnc/export.rs` `cnc_written` (about 80), `session.rs` `flush_statuses` (73), `connector_stand_in.rs` `connector_takes_with` (80), `grbl/replies.rs` `on_answer` (74),
`virtual_grbl/parse.rs` `parse_line_for` (91) and `read_block` (83). Split with the next change in each file.
**Proposals for the PR text:** `machine.operation_output` v1 at level `Readonly`; the Output row's wording ("Output: None", "· missing", "Not connected" for a stored output with no
config held); "Waiting for the start at the machine" for the hand switch's footer state; `LevelPct` as the typed level (`{"n":4,"pct":60}`, bytes unchanged); a pin's
restore failure is told by the id "output <n>"; a skipped add-on answers `Busy` for a hook in a hold; the pin by hand in a feed hold answers `Busy` until the controller has
taken every line; cause 1 "<Name> takes no outputs yet" ranks first for the pick, the hand switch and Add output.
**Changed accepted behaviour:** S2-C12 (the hand switch also while a job is held and for pins; its Paused is no longer `Busy`), S2-C8 and S2-C10 as widened (a pin's off word at Done,
Stop and a failure, and after an alarm at the first Idle), S2b-C8 restated ("since the last job's end or since the link opened"), S2b-C11 restated (a pin in a hold with
unanswered lines answers `Busy`), the footer wording of the held states (`design-system.md`), the ADR 57jb, e7py, dqvc and hg07 notes "Amended by 0hq1".
**Not checked:** no browser check of the Output row or the Outputs group (one agent drives the browser, none was asked); no component test for `OperationOutputField.tsx`
(only the lib helpers); whether a real grblHAL applies `M62` to `M68` in a feed hold, at an `M0` or at a tool change, and its own error numbers (Not verified in the spec);
S2b-C2 "survives copy, paste, duplicate" has no editor-level API (only Undo and Redo are tested); the full workspace nextest and `RUSTDOCFLAGS` doc gate are the lead's before the push;
Windows and macOS runs are nightly. `format_version` unchanged; the wire change is additive (`Addons.pins`, optional); `machine-formats-core` v0.1.0 needs no change (nothing OPEN).
