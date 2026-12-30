# Plan for crx6: Connector in three ways (slices 1 to 4)

Implementer, 2026-12-21 (slice 1), extended 2026-12-22 (slices 2 to 4). Branch `story/connector-from-app`, then
`story/connector-announces-setup` for slice 4. Criteria are the numbers of `specification.md`; C1 to C21 are the notes of
`adrs.md`. Frage fy9f is open with default B (the local form stays as built, the Copy form stays). Frage jf5e is
answered **A** (2026-12-22): a connector that is not set up announces itself (slice 4 below). `connector.toml` gains no
key and `CONFIG_FORMAT` stays 9. The first sections below are slice 1.

## Affected crates/modules
- `curvyo-connector-core`: `launch.rs` (`LocalSettings` gains `name` and `spindle`; `apply` split into
  `apply_machine` and `apply`; non-GRBL kinds are kept), new `setup_form.rs` (C5).
- `curvyo-connector-io`: `hub/setup.rs` (`job_in_hand` also refuses jog, frame, focus, pulse),
  `server.rs` and `session.rs` (a port directory seam in `ServerTiming`), goldens in
  `tests/fixtures/config/launch_0169/` (Mill).
- `curvyo-app`: new `connector_setup.rs` (C1, C2: read, apply, first setup), `connector_link.rs` and
  `connector.rs` (`TestAnswer::Maintenance` carries the fingerprint, the ports and the window).
- `frontend`: `lib/connectorLaunch.ts` (Machine kind in the form and in the copy text),
  `lib/connectorSetup.ts` (new: pure rows, texts and causes of the remote form), `ConnectorProgram.tsx`,
  `ConnectorProgramRows.tsx`, new `ConnectorSetup.tsx` and `hooks/useConnectorSetup.ts`,
  `ConnectorGroup.tsx` (the form after the trust block).
- Docs: `docs/design-system.md` rows listed in `ux-notes.md` section 11.

## Tasks
Core (Rust, tests first)
- [x] 1. `LocalSettings.name` and `.spindle` (serde default), `from_config` reads both; the kept-spindle
  line goes (C3; criteria 3, 4).
- [x] 2. `apply_machine` (name, controller, homing timeout, require home, log level) and `apply`
  (plus listen, advertise); a non-GRBL controller is kept when the settings name no port and no
  network machine, so HPGL, Smoothie, Duet and LinuxCNC are never turned into `fake` (C3; criteria 3,
  7). Test per kind and per carrier; the untouched round trip is byte-identical (criterion 3).
- [x] 3. `setup_form.rs`: `setup_access(viewer, controller, fixed)` with a table test (criterion 10).
- [x] 4. Goldens `spindle` on `grbl-serial` and `grbl-tcp`, both carriers (criterion 4).
- [x] 5. Hub: `job_in_hand` extended to the moving states, with a test (criterion 8).
- [x] 6. Port directory seam in `ServerTiming` (criterion 2 test).

App (Rust)
- [x] 7. `connector_setup.rs`: `read` (member: no `GetConfig`; owner: `GetConfig` and `ListPorts`),
  `apply` (`GetConfig`, one `ApplyConfig`, `GetConfig`; refusal names the field; the draft stays), a
  recording connector test for exactly one `ApplyConfig` (criteria 1, 2, 3, 5, 7, 8).
- [x] 8. First setup: `Test` of an unpaired profile in maintenance returns the fingerprint, the ports
  and the window; `connector_setup_first` opens the credential store first, pins the captured key,
  sends one `ApplyConfig`, stores the record (criterion 6).

Frontend
- [x] 9. Machine kind in `Form`, `HostSettings`, `hostOf`, `formOf`, the toml text and its goldens
  parity test; the Machine kind row in the local form (criterion 4, 9).
- [x] 10. The remote form: Name, Machine kind, Controller with the connector's ports, Baud, Require Home,
  Advanced, Apply slot, member text rows, other-kind text rows, maintenance form with the Key row
  (criteria 1, 2, 3, 5, 6, 7, 8, 9).
- [x] 11. Docs: design-system rows (`docs/design-system.md`); spec Status line is the lead's.

## Validation
- `cargo nextest run --workspace -E 'package(curvyo-connector-core)'`, `package(curvyo-connector-io)`,
  `package(curvyo-app)` (the touched crates); `cargo clippy` for them.
- `cd frontend && npm run build:wasm && npx tsc -b --noEmit && npm test && npx oxlint`.
- Not seen in a running app: the lead's browser check (ux-notes section 12).

## Notes of the build
- `apply_machine` also writes Require Home and the log level (rows of the form on another computer); ADR C3
  listed name, controller and homing timeout only.
- `setup_access(viewer, controller)` has no `fixed` parameter (slice 2) and a `Foreground` viewer
  (the connector has no file: no form); `Option` controller for maintenance mode.
- A controller of another family is kept whatever the settings name (stronger than C3's "when no port").
- `ServerTiming` gains `ports_dir` (the test seam of criterion 2) and loses `Copy`.
- `change_config` returns early when the new config equals the held one (a hand-edited file keeps its comments).
- `LocalSettings.name` stays `None` from `from_config`; the view carries the connector's name.
- The TS ids of the machine kind are `beam` and `mill`, the words are the two constants `KIND_NAMES`: a guard test
  (`workbenchRegistry.test.ts`) forbids the quoted word for the process in shell sources.

# Slice 2: A fixed machine (criteria 11 to 17; ADR notes C8 to C13)

Implementer, 2026-12-21, same branch and PR. `CONFIG_FORMAT` becomes 10, only a file with `fixed = true`
carries it (C8).

## Affected crates/modules
- `curvyo-connector-core`: `config.rs` (`fixed`, format 10), new `fixed_machine.rs` (C9), `setup_form.rs`
  (`setup_access` gains `fixed`, a `Frozen` state), goldens `tests/fixtures/config/`.
- `curvyo-connector-io`: `hub/setup.rs` (`apply_config`, both modes, C10; `changed_fields` names `fixed`).
- `curvyo-connector-ctl`: `curvyoctl fixed on|off` (C13).
- `curvyo-app`: `connector_setup.rs` (a `Fixed` view: frozen text rows and the lock line), `connector_local_run.rs`
  (`write_settings` keeps the mark and refuses an identity change, C12).
- `frontend`: the frozen rows and the lock line in the remote form and the local Start form; no rule in TS.
- Docs: `docs/guides/connector-service-linux.md`, `docs/design-system.md` row.

## Tasks
- [x] 12. `fixed` key, format 10 only for a fixed file, goldens with and without (criteria 16, 17).
- [x] 13. `identity_change(old, new)` pure, table test (criterion 17; the rule of 11, 15).
- [x] 14. `setup_access(viewer, controller, fixed)` with the frozen state (criterion 12).
- [x] 15. Hub: `fixed` change through `lock_change(Remove)`, identity refusal as `InvalidConfig`, in
  maintenance and configured mode, one `admin.log` line (criteria 11, 13, 15).
- [x] 16. Older connector refuses a fixed file as "written by a newer version" (criterion 16).
- [x] 17. `curvyoctl fixed on|off` (criterion 13, C13).
- [x] 18. App view: frozen rows and lock line from Rust; local writer keeps the mark and refuses an
  identity change naming the field (criteria 12, 14).
- [x] 19. Frontend: render the frozen view in both forms (criterion 12).
- [x] 20. Docs: connector guide section, design-system row.

## Notes of the build (slice 2)
- `setup_access(viewer, controller, fixed)` gains `SetupAccess::Frozen`; the app view gains `SetupView::Fixed`
  (frozen text rows and the lock line come from `frozen_rows` and `fixed_line` in core, TS only lays out).
  A fixed machine of another controller family still reads "Set with curvyoctl on this connector", with no lock line.
- `frozen_keys` (`fixed_machine.rs`) is one flat exhaustive match of about 85 lines, kept whole so a new controller
  kind cannot be forgotten.
- Tester files touched because the change forced it: `acceptance_3q0n_s10bc_tester.rs`, `acceptance_3q0n_s6_tester.rs`
  (a "newer format" file is now 11, not 10), `acceptance_crx6_slice1_tester.rs` (the extra `fixed` argument), the core
  `duet_3q0n_s10c.rs` and `smoothie_3q0n_s10b.rs` (the constant `CONFIG_FORMAT == 9` asserts removed), and the
  "format 10 is newer" golden `config_failures.txt` (now 11).
- The local Start refusal shows the dotted field ("Not started: controller.baud: fixed to this machine at the connector"),
  the 0169 precedent, not the form label.
- Criterion 16's "older connector" is proven on this build with a format 11 file, not with a real older binary.
- After a refused Apply the form reads the setup again; a fixed view takes the frozen rows from the connector, the
  draft of the other rows stays (`frozenFrom`).

# Slice 3 (criterion 18): the exit status of a crashed connector

Implementer, 2026-12-22, same branch and PR.

## Affected crates/modules
- `curvyo-connector-core`: new `exit_text.rs` (the words), `launch.rs` (`StoppedUnexpectedly { last_line, exit }`,
  `Observed.exit`, text).
- `curvyo-app`: `connector_local_run.rs` keeps the `ExitStatus` seen by `try_wait` (`exit_of`, signal on unix only).

## Tasks
- [x] 21. Core: `exit_text` and the status texts, table tests (criterion 18).
- [x] 22. App: keep the exit status; a panic exit (101) and a SIGKILL each give a reason, `Start` launches once and
  repeated status reads never launch again (criterion 18). Stub programs, no sleeps.
- [x] 23. Docs: ux-notes section 7 line, 0169 criterion 20 amendment.

## Notes of the build (slice 3)
- `exit` is skipped in the serialised status when unknown and sent otherwise, so the frontend status type gains the optional
  `exit?: string`; the frontend shows the text from the core and needs no other change.
- A connector stopped from outside with a clean exit reads "Stopped unexpectedly (exit code 0)"; the last output line is
  shown whole, with no cap.

# Slice 3 (criterion 19): the connector program in a release build and in a dev run

Implementer, 2026-12-22, same branch and PR. Design: ADR 0107 decision 1, `0169` plan item 12.

## Affected files
- `curvyo-app/tauri.conf.json` (`beforeDevCommand`), `curvyo-app/tauri.release.conf.json` (new overlay),
  `frontend/scripts/tauri-dev.mjs` and `tauriDevPlan.mjs` (new), `frontend/tests/tauriDevPlan.test.ts`.
- `scripts/build-app.sh`, `.github/workflows/release.yml`, README "Build and run", blueprint workflow list.
- No Rust, no dependency (the Tauri CLI is a tool).

## Tasks
- [x] 24. Dev start script and its decision test (criterion 19, dev run).
- [x] 25. Release overlay, `scripts/build-app.sh`, `release.yml` (criterion 19, release build).
- [x] 26. README, plan item 12 ticked with what was verified.

## Notes of the build (slice 3)
- `beforeDevCommand` is now `{ script, cwd: "../frontend" }`. tauri-cli 2.13.1 runs a plain string in the
  frontend directory it finds, which is the repo root when started from `curvyo-app/` (no `package.json`
  below it), so the old `npm --prefix ../frontend` read `/home/marc/frontend` and failed there (reproduced).
  `cwd` is resolved from the app directory, so the start no longer depends on where it is run.
- Left-over Vite reproduced: with the old command, SIGTERM and SIGKILL of `cargo-tauri` left Vite on
  `[::1]:1420` and the next `cargo tauri dev` stopped with "Port 1420 is already in use"; SIGINT left nothing.
  The new script ends Vite on SIGINT/SIGTERM/SIGHUP and when Tauri's pipe to its stdin closes (a SIGKILL).
- The timeout of the customer was **not reproduced**: with a warm wasm build the old start came up here.
  Vite listens on `::1` only on this machine; `server.host` is not changed (a dual-stack host would open the
  dev server to the network, and Tauri's wait uses `localhost`, which reaches `::1`) (Proposal).
- AppImage is not built and not claimed (`find_program` takes the app's folder only).


# Slice 4 (criteria 20 to 25): a connector that is not set up announces itself

Implementer, 2026-12-22, branch `story/connector-announces-setup`. Notes: `adrs.md` C16 to C21, `ux-notes.md` 13.

## Affected files
- `curvyo-connector-core/src/dns_sd.rs` (TXT key `setup=open`, `TxtRead`, `Discovered.setup_open`).
- `curvyo-connector-io`: new `src/announce.rs`, `server.rs` (the slot moves out), `supervisor.rs` (calls `sync`),
  `avahi/mod.rs` (`Announcement.setup_open`, `apply`), tests `avahi_0173.rs`, `acceptance_0173_tester.rs`,
  `service_setup_0128.rs`.
- `curvyo-app/src/cloud_discover.rs` (`setup_open` always false).
- `frontend`: `lib/connectorDiscover.ts`, new `lib/connectorPick.ts`, `ConnectorFind.tsx`, tests.
- Docs: `docs/security/cloud-cryptography-and-data.md` (Planned rows become Built).

## Tasks
- [x] 27. Core: `txt_records`/`txt_strings` take `setup_open`, `read_txt` returns `TxtRead`, goldens with and without the mark (criteria 20, 21).
- [x] 28. Core: `Discovered.setup_open`; `apply` sets it from the TXT and `!local` (criterion 23).
- [x] 29. Io: `announce.rs`, a record per mode, stop then start by the supervisor's wake-ups (criteria 20, 22).
- [x] 30. Io tests: invert the two 0173 c20 tests (no 4 s sleep), loopback and no-Avahi lines, first Apply, window close (criteria 20 to 22).
- [x] 31. Frontend: row text and precedence, `runsTestOnPick`, pick runs Test and focuses Name (criteria 23 to 25).
- [x] 32. Docs: security document rows Planned to Built.
- [x] 33. Review fix, frontend: the pick is a one-shot prop from the pane body to `ConnectorGroup` (`usePickedTest`); its mount
  effect presses Test through the model and focuses Test connection at once; the link store's answer decides the focus
  (Name once the form mounted, Code, else stay); no observer, timer or aria-label lookup; tests adapted (criterion 24).
- [x] 34. Review fix, frontend: `!entry.local` guards the mark and the pick's Test; an unavailable snapshot never runs Test (criteria 23, 24).
- [x] 35. Build 13.3 / X19: a maintenance answer with `closesInS <= 0` mounts the form read-only (inert in place), Apply greyed
  with `WINDOW_CLOSED`, the failure line shows it at once, the focus stays on Test connection (criterion 6, tests in `crx6_slice4_find`).
- [x] 36. Review fix, io: the announcer keeps following the hub's epoch after the window closed, so an Apply that waited for the hub's
  lock while the window closed still gets its configured record (C19); `announce` is crate-private; `advertise-unavailable` is
  deduped on the same reason only (criteria 16, 22).
- [x] 37. Review fix, io tests: `c22_the_windows_close_frees_the_setup_record` closes after the first Commit; no Avahi in maintenance,
  then Apply, is one line.

## Notes of the build (slice 4)
- A changed record is derived from one flag (`setup_pending`): the announcer acts only when the setup record ends; a
  rename or `advertise` change in configured mode still waits for the next start (C19).
- The `advertise-unavailable` line is written once per run (a shared flag), so a connector without Avahi does not write a
  second line when the configured record is tried after the first Apply.
- A loopback maintenance connector now writes its one `listening on this computer only` line; `service_setup_0128` a1
  expects `admin.log` beside the key and the lock.
- The pick's Test runs through the form's own Test connection button (DOM driven by a pure step function,
  `connectorPick.ts`), so the pick sends only what a press of Test sends.

## Known for the PR (slice 4)
- An Apply in the gap before `Announcer::begin` briefly registers `setup=open` on a configured connector until the next 50 ms tick
  ends the setup record.
- The one-shot phase flag plus the hub's epoch replaces C19's `(epoch, window open)` pair check.
- Real Avahi is not exercised by the tests (a private D-Bus bus with a fake Avahi).

## Fix: one pairing for the connector on this computer (2026-12-30)
- [x] 38. App: `connector_own.rs` picks the credential record; an older per-profile owner record is copied to
  `connector-this-computer` (also before a profile is deleted). Tests in `connector_local_tests.rs`.
- [x] 39. Frontend: no Forget pairing on that record; an empty address is filled while Curvyo's connector runs.

## Known for the PR (fix)
- If the profile that first started the connector was deleted before this fix, the owner token is gone: that
  connector stays "Started outside Curvyo" until its state folder is removed.
- A row whose local address names another port than the Listen port keeps its own record (a second connector).
