# ADR 17n3: Stream tags for on-demand fetch, the sealed cloud index, Recent, quotas, limits and room deletion

**Status:** Proposed 2026-12-08 (architect) for `specs/yccg-cloud` slices a (limits, quotas,
deletion) and c (tags, index, Recent). Was `needs-customer` (persistence/sync; what the server
learns); settled by the customer's answer to Frage bk1e (A, 2026-12-08). Amends on acceptance, by notes
there: ADR 0031 decisions 5 (relay protocol 4) and 10 (snapshots per stream), ADR 0037 decisions 5
("the relay cannot group records by document") and 7 (one snapshot stream per room), ADR 0040
decision 1 (devices list fields), ADR 0062 decision 1 (one more sealed stream in the group room),
and the "no recent list" sentences of specs `0051` and `0001` (the customer decides that in the
spec). Relay protocol 4 is one bump shared with ADR zway (tickets, links) and ADR m3wr (channels).

## Customer answers 2026-12-08

- **Frage bk1e A**: the cloud may see which stored records belong to one document; decisions 1, 2
  and 4 stand, and decision 9 lists what it learns. The byte layouts and the label
  `curvyo-stream-tag-v1` are in `docs/security/cloud-cryptography-and-data.md` (E4, §2.1).
- **Frage 183b A** with the customer's remark (a later public paid instance of his company,
  outside this project): the limits and quotas of decision 6 are per source and per account, not
  per trusted household; no billing.
- **Frage eypw** (open, default A): behind a proxy the "source address" of decision 6 is the client
  address of ADR 49wc decision 3, never an untrusted forwarded header.

## Context

A workspace room carries the list replica and every document of the workspace in one log, each
record sealed with its stream id inside (ADR 0037 decision 5), and one snapshot stream cut into
4 MiB parts that ignore document boundaries (decision 7). That design keeps the relay from
grouping records by document. It also means a fresh browser must download a whole workspace to
read one document: the snapshot parts mix documents, and the log tail since the snapshot (up to
4 MiB or half the snapshot, `snapshot_due`) is interleaved and unreadable to the relay. Criterion
47 asks for one document at no more than 15 percent of the workspace's bytes and the list with
thumbnails within 1 MB. The relay has no quota, no rate limit, no deletion (`findings.md`).

### Options: on-demand fetch

**A. A cleartext stream tag on each record, snapshots per stream** (chosen, Frage bk1e A).
**B. Keep ADR 0037's unlinkable log; a fresh browser downloads the whole workspace, list and
thumbnails first** (Frage bk1e B). The index shows at once; the first open of any document waits
for the workspace.
**C. One room per document.** Rejected: reverses ADR 0044 and ADR 0037 (N keyrings, N
connections, N rotations per removal).
**D. Range reads of a document-aligned snapshot with a sealed table of contents, no tags.**
Rejected: the interleaved tail still has to be read whole, and the ranges read reveal sizes
anyway.

### Options: where the index and Recent live

Index: **the workspace list replica, extended** (chosen) versus a separate per-maker index room
(rejected: a second source of names next to the list, and other makers' edits in a shared
workspace would not reach it). Recent: **a sealed stream in the device group room** (chosen) versus
the workspace list (rejected: what a maker opens is private to his device group, criterion 63)
versus local only (the spec wants it on every device).

## Decision

1. **Stream tag.** `tag = SHA-256("curvyo-stream-tag-v1" ‖ room id ‖ stream id)[0..16]`, computed
   by clients. Stream ids: ADR 0037 decision 5's (document id; workspace id for the list); in the
   group room fixed ids for the devices list, the library stream, the Recent stream, and each
   library blob's id. Asset records belong to their document's stream. Records of protocol 3 and
   older carry the zero tag. The relay sees 16 opaque bytes per record; stream ids stay sealed.
2. **Relay protocol 4** (golden file per frame; 1 to 3 still admitted except as below):
   - `Hello{…, streams: all | [(tag, since_seq)]}`, `Fetch{[(tag, since_seq)]}` to add streams to
     a connection; the relay sends keyring entries first (as today), then per stream its newest
     snapshot and its records after it, and live records only of subscribed streams.
   - `Push{client_id, kind, tag, envelope}`.
   - `SnapshotPart{tag, covers_seq, index, last, envelope}`: snapshots are per stream; the relay
     keeps the newest complete one per tag and prunes that tag's records up to `covers_seq`.
     `snapshot_due` (ADR 0037 decision 7's thresholds) is evaluated per stream.
   - `BlobPut{tag, envelope}` (at most 64 KiB, replaces the previous blob of the tag),
     `BlobGet{[tag]}`, answered `Blob{tag, envelope | absent}`.
   - `Nack{client_id, reason: full | rate | store}`: the record is not stored, the connection stays
     (unlike `Refused`, which ends it).
   - `Usage{used, quota}` after `Welcome` and after a change, at most once a minute.
   - `DeleteRoom{signature}` over `"curvyo-delete-room-v1" ‖ room ‖ nonce` (the connection's
     challenge nonce) by a current admin of the room (decision 7).
   - From ADR zway: `Ticket`, `Link`, `BackupLink`; from ADR m3wr: `ChannelOpen`, `ChannelMsg`,
     `ChannelClose`.
   A room switches to tagged mode at its first tagged snapshot; from then a protocol 3 `Hello` to
   it is refused `protocol` (update the app). `curvyo-crypto-core` is unchanged: the envelope and
   its associated data stay as they are.
3. **The cloud index** (criteria 45 to 48, 56). The list replica (ADR 0037 decision 6) gains, per
   document node, the registers `modified` (Unix ms of the last save), `bytes` (packed size),
   `pages` (count) and `thumb` (present when a thumbnail blob exists); readers ignore registers
   they do not know, so the list's `format_version` stays 1 (the implementer confirms the reader;
   else it is 2 with a golden file). The saving device writes them in the commit of its save. The
   devices list's `workspaces.<id>` gains `modified`, `bytes` and `documents`. **Thumbnail:** a
   112 × 80 PNG of at most 16 KiB, rendered at save by the frontend code of ADR 0084's page
   pictures, sealed as a blob under `tag(room, "thumb" ‖ document id)`; a save without one leaves
   the old blob or none (placeholder, criterion 46). A fresh browser's File tab reads: the group
   room's devices list and Recent streams, each listed workspace's list stream, and thumbnails by
   `BlobGet` for rows near the view (criterion 48).
4. **Opening and keeping** (criteria 47, 52, 53). Opening a document subscribes its tag: its
   snapshot, its records, its assets. A browser keeps opened documents in IndexedDB, least recently
   used, within 500 MB; "Keep on this device" subscribes every tag of the workspace. Desktop synced
   workspaces subscribe all streams (files on disk, unchanged behaviour).
5. **Recent** (criteria 45, 49, 50, 63). A third sealed stream of the device group room: module
   `recent_list` in `curvyo-document-core` beside `devices_list`, a Loro map, `format_version = 1`,
   golden file: `entries.<document id hex> = {workspace, opened}` (Unix ms), register `cleared`
   (entries opened before it are hidden), register `on` (default true once the group syncs a
   workspace). Written when a synced cloud document is opened, at most once a minute per document;
   the writer deletes entries beyond the newest 50; the File tab shows the newest 12. Remove deletes
   the key, Clear sets `cleared` and deletes, Off sets `on = false` and clears. Only the opener's
   group writes, so a shared workspace's other makers never see it. Local-only desktop workspaces
   keep `recent-workspaces.toml`.
6. **Limits and quotas** (criteria 9, 10, 11, 16, 58). Pure `relay::Limits` in `curvyo-sync-core`,
   clock passed in; numbers in the config file (ADR 1zr0) with these defaults **(Proposal)**:
   - unauthenticated connections: at most 16 per source address and 512 in total, 10 s from accept
     to admission, else closed; admitted connections do not count against these;
   - failed proofs or tickets: 30 per source address per minute, then that address is refused
     `rate` for 60 s;
   - per room: 100 records per second, bursts of 1,000, beyond them `Nack{rate}`; a message stays
     at most 64 MiB (ADR 0031);
   - quota: a room's bytes on disk (keyring, live log, snapshots, blobs). Room quota default 2 GB,
     per-account quota (sum of its linked rooms) and an instance total, both unset by default, all
     set in the admin view. A push, blob or snapshot that would exceed one gets `Nack{full}`;
     a snapshot upload is admitted as long as the room after its swap and prune is no larger than
     before, so a full room can still compact. Raising a quota lets writing resume without
     re-pairing. The app shows `Usage` and the 90 and 100 percent messages.
   - a store write that fails (read-only, disk full) answers `Nack{store}`; the room is retried on
     the next write; reads are served; the server stays up.
7. **Room deletion** (criteria 12, 13, 35, 36, 87). By `DeleteRoom` from a current admin of the
   room, by the admin socket or view, or by an account deletion. The room's directory is removed
   and `<data>/tombstones/<room hex>` written; every connection gets `Refused{deleted}`; a later
   `Hello` or a genesis for that id gets `deleted`. Tombstones are 16-byte names and are kept.
   Devices keep their copies and can share them again as a new room. `tombstones/` is data
   directory format 2 (ADR rz9m decision 1), written from slice a, so a binary without room deletion
   refuses a directory that has tombstones.
8. **Compaction duties.** Clients still make snapshots (ADR 0008 §6), now per stream. The server
   compacts files only: it rewrites a room's `log` without pruned records when they are more than
   half of the file (temp-then-rename), and drops replaced snapshot parts and blobs at once.
   Tombstoned documents of the list (ADR 0037 decision 6) keep costing quota; that debt stays.
9. **What the relay learns in addition** (Frage bk1e A): which records belong to one stream, hence
   the number of documents per workspace, each one's size and edit times, which documents a device
   opens and when, thumbnail sizes and replacement times, how often Recent changes, and quota
   numbers. Not names, content or which document is which. The Sync block's sentence and the
   guide's "operator can and cannot see" table list it.

## Frage bk1e (CLOUD-FETCH), as it was asked (answered A)

- A: Yes. Opening one document in a fresh browser downloads only that document. The server can
  then count your documents per workspace and see each one's size and when it is edited or opened;
  never names or content.
- B: No, as today. The list and thumbnails still show first, but opening any document in a fresh
  browser first downloads the whole workspace.
- Recommendation: A. Default if unanswered: A. Changes if B: decisions 1, 2 (tags, per-stream
  snapshots, `Fetch`) and 4 fall away; thumbnails become one sealed blob per workspace; criterion
  47's 15 percent bound and criterion 53's distinction fall away.

## Consequences

- One protocol bump carries tags, quotas, deletion, tickets and channels; the server is upgraded
  before the apps, and a tagged room refuses protocol 3 apps.
- The data directory changes format: `tombstones/` in slice a (format 2), records gain the tag,
  per-stream snapshot directories and blobs in slice c (format 4); the migrations are ADR rz9m's.
- Recent exists, sealed, per device group, off by one switch; the server sees only that the group
  room changes.
- Room creation is still open to anyone who reaches a cloud without login required; the limits
  bound what one source can hold, the quota what one room can store.

## Notes 2026-12-11 (`yccg-cloud` PR a1, architect review)

- Decision 6: An unadmitted connection is closed 9 to 10 s after its accept (1 s tick).
- Decision 6: Clients treat `Rate` and `Busy` as temporary and reconnect with backoff. Protocol 1 to 3 clients over the rate, or hit by a store failure, are closed without a frame.
- Decision 6 (fix round 2, 2026-12-11): a connection over the per-source or total limit is refused at its first frame, when its protocol is known: a protocol 4 `Hello` receives `Refused{rate}` or `Refused{busy}` and a close; a `Hello` of protocol 1 to 3, or any other first frame, gets a close without a frame; one that sends nothing for 1 s (`REFUSED_HELLO_WAIT_MS`) is closed without a frame. `Refused{rate}` never reaches a client whose version is unknown or older than 4.
- Decision 6: A failed store write rescans the room from disk.
- Decision 6: Pairing and backup connections count against the unauthenticated limits.
- Decision 6: An IPv6 source is its /64.
- Decision 6 (implementer): the failed-proof window (`limits.failed_proof_window_ms`, default 60 s) is a setting like the other numbers.

## Notes 2026-12-13 (`yccg-cloud` PR a4, architect pre-build pass)

- Decision 6, what counts **(Proposal)**: a room's stored bytes are its keyring entries' bytes, the
  envelope bytes of its live records and the envelope bytes of its current snapshot's parts (blobs
  join in slice c). `curvyo-sync-core::relay` counts them from its own index (module `relay/quota.rs`,
  no I/O; the server's startup scan fills the index as today). Not counted: the files' framing (13
  bytes per log record, the snapshot and keyring headers) and staged snapshot parts (bounded by
  `STAGED_BYTES_MAX`). `Usage.used` and the admin socket's room size are this one number. The quota
  numbers are passed in by the server (`Relay::set_quotas`, at start and after every settings
  change, from `accounts/accounts.json`, ADR k68q note 2026-12-13); the relay adds up the instance sum from its rooms' counters when a total is set
  (Proposal of the build).
- Decision 6, the checks: a push passes the rate first, then is refused `Nack{full}` when `used + len`
  exceeds the room quota or, with a total set, the instance sum plus `len` exceeds the total. A
  `Snapshot`, or the `last` `SnapshotPart`, is admitted when the room's size after its swap and prune
  (used, minus the records it covers, minus the current snapshot, plus the new parts) is within the
  quotas or no larger than before; otherwise its staged parts are dropped (`DropStagedParts`) and a
  protocol 4 uploader gets `Nack{client_id: 0, full}` (a protocol 1 to 3 uploader nothing: the
  snapshot is dropped as an older-than-stored one is today, the connection stays). `client_id` 0
  means "not a push" (clients number pushes from 1). Keyring entries, a genesis included, are
  counted but never refused by a quota: a removal or rotation must always land (ADR 0031 decision
  6a). Lowering a quota below a room's use deletes nothing.
- Decision 2, `Nack` and `Usage`: `Nack` reason 3 is `full` (wire unchanged, `client_id u64 ‖ reason
  u8`). `Usage` is relay tag `0x91`, `used u64 ‖ quota u64` (little-endian), where `quota` is the
  room's own quota, never the instance total or what is left of it (that would tell a room's
  members how much the other rooms store). Protocol 4 only: sent right after `Welcome`, then on the
  hub tick to each admitted connection whose last sent `(used, quota)` differs, at most once per
  60 s per connection (`USAGE_INTERVAL_MS`). The client **(Proposal)** sends a push nacked `full`
  again at the next `Usage` with room for it or after 60 s (`FULL_RETRY_MS`), never every
  `NACK_RETRY_MS`; so a raised quota resumes writing within a minute, without re-pairing.
- Decision 2, protocol number: stays 4. No release was cut since PR a1 (`frame/mod.rs`: later
  frames of the epic join 4 until a release is cut), and a client built from a1 to a3 drops a frame
  it cannot decode (`client/inbound.rs`), so it ignores `Usage`, reason 3 and reason 12. A client of
  protocol 1 to 3 never receives `Usage`; a push over a quota closes it without a frame, as `rate`
  and `store` do.
- Decision 7, the frame: `DeleteRoom` is client tag `0x11`, `signature [64]` over
  `"curvyo-delete-room-v1" ‖ room [16] ‖ nonce [32]`; the nonce is the `Challenge` nonce of the same
  connection (kept in the admitted stage), the key is the connection's admitted identity, so a
  signature is useless on any other connection. A current admin is `Keyring::role(identity) ==
  Some(Role::Admin)` in the relay's replayed keyring when the frame arrives. A bad signature or a
  non-admin gets `Refused{forbidden}` and a close; the room is untouched. New refusal reason 12
  `deleted`.
- Decision 7, order and crash safety: the relay emits `Store(Delete{room})`, then `Refused{deleted}`
  and a close to every admitted connection of the room (protocol 1 to 3: a close without a frame),
  forgets the room and adds its id to a tombstone set. The store (1) creates `tombstones/` if missing
  and syncs `<data>`, (2) creates the empty file `tombstones/<room hex>` and syncs `tombstones/`
  (the commit point), (3) removes `<room hex>/` and syncs `<data>`. A failure in (1) or (2) is a store
  failure: the rescan finds the room, `store_failed` rebuilds it and takes the id out of the set, and
  a protocol 4 requester gets `Nack{client_id: 0, store}`. A failure in (3) is logged and the
  deletion stands. At start, before the room scan, every tombstone whose room directory still exists
  gets it removed (a crash between 2 and 3), and the tombstoned ids are passed to the relay. The
  admin socket's `delete-room` calls the same relay function without a signature.
- Decision 7, where a deleted id is refused: when the `Proof` of a `Hello` for it verifies (where
  membership is decided today), so nothing about the room reaches an unproven connection, and the
  genesis stage is never reached for that id. A tombstone is an empty file named by the 32 lowercase
  hex digits of the id; the server never removes one.
- Correction (a4 review): the tombstone set is also checked in the genesis-or-claim stage, so a
  connection proven before the deletion cannot send a genesis for the id afterwards.
- Waiting joiner (a4 UX review 2) **(Proposal of the build)**: the relay sends a snapshot only at an
  admission, so a joiner admitted to a room that held nothing (the first snapshot was refused `full`)
  would wait for ever once the snapshot is stored. A session that is admitted, joined as an invite, has
  received no snapshot yet and gets a `Usage` whose `used` is larger than the last one it saw reconnects
  (the existing `resync`), once per `Usage`; no frame and no relay change. The relay has no existing
  path that sends a newly stored snapshot to connections that hold none (`relay/room_snapshot.rs`
  swaps it in and sends it to no one); building one is the alternative.
- A held push keeps the full state: an `Ack` of another push does not clear `blocked` while a push
  refused `full` or rate-limited is still held (`full_hold`, `retry_nacked`); the UI shows the state
  from the first refusal. The full alert names the quota of the latest `Usage`, which the relay sends
  at most once a minute; after an operator lowered the quota the alert can name the old one until then.

## Notes 2026-12-14 (`yccg-cloud` PR b2, architect pre-build pass)

- Decision 6, the per-account quota: `Quotas` gains `per_owner` (account → bytes, set by the accounts task with the
  other quotas). A push, a `Snapshot` or the `last` `SnapshotPart` of a room linked to an account must also keep
  the sum of that account's linked rooms within its quota, by the same rules as the room quota (`Nack{full}`,
  compaction always admitted). `Usage.quota` stays the room's own quota: an account quota left would tell a
  room's members how much the owner's other rooms store. Unlinked rooms count only against the room quota and the
  total. Linking never fails on a quota.
- Decision 6, failed tickets count with failed proofs per source (`Limits::failed_proof`).
- Decision 7, an account deletion deletes each linked room through the relay's own deletion (each tombstone is
  that room's commit point), and every room deletion removes the room's link in the same handling (ADR k68q note
  2026-12-14 (b2) for the order across the two tasks).

## Notes 2026-12-17 (`yccg-cloud` PR c1, architect pre-build pass)

- Decision 3, the document registers: `modified` (Unix milliseconds of the saving device's clock, i64),
  `bytes` (the packed container's size, i64) and `pages` (count, i64) are three keys of the document node's
  meta map in `workspace_list`, each its own register, written by the device that saves the document in one
  list commit with the save. A build that predates them keeps them when it renames or moves the node (it
  writes `name` or moves the node only, `workspace_list.rs` `rename`, `move_to`) and never updates them, so
  after a save by such a build they are stale until the next save of a current build. The reader reads only
  the keys it knows (`workspace_list_view.rs` `read_node`) and `check_format` reads only the root register, so
  the list's `WORKSPACE_LIST_FORMAT_VERSION` **stays 1** (confirmed against the code; a golden list with the
  registers is read by the same `entries()`, unchanged). `thumb` is **not written in c1**: it names a blob,
  and blobs come with c2, which decides its value (a content hash of the blob, so a reader knows when to fetch
  again, is the architect's lean; a `true` cannot tell a replaced thumbnail).
- Decision 3, the workspace summary **(corrected)**: not in `workspaces.<id>`. That entry is one register
  holding the whole map `{name, on, left?}` (`devices_list.rs` `switch_workspace`, `leave_workspace`), so a
  device that rewrote it with fresh numbers after each save would, by last-writer-wins on the whole value,
  undo a switch-off another device wrote a moment before. The summary is a new top-level map `summaries` of the
  devices list: key the workspace id (32 hex), value one register `{modified, bytes, documents}` (Unix ms,
  sum of the visible documents' `bytes`, count of visible documents, all i64), derived from the writer's list
  replica and written by a device after it committed a save or a list change to that workspace, coalesced to
  at most one write per workspace per 30 s **(Proposal)**. A reader that predates the map ignores it;
  `DEVICES_LIST_FORMAT_VERSION` stays 1 (ADR 0040 note 2026-12-17). Two devices that save the same
  workspace within one window: one summary wins and lags by one save until the next write; different
  workspaces never touch each other (criterion 56). One source per row: a workspace row reads `summaries`
  (on every device, and in c2 before any list stream is fetched, so a list of 200 workspaces needs no room
  connection per workspace); a document row reads the list replica's registers.
- Decision 5 and spec `39n4`: the desktop's `recent-documents.toml` (`curvyo-storage-io/src/recent_documents.rs`,
  R-SYS-014) is never read into, merged with or uploaded to the Recent stream; the stream starts empty. How
  the two lists sit side by side is a customer decision before c3 (CLAUDE.md §3; the lead asks it), not before
  c1: c1 writes nothing of Recent.
- What the relay learns from c1: nothing new in kind. No frame, protocol number (4), data directory format (3)
  or envelope changes. A save now adds a sealed list record to the workspace room and, at most every 30 s, a
  sealed devices-list record to the group room: sizes and times only (decision 9 unchanged).
- Answers to `specs/yccg-cloud/ux-notes.md` 18.10 (same day). **A1:** the summary's three fields are each
  optional. A writer takes them from its list replica only: `documents` always, `bytes` only when every visible
  document has its `bytes` register, `modified` the newest register or absent. A c1 device caught up on a
  workspace room whose devices list has no `summaries.<id>` writes the first one, once per app run. **A2
  (replaces "at most every 30 s" above):** the saving device commits the summary to its local devices-list
  replica in the save's step (its own row changes at once); only the group-room export of summary-only changes
  is held, with a leading edge (the first change after a quiet period goes out at once) and a **15 s** window
  (Proposal, a named constant), so other devices see it within criteria 44c's and 56's 30 s. **A3, decision 6:**
  `Usage.quota` stays the room's own quota and `Nack{full}` stays without a cause; the client calls a `full` the
  room's when the last `Usage` has `used + len > quota`, else the cloud's (account or total, one text). The
  relay checks no quota on keyring entries, so a genesis is never refused as full; a new room meets the full
  account at its first snapshot (`Nack{client_id 0, full}`).
