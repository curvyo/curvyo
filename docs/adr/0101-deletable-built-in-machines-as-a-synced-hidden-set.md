# ADR 0101: Deletable built-in machines: a synced set of hidden built-in ids

**Status:** Proposed 2026-12-05 (architect); `needs-customer` (persistence/sync, `CLAUDE.md` §3).
The behaviour was decided by Frage 517 A: every machine can be deleted, the list may be empty, and
Add machine is the way back. This ADR decides only how a deleted built-in is remembered and synced.
Asked by `specs/0171-machine-list-and-pills` slice 1 (criteria 1 to 5); details in that spec's
`adrs.md` (ML1 to ML6). It amends [ADR 0038](0038-machine-profile-records.md) §4 ("the built-in
... exists in code only") and [ADR 0062](0062-synced-per-user-libraries.md) decision 2 (one more map), both by
notes. The number is the first of the machine families' reserved range (index).

## Context

- **Built-ins live in code:** the laser's Generic laser, eight plotters, the W6 EU7 and the Generic
  GRBL router (`builtins.rs` of each family). They are never written to a file (ADR 0038 §4, ADR
  0097 G2), and their ids (`generic-grbl-router`, ...) are not UUIDs, so no record can collide.
- **Pages hold a copy** of their machine (`mfg_profile`, ADR 0039). The copy keeps the built-in's
  id. A page whose machine is not in the list works fully from its copy, as it already does when an
  own machine is deleted.
- **Records** are `machines/<uuid>.json`, mirrored in the synced library list (Loro, ADR 0062).
  That list's maps take only UUID keys (`LibraryListError::BadId`), and the list format stays 2
  while new maps are added that older builds never read (ADR 0105 §4, `0161` CN23).
- **Today the built-ins resolve unconditionally.** `builtin(id).or_else(find)` is used in each
  family's session code, `MachineProfiles` has a fixed `builtin` field, and the Machines view
  flags built-in rows.
- **Criterion 5:** "a delete syncs as a delete". A device that joins later must not bring a deleted
  built-in back, and an update must not empty anyone's list.

## Options considered

| Option | For | Against |
|---|---|---|
| **A. A synced set of hidden built-in ids (chosen)** | Built-ins stay in code. Nothing is migrated, and every page copy's id keeps its meaning. A hide only ever adds an id, so a later device cannot undo it. Older builds simply show the built-ins. | One small new file and one new map |
| B. Seed the built-ins once as ordinary records with fixed UUIDs, plus a synced "seeded" flag | After the seed, the list holds only records | Every page copy points at `generic-grbl-router`, which is no longer a list entry, so every existing page shows "Add to my machines" (or every project is remapped). Peers on older builds see each built-in twice. A fresh device that seeds before its first sync writes the same key later than the delete, and the last writer wins, so the built-in comes back. Fixes to built-in numbers in code no longer reach anyone. |
| C. A hidden set per device, not synced | No sync change | Breaks criterion 5: a machine deleted on the laptop is still on the desktop |

## Decision

1. **The set.** A per-user set of hidden built-in ids. A built-in whose id is in the set is not in
   the maker's list. The set only grows: there is no un-hide. Picking that machine in Add machine
   later adds an own copy with a new UUID (criterion 1), never the live built-in again.
   **Hiding is not an undo step** of the Machines tab's library journal (ADR 0098 decision 4).
   Undo would need an un-hide, which the set does not have. The inline confirm is the guard, as
   for Add (criterion 1).
2. **Local file.**
   - **Desktop:** `machines-hidden.json`, next to `machines/` in the library directory. It is not
     in `machines/`, so no reader of records ever sees it, older builds included.
   - **Browser:** key `curvyo.machines-hidden`.
   - **Text:** `{ "format_version": 1, "hidden": ["cricut-maker-3", "generic-grbl-router"] }`.
     The ids are sorted and unique, each matching `[a-z0-9-]{1,64}`. An id that is not a built-in
     of this build (for example a newer build's built-in) is kept and ignored.
   - **A damaged file** reads as an empty set with one notice, and is rewritten by the next hide
     with the union of what can still be known (the synced map).
   - **A newer `format_version`** reads as empty and is never written (ADR 0004 §9). A hide is then
     refused with the notice "Needs a newer Curvyo".
   - **Writes** are atomic through `curvyo-storage-io`, as records are.
3. **Sync.**
   - **The map.** The library list gains the map `hidden_machines`: key = built-in id, value = the
     register `true`. Its key rule is the file's, not `is_record_id`.
   - **Merge.** Receiving a key adds it to the local set, and a local hide sets the key. The first
     sync merges both ways by union.
   - **No per-item toggle.** The set travels whenever the library stream is on, because it holds
     only ids.
   - **List format stays 2**, as for `generator_presets` and `tools`: older builds never read the
     map and keep showing the built-ins (accepted).
4. **Two lookups per family.** Every family gets:
   - `predefined(id)`: the code built-ins. It serves Add machine's pick, the kind's Blank machine,
     and the Add page default when no machine of that kind is listed (criterion 5).
   - `listed(id)`: the built-ins that are not hidden, plus the records. It serves the Machines
     list, the page's machine picker, the "in my machines" test, Reset, Update, Use machine size
     and the connection.

   Every `builtin(id).or_else(find)` call site moves to `listed`. The laser's
   `MachineProfiles.builtin` becomes `Option`. `machine-choice.json`'s `last_picked` pointing at a
   hidden built-in falls back to the family default as criterion 5 does.
5. **Pages and documents do not change.** A page keeps its copy and the copy keeps its id. A page
   whose copy id is not `listed` shows the machine by its copy's name and offers **Add to my
   machines** (criterion 4). That is today's Save as profile path:
   - a built-in id gets a fresh UUID, because it is not a profile id;
   - a deleted own record's UUID is saved under that id (ADR 0038 §5 rule, unchanged).

   No project `format_version` change and no migration. Machine record formats are unchanged.
6. **Code.**
   - **`curvyo-library-core::hidden_builtins`** (pure, wasm32): read and write the text, union, and
     the id rule.
   - **`curvyo-document-core::library_list`:** `hide_builtin(id)` and `hidden_builtins()`.
   - **`curvyo-app`:** read and write of the file.
   - **`curvyo-editor-wasm`:** the two lookups and the Machines view.
   - **No new crate or dependency.** A test asserts that the built-in ids are unique across the
     four families, because the set is family-neutral.

## Consequences

- The Machines list can be empty, and every output page still draws, outputs and opens from its
  copy.
- A maker on two devices with mixed builds sees a deleted built-in again on the older build until
  it updates.
- Deleting a built-in cannot be undone by un-hiding. Add machine gives an own copy with the same
  numbers. The spec's Out of scope already excludes a "Restore defaults".
- Built-ins that were not deleted keep following the app's code, so a corrected number in a
  later release reaches them.
