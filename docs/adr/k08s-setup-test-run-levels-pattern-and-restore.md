# ADR k08s: Setup test run: levels, pattern and restore

**Status:** Proposed 2026-12-14 (architect). It rests on the customer's answers of 2026-12-13:
Frage r89n A (the test run, each level written on the maker's press) and the lead's brief of
2026-12-14 (Stop restores unless Keep, `ux-notes.md` 5y7j A). No `needs-customer` question is
open. Where each part lives is the architect's choice **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 4b (S4b-C1 to S4b-C13). Builds on
[ADR s0nm](s0nm-setup-assistant-answers-and-class-table-in-library-core.md) (classes, caps,
`Target`), [ADR fv64](fv64-machine-settings-read-and-write-through-the-connector.md) (Write) and
[ADR sznq](sznq-jog-points-work-zeros-and-machine-moves.md) (`MovePath`).

## Context

A level must be on the controller before the run, because GRBL clamps moves to its own `$110`
and `$120`. Writing is slice 1's `WriteSettings` (owner, locks, states, `admin.log`). Moving is a
motion. The spec accepts that a lost connection leaves the last written level on the controller
(S4b-C10), and asks that Stop and a lost focus end the run with a jog cancel (S4b-C9).

Options for who runs the flow:
- **A. The app drives it; the connector sees only `WriteSettings` and `MovePath`** (chosen).
  No new connector state, no new message; every rule of slices 1, 2 and 4c applies as built.
- **B. A connector-side test-run session** (`StartTestRun`, the connector keeps the previous
  values and restores them even when the app is gone). Rejected: more protocol and connector
  state for a case the spec settles the other way (S4b-C10), and a restore the maker did not
  see happening.
- **C. The pattern as a job** (`SubmitJob` + `Start`). Rejected: a job's Stop is feed hold plus
  soft reset, it lands in the job list and `jobs.log`, and it has no dead man.

## Decision

1. **Levels are pure, next to the caps** (S4b-C1, C2), `curvyo-library-core::setup_test_run`:
   ```rust
   pub struct Level { pub n: u8, pub values: Vec<(Target, f64)> }
   pub fn levels(class: &ClassRow, current: &CurrentValues, axes: &[Axis]) -> Vec<Level>;
   ```
   Level 1 is the class's start value; each next is +25 % of the previous, rounded down to a
   whole number; each row capped on its own at the class cap; rate and acceleration step
   together; only the pattern's axes. A current value already above the cap gives no level
   above it (no Faster). Golden per class.
2. **The run is a pure state machine**, same module, no I/O and no clock:
   ```rust
   pub enum RunEvent { Confirm(CheckLine), RunLevel, Written(WriteResult), PathEnded,
       PathStopped, Answer(Choice), ReturnCheck(Return), Stop, FocusLost, StateChanged(Fact),
       Lost, Restore }
   pub enum RunAction { Write(Vec<(Target, f64)>), Move, Cancel, End(Ending) }
   pub fn step(run: &mut TestRun, event: RunEvent) -> Vec<RunAction>;
   ```
   - Checklist lines: travel clear, spindle off and Z at the top (mill), hand on the emergency
     stop, start point marked; `RunLevel` is refused until every line of **this** run is
     confirmed and the position is known or a typed size is confirmed (S4b-C4).
   - `Faster` writes and runs the next level; `Keep` ends with the level kept; `Slower` writes
     the previous level and ends; the Return check's `No` acts as `Slower`, `Not sure` offers
     the same level and Keep only (S4b-C7, C8).
   - `Stop`, `FocusLost`, a state change to Hold or Alarm: `Cancel`, then, unless Keep was
     pressed, one `Write` of the previous values of every row the run changed (S4b-C9).
   - `Lost`: the run ends without a write; the previous values stay in the session and
     **Restore previous values** stays offered after a reconnect; nothing writes on reconnect
     (S4b-C10). A locked row or a refused write ends stepping with "locked, not changed".
   - Rows are `Target`s (s0nm); editor-wasm maps them to `$` keys, as for the assistant.
3. **The pattern is pure, next to the travel box** (S4b-C3), `connector-core::test_pattern`:
   ```rust
   pub fn test_pattern(start: [f64; 3], size: [Millimetres; 2], axes: PatternAxes,
       within: Option<&TravelBox>, feed: [Feed; 3], z_top: Option<Millimetres>) -> Vec<Leg>;
   ```
   Back and forth per axis, the diagonal, a square with sharp corners, three rounds, ending at
   `start`; size clamped to the travel; on a mill the first leg lifts Z to `z_top` (the top of
   the Z travel minus 1 mm, Proposal) only when the position is known. The legs go out as one
   `MovePath` (sznq): `M5` and `M9` first, `$J=G53` lines, `0x85` on Stop, the 300 ms dead man
   kept by the app's `JogKeep`. The golden is the `$J=` text of `grbl/path.rs` for the pattern.
4. **Direction check** (S4b-C11): two `JogBy` presses of 5 mm, +X then +Y (ADR 3yy1, its
   clamps); a "No" proposes the `$3` row as a changed row only.
5. **Where it runs.** editor-wasm `session/machine_pane/test_run.rs` owns the `TestRun` per
   profile (session only, never saved) and turns actions into calls; `curvyo-app` runs them
   with the existing `connector_write_settings` and sznq's move command. The webview sends the
   keep-alive, so a frozen or closed window stops the head within the dead man.
6. **Roles and locks** need nothing new: `WriteSettings` and `MovePath` are owner-only and
   locks skip rows at the connector (xw54); a member's pane has no run controls (S4b-C5).
7. **Tests.** library-core: `levels` golden, `step` table over every event. connector-core:
   `test_pattern` golden (inside travel, ends at start). io: recording controller — no motion
   byte before a confirmed checklist, `M5` before every move, nothing pending after Stop. End to
   end on the simulator (SIM-M1 to M4) with a scripted Return check (S4b-C12).

## Consequences

- A crash of the app or a lost link mid-run leaves the last level on the controller; the maker
  restores on reconnect or in Settings. This is the spec's accepted case, not a gap.
- No connector release is needed for slice 4b beyond sznq's `MovePath`.
- The flow logic is Rust the customer can read; the frontend only draws it.

## Concepts this touches

ADR s0nm (S1, S2 caps), fv64, xw54, sznq, 3yy1; `specs/bjx3` (checklist rows),
`specs/0118` criteria 8 to 14.
