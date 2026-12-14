# ADR 1zr0: The cloud server: one grown `curvyo-sync-server`, a new `curvyo-account-core`, the web app on the same origin

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slice a (and the crate for
slice b). Not `needs-customer` by itself: it decides crate layout, routes and memory, not
accounts or persistence semantics; those are [ADR k68q](k68q-cloud-accounts-by-openid-connect-and-sessions.md),
[ADR zway](zway-accounts-and-end-to-end-keys.md) and [ADR 17n3](17n3-stream-tags-cloud-index-recent-quotas-and-room-deletion.md).
Amends on acceptance, by notes there: [ADR 0031](0031-sync-engine-relay-protocol-and-transport.md)
decision 1 (the server's `curvyo-*` edges) and decision 11 (configuration, "no config file");
[ADR 0011](0011-workspace-and-crate-layout.md) §2 (one more core crate). Closes the debt entries
"The relay holds staged and current snapshot parts in memory" and the memory half of "The relay's
file store allows one replica".

## Customer answers 2026-12-09

- Frage eypw A and the transport rule (ADR 7xv5): the default listen becomes `127.0.0.1:8787`,
  an address set explicitly is used as it is, no refusal and no extra key (Frage 4vp1, ADR 7xv5
  decision 5; decision 4); `/.well-known` carries
  `public_url` and the three-valued `login` (decision 2).

## Customer answers 2026-12-08

- Frage qe0w B (the `openidconnect` crate): the crate lives only in `curvyo-sync-server`; it pulls
  `getrandom` 0.2 and 0.4 and `rand`, so `curvyo-account-core` (wasm32, `getrandom` banned) does
  not depend on it and keeps only the pure rules (decision 1).
- Frage kvpe B (OpenID Connect only): `curvyo-account-core` loses the password policy, the
  common-password list and the setup, invitation and reset codes; `argon2` is no longer an edge;
  the admin socket has no `reset-password`. OpenID providers and the admin names become process
  settings in the config file (decision 4; ADR k68q decisions 2 and 3).
- Frage eypw (open, default A, the customer's direction): no `tls` module; the server speaks plain
  HTTP behind a proxy and derives every absolute URL from `public_url` (ADR 49wc).
- Frage 183b A, with the remark that the customer's company may run a public paid instance outside
  this project: nothing in this ADR assumes a trusted household; one process per data directory
  (decision 7) is a capacity limit a public instance must also respect.
- Fragen sw00 A, d62p A, bk1e A change nothing here.

## Context

Today `curvyo-sync-server` is a small axum binary (about 1,700 lines of `src/`): `GET /`
WebSocket, `GET /healthz`, flags `--listen` and `--data`, a plain-file store, the sans-I/O rules
in `curvyo-sync-core::relay`. The epic adds a web app, a public URL behind a proxy, accounts by
OpenID Connect, an admin surface, limits, quotas, metrics and backups. Three rules bind the shape: `CLAUDE.md` §5 (no
crate without an ADR, one responsibility per module), §6 (domain logic in `*-core` crates with no
I/O, building for `wasm32-unknown-unknown`), and ADR 0031 decision 1 (the server never sees a
document type). Two facts from the code matter more than the features:

- `RoomLog` holds every record and every snapshot part of every room in memory
  (`relay/room.rs`, `relay/snapshot.rs`), and the startup scan reads them all. With the spec's
  2 GB room quota and a 256 MB memory budget (criterion 104) this cannot stay.
- The hub sends through unbounded per-connection channels (`hub.rs`); one slow reader can grow
  the process without limit.

### Options: crates

**A. Keep and grow `curvyo-sync-server`; one new core crate `curvyo-account-core`** (chosen).
The binary and library keep their name (ADR 0070 decision 8b embeds this library in the
connector; installed systemd units, the Dockerfile and `docs/guides/sync-server.md` name it).
"Curvyo cloud" is the product label in docs and UI, not a crate name.
**B. Rename to `curvyo-cloud-server` and split into library crates (HTTP, accounts).**
Rejected: the rename churns every reference for no behaviour, and each split crate has one
consumer (`CLAUDE.md` §5).
**C. Account logic as modules of the server crate.** Rejected: session rules, throttling, the
admin rule and the OpenID Connect checks are pure decisions over time and bytes; §6 puts them in a
core crate where they are tested without sockets and checked for `wasm32`.
**D. Account logic inside `curvyo-sync-core`.** Rejected: that crate's one responsibility is the
relay protocol, and `curvyo-editor-wasm` compiles it into every browser; accounts are server-only.

### Options: serving the web app

**a. A directory read at run time, with a version check** (chosen).
**b. Embedded at build time** (`build.rs` table or `rust-embed`). Rejected: every `cargo build`
of the server, the Rust gate included, would need the npm and wasm build first, and the binary
grows by the wasm module (about 20 MB).
**c. A separate static server or proxy.** Rejected: criterion 1 asks for one command.

## Decision

1. **Crates.** `curvyo-sync-server` stays the one binary; its doc comment becomes "It serves one
   Curvyo cloud over one data directory." Its new modules each have one responsibility:
   `forwarded` (the client address from trusted proxies, ADR 49wc decision 3), `web` (static
   files), `api` (the HTTP JSON routes), `oidc` (the relying party through the `openidconnect`
   crate on a `ureq` 3 closure, ADR k68q decision 8), `accounts_store`, `admin_socket`, `limits` (the per-source budgets' I/O side),
   `metrics`, `data_dir` (format and migration), `backup` (ADR rz9m).
   **New crate `curvyo-account-core`** (authorized here). Doc comment: "It decides who may sign
   in to a cloud and what an account may do, over passed-in time, entropy and bytes." Contents:
   account, session and link records with their codec (`format = 1`, golden files); session
   lifetimes; sign-in throttling; the OpenID Connect rules that stay ours (ADR k68q decision 8:
   the transaction record, the callback checks, the `iat` and `auth_time` windows, the
   issuer-and-subject mapping, the display name and the filters); the admin rule over the configured names (ADR k68q decision 3); the room to account link table
   and quota arithmetic; admin authorization. `#![forbid(unsafe_code)]`,
   builds for `wasm32-unknown-unknown` (CI), `getrandom` on its CI ban list like `crypto-core`.
   Dependencies, all already in `Cargo.lock`: `serde`, `serde_json`, `sha2` (workspace 0.10),
   `base64`, `thiserror`. It depends on
   no `curvyo-*` crate; only `curvyo-sync-server` depends on it (the app talks HTTP).
   `curvyo-sync-core` gains `relay::Limits` (per-source admission budgets, record-rate buckets,
   quota checks against numbers the server passes in) and the protocol 4 frames of ADRs 17n3,
   zway and m3wr. The server's `curvyo-*` edges become `crypto-core`, `sync-core`, `account-core`
   and `dnssd-io` (ADR 49wc); none carries a document type, so ADR 0031's reason holds.
2. **One port, one origin.** `GET /` with a WebSocket upgrade is the relay, unchanged, so stored
   server addresses keep their path; any other `GET` is the web app; `/api/...` are the JSON
   routes (ADR k68q); `/healthz` answers `ok` or 503 with no version or count (criterion 8);
   `/.well-known/curvyo-cloud` answers `{"name": <setting name>, "protocols": [oldest, newest],
   "login": "off" | "optional" | "required", "public_url": <the setting, absent when unset>}` for
   the app's own use (2026-12-09: aligned with ADR k68q decision 11 and ADR 49wc decision 2; `login`
   is the effective value of ADR k68q decision 1; the app reads this document only over `https://`
   or from loopback, ADR 7xv5). An unknown `/api` path and an admin path asked by a
   non-admin give the same 404 (criterion 37). (Today's code answers `ready` or `not ready`;
   slice a changes it: security document, Discrepancies 5.)
3. **The web app.** Setting `web` (default `/usr/share/curvyo-cloud/web` in the image, `web/`
   beside the executable in the tarball). At start the server reads `web/version.txt`, written by
   the frontend build; missing or not the server's own version: every page answers one static
   notice "The web app of this cloud is missing or of another version", the start output says so,
   and the relay works on. A hand-written handler (no new dependency): the path is normalised and
   must stay inside the directory, no listing, a fixed table of content types (`html`, `js`,
   `mjs`, `wasm`, `css`, `svg`, `png`, `woff2`, `json`, `ico`, `webmanifest`), `Cache-Control:
   immutable` for hashed file names and `no-cache` for `index.html`, read from disk per request
   (the page cache, not the heap). Headers on every page: `Content-Security-Policy` with
   `default-src 'self'`, `script-src 'self' 'wasm-unsafe-eval'`, `connect-src 'self'`,
   `frame-ancestors 'none'` (the implementer lists any further source the build needs, never
   another origin: criterion 3), `X-Content-Type-Options: nosniff`, `Referrer-Policy:
   no-referrer`, and `Strict-Transport-Security` when `public_url` is `https://` (ADR 49wc
   decision 4).
4. **Configuration.** A TOML file (`--config`, `CURVYO_SYNC_CONFIG`; `toml` is locked), every
   key also as `CURVYO_SYNC_<KEY>`; flags only for `--config`, `--listen`, `--data`. A flag wins
   over the environment, the environment over the file. The file holds **process** settings and
   the trust roots: listen (default `127.0.0.1:8787` when nothing is set; any explicit address is
   used, ADR 7xv5 decision 5), data, `public_url`, `trusted_proxies` (ADR 49wc), web directory,
   limits, metrics address, log level, discovery, the OpenID providers (`[[oidc]]`) and the admin
   names (`[[admin]]`) of ADR k68q decisions 2 and 3; it is read at start. A secret is only ever a
   `*_file` path. **Instance** settings that the admin changes while it runs (login required,
   grace, quotas, account creation on first login) live in the data directory (ADR k68q) and are
   changed by the admin view or the admin socket; the file does not set them, so each setting has
   one source of truth. Providers and admins are in the file because a stolen admin session must
   not be able to add a provider or an admin, and because a client secret belongs in a file.
5. **Admin socket.** `<data>/admin.sock`, a Unix socket, mode `0600`, owned by the server's user.
   `curvyo-sync-server admin <command>` talks to it: `rooms`, `delete-room`, `accounts`,
   `identities` (ADR k68q decision 3), `disable`, `enable`, `delete-account`, `settings` (including
   turning login off), `backup`. It calls the same functions as
   `/api/admin`. Linux and macOS only; the cloud does not target Windows **(Proposal)**.
6. **Memory.** `RoomLog` keeps per room the keyring, the head numbers, the size and an index of
   `(seq, tag, kind, offset, length)` per live record and snapshot part; the bytes stay on disk.
   Serving becomes a `StoreOp::Read` that the shell carries out by streaming from the file. A room
   without connections keeps only its head numbers and size; its keyring is replayed on the next
   `Hello`. Each connection's outgoing queue is bounded at 16 MiB; a connection that does not
   drain it is closed with code 1013 and reconnects with its backoff. Inbound messages over 1 MiB
   share a budget of 128 MiB in flight; a reader beyond it waits. The startup scan reads indexes,
   not envelopes.
7. **One process per data directory**, now enforced by an exclusive lock on `<data>/lock`
   (today only documented). High availability stays out of scope.

## Consequences

- One binary, one port, one origin: the browser gets a secure context and same-origin cookies
  without CORS, and the relay path `/` is unchanged.
- `curvyo-account-core` is the second crate the server adds since ADR 0031, with exactly one
  consumer; the reason is §6, not reuse.
- Decision 6 rewrites the core of `relay::room` and `relay::snapshot`, which carry most of the
  relay's tests; it is the riskiest change of slice a and goes first, behind the unchanged frames.
- The web app and the server ship as a pair; a mismatched pair says so instead of half-working.
- Instance settings are not in the config file; criterion 100 is reworded accordingly (spec
  `adrs.md`).
- A public instance (the customer's company, outside this project) runs the same binary behind
  its ingress; nothing here changes for it.

## Notes 2026-12-11 (`yccg-cloud` PR a1, architect review)

- Decision 6: The byte offsets live in the server store (`RoomFiles`); the relay keeps `(seq, kind, tag, length)` per live record and snapshot part. An idle room keeps its keyring in memory; it is not replayed on the next `Hello`, so disk timing tells nothing about a room. The outgoing bound is 16 MiB in the socket queue plus 16 MiB of frames waiting behind it, plus one message; envelopes still on disk cost nothing. Staged snapshot parts are capped at 2 GiB per room (`STAGED_BYTES_MAX`, Proposal).

## Notes 2026-12-11 (`yccg-cloud` PR a2, architect review)

- Decision 3: Types add otf, ttf, txt, bin, gz, onnx (fonts, word lists, OCR model). Files stream in 64 KiB chunks; `http-body` 1 is a direct edge, already locked. The notice is ux-notes 5.4's text with 503. CSP sources beyond the four: style-src 'self', img/font-src 'self' data: blob:, worker-src 'self', object-src 'none', base-uri 'none', form-action 'none'. (Fix round, Proposal: `connect-src` also lists `blob:`, for an object URL the page made itself; no network request.)
- Decision 4: Keys `web` and `name` (1-64 characters, no control character).

## Note 2026-12-12 (Frage fhad A, customer)

- Decision 3: `connect-src` gains exactly `https://models.curvyo.org` (Frage fhad A: `connect-src 'self' blob: https://models.curvyo.org`), so the three AI steps of Adjust download their model on a cloud's origin. No wildcard and no other host or directive; the download is a `GET` on Run with no cookie and no referrer. "Never another origin" above has this one exception.

## Notes 2026-12-13 (`yccg-cloud` PR a4, architect pre-build pass)

- Decision 1: `curvyo-account-core` is created in PR a4 with two modules only: `settings` (the
  `InstanceSettings` record, its defaults and its validation) and `accounts_file` (the
  `accounts.json` codec, ADR k68q note 2026-12-13). Doc comment as decided above. Dependencies
  `serde`, `serde_json`, `thiserror` (`sha2` and `base64` join at their first use in b1). From the
  first commit: `#![forbid(unsafe_code)]`, the `wasm32-unknown-unknown` CI build, the `getrandom`
  ban list, the `deny.toml` AGPL exception, and the dependency-edges job (only `curvyo-sync-server`
  depends on it). `CLAUDE.md` §5: the crate is authorized here, so no new ADR; it has one consumer
  with a real use from day one (the quota that survives a restart, criterion 11) and holds only the
  record and codec that b1 extends: no account type, no session, no trait. Rejected: a server module
  now and a move in B1.1 (a code and golden move for nothing), `settings.json` (ADR rz9m note).
- Decision 4: a settings change is written first (temp file, `fsync`, rename, directory `fsync`) and
  then given to the relay (`Relay::set_quotas`); a failed write changes nothing and answers `store`.
- Decision 5, the admin socket of PR a4: module `admin_socket.rs` and the subcommand `admin` of
  `curvyo-sync-server`, not a `-ctl` crate. ADR 0071's `-ctl` is a remote client with its own state,
  credentials and TLS; this client is the server binary on its own machine, sharing the request types,
  and a crate would split one type set across a boundary for one consumer (§5). At start, under the
  lock, a stale `admin.sock` is removed; the listener creates `admin.sock.d` (mode `0700`), binds
  `admin.sock.d/admin.sock` in it, sets mode `0600`, renames it to `admin.sock` and removes the
  directory, so no other user can reach the socket before its mode is set; it is removed at shutdown. A
  peer whose uid (`UnixStream::peer_cred`) is neither the socket file's owner nor 0 is closed.
  **Wire** (one request per connection; one JSON line of at most 64 KiB within 5 s, one JSON line
  back, then close):
  - `{"command":"rooms"}` → `{"ok":true,"rooms":[{"room":"<32 hex>","bytes":n,"records":n,"devices":n,"last_activity":<Unix s>}]}`
  - `{"command":"delete-room","room":"<32 hex>"}` → `{"ok":true,"bytes":n}`
  - `{"command":"settings"}` → `{"ok":true,"settings":{"room_quota":n,"total_quota":n|null}}`
  - `{"command":"settings-set","key":"room_quota"|"total_quota","value":n|null}` → as `settings`
  - any failure → `{"ok":false,"error":"<word>"}`, words `unknown-room`, `invalid`, `store`,
    `unknown-command`.
  `bytes` is the relay's stored bytes (ADR 17n3 note 2026-12-13), `records` the live records,
  `devices` the current members of the room's keyring, `last_activity` the newest modification time
  of the room's files (read by the store). The hub task carries out each request (a channel and a
  one-shot reply), so the socket never races the relay. The command line renders ux-notes 7.6's
  texts (`admin rooms`, `admin delete-room <id> --confirm <id>`, `admin settings`, `admin settings
  set <key> <value>` with decimal `kB`, `MB`, `GB`, `TB` and `off` for the total), compares
  `--confirm` before connecting (mismatch: exit 2, nothing sent), prints times as UTC
  `YYYY-MM-DD HH:MM` with a small hand-written civil-date function (no date crate), and exits 0, 1
  or 2 as the server. New edges `serde` and `serde_json` (locked, MIT OR Apache-2.0; `serde_json` is
  already listed for the server in the spec's `adrs.md`); `tokio`'s `net` feature already has
  `UnixListener`. `cfg(unix)` only.

## Notes 2026-12-14 (`yccg-cloud` PR b1, architect pre-build pass)

- Decision 1, `curvyo-account-core` modules (each one responsibility, no trait, no generic): `time`
  (`UnixTime`, `Seconds`, `Day`), `ids` (account, provider, token, transaction, source and reference
  newtypes), `settings` (adds `login`, `create_on_first_login`, the effective login), `account`,
  `accounts_file`, `session`, `sessions_file`, `transaction`, `callback`, `claims`, `admin_rule`,
  `signin`, `throttle`, `jwks`, `refused`, `audit`. Time and entropy are arguments. New edges `sha2`
  (workspace, 0.11; the "0.10" above is stale) and `base64` 0.22, both locked; no `subtle` (equal
  secrets are compared by their SHA-256 digests). The CI ban list of the crate's wasm tree gains
  `openidconnect`, `oauth2`, `rsa` and `chrono`.
- Decision 1, server modules of PR b1: `config_accounts` (the `[[oidc]]` and `[[admin]]` tables),
  `accounts_task` (the one task that owns the account state), `accounts_store` (the files of
  `accounts/`), `oidc` (discovery, authorization URL, exchange and verification), `oidc_http` (the
  `ureq` closure), `api` (the `/api` routes), `cookies` (cookie names and texts). The `[[oidc]]` and
  `[[admin]]` tables are read from the file only, with no `CURVYO_SYNC_` variable.
- Decision 2: the `login` field of `/.well-known/curvyo-cloud` follows the effective login while the
  server runs (a `watch` published by the accounts task), not a value fixed at start.
- Decision 5, admin socket additions (one JSON line each way): `{"command":"accounts"}` →
  `{"ok":true,"accounts":[{"account":"<32 hex>","provider":"<id>","name":"<s>","created":"YYYY-MM-DD",
  "last_sign_in":"YYYY-MM-DD","admin":bool,"sessions":n}]}`; `{"command":"identities"}` →
  `{"ok":true,"login":"off"|"optional","started":<Unix s>,"identities":[{"time":<Unix s>,
  "provider":"<id>","ref":"<4>","reason":"no-account"|"email-domain"|"group"|"full","name":"<s>",
  "subject":"<s>"}]}`; `settings` adds `"login"` and `"create_on_first_login"` after the quotas and a
  top-level `"effective_login":{"login":..,"off_because":null|"no-provider"|"no-https"}`;
  `settings-set` takes keys `login` (`"off"|"optional"`) and `create_on_first_login` (`true|false`) and
  answers `"unreachable":[ids]` after turning login on; new error words `no-provider`, `no-https`. The
  socket sends `rooms` and `delete-room` to the hub and the rest to the accounts task.
