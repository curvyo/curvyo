# Plan for Continue job

Slice 1 only (criteria 1 to 10); slices 2 to 8 are not started. Branch `story/continue-job`. The work is
split in two dispatches: **Rust** (this plan's tasks 1 to 9) and **frontend** (tasks 10 to 12, later).

## Affected crates/modules
- `curvyo-cnc-core`: `gcode/pass_starts.rs` (new, pure).
- `curvyo-connector-core`: `job_map.rs` (new), `modal.rs` (scoped rebuild), `machine/entry_plan.rs` (new: released
  points), `machine/restart.rs` (`ContinueJob`), `machine/change.rs` (`SubmitJobMap`), `job_list/` (`Entry.map`,
  `Entry.change_plan`), `message.rs` (`SubmitJobMap`, `ContinueJob`, `ListEntry.entry_points`), `access.rs`,
  `codec.rs`, `change_guide/plan.rs` (`spans`).
- `curvyo-connector-io`: `admin_log.rs` and `hub/journal.rs` (`continue-job` line), the stop-only gate.
- `curvyo-editor-wasm`: `session/cnc/` (build the map from `job.moves`, `move_lines`, operation names, tools).
- `curvyo-app`: send `SubmitJobMap` beside the change plan (Rust half of the plumbing).
- `frontend`: the Continue bar, entry marker, Earlier/Later (task 10 to 12, second dispatch).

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

## Where the code differs from the spec or ADR notes
- ADR X1 lists the work safe height in `JobMap`; slice 1 does not use it (slice 4 does), so it is left out and comes
  later as an optional field.
- ADR X5 says the plan moves "into the entry"; the machine keeps its in-memory maps as the runtime copy (the guide reads
  them) and the stored entries carry them (overlay when an entry is stored or interrupted, filled back at restore).
- Criterion 1: "Not homed" and "Alarm" are the Machine step on a machine that homes; the connector keeps refusing with
  those causes and the app derives the step from `Status` (frontend).
- `jobs.log` still writes "Restart from line n" (golden `jobs_restart.log`); only `admin.log` and the notices change.
- The app's Rust command enum gains `Continue { job_id, line }` beside `Restart`; the frontend switches to it.
- Criterion 5: after a grblHAL canned drill no point is released (row in `docs/technical-debt.md`).

## Frontend of slice 1: where it differs from the notes
- The app cannot tell a machine that homes from one that cannot (no capability in the status or settings): the Machine step
  (Not homed, Alarm, Homing, Home) shows on every mill page; Home on a machine without homing answers with the controller's
  own refusal. Cause 9 stays a cause for a laser only. Slice 4 needs the capability.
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

## Validation
- Core tables and goldens for the new messages in `curvyo-connector-core/tests/`; virtual GRBL line-by-line check of an
  entry after a planned and a probed change (AC 7); no G-code writer golden may change.
- `cargo nextest` for the touched packages, `cargo check --target wasm32-unknown-unknown` for the core crates,
  `npm run build:wasm && npx tsc -b --noEmit`.
