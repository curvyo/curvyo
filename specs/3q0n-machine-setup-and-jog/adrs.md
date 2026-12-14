# ADRs for machine setup and jog (slices 1 to 9, 10a to 10c, 11, 12, 14, 15, 16)

Architect, 2026-12-13; slices 4, 4c, 4b, 5 and 6 added 2026-12-14, slices 7, 8 and 9 later the same
day, slices 10a to 10c, 11, 12, 14, 15, 16 and the simulator integration last that day (section
"Later slices"). Everything here is a **(Proposal)** unless it quotes an ADR, a criterion or a
customer answer. Slice 13 (camera) has no ADR: it is blocked on `0120`.

## New ADRs

| ADR | Decides for this feature (one line) | Slice |
|---|---|---|
| [fv64](../../docs/adr/fv64-machine-settings-read-and-write-through-the-connector.md) | Raw `$` table on `SettingsRead`; `WriteSettings` → `SettingsWritten` (per-row outcome plus a fresh table); the connector re-reads, writes only changed rows, stops at the first refusal and logs old and new values; owner-only, never waits; catalogue, `$$` file and diff in `connector-core`; `curvyoctl settings get/set/export/import/diff` | 1 |
| [me2y](../../docs/adr/me2y-machine-pane-as-a-side-pane-with-session-state.md) | One side-pane slot (enum) in the frontend; the Machine pane's table model per profile in the editor-wasm session, its rules in core, its I/O in `curvyo-app`; session only, no project content | 1, 1b, 2, 3 |
| [s0nm](../../docs/adr/s0nm-setup-assistant-answers-and-class-table-in-library-core.md) | Answers (`shape`) in the laser and CNC records (record bump, no page copy, no feature); a `const` class table with start/typical/cap and `why`; a pure `propose` in `library-core`; S4 holds by type; the `$` mapping in editor-wasm | 1b |
| [xw54](../../docs/adr/xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md) | `[locks]` in `connector.toml` (config format 5); lock from anywhere by `curvyoctl`; unlock only when local (loopback or the host's own address) **and** the client is `curvyoctl`; the app gets `LockedAtConnector`; `ApplyConfig` cannot remove locks; locked rows get zero bytes | 2 |
| [hg07](../../docs/adr/hg07-program-lines-in-the-machine-profile.md) | Header and footer lines in the profile record and page copy, with features `laser.program_lines` and `cnc.program_lines` (readonly); a closed list of `{name}`s; warnings only; decimals, arc accuracy and a start-up line left out | 3 |
| [3yy1](../../docs/adr/3yy1-jog-pad-in-the-machine-pane-with-typed-step-and-speed.md) | The pad moves into the Jog tab and the footer pad is deleted (amends me2y decision 2); `JogBy` for typed values; pure `typed_jog` clamp with words; Z in `TravelBox` | 4 |
| [sznq](../../docs/adr/sznq-jog-points-work-zeros-and-machine-moves.md) | `ReadPoints`/`SetPoint`; `SetZero` on the active system; `MovePath` of `$J=G53` legs; `go_legs` in core; point lock keys (config format 6); own points record-only; `curvyoctl points` | 4c (and 4b) |
| [k08s](../../docs/adr/k08s-setup-test-run-levels-pattern-and-restore.md) | `levels` and the run state machine in `library-core`; `test_pattern` in `connector-core`; the app drives Write and `MovePath`; restore on Stop unless Keep | 4b |
| [w7dv](../../docs/adr/w7dv-jog-input-arming-for-keyboard-and-gamepad.md) | Gamepad API and keys in the webview; pure `JogDevices` and `ArmClock` in `connector-core`; no new dependency | 5 |
| [2sak](../../docs/adr/2sak-connector-input-hooks-jog-device-at-the-connector.md) | `connector-input-hooks`: long-running input hook with a minted token, connector-side arm, `curvyoctl hook` and `jog`; std-only evdev; FIFO, uinput and QEMU tests | 6 |
| [5r7c](../../docs/adr/5r7c-tool-change-description-sequence-and-tool-length.md) | `ChangeSetup` (scenarios A to D) in the CNC record and copy, feature `cnc.tool_change` readonly; one pure `ChangeSequence` for writer, guide and Play bar; all moves and holds in the file; scenario C's `G43.1` value inserted by the connector; no description = today's bytes | 7 |
| [bnmk](../../docs/adr/bnmk-tool-change-guide-state-at-the-connector.md) | The guide runs at the connector from a `SubmitChangePlan`; Automatic rows only from reports; owner `ConfirmChangeRow`, logged; `ChangeNotConfirmed` gates Resume; probe failure keeps the job paused with Retry; offline rows for the Play bar | 7 (and 9) |
| [qhxy](../../docs/adr/qhxy-machine-database-vendored-from-a-pinned-release.md) | `curvyo/machine-database` (CC0, TOML, `{ v, src, at }`); a vendored copy with `PIN` in `library-core`, script and CI pin check, no git dependency; bad entry fails the gate; assistant tool-change steps in `cnc-core`; `ProbeZ` | 8 (moved to `1n95`, 2026-12-14; superseded in part by 5wxg) |
| [qyhc](../../docs/adr/qyhc-atc-sequence-and-tool-change-pane.md) | `ChangerSetup` with path Written (moves, drawbar `M7`/`M8`, You rows) or ControllerMacro (grblHAL `T<n> M6`, actor Controller); route check with unknown fixture tops flagged; `SidePane` `toolChange` | 9 |
| [rgmg](../../docs/adr/rgmg-linuxcnc-live-controller-and-file-settings-sources.md) | LinuxCNC kind over `linuxcncrsh` (Stop only); the enum `SettingsSource` and `KeyKind`; byte-preserving INI, diff before Confirm, hash check, verified backup, atomic rename | 10a |
| [xc9v](../../docs/adr/xc9v-smoothie-and-duet-settings-sources.md) | Smoothie per-key `config-set` with read-back; Duet `config.g` parameters with the file flow; two more enum arms | 10b, 10c |
| [p4a3](../../docs/adr/p4a3-axis-calibration-and-laser-power-tests.md) | Calibrate step, Mark legs and ticks, Write with `base` and `reason`, `curvyoctl settings calibrate`; ramp as a one-row recipe, `FireTest` with the connector's `M5`, records in the laser profile | 11, 12 |
| [je51](../../docs/adr/je51-measure-and-correct-one-proposal-function.md) | One pure `correct` for steps, watts and offsets; tolerance, second entry, drift | 14 (used by 11, 12, 16) |
| [eaet](../../docs/adr/eaet-workholding-keep-out-in-route-and-toolpath.md) | Fixture height feature, one `crossings` for toolpath, route and probe legs, Raise over fixtures on rapids only | 15 |
| [658s](../../docs/adr/658s-workpiece-probing-cycles.md) | `Probe` leg message, pure cycles in `cnc-core`, two contacts, Apply through `SetPoint` | 16 |
| [g98j](../../docs/adr/g98j-simulator-integration-nightly-process-tests.md) | `curvyo/machine-simulations` as a pinned nightly process; skip locally, fail when required | all `[sim #n]` |

## ADRs this feature depends on

- [0035](../../docs/adr/0035-machine-connector-protocol.md) and [0071](../../docs/adr/0071-connector-api-ctl-and-maintenance-mode.md):
  protocol 1, roles, the access table, `curvyoctl`, `admin.log` and Reset. The new messages are
  additive.
- [0038](../../docs/adr/0038-machine-profile-records.md), [0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md)
  and [0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) §4 and §8:
  records, the page copy, shared record parts in `library-core`, and no `cnc-core` → `connector-core`
  edge.
- [0107](../../docs/adr/0107-desktop-app-starts-a-local-connector.md): the app's own connector on
  loopback, which is why the client kind matters for unlock.
- [dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md): only
  slice 3 adds project content; slices 7 and 9 add `cnc.tool_change` and `cnc.tool_changer`.

## Crate and module layout (no new crate, no new dependency)

`curvyo-connector-core` (pure, wasm32):
- `settings_table.rs`: `SettingKey`, `SettingText`, `WriteValue`, `SettingsTable`,
  `SETTING_TOLERANCE`, `same`. `ControllerSettings::from_table` moves here from io `grbl/settings.rs`.
- `settings_catalogue.rs` and `settings_units.rs`: names, groups, units, editor kinds, typed
  values.
- `settings_text.rs`: `write_text`, `read_text` (returns `skipped_lines`), `diff`.
- `settings_lock.rs` (slice 2): `SettingLock`, `LockChange`, `ClientKind`, `lock_change(..)`.
- `message.rs`: the variants only, namely `WriteSettings`, `SettingsWritten`, `LockSettings`,
  `UnlockSettings`, `GetSettingsLocks` and `SettingsLocks`, plus the new fields `table` and `locks`
  on `SettingsRead`, and the error codes `LockedAtConnector` and `UnlockLocalOnly`.
- `access.rs`: kind `Setting`.
- `machine/settings_write.rs`: `settings_write_refusal()`, sharing its wording with the read.
- `config.rs`: `locks`, and `needed_format()` returning 5 when there are locks.

`curvyo-connector-io`:
- `grbl/settings_write.rs` and `hub/settings_write.rs`, each mirroring its `settings_read`
  sibling.
- The hub's lock calls and the `ApplyConfig` lock check.
- The session computes `Origin { kind, local }` from `Hello` and the peer and local addresses.
- `client::connect` takes the client kind.

`curvyo-connector-ctl`:
- `settings.rs`, the verb `settings` with the sub-verbs `get`, `set`, `export`, `import` and
  `diff` (slice 1) and `lock`, `unlock` and `locks` (slice 2).
- One row in the `args.rs` table.

`curvyo-library-core`:
- `machine_shape.rs`, `setup_units.rs`, `setup_classes.rs` and `setup_assistant.rs` (slice 1b).
- `program_lines.rs` (slice 3).

`curvyo-laser-core` and `curvyo-cnc-core`:
- The record reads and writes `shape` (1b) and `program_header`/`program_footer` (3), with one
  record bump per family per slice.
- The copy and the writers take the program lines (3).

`curvyo-document-core`:
- `features.rs` and `features_used.rs` gain `laser.program_lines` and `cnc.program_lines`
  (slice 3 only).

`curvyo-editor-wasm`:
- `session/machine_pane/`, holding `SettingsModel`, the rows view, the enabling, Load and Save,
  and `assistant.rs` (the `Target` → `$` key map).

`curvyo-app`:
- `connector_write_settings` beside `connector_read_settings`.

`frontend`:
- The `SidePane` slot, which replaces `usePaneExclusion`.
- The `MachinePane` component with its tabs.
- The jog pad moves into the Jog tab, and the Operations footer pad is deleted in slice 4
  (ADR 3yy1; corrected 2026-12-14: slices 1 to 3 leave the footer pad as built).

## Public API sketch (core)

```rust
// curvyo-connector-core
pub struct SettingKey(String);                  // "$110"; FromStr takes "110" or "$110"
pub struct SettingText(String);                 // controller's text as read, printable, <= 255 B
pub struct WriteValue(String);                  // decimal number only, <= 32 B: the only written value
pub struct SettingsTable(BTreeMap<SettingKey, SettingText>);
pub const SETTING_TOLERANCE: f64 = 0.0005;
pub fn same(a: &SettingText, b: &SettingText) -> bool;
pub fn write_text(table: &SettingsTable, comment: Option<&str>) -> String;
pub fn read_text(text: &str) -> ReadText;       // { table, skipped_lines: Vec<u32> }
pub fn diff(base: &SettingsTable, other: &SettingsTable) -> Vec<Change>;
pub fn entry(key: &SettingKey) -> Option<&'static CatalogueEntry>;
pub struct SettingWrite { pub key: SettingKey, pub value: WriteValue, pub base: Option<SettingText> }
pub enum Outcome { Written, Unchanged, Refused { text: String }, Locked, Changed, NotSent }
pub enum ClientKind { App, Ctl }
pub enum LockChange { Add, Remove }
pub fn lock_change(change: LockChange, role: Option<Role>, kind: ClientKind, local: bool)
    -> Result<(), ErrorCode>;
impl Machine { pub fn settings_write_refusal(&self) -> Option<String>; }

// curvyo-library-core
pub struct MachineShape { /* Option<Answer<T>> per question */ }
pub fn propose(shape: &MachineShape, current: &CurrentValues) -> Vec<Proposal>;
pub enum Target { MaxRate(Axis), Acceleration(Axis), JunctionDeviation, HomingFeeds(HomingFeed) }
pub struct ProgramLines { pub header: Vec<String>, pub footer: Vec<String> }
pub fn flags(line: &str, max_line: usize) -> Vec<LineFlag>;
```

## Notes for the lead and the product owner (deviations and conflicts)

1. **Client kind:** it travels in `Hello.software` and not in `Authenticated` as the spec
   suggests; the connector needs it, the client does not (xw54).
2. **"Local":** loopback **or** the host's own address, not "a second loopback listener". The
   result is the same for the maker, with less surface (xw54).
3. **Assistant answers** are record-only content (record bump, no project feature), not "new
   project content" as the spec's slice 1b says (s0nm).
4. **Homing:** a "yes" to limit switches proposes only the homing feeds and pull-off (`$24`,
   `$25`, `$27`). `$21` and `$22` stay the maker's, which reads question 5 together with S4. The
   product owner should confirm or correct this (s0nm).
5. **Slice 3** keeps header and footer only. Decimal digits, arc accuracy and the start-up line
   are left out (hg07). The product owner trims the slice's demo list, or the customer asks for
   them.
6. **Tab memory** is "per session" in the spec but "on this computer" in `ux-notes.md` §1.
   Either is frontend state (me2y); the UX note and the spec need to agree.
7. **Write in `Ready`:** the spec allows it. The implementer verifies that `Start` checks the
   cached `$30` and `$32` again, or refuses writes in `Ready` (fv64, Risk).
8. **`$10` and `$13`:** these rows are writable only if the connector's status parser copes with
   every value. If it does not, they are read-only in Curvyo (fv64, Risk).
9. **Reset:** a full Reset deletes the locks. This is accepted because the connector then needs a
   start at the host (xw54).
10. **Foreground mode** holds locks in memory only. The "survives a restart" criterion is tested
    in configured mode (xw54).
11. **`ApplyConfig`** adds or removes locks only under the same rule as `settings lock` and
    `settings unlock`. The app's own sidecar file (`LocalSettings::apply`) carries `locks` through
    unchanged (xw54 decision 6).

## Slices 4, 4c, 4b, 5 and 6: module layout and API sketch (2026-12-14)

No new crate. No new dependency: `Cargo.lock` stays unchanged through slice 6 (S6-C1); the
uinput helper is `scripts/uinput_replay.py` (Python standard library), the QEMU job's tools are CI
tools. Slice 6 also depends on [gy9m](../../docs/adr/gy9m-connector-hooks.md) (folders, verdict,
spawn, audit).

### Slice 4 (ADR 3yy1)

- `curvyo-connector-core`: `jog_entry.rs` (`typed_jog`, `TypedJog`, `JogClamp::words`,
  `EntryError`); `jog.rs` `TravelBox` gains Z (`$132`); `message.rs` the arm `JogBy`;
  `access.rs` `JogBy` is `Motion`; `machine/jog.rs` takes `(distance, feed)` for both variants.
- `curvyo-connector-io`: `grbl/jog.rs` clamps Z when homed; `session/motion.rs` and
  `hub/motion.rs` route `JogBy` like `Jog`.
- `curvyo-app`: `connector_jog.rs` sends `JogBy` for typed values.
- `curvyo-editor-wasm`: `session/machine_pane/jog.rs` (enabling per role and state, the laser
  Z refusal, calls `typed_jog`).
- `frontend`: `panel/JogPad.tsx` moves to `machinePane/JogTab.tsx`; `MachineControls.tsx` loses
  the footer pad and its toggle; the toolbar Jog button opens `machine { tab: "jog" }`.

```rust
JogBy { axis: JogAxis, direction: JogDirection, distance: Millimetres, feed: Feed, hold: bool }
pub fn typed_jog(step: &str, speed: &str, axis: JogAxis, table: &ControllerSettings)
    -> Result<TypedJog, EntryError>;
```

### Slice 4c (ADR sznq)

- `curvyo-connector-core`: `points/` (`PointKey`, `PointSet`, `AxesPick`, `PointsTable`,
  `text.rs` `read_points`, `line.rs` `line`, `go.rs` `go_legs`, `lower_leg`, `GoTarget`, `Head`);
  `move_path.rs` (`Leg`, `check_path`, `PathError`; the travel is 3yy1's `TravelBox` with Z);
  `machine/points.rs`,
  `machine/move_path.rs`; `settings_lock.rs` `LockKey`; `config.rs` `needed_format()` 6 for a
  point lock key; `ErrorCode::OutsideTravel`.
- `curvyo-connector-io`: `grbl/points.rs` (`$#`, `$G`, the set lines), `grbl/path.rs` (legs as
  `$J=G53` lines, `0x85`), `hub/points.rs`.
- `curvyo-connector-ctl`: `points.rs` (`list`, `set`, `active`, `go [--raise] [--lower]`,
  `clear`); `settings lock|unlock` accept point keys.
- `curvyo-library-core`: `reference_points.rs` (the record part); the laser and CNC records bump
  once each, after slice 3's bump; no page copy, no feature.
- `curvyo-app`: `connector_points.rs`. `curvyo-editor-wasm`: `session/machine_pane/points.rs`.

```rust
ReadPoints -> PointsRead { points: PointsTable, locks: Vec<SettingLock> }
SetPoint { key: PointKey, how: PointSet } -> PointsWritten { outcome: Outcome, points: PointsTable }
MovePath { legs: Vec<Leg> }               // Jogging; JogKeep, JogStop, Stop as a jog
pub fn go_legs(target: GoTarget, points: &PointsTable, at: [f64; 3], head: Head,
               rates: [Option<Feed>; 3]) -> Result<Vec<Leg>, GoError>;
```

### Slice 4b (ADR k08s)

- `curvyo-library-core`: `setup_test_run.rs` (`Level`, `levels`, `TestRun`, `RunEvent`,
  `RunAction`, `step`).
- `curvyo-connector-core`: `test_pattern.rs` (`test_pattern` → `Vec<Leg>`).
- `curvyo-editor-wasm`: `session/machine_pane/test_run.rs` (one `TestRun` per profile, `Target`
  to `$` key through `assistant.rs`).
- No connector change beyond slice 4c's `MovePath`.

```rust
pub fn levels(class: &ClassRow, current: &CurrentValues, axes: &[Axis]) -> Vec<Level>;
pub fn step(run: &mut TestRun, event: RunEvent) -> Vec<RunAction>;
pub fn test_pattern(start: [f64; 3], size: [Millimetres; 2], axes: PatternAxes,
    within: Option<&TravelBox>, feed: [Feed; 3], z_top: Option<Millimetres>) -> Vec<Leg>;
```

### Slice 5 (ADR w7dv)

- `curvyo-connector-core`: `jog_arm.rs` (`ARM_IDLE`, `ArmClock`, shared with slice 6);
  `jog_devices.rs` (`DeviceId`, `Mapping`, `Input`, `JogOut`, `JogDevices`).
- `curvyo-editor-wasm`: `session/machine_pane/devices.rs` (one `JogDevices` per window).
- `frontend`: `lib/jogDevices.ts` (the `getGamepads()` loop, keys, focus; turns `JogOut` into the
  existing jog calls); mapping and deadzone in `localStorage`.

### Slice 6 (ADR 2sak)

- `curvyo-connector-core`: `input_event.rs` (`decode`, `InputEvent`, `DialMap`);
  `settings_lock.rs` `ClientKind::Hook`, `ArmChange`, `arm_change`; `config.rs` `[[inputs]]`
  (`InputConfig`, at most 1) and `needed_format()` 7; `message.rs` `ArmJog`, `DisarmJog`,
  `GetJogArm`, `JogArm`, `Status.hook_armed`, `ErrorCode::ArmLocalOnly` and `NotArmed`;
  `access.rs` kind `Arm`; `machine/jog_arm.rs` (`hook_arm`, the disarm causes); `Peer.hook`.
- `curvyo-connector-io`: `hooks/jog_input.rs` (device scan, std reads, the client loop);
  `hooks/inputs.rs` (start, stdin token, back-off restart); the session marks `hook` peers from
  the client record; the client store mints and revokes the hook's client.
- `curvyo-connector-server`: `src/bin/curvyo-hook-jog-input.rs`; `tests/input_hook.rs` (FIFO,
  every push) and `tests/input_hook_uinput_nightly.rs`.
- `curvyo-connector-ctl`: `hook.rs` (`add`, `remove`), `jog.rs` (`arm`, `disarm`, `status`).
- CI: the nightly job `connector-pi (nightly)` (aarch64 build, QEMU guest, systemd unit with
  the `DeviceAllow=char-input r` drop-in). `scripts/uinput_replay.py`.

```rust
pub fn arm_change(change: ArmChange, role: Option<Role>, kind: ClientKind, local: bool)
    -> Result<(), ErrorCode>;
pub fn decode(record: &[u8; 24]) -> InputEvent;
ArmJog | DisarmJog | GetJogArm -> JogArm { armed: bool, remaining_s: Option<u32>, by: Option<String> }
```

### Config and record numbers

| What | Today | After |
|---|---|---|
| `connector.toml` format | 5 (locks) | 6 with a point lock key (4c), 7 with `[[inputs]]` (6) |
| Laser / CNC record format | 12 / 15 (1b), +1 each in slice 3 | +1 each in slice 4c (own points) |
| `format_version` | unchanged | unchanged (no slice of 4 to 6 adds project content) |

## Notes for the lead and the product owner, slices 4 to 6 (deviations and conflicts)

12. **Go to bytes (S4c-C7, C8, C9):** the connector writes `$J=G53 ... F<max rate>` jog lines,
    not `G53 G0`, so `0x85` cancels them without losing the position and the dead man applies
    (S4c-C11). The product owner rewrites the three criteria's bytes; the meaning is unchanged
    (sznq).
13. **`curvyoctl points go`** needs `--raise <mm>` (the Change height) on a machine whose cached
    `$32` is not laser mode, since `curvyoctl` has no profile (S4c-C14 names no such option).
14. **Zero XY / Zero Z** write the **active** system: the connector reads `$G` right before and
    writes `P<n>` of the answer. The `G10` line changes only when a maker activated another
    system; a `$G` read now precedes it (S4c-C5, S4-C10 "same bytes").
15. **Unhomed with homing off** (`$22=0`), nothing checks Go to or a jog against the travel; the
    controller's soft limits, if any, do (S4c-C12, permit over refuse).
16. **Lock "everything"** (`settings lock --all`) keeps slice 2's meaning, the `$` keys only;
    point keys are locked by name, so "Lock everything" never blocks Zero XY or Zero Z. A lock on a work zero's own key does block Zero XY and Zero Z while that system is active (lead, 2026-12-14, after the tester's finding). Locking
    them with `--all` would change accepted slice 2 behaviour and is the customer's call.
17. **Test run on a lost connection:** the previous values live in the editor session only; after
    an app restart, Restore previous values is gone and Settings shows the level as read (S4b-C10
    is met for a reconnect, not for a restart).
18. **One held jog at a time** over all devices and one axis at a time from a stick (w7dv).
19. **Linux gamepads** depend on WebKitGTK's Gamepad API; a spike verifies it before slice 5.
20. **Input hook at the connector:** at most one per machine; dial, buttons and D-pad only, no
    analog sticks and no keyboard (each needs an `ioctl`); the hook's client starts as an owner;
    S6-C2's member case is set by changing that client's role (2sak).
21. **ADR me2y decision 2** still says the pad moves in slice 1; ADR 3yy1 amends it and the index
    row says so (me2y's text was not edited).
22. **S6-C1 "installed only through `curvyoctl hook add`":** under gy9m, root installs a hook
    (ours ship with the connector package); `hook add` only enables an installed one by name
    and mints its token. The product owner rewords S6-C1.
23. **`ReadPoints` is owner-only** (slice 4c "owner-only throughout"), unlike `ReadSettings`,
    which any paired client may send.
24. **Go to's two-step Z rule** is enforced in `go_legs` (app and `curvyoctl`), not by the
    connector, which cannot tell a mill from a laser and must let the mill's test run move Z.

## Slices 7, 8 and 9: module layout and API sketch (2026-12-14)

No new crate and no new dependency. `Cargo.lock` and `deny.toml` stay unchanged. The machine
database is a vendored copy, not a git dependency (qhxy). Slice 7's Retry reuses the
connector's existing `RestartFromLine` machinery; slice 9 names [gy9m](../../docs/adr/gy9m-connector-hooks.md)
only as the way out for a drawbar on another output (not built).

### Slice 7 (ADRs 5r7c, bnmk)

`curvyo-cnc-core`:
- `change_setup.rs`: `ChangeSetup`, `Scenario`, `Measure`, `MachineXy`, `MachineZ`, `WorkXy`,
  `SpinDownS`, `MachineTravel`, `SetupError`, `check`.
- `change_sequence.rs`: `ChangeSequence`, `Step`, `StepKind`, `Actor`, `ReferenceRun`,
  `sequence`.
- `gcode/setup_change.rs`: `ChangeStyle::Setup`.
- `profile_file.rs` and `profile_copy.rs`: the key `change_setup`.
- Goldens `cnc_grbl_toolchange_{a,b,c,d}.nc` and `cnc_grblhal_toolchange_{a,b,c,d}.nc`.

`curvyo-document-core`:
- `features.rs` gains `cnc.tool_change` v1, readonly.
- Golden `cnc_tool_change_v1.curvyo`.

`curvyo-connector-core`:
- `change_guide/{plan,rows,machine,view}.rs`.
- `message.rs`: `SubmitChangePlan`, `ConfirmChangeRow`, `Status.change`,
  `ErrorCode::ChangeNotConfirmed`.
- `access.rs`: `ConfirmChangeRow` is `Motion`, so owner only.
- `machine/change.rs`: one `Guide` per job; Resume gated; the `admin.log` line.
- `virtual_grbl/`:
  - `[PRB:..:1]` after every `G38.2`;
  - `$#` with the real `TLO` and the last `PRB`;
  - a scriptable contact;
  - `A:` as GRBL 1.1 sends it.

`curvyo-connector-io`:
- `grbl/reply.rs` parses `[PRB:]`, `[TLO:]` and `A:`.
- `grbl/tool_hold.rs` feeds the guide and does its actions: `G43.1`, `$#`, `$X`, the replay of
  the measure lines, and the `G53 G0 Z<safe>` resume.

`curvyo-editor-wasm`:
- `session/tool_change.rs` maps a `ChangeSequence` and its line numbers to a `ChangePlan`, and
  renders the `GuideView` rows for Operations and the Play bar from one string table.

`curvyo-app`:
- `SubmitChangePlan` after `SubmitJob`.
- On `UnknownType`, scenario C is refused and A, B and D run as plain holds.

`frontend`:
- The guide's rows in the Operations tab and in the Toolpath Play bar.

```rust
// curvyo-cnc-core
pub struct ChangeSetup { pub scenario: Scenario, pub safe_z: MachineZ, pub change_at: Option<MachineXy>,
    pub spin_down: SpinDownS, pub measure: Measure, pub probe_feed: ProbeFeedMmMin,
    pub max_probe_travel: Length, pub route: Vec<MachineXy> }
impl ChangeSetup { pub fn check(&self, travel: &MachineTravel, stock: Option<&StockTop>) -> Result<(), SetupError>; }
pub fn sequence(setup: &ChangeSetup, run: &ToolRun, start: Option<&ReferenceRun>) -> ChangeSequence;
pub enum Actor { Automatic, You }          // slice 9 adds Controller
// curvyo-connector-core
SubmitChangePlan { job_id: Uuid, plan: ChangePlan }
ConfirmChangeRow { row: Row }              // owner; admin.log
pub fn step(&mut self /* Guide */, ev: GuideEvent) -> Vec<GuideAction>;
pub fn offline(plan: &ChangePlan) -> Vec<GuideView>;
```

### Slice 8 (ADR qhxy): moved to `specs/1n95-open-machine-connector` (customer, 2026-12-14)

Moved out of this feature by ADR 5wxg (supersedes decisions 3 to 5 of qhxy; decisions 1 and 2 stay;
decision 6 is in 1n95 slice F). **This feature adds no `curvyo-library-core/src/machine_db`, no
`curvyo-library-core/machine-database/`, no `profile_from_entry`, no `ProbeZ`, no
`machine-database-pin` CI job and no `scripts/update_machine_database.py`.** The assistant's
`change_assistant.rs` and the Probe message of slice 16 are built where 1n95 and slice 16 say. Notes 34
to 36 below are historic.

### Slice 9 (ADR qyhc)

- `curvyo-cnc-core`:
  - `change_setup.rs`: `Scenario::Changer(ChangerSetup)`, `Pocket`, `Drawbar`, `ChangerPath`;
  - `change_route.rs`: `Obstacle`, `obstacles`, `check`, `LegFlag`;
  - `change_sequence.rs`: the changer steps;
  - the `changer` key in record and copy;
  - goldens `cnc_grbl_atc_route.nc`, `cnc_grbl_atc_route_3.nc` and `cnc_grblhal_atc_m6.nc`
    (that last one is today's `M6` output).
- `curvyo-document-core`: `cnc.tool_changer` v1, readonly; golden `cnc_tool_changer_v1.curvyo`.
- `curvyo-connector-core`:
  - `change_guide/rows.rs`: `Actor::Controller`, `ToolOutOfHolder`, `ToolInHolder`;
  - `change_guide/changer_failure.rs`, whose table is filled from SIM-T4;
  - the `$G` and `$#` read after an `M6` line's `ok`.
- `curvyo-editor-wasm`: `session/tool_change_pane.rs` (`ToolChangeView`).
- `frontend`:
  - `SidePane` gains `toolChange { profileId }`;
  - `components/toolChange/ToolChangePane.tsx` (SVG).

### Config and record numbers, slices 7 to 9

| What | Before | After |
|---|---|---|
| CNC record format | 17 (after 4c) | 18 with `change_setup` (7), 19 with `changer` (9) |
| Laser record format | unchanged | unchanged |
| Project features | `cnc.program_lines` | + `cnc.tool_change` v1 (7), + `cnc.tool_changer` v1 (9), both readonly |
| `format_version` | unchanged | unchanged |
| `connector.toml` format | 7 | unchanged (nothing new in the config) |

## Notes for the lead and the product owner, slices 7 to 9 (deviations and conflicts)

25. **S7-C2, "scenario A byte for byte":** the criterion conflicts with its own new order (spin-down
    dwell, `G53` retract, XY move). This ADR reads it as follows. A profile **without** a
    description writes today's bytes, and that is the guard. A description with scenario A writes
    the new order into `cnc_grbl_toolchange_a.nc`. The product owner rewords S7-C2 (5r7c
    decision 2).
26. **Scenario C cannot be file-complete on GRBL**, because GRBL has no variables. The file
    holds every move and the probe. The connector inserts `G43.1 Z<contact − reference>` at the
    measure hold. In another sender the file stops there with a comment, and the operator sets
    Z again. S7-C6's golden pins the moves and the hold, not an offset value (5r7c decision 6).
27. **S7-C6 "otherwise the stored length difference that the job subtracts from every Z" is
    dropped.** Every GRBL-family controller has `G43.1`, so no dialect needs the second form.
    "VG for the second form" becomes "VG for `G43.1` and the `$#` read-back".
28. **Two holds per measured change** (B, C, D): the change hold, whose last You row is
    "Measure", and the measure hold, whose last You row is "Release". "Release" in S7-C11 and
    S7-C16 is the Resume of the **last** hold. Holds are named by line number in the plan,
    never by their comment.
29. **Plan to the connector:** the guide runs at the connector (bnmk). An older connector answers
    `SubmitChangePlan` with `UnknownType`. A, B and D then run as plain holds, as today, and C
    is refused before sending. This adds behaviour, it changes nothing accepted.
30. **Resume after a jog in a planned hold** goes to `G53 G0 Z<safe>`. Today's
    `change_height()` skips `G53` lines and would go to the cut's safe height (CN41 stays for
    files without a plan).
31. **`RestartFromLine` into a scenario C job** snaps back to the first line of the change (or of
    the reference run), so the tool length is measured again and never assumed.
32. **Fixture heights do not exist before slice 15.** For S8-C10, S8-C12, S9-C3 and S9-C4, an
    unknown fixture top means every crossing of a grown footprint is **flagged** and never
    refused, and "Raise safe Z" is offered only for a known top (the stock's). The "not
    flagged" half of S8-C10 is tested with an injected top. The product owner either accepts
    this or moves slice 15's fixture height before slice 8.
33. **The route check needs the work offset**, because fixtures are in page coordinates and the
    route in machine coordinates. It comes from `Status.work_offset`, or from `G54` of the last
    `ReadPoints`. Without either, the legs show "Not checked". S9-C3's "checked by the writer
    at write time" applies when an offset is known. The goldens pass a fixed offset.
34. **"A bad entry fails the build" (S8-C3, spec slice 8)** means it fails the gate, through the
    tests in `library-core` and the family crates. There is no `build.rs`. The app's Rust loader
    is the authority, and the database repository's Python check is a courtesy.
35. **The database is vendored** in `curvyo-library-core/machine-database/` with a `PIN`, not
    pinned in `Cargo.toml` as S8-C1 says. S8-C1's "check by CI" is the `machine-database-pin`
    job. Renovate opens the pin bump, and a script run on that branch refreshes the copy.
36. **The assistant's trial probe needs a new owner message `ProbeZ`**, because `G38.2` cannot
    be a `$J=` leg (sznq). This is a new protocol surface in slice 8, additive.
37. **ATC tool presence (S9-C7 "unless the description says the machine reports a tool
    presence")** is left out: GRBL's one probe input is the sensor's. The You rows are always
    shown until a machine asks for presence detection.
38. **Path 1 drawbar** on `M7` or `M8` only (GRBL's outputs). Other outputs need a connector hook
    (gy9m) and are outside slice 9. Pockets are approached vertically only.
39. **Every grblHAL ATC fact is an assumption to verify on SIM-T4 / issue #55:** `$341` to `$344`,
    plugin or `tc.macro`, the state while the macro runs, `T` in `$G`, `TLO` in `$#`, and the
    failure codes. No `[VG]` criterion uses them.
40. **Missing ADR `simulator-integration`.** S7-C22 (SIM-T1, SIM-T3) and every `[#55]` criterion
    need the simulators pinned and started in the nightly run. That ADR is not written. It
    should come before slice 7's PR claims the SIM part of S7-C22. Until then, slice 7 is
    verified on the virtual GRBL only.
41. **Virtual GRBL work in slice 7:** `[PRB:]` after `G38.2`, the real `TLO` and `PRB` in `$#`
    (both are fixed text today), and a scriptable contact. This is implementer work in
    `virtual_grbl/` and is part of S7-C22.
42. **A homed machine is required** for any job with a tool-change plan (5r7c decision 10). The
    plan's positions are all `G53` machine positions. `Start` is refused with `HomeRequired`
    while not homed, and so is the assistant's `ProbeZ`. This narrows note 15 ("no travel check
    when unhomed") for planned jobs. The product owner adds it to S7-C4 or S7-C13.
43. **Zero Z during a hold of a scenario C job** makes the fitted tool the new reference. The
    connector sends `G49` first, and the measure stores the new `z_ref` and sends `G43.1 Z0`,
    so the tool length is never applied twice (bnmk decision 4). S7-C14 stays as written.
44. **Slice 7's one-line meaning** still reads "(Proposal, to confirm)" in the spec's slice text.
    These ADRs read it as binding through S7-C1 to S7-C22 (2026-12-14). The lead confirms this,
    or the product owner drops the "to confirm".
25. **A path is written one leg at a time (lead, 2026-12-14, after the tester's slice 4b finding):**
    ADR sznq decision 4 ("as many lines as the buffer holds") is superseded for Go to and the test
    pattern. With several legs in GRBL's buffer a feed hold cancels only the running jog and the
    next buffered line starts, so the connector could not end the path. The next leg goes out only
    after a report shows the head Idle at the previous leg's end (`jog_end::leg_check`); the head
    therefore stops at every corner.

## Later slices: module layout and API sketch (2026-12-14)

No new crate and no new external dependency; `Cargo.lock` and `deny.toml` stay unchanged. One
direct internal edge `curvyo-connector-ctl → curvyo-library-core` (je51; it exists already
transitively through `laser-core`). `cnc-core` still never
depends on `connector-core` (0097 §8); the editor session joins them. The simulator is a process
(g98j), never a Cargo dependency.

### Slice 11 (ADRs p4a3, je51)

- `curvyo-library-core`: `calibrate_axis.rs` (`CalibrateRun`, `CalEvent`, `CalAction`, `step`).
- `curvyo-connector-core`: `calibrate_mark.rs` (`mill_legs`); `message.rs` `WriteSettings.reason`
  (`WriteReason::Calibration`); `virtual_grbl/` a scripted true steps per mm and
  `actual_position()`.
- `curvyo-laser-core`: `job_write_ticks.rs` (a job writer, so it may name G-code: `0093` criterion 15); golden `laser_calibration_ticks.nc`.
- `curvyo-connector-io`: `admin_log.rs` writes the reason.
- `curvyo-connector-ctl`: `settings_calibrate.rs`.
- `curvyo-editor-wasm`: `session/machine_pane/calibrate.rs`. `frontend`: the Calibrate step of
  the Set up tab and the button on the `$100..$102` rows.

```rust
pub fn mill_legs(start: [f64; 3], axis: Axis, length: Millimetres, travel: Option<&TravelBox>,
    z_top: Option<Millimetres>) -> Result<Vec<Leg>, MarkError>;
WriteSettings { rows: Vec<SettingWrite>, reason: Option<WriteReason>, file_base: Option<FileHash> }
```

### Slice 12 (ADR p4a3)

- `curvyo-laser-core`: `test_ramp.rs` (`ramp_recipe`), `power_curve.rs` (`linearity`), the
  record fields `power_floor`, `power_saturation`, `power_curve` (laser record +1, no page copy,
  no feature); the recipe's ramp shape (1 row, 3 to 20 columns) in `test_recipe.rs` and
  `test_recipe_json.rs`; goldens `laser_power_ramp.nc`, `laser_power_ramp_v1.curvyo`.
- `curvyo-document-core`: `features.rs` gains `laser.power_ramp` v1, readonly.
- `curvyo-connector-core`: `fire_test.rs` (`fire_refusal`, the three lines); `message.rs`
  `FireTest`, `FireEnded`; `access.rs` `FireTest` is `Motion`.
- `curvyo-connector-io`: `grbl/fire_test.rs` (the connector's own `M5` on every end).
- `curvyo-editor-wasm`: `session/machine_pane/power_test.rs`.

```rust
FireTest { s: u32, dwell_ms: u32 } -> FireEnded { outcome: FireOutcome }
pub fn linearity(readings: &[Option<Watts>; 10]) -> Linearity;
```

### Slice 14 (ADR je51)

- `curvyo-library-core`: `correction.rs` (`Measured`, `Measurement`, `Outcome`, `Proposal`,
  `correct`, `second_entry`, `drift`); one call-site test.
- Callers: `calibrate_axis.rs` (11), `power_test.rs` session (12), `probe.rs` session (16),
  `settings_calibrate.rs` (`curvyoctl`).

```rust
pub fn correct(m: &Measurement) -> Result<Outcome, MeasureError>;
```

### Slice 15 (ADR eaet)

- `curvyo-document-core`: the fixture key `x.curvyo.cnc.fixture_height`, the page key
  `x.curvyo.cnc.raise_over_fixtures`, feature `cnc.fixture_height` v1 readonly; golden
  `cnc_fixture_height_v1.curvyo`.
- `curvyo-cnc-core`: `keep_out.rs` (`KeepOut`, `Top`, `Clearance`, `crossings`), **created in
  slice 9** with every top `Unknown` and called by qyhc's `change_route.rs`; slice 15 adds the
  heights and `default_height`; `gcode/raise_over.rs`.
- `curvyo-editor-wasm`: the CNC session builds `KeepOut`s with the work offset; red segments
  and the count. `frontend`: the Height field in the Fixtures block, the Output option.

```rust
pub fn crossings(legs: &[PathLeg], keep: &[KeepOut], clearance: Clearance, tol: Tolerance)
    -> Vec<Crossing>;
```

### Slice 16 (ADR 658s)

- `curvyo-connector-core`: `probe.rs` (lines, refusals); `message.rs` `Probe`, `Probed` (shared
  with `ProbeZ`), `ErrorCode::ProbeClosed`; `virtual_grbl/` a probe scene (edges, top, hole).
- `curvyo-connector-io`: `grbl/probe.rs` (from slice 8) takes any axis and sign.
- `curvyo-cnc-core`: `probe_cycle/{cycle,edge,z_touch,corner,centre,top}.rs`.
- `curvyo-editor-wasm`: `session/machine_pane/probe.rs` (legs to `Probe`, retracts to
  `MovePath`, `crossings` per leg, Apply to `SetPoint`). `frontend`: the Probe group.

```rust
Probe { axis: ProbeAxis, direction: Sign, max_travel: Millimetres, feed: Feed }
    -> Probed { contact: Option<[Millimetres; 3]>, text: Option<String> }
pub fn step(cycle: &mut Cycle, event: CycleEvent) -> Vec<CycleAction>;
```

### Slices 10a to 10c (ADRs rgmg, xc9v)

- `curvyo-connector-core`: `settings_source.rs` (`SettingsSource`); `settings_table.rs`
  `KeyKind`, `SettingKey::kind`, `of_ini`, `is_point` by kind; `ini/` (`parse`, `IniDoc`,
  `apply`, `unified_diff`); `settings_catalogue_ini.rs`; `facts.rs` (one column per kind);
  `config.rs` `ControllerConfig::LinuxcncRsh` and `needed_format()` 8; `message.rs`
  `SettingsRead.source`, `.file`, `WriteSettings.file_base`, `ErrorCode::NotForController`.
  10b and 10c add `smoothie_config.rs`, `duet_config_g.rs`, two enum arms and format 9.
- `curvyo-connector-io`: `linuxcnc/{mod,rsh,status}.rs` implementing the existing `Controller`
  trait; `settings_file.rs` (hash check, backup with the injected clock, verify, temp file and
  rename; shared by 10a and 10c); one arm in `controllers.rs`; the hub routes `ReadSettings` and
  `WriteSettings` of a file source to `settings_file.rs`. Later `smoothie/`, `duet/`.
- `curvyo-connector-ctl`: `settings.rs` prints INI rows, the diff, and `set --yes`.
- `curvyo-editor-wasm` and `frontend`: the diff view before Confirm.

```rust
pub enum SettingsSource { Grbl, LinuxcncIni }       // + SmoothieConfig, DuetConfigG (xc9v)
pub enum KeyKind { Dollar(u16), Point(PointKey), ActiveSystem, Ini { section: String, name: String } }
// keys: "$110", "G54", "active-system", "ini:AXIS_X.MAX_VELOCITY"; later "smoothie:<key>", "duet:M92.X"
pub fn apply(text: &str, rows: &[SettingWrite]) -> Result<String, IniError>;
pub fn unified_diff(old: &str, new: &str, path: &str) -> String;
```

### Simulator (ADR g98j)

- `scripts/machsim/PIN`, `scripts/machsim/install.sh`; a Renovate entry on `PIN`.
- `curvyo-connector-io/tests/support/machsim.rs`, `tests/fixtures/machsim/`, test files
  `tests/sim_3q0n_*.rs` (listed in `tests/all.rs`).
- `.config/nextest.toml`: `test(/^sim_/)` out of the default filter; test group `machsim`
  (one thread). `ci.yml`: job `simulator (nightly)`; the nightly `test` leg excludes `sim_`.

### Config and record numbers, later slices

| What | Before | After |
|---|---|---|
| `connector.toml` format | 7 | 8 with a `linuxcnc-rsh` kind or an INI lock key (10a), 9 with Smoothie or Duet (10b, 10c) |
| Laser record format | 14 (after slices 1b, 3 and 4c) | +1 with `power_floor`, `power_saturation`, `power_curve` (12) |
| CNC record format | 19 after slice 9 | unchanged |
| Project features | + `cnc.tool_change`, `cnc.tool_changer` | + `laser.power_ramp` v1 (12), + `cnc.fixture_height` v1 (15), both readonly |
| `format_version` | unchanged | unchanged |

## Notes for the lead and the product owner, later slices (deviations and conflicts)

The previous list ends with a second "25." after 44; it is read as 45, so this list starts at 46.

46. **S11-C10 against S1-C5:** "no path other than Calibrate or a typed value produces a
    `$100..$102` row" would forbid Load and import of a saved `$$` file, which S1-C5 accepts.
    This reads Load and import as the maker's own values; the test covers the assistant, the
    test run, the database pick and the power test (p4a3 decision 5). The product owner rewords
    S11-C10.
47. **S11-C8 "calibration" in `admin.log`** needs `WriteSettings.reason`, a small additive field;
    the stale-proposal refusal is fv64's existing `base` and `Changed`, not new.
48. **S11-C5 Mark on a laser is a job** (two ticks, job rules and Stop); on a mill it is one-leg
    `MovePath`s, one press each (p4a3 decisions 2, 3).
49. **S12-C10 "the head's power scale":** no such field exists; the measured scale is the active
    head's `optical_power` in watts (p4a3 decision 12). The product owner rewords it.
50. **S12-C4 is record-only:** the floor, saturation and curve go into the laser profile record,
    not the page copy, so no project feature (nothing in a job reads them yet).
51. **S12-C5 and C6 add new safety surface:** an owner message `FireTest` that lights the laser
    without motion, with the connector's own `M5` on every end. GRBL's laser mode may keep the
    beam off while nothing moves, so S12-C5's lines `M3 S`, `G4`, `M5` may fire nothing; a spike
    on the virtual GRBL and the simulator picks between those lines in laser mode and a logged
    `$32=0` write with a restore on every end (p4a3 decision 10). S12-C5 may change after it.
52. **S15-C2 defaults:** there is one Clamp kind, not toe and strap clamps; defaults are clamp 20,
    screw 8, pin 0, stop 10 mm, none for holder and grid, and a default is **treated as unknown**
    until the maker types or accepts it (the cautious reading). Raise over fixtures then lifts to
    the top of the Z travel over untouched fixtures.
53. **S15-C1 feature scope:** `cnc.fixture_height` v1 also carries the page's Raise over
    fixtures switch (one feature, two keys).
54. **S15-C11 "the same function":** slice 9 creates `cnc-core::keep_out` (every top unknown)
    and qyhc's route check calls its `crossings`; slice 15 adds the heights. The slice 9
    implementer builds it that way (an amendment of qyhc's module list).
55. **S16-C3:** besides `Probe`/`Probed`, a new error code `ProbeClosed` (S16-C5) is added.
    `ProbeZ` stays and shares the lines, but keeps its own refusal when not homed even with
    `$22=0` (5r7c decision 10, note 42); `Probe` follows S16-C2 (`$22=0` runs with the note).
56. **S16 Apply** writes `G10 L20` on the active system through `SetPoint` with values computed
    from the head's fresh position (the head is retracted, not at the contact). Under note 14 the
    connector reads `$G` right before the `G10` line, so S16-C8's "one line after Apply" is
    "one `G10` line, preceded by the `$G` read"; the product owner rewords S16-C8.
57. **10a's seam:** the controller connection is the **existing** `Controller` trait (fake,
    GRBL, HPGL, GP-GL, now LinuxCNC; ADR g7d3), not a new abstraction. What is new is the enum
    `SettingsSource { Grbl, LinuxcncIni }` with `KeyKind`; its two implementations are the `$`
    table and the INI file. `SettingKey::is_point()` today means "not a `$` number" and would take
    an INI key for a point lock; it must change to the key kind in the same PR. File-source keys
    carry a prefix (`ini:`, `smoothie:`, `duet:`) so their kinds never collide (`duet:M92.X`
    would otherwise read as an INI section `M92`); hand-written `[locks]` entries quote them.
58. **10a scope:** jog, `MovePath`, points, Zero, jobs, the tool hold, add-ons, the assistant's
    `$` mapping, test run, calibration, power tests and probing stay GRBL-only and answer
    `NotForController` ("Not for LinuxCNC yet") on LinuxCNC. Curvyo also never sends `set machine
    on` or `set estop off` in 10a.
59. **S10a-C7 "the Curvyo adapter"** is the ordinary connector running on the LinuxCNC host with
    `ini` set; there is no separate adapter program. Without `ini` the tab shows no rows and the
    cause.
60. **Only numeric mapped INI keys are writable** (`WriteValue` stays decimal-only); text keys
    such as `KINEMATICS` are read-only rows.
61. **S10b-C2's diff is key, old, new**, not a file diff: Smoothie is written per key with
    `config-set`; the backup is the whole file read back first.
62. **needs-customer flags kept:** rgmg (and xc9v) and 658s carry the spec's needs-customer flag;
    the brief records Frage 8dpk and py0y as deciding them, so nothing was asked. The lead closes
    the flags at the demo or asks.
63. **Simulator, skip or fail:** a `sim_` test skips with a `SKIPPED <criterion>` line locally
    and **fails** under `CURVYO_MACHSIM_REQUIRED=1`, which only the simulator job sets. ADR 2sak
    said "fail" for its uinput test, which skips today; the lead may move it to the same rule
    (`CURVYO_UINPUT_REQUIRED=1`).
64. **Simulator facts not verified:** nothing was cloned, built or run. The rows "Probably" in
    g98j's table (S11-C12 and S14-C7 through a `$100` that differs from the simulator's machine
    file) rest on the simulator's documentation only. No Smoothie or Duet simulator exists, so
    every `[sim #58]` criterion has no target; #56 and #59 are open, so S12-C13, S15-C12, S16-C14
    and S14-C8 wait.
65. **The simulator has no release or tag:** g98j pins a commit SHA; the lead asks upstream
    (issue #10) for tags or a release artefact, after which `install.sh` downloads instead of
    building, and (issue #57) for an `--ini <file>` flag: today the LinuxCNC run uses the cloned
    tree's own INI, which the S10a test edits under a guard that restores it.
66. **S12-C1 needs project content:** a recipe holds 2 to 12 per axis and older readers refuse
    anything else, so the ramp (1 row, 3 to 20 columns) is a new feature `laser.power_ramp` v1,
    readonly (p4a3 decision 9). `format_version` unchanged.
67. **Amendments to earlier ADRs** (recorded in the index rows, their texts not edited): fv64
    (`WriteSettings.reason`, `.file_base`, `SettingsRead.source`, `.file`), xw54 (key kinds,
    prefixed file keys, `is_point` by kind), qhxy (`ProbeZ` shares 658s's code), qyhc
    (`keep_out.rs` from slice 9). Note 40 is answered by g98j.
