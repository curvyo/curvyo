# x0k2 Continue job: architecture notes

Architect, 2026-12-17, on main (`b74ed8192`) plus PR 719 (`origin/fix/mill-restart-retract`, `3943340a4`, assumed
merged first). The spec is [specification.md](specification.md). Every decision here is **(Proposal)** unless it says
otherwise. Revised 2026-12-17 after the customer's answers Frage 7jw6 **B** (X11) and Frage d3et **B** (X7) and the
lead's decisions on three open items (X2 marker, X7 measurement, C2 pass name; summary under "Lead decisions").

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
| A laser re-zero does not collide with the user origin | **False in general.** The user origin is baked into the laser text by placement; `G54` stays whatever it was (usually 0). "Set work zero here at the same point" only works when `G54`'s zero is a point on the workpiece. Answered by Frage 7jw6 B: a reference point and a shifted `G54` written by the connector (X11) | `curvyo-laser-core/src/job_build.rs` (`placement`) |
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
  `entry_points: [{ line, at: [x, y], operation?, pass?, passes? }]` for every interrupted entry (a laser or a job
  without a map has one point, the ceiling). Earlier and Later are an index into it, app state only. A laser entry
  also gains optional `reference: [x, y]` (X11).
- **The marker's position (lead's decision, 2026-12-17).** `at` is the **work XY of the travel target** (the point the
  move to the entry goes to; the text's coordinates, before any offset), and `reference` is in the same coordinates.
  The connector sends nothing in machine coordinates for the canvas; the app places both with the transform its page's
  job was written with (laser: the job's placement and user-origin shift, `Job::page_point`; mill: the work-zero
  placement of the CNC session). So the marker needs no live offset and stays on the design when the workpiece moved.
  Limit: if the page was edited after the job was sent (moved objects, Set origin here), the marker shows where the page
  would put the point now, not where the held job burns; the bar's line number stays right.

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

**Consequences.** X3 and X5's stored change plan land in one commit, never apart. Laser restarts without a reference
shift stay byte for byte (criterion 6 golden); a shifted one adds the `G10 L2` line of X11 (criterion 25).

## X4. Messages: `ContinueJob` with its confirmations; `RestartFromLine` stays as an alias

**Decision.**
- New `ContinueJob { job_id, line, workpiece?: [x, y, z], reference?: [x, y], tool?: measured }`, owner only.
  `line` must be a released point now; `workpiece` is the offset the owner confirmed on a mill (slice 2, X6);
  `reference` is the **machine** XY the head stood at when the owner confirmed it on the laser's reference point
  (slice 2, X11); `tool` is present only after **New tool** and a finished measurement (slice 3, X7). An absent `tool`
  means "same tool": no question is asked (Frage d3et B). The connector checks each field against the live state at the
  press and refuses with the cause in words (`WrongState`), so criterion 15 needs no connector flow state: a confirmed
  offset that is no longer the controller's, or a head that left the confirmed reference, is refused, and the app shows
  the step again.
- `RestartFromLine { job_id, line }` stays on the wire (e7py: removing it is a new major) and is handled as
  `ContinueJob` with `line` equal to the proposed point and no confirmations; that is its meaning today. No app
  sends it any more.
- `ListLog::Restarted` gains `kind` (proposed, or earlier by n steps) and the confirmations; `AdminEvent` writes one
  `continue-job` line with owner, job, entry line, kind and each confirmation with old and new values (criteria 9,
  12): `workpiece` (old and new offset), `reference` (old and new offset, the point and the machine XY), `tool`
  (`measured`, or `same` when New tool was not pressed: the record of whose word the length rests on, Frage d3et B). A
  confirmation is logged with the press of Start, not on its own. The connector's own computed writes (the laser's
  `G10 L2`, a sensor's `G43.1`) happen only inside `ContinueJob`; the operator's own zero and measurement commands
  (`SetZero`, `SetPoint`, `Probe`) go out when pressed, as today.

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
`tool: measured` (slice 3), because a plate or Zero Z measurement writes the work Z. This is the **mill's** step; a
laser's workpiece is X11.

## X7. Slice 3: the tool length outside a hold, with what exists

**Same tool is the default (Frage d3et B, customer 2026-12-17).** The Tool step asks nothing: it shows "Same tool" as
done with a **New tool** button beside it. `ContinueJob` without `tool` is "same tool". The risk is the customer's,
accepted with the answer: after a broken cutter, an operator who forgets New tool cuts with the old tool's length (into
the work or into air). No hint text and no second question guard it (his standing rule: no hint labels); `admin.log`
records `tool: same` with the owner, so the record shows on whose word the length rested.

**Measuring outside a change: existing messages only (lead's decision, 2026-12-17).** No new connector message
(`MeasureToolLength` and a hold-less `Status.change` are dropped).
- Scenario A: `SetZero` Z (Zero Z in the Jog tab), then the app's "Z is set".
- Scenarios B and D: the app moves over the plate (jog, or `MovePath` to a stored plate position), one `Probe` leg down,
  then `SetPoint` on the active system with Z = the plate thickness (the bytes the change writes: `G10 L20 P<n> Z<t>`).
- Scenario C (fixed sensor): the app moves over the sensor (`MovePath`, the description's sensor position) and runs one
  `Probe` leg; nothing else is sent. `SetPoint` cannot write a tool length (`PointKey` has only `G28`, `G30`,
  `G54`..`G59`, `G92`), so the connector writes it **at Start**, after `M5 M9` and before the retract, travel and
  descent at feed of PR 719: `G43.1 Z<contact − reference_z>` from the last `Probed` contact after the interruption
  and `StopPoint.length`. This is part of `ContinueJob`'s sequence, not a new message (X4: the connector's computed
  writes happen only inside it).
- **Same tool on a sensor job:** a GRBL soft reset (every Stop) is believed to clear `G43.1`. The connector re-writes
  the stored `StopPoint.length.offset` at Start, so "Same tool" needs no measurement there either (the length belongs to
  the tool in the collet, which Same says did not change). Only an entry without a stored length (stored before slice
  3) opens the step with Measure and greys Start with "Tool not measured". Then `restart_refusal`'s "start the job
  over" goes.
- The connector accepts `tool: measured` only when a Z write (`SetZero` Z, `SetPoint` Z) or a sensor contact came
  after the interruption and no break since (a flag cleared with `breaks`).
- The footer's measurement rows are app state built from these messages' answers (`Probed`, `PointsWritten`), not a
  `Status.change`; the guide's row component is reused for the look only.
- A stop inside a change: slice 1 has no released point there. After slice 3, a measured new tool releases the first
  pass start of the new tool's run. "Same tool" never releases it (the spindle may hold either tool).

## X8. Slice 4: machines that cannot home

**Decision.** "Cannot home" is `$22=0` as read (`homing_on == Some(false)`); unknown behaves as today. Such a mill
never retracts with `G53` (machine coordinates are relative to wherever it was switched on; PR 719's fallback
`G53 G0 Z-2` can lie below the work): after the Workpiece confirm the entry retracts in work coordinates to the map's
safe height (`G0 Z<safe>`), else to the highest Z of the text's rapids before the entry, else no point is released
("Retract height unknown"). The Workpiece step is shown after any break (reset, alarm, loss, a connector restart) and
not after a Stop with the head where it stopped (today's `unbroken`, Frage 7hac A). The homed flag stays false. On a
**laser** without homing the same break opens the reference-point step of X11 in place of the Workpiece confirm: the
operator jogs to the reference point and confirms, and the connector writes the offset, so the laser burns on at the
right place whatever position the controller counts from after the reset. A laser has no Z retract to choose.

## X9. Where each piece lives

| Piece | Crate / file | Rule |
|---|---|---|
| Pass starts of a written job | `curvyo-cnc-core/src/gcode/` (new small module) | pure, wasm32 |
| `JobMap`, released list, `modal` words, `position` proofs, work retract, laser reference point and shift (X11) | `curvyo-connector-core` (`restart.rs`, `modal.rs`, `job_list/`) | pure, wasm32 |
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
- **Slice 2:** X6 and `ContinueJob.workpiece` (mill), X11 and `ContinueJob.reference`, `ListEntry.reference`,
  `Entry.shift` (laser); revert brings back the "Work offset changed" refusal and leaves no `G10` writer behind.
- **Slice 3:** X7 and `StopPoint.length`; revert brings back "start the job over" for sensor jobs.
- **Slice 4:** X8; revert brings back "Not homed".
- **Slice 5:** only tests and the step count (criterion 24); its thread case has no source (below).

## X11. Slice 2, laser: a reference point and a shifted work offset (Frage 7jw6 B)

The customer's answer (2026-12-17): when the workpiece moved, Curvyo shows a reference point on the canvas, the operator
jogs the head to it, Curvyo writes the shifted work offset (`G54`), and the laser job continues.

**Which point.** The **start of the job's first burning move** (the position before the first `G1`/`G2`/`G3` that
fires: `M3`/`M4` on and `S` above 0), found by the connector in the text with the `modal` tracker, in work XY.
- **Why this point.** After a move the operator can only find what is physically on the workpiece. The burn starts
  before the stop, so this point is a mark on the material whenever anything burned; it is a point where a cut or a
  scan line begins, not a corner of a box. The job's anchor (the user origin, the box corner) often lies in empty space,
  and a corner of the workpiece is unknown to Curvyo. It comes from the text, so a job from another app or a foreign
  laser file gets it too, with no map.
- **Nothing burned yet** (entry at or before that line): the same point, which is then not on the material; the
  operator puts the head where the job should begin. That is a placement, as a new start would be.
- *Rejected:* the job's anchor or user origin (often off the burn); a point the operator picks on the canvas (its own
  interaction, a Later refinement below).

**When the step shows.** A laser cannot see a moved workpiece: nothing on the controller changes when it slides.
- The Workpiece group shows as done, "Workpiece in place", with a **Workpiece moved** button beside it (the same shape
  as the mill's Tool step under Frage d3et B). The common laser case stays 2 presses.
- The step is open by itself, and Start greyed, when the controller's work offset differs from the stored one
  (somebody wrote it) or, on a machine without homing, the position is unknown after a break (X8, Frage 7hac A).
- A homing laser after a reset only homes (Machine step); the offset is unchanged and nothing more is asked.

**The step.** The reference marker shows on the canvas (work XY in `ListEntry.reference`, placed by the app like the
entry marker, X2). The operator jogs the head onto the point (Jog tab, not counted) and presses the confirm once (the
400 ms guard, not armed). The app sends the machine XY of that status with `ContinueJob.reference`. A head move of more
than 0.01 mm or an offset change after the confirm clears it (criterion 15's rule).

**The shift and who writes it.** At Start the connector:
1. checks the live machine XY equals `reference` within 0.01 mm and the controller is Idle, else refuses ("Head moved
   from the reference point");
2. computes the new offset per axis: **machine position at the confirm minus the point's work coordinate**
   (`new = m − p`), so the point's work coordinate lies where the head stood;
3. if old and new differ by more than 0.01 mm on X or Y, stores `Entry.shift = { system, old, new }` in `list.json`
   first, then writes **`G10 L2 P<n> X<new.x> Y<new.y>`** right after `M5 M9` (which stay first, `0132` criterion
   12 c) and before the modal rebuild and the travel, `P<n>` the active system read with `$G` (P1 after any reset). Within
   0.01 mm nothing is written and the log says "unchanged".
- **The connector writes it**, never the app, and only inside `ContinueJob`: one gate, one log line, nothing written on
  a Cancel. `L2` (the absolute value) over `L20`: the logged value is the written value, the restore below is the same
  line form, and a head jogged between confirm and Start is refused instead of silently measured.
- **X and Y only.** A slid workpiece moves in the bed's plane; the laser's Z (a motorised focus, `qg91`) follows the
  material height, which the operator sets as before. The Z offset is not touched.
- **No rotation (a limit).** One point proves a shift, not a turn. A workpiece that also turned burns on along the old
  angle, off by the turn times the distance from the point. The operator sees this only at the burn. *Later:* a
  two-point version (two burned points give shift and angle); GRBL's offsets cannot rotate, so it needs a rotated text
  from the connector, a bigger change than this step.
- **Precision** is the operator's jog and eye on the burned mark (the jog step, a pointer or the nozzle), not a
  measurement. This is the precision the customer chose over A.

**Restoring the old offset (Proposal).** Frage 312 A kept the controller unchanged so another program and the next
power-up are not shifted. The shift belongs to the job it was made for:
- when the job **completes**, the connector writes `G10 L2 P<n> X<old.x> Y<old.y>` after its last line;
- when the owner **removes** the interrupted entry and the controller is Idle, the connector writes the same line;
  otherwise the shift stays and the existing W9 Notice ("Work offset on the controller: X, Y") shows it;
- a second interruption keeps the shift (the workpiece still sits where it is); a second reference confirm overwrites
  `new` and keeps the first `old`;
- each restore is a `admin.log` line (`continue-job-restore`, old and new).

**Rule a then reads** (`0132` criterion 12 a, `restart::position`): the live work offset equals the stored one within
0.01 mm per axis, **unless** the request accounts for the difference: on a mill `workpiece` equal to the live offset
(X6) or a Z written by the flow's own measurement (X25 of the UX notes); on a laser `reference`, after which the
connector writes the offset itself, so any live offset is replaced. "Work offset changed" stays as the greyed Start's
cause while the step is open, never as a refusal of the button. The doc comment of `position` ("Curvyo writes no
`G10`/`G92`") changes with it.

**Tolerance.** One value, 0.01 mm per axis (`restart.rs` `SAME`, rule a): offset comparison, head unmoved between
confirm and Start, and the shift below which nothing is written.

**Without limit switches (Frage 7hac A, resolved for the laser).** After a reset, power loss or alarm the laser's
position is unknown. The reference step proves it: `new = m − p` puts the job on the workpiece whatever the controller
counts from, so a laser without homing continues by jogging to the reference point. "Position is your word" stays
(X8); the homed flag stays false. This replaces criterion 21's open laser clause and the A-default "Workpiece has not
moved" confirm.

**The mill keeps Set work zero here.** The reference step does not serve the mill.
- A mill job's `G54` zero **is** a physical point on the stock (the work zero in the header), set with Zero X Y,
  Zero Z, a plate or a probing cycle (`658s`). Setting it again at that point is already the reference-point step,
  with better tools than an eye on a burned dot.
- A mill also needs Z, which the reference step does not set.
- The customer was told the mill's step is Set work zero here plus Workpiece is set up (criterion 11). Nothing changes
  there.

**Accepted behaviour this changes.** `0118` Frage 312 A ("nothing is written to the controller (no `G10`, `G92`,
`G54`), so another program and the next power-up see an unchanged machine"), `0118` criterion 14 ("Curvyo writes no
`G10`, `G92` or `G54`, Frage 312 A") and `0118` Out of scope ("Writing `G10`, `G92`, `G54` ... to the controller"), already
narrowed by `3q0n` S4c for the owner's own Points rows: Continue job now writes `G10 L2` on a laser by itself, computed,
at Start, and restores it at completion or removal. `0132` criterion 12 a's "Curvyo writes no offset" holds no longer
for a laser after a reference confirm. The user origin (`0118` criterion 29) is untouched: it stays on the page and is
baked into the text; the shift works in the text's coordinates.

**Stored.** `Entry.shift` (optional, `STORED_FORMAT` 1) and `ListEntry.reference`; no project-file change.

## Lead decisions (2026-12-17)

1. **Tool measured outside a change:** existing `Probe`, `SetPoint`, `SetZero` and `MovePath`; scenario C's `G43.1` is
   written by the connector inside `ContinueJob` (X7). No new message.
2. **Pass name:** "Pass k of n, <operation>": k is the pass start's index in its operation's `passes` list (1-based),
   n that list's length (items times depths); one form for every pass, also the first. A job without a map: "Line n of
   total".
3. **Marker position:** the work XY of the travel target in `entry_points[].at`; the app places it (X2).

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
6. C14: Frage 7jw6 B, rewritten as X11.
7. C16: scenario C needs the stored reference (X7); after a Stop "Same tool" re-writes the stored length (no
   measurement). `3q0n` S7-C6's "snaps back to the first line of the change" contradicts the code ("start the job
   over"); one of them is corrected.
8. C20: "no limit switches" is not detectable; the rule is `$22=0`. C7's sequence does not hold for such a machine
   (work-coordinate retract, X8).
9. C23: no thread in Curvyo output; the criterion reduces to change and probe spans and foreign words.
10. C2: the name is "Pass k of n, <operation>" from the map (lead's decision); a foreign file shows the line number only.
11. Frage 7jw6 is defined here; the spec references it, never defines it again (`check_docs.py` flags a second
    definition).

## Frage 7jw6 (X0K2-LASER-ZERO): How does a laser job continue after the workpiece moved?

**Answered B** (customer 2026-12-17, against the recommendation); designed in X11.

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
- `entry_points` makes `JobList` larger for jobs with many passes (a mill entry with a map has many, every other
  interrupted entry one).
- The canvas marker needs the job's document open; a job sent by another client shows the number only (UX).
- PR 719 is untried on a real mill; slice 1 rests on its sequence.
- X11 writes `G54` into the controller's EEPROM. A restore that never comes (the connector dies between completion and
  the restore line, or the entry is removed while the machine is busy) leaves a shifted controller for the next job;
  the W9 Notice shows it and `Entry.shift` keeps the old value for a later restore.
- Same tool by default (Frage d3et B): a forgotten New tool after a broken cutter cuts at a wrong depth. Accepted by
  the customer; logged as `tool: same`.

## Not verified

- That GRBL's soft reset clears `G43.1` (believed from GRBL's `gc_init`, not read here).
- Which controller boards reset when the connector opens the port (DTR), and the `serialport` default.
- That the pass-start rule gives one start per item and depth for every operation kind (pocket units, adaptive,
  face, bore, chamfer, V-carve); only `drill.rs` and `job_passes.rs` were read.
- That the virtual GRBL accepts the entry after a change (`G53`, `G10 L20` already parsed there; the path untested).
- Where the app gets `at` onto the canvas for a CNC job (work to page transform in the CNC session); not read.
- The admin event type in `curvyo-connector-io` and any parser of `admin.log` lines (`GetLog`, `curvyoctl log`).
- That `curvyo-connector-ctl` has no restart command (grep found none).
- That GRBL accepts `G10 L2` at the end of a stream and after the last line without a sync problem (it syncs before an
  EEPROM write; believed, not read), and that the virtual GRBL models `G10 L2` (only `L20` was seen in its parser).
- That a soft reset reselects `G54` (P1) on every GRBL build Curvyo supports, and that the connector reads `$G` before
  the write.
- That `MovePath` can reach a stored sensor or plate position outside a hold for scenario C (`3q0n` description fields).
- That the laser text's first firing move is found by the `modal` tracker for every laser writer (vector, raster with
  `M4` and `S` changes, fill) and for foreign files.
