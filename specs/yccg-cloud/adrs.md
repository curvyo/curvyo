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

## Slices d and e, build design (2026-12-23)

Architect, on `story/cloud-d-e` at `ff10e049d` (`main` as of PR #749: relay protocol 5, data
directory format 4, subset mode, thumbnails, Recent). Written against `specification.md` criteria 67
to 108, 113 to 119, 124, 132 and ADRs 0035, 0070, 0071, 0107, m3wr, rz9m, 1zr0, k68q, zway, 0031, 7xv5.
Dated notes of the same day in ADRs m3wr, 0070, 0071, 0031, zway and rz9m point here. Everything
marked **(Proposal)** is the architect's, vetoable at the demo. Five customer questions came with it, **all answered on 2026-12-26**: Frage 3fhf A (one machine per
connector), yhjb A (rotation mid-job), 1tx9 C (no start warning in the app, the guide says it), tssy A
(operator-only room removal) and qa5n B (a pre-release tag pushes the image, §e.1); they are defined and
answered in `specification.md`, "Open questions" and "Answered". Nothing else needs the customer.
**Reconciled the same day** with `specification.md` and `ux-notes.md` 22 and 23 (§d.7): the stage
names below are the spec's single stage list (d1, d2a to d2c, d3, e1 to e3); §d.7 answers the UX
notes' and the product owner's open points; §d.2.2 now uses the audited `snow` crate.

**Numbers that change:** relay protocol **5 to 6** (channel frames, `Owner`, link kind `machine`);
`accounts/links.json` format **1 to 2** (kind word `machine`); data directory format **4 to 5**
(marker only); connector `clients.json` format **2 to 3**; `admin.log` and `jobs.log` gain a chain
header (`#chain v1`); new connector files `cloud/link.json` format 1, `cloud/identity.key`,
`cloud/keyring.bin`; machine record stream `format_version = 1` (ADR 0070 decision 1); the devices
list gains the map `machines` (`DEVICES_LIST_FORMAT_VERSION` stays 1, readers ignore unknown maps).
**Unchanged:** connector `CONFIG_FORMAT` (10; "cloud only" is `listen = "127.0.0.1:7447"`, §d.2.5),
connector protocol (`Hello.protocol` stays, every new message and field is additive), the `.curvyo`
container `format_version`. **No new crate; one new external dependency, `snow` 0.10** (Apache-2.0
OR MIT, in `curvyo-crypto-core`, §d.2.2); otherwise new edges only (§d.3). The machine record v1
carries the connector's LAN key hash and the devices-list entry the bound machine profiles (§d.7 A1).

### d.1 What exists today and what each criterion needs

| Crit. | State | Exists (where) | Missing (built in stage) |
|---|---|---|---|
| 67 | missing | CPace pairing over relay slots of 5 min (`curvyo-crypto-core/src/pair_channel.rs`, `curvyo-sync-core/src/pairing/`, `relay/pair_slots.rs` `PAIR_SLOT_LIFETIME_MS`); `curvyoctl` crate | enrol label, the connector as slot opener, machine welcome, machine room genesis, `Link{machine}`, `curvyoctl enrol` (d2c) |
| 68 | partly | LAN listener and `listen` key (`connector.toml`); no announcement on a loopback listen (`announce.rs:223`) | outbound link (d2b); "Cloud only" = loopback listen, app toggle (d3) |
| 69 | missing | browser stubs `connector_*` as `notInTheBrowser` (`frontend/src/platform/host.ts:415`) | wasm channel, `connectorTransport.ts`, Machines tab in the browser (d3) |
| 70 | missing (test) | relay stores no channel byte by design | marker test over data dir, logs, metrics, admin output, capture (d3) |
| 71 | missing | X25519 and ChaCha20-Poly1305 primitives (`agreement.rs`, `chacha20poly1305` 0.11) | Noise `KK` (d2a), failure text in the app (d3) |
| 72 | partly | a second `SubmitJob` with a held id is refused (`machine/arrival.rs:47` `knows`) | per-channel keys (d2a), ids seen in `jobs.log` (d2b) |
| 73 | partly | roles and the member start wait (`curvyo-connector-core/src/access.rs`, ADR 0071 decision 7); admission per room | role from the connector's own keyring replay; machine-room roles from the group role (d2b, d2c) |
| 74 | partly | relay closes a removed member's connections (ADR 0031 6a) | `reconcile` over machine rooms; connector closes channels on replay (d2c) |
| 75 | missing | keyring replay (`crypto-core/src/keyring/`) | heads in `Hello`/`Welcome`, `KeyringEntries`, `cloud/keyring.bin` against rollback (d2c) |
| 76 | partly | room linked to a disabled account refused `account-disabled` (`relay/gate.rs` `linked_refusal`) | link kind `machine`, connector state "owner disabled" (d2c) |
| 77 | missing | none | `Owner` frame, `enrol --replace` (d2c) |
| 78 | missing | 8 slots counted **before** authentication (`server_accept.rs:35`, `server.rs:30`); 3 tries per code | slot table (d1) |
| 79 | partly | state dir `0700`, `identity.pem` `0600` refused when readable (K14), unit `UMask=0077` | same rule for every new file; arguments, environment and log test (d1, d2b) |
| 80 | missing | tokens never expire (`clients.json` format 2 has `paired_at`) | format 3, expiry, renewal, Rotate (d1, rotation of the cloud identity d2c) |
| 81 | missing | plain append-only `admin.log`, `jobs.log` (`admin_log.rs`, `job_log.rs`) | chain, `log verify`, refusals logged, `log_heads` (d1) |
| 82 | partly | LAN disconnect drops only a job still arriving (`Hub::client_disconnected`) | the same for channels (d2b), "Connection lost" (d3) |
| 83 | partly | `Welcome` carries the version | the app's minimum and text (d3) |
| 84 | missing | presence by relay `Peer` frames; **no WebSocket keepalive in the server** (`curvyo-sync-server/src/socket.rs:91` only drops pings) | keepalive (d2a), `offline` answer (d2a), "Machine offline" (d3) |
| 85 | not buildable as written | `0177` is Draft (one machine per connector today) | Frage 3fhf (product owner), answered A on 2026-12-26: one machine room per connector enrols the connector; test of one listed machine (d3) |
| 86 | missing | grace rule (`gate.rs` `unowned_refused`) refuses an ownerless connector after the grace | a member of a machine-linked room acts for the link's owner (d2a) |
| 87 | partly | room deletion and tombstones, admin room list with connection counts | "machine" and "online since" in the admin list; connector state "cloud room deleted" (d2c) |
| 88 | missing | none | credit window, token bucket, Stop and Pause first (d2a, d2b) |
| 89 | partly | `curvyoctl` with status, jobs, audit, pair, revoke, reset | `enrol`, `cloud`, `rotate`, `log verify` (d1, d2c) |
| 90 | exists | a connector without `cloud/` behaves as today | test only (d3) |
| 91 | exists | rooms are separate; admission per room | test with two accounts (d3) |
| 92 | missing | none | path rule and indicator (d3) |
| 93 | partly | `jobs.log` names the sender | `Hello.client_name`, member fingerprint, `via=cloud` (d2b) |
| 94 | missing | none | penetration tests (d2a to d3) |
| 95 | missing | `docs/guides/connector-service-linux.md` | connector guide sections (d3, e) |
| 113 | exists (LAN) | J0: `Assembly::push`/`finish`, `check_whole` (`assembly.rs`, `job_list/stored.rs`); sender hash (`job_send.rs`) | the same over the channel; cut and flipped-byte tests (d2b) |
| 114, 115, 116 | partly | J1, J2, J4 for the LAN | channel half, owner reservation, harness (d1, d2b, d3) |
| 117 | exists (LAN) | `Status` read from the connector | cloud path (d3) |
| 118 | partly | configuration change refused while held or running (`hub/setup.rs`), `Shutdown` refused (`hub/exit.rs` `check_shutdown`) | `Enrol`, `--replace` refused the same way (d2c); "cloud only" is a `listen` change, already covered |
| 119 | partly | interrupted after a restart (J16, `job_list/stored.rs` `restore`) | second-signal path and end reasons in `jobs.log` (d1) |
| 124 | missing | one signal is awaited (`curvyo-connector-server/src/signals.rs`), `main.rs` stops at once, unit `TimeoutStopSec=15` | plan D1h1 to D1h4 (d1) |
| 132 | partly | warning text drafted in the working tree (plan D1i) | review, docs check (d1) |

### d.2 Design per missing part

#### d.2.1 Relay protocol 6: channels, `Owner`, the machine link (`curvyo-sync-core/src/frame/`, `relay/channels.rs`, `relay/gate.rs`)

Protocol 6, not 5: a protocol 5 relay refuses an unknown tag as `Refused{protocol}` and ends the
session (`relay/mod.rs:242`), so an app must know before it sends a channel frame. `PROTOCOL_VERSION`
6; `PROTOCOL_MACHINE` 6 (new constant, Appendix A). No frame of 1 to 5 changes. A protocol 6 client
that is refused `protocol` at `Hello` falls back to 5 as c2 falls back to 4 and has no cloud machine
(the app greys Enrol with "This cloud must be updated for machines", ux-notes 22.4, d3); the
connector speaks 6 only and stays on the LAN path (J3, its state `cloud-too-old`: the cloud speaks
an older protocol). A **machine room** (a room linked as `machine`, or one in which a connection
sent `Serving`) refuses a `Hello` below 6 with a valid proof with `protocol`, exactly as criterion
41 a and b say for a tagged room below 5 (no `protocol` answer before the proof) **(Proposal)**. No
honest client meets it: no build before protocol 6 knows the devices list's `machines` map, so none
ever dials a machine room; criterion 41 d's "machine rooms" are read so (§d.7 P2). **Order: servers
before apps.** A protocol 6 server admits protocol 1 to 5 everywhere else unchanged (criterion 41
as built); a protocol 6 app or connector on a protocol 5 server is refused `protocol` at `Hello`,
the app falls back to 5 and shows no cloud machine, the connector stays on its LAN listener.

Frames (little-endian; `channel` is a `u32` that numbers a channel **on this connection only**; the
relay translates numbers between the two connections and never shows one side's number to the
other):

| Tag | Dir | Frame | Body |
|---|---|---|---|
| `0x1b` | C to R | `ChannelOpen` | `channel u32 ‖ target MemberId [32] ‖ handshake [1..=65,535, rest]` |
| `0x1c` | C to R | `ChannelMsg` | `channel u32 ‖ bytes [1..=65,535, rest]` |
| `0x1d` | C to R | `ChannelClose` | `channel u32 ‖ reason u8` |
| `0x1e` | C to R | `Serving` | empty; sent once by a connector right after `Welcome` (a second one, or one outside a room: malformed) |
| `0x97` | R to C | `ChannelIncoming` | `channel u32 ‖ from MemberId [32] ‖ handshake [rest]` |
| `0x98` | R to C | `ChannelData` | `channel u32 ‖ bytes [rest]` |
| `0x99` | R to C | `ChannelEnded` | `channel u32 ‖ reason u8` |
| `0x9a` | R to C | `Owner` | `name [0..=255, rest, UTF-8]` |
| `0x13` | C to R | `Link` | unchanged layout; kind byte gains `3 = machine` (protocol 6 only; malformed below). **Note 2026-12-24 (review S7):** this row first said `2`; 2 is `room` since protocol 4 (`frame/codec.rs` `LinkKind::tag`), so the wire value of `machine` is 3 |

Channel reasons (`u8`, one enum both ways): 0 `closed`, 1 `offline`, 2 `gone`, 3 `rate`, 4 `limit`,
5 `too-large`, 6 `protocol`. Rules of the pure `relay::Channels` (sans-I/O, clock passed in):
- `ChannelOpen` is accepted only from an **admitted** connection, only to a `target` that has an
  admitted connection **in the same room**; otherwise `ChannelEnded{offline}`, one answer for "not
  a member" and "not connected", so nothing is learnt that the keyring does not already say (ADR
  m3wr decision 4: a non-member is never admitted and so cannot ask at all). The opener's number
  must not be open on its connection (else `protocol` for that number). The target's number is the
  next of a per-connection counter from 1, never reused while the connection lives. If the target
  identity has two admitted connections, the newest is the target.
- At most **16** open channels per connection (as opener or target, `CHANNELS_PER_CONNECTION`), at
  most **30** `ChannelOpen` per connection per minute (`CHANNEL_OPENS_PER_MINUTE`); beyond: that
  channel `limit` or `rate`, never the connection.
- At most **400** channel messages per second per connection, bursts **2,000** (above criterion
  88's 1,000-message flood, which the connector, not the relay, slows)
  (`CHANNEL_MESSAGES_PER_SECOND`, `CHANNEL_MESSAGE_BURST`); beyond, or when the other side's
  bounded outbox is full: that channel `rate` (both sides told), never the connection. An honest
  client never reaches it (the credit window of d.2.3 keeps at most 4 data messages in flight).
- A body over 65,535 bytes: that channel `too-large`. A frame for a number not open: `protocol` for
  that number.
- Either connection ends (close, removal, refusal, room deletion): every channel of it ends and the
  other side gets `gone`. A `ChannelClose{r}` reaches the other side as `ChannelEnded{closed}`.
- Nothing of a channel is stored, logged or counted per room; metrics get the gauge
  `curvyo_connections{kind="channel"}` only (rz9m decision 5).
- `Serving` marks its connection, in memory only, as the room's connector: the admin list's
  "online since" is that connection's admission time, and the room is known as a connector's room
  until the server process ends (criterion 87, §d.2.13). It changes no routing. A member can mark
  only a connection of its own in a room it is admitted to, so a false mark misleads the operator
  about that one room and nothing else.

**Machine link and admission** (criteria 76, 86; ADR zway note 2026-12-23): `Link{room, machine}`
from an admitted **admin** of the room whose connection acts for account `A`: an unlinked room is
linked to `A` as `machine`; a room linked to `A` as `room` becomes `machine`; anything else is
`linked-room` (the existing outcome). A proven member of a machine-linked room whose owner is
enabled is admitted **acting for that owner**, without a ticket and after the grace too (a new
branch before `unowned_refused` in `Access::proof_refusal`); its connection lives in that room
only, so it can create nothing (a genesis is a new room on another connection). Why a link kind
and not a general rule: "every member of a linked room acts for its owner" would let collaborators
of a shared workspace use the cloud without a login after the grace, which b2 decided against.
`links.json` format 2 writes the kind word `"machine"`; a format 1 file reads unchanged; the file is
written as 2 only when it holds a machine link (**Proposal**, as `"old"`). Data directory format 5
(marker only, ADR rz9m note 2026-12-23) keeps a format 4 binary from reading a file it would call
damaged.

**`Owner` frame** (criteria 67, 77; amends ADR m3wr decision 3): sent right after `Welcome` to
every protocol 6 connection admitted to a **machine-linked** room, with the link owner's display
name (k68q decision 4; empty when login is `off`); again when the name changes. Not sent in any
other room, so a workspace collaborator never learns an account name from it (the leak m3wr
decision 3 accepted is gone). The relay `Welcome` keeps its 24 bytes in every protocol: the
planned `owner_len ‖ owner` tail of m3wr decision 3 is **not built** (a protocol 4 or 5 decoder
reads trailing bytes as malformed); security document E4 says so.

**Keepalive** (criterion 84; ADR 0031 note 2026-12-23): the server sends a WebSocket Ping every
**20 s** on every socket and closes a socket from which nothing (a frame, a Pong) arrived for **50 s**
(`KEEPALIVE_PING`, `KEEPALIVE_DEAD` in `curvyo-sync-server/src/socket.rs`); the others in the room get
`Peer{left}`. A connector whose host sleeps is "offline" within 50 s. Browsers answer pings by
themselves; the desktop's webview socket too.

#### d.2.2 The end-to-end channel: Noise `KK` (`curvyo-crypto-core/src/noise.rs`)

`Noise_KK_25519_ChaChaPoly_SHA256`, Noise revision 34, **by the `snow` crate** (reconciliation of
2026-12-23, replacing the first text "written on the primitives already locked; no `snow`"), with
`noise.rs` a thin pure wrapper that fixes the one pattern, the prologue, the payload rule and the
entropy (the API below is unchanged).

**Why `snow` and not our own code** (the first text rejected `snow` for pulling `blake2` and
`aes-gcm`; checked against crates.io on 2026-12-23, that reason does not hold):
- *Audited and maintained:* one security audit by Trail of Bits (minor findings, per its README);
  tracks Noise revision 34 (all of it but `fallback`); used widely; releases 0.10.3 and 0.9.7 on
  2026-12-01. Its one advisory, RUSTSEC-2024-0011 (an unauthenticated nonce increment), is fixed
  since 0.9.5. A hand-written state machine has had no audit at all, and the handshake is exactly
  the part ADR 0008's review rule worries about.
- *Licence:* Apache-2.0 OR MIT, inside `deny.toml`'s allow list.
- *wasm32 and core rules:* `no_std` with `alloc`; we take `default-features = false`, features
  `use-chacha20poly1305`, `use-sha2`, `use-curve25519` only. Its normal dependencies are then
  `subtle` 2 (locked), `chacha20poly1305` 0.11 (locked), `sha2` 0.11 (locked, the line
  `curvyo-crypto-core` uses) and `curve25519-dalek` 5.1 (locked); `rustc_version` (build, locked).
  So `Cargo.lock` gains the one package `snow`. Not enabled: `getrandom`, `aes-gcm`, `blake2`,
  `blake3`, `p256`, `ring`, Kyber, `std`. So `rand_core` and `getrandom` still stay out of the
  core crate (its rule: callers pass every byte of entropy).
- *Entropy without an RNG:* a resolver of our own in `noise.rs` hands snow its built-in 25519,
  ChaChaPoly and SHA-256 and, as the random source, a value holding exactly the 32 caller-passed
  ephemeral bytes; a second draw is an error (a `KK` side draws once). Implementing snow's resolver
  and random traits is not a trait of ours (§5's rule is about our own traits).
- *Gate:* the first commit of stage d2a adds `snow` and must show `cargo deny check` green and
  `cargo build -p curvyo-crypto-core --target wasm32-unknown-unknown` green (the CI job). If
  either fails, or the reviewer's point (3) below fails, the hand-written construction this section
  described first is the fallback (on `hkdf`, `chacha20poly1305`, `curve25519-dalek` and `sha2`,
  all locked) and the decision is recorded here. The PR names `snow` with its licence and reason.

**What a reviewer checks** (ADR 0008's focused review, before the d and e PR): (1) the wrapper
builds exactly this protocol name and no other, from constants, and refuses any other pattern; (2)
the prologue bytes and the payload `0x01` both ways, and that a handshake message with another
payload or length fails; (3) what snow wipes on drop: `snow` does not depend on `zeroize`, so the
reviewer reads its `Drop` impls for the handshake and cipher states; whatever stays in memory is
written into the security document §9 (memory of an app or connector process; in wasm wiping is
best effort anyway); (4) the static keys passed come from the machine room keyring replay, never
from the relay frame; (5) a transport message is opened strictly in order and any failure ends the
channel (no retry with another nonce); (6) the version in `Cargo.lock` is not below 0.10.3 and the
`cargo deny` advisories pass.
- Protocol name (32 bytes, so `h` = the name itself); `ck = h`; `MixHash(prologue)`; pre-messages
  `MixHash(s_i)`, `MixHash(s_r)` (the two identities' X25519 keys from the machine room keyring).
- Prologue: `"curvyo-connector-channel-v1" ‖ room id [16] ‖ relay URL text` (C15 as written; the
  label and the id have fixed lengths, so the URL runs to the end). The URL text is the canonical
  relay address both sides stored at enrolment (d.2.4), byte for byte.
- `-> e, es, ss` with payload `0x01` (channel version 1); `<- e, ee, se` with payload `0x01`. Any
  other payload, length or tag: the handshake fails. There is no version negotiation, so nothing
  can be downgraded; a later version is a new label.
- `Split()`: `c1` initiator to responder, `c2` back. Transport messages at most 65,535 bytes
  (`NOISE_MAX_MESSAGE`), so a plaintext of at most 65,519. Counter at `2^64 − 1`: the channel
  fails (unreachable). No rekey: a channel lives one app session.
- Pure API (no RNG, no clock): `Initiator::start(own: &IdentityKeys, peer: &Identity, prologue,
  ephemeral: [u8; 32]) -> (Initiator, msg1)`, `Responder::accept(own, peer, prologue, ephemeral,
  msg1) -> (Responder, msg2)`, `Initiator::finish(msg2) -> Transport`, `Transport::{seal, open}`.
  `open` takes messages strictly in order: a replayed, reordered, dropped or altered message fails
  AEAD and the caller tears the channel down. Our own key buffers (the static key copy, the
  entropy) are zeroised on drop; snow's states as the reviewer's point (3) finds.
- **Replay of the first message** (Noise's own property for `KK` message 1): a hostile relay can
  replay an old `ChannelOpen`; the responder answers and learns nothing, the replayer cannot read
  message 2. So message 1 carries no command, and the connector counts a channel as authenticated
  only at the **first transport message of the initiator** that opens (d.2.5).
- Tests (they hold the implementation whichever code runs inside): the published vectors for
  exactly `Noise_KK_25519_ChaChaPoly_SHA256` from the cacophony vector file (the implementer copies
  only those entries to `curvyo-crypto-core/tests/fixtures/noise_kk_vectors.json` with the source
  URL, commit and the file's licence line, and checks the licence permits the copy; snow's own
  vector tests use the same file), each run through `noise.rs` with the vector's fixed ephemerals
  passed as our entropy, comparing every handshake and transport ciphertext byte for byte; our own
  golden vector with the real prologue (`curvyo-connector-channel-v1`, a fixed room id and URL) and
  payload `0x01`, generated once and frozen; replay, reorder, drop, flipped bit, swapped static key
  (the connector's key replaced by another identity's: message 2 fails), wrong prologue (another
  room or URL: fails), payload version 2 (fails), a second entropy draw (error).

#### d.2.3 The channel layer inside Noise (`curvyo-sync-core/src/channel.rs`, one pure module for both ends)

Each Noise plaintext is one record `kind u8 ‖ body`:
- `0x01 More`: a part of a `curvyo-connector-core` JSON frame, more follow; `0x02 Last`: the last
  (or only) part. Reassembled at most `MAX_FRAME_BYTES` (1 MiB, `codec.rs`), else the channel ends
  `too-large`. So core's frames, the 256 KiB chunks and the 64 MiB job stay as they are (ADR 0070).
- `0x03 Credit`: body `n u16`, grants `n` more `More`/`Last` records. Each side starts with a credit
  of **4** for the other (`CHANNEL_WINDOW`), so at most 4 data records (about 256 KiB) are in
  flight: the bound on how long a Stop can wait behind job chunks on the wire (criterion 88).
- `0x04 Priority`: a whole frame in one record, sent at once even with no credit and consuming
  none; only `Stop` and `Pause` are sent so (the connector checks the `type` and ends the channel
  `protocol` for anything else). The receiver handles it before every queued frame (connector: the
  link thread hands it to the hub directly, d.2.5). Any other kind: the channel ends `protocol`.
- Credit binds an honest sender; the receiver does not trust it: data records beyond the credit
  are queued, at most **1,024** records and **4 MiB** per channel (`CHANNEL_QUEUE_RECORDS`,
  `CHANNEL_QUEUE_BYTES`), and read at the pace below; beyond either bound the channel ends `rate`.
  So criterion 88's flood of 1,000 messages in one second is read at 50 per second, the
  connector's memory stays bounded (at most 32 MiB for 8 channels), and a Stop or Pause in the same
  second passes every queued record.
- The receiver grants credit as it hands frames on, at most **50 per second** with bursts of
  **200** (ADR m3wr decision 8, `CHANNEL_FRAMES_PER_SECOND`, `CHANNEL_FRAME_BURST`): above that the
  sender is slowed, never closed, and a running job never waits for it (J13).
- A channel that has not completed its handshake and first transport message within **10 s** ends
  (`CHANNEL_HANDSHAKE_MS`). The caller passes the time.
- API: `ChannelEnd::{initiate, accept}`, `receive(bytes, now) -> Vec<Event>` (`Frame(String)`,
  `Priority(String)`, `Ready`, `Ended(reason)`), `send(json)` and `send_priority(json)` returning the
  Noise messages, `tick(now)`. Used by
  `curvyo-editor-wasm` (app) and `curvyo-connector-io` (connector); tests with both ends in one
  process.

#### d.2.4 Enrolment and the one-time code (criteria 67, 85, 89; ADR 0070 option A, ADR 0071 decision 5)

**Note 2026-12-24 (review 1 M1, architect review 2 S1):** the enrolling device pins the room's
member list to the genesis it signed (`machines.<room>.genesis`, §d.7 A1's note), and a signed-in
enrolling device links the room as `machine` on the founding connection (UX review S1, same note); a room
enrolled without that link is linked by a later signed-in session of its admin (2026-12-24, same `Link{machine}`).
The joiner hears only "wrong" for a wrong code; the app counts its own wrong codes per slot and
says the tries left from them (UX review M2).

The connector **opens** the pairing slot (so the code comes from `curvyoctl` at the connector, ADR
0071 decision 5) and the app **joins**; the app, not the connector, makes the room, so after the
confirm the **joiner** sends the room id. Changes to the pairing code: `PairStart::new` takes a
`PairContext` enum, `Device` (`curvyo-pair-v1`, unchanged bytes) or `Machine`
(`curvyo-enrol-machine-v1`), which replaces the context in the channel id, every HKDF info, the seal
associated data and the hello signature; so a device code never completes a machine enrolment and
the reverse (ADR 0070). New `PairChannel::machine_welcome_message(room, genesis_hash)` sealed with
the **joiner's** seal key, `PairMessage::Welcome` body `room [16] ‖ genesis entry hash [32]`, opened
by `open_machine_welcome`; device pairing keeps its opener-sealed `Welcome{room}`. The relay slots
are unchanged (5 minutes, one joiner at a time, `locked` after a failed confirm, ADR 0040 decision 3).

Flow (every step names who acts):
1. Owner on the host or the LAN: `curvyoctl enrol <connector> --cloud <address>`. `curvyoctl`
   canonicalises the address with `curvyo-sync-core::server_address` (the same function the apps
   use, so the text bound into CPace and the Noise prologue is the apps' text) and sends the owner
   call `Enrol{url, replace: false}` over its TLS connection. Refused on a channel
   (**Proposal**: management that can lock an owner out stays on the LAN or the host; also `Reset`,
   `ApplyConfig`, `Shutdown`, `IssueCode`), refused while a job is held, running or paused (J10,
   criterion 118: "A job is running; the cloud is changed after it."), refused `already-enrolled`
   when `cloud/link.json` exists and `replace` is false.
2. Connector: `check_encrypted(url)` (7xv5; `ws://` only to loopback, else `EnrolFailed{not-encrypted}`
   with criterion 125's text); makes a fresh cloud identity (64 bytes from `ring::rand::SystemRandom`,
   kept in memory); dials the pairing socket (d.2.5's TLS client); `PairOpen`; on `PairSlot` it draws
   the secret, forms the ADR 0040 `PairCode` and answers `EnrolCode{code, expires_in_s}`; `curvyoctl`
   prints the code and "valid for 5 minutes; type it in Curvyo: My devices, Add machine". The code is
   in no log (`admin.log` writes `enrol-code-issued`).
3. App ("Enrol" in the Connectors section, ux-notes 22.3; only on a device that is an admin of its
   device group, §d.7 A7): `PairJoin`, CPace under `Machine`, confirm, sealed hellos (the
   connector's carries its cloud identity, its name and, when it listens on the LAN, the SHA-256 of
   its TLS SPKI). Both show the four check words and the other's fingerprint, both the **identity
   fingerprint** in `0096`'s 16-character form (`Identity::fingerprint`, the same function for
   devices and the connector; never the TLS key's hex, §d.7 A3): the app on screen, the connector
   by the pushed message `EnrolCheck{words, app_fingerprint}` that `curvyoctl` prints.
4. The maker compares and presses **Pair** in the app (entering the code alone does nothing,
   criterion 67). The app then, on its own connection to the cloud: genesis of a new machine room
   (admin: this device; owner by its ticket or group, n3zg A), `AddMember{connector, member}`,
   `Link{room, machine}` when the cloud has accounts, the sealed machine record v1 (name, connector
   identity, `lan_spki_sha256` or absent, assigned workspaces `[]`), the devices list entry
   `machines.<room hex> = {label, profiles: []}` (§d.7 A1); waits
   for the `Pong` that closes those writes; then sends the machine welcome over the pairing channel
   and closes the slot. `reconcile` adds the group's other devices afterwards (d.2.6).
5. Connector: opens the welcome, writes `cloud/` (identity key, `link.json` with url, room and the
   genesis hash, `keyring.bin` empty) into a temporary directory and renames it into place (one
   step: either enrolled or not), connects to the room (d.2.5) and checks the keyring: the genesis
   entry hash equals the welcome's, the genesis admin is the app identity of the hello, it itself is
   a member. Then `Enrolled{room_short, owner}`; else it deletes `cloud/` and answers
   `EnrolFailed{mismatch}`. A cloud merely unreachable after the welcome leaves the enrolment in
   place (state `connecting`).
6. Every end is answered: `EnrolFailed{expired | wrong-code | mismatch | not-encrypted | cloud-too-old |
   cancelled | job-running | already-enrolled}`; `curvyoctl` Ctrl-C sends `CancelEnrol`, which closes
   the slot. `admin.log`: `enrol`, `enrolled room=<8 hex> app=<fingerprint>`, `enrol-failed reason=`.

New `curvyo-connector-core` messages (additive, goldens): `Enrol{url, replace}`, `CancelEnrol`,
`EnrolCode{code, expires_in_s}`, `EnrolCheck{words, app_fingerprint}`, `Enrolled{room_short, owner}`,
`EnrolFailed{reason}`, `GetCloud`, `Cloud{url, room_short, owner, state, since}` with `state` one of
`none`, `connecting`, `linked`, `owner-disabled`, `deleted`, `removed`, `cloud-too-old` (the cloud
speaks a protocol below 6), `not-encrypted`, `rotation-pending`. `curvyoctl`: `enrol`, `cloud` (show owner and state), `rotate`, `log verify`.
All `curvyoctl` texts in `texts.rs`.

Several machines (criterion 85, Frage 3fhf of the product owner, answered A on 2026-12-26): slice d enrols the
**connector**, never a machine: one machine room per connector, its machine listed from `Welcome`
and `Status` as on the LAN, so `0177`'s machines later need no change to the enrolment, the room
or any message of d; the tester checks exactly one machine is listed. A machine's error is a hub
event, never a link event, so it cannot close the cloud link.

#### d.2.5 The connector's outbound link, its room and its channels (criteria 68, 72, 73, 79, 82, 84, 88, 93; ADR m3wr decision 2)

Module `curvyo-connector-io/src/cloud/` (one file each): `files.rs` (the `cloud/` files),
`tls_client.rs` (rustls client config), `link.rs` (the thread: dial, reconnect, frames),
`channels.rs` (channel table and sessions), `keyring_store.rs` (`keyring.bin`). The room logic is
pure in `curvyo-sync-core/src/client/machine_member.rs` (admission, keyring replay against the
stored entries, channel accept rules), so the simulator tests it without sockets.
- **Runs** only in configured mode with `cloud/link.json` in state `linked`, `connecting`,
  `owner-disabled`, `cloud-too-old` or `rotation-pending`; never in maintenance or foreground mode
  (foreground gets no cloud, **Proposal**).
- **Transport:** before every dial `check_encrypted(url)`; a `wss://` URL is dialled with
  `tungstenite` 0.30's client handshake over `rustls::StreamOwned<ClientConnection, TcpStream>`,
  TLS 1.3 only (the crate's features, ADR 0035 §2), SNI from the host, roots from
  `rustls-native-certs` loaded at each dial (an operator CA installed on the host is trusted, ADR
  m3wr decision 2; never `webpki-roots`); a certificate error is logged with the server name and
  retried with backoff. `ws://` only to loopback (tests, an operator's tunnel).
- **Reconnect:** 1 s doubling to 60 s, each wait times a factor drawn uniformly in [0.5, 1.5)
  (`SystemRandom`); back to 1 s after an admission that held 60 s. Refusals: `protocol` ->
  `cloud-too-old`, retried every 60 s; `account-disabled` -> `owner-disabled`, every 60 s; `deleted` ->
  `deleted`, written to `link.json`, no more dials; `not-a-member` or `removed` -> `removed`, the
  same; `login-required` (a cloud that turned login on while the room was unlinked, after the
  grace) -> every 60 s until an owner's app links the room (b2's link step covers machine rooms).
  Each state change is one console line and one `admin.log` line.
- **Member session:** `Hello{protocol 6, room, since_seq: u64::MAX}` (the connector reads no
  records), `Proof`, then keyring entries, `Welcome`, the connector's `Serving` (d.2.1), `Owner`,
  `Peer`, channel frames; `Ping` every
  20 s and a dead link after 50 s without a frame (the keepalive of d.2.1 from the other side). The
  relay's keyring must **extend** `keyring.bin` (every stored entry present): otherwise the
  connector accepts no channel, logs "the cloud served an older member list" and keeps trying
  (rollback protection for criterion 75). New valid entries are appended to `keyring.bin`
  (`len u32 ‖ entry`, `fsync`, `0600`) before they take effect.
- **Channels:** `ChannelIncoming{from}`: `from` must be a current member by the connector's own
  replay, else `ChannelClose{protocol}` and `admin.log` `channel-refused reason=not-a-member`
  (criterion 73; the relay's admission is defence in depth). At most **4** channels in handshake at
  once (`CHANNELS_PENDING`), each ended after 10 s; at most **8** authenticated channels
  (`CHANNELS_MAX`) of which the eighth only for an **admin** (J7). Authenticated means: the Noise
  handshake finished and the initiator's first transport message opened (d.2.2). Role by the replay:
  admin -> `Role::Owner`, member -> `Role::Member` (ADR 0070 decision 2); `Pair` and `Auth` on a
  channel answer `UnknownType`.
- **Sessions:** each authenticated channel runs the existing session loop of `session.rs` on its own
  thread; the loop is generalised from `Socket` to an enum `Link { Tls(Socket), Channel(ChannelPipe) }`
  (two variants, no trait), `ChannelPipe` being two bounded `mpsc` queues to the link thread, which
  holds every Noise state. `Priority` frames go from the link thread straight to
  `Hub::handle_message` (criterion 88). A channel's end, a lost link or a closed room is
  `Hub::client_disconnected` for that peer, exactly as a LAN socket's end (J1, J2: a job still
  arriving is abandoned, a held or running job is untouched).
- **Peer and log** (criteria 93, J5): `curvyo-connector-core::Peer` gains `member: Option<String>`
  (64 hex, additive) and the channel peer's `name` is the `Hello`'s new optional `client_name`
  (at most 64 characters, control characters dropped; self-declared) followed by the first group of
  its fingerprint, e.g. `Marc's browser (K3QF)`; `jobs.log` adds `via=cloud` and `member=<8 hex>`.
- **Job ids seen** (criterion 72): at start the hub reads the job ids of the last 4,096 `jobs.log`
  lines and `jobs/list.json` into a set passed to `Machine` (pure; `Machine::knows` consults it), so
  a replayed `SubmitJob` of a finished job is refused `Busy` and a replayed `Start` of it
  `UnknownJob`; a replay inside a channel already fails AEAD and across channels the keys differ.
  **Note 2026-12-24 (architect review 2 S1; review 1's accepted Proposal):** as built the seen job
  ids are kept in memory from the connector's start (each `SubmitJob` and finished job adds its id),
  not read from `jobs.log` and `jobs/list.json` at start; a replay after a connector restart meets
  the job list and `Machine::knows` as before.
- **"Cloud only"** (criterion 68): no new key. The app's switch writes `listen = "127.0.0.1:7447"`
  (configuration change, refused while a job runs, J10); `curvyoctl` on the host still works over
  loopback, a LAN port scan finds nothing, and the announcer already announces nothing on a
  loopback listen. Switching back writes `0.0.0.0:7447`. `CONFIG_FORMAT` stays 10 (plan D2d's
  "`CONFIG_FORMAT` 4" is withdrawn).
- **Secrets** (criterion 79): `cloud/` is `0700`; `identity.key` (64 raw bytes), `link.json`,
  `keyring.bin` and a pending `next-identity.key` are created with `OpenOptions::mode(0o600)` before
  the first byte; the start refuses any of them readable by group or others, as `identity.pem` is
  today. Nothing secret on the command line or in the environment: the cloud address is not
  secret and lives in `link.json`.
- **Edges:** `curvyo-connector-io` gains `curvyo-sync-core` (frames, `check_encrypted`, channel
  layer, machine member), `curvyo-crypto-core` (identity, Noise, keyring) and
  `rustls-native-certs` (locked through `curvyo-storage-io`); the `dependency-edges` CI job lists them.

#### d.2.6 Owner binding, roles and removal (criteria 73 to 77, 86, 91)

- **Who is owner:** the cryptographic owners are the machine room's admins; the account owner is
  the room's link (d.2.1), shown by the `Owner` frame on the connector's console ("Owner: <name>
  (cloud <host>)", once per change) and in the app. `reconcile` (`curvyo-sync-core/src/devices.rs`)
  treats every devices-list `machines` entry like a switched-on workspace with one difference: a
  group device gets **its own role in the device group** in the machine room, not the writer's role
  (DEV-ROLE A stays for workspaces), so a device-group admin is owner and another group device is a
  member (criterion 73's Proposal); `WorkspaceInput` gains `machine: bool`. Non-group members (the
  connector, shared persons of ADR 0070 2a, not built in this slice) are never removed by the device
  rule. Sharing a machine through a workspace (ADR 0070 2a) is not in slice d **(Proposal; no
  criterion asks for it)**.
- **Removal** (74): "Remove device" in My devices removes the device from the group; `reconcile`
  on any admin device writes `RemoveMember` and `NewEpoch` in each machine room; the relay closes
  the removed identity's connections at once (6a), so its channels end with `gone`; the connector,
  replaying the entry, closes that identity's remaining channels. **Its LAN pairing too, with no
  dialog** (reconciliation 2026-12-23; the first text offered "Also revoke its local-network
  pairing" in a removal dialog that does not exist, ux-notes D11): an app that is a member of the
  machine room sends its member id (64 hex, optional, additive) in its LAN `Auth`; the connector
  stores it on that client's entry (`clients.json` format 3, optional `member`); replaying a
  `RemoveMember` of that id revokes those entries and closes their connections, logged
  `revoked reason=removed member=<8 hex>`. The id is self-declared: a false one can only get its
  own sender revoked. A LAN pairing that never sent a member id (an app outside the group) is
  untouched, as before **(Proposal)**. A job the device started runs on; J5 clears `run_next_by`
  of its waiting jobs; no Stop is offered in the removal (ADR m3wr note 2026-12-23, J5).
- **Withholding cloud** (75): d.2.7.
- **Disabled or deleted account** (76): the relay refuses the room `account-disabled` (or `deleted`
  while the account is being deleted) at `Proof` and closes open connections at the gate change
  (`standing_refusal`); the connector enters `owner-disabled`: console "The owner's account on this
  cloud is disabled; remote use is off, the local network works", no channel, so no remote start;
  `Cloud.state` tells LAN apps. It comes back when the account is enabled (the next dial is
  admitted) or after a fresh enrolment. A running job is untouched.
- **Moving to another owner** (77): `curvyoctl enrol --cloud <address> --replace` by a LAN owner,
  refused while a job is held, running or paused (J10). It runs Rotate credentials' LAN half
  (d.2.9: new TLS key, every token invalid, the caller gets a fresh one), then, while still
  admitted to the old room, writes the keyring entry `RemoveMember{itself}` (a self-removal, valid
  by `keyring/validity.rs`, ADR 0041) and waits at most 10 s for the relay's `Pong`, deletes
  `cloud/`, closes the old room's link (the old owner's devices lose every channel at once), then
  enrols as d.2.4. The old group's devices see the connector gone from the room's keyring and show
  "Enrolled elsewhere" with Remove for an owner (ux-notes 22.4, §d.7 A4); when the old cloud was
  unreachable the entry is not written and they show "Offline" until an owner removes the row. The
  old machine room stays on the cloud until then.
- **Login required** (86): the machine link makes the connector's admission independent of a
  ticket; a machine room made on a cloud without accounts is unlinked, admitted during the grace
  like every room, and linked by the owner's app at its link step (b2), after which it is admitted
  after the grace too.
- **Two makers** (91): one machine room per connector, each in its owner's group; admission is per
  room, `ChannelOpen` only inside a room, the admin view shows no names of machines; the test runs
  two accounts and two connectors and checks each sees nothing of the other.

#### d.2.7 Freshness against a withholding cloud (criterion 75; amends ADR m3wr decision 5)

The heads travel in the connector protocol, not the Noise payload, so the same rule works on the
LAN path (75 asks for "through the cloud or on the LAN") and message 1 stays command-free:
- `Hello` gains optional `keyring_heads: [hex64, ...]` (the app's heads of the machine room keyring,
  ascending); `Welcome` gains `keyring_heads` (the connector's, as m3wr decision 5 fixed) and
  `log_heads` (d.2.10). Both absent outside a machine room.
- New message `KeyringEntries{entries: [base64]}` (E3 entries, at most 256 per message), sent by any
  app that holds entries the connector's heads lack, on either path; the connector validates them by
  its replay (signatures, admin rules, extension of `keyring.bin`), appends them and applies them:
  a removed identity's channels close at once.
- A **start** (`Start`, `Resume`, `Frame`, `Home`, motion, ADR 0070 decision 2's list) on a channel
  from a peer whose `Hello` named a head the connector does not hold is refused with the new
  `ErrorCode::KeyringBehind` ("This machine waits for your latest change"); the app then sends
  `KeyringEntries` and repeats the start once. Stop, Pause and status are never refused for it.
  LAN peers authenticate by token, so the wait applies to channel peers only.
- The owner's app compares heads at every `Welcome` and shows "This machine has not seen your
  latest change" while the connector's heads lack entries it could not deliver.
- Residual as ADR m3wr decision 5: a withholding cloud together with a stolen owner device while no
  honest owner device connects.

#### d.2.8 Connection slots on the LAN listener (criterion 78; ADR m3wr decision 6)

A pure table `curvyo-connector-io/src/slots.rs` (`Slots`, time passed in): `UNAUTHENTICATED_PER_ADDRESS
= 2`, `UNAUTHENTICATED_TOTAL = 16`, `UNAUTHENTICATED_MS = 10_000`, `MAX_CONNECTIONS = 8` (now
authenticated only). The accept thread asks the table before the TLS handshake and closes an
over-limit socket at once (no TLS, no byte). A connection is unauthenticated from accept until a
valid `Auth`, a finished `Pair`, or, in maintenance mode, the end of the window's call; it is closed
10 s after accept unless authenticated (the deadline covers the TLS handshake, so a slow-loris TLS
peer is cut too). On `Auth`: with 7 authenticated a non-owner is answered `Error{Busy}` and closed;
with 8 everyone is. An existing connection is never closed for a new one (J7). The maintenance
setup form of the app opens one connection per call (`useConnectorSetup.ts`; the implementer checks
this, it is a risk for `0128` and `crx6`). Test: 100 idle sockets from one address, then an
authenticated client connects, counted by events, not wall time.

#### d.2.9 Tokens, renewal and Rotate credentials (criterion 80; ADR m3wr decision 6)

- `clients.json` **format 3**: per client `issued` (RFC 3339 UTC, when the current token was made;
  a format 2 entry reads `issued = paired_at`), and optional `next_sha256` with `next_issued` while a
  renewal waits. Golden files for 2 read as 3 and for 3. Written as 3 at the next change.
- Constants in `curvyo-connector-io/src/token.rs` (Appendix A): `TOKEN_LIFETIME_DAYS = 90`,
  `TOKEN_RENEW_AFTER_DAYS = 45`.
- At `Auth` only (J4): the token matches `token_sha256` or `next_sha256` (constant-time compare of
  the hashes as today). A match of `next` makes it the current token. Expired when `now >= issued +
  90 days` by the connector's UTC clock: `Error{TokenExpired}` (new code), `admin.log`
  `auth-failed reason=expired`; the app says "Pair this computer again" and an owner issues a code.
  A clock behind the issue date counts as age 0. This is the only wall-clock rule in the connector
  and it is not on the job path (J14); a host clock set years ahead expires every token (guide).
- Renewal: after a valid `Auth` with a current token 45 days or older and no `next` waiting, the
  connector stores `next_sha256` and sends `TokenRenewed{token}` (additive); the app replaces its
  stored token. Until the new one is used once, the old one stays valid to its own 90 days, so a
  renewal lost on the wire locks nobody out.
- **Rotate credentials** (owner call `Rotate`, from the app on either path or `curvyoctl rotate`;
  allowed while a job runs, J12, which is the customer's answer A to the product owner's Frage yhjb
  (2026-12-26; B and C, a refusal in `Hub` or a path check, were declined)): (1) a new TLS key and certificate (`identity.pem` by temporary file
  and rename); (2) every token removed from `clients.json`; the answer is `Rotated{token?,
  spki_sha256, identity_next, unpaired: [{name, role}]}`: a **LAN caller** (an app or `curvyoctl`)
  gets a fresh `token`, replaces its stored token and pin, and is the only paired client
  afterwards; a **caller through the cloud** gets no token (it reaches the connector by the
  machine room) and its own LAN pairing, if any, ends like the others; `unpaired` lists the
  clients whose pairing ended, taken from `clients.json` in the same step (so no race with a
  separate `ListClients`), the caller excluded when it got a token (§d.7 A5); (3) every other LAN connection and every
  channel closed (the job goes on); (4) a new cloud identity in `cloud/next-identity.key` and state
  `rotation-pending`; the connector's `Welcome` carries `rotation_next: "<128 hex identity>"`; the
  first **admin** device with a channel (the caller itself when it rotates through the cloud) writes
  `AddMember{next, member}`, the rewritten machine record (connector identity = next,
  `lan_spki_sha256` from the connector's `Welcome` field of that name, additive), then
  `RemoveMember{old}` in the machine room, in that order (so no app checks the new
  identity against an old record and shows "Not verified"). **Note 2026-12-24 (review S7):** this
  text first listed a `NewEpoch` after the removal; the switch-over writes none
  (`curvyo-editor-wasm/src/machine_room/rotation.rs`), because the connector holds no wrap and
  never an epoch key, so a new epoch would protect nothing from the old identity; the relay then
  closes the old identity's connection and the connector reconnects as the new identity
  (`next-identity.key` renamed to `identity.key` once the new identity is admitted). While pending,
  only admin channels are accepted. When a LAN rotation happens with no owner device online, the
  cloud half waits for the next owner app; `curvyoctl rotate` prints "The cloud identity changes when
  an owner's Curvyo app next connects" **(Proposal)**. The app and `curvyoctl` show `unpaired` as
  "Must pair again" (ux-notes 22.9, 22.12). A copied token used after rotation is
  `auth-failed reason=unknown-token`. The same `lan_spki_sha256` rule keeps the record current
  after a LAN-only rotation: an owner app whose channel `Welcome` carries a `lan_spki_sha256` that
  differs from the record rewrites the record (the value comes through the Noise channel from the
  connector's keyring identity, so it is the connector's word).

#### d.2.10 Hash-chained logs and `curvyoctl log verify` (criterion 81; ADR m3wr decision 6)

- Each of `admin.log` and `jobs.log` gets, at the first start of this version, a header line
  `#chain v1 id=<32 hex>` (16 random bytes) appended after whatever it holds; every later line ends
  with ` n=<decimal from 1> prev=<64 hex>`, `prev` being the SHA-256 of the previous line's bytes
  without its newline (the header for line 1). `n` tells a removal (a gap) from a change (a hash
  mismatch with continuous `n`) and an insertion (a repeated or decreasing `n`).
- Pure check in `curvyo-connector-core/src/log_chain.rs`: `verify(text) -> Report{before_chaining,
  verified, first_break: Option<Break{line, kind: Changed | Removed | Inserted}>}`, used by
  `curvyoctl log verify` (`--state-dir <dir>` reads the files on the host; `<connector>` reads them
  over the connection with `GetLog`), by the desktop host and by wasm. Exit 0 intact, 1 a break.
- Heads: `Welcome.log_heads = {"admin": {"n", "hash"}, "jobs": {...}}` (the last line's `n` and
  SHA-256; the header's when no entry). The owner app keeps the last pair per connector and asks
  `GetLogSince{log, n}` (new, owner only, at most 1,000 lines per answer, paged); it checks that line
  `n` hashes to the held head and the chain runs to the new head, else it shows "The connector's
  <admin or job> log was changed after <date>".
- Logged with time, source and reason, never a secret, code, token or key: `pair-failed` (address,
  reason), `auth-failed` (address, `unknown-token` or `expired`), `channel-refused` (member's 8 hex,
  `not-a-member`, `limit`, `handshake`, `rollback`), `command-refused` (client, type, error code),
  `enrol*`, `rotated`, `cloud-state`, `token-renewed`. The address is the LAN peer's; the log stays
  on the host (R-SYS-007).
- A failed write (J11): the in-memory head advances only after a successful write, the failure is
  reported on stderr at most once a minute, the hub never waits; a test injects a failing writer for
  both logs.

#### d.2.11 Job transfer, checks and completion (criteria 82, 113 to 119, 124; ADR m3wr decision 7, J0 to J16)

- **113, J0:** unchanged code on both paths: `SubmitJob{bytes, sha256}`, `JobChunk`s of at most
  256 KiB in order, `Assembly::push` (gap, repeat, more than 64 MiB, a byte outside the dialect) and
  `Assembly::finish` (SHA-256 of the whole text) before the job is held; only a held job starts.
  The sender's plan (hash over the whole text, then the chunks) moves from `curvyo-connector-io/src/job_send.rs`
  to a pure `curvyo-connector-core/src/job_send.rs` that the desktop host and wasm both use (the
  socket half stays in `-io`). Through the cloud a byte changed in transit fails the channel's AEAD
  (the channel ends, the transfer is abandoned, `JobRejected` is never needed); a byte changed at the
  sender is `HashMismatch`; a transfer cut at 50 percent stays `Receiving` and is dropped by
  `client_disconnected`. A machine-limits check stays out (criterion 113's Proposal).
- **114 to 117:** nothing on the network side reaches `Machine`: link, channel, ticket, session,
  token, account, removal and rotation events only end sessions (J1 to J8, J12); the job streams
  from the connector's copy on the controller thread. 115: Stop and Pause are allowed to every
  authorised peer (owner or member) on any path, always as priority frames on a channel, and the
  eighth slot and channel are kept for an owner. 116: after a cloud restart the connector reconnects
  with backoff and the app reopens its room connection and channel without enrolment. 117: the app
  shows only what `Status` says (state, line, lines, elapsed) after reconnecting.
- **118:** `Enrol` (with or without `replace`) joins the J10 refusals; "cloud only" is a `listen`
  change and already refused; `Rotate` is allowed (J12).
- **119:** `jobs.log` end lines name the end: `end=completed`, `end=stopped by=<peer>`,
  `end=failed cause=<controller text>`, `end=interrupted cause=signal` (second signal) or
  `cause=restart` (found running at start after SIGKILL, a crash or power loss); a test asserts that
  no cloud, app, token or log-write event appears as a cause. The app reads the end (ux-notes 22.6,
  §d.7 A2) from two additive fields and no new variant (a new `JobResult` variant would break the
  JSON of older apps): `Status.stopped_by: Option<String>` in `Done{Stopped}` (the peer's name as
  `jobs.log` writes it: a device name with its fingerprint group, `curvyoctl on <host>`, or
  `terminal`), and the job list `Entry.interrupt_cause: Option<"stop" | "signal" | "unclean">`
  beside the existing `interrupted_at` (`signal` for the second signal, `unclean` for a job found
  running at start; absent from older connectors, shown as today). Completed, failed and lost
  controller keep `Done{result}` and `detail` as built.
- **124, J9:** as decided; build per plan D1h1 to D1h4: `signals.rs` forwards every SIGTERM and
  SIGINT as an event; `main.rs` on the first, with a job running or paused, logs "Exit requested:
  finishing <job> first; send the signal again to stop it now", sets the hub's `exit_after_job`
  (core: `SubmitJob` and another `Start` refused with "The connector exits after this job",
  `run_next` skipped; `Status.exit_after_job: bool`, additive, left out when false, so the app
  greys Send job and another Start before a press, §d.7 A6), **keeps the cloud link and the LAN
  listener open** so Pause, Resume, Stop and
  status work on every path, and exits when the job ends; on the second it runs today's
  `stop_for_exit` (at most `EXIT_STOP` 6 s); with no job it exits at once. Unit file
  `TimeoutStopSec=infinity`. A restart never resumes a job (J16). Manual check M-SYS on Debian and
  Raspberry Pi OS stays.

#### d.2.12 The app side (criteria 69, 71, 82 to 84, 90, 92, 93, 117)

- **Where the channel runs:** in wasm on **both** the browser and the desktop, because the relay
  socket and the room keys live there (ADR 0031 decision 2, ADR 0070 decision 6); the desktop's LAN
  path stays the Rust host's (`curvyo-app`, `connector-io` client). `curvyo-editor-wasm` gains
  `wasm_machine_channel.rs` (the machine room session in all mode, the machine record, `ChannelEnd`,
  the connector-core frames) with the frontend opening the room socket through `openRelaySocket`
  (its 7xv5 guard).
- **One transport in the frontend:** `frontend/src/lib/connectorTransport.ts` with two
  implementations chosen per connection: `host` (today's `invoke("connector_*")`) and `cloud` (the
  wasm channel). `useConnectorLink` and `useMachineControls` call the transport, never `invoke`
  directly. In the browser `host.ts`'s connector stubs stay for the commands the cloud path does not
  carry.
- **Commands on the cloud path in slice d (Proposal):** status, send a page job (G-code made in wasm,
  plan from `job_send`), Start and an owner's confirm, Pause, Resume, Stop, the job list
  (`MoveJob`, `RemoveJob`, `SetRunNext`), the job log, Rotate credentials, `KeyringEntries`. Not
  carried in slice d: jog, frame, focus and go to point, fire test, probe, settings read and write,
  maintenance tasks, add-ons, setup (`ApplyConfig`), pairing codes, reset, enrolment, shutdown. The
  app says "Use the local network for this" there. Reason: held motion with its 300 ms keep-alive
  over a relay hop and remote setup are their own stories; criterion 69 asks for a job.
- **Path** (92): the app uses the LAN when it holds a LAN pairing for this connector (the pinned
  SPKI hash of the pairing equals the machine record's `lan_spki_sha256`, §d.7 A1) and the LAN
  test answers within 2 s, else the cloud; the path word is in the machine's state and accessible
  description. It does not switch while its path works; when its path is lost it reconnects at once
  by the same rule (LAN lost: the cloud; cloud lost: the LAN if paired), and the job is untouched
  either way. The browser has the cloud path only.
- **Texts and states:** "Machine offline" (`ChannelEnded{offline}` or no `Peer` of the connector;
  nothing is queued, criterion 84), except that while the last `Status` read had a job held,
  running or paused the state is "Connection lost" (ux-notes D7, accepted: the app cannot tell a
  switched-off computer from a lost link and must not guess, criterion 117; a send is still
  refused "Machine offline"), "Connection lost" (`0064`'s accepted word; the spec's "link lost" of
  criterion 82 reads so) with the last true state until `Status` returns (82, 117), "The connection to this machine could not be verified" for any handshake or AEAD failure
  or a connector identity that differs from the machine record (71; no job is sent), "Update the
  connector" with only status, Stop and Pause offered
  (83; `CONNECTOR_MIN_VERSION` in `curvyo-connector-core`), no start warning (a Start acts at the first press; J0's safety
  sentence lives in the connector guide, Frage 1tx9 C, answered 2026-12-26). Without a cloud, or with no `machines` entry, no cloud
  row exists (90). The exact words of every state are ux-notes 22.14's (`connector_cloud_text`,
  `connector_enrol_text`); this list names the conditions only.
- **Name in the job log** (93): the app sends `Hello.client_name` = this device's own name as the
  group's devices list holds it (`0096`'s device name, the one My devices shows); the connector
  writes it with the first group of the member fingerprint. It is the only source: the server
  never sees it (inside the channel), the connector has no other (§d.7 P1).

#### d.2.13 Operator view, room deletion, documentation (criteria 87, 95, 132)

- The admin room list (`admin_text.rs`, column CONNECTOR, ux-notes 23.1) and the admin view's
  room table (column Connector) show for a **connector's room** "online since <UTC time>" (the
  admission time of the connection that sent `Serving`, held in memory by the hub) or "offline",
  and nothing for any other room. A room is a connector's room when it is linked as `machine`
  (stored, clouds with accounts) or a connection in it sent `Serving` since the server process
  started (memory; after a restart such a room of a cloud without accounts is known again when its
  connector reconnects, within its 60 s backoff). The operator learns nothing else of a machine.
  Deleting the room (criterion 13's path) refuses its connections `deleted`; the connector writes
  state `deleted`, prints "cloud room deleted: this connector works on the local network only",
  stops dialling, and the job runs on. Re-enrolment needs `--replace`. `admin delete-room` and the
  CLI texts are ux-notes 23.1's; removal stays the operator's (Frage tssy A, answered 2026-12-26).
- `docs/guides/connector.md` (new, criteria 95 and 106; the systemd values stay in
  `connector-service-linux.md`, linked) holds "Through the cloud": enrolment, "Cloud only",
  states and their texts, Rotate credentials, log verification, signals and the systemd values
  (M-SYS), and "What the cloud server can and cannot see" (criterion 95); the `grbl-tcp` warning of
  plan D1i is reviewed against criterion 132's list (README and guide). In slice e the connector
  guide is one of the four guides (criterion 106).

### e Design per part of slice e

#### e.1 Container image and CI job (criteria 96, 107)

Exists: a hand-built amd64 `curvyo-sync-server/Dockerfile` (distroless static nonroot, `/data`,
the web build, loopback default kept), the `healthcheck` subcommand (`healthcheck.rs`),
`scripts/check_release_blockers.py`. To build:
- `.github/workflows/release.yml` gains a job `cloud-image` on `v*` tags, and the same job runs as
  a dry run on a PR that touches the server, the `Dockerfile` or the workflow (both arches built,
  nothing pushed; criterion 96 (i)): (1) `python3 -I scripts/check_release_blockers.py` first; (2) `npm run build` of
  the web app; (3) `cargo zigbuild --release --locked -p curvyo-sync-server` for
  `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl` (CI tool, MIT OR Apache-2.0, not a
  crate of the product); (4) `/licenses/LICENSE` and `/licenses/THIRD-PARTY.tsv` from
  `cargo deny list` (`cargo deny check` must pass first); (5) `docker buildx build --platform
  linux/amd64,linux/arm64 --sbom=true --provenance=true` (BuildKit's own SBOM scanner, no extra tool)
  tagged `ghcr.io/curvyo/curvyo-sync-server:<version>` and `:<major>.<minor>` (a pre-release tag
  only `:<version>`), never `latest` **(Proposal)**; (6) push per Frage qa5n B (below).
- The `Dockerfile` becomes a copy-only file taking `dist/${TARGETARCH}/curvyo-sync-server` (no build
  stage inside, so both arches are the zigbuild outputs), `USER 65532:65532`, `VOLUME ["/data"]`,
  `HEALTHCHECK CMD ["/curvyo-sync-server", "healthcheck"]`, no `CURVYO_SYNC_LISTEN` (loopback default
  kept, 7xv5). The server writes nothing outside `/data`, so it runs with a read-only root.
- The existing amd64 smoke build (`proxy-examples.yml`) gains the checks of criterion 96 (ii):
  `docker run --read-only` with a `/data` volume, a write outside `/data` fails, `docker inspect`
  shows user `65532` and the health check, the state turns "healthy", and "unhealthy" once `/data`
  is made unwritable.
- **The push and the release blocker** (Frage qa5n, CLOUD-IMAGE-BLOCKER, **answered B by the customer on
  2026-12-26**, defined in `specification.md`). Why it was asked: `check_release_blockers.py` fails while
  the `cargo deny` ignore of RUSTSEC-2023-0071 (`rsa` 0.9.10 through `openidconnect`, still in
  `Cargo.lock`) stands, and ADR k68q decision 8 says no release ships then unless the customer decides
  otherwise. Built as B, in the `cloud-image` job of `release.yml`, three cases: (a) a tag `v*-rc.*`
  (a pre-release) pushes the multi-arch image (amd64 and arm64, one manifest list with the SBOM and
  provenance) tagged with the version of the tag alone (`1.0.0-rc.1`; never `latest`, never `<major>.<minor>`,
  which a pre-release must not move), marked pre-release by the label `org.curvyo.release-channel=pre-release`
  and the same annotation on the index (the registry has no pre-release flag of its own; the `-rc.` in the tag
  is the visible mark), whatever `check_release_blockers.py` says; `packages: write` stays on that job only
  and the login is the run's own `GITHUB_TOKEN`; (b) a full `v*` tag runs step (1) and pushes `<version>` and
  `<major>.<minor>` only when it passes, so it stays blocked while the ignore stands and starts by itself
  once the ignore is gone; (c) every other run (a blocked full tag, a pull request's dry run, by hand) pushes
  nothing and attaches the multi-arch OCI archive to the run (`docker load`). A and C were declined.
  `scripts/test_release_workflow.py` pins the rules in the workflow file (CI runs it); a real push can only
  be seen at the first `-rc` tag.

#### e.2 Compose example (criterion 97)

Exists: `docs/guides/proxy-examples/compose/caddy.yaml` (with nginx and traefik variants), checked by
`.github/workflows/proxy-examples.yml` against a locally built image. To change: the image name
becomes the published `ghcr.io/curvyo/curvyo-sync-server:<version>` (the workflow keeps building a
local image under that name for its own run), and the file carries what follows if anything is
missing: service `cloud`
from the image, `read_only: true`, volume `cloud-data:/data`, `environment:
CURVYO_SYNC_LISTEN=127.0.0.1:8787`, `CURVYO_SYNC_PUBLIC_URL`, `CURVYO_SYNC_TRUSTED_PROXIES=127.0.0.1/32`,
the config file mounted read only at `/etc/curvyo-cloud/config.toml` with the admin name and a
commented provider block, the client secret as a compose secret file; service `proxy` (Caddy)
with `network_mode: "service:cloud"`, ports 80 and 443 published on the `cloud` service (the
namespace owner), `Caddyfile` reverse-proxying to `127.0.0.1:8787`. No bridge-network variant.
Test: the existing workflow starts it with a test CA and a test provider, runs the healthcheck, a
pairing and a sign-in of the named admin.

#### e.3 Metrics endpoint (criterion 98)

`curvyo-sync-server/src/metrics.rs`, hand-written text format (rz9m decision 5; `prometheus-client`
rejected there). Settings `metrics.listen` (unset = off; loopback in the guide; an explicit address
used as it is) and `metrics.token_file` (required when `listen` is set; a start without it is
refused with exit code 2, **Proposal**: criterion 98 says "behind a token"); `GET /metrics` with
`Authorization: Bearer <token>` compared in constant time, else 401 with no body. Its own listener,
never on the relay port. Series, all with fixed label words: `curvyo_connections{kind="room" |
"pairing" | "backup" | "channel"}`, `curvyo_rooms`, `curvyo_stored_bytes`,
`curvyo_refusals_total{reason=<RefusalReason word>}`, `curvyo_nacks_total{reason}`,
`curvyo_logins_total{result="ok" | "refused" | "provider-error"}`, `curvyo_build_info{version}`.
Counters live in the hub as plain `u64`s read by the metrics task through the hub's channel.
**Note 2026-12-24 (architect review 2 S1; review 1's accepted Proposal):** as built the counters are
shared atomics the hub increments and the metrics task reads, not `u64`s sent through the hub's
channel; the series and their words are unchanged.
Test: the marker and id grep over a scrape after a full run (criterion 108's test reuses it).

#### e.4 Structured logs (criterion 99)

`log.rs` becomes `Log::event(level, event, &[(key, value)])` writing `time=<RFC 3339 UTC>
level=<word> event=<word> key=value ...` (values quoted when they hold a space; newlines
escaped). Setting `log_level` (`error`, `warn`, `info` default, `debug`) by file and
`CURVYO_SYNC_LOG_LEVEL`. Every existing `log.line` call becomes an event with fixed words; room ids
only at `debug` (8 hex); never an address (the audit log is the one place), a secret, a ticket, a
code, a session id, a cookie or content. A test runs a scripted session with markers, codes and
tokens and greps the output.

#### e.5 Configuration (criterion 100)

Exists: file and `CURVYO_SYNC_*` variables for listen, data, web, public URL, trusted proxies,
limits, discovery, name, providers and admins (`config.rs`, `config_file.rs`). To add:
`metrics.listen`, `metrics.token_file`, `log_level`, and a table test that walks every key of the
config struct and asserts a file spelling and a variable (`variable(key)` already derives the name),
so a new key without both fails. Secrets only as `*_file` paths (provider client secret, metrics
token); a test reads `/proc/<pid>/cmdline` of a started server for each secret marker. Instance
settings stay in the data directory (1zr0 decision 4); the test also asserts that the file parser
refuses `login`, `grace_days`, `quota` keys with "set this in the admin view".

#### e.6 Backup and restore (criterion 101; rz9m decision 2 and note 2026-12-22)

`curvyo-sync-server admin backup <empty dir>` over the admin socket. The hub takes the cut in its
task: per room the lengths of `keyring.log` and `log`, the current snapshot files of every stream
tag, the blob files; `accounts/` and `tombstones/` copied at the cut; staged parts not copied. A
background task copies each file to its cut length, `fsync`s, writes `curvyo-data.toml` last and
answers on the admin socket `backup done rooms=<n> bytes=<n> at=<RFC 3339>`, which the command
prints in ux-notes 23.2's words ("Backup written: 20 rooms, 1.4 GB, consistent at ..."; the
refusals of a non-empty directory and one inside the data directory likewise). Restore is starting a server on that directory. Client
rule after a restore (sync-core client): a `Welcome{head_seq}` below the client's cursor (per stream
in subset mode) makes it upload a fresh snapshot of each stream it holds and re-send keyring entries
the relay lacks; tested in the simulator per mode. Nightly test (`--profile nightly`, it runs longer
than 10 s): 20 rooms under writes by three clients, backup mid-run, restore into a fresh directory,
reconnect, compare every document's text.

#### e.7 Crash safety (criterion 102)

As built (`fsync` per append before `Ack`, torn tails dropped at start, temporary file and rename
for account and marker files). Nightly test: 5 writer clients, SIGKILL of the server binary at a
random record count (seed printed), restart on the same directory, every `Ack`ed record present,
start without repair. The start line (ux-notes 23.2, 23.5 A3): the server cannot tell an unclean
stop from a clean one (there is no clean-stop marker, and one would be a format change), so it
prints only what it did: when it cut torn tails, one line "Cut unfinished writes in <n> rooms; they
were never acknowledged." (no room id, no count of records: a torn tail is bytes, not records),
and nothing otherwise.

#### e.8 Resource budget (criterion 104)

Nightly test `curvyo-sync-server/tests/budget.rs`: the server binary as a child process, 100 client
connections on 10 rooms idle for 10 minutes (keepalive pings included). Measured from
`/proc/<pid>/stat` (`utime + stime` in clock ticks, the process's CPU time over all its threads) at
the start and end of the window and `VmRSS` from `/proc/<pid>/status`: CPU time / 600 s < 5 percent,
RSS < 256 MB. No wall-clock assertion beyond the window length; Linux only; no dependency.
Process, not thread, CPU time, as criterion 104 says (the server's work spans threads); the
spec's stage row e1 now says so too (reconciliation 2026-12-23). The Pi 4
figure is measured by the tester at release and written into the operations guide.

#### e.9 Shutdown (criterion 105)

Exists and true on `main` (`curvyo-sync-server/tests/binary.rs`): SIGTERM closes every socket with
1012, finishes appends, flushes, `SHUTDOWN_LIMIT` 8 s (`main.rs`). To add with e's new parts only: the metrics listener and a running backup stop within the same limit (a
backup in progress is abandoned and its directory has no marker, so it is no data directory), and
a binary test that sends SIGTERM with 100 connections and asserts exit 0 and that the store opens.

#### e.10 Guides (criterion 106)

The file names are criterion 106's (reconciliation 2026-12-23; the first text named others):
`docs/guides/sync-server.md` stays the LAN and proxy guide (server, proxy examples, discovery,
addresses) and links the other three, `cloud-accounts.md` (providers, admins, login, recovery),
`connector.md` (the connector through the cloud, d.2.13; it links
`connector-service-linux.md` for the service itself) and `cloud-operations.md` (image, compose,
Kubernetes, upgrade and downgrade, backup, restore, metrics, logs, configuration table, resource
figures, hardening checklist, the operator table). Every old anchor keeps a target (the docs check
follows every link). Every command is in a fenced `sh` block; the tester runs each once and ticks it in the
PR.

#### e.11 The operator table test (criterion 108)

The table lives in `cloud-operations.md` and is mirrored by §6 of the security document. Test
`curvyo-sync-server/tests/operator_sees.rs` (nightly): a full scripted run (accounts, two
workspaces with marker names and documents, thumbnails, Recent, a machine room with a simulated
connector and a channel carrying a marker job) with every marker, room id, member id, account
name and device name recorded; then it greps the data directory, stdout, the audit log, a metrics
scrape and the admin socket's every listing. Each hit must match an allowed row (room ids in admin
output and `debug` logs, account names in admin output and the audit log, sizes, times, counts);
any other hit fails with the file and offset. The rows are read from the guide's table so the
documentation and the test cannot drift.

### d.3 and e: crates, public APIs, dependencies, numbers, decisions

| Crate | New or changed public items | Edges |
|---|---|---|
| `curvyo-crypto-core` (wasm32) | `noise::{Initiator, Responder, Transport, NoiseError}` (wrapping `snow`); `PairContext`, `PairChannel::{machine_welcome_message, open_machine_welcome}` | **new:** `snow` 0.10 (`default-features = false`, d.2.2) |
| `curvyo-sync-core` (wasm32) | protocol 6 frames (`Serving` included), `ChannelReason`, `LinkKind::Machine`, `relay::Channels`, `Gate` names for `Owner`, `channel::ChannelEnd`, `client::machine_member`, `reconcile` with `machine` inputs | none new |
| `curvyo-connector-core` (wasm32) | messages and fields of d.2.4, d.2.7, d.2.9, d.2.10 (all additive); `ErrorCode::{KeyringBehind, TokenExpired}`; `Peer.member`; `Auth.member`; `Status.stopped_by`, `Status.exit_after_job`, `Entry.interrupt_cause`, `Welcome.lan_spki_sha256`, `Rotated.unpaired`; `log_chain`; `job_send` plan; `CONNECTOR_MIN_VERSION`; `Machine` takes the seen job ids and `exit_after_job` | none new |
| `curvyo-document-core` (wasm32) | devices list `machines` map with `profiles` (`devices_list_machines.rs`), machine record v1 codec with `lan_spki_sha256` | none new |
| `curvyo-account-core` | `links.json` format 2, `LinkKind::Machine` | none new |
| `curvyo-connector-io` | `cloud/` module, `slots`, `clients` format 3, chained logs, `Link` enum in `session` | **new:** `curvyo-sync-core`, `curvyo-crypto-core`, `rustls-native-certs` (locked) |
| `curvyo-connector-server` | signals, exit after the job, unit file | none new |
| `curvyo-connector-ctl` | `enrol`, `cloud`, `rotate`, `log verify` | none new |
| `curvyo-sync-server` | channel routing, keepalive, `Owner` names, the connector rooms (link kind or `Serving`) and `online since`, `metrics.rs`, `log.rs` events, `admin backup`, data directory format 5 | none new |
| `curvyo-editor-wasm`, `curvyo-app`, frontend | `wasm_machine_channel.rs`, `connectorTransport.ts`, machines rows | none new |

**Dependencies:** one package added to `Cargo.lock`, `snow` 0.10 (Apache-2.0 OR MIT; audited;
every dependency it pulls with our features is already locked; reason and gate in d.2.2);
`cargo deny` otherwise unchanged (criterion 107's one exception stays RUSTSEC-2023-0071). CI tools
only: `cargo-zigbuild` (MIT OR Apache-2.0), `docker buildx`. The Noise vector entries are test data
copied with their source and licence line. Rejected: a hand-written Noise `KK` (d.2.2; kept only as
the fallback if `snow` fails the gate), `webpki-roots` (CDLA-Permissive-2.0, not allowed), `prometheus-client`, `tracing` for e.4 (the
fixed event words fit in 60 lines of our own; `tracing` would bring a subscriber stack for one
format), a `libc` edge for e.8 (`/proc` suffices).

**Formats and protocol numbers:** relay protocol 6; `links.json` 2; data directory 5; `clients.json`
3; log chain v1 header; `cloud/link.json` 1; machine record 1; devices list stays 1 (new map). Goldens
for each in `tests/fixtures/` of the owning crate: `frames_v6_channels.bin`, `frames_v6_owner.bin`,
`links_v2_machine.json`, `data-dir-format-4/` opened as 5 byte-identical but the marker,
`clients_v2.json` read as 3 and `clients_v3.json`, `admin_log_chained.log` with one changed, one
removed and one inserted variant, `cloud_link_v1.json`, `machine_record_v1.bin`,
`devices_list_machines.bin`, the connector messages of d.2.4 to d.2.10, Noise vectors.

**Customer decisions (CLAUDE.md §3):** platform, UI framework, document model, licence and
accounts are untouched. Persistence and sync change only inside accepted ADRs (0070 accepted by the
customer, m3wr and rz9m formats per change of layout); data leaving the machine is what Frage 218 A
accepted (ADR 0070 decision 4) minus the account name in workspace rooms (d.2.1); the machine link
lets the operator see which rooms are machines, which criterion 87 asks for. So the only question
of this pass was Frage qa5n (e.1), raised because criterion 96 meets ADR k68q's release rule; the
UX notes raised Fragen 1tx9 and tssy (texts and reach, not architecture); all three were answered on
2026-12-26. Hard rules
checked: every byte off the machine is in TLS (connector link `wss://`, `check_encrypted` before
every dial) and the job inside Noise as well; no TLS or CA in the server; the server never sees a
command (channel bytes are Noise ciphertext it routes and forgets); no cloud, token or restart
event touches `Machine` (d.2.11); core crates take time and entropy as arguments; the one new
two-way type is an enum (`Link`), no trait of ours (snow's resolver and random traits are
implemented, not defined); no option without a criterion.

### d.4 and e: stage order, tests and risks

Slices d and e are **one PR** (customer, 2026-12-23, `specification.md` "Slicing"), opened when
both demos can be tried; the stages are commits. **The stage list is the spec's** ("Slicing", the
stage table: d1, d2a, d2b, d2c, d3, e1, e2, e3; reconciliation 2026-12-23, which replaced this
section's own d0 to d4 and e1 to e4 and the spec's undivided d2), and `plan.md` follows it. The
table below adds only what each stage builds and which tests must exist. No criterion moves between
slices. Each stage ends with its tests green (`cargo nextest run
--workspace -E 'package(<crate>)'` for the crates it touched), the tester's check of the spec row,
and the security document rows it builds turned from Planned to Built.

| Stage | Builds | Criteria | Tests that must exist |
|---|---|---|---|
| d1 The connector hardened, no cloud | slots, secret files, `clients.json` 3 (with `member`), renewal, Rotate's LAN half, chained logs and `log verify`, end reasons (`stopped_by`, `interrupt_cause`), signals, `exit_after_job` and unit file, `grbl-tcp` warning review | 78, 79, 80 (LAN), 81, 89 (`log verify`, `rotate`), 113 to 115 and 118 (LAN), 119, 124, 132 | 100 idle sockets then an owner in time (events); file modes; goldens of `clients.json` 2 and 3; expiry and renewal with an injected UTC clock (renewal lost on the wire keeps the old token); log goldens with a changed, removed and inserted line; a failing log writer (J11); the LAN half of the m3wr matrix with the virtual GRBL (plan D1g); the signal test on the real binary (D1h4) |
| d2a Protocol 6 and the channel | `snow` behind `noise.rs`, channel layer, `PairContext`, protocol 6 frames with `Serving`, `relay::Channels`, `Owner`, `Link{machine}` and admission, `links.json` 2, data directory 5, keepalive | 71, 72 (keys), 84 (relay), 86, 88 (layer) | the `snow` gate of d.2.2 (`cargo deny`, wasm32 build); Noise vectors and the d.2.2 failures; channel layer: reassembly, credit, priority without credit, 10 s handshake, rate pacing; relay simulator: open to offline or non-member gives one answer, limits, rates, `gone`, numbers per connection, nothing stored, a `Hello` below 6 to a machine room refused only after a valid proof; frame goldens; links goldens; data-directory fixture 4 opened as 5 (all files byte-identical but the marker), a format 4 binary refusing 5, downgrade before a machine link; machine-linked admission after the grace; keepalive closes a silent socket within 50 s (clock injected) |
| d2b The connector's link and sessions | `cloud/` module, TLS client with native roots, reconnect, member session, rollback check, channel sessions, priority path, `Peer.member`, `client_name`, job ids seen, `job_send` plan in core | 68, 72, 82, 84, 88, 93 (connector side), 113 to 118 (cloud half) | in-process relay (the `curvyo-sync-server` library on loopback) with a simulated app; `wss` against a rustls stand-in with `SSL_CERT_FILE` set to a test CA; refusal of `ws://` to a LAN address (exit 2, criterion 125's text); the cloud half of the matrix (plan D2h), comparing the virtual GRBL's stream with the golden run for each disturbance (link cut, relay restart with 1012, ticket and session expiry, removal, disable, rotation, rate limits, first signal); the 50 percent cut and the flipped byte both refuse and the controller receives nothing |
| d2c Enrolment and owners | enrol flow and messages, `curvyoctl enrol`, `cloud`, `rotate`, `--replace` with the self-removal, `reconcile` over machine rooms with group roles, removal (channels and member-linked LAN pairings), `KeyringEntries` and the start wait, rotation's cloud half and the record rewrite, connector states, the connector rooms in the admin list; at its end the spec's d2 check with a headless client in its own network namespace | 67, 70 (server side), 73 to 77, 80 (cloud), 85, 86, 87, 89, 90, 91, 94 (connector and `S`), 114 and 115 (cloud rows), 116 | simulator: enrolment end to end, five wrong codes lock the code (`PAIR_WRONG_TRIES`), a device code fails enrolment, a welcome with another genesis hash is `mismatch`, a cut after the welcome keeps the enrolment; withholding test relay (keeps the old keyring) with the removal arriving through a LAN owner and through another channel; rollback (an older keyring) refused; rotation with and without an owner online; `--replace` leaves the old room's keyring without the connector; a removed member's LAN token refused; two accounts see nothing of each other |
| d3 The apps: browser and desktop | wasm channel, `connectorTransport.ts`, Connectors section and Connector pick, path rule, states and texts, minimum version, marker search, penetration checklist, connector guide | 69, 70 (whole run), 71 (UI), 82, 83, 84, 85 (one machine listed), 92, 93, 94 (browser part), 95, 113 and 118 (cloud path), 114 (the whole list), 117 | Vitest for the transport and the texts; one browser run (one agent, foreground) sending a job through a local cloud to a fake-controller connector; the marker search over data directory, logs, metrics, admin output and a capture of the proxy hop; the criterion 94 checklist below |
| e1 Settings, logs, metrics, budget | `log.rs` events, `log_level`, config table test, `metrics.rs` with token, the budget test | 98, 99, 100, 104 (105 re-confirmed) | grep of markers, codes, tokens; every key by file and variable; `/proc/<pid>/cmdline`; scrape with and without the token; e.8 (nightly) |
| e2 Backup, restore, crash | `admin backup`, client rule after a restore, the shutdown additions of e.9, nightly tests | 101, 102 (103 re-run) | e.6, e.7, e.9 tests (nightly where above 10 s) |
| e3 Image, compose, guides, the whole-feature check | release job, copy-only `Dockerfile`, gate smoke job, compose example, the guide split, the operator table test, the pointer walk | 96, 97, 106, 107, 108; 120 to 123 re-checked | smoke job; W5 harness with the compose file; e.11 test; the tester runs every command once |

**Penetration checklist (criterion 94), each a test against `K` (with the virtual GRBL) and `S`,
asserting no crash and no line to the controller:** key swap (a `ChannelIncoming.from` that is not
the opener; the connector's static key replaced in the opener's keyring; a forged keyring entry; an
older keyring served: rollback); replay of message 1, of a transport message inside the channel, of
a whole channel's messages on a new channel, of `SubmitJob` and `Start` of a finished job; reorder
and drop of transport messages; downgrade (a protocol 5 `Hello` to a machine-linked room, payload
version 2, a device-pairing code in an enrolment, a `ws://` LAN address); bad frames (unknown relay
tag, unknown inner kind, a flood beyond the receive queue (ends `rate`), a `Priority` record that is not Stop or
Pause, invalid JSON, a `ChannelMsg` for a closed number); truncated frames (each relay frame cut at
every length below its header, a Noise message cut by one byte, a JSON part with no `Last`);
oversized frames (a 65,536-byte channel body, reassembly beyond 1 MiB, a relay message beyond
64 MiB, a job beyond 64 MiB); enrolment (a second joiner while one pairs, a welcome after the slot
expired, a cancelled enrolment's welcome). Each case is also a line of the guide's audit list.

**Risks:** (1) the Noise wrapper and the channel layer are new security code: the focused
review ADR 0008 asks for (with the CPace review's reviewer, the checklist of d.2.2) before the d and
e PR, and the vectors; if `snow` fails its gate the hand-written fallback carries more of this risk;
(2) protocol 6 needs servers before apps; protocol 5 apps keep working everywhere but in machine
rooms; (3) data directory 5 and `links.json` 2: a server rolled back after the first machine link
needs the copy taken before the upgrade (the guide); (4) the frontend transport refactor touches
the LAN machine path: its tests must stay green unchanged; (5) the 10 s unauthenticated limit could
cut a maintenance setup form that holds its socket (checked in d1); (6) rotation's cloud half waits
for an owner device when started on the LAN; (7) the connector's TLS client is 1.3 only: a proxy
offering only 1.2 fails (guide); (8) a 64 MiB job in the browser costs about two copies in wasm
memory; (9) the release blocker (Frage qa5n); (10) RAM on navi: no browser run during cargo builds.

### d.5 and e: what the security document gains, by section (criteria 120 to 123)

Each item is written when its stage is built (Planned until then), with the ADR decision and the
code item it follows (criterion 121). Texts the implementer writes in this sense:
- **§2 primitives:** C15 to Built with the exact construction of d.2.2 (protocol name, prologue,
  65,535-byte limit, no rekey, payload `0x01`, the message 1 replay property and why it carries no
  command; implemented by `snow` 0.10 with the features of d.2.2 behind `noise.rs`, entropy passed
  in, the vectors that hold it; what snow wipes on drop as the review found). C2's use "Noise `KK` (Built)".
  C7 (CPace) names both contexts.
- **§2.1 labels:** `curvyo-enrol-machine-v1` (CPace channel id prefix, HKDF info prefix, seal
  associated data, hello signature prefix; the same sub-labels as `curvyo-pair-v1`) Built;
  `curvyo-connector-channel-v1` Built.
- **§3 keys:** P6 becomes **K19 Connector cloud identity**: 64 bytes (`IdentityKeys` entropy) from
  `ring::rand::SystemRandom` at enrolment, `cloud/identity.key` `0600` in `0700`, refused when
  readable by others; replaced by Rotate credentials through `cloud/next-identity.key`; deleted by
  `--reset` and `enrol --replace` only (a `deleted` or `removed` state keeps the files, so the owner
  can read the state). **K20 Noise ephemeral and transport keys:** per
  channel, 32 bytes of entropy from the caller (`SystemRandom` on the connector,
  `crypto.getRandomValues` in wasm), memory only, zeroised, never reused. P7 becomes **K21 log chain
  file id**. K14: "Rotation: Rotate credentials (Built)". K17: "90 days, renewed after 45 at `Auth`,
  the old token valid until the new one is used or its own 90 days end; expiry checked only at
  `Auth`; Rotate removes every token".
- **§4 E4:** the protocol 6 table of d.2.1 (tags, layouts, reasons, limits, the numbering rule;
  `Serving` and that it marks a connector's room in memory only; a machine room refuses below 6
  only after a valid proof);
  `Owner` (tag `0x9a`) and that it goes only to machine-linked rooms; `Link` kind 3 (note 2026-12-24: first written 2, see §d.2.1); the protocol 4
  `Welcome` tail of m3wr decision 3 struck as "not built: replaced by `Owner`, the `Welcome` stays 24
  bytes in every protocol"; the keepalive (20 s, 50 s).
- **§4 E5:** the `Machine` context and the machine welcome (`room [16] ‖ genesis hash [32]`, sealed by
  the joiner), and that the connector is the opener.
- **§4 new E11 Channel records:** the inner records of d.2.3 (kinds, credit 4, the receive queue
  of 1,024 records and 4 MiB, priority rule, 1 MiB reassembly, 10 s, 50 per second and 200 bursts), and that everything a channel carries is
  `curvyo-connector-core` JSON.
- **§4 E7:** `links.json` format 2 with kind `machine`, written as 2 only with a machine link; data
  directory format 5, marker only, its downgrade rule.
- **§4 E10:** `clients.json` format 3 fields (`issued`, `next_sha256`, `next_issued`, `member`);
  the machine record v1 field `lan_spki_sha256` and the devices-list entry's `profiles`; `Auth.member`;
  `Status.stopped_by` and `exit_after_job`, `Entry.interrupt_cause`, `Welcome.lan_spki_sha256`,
  `Rotated{token?, spki_sha256, identity_next, unpaired}`; the log line format (`#chain v1 id=`, ` n= prev=`); the
  `cloud/` files (`link.json` format 1 fields, `identity.key` 64 raw bytes, `keyring.bin` as
  `len u32 ‖ entry`); `Welcome` fields `keyring_heads`, `log_heads`, `rotation_next`; `Hello` fields
  `keyring_heads`, `client_name`; the messages `KeyringEntries`, `TokenRenewed`, `Rotate`/`Rotated`,
  `GetLogSince`, the enrolment messages; `Peer.member`.
- **§5.1:** `accounts/links.json` holds the kind `machine`; nothing of a channel is stored.
- **§5.4:** the `cloud/` directory and its files; `admin.log` and `jobs.log` chained; the new log
  events and that they hold LAN addresses and member fingerprints but no secret.
- **§6:** operator row "Built in PR d", whose first sentence is written exactly so (§d.7 E-A1):
  "The server knows which rooms are connector rooms, from two facts and nothing else: a room
  linked to an account with the kind `machine` (`accounts/links.json` format 2, stored, only on a
  cloud with accounts), and a room in which an admitted connection sent the frame `Serving` (tag
  `0x1e`) since the server process started (memory only). For such a room the admin room list and
  the admin view show "online since <time>" (the admission time of the connection that sent
  `Serving`) or "offline"; they never show the connector's name, its machines or a job. A member
  can send `Serving` only on its own connection in a room it is admitted to, so a false mark
  misleads the operator about that one room." The sentences of the spec and of this document that
  say the relay "cannot tell a machine room from a workspace" (spec criteria 29 and 34, ADR m3wr
  decision 3, the row "Members of a linked room") are replaced by it; that the server cannot tell a
  device group's room from a workspace's stays true. Then: per channel: that it opened, between which two member
  identities, when, its message count and sizes and when it ended (a job transfer shows as a burst
  up to 64 MiB), never a command, a job name or G-code; the account display name reaches only the
  members of machine-linked rooms (replaces the row "Members of a linked room (Planned, ADR m3wr
  decision 3)"). Connector host row: adds the senders' member fingerprints and self-declared device
  names, the cloud's address and the owner's display name. Network observer: adds the connector's
  `wss://` connection (address, SNI, sizes, times, keepalive every 20 s).
- **§7:** nothing (no OpenID change).
- **§8 threat model:** rows for a hostile cloud swapping keys (fails at the handshake or the
  keyring extension check), replaying message 1 (an unauthenticated channel ended after 10 s),
  replaying or reordering transport messages (AEAD), serving an older keyring (rollback refused),
  withholding a removal (d.2.7 and the residual); a stolen connector cloud identity (impersonates
  the connector to apps until Rotate; cannot start a job anywhere); a stolen LAN token (refused
  after rotation or 90 days); "Stolen connector host" loses "(Planned)" on edited logs.
- **§9 known gaps:** rotation's cloud half waits for an owner device when started on the LAN; the
  withholding-cloud residual; tokens expire by the host's clock (a clock set ahead expires them, a
  clock behind extends them); a channel peer's device name is self-declared (the fingerprint is
  not); a removed device's LAN pairing ends with the removal only when that app sent its member id
  in `Auth` (d.2.6); after `--replace` with the old cloud unreachable the old group sees "Offline",
  not "Enrolled elsewhere"; whatever `snow` leaves unwiped in memory (d.2.2 review point 3);
  SIGKILL and power loss (existing).
- **§11 discrepancies:** (7) ADR m3wr decision 3's `Welcome` owner tail is not built; the `Owner`
  frame replaces it (ADR m3wr note 2026-12-23). (8) ADR m3wr decision 5 puts the heads in the Noise
  payload; they travel in `Hello` and `Welcome` (same note). (9) ADR 0070 decision 1's relay "ping
  rule" did not exist until the keepalive of this slice.
- **§12.4:** row 16 Built (`wss://` only, `check_encrypted` before every dial, native roots, TLS 1.3
  only); row 17 "not built" kept; row 18 Built (Noise inside 16); row 9 (metrics) Built with its
  token; row 19 and X4 per criterion 132.
- **Appendix A**, rows for: `PROTOCOL_VERSION` 6, `PROTOCOL_MACHINE`, `CHANNELS_PER_CONNECTION`,
  `CHANNEL_OPENS_PER_MINUTE`, `CHANNEL_MESSAGES_PER_SECOND`, `CHANNEL_MESSAGE_BURST`,
  `CHANNEL_WINDOW`, `CHANNEL_QUEUE_RECORDS`, `CHANNEL_QUEUE_BYTES`, `CHANNEL_FRAMES_PER_SECOND`,
  `CHANNEL_FRAME_BURST`, `CHANNEL_HANDSHAKE_MS`,
  `NOISE_MAX_MESSAGE`, the protocol name and prologue label constants, the enrol context constant,
  `KEEPALIVE_PING`, `KEEPALIVE_DEAD`, `CHANNELS_PENDING`, `CHANNELS_MAX`,
  `UNAUTHENTICATED_PER_ADDRESS`, `UNAUTHENTICATED_TOTAL`, `UNAUTHENTICATED_MS`, `MAX_CONNECTIONS`,
  `TOKEN_LIFETIME_DAYS`, `TOKEN_RENEW_AFTER_DAYS`, the `clients.json` and `links.json` format
  constants, the data directory format constant.
- **Slice e:** §5.1 the backup directory (a data directory; written marker last), §6 the metrics
  series and that they carry no id, §12.4 row 9, §10 the pointer walk of criterion 121 done for the
  final code.

### d.6 Plan corrections (for the implementer's `plan.md`)

D2b: protocol 6, not 4; the relay `Welcome` stays 24 bytes, owner by `Owner`. D2d: no `CONFIG_FORMAT`
change ("cloud only" = loopback `listen`). D2e: heads in `Hello`/`Welcome`, not the Noise payload;
`KeyringBehind`. D3a: `Owner` only in machine-linked rooms. New tasks: `Link{machine}`, admission
after the grace, `links.json` 2 and data directory 5 (with fixtures), keepalive, `cloud/keyring.bin`
rollback check, `PairContext`, the frontend transport, the job-id set, `log_chain` in core. Slice e:
`metrics.token_file`, the config table test, the copy-only `Dockerfile`, Frage qa5n in E1a.
Reconciliation additions: the plan's stages follow the spec's list (d1, d2a, d2b, d2c, d3, e1 to
e3); `snow` behind `noise.rs` with its gate (d.2.2) in D2a's first commit; `Serving`; the machine
record's `lan_spki_sha256` and the devices-list `profiles`; `Auth.member` and the LAN revocation on
removal; `--replace` writes the self-removal; `Rotated.unpaired` and the record rewrite;
`Status.stopped_by`, `Status.exit_after_job`, `Entry.interrupt_cause`; the guide file names of
criterion 106.

### d.7 Reconciliation with the spec and the UX notes (2026-12-23)

Architect, the same day, after the product owner's pass (`specification.md`) and the UX notes
(`ux-notes.md` 22 and 23) were written in parallel with this design. Only contradictions removed
and open points answered; no scope moved. Each answer is also written into the section it changes.

**UX notes 22.15 (slice d):**
- **A1 binding.** A maker's machine profile is bound to a cloud connector in the device group's
  devices list, not in the profile: the entry `machines.<room hex>` gains `profiles: [<profile
  id>]` (the `id` of `curvyo-laser-core::MachineProfile` and its siblings), an additive key of the
  same Loro map (`DEVICES_LIST_FORMAT_VERSION` stays 1). Reason: a new field in the profile record
  would bump the record format of every family, and an older device of the group would refuse the
  synced record as newer. A profile in two entries is bound to the first by room id order; an
  unknown id is ignored. "Same connector": the machine record v1 carries `lan_spki_sha256` (the
  SHA-256 of the connector's TLS SPKI, from its sealed enrolment hello, absent when it does not
  listen on the LAN); a LAN pairing pins the same hash (ADR 0035 §3), so equal hashes are one
  connector. Kept current after a rotation (d.2.9). The browser holds no LAN pairing.
  **Note 2026-12-24 (review 1 M1, architect review 2 S1, M1):** each `machines.<room hex>` entry
  also holds `genesis` (64 hex, the hash of the founding entry the enrolling device signed,
  written by `useEnrol.ts` from `WasmMachineEnrol::genesis_hex`, never from a relay frame); it pins
  the room's member list: only that genesis is a root, an entry without one is **refused, not
  adopted** (no channel opens to it; the `machines` map is new with slice d, so no enrolled
  connector lacks one). The heads this device accepted last are kept per room in localStorage
  `curvyo.machineRoomHeads` (integrity data, no secret; from the heads served when a channel
  verified, and from the full replay at the `Ack` of the record push that ends this device's own switch-over); a served
  list must still hold them (rollback refused). A device with no stored heads checks only the
  genesis until its first verified channel (security document §9, debt entry "Carried machine-room heads start from the device's copy of the devices list"). The connector's
  `cloud/link.json` requires `genesis` too (format 1, `tests/fixtures/cloud/link_v1.json`).
  **Note 2026-12-24 (carried heads; debt entry "Carried machine-room heads start from the device's
  copy of the devices list"; architect, Proposal):** the heads a device
  accepted move from localStorage into the sealed devices list, one slot per device, so every group
  device starts from the newest heads any of them accepted. Built 2026-12-24 on the branch; supersedes
  the localStorage sentences of the note above, which describe the state before it. Deviations from
  the design as first written: point 4 names the `Ack` only (a `Nack` stores no heads, as built and
  tested); `DevicesList::set_machine_heads` returns whether it wrote (`false` for no heads or an
  unchanged slot).
  1. **Format.** A new top-level map `machine_heads` of the devices list (beside `machines` and
     `summaries`). Key `<room>:<member>`: the machine room id as 32 lower-case hex, a colon, and
     the writing device's group member id (the identity `MachineRoom::start` sends in `Hello`) as
     64 lower-case hex. Value one register `{heads: [text]}`: the entry hashes (SHA-256, E3) as 64
     lower-case hex, ascending, no duplicates, at least one. Only the device whose member id is in
     the key writes it (`DevicesList::set_machine_heads(room, member, heads)`); no device writes
     another's slot. `DevicesList::machine_heads(room)` reads the union of every slot of that room
     whose member part is 64 hex, ascending and deduplicated; an element that is not 64 hex is
     dropped, a value without a list contributes nothing. `machines_json` adds `heads` (that
     union) to each entry; the page's pin is `{genesis, heads}` of the entry, and `MachineRoom`
     is unchanged: anchored when the replay roots at the pin's genesis and accepts every pin head.
  2. **Write.** At `RoomEvent::Heads` the page calls the glue's `set_machine_heads(room, heads)`
     for its own member id; the glue writes nothing when its slot holds the same set or the room
     has no `machines` entry. `remove_machine` deletes the room's slots with its entry, and `remove_device` deletes the removed
     device's slots (`*:<member>`) in every room.
     `curvyo.machineRoomHeads` is no longer read or written, and the page removes the key at
     start; it existed on `main` from 2026-12-24 only and no release carried it, so nothing is
     migrated.
  3. **What "newer" is.** Reachability in the hash chain, not chain length and not the relay's
     `seq` (unsigned, assigned by the relay; concurrent branches have no length order).
     `Keyring::replay` accepts an entry only when every parent is accepted and its authorisation
     holds over its own ancestors, so acceptance is monotone (more entries never un-accept one) and
     "the replay accepts head h" means the served list holds h's signed entry and its whole
     ancestry back to the pinned genesis (the cloud cannot make another entry with that SHA-256).
     A device emits `Heads` only from an anchored replay, which accepts every head of every slot
     it read; its new heads therefore descend from, or equal, every head required before, so a
     slot only moves forward. Two devices never write one key, so concurrent writes merge without
     conflict and the union is the same in every merge order.
  4. **Own entries.** The heads a device carries after its switch-over hold only entries the relay
     processed: `move_connector` sends `AddMember{next}`, `RemoveMember{old}`, then the record push
     (`client_id` 2), and the heads are taken at that push's `Ack` (the relay answers a
     connection's frames in order; a keepalive `Pong` already in flight could come before the two
     entries, so the `Pong` is not used; a `Nack` stores no heads, so a refused push leaves the slot
     as it was, test `m1_a_refused_record_push_stores_no_heads`). From then on the two entries count as served, so a later
     channel of the same session does not hand back the pre-rotation heads. The relay drops only
     entries its replay refuses, the same verdict as the device's replay, so an honest relay has
     stored a confirmed own entry.
  5. **Versions.** `DEVICES_LIST_FORMAT_VERSION` stays 1: a new map that readers before this note
     ignore, as with `machines` and `summaries`. An old reader keeps only its own localStorage
     check. An old writer never writes or deletes a `machine_heads` key (its `set_machine` and
     `bind_profile` rewrite `machines.<room>`, a different key), so carried heads cannot be rolled
     back through an old writer; this is why the heads are not a field of the `machines` register,
     which is last-writer-wins as a whole and is rewritten by every rebinding. An old writer's
     `remove_machine` leaves the room's slots behind; they hold hashes only and nobody reads them
     (slots are read only for a room in `machines`).
  6. **A served list older than the carried heads** is handled as stored heads are now: not
     anchored, no record read, `ChannelEnded{not-verified}` once, `open_channel` sends nothing, the
     row says "could not be verified" and tries again after `NOT_VERIFIED_PAUSE_MS`; no `Heads`
     event, so no slot moves back. A cloud restored from an older backup therefore makes the room
     unverifiable for the whole group, as the connector's `Rollback` already does on its side; the
     way out is Remove and enrol again.
  7. **Open.** (a) The floor is the heads in this device's copy of the devices list: heads a group
     device accepted but has not synced yet, or group-room records the cloud withholds from this
     device (a new device first of all), are not in it. (b) Apps built before this note carry and
     read no slot. (c) Two instances of one identity (two tabs of one browser profile) write one
     slot; Loro keeps one of two concurrent writes, and the other's heads return at its next
     verified channel. (d) A group device can write any heads into its slot and so deny the room to
     the group, as it can rewrite the pin (architect review 2 N1). (e) After a member-list change
     that no group device has seen in a verified channel yet, the group carries the heads from
     before it; the device that ran a switch-over always carries its own.
  Rejected: heads as a field of `machines.<room>` with a forward-only merge (an old writer's
  rewrite drops the field, a concurrent rebinding rolls it back, and a reader cannot merge without
  the keyring); one register per room where "the longer chain wins" (no order across branches, and
  `seq` is the relay's); keeping localStorage as a second store (the list copy is saved locally at
  once, security document §5.2 and §5.3).
  **Note 2026-12-24 (UX review S1):** the enrolling device, when signed in, sends its login ticket
  as the founding connection's first frame and `Link{machine}` after the admission, so the room is
  linked to its account at enrolment ("Belongs to", the connector's `Owner`); a room enrolled
  before this note stays unlinked until a later signed-in session of its admin links it (2026-12-24: that session
  sends the same `Link{machine}` once the keyring served after the `Welcome` shows it as an admin; only a device that already knows itself as an owner (admin) of the room sends the ticket, on the first dial of a channel that has that knowledge; a member never sends a ticket, so the cloud learns nothing about the account a member uses;
  **Frage 7zr0: B (customer, 2026-12-24)**: the knowledge is a flag per server and room in the browser's localStorage, set only from a verified, pin-checked keyring and cleared when a verified keyring shows the device as no longer an admin, and a wrong flag only makes a dial send a ticket (the `Link` stays gated by the keyring); accepted cost: an owner in a fresh browser links such a room on its second connection, never by an extra redial; a refused ticketed connection is dialled again once without the ticket and,
  when the channel was ready, the app shows it lost and opens it again by itself, so Stop and Pause work again;
  the ticket request is waited for 3 s at most).
- **A2 end reason.** `Status.stopped_by` in `Done{Stopped}` and the job list's
  `Entry.interrupt_cause` (`stop`, `signal`, `unclean`), both additive; completed, failed and lost
  controller as built (d.2.11). No cloud, app, token or log cause exists to send.
- **A3 fingerprint.** Both sides show identity fingerprints in `0096`'s 16-character form: the app
  shows the connector's cloud identity, `curvyoctl` the app's identity. The trust block's "Key" of a
  cloud-bound machine is the connector's cloud identity in the same form. The TLS key's hex form
  stays the LAN pairing's (`0064`).
- **A4 moved owner.** Yes, when the old cloud is reachable: `enrol --replace` first writes the
  self-removal `RemoveMember{connector}` in the old machine room (d.2.6); the old group's devices
  see the connector leave the keyring and show "Enrolled elsewhere" (ux-notes 22.4). Otherwise
  "Offline", as the notes assumed.
- **A5 rotation.** A LAN caller (app or `curvyoctl`) gets a fresh token and pin in
  `Rotated.token`; a caller through the cloud gets none and needs none; `Rotated.unpaired` lists
  the clients whose pairing ended, read in the same step (d.2.9).
- **A6 exit flag.** `Status.exit_after_job` (d.2.11, 124 a).
- **A7 who enrols.** An owner on both sides: `Enrol` is an owner call on the connector
  (`OwnerRequired` for a member, ADR 0071 decision 3), and the app offers Enrol only on a device
  that is an admin of its device group, the role that makes it an owner of the new machine room
  (criterion 73). The app's rule is a surface rule; the connector's is the enforcing one.
- **A8 a second enrolment.** `enrol` on an enrolled connector is refused `already-enrolled` (ADR
  0071 decision 5's protection against a slip stays); `enrol --replace` is the explicit move that
  criterion 77 and ADR m3wr decision 3 ask for, by an owner, refused while a job is held, running or
  paused. `reset` still also works (it wipes everything). ADR 0071 amendment 2026-12-23 says so.
- **A9 the flag.** `--cloud` (ADR 0071 amendment 2026-12-23 already renamed `--relay`); UX D16 is
  decided. Criterion 125's "the connector's `--relay`" reads `curvyoctl enrol --cloud` and
  `cloud/link.json`.
- **A10 / D11 Stop at removal.** Accepted: no Stop in the removal; ADR m3wr J5's sentence "The
  owner's removal dialog offers Stop the job it started" is withdrawn (m3wr note 2026-12-23). The job
  runs on (customer principle of 2026-12-08); Stop stays in the footer for every authorised device.
- **A11 member start.** ADR 0071 decision 7, accepted by the customer (Frage 244 A, Frage 245 A),
  which replaced ADR 0070 decision 2's "waits for the press at the connector": a member's start
  goes to `AwaitingLocalStart` and runs when an owner sends `Start` for it (an owner's app on
  either path, `curvyoctl confirm-start`); an owner's start runs at once; foreground mode with
  `--require-local-start` keeps the press at the machine. Through the cloud "owner" is an admin of
  the machine room. So `0128`'s words, as the notes assumed (ADR 0070 note 2026-12-23).
- **P1 / spec 82.** "link lost" is the accepted "Connection lost" (`0064`); the spec is reworded.
- **D7.** Accepted ("Offline" never while the last status had a job held, running or paused; it
  reads "Connection lost"; a send is still refused "Machine offline"); criterion 84 says so.
- **Cloud too old** (not asked, found here): a protocol 5 cloud. The app greys Enrol with "This
  cloud must be updated for machines" and lists no cloud row; the connector's state is
  `cloud-too-old`, its console line "Cloud: cloud.example.org must be updated for machines; local
  network only" (ux-notes 22.4, 22.12).
- **Codes:** a cloud enrolment code takes 5 wrong tries (`PAIR_WRONG_TRIES`, criterion 67 b); the
  UX failure table and the d2c test say five, not three.

**UX notes 23.5 (slice e):**
- **E-A1 a connector's room.** By the link kind `machine` (stored) or the `Serving` frame (memory),
  d.2.1 and d.2.13; the security document's exact wording is in d.5 §6.
- **E-A2 backup.** `curvyo-sync-server admin backup <empty directory>`, the output in 23.2's words
  (e.6).
- **E-A3 unclean start.** Only when torn tails were cut: "Cut unfinished writes in <n> rooms; they
  were never acknowledged." (e.7).

**Product owner's points:**
- **P1 criterion 93.** The name is `Hello.client_name`, this device's own name in the group's
  devices list, sent inside the channel; with the first group of the member fingerprint. Confirmed;
  the criterion's "the architect confirms" is resolved.
- **P2 protocol numbers, criterion 41.** ADR 17n3 decision 2 and ADR m3wr decision 1 put the channel
  frames into protocol 4; they are protocol 6 (d.2.1; notes of 2026-12-23 in 17n3 and m3wr).
  Criterion 41 as built is unchanged: protocols 1 to 4 are refused only in tagged rooms, protocol 5
  nowhere. New for d: a machine room refuses protocols 1 to 5 after a valid proof, which no honest
  client meets (no older build knows machine rooms); criterion 41 d's "machine rooms are never
  tagged" stays true, and its "devices of protocol 1 to 4 keep working in them" is void because no
  such device ever is in one. Servers before apps: a protocol 6 app or connector on a protocol 5
  cloud is refused at `Hello` and falls back (app) or stays on the LAN (connector).
- **P3 criterion 104.** Process CPU time (e.8); the spec's stage row e1 is corrected.
- **P4 stages.** One list, the spec's: d1, d2 built as d2a, d2b, d2c, then d3, e1, e2, e3 (d.4).

**Questions:** Fragen 1tx9, tssy and qa5n were answered on 2026-12-26 (C, A, B), see `specification.md`,
"Answered"; this file, the UX notes and the ADRs only refer to them.
