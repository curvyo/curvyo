# ADR 7xv5: No unencrypted data on the network; loopback is the only plain hop

**Status:** Proposed 2026-12-09 (architect), written for the customer's rule of 2026-12-09.
Workspace-wide: it binds every crate and the frontend, not only `specs/yccg-cloud`. The rule is the
customer's decision; nothing in this ADR is open for the customer any more (`needs-customer`
cleared 2026-12-09). **Frage 4vp1** (CLOUD-PROXY-HOP), **Frage xznn** (CONNECTOR-GRBL-TCP-PLAIN) and
the discovery announcements (exception X2) were answered or confirmed on 2026-12-09, see decisions
5 to 8. Requirement: R-SYS-015. Normative text with the audit of every network
path: [security document §12](../security/cloud-cryptography-and-data.md#12-transport-encryption-rule-normative).
Amends, by notes on acceptance: [ADR 49wc](49wc-cloud-plain-http-behind-a-proxy-and-discovery.md)
decisions 1, 2, 5, 6 and 10; [ADR 0031](0031-sync-engine-relay-protocol-and-transport.md)
decisions 2 and 11 (plain `ws://` on the LAN, default listen `0.0.0.0:8787`);
[ADR 0070](0070-connector-through-the-relay.md) decision 8b (built-in relay on a plain LAN
address); [ADR m3wr](m3wr-connector-through-the-cloud-owner-binding-and-hardening.md) decision 2;
`specs/0092` UX notes §2.1 (a bare `host:port` means `ws://`). No new crate, no new dependency.
Amended 2026-12-22 (decision 8, Frage jf5e A of `specs/crx6-connector-three-ways`): a connector in
maintenance mode adds TXT `setup=open`; see "Amendment 2026-12-22" at the end.

## Customer's rule, 2026-12-09

His words, translated, capitals his: **no unencrypted data on the network, whether internet or
local; as soon as it leaves the machine's network interface it must be fully encrypted.**
Transport encryption is meant, not only end-to-end sealed content. It overturns the part of ADR
49wc that lets the desktop app use a cloud over plain `ws://` on the LAN.

## Context

Content is sealed end to end already (security document §2 to §4), but a plain link still carries
room ids, keyrings, envelope headers, sizes, pairing slots, and with accounts session cookies,
bearer tokens, relay tickets and OpenID codes (security document §6). The audit of every network
path (security document §12.4) found five plain paths: the relay socket on a LAN address (desktop
app, connector link, built-in relay of ADR 0070 decision 8b, all on `ws://`), the server's default
listen on `0.0.0.0`, the proxy-to-server hop, the connector's `grbl-tcp` controller link
(`curvyo-connector-io/src/tcp_link.rs`, Frage 534 A of `specs/0173`) and the DNS-SD announcements.
Everything else is TLS already or stays on loopback.

### Options

**A. One textual loopback rule in the clients, a loopback default listen in the server, a declared
exception list** (chosen). Checkable at the one place an address is turned into a socket.
**B. Trust the network ("a LAN is private").** Rejected: it is what the rule forbids.
**C. Encrypt every plain path ourselves** (TLS in the server, a TLS bridge for controllers).
Rejected for this ADR: the server's TLS was Frage 4vp1 B, declined by the customer (decision 6); a controller firmware that cannot speak
TLS cannot be fixed by us (Frage xznn, decided: documented exception, decision 7).

## Decision

1. **The rule.** Every byte Curvyo sends to an address that is not loopback goes inside TLS (1.2 or
   1.3, certificate checked against the OS roots or a pinned key) or inside an equivalent
   authenticated encryption Curvyo runs end to end (none today besides TLS). Plain `ws://` and
   `http://` are allowed only to loopback. The exceptions are exactly X1 to X5 of the security
   document §12.3; a new one needs an ADR and the customer.
2. **Loopback, exactly.** A URL's host, lower-cased and with IPv6 brackets removed, is loopback when
   (a) it parses as `std::net::IpAddr` and `is_loopback()` holds (IPv4 `127.0.0.0/8` in four
   decimal parts, IPv6 `::1` in any spelling `Ipv6Addr` accepts), or (b) it equals `localhost`.
   Nothing else: not `0.0.0.0`, `::`, `*.localhost`, `localhost.`, IPv4-mapped `::ffff:127.0.0.1`,
   shorthand such as `127.1`, the host's own name or LAN address, link-local addresses. The check
   is textual: no name is resolved to decide it.
3. **Clients.** One function, `curvyo-sync-core::server_address::check_encrypted(address) ->
   Result<(), PlainAddress>`, with its wasm binding for the frontend; every Curvyo client calls
   it before any byte, a DNS lookup included:
   - on input: a typed server address, an invite link, a pairing start, a backup or recovery
     restore, an address taken from `/.well-known/curvyo-cloud` or from discovery, the connector's
     `--relay` and its configuration;
   - at each socket open: the frontend opens relay sockets only through one helper
     (`openRelaySocket`; today five `new WebSocket` sites in `useDevices.ts`, `useCollaboration.ts`
     (two), `backgroundWorkspace.ts`, `keyBackup.ts`); a source guard test fails on a
     `new WebSocket(` elsewhere (`perfProbe.ts`, dev-only, calls the check too); the connector
     checks at start and refuses with exit code 2.
   The refusal text, exactly: **"Not encrypted: Curvyo uses ws:// and http:// only on this
   computer (localhost). Use the server's wss:// address."** `normalize_server_address` reads a
   bare `host:port` as `wss://` unless the host is loopback (then `ws://`). Connections that are
   TLS by construction keep their own checks: the connector client and `curvyoctl` (TLS 1.3,
   pinned key), the library transport (`https` only, `curvyo-storage-io/src/http.rs`), the model
   download (`https://models.curvyo.org`, compiled in), the server's OpenID calls (`https`;
   an `http` issuer only on loopback, ADR k68q decision 2). The desktop webview's CSP narrows
   `connect-src ws:` to `ws://localhost:* ws://127.0.0.1:* ws://[::1]:*` as a second fence
   **(Proposal; the implementer confirms WebKitGTK, WebView2 and WKWebView honour host sources
   with a wildcard port)**.
4. **Migration of stored plain addresses** (changes accepted behaviour of `0092` and `0096`: plain
   `ws://` on the LAN for the desktop app). After the update a stored `ws://` address that is not
   loopback is never dialled: in `devices/group.json`, a workspace's `.curvyo-workspace/share.json`,
   the browser's `curvyo.share-server`, the server field inside a passkey or recovery backup record,
   an invite link. My devices and each affected workspace show "Not encrypted: this server's
   address must change" with **Change address…**: the maker enters the cloud's `wss://` address
   once and, **after the same-cloud check below**, the app rewrites the server field of the device
   group and of every workspace that named the same old address; rooms, keys and members stay (room
   ids and keys are not bound to the address; only a pairing in progress and a channel's Noise
   prologue are, and neither outlives the change). An invite link with a plain address is refused with the text above and "Ask for a
   new invite." A restore with a plain address asks for the `wss://` address before it connects.
   A device being restored holds no keyring yet, so the room probe below cannot run for it. Its
   proof is a second read of the passkey's backup record at the typed server: the restore goes on
   only if that server returns a record this passkey opens and the record names the same room id.
   This is weaker than the probe: it shows that the server holds this passkey's backup record for
   that room, not that it holds the room's keyring or still lists the device (tester finding,
   2026-12-09). It is accepted because a read creates nothing on the server, a joiner never sends a
   genesis, and a forged record does not open; a server without the record, or with a record naming
   another room, changes nothing on the device (`acceptance_yccg_a0_probe_tester.rs`
   `c128_restore_*`).
   The app does not find the new address by itself: reading `/.well-known` over `http://<LAN
   address>` would be the forbidden plain request. The operator's side is the server's (decision 5)
   plus a TLS proxy and `public_url`; the guide's upgrade note lists both sides.

   **Same-cloud check (decided 2026-12-09, architect; a0 stays on protocol 3, no relay or server
   change).** A typo or another server must not take a room as new: a valid genesis creates a room
   (`curvyo-sync-core/src/relay/admission.rs:141-149`) and the group would split. So once the typed
   address passes `check_encrypted` and **before anything is written**, the app runs one *room probe*
   on the new `wss://` address: a member-only handshake that cannot create a room.
   - *What protocol 3 answers today* to a client that says Hello for room R and proves the identity
     of a current member (`admission::hello`, `proof`): a server that holds R admits it at once
     (`admission.rs:96-100`) with `Welcome{head_seq, snapshot_seq}`, then every keyring entry of R,
     then the records after the client's cursor, the peers, and a `Pong` for a `Ping`
     (`relay/room.rs:158-209`, `:279`). A server that does not hold R sends **nothing** after the
     `Proof`: the connection waits in `Stage::Proven` for a genesis or a claim
     (`admission.rs:93-95`), so a client that stops there sees silence. The member client's next
     frame is its `Ping` (`client/inbound.rs:152-156`, criterion 27); in `Proven` any frame that is
     not a `Keyring` draws `Refused{NotAMember}` and a close (`admission.rs:131-133`; `Removed` only
     if the server holds R and removed this identity, `:105-107`, `:123-130`). It is **never treated
     as a genesis**: a room is created only by a `Keyring` frame with a valid genesis for R, which a
     member never sends. `NotAMember` does not tell "no room" from "room, but you are not listed";
     both mean "this server does not hold your devices", which is all the maker needs (criterion 8
     forbids more for strangers). A host that is not a Curvyo relay never sends the `Challenge`
     (no WebSocket upgrade, `curvyo-sync-server/src/server.rs:209-215`, or silence).
   - *The check.* The probe sends `Hello{protocol: PROTOCOL_VERSION, room: R, since_seq: u64::MAX,
     identity}` (a cursor past any head: no snapshot and no record is sent, `room.rs:171-190`;
     **(Proposal)** the implementer confirms by a test against the relay), answers the `Challenge`
     with the `Proof` and a `Ping`, and sends **nothing else, ever**: no `Keyring`, `Push`,
     `Snapshot` or claim frame (a type-level guarantee: the probe has no way to encode them). It
     decides at the `Pong`: **same cloud** iff it saw `Welcome` and, among the `Keyring` frames
     before it, an entry whose hash equals the hash of the genesis entry of the keyring the device
     stores for R. Then it closes the socket (1000) and the rewrite goes ahead. `Refused{NotAMember}`,
     silence for 30 s, a refusal `Protocol`, a TLS failure or a missing `Challenge` all end with
     nothing written and the texts of `specs/yccg-cloud/ux-notes.md` §3.3; `Refused{Removed}` means
     the server holds R and removed this device: nothing is rewritten (a removed device has no group
     to rewrite). Soundness: only a server that holds R's keyring with this device listed answers
     `Welcome`, the entries are signed by members and another server cannot make them up, and the
     probe's only effect on a server that holds R is a brief `Peer` entry.
   - *Which room.* The device group's room; from a workspace notice whose address the group does not
     use, the first workspace room in "Used by" for which the device stores a keyring. One proven
     room proves the cloud: the rewrite then covers the group and every workspace of "Used by", and
     a workspace room the cloud lacks behaves there as on any cloud (a member session is refused
     `NotAMember`, a share not yet uploaded creates its room on the right cloud). When no room in
     "Used by" has a stored keyring (nothing was ever uploaded, nothing can split) the rewrite
     needs no probe **(Proposal)**.
   - *Why no protocol change.* The admitted-member answer (`Welcome` plus the keyring) and the
     refusal of a non-member exist in protocol 3 and are enough. The probe lives in
     `curvyo-sync-core::client` (sans-I/O, wasm binding in `curvyo-editor-wasm`); its socket is
     opened through `openRelaySocket`, after `check_encrypted`. After the protocol 4 bump (a1) it
     sends the current version and falls back to 3 on `Refused{protocol}` like the session (plan
     A6); a cloud that later requires a ticket (slice b) makes the probe follow the session's
     handshake in that slice. Rejected: a new `Probe` frame or "do you hold R" question (a new
     answer for strangers against criterion 8, and a protocol bump before a1); "refuse the rewrite
     unless every room is found" (one deleted workspace room would block the migration for good, and
     every room is another connection); a full `ClientSession` as the probe (after the `Pong` it
     resends its own unconfirmed keyring entries, a write, `client/inbound.rs:71-90`); rewriting
     first and checking afterwards (the first reconnect of a share not yet uploaded would already
     have created the room).
5. **The server** (`curvyo-sync-server`, ADR 49wc decision 1 amended).
   - `listen` defaults to `127.0.0.1:8787` (was `0.0.0.0:8787`, `config.rs` `DEFAULT_LISTEN`)
     when nothing is configured.
   - **An explicitly configured listen address is used as it is**, loopback or not (`0.0.0.0` and
     `[::]` included), whether it comes from the flag, the environment variable or the config file:
     no start refusal, no exit code 2, no extra setting, no warning at every start (customer,
     2026-12-09, decision 6). Setting the address is the operator's deliberate statement; the server
     speaks plain HTTP and the operator is responsible for encrypting the hop from the proxy or
     ingress to it (exception X5). The same rule applies to `metrics.listen` (ADR rz9m decision 5).
   - Containers: in compose the proxy shares the server's network namespace (`network_mode:
     "service:cloud"`) and the server keeps `127.0.0.1`; in Kubernetes a TLS sidecar in the same
     pod (containers of a pod share one loopback, sketch in §12.5 of the security document), or a
     mesh with mTLS or an encrypted cluster network with an explicit non-loopback `listen`.
     **(Proposal)** The image bakes in no non-loopback default (a process in a container must
     listen on a non-loopback address to be reachable from outside, so the image's start command
     keeps the code default); the compose and Kubernetes examples set `listen` explicitly, so the
     operator's manifest carries the deliberate statement.
   - Discovery announces only a cloud with a `public_url` and announces that URL (ADR 49wc
     decision 10 amended), never the plain port.
6. **Frage 4vp1 (CLOUD-PROXY-HOP): How is the hop from the proxy or ingress to the server
   encrypted? Decided 2026-12-09: a variant of A, the operator's responsibility.** The hop is plain
   HTTP by Frage eypw A and in Kubernetes it crosses nodes. Options as considered:
   - **A** (recommended): the server stays HTTP only. The hop stays on loopback (a proxy in the
     same network namespace, a TLS sidecar in the same pod); or the operator declares a mesh with
     mTLS (Linkerd, Istio) or an encrypted CNI (Cilium or Calico with WireGuard), which we
     document and cannot check. As proposed, the server would have enforced the loopback layout by
     refusing a non-loopback listen unless `hop_encrypted_externally = true` was set.
   - **B**: as A, and the server can also serve TLS from a certificate and key file the operator
     mounts (`tls.cert_file`, `tls.key_file`; no authority, no ACME, no EST of ours; files only,
     re-read on change) so an ingress re-encrypts straight to the server. Cost: `tokio-rustls`
     new in `Cargo.lock` (MIT OR Apache-2.0; `rustls` is locked), a second listener mode, certificate
     reload, about 400 lines; it reopens the door the customer closed with eypw. **Declined.**
   - **Chosen (customer, 2026-12-09, a variant of A):** the server stays HTTP only (no TLS listener
     on mounted files). **When nothing is configured, the bind is `127.0.0.1:8787`; an address the
     operator sets on purpose, loopback or not, is simply used: no start refusal, no exit code 2,
     no `hop_encrypted_externally` key, no warning at every start.** The same holds for the metrics
     listen address. Encrypting the hop from proxy or ingress to the server is then the operator's
     responsibility, and the guide says so in plain words: same host or pod, a sidecar, a mesh with
     mTLS or an encrypted cluster network.
   - The customer's words, translated: "I would do it so that when nothing is configured the bind
     is on 127.0.0.1, and when somebody deliberately binds to an address or network, that counts as
     explicit and deliberate enough and we simply do the listen." Earlier the same day he had noticed
     that with an ingress on another node the hop would leave the node unencrypted, and that this is
     the admin's responsibility.
   - Why this is acceptable under the rule: the exception is stated, not hidden (X5), the default
     is the safe one, and a refusal could not tell a mesh from an open network anyway. What an
     observer on such a hop sees is listed in the security document §6 and §12.3 X5.
7. **Frage xznn (CONNECTOR-GRBL-TCP-PLAIN): What happens to the plaintext `grbl-tcp` controller
   link? Decided 2026-12-09: a variant of A, documentation only.** Facts: `tcp_link.rs` sends the
   whole job text (the design's geometry, power and speed), the controller's status and `$$`
   settings in clear to `host:port` (Frage 534 A, 2026-12-05). GRBL network firmware (ESP32
   boards, the Ortur Laser Master 3's Wi-Fi module) speaks no TLS and asks no password: any device
   on that network can read the stream and also drive the machine directly, with or without
   Curvyo. The Ortur, the only machine the customer can test, is reachable over Wi-Fi only
   (`specs/0173`). Wi-Fi WPA2/WPA3 encrypts the radio hop, not the wired side of the access point.
   Options as considered:
   - **A** (original wording): the one documented exception X4, but a `grbl-tcp` controller opens
     only with `plain_network = true` (config format 4), a confirm in the app and a warning at
     every start; existing configurations stop connecting until the key is set.
   - **B**: `grbl-tcp` is refused until a secured transport exists; the customer's Ortur is then
     unusable through Curvyo.
   - **C**: allowed only to a loopback address (an operator's tunnel to a bridge at the machine)
     or to a link-local address. The connector sees only an address: it cannot check that a link
     is "directly attached" or that nobody else is on it.
   - **Chosen (customer, 2026-12-09, a variant of A):** the plaintext link stays a documented
     exception (X4) to R-SYS-015 and the connector keeps connecting exactly as today: **no
     `plain_network` key, no config format 4, no confirm step, no start refusal; existing setups
     keep working unchanged.** What is added is documentation only: a clearly visible warning in
     the `README.md` and in the connector guides (and the guide that documents `grbl-tcp`) saying
     in plain words that the controller firmware (for example an Ortur over Wi-Fi) has no TLS and
     no password; that anyone on the same network as the controller can drive the laser directly,
     with or without Curvyo; that the connector connects to it without complaint; that the link
     between connector and controller is unencrypted; and the recommended setup: put the
     controller on its own isolated network (for example a Raspberry Pi as the access point for
     the machine, running the connector, reachable for the apps over the LAN through the
     connector's TLS).
   - The customer's reasoning, translated: "yes and no: the Ortur is a catastrophe; my solution
     is a Raspberry Pi as access point for the Ortur with the connector reachable over LAN, but
     that is only my setup and other users have other setups; built like that the laser cutter
     can be written to from anywhere, and our connector connects without complaining; a good
     point for a warning in the README."
8. **Discovery announcements (exception X2, confirmed by the customer on 2026-12-09: "yes,
   discovery is plaintext").** DNS-SD over
   multicast DNS cannot be encrypted: every receiver must read it without a key. Curvyo announces
   in clear the service type (`_curvyo-conn._tcp`, `_curvyo-cloud._tcp`), the instance name, port
   and TXT `txtvers`, `proto`, `name` (the maker's name for the connector or cloud, default the
   host name), and for a cloud `url` (its public URL); Avahi publishes the host name and its
   addresses anyway. No user, document, job, key, token or machine state. Judgement: addressing
   metadata of the same class as the ARP, DHCP and DNS traffic every host sends, not data in the
   rule's sense; the residual is a name the maker chose. Frage 535 A stands. *(2026-12-22: plus
   TXT `setup=open` for a connector in maintenance mode; see the amendment at the end.)*

## Consequences

- A cloud without a TLS proxy and `public_url` is usable only on its own computer (desktop app or
  browser at `localhost`); "with one computer you do not need one" (customer, 2026-12-09) and a
  stand-alone connector is reached directly over its pinned TLS listener (ADR 0035, 0070 8a).
- ADR 0070 decision 8b (the connector's built-in relay on a plain LAN address) is not built in this
  epic; it returns with the connector's TLS programme (EST, ADR 0035), a later story.
- Every maker with a LAN relay changes its address once (decision 4), after a same-cloud probe that
  cannot create a room on a wrong server; nothing of a room is lost.
- The server's default is the safe one (loopback); an address the operator sets is used and the
  hop's encryption is then the operator's responsibility (exception X5), stated in the guide. The
  clients enforce the rule in one function with a source guard.
- Open: nothing. Answered 2026-12-09: Frage 4vp1 (the operator's responsibility), Frage xznn
  (documentation only), exception X2 (confirmed).

## Notes 2026-12-11 (`yccg-cloud` PR a1, architect review)

- Decision 4: The room probe sends `PROBE_PROTOCOL_VERSION` = 3, not `PROTOCOL_VERSION`: its three frames are protocol 3's, and a sans-I/O probe cannot reconnect itself.

## Amendment 2026-12-22: the setup mark in a connector's announcement (decision 8, X2)

The customer answered Frage jf5e **A** on 2026-12-22 (`specs/crx6-connector-three-ways` slice 4): a
connector in maintenance mode announces itself so Find connectors can list it as "not set up yet".
- **What is added.** Decision 8's in-clear list gains one TXT key, `setup=open`. A connector carries
  it only in maintenance mode (no `connector.toml`) and only while its 30-minute setup window is
  open. In that mode its `name` is the host name.
- **What is reworded.** "No ... machine state" now reads "no machine state except this one mark".
  The mark says only that the connector waits for its first setup.
- **Judgement.** This is addressing metadata of the same class as the rest of X2. It says who answers
  at this port and whether they are set up. It names no person, document, job, key, token, serial
  port or controller. Every peer on the link could already learn it by connecting:
  - `Hello` answers without authentication in maintenance mode (ADR 0071 decision 2);
  - the TLS key is presented to anyone.

  The setup risk this makes easier to reach is ADR 0071's, with the same guards; see ADR 0112,
  "Amendment 2026-12-22", decision 6.
- **Unchanged.** Nothing else in X2 changes.
