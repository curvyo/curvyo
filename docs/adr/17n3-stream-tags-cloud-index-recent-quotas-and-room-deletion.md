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

## Notes 2026-12-22 (`yccg-cloud` PRs c2 and c3, one PR, architect pre-build pass)

What the code has after c1 and c1b, checked: no tag anywhere on the wire. `StreamTag` is only the relay
index's column, always zero (`relay/bodies.rs`; `relay/records.rs` refuses a non-zero one); a workspace room
has one whole-room snapshot stream (ADR 0037 decision 7, `workspace_stream.rs`); the browser's runner holds
every switched-on workspace whole in IndexedDB `curvyo-workspaces` (database version 1); a list node has
`modified`, `bytes`, `pages` and no `thumb`; every save of both builds already joins a `thumbnail.png` of
160 x 112 px into the container (`frontend/src/lib/pageThumbnail.ts`, ADR 0084 decision 10); the group room
routes every record that does not start with the library stream id as a devices-list update
(`library_stream.rs` `route_group_record`), and its snapshot carries the devices list, the library and the
fonts only; data directory format 3; protocol 4. The decisions below are **(Proposals)** of the architect,
vetoable at the demo, except where a line names the customer.

- Decision 2, **protocol 5** (corrects "one bump, 4"): a build of PRs a1 to c1b speaks 4 and drops every frame
  it cannot decode (`client/inbound.rs`); in a tagged room it would miss every tagged record without a word
  and push untagged ones. Tags therefore need a number such a build does not claim. `PROTOCOL_VERSION` 5,
  `OLDEST_PROTOCOL_VERSION` stays 1. No frame of 1 to 4 changes its tag or layout (`Hello` keeps no
  `streams` field); tags come only in new frames, which a connection of 1 to 4 that sends one is refused
  `protocol` for:
  - client `TaggedPush` `0x16`: `client_id u64 ‖ kind u8 (0 update, 1 asset) ‖ tag [16] ‖ envelope (rest)`;
    an all-zero tag is malformed (the zero tag is `Push`);
  - client `TaggedSnapshotPart` `0x17`: `tag [16] ‖ covers_seq u64 ‖ index u32 ‖ last u8 (0 or 1) ‖
    envelope (rest)`;
  - client `Fetch` `0x18`: `count u16 ‖ count x (tag [16] ‖ since_seq u64)`, `count` 1 to 256
    (`FETCH_TAGS_MAX`);
  - client `BlobPut` `0x19`: `client_id u64 ‖ tag [16] ‖ envelope (rest)`, envelope at most 65,536 bytes
    (`BLOB_ENVELOPE_MAX`, else `Refused{too-large}`); answered `BlobStored` or `Nack{client_id, full | rate
    | store}`; `client_id` from the same counter as pushes; a blob put counts against the record rate;
  - client `BlobGet` `0x1a`: `count u16 ‖ count x tag [16]`, `count` 1 to 64 (`BLOB_GET_MAX`);
  - relay `TaggedRecord` `0x94`: `tag [16] ‖ seq u64 ‖ kind u8 (0 update, 1 asset, 2 snapshot) ‖ envelope
    (rest)`; a zero-tag record still goes out as `Record`;
  - relay `Blob` `0x95`: `tag [16] ‖ present u8 (0 or 1) ‖ envelope (rest, empty when absent)`, one per asked
    tag, in the order asked;
  - relay `BlobStored` `0x96`: `client_id u64`.
  Golden `curvyo-sync-core/tests/fixtures/frames_v5_tags.bin`. Client fallback: a `Hello` of 5 refused
  `protocol` before `Welcome` is asked again as 4, with a fresh ticket when the first was spent (a ticket is
  one use); 4 to 3 stays as built (never after a ticket). A version 5 app on a protocol 4 server works as c1
  does (whole workspaces, no thumbnails). Servers before apps.
- Decision 2, **tagged mode and the zero tag**: a room is tagged when its store holds a tagged record,
  snapshot or blob (derived at the startup scan, no flag file). In a tagged room a `Hello` of 1 to 4 is
  refused `protocol` when its `Proof` verifies (where `deleted` is decided, so an unproven peer learns
  nothing of the room); a connection of 1 to 4 that is open when the room becomes tagged gets
  `Refused{protocol}` and a close. This is criterion 41's tagged-room half. The **zero tag is the untagged
  part** of every room: `Push`, `Snapshot`, `SnapshotPart` and `Record` as before. The device group room,
  `0092` document rooms and machine rooms stay untagged; decision 1's fixed group stream ids are not used in
  slice c (nothing needs them: the group room is read whole at unlock, as today).
- Decision 2, **what a version 5 connection receives**: `Hello{since_seq}` below `u64::MAX` is **all mode**:
  keyring entries, `Welcome`, then the zero-tag snapshot and each tag's snapshot whose `covers_seq` exceeds
  `since_seq`, then every stored record after `since_seq` in sequence order (tagged ones as `TaggedRecord`),
  then everything live; a desktop and a kept browser workspace use it, with today's one room cursor (record
  sequences are room-wide). `since_seq == u64::MAX` is **subset mode**: keyring entries and `Welcome` only
  (what the a0 room probe already reads), then live keyring entries, zero-tag records and records of the
  fetched tags. `Fetch` (subset mode only; in all mode `Refused{protocol}`) adds tags: per tag, in the
  frame's order, its newest complete snapshot when its `covers_seq` exceeds the given `since_seq`, then its
  records after it. The client sends `Ping` right after `Fetch`; the `Pong` marks the end of that catch-up
  (no new frame). There is no unsubscribe: a stream is dropped by the next connection not fetching it. A
  subset client always fetches the zero tag with the list's tag.
- Decision 2, **per-tag snapshots**: a tag's snapshot covers that tag's records up to `covers_seq`; the swap
  prunes only those, and a zero-tag snapshot only zero-tag records. Staging has one owner per tag (ADR 0037
  decision 7's rule, per tag); `STAGED_BYTES_MAX` bounds all staged parts of a room together.
- Decision 1, **the tag bytes**: `SHA-256("curvyo-stream-tag-v1" ‖ room id [16] ‖ stream)[0..16]`, `stream`
  being the document id [16], the workspace id [16] for the list, or `"thumb" ‖ document id` (21 bytes) for a
  thumbnail blob; label and room are of fixed length, so the variable end is unambiguous. Vectors computed
  independently, golden in `curvyo-sync-core`. **A reader never trusts the clear tag**: every record,
  snapshot entry and blob is routed by its sealed stream id (ADR 0037 decision 5's inner header, the
  snapshot entry's stream, the blob's header), and one whose tag differs from the tag of its sealed stream is
  dropped as a relay fault, with one notice per session.
- Decision 2, **snapshot plaintext and when it is due**: a tag's snapshot is ADR 0037 decision 7's snapshot
  stream v1 with exactly one entry (the stream id; the list's Loro snapshot or the document's
  `container::pack` bytes), cut by `split_snapshot`, so no new format. Due, per stream (pure
  `stream_snapshot_due`): tail bytes at least max(256 KiB, half the last snapshot) or tail records at least
  max(200, last snapshot bytes / 8 KiB). Built only from a replica that holds every record of the stream and
  every own acknowledged push it covers (c1 review 3 item 4), by any version 5 device holding the stream
  whole. So one stream's fetch is at most about 1.5 times its snapshot plus 256 KiB: criterion 47's 15
  percent holds for its 20 documents of 1,000 objects (each well above 200 KiB).
- Decision 2, **converting an untagged workspace room**: a version 5 device in all mode, caught up, that
  holds every stream of the room whole (a desktop, a browser that holds the workspace whole from c1, a kept
  workspace) uploads at its next snapshot one tagged snapshot per stream (list and every document, tombstoned
  ones included) covering the head, then a zero-tag snapshot whose stream has count 0 covering the same head,
  which prunes the zero-tag records. A cut midway leaves both parts, which readers import twice without harm
  (Loro import is idempotent), and the next due snapshot converts again. A workspace made by a version 5
  device is tagged from its first snapshot. Until a room is converted a subset browser reads its zero tag,
  that is the whole workspace, as in c1 (criterion 47's fixture must be a tagged room).
- ADR 0037 decision 9, **a removal in a tagged room**: the rotating device snapshots, under the new epoch,
  every stream it holds; a stream nobody holds stays on old-epoch records until its holder's next due
  snapshot (joiners receive every epoch, ADR 0031 decision 6a, so nothing becomes unreadable). Thumbnails
  are not re-sealed; the next save replaces them.
- Decision 3, **thumbnails** (corrects "112 x 80"): the blob is the saved container's `thumbnail.png`
  (160 x 112) byte for byte when it is at most 16,384 bytes (`THUMBNAIL_BLOB_MAX`); larger, the frontend
  draws that picture at 80 x 56 and encodes it as PNG; still larger, no blob (placeholder). No second
  renderer; the product owner rewords criterion 46. It is made where the editor writes the document's file
  (Save, or the close's write of criterion 51 f), never by a background writer. Plaintext `"CVTHUMB1" ‖
  document id [16] ‖ png`, sealed as a workspace-room asset envelope (E1, epoch key, header document id =
  workspace id, sender peer 0), put under tag(room, `"thumb"` ‖ document id). The `BlobPut` goes into the
  session's outbox **before** the list push that writes `thumb`, so a reader that sees the register finds
  the blob. Register `thumb` = `SHA-256(png)[0..16]` as a 16-byte Loro binary in the document node's meta,
  in the one commit with `modified`, `bytes` and `pages`; the list's `format_version` stays 1 (unknown keys
  are not read). A reader keeps a cached picture while its hash equals the register, else asks `BlobGet` for
  rows within the view plus 10 (criterion 48, read on document rows: a workspace row has no thumbnail,
  `ux-notes.md` 18.3); it shows a picture only when the envelope opens, the header's document id is the
  row's, the hash equals the register, the bytes start with the PNG signature and are at most 16,384 bytes;
  anything else is the placeholder, never an error (criterion 46). Quota counts blob envelopes; a blob is
  replaced by the next put of its tag and removed with the room.
- Decision 4, **browser store**: IndexedDB `curvyo-workspaces` goes to database version 2, so a page of an
  older server gets `VersionError` and opens no workspace instead of reading a partial one as whole. New keys
  (store `files`): `<id>|s|<document hex>` (`since_seq u64 ‖ complete u8`), `<id>|t|<document hex>` (`hash
  [16] ‖ png`), `<id>|a|<document hex>` (last opened on this browser, Unix ms, `u64`), `<id>|k` (keep mark,
  empty). The upgrade counts every stored document as opened at its stored `modified` and gives it the
  workspace's marker cursor. A kept workspace syncs in all mode (as a desktop), every other one in subset
  mode (zero tag, list, the documents stored, the open one). Least recently used within 500 MB of `<id>|e|`
  bytes; never evicted: the open document, a document with changes the room has not acknowledged (c1
  decision 1), a kept workspace's documents. Eviction deletes `|e|`, `|s|` and `|a|` and keeps `|t|`.
  Nothing of it is synced or sent. Opening shows progress against the list's `bytes` register; Cancel closes
  the connection and reconnects without that tag.
- Decision 4, **site data cleared** (criterion 54): nothing new on the wire. Unlock (criterion 31) reads the
  group room whole (devices list with `summaries` and, from c3, Recent), workspace rows come from
  `summaries`, an expanded workspace connects in subset mode, document rows and thumbnails follow, a document
  is fetched when opened.
- Decision 5, **Recent** (corrects "a third sealed stream"; built in c3): a third stream would be pruned by
  the next group snapshot of any device of PRs up to c2, which carries only devices list, library and fonts,
  and such a device routes its records as devices-list updates. Recent is therefore part of the devices list
  document, as `summaries` is (ADR 0040 notes 2026-12-17 and 2026-12-22): a map `recent`, key the document id
  (32 lowercase hex), value one register `{w: workspace id (32 hex), at: i64 Unix ms}`; registers
  `recent_cleared` (i64 Unix ms) and `recent_on` (bool, absent means on). Every build keeps unknown keys of
  that one Loro document, so no build loses it; `DEVICES_LIST_FORMAT_VERSION` stays 1. Module
  `devices_list_recent.rs` in `curvyo-document-core` (on `DevicesList`, no Loro type in its API), golden
  devices list with Recent read by the current and the c2 reader. Written by the opening device (desktop or
  browser) when a document of a workspace in the cloud (switched on, or joined) opens, at most once per
  document per 60 s; the writer then deletes keys beyond the newest 50 by `at`; exported through c1's
  coalescer (leading edge, 15 s). Shown per cloud section: the newest 12 entries after `recent_cleared` whose
  workspace lives on that cloud (its `share.json` server) and whose document is visible in a list this
  device holds; others are hidden, not deleted (criterion 66). Remove deletes the key; Clear sets
  `recent_cleared` to now and deletes every key; Off sets `recent_on` false, then clears; while off no
  device writes or shows, and a device that finds an entry while off deletes it (the race with a device
  that has not yet seen the switch). Only the opener's group writes, so a shared workspace's other makers
  never see it (criterion 63). 39n4's `recent-documents.toml` is untouched. **History:** Loro keeps
  earlier values in the document's history, so a removed or cleared entry stays, sealed, in the devices
  list's history on every device of the group and in the sealed group snapshot (customer question, see
  `specs/yccg-cloud/adrs.md` note 2026-12-22).
- Decision 9, **what the relay learns in addition, exactly**: per tag the records', snapshots' and blobs'
  sizes and times; which tags a subset connection fetches and when, that is which documents that browser
  opens (a desktop or kept workspace in all mode shows none); thumbnail sizes and replacement times; the
  conversion's one-time upload. From Recent only that the group room changes. Never names, content,
  pixels, or which tag is which document.
  **Correction 2026-12-22 (architect review 1 of c2, implementer stage 3):** "which tag is which" was
  inexact for the list. A workspace room's id is the workspace id (ADR 0037 decision 4) and the list's
  stream id is the workspace id too, so the relay computes the list's tag as `tag(room, room)` and can
  tell the list's records, snapshots and fetches from the documents' (that is, when list changes happen:
  documents and folders added, renamed, moved or deleted, summaries written). Which tag is which
  document stays unknown to it. Documented in `docs/guides/sync-server.md` and the security document.
- Decision 8, **file compaction**: the store rewrites a room's `log` without pruned records when they are
  more than half of its bytes (temporary file, `fsync`, rename, directory `fsync`; the index is rebuilt from
  the new file; a crash leaves the old or the new file). The data directory layout is ADR rz9m's note of
  this date.

## Notes 2026-12-22, answers to `specs/yccg-cloud/ux-notes.md` 20.13 and 21.7 (architect)

Each line is a **(Proposal)**, vetoable at the demo, except where a line names the customer. They amend the
notes above where they differ.

- **20.13 A1, progress and the unconverted room.** Shown `done` = the envelope bytes received for the opened
  document's tag since its `Fetch` (snapshot parts and records), shown as `min(done, total)` with `total` the
  list's `bytes` register; it holds at the total until the `Pong` that closes the fetch. The client knows a
  room is **converted** when the catch-up of its first `Fetch` (the list's tag, with the zero tag) delivered a
  tagged snapshot or a tagged record of the list's tag; else the room is unconverted, the zero tag brings the
  whole workspace with the list (as in c1), and an opening in it shows "Receiving..." without numbers. A
  document without a `bytes` register (saved by a build before c1) also shows "Receiving...". A room cut
  midway through its conversion counts as converted (the list's tag is there).
- **20.13 A2, when a browser fetches a workspace's list.** Confirmed as the UX notes read it, with one
  change: Recent does not fetch lists (21.7 A1 below). A list is fetched (subset connection, the list's tag and
  the zero tag) at the first press on its workspace row, at a Recent row's opening into it, and when Save to
  cloud's form needs that workspace's folders; then it stays on the device (`<id>|m|list.loro`, 20.13 A5). A
  workspace row reads only `summaries` (note 2026-12-17). Live connections: the open workspace's room, and
  each kept workspace's (all mode); a held list of any other workspace is caught up from its cursor at the
  next press on its row or the next Save to cloud pick of it, never in the background. Decision 3's "the File
  tab reads every listed workspace's list stream" is withdrawn.
- **20.13 A3, the opening sequence.** Confirmed. Receiving a document (a `Fetch` on the workspace's link and
  writing its file into the browser store) is not a project switch and runs outside the project gate (c1
  decision 6, `specs/yccg-cloud/adrs.md` note 2026-12-17); the old project stays open and editable. The
  switch (`openStored`) takes the gate when the document is complete, and the check of 18.14 runs then, not at
  the press. One opening at a time: a new press cancels the running one (Cancel = reconnect without that tag;
  the link's outbox survives the reconnect, c1 decision 2). The workspace-row case: the workspace opens first
  (gate, link runner to editor), the newest document is fetched on the editor's link, and opens by a second
  `openStored` only when the empty project is still clean at that moment.
- **20.13 A5, open part.** A workspace's list (`<id>|m|` keys) is **never evicted**: it is small (a few KB,
  about 100 KB at 200 documents), counts in the storage line's first number, and leaves only with the
  workspace (switched off, left, deleted on the server) or with the site data. Thumbnails (`|t|`) stay too.
- **20.13 A7, `Fetch` offline.** Confirmed: a press while the room is not reachable sends nothing and queues
  nothing. After a reconnect a browser fetches by itself only the open document's tag, the open workspace's
  list, the kept workspaces (all mode) and thumbnails (20.13 A10); never what a press asked for while offline.
- **20.13 A9, Not in sync and the header.** The header rule (c1 decision 5) changes: a document stuck for
  `STUCK_AFTER_MS` (60 s) leaves the "Syncing n of m documents" count, and the header never says "Synced"
  while one is stuck. Order of the one header state: Offline / Server full / Server cannot store (with "n
  changes waiting") before "Syncing n of m documents" before **"Not in sync"** (`NOT_IN_SYNC`, the row's word)
  before "Synced". The UX default ("the header keeps its rule") is replaced: it would say "Syncing" for good,
  the defect of the c1 review 3 item 3.
- **20.13 A10, thumbnails fetched near the view: outside Frage bk1e A; customer question Frage 1hhm
  (CLOUD-THUMB-FETCH), default B.** bk1e A let the cloud see per document its size and when it is edited or
  opened. Fetching near the view tells it which documents' thumbnails a browser fetched, when, and which
  together; because the tree sorts folders first and then by name (`specs/0095-workspace` ux-notes 3), the
  set fetched together shows which documents sit next to each other in the sealed tree (the same folder,
  neighbours by name). That is structure of the sealed list, which bk1e A did not grant.
  - A: near the view, as criterion 48 is written (the rows on screen plus 10). The cloud learns the above,
    never a name or a picture.
  - B: a browser fetches **every** thumbnail of a workspace right after it fetches the workspace's list:
    `BlobGet` in ascending tag order, 64 per frame, back to back; later only those whose `thumb` register no
    longer matches the cached hash, also in tag order. The cloud learns nothing beyond the list fetch it
    already sees and the replacement times it already knows. Cost: at most 16 KiB per document, once per
    workspace per browser (criterion 47's 20 documents: at most 320 KiB, its 1 MB holds; 200 documents: at
    most 3.2 MB, about 26 s at 1 Mbit, names first and rows usable at once, so 65 holds); criterion 48
    becomes "no thumbnail request depends on which rows are shown" (product owner).
  - C: B for workspaces of at most 64 documents, A above.
  - Recommendation B (no new disclosure; simpler, as the browser needs no near-view fetch for blobs). Default
    B: it discloses nothing new and is a client-only rule, so A or C later is one change in the frontend.
- **21.7 A1, names of Recent rows: the entry carries the name, sealed.** A Recent value is `{w, at, n, f}`:
  `n` the document's name and `f` the folder names from the workspace root to its folder (a list of strings,
  empty at the root), both as the opener's list holds them at the opening. A row shows the name and folders
  from the workspace's list when this device holds it, else `n` and `f`; the workspace's name comes from the
  devices list as for its row. An entry shows when its workspace is in that cloud section's list; it is hidden
  (not deleted) when a held list has no visible node of its document id. A press on an entry whose document the
  list does not show after its catch-up deletes the key and opens the workspace as its row does (18.3).
  Thumbnails on a Recent row: the row's slot as 20.5, filled once the workspace's list is held (the `thumb`
  hash is in the list), else the placeholder. Rejected: fetching the lists of up to 12 workspaces at the File
  tab's start. The cloud would see, at every start of every browser, the same device read up to 12 workspace
  rooms together, which links those workspaces to one maker and marks them as his recent ones (not granted by
  bk1e A); it costs 12 admissions against the 16 unadmitted connections per source (decision 6) and up to 12
  lists (a few KB to about 100 KB each) inside criterion 47's 2 s and 1 MB. The chosen way costs about 200
  bytes per entry in the sealed devices list (at most 50 entries, about 10 KB, plus history, Frage enr4) and
  shows nothing new to the cloud: a group-room record's size varies with the name's length, as every list
  record's already does. A name stays as of the last opening until the list is held (a rename elsewhere shows
  there only then). Criteria 49 and 54 hold on a fresh or restored browser: Recent is complete at unlock,
  because the group room is read whole.
- **21.7 A2, the 60 s rule against criterion 49's 30 s.** An opening writes its entry at once unless the
  document is already the newest entry (by `at`, after `recent_cleared`) in this device's replica; then at
  most once per 60 s. The write is exported through c1's coalescer (leading edge, 15 s), so another device
  has it within 30 s in every case. A removed entry reopened writes at once (it is not the newest).
- **21.7 A3, which openings count on the desktop.** Confirmed: an entry is written exactly when the app binds
  the document to its workspace session as a cloud document (criterion 51's definition), in the one opening
  path both builds share, never in the loose-file path. An Open... or a 39n4 Recent opening of a synced
  folder's file counts only when the app opens it in its workspace.
- **21.7 A4, the Pages demo and the cloud.** Confirmed from the code: the relay's WebSocket upgrade checks no
  `Origin` (`curvyo-sync-server/src/routes.rs`, `socket.rs`), and the Pages page sets no CSP, so its
  `connect-src` is unrestricted; `wss://` from an `https` page is allowed. The relay needs no `Origin` check:
  it admits by `Proof` and carries no ambient credential (no cookie on the socket). A ticket is never fetched
  across origins (`POST /api/ticket` needs the same origin), so on a cloud that requires a login a Pages
  browser syncs only as a device of a linked group (Frage n3zg A). Rule for later changes: an `Origin` check on
  the relay socket or a CSP on the demo breaks criterion 59 and needs a note here.
- **Decision 9, exactly, added:** under Frage 1hhm B (the default) a browser fetches all of a workspace's
  thumbnails with its list, which tells the cloud nothing new; under A, which documents' thumbnails a browser
  fetched, when and which together (tree neighbourhood); under C, the same for workspaces above 64
  documents. Recent's names and folders are sealed in the devices list; the cloud sees only that the group
  room changed and the record sizes.

## Note 2026-12-23 (`yccg-cloud` slice d, architect reconciliation)

Decision 2's "from ADR m3wr: `ChannelOpen`, `ChannelMsg`, `ChannelClose`" and the context line
"Relay protocol 4 is one bump shared with ... ADR m3wr (channels)" are superseded: the channel
frames (and `Serving`, `Owner`, the link kind `machine`) are **relay protocol 6** (ADR m3wr note
2026-12-23), because a protocol 5 relay ends the session on an unknown tag. Protocols 4 and 5 are
unchanged, and so is spec criterion 41: protocols 1 to 4 are refused only in tagged rooms. A
machine room admits protocol 6 only (after a valid proof, as decision 2's tagged-room rule). The
server is upgraded before the apps, as this ADR's consequences already say. Details:
`specs/yccg-cloud/adrs.md` §d.2.1 and §d.7 P2.
