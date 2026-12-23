# Plan for Continue job

Slice 1 (criteria 1 to 10) is merged (PR #727). Slices 2 to 8 are built on branch
`story/continue-job-and-machine-database`: slice 2 and 3 are tasks 13 to 34, slice 4 (criteria 20 to 22, machines without
limit switches) is tasks 35 on, slice 5 (criteria 23 and 24, the drag of the entry ring and the press counts) is the section
"Slice 5 tasks", slice 6 (criteria 27 to 34, two reference points set by hand, shift and turn, laser) is the section
"Slice 6 tasks", slice 7 (criteria 35 to 38, the laser job makes its reference marks) is the section "Slice 7 tasks", and
slice 8 (criteria 39 to 41, the mill makes or takes its reference points) is the section "Slice 8 tasks" at the end.
Tasks 1 to 12 are slice 1 (Rust: 1 to 9, frontend: 10 to 12);
tasks 13 to 23 are slice 2; tasks 24 to 34 are slice 3; tasks 35 to 47 are slice 4; tasks 48 to 55 are slice 5; tasks 56 to 65
are slice 6; tasks 66 to 80 are slice 7; tasks 81 on are slice 8.

## Affected crates/modules
- `curvyo-cnc-core`: `gcode/pass_starts.rs` (new, pure).
- `curvyo-connector-core` (slice 3: `machine/tool.rs` new, `job_list` `StopPoint.length`, `message/job_list.rs`
  `ToolNeed`/`ToolChoice`, `restart/position.rs`, `change_guide` `Guide::with_length`): `job_map.rs` (new), `modal.rs` (scoped rebuild), `machine/entry_plan.rs` (new: released
  points), `machine/restart.rs` (`ContinueJob`), `machine/change.rs` (`SubmitJobMap`), `job_list/` (`Entry.map`,
  `Entry.change_plan`), `message.rs` (`SubmitJobMap`, `ContinueJob`, `ListEntry.entry_points`), `access.rs`,
  `codec.rs`, `change_guide/plan.rs` (`spans`).
- `curvyo-connector-io`: `admin_log.rs` and `hub/journal.rs` (`continue-job` line), the stop-only gate.
- `curvyo-editor-wasm`: `session/cnc/` (build the map from `job.moves`, `move_lines`, operation names, tools).
- `curvyo-app`: send `SubmitJobMap` beside the change plan (Rust half of the plumbing).
- `frontend`: the Continue bar, entry marker, Earlier/Later (task 10 to 12, second dispatch).
- Slice 7: `curvyo-document-core` (feature `laser.reference_marks`, labels), `curvyo-laser-core` (register read,
  `job_reference_marks.rs`, `MoveKind::Mark`, the writer's mark span), `curvyo-connector-core` (`JobMap.references`/`marks`,
  `fits(lines, mode)`, a laser map, reference points from the marks), `curvyo-editor-wasm` (register commands, default on
  for new laser pages, the laser map in `SendJob`), `curvyo-ui-core` (labels), `frontend` (switch row, reason line), `docs`.
- Slice 6: `curvyo-connector-core` (`turn.rs` becomes `turn/` with `map.rs`, `line.rs`, `text.rs`: the rigid map with its
  turn, the line rewriter, the travel check; `machine/references.rs` new: `SetJobReference`; `machine/workpiece.rs`: two
  confirms; `Entry.references`, `Held.references`, `ListEntry.references`/`hand_references`; `message/`, `access.rs`,
  `codec.rs`), `curvyo-connector-io` (`admin_log.rs`, `hub/journal.rs`: `job-reference` and the longer `continue-job` line),
  `curvyo-app` (`SetJobReference` command), `curvyo-editor-wasm` (the two-point map for the bar, the head ring through the
  inverse), `frontend` (Job references rows, two-point Workpiece step, markers 1 and 2, head ring), `docs`.

## Tasks
- [x] 1. Pass starts of a written job: pure function over `job.moves` and `move_lines`, table tests per move shape
  (fulfils AC 2, 3, 4; ADR X1) Rust
- [x] 2. `JobMap` type with `fits(text)`, `SubmitJobMap` message, access row, codec, goldens
  (AC 10; X1, X4) Rust
- [x] 3. Scoped rebuild in `modal` (`G53`, `G38.2`, `G10 L2/L20`, `G43.1`, `G49`, `M6`, `T`), strict `before` unchanged
  for laser, foreign files and jobs without a map (AC 5; X3) Rust
- [x] 4. Stored `Entry.map` and `Entry.change_plan` (optional fields, old `list.json` still loads), repopulated at
  restore; **in the same commit as task 3** (AC 5; X3, X5) Rust
- [x] 5. Released entry points: ceiling (today's `restart_line`), floor (first point of the tool run), no crossing of a
  tool change, spans of the change plan, cause "Stopped at a tool change", no map = one point
  (AC 3, 4, 5, 6, 10; X2) Rust
- [x] 6. `ListEntry.entry_points` (`line`, `at`, `operation`, `pass`, `passes`) and `restart_line` = proposed (AC 2; X2) Rust
- [x] 7. `ContinueJob { job_id, line }`, `RestartFromLine` as alias for the proposed point, same first-cause order, mill
  entry of `restart::mill_entry` at the chosen point, laser entry unchanged, "Not started: Continue from line n"
  (AC 6, 7, 8; X4) Rust
- [x] 8. `admin.log` `continue-job` line with kind (proposed, earlier by n); `restart-from-line` event deleted
  (AC 9; X4, X10) Rust
- [x] 9. editor-wasm builds the map; curvyo-app sends `SubmitJobMap` after `SubmitChangePlan`, before `Start`
  (AC 2, 10; X1, X9) Rust
- [x] 10. Continue job button replaces Restart from line, toggle, greyed causes (AC 1) Frontend
- [x] 11. Continue bar: entry name and line, Earlier/Later, entry marker on the page (AC 2, 4) Frontend
- [x] 12. Armed Start confirm sends `ContinueJob`; tests of `restart_from_line_0118` move to the flow (AC 1, 7, 8, X10)
  Frontend

## Slice 2 tasks (the workpiece was set up again or moved; criteria 11 to 15, 25, 26)
- [x] 13. `message.rs` split into `message/` (`mod.rs` keeps `Message`; value types by topic); behaviour-preserving
  first step, no golden moves (adrs X9 "message.rs")
- [x] 14. `restart::position` returns the proof that is missing; `restart.rs` splits at it (`restart/position.rs`);
  the Machine cause stays first, `ListEntry.offset_change` filled whatever the homed state (AC 11, 13; X6 notes)
- [x] 15. `ContinueJob.workpiece` (mill) and `references` (laser, one point); `continue_gate` checks them against the
  live state: "Work offset changed", "Head moved from the reference point", a mill refuses references, a laser
  refuses workpiece (AC 11, 12, 15; X4, X6, X11)
- [x] 16. `Entry.run_offset`, `Entry.turn` (shift only) in `list.json`; the held job fixes `run_offset` at its first
  Start, a continue copies it (fallback: `StopPoint.work_offset` XY), `interrupt` and the crash write carry it
  (AC 25, 26; X11 note 2026-12-22)
- [x] 17. `ListEntry.reference` (start of the first burning move of a laser job, work XY) and `ListEntry.turn`
  (AC 14; X11)
- [x] 18. `turn.rs`: the shift of one G-code line, X and Y words only; per word kind a table test and a golden
  (G0/G1, arcs with I/J, G53, G91, G20, G28/G30/G92/G10 refused, MAX_LINE); applied to the remainder before
  `prepare`; the entry's travel and `StartAt.target` go to the shifted point (AC 25, 26; X11, X12 shift part)
- [x] 19. `admin.log` `continue-job` line carries the workpiece old and new, the reference point, machine XY and
  shift (AC 12, 25; X4)
- [x] 20. Virtual GRBL: the first line burned after the entry lies at the confirmed point, offsets unchanged after
  the job (AC 25, 26)
- [x] 21. `curvyo-render-core` `job_reference_marker` (12 px ring, two 20 px lines with a 4 px gap, 4 px casing, accent
  or ink), `curvyo-editor-wasm` `job_point_place` (the work-XY placement of `set_focus_ring`, one function) and
  `session/output/job_reference_markers.rs` (set, clear, labels as host text; drawn first, under the rings) with the wasm
  calls; a marker alone makes `frame_head_overlay` show (AC 14; X11 note "its own draw item") Rust
- [x] 22. Frontend Workpiece step: `lib/continueWorkpiece.ts` (pure: the step by machine and row, changed axes, shift text,
  clear rules, guard), `ListEntry` reads `offset_change`, `reference`, `run_offset`, `turn`, `tool_need`; `ContinueSteps.tsx` (`WorkpieceGroup`)
  (done form with Workpiece moved, "Workpiece is set up", "Head is on the point", 400 ms guard, "Machine is moving");
  `continueCause` drops the causes the steps took; the laser step only on a row that carries `reference` (older connector);
  `ContinueJob` sends `workpiece` and `references`; Focus point greyed "Continue job" while a reference step is open; the
  head ring stays off while it is (AC 11 to 15; ux-notes 2, 3, 6, 7, 8, 11; X28, X49) Frontend
- [x] 23. `docs/design-system.md` "Continue bar" and "Job reference marker" rows; `0118` ux-notes W55 gains the cause
  "Continue job" (adrs X10) Docs
- [x] A4 (older connector drops `references`): the laser reference step is offered only when the row carries `reference`,
  tested in task 22

## Slice 3 tasks (the Tool step; criteria 16 to 19)
- [x] 24. `StopPoint.length { reference_z, offset }` (optional, an old `list.json` loads), kept by the guide over `end()`
  (`Guide::length`, `Guide::with_length`) and by the machine for the interrupt and the crash write (AC 16; X5, X7) Rust
- [x] 25. Wire: `ContinueJob.tool: measured`, `ListEntry.tool_need` (`stopped_at_change`, `length_missing`), goldens per
  value (AC 16, 17; X4, X7) Rust
- [x] 26. `restart::offset_change` takes the stored length: Z is unchanged when live Z = stored Z or stored Z less the
  length; table test and the virtual GRBL check (AC 16; X7 note 2026-12-22) Rust
- [x] 27. `machine/tool.rs`: the Z-write/contact proof by break count, cleared at every interrupt and by a probe leg
  that does not touch; `SetZero` Z, a written `G10 ... Z` (hub) and a contact set it (AC 17, 19; X7) Rust
- [x] 28. The gate: `tool_run` (need needs `tool: measured`; measured needs the proof: "Z not set since the stop";
  "Tool not measured"; "Stopped at a tool change"; a laser refuses `tool`) and Z-only changes do not ask the Workpiece
  confirm after a measured tool (AC 16, 17, 18; X6, X7) Rust
- [x] 29. Entry lines: `G43.1 Z<offset>` after `M5 M9`, before the retract (`restart::sensor_entry`); the guide of the
  continued run starts with the stored reference; "start the job over" and the scoped `G43.1` refusal are gone
  (AC 16; X3, X7) Rust
- [x] 30. A stop inside a change: after the proof, the first pass of the new tool's run is the one released point and
  `tool_need` stays; Same tool releases none (AC 16; X7) Rust
- [x] 31. `admin.log` `continue-job` line carries `tool same|measured` (AC 16; X4) Rust
- [x] 32. Tests `tests/tool_x0k2_slice3.rs` (`c16_` to `c19_`), guide, position and modal tests (AC 16 to 19) Rust
- [x] 33. `docs/technical-debt.md`: grblHAL changer jobs with `G43` release no point after their first change; the
  older "start the job over" note is amended Docs
- [x] 34. Frontend: Tool step in the bar (Same tool, New tool, rows of the measurement in the footer, "Z is set"
  returning on "Z not set since the stop", opening states from `tool_need`), `curvyo-app` command field `tool`
  (AC 16 to 19; ux-notes 2, 3, 5, 8, 11, X25, X26, X29, X30): `lib/continueTool.ts` (pure), `ContinueSteps.tsx` (`ToolGroup`), the
  Entry group waits with "Stopped at a tool change", `continueCause` leaves `tool_need` words to the step Frontend

## Slice 4 tasks (machines without limit switches; criteria 20 to 22; adrs X8 as revised 2026-12-22)
Everything below applies only where `homing_on == Some(false)` (`$22=0` as read); `None` and `Some(true)` take today's
paths (criterion 22, a test per old path).
- [x] 35. `machine/restart.rs` (499 lines) splits: the run of a continue (`run_restart`, `take_back`, `give_back`,
  `before_line`, `reached`) moves to `machine/restart_run.rs`; behaviour-preserving, first step (CLAUDE.md §5) Rust
- [x] 36. `Machine::no_home`; `plan_all` runs again when `HomingEnabled` changes the capability (the released points depend
  on it) (AC 20, 22; X8) Rust
- [x] 37. The home gate: `machine_cause` says "Position unknown" in place of "Not homed" and drops the mill `homed` cause;
  `HomeRequired` is dropped for a mill entry without a change plan; an entry with a stored change plan says "Tool change
  needs a homed machine" and a press still gets `HomeRequired` (AC 20, 21, 22; X8 home gate) Rust
- [x] 38. The work retract: `restart::Retract {Machine, Work}` for `mill_entry` and `sensor_entry`; `entry_plan` finds the
  highest Z of the `G0` rapids before each point (units and `G90`/`G91` followed, `G53` skipped); a point without one is
  not released and the plan's cause is "Retract height unknown" (AC 21; X8, adrs item 16) Rust
- [x] 39. The confirm: the press is refused with "Position unknown" until `workpiece` (mill, the controller's offset) or one
  `references` point (laser, head still on it) came; an unchanged offset is no exception; the confirm is logged with the
  old and new offset (AC 20, 21; X8, X4) Rust
- [x] 40. The crash proof `Machine::prove_restored` in `machine/interrupt.rs` (`restored` field filled by `restore`, checked
  at the first machine position after the connect, `HomingEnabled` read before it): within 0.01 mm of the stored position
  and not at machine zero keeps the entry unbroken; any other position asks (AC 20, Frage vqt3 A; X8) Rust
- [x] 41. Tests `tests/no_home_x0k2_slice4.rs` (`c20_`, `c21_`, `c22_`), a golden for the work-retract entry, the virtual
  GRBL bench in `curvyo-connector-io/tests/grbl_no_home_x0k2.rs` (mill with `$22=0`: every line accepted, no `G53`; laser
  after a reset: the first burned line lies at the confirmed point, offsets unchanged) (AC 20 to 22) Rust
- [x] 42. Frontend: `machineControls.ts` (the Machine step of a machine without homing: "Position unknown", "Alarm" with
  Unlock, no Home anywhere in the bar), `continueWorkpiece.ts` ("Position unknown" opens the mill and laser step by itself),
  `MachineGroup` out of `ContinueBar.tsx` (the bar was 471 lines), "Position is your word" with the You chip after the
  confirm (AC 20, 21; ux-notes 2, 4, 9) Frontend
- [x] 43. Docs: `docs/technical-debt.md` row (a foreign `G53` after a reset on `$22=0`), the slice 4 doc amendments of
  `adrs.md` and `ux-notes.md` lists Docs

## Slice 4: decisions and what is open
- (Proposal) The unproven position of a machine without homing is the connector's `restart_cause` "Position unknown" (no new
  wire field, no golden moved), like "Not homed" is for a machine that homes; the app turns it into the Machine step and the
  Workpiece step, and `continue_gate` lets the owner's confirm through (`Machine::workpiece`: a mill's offset, a laser's
  reference point). An unchanged offset needs the confirm too, and it is logged (old and new offset) with Start.
- (Proposal) The work retract is `G0 Z<highest rapid Z before the entry>` (`Modal.rapid_z`: work `G0` moves only, `G53`,
  probe legs and `G43.1` excluded, units and `G91` followed); it may lower the tool when the head stands higher than that
  height, since that height is the job's clearance.
- (Proposal) `restart::Retract {Machine, Work}` for `mill_entry`/`sensor_entry`; a point without a rapid is not released and
  the plan's cause is "Retract height unknown" (`entry_plan::RETRACT_UNKNOWN`); the plans are made again when `$22` becomes
  known (`set_homing_on`).
- The crash proof (`Machine::prove_restored`) runs at the first machine position after a restore, once, only when `$22=0` is
  known by then (the bench test `grbl_no_home_x0k2` shows that the controller reports `$22` before the first position).
  `ControllerConnected` needs no arming: positions are not taken in NoController.
- `admin.log` gains nothing new for slice 4 beyond the mill's workpiece confirm with an unchanged offset (the existing
  `workpiece` field); "Position is your word" itself is not logged (not asked in the criteria).
- `curvyo-app` and `curvyo-editor-wasm` did not change: no new command field and the capability is the Welcome's
  `ControllerSettings.homing`; the list is passed as JSON. `npm run build:wasm` ran for the gate only.
- Not seen: a real board without limit switches; the frontend in a browser (pure logic and the wiring by `tsc` and the new
  `continue_nohome_x0k2.test.ts`); a firmware that restores its machine count at power-up (X8 residual).
- `machine/list.rs` is 511 lines (task 40 added 6); `machine/restart.rs` was split (task 35): 405 lines now, `restart_run.rs` 158; `list.rs` is justified by the one arming line `restore` needs.

## Where the code differs from the spec or ADR notes
- ADR X1 lists the work safe height in `JobMap`; it is left out for good: X8 (revised 2026-12-22) takes the highest Z of
  the rapids before the entry, so no map field is added.
- ADR X5 says the plan moves "into the entry"; the machine keeps its in-memory maps as the runtime copy (the guide reads
  them) and the stored entries carry them (overlay when an entry is stored or interrupted, filled back at restore).
- Criterion 1: "Not homed" and "Alarm" are the Machine step on a machine that homes; the connector keeps refusing with
  those causes and the app derives the step from `Status` (frontend).
- `jobs.log` still writes "Restart from line n" (golden `jobs_restart.log`); only `admin.log` and the notices change.
- The app's Rust command enum gains `Continue { job_id, line }` beside `Restart`; the frontend switches to it.
- Criterion 5: after a grblHAL canned drill no point is released (row in `docs/technical-debt.md`).

## Frontend of slice 1: where it differs from the notes
- (Slice 1 as built, superseded by slice 4) The app could not tell a machine that homes from one that cannot, so the Machine
  step showed on every mill page. It can: `ControllerSettings.homing` (`$22`) is in the Welcome; `machineControls.ts`
  `stepApplies` reads it, and slice 4 uses it for the Machine step without Home.
- Earlier greys with "At the start of the job" always; "At the first cut of this tool" needs to know a tool change lies before
  the first point, which `entry_points` does not say (slice 3).
- The entry marker is the target ring (`set_focus_ring`), which now also places a work XY on a CNC page
  (`curvyo-editor-wasm` `focus.rs`, one branch, one test). It shares the ring with the Focus point mode: opening the Jog tab's
  Focus point mode while the flow is open replaces it. The marker is drawn on the active page whose profile opened the flow.
- Other Select-tool sub-bars (Crop, Recognise, Tiling ...) are not hidden while the Continue bar shows; only the Select bar is.
- The laser's marker needs the page's Start pick to map (Start is Head position gives none, as Focus point).
- Not seen in a browser or against the virtual GRBL; tests cover the pure logic and the wiring by source match.

## Review round of slice 1 (architect and ux-engineer, 2026-12-17)
- [x] A1 lenient map and plan in `list.json` (`StoredList::parse`), both dropped together, `fits` checked in `adopt`
- [x] A2 at most 100 points of the current operation plus the first of each earlier one (`MAX_CURRENT_POINTS`)
- [x] A3 `SubmitJobMap` refused for an interrupted entry and when a map is stored; a change word of the text bars every
  point before it
- [x] A4 `G43.1` stays refused until slice 3 (departure noted in `adrs.md` X3), `G10` only as `L2`/`L20`; virtual GRBL: a
  reset drops the tool length, so the continue is refused by "Work offset changed"
- [x] A5 `ContinueJob`, `SubmitJobMap`, `SubmitChangePlan` are known codec types; the app sends `restart` when a row has
  no `entry_points` (old connector), else `continue`
- [x] A6 pass starts split at a retract to the safe height (items of one pass each); a peck's retract does not
- [x] A7 `EntryPoint.after_change` on the earliest point; A8 `ControllerSettings.homing` in the `Welcome` (not in a
  settings read, so its goldens stay); A9 `jobs.log` says "Continue from line n" (`jobs_restart.log` re-cut)
- [x] U1 to U12 in the frontend; U5 leaves the fixture Lock bar hidden (not deselected) while the flow is open.
  The Frame row is gone while a checklist asks, so the head ring is cleared then.

## Review round of slice 2 (tester, architect, ux-engineer, 2026-12-23)
- [x] T1 to T5 (the five failing acceptance tests) and A1/U1: `modal::first_burn` takes the end of the first burning
  move when nothing gave its start (`G1 X0 Y5` as line 4); the entry's place only when nothing burns
- [x] A2/U2: "Work offset changed" is no longer put into `restart_cause` (criterion 11); the press without the
  confirm is still refused (`Machine::workpiece`). Tests of slice 1 that expected the cause now expect none
- [x] A3: a changed offset on an entry that runs in a work system other than G54 stays a cause with no step
  (`Machine::other_work_system`), a confirm is refused; test added
- [x] A5: `G92` and `G92.1` are refused whatever their words, `G10`/`G28`/`G30` with X or Y also in `G91`; a shift
  within 0.01 mm is no longer stored (`Entry.turn` stays `None`, also U4); one tolerance (`turn::SAME`); `shift_line`
  and `Machine::workpiece` split below 60 lines; module docs without "and"
- [x] U3: `ListEntry.run_offset` (laser, fallback applied) so the done form can show `m - (p + run_offset)`
- [x] A4 (older connector drops `references`): task 22 offers the reference step only when the row carries
  `ListEntry.reference`; adrs note X11 added
- [x] Not applied, A5 bare `[f64; 2]` in `turn.rs`, `workpiece.rs`, `entry_plan.rs`: work coordinates of text words,
  kept as plain pairs like `Modal.position`; a newtype is a wider change (left for the lead)
- [x] Not applied, A6 criterion 32 travel check of the shifted job (slice 6: task 58), `serde(default)` of the angle (slice 6: task 56),
  U5 to U7 (ux-notes edits are the UX engineer's), the `held_job()` doc is changed

## Known for the PR (slice 2)
- Built: render-core `job_reference_marker`, editor-wasm markers and `job_point_place`, the frontend Workpiece step,
  the canvas labels, docs rows (design-system, 0118 W55).
- Proposals: the reference is the end of the first burning move when the text gives no start; a G55 job keeps the
  refusal and has no step; `ListEntry.run_offset` is new on the wire (optional); the laser step shows only when the row
  carries `reference` (old connector safe); Focus point's "Continue job" comes after "Not homed".
- Accepted behaviour changed: `restart_cause` no longer says "Work offset changed" (criterion 11); `G92` anywhere
  from the entry on refuses a shifted continue.
- Not built then: X37 (head ring through the inverse map after a shift). Slice 4 and the Entry drag came later (slices 4 and 5).
- Not seen in a browser or against a real controller; the virtual GRBL covers the burned lines and no written offset.

## Slice 3: decisions and what is open
- (Proposal) A sensor job whose stop stored no length measured by scenario C takes the contact as the reference (offset
  0), as the guide's reference run does; the work Z the owner set up stays.
- (Proposal) A probe leg that ends without a contact discards the Z write and the contact since the stop: the
  measurement starts again (criterion 19).
- (Proposal) A laser entry refuses `tool: measured` ("A laser job has no tool").
- (Proposal) A Z-only change of the work offset is ignored by the gate when `tool: measured` came on a job without a
  sensor (X25); on a sensor job the length is inside the offset, so a Z change is the owner's (adrs X7 note of
  2026-12-23). `ListEntry.offset_change` lists it; the app keeps the Z of the measurement's own Z write out of the
  Workpiece step until the Tool flow closes (ux-notes 11, X25; task 34).
- (Proposal, review of 2026-12-23) The proof rules of the X7 note of 2026-12-23: a contact counts on a sensor job only;
  a job without a stored length needs a Z write and then a contact; a Z set by hand makes the spindle's cutter the
  reference; a job start or a Stop clears the proof.
- Accepted behaviour changes: criterion 9's test now expects `tool: same` in the logged confirmations; S7-C6's test of
  a sensor restart expects "Tool not measured" for an entry without a stored length (was "start the job over").
- Not applied from the review: S2 (count Zero Z on the controller's ok): the tester's tests count it at the press, as
  the core cannot see the ok; so the line "a Zero Z the controller refuses after the connector accepted it" below stays.
  S5 (`LengthMissing` for a stop before the first measurement) is safe and stays. May: `restart.rs` (499 lines) splits in
  the next slice.
- Known open: `x0k2_s3_c16_a_measured_new_tool_releases_the_first_pass_of_its_run` fails because the tester's fixture
  `change_text` never states Z before line 33 (X3: a mill point needs Z); the tester adds a `G0 Z` rapid.
- Not seen: a real GRBL or grblHAL that reports `WCO` with the tool length (X8 note); the frontend (task 34); a Zero Z
  that the controller refuses after the connector accepted it still counts as a Z write.

## Validation
- Core tables and goldens for the new messages in `curvyo-connector-core/tests/`; virtual GRBL line-by-line check of an
  entry after a planned and a probed change (AC 7); no G-code writer golden may change.
- `cargo nextest` for the touched packages, `cargo check --target wasm32-unknown-unknown` for the core crates,
  `npm run build:wasm && npx tsc -b --noEmit`.

## Slice 3 app side (Proposal)
- No description, or a changer, is scenario A (one "Z is set" row); scenario D measures in place with no path.
- A plate Measure writes `active_values` z = thickness to the active system (read points, else G54) through `connector_points`.
- The legs of a Measure press are built in the session from the stored description (`machine_measure_legs_json`).
- Stop, an alarm or a lost connection discards the run (`interrupted`), never "Same tool" (criterion 19).

## Review round of slices 2 and 3, app side (tester, architect, ux-engineer, 2026-12-23)
- [x] Tester: no product finding (the hook test `c51_...` is a load flake, 3 of 3 pass alone; the connector-io package ran again in the checks below).
- [x] A1 (must): the Measure legs come from the session (`machine_measure_legs_json`, `machine_pane/measure_legs.rs`): safe Z, the route, the position, from `change_setup`; refused without the head's place, without the matching position ("No sensor position is stored"), by `check_path` ("Home first", "Outside the travel"); no invented 50 mm or feed; TS `measurePlan` is gone.
- [x] A2 (must): the Entry waits until `entry_points` arrive (`pointsPending`); the refusals "Stopped at a tool change" and "Tool not measured" return the Tool step to its first row with the connector's words (`refused`).
- [x] A3: a sensor job without a stored length has the scenario `sensor_new` (Z is set, Measure, Probe touched).
- [x] A4: a plate writes to the active system of the read points (else G54).
- [x] A5: path refusals are the row's failure words with Retry probe. A6: the footer's Measure has the 400 ms guard.
- [x] A8: `job_reference_marker` moved to its own render-core module (`toolpath_look.rs` is 520 lines again); plan file names fixed.
- [x] U1: the Jog tab draws no head ring while a reference step is open. U2: one focus rule for every step. U3: one polite region for the bar. U4: step buttons grey with "Connection lost" or "Machine is moving".
- [x] U5, U6, U9, U10 and the mays: tooltip rule (name, then cause), the cleared confirm is open not failed, one Retry probe name and glyph in both places, the two design-system rows, `--selection-casing` halo, the confirmed description carries the shift, Earlier and Later absent while the Entry waits, `markers(..., 0)` while the confirm is next, module headers.
- [x] Not applied, U8 (Start's greyed cause "Stopped at a tool change" before New tool): the tester's `toolStartCause(stopped_at_change, NO_TOOL) === "Tool not measured"` (`acceptance_x0k2_ui_slices_2_3_tester.test.ts`) says the other word, ux-notes 11 line 435 says this one; the lead decides.
- [x] Not applied, U7 (criterion 18, a mill job without a tool): `ListEntry` carries no no-tool signal; needs the architect or the lead.
- [x] Not applied, A3 changer: `scenarioOf` keeps a changer as scenario A; whether the gate's `has_sensor()` is true for a changer plan is not checked.
- [x] Not applied, A7 (`family_look` draws no `frame_head_overlay` on a CNC page): needs a browser; not seen.
- [x] Not applied, A8 sizes: the `Bar` component (about 330 lines) and `JobList.tsx` (532 lines) stay; justified in the PR: the bar is one toolbar of five groups sharing one flow; the list only grew by the entry for the continue.

## Known for the PR (slices 2 and 3, app side)
- Proposals: Start stays enabled while the Entry waits for `entry_points` after a measurement, so that the connector's word ("Z not set since the stop", "Stopped at a tool change") can bring the Tool step back; a plate writes to the active system (G54 before the points are read); a sensor job without a length asks "Z is set" before Measure.
- Accepted behaviour changed: "sensor without length" takes 5 presses from Continue job to Start (was 3: Z is set is a row now and Measure opens the rows), ux-notes section 3.
- New failure words: "Work Z not set" and the path words (ux-notes 11 rows added).
- Not seen in a browser or against a real controller: the focus rule, the live region, the Jog tab ring, the Measure path.

## Review round of slice 4 (tester, architect, ux-engineer, 2026-12-23)
- [x] 44. `Modal`: a change of the work system forgets `rapid_z` (a height of another frame); test first (architect 1).
- [x] 45. `Machine::retract` gives the `G53` retract only when homed; one `restart::NOT_HOMED` const; `restart_run.rs` uses
  `RETRACT_UNKNOWN`; `set_homing_on` moved beside `no_home`; `continue_gate` split (`refuses_home`); module docs (architect 2, 3, 5, 6).
- [x] 46. adrs X8 "Where" now says what the code does (`restore` arms, the first position runs the check) (architect 4).
- [x] 47. Frontend: the confirm of a machine without homing is cleared by an Alarm (`clearedBy`, ux 1); the done form follows
  `yourWord` and `--toolbar-icon` (ux 2, 4); the group has `aria-description`, no sr-only copy, the chip is `role="img"` (ux 5, 11);
  the Machine step coming back is said once (ux 3); Unlock uses `greyed`, `useGuard` and `unlockCause` (ux 6); the two
  words of slice 4 beat the waiting text (ux 7); `docs/design-system.md` (ux 9, 10).

## Known for the PR (slice 4)
- Proposals: "Position known" (muted, no tick) is the Machine group's done form on a machine without homing when the
  connector proved the position (head in place after a Stop) and no confirm was given; the Alarm of a reset is what clears
  the owner's confirm on `$22=0` (a head that was jogged after the confirm does not).
- Not applied, for the lead or the product owner: architect 7 (criterion 20 against X8: on `$22=0` a plain Stop followed by
  a jog asks one confirm; fails safe, the product owner decides whether `unbroken` alone should prove it); ux 8 (the unknown
  position is read from `restart_cause` only: after a reset at a tool change the connector's tool cause comes first, so both
  "Position unknown" steps stay hidden until the measurement is done; a `ListEntry` flag is a public API change, architect first);
  the Unlock button stays greyed without a cause while another command is busy (Home does the same).
- `machine/list.rs` is 511 lines (justified above); `continue_gate` is 54 lines after the split.
- Criterion tests round (2026-12-23): after a reset on a machine without limit switches Start says "Tool not measured" while a
  stop at a change is unmeasured and the position is unknown too (`restart_cause`, `both_due`); a `ControllerReset` before the
  first position clears the restart's head-in-place proof (`restored`), so "Position unknown" follows the measurement. Proposal:
  the "Stopped at a tool change" cause stays on Start when the position is known (tests of slice 1 and 3 assert it; amended
  criterion 17 reads broader, so the lead or product owner decides whether to widen it; the app handles both words).
- Unverified: a reset's Alarm on a real board without limit switches (the clear needs the status to show Alarm); the two server
  failures the UX review saw (`acceptance_3q0n_s6_tester s6_c05`, `acceptance_yccg_a1_tester c10`) are in crates this slice does not touch.

## Slice 5 tasks (the drag of the entry ring and the press counts; criteria 23, 24; adrs X18; ux-notes 6 "Drag", X44 to X47)
- [x] 48. `curvyo-editor-wasm`: `output.entry_ring` (own field, X18: Focus point no longer takes it), `set_entry_ring(x, y, hot)`,
  `clear_entry_ring`, drawn with `target_ring` (accent while `hot`), counted by `frame_head_shown`; the slice 1/2 shared use of
  `set_focus_ring` moves over (AC 23; X18) Rust
- [x] 49. `curvyo-render-core`: `target_ring_in(at, view, hot)` is the coloured variant for the hovered handle (ux-notes 6: `--editor-accent`)
  (AC 23; X45) Rust, test `the_hot_target_ring_has_the_accent_for_ink_and_the_same_shape`
- [x] 50. `curvyo-editor-wasm`: `place_job_points_json(work_xy)` over `job_point_place` (null for a point the page cannot
  place) and `entry_ring_screen_json` (the ring's CSS px, for the 16 px hit test) (AC 23; X18) Rust
- [x] 51. Frontend pure `lib/continueDrag.ts` and `lib/continueDragRoute.ts` (the canvas's events as plain objects): `HIT_RADIUS_PX`, `hitsRing`, `snapEntry` (nearest placed point, the latest of
  points within `SAME_XY_MM`), `dragEnabled` (mill, mapped, two or more placed points, on the machine's page, not waiting at
  a tool change), the drag state machine (down, move, up, cancel, escape; the grab offset keeps the ring from jumping)
  (AC 23; X44 to X46) Frontend
- [x] 52. Frontend wiring: `continueFlow` keeps the drag (start index, hot); `hooks/useContinueDrag.ts` places the points once per list
  change and binds the canvas path; `Canvas.tsx` only routes down, move, up, cancel (pointer capture), the `grab` and
  `grabbing` cursor; `ContinueBar` answers Escape with the drag first and says the entry once at the drop
  (AC 23; X46; ux-notes 12) Frontend
- [x] 53. Press counts: `tests/continue_presses_x0k2.test.ts` presses the bar's own step functions until Start's cause is
  null, per case of ux-notes 3 (laser and mill nothing changed, Home after a reset, moved workpiece, new tool A and C,
  Earlier) (AC 24; X18 "Criterion 24's layers") Frontend tests
- [x] 55. Review fixes (2026-12-23): no drag while a line is sent (`sending` in `isHandle`, Earlier and Later greyed); the snap takes the
  nearest point, then the lowest index within `SAME_XY_MM` of it; a list change ends a drag (the bind effect keys on the
  list); `set_entry_ring` returns whether what shows changed (a ring that has to leave says so); `place_job_points` beside
  `job_point_place` in `focus.rs`; the rings moved from `toolpath_look.rs` to `head_rings.rs`; Escape or a cancel says
  nothing (`entryToSay`); over the ring the editor gets no move (no second hover outline); a lost pointer capture is a
  cancel; the press counts use the connector's golden row, plus the laser without homing (AC 23, 24) Rust, Frontend
- [x] 54. Docs: `docs/design-system.md` target ring row names the entry ring as a handle (ux-notes 16, slice 5 row);
  `ux-notes.md` section 6 line "No keyboard form" stays: Earlier and Later are the path (AC 23) Docs

## Slice 5: decisions and what is open
- Tests: `frontend/tests/continue_drag_x0k2.test.ts` (hit radius, snap, handle rule, the drag states, the canvas route with
  fake pointer events, the wiring), `frontend/tests/continue_presses_x0k2.test.ts` (criterion 24, plus the drag as one press),
  `curvyo-editor-wasm` `session/cnc/slice8_tests.rs` (`x0k2_slice5_*`: own field, Focus point leaves it alone, placement,
  accent), `curvyo-render-core` `toolpath_look.rs` (the hot ring).
- (Proposal) The snap is measured from where the ring would stand (pointer plus the offset of the press from the ring's
  centre), so a press beside the centre does not make the ring jump.
- (Proposal) A drag is one press for the press count (press, move, release); the same entry takes as many Earlier presses
  as it is entries back (ux-notes 3 counts Earlier only).
- (Proposal) `snapEntry` and the hit test live in `lib/continueDrag.ts` (adrs X18 names `lib/continueFlow.ts`): that file
  imports React, the new one loads in the tests without a bundler. Hover accent costs one `set_entry_ring(x, y, hot)` per
  change of the hover state.
- (Proposal) A pointer cancel and Escape both restore through `continueDrag.cancel()`; a drag that is bound out (the bar
  closes, the ring stops being a handle) ends without touching the entry.
- Criterion 24's "tested on the virtual GRBL": the connector half is the existing virtual GRBL cases; the frontend half feeds
  `ListEntry` rows made by hand in the wire's shape, not JSON dumped from those cases (no fixture export exists in
  `curvyo-connector-io/tests/`; adding one is a new test harness, left for the lead).
- No connector, wire or format change; no new crate, dependency or trait.
- Criterion 24 after the review: the mill's rows are the golden `job_list_continue_points.json`; the other rows stay hand-made
  (dated X18 amendment names the GRBL case of each scenario; "nothing changed" has none).
- Known for the PR: (a) the snap always goes to the nearest point however far the pointer is; the last snap stays when the
  pointer is far away, which is how "a drop away from any point leaves the entry where the last snap put it" is read here
  (the tester asked the lead to decide); (b) the laser safety tick of criterion 24 ("+1") is a checkbox of the component, not
  a pure function, so no test counts it; (c) not done: `place_job_points`/`entry_ring_screen` still use bare `f64` pairs like
  `set_focus_ring` (may), the points are placed on a list or page change only, not on a change of Set origin or Start pick
  (may, X2's limit), the hover state is not re-read after a wheel zoom under a still pointer (may), `Bar` in `ContinueBar.tsx`
  is over 60 lines as before (may); (d) one drag against Space or a pan: a pan in progress takes no hover over the ring.
- Not seen in a browser: the real pointer path (capture, cursor, hover accent, focus staying put after a press on the canvas;
  `preventDefault` on the press does not by itself stop a canvas from taking the keyboard focus in every browser), the
  per-hover `sync()` cost, and the placement on a laser page (a laser entry is no handle, so only the CNC placement is
  exercised by the drag).
- The thread-word half of criterion 23 has no source: a foreign file has no map, so its entry is one point and the ring is no
  handle (`isHandle`), and the drag only ever picks an index of `entry_points`, which the connector never releases inside a
  tool change or probe span.
- Not run: `cargo doc` and the whole-workspace nextest (the rules of this dispatch name the affected crates only).

## Slice 6 tasks (two reference points set by hand, shift and turn, laser; criteria 27 to 34; adrs X12, X13, X15, X37 of the UX notes)
- [x] 56. `turn/map.rs`: `Turn {cos, sin}` (invariant checked on construction and on deserialize), `Rigid {turn, shift}` with
  `#[serde(default, skip_serializing_if = identity)]` on the turn (a slice 2 `list.json` and its goldens load and stay), `from_points`
  (MIN_SPREAD, MATCH, signed distance difference in the error), `degrees()`, the forward and inverse map; property test
  turn then inverse turn (seeded loop) (AC 30, 33; X12, X13) Rust
- [x] 57. `turn/line.rs` + `turn/text.rs`: the rewriter with the tracked text position and plane: a missing X or Y filled in,
  `G91` turned as a vector, arcs `I`/`J` turned, `R` copied, `G53` copied, `G20`; an identity turn takes today's byte-identical
  path. Goldens `tests/fixtures/turn/` per word kind (vector G1, arcs I/J, R, G53, G91, G20, MAX_LINE), refusal table
  (`G18`/`G19` arc, `G92`, `G10`/`G28`/`G30` with X or Y, a line over 79 characters, an axis unknown after `G53`/`G28`/`G30`)
  (AC 30, 31, 32; X12) Rust
- [x] 58. The travel check of the whole moved remainder (shift and turn), when the machine homes and `$130`/`$131` are
  known: "The turned job leaves the travel on X" (AC 32; X12; the deferred A6 item of slice 2) Rust
- [x] 59. `SetJobReference { job_id, index }`: message, codec, access (owner), golden; `Entry.references`/`Held.references`
  carried through promote, `entry_of`, interrupt, the crash write and the continue; refusals "The job has started" and "Too
  close to reference 1"; `job-reference` admin line and golden; `ListEntry.references` (machine XY, for the Jog rows; the markers
  derive work XY as `P - run_offset`) (AC 27, 33; X15) Rust
- [x] 60. Two-point continue: `workpiece()` takes two confirms, checks the head against the second, repeats the distance
  check with the spec's words, stores the map, logs both points then and now, the difference, the turn in degrees and the
  shift; one confirm keeps the one-point path (AC 29, 30, 33, 34; X13) Rust
- [x] 61. `run_restart`: the entry's travel and `StartAt.target` through the full map (`Moved` carries the map) (AC 30; X12) Rust
- [x] 62. Virtual GRBL: set both points, start, stop, move and turn the sim's head, continue, every streamed XY within 0.01 mm of
  the map, offsets unchanged; a travel refusal; a raster remainder turned (AC 30, 31, 32) Rust
- [x] 63. `curvyo-app` command `SetJobReference`; the two-point map and the head ring through the inverse are
  TypeScript (`pairMap`, `headRing.ts`), no new wasm function (see "Where the code differs") (AC 28, 29; X37) Rust
- [x] 64. Frontend: `lib/continueWorkpiece.ts` two points ("Head is on 1", then "Head is on 2", guard per index, clears,
  distance check, failed state with the connector's refusal words), `ContinueSteps.tsx`, the markers 1 and 2 with the next
  one in accent, the Jog tab's "Job references" rows (`UnknownType` hides them), the head ring through the inverse
  (AC 27, 28, 29, 32, 33, 34; ux-notes 6, 11, 18.1, X32 to X37, X39) Frontend
- [x] 65. Docs: `3q0n` ux-notes 7.1 and 7.4 "Job references" row group, `docs/design-system.md` (adrs X10) Docs

### Where the code differs (slice 6)
- **The two-point preview is TypeScript.** `pairMap` (distance check, turn, shift) and `headRing.ts` (the inverse for the
  head ring) mirror `Rigid::from_points` in `frontend/src/lib/`; no wasm function was added. The connector checks everything
  again at Start with the same words, so a disagreement can only show as a refusal. (Proposal; the notes named wasm.)
- **`ListEntry.references` is machine XY** (the Jog rows show it as stored); the markers derive work XY as `P - run_offset`. (Proposal)
- **A turn below 0.01 mm at the farther point is dropped** (`|a| * sqrt((1 - cos) / 2) <= 0.01`), then the map is a shift. (Proposal)
- **The travel check also covers a plain shift** and is skipped on a machine without homing; arcs given by `R` are checked at their
  end points only. (Proposal)
- **The refusal reads "Cannot turn line n: word"** for a turn and "Cannot shift line n: word" for a shift.
- **`SetJobReference` is refused unless the machine is Idle, Ready or Done** ("Machine is moving"); the held job in `Ready` or a
  waiting, never interrupted row takes it.
- **The angle word is read on the page** (closing round): the bar negates it on a laser whose origin corner is top left or
  bottom right (`pageMirrored`, X56); `admin.log` keeps the machine angle. (was: machine XY, a debt row, now deleted)

### Known for the PR (slice 6)
- The reference rows show on a laser page and, since slice 8, on a mill page.
- The head ring through the inverse covers the Jog tab and the Frame row's Continue ring; the Frame ring while a frame runs
  keeps `headPlace`: Frame traces the page's own unshifted box (X54), so this is display only and no line is sent.
- Bare `[f64; 2]` remains in `entry_plan` and `workpiece` (units newtype debt of slice 2); `Rigid` and `Turn` use `Millimetres`.
- Slice 8 is built (section "Slice 8 tasks").

### Review round (slice 6, 2026-12-23)
- Applied: the owner check of `SetJobReference` in the machine (C27); the confirmed turn stays on the entry a stop before the
  line returns (C33); a `G18`/`G19` arc line without X, Y, I, J is refused; `G55` to `G59` in the remainder or at the entry are
  refused; after `G38.x` the probed axes are unknown (turn and reach); the travel check gates on `homed`; `expect` with an
  invariant in `from_points`; a stored turn or reference that does not parse drops that job (`job-dropped`); `design_point`,
  `inverse_point`, `TextMap::shifted`, `TextMap::inverse` are `cfg(test)`; adrs notes and technical debt written; UX: "Reference
  1 set" is announced, focus returns to Head is on 1 after a turn refusal, Set greys with the Take head position causes, the
  failure line sits outside the row group, busy is `aria-busy` instead of the word "Setting", design-system rows updated.
- Not applied then, decided in the closing round: the turn direction word through the origin corner (done, task 98); the Frame
  ring while a frame runs (display only, stays: X54); one point on an entry with a stored turn (now refused, task 95); bare
  `f64` in the turn signatures (debt); the exports of `lib.rs` stay, the integration tests of the crate use them; the visible texts of UX should 7 need the lead's confirmation; function and file sizes
  (`turn_line`, `pieces`, `reach`, `set_job_reference`, `admin_log.rs`, `machine/list.rs`, `connector.rs`) are for the PR text:
  each does one job in one pass, a split would scatter the state they carry; the may items.
- The tester's two c33 tests pass as written once the stopped entry keeps the turn; the architect's remark that the fixture
  lacks `EntryReached` is true, and the product fix covers the stop while entering as well.


## Slice 7 tasks (the laser job makes its reference marks; criteria 35 to 38; adrs X14 laser half, "slice 7: SubmitJobMap for a laser job"; ux-notes 18.2 to 18.4)
- [x] 66. document-core: feature `laser.reference_marks` v1, level Optional, `used` when a laser page holds the register; labels
  `reference_marks_on/off`, `move_reference_mark` (document-level rows); golden `laser_reference_marks_v1.curvyo` and the test that
  an older reading opens, saves and burns without marks (AC 37) Rust
- [x] 67. laser-core `output_settings.rs`: the register read as off, on, or moved (`at`, page µm); a damaged value reads off and counts
  one (AC 35) Rust
- [x] 68. laser-core `job_reference_marks.rs`: default positions (5 mm on each axis beyond the burn box, lower-left and upper-right in
  page coordinates, clamped inside the bed at the placed position), least-energy block, the eight moves; `MoveKind::Mark` audited in
  frame, timeline, segments, gate, toolpath; Head position makes none (AC 36, 38) Rust
- [x] 69. laser-core writer: the line span of the marks and the centres in work mm beside the bytes; goldens with marks (M4 and M3) and
  without (no existing golden moves) (AC 35, 36) Rust
- [x] 70. connector-core `JobMap.references`/`marks` (optional, `submit_job_map.json` unchanged), `fits(lines, mode)`, `submit_map`
  takes Laser, golden `submit_job_map_laser.json` (AC 38) Rust
- [x] 71. connector-core: the entry's reference points from the marks (hand points win; the marks count when the proposed line lies after
  `marks.last`), used by `ListEntry.references` and the two-point confirm (AC 38) Rust
- [x] 72. connector-io: virtual GRBL bench, stop after the marks, turned head, two confirms, continue; and a stop inside the marks that
  takes the one-point path (AC 38) Rust
- [x] 73. editor-wasm: the register commands (on, off, move), default on in `add_output_page_with` and the lbrn2 import (same step),
  `output/input.rs` passes marks, the laser `JobMap` in `SendJob`, the page's reason line (AC 35, 36, 38) Rust
- [x] 74. Frontend: the Reference marks switch after the Start pick, the reason line, wasm calls (AC 35, 38) Frontend
- [x] 75. Docs: design-system row (done); the `0029` ux-notes 6.3 row and a format-features table do not exist yet, so none was written (AC 35, 37) Docs

### Known for the PR / decisions (slice 7)
- **(Proposal)** The register stores `at_um` (page µm), not page mm as the ADR wrote, as `user_origin_um` does.
- **(Proposal)** A pair closer than 10 mm after clamping makes no marks; `first_burn` of a job with marks points at mark 1's first arm.
- **(Proposal)** The Frame box and the time include the marks; the time goes to the block that burns them.
- Open: nothing of the canvas or the press count (built in the review round below).
- View contract fixtures (`output_view`, `fixtures_view`, `fixture_jobs_view`, `pictures_view`, `before_after_view`) were re-blessed: new `referenceMarks` key, and the extra default-on step shifts the generated ids.
- `*_tester` files got one mechanical field (`reference_marks: Default::default()`) so they compile; no assertion was touched.

### Review round (slice 7, 2026-12-23)
- [x] 76. Canvas: `reference_marks_canvas_json`, `reference_mark_at` (Select tool, within 8 px, `classify_press` empty: objects win),
  `drop_reference_mark` (wasm); `ReferenceMarks.tsx` draws two crosses at least 12 px across in red for a Cut and ink else, with
  "1" and "2", accent while hot or held; `lib/referenceMarkDrag.ts` (control and route), `Canvas.tsx` (press, move, up, Escape,
  `move` cursor); one `move_reference_mark` step per drop (AC 36; X41, X42) Rust, Frontend
- [x] 77. Press count of 5 for a moved workpiece with two points (`continue_presses_x0k2.test.ts`) (AC 38)
- [x] 78. `MIN_APART_UM` 10_010 (the connector's float check had no tolerance, 43 of 101,190 exact-10 mm pairs read below 10);
  `fits(_, None)` is false and a held plain-G-code job counts as Laser through `effective_mode` (the stored path already did)
- [x] 79. `PairLog.source` (`PointSource`: marks or hand), written in the `continue-job` line (X15)
- [x] 80. The reason line "No marks: no room beside the work" (Frage spka A, default), only for a job that burns something; the switch's
  `aria-describedby` is the reason line; module docs without "and"; the `entry_references` doc; adrs note of 2026-12-23; ux-notes
  `ToggleButton`; design-system row

- Not applied: May 10 (`MarkSpan.centres` bare `f64` mm: debt with the slice 2 units newtype debt); May 13 first half (renaming
  `reference_marks.rs` and `ReferenceMarksView` to `job_reference*`: churn over several crates for a name); May 14 `job_moves.rs`
  at 500 lines (not touched here) and the lbrn2 undo step (not verified here, left for the tester).
- Applied beyond the findings: none.

### Known for the PR (slice 7, final)
- **(Proposal)** 10_010 µm least distance between marks; `at_um` in page µm; a pair that cannot keep it makes no marks; the
  Frame box and time include the marks; the canvas draws the marks at their unshifted page place (as the Toolpath view does)
  even when the Start shifts the job; during a drag the preview is the clamped drop place.
- **Frage spka** (X0K2-MARKS-TIGHT, for the customer): the reason line when the two marks cannot be 10 mm apart on the bed.
  A "No marks: no room beside the work" (built, recommended, default), B a laser-only text, C no line.
- On a motorised Z machine the crosses burn before any block's Z offset (safe: the preamble's Z).
- Accepted behaviour changed: none; a `continue-job` log line of two points reads `references marks` or `references hand`
  (was `references hand` always).
- Not seen in a browser: the real pointer path of the mark drag (capture, `move` cursor, hover accent, Escape during a drag), as
  slice 5.


## Slice 8 tasks (the mill makes or takes its reference points; criteria 39 to 41; adrs X14 mill half, X15, X16; ux-notes 11, 18.1 to 18.4, X38, X50, X51)
Affected crates: `curvyo-cnc-core` (`job_reference_marks.rs` new, `job_moves.rs`, `gcode/`), `curvyo-document-core` (feature
`cnc.reference_marks`), `curvyo-editor-wasm` (`session/cnc/`: register, default on, the marked job, the map, the row, the canvas),
`curvyo-connector-core` (`machine/workpiece.rs`, `machine/restart.rs`), `curvyo-connector-io` (virtual GRBL), `curvyo-ui-core`
(labels), `frontend`, `docs`.
- [x] 81. cnc-core `job_reference_marks.rs`: the register read (off, on, moved `at_um`), `mark_shape(ToolKind)` (pointed, flat, ball
  none), the default places from the toolpath bounds, the stock inset by the radius, the keep-outs and 14 mm apart, the reason in
  the X50 order (ball nose, no stock, no room), the moved pair clamped and 10.01 mm apart (AC 39) Rust
- [x] 82. cnc-core: `MoveKind::Mark` (the spot's plunge), `CncJob.marks` (move span and centres), `with_marks` puts the two spots
  after the first rapid; consumers audited by kind (`pass_starts`, canned drills, `frame`, height map, `tool_runs`, `refed`)
  (AC 39) Rust
- [x] 83. cnc-core writer: the spot as `G1 Z-0.3` at the plunge feed between two rapids, after the spindle start and before the first
  cut on every path (plain, setup, changer); `move_lines` gives the span; goldens with and without marks, plus a sensor case
  (AC 39) Rust
- [x] 84. document-core: feature `cnc.reference_marks` v1, level Optional, key `x.curvyo.cnc.reference_marks`; golden
  `cnc_reference_marks_v1.curvyo` and the older reading (AC 39) Rust
- [x] 85. editor-wasm: default on in `add_cnc_page`, the register commands (on, off, move), the marked job in `cnc_job` (stock,
  keep-outs, bounds), the time and Frame include the marks, `JobMap.references`/`marks` in the sent map, only `can_send`
  dialects (AC 39) Rust
- [x] 86. editor-wasm: the CNC Output row and reason line, the marks on the canvas (disc of the spot's width) and the drag (AC 39)
  Rust
- [x] 87. connector-core: `decorate` gives a mill its `references` and `run_offset`; `workpiece` takes two confirms on a mill
  (pair map, Z change absorbed, X and Y absorbed by the map); a mill without a pair keeps slice 2 (AC 40) Rust
- [x] 88. connector-core and -io: a turned mill remainder with a planned change after the entry keeps its `G53` lines, turns the
  plate and the return, never touches Z; golden on the virtual GRBL (AC 41) Rust
- [x] 89. Frontend: the mill's Workpiece done form with Workpiece moved opens the two-point step, a Z write clears nothing, an X
  or Y write clears both, the Job references rows on a mill, the Reference marks row on a CNC page, the press count of 5 (AC 39,
  40) Frontend
- [x] 90. Docs: adrs note of 2026-12-23, design-system row (AC 39, 40) Docs
- [x] 91. Review round, connector: a mill stop after a turned continue applies the stored turn again (also with Workpiece is set
  up); a mill pair's Z change is taken only with both confirms and never on a sensor job; the running job's `run_offset` for a
  turned mill (AC 40, 41) Rust
- [x] 92. Review round, cnc-core: `cutting_bounds` holds the bulge of fitted arcs; the default gap grows by the job's widest tool
  radius; Raise over fixtures lifts the spots' rapids of a drill-first job in a canned dialect; `with_marks` and `Site.page`
  take `Length`; the module's public surface is the crate's (AC 39) Rust
- [x] 93. Review round, frontend: a mill pair's step that opens by itself offers Workpiece is set up and Workpiece moved; the done
  form names the Z change; the spot is a filled disc; Reference marks sits before Raise over on a CNC page (AC 39, 40) Frontend
- [x] 94. Review round, editor-wasm: a spot is grabbed within 8 px of its disc (AC 39) Rust

Known for the PR / decisions (Proposal), slice 8:
- The spots are `MoveKind::Mark` moves inside a `JobMarks` span (not a pure span), spliced after the cut cache by `with_marks`; a
  `MarkedRun` cache keeps the re-timed run so a status poll does not re-plan.
- The spot is a 0.3 mm plunge at the first operation's plunge feed; a V-bit or drill makes a pointed, a flat end mill a flat
  spot, a ball nose none. The default places are the cutting box corners moved out by radius + 2 mm, kept inside the stock inset by
  the radius, at least 14 mm apart and radius + 2 mm from every keep-out; a moved pair is page um `at_um`, 10.01 mm apart.
- Default on for a new CNC page with a send dialect only; saved pages stay off. The `curvyo-document-core`
  `acceptance_x0k2_slice7_tester::c35_*` test (a tester's, not touched) fails: `add_output_page` does not set the register, the
  session does. A mill with two points ignores Z in the confirm; a mill with one point or none keeps slice 2.
- `grbl_sim` got `override_reports` so a stopped spindle reads as off in the virtual GRBL (the guide holds until it does).
- Not seen: the pointer path of the mill spot drag in a real browser.

Known for the PR, slice 8 after test and review:
- Unverified: the pointer path of the mill spot drag in a browser; a mill pair on a sensor job with a Z change (the rule is in
  `workpiece.rs` and `continueWorkpiece.ts`, tested in the frontend only); the sensor pair's Z refusal on the connector side (frontend rule only).
- Accepted behaviour changed (Proposal): a mill pair's Z-only change now asks "Work offset changed" with Workpiece is set up and
  Workpiece moved until Workpiece moved is pressed (then Z is set again at the machine and clears nothing); before it was
  ignored in the app and refused by the connector. A mill's second stop applies the stored turn again with no confirm.
- Proposal: the default gap is the widest tool radius of the job plus 2 mm (first tool's radius when it is the widest).
- `job_reference_marks.rs` (about 340 lines) reads the register, places the spots, drags them and builds the moves; one
  responsibility "the reference spots of a mill job", kept in one module under the 500-line limit, split when it grows.
- The slice 7 tester test `c35_a_new_laser_page_lists_the_feature_as_optional_and_used` now writes the register itself (a line
  before the pack); the lead confirms criterion 35 is not weakened. The slice 7 golden `laser_reference_marks_v1.curvyo` is as on
  main.


## Closing round (implementer, 2026-12-24: architect, UX engineer and product owner of the whole branch)
Tests first where behaviour changed; no tester assertion weakened. Changed on the decision of the round: the tester's
`x0k2 s6 c30: a turn that moves the farther point by 0.01 mm or less is dropped` (frontend) now says the preview shows the angle as
measured and the connector decides (architect should); it asserted `degrees === 0` before.
- [x] 95. Architect must 1, item (h): `workpiece()` refuses a one-point or a set-up confirm on an entry that holds a turn (an
  angle, not a plain shift) with "The job is turned: confirm both reference points"; in place applies the stored turn, two
  confirms replace it. Before, `Rigid::shift_of` dropped the angle and every line but the confirmed point lay off by it. The mill
  test `workpiece_is_set_up_shifts_by_the_new_zero_and_drops_the_stored_turn` became a refusal test. Rust
- [x] 96. Architect must 2: `SetJobReference` is refused with "Not homed" on a machine that homes and is not homed; on a machine
  that cannot home (`$22=0`) `Machine::broke` (the one helper behind every `breaks` increment), `restore` and the moment the
  controller says it cannot home drop the hand points of jobs that have not started (waiting list and the held job in Ready). Rust
- [x] 97. Architect must 3, 4, 5: the shift path refuses `G55` to `G59`, `G90.1` and a `$J=` line with X or Y like the turn path
  (`refused_word`, `jog_refused`); a turned `G91` passage carries its rounding (`Start.carry`; 2000 steps end within 0.001 mm);
  one mode tracker `Start::apply`, `forget_machine_move`, `forget_probed` for `turn_line`, `shift_line` and `reach` (the reach
  forgets its position after `G28`/`G30` without axes like the writer). `Frame` is gone, `Start` is the one state. Rust
- [x] 98. Architect must 7, UX must 1, item (b): the turn word is read as seen on the page. `pageMirrored(origin, cnc)`; the Bar reads
  the Jog view's origin (`jogView` prop); `WorkpieceState.mirrored` negates `degrees` of the step; the shift, `admin.log` and the
  stored map stay in machine XY. Tests: top left +0.42 reads clockwise, bottom left counter-clockwise. Technical-debt row deleted. Frontend
- [x] 99. Architect should: a small turn is dropped only when it moves every corner of the remainder's reach by 0.01 mm or less
  (`Rigid::from_points_reaching`, the radius of the remainder's box from the pair's midpoint); `pairMap` shows the angle as measured. Rust, Frontend
- [x] 100. Architect should: `with_marks` adds the spots after the first rapid at or above safe height and returns the job unchanged
  when it has none (the session then shows no marks); `stored.rs` also drops a current job whose turn does not parse; the lbrn2
  import's marks-on default has a session test; `the_controller_table_never_falls_back` walks `OutputFormat::ALL`. Rust
- [x] 101. Sizes: `Bar` 425 lines to about 230 (`EntryGroup`, `StartGroup`, `useContinueFocus`, `useContinueSpeech`,
  `useContinueEscape`, `useStartGuard`, `pressHeadOn`); `turn_line` and `reach` shrank through the one tracker; the lookup of
  `set_job_reference` is `unstarted`; `machine_db/parse.rs` split. Kept with one line for the PR: `pieces` (68 lines, one tokenizer
  pass), `JobList.tsx` (532, +6 lines). Debt rows: `machine/list.rs` (544), `admin_log.rs` (537), `connector.rs` (1152).
- [x] 102. UX must 2 and 3, should 4 to 11: Earlier and Later stay greyed with "Stopped at a tool change" while the entry waits
  (the line stays hidden); the Machine group keeps its last form while the status cannot be read (no "Testing", no "Connection
  lost" there); Home is greyed with its cause and guarded 400 ms, New tool and Workpiece moved are guarded; Measure has
  `ArrowDownToLine` (bar, row, footer); "Turned 0.42° counter-clockwise" when the midpoint did not move; "No position from the
  machine" in `useToolMeasure`; focus to the Tool group's button after a tool refusal; a Machine step that first appears after the
  opening is said once; "1 machine"; `jobReferences` uses `cutMiddle` (U+2026) and `mmShown`. Frontend
- [x] 103. Item (j): `ContinueBar.tsx`, `useContinueSend.ts` and the new files are formatted with prettier at print width 160
  (the repo has no prettier config and main's style fits 160 best: the one-line `DIVIDER` and imports stay as on main). Frontend
- [x] 104. Product owner gaps: a test that only dialects that send carry the mill's spots (`a_dialect_that_cannot_send_makes_no_spots_and_shows_no_row`);
  the connector tests of tasks 95 and 96.
- [x] 105. Docs: cac8 plan lines about the tag, this file's slice 6 lines, the technical-debt row of the turn word (deleted).

Decided with no code (architect, UX engineer, product owner):
- (a) criterion 18 as amended: a mill job always shows the Tool step ("Same tool" asks nothing); no wire field.
- (c) the Frame ring keeps `headPlace` while a frame runs (X54): display only, no line sent; the technical-debt row stays with its date.
- (d) a drop always snaps to the nearest point; only Escape or a cancel restore. (e) Start's cause "Tool not measured" stays as the tester asserts.
- (f) cac8 criterion 31 bars vendor device files, not `.lbrn2` project files; the check already does that.
- (g) criterion 35 is not weakened: `marks_on(&d, m)` writes the register that the session writes at `add_page_of_kind`; the default itself
  is tested in `reference_marks_tests` (`c35_a_new_laser_page_has_the_marks_on_and_the_job_makes_them`) and now in the lbrn2 import test.
- (l) the three texts are in ux-notes (sections 3, 7, 9, 11, 16, X57). (m) a Stop then a jog on `$22=0` asks one confirm; after a reset
  at a tool change the Tool step shows first and "Position unknown" after it; no `ListEntry` flag.

### Known for the PR (x0k2, final)
- **Unverified:** the pointer path of the drag of the entry and of the marks in a browser; a mill pair on a sensor job with a Z change
  (rule tested in the frontend only; the connector has `z_again` for the non-sensor path); the closing round's front-end changes
  (greyed Earlier and Later, the mirrored word, the Machine group without "Testing") were seen in no browser; `workpieceStep` takes
  the two-point branch whenever `pairWork` holds, so an entry that holds a turn but lost its `run_offset` or reference falls back to the
  one-point button, which the connector refuses with "The job is turned: confirm both reference points" (safe, not pretty).
- **Proposals:** 10_010 um between marks; `at_um` in page um; marks in the Frame box and the time; the default gap of the widest
  tool radius plus 2 mm; a Z-only change of a mill pair asks until Workpiece moved is pressed; a shift also checks the travel;
  the page's angle word negates on top left and bottom right laser origins; the hand points of a machine that cannot home are dropped
  at every break; the spots wait for the first rapid at safe height.
- **Accepted behaviour changed:** a mill job always shows "Same tool"; a shifted continue can be refused for the travel; after a Stop
  and a jog on a machine without limit switches one workpiece confirm is asked; a drag always snaps to the nearest point; a mill pair's
  Z-only change asks "Work offset changed"; on an entry that holds a turn a one-point or set-up confirm is refused (it used to drop
  the angle and send lines in the wrong place); a hand point needs "Not homed" to pass on a machine that homes. `format_version` unchanged.
- **Sizes (CLAUDE.md section 5):** kept with a line each: `pieces` (68 lines, one tokenizer pass), `JobList.tsx` (532, grew by 6 lines),
  `Bar` (about 230 lines, hooks and five group components). Debt rows with a refactorer chore planned: `machine/list.rs` (544),
  `admin_log.rs` (537), `curvyo-app/src/connector.rs` (1152).
- **Not run:** the Windows and macOS nightly runs, the browser.
