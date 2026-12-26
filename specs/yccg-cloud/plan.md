# Plan: Curvyo cloud (slices a to e)

Implementer, planning only, on `story/cloud`. Third version, 2026-12-09, reworked after the
customer's answers of that day: Frage eypw A (the server speaks plain HTTP, TLS is the proxy's), the
transport rule R-SYS-015 (ADR 7xv5), criterion 124 decided, criteria 125 to 132 new. Written against
`specification.md` (criteria 1 to 132; 18, 19, 20 withdrawn, 27 replaced; 124 an ordinary decided
criterion), `adrs.md` with its list of invalidated plan tasks, the ADRs 1zr0, 49wc, 7xv5, k68q, zway,
17n3, m3wr, rz9m, the security document (§12 normative) and `findings.md`, and against the code at
`05b3f8b92`. Nothing is built. Slice a is planned in full; b to e at task level, each with its own
detailed pass when it starts (the code will have moved). **(Proposal)** marks my own choices. There is
no "if B" branch for a local certificate authority any more (eypw A). No customer question is open: Frage 4vp1 was answered on 2026-12-09 (a variant of A: default bind
`127.0.0.1:8787`, an explicit address is used without refusal or key, the hop's encryption is the
operator's responsibility; B declined), as were Frage xznn and exception X2 (below). Since the second version: a new first PR **a0** carries the transport rule; the data
directory format moves one step per layout change (a1 writes a marker only; `tombstones/` is format 2 in a4); the connector's signal handling
(124) and the `grbl-tcp` warning documentation (132, D1i) are tasks; the proxy examples keep the hop on loopback (the proxy in
the server's network namespace, a TLS sidecar in the pod) and set the listen address explicitly.

Rule for every task: the failing test first (unit in `-core`, then relay or server integration, then
frontend, then the tester's acceptance test from the spec); a task is done when its criteria are
covered by a test and the affected-crate tests pass. The full gate (CLAUDE.md §7) runs once before
each push. Every PR is tryable end to end; everything else is commits on the same branch.

## Gates before building (not tasks)

- G-ADR: 1zr0, 49wc, 7xv5, 17n3, rz9m, m3wr accepted by the architect before the slice that needs
  them (7xv5 before a0); k68q, zway and 17n3 are settled by the customer's answers, 49wc by Frage eypw
  A (2026-12-09). Under 7xv5 nothing stays open for the customer: **Frage 4vp1**
  is answered (2026-12-09, a variant of A: no refusal, no `hop_encrypted_externally`, the hop is the
  operator's responsibility; W4b, E1b and R7 build to it). **Frage xznn** is answered (2026-12-09: the plaintext `grbl-tcp` link stays a documented
  exception, documentation only, D1i) and exception X2 is confirmed (discovery in clear, N2). The "amends on acceptance" notes
  (ADRs 0004, 0007, 0031 decisions 2 and 11, 0035, 0037, 0040, 0062, 0070 decision 8b) are written in
  the PR of the slice that first depends on them; the 0031 and 0070 notes in a0.
- G-UX: `ux-notes.md` before the UI tasks: A-UI (R5, W3, N3, N4, Q5), B-UI (b), C-UI (c), D-UI (d).
  Core and server tasks do not wait for it.
- G-SEC (architect, with the security-and-hardening skill, on the finished code of the sub-slice,
  one short review each): **b1** (our part of the relying party, nine items of k68q decision 8,
  sessions, cookies, throttling), **b2** (tickets, admission policy, links, deletion with fresh
  sign-in), **b4** (recovery-code derivation and restore), **d2** (Noise `KK`, channel mux, keyring
  freshness, enrolment). b1 was to run the OpenID Foundation's Basic RP plan once (k68q decision 8); it was not run in b1 (it needs a
  callback reachable from the suite over public https, which the build machine does not have) and moves to the
  first slice-b PR built where that exists (k68q note 2026-12-14); G-SEC b1 is otherwise done by the architect's
  review of 2026-12-14.
- G-CUSTOMER: no question is open (4vp1, xznn, X2 and eypw are answered); the
  one-line meaning of each new operation (CLAUDE.md §3) before its UI task: "Change address…" (R5, a0),
  "Delete from server", "Recovery code", "Keep on this device". Frage eypw is answered (A).
- Browser and RAM rules: one agent drives a browser; no browser run during a cargo build (15 GB RAM,
  `CARGO_BUILD_JOBS=3`, test threads 3).

## Test environment: what runs where

Checked on this machine (2026-12-08, again 2026-12-09): no `docker`, `podman`, `nginx`, `caddy`,
`traefik`, `kind`, `kubectl`, no Java, no `tcpdump` or `tshark`; `openssl`, `python3`, `node` and
`systemd-analyze` exist. **A packet capture is not possible here** (no tool, and it needs root): the
criteria that say "the capture shows no socket and no DNS query" (125, 126) are proved by test seams
instead (a counting TCP listener, an injected resolver that fails the test when asked, the browser's
network log) and the tester says so in the report. Loopback is a /8, so `127.0.0.2` and `127.0.0.3`
serve as "other source address"; a non-loopback local address of this host, when it has one, is used
for "the server is not reachable there" (R7).

- **OpenID provider in tests (decision):** a small in-process **test provider** in
  `curvyo-sync-server/tests/support/oidc_provider.rs` (discovery, JWKS, authorize that approves and
  redirects with a code, token endpoint; issuer on a loopback `http://127.0.0.1:<port>`, which
  k68q decision 2 allows for tests). It signs RS256 and ES256 with `ring` from fixed PKCS#8 test
  keys (fixtures, labelled worthless) and builds every bad token by hand: `alg: none`, HS256 with the
  client secret, flipped signature, wrong or absent `kid`, wrong `iss`, `aud`, `azp`, `nonce`, stale
  `iat`, expired `exp`, missing `sub`, old `auth_time`, a second issuer. Each case is named after the
  OpenID Foundation test it mirrors (k68q decision 8). It runs in the normal gate, needs no container
  and is what every acceptance test uses. Rejected as the base: Keycloak or Authentik in a container
  (heavy, needs Docker, slow, cannot produce forged tokens).
- **Cannot run on this machine** (each is a manual checklist for the tester or the lead, or a nightly
  CI job): the proxy examples with a real WebSocket check (W5: nginx, traefik, Caddy need binaries or
  containers; the Kubernetes example with its TLS sidecar needs a cluster with cert-manager, `kind` in
  CI), Keycloak and Authentik runs for the guide (43), the OpenID Foundation conformance suite (needs
  Java or Docker, and its https issuer needs its CA in the host's trust store because our `issuer`
  rule allows plain `http` only on loopback), the arm64 image (96), the Raspberry Pi 4 figure (104),
  the Windows and macOS rows of discovery (5), a browser on a second computer (2, 7), **the desktop
  webview CSP on WebView2 and WKWebView (131; only WebKitGTK runs here, R6)**, **the systemd values of
  `poweroff.target` on Debian and Raspberry Pi OS (124 c; this machine runs Arch, check M-SYS in
  D1h3)** and the README and guide warning for `grbl-tcp` read by the customer (132, D1i; no code and no change to the
  customer's Ortur setup). The automatic parts of each stay in the gate: configuration files parse or lint, a stand-in
  proxy in the test harness covers the forwarded-header logic, `systemd-analyze verify` checks the
  unit file, and the nightly CI jobs run the real ones.
- Tests of 10 s or more run only in `--profile nightly` (CLAUDE.md §7): the 10-minute proxy session,
  the restore and kill tests, the 10-minute resource budget.

## Security document duties (criteria 120 to 123), part of every PR

- Owner of the text is the architect; the implementer of each PR edits the sections the PR touches
  in the same PR: **moves its "Planned" items to Built** (status column, pointer to the real file
  and item, constants into Appendix A), adds the byte layouts and frame numbers it assigns (E4 says
  tag numbers are "assigned in slice a and entered here"), updates §5 data inventory and §6/§8 when
  visibility changes, and **names the changed sections in the PR's Review guide** (criterion 123).
  A PR that touches keys, formats or stored data without touching the document fails review.
- **X0, the four discrepancies (first docs task, before any code, commit 1 of a0, the first PR; architect writes,
  implementer drafts only if asked):** dated notes in ADR 0008 for decision 2 (nonce is a keystream
  of a per-session seed, ADR 0031 decision 6), decision 9 (the per-user recovery key is not built;
  device group, passkey backup, later the recovery code), decision 7 (browser keys under a
  non-extractable AES-GCM key, ADR 0040 decision 9) and decision 3 (associated data is the whole
  39-byte header). Security document §11 entries 1 to 4 stay listed, marked "resolved by the note of
  <date>" (never deleted: ADR rz9m says disagreements are listed, not smoothed); the debt entry "No
  key recovery for encrypted cloud sync" gets a pointer sentence now and is rewritten in b4. Entry 5
  (`/healthz` text) is code, closed by A9; entry 6 stays as an auditor's note.
- **X1, the constants check (ADR rz9m decision 9), commit 1 of a0, so every later commit of the epic
  is checked:** `scripts/check_docs.py` gains `security_constants`: parse Appendix A rows
  (file, constant, verbatim text), find `const <name>` in the file (Rust `const`/`pub const`,
  TypeScript `const`/`export const`), compare the text after `=` up to `;` with whitespace
  collapsed; fail on a missing file, a missing constant or a different text, naming the row. A small
  self-test (`scripts/test_check_docs.py`: a wrong row, a missing constant, a missing file, a
  correct one) so the check is itself tested. `ci.yml` code gate runs `python3 -I
  scripts/check_docs.py` (a second of CI; the docs workflow keeps its paths filter). The first
  run must pass on the 81 hand-checked rows; the PR that bumps `PROTOCOL_VERSION` to 4 (A6) and the
  one that splits `store.rs` (A1 moves `RECORD_HEAD`) must edit Appendix A in the same commit: that
  is the check's first real catch. a0's own constants (the refusal text, `DEFAULT_LISTEN`, the loopback CSP sources) are the first rows added under the check. Rule for later tasks: every new key length, label, lifetime,
  limit and cookie name is a **named constant** in a file Appendix A lists, so the check can see it;
  values inside a function (an HKDF info) are left to criterion 123's review rule.
- X2 (lead): the spec, `adrs.md`, seven ADRs, the security document and the `docs/requirements.md`,
  `technical-debt.md`, `docs/adr/index.md` and `specs/README.md` edits that sit uncommitted in the
  working tree go in as the first commit(s) of `story/cloud` before X0 and X1.

## Affected crates and files by slice (size = rough count of files touched)

| PR | Crates (new in bold) | Central files | Files |
|---|---|---|---|
| a0 | `curvyo-sync-core`, `curvyo-editor-wasm`, `curvyo-storage-io`, `curvyo-document-core`, `curvyo-ui-core`, `curvyo-app`, `curvyo-sync-server`, `frontend`, scripts, CI, docs | `server_address.rs` (`check_encrypted`, `is_loopback_host`), `client/probe.rs` (R5's room probe), `invite_link.rs`, new `frontend/src/lib/openRelaySocket.ts` and its guard test, the five socket sites, device-group and workspace address records, `MyDevicesBlock.tsx`, `curvyo-app/tauri.conf.json`, server `config.rs` (listen rule), `scripts/check_docs.py`, about 25 test and fixture files | 60 |
| a1 | `curvyo-sync-core` (relay, frame), `curvyo-sync-server`, scripts, CI | `relay/room.rs`, `relay/snapshot.rs`, new `relay/limits.rs`, `frame/mod.rs`, server `store.rs` (split), `hub.rs`, `server.rs`, `config.rs` (split), new `forwarded.rs`, `data_dir.rs` (marker), `health.rs` | 36 |
| a2 | `curvyo-sync-server`, `frontend`, `docs`, `deploy` | new `web.rs`, `public_url.rs`, `/.well-known`, `useDevices.ts`, `useSyncedWorkspaces.ts`, proxy example files (nginx, traefik, Caddy, Kubernetes with TLS sidecar) and harness | 36 |
| a3 | **`curvyo-dnssd-io`**, `curvyo-connector-io`, `curvyo-connector-core`, `curvyo-app`, `curvyo-sync-server`, `frontend` | moved `avahi/` and `dns_sd`, server `discovery.rs`, app browse command, `MyDevicesBlock.tsx`, connect page | 26 |
| a4 | **`curvyo-account-core`** (settings codec only), `curvyo-sync-core`, `curvyo-sync-server`, `curvyo-editor-wasm`, `curvyo-ui-core`, `frontend` | `relay/quota.rs`, new `relay/delete.rs`, server `admin_socket.rs`, `accounts_store.rs` (settings), wasm sync glue, Workspace block | 30 |
| b1 | `curvyo-account-core`, `curvyo-sync-server`, `frontend`, `deny.toml`, CI | account-core records, session, throttle, admin rule; server `data_dir.rs` (format 3), `oidc.rs`, `api.rs`, `accounts_store.rs`, `audit.rs`, `tests/support/oidc_provider.rs`, sign-in pages | 47 |
| b2 | `curvyo-sync-core`, `curvyo-account-core`, `curvyo-sync-server`, `curvyo-editor-wasm`, `curvyo-ui-core`, `frontend` | `frame` (`Ticket`, `Link`), `relay/admission` policy, server `tickets.rs`, admin API, `ShareTab.tsx`, admin view | 40 |
| b3 | `curvyo-app`, `curvyo-sync-server`, `frontend` | app loopback sign-in, credential store record, server `/api/oidc/start?app=`, account page sessions | 14 |
| b4 | `curvyo-crypto-core`, `curvyo-document-core`, `curvyo-sync-core`, `curvyo-sync-server`, `curvyo-editor-wasm`, `frontend` | `crypto-core/backup.rs`, devices-list `recovery`, `BackupLink`, restore flow, pages | 30 |
| c | `curvyo-document-core`, `curvyo-sync-core`, `curvyo-sync-server`, `curvyo-editor-wasm`, `curvyo-ui-core`, `frontend` | `devices_list` with `devices_list_recent`, relay tags and blobs, format 4 marker migration and log compaction, `browserWorkspaces.ts`, `useWorkspace.ts`, File tab | 62 |
| d | `curvyo-crypto-core`, `curvyo-sync-core`, `curvyo-sync-server`, `curvyo-connector-core`, `-io`, `-server`, `-ctl`, `curvyo-editor-wasm`, `curvyo-app`, `frontend` | crypto-core `channel`, `relay/channels.rs`, connector-io new `relay_link.rs`, `tcp_link.rs`, `clients.rs`, `admin_log.rs`, `job_log.rs`, connector-server `signals.rs`, `main.rs`, `dist/curvyo-connector.service`, core `config.rs` (format 4), tests `job_completes*.rs`, `useConnectorLink.ts` | 100 |
| e | `curvyo-sync-server`, CI, docs | `metrics.rs`, `backup.rs`, `log.rs`, `.github/workflows/release.yml`, `Dockerfile`, compose and manifest examples | 28 |

## Slicing into PRs (proposal; the lead decides)

18 PRs (the second version had 17): a new first PR **a0** carries the transport rule, and a1 loses its
docs commit and its data-format rewrite.

**Where the transport rule lands (decision, Proposal): its own first PR, a0, before a1.**
1. It ends accepted behaviour for today's sync users (a desktop app on a plain LAN `ws://`, a bare
   `host:port` meaning `ws://`, the server on `0.0.0.0`; spec "Changes to accepted decisions"), so
   the customer must be able to accept or veto it on its own, before anything is built on it.
2. It is tryable end to end without any cloud feature: with today's server moved to loopback and a
   Caddy of three lines in front, he sees the refusal text, a bare address read as `wss://`, "Change
   address…" on a device that stored a plain address, and the same rooms syncing afterwards.
3. a1 is the riskiest PR (the room storage rewrite) and stood at the 5-commit limit; a rule that
   touches five frontend socket sites and three stored address records would bury it. With X0 to X2
   and the constants check in a0, a1 has 4 commits.
4. Everything later builds on it (`public_url`, the app's use of `/.well-known`, discovery, the
   connector's `--relay`), and its constants are the first rows under the constants check (X1).
Cost: after a0 alone, a maker with a LAN relay is cut off from it until he has a TLS proxy in front;
a0 therefore carries the guide's upgrade note (loopback default, the three-line Caddy example,
the operator's responsibility for the hop when another listen address is set, "Change address…") and the full proxy section follows in a2. The PR text
puts this first under "What changes in the demo". Folded into a1 instead, a1 would be about 100 files
and 7 commits; I advise against it.

| PR | Demo (tryable end to end) | Criteria | Tasks | Commits |
|---|---|---|---|---|
| **a0** No unencrypted data on the network | A typed `ws://192.168.1.20:8787` is refused with the plain text; `cloud.lan:443` becomes `wss://`; a device that stored a plain LAN address shows "Not encrypted: this server's address must change", "Change address…" to the Caddy `wss://` address and everything syncs on with the same rooms; an invite link with a plain address is refused; the server starts on `127.0.0.1:8787` and, given `--listen 0.0.0.0:8787`, simply listens there (no refusal, no warning; the guide says the hop is then the operator's responsibility); a plain LAN socket from the app's console is blocked | 1 (listen part), 125 to 129, 131, 17 (upgrade note), 120, 122, 123 | X0, X1, R1 to R10 (12) | 4 |
| **a1** A cloud that holds up against strangers | One command starts the plain-HTTP server on loopback (prints address, version, public URL or "only this computer can use this cloud"); an old data directory opens as is and gets its format marker; two desktops pair and sync over `ws://127.0.0.1`; 200 idle sockets from one address leave a paired device alone; forged forwarded headers are ignored; a read-only disk answers "the server cannot store" | 1, 6, 8, 9, 10, 14, 15 (server side), 16 (server), 100 (process part), 104 (accounting), 109, 112 (no provider needed), 120, 123 | A1 to A11 (11) | 4 |
| **a2** Cloud in the browser behind your proxy | The guide's proxy examples in front of the loopback server (Caddy on the LAN box, nginx, traefik, and Kubernetes with a TLS sidecar in the pod): open the https address, the web app loads from the server, pairs with a desktop and syncs; a browser on the server's machine works at `http://localhost`; the machine's plain LAN address answers nothing | 2, 3, 4 (HTTP-only, `public_url`, headers), 7, 15 (W), 17 (proxy part) | W1 to W7 with W4a, W4b (8) | 4 |
| **a3** Desktop finds the cloud | The desktop app lists a cloud that has a public URL by name and https address, confirms, uses the cloud's public URL when it names another, pairs and syncs; a cloud with no public URL is not announced; the web app's connect page shows the address with a QR code | 5, 130 | N1 to N5 (5) | 3 |
| **a4** Room full, delete from server | Quota line in the Sync block, "room is full", "Delete from server", admin command lists and deletes rooms | 11, 12, 13, 16 (app), 17 | Q1 to Q6 (6) | 3 |
| **b1** Sign in with your OpenID provider | Operator names the admin in the config file, configures a provider, signs in from the browser (test provider in CI, Keycloak by hand); unnamed identities are refused; no admin named means nobody is admin; sign out; provider down | 4 (refusals), 22 to 27, 37 (part), 38, 39, 43 (part), 110, 111, 112 | B1.0 to B1.8 (9) | 5 |
| **b2** Require a login, link your devices | "Login required" with counts and grace; "Link to my account"; admin view with disable and delete (with warning); self-deletion after a fresh sign-in; old app gets a showable refusal | 21, 28 to 30, 34 to 37, 41, 42, 43 (part) | B2.1 to B2.7 (7) | 4 |
| **b3** Sign in from the desktop app | App opens the system browser, receives a session without a token in any log; revoke from the account page | 40 | B3.1 to B3.4 (4) | 2 |
| **b4** Restore my devices | Fresh browser, sign in, recovery code, computers appear; passkey backup stored under the account | 31 to 33 | B4.1 to B4.5 (5) | 3 |
| **c1** Workspaces in the cloud list | Browser with no desktop starts a workspace; File tab lists workspaces on every device | 44, 45 (no Recent, no thumbnails), 51, 56 to 58, 60 to 63 (list), 66 | C1.1 to C1.4 (4) | 3 |
| **c1b** Start in this browser | A signed-in maker with no desktop and no device group presses "Start in this browser", signs in once more, gets a group and a recovery code, then does the c1 demo; a crafted `#found=done` or `#start-over=done` link founds nothing | 133, 32 d1 (the return), 44a (the sentence) | C1b.1 to C1b.9 (9) | 4 |
| **c2 and c3** (one PR, customer 2026-12-22) Open one document, thumbnails, then Recent | Rows with thumbnails; opening one document downloads only it; keep on device; site data cleared and restored; the data directory moves to format 4 by its marker; an app of c1b or older is refused in a tagged room with "requires a newer Curvyo"; then Recent on every device (two lists, Frage khmq A); remove, clear, off; Pages demo against a cloud | c2: 41 (tagged-room half), 46 to 48, 52 to 55, 64, 65, 103; c3: 49, 50, 54 (Recent), 59, 61 (Recent), 63 (Recent) | C2.1 to C2.6, C3.1 to C3.4 (10), built in five stages | 8 |
| **d and e** (one PR, customer 2026-12-23), stages d1, d2a, d2b, d2c, d3, e1, e2, e3 | The union of the demos of the spec's Slicing rows d and e | 67 to 108, 113 to 119, 124, 132 | "Slices d and e: build plan" below (D1.1 to E3.6) | 9 |

Totals: 117 tasks (the second version had 101): 42 in slice a (a0 12, a1 11, a2 8, a3 5, a4 6), 24 in
b, 13 in c, 25 in d, 13 in e. c1b (2026-12-22) adds one PR and 9 tasks to c. If the lead prefers the spec's five PRs, each group (a0 to a4, b1 to b4,
...) is one PR with the same commits; slice a alone would be 18 commits against the 1 to 5 rule, so I
recommend the table.

## Dependencies and what can be reordered

- **a0 first.** It needs only the accepted ADR 7xv5 and builds nothing of the cloud. a1 needs a0 (the
  listen rule of R7 moves into A8's config file; the constants check and the Appendix A rows exist;
  `is_loopback_host` is reused). a2 needs a1. a3 and a4 are independent after a1 and can swap with a2
  (a4 needs nothing of a2; a3 needs R1 for the https rule of its list).
- b needs a2 (`public_url`, cookie and HSTS rules, the proxy harness: b1 re-runs sign-in through each
  proxy) and a4's settings store Q2 and room deletion Q3 (b2 deletes an account's rooms). b1 to b4
  order: b2, b3, b4 each need b1; b4 does not need b2 or b3 (zway decision 4 needs no account and can
  move into c if b slips: dated note in `adrs.md`).
- c needs a4 (`Nack`, `Usage`). With login off the order a, c, b works (c uses pairing and the
  passkey backup as key source; criterion 54 then runs through the passkey; b4 adds the code later).
  c1, c2, c3 order is fixed.
- d1 needs nothing from the cloud and is a good filler while an answer is pending (D1i is documentation and
  Frage xznn's answer: documentation only). d2 needs a0 (`check_encrypted` for `--relay`), a2 (the address rules) and
  protocol 4; its "OpenID provider gone" case needs the test provider of b1 (if d runs before b, that
  one case is parked and added when b1 lands). d3 needs b2.
- e1 needs only a2 and can move right after it (a2 keeps the hand-built `Dockerfile` working; e1
  makes it CI). e1's release guard must exist before b1's PR is merged if a release workflow exists
  by then (B1.3 checks `.github/workflows`). e2 and e3 come last.
- **Data directory format, one step per layout change** (ADR rz9m decision 1, 2026-12-09): a1 writes
  `format = 1` and rewrites nothing (criterion 14 holds as written); Q3 (a4) moves to 2
  (`tombstones/`, rewrites, copies and adds nothing); B1.0 moves to 3 (`accounts/`, same); C2.1 moves
  to 4 by the marker alone too: format 4 declares new `log` kinds 2 and 3 and the directories
  `snapshots/`, `staged/` and `blobs/`, so every format 3 file is already a format 4 file, nothing is
  rewritten and no `pre-migration/` is made (ADR rz9m note 2026-12-22, criterion 103 as reworded). No
  step of a to c rewrites a file. The step numbers are constants in A4, Q3, B1.0 and C2.1.
- **Protocol 4** was raised in A6 with `Nack` and the new `Refused` reasons; `Usage`, `DeleteRoom`
  (a4), `Ticket`, `Link` (b2) and `BackupLink` (b4) joined it. **Protocol 5** comes with c2 (ADR 0031
  and ADR 17n3 notes 2026-12-22): a build of a1 to c1b speaks 4 and drops frames it cannot decode, so
  tags cannot join 4. Protocol 5 adds eight frames (`TaggedPush` `0x16`, `TaggedSnapshotPart` `0x17`,
  `Fetch` `0x18`, `BlobPut` `0x19`, `BlobGet` `0x1a`, `TaggedRecord` `0x94`, `Blob` `0x95`,
  `BlobStored` `0x96`) and changes no frame of 1 to 4. Servers before apps. The client falls back 5 to
  4 on `Refused{protocol}` before `Welcome` (with a fresh ticket: the host presents one before every
  connection) and 4 to 3 as built in A6 (never after a ticket). The relay refuses protocol 1 to 3 on a
  login-required cloud (b2) and protocol 1 to 4 in a tagged room once the `Proof` verifies (C2.6).
  Channels and the `Welcome` layouts of d2 take 5 or a later number, decided in d2.
- Room bytes to disk (ADR 1zr0 decision 6; A1 to A3, commit 1 of a1) is behaviour-preserving and goes
  first inside a1; the existing relay tests are the net.

## Slice a in full

Core and server tasks are Opus (medium) work per CLAUDE.md (relay core); config, web and frontend
wiring Sonnet; R1 (`check_encrypted`) is Opus work, R3 (fixtures) Haiku-suitable; N1 (the crate move) is a Haiku refactorer task. Test file names are proposals.

### a0 No unencrypted data on the network (commits: 1 docs and guards, 2 the rule in core, entry points and fixtures, 3 frontend helper, Change address, CSP, 4 server rule, guide, notes, acceptance)

The transport rule (R-SYS-015, ADR 7xv5; criteria 125 to 129 and 131, the upgrade note of 17). It
changes accepted behaviour of `0092` and `0096` for today's sync users, which is why it is the first
PR (see "Slicing into PRs"). No new crate and no new dependency. Order inside: the pure check first,
then every caller of it, then the server's side.

Commit 1: docs and guards (X2 by the lead, then):

- [ ] X0 ADR 0008 notes for security document discrepancies 1 to 4 (architect, see above).
- [x] X1 `security_constants` check, its self-test, the CI line. Criterion 122. Supports 120, 123.

Commit 2: the rule in core, its entry points, the fixtures

- [x] R1 `curvyo-sync-core::server_address`: `check_encrypted(address: &str) -> Result<(), PlainAddress>`
      and `is_loopback_host(host: &str) -> bool`, pure and textual (ADR 7xv5 decision 2: host
      lower-cased, brackets removed, loopback when `IpAddr::is_loopback()` holds or the host is exactly
      `localhost`; no lookup). The scheme decides: `wss` and `https` pass, `ws` and `http` need a
      loopback host, anything else is refused; the host is the real host, so `ws://127.0.0.1@evil.example`
      and `ws://127.0.0.1.evil.example` are refused. `PlainAddress` displays exactly the refusal text, held
      as the named constant `NOT_ENCRYPTED_TEXT` (Appendix A row). `normalize_server_address` reads a
      bare `host:port` or host as `wss://` and a loopback one as `ws://` (criterion 127) and returns a
      typed non-loopback `ws://` or `http://` address unchanged, so the check refuses it and nothing
      silently turns it into `wss://`. Tests first: the table of criterion 125 (every spelling the
      criterion names, accepted and refused, plus `LOCALHOST`, an upper-case scheme, a port,
      `[::1]:8787`, userinfo, a trailing dot, an IPv6 zone, an empty host, a bare host); the old
      `normalize` tests rewritten (`192.168.1.20:8787` becomes `wss://`). `is_loopback_host` is the one
      function the server (R7, and B1.2's issuer rule) and the connector (D2d) reuse. Criteria 125, 127.
- [x] R2 Every place an address enters, in core and glue. `curvyo-editor-wasm` exports
      `check_server_address` and `normalize_server_address`; the check runs before any byte or lookup at:
      invite link parsing (`invite_link.rs`: refused with the text and "Ask for a new invite."), pairing
      start (`pairing_glue.rs`), share and background-sync start, key backup and recovery restore (the
      record's server field is checked when read; a plain one makes the restore ask for a `wss://`
      address first), loading `devices/group.json` (`curvyo-app/src/devices.rs`, `curvyo-storage-io`) and
      a workspace's `.curvyo-workspace/share.json` (`curvyo-document-core`). A stored plain address is not
      rewritten on load; it is marked "needs a new address" (derived, no format change). Tests first: for
      each entry a counting transport that sees no call and an injected resolver that fails the test when
      asked (the "no DNS" proof), and the refusal text. Criteria 125, 126, 128 (invite link, restore).
- [x] R3 Plain-address fixtures (named task). Tests that name a non-loopback `ws://` address today
      (grep of 2026-12-09, about 40 files; the implementer re-runs it) are sorted into three:
      (a) **stored-format goldens keep their plain address and become the migration fixtures**, never
      edited: `curvyo-storage-io/tests/fixtures/group_v1.json`,
      `curvyo-document-core/tests/fixtures/workspace_marker_share_v1.json` and `share_ended_v1.json`
      (R2's and R5's tests read them); (b) tests that use the address as an opaque string where no
      check runs (the `curvyo-crypto-core` pairing tests, `pair_channel.rs` strings, ui-core text tests)
      stay; (c) tests whose path now runs the check and fail after R2 are changed to
      `ws://127.0.0.1:<port>` (a real loopback relay) or `wss://relay.example` (never dialled):
      `curvyo-sync-core` `acceptance_0096_tester.rs`, `acceptance_0095_tester.rs`,
      `acceptance_0105_tester.rs`, `pairing.rs`, `workspace_session.rs`, `invite_link.rs`,
      `server_address.rs`; `curvyo-editor-wasm` `pairing_glue.rs`, `device_group_glue_tests.rs`,
      `device_group_library_tests.rs`, `session/sync_test_support.rs`, `acceptance_0096_tester.rs`,
      `acceptance_0105_tester.rs`, `acceptance_0116_tester.rs`, `acceptance_0116_fonts_tester.rs`,
      `generator_presets_0151.rs`, `library_fonts_cpu_budget.rs`; `curvyo-storage-io` `devices_0096.rs`,
      `library_0116.rs`, `acceptance_0096_tester.rs`; `curvyo-document-core` `acceptance_0097_tester.rs`,
      `workspace_share_0095.rs`, `acceptance_0105_tester.rs`, `membership_0097.rs`;
      `curvyo-app/src/devices.rs`; `frontend/tests/syncTransport.test.ts`, `endedRecord.test.ts`. The
      `acceptance_*_tester.rs` suites are tester-written: **only the address string changes in them,
      the PR text says so, and the lead agrees before it is done** (the spec itself changed; if a test
      needs more than the string, stop and report). Criteria 125, 126, 6 (stays green).

Commit 3: frontend helper, stored addresses, CSP

- [x] R4 `frontend/src/lib/openRelaySocket.ts`: the only place with `new WebSocket(`; it calls
      `check_server_address` before it builds the socket and returns the refusal as a typed result (no
      throw into the UI), so the five callers (`useDevices.ts`, `useCollaboration.ts` twice,
      `backgroundWorkspace.ts`, `keyBackup.ts`) show the text; `perfProbe.ts` (development only) calls
      the check too. Guard `frontend/tests/noDirectWebSocket.test.ts`: scans `frontend/src` for
      `new WebSocket(` outside the helper (and `perfProbe.ts`), with a self-test that runs the same
      scanner on a planted string (the tester plants one in a real file and sees the run fail). The typed
      address field runs `normalize_server_address` (a bare `host:port` shows as `wss://`) and then the
      check, with the text in the form. The browser's `curvyo.share-server` is read through the check (a
      plain value is "needs a new address", never dialled). Vitest first. Criteria 125, 126, 127.
- [x] R5 (A-UI) "Change address…". My devices (`MyDevicesBlock.tsx`) and each affected workspace show once
      "Not encrypted: this server's address must change" with the one action; it opens an address field
      that accepts only a `wss://` (or loopback) address, checked on input, **then runs the same-cloud
      room probe (below) and only if it succeeds** rewrites the server field of the device group and
      of every workspace that named the same old address (desktop:
      `devices/group.json` and each `.curvyo-workspace/share.json` through the host; browser:
      `curvyo.share-server` and the group record) and nothing else. A pairing in progress ends (its
      address is bound into CPace) with the usual retry text. Rooms, keys, members and local copies are
      untouched: the test compares room ids, keyring and a document before and after and syncs with a
      second device without re-pairing (the `0096` simulator with a loopback test relay; the plain old
      address is the R3 fixture string). The app does not look the new address up (no `/.well-known` over
      plain HTTP). The `group.json` server field stays a string: the implementer confirms no
      `format_version` change, otherwise a golden. Strings in `curvyo-ui-core`. Vitest and ui-core string
      tests first. Needs ux-notes (A-UI) and the one-line meaning (G-CUSTOMER). Criteria 126, 128.
      **The room probe (ADR 7xv5 decision 4, same-cloud check; protocol 3, no relay, server or frame
      change, so it ships in a0 before A6).** New `curvyo-sync-core/src/client/probe.rs`, sans-I/O,
      one responsibility ("tells whether a server holds a room this device is a member of"), wasm
      binding in `curvyo-editor-wasm`, socket opened by the frontend through `openRelaySocket` (after
      `check_encrypted`). It sends exactly `Hello{PROTOCOL_VERSION, room, since_seq: u64::MAX,
      identity}`, the `Proof`, one `Ping`, and **nothing else**: the type offers no way to encode a
      `Keyring`, `Push`, `Snapshot` or claim frame, so it can never create a room. Verdict at the
      `Pong`: `SameCloud` iff `Welcome` was seen and a `Keyring` frame carried an entry whose hash is
      the hash of the genesis entry of the keyring the device stores for the room; `NotHeld` on
      `Refused{NotAMember}`; `Removed` on `Refused{Removed}` (nothing rewritten); `NotCurvyo` on a
      missing `Challenge`, a refusal `Protocol` or a close before it; the 30 s limit is the UI's.
      Room: the group's, else the first workspace room of "Used by" whose keyring the device stores;
      none stored: no probe (**Proposal**, nothing was uploaded, nothing can split). One proven room
      covers the whole rewrite; the rewrite is all-or-nothing against the host's write errors only.
      Tests first: (1) core unit: scripted relay transcripts for each verdict, and an assertion over
      every frame the probe emits (only `Hello`, `Proof`, `Ping`); (2) the real `Relay` in the `0096`
      simulator: relay A holds the room, relay B holds a different room and relay C is empty:
      `SameCloud` on A, `NotHeld` on B and C, **C and B hold the same rooms and the same
      `relay.room_ids()` after as before (no room created)**, a removed identity gets `Removed`, a
      `since_seq: u64::MAX` probe receives no snapshot and no record (pins the Proposal); (3) the
      socket-level test of `curvyo-sync-server` for a wrong server (an empty server answers
      `Refused{NotAMember}` within a second and the data directory stays empty); (4) Vitest: nothing
      is written on any verdict but `SameCloud` (spy on the host writes), nothing is sent to the old
      plain address, an unreachable address and a 30 s silence write nothing, Cancel aborts the probe;
      (5) criterion 128's two-server test in the acceptance task: the second server holds neither
      room, nothing changes and no room is created there.
- [x] R6 Desktop CSP. `curvyo-app/tauri.conf.json` `csp`: `connect-src` loses the bare `ws:` and gets
      `ws://localhost:* ws://127.0.0.1:* ws://[::1]:*` (`wss:` stays; `devCsp` is checked for the same).
      Test first: a Rust test in `curvyo-app` parses the file and fails on a bare `ws:` or `http:`
      source in `csp`. **Confirmation on the three webviews.** WebKitGTK is the one on this machine: the
      tester launches the app (dev build, inspector on; no cargo build running next to it, RAM rule),
      runs `new WebSocket('ws://192.168.1.20:8787')` and `new WebSocket('ws://127.0.0.1:8787')` in the
      console and records the CSP violation and the allowed socket; this is the only webview that can be
      confirmed here. **Cannot be confirmed here:** WebView2 (Windows) and WKWebView (macOS): a manual
      checklist (the same two console lines) for the customer or the lead on a Windows and a macOS
      machine before the PR merges; a Chromium run with the same policy in a response header is only a
      stand-in for WebView2 (same engine, not the same embedder) and is labelled so. **Risk:** a webview
      that does not honour a wildcard port would also block the loopback sockets; if any of the three
      fails the check this commit is dropped from the PR and criterion 131 is carried by R4's source guard
      alone (criterion 131's own fallback), and the PR text says so. Criterion 131.

Commit 4: server rule, guide, notes, acceptance

- [x] R7 `curvyo-sync-server` listen default (ADR 7xv5 decision 5, Frage 4vp1), on today's flag and
      environment (the config file comes in A8): `DEFAULT_LISTEN` becomes `127.0.0.1:8787` (Appendix A
      row) and is used only when nothing is configured; an address given by `--listen` or the
      environment is used as it is, loopback or not (`0.0.0.0`, `[::]` included): **no refusal, no exit
      code 2, no `hop_encrypted_externally` flag or environment variable, no warning at start**. The
      start output prints address and version and, until A8 knows `public_url`, "only this computer can
      use this cloud". The same holds for `metrics.listen` in E2a. Tests first: no setting binds
      `127.0.0.1:8787`; `--listen 0.0.0.0:<port>` and the environment variable bind where they say
      (spawn test of the real binary, three starts in a row, no refusal and no warning on standard
      error or output); a grep finds no `hop_encrypted_externally` in `curvyo-sync-server` or the guide;
      "not reachable on the LAN" by default: bind on the default and connect to this host's non-loopback
      address if it has one (skipped with the reason printed if not) and get a refusal from the
      network. Server tests and files that bind `0.0.0.0` or take the old default are changed to
      `127.0.0.1:0` (the implementer greps `curvyo-sync-server/tests`, the hand-built `Dockerfile`,
      `docs/deploy-demo.md` and line 18 of `docs/guides/sync-server.md`). Criteria 1 (listen part), 129.
- [x] R8 Guide. `docs/guides/sync-server.md`: a first section "Upgrading from a plain LAN address" (the
      loopback default and why; a Caddyfile of three lines for a LAN box on the same
      host; `public_url` not needed yet; **in plain words: setting another listen address is the
      operator's deliberate statement and the hop from proxy or ingress to the server is then the
      operator's responsibility (same host or pod, a sidecar, a mesh with mTLS, an encrypted cluster
      network), Curvyo cannot check it, and an observer on an unencrypted hop sees sealed room records
      but cleartext HTTP with session cookies, OpenID callback parameters and relay tickets (security
      document §12.3 X5)**; "Change
      address…" on every device, rooms kept; "a typed `ws://` LAN address is refused"), the corrected
      `--listen` row. The full proxy section comes in W7. Criteria 17 (upgrade note),
      120.
- [x] R10 Notes and the security document. Dated "amended by ADR 7xv5" notes in ADR 0031 (decisions 2 and
      11), ADR 0070 (decision 8b not built) and the check that ADR 49wc decision 5 reads "withdrawn";
      `specs/0092` UX notes §2.1 and `specs/0096` ("plain `ws://` on the LAN ended by R-SYS-015, spec
      yccg-cloud criteria 125 to 128"); `docs/requirements.md` R-SYS-015 (already in the tree, check
      only). Security document §12: audit rows 1 to 5, 7 and 30 and the two bullets of 12.2 from Planned
      to Built with file pointers; Appendix A rows for `NOT_ENCRYPTED_TEXT`, `DEFAULT_LISTEN` and the
      three CSP sources; the changed sections named in the Review guide (criterion
      123). Criteria 120, 123.
- [ ] R9 Acceptance (tester, from the spec before reading the code): 125 (the table of at least 12
      spellings through the typed field, an invite link, a pairing start and a restore; the
      `/.well-known` and discovery entries are a2 and a3), 126 (a plain address planted in each of the
      four places; app start, workspace open, pairing, sync, collaboration, key backup, background sync;
      a planted `new WebSocket(` in a real file fails the guard; no socket and no lookup by the test
      seams, not a packet capture), 127, 128 (before and after comparison; the browser path in one
      Chromium run in the foreground, one agent), 129, 131 (WebKitGTK here; the two other webviews are the
      manual checklist), 1 (listen part), 6 (the `0096` regression over `ws://127.0.0.1`). The PR's "What
      changes in the demo" names the visible change for today's users first.

#### a0 build notes (implementer, 2026-12-09): deviations from the plan

- **X0 not done** (architect's ADR 0008 notes); R9 (tester) not done. R10's ADR 0031 and 0070 notes are in, 49wc decision 5 already reads "Withdrawn".
- **R2:** the check sits where a socket would be asked for: `TransportAction::connect` (no connect action for a plain address, so no socket and no lookup), the invite-link parse, both pairing constructors, `join_synced_workspace`, `share_workspace`, `WasmKeyBackup::write`. `curvyo-storage-io` and `curvyo-document-core` do not depend on `curvyo-sync-core`, so a stored plain address is "needs a new address" in the page (`CollaborationApi.serverRefusal`, `AddressChangeApi.groupPlain/workspacePlain`), not in those crates; no format change.
- **R3:** stored goldens, `curvyo-app/src/devices.rs` and the frontend `syncTransport`/`endedRecord` tests stay (opaque strings, no check runs). Address-only edits in tester files: `acceptance_0095/0096/0105_tester.rs` (sync-core), `acceptance_0096/0105/0116/0116_fonts_tester.rs` (editor-wasm). Not address-only: `tests/pairing.rs` (implementer's file) `http://x:1` became `ftp://x:1` for the "not an address" case; `tests/relay_socket.rs` whitelists the two new start lines.
- **T1 contradicts two guard tests** (`sharing_concept_0105`, `acceptance_0105_tester` ban the word "computer" in the share text modules): the transport texts live in the new `curvyo-ui-core/src/address_text.rs`, which those scans do not read. Criterion 125's verbatim text is kept.
- **R4:** `openRelaySocket.ts` is pure (injected check), `relaySocket.ts` binds it to the wasm check, so node tests run. The shown form of an address changed (`server_shown`, ux-notes 2.1). **Guard widened (fix round):** the guard is a word rule, not `new WebSocket(`: the socket class's name may appear in exactly one file of `frontend/src` (the helper, which also exports `RelayWebSocket` and `SOCKET_OPEN`, so `keyBackup.ts` and `perfProbe.ts` name neither; the development probe now opens through `openChecked`, criterion 126's `perfProbe.ts` exception is no longer needed), and `EventSource`, `XMLHttpRequest`, `sendBeacon`, a computed member of `window`/`globalThis`/`self` and a `fetch(` of an absolute plain address fail it too; planted self-tests for every form. **IDN hosts:** `check_encrypted` lets `wss://bücher.example` pass and refuses the plain one; `normalize_server_address` reads no host outside ASCII, so the typed field says "Not a server address." and the maker types `xn--` (debt entry).
- **R5:** probe in `client/probe.rs` + `wasm_probe.rs`; sequence in `lib/addressChange.ts`, carrier `lib/roomProbe.ts`, hook `hooks/useAddressChange.ts`, components `PlainAddressNotice`, `ChangeAddressForm`. The group and workspaces are rewritten through the existing host commands (`write_device_group`, `write_workspace_marker_share`), no new host command; live sessions move by `set_server` / `set_workspace_server` (connect at once). **Not done:** the "page origin" prefill, the host-refusal text path is built but not exercised in a browser. **Built in the fix round (ux-notes 3.2, 3.6):** S1 on the File tab header line, the pill (`CloudOff`, name "Collaboration, workspace Box job, address must change") and the tab's state line (`lib/plainAddressView.ts`, applied in `useCollaboration`), and on the own device row and its plain workspaces' detail lines (`plainDevicesView`, `useAddressChange.plainWorkspaceIds`); Invite person, the Sync switch, Add device and Back up with passkey greyed with R1; **the passkey restore with a plain record** shows T2 and the "Change address..." form (button "Restore", prefilled with the server the record came from, selected), writes nothing until it completes, and its same-cloud proof is a **deviation from the room probe**: a restored device holds no keyring, so it reads the same backup record again at the typed server with the passkey's secret (kept in the tab's memory until the form closes) and goes on only if the record names the same room; a read creates nothing on a server. Node tests render the components on the server (`frontend/tests/plainAddressUi.test.ts`); **no component was run in a browser or the desktop app.**
- **R6:** the CSP is narrowed in both `csp` and `devCsp`, test in `curvyo-app/src/main.rs`. **Not confirmed on any webview** (no desktop app was launched here); see the report.
- **R7:** the server also prints a `version` line (criterion 1); the early "only this computer can use this cloud" line is removed (fix round: criterion 1 now reads "No public URL set: login and discovery are off.", which is a1's line). The Dockerfile no longer bakes in `CURVYO_SYNC_LISTEN=0.0.0.0:8787` (ADR 7xv5 decision 5 Proposal). The default-port spawn tests skip with a printed reason when 8787 is taken or the host has no LAN address.
- **Criterion 126 tests, one per entry point (fix round):** session entries (share, join by invite link, join as a synced workspace, resume of a stored marker, move to another address) in `curvyo-editor-wasm/src/session/transport_rule_entries_tests.rs`; glue entries (device group create, join and resume of a stored plain address, pairing opener and joiner) in `curvyo-editor-wasm/src/transport_rule_tests.rs`; page entries (the transport with the hooks' socket factory over a real wasm device group, pairing, backup write and read, the room probe, `openChecked`) in `frontend/tests/transportRuleEntries.test.ts` with a counting socket class. Each has a loopback control.
- **WebKitGTK CSP confirmation (R6), done 2026-12-09 with a stand-in page** (the app was not launched; same engine and the app's exact `csp` and `devCsp` strings): LAN `ws://` blocked, `127.0.0.1` and `localhost` allowed, **`[::1]` blocked** (WebKitGTK ignores a bracketed IPv6 host source). The CSP stays; WebView2 and WKWebView remain the manual checklist (debt entry).
- Tracked debt: IDN hosts as punycode, CSP confirmation (technical-debt.md).

### a1 A cloud that holds up against strangers (commits: 1 disk, 2 format, limits, protocol 4, 3 config and wiring, 4 acceptance and docs)

Commit 1: room bytes on disk (behaviour-preserving, no criterion text changes)

- [x] A1 Room index. `curvyo-sync-core::relay::room` keeps per room the keyring, head numbers, size
      and an index `(seq, kind, offset, length)` per live record and snapshot part (the `tag` column
      comes in A4 as zero) instead of `Vec<StoredRecord>`; `Store::open` and `room_scan.rs` return
      the index. Split `store.rs` (502 lines) into `store.rs` and `room_files.rs` (log read, keyring
      replay); `RECORD_HEAD` moves, Appendix A row updated in the same commit. Tests first: in
      `relay/room.rs` a property that a room restored from an index serves the same records as the
      one that built it; a store test that a room with no connection holds only head numbers
      (counted by a size-accounting function, not RSS); all current `relay_rules.rs`,
      `workspace_relay.rs`, `sim_*` and server tests unchanged. Supports 10, 104; closes the memory
      half of two debt entries.
- [x] A2 Serving from disk. `RelayOutput::SendStored { connection, room, ranges }` (name mine) that the
      shell resolves by streaming from the file; current snapshot parts served from disk; a staging
      ceiling per room (refuse the part with `Protocol`, closing "staging has no size limit"). Store
      writes become two-phase (write, then update the index) so a failed write leaves memory as it
      was (A6, criterion 16). Tests first: simulator catch-up with a multi-part snapshot byte-equal;
      staged-bytes ceiling; a socket test with a 20 MB snapshot where the in-memory accounting stays
      at head numbers.
- [x] A3 Bounded queues. `hub.rs`: per-connection outgoing queue 16 MiB by bytes, close with 1013
      beyond it; inbound messages over 1 MiB share a 128 MiB budget in `server.rs`. Test first: a
      reader that never drains while another room is busy; queued bytes stay below the bound and the
      other connection is unaffected. Supports 10.

Commit 2: data format, limits, protocol 4

- [x] A4 `data_dir.rs`, the marker only (ADR rz9m decision 1, 2026-12-09): `curvyo-data.toml`
      (`format = n`; file name and current format are named constants, Appendix A). Absent with room
      directories present means 1 and the start writes `format = 1` (a new file; **nothing else is
      rewritten**); absent and empty is written as 1; a newer number is refused with the message of
      rz9m decision 1 and nothing is opened; exclusive lock `<data>/lock` (1zr0 decision 7). No migration
      and no `pre-migration/` in a1, and no change to the `log` record or the snapshot directories: the
      tag column of A1's index is in memory only (zero) until C2.1 (format 4), and until then the relay
      refuses a non-zero stream tag with `Refused{protocol}`. Fixture first: a data directory written by
      the **current** `main` binary (built before this task touches the store) in
      `curvyo-sync-server/tests/fixtures/data-dir-format-1/`. Tests first: the fixture opens; every file of
      every room is byte-identical before and after the start except the new marker; every room keeps id,
      keyring and records; a reconnecting `0096` client syncs unchanged; the start prints that the data
      was opened as is; a directory with a higher number is refused; a second process is refused by the
      lock; a kill between the lock and the marker restarts cleanly. The current format is a named
      constant: it is 1 here and Q3 raises it to 2. Security document: E7 gets
      `curvyo-data.toml` and `lock` as Built (the rest of E7's new layout stays Planned until b and c).
      Criterion 14 (holds as written). Criterion 103 starts in C2.1.
- [x] A5 `relay::Limits` in `curvyo-sync-core` (pure; time and an opaque `Source` passed in):
      unauthenticated 16 per source and 512 total with 10 s to admission; 30 failed proofs per
      source per minute then a 60 s refusal; record bucket 100 per second, burst 1,000; all numbers
      configurable, defaults named constants (Appendix A). Tests first: virtual-clock units, budgets
      released on close, the 17th idle connection of one source refused while another source is
      admitted, 30 bad proofs then refused for that source only. Criteria 8, 9, 10.
- [x] A6 Protocol 4, first frames. `PROTOCOL_VERSION` 4 (Appendix A row edited in the same commit);
      `Nack{client_id, reason: rate | store}` and `RefusalReason::Rate`, sent only to protocol 4
      clients (older get `Protocol` or a close); the client in `curvyo-sync-core::client::link`
      falls back to 3 on `Refused{protocol}` before `Welcome` (R5's room probe sends
      `PROTOCOL_VERSION` and takes the same fallback; its simulator test also runs against the
      protocol 4 relay). A failed store write no longer stops
      the hub: `StoreFailed` input, `Nack{store}`, room retried on the next write, reads served.
      Frame numbers assigned and entered in security document E4. Goldens for every new frame in
      `curvyo-sync-core/tests/fixtures`. Tests first: codec goldens, simulator with an old-protocol
      relay, store failure in the simulator, a socket test on a read-only directory (server stays up
      and serves reads). Criteria 9, 10, 16 (server).

Commit 3: configuration, forwarded headers, wiring

- [x] A7 `forwarded.rs` (ADR 49wc decision 3): pure rule `client_address(peer, header, trusted)`:
      the one header `X-Forwarded-For` is read only when the TCP peer is in `trusted_proxies`;
      the address is the right-most entry that is not itself trusted (entries walked right to
      left), else the peer when the header is missing or malformed; `Forwarded`, `X-Real-IP`,
      `X-Forwarded-Proto`, `X-Forwarded-Host` are never read. Address or CIDR match for IPv4 and
      IPv6 in std (about 80 lines, no new dependency). Tests first: table of cases (forged header
      from an unlisted peer ignored, empty list trusts nothing, chain of two proxies, malformed
      entry, IPv4-mapped IPv6, CIDR edges). Criterion 109.
- [x] A8 Config (1zr0 decision 4). `--config`, `CURVYO_SYNC_CONFIG`, TOML, every key also
      `CURVYO_SYNC_<KEY>`, precedence flag, environment, file; process keys `listen` (default
      `127.0.0.1:8787` when nothing is set; an explicit value from any source is used as it is, R7),
      `public_url`, `trusted_proxies`, `name`,
      `web`, `limits.*`, `log_level`, `discovery`; a secret only as `*_file`; unknown key refused.
      `public_url`: absolute, scheme `http` or `https`, host and optional port, no path, parsed once
      into a type that exposes "is https" (used by a2, b1). Start output: listen address and version, the
      public URL or "no public URL: only this computer can use this cloud; login is off"; **(Proposal)** a warning when `public_url` is https and
      `trusted_proxies` is empty ("every client is counted as the proxy's address; list the proxy in
      trusted_proxies"), because with a proxy on loopback every client would otherwise share one source
      address and one 16-socket budget (A5). `[[oidc]]` and `[[admin]]` tables are parsed in b1, not
      here. Split `config.rs` into `config.rs` and `config_file.rs`. Tests first: precedence, unknown
      key, `public_url` with a path or no host refused, start output lines, a command line with no
      secret, R7's tests again with the address set by file, environment and flag (used as is, no refusal). Criteria 1, 100 (process
      part), 129.
- [x] A9 Shell wiring. The client address from A7 enters `ToHub::Open`; the 10 s admission timer on
      the hub tick; `/healthz` answers `ok` or 503 with no version or count (security document
      discrepancy 5 closed). Tests first: the criterion 9 scenario with 200 idle sockets from one
      address (the hub's CPU time via the existing `cpu_time` helper and the structural result,
      never wall time), a hostile `X` sending anything but the challenge answer (no room data, no
      "room exists" difference, closed in 10 s), forged `X-Forwarded-For` from an unlisted peer (a socket bound on `127.0.0.2`) does
      not change which address is limited, and through a listed stand-in proxy it does. Criteria 8,
      9, 109.

Commit 4: acceptance and docs

- [ ] A10 Acceptance (tester, from the spec, before reading the code): 1 (start lines; the loopback
      default re-checked), 6 (the existing `acceptance_0096_tester.rs` suites over `ws://127.0.0.1` with
      `A` and `B`), 8, 9, 10, 14 (the fixture directory of A4: rooms byte-identical except the marker,
      "opened as is" printed), 15 (server side: marker strings searched in the data directory, the logs
      and the cleartext WebSocket bytes at the server's loopback port; the `W` leg is a2), 16, 109, 112 (a
      server started with no provider and no admin works as today).
- [x] A11 Docs. `docs/guides/sync-server.md` first part, after a0's upgrade section: first start, what
      the server prints, the settings and where each lives (`listen`,
      `public_url`, `trusted_proxies`, with `trusted_proxies = ["127.0.0.1/32"]` named as required
      whenever a proxy runs on the same host or in the same pod), what the operator can and cannot see
      (first version of the table); `docs/deploy-demo.md` second sentence; `technical-debt.md`: "The relay
      holds staged and current snapshot parts in memory" closes, "file store allows one replica" loses
      its memory half, "The relay has no TLS and lets anyone create a room" is reworded to "plain HTTP on
      loopback by design (proxy, ADR 7xv5), quotas in a4, strangers in b2"; `specs/README.md` row and
      the `Status` field of the spec at the PR (PO's file). Security document: §5.1 rows, E4, E7 (marker,
      lock), Appendix A rows for every constant this PR added or changed. Criteria 17 (first part), 120,
      123.

#### a1 build notes (implementer, 2026-12-11): deviations from the plan

- **Not done:** A10 (tester). The `Status` line of the spec and the `specs/README.md` row are left for the PR (PO, lead). `docs/deploy-demo.md` holds no sentence about the server; unchanged.
- **A1, the index splits (Proposal):** the relay keeps per room the keyring, the head numbers and `(seq, kind, tag, length)` per live record and snapshot part (`relay/bodies.rs`, `relay/records.rs`); the **byte offsets live in the server's store** (`room_files.rs` `RoomFiles`), so the relay never learns the file layout (ADR 1zr0 decision 6 put the offset in `RoomLog`). The keyring of an idle room stays in memory (the plan's A1 text); `RoomLog::resident_bytes` counts envelope bytes held, 0 for every room the server restores. Serving from disk is **`StoreOp::Read`** (the ADR's name), not a new `RelayOutput` variant, so the tester suites that match `RelayOutput` exhaustively compile unchanged. **A relay built by `Relay::new` or `Relay::restore` keeps envelopes in memory** (every simulator and test, unchanged); `Relay::restore_index` (the server) serves from disk. `RoomLog::records()` and `stored()` keep their signatures (empty envelopes for a room on disk); `index()` is new. The A1 property test is `a_room_restored_from_its_index_serves_what_the_original_served` in `tests/relay_rules.rs` (helpers there). `room.rs` split into `room.rs`, `records.rs`, `bodies.rs`; `relay/mod.rs` into `mod.rs` and `guard.rs` (commit 3).
- **A2:** `STAGED_BYTES_MAX` = 2 GiB (Proposal: ADR 17n3's room quota default). The 20 MB snapshot test is hub-level (`hub_tests.rs`, five 4 MiB parts byte-equal before and after a restart, `resident_bytes` 0), not a socket test. Staged parts are streamed into the snapshot file on commit.
- **A3:** the queue to the socket is bounded at 16 MiB and the frames waiting behind it at another 16 MiB (`outbox.rs`); envelopes still on disk wait in the backlog as places and are read only as the socket drains, so one connection holds at most 2 × 16 MiB plus one message. The inbound budget can only take its share after axum has read a whole message, so each waiting reader holds one message (at most 64 MiB). Test: `outbox.rs` unit tests (a reader that never drains), no socket test.
- **A4:** fixture recorded with the unchanged `main` binary (`de7e9a50c`) before A1: two rooms, each with a snapshot and log records, keys in `data-dir-format-1.keys` (worthless test keys); no `backups/` and no multi-part snapshot in it. "Kill between lock and marker" is a unit test (a lock file left without a lock held). **Tester files, mechanical edits only:** `acceptance_0096_tester.rs`, `acceptance_yccg_a0_tester.rs`, `acceptance_yccg_a0_probe_tester.rs` skip `curvyo-data.toml` and `lock` in their data-directory comparisons (every start now writes them).
- **A5:** `Rate` is sent before any `Hello`, so a client of protocol 3 reads a malformed frame and closes. Only a proof whose signature fails counts as a failed proof.
- **A6:** `Nack` reasons 1 `rate`, 2 `store` (`full` will be 3, a4). **The room probe always speaks protocol 3** (`PROBE_PROTOCOL_VERSION`, Proposal) instead of a fallback: its three frames are protocol 3's and a sans-I/O probe cannot reconnect itself. The session's fallback test is `tests/protocol_fallback.rs` (a stand-in relay that refuses `Hello{4}`). **A failed store write rebuilds the room from what its files hold** (`Store::index`, read-only) instead of undoing the relay's change; a failed backup write reloads the backups and closes their connections. Store-failure tests: `relay_rules.rs` and the read-only directory at hub level (`hub_tests.rs`), no socket test. `SessionEvent::NotStored` is ignored by the wasm glue (the message comes with Q5); the session sends a `Nack`ed push again after `NACK_RETRY_MS`.
- **A8:** `name`, `web`, `log_level`, `discovery` are parsed and checked but not used yet (a2, a3, e2); `discovery` defaults to `true` (Proposal). No setting is a secret yet; an unknown key in the file is refused, unknown `CURVYO_SYNC_*` variables are not looked for. `PublicUrl` lives in `public_url.rs` (a2 builds on it). `toml` is a new edge of `curvyo-sync-server`, already a workspace dependency.
- **A9:** the admission timer runs on the 1 s hub tick with one tick of look-ahead: a silent connection is closed between 9 and 10 s after its accept. The 200-socket test asserts the structure (16 held, 184 refused `rate`, the device of another address admitted and synced); **the hub's CPU time is not measured** (there is no server-side `cpu_time` helper). The stand-in proxy is a socket bound on `127.0.0.3` that sets the header.
- **Size limits not met, pre-existing:** `frame/codec.rs` was 531 lines and is 561 (the `Nack` arms), its `encode`/`decode` and `admission.rs` `genesis_or_claim` were already over 60 lines.

- **Fix round 2026-12-11 (architect review, tester defects):**
  - B1: `Rate` and `Busy` before admission make a protocol 4 session reconnect with its backoff (`client/inbound.rs`); a protocol 1 to 3 client over the rate or hit by a store failure is closed without a frame. Test `a_limit_refusal_is_retried_and_then_admitted` (`tests/protocol_fallback.rs`).
  - B2: a connection routed to pairing or backups stays counted (`Relay::hand_over`, `Limits::untimed`); a backup connection keeps the admission timer, a pairing one is bounded by its slot. Test `a_silent_backup_connection_stays_counted_and_is_closed` (`tests/strangers_socket.rs`).
  - B3: after any failed room write the room is read back from its files (`Store::rescan`, `room_scan::read_room`, read-only), so the places and the relay follow the disk whatever step failed; `append_at` refuses a file shorter than its good length. Test `a_store_behind_its_memory_is_read_back_and_opens_again` (`hub_tests.rs`).
  - S2 `writing` reset in `tick`, `disconnect`, `connect_from`, `hand_over`; S3 the closes after a failed write are carried out; S4 `name`, `web`, `log_level`, `discovery` dropped until a2, a3, e2; S5 an `http://` `public_url` only for a loopback host; S6 an IPv6 source is its /64; S7 known gap (security document §12.3, debt entry); S8 security document fixed.
  - S1 not done in a1: debt entry "Production serves from disk, the simulators from memory"; **the `sim_*` suites go through `restore_index` before a4**.
  - Nits: `relay/store_failure.rs` split from `guard.rs`; `limits.failed_proof_window_ms` is a setting; the hub's look-ahead applies to the admission timer only (`Relay::tick(now, ahead_ms)`); a leftover `curvyo-data.toml.tmp` is removed; the codec split is a debt entry.
  - Tester defects: the data directory is opened (lock, marker) **before** the server binds, and a newer format is refused before anything is written, the lock file included (ADR rz9m note differs from the architect's text on this, said there); an unknown flag is echoed by its name only. My own tests missed these: they checked the exit code and the message, compared only the files that existed before (so the new `lock` passed), and never looked for the listen line; they do now.
  - `gap_20_mib_record_is_served_over_a_socket_byte_equal` and `control_1_kib_asset_reaches_a_joiner` fail in the tester's `Plain` helper, not the server: the member `a` is not stepped while `b` joins, so nobody answers `WaitingForMember` (COOP-JOIN A), and for 20 MiB the helper's `connect_async` keeps tungstenite's default 16 MiB frame limit while the server sends the record as one frame. Both pass with `a` stepped in the loop and `connect_async_with_config` at 65 MiB (checked with a temporary copy; the tester file is unchanged).

- **Fix round 2 2026-12-11:**
  - Defect 4 fixed: a connection over a limit is not counted and is refused at its first frame (`Relay::connect_from` keeps it in `refusing`, `guard.rs` `refused_at_first`): a protocol 4 `Hello` gets `Refused{rate|busy}` and a close, a protocol 1 to 3 `Hello` or any other first frame a close without a frame, silence for `REFUSED_HELLO_WAIT_MS` a close without a frame at the next tick. `connect_from` now returns only the connection. My socket tests now send a `Hello` first.
  - Defect 5 not changed in the server: `c9_silent_backup_connection_counts_and_is_closed_within_10_s` sends a `BackupGet` for an id the server does not hold, which the server answers at once with `Refused{unknown}` and a close ("one request, one answer", ADR 0040 decision 13), so the connection is no longer held and rightly no longer counted when the 17th connects 500 ms later. Only a backup *write* (`BackupBegin`, then waiting for the `BackupPut`) is a silent backup connection; my test `a_silent_backup_connection_stays_counted_and_is_closed` uses `BackupBegin` and passes, which is why it did not show this. Minimal correction of the tester test: send `BackupExchange::delete(&[0x5a; 32]).first_frame()` (a `BackupBegin`) instead of `BackupExchange::read(&[0x5a; 32]).first_frame()`.

### a2 Cloud in the browser behind your proxy (commits: 1 web and headers, 2 frontend, 3 proxy examples and harness, 4 docs and acceptance)

- [x] W1 `web.rs` (hand-written, no dependency, 1zr0 decision 3): `web` directory setting,
      `version.txt` check with the one static notice on a missing or foreign version (relay keeps
      working), path normalisation, no listing, the content-type table, `immutable` for hashed names
      and `no-cache` for `index.html`, read from disk per request; `frontend` build writes
      `version.txt` (build script step). Tests first: `..` and encoded traversal, symlink out of the
      directory, unknown extension, mismatch notice, relay path `/` unchanged by a WebSocket upgrade.
      Criteria 2, 3.
- [x] W2 `public_url.rs` rules and headers (49wc decisions 2, 4): CSP (`default-src 'self'`,
      `script-src 'self' 'wasm-unsafe-eval'`, `connect-src 'self'`, `frame-ancestors 'none'`;
      implementer lists any further source the build truly needs, never another origin),
      `X-Content-Type-Options`, `Referrer-Policy`, `Strict-Transport-Security: max-age=31536000`
      only when `public_url` is `https://`, never `includeSubDomains` or `preload`; no `Set-Cookie`
      anywhere in slice a; `/.well-known/curvyo-cloud` answers `{name, protocols, login: off | optional | required, public_url?}`
      (1zr0 decision 2, aligned on 2026-12-09).
      Tests first: header table per mode, HSTS present or absent, a request to the port gets HTTP
      and never TLS, well-known body golden. Criteria 2, 3, 4.
- [x] W3 (A-UI) Frontend on a cloud origin: the server address defaults to the page origin (`wss://` for
      an https page; `ws://` only for the loopback hosts, decided by R1's `check_encrypted`, not by a
      second rule); the `needs-tls` text is replaced by "This cloud needs https for browsers" with the
      guide link when `!window.isSecureContext` (still possible when an operator's proxy serves the page
      over plain HTTP on a LAN: the server cannot know); the app reads `/.well-known/curvyo-cloud` only
      over https or loopback (R1 first); when it names a `public_url` different from the page origin the
      app says to open the cloud at that address (CSP forbids connecting elsewhere; pairing binds the
      address text). Edits in `useDevices.ts` (~line 1011) and `useSyncedWorkspaces.ts` (~line 650).
      Criterion 3 audit: a test that the built `dist` holds no `http(s)://` URL to another origin, and one
      Chromium run with the network log in the foreground (tester). Vitest first for the address rule and
      the three texts. Criteria 2, 3, 7.
- [x] W4a Proxy example files, host-installed proxies, each a tested file (49wc decision 8), in
      `docs/guides/proxy-examples/`. All keep the hop on loopback (server on `127.0.0.1:8787`,
      `trusted_proxies = ["127.0.0.1/32"]`): nginx (upgrade headers, `proxy_http_version 1.1`, timeouts
      300 s, `client_max_body_size 64m`, `X-Forwarded-For`); traefik v3 (file provider on the host,
      router, entry point `forwardedHeaders.trustedIPs`); Caddy for a LAN box (`reverse_proxy
      127.0.0.1:8787`, internal CA for a `.lan` name, ACME for public); and the container variant of
      each: the proxy in the server's network namespace (`network_mode: "service:cloud"`; E1b ships the
      full compose file with Caddy). A bridge-network compose file is **not** an example any more (49wc
      decision 6). Each file is the one the harness uses. Criteria 2, 4, 109.
- [x] W4b Kubernetes example with the TLS sidecar (the recommended setup, Frage 4vp1; security document
      §12.5 is the sketch; the tested files follow it; the config sets `listen = "127.0.0.1:8787"`
      explicitly): Deployment (`replicas: 1`, `strategy: Recreate`,
      `ReadWriteOnce` volume, server on `127.0.0.1:8787`, `nginx-unprivileged` sidecar on 8443 with
      `ssl_protocols TLSv1.2 TLSv1.3` and the `default.conf` of §12.5, probes
      `exec: curvyo-sync-server healthcheck`), a cert-manager `Certificate` from a cluster-internal CA
      issuer, a Service to 8443, an ingress-nginx Ingress with `backend-protocol: "HTTPS"`,
      `proxy-ssl-verify: "on"`, `proxy-ssl-secret`, `proxy-ssl-name`, `proxy-ssl-server-name` and the
      timeout and body-size annotations, a NetworkPolicy admitting only the ingress controller, a
      ConfigMap for the config (`trusted_proxies` = `127.0.0.1/32` and the ingress pod range) and the
      client secret as a mounted file. The guide's notes: certificate renewal (nginx reads the Secret at
      start: a rollout or a reloader), a mesh with mTLS or an encrypted CNI as the alternative with
      an explicit non-loopback `listen` (the operator's responsibility, said in plain words, X5),
      Prometheus through a second sidecar port. Criteria 2, 4, 109.
- [x] W5 Proxy harness. A test client (`curvyo-sync-server/tests/proxy/`) that, through a given
      https address, loads the web app (checks `isSecureContext` in a Chromium step done by the
      tester, otherwise the headers), opens `wss://` and runs the real protocol: a genesis, a push
      of a message just under `MAX_MESSAGE_LEN` (64 MiB minus the frame head; a message of exactly
      64 MiB is refused by design, open point 6), a second connection receiving it, a 10-minute
      idle session kept alive by `Ping`, and the forwarded-address check (two source addresses on
      loopback `127.0.0.2` and `127.0.0.3`: 16 idle sockets from the first saturate only that source
      through the proxy, the second is admitted). CI: `.github/workflows/proxy-examples.yml`,
      nightly profile, runs nginx, traefik and Caddy as containers in the server's network namespace on the
      runner and the Kubernetes example (ingress-nginx, cert-manager, the sidecar) on `kind`; **none of this can run on this machine** (see test environment); the gate keeps a
      parse or lint check of each file. Criteria 2, 109, and the plan rule that 49wc decision 8 is
      tested, not just written.
- [ ] W6 Acceptance (tester): 2 (every example, by the harness plus one browser per example by hand:
      secure context, `crypto.subtle`, `wss` sync; **and the machine's plain LAN address answers nothing**),
      3, 4 (also: a TLS handshake to the server's port gets no TLS answer), 7 (`0096` criteria 33 to 40 on the
      server's origin), 15 (`W` leg: capture at the cleartext port behind the proxy; a capture of
      TLS bytes proves nothing, so the test records at the plain port or runs the Chromium journey
      against the plain port on localhost, and says so).
- [x] W7 Docs: the guide's proxy section (the host examples and the Kubernetes sidecar with their
      trade-offs, the loopback default and the operator's responsibility for the hop (49wc decision 6, criterion 129),
      forwarded headers and `trusted_proxies`, cookie flags and HSTS advice for the day accounts exist,
      why a browser or an app on another computer needs the proxy and `public_url`, the
      `http://localhost` exception); hand-built `Dockerfile` copies the web directory; debt entry "The
      cloud's proxy-to-server hop is plain HTTP" rewritten ("loopback by default; an address the operator
      binds on purpose makes the hop's encryption his responsibility, X5"); security document C17, §6 proxy rows and §12.4 rows 6,
      8 and 10 moved from "Planned" to Built where the guide's rules are tested, `public_url` constants in
      Appendix A. Criteria 17, 120.

#### a2 build notes (implementer, 2026-12-11): deviations from the plan

- **Not done:** W6 (tester). The spec's `Status` line and the `specs/README.md` row are left for the PR (PO, lead). `docs/design-system.md` rows for the cloud-origin parts are left for the UX engineer (ux-notes 9).
- **Never ran here:** nginx, traefik, Caddy, docker, kind and kubectl do not exist on this machine. The example files were written and are only parsed and linted in the gate (`curvyo-sync-server/tests/proxy_examples.rs`; the YAML files were also parsed once with PyYAML by hand). The new nightly workflow `.github/workflows/proxy-examples.yml` (host proxies with `--network host`, socat TLS bridges bound to `127.0.0.2` and `127.0.0.3`, Kubernetes on kind) has never run. The harness's `real_proxy_` tests (64 MiB minus 1,025 bytes, the 10-minute session, the forwarded address through a real proxy) never ran; in the gate the harness runs against a stand-in proxy (`tests/proxy/mod.rs` `stand_in`: a 4 MiB record, the web app's headers, and the forwarded address with and without the proxy listed). No browser was run (the tester's Chromium step).
- **W1:** the content-type table adds `otf`, `ttf`, `txt`, `bin`, `gz`, `onnx` (the editor's fonts, word lists and OCR model in `dist`); a file without an extension (the `LICENSE` files in `dist`) and any other type answer 404. A segment starting with `.` is refused, so no hidden file is served (`/.well-known/curvyo-cloud` is its own route). Files are streamed in 64 KiB chunks (`web_response.rs`), which needs `http-body` as a direct dependency (already in the tree through axum, MIT; axum re-exports the trait but not `Frame`) and tokio's `fs` feature. The notice is the UX notes 5.4 text, answered with 503 **(Proposal)**; ADR 1zr0 decision 3 words it "The web app of this cloud is missing or of another version". The web directory defaults to `web/` beside the executable. The frontend build writes `version.txt` with `curvyo-sync-server`'s version from its `Cargo.toml` (a vite plugin in `vite.config.ts`).
- **W2:** headers live in `headers.rs` (not `public_url.rs`), added to every answer, the 101 of the upgrade, `/healthz` and the notice included. CSP sources beyond the four of ADR 1zr0: `style-src 'self'`, `img-src` and `font-src 'self' data: blob:`, `worker-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'` (as the desktop CSP; no other origin). The setting `name` came back for the well-known document; it defaults to the host of `public_url`, else "Curvyo cloud" (fix round; the machine's host name is never read or sent, ADR 49wc decision 10 note). `scripts/check_docs.py` now takes a string literal whole, so the CSP's `;` does not cut its Appendix A row (self-test added).
- **W3:** the page's place (`lib/cloudOrigin.ts`, `hooks/useCloudOrigin.ts`): the origin's relay address is `normalize_server_address` of the origin with the port written out (port 80 for a bare `http` origin), accepted only when `check_server_address` is empty; the well-known document is fetched by a relative path, only by a secure browser page with an accepted origin. On the cloud the tab's server is the origin (stored, the row read-only with Copy, ux-notes 5.1; no QR, that is a3). **`needs-tls` is kept** for the mixed-content case of ux-notes 3.1 (an https page with a loopback `ws://` address); the insecure context gets its own text "This cloud needs https for browsers." **(Proposal**; ux-notes 5.2 said the `needs-tls` key gets it, 3.1 that it stays). Where the page is insecure or the cloud names another public URL, the Server row and Join are absent and My devices shows the line with its link in place of Add device and Restore with passkey; the guide link is `https://github.com/curvyo/curvyo/blob/main/docs/guides/sync-server.md#behind-a-proxy` (a navigation the maker starts). Texts in `curvyo-ui-core/src/cloud_text.rs`. **Criterion 3 audit:** a dist without any other-origin URL is impossible (XML namespaces, licence texts, QR templates inside the wasm module), so `frontend/scripts/distOrigins.ts` fails on any host not on a reviewed list, each with its reason; it runs in CI after `npm run build` and in `tests/cloudOrigin.test.ts` when a `dist/` with `version.txt` exists. Two listed hosts are real requests the maker can start: `models.curvyo.org` (AI models) and `raw.githubusercontent.com` (online library); the CSP blocked both on a cloud; `models.curvyo.org` is allowed since 2026-12-12 (Frage fhad A, see the note below), `raw.githubusercontent.com` stays blocked and the browser build never fetches it.
- **W4a, W4b:** one `cloud.toml` for the host examples; each proxy also as a compose file with `network_mode: "service:cloud"`; Caddy also as `Caddyfile.public` (ACME). The Kubernetes example is a kustomization whose ConfigMaps are made from `cloud.toml` and the sidecar's `default.conf`, so both are real files the gate parses; the image is the hand-built `curvyo-sync-server:local`; the Ingress names a public TLS secret the operator provides; trusted_proxies holds kind's default pod range `10.244.0.0/16` as a placeholder. **The client secret file is left out**: no secret setting exists before b1. **The probes run `curvyo-sync-server healthcheck`, so that subcommand (E1a) is built here** (`src/healthcheck.rs`), pulled forward **(Proposal)**: the server listens on the pod's loopback, where an `httpGet` probe cannot reach.
- **W5:** the harness is `tests/proxy/mod.rs` plus `tests/proxy_harness.rs`; it speaks plain HTTP to an entry point and CI's socat bridges carry it into TLS (no TLS client dependency in the tests). The `real_proxy_` tests return at once without `CURVYO_PROXY_ENTRIES`; in kind the forwarded-address test is left out (the ingress sees the node's gateway for every client). The traefik v3 `readTimeout` default may cut a long WebSocket; the example sets none, and the nightly 10-minute test is what will show it.
- **W7:** the guide gains "The web app" and "Behind a proxy" (the four examples with their trade-offs, the shared requirements, forwarded headers, the hop, Kubernetes, cookies and HSTS for later) and `healthcheck`; the Kubernetes paragraph points to the example. The hand-built `Dockerfile` copies `frontend/dist` to `/usr/share/curvyo-cloud/web` (the build must run first; `Dockerfile.dockerignore` lets only `frontend/dist` in) and sets `CURVYO_SYNC_WEB`. The debt entry on the hop was already rewritten in a0; a2 adds a note, and two entries (model and catalogue downloads on a cloud's origin, no validator on web files). Security document: C17, §5.2, §6 (a new row: anyone who reaches the address), §12.4 rows 6, 8 and 10, the HTTP answers paragraph, §12.5, Appendix A rows for every new constant.
- **Tester files, mechanical edits only:** `curvyo-sync-server/tests/acceptance_yccg_a1_tester_start.rs` `c100_settings_without_a_feature_are_refused_as_unknown_keys` no longer lists `name` and `web` (they are settings now). Implementer files: `tests/relay_socket.rs` whitelists the new web line; `frontend/tests/plainAddressUi.test.ts` gives its collaboration stub `cloud: none`.

- **Fix round 2026-12-11 (architect review, tester defects):**
  - Should-fix 1: `distOrigins.ts` takes off a reviewed name only a following `http`, `https`, `ws` or `wss` (the next URL glued on in the wasm module); any other glued text must be listed as it appears (`example.commodule`, `id.gs1.orgassertion` now are, with their reason); `ws(s)://` URLs are found too.
  - Should-fix 2: the Kubernetes example has a `startupProbe` (the same exec, every 10 s, 60 tries) before the liveness probe counts.
  - Should-fix 3: the traefik example sets `readTimeout = "0s"` on the entry point (v3's 60 s default can cut a WebSocket).
  - Should-fix 4: the online library is desktop-only everywhere; `raw.githubusercontent.com` is listed as a compiled-in constant the browser build never fetches; the debt entry keeps only the AI models (Frage fhad, default B: as built).
  - Should-fix 5: `name` defaults to the host of `public_url`, else "Curvyo cloud" (`well_known.rs` `cloud_name`, `PublicUrl::host`); nothing reads `/proc` or `/etc/hostname`. Guide, security document §6 and the ADR 49wc note follow.
  - Verify item, **Proposal**: `connect-src 'self' blob:`. `TestPhoto.tsx` reads back an object URL it made (`fetch(blobUrl)`), which `'self'` refuses; a `blob:` URL is no network request, criterion 3 holds. Test: the exact CSP in `tests/web_socket.rs`; security document (HTTP answers paragraph, Appendix A row) and the ADR 1zr0 note. **Seven tester tests fail on it** (`acceptance_yccg_a2_tester.rs` `check_security_headers` expects `connect-src` to be `'self'` alone); the tester decides. The desktop CSP has the same gap (not changed here).
  - Nits: `%` escapes must be two hex digits (`%+1` refused); `WebApp::open` runs in `spawn_blocking`; the routes and `AppState` moved to `routes.rs`, the relay WebSocket to `socket.rs` (`server.rs` 234 lines); `healthcheck` uses a current-thread runtime; the "Open it there" link is the origin of an `https` public URL only (any other is not followed); the NetworkPolicy admits only the controller's pods and `kubernetes/cloud.toml` says the pod range is safe only while it is enforced; the guide says the server's user must not own `web`. `http-body` stays (the optional replacement not taken).
  - ADR notes of 2026-12-11 in 1zr0 (decisions 3, 4), 49wc (decision 10), rz9m (decision 7). ADR 0076 decision 4 was left as it was then (Frage fhad open; answered A on 2026-12-12, see below).
  - Tester defects: D1 (`http://cloud.example.test` refused as `public_url`) is a1's accepted rule (ADR 49wc decision 2 note, http only for a loopback host); D2 (`[::1]` unanswered) follows the default listen `127.0.0.1:8787` (customer, Frage 4vp1). No code change.
  - Frage fhad, what the maker sees today on a cloud's origin (read from the code, not run in a browser): the blocked `fetch` rejects, `downloadModel` returns `unreachable`, and the AI row shows "Model host not reachable. Everything else keeps working and stored results still burn." with **Try again** (not an alert line); the browser console logs the CSP violation. Not raw and not silent, but it names the wrong cause.

- **UX fix round 2026-12-11 (UX review `APPROVE WITH CHANGES`):**
  - Should-fix 1: after a copy the Copy button shows `Check` and a hidden `role="status"` says "Copied" for 2 s; name and tooltip stay "Copy address" (`lib/copyFeedback.ts`, `CloudAddressRowView`). Tests: node's mock timers in `cloudOrigin.test.ts` (the frontend has no Vitest; `node:test` is its runner) and a render of both states in `plainAddressUi.test.ts`.
  - Should-fix 2: every "elsewhere" place shows the line; only an `https` public URL gets the "Open it there" link (`lib/cloudOrigin.ts` `elsewhereLink`), and `CloudLineView` draws the link only with an `href`.
  - Nit 3: My devices has no divider while the cloud line stands (it is the last block).
  - UX run: while the cloud line stands (insecure page, or the cloud names another address) the page opens no relay socket at all: `lib/relaySocket.ts` `holdRelaySockets`, set from `holdsSockets(place)` in `useCollaboration` (and at once for an insecure page in `useCloudOrigin`); `openChecked` and `relaySocketFor` then build none (a failed attempt, retried by its owner). Test with a counting socket class in `plainAddressUi.test.ts`. A socket opened in the first tens of milliseconds before the well-known answer arrives is not closed by the hold.
  - Nits 4 and 5: one debt entry for the cloud line and the a0 plain-address notice (announced on every visit; read-only rows not labelled); no code now.
  - The UX engineer's edits of `ux-notes.md` (5.1 to 5.4) and `docs/design-system.md` (row "Cloud origin") go in with the docs commit; ux-notes 5.2 now agrees that `needs-tls` stays for mixed content.

- **Frage fhad answered A (2026-12-12, customer):** `connect-src 'self' blob: https://models.curvyo.org` in `headers.rs` (the literal; the crate does not depend on `curvyo-imageai-core`, whose `MODEL_HOST` it equals, named in the doc comment); no other directive or host changes. The tester's `check_security_headers` allows that origin in `connect-src` only, exactly once, and its self-test also refuses the host in another directive, `huggingface.co` and a look-alike suffix; `web_socket.rs` pins the exact string; `distOrigins.ts` and the dist test comments say the host is allowed on a cloud. The frontend needed no change: `modelDownload.ts` already sends `credentials: "omit"` and `referrerPolicy: "no-referrer"`, a2 added no cloud-specific model text, and the generic "Model host not reachable." row stays. The debt entry "AI models on a cloud origin" is removed; the earlier "names the wrong cause" remark above no longer applies. Documents: security document (§6 row, §12.4 rows 6 and 24, HTTP answers paragraph, Appendix A), `sync-server.md`, ADR 1zr0 decision 3 and ADR 0076 decision 4 (dated notes), spec criterion 3 and its "Changes to accepted decisions" row.

### a3 Desktop finds the cloud (commits: 1 move, 2 server and app, 3 UI and acceptance)

- [x] N1 (refactorer, Haiku) Move the Avahi advertise and browse code of
      `curvyo-connector-io::avahi` and the generic label and TXT helpers of
      `curvyo-connector-core::dns_sd` into **new crate `curvyo-dnssd-io`** (49wc decision 10; doc
      comment "It announces and finds DNS-SD services through Avahi."; dependency `zbus`, locked;
      service type a parameter). Updates: workspace members, `deny.toml` AGPL first-party exception
      (as `curvyo-sync-server`), the `dependency-edges` job of `ci.yml` (today it asserts exactly two
      edges for `sync-server`; it becomes crypto-core, sync-core, dnssd-io, and later account-core),
      Renovate `zbus` group. The connector's own tests and the fake-Avahi test bus move with the
      code and stay green; no behaviour change.
- [x] N2 Server announce: `discovery` setting (default on) and **only when `public_url` is set** (a cloud
      without one announces nothing and never its plain port); `_curvyo-cloud._tcp`, the port of the
      public URL, TXT exactly `txtvers`, `proto`, `name`, `url`; one `advertise-unavailable` log line
      without D-Bus; console prints the address. Tests first: the fake Avahi bus asserts type, port, TXT
      keys and nothing else (no machine, user or document), with and without `public_url`. Exception X2
      is confirmed by the customer (2026-12-09). Criteria 5, 130.
- [x] N3 (A-UI) App list and confirm: `curvyo-app` browse command through `curvyo-dnssd-io` (listed within
      10 s on Linux), "Connect to a Curvyo cloud" list showing name and https address; the confirm shows
      name and address. There is no plain-link notice (a plain link is refused by R1). On confirm and not
      before (R-SYS-007) the host reads `https://<public url>/.well-known/curvyo-cloud` (R1's check first:
      https or loopback only) and, when it names a different `public_url`, uses that and says so. The app
      does **not** move a stored LAN `ws://` address by discovery: that is "Change address…" (R5, ADR 7xv5
      decision 4). Where discovery does not exist the list says so and the address is typed. Tests first:
      Vitest for list states and confirm text, `curvyo-ui-core` strings, a counting server that sees no
      connection before the confirm and no plain request ever. Criterion 5.
- [x] N4 (A-UI) The web app's "Connect a device" page shows the cloud's address with a QR code drawn by
      the frontend (decided by the lead: the workspace's own Rust QR encoder through the wasm
      session, no npm package, no new encoder); `design-system.md` rows. Criterion 5.
- [ ] N5 Acceptance (tester): 5 (listing time, announce content including `url`, nothing before the
      confirm, public URL taken over, no plain request), 130 (browse with and without `public_url`, every
      field listed), 6 with `A` and `B` connecting by discovery and by
      address; the guide's discovery section; the container limits written down (host D-Bus and
      host networking; off in Kubernetes). Windows and macOS rows are a manual checklist.

#### a3 build notes (implementer, 2026-12-12): deviations from the plan

- **Not done:** N5 (tester). No browser was run, so the cloud finder and the QR toggle are tested by server-side rendering and node tests only, not looked at. Real Avahi was not run on this machine: the announce tests use a fake Avahi on a private `dbus-daemon`; the browse of the cloud list is tested by feeding `Event`s (the fake bus of the connector's browse tests was not copied a third time). Windows and macOS: the app builds the stub (`available: false`), not run here. The spec's `Status` and the `specs/README.md` row are left for the lead.
- **N2:** `discovery` setting (file key, `CURVYO_SYNC_DISCOVERY`, new flag `--discovery <true|false>`; only `true` and `false` are values). `curvyo-sync-server/src/announce.rs` decides what is announced (`Plan`: off, no public URL, this computer, URL too long, announce) and holds the advertiser; `Server::start_on(config, log, bus)` takes the bus (the tests' private bus), `Server::start` uses the system bus. The announcement starts after the relay is ready and is freed first in `shutdown`. Start lines: "discovery: announcing _curvyo-cloud._tcp as "<name>" at <url> (port <p>), with txtvers, proto, name and url"; "discovery off: this cloud is not announced on the network"; "public URL is this computer only: nothing is announced on the network" (an `http://` loopback public URL); the existing "No public URL set: login and discovery are off." stays. One line `advertise-unavailable: <reason>` in the log. **(Proposal)** A public URL whose `url=` record would exceed one 255-byte TXT string is not announced (never cut) and the start line says so. `PublicUrl` gained `port()` (written port, else 443; 80 for `http`) and `is_loopback()`. The server's `curvyo-*` edges are now crypto-core, dnssd-io and sync-core; `ci.yml` `dependency-edges` and its comment are updated.
- **Where the helpers went (N2):** the service type `_curvyo-cloud._tcp`, `txtvers`, the four TXT strings, the caps (label 63 bytes, a TXT string 255 bytes: `name` is cut, `url` is refused) and the reader of a found cloud's TXT strings are `curvyo-sync-core/src/discovery.rs` (moved there in the fix round after the architect review: domain format, pure, wasm-safe; `curvyo-dnssd-io` is Linux-only again). `curvyo-connector-core::dns_sd` keeps its own `cut` and caps (a connector core crate does not depend on sync-core); the duplicate is six lines.
- **Tests that started a server with a `public_url`** (`web_socket.rs`, `proxy_harness.rs`, `acceptance_yccg_a1_tester_start.rs`, `acceptance_yccg_a2_tester.rs`) now also set `CURVYO_SYNC_DISCOVERY=false`, so a developer's real Avahi never announces a test server; mechanical edits in tester files, plus `discovery` removed from the "unknown keys" lists of `config_tests.rs` and the tester's `c100_settings_without_a_feature_are_refused_as_unknown_keys` (`#[allow(clippy::single_element_loop)]`). The fake-Avahi helper `tests/support/dbus_bus.rs` is a copy of the connector's (`curvyo-connector-io/tests/common/dbus_bus.rs`, with the `mdns` feature gate removed): two copies of 465 lines are a debt for a refactorer (one shared test helper).
- **N3 split:** the host (`curvyo-app/src/cloud_discover.rs`) browses through `curvyo-dnssd-io` (commands `cloud_discover_start`, `_read`, `_stop`; one row per instance through connector core's `Roster`, its `address` field holding the announced URL) and makes the confirm request (`cloud_confirm`): rule first (`https` only, `check_encrypted`, `normalize_server_address`), then `UreqTransport::get_once` (new in `curvyo-storage-io`: no redirect, no token, https only, 16 KiB); the desktop CSP allows no `https:` connect source, so the request cannot be the webview's. `curvyo-app` gained `curvyo-sync-core` (pure) and, on Linux, `curvyo-dnssd-io`. The page (`frontend/src/lib/cloudFind.ts`, `components/panel/CloudFinder.tsx`) holds no text and no rule of its own: words from `curvyo-ui-core/src/cloud_find_text.rs` (through `cloud_find_texts_json` and three sentence functions), the rule from the wasm module. `InlinePickList` gained `disabled` rows (second line in `--field-invalid`, `aria-disabled`, `aria-description`, no pick), `emptyAction` and `initiallyOpen`; `createFindSession` takes the command names.
- **N3 deviations (Proposal):** (1) Only `https` announcements can be picked; an announced `http://localhost` passes `check_encrypted` but another computer announcing "localhost" is nonsense, so it is disabled like any plain entry (ux-notes 6.1 says "not `https://`"). (2) After Cancel the list opens again (a fresh search); a pick closes the list and so ends the search. (3) "Searching..." lasts until Avahi's `AllForNow` or 10 s; the host's search limit is 10 s, not the connector list's 3 s. (4) The list sits under the Server field **and its reachability line** (the field, its label and the line are one block in `SettingField`); ux-notes 6.1 wants the list above the reachability line. (5) On a failed confirm "Try again" shows only for "Cannot reach"; "not a Curvyo cloud" has none. (6) A 404, a redirect or any other answer but 5xx and a lost connection reads "not a Curvyo cloud".
- **N4:** `curvyo-ui-core/src/cloud_qr.rs` makes the code with `curvyo-codes-core`'s `encode` (level M, the QR holds `https://host[:port]` derived from the relay address, port 443 omitted) and returns SVG path data (runs of dark modules, 4-module quiet zone); `cloud_qr_json` in `curvyo-editor-wasm/src/wasm_cloud.rs`; the toggle and the 160 px square are in `CloudOriginParts.tsx`. Not scanned with a real reader or decoder; the test reads the path data back and compares it module for module with the encoder's grid.
- **Docs:** security document §12.4 rows 22 and 23 and the new block "Row 23 in full" (exact TXT content, what a listener on the LAN learns, the confirm's request), X2 wording for the cloud's `name`, Appendix A (`curvyo-sync-core/src/discovery.rs` constants, `curvyo-app/src/cloud_discover.rs` `WELL_KNOWN_MAX` and `WELL_KNOWN_PATH`); `docs/guides/sync-server.md` "Finding the cloud" (records, loopback and long-URL cases, container limits: host D-Bus socket and `--network host`, off in Kubernetes); `proxy-examples/kubernetes/cloud.toml` sets `discovery = false` (checked in `proxy_examples.rs`); ADR 49wc notes of 2026-12-12; `docs/design-system.md` rows "Connect to a Curvyo cloud (yccg a3)" and "Cloud address QR (yccg a3)".
- **Architect review fix round (2026-12-13):** items 1 to 5 and 7 done as written: records moved to `curvyo-sync-core::discovery`; the reader drops control and bidi characters from `name` (`clean_name`, fallback the label cleaned the same way, then the address) and keeps the first of a repeated key; `CloudFinder.tsx` shows the normalised address in the tooltip; `TooLarge` is "not a Curvyo cloud"; `config.rs` doc comment; the app's tests are in `cloud_discover_tests.rs`. The confirm returns no name from `/.well-known/curvyo-cloud` (only the address), so that name is shown nowhere; `discovery::clean_name` is the one filter if it ever is. Item 6 (the spec's reading of criterion 125) is the product owner's; the test `a_refused_public_url_gets_no_byte_and_the_confirmed_address_stays` covers the behaviour. `browse.rs::run` stays as moved.

#### a3 tester notes (tester, 2026-12-13)

- Acceptance tests: `curvyo-sync-server/tests/acceptance_yccg_a3_tester.rs` (17 tests: criteria 130,
  5 announce, listing, nothing sent before the confirm, name limits, hostile names, criterion 6 with
  one typed and one discovered device) and `curvyo-ui-core/tests/acceptance_yccg_a3_tester.rs` (6
  tests: the QR of the public https URL read back with `rqrr` through `curvyo-codes-core`). Gate green
  (numbers in the tester report); the nightly profile runs the same 23 tests without a slow one.
- Not covered by a black-box test (the seam is missing): the app's list model, the confirm, the
  `/.well-known` read and the rule that a plain announced `url` is never pickable live in
  `curvyo-app/src/cloud_discover.rs` as `pub(crate)` functions. Their checks are that module's own
  unit tests, which the tester did not read or run as acceptance. Criterion 5 "a stored address is
  never rewritten by discovery" has no black-box test yet.
- Criterion 6 at protocol level only: the test cloud is plain loopback, so the TLS hop of the real
  path (proxy or ingress, `wss://`) is not exercised; the proxy examples have their own tests.
- Manual checklist (not run; Windows and macOS follow the connector's discovery, `0173`):
  1. Windows and macOS: the "Connect to a Curvyo cloud" control shows "Clouds cannot be found on this
     system. Type the address." and no rows; no request is made.
  2. Windows and macOS: a typed `https://` address works through the confirm; a typed `ws://` LAN
     address is refused with the criterion 125 text before any name lookup.
  3. Windows and macOS: the web app's QR code (Share tab, on the cloud's origin) decodes to the
     public https URL with a phone camera.
  4. Linux with a real Avahi daemon (not the fake): a cloud with `public_url` is listed within 10 s
     and a cloud without one is not listed.

### a4 Room full and delete from server (commits: 1 quota and delete in the relay, 2 admin and client, 3 UI and docs)

- [x] Q1 Quotas in `relay/quota.rs` (ADR 17n3 notes 2026-12-13): stored bytes counted from the relay's
      index (keyring entries, live record envelopes, current snapshot parts; file framing and staged
      parts not counted), quotas passed in by `Relay::set_quotas` (room quota default 2,000,000,000
      bytes, instance total unset); `Nack{full}` (reason 3) for a push; a snapshot upload admitted
      while the room after swap and prune is within the quotas or no larger (a full room can
      compact), else staged parts dropped and `Nack{client_id: 0, full}`; keyring entries never
      refused; `Usage` (tag `0x91`, `used u64 ‖ quota u64`, the room's own quota) after `Welcome` and
      on the tick when changed, at most once per 60 s per connection; protocol stays 4; a raised
      quota resumes without re-pairing. Tests first:
      simulator at the quota, others keep syncing what fits, nothing stored is lost, a compaction in
      a full room is admitted, a raised quota resumes. Criterion 11.
- [x] Q2 Instance settings store. **Decided 2026-12-13 (architect; notes in ADRs 1zr0, k68q, rz9m):**
      create `curvyo-account-core` now with only `settings` (`InstanceSettings`: `room_quota`,
      `total_quota`, defaults, validation) and `accounts_file` (the `accounts.json` codec, `format =
      1`, the exact text of the k68q note, golden file, empty accounts list); the server's
      `accounts_store.rs` writes `<data>/accounts/accounts.json` (temp, `fsync`, rename, directory
      `fsync`) at the first settings change, a missing file meaning the defaults. Data format 2
      declares that file (rz9m note), so b1 adds accounts and sessions with no move and no
      migration. The crate builds for `wasm32`, and `getrandom` is on its ban list from the first
      commit. Test first: round trip, golden, a quota survives a restart. Criterion 11.
- [x] Q3 `DeleteRoom{signature}` over `"curvyo-delete-room-v1" ‖ room ‖ nonce` by a current admin of
      the room (client tag `0x11`; the nonce is the connection's own `Challenge` nonce; admin is
      `Role::Admin` in the relay's keyring; otherwise `Refused{forbidden}`); tombstone
      `<data>/tombstones/<room hex>`, an empty file; `Refused{deleted}` (reason 12) to every
      connection; a later `Hello` for the id refused `deleted` once its `Proof` verifies; the
      directory removed at once. Store order (ADR 17n3 note 2026-12-13): `tombstones/` and its sync,
      the tombstone and its directory sync (commit point; a failure before it is a store failure,
      the room comes back and the requester gets `Nack{client_id: 0, store}`), then the room
      directory's removal (a failure is logged; the start finishes it before the room scan). New
      `relay/delete.rs`, `StoreOp::Delete`. Tests first: admin deletes, non-admin refused, replayed
      signature on a new connection refused (nonce), a stranger who knows the id cannot re-create
      it, the directory is empty of keyring, log and snapshot. Criterion 12. Security document:
      `curvyo-delete-room-v1` and tombstones to Built. **Data format 2** (ADR rz9m decision 1,
      2026-12-09): this task raises the current format constant to 2; the start migrates 1 to 2 under
      the lock, rewriting, copying and adding nothing (`tombstones/` is created at the first deletion),
      writes the number last and prints what it did. Tests first: A4's format-1 fixture migrates to 2
      byte-identical apart from the marker; a directory of format 3 is refused; a tombstone written
      under 2 survives a restart; the `tombstones/` directory exists only after a deletion.
- [x] Q4 `admin_socket.rs` in `curvyo-sync-server` (no `-ctl` crate): `<data>/admin.sock` mode
      `0600` (bound in `admin.sock.d` (0700), `chmod`, rename; peer uid checked), one JSON line each way
      as in ADR 1zr0's note of 2026-12-13, and `curvyo-sync-server admin rooms | delete-room <id>
      --confirm <id> | settings | settings set <key> <value>` with ux-notes 7.6's texts; `rooms`
      lists id, size, record count, device count, last activity only. Tests first: no output
      contains a name or content marker; mode `0600`; a confirm mismatch refuses with exit 2 and
      sends nothing. Criteria 12, 13.
- [x] Q5 (A-UI) Client and UI: the client handles `Usage`, `Nack{full | rate | store}` (a push
      nacked `full` is sent again at the next `Usage` with room or after 60 s; `client_id` 0 is a
      snapshot or deletion) and `Refused{deleted}` (terminal: no reconnect) in
      `curvyo-sync-core::client` and the `curvyo-editor-wasm` glue; texts in `curvyo-ui-core`; the
      usage in the Workspace block's tooltip and accessible description and the 90 and 100 percent
      lines (ux-notes 7.1, 7.2; the count only, no verbose hint labels); "Delete from server" in
      the Workspace block of the Share tab for an admin of the room (ux-notes 7.4, criterion 12),
      with the confirm naming what is deleted and what
      stays; "Deleted on the server" on next connect with the local copy kept and share-again as a
      new room; "the server cannot store". Tests first: ui-core string tests, Vitest for the states,
      a wasm test with the simulator for the deleted state. Criteria 11, 12, 16 (app).
- [x] Q6 Acceptance (tester): 11, 12, 13, 16, and 17 against the finished guide (quota, deletion and
      admin command parts); debt entry closes its quota half.

**a4 build notes (implementer, 2026-12-13).** Q1: `relay/quota.rs` (pure: `Bytes`, `Quotas`,
`ROOM_QUOTA_DEFAULT`, `USAGE_INTERVAL_MS`, the allowance and the due rule), `relay/usage.rs` (the
`Relay` side: `set_quotas`, `quotas`, `stored_bytes`, `Usage` after `Welcome` and on the tick); a
room keeps running counters of its live record bytes and snapshot bytes, the instance sum is added
up from the rooms only when a total is set **(Proposal)**. Nothing of Q1 reaches the server except
the `Usage` frame and `Nack{full}` going through the existing hub; the server still has to call
`Relay::set_quotas` (Q2 at start, Q4 on a change). The existing suites needed two changes:
`frames.rs` took reason 3 out of its malformed examples (it is `full` now), and two `relay_rules.rs`
assertions expect the `Usage` after `Welcome`. The simulator ticks the relay each step and gives a
`Usage` frame a fixed latency, so that no seed of an older suite draws a different schedule (one
tester test, `acceptance_0097_tester::a_leaver_whose_leave_was_lost_can_be_added_back`, asserts on
a state that A reaches by chance within a 20 ms latency window; an extra random draw exposed it).
Q2: `curvyo-account-core` (`settings`: `Bytes`, `InstanceSettings`, `SettingKey`, `QUOTA_MIN`,
`ROOM_QUOTA_DEFAULT`, `with` and `validate`; `accounts_file`: `encode`, `decode`, golden
`accounts_v1_settings.json`) and `curvyo-sync-server/src/accounts_store.rs` (`load_settings`,
`save_settings`, `quotas_of`, all public). The start reads the file before the hub starts and calls
`Relay::set_quotas`; it prints them on the `startup scan done` line (`room quota <n> bytes, total quota off|<n> bytes`; a line of its own would break the lifecycle-lines test of criterion 36); a damaged file stops
the start (a quota is never silently dropped). The crate has its own `Bytes`, as `curvyo-sync-core`
has; `quotas_of` converts. Q4 needs: validate with `InstanceSettings::with`, `save_settings` first,
then `Relay::set_quotas(quotas_of(..))` in the hub. The data format marker is still 1 here; Q3
raises it to 2 and so makes an a1 to a3 binary refuse a directory that holds this file.

**a4 build notes, Q3 (implementer, 2026-12-13).** `DeleteRoom` is `ClientFrame::DeleteRoom`
(`frame/codec_client.rs`), the refusal is `RefusalReason::Deleted` (12), the relay side is
`relay/delete.rs` (`delete_room_message`, `Relay::delete_room` for the operator, `Relay::tombstoned`,
`Relay::with_tombstones`, `StoreOp::Delete`). The challenge nonce is kept in `Stage::Proven` and
`Stage::Admitted` (no side map). A protocol below 4 sending `DeleteRoom` is refused `protocol`. The
tombstone set is checked in `admission::proof`, after the signature verifies, so a stranger gets
`deleted` and the genesis stage is never reached. **Clarification of ADR 17n3's order (Proposal):**
the relay forgets the room and closes every connection of it at once, the requester included; when
the store write fails the shell's existing failure path reads the room back (`store_failed` takes the
id out of the set) and the requester is sent `Nack{0, store}` from `undo_deletion`, before its close
(the connection itself cannot stay: the relay already forgot it); the other connections reconnect
and find the room. `Store::delete_room` returns the removal step's failure as a value (the hub logs
it, the deletion stands); `Store::open` finishes pending removals before the room scan and reads the
tombstone ids (`Store::tombstones`). `MemoryStore` gained `tombstones`. `room.rs` was 515 lines: the
snapshot upload handlers moved to `relay/room_snapshot.rs` (440 and 101 lines). Data format 2:
`DATA_FORMAT` is 2, `Opened::Migrated` is a directory marked 1 (marker rewritten, nothing else), an
unmarked directory with rooms stays `AsIs` and is marked 2. **Two tester tests of PR a1 were
changed** because the decided format changed (`acceptance_yccg_a1_tester_start.rs`: the marker is
`format = 2`, and the refused "newer" numbers are 3 and 99); `data_dir_format_1.rs` likewise. The
security document and `docs/guides/sync-server.md` carry the exact bytes and the upgrade note.

**a4 build notes, Q4 (implementer, 2026-12-13).** Modules of `curvyo-sync-server`: `admin_wire.rs`
(the JSON lines, parsed by hand from `serde_json::Value`, replies written with the ADR's key order),
`admin_socket.rs` (bind in the private directory `admin.sock.d` (0700), `chmod 0600`, rename; peer uid; at most 64 KiB in 5 s;
a bad line is answered `invalid` and the rest of what the client sends is drained for at most 1 s
and 1 MiB so the reset does not eat the answer), `hub_admin.rs` (carried out by the hub between two
messages through `ToHub::Admin` and a one-shot), `admin_text.rs` (sizes, UTC times, the lines) and
`admin_command.rs` (the command line, blocking `std` socket, no runtime). `Hub::with_settings` gives
the hub the data directory and the settings it read. `serde` and `serde_json` join the server's
dependencies (workspace, already locked; no new package in `Cargo.lock`). **Proposals:** `settings
set` takes a whole number with `kB MB GB TB` (decimal) or bytes, `off` for the total; a quota is
shown exactly (`5 GB`, `1500 MB`, else bytes); a room's size is rounded (`412 MB`); `admin` takes
`--data` and `--config` as the server does; exit 1 for what the server answered no, 2 for a wrong
command line, a mismatched `--confirm` or a refused value. The data directory now holds `admin.sock`
while the server runs: eleven test helpers that walk the directory skip it (tester tests of a0, a1,
a2, 0095 and 0096 among them; their assertions are unchanged). The peer-uid refusal is a pure
function with a unit test; a foreign uid cannot be made in the test environment.

**a4 build notes, Q5 (implementer, 2026-12-13).** Client: `ClientSession` keeps `usage`, `blocked`
(`write_blocked`, `waiting`), a `full_hold` (a push nacked `full` is held, no push goes out at all,
until a `Usage` with room for the smallest waiting push or `FULL_RETRY_MS` = 60 s; `rate` and
`store` keep the 1 s retry) and the `Challenge` nonce; events `Usage`, `Deleted{requested}` (replaces
`Refused(deleted)`, the session ends) and `DeleteFailed`; `delete_room()` for an admin. A refused
snapshot (`Nack{0, full}`) is asked for again after the next stored push. The relay's `Usage` comes
at most once a minute, so a raised quota resumes within about a minute (the simulator test runs 60
s). The existing `a_raised_quota_resumes_without_reconnecting` window grew from 5 s to
`USAGE_INTERVAL_MS + FULL_RETRY_MS` for that reason. The simulator's `restart_relay` now passes the
store's tombstones. Texts: `curvyo-ui-core::cloud_storage_text`. Glue: `session/sync_storage.rs`
(the `storage`, `delete` and `deleted` parts of `share_view_json`, `delete_from_server`,
`SyncEnd::Deleted`), `wasm_storage.rs`. **Proposals:** a deletion leaves no record on disk (a closed
app learns it again on its next connect, so no new file format); `DeleteFailed` text "the server
cannot store the deletion"; the confirm's reach words ("your 3 devices and for Ben", "you" for one
own device); the deleting hand-over of a device that asked is automatic (no OK), the others press OK.
**Not done (open for the lead):** the My devices block and background workspaces (a workspace that
is not open) do not show "Deleted on the server" or the full and cannot-store lines; a background
runner that is refused `deleted` stops and is tried again every `RETRY_MS`; the device group's own
room has no delete. `clippy::large_futures`: two tester tests of 0097 got `Box::pin` because the
session grew.

**a4 build notes, after the architect review (implementer, 2026-12-13).** R1: `genesis_or_claim`
takes the tombstones and refuses a tombstoned id `deleted` before any entry is decoded
(`relay/admission.rs`; tests `relay_delete.rs` and `delete_socket.rs`, both `..._proven_before_the_deletion_...`).
R2: a background runner whose link ended `deleted` is written off with `stopSyncing` and not retried
(`lib/endedRunner.ts`, `useSyncedWorkspaces.ts`, `useDevices.ts`; `tests/endedRunner.test.ts`); while the
group is offline it waits without dialling. R3a: the admin socket is bound in the private directory
`admin.sock.d` (mode 0700); the stale sweep removes a leftover one; the data directory's path may be at
most 83 bytes (92 before). R3b to R3d, S2 text: security document, ADR 17n3 and 1zr0 notes,
`docs/guides/sync-server.md` as the review wrote them. R4: `client/answers.rs` (the relay's answers to
pushes and the end of a session) split off `client/inbound.rs` (429 lines now); `MemoryStore::apply`,
`Snapshots::stage`, `Server::start_on` and the group's `on_event` lost an arm or a block into helpers.
R5: three debt entries. S1: `Store::delete_room` syncs the removal of a tombstone it takes back and
counts a failed removal as committed. S2: a failing admin socket start stops the serve task and the
hub. S3: `delete_room` on a protocol 3 fallback is `Offline`. S4: a held push resumes when the free
room covers its sealed size (plaintext + 79). S5: the two public `stored_bytes` return `Bytes`. S6: the
B1.0 line. Tester tests: none changed. One more finding (tester observation): a device that joins
with an invite of a room deleted meanwhile got the deleted alert and a notice promising a local copy;
the joining link now ends as a refused invite (`sync_storage.rs` `sync_deleted`, test
`a_joiner_of_a_deleted_room_is_not_told_its_copy_stays`).

**a4 build notes, UX review 2 fixes (implementer, 2026-12-13).** 1: `on_ack` (`client/inbound.rs`)
cleared `blocked` for any acknowledged push, so the `Ack` of the small update the real relay stores
beside a refused picture wiped the full state while the picture was held (the 60 s late alert); it now
clears only when neither `full_hold` nor `retry_nacked` is set (`sim_quota`, `an_ack_of_a_small_edit_...`).
This was the cause of D2; its debt entry is gone. The alert names the quota of the latest `Usage`
(`storage_json`); `Usage` comes at most once a minute and `Nack` carries no quota, so after an operator
lowers the quota while connected it can name the old one until the next `Usage` (explained, not fixed).
2 **(Proposal)**: `ClientSession` keeps `first_record` (`Awaited` for an invite joiner until a
`Record` arrives); `on_usage` calls `resync()` when `used` grew over the last `Usage`, the session is
joined and caught up, and the flag is set (`client/answers.rs`; `sim_quota`,
`a_waiting_joiner_gets_the_snapshot_stored_after_it_connected`). The relay has no cheap existing path
to send a newly stored snapshot to admitted connections (`relay/room_snapshot.rs` sends it to none).
The joiner's tab shows "Resyncing..." for the moment of the reconnect. Rule in ADR 17n3 notes and the
security document. 3: `WorkspaceShareBlock.tsx` keeps `focusInvite` until `[data-invite-person]`
exists (`deletedAlert` in the dependencies). 4: `endDeleted` also calls `setInvite(null)`. 5:
`full_state(0)` and `cannot_store_state(0)` have no count (`cloud_storage_text.rs`; the pill name
follows); UX notes 7.2 has the dated note.

**a4 tester notes, Q6 (tester, 2026-12-13).** Written from criteria 11, 12, 13, 16, the a4 part of 17 and the security summary before the code was read. `curvyo-sync-server/tests/acceptance_yccg_a4_tester.rs` (19 tests: the real binary with its admin command and `admin.sock` mode, real clients through the `support` devices for the quota, deletion, tombstone, offline return, read-only data and the marker search, the format 1 and 3 starts, the guide's text); `curvyo-ui-core/tests/acceptance_yccg_a4_tester.rs` (13 tests: the UX 7.1 to 7.5 texts and the 90 and 100 percent rules). Nightly: `a4_c11_a_full_room...` (62 s, the resume after a raise waits for `FULL_RETRY_MS`, 60 s); listed in `.config/nextest.toml`. Gate 2026-12-13: fmt and clippy clean, `cargo nextest run --workspace` 23093 passed, 307 skipped, `cargo doc` clean, frontend 2698 tests (2488 pass, 0 fail, 210 skipped), oxlint 0 errors. Not covered from outside: the content marker (only the name marker is put in), ENOSPC (read-only is simulated with permissions), the usage tooltip and the Share tab's button, focus and 400 ms arming (frontend), the packet capture, and the guide's examples (criterion 17 is checked by its phrases only).

## Slices b to e at task level

Each sub-slice gets its detailed pass (files, tests first, commit plan) when it starts. All `-core`
crates build for `wasm32-unknown-unknown`.

### Slice b: accounts by OpenID Connect (G-SEC before b1, b2, b4)

**b1 Sign in with your OpenID provider**
**b1 detailed pass (architect, 2026-12-14; ADR k68q note, rz9m note and 1zr0 notes of that day are
binding; commits: 1 account core and format 3, 2 accounts task, config and admin socket, 3 OpenID,
routes, dependency and test provider, 4 Account block, 5 docs and acceptance).**
- [x] B1.0 Data directory format 3 (rz9m note 2026-12-14): `DATA_FORMAT` 3; a marker of 1 or 2 is
  rewritten to 3 under the lock and nothing else (`Opened::Migrated { from }`, start line `data
  directory migrated from format <n> to format 3: only its marker was rewritten`), so that a
  slice-a binary refuses a directory whose rooms may need a login. `accounts/` mode `0700`,
  `accounts.json`, `sessions.json`, `audit.log` mode `0600`, each created at its first write; JSON
  files through a `0600` temporary file (a leftover removed first) and a rename; an a4 directory and
  file get their modes at the first b1 write. Tests first: A4's format-1 fixture and an a4 directory
  with `accounts/accounts.json` migrate to 3 byte-identical apart from the marker; a marker 4 is
  refused before anything is written; the modes after a first sign-in; a crash leftover is removed.
  Criterion 14 (still "opened as is"). Changed because the decided format changed (named in the
  PR): `tests/data_dir_format_1.rs`, `tests/delete_socket.rs`, the tester files
  `acceptance_yccg_a1_tester_start.rs` (marker, refused 4 and 99) and `acceptance_yccg_a4_tester.rs`
  (marker and migration line).
- [x] B1.1 `curvyo-account-core` (1zr0 notes 2026-12-14): modules `time`, `ids`, `settings` (adds
  `login` `off`/`optional` and `create_on_first_login`, the effective login), `account`,
  `accounts_file`, `session`, `sessions_file`, `transaction`, `callback`, `claims`, `admin_rule`,
  `signin`, `throttle`, `jwks`, `refused`, `audit`; units as newtypes (`UnixTime`, `Seconds`, `Day`,
  `Bytes`, the id and token types); named constants `SESSION_IDLE` (7 d), `SESSION_ABSOLUTE` (30 d),
  `ADMIN_WINDOW` (12 h), `LAST_USE_STEP` (1 h), `TRANSACTION_LIFETIME` (10 min), `TRANSACTIONS_MAX`
  (10,000), `ACCOUNTS_MAX` (10,000), `IAT_FUTURE` (60 s), `IAT_PAST` (10 min), `JWKS_REFRESH_MIN`
  (5 min), `REFUSED_KEPT` (20), `REFUSED_WINDOW` (24 h) and the throttle's (k68q note decision 9);
  the admin rule (rights dropped at every restart, no admin flag stored); the refusal reference;
  the audit line. k68q decision 8 items 2 to 5, 7, 8 (item 6, `auth_time`, moves to B2.5). New
  edges `sha2`, `base64` (locked). Pure with passed-in time and entropy; no `openidconnect`,
  `getrandom` or `chrono` (CI ban list). Goldens: `accounts_v1_settings.json` (a4, read),
  `accounts_v1_defaults.json`, `accounts_v1_two_accounts.json`, `sessions_v1_empty.json`,
  `sessions_v1_two.json`, `audit_v1_lines.txt`. Tests first: one case per rule. Criteria 22 (ours),
  23, 24, 26, 27, 38, 111.
- [x] B1.2 Config `[[oidc]]` and `[[admin]]` in a new `config_accounts.rs`, from the file only (keys,
  limits and messages in k68q decision 2 and note 2026-12-14):
  client secret only as `client_secret_file` (a `ClientSecret` whose `Debug` hides it), every error
  exit 2 without the secret; the effective login (forced `off` without a provider or an https
  `public_url`, with the reason in the start output); provider discovery at start in the background,
  a failure is a start line (ux-notes 14.7), never a stop; "no admin named" printed. Tests first:
  every combination of provider, `public_url` and admin list; an `http` issuer only for a loopback
  host through `is_loopback_host`, https otherwise. Criteria 4 (refusal half), 110, 111, 112.
- [x] B1.3 `oidc.rs` and `oidc_http.rs` on the `openidconnect` crate (k68q decision 8 and note
  2026-12-14): `openidconnect = { version = "4.1", default-features = false }` with no feature; the
  closure on a `ureq` 3 agent (`rustls` `ring`, OS roots, 10 s per call, no redirect, no proxy,
  1 MiB) where every URL is `https` or loopback `http` behind a loopback `http` issuer (also the
  `authorization_endpoint`); one `spawn_blocking` per discovery and per callback exchange under a
  10 s `timeout`; `set_allowed_algs([RS256, ES256])`, the JWK filter, `state`, `nonce` and verifier
  from our entropy, S256 only, `set_time_fn`, the `iat` verifier, redirect URI exactly
  `<public_url>/api/oidc/callback`, RFC 9207. **Dependency PR text:** the re-resolved delta (32 new
  crates and three second majors in the pass; the implementer's re-resolution is final), the
  `deny.toml` ignore of RUSTSEC-2023-0071 with the comment of decision 8, `audit.yml`'s stale ignore
  comment rewritten, the debt entry (exists), the `dependency-edges` job (`openidconnect` only in
  the server) and the **release block**: `scripts/check_release_blockers.py` (reads `deny.toml` and
  `audit.yml`, exit 1 while RUSTSEC-2023-0071 is ignored) with `scripts/test_check_release_blockers.py`
  in ci.yml's docs step; no release workflow exists today, e1's runs it first. Criteria 22, 25, 107.
- [x] B1.4 `accounts_task.rs` (the one owning task; the hub keeps only the quotas, `ToHub::SetQuotas`),
  `accounts_store.rs` (the three files), `api.rs` and `cookies.rs`: `POST /api/oidc/start` (JSON,
  CSRF rule; 200 with the authorization URL, 429 throttled, 503 unreachable), `GET
  /api/oidc/callback` (303 to `<public_url>/#signin=<outcome>&provider=<id>[&ref|&wait]`), `GET
  /api/me` (always 200), `POST /api/signout`, `POST /api/signout-everywhere`; cookies, CSRF, the one
  404 and the throttle exactly as the k68q note; `audit.log` line before the change it records;
  `/.well-known/curvyo-cloud` follows the effective login. Tests first: raw HTTP for each rule
  (cookie attributes, 403 without `Origin`, the same 404 for an unknown path, a wrong method and
  login off), a grep of data directory, logs and audit log for the tokens, codes, states, nonces and
  subjects of the run, the 50-failures scenario with the 2 s and 900 s waits. Criteria 4, 26, 27,
  37, 38, 39.
- [x] B1.5 Admin socket and command: `accounts`, `identities` (the refused list with reference and
  reason), `settings` with `login` and `create_on_first_login` and the effective login, `settings
  set login off|optional` (refused `no-provider`, criterion 110, and `no-https`; `required` is
  B2.3's) and `settings set create_on_first_login on|off` (wire in the 1zr0 note 2026-12-14, texts
  in ux-notes 14.7); accounts created at first sign-in by k68q decision 4 (a named admin of either
  form, or `create_on_first_login`; "Allow" is b2's). Criteria 24, 110, 111.
- [x] B1.6 The test provider `tests/support/oidc_provider.rs` (axum on `127.0.0.1:0`, `ring` and
  `base64` as dev-dependencies, locked; PKCS#8 fixtures `tests/fixtures/oidc/` made once with
  `openssl`, labelled worthless) and one acceptance case per bad token and per check
  (`rp-id_token-sig-none`, `-bad-sig-rs256`, `-bad-sig-es256`, HS256 with the client secret, RS384,
  PS256, ES384, `-kid-absent-single-jwks` (accepted), `-kid-absent-multiple-jwks`, an unknown `kid`
  (one refetch, then refused for 5 min), RSA 1024 and P-384 keys dropped, `-issuer-mismatch`,
  `-aud`, an untrusted extra `aud`, a wrong `azp`, `rp-nonce-invalid`, a missing nonce, `-iat` (11
  min old, 2 min ahead), an expired `exp`, `-sub` (missing, 256 characters, a control character), a
  second issuer's valid token, a replayed callback, a wrong `state`, a missing cookie, an `iss`
  parameter mismatch, `error=access_denied`, discovery naming another issuer, a plain non-loopback
  endpoint in discovery), plus provider unreachable at the start and at the token call (answer
  under 10 s, signed-in devices keep syncing, login works again without restart), two providers
  with the same e-mail giving two accounts, an unverified e-mail never passing `email_domain`; the
  OpenID Foundation Basic RP plan once by the lead or tester where the suite can run (cannot here: it
  moves to the first slice-b PR built where a public https callback exists, k68q note 2026-12-14).
  Sign-in through each of the four proxy examples re-runs the W5 harness with a cookie-flag check.
  Criteria 22 to 25, 27.
- [x] B1.7 (B-UI) The **Account block** in the Share tab on the cloud's origin (ux-notes 14; no pages):
  `curvyo-ui-core::account_text`, `AccountBlock` and its hook (well-known `login`, `/api/me`, the
  JSON start, the fragment outcome read once and removed, sign out, sign out everywhere armed, "You
  are still signed in at <provider>"); no admin view yet. Criteria 22 to 25.
- [x] B1.8 Docs and acceptance notes: guide sections (naming the first admin before first start,
  `identities` to learn a subject, the group-claim form and the two documented providers' settings,
  OpenID setup for Keycloak and Authentik once run by hand, what the server knows about an
  account, turning login on with `admin settings set login optional`, forgotten admin or provider
  gone: login off by `admin settings`, tested, audit log rotation by rename); ADR 0007 and 0004 §10
  amendment notes, R-SYS-012 wording; security document P2, P4, P5, E7 and §5.1 account files, §7
  to Built (its "Planned (b1)" lines), Appendix A rows for the new named constants; debt entry "A
  sign-out or group change at the OpenID provider reaches the cloud only when the session ends".
  Criterion 43 (part).

**b1 build notes** (implementer; every deviation from the architect's pass of 2026-12-14)
- Commit 1 (`curvyo-account-core`, data format 3): `SessionToken` and `TransactionId` are aliases of
  one `Secret([u8; 32])` (also the type of `state`, nonce and verifier of a transaction), not three
  newtypes: the three have the same text, hash and `Debug` (`[secret]`), so one type says it once.
- One `refused::Reason` (`no-account`, `email-domain`, `group`, `full`) is the refusal of `claims`,
  `signin` and the list; the pass named two `Refusal` enums. `refused::Refusal` is the list's entry.
- `RefusedList::record` takes the draw as `&mut dyn FnMut() -> [u8; 3]` and redraws up to 64 times
  on a clash, then keeps the last draw.
- `InstanceSettings::with(key, Option<Bytes>)` stays for the quotas (existing callers);
  `InstanceSettings::set(key, SettingValue)` is the general one. `AccountsFileError::Accounts`
  (non-empty list refused) is gone: accounts are read now. `accounts_file::encode/decode` take and
  return `AccountsFile { settings, accounts }`.
- Filters apply in the order e-mail domain, then group (the pass did not say).
- `sessions.json` decode keeps ended sessions (the server drops them); the 100-session limit is
  applied at insert, not when a file is read.
- The `accounts_v1_settings.json` golden stays as the a4 read fixture; the encoder always writes
  `login` and `create_on_first_login`, so a rewritten a4 file differs from it (golden
  `accounts_v1_defaults.json`).
- Tests changed because the data format number changed: `acceptance_yccg_a1_tester_start.rs`
  (marker `format = 3`; newer-format cases 4 and 99), `acceptance_yccg_a4_tester.rs` (marker 3,
  `migrated from format 1 to format 3`, refused 4, the guide heading `(format 1 or 2 to 3)` and the
  migration line the guide must contain), `data_dir_format_1.rs` (marker 3, refused 4, migration
  line; new case for a format 2 directory), `delete_socket.rs` (doc line), `admin_socket.rs` (the
  written `accounts.json` now holds the two new settings keys), `src/data_dir.rs` units.
- Commit 2 (`curvyo-sync-server`: config, accounts task, admin socket): the task owns the settings,
  accounts, sessions and refused list, and the three files; it does **not** own transactions and the
  throttle yet (their only callers are in commit 3, and an owner without a use is dead code). Provider
  discovery is commit 3's too, so `settings-set login optional` answers `"unreachable":[]` and the
  start has no `OpenID provider <id>: ready` line yet.
- The login start lines (ux 14.7) print right after the startup scan line, not directly after
  `public URL`: the stored `login` is read by that scan. A single provider reads `OpenID provider
  keycloak is configured` (the table has the plural only; accepted by the UX review).
- `Config::for_command` is `from_args_and_env` without reading the `client_secret_file`s: the
  operator's `admin` command may run as another user than the server and needs `data` only.
- A quota change keeps its guarantee through a message with an answer: the task sends
  `ToHub::SetQuotas { quotas, done }` and waits for `done`, so the admin's reply still means the
  quota is in force. `admin_wire_accounts.rs`, `admin_text_accounts.rs` and `accounts_lines.rs` are
  the new modules; none of them passes 500 lines.
- `settings-set` of any key appends the audit line `settings-set key=<key>` first, so a quota change
  creates `accounts/` and `audit.log` (mode `0700`, `0600`) like a login change does.
- Operator texts the UX notes left open, written in the style of 14.7 (accepted by the UX review):
  `settings set create_on_first_login on` answers `New accounts are now created at the
  first sign-in. The e-mail domain and group filters of each provider still apply.`, `off` answers
  `New accounts are no longer created at the first sign-in. Only people named in an [[admin]] entry
  get a new account.`, and `admin settings` lists `Accounts at first sign-in: created|not created`.
- Commit 3 (`curvyo-sync-server`: OpenID, routes, dependency, test provider). Deviations and choices:
  - **Dependency, final delta** (re-resolved in the workspace, `Cargo.lock` +456 -2 lines): 35 lock
    entries, 32 new crates and 3 second majors. New: `openidconnect` 4.1.0 (MIT), `oauth2` 5.0.0,
    `rsa` 0.9.10, `cpubits` 0.1.1, `serde_path_to_error` 0.1.20, `itertools` 0.14.0 (second major)
    (each MIT OR Apache-2.0), `num-bigint-dig` 0.8.6, `ff` 0.14.0, `group` 0.14.0, `serde_plain` 1.0.2
    (each MIT/Apache-2.0), `base16ct` 1.0.0, `crypto-bigint` 0.7.12, `der` 0.7.10 and 0.8.3, `ecdsa`
    0.17.1 (the pass said 0.17.0), `elliptic-curve` 0.14.3, `p256` 0.14.0, `p384` 0.14.0, `pem-rfc7468`
    0.7.0 and 1.0.0, `pkcs1` 0.7.5, `pkcs8` 0.10.2 and 0.11.0, `primefield` 0.14.0, `primeorder`
    0.14.0, `rfc6979` 0.6.0, `sec1` 0.8.1, `spki` 0.7.3 and 0.8.1, `wnaf` 0.14.1, `const-oid` 0.9.6
    and `signature` 2.2.0 (second majors), `serdect` 0.4.3 (each Apache-2.0 OR MIT), `serde-value`
    0.7.0 and `ordered-float` 2.10.1 (each MIT). `serdect` is in `Cargo.lock` but not in any build
    graph (`cargo tree -i serdect` prints nothing); `utf_types` was already locked. No licence
    outside the allow-list; `cargo deny check` passes; the one advisory among them is RUSTSEC-2023-0071
    (`rsa` 0.9.10), ignored in `deny.toml` with the comment of decision 8; `crypto-bigint` 0.7.12 is
    patched, so `audit.yml` no longer ignores RUSTSEC-2026-0387. New direct edges of the server:
    `openidconnect`, `ureq` 3, `rustls`, `rustls-native-certs`, `chrono` (`std` only) and **`form_urlencoded` 1** (not in the pass: it percent-decodes the callback's query,
    because axum's `query` feature is off; MIT OR Apache-2.0, already locked through `url`);
    dev-dependencies `ring` 0.17 and `base64` 0.22 (both locked; the review of 2026-12-14 moved `base64`
    from the normal dependencies, and `sha2` is not an edge of the server).
  - `openidconnect` does **not** check `azp` (the check is commented out in 4.1.0's
    `IdTokenVerifier`). `oidc.rs` refuses a token whose `azp` is not the client id; a second audience
    is already refused by the verifier (`set_other_audience_verifier_fn` default). The pass named
    `azp` as the crate's.
  - The discovery fetch of the key set is **not** counted against the 5-minute rule (`JwksRefresh::
    fetched` was removed in the review fixes), so the first unknown `kid` after a first discovery is fetched
    for once, the next within 300 s are refused without a fetch; the pass's test list says "one
    refetch, then refused" and that needs it. A later discovery of the same provider keeps that time.
  - Providers are read at start only when login is effectively `optional` (stored `optional` and an
    https `public_url`); with login off nobody contacts them (UX 14.7: "the providers are not
    contacted"). Turning login on reads the unread ones (`discover_pending`, at most 10 s, all at
    once); a start that meets a provider still being read waits for that read.
  - The `signin-failed` word `provider-error` also stands for "the provider failed" (unreachable, 5xx,
    its own `error` parameter); only the `error` parameter and 4xx are counted by the throttle. A
    missing `sub`, an `email_verified` that is a string and other tokens the library cannot parse
    fail at the token response and are audited `token`, not `id-token`; both count.
  - `Throttle::start` answers `Start::Wait { wait, first }` (a change to commit 1's core): the first
    refusal after an allowed start is the one audited once, as `Gate::Blocked` already did.
  - The callback's fragment carries `provider=` with an empty value when no transaction was found or
    the address is blocked (the provider is unknown then); the page must read that (UI dispatch).
  - A wrong `Origin`, a wrong media type and a missing one are all 403 `{"error":"forbidden"}`; an
    unknown provider id, unknown keys, a body above 1 KiB and a body that is not JSON are 400
    `{"error":"invalid"}`; a full transaction table answers 429 throttled with 60 s; a failed audit
    append at sign-out answers 500 `{"error":"store"}`.
  - Sessions are cloned for each sign-in, sign-out and write (the new state is built aside and put
    in force after the files are written); at the limits (10,000 accounts, 100 sessions each) that is
    copying a million records per sign-in, which the throttle bounds; a smarter structure comes
    when it is measured to matter.
  - Changed because discovery now exists: `tests/accounts_socket.rs`
    `login_turns_on_and_off_and_the_well_known_document_follows` (the unreachable `id.example.org`
    is named in the answer: `"unreachable":["keycloak"]`, text "cannot be reached yet").
  - Tests: `tests/acceptance_yccg_b1_{signin,tokens,provider_down,slow}.rs` over the test provider
    `tests/support/oidc_{provider,tokens,cloud}.rs`; the two cases that wait out ten seconds are in
    `acceptance_yccg_b1_slow.rs` and in the nightly list of `.config/nextest.toml`. The 900 s block
    and the 5-minute key-set rule are tested as pure rules in `curvyo-account-core`
    (`tests/throttle.rs`, `tests/jwks_refused_audit.rs`), not by waiting. The weak-key rule is tested on the
    key set (`src/oidc_tests.rs`): ring cannot sign with a 1024-bit RSA key, so no token of one can
    be made. The OpenID Foundation Basic RP plan is not run here (k68q note 2026-12-14).
  The refusal reason `full` is `account limit` in the REASON column, and a table with such a row
  ends with `An account limit means the cloud holds 10,000 accounts, the most it keeps; nobody new
  can sign in.` (b1 has no deletion of accounts; b2 brings it.) The person's text for `full` is the UI's (commit 4).
- Commit 4 (the Account block, `curvyo-ui-core::account_text`, `useAccount`, `AccountBlock`):
  - The page reads `/.well-known/curvyo-cloud` itself at each check (page load, Share tab shown,
    window focus) for `login`, instead of carrying `login` in `CloudPlace`: a page that stays open
    must see login turn off or on (ux 14.5), which the once-read place cannot. `/api/me` is called
    only when that answer says `optional` or `required`.
  - `/api/me` failing or not answering in 5 s leaves the block away (ux 14.1 says "mounts it signed
    out"): the signed-out answer is the only one that lists the providers, so with no answer there
    are no buttons to show (accepted by the UX review, ux-notes 14.1). The next check asks again.
  - The signed-in answer lists no providers, so the signed-out view after Sign out re-reads
    `/api/me` (a second request) and shows the providers the page saw last meanwhile.
  - The unsaved-changes check is `project.replaceThen` with a new kind `sign-in` (sentence "... before
    you sign in?", `lib/projectText.ts`); Cancel puts the focus back on the pressed button.
  - A return with `ok` while `/api/me` says nobody is signed in (cookies blocked) shows "Sign-in did
    not complete. Try again."; an `unreachable` outcome for a provider the page does not list shows the
    same text, because the provider's name is unknown.
  - Sign out everywhere is `useDeleteArm` (the armed pattern of 0081), its status region repeats the
    armed name; a press within 400 ms, a held key and 4 s, Escape, a press elsewhere and focus leaving
    follow that hook.
  - The Share tab shows the block when `account` is passed; old tests of the tab pass none.
  - Not verifiable without a browser (the UX engineer's run): the focus on the Account heading after a
    return, the polite and assertive announcements once each, the 244 px panel and 800 x 600, coarse
    targets, both themes, Back from the provider, the sign-in through a real provider.
- Commit 5 (docs): the guide section "Signing in: the first admin, two providers, what the cloud
  keeps" (Keycloak and Authentik marked not run here), ADR 0007 and 0004 notes, R-SYS-012 wording, the
  security document (E7 account files, the browser flag in 5.2, section 6, Appendix A rows for every
  named constant of the slice, 55 rows), the design-system and ui-elements rows. The debt entry and
  most of P2, P4, P5 and section 7 were written with the code in commits 1 to 3.
- `admin identities` shows `Login is off: ...` by the login **in force**, not the stored setting.
- Tests changed because the wire changed (not tester files): `admin_socket.rs` (the `settings`
  reply, the golden `accounts.json` with the two new settings keys, `identities` is a command now,
  the `admin settings` text). New: `accounts_socket.rs`, unit tests for config, wire, texts, store.

**b2 Require a login, link your devices**
**b2 detailed pass (architect, 2026-12-14; the ADR zway, k68q (b2), 0031, 17n3 and rz9m notes of that day
and the `adrs.md` dated notes are binding). Frage n3zg (CLOUD-DESKTOP-LOGIN) answered A on 2026-12-14
(ADR zway note "Frage n3zg answered A", binding over the earlier default B reading): the owner of a
connection is its ticket's account, else the account of the linked device group it names in
`DeviceGroup{room}` while that group's keyring lists the proven identity. Recommended as two PRs: b2a (B2.1, B2.2, B2.4, the operator's switch, disable and enable on the
socket, the device texts of B2.6, docs) and b2b (B2.3's `/api/admin/*`, B2.5, the admin view); the lead
decides.**
- [x] B2.1 `curvyo-sync-core`, protocol stays 4. Frames: client `Ticket` `0x12` (`ticket [32]`, first frame
  only), `DeviceGroup` `0x14` (`room [16]`, first frame only, only followed by `Hello`, never with
  `Ticket`; appended at the end of the golden), `Link` `0x13` (`kind u8` 1 group, 2 room ‖ `signature [64]` over `"curvyo-link-v1" ‖ room ‖
  account ‖ kind ‖ nonce`); relay `LinkDone` `0x92` (`outcome u8` 1 `done`, 2 `linked-room`, 3
  `linked-account`, 4 `store`; non-fatal), `Grace` `0x93` (`end u64`, Unix s); refusals 13
  `login-required`, 14 `account-disabled`; golden `tests/fixtures/frames_v4_accounts.bin`. New
  `relay/gate.rs`: `Owner([u8;16])`, `Login::{Open, Required{grace_end}}`, `Gate{login, enabled}`,
  `RoomLink{owner, group}`; `Relay::with_gate`, `with_links`, `set_gate` (closes what the new gate
  refuses), `ticket`, `links`, `owner_rooms`, `delete_owner`, `room_view`; no trait. Checks in this
  order: a bad ticket `login-required` (counts as a failed proof), a ticket of an owner not enabled
  `account-disabled`; at `Hello` a required cloud refuses protocol 1 to 3 `protocol` (also during the
  grace); at `Proof` the owner is decided (ticket's account, else the named room's `group` link account if
  its keyring lists the proven identity as a current member, else none; never the keyring of a group the
  connection did not name), then tombstone `deleted`, room linked to an owner not enabled
  `account-disabled`, the connection's owner not enabled `account-disabled` (replaces the keyring identity
  rule), required and past the grace without an owner `login-required`; a genesis on a required cloud
  needs an owner (also in the grace) and every owned genesis is linked to that owner; `Link` from a
  ticketed admin only (else `forbidden`; an owner by group is not enough); pairing free, a backup write
  needs a ticket owner after the grace (close without a frame). The owner is re-derived and the
  connection re-checked when the named room's keyring gains an entry, its link changes or the gate
  changes ("Remove device" ends the removed device's other connections at once after the grace). The
  first tick at or after the grace end and every `set_gate` re-check open connections (disable closes
  within 1 s). `Grace{end}` after `Welcome` to an unowned protocol 4 connection while the grace runs;
  `Grace{end: 0}` when re-derivation gives an open one an owner in the grace, `Grace{end}` when it takes
  it away. `Quotas.per_owner` (`Nack{full}`
  by the owner's linked rooms' sum; `Usage.quota` unchanged). A deleted room loses its link. Client:
  optional ticket per connect sent before `Hello`, else `DeviceGroup{its group room}` when it has one
  (every login mode), no protocol 3 fallback after either, `Link` after the catch-up `Pong` on ticketed
  connections only until `done`, events for the new reasons, `LinkDone` and `Grace` (`end` 0 clears the
  grace). Tests first in the simulator with a hand-built `Gate`, including: a co-maker's group that
  lists a victim's key (no owner, no refusal, no link to his account), a group device admitted and
  creating rooms after the grace without a ticket, Remove device closing its other rooms after the
  grace, `Grace{0}` on a `Link{group}`; then one socket test. Criteria 21, 29, 30, 34, 41.
- [x] B2.2 `curvyo-account-core/src/ticket.rs` (`TICKET_LIFETIME` 60 s, `TICKETS_MAX` 65,536,
  `TICKETS_PER_ACCOUNT_MAX` 64, single use, SHA-256 of the 32 bytes) held by the hub;
  `POST /api/ticket` (cookie, CSRF rule, body `{}`; the accounts task vouches for the session, the
  handler draws the bytes and registers the hash with the hub, then 200
  `{"ticket","account","expires_in":60}`, 401 `signed-out`, 503 `busy`); the accounts inbox bounded
  (`ACCOUNTS_INBOX` 1,024, `try_send`, 503 when full; the hub never waits on the accounts task; debt S5
  closes). The ticket travels only in the first frame of the `wss://` socket. Under answer A a ticket is
  needed only for `Link`, for a connection outside a linked group on a required cloud (genesis; any
  room after the grace) and a backup write after the grace; the browser fetches one before each socket
  while it holds a session, and a 401 connects with `DeviceGroup` instead of showing Sign in again
  (only a relay `login-required` to a browser that had a session shows it). Tests first: single use,
  expiry, caps, a disabled account's ticket refused at redemption, 401 after sign-out, the grep for
  tickets in logs and files. Criteria 29, 37.
- [x] B2.3 (b2a part built in commit 2: settings, `links.json`, the socket's commands, `/api/me`, `/api/account`; b2b server side built: `/api/admin/*`, `allow`; the view that calls them is B2.6) Settings and admin. `accounts.json` gains `grace_days`, `grace_end`, account `quota` and `status`
  (`enabled|disabled|deleting`), `login` `required` (golden `accounts_v1_b2.json`); `accounts/links.json`
  written by the hub (`links_file.rs`, golden `links_v1_two.json`); data format stays 3. Audit events and
  keys of the k68q note (b2). Admin socket: `account-disable`, `-enable`, `-delete`, `-quota`, `allow`,
  `settings-set login required`, `grace_days`, `grace_end`, room counts. Routes: `GET /api/me` with
  `admin` `active|renew|none`, `GET /api/account`, `GET /api/admin/{overview,accounts,rooms,identities}`,
  `POST /api/admin/{settings,account,allow}` with the shapes of the k68q note (b2); every `/api/admin`
  path answers the 404 of an unknown path without admin rights at that request; the view switches only
  `optional` and `required`; counts are rooms. Tests first: the 404 rule for a regular user, an admin
  past 12 h and a restart; each action's audit line before its change. Criteria 21, 28, 29, 35, 37, 110.
- [x] B2.4 Link: the client sends `Link{group}` on the group room after "Link to my account" and `Link{room}`
  on every ticketed connection where the device is admin, until `LinkDone{done}` is stored for that room
  (a device acting by its group never sends `Link`; the browser's `Link{room}` links the rooms its
  desktops created before the group was linked); `Link{group}` makes every device naming the group act
  for the account at once (re-derived, `Grace{0}`, no reconnect);
  a second account answers `linked-room`, a second group of one account `linked-account`; no unlink.
  Criterion 30.
- [x] B2.5 (b2b, server side; the Delete my account and admin UI are B2.6) Deletion (admin, self, operator) in the order of the k68q note (b2): audit, `deleting` and the
  sessions, gate, the hub deletes each linked room (tombstones of Q3) and writes `links.json`, then the
  account goes; a crash leaves `deleting`, which the start finishes. Self-deletion: `POST
  /api/account/delete` with `prompt=login`, `max_age=0`, `auth_time` within 300 s (`AUTH_TIME_MAX_AGE`,
  k68q decision 8 item 6, built here with its only caller) and the same identity; outcome in
  `#delete=<outcome>`. Disable and enable close and reopen within 1 s. The disable warning is
  `GET /api/admin/rooms` (short id, bytes, last write day, members, online, "also used by", members
  without an account; criterion 34 as reworded). Tests first: each crash point, `auth_time` missing,
  301 s old, 61 s ahead, another subject. Criteria 21, 34, 35, 36.
- [x] B2.6 (b2a part built in commit 3: Link, the states, the grace line, Sign in again; b2b part built in the `feat(frontend)` commit after the server side: Delete my account and the admin view, see "b2b build notes (UI)") (B-UI, ux-notes 15) Link to my account, the device states and refusal texts (Login required,
  Account disabled, Needs a newer Curvyo), the grace line from `Grace` (hidden on `Grace{0}`; a device of
  a linked group never shows it and creates rooms after the grace; no "[every device]" variant), Sign in
  again only on a relay `login-required` after a session, Delete my account,
  the admin view at `/#admin` (accounts, disable warning, typed-name delete, Allow, the switch with the
  room counts and the grace). Criteria 28 to 30, 34 to 36, 41, 42.
- [x] B2.7 (guide, security document and design system written in commit 4, the app side of b2b in the docs commit after the UI; acceptance is the tester's) Docs and acceptance: the 0096 regression with login off (28), the login-required scenario with a
  browser and a desktop (during and after the grace), the guide ("link before the grace ends", the
  operator moves `grace_end` to rescue a desktop-only group, desktop sign-in arrives with b3), the
  security document's Planned (b2) lines to Built and Appendix A rows for every new constant, debt
  "anyone creates a room" narrows to clouds without a required login. Criterion 43 (part).

**b2 build notes (implementer, commit 1 `feat(curvyo-sync-core)`, 2026-12-14; deviations from the pass)**
- Frage n3zg answered A is built per section 10 of the pass: `DeviceGroup` `0x14`; `Relay::owner_at_proof`
  (`relay/gate.rs`, doc comment "Frage n3zg: A") is the ticket's account, else the named group's `group` link
  account if that room's keyring lists the identity, else none; `proof_refusal` has no keyring-identity rule,
  an owner not enabled is `account-disabled`. `refresh_owners` derives again after a group's keyring entry, a
  link change, a linked room's deletion and `set_gate` (silently there; `regrace` tells the grace). (Proposal)
  A named room that is not linked or does not list the identity is no owner and no refusal. (Proposal)
  `Grace{end: 0}` is sent only to admitted protocol 4 connections; an owner re-derived by a claim (admission of
  a new member) is set without a frame, since the connection was admitted after it. Not built: the hub's
  intercept of `DeviceGroup` (the relay reads it itself in `receive`, so the hub needs no change), the
  client-side "Remove device closes other connections" is the relay's `refresh_owners`.
- (Proposal) `Link` needs the connection's ticket account, not a derived owner: linking stays the signed-in app's
  consent. `Relay` keeps `tickets` beside `owners`.
- `Quotas` is unchanged (it is `Copy` and built by literal in many tests); the owner quota is
  `Relay::set_owner_quotas(BTreeMap<Owner, Bytes>)`, folded into the room's `Allowance`.
- `StoreOp::Links` is a unit op: the shell writes `Relay::links()` whole; a failed write is told to
  `Relay::links_failed()` (undoes the change, `LinkDone{store}` to the requester). The server arm is a no-op
  until commit 2.
- `Deleting` became a list (a deletion of several rooms can fail per room); a deleted room's link goes with
  it (`StoreOp::Links` after `StoreOp::Delete`) and comes back if the deletion fails.
- Not in this commit (commit 2 / b2b): `Relay::delete_owner`, `Relay::room_view` (B2.5).
- Client: `ClientSession::present_ticket(account, ticket, link)` before each `connected`, `link_to_account`,
  events `LinkDone(outcome)` and `Grace{end}`; a `Refused` of login-required or account-disabled is the
  existing terminal event. The two editor-wasm event matches ignore the new events until the UI commit.
- Reason 13 is now defined: two old tests that used it as the "unknown reason" use 15.
- The sim hub redeems tickets in `support/sim.rs` with a counter, no draw from its random stream (old seeds
  keep their schedules; the full sync-core suite passes unchanged).

**b2 build notes (implementer, commit 2 `feat(curvyo-sync-server)` with `curvyo-account-core`, 2026-12-14; b2a part, deviations
from the pass)**
- Built: `ticket.rs`, `links_file.rs`, the b2 keys of `accounts.json` (goldens `accounts_v1_b2_defaults.json`,
  `accounts_v1_b2_two_accounts.json`, `accounts_v1_b2.json`, `links_v1_two.json`; the b1 goldens are read fixtures), hub tickets
  (`ToHub::Ticket`, redeemed before routing), `ToHub::SetGate`, `accounts/links.json` owned by the hub (audit line `room-linked`,
  then temporary file, `fsync`, rename; `StoreOp::Links` arm; `links_failed` on a failed write), the bounded accounts inbox
  (`ACCOUNTS_INBOX` 1,024, debt entry removed), `POST /api/ticket`, `GET /api/account`, `/api/me` `admin` as
  `active|renew|none`, the admin socket (`settings-set login required|grace_days|grace_end`, `account-disable|enable|quota`) and the
  texts of ux-notes 15.11 (b2a rows, plus `admin quota` which the dispatch asked for). Data format stays 3.
- (Proposal) `grace_end` is set exactly while `login` is `required`; a file that breaks that is damaged (a reader never guesses a
  grace). `grace_days` 0 sets the end to now. A stored `required` that is forced off (no provider, no https) gives an open gate.
- (Proposal) The disable table (`admin disable`) is built by the hub from the relay's public API (`RoomLog::online`, keyring
  participants, the group links): `hub_links.rs` `RoomView`; there is no `Relay::room_view` in `curvyo-sync-core` (b2b may add one
  if the browser's table needs more). ALSO USED BY is the display names of the other accounts whose device group room shares a
  member identity with the room.
- A sign-in that creates an account puts the gate in force at once (`store_sign_in` calls `put_gate`): without it a new account's
  ticket was `account-disabled` until the next settings change (found by the scenario test).
- The hub answers `ToHub::AccountUsage`, `RoomCounts` and `AccountRooms` from its own state; the accounts task waits on the hub, the
  hub never on the task (module rule in `accounts_task.rs` and `hub_links.rs`). Every `settings` reply carries `rooms{total,
  unlinked, unlinked_bytes}`; a settings reply is told apart from a rooms reply by its `settings` key.
- Inbox: `api::route` answers 503 `busy` + `Retry-After: 1` for every route but the callback while `capacity() == 0`, and `ask`
  uses `try_send`; the callback and a gone task redirect `#signin=incomplete` (was `unreachable` for a gone task). The 10 s test
  is `acceptance_yccg_b2a_slow` (nightly list in `.config/nextest.toml`).
- `admin settings set login optional|off` asks `settings` first to know whether login was required (CLI side, no wire field), to
  say "Rooms without an account sync again." only then. Account arguments are resolved by the CLI through `accounts` (an id or a
  prefix of 8 or more hex digits).
- A disabled (or deleting) identity's sign-in is refused `disabled` (`Reason::Disabled`, listed in `admin identities` as "disabled
  account"). `end_admin_rights(started)` sets `admin_until` to the start time, so `renew` survives a restart.
- Tests of earlier slices changed because the wire changed (assertions only): `admin` of `/api/me` (`true`/`false` became
  `"active"`/`"none"`/`"renew"`) in `acceptance_yccg_b1_signin.rs` and `acceptance_yccg_b1_tester.rs` (the restart case now
  expects `renew`), the settings reply and the golden `accounts.json` text in `admin_socket.rs`, `accounts_socket.rs`,
  the `rooms` row keys in `admin_socket.rs`, `InstanceSettings::set` got the time (`oidc_cloud.rs`, `acceptance_yccg_b1_signin.rs`).
  `acceptance_yccg_a4_tester.rs` and `acceptance_yccg_b1_turn_on.rs` run unchanged.
- Not in this commit: `/api/admin/*`, Allow, deletion (so `deleting` is only read), `auth_time`, the admin view, the UI. The guide
  and the security document describe "Link to my account" as the web app's, which commit 3 builds. The 60 s expiry is tested in
  `curvyo-account-core` (`ticket.rs`); the hub reads the real clock, so no server test waits for it.

**b2 build notes (implementer, commits 3 `feat(frontend)` and 4 docs, 2026-12-14; b2a UI, deviations from ux-notes 15)**
- One choke point for every connection: `SyncTransport` has an optional `beforeOpen` (`lib/syncTransport.ts`) that runs before each
  socket opens; `lib/relayCredentialState.ts` `prepareSession` (open workspace, every background runner) and `prepareGroup` (the
  device group) fetch a ticket (`POST /api/ticket`, `{}`, JSON) for a browser with a session, then hand the wasm session
  `sync_prepare(group room, who, account, ticket, link)`. The desktop app takes the same path (`isTauri`: `who` `desktop`, no ticket,
  `DeviceGroup` named). A cloud that cannot hand a ticket out (503, no answer) is a failed attempt tried again with the session's
  backoff; a 401 connects without one and the page reads `/api/me` again. Pairing has no `beforeOpen` (pairing needs no login). A
  connection waits (`READY_MS`, 12 s at most) until the page knows its place, its session and its device group, so a group that is
  linked is named from the first connection on. The key backup exchange (`lib/keyBackup.ts`) sends no `Ticket` in this commit: a backup
  write after the grace on a required cloud needs one (B4's restore path builds it with its first user); recorded in the debt file.
- `curvyo-editor-wasm/src/cloud_access.rs` `CloudAccess` (one per `SyncLink` and one in `DeviceGroupGlue`): who the device is, what the
  cloud refused (`login-required`, `account-disabled`, and `Refused{protocol}` read as `needs-newer`), the grace end, the `Link`
  answer. A refused link keeps its `SyncEnd::Refused`; the views add `access` and `grace`, `blocked_state` gives the state word to the
  File tab header, the pill and the state line, the group's own row and detail lines show it. The device group names its own room in
  `DeviceGroupGlue::start` and `retry`; a room session names the group by `sync_prepare`.
- (Proposal) A refused session cannot be asked again (the client session ended). A refused device group is built again from its saved
  files (`useDevices` `reviveGroup`, `resumeFrom`), the open workspace link is dropped and resumed from its marker
  (`useWorkspaceSync`), a background runner waits `ACCESS_RETRY_MS` (10 minutes, `endedStep` `retry-slow`); all three also at window
  focus. No tight loop: the window focus and the ten minutes are the only triggers.
- (Proposal) The `Link{room}` goal is not stored per room: while this browser's group is the account's, every ticketed connection of a
  room session carries `link: room` and the relay answers an unchanged link `done` without a write. The cascade after a press also
  calls `link_room_to_account` on the open session and every background runner. The group's `Link` rides every connection until its
  answer (`wantGroupLink`), so a press made on an unticketed connection is sent at the next ticketed one (the 30 s timeout line then
  says so).
- (Proposal) `/api/me` `admin` is a word since commit 2: `active` and `renew` both read as the Admin of the provider line.
- (Proposal) A Share the cloud refuses for want of a login says `This cloud requires a login to add rooms. Link your devices in the web
  app at cloud.lan. Your work stays on this device.` at once (no 15 s wait), under the pressed control through the existing failure line.
- Not built, recorded in `docs/technical-debt.md`: the greying of the controls that make a new room after the first such refusal (ux-notes
  15.3 "from then on those controls are greyed with the reason"); `Add a device` with no group yet: the pairing now ends with the room-creation sentence as a notice (b2a UX fixes), the line under the control is still the group's own state; a key backup write carries no ticket.
- The sync-core client never falls back to protocol 3 once it sent a `DeviceGroup` (A6 rule of commit 1), and a device in a group sends
  one in every login mode: a cloud older than protocol 4 is therefore not reached by a current app in a device group (open point for
  the architect, see the report).

**b2a UX fixes (implementer, after the browser reviews `b2/ux/review.md`: M1, M2, S1 to S4; second pass `b2/ux2/review.md`: M3, M4, S5 to S7)**
- M1 (cause): the start effect of `useDevices` resumed the saved group (`WasmDeviceGroup.resume`) as soon as the browser store and the
  keys answered, which is long before the wasm module is loaded (15 to 19 s here); the call threw `__wbindgen_malloc` of undefined, the
  group was never attached and `relayCredentials.setGroup` never ran, so every room connection waited the whole `READY_MS`
  and named no group. Fix: `lib/groupStart.ts` `startGroup` (tested in `tests/group_start.test.ts`) reads the saved group, waits for
  `wasmReady()`, resumes inside a try/catch and always answers "group" or "none"; the effect then attaches or calls `setGroup("")`.
  `reviveGroup` also waits and catches, and `prepareSession` / `prepareGroup` wait for `wasmReady()` before comparing addresses (a wasm
  call) and `sync_prepare`. `READY_MS` stays as the backstop only: with every path answering the group, no connection waits for it.
  The resume call is older than b2a: `main` has the same race (the page then simply had no group, a silent "Only this device" after a reload).
- M2: `LinkRow` focuses the Link button after `linking` -> `idle` with an alert. S1: the row is `items-start`, the button sized to its label.
  S2: the Link row keeps one polite `status` mounted empty (text only while linking); the grace line has an empty polite span that takes its
  text after the first paint. S3: `open` and `confirm` call `account.check()`, a row that goes away drops a stale confirm. S4:
  `account_disable` lists the rooms (ONLINE) before `put_gate` closes the connections; test `b2a_s4_disable_counts_online_before_it_closes_the_connections`.
- Known deviation fixed: a group started without an owner on a required cloud ends the pairing on both sides (`refuse_add`) and shows
  "This cloud requires a login to add rooms. ..." as an alert notice; the group's own access alert stays in My devices.
- Second pass. M3 (cause): the first account check timed out while wasm loaded and `setSession(false)` marked the page signed out; the
  group connected without a ticket before `/api/me` answered and nothing reconnected it when the page turned signed in. Fix: a failed or
  timed-out read of `/api/me` or the well-known file leaves the session unknown (only a 200 with `signed_in:false`, or `login: off`, is
  "out"); `RelayCredentials.onSessionChange` / `sessionFor` and `SyncTransport` (`SessionWatch`, `sessionChanged`) reconnect a connection
  opened under the other state once (drop, `sync_disconnected`, `sync_network_back`), for the group, the open room and the background
  rooms; Link reconnects first when needed. Pure step `lib/sessionReconnect.ts` (`tests/session_reconnect.test.ts`). M4: the focus goes to
  Sign out on the edge "linked and settled" (either order of the account check and `done`). S7: a sign-in that ended under an open Link
  confirm puts the focus on the first provider button. S5: the opener of a pairing refused by a login-requiring cloud gets one alert, the
  add-rooms sentence in its panel (no canvas notice, the group's access alert is shown but not announced then), and no "New code"
  **(Proposal)**; the joiner keeps "Pairing was stopped on X. Nothing was shared." because the protocol does not tell it the reason (a
  frame would be needed, not done). S6: the device row's state line keeps its node when its text changes (key by role, not text);
  not confirmed in a browser.
- Third pass (`b2/ux3/review.md`: S5a, S5b, S6), verified by tests only, not in a browser (`tests/pairing_end.test.ts`). S5a: the group's
  access alert decided "quiet" once, when it mounted, before the pairing was marked refused; it is now quiet while this page's pairing
  block is open (`accessAlertQuiet`, decided at render). S5b: the refusal reason was read from the live access state, which clears on the
  re-check; `stampRefusal` stores `reason: "login-required"` in the opener's view when the pairing ends and keeps it, so the panel keeps
  the add-rooms sentence and no "New code" until it is closed. S6: the own row's state line is always rendered (`DeviceStateLine`, a
  polite status, empty without a word) and `keepLastWord` keeps the last word for 5 s after a re-check of a refused group, so the
  node is neither removed nor announced again on each focus. Open: a state word that really clears within those 5 s shows until the next view.
- Documented, not changed: a ticketed connection keeps its account after Sign out (security document tickets row, ADR zway note, debt entry).

**b3 Sign in from the desktop app** (tasks as decided by the architect pass of 2026-12-15, ADR k68q note b3;
points a to f are those of criterion 40)
- [x] B3.1 Server: `GET /api/oidc/start?provider&app&state&challenge` (303 to the provider), `Intent::App`,
  the one-time code (`curvyo-account-core/src/app_code.rs`, 60 s, single use), the 303 to
  `http://127.0.0.1:<port>/curvyo-signin?...`, `POST /api/oidc/redeem` (PKCE S256 over the verifier's text),
  sessions of kind `app` (never admin; `sessions.json` kind `app`), `Authorization: Bearer` on the seven
  routes of the pass with its CSRF rule. Tests first with the test provider, including the no-token-in-any-log
  test. Criterion 40 points b, c (server half) and f (a revoked app session is refused).
- [x] B3.2 Desktop host (second dispatch): `app_signin.rs` both ends of the wire, `cloud_http.rs`,
  `cloud_session.rs` (key store only), `curvyo-app` flow, loopback listener (exception X1), commands.
  Criterion 40 points a, c, d, e and the log test of b on the app's side.
- [x] B3.3 Sessions list and revoke: `GET /api/sessions`, `POST /api/sessions/revoke` (server, with B3.1's
  tests; for cookie and bearer, no address or device in a row, a session's end closes no relay connection),
  then the rows in the Account block of the browser and of the desktop (second dispatch). Criterion 40
  point f.
- [x] B3.4 Docs: the guide's desktop sign-in and sessions section (criterion 43 part), the security document's
  threats rows, section 7 "Desktop app" and §12.4 row 28, the debt entry for the shared-computer residual.

**b3 build notes (implementer, second dispatch: B3.2, B3.3 rows, B3.4)**
- Pure ends of the wire in `curvyo-account-core/src/app_signin.rs`: `StartQuery::to_query` (the app builds, the server's `parse` reads it
  back) and `parse_loopback` (the app reads the redirect; `Landing`, the `state` compared by digest, anything else `None`), tests in
  `tests/app_signin.rs`.
- `curvyo-storage-io`: `cloud_http.rs` (`CloudTransport`, `UreqCloud`: https only, no redirect, 64 KiB, per-call timeout, bearer per request,
  no `Origin`), `cloud_session.rs` (`cloud-session:<origin>` record, `fresh_entropy`). `AccessToken` is the type of ADR 0090 (doc widened).
- `curvyo-app`: `cloud_signin_listener.rs` (X1 listener), `cloud_signin.rs` (the flow), `cloud_account.rs` (`CloudHost` and the nine
  commands). The page shown by the listener and every text are in `curvyo-ui-core/src/account_app_text.rs` (the three changed desktop
  lines of 16.6 in `cloud_access_text.rs`; `cloud` dropped from them, so `access_line`, `grace_devices_line`, `access_json`, `grace_json`
  lost that parameter and `requires_login_to_add` became the constant `REQUIRES_LOGIN_TO_ADD`).
- Frontend: `lib/accountApp.ts` (pure), `hooks/useDesktopAccount.ts`, `useSessions.ts`, `components/panel/DesktopSignIn.tsx`,
  `SessionList.tsx`; `RelayCredentials` presents a ticket on the desktop for the cloud its Account block found (`fetchTicket(address)`, the
  host makes the call); `LinkFacts.desktop` was dropped.
- Deviations from the pass and UX notes (each reversible in one PR): (1) polling instead of one blocking command: `cloud_sign_in_start`
  returns at once and the page reads `cloud_sign_in_read` every 500 ms (no event plumbing, Cancel needs no blocked call); (2) sign out
  deletes the bearer once the cloud answered (UX 16.3), not before (pass section 3), so a failed sign-out keeps the device able to end its
  session; (3) a second press while a sign-in waits changes nothing (criterion 40 d) instead of cancelling the first (pass section 4);
  (4) the "ended" line of the desktop is the host's in-memory mark (debt entry), not a stored flag; (5) the Sessions count shows after
  the first opening (decided in ux-notes 16.5 after the UX review); (6) the frontend tests are `node:test` files (the repo's runner), not vitest.
- Not verified without running the desktop app: the real browser opening (`open::that_detached`), the window raise and the taskbar
  request, the system key store on each OS, focus order and the 244 px layout of the new rows, and a real provider.

**b3 Review fixes (implementer, 2026-12-15; architect review R1, R2 a to e, S1 to S9)**
- R1 `host_of` reads a bracketed IPv6 literal whole and compares lower case (`cloud_account_tests.rs`, first test written red). R2: the
  security document 7.2 and the module doc of `cloud_signin.rs` now say what the code does (state only in the start address; sign-out
  with an unknown bearer is 200; listener closes silently on silence, over the limit and Cancel; 403/429/503 keep the record, a sign-out's
  401 is its success; a query without `app` is the 404). Code change: the listener never reads past `HEAD_MAX` (8 KiB), as written.
- S1 guide sentence and a debt entry; S2 `accounts_sessions.rs`; S3 `fresh_entropy` in `credentials.rs`; S4 `cloud_account_commands.rs`
  (and a debt line for `route`); S5 `http.rs` comment; S6 no bearer is stored after Cancel (`redeem` checks the flag), the lock wait is a debt
  line; S7 debt line; S8 Appendix A rows; S9 verifier, redeem request and answer wiped (`zeroize` as a direct dependency of `curvyo-app`,
  already locked).
- Not covered by a test (tester's points): the server has no clock seam for the app-session limits (idle 7 d, absolute 30 d are tested in
  `curvyo-account-core` only); the Account block's busy state and Cancel are not UI-tested.

**b3 UX fixes (implementer, 2026-12-15; UX review of the running desktop app and browser)**
- Major 1 (criterion 40 e): the cause was not the transport. A refused link has *ended* in the session (`on_refused` ends it), so
  `SyncTransport.sessionChanged` has nothing to redo; what re-dials is the ask of ux-notes 15.3 (drop the ended link, resume it), which ran
  only at window focus and every ten minutes, and the focus comes before the sign-in finishes. The browser works because its sign-in
  reloads the page. Fix: `lib/accessAsk.ts` asks at once when the page's session changed (`useDevices` for the group and the background
  workspaces, `useWorkspaceSync` for the open workspace). At start a desktop that held a session waits for the host's answer
  (`RelayCredentials` place `unknown` while `hadSession()`; `useDesktopAccount` asks the host once at start and releases the wait with no
  Server row or no cloud); one that never held a session is not delayed. Tests: `tests/accessAsk.test.ts` (written red first), including the
  revoked app session (ticket 401 tells the page, who is `ended`, the block reads `cloud_me` again and shows "Sign in again").
- Major 2: line 2 of a session row wraps. Minor 1: ux-notes 16.5 says the count shows after the first opening; debt line dropped. Minor 2:
  right padding on the count. Minor 3: the spinner after 500 ms (`delayedFlag`). Minor 4: `ml-auto` on Cancel. Minor 5: Copy address tooltip below.
  Minor 6: the word is `membership_word("this-device")` with a space, in Sessions and in My devices (both places). Minor 7: after revoking the last
  visible row of a folded list the focus goes to "Show all" (`focusAfterRevoke` with a limit); tests in `tests/sessionsUx.test.ts`.
- **What the UX run did not see** (still needs eyes): window raise and attention (no window manager on the Xvfb), the 10-minute wait ending,
  throttled sign-in, Sign in again (blocked by Major 1; now reachable, not yet run), the grace line and "requires a login to add rooms" on screen
  (texts checked in Rust), a desktop with no group creating its room on a required cloud (the room is made only when a device joins), coarse
  targets, a real screen reader, the panel in a dark theme (the panel tokens do not change under `.dark` in this build).

**b3 UX fixes, second pass (implementer, 2026-12-15; review `b3/ux2`)**
- Blocker: a signed-in desktop opened to a blank window. The start check got `cloud_me` (0.9 s) before the wasm module (1.3 s) and the render
  body called `account_shown_name`, which threw and unmounted the app (no error boundary exists; none added here). Now `check()` waits for
  `wasmReady()` (`lib/desktopStart.ts` `afterReady`), the name is read there once (`safeText`, kept in state) and no text call of the hook runs
  in a render; `relayCredentials.setPlace/setSession` (which compare addresses in the module) run only after. Tests: `tests/desktop_start.test.ts`.
- First dial hold: the cause was `useCloudOrigin`, which on the desktop ended the wait at once with `setPlace(false)` (its "no cloud origin" branch
  also covered `isTauri`), a few ms after `RelayCredentials` began holding for a desktop that held a session. The desktop's place is now only its
  Account block's (`originStart` = "desktop"); a desktop that never signed in is still `none` from the constructor (no wait).
- Minor A: `keepLastWord` kept the refusal word 5 s after every revive, also when the group was admitted; it now applies only while the revived
  group is not `online`. Minor B: a voluntary Sign out sets no "Your sign-in has ended." (`endedElsewhere`). Minor C: while the pairing block
  says the cloud refused the group, the group's access alert is not drawn (`accessAlertShown`). Minor D: a revived group takes the own label of
  the one it replaces (`ownLabelToKeep` + `set_own_label`; a never-online group did not hold it in its list). Minor E: the Copy address tooltip
  opens to the left. ux-notes 16.6 gained the sign-out sentence (Proposal).
- **Still not seen** (needs eyes in the app): the start of a signed-in desktop with real timing (release and debug build, no blank window), the first
  dial after a start with `/api/me` delayed 1.5 s and 3 s (it must follow `POST /api/ticket`), "Login required" and the alert leaving with the ticket
  dial, the own row name after a revive, Copy address tooltip by keyboard; and from before: window raise and attention, the 10-minute ask ending,
  throttled sign-in, coarse targets, a real screen reader, the panel in dark theme. The alert's 5 s stay of Minor A was not found in code (the
  word is `keepLastWord`'s); if it still stays, the view is not re-read after the admission.

**b3 UX fixes, third pass (implementer, 2026-12-15; review `b3/ux3`)**

- [x] **Major 1** A signed-in desktop whose start check got no answer (cloud down at start, `/api/me` hanging past the hold) stayed refused after the cloud was back: the group dialled without
  a ticket and nothing asked the host again until the Share tab was shown. `useDesktopAccount` now runs the check again when the Server row turns Connected and while a dial is refused
  `login-required` with the session unknown (`lib/sessionRecheck.ts` `recheckDue`: desktop only, only if the device held a session once, at most one check in flight, back-off 2 s doubling to 60 s
  while the host gets no answer; a never-signed-in device asks nothing). Once the session is known the existing ask-now (`AccessAsk`, session change) dials with a ticket. While the session is
  unknown the group's alert and its Sign in again button are not drawn, the state word stays (`quietWhileUnknown`, applied to `devicesForTabs` in `PropertiesPanel`).
  Tests, red first: `tests/session_recheck.test.ts` (cloud down then up, hanging then answering, one in flight, never signed in, signed out still draws the alert). Covered by `tsc` only:
  the effect in `useDesktopAccount` (timer, in-flight bookkeeping), the `PropertiesPanel` wiring and `sessionUnknown`. The Connected edge needs the Share tab's probe (`collab.reach`); the refusal path does not.
- [x] **Minor** the alert after Sign out and the opener's own name: debt entries in `docs/technical-debt.md` (not fixed here).
- **Still not seen** (needs eyes in the app): the first dial of an open synced workspace, window raise and attention, the 10-minute ask ending, throttled sign-in, coarse targets, a real
  screen reader, the panel in dark theme, a release build; and the Major 1 fix itself (cloud down at start, back later; `/api/me` held 20 s).

**b4 Restore my devices** (split 2026-12-15 into b4a and b4b; architect pass and its "Reconciliation
2026-12-15", ADR zway note 2026-12-15)

*b4a "Restore my devices"* (criteria 31 a to d, 32 a and b, 33 a to d, 34; browser restore only, one code
per group (Proposal), the `0096` "Restore with passkey" button stays, Frage zjm7)
- [x] B4.1 `curvyo-crypto-core`: `recovery_code.rs` (new): `RecoveryCode` from 16 caller bytes, the
  26-symbol Crockford text (128-bit big endian, first symbol `0` to `7`), `parse` (any grouping;
  separators `-`, `.`, `_`, Unicode whitespace; case folded; `O` to `0`, `I`/`L` to `1`; one `Malformed`),
  the 5-5-5-5-6 display; HKDF-SHA-256 salt `curvyo-recovery-v1`, infos `identity` 64, `wrap` 32, `id` 16,
  `write` 64; `RecoveryCodeKeys` (recovery identity, record keys, `check` of the opened record's
  identity); named constants for Appendix A; secrets wiped on drop, `Debug` redacted. `crockford.rs`
  (moved alphabet and symbol reading of `pair_code.rs`). `backup.rs`: `BackupWriteKey` (id and write
  key without the wrap key: delete and link by a device that holds `backup_write`), the `BackupLink`
  signature (`curvyo-backup-link-v1`). Vectors `recovery_code_v1.json`, golden `recovery_record_v1.bin`.
  Criteria 31a, 31d, 33a.
- [x] B4.2 `curvyo-sync-core` and `curvyo-document-core`: `sync-core/recovery_code.rs` (new, pure): the
  restore as state (read record, check identity and server, act as the recovery identity, `AddMember`
  of the new device in the group, only the `Add` of it in each workspace `reconcile` plans, forget the
  keys), finishing a cut-off restore by entering the code again, Make refused in a frozen group,
  New/Remove (`RemoveMember` of the recovery members present when the form opened, one `NewEpoch`,
  old record deleted with `backup_write`), the last device's Leave removing the code first. `backup.rs`:
  exchanges from keys, delete and link with a `BackupWriteKey`; the client frame `BackupLink` (tag
  `0x15`, golden bytes). `document-core/devices_list.rs`: the optional recovery member fields
  (`recovery`, `made`, `used`, `used_for`, `backup_id`, `backup_write`), format stays 1, old readers
  ignore them. Simulator: a whole restore (group, relay, fresh device), a cut-off restore finished,
  a removed device or recovery member not re-admitted, a relay holding everything but the code opens
  nothing, 100 wrong codes then the real one. Criteria 31a to d, 34.
- [x] B4.3 `curvyo-sync-core` relay and `curvyo-sync-server`, `curvyo-account-core`: the relay side of
  `BackupLink` (pinned write key, owner, answers `BackupDone`, `login-required`, `unknown`,
  `forbidden`; a put never links, a delete drops the link, 64 per account), `links.json` `backups`,
  the account's backup list and count, deletion of linked backups with the account, the ticket on
  backup writes (the server side takes a ticketed write and tests it; the client sending the ticket stays
  with the debt "b2a: a key backup write carries no login ticket" and B4.4). Criteria 33a to d, 31d.
- [x] B4.4 (B-UI) browser and desktop: Make, New and Remove recovery code (desktop too), the "Recovery
  code" row, Restore my devices in a fresh browser (code field, Use a device code, I have none of
  these with the honest text, no Start over), the passkey `backup-keys` record and linking without a
  prompt. Criteria 31a to c, 32a and b, 33a and b.
- [x] B4.5 Docs: guide, security document (P1, recovery labels and `curvyo-backup-link-v1` to Built,
  5.5 and the §8 rows), debt "No key recovery for encrypted cloud sync" rewritten, the residual of a
  removed device holding `backup_write`. Criteria 31d, 33c.

*b4a build notes (implementer, 2026-12-15)*
- Customer answers recorded by the lead: Frage zjm7 **A** (the 0096 "Restore with passkey" button left My devices;
  "Use a passkey" is only in the Restore my devices form; `key_backup_text::RESTORE_LABEL` and its wasm key `restore`
  are removed; the browser script `frontend/tests/browser/key-backup.cjs` presses Restore my devices, then Use a passkey);
  Frage bg64 A (b4b, not built).
- Rust: `curvyo-ui-core/src/recovery_code_text.rs` (the words, `normalise`, `paste_text`, the file text);
  `curvyo-editor-wasm`: `device_group_recovery.rs` (the recovery member: not a row, not counted, not a last-device
  blocker; admit, remove, queue of record deletes, list entry), `recovery_restore_glue.rs` (the restore as one
  transport port over the group room as the recovery identity and each workspace room in turn; tests
  `recovery_restore_glue_tests.rs`), `wasm_recovery_code.rs` (the bindings: `WasmRecoveryMake`,
  `WasmRecoveryRestore`, `ticket_frame`, `key_backup_writer_bytes`, `link_stored`), `curvyo-app/src/recovery_code_file.rs`
  (the desktop save dialog).
- Frontend: `lib/recoveryCode.ts` and `lib/restoreSteps.ts` (pure rules, `tests/yccg_b4_recovery_code.test.ts`),
  `lib/backupLinks.ts` (`backup-keys`, ticketed writes, linking held records once per account and session),
  `hooks/useRecoveryCode.ts`, `hooks/useRestoreDevices.ts`, `components/panel/RecoveryCodeBlock.tsx`, `RestoreForm.tsx`,
  wiring in `MyDevicesBlock`, `AccountBlock`, `ShareTab`, `useKeyBackup`.
- Deviations from the notes: the cut-off line leaves when every synced workspace has a detail line on this device's own
  row (a heuristic for "arrived"), not by a per-workspace state; a record naming a plain address in a code restore is
  refused as "does not work" (Make never writes one; the 3.6 form is for passkey records); Copy is a labelled button
  ("Copy" / "Copied") not an icon-only one. Not run here: any browser or app session (see the implementer's report).

*b4b "Start over with an empty cloud space"* (criteria 30, 32c, 32d, 36, 37, 38, 39; Frage bg64 A; architect
pre-build pass 2026-12-16 `b4b/architect-pass.md` decisions 1 to 4; three dispatches)

Dispatch 1, core and server:
- [x] B4b.1 `curvyo-account-core` (32d, 38, 39): `links_file.rs` `old` on `Link` and `BackupLink` (written only
  when true, after the other keys; `"old": false` damaged; any number of old groups, one current group per
  account), golden `links_v1_old_space.json`, the two older goldens byte-equal; `transaction.rs`
  `Intent::StartOver`, `Intent::DeleteOld`, `fresh_account()`; `audit.rs` `StartedOver`, `OldSpaceDeleted`,
  `FreshSigninRefused {act}` (`FreshAct`), golden lines appended; `start_over.rs` (new) `START_OVER_HEADROOM`
  1 MiB and `start_over_full` (Proposal).
- [x] B4b.2 `curvyo-sync-core::relay` (32d): `RoomLink.old`; `relay/old_space.rs` (new: `Relay::start_over`,
  `old_rooms`, `replace_links`; `Backups::start_over`, `old_listed`, `drop_old`); `link.rs` rule 2 (an old
  room: `Link{group}` `linked-account`, `Link{room}` `done`, no write; the second-group test counts current
  groups only); `gate.rs` `link_genesis` rule 3 (unticketed genesis through an old group is old); `backups.rs`
  old marks (`with_old`, `old`, `current_listed`; a link of the same owner leaves an old record old, another
  owner's moves it as current; delete and `drop_owner` drop the mark). Tests in `relay_gate.rs` and
  `backup_links.rs`.
- [x] B4b.3 `curvyo-sync-server` hub (32d, 38): `hub_old_space.rs` (new: `ToHub::OldSpace(OldSpaceAsk::{StartOver,
  Rooms, DeleteBackups})`, the `start-over` line, the undo); `hub_links.rs` (`write_links` writes no line for a
  change of `old` alone, `links_file_of` writes the marks, `account_usage`: `linked_group` current only,
  `backups` current only, new `old`; `drop_backups` shared by account deletion and old space); `server.rs` reads
  the marks at start; `api_ticket.rs` `GET /api/account` key `old`.
- [x] B4b.4 `curvyo-sync-server` routes and steps (32c, 32d, 37, 39): `accounts_old_space.rs` (new: starts,
  headroom, confirms, steps of pass 3.2 and 3.3); `api_old_space.rs` (new: the two start routes); `api.rs`
  dispatch (CSRF, not in `bearer_route`); `oidc.rs` `fresh_account()` for `prompt=login`/`max_age=0` and the
  300 s check; `api_fresh.rs` (new: the fresh callbacks moved out of `api_oidc.rs`, the fragment keys);
  `accounts_signin.rs` messages; `accounts_delete.rs` `fresh_refusal` shared. Integration tests
  `curvyo-sync-server/tests/old_space.rs`.
- [x] B4b.5a `curvyo-ui-core` (32c, 32d): `start_over_text.rs` (new) with tests; `cloud_access_text::
  GROUP_DELETED_ALERT` new text (U5), the frontend test's expected string with it.

Dispatch 2, wasm glue and frontend (after UX U1 to U7):
- [x] B4b.5b exports of `start_over_text` in `curvyo-editor-wasm/src/wasm_start_over.rs` (new: one file, so
  `wasm_account.rs` stays as it is).
- [x] B4b.6 frontend (32b re-checked, 32c, 32d): `lib/startOver.ts` parses `old` and holds the rules (`lib/account.ts`
  is unchanged); `hooks/useStartOver.ts`; `useDevices.ts` `startGroup()`; `RestoreForm.tsx` Start over with
  `TypedNameConfirm` (`StartOverForm.tsx`); `AccountBlock.tsx`, `OldSpaceRow.tsx`. `MyDevicesBlock.tsx` unchanged.
- [x] B4b.6a `curvyo-account-core` `links_file.rs`: `"old": null` is a damaged file like `"old": false` (test first).

Dispatch 3, docs:
- [x] B4b.7 security document (architect pass §4: 5.1 rows, 6, new 7.3, 8, 9, 12.4, Appendix A), `docs/guides/sync-server.md`,
  debt entries (`docs/technical-debt.md`, "b4b: what Start over and the old cloud space leave"). `docs/design-system.md`: no
  rule changed, no row. Open: the spec `Status:` line when the PR opens.

*b4b review fixes (implementer, 2026-12-17; architect review R1 to R10, S1 to S6, F1, F2; tester findings)*
- [x] **Tester finding 1** (criterion 32c (2)): `START_OVER_CONFIRM` did not name the button. It is now built with `concat!` from the
  one spelling of `OLD_SPACE` and `DELETE_OLD_SPACE` and says "in Account, under Old cloud space, press Delete old cloud space (with a new
  sign-in)"; ux-notes 17.7 follows. **Tester finding 2** (criterion 32d (6)): `start_over_full(true)` is built from `DELETE_OLD_SPACE`
  ("press Delete old cloud space in Account or ask your cloud admin for more"); ux-notes 17.7 and the text table follow.
- [x] **R1** `persist` (`useDevices.ts`) reports a failed key or file write and holds what was not written for the next call of the same
  group; `foundGroup` returns `failed`/`store` and `useStartOver` sends no `Link` (`foundResult`, `startOver.test.ts`).
- [x] **R2 to R10, S3** security document corrected sentence by sentence against the code (fresh sign-in outcomes, `provider` of the
  fragment, headroom counts rooms only, the directory-sync window, the retry, the relay table rows, the grace, backup moves, the time
  of the last write, the cookie-thief row).
- [x] **S1** the old device group rooms are deleted first (`Relay::old_rooms_groups_first`, test in `relay_gate.rs`). **S2** `Backups`
  methods moved into `backups.rs` (a pure move; the fields are private again). **S4** a retry whose kept group was refused lets it go and
  founds anew (`reuseFounded`). **S5** `NotStarted::Full` removed. **S6** `delete_old_with_a_stale_or_foreign_sign_in_deletes_nothing`.
- [x] **F1, F2** debt entries (`docs/technical-debt.md`). **S7** is the lead's (the PR text justifies `hub.rs`).

*b4b build notes, dispatch 2 (implementer, 2026-12-16)*
- Wasm: `wasm_start_over.rs` exports `start_over_texts_json` and one function per text function of `start_over_text`;
  the day of the old space's tooltip is made in Rust (`start_over_old_space_tooltip(rooms, bytes, last_write, offset)`).
- Frontend: `lib/startOver.ts` (pure: `old` of `GET /api/account`, both fragments, the starts' answers, which control shows
  when, what a return asks, the founding steps; `tests/startOver.test.ts`), `lib/startOverText.ts` (Rust's words),
  `hooks/useStartOver.ts` (the two starts, the returns read once and removed, the continuation), `StartOverForm.tsx`,
  `OldSpaceRow.tsx`, wiring in `AccountBlock`, `RestoreForm`, `ShareTab`, `PropertiesPanel`, `useAccount` (`old`), `useDevices`
  (`startGroup`, `groupKnown`). `useDevices.startGroup` is exported under that name but the callback is `foundGroup` (the file
  already imports a `startGroup` from `lib/groupStart`).
- Deviations from the notes: (1) the continuation after `done` waits for `groupKnown` (the saved group was read) so a browser that
  has a group never founds a second one; (2) a founding that never connected keeps its group and the continuation stays as the
  retry (a second press waits for that group again, no second group); (3) the founding cannot report `full` (the browser cannot tell
  that refusal), it says "the cloud could not save it"; (4) after a founding whose `Link` was refused the Link row shows without
  its own refusal line (the link hook did not ask); (5) the Restore row shows in state S, so `restoreEntry`'s `accountLinked`
  is "a current group or an old space" (`accountHasSpace`); (6) a damaged fragment reads as `failed` for both acts (never `done`,
  never `deleted`). `503 {"error":"busy"}` is the table's `failed`, not "Not connected".
- Only helper tests: everything with a click or a focus (the confirms and their focus return, "Starting..." and the retry, the
  focus on Make a recovery code after `done`, the outcome lines after a return, the row's tooltip) is built from the notes and
  not seen in a browser.

*b4b build notes, dispatch 1 (implementer, 2026-12-16)*
- Wire as built: `scratchpad/b4b/wire-as-built.md` (for dispatch 2).
- `Backups` keeps its `links: BackupId -> Owner` and gains a separate `old` set (always a subset of the links),
  so `links()`/`with_links` and every existing caller stay as they were; `with_old` restores the marks.
- A second Start over with nothing current writes no `start-over` line and no file (the outcome is `done`);
  the line records only a Start over that set something aside.
- `full` at the callback writes no `fresh-signin-refused` line (its reasons are `not-fresh` and
  `other-account` only).
- `409 none` for Start over: no room link, no backup link, no old space. Delete old: no old link.
- The quota headroom uses what the account's links store (`stored_bytes`, old rooms included), the number
  `GET /api/account` shows as `bytes`. `QUOTA_MIN` (1,000,000) is below the headroom (1,048,576), so the
  smallest quota always refuses Start over (Proposal; the text names the cloud admin).
- The session cookie is cleared only by `#delete=deleted` (`Intent::Delete`), never by the two new acts.
- `hub.rs` is 527 lines (516 before): the new questions are one `ToHub::OldSpace` variant handled in
  `hub_old_space.rs`. `relay_gate.rs` (a test file) grows by two tests to about 1,300 lines.
- `BACKUPS_PER_ACCOUNT_MAX` (64) counts old records too (the storage bound stays exact).


*b4a review fixes (implementer, 2026-12-15; architect security review R1 to R3, S1 to S10)*
- [x] R1: every restore session takes its seeds from `curvyo_crypto_core::restore_session_seeds` (HKDF-SHA-256, info
  `RESTORE_SEEDS_LABEL` ‖ room ‖ session number) with a counter raised for the group join and each room of each pass
  (`recovery_restore_glue.rs` `seeds`). Tests `every_session_of_a_restore_has_seeds_of_its_own` (red first),
  `restore_seeds_differ_by_room_and_session`. Pairing and the passkey restore build their sessions from host seeds per
  session; the group glue's join retry reuses its seeds only for a session that was never admitted (no wrap sealed).
- [x] R2: `SyncSeeds` is `Clone`, `Zeroize` and wiped on drop (`ZeroizeOnDrop`); the group glue keeps a `SyncSeeds`
  instead of its `Copy` `Seeds`; the restore's pool is `Zeroizing`. Test `seeds_are_wiped_on_drop` (red first: did not
  compile). New dependency edge `zeroize` 1 for `curvyo-editor-wasm` (already in the lock, MIT/Apache-2.0).
- [x] R3 a to k: security document K11, P1, E6, 5.1, 5.2, 5.3, 5.5 items 1 and 4, §6, §8 (code holder, data
  directory reader, write-key account, guesser, bearer thief), §9, §12 row 6, C3, 2.1, Appendix A; server guide.
- [x] S1 `DeviceGroupGlue::join_for_restore` (no `rotate()`), test `a_restore_session_never_renews_the_group_key`
  (fails without the mode). S2 no `Ticket` on backup reads (`useRestoreDevices.ts`, `useKeyBackup.ts` restore and the
  plain-address probe). S3 kept: criterion 33 c names ids and sizes, so `GET /api/account` keeps `backups: [{id,
  bytes}]`, now documented. S7 the save command suggests only a base name and writes a new temporary file with mode
  `0600`, then renames (tests in `recovery_code_file.rs`). S8 `RecoveryCode::ct_eq`, `PartialEq` only in the crate's
  unit tests. S9 the typed text crosses into wasm once per change (`useMemo`), not per render.
- [x] S6: `recovery_restore_glue.rs` split (`recovery_restore_rooms.rs`: the workspace passes), `wasm_recovery_code.rs`
  split (`wasm_recovery_restore.rs`, `wasm_recovery_code_words.rs`); module docs fixed. `recovery_restore_glue_tests.rs`
  (520 lines) stays one test file: one rig for all restore tests. `device_group_glue.rs` was over 500 before b4a.
- [x] S4 not built (a background read and a row state): debt entry "A lost recovery record is not noticed until the
  code is used". S5: ADR zway note 2026-12-15 (b4a review) and debt "The recovery member is a group admin". S10: guide
  "No rollback past this version". R3 b: debt "A device's data directory holds the recovery record's write key in clear".

*b4a UX fixes (implementer, 2026-12-16; UX review of the running app and browsers `b4/ux/review.md`, architect
follow-up F1)*
- [x] B1 (criterion 31 c, 17.5 end state): `WasmRecoveryRestore.open` read the page's 64 secret identity bytes as the
  public encoding (`Identity::from_bytes`), so the member the restore added was not the browser, whose group session
  was then refused `NotAMember`. `RecoveryRestoreGlue::new` now takes the stored 64 bytes and derives the public
  identity (`IdentityKeys::from_entropy`), as `WasmDeviceGroup.join` does. The earlier glue test built the device as a
  public identity itself, so the wasm boundary's conversion was never under test. Test
  `reload::the_member_a_code_restore_adds_is_the_browser_its_stored_group_resumes_as` (red first): restore with A
  offline, the browser's group joined and later resumed only from what the page persists, online, own row a browser,
  the workspace's key arrives, A's row "Online" with the browser glyph and "Used ... for Firefox". d6ef9c2ff (seeds)
  was not involved.
- [x] Major 1 (17.6): `linkHeldRecords` runs through `DevicesApi.linkBackups` from `useLinkAccount` whenever
  `linkRunKey` (signed in, the group the account's, online, the code members) differs from the last one linked: at
  Link to my account, once per session, after Make or New. Tests `linkRunKey`/`linkDue` (TS) and
  `a_code_made_while_signed_in_is_linked_to_the_account_by_its_list_entry` (glue, `Backups::links`).
- [x] Major 5: every end of a restore closes its connection (`every_end_of_a_restore_closes_its_connection`, green
  at once: the glue already queued `Close`); `runPort` now closes its socket before it calls the port and survives a
  port that throws. The browser's 84 reads without a close frame were not reproduced by reading; debt entry.
- [x] Major 2 to 4: focus back on the opener (`focusSoon`, `focusBackToRecoveryButton`; own row found as
  `data-row-first="own"`, which a paired own row never had); `RecoveryCodeField` (two 20 px lines, `CODE_FIELD`);
  `recovery_code_text::regroup` keeps the caret after the same characters, a caret at a group's end before its hyphen,
  a foreign character and a 27th one visible and named in the line under the field (`codeFieldLine`); tests in
  `recovery_code_text.rs` and the TS file.
- [x] Minor 1 to 11: code display two nowrap halves, the third hyphen only on one line (container query); Copy an
  icon button with a hidden "Copied" status; Restore, Save code with Tooltip and `aria-description`, Use a device code
  with `aria-description`; the field takes the focus on an outcome; 27th character named; a pasted file becomes its
  code line in step 2 too; Leave's refusal under the own row, cleared at the next Leave; no device notice for a code
  member (`codes_seen`, test `making_and_removing_the_code_shows_no_device_notice`); the restored browser's glyph
  follows from B1 (it marks itself a browser once it connects); one passkey status (My devices hides its line while
  the restore form is open); Make hidden during the workspace pick. Minor 9's own row "A device": existing debt.
- [x] F1: `Entropy` wipes its seed on drop (`zeroize` now a direct dependency of `curvyo-sync-core`, already in the
  tree); `sha2`'s `zeroize` feature (SHA-256 cores and block buffers of every `Hmac`/`Hkdf`); `open` takes owned code,
  identity and pool and wipes them, the page zero-fills its arrays; session numbers `checked_add`. Security document
  P1, 5.5 items 3 and 4.
- Not seen in the review (still to look at in a browser): frozen-group, login-required and plain-address greyed
  reasons; login-required and account-disabled outcomes; a record naming a plain address; two devices pressing New at
  once; 244 px; a dark theme; a real screen reader; everything after a code restore (B1): time to the first
  workspace, the own row with focus, "Use the recovery code", "Some workspaces have not arrived".

*b4a UX fixes, second pass (implementer, 2026-12-16; review `b4/ux2/review.md`)*
- [x] M1 (17.2, 17.5): `recoveryFocusStep` keeps a Remove `pending` until the last Recovery code row left, in either
  order of the group update and the end of the removal flag (the old rule needed both in one render); `ownRowFocus`
  gives the focus to the own row again while it is on the page (the row is rebuilt when its member and then its
  workspace lines arrive) and moves it from Leave to the details button once that exists; the person moving the focus
  or 10 s end it. Code and passkey restore both go through the `paired` transition of `MyDevicesBlock`. Tests
  `tests/yccg_b4a_ux2.test.ts`, written first; the effects in `MyDevicesBlock` are covered by `tsc` only.
- [x] M2, m1, m5 (17.3, 17.9): the recovery member is not a device. `codes_seen` is filled at every list import and at
  construction (not only at a keyring change), and `take_out` notes the members before it removes them; an added member
  without a list entry yet waits in `pending_added` and is told only when its entry shows it is no code (a restoring
  browser met the code before the list arrived: "A device was added"); `removed_but_present` skips every known code, so
  neither "Removal incomplete, 0 of 2 workspaces" nor "A device is still in ..." appear. Tests (red first)
  `removing_the_code_member_is_no_device_removal_for_lines_or_notices` (restored browser and maker) and
  `the_makers_remove_shows_no_removal_lines`.
- [x] M3 (17.3): `sessionNeeded` (login required, signed out, no grace running; the Account block's `login` is now in
  `AccountView`) and `reasonWithSession` (after the plain-address cause, before every other) in `MyDevicesBlock`, which
  also swaps `open` for a no-op. The desktop's view has no `login`: its own refusal state still greys Make.
- [x] M4 (17.1, 17.4): `restoreOpenerReason` drops "Enter a name." (the restore uses the device name, the browser's
  default label as pairing does); `RestoreOpener` is never hidden and greys with the other reasons.
- [x] m2, m3: `partlyShown(..., running)` (the cut-off line is drawn only after the run ended); `quietRefusal` swallows
  the relay's "not a participant of this workspace" alert while a restore runs or its cut-off flag stands (new wasm
  function `workspace_not_admitted_text`, so the page compares the text and does not copy it).
- [x] m4: cause: a background room refused before the restore added this browser is retried after `RETRY_MS`
  (30 s). `restoreWake` calls `syncedRef.networkBack()` (clears the retry times) at the first look after joining, when
  the restore adds a room and when it ends, so the remaining rooms start at once.
- [x] m7 (17.9): `recoveryMemberIds(devices.view)`, the devices list's `recovery` field, names the participant
  "Recovery code" (`recovery_code_text("row-label")`) on the maker's own devices and takes away its Remove and its role
  action (Make member or Step down would break the code the same way); other makers see what they saw.
- [ ] m6, Minor 9 (second half): not fixed, debt entry extended. `the_makers_own_row_keeps_its_name_after_a_restore_while_it_was_offline`
  pins that the glue keeps A's name through a restore, so the restore does not make it worse there.
- [x] UX notes 17.3: the sentence says the third hyphen is not drawn at the break.
- Not seen (review "Not seen", still to look at in a browser): frozen-group and plain-address reasons; account-disabled
  outcome; opening a restored document in a browser (no surface in this build); two devices pressing New at once; dark
  theme; a real screen reader; the desktop save dialog; on Xvfb a double mouse press on the armed Leave did nothing and
  the first "Sign in and delete" press did not leave the page within 15 s. New to look at after this pass: focus after
  Remove, a code restore and a passkey restore; no cut-off line or red alert during a restore; Restore my devices on a
  fresh browser with no name; Make greyed on a required cloud when signed out; "Recovery code" in the Participants list.

*b4a UX fixes, third pass (implementer, 2026-12-16; review `b4/ux3/review.md`)*
- [x] N1 (17.5): the own row takes the focus when the code-only form ("Use the recovery code") closes with a restore
  running (`focusAfterCodeOnlyForm`; Cancel and Escape keep their own rule). Tests `tests/yccg_b4a_ux3.test.ts`; the
  effect in `MyDevicesBlock` is covered by `tsc` only.
- [x] m1 (17.9): cause: the keyring reaches a browser that learns a group for the first time entry by entry, before the
  devices list, so every earlier device (not only the code) was an addition after the first entry. The earlier fix
  (`pending_added`, `codes_seen`) dealt only with the code. `DeviceGroupGlue.learned` (true after a resume or the first
  `Online`): nothing is queued as added before. Test `a_restoring_browser_does_not_announce_the_members_it_finds` (red
  first; a later device is still told).
- [x] m5 on the maker (17.9): the page drops the notices about a recovery code (`withoutCodeNotices`) and counts the
  codes into the maker's group (`ownGroupWithCodes`, so "All admins are your own computers" can show); the view lists
  `codes` (every code this session has seen, also removed; `admit_recovery` notes it at once). Test
  `the_view_names_the_codes_it_has_seen_also_after_their_removal`.
- [x] N2 (17.3): the desktop's `AccountView` carries `login` (the host's answer already had it), so `sessionNeeded` greys
  Make there too. `tsc` only for the view.
- [x] m7 rest (17.9): `Session::set_recovery_members` (wasm `set_recovery_members`, called from `useMembership` with the
  view's `codes`): a code stays a Participants row but is no person in "Shared, N people" (File tab, pill, subject),
  and its group heading reads "Recovery code". Test `a_recovery_code_is_neither_counted_nor_called_a_device`.
- [x] N3: the restore writes the browser's kind with its name (`DeviceGroupGlue::add_browser`), and writes a missing entry
  of a member that an earlier, cut-off restore added. Test `the_restore_writes_the_kind_of_the_browser_it_adds` (red first).
- [x] N4 (0096 rule after a Remove): after Leave the focus goes to Add device (`focusAfterLeave`); ux-notes 17.10 names no
  control for it.
- [x] N6 (17.5): the opener is not drawn while a restore runs or the joined status stands (`restoreOpenerHidden`, Account
  block and My devices); the hidden joined status leaves after 5 s (`JOINED_STATUS_MS`; 17.5 names no time); the greyed Make
  does not say "Not connected." for the moment after joining (`quietNotConnected`, a screen-reader line only).
- [x] m6: cause: the opener's group is created and the peer added before the first connection; at `Online` the pending add
  ran before the own name, so the group was two devices and the name waited for an entry nobody writes. `went_online`
  writes the own name first. Test `the_opener_stores_its_own_name_when_it_adds_a_device_before_it_was_online` (red first).
  Groups created before this change keep a missing name (debt entry).
- [ ] N5: not changed: the first press fell inside the typed-name confirm's 400 ms guard (15.8), which counts from the
  moment the field matched; the second press works. Debt entry (no feedback while the guard runs).
- Not seen: everything above in a browser or the real app.

*b4a UX fixes, fourth pass (implementer, 2026-12-16; review `b4/ux4/review.md`)*
- [x] M5: cause: `syncedHeader` and the Share tab's `others` treated the recovery code, a participant of the maker's own
  workspace, as a foreign person, so "Synced, 2 devices" fell back to "Shared, 2 people". One rule in `recoveryCode.ts`
  (`foreignParticipants`, `ownDeviceCount`, `syncedDeviceCount`): my devices and my codes (also removed ones) are the
  maker's, the count has no code. Used by `syncedHeader` and `ShareTab`. The pill, subject and "Shared, N people" were
  already without codes (`set_recovery_members`). Tests `tests/yccg_b4a_ux4_notices.test.ts` (no code, a code, a code
  with restored browsers, a removed code in history, a really shared workspace; red first against the old rule).
- [x] M6: cause: `keyring_changed` told a removal it found before `learned`; a browser restoring after a New reads the old
  code's admission and removal as it learns the group (the old code has no list entry any more, so `codes_seen` does not
  name it). Removals now need `learned` too. Test `a_restoring_browser_announces_no_removal_it_finds_while_learning_the_group`
  (red first).
- [x] M7: cause (two parts). (1) `resume` left `devices_seen` empty, so the first member added while the device was closed
  was never told (`!before.is_empty()`); now `resume` seeds it from the saved keyring (and `codes_seen` from the saved
  list). Test `a_device_that_was_closed_while_others_were_added_is_told_after_it_resumes` (red first: only the second of
  two was told). (2) "Back online." and the device notices shared one slot, the later replacing the earlier within
  0.1 s: `noticeQueue.ts` queues the group statuses (device notices, the sync status notices), each shown its full time;
  `showQueuedNotice` in `useHistory`; undo, refusals and alerts still replace. ux-notes has no combined line, so none.
  Regression or older: the empty `devices_seen` after `resume`, the single slot and "Back online." exist on `origin/main`
  (older); new here are `learned` and `pending_added`, which delay "added" until the list entry arrives, and the second
  device in the same catch-up (the queue covers both).
- Known limits that ship (Minor, debt entries): m8 cut-off restore shows "<name> was added" ~1.5 s; m10 "Not connected"
  ~0.2 s after a passkey restore and a pairing join; m11 the Recovery code row has the maker's avatar; offline browsers
  drawn Online for minutes; after a desktop restart browsers drawn as their own person; Leave on the last device alerts
  "You were removed from this workspace." at +4.1 s. m9 (notices replacing each other) is covered by the queue.
- Not seen: everything above in a browser or the real app.

#### b1 tester notes (tester, 2026-12-13)

- Acceptance tests: `curvyo-sync-server/tests/acceptance_yccg_b1_tester.rs` (31 tests, named `b1_cNN_...`;
  criteria 4 (refusal half), 14, 22 to 27, 37 to 39, 43, 110 to 112). No `curvyo-ui-core` file: the spec
  names no UI text for criteria 22 to 25.
- Three product findings, tests kept and marked `#[ignore]` with the finding in the reason (not silent):
  - F1 (criterion 25): a new login `start` answers 200 with an authorization URL while the provider is
    down (cached discovery); security document section 7 step 1 says 503 `unreachable`. The user is sent
    to the dead provider page instead of a clear message.
  - F2 (criterion 27): 50 callbacks without a transaction (outcome `incomplete`) are not counted; the 51st
    is `incomplete`, not throttled. The start limit (30 a minute) makes these the only way to reach 50.
  - F3 (criterion 111): after a restart with the admin name removed from the file, the surviving session
    still answers `admin: true`; the spec says the name loses admin for every session at the next restart.
- Not covered here: criterion 26 idle (7 days) and absolute (30 days) limits (no clock seam); criterion
  27 "other addresses unaffected" (the fixture cannot bind a source address); criteria 23 and 37 "users see
  only their own account" (no read route known to the tester); criterion 21 and 35 disable, enable and
  delete (no route named in the guide); criterion 36, 40 (desktop app, later slice); criterion 25 "a
  message naming the provider" (the API reply carries the outcome only).
- Harness note for the guide: the operator command takes `--data <dir>` after the subcommand
  (`curvyo-sync-server admin identities --data <dir>`); the leading form is refused. Say so in the guide.
- Criterion 107 (cargo deny): exactly one new advisory exception, RUSTSEC-2023-0071 with its reason and
  re-check condition, beside the existing chrono line; `cargo deny check` exit 0 with pre-existing warnings.
- Gate (tester, 2026-12-13): fmt clean; clippy `--workspace --all-targets -D warnings` exit 0; nextest
  workspace 23492 passed, 312 skipped (the three findings among the skipped); `cargo deny check` exit 0;
  frontend build, tsc, npm test (2581 passed, 0 failed, 210 skipped) and oxlint exit 0; `check_docs.py`
  0 findings; `cargo doc` with `-D warnings` per crate for `curvyo-account-core`, `curvyo-sync-server`,
  `curvyo-ui-core` clean (the workspace `cargo doc` was not run, see the report).
- Not checked here: Keycloak, Authentik, the OpenID Foundation suite, real proxies, a real browser.

#### b1 review fixes (implementer, 2026-12-14)

Answers to the architect's review (R1 to R4, S1 to S8) and the tester's findings F1 to F3. Test first where it
is behaviour; the three tests of the tester are no longer `#[ignore]`d and none of their assertions changed.
- **R1** `oidc_registry.rs`: the discovery and its `settle` run in a spawned task that `ready` awaits, so a
  dropped request cannot leave the slot `Working`. Test `a_dropped_ready_does_not_leave_the_provider_stuck`
  (`oidc_registry_tests.rs`, a loopback provider that answers slowly).
- **R2** `base64` moved to `[dev-dependencies]`, `sha2` removed; the edge list above is corrected.
- **R3** code: `me()` drops ended sessions before the hourly write. Text: the security document's
  `sessions.json` and `audit.log` rows now say what is built (read and append; three things in memory that stand
  when an append fails: a refused-list entry, a failed callback's count, a throttle's block).
- **R4** split: `server.rs` `start_on` 104 to 85 lines (`open_files`, `bind`, `log_scanned`); **it stays over
  60**: it was 85 before b1 and is one linear start sequence whose four handles (stop, serve, hub, accounts)
  are shared by its failure paths, so a further split would only pass them around (for the PR). `admin_command.rs`
  `show` 75 to 12 (`answer_text`, `error_text`), `config_accounts.rs` `provider` 69 to 49 (`display_name`,
  `email_domain`), `accounts_signin.rs` `verified` 68 to 49 (`choose`).
- **S1** a sign-in start remembers the session cookie of the browser in the transaction (`Transaction::replaces`)
  and the stored sign-in removes that session. It is taken at the start because the session cookie is
  `SameSite=Strict` and a browser does not send it on the provider's redirect back.
- **S2** `JwksRefresh::fetched` removed. **S3** `printable` in `oidc.rs` (control characters to `?`, 200
  characters) for the issuer named by a foreign discovery document. **S4** `ids.rs` doc. **S7** security
  document, row "OpenID provider". **S8** `frontend/src/lib/account.ts` `navigable`: https, or http to
  `localhost`, `127.0.0.1`, `[::1]` (test in `tests/account.test.ts`).
- **S5** not done (it touches `api.rs` `ask`, the admin socket and the hub's senders): entry in
  `docs/technical-debt.md`. **S6** done: the accounts task drops the sessions of an account whose provider is
  not an `[[oidc]]` entry at load; the guide says so.
- **F1 (criterion 25)** cause: the discovery was cached for ever once read, so a start never learned that the
  provider had gone. Fix: `Look::Recheck` for a start (discovery read again, one at a time, shared); a
  callback keeps `Look::Cached`. The new read keeps the last unknown-`kid` fetch time, so the 5-minute rule
  holds; `acceptance_yccg_b1_tokens.rs` counts those fetches as the key set's less the discoveries'.
  Cost: two requests to the provider per sign-in start.
- **F2 (criterion 27)** k68q decision 9 counts "no or a used or expired transaction", and the code did; the
  fault was off by one: the 50th failure only filled the window and the 51st was let through before it
  blocked. Now the 50th blocks (`Throttle::failed`); the unit test and `acceptance_yccg_b1_signin.rs`
  `fifty_failures_then_a_two_second_block` follow, and the k68q decision 9 text says so.
- **F3 (criterion 111)** cause: `Session::admin` compared the sign-in second with the process start second,
  and a restart within the same second of the sign-in passed (`>=`). Fix: the accounts task ends every
  admin right when it loads the sessions (`Sessions::end_admin_rights`); the stored time is no longer relied
  on across a restart.
- Guide: every operator example of the b1 sections carries `--data /srv/curvyo` after the words of the command.
- Gate (implementer, 2026-12-14): see the PR; k68q note of 2026-12-14 on the OpenID Foundation plan.

#### b1 UX review fixes (implementer, 2026-12-14)

Answers to the UX engineer's browser review (M1 to M3, S1 to S5, text decisions).
- **M3 is no server fault.** The review's harness ran `admin settings set login optional` with Node's
  `execFileSync` from the same Node process that serves the test provider, so the provider could not answer
  until the 10 s call timeout had ended the command (its log shows the two requests only afterwards).
  Reproduced that way (10.0 s, "cannot be reached yet") and refuted with the provider in another process (4 ms,
  no unreachable list). The accounts task's `block_on(discover_pending())` is sound: the discovery runs on the
  runtime's workers, not on the task's thread. Test (regression guard, passes):
  `acceptance_yccg_b1_turn_on.rs`, a server process started with login off, the command answers within 2 s and
  names no provider. The operator who runs the command from a script that also hosts the provider is the only
  way to see the 10 s.
- **M1** the wish to focus a provider button stays until the button is on the page (`focusStep`, `lib/account.ts`);
  the sign-out sets it, `check()` brings the providers, the block meets it. **M2** the heading's wish is used up
  when it is met (state of the hook, not of the block, which unmounts with the tab). **S1** Cancel sets the same
  wish for the pressed provider (`data-account-provider`), so the Share tab need not be mounted yet.
- **S2** one `AccountStatus` live region, rendered by `PropertiesPanel` and so never unmounted; the visible
  "ended" and "still signed in" lines lost their `role="status"` and are announced through it. **S3**
  `statusAfterMe` drops an announcement when the person turns out signed in or out otherwise, and the region
  empties itself after `STATUS_MS`. **S4** `noAnswer`: 0, 502, 504 and a 503 without the cloud's `outcome` body
  read as "Not connected" for a start and for Sign out.
- **S5** the throttle line has no criterion number (two places in `accounts_signin.rs`, test asserts the full
  line). Texts: `create_on_first_login off` says "get a new account"; the `full` footnote ends at "nobody new
  can sign in."; ux-notes 14.1 and 14.7 carry the accepted proposals.
- Only a browser shows: the focus after Sign out, after a return and after Cancel, the live region's single
  announcement, and the tab switches (component code, not covered by `node --test`).

### Slice c: cloud documents in the browser (needs Frage bk1e answered A, done; a pairing or b4)

**c1 Workspaces in the cloud list** (rewritten 2026-12-17 after the architect's c1 pass and the
answers A1 to A7 of `ux-notes.md` 18.10; `thumb` is c2's, the summary lives in the devices list's
own `summaries` map and not in `workspaces.<id>`; open point 4, "does a browser found a group", is
closed: criterion 44's browser is in a group already and starts only a workspace room)
- C1.1 `curvyo-document-core` list registers: `DocumentSummary { modified: UnixMillis, bytes:
  ByteCount, pages }` as three keys of a document node's meta, `WorkspaceList::set_document_summary`,
  `ListEntry.summary`; `WORKSPACE_LIST_FORMAT_VERSION` stays 1. Tests first: golden
  `list_v1_summaries.loro` read by the unchanged entries rule, a concurrent rename keeps the
  registers, two devices' concurrent writes to two documents keep both. Criteria 45b, 51, 56b.
- C1.2 `curvyo-document-core` devices list `summaries` map: `WorkspaceSummary { modified, bytes,
  documents }` (each optional, A1), `DevicesList::set_summary`, `summary`, `summaries`,
  `WorkspaceSummary::of(&WorkspaceList)` (documents always; bytes only when every visible document
  has its register; modified the newest), `write_missing_summary` (A1's first write);
  `DEVICES_LIST_FORMAT_VERSION` stays 1. Tests first: golden `devices_list_v1_summaries.loro` read by
  the old reader, a concurrent switch-off is never undone by a summary write, two workspaces' summaries
  written at once keep both. Criteria 45a, 45c, 56a.
- C1.3 `curvyo-document-core` summary export rule (A2) as a pure function with time passed in:
  `SummaryExport`, leading edge, window `SUMMARY_EXPORT_WINDOW_MS` = 15 s (Proposal); any other
  devices-list change sends what is held at once. Unit tests. Criteria 44c, 56a.
- C1.4 `curvyo-sync-core` client (no relay change, no frame, protocol stays 4): A3's `FullCause`
  (room's quota when the last `Usage` has `used + len > quota`, else the cloud's); A4's verdict of a
  new share's first snapshot (a `Ping` after it, its `Pong` = stored, a `Nack{0}` before it =
  refused); `retry_share` (reconnect now, the same genesis while unstored, the snapshot asked again).
  Simulator tests. Criteria 44b, 44d, 58.
- C1.5 `curvyo-ui-core::cloud_list_text`: every name of `ux-notes.md` 18.9, the keys step line as one
  constant (Frage dfq7 default A), A3's cloud-full alert. Unit tests. Criteria 44, 45, 58, 60.
- C1.6 `curvyo-editor-wasm` glue: registers written in the save's list commit, the devices-list
  summary committed with it and exported by C1.3; A1's first write once per run; New workspace as
  one session per attempt (`prepareShare` takes the caller's id, A4 order, Cancel sends `DeleteRoom`,
  a held record the devices list lacks is finished at the next start); greyed causes incl. A5 (frozen
  group, `Grace` without a session); the keys step's "other key holder" from the group keyring and
  this browser's passkey mark (A7). Criteria 44, 45, 51, 56, 57, 58.
- C1.7 (C-UI) `frontend`: `CloudSection`, `NewWorkspaceForm` (with the keys step), `SaveToCloudForm`,
  Download a copy, sections keyed by the workspace's own server, rows from the replicas and not from
  a store scan (`ux-notes.md` 18). Criteria 44, 45, 51, 58, 60, 61, 62, 63 (list), 66.
- C1.8 `curvyo-app` desktop: the workspace save path writes the same registers and summary; the
  desktop rows next to the local workspaces. Criteria 45, 61, 66.
- C1.9 Docs and acceptance: security document duties of the architect's c1 pass (section 5), the debt
  entry of A4 (keyring-only room), `docs/design-system.md` row, the marker search of 15 and 55 over
  browser-made names. Criteria 55 (c1 part), 123.

**Build notes of c1 (C1.6 to C1.9, 2026-12-17, implementer).** Built: the glue
(`curvyo-editor-wasm`: `session/workspace_summary.rs` registers in the save's list commit and the new
workspace's verdict, retry and cancel; `device_group_summary.rs` the summary writes by the 15 s rule,
A1's first write, the greyed causes with A5 and A7; `cloud_list_glue.rs` the page's strings,
`wasm_cloud_list.rs` the pass-throughs; the devices view carries each workspace's `summary`,
`rowStates` and `stateWord`; the first documents of a shared workspace get their registers at Share),
A3's two full texts in the Share view, the frontend (`lib/cloudList.ts` and `lib/newWorkspaceFlow.ts` as
pure rules with `tests/cloud_list_c1.test.ts`; hooks `useCloudList`, `useNewWorkspace`,
`useSaveToCloud`; components `CloudSection`, `NewWorkspaceForm`, `SaveToCloudForm`; Download a copy),
the save path (`useProject` `onSaved` to App) and A1's first write in `useSyncedWorkspaces`, and the
docs. Differences from the plan, each in `docs/technical-debt.md` "c1": no `curvyo-app` host command was
needed (the desktop rows are the group's replica); the desktop shows its group's cloud only (no second
section for a workspace joined on another cloud) and the 7.2 lines of the open workspace only; "View
only" is not marked in Save to cloud's pick; the browser finishing a held record the devices list lacks
at its next start is not built; "Not on this computer" has no arrival action (A6). The marker search of
15 and 55 over browser-made names (C1.9) is not run by this dispatch (it needs the tester).
Tested only as helper or by tsc: the three hooks and the components (no hook renderer exists, no
browser was run); the glue is tested through `cloud_list_glue`, `Session` and `DeviceGroupGlue` with
the page's exact strings and the in-memory relay.

**c1 review fixes (implementer, 2026-12-17; architect review R1 to R9, S1 to S10).**
- R1 to R3, S3: `NewWorkspaceAttempt.run` keeps its promise and checks "over" after every await;
  `cancel` waits for it, deletes a room the session was admitted to and caught up with
  (`workspace_room_admitted`) through `deleteRoomOf` (dials again, sends `DeleteRoom`, waits up to
  `DELETE_TIMEOUT_MS` for `Deleted`), then `discard`: host commands `forget_workspace` (every
  `w|<id>` and `<id>|...` record, `lib/workspaceRecords.ts`) and `remove_document_keys`. A deletion
  not confirmed keeps the key, the marker and `p|<id>`, says so in one line (`not_deleted_yet`,
  **Proposal**) and is finished at the next start. A throwing `start` is "refused" and the next
  Create starts again. Effects moved to `hooks/newWorkspaceEffects.ts` (S10).
- R4: `lib/heldSweep.ts` (rules in `heldSweepRules.ts`), from the group's slow timer in the browser:
  pending deletions, then held workspaces the devices list does not name whose keyring makes this
  browser admin get `reconcile_workspace` and `switch_workspace(id, name, true)`; not while frozen.
- R5: the session marks the summary due on its own list export (`take_workspace_summary`), the
  page writes it from the one-second timer for the open workspace and every runner.
- R6: Save to cloud stores the marked file first (`workspace_mark_document`), then the list edit
  and the adoption; a refused adoption deletes the node again and takes the file out; the registers
  take the file's own page count; the adopt error is shown with its sentence. "View only" cannot
  be marked: the keyring has no viewer role (0097, Frage 147). The pick greys a workspace whose share
  ended ("On this device only", **Proposal**) besides "Not on this computer" and "Receiving".
- R7: `add_document` (a scanned file) writes no registers, `add_new_document` (New workspace) does.
- R8: the desktop reads each held workspace's server from its marker (`cloud_list_marker_server`);
  rows go to their own cloud's section. Missing data: the devices list carries no server, so a
  row "Not on this computer" stays in the group's section (debt).
- R9: the security document and the debt entries rewritten to the code.
- S1 module doc and debt; S2 the key update is kept until written; S4 the index write is part of
  the stored outcome; S5 the frozen check again before `reconcile`; S6 first summaries only from
  `workspace_first_summary`; S7 `ByteCount` in the session's register calls; S9 the newer-Curvyo
  reason is `cloud_list_text::NEEDS_NEWER_REASON`. Not done: S8 (`read_summary` keeps its closure:
  one caller, a behaviour-free change for a refactorer).
- Tests: `frontend/tests/cloud_list_c1.test.ts` (+10), `session/new_workspace_flow_tests.rs` (4),
  `device_group_summary_tests.rs` (+2), `cloud_list_glue_tests.rs` (+1), `workspace_share_builder`
  (+1), `cloud_list_text` (+1), `curvyo-sync-server/tests/cloud_list_markers.rs` (1, criterion 55 c1
  part: marker names and summary values absent from the data directory, the log and both sockets).

**c1 UX pass 1 fixes (implementer, 2026-12-17; review `ux1/review.md`, findings 1 to 17).**
- 1 (Major): `useCloudList` lists no section and `useNewWorkspace.reasonOf` greys nothing until
  `wasmLoaded()`; `tests/cloudListBeforeWasm.test.ts` renders both with the module not loaded (it
  failed with the review's `__wbindgen_free` error before). Not covered: the components themselves
  (they mount only once a section is listed) and the real first frame (a browser run).
- 2, 3 (Major, Minor): the unsaved-changes question is asked once, before the making, in the sentence
  of opening another workspace (`unsavedCheckBefore`, kind `open-workspace`); `openStored(..., "answered")`
  opens the made workspace and the saved document without asking again; a cancelled check focuses Create.
- 7 (Major), 9: `workspace.openById` opens by the store's own record (`recent_workspaces`), the held set
  and "On this device only" scan read the same records (`useStoredWorkspaces`); the Recent workspaces
  toggle and the empty section are desktop only; a press on the open row focuses its tree.
- 12 (Major): cause found: the link is asked for by an effect keyed on the workspace's name; a workspace
  opened while the editor's session is `null` (a document being attached) found no session and gave up,
  and the same name (Save to cloud into the open workspace) never ran the effect. `workspace.opens`
  counts each opening, `resume` waits for the session (`lib/workspaceResume.ts`, bounded 3 s).
- 15 (Major): causes found: (a) `sync-core` sent a picture and the update that shows it in one burst, so
  a refused (full) picture was held while its update was stored: a member built a document without
  its picture; a sent picture now holds back what is queued after it until its answer
  (`sim_quota::an_update_never_goes_out_before_the_refused_asset_it_shows`, failed before); (b) a
  workspace held by the background runner (Save to cloud with none open) never showed its refusal:
  the facts of a workspace now carry `Full` / `CannotStore` (row state "Server full, 3 changes
  waiting") and the storage lines, which the cloud section lists for every room. No byte stored or
  sent changed (only the order of two pushes), so the security document stays as it is.
- 4, 5, 6, 8, 10, 11, 13, 14, 16, 17: Escape and Cancel focus New workspace; Inline form box
  (`FORM_BOX`) for both forms; Download a copy gives way (ellipsis); the tree's New document writes the
  registers (`workspace_record_document`); the browser title is "Box job / Poster" (`titleNameOf`);
  Save to cloud and Create by keyboard focus the open tree row; an offline retry of Create runs and says
  "did not answer" again, a not-made form focuses Create; the header says "Offline, 1 change waiting";
  the keys step stacks its buttons, keeps the focus on Make a recovery code and is the group's
  description; the list has Home, End, PageUp, PageDown, type-ahead and one roving Tab stop
  (`lib/listKeys.ts`).
- Tests added: `cloudListBeforeWasm` (2), `workspaceResume` (3), `listKeys` (4), `cloudListUx1` (5),
  `projectText` (+1) in `frontend/tests`; `sim_quota` (+1); `curvyo-editor-wasm` (+3: facts of a
  refused write, row state and storage line, header line offline). Not tested (browser only): the focus
  moves, the form box, the Download button's width, the real race of finding 12 (its helper is tested).

**c1 UX pass 2 fixes (implementer, 2026-12-17; review `ux2/review.md`: N1 to N8, pass 1 finding 11, L5).**
- N2 (Major), cause found: Save to cloud stored the file marked "synced up to its whole state" before
  the room answered. The pushes (picture, update) wait in the memory of the session that adopted the
  document (the background runner when no workspace is open); opening the workspace replaces it by
  the editor's session, the refused pushes are gone, the file says synced, so the new link has nothing
  to send, nothing to refuse, and says "Synced" (the "Syncing 0 of 1 documents" is the row of the
  workspace waiting for the list's document records). Fix: `Session::workspace_push_answer`
  (`stored` / `refused` / `waiting`) and `workspace_unsynced_file`; Save to cloud waits up to 6 s for
  the answer (`lib/pushWait.ts`) and, unless the room stored it, rewrites the file marked "not sent"
  (`replace_workspace_document`), so the session that opens it sends the whole document and its pictures
  again and shows "Server full, n changes waiting" / the 100 percent alert / the row state, also after
  a reload (criterion 58: the save that does not fit stays here, marked unsynced). Test
  `sync_storage_tests::a_document_the_full_room_refused_is_sent_again_by_the_session_that_opens_it`,
  `pushWait` (4). A stored answer keeps the file marked synced (no second copy of a picture in a room
  that has no room for it). Left open: a push still queued when the app closes is not sent again
  (the 0096 Proposal); a slow room that stores after the 6 s gets the document twice (harmless, offline).
  **Superseded** by c1 fix round 3 (below): the 6 s wait, `workspace_push_answer` and
  `workspace_unsynced_file` are gone; both "left open" points are closed (the holder's sweep sends a
  change cut off by a reload; nothing is resent once the room acknowledged it).
- 11: the focus moved to the first row because the selector took the first of "selected or Tab stop" and
  ran before the tree drew the new row; `lib/focusRow.ts` waits (bounded) for the selected row.
- N1: the header line of a browser workspace is the link's own words or nothing: the link view of the
  workspace opened before and "Shared, 3 people" before my devices are known are not shown
  (`lib/workspaceHeaderWords.ts`, the view is the opened workspace's when the names are equal, names are
  unique within a cloud).
- N3 `lib/scrollNearest.ts`; N4 `lib/cancelStep.ts` (Cancel shows "Making workspace..." and is busy at
  once, a second press is ignored; the deletion's wait itself is unchanged, 15 s); N5, N6: the keys
  step is scrolled into view, Not now and Escape put the focus where Done does; N7 `DOWNLOAD_LABEL`;
  N8 a mouse press on a workspace row ends on the canvas, a key press on the tree.
- L5: see `docs/technical-debt.md` ("A workspace opened after a messy New workspace ...").
- Not tested (browser only): the scroll moves, the focus moves, the busy look, the real Escape order.

**c1 fix round 3: stored means acknowledged (implementer, 2026-12-17; architect `c1/architect-stored.md`,
`adrs.md` note 2026-12-17; UX pass 3 N2, N10, N12, N13 and the Minors N1, N4b, N5, N8, N9, N11).**
- Step 1 `curvyo-document-core/src/document_versions.rs`: `Document::at_version`, `version_join`,
  `held_after` (tests: join of two peers, an update inside / past a gap, an echo, the picture set of an
  older version).
- Step 2 `curvyo-sync-core` client: every outbox item keeps its envelopes' nonces and the cursor at its
  first send; `cursor()` never passes a sent push without an answer; a catch-up record with one of its
  nonces runs the `Ack` path (`sim_stored_ack.rs`, 5 tests: stored then cut, cut before the relay, an
  epoch change between two sends, the cursor, a `Nack{full}` push not answered by a foreign record).
- Step 3 `session/sync_pushes.rs` (pushes by document, an acknowledged run in push order),
  `workspace_marks.rs` (stored marks, the cursor hold), `sync_stored.rs` (`workspace_stored_documents`,
  `workspace_mark_stored`, `workspace_stored_written`), `workspace_sends.rs` (`workspace_send_unsent`;
  adopted and marked files say nothing is acknowledged); the writer reports `unsent`.
- Step 4: applied records of the open stream advance its acknowledged version (`held_after`), asset
  records are the room's; a bound document's held pictures, its first export waits for the catch-up; the
  writer advances a file with own changes by the room's records.
- Step 5 `workspace_sweep.rs` (`workspace_sweep_due`, `workspace_swept`), `detach_workspace_link`;
  `lib/unsentSweep.ts` on the holder's chain; `claimOpenRoom` hands the runner's link to the editor;
  `releaseToBackground` moves a synced workspace's link to a runner at Close workspace and at another
  workspace (a workspace not in the device group's list still ends its link, criterion 21 of 0095).
- Step 6 `workspace_state.rs`: `workspace_waiting` (documents, the list as one, **Proposal**),
  `workspace_settled`, `device_facts` Syncing whenever online and not settled; view `settled`,
  `syncingLine`; `cloudHeaderWords` / `syncedDeviceCount` read settled; a room of my devices never says
  "Shared, n people" (N1).
- Step 7 `lib/busyGate.ts` `acquire`; `openStored`, opening another workspace and Close workspace run
  under the held gate (`tests/switchGate.test.ts`).
- Minors: N4b "Deleting..." while the cancel waits; N5 the keys step follows the panel's growth; N8
  `lib/openFocus.ts`; N9 a receiving row does nothing; N11 Download's width and single read.
- Changed tests of earlier slices: c1 N2 (`sync_storage_tests`, the refused document stays
  unacknowledged in the opening session), 0096 criterion 14 (`device_sync_tests`, send then mark), the two
  send-local refusals (`workspace_sync_tests`), 0096 criterion 22 (In sync after the sweep), b4a ux4 M5
  and the N1 header words (settled, matched members).
- Tested only as helpers (no browser in this round): the runner/editor hand-over and
  `releaseToBackground` (the session side: `detach_workspace_link`, the moved link's tests), the switch
  gate wiring in `useWorkspace`, the N5 scroll, the N8 focus, the N11 width.

**c1 fix round 4 (implementer, 2026-12-18; architect review of round 3 R1 to R4, S1 to S7; UX pass 4 N12,
N14, N15, N16, N18).**
- R1 `workspace_sweep.rs` `link_moved`: a link that leaves its session clears the sweep's handed set
  and sweeps the document left again. R2 `workspace_channel.rs` `return_handed`: detaching the link
  puts the records handed to the old holder's writer back at the front of the queue.
- N15 `workspace_channel.rs` `list_settle`: a received list record settles the list when no own push
  of it waits (receivers stayed "Syncing n of n documents").
- Glue tests `session/sync_handover_tests.rs` (6, through the in-memory relay; 4 fail before the fix):
  a sweep cut short by a hand-over, a document edited offline and left, records handed to the old
  writer, three devices settle after a list change, and N16's two Save to cloud paths (open and not
  open), which store once in the session.
- N16's cause is the page: two resumes of the opened workspace overlapped, both found the session
  unlinked, one took the runner's link with the refused pushes and the other started a fresh link from
  the marker, so two holders sent the picture. `lib/workspaceResume.ts` `serial` runs one resume at a
  time and `linkAction` replaces a link of another workspace (`tests/workspaceResumeHolders.test.ts`,
  which simulates the overlap). 1d's 58 s: the push goes out with the first `Usage` that shows room;
  the relay sends one at most every 60 s (debt entry).
- R3 `lib/cloudList.ts` `lockedRowReason`: a tab without the `curvyo-device` lock greys the rows of
  group workspaces with the other-tab reason.
- R4 the security document's 5.2 row and 12.4 sentences; S2 `Nack` drops the item's nonces; S3 Close
  workspace empties the project under the held gate; S5 the N2 test counts the room's records; S6
  `workspace_snapshot_route.rs` (`workspace_channel.rs` 452 lines). S4 and S7 are debt entries.
- N12, N14, N18: `lib/workspaceSwitch.ts`, one pure state machine for the row press, New workspace,
  Save to cloud, the question and the saves (`tests/workspaceSwitch.test.ts`: the failing runs of
  passes 3 and 4 as event sequences and a randomized walk of 400 seeds); `hooks/useWorkspaceSwitch.ts`
  feeds it and runs its effects; `useWorkspace` opens a stored workspace only through it; the browser's
  list selects the workspace the header names. `useProject` reports saves (`watchSaves`) and says
  whether a question could be shown. Save to cloud uses the editor's session only when its link is the
  picked workspace's.
- Tested only through the machine and helpers (no browser in this round): the hook's effect runner
  (`useWorkspaceSwitch`), `openPlace` in `useWorkspace`, the resume wiring in `useWorkspaceSync`, the
  greyed rows in `CloudSection`.

**c1 fix round 5 (implementer, 2026-12-18; UX pass 5 N19 to N23, R3, the offline header, the
TypeScript sentences).**
- N20, cause found in W1's stored records (a copy of pass 5's profile, read without the app): D1's
  marker named K9's room, H4's H3's and D2's K10's, and their index was empty. The browser host aims a
  command without `workspace` at the workspace open when it runs; `openPlace` moved that target
  (`open_recent_workspace`) before the editor let the old link go, and the open session's marker,
  index, tree steps and written files queued on its write chain ran after the move, into the new
  workspace. Fix: `lib/openTarget.ts`, a ticket per queued write that holds only while the workspace
  it was queued for is open and not being let go (`useWorkspaceSync`, `useSharedTree`,
  `useWorkspaceWriter`; `leave()` in `openPlace`, `openBy`, `closeHeld`); the store refuses a marker
  naming another room; a foreign marker found at a start (`useSyncedWorkspaces.start`) or an open
  (`useWorkspaceSync.resume`) is dropped with the index and the workspace arrives again from its own
  room (`dropForeignMarker`, `arriveForOpen`). Tests `tests/c1_fix5.test.ts` (the replay of a save in
  flight and a press, the marker rule).
- N22, cause: an open workspace document sends every edit at once; the answer Discard dropped the
  edits from this device's file while the room kept them, and this device never gets its own records
  back, so its file stayed behind for good under "Synced" (two discarded drawings: the two rectangles
  in two "Initial Layer" layers the others show). Not the take-over, not N20. Fix
  `session/workspace_sync.rs` `sent_unsaved` and `workspace_channel.rs` `keep_sent`: edits the room
  took go to the file like a received record when the document is left unsaved **(Proposal**, debt
  entry). The "null pointer passed to rust" on reload: see the report (not reproduced).
- N21 `session/sync_records.rs`: received records of a workspace document are no unsaved change (they
  wait in the channel for the file). N23 `Session::workspace_record_saved`: a save registers the size
  it packed, without the device's previews. Rust tests `session/workspace_left_tests.rs` (4).
- N19 `lib/workspaceSwitch.ts` `documentToOpen`: a row press opens the most recently changed document
  (ux-notes 18.3, Proposal); Save of a project no file holds while a cloud workspace is open stores it
  there (`useProject.routeSave`, `useSaveToCloud.saveUntitledInto`).
- R3 cause: a tab without the device lock never loaded the group (`useDevices` starts it only in the
  device tab), so it had no rows and "in no group" won. Fix: the tab draws the saved group read only
  (`restoreSteps.tabGroupView`, `cloudList.inDeviceGroup`), rows and New workspace greyed with the
  other-tab reason; My devices draws the group, so no "Only this device", Restore or Join.
- Offline header `lib/workspaceHeaderWords.ts`: the group's "Offline" wins over "Syncing" and "Synced".
  Texts: `cloud_list_text` `NotSaved::Switching`, `NotSaved::Unavailable`, `UNTITLED`.

**c1 fix round 6 (implementer, 2026-12-18; UX pass 6 N26, N24, N22 Major, N27 to N29 Minor).**
- N26, cause found in the evidence (`target/c1-try-ux6-n26`): the group room's log, opened with
  desktop A's key, holds 187 records with no gap in any sender's own counters, yet a replay leaves
  every record from seq 97 on pending; W1's `devices.loro` holds one change of its peer `1748…` that
  the room never got (counter 12, a summary of P1 written 02:57:57, W1 reloaded 02:58), W2's one of
  its peer `5976…` (counter 17, a summary of P1 written 02:55:42, W2's tab hung and was closed). Both
  were summaries held by the 15 s window, written into the group's files and counted as exported by
  `DeviceGroupGlue::resume` (`exported = list.version()`; `group.json`'s `synced_version` was never
  read). Every later list change of these devices builds on the lost one and waits on every other
  device and on a fresh replay (W6), for good; nothing in the outbox, cursor, nonce match or relay.
  Fix: the resumed group starts from "nothing acknowledged" and the page hands back the stored
  `synced_version` (`set_acknowledged`); My devices' own line counts an unacknowledged list change
  ("Offline, 1 change waiting", "Syncing 0 of 1 documents"; a held summary excepted, Proposal).
  Tests `device_group_resume_tests.rs` (3). N29 is the same: the recovery code's list entry was
  written by W2 after its list was blocked, so A and W6 drew the code's keyring member as "A device,
  Not seen yet" and counted it.
- N24, cause: `pack_for_save` released every record routed to the open document
  (`packed_through` = the highest routed sequence), also one a frame had not applied yet; the saved
  file lacked it, the marker's cursor passed it, and a reload of that device never brought it back
  (seen after W2's reloads); the state was "Synced" because nothing waited. Fix: the save applies
  routed records first. Test `workspace_received_tests.rs`. Not found: what brought the edits back
  minutes later (a later record that builds on the lost one and a resync is the likely way).
- N28, cause: a record applied while a save's bytes were written left the saved version behind the
  document. Fix: with no own change since the pack the save covers it (`sync_records.rs`).
- N22, cause: after Discard the holder's mark pass read the file before the writer wrote the sent
  edits into it; `workspace_mark_stored` answered "nothing to write" and the page reported the mark
  written, so the hold went and the marker's cursor passed the device's own record; a reload then
  lost the queued edits and never fetched them again. Fix: a mark waits until its file holds what it
  covers; sent edits go to the writer as kind `sent` and never move the file's acknowledged version;
  `workspace_send_unsent` does not resend what a waiting mark covers. Tests `workspace_left_tests.rs`
  (+2).
- N27 (`MyDevicesBlock.tsx`, `ShareInviteJoin.tsx`, `restoreSteps.quietSavedView`): the tab without
  the device lock greys Join..., Leave, Remove, Back up with passkey and Make a recovery code with the
  other-tab sentence and draws no presence, state or "Offline". Test `tests/c1_fix6.test.ts`.
- Kit run (`target/c1-try-fix7`, desktop navi + browsers W1, W2 paired from it, 13 min 30 s of the
  planned 30: the run's shell was stopped; `fix7-run.mjs`): 169 steps (123 edits with or without
  Ctrl+S, 18 reloads, 17 Discard + reload within 1.5 s, 11 New workspace, 9 of them opened), desktop
  row presses every 40 s. Group room: 338 records, a replay places every one (0 pending). Workspace
  list: the same 13 rows with the same counts and sizes on all three; My devices "In sync" on all
  three. Documents (browsers read in full): 11 of 13 equal on W1 and W2; **P3** W1 26 objects, W2 and
  navi 33, both "Synced, 3 devices"; **F1x68** opens empty on W2 (no header, 0 rows), 6 objects on W1
  and navi. Both open (debt). Desktop counts of P1, P2, F2x45 by the kit's quick read are not
  trustworthy (it read before the document loaded).
- Marks that wait for their file are not read again every tick: they wait for the writer's next
  write of that file (`workspace_marks.rs` `waits_for_file`).

**c1 fix round 7 (implementer, 2026-12-18; the two documents that differed after round 6's kit run).**
- Method: copies of `target/c1-try-fix7` in `target/c1-fix8/ev`; the rooms' logs opened with the desktop's
  epoch keys and replayed from their snapshot (`target/c1-fix8/scan`, from the N26 decoder); the
  browsers' stored files read from copied profiles; their write order and earlier values read from the
  IndexedDB write-ahead log (`target/c1-fix8/kit/ldblog.py`).
- **P3** (class a): the room's replay gives 33 objects, equal to W2's and navi's files. W1's file lacks
  seq 40 (W1's own edit `3445@9`, the step 46 Discard + reload at 05:16:06) and seq 45, 47, 48, 50, 52,
  53 (W2's edits): every one of them builds on seq 40 (Loro deps), so W1 could not import them. W1's
  marker cursor was 44 at 05:20 already (the write that passed seq 40 lies in the compacted part of the
  log). The writer kept 45 to 53 waiting until W1 opened P3 at 05:21:44 (step 76); then the marker
  says cursor 0 (the open document refused seq 45 and resynced), the file written at 05:21:51 still
  lacks them, and the marker says 54 at once: the save counted the routed records it had not applied
  as written (`pack_for_save`, `packed_through` = the highest routed sequence, on `main` since 0095).
  W1's next edit, seq 55 (`17501`), was made on that document, all three read "Synced". Not found: why
  the resync did not bring seq 40 back (in the glue tests it does).
- **F1x68** (class d): W2 joined it at 05:20:26 (its file is the joined snapshot, 0 objects); the
  page reloaded at 05:20:2x (step 60) between the marker's writes: `share.json` and `keyring.log`
  stored, `list.loro` not (three IndexedDB transactions, on `main` since 0096). Every later start found
  a marker, `resume_workspace` refused its empty list, so no session ran: no header, nothing written
  after 05:22, "In sync" in My devices.
- Fix: a routed record the open document does not hold is kept (`WorkspaceChannel::unapplied`), tried
  again when other records arrive (`retry_unapplied`), never counted by a save (`applied_through`), and
  the workspace is not settled while one waits; an own sent edit that does not import counts the same;
  a record the background writer cannot import fetches the room again (`background_write_failed`,
  the resync once per head); `Document::holds_update` (document-core; replaced in round 8 by `Document::holds_version`, which has callers). The browser writes a marker's
  three files in one transaction; a marker without its list is dropped and the workspace arrives again
  (`markerIncomplete`, at a start and at an open). Tests `session/workspace_refetch_tests.rs` (2, three
  devices; the first fails before), `document_versions` (1), `tests/c1_fix7.test.ts` (1).
- Fresh kit run (`target/c1-try-fix8`, 06:40 to 06:55, desktop navi + browsers W1, W2 paired from it,
  P1 to P3 made on W1; `fix7-run.mjs` 15 min on each browser: W1 131 steps, W2 128 (168 edits with or
  without Ctrl+S, 22 reloads, 21 Discard + reload within 1.5 s, 22 New workspace), desktop row presses
  every 40 s): all 25 documents have the same object count in the room's replay (snapshot + log),
  navi's file, W1's and W2's stored file and W1's and W2's opened document (read 6 s after it loaded),
  every one "Synced, 3 devices" except W1's F1x99, which shows no header: its marker was removed at
  06:54 (`dropForeignMarker`, after the Discard + reload of step 123 and a press that did not open it)
  and never written again, so W1 holds F1x99's content but no longer syncs it. Open (debt). The
  desktop's documents were compared by their files (opening them through the inspector did not open the
  document).
- Self-check at open: not possible with what the client stores. The file holds its own version and
  acknowledged version, the marker only the cursor and the list (no per-document version of the
  room), so a file that lacks a record before the cursor is found only when a later record builds on
  it. A check needs the room's version of each document: a summary register `version` in the list
  (a list feature) or the per-stream heads of c2 (`Hello.streams`, `Fetch`). Debt entry.

**c1 fix round 8 (implementer, 2026-12-18; architect review 3 R1 to R6, UX pass 7 N22, N24, N30 to N36).**
- `workspace_sync.rs` split first (S3, behaviour-preserving): the left-unsaved path is
  `session/workspace_left.rs`.
- R1: the open document's acknowledgements keep their version (`workspace_marks.rs`); a save releases
  only those the packed document holds (`open_packed`, `Document::holds_version`, S1/R5); an opened
  mark the document lacks after its own sent edits went in keeps its hold and the room is read again
  (`opened_mark_lacking`); `keep_sent` holds at the own records' sequence; a closed file that lacks its
  mark with nothing waiting for it reads the room again (`workspace_mark_stored`).
- R2: `snapshot_holds`: no snapshot covers a mark hold or an unapplied record.
- N22/N24: cause found by replay (`workspace_hold_tests.rs`): the editor read the document's file, the
  previous holder's writer (the background runner after a reload, or the editor's own writer) wrote a
  record into it and reported it written, and only then did the link move to the editor: the link no
  longer carried the record, the open document lacked it under "Synced", and a save wrote the file
  without it (N24's late arrivals came with a later resync from 0). Fix: the file is read again after
  the link moved (`Session::workspace_merge_open_file`, called by `useWorkspaceSync.resume`,
  `repairForeign` and `useWorkspace.openDocument`); a record the open document cannot hold is retried
  every 2 s and after every save (`workspace_retry.rs`), "Syncing" meanwhile.
- S2: `ClientSession::refetch`, without criterion 25's notice; a refused record still shows it.
- N36 (c1): the desktop opened a cloud row only through its ten recent workspaces; P3, W1x7, An3 had
  fallen out of `recent-workspaces.toml` after K1..K5, Demo, Voll arrived, so `openPlace` refused with
  "not-found" and the refusal line is drawn only with no workspace open. Fix: `open_synced_workspace`
  (desktop, only a folder `group.json` names); a refusal with a workspace open shows as an alert. P3's
  `Untitled.curvyo` is in A's folder (2,274 B, equal to `index.json`): that part of N36 was not a fault.
- R4: `lib/openOutside.ts` lets the open workspace go and holds the gate before the desktop's picker or
  recent row moves the host; the desktop's `write_marker` refuses another room's `share.json`.
- R3a: `repairForeign` gives an arrived link the press no longer wants to a background holder and arrives
  on the group's server when the marker names none. R3b: `claimOpenRoom` waits (at most 15 s) until an
  arrival's join and its merges into files that were here are written.
- N32 (older than c1: recovery copies, 0136): no recovery copy of a cloud document whose every change the
  room acknowledged (`workspace_edits_acknowledged`). N33: a Cancel while the relay has not answered keeps
  the room's deletion for the next start.
- Tests: editor-wasm `workspace_hold_tests.rs` (4; R1, R2, the hand-over race, the retry timer; three fail
  before, the fourth needs the new API), `workspace_marks` (1), `workspace_left_tests` (1, N32),
  document-core (1), sync-core `sim_offline` (1), curvyo-app (2), `tests/c1_fix8.test.ts` (3).

**c1 fix round 9 (implementer, 2026-12-21; UX pass 8 N39, N38, N31).**
- N39: cause read from desktop A's files: `create_synced` puts an arriving folder first among the recent
  workspaces at once, its marker follows ~13 s later; a row pressed meanwhile opened the folder from the
  recents as a local workspace (`resume` found no marker) while the arrival kept the room's link and wrote
  W2's record into the file; A's local Save rewrote the file without it behind the marker's cursor, so
  after a reopen both sides said "Synced" with different contents. Fix: a desktop cloud row press waits
  for the folder's marker (`lib/arrivalWait.ts`, at most 60 s **(Proposal)**, a later press ends the wait);
  an open answer names the marker's id (`WorkspaceAnswer::Opened.id`) and `resume` without a marker takes
  a running arrival's link, so no other way in leaves the folder local beside the arrival's writer.
- N38: the frame loop read the panels' sync flag only after records imported in that frame; a catch-up
  merge or a retried record set it outside, so the Layers list waited for a tab switch. It is read every
  linked frame now.
- Tests: `tests/c1_fix9.test.ts` (4), curvyo-app open and join answers carry the id (2 assertions).

**c1 fix round 10 (implementer, 2026-12-21; Frage dfq7 B and Frage ft2d C, criteria 44e and 51 f to j,
ux-notes 18.5, 18.14, 18.15).**
- 44e (dfq7 B): `cloud_list_text::KEYS_REASON` replaces `KEYS_STATE` and `KEYS_TOOLTIP` (frontend key
  `keys-reason`); the keys step is two buttons and no line, the reason is Make's tooltip and
  `aria-description` (`lib/keysStep.ts`; greyed: the reason, then 17.3's cause as a muted second line,
  focus on Not now).
- 51 f to j (ft2d C): one rule, `lib/unsentEdits.ts` (`readUnsent`, `UNSENT_GRACE_MS` 1 s,
  `unsentAtRisk`, `waitForUnsent`), fed by `WasmSession::workspace_unsent_facts` (cloud document,
  acknowledged, online, settled). `useProject.refreshDirty` makes the cues, the File tab's check, the
  host's dirty flag and `isClean` read "unsent"; `beforeunload` and the 0136 recovery copy read
  `unsentAtRisk` (grace included); a trigger pressed with an edit in flight waits for it
  (`settleUnsent`, also before a row press and New workspace); the status line reads "In sync"
  (`devices_in_sync_text`) when the room has every edit and the workspace is settled. Local files,
  local workspaces and ended shares keep "any edit since the last save" (no cloud bit).
- Discard (51 h): an edit of a workspace document made while the link is offline or refused is held
  in the document (`sync_export_held`), not pushed; `workspace_discard_unsent` marks the version, so
  the leave pushes nothing of it and the file keeps only what was pushed (`sent_unsaved` via
  `at_version`). Without Discard the leave exports it as before. An edit after a Discard whose action
  did not leave the document sends everything.
- Round 9's window: `lib/arrivalAnnounce.ts`; an arrival counts from before `create_synced_workspace`
  until its runner started, so a recent row's open in between takes the arrival's link.
- Debt: N37 (a folder that is gone), the two triggers that do not wait for the grace.
- Tests: editor-wasm `workspace_discard_tests.rs` (6), `tests/c1_fix10.test.ts` (10).

**c1 fix round 11 (implementer, 2026-12-21; architect review 4 R7 to R10, UX pass 9 N40 to N45, N31,
N38).**
- R7: an edit held in the open cloud document (offline, resyncing, a room that refuses writes) or kept
  back by a Discard keeps the export waiting (`export_wait`, new `SyncLink::held`), so a record applied
  meanwhile joins only what it holds into `exported`; the leave's flush sends held edits. The gate is
  `export_may_run` (`session/sync_records.rs`). N45 was this: the room lacks one rectangle of W2's
  (Loro ops 61790:81..90) next to the first foreign record that arrived meanwhile, so every later W2
  record was pending on W1 and A.
- R8: a Discard follows records applied after it (`discard_follows` at the four import sites) and ends
  only with a local commit. N42 **(Proposal)**: a Discard whose action did not leave the document
  opens it again from its file (`workspace_discard_pending`, `useWorkspace.reopenDiscarded`), so the
  canvas shows the room's content, nothing discarded goes out later and the header settles.
- R9 / N40: `arrivalRuns` counts any starting or running runner (`lib/arrivalAnnounce.ts`
  `arrivalHeld`); `useSyncedWorkspaces.start` announces the arrival at app start until its runner
  started.
- R10: security document 5.2 (held and discarded edits, where they wait) and 6 (one record after a
  cut); the Discard debt entry names the pong window; debt for the unguarded entrances and N45.
- N41 **(Proposal)**: the list counts as a waiting change only when no document waits. N44: the keys
  step reads the group's confirmed keyring offline. N43: Make's tooltip opens again after the step's
  scroll. N31: a pressed cloud row keeps its place for 2 s (`lib/keepPlace.ts`).
- S8 to S10: `workspace_edits_acknowledged` export and `graceEnds` removed; the unsent calls in
  `wasm_workspace_state.rs`; one test pins the FACT bits.
- Tests: editor-wasm `workspace_held_tests.rs` (3), `workspace_discard_tests.rs` (+3),
  `workspace_state_tests.rs` (+1), `device_group_summary_tests.rs` (offline read);
  `tests/c1_fix11.test.ts` (3); `c1_fix10.test.ts` drops its `graceEnds` assertion (field removed).

**c1 fix round 12 (implementer, 2026-12-22; UX pass 10 N47, N31/N46, N48, N43; architect review 4
question 2).**
- N47, cause proven by a trace of the page (20 quick presses): `resume()` read the marker of "the
  workspace open now" and compared it with the page's `openId`, which follows an open by up to a second.
  Between two quick opens it held B's marker against A's id, took A's for foreign (the N20 repair) and
  deleted A's marker. A later press found no marker and opened A as a local workspace, beside the
  arrival the repair had started, which wrote W2's records into A's file; the local Save replaced the
  file without them.
- One holder per workspace: `lib/workspaceHolder.ts` (`WorkspaceHolders`: the editor from the open answer
  on, or a runner; announced, starting, handing over; `openStep`: claim, resume, arrive or local).
  Replaces `arrivalAnnounce.ts`, `arrivalWait.ts`, `arrivalRuns`, `arrivalHeld`, `claimOpenRoom`,
  `releaseOpenRoom`, `track`, `folderRoom` and `repairForeign`. The browser's open answer names the id as
  the desktop's does. `linkOpen` (`useWorkspaceSync`) waits until no open runs (`OpenTarget.settled`),
  decides by what it read of that one workspace, and starts over when another open came between; a
  link nobody waits for goes back to a runner. A runner whose workspace the editor opened writes no
  document any more. My devices asks the editor again when the open workspace is synced and never got a
  link (`openUnlinked`), instead of starting a runner beside it.
- A file keeps the records its marker's cursor covers: a save joins the file it replaces, linked or not
  (`Session::workspace_join_file`, `lib/joinedPack.ts`, host command `read_saved_project`); one that
  cannot be joined refuses the save. A file found without them (`Session::covered_lacking`) has the room
  read again. New in `curvyo-document-core`: `UpdatesEnd`, `Document::holds_updates`. No stored format,
  frame or protocol change.
- N31 and N46: a switch keeps the File tab and its list mounted (`attachSession` `keepFileTab`,
  `useDocumentPanel` while no session is attached); `keepPlace` stays, since the opened workspace's tree
  still pushes the list down, and also follows changes between two frames.
- A press on the row still shown as open while another workspace opens (A open, B pressed, A pressed again
  within 0.5 s) goes through the switch as any row press; before, it only moved the focus and B stayed
  (seen once in the kit).
- N48: `openRowOpens`. N43: Make's tooltip opens again after any scroll of the panel in the step's first
  3 s.
- Tests: `workspace_stale_tests.rs` (6), `document_versions.rs` (+1), `tests/c1_fix12.test.ts` (10);
  `c1_fix9`, `c1_fix10`, `c1_fix11` import the new module, their assertions unchanged in meaning.

**c1 fix round 13 (implementer, 2026-12-22; architect review 5 R11 to R14, S11 to S15).** R11, R12 and R13
each reproduced by a failing test first.
- R11: `Session::background_unwritten` puts a document's handed records back at the front of the queue;
  both writers call it (`lib/writtenReport.ts`) when a `written` answer did not reach the file (the editor
  holds the workspace, an open runs, the host refused). The editor's writer waits for a session that is
  being attached instead of dropping the answer.
- R12: the host's open answer has no id when the workspace is synced in another folder that still holds it
  (`workspace.rs` `synced_elsewhere`: the folder registered in this run, else the one `group.json`
  names); `linkOpen` and the holder already take an empty id as local. A moved synced folder keeps its id
  **(Proposal)**.
- R13: the open document's snapshot entry is packed from the version that went out or came in
  (`workspace_files.rs` `snapshot_open_document`, `gone_out`), with that version's pictures and those the
  room has; colours noted since the last save are not written then, so they do not end a Discard. If
  that version lacks a record written into the file on this link, the snapshot stays due **(Proposal)**.
  `Document::at_version` keeps what the file carried and this build does not know.
- R14: security document 5.2 and 6. S11: `reopenKeptBack` waits for the switch the Discard answered, then
  reopens only when nothing else opened. S12: My devices asks the editor also while a runner holds the
  open workspace. S13 to S15: debt.
- Tests: `workspace_unwritten_tests.rs` (2), `workspace_unsent_snapshot_tests.rs` (5), curvyo-app (1),
  `tests/c1_fix13.test.ts` (4).

**c1 reviews after round 13 (lead, 2026-12-22).** Architect review 6: approved, five debts (M1 to M5). UX pass 11: approved, two minors
(N49 the red recovery line at the first offline edit, N50 the panel jumps back at an early scroll). All are in `docs/technical-debt.md`.

**c1b Start in this browser** (criterion 133, 32 d1, 44a; `ux-notes.md` 19; ADR 0040 and k68q notes 2026-12-21 and
2026-12-22; architect, 2026-12-22). Own PR after c1. No crate, dependency, relay frame, protocol number, stored format or
data format change; `format_version` untouched.

*Shared parts, generalised and not copied:* server: `FreshAct` and `api_old_space::start`, `api_fresh::confirm`,
`AccountsTask::{fresh_refusal, usage, full}`, `api_oidc::begin`; browser: the act rules of `lib/startOver.ts`
(`Act`, `ACT_PATH`, `readActReturn`, `alertOfReturn`, `readActStart`), the founding rules (`foundStep` to
`focusAfterFounding`), `useDevices` `foundGroup`, the founding loop, the hold and the return reader of `useStartOver`,
`LinkConfirm`, `RecoveryCodeForm` with `useRecoveryCode`. Not touched: `lib/groupStart.ts` `startGroup` (it resumes a
saved group; the one that founds is `useDevices`' `foundGroup`, exported as `devices.startGroup`).

- C1b.1 Moves only, own commit, no test changed but imports: `lib/startOver.ts` (351 lines) splits into
  `lib/freshActs.ts` (acts, fragment, start answers, alerts), `lib/founding.ts` (founding steps, ends, focus) and what
  is left (old space, which control shows); `hooks/useStartOver.ts` gives its founding loop and hold to
  `hooks/useFounding.ts`; `useDevices` `foundGroup` moves to `hooks/useGroupFounding.ts` (`useDevices.ts` is 1,612 lines);
  `Transaction.replaces` is renamed `session` (`curvyo-account-core/src/transaction.rs`, `api_oidc.rs`). The existing
  tests are the net.
- C1b.2 `curvyo-account-core`: `Intent::Found(AccountId)` in `fresh_account()`; `FreshAct::Found`, word `found`; new
  `confirmed.rs`, one responsibility: the fresh acts a session has confirmed and not yet used (`Confirmations::{insert,
  take}`, `CONFIRMED_LIFETIME` = `Seconds(300)`, time passed in, expired entries dropped at every insert). Fail first:
  a confirmation is taken once; not by another session; not for the other act; not at 300 s; a second insert of the
  session replaces the first; the audit line `fresh-signin-refused act=found ...`. Points 133 b, c, e.
- C1b.3 `curvyo-sync-server`: `POST /api/account/found` (`api.rs`, `api_old_space.rs`: the body read per act, `{}` for
  `Found`; `accounts_old_space.rs`: `typed: Option<&str>`, `OldSpaceStart::Linked`, `OldSpaceAnswer::Linked`),
  `api_oidc.rs` `Outcome::Linked` (`linked`), `StartedOver` renamed `Done`, `api_fresh.rs` key `found`; the transaction of
  `Found` and `StartOver` names the session's digest; the callback's `done` inserts the confirmation. New
  `api_confirmed.rs` with `POST /api/account/confirmed` and `Message::Confirmed`. Points 133 a, b, c, e, 32 d1.
  Fail first, new `curvyo-sync-server/tests/start_here.rs` (module of `tests/all.rs`, helpers of `tests/support`):
  1. a fresh account: `#found=done&provider=test`, links, rooms and `links.json` byte-equal before and after, no session
     cookie set or cleared; then `confirmed` is `200` once and `409` the second time;
  2. `confirmed` without a start; after a start with no callback; after a callback that ended `incomplete` (provider
     error); after `not-fresh` and `other-account`: always `409`;
  3. `confirmed` from a second session of the same account, from another account's session, for the other act, after 300 s,
     after a server restart: `409`; signed out: `401`; after the act the first session still gets its `200`;
  4. `#start-over=done` gives a `start-over` confirmation, `#delete-old=deleted` none;
  5. `409 linked` with a current group and with an old space only; `409 full` with less than 1 MiB; a group linked, and a
     quota lowered, between start and callback: `linked`, `full`;
  6. both routes: bearer and login off `404`, wrong `Origin` or type `403`, bodies `{"name":"x"}` for `found`, an unknown
     act, an extra key `400`;
  7. two browsers of one account both `done` and confirmed, two geneses: one `Link{group}` `done`, one `linked-account`; after the
     loser's `DeleteRoom` exactly one room and one group link are the account's, the other id has a tombstone.
- C1b.4 `curvyo-editor-wasm`: `DeviceGroupGlue::delete_room` in a new `device_group_deletion.rs` (`device_group_glue.rs` is
  933 lines) over `ClientSession::delete_room`, and `WasmDeviceGroup::delete_from_server` (texts as
  `wasm_storage.rs`); a deletion this session asked for sets `deleted()`. Fail first, in
  `device_group_cloud_tests.rs`: a founded group whose `Link` got `linked-account` deletes its room, the relay holds a
  tombstone and no link; offline it answers not connected and writes nothing; a device that is no admin is refused.
  Point 133 e.
- C1b.5 `curvyo-ui-core::start_here_text` (19.7) and its hand-over `curvyo-editor-wasm/src/wasm_start_here.rs`. Fail first:
  each text word for word; each sentence that names a button contains its constant; the confirm says
  "add another device", never "desktop". Points 133 c, e, 44a.
- C1b.6 Frontend rules, pure (`lib/freshActs.ts`, `lib/founding.ts`, new `lib/startHere.ts`: which control the slot holds
  and what a return leads to). Fail first, `tests/startHere.test.ts` and `tests/startOver.test.ts`:
  1. the slot's one control for every row of 19.1, among them a held workspace (shown), a removed group (shown), an account not
     yet read (absent), another tab (greyed);
  2. the nine words of `#found=`, `linked` included; a damaged one is `failed`, never `done`;
  3. **a `done` never founds by itself:** the step is `ask` for both acts (this changes the b4b test "start over done founds
     the group only in a browser with none"), and only when signed in, in no group, this tab the device, `linkedGroup`
     `null` and, for `found`, no old space, for `start-over`, an old space;
  4. the answer of `confirmed`: `200` found; `409` is `incomplete` for `found` and no line for `start-over`; `401` signed
     out; `0`, `502`, `503`, `504` not connected with the retry; anything else `failed` for `found` and no line for `start-over`;
  5. the retry: within 300 s of the `200` founds, later or with a clock set back opens the confirm;
  6. the end of a founding: `linked-account` is `drop` for Start in this browser and `keep` for Start over (17.7);
  7. the greyed reason of New workspace and Add device while the action is offered, and today's words otherwise.
- C1b.7 `lib/dropFounded.ts`, effects passed in (as `lib/groupStart.ts`), and its wiring in `useGroupFounding.ts`: the loser
  sends `DeleteRoom`, waits for the deletion at most 5 s, then lets the group go, forgets `group` and its room's keys
  (`remove_device_group`, `removeBrowserRoomKeys`) and reads the account again. Fail first,
  `tests/dropFounded.test.ts`: order and the 5 s; a deletion that does not come still forgets the group; **refused for a
  group this page did not found in this load, for one with a second device and after any word but `linked-account`**; no
  "The cloud space of your devices was deleted." on the canvas or in My devices meanwhile. Point 133 e.
- C1b.8 (C-UI) Hooks and components: `useStartHere.ts` (start, return, retry; one confirmation request per page load, also
  under React's double mount: the request hangs on the module's one return, as `consumeReturn`), `StartHereForm.tsx` in
  `AccountBlock.tsx`'s slot, `LinkRow.tsx` `LinkConfirm` with words and icon passed in,
  `RecoveryCodeForm` and `useRecoveryCode` with `where`, `MyDevicesBlock.tsx`, `useCloudList.ts` and `useNewWorkspace.ts`
  (greyed reason), `PropertiesPanel.tsx`; `useStartOver.ts` asks `confirmed` before it founds. Fail first:
  `tests/startHereUi.test.ts` as `tests/startOverUi.test.ts`. Points 133 a to f, 44a, 44e.
- C1b.9 Docs and acceptance: the security document (below), `docs/guides/sync-server.md` (a section "Start in this browser"
  beside Start over: what the operator sees, `act=found`, an empty room after a cut), the debt entry "No key recovery for
  encrypted cloud sync" (a group with one browser as its only key holder), the "An empty group room can stay" entry checked
  against the build, `docs/design-system.md` row, spec status. Tester: 133 f end to end in Chromium, two browsers at once,
  and **both crafted links** (typed, opened by another origin's page with `window.open`, and after a sign-in left at the
  provider) against a fresh account: the account's links and rooms and the browser's stored keys unchanged.

**Build notes of c1b (implementer, 2026-12-22).** C1b.1 to C1b.9 are built; the tester's acceptance is open. Beside the files the tasks
name: `hooks/useActReturn.ts` (the one fragment reader) and `hooks/useActStart.ts` (the start of any fresh act) are what `useStartOver` and
`useStartHere` share; `useFounding` asks `confirmed` for both. Choices inside the tasks:
- The group of a running or failed Start in this browser is **hidden** (`useGroupFounding` `hidden`): `useDevices` shows no group, and only the
  founding itself writes its keys and record, so a cut leaves nothing here. Start over keeps b4b's behaviour.
- `#start-over=done` asks only while the account has an old space; `409`, and any answer without a rule, leave no line and the account is read again (a
  "Nothing changed." could be untrue). An unanswered question shows "Start with an empty cloud space" with "not connected"; its press founds, as in state S.
- `409 linked` at the start keeps the confirm open until the account's own answer closes it (19.1's rule), so there is one path for both.
- A return waits for `GET /api/account` too, and asks again while that has no answer; before, only for `/api/me`.
- The 300 s of a confirmation are tested in `curvyo-account-core/tests/confirmed.rs` only: the server test has no clock to set.
- Tests: `confirmed.rs`, `start_here.rs` (7), `device_group_cloud_tests.rs` (3 new), `start_here_text.rs`, `startHere.test.ts`, `dropFounded.test.ts`,
  `startHereUi.test.ts`, `startOver.test.ts`. Tried in Chromium with `target/c1b-kit` (`how-to-try.md`).

**Fix round of c1b after the architect's review (2026-12-22).** R1: the retry of 133 b belongs to the provider and display name signed in at the `200`
(`useStartRetry.ts`, `keepRetry`, `pressStep`, `retryStep`): forgotten with its hidden group when the page reads another person or none; the
press asks `/api/me` before it founds; it also ends with the founding. R2: `lib/groupWrites.ts` stores a group's record only after its keys, for every caller; what was not stored stays
due, and `reviveGroup` no longer rebuilds a group whose writes failed (its files are older). Before, a reload resumed such a record with `keys: []`:
the stored keyring wraps the epoch key for this browser, so it came back in an unlinked group (seen in Chromium). S1: a refused drop ends as `kept`: the Link
row with 17.7's line, focus on Leave my devices. S2: Join waits while a founding is held ("Starting..."). S3: `afterConfirmed` is in `lib/freshActs.ts` (re-exported for
the acceptance tests). S5: `pairFounds`. S7: a comment. S4: only the retry was split out. R3 and the debts: the documents. Tests: `groupWrites.test.ts`, `startHere.test.ts`, `startHereUi.test.ts`.

**Fix round 2 of c1b after the architect's re-review and UX pass 1 (2026-12-22).** Corrects "for every caller" above. F1: a refused key write withholds the
record only for the hidden group of an unfinished Start in this browser (`GroupWriteDeps.withoutKeys`); every other group's record is written, only the keys stay due, and
`stored` stays `false`; `reviveGroup` stops only for due files (`mayRevive`). M1: a `done` in a tab that is not the device shows `START_HERE_OTHER_TAB` and gives the
retry `ask`; nothing is asked there, and the press founds on the cloud's `200` only. Start over shows `START_OVER_OTHER_TAB`, without "Nothing changed." (its old space is set aside by then), and has no retry of its own. S1: the slot was `none`
because `GET /api/account` was unread (shown in Chromium by blocking that request alone); `slotOf(facts, retry)` keeps the button while a line with a retry stands. S2: `firstOf`,
`RESTORE_FIRST`, state S included. S3: the check stands in the File tab, so the confirm is mounted anew; the focus is a wish (`toAction`) the new one meets. N1, N2: the reason's place;
`WORKSPACES_ON_DESKTOP` removed. UX N3 to N6 and the architect's N1 are debts. The same refocus in b4b's typed confirms is a debt, not changed.
After the architect's review of the round: P1 `mayFound` (no founding before the saved group was read) guards `useFounding.found` for both acts. P2 could happen: with `/api/me` unread at the
`200` no person was kept, so a later one was not noticed; and a reconnect during the `Link` fetched whatever ticket the cookie gave. Now `lastPerson` survives an unread answer, the question belongs to
the person who was read when it was asked, and `FoundingLink` keeps the `Link` with the account of the group's first ticket. P3: Start over's other-tab line goes with its person. Test: `foundingPerson.test.ts`.
Tests: `groupWrites.test.ts`, `startHere.test.ts`, `startOver.test.ts`, `startHereUi.test.ts`, `startOverUi.test.ts`.

*What the security document must say* (implementer, in the commit of the code; sections as of 2026-12-22):
1. §7.3, "Founding the new group": replace "It does this only on the return `#start-over=done`" with: on that return the
   page asks `POST /api/account/confirmed` and founds on its `200` only. Add the history: in PR b4b the page founded on the
   fragment alone, so a link could make a signed-in browser without a group, on an account without one, found and link a
   group; closed in c1b. The link gave its author no key, no data and no session.
2. New §7.4 "Start in this browser": the route tables of `found` and `confirmed` (body, checks in order, every
   answer), the callback's order, the nine words, and that `found` and its callback write nothing but an audit line on a
   refusal; then genesis, keys stored, `Link{group}`; what each cut leaves; the race and the loser's `DeleteRoom`.
3. In §7.4, **enforced by the server:** the start comes from the page's own origin with a browser session; the sign-in is
   the account's own identity with `auth_time` within 300 s at the callback; no current group, no old space and the
   headroom, at the start and at the callback; a confirmation is given only for that session and act, once, within
   `CONFIRMED_LIFETIME`; one current group link per account; a room is made only with a ticket where a login is required.
   **Kept only by the page:** that it asks for the confirmation before it founds, the confirm with Cancel, that this browser
   holds no group, the 5 minutes of a retry, deleting the loser's room. **Not enforced by anyone:** that a group is
   founded or linked only after a fresh sign-in: whoever can run script in the page or holds the session cookie can found
   and link a group on an account that has none, as since b2a. A founding can start up to 600 s after the login.
4. §3 or §7 (server memory): the confirmation is the session token's SHA-256, the act and the time; in memory only, never on disk
   or in a log, gone at a restart.
5. §5.2 `curvyo-keys`: a group founded here has this browser as its only key holder until a code, a passkey or another
   device; clearing the site data then loses the group and every workspace only it holds.
6. §6: the operator sees `fresh-signin-refused act=found`, a new room linked as the account's group with one member, and, after
   a lost race, a tombstone; no name and no key.
7. §8: rows for a crafted link (founds nothing; `confirmed`), for a cross-site page (`csrf_ok`, `SameSite=Strict`), and the row
   "Thief of a browser session cookie" widened from "in state S" to "on an account with no current group", adding that the
   thief takes the account's one group link, which Start over by the person sets aside.
8. §9: the empty room after a cut (debt entry); a group with one key holder. §12.4 row 6: the two routes. Appendix A:
   `CONFIRMED_LIFETIME`.

**c2 and c3: open one document, thumbnails, then Recent (one PR, customer 2026-12-22)**

Rewritten 2026-12-22 by the implementer after the architect's pre-build pass (`adrs.md` note
2026-12-22 "plan corrections"; ADR 17n3 notes 2026-12-22 and their answers; ADR rz9m, 0031, 0037,
0040 notes of that day). c2 and c3 are commits on one branch `story/cloud-c2-c3` and one PR. They are
built in five stages, each ending at a green, committed point:

1. **Server and protocol** (C2.1, C2.6 server side): frame codec of protocol 5, tag vectors, the
   client's fallback 5 to 4, the relay's tagged streams, `Fetch`, subset delivery, per-tag snapshots
   and pruning, blobs, the refusal of protocol 1 to 4 in a tagged room, data directory format 4 and
   log compaction.
2. **Desktop all mode and conversion** (C2.2 desktop half, C2.6 app side): per-stream cursors and
   snapshots, the one-time conversion of an untagged workspace room.
3. **Browser subset mode and store version 2** (C2.2 browser half, C2.4, C2.5).
4. **Thumbnails** (C2.3).
5. **Recent** (C3.1 to C3.4).

- C2.1 Protocol 5 and the relay's tagged streams; data directory format 4. Stage 1. Criteria 47
  (server side), 55, 56, 103.
  - Codec: `PROTOCOL_VERSION` 5, `OLDEST_PROTOCOL_VERSION` 1; eight new frames (client `TaggedPush`
    `0x16`, `TaggedSnapshotPart` `0x17`, `Fetch` `0x18` with 1 to 256 tags, `BlobPut` `0x19` with an
    envelope of at most 65,536 bytes, `BlobGet` `0x1a` with 1 to 64 tags; relay `TaggedRecord`
    `0x94`, `Blob` `0x95`, `BlobStored` `0x96`), layouts of ADR 17n3 note 2026-12-22; no frame of 1
    to 4 changes; an all-zero tag in `TaggedPush` is malformed. Golden
    `curvyo-sync-core/tests/fixtures/frames_v5_tags.bin`. Stream tag
    `SHA-256("curvyo-stream-tag-v1" ‖ room ‖ stream)[0..16]` with independently computed vectors
    (document, list, `"thumb" ‖ document id`).
  - Client: a `Hello` of 5 refused `protocol` before `Welcome` is asked again as 4 (the host presents a
    fresh ticket before every connection, a ticket being one use); 4 to 3 as built, never after a
    ticket. A version 5 app on a protocol 4 server works as c1.
  - Relay: the zero tag is the untagged part (`Push`, `Snapshot`, `SnapshotPart`, `Record` as before);
    `TaggedPush` stores a record with its tag; **all mode** (`Hello.since_seq` below `u64::MAX`):
    keyring, `Welcome`, the zero-tag snapshot and each tag's snapshot after the cursor, every record
    after the cursor in sequence order (tagged ones as `TaggedRecord`), then live; **subset mode**
    (`u64::MAX`, protocol 5): keyring and `Welcome` only, then live keyring entries, zero-tag records
    and records of fetched tags; `Fetch` (subset only, else `Refused{protocol}`) sends per tag, in the
    frame's order, its newest snapshot after the given cursor and its records after it; the client's
    `Ping` after `Fetch` closes the catch-up. Per-tag snapshots (snapshot stream v1 with one entry,
    unread by the relay): staging with one owner per tag, `STAGED_BYTES_MAX` over all staged parts of
    a room, a swap prunes only that tag's records (a zero-tag snapshot only zero-tag records). Blobs:
    `BlobPut` replaces the tag's blob, counts against the record rate and the quota, answered
    `BlobStored` or `Nack`; `BlobGet` answers one `Blob` per tag in the order asked. Quota counts
    tag snapshots and blobs. Untagged rooms behave exactly as before (the existing relay and
    simulator tests are the net).
  - Server store, **data directory format 4** (ADR rz9m note 2026-12-22): `log` kinds 2 and 3 carry
    the tag; `snapshots/<tag hex>` (the `snapshot` file format), `staged/<tag hex>/`,
    `blobs/<tag hex>` (temp file, `fsync`, rename, directory `fsync`), each created at its first
    write; the migration from 1, 2 or 3 to 4 is the marker alone (temp, `fsync`, rename, directory
    `fsync`), printing ux-notes 20.9's line; no `pre-migration/`. A tagged room is derived at the
    startup scan (no flag file). **Log compaction**: a prune that drops a prefix rewrites at once as
    format 3 did; pruned records scattered between live ones (a tagged room) leave the index and are
    dropped from the file when they are more than half of its bytes (temp file, `fsync`, rename,
    directory `fsync`; the index is rebuilt from the new file; a crash leaves the old or the new file).
    Fixtures `data-dir-format-3/` (opened as 4, every file byte-identical but the marker) and
    `data-dir-format-4-tagged/` (records of kinds 0 to 3, two tag snapshots, a blob; a format 3 binary
    refuses it), a crash between compaction's temp file and its rename.
  - Guide `docs/guides/sync-server.md`: format 4, the upgrade line, the downgrade before any tagged
    write (marker back to 3, with its command and check) and after it (the copy taken before the
    upgrade). Security document: the tag label and layout, the new frames, what the relay learns
    (decision 9, exactly), the data directory layout of format 4.
- C2.2 Client modes and per-stream cursors. Stages 2 (desktop) and 3 (browser). Criteria 47, 51 b, 56.
  All mode (desktop, a kept browser workspace) with today's room cursor; subset mode (a browser:
  zero tag with the list's tag, the stored documents, the open one) with per-stream cursors taken from
  `Ack` sequences, never at push ("stored means acknowledged" per stream); route by the sealed stream
  id, never the clear tag, and drop a mismatch with one notice per session; per-stream snapshots due by
  `stream_snapshot_due` (tail bytes at least max(256 KiB, half the last snapshot) or tail records at
  least max(200, snapshot bytes / 8 KiB)), built only from a replica holding every record and own
  acknowledged push the snapshot covers; progress `min(done, bytes)` held at the total until the
  fetch's `Pong`, "Receiving..." without numbers in an unconverted room or without a `bytes`
  register; Cancel by reconnecting without that tag; a removal re-snapshots every held stream under
  the new epoch. **Conversion** (stage 2): a version 5 device in all mode, caught up, holding every
  stream whole, uploads at its next due snapshot one tagged snapshot per stream (list and every
  document, tombstoned ones included) covering the head, then a zero-tag snapshot with no entry
  covering the same head; a cut midway is harmless (Loro import is idempotent) and the next due
  snapshot converts again; a room made by a version 5 device is tagged from its first snapshot. The c1
  review items 1 to 7 land here; item 8 holds (no rewrite); item 9 is done (Frage ft2d C).
- C2.3 Thumbnails. Stage 4. Criteria 46, 48, 64, 65. Source: the saved container's `thumbnail.png`
  (160 x 112) byte for byte up to 16,384 bytes (`THUMBNAIL_BLOB_MAX`), else the same picture at 80 x 56
  as PNG, else none; plaintext `"CVTHUMB1" ‖ document id ‖ png`, sealed as a workspace-room asset
  envelope, put under `tag(room, "thumb" ‖ document id)`; the list register `thumb` = 16 bytes of
  `SHA-256(png)` in the save's one list commit (list `format_version` stays 1, golden with `thumb`);
  the `BlobPut` goes into the outbox before the list push. Made only where the editor writes the
  document's file (Save, the close's write of 51 f). Fetching under Frage 1hhm B (default, built):
  every thumbnail of a workspace right after its list, `BlobGet` in ascending tag order, 64 per frame,
  later only those whose `thumb` no longer matches the cached hash; document rows only; the
  placeholder, never an error, for a missing, unopenable, foreign, mismatched, non-PNG or oversized
  blob; no row moves when a picture fills in.
- C2.4 Browser store version 2 and eviction. Stage 3. Criteria 52, 53. IndexedDB `curvyo-workspaces`
  version 2 (a page of an older server gets `VersionError`); keys `<id>|s|<doc>` (cursor and
  complete), `<id>|t|<doc>` (hash and png), `<id>|a|<doc>` (last opened), `<id>|k` (keep mark); the
  upgrade counts every stored document as opened at its stored `modified` with the workspace's
  marker cursor; least recently used within 500 MB (or the browser's quota) of `|e|` bytes; never
  evicted: the open document, one with unacknowledged changes, a kept workspace's documents, a list,
  thumbnails; eviction deletes `|e|`, `|s|`, `|a|` and keeps `|t|`; Keep = all mode; on a full
  browser quota the Keep mark stays and the rest arrives when there is room (criterion 53 b; the
  architect's risk list said "unmark", the specification wins); "Not available offline" and the
  storage line in My devices.
- C2.5 Site data cleared, then sign in and unlock restores. Stage 3. Criteria 54, 55. Nothing new on
  the wire: rows from `summaries`, lists at the first press, documents on demand; the marker search of
  criterion 55 extended to thumbnails, tags and the new directories.
- C2.6 Criterion 41, the tagged-room half. Stage 1 (server and simulator), stage 2 (the app's state
  word). A room is tagged when its store holds a tagged record, a tagged snapshot or a blob. A `Hello`
  of protocol 1 to 4 whose `Proof` verifies, from a member, is refused `protocol` before any keyring
  entry, `Welcome` or record (a claim of protocol 1 to 4 is refused the same way once its invite proof
  verifies); without a valid proof the answer is that of a room that does not exist; a connection of 1
  to 4 open when the room becomes tagged gets `Refused{protocol}` and a close in the same handling (well
  within 1 s); the group room, `0092` rooms and machine rooms stay untagged. Simulator clients of
  protocol 3, 4 and 5 against a tagged room. The current app shows "Needs a newer Curvyo" (existing
  text, ux-notes 15.4).

- From the architect's c1 review 3 (2026-12-18), for c2 (items 1 to 7 land in C2.2, item 8 holds, item 9
  is done):
  1. Per-stream heads (now per-stream cursors and `Fetch` of protocol 5; there is no `Hello.streams`): each file checked against the room's head at open and at start,
     repaired by `Fetch` of that stream; replaces whole-room resyncs and finds gaps no later record
     builds on.
  2. Own acknowledged pushes carry their room sequence into the per-stream cursor: no hold at a session
     cursor (R1c).
  3. A record that stays refused gets a per-document way out ("Get again from the cloud" = `Fetch`, or
     skip with a notice) instead of "Syncing" for good.
  4. Per-stream snapshots follow R2's rule per stream: built only from a replica that holds every record
     and own acknowledgement the snapshot covers.
  5. One accounting path for snapshot merges into existing files (R3b), in tagged mode too.
  6. The library list's acknowledged version (a `group.json` field) and a resend for groups blocked
     before round 6.
  7. The relay tells every connection when a quota changes (debt 1d).
  8. Desktop marker writes refuse a foreign room (R4, done in c1 fix round 8); the format-4 migration
     keeps "number last".
  9. Discard for live cloud documents (Frage ft2d): its words, and whether sent edits stay.

#### c2 stage 2 build notes (implementer, 2026-12-22)

Done (all mode, desktop and a browser holding a workspace whole):
- [x] Client side of protocol 5 in `curvyo-sync-core`: `push_stream` (tagged once the room is known tagged),
  `TaggedRecord` delivered as `StreamRemote` only when the sealed inner stream has the tag, else dropped with
  one `RelayFault` notice per session; `TaggedSnapshots` reassembles per tag and drops mismatched entries;
  per-stream cursors from delivered records, snapshots and `Ack`s (`stream_cursor`), per-stream tails and
  `stream_snapshot_due`, `StreamSnapshotDue`; `upload_stream_snapshots` (one snapshot per stream, `convert`
  adds the untagged empty one); the conversion's verdict `Pong`; snapshots do not move the room cursor in
  protocol 5, the catch-up's end does; a fallen-back session refused after its `Proof` asks again in 5.
- [x] Conversion at the next due whole snapshot, a new room tagged from its first snapshot, safe when cut
  (`tests/sim_conversion.rs`: cut and repeated, two at once, offline device, protocol 4 device refused and
  keeping its copy, made tagged, per-stream due rule and cursor, equality on every device).
- [x] Editor (`workspace_tagged.rs`): tagged records and snapshots routed by sealed stream id, a join that
  holds documents back until the list and ends when every listed and deleted document arrived (or at its
  first record), per-stream snapshot scope through the host's existing snapshot calls, conversion upload.
- [x] "Change address..." probe against a tagged room (`relay_tags.rs`).
- [x] Security document (E4 protocol 5 client, labels, §5.1, §6).

Left for this stage: criterion 41 e's app state word for a refused workspace link; c1 review items 1, 3,
5, 6 and 7 (item 2 holds through `stream_cursor`; item 4 through `snapshot_holds` per stream).

#### c2 stage 3 build notes (implementer, 2026-12-22): part A and architect review 1

Done (commits before subset mode, which builds on them):
- [x] Restart question: a session that restarts into a tagged room (or is online while another device
  converts it) does not know the room is tagged and pushes untagged. Before: the relay stored that push in
  the untagged part (not lost, acknowledged, but outside its stream until the next conversion). Now the relay
  answers a protocol 5 untagged `Push` into a tagged room `Nack` reason 4 `tagged` (not stored), and the
  session marks the room tagged and sends it again under its stream's tag (an untagged `push` names its
  stream in its inner header). Tests `sim_conversion` `a_device_restarting_into_a_tagged_room_pushes_into_its_streams_only`,
  `a_device_online_during_another_ones_conversion_pushes_into_its_streams`, `frames_tags` `nack_reason_4_is_tagged`.
  **Deviation (architect to confirm):** a protocol 5 addition (`NackReason::Tagged`).
- [x] Criterion 41 e app side: `OwnState::NeedsNewer` and `SyncState::NeedsNewer` ("Needs a newer Curvyo") on
  the workspace row (opens the local copy) and in My devices, ranked above Full and Offline
  (`workspace_state_tests` `a_room_refusing_this_build_needs_a_newer_curvyo`, `row_states_are_arrivals_and_refusals_only`).
- [x] c1 review item 7: a quota change (room, total or owner) is told every connection at the next relay tick
  (`relay_quota` `a_quota_change_is_told_every_connection_at_the_next_tick`); debt 1d closed.
- [x] Editor tests of the held-back join and the relay-fault notice (`workspace_tagged_tests.rs`).
- [x] Architect review 1: must 1 (`admission.rs` uses `PROTOCOL_CLOUD`; `relay_gate`
  `protocol_4_with_a_ticket_or_a_device_group_is_admitted_to_an_untagged_room`), must 2 (probe in protocol 5
  subset mode with the genesis check, fallback to 3 on a new socket; `probe.rs` tests, `roomProbe.test.ts`),
  must 3 (docs: the list's tag is computable), should 5 (no rewrite without dead bytes;
  `a_snapshot_that_prunes_nothing_does_not_rewrite_the_log`), should 6 (`retried_from`;
  `the_retry_in_protocol_5_after_a_challenge_happens_once`).

Left (not built in this run): c1 review items 1, 3, 5, 6; review findings 4, 7 (storage place needs a decision:
`share.json` is the container's `ShareJson` shape), 8, 10; subset mode and everything of stage 3 part B.

#### c2 stage 3a build notes (implementer, 2026-12-23): subset mode in core and editor

- [x] Safety rules A to E of architect review 1, each a simulator test that failed first
  (`curvyo-sync-core/tests/sim_subset.rs` `rule_a_` to `rule_e_`): A no conversion or whole snapshot from a subset
  session (`SessionError::NotWhole`); B a stream snapshot covers that stream's cursor, only after its catch-up; C the
  room cursor never moves in subset mode; D a stream's cursor only after its catch-up `Pong`, none after a relay fault
  (`note_stream_fault`); E untagged records of documents not held are kept.
- [x] Should 4: `Fetch` and `BlobGet` count one unit each against the record rate, past it the relay closes the
  connection without an answer (**Proposal**; the client reconnects and fetches again); the fetched set per connection
  is capped at the stored streams plus 257 (`protocol`); one pass over the records per `Fetch`
  (`fetches_count_against_the_record_rate`, `the_fetched_set_of_a_connection_is_capped`).
- [x] Note 10: golden `data-dir-format-4-tagged/` with two tag snapshots and log kinds 0 to 3.
- [x] Subset mode: `ClientSession::use_subset`, `use_all`, `fetch_stream` (offline: `Offline`, nothing queued),
  `cancel_stream` (reconnect without the tag), `fetch_progress` (`FetchProgress::shown`), `stored_stream_cursor`,
  `stored_zero_cursor`, `list_tagged`, event `StreamFetched`. Editor `session/workspace_subset.rs`, wasm
  `wasm_workspace_subset.rs` (`workspace_use_subset`, `workspace_keep`, `workspace_fetch_document`,
  `workspace_cancel_document`, `workspace_fetch_progress`, `workspace_stored_streams`; JSON shapes in the doc comments).
- [x] Criterion 47: `criterion_47_opening_one_document_transfers_at_most_15_percent` (20 documents) and
  `criterion_47_the_list_arrives_within_its_cpu_budget` (thread CPU time, editor).
- Left: should 7 (the persisted "room is tagged" flag: the only local place beside `server_seq` is the marker's
  `share.json`, which the dispatch excludes; needs a fourth marker file in `curvyo-storage-io`, `curvyo-app` and the
  browser store, so it goes with 3b), c1 review items 1, 3, 5, 6, should 8 splits; host storage (3b).

#### c2 stage 3b build notes (implementer, 2026-12-23): store version 2, eviction, the stored tagged fact

- [x] Should 7 **(Proposal, the lead's decision)**: whether a room is known to be tagged is local sync state. Core:
  `ClientSession::assume_tagged`, editor `workspace_assume_tagged` / `workspace_room_tagged` (`session/workspace_known_tagged.rs`).
  Browser key `<id>|tagged`, desktop the empty marker file `.curvyo-workspace/room-tagged`
  (`curvyo-storage-io/src/workspace_room_tagged.rs`; host commands `workspace_room_tagged`, `mark_workspace_room_tagged`; both
  removed with the marker's share files). `lib/linkSyncState.ts` passes it in at every link start (editor resume, background
  runner) and stores it once the session knows it. Harmless when wrong: `sim_conversion` `a_wrong_stored_tagged_flag_loses_nothing`,
  `a_stored_tagged_flag_sends_the_first_push_tagged`; absent is the existing `a_device_restarting_into_a_tagged_room_...`.
- [x] C2.4 store version 2 (`lib/workspaceStore.ts`, `platform/workspaceDb.ts` split out of `platform/browserWorkspaces.ts`,
  `platform/browserStreams.ts`): keys `<id>|s|<stream>` `{cursor}` (deviation: no `complete` byte, presence is completeness, it
  is written only from `workspace_stored_streams`), `<id>|u` (the untagged cursor, which the plan did not name), `<id>|a|<doc>`,
  `<id>|k`, `<id>|tagged`; `|t|` reserved for stage 4. The upgrade from version 1 runs in the version change
  (`upgradeFromV1`, tested on real version 1 records). The stored cursors are written by `linkSync.pump` on each holder's write chain.
- [x] C2.4 eviction (`lib/storeEviction.ts`, `Bytes`; `evictWithinCap`): table tests on a small cap; the unacknowledged check
  reads the file (`container_unacknowledged`, editor-wasm `store_eviction_glue.rs`), asked only of candidates.
- Left for stage 3b (not built in this run): subset mode in the page (no background arrival per workspace in the browser, the
  list fetched at the first press), the opening of a document not here (`useCloudOpen`, the tree's away / receiving / not
  available offline states), `cloud_open_text`, Keep on this device in the header, Not in sync and the header order, c1 review
  items 1, 3, 5, 6, should 8 splits, the eviction call sites, the storage line's cap, the Chromium try.

#### c2 stage 3c build notes (implementer, 2026-12-23): the browser opens one document

- [x] Subset mode in the page (`lib/subsetStart.ts`, `lib/backgroundWorkspace.ts`, `hooks/useSyncedWorkspaces.ts`,
  `hooks/useWorkspaceSync.ts`): live links only for the open and the kept workspaces; a closed one stops once its queue is out.
- [x] The list at the first press (`lib/listFetch.ts`, `hooks/useListFetch.ts`), then the newest document when none is open.
- [x] Away rows (`session/workspace_tree.rs` `take_away`, `workspace_glue.rs` states away / unavailable / stuck), the opening
  (`lib/cloudOpen.ts`, `hooks/useCloudOpen.ts`): bytes first, Receiving with Cancel (`dropPartial`), markOpened, eviction after an
  opening and after Keep off. Words in `wasm_cloud_open_text.rs` (`cloud_open_text` names).
- [x] Keep on this device (`hooks/useKeepOnDevice.ts`), storage line with the cap (`useDevices.ts`).
- Left: Not in sync after 60 s and the header order (C2.5 rest, the `stuck` state exists in the glue, nothing sets it yet);
  c1 review items 1, 3, 5, 6; the eviction call site after a write that grows the store; Duplicate of a document not here
  (greyed, Proposal); should 8 splits.

#### c2 stage 3 leftovers build notes (implementer, 2026-12-23): the try's faults, Not in sync, structure

- [x] Fault 1 a: a browser's document row shows the list's time (`DiskAnswer::times`, glue `times`), not when its file
  arrived; the desktop's rows are unchanged (`a_received_document_row_shows_the_lists_time`,
  `a_document_here_carries_the_lists_time`, `sharedTree.test.ts`).
- [x] Fault 1 b: not a regression. On `main` (c1b) the browser's open workspace lives in memory only
  (`platform/browserWorkspaces.ts` `openId`) and the c1 kit says "Reload the page: ... press the row"; nothing reopens it.
  Left as it is.
- [x] Fault 1 c: proven by `keep_brings_back_a_document_evicted_after_an_earlier_keep` (failed before): Keep from the
  marker's cursor missed a document evicted after an earlier Keep. Keep now fetches every listed document neither stored
  nor here (`HeldStreams::here`, from the index and the files) in subset mode from 0, counts "Receiving n of m", then goes
  to all mode from below every stream's cursor; without `Fetch` it reads the room whole. A kept workspace's link start
  runs Keep again (`startInMode`).
- [x] Fault 1 d: every document write that grows the store runs the eviction (`lib/growthEviction.ts`).
- [x] Fault 1 e: the core is online again within its backoff (`a_subset_link_is_online_again_within_the_backoff`); the
  rest is the page's, see the Chromium check in the report.
- [x] Not in sync (ux-notes 20.8, `session/workspace_stuck.rs`, `STUCK_AFTER_MS` 60 s on the host's clock,
  `workspace_stuck_tests.rs`): row state `stuck` set from `workspace_stuck_paths_json`, `OwnState::NotInSync`, header order
  Offline / full / store, Syncing (without the stuck document), Not in sync, Synced. c1 review items 1 and 3: in subset
  mode a record that does not apply has its stream read again by one `Fetch` (`ClientSession::refetch_stream`, once per
  room head, `one_stream_is_read_again_by_its_own_fetch`); Download again on a stuck row forces it. In all mode the relay
  refuses `Fetch`, so the room is still read whole there. **Left:** c1 review items 5 and 6, and item 1's check of each
  file against the room's head at open and at start.
- [x] Criterion 54 b and d in the simulator: `after_cleared_site_data_every_synced_document_comes_back_on_demand`.
- [x] Structure: `workspace_background.rs` out of `workspace_channel.rs`, `relay/output.rs` out of `relay/mod.rs`,
  `hooks/useKeptLoaded.ts` out of `useSyncedWorkspaces.ts`; the row's on-this-device words in `cloud_list_text`
  (`row_tooltip_here`, `row_name_here`).
- Proposals kept: Duplicate greyed with `not_here_reason` for a document not here; no document of the open workspace is
  evicted (ux-notes 20.2 and 20.6 "As built").

#### c2 stage 4 build notes (implementer, 2026-12-23): thumbnails (C2.3)

- [x] Core (`curvyo-sync-core/src/thumbnail.rs`, `client/thumbnails.rs`): plaintext `"CVTHUMB1" ‖ document id ‖ png`,
  `THUMBNAIL_BLOB_MAX` 16,384, `thumbnail_hash` (SHA-256, first 16 bytes); `ClientSession::put_thumbnail` (one waiting put
  per document beside the outbox, sent before every push of the same flush, only on protocol 5 to a room known to be
  tagged, never counted as unsent, a `Nack` drops it) and `fetch_thumbnails` (ascending tag order, 64 per `BlobGet`, each
  answer a `SessionEvent::Thumbnail`, `None` for absent, unopenable, foreign, non-PNG or oversized). Criteria 46 b, d, 48 b,
  64: `tests/sim_thumbnails.rs` (the simulator of `sim_subset.rs` moved to `tests/subset_sim/` so both share it).
- [x] List register (`curvyo-document-core`): `WorkspaceList::set_document_saved` writes `thumb` with the summary in one
  commit, a save without one keeps the earlier; `ListEntry::thumb`; golden `list_v1_thumb.loro`, `format_version` 1
  (`tests/cloud_thumb_c2.rs`).
- [x] Editor (`session/workspace_thumbnails.rs` `ThumbBook`, `workspace_record_saved_with_thumbnail`, wasm
  `wasm_workspace_thumbnails.rs`): the put before the list push, the register only when the put was queued; held hashes
  from the host, every listed document held under another hash asked once the list changed, the hash check, the old
  picture shown while a newer one is asked (46 c), an unusable answer not asked again on that link (46 d).
- [x] Browser (`lib/linkSyncState.ts` with `platform/browserThumbnails.ts`, `hooks/useCloudThumbnails.ts`,
  `lib/cloudThumbnails.ts`): `<id>|t|<doc>` `{hash, png}` held at the link's start, asked on every pump (open and kept
  workspaces), stored on arrival, never evicted; the rows show the stored picture once decoded in the existing 40 x 28
  slot, so no row moves; the desktop asks for none and shows its files' own. Save (`App.tsx`): the container's
  `thumbnail.png` byte for byte up to 16 KiB, else the 80 x 56 drawing (`lib/pageThumbnail.ts` `shrinkThumbnail`), else none.
- Not built: a thumbnail at "the close's write of 51 f": in this build a close of a cloud document writes no file from the
  editor (the file is the runner's, a background writer), so only Save makes one. A put waiting for an unconverted room is
  lost with its session (the next save sends it). Criterion 65's 1 Mbit run and 48 a's 200 workspaces are manual checks.
- Tried in two headless Chromiums (`target/c2-kit/run-10.mjs`): W1 saves, W2 opens the workspace and shows the saved
  documents' pictures from `<id>|t|`, rows at the same offsets before and after. Found there: the shown rows were named
  by the list path, the tree's rows by the file path (`.curvyo`); `workspace_shown_thumbnails` now returns the file path.
- Security document: E1 list registers (`thumb`), E4 "Thumbnail blobs", 5.2 `<id>|t|`, §6 row "Built in plan stage 4"
  (including that the relay can pair a blob's tag with its document's stream tag by timing), Appendix A.

#### c2 stage 5 build notes (implementer, 2026-12-23): Recent (C3.1 to C3.4)

- [x] C3.1 (`curvyo-document-core/src/devices_list_recent.rs`, `tests/cloud_recent_c3.rs`): map `recent` (document id to
  `{w, at, n, f}`), root registers `recent_cleared` and `recent_on` (absent = on); `record_opening` (nothing while off; the
  newest entry again only after `RECENT_REPEAT_MS` 60 s; keeps `RECENT_KEPT` 50 and drops keys hidden by a clear in the same
  commit), `remove_recent`, `clear_recent`, `set_recent_on` (off clears), `drop_recent_while_off`; golden
  `devices_list_v1_recent.loro`, `format_version` 1, read by the c2 reader. Criteria 49 b, c, 50 a to c, 54 c.
- [x] C3.2 (`curvyo-editor-wasm`): the opening is the bind (`session/workspace_sync.rs` `bind_workspace_stream` sets
  `recent_due` when the bound document changes; `session/workspace_recent.rs` `take_recent_opening` names it by the list);
  the page takes it in `ownSummaries` and the group writes it through c1's coalescer (`device_group_summary.rs`
  `write_coalesced`, shared with summaries); Remove, Clear list and the switch go out at once; an import while off deletes
  what it finds (`device_group_recent.rs`, `device_group_events.rs`). A section's rows (`cloud_recent_glue.rs` `shown`,
  `RECENT_SHOWN` 12): entries of the section's workspace rows, named by a held list (the open session's and every live
  background workspace's, `workspace_recent_paths_json`), hidden when that list lacks the document. Tests
  `device_group_recent_tests.rs`, `cloud_recent_glue_tests.rs`, `session/workspace_recent_tests.rs`. Criteria 49, 50, 63
  (only the group writes; another maker's devices never hold this list), 66.
- [x] C3.3 (frontend): `CloudRecent.tsx` in each cloud section with the "Workspaces" caption, `hooks/cloudRecentView.ts`
  (states, thumbnails, press rules of `lib/cloudRecent.ts`), the hold under the pointer (`RecentHold`, 10 s), Keep a recent
  list in My devices (`KeepRecentToggle`), the view's `keepRecent`. A press: the open workspace's tree row; a document the
  tree lacks removes the entry and runs the workspace row press; another workspace opens with the document (browser: its
  list fetched first when not here, then the document received in its row: `useListFetch` path, `useCloudOpen`
  `openNewest(id, path)`, an empty path in `openPlace` opens the workspace with no document). Words `cloud_recent_text`.
- [x] C3.4: `curvyo-sync-server/tests/pages_demo_c3.rs` (a socket with the Pages `Origin` is answered to a probe's end);
  the other-site line (`cloud_access_text::login_required_other_site`, `lib/cloudAccess.ts` `onOtherSite`, no Sign in again
  on the demo); `docs/deploy-demo.md`; the sentences of specs `0051` and `0001`.
- Security document: E1 "Recent" (every field, where, who reads, when written, sent and removed, enr4 A in its words), §6 row
  "Built in plan stage 5", Appendix A `RECENT_KEPT`, `RECENT_REPEAT_MS`, `RECENT_SHOWN`.
- **Proposals:** a link handed back to the same document is a bind again (the 60 s rule keeps it from writing again);
  thumbnails on Recent rows only for the open workspace's rows (else the placeholder); a tab that is not the device shows no
  Recent (its group session is not live there; 21.6 wants rows that open); Recent rows are their own component beside 39n4's
  `RecentDocuments` (21.9 asked for one shared component; 39n4's is untouched).
- **Not built / manual only:** criterion 49 b's "within 30 s" across two real browsers and 59 b to d against a real cloud are
  manual (how-to-try section 8); the desktop's "Not on this computer" row state is read from the workspace row's line; the
  focus after a keyboard opening from Recent into the tree row is the tree's own rule.

#### c2/c3 architect review 2 fixes (implementer, 2026-12-23; review `c2/architect-review-2.md`)

- [x] **Must 1**: the security document taken from 7d57ff2c4 again with only stage 5's additions (E1 "Recent", the §6
  row, three Appendix A rows); `scripts/check_docs.py` `security_headings` checks every section heading.
- [x] **Must 2**: an eviction deletes `<id>|u` too (`lib/workspaceStore.ts` `evictionKeys`); `refetch_stream` fetches the
  zero tag from 0 with the stream. Tests `curvyo-sync-core/tests/sim_subset_safety.rs` (the simulated browser evicts:
  `Ws::evict_and_restart`), `frontend/tests/review2_c2.test.ts`.
- [x] **Must 3**: a session asked for subset mode that falls back below protocol 5 reads the room from 0 until one
  catch-up ended (`client/subset.rs` `fallback_since`); Keep's fetch ends with that catch-up; a whole snapshot is built
  from every listed file or not at all (`lib/snapshotFiles.ts`, retry after 60 s).
- [x] **Must 4**: `here` counts only for a link that starts kept (`lib/subsetStart.ts` `heldForKeep`,
  `session/workspace_subset.rs` `not_held`). Test `keep_while_a_document_is_received_brings_it_whole`: before the fix
  Keep went to all mode at once (`Syncing`); the data loss itself did not show in the test net, whose fetch is answered
  within one pump before Keep.
- [x] **Should 1 to 5**: `ack_record`; a subset session ignores the stored tagged flag (`knows_tagged`); module
  sentences; moves `client/deliver.rs`, `client/socket.rs`, `frame/reasons.rs`, `relay/room_push.rs`; doc sentences.
- Recorded in `docs/technical-debt.md` "c2/c3: what stage 4 and 5 leave": no thumbnail at a close's write (51 f); a
  desktop Recent entry stays when `openStored` fails.

- C3.1 Recent in the devices list. Stage 5. Criteria 49, 50, 54 c. `devices_list_recent.rs` in
  `curvyo-document-core` on `DevicesList` (no Loro type in its API): a map `recent` (document id, 32
  hex) to one register `{w, at, n, f}` (workspace id, Unix ms, the document's name and folder names as
  the opener's list holds them), registers `recent_cleared` and `recent_on` (absent means on);
  `DEVICES_LIST_FORMAT_VERSION` stays 1; golden devices list with Recent read by the current and the
  c2 reader. Not a group stream (an older group snapshot would prune it).
- C3.2 Writing, showing and the switch. Stage 5. Criteria 49, 50, 63, 66. Written by the opening
  device when it binds a cloud document to its workspace session, at once unless it is already the
  newest entry, then at most once per 60 s; the writer keeps the newest 50 by `at`; exported through
  c1's coalescer (leading edge, 15 s). Shown per cloud section: the newest 12 after `recent_cleared`
  whose workspace lives on that cloud and whose document is visible in a held list (else `n`, `f`);
  hidden, not deleted, otherwise. Remove deletes the key; Clear sets `recent_cleared` and deletes every
  key; Off sets `recent_on` false, then clears; while off nothing writes or shows, and a device that
  finds an entry while off deletes it (the race with a device that has not seen the switch). 39n4's
  `recent-documents.toml` is untouched (Frage khmq A). Under Frage enr4 A (default, built) earlier
  values stay, sealed, in the devices list's history; the security document says so in its words.
- C3.3 (C-UI) Recent on web and desktop. Stage 5. Criteria 49, 54 c, 61. The cloud's Recent in each
  cloud section beside 39n4's own list on the desktop; the browser shows only the cloud's.
- C3.4 The Pages demo against a cloud. Stage 5. Criterion 59. Holds on a cloud with login off and, for
  a device of a linked group, on a login-required cloud (Frage n3zg A); `deploy-demo.md`; the
  sentences of specs `0051` and `0001`; a test that the relay socket checks no `Origin`.

### Slices d and e: build plan (implementer, 2026-12-23, on `story/cloud-d-e` at `703173fa6`)

> **Note 2026-12-26 (customer answers to Fragen 3fhf, yhjb, 1tx9, tssy, qa5n: A, A, C, A, B).** The plan below
> was written for the defaults (all A) and is not rewritten. Two answers change the build, as `fix/cloud-answers`:
> 1tx9 C removes the start warning (D3.4 and the "Path word and start warning" item: no arming, no
> `createStartWarnings`, no `START_WARNING`; the guide carries the sentence) and qa5n B makes a `v*-rc.*` tag push
> the image (E3.1: the full-release push stays blocked). 3fhf, yhjb and tssy are what was built.

Replaces the first task lists of slices d and e (D1a to D3d, E1a to E3e), which followed the old
stage cut. Follows the ONE stage list of `specification.md` "Slicing" (d1, d2 as d2a, d2b, d2c, then
d3, e1, e2, e3) and `adrs.md` "Slices d and e, build design (2026-12-23)" with §d.6 (plan
corrections) and §d.7 (answers). Built on the defaults of the open questions: Frage 3fhf A (one
machine per connector), Frage yhjb A (rotation mid-job), Frage 1tx9 A (start warning), Frage tssy A
(operator-only room removal), Frage qa5n A (nothing pushed while the advisory stands). Every stage
is commits on the one branch, ends with its tests green for the touched crates, the tester's check
of the spec row, and the security document rows it builds turned from Planned to Built (criteria 120
to 123 in every stage). One PR for d and e, opened by the lead. **(Proposal)** marks my choices.

**The proof that a started job completes (criteria 113 to 119, ADR m3wr J0 to J16).** One harness,
two halves: `curvyo-connector-io/tests/job_completes.rs` (LAN, D1.8) and the cloud half (D2b.5). A
golden run with no disturbance records what the controller received (lines in order); each case
injects one disturbance mid-job, runs to the end and asserts the same stream and the end word
"Completed" (or, for the operator's own stop, exactly that end). The fake controller paces by its own
clock, so a disturbance in real time changes nothing it receives; no test reads wall time for a
verdict. Rows (J of ADR m3wr; LAN in D1.8, cloud in D2b.5, browser in D3.7): client link lost (J2),
cloud link lost (J1, cloud), cloud restarted (J3, cloud), token or session expired (J4), sender
removed or disabled (J5), credentials rotated (J12), slot or rate limits (J7, J13), keyring learnt
mid-job (J8, cloud), clock stepped (J14), log or store write fails (J11), first signal (J9, the real
binary), configuration change or `Shutdown` refused (J9, J10), restart after SIGKILL (J16).

#### d1 The connector hardened, no cloud needed

- **D1.1** Slot table `curvyo-connector-io/src/slots.rs` (pure, time passed in): 2 unauthenticated
  per address, 16 in total, closed 10 s after accept unless authenticated (the deadline covers TLS);
  8 authenticated, the eighth kept for an owner; nothing open is closed for a newcomer. Tests: 100 idle
  sockets from one address, then an owner connects in time (counted by events); the maintenance setup
  form's one connection per call is not cut (architect's risk). Criterion 78 (the owner's slot, J7,
  is asserted in D1.8 for 115).
- **D1.2** Secrets: every file holding a secret (`identity.pem`, `clients.json`, the logs, the job
  store) `0600` in a `0700` directory, owned by the service user; no secret in arguments, environment
  or a log line (a test walks the state directory, `/proc/self/cmdline`, `environ` and both logs after
  a pairing and a rotation). Criterion 79.
- **D1.3** `clients.json` format 3 (`issued`, `next_sha256`, `next_issued`, optional `member` for
  d2c): a format 2 file is rewritten as 3 at the start with `issued` = that first start (criterion 80
  iv, the spec's Proposal; ADR §d.2.9's "issued = paired_at" is the discrepancy, the spec wins);
  `TOKEN_LIFETIME_DAYS` 90, `TOKEN_RENEW_AFTER_DAYS` 45; expiry checked at `Auth` only
  (`Error{TokenExpired}`), renewal `TokenRenewed{token}` with the old token valid until the new one is
  used; a clock behind the issue date counts as age 0; an open connection is never closed for age.
  UTC clock injected into the hub. Goldens `clients_v2.json` read as 3 and `clients_v3.json`.
  Criterion 80 (i) to (iv) (the expired token mid-job is a D1.8 row).
- **D1.4** Rotate credentials, the LAN half: owner call `Rotate` allowed mid-job (Frage yhjb A): new
  TLS key by temporary file and rename, the listener's TLS configuration swapped, every token removed,
  `Rotated{token, spki_sha256, unpaired}` (a LAN caller gets a fresh token and pin, `identity_next`
  absent until d2c), every other connection closed, the job untouched; `curvyoctl rotate --confirm
  <name>` stores the new token and pin and prints ux-notes 22.12's lines. Criterion 80 (v, LAN); 89
  (`rotate`) (rotation mid-job is a D1.8 row).
- **D1.5** Hash-chained logs: `curvyo-connector-core/src/log_chain.rs` (pure: `#chain v1 id=<32
  hex>` header, every line ending ` n=<n> prev=<64 hex>`, `verify` naming the first break and its
  kind); `admin.log` and `jobs.log` written chained (the head advances only after a successful write,
  a failed write is one stderr line a minute and never waits, J11); `GetLog` keeps answering the plain
  entries (older apps unchanged), new owner call `GetLogSince{log, n}` (raw chained lines, 1,000 per
  page) and `Welcome.log_heads`; logged with time, source and reason: `pair-failed`, `auth-failed`
  (`unknown-token`, `expired`), `command-refused`, `rotated`, `token-renewed`; `curvyoctl log verify
  [--state-dir]` with 22.12's output, exit 0 or 1. Goldens: a chained log and its changed, removed and
  inserted variants. Criterion 81 (connector side; the app's warning of 22.10 is D3.4); 89 (`log
  verify`).
- **D1.6** End reasons: `jobs.log` names every end (completed, stopped by whom, failed with the
  controller's cause, interrupted by the second signal, interrupted found at a restart); a test asserts
  that no cloud, app, token or log event is ever a cause. Criterion 119.
- **D1.7** Exit after the job: `signals.rs` forwards every SIGTERM and SIGINT; the first with a job
  running or paused logs "Exit requested: finishing <job> first; send the signal again to stop it
  now", sets the hub's `exit_after_job` (`SubmitJob` and another `Start` refused "The connector exits
  after this job", run next skipped, `Status.exit_after_job`), keeps the listener so Pause, Resume,
  Stop and status work, exits when the job ends; the second runs today's safe stop; no job: exit at
  once; a go to point stops at once. Unit file `TimeoutStopSec=infinity`; a test reads the line. Test
  on the real binary with the fake controller (first signal: same stream, completes, exits; second:
  interrupted, exit within 6 s; SIGKILL then restart: interrupted, nothing sent). Criterion 124 (a),
  (b), (d); (c) the systemd host values are manual check M-SYS on Debian and Raspberry Pi OS.
- **D1.8** The LAN half of the completion matrix (rows above, `job_completes.rs`): the transfer cut
  at 50 percent and one byte changed refused with a named reason and nothing sent; client loss,
  expired token, revoke, rotation, full slots, failing log writer, a refused configuration change and
  `Shutdown` each leave the stream identical; Stop and Pause after a reconnect. Criteria 113 (LAN),
  114 (the LAN rows), 115 (LAN), 118.
- **D1.9** The `grbl-tcp` warning (documentation only; no code, no key, no `CONFIG_FORMAT` change):
  `README.md` and `connector-service-linux.md` reviewed against criterion 132's list, the security
  document's X4 and §12.4 row 19; the `0173` tests unchanged. Criterion 132.
- **D1.10** Docs of d1: security document (K14, K17, E10 `clients.json` 3 and the new messages,
  §5.4 chained logs, §8 stolen token and edited logs, §9 the host clock, Appendix A rows for the slot,
  token and log constants), the connector guide (signals, `TimeoutStopSec=infinity`, `needrestart`,
  rotation, `log verify`), the debt entry for SIGKILL and power loss. Criteria 120 to 123 (d1 part).

**d1 build notes (implementer, 2026-12-23): deviations from the plan.** D1.3: the desktop app keeps
a renewed token from every connection it opens (`curvyo-app/src/connector_token.rs` `open_record`,
`keeper`, in the record `connector/<profile id>` of its credential store); the standing status
connection uses `watch_with` (`curvyo-connector-io/src/watch.rs`), which reads the stored token again
at every try and keeps a successor it gets. The "once" rule stays (a successor is made only when none
waits); `Hub::login` and Rotate share one lock so two logins at once never make two. A command that
read the old record milliseconds before a successor was stored and connects after its first use is
refused `PairingRequired` and must be repeated (**Proposal**: accepted, not built around). D1.6:
`jobs.log` keeps `Stopped` for an app's or the terminal's stop (the acceptance tests of `0064` pin the
six columns); who stopped is in `admin.log` (`job-stopped`, client name or `terminal`) and in
`Status.stopped_by` rather than `end=stopped by=` in the result column (**Proposal**). The second
signal is `Stopped: second signal at line <n>`, a job found started at a start is `Interrupted: ended
without a stop near line <n>` (once; the job is listed `interrupt_cause: unclean`, nothing starts).
An owner's `Shutdown{stop_running}` is a Stop by that owner. New wire fields `Status.stopped_by` and
`ListEntry.interrupt_cause` are additive (left out when empty). The console words of ux-notes 22.12
("at line ... for the exit") and the app's end texts (22.6) are D3. D1.8: `job_completes.rs` runs a
266-line laser golden on the virtual GRBL twice per row and compares the received lines from Start
on; each row lasts about 8 s and stays in the default profile. "Enrolment change during a job" has no
d1 code (enrolment is D2c.1), so its row is D2c's; the refusal texts are today's ("A job is running;
shut down with stop_running to stop it first.", "A job is held or running; the configuration is not
changed."), matched on "a job is ... running". Stop on the virtual GRBL is sent from a Pause: its
reset while moving is alarm 3, which ends the job `Stopped` as on a real GRBL but leaves the status
after it as `Alarm`. Criterion 78 over real sockets: `d1_nightly_a_silent_socket_is_cut_after_10_s_*`
(io) and `d1_nightly_the_setup_form_survives_*` (app; the form opens one connection per call, so an
idle page holds none), both nightly; the 100-socket test needs no clock. Criterion 81's app warning
stays D3.4 (UI).

#### d2a Relay protocol 6 and the end-to-end channel

- **D2a.1** `snow` 0.10 behind `curvyo-crypto-core/src/noise.rs` (`Noise_KK_25519_ChaChaPoly_SHA256`,
  prologue, payload `0x01`, entropy passed in); first commit shows `cargo deny check` and the wasm32
  build green, else the hand-written fallback of §d.2.2. Vectors; key swap, replay, reorder and drop
  fail. Criteria 71 (channel), 72 (per-channel keys).
- **D2a.2** Channel layer `curvyo-sync-core/src/channel.rs` (one pure module for both ends):
  reassembly, credit window 4, priority records without credit, 10 s handshake, receive queue limits,
  50 per second with bursts of 200. Criterion 88 (layer).
- **D2a.3** Protocol 6 frames (`ChannelOpen/Msg/Close`, `Serving`, `ChannelIncoming/Data/Ended`,
  `Owner`), pure `relay::Channels` (one `offline` answer for non-member and not connected, per
  connection numbers, limits, `gone`), server routing, nothing of a channel stored; a `Hello` below 6
  to a machine room refused only after a valid proof. Frame goldens. Criterion 70 (server side).
- **D2a.4** `Link{machine}`, a member of a machine-linked room admitted for the owner after the grace,
  `links.json` format 2 (written as 2 only with a machine link), data directory format 5 (marker only;
  fixture 4 opened as 5 byte-identical but the marker; a format 4 binary refuses 5). Criterion 86.
- **D2a.5** Keepalive: Ping every 20 s, a socket silent for 50 s closed, `Peer{left}` to the room;
  the relay's `offline` answer. Criterion 84 (relay; the app's words are D3.4).

**d2a build notes (implementer, 2026-12-23).** Built D2a.1, D2a.2, D2a.3 and D2a.5; **D2a.4 is not
built** (`Link{machine}` is refused `protocol`, no `Owner` is sent, `links.json` stays 1, the data
directory stays 4; criterion 86 open).
- `snow` 0.10.3 with exactly `use-chacha20poly1305`, `use-sha2`, `use-curve25519`: `cargo deny check`
  and the wasm32 check of both core crates green, `Cargo.lock` gains only `snow`. `snow` wipes nothing
  itself; our resolver's wrappers wipe the DH private keys and cipher keys, the rest is listed in
  `docs/technical-debt.md` and security §9.
- **(Proposal)** `Responder::accept` returns `(Transport, msg2)`, not `(Responder, msg2)`: KK has no
  third message, so the responder is ready at once; the connector counts a channel authenticated only
  at the initiator's first transport message (`Credit{0}`, sent by the initiator at once).
- **(Proposal)** The relay speaks 6 (`PROTOCOL_VERSION`), the document session keeps naming 5
  (`PROTOCOL_TAGS`) so that protocol 5 behaviour and criterion 41 are unchanged; every check that meant
  "tagged" now reads `PROTOCOL_TAGS`. `/.well-known` and the TXT `proto` name 6.
- `Link` kind `machine` is byte **3** (adrs.md §d.2.1 says 2, which is `room`); security §11 item 9.
- A channel body over 65,535 bytes decodes, so the relay ends only that channel `too-large`.
- The server ends a channel `rate` when the receiver's outbox refuses a `ChannelData`
  (`hub.rs` `carry_out`), instead of closing the connection.
- Keepalive: `socket.rs` `Keepalive` with the time passed in; the dead socket is dropped at 50 s
  exactly, not at the next ping.
- Open for d2b: criterion 88's "before the first 20 of the flood are read" depends on the connector's
  own read pacing, since the layer drains eagerly within its burst.

#### d2b The connector's outbound link and its sessions

- **D2b.1** `curvyo-connector-io/src/cloud/`: one outbound `wss://` link (rustls, native roots, TLS
  1.3, `check_encrypted` before every dial, exit 2 with criterion 125's text for `ws://` to a LAN
  address), reconnect 1 to 60 s jittered, state words; "cloud only" = loopback `listen` (no
  `CONFIG_FORMAT` change). Criterion 68.
- **D2b.2** Member session in the machine room, channel sessions on the `session` loop, Stop and
  Pause as priority records first, the connector's own pacing of a flood, the eighth channel kept for
  an owner. Criterion 88 (connector), 115 (cloud rows).
- **D2b.3** `Hello.client_name`, the member fingerprint and `via=cloud` in `jobs.log`, `Peer.member`,
  the job ids seen (a replayed start runs nothing). Criteria 72 (replay), 93 (connector side).
- **D2b.4** The sender's plan (`job_send`) moved to `curvyo-connector-core` for host and wasm; through
  the channel the 50 percent cut and the flipped byte refuse and nothing reaches the controller.
  Criterion 113 (cloud, connector side).
- **D2b.5** The cloud half of the matrix with an in-process relay (link cut, relay restart 1012,
  ticket and session expiry, removal, disable, rotation, rate limits, first signal): the stream equals
  the golden run; after a cloud restart the owner reaches `K` without enrolling. Criteria 82
  (connector side), 114 (cloud rows), 116, 118 (cloud, connector side).

**D2a.4 build note (implementer, 2026-12-23).** Built: `Link{machine}` (kind byte 3) links an
unlinked room or a plain `room` link of the ticket's account; a group link, another account's or an
old-space room is `linked-room`; never back to `room`. A current member of a machine-linked room
acts for the link's account without a ticket, after the grace too (`relay/machine_link.rs`,
`owner.rs`). `Owner` goes after `Welcome`, after `LinkDone` and on a name change, only in
machine-linked rooms; the name is empty when the login is off (`Gate.names`). `links.json`
format 2 only while a machine link exists (golden `links_v2_machine.json`); data directory
format 5 by its marker (format 4 golden byte-identical but the marker). Known gap: a
`links_failed` undo does not take back the owners set and the `Owner` frames already sent for a
machine link whose write failed.

**d2b build notes (implementer, 2026-12-23).**
- D2b.1: `curvyo-connector-io/src/cloud/` (`files.rs`, `tls_client.rs`, `link.rs`, `channels.rs`,
  `mod.rs`). The link starts only in configured mode with `link.json` `linked`; `cloud::check`
  runs before anything is bound, so a `ws://` LAN address exits 2 (`curvyo-connector-server`).
  `keyring.bin` and `next-identity.key` are not built (d2c, freshness). State words go to the
  console and `admin.log` (`cloud <state>`); only `deleted` and `removed` are written to
  `link.json`. A certificate error is the word `certificate` and retried with the backoff.
- D2b.2: the pure session is `curvyo-sync-core/src/machine_member/mod.rs` (top-level module, not
  `client/`: it shares no state with `ClientSession`). `session.rs` takes `Socket::{Tls, Channel}`
  (two variants, `session/socket.rs`); a channel's session is `session/channel.rs`. Criterion 88
  is met by priority records going from the link thread straight to `Hub::handle_message`; the
  test floods 500 frames and checks the stop reaches the machine before the app read 20 answers.
- D2b.3: `Hello.client_name`, `Peer.member`, `jobs.log` `TAB via=cloud member=<8 hex>` (the
  starter's member, else the sender's). Job ids seen are in memory only (the last 4,096 that
  arrived whole), not read from `jobs.log` (it has no job ids): **(Proposal)**, deviation from
  adrs.md §d.2.5 recorded in the security document E10. Three connector-core tests that resent the
  same job id after a job ended now send a new id.
- D2b.4: `curvyo-connector-core/src/job_send.rs` `job_messages`; the 50 percent cut and the flipped
  byte through a channel are `cloud_113_…`.
- D2b.5: `curvyo-connector-io/tests/job_completes_cloud.rs` (a file of its own: `job_completes.rs`
  is at 589 lines) with `tests/common/cloud_relay.rs`, the sync-core relay behind a loopback
  `ws://` shell; the enrolled state is a fixture. Rows built: unreachable cloud and the LAN (68),
  relay restart 1012 mid-job with the golden stream and the owner back without enrolling (82, 114,
  116), cut and flipped transfer (113), Stop over a flood (88), replay `Busy`, `via=cloud` and a
  removed member (72, 93, J5; nightly, 14 s). **Not built:** ticket and session expiry, disable,
  rotation, rate limits and first signal through the cloud; these need d2c's owner binding.

#### d2c Enrolment and owners (the spec's d2 check runs at its end)

- **D2c.1** Enrolment: `curvyo-enrol-machine-v1`, `PairContext`, the connector as slot opener,
  machine welcome, machine room genesis with machine record v1 (`lan_spki_sha256`), devices-list
  `machines` map with `profiles`, `curvyoctl enrol --cloud <url> [--replace]` with 22.12's lines; 5
  minutes, 5 wrong tries; `already-enrolled`; refused while a job is held or running. Criteria 67, 89
  (`enrol`). One connector, one machine room (Frage 3fhf A).
- **D2c.2** Roles from the machine room keyring (a group admin is owner), `reconcile` over machine
  rooms, removal closes channels within 60 s and ends member-linked LAN pairings (`Auth.member`), a
  non-member answered byte-identically for enrolled and absent. Criteria 73, 74.
- **D2c.3** Freshness: heads in `Hello` and `Welcome`, `KeyringEntries`, `KeyringBehind`, a start
  from a peer with unknown heads waits, `cloud/keyring.bin` refuses a rollback; withholding test
  relay. Criterion 75.
- **D2c.4** Owner: `Owner` frame only in machine-linked rooms, "owner disabled", `enrol --replace`
  writing the self-removal in the old room, the old devices' "Enrolled elsewhere". Criteria 76, 77.
- **D2c.5** Rotation's cloud half: `cloud/next-identity.key`, `rotation_next`, the first admin device
  rewrites the machine record and the members, `Rotated.identity_next`. Criterion 80 (cloud).
- **D2c.6** Connector states (`deleted`, `owner-disabled`, `cloud-too-old`), "cloud room deleted"
  falls back to the LAN with the job on, the admin room list and admin view "online since" or
  "offline" (`Serving` or link kind), `curvyoctl status` Cloud and Owner rows. Criteria 87, 89 (owner
  and state).
- **D2c.7** The d2 check: a headless client in its own network namespace through a real `S`; the
  hostile-cloud tests (key swap, replay, reorder, drop, withheld removal); the penetration checklist
  of §d.4 against `K` and `S`; markers nowhere on `S`; no cloud entries without a cloud; two accounts
  see nothing of each other. Criteria 90, 91, 94 (connector and `S`).

**d2c build notes, round 3 (implementer, 2026-12-23): stage d2c closed.**
- D2c.5, switch-over: `curvyo-connector-io/tests/rotation_cloud.rs`. After a LAN Rotate the owner's
  app reads `Welcome.cloud.rotation_next`, writes `AddMember{next}` and `RemoveMember{old}`; the
  relay refuses the old identity `removed` (as the connector dials, `since_seq` at its end), the
  link dials as the next identity and its first admission renames `next-identity.key` to
  `identity.key`; a restart then dials as it, and a restart while the rotation waits keeps the
  next identity. The test found no fault in the connector; the test app now ignores relay frames
  of an earlier channel number. The bench moved to `tests/common/cloud_bench.rs`.
- D2c.6, admin "online since": `Relay::connector_presence` (`relay/machine_link.rs`; the time of
  the newest admitted connection's `Serving`, which the connector sends right after its
  `Welcome`) feeds `admin rooms`' CONNECTOR column ("online since <UTC minute>" or "offline") and
  the account room JSON of the admin view (`"connector"`, only for a connector's room).
  **Proposals:** the column is shown only when a connector's room is listed, and it stands after
  ACCOUNT (ux-notes 23.1 predates the ACCOUNT column); `ROOM_ROW_MAX` 256 to 320. **Not built:**
  the admin view's Connector column in the frontend (`RoomImpactTable.tsx`, d3).
- D2b.5's remaining cloud rows: `curvyo-connector-io/tests/job_completes_cloud_d2c.rs`, each with
  the LAN golden's lines: ticket expiry, session end and owner disabled on a cloud that asks for a
  login (the test cloud gains a gate, tickets and the owner app's `Link{machine}`; the connector
  goes `owner-disabled`, the job completes); rotation and switch-over mid-job; the relay's
  channel-open rate ends the app's channel `rate`; a first termination signal
  (`RunningServer::exit_after_job`: the link and the channel stay, `Status.exit_after_job`, a new
  job refused `wrong-state`). About 8 s each, in the pull-request gate.
- D2c.7, the d2 check: `curvyo-connector-server/tests/d2_check_yccg.rs` runs the real
  `curvyo-sync-server` binary (found next to the connector's binary of the workspace test build)
  and the real connector with the fake controller; the headless app of
  `curvyo-connector-io/tests/common/cloud_relay.rs` (`Cloud::external`) enrols with the one-time
  code, opens a channel, sends and starts a job, which completes; `admin rooms` shows the
  connector online. Criterion 94's connector and `S` part as built: a swapped connector key, a
  replayed message 1, a protocol 5 `Hello` to the machine room (`protocol`), unknown and truncated
  relay frames, a channel body of 65,536 bytes (`too-large`), invalid JSON inside the channel and a
  message for a closed channel; neither process crashes, no job starts, a job runs afterwards. Over
  loopback: a client in its own network namespace needs a veth pair, so root. **Not built:**
  that namespace run (manual), criterion 91 (two accounts on one cloud needs the OIDC test
  provider against the binary), the checklist rows a forged or withheld keyring entry and a
  rollback through `S` (built against the in-process relay, `job_completes_cloud.rs`), a reorder
  and drop of transport messages, a relay message beyond 64 MiB, a job beyond 64 MiB, and the
  enrolment rows (second joiner, welcome after expiry, cancelled welcome).

**d2c build notes, round 2 (implementer, 2026-12-23).** Built: the connector's enrolment thread
(`curvyo-connector-io/src/cloud/enrol.rs`, `runtime.rs`; `cloud.new/` renamed to `cloud/` in one
step; link.json `genesis`; the room check at the first admission), `Enrol` refused on a channel
(**Proposal**), `enrol --replace` (rotate, `RemoveMember` of itself via `MachineMember::leave`,
10 s wait, new enrolment), `curvyoctl enrol`, `curvyoctl cloud`, the `Cloud` and `Owner` status
rows (`curvyo-connector-ctl/src/cloud.rs`); `EnrolCheck.app_name` (additive, golden
`enrol_check_named`); machine record v1 (`curvyo-sync-core/src/machine_record.rs`, golden
`machine_record_v1.bin`); the devices list's `machines` map; `reconcile` over machine rooms
(`WorkspaceInput.machine`); the 22.12 console lines (`cloud/words.rs`); `KeyringBehind` on a
channel start and `Welcome.cloud`; a member's start waits for an owner (test
`cloud_73_...`); rotation's cloud half (`next-identity.key`, `Rotated.identity_next`, admins only
while it waits, promotion at the next identity's admission). Tests: `tests/enrol_cloud.rs`,
`curvyo-connector-ctl/tests/ctl_cloud_yccg.rs`, `curvyo-sync-core/tests/machine_record.rs`,
`devices_reconcile_machine.rs`. **Not built**: admin "online since"; the remaining cloud rows of
the job-completes matrix (ticket/session expiry, owner disable, rotation, rate limits, first
signal through the cloud); D2c.7, the d2 check through a real `curvyo-sync-server` process.

**d2c build notes (implementer, 2026-12-23; partial: the pure halves and the connector's keyring).**
- D2c.1, pure half: `PairContext` (`curvyo-pair-v1` or `curvyo-enrol-machine-v1`) in every CPace,
  HKDF, AD and signature input; the connector's hello carries `lan_spki_sha256`; the joiner's
  machine welcome (room ‖ genesis hash). `PairOpener::machine` (the connector opens the slot) and
  `PairJoiner::machine` + `enrol(room, genesis)`, `PairEvent::Enrolled`; five wrong tries lock it
  (`curvyo-sync-core/tests/pairing.rs`). Messages `Enrol{url, replace}`, `CancelEnrol`,
  `EnrolCode`, `EnrolCheck`, `Enrolled`, `EnrolFailed{reason}`, `GetCloud`, `Cloud`,
  `KeyringEntries`, `Hello.keyring_heads`, `Auth.member`, `Welcome.cloud`, `ErrorCode::KeyringBehind`
  with goldens (`curvyo-connector-core/tests/golden_yccg_d2c.rs`). **Not built**: the connector's
  enrolment thread, `curvyoctl enrol` and `--replace`, the machine record v1 and the devices-list
  `machines` map, the job-held refusal.
- D2c.2, partial: `Auth.member` is stored in `clients.json` (`member`); a member the machine room's
  keyring drops (served or handed over) revokes every LAN pairing bound to it and ends its
  channels. **Not built**: `reconcile` over machine rooms, "owner disabled" texts beyond the
  link's state word.
- D2c.3: `MemberKeyring` in `curvyo-sync-core/src/machine_member/keyring.rs`; `cloud/keyring.bin`
  (`keyring_store.rs`, golden `tests/fixtures/cloud/keyring_v1.bin`); the relay's keyring counts
  as complete at the `Pong` that answers the `Ping` sent right after `Serving` (**Proposal**: the
  relay sends no end-of-keyring marker; a `ChannelIncoming` before then is refused `limit` with
  the reason word `starting`, the app opens again); rollback refused; `KeyringEntries` on any path
  applied at once. **Not built**: `KeyringBehind` on a channel start (the code exists), the member
  start waiting for the owner.
- D2c.4 to D2c.6: `admins_only` while a rotation waits exists in `MachineMember`; `GetCloud`
  answers the link's state, room and the owner the cloud named. **Not built**: `next-identity.key`,
  `Rotated.identity_next`, `curvyoctl status` Cloud/Owner rows and `curvyoctl cloud`, the admin
  "online since".
- Closed d2b gap: a failed write of a machine link takes back the owners it gave
  (`relay/gate.rs` `owners_given`, test `a_failed_machine_link_write_takes_back_the_owners_it_gave`).
- Tests over 10 s on the nightly list: `job_completes_cloud::cloud_75_*` (two).
- D2c.7 (the d2 check through a real `S`) is **not built**.

#### d3 The apps: browser and desktop

- **D3.1** `curvyo-editor-wasm/src/wasm_machine_channel.rs`: the machine room session, the record,
  `ChannelEnd`, the connector-core frames, the job plan in wasm; the socket by `openRelaySocket`.
- **D3.2** `frontend/src/lib/connectorTransport.ts` (`host` and `cloud`), `useConnectorLink` and
  `useMachineControls` through it; the LAN path's tests unchanged and green.
- **D3.3** Connectors section, Enrol form, Connector pick, Machines tab in the browser, the path rule
  and path word (LAN when paired and answering within 2 s, else the cloud). Criteria 69, 92.
- **D3.4** States and texts in `curvyo-ui-core::connector_cloud_text` and `connector_enrol_text`
  (22.14): "Connection lost" with the last true state, true state after a reconnect, "Machine
  offline" (nothing queued), "Update the connector" (`CONNECTOR_MIN_VERSION`), "could not be
  verified", the start warning (Frage 1tx9 A), the log and keyring warnings, Rotate's "Must pair
  again". Criteria 71 (app text), 82 (app), 83, 84 (app), 117.
- **D3.5** The job log in the app names the sending device and fingerprint. Criterion 93 (app).
- **D3.6** The marker run over the whole d run (data directory, logs, metrics, admin output, a capture
  of the proxy hop). Criterion 70 (whole run).
- **D3.7** Through the real browser build: the whole disturbance list, the browser's 50 percent cut
  and changed byte, the penetration checklist's browser part. Criteria 94 (browser), 113 (cloud path),
  114 (whole list), 118 (cloud path).
- **D3.8** One machine per connector listed, enrolled and revoked under the one enrolment. Criterion
  85 waits for Frage 3fhf (default A built: the tester checks exactly one listed machine).
- **D3.9** `docs/guides/connector.md`: enrolment, "cloud only", states, rotation, log verification,
  signals and the systemd values, what the cloud server can and cannot see. Criterion 95.

**d3 build notes (implementer, 2026-12-23).**
- D3.1: `curvyo-editor-wasm/src/machine_room/` (`MachineRoom`: the session, the record admitted
  only when Admin-signed, the channel as Noise initiator, `RecordStored` on the record's `Ack`),
  `machine_enrol.rs` (`MachineEnrol`: join, compare, Pair founds the room, welcome after the
  stored record), `machine_job.rs`, `wasm_machine_channel.rs`; tests `machine_room_tests.rs`
  (67, 69, 71, 84, 93) and `machine_enrol_tests.rs` (criterion 94's enrolment rows: a second
  joiner, a cancelled enrolment's welcome, a welcome after the slot expired).
- D3.2: `frontend/src/lib/connectorTransport.ts` (`routingHost` routes by `profileId`; the cloud
  transport answers the host's commands in their own shapes; `choosePath`, `sameConnector`),
  `cloudChannel.ts`, `cloudConnectors.ts`; the link store and the machine controls call
  `connectorHost` (`hooks/useLinkEntry.ts`); the LAN tests are unchanged and green.
- D3.3, D3.8: the devices list's `machines` map through `device_group_machines.rs` and
  `wasm_devices_machines.rs` (one profile bound once, Frage 3fhf A); `ConnectorsSection.tsx`
  (rows, line 2 words, Enrol form), `ConnectorPick.tsx` in the Connection group (a cloud-bound
  machine hides its address and program rows); `useConnectors`, `useEnrol` live in
  `PropertiesPanel` so the footer routes on every tab.
- D3.4: `curvyo-ui-core/src/connector_cloud_text.rs`, `connector_enrol_text.rs`, wasm
  `wasm_connector_cloud_text.rs`; `CONNECTOR_MIN_VERSION` and `version_at_least` in
  `curvyo-connector-core/src/cloud.rs`.
- D3.5: the connector names a cloud sender `Name (K3QF)`; the app shows it as `sent_by` and reads
  its own as "this app" (`cloud_channel_yccg.test.ts`).
- Admin view: `RoomImpactTable.tsx` Connector column (`connector_seen_text`).
- D3.9: `docs/guides/connector-service-linux.md` "The cloud link" (the app's side, what the cloud
  sees); the security document's "The apps' side of a machine room".
- Path word and start warning (22.6, Frage 1tx9 default A): `frontend/src/lib/cloudFooter.ts`
  (`footerPathKey`, `createStartWarnings`), `MachineToolbar.tsx` arms Start once per session and
  room, `SendToMachine.tsx` arms Send and start; a cloud-bound machine sends without an address
  (`Session::set_cloud_bound`, `send_tests.rs`). Tests `cloud_footer_yccg.test.ts`.
- Rotate (22.9, criterion 80): LAN `curvyo-app/src/connector_rotate.rs` (`connector_rotate_tests.rs`),
  cloud `connectorRotate.ts`; the owner's switch-over `machine_room/rotation.rs`
  (`move_connector`) on `Welcome.cloud.rotation_next` in `cloudChannel.ts`.
- Log and keyring warnings (22.10, criteria 75, 81 to 84 app side): `log_chain::continues`,
  `seen_at_text`, `wasm_connector_log.rs`, `connectorLogHeads.ts`, `connectorRowState.ts`;
  the transport repeats a start once after `KeyringBehind`, refuses job and start to an old
  connector, and opens a lost watched channel again every 5 s (`connector_transport_yccg.test.ts`).
- Pick and trust block (22.5): "Enrol a connector..." in `ConnectorPick.tsx` (`enrolBind.ts`,
  `EnrolContext.ts`), the cloud-bound Connector group in the browser with Connector, Belongs to,
  This app, Path, Key and no Pair, Forget or setup; the Path row on a LAN trust block of an
  enrolled connector.
- Penetration rows against real `S` and `K` (criteria 75, 94): `curvyo-connector-server/tests/
  d3_keyring_check_yccg.rs` (forged entry, withheld entry, rollback by restarting `S` on a saved
  data directory). The forged entry's member is never welcomed by `S`; the check waits 3 s.
- **Proposals:** `sameConnector` compares the LAN pairing's 16-byte fingerprint with the record's
  hash prefix and chooses only the path; a cloud-bound machine without an address reads
  `cloud:<room>` as its link address internally; refusals `login-required` and unknown words read
  as "Connection lost"; log heads in localStorage `curvyo.connector-log-heads`; the keyring retry
  after 1 s and the row's "waits" line after 5 s (D14); the start warning counts per page session.
- **Not built:** criterion 91 with two OIDC accounts on one cloud (the in-process sync-server
  test), the D3.6 marker run, the D3.7 browser disturbance list (a browser run, UX agent).

#### e1 Settings, logs, metrics, budget

- **E1.1** `curvyo-sync-server/src/log.rs`: `key=value` lines with `time`, `level`, `event`;
  `log_level` (unknown level refused naming the key); room ids at `debug` only, no client address.
  Criterion 99.
- **E1.2** Every process setting by file and environment (`log_level`, `metrics.listen`,
  `metrics.token_file` new), secrets by path, the guide's key table checked against `--help` and an
  empty start. Criterion 100.
- **E1.3** `metrics.rs`: off by default, token, the seven families with fixed label words, no id.
  Criterion 98.
- **E1.4** Budget test (100 idle devices on 10 rooms, 256 MB, 5 percent of one core over 10 minutes,
  process CPU time over all threads from `/proc`), nightly. Criterion 104. Criterion 105 is already
  true on `main` (`curvyo-sync-server/tests/binary.rs`), confirmed by the tester.

**d3 leftovers build notes (implementer, 2026-12-23).**
- Criterion 91: `curvyo-sync-server/tests/acceptance_yccg_d_accounts_apart.rs`, in process (a real
  server on a loopback port, the OpenID test provider, connectors and apps as raw protocol 6
  connections): Bob's app and Bob's connector, with Bob's tickets, are refused `not-a-member` in
  Alice's machine room exactly as in a room that does not exist; a channel from Bob's room to
  Alice's connector ends `offline` exactly as one to a member that never connected, and Alice's
  connector is offered nothing; each connector hears only its own owner's name (`Owner`); each
  account counts one room (`/api/account`). The control: Alice's app reaches her connector.
- D3.6 marker run: `curvyo-connector-server/tests/d3_marker_run_yccg.rs` (real `S` and `K`, a TCP
  hop in front of `S` that copies every byte both ways and unmasks the WebSocket frames). The
  marker in the job's name and G-code is in none of: the data directory, `S`'s stdout, `admin
  rooms`, `settings`, `accounts`, `identities`, the frames; the controls: `K`'s `jobs.log` holds
  it, and the parser finds the room id that `Hello` carries in clear. `D2::start_via` puts the hop
  in front of `S`. **Not covered:** a metrics scrape in this run (the `S` of the d2 check starts
  without a config file); criterion 108's test (E3.5) is to add it.

#### e1 build notes (implementer, 2026-12-23)

- E1.1 (criterion 99): `log.rs` writes `time=<RFC 3339 UTC, whole seconds> level=<word>
  event=<word>` and the fields; every former line keeps its sentence as `msg` (**Proposal**: the
  operator texts of ux-notes 23.2 stay word for word inside `msg`; the `curvyo-sync-server: `
  prefix of ux-notes 15.11 is gone). `Level` (`error`, `warn`, `info` default, `debug`),
  `log_level` by file and `CURVYO_SYNC_LOG_LEVEL`, another word refused naming the key. `debug`
  only: `event=room-deleted room=<8 hex>` and a failed write's full error with its path; above it a
  failed write says its cause without the path (`StoreError::cause`). A start line that begins
  "warning: " is logged at `warn`. Test `tests/acceptance_yccg_e1_logs.rs` (four levels, the same
  run, line counts rising, the room id only at `debug`, no name, subject, client secret, cookie,
  ticket, state or forwarded address at any level; the audit log keeps the address).
- Existing tests changed by E1.1, only in how they read a line: the listen address is read from
  `event=listening address=` (seven sync-server test files, two connector-server files, five
  `frontend/tests/browser/*.cjs`), exact line checks compare the `msg` (`binary.rs`,
  `relay_socket.rs`, `accounts_socket.rs`, `announce_socket.rs`, `acceptance_yccg_b1_tokens.rs`,
  the `listen_addr` of `b1_tester` and `b2a_tester`); `config_tests` and `a1_tester_start::c100`
  checked that `log_level` was unknown, they now check an unknown level is refused naming the
  key; `support/oidc_cloud.rs` does not wait for the provider lines below `info`.
- E1.2 (criterion 100): `[metrics]` `listen` and `token_file` (`config_metrics.rs`; one without the
  other refused; the token 16 to 4096 bytes, read from its file, `MetricsToken` never printed);
  `--help` prints every key with its variable and default (`config::settings_table`, `help`); a
  unit test holds the guide's settings table (now with an Environment column), `--help` and the
  keys the parser knows to one list and checks an empty start's defaults; an instance setting in
  the file is refused "set this in the admin view". Tests `config_tests.rs`,
  `tests/acceptance_yccg_e1_settings.rs` (`--help` of the binary; `/proc/<pid>/cmdline` and
  `environ` of a started server hold neither the client secret nor the metrics token).
  **Open:** criterion 100 reads "and so are the trust roots"; `[[oidc]]` and `[[admin]]` stay file
  only (ADR k68q note 2026-12-14 decision 2), no variable is built for them.
- E1.3 (criterion 98): `metrics.rs`, its own listener (`Server::metrics_addr`), bearer token in
  constant time, 401 without a body; the seven families with the fixed words of the guide's table;
  counters are atomics (`Counters`) the hub adds to for every `Refused` and `Nack` it sends and the
  accounts task for every sign-in audit event (**Proposal**: adrs.md §e.3 says plain `u64`s in the
  hub; the sign-ins are counted in the accounts task, so the counters are shared atomics), gauges
  through `ToHub::Metrics`. Login results **(Proposal)**: `ok` a browser or app sign-in,
  `provider-error` the provider's error or a refused code exchange, `refused` every other failure
  and a filter refusal. Test `tests/acceptance_yccg_e1_metrics.rs` (off by default; 401 without,
  with a wrong and with a cut token; the families in order; one rate refusal, one full room, one
  sign-in and one failed callback each count one; no name, subject, room id, address or token in a
  scrape; `0.0.0.0:0` starts without a warning).
- E1.4 (criterion 104): `tests/server_idle_budget.rs` in the new `budget` test binary (nightly by
  its name, and a line in the release budget job of `ci.yml`): the server binary as a child, 100
  devices on 10 rooms pinging every 20 s, `utime + stime` of `/proc/<pid>/stat` over the window and
  `VmRSS`; window 600 s, `CURVYO_BUDGET_WINDOW_S` shortens it for a local look (**Proposal**). A
  60 s run here (debug, amd64): 0.14 s CPU, 0.23 percent of one core, 27 MB.

#### e2 Backup, restore, crash

- **E2.1** `curvyo-sync-server admin backup <empty directory>` (consistent cut, marker last, `0700`
  and `0600`, refuses a non-empty directory and one inside the data directory), the client rule after
  a restore, the nightly restore test (20 rooms under writes, three clients, every document compared).
  Criterion 101.
- **E2.2** SIGKILL at ten random points under 5 writers: every acknowledged write present, the start
  line when torn tails were cut. Criterion 102. Criterion 103 is already true since PR #749 (the
  tester re-runs its points once).

#### e2 build notes (implementer, 2026-12-24)

- Block 0 of the e leftovers (criterion 100, lead's **Proposal**: the criterion wins over ADR k68q
  decision 2's "file only"): `CURVYO_SYNC_OIDC_<n>_<KEY>` (n 1 to 16) and
  `CURVYO_SYNC_ADMIN_<n>_<KEY>` (n 1 to 64), `scopes` comma-separated, secrets still only as
  `client_secret_file`; entries given in the environment replace the file's list of that table
  (`config_accounts.rs` `RawTables::with_env`). The settings table, `--help` and the guide list
  `oidc.<n>.<key>` and `admin.<n>.<key>`; ADR k68q decision 2 has a dated amendment. Existing test
  changed: `the_tables_must_be_lists_of_tables_and_have_no_environment_form` became
  `the_tables_must_be_lists_of_tables` (a variable without an entry number still reads nothing);
  new `the_trust_roots_by_the_environment` (environment once, file once, both, two refusals).
- E2.1 (criterion 101): `curvyo-sync-server admin backup <empty directory>`. The hub takes the cut
  (`ToHub::BackupCut`, `hub_admin.rs` `backup_cut`): hard links of every copied file in
  `backup-cut.<n>/` inside the data directory and the good lengths of `keyring.log` and `log`
  (`Store::good_lengths`); the copy runs off the hub (`data_backup.rs` `write`): `backup-unfinished`
  first, files `0600`, directories `0700`, each synced, the marker last, the flag removed. A
  directory with the flag and no marker is refused at start (`DataDirError::UnfinishedBackup`);
  leftover cuts are removed under the lock. **Proposals:** hard links instead of open files (no
  file-descriptor limit for many rooms; the store never changes a byte below a good length);
  `accounts/audit.log` cut after its last whole line; the refusal text for a target inside the
  data directory ("... is inside the data directory. Choose a directory outside it."); the backup
  request is the one admin request with two reply lines (`started`, `written`); a server stopping
  abandons a running copy between two files (e.9). Client rule after a restore
  (`curvyo-sync-core/src/client/restore.rs`): a `Welcome` head below the room cursor (all mode) or
  a stream cursor puts every cursor back to the head and asks for `snapshot_everything` (the
  rotation's whole snapshot, or one per stream held whole in subset mode) at the end of the
  catch-up; keyring entries the relay lacks already go out (`resend_unconfirmed`). Tests:
  `sim_restore.rs`, `sim_restore_subset.rs` (each fails without the rule), `data_backup_tests.rs`,
  `data_dir.rs` `an_unfinished_backup_is_refused`, `admin_backup.rs` tests,
  `tests/acceptance_yccg_e2_backup.rs` (2 rooms in the gate, 2 s; 20 rooms of three devices under
  writes nightly, 18 s: texts, modes, refusals, every document equal after the restore, a joiner
  after the restore reads everything). **Not covered:** a device paired after the backup must be
  added again (the guide says so); the "record no returning device holds is lost" check is the
  tester's.

- E2.2 (criterion 102): the startup scan reports whether it cut a torn tail per room
  (`room_scan.rs` `Scanned`, `Store::cut_rooms`) and the start prints UX notes 23.2's line
  (`server.rs` `cut_line`; "1 room" in the singular, **Proposal**). Test
  `tests/acceptance_yccg_e2_crash.rs`: the binary, five writers in five rooms (each at most four
  writes in flight), SIGKILL at a random count of acknowledgements (seed printed), a restart on the
  same directory and port, a member reading each room from its start holds every acknowledged
  sequence (as a record or under a snapshot); two points in the gate (1.5 s), ten nightly (11 s);
  the torn-tail line by a crafted tail on the binary (one line, no room id, none at the next start)
  and `store_tests.rs`. Ten real kills here cut no torn tail (the window between an append and its
  sync is short); the line is tested by the crafted tail. Criterion 103 not re-run here (tester).

#### e3 Image, compose, guides, the whole-feature check

- **E3.1** `release.yml` job `cloud-image`: amd64 and arm64, copy-only `Dockerfile`, SBOM and
  provenance, `/licenses/`, health check; dry run on the PR; nothing pushed while the advisory stands
  (Frage qa5n A, the archive attached to the run). Criterion 96.
- **E3.2** The compose example names the published image; the W5 harness runs it. Criterion 97.
- **E3.3** `sync-server.md` split into the LAN, account, connector and operations guides, every H2
  in one file, no link broken; every command run once by the tester. Criterion 106.
- **E3.4** Licence and dependency review (`snow` the one new package; RUSTSEC-2023-0071 the one
  exception) in the PR text; `cargo deny check` green. Criterion 107.
- **E3.5** The "operator can and cannot see" test over the whole feature (d and e). Criterion 108.
- **E3.6** The pointer walk of the security document and Appendix A for the final code. Criteria 120
  to 123 (final check).

#### e3 build notes (implementer, 2026-12-24)

- E3.1 (criterion 96): `scripts/cloud-image-context.sh <arch>...` writes `target/cloud-image/`
  (`amd64/`, `arm64/` binaries by `cargo zigbuild`, `web/`, `licenses/LICENSE`,
  `licenses/THIRD-PARTY.tsv` from `cargo deny list -f tsv` after `cargo deny check`, `data/`); the
  `Dockerfile` copies only (`${TARGETARCH}/curvyo-sync-server`, **Proposal**: the context is
  `target/cloud-image/` instead of the ADR's `dist/`, so nothing new is ignored by git), with
  `HEALTHCHECK` and no listen address. `release.yml` job `cloud-image`: blockers first (their result
  decides, the job does not fail on them), web app, context for both arches, buildx with
  `sbom: true` and `provenance: mode=max`, tags `<version>` and `<major>.<minor>`; push only on a
  tag with no blocker, otherwise the OCI archive as an artifact (Frage qa5n A); a pull request
  touching the server, its cores, the script or the workflow runs it as a dry run (the `bundle`
  job is skipped there). New CI actions: `docker/setup-qemu-action@v3`, `setup-buildx-action@v3`,
  `login-action@v3`, `build-push-action@v6`, `mlugg/setup-zig@v2`. `proxy-examples.yml` builds the
  image from the same Dockerfile (amd64, `CLOUD_IMAGE_CARGO="cargo build"` with musl-tools) and
  checks user `65532:65532`, the health check in `docker inspect`, `healthy` with `--read-only`,
  a start on a directory outside `/data` refused, `unhealthy` after `/data` is made `0500 root`.
  **Not run here:** no Docker on this machine; both YAML files parse (`yaml.safe_load`), the
  script passes `bash -n`, and its licence step (`cargo deny list`, 355 crates) ran.
- E3.2 (criterion 97): the compose files name `ghcr.io/curvyo/curvyo-sync-server:0.1`; the Caddy
  one adds `CURVYO_SYNC_CONFIG`, `compose/config.toml` read-only at `/etc/curvyo-cloud/config.toml`
  (provider and admin commented together, **Proposal**: an admin needs its provider), the client
  secret as compose secret, ports 80 and 443, volume `cloud-data`. Gate test
  `proxy_examples.rs` (the tag follows `CARGO_PKG_VERSION`; the settings file is accepted as it
  stands and uncommented); workflow job `compose` starts it under the published name, runs the
  healthcheck in the container and the W5 harness through Caddy. **Not built:** the sign-in of
  the named admin with a test provider in that job (no test provider runs in CI yet).
- E3.3 (criterion 106): `sync-server.md` (LAN, proxy, discovery, web app, static binary, check),
  `cloud-accounts.md` (the six account sections of Settings, one level up), `connector.md` (the
  connector guide's "The cloud link", which keeps a pointer there, plus links to signals, log
  verify, rotation), `cloud-operations.md` (image, compose, Kubernetes, "Upgrade and downgrade"
  over the data directory section, Settings table, data and backup, quotas, deletion, a new
  hardening checklist, the operator table). Every H2 of the old file is in one file; anchors
  checked by a slug walk (no link to a moved anchor left). Existing tests changed: `config_tests.rs`
  reads the table from `cloud-operations.md`; `binary.rs`, `acceptance_yccg_b1_tester.rs` and
  `acceptance_yccg_a4_tester.rs` read the four guides (their text moved, not changed).
- E3.4 (criterion 107): against `main`, `Cargo.lock` adds exactly one package, `snow` 0.10.3
  (Apache-2.0 OR MIT; ADR names it, d.2.2); `deny.toml` and `audit.yml` ignores unchanged, the
  one exception of the epic stays RUSTSEC-2023-0071 (`rsa` 0.9 via `openidconnect`, ADR k68q
  decision 8, re-check when `openidconnect` resolves to `rsa` >= 0.10). `cargo deny check`:
  advisories, bans, licenses, sources ok. CI tools only: `cargo-zigbuild`, Zig, `docker buildx`.
- E3.5 (criterion 108): the marker run's `S` starts with its metrics endpoint
  (`d2_check_yccg.rs` `sync_server`); after the job the scrape and `S`'s log at `info` hold
  neither the marker, the room id nor the connector's name. **Not built:** the table-driven
  `operator_sees.rs` of adrs.md §e.11 (accounts, workspaces, thumbnails, Recent and a machine room
  in one run, each hit matched against the guide's table rows).
- E3.6: pointer walk of the security document (every backticked repository path and every
  `` `file.rs` `symbol` `` pair resolved by script): one stale test path fixed (31d row), the
  going-back pointer moved to `cloud-operations.md`; Appendix A passes `check_docs.py`.

#### Coverage of slices d and e

Each criterion, or each named part of one, is in exactly one task. 67 D2c.1; 68 D2b.1; 69 D3.3; 70
server side D2a.3, whole run D3.6; 71 channel D2a.1, app text D3.4; 72 keys D2a.1, replay D2b.3; 73
and 74 D2c.2; 75 D2c.3; 76 and 77 D2c.4; 78 D1.1; 79 D1.2; 80 (i) to (iv) D1.3, (v) LAN D1.4, cloud
D2c.5; 81 connector D1.5 (the app's warning is D3.4's text); 82 connector D2b.5, app D3.4; 83 D3.4;
84 relay D2a.5, app D3.4; 85 waits for Frage 3fhf (D3.8 builds default A); 86 D2a.4; 87 D2c.6; 88
layer D2a.2, connector D2b.2; 89 `rotate` D1.4, `log verify` D1.5, `enrol` D2c.1, owner and state
D2c.6; 90, 91 D2c.7; 92 D3.3; 93 connector D2b.3, app D3.5; 94 connector and `S` D2c.7, browser
D3.7; 95 D3.9; 113 LAN D1.8, cloud connector side D2b.4, cloud path D3.7; 114 LAN rows D1.8, cloud
rows D2b.5, whole list D3.7; 115 LAN D1.8, cloud D2b.2; 116 D2b.5; 117 D3.4;
118 LAN D1.8, cloud connector side D2b.5, cloud path D3.7; 119 D1.6; 124 D1.7 ((c) manual M-SYS); 132
D1.9; 96 E3.1; 97 E3.2; 98 E1.3; 99 E1.1; 100 E1.2; 101 E2.1; 102 E2.2; 103 already true on `main`,
confirmed by the tester; 104 E1.4; 105 already true on `main`, confirmed by the tester; 106 E3.3; 107
E3.4; 108 E3.5; 120 to 123 every stage's docs task, final check E3.6.

## Duties per slice (CLAUDE.md §5 and §7; the security document column is criterion 123)

| PR | `*-core` wasm32 | Dependencies and crates | Formats and goldens | Security document sections (Planned to Built) | Docs and debt |
|---|---|---|---|---|---|
| a0 | `sync-core` checked after R1 | none | none (stored address fields stay strings; a golden only if R5 finds a version change); the three stored-address fixtures kept as migration fixtures | §12.2 bullets, §12.4 rows 1 to 5, 7, 30, Appendix A (`NOT_ENCRYPTED_TEXT`, `DEFAULT_LISTEN`, CSP sources), §11 notes 1 to 4 (X0) | guide upgrade section, ADR 0031 and 0070 notes, specs `0092` and `0096` notes, the constants check |
| a1 | `sync-core` checked after A1, A5, A6 | none | `curvyo-data.toml` format 1 with a fixture of the current binary (nothing rewritten); frame goldens | E4, E7 (marker, lock), §5.1, Appendix A (`PROTOCOL_VERSION`, `RECORD_HEAD`, limits), §11 entry 5 | guide first part, deploy-demo sentence, three debt entries |
| a2 | n/a | none | well-known body golden | C17, §6 proxy rows, §8 proxy rows, §12.4 rows 6, 8, 10 | guide proxy section, proxy example files, debt "plain hop" |
| a3 | n/a (`-io`) | `curvyo-dnssd-io` (deny exception, ci edges, Renovate) | none | §12.4 row 23 (X2 as built) | guide discovery; `design-system.md` |
| a4 | `sync-core`, `account-core` first build | `curvyo-account-core` | `accounts.json` v1 golden; `Usage`, `DeleteRoom`, `Refused{deleted}` goldens | `curvyo-delete-room-v1`, tombstones, E7 | guide quota and admin; debt closes |
| b1 | `account-core` in the wasm32 matrix and ban list | `openidconnect` and its delta; `deny.toml` ignore; `check_release_blockers.py` | `accounts.json`, `sessions.json`, data directory format 3 | C16, P2, P4, P5, §7, E7 account files, §6, §8, §12.4 row 27 | guide accounts; ADR 0007, 0004 notes; R-SYS-012; two debt entries |
| b2 | `sync-core` | none | `Ticket`, `Link` goldens | P3, links, §6 | ADR zway, 0031 notes; debt closes |
| b3 | n/a | none (`ureq` locked) | none | app session in §3, §12.4 row 28 | account guide |
| b4 | `crypto-core`, `document-core`, `sync-core` | none | recovery vectors; `BackupLink` golden; devices-list `recovery` | P1, recovery labels, `curvyo-backup-link-v1` | debt "key recovery" rewritten |
| c | `document-core` (`devices_list_recent`, list `thumb`), `sync-core` | no new crate; `sync-core` gains the edge `sha2` (a workspace dependency already in its tree through `crypto-core`) for the stream tag | `frames_v5_tags.bin`, tag vectors, data directories `data-dir-format-3/` (opened as 4, byte-identical but the marker) and `data-dir-format-4-tagged/`, the devices list golden with Recent, the list golden with `thumb` | `curvyo-stream-tag-v1`, E1 inner header note, thumbnail blob plaintext, E7 final layout (format 4), §6 what the relay learns, Recent history (Frage enr4) | `deploy-demo.md`; specs `0051`, `0001` sentences; guide format 4 and downgrade commands |
| d | `crypto-core::channel`, `sync-core` | none (`rustls-native-certs` and `connector-io` to `sync-core` are new edges) | `clients.json` 3, log chain v1, `links.json` 2, data directory 5, `cloud/link.json` 1, machine record 1, protocol 6 frames, Noise vectors (connector `CONFIG_FORMAT` unchanged) | C15, P6, P7, K14, K17, E10, §12.4 rows 16, 18, 19 and X4 | `connector.md` (signals, systemd values), README and `connector-service-linux.md` (`grbl-tcp` warning); ADR 0070, 0035 notes; debt "SIGKILL, power loss and a forced shutdown cut a running job" |
| e | n/a | `cargo-zigbuild` (CI tool) | none | final walk of every pointer (121), §12 rows 9, 10 | four guides, compose and manifests |

Every PR text follows CLAUDE.md §4 and §8: "What changes in the demo" first, the Review guide with the
central `.rs` files, every dependency with licence and reason, every docs, spec and ADR change **and
the changed sections of the security document**, the `format_version` change, how to try it, and the
Origin line.

## Criteria coverage

Every criterion is in at least one task: 1 R7, A8, A9, A10, R9; 2 W1 to W6, W4a, W4b; 3 W1 to W3, W6; 4
W2, B1.2, B1.4, W4b, W7; 5 N2 to N5; 6 A10, N5, R3, R9; 7 W3, W6; 8 A5, A9, A10, W1; 9 A5, A6, A9, A10; 10
A1 to A3, A5, A6, A10; 11 Q1, Q2, Q5; 12 Q3 to Q5; 13 Q4; 14 A4, A10, B1.0; 15 A10, W6; 16 A6, Q5; 17 R8,
A11, W7, Q6; 21 B2.1, B2.3, B2.5; 22 B1.1, B1.3, B1.6, B1.7; 23 B1.1, B1.6; 24 B1.1, B1.5, B1.6; 25 B1.3,
B1.6; 26 B1.1, B1.4; 27 B1.1, B1.4, B1.6; 28 B2.3, B2.7; 29 B2.1 to B2.3, B2.6; 30 B2.4, B2.6; 31 B4.1,
B4.2, B4.4; 32 B4.4; 33 B4.2, B4.3; 34 B2.1, B2.5, B4.2; 35, 36 B2.3, B2.5, B2.6; 37 B1.4, B2.2, B2.3; 38
B1.1, B1.4; 39 B1.4; 40 B3.1 to B3.3; 41 B2.1, B2.6, C2.6; 42 B2.6; 43 B1.8, B2.7, B3.3; 44 C1.2; 45 C1.1, C1.3,
C3.3; 46 C2.3; 47 C2.1, C2.2; 48 C2.3; 49, 50 C3.1 to C3.3; 51 C1.4; 52, 53 C2.4; 54 C2.5, C3.3; 55 C2.1, C2.5;
56 C1.1, C2.1; 57, 58 C1.4; 59 C3.4; 60 C1.4; 61 C1.3, C3.3; 62 C1.3; 63 C1.4, C3.2; 64, 65 C2.3; 66 C1.3;
67 to 108 and 113 to 119, 124: see "Coverage of slices d and e" above; 109 A7, A9, A10, W4a, W4b, W5; 110 B1.2, B2.3; 111 B1.1, B1.2, B1.5; 112 A10, B1.2, B1.6; **125 R1, R2, R3, R4, R9, D2d (connector)**; **126
R2, R4, R5, R6 (CSP as a second fence), R9**; **127 R1, R4, R9**; **128 R2, R5, R9**; **129 R7, A8, A10, E2a,
R9**; **130 N2, N5**; **131 R6, R4 (fallback), R9**; **132 D1.9**; **133 C1b.2 to C1b.9**; 120 X2, R8, R10, A11 and every PR's
document sections; 121 E3e and each PR's tester pass over its changed sections; 122 X1; 123 the duties
table and the Review guide rule (R10 first). Criteria 18, 19, 20 are withdrawn and 27's old text is
replaced (B1.1, B1.4); no old password task exists. Criteria placed only in part, or that I cannot
place as written, are in the open points (1, 2, 3, 5, 8, 9).

## What dropped out of the first version

Step 0 (TLS spike S1 to S3); old A9 `tls.rs`, the local authority, `tokio-rustls` (not returning: Frage 4vp1 B declined), the 308 redirect,
`GET /ca.crt`, the fingerprint printout, the TLS source budgets before the handshake; old B3, B4
(probe, pin, webview trust per operating system; the three webview rows); the `pin` in the app's
server record and its format change; old B1.1 password policy, the SecLists list, Argon2id, PHC
read-back, setup, invitation and reset codes, the hash-call counting, the throttle by user; old B1.2
hash concurrency; old B1.3 setup code printed at start, login and reset routes; old B1.4 `reset-password`
and the forgotten-password recovery; the first-run admin; the "break glass" local admin; hand-written
relying party tasks (B2.1 pure JWS, RS256 and ES256 with `ring`, a hand-made JWKS parser) replaced
by the crate and our nine items; `docs` trust procedure per operating system, Firefox and Chrome
profile; `local-ca` and `files` modes. New: `forwarded.rs`, `public_url`, cookie and HSTS rules, the
four proxy examples with a harness, the constants check, the security document duties, the job
completion matrix, the release guard.

Gone with Frage eypw A and the transport rule (2026-12-09): the whole "If Frage eypw is answered B"
section and a2b as a certificate-authority PR; a1's demo of two desktops syncing over a plain LAN
`ws://`; a2's plain-LAN-browser case ("needs https" at `http://<LAN address>`: the server is not
reachable there any more); a3's plain-link notice and the `/.well-known` read over plain HTTP; D2d's
"link to the cloud is not encrypted" line and `ws://` to a LAN cloud; the bridge-network compose file;
open points 6 (criterion 14 versus a rewrite: a1 writes a marker only) and 7 (`/.well-known` and
`login` vocabulary: aligned in the ADRs); D1h as a test that "cannot pass".

## Open points for the lead, architect and product owner

1. **(Closed 2026-12-14, architect.)** Criterion 34's warning cannot name makers or workspaces: the
   product owner reworded criterion 34 to the dated note of 2026-12-09 in `adrs.md`; B2.5 builds it as
   `GET /api/admin/rooms` (ADR k68q note 2026-12-14, b2).
2. **Criterion 118 lists "credentials rotation" as refused during a job; ADR m3wr J12 and criterion 114
   allow it.** The tests follow 114 and J12; if the spec keeps the word after the PO's pass, stop and
   report.
3. **Criterion 107 says "exactly one documented exception".** `deny.toml` already ignores six
   advisories; I read it as "exactly one new exception, RUSTSEC-2023-0071". Reword.
4. **(Closed 2026-12-17, architect's c1 pass.)** Can a fresh browser found its own device group?
   Criterion 44's browser is in a group already (unlocked or paired) and starts only a workspace room
   by the switch-on path; a browser founds a group only at Start over. A browser-only first start is
   Frage r6cn (default B, nothing built).
5. **Criterion 113's "parses within the machine's limits"** goes beyond today's checks (D1f verifies,
   adds only if the words stay).
6. **A message of exactly 64 MiB** (49wc decision 8's tester run) is refused by design
   (`MAX_MESSAGE_LEN` includes the frame head); W5 uses the largest accepted size.
7. **(Closed 2026-12-13, architect.)** Instance settings before accounts: `curvyo-account-core` in a4
   with only settings and the `accounts.json` codec; the file is data format 2's (ADRs 1zr0, k68q,
   rz9m notes of 2026-12-13).
8. **(Closed 2026-12-09, architect.)** `tombstones/` is data format 2, raised in a4 by Q3; accounts
   are 3 (B1.0), tags 4 (C2.1); ADR rz9m decision 1, `adrs.md` dated note. No task order changes. One
   follow-up outside the plan: the specification's criterion 103 says "data format 3" and needs
   "format 4" (product owner). The number stays so the others keep theirs.
9. **(Gone.)** The `plain_network` question for a loopback `grbl-tcp` host fell away with Frage xznn's
   answer (2026-12-09): there is no key. The number stays so the others keep theirs.
10. **Tester-written suites change.** R3 edits only the address string in about ten
    `acceptance_*_tester.rs` files because the spec itself changed; the playbook forbids changing tests to
    make them pass, so the lead must agree first.
11. **Not buildable or not runnable here:** the proxy runs and the Kubernetes sidecar with cert-manager
    (no `docker`, `nginx`, `caddy`, `traefik`, `kind`); a packet capture for 125 and 126 (no `tcpdump`;
    test seams instead); WebView2 and WKWebView for 131 (only WebKitGTK runs here); the Debian and
    Raspberry Pi OS systemd values for 124 c (M-SYS); the OpenID Foundation suite,
    Keycloak and Authentik; arm64 and the Pi 4 figure; Windows and macOS discovery; a second computer for
    a browser. Frage 4vp1, xznn and X2 are answered (none open).
12. **Risks:** the A1 to A3 rewrite of the relay's room storage (net: the existing tests plus the restore
    property); a0 cuts today's LAN relay users off until they have a proxy (upgrade note, PR text first
    line) and R6's CSP may be dropped if a webview does not honour a wildcard port; protocol 4 fallback
    for old servers (A6); our nine OpenID items and the crate's key filter (G-SEC b1); recovery derivation
    and Noise `KK` (G-SEC b4, d2); a proxy on loopback makes every client one address unless
    `trusted_proxies` is set (A8's Proposal warning); memory and CPU on a Pi (E2d); one browser at a time
    and no browser during builds (RAM); the `openidconnect` release block (no release until the `rsa`
    ignore can go).

**a4 build notes, UX review fixes (implementer, 2026-12-13).** Frontend: the deleted alert no longer
takes the focus; "Deleting..." takes it when the confirm unmounts and Try again after a failure; the
confirm's two buttons are 118 px; a deletion that arrives after the time-out is the other devices'
path (`askedHere` in `lib/serverDelete.ts`: the deleted alert with OK); before OK the Share tab's state
word is "Deleted on the server" and Invite person is hidden; a deletion ends an invite that was open
(`inviteAfterSync` reset) and then focuses Invite person. Texts (`curvyo-ui-core`): the time-out
sentence lost "Nothing was deleted." (the app cannot know it; the "cannot store" one keeps it, the
server says so); `pill_name` takes the blocked sync state, so the pill's accessible name reads
"Collaboration, 2 people, Server full, 1 change waiting" (its visible text already did). One tester
expectation changed: `acceptance_yccg_a4_tester.rs`, the `delete_timeout` assertion in
`a4_c12_a_timeout_says_that_nothing_was_deleted` (the test name still says it). **D1 (cause):** a
snapshot the room refused `full` (`Nack{0, full}`) was asked for again only after the next stored
push; a new share's first snapshot has none after it, so a raised quota never brought it and the
room stayed empty. `ClientSession` now remembers the quota of the refusal and asks the app for the
snapshot again (`SnapshotDue`) when a `Usage` shows a larger one (`sim_quota`). **D2 (not found):**
the simulator and the wasm session show the full state within the same step for a vector edit and a
pasted picture (`sync_storage_tests`), and no flicker over 130 s; the 30 to 35 s of the browser run
could not be reproduced without it, a debt entry follows. **D3 (confirmed):** a failure of the
directory removal after the tombstone is the designed path (`Store::delete_room`); the room is out of
the relay, so `admin rooms` and every read are done; the security document and the guide now say it.

**a4 build notes, third UX pass (implementer, 2026-12-13).** `on_ack` also keeps `blocked` while
`snapshot_refused` is set: the small edit stored beside a refused share snapshot no longer lifts the
full state (`sim_quota`). A joiner's wait now ends on a `Snapshot` record only (`first_record` in
`received`), not on any record: a room that holds update records but no snapshot yet leaves the
joiner waiting, and each `Usage` that shows a larger `used` resyncs it once. That cannot loop: the
resync re-reads the same records, `usage` is kept, so the next resync needs growth again (extended
`a_waiting_joiner_gets_the_snapshot_stored_after_it_connected`; the simulator ignores an update
before a snapshot, as the app has no document to apply it to). The ADR 17n3 bullet and the security
document now say "no snapshot yet". Frontend: Cancel of the Join field also leaves a refused join
(`cancelLeavesSession` in `lib/joinPhase.ts`), so a deleted room's "This link is not valid." closes.

**b2a review fixes (implementer, 2026-12-14; architect review R1, R2, S1 to S9; deviations in (Proposal))**
- R1 `Access::linking` is cleared in `delete_room`, `set_gate`, `ticket` and `tick` as well as `receive`
  (`relay_gate.rs` `a_failed_links_write_after_a_deletion_does_not_undo_an_earlier_genesis_link`). R2 reworded in the security
  document (stolen-key row), criterion 34 (a residual sentence, no scope change) and the guide.
- S1 `RelayCredentials.setGroup(room, server)` and `prepare(address)`: the group is named only when the connection's normalized
  address equals the group's server (`WasmDeviceGroup.server()`, `DeviceGroupGlue::server`; a group whose server is unknown is named
  to nobody). S2 (a) the protocol 3 fallback now also follows a `DeviceGroup` (no group is sent on the retry), never a `Ticket`
  (`sim_gate.rs` `a_device_group_naming_session_retries_in_protocol_3_without_naming_it`); one line in the ADR 0031 note; the debt
  entry about relays older than 4 is closed. S3 `beforeOpen(session, address)`; a ticket only when `address` is the origin's own
  relay address (`setPlace(onCloud, address)`), the CSP named as the second guard in the P3 row.
- S4 a genesis records its connection; a failed links write removes the link and closes that connection, which reconnects. S5
  `undo_deletion` marks owners stale. S6 leaving `required` during the grace sends `Grace{end: 0}` to the unowned. S8 the ticket
  frame holds a `TicketBytes` newtype whose `Debug` prints no byte (the field type of `ClientFrame::Ticket` changed; tests adjusted
  mechanically, no assertion bent). S7 `TICKETS_PER_ACCOUNT_MAX` 64 (ADR k68q, security document, this plan updated); the
  per-source `/api` budget is not built: known gap in the security document and guide, debt entry, proxy rate limit by the operator.
- S9 `relay/mod.rs` 548 to 511 lines (`refusal.rs`: `refuse`, `refused_at_first`, `close_removed`), `gate.rs` 496 to 440
  (`owner.rs`: the owner derivation); clippy asked for no `allow` on the codec fns.
- The two cases the tester could not build exist as build tests: a removed device is refused after the grace and its other
  connections close (`sim_gate.rs` `a_removed_device_is_not_admitted_without_a_ticket`,
  `removing_a_device_closes_its_other_connections_after_the_grace`); a device another maker added to his own linked group is not
  owned by that maker's account (`relay_gate.rs` `answer_a_a_foreign_key_in_a_comakers_group_is_not_his_accounts_device`).
- Tester observation: the relay answers `login-required` for a used, an expired and an unknown ticket alike, on every cloud
  (the hub's table answers an account or none). The security document, the guide and the pass now say so; no code change.

## b2a tester notes

Tester, 2026-12-14, on `story/cloud-b2`. Tests: `curvyo-sync-server/tests/acceptance_yccg_b2a_tester.rs`
(written from the specification before the production code was read; 29 tests in the normal run, all pass;
`b2a_c37_a_ticket_dies_after_sixty_seconds` is `#[ignore]` (61 s) and passed once with `--run-ignored only`).

| Criterion | Tests | Result |
|---|---|---|
| 28 | `b2a_c28_login_off_pairs_and_syncs_with_no_account_asked`, `b2a_c28_account_and_ticket_routes_answer_404_with_login_off` | PASS |
| 29 | `b2a_c29_during_the_grace_*` (2), `b2a_c29_after_the_grace_an_unowned_member_is_refused_login_required`, `b2a_c29_turning_the_setting_off_restores_today_at_once` | PASS |
| 30 | `b2a_c30_linking_records_*`, `b2a_c30_a_second_account_*` (LinkedRoom, connection goes on), `b2a_c30_a_second_device_group_*` (LinkedAccount, connection goes on), `b2a_c30_after_the_grace_a_linked_group_*`, `b2a_c30_after_the_grace_an_unlinked_device_*` | PASS |
| 41 | `b2a_c41_a_protocol_3_hello_against_a_required_cloud_is_refused_at_once` | PASS |
| 42 | `b2a_c42_a_linked_group_keeps_syncing_when_the_session_ends` (relay half only) | PASS, partial |
| 21, 34 (disable half) | `b2a_c21_c34_disable_closes_*` (within 1.5 s; the link survives enable), `b2a_c21_a_ticket_of_a_disabled_account_*` | PASS, partial |
| 37 | `b2a_c37_account_route_*`, `b2a_c37_a_ticket_is_single_use`, `b2a_c37_a_ticket_dies_after_sixty_seconds` (ignored, passed once) | PASS |
| 110 | `b2a_c110_login_required_is_refused_without_a_provider` | PASS |
| restart | `b2a_c29_c30_a_restart_keeps_links_gate_and_grace_end` | PASS, partial (no device reconnects over the restart) |
| secrets | `b2a_no_secret_in_data_log_or_audit_log` | PASS |

Not built here (gaps, not failures): a removed device is refused (needs a member-removal flow in
the device harness); a device another maker added to his linked group without consent is not owned by
that maker (needs a member-start helper, `SessionStart::Member`, in `support::Device`); the 42 "Sign in
again" text is UI.

Observations (not failures of a stated criterion):
- A reused ticket on a cloud with login optional is refused with `login-required`, not `used`. The
  specification only says "single use"; the test asserts a refusal.
- Enable: a joiner waits for an online admin, so re-admission after enable was tested through the
  link surviving, not through a join.

Gate on this branch (tester, 2026-12-14): `cargo fmt --all --check` clean; clippy `--workspace
--all-targets -D warnings` clean; `cargo nextest run --workspace --no-fail-fast --test-threads 3`
23633 passed, 311 skipped (one earlier run failed `curvyo-editor-wasm` `acceptance_0004::pan_and_zoom_are_absent_from_the_packed_bytes_themselves`
once and passed on the rerun: flaky, not touched by this branch); `cargo deny check` ok;
`python3 -I scripts/check_docs.py` 0 findings; frontend `build:wasm`, `tsc -b --noEmit`, `npm test`,
`oxlint` exit 0 (one react-immutability warning in `frontend/src/hooks/useCuttableChecks.ts:88`); `cargo doc
-D warnings --no-deps` for the four crates clean.

The b1 test edits (`acceptance_yccg_b1_tester.rs`) are the wire change of ADR k68q (`admin` is
`active|renew|none`): five edits, each follows from it; none bends an assertion.

## b2b build notes (implementer, server side, 2026-12-14; `curvyo-account-core`, `curvyo-sync-server`)

Built: `/api/admin/{overview,accounts,rooms,identities}` and `POST /api/admin/{settings,account,allow}`
(`api_admin.rs`, `accounts_browser.rs`), `POST /api/account/delete` with the fresh sign-in (`api_delete.rs`,
`oidc.rs` `prompt=login` and `max_age=0` through the crate's builder, `callback::auth_time_ok` given to
`set_auth_time_verifier_fn` for a deletion's token only, `Transaction.intent`, the `#delete=<outcome>`
fragment), the deletion in the order of the pass (`accounts_delete.rs`, resumed at start with the line
`account <id>: deletion finished`), Allow (`accounts_allow.rs`), the admin socket's `account-rooms`,
`account-delete`, `allow`, the CLI `admin delete-account <account> [--confirm <id>]` and `admin allow <ref>`,
audit events `account-deleted`, `account-delete-refused`, `account-allowed` (golden lines appended). Tests:
`acceptance_yccg_b2b_admin.rs` (404 rule, CSRF, shapes, Allow), `acceptance_yccg_b2b_delete.rs` (end to end,
each failing step, resume after a crash, self-deletion with the five `auth_time` cases, CLI). Data format stays 3.
- **Deviation (CLI)**: `--confirm` takes the **32-digit account id**, as ux-notes 15.11 shows, not the display
  name (names are not unique, and 15.11 prints the id in the dry-run's command). The typed **name** is what
  the browser's and the person's own deletion check, server side, byte for byte.
- **Deviation**: `GET /api/account` is unchanged. It already answers `rooms`, `bytes` and `linked_group`, which
  is what the "Delete my account" sentence needs; nothing was added that nobody reads.
- **Deviation (order, step 4)**: the accounts task asks the hub for the account's room ids (`ToHub::OwnerRooms`)
  and deletes them one by one with the operator's `DeleteRoom` (`ToHub::Admin`), so the hub is never held for
  a whole account's deletion and other connections keep being served. `links.json` is therefore written after
  each room (the relay's `StoreOp::Links` that follows each `StoreOp::Delete`), not once at the end; the pass
  said "once". A failed `links.json` write after a room's tombstone does not undo the deletion (the next
  start drops links of tombstoned rooms).
- **Deviation (step 2)**: `accounts.json` with `deleting` is the commit of the step. If `sessions.json` cannot be
  written after that, the deletion goes on and logs it: a session of a `deleting` account is inert (every route
  that needs a session wants an enabled account) and the next start drops it. Test
  `a_sessions_file_that_cannot_be_written_does_not_stop_the_deletion`.
- The gate without the account (step 3) closes its connections with `Refused{account-disabled}`, the word of a
  disable, before the rooms are tombstoned; a new connection to a deleted room gets `deleted`. A room whose
  deletion failed stays linked to the `deleting` account and is refused `account-disabled` to everybody until a
  retry or a start finishes it.
- Browser answers: `identities` leave out the provider's subject (ux-notes 15.9: "no subject in the view"); an
  unknown or malformed `account` is 400 `unknown-account`; `overview.providers[].ready` and `accounts[].admin`
  are added for the Providers table and the State column; `rooms` in a settings answer carries the room counts
  the switch's sentence needs; a failed delete answers 500 `{"error":"store","failed":n}` (the account stays
  `deleting`).
- Allow (Proposal, mine): a refusal of reason `no-account` only; `email-domain` and `group` are `filtered`
  (400, CLI text "... Allow does not override a filter."), `disabled` and `full` as in ux-notes 15.11; all listed
  refusals of the identity go with the account; an identity that has an account by now answers `unknown-ref`.
  The account's issuer is the configured one (a provider gone from the configuration answers `unknown-ref`).
- A callback that is throttled before its transaction is taken still knows what it was for (the transaction is
  looked at, not used up), so a deletion's `throttled` is `#delete=throttled&provider=&wait=<s>`.
- `admin accounts` gains ROOMS, SIZE and QUOTA (UX 15.11); `AccountRow` has `rooms`, `bytes` and `LinkedRoom` has
  `without_account` (shown as `n without an account` in ALSO USED BY of the operator's table). Assertions of
  two earlier tests changed with the wire (`accounts_socket.rs` line endings, the header in
  `admin_text_accounts_tests.rs`, the golden JSON of `AccountRow` in `admin_wire_tests.rs`); none was bent.
- Size: `hub.rs` was 510 lines and is 474 after `hub_route.rs` (the first-message routing, `op_room`, the clock);
  `admin_command.rs` 574 became 362 after `admin_command_show.rs` (what is printed and the exit codes);
  `admin_wire_account_acts.rs` holds the three new request and reply kinds. The test provider records the authorization
  queries (`Provider::authorizations`) and, like a real one, adds `auth_time` when `max_age` was asked.
- Not in this dispatch: the web UI (B2.6 b2b part: Delete my account, the admin view), backups in the deletion
  (PR b4), the per-source `/api` budget (known gap).

## b2b build notes (UI) (implementer, 2026-12-14; `curvyo-ui-core`, `curvyo-editor-wasm`, `frontend`)

Built: Delete my account in the Account block (`DeleteAccountForm`, `useAccount.deleteAccount`, `lib/accountDelete.ts`,
`account_text` names of 15.12), the admin view at `/#admin` (`components/admin/`: `AdminEntry`, `AdminView`,
`AccountsSection`, `AccountDetails`, `RoomImpactTable`, `SignInRequests`, `LoginSettings`, `QuotaFields`,
`ProvidersAdmins`; `hooks/useCloudAdmin.ts`; `lib/cloudAdmin.ts` readers, `lib/cloudAdminView.ts` rules; words in
`cloud_admin_text`), the typed-name confirm (`components/ui/typed-name-confirm.tsx`), the link "Open cloud admin".
- **Deviation (no `return` field)**: the dispatch said `return:"admin"`; the server has no such field (ux-notes 15.15
  item 4, `StartBody` denies unknown fields). The admin tab keeps `curvyo.cloud-admin` in `sessionStorage` before it
  leaves for the provider; after the return `AdminEntry` reads the `#signin=` fragment, removes it, sets `#admin`.
- **Deviation (one provider button)**: ux-notes 15.7 says one button per provider; the signed-in `/api/me` lists no
  providers, and a sign-in with another provider is another account, so the fresh sign-in offers the session's own.
- **Deviation (Allow)**: the server allows only `no-account` (build notes above). Allow is absent for `disabled`,
  greyed with "The cloud holds 10,000 accounts. Delete one first." for `full` and with "A filter in the configuration
  file refused it. Allow does not override it." (new text `FILTER_REASON`) for `email-domain` and `group`.
- **Deviation (room id)**: `/api/admin/rooms` already cuts the id to 8 hex digits, so the tooltip with the full id
  does not exist.
- **Proposals**: `ENTER_DAYS` "Enter 0 to 365 days." (the grace field), `STORE_FAILED`, `FAILED` and `UNKNOWN_ACCOUNT` for
  the cloud's `store`, unknown words and `unknown-account`; Delete my account is greyed with "Not connected. Try again
  when connected." until `GET /api/account` has answered (the sentence needs its numbers); a deletion's throttle is the
  sign-in throttle plus "Nothing was deleted.".
- The field of a typed name matches what the person sees (`shown_name`) and sends the raw name, which the
  server compares byte for byte.
- Above 200 accounts the table draws only the rows in view; the arrow keys, Home, End, PageUp and PageDown move between
  the names (a Tab would leave the table at the last drawn row).

## b2b tester notes (tester, 2026-12-14)

Acceptance file `curvyo-sync-server/tests/acceptance_yccg_b2b_tester.rs` (listed in `tests/all.rs`), written
from the specification and `docs/guides/sync-server.md` before the production code was read. Real server,
real sockets, the test provider. 21 tests, 20 PASS, 1 FAIL (finding F1).

| Criterion | Test | Result |
|---|---|---|
| 21 disable ends sessions and ticketed connections within 1 s, later sign-in refused | `b2b_c21_disable_closes_connections_and_sessions_within_a_second` | PASS |
| 22 an admin session cannot add a provider, an admin or login off | `b2b_c22_admin_cannot_add_provider_admin_or_login_off` | PASS |
| 24 Allow: one listed reference, one account, then sign-in | `b2b_c24_allow_creates_exactly_the_refused_identity_once` | PASS |
| 28, 29 switch to required counts unlinked rooms, grace keeps them syncing, switch back | `b2b_c28_c29_switch_to_required_reports_unlinked_rooms_and_keeps_them_in_grace` | PASS |
| 34 disable table: short ids and counts, no names | `b2b_c34_disable_table_carries_only_short_ids_and_counts` | PASS (keys checked, `also_used_by` content not) |
| 35 typed name for admin delete, tombstones, other owners' rooms untouched, second delete clean | `b2b_c35_admin_delete_needs_the_typed_name_and_tombstones_only_the_owners_rooms` | PASS |
| 35 operator delete needs `--confirm` and the id | `b2b_c35_operator_delete_needs_the_confirm_and_the_id` | PASS |
| 36 self-delete refuses a stale sign-in (`not-fresh`) | `b2b_c36_self_delete_refuses_a_stale_sign_in` | PASS |
| 36 self-delete refuses another identity (`other-account`) | `b2b_c36_self_delete_refuses_another_identity` | PASS |
| 36 self-delete with a fresh sign-in deletes its rooms | `b2b_c36_self_delete_with_a_fresh_sign_in_deletes_rooms` | PASS |
| 37 every `/api/admin` path answers the bytes of an unknown path (no cookie, user, login off, admin after restart) | `b2b_c37_admin_paths_answer_like_an_unknown_path` | PASS |
| 37 users see only their own account | `b2b_c37_users_see_only_their_own_account` | PASS |
| 110, 111 operator refuses login without a provider; nobody named means nobody admin; removed name loses admin at restart | `b2b_c110_...`, `b2b_c111_nobody_named_means_nobody_admin`, `b2b_c111_removed_name_loses_admin_at_restart` | PASS |
| CSRF on admin routes and `/api/account/delete` (foreign and missing Origin) | `b2b_csrf_admin_routes_and_account_delete_refuse_foreign_origin` | PASS |
| Nothing secret in data directory or log; no e-mail, no password | `b2b_nothing_secret_in_data_log_or_audit_and_no_mail_or_password` | PASS |
| 39 audit names each admin action with time and acting user | `b2b_audit_names_each_admin_action` | FAIL (F1) |
| Crash-resume of a deletion: stays `deleting`, a start finishes it and prints `account <id>: deletion finished` | `b2b_crash_resume_finishes_a_deletion_the_read_only_tombstones_stopped` | PASS |

Finding F1 (criterion 39): the audit line of an admin settings change is `event=settings-set key=login` with
no acting account, while `account-allowed`, `account-disabled`, `account-enabled` name the admin. Expected: the
line names the acting account (the view's admin). Kept as written, not ignored.

Not checked here, and why:
- The 12-hour admin window lapsing by time: no time seam; only the restart path ("renew") is tested.
- The grace period running out (refusal `login-required`): `grace_end` may only be today or later; not run.
- A read-only room directory as the injected fault: deletion went through (the room directory is not on the
  deletion's write path); the crash test uses a read-only `tombstones/` instead, which stops the deletion.
- `cargo doc -p curvyo-ui-core`: rustdoc is killed (SIGKILL, exit 101) on every attempt, with and without
  `-D warnings`; no diagnostic is printed. Environment, not reproduced as a documentation error.
- The texts of the UI (criteria 21, 36 "ask your cloud admin", "told the local copies stay") and the packet capture.

Gate (this checkout, `story/cloud-b2b`): `cargo fmt --all --check` exit 0; clippy `--workspace --all-targets -- -D warnings`
exit 0; `cargo nextest run --workspace --status-level fail --test-threads 3 --no-fail-fast`: 23700 run, 23699
passed, 1 failed (F1); `cargo deny check` exit 0 (warnings only: duplicate crates, advisories not encountered);
`python3 -I scripts/check_docs.py`: 0 findings; frontend `build:wasm`, `tsc -b --noEmit`, `npm test`, `oxlint`
exit 0; `cargo doc` for curvyo-account-core, curvyo-sync-core, curvyo-sync-server exit 0, curvyo-ui-core not run (above).

## b2b review fixes (implementer, 2026-12-14; architect review R1 to R3, S1 to S7, tester finding F1)

- [x] R1 / F1: `Event::SettingsSet { key, by: Actor }`, the line is `settings-set key=<k> by=<32 hex>|operator`; the socket passes
  `Actor::Operator`, `/api/admin/settings` the admin's account id. Golden `audit_v1_lines.txt` and the security document rows
  updated. `b2b_audit_names_each_admin_action` (the tester's assertion, unchanged) passes.
- [x] R2: `account_action` answers 400 `own-account` for `disable` and `delete` of the asking admin's own account; `GET
  /api/admin/accounts` rows carry `own`; the page greys Disable and Delete on that row with
  `cloud_admin_text::OWN_ACCOUNT_REASON` (Proposal, for the UX engineer). Enable and quota of oneself stay. Tests:
  `an_admin_cannot_disable_or_delete_his_own_account` (raw HTTP), `tests/cloudAdmin*.test.ts` (view-model, rendered row).
- [x] R3: `now()` of the hub is `clock::millis()`; `hub_route.rs` says "Which way the hub sends a message".
- [x] S1: `claims::dropped` and `account_text::is_format` drop General_Category Cf (explicit range table, Unicode 16, kept equal in the
  two crates) plus U+2028 and U+2029; a name blank after the cut is the subject. Tests in `signin_rules.rs` and `account_text.rs`.
- [x] S2: `admin_wire_delete.rs` is `admin_wire_account_acts.rs`, with the reviewer's doc. S3: `refused.rs::find` says "the newest".
- [x] S4: the file format has no "never" for `last_sign_in` (a `Day`), so no format change: an account made by Allow has
  `last_sign_in` = `created` until its first sign-in, documented in the security document §7.1 and a comment in `accounts_allow.rs`.
- [x] S5: debt entry "b2b: an account deletion runs on the accounts task, and `/api` has no per-source budget".
- [x] S6: §7.1 "next sign-in" sentence (needs `create_on_first_login` or an `[[admin]]` entry) and `login`/`started` of
  `GET /api/admin/identities`.
- [x] S7: tests of `cloud_admin_text.rs` moved to `cloud_admin_text_tests.rs` (the module is 457 lines); `prepare` of `admin_command.rs`
  split into `prepare_delete_account`, `prepare_allow`, `prepare_delete_room`; `allow` split by `allowable`. Left over 60 lines (flat
  matches or tables, one line each): `audit::line` (one arm per event), `wasm_cloud_admin::cloud_admin_texts_json` (the table of words),
  `admin_command_show::answer_text` and `error_text` (one arm per command and refusal), `api::route` (one arm per path),
  `hub::handle` (one arm per message).
- [x] Guide: a provider that ignores `prompt=login` and `max_age=0` makes "Delete my account" always answer not fresh; the
  operator's `admin delete-account` is the way (`docs/guides/sync-server.md`).

## b2b UX fixes (implementer, 2026-12-14; the UX engineer's browser review M1 to M4, S1 to S8)

Order: tests first, each fix has a test that would have caught what the browser saw. Browser behaviour of M1 (the 5 s reconnect), M2, M3 is
not run here (no browser): the tests cover the rules and the wasm and relay behaviour; the UX engineer re-checks them.

- [x] **M1 (a) the device group's room was deleted.** `SessionEvent::Deleted` on the group is now a state, `DeviceGroupGlue::deleted`, `WasmDeviceGroup::deleted`,
  view key `deleted`; the own row and each synced workspace read "Deleted on the server" (`cloud_storage_text::DELETED_STATE`), no `access`; the
  alert is `cloud_access_text::GROUP_DELETED_ALERT` ("The account your devices belong to was deleted on this cloud. Every device keeps its work as
  local files.") with OK in My devices and once as a canvas alert (8 s); OK calls `remove_device_group` and detaches the group (the workspaces
  stay local, "Only this device"; Add device starts a new group). The session is `Ended` (nothing is dialled again, tested over ten minutes of ticks in
  `device_group_cloud_tests.rs`), a start of the app asks once and is told again. Nothing is deleted locally. Open for the browser: I could not reproduce the
  reviewer's "reconnects every 5 s, closed within 2 ms" in the core session (one socket, then none); the relay tells an admitted or proven connection
  `Refused{deleted}` and the session ends. The likely source is a ticketed or stale connection (ticket unknown: `login-required`, revived by the access ask), which now
  meets `deleted` first once the room is tombstoned; the UX engineer's re-check of a device after each of the three deletions decides.
- [x] **M1 (b) while a deletion runs.** `Gate.deleting` (new field, `curvyo-sync-core`, no protocol change): a room linked to an account being deleted, its device group included, is
  refused `deleted` instead of `account-disabled` (at the `Proof`, for open connections when the gate changes, on reconnects); a device of the account in another account's room stays
  `account-disabled` (that room is not going away). `login_gate::gate_of` fills it from `AccountStatus::Deleting`. A room whose deletion failed is refused `deleted` too (the account
  does not come back; Delete again or a start finishes it). Tests: `relay_gate.rs` (`a_room_of_an_account_being_deleted_...`), `login_gate` unit test, `device_group_cloud_tests.rs`
  (`an_account_being_deleted_is_not_a_disabled_account_to_its_devices`), the b2b delete acceptance (assertions changed from `AccountDisabled` to `Deleted`: the architect's review
  of this change is asked for the new public field). What a device is told is in the security document §7.1 and the guide.
- [x] **M2** `rowStep` (pure, tested for the flat table and the 10,000-row window): a drawn row's name is focused at once; the focus effect only waits for a row that is not drawn.
- [x] **M3** Allow: the cell reads "Allowed" (`tabIndex -1`, focused), one polite announcement, only the accounts are read again (`refreshAccounts`); the row goes at the next window focus.
- [x] **M4** `accounts` and `rooms` of the admin socket are paged (`admin_wire_pages.rs`: 500 accounts, 1,000 rooms per page, cursors `after`, the reply cap `REPLY_MAX` 1 MiB, compile-time
  sizing assertions and a test of the worst-case rows); the command joins the pages (`admin_command_pages.rs`), also for the prefix of `disable`, `enable`, `quota`, `delete-account` and the ACCOUNT column of
  `rooms`. `acceptance_yccg_b2b_pages.rs` seeds 10,000 accounts with the longest names (about 4 s, so not nightly). Not paged: `account-rooms` (debt entry).
- [x] **S1** the ended admin rights are said once in the page's live region (`announcementOf`). **S2** the Disable and Delete sentences count the room table (`roomTotals`). **S3** singular
  forms of the Require login and Delete my account sentences (`curvyo-ui-core`, a test per form). **S4** a `deleting` account reads "Deleting" and offers only Delete.
  **S5** `cloud_admin_text::delete_failed` (Proposal). **S6** a refused field keeps what was typed, Escape restores (`editingAfter`, `fieldText`; quota fields and the grace day).
  **S7** `OWN_ACCOUNT_REASON` "This is your own account. Delete it with Delete my account in the Share tab." **S8** `shrink-0` on the chevron.
- Not done (notes N1 to N9 of the review): none was asked.

### b2b UX fixes, second pass (implementer, 2026-12-15; architect follow-up R1, R2, S1 to S4; UX second pass M5, M6, S9, S10, N10 to N13)

Verified by tests only (no browser); the focus effects are covered by the pure rule and a source assertion, not by a DOM run.

- [x] **R1** `rooms` pages by room id (cursor `{"room":"<hex>"}`), the three file times are read for the page's rows only (`rooms_page` takes a row reader), the command sorts joined pages
  by activity (`rooms_by_activity`). Tests: `a_room_whose_activity_changes_between_pages_is_listed_exactly_once`, `a_rooms_page_reads_only_its_own_rows`,
  `rooms_come_in_pages_that_join_to_the_whole_list_in_order`. Security document: paging sentence and the `rooms` row.
- [x] **R2** OK on the "deleted" alert removes the group's sync state only: `devices/` with `group.json`, `keyring.log`, `devices.loro`, `library.loro` (browser: the `group` record).
  `library.loro` is the library's *sync list* (a copy of the entries; ADR 0062 decisions 1 and 9), the library's own items are separate local files that stay, so the alert's promise holds
  and no code change was needed; the sentence of §7.1 now names what goes and what stays. Test: `forgetting_the_group_removes_only_its_sync_state` (`curvyo-storage-io`).
- [x] **S1** "a room not linked to it" (gate paragraph, step 3), with the handshake half-sentence. **S2** `accounts_file::decode` refuses a name over 64 characters or 255 bytes
  (`a_display_name_over_the_bound_is_refused`). **S3** `the_format_character_table_drops_exactly_the_boundary_list` in `curvyo-account-core` and in `curvyo-ui-core`, the same literal lists.
  **S4** `Relay.deleting` is `deleting_rooms`.
- [x] **M5** `focusAfterDeletedAlert` (`changeFocus.ts`), applied in `MyDevicesBlock`. **M6** `groupDeleted` on the Account block, from `devices.view.deleted`
  (`M6: while My devices shows the deleted group ...`). **S9** `GROUP_DELETED_ALERT` is "The account your devices belong to was deleted on this cloud. Every device keeps its work as local
  files."; `ACCOUNT_DELETED` says "work" too; ux-notes 15.4 and the guide follow, the (Proposal) mark is gone.
- [x] **S10** not buildable without a protocol change (the relay sends one reason for the own and the room's account; each session sees only its own refusal): debt entry in `docs/technical-debt.md`.
- [x] **N10** a failed delete reads the accounts again. Not done: **N11** (focus to the section heading after the Allow row leaves), **N12** (the canvas alert and `AlertLine` both announce; it is 7.5's pattern),
  **N13** (`enable` of an account without rooms; the `enable` reply carries no room count, so it needs a wire field).

#### b4a: the restore fault of the first UX pass (lead, 2026-12-16)

Before commit `608bd0a3e` a code restore in the browser read the page's 64 secret identity bytes as a
public key (`Identity::from_bytes` in `WasmRecoveryRestore.open`): the member added was not the browser,
and the browser's identity entropy went into the group keyring as a "public" key. Nothing released did
this; it happened only in the review's local data (`target/b4-try/`, discarded). Kept out of the security
document on purpose (architect follow-up 2): it describes no shipped behaviour. No committed fixture holds
such bytes (checked by the architect). Follow-up worth doing: name the two meanings apart at the wasm
boundary (`identity_entropy`, `peer_identity`) with branded TypeScript types.

#### b4a UX fixes, fifth pass (lead, 2026-12-16)

The fifth pass (run `b4/ux5`) saw M5, M6 and M7 fixed and the smoke clean. Its one new Major, M8 (another
maker sees the owner's recovery code as an unnamed admin and counts it), is the behaviour the architect's
pass decided; it ships as a known limit with a debt entry and is named in the PR. Two Minors (m12, m13)
are debt lines.

#### b4b UX fixes, first pass (implementer, 2026-12-17; review `b4b/ux1/review.md`: M1 to M4, minors 1 to 11)

- **M1** (cause: `linkShown` compared the browser's group with `linked_group` only, and an old group is neither): `GET /api/account` now
  answers `old.groups`, the room ids of the account's old device groups (`Relay::old_group_rooms`, `OldUsage.groups`; protocol 4 and the
  relay frames unchanged). `lib/linkAccount.ts` `inOldGroup`: such a browser reads "Linked", gets no Link row and no cascade of its rooms
  as current. The F2 case (Restore with the old code in state S) is the same screen; the way to an empty start is Leave my devices, then
  state S's button (ux-notes 17.9). A stale Link for an old group with no current group reads `LINK_REFUSED_OLD_SPACE`, never "Ask your
  cloud admin." Security document, wire-as-built, sync-server guide updated for the field.
- **M2**: `lib/startOver.ts` `continuationState` and `foundingLinked`: "Starting..." from the press (or the first render of the `done`
  return) until the link is confirmed and the account names the group (5 s at most) or the step failed; the Link row stays away and My
  devices is hidden (`hidden`, not unmounted); the focus moves after the hold (`focusAfter`). `founded` is now set only on a failure, so a
  refused link shows b2a's Link row as 17.7 says.
- **M3**: `NotStarted::KeysNotStored` (wasm reason `keys`): a failed local write, or no key store, is the browser's failure.
- **M4**: `group_deleted_alert(desktop)`; the browser shows the first sentence only; debt entry for the files a browser keeps.
- **Minors**: 1 (the Restore form's Cancel row hides while the confirm is open), 2 (`firstSentence` names the confirm group), 3 (the
  Start over button wraps), 4 (focus after a 401 goes to the first provider button, 14.9), 5 (accepted: Add device needs a name, notes
  updated), 6 ("2 workspaces and your device list"), 10 (Share tab reveal retried every 200 ms), 11 (typed-name field 36 px on a coarse
  pointer). Not fixed, with debt entries: 7, 8, 9.

#### b4b UX fixes, second pass (implementer, 2026-12-17; review `b4b/ux2/review.md`: N1, minors 1 to 9)

- **N1**: `cloud_storage_text::deleted_alert_for(name, desktop)` and `for_host(text, desktop)` (tests for both); wasm
  `sync_text_for_host`; the Share tab alert, the canvas notice and the background rooms' notices read through it. Other "local files"
  promises that can show in a browser (Delete from server confirm, account deletion line and confirm) are debt entries.
- **Minor 1**: `onLinkOutcome(state, word, founding)` (pure, tested) takes the founding's refusal as the Link row's alert; the focus goes
  to `[data-account-link]`. **Minor 2**: `whitespace-normal!` on the Start over button so the button base's `nowrap` cannot win (checked in
  the built CSS). **Minor 3**: `MyDevicesBlock` takes no focus while `data-held`; `focusWhenThere` focuses at once. **Minor 4**: a deleted
  group counts as no group for the Link row. **Minor 6**: the browser reason of Add device comes first. **Minor 7**: `TypedNameConfirm` is
  named by `aria-labelledby` on its (hidden-from-tree) first sentence.
- **Debt entries**: 5 (needs a rewritten account answer), 8 (raw exception text, older than b4b), 9 (low confidence, 1 of 12 under load).


#### b4b UX fixes, third pass (implementer, 2026-12-17; review `b4b/ux3/review.md`: M1 to M3, minors 1 to 5)

- **M1**: `startOver.focusAfterFounding(end)` is the one choice of the focus after the hold (linked `done` to `[data-recovery-open]`,
  any other word to `[data-account-link]`, a failed step to `[data-start-empty]`); `continueEmpty` assigns it once, so the fall-through
  that overwrote the success cannot return (test per end). **M2**: `recoveryCode.groupActsOffered(view)`: Make a recovery code and
  the passkey row show only for a group that is neither removed nor deleted, browser and desktop (the deleted alert stands instead).
- **M3**: `lib/returnRecheck.ts` (`returnRecheckWaitMs` 1 s doubling to 15 s, `returnRecheckDue`); `useStartOver` and `useAccount` ask
  `check()` again while their return is pending and the account has not answered, no give-up, until the return is dealt with (the
  fragment is read once, so a reload ends it). The founding after `done` then needs no Share tab press. `useAccount`'s own reveal
  retries every 200 ms for 30 s like `useStartOver`'s (its debt entry is gone).
- **Minor 1**: the Add device line renders `addReason`. **Minor 2**: a new alert `founding-lost` (`LINK_REFUSED_FOUNDING_LOST`) for the
  founding's `linked-account`, chosen by the founding flag (the only fact that says the browser's own group is brand new), and the
  account is read again at that refusal. (Proposal; the brief said to choose by the account answer, but an ordinary stale Link
  with a current group is a different, true "ask your cloud admin" case.) **Minor 3**: `useStartOver` calls `account.check()` when
  the group's `deleted` flag first shows. **Minor 4**: cause found, debt entry (one notice slot). **Minor 5** (tooltip "them"): not done.

#### b4b UX fixes, fourth pass (implementer, 2026-12-17; review `b4b/ux4/review.md`: M1, minors 1 to 4)

- **M1, a b4a fault fixed here**: a restore by code into a group with no workspace (exactly the new group of Start over) said
  "joined" and joined nothing. `RecoveryRestoreGlue::end` dropped the group session at `Done`, and with no workspace the page's
  50 ms tick first saw `done` and read `group_room()` as `""`. The glue now keeps the group room in a field of its own (no secret;
  keys still dropped at the end, security document 5.5 names what stays); `Stage::word` and `group_room_text` are the words the
  wasm surface answers. Tests first (`recovery_restore_join_tests.rs`, failed before the fix for 0, 1 and 3 workspaces): the page's
  reads after `done`, the join from the room string with the stored identity, the first write and a reload resume as a member
  holding the group key. Frontend: `restoreGroup` answers `joined` only once the group is online and its keys and files are stored
  (`restoreSteps.restoreJoinStep`, 30 s, test), else drops the group and the form says `recovery_code_text::JOIN_FAILED`; the
  passkey restore says `key_backup_text::JOIN_FAILED` instead of "restored" (its room comes from the read's answer, not after an
  end, so it did not have the fault). The added member that a failed join leaves is a debt entry.
- **Minor 1** (Proposal by the UX engineer, accepted by the lead): after `founding-lost` the Link row draws no button
  (`linkButtonShown`), its line stays; the focus goes to Leave my devices (`[data-leave-own]`), whose `aria-description` is
  `account_text::LEAVE_AFTER_FOUNDING_LOST`. **Minor 2**: debt entry (no unlink in the relay). **Minor 3**: `recoveryCode.groupActs`
  is the one rule: a deleted group offers no Add device, no Remove of a device and no Remove of the recovery code (Leave stays),
  browser and desktop. **Minor 4**: `changeFocus.addFocusTarget`: a focus meant for Add device lands on it only when it is drawn
  and enabled, else on the first enabled control of My devices, else its heading.

#### b4b UX fixes, fifth pass (implementer, 2026-12-17; review `b4b/ux5/review.md`: M1, M2, minors 1 to 3)

- **M1**: `useDevices.restoreGroup` (code and passkey ways) sets `joining` from the moment it attaches the group until it answers;
  `MyDevicesBlock` draws the group only if `restoreSteps.groupDrawn(view, joining)`, so while it waits the restore form keeps
  "Adding...", and no own row, passkey backup, recovery code, Leave or focus move shows. The pairing-style focus rule fires when
  the group is drawn (after `joined`). Not the `data-held` hold of Start over: that hides the whole block, the form must stay.
- **M2**, cause: Leave on a group with a recovery-code row goes `removeBeforeLeave` (writes the removal to the group's room, waits
  8 s for acknowledgements, then deletes the records over the network). A room the server deleted never acknowledges, so the
  press ends in the refused line or in the record deletion's wait, and the group is never forgotten; for a group with other
  devices `glue.leave()` also writes a `RemoveMember` to that room. Not reproduced in a browser here; the path is read from code.
  Fix: `leaveRoute` (deleted or removed: `local`) and `settleStep` (`gone` ends the wait) in `lib/leaveRoute.ts`; `useDevices.leave`
  takes no server step for a deleted or removed group and forgets it like the last device's Leave.
- **Minor 1**: `restoreTimeoutKey`: a timeout at stage `group` (the member add may be written) says `JOIN_FAILED`. The page cannot
  see whether the group room ever connected, so a drop before the first connection also says it; the wasm side has no accessor.
- **Minor 2**: `changeFocus.ownRowTarget`: the own row's details button, else its name (`data-own-name`, `tabindex="-1"`), after a
  restore or a pairing; never Leave.
- **Minor 3**: debt entry extended (no code).

#### b4b UX fixes, sixth pass (implementer, 2026-12-17; review `b4b/ux6/review.md`: N1, N2, minor)

- **N1**: while a restore holds the group, `MyDevicesBlock` mapped `view.rows` into unpaired `<li key="own">`, so every member drew
  "<name> this device" under one key and React left orphans. `restoreSteps.deviceRowsShown(view, drawn, placeholder)` is now the one
  rule: members only when the group is drawn, else the single placeholder; `uniqueKeys` also keys the other lists of the block that
  can repeat a text (workspace lines, details, alerts). Test `tests/yccg_b4b_ux6.test.ts`.
- **N2**, cause: the passkey form lives in the Account block (signed in, linked). `restoreEntry` took `inGroup` from "a view exists",
  true the moment the restore attached the group, so the Account block dropped the form (and its focus) at once; `useLinkAccount`
  read the same room and drew "Linked". The code way was held only in My devices (`!paired`). Fix: `inGroup` is `groupDrawn(view,
  joining)` and the link facts use `accountGroupRoom(view, joining)`, so both ways hold the form until `restoreGroup` answers.
- **Minor**: `recovery_code_text::JOIN_FAILED` says "this browser could not open your devices here, and the device list may already
  name it. Restore again with the same code." (true with or without a listed row). The passkey sentence was already true in both.
- **Low**: debt entry (devices of a deleted group keep "Online").

#### b4b UX fixes, seventh pass (implementer, 2026-12-17; review `b4b/ux7/review.md`: N3, minor)

- **N3**, cause: the group tick (`useDevices`) persists every attached group each tick, so a restore's half-joined group wrote its
  `group` record as soon as it had files, long before it was online. `joinRestored` then dropped the group on "Not joined" but left
  that record. The code way never reads the record, so its retry joined; the passkey way refused with "paired already" because
  `restore` returned `in-group` for any record. Decision for both ways: "Not joined" leaves nothing of the group (the record is
  cleared after the in-flight writes, `persist` is now serialised and skips a group let go), so a reload shows no group (true: the
  list may name the browser, this browser holds none) and a second press restores anew. `restoreSteps.restoreRetry({stored, shown})`:
  `paired` only when the group is drawn; a record that is not shown is no pairing. Tests `tests/yccg_b4b_ux7.test.ts`.
- **Minor**: the `curvyo-device` tab lock effect was not safe to run twice: React's development double run ended the first run
  before the lock callback set `release`, so the lock leaked and the second run found it taken ("other tab"). The callback now
  returns at once when its run has ended. Production was unaffected (one run).

#### b4b UX fixes, eighth pass (implementer, 2026-12-17; review `b4b/ux8/review.md`: M1, minors 1 and 2)

- **M1**, cause: a second tab (it does not hold `curvyo-device`) offered Restore my devices enabled and performed it. The passkey way
  asked `restoreRetry` about this tab's drawn group only (pass 7), the code way never read the record or the lock; the My devices
  entry also lost the other-tab reason to "Enter a name.". Fix: one pure helper `restoreSteps.deviceTabRule({lock, stored, drawn,
  joining})` gives `offered`, `reason` (`other-tab`) and `retry` (`paired` for every tab without the lock; the lock holder restores
  again after a failed join). Every entry is greyed with "This device is open in another tab." in its tooltip and accessible
  description (the Account row too, and the continuation of state S), and the acting functions refuse again without a button:
  passkey restore (`useKeyBackup.restore`, answers "paired already"; also its plain-address commit), code restore (`open`, `openAgain`,
  `restore` in `useRestoreDevices`), `restoreGroup`, Start over's founding (`foundGroup`), `continueEmpty`, Join (`joinDevices`),
  Add device and `pair`. `joinReason` puts the tab reason before the name reason, so no name is needed for it to show.
  Tests `tests/yccg_b4b_ux8.test.ts` (every combination).
- **Minors 1 and 2**: the lock is asked for with `ifAvailable` first (a single tab never waits); a refused tab shows "other" exactly as
  before and then queues for the lock without `ifAvailable` (aborted in the effect cleanup). It becomes the device when the holder
  goes (the first tab closed, or the development double run's first run let go), no reload. State rule `deviceTabOnAnswer`.
- Not changed: a return from the provider dealt with in a second tab still waits for the group to be known (never, there), as before.

#### b4b UX review, ninth pass (lead, 2026-12-17; review `b4b/ux9/review.md`)

Approved. The second tab neither restores, founds, joins nor pairs (click, keyboard, the page's own handlers); the lock is handed
to a waiting tab when the holder closes. Three minors are entries in `docs/technical-debt.md` (Join… opens in a second tab, the
focus move when a tab becomes the device, the second tab's look).
