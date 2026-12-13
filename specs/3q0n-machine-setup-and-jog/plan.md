# Plan for slice 1: Machine pane, Settings tab, `curvyoctl settings`

Branch `story/machine-setup`. Criteria are `S1-C1` to `S1-C19` of `specification.md`; slices 1b, 2, 3 are not built here but nothing below blocks them.

## Decisions where the spec, ADRs and UX notes disagree (Proposal)

1. **Jog pad:** follow S1-C1, S1-C2 and UX D1: no Jog tab, the footer pad stays untouched (me2y §2 says the pad moves in slice 1; that is slice 4).
2. **Side-pane slot:** UX 0.2: `"machine"` is added to `PaneKind` in `sidePaneStore.ts`; `usePaneExclusion` is deleted only if it becomes dead.
3. **Tab memory:** UX 0.5, one value on this computer (`curvyo.machine-pane`), not per profile.
4. **Unanswered `$n`:** S1-C3 wins over UX 1.3: a known row the controller did not answer is listed empty and read-only, never a default.
5. **Read in Alarm:** Read stays as `settings_read_refusal` (GRBL answers `$$` in an alarm, accepted 0174 behaviour); Write is refused in Alarm and Receiving (fv64 §4).
6. **Left out of slice 1:** `--machine` (fv64 §10), `Locked` outcome and all lock messages and error codes (slice 2), client kind in `Hello` (fv64 §12, slice 2 needs it). `curvyoctl settings` picks the connector with `--connector <name>` (the existing connector name, as every other verb).

## Affected crates/modules

- `curvyo-connector-core`: `settings_table.rs`, `settings_catalogue.rs`, `settings_text.rs`, message variants, `access.rs`, `machine/settings_write.rs`, `ControllerCommand::WriteSettings`, events.
- `curvyo-connector-io`: `grbl/settings_write.rs`, `hub/settings_write.rs`, session wiring, `admin.log` lines.
- `curvyo-connector-ctl`: `settings.rs`, `args.rs`, `texts.rs`.
- `curvyo-app`: `connector_write_settings`, the table on `ReadAnswer::Read`.
- `curvyo-editor-wasm`: `session/machine_pane/` (model, rows, enabling, Load/Save), wasm bindings.
- `frontend`: `MachinePane`, `SettingsTab`, `MachinePaneToggle`, `machinePaneStore`, `host.ts` stub.

## Tasks

- [x] 1. Core types: `SettingKey`, `SettingText`, `WriteValue`, `SettingsTable`, `same` with `SETTING_TOLERANCE`; `ControllerSettings::from_table` moved from io (fulfils S1-C3, S1-C12, S1-C19).
- [x] 2. Catalogue (names, groups, units, editor kinds, writable) and `$$` text: `write_text`, `read_text`, `diff` (S1-C4, S1-C5, S1-C11, S1-C18).
- [x] 3. Messages `WriteSettings`, `SettingsWritten`, `table` on `SettingsRead`, access kind `Setting`, `settings_write_refusal` (S1-C6, S1-C8, S1-C13).
- [x] 4. GRBL write: fresh `$$`, one line per changed row, stop at the first refusal, final `$$` through `take_settings`; hub waiters; `admin.log` (S1-C6, S1-C7, S1-C9, S1-C14).
- [x] 5. `curvyoctl settings get|set|export|import|diff` (S1-C15 to S1-C18).
- [x] 6. Session `SettingsModel`: rows, edits, revert, Load, Save, write request, enabling, profile fill (S1-C3, S1-C5, S1-C8, S1-C9, S1-C10, S1-C11, S1-C12, S1-C13).
- [x] 7. App commands and the frontend pane (S1-C1, S1-C2, S1-C10, S1-C13).
- [x] 8. Docs: user guide for `curvyoctl settings`, `docs/technical-debt.md`.

## Validation

Golden `tests/fixtures/machine_settings_grbl.txt` (the Ortur's raw `$$`, with `<...>` and `ok` lines) for Load, Save and `curvyoctl settings get`. `curvyo-connector-io` tests drive the virtual GRBL over a pty with a recording of the bytes (zero bytes before Write). `curvyoctl` tests run against a `grbl-tcp` connector whose controller is the virtual GRBL. No wall-clock sleeps in new tests. `format_version` is untouched (S1-C19).
