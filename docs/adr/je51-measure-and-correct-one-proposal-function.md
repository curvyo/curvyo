# ADR je51: Measure and correct: one pure proposal function for calibration, power and probing

**Status:** Proposed 2026-12-14 (architect). The meaning is the customer's (Frage py0y A: measure
and correct, confirmed by the maker; nothing changes during a job). Where it lives and its
thresholds are **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 14 (S14-C1 to S14-C11); used by slices 11 and 12
([ADR p4a3](p4a3-axis-calibration-and-laser-power-tests.md)) and 16
([ADR 658s](658s-workpiece-probing-cycles.md)).

## Context

Three slices turn a measurement into a correction: steps per mm (S11), the head's optical power
(S12), a work offset (S16). S14-C1 asks for **one** function that all three call, so the
tolerance, the second-entry rule and the wording exist once. The callers live in different
crates: the calibration step in `curvyo-library-core`, the power curve in `curvyo-laser-core`,
probe cycles in `curvyo-cnc-core`, `curvyoctl settings calibrate` in `curvyo-connector-ctl`.
`library-core` has no workspace dependency and every one of those can reach it; `connector-core`
cannot be reached from `cnc-core` (ADR 0097 §8).

Options:
- **A. `curvyo-library-core::correction`, pure, called by each slice's step** (chosen).
- **B. Each slice its own arithmetic, a shared test.** Rejected by S14-C1 itself.
- **C. A `Correctable` trait with three implementations.** Rejected: the three differ only in a
  formula and a unit; an enum `match` is shorter and serialisable.

## Decision

1. **The function** (`curvyo-library-core/src/correction.rs`, no I/O, no clock):
   ```rust
   pub enum Measured {
       Steps { old: StepsPerMm, commanded: Millimetres, measured: Millimetres },
       Watts { old: Option<Watts>, at_max_s: Watts },
       Offset { old: Millimetres, commanded: Millimetres, measured: Millimetres },
   }
   pub enum Source { Typed, Probe, Camera }
   pub struct Measurement { pub what: Measured, pub source: Source, pub accuracy: Accuracy }
   pub enum Outcome { WithinTolerance { residual: Residual }, Propose(Proposal) }
   pub struct Proposal { pub old: Quantity, pub new: Quantity, pub change: Change,
       pub source: Source, pub accuracy: Accuracy, pub needs_second_entry: bool, pub far: bool }
   pub fn correct(m: &Measurement) -> Result<Outcome, MeasureError>;
   pub fn second_entry(p: &Proposal, again: &Measurement) -> Result<Proposal, Disagree>;
   pub fn drift(first: Millimetres, second: Millimetres, accuracy: Accuracy) -> Drift;
   ```
   (`Quantity` is the matching newtype per arm; `Change` is a percentage or millimetres.
   `library-core` has no workspace dependency, so `StepsPerMm`, `Millimetres` and `Watts` are
   its own newtypes in `setup_units.rs`, converted at the call sites. The calibration is **not**
   a `Target` of s0nm: "S4 holds by type" rests on `Target` having no steps variant.)
   Formulas: steps `new = old * commanded / measured`, rounded to
   3 decimals (S11-C1); watts `new = measured` at the maximum `S` (S12-C10); offset `new = old +
   (measured - commanded)`. `far` is S11-C2's 50 % to 200 % flag. Zero, negative and non-finite
   measurements are `MeasureError`, refused in the field.
2. **Tolerance** (S14-C2): `Accuracy` defaults per source, **(Proposal)**: typed length 0.05 mm,
   typed watts 2 % of the reading, probe = the cycle's repeatability tolerance, camera = its
   stated accuracy (slice 13, none yet). A residual below it gives `WithinTolerance` and no row.
3. **Second entry** (S14-C3): `needs_second_entry` above 5 % (steps, watts) or 2 mm (offset);
   the step's Confirm stays disabled until `second_entry` agrees within the accuracy, else the
   proposal is discarded.
4. **Never during a job, never stored** (S14-C4, C5, safety rule b): the proposal is session
   state of the step that made it (editor-wasm), discarded by Back, leaving, Stop, a lost
   connection, a job start, a state other than Idle or 10 minutes without input (the injected
   clock of ADR w7dv's `ArmClock` pattern). A source-scan test asserts that `correction.rs` and
   the loop's step modules call no connector message.
5. **Writing** stays each slice's own existing path: steps through `WriteSettings` with `base`
   (fv64), watts into the laser record (p4a3), offsets through `SetPoint` (sznq). One correction
   per press; X and Y are two (no "apply all").
6. **Check again** (S14-C6) re-runs the same Mark or cycle on a press and calls `correct` once.
   **Drift** (S14-C8): two probings of one reference with no setting changed that differ by more
   than the accuracy give `Drift::PositionLost`, which proposes nothing and offers Home.
7. **Call-site test** (S14-C1): one test greps the workspace for the three formulas and for
   callers of `correct`, and fails if `p4a3`'s or `658s`'s modules compute a correction
   themselves.

## Consequences

- A direct internal edge `curvyo-connector-ctl → curvyo-library-core` (for `settings
  calibrate`; it exists already transitively through `laser-core`); no external dependency, no
  new crate. `format_version` unchanged; nothing of the loop is stored.
- Camera (S14-C10) waits for `0120`: `Source::Camera` exists but no caller builds one.
- S14-C7 and S14-C8 are `[sim #59]`; C7 may run today (ADR g98j, unverified).
