# Plan for crx6: Connector in three ways, slice 1 (set up a connector from the app)

Implementer, 2026-12-21. Branch `story/connector-from-app`. Criteria are the numbers of
`specification.md` (1 to 10); C1 to C7 are the notes of `adrs.md`. Frage fy9f is open with default B
(the local form stays as built, the Copy form stays) and Frage jf5e with default B (a fresh connector
is reached by typed address plus Test). Slices 2 (`fixed`) and 3 are not built; `connector.toml` gains
no key and `CONFIG_FORMAT` stays 9.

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
