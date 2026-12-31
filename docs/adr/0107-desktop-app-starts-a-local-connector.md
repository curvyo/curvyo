# ADR 0107: The desktop app starts a local connector from `connector.toml`

**Status:** Proposed 2026-12-01 (architect); number to be reserved on `main`. Direction decided by the customer on 2026-12-01:
Frage 486 CONNECTOR-WHERE A (the desktop app starts the connector as a background program on the
same computer), Frage 487 CONNECTOR-LIFE A (it keeps running when the app closes; Stop in the tab),
Frage 488 CONNECTOR-SETTINGS B (serial port, baud, listen port, Require Home, log level, homing
timeout, status), and "the settings always go into `connector.toml`; the app writes it and starts
the connector, no run flags". Not `needs-customer` beyond those answers: nothing leaves the
machine, and the owner bootstrap of decision 5 grants nothing that local file access does not
already grant (ADR 0071 decision 8, `--reset`). Choices marked (Proposal) are the architect's.
Amends [ADR 0071](0071-connector-api-ctl-and-maintenance-mode.md) decisions 4 (one message, one
error code) and 5 (three configuration keys), and [ADR 0035](0035-machine-connector-protocol.md)
§6 (protocol 0, additive). Spec `0169`.

## Context

The connector (`curvyo-connector-server`) is a separate program next to the machine. Today a maker
starts it in a terminal with run flags (foreground mode, a debt of ADR 0071 decision 1) or installs
the systemd unit and sets it up with `curvyoctl` (maintenance mode). The customer wants the desktop
app to start it on the same computer and set its options in the Machine tab. Run flags are refused
once `connector.toml` exists (`0128` A28), so the app writes the file and starts the connector in
configured mode. What must not be cheap to get wrong: the file's keys (written by the app, read by
every later connector and by `curvyoctl`), the wire message that ends a connector (a stop must
never end a job silently), and the reach of a spawn command in a webview app.

### Options considered

- **Finding the binary.** A: a sidecar bundled per platform, found next to the app's own
  executable (chosen). B: a lookup on `PATH`, rejected: protocol 0 is not frozen (ADR 0071
  decision 4), so app and connector must come from the same release, and a stale `cargo install`
  would answer. C: the app binary re-invoked with a connector mode, rejected: it would link the
  webview stack into a headless program and the serial and TLS server into the GUI. D: a path the
  maker types, rejected as a speculative option (`CLAUDE.md` §5).
- **Spawning.** A: `std::process::Command` inside an app command (chosen). B:
  `tauri-plugin-shell` with a sidecar scope, rejected: a new plugin and capability whose spawn API
  the webview can call; the narrowest scope is no scope. C: a systemd user unit, launchd agent or
  Windows service, rejected: that installs the connector, which spec `0169` puts out of scope.
- **Who is owner of a file-configured connector.** A: the app writes its own owner entry while it
  holds the state directory's lock (chosen). B: start unconfigured and send `ApplyConfig` over
  loopback (the spec's first Proposal), rejected: it opens the maintenance window for that start
  and makes the first start a second code path. C: a pairing code, rejected: `IssueCode` needs an
  owner, and `--pair` is a run flag.
- **Is it running, and is it ours.** A: the state directory's lock plus `Hello` on the configured
  port, pinned to the key in that directory (chosen). B: a pid file, rejected: stale after a crash,
  pids are reused, and it says nothing about the port. C: a port probe alone, rejected: it cannot
  tell our connector from another program or another connector.
- **Stopping.** A: a new owner message `Shutdown` that takes the SIGTERM path (chosen). B: a
  signal, rejected: Windows has no SIGTERM and no detached console to send Ctrl+Break to, and the
  app no longer has a pid after a restart. C: `Reset`, rejected: it wipes the state directory.

## Decision

1. **Binary.** Shipped as a Tauri `bundle.externalBin` sidecar
   (`curvyo-connector-server-<target triple>`), added only by a release overlay config that the
   bundling command passes (`tauri build --config`), so `tauri_build::build()` in every gate run
   never needs the file (Proposal; verified by a spike in the slice). At run time the app looks for
   `curvyo-connector-server` plus `std::env::consts::EXE_SUFFIX` in the folder of
   `std::env::current_exe()` only: that is `/usr/bin` for the deb and rpm, `Contents/MacOS` on
   macOS, the install folder on Windows, and `target/<profile>` in development. Missing: "the
   connector program was not found" with that folder. AppImage: the app copies the sidecar to
   `<app data>/connector-bin/<version>/` before the start, because the AppImage mount goes away when
   the app quits (Proposal; checked in the slice).
2. **Spawn and detach.** The argument list is exactly `--state-dir <dir>`; no run flag, no
   `--listen` (the file's `listen` rules, ADR 0071 decision 9). Stdin is null; stdout and stderr go
   to `<state dir>/output.log`, truncated at each start by the app. Unix:
   `CommandExt::process_group(0)`, so a terminal's SIGINT or SIGHUP to the app's group does not
   reach it; no `setsid` (it needs `unsafe` `pre_exec`, `CLAUDE.md` §5). Windows:
   `creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)`, plus `CREATE_BREAKAWAY_FROM_JOB`
   with a retry without it when the app's own job object refuses (Proposal). The app keeps the
   `Child` for the rest of its session to read an early exit code, never kills it, and does not
   restart it by itself. macOS: a child of the app is reparented to launchd when the app quits.
3. **State directory.** One local connector per computer (spec `0169` boundary): the connector's
   own default, `dirs::data_dir()/curvyo-connector`, passed explicitly, so a connector started by
   hand without `--state-dir` is the same instance. A second local connector is a later story.
4. **`connector.toml` keys.** Today (ADR 0071 decision 5): `format = 1`, `name`, `owner`, `listen`,
   `[controller] kind = "grbl-serial"` with `port`, `baud`, or `kind = "fake"` with
   `lines_per_second`, `alarm_at_line`. New, additive, each with a default, left out when it has its
   default, so every existing file and golden stays byte-identical:
   - `require_home` (top level, bool, default false): decision 7.
   - `log_level` (top level, `"error" | "warn" | "info" | "debug"`, default `info`): decision 8.
   - `[controller] homing_timeout_s` (`grbl-serial` only, 10 to 3600, default 120): today's
     `--homing-timeout`, now reachable in configured mode.

   `format` stays 1. Because `ConnectorConfig` has `deny_unknown_fields`, an older connector
   refuses a file that carries a new key with `InvalidConfig` naming it: visible, never guessed.
   The app ships its own connector (decision 1), so this only meets a downgrade or a
   `curvyoctl apply-config` to an older remote connector. The app writes the file with
   `config_file::store` (temporary file, sync, rename, directory sync) while it holds
   `<state dir>/lock`. It changes only the keys it owns (`listen`, `controller`, the three new keys)
   and keeps `name` and `owner`. A fresh file gets `name` = the profile name. Comments in a
   hand-written file are not kept. A running connector reads the file only at its start: a change
   applies at the next start (restart only, no live `ApplyConfig`).
5. **Owner bootstrap without a window, fresh directory only.** On Start with the connector not
   running and a state directory that holds neither `connector.toml` nor `clients.json`, the app
   takes the lock, then runs `identity::load_or_create` (SPKI), `config_file::store`,
   `Token::generate` and `Clients::add(<client name>, Owner, sha256)`. It appends `admin.log`
   `configured` (by the client name, address `local file`), stores the `PairingRecord` in the
   credential store as `connector/<profile id>` (ADR 0007), releases the lock and spawns. Such a
   connector never enters maintenance mode, so it never has an unauthenticated window. A directory
   that already has a configuration or paired clients (set up by `curvyoctl` or an earlier app) is
   never given a new owner by the app: Start edits the app's keys in the file and spawns, and a
   Stop from an app that is not owner there answers `OwnerRequired` (state `OwnerNeeded`, decision
   12). This keeps Frage 246 A's owners exactly. It also never replaces a same-named entry of
   `clients.json`; app and `curvyoctl` both name themselves after the host. A phone or a second
   computer pairs with an owner's code as today (`0128`). A connector without a file that the app
   did not start keeps maintenance mode exactly as ADR 0071 decision 2.
6. **Status and identity.** `try_lock` on `<state dir>/lock` (released at once) tells whether a
   connector holds this directory. Then `Hello` on `127.0.0.1:<listen port>` with the SPKI read from
   `identity.pem` pinned. Same key: ours. A different key or a non-connector on the port: "another
   program uses port <n>", with today's Pair for a foreign connector. A version comparison is not
   made: every crate is 0.1.0, and a protocol mismatch is already refused by `Hello`. A connector
   whose serial port does not open keeps running and retries (`0127` G3). It is `Running`, with the
   watcher's controller state and the last output line, not "not started". The decision from (lock, probe,
   child exit, last output line) to one closed state is a pure function in `curvyo-connector-core`.
7. **`require_home`.** When true, the job machine refuses a job's `Start` (including an owner's
   confirmation of a member's job) and `RestartFromLine` with the new
   `ErrorCode::HomeRequired` while `Status.homed` is false. `homed` means homed since the controller
   was identified (`0118`). Home, Jog, Frame and Go to point stay allowed, because they position
   the machine. Nothing is written to the controller on a refusal. The rule lives in core's start
   rule; the fake controller homes, so it is tested without hardware.
8. **`log_level`.** It filters only the stdout journal (`output.log` when the app starts it). `info`
   is today's output byte for byte. `warn` and `error` drop lines below them. `debug` adds each
   connection opened and closed (peer address, client name) and each line exchanged with the
   controller outside job streaming (Proposal). No level ever prints a token, pairing code or key
   material; `jobs.log` and `admin.log` do not change with it; no environment variable is read.
9. **Stop.** New owner-only message `Shutdown { stop_running: bool }`, protocol 0, additive. While
   `stop_for_exit` would stop something (one source of truth: the same function decides) and
   `stop_running` is false, the answer is `WrongState`: a stale tab never ends a job it did not
   show. Otherwise the answer is
   `ShuttingDown`, then the connector takes the SIGTERM path of `main.rs` (`stop_for_exit`: feed
   hold, reset, M5, M9; then close, exit 0) and `admin.log` records `shutdown` with the client.
   Listed jobs stay in `jobs/` (`0132`). The tab reads `Status` first and asks the maker before it
   sends `stop_running: true`. Closing the app never sends `Shutdown` or `Stop` (Frage 487 A).
   Maintenance mode answers `Maintenance`; a member gets `OwnerRequired`.
10. **Serial ports.** `curvyo-connector-io::ports::list_ports` gets one branch per OS. Linux is
    unchanged (`/dev/serial/by-id/*`, `ttyUSB*`, `ttyACM*`). macOS scans `/dev/cu.*` without
    `cu.Bluetooth-Incoming-Port`. Windows uses `serialport::available_ports()` (MPL-2.0, locked,
    in `deny.toml`), behind `-io`'s `serial` feature, which `curvyo-app` enables for
    `cfg(windows)` only. The app calls it in-process. The connector's `ListPorts` uses the same
    function. No new dependency.
11. **Crates.** No new crate. `curvyo-connector-core`: the three keys and their validation, the
    `Shutdown`/`ShuttingDown` messages, `HomeRequired`, the access row, the start rule, and a
    module `launch`: form settings to and from `ConnectorConfig` (keeping foreign keys), the
    argument list, the local state decision. It is pure and builds for wasm32, so the browser form
    validates with it through `curvyo-editor-wasm`. `curvyo-connector-io`: `local_setup` (decision
    5 under the lock), `ports` per OS, log levels on the notices, the `Shutdown` exit reason.
    `curvyo-connector-server`: the keys wired into `start_service`, `ExitReason::Shutdown` on the
    signal path. `curvyo-app`: `connector_local.rs` (lookup, spawn, probe, the commands of
    decision 12). The frontend: the block and its texts.
12. **Commands** (additive, `#[tauri::command(async)]`, no path or argument from the webview):
    `connector_local_ports() -> Vec<String>`; `connector_local_settings() -> Option<LocalSettings>`
    (read back from the file); `connector_local_status() -> LocalStatus`;
    `connector_local_start(profile_id, settings: LocalSettings) -> LocalStatus` (validate, write,
    provision, spawn, wait up to 10 s for the pinned `Hello`);
    `connector_local_stop(profile_id, stop_running: bool) -> LocalStatus`. `LocalSettings { port:
    Option<String> (None = fake), baud, listen_port, reachable: bool, require_home, log_level,
    homing_timeout_s }`. `LocalStatus` is a tagged enum: `NotSetUp`, `NotRunning`, `Starting`,
    `Running { port, last_line }`, `OwnerNeeded { port }`, `OtherOnPort { port }`,
    `NotStarted { cause }` (binary missing, port in use, invalid file `{ field, reason }`, the
    connector's own last line), `StoppedUnexpectedly { last_line }`.
13. **Tauri permissions.** `capabilities/default.json` does not change. No shell or process plugin
    is added. The webview can only call the commands of decision 12, and they start one fixed
    binary with one fixed argument list.
14. **Reach and privacy.** `listen` defaults to `127.0.0.1:<port>` (default 7447). The tab's
    "Reachable from other computers" (spec `0169` criterion 17, Proposal) writes `0.0.0.0:<port>`:
    the LAN route ADR 0035 §8 already has, chosen by a click. Pinned TLS, tokens, roles and pairing
    are unchanged. The token lives only in the credential store and `clients.json` (as a hash).
    Nothing new leaves the machine: no download, no update check, no telemetry (R-SYS-007).
15. **Browser build.** It starts nothing. It shows `curvyo-connector-server` and the
    `connector.toml` text filled from the form, to copy. The text is a TypeScript template whose
    test compares it with the Rust golden files in
    `curvyo-connector-io/tests/fixtures/config/` (one source of truth), and the form validates
    with core through wasm.

## Consequences

- A maker gets from "plugged in" to "running and paired as owner" without a terminal, a code or a
  setup window. Anyone who can write the app's data folder can make themselves owner of the local
  connector, which is already true through `--reset`.
- New on the wire: `Shutdown`, `ShuttingDown`, `HomeRequired`, with golden files. New in the file:
  three keys, golden files present, absent and invalid. An older connector refuses a file with a
  new key.
- No release workflow bundles the desktop app today. Shipping the sidecar per platform (deb,
  AppImage, dmg with the sidecar signed and notarised with the app, msi) is new release work and
  not part of the gate.
- `output.log` grows during a long `debug` run. It is truncated only at the next start from the
  app; a size cap is not built.
- Not decided here: a CNC profile on the local connector (no `spindle` key; spec `0169` out of
  scope), several local connectors, autostart at login, starting a connector on another computer
  (Frage 486 B), removing foreground mode (ADR 0071 debt).

> **Amendment 2026-12-22 (release bundling, crx6 slice 3).** `.github/workflows/release.yml` builds deb, rpm, NSIS and dmg
> installers with the connector program inside (decision 1: next to the app's executable); nothing is signed or notarised and
> nothing is published (workflow artifacts only). AppImage is not built: decision 1's copy to
> `<app data>/connector-bin/<version>/` is still open. The dev start (`cargo tauri dev`) builds the connector into
> `target/<profile>` next to the dev app (`frontend/scripts/tauri-dev.mjs`).

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): the Start form writes format 12 with one machine, and edits only the machines it shows. While the local connector
runs, Add, Rename and Remove go over its protocol; while it is stopped, the same edit function changes `connector.toml`
under the state lock. Decision 7's Require Home belongs to a machine. The pairing record of this computer is unchanged.

## Note 2026-12-31: a running local connector is changed at once (Frage fy9f A)

Decided for spec `0177` (criteria 58 to 60, build note MM17 in its `adrs.md`):

- **Decision 4** said "restart only, no live `ApplyConfig`". The form of a running connector gets Apply: the app sends
  `EditConfig` as its owner, and only a machine whose controller changed reconnects. The app writes `connector.toml` only
  while it can take the state lock, that is, while the connector is stopped. Draft and Start stay for that case.
- **Still at the next start:** `listen` (Listen port, Reachable) and `advertise`. They are written at once.
- **Decision 6** said `Hello` on the configured port. The connector writes `running.json` with the address it listens on,
  valid while the lock is held. Status, Stop and Apply use that port, else the one of `connector.toml`.
- **Decision 5** stands: an app that is not owner of the running connector gets a read-only form.
