# ADR pbzb: Project colour history and palette copies in the project file

**Status:** Proposed 2026-12-09 (architect); `needs-customer` (document model). It realises the
customer's answers Frage 3 C (history per app and per project) and 2 C (a project carries the palettes it
uses), with the defaults of Frage 2hgb A (the project's list opens first) and 00d9 A (a palette is used
once one of its entries was applied) of `specs/0022-color-management`, slices R5 and R7 (criteria 59 to
63, 68 to 72). Accepted with that story's PR. Choices marked **(Proposal)** are the architect's.

Relation to earlier ADRs:

- Adds to the document root of [ADR 0002](0002-document-model-units-and-svg-round-trip.md) and
  [ADR 0004](0004-persistence-and-cross-machine-sync.md) §9; one `format_version` bump shared with
  [ADR 92ty](92ty-thread-link-on-a-paint.md).
- Exempts two root keys from the restore engine of [ADR 0014](0014-history-undo-and-branches.md) (undo,
  redo, go to version, object restore).
- Holds the store text of [ADR 1v1w](1v1w-palette-store-as-gpl-text-with-curvyo-comment-lines.md) as an
  opaque string; [ADR 54aq](54aq-colour-palette-and-history-records.md) decision 8 (the app history file)
  stands unchanged beside it.
- The precedent for a library copy in the project is [ADR 0039](0039-machine-profile-copy-in-the-project-file.md)
  (id plus copied values, readable on a computer without the record).

## Context

Two new pieces of project data. The project history (24 RGBA entries, newest first) is recorded with
every colour commit that records an app entry (criterion 59), and must **not** be undone with that commit
(criteria 10, 60). The project copy of a used palette must let a computer without that palette show and
apply it (criterion 70) and is refreshed from the library on save (criterion 69). Today the restore engine
restores the whole root map (`history/restore.rs`, `restore_map` over `ROOT_MAP`), and `Touched.root`
makes any root write a step.

### Options considered

- **History storage. A. One atomic root register, a list of strings, last writer wins (chosen,
  Proposal).** Recording is read, put first, write the whole list. Two members recording at the same
  moment lose one of the two newest entries; the history is a convenience, and the list stays valid.
  **B. A Loro list with a dedupe on read.** Keeps both entries but needs a trim rule under concurrency and
  a reader that repairs; more code for a list of 24 colours.
- **Not undoable. C. Exempt the two root keys from restore and from `Touched`, and write them in their
  own commit without a step header (chosen).** **D. Record them inside the colour step.** Undo would take
  the entry back, which criterion 10 forbids. **E. Keep them outside the document (a side file in the
  container).** A second persistence path in the container and no collaboration merge.
- **Copy shape. F. One register per palette id holding the store text (chosen).** One reader for store,
  stream and project; a merge never mixes two versions of one palette. **G. Entries as Loro containers.**
  A field-level merge nobody asked for, and a second palette model.

## Decision

1. **`colour_history`**, a key of the `root` map: an atomic register holding a list of 0 to 24 strings `#RRGGBBAA`,
   newest first. Reader: entries that are not 8-digit hex and repeats (the first is kept) are dropped,
   the list is cut at 24; nothing is rewritten on read. Absent reads empty (an older project opens with an
   empty project history and no message, criterion 62).
2. **`project_palettes`**, a map under the `root` map (not its own top-level container, so the restore
   exemption of decision 4 covers it): `<palette id> = <text>` registers. The id is a UUID (a user palette)
   or `<extension id>/<palette id>` (a provided palette, ADR r5pn); the text is the store text of ADR
   1v1w with its identity line (a provided palette writes `created=0 modified=0`), read with the store
   reader at the copy limits (1024 entries, `MAX_PALETTE_COPY_BYTES` = 512 KiB). At most 200 copies
   **(Proposal)**. A damaged or newer copy is skipped, left untouched and counted in the unreadable mark.
3. **When a copy is written** (Frage 00d9 A, criterion 68): when an entry of palette P is applied to an
   object, or a thread link into P is written (ADR 92ty), and the project has no copy of P or an older
   one, the session writes P's current text. On save, before the container is written, every copy whose
   id the library holds with a newer `modified` is refreshed from the library (criterion 69), so a member
   with an older library version never overwrites a newer copy. A copy is never
   removed by the app **(Proposal; "remove from project" is out of scope)**. The library is never written
   by opening a project; **Add to my palettes** (criterion 70) writes a UUID copy into the library with
   its id and a new `modified`, and a provided copy as a new palette with a fresh id (it is a Copy, ADR
   r5pn).
4. **Outside history.** Both keys are written in their own commit, after the colour step that caused
   them, with no step header, so the timeline does not list them. `history/restore.rs` skips the keys
   `colour_history` and `project_palettes` in `restore_map`, and `history/touched.rs` does not count a
   write to them as a root change. Undo, redo, go to version and object restore never touch them
   (criteria 10, 60). The writes mark the project dirty only as the colour step already does; the refresh
   on save is part of the save.
5. **Shown, not doubled.** The chooser shows a copy only when no library palette and no enabled provided
   palette has its id (criterion 71); its entries apply like any palette's. The library version wins
   while it exists; removing it from the library changes no project.
6. **Collaboration.** In a shared workspace both keys belong to the project: every member sees and
   records into the same project history and copies **(Proposal; "what we used in this project")**.
   Merge: last writer wins per register (`colour_history` whole, each copy whole), ADR 0009.
7. **Format.** One `format_version` bump shared with ADR 92ty, **the next free number at merge** (109
   on `main` on 2026-12-09), noted in `document.rs` as 107 and 108 are. A build that stops below it refuses these
   files (ADR 0004 §9); a file below it opens with an empty project history and no copies, and nothing is
   written on open. `document.json` exports both keys as they are.
8. **Crates.** `curvyo-document-core`: one module `project_colours.rs` (the two keys: read, write, the
   restore exemption list; texts opaque, sizes checked, no `.gpl` parsing). `curvyo-ui-core`: reading the
   copies with the ADR 1v1w reader and the chooser list. `curvyo-editor-wasm`: recording, the copy on
   apply, the refresh before save. No new crate, no new dependency.

## Consequences

- Goldens in `curvyo-editor-wasm/tests/fixtures/` (as for formats 107, 108): a project of the new version
  with a history and two copies (a user and a provided palette), and one with a damaged history entry and
  a damaged copy; a project of version 108 opening empty.
- Tests: apply, undo, redo, go to version leave both keys as they are; apply, save, close, open keeps the
  history in order (criterion 63); a commit writing only `colour_history` adds no timeline step.
- Privacy (criterion 72): a sent project carries the palettes it used, whole, and its history; nothing
  else of the library. The PR's review guide says so.
- A provided palette's copy puts a maker's chart into a project file a maker may share: the licence check
  of Frage f6mp (ADR r5pn decision 5) covers that use.

## Amendment 2026-12-09 (architect review of the R1 to R9 build): written at save, merged at write

Replaces the timing of decisions 3 and 4; everything else stands. Reason: the colour commits of
`0017`, `0020` and `0040` are asserted to be exactly one Loro change with a fixed number of
operations; a reserved commit after every colour step would break all of them for no user gain.

1. **Recording is session state, the write is deferred.** A colour commit puts its entry into the
   session's *pending* history entries (no Loro change); applying an entry of palette P notes P as
   used (no Loro change). Both keys are written in one reserved commit (label `project_colours`, no
   step, no row) before `pack_for_save` and before a shared workspace file is packed.
2. **Merged with the register at write time, never overwritten from memory.** The history written is
   the pending entries (newest first) put in front of the register as stored at that moment, repeats
   dropped, cut at 24; the pending entries are then cleared. A copy noted as used is written only when
   the register holds no copy of P or one with an older `modified` than the text being written (the
   check of decision 3, re-run against the register at write time); the noted set is cleared after the
   commit. The view shows pending entries in front of the register, so a member sees the others'
   saved entries. Option A's residue (two members recording at once lose at most the older of their
   newest entries) is unchanged.
3. **Consequences of the deferral.** Other members see a member's entries and copies only after that
   member saves. Entries and copies of a session closed without saving are lost from the project (the
   app history of ADR 54aq keeps the entries); the crash-recovery copy, which packs the document
   directly, does not hold them either. A project whose only change is the history stays clean, as
   decision 4 said.
4. **Residue (Proposal):** the first `project_palettes` map is created lazily; two members creating it
   concurrently keep one map (LWW on the root key), and the losing member's copies return on its next
   save while its session still notes them.
