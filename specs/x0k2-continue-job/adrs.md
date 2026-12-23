# x0k2 Continue job: architecture notes

Architect, 2026-12-17, on main (`b74ed8192`) plus PR 719 (`origin/fix/mill-restart-retract`, `3943340a4`, assumed
merged first). The spec is [specification.md](specification.md). Every decision here is **(Proposal)** unless it says
otherwise. Revised 2026-12-17 after the customer's answers Frage 7jw6 **B** (X11) and Frage d3et **B** (X7) and the
lead's decisions on three open items (X2 marker, X7 measurement, C2 pass name; summary under "Lead decisions").
Revised again 2026-12-17 after the customer's rotation request and Frage 6v2g **B** (reference marks, on by default):
X12 to X17 add two reference points, shift and rotation by turning the rest of the text, marks made by the job and
marks set by hand (slices 6 to 8); X11's `G10 L2` write folds into the same transform (X12).
Revised 2026-12-22 before slices 2 to 8 are built (PR 719 and slice 1, PR #727, are merged): dated notes close the
gaps a readiness pass found (X6, X7, X11, X14, new X18), and X8 is revised for the connector crash. Still no numbered
ADR, no new crate, dependency or trait; `format_version` untouched. Revised again 2026-12-22 after a docs review: X8's
home gate on a `$22=0` machine and its proof's trigger, the Tool step on the wire (X7), the `job_reference` names
(X11, X14), the `message.rs` split (X9) and the entry ring's 16 px hit radius (X18).

**No new numbered ADR, no new crate, no new dependency, no trait.** `format_version` is untouched. The project file
gains one page register in two features of level `Optional` (`laser.reference_marks`, `cnc.reference_marks`, X14,
ADR dqvc); nothing else is stored in the project. Every wire change is a minor addition under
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
| A laser re-zero does not collide with the user origin | **False in general.** The user origin is baked into the laser text by placement; `G54` stays whatever it was (usually 0). "Set work zero here at the same point" only works when `G54`'s zero is a point on the workpiece. Answered by Frage 7jw6 B: a reference point; the shift is made in the text by the connector (X11, X12) | `curvyo-laser-core/src/job_build.rs` (`placement`) |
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

**Departure (2026-12-17, architect review of slice 1):** the scoped rebuild keeps `G43.1` refused until slice 3, which
is the first to write it, and takes `G10` only as `L2` or `L20`.

**Consequences.** X3 and X5's stored change plan land in one commit, never apart. Laser restarts without a reference
shift stay byte for byte (criterion 6 golden); a shifted or turned one sends the same lines with X and Y rewritten
(X11, X12; criteria 25, 30).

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
- **Revised with X12:** `reference` becomes `references?: [[x, y]; 1 or 2]`, the machine XY of each confirmed point in
  the order of the entry's reference points; one point is X11's fallback. The connector writes no offset for it; it turns
  the text (X12).
- `ListLog::Restarted` gains `kind` (proposed, or earlier by n steps) and the confirmations; `AdminEvent` writes one
  `continue-job` line with owner, job, entry line, kind and each confirmation with old and new values (criteria 9,
  12): `workpiece` (old and new offset), `references` (each point's machine XY then and now, the distance difference,
  the turn in degrees and the shift; X13), `tool`
  (`measured`, or `same` when New tool was not pressed: the record of whose word the length rests on, Frage d3et B). A
  confirmation is logged with the press of Start, not on its own. The connector's own computed writes (a sensor's
  `G43.1`; the turned text of X12) happen only inside `ContinueJob`; the operator's own zero and measurement commands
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

**Added 2026-12-22 (slice 2: how the old offset reaches the bar, criterion 11).**
- `ListEntry` gains optional `offset_change: [{ axis, old, new }]`: `axis` is "X", "Y" or "Z", the values are work
  offsets in mm, and only differing axes are listed. `decorate` fills it from the comparison `restart::position`
  makes (`SAME`, plus the tool-length rule of the X7 note of 2026-12-22). The bar and the gate agree by construction,
  and the app compares nothing itself.
- It updates live. `Machine::handle` announces the list after every event, only when it changed; `WCO` changes only
  on offset writes, so this adds no pushes.
- It is absent while the live or the stored offset is unknown; the cause "No position from the machine" stays.
- `ContinueJob.workpiece` stays the live offset at the press (X4). One golden for a `JobList` with the field.
- *Rejected:* sending `StopPoint.work_offset` for the app to compare with `Status.work_offset`. That is a second copy
  of the rule in TypeScript, and a dropped tool length would show as a changed Z.
- `restart.rs` is 531 lines: the change to `position` is where it splits (`CLAUDE.md` §5).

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
  after the interruption and no break since (a flag cleared with `breaks`). Otherwise it refuses with the state **"Z not
  set since the stop"** (`ux-notes.md` 17.3, agreed): the app cannot see a Zero Z pressed before the flow opened, so
  scenario A's "Z is set" is never greyed; the refusal returns the Tool step to "Z is set" with that word, and the
  operator zeroes Z in the Jog tab and presses it again.
- The footer's measurement rows are app state built from these messages' answers (`Probed`, `PointsWritten`), not a
  `Status.change`; the guide's row component is reused for the look only.
- A stop inside a change: slice 1 has no released point there. After slice 3, a measured new tool releases the first
  pass start of the new tool's run. "Same tool" never releases it (the spindle may hold either tool).

**Added 2026-12-22 (slice 3: the tool length inside the reported work offset).**
- **The cause.** GRBL's `WCO` is the active system plus `G92` plus the tool length offset on Z
  (`virtual_grbl/coords.rs`: WPos = MPos − WCS − G92 − TLO). So `StopPoint.work_offset` of a sensor job holds the
  `G43.1` length. The reset that ends a Stop, and identify's soft reset after a connector restart, drop it: the live
  offset's Z then reads the stored Z minus `length.offset` (2.5 mm higher for the −2.5 mm length of
  `virtual_grbl/tests_x0k2.rs`).
- **Rule (Proposal), in `restart::position` and so in `offset_change` (X6 note).** X and Y compare as before. Z is
  unchanged when the live Z lies within `SAME` of the stored Z (the length still applies) **or** of the stored Z minus
  `StopPoint.length.offset` (a reset cleared it).
- **Which case holds does not matter.** With Same tool the connector writes `G43.1 Z<length.offset>` at Start in both
  cases (above), after which the live offset equals the stored one. With `tool: measured` the new length replaces it.
  So a sensor job with the same tool shows no Workpiece step after a Stop, and ux-notes section 3's 2 presses hold.
  The virtual GRBL test `a_continue_after_a_reset_that_dropped_the_tool_length_is_refused_by_the_work_offset`
  (`virtual_grbl/tests_x0k2.rs`) flips with this rule, for an entry that has a stored length.
- **An entry without `length`** (stored before slice 3) keeps the plain comparison: its Z difference shows until New
  tool is measured (X6).
- **Known limit, beside the canned drills.** `modal` refuses `G43` and `G43 H<n>` in both scopes, and
  `curvyo-cnc-core/src/gcode/m6_change.rs` writes them for a grblHAL changer with a tool table. Such a job releases no
  point after its first change, so its table length never reaches this rule. The implementer adds a row to
  `docs/technical-debt.md` in slice 3; nothing is designed around it.

**Added 2026-12-22 (slice 3: the Tool step's opening state on the wire).** Today "Stopped at a tool change" is only a
`restart_cause` string, and "no stored tool length" is nothing at all.
- `ListEntry` gains optional `tool_need`, an enum with two values in `snake_case`: `stopped_at_change` (a change lies
  between the ceiling and the acknowledged line, X2) and `length_missing` (a sensor job whose `StopPoint` has no
  `length`). It is absent for every other entry, and the Tool step then opens as "Same tool".
- `decorate` fills it from the plan and the stored entry, as it fills `offset_change`. One golden for a `JobList` with
  each value.
- With `stopped_at_change` the entry has no released point until a measurement passed the `tool: measured` check above
  (the same flag). Then `entry_points` lists the first pass of the new tool's run, and `tool_need` stays, so the Tool
  step keeps its New tool form.
- Until that measurement, `restart_cause` keeps its words for both cases ("Stopped at a tool change", "Tool not
  measured"), so an older app greys its button as it does today. An app that reads `tool_need` opens the flow and shows these words as the Tool
  step's state and Start's greyed cause, not as the button's cause.
- The enum is closed: a later need is a new optional field, never a new value (e7py decision 2).
- The connector refuses `ContinueJob` without `tool: measured` for either value (`WrongState`, the same words).

**Added 2026-12-23 (slice 3 review: what counts as the proof; Proposals, vetoable at the demo).**
- A probe contact is a Z proof only on a sensor job. On a plate (or no sensor) the proof is a Z write since the stop
  (`SetZero` Z, a written `G10` Z); a contact alone is "Z not set since the stop".
- A sensor job that stored no length needs a Z write since the stop and a contact after it; the contact is then the
  reference and `G43.1 Z0` is written. A contact alone is "Tool not measured".
- A Z set by hand after the stop on a sensor job makes the cutter in the spindle the reference: Start needs a contact
  after that Z write and writes offset 0 against it. The Z change is the owner's (Workpiece step); the gate's own-Z
  exception applies to non-sensor jobs only.
- Every job start and every `Stop` clears the proof; a Z write made for another job proves nothing for an older stop.
- A stop inside a change never falls back to the ceiling rule: when the new tool's first pass cannot be given, the
  stop at the change stays ("Stopped at a tool change", no points).

## X8. Slice 4: machines that cannot home

**Decision.** "Cannot home" is `$22=0` as read (`homing_on == Some(false)`); unknown behaves as today. Such a mill
never retracts with `G53` (machine coordinates are relative to wherever it was switched on; PR 719's fallback
`G53 G0 Z-2` can lie below the work): after the Workpiece confirm the entry retracts in work coordinates to the
highest Z of the text's rapids before the entry (`G0 Z<z>`; revised 2026-12-22, below), else no point is released
("Retract height unknown"). The Workpiece step is open by itself when the position is unproven: after a reset, alarm
or loss seen since the stop, and after a connector restart unless the proof below holds. It is not shown after a Stop
with the head where it stopped (today's `unbroken`), nor after a connector restart whose proof holds (Frage 7hac A;
revised 2026-12-22, below). The homed flag stays false. On a
**laser** without homing the same break opens the reference-point step of X11 in place of the Workpiece confirm: the
operator jogs to the reference point(s) and confirms, and the connector turns the text into the controller's new
frame (X11, X12), so the laser burns on at the right place whatever position the controller counts from after the
reset. A laser has no Z retract to choose.

**The position after a connector restart (revised 2026-12-22; criterion 20, Frage 7hac A).** The first version said
nothing is asked after a connector crash but named no proof.

What the code gives:
- A new connector process starts with an empty `unbroken` list.
- Identify sends a soft reset first (`curvyo-connector-io/src/grbl/identify.rs`), and `ControllerConnected` counts a
  break.
- A banner does not tell a board that was reset or switched off from one that was not, so the break count proves
  nothing here.

What can prove it:
- GRBL counts the machine position from 0 after power-up, a reset pin or a DTR reset.
- It keeps the count through a soft reset at rest.
- A soft reset while the head still moves (identify while GRBL drains its planner) ends in `ALARM:3`, a break that is
  seen.

**Rule (Proposal), the smallest that proves nothing false.** It applies only to `homing_on == Some(false)` (a machine
that homes keeps Home, criterion 22) and only to entries `restore` brought back.
1. The check runs once, at the first `Event::MachinePosition` that carries a machine position after the first
   `ControllerConnected` that follows the restore. The entry counts as unbroken when the live machine position lies
   within 0.01 mm per axis of the stored `StopPoint.machine_position`, and is **not** within 0.01 mm of 0 on every axis
   (exactly what a board just switched on reads).
2. Then the machine pushes `(job_id, breaks)` into `unbroken`, as a Stop does. Today's `position` test
   (`unbroken && same(stood, machine)`, Frage 390 C) does the rest: no new `Now` field, no second rule. Any later
   reset, alarm or loss clears it, as today.
   - **No state or lock condition (revised 2026-12-22).** `locked` exists only in `curvyo-connector-io`
     (`grbl/controller.rs`), and no event carries it. It is not needed. An identify that found GRBL locked or in
     `ALARM:3` hands over a report whose state is Alarm. `on_report` (`curvyo-connector-io/src/grbl/replies.rs`) pushes
     that report's `MachinePosition` first and `Event::Alarm` after it, so the machine still reads Idle at the check.
     The `Alarm` then bumps `breaks`, and the pushed `(job_id, breaks)` no longer counts. The `breaks` key is the guard,
     as for a Stop.
3. Otherwise the position is unknown, and the Workpiece step (mill) or the reference step (laser) is open by itself.

Notes on the rule:
- **What it covers.** A Stop, then a connector crash or restart, with the machine untouched: nothing is asked (Frage
  7hac A).
- **A crash during a run asks** (Frage vqt3 A, answered 2026-12-22 and in the spec's Answered questions; it narrows Frage 7hac A). The
  head moved on from a position stored up to a second early (`exact` false): either identify's reset met the drain
  (`ALARM:3`), or the drained head stands past the stored place. Criterion 20, amended 2026-12-22, names it. It costs
  one confirm on a mill, and on a laser the reference jog.
- **Later, rejected for now:** proving a crash during a run by the places the text leaves the head after each line from
  the stored one on. The connector cannot bound how far it streamed after its last write, so that set covers the rest
  of the job. A board switched off, then moved by another program onto any point of that path, would pass: a false
  proof.
- **Residual (Not verified):** a firmware that restores its count at power-up.
- **Where.** The check, `Machine::prove_restored`, sits beside `unbroken` in
  `curvyo-connector-core/src/machine/interrupt.rs`. `restore` (`machine/list.rs`) fills a new `Machine` field,
  `restored: Vec<Uuid>`, with the interrupted entries it brought back, and so arms the check. `on_machine_position`
  (`machine/jog.rs`, dispatched from `on_controller` in `controls.rs`) calls it at the first machine position and
  empties `restored` there, so the check runs once. It runs only if `$22` is known by then; the connector reads `$22`
  before the first position, and a late `$22` costs the proof (the confirm is asked): the safe direction. No wire or stored change:
  `machine_position` exists.

**What the list shows around a connector restart (2026-12-22, UX notes section 17 item 15).**
- Before the controller connects, the state is NoController and the cause is "No controller".
- From `ControllerConnected` until the first machine position, `mpos` is `None`, so `restart::position` gives "No
  position from the machine" and no Workpiece or reference step shows. `restore` primes `last_list`, so no list goes
  out before that.
- The check and the list it changes go out in the same `Machine::handle` call: `handle` ends with `announce_list`
  (`machine/mod.rs`). The app therefore goes from "No position from the machine" straight to proven, or to the open
  step, with no list in between.
- One exception. When identify's report was Alarm, the list of the position's event can show the entry proven, and
  the `Alarm` event right after it sends the list again with the position unproven and the state Alarm. The app may show
  the first list for that moment. The gate is checked again at the press, so it cannot start on it.

**The home gate on a machine that cannot home (2026-12-22; criteria 20 to 22).** Three checks in
`machine/restart.rs` refuse every unhomed mill today: `machine_cause`'s `homed` cause "Not homed", `continue_gate`'s
`HomeRequired` for `change_plans || mill(item)`, and `restart::position`'s unproven result. `homed` never turns true
on a `$22=0` machine, because `$H` fails there. So as written, every continue of a mill on such a machine is refused.

The rule (Proposal), the smallest that lets criteria 20 to 22 hold:
- **Only where `homing_on == Some(false)`.** `None` and `Some(true)` keep every check as today, so criterion 22 holds.
- **A mill entry without a stored change plan** drops the mill part of both home checks: no "Not homed" cause, no
  `HomeRequired`. The reason for them was the `G53` retract, which such a machine never writes (`mill_entry` takes the
  retract as `Retract::Machine(z)` today or `Retract::Work(z)`, a `G0 Z<z>` in work coordinates).
- **The work retract height.** `JobMap` has `operations` only; X1's "work safe height" was not built. The work retract
  is therefore the highest Z of the text's rapids before the entry, since Curvyo's jobs rapid at the safe or clearance
  height. Without such a rapid, no point is released ("Retract height unknown"). No map field is added.
- **The position proof.** `restart::position`'s unproven result (X6) is the Workpiece step there. It is cleared by
  `ContinueJob.workpiece` on a mill and by `references` on a laser, but **only** where `homing_on == Some(false)`. On
  any other machine an unproven position stays the Machine step (Home), and no confirm clears it. The homed flag stays
  false, so this is "Position is your word" (criterion 21).
- **An entry with a stored change plan stays refused unhomed, on every machine.** Each position of the plan is a `G53`
  machine position (`3q0n` S7-C23). After a reset or a power-up on a `$22=0` machine, machine zero is wherever the
  board started counting, so those positions name no fixed place and mean nothing. Such a job cannot even have started
  there, because its first Start is refused by `plan_needs_home`; the entry exists only when `$22` was switched off
  after the run. On `$22=0` the cause reads S7-C23's words, "Tool change needs a homed machine", in place of "Not
  homed" (which offers a Home that cannot run). A press still gets `HomeRequired`.
- **`refuses_unhomed` stays as it is.** The `require_home` setting is the operator's own rule; with it on, a `$22=0`
  machine starts no job, a continue included.
- **Known limit.** A foreign `G53` in the remainder after a reset on a `$22=0` machine goes to a machine position
  counted from wherever the board started, as it would in a fresh run of that file there. It is recorded as a row in
  `docs/technical-debt.md` with slice 4. Curvyo's own jobs write `G53` only with a change plan, which is refused above.
- The app knows the capability: `ControllerSettings.homing` (`$22`, `message.rs`) is on the wire already. It shows no
  Home where it reads `false`.
- The io side has no home gate of its own: `StartAt.homed` only skips the travel check (`grbl/restart.rs`
  `target_misses`).

## X9. Where each piece lives

| Piece | Crate / file | Rule |
|---|---|---|
| Pass starts of a written job | `curvyo-cnc-core/src/gcode/` (new small module) | pure, wasm32 |
| `JobMap`, released list, `modal` words, `position` proofs, work retract, laser reference point (X11) | `curvyo-connector-core` (`restart.rs`, `modal.rs`, `job_list/`) | pure, wasm32 |
| Two-point map and the turned line (X12, X13) | `curvyo-connector-core/src/turn.rs` (new), called by the stream and by `curvyo-editor-wasm` for the bar's numbers | pure, wasm32; no `curvyo-geometry-core` edge (the crate moves out, 72h7) |
| Laser marks: default positions, crosses as the job's first item (X14) | `curvyo-laser-core` (new `job_reference_marks.rs`), register read in `output_settings.rs` | pure; feature `laser.reference_marks` in `curvyo-document-core/src/features.rs` |
| Mill marks: default positions, spots with the first tool (X14) | `curvyo-cnc-core` (new `job_reference_marks.rs`), written by `gcode/` before the first operation | pure; feature `cnc.reference_marks` |
| `SetJobReference`, `Entry.references`, `Entry.turn`, `Entry.run_offset` (X12, X15) | `curvyo-connector-core/src/message.rs`, `job_list/`, `machine/` | goldens for the new message and fields |
| `SubmitJobMap`, `ContinueJob`, `entry_points`, alias | `curvyo-connector-core/src/message.rs`, `machine/restart.rs`, `machine/change.rs` | goldens for each new message |
| `admin.log` line | `curvyo-connector-io/src/hub/journal.rs`, admin event | I/O stays in `-io` |
| Map building and sending | `curvyo-editor-wasm/src/session/cnc/`, `frontend` send hook | glue |
| Flow, marker, Earlier/Later | `frontend` | app state |
| `ListEntry.offset_change` (X6 note, 2026-12-22) | `message.rs`, `machine/restart.rs` `decorate` | golden for the field |
| `ListEntry.tool_need` (X7 note, 2026-12-22) | `message.rs`, `machine/restart.rs` `decorate` | golden per value |
| Unbroken position after a connector restart (X8, 2026-12-22) | `curvyo-connector-core/src/machine/interrupt.rs` `prove_restored`, called from `on_machine_position` in `machine/jog.rs`; armed in `machine/controls.rs` | pure |
| Home gate on `$22=0`, work retract (X8, 2026-12-22) | `machine/restart.rs` (`machine_cause`, `continue_gate`), `restart.rs` (`position`, `mill_entry`) | pure |
| Job reference markers, entry ring field, shared work-to-page placement `job_point_place` (X11 note, X18) | `curvyo-editor-wasm/src/session/output/` (`job_reference_markers.rs` new, `focus.rs`); `curvyo-render-core` `job_reference_marker` in `toolpath_look.rs` | view only: never hit by the editor, not exported |
| Drag of the entry marker: hit test, snap (X18) | `frontend` (`lib/continueFlow.ts`, the canvas press path) | app state |
| Mill mark positions (X14 note, 2026-12-22) | `curvyo-cnc-core/src/job_reference_marks.rs`, fed by `curvyo-editor-wasm/src/session/cnc/` | pure |

No trait (one controller kind takes jobs), no option or flag beyond the fields named.

**Names (2026-12-22).** The code says `job_reference` wherever this story's marks and points appear:
`job_reference_marker` (render-core), `job_reference_markers.rs` (editor-wasm), `job_reference_marks.rs` (laser-core and
cnc-core), the message `SetJobReference`. The plain names are taken by the typed move's nine reference points:
`build_reference_marks_draw_list` and `reference_box.rs` in `curvyo-render-core`, and `session/reference_view.rs` in
`curvyo-editor-wasm`. The page register `reference_marks` and the features `laser.reference_marks` and
`cnc.reference_marks` keep their names. They live in the page's manufacturing node, where nothing else is called a
reference. Changing them would mean only a different key in the file, which is not yet written by any build. The words
on screen are the ux-engineer's.

**`message.rs` (2026-12-22; `CLAUDE.md` §5).** The file has 1046 lines: about 400 of value types, then the `Message`
enum. This story adds `ContinueJob`, `SubmitJobMap`, `SetJobReference` and the `ListEntry` fields `offset_change`,
`tool_need`, `reference`, `references` and `turn`.
- The first commit of slice 2 is a behaviour-preserving `refactor(curvyo-connector-core)`. `message.rs` becomes
  `message/mod.rs` and keeps only `Message`. The value types move by topic, among them `message/job_list.rs` for
  `ListEntry`, `EntryPoint`, `RowNote` and the new list types, and `message/controller.rs` for `State`,
  `ControllerInfo` and `ControllerSettings`.
- `lib.rs` keeps its `pub use message::{...}` list, so no public path changes and no golden moves.
- `Message` stays one enum of about 650 lines. A `serde`-tagged enum cannot be split across files, and its variants are
  the protocol's list. Its size is justified in the slice-2 PR.

## X10. Slices stay reversible; what goes with Restart from line

- **Slice 1** (one PR): X1, X2, X3, X4 (without confirmations), X5 (map and plan). Reverting it restores
  `RestartFromLine`'s single line. **Deleted in it:** the job row's Restart button and its confirm sentence
  (`frontend/src/lib/jobList.ts` `restartLabel`, `restartName`, `restartQuestion` and the `restart` action), the
  equality check `p.line == line` in `restart_from_line` (it becomes the `ContinueJob` handler), the admin event
  `RestartFromLine`, the texts "Restart <name> from line" and "Not started: Restart from line n" (become "Continue"),
  and the tests of `frontend/tests/restart_from_line_0118.test.ts` move to the new flow. Kept: `restart_line`,
  `entry`, `mill_entry`, `before_line`, `take_back`, the planner rule, the armed confirm (now the Start step).
- **Slice 2:** X6 and `ContinueJob.workpiece` (mill), X11 and `ContinueJob.references` with one point,
  `ListEntry.reference`, `Entry.run_offset`, `Entry.turn` and `turn.rs` with the shift only (laser; X12); revert brings
  back the "Work offset changed" refusal. No `G10` writer exists in any slice.
- **Slice 3:** X7 and `StopPoint.length`; revert brings back "start the job over" for sensor jobs.
- **Slice 4:** X8; revert brings back "Not homed".
- **Doc amendments the UX notes promise (2026-12-22).** They land with the build, in the PR of the slice named, and
  `plan.md` lists each one as a task:
  - slice 2: `docs/design-system.md` gains the "Continue bar" row; `0118` ux-notes W55 gains the Focus point cause
    "Continue job" while a reference step is open (ux-notes X49);
  - slice 3: `3q0n` S7-C6 is corrected to the built behaviour (a sensor job continues; no "snaps back");
  - slice 6: `3q0n` ux-notes 7.1 and 7.4 gain the "Job references" row group.
- **Slice 5:** X18 (the drag: placement in `curvyo-editor-wasm`, hit test and snap in the frontend) and the step
  count tests (criterion 24); its thread case has no source (below). No connector or format change.
- **Slices 6 to 8:** X17.

## X11. Slice 2, laser: a reference point and a shifted job (Frage 7jw6 B)

The customer's answer (2026-12-17): when the workpiece moved, Curvyo shows a reference point on the canvas, the operator
jogs the head to it, Curvyo writes the shifted work offset (`G54`), and the laser job continues. **The means was revised
the same day (Proposal):** the shift is made in the text by the connector, no `G54` is written (below, and X12).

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
400 ms guard, not armed). The app sends the machine XY of that status with `ContinueJob.references`. A head move of more
than 0.01 mm or an offset change after the confirm clears it (criterion 15's rule).

**The shift and who makes it (revised with X12: the text is shifted, no `G10 L2`).** At Start the connector:
1. checks the live machine XY equals `references[0]` within 0.01 mm and the controller is Idle, else refuses ("Head
   moved from the reference point");
2. computes the shift in machine XY: `d = m − (p + run_offset)`, the head's machine XY at the confirm minus where the
   point stood when the job ran (`Entry.run_offset`, the work offset at the job's first Start);
3. stores `Entry.turn` (X12, here a shift only) in `list.json` first, then streams every line from the entry through
   `turn.rs`, which writes each X and Y word in the live frame: `w' = w + run_offset + d − live_offset`. Within 0.01 mm
   of no change nothing is stored and the text goes out as sent.
- **The connector does it**, never the app, and only inside `ContinueJob`: one gate, one log line, nothing on a Cancel.
  Nothing is written to the controller, so Frage 312 A ("nothing is written to the controller (no `G10`, `G92`,
  `G54`)") holds again and there is nothing to restore.
- **X and Y only.** A slid workpiece moves in the bed's plane; the laser's Z (a motorised focus, `qg91`) follows the
  material height, which the operator sets as before. Z words are copied.
- **One point, no rotation (the fallback, X12).** One point proves a shift, not a turn. It is used only when the entry
  has no two reference points (a foreign file, marks off, none set by hand, a stop before the marks were done). A
  workpiece that also turned burns on along the old angle, off by the turn times the distance from the point.
- **Precision** is the operator's jog and eye on the burned mark (the jog step, a pointer or the nozzle), not a
  measurement. This is the precision the customer chose over A.

**Why the `G10 L2` write was dropped (Proposal, 2026-12-17).** The first version of this section wrote the shifted
`G54` and wrote the old value back at completion or removal. Two points need the text turned anyway (X12), and one
transform for shift and turn means: no EEPROM write, no restore line, no shifted controller left behind after a crash
or a removal while busy (the old W9 case), and `0118` Frage 312 A stays intact. The customer's answer 7jw6 B named the
`G54` write as the means; what he observes (jog to the point, the job burns on at the right place) is unchanged.

**Rule a then reads** (`0132` criterion 12 a, `restart::position`): the live work offset equals the stored one within
0.01 mm per axis, **unless** the request accounts for the difference: on a mill `workpiece` equal to the live offset
(X6) or a Z written by the flow's own measurement (X25 of the UX notes); on a laser (and a mill from slice 8)
`references`, after which the turned text is written for the live offset, so any live offset is absorbed. "Work offset
changed" stays as the greyed Start's cause while the step is open, never as a refusal of the button. The doc comment of
`position` ("Curvyo writes no `G10`/`G92`") stays true.

**Tolerance.** One value, 0.01 mm per axis (`restart.rs` `SAME`, rule a): offset comparison, head unmoved between
confirm and Start, and the shift below which the text is sent unturned.

**Without limit switches (Frage 7hac A, resolved for the laser).** After a reset, power loss or alarm the laser's
position is unknown. The reference step proves it: the shift (or X12's map) is measured in the controller's new frame,
so it puts the job on the workpiece whatever the controller counts from, and a laser without homing continues by
jogging to the reference point(s). "Position is your word" stays
(X8); the homed flag stays false. This replaces criterion 21's open laser clause and the A-default "Workpiece has not
moved" confirm.

**The mill keeps Set work zero here.** The reference step does not serve the mill.
- A mill job's `G54` zero **is** a physical point on the stock (the work zero in the header), set with Zero X Y,
  Zero Z, a plate or a probing cycle (`658s`). Setting it again at that point is already the reference-point step,
  with better tools than an eye on a burned dot.
- A mill also needs Z, which the reference step does not set.
- The customer was told the mill's step is Set work zero here plus Workpiece is set up (criterion 11). Nothing changes
  there.

**Accepted behaviour this changes (revised).** `0118` Frage 312 A, criterion 14 and Out of scope hold unchanged:
nothing is written to the controller. What changes is `0132` criterion 12's "the restart sends the job's own lines from
the entry": after a reference confirm the lines from the entry are the job's lines with X and Y written in the live
frame (same count, same order). The user origin (`0118` criterion 29) is untouched: it stays on the page and is baked
into the text; the shift works in the text's coordinates.

**Stored.** `Entry.run_offset`, `Entry.turn` (optional, `STORED_FORMAT` 1, X12) and `ListEntry.reference`; no
project-file change for this section.

**Added 2026-12-22 (slice 2: `run_offset` and its fallback).**
- The held job takes `run_offset` (the live work offset) at its first Start. A continue carries the entry's value into
  the held job unchanged and never fixes it again, so criterion 26's "measured from the original point" holds over any
  number of interruptions. `interrupt` and the crash write (`Machine::stored_at`) carry it into the entry.
- **Fallback.** An entry without `run_offset` (stored by a slice-1 connector) uses `StopPoint.work_offset` X and Y. For
  a run never shifted that is the offset it ran with: Curvyo's own jobs write `G10 L20` only on Z, inside a change
  span. The continue then fixes that value as the held job's `run_offset`.
- `turn` without `run_offset` cannot occur: both arrive in slice 2.
- An entry with neither (no `stop`) gets no reference point. The existing cause "No position from the machine" stays;
  nothing else changes for it.

**Added 2026-12-23 (slice 2 review).**
- **Unknown start.** When the text gives no position before the first burning move (it burns from its first moving
  line), the reference is the **end** of that move; the entry's own place only when nothing burns.
- **Cause.** A changed work offset is never a `restart_cause` (criterion 11); the connector still refuses a press
  without the confirm with "Work offset changed", so an older app stays safe. Exception: an entry that runs in a
  work system other than G54 keeps the cause and has no step (the controller reports G54 after a Stop; the entry
  writes the job's system).
- **No shift stored.** A shift within 0.01 mm is sent as the text is and `Entry.turn` stays `None`.
- **Row.** `ListEntry.run_offset` (optional) carries the offset the job ran with, fallback applied.
- **Older connector.** An older connector ignores `references`, so task 22 offers the laser reference step only when
  the row carries `reference`.
- **G92.** A `G92` (any form) from the entry on refuses a shifted continue, as X12 says.

**Added 2026-12-22 (slice 2: the reference marker is its own draw item, not the target ring).**
- **Draw helper.** `curvyo-render-core` gains `job_reference_marker(at, view, accent)` beside `target_ring` and
  `head_ring`, in the look of ux-notes section 6: a 12 px ring, two crossing 20 px lines with a 4 px centre gap, and a
  4 px white casing.
- **Session state.** `curvyo-editor-wasm` gains the module `session/output/job_reference_markers.rs` (doc: "places
  the Continue job's reference markers on the active page"). It holds `output.job_reference_markers`: one or two
  markers, each with its number and whether it is the next to confirm. Its calls are
  `set_job_reference_markers(work_xy, next)`, `clear_job_reference_markers()` and `job_reference_marker_labels()`
  (names: X9, 2026-12-22). The labels are screen-px anchors that the host draws as text ("Reference point",
  "Reference 1", "Reference 2"), the `print_and_cut_labels` pattern.
- **One placement.** The work-XY-to-page placement in `set_focus_ring` (the CNC branch `cnc_frame_head_place`, then
  the laser `focus_job` branch) moves into one function, `job_point_place`. The entry ring, the reference markers and
  the drag (X18) all use it, so they agree by construction.
- **Draw order.** `frame_head_overlay` draws the reference markers first, then the rings, then the head ring. A marker
  that coincides with the entry lies under the entry ring.
- Focus point keeps `focus_ring`; the flow's entry ring gets its own field (X18).

## X12. Two reference points: shift and turn by rewriting the rest of the text (customer 2026-12-17, Frage 6v2g B)

The customer (2026-12-17): "We need rotation too. That is what happens in practice. Probably two points then. Best if
they are offered by default, made into the workpiece with some tool, for laser and CNC, if possible. Otherwise one
simply has to measure again." This moves X11's Later "two-point version" into the story and ends its limit "no
rotation" for every entry that has two points.

**One mechanism, two sources (the scope the customer has seen).** An entry has two **reference points**, fixed as
machine XY when the job first starts. After an interruption the operator drives to both and confirms each; Curvyo
computes shift and turn (X13); nothing after that cares where the points came from.
- Source 1, **the job makes them** (X14): a laser always; a mill with its first tool when that tool is pointed or flat.
- Source 2, **the operator makes them** (X15): marks the workpiece by hand and presses once per point before Start;
  also the way when the job cannot make marks (a ball nose first, marks off, a foreign file).
- Neither: X11's one point, shift only (laser), and the mill's Set work zero here (slice 2). This is the customer's
  "otherwise one simply has to measure again".
- Left out on purpose (customer scope): an own marking tool with a change, free mark shapes, more than two points.

**Where the transform happens: options.**

| Option | Why it won or lost |
|---|---|
| **A. The connector rewrites each line from the entry as it streams (chosen)** | Works for foreign files and jobs sent by another client; line for line, so the acknowledged line, `entry_points`, the job map and `restart_line` keep their numbers; one gate; restart stays on dialect text (bkdk K4). |
| B. The app regenerates and resubmits the remainder | Needs the document open and unchanged since the send; foreign files and other clients' jobs get nothing; regenerated lines renumber, so every stored line index would need a remap; a second upload of the job. |
| C. The controller rotates (`G68`) | Only the four GRBL-family dialects send (`can_send`: `grbl`, `grblm3`, `grblhal`, `grblstm`); the other 8 never reach Continue job. GRBL 1.1 has no `G68`, so at least three of the four need A anyway. |
| D. Shift as X11's `G10 L2`, turn in the text | Two mechanisms for one map, an EEPROM write and its restore, Frage 312 A broken. Folded into A (X11 revised). |

**Decision.**
- New module `curvyo-connector-core/src/turn.rs` ("writes the X and Y words of one G-code line in a turned and shifted
  frame"): a rigid map `Rigid { turn: Turn, shift: [Millimetres; 2] }` and one function from a line and the tracked
  modal state to one line, or a cause. One line in, one line out, never more or fewer.
- **Rules.** `G90` moves: X and Y mapped; a missing X or Y is filled from the tracked position, so `G1 X10` becomes
  `G1 X.. Y..`. `G91` moves: X and Y turned as a vector, not shifted. Arcs in `G17`: `I`, `J` turned as vectors (GRBL
  knows only incremental `I`/`J`), `R` copied, direction unchanged (a turn is not a mirror). Canned cycle positions
  (`G81`, `G83`) as moves; their `R` and `Z` copied. Z, `F`, `S`, `M` and every other word copied. `G53` lines are
  copied unchanged (machine coordinates: a change plan's change position and route must not turn). Nothing else is
  exempt: inside a change span the work-coordinate moves (`Approach::Work`, the plate on the stock in scenario D, and
  `return_to_cut`) turn with the workpiece, and the span's other words carry no X or Y (`G91 G38.2 Z`, `G10 L20 P0 Z`;
  read in `curvyo-cnc-core/src/gcode/setup_change.rs`, `manual_change.rs`). Numbers out: 3 decimals in `G21`, 4 in
  `G20`, no spaces. Every turned line passes `gcode_line`'s checks again (79 characters: a filled-in Y can overflow).
- **The connector's own travel to the entry goes through the same map.** `restart::entry` (laser: laser off, `G0 X Y`)
  and PR 719's `mill_entry` (travel above the entry, then the descent at feed) write the entry's XY target from the
  text frame; it is written turned, and the fill-in tracker starts at the turned entry. Otherwise the first `G1` after
  the entry would run from the old place to the turned point: a burned stroke across the work, or a diagonal cut at
  depth. `mill_entry`'s `G53 G0 Z` retract is unchanged.
- **Causes (no Start, the line named):** a line from the entry that cannot be turned: an arc in `G18`/`G19`; `G92`;
  `G10`, `G28` or `G30` with X or Y; a turned line over 79 characters. Curvyo writes none of these in X or Y, so only
  foreign files meet them. And, when the machine's travel is known (homed, `$130`/`$131` read), a turned remainder
  that leaves it ("The turned job leaves the travel on X", the axis named): a soft-limit alarm in the middle of a burn
  ruins the piece. Everything else is permitted.
- **Stored.** `Entry.run_offset` (the work offset at the job's first Start), `Entry.references` (X14, X15) and
  `Entry.turn: Rigid` (the machine-frame map of the last reference confirm). A second interruption keeps `turn`; a
  continue with "Workpiece in place" applies it again (the controller does not carry it); a new confirm **replaces** it,
  computed again from the original points, never stacked on the old map. `ListEntry` gains optional `references:
  [[x, y]; 2]` (work XY in the text frame, for the two markers, placed as X2) beside X11's `reference`.
- **The text frame.** For a text point `w` (work XY as written) the connector writes `M(w + run_offset) − live_offset`,
  `M` the machine-frame map. So an offset somebody changed since, and a laser without homing after a reset, are
  absorbed (X11 rule a).
- **The head ring.** While a turned job runs, `Status.position` is in the live frame and the canvas in the text frame;
  `ListEntry` and the job block carry `turn`, and the app draws the head ring through its inverse (`turn.rs` gives
  both directions).
- **bkdk.** Restart stays on dialect text (K4). When bkdk's typed program lands, the map becomes a pass over its move
  blocks before translation and `turn.rs` goes with `modal` (as X3 says for `modal`). Nothing typed is built here.

**Laser raster (Proposal: turn at any angle, no refusal; customer: permit over refuse).**
- Turned scan rows become two-axis `G1` moves. Curvyo already writes those: a fill or raster with a scan angle
  (`ScanAngle`, -90 to 90°; golden `engrave_crosshatch_scan_angle.gcode`), so it is a supported output, not a new risk.
- Bytes: the laser writer already writes X and Y on every line (`raster_atkinson.gcode`), so a turned raster line is
  about as long as before; the serial stream is not slower.
- Speed: GRBL limits a two-axis block's acceleration so neither axis exceeds its own; at a small angle the slower axis
  barely takes part, at large angles a row reaches its speed later. Overscan was sized for X alone, so row ends may run
  slower; under `M4` (laser mode, as Curvyo's raster writes) power follows speed, so the darkness stays even.
- Quality: at a small angle Y moves in single steps along a row (one step every few mm at 1°), a stair far below the
  row interval. Rows burned before the stop stay at the old angle, the rest follows the workpiece.

## X13. The two-point map, its units and tolerances

**Inputs.** `P1`, `P2`: the reference points in machine XY as fixed at the job's start (X14, X15). `Q1`, `Q2`: the
head's machine XY at each confirm, taken from a status that reads Idle; while the machine moves (a jog reports Idle
only when it ends) the confirm is greyed "Machine is moving", as ADR 0081 decision 8's Take head position. At Start the
connector checks the head is still within 0.01 mm of `Q2` (X11 step 1); `Q1` rests on that Idle status and is logged
as given. A small error in `Q1` is the operator's jog precision; a large one is caught by `MATCH`.

**Computation (`turn.rs`).** `a = P2 − P1`, `b = Q2 − Q1`.
1. `|a| < MIN_SPREAD` (10 mm, Proposal): no turn, the entry falls back to one point (X11). Marks made by the job are
   placed so this never happens (X14); a hand pair this close is refused when set (X15).
2. `| |b| − |a| | > MATCH` (0.5 mm, Proposal; the default tolerance of ADR 0081's measures): a **named cause**, both
   confirms cleared: "The points are 1.20 mm further apart than the marks" (or "closer together"). Either the
   workpiece did not only move (bent, cut free, wrong piece) or a wrong mark was hit; Curvyo cannot tell which point
   is wrong, so both are taken again.
3. Turn: `cos = a·b / (|a||b|)`, `sin = a×b / (|a||b|)`; no `atan2` in the map, so it is the same on every target
   (`sqrt` is correctly rounded). Shift: the midpoints meet, `t = (Q1 + Q2)/2 − R (P1 + P2)/2`, which spreads the jog
   error over both points instead of putting it all on one.
4. One point (X11's fallback) is the same map with `R` the identity and `t = Q − P`.

**Units.** `Millimetres` (exists in `curvyo-connector-core`) for every coordinate; `Turn { cos, sin }` a new newtype
whose constructor accepts only `|cos² + sin² − 1| ≤ 1e-12`; degrees exist only for display and the log
(`atan2`, in the app and in `admin.log`). `turn.rs` has no `curvyo-geometry-core` edge: the crate moves to its own
repository (72h7) and `fit_similarity` (ADR 0081) fits a similarity with a scale, which is not what is wanted here.
`curvyo-editor-wasm` already depends on `curvyo-connector-core` and calls the same function for the bar's angle and
shift, so the bar and the connector agree by construction.

**Tolerances (explicit constants in `turn.rs`).** `SAME` 0.01 mm (head unmoved, X11); `MATCH` 0.5 mm; `MIN_SPREAD`
10 mm; output rounding 0.001 mm (`G21`) or 0.0001 in (`G20`). A turn below 0.01 mm of movement at the farthest
reference point and a shift below 0.01 mm send the text unturned.

## X14. Marks made by the job (slices 7 and 8)

**Where it lives (options).**

| Option | Why it won or lost |
|---|---|
| **A. A page output register, `reference_marks`, read by the family's job builder (chosen)** | Two positions and a switch belong to the page that makes the job, as Start and the user origin do (ADR 0065 §1). An older build ignores it and makes no marks; everything else burns and cuts right, so the level is `Optional`. The generators stay in Curvyo (bkdk). |
| B. A leaf kind, as ADR 0081's `registration_mark` | That mark never burns; this one always does. A design object can be styled, copied, grouped, deleted and exported; it needs an `ObjectSnapshot` arm everywhere and a higher level. Nothing of that is wanted. |
| C. A machine or job setting outside the document | The positions belong to the design on the page (onto waste), not to the machine; lost on another machine profile. |

**Decision.**
- Register `reference_marks` on the page's manufacturing node (laser: beside Start and the user origin, ADR 0065;
  mill: the CNC page's node). Values: absent = **off**; `{"on": true}` = on at the default positions;
  `{"on": true, "at": [[x, y], [x, y]]}` = moved by the operator (page mm). Switching off removes the key (dqvc rule
  3: a key is written only when it differs from what a missing key reads as).
- Features `laser.reference_marks` v1 and `cnc.reference_marks` v1, level `Optional`, `used` true when the register is
  present; goldens `curvyo-document-core/tests/fixtures/laser_reference_marks_v1.curvyo` and
  `cnc_reference_marks_v1.curvyo`, each with the test that an older reading (key removed) opens it.
- **"On by default" (Frage 6v2g B) covers exactly** every laser and mill page this build creates: a new document, a
  new page, a page an import creates. It does **not** cover pages of documents saved before (opened, recovered, joined
  by sync): they stay off until the operator switches them on, so their jobs, the 97 CNC goldens, the laser goldens and
  criterion 6's byte golden are unchanged (Proposal: "absent = on" would change the output of every saved project
  without a word). Foreign G-code sent as it is and jobs from an older app have no marks; they use X15 or the fallback.
- **Which outputs carry them:** the laser's G-code writers (GRBL, grblHAL) and the CNC dialects with Send
  (`can_send`), in a sent job and in an exported file of the same dialect (the same text). Not LightBurn `lbrn2`, the
  laser add-on writers or a CNC dialect without Send: no Curvyo connector continues those jobs.
- **Default positions** (computed at job build when `at` is absent; Proposal): the job's bounds on that page (all it
  burns or cuts, in work XY); one mark beyond the lower-left corner and one beyond the upper-right, each moved out
  diagonally by a gap (laser 5 mm; mill the first tool's radius plus 2 mm), so no default mark lies on the work.
  - Laser: clamped inside the bed by the mark's half size.
  - Mill: inside `Stock.region` inset by the tool radius, outside every `keep_out` zone and outside the toolpath
    bounds grown by the tool radius (so no later operation, a Face included, cuts a default mark away). A corner with
    no such place gives **no marks at all** (both or none); the page says why (ux-engineer).
  - The two default marks are at least 14 mm apart, above `MIN_SPREAD`.
  - The operator moves either onto waste on the canvas (one undo step, "Move reference mark"); a moved mark is the
    operator's choice and is not checked against the work (permit over refuse), only kept inside the work area and
    `MIN_SPREAD` from the other mark.
  - **Frame** traces the job's box **including** the marks (they are job content and will be burned or cut), and the
    job's time counts them.
- **Geometry (Proposal).**
  - Laser: a cross of two 6 mm lines through the position, one pass, at the speed and power of the job's operation
    with the least energy (lowest power per speed; an image counts with its highest power), so a Cut never punches a
    hole for a mark. Air as that operation.
  - Mill: one spot, a plunge of 0.3 mm below Z 0 at the first tool's plunge feed and the first operation's spindle
    speed, from and back to the job's safe height. The first tool's `ToolKind` decides (`curvyo-cnc-core/src/tool_kind.rs`):
    `VBit` and `Drill` are **pointed** (a tip centres the spot and the eye), `Flat` is **flat** (a round flat-bottomed
    spot whose centre is aimed by eye), `Ball` makes **no marks** (customer: "a ball nose is nonsense"). No other tool,
    no tool change for marks.
- **Order.** Marks run first, mark 1 then mark 2: on a laser after the preamble (`M4 S0`) and before the first
  operation; on a mill after the first tool's start (spindle on, any start change or probe) and before the first cut.
- **To the connector.** `JobMap` (X1) gains optional `references: [[x, y]; 2]` (work XY, text frame) and `marks:
  [first_line, last_line]`; `SubmitJobMap` is now sent for a laser job too when it has marks (no operations: X2's laser
  rule is unchanged). At the job's first Start the connector fixes `Entry.references` (machine XY: work XY plus the
  live offset) and `Entry.run_offset`.
- **No marks** when the page's Start is Head position (a `G91` job is not continued: "Starts at the head position").
- **A stop before the marks are done** has no reference points from the job: the marks count only when X2's **ceiling**
  (`restart_line`) lies after `marks.last`, not the acknowledged line, because acknowledged lines can still sit in
  GRBL's planner and mark 2 may be half burned. The entry then falls back (X11); the marks burn again with the job, which is harmless for a cross and a spot. On a mill
  no released point lies inside the marks (they are not pass starts, X2).

**Added 2026-12-22 (slice 7: `SubmitJobMap` for a laser job).** Today `submit_map` refuses every job whose mode is not
`Spindle` (`machine/job_map.rs`). `JobMap::fits` checks only pass lines, and passes an empty `operations`.
- **The map.** `JobMap` gains optional `references: [[x, y]; 2]` and `marks: [first, last]`. `operations` stays a
  required field, `[]` for a laser, so an older connector still parses the message.
- **`fits(lines, mode)`.** The mode comes from the held job, or from the entry's `shape()` in `adopt`. It checks:
  - `references` and `marks` come both or neither;
  - `1 ≤ first ≤ last ≤ lines`;
  - the two references are finite and at least `MIN_SPREAD` apart;
  - a spindle map is checked as today, and with marks, `last` lies before the first pass;
  - a laser map has no operations and has marks.
  Anything else is `Malformed`, with the cause in words.
- **`submit_map`** takes `Spindle` and `Laser`. `Plan::of` is unchanged: `Source.mill` still gates the pass starts, so
  a laser map gives references only. X2's laser rule and criterion 6's byte golden hold.
- **App side.** The laser writer returns the marks' line span and centres beside the text (as the CNC write returns
  `move_lines`). `curvyo-editor-wasm` builds the laser `JobMap` into `SendJob.map`, whose doc widens from "a CNC job".
  `curvyo-app/src/connector_send.rs` already sends any map and ignores the answer; it is unchanged.
- **Older connectors and files.** A slice-1 connector answers `Malformed`, not `UnknownType`. That is harmless: the
  marks burn, and the entry falls back to one point (X11, criterion 34). An exported file carries the marks but no map,
  so it takes the same fallback, or X15.

**Added 2026-12-22 (slice 8: a CNC page without stock).** The stock is optional on a CNC page: `5mrn` makes it from a
shape the operator converts, and the session holds `stock: Option<Stock>`. A new mill page has none.
**Decision: Frage ftcn A** (below; answered by the customer 2026-12-22), read from criterion 39's "no place for both marks (inside the stock ...)".
It went to the customer because it narrows "on by default" (Frage 6v2g B) on most new mill pages; he answered A on 2026-12-22:
- **No stock and no moved position (`at`):** the page makes no marks. The switch stays on, and the page says why: "No
  marks: no stock on the page" (the ux-engineer words it beside "no room beside the work"). Marks come as soon as a
  shape is converted to stock. Hand points (X15) work as always.
- **A moved pair** (`at` present, kept from when a stock existed) is cut as any moved mark: the operator's choice,
  checked only against the work area and `MIN_SPREAD` (above).
- *Rejected:* default positions beside the grown toolpath box without a stock, as on a laser. A spot could land beyond
  the board's edge (nothing to aim at), or in a clamp not drawn as a keep-out zone. Curvyo does not cut where it does
  not know there is material.
- **Consequence for "on by default" (Frage 6v2g B):** a mill page gets marks only once it has a stock.
- **Where.** The positions come from a pure function in `curvyo-cnc-core/src/job_reference_marks.rs`. The caller in
  `curvyo-editor-wasm/src/session/cnc/` feeds it the stock region, the keep-out zones and the toolpath bounds. The
  G-code writers get only `StockTop`, and the core stays free of the session (`CLAUDE.md` §6).

## X15. Marks set by hand (slice 6)

- Before the job's first Start, with the entry held or waiting in the list, an owner and the controller Idle, the
  operator jogs onto a mark he made and presses **Set reference 1** or **2** (place: ux-engineer). New message
  `SetJobReference { job_id, index }`, owner only; the connector takes the **live machine XY itself** (no number from
  the app: one gate) and stores it in `Entry.references` (`STORED_FORMAT` 1). A second press on the same index
  overwrites it.
- Refused, in words: after the job started ("The job has started"); within `MIN_SPREAD` of the other point ("Too
  close to reference 1"); not Idle (the existing state causes).
- A pair set by hand **replaces** the job's own marks for that entry (the operator set them on purpose, Proposal).
- Machine XY is the physical truth while the machine keeps its frame, so a work zero set again between the press and
  Start changes nothing; a machine without homing that resets later is absorbed by the two-point map (X13).
- **Logged:** one `admin.log` line `job-reference` per press: owner, job, index, machine XY, work XY. The two points and
  their source (`marks` or `hand`) go into the `continue-job` line with the confirms (X4).
- An older connector answers `UnknownType`; the app then offers no hand points and Continue job falls back to X11.

## X16. The mill: Z, and one step for X and Y (slice 8)

- A turn is about the Z axis: Z words are copied (X12), so the Z reference is untouched by the map. A mill keeps **Set work
  zero here** and **Zero Z** for Z.
- **Decision: laser and mill share one step for X and Y.** On a mill entry with two reference points the Workpiece
  step shows the laser's done form ("Workpiece in place", **Workpiece moved**); Workpiece moved opens the same
  two-point step. A Z offset written in the Jog tab while that step is open is the new Z reference and does not ask
  "Workpiece is set up" (the rule of X6 and UX X25, extended) and clears no confirm. An X or Y offset write in that time
  clears both confirms (spec criterion 28), although the text frame would absorb it at Start: only a write the flow
  itself makes is absorbed without a new confirm.
- **Without reference points** (a ball nose first, marks off and none set by hand, a foreign file) a mill keeps slice 2
  unchanged: Set work zero here and **Workpiece is set up**, shift only ("measure again"). "Workpiece is set up" also
  stays for an offset changed without a press on Workpiece moved.
- Change-plan machine positions (`G53`) never turn (X12), so a planned change after the entry goes to the same place
  on the machine.
- **Z with a pair (review 2026-12-23).** The app and the connector share one rule: a Z change asks like X and Y until
  Workpiece moved was pressed; from then on it is set again at the machine and the connector takes it with both confirms
  only. On a sensor job (the length is inside the offset) Z stays the owner's and is refused with the pair too. A pair's
  open step that opens by itself offers Workpiece is set up (shift by the new zero; revised 2026-12-24: not on an entry that holds a turn, which refuses it) and Workpiece
  moved. A later stop of a turned mill applies the stored turn again with no confirm, as a laser does.

## X17. Slices 6 to 8, each reversible and tryable end to end

Added after slice 5; slices 1 to 5 keep their content (slice 2 only changes how the shift is made, X11).
- **Slice 6, hand-set points on a laser:** X12, X13, X15; `turn.rs` with the turn; criteria 27 to 34. Try: mark two
  crosses by hand, set both, start a vector job, stop, turn the board, Continue job, Workpiece moved, two confirms,
  Continue. Revert: back to one point.
- **Slice 7, marks made by a laser job:** X14 (laser half, `laser.reference_marks`, `JobMap` for lasers); criteria 35
  to 38. Revert: no marks; a file with the register still opens everywhere (`Optional`).
- **Slice 8, the mill:** X14 (mill half, `cnc.reference_marks`), X15 on a mill, X16; criteria 39 to 41. Revert: a mill
  keeps slice 2's step.

## X18. Slice 5: the entry marker as a handle (2026-12-22)

**The gap.** The entry ring is the Focus point's target ring (`output.focus_ring`, plan.md slice 1). It is a draw item
without a hit test, and nothing said how a drag maps to an entry point.

**Decision (Proposal).**
- **No page-to-work inverse and no hit test in Rust.** `curvyo-editor-wasm` gains `place_job_points(work_xy) ->
  page_xy` over `job_point_place` (X11 note). The app places every `entry_points[].at` once per list change.
  - A point the page cannot place (another page, Start is Head position) is no target.
  - With no entry marker on the canvas there is no drag; Earlier and Later stay.
- **The entry ring gets its own field.** `output.entry_ring` is set by `set_entry_ring` and drawn with `target_ring`
  as today. This reverses plan.md's slice-1 sharing with Focus point (Proposal): opening Focus point while the flow is
  open no longer takes the handle away. `frame_head_shown` counts the field.
- **Hit test and snap in the frontend** (app state, X2, X4).
  - The canvas already turns a press into document mm for a mode (`focusMode.press`). The Continue flow gets the same
    path with down, move, up and Escape.
  - A press within 16 CSS px of the entry ring's page position starts the drag: the design system's "Handle hit-test
    radius", screen-space at any zoom, as every other canvas handle (lead's decision 2026-12-22, ux-notes X45).
  - `snapEntry(placed, pointer)` is a pure function in `frontend/src/lib/continueFlow.ts`. It picks the nearest placed
    point among `entry_points`; index 0 is the proposal, so all of them lie at or before it. Placed points within
    0.01 mm of each other resolve to the lowest index, which is the latest pass (the list is newest first, X2).
  - The result is the same index that Earlier and Later move. Escape restores the index the drag began with. There is
    no History step.
- **Reach.** The drag reaches the points the connector lists, the same as Earlier: at most 100 of the current
  operation and the first of each earlier one (`MAX_CURRENT_POINTS`).
- Nothing changes in the connector, on the wire or in a stored format.
- **Criterion 24's layers.** Presses are app state, counted in the frontend flow tests. The `JobList` and `Status` those
  tests feed in are the messages the virtual GRBL cases of `curvyo-connector-io/tests/grbl_continue_x0k2.rs` produce,
  kept as JSON fixtures. Those cases check the connector half: released points, refusals and the lines sent. "Tested
  on the virtual GRBL" means both halves of one case.
  - *Amendment 2026-12-23 (slice 5 review).* The golden `curvyo-connector-core/tests/fixtures/messages/job_list_continue_points.json`
    is the mill row of the press counts (`frontend/tests/continue_presses_x0k2.test.ts`). The connector has no dump of the
    other rows, so the rest are hand-made in the wire's shape. The named scenarios and their connector halves: "reset with
    Home" and "no limit switches" in `grbl_no_home_x0k2.rs`; "moved workpiece" in `grbl_workpiece_x0k2.rs`; "New tool" and
    the earlier passes in `grbl_continue_x0k2.rs`. "Nothing changed" (laser and mill) has no case of its own. "Tested on the
    virtual GRBL" therefore means: the connector half is a named case, the frontend half counts presses on the golden
    row or a hand-made row of the same shape. Open for the lead: a dump of those rows.
  - *Amendment 2026-12-23.* The snap lives in `frontend/src/lib/continueDrag.ts`, not `lib/continueFlow.ts` (X9 table and
    here): `continueFlow.ts` imports React, and the pure file loads in the tests. "The same XY" is the 0.01 mm of
    `SAME_XY_MM` between places, measured from the nearest point.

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
12. C25, C26 (revised 2026-12-17 with X12): the shift is made by rewriting the text, not by `G10 L2`; nothing is
    restored because nothing was written. C14's "rotation is not corrected" holds only for the one-point fallback.
13. C14 gains "Workpiece moved" as Start's greyed cause (`ux-notes.md` 17.1); C16 gains the stop-at-a-tool-change
    opening state (17.2); C17 gains "Z not set since the stop" (17.3, X7). Applied in the spec.
14. C20 (2026-12-22): "not at all after a connector crash ... with an unchanged position" holds when the head stands
    where it was stored, and not at machine zero (X8 revised). A crash during a run leaves the head elsewhere, so it
    asks, as after a reset. Answered A by the customer on 2026-12-22 (Frage vqt3); C20 carries the dated amendment.
15. C39 (2026-12-22): a page without stock makes no marks, and the page says "no stock on the page" (X14 note; Frage
    ftcn A, answered 2026-12-22). The spec's "Answered questions" names Frage ftcn, and C39 carries the dated amendment.
16. C21 (2026-12-22): "the job's safe height, else the highest Z of the rapids before the entry" is one value. The
    job map carries no safe height, and the highest rapid Z before the entry is the safe height in Curvyo's jobs (X8).

## Frage 7jw6 (X0K2-LASER-ZERO): How does a laser job continue after the workpiece moved?

**Answered B** (customer 2026-12-17, against the recommendation); designed in X11. The means "writes the shifted
`G54`" was revised the same day: the connector shifts (and with two points turns) the text instead (X11, X12,
Proposal).

A laser text has the user origin built in and Curvyo never writes `G54` for it, so "Set work zero here at the same
point" puts the burn off by the user origin unless `G54`'s zero was itself on the workpiece.
- A. A laser continues only when the workpiece did not move: the Workpiece step asks "Workpiece has not moved"
  (confirm), and a changed `G54` is refused as today. **Recommendation.**
- B. The flow shows a reference point of the job on the canvas (its start corner); the operator jogs the laser to it
  on the workpiece and Curvyo writes the shifted `G54`. More work, its own slice, precise only to the jog.
- C. As written (Set work zero here at the same point). Right only for jobs whose `G54` zero lies on the workpiece.

Default if unanswered: A.

## Frage ftcn (X0K2-NOSTOCK): Where do a mill's reference marks go on a page without stock?

Asked 2026-12-22. **Answered A by the customer on 2026-12-22.** A CNC page has a stock only after the operator converts a shape into it
(`5mrn`), so a new mill page has none. Criterion 39 places the default marks inside the stock, outside the keep-out
zones and beside the toolpaths. Without a stock, Curvyo does not know where the board is.
- A. Without a stock the page makes no marks. The switch stays on, the page says "No marks: no stock on the page", and
  the marks come as soon as a shape is converted to stock. Hand points (criterion 27) work as always. Nothing is cut
  where Curvyo does not know there is material, but "on by default" shows marks on a new mill page only after a stock
  is drawn. **Recommendation.**
- B. Without a stock the marks go beside the toolpaths, as on a laser: diagonally beyond the toolpath box grown by the
  tool radius, outside the keep-out zones, inside the travel. Every new mill page has marks, but a spot can land
  beyond the board's edge (nothing to aim at) or in a clamp that is not drawn as a keep-out zone.
- C. A new mill page gets a default stock (for example the page's size at 10 mm), so the marks of criterion 39 always
  have a place. This changes `5mrn` (a stock only from a converted shape), so it is a scope change.

Answered A (customer 2026-12-22).

## Risks

- `modal` accepting `G53` and the probe words: a wrong "unknown" rule would enter at a wrong Z. Mitigated by "Z known"
  for a mill point and a golden per change scenario on the virtual GRBL.
- `entry_points` makes `JobList` larger for jobs with many passes (a mill entry with a map has many, every other
  interrupted entry one).
- The canvas marker needs the job's document open; a job sent by another client shows the number only (UX).
- PR 719 is untried on a real mill; slice 1 rests on its sequence.
- `turn.rs` rewrites what the machine runs: a wrong fill-in of a missing axis or a wrong `I`/`J` turn burns or cuts at
  a wrong place. Mitigated by a table test per word kind, a turned remainder checked on the virtual GRBL point for
  point against the map, and `G53`/change spans copied unchanged (golden with a planned change after the entry).
- Reference marks on by default burn or cut two marks into new work the operator did not place; on a finished
  one-off they are damage. Accepted with Frage 6v2g B (switched off by the operator); existing documents stay off (X14).
- A hand mark pressed slightly off, or a burned cross aimed by eye, limits the turn's precision to the jog; the
  distance check (0.5 mm) catches a wrong mark, not a sloppy one.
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
- Whether grblHAL has `G68` (not checked; X12 does not rely on it, GRBL 1.1 has none).
- That the connector reads the travel (`$130`, `$131`) for every supported build, for X12's travel cause.
- That every remainder Curvyo writes stays within 79 characters per line after a filled-in Y (believed from the
  goldens, which write X and Y on every move already).
- How far overscan falls short on a turned raster row on a machine whose Y accelerates much slower than X (X12).
- That a 0.3 mm spot of a `Flat` tool and a 6 mm cross at the least-energy operation are visible enough to aim at on
  every material (customer's "a flat one would do").
- Where `Stock.region`, `keep_out` and the toolpath bounds are all available at the mill's job build for X14's default
  positions (only the types were read).
- That `MovePath` can reach a stored sensor or plate position outside a hold for scenario C (`3q0n` description fields).
- That the laser text's first firing move is found by the `modal` tracker for every laser writer (vector, raster with
  `M4` and `S` changes, fill) and for foreign files.
- That real GRBL and grblHAL report `WCO` with the tool length offset in Z, as the virtual GRBL does (X7 note of
  2026-12-22).
- That no supported firmware keeps its machine position through power-up or a hard reset, and that identify's soft
  reset during a drain gives `ALARM:3` on every supported build (X8, revised 2026-12-22).
- That every supported build refuses `$H` with `$22=0`, so `homed` never turns true there (X8's home gate).

## Notes of 2026-12-23 (slice 6, "Where the code differs")

- **X15/X39:** `ListEntry.references` holds machine XY as the head stood, not work XY; the markers derive work XY as
  `P - run_offset`.
- **X13:** the preview map (`pairMap`, `headRing.ts`) is TypeScript, not wasm; the connector checks everything again at Start
  with the same words, so a disagreement can only show as a refusal.
- **X13:** a turn whose farther point moves 0.01 mm or less is dropped and the map is a plain shift (Proposal).
- **X12:** the travel check also covers a plain shift and runs on a homed machine only (`homed`); `R` arcs are checked at their
  end points (technical debt).
- **X12:** the refusal reads "Cannot shift line n: word" for a plain shift and "Cannot turn line n: word" for a turn. A
  `G55` to `G59` word in the remainder, or an entry in one of them, is refused with that word: the map is measured in G54.
- **X13:** reference points closer than 10 mm are refused ("Too close to reference n") instead of falling back to one point.
- **X15:** `SetJobReference` is an owner's message in the machine itself, whatever the start rule.
- **X11/X33 (superseded 2026-12-24: a turned entry refuses a confirm that cannot see a turn, see the notes of 2026-12-24):** one confirmed point on an entry that holds a turn replaces the turn by a plain shift (the stored turn is
  dropped and the rest of the job burns unturned). Keeping the angle (t = Q - R P) is a later slice.
- **X33:** a stop before the entry line returns the entry with the confirmed turn (the next Continue applies it again); a
  stored turn or reference that does not parse drops that job (`job-dropped`, "turn unreadable"), the others load.

## Notes of 2026-12-23 (slice 7, laser marks)

- **X14:** the register `reference_marks` stores a moved pair as `at_um`, page µm (page origin top-left), like `user_origin_um`,
  not page mm as the decision above wrote; the view's `referenceMarks.at` is page mm.
- **X14/X15:** the entry's references from the marks are computed when the list is shown and when a continue applies them
  (`entry_references`), not fixed at the first Start. A single hand point is dropped when the job made marks and the line lies
  after the last of them; the `continue-job` line says `references marks` or `references hand`.
- **X14:** the least distance between the marks is 10.01 mm in laser-core (the connector's 10 mm plus 10 µm for its float
  check), so a pair the page accepts is never `Malformed` there (Proposal).
- **X14:** `JobMap::fits(lines, None)` is false; callers name plain G-code without a mode as Laser first (`effective_mode`),
  for a held job as for a stored entry.
- **X14:** the crosses burn before any block's Z offset runs; on a motorised Z axis they burn at the Z the preamble left.
- **X14 (Proposal):** when the pair cannot keep 10 mm inside the bed, no marks are made and the page says "No marks: no room
  beside the work" (Frage spka A; the customer has not answered).

## Notes of 2026-12-23 (slice 8, mill marks)

- **X14:** the spots are `MoveKind::Mark` moves (a 0.3 mm plunge between two rapids, after the first rapid) with a `JobMarks`
  span (`first`, `last`, centres) on `CncJob`, not a pure line span: the writer, the frame, the planner and the pass starts need to
  tell them from a cut. They are added by `with_marks` after the cut cache, with their own `MarkedRun` cache in the session.
- **X14:** a moved pair is stored as `at_um`, page um (Y down), like the laser's; the least distance is 10.01 mm.
- **X14 (Proposal):** a default spot keeps radius + 2 mm from every keep-out and both lie in the stock inset by the radius;
  the reasons are checked ball nose, no stock, no room (Frage ftcn A: no stock, no marks).
- **X16:** a mill with two reference points takes two confirms like a laser and ignores a change of the offset's Z (the Jog tab's
  Z write is the new Z reference); X and Y are absorbed by the map. A mill with one point or none keeps its "Workpiece is set up".

## Notes of 2026-12-24 (architect, whole-branch review of the motion paths)

Read at `955980ce5` (x0k2 slices 2 to 8, cac8 slice 3). A wrong line sent to the machine is the worst outcome, so where the
connector cannot tell which frame the workpiece is in, it refuses rather than guesses.
- **X11/X12/X16, a stored turn: only two confirms replace it.**
  - On an entry that holds a turn, a confirm that cannot see a turn is refused with "The job is turned: confirm both
    reference points". That is a laser's one point, or a mill's Workpiece is set up.
  - This replaces the X11/X33 note of 2026-12-23 and the product owner's criterion 30 clarification (S2). Both dropped
    the turn, which put every line except the confirmed point off by the turn while the piece stayed turned.
  - The connector cannot tell whether the piece was squared again. A mill after a reset on `$22=0` reaches Workpiece is
    set up with the piece still turned.
  - The app already asks two points for a laser entry, so nothing changes there. A turned mill entry offers Workpiece
    in place and Workpiece moved, and no longer Workpiece is set up (ux-notes and X16 to follow).
  - Workpiece in place applies the stored turn again, as X12 says.
- **X12, the shift path refuses what the turn path refuses.**
  - `G55` to `G59` are refused in `shift_line` as in `turn_line`: the map is measured in G54.
  - Both rewriters refuse `G90.1`, because its absolute `I` and `J` are a point, not a vector.
  - Both refuse a `$J=` line with X or Y, because a jog bypasses the map.
  - Nothing else is newly refused: `G10 L20 P0 Z`, `G43` and the canned-cycle words stay allowed.
  - One mode tracker serves `turn_line`, `reach` and `shift_line`. Today `reach` keeps the position after a `G28` or `G30`
    without axes, where the writer forgets it, so the travel check walks another state than the one written.
- **X12, `G91` under a turn carries its rounding.** Each incremental vector is written as the difference of the rounded
  running sums, so N moves end within one output step of the map. Rounding each vector alone drifts: `G91 X0.1` turned
  1° gains 0.25 µm a step.
- **X13, the drop of a small turn is measured over the remainder.**
  - A turn is dropped only when it moves every corner of the remainder's reach by 0.01 mm or less.
  - Measuring at the farther reference point is not enough, because hand points 10 mm apart can sit inside a much larger
    job.
  - The app's preview (`pairMap`) does not have the reach. It shows the angle as computed, and the connector decides.
- **X15, hand points live in the frame they were set in.**
  - On a machine that homes, `SetJobReference` is refused with "Not homed" while the machine is not homed. Home brings
    the frame back.
  - On a machine that cannot home (`no_home()`), the hand points of a job that has not started are cleared by every
    break (`breaks`) and at a connector restore.
  - Otherwise P is in the frame before a reset and Q in the frame after it. The distance check still passes and the
    whole remainder is shifted wrong.
- **X13, `Q1` (may).** The connector may also check that `Q1` matches a position reported as Idle since the stop. It is
  not required: `MATCH` catches a stale `Q1` unless it lies at the same distance.
- **X13, the turn word on the page (ux-notes X34, criterion 30 as amended).**
  - The word reads `−det(J)·θ` counter-clockwise on screen. θ is the machine angle and J is the page's placement of
    work XY, from three `place_job_points` points: (0, 0), (1, 0) and (0, 1).
  - No new wasm function is needed.
  - `admin.log` keeps the machine angle.
- **Criterion 18 (U7).** No wire field. The amendment of 2026-12-23 (a mill job always shows the Tool step) is met as
  built; ux-notes 11 "Not shown ... a job without a tool" is the UX engineer's to align.
- **Criterion 20 (slice 4, architect 7 and UX 8).** As the product owner clarified on 2026-12-23.
  - `position()` keeps Frage 390 C's rule: unbroken, and the head where it stopped. The gate in `workpiece()` stays.
  - The steps show one after the other, and no `ListEntry` flag is added now.
  - If the customer wants both steps visible at once, the field is `ListEntry.position_unknown: bool`: optional, and
    absent when false (e7py decision 2).
- **Criterion 35 (slice 7 test, the `marks_on` line).** Not weakened. The default lives in the session, and the session
  test `c35_a_new_laser_page_has_the_marks_on_and_the_job_makes_them` goes through `add_page_of_kind`. The document-core
  test checks the feature's listing. The import's default (lbrn2) needs its own session test.
- **The head ring during a frame (X37).** Display only, no line is sent; it stays debt. The frame itself traces the
  page's unturned box while a turned continue waits.
