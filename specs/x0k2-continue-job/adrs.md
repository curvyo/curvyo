# x0k2 Continue job: architecture notes

Architect, 2026-12-17, on main (`b74ed8192`) plus PR 719 (`origin/fix/mill-restart-retract`, `3943340a4`, assumed
merged first). The spec is [specification.md](specification.md). Every decision here is **(Proposal)** unless it says
otherwise.

**No new numbered ADR, no new crate, no new dependency, no trait, no project-file change.** `format_version` is
untouched: nothing new is stored in the project. Every wire change is a minor addition under
[e7py](../../docs/adr/e7py-open-connector-protocol.md) decision 2 (an optional field or a new message); nothing is
renamed or removed on the wire. The connector's `list.json` gains optional fields under `STORED_FORMAT` 1.

Builds on or touches:
- `0118` adrs R1 to R10 (run from line: `restart_line`, `modal::before`, entry lines, the return before the line).
- `0132` adrs L1 to L8 (job list, stored interruption, roles, `admin.log`).
- [bnmk](../../docs/adr/bnmk-tool-change-guide-state-at-the-connector.md) (the change plan beside the job) and
  [5r7c](../../docs/adr/5r7c-tool-change-description-sequence-and-tool-length.md) (the change written from a description).
- [658s](../../docs/adr/658s-workpiece-probing-cycles.md) (`Probe` as one leg, the app drives the sequence).
- `bkdk` [adrs.md](../bkdk-canonical-machine-interface/adrs.md) C2 revisions: restart candidates and released restart
  points; restart stays on the dialect text (K4 hit); object ids travel beside the text, never in it.

## What the code says (the spec's "Not verified" list, settled)

| Spec assumption | Finding | Where |
|---|---|---|
| PR 719 merges first; its sequence is right on a real mill | Read: `mill_entry` writes `M5 M9`, modes, `G53 G0 Z<safe>`, XY travel, coolant, `S M3/M4`, `G4 P`, `G1 Z` at feed, state. Real mill: **unknown** (its commit says "not yet tried on a machine") | `curvyo-connector-core/src/restart.rs` on the PR branch |
| A mill job's text names pass and operation starts | **False.** The text has only the header comments (job, tools, work zero) and change comments. The writer knows both: `Move.operation`, `Move.pass` (0 for rapids, `k` repeats per item) and `move_lines` (move to line) from all three write paths | `curvyo-cnc-core/src/job_moves.rs`, `src/gcode/mod.rs`, `src/drill.rs`, `src/job_passes.rs` |
| Restart can rebuild the state after a tool change | **False today.** `modal::before` refuses `G53`, `G38.2`, `G10`, `G43.1`, `G49`, `M6`, `T` and canned `G81`/`G83`/`G98`. The planned change writes `G53 G0`, `G91 G38.2`, `G10 L20 P0 Z`; the manual change with a probe writes `G38.2` and `G10`; grblHAL writes `T M6` and canned drills. So every mill entry after the first probed or planned change, or after a grblHAL drill, is refused with "Cannot rebuild the state before line n" | `curvyo-connector-core/src/modal.rs`, `curvyo-cnc-core/src/gcode/setup_change.rs`, `manual_change.rs`, fixture `cnc_grbl_tool_change_probe.nc` lines 41 to 47 |
| `Set work zero here` is built | **True**: `SetZero`, `SetPoint` (`G10 L20 P<n>`), the row in the Jog tab | `curvyo-connector-core/src/message.rs`, `src/points/line.rs`, `frontend/src/components/machinePane/PointRow.tsx` |
| A laser re-zero does not collide with the user origin | **False in general.** The user origin is baked into the laser text by placement; `G54` stays whatever it was (usually 0). "Set work zero here at the same point" only works when `G54`'s zero is a point on the workpiece. See Frage 7jw6 | `curvyo-laser-core/src/job_build.rs` (`placement`) |
| `ProbeZ` and a hold-less measurement exist | `ProbeZ` does **not** exist. `Probe` (one leg, `Idle` only, owner, homed when `$22=1`) and `Probed { contact }` do. The guide measures only at a hold of a running job, and keeps the sensor reference `z_ref` in memory | `src/machine/probe.rs`, `src/change_guide/machine/steps.rs` |
| The controller keeps its position after a connector crash | GRBL keeps it unless the board resets. `curvyo-connector-io` sets no DTR, so a board that resets on port open loses it; the reset is then seen (`Event::ControllerReset`, counted in `breaks`). Which boards reset: **unknown** | `src/machine/controls.rs`; no DTR code in `curvyo-connector-io/src` |
| The stored interruption carries line, position, offset | **True**: `Entry.interrupted_at`, `StopPoint { machine_position, work_offset, run_from, exact }` | `src/job_list/mod.rs`, `src/machine/interrupt.rs`, `src/machine/store.rs` |
| The change plan survives a crash | **False.** `change_plans` lives only in `Machine`; `list.json` has no plan, and `retract_z` then falls back to the top of travel. No safety gap on main: every planned change writes `G53` before its span and scenario C writes `G49` in the preamble, so `modal::before` already refuses every line the plan would refuse. X3 removes that incidental guard, so X3 and X5 go in one commit | `src/machine/change.rs`, `src/job_list/stored.rs`, `curvyo-cnc-core/src/gcode/mod.rs` `write_start` |
| `admin.log` records confirmations | Home and Frame confirmations and guide rows yes; a restart logs job, name, line and owner only | `curvyo-connector-io/src/hub/journal.rs` |
| The change plan is one per machine and applies to a part-run job | It is **per job**, built by the app from the machine's description when it writes the file, sent by `SubmitChangePlan`, and reused by the restart today (`begin_guide`) | `curvyo-editor-wasm/src/session/cnc/tool_change.rs`, `src/machine/restart.rs` |
| Threads are barred points | Curvyo writes no thread (no `G33`, `G76`, no thread operation in `curvyo-cnc-core`); a foreign thread word is refused by `modal` | `curvyo-cnc-core/src`, `src/modal.rs` |
| Spec code conflict found on the way | `3q0n` S7-C6 says a restart into a scenario C job "snaps back to the first line of the change"; the code refuses the whole job ("start the job over") | `src/change_guide/plan.rs` `restart_refusal` |

## X1. Entry points come from a job map sent beside the text

**Options.**
- **A. A job map beside the text (chosen).** The app sends, per mill job, the operations with name, tool and the line
  of each pass start.
- B. Marker comments in the output (`(Pass 3: Pocket 2)`). Lost: changes the bytes of every dialect and all 97 goldens
  in `curvyo-cnc-core/tests/fixtures/`, puts noise into every SD-card file, and bkdk C2 decided that object ids travel
  beside the text, never in it.
- C. Derivation from the text (a feed move after a rapid). Lost: it finds lifts, not passes (adaptive clearing lifts
  hundreds of times per pass), it cannot see operation boundaries or names, and criterion 2's name is then a guess.

**Decision.**
- A pure function in `curvyo-cnc-core` (`gcode` module) returns the pass starts of a written job from `job.moves` and
  the `move_lines` the write already returns: a pass starts at the first non-rapid move whose `(operation, pass)`
  differs from the previous non-rapid move's. Its line is that move's line, so `modal::before` at it gives the pass's
  XY at the safe height (the rapids before it are skipped by the entry).
- `curvyo-editor-wasm` adds the operation names and tool numbers and builds `JobMap` (a `curvyo-connector-core` type,
  as `ChangePlan` is): `operations: [{ name, tool, passes: [line] }]` and the work safe height.
- New message `SubmitJobMap { job_id, map }`, sent like `SubmitChangePlan` (after `JobAccepted`, before `Start`, for a
  held or waiting job), only for spindle jobs. An older connector answers `UnknownType`; the app then continues
  without Earlier. `fits(text)` checks every line lies in the job, else `Malformed`. An optional field on `SubmitJob`
  (bkdk's "in the job message", atomic with the entry) lost: the map can be large while `SubmitJob` is a small
  announcement before the chunks, and the change plan already takes this path; a map that never arrives costs only
  Earlier, never safety.

**Consequences.**
- No golden changes; one new golden for the message and one table test per operation kind for the pass starts.
- bkdk keeps it: the map's operation list is bkdk's `ops` list with lines for blocks (translation is the identity for
  GRBL, bkdk C5); only the pass lines would later come from the translator's candidates.
- A foreign file has no map: one entry point, today's line (criterion 10).

## X2. The connector releases entry points; the app only steps through them

**Decision.** For each interrupted entry the connector computes, once (`Plan::of`, as today), an ordered list of
released points, bkdk's "candidate becomes a point when the connector releases it":
- **Ceiling:** today's `restart_line` (acknowledged line less the planner blocks, never before `run_from`).
- **Laser, and a mill job without a map:** the list is the ceiling alone (criteria 6, 10).
- **Mill with a map:** candidates are the map's pass starts at or below the ceiling. A candidate is released when
  the scoped rebuild of X3 gives X, Y **and** Z, it lies outside every change span of the stored change plan, and its
  operation's tool is the tool in the spindle (Earlier never crosses a tool change).
- **The tool in the spindle** is read at the **acknowledged** line, not at the ceiling: a change may lie between the
  two and may already have run. If any change (a planned span, or a dialect change, i.e. an `M0` or `M6` the map's tool
  numbers place between two operations of different tools) lies between the ceiling and the acknowledged line, slice
  1 releases nothing and `restart_cause` says "Stopped at a tool change" (slice 3 lifts this, X7).
- **Order (criterion 4):** every released pass start of the operation that holds the ceiling, newest first, then only
  the first released point of each earlier operation of the same tool.
- **Proposed:** the first of the list. **Floor:** the job's first released point of that tool run, not `run_from`
  (cutting again is harmless on a mill; a second interruption must not lock the operator out of the passes before it).
- **No released point** (a stop inside a change, a rebuild refusal): `restart_cause` names it, as today.
- `ListEntry` keeps `restart_line` (now: the proposed entry) and `restart_cause`, and gains optional
  `entry_points: [{ line, at: [x, y], operation?, pass?, passes? }]` for interrupted entries (`at` is the work XY of
  the start, for the canvas marker). Earlier and Later are an index into it, app state only.

**Rejected:** a separate `GetEntryPoints` request and answer (one more message pair for data that is static per
interruption); the app computing the points (another client or `curvyoctl` would not see the same list, and the
connector must check the press anyway).

## X3. A scoped rebuild accepts the words of Curvyo's own change and probe lines, at map points only

**Decision.** A second entry of `modal` (a flag of `before`, or a sibling function) accepts `G53` (one-shot: the axes
it names become unknown), `G38.2` (the probed axis becomes unknown), `G10 L2` and `L20`, `G43.1`, `G49`, `M6` and
`T<n>` (no change to what the entry rebuilds: offsets and tool length live in the controller and are read live). It
is used **only** to release a map pass start (X2): such a point is never inside a change or a probe, it follows the
rapids that restate X, Y and Z (`return_to_cut` after a planned change, the run's first rapid after a manual one),
the tool rule bars the runs before a change, and a stored sensor plan still refuses the job (`restart_refusal`). The
ceiling-only path (laser, any job without a map, foreign files, whose text may carry `M0`, `G38.2` and `G10` without
a plan) keeps today's strict `before`, so no entry there can land between `G91 G38.2` and `G10 L20 P0 Z`, or after a
`G43.1` a Stop's reset cleared. A mill point needs Z known. Canned cycles (`G81`, `G83`, `G98`) stay refused in both: a grblHAL job
has no point after its first canned Drill, recorded as a row in `docs/technical-debt.md`.

**Reason.** Without it criterion 5 cannot be met for any probed or planned change (see the table). Loosening `modal`
for every caller was rejected: today the refusal of these words is what keeps a restart out of a change and out of a
sensor job, also after a crash. bkdk's canonical interpreter replaces `modal` later; this extension is small and goes
with it.

**Consequences.** X3 and X5's stored change plan land in one commit, never apart. Laser restarts stay byte for byte
(criterion 6 golden).

## X4. Messages: `ContinueJob` with its confirmations; `RestartFromLine` stays as an alias

**Decision.**
- New `ContinueJob { job_id, line, workpiece?: [x, y, z], tool?: same | measured }`, owner only. `line` must be a
  released point now; `workpiece` is the offset the owner confirmed (slice 2), `tool` the Tool step's answer
  (slice 3). The connector checks each against the live state at the press and refuses with the cause in words
  (`WrongState`), so criterion 15 needs no connector flow state: a confirmed offset that is no longer the controller's
  is refused, and the app shows the Workpiece step again.
- `RestartFromLine { job_id, line }` stays on the wire (e7py: removing it is a new major) and is handled as
  `ContinueJob` with `line` equal to the proposed point and no confirmations; that is its meaning today. No app
  sends it any more.
- `ListLog::Restarted` gains `kind` (proposed, or earlier by n steps) and the confirmations; `AdminEvent` writes one
  `continue-job` line with owner, job, entry line, kind and each confirmation with old and new values (criteria 9,
  12). A confirmation is logged with the press of Start, not on its own: nothing is confirmed on the machine before
  Start.

**The flow is app state.** The steps are derived from `Status` (homed, offsets, state) and the list entry; Home,
`SetZero`, `SetPoint` and `Probe` are the existing messages. The connector stays the only gate.

## X5. What is stored for an interruption

**Decision.** `Entry` in `list.json` gains optional `map: JobMap` (X1) and `change_plan: ChangePlan` (today's plan,
moved from memory into the entry when the job is listed or interrupted). `StopPoint` is unchanged in slices 1, 2 and
4. Slice 3 adds `StopPoint.length: { reference_z, offset }` for a sensor job (the guide's `z_ref` and the last
`G43.1` value).

**Reason.** The customer's first cause is "the connector crashes". Without the map the crash loses Earlier; without
the plan, X3's scoped rebuild would release points inside a change after a crash (on main the strict `modal` guards
this by accident), and `retract_z` would fall back to the top of travel.

## X6. Slice 2: a changed workpiece is a step, not a refusal

**Decision.** `restart::position` returns the missing proof instead of a final cause: offset changed (old, new), or
position unproven. The Workpiece step shows when the offset differs, or when the position is unproven (not homed and
not "unbroken at the stop position"). Homed with the same offset proves it; nothing is asked (criterion 13 as
corrected below). `ContinueJob.workpiece` equal to the live offset clears both. A changed Z alone is also cleared by
`tool: measured` (slice 3), because a plate or Zero Z measurement writes the work Z.

## X7. Slice 3: the tool length outside a hold, with what exists

**Decision.**
- Scenario A: `SetZero` Z, then "Z is set". Scenarios B and D: the app moves over the plate (jog), one `Probe` leg
  down, then `SetPoint` on the active system with Z = the plate thickness (the bytes the change writes:
  `G10 L20 P<n> Z<t>`). No new connector message.
- Scenario C: the connector re-measures against `StopPoint.length.reference_z` and sends `G43.1` as the guide does
  (one owner message `MeasureToolLength` after a `Probe` leg, or the guide's steps reused outside a hold: the
  implementer picks the smaller one in `plan.md`). A GRBL soft reset (every Stop) is believed to clear `G43.1`, so a
  sensor job measures again even for "Same tool". Then `restart_refusal`'s "start the job over" goes.
- The connector accepts `tool: measured` only when a Z write (`SetZero` Z, `SetPoint` Z, or the sensor offset) came
  after the interruption and no break since (a flag cleared with `breaks`).
- A stop inside a change: slice 1 has no released point there. After slice 3, a measured new tool releases the first
  pass start of the new tool's run.

## X8. Slice 4: machines that cannot home

**Decision.** "Cannot home" is `$22=0` as read (`homing_on == Some(false)`); unknown behaves as today. Such a mill
never retracts with `G53` (machine coordinates are relative to wherever it was switched on; PR 719's fallback
`G53 G0 Z-2` can lie below the work): after the Workpiece confirm the entry retracts in work coordinates to the map's
safe height (`G0 Z<safe>`), else to the highest Z of the text's rapids before the entry, else no point is released
("Retract height unknown"). The Workpiece step is shown after any break (reset, alarm, loss, a connector restart) and
not after a Stop with the head where it stopped (today's `unbroken`, Frage 7hac A). The homed flag stays false.

## X9. Where each piece lives

| Piece | Crate / file | Rule |
|---|---|---|
| Pass starts of a written job | `curvyo-cnc-core/src/gcode/` (new small module) | pure, wasm32 |
| `JobMap`, released list, `modal` words, `position` proofs, work retract | `curvyo-connector-core` (`restart.rs`, `modal.rs`, `job_list/`) | pure, wasm32 |
| `SubmitJobMap`, `ContinueJob`, `entry_points`, alias | `curvyo-connector-core/src/message.rs`, `machine/restart.rs`, `machine/change.rs` | goldens for each new message |
| `admin.log` line | `curvyo-connector-io/src/hub/journal.rs`, admin event | I/O stays in `-io` |
| Map building and sending | `curvyo-editor-wasm/src/session/cnc/`, `frontend` send hook | glue |
| Flow, marker, Earlier/Later | `frontend` | app state |

No trait (one controller kind takes jobs), no option or flag beyond the fields named.

## X10. Slices stay reversible; what goes with Restart from line

- **Slice 1** (one PR): X1, X2, X3, X4 (without confirmations), X5 (map and plan). Reverting it restores
  `RestartFromLine`'s single line. **Deleted in it:** the job row's Restart button and its confirm sentence
  (`frontend/src/lib/jobList.ts` `restartLabel`, `restartName`, `restartQuestion` and the `restart` action), the
  equality check `p.line == line` in `restart_from_line` (it becomes the `ContinueJob` handler), the admin event
  `RestartFromLine`, the texts "Restart <name> from line" and "Not started: Restart from line n" (become "Continue"),
  and the tests of `frontend/tests/restart_from_line_0118.test.ts` move to the new flow. Kept: `restart_line`,
  `entry`, `mill_entry`, `before_line`, `take_back`, the planner rule, the armed confirm (now the Start step).
- **Slice 2:** X6 and `ContinueJob.workpiece`; revert brings back the "Work offset changed" refusal.
- **Slice 3:** X7 and `StopPoint.length`; revert brings back "start the job over" for sensor jobs.
- **Slice 4:** X8; revert brings back "Not homed".
- **Slice 5:** only tests and the step count (criterion 24); its thread case has no source (below).

## Where the criteria cannot be met as written (for the product owner)

1. C3, C4: "never before the run's first line" and "at the run's first line Earlier is disabled": for a mill the floor
   is the first released point of the current tool run (X2), not `run_from`. "At the start of the job" becomes "At the
   first cut of this tool" when a change lies before it.
2. C5: Earlier never crosses a tool change (the spindle holds the later tool); it does not "skip" it to an earlier
   operation. A probe and a change are barred by the change plan's spans; a thread has no source in Curvyo. A stop
   within the planner distance after a change (a change between the ceiling and the acknowledged line) gets no entry
   in slice 1 ("Stopped at a tool change"); slice 3 releases the new run's first pass after a measurement.
3. C10: the text never has an operation start; without a map, Earlier is absent.
4. C11, C13: the Workpiece step shows when the offset changed or the position is unproven. As written ("machine
   position differs from the stop position") every Home would show it and criterion 24's "stop with nothing changed"
   could not reach Start with Home alone.
5. C12, C9: confirmations are logged with Start (X4), not at their own press.
6. C14: depends on Frage 7jw6.
7. C16: scenario C needs the stored reference (X7) and measures even for "Same tool" after a Stop. `3q0n` S7-C6's
   "snaps back to the first line of the change" contradicts the code ("start the job over"); one of them is corrected.
8. C20: "no limit switches" is not detectable; the rule is `$22=0`. C7's sequence does not hold for such a machine
   (work-coordinate retract, X8).
9. C23: no thread in Curvyo output; the criterion reduces to change and probe spans and foreign words.
10. C2: the name is "Pass k of n, <operation>" from the map; a foreign file shows the line number only.
11. "Open questions: None" and the Status line: Frage 7jw6 is defined here; the spec references it, never defines it
    again (`check_docs.py` flags a second definition).

## Frage 7jw6 (X0K2-LASER-ZERO): How does a laser job continue after the workpiece moved?

A laser text has the user origin built in and Curvyo never writes `G54` for it, so "Set work zero here at the same
point" puts the burn off by the user origin unless `G54`'s zero was itself on the workpiece.
- A. A laser continues only when the workpiece did not move: the Workpiece step asks "Workpiece has not moved"
  (confirm), and a changed `G54` is refused as today. **Recommendation.**
- B. The flow shows a reference point of the job on the canvas (its start corner); the operator jogs the laser to it
  on the workpiece and Curvyo writes the shifted `G54`. More work, its own slice, precise only to the jog.
- C. As written (Set work zero here at the same point). Right only for jobs whose `G54` zero lies on the workpiece.

Default if unanswered: A.

## Risks

- `modal` accepting `G53` and the probe words: a wrong "unknown" rule would enter at a wrong Z. Mitigated by "Z known"
  for a mill point and a golden per change scenario on the virtual GRBL.
- `entry_points` makes `JobList` larger for jobs with many passes (only interrupted mill entries carry it).
- The canvas marker needs the job's document open; a job sent by another client shows the number only (UX).
- PR 719 is untried on a real mill; slice 1 rests on its sequence.

## Not verified

- That GRBL's soft reset clears `G43.1` (believed from GRBL's `gc_init`, not read here).
- Which controller boards reset when the connector opens the port (DTR), and the `serialport` default.
- That the pass-start rule gives one start per item and depth for every operation kind (pocket units, adaptive,
  face, bore, chamfer, V-carve); only `drill.rs` and `job_passes.rs` were read.
- That the virtual GRBL accepts the entry after a change (`G53`, `G10 L20` already parsed there; the path untested).
- Where the app gets `at` onto the canvas for a CNC job (work to page transform in the CNC session); not read.
- The admin event type in `curvyo-connector-io` and any parser of `admin.log` lines (`GetLog`, `curvyoctl log`).
- That `curvyo-connector-ctl` has no restart command (grep found none).
