# ADR p4a3: Axis calibration and laser power tests

**Status:** Proposed 2026-12-14 (architect). The spec calls it `machine-calibration`. No
`needs-customer` question: the meanings are the spec's Proposals inside Frage py0y A and r89n A;
the safety rules (a) to (e) of the later slices are the product owner's, confirmed at the demo.
Asked by [`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slices 11 (S11-C1 to C14) and 12 (S12-C1 to C14). Builds on
[fv64](fv64-machine-settings-read-and-write-through-the-connector.md) (Write with `base`),
[xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md) (locks),
[sznq](sznq-jog-points-work-zeros-and-machine-moves.md) (`MovePath`),
[k08s](k08s-setup-test-run-levels-pattern-and-restore.md) (the app drives, pure steps),
[je51](je51-measure-and-correct-one-proposal-function.md) (the correction),
[0057](0057-test-grid-object-with-derived-operations.md) (test grids) and the head of `qg91`.

## Context

Slice 11 proposes `$100` to `$102` from a measured length; slice 12 burns a ramp with the test
grid and fires the laser in place for a power meter. What exists: fv64's `SettingWrite.base` and
`Outcome::Changed` already refuse a write when the controller's value changed since the read
(S11-C8's "stale proposal"); `MovePath` cancels with `0x85`; the test grid's `TestRecipe` has a
column and a row axis; the laser `Head` has `optical_power`, `max_feed`, `spot` and **no separate
"power scale" field** ("Scale power" of `qg91` converts percent between two heads' watts).

Options for firing the laser in place (S12-C5, C6: the connector sends `M5` itself when the app
is gone):
- **A. A new owner message `FireTest`, run by the connector** (chosen): only the connector can
  keep the "M5 on every end" promise when the app is gone.
- **B. A tiny job** (`SubmitJob` + `Start`). Rejected: one job per 2-second step in the job list
  and `jobs.log`, and a job's Stop is feed hold plus soft reset, not the plain `M5` the criteria
  pin.
- **C. App-side lines through `MovePath`.** Rejected: a `$J=` line cannot fire the laser.

## Decision

### Slice 11: Calibrate

1. **Pure step** `curvyo-library-core/src/calibrate_axis.rs`: `CalibrateRun`, `CalEvent`
   (`Pick(axis)`, `Commanded(mm)`, `MarkPressed`, `LegEnded`, `Measured(text)`, `Back`, `Stop`,
   `Lost`, `StateChanged`, `Tick(now)`), `CalAction` (`MoveLeg(Leg)`, `SubmitTicks`, `Show(Proposal)`,
   `Discard`). The proposal is `je51::correct(Measured::Steps { .. })` with `old` = the
   controller's last Read of that key only (S11-C1); 10 minutes without input discard it.
2. **Mark on a mill** (S11-C4, C6): `curvyo-connector-core/src/calibrate_mark.rs`
   `mill_legs(start, axis, length, travel: Option<&TravelBox>, z_top) -> Result<Vec<Leg>, MarkError>`:
   Z to the top first only when the position is known, then the air move; refused outside the
   travel with the number. The app sends **one `MovePath` per leg on one press each** (`M5` and
   `M9` first, as `MovePath` already does).
3. **Mark on a laser** (S11-C5, C6): after the `bjx3` checklist, `curvyo-laser-core/src/calibration_ticks.rs`
   writes two ticks the commanded length apart (power and speed typed, default 10 % and
   1,500 mm/min), ending `M5` and `S0`; golden `laser_calibration_ticks.nc`; sent as an ordinary
   job (it cuts, so the job rules and Stop of `0118` apply).
4. **Write** (S11-C7, C8): one changed row of the Settings tab with `base` = the read value, sent
   by slice 1's Write. `WriteSettings` gains an additive `reason: Option<WriteReason>`
   (`Calibration`; later kinds may add more), which the connector writes into the `admin.log`
   line. Nothing else is new at the connector.
5. **No other `$100..$102` writer** (S11-C10): a test runs the assistant, the test run, the
   database pick (qhxy `profile_from_entry`) and the power test and asserts that none produces a
   `$100..$102` row. Load and import of a file are the maker's own values and keep S1-C5.
6. **`curvyoctl settings calibrate <axis> --commanded <mm> --measured <mm> [--write]`**
   (`curvyo-connector-ctl/src/settings_calibrate.rs`, S11-C11): reads, calls `je51::correct`,
   prints key, old, new and percent (golden), and with `--write` sends the same `WriteSettings`
   with `base` and `reason`.
7. **Test double** (S11-C12): the virtual GRBL gains a scripted true steps per mm per axis and an
   `actual_position()` for tests; the simulator path is ADR g98j.
8. **GRBL family only**; rotary axes nothing (S11-C13); LinuxCNC's `[JOINT_n] SCALE` is not
   offered (rgmg 9).

### Slice 12: Power ramp, fire step, curve

9. **Ramp** (S12-C1 to C3): `curvyo-laser-core/src/test_ramp.rs`
   `ramp_recipe(first: PowerPercent, last: PowerPercent, count: u8, speed: FeedRate, max: PowerLimit)
   -> Result<TestRecipe, RampError>`: a `TestRecipe` with the power columns, one row, the speed
   fixed, clamped to the profile's and the head's maximum with the reason; placed and written by
   the test grid as it is (no second test system). Golden `laser_power_ramp.nc`. Today a recipe
   holds 2 to 12 per axis and `test_recipe_json.rs` refuses anything else on read, so an older
   Curvyo would lose a ramp: the recipe gains a ramp shape (1 row, 3 to 20 columns) under a
   **new project feature `laser.power_ramp` v1, readonly** (ADR dqvc, `format_version`
   unchanged; golden `laser_power_ramp_v1.curvyo`); grids that are not ramps keep 2 to 12.
10. **Fire step** (S12-C5 to C8): new owner message, access `Motion`:
    ```rust
    FireTest { s: u32, dwell_ms: u32 } -> FireEnded { outcome: FireOutcome }   // additive
    pub fn fire_refusal(m: &Machine, now: Duration, s_max: Option<u32>) -> Option<FireRefusal>;
    ```
    `curvyo-connector-core/src/fire_test.rs` (pure: the lines and the refusals: not Idle,
    `Door`, `Pn:D`, an alarm, a status older than 2 s or without the state fields, `S` above the
    cached `$30`, a dwell above 3,000 ms) and `curvyo-connector-io/src/grbl/fire_test.rs`.
    **The lines are not fixed by this ADR.** GRBL's laser mode (`$32=1`) may keep the beam off
    while nothing moves, in which case `M3 S<n>`, `G4 P<s>`, `M5` (S12-C5) fires nothing. A spike
    on the virtual GRBL and on grblHAL in the simulator (g98j) comes first and picks one of two
    candidates: (a) S12-C5's lines in laser mode, refused when laser mode is off; (b) a logged
    `$32=0` write before the step and a restore of the read value after it on every end, refused
    when the restore cannot be written. The golden and the laser-mode refusal follow the spike;
    the architect amends this decision with the result. The connector sends `M5` **itself** on Stop,
    `error:`, alarm, Hold, door, the asking client's disconnect and a lost link, and reports
    "Laser state not confirmed" until a status shows Idle without `A:S`/`A:C`. An older connector
    answers `UnknownType`; the app then hides Fire step.
11. **Records** (S12-C4, C11): the lowest marking power, the saturation power and the ten
    readings are fields of the **laser profile record** (`power_floor`, `power_saturation`,
    `power_curve`; one record bump), not of the page copy and not a project feature: nothing in
    a job reads them in this slice. An older record opens unchanged.
12. **Curve** (S12-C9, C10): `curvyo-laser-core/src/power_curve.rs` `linearity(&[Option<Watts>; 10])
    -> Linearity` (golden); the "measured scale" is **the active head's `optical_power`**,
    proposed through `je51::correct(Measured::Watts { .. })` and applied to the head on the
    maker's press only, never sent to the controller.

## Consequences

- No crate, no dependency. New protocol surface: `FireTest`/`FireEnded` (safety: the laser fires
  without motion) and `WriteSettings.reason`. Laser record format +1; project feature
  `laser.power_ramp` v1; `format_version` unchanged.
- Risk: the fire step's lines wait for the spike of decision 10; `FireTest` and the
  connector's own `M5` on every end hold either way.
- Tests: library-core step table; connector-core `mill_legs`, `fire_refusal` and the lines;
  io recording controller ("the last bytes of every path contain `M5`"); laser-core goldens;
  `curvyoctl` per verb; injected clocks only.
