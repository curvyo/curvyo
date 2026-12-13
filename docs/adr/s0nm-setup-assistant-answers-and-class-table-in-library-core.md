# ADR s0nm: Setup assistant answers and class table in library-core

**Status:** Proposed 2026-12-13 (architect). The safety rule and the test run are decided by the
customer (Frage r89n A, 2026-12-13). The assistant's one-line meaning and rules S1 to S5 are the
product owner's Proposal in the spec. The table's **numbers** are reviewed with the customer
before slice 1b is Ready (S5). Structure, home and storage are the architect's **(Proposal)**.
Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 1b. Extends [ADR 0038](0038-machine-profile-records.md) and
[ADR 0097](0097-cutting-plotter-embroidery-and-cnc-families.md) §4 (shared record parts).

## Context

The assistant turns rough answers (kind, rigidity, drive per axis, kinematics, limit switches)
into **start** values, shown as changed rows of the Settings tab. The rules are:
- **S1:** each class has a start, a typical and a cap value per setting, with start at most 50 %
  of typical.
- **S2:** never above the cap, unless the maker typed it.
- **S3:** "I do not know" gives the lowest class, and a raise is only a marked proposal.
- **S4:** never steps per mm, travel, direction, homing on, laser mode or max power.
- **S5:** one reviewed data file, never fetched.

The answers are stored in the machine profile. Both the laser and the CNC record carry them
(laser kind, CoreXY and moving bed exist for both).

Where it lives:
- **A. `curvyo-library-core`** (chosen). It already holds the record parts every family shares
  (`connection`, work areas, safety notices). The laser and CNC records can read a shared `shape`
  from it, and `editor-wasm` depends on it.
- **B. `curvyo-connector-core`**, next to the `$` catalogue. Rejected: the answers are record data
  that `laser-core` and `cnc-core` read and write, and neither may depend on `connector-core`
  (ADR 0097 §8). It would need a mirror enum or a new `connector-core` → `library-core` edge. It
  would also widen the protocol crate's one responsibility.
- **C. `curvyo-ui-core` or `editor-wasm`.** Rejected: the rules need plain core tests (a property
  test of S2), and `ui-core` does not see the records' shared parts any better.

Format of the table:
- **A. A `const` Rust table in its own file** (chosen): type-checked, no parse failure at run
  time, a `why` text per row, and what the customer reads in review.
- **B. TOML or JSON through `include_str!`.** Rejected: errors appear at run time and need their
  own test, and nothing outside the code reads the file.
- **C. The machine database repository (slice 8).** Rejected for this table: S5 says never
  fetched. The database later names a class ("like this machine"); it is not a second table.

## Decision

1. **`library-core/src/machine_shape.rs`, the answers:**
   - `MachineShape { kind, rigidity, drive_xy, drive_z, kinematics, limit_switches }`. Each field
     is `Option<Answer<T>>`:
     - `None`: the question was skipped. It proposes nothing, so skipping everything changes
       nothing.
     - `Some(Unknown)`: "I do not know". It takes the lowest class.
     - `Some(Known(T))`: the answer.
   - `kind`: `DiodeLaser`, `Co2Laser`, `Mill(MillClass)` (light, medium, heavy) or `MillUnknown`.
     Rigidity is prefilled from the mill class and asked only for a mill.
   - `Drive`: belt, lead screw, ball screw, rack and pinion. `drive_xy` comes with "same for Y",
     plus a Y override when Y differs.
   - `Kinematics`: gantry, CoreXY, or `MovingBed(Axis)`.
   - `read_shape` and `write_shape` handle the record's `shape` object, left out when empty, and
     follow the pattern of `connection`.
2. **`library-core/src/setup_classes.rs`, the reviewed table** (S5):
   - Rows: `ClassRow { class: ClassKind, axis: AxisRole (Xy, Z, Bed), drive, rate: Triple<RateMmMin>, accel: Triple<AccelMmS2>, junction: Option<Triple<DeviationMm>>, why: &'static str }`.
   - `Triple { start, typical, cap }`.
   - The unit newtypes live in `setup_units.rs`. `library-core` has none to reuse, and it cannot
     reach `connector-core`'s.
   - Table tests:
     - every `(class, axis role, drive)` has a row;
     - `start <= 0.5 * typical <= typical <= cap` (S1);
     - every `why` is non-empty;
     - lower classes never exceed higher ones.
3. **`library-core/src/setup_assistant.rs`, the pure rule:**
   `propose(shape, current: &CurrentValues) -> Vec<Proposal>`.
   - `Proposal { target, value, typical, cap, mark }`.
   - **S4 holds by type.** The variants of `Target` are `MaxRate(Axis)`, `Acceleration(Axis)`,
     `JunctionDeviation` and `HomingFeeds` (seek, feed, pull-off). There is no variant for steps,
     travel, direction, the homing or hard-limit switch, laser mode, power or spindle range.
     Homing feeds are proposed only on an explicit "yes" to limit switches. Switching homing on
     (`$22`) stays the maker's.
   - This reads the spec's question 5 ("a yes proposes homing rows") together with S4 ("homing
     on stays as read"). The product owner should confirm the reading.
   - **Kinematics** is a rule, not a table column. A moving bed takes the `Bed` row for that axis.
     CoreXY gives X and Y the lower of their values. CoreXY on a family without native support
     (plain GRBL) adds a note in words and proposes nothing further.
   - **Marks:**
     - `Lower` is an ordinary changed row.
     - `Raise` is above the current value: a marked changed row (S3).
     - `YourValue` means the current value is above the cap: no row, and it is shown as "your
       value" (S2).
   - Property test: no `value` is above its `cap`.
4. **Mapping to the controller.** `editor-wasm` `session/machine_pane/assistant.rs` maps each
   `Target` to its `SettingKey` with one `match` (GRBL family: `$110` to `$112`, `$120` to `$122`,
   `$11`, `$24`, `$25`, `$27`). Values are formatted with three decimals. The proposals become
   `edits` of the `SettingsModel` ([ADR me2y](me2y-machine-pane-as-a-side-pane-with-session-state.md)),
   locked rows are skipped ([ADR xw54](xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md)),
   and nothing is written until Write.
5. **Storage.**
   - The `shape` goes into the machine profile **record** only: laser record format 11 to 12, CNC
     14 to 15, one bump per family in the slice 1b PR.
   - It is **not** copied into the page (`mfg_profile`), so the project file gets no new content
     and no feature, and `format_version` does not change.
   - The first story that reads the shape from a page (the feeds link of `hhhm-cnc-materials`)
     adds the copy key and its dqvc feature.
   - This deviates from the spec's "new project content, a feature with a level": today the
     content is record content only.

## Consequences

- As with every record bump (ADR 0038), a build older than the new record format skips a profile
  in that format. A profile the assistant has touched disappears from an older build on another
  computer until that build is updated.
- The numbers are data under review. Changing one later is a reviewed PR with its `why`, and the
  table tests guard S1.
- Slice 4b's test run steps from `start` up to `cap` with the same `Triple`. No second source of
  limits.
- No new crate and no new dependency.
