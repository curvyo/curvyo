# ADR 0112: Connector advertising and discovery on the local network through Avahi over D-Bus with `zbus`

**Status:** Proposed 2026-12-05 (architect); number to be reserved on `main` (next free after 0111;
0102 to 0104 stay the machine families'). Spec `specs/0173-connector-network` slices 2 and 3,
written against its Draft `specification.md` of 2026-12-05 and `main` at `f2f6918f`. The
dependency is the customer's decision (`zbus` on Linux, 2026-12-05). **needs-customer** only for
what leaves the machine, and both answers are in: the connector advertises by default (Frage 535,
answered A on 2026-12-05: on, an absent `advertise` key means on) and the app browses only while
the add flow is open (Frage 537, default A). Extends
[ADR 0035](0035-machine-connector-protocol.md) (discovery is a hint in front of its pairing and key
pinning, which do not change) and [ADR 0107](0107-desktop-app-starts-a-local-connector.md)
(`connector.toml` keys). No new crate, no `format_version` change.
Amended 2026-12-22 for `specs/crx6-connector-three-ways` slice 4 (Frage jf5e, answered A by the
customer): a connector in maintenance mode announces itself with TXT `setup=open`; decisions 3, 4, 5
and 6 change as stated in "Amendment 2026-12-22" at the end.

## Context

Apps find a connector today by a typed `host:port` (`specs/0064` kept discovery "for later"). The
customer wants the connector to announce itself with mDNS/DNS-SD, on Linux through Avahi over the
system D-Bus with `zbus`, other platforms later. The connector is synchronous: threads with stop
flags, `tungstenite` without an async runtime. `curvyo-app` (Tauri) runs tokio. Both already depend
on `curvyo-connector-io` (`curvyo-app` with `default-features = false`).

`zbus` 6 (6.0.0, 2026-10-16) removed the blocking API that 5.x had. What is left without tokio is
its own runtime (`zruntime`, feature `default-rt`): one per thread that calls `zbus::block_on`.

A DNS-SD service name is 1 to 15 characters (RFC 6335 §5.1). Bonjour rejects longer ones. The spec's
`_curvyo-connector._tcp` has 16 (`curvyo-connector`), so it would break the later macOS and Windows
story even if Avahi took it.

## Options

1. **`zbus` on Avahi's D-Bus API (chosen; customer's decision).** Pure Rust, MIT. Avahi owns the
   multicast socket, the probing, the conflict handling and the cache. We send three or four calls.
2. **A pure-Rust mDNS responder (`mdns-sd`).** Rejected by the customer for Linux. It would also run
   a second responder next to `avahi-daemon` on port 5353, and Avahi's own name conflict rules would
   not apply.
3. **`libavahi-client` through FFI.** Rejected: `unsafe` outside a core crate needs its own ADR
   (`CLAUDE.md` §5), and it adds a C library to the build. D-Bus is Avahi's stable public API.

## Decision

1. **Dependency.** `zbus = { version = "=6.6.0", default-features = false, features =
   ["default-rt", "proxy"] }` in the workspace `Cargo.toml`. It is pinned exactly, like `nusb`,
   because 6.1.0 shipped a Breaking group in a minor release. Renovate bumps it as its own PR.
   - **Never the `tokio` feature anywhere in the workspace.** Cargo unifies features, so one crate
     turning it on would hand the connector a runtime it does not start.
   - **New crates (7):** `zbus`, `zbus_macros`, `zbus_utils`, `zcheapstr`, `zruntime`, `endi`,
     `ordered-stream`, all MIT or MIT OR Apache-2.0. Everything else on the path (`syn` 3,
     `winnow` 1, `uuid`, `rustix`, `socket2`, `serde_repr`, `async-trait`) is already in
     `Cargo.lock` at versions that meet `zbus`'s minimums, so no locked crate is forced to move.
   - **Checked:** a scratch crate with exactly this line passes `cargo deny check licenses bans
     advisories sources` against this repo's `deny.toml` (2026-12-05). There is no tokio, no
     `async-io` and no C library.
   - **The cost** is one thread per user (advertiser, browser) that sits inside `zbus::block_on`
     for its lifetime, and about 7 crates of compile time on Linux only.
2. **Placement: no new crate.**
   - **The feature.** `curvyo-connector-io` gains a feature `mdns = ["dep:zbus"]`, with `zbus` as
     an optional dependency under `[target.'cfg(target_os = "linux")'.dependencies]`. The code
     lives in `src/avahi/` (`mod.rs` proxies and errors, `advertise.rs`, `browse.rs`), compiled
     under `cfg(all(feature = "mdns", target_os = "linux"))`. Every other build gets a stub that
     answers "not supported on this platform".
   - **Who turns it on.** `curvyo-connector-server` enables it (it advertises). `curvyo-app`
     enables it in its Linux target table (it browses). `curvyo-connector-ctl` does not.
   - **The pure parts** go in `curvyo-connector-core::dns_sd`: the service type, building and
     reading the TXT records, cutting a label to fit, and merging browse events into a list. That
     module needs no D-Bus, builds for wasm32 and is unit-tested on its own.
3. **Service.** The service type is **`_curvyo-conn._tcp`** (11 characters; Proposal, amends the
   spec's name). The instance label is the connector's `name`, cut at a character boundary to 63
   bytes (the DNS label limit). The port is the bound listen port. Interface and protocol are
   unspecified (`-1`), and the domain and host are empty (Avahi's defaults).
   **TXT** holds exactly `txtvers=1`, `proto=<PROTOCOL_VERSION>` and `name=<name>`. `name` carries
   the full name, cut at a character boundary to 250 bytes: 64 four-byte characters would
   otherwise pass the 255-byte string limit. These keys are a published interface: adding a key
   needs a spec change, and a changed meaning needs `txtvers=2`. *(2026-12-22: one key `setup=open`
   in maintenance mode only, `txtvers` stays 1; see the amendment at the end.)*
4. **Advertising (connector).**
   - **When it runs.** One thread, started only in configured mode with advertising on (the
     default: `advertise` absent or `true`; `advertise = false` turns it off) and a non-loopback
     listen address. A loopback listen (the `0169` default when "reachable" is off)
     gets one `advertise-unavailable: listening on this computer only` line and no D-Bus
     connection.
   - **Registration.** The thread connects to the system bus (the tests inject the address), then
     calls `Server.EntryGroupNew`, `EntryGroup.AddService` and `Commit`. Every call goes out with
     `NoAutoStart`, so the connector never starts a system daemon by D-Bus activation.
   - **States.** The thread follows `EntryGroup.StateChanged` and `Server.StateChanged` as Avahi's
     client rules ask. On a group `COLLISION` it calls `GetAlternativeServiceName`, then `Reset`,
     re-adds and commits (criterion 19). When the server leaves `RUNNING` it calls `Reset`, and
     when the server is back in `RUNNING` it re-adds.
   - **Failures, and Avahi going away.** A group `FAILURE`, an error, or a `NameOwnerChanged` that
     drops `org.freedesktop.Avahi` each write one `advertise-unavailable: <reason>` line to
     `admin.log`, and the thread ends. There is no retry loop (criteria 16 and 17).
   - **Exit.** On exit the thread calls `EntryGroup.Free` and closes the connection. Avahi frees
     the groups of a client whose bus connection closes, so a crash or SIGKILL of the connector
     withdraws the entry too, with goodbye packets.
   - **Shutdown.** The thread checks its stop flag between bounded waits (250 ms), as the link
     threads do. The connector joins it for at most 1 s.
   - **Changes.** `name`, `listen` and `advertise` take effect at the next start, as `listen` does
     today.
   - *2026-12-22: it also runs in maintenance mode while the window is open, and the switch out of
     maintenance mode and the window close change the record in process; see the amendment at the
     end.*
5. **Browsing (app, slice 3).**
   - **Where it runs.** Browsing happens on the host side. The browser build cannot use mDNS and
     shows no list. `curvyo-app` owns a std thread inside `zbus::block_on`, never a Tauri async
     command: `block_on` must not run on a tokio worker.
   - **How it starts.** The thread subscribes to `ItemNew`/`ItemRemove` first, then calls
     `ServiceBrowserNew` for `_curvyo-conn._tcp`. This order avoids Avahi's known race of signals
     sent before the match rule exists.
   - **What happens per item.** For each new item the thread calls `Server.ResolveService` once.
     It runs while the add flow is open and stops when the flow closes (Frage 537 A).
   - **What it hands the webview** is one plain value,
     `{ available, reason, searching, entries: [Discovered { name, address, proto, local }] }`,
     with the fixed reason words and the rules of `specs/0173-connector-network/adrs.md` NS6.
     - `name` comes from TXT, falling back to the instance label.
     - `address` is `ip:port`: IPv4 first, then a global IPv6 as `[ip]:port`. Link-local IPv6
       needs a zone id, so it is skipped (the spec puts zone ids out of scope). For a `local`
       entry it is `127.0.0.1:<port>`.
     - `proto` is the TXT value, so UX can mark a connector that is too new or too old.
     - `local` is true for this computer's own connector (resolve flags `LOCAL` or `OUR_OWN`).
     - `searching` is true until `AllForNow` or 3 s after the browse starts, whichever is first.
   - **What it never does.** Nothing is stored or paired. Choosing an entry fills the address and
     the existing pairing flow (`0064`, `0128`) takes over.
   - **No Avahi on the app's computer** (or another OS) gives
     `{ available: false, reason, searching: false, entries: [] }`, where `reason` is one of the
     fixed words of NS6 (`Avahi is not running`, `no system bus`, `not supported on this platform`,
     and the two others there).
6. **Trust.** A DNS-SD answer is unauthenticated, so anyone on the LAN can announce a fake
   connector. That leads at most to a pairing attempt that needs the code shown on the real
   connector (ADR 0035 §4), or to a key mismatch for a connector that is already paired (trust
   modes and pinning, ADR 0035 §3). The TXT records never carry a code, key, fingerprint, role, owner,
   machine detail, job or status. *(2026-12-22: except the one mark `setup=open` of a connector in
   maintenance mode, and a fake row with that mark leads to a first setup without a code; see the
   amendment at the end.)*
7. **Tests.**
   - **A private bus.** The tests start a private `dbus-daemon --session --nofork
     --print-address` in a temporary directory. A fake Avahi in the test registers
     `org.freedesktop.Avahi` on it through `zbus`'s object server, records every call and can drop
     its name or its connection. This gives real name ownership, `NameOwnerChanged` and
     `ServiceUnknown` semantics, which the criteria need.
   - **The seam is the bus address,** passed into the advertiser and the browser. There is no Rust
     trait over Avahi.
   - **CI.** `rust-host-gate` adds `dbus` to its `apt-get install` line. The tests are
     `cfg(target_os = "linux")` and fail loudly when `dbus-daemon` is missing; they never skip.
   - **Rejected test doubles.**
     - A `zbus` p2p connection has no bus and so no name ownership, so criteria 16 and 17 could
       not be shown.
     - `busd` as an in-process bus adds a dev-dependency tree (`clap`, `tracing-subscriber`,
       `quick-xml`) for the same result. It is the fallback if the CI package ever becomes a
       problem.

## Consequences

- **What the owner gets.** A connector with advertising on (the default) shows up in
  `avahi-browse -r _curvyo-conn._tcp` and, after slice 3, in the app's add flow. `advertise = false`
  keeps it off. If Avahi is missing, the connector logs one line and otherwise works exactly as
  before.
- **What appears on the network.** The LAN sees the connector's name, its port and that it is a
  Curvyo connector. Browsing tells the LAN that a Curvyo app is looking. Both are customer
  decisions (Frage 535, answered A, and Frage 537). Because the default is on, a connector that
  listens beyond this computer (Reachable on) announces from the upgrade on, including one whose
  file has no `advertise` key.
- **Stale entries.** An entry stays in the app's list after the connector's whole computer goes
  off or off the network: there is no goodbye packet, so it waits for Avahi's cache, whose PTR
  TTL is 75 minutes. Pairing to it then fails as for any unreachable address. An orderly stop, a
  crash or a SIGKILL of the connector process does withdraw the entry (decision 4).
- **Other platforms** later add a module next to `avahi/` behind their own `cfg`. The service type
  and TXT keys of decision 3 stay, which is why the service name had to fit 15 characters now.
- **ADR 0035 §9** ("sends nothing") gains one exception: a LAN announcement of the name and port,
  on by default for a connector that listens beyond this computer, and off with
  `advertise = false`. No data goes beyond the local link.

## Amendment 2026-12-22: a connector that is not set up announces itself (`specs/crx6-connector-three-ways` slice 4)

The customer answered Frage jf5e **A** on 2026-12-22 ("it should announce itself, just then"). This
replaces accepted `specs/0173` criterion 20 and extends criterion 13. Details and the rejected options
are in `specs/crx6-connector-three-ways/adrs.md` C16 to C21. There is no new crate, dependency, trait or
wire message, and `curvyo-dnssd-io` is unchanged.

- **Decision 3 (TXT).** A connector in maintenance mode adds exactly one key, `setup=open`, after the
  other three. A configured connector keeps exactly `txtvers`, `proto` and `name`. `txtvers` stays 1:
  this adds a key and changes no existing key's meaning. Readers ignore unknown keys, so an older app
  lists the row as an ordinary connector. In maintenance mode the instance label and `name` are the
  host name, as in the maintenance `Welcome` (ADR 0071 decision 2).
- **Decision 4 (when it runs).**
  - *Maintenance mode.* It also runs in maintenance mode while the setup window is open. A loopback
    listen still gets the one `advertise-unavailable` line. `advertise = false` cannot apply there,
    because there is no file. A fresh connector stays silent only with no Avahi or a loopback
    `--listen`. A `connector.toml` written by hand before the first start skips maintenance mode, so
    the record never carries the mark; that connector is silent only with `advertise = false`.
  - *Changes in process.* The record changes in process, by stopping the old entry group and starting
    a new one, never two at once:
    - At the first `ApplyConfig`, the `setup=open` record is withdrawn. The configured record starts
      at once if the applied config has `advertise` on, under its `name` and the bound port.
    - At the window's close, the record is only withdrawn.
  - *Who acts.* The connector's supervisor does this on its existing wake-ups, never under the hub's
    lock.
  - *Later changes.* All other changes of `name`, `listen` and `advertise` still take effect at the
    next start.
- **Decision 5 (browsing).** `Discovered` gains `setup_open` (`setupOpen` in the webview). A cloud's
  entry always has it `false`, and so has an entry on this computer (`local`), whose setup is the
  app's own local form. The app's row reads "<address> · not set up yet", unless the entry speaks
  another protocol, when only the version detail shows. Its pick runs Test, which sends only what Test
  connection sends; nothing is paired or stored before Test and Apply (`specs/crx6` criteria 23 to 25).
- **Decision 6 (trust).**
  - *What the record says.* TXT now carries one state bit: "this connector waits for its first
    setup". That is no key, owner, machine detail or job.
  - *The new risk.* A fake `setup=open` row no longer leads only to "a pairing attempt that needs the
    code". It leads to a first setup with trust on first use. A maker who applies there makes a
    stranger's connector theirs.
  - *The guard.* The fingerprint shown in the setup form, which the maker compares with the
    connector's console line. The fake row can carry any name, a real host name included, so the
    name is no guard. This is the same guard, and the same accepted risk, as the man in the
    middle at setup in ADR 0071 decision 2 (Frage 243 A). The mark lasts at most the 30-minute window.
- **Consequences, "What appears on the network".** A fresh connector on Linux that listens beyond
  this computer tells the link, for at most 30 minutes after its start, that it is waiting to be set
  up, under its host name.

## Note 2026-12-30: several machines (ADR r7rs, accepted 2026-12-31)

ADR [r7rs](r7rs-several-machines-on-one-connector.md): a connector still announces itself once, whatever the number of machines, and says nothing about them (Frage 554 A).
`proto` reads 2.
