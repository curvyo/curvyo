# ADRs for the connector network (GRBL over TCP, advertising, discovery)

Architect, 2026-12-05, written against the Draft `specification.md` of 2026-12-05 and `main` at
`f2f6918f`. Everything below is a **(Proposal)** unless it quotes an ADR, a criterion or a
customer answer (`zbus` on Linux, 2026-12-05). Notes NT1 to NT6 cover slice 1, which needs no
ADR: no new crate, no new dependency, no wire change. Slices 2 and 3 are
[ADR 0112](../../docs/adr/0112-connector-advertising-and-discovery-through-avahi-with-zbus.md).

Amended 2026-12-05 after Frage 535 was answered A (announcing on by default) and the UX notes' M6
and M7 were raised: NT4, NS3, NS6 and the Questions section. The ADR 0112 Status, decisions 4
and 5, and Consequences follow the same change.

## ADRs this feature depends on

- [ADR 0035](../../docs/adr/0035-machine-connector-protocol.md): the wire, pairing and pinning are
  unchanged. Discovery is only a hint in front of them. §9 "sends nothing" gains the LAN
  announcement, on by default and off with `advertise = false` (ADR 0112 Consequences).
- [ADR 0071](../../docs/adr/0071-connector-api-ctl-and-maintenance-mode.md): the `connector.toml`
  rules, `GetConfig`/`ApplyConfig` and maintenance mode. Maintenance mode advertises
  `setup=open` (criterion 20 as changed by Frage jf5e A, 2026-12-22).
- [ADR 0107](../../docs/adr/0107-desktop-app-starts-a-local-connector.md): the keys the app owns.
  Its launch settings gain the network machine (NT5).
- `specs/0127-connector-grbl-serial` (G2 to G15: identify, the loss watchdog, the retry),
  `specs/0159-cutting-plotter/adrs.md` PL30 (the `CONFIG_FORMAT` rule) and
  `specs/0161-cnc-output/adrs.md` CN5 (the virtual GRBL).
- **New:** [ADR 0112](../../docs/adr/0112-connector-advertising-and-discovery-through-avahi-with-zbus.md),
  which covers the `zbus` dependency, the `mdns` feature in `curvyo-connector-io`, the service type
  and TXT keys, the advertiser and browser threads, and the test bus.

## Slice 1: `grbl-tcp`

**NT1. The seam (criterion 11).**
- **What exists.** `serial_link.rs` already is a pure transport. The GRBL logic sits in the hub
  (`exchange`, `attach_serial`, `lose`, `open_failed`). The loop around it reads, exchanges,
  writes, and on an error tries the safety bytes once and retries.
- **The split.** The loop moves into `controller_link.rs`. That module needs no feature, so it
  builds without `serial`.
- **The two implementations.** Each transport supplies only its open step and its problem words:
  `serial_link.rs` (`serialport`, behind `serial`) and `tcp_link.rs` (std only).
- **The trait.** The opened stream is a `Box<dyn LinkStream>`, where
  `trait LinkStream: Read + Write + Send {}` has a blanket impl. Rust has no `dyn Read + Write`.
  The serial port and the TCP stream are its two implementations, so `CLAUDE.md` §5 holds.
- **The choice.** `enum Endpoint { Serial { port, baud }, Tcp { host, port } }` picks the open
  step. Another transport (Frage 534 B/C) is one more module and one more arm.
- **Rejected:**
  - A copy of the loop in `tcp_link.rs`, as `usb_link.rs` did. The safety paths (the `SAFETY`
    bytes, the retry pace, `close`) would drift apart, and criterion 3 needs them to be identical.
  - A generic `Link<S>` with an opener trait: more type machinery for a loop that turns every
    10 ms.

**NT2. TCP specifics (criteria 3 to 6).** `tcp_link.rs` does the following.
- **Resolve and connect.** It resolves `(host, port)` with `ToSocketAddrs`, then calls
  `connect_timeout` with **5 s** for the whole attempt, trying the addresses in order. Name
  resolution itself has no timeout in std. Resolution and the connect block only the link thread,
  so a shutdown waits at most the OS resolver's timeout plus 5 s for the supervisor's join. That is
  accepted and documented in the module.
- **Socket options.** It sets `set_nodelay(true)`, because `?`, `!`, `~` and `0x18` are single
  bytes and Nagle would hold a stop back. It sets a read timeout of 10 ms (the loop's turn) and a
  write timeout of **2 s**; a write timeout counts as loss.
- **EOF is loss.** A `read` that returns `Ok(0)` means the peer closed, so the TCP stream's `Read`
  maps it to `ConnectionAborted`. The shared loop treats `Ok(0)` as "no bytes yet", as a serial
  port gives it. Without this mapping a closed socket would spin until the 3 s watchdog.
- **Silent drops.** A dropped Wi-Fi link without a FIN or RST is caught by the existing loss
  watchdog: no answer to `?` for 3 s is a lost controller (`0127` G15). No TCP keepalive is needed.
- **Loss is a serial unplug.** It goes through the same `hub.lose` and `fail()`: `SAFETY` is tried
  once and the job ends Aborted with its reason. The retry follows `Timing::retry` (2 s), which
  meets criteria 4 and 5.
- **On connect.** The usual identify runs, and its soft reset stops anything a Wi-Fi bridge kept
  running.
- **Residual risk.** GRBL executes what it has buffered after any link loss, as it does after a
  USB unplug. Say so once in the settings form (UX notes).
- **No Telnet negotiation.** A bridge that sends IAC sequences fails identify with its normal
  words.

**NT3. Names, logs and the wire (criteria 9 and 10).**
- **The hub's key.** The hub knows a link by its name: the port path, or `host:port` for TCP.
- **What carries `host:port`.** `Status.detail` ("Cannot reach <host>:<port>", "… timed out after
  5 s") and `ControllerInfo.port` do. Both are what the owner already sees.
- **`baud` is `None`** for TCP. Both fields are already `Option`, so the wire is unchanged and
  older apps show the address where they show the port.
- **Neutral notices.** Terminal and journal notices use "the network machine" ("Cannot reach the
  network machine: connection refused", "Trying the network machine again every 2 s").
  `jobs.log` and `admin.log` never held the port and do not now.
- **`ListPorts`** is unchanged.

**NT4. `connector.toml` (criterion 7).**
- **The kind.** `kind = "grbl-tcp"` takes `host`, `port`, `spindle` and `homing_timeout_s` (the
  last two as in `grbl-serial`).
- **Rules for `host`.** 1 to 253 bytes, no whitespace or control character, no `:port` suffix. A
  bare IPv6 literal is allowed, and zone ids are refused.
- **`port`** is 1 to 65535. Serde's `deny_unknown_fields` already refuses `baud` on `grbl-tcp` and
  `host` on `grbl-serial`, naming the key.
- **`advertise`** is a top-level bool, read as `advertise.unwrap_or(true)`: absent means on
  (Frage 535 A, answered 2026-12-05). Writers emit the key only as `advertise = false`, when the
  maker turns announcing off. No writer emits `advertise = true`, so a file the app writes gains
  the key only for off.
  - **Existing files.** A file without the key (every file before this story, and every file the
    app wrote) announces once its listen is not loopback, that is when Reachable is on. The
    customer chose this. The PR's review guide says so, because a 0169 connector with Reachable on
    starts announcing on upgrade.
- **`CONFIG_FORMAT` goes from 2 to 3, overruling the spec's "stays 2".** The reasoning is PL30's,
  which applies unchanged:
  - Both structs are `deny_unknown_fields`, so an older connector refuses the new kind and key
    anyway. Format 3 makes that refusal read "written by a newer version" instead of "unknown
    variant".
  - Files of format 1 and 2 read unchanged.
  - **Raising the format on write.** Today only a fresh file gets `CONFIG_FORMAT` (`launch.rs`).
    `apply(existing)` and `ApplyConfig` keep the file's own `format`, so an existing file switched
    to `grbl-tcp` would still say 2. A pure `ConnectorConfig::needed_format()` in core therefore
    returns 3 for `grbl-tcp` or `advertise = false` (the key present with the value false) and 1
    or 2 otherwise. `advertise = true` does not raise it, because no writer emits that key. A
    hand-written `advertise = true` in a format 1 or 2 file is accepted by this reader; an older
    connector refuses it as an unknown key, as it would any hand-written key. Every writer sets
    `format = max(format, needed_format())`: `launch::apply`, the connector's `ApplyConfig` write,
    and `curvyoctl` before it sends.
  - **The reader stays lenient.** A hand-written `format = 2` file with `grbl-tcp` is accepted,
    because the customer prefers a result to a refusal.
  - PL30 has the same gap for `hpgl-serial`, and `needed_format()` closes it too (2 for the
    `0159` kinds).
  - Fix `validate`'s hard-coded "0 is not from 1 to 2" in the same commit.
  - **The PO amends the spec's Format section.**
- **No document change.** The document's `format_version` does not change.

**NT5. Launch settings (ADR 0107, the Network machine pick).**
- `curvyo-connector-core::launch` settings gain
  `machine: Serial { port, baud } | Network { host, port }`. `apply` writes `grbl-serial` or
  `grbl-tcp`.
- The UX notes decide the form. The webview still names settings only, never a path.

**NT6. Tests (criteria 1 to 8).**
- **The fixture.** A test helper serves the GRBL simulator (`tests/common/grbl_sim`, the one the
  pty tests use) on a `TcpListener` bound to `127.0.0.1:0`. The same helper can close, reset or go
  silent on cue.
- **Criterion 2.** Run the same scripted session (job, Home, jog, frame) once over the pty and once
  over the socket. The bytes the simulator received are compared as a golden transcript, and so is
  the progress the client saw.
- **Criteria 3 to 6** use the helper's close, reset and silent modes, and an unrouted address
  (`192.0.2.1`, TEST-NET-1) for the connect timeout. The 5 s connect and 2 s write timeouts live in
  `Timing` next to `retry`, so the tests shorten them as the serial tests shorten the others. No
  test runs 10 s or more.
- **Criterion 8** reuses `grbl_homing_cap.rs`, `grbl_pause_homing.rs` and the `0132` job list
  tests with the TCP endpoint.

## Slices 2 and 3

These follow ADR 0112. The points the PO must take into the spec:

**NS1. The service type becomes `_curvyo-conn._tcp`, amending the spec's name** (Service section,
slice line and criterion 12). DNS-SD service names are at most 15 characters (RFC 6335 §5.1) and
Bonjour enforces this. `curvyo-connector` has 16 characters, so it would break the later
macOS and Windows story.

**NS2. Instance label and TXT.** The instance label is the `name` cut to 63 bytes. TXT `name` is
cut to 250 bytes. Both cuts happen at a character boundary and are unit-tested in
`curvyo-connector-core::dns_sd`.

**NS3. A loopback listen does not advertise.** With advertising on (absent, the default, or
`advertise = true`) and `listen` on
`127.0.0.1` or `::1` (the `0169` default without "reachable"), the connector writes one
`advertise-unavailable: listening on this computer only` line and opens no D-Bus connection. This
adds a criterion (Proposal, default).

**NS4. Criterion 24 ("leaves within 10 s")** holds for an orderly stop, a crash and a SIGKILL of
the connector: Avahi frees a closed client's groups and sends goodbye packets. It does not hold
when the connector's whole computer goes off or off the network. That entry stays until Avahi's
cache drops it (PTR TTL 75 minutes), and pairing to it fails as for any unreachable address. The
PO words the criterion so (Proposal).

**NS5. No D-Bus activation.** The calls carry `NoAutoStart`, so advertising (on by default) never starts a
stopped `avahi-daemon`. Criterion 16's "no Avahi name owner" therefore means "not running",
whatever systemd could activate.

**NS6. Slice 3 data (host shape, M6).**
- The app's host side (`curvyo-app/src/connector_discover.rs`, one std thread) returns
  `{ available: bool, reason: string | null, searching: bool, entries: [Discovered { name, address, proto, local }] }`.
  The webview polls it every 500 ms (UX NW10). ADR 0112 decision 5 holds the same definition.
- `address` is the `ip:port` that fills the existing address field.
- **`searching`** (Proposal, the UX's first option; the fallback is dropped). It is true from the
  start of a browse until Avahi's `AllForNow` on the `ServiceBrowser`, or 3 s after the start,
  whichever comes first. The 3 s timer covers an Avahi that never sends `AllForNow`. It is false
  when the search is stopped or `available` is false.
- **`local`** (NW13). It is true when the resolve flags carry `AVAHI_LOOKUP_RESULT_LOCAL` or
  `AVAHI_LOOKUP_RESULT_OUR_OWN`. For such an entry the host sets `address` to `127.0.0.1:<port>`,
  with the port Avahi resolved, so a pick keeps the Start form (0169's "one port, two places").
  The app's own connector listens on `0.0.0.0` (Reachable on) or `127.0.0.1` (`launch::apply`),
  so the loopback address reaches it. A hand-written connector on this computer that listens on
  one LAN address only is not reached that way; its pick then fails with the normal unreachable
  words. Accepted.
- **Fixed reason words.** With `available: false`, `reason` is exactly one of these, and `entries`
  is empty. Each is the `Display` text of one variant of the `avahi` error enum in
  `curvyo-connector-io/src/avahi/mod.rs`, passed through unchanged, so a test compares the string.
  The webview shows it as given.

  | Variant | Words | When |
  |---|---|---|
  | `NoSystemBus` | `no system bus` | the system bus cannot be reached |
  | `AvahiNotRunning` | `Avahi is not running` | no `org.freedesktop.Avahi` name owner (no activation, NS5) |
  | `AvahiStopped` | `Avahi stopped during the search` | the name owner drops while the search is open |
  | `SearchFailed` | `Avahi could not start the search` | any other D-Bus error on the browse |
  | `NotOnThisPlatform` | `not supported on this platform` | the stub on macOS, Windows and other builds |

- The UX notes decide between polling and an event, following the existing status watcher.
- Browsing runs only while the add flow is open (Frage 537 A).

**NS7. CI.** `rust-host-gate` adds `dbus` to its apt line, so the private-bus tests run on
`ubuntu-latest` (ADR 0112 decision 7).

## Questions for the customer

**Frage 535 (CONNECTOR-ADVERTISE): answered A, 2026-12-05.** Announcing is on by default. An
absent `advertise` key means on, and the switch writes `advertise = false` only when off. NT4
(format 3 only for the key present with `false`), NS3 and ADR 0112 decisions 4 and 5 follow it.
No question is open on this point.

**Frage 537 (CONNECTOR-BROWSE): When does the app ask the network for connectors?**
- A: Only while the add-connector flow is open. While open, it asks the LAN "which Curvyo
  connectors are here?", which also tells the LAN that a Curvyo app is looking.
- B: Whenever the desktop app runs on Linux, so the list is ready at once.
- C: Never by itself; a "Search" button in the add flow starts the search.
- Recommendation: A. Default if unanswered: A.
