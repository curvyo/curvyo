# ADR bnmk: The tool-change guide as a state machine at the connector

**Status:** Proposed 2026-12-14 (architect). This is ADR `tool-change-guide-state` of
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 7 (S7-C9 to S7-C20). No customer decision is needed: the "reported or confirmed" rule is
the spec's ("What Curvyo can know"), and Frage 4n3k A sets the member rule. Wire shapes,
module places and the failure codes are **(Proposal)**. It runs the sequence of
[ADR 5r7c](5r7c-tool-change-description-sequence-and-tool-length.md), and slice 9 extends it
([ADR qyhc](qyhc-atc-sequence-and-tool-change-pane.md)). It extends ADR 0035 and ADR 0071,
with additive messages.

## Context

- The connector holds a job at each `M0` (CN41) and reports only `Status.tool_change`, the
  comment.
- Resume is the release. A member's Resume waits for an owner (0071).
- The guide must:
  - mark a row **Automatic** only from a controller report (S7-C12);
  - refuse to release before every **You** row is confirmed (S7-C14, S7-C16);
  - log each confirmation with its client (S7-C20);
  - look the same to every client, `curvyoctl` included;
  - be drawn without a connector in the Play bar (S7-C18).
- A probe failure is `ALARM:4` or `ALARM:5`. GRBL then aborts the stream and needs `$X`
  (S7-C9).

Options:

- **A. The app runs the guide; the connector only logs.** Rejected:
  - two windows would disagree;
  - `curvyoctl resume` would bypass every row;
  - the reports reach the app second-hand.
- **B. The connector runs the guide from a plan the app sends with the job** (chosen). The
  connector sees the reports first, gates Resume and logs. The pure machine lives in
  `connector-core`, so the editor can also run it offline for the Play bar.
- **C. Structured comments in the job file as the plan.** Rejected: a comment would become a
  command channel, and a foreign file could trigger connector actions.

## Decision

1. **`connector-core/src/change_guide/`** (pure, wasm32):
   - `plan.rs` defines `ChangePlan { changes: Vec<PlannedChange> }`.
   - `PlannedChange { tool: u32, holds: Vec<PlannedHold>, measure: Option<MeasurePlan>,
     safe_z: Millimetres, change_at: Option<[Millimetres; 2]> }`, all in machine coordinates.
   - `PlannedHold { line: u32, rows: Vec<Row> }`. `line` is the 1-based line of the job text,
     the same count `Refused.line` and `Progress` use. `prepare` keeps one prepared line per
     job line (a comment line becomes an empty line and is never sent), so the editor's
     numbering and the connector's are the same and need no mapping.
   - `MeasurePlan { lines: Range<u32>, kind: Plate | Sensor { reference: bool } | OnStock }`,
     whose lines are replayed on Retry.
   - `rows.rs` holds `Row` (closed, one per S7-C11 row):
     - Automatic: `Stopped`, `AtChangePosition`, `ZSafe`, `ProbeTouched`, `LengthStored`,
       `ZSet`;
     - You: `SpindleOff`, `MotorsHeld`, `ToolIn`, `ClipOn`, `ClipOff`, `ZIsSet`, `Measure`,
       `Release`.
     - `Row::actor()` is a `match`, so a row's actor cannot be configured.
   - `machine.rs` holds the `Guide` state machine:
     `fn step(&mut self, ev: GuideEvent) -> Vec<GuideAction>`.
     - Events: `HoldReached(line)`, `Report { state, mpos, accessory: Option<Spindle>,
       probe_pin }`, `Probe(Option<[f64; 3]>)`, `Tlo(f64)`, `Confirm(Row, client)`,
       `Jogged`, `Homed`, `Alarm(u16)`, `ErrorLine(u16)`, `Door`, `Stop`, `Lost`, `Retry`.
     - Actions: `Send(String)`, `ReadOffsets` (`$#`), `Unlock` (`$X`), `ReplayMeasure`,
       `Resume`, `Log(String)`.
     - Tolerances: 0.05 mm for a reported position (spec), 0.01 mm for the TLO read back.
   - `view.rs` holds `GuideView { change: u32, tool: u32, rows: Vec<(Row, RowState)>, failure:
     Option<Failure> }`, where `RowState ∈ { Waiting, Done, Confirmed, Failed }`.
     - `fn offline(plan) -> Vec<GuideView>` builds the Play bar's rows with every row Waiting.
2. **Wire, additive.**
   - `SubmitChangePlan { job_id, plan }` goes after `SubmitJob` and before `Start`, owner or
     sender. An older connector answers `UnknownType`. The app then sends A, B and D as plain
     holds, as today, and refuses C, which needs the connector (5r7c decision 7).
   - `Start` of a job with a plan is refused with `HomeRequired` while the controller is not
     homed (5r7c decision 10).
   - `ConfirmChangeRow { row }` is owner only (access kind `Motion`) (a member gets `OwnerRequired`, never a wait).
     Each confirmation is logged in `admin.log` as `change-confirm <job> <tool> <row> <client>`.
   - `Status.change: Option<GuideView>` is sent to every client (S7-C20: members see it read
     only).
   - `ErrorCode::ChangeNotConfirmed`: `Resume` at a planned hold is refused until every You row
     of that hold is confirmed. `Release` and `Measure` are the Resume of the last hold and of
     the change hold. The refusal names the first open row. Holds without a plan resume as
     today.
3. **Automatic rows follow reports only.**
   - `Stopped`: `Idle` with an empty queue, which is the existing hold detection.
   - `AtChangePosition`: `MPos` within 0.05 mm of `change_at`.
   - `ZSafe`: `MPos.z` within 0.05 mm of `safe_z`.
   - `ProbeTouched`: `[PRB:...:1]`.
   - `LengthStored`: `[TLO:]` from `$#` equals the sent offset within 0.01 mm.
   - `ZSet`: `$#` after the `G10` shows the work Z offset expected from `PRB` and the thickness.
   - A send changes no row (S7-C12).
   - **No You row is offered before** `Stopped` is done and, when the controller sends `A:`,
     the report shows no `S` or `C` (S7-C13). Until then the hold shows only its Automatic
     rows.
   - `$1` for "Motors are held" comes from the cached `SettingsRead`. The guide shows it as the
     setting and never as a state (S7-C15).
4. **The measure hold, scenario C.**
   - On `HoldReached` with `MeasurePlan::Sensor`, the guide takes the last `Probe` contact.
   - For the reference it stores `z_ref` for this job id and sends `G43.1 Z0`.
   - Otherwise it sends `G43.1 Z<z − z_ref>`, then `$#`, and marks `LengthStored` on the
     matching `Tlo`.
   - Only then is `Release` offered.
   - **Zero Z during a hold of a C job** (allowed by S7-C14) makes the fitted tool the new
     reference, so the length is never applied twice:
     - the connector sends `G49` before the `G10 L20 P<n> Z0`;
     - it marks this change's measure as `reference: true`;
     - the measure then stores `z_ref` from this tool's contact and sends `G43.1 Z0`;
     - later changes are measured against it.
   - `z_ref` lives for the job run. `RestartFromLine` into a C job snaps back to the first line
     of the reference run, or of the change being restarted, so the offset is measured again
     and never assumed. The preamble's `G49` would otherwise clear it.
5. **Resume.** The resume line after a jog or Home in a planned hold is `G53 G0 Z<safe_z>`
   (5r7c decision 8). A jog or Home resets `AtChangePosition` to Waiting and leaves every You
   row as it is (S7-C14).
6. **Failure paths.**
   - `ALARM:4`, `ALARM:5` or an `error:` on a line inside `measure.lines` puts the guide in
     `Failure::ProbeNoContact { text }`, and the job stays Paused, not Done.
   - The ways forward are Jog, Home, **Retry** and Stop.
   - **Retry** (owner) sends `$X`, then `G53 G0 Z<safe_z>`, then replays `measure.lines` as a
     connector-run segment on the restart machinery. The replay is the same bytes, so the same
     travel bound applies (S7-C9).
   - Nothing after the probe line is sent while the failure stands.
   - `Pn:P` already set at `HoldReached` for a measure gives `Failure::ProbeClosed`: the probe
     line is not sent and the guide waits for the operator (S7-C10).
   - Any other alarm, a door, an e-stop, Stop or a lost connection **ends** the guide:
     - every You row is cleared;
     - the job ends as today;
     - nothing resumes by itself;
     - a restart of the change begins at its first row (S7-C17).
   - Each `Failure` code has one string in the app's table. A test fails on a code without one
     (S9-C20 reuses the table).
7. **Where things sit.**
   - The connector's job machine (`machine/change.rs`) owns one `Guide` per running job.
   - `connector-io` `grbl/tool_hold.rs` feeds it events and carries out its actions on the link.
   - `grbl/reply.rs` parses `[PRB:]`, `[TLO:]` and `A:`.
   - The editor (`curvyo-editor-wasm` `session/tool_change.rs`) maps cnc-core's
     `ChangeSequence` and the written line numbers to a `ChangePlan`. It is the only mapping,
     with one exhaustive `match`.
   - It renders `GuideView` for the Operations guide and `offline()` for the Play bar. One
     string table serves both (S7-C18).

## Consequences

- `curvyoctl` gets nothing new. A Resume from it is refused the same way until the rows are
  confirmed in the app.
- Jobs from older apps (no plan) behave exactly as today.
- **Risk:** the plan and the file must agree on line numbers. The editor builds both from the
  same write pass, and the connector refuses a plan whose hold lines are not `M0` lines of the
  job text (`Error { Malformed }`).
- **Risk:** `A:` is sent by GRBL 1.1 only with spindle or coolant on (to verify, SIM-T1). Its
  absence is then read as "no report" and never as "off".
