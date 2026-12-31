# ADR 0071: Connector management API, `curvyoctl` and maintenance mode

**Status:** Accepted (customer, 2026-11-18: Frage 243 CONN-SETUP-SECRET A, Frage 244
CONN-CONFIRM A, Frage 245 CONN-LAN-ROLES A, Frage 246 CONN-OWNER A; see "Customer answers" at the
end). Proposed 2026-11-18 (architect draft). `needs-customer` (answered): security model (an
unauthenticated setup window on the workshop network), ownership of a machine (who answers for
it), and changes to accepted behaviour (the press at the connector of spec `0064` criterion 9 and
ADR 0070 decision 2; the start rule for LAN clients).
Asked by the customer's answer to Frage 242 (CONN-LOCALSTART-SERVICE, 2026-11-18, translated):
"We build the connector from the API side, like e.g. talosctl. So it can only be set up via an
insecure mode, and nothing can be armed in it. I don't like ssh for this kind of thing. Then we
have one more small CLI tool, but we can couple the laser cutter, responsibility-wise, to a
Curvyo instance. If you lose access because you deleted the secrets, the connector has to be set
up again." Amends: ADR 0035 §1 (configuration file) and §4 (who issues a pairing
code), ADR 0070 (what starts an enrolment, what "the press at the machine" is, decision 9's
flags), addendum A5, A10 and A11 of `specs/0064-machine-connector/adrs.md`. Choices marked
(Proposal) are the architect's.
Amended 2026-12-01 by [ADR 0107](0107-desktop-app-starts-a-local-connector.md): decision 4 gains
`Shutdown`, `ShuttingDown` and `ErrorCode::HomeRequired`, decision 5 gains `require_home`,
`log_level` and `controller.homing_timeout_s` (see "Amendment 2026-12-01" at the end).
Amended 2026-12-22 for `specs/crx6-connector-three-ways` slice 4 (Frage jf5e A): maintenance mode
announces itself on the local network with TXT `setup=open` (see "Amendment 2026-12-22" at the end).

## Context

The connector normally runs as a systemd service next to the laser, and "it shouldn't have to be
operated". Today it is configured by flags (`--serial`, `--fake-controller`,
`--require-local-start`, ...), prints its pairing code on stdout at start or on the terminal line
`pair`, takes the local start as an empty line on stdin, and manages paired apps with
`--list-clients` and `--revoke` on its own host. Under systemd there is no terminal: stdin is
`/dev/null`, a code in the journal needs a shell on the host, and nobody can press Enter.

Talos Linux has the model the customer names: an unconfigured node boots into **maintenance
mode**, whose API is unauthenticated and accepts only a few read calls and `apply-config`
(`talosctl apply-config --insecure`); the applied configuration carries the PKI, after which every
call needs mutual TLS with the client certificate in the operator's `talosconfig`; `reset` wipes
the node back to maintenance; a lost `talosconfig` means reprovisioning. The node prints its
certificate fingerprint on the console so the operator can check it (`--cert-fingerprint`).
There is no shell and no ssh.

What exists and is reused: the TLS endpoint with the pinned key (ADR 0035 §3, A3, A4), SPAKE2
pairing with a code and bearer tokens (A5 to A7), the connector-core frames and codec (ADR 0035
§5, §6), GRBL over serial with safe stop on SIGTERM (PR #386, its addendum C11), and ADR 0070's
machine room, enrolment and start rule C (not built).

## Options

**Management API.**
- **A. More `curvyo-connector-core` messages on the existing WebSocket (chosen).** Same port,
  same TLS, same JSON framing, same gate in `-io`'s session; the same frames later travel inside
  ADR 0070's Noise channel unchanged, so the relay path needs nothing of its own. The browser and
  the app can send them (core builds for wasm32).
- **B. gRPC, as Talos.** Rejected: a second stack (`tonic`, `prost`, `h2`, an async runtime) and a
  second schema beside core's messages for a dozen calls; browsers need a grpc-web proxy.
- **C. A local admin socket or HTTP API on the host.** Rejected: it needs a shell on the host,
  which is what the customer rules out.

**Setup.**
- **A. Maintenance mode (chosen, the customer's choice).** Unconfigured means: one call that
  configures, nothing that moves.
- **B. A configuration file edited on the host.** Rejected by the customer (needs ssh).

**The CLI tool.**
- **A. A new binary crate `curvyo-connector-ctl`, binary `curvyoctl` (chosen).** It runs on the
  maker's computer (Linux, macOS, Windows) and links only the client side of `-io`.
- **B. A subcommand of `curvyo-connector-server`.** Rejected: the maker would install the
  connector program on a laptop to manage a Raspberry Pi; the server binary carries serial,
  signals and, with ADR 0070 decision 8b, `tokio`, `axum` and the relay; it is Linux first.
- **C. Only the desktop app.** Rejected as the only tool: the customer asks for a CLI, and setup
  must work before any app is paired. The app gains owner actions where the UI needs them
  (decision 7).

## Decision

1. **Two modes, chosen by one file.** `<state dir>/connector.toml` absent: **maintenance mode**.
   Present: **configured mode**. The run flags (`--serial`, `--baud`, `--fake-*`,
   `--require-local-start`, `--pair`) become **foreground mode**: a configuration held in memory
   for development, tests and demos, with today's terminal behaviour (code on stdout, Enter,
   `pair`, `unlock`); never written to disk, refused when `connector.toml` exists, never used by
   the unit file. Removing foreground mode once tests and demos use a configuration is a debt
   entry (Proposal).

2. **Maintenance mode.**
   - *On start:* the identity key is made if missing (A10, so the fingerprint exists before any
     setup) and the listener opens on `0.0.0.0:7447`. The serial port is **not opened** (no GRBL
     reset, no status poll), no relay link, no pairing code. The journal (stdout) says:
     `Maintenance mode until 14:32 UTC: waiting for curvyoctl apply-config --insecure. Key
     fingerprint: XXXX-…`; the fingerprint line is printed in every mode at every start.
   - *Reachable, without authentication:* `Hello`/`Welcome` (name = host name, software, version,
     protocol, `mode`, see 4), `ListPorts` (the serial device paths under `/dev/serial/by-id/`
     and `/dev/tty{USB,ACM}*`, names only, so the port can be chosen without a shell), and
     `ApplyConfig`. Nothing else.
   - *Impossible:* every job and control message (`SubmitJob`, `JobChunk`, `Start`, `Pause`,
     `Resume`, `Stop`, `Unlock`, later Frame, Home, jog), `Pair`, `PairSpake`, `Auth`, every
     owner call; all answer `Error { Maintenance }`. No byte goes to a serial port.
   - *Ends* with the first valid `ApplyConfig`: the connector writes `connector.toml` (temp file
     and rename), adds the sender to `clients.json` as **owner** with a fresh token, answers
     `ConfigApplied { token }`, closes every maintenance connection and switches in process to
     configured mode (controller opened per the configuration). An invalid configuration answers
     `Error { InvalidConfig }` naming the field and leaves the window as it was.
   - *Time box:* `ApplyConfig` is accepted for **30 minutes after the process starts**
     (Frage 243 A). After that it answers `Error { MaintenanceClosed }` while `Hello` and `ListPorts`
     still work; the window reopens only with a new start of the process (power cycle, or
     `systemctl restart` on the host).
   - *Source addresses:* maintenance connections are accepted only from loopback, private
     (RFC 1918, IPv6 ULA), link-local and shared (100.64.0.0/10, e.g. a tailnet) peer addresses;
     any other peer is closed after accept. A port forward from the internet therefore cannot
     claim the machine.
   - *The risk, explicitly:* during the window, **anyone on the workshop network who connects
     first becomes the owner** and can later start the laser. Talos accepts the same. Bounds:
     only an unconfigured connector, only for 30 minutes after a start, only from local
     addresses, and the maker notices because their own `apply-config` then fails with "already
     configured" (the journal names the claiming client and address). A man in the middle at
     setup is defeated only by checking the fingerprint: `curvyoctl apply-config --insecure
     --fingerprint XXXX-…` refuses a different key; without it the first key seen is pinned
     (trust on first use, as ADR 0035 §4's pairing). A one-time setup code would close the
     window to bystanders but must be read on the host's console or journal; the customer chose
     no secret (Frage 243 A) knowing this risk. *(2026-12-22: on Linux the window is also announced
     on the local network; see the amendment at the end.)*

3. **Configured mode: owners and members.** `clients.json` (format 2) gives each paired client a
   `role`, `owner` or `member`; format 1 entries read as `member`. Owner calls (decision 4)
   from a member answer `Error { OwnerRequired }`. Owners (Frage 246 A) are: the client that applied the first
   configuration, apps paired with an owner code (decision 6), and, after enrolment through the
   relay, the admins of the machine room (decision 5). Members are other paired LAN apps and the
   machine room's members. Losing one owner credential needs no reset while another owner remains.

4. **Messages** (core, protocol 0 while unreleased, additive; golden file each):

   | Request | Allowed in | Answer |
   |---|---|---|
   | `Hello` | every mode | `Welcome` + `mode: Maintenance { closes_in_s } \| Configured { owner }` |
   | `ListPorts` | maintenance, owner | `Ports { paths }` |
   | `ApplyConfig { config, client_name }` | maintenance, owner | `ConfigApplied { token: Option }` (token only from maintenance) |
   | `GetConfig` | owner | `Config { config }` |
   | `IssueCode { client_name, role }` | owner | `CodeIssued { code, expires_in_s }` |
   | `ListClients` / `RevokeClient { name }` | owner | `Clients { name, role, paired_at }` / `ClientRevoked` |
   | `GetLog { log: Jobs \| Admin, last }` | owner | `LogLines { lines }` |
   | `Reset { connector_name }` | owner | `ResetDone`, then wipe and exit (decision 8) |

   The owner's confirmation of a start is `Start { job_id }` sent by an owner while the job is
   `AwaitingLocalStart` (decision 7): no new message. `Status` in that state gains
   `requested_by: Option<String>` (the client's name). New `ErrorCode`s: `Maintenance`,
   `MaintenanceClosed`, `InvalidConfig`, `OwnerRequired`. An older connector answers a newer call
   with `UnknownType` (ADR 0035 §6), which `curvyoctl` reports as "connector too old". The first
   release that ships `curvyoctl` and the connector apart from the app freezes this as protocol 1
   (Proposal).

5. **Configuration and the owner's responsibility.** `ConnectorConfig` is a serde struct in
   `curvyo-connector-core` (module `config`, pure validation), JSON on the wire and TOML on disk
   (the workspace's `toml` in `-io`), `format = 1`, golden files for both spellings:
   `name` (shown in `Welcome`, replaces the host name), `owner` (a label such as "Marc's
   workshop": whose machine this is, shown to every client), `listen` (default `0.0.0.0:7447`),
   `[controller] kind = "grbl-serial" | "fake"` with `port`, `baud` or the fake's pace and alarm
   line. No start option (decision 7) and no relay fields until the relay slice adds them.
   *Responsibility* means: the owner is whoever holds an owner credential; the connector records
   **who** did everything. `jobs.log` lines gain the client that sent the job and the one that
   started or confirmed it; a new `admin.log` (`0600`, append only, golden) records configured
   (client, address), configuration changed, code issued (name, role, by), paired, revoked,
   unlocked, start confirmed (job, requester, owner) and reset. Both stay on the host (R-SYS-007)
   and are read by an owner with `curvyoctl jobs` and `curvyoctl audit`. *Coupling to a Curvyo
   instance* (the maker's device group on one relay, ADR 0040) is ADR 0070's enrolment with one
   change: it is started by an owner (`curvyoctl enrol <connector> --relay <url>`) instead of at
   first start, and the code and check words appear in `curvyoctl`, not on the connector's
   stdout; CPace, the label `curvyo-enrol-machine-v1`, "Add machine" in the app, the machine
   room and decision 8c (one relay per maker) are unchanged. A connector belongs to at most one
   instance; a second `enrol` is refused until `reset`. After enrolment, owners = owner tokens ∪
   the machine room's admins (the maker's devices); the management frames travel through the
   Noise channel like every other frame.

6. **LAN pairing, kept and re-triggered.** SPAKE2, the pin and the token stay byte for byte (A4
   to A8; the app changes nothing to pair). In configured mode a code exists only when an owner
   asks: `curvyoctl pair <connector> --name Laptop [--owner]` sends `IssueCode`, prints the code
   the connector returns, and the app types it as today; the code never reaches stdout or a log
   (`admin.log` records that one was issued). Ten minutes, one use, three wrong tries, as A5.

7. **Start confirmation without a terminal.** A start (ADR 0070 decision 2's list: `Start`,
   `Resume`, Frame and `0118`'s motion) from a **member** goes to `AwaitingLocalStart` and runs
   when an **owner** sends `Start` for that job: `curvyoctl confirm-start <connector>` or the
   Start button of an owner's app, on the LAN or, later, through the relay. An owner's own start
   runs at once. Foreground mode keeps Enter and `--require-local-start` as built. No
   configuration field asks for a physical press until a physical source exists (a GPIO button,
   Frage 244 B, not chosen; later if asked). **Consequence, plainly: physical presence at the laser is no longer implied by
   any confirmation.** An owner can confirm a stranger's job from another city; safety then rests
   on the owner's judgement, the accountability in `admin.log`, and the machine's own lid
   switch and emergency stop (Frage 244 A, chosen knowingly). The same rule on the LAN: a LAN app
   paired as `member` waits like a relay member (Frage 245 A); this replaces ADR 0070's "LAN clients keep the flag-only rule", whose
   reason (the code was read at the connector's own terminal) no longer holds.

8. **Reset and recovery.** `curvyoctl reset <connector> --confirm <name>` (owner only, the name
   typed as a check): a running job is stopped as on SIGTERM (C11), the whole state directory is
   deleted (configuration, identity key, clients, logs, relay files: a factory reset, so a sold
   machine keeps nothing of the old owner's), and the process exits 0. The unit's
   `Restart=on-failure` leaves it stopped: **the maintenance window opens only at the next start
   at the host** (power cycle or `systemctl start`), never on a network command. Lost every owner
   credential: physical access only, by design: `curvyo-connector-server --reset --state-dir
   <dir>` on the host (refused while a running connector holds `<state dir>/lock`, an exclusive
   lock by `std::fs::File::try_lock`), deleting the directory, or rewriting the SD card. That
   needs a keyboard and screen or a shell once; there is no reset over the network without a
   credential. A reset machine's room on the relay remains until the maker removes it in My
   devices (relay slice). Rejected: a reset window after every boot (whoever can cut the power
   could take the machine), a trigger file on the boot partition (distribution-specific; later
   if asked).

9. **systemd and the state directory.** `curvyo-connector-server/dist/curvyo-connector.service`
   (Proposal, verified in the slice on Debian and Arch): `ExecStart=/usr/bin/curvyo-connector-server
   --state-dir /var/lib/curvyo-connector`, `DynamicUser=yes`, `StateDirectory=curvyo-connector`
   (`0700`), `SupplementaryGroups=dialout` (Arch: a drop-in with `uucp`, in the guide),
   `Restart=on-failure`, `KillSignal=SIGTERM`, `TimeoutStopSec=15` (above G12's 5 s stop),
   `NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome`, `PrivateTmp`, `DevicePolicy=closed`
   with `DeviceAllow=char-ttyUSB rw` and `char-ttyACM rw`. State directory: `connector.toml`,
   `identity.pem`, `clients.json` (format 2), `jobs.log`, `admin.log`, `lock`, later `relay/`
   (ADR 0070). The command line keeps `--state-dir`, `--listen` (overridden by the file's
   `listen`), the host-side `--list-clients`, `--revoke`, `--fingerprint` (print and exit) and
   `--reset`, and foreground mode. `docs/guides/connector-service-linux.md` (new) covers
   install, unit, groups and `curvyoctl`, beside the serial guide.

10. **`curvyoctl`.** Crate `curvyo-connector-ctl` (binary, `anyhow`, AGPL-3.0-or-later with its
    `deny.toml` exception), edges `-core`, `-io` (the client side: TLS with `PinVerifier`, SPAKE2
    is not needed), `curvyo-storage-io` (the ADR 0007 credential store, keychain or passphrase
    file; heavier than the CLI needs, measured in the slice), `toml`, `dirs`; hand-parsed
    arguments like the server. Local state: `<config dir>/curvyo/curvyoctl.toml` lists connectors
    by name (address, fingerprint, connector name); each token lives in the credential store as
    `curvyoctl/<name>`, never in that file (ADR 0007 §1). Commands: `identify --insecure <addr>`,
    `apply-config [--insecure <addr> [--fingerprint F]] <connector> -f <file>`, `get-config`,
    `status`, `jobs`, `audit`, `confirm-start [job]`, `stop`, `unlock`, `pair --name N
    [--owner]`, `clients`, `revoke <name>`, `reset --confirm <name>`, `enrol --relay <url>`
    (relay slice), `version`. Every command prints plain lines; exit codes 0, 1, 2 as the server.
    The suffix `-ctl` is new (`CLAUDE.md` §6 lists `-core`, `-app`, `-io`, `-wasm`, `-server`):
    a command-line client, neither the Tauri host (`-app`) nor a program next to the machine
    (`-server`).

11. **Crates.** `curvyo-connector-core`: `config`, the messages and error codes of decision 4,
    `Status.requested_by`, the start rule taking the peer's role (ADR 0070 decision 2's "local
    start required" input, now "peer is member"). `curvyo-connector-io`: session gate by mode and
    role, `maintenance` (window clock passed in, peer address check), `admin` (owner calls),
    `config_file` (TOML), `clients` format 2, `admin_log`, `ports`. `curvyo-connector-server`:
    mode choice, lock, `--reset`, `--fingerprint`, the unit file. `curvyo-app` and the frontend:
    the owner label, "Waiting for <owner> to confirm" and Start for owners on the Connector row.
    No new external dependency (`toml`, `dirs` and the credential store are locked).

## Consequences

- The connector is set up and run without a shell: `curvyoctl` against a fresh service, then
  apps paired by owner codes. A shell is needed only to recover from lost credentials.
- **For 30 minutes after each start of an unconfigured connector, the first host on the workshop
  network that connects and applies a configuration becomes its owner** (decision 2). The
  customer chose this with Frage 243 A, with the risk described; the bounds are the time box, local
  addresses only and the offered fingerprint check.
- **Nobody needs to stand at the laser to start a job any more.** A member's job waits for an
  owner's confirmation, which can come from anywhere. Spec `0064` criterion 9's "button or key on
  the connector's host" holds only in foreground mode until a physical button exists.
- LAN apps paired as members wait for confirmation like relay members (Frage 245 A): the maker's
  own laptop should be paired with `--owner`. Apps paired in slice 2 read as members.
- Ownership is a credential, not an account: no email, no server-side identity (ADR 0004 §10).
  Lose every owner credential and the machine is set up again, as the customer said.
- One more crate and one more binary to release; the lead amends `CLAUDE.md` §6's suffix list.
- ADR 0070 decision 9's flags `--relay`, `--enrol` and `--host-relay` become configuration fields
  and `curvyoctl enrol` in the relay slice.

## Slice order (updates `specs/0064-machine-connector/adrs.md`)

- Slice 4, GRBL over serial (PR #386): unchanged.
- **Slice 5 (new), connector API, `curvyoctl` and maintenance mode:** decisions 1 to 4 and 6 to
  11; decision 5 without enrolment. Demo: install the unit on a Linux box, `curvyoctl identify`,
  `apply-config --insecure` with the fake controller (and with a real GRBL port), `pair --owner`
  and `pair` for a second app, send from the member app, `confirm-start`, `jobs`, `audit`,
  `reset`. Needs: PR #386 merged (controller fields, SIGTERM stop), a spec from the product owner
  (next free number), UX notes (Connector row; `curvyoctl` output text). Not 0096 or 0097.
- Slice 6, enrol and reach through the relay (was 5): as ADR 0070, started by `curvyoctl enrol`.
- Slice 7, share with a workspace and remote start rule C (was 6): the press at the machine is
  an owner's confirmation (decision 7).
- Later: a GPIO start button (only if asked; Frage 244 B was not chosen), EST, the web app served on the LAN, the direct
  channel of ADR 0070 decision 8c, removing foreground mode.

## Concepts this touches

- ADR 0035 §1 (config file), §3 (pinned identity kept), §4 (code issued by an owner), §6
  (messages, protocol 1 at first release), §7 (local start), §9 (logs stay local).
- ADR 0070 decisions 1 (enrolment trigger), 2 (local press = owner confirmation; LAN rule), 5
  (remote stop still needs a working path), 8 (built-in relay as config), 9 (flags).
- ADR 0040 decision 4 (pairing slot opened on an owner's request; the opener's confirm happens in
  `curvyoctl`), ADR 0007 §1 (ctl tokens in the credential store), ADR 0004 §10 (no accounts).
- ADR 0011 and `CLAUDE.md` §6 (new crate, new suffix), `deny.toml` (AGPL exception).
- Specs `0064` criteria 1, 2, 9; `0125` (Send unchanged; a member's start waits); PR #386's
  serial work (C10 groups in the unit, C11 SIGTERM); `0118` (motion from a member waits).
- `docs/technical-debt.md` (foreground mode; the open window), R-SYS-007 (no telemetry).

## Customer answers (2026-11-18)

- Frage 243 CONN-SETUP-SECRET: **A**, no secret, as Talos: 30 minutes after each start, local
  network addresses only, fingerprint check offered. Chosen with the risk of decision 2 described:
  during the window the first connecting host on the LAN becomes owner.
- Frage 244 CONN-CONFIRM: **A**, an owner confirms a member's start from anywhere; nobody has to
  stand at the laser.
- Frage 245 CONN-LAN-ROLES: **A**, one start rule on the LAN and through the relay: apps paired as
  owner start at once, others wait for an owner.
- Frage 246 CONN-OWNER: **A**, owners are the `curvyoctl` that set the connector up, apps paired as
  owner, and after enrolment the maker's Curvyo devices.
- Earlier answers stand (Frage 242): a `talosctl`-like API, no ssh, lost secrets mean setting the
  connector up again.

## Questions for the customer (as asked)

Frage 243 (CONN-SETUP-SECRET): How open is the setup window of a fresh connector?
- A: No secret, as Talos: 30 minutes after each start, local network addresses only; checking the
  key fingerprint is offered, not required.
- B: As A, plus a one-time setup code that the connector shows on its screen or in its journal;
  without it, no setup.
- C: The window opens only after a physical act at the host (a button or a file on the SD card).
- Recommendation: A. Default if unanswered: A.

Frage 244 (CONN-CONFIRM): What replaces "press Enter at the connector" when it runs as a service?
- A: A start by someone who is not an owner waits until an owner confirms it, with `curvyoctl`
  or the app, from anywhere. Nobody has to be at the laser.
- B: As A, plus a physical start button (GPIO) built now, which can be required for every start.
- C: Only owners can start; others can only send.
- Recommendation: A. Default if unanswered: A.

Frage 245 (CONN-LAN-ROLES): Does the start rule apply to apps on the local network too?
- A: Yes, one rule everywhere: apps you pair as owner start at once, others wait for an owner.
- B: No, every app paired on the local network starts like an owner, as today.
- Recommendation: A. Default if unanswered: A.

Frage 246 (CONN-OWNER): Who is the owner of a connector?
- A: The `curvyoctl` that set it up, apps you pair as owner, and after enrolment your Curvyo
  devices.
- B: Only your Curvyo devices; `curvyoctl` becomes one of your devices (and so holds your
  workspace keys).
- C: Only the `curvyoctl` that set it up; apps never manage or confirm.
- Recommendation: A. Default if unanswered: A.

## Amendment 2026-11-23: the job list (spec `0132`, slice 1)

The management messages gain the job list on the same socket, protocol 0, additive: `MoveJob`,
`RemoveJob`, `SetRunNext` and the pushed `JobList` (before a connection's first `Status`);
`JobAccepted` carries `position` and `RejectReason::ListFull` exists. The access table (decision
3) gains the list rows: a member adds jobs, removes and flags its own, never reorders; an owner
does all; in foreground mode every paired client acts as an owner. `jobs/` joins the state
directory (decision 9): `<job_id>.gcode` and `list.json`, written by one thread outside the hub's
lock, deleted by Reset. `admin.log` gains `job-removed`, `run-next-set`, `job-dropped` and
`job-list-dropped`. No new crate, no new dependency. Details: `specs/0132-connector-job-queue/adrs.md`.

## Amendment 2026-11-23: a member's Home waits (spec `0118`, slice 2a, criterion 37)

Decision 7 now covers Home as built: a **member's** `Home` is no longer refused with
`OwnerRequired` (decision 3's table row changes to "yes" for a member) but goes to
`AwaitingLocalStart` with `requested_by` and no job, and runs when an owner sends `Home`, when
`curvyoctl confirm-start` finds a waiting request without a job, or never (Stop from anyone
discards it). A second member's `Home` meanwhile is `WrongState`. `admin.log` records the
confirmation as `start-confirmed`, subject the requester, detail `Home`; `jobs.log` writes the
request as `Home: <client>`. `Jog` and `JogKeep` join the owner-only rows of the table (`JogStop`
passes). `Confirmation` in core names what ran (`Start`, `Resume`, `Home`).

## Amendment 2026-11-25: Go to point is owner-only (spec `0118`, slice 2d, Frage 380 A)

Decision 7's "`0118`'s motion waits for an owner" holds for Home and Frame; `GoToPoint` is an
owner's motion like `Jog`: a member gets `OwnerRequired`, maintenance mode `Maintenance`. There is
no `Waiting` of a member's go to point, no `Confirms` value for it and no `curvyoctl confirm-start`
case; under `--require-local-start` an owner's go to point waits for Enter as a start does. Details:
`specs/0118-machine-control/adrs.md` P11.

## Amendment 2026-11-25: restart from a line (spec `0118` slice 2e, spec `0132` slice 2)

Decision 3's table gains one owner-only row: `RestartFromLine { job_id, line }` (a member gets
`OwnerRequired`; in foreground mode every paired client acts as an owner), protocol 0, additive.
`ListEntry` carries `restart_line`, `restart_cause` and `line_approximate` on an interrupted entry,
`Progress` carries `from_line` and `entering`. `admin.log` gains `restart-from-line` (owner, job,
line), `jobs.log` the line `Restart from line <n>: <client>`; `jobs/list.json` stays format 1 with
the stop point added. A job ended by Stop, an alarm or a lost controller now also stays listed as
interrupted (Frage 390 C, customer 2026-11-25). No new crate, no new dependency. Details:
`specs/0118-machine-control/adrs.md` R1 to R11 and its implementation notes.

## Amendment 2026-12-01: shutdown, require home, log level (spec `0169`, ADR 0107)

Decision 3's table gains one owner-only row: `Shutdown { stop_running }` (a member gets
`OwnerRequired`, maintenance mode `Maintenance`, foreground mode `OwnerRequired`), protocol 0,
additive, answered `ShuttingDown`; while a running or paused job or a go to point would be stopped
and `stop_running` is false it is answered `WrongState` and nothing stops, otherwise the program
takes the SIGTERM path and exits 0, and `admin.log` gains `shutdown`. `ErrorCode::HomeRequired`
refuses a job's `Start` and `RestartFromLine` only (Home, Jog, Frame and Go to point stay allowed)
while `require_home` is set and the controller has not been homed since it was identified.
Decision 5's `connector.toml` gains `require_home`, `log_level` and `controller.homing_timeout_s`,
each additive and left out at its default; `format` stays 1 and an older connector refuses a file
with such a key, naming it. `admin.log` also gains `configured` with the address `local file`
(the desktop app's first write, `local_setup`). Details: ADR 0107 decisions 4 to 9.

## Amendment 2026-12-11: maintenance tasks (spec `zxzg-machine-maintenance`, slice 1)

Decision 3's table gains one owner-only row, `AddServiceTask`, `EditServiceTask` and
`RemoveServiceTask` (a member gets `OwnerRequired`, maintenance mode `Maintenance`, foreground mode
every paired client acts as an owner), and two rows for any paired client: `GetServiceTasks` and
`MarkServiceDone`. Protocol 1, additive; the handshake still needs equal versions. A connection that
sends `GetServiceTasks` is answered `ServiceTasks { tasks }` and gets one on every change, so an
older app never receives a message it does not know; an older connector answers `UnknownType` and
the app says "Update the connector to keep maintenance tasks". Each of the other four calls is
answered `ServiceTasks` directly (the app's one-press commands use a fresh connection that never
asked), and pushed to the connections that did. A task has an id, a name (1 to 60 characters), an
interval (0.1 to 100,000 h in tenths), a counter in seconds, the date the count began, the last
Mark done and `due`, which the connector decides. At most 32 tasks. An unknown id is the new
`ErrorCode::UnknownTask`; a name or interval that breaks the rules is `Malformed`.

Decision 9's state directory gains `service.json` (`format: 1`, 0600, written through the job
store's ordered writer on every change, on every exit from `Running` and once a minute while a job
runs; an unreadable file is kept as `service.json.damaged`, the connector starts with no tasks and
`admin.log` gets `service-dropped`). Reset deletes it with the rest, so a reset connector is a new
machine and `curvyoctl reset` says "maintenance tasks" in its line. `admin.log` gains
`service-added`, `service-edited`, `service-removed` and `service-done`; ADR x7wr adds
`machine-config-set` and `machine-config-dropped`. The counter adds the time
a job spent in `Running` (a pause, a tool-change hold, Frame, Jog, Home and Go to point count
nothing; a stop, a failure, an alarm and a lost controller count what ran). Nothing goes into the
`.curvyo` file or a record: this feature changes neither the project format nor `CONFIG_FORMAT` (3),
and the app keeps only the last known state per connector in its local storage. No new crate, no new
dependency. Details: `specs/zxzg-machine-maintenance/adrs.md` MM1 to MM7.

## Reader's note, 2026-12-01

The machine families' send slice raises `CONFIG_FORMAT` to 2. It adds the `[controller]` kinds
`hpgl-serial` (with `flow_control`) and `gpgl-usb` (with `device`), and the `grbl-serial` key
`spindle`. Format 1 files read unchanged (`specs/0159-cutting-plotter/adrs.md` PL30,
`specs/0161-cnc-output/adrs.md` CN42; ADR 0097 note of 2026-12-01). Decision 5's key list grows
by these; the rest is unchanged.

## Amendment 2026-12-12: task units and history, add-ons and hooks (specs `zxzg` slices 2 and 3, `qg91` slice 4)

Protocol stays 1 (the handshake needs equal versions); every change is a new message, an optional
field, or a field that only connections that asked for it receive, because the messages do not
refuse unknown keys and an older reader would otherwise misread a new meaning.

- **Maintenance tasks.** Every service call gains `units` (left out when false);
  `GetServiceTasks` becomes `GetServiceTasks { units }`. A connection that sent `units: true` gets
  `ServiceTasks { units: true, tasks: [], unit_tasks }` with the unit (`job-hours`,
  `spindle-hours`, `days`, `cut-metres`), the interval and counter in the unit's step and the last
  10 Mark done entries; every other connection gets the slice-1 form with Job hours tasks only.
  `AddServiceTask` and `EditServiceTask` take `unit`/`interval` without `interval_tenths` in the
  units form, so an older connector answers `Malformed`. `SubmitJob` gains `step_um` for plotter
  dialects. `service.json` gains format 2 and is written as 1 while its content fits format 1.
  Details: `specs/zxzg-machine-maintenance/adrs.md` MM8 to MM17.
  *As built for slice 2 (Job hours and Days):* a Job hours Add or Edit keeps `interval_tenths`
  (with `units: true`), so an older connector still takes it; only another unit sends
  `unit`/`interval`. The answer of every call is rendered per connection from one units-form
  snapshot. A minute timer of its own, running with or without a controller, pushes `ServiceTasks`
  when a Days count or `due` changed.
  *As built for slice 3 (Spindle hours, Cut metres):* the hub keeps `step_um` per announced job
  beside the job (never in `list.json`) and feeds one meter per started job from the controller's
  `Progress` (acknowledged lines for GRBL, written commands for HPGL and GP-GL), not from a hook
  in each controller. A Cut metres task carries `unmeasured` (left out when false) in the units
  form and in `service.json` format 2 while the last job could not be measured.
- **Add-ons.** `GetAddons` and `Addons` (members and owners; answered and pushed only to
  connections that asked), `Status.addon_failure` (only to those connections; the state stays
  `Paused`), `Resume.skip_addons` (owner only, else `OwnerRequired`). Decision 5's
  `connector.toml` gains `[[addons]]` and `CONFIG_FORMAT` 4, needed only by a file that uses it.
  The server gains `--hooks-dir` (command line only, refused inside the state directory).
  `admin.log` gains `hook`, `hook-failed` and `addon-skipped`. Maintenance and foreground mode run
  no hook; Reset does not touch hooks. Details: ADR gy9m, "As built / refined 2026-12-12".

## Reader's note, 2026-12-14

[ADR e7py](e7py-open-connector-protocol.md) (Proposed) stores each paired client's `software` and
`version` from `Hello` and returns them in `ListClients`, as information only; roles and tokens
still decide. [ADR 72h7](72h7-connector-in-its-own-repository.md) moves `curvyoctl` with the other
connector crates to `curvyo/connector`.

## Amendment 2026-12-22: maintenance mode announces itself (`specs/crx6-connector-three-ways` slice 4)

The customer answered Frage jf5e **A** ("it should announce itself, just then"). The details are in
[ADR 0112](0112-connector-advertising-and-discovery-through-avahi-with-zbus.md), "Amendment
2026-12-22", and `specs/crx6-connector-three-ways/adrs.md` C16 to C21. Decision 2 changes as follows.
- ***On start* gains an announcement.**
  - *What.* On Linux with Avahi running and a non-loopback listen, a connector in maintenance mode
    registers `_curvyo-conn._tcp` under its host name and listen port, with TXT `txtvers`, `proto`,
    `name` and `setup=open`.
  - *Until when.* The record lasts until the first valid `ApplyConfig` or the window's close,
    whichever comes first. After the close, `Hello` and `ListPorts` still answer as before, but
    nothing announces them.
  - *Off switch.* There is none in this mode (no file, so no `advertise`). The connector stays silent
    only with a loopback `--listen` or without Avahi. A `connector.toml` written by hand before the
    first start skips maintenance mode, so the mark never appears; it is silent only with
    `advertise = false`.
- ***Reachable, without authentication* is unchanged.** It is the same three messages from the same
  addresses. The announcement adds no message and no field.
- ***The risk* grows in two ways, within the same bounds.**
  - *Easier to find.* A bystander finds the unclaimed connector without a scan.
  - *A fake row.* Anyone on the link can announce a fake "not set up yet" connector. A maker who sets
    it up makes a stranger's connector theirs.
  - *The guard.* Both are guarded as before: only an unconfigured connector, 30 minutes, local
    addresses, the journal's claim line, and the fingerprint the app shows in its setup form for
    comparison with the console line.
  - *Who decided.* The customer chose the announcement (jf5e A) over the typed-address default.

## Amendment 2026-12-23: enrolment, rotation and log verification (`specs/yccg-cloud` slice d)

Additive owner calls and answers in `curvyo-connector-core` (protocol unchanged, goldens):
`Enrol{url, replace}`, `CancelEnrol`, `EnrolCode`, `EnrolCheck`, `Enrolled`, `EnrolFailed`,
`GetCloud`/`Cloud`, `Rotate`/`Rotated`, `GetLogSince`, `KeyringEntries`, `TokenRenewed`; error codes
`KeyringBehind`, `TokenExpired`; `Hello.client_name` and `keyring_heads`, `Welcome.keyring_heads`,
`log_heads`, `rotation_next`, `Peer.member`. `curvyoctl` gains `enrol --cloud <address>
[--replace]` (the flag named `--relay` in decision 10 becomes `--cloud`), `cloud`, `rotate`, `log
verify`. `Enrol`, `Reset`, `ApplyConfig`, `Shutdown` and `IssueCode` are refused on a cloud
channel (LAN or host only); `Enrol` is refused while a job is held, running or paused (decision 8's
J10 rule). `clients.json` format 3 (`issued`, `next_sha256`, `next_issued`). Details:
`specs/yccg-cloud/adrs.md`, "Slices d and e, build design (2026-12-23)".

Reconciliation of the same day (`specs/yccg-cloud/adrs.md` §d.7 A8, A11): decision 5's "a second
`enrol` is refused until `reset`" now reads "until `reset`, or with `enrol --replace`", the
explicit move to another owner that spec criterion 77 asks for (owner only, refused while a job is
held, running or paused; it rotates the LAN credentials and leaves the old machine room).
Decision 7 is the member start rule through the cloud as well: a machine room member's start
waits for an owner's `Start`, an admin of the machine room is an owner.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md) touches these decisions:
- **Configuration.** `connector.toml` format 12 holds a list of machines. An empty list is configured, not maintenance mode.
- **State directory.** What belongs to a machine is in `machines/<id>/`. Reset keeps each machine's config and tool table
  with its name; `removed/` is deleted.
- **Messages.** An owner changes a part of the configuration with `EditConfig`; `ApplyConfig` stays for a whole file.
- **`admin.log`** gains `machine-added`, `machine-renamed` and `machine-removed`.
- **Shutdown and Reset** ask every machine, after new starts are closed.

Roles, the setup window and pairing stay one per connector (Frage 555 A).
