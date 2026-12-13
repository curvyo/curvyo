# ADRs for machine setup and jog (slices 1, 1b, 2, 3)

Architect, 2026-12-13. Everything here is a **(Proposal)** unless it quotes an ADR, a criterion
or a customer answer. Later slices (4 to 16) get their ADRs when their criteria are written; the
spec's list "ADRs the architect will need" stays the plan for them.

## New ADRs

| ADR | Decides for this feature (one line) | Slice |
|---|---|---|
| [fv64](../../docs/adr/fv64-machine-settings-read-and-write-through-the-connector.md) | Raw `$` table on `SettingsRead`; `WriteSettings` → `SettingsWritten` (per-row outcome plus a fresh table); the connector re-reads, writes only changed rows, stops at the first refusal and logs old and new values; owner-only, never waits; catalogue, `$$` file and diff in `connector-core`; `curvyoctl settings get/set/export/import/diff` | 1 |
| [me2y](../../docs/adr/me2y-machine-pane-as-a-side-pane-with-session-state.md) | One side-pane slot (enum) in the frontend; the Machine pane's table model per profile in the editor-wasm session, its rules in core, its I/O in `curvyo-app`; session only, no project content | 1, 1b, 2, 3 |
| [s0nm](../../docs/adr/s0nm-setup-assistant-answers-and-class-table-in-library-core.md) | Answers (`shape`) in the laser and CNC records (record bump, no page copy, no feature); a `const` class table with start/typical/cap and `why`; a pure `propose` in `library-core`; S4 holds by type; the `$` mapping in editor-wasm | 1b |
| [xw54](../../docs/adr/xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md) | `[locks]` in `connector.toml` (config format 5); lock from anywhere by `curvyoctl`; unlock only when local (loopback or the host's own address) **and** the client is `curvyoctl`; the app gets `LockedAtConnector`; `ApplyConfig` cannot remove locks; locked rows get zero bytes | 2 |
| [hg07](../../docs/adr/hg07-program-lines-in-the-machine-profile.md) | Header and footer lines in the profile record and page copy, with features `laser.program_lines` and `cnc.program_lines` (readonly); a closed list of `{name}`s; warnings only; decimals, arc accuracy and a start-up line left out | 3 |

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
- The jog pad moves into the Jog tab, and the Operations footer pad is deleted in slice 1.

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
