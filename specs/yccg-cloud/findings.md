# Cloud: state of sync, connector and browser storage (survey, 2026-12-08)

Input for `specification.md`, `adrs.md` and `plan.md` of `yccg-cloud`. Read from the code and
docs on `main` at `05b3f8b92`; items marked *(inferred)* were not read directly.

Customer request (2026-12-08): grow sync into a cloud that (1) also runs in the local network,
(2) the machine connector can connect to, really securely, (3) stores documents so the browser
works better, above all recent documents, (4) offers logins, also with OpenID.

## 1. What exists

### Relay (`curvyo-sync-server`, ADR 0031, 0037, 0040, 0041, 0044, 0062)

- One axum binary: `GET /` WebSocket (binary frames), `GET /healthz`. Flags `--listen`
  (default `0.0.0.0:8787`) and `--data` only (`config.rs:73-80`). No TLS in the binary
  (ADR 0031 d.11); `wss://` only behind a reverse proxy.
- Store: plain files, one directory per room (`keyring.log`, append-only `log`, client-made
  `snapshot`), `backups/` for passkey backups (`store.rs:1-15`). One process per data directory.
- Document-blind: sealed bytes only. It sees keyrings (device public keys, membership), record
  sizes and times.
- Admission: Ed25519 challenge; member of the room's keyring, a valid genesis of an unknown room,
  or a valid invite claim (`curvyo-sync-core/src/relay/admission.rs`). Any genesis creates a room.
- No quotas, no rate limits, no room deletion, no admin view, no metrics, no CI image.
- Deployment: hand-built distroless image, `docs/guides/sync-server.md` (systemd or `docker run`).
- A newly admitted device recovers every document from the newest snapshot plus log tail.

### Identity today

- Devices, not people: device group per maker, pairing by 8-character code (CPace) with check
  words, roles admin/member per device, invite links `curvyo://join?server=...#2....`.
- Browser keys in IndexedDB under a non-extractable AES-GCM key; optional passkey backup under an
  anonymous id, tied to one web origin and one server (`technical-debt.md:552-560`).
- Recorded decisions against accounts: ADR 0007 ("No user accounts of ours", customer sign-off
  2026-10-02), ADR 0004 lines 214-222 (no growth into accounts without a new ADR), R-SYS-012
  (sync "without invite links, accounts or passwords"), R-ASSET-004, R-ASSET-008.
- The recorded door: ADR 0040 lines 377-388 ("Hybrid": a later accounts ADR adds a login record
  pointing to the same backup id; device keys and backup format stay), Frage 145 answer A
  (2026-11-04), customer remark in spec 0096 line 151.
- OpenID Connect is mentioned nowhere.

### Documents in the browser

- Open = hidden file input, Save = blob download; no File System Access API, no OPFS, no stored
  handles (`frontend/src/platform/host.ts`). ADR 0004 planned "cloud-first" for the browser.
- No recent documents list in either build (ruled out as a privacy decision in spec 0051 line 142
  and spec 0001 line 203). Desktop has recent workspaces only (`recent_workspaces.rs`).
- A paired browser already holds synced workspaces in IndexedDB as plaintext containers, with
  names, modified times, create/move/delete, a quota line and offline use
  (`platform/browserWorkspaces.ts`, spec 0096 criteria 33-40).
- Missing there: the workspace list is not shown in the File tab in the browser
  (`useWorkspace.ts:274-277`), no row thumbnails, the browser cannot start a workspace
  (criterion 38), it must pair with a desktop first, it downloads every document, and clearing site
  data loses everything without a passkey backup.
- Thumbnails and page summaries exist inside the container (ADR 0084: `thumbnail.png`,
  `library.json`, `pages/<id>.png`), readable only from plaintext, so never by the server.
- The web app is a static build on GitHub Pages (`docs/deploy-demo.md`: "There is no server
  part"). `base: "./"`, no service worker. Nothing stops a server from serving `dist` on its origin.

### Machine connector (ADR 0035, 0070, 0071, 0107, 0112)

- LAN only: inbound TLS 1.3 listener (rustls, `ring`), self-signed P-256 key, clients pin the
  SPKI hash; pairing by 8-character code with SPAKE2; bearer tokens (hash stored, never expire);
  roles owner/member, a member's Start waits for an owner; `RevokeClient`; `admin.log`, `jobs.log`.
- Only the desktop app and `curvyoctl` reach it; the browser has no path (all calls go through
  Tauri `invoke`, `hooks/useConnectorLink.ts`).
- ADR 0070 (connector as a member of its own machine room, one outbound `wss://`, end-to-end
  Noise KK channel through relay frames `ChannelOpen/Msg/Close`, enrolment by CPace,
  `--host-relay`) is decided and **entirely unbuilt**. Spec 0064 criteria 7 (browser) and 8
  (outbound-only) are open.
- Discovery: `_curvyo-conn._tcp` through Avahi, Linux only. No discovery for the relay.

## 2. Gaps against the request

| Request | Gap |
|---|---|
| Runs in the LAN | Works for desktop over `ws://`. A browser needs a secure context: an https page cannot open `ws://`, and `crypto.subtle` and passkeys need https. So the server needs TLS of its own that browsers trust, must serve the web app on the same origin, and should be discoverable. |
| Connector to the cloud, really secure | Build ADR 0070. Beyond it: key in plain PEM (0600), no key or token rotation, tokens never expire, logs not tamper-evident, no failed-login log, 8 connection slots that unauthenticated peers can hold *(inferred)*, connector not bound to an owner identity, a relay can withhold a removal, no update channel. |
| Documents in the cloud, recent documents | Storage exists as sealed workspace rooms. Missing: a list without downloading everything (sealed index with names, times, thumbnails), on-demand download, a browser that starts with no desktop, a recent list in the File tab, quotas, room deletion, server-side compaction limits. |
| Logins, OpenID | Nothing exists. Needs an ADR revising 0007, an account store, sessions, OIDC relying party, and the link from an account to the device group and key backup (ADR 0040 hybrid). |
| Operations | Admin view, quotas, rate limits, metrics, image in CI, backup and restore guide, upgrade path of the data directory. |

## 3. The central tension

A login proves who somebody is; it does not carry the document keys. With end-to-end encryption
(R-COLLAB-006) a fresh browser that logs in still needs a key source: a passkey (PRF), a recovery
code, or pairing with a device that is online. If the server may read documents, login alone is
enough and lists and thumbnails come from the server, at the price of R-COLLAB-006.

## 4. Customer questions (defaults apply until answered)

- Frage sw00 (CLOUD-E2EE): may the cloud read documents? Default A: no, end-to-end stays.
- Frage kvpe (CLOUD-ACCOUNTS): which accounts? Default A: local users plus OpenID Connect, no e-mail.
- Frage 183b (CLOUD-HOSTED): do we run a public instance? Default A: no, self-hosted only.
- Frage d62p (CLOUD-LOGIN): is a login required to sync? Default A: the instance admin chooses;
  pairing without an account keeps working where the admin allows it.
