# ADR xw54: Connector value locks, set anywhere, lifted at the host

**Status:** Proposed 2026-12-13 (architect). It rests on the customer's answers of 2026-12-13:
- Frage 4v2s **B**: a lock is set with `curvyoctl` as an owner from any computer, or in
  `connector.toml`; lifting it needs local access to the connector's host; the app neither sets
  nor lifts one.
- Frage qdaf A (as reworked): per value, with "Lock everything".
- Frage cdqt is moot, and Frage 4n3k A applies.

The test for "local access" and the storage are the architect's choices **(Proposal)**. Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 2. Builds on [ADR fv64](fv64-machine-settings-read-and-write-through-the-connector.md);
extends [ADR 0071](0071-connector-api-ctl-and-maintenance-mode.md) (configuration, `admin.log`)
and touches [ADR 0107](0107-desktop-app-starts-a-local-connector.md) (the app's own local
connector).

## Context

A lock protects a set-up value against an owner's accident and against the app. It is not aimed
at members, who cannot write anyway. Facts that shape it:

1. The connector has one network API (TLS WebSocket, tokens). There is no local-only call. The
   session knows the peer's IP (`serve(stream, peer_ip, ..)`), but the hub does not. Relayed
   channels (ADR m3wr) have no TCP peer.
2. The app and `curvyoctl` greet alike (`software: "curvyo-app"`). The desktop app is the owner
   of a connector it starts on the same computer (ADR 0107), over loopback. So loopback alone
   would let the app lift a lock.
3. `connector.toml` is written over the network by `ApplyConfig` (owner) and on the host by the
   app's `local_setup.rs`, which never overwrites an existing file. A full `Reset` (owner,
   remote) deletes the state directory and leaves the connector stopped until it is started at
   the host (ADR 0071 decision 8).
4. The Pi service runs as `DynamicUser` with `ProtectSystem=strict` (ADR 0071 decision 9).

Options for "local access":
- **A. Same-host peer plus the `curvyoctl` client kind** (chosen). The connection counts as local
  when its peer address is loopback, or equals the address the connection arrived at (the host
  dialled its own LAN address). A peer cannot use the destination address as its source in a TCP
  handshake from another computer.
- **A'. The spec's variant: loopback only, plus a second listener on `127.0.0.1` when `listen`
  names a LAN address.** Rejected: new listening surface for nothing. The same-host rule already
  covers `curvyoctl` on the host dialling the LAN address it knows.
- **B. A Unix socket with file permissions.** Rejected: under `DynamicUser` a host user reaches
  the socket only with a group and unit changes; it adds a second transport to client and server,
  and the Windows desktop build differs. The maker sees the same behaviour as A.
- **C. A proof file in the state directory that `curvyoctl` reads.** Rejected: the directory is
  root's under `DynamicUser`, so this means `sudo` in a shell (the customer rejected shell work,
  Frage 242). The desktop app can read its sidecar's directory, so it gains nothing over A.
- **D. Lifting only by a hand edit of `connector.toml`.** Rejected: the customer asked for
  `curvyoctl settings unlock`, and the file is root's on the Pi.

## Decision

1. **Storage.** `ConnectorConfig.locks: BTreeMap<SettingKey, LockEntry>`, as the `[locks]` table
   of `connector.toml`:
   ```toml
   [locks]
   "$110" = { by = "Marc", at = "2026-12-13T14:05:00Z" }
   "$111" = {}
   ```
   - `by` and `at` are optional, so a hand-written `{}` is valid.
   - `needed_format()` returns 5 when `locks` is not empty, so `CONFIG_FORMAT` becomes 5. An older
     connector refuses the file (as `0161` criterion 104).
   - Validation: the key grammar of ADR fv64, at most 1,000 entries (Proposal).
   - When `specs/0177` is built, the table moves into each machine's section in that story's
     config format.
2. **Messages (additive, protocol 1):**
   - `LockSettings { keys: Vec<SettingKey>, all: bool }` and
     `UnlockSettings { keys: Vec<SettingKey>, all: bool }`.
   - `GetSettingsLocks`. All three are answered `SettingsLocks { locks: Vec<SettingLock>, known: u32 }`,
     with `SettingLock { key, by, at }` and `known` the number of keys in the connector's cached
     table (for "n of m locked").
   - `SettingsRead` gains `locks`.
   - `SettingResult` gains the outcome `Locked`.
   - `ErrorCode` gains `LockedAtConnector` and `UnlockLocalOnly` (and its `ALL` list).
   - `all: true` locks every key of the connector's cached table; a key a later read adds starts
     unlocked. With no cached table the answer is the existing `NotRead`, and nothing is locked.
     Unlocking with `all: true` removes every entry.
3. **The rule is pure, in core** (`settings_lock.rs`):
   `lock_change(change: Add | Remove, role, kind: ClientKind, local: bool) -> Result<(), ErrorCode>`.
   1. A member gets `OwnerRequired` (the access table, kind `Setting`).
   2. Otherwise a client of kind `App` gets `LockedAtConnector`, for adding and removing alike.
   3. Otherwise (`Ctl`) adding is taken from anywhere.
   4. Removing is taken only when `local`, else `UnlockLocalOnly`. The answer's text names the
      connector.

   Foreground mode skips the role step, as for `Motion`. `GetSettingsLocks` is any paired
   client's.
4. **Who the caller is.**
   - The client kind comes from `Hello.software`: `curvyoctl` is `Ctl`, anything else is `App`.
     ADR fv64 item 12 makes the io client say it.
   - "Local" is decided in the session: loopback (`127.0.0.0/8`, `::1` and the IPv4-mapped forms,
     reusing the helper of `maintenance.rs`), or a peer IP equal to the stream's `local_addr()` IP.
     A relayed channel is never local.
   - The session passes `Origin { kind, local }` to the hub's lock and `ApplyConfig` calls only;
     `Peer` stays as it is.
   - The spec's "`Authenticated` carries the client kind" is not needed: the connector learns the
     kind from `Hello`.
5. **Writes.** The hub splits every `WriteSettings` by `config.locks`. A locked row is answered
   `Locked` and **no byte goes to the controller** for it. This holds for every writer: the
   settings, the assistant, the test run, calibration, and slice 4c's points (their keys are
   strings).
6. **Every other writer of `connector.toml` keeps the locks.**
   - **`ApplyConfig`.** The connector compares the new `locks` with the current ones and runs
     `lock_change` on the difference: an added key needs `Ctl`, and a removed key needs `Ctl` and
     local. If the difference fails, the whole config is refused with that code and nothing is
     applied. A config with the same locks passes for any owner. `GetConfig` carries the locks, so
     a read-edit-apply round trip (the app's form included) keeps them.
   - **The desktop app's own file** (ADR 0107: `curvyo-app` `connector_local_run.rs` →
     `local_setup::update_config` → `LocalSettings::apply`). `apply` edits the existing config in
     place and must carry `locks` through unchanged; a test pins this. `provision_owner` writes
     only a fresh directory, which has no locks.
   - **A hand edit on the host** is read at the next start.
7. **Persistence and audit.**
   - In configured mode, each lock or unlock makes the connector rewrite `connector.toml` the way
     `ApplyConfig` does.
   - Foreground mode has no `connector.toml`: its locks are held in memory and lost at exit
     (Proposal). The criterion "a lock survives a restart" is tested in configured mode.
   - `admin.log` gets `settings-locked` and `settings-unlocked` lines with the client, the keys
     (or "all, n keys") and whether the caller was local.
8. **`curvyoctl`:**
   - `settings lock <key>... | --all`
   - `settings unlock <key>... | --all`
   - `settings locks`: key, name from the catalogue, by, at, and "n of m locked".

   A refused remote unlock prints: "Locks are lifted only on the connector's host: run
   `curvyoctl settings unlock` there, or edit `connector.toml`."

## Consequences

- **A lock is not a safety device**, and the docs say so. The controller's own console, a USB
  cable, a program that greets as `curvyoctl`, or a tunnel or reverse proxy on the host all get
  past it. The client kind is self-declared: it guards against the app's mistakes, not against a
  hostile program.
- A full `Reset` deletes the locks with everything else. This is accepted: the connector then
  stays stopped until it is started at the host, so lifting by reset also needs the host.
- An app older than config format 5 cannot read `GetConfig` from a connector that has locks
  (`deny_unknown_fields`), the same as with format 4's add-ons.
- Tests need no hardware. The core rule is a table test. The io tests inject a non-loopback peer
  (the `session/gate_tests.rs` pattern), and a recording controller shows zero bytes for a locked
  row.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md) carries out decision 1's last point: `[locks]` becomes `[machines.locks]`, one table per machine. `EditConfig`, the
app's way to change the setup, cannot carry locks, so it never sets or lifts one. `ApplyConfig` compares the locks machine
by machine with decision 6's rule.
