# Plan: connector network, slices 1 and 2 (connector side), 1b and 3 (app)

Implementer, 2026-12-05. Branch `story/connector-network`. Scope: `curvyo-connector-core`
(`config`, `launch`, new `dns_sd`), `curvyo-connector-io` (`controller_link`, `tcp_link`,
`serial_link`, `avahi/`, `server`, `hub`, `admin_log`, `config_file`), `curvyo-connector-server`,
`curvyo-connector-ctl` (format on send), CI apt line, `Cargo.toml`/`deny.toml`. Not in this plan:
the Machines-tab "Network machine" pick (NT5 UI), slice 3, and the app's use of `mdns`.

Commits (each builds): 1 `grbl-tcp` with its core parts (format 3, `advertise`, `dns_sd`; the
core cannot build alone because the io `match` on `ControllerConfig` must follow), 2 advertise (slice 2).

## Tasks

Commit 1, core parts

- [x] T1 `CONFIG_FORMAT` 3, `ConnectorConfig::needed_format()`, `with_needed_format()`, `validate`
      message; every writer (`config_file::store`, `launch::apply`, ctl before it sends) applies it. (7, 9)
- [x] T2 `ControllerConfig::GrblTcp { host, port, spindle, homing_timeout_s }`, rules for `host` and
      `port`, `describe`; `serde` refuses `baud` on `grbl-tcp` and `host` on `grbl-serial`. (7, 9)
- [x] T3 top-level `advertise` (absent = true, written only when false, Frage 535 A). (21)
- [x] T4 `dns_sd`: service type, instance label cut to 63 bytes, TXT records exactly `name`,
      `proto`, `txtvers`, `name` cut to 250 bytes. (13, 19 label, ADR 0112 NS2)

Commit 1, `curvyo-connector-io` slice 1

- [x] T5 `controller_link.rs`: the loop moves out of `serial_link.rs`; `LinkStream` trait with its
      two implementations; `Endpoint`. Serial tests unchanged and green. (11, 2)
- [x] T6 `tcp_link.rs`: resolve and connect (5 s), nodelay, 10 ms read timeout, 2 s write timeout,
      EOF is loss; `Timing` gains `connect` and `write`. (3, 4, 5, 6)
- [x] T7 hub and supervisor: `ControllerChoice::Tcp`, `attach_tcp`, link name `host:port`, `baud`
      `None`, neutral notices. (1, 10)
- [x] T8 test fixture `TcpSim` (GRBL simulator behind a `TcpListener`; close, reset, silent). (1 to 6, 8)
- [x] T9 tests: Idle status (1); transcript equal to the pty run (2); close mid-job (3); reconnect
      (4); unreachable and connect timeout (5, 6); config refusals (7); Require Home, homing cap,
      job queue (8); `get-config` round trip (9); no host in the logs (10).

Commit 2, advertise (Linux)

- [x] T10 `zbus =6.6.0` (`default-rt`, `proxy`), feature `mdns`, Linux-only dependency; `deny` green. (22)
- [x] T11 `avahi/` (`mod.rs` proxies, `advertise.rs`); stub elsewhere; `admin.log` event
      `advertise-unavailable`. (12 to 19, 22)
- [x] T12 server wiring: advertise only in configured mode, not on loopback; join at shutdown;
      `curvyo-connector-server` enables `mdns`. (18, 20, 28)
- [x] T13 test bus: private `dbus-daemon`, fake Avahi through the zbus object server. (12 to 19)
- [x] T14 CI: `dbus` in the `rust-host-gate` apt line. Renovate: `zbus` crates grouped.

## Validation

`cargo nextest run --workspace -E 'package(curvyo-connector-core)'` and `...-io`, `-server`,
`-ctl`; clippy for those four; `cargo deny check`. Not the full gate (lead runs it).

## Notes (implementer)

- `advertise`: absent means on (Frage 535 A); only `false` is written and needs format 3.
- The advertiser polls Avahi's server and group state every 250 ms instead of following
  `StateChanged` signals (no stream combinator, no new crate); same rules, same stop latency.
- `launch::apply` keeps a hand-written `grbl-tcp` controller when the form names no serial port.
- Criterion 8: Require Home and the homing flow are tested over TCP; the homing timeout key reaches
  the link's `Timing` through `choice_of`; the job-list queue code is link-independent and has no
  own TCP test.

## Slices 1b and 3 (app), implementer 2026-12-05

Scope: `curvyo-connector-core` (`launch`, `dns_sd` roster), `curvyo-connector-io` (`avahi/browse`),
`curvyo-app` (`connector_discover`, `mdns` on Linux), `frontend` (`connectorLaunch`, program rows,
`InlinePickList`, Find connectors), `docs/design-system.md`. Commits: 3 slice 1b with the Announce
switch (`launch`, form, Copy form), 4 the host's browse (core roster, io browser, app commands),
5 the Find connectors list in the webview.

Commit 3, Network machine pick and Announce

- [x] T15 `LocalSettings` gains `network` and `advertise`; `apply` switches a hand-written
      `grbl-tcp` back; issues `NetworkHost`, `NetworkPort`; goldens `network_*`, `fake_silent`. (29, 30, 31, 34, 38)
- [x] T16 `connectorLaunch.ts`: controller `network`, Host/Port, paste split, causes, rows, toml
      with the format rule. Tests `acceptance_0173_network`. (29 to 34, 36, 38 to 40)
- [x] T17 Program rows: Host and Port, Announce beside Reachable only while Reachable is on, the Copy
      form's pick; design-system rows. (33 to 37, 38, 39)

Commit 4, host side of Find connectors

- [x] T18 `dns_sd::Roster`: merge browse events into the sorted list, `proto` rules. (45, 46)
- [x] T19 `avahi/browse.rs` and a fake ServiceBrowser on the test bus. (23 to 25, 43, 44, 47)
- [x] T20 `curvyo-app` `connector_discover` start, stop, read; `mdns` in the Linux target table. (23 to 27, 42)

Commit 5, the list

- [x] T21 `InlinePickList` trigger, `onClose`, outside press, changing rows. (41, 48)
- [x] T22 Find connectors button and list; the search lifetime; design-system rows. (26, 41 to 48)

Notes: the Host's refused-in-place case has its own cause "Host is invalid" (the spec lists three
causes); Port uses `inputMode="decimal"` because `EntryField` has no numeric mode.
