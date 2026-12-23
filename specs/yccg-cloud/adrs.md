# ADRs for yccg-cloud

Status: Proposed 2026-12-08 (architect), revised the same day and on 2026-12-09 after the
customer's answers (below), written against `specification.md` (criteria 1 to 124) on
`story/cloud` at `05b3f8b92`. Choices marked **(Proposal)** are the architect's, vetoable at the
demo. No customer question is open. Answered 2026-12-09: **Frage 4vp1** (CLOUD-PROXY-HOP, defined
in ADR 7xv5 decision 6; a variant of A: the server stays HTTP only, binds `127.0.0.1:8787` when
nothing is configured and uses an explicitly configured address without refusal; the hop's
encryption is then the operator's responsibility), Frage xznn (documented exception, documentation only,
decision 7) and exception X2 (discovery in clear, confirmed, decision 8).

## Customer answers 2026-12-09

- **eypw A**: the server speaks HTTP only, TLS is always the proxy's or ingress's; his reasons are in
  ADR 49wc (self-signed is a rabbit hole; nobody has to run a cloud; the connector will need the
  full TLS programme with an EST client later, a later story). 49wc is no longer `needs-customer`.
- **New rule: no unencrypted data on the network, internet or local** (transport encryption, not
  only sealed content). New workspace-wide [ADR 7xv5](../../docs/adr/7xv5-no-unencrypted-data-on-the-network.md),
  requirement R-SYS-015, normative §12 of the security document with the audit of every network
  path. It withdraws 49wc decision 5 (plain `ws://` on the LAN), makes the server listen on
  loopback, and holds ADR 0070 decision 8b (built-in relay) out of this epic. Opened Fragen 4vp1
  and xznn.
- **4vp1 answered, a variant of A**: the server stays HTTP only (no TLS listener on mounted files,
  B declined); default bind `127.0.0.1:8787` when nothing is configured; an explicitly configured
  address (flag, environment or config file), loopback or not, is simply used: no start refusal, no
  exit code 2, no `hop_encrypted_externally` key, no warning at every start; the same for
  `metrics.listen`. His words, translated: "when nothing is configured the bind is on 127.0.0.1,
  and when somebody deliberately binds to an address or network, that counts as explicit and
  deliberate enough and we simply do the listen." Encrypting the hop is the operator's
  responsibility, said in the guide (ADR 7xv5 decision 6, X5). **(Proposal)** The image bakes in no
  non-loopback default; the compose and Kubernetes examples set `listen` explicitly (rz9m
  decision 7).
- **xznn answered, a variant of A**: the plaintext `grbl-tcp` link stays a documented exception
  (X4); no `plain_network` key, no config format 4, no confirm, no refusal; existing setups work
  unchanged; a visible warning in the README and the connector guides (ADR 7xv5 decision 7,
  criterion 132). **X2 confirmed**: "yes, discovery is plaintext" (decision 8).
- **Criterion 124**: never resume a job automatically; a termination signal finishes the running
  job, a second stops it safely; unit `TimeoutStopSec=infinity`; feasible with today's hub (m3wr
  J9, J16).
- Implementer's mismatches fixed: `login` is `off | optional | required` everywhere (k68q
  decisions 1, 11; 1zr0 decision 2); `/.well-known` carries `public_url` (1zr0 decision 2); the
  protocol 4 relay `Welcome` and the connector's `Welcome` fields have layouts (m3wr decisions 3,
  5, 6; security document E4, E10); the "run next automatically" flag exists (`run_next_by`, m3wr
  J5); criterion 14 holds (rz9m decision 1, formats per slice); criterion 34 (dated note below).

## Customer answers 2026-12-08

- **sw00 A** end-to-end stays; **d62p A** the admin chooses login-required; **bk1e A** the cloud may
  group records by document; **183b A** with the remark that Curvyo runs no public instance while
  the customer's company may run a paid public one outside this project: no design shortcut below
  holds only for a trusted household, and nothing bills. These settle the `needs-customer` status
  of zway, 17n3 and k68q.
- **qe0w B**: the `openidconnect` crate, not hand-written ("that is exactly why we do not build it
  ourselves"; the customer waits out RUSTSEC-2023-0071). k68q decision 8: feature set, HTTP
  closure on `ureq` 3, RS256 and ES256 only, what stays ours, the `cargo deny` ignore with its
  re-check and release rule; the crate lives only in the server, not in `curvyo-account-core`.
- **kvpe B** OpenID Connect only: k68q rewritten (no passwords, Argon2id, common list, lockout or
  codes; admins named in the config file; sessions independent of the provider).
- **eypw** direction A: the server speaks plain HTTP and TLS is the proxy's; 49wc rewritten, the
  local certificate authority kept as rejected option B.
- Connector principle: a started job always completes; m3wr decision 7 (J0 to J16).
- Audit request: the normative security document
  [`docs/security/cloud-cryptography-and-data.md`](../../docs/security/cloud-cryptography-and-data.md)
  (rz9m decision 9), which now holds the threat model.

## New ADRs

| ADR | Decides | Slices | needs-customer |
|---|---|---|---|
| [1zr0](../../docs/adr/1zr0-cloud-server-shape-crates-and-same-origin-web-app.md) | Keep and grow `curvyo-sync-server`; new crate `curvyo-account-core` (no passwords); one port and origin (`/` relay, web app, `/api`); web app from a directory with a version check; config file for process settings and the trust roots (public URL, proxies, OpenID providers, admin names); admin Unix socket; room bytes on disk, bounded queues | a, b | no |
| [49wc](../../docs/adr/49wc-cloud-plain-http-behind-a-proxy-and-discovery.md) | Plain HTTP only; TLS by nginx, traefik, a Kubernetes ingress or Caddy (tested examples); `public_url` is the canonical address and must be https for login; `trusted_proxies` and `X-Forwarded-For` only; cookie and HSTS rules; plain HTTP only on loopback (decision 5 withdrawn 2026-12-09); nothing pinned; discovery via Avahi in new crate `curvyo-dnssd-io`, only with a public URL; performance answer | a | no (eypw A, 2026-12-09) |
| [7xv5](../../docs/adr/7xv5-no-unencrypted-data-on-the-network.md) | No unencrypted data on the network: loopback defined textually; `check_encrypted` in `curvyo-sync-core` before any byte, exact refusal text, one socket helper with a guard; stored LAN addresses changed by hand after a member-only same-cloud probe (protocol 3, no relay change), rooms kept; server listen `127.0.0.1:8787` when nothing is configured, an explicit address used without refusal (hop encryption the operator's); exceptions X1 to X5; ADR 0070 8b not built | a (rule), d (connector), `0173` (`grbl-tcp`) | no (4vp1, xznn and X2 answered 2026-12-09) |
| [k68q](../../docs/adr/k68q-cloud-accounts-by-openid-connect-and-sessions.md) | Accounts by OpenID Connect only; admins named by issuer and subject or a group claim in the config; files in `accounts/`; opaque sessions (`__Host-` strict cookie or host bearer), idle 7 d, absolute 30 d; provider down: sessions go on, new logins fail; no RP logout; stored claims; the `openidconnect` crate in the server (RS256, ES256), nine checks of our own, a release-blocking `cargo deny` ignore of RUSTSEC-2023-0071 | b | no (settled, qe0w B) |
| [zway](../../docs/adr/zway-accounts-and-end-to-end-keys.md) | Room links; admission with login required; recovery code as a recovery member (HKDF labels fixed); backup links; revocation; what the server learns. Revises ADR 0007 and ADR 0004 §10 | b, c | no (settled) |
| [17n3](../../docs/adr/17n3-stream-tags-cloud-index-recent-quotas-and-room-deletion.md) | Relay protocol 4; stream tags and per-stream snapshots; cloud index; 16 KiB thumbnails; Recent as a sealed stream; limits, quotas, `Nack`; room deletion with tombstones | a, c | no (settled by bk1e A) |
| [m3wr](../../docs/adr/m3wr-connector-through-the-cloud-owner-binding-and-hardening.md) | ADR 0070 confirmed; native roots; owner binding; freshness by keyring heads; an owner slot; token expiry checked at `Auth` only; rotation allowed mid-job; chained logs; **a started job always completes** (J0 whole job hashed before `Start`, J1 to J16 every disturbance decided, the safety side weighed); a signal finishes the job, a second stops it, no automatic resume; `wss://` only; `Welcome` layouts | d | no |
| [rz9m](../../docs/adr/rz9m-cloud-operations-data-format-backup-metrics-and-image.md) | Data directory format per layout change (1 marker and 2 `tombstones/` in a, 3 `accounts/` in b, 4 tags in c) and migrations; online backup; metrics; logs; multi-arch image with proxy examples; the normative security document and its constants check in CI | a, e | no |

## Existing ADRs this builds on

- 0004 §10, §13: collaboration identity stays the device key; self-hosting supported. Revised by zway.
- 0007: "No user accounts of ours" superseded by k68q and zway as far as OpenID logins on a
  self-hosted cloud go.
- 0008 §1, §6, §10: no plaintext on the server; client-made snapshots; metadata named. Three of its
  texts disagree with the code (security document, Discrepancies 1 to 4).
- 0031: relay rules and admission, extended to protocol 4; decision 11's "no TLS in the binary"
  stays (49wc); decisions 2 and 11's plain `ws://` on the LAN and `0.0.0.0` listen are amended by
  7xv5.
- 0070 decision 8b (built-in relay on a plain LAN address): not built in this epic (7xv5, m3wr
  decision 1); returns with the connector's TLS programme (EST, ADR 0035).
- 0035 §7: a job runs on when its client goes; made explicit for the cloud (m3wr J0 to J16).
- 0037: workspace room and list replica; decisions 5 and 7 amended by stream tags (17n3).
- 0040: device group, CPace pairing, passkey backup record v1 (reused for the recovery code).
- 0044, 0062, 0070, 0071, 0084, 0107 (`Shutdown` refused while a job runs), 0112.

## Numbers of the spec's Proposals

| Criterion | Spec | Decided |
|---|---|---|
| 8 | disconnect in 10 s | confirmed (accept to admission 10 s) |
| 9 | 200 idle from one address; admitted in 2 s | 16 unauthenticated per client address (49wc decision 3), 512 total; 30 failed proofs per address per minute, then 60 s; configurable |
| 10 | frame and record-rate limits | 64 MiB message (unchanged); 100 records/s per room, bursts 1,000, `Nack{rate}` |
| 11 | 2 GB per room, no total | confirmed; per-account quota added, unset by default |
| 12, 21, 34, 74, 76, 77 | within 60 s | server side at once (≤ 1 s); connector side as m3wr decision 5; a running job is never touched (m3wr J5) |
| 25 | 10 s | confirmed (per provider call) |
| 26 | idle 7 d, absolute 30 d | confirmed, also for app sessions; admin functions need a sign-in of the last 12 h (k68q decision 3, Proposal) |
| 27 (replaced) | 50 bad callbacks per minute, waits up to 15 min | confirmed: then 2^(n−50) s, at most 15 min; 30 sign-in starts per minute per address |
| 29 | grace 30 days | confirmed |
| 45 | Recent 12 | confirmed; 50 kept in the stream |
| 46 | thumbnail | 16 KiB, 112 × 80 PNG |
| 47 | 2 s, 1 MB, 15 percent | confirmed (bk1e A) |
| 52 | 500 MB | confirmed |
| 67 | code 5 min | confirmed (ADR 0040 slot lifetime) |
| 78 | slots | 2 per address and 16 unauthenticated, 10 s; 8 authenticated with one kept for an owner; 3 wrong tries end a code (ADR 0071) |
| 80 | 90 days | confirmed; renewed after 45 days; checked at `Auth` only |
| 96 | amd64 and arm64 | confirmed |
| 104 | 256 MB, 5 percent, Pi 4 | confirmed with 1zr0 decision 6; process CPU time |
| 105 | 10 s | confirmed |

## Dependencies

- New in `Cargo.lock` (qe0w B): `openidconnect` 4.1 without default features and 32 more crates
  plus second majors of `const-oid`, `itertools`, `signature`, all permissive, every one with its
  licence in k68q decision 8; a `deny.toml` ignore of RUSTSEC-2023-0071 that blocks a release while
  present (Proposal).
- New first-party crates: `curvyo-account-core` (1zr0), `curvyo-dnssd-io` (49wc), both
  AGPL-3.0-or-later (a `deny.toml` exception each).
- Already locked, new edges: server: `ureq`, `http`, `rustls-native-certs`, `toml`, `serde_json`,
  `base64`, `sha2`; `curvyo-account-core`: `sha2`, `base64`, `serde`, `serde_json`;
  `curvyo-connector-io`: `rustls-native-certs`; `curvyo-dnssd-io`: `zbus`.
- CI tool only: `cargo-zigbuild` (MIT OR Apache-2.0).
- Dropped since the first draft (and not returning: Frage 4vp1 B declined): `tokio-rustls`, the `argon2` edge, SecLists' password list.
  Rejected: `instant-acme`, `rusqlite`, `redb`, `rust-embed`, `prometheus-client`,
  `webpki-roots` (CDLA-Permissive-2.0, not allowed).

## Criteria the revision invalidates or should reword (the specification is not edited here)

- **2**: "a browser in the LAN without such a proxy cannot use the cloud" → add "except a browser
  on the server's own machine at `http://localhost`, which is a secure context" (49wc decision 5).
- **4**: "no sync frame, page or API is served in a way that lets a browser page bypass the proxy's
  TLS" cannot be tested: the server cannot see whether a request came through the proxy. → "no
  cookie is set and no login is offered unless `public_url` is https; the guide's examples bind
  the server's port to loopback or the pod network".
- **5**: add "when the cloud names a public URL, the app uses it after the confirm" (49wc decisions
  2, 10: one canonical address, because the address is bound into pairing and channels).
- **22** and **100**: OpenID providers (and the admin names of 111) are process settings in the
  config file set by the operator, shown read only in the admin view, not instance settings
  changed in the admin view (1zr0 decision 4, k68q decision 2).
- **113**: "parses within the machine's limits" goes beyond today's check (size, bytes, hash,
  m3wr J0); keep it only as a new connector check the implementer adds, or reword to "passes the
  connector's size, byte and hash checks".
- **118**: "credentials rotation" must leave the list: rotation is allowed during a job and does not
  touch it (m3wr J12), as criterion 114 already requires.
- Unchanged objections of the first revision, still to be taken over: **34** (the admin view names
  the affected workspaces before a disable: in the spec now), **59**, **72**, **75**, **78**,
  **79**, **81**, **103**, **104**, **108**: in the spec now.

## Criteria and plan tasks the 2026-12-09 revision invalidates (the specification and plan are not edited here)

- **1**: the server listens on `127.0.0.1:8787` when nothing is configured and uses an explicitly
  configured address without refusal (Frage 4vp1); the start line without a public URL
  says "only this computer can use this cloud".
- **2**: the third case (`W` at the plain LAN address shows "needs https") falls away: the server is
  not reachable there; the Caddy example runs in the server's network namespace, the Kubernetes
  example with the TLS sidecar (security document §12.5).
- **4**: "bind to loopback or the pod or compose network" → loopback by default; an address the
  operator sets is used, its hop the operator's responsibility (Frage 4vp1).
- **5**: discovery only with `public_url`, TXT adds `url`; "tells plainly when the link is not TLS"
  falls away (a plain link is refused); the app reads `/.well-known` only over https; a stored
  `ws://` LAN address changes by hand (ADR 7xv5 decision 4), not by the app reading the cloud.
- **17**, **97**: the guide's LAN setup and the compose example lose plain LAN use.
- **98**: "on a local address only" → loopback by default, an explicit address used as it is.
- **100**: no new process setting for the hop (the `hop_encrypted_externally` key of the first
  revision is gone).
- **14**: holds as written (rz9m decision 1: slice a writes the format marker and rewrites
  nothing); **103** applies from slice c (format 4; the spec's "data format 3" is stale, product owner to
  reword, see the dated note below).
- **34**: reword per the dated note below (the server cannot name makers or workspaces).
- **67, 77**: the owner name reaches every member of a linked room (m3wr decision 3, Proposal).
- **124**: decided (m3wr J9): the "Need" holds; "Architect to confirm feasibility" is answered.
- New, for the product owner: client refusal and migration (ADR 7xv5 decisions 3, 4) and the
  server's listen rule (decision 5) need criteria; accepted `0092`/`0096` behaviour (plain `ws://`
  on the LAN, a bare `host:port` meaning `ws://`) goes into "Changes to accepted decisions";
  `0173`'s `grbl-tcp` stays as it is (Frage xznn answered: documentation only).
- Plan tasks: **A4** (format 1 marker only; the rewrite moves to slice c as 3 to 4; `tombstones/` is
  format 2 in a4 (Q3), `accounts/` format 3 in slice b), **A8** (`DEFAULT_LISTEN` only; no refusal and no key, also for
  `metrics.listen`), **A11**, **W3** (the `ws://` rule now via `check_encrypted`), **W4 to
  W7** (examples, plain-LAN browser case removed, Kubernetes sidecar), **N2** (announce only with
  `public_url`, TXT `url`), **N3** (no plain-link notice, no `/.well-known` over plain HTTP; the
  move of a LAN `ws://` address becomes "Change address…"), **D1h** (the signal test can now pass:
  first SIGTERM finishes, second stops; unit file), **D2b** and **D3a** (relay `Welcome` layout),
  **D2d** (no `ws://` to a LAN cloud, no "not encrypted" line), **D2e** (connector `Welcome`
  fields), **E1b** (compose in the server's namespace), **E2a** (metrics listen rule); new tasks
  for `check_encrypted`, `openRelaySocket` and its guard, the migration UI and the CSP narrowing;
  Frage xznn adds no code (D1i is the documentation task).

## Open risks

1. Relay protocol 4 is one large bump; servers before apps; tagged and login-required rooms refuse
   protocol 3 apps.
2. 1zr0 decision 6 rewrites the relay's room and snapshot code (records on disk): the riskiest
   change of slice a, covered by the existing relay tests.
3. OpenID is the only door: our part of the relying party, the recovery-code restore, the channel
   keyring sync and Noise `KK` need ADR 0008's focused security review before slice b and d PRs;
   slice b also runs the OpenID Foundation's Basic RP plan once (k68q decision 8).
4. No release while `openidconnect` still resolves to `rsa` 0.9 (the ignore's release rule), unless
   the customer decides otherwise.
5. The proxy is trusted with sessions; its hop to the server is loopback by default; where the operator binds
   another address on purpose, its encryption is the operator's responsibility and the server cannot
   check it (49wc decisions 6, 7; ADR 7xv5 decision 6; debt entry).
   Every maker with a LAN relay must put a proxy in front and change the address once.
6. Restore completeness depends on devices returning (rz9m decision 2).
7. Residual freshness gap with a withholding cloud and a stolen owner device (m3wr decision 5).
8. SIGKILL, power loss and a host shutdown forced after 30 minutes still cut a running job (m3wr
   J9; debt entry); a normal stop or restart now waits for the job.
9. Discovery inside containers needs the host's D-Bus and host networking; in Kubernetes it is off.

## Dated notes

- 2026-12-08: the "Words" entry "An account links to exactly one device group" holds: zway's
  `Link` refuses a second account for a group room, and one account can link one group
  **(Proposal)**.
- 2026-12-08: slice order a, b, c, d, e stays; zway decision 4 (recovery code) needs no account and
  can move to slice c if slice b slips.
- 2026-12-08: the threat model moved to the security document §8; this file no longer keeps one.
- 2026-12-09, criterion 34: the server cannot name makers or workspaces (names are sealed). Before
  a disable or delete the admin view truthfully shows, per room linked to the account: its short id
  (first 8 hex digits), stored size, last write day, member count from the public keyring, the
  connections online now, and "also used by": the display names of other accounts whose linked
  device group shares a member identity with that room's keyring (public keyrings and the link
  table), plus "n members without an account". It cannot tell a workspace from a machine room.
  **(Proposal)**; the specification's "names those workspaces and the makers affected" is reworded
  to this.
- 2026-12-09: the owner name in the relay `Welcome` reaches every member of a linked room, because
  the relay cannot tell a machine room from a workspace (m3wr decision 3, Proposal with an
  end-to-end alternative).
- 2026-12-09, data directory formats: `tombstones/` (room deletion, ADR 17n3 decision 7; plan task Q3
  in a4) is format 2, so an a1 binary refuses a directory in which a deleted id must stay refused;
  `accounts/` is 3 (slice b), tags and the rewriting step are 4 (slice c). Rejected: tombstones in
  format 1 (breaks "an older server refuses a newer directory") and room deletion after slice c.
  The specification's criterion 103 says "data format 3"; it becomes "data format 4" (product owner;
  the specification is not edited here). Criterion 14 is unaffected: format 2's step rewrites,
  copies and adds nothing.
- 2026-12-09, a0 "Change address…" (ux-notes §11 item 1; ADR 7xv5 decision 4, same-cloud check): the
  check that the new address is the same cloud needs **no protocol change** and does not wait for a1.
  Protocol 3 already answers a client that proves a current member of room R: a server holding R
  sends `Welcome`, every keyring entry and a `Pong` (`relay/admission.rs:96-100`); a server not
  holding R sends nothing after the `Proof` (`:93-95`) and then `Refused{NotAMember}` to the member
  client's `Ping` (`:131-133`), never a genesis (a room is created only by a `Keyring` frame with a
  valid genesis, `:141-149`, which a member never sends). The app therefore runs a **room probe**
  before rewriting anything: Hello (`since_seq` `u64::MAX`), `Proof`, `Ping`, nothing else; same cloud
  iff `Welcome` and the keyring includes the genesis entry the device stores, decided at the `Pong`;
  then it closes. Any other outcome writes nothing. One proven room (the group's, else the first
  workspace room with a stored keyring) proves the cloud for every address change; rewrite refusals
  by "every room found" are rejected. Plan task R5 gets the probe and its tests; A6 (protocol 4)
  keeps it working through the version fallback. **(Proposal)**: `since_seq` `u64::MAX`, and no
  probe when no room has a stored keyring.
- 2026-12-13, PR a4 pre-build pass (architect): room bytes are counted in `curvyo-sync-core::relay`
  from its index, quotas passed in; `Nack` reason 3 `full`, `Usage` tag `0x91` (`used u64 ‖ quota
  u64`, the room's own quota), `DeleteRoom` tag `0x11` signed over the connection's own challenge
  nonce, refusal 12 `deleted`, protocol stays 4 (ADR 17n3 notes); the tombstone is the commit point of
  a deletion and the start finishes a half-removed room (17n3); `curvyo-account-core` starts with the
  settings and the `accounts.json` codec only, the file `accounts/accounts.json` is declared by data
  format 2, B1.0's migration creates nothing (1zr0, k68q, rz9m notes); the admin socket lives in
  `curvyo-sync-server` with one JSON line each way (1zr0 note). No customer question. The plan's Q5
  placed "Delete from server" in `MyDevicesBlock.tsx` and the usage as a Sync-block line; criterion
  12 and ux-notes 7.1 and 7.4 place both in the Workspace block, and the plan now says so.
- 2026-12-14, PR b1 pre-build pass (architect): data format 3 (`accounts/` `0700`, three `0600` files,
  marker-only migration from 1 or 2; rz9m note); the exact texts of `accounts.json`, `sessions.json`
  and `audit.log`, the routes, cookies, the 303 with the outcome in the URL fragment, the JSON `POST`
  start under the CSRF rule, `/api/me` always 200, the 4-character refusal reference, the throttle
  rule, admin rights dropped at every restart, the `login` (`off`/`optional`, `required` in b2) and
  `create_on_first_login` switches on the admin socket, the transport rule for every provider URL
  (k68q note); `curvyo-account-core` and server module layout, admin socket `accounts` and
  `identities` (1zr0 notes). `auth_time` (k68q item 6) moves to B2.5. Re-resolved dependency: 32 new
  crates (no `serdect`). `.github/workflows/audit.yml` already ignores RUSTSEC-2023-0071 and
  RUSTSEC-2026-0387 with a comment pointing at a `.cargo/audit.toml` that does not exist; B1.3
  rewrites it and the release-blocker script reads both files. No customer question.
- 2026-12-14, PR b2 pre-build pass (architect): protocol stays 4; `Ticket` (`0x12`), `Link` (`0x13`, signed with
  label `curvyo-link-v1` over room, account, kind and the connection's nonce), `LinkDone` (`0x92`, outcomes `done`,
  `linked-room`, `linked-account`, `store`: not a `Refused` reason, which would end the session), `Grace` (`0x93`),
  refusals 13 `login-required`, 14 `account-disabled` (ADR zway note). Admission is a pure `Gate` handed to the
  relay; links live in `accounts/links.json` owned by the hub (not in `accounts.json`: the hub must never wait on
  the accounts task); tickets are held by the hub; the accounts inbox is bounded (1,024); `accounts.json` gains
  `grace_days`, `grace_end`, per-account `quota` and `status`; data format stays 3 (never released; rz9m note);
  `/api/ticket`, `/api/account`, `/api/admin/*`, the admin view at `/#admin` (switches only `optional` and
  `required`), deletion order with a `deleting` status that the start finishes, `auth_time` within 300 s (k68q
  note); per-account quota and link removal with a room (17n3 note); admission and room creation (0031 note).
  Default reading of zway decision 3 until the customer answers: during the grace every existing room admits
  without a login (a browser's `Link` never cuts a desktop off), a genesis always needs one, after the grace every
  room connection needs one, an unlinked room then still admits a signed-in member so its admin's app can link it;
  pairing needs no login, a backup write does after the grace **(Proposals)**. Specification wording: criterion 30's
  "relay reason `linked`" is the `LinkDone` outcomes; criterion 34's "deleted" half holds where a login is
  required (a deleted account's group room is gone, so with login `optional` its devices stay members of other
  accounts' rooms until those rooms' admins remove them); the other rewordings of 2026-12-14 stay within the
  decided meaning. Plan open point 1 is closed by the reworded criterion 34.
- 2026-12-14, the proposed customer question CLOUD-DESKTOP-LOGIN (ux-notes 15.16; the lead gives it its id):
  must each device on a login-required cloud sign in itself? Architect's assessment of option A ("a device of a
  linked device group acts for its account"): it admits by the Ed25519 proof the relay already checks on every
  connection instead of a 60 s bearer derived from a 30-day cookie session; a disable is more complete than under
  B (the identity rule of ADR zway note reaches devices that hold no ticket, still within 1 s); a stolen device
  key also syncs, writes and creates rooms charged to the account until "Remove device" (the relay closes it and
  `reconcile` removes it from every workspace) or a disable, where under B it is useless after the grace without a
  session, but the thief already holds that device's decrypted copies and keys, and a stolen browser holds key and
  cookie together. Recommendation A; default B as read above (not "linking cuts desktops off": it does not during
  the grace); C (b2 and b3 as one PR) only if "required" must never be shown with desktops that cannot sign in.
  The code differs in one rule (who owns a connection at `Proof`).
- 2026-12-14, Frage n3zg (CLOUD-DESKTOP-LOGIN) answered **A** by the customer: a device of a device group linked
  to an account acts for that account and does not sign in itself. Written in ADR zway note "Frage n3zg answered
  A" (with notes in ADR k68q decision 10 and ADR 0031), replacing the default B reading above. One deviation from
  the pre-build pass, a Proposal: the device names its group in a new first frame `DeviceGroup{room}` (`0x14`)
  instead of the relay taking any linked group room whose keyring lists it, because an admin can add any public
  key to his own group without its consent (ADR 0010 §3) and so could redirect or block another maker's devices;
  the keyring identity rule of criterion 34 becomes "a connection whose owner is not enabled". Tickets remain for
  `Link`, for connections outside a linked group on a required cloud (genesis; any room after the grace) and for
  backup writes after the grace. No second customer decision. The admin view's "also used by" and "members
  without an account" stay keyring counts (informational, criterion 34).
- 2026-12-15, PR b3 pre-build pass (architect): desktop sign-in wire in ADR k68q note 2026-12-15 (b3): `GET
  /api/oidc/start?provider&app&state&challenge`, a 60 s one-time code bound to the S256 challenge, `POST
  /api/oidc/redeem`, sessions of kind `app` (never admin, **Proposal**), the bearer routes and the CSRF rule for a
  bearer (JSON, no `Origin`), `GET /api/sessions` and `POST /api/sessions/revoke` (no address or device label
  stored). Desktop: the host makes every `/api` call, token in the OS key store only (ADR 0090's `AccessToken`), no
  new crate or dependency. ADR 7xv5 X1 and ADR zway unchanged. No customer question.
- 2026-12-15, PR b4 pre-build pass (architect): ADR zway, k68q and rz9m notes 2026-12-15 (b4). Recovery code in
  `curvyo-crypto-core/src/recovery_code.rs` (26 Crockford symbols as a 128-bit number, no check symbol, HKDF labels
  as decided, vectors computed independently); record = backup record v1; restore as the recovery identity with
  only the `Add` of the new device; "New recovery code" and "Remove" delete the old record with the write key kept
  in the devices-list entry; `BackupLink` (`0x15`) as zway decision 5, with no passkey prompt (the browser keeps its
  record's write key in its sealed key store); backups in `links.json` and in the account deletion; devices list `recovery: true` is not a dqvc feature (own
  `format_version` 1, optional-field rule of ADR 0040 decision 1); protocol 4, data format 3, no dependency.
  Proposed split b4a (recovery code, passkey under the account, honest text) and b4b (Start over). Customer
  questions drafted: the old data at Start over, desktop restore, one code per group.
- 2026-12-16, PR b4b pre-build pass (architect; criteria 32c, 32d, Frage bg64 A): ADR zway, k68q and 0040 notes
  2026-12-16 (b4b). **The account's group link moves:** at Start over, after a fresh provider sign-in (300 s,
  `Intent::StartOver`), the hub marks every link the account then holds (group, rooms, backups) **old** in one
  `links.json` write (key `"old": true`, written only when true; golden `links_v1_old_space.json`; `format` 1 and data
  format 3, both unreleased); the browser then founds a new group (genesis on its ticketed connection, keys stored,
  then `Link{group}`), which becomes the account's one current group. The old links are the **old cloud space**: still
  the account's, still counted to its quota and deleted with the account; one space per account (repeated Start overs
  join it); an old link never changes back. A device of an old group still acts for the account (Frage n3zg A
  unchanged), so it notices nothing until "Delete old cloud space"; its `Link{group}` is `linked-account`; a room it
  creates without a ticket is old. Routes `POST /api/account/start-over` and `POST /api/account/delete-old` (body
  `{"name"}`, browser session only, never a bearer, CSRF rule, fresh sign-in as Delete my account, fragments
  `#start-over=` / `#delete-old=`); `GET /api/account` gains `old: {rooms, bytes, last_write, backups} | null` and
  `linked_group` is the current group only. Delete old cloud space: audit line, each old room tombstoned (shared rooms
  for every member), then the old backups, then `links.json` once; no `deleting` status, a partial run leaves the rest
  listed. Audit events `start-over`, `old-space-deleted`, `fresh-signin-refused`. A browser founds a group only at
  Start over (ADR 0040 decision 9's Proposal, excepted by Frage bg64 A); `MyDevicesBlock`'s "cannot-start" stays for
  every other case; no relay, protocol or wasm change for it. Start over is refused `full` below 1 MiB of quota
  headroom **(Proposal)**. Protocol 4, no new crate or dependency. No customer question. Spec and UX wording to change:
  the b4b pass P1 to P6 and U1 to U7 (handed to the PO and the UX engineer by the lead).
- 2026-12-17, slice c pre-build pass (architect; c1 in depth, c2 and c3 risks): ADR 17n3 notes 2026-12-17, ADR 0040
  and ADR 0037 notes 2026-12-17. **c1 adds no frame, protocol number (stays 4), data directory format (stays 3),
  envelope, crate or dependency.** Decided: (1) the list's document registers `modified` (Unix ms), `bytes`,
  `pages` as separate node-meta keys; `WORKSPACE_LIST_FORMAT_VERSION` stays 1 (checked against `read_node` and
  `check_format`); `thumb` waits for c2 and its blob. (2) **Correction of ADR 17n3 decision 3:** the workspace
  summary is a new devices-list map `summaries.<workspace id> = {modified, bytes, documents}`, not fields of
  `workspaces.<id>` (one whole-value register: a summary written after a save would undo a concurrent switch-off);
  `DEVICES_LIST_FORMAT_VERSION` stays 1; written after a save or list change, at most once per workspace per 30 s
  **(Proposal)**; a workspace row reads only `summaries`, a document row only the list replica, so c2 can drop
  documents from the browser store and fetch list streams lazily without changing the rows. (3) Plan open point 4
  is closed: criterion 44's browser is already in a group (unlocked or paired); it starts a **workspace** room by
  the existing switch-on path (`share_workspace`), and founds a **group** only at Start over (ADR 0040 note
  2026-12-16 stands). (4) The desktop's `recent-documents.toml` (`39n4`) is never merged into or uploaded to the
  cloud Recent. (5) The File tab's cloud sections are keyed by the workspace's own server (its `share.json`), not
  the group's; on a cloud's origin the CSP lets the browser reach only that cloud, so criterion 66 is a desktop
  criterion there. Cut confirmed with two corrections: c1 = 44, 45 (workspace and document rows without Recent
  and thumbnails), 51, 56 to 58, 60, 61 (list), 62, 63 (list), 66, plus the marker search of 15 and 55 over
  browser-made workspace and document names (no tags yet); c2 gains criterion **41**'s tagged-room half, which the
  plan does not list; 54 is checked in c2 for workspaces and thumbnails and again in c3 for Recent. c1 is tryable
  end to end on its own (restore or pair a browser, start a workspace with no desktop running, a second browser and
  the desktop list it). Candidate customer questions (the lead assigns ids): the two Recent lists before c3, and a
  browser-only first start (a group founded with no desktop ever) as scope, default not built. Security document
  duties of c1 and the hand-overs to the product owner and the UX engineer: the lead's pass file.
- 2026-12-17, c1: answers to UX notes 18.10 (architect; A1 to A7 answered in `ux-notes.md` 18.10, notes in ADR
  17n3 and ADR 0040 of the same day, debt entry "A New workspace cut off after its genesis leaves a keyring-only
  room"). **A1:** the summary's fields are each optional and come only from the writer's list replica
  (`documents` always, `bytes` only when every visible document has its register, `modified` the newest
  register); the first c1 device caught up on the room writes a missing summary once. **A2 (changes the note
  above):** the summary is committed locally at once and the row reads the local replica; only the group-room
  export is coalesced, leading edge, window **15 s** instead of 30 s (Proposal), so criteria 44c and 56 hold.
  **A3:** no new frame; the client tells a room's quota from the cloud's by the last `Usage` (`used + len >
  quota`), and account and total share one text; a genesis is never refused as full, a new room meets the full
  cloud at its first snapshot. **A4:** one session per New workspace attempt, id drawn once; genesis and key
  once, key stored before the socket opens; snapshot verdict by `Ping`/`Pong`; local record and marker after
  admission; `reconcile`, then the devices-list entry last; retry drives the same session, Cancel sends
  `DeleteRoom` when admitted; a cut after the genesis leaves a keyring-only room (debt). **A5:** a frozen group
  makes no workspace; a group room under `Grace` makes none unless the browser is signed in. **A6:** every
  switched-on workspace arrives on a desktop by itself (`0096` criterion 10), so "Not on this computer" is a
  passing state with no press; the browser lists switched-on group workspaces, its own and ended ones, never a
  joined workspace where the group's devices are only members. **A7:** another key holder = another current
  member of the group keyring (devices and the recovery identity) or this browser's own passkey mark; not `GET
  /api/account`; unknown = no step. **Changes to c1's code scope:** `curvyo-sync-core` client (not the relay,
  no frame, protocol stays 4) gains the room-or-cloud `full` rule, a snapshot verdict for the share start and a
  snapshot re-ask on retry; `prepareShare` takes the caller's id. Spec point for the product owner: criterion
  44d's "refused after the grace" is stricter in the code: an unowned group makes no room on a login-required
  cloud during the grace either.
- 2026-12-17, c1: stored means acknowledged (architect; UX pass 3 findings N2, N10, N12, N13; ADR 0031 note
  2026-12-17 on decision 9, ADR 0037 note 2026-12-17 (c1, second) on decision 8; build instructions in the lead's
  pass file `c1/architect-stored.md`). **No relay, frame, protocol (stays 4), data directory format (stays 3),
  `share.json` field, container `format_version` or dependency change; no customer question** (it restores ADR
  0031 decision 9's own rule "an `Ack` advances `synced_version`" and corrects its premise).
  **Root causes:** (A) `workspace_adopt_document`, `workspace_mark_document` and `workspace_send_local` write
  `synced_version` when a push is queued, not when it is acknowledged; (B) `claimOpenRoom` stops the background
  runner (`leave_sync`), freeing its outbox, and `take_workspace_link` clears `link.pushed`; (C) Save to cloud
  guesses with a 6 s wait and rewrites the file "never sent", so the opening session resends the document and
  every picture (`bind_workspace_stream` empties `link.assets`), and the writer's `outgoing` path resends every
  picture the file shows (`workspace_send_local`); (D) the relay stores every push as its own sealed record, so
  a resend is never idempotent for the room, and a push stored with its `Ack` lost is sent again; (E) a waiting
  document goes out only when it is opened or a record of it arrives; (F) `device_facts` says `InSync` while
  pushes wait, and the frontend's `syncedDeviceCount` / `cloudHeaderWords` put "Synced, n devices" over the
  link's "Server full"; (G) N12: a save in flight and `openStored` interleave (`resetToEmpty` and `adopt` run
  outside the project gate, `openWorkspaceDocument` refuses a held gate silently and `openStored` still answers
  `true`), so the save marks the new empty session saved under `Untitled.curvyo` and can write the old
  project's bytes, with the previous workspace's `share.json`, into the new workspace's document.
  **Decisions:** (1) **One truth:** a workspace document file's `share.json` `synced_version` is the newest
  version of which the room holds every change; it advances only by the room's `Ack` of this device's pushes,
  in push order per document (a later `Ack` behind a refused push advances nothing), or by the room's own
  records of that stream when they start inside it; never at push time. A waiting change is this persisted fact
  plus the pushes in the live outbox; every session, the header, the row and My devices read it. Files whose
  push is acknowledged while they are not open get the mark written by the holder's write chain; the marker's
  resume point never passes an own push that is unanswered or whose mark is not yet in its file. (2) **No lost
  outbox:** a workspace's live link has exactly one holder while the app runs and moves runner -> editor at
  opening, editor -> runner at Close workspace or another workspace, editor -> editor at a document switch;
  only the end of the share or of the app ends it. (3) **Idempotent at the client, no relay change:** the
  client keeps the E1 nonce of every envelope it sent for an outbox item, its resume point never passes an
  unanswered push, and a catch-up record carrying one of those nonces is that push's `Ack`; after a reload the
  room's own records advance the held version (decision 1); a picture is sent only when the held version does
  not show it, no asset record of it came from the room and none is in flight. A relay change is not needed.
  (4) **Who sends a waiting change:** within a link, its outbox (reconnect after the catch-up; a full room when
  a `Usage` shows space or `FULL_RETRY_MS` passed; `store` after `NACK_RETRY_MS`); at a session change, the
  moved link; after a reload, app start or a lost link, the workspace's holder (the editor when it is open,
  else the background runner) sweeps every document after its first catch-up and sends what its file has not
  had acknowledged, opened or not. (5) **Header rule:** one state in the session: `Synced` only when the link
  is online, the sweep is done, no document waits, no write is refused, nothing is received and no record
  waits for a file; otherwise "Offline / Server full / Server cannot store, n changes waiting" (n counts
  documents with unacknowledged changes, the list as one, **Proposal**) or "Syncing n of m documents"; the
  header's "Synced, n devices" and the row read it, and a workspace whose members are all my devices never
  shows "Shared, n people". (6) **N12:** a workspace switch (`openStored`, `openById`, Close workspace, New
  workspace's and Save to cloud's openings) waits for a save in flight, then holds the project gate until the
  new document is open; a save asked meanwhile is refused (not queued, not redirected); a save during "Making
  workspace..." saves the old project, which is still the open one; `"answered"` skips the unsaved-changes
  question only while the project is still clean at the switch. (7) **Stored and sent:** nothing new is sent or
  stored; a picture or update the room holds is no longer sent again (the server sees fewer duplicate
  records); a reconnect may ask from an earlier `since_seq` and receive records it had (sealed as before);
  share files are rewritten once more after an `Ack`. The security document follows in two places: §5.2's
  `curvyo-workspaces` row ("a document's share file says which version the room acknowledged; written after
  the room's `Ack`, never when a push is queued") and §12.4's c1 paragraph ("PR c1 adds no network path ...":
  a change is sent again only when the room has not acknowledged it, a picture only when the acknowledged
  version does not show it, and a reconnect's `since_seq` never passes an unanswered push). The debt
  entries "A reopened shared file resends its pictures after offline edits" and "A workspace opened after a
  messy New workspace ..." are resolved by this build. **Scope:** Save to cloud stays in c1: causes A, B, E and
  F also break New workspace, New document, Duplicate and Add to workspace in a full room (criterion 58), and
  G is New workspace's; only the room-record half of decision 3 (a reload while a push is unanswered) may
  move to a follow-up with a debt entry (at most one extra copy per such push).
- 2026-12-21, c1b: "Start in this browser" (architect; Frage r6cn A, criterion 133; ADR 0040 note 2026-12-21 on
  decision 9, ADR k68q note 2026-12-21 on decision 8 item 6). A signed-in browser with no group, on an account
  with no current group and no old space, founds a device group after a fresh sign-in, as at Start over minus the
  old-space step; the recovery code follows. **Builds:** in the server the fresh-sign-in intent `Found` and `POST
  /api/account/found` (refuses `409 linked` and `409 full`, stale or foreign sign-in as 32 d7, writes nothing); in
  the browser the Start over founding steps (`DeviceGroupGlue::create`, genesis, keys, `Link{group}`), the race
  loser's `DeleteRoom` on `linked-account`, the Account block action and 31a's code in the same form; the
  security document (§5.2, §6, §8) and the debt entry "Browser key custody". **Unchanged:** relay protocol 4 and
  frames, the `Link` rules, `links.json` format 1, data format 3, the devices list format 1, keyring payloads,
  `curvyo-keys` format 1, no crate or dependency. Rejected: reusing the start-over route (the race would mark the
  winner's group old) and a browser-only check (cannot verify the fresh sign-in, criterion 133 e untestable).
  **(Proposal)**, vetoable at the demo; no customer question.
- 2026-12-22, c1b pre-build pass (architect; answers to `ux-notes.md` 19.9; ADR k68q and ADR 0040 notes 2026-12-22;
  tasks in `plan.md` "c1b"). (1) The ADR 0040 sentence reads "has not used the action and cannot". (2) **The page
  asks the server before it founds:** `POST /api/account/confirmed` answers `200` once, within 300 s, only to the
  session that started the act and whose own fresh sign-in the callback accepted; it closes the crafted link for
  `#found=done` and for `#start-over=done` of b4b. Rejected: a `sessionStorage` mark, a value repeated in the
  fragment. Browser-only stays: that the page asks at all, the confirm, the 5 minutes of a retry. (3) Body `{}`;
  outcome words as 19.9 item 3; `linked` and `full` are checked at the start and again in the callback. (4) Debt entry
  "An empty group room can stay after a cut or lost founding". (5) No shortcut for a young session: it proves no login.
  (6) Only "holds no device group" counts (lead, **Proposal**); sound, and the premise is corrected: a browser cannot
  join by invitation, so a held workspace is left from an earlier group. (7) "add another device" stays (lead). **New
  against the note of 2026-12-21:** one more route, an in-memory table, and the group session's `delete_room`, which
  the race loser needs and which did not exist. No customer question.
- 2026-12-22, c2 and c3 pre-build pass (architect; one PR, customer 2026-12-22): ADR 17n3 notes 2026-12-22 (the
  decisions), ADR rz9m, 0031, 0037 and 0040 notes of the same day. No new ADR, crate or dependency; container
  `format_version` unchanged (no dqvc feature: nothing enters `.curvyo`; `thumbnail.png` already does).
  **Decided (Proposals, vetoable at the demo):** (1) **protocol 5**, not 4: a build of a1 to c1b speaks 4 and
  silently drops frames it cannot decode, so in a tagged room it would miss every tagged record; tags travel
  only in new frames (`TaggedPush` `0x16`, `TaggedSnapshotPart` `0x17`, `Fetch` `0x18`, `BlobPut` `0x19`, `BlobGet`
  `0x1a`, `TaggedRecord` `0x94`, `Blob` `0x95`, `BlobStored` `0x96`), no old layout changes, `Hello` gets no
  `streams` field; client falls back 5 to 4 with a fresh ticket. (2) **All mode and subset mode**: `Hello` below
  `u64::MAX` is today's whole-room sync (desktop, kept browser workspace); `u64::MAX` plus `Fetch` per tag is a
  browser's per-document sync; `Ping`/`Pong` closes a fetch. (3) The **zero tag** is the untagged part; group,
  `0092` and machine rooms stay untagged; an untagged workspace room is converted once by a device holding it
  whole. (4) Per-stream snapshots reuse snapshot stream v1 with one entry; due at max(256 KiB, half) bytes or
  max(200, size / 8 KiB) records. (5) **Thumbnail** = the container's `thumbnail.png` (160 x 112) verbatim up to
  16 KiB, else 80 x 56, else none; sealed blob `"CVTHUMB1" ‖ document id ‖ png`; list register `thumb` = 16 bytes
  of its SHA-256; the `BlobPut` precedes the list push in the outbox. (6) Browser store `curvyo-workspaces` v2
  with cursors, thumbnails, last-opened and keep keys; LRU 500 MB never evicts the open, unacknowledged or kept.
  (7) **Recent is a map in the devices list** (as `summaries`), not a third group stream, which any c1 or c2
  device's group snapshot would prune. (8) **Data format 4 rewrites nothing**: new `log` kinds 2 and 3 carry the
  tag, `snapshots/`, `staged/`, `blobs/`; 3 to 4 is the marker alone; downgrade before any tagged write = marker
  back to 3, after it = the copy taken before the upgrade.
  **Per criterion (exists / to build / where):** 41: refusal text exists (`curvyo-ui-core` `NEEDS_NEWER_REASON`);
  build the tagged-room refusal at `Proof` (`curvyo-sync-core/src/relay/admission.rs`) and a protocol 3 and a
  protocol 4 simulator client against a tagged room. 46, 48, 64, 65: `thumbnail.png` exists at every save; build
  the blob frames and store (`relay/`, `curvyo-sync-server` store), `thumb` register
  (`curvyo-document-core/src/workspace_list_summary.rs`), seal and put (`curvyo-sync-core` client,
  `curvyo-editor-wasm` workspace session), the 80 x 56 fallback and rows near the view (frontend). 47: build tags,
  `Fetch`, per-stream snapshots, conversion, subset sessions (sync-core client, editor-wasm `workspace_sync`,
  `frontend/src/lib/backgroundWorkspace` runner and `platform/browserWorkspaces.ts`); summaries exist. 52, 53:
  build LRU, keep mark, "not available offline" (`browserWorkspaces.ts`, File tab). 54: nothing new on the wire
  beyond 47; restore path of b4 exists. 55: marker search extends to thumbnails and tags. 103: marker-only
  migration (`curvyo-sync-server/src/data_dir.rs`) and the guide. 49, 50, 63 (Recent): `devices_list_recent.rs`
  in `curvyo-document-core`, write in the editor-wasm group glue, show in the File tab. 59: the Pages demo already
  reaches a cloud (no CSP, no WebSocket origin check); docs and a test only. 61 (Recent): desktop shows the cloud
  Recent per cloud section beside 39n4's. 66: one Recent, shown per cloud by the workspace's server.
  **Customer decision (CLAUDE.md §3, persistence and data), Frage enr4:** what "Clear Recent" and "Remove from Recent" erase.
  A: the entries leave the list on every device; the earlier values stay, sealed, in the devices list's Loro
  history on each group device and in the sealed group snapshot (the server cannot read either); documented in
  the security document. B: Clear and Off also replace the devices list by a history-free snapshot, so the
  values are gone everywhere; every device of the group must run c3 first, and changes an older device makes
  afterwards are refused by the others. C: Recent as its own group stream whose snapshot drops history, with a
  guard; until every device runs c3 an older device's group snapshot deletes Recent. Recommendation A; default A
  (the build proceeds on A; B and C only change Clear and Off).
  **Plan corrections (the implementer rewrites `plan.md` c2 and c3):** C2.1: protocol 5 and new frames, not
  `Hello.streams` and a tagged `Push`; refusal at `Proof`; conversion of untagged rooms; data format 4 by new
  `log` kinds, marker-only migration, no `pre-migration/`, fixtures of formats 3 and 4; log compaction. C2.2: all
  and subset modes, per-stream cursors from `Ack` sequences, route by sealed stream id, progress from `bytes`,
  Cancel by reconnect, removal re-snapshots held streams; the c1 review items 1 to 7 land here, item 8 holds
  (no rewrite), item 9 is done (Frage ft2d C). C2.3: thumbnail source and fallback, `thumb` hash, outbox order,
  `BlobGet` at most 64, document rows only. C2.4: IndexedDB v2, keys, upgrade rule, never-evict rules, Keep =
  all mode. New C2.6: criterion 41's tagged-room half (it has no task). C3.1: `devices_list_recent.rs` on the
  devices list, not a `recent_list` stream; golden read by the c2 reader. C3.2: the off race rule and the
  per-cloud filter of 66. C3.4: criterion 59 holds on a login-required cloud too for a device of a linked group
  (Frage n3zg A); the product owner rewords "if that cloud does not require a login".
  **For the product owner (wording):** 46 (160 x 112 or 80 x 56, not 112 x 80), 48 (document rows), 103 (no
  copies; downgrade), 47 (the measure starts after unlock; the group room with its fonts is read whole there).
  **Order and risks:** server first (codec, store format 4, relay tags, refusal, compaction), then the desktop's
  all mode with per-stream snapshots and conversion, then the browser's subset mode and store v2, then
  thumbnails, then Recent. What can break c1 and c1b: "stored means acknowledged" now per stream (cursor from
  `Ack`, never at push); the whole-room snapshot path is replaced in tagged rooms; the browser runner stops
  holding every workspace whole (44c, 51 b and 56 are retested); every desktop of the group must be updated
  before a room is tagged, else it is refused with "This cloud requires a newer Curvyo." (protocol 4 builds of
  a1 to c1b included); a server rolled back to a c1 build serves a page that cannot open the v2 store
  (`VersionError`). Memory and size: a fetched document is assembled in wasm memory (parts of 4 MiB, messages at
  most 64 MiB); the conversion uploads each workspace once; Keep on a large workspace can hit the browser's
  quota (unmark and say so); the relay index gains 16 bytes per record. Tests: frame goldens, tag vectors,
  data-directory fixtures 3 and 4, a crash between compaction's temp file and rename, simulator tests for
  subset delivery, per-tag prune, conversion cut midway and old clients refused, a criterion 47 byte count in
  the simulator (20 documents of 1,000 objects, one opened at most 15 percent), the IndexedDB upgrade, the
  devices list golden with Recent, the thumbnail checks (hash, PNG signature, size, wrong document id).
- 2026-12-22, **answered 2026-12-22**: `ux-notes.md` 20.13 and 21.7 (architect; details in ADR 17n3 notes
  2026-12-22, "answers"). Proposals unless a customer question is named.
  - 20.13 A1: progress `min(done, bytes)`, held at the total until the fetch's `Pong`; a room is converted
    when its list's tag delivered a tagged snapshot or record; unconverted, or no `bytes` register:
    "Receiving..." without numbers.
  - 20.13 A2: a list is fetched at the first press on its workspace row, a Recent opening into it, or Save to
    cloud's folder pick, then kept; **not for Recent's names**; live connections only for the open and the
    kept workspaces; decision 3's "the File tab reads every list" is withdrawn.
  - 20.13 A3: confirmed; receiving runs outside the project gate, the switch takes the gate when complete and
    the 18.14 check runs then.
  - 20.13 A5: a workspace's list is never evicted (nor thumbnails).
  - 20.13 A7: confirmed; nothing is queued from an offline press.
  - 20.13 A9: **changed**: a stuck document leaves "Syncing n of m"; the header never says "Synced" while one is
    stuck and reads "Not in sync" when nothing ranks above it (Offline / full / store, then Syncing, then Not in
    sync, then Synced).
  - 20.13 A10: **outside Frage bk1e A** (near-view fetching shows which documents sit together in the sealed
    tree). Customer question **Frage 1hhm**, CLOUD-THUMB-FETCH: A near the view (criterion 48 as written) / B
    every thumbnail of a workspace right after its list, in tag order (nothing new to the cloud; at most 16 KiB
    per document once; 48 reworded) / C B up to 64 documents, A above. Recommendation B, **default B**.
  - 21.7 A1: the Recent entry carries the name and folders, sealed (`{w, at, n, f}`); a held list's name wins;
    no list is fetched for Recent; Recent is complete at unlock on a fresh or restored browser (49, 54).
    Rejected: fetching up to 12 lists at start (links up to 12 workspaces to one maker at every start; 12
    admissions against the per-source 16; up to about 1 MB).
  - 21.7 A2: an opening writes at once unless the document is already the newest entry, then at most once per
    60 s; 15 s coalescer, so 30 s holds.
  - 21.7 A3: confirmed; written exactly when the app binds the document to its workspace session.
  - 21.7 A4: confirmed; the relay socket checks no `Origin`, the Pages page has no CSP; a ticket is never
    fetched across origins (n3zg A).
  - **Frage enr4** (what Clear list and Remove erase, default A) now also covers the names and folders an entry
    carries: under A they stay, sealed, in the devices list's history.
