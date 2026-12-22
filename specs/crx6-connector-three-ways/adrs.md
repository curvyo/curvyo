# crx6 Connector in three ways: architecture notes

> 2026-12-21, after these notes: the specification renumbered the slices in build order. The fixed machine is now
> slice 2 (criteria 11 to 17), the rest of way 1 is slice 3 (criteria 18 and 19). Where these notes say "slice 3"
> for the fixed machine or "slice 2" for the crash and the bundled binary, read the new numbers.

Architect, 2026-12-21. The code was read on `chore/spec-connector-ways` at `f3682e64b` (= `main` plus the draft spec). The
spec is [specification.md](specification.md). The notes take in the customer's answers of 2026-12-21: Frage b0ym **B**
(the fixed mark freezes name, Laser/Mill, connection and baud; it is set and lifted only on the connector's host;
parameters stay editable), Frage rm5b **A** (packaging later) and Frage cw3q **B** (no automatic restart; the reason and
a Start button). Every decision here is a **(Proposal)** unless it quotes an ADR, a criterion or a customer answer.

**No new numbered ADR, no new crate, no new dependency, no trait, no new wire message, no new `ErrorCode`.** The project
`format_version` and the dqvc features are untouched. `connector.toml` gains one key in slice 3 (`fixed`, at
`CONFIG_FORMAT` 10). Slice 1 adds nothing to the wire or to the file.

## ADRs this feature uses

| ADR | What it decides for this feature (one line) | Slice |
|---|---|---|
| [0071](../../docs/adr/0071-connector-api-ctl-and-maintenance-mode.md) | `ListPorts`, `GetConfig`, `ApplyConfig` and maintenance mode (30 min, private addresses, the sender becomes owner, trust on first use); unchanged in slices 1 to 3; slice 4 announces it (amendment 2026-12-22, C16 to C21) | 1, 3, 4 |
| [0107](../../docs/adr/0107-desktop-app-starts-a-local-connector.md) | `LocalSettings`, the file carrier, `decide()` and `StoppedUnexpectedly`; the app never restarts by itself (decision 2, kept by cw3q B) | 1, 2 |
| [xw54](../../docs/adr/xw54-connector-value-locks-set-anywhere-lifted-at-the-host.md) | `lock_change`, `is_host_local`, `Origin { kind, local }`; the fixed mark reuses them unchanged | 3 |
| [0112](../../docs/adr/0112-connector-advertising-and-discovery-through-avahi-with-zbus.md) | Slices 1 to 3 use discovery unchanged. Slice 4 announces maintenance mode with TXT `setup=open` and adds `setupOpen` to `Discovered` (Frage jf5e A; amendment 2026-12-22 to decisions 3 to 6) | 1, 4 |
| [7xv5](../../docs/adr/7xv5-no-unencrypted-data-on-the-network.md) | Decision 8 (X2): the in-clear list gains `setup=open` for a connector in maintenance mode (amendment 2026-12-22) | 4 |
| [e7py](../../docs/adr/e7py-open-connector-protocol.md) | Nothing new on the wire; `Config` and `ApplyConfig` carry `fixed` inside `ConnectorConfig` | 3 |
| [bkdk C7](../bkdk-canonical-machine-interface/adrs.md) | Machine parameters (travel, power, rates) live in the connector's machine config there, never in `connector.toml`; `fixed` does not touch them | 3 |
| [dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md) | Not used: nothing reaches the project file | - |

## What the code does today (verified)

1. **Wire.** `ListPorts`/`Ports`, `GetConfig`/`Config`, `ApplyConfig`/`ConfigApplied` exist
   (`curvyo-connector-core/src/message.rs`). Only `curvyoctl` sends them (`curvyo-connector-ctl/src/setup.rs`). The
   access table (`access.rs`) says: `ListPorts` is for maintenance or an owner, `ApplyConfig` is for maintenance or an
   owner, and **`GetConfig` is owner-only**. A member never receives `Config`.
2. **Apply in configured mode** (`curvyo-connector-io/src/hub/setup.rs` `change_config`) refuses with `WrongState`
   ("A job is held or running") in `Receiving`, `Ready`, `AwaitingLocalStart`, `Homing`, `Running` and `Paused`. **It
   does not refuse in `Jogging`, `Framing`, `Focusing` or `Pulsing`.** Then it validates, stores the file, and when
   the controller changed it reinstalls the link (`install`), else it pushes `Welcome`. Open sessions stay open, and
   watchers get the new `Welcome`. A change of `listen` counts from the next start. The mDNS name changes only at a
   restart (0173 criterion 15).
3. **Maintenance mode in the app.** `run_test_unpaired` (`curvyo-app/src/connector.rs`) already connects with
   `PinMode::Capture` and returns `TestAnswer::Maintenance { protocol, version }`. `connector_pair` refuses with
   `InMaintenance`. As built in slices 1 to 3, **a connector in maintenance mode never advertises**
   (`curvyo-connector-io/src/server.rs`, "only a configured connector announces itself"; 0173 criterion 20 as it stood),
   so Find connectors cannot list it. Slice 4 changes this (Frage jf5e A, C16 to C21).
4. **`curvyoctl` first setup** (`setup.rs` `first_config`):
   - It connects insecurely and checks `--fingerprint` when one is given; otherwise it pins the first key it sees
     (TOFU), but refuses a key that differs from one it already stored for that address.
   - It opens the credential store **before** it sends `ApplyConfig`, because the token comes back once.
   - It stores the token and the pinned key.
5. **`LocalSettings`** (`curvyo-connector-core/src/launch.rs`, 899 lines, already over §5's ~500) has no name and no
   machine kind. `apply` keeps `spindle` from the existing file. It **always rewrites `listen`** (127.0.0.1 or
   0.0.0.0). With no port and no network machine, it **turns any non-fake controller (HPGL, Smoothie, Duet, LinuxCNC)
   into `fake`**.
6. **Crash.** `connector_local_run.rs` keeps the `Child` and sees an exit with `try_wait`; the exit status is
   dropped. `decide()` gives `StoppedUnexpectedly { last_line }` (from `output.log`). The frontend's `startButton`
   (`frontend/src/lib/connectorLaunch.ts`) offers an enabled **Start** in that state. **Frage cw3q B is therefore built
   already**, within the app session that spawned the child. After an app restart, a dead connector reads
   `NotRunning`.
7. **Browser build.** It has no connector reach. The Connector group shows "Needs the desktop app"
   (`ConnectorGroup.tsx`), and the only socket in the page is the guarded relay socket (`openRelaySocket.ts`).
8. **`ErrorCode`** has no catch-all variant. A new code makes an older client fail to decode the whole `Error`.

## Decisions

### Slice 1: set up a connector from the app

**C1. The app side is Tauri commands in `curvyo-app`, in a new module `connector_setup.rs`.** It follows the pattern of
`connector_service.rs`: one press, one fresh pinned connection (`open_paired_on` with the record of
`connector/<profile id>`), and the answer read. The token and the SPKI never reach the webview (module doc of
`connector.rs`). Neither `curvyo-editor-wasm` nor the frontend gets connector logic: the form-state decision (C5) is
computed in Rust and returned with the view.
- Commands: `connector_setup_read(profile_id, address) -> SetupView`, which sends `GetConfig` and then `ListPorts` on
  one connection, and `connector_setup_apply(profile_id, address, settings) -> SetupAnswer`, which sends `GetConfig`,
  then `ApplyConfig`, then `GetConfig` on one connection.
- The second `GetConfig` is what the form shows (criterion 3: "the connector's answer, not the typed value").
- Rejected: a session in editor-wasm. It has no socket, and the browser build cannot reach a connector (fact 7).

**C2. First setup goes through Test, not Find connectors. No wire addition.** It mirrors `curvyoctl first_config`
(fact 4):
1. **Test** of an unpaired profile (`run_test_unpaired`) already detects maintenance mode. `TestAnswer::Maintenance`
   gains `fingerprint` (the grouped form of `SpkiHash::fingerprint`), `closes_in_s` and `ports`, taken from `ListPorts`
   on the same insecure connection.
2. The app keeps the captured `SpkiHash` in process state, keyed by profile and address (`ConnectorState`). The webview
   gets the fingerprint text only, to compare with the line ADR 0071 prints on the connector's console. Comparing is
   offered, not forced, exactly as for `curvyoctl` without `--fingerprint`.
3. `connector_setup_first(profile_id, address, settings)` proceeds in order:
   - It opens the credential store first, and fails before sending anything when it cannot.
   - It reconnects with `PinMode::Expect(captured)`. A different key is refused before any byte is sent.
   - It sends `ApplyConfig { config: settings.apply_machine(None, profile name), client_name: device host name }`.
   - It stores `PairingRecord { spki, token, connector_name }` as `connector/<profile id>`.
   - It opens the paired connection and answers with C1's view.

ADR 0071 is unchanged: same window, same addresses, and the first applier becomes owner.

**C3. One type: `LocalSettings` gains `name` and `spindle`, and `apply` is split by carrier.**
- **Fields.** `name: Option<String>` is new: `None` keeps the existing or fresh name. It is checked with
  `check_text(MAX_LABEL)` in `issue()`. `spindle: bool` is also new; `from_config` reads it, and the kept-spindle line
  goes away.
- **Serde.** Both new fields are `#[serde(default)]`, so the existing command payloads stay valid. The TS form must
  always send `spindle`, or a router's file loses its flag; the tester covers this.
- **`apply_machine(existing, fresh_name)`** writes `name`, `controller` (kind, port or host, baud, `spindle`) and
  `homing_timeout_s`, and keeps everything else. Both carriers use it.
- **`apply(existing, fresh_name)`** is `apply_machine` plus the launch keys `listen`, `require_home`, `log_level` and
  `advertise`. Only the local file carrier uses it.
- **Why the split.** A remote Apply must never rewrite `listen`: a Pi set to `127.0.0.1` locks every app out at its
  next start (fact 5).
- **Non-GRBL kinds.** `apply_machine` keeps an existing controller that is neither GRBL nor fake when the settings
  name no port and no network machine. That is criterion 7 ("an apply never changes their keys"), and it also fixes
  the latent local bug of fact 5. A test pins it.
- **Tests and size.** The goldens for `spindle` (`grbl-serial` and `grbl-tcp`) go in
  `curvyo-connector-io/tests/fixtures/config/`. The browser Copy form's TS template must emit `spindle = true`, and its
  parity test with those goldens (ADR 0107 decision 15) must cover it. The split moves code out of `launch.rs`, never
  into it.

> 2026-12-21 (slice 1 review, amends C3): a foreign controller (HPGL, GP-GL, Smoothie, Duet, LinuxCNC) is kept whatever
> port the settings name; `apply_machine` turns it into GRBL or fake never, not only when the settings name no port. The
> launch-only keys are `listen` and `advertise`; Require Home and log level are rows of the remote form too, so
> `apply_machine` writes them as well.

**C4. Which carrier.** If this app's local state directory holds the connector (`Probe::Ours`), the carrier is the file,
as 0169 built it: it applies at the next start (0169 criterion 7). Otherwise it is `ApplyConfig`, which applies at once.
Both use the same form and the same type.

**C5. The form-state rule is pure, in a new core module `curvyo-connector-core/src/setup_form.rs`.**
- Signature: `setup_access(viewer: Viewer, controller: &ControllerConfig, fixed: bool) -> SetupAccess`, with
  `Viewer = Owner | Member | Maintenance`.
- The answer is `Editable { frozen: Vec<SetupField> }` or `ReadOnly { cause }`. The causes are `OwnerNeeded` ("Setup
  needs an owner"), `OtherKind` ("Set with curvyoctl") and nothing else.
- It is tested with a table test (criterion 10). It does not go into `launch.rs` (§5 size).
- Job state is not part of the rule: the connector refuses, and the form keeps the typed values (criterion 8).

> 2026-12-21 (slice 1 review, amends C5): the member line reads "Only an owner changes the connector setup." (the
> specification's wording; the proposal "Setup needs an owner" above is stale). `setup_access` is the one path for the
> owner, member and foreground views, and it has no `fixed` parameter before the fixed-machine slice (slice 2) adds it.

**C6. A member's view comes from `Welcome`, with no `GetConfig`.**
- `Welcome.connector_name` gives the name. `ControllerInfo` gives `port`, `baud` and `mode` (`JobMode::Laser` or
  `Spindle`, as the controller reports it).
- No value is shown when no controller is attached.
- Rejected: opening `GetConfig` to members. It would change ADR 0071's accepted access table.

**C7. Apply and an open session.** `change_config` keeps every session open. With a changed controller it reinstalls
the link, and watchers get the new `Welcome` (fact 2). The app updates `PairingRecord.connector_name` after a rename,
as `curvyoctl` updates its known name.

> 2026-12-21 (slice 1 review, amends C7): an `ApplyConfig` identical to the held config writes nothing, neither the
> file nor a `config-changed` line (`curvyoctl` too). The refusal covers jog, frame, focus and pulse (`machine_moving`,
> `WrongState`). `ports_dir` in `ServerTiming` is the test seam for criterion 2 (risk 5): the io test server lists it
> instead of `/dev`.
>
> 2026-12-21 (slice 1 review, note): that a remote Apply keeps `listen`, owner and locks is a client-side rule
> (`apply_machine`), not a hub guarantee. The hub enforces the locks only (xw54); an owner may change `listen` by
> design, so a hand-made `ApplyConfig` can lock the apps out and a connector's host can repair it.

**Refused.** Everything `job_in_hand` refuses today. In addition, I extend `job_in_hand` to the moving states
`Jogging`, `Framing`, `Focusing` and `Pulsing`. The reason is that swapping the link mid-move leaves the motion
unstopped. This matches ADR 0071 A16's "a configuration change waits". It is a small hub fix with a test, and is
reversible.

### Slice 3: a fixed machine

**C8. The key is top-level `fixed = true` in `connector.toml`, at `CONFIG_FORMAT` 10.**
- It is written only when true. `needed_format()` returns 10 only when it is set, so every file of formats 1 to 9
  loads unchanged.
- An older connector refuses a fixed file, because the format is newer and the struct has `deny_unknown_fields`
  (criterion 19).
- When 0177 lands, the key moves into each machine's section, as xw54 says for `[locks]`. 0177 takes the format after
  10.

**C9. What is frozen** (b0ym B), as `identity_change(old, new) -> Option<&'static str>` in a new core module
`curvyo-connector-core/src/fixed_machine.rs`:
- `name`, and the whole `[controller]` table except `homing_timeout_s`. That covers the kind, the port or host, the
  TCP port, the device, `baud`, `flow_control`, `spindle`, and the machine-side file paths (`ini`, `config_file`,
  `config_g`).
- It is checked only when the old config is fixed and stays fixed.
- These stay editable: `owner`, `listen`, `require_home`, `log_level`, `advertise`, `homing_timeout_s`, `addons` and
  `inputs`. `locks` stay editable under xw54's own rule.
- The machine parameters of the head-swap example (travel, power, rates) are controller `$` values (`WriteSettings`)
  or bkdk 1b's machine config. `fixed` touches neither, so slice 3 builds nothing for "parameters".

**C10. Enforcement is in `hub/setup.rs` `apply_config`, beside `check_lock_difference`, in both branches** (maintenance
and configured):
- **A change of `fixed` in either direction** runs `lock_change(LockChange::Remove, role, origin.kind, origin.local)`
  (`curvyo-connector-core/src/settings_lock.rs`). "Local" is `is_host_local` of the session, through
  `Origin { kind, local }`. The outcomes:
  - a member gets `OwnerRequired`;
  - any app, even on the same host, gets `LockedAtConnector`;
  - `curvyoctl` on another computer gets `UnlockLocalOnly`;
  - `curvyoctl` on the host is accepted.
  - A first config with `fixed = true` from the network is refused the same way.
  - `Add` is not used, because it accepts `curvyoctl` from anywhere.
- **An identity change on a fixed connector** is refused with the existing `InvalidConfig`, with the text
  "`<field>`: fixed to this machine at the connector".
- **The whole message is refused**, so nothing is half done (xw54 decision 6).
- **No new `ErrorCode`** (fact 8). The app needs no code, since it knows `fixed` from `Config`. Every client already
  prints `InvalidConfig`'s field.
- **Logging.** `changed_fields` gains `"fixed"`, so each set or lift is one `config-changed` line in `admin.log`
  (criterion 17).
- As xw54 says, the client kind is self-declared: this guards against mistakes and is not a safety device.

**C11. The wire is `Config` itself.** `ConnectorConfig` carries `fixed`, so `GetConfig` reports it with no new field.
An older app cannot decode the `Config` of a fixed connector (`deny_unknown_fields`). That is the accepted precedent of
xw54 (format 5).

**C12. The local file carrier honours the mark.** The app's `write_settings` (`connector_local_run.rs`) runs
`identity_change` before `local_setup` writes, and refuses with `Failure::Invalid { field, reason }`. This mirrors xw54
decision 6 for locks, and a test pins it.

**C13. `curvyoctl fixed on|off [<connector>]`.** It sends `GetConfig`, sets the key and sends `ApplyConfig` over the
owner connection. It needs no message of its own. A remote refusal prints: "The fixed mark is set and lifted only on
the connector's host: run `curvyoctl fixed` there, or edit `connector.toml`." `get-config` shows the key.

> 2026-12-21 (slice 2 review, amendments to C8 to C13, as built at `e0232b74b`):
> - **C8.** "Format 10 only for a file that carries `fixed`" holds when the mark is set. Lifting it keeps
>   `format = 10`, because `with_needed_format` (used by `config_file::store`) never lowers a format (NT4, the same
>   as `[locks]` and format 5). So an older connector still refuses a file whose mark was lifted. This is accepted.
> - **C9.** `identity_change` returns `Option<String>`, the dotted path (`name`, `controller.<key>`), not
>   `&'static str`. The hub checks it only when the mark is unchanged: a set or a lift that `lock_change` accepts
>   (`curvyoctl` on the host) is taken whole, as C9 says.
> - **C10.** Leaving `fixed` out of an `ApplyConfig` counts as lifting it (serde default `false`). An app then gets
>   `LockedAtConnector`, so the check fails closed. The app's `apply_machine(Some(existing))` keeps the key from
>   `GetConfig`. `curvyoctl apply-config` on the host with a file that has no key lifts the mark, logged as one
>   `config-changed … fixed` line. This is allowed by C10. In maintenance mode `curvyoctl fixed` cannot run, because
>   it needs `GetConfig` (owner-only). The host route there is a setup file with `fixed = true`. A first config with
>   the mark from an app or from `curvyoctl` on another computer is refused (pinned by the io test
>   `crx6_13_a_first_configuration…`).
> - **C12.** The refusal is `Failure::File { field, reason }` ("Not started: <field>: fixed to this machine at the
>   connector"), not `Failure::Invalid`.
> - **For 0177.** `CONFIG_FORMAT` is 10, so 0177 takes 11. `fixed` moves into each machine's section, as `[locks]`
>   does, and `identity_change`, `frozen_rows` and `setup_access(…, fixed)` then run per machine. 0177's architect
>   decides two things: whether adding or removing a machine on a fixed connector is an identity change, and whether
>   the connector's top-level `name` stays frozen once the machines carry their own names.

### Slice 2: way 1 rest

**C14. The app learns of a crash the way it does today, with no supervisor loop:** each status read runs `try_wait` on
the kept `Child`, then `decide()`. The reason is the last line of `output.log`.

One small addition: keep the exit status (`StoppedUnexpectedly { last_line, exit: Option<String> }`, "exit code 101",
"signal 9"). Without it, a SIGKILL shows a stale last line as the reason. The text is the UX engineer's call. This
works only within the app session that spawned the child (fact 6).

**C15. Bundling** (criterion 14) still waits for the release workflow (0169 plan item 12). Packaging is not part of the
story (rm5b A).

### Slice 4: a connector that is not set up announces itself (2026-12-22)

Architect, 2026-12-22, for Frage jf5e **A** and criteria 20 to 25 of the specification. Code read on
`story/connector-announces-setup` at `90e213a7a` (= `main`). Still **no new crate, no new dependency, no trait, no new
wire message, no new `ErrorCode`**; `connector.toml`, `CONFIG_FORMAT` and the project `format_version` are untouched.
`curvyo-dnssd-io` needs no change: its `Announcement` is generic (label, port, TXT strings). Linux only. Every point is
a **(Proposal)** unless it quotes jf5e A or a criterion.

The specification's slice 4 meaning decisions are confirmed here: the host name and the bound port (C16); the end at the
first Apply or the window's close (C19); the pick sends only what Test connection sends (C18); `txtvers` stays 1 (C17);
no off switch in maintenance mode (C16); the configured record at once after the first Apply (C19); no mark on an entry
on this computer (C18). Dated 2026-12-22, after the critic's review.

**C16. What is announced, decided at start (`curvyo-connector-io/src/server.rs` `start_service_on`).** The `announce`
match there (today `Configured(config) if config.advertise`, "only a configured connector announces itself") gets three
arms and yields a record, not just a name:
- `Maintenance(window)`: label and TXT `name` = the host name (`service.host_name`, the same value `HubSettings.
  connector_name` gives the maintenance `Welcome`, ADR 0071 decision 2), with `setup=open`. There is no file, so
  `advertise` is absent and reads as on.
- `Configured(config) if config.advertise`: `config.name`, no `setup` key (0173 criterion 13 as written; criterion 21).
- `Configured` with `advertise = false`, and `Foreground`: nothing.

The port is the bound port (`self.addr`). **There is no off switch in maintenance mode:** `advertise = false` needs a
file, and a connector with a file is configured; `advertise = false` speaks of the applied config only (criterion 22).
A fresh connector stays silent in three cases, each with the one `advertise-unavailable` line of today's
`RunningServer::advertise` path, now in maintenance too:
- a loopback listen (`--listen 127.0.0.1:7447`): `avahi::LOOPBACK`, "listening on this computer only" (0173 criterion
  28);
- no D-Bus session or no Avahi name owner: the advertiser's reason (0173 criterion 16);
- a non-Linux build: `avahi::NOT_SUPPORTED`. A `connector.toml` written by hand before the first start skips maintenance
mode, so the mark never appears; that connector is silent only with `advertise = false`. No new flag (§5). An
app-started local connector (ADR 0107) never runs in maintenance mode: the app provisions `connector.toml` and its owner
before the first start (`connector_local_run.rs` `write_settings`).

**C17. The TXT key (`curvyo-connector-core/src/dns_sd.rs`).**
- One key `setup` with the one value `open`, as constants beside `TXT_VERSION`. `txt_records` and `txt_strings` take
  `setup_open: bool` and append `("setup", "open")` last when it is true, so a configured connector's strings stay
  byte-identical to today's.
- **`txtvers` stays 1.** ADR 0112 decision 3 asks `txtvers=2` for a changed meaning; a new key changes no existing
  meaning, and the spec change it needs is criteria 20 to 22.
- `read_txt` returns a small struct `{ name, proto, setup_open }` instead of the growing tuple. `setup_open` is true only
  for exactly `setup=open`; any other value or no key reads false (configured, as today).
- **Older apps degrade cleanly.** `read_txt` already ignores unknown keys, so an app before slice 4 lists the row as an
  ordinary connector; its pick focuses Code, and Test then shows "Not set up yet" as in criterion 6.

**C18. The `Discovered` field through to the app.** `dns_sd::Discovered` gains `setup_open: bool` (`setupOpen` in the
webview, camelCase as its other fields). It is an app-internal Tauri value, not a wire message.
- Construction sites: `curvyo-connector-io/src/avahi/mod.rs` `apply` (from `read_txt`); `curvyo-app/src/cloud_discover.rs`
  (always `false`, a cloud has no setup mark); the test helper `found()` in `dns_sd.rs`.
- **An entry on this computer never carries the mark** (criterion 23; 2026-12-22). `apply` sets `setup_open` to the
  TXT mark and `!record.local`, beside the `local` it already fills. Reason: `address_of` gives such an entry
  `127.0.0.1:<port>`, and `ConnectorGroup.tsx` mounts the setup form only for an address not on this computer, so a
  marked local row would lead nowhere. A connector on this computer is set up by the app's own local form (`0169`).
  Rejected: a check on `isThisComputer` in the webview (two places for one rule, and untested in Rust); listing the
  LAN address instead (the local form would still not mount for the app's own computer).
- `Roster` merges sightings unchanged: the mark belongs to the instance.
- Webview: `frontend/src/lib/connectorDiscover.ts` `Discovered` gains `setupOpen`, and `detailOf` gives "not set up
  yet" (criterion 23). **The version detail wins** (`ux-notes.md` X17, criterion 23): `detailOf` keeps its two `proto`
  checks first, and the mark shows only for an entry of the app's own protocol.
- The pick (criteria 24, 25): `ConnectorFind.tsx` `onPick` and `focusPairing` fill the address and run Test, which sends
  only what Test connection sends; nothing is paired or stored before Test and Apply. The form's Name takes the focus
  when Test answers maintenance with the window open. Otherwise 0173 criterion 23's focus stays.

**C19. When setup completes or the window closes, the record changes: stop, then start.** `curvyo-dnssd-io` has only
`start` and `stop`, so a changed record is a `Free` of the old entry group and a new one.
- **Ownership.** The advertiser slot leaves `RunningServer` and moves to a small new module of `curvyo-connector-io`,
  `announce.rs` ("Keeps the connector's DNS-SD record in step with its mode."). `server.rs` is at 492 lines (§5). The
  slot is an `Arc` shared by `RunningServer` and the supervisor. `Advertiser::start` consumes its `Bus`, so the
  announcer keeps a clone of the `Bus`, the bound address and the state directory (for the `admin.log` report closure)
  to start a second record.
- **The supervisor's doc sentence.** `supervisor.rs` lines 1 to 3 already name two duties joined by "It also"; the
  announcer is a third. The module doc becomes one sentence without "and" (§5): "Carries each change of the hub's
  state to the work outside the hub: the controller's thread, the setup window's close, the
  DNS-SD record." If the build words it otherwise, the PR justifies it.
- **Who acts.** The supervisor (`supervisor.rs`) already wakes on the first Apply (the controller request) and on every
  50 ms tick, where it calls `check_window`. After either, it calls the announcer with the hub's `(epoch, window open)`
  pair.
- **Rules.** The announcer acts only on a change of that pair:
  - Leaving maintenance (epoch 0 to 1): stop the `setup=open` record. Then, if the new config has `advertise` on, start
    the configured record at once, under the config's name and the bound port.
  - Window closed while still in maintenance: stop only. `Hello` and `ListPorts` keep answering (ADR 0071).
  - Nothing else re-registers. A rename, `listen` or `advertise` change in configured mode still takes effect at the
    next start (ADR 0112 decision 4, 0173 criterion 15).
- **Why announce at once after the first Apply.** Otherwise a connector set up from Curvyo vanishes from every other
  app's Find list until its next restart, which on a mini PC is the next power cycle. Criterion 22 requires it (lead's
  decision, 2026-12-22), and `specs/0173-connector-network/specification.md` criterion 15 carries the dated line.
- **No second record ever stands.** Stop comes before start, in one thread (criterion 22).
- **Shutdown.** `RunningServer::stop` still withdraws first. The announcer checks the shutdown flag under the slot's
  lock before any start, so nothing registers after exit.
- **Rejected:**
  - The hub calling the advertiser from `first_config`. That runs under the hub's lock, and `Advertiser::stop` joins
    for up to 1 s, which would stall every session.
  - A watcher thread of its own, which would duplicate the supervisor's tick.
  - Withdrawing at Apply and announcing only at the next start, the vanishing row above.

**C20. What an unconfigured connector exposes, and why that is acceptable.**
- **In clear on the link** (Linux, while the window is open, at most 30 minutes after a start):
  - the service type, the host name as label and TXT `name`, the port, `txtvers=1` and `proto`;
  - `setup=open`, which says only that this connector waits for its first setup.
  Avahi publishes the host name and addresses anyway. Nothing else: no key, fingerprint, port path, machine detail or
  job.
- **Over the wire nothing new.** `Hello`, `ListPorts` and the TLS key already answer any private-address peer without
  authentication (ADR 0071 decision 2).
- **What changes.** Finding an unclaimed connector no longer needs a port scan, so the bystander who could claim it
  first (ADR 0071 decision 2's accepted risk) finds it more easily.
- **New, and also accepted.** Anyone on the LAN can announce a fake `setup=open` row. A maker who picks it and presses
  Apply configures the stranger's connector and later sends it jobs. ADR 0112 decision 6's "at most a pairing attempt
  that needs the code" does not hold for such a row. The guard is the fingerprint in the form, compared with the line on
  the connector's console; comparing is offered, not forced (criterion 6). This is the same class as the man in the
  middle at setup that ADR 0071 decision 2 already accepts with the same guard (Frage 243 A, no setup secret). The
  label and TXT `name` are whatever the announcer sends, so a fake row can copy a real host name; only the fingerprint
  tells them apart.
- **Why acceptable.** The audience is the one maintenance mode already accepts (private addresses only). The mark lives
  no longer than the window and ends at the first Apply (C19). The TXT carries no machine state beyond the one bit.
  And the customer chose A knowing the default was B.
- **Documents updated.** ADR 0112 decisions 3, 4 and 6, ADR 0071 decision 2, ADR 7xv5 decision 8 and the security
  document's X2, observer row and audit rows 11 and 21 carry dated amendments of 2026-12-22. `specs/0173-connector-network/adrs.md`
  lines 18 to 20 now say maintenance mode advertises `setup=open`, and 0173 criteria 13, 15, 20 and 27 carry dated
  lines (2026-12-22).

**C21. Tests the build and the tester owe (criteria 20 to 23).**
- `dns_sd.rs`: table tests of `txt_records` and `read_txt` with and without the mark.
- `curvyo-connector-io/tests/avahi_0173.rs` `c20_maintenance_mode_does_not_advertise` and
  `acceptance_0173_tester.rs` `t0173_c20` are inverted: one service with exactly four TXT keys. The second test's 4 s
  sleep should become a wait on the fake bus's recorded calls.
- `admin.log`, one expectation per case (criterion 20). The c20 test listens on `0.0.0.0:0` with the fake Avahi
  owning the name: no `advertise-unavailable` line, so its empty-log assertion stays. A private bus with no fake:
  one line with the advertiser's reason and no registration (0173 criterion 16). A loopback maintenance connector: one
  `listening on this computer only` line and no registration.
- The window length is injected (`service.timing.maintenance_window`). A short window shows the `Free` at window close.
- A first Apply shows `Free`, then a new `AddService` without `setup`, or no new one with `advertise = false` in the
  applied config.
- `avahi/mod.rs` `apply`: a `local` record with `setup=open` gives `setup_open` false (criterion 23).
- `connectorDiscover.ts` `detailOf`: a marked entry of another protocol reads only the version detail (criterion 23).

## Guards (CLAUDE.md §5, §6)

- No new crate and no trait. The two new modules each have one responsibility: `setup_form.rs` and `fixed_machine.rs`
  in `curvyo-connector-core`, plus `connector_setup.rs` in `curvyo-app`. Slice 4 adds `announce.rs` in
  `curvyo-connector-io` (C19).
- The core modules are pure: no I/O, and they build for wasm32.
- No dependency change.
- Every wire change is in a struct that already exists (fact 1). The `TestAnswer` and `SetupView` fields are
  app-internal Tauri types.
- Config goldens: `spindle` (slice 1), and fixed with and without (slice 3).
- **`needs-customer`: none open.** Listing a maintenance connector in Find connectors means advertising in maintenance
  mode, which changes the accepted 0173 criteria 20 and 13. That was put to the customer as Frage jf5e and answered
  **A** on 2026-12-22 ("it should announce itself, just then"); slice 4 builds it (C16 to C21). The typed address plus
  Test stays, for macOS and Windows, where discovery is absent.

## Relation to 0177 and bkdk

- **0177** slice 2 extends C3's form with a machine list. Slice 1 adds nothing that 0177 would replace: one machine,
  the whole-config `ApplyConfig`. `fixed` and `[locks]` move per machine in 0177's format.
- **bkdk 1b** owns the machine parameters (travel, power, rates) and their store at the connector
  (`machine-config.json`, `SetMachineConfig` with `base`). The Setup form must not grow those fields: they come with
  1b.
- `ApplyConfig` has no `base`. The command's `GetConfig`, `ApplyConfig` sequence leaves a short race between two
  owners, which is accepted for now (a risk below).

## Where a criterion cannot be met as written (proposed wording)

- **C5 (member).** "Given a member, then the Setup group shows the name, kind, port and baud the connector reports in
  `Welcome` read-only, with the cause 'Setup needs an owner'; no `GetConfig` and no `ApplyConfig` is sent."
- **C6.** "Given a connector in maintenance mode at a typed address, when Test is pressed, then the block reads 'Not set
  up yet' with its key fingerprint and the empty form with the ports it lists; after Apply ... (rest unchanged)."
  Find connectors was unchanged in slices 1 to 3 (0173 criterion 20); slice 4 lists such a connector (criteria 20 to
  25, C16 to C21).
- **C8.** "Given a job held or running, or the machine moving (jog, frame, focus, pulse), then Apply is refused with
  the connector's reason ..."
- **C9 (browser).** "Given the browser build, then the Setup group of a paired connector shows 'Needs the desktop app'
  as the Connector group does; the local start form stays the copy form and its text carries `spindle = true` for Mill."
- **C10.** "... `connector.toml` gains no key in slice 1." `fixed` comes in slice 3.
- **C11 to C13 (cw3q B).**
  - C11: "... the Status says 'Stopped unexpectedly: <reason>' (the exit status when the last line is empty) and
    **Start** is offered; nothing restarts by itself."
  - C12 and C13 are dropped.
- **C15.** "... refuses with `InvalidConfig` naming the field ('fixed to this machine at the connector'); the whole
  message is refused." No `FixedMachine` code. Frozen: name, controller kind, connection, baud, Laser/Mill.
- **C16, C18.** Drop baud from the editable examples. Use "homing timeout, require home, log level", and say that
  travel and power are controller settings or bkdk 1b.
- **C17.** "An app (any host) gets `LockedAtConnector`; `curvyoctl` from another computer gets `UnlockLocalOnly`; both
  for setting and lifting."
- **C19.** "Given an older connector, then it refuses a file with `fixed` as written by a newer version (format 10)."

## Open risks and what the tester must cover

1. **Round trip.** An untouched remote Apply leaves `connector.toml` byte-identical. That covers `listen`, `owner`,
   locks, addons, inputs and a fake pace. An HPGL or LinuxCNC connector is never turned into `fake`, by either carrier.
2. **Laser and Mill.** `spindle` round-trips through both carriers. The TS copy text matches the Rust goldens.
3. **Refusals.**
   - A member sends nothing.
   - A held job, a jog or a frame gets `WrongState`, and the typed values stay.
   - `InvalidConfig` names the field.
   - Exactly one `ApplyConfig` goes to a recording connector.
4. **Maintenance.**
   - A key that changes between Test and Apply is refused before sending.
   - The window closes in between (`MaintenanceClosed`).
   - Two apps race, and exactly one becomes owner.
   - A missing credential store stops the setup before sending.
   - The record is stored, and the window is gone afterwards.
5. **Ports.** Criterion 2 needs the connector's port directory to be injectable in the io test server. Today
   `session.rs` reads `/dev`, so on one host "connector's ports, not this computer's" cannot be told apart. A test seam
   is needed.
6. **A controller swap with an open watcher.** The new `Welcome` arrives without a reconnect. After a rename, the
   record's name updates. Waiting laser jobs after a switch to Mill are refused at Start, not sent.
7. **Fixed.**
   - The `identity_change` table.
   - App, remote `curvyoctl` and local `curvyoctl` for setting and for lifting, in maintenance and configured mode.
   - A non-identity change is applied while the connector is fixed.
   - Old files load; a format 10 golden.
   - The local file carrier refuses.
   - One `admin.log` line per change.
   - `Reset` wipes the mark (accepted, as for locks).
8. **Crash.**
   - SIGKILL and a panic each show a reason, and Start runs again.
   - Stop is not a crash, and closing the app is not a crash.
   - No wall-clock sleeps: use an injected child.
9. **Races and names.** Two owners applying at once is accepted, because there is no `base`. The mDNS label changes
   only after a restart (0173 criterion 15),
   except the switch from the host name to the configured name at the first setup (slice 4, C19).
