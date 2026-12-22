# Plan for Connector launch

Two parts on one branch (`story/connector-launch`), one PR when the customer can try it end to end
(`CLAUDE.md` §4). Part 1 is the connector side and is invisible work (commits only); part 2 is the
app and the frontend. Criteria numbers are those of `specification.md`; `L` numbers are `adrs.md`.

## Affected crates/modules

- Part 1 (done): `curvyo-connector-core` (`config`, `message`, `codec`, `access`, `machine`),
  `curvyo-connector-io` (`hub`, `hub/notices`, `hub/exit`, `session`, `local_setup`, `ports`,
  `admin_log`, `server`), `curvyo-connector-server` (`main`), tests and goldens of all three.
  `curvyo-connector-ctl` needs no change: `get-config` and `apply-config` carry the new keys
  through the shared config type.
- Part 2 (open): `curvyo-app` (`connector_local.rs`, commands of L12), the connector core `launch`
  module (settings to and from `ConnectorConfig`, argument list, state decision), `curvyo-editor-wasm`
  (browser validation), `frontend` (Machines tab block, browser copy form, close check).

## Tasks

### Part 1: the connector (done)

- [x] 1. `connector.toml` keys `require_home`, `log_level`, `controller.homing_timeout_s` with
  validation (10 to 3600, 0 refused naming the key), left out at their defaults, `format` 1, an
  older connector refuses them by name; goldens present, absent, invalid (fulfils AC 14, 22, 23, 24)
- [x] 2. `Shutdown { stop_running }`, `ShuttingDown`, owner-only in the access table; `WrongState`
  while the shared `would_stop` predicate says something would stop and `stop_running` is false;
  otherwise `ShuttingDown`, the SIGTERM path, exit 0, lock released, `admin.log` `shutdown`;
  goldens for both messages (fulfils AC 3, 22; L9)
- [x] 3. `ErrorCode::HomeRequired` and the start rule: `Start` (member request, owner start, owner
  confirmation) and `RestartFromLine` refused while not homed since connect; Home, Jog, Frame and
  Go to point untouched; the key is live through `ApplyConfig` too; goldens (fulfils AC 19, 22; L7)
- [x] 4. Log level on the stdout journal: `info` unchanged, `warn` and `error` drop lines below,
  `debug` adds connections and the controller exchange outside streaming; never a token or code
  (fulfils AC 24, 25; L8)
- [x] 5. `homing_timeout_s` reaches the GRBL timing in configured mode (fulfils AC 23)
- [x] 6. `local_setup`: lock probe, `update_config` (read, edit, validate, store under the lock;
  an invalid file is never overwritten), `provision_owner` (fresh directory only: key, owner entry,
  file, `admin.log` `configured` from `local file`) (fulfils AC 6, 13, 14, 16; L4, L5, L6)
- [x] 7. `ports::list_ports` per OS: Linux unchanged, macOS `cu.*` without the Bluetooth port,
  Windows `serialport::available_ports()` (fulfils AC 5; L10)
- [x] 8. Program test on an app-written file with exactly `--state-dir`: owner, no maintenance
  window, `Shutdown`, `require_home`, log level (fulfils AC 3, 15, 16, 19, 24; L16)

### Part 2: the app and the frontend (built, in review)

- [x] 9. Core `launch` module (`curvyo-connector-core/src/launch.rs`): `LocalSettings` to and from
  `ConnectorConfig` keeping `name`, `owner` and a fake controller's pace, `sidecar_args`
  (`--state-dir` only), `decide` and `decide_start`, `LocalStatus` and `Failure` with every
  user-facing status text; goldens per settings combination in
  `curvyo-connector-io/tests/fixtures/config/launch_0169/` (fulfils AC 6, 7, 13, 22)
- [x] 10. `curvyo-app` `connector_local.rs` and `connector_local_run.rs`: program lookup in the app's
  folder only, spawn with `process_group(0)` or the Windows flags, `output.log` emptied at each
  start, the pinned `Hello` probe, owner provisioning of a fresh directory, the five commands
  (`connector_local_ports`, `_settings`, `_status`, `_start`, `_stop`), `HomeRequired` answers, and
  the `set_job_running` flag that holds the window close (fulfils AC 1, 2, 9 to 12, 16, 17, 20, 21)
- [x] 11. Frontend: `lib/connectorLaunch.ts` (rules, button table, browser text),
  `useLocalConnector`, `ConnectorProgram` (start and copy forms), `ConnectorProgramRows`, the job
  check of the window close (`useLocalJob`, `useJobCheck`, File tab), `Home the machine first`
  (fulfils AC 3 to 5, 7, 8, 18, 19, 23 to 28)
- [x] 12. Release packaging (crx6 criterion 19, 2026-12-22; built, see the end of this item):
  `curvyo-app/tauri.release.conf.json` names the sidecar (`bundle.externalBin`
  `binaries/curvyo-connector-server`) and is passed only by the bundling command
  (`tauri build --config tauri.release.conf.json`), so `cargo build`, `cargo nextest` and dev runs
  never need the file. The release workflow still has to, per target triple:
  1. `cargo build --release -p curvyo-connector-server --target <triple>`;
  2. copy the binary to `curvyo-app/binaries/curvyo-connector-server-<triple>` (`.exe` on
     Windows; the folder is git-ignored);
  3. run `tauri build --config tauri.release.conf.json --target <triple>`; Tauri copies it next to
     the app binary as `curvyo-connector-server` (`/usr/bin` for deb and rpm, `Contents/MacOS`,
     the install folder), which is the only place the app looks;
  4. macOS: sign and notarise the sidecar with the app; Windows: sign it with the installer;
  5. AppImage (ADR 0107 decision 1, Proposal): the mount goes away when the app quits, so the app
     must copy the program to `<app data>/connector-bin/<version>/` before the start and run it
     from there; this copy is not built yet (`find_program` takes the app's folder only), so an
     AppImage start reads "connector program not found" until it is.
  Built: `curvyo-app/tauri.release.conf.json`, `scripts/build-app.sh` (steps 1 to 3, host or
  `--target`), `.github/workflows/release.yml` (Linux x86_64 deb and rpm, Windows x86_64 NSIS, macOS
  arm64 app and dmg; workflow artifacts only; no signing, so step 4 is not built; no GitHub Release).
  Verified on Linux x86_64 (Arch): `scripts/build-app.sh -- --bundles deb` gives a deb whose
  `usr/bin` holds `curvyo-app` and `curvyo-connector-server` (the release binary). Not verified: rpm,
  Windows, macOS, the workflow itself (never run on GitHub), AppImage (not built, step 5 open).
  The dev run (`beforeDevCommand` = `frontend/scripts/tauri-dev.mjs`) builds the connector into
  `target/debug` beside the dev app; run with `xvfb-run cargo tauri dev` here.

## Decisions in the build (Proposals, vetoable)

- `connector_local_status(profile_id)` and `connector_local_start(profile_id, profile_name,
  settings)` take the profile (the owner record and the fresh file's `name` are the profile's),
  which ADR 0107 decision 12 does not list.
- The status reads the listen port from `connector.toml`, never from the form, so a changed port
  that is not applied yet cannot hide a running connector.
- The browser build's `connector.toml` text is a TypeScript template (as ADR 0107 decision 15 says)
  checked against the same goldens; its ranges are a TypeScript mirror of the core's, checked by
  the shared `bad_*` fixtures, not a call into core through wasm.
- Pending form values are kept as a draft in the page's local storage and used only while a
  connector runs; with no connector running the file's values win (criterion 13).
- The close check needs the page to follow the connector: only a followed profile (Machine controls
  or the Connector group open) reports a job (UX notes section 10: no readable status, no ask).

## Validation

Part 1 is checked with the fake controller and temporary directories only, no wall-clock sleeps:
core tests (`require_home_0169`, `golden_0169`, the access table row), io tests (`shutdown_0169`,
`local_setup_0169`, `ports`, `config_file`, `notices`) and the program test (`shutdown_0169` in
`curvyo-connector-server`). The goldens are in `curvyo-connector-core/tests/fixtures/` (messages,
errors, config) and `curvyo-connector-io/tests/fixtures/config/` (`connector_grbl_0169.toml`).
Part 2: core unit tests (`launch`), the golden test `launch_0169` in `curvyo-connector-io`, in-crate
tests of the app (`connector_local_tests.rs`: an in-process connector that follows the program's
exit path, a stub program for the spawn, no wall-clock waits) and the frontend node test
`acceptance_0169_launch.test.ts`. The desktop spawn of the real `curvyo-connector-server` was run
once by hand (fake controller, free port): Start, a new app session finding it, Stop, lock
released. It is not a permanent test, because the gate does not build that binary for the app's
test run. The window-close hold is unit-tested in `state.rs`; the page's check is not driven in a
browser here.

Not covered without hardware: the Windows branch of `list_ports` (built by the nightly Windows
leg) and the controller exchange lines of `debug` on a real GRBL (unit-tested on bytes).
