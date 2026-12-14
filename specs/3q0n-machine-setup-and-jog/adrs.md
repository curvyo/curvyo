# ADRs for machine setup and jog (slices 1, 1b, 2, 3, 4, 4c, 4b, 5, 6)

Architect, 2026-12-13; slices 4, 4c, 4b, 5 and 6 added 2026-12-14. Everything here is a
**(Proposal)** unless it quotes an ADR, a criterion or a customer answer. Slices 7 to 16 get their
ADRs when their criteria are written; the spec's list "ADRs the architect will need" stays the
plan for them.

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
  slice 3 adds project content.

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
    point keys are locked by name, so "Lock everything" never blocks Zero XY or Zero Z. Locking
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
