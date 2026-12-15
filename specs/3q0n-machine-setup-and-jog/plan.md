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
7. **Resume is the You row's confirmation, from an owner only.** The hold's only You row ("Tool is out of the holder") is also its Resume row, so an owner's plain Resume releases it and is logged as that row's confirmation (kept). In configured mode a member's Resume only waits for an owner (`StartRule::OwnerConfirms`, nothing is sent; `curvyo-connector-core/tests/changer_member_resume_3q0n_s9.rs` through `admit` and the machine); in foreground mode every paired client is a member and the terminal's operator is the authority, so no rule refuses there.
8. **A tool-change line goes alone, and the writer clamps a raised safe Z.** `T<n> M6` (or a lone `T<n>`) is sent only when nothing is in flight and nothing behind it until its answer (`is_tool_change`, as `$` lines and `G38.2`); on `error:` the job ends with the controller's words and an `M5`, with no hold and no reset, so position and homing stay. `write_gcode_changer_within` writes a raised safe Z above the Z travel's top at the top (the editor passes `travel.max[2]`; `write_gcode_changer_raised` assumes GRBL's Z 0).

## Validation

Golden `tests/fixtures/machine_settings_grbl.txt` (the Ortur's raw `$$`, with `<...>` and `ok` lines) for Load, Save and `curvyoctl settings get`. `curvyo-connector-io` tests drive the virtual GRBL over a pty with a recording of the bytes (zero bytes before Write). `curvyoctl` tests run against a `grbl-tcp` connector whose controller is the virtual GRBL. No wall-clock sleeps in new tests. `format_version` is untouched (S1-C19).

# Plan for slice 1b: Set up tab (setup assistant, first version)

Criteria `S1b-C1` to `S1b-C15`. ADR s0nm. The `$` keys and the table rows stay slice 1's.

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **Drive against rigidity:** a mill axis takes the **lower** of the class its drive implies (belt light, lead screw medium, ball screw and rack rigid) and the rigidity answer; Z is rigid only for a ball screw **and** rigid. "Belt counts as light" is a case of it. So "light mill, belt X Y, ball screw Z" gives Z light.
2. **Rows the spec table lacks:** laser rack takes the belt row, laser ball screw the lead-screw row; a moving bed on a mill lowers only that axis's acceleration to the light XY row; an unknown kinematics on a laser takes the moving-bed row. No number is invented for these.
3. **Homing numbers** (not in the reviewed table): `$25` seek 250 / 500 / 1000 mm/min, `$24` feed 10 / 25 / 100 mm/min, `$27` pull-off 1 / 2 / 5 mm, one set for the machine (GRBL's defaults are 500, 25, 1). The customer reviews them with the table.
4. **A skipped question** (never reached) counts as "I do not know" once any answer exists; with every question skipped nothing is proposed.
5. **Answers per axis:** `drive_x`, `drive_y`, `drive_z` (the UX grid asks each), not `drive_xy` plus an override.
6. **Mark names:** `Plain` instead of ADR's `Lower` (also used when nothing was read).
7. **Locks (S1b-C11):** slice 2 builds locks; no lock parameter is added here.
8. **Record formats written conditionally:** a laser record is written as 12 and a CNC record as 15 only when the profile has answers, otherwise as 11 and 14, so an older build keeps every profile the assistant never touched (both builds read up to 12 and 15). A `shape` key below its format is damaged.
9. **Typed travel and spindle** (step 3, before a read) are ordinary Settings edits; they stay edits after a read and Settings' Write would send them. S4 holds for the assistant (no `Target`), not for the maker's own typing.

## Tasks

- [x] 1. `library-core`: `setup_units`, `machine_shape` (answers, JSON), `setup_classes` (const table), `setup_assistant` (`propose`) (S1b-C2 to S1b-C9).
- [x] 2. Record bumps: laser 11 to 12, CNC 14 to 15, `shape` on the record only (S1b-C13).
- [x] 3. Session: `machine_pane/assistant.rs` (Target to `$` map, apply as edits, Write of the assistant's rows, view), wasm bindings (S1b-C10, S1b-C12, S1b-C14, S1b-C15).
- [x] 4. Frontend: tab strip, `SetupTab`, shared settings I/O hook, tab rules (S1b-C1, S1b-C10, S1b-C14).
- [x] 5. Docs: `docs/technical-debt.md`, spec plan row.

# Plan for slice 2: Locks

Criteria `S2-C1` to `S2-C13`, and `S1b-C11` (left open by slice 1b). ADR xw54. No new crate, no new dependency, `format_version` untouched; config format 4 to 5.

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **One check:** the hub splits every `WriteSettings` by the locks (`hub/locks.rs`); settings Write, the assistant, `curvyoctl settings set` and `import` all send that message, so there is no second path (S2-C12).
2. **An all-locked write** is answered at once with every row `Locked`, whatever the machine's state, and nothing is sent. A mixed write is refused or taken as before, and its answer lists every row in the request's order.
3. **`lock --all`** needs the connector's last table: `curvyoctl` reads first (it sends `ReadSettings`), the hub locks the keys of that table; with no table the call is `NotRead`.
4. **Client kind** travels in `Hello.software` (`curvyoctl`, anything else is an app); `client::connect_as` and `open_paired_as` take it, `connect` stays the app.
5. **Session/UX:** the app sends only unlocked rows; a row that turns out locked (stale read) comes back `Locked` and the status line says "n rows locked, not written: $110, $111." in both cases. A locked row shows the controller's value, never the pending edit.
6. **Foreground mode** holds locks in memory only; a reset of "one machine" (`0177`) does not exist yet, so S2-C10's second half is not covered here.
7. **Test-run level (S2-C3)** does not exist before slice 4b: not covered.
8. **S2-C4 "both calls are logged"** is read as `lock` and `unlock` (ADR xw54 decision 7); the read-only `locks` listing writes no `admin.log` line.
9. **"n of m"** needs the connector's table: `lock`, `unlock` and `locks` of `curvyoctl` do one best-effort read when the connector has none yet (after its restart).
10. **The app never sends `ApplyConfig` or `GetConfig`:** its configuration form edits the local file through `LocalSettings::apply`, which keeps `[locks]` (test `s2_c09_the_apps_config_writer_keeps_the_locks`).

## Tasks

- [x] 1. Core: `settings_lock` (`ClientKind`, `lock_change`, `is_host_local`, `LockEntry`), messages, error codes, `Locked` outcome, access rows, `[locks]` and config format 5 (S2-C3, S2-C6 to S2-C9).
- [x] 2. Hub: locks storage and split of writes, lock calls, `ApplyConfig` rule, `admin.log`, `SettingsRead.locks` (S2-C1, S2-C2, S2-C4, S2-C5, S2-C10, S2-C12).
- [x] 3. Session: client kind and local origin; `client::connect_as` (S2-C6 to S2-C8).
- [x] 4. `curvyoctl settings lock|unlock|locks` (S2-C4, S2-C5, S2-C12).
- [x] 5. Editor session: lock view (glyph words, state line, counts, notes), Write skips locked rows, Load and assistant skip them (S2-C2, S2-C11, S1b-C11).
- [x] 6. Frontend: lock glyph, state line, heading counts, notes, revert on a locked row (S2-C11).
- [x] 7. Docs: `docs/guides/connector-settings.md` (not a safety device, S2-C13), `docs/technical-debt.md`.

# Plan for slice 3: Program lines (header and footer)

Criteria `S3-C1` to `S3-C4` and `S3-C6` to `S3-C8` (`S3-C5` is deleted). ADR hg07. No new crate, no new dependency; `format_version` untouched (features `laser.program_lines` and `cnc.program_lines`, readonly); record formats laser 12 to 13 and CNC 15 to 16.

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **`flags` takes the family's names:** `flags(line, max_line, names)` instead of ADR hg07's `flags(line, max_line)`, because the closed list differs per family (laser `s_max`; CNC `tool`, `rpm`). `LINE_LENGTH` is 79 for both families (the line length every dialect and the connector keep).
2. **Records written conditionally:** a record is written as 13 (laser) or 16 (CNC) only when it holds lines, else as before (12 or 11, 15 or 14), so an older build keeps every profile that never had lines. Either key in an older record is damaged. A list longer than the limits reads what fits.
3. **Header placement:** laser after `G17`, before `M5` and the laser word; CNC after the dialect's preamble, before the tool load and `M3`. Footer: laser at the very end (after the last travel); CNC after `M5` and `G0 Z<safe>`, before the dialect's end word. `{tool}` is the first run's T number, `{rpm}` the start speed.
4. **One writer, one struct:** Export and Send both call the existing writers; the CNC `GcodeHeader` gains `program` (so `move_lines` counts the lines too).
5. **Editing:** one field per `set_machine_value` key `program_header` and `program_footer`, History names "Edit header lines" and "Edit footer lines"; the view is `program` in the Settings tab's JSON (also before any read); `editable` is an owner on a machine of their own, so a member and a built-in read it plain. The panel limits a paste through `machine_program_limit_json`.
6. **Older tests with a "newer" format literal** (`13` for laser, `16` for CNC) move to `14` and `17`; the CNC `RECORD_FORMAT_VERSION` assertion of slice 1b becomes 16.

## Tasks

- [x] 1. `library-core`: `program_lines` (`ProgramLines`, `flags`, `fill`, `lines_of`, `limited`) (S3-C2, S3-C6).
- [x] 2. Laser: profile values, record 13, page copy, GRBL writer (S3-C1, S3-C4, S3-C6, S3-C7).
- [x] 3. CNC: profile values, record 16, page copy, `GcodeHeader.program`, writer in every dialect, golden per dialect (S3-C1, S3-C4, S3-C6, S3-C7).
- [x] 4. `document-core`: features `laser.program_lines`, `cnc.program_lines`, `used` functions, registry test, goldens and the older-reader tests (S3-C7).
- [x] 5. Editor session: edit keys, History names, the Program group in the Settings view, Send equals Export (S3-C2, S3-C3, S3-C8).
- [x] 6. Frontend: `ProgramGroup` in the Settings tab (UX 4) (S3-C2, S3-C8).
- [x] 7. Docs: `docs/technical-debt.md`.

## Validation

Goldens: `curvyo-laser-core/tests/fixtures/output/program_lines/`, `curvyo-cnc-core/tests/fixtures/cnc_<dialect>_program_lines.*` (one per dialect), the two record goldens and `curvyo-document-core/tests/fixtures/{laser,cnc}_program_lines_v1.curvyo`. With empty lines the existing goldens stay byte for byte (S3-C4: they run unchanged). Tests are named `s3_cNN_...`.

# Plan for slice 4: Comfortable jog on screen (Jog tab)

Criteria `S4-C1` to `S4-C12`. ADR 3yy1. No new crate, no new dependency; `format_version` untouched (session state, plus the typed step and speed in `localStorage` per computer and profile). Slices 4c (points), 4b (test run) and 5, 6 (devices) are not built; the tab leaves its sections free (UX 6.2).

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **`JogBy` carries `hold`** as `Jog` does, so a held typed jog keeps its typed feed; its distance is unused by a hold (the increments are the hold's own). Range checks are in the decoder (`distance` above 0 and at most 10,000 mm, `feed` above 0 and at most 100,000): a request outside it is `Malformed`, never clamped silently.
2. **Clamp of an unhomed move:** only the size of the move is held to the axis' travel (`$130` to `$132`), as ADR 3yy1 decision 4 says; homed, the box including Z (`[-$132, 0]`) clamps the target. Z with `$132` unknown is bounded by GRBL's own limits (`error:15`), as before.
3. **Session API:** `machine_jog_view_json` (owner only, family, origin, Z column), `machine_jog_typed_json` (per field refusal and the clamp lines, one speed line for X and Y by the lower rate, Z's own), `machine_jog_request_json` (the clamped values or the cause; the laser-Z refusal). The pad's enabling per state stays `jogCause` (technical debt 1).
4. **App:** `JogRequest` carries either `step` or `distance` with `feed`; `CommandAnswer::Unsupported` for `UnknownType` greys the typed fields; the closed step keeps sending `Jog` (S4-C10).
5. **Page-bound cells** (Set origin here, Focus point) and the head ring act on the active page through a second `useFramePage` in `App`, greyed with "The page uses another machine" or "Not a laser page" when the active page is not a laser page of the pane's profile.
6. **Old tests:** the footer pad's tests that read `JogPad.tsx` follow the file; the view memory test (`curvyo.jogPad`) is replaced by the per-profile typed values (the `open` field is gone); the `openingTab` row "answers exist" is now `jog` (S4-C2); `SymbolButton` has `aria-pressed` for the pane button only.

## Tasks

- [x] 1. Core: `jog_entry` (`typed_jog`, `parse_step`, `parse_speed`, `JogClamp::words`, golden table), `TravelBox` Z, `clamp` over `[x, y, z]` (S4-C5, S4-C6).
- [x] 2. Core: `Message::JogBy`, access kind `Motion`, codec type list, golden `command_jog_by.json`, the machine takes `(distance, feed)` for both messages (S4-C3, S4-C4, S4-C5).
- [x] 3. io: Z clamp when homed, the size clamp when not, `JogBy` routed like `Jog` (S4-C6, S4-C9).
- [x] 4. io tests on the virtual GRBL with its recording: `$J=` lines, `0x85` on release, on keep-alive loss and on Stop, zero bytes for a refused jog, `error:15` backstop, status requests only (S4-C4 to S4-C9, S4-C11).
- [x] 5. App: typed `JogRequest`, `CommandAnswer::Unsupported` (S4-C5, S4-C10).
- [x] 6. Editor session: `machine_pane/jog.rs` and the wasm bindings (S4-C3, S4-C5, S4-C9).
- [x] 7. Frontend: `JogPad` moved to `machinePane/`, `PadCells`, `StepBlock`, `JogTab`, the strip with Jog, the toolbar's Jog button as a pane button, the footer pad and `useJogView` deleted, the head ring (S4-C1, S4-C2, S4-C5, S4-C8, S4-C9, S4-C11, S4-C12).
- [x] 8. Docs: `docs/design-system.md`, `docs/ui-elements.md`, `docs/technical-debt.md`.

## Validation

Tests are named `s4_cNN_...`: `curvyo-connector-core/src/jog_entry.rs` and `tests/jog_3q0n_s4.rs`, `curvyo-connector-io/tests/jog_3q0n_s4.rs`, `curvyo-editor-wasm/src/session/machine_pane/jog_tests.rs`, `curvyo-app/src/connector_jog.rs`, `frontend/tests/jog_3q0n_s4.test.ts`. The tests of `0118` criteria 8 to 14 and `0161` criteria 95 to 105 run unchanged except where they read the moved file.

# Plan for slice 4c: Points on the Jog tab

Criteria `S4c-C1` to `S4c-C16` and `S4-C10` (the moved part). ADR sznq. No new crate, no new dependency; `format_version` untouched. `connector.toml` format 6 (a point lock key), laser and CNC record formats +1 (own points, written only when points exist).

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **Lock keys stay `SettingKey`s:** `SettingKey` (a string on the wire) also parses `G28`, `G30`, `G54` to `G59`, `G92` and `active-system`; no `LockKey` type, so locks, `SettingLock`, `curvyoctl settings lock` and the pane's lock view carry them unchanged. `check_rows` refuses a point key in a `WriteSettings`. `--all` still means the cached `$` table; `needed_format()` is 6 when a lock key is not `$<n>`.
2. **`WriteOutcome` is the ADR's "fv64 Outcome":** `PointsWritten { outcome: WriteOutcome, points }`; a locked key is `Locked` with zero bytes.
3. **One points operation at a time** (read, set, zero): a second is refused `WrongState`, never queued. Zero XY and Zero Z keep answering with the status; their `$G` read is part of the controller's own step.
4. **`MovePath` rides the jog machinery:** the run is `State::Jogging` held by `JogKeep` (300 ms dead man), ended by `JogStop`, Stop or a closed connection; each leg is one line `$J=G90 G53 G21 ... F<feed>` (the `G90` so a machine left in `G91` never reads the target as relative; the criteria's `$J=G53 ...` otherwise), written in order as the controller's buffer has room; a second path is refused, never queued.
5. **The virtual GRBL of the io tests (`tests/common/grbl_sim`) is extended** with `$#`, `$G`, `G10 L20`, `G28.1`, `G30.1`, `G54` to `G59`, `G92`, `G92.1` and absolute `$J=G53` legs; the core `virtual_grbl` prints real values in `$#`.
6. **`ZeroAxes::line` is gone:** Zero X Y and Zero Z are `point_line(active, Here { XY | Z })`, written after the connector's own `$G` read; a lock on `G54` blocks Set work zero here, not the pad's Zero (technical debt).
7. **Older tests with a "newer" format literal** move by one: laser 14 to 15, CNC 17 to 18, `connector.toml` 6 to 7, `RECORD_FORMAT_VERSION` assertions 16 to 17.
8. **App:** one `connector_points` command (read or set), `connector_path_hold` (the path on the profile's hold connection, kept alive and released by the jog's own commands); the editor session keeps the points table per profile and computes the legs (`go_legs`, `check_path`).

## Tasks

- [x] 1. Core: `points/` (`PointKey`, `PointsTable`, `read_points` golden, `line`, `go_legs`, `lower_leg`), `move_path` (`Leg`, `check_path`) (S4c-C1, C3, C4, C7 to C10, C12).
- [x] 2. Core: messages `ReadPoints`, `PointsRead`, `SetPoint`, `PointsWritten`, `MovePath`, `ErrorCode::OutsideTravel`, access, codec, goldens, point lock keys, config format 6 (S4c-C6).
- [x] 3. Core machine: commands, events, states for read, set, zero and path (S4c-C2, C6, C10, C11).
- [x] 4. io: GRBL points read, set, zero (`$G` first), path legs; hub and session routing; admin log (S4c-C1 to C6, C11, C12, C16, S4-C10).
- [x] 5. Test simulator: `$#`, `$G`, `G10`, `G28.1`, `G30.1`, `G54` to `G59`, `G92`, `G53` legs; tests `s4c_cNN_` and `s4_c10_` (S4c-C15).
- [x] 6. `curvyoctl points list|set|active|go|clear` (S4c-C14).
- [x] 7. library-core `reference_points`; laser and CNC records +1 (S4c-C13).
- [x] 8. App commands and editor session `machine_pane/points.rs` with the wasm bindings (S4c-C2, C7, C8, C12, C13).
- [x] 9. Frontend `PointsSection` (S4c-C15).
- [x] 10. Docs: `docs/guides/connector-settings.md`, `docs/technical-debt.md`.

## Validation

Tests are named `s4c_cNN_...` and `s4_c10_...` in `curvyo-connector-core/src/points/`, `curvyo-connector-core/tests/points_3q0n_s4c.rs`, `curvyo-connector-io/tests/points_3q0n_s4c.rs`, `curvyo-connector-ctl/tests/points_3q0n_s4c.rs`, `curvyo-library-core`, `curvyo-editor-wasm/src/session/machine_pane/points_tests.rs` and `frontend/tests/points_3q0n_s4c.test.ts`.

# Plan for slice 4b: Test run in the assistant

Criteria `S4b-C1` to `S4b-C13`. ADR k08s. No new crate, no new dependency; `format_version` untouched (the run lives in the editor session only, never saved). The app and the connector need nothing new: a level is `connector_write_settings`, the pattern is `connector_path_hold` (slice 4c's `MovePath`), the direction check is the jog's own `JogBy`.

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **`levels` takes the kind and the shape** (`levels(kind, shape, current, axes)`), not one `ClassRow`: the classes differ per axis (drive, frame, moving bed), and `axis_numbers` of the assistant already resolves them.
2. **`before` values are the controller's read table**, never the maker's typed edits; no read, no run ("Not read yet").
3. **A new run is refused while the controller still holds an unsettled level** (after a lost connection or a failed restore): Restore previous values first. Keep and Slower settle a level.
4. **Locked or refused write at level n** ends stepping (`Ending::Locked`/`Refused`), restores nothing by itself and offers Restore previous values; rows already written stay.
5. **"Position known"** is homed with a known travel; otherwise the typed size must be confirmed (checklist line 5) and the run does not lift Z.
6. **Settings dots after Keep** are drawn against a baseline of the values before the run (`baseline` of the Settings model, not an edit); the rows the run wrote are skipped by the assistant's proposals until the answers change.
7. **A locked row of a level stops the whole level:** nothing is sent for the level, so one locked row of X Y means no X Y run (S4b-C6); a restore skips locked rows and says so.
8. **`Confirm` carries a tick state** (`Confirm(CheckLine, bool)`): a checkbox clears.
9. **The laser is made safe with `M5` and `M9`** (the connector's `laser_off_first`), not `S0`: the path never carries a spindle word.
10. **Slower or "No" at level 1 writes the maker's earlier values**, even where they lie below the class's start value: the run goes back to what the controller had, never to a value the assistant made up (the spec is silent here; the lead records it).
11. **A path goes out one leg at a time** (tester's finding on 3e6c2a911): GRBL 1.1 answers a feed hold or the door during a jog by flushing that jog and running the next `$J=` line it holds, so the next leg is written only after a report, read after the last leg's `ok`, shows the head `Idle` at that leg's end (`leg_check`, `jog_end.rs`). Any other report, an `Idle` short of the end, or a reset ends the path with `0x85` and the cause. The head stops at every corner of the pattern and of a Go to; ADR sznq decision 4 ("as many lines as the buffer holds") needs the architect's update.
12. **Restore never trusts the session's read**: its rows go out without a base, so the connector compares them with the `$$` it reads first; "restored" comes only with the connector's answer. After a lost link the pane reads the settings again (`{"do":"read"}`) before a run is built.

## Tasks

- [x] 1. `connector-core`: `test_pattern` (`PatternAxes`, legs, clamps), goldens (S4b-C3).
- [x] 2. `library-core`: `setup_test_run` (`levels`, `TestRun`, `step`), golden per class and a step table (S4b-C1, C2, C4, C6 to C10).
- [x] 3. Editor session: `machine_pane/test_run.rs` (run per profile, view, events, pattern legs, direction check) and the wasm bindings (S4b-C4 to C11).
- [x] 4. io tests on the virtual GRBL: pattern bytes, `M5` first, Stop leaves nothing pending (S4b-C3, C13); `s4b_c12_` runs the scripted Return check on the virtual GRBL's settings; the simulator's `lost_steps` part is not covered, simulator not integrated.
- [x] 5. Frontend: `TestRunStep` in the Set up tab, step 5, the footer Stop (S4b-C4, C5, C7 to C11).
- [x] 6. Docs: `docs/technical-debt.md`.
- [x] 7. Rework after the tester (S4b-C9, C10, C4): one leg at a time (`path.rs`, `leg_check`), reset and alarm end a jog or path with `0x85`; the virtual GRBL's door, `Hold:0` in `Idle` and `WCO` in `WPos` reports; Restore without a base and the read after a lost link; the event takes the machine state from its own context.

## Validation

Tests are named `s4b_cNN_...` in `curvyo-library-core/src/setup_test_run.rs`, `curvyo-connector-core/src/test_pattern.rs`, `curvyo-connector-io/tests/test_run_3q0n_s4b.rs`, `curvyo-connector-io/tests/path_legs_3q0n_s4b.rs`, `curvyo-editor-wasm/src/session/machine_pane/test_run_tests.rs`, `test_run_gate_tests.rs` and `frontend/tests/test_run_3q0n_s4b.test.ts`.

# Plan for slice 5: Gamepad and keyboard at the desktop app

Criteria `S5-C1` to `S5-C14`. ADR w7dv. No new crate, no new dependency (no native gamepad library); `format_version` untouched (armed state is session state, the mapping is in local storage).

## Decisions where the spec, ADRs and UX notes need a choice (Proposal)

1. **The machine answers with pad presses, not holds:** `JogOut::Press { key }` / `Release` instead of the ADR's `Hold` / `Keep` / `Release`. The page already has the pad's press reducer (a step if released within 300 ms, a hold past it, keep-alives every 100 ms, one `0x85` on the end), so a device press is that reducer's `down`, and every clamp, dead man and `0x85` rule of the pad holds for devices without a second implementation. The key is a screen key (`PadKey`: Up, Down, Left, Right, Z up, Z down); the page turns it into a machine axis with the origin corner, as for a click.
2. **A device that begins while another holds waits for its own neutral** (the spec says "a member is refused" for access and "one held jog at a time"; it is silent on what a waiting device does): it never takes over by itself when the first lets go.
3. **Arming is gated by one `Blocked` flag** that the tab computes from the pad's own cause (no connection, job, Alarm, not the desktop app); Hold, Alarm, job start, Stop, loss and another machine are disarm facts. The tool-change hold lifts the flag, so only a device armed after the hold began can jog in it (S5-C11).
4. **The pane losing focus** is a `focusout` of the Jog tab whose focus did not stay inside it (a press on a part that takes no focus lands on the tab root, `tabIndex=-1`); unmounting the tab (other tab, closed pane, other profile) disarms with the same cause "the pane lost focus" (the "other machine" words are in the machine but the page cannot tell the two apart on unmount).
5. **Key-ups of a pad that lost focus never arrive**, so the machine forgets held keys when the pad focus ends.
6. **The Gamepad API is unverified on a real device and in the Tauri web view (WebKitGTK).** No gamepad is attached here and no spike could be run; the whole gamepad path is built against the standard `navigator.getGamepads()` shape and tested with injected snapshots. If `navigator.getGamepads` is missing the Devices row says "No gamepad support in this window" and nothing falls back. The ADR's spike is open (`docs/technical-debt.md`).

## Tasks

- [x] 1. Core: `jog_arm` (`ArmClock`, `ARM_IDLE`), table tests with an injected clock (S5-C10).
- [x] 2. Core: `jog_gamepad` (`Mapping`, `read`: dominant stick axis, D-pad, triggers, right stick, deadzone, step button) and `jog_devices` (`JogDevices`, `Input`, `JogOut`, `DeviceView`) with table tests `s5_c02_` to `s5_c11_` and a property-style test that a disarmed machine never emits (S5-C2 to S5-C11, S5-C14).
- [x] 3. Core integration: the page's side wired to the job machine; zero controller bytes for every disarmed case, one `0x85` per release, a member refused (S5-C2, S5-C6, S5-C7, S5-C12, S5-C14).
- [x] 4. Editor session: `machine_pane/devices.rs` (one `JogDevices` per window, `machine_devices_json`) and the wasm binding (S5-C13).
- [x] 5. Frontend: `lib/jogDevices.ts` (words, keys, mapping in local storage), `lib/jogDeviceDriver.ts` (the `getGamepads()` reader), `hooks/useJogDevices.ts`, `DevicesSection`, the pad's device presses and key handling, the armed outline and footer (S5-C1, S5-C5, S5-C13, S5-C14).
- [x] 6. Frontend tests `s5` with the real session machine, injected gamepads, keys and clock (S5-C1 to S5-C14).
- [x] 7. Docs: `docs/technical-debt.md`, `docs/design-system.md` shortcuts, ADR w7dv note.
- [x] 8. Ctrl on a pad arrow: `rapid_jog` in `jog_entry.rs`, `machine_jog_rapid_request_json` in the session and wasm binding, the pad's pointer press carries Ctrl into the request; tests `s5_c15_`, `S5-C15`, `S5-C16` (S5-C15, S5-C16; `Frage w9ng` A).

## Validation

Tests are named `s5_cNN_...` in `curvyo-connector-core/src/jog_arm.rs`, `curvyo-connector-core/src/jog_devices/tests.rs`, `curvyo-connector-core/tests/jog_devices_3q0n_s5.rs` and `S5-Cnn` in `frontend/tests/jog_devices_3q0n_s5.test.ts` (the real machine runs when `npm run build:wasm` has built the session).

# Plan for slice 6: A jog device at the connector

Criteria `S6-C1` to `S6-C10`. ADR 2sak. No new crate, no new dependency (`Cargo.lock` unchanged); `format_version` untouched; `connector.toml` goes to config format 7 (`[[inputs]]`).

## Decisions where the brief, the ADR and the spec differ (Proposal; also in the report)

1. **Both record sizes (brief) instead of "refuse any target whose record is not 24 bytes" (ADR decision 7):** `decode(Layout, &[u8])` takes `Layout::Bits64` (24 bytes) or `Layout::Bits32` (16 bytes, 32-bit ARM, where `struct timeval` is two 32-bit longs); `Layout::NATIVE` follows `target_pointer_width`. Both layouts are table-tested on any host; only the native one runs end to end.
2. **The uinput test skips with a message** when `/dev/uinput` (or the device node) is not writable (brief), where ADR 2sak says it fails. The nightly job opens the device first, so a skip shows in its log.
3. **The QEMU guest job is built as far as it is certain** (the aarch64 cross build and its artifacts); booting a pinned Debian image, the unit with its drop-in and the replay in the guest are not written because the image URL and SHA-256 are not known here (`docs/technical-debt.md`, slice 6).
4. **The hook's token is minted at every start of the program**, not once: `Hub::mint_input_token` replaces the hash of the client `hook-<id>` (the role stays), so the connector stores no secret and a stolen old token is dead after the next restart. `ClientRecord` gains an optional `hook` mark (`clients.json` format 2 reads and writes it only for a hook).
5. **A hook client's disarm on close is its own path** (`Hub::hook_gone`): the existing close rule cancels only a *held* jog; a dial step is not held, so the hook's session ending cancels any jog the hook runs and disarms.
6. **Reader and loop meet in a rendezvous channel** (`sync_channel(0)`): an event is handed over only when the loop took the one before, so a test that fills the FIFO knows the earlier events were handled without sleeping.
7. **The qg91 leak:** hook children left running were the `slow` fixtures of tests that ended during a call (no kill reaches them once the process is gone). `call` now kills the child's whole process group and the fixture ends when its folder is gone.

## Tasks

- [x] 1. Core: `ClientKind::Hook`, `ArmChange`, `arm_change` table (S6-C7, S6-C2).
- [x] 2. Core: `ArmJog`, `DisarmJog`, `GetJogArm`, `JogArm`, `Status.hook_armed`, `ErrorCode::ArmLocalOnly` and `NotArmed`, access kind `Arm` with goldens (S6-C3, S6-C7, S6-C8).
- [x] 3. Core: `Peer.hook`, the machine's `hook_arm` (`machine/hook_arm.rs`): zero commands without an arm, expiry with an injected clock, every disarm cause, cancel of the hook's jog (S6-C3 to S6-C6).
- [x] 4. Core: `[[inputs]]` (`input_config.rs`), config format 7, the hook's environment, the restart back-off with an injected clock (`input_restart.rs`) (S6-C1, S6-C5).
- [x] 5. Core: `input_event.rs`: `decode` for both layouts, `DialMap` (dial ticks, axis and step buttons, D-pad hold), `is_dial` (S6-C1, S6-C3).
- [x] 6. IO: the client record's hook mark and `mint_hook`; the session reads the kind from the record; `Hub::jog_arm`, `hook_gone`, `admin.log` lines; `[[inputs]]` checked against the hook folders, added and removed with `ApplyConfig` (S6-C1, S6-C2, S6-C5 to S6-C7).
- [x] 7. IO: `hooks/inputs.rs` (start with the token on stdin, restart with back-off, stop on removal and on shutdown, process group killed and reaped), `hooks/jog_input.rs` (environment, device scan, the loop), `kill_group` for timed-out add-on hooks (S6-C1, S6-C5, S6-C9).
- [x] 8. Server: `curvyo-hook-jog-input`; `tests/input_hook.rs` over a FIFO and a recording virtual GRBL, `tests/input_hook_uinput_nightly.rs`, `scripts/uinput_replay.py` (S6-C3, S6-C5, S6-C9).
- [x] 9. `curvyoctl hook add|remove` and `jog arm|disarm|status`, one test per verb (S6-C7, S6-C10).
- [x] 10. Frontend: the read-only hook row and the footer segment "Armed (hook)" (S6-C8).
- [x] 11. CI: the nightly `connector-pi` job as far as it is certain, the nightly step for `/dev/uinput`; docs: `docs/guides/connector-hooks.md`, `docs/technical-debt.md` (S6-C9).

## Validation

Tests are named `s6_cNN_...` in `curvyo-connector-core/src/{settings_lock,input_event,input_config,input_restart}.rs`, `curvyo-connector-core/tests/hook_arm_3q0n_s6.rs`, `curvyo-connector-io/src/{clients,hooks/jog_input}.rs`, `curvyo-connector-io/tests/hook_arm_3q0n_s6.rs`, `curvyo-connector-server/tests/input_hook.rs`, `input_hook_uinput_nightly.rs`, `curvyo-connector-ctl/src/{hook,jog}.rs`, `curvyo-connector-ctl/tests/hook_jog_3q0n_s6.rs` and `frontend/tests/jog_hook_3q0n_s6.test.ts`. No test sleeps to measure time; the clock is injected (core) and the end-to-end waits poll a recording against a deadline.

# Plan for slice 7: Tool change, manual scenarios and the guide

Criteria `S7-C1` to `S7-C26`. ADRs 5r7c and bnmk. No new crate, no new dependency; `format_version` untouched; CNC record 17 to 18 (`change_setup`), project feature `cnc.tool_change` v1 readonly. Built in the order A, B, C, D, layer by layer (core first); each layer green before the next.

## Decisions where the brief, the ADRs and the spec differ (Proposal; also in the report)

1. **`ChangeSetup` stores `measure` only; `scenario()` is derived from it** (the ADR lists both): the two cannot disagree, and the record keys are `scenario` plus the matching values.
2. **The writer is a second entry point** `write_gcode_setup(job, header, setup, stock, format, rpm) -> SetupWrite { text, holds, .. }`, not a new field of `GcodeHeader` (about 25 call sites). Every existing caller and golden is byte-identical by construction; one test also compares them (S7-C2 guard).
3. **The return after a change** writes `G0 X Y` of the run's first move while the head is still at the machine safe Z, then `G0 Z<work safe>` (S7-C3).
4. **Scenario C's reference run** probes the first tool before `M3 S` at the start of the job, with one hold (Release is its Resume).

## Tasks

- [x] 1. cnc-core: `change_setup` (types, `check`, `default_travel`, record and copy keys), `change_sequence`, `gcode/setup_change`; goldens A to D for GRBL and grblHAL; guard test (S7-C1 to S7-C8, S7-C21).
- [x] 2. document-core: feature `cnc.tool_change` v1 readonly, golden `cnc_tool_change_v1.curvyo`, older-reader test (S7-C1).
- [x] 3. connector-core: `change_guide` (plan, rows, machine, view) with table tests (S7-C9 to S7-C17, S7-C19).
- [x] 4. connector-core: messages `SubmitChangePlan`, `ConfirmChangeRow`, `Status.change`, `ErrorCode::ChangeNotConfirmed`, access, Start refusal unhomed, Resume gate, `admin.log` (S7-C16, C20, C23, C26).
- [x] 5. virtual GRBL: `[PRB:..:1]`, real `TLO` and `PRB` in `$#`, scriptable contact, `G43.1`/`G49`, `A:` (S7-C22).
- [x] 6. connector-io: `[PRB:]`, `[TLO:]`, `A:` parsing; `tool_hold` feeds the guide, `G43.1`, retry, resume at `G53 G0 Z<safe>`; byte tests on the virtual GRBL (S7-C6, C9, C10, C12 to C14, C17, C22).
- [x] 7. editor-wasm: `session/cnc/tool_change.rs` plan mapping, string table, offline views JSON; app `connector_plan.rs` `SubmitChangePlan` after `JobAccepted` (S7-C11, C15, C18, C26).
- [~] 8. Frontend: `ToolChangeGuide` in the Operations tab is built (S7-C11, C15, C16, C19, C20); the Set up steps (S7-C24, C25), the Play bar line, the announcer and the canvas markers are not (`docs/technical-debt.md`, slice 7).
- [x] 9. Docs: `docs/technical-debt.md` (SIM part of S7-C22: not covered, simulator not integrated).

## Validation

Tests are named `s7_cNN_...` in `curvyo-cnc-core/tests/tool_change_3q0n_s7.rs`, `curvyo-document-core/tests/tool_change_format.rs`, `curvyo-connector-core/src/change_guide/` and `tests/change_guide_3q0n_s7.rs`, `curvyo-connector-io/tests/tool_change_3q0n_s7.rs`, `frontend/tests/tool_change_3q0n_s7.test.ts`, `frontend/tests/tool_change_setup_3q0n_s7.test.ts`, `curvyo-editor-wasm/src/session/machine_pane/change_setup_tests.rs`, `curvyo-connector-core/tests/change_plans_3q0n_s7.rs` and `curvyo-app/src/connector_plan.rs`. The simulator part of S7-C22 (SIM-T1, SIM-T3) is not covered: simulator not integrated.

## Decisions made while building (Proposal)

11. **Set up writes the machine record and the open pages follow** (`follow_machine` after the write): a description matters on the pages that use the machine, and the offer of the Machines tab would not be seen from Set up.
12. **The steps' answers are checked per field by the session** (`machine_change_resolve_json`: the first refusal of an answered field, the guesses of "I don't know"), and written once (`machine_change_store`) through the Machines tab's record edit (key `tool_change`).
13. **Restart carries the plan, but a tool length sensor job starts over:** the offset lives in the controller and a restart cannot assume it (S7-C6 asks for a snap back; a plan has no first line of a change, so the safe option is the refusal with words).
14. **The plan of a waiting job** is taken as the held job's is (`SubmitChangePlan` for a listed job) and kept by job id until the job leaves.

5. **A probe that fails parks the stream and unlocks at once** (`$X`, so Jog and Home work); Retry rewinds the stream to the measuring lines (`Stream::rewind`, counts go back) and sends `$X`, `G53 G0 Z<safe>`.
6. **A probe line goes alone** (`is_system` matches `G38.2`), so an alarm leaves no lines behind it to answer `error:9`.
7. **`ResumePlanned`, `ChangeLine`, `ChangeOffsets`, `ChangeReplay`, `ChangeRanges`** are the machine's new commands; `ChangeProbe`, `ChangeProbeFailed`, `ChangeTlo`, `ChangeReport` its new events; `Output.change_log` carries the `admin.log` lines.
8. **The virtual GRBL answers `ok` after alarm 4 and 5** and prints `[PRB:..:0]` after alarm 5, as `mc_probe_cycle` does; `$#` prints the last probe; `Pn:P` shows while the tool is at or below the plate; `Ov:` comes every tenth report.
9. **The test rig homes with `$22=1`:** `connected_with_settings` unlocks the power-up lock first.
10. **Older tests with a "newer" format literal move by one** (CNC record 18 to 19, `RECORD_FORMAT_VERSION` assertions 17 to 18), and every `Status` literal gets `change: None`.

**Safety rework after the tester's run (commit 3fadb6297), Proposal:**

15. **GRBL-M3 and GRBL-STM write the description too.** S7-C21 names GRBL and grblHAL; the two twins are the GRBL family (same words, same `M0`), so they keep it, and their goldens `cnc_grblm3_toolchange_{a,b,c,d}.nc` and `cnc_grblstm_toolchange_{a,b,c,d}.nc` pin the bytes (equal to GRBL's today).
16. **No tool length outlives a job, by the connector, not the preamble.** GRBL's preamble has no `G49`, and adding one would change every `cnc_grbl_*` golden of a profile without a description (S7-C2 keeps them byte-identical). `GrblController` records a `G43.1` it wrote or a `G43` in the job's own lines; at the clean end of the job it writes `G49` and reports the end only after its answer; before a job's first line it writes `G49` while the record stands. A reset (Stop, a failed job, an alarm, the reset at connect and after a lost link) clears GRBL's offset (5r7c decision 6) and the record.
17. **A door, check mode or sleep during a change ends it, also during a jog or Home of its hold, and stops the job** as Stop does (S7-C17); a hold from outside is not an end (the rows stay, nothing resumes by itself); a Stop ends the guide when it is taken, not when the controller confirms it, and `GrblController` passes no hold, guide line or replay while its stop runs.
18. **The owner rule's confirmed Resume is the guide's Release** (S7-C16, S7-C20): refused while a row is open, with no `admin.log` confirmation; a Resume at a hold of a plan whose guide ended is refused.
19. **Zero Z in a sensor's measure hold after the offset was stored** sends `G49`, the zero, `G43.1 Z0` and `$#`; the contact of this change becomes the reference (ADR bnmk note 43).
20. **`Output.change_log` goes to `admin.log`** as `change-confirm <change> <tool> <row>` by the client.

# Plan for slice 9: ATC and the visible sequence

Criteria `S9-C1` to `S9-C22`. ADR qyhc. No new crate, no new dependency; `format_version` untouched; CNC record 18 to 19 (`changer`), project feature `cnc.tool_changer` v1 readonly. Path 1 (written moves) is verifiable on the virtual GRBL; path 2 (grblHAL `T<n> M6`) is built as far as it needs no controller fact. Every grblHAL ATC fact is an assumption until simulator issue #55 (SIM-T4) and the ADR `simulator-integration` exist (not covered: needs simulator issue 55).

## Decisions where the brief, the ADRs and the spec differ (Proposal)

1. **`changer` is a top-level record and copy key**, not a `Scenario::Changer` of `ChangeSetup`: the manual description keeps its own shape and the changer replaces it when both are there. Module `changer_setup.rs` (the ADR names `change_setup.rs`, which would pass 500 lines).
2. **The changer's sensor change is derived** (`ChangerSetup::as_sensor_setup`): the first tool's reference run, the probe and the route reuse the scenario C writer, so the offset is `G43.1` against a measured reference.
3. **Three holds per change** (tool out, tool in, measure). The guide's measure hold is "the last hold of the change" (was "any hold after the first"); the two tool rows resume their hold (`Row::resumes`), the "Confirm and continue" of `ux-notes.md` 13.5.
4. **A job tool without a pocket writes nothing** and says which (`ChangerError::NoPocket`); the first tool is assumed to be in the spindle at the start.
5. **Pick Z** must lie in the Z travel and not above the safe Z (S9-C1 does not say; writing outside it is unsafe).
6. **The controller's macro sends no plan**; its job text is `write_gcode`'s `T<n> M6` (golden `cnc_grblhal_atc_m6.nc`), its pane steps are configured and carry the chip Controller.
7. **`Failure` gains `SensorNotTriggered`, `PocketEmpty`, `ToolNotReleased`, `ChangerStopped`**; the sensor's failure comes from the plan (`MeasureKind::ChangerSensor`), the others from `changer_failure::classify` (assumed table). Retry for the probe, the sensor and an empty pocket, never for a tool that did not leave the spindle.
8. **Pick Z of the tests is -30**, above the virtual plate (-40): the virtual GRBL closes the probe pin at any XY below its plate.

## Tasks

- [x] 1. cnc-core: `changer_setup` (types, `check`, `check_tools`), `changer_file` (record and copy keys), CNC record 19, `DrawbarDwellS` (S9-C1).
- [x] 2. document-core: feature `cnc.tool_changer` v1 readonly, golden `cnc_tool_changer_v1.curvyo`, older-reader test (S9-C1).
- [x] 3. cnc-core: `changer_sequence`, `gcode/changer_write` and `write_gcode_changer`, goldens `cnc_grbl_atc_route.nc`, `cnc_grbl_atc_route_3.nc`, `cnc_grblhal_atc_m6.nc` (S9-C2, S9-C8).
- [x] 4. cnc-core: `change_route` (legs, obstacles, flags, `raised_safe_z`) and the safe-Z test over the goldens (S9-C3, S9-C4).
- [x] 5. connector-core: rows, holds, `MeasureKind::ChangerSensor`, pocket rows by position, sensor failure, `stopped_at`, `changer_failure` (S9-C6, S9-C7, S9-C10 to S9-C12 as our parsing, S9-C15, S9-C19, S9-C20).
- [x] 6. connector-io: three tools end to end, sensor not touched with Retry, Stop in the tool hold, `T<n> M6` on `error:20` on the virtual GRBL (S9-C5, S9-C6, S9-C8, S9-C15, S9-C19).
- [x] 7. editor-wasm: `changer.rs` (refusal words, written job, plan), strings and failure words, `tool_change_pane.rs` view model with the fixtures' keep-outs (S9-C1, S9-C2, S9-C3, S9-C4, S9-C14, S9-C16, S9-C20).
- [x] 8. Frontend: side pane kind `tool-change`, `ToolChangePane`, `ToolChangePlan`, `ToolChangeToggle`, live facts from the machine controls (S9-C14, S9-C16, S9-C18).
- [x] 9. Set up steps for a changer (S9-C22): the choice "Tool changer", then the steps Tool changer, Magazine and Sensor position; Raise safe Z and its per-change override in the file and the plan (S9-C4); the Play bar drives the pane at a change (S9-C17); `Status.stopped_at` and the footer's "Stopped at leg N" (S9-C19); Escape closes the pane (UX 13.10). Slice 9 criteria S9-C9 to S9-C13 and the `$G`/`$#` read after `M6` stay not covered (need simulator issue 55). See `docs/technical-debt.md`, slice 9.
- [x] 10. `change_guide/machine.rs` split into `machine/{events,steps,owner}.rs` (behaviour unchanged).

## Decisions of the second part of slice 9 (Proposal)

1. **One store, two records.** The steps write the changer (`edit_cnc` key `changer`, JSON of `changer_file`) once at the last step; a slice 7 scenario stored afterwards clears the changer (it would win otherwise); a Skip leaves both as they are. The probe's feed and distance take the "I don't know" guesses of slice 7 when unanswered.
2. **No route editor.** S9-C22 leaves the route to 1n95 slice F; the steps keep the stored route as it is.
3. **A pocket is typed or taken from the head** (X, Y and pick Z as three fields beside "Set pocket n from here" and "Add pocket here"); the tool number is a whole number; a pocket is sent only when whole. Refusals are `ChangerSetup::check`'s words, shown under the list with Next greyed "Fix the pockets first".
4. **Raise safe Z** is session state (`CncState.raised`, by page and change index), offered only for a known top and only up to the Z travel's top. The writer raises that change's retracts, route legs and probe start and lets its probe go as far further down (`ChangerSetup::with_safe_z`); the plan's retry height is the highest in use. The stock is an obstacle with a known top when the work offset's Z is known (work zero is its top); fixtures keep their unknown top until slice 15.
5. **Play drives the pane by a timer**: `cnc_play_change` names the change the Play position stands at; the pane steps through the change's steps at 0.7 s each, from the description, with no connector.
6. **`Status.stopped_at`** is a boxed `StopRecord` kept by the machine from `Guide::end`, cleared when the next guide begins; a status without it reads as none.

## Validation

Tests are named `s9_cNN_...` in `curvyo-cnc-core/tests/changer_3q0n_s9.rs`, `curvyo-document-core/tests/tool_changer_format.rs`, `curvyo-connector-core/src/change_guide/changer_tests.rs`, `curvyo-connector-io/tests/tool_change_3q0n_s9.rs`, `curvyo-editor-wasm/src/session/cnc/changer_tests.rs`, `curvyo-editor-wasm/src/session/machine_pane/changer_setup_tests.rs`, `curvyo-connector-core/tests/stopped_at_3q0n_s9.rs`, `frontend/tests/tool_change_pane_3q0n_s9.test.ts` and `frontend/tests/tool_changer_setup_3q0n_s9.test.ts`.

# Plan for slice 11: Axis calibration (a step of the Set up tab)

Criteria `S11-C1` to `S11-C14`; the `[sim #n]` parts (the second Mark within 0.05 mm of C12 on the real simulator) are **not covered: simulator not integrated**; the virtual GRBL's scripted scale covers C12's `[repo]` half.

## Decisions where the spec, the ADRs and the UX notes differ (Proposal)

1. **Spec wins over ADR p4a3 decision 4 and the adrs.md "Later slices" list** (Frage 41gw, UX D37, D38): there is **no** Calibrate button on the `$100` to `$102` rows and a measured correction is **never** a changed row of the Settings tab, so Settings' Write n never batches it. The correction step has its own press per row and sends `WriteSettings` for that key alone with `base` and `reason: Calibration`.
2. **`correct` is built with the steps kind only.** `Measured` and `Quantity` are `#[non_exhaustive]`, so slices 12, 14 and 16 add an arm without touching the callers (each caller matches with a wildcard). Types reuse `setup_units` (`LengthMm`, new `StepsPerMm`); no second `Millimetres`.
3. **`correct` on an exact match** (`m = c`) gives `WithinTolerance`, never a row; the raw formula is `steps_formula` and has the golden table of S11-C1. A result that is not finite, not positive or rounds to `0.000` is a `MeasureError`, never a proposal; the percentage is computed from the rounded value that is written.
4. **Mark legs on a mill** are `connector-core::calibrate_mark::mill_legs` (ADR p4a3 decision 2), one press per leg, each leg its own `MovePath`; the laser's ticks are `laser-core::calibration_ticks` text (golden `laser_calibration_ticks.nc`).
5. **`WriteSettings.reason`** is `Option<WriteReason>`, skipped when `None` so every other write is byte-identical; the `admin.log` detail gets ` (calibration)` appended only then (`500.000 -> 5000` stays as it is).
6. **S11-C10:** the database pick (`profile_from_entry`, qhxy) and the power test (slice 12) do not exist yet; the test covers the assistant (`Target` has no steps variant, every proposal row) and the test run's levels, and says so for the other two.
7. **The laser Mark job** (`laser-core::calibration::calibration_ticks`, golden `laser_calibration_ticks.nc`) is checked in the session (the four checklist lines, the typed power and speed, `$30`, laser mode on, the room inside a known travel along and across the axis) and sent by the app through the existing `connector_send_page_job` (job text as the raw body, `start: true`, dialect `gcode`, mode `laser`): no new host command. It is an ordinary job, so the job rules and Stop of `0118` apply; the step ends when the connector was busy and is idle again.
8. **Frontend deviations:** the mill's legs are plain rows (not `ToolChangeRows`); the canvas markers of UX 15.6 are not drawn; the Set up step list gets "Calibrate" by the tab (`STEPS` of slice 1b/4b is unchanged, so its tests stay).
9. **Not covered:** S11-C12's `[sim #59]` half (the simulator is not integrated); S11-C10's database pick (`profile_from_entry`, qhxy) and power test (slice 12) do not exist yet.
10. **`curvyoctl`:** `--machine` is accepted as an alias of `--connector`; a correction above 5 % needs `--again <mm>` to be written (the CLI's second entry).

## Tasks

- [x] 1. library-core: `correction.rs` (`correct`, `second_entry`, table tests incl. rounding and degenerate measurements) (S11-C1, S11-C2).
- [x] 2. library-core: `calibrate_axis.rs`, the step's state machine (discard rules, 10 minutes, second entry, defaults) (S11-C2, S11-C3, S11-C9, S11-C14).
- [x] 3. connector-core: `WriteReason` and `WriteSettings.reason`; `calibrate_mark::mill_legs` (S11-C4, S11-C6, S11-C8).
- [x] 4. connector-core virtual GRBL: scripted true steps per mm, `actual_position()` (S11-C12).
- [x] 5. connector-io: reason to `admin.log`; byte-level tests on the virtual GRBL (C4, C6 Stop, C7 zero bytes, C8, C12) (S11-C4, C6, C7, C8, C12).
- [x] 6. laser-core: `calibration_ticks` and golden (S11-C5, S11-C6).
- [x] 7. ctl: `settings calibrate` (S11-C11).
- [x] 8. editor-wasm: `machine_pane/calibrate.rs`, wasm bindings; S11-C10 test (S11-C3, C7, C9, C10).
- [x] 9. app + frontend: `reason` on `connector_write_settings`, `CalibrateStep`, `CorrectionStep`, `correctionView.ts`, `useCalibrate` (S11-C3, C4, C5, C7, C9).

## Validation (slice 11)

Tests are named `s11_cNN_...`: `curvyo-library-core/src/{correction,calibrate_axis}/tests.rs` (C1, C2, C3, C9), `curvyo-connector-core/src/calibrate_mark.rs`, `src/virtual_grbl/tests_s11.rs` and `tests/calibrate_3q0n_s11.rs` (C4, C6, C8, C12 double), `curvyo-laser-core/src/calibration_ticks/tests.rs` (C5, C6 golden), `curvyo-connector-io/tests/calibrate_3q0n_s11.rs` (C4, C6, C7, C8, C12 on the virtual GRBL), `curvyo-connector-ctl/tests/calibrate_3q0n_s11.rs` (C11), `curvyo-editor-wasm/src/session/machine_pane/calibrate_tests.rs` (C1 to C4, C6 to C10), `frontend/tests/calibrate_3q0n_s11.test.ts`.


# Plan for slice 12: Laser power tests (a step of the Set up tab and a connector fire step)

Criteria `S12-C1` to `S12-C14`; `[sim #56]` S12-C13 is **not covered: simulator not integrated**.

## Spike: does the fire step fire in GRBL laser mode (S12-C5, ADR p4a3 decision 10)

Decided from GRBL 1.1's documented behaviour; **not verified on hardware** (S12-C5 stays "not verified on hardware").

- Source: the GRBL 1.1 wiki page "Laser Mode" (https://github.com/gnea/grbl/wiki/Grbl-v1.1-Laser-Mode), read 2026-12-14:
  "Constant laser power mode simply keeps the laser power as programmed" (`M3`); `M3` "can be used to keep
  the laser on for focusing"; "When not in motion, `M4` dynamic mode turns off the laser"; "a `G0` rapid
  motion mode or `G38.x` probe cycle will never turn on and always disable the laser", and `G0` is the default
  motion mode after power-up or reset. The page says nothing about `G4`.
- Reading: `M3 S<n>` keeps the beam on at standstill, `M4` does not; under the default `G0` the beam is
  disabled, so a bare `G1` must come first. `G4 P<s>` neither disables nor is documented to keep it, so the
  dwell firing is the one open point.
- Chosen (the variant that is **safe either way**): the lines of the already accepted pulse block of `0118`
  2d (`adrs.md` P5, same source and reasoning there): `G1 M3 S<s>`, `G4 P<seconds>`, `M5 S0`, in one write.
  If the dwell fires nothing, nothing burns (the safe failure); if it fires, the block ends itself. Variant (b)
  (a logged `$32=0` write with a restore) is **not built**: it would add a settings write on every end, which is
  the unsafe direction. Refused when `$32` is not read as 1 (the same refusal as the pulse).
- Safe rule in both readings: the block carries its own `M5 S0`; Stop, a hold or door, a late block (dwell +
  1 s), `error:` on the last line, the holder's connection closing, a lost link and an alarm or an unasked
  reset each end with `M5` written by the connector (`finish_stop`, `SAFETY`, `fire_ended_by_loss`).

## Decisions where the brief, the ADRs and the spec differ (Proposal)

1. **The ramp is a recipe shape, not a new resolver** (S12-C1): `TestRecipe` with one row (`rows.count == 1`,
   Speed fixed, Power on the columns, 3 to 20 columns); `ramp_recipe` builds it, the grid's resolver, layout
   and ops are unchanged. `laser.power_ramp` v1 (readonly) is `used` when any test grid's recipe has one row;
   golden `laser_power_ramp_v1.curvyo` in `curvyo-document-core`.
2. **S12-C3's golden is the pattern writer** `curvyo-laser-core/src/job_write_ramp.rs` (one outline per
   square at its own `S`, laser mode, final `M5`, `S0`), not the document's full job path: the squares a
   placed ramp resolves to go through the ordinary job pipeline, which this slice did not change.
3. **`FireTest` reuses the pulse's state** (`Pulsing`, the focus slot, the deadline and the stop of G12) with its
   own command `Fire`, its own refusals (`fire_test.rs`: request bounds in the machine, a fresh status within 2 s,
   `Door`/`Pn:D`, laser mode, `S` within `$30` at the controller) and the answer `FireEnded` to the asking
   connection only; a second asking connection is refused. Every refusal at the controller answers
   `FireEnded { refused }` with nothing written.
4. **The scale is `correct`'s `Measured::Watts`** (`Source::Meter`): a proposal has no lengths (`commanded` and
   `measured` are 0 mm); the callers of the steps kind are unchanged (`Proposal::steps()` is `None` for it).
   The proposal is the meter's reading at the full `S` (step 10) with at least two readings; nothing is
   extrapolated. It reaches the head through `set_machine_value("head.<i>.power")` on the maker's press,
   never the controller.
5. **The Power step uses the correction step's row with the press word "Use"** (`pressLabel`).
6. **"Laser state not confirmed" is app side**: the connector's `Status` carries no `A:`, so any Idle status
   after an end confirms (UX 16.6 "where the controller sends `A:`").
7. **Record format 15** carries `power_floor`, `power_saturation`, `power_curve`, written only when set; an
   older record opens unchanged and keeps its format when nothing is set. Tests that used 15 as "the next,
   newer format" now use 16.

## Tasks

- [x] 1. connector-core: `fire_test.rs` (bounds, `fire_state_refusal`, `fire_wire_refusal`, `fire_lines`), `FireTest` and `FireEnded`, `Motion` access, the machine's `fire.rs` and its end paths (S12-C5 to C8, C12, C14).
- [x] 2. connector-io: `Fire` command at GRBL (fresh status, door pin, laser mode, `$30`), `M5` after an alarm or an unasked reset, the hub's `fire_test` and `fire_gone`, the session's wait (S12-C5 to C8).
- [x] 3. connector-io: byte-level tests on the virtual GRBL (a frozen machine clock keeps a step in flight): block bytes, refusals write nothing, Stop, door, the holder's connection closing, a second step refused.
- [x] 4. document-core: `laser.power_ramp` v1 and golden (S12-C1).
- [x] 5. laser-core: `test_ramp.rs`, the ramp shape of the recipe and its JSON, `job_write_ramp.rs` and `laser_power_ramp.nc` (S12-C1 to C3).
- [x] 6. laser-core: `power_curve.rs` (`linearity`, `reading`, `PowerTest`), record format 15 and golden `format15_power_test.json` (S12-C4, C9, C11).
- [x] 7. library-core: `correct` with `Measured::Watts` (S12-C10).
- [x] 8. laser-core: `power_run.rs`, the fire sequence's state machine (S12-C5 to C8, C14).
- [x] 9. editor-wasm: `machine_pane/power_test.rs`, wasm bindings (S12-C4 to C12).
- [x] 10. app + frontend: `connector_fire_test`, `usePower`, `PowerStep`, `PowerCurveChart`, `powerView.ts`, the step in the Set up tab.
- [x] 11. The ramp block of the Power step (`RampBlock.tsx`: ramp line, Place a ramp, the two picks; session `test_grid/ramp.rs` and the `ramp` key of the step's view), the Test grid tool's Rows **None** choice (`TestRecipe::with_ramp` / `without_ramp` / `with_ramp_field`, `clamp_ramp`; the bar and the Style tab's block hide Min, Max and Count; the clamp line is the bar's own notice), the stored results' line under the first head's Power field (`PowerTest::results_line`, `HeadsView.results`), the ramp half of S12-C7 (`rampStartRefusal` in the Start press of a page that holds a ramp), the `admin.log` line `fire-test` (client, `S`, dwell; one per step that fires) and the byte-level tests (an `error:` on `M5 S0`, an alarm during the dwell, a member's `FireTest`). Decisions 8 to 10 below.
- [ ] 12. **Still not built:** S12-C5 and S12-C13 on real hardware or the simulator; a ramp's squares in the camera snapshot (slice 13, blocked on `0120`).

## Decisions of the second pass (Proposal)

8. **The step's gate takes only what the status carries (item 4 of the brief).** `Status` has no `Pn:`, `$32` or age, and ADR p4a3 lists the new protocol surface (`FireTest`, `FireEnded`, `WriteSettings.reason`) without a `Status` field, so none is added (and an older connector would not send it). The ctx the app gives the session is `door` (the `Door` word) and `no_status`; `GateFacts` lost `laser_mode_off`, and `status_stale` became `no_status`. The connector's `fire_wire_refusal` is the only gate for a status older than 2 s, `Pn:D`, laser mode and `$30`; its sentence reaches the failure line ("Fire stopped at step 1: Laser mode is off.") and a refusal leaves Fire open (`s12_c07_what_the_connector_answered...`). Consequence: Fire is not greyed for those three causes before the press; the press is answered at once with nothing written.
9. **A ramp's Start** (S12-C7, UX 16.6): the Operations Start press of a page that holds a ramp (`active_page_holds_ramp`) is refused in the app on no status, a `Door` word or an `Alarm`, with the failure line "Not started: ...". It is a line of the footer's failure slot, not the `notStarted` store (no job was sent by it). It is the app's gate only, see technical debt (2).
10. **The clamp has one limit today:** a head has no power cap (`qg91` heads limit feed), so a ramp is clamped to the profile's 100 % with "Last power clamped to 100 %, the profile's maximum."; `clamp_ramp` takes the limit as a parameter for the day a head gets one.
11. **Fresh report first, laser mode for the ramp:** `FireTest` and the focus pulse (`grbl/fresh.rs`) write nothing until a status report read after the request says `Idle`, without `Pn:D` and without the laser on in `A:`; the jogs of Go to, the calibration marks and the test pattern are `$J=` lines, which GRBL refuses outside Idle and Jog, so they stay as they are. The ramp job keeps `M4` on across its `G0` travels, which only stays dark in laser mode, so `ramp_job_on` and the connector's `SubmitJob` (`LaserModeOff`, `LaserModeUnknown`) refuse it before any byte unless `$32` is read as 1.

## Validation (slice 12)

Tests are named `s12_cNN_...`: `curvyo-connector-core/src/fire_test/tests.rs` and `tests/fire_3q0n_s12.rs`
(C5 to C8, C12), `curvyo-connector-io/tests/fire_3q0n_s12.rs` (C5 to C8 on the virtual GRBL's byte
recording), `curvyo-document-core/tests/power_ramp_format.rs` (C1), `curvyo-laser-core/src/test_ramp_tests.rs`,
`job_write_ramp_tests.rs`, `power_curve_tests.rs`, `power_run_tests.rs`, `tests/power_ramp_3q0n_s12.rs`,
`tests/power_test_record_3q0n_s12.rs` (C1 to C4, C9, C11), `curvyo-library-core/src/correction/tests.rs` (C10),
`curvyo-editor-wasm/src/session/machine_pane/power_test_tests.rs` and `src/session/test_grid/ramp_tests.rs` (C1, C2, C4 to C12), `curvyo-app/src/connector_fire.rs`,
`frontend/tests/power_3q0n_s12.test.ts`.

## Slice 15: Workholding in the route and the toolpath (ADR eaet)

### Decisions where the brief, the ADR and the code differ (Proposal)

1. **One check, two callers.** `curvyo-cnc-core/src/keep_out.rs` holds `crossings` (S15-C4, C11); slice 9
   had not created it, so its route check moved in: `change_route::check` is now a thin adapter that
   builds the legs and `KeepOut`s and calls `crossings` (the public `route_check`, `Obstacle` and `LegFlag`
   did not change; `Obstacle::polygon` takes a rotated footprint and a `grow`). The check grows a footprint
   by a circle (distance to the polygon), so a rotated clamp is no bounding box.
2. **Tolerance reads like this:** a leg touching the grown footprint within 0.01 mm is inside; a leg at or
   within 0.01 mm of the top plus 5 mm is clear. An unknown top reaches the top of the Z travel.
3. **Raise over fixtures is a job rewrite, not a text post-pass:** `curvyo-cnc-core/src/raise_over.rs`
   (the ADR names `gcode/raise_over.rs`) turns each crossing rapid into hop up, XY at the hop, way down on
   the `CncJob`, so every dialect and writer entry takes it unchanged. A hop is the highest crossed top plus
   5 mm, at least the global retract and at least the rapid's own Z, at most the top of the Z travel; with
   an unknown top and no known Z-travel top (no work offset Z) nothing is raised. A crossing the cap leaves
   stays flagged. A Drill written as a canned cycle
   (`OutputFormat::writes_canned_drills`) takes the holes alone and travels between them at the initial
   height, so its rapids are left as they are and the check, which judges the job as written, keeps them
   flagged. The Toolpath view does not draw the hops.
4. **A default or missing height is not stored:** only a typed height writes `x.curvyo.cnc.fixture_height`
   (`{ mm, origin: "typed" }`), so a page of defaults lists no feature and opens in an older build as today.
   `origin: "default"` is the absence of the key.
5. **A grid has no keep-out** (a marking on the bed, not a thing on it); a holder has no default height and
   counts as unknown.
6. **The work offset** reaches the session as `set_cnc_work_offset` (X, Y, and Z when reported), set by the
   frontend from the connector's status; the toolpath check and its marks need it (S15-C10). Fixtures are in
   page coordinates which are work coordinates, so the offset's Z alone places the top of the Z travel.
7. **Route legs are not lifted by the option:** S15-C8's "the same guard for the route of S9-C3" is met by
   the one check (the route check flags a leg by name, S15-C11) and slice 9's **Raise safe Z**; Raise over
   fixtures does not rewrite the changer's G53 legs on its own.
8. **Words:** the Start rows read "The toolpath enters Clamp 3" and "Fixtures not checked" under the word
   "Check"; a route leg over a typed height reads "Leg 2 passes Clamp 3 below the safe Z." (the stock
   keeps slice 9's "less than 5 mm above its top").
9. **Not built:** S15-C12 (simulator, "not covered: simulator not integrated"); the 3D preview's keep-out
   boxes and the keep-out labels and warning discs on the canvas (the outlines and red segments are drawn);
   the hops of Raise are not drawn in the Toolpath view.

### Tasks

- [x] 1. cnc-core: `keep_out.rs` (`crossings`, newtypes, `default_height`, `grow_polygon`) with the table tests (S15-C4).
- [x] 2. cnc-core: `change_route::check` calls `crossings`; the slice 9 tests unchanged (S15-C11).
- [x] 3. cnc-core: `raise_over.rs`, `toolpath_legs`, golden `cnc_grbl_raise_over.nc`, the property test (S15-C7 to C9).
- [x] 4. document-core: feature `cnc.fixture_height` v1 readonly, `used`, golden `cnc_fixture_height_v1.curvyo` (S15-C1, C3).
- [x] 5. editor-wasm: `cnc/workholding.rs` (keep-outs, check, Raise switch, work offset, lines and rows), `workholding_draw.rs`, the export (S15-C5 to C7, C9, C10).
- [x] 6. editor-wasm: `set_fixture_height`, `use_fixture_height`, the row's `height`; the route's heights and labels (S15-C1, C2, C11).
- [x] 7. frontend: `FixtureHeightField`, the Output switch, Start rows, the Play bar tail, the work offset (S15-C13).
- [ ] 8. **Not covered:** S15-C12 (simulator).

### Validation (slice 15)

Tests are named `s15_cNN_...`: `curvyo-cnc-core/src/keep_out_tests.rs` and `tests/keep_out_3q0n_s15.rs` (C4, C5, C7 to C9,
C11), `curvyo-document-core/tests/fixture_height_format.rs` and `features_used.rs` (C1, C3),
`curvyo-editor-wasm/src/session/cnc/s15_tests.rs` (C1 to C3, C5 to C7, C9 to C11), `frontend/tests/workholding_3q0n_s15.test.ts` (C13).

## Slice 16: Probing the workpiece (ADR 658s)

### Decisions where the brief, the ADR and the code differ (Proposal)

1. **`Probe` is new, not a generalisation.** `ProbeZ` of 1n95 slice F was never built (no message, no `probe.rs`); slice 7's
   probing runs inside a tool change's job stream and stays as it is. `Probe { axis, direction, max_travel, feed }` and
   `Probed { contact, text }` are the first leg messages (`curvyo-connector-core/src/probe.rs`, `machine/probe.rs`,
   `curvyo-connector-io/src/grbl/probe.rs`); the new error code is `ProbeClosed` (`errors/codes_3q0n_s16.json`).
2. **The leg runs in the pulse's state and slot** (as the fire step of slice 12): `State::Pulsing`, the `FocusRun` slot, the
   fresh-report gate (`Gated::Probe`), the machine's own deadline (the leg's time at its feed, plus 2 s for the report and 5 s)
   in place of a dead man, and the hub's fire waiter and `fire_gone` (a closing connection stops the leg). No new `State`.
3. **The wire:** the `G91 G38.2 <axis><sign><travel> F<feed>` line goes out alone, after a report read after the request says
   `Idle` with the pin open and the door closed (a closed pin ends the leg with `ProbeClosed` and zero bytes, `Closed`).
   `G90` is written only after the contact's `ok` and never in an alarm; after `ALARM:4`, `ALARM:5`, an `error:`, a hold,
   a door, a reset or Stop nothing further is written but the connector's own stop (`M5`, `M9`). The spindle-off guarantee
   (`M5`, `M9`) may precede the probe line, as before any motion. Stop during a leg is `begin_stop` (hold, reset).
4. **Touches:** a Z, edge or corner contact is two touches (fast, back 1 mm, slow at 20 % within 2 mm) that must agree within the
   tolerance; a centre's four contacts are single touches (UX 18.5 lists them as such; **Proposal**), each followed by a 1 mm back-off.
   The cycle is the app's: `curvyo-cnc-core/src/probe_cycle/` is pure and the session (`machine_pane/probe.rs`) joins it to
   the connector's messages through JSON the host carries out.
5. **Corner** probes both edges from one start with "Back to the start" between (UX 18.5); the maker stands the probe where both
   directions meet an edge (a vice corner, a stop pin pair). A single start outside a convex corner cannot touch both faces.
6. **Boss is not built:** it needs Z moves over the workpiece, which ADR 658s decision 2 forbids for XY cycles; the session
   refuses it with "Boss is not built yet". A hole larger than the max travel is refused with the number (the spec's rule; UX 18.3
   says twice the max travel, the spec binds).
7. **Z uses the contact itself:** Plate gives the contact minus the thickness, Stock top the contact (S16-C7); the ball's radius is
   applied on X and Y only.
8. **Apply** reads `$G` and writes one `G10 L20` through the existing `SetPoint` (the points path of slice 4c: owner, locks, log);
   the value is the head's fresh machine coordinate minus the probed coordinate.
9. **The virtual GRBL's scene** (`virtual_grbl::Scene`) replaces the plate's Z: a top, axis-aligned walls and a round hole, with the
   probe's ball radius and a ceiling; `set_probe_z` keeps its meaning.
10. **Not built (see Tasks):** the sensor's "Probe the top" in the Set up tab (S16-C8's second half), `Pn:P` as a fact in the
    heading (the connector's `Status` carries no pins), the canvas drawing of legs and contacts, the second-press Check again.

### Tasks

- [x] 1. cnc-core: `probe_cycle/` (`cycle.rs`, `geometry.rs`, `plan.rs`, `keep.rs`) with table tests, every failure at every step (S16-C4, C6, C7, C9, C10, C11).
- [x] 2. library-core: `Measured::Offset`, `Quantity::Offset`, `Change::Difference`, `Source::Probe`, `Measurement::probed_offset` (S16-C8).
- [x] 3. connector-core: `Probe`, `Probed`, `ProbeClosed`, `probe.rs`, `machine/probe.rs`, `Event::ProbeEnded`, `ControllerCommand::Probe` (S16-C2, C3, C5, C11, C12).
- [x] 4. connector-core: the virtual GRBL's `Scene` (S16-C13).
- [x] 5. connector-io: `grbl/probe.rs`, the fresh gate, the hub's waiter, byte-level tests (S16-C2 to C5, C11, C13).
- [x] 6. editor-wasm: `machine_pane/probe.rs`, the wasm bindings, the end-to-end test on the virtual GRBL (S16-C1, C6 to C11, C13).
- [x] 7. app + frontend: `connector_probe`, `useProbe`, `ProbeSection`, `probeView.ts`, the section in the Jog tab (S16-C1).
- [ ] 8. **Not built:** the sensor's top probed once (S16-C8's second half), `Pn:P` in the heading, canvas legs and contacts, S16-C14 (simulator: "not covered: simulator not integrated").
- [x] 9. Safety rework after the tester's findings (Proposal; the leg keeps safety rule 1's `G91 G38.2` form, so spec, ADR 658s
  and the goldens stay): (a) connector-io `grbl/distance.rs`: a `G91` line written (the leg, a job's measuring lines) and no
  `G90` answered since is noted, and `G90` goes out after an unlock's or a homing's `ok`, once a job held after a failed
  measuring probe stands `Idle`, and before the first line of any stream; a reset clears the note (S16-C4, S7-C9);
  (b) `SetPoint` on a work zero reads `$G` first, and the probe's Apply is the new `PointSet::ActiveValues`, refused with
  words when `$G` names another active system (S16-C8, S4c-C16); (c) the session vets every leg it hands out, the back-offs
  and slow seeks after an event too, against the fixtures and the connector's bounds, ignores a second press while a leg
  runs, says `fixtures_unchecked` in the plan for the checklist row, and discards a proposal after ten minutes
  (`IDLE_LIMIT`) (S16-C2, C10, C11, safety rule b); (d) cnc-core rounds a leg's feed down, never up (S16-C6).

### Validation (slice 16)

Tests are named `s16_cNN_...`: `curvyo-cnc-core/src/probe_cycle/tests.rs` (C3, C4, C6, C7, C9 to C11),
`curvyo-library-core/src/correction/tests.rs` (C8), `curvyo-connector-core/src/probe.rs` and `tests/probe_3q0n_s16.rs` (C2, C3, C5, C11, C12),
`curvyo-connector-io/tests/probe_3q0n_s16.rs` (C2 to C5, C11, C13 on bytes), `curvyo-editor-wasm/src/session/machine_pane/probe_tests.rs` (C1, C4, C6 to C11)
and `tests/probe_3q0n_s16.rs` (C13 end to end), `curvyo-app/src/connector_probe.rs`, `frontend/tests/probe_3q0n_s16.test.ts` (C1, C15).
The rework (task 9): `curvyo-connector-io/tests/probe_modal_3q0n_s16.rs` (C4 modal state, C8 `$G` first, refused, locked),
`tests/tool_change_3q0n_s7.rs` (S7-C9 `G90` after the parked failure), `machine_pane/probe_tests.rs` (C10 later leg, plan row,
`work_offset` semantics, the ten-minute expiry), `frontend/tests/probe_checklist_3q0n.test.ts` (C10 checklist).

## Slice 10a: LinuxCNC as a controller kind for settings (ADR rgmg)

Built on the `Controller` trait (a fifth implementation, no new trait) and slice 1's table, Write path, locks and `admin.log`. The new
seam is the enum `SettingsSource { Grbl, LinuxcncIni }` with `KeyKind` (two implementations: the `$` table and the INI file). No new crate,
no new dependency (`sha2` is already in `curvyo-connector-io`), project `format_version` untouched, connector config format 8.

### Decisions

1. **INI syntax from the LinuxCNC documentation** ("INI configuration"): `#` and `;` start comment lines only, a `#` after a value is part of the
   value, the value is everything after the first non-blank after `=`, a trailing backslash continues a value, `#INCLUDE` lines stay opaque.
   **Proposals:** a key that stands twice (or in two blocks of one section name) and a continued value are rows to read, never to write; names are read
   upper case; a key outside a section, without `=`, over 255 bytes or with other characters than letters, digits and `_` has no row.
2. **Fixtures are written for Curvyo** (LinuxCNC's sample configurations are GPL, not copied): `tests/fixtures/linuxcnc/` with a README that cites
   the documentation page (it carries no licence text) and lists the syntax cases each file exercises. The spec's "a real one" is replaced by this.
3. **Path rules (Proposal, the ADR names none):** the one file is the configured `ini` path (config validation: absolute, no `..` part, no control
   character); a write refuses when that path is a symbolic link (the rename would replace the link); backup folder and temp file are Curvyo's names.
4. **The controller exists from the start** (as the fake one), because the settings are a file and need no link; `linuxcncrsh` is the link that
   comes and goes (`Controller::link`), a lost link keeps the controller and writes no byte (no GRBL reset byte). `open_failed` does not turn the
   machine to `NoController` for it.
5. **Stop-only gate in the hub** (`hub/stop_only.rs`): `Stop` goes to the controller (`set abort`), every motion, point and job message is
   `NotForController` ("Not for LinuxCNC yet") before the job machine, no byte.
6. **Refusal while on or running** from the facts the replies reported; a machine that reported nothing (LinuxCNC not running) does not refuse.
7. **`curvyoctl`:** `set` and `import` print the diff and write only with `--yes`; `diff -f` and `import -f` take an INI text of the same syntax and change
   only the numeric mapped keys both files have (Proposal: the ADR names no import format).
8. **Unverified until simulator issue 57:** every `linuxcncrsh` spelling and reply shape (`rsh.rs`, `status.rs`), the fact field names, whether
   `[AXIS_x]` or `[JOINT_n]` is enforced, the TRAJ and SPINDLE key names of the catalogue. Tested only against our own parsing.

### Tasks

- [x] 1. core: `settings_source.rs` (`SettingsSource`, `KeyKind`, `ini:` keys, `is_point` fixed so an INI key is never a point; `needed_format` 8) (S10a-C2, C6, C12).
- [x] 2. core: `ini/` (parse, `rows`, `apply`, `unified_diff`, `FileHash`, `SettingsFile`) with goldens `tests/fixtures/linuxcnc/` (LF and CRLF) (S10a-C2, C3, C4).
- [x] 3. core: `settings_catalogue_ini.rs` (names, groups, units, ranges), `out_of_range` for INI keys (S10a-C2, C6).
- [x] 4. core: messages (`SettingsRead.source/file/cause`, `WriteSettings.file_base`, `SettingsWritten.file`), `ErrorCode::NotForController`, events, config kind `linuxcnc-rsh` and format 8, `facts.rs` (S10a-C1, C5, C7, C8, C9).
- [x] 5. connector-io: `settings_file.rs` (`FileSystem` trait, `RealFs`, `IniStore`: hash check, verified backup, atomic replace, symlink refusal) tested with a failing double at every step (S10a-C5).
- [x] 6. connector-io: `linuxcnc/` (controller, `rsh.rs`, `status.rs`), `controllers.rs` arm, `ControllerChoice::Linuxcnc`, link endpoint, hub routing, `stop_only`, `admin.log` line (S10a-C1, C5 to C9).
- [x] 7. ctl: `settings get|set|export|import|diff` on INI keys, `--yes` (S10a-C10).
- [x] 8. app, editor-wasm, frontend: the file source in the Settings tab: groups, the diff in place of the table, Confirm, "after restart", Other keys (S10a-C2, C4, C7, C12).
- [ ] 9. **Not built:** S10a-C11 and the live half of C8 (`[sim #57]`: not covered: simulator not integrated); facts are parsed (`status.rs`) but not yet put into the `Status` message or the guide's rows;
  the app's status does not say that `linuxcncrsh` is unreachable; the review shows the backup's folder, not its exact name; `#INCLUDE`d keys are listed in core (`IniDoc::includes`) but not shown.

### Rework after the tester (slice 10a)

Rules (**Proposal**, vetoable at the demo): a file key is writable only when the catalogue maps it as a number AND its value in the file is a plain number (`ini::fate`, one judgement for the panel's diff, `curvyoctl` and the connector; a value followed by other text, as `5 # fast`, is read-only and the line is never touched); a diff shows only what will be written (numbers compared with the catalogue's tolerance, `30` = `30.0`); a failed backup write is removed; a leading byte order mark is skipped for parsing and kept on write; `WriteSettings` for a file without `file_base` is refused; while the link to `linuxcncrsh` is up a write needs a machine state reported within `STATUS_FRESH` ("LinuxCNC has not reported its state."), with the link down it is allowed.

### Validation (slice 10a)

Tests are named `s10a_cNN_...`: `curvyo-connector-core/tests/linuxcnc_ini_3q0n_s10a.rs` and `src/facts.rs`, `src/ini/tests.rs` (C2, C3, C8, seam, config),
`curvyo-connector-io/tests/linuxcnc_3q0n_s10a.rs` (C1, C4 to C9, C12), `curvyo-connector-ctl/tests/linuxcnc_3q0n_s10a.rs` (C10),
`curvyo-editor-wasm/src/session/machine_pane/file_source_tests.rs` (C2, C4, C6, C7), `frontend/tests/linuxcnc_3q0n_s10a.test.ts` (C4).

## Slices 10b and 10c: Smoothieware and Duet as settings sources (ADR xc9v)

Two more arms of 10a's seam (`SettingsSource::{SmoothieConfig, DuetConfigG}`, `KeyKind::{Smoothie, Duet}`), no new trait, crate or dependency; project
`format_version` untouched; connector config format 9.

### Decisions

1. **One dispatch, not three copies.** `file_model.rs` (`parse_for`, `rows_for`, `plan_for`, `apply_for`, `review_for`, `key_changes`) and `file_catalogue.rs`
   (`file_entry_of`) are the only places that know which syntax a source has; the panel, `curvyoctl` and the connector call them, so the rule "a key of a file
   is writable only when the catalogue maps it as a number AND its value is a plain number" is one judgement. 10a's `ini::fate` and `apply` take a parsed
   document now (`plan_doc`, `apply_doc`); their text-taking forms stay.
2. **Smoothieware** (`smoothie_config.rs`, `smoothie/`): the `config` text is read with `cat`; the model keeps every byte; a trailing `# comment` is documented syntax
   and stays byte for byte because the value's span ends before the blanks that lead to it (a longer value moves the comment's column, nothing else). That is a
   property of our splice (preview, export, tests); whether the firmware's own `config-set` keeps comments is its behaviour and unverified. Pin keys read like
   numbers (`alpha_step_pin 2.0`) and are never mapped. A write is a dialogue driven by `advance()`: `cat`, hash against the sender's base, verified backup of the
   bytes just read (`settings_file::keep_backup`, shared), then `config-set sd <key> <value>` and `config-get sd <key>` per key, stop at the first error or
   mismatch (later rows `NotSent`), a last `cat`. No reset is sent. The words and shapes of the console are in `smoothie/console.rs` (6 assumptions, named once).
   Stop is `M112` (no softer stop is documented). Transports: `smoothie-serial` and `smoothie-tcp`; no GRBL reset byte on a lost link.
3. **Duet** (`duet_config_g.rs`, `duet/`): every parameter of a line of `M92`, `M201`, `M203`, `M208`, `M566` is a row `duet:M92.X`; `;` outside quotes and `(` start a
   comment, `N<n>` and `*<checksum>` are read; letters in either case; `M208` carries its `S` word in the key (`M208S1`; `S0` and no `S` are `M208`), so its two lines of a
   normal file stay writable. **Proposals** (all err towards read-only): a code on two lines holds every row of both lines; a checksummed line, a line inside an
   `if`/`elif`/`else`/`while` block and a non-number word (`{...}`, a string, `X80:80`, `X80Y80`) are never written; no row for a line of another code.
4. **Where `config.g` lives and how the connector gets it (S10c-C3, ADR xc9v, precise):** the connector reads and replaces `config.g` as a **file on its own host**, at the
   configured `config_g` path: the virtual SD of a board in SBC mode (`/opt/dsf/sd/sys/config.g`) or a mounted card or share. The write is 10a's protocol
   unchanged (hash check, verified backup in `<state>/backups/<machine>/`, temp file and rename, never any other file). **Not built:** a standalone board whose
   `config.g` is reachable only through its HTTP file interface (`rr_download`, `rr_upload`) or `M28`/`M29`: those are unverified until the simulator (issue 58); the
   ADR's upload-and-compare flow would be built on top of the same `FileSystem` seam then. Without `config_g` the tab shows no rows and the cause "Settings need
   config.g on the connector's host".
5. **Override (S10c-C2):** `M98 P"file"` and `M501` (reads `config-override.g`) name other files; the connector reads them beside `config.g` (plain relative names only,
   at most 8 files, 3 levels, each once; how the firmware resolves `M98` names is unverified) and `SettingsRead.notes` carries one `RowNote` per parameter another
   file sets again. **Deviation:** the table shows `config.g`'s own value (the value the diff and the hash compare against), the effective value is in the detail
   line "<file> sets this again (<value>). A change in config.g may not be the one that runs." and not in the value cell.
6. **Stop on a Duet** is one HTTP request (`GET /rr_gcode?gcode=M112`, `Connection: close`), unverified; it is the only byte the Duet controller sends.
7. **Facts:** `FACTS_FIRMWARE` holds the Smoothieware cells (`M114`, `M119`) and the Duet cells (object model `M409` paths); like 10a's they are listed, not yet read.

### Tasks

- [x] 1. core: `SettingsSource` arms, `KeyKind::{Smoothie, Duet}`, `smoothie:`/`duet:` keys (grammar: no blank, `#`, line break, `;`), `file_catalogue.rs`, `file_model.rs`, `Hold::{Checksum, Conditional}`, config kinds and format 9, `FACTS_FIRMWARE`, `RowNote` (S10b-C1, C2, C5, C7; S10c-C1, C2, C6, C8).
- [x] 2. core: `smoothie_config.rs` with goldens `tests/fixtures/smoothie/`; `duet_config_g.rs` with goldens `tests/fixtures/duet/` (written for Curvyo; the READMEs cite the documentation pages).
- [x] 3. io: `settings_file.rs` stores a source (`IniStore::for_source`, `read_beside`, free `keep_backup`); `file_settings.rs` (read, write, notes) shared by `linuxcnc/` and `duet/`; `smoothie/` (state machine, `console.rs`); hub routing (`ControllerChoice::{Smoothie, Duet}`, `attach_linked`, `Controller::link` returns events), config fixtures (S10b-C2 to C4, C7; S10c-C3 to C5, C8).
- [x] 4. ctl: `settings get|set|export|import|diff` on `smoothie:` and `duet:` keys, `--yes` (key table for Smoothieware).
- [x] 5. editor-wasm, frontend: names, secondary text (`code`), "after reset"/"after restart", the key table review, the detail line under an overridden row.
- [ ] 6. **Not built:** every `[sim #58]` criterion (S10b-C5 live half, S10b-C6, S10c-C6 live half, S10c-C7): not covered: simulator not integrated; the live facts of `M119` and `M409`; Stop on a Duet with a password or in SBC mode; Duet's `config.g` over HTTP; the UX's "one row with the whole line" for a Duet line with no recognised parameter; a refusal while a program started elsewhere runs (nothing reports it yet); the review's backup line shows the backup's folder, not its exact name.

### Validation (slices 10b and 10c)

Tests are named `s10b_cNN_...` / `s10c_cNN_...`: `curvyo-connector-core/tests/smoothie_3q0n_s10b.rs` and `duet_3q0n_s10c.rs` (parsers, bytes, goldens, hostile text, generated change, config, facts),
`curvyo-connector-io/tests/smoothie_3q0n_s10b.rs` (the dialogue against a recording board) and `duet_3q0n_s10c.rs` (file protocol, overrides, Stop bytes),
`curvyo-connector-ctl/tests/smoothie_3q0n_s10b.rs` and `duet_3q0n_s10c.rs`, `curvyo-editor-wasm/src/session/machine_pane/file_source_firmware_tests.rs`, `frontend/tests/smoothie_duet_3q0n_s10bc.test.ts`.

## Slice 14: Closed loop = measure and correct, confirmed by the maker (ADR je51)

No new motion, crate or dependency; project `format_version` untouched. The loop is slices 11, 12 and 16's confirm-and-write step made one:
`correct` and `second_entry` in `curvyo-library-core::correction` are the only places that compute or word a correction, `CorrectionStep.tsx` the only component that draws one.

### Decisions (Proposal)

1. **One function, three kinds.** `correct` now applies the same two rules to every kind: smaller than the measurement's accuracy is `WithinTolerance` (steps: typed length 0.05 mm; power: 2 % of the reading, `METER_ACCURACY_PERCENT`; offset: the probe's repeatability), and larger than 5 % (steps, power) or 2 mm (offset, `SECOND_ENTRY_MM`) needs `second_entry`, which now takes all three kinds. `drift` is the one comparison of two measurements of one reference; `second_entry` and the probe's lost position both use it.
2. **Guards once** (`correction/guard.rs`): `state_is_idle` (Idle, Ready, Done), `Expiry` (ten minutes on a passed-in clock, used by `CalibrateRun`), `Life` (a proposal armed by a measurement, ended by a state other than Idle, a lost link, a changed old value or ten minutes; used by Power and Probe).
3. **The session's one result shape** is `machine_pane/correction_view.rs` (`Row`, `Outcome`, kinds `empty|within|proposal|differ|lost`); Calibrate, Power (`power_scale.rs`) and Probe (`probe_proposal.rs`) build their rows through it. `probe.rs` (597 lines) is split into `probe.rs`, `probe_view.rs`, `probe_proposal.rs`, behaviour unchanged.
4. **Probe**: a second run is the second measurement. A large offset (above 2 mm) is applied only after a second run of the same cycle agrees within the repeatability; a second run that differs by more is **Position lost** (no value, Home offered, no cause guessed): the repo half of S14-C8. A cycle starts only from Idle (`state` in the request). One Apply per axis; applied rows leave, Check again shows.
5. **Power**: the reading at full power arms the proposal (a stored curve proposes nothing on opening); a second reading above 5 %; `Use` re-opens the full-power step once (`PowerRun::reopen_last`), its press reads Check again.
6. **Log**: `WriteReason::CalibrationMeasured { measured_um }` (additive, wire `{"calibration_measured":{"measured_um":98600}}`) puts kind and measured length into the one `admin.log` line ("800.000 -> 811.359 (calibration, measured 98.600 mm)"); `Calibration` stays for old clients. Power writes no controller value; the offset goes through `SetPoint` (slice 4c's own log, no measured value there: Not covered).

7. **Numbers are checked once, at the boundary** (rework after the tester): a measurement, old value, accuracy or clock that is not a finite, sane number is a refusal with words (`MeasureError::BadAccuracy`, `NotFinite`, `BadOld`, `NotPositive`), never a proposal, never "agree", never "within tolerance"; accuracy 0, negative, NaN or inf is refused (the typed-length default 0.05 mm applies only when none is given). "Smaller than the accuracy" is decided with an explicit 1e-9 noise margin at the one comparison (`smaller_than`), so exactly the accuracy is not smaller. `drift` and `second_entry` never answer Agree for a non-finite input; `Life::alive` discards on an unreadable old value; `clock(inf)` is the largest duration, `clock_is_sane` rejects NaN, negative and inf, and a probe request with such a clock counts as ten minutes passed; a probe request without `now_ms` is refused. Typed commas are thousands marks only in groups of three ("1,234.5"; "1,5,5" and "98,6" are refused).
8. **A correction is applied only when the write is confirmed.** Apply hands out one `SetPoint` and the row waits (`pending`, shown busy, no second press); the frontend passes the connector's answer to `machine_probe_written`: `written` (or `unchanged`) spends the axis, a refusal, a lock, a stale base or a lost answer keeps the row with its cause (the probe section's failure line) and it can be pressed again. Calibrate already waits for `Written`; it now spends the proposal only for a confirmed write or a stale one (`Changed`: measure again) and keeps it after a refusal, a lock or a lost answer. Power writes the profile in one step (`set_machine_value`), spent only when that succeeds.
9. **A missing or null machine state is not Idle** in every entry of the loop (probe proposal, `machine_probe_start`, power, calibrate). `state_is_idle` accepts Idle, Ready and Done: S14-C5 ("a state other than Idle") is read as "no job running, no Start in progress, no motion", the same set in which the connector accepts settings writes (ADR fv64); one rule for the proposal, the write and the cycle start, tested in `loop_s14_tests.rs`.
10. **Second runs and entries.** A disagreeing second measurement (or probe run) discards the proposal and the next one is a first again with its own agreeing second, for steps, power and offsets. A typed second entry may equal the first (Proposal: it is the maker's statement); a probe replay or an unfinished cycle never counts as a second run.

### Tasks

- [x] 1. core: `correct` tolerance and second-entry rules for power and offset, `second_entry` for all kinds, `drift`, `guard.rs` (S14-C1 to C5, C8).
- [x] 2. connector-core, -io, -ctl: `WriteReason::CalibrationMeasured`, log words, `settings calibrate` sends it, editor-wasm Calibrate sends it (S14-C4).
- [x] 3. editor-wasm: `correction_view.rs`, Power (`power_scale.rs`, again, Check again), Probe (split, `probe_proposal.rs`, second run, lost, state guard, Check again) (S14-C1 to C6, C8).
- [x] 4. frontend: Probe section on `CorrectionStep` (Apply, Home on a lost position), Power again and Check again, Check again label, request carries the state (S14-C1, C3, C6, C8).
- [x] 5. tests `s14_cNN_...` (S14-C11).
- [ ] 6. **Not built / not covered:** S14-C7 and the live half of S14-C8 (simulator #59: not covered: simulator not integrated); S14-C10 (camera: blocked on 0120); no new `curvyoctl` verb (S14-C9, `calibrate --again` is slice 11's); `curvyoctl` and the session have no loop for Power or Probe (the host's own press, S14-C9's member rule is the existing `OwnerRequired`); the probe's Apply goes through `SetPoint`, whose log line has no measured value; the second run of a cycle is not forced to be the same head position.

### Validation (slice 14)

`curvyo-library-core/tests/loop_3q0n_s14.rs` (function, guards, call-site and source scans), `curvyo-connector-io/tests/loop_3q0n_s14.rs` (log line), `curvyo-editor-wasm/src/session/machine_pane/loop_s14_tests.rs` (power and probe at the session), `frontend/tests/loop_3q0n_s14.test.ts`. No test sleeps on wall time.
