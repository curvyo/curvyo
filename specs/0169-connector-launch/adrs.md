# ADRs for connector launch

Status: Proposed 2026-12-01 (architect). Built on the customer's answers of 2026-12-01: Frage 486
A, 487 A, 488 B, and "the settings always go into `connector.toml`; the app writes it and starts
the connector, no run flags". Read against `curvyo-connector-server/src/{main,args}.rs`,
`curvyo-connector-core/src/config.rs`, `curvyo-connector-io/src/{config_file,clients,state_dir,ports}.rs`,
`curvyo-app/src/connector*.rs` and `curvyo-app/capabilities/default.json` at `be9bc0a9b`.
**(Proposal)** marks the architect's choices, vetoable at the demo.

- [ADR 0107](../../docs/adr/0107-desktop-app-starts-a-local-connector.md) (new, Proposed; **number to be reserved on
  `main`**): decides this feature. L1 to L15 below follow its decisions 1 to 15.
- [ADR 0071](../../docs/adr/0071-connector-api-ctl-and-maintenance-mode.md): configured and
  maintenance mode, owners and members, `connector.toml` and its lock, reused unchanged. Decision 4
  gains `Shutdown`, `ShuttingDown` and `HomeRequired`. Decision 5 gains three keys. Maintenance mode
  is unchanged for every connector the app did not configure.
- [ADR 0035](../../docs/adr/0035-machine-connector-protocol.md): pinned TLS, tokens and the
  framing are unchanged; §6 gains the messages above (protocol 0, additive).
- [ADR 0001](../../docs/adr/0001-ui-framework-and-canvas-rendering.md) and
  [ADR 0011](../../docs/adr/0011-workspace-and-crate-layout.md) §2: Rust owns I/O behind app
  commands, and the webview gets views only. Nothing changes. ADR 0070 (relay): untouched.

## Decisions

- **L1 Binary.** A Tauri `bundle.externalBin` sidecar, added by a release-only `--config` overlay
  so the gate never needs the file. At run time it is found only in the folder of `current_exe()`
  (`target/<profile>` in development). AppImage: the app copies it to `<app data>/connector-bin/<version>/`
  first (Proposal, checked in the slice).
  - Rejected `PATH`: protocol 0 is unfrozen, and a stale install would answer.
  - Rejected re-invoking the app binary: it links the webview into a headless program.
  - Rejected a typed path: a speculative option.
- **L2 Spawn.** `std::process::Command` with exactly `--state-dir <dir>`. Stdin is null; stdout and
  stderr go to `<state dir>/output.log`, truncated at each start. Unix `process_group(0)`; Windows
  `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP` (+ breakaway, retried without). The `Child` is
  kept for exit codes, never killed, never restarted by the app.
  - Rejected `tauri-plugin-shell`: a new capability with a webview spawn API.
  - Rejected `setsid`: it needs `unsafe`.
  - Rejected a service, launchd agent or user unit: that is installing, which is out of scope.
- **L3 State directory.** One local connector per computer, in the connector's default
  `dirs::data_dir()/curvyo-connector`, passed explicitly, so a hand start is the same instance.
  - Rejected one directory per profile: the spec excludes several local connectors.
- **L4 `connector.toml`.** The keys today are `format = 1`, `name`, `owner`, `listen`, and
  `[controller]` `kind` with `port`/`baud` or `lines_per_second`/`alarm_at_line`. The new keys
  are additive, defaulted, and left out at default:
  - `require_home` (bool, false),
  - `log_level` (`error|warn|info|debug`, `info`),
  - `controller.homing_timeout_s` (`grbl-serial` only, 10 to 3600, 120).

  `format` stays 1. An older connector refuses a file with a new key, naming it. The app writes
  under `<state dir>/lock` with `config_file::store` (temp file, sync, rename). It changes only
  `listen`, `controller` and the new keys; `name` (the profile name on a fresh file) and `owner`
  are kept. Comments are not kept. The app writes at Start only. A change applies at the next
  start (restart only).
  - Rejected `controller.require_home` (the spec's Proposal): it is a start rule valid for both
    controller kinds, not wiring.
  - Rejected format 2: nothing old changes meaning.
  - Rejected a live `ApplyConfig`: the customer accepts a restart.
- **L5 Owner bootstrap, fresh directory only** (no `connector.toml`, no `clients.json`). Under
  the lock, the app does four things:
  - creates or loads the key,
  - writes the file,
  - adds its own owner entry (fresh token, hash in `clients.json`) and an `admin.log` line
    `configured`,
  - stores the `PairingRecord` as `connector/<profile id>`.

  So the app is owner after its first Start with no code, and an app-configured connector never
  has a maintenance window. It answers spec criterion 16. A phone still pairs with an owner's
  code (`0128`).

  A directory set up before (by `curvyoctl` or by another app) never gets a new owner from the
  app: Start edits the app's keys and spawns, and a non-owner's Stop gets `OwnerNeeded`. This
  keeps Frage 246 A's owners exactly. It also avoids a silent replacement of `curvyoctl`'s
  same-named entry: both name themselves after the host, and `Clients::add` replaces by name.
  - Rejected `ApplyConfig` over loopback: it opens the window and makes a second first-start path.
  - Rejected a pairing code: `IssueCode` needs an owner already.
- **L6 Running and ours.** The app checks two things: whether `try_lock` finds the lock held, and
  whether a `Hello` on `127.0.0.1:<port>`, pinned to the key in `identity.pem`, answers. A
  different key or another program gets `OtherOnPort`, with today's Pair for a foreign connector.
  No version comparison is made: every crate is 0.1.0, and `Hello` already refuses another
  protocol. A serial port that does not open keeps the connector running and retrying (`0127`
  G3), so it shows as `Running` with the controller state and the last output line. A pure
  decision function in core `launch` makes the state.
  - Rejected a pid file: stale, and pids are reused.
  - Rejected a port probe alone: it cannot tell whose connector answers.
- **L7 Require Home.** `require_home = true` refuses a job's `Start` (an owner's confirmation
  included) and `RestartFromLine` with the new `ErrorCode::HomeRequired` while `Status.homed` is
  false. Home, Jog, Frame and Go to point stay allowed. No byte reaches the controller. Text:
  "Home the machine first" (Proposal).
  - Rejected gating Frame and Go to point: they are how a maker positions before homing matters.
- **L8 Log level.** It filters the stdout journal only. `info` is today's output byte for byte;
  `debug` adds connections (peer, client name) and the controller exchange outside streaming
  (Proposal). It never prints tokens, codes or key material; `jobs.log` and `admin.log` do not
  change; no environment variable is read.
  - Rejected two levels: the spec names four and it costs one enum.
- **L9 Stop.** A new owner message `Shutdown { stop_running }`:
  - While `stop_for_exit` would stop something and `stop_running` is false, it answers
    `WrongState`. The same function decides both, so there is one source of truth.
  - Otherwise it answers `ShuttingDown`, then takes the SIGTERM path: feed hold, reset, M5, M9;
    exit 0; `admin.log` `shutdown`.
  - Listed jobs stay listed (`0132`).
  - The tab asks before it sends `true`. Closing the app sends nothing (487 A).
  - Rejected a signal: none on Windows, no pid after an app restart.
  - Rejected `Reset`: it wipes the directory.
- **L10 Ports.** `-io::ports::list_ports` works per OS:
  - Linux unchanged.
  - macOS `/dev/cu.*`, without the Bluetooth port.
  - Windows `serialport::available_ports()` (MPL-2.0, already locked and allowed). For that the
    app enables `-io`'s `serial` feature on `cfg(windows)` only.

  It runs in-process in the app. The connector's `ListPorts` uses the same function. "Fake
  controller (no machine)" is always offered and writes `kind = "fake"`.
  - Rejected `serialport` everywhere: Linux's tested `/dev/serial/by-id` names would change.
- **L11 Crates.** No new crate, no new dependency.
  - `curvyo-connector-core`: the keys, the messages, the error code, the access row and the start
    rule, plus a module `launch` with form settings to and from `ConnectorConfig` (foreign keys
    kept), the argument list and the state decision (pure, wasm32).
  - `curvyo-connector-io`: `local_setup` (L5), `ports`, notice levels, the `Shutdown` exit reason.
  - `curvyo-connector-server`: keys into `start_service`, `ExitReason::Shutdown`.
  - `curvyo-app`: `connector_local.rs`.
- **L12 Commands** (additive):
  - `connector_local_ports`,
  - `connector_local_settings` (read back from the file),
  - `connector_local_status`,
  - `connector_local_start(profile_id, settings)`,
  - `connector_local_stop(profile_id, stop_running)`.

  Shapes are `LocalSettings` and `LocalStatus`, as in ADR 0107 decision 12. The webview never
  passes a path or an argument.
- **L13 Tauri permissions.** `capabilities/default.json` does not change, and no plugin is added.
  One fixed binary runs with one fixed argument list.
- **L14 Security.** `listen` is `127.0.0.1:<port>` by default (7447). "Reachable from other
  computers" writes `0.0.0.0:<port>` (spec criterion 17, Proposal; this is ADR 0035 §8's existing
  LAN route). Pinning, tokens and roles are unchanged. The token lives in the credential store
  only. There is no download, update check or telemetry.
- **L15 Profile and browser.**
  - The profile's synced `connection` is not written: a `127.0.0.1` address is wrong on every
    other device.
  - The tab reaches a local connector at `127.0.0.1:<listen port>`. A fresh file is prefilled from
    the profile's `controller_port` and `baud_rate` (Proposal).
  - The browser starts nothing. It shows `curvyo-connector-server` and the toml text from a
    TypeScript template, tested against the Rust goldens in
    `curvyo-connector-io/tests/fixtures/config/`, and validates through core in wasm.
- **L16 Tests without hardware.** All of them use the fake controller and temp directories.
  - Core: the settings-to-config round trip keeping `name` and `owner`; the argument list
    (`--state-dir` only); the state decision table; `HomeRequired` with the fake's home; goldens
    for the keys present, absent and invalid, `Shutdown`, `ShuttingDown`, and the error code list.
  - `-io`: `local_setup` writes the file, the owner entry and `admin.log` and refuses while the
    lock is held; `ports` with an injected `/dev` tree.
  - Server integration: start the binary on an app-written file with the fake, connect with the
    record, `Shutdown { false }` during a fake job is `WrongState`, `{ true }` stops it and exits
    0 with the lock released.
  - App: spawn, then drop the `Child`, then the probe still finds it (detach). Any test of 10 s or
    more goes to `--profile nightly`.
  - The nightly Windows and macOS legs build and run the integration test.

## Notes for the product owner (spec deltas, not edited here)

- Criterion 17: "or on the `PATH`" is dropped (L1). Criterion 11's single folder matches.
- Criterion 14: the key is `require_home` at the top level, not `controller.require_home` (L4).
  `log_level` and `controller.homing_timeout_s` are as proposed.
- Criterion 16: the owner comes from the app's file write under the lock, not from `ApplyConfig`
  (L5). The acceptance sentence holds as written.
- Criterion 7: settings are written at the next Start, not at once (L4).
- Criterion 12: an unopenable serial port does not end the connector, which retries every 2 s.
  The tab shows `Running` with the controller state and the connector's last line, not
  "Not started".
- Criterion 16: on a directory `curvyoctl` set up, the app is owner only if it was paired as one.
- Criterion 3: Stop with a running job sends `stop_running: true` only after the maker confirms
  (L9).
- Gap: a CNC profile needs `spindle`, which is out of scope here. The launched connector refuses
  `$32=0` until a follow-up adds `controller.spindle`.
