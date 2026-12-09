# ADR 09q8: Palettes as a synced per-user library kind

**Status:** Proposed 2026-12-09 (architect); `needs-customer` (sync). It realises the customer's answer
Frage 2 B (palettes sync from the start) of `specs/0022-color-management`, slice R6 (criteria 64 to 67).
Accepted with that story's PR. Choices marked **(Proposal)** are the architect's, vetoable at the demo.

Relation to earlier ADRs:

- Extends [ADR 0062](0062-synced-per-user-libraries.md) (one more entry family in the library stream of
  the device group room) in the way [ADR 0105](0105-generator-presets-as-a-synced-per-user-library-kind.md)
  did for presets, with three differences named below (toggle default, conflict-copy name, delete rule).
- Carries the store text of [ADR 1v1w](1v1w-palette-store-as-gpl-text-with-curvyo-comment-lines.md)
  unchanged; replaces "Not yet a synced kind" and the "last write wins" of decision 9 of
  [ADR 54aq](54aq-colour-palette-and-history-records.md).
- Keeps [ADR 0004](0004-persistence-and-cross-machine-sync.md) §7 (folder sync still moves files; its
  conflict copies are still ignored) and [ADR 0044](0044-workspace-only-unit-of-sharing.md) (a library
  never reaches another maker; ADR pbzb's project copy is the project's, not the library's).

## Context

Palettes are per-user data like machines, materials and presets. The device group room already carries
those as `{sync, text}` entries with the newest-`modified` merge in `curvyo-library-core::record_merge`
(`merge_record`, used by presets and CNC tools through a kind-specific read of `modified`). The JSON
envelope of `curvyo-laser-core::record_envelope` cannot read a `.gpl` text; the palette identity line can.

### Options considered

- **A. A fifth map `palettes` in `library_list`, list format unchanged (chosen).** Same reasons as ADR
  0105 option A: a build without palettes never reads the map and keeps syncing everything else.
- **B. Bump the list format.** Every older build in the group would stop syncing all libraries. Rejected.
- **C. One stream entry holding all palettes.** Any two edits conflict as a whole. Rejected.
- **Toggle default. D. On, as machines and materials (chosen, Frage 2 B "from the start")** against
  **E. off with no entry, as presets.** E is the customer's preset rule, not his palette rule.
- **Delete against a concurrent edit. F. The edit wins: the palette comes back (chosen, criterion 67)**
  against **G. ADR 0062's rule as is (the delete wins).** G loses colours the maker added while apart.

## Decision

1. **Stream.** `LibraryKind::Palette`, map `palettes`, entries `<uuid> = {sync, text}` holding the store
   text of ADR 1v1w; cap `MAX_PALETTE_TEXT_BYTES` = 256 KiB, duplicated in `curvyo-document-core` as
   ADR 0105 decision 4 did. List format stays 2. A test proves the map survives snapshots and other kinds'
   edits of a replica that never touches it.
2. **Toggle.** New palettes and a device's first sync are on (ADR 0062 decision 4). This story shows no
   per-palette toggle **(Proposal)**: while the library sync is on, every user palette syncs; an off marker
   written by a later build is honoured. Provided palettes (ADR r5pn) and project copies (ADR pbzb) never
   get an entry (criterion 67). The active palette (`palette-choice.json`) and the app history stay
   machine-local (ADR 0062 decision 7).
3. **Gate and merge.** `merge_palette_record(id, incoming, local)` in `curvyo-ui-core` reads both texts with
   the store reader of ADR 1v1w (newer and damaged as `MergeReason`, the identity `id` must equal the key)
   and calls `curvyo_library_core::merge_record` on `modified`: the newest wins, equal `modified` by the
   bytewise-greater text, so every device picks the same winner (ADR 0062 decision 5). A newer or damaged
   text is kept in the stream and on disk untouched, as for presets.
4. **Conflict copy** (criterion 65). A local text equal to the entry's previous text (`ArrivalChange::Arrived
   { previous }` of `device_group_glue.rs`) was not edited here and is replaced silently, without a copy (the
   "superseded without a copy" rule of `0116`, ADR 0105 decision 6). Otherwise only a device whose **local**
   text loses the merge makes a copy: a new user
   palette with a fresh id, `created` = `modified` = now, the loser's entries and order, named
   `<name> (conflict)` with the name cut so the whole stays within 32 characters, then made unique ignoring
   case with " 2", " 3", ... **(Proposal: the wording; the presets' "(from your devices)" leaves 12
   characters of a 32-character name)**. The copy is an ordinary new palette and syncs (decision 2), so
   each device sees it once. A notice names it (the house conflict notice). No question is asked.
5. **Delete** (criterion 67). A delete removes the entry. A concurrent set of the same key that Loro orders
   after the delete already keeps the palette; this rule covers the case where the delete wins. A device
   that receives the removal removes its `<id>.gpl` (never the legacy `<id>.json`, ADR 1v1w decision 8)
   only when its local text equals the entry's last text before the removal; otherwise the palette was
   edited here since, it stays and is written back as an entry with the same id, so it returns on every
   device. The test is on the stored text, so it holds across an app restart (an in-memory list of
   pending edits would not). That is the one deviation from ADR 0062 decision 4.
6. **Limits on arrival.** More than 100 readable user palettes after a sync: the first 100 by `created` are
   shown, the rest are kept and synced untouched, and New, Copy, Import and Pick into palette are greyed
   "Delete a palette first" (ADR 1v1w decision 7).
7. **Glue.** `curvyo-editor-wasm`: `session/library_sync.rs` gains the palette arm (arrival, removal,
   conflict copy, notices) as for presets; `curvyo-app/src/palettes.rs` and `frontend/src/platform/host.ts`
   move texts and decide nothing. No new crate, dependency, relay or room change, no project
   `format_version` change.

## Consequences

- Goldens in `curvyo-sync-core/tests/fixtures/library/`: a palette entry and a deletion. Merge tests:
  newest wins, equal `modified`, superseded local text replaced without a copy, edited local loser copied
  and named, incoming loser not copied, newer and damaged kept, delete of an unedited palette, delete of a
  palette edited here (kept and written back, also after a restart).
- Budget: applying 100 arriving palettes of 512 entries takes at most 200 ms of thread CPU time, in the
  same `cpu_time` test as ADR 1v1w's load (criterion 53).
- An older build in the group shows no palettes and syncs everything else as before.
- Folder-sync conflict copies (`<id> (1).gpl`) stay ignored: the "Record conflicts" entry of
  `docs/technical-debt.md` covers `palettes/` as before.
- Privacy: palette texts travel sealed among the maker's own devices only (R-COLLAB-006, R-SYS-007); with
  sync off nothing leaves the machine (criterion 66).
