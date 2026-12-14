# ADR sznq: Jog points, work zeros and machine-coordinate moves

**Status:** Proposed 2026-12-14 (architect). It rests on the customer's answers of 2026-12-13:
the points list of slice 4c, Frage ettp A (raise, move, stop; Lower Z is a second press), and the
amended `0118` Out of scope (`G10`, `G92`, `G54` written by these rows only). No
`needs-customer` question is open. Wire shapes, the move form and the lock keys are the
architect's choices **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 4c (S4c-C1 to S4c-C15); the move message is reused by slice 4b
([ADR k08s](k08s-setup-test-run-levels-pattern-and-restore.md)). Extends
[ADR xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md) (lock keys) and
[ADR 3yy1](3yy1-jog-pad-in-the-machine-pane-with-typed-step-and-speed.md).

## Context

- `SetZero { axes }` writes `G10 L20 P1 X0 Y0` / `Z0` (`jog.rs` `ZeroAxes::line`).
- `GoToPoint` (focus point, `0118` 2d) moves to a point in **job file** coordinates with one
  `$J=G90 G21 X.. Y.. F..` line, **clamped** to the travel (`connector-core::focus`,
  `connector-io::grbl::focus`).
- Nothing reads `$#` or `$G`. The virtual GRBL parses `G10`, `G28`, `G30`, `G53`, `G92`.
- `0140`'s reference points are Draft with no code: "own points" are new record content.
- The CNC profile's Change height is a **work** Z "above Z = 0" (`cnc-core::tool_change`). The
  connector and `curvyoctl` do not know the profile, nor whether a machine is a mill.
- `SettingKey` accepts only `$<digits>`; `[locks]` keys are `SettingKey`s.

The move form for Go to:
- **A. Absolute jog lines in machine coordinates, `$J=G53 X.. Y.. Z.. F..`** (chosen). A jog is
  cancelled by `0x85` with deceleration, keeps the position, and runs under the dead man.
- **B. Plain `G53 G0` lines, as the criteria spell them.** Rejected: `0x85` does not cancel a
  `G0`; Stop would need feed hold and soft reset (`grbl/stop.rs`), and the dead man would not
  apply. S4c-C11 asks for "a jog cancel". The meaning (rapid, machine coordinates, laser and
  spindle off) is unchanged; the feed is the controller's maximum, `min` over the moving axes of
  `$110`..`$112`. Deviation from the literal bytes of S4c-C7 to C9, for the product owner.
- **C. The controller's `G28`/`G30` moves.** Rejected by the spec: they move all axes through an
  intermediate point.

## Decision

1. **Reading** (S4c-C1, C2). `ReadPoints` (owner only, in the access table with `SetPoint`:
   slice 4c is owner-only throughout and a member has no list) is answered
   `PointsRead { points: PointsTable, locks: Vec<SettingLock> }`. The connector sends `$#` then
   `$G`, never while a job runs, never on its own.
   ```rust
   pub enum PointKey { G28, G30, G54, G55, G56, G57, G58, G59, G92 }
   pub struct PointsTable { pub offsets: BTreeMap<PointKey, [Option<Millimetres>; 3]>,
       pub active: Option<PointKey>, pub tlo: Option<Millimetres>, pub homing: Option<bool> }
   pub fn read_points(hash: &str, gcode_state: &str) -> PointsTable; // golden; unanswered = absent
   ```
   `homing` is `$22` from the cached `$` table. The parser is pure, in
   `connector-core::points::text`.
2. **Writing** (S4c-C3 to C6). One message, access kind `Setting` (owner only, never waits):
   ```rust
   SetPoint { key: PointKey, how: PointSet }
   pub enum PointSet { Here { axes: AxesPick }, Values { x, y, z: Option<Millimetres> },
                       Activate, Clear }
   ```
   - The lines, one pure function `points::line(key, how) -> Result<String, PointError>`:
     `G28`/`G30` `Here` → `G28.1`/`G30.1` (no axes, no values); `G54`..`G59` `Here` →
     `G10 L20 P<n>` with `0` for the picked axes, `Values` → the typed values, `Activate` →
     `G54`..`G59`; `G92` `Here` → `G92` with `0` for the picked axes, `Clear` → `G92.1`. Every
     other pair is `Malformed`.
   - **`SetZero` becomes the same function** on the active system (S4c-C5): `ZeroAxes::Xy` is
     `Here { X, Y }`, `Z` is `Here { Z }`. The connector reads `$G` right before such a write (as
     fv64 reads `$$` before a write), so a job or another client cannot leave a stale system;
     `G54` when the answer names none. With `G54` active the written line stays
     `G10 L20 P1 X0 Y0` (S4-C10), preceded by the `$G` read.
   - States as `SetZero`: Idle, Ready, Done and the tool-change hold. `G28`/`G30` `Here` with
     `$22=1` and not homed → `HomeRequired` ("Home first"); every other write needs no homing.
   - Answer: `PointsWritten { outcome: Outcome, points: PointsTable }` (fv64's `Outcome`; the
     connector re-reads `$#` and `$G`). A locked key is `Outcome::Locked` with **zero bytes**.
   - `admin.log`: `point-set <client> <line>` per write.
3. **Lock keys** (xw54 decision 5). `[locks]` keys become `LockKey`:
   `"$<n>"` | `"G28"` | `"G30"` | `"G54"`..`"G59"` | `"G92"` | `"active-system"`
   (`Activate` checks `active-system`). `curvyoctl settings lock|unlock` accept them by name;
   `--all` keeps slice 2's meaning (the `$` keys of the cached table only), so "Lock everything"
   never locks a point. A lock on a work zero's key still blocks Zero XY and Zero Z while that
   system is the active one (after the `$G` read no `G10` goes out; the pane says "locked, not
   changed"). A file with a point key needs config **format 6**, so a
   format-5 connector refuses it as "written by a newer version".
4. **`MovePath`, one move form for Go to and the test run.** Access kind `Motion`:
   ```rust
   MovePath { legs: Vec<Leg> }            // 1..=64 legs
   pub struct Leg { pub x: Option<Millimetres>, pub y: Option<Millimetres>,
                    pub z: Option<Millimetres>, pub feed: Feed }  // machine coordinates
   pub fn check_path(legs: &[Leg], from: [f64; 3], within: Option<&TravelBox>, homed: bool,
                     homing_on: Option<bool>) -> Result<(), PathError>;
   ```
   - States as a jog; the run is `State::Jogging`; it lives on `JogKeep` (300 ms dead man) and
     ends on `JogStop`, Stop or a closed connection (`session/motion.rs` sets `holding`).
   - `check_path` (pure): with `$22=1` and not homed → `HomeRequired`; when homed, a target
     outside the travel → new `ErrorCode::OutsideTravel` ("Outside the travel"), never clamped
     (S4c-C10; unlike `GoToPoint`, which keeps its clamp). With `$22=0` the box is not checked
     and the answer carries the note "Homing is off" (S4c-C12, permit over refuse).
   - `check_path` does **not** judge Z direction: the connector cannot tell a mill from a laser,
     and the mill's test run (ADR k08s) moves Z both ways. The two-step Z rule of Go to lives in
     `go_legs` and `lower_leg` (decision 5), used by the app and by `curvyoctl`.
   - `connector-io::grbl::path` writes `M5`, `M9`, then one `$J=G53 G21 ...` line per leg,
     feed capped per axis, as many as fit GRBL's buffer, the next on each `ok`. Stop and the dead
     man send `0x85` and drop the rest. A second `MovePath` while one runs is refused
     (`WrongState`), never queued (S4c-C11).
5. **Go to is computed by the client, checked by the connector.** Pure, in
   `connector-core::points::go`:
   ```rust
   pub enum GoTarget { Row(PointKey), Own { x: Millimetres, y: Millimetres, z: Option<Millimetres> } }
   pub enum Head { Laser, Mill { raise_to: Millimetres } }   // raise_to: work Z (Change height)
   pub fn go_legs(target: GoTarget, points: &PointsTable, at: [f64; 3], head: Head,
                  rates: [Option<Feed>; 3]) -> Result<Vec<Leg>, GoError>;
   pub fn lower_leg(target: GoTarget, points: &PointsTable, at: [f64; 3]) -> Result<Leg, GoError>;
   ```
   - Row targets are machine positions from the read offsets: `G28`/`G30` as read, a work
     zero's position is its offset, `G92`'s is the active system's offset plus the `G92` offset.
     An all-zero row is allowed ("at machine zero").
   - Mill: leg 1 raises Z to `raise_to` converted to machine Z with the active system's Z offset
     (plus `G92`), capped at the top of the Z travel, **skipped when the head is already higher**;
     leg 2 moves X and Y. Laser: one XY leg; Z untouched even with a motorised Z.
   - `go_legs` never returns a leg that lowers Z. `lower_leg` returns the only one: Z alone,
     only for a target with a Z and only when the head is at its XY within 0.01 mm; else
     `GoError::NotThere`.
   - The editor-wasm session passes `Mill { raise_to: change_height }` from the CNC profile;
     a profile without one gives "Set a Change height first" (S4c-C7). `curvyoctl points go`
     takes `--raise <mm>`, required unless the cached `$32` says laser mode.
6. **Own points** (S4c-C13): a list in the machine profile **record** only, the `0140` list:
   `points: [{ name, x, y, z? }]` in machine mm, at most 100, names 1 to 64 characters, read and
   written by a shared part in `curvyo-library-core::reference_points` (as s0nm's `shape`). One
   record bump per family after slice 3's bump; **no page copy, no project feature,
   `format_version` unchanged** (ADR dqvc: nothing a page needs). An older record reads as no
   points. The connector never sees them.
7. **`curvyoctl points`** (S4c-C14), one file `curvyo-connector-ctl/src/points.rs` and one
   `args.rs` row: `list`; `set <key> (--here [--axes X,Y,Z] | --x/--y/--z <mm>)` (`--x/--y/--z`
   only for `G54`..`G59`); `active <G54..G59>`; `go <key> [--raise <mm>] [--lower]` (reads,
   computes with `go_legs`, sends `MovePath`, sends `JogKeep` every 100 ms until the end);
   `clear G92`. Own points are not offered.
8. **Crates and files; no new crate, no new dependency.**
   - `connector-core`: `points/` (`mod.rs` types, `text.rs` parser, `line.rs`, `go.rs`),
     `move_path.rs` (`Leg`, `check_path`), `machine/points.rs`,
     `machine/move_path.rs`; `settings_lock.rs` gains `LockKey`.
   - `connector-io`: `grbl/points.rs` (read and write, mirroring `settings_read.rs`),
     `grbl/path.rs`, `hub/points.rs`.
   - `curvyo-app`: `connector_points.rs` (read, set, move with keep-alive from the webview).
   - `editor-wasm`: `session/machine_pane/points.rs` (rows, enabling, Go to via `go_legs`).

## Consequences

- Go to stops like a jog and never loses the position; the bytes read `$J=G53 ...`, not
  `G53 G0 ...`.
- A rapid Go to runs at the controller's maximum rate as a jog; GRBL's jog acceleration is the
  axis' `$120`..`$122`, the same as `G0`.
- Unhomed with homing off, nothing checks the travel; the controller's soft limits (if any) do.
- The `0161` Zero buttons now write the active system, which only differs from today when a
  maker activated another system.

## Concepts this touches

ADR 0035, 0038 (records), dqvc, fv64 (`Outcome`), xw54 (lock keys, format 6), me2y (session
model), `specs/0118` 2d and Out of scope, `specs/0140`, `specs/0161` criteria 97, 99.
