# ADR 5r7c: Tool-change description, change sequence and tool length on the GRBL family

**Status:** Proposed 2026-12-14 (architect). This is ADR `tool-change-description` of
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 7 (S7-C1 to S7-C8, S7-C21, S7-C22). It rests on the customer's answers: Frage vpxk A
(scenarios A to D in this order, GRBL and grblHAL, on the simulator) and the slice's one-line
meaning, which the criteria made binding on 2026-12-14. No `needs-customer` question is open.
Everything not quoted from a criterion is **(Proposal)**. The guide that runs the sequence is
[ADR bnmk](bnmk-tool-change-guide-state-at-the-connector.md). Slice 9 adds the changer
([ADR qyhc](qyhc-atc-sequence-and-tool-change-pane.md)). Extends ADR 0038, ADR 0039 and ADR
[dqvc](dqvc-project-file-features-instead-of-a-version-per-change.md).

## Context

- `cnc-core/src/tool_change.rs` holds `ToolChange`: Change height in **work** Z, Spin-up,
  Probe on or off, plate, probe feed and probe distance. `change_steps` turns it into the
  steps that `gcode/manual_change.rs` writes for GRBL: `M5`, `G0 Z<change>`, comment, `M0`,
  and optionally `G91 G38.2`, `G10 L20 P0 Z<plate>` and a second `M0`. This is golden
  `cnc_grbl_tool_change.nc`, plus `_probe.nc`.
- grblHAL writes `T<n> M6` (`ChangeStyle::M6(LengthOffset::None)`).
- The connector never sends an `M0`. It holds the stream until GRBL is Idle with every line
  answered, and a resume after a jog rapids to `change_height()`, the last work-Z `G0` (CN41).
  `change_height` **skips `G53` lines**.
- GRBL 1.1 has no parameters or expressions. A job file cannot compute "contact Z minus
  reference Z", so a tool length offset from a sensor cannot be written into a file that runs
  by itself. GRBL 1.1 does accept `G43.1 Z<v>` and `G49`, and the virtual GRBL already tracks
  the TLO in WPos and answers `error:37` for a non-Z axis.
- `[PRB:x,y,z:1]` is reported in **machine** coordinates, and `$#` prints `[TLO:<z>]`.
- ADR 0097 §8: `cnc-core` never depends on `connector-core`, and `connector-core` has no
  internal dependency.

Options for where the sequence's G-code is generated:

- **A. Everything in the job file, the connector only holds.** This fails for scenario C,
  because the offset cannot be expressed in GRBL G-code.
- **B. The connector generates the whole sequence at an `M0`.** This was rejected. An exported
  file in another sender would lose every move. Goldens would no longer pin the bytes, and the
  connector would need the profile.
- **C. Every move and every hold is in the file. The connector adds only values known at run
  time** (chosen). These are the `G43.1` of scenario C and the replay of a failed probe.

## Decision

1. **The description is profile data.** `cnc-core/src/change_setup.rs` adds
   `ChangeSetup { scenario, safe_z: MachineZ, change_at: Option<MachineXy>, spin_down: SpinDownS,
   measure: Measure, probe_feed, max_probe_travel: Length, route: Vec<MachineXy> }` with:
   - `Scenario { Manual, Plate, Sensor, PlateOnStock }`, which is A to D. The enum is open:
     slice 9 adds `Changer`.
   - `Measure`:
     - `None`;
     - `Plate { at: MachineXy, thickness: PlateMm }`;
     - `Sensor { at: MachineXy, top: MachineZ }`;
     - `OnStock { at: Option<WorkXy>, thickness }`, where `None` means the stock's centre
       (S7-C7).
   - `MachineXy`, `MachineZ` and `WorkXy` are new newtypes, so machine and work positions never
     mix. Machine values are what the controller reports as `MPos`.
   - The profile record gets `change_setup: Option<ChangeSetup>`. `ToolChange` stays as it is.
2. **Absent means today.** A profile or copy without `change_setup` writes exactly today's
   bytes, GRBL and grblHAL alike. That is the guard of `0161` criterion 81, and S7-C2's "byte for
   byte" is read as this case. With a description, the new order of decision 4 applies, even for
   scenario A (golden `cnc_grbl_toolchange_a.nc`). The old `probe` key keeps its meaning (dqvc:
   never reinterpret): `false` is legacy A, and `true` without a description is today's "probe
   where it stands".
3. **Validation.** `ChangeSetup::check(&self, travel: &MachineTravel, stock: Option<&StockTop>)
   -> Result<(), SetupError>` refuses each S7-C4 case with the field and the number.
   - `MachineTravel` is a cnc-core box `[min, max]` per axis. It defaults from the profile as
     GRBL's negative space (`[-size, 0]`). The editor overrides it from the controller's
     `$130`..`$132` when they have been read, which is the same rule as `TravelBox` (sznq).
   - Scenario D without a stock is `SetupError::NoStock` (S7-C7).
   - No job file is written from a description that fails the check.
4. **One sequence, pure data.** `cnc-core/src/change_sequence.rs` builds
   `fn sequence(setup, run, tool, start: Option<&ReferenceRun>) -> ChangeSequence`, a
   `Vec<Step>`. Each `Step { kind, actor }` has `actor ∈ { Automatic, You }` (slice 9 adds
   `Controller`). A step owns its lines.
   - The writer (`gcode/setup_change.rs`, a third `ChangeStyle::Setup` beside `ManualPause` and
     `M6`, chosen when the profile has a description, whatever the dialect of the GRBL family)
     writes only the steps' lines.
   - The guide (bnmk) gets the same steps through the editor's mapping. The order:
     1. `M5`, then `G4 P<spin_down>` (3 s when unset).
     2. `G53 G0 Z<safe>`, then `G53 G0 X Y` of `change_at` when set.
     3. Comment and `M0`: the **change hold**.
     4. The measuring lines:
        - B: `G53 G0 X Y` of the plate along `route`.
        - C: `G53 G0 X Y` of the sensor along `route`.
        - D: `G0 X Y` in work coordinates above the stock point.
        - Then, for B, C and D: `G91 G38.2 Z-<travel> F<feed>`, `G90`. B and D add
          `G10 L20 P0 Z<thickness>`.
        - Then `G53 G0 Z<safe>`, followed by comment and `M0`: the **measure hold**.
     5. `M3 S<rpm>`, then `G4 P<spin_up>`.
     6. The first cut point: XY at the safe Z, then `G0 Z<work safe>`.

     Scenario A has no measuring lines. Its change hold is also its last hold.
5. **Probe lines.** Each probe line carries the description's feed and its **maximum travel**:
   - B and C: `safe_z − (z_min + thickness or 0)` in machine Z.
   - D: the same bound. The stock's machine Z is unknown at write time.
   - The constructor takes both values, so a probe step without a travel cannot be built
     (S7-C8).
   - Probing is always incremental `G91 G38.2 Z-` (`G53` is allowed only with `G0` and `G1`),
     followed by `G90` at once.
6. **Tool length offset, scenario C: `G43.1`, sent by the connector.** The connector inserts the
   offset at the measure hold, from `[PRB:]` (bnmk decision 4).
   - The file probes the **reference tool** (the job's first tool) on the sensor before the
     first cut. That is the `ReferenceRun` step, which the guide names.
   - Each later change probes on the sensor, and the connector inserts
     `G43.1 Z<contact − reference>` at that change's measure hold.
   - The file never contains a `G43.1` value. The preamble's `G49` clears any stale offset.
   - The work-offset shift (`G10 L2` by the difference) was rejected. It folds the tool's length
     into the work zero, so after a Stop the zero belongs to whichever tool was last measured,
     and nothing in the controller says which one. `G43.1` keeps the zero and the length apart.
     It is volatile and cleared by `G49` and by a reset, so a stale length cannot outlive a job.
   - S7-C6's "otherwise the job subtracts it from every Z" is dropped (note 27 in `adrs.md`):
     every GRBL-family controller has `G43.1`, and no other dialect gets scenarios here (S7-C21).
7. **Exported files.**
   - A, B and D run complete in any sender: every move, probe and `G10` is in the file.
   - C runs in another sender up to the probe. Its measure hold's comment is
     `(Set Z again: no tool length offset without the Curvyo connector)`. The export's report
     row says "Scenario C: tool length is applied only through the Curvyo connector". This is a
     state, not a hint. *(Amended by `specs/bkdk-canonical-machine-interface` S1-C4, 2026-12-24: the
     measure hold's comment now reads `(Set Z again: no tool length offset)`.)*
   - Sending C to a connector without bnmk's `ChangePlan` is refused by the app.
8. **Resume after a jog in a hold.** With a plan, the connector resumes with
   `G53 G0 Z<plan.safe_z>`, not with `change_height()`, which skips `G53` and would go to the
   cut's work safe height. Without a plan, the rule stays as it is today (bnmk decision 5).
9. **Format.** The CNC record gets `change_setup` (one record bump, the next after slice 4c's
   own points, so 17 → 18). The page copy (`profile_copy.rs`) gets the same key. A new feature,
   `cnc.tool_change` v1, has level **readonly** and `used` when a copy holds a description. That
   follows the `cnc.program_lines` precedent: an older build in view only cannot export or send
   a job that ignores the sensor or the plate position. The golden is
   `tests/fixtures/cnc_tool_change_v1.curvyo`, plus the older-reader test. `format_version`
   does not change.
10. **Homed machine required.** A description makes every change use `G53` machine positions:
    the safe Z, the change position, the plate, the sensor and the route. On an unhomed machine
    those are relative to where it powered up. So the connector refuses `Start` of a job with a
    `ChangePlan` while `Status.homed` is false, with the existing `ErrorCode::HomeRequired`
    (bnmk decision 2). An exported file says so in its header comment:
    `(Tool change needs a homed machine)`. This narrows sznq's "no travel check when unhomed"
    (adrs note 15) for planned jobs only.
11. **Dialects.** Goldens `cnc_grbl_toolchange_a.nc` to `_d.nc` and `cnc_grblhal_toolchange_a.nc`
    to `_d.nc`. The other dialects ignore `change_setup`, so their `t049` goldens pass
    unchanged, and the scenario row says "Manual only, no live link" (S7-C21).

## Consequences

- The writer, the guide and the Play bar read one `ChangeSequence`, so S7-C18 holds by
  construction. S7-C3 (no XY move below the safe Z) is a test that parses every golden, and the
  writer checks it too.
- The work-Z rule in `change_height` stays only for files without a plan.
- The virtual GRBL must print `[PRB:x,y,z:1]` after every `G38.2`, `$#` must print the real
  `TLO` and the last `PRB` (today both are fixed text), and a probe contact must be scriptable
  (S7-C22). That is the implementer's work in `virtual_grbl/`.
- **Risk:** `MachineTravel` assumes GRBL's negative space unless the controller's travel was
  read. A machine homed to the positive end (`HOMING_FORCE_SET_ORIGIN`) checks against the
  wrong box until `$130`..`$132` and the homing direction have been read. The check then
  refuses a valid description and never accepts an invalid one. Permit over refuse means the
  message says so.
- **Open, not built:** grblHAL's expressions (`#5063`) could make scenario C file-complete. That
  is to verify on SIM-T4 and is a later change.

**2026-12-25 (bkdk slice 1b, Frage vg4t B, S1b-C25):** for a machine that is connected, the record holds a copy of the config the connector holds, and Send writes from the connector's config (the page's job goes as canonical text, bkdk S1b-C20); a config the connector holds and the app takes is a change of the record like a local edit, and R4's offer "Update <n> pages" (ADR 0098 decision 5) is made after it, too; the pages keep their copy until it is pressed. The mechanism of this ADR is unchanged.
