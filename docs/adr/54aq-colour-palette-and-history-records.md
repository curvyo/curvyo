# ADR 54aq: Colour palette and colour history records

**Status:** Proposed 2026-12-08 (architect); `needs-customer` (persistence). It realises the defaults of
Frage ntae (A: local only, one small record per palette), Frage a3qx (A: our own record, `.gpl` only for
import and export) and Frage pzh9 (A: one history per app, not synced) of `specs/0022-color-management`,
and is accepted with that story's PR. Spec criteria 3, 8, 11, 12, 13, 15 to 21; the addendum of 2026-12-08 covers
slice 2 (L1, `.gpl` import and export), criteria 24 to 40, and the default of Frage 77n4 (A: names dropped).

**Note 2026-12-09 (architect, rescope of `0022`, customer answers Frage 1 to 15):** this ADR stays the record
of the built slices 1 and 2. For palettes, decisions 1 to 5, 7 (the "Basic" fallback; the choice file keeps
format 1), 12 and 14 (the codec and its limits) and 19 (names dropped) are replaced by
[ADR 1v1w](1v1w-palette-store-as-gpl-text-with-curvyo-comment-lines.md) (`.gpl` store with `# curvyo:` lines,
no built-in palette, migration of the format 1 records); "not yet a synced kind" and the last-write-wins of
decision 9 by [ADR 09q8](09q8-palettes-as-a-synced-library-kind.md). Decision 8 (the app history) stands; the
project history beside it is [ADR pbzb](pbzb-project-colour-history-and-palette-copies-in-the-project-file.md).
Decisions 6, 9 (several sessions), 10, 11, 13 and 15 to 18 stand. "If the customer answers otherwise": Frage
a3qx B was answered (as Frage 5 B), ntae B and C (as Frage 2 B and C) and pzh9 B (as Frage 3 C).

Relation to earlier ADRs:

- Follows [ADR 0004](0004-persistence-and-cross-machine-sync.md) §6 (one small file per record with a
  UUID, a `format_version` and a `modified`) and §9 (a newer file is never partly read; that it is never written is ADR 0038 §3).
- Takes the reading rules, the built-in in code and the machine-local choice file of
  [ADR 0038](0038-machine-profile-records.md) §1, §3, §4 and §6, and the model placement of
  [ADR 0105](0105-generator-presets-as-a-synced-per-user-library-kind.md) decision 9 (a per-user record in
  `curvyo-ui-core` on the shared envelope of `curvyo-library-core`).
- Not yet a synced kind of [ADR 0062](0062-synced-per-user-libraries.md): that is later slice L2, which adds
  a list map and the merge without changing the record format.

## Context

The first slice of colour management needs two kinds of per-user data that outlive the app: the maker's
palettes (at most two user palettes beside the built-in "Basic", each at most 20 RGBA entries, plus which
palette is active) and the colour history (24 RGBA entries, newest first). Neither belongs to a project
(no `format_version` change, criterion 11), neither is undoable (criterion 19), and both must load when one
stored item is damaged or written by a newer build (criterion 21). The browser build has `localStorage`
only (criterion 20). The repository already has two patterns for per-user data: settings as one TOML file
(`recent-documents.toml`, `preferences.toml`, `document-formats.toml`) and records as one JSON file each
(machines, materials, generator presets).

### Options considered

- **A. Palettes as records, one JSON file each; history and active palette as two small machine-local
  files (chosen).** A damaged palette costs that palette only, which is criterion 21 as written. Two
  computers that share the data directory by folder sync (ADR 0004 §7) and edit different palettes do not
  conflict. L2 turns the directory into a synced library kind with the 0062 machinery and no migration.
  The history is machine-local by nature: two computers' "last used" lists do not merge into anything
  meaningful.
- **B. One `palettes.toml` holding every palette, the active one and the history**, like
  `recent-documents.toml`. One read, one write, no directory. Lost: one bad byte loses every palette
  (criterion 21 asks for the others to load), any edit on two computers is a whole-file conflict, the
  history would travel with a synced data directory (criterion 11 says it does not), and L2 would need a
  format migration to records.
- **C. GIMP `.gpl` files as the stored palette** (Frage a3qx B). Lost: `.gpl` has no alpha, no id, no
  `format_version` and no place for a thread maker or code (L3); import and export of `.gpl` stay a
  separate slice (L1).
- **Crate: D. `curvyo-library-core`**, the record crate of ADR 0004 §8. Lost for now: its record half is
  the machine-family envelope and merge (ADR 0097 §4); palettes are no machine family and have no merge
  in this slice. **E. A new `curvyo-colour-core`.** Lost: one user, no ADR-worthy boundary (`CLAUDE.md`
  §5). **F. `curvyo-ui-core` (chosen)**, beside `colour_pick`, `colour_hsv`, `style_entry` and the
  generator presets, reusing the library-core envelope.

## Decision

1. **Palette records.** Desktop: `palettes/<id>.json` in the data directory (`app_data_dir()` until the
   configurable data directory exists). Browser: one `localStorage` entry per palette, key
   `curvyo.palettes/<id>`, holding the same text. A file or key whose name is not `<uuid>.json` /
   `curvyo.palettes/<uuid>` is ignored and never touched (a sync tool's conflict copy stays where it is).
   The ids, file-name rule and version gate are library-core's `record_id`, `new_record_id` and `open`; the
   id is minted by `Session::new_record_id` (a seeded stream of 16 bytes per id, as for machine profiles, since
   core has no random source); `kind` is not a field (palettes are no machine family, so `open`,
   not `open_family`).
2. **Record format 1** (canonical writer `pretty`: this key order, two-space indent, trailing newline, so
   read, write, read is the identity; unknown keys are damage):
   ```json
   {
     "format_version": 1,
     "id": "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f",
     "created": 1765190400000,
     "modified": 1765190400000,
     "name": "Workshop",
     "entries": [
       { "rgba": "#2F6FEEFF" },
       { "rgba": "#D32F2F80" }
     ]
   }
   ```
   `id` equals the file name; `created` and `modified` are Unix milliseconds passed in by the caller (core
   has no clock); `created` orders the chooser (decision 5), `modified` is kept for the L2 merge. `name`
   is trimmed, 1 to 32 characters. `rgba` is `#` plus 8 hex digits, read in either case, written upper
   case, four bytes stored exactly (no `Opacity` float), so "all four bytes equal" (criteria 8, 17) is a
   byte comparison. Entries are objects so that L3 adds `maker`, `code` and `name` as format 2 without
   reshaping; duplicate entries in a read record are kept as they are. 0 to 20 entries.
3. **Reading a palette.** Per record: text over 4 KiB **(Proposal)**, a JSON or type error, an unknown
   key, a bad hex, a name out of range, more than 20 entries or an id that differs from the file name is
   damage. A `format_version` above 1 is newer. Both are skipped for this run, counted in the one notice
   of criterion 21 ("1 palette could not be read."), and never rewritten, renamed or deleted. At most 100
   records are read **(Proposal)**, in file-name order; every other record loads. A build that raises the
   20-entry limit (L6) writes format 2.
4. **The built-in "Basic"** exists in code only, id `basic` (not a UUID, so no file can collide), with the
   20 entries and their names of criterion 12; it is never written. "Copy" makes a new record with a fresh
   id and the same entries.
5. **List, order and cap.** The chooser shows "Basic" first, then the readable user palettes by `created`,
   then by id. Names are checked for uniqueness (ignoring case) on New, Copy and Rename only, so a record
   that arrives by folder sync may repeat a name. The cap of criterion 13 counts readable user palettes
   only; damaged and newer ones do not count. If more than two readable user palettes exist (a folder
   sync, a later build), the first two by that order are shown, the rest are kept untouched and not
   shown, and New and Copy are inert **(Proposal; the PO words the line that says so)**.
6. **Edits.** Each palette edit (criteria 15 to 18) changes the in-memory list and returns the host write
   (`LibraryWrite::Write { id, text }` with a new `modified`, or `Remove { id }`); it is outside document
   history and never marks the project dirty. A delete removes only the record.
7. **Active palette** is this computer's preference, not a record: `palette-choice.json`
   (`{ "format_version": 1, "active": "<id>" }`) in the config directory (`app_config_dir()`, machine-local
   as ADR 0038 §6), browser key `curvyo.palette-choice`. An id that is not a shown palette falls back to
   "Basic". Damaged: "Basic", replaced by the next pick. Newer: "Basic" for this run, the file is not
   written this run.
8. **Colour history** is one machine-local file, never synced: `colour-history.json`
   (`{ "format_version": 1, "entries": ["#2F6FEEFF", ...] }`, newest first, 0 to 24 distinct entries) in
   the config directory, browser key `curvyo.colour-history`. A bad hex, more than 24 entries, a
   duplicate, a type error or a text over 4 KiB of the current format is damage: the history starts empty
   and the next recorded entry replaces the file (criterion 21). **Newer wins over size:** `open` reads the
   `format_version` before the size check (also from the first bytes of a text the reader cut at its limit),
   so a newer file that is over 4 KiB is newer, never damage (ADR 0004 §9, ADR 0038 §3); the same holds for
   palette records. Newer: the history starts empty, entries of this run are kept in memory only, and
   the file is never written by this build.
9. **Several sessions.** Each window and open project may hold a session (ADR 0096). To keep one list per
   app, recording a history entry is read, put first, write on the stored text, not a dump of the
   session's copy; palettes and the active choice are re-read whenever a colour block tab is shown. Two
   windows that edit the same palette at the same moment: the last write wins **(Proposal)**; the merge
   comes with L2. No `storage` event listener in the browser.
10. **Write failures.** Desktop writes are `write_atomic` (temp then rename). A browser quota failure
    refuses the palette edit with the reason and leaves the record as it was (as ADR 0105 decision 9); a
    failed history write (a failed read of the stored text counts, it is not "no file") keeps the entry in
    memory as unsaved; unsaved entries are put first again on every load and go into the next successful write. A damaged browser entry is never moved
    to a `.broken` key: it stays byte-for-byte.
11. **Crates and modules.** No new crate, no new dependency, no document-model or `format_version`
    change, no new public type in `curvyo-document-core` or `curvyo-library-core`.
    - `curvyo-ui-core` (pure, wasm32): a swatch value of `Color` plus an alpha byte; `palette_record`
      (one record's text: read, write, the choice file); `palettes` (the built-in, the shown list, order,
      cap, names and edits returning `LibraryWrite`); `colour_history` (the 24-entry list and its file
      text). Module names are **(Proposal)**; one responsibility each (`CLAUDE.md` §5).
    - `curvyo-editor-wasm`: the session holds the list and the history, records a history entry on the
      colour commits of the colour block (criterion 7), and turns writes into host calls.
    - `curvyo-app/src/palettes.rs`: Tauri commands that move text and decide nothing (list, write and
      remove a palette with the id gated by `record_id`; read and write `colour-history.json` and
      `palette-choice.json`) on `curvyo-storage-io`'s `read_dir_texts`, `write_atomic`, `read_optional`
      and `remove_file`. Browser: the same commands in `frontend/src/platform/host.ts` over
      `localStorage`.

## Consequences

- One more record shape and two small files we write, with golden fixtures in
  `curvyo-ui-core/tests/fixtures/palettes/` (`CLAUDE.md` §5): a full record, an empty one, each damage
  case of decision 3, a format 2 record, a non-UUID file name, a full and a damaged history, a damaged and
  a newer choice file.
- No network request (criterion 22, `R-SYS-002`): the files leave the machine only when the maker syncs
  the data directory with a tool of their own (ADR 0004 §7); the history and the choice never do.
- L1 (`.gpl`) reads and writes these records through the same `palettes` list; L2 adds the list map of
  ADR 0062 and the newest-`modified` merge; L3 adds format 2 entries. None of them changes format 1.
- Palettes and the history sit outside the record half of `curvyo-library-core` like the generator
  presets; the "Record conflicts are not merged automatically" entry of `docs/technical-debt.md` (conflict copies are ignored, not
  reported) applies to `palettes/` as well.

### If the customer answers otherwise

- **Frage ntae B or C** (synced now, or a project copy): decisions 1 to 8 stand; L2's list map moves into
  this slice, and a project copy needs its own ADR with a `format_version` change.
- **Frage a3qx B** (`.gpl` stored): this ADR is withdrawn for palettes; the history decisions stand.
- **Frage pzh9 B** (history per project): decision 8 is replaced by a project register and a
  `format_version` change in its own ADR.
- **Frage 77n4 B** (keep `.gpl` colour names): the palette record gets an optional entry `name` (up to 40
  characters) as format 2, which is the first step of L3; the codec keeps names on import and export. Its own
  addendum; format 1 readers then treat these records as newer (decision 3).

## Addendum 2026-12-08: `.gpl` import and export (slice 2, L1)

Spec criteria 24 to 40, Frage twar A, 77n4 A, jveq A. `.gpl` is a file format at the edge only (Frage a3qx A);
an imported palette is an ordinary format 1 record of decision 2.

### Options considered

- **Codec placement. G (chosen):** a new module in `curvyo-ui-core` beside `palette_record` and `palettes`,
  hand-written, no dependency (criterion 40). **H:** `curvyo-svg-core` or another format crate. Lost: the codec
  makes `Swatch` values and needs the 20-entry cap and name rules that live in `curvyo-ui-core`; a format crate
  would have to depend upward or duplicate them. **I:** an existing `.gpl` crate. Lost: none is needed for
  about 100 lines, and the variants the spec lists (BOM, CRLF, a fourth number as part of the name) are
  ours to define.
- **What crosses the host boundary for import. J (chosen):** the file's bytes, at most 256 KiB + 1, as
  `OpenPayload` (`number[]`) and `workspace_copy_bytes` (`&[u8]`) already do. **K:** text decoded by each host.
  Lost: the limit of criterion 25 is on file bytes, and lossy decoding turns one bad byte into three
  (U+FFFD), so a text length check would refuse a file under the limit; the browser's `Blob.text()` drops a
  BOM and Rust's `from_utf8_lossy` keeps it, so two decode paths would differ and only one is testable in
  Rust. Strict UTF-8 (`formats.rs` `text_of`) is wrong here: one Latin-1 colour name would refuse the file.

### Decision

12. **Codec module** `curvyo-ui-core/src/palette_gpl.rs` **(Proposal: the name)**, pure, wasm32, no I/O, no
    clock, one responsibility: the `.gpl` text of one palette. Its edge, `read_gpl(bytes, file_name)`,
    refuses more than `MAX_GPL_BYTES` = 256 KiB, decodes UTF-8 lossily (`String::from_utf8_lossy`, std),
    strips one leading U+FEFF and calls the text reader, so criterion 40's "text in, text out" holds for the
    reader and the writer, and both builds share one decode path. The reader returns the name (the `Name:`
    value, else the file name without its extension; trimming, the 32-character cut and the empty fallback
    are done by the import edit, decision 15), up to 20 opaque `Swatch` entries in file order, and a report:
    counts of unreadable lines, duplicates, entries beyond 20, and whether names were dropped (criteria 27
    to 31). `Name:` and `Columns:` are header lines only before the first colour line; after it they are
    unreadable lines **(Proposal)**. Each colour line is classified once, in this order: unreadable, then
    duplicate of an earlier usable entry (also past the 20th), then beyond 20 **(Proposal)**. The text reader
    `read_gpl_text(text, file_name)` is public too, so the spec's "text in" has a function of that name. The writer `write_gpl(name, entries)` takes each entry's `Swatch` and
    optional name and returns the text of criterion 34 (LF, no BOM, `Columns: 10`, `{:>3} {:>3} {:>3}\t<name>`,
    an unnamed entry named by its 6-digit hex) and the count of entries with alpha below FF (criterion 35).
    A control character in the palette name becomes a space in the `Name:` line, so the file stays one
    header line **(Proposal)**. `gpl_file_name(name)` makes the proposed file name of criterion 34.
13. **Errors** are one `thiserror` enum `GplError` whose texts are the spec's lines: `TooLarge` "File is too
    large.", `NotAPalette` "Not a GIMP palette." (empty text, wrong first line), `NoColours` "No colors found in
    the file." Skipped lines are not errors: they are the report struct, worded by the frontend (criterion 31,
    UX notes). A failed export write is the host's: its cause string goes into the U10 notice "Not saved:
    <cause>." (criterion 37). The cap is the existing `PaletteRefusal::Cap`.
14. **Size limits.** Import: 256 KiB of file bytes (criterion 25). The desktop reads at most 256 KiB + 1
    bytes with a new `curvyo_storage_io::read_at_most(path, max_bytes)` beside `read_to_vec` (the private
    `read_limited` of `folder_texts` then uses it), so a huge file picked by mistake is never loaded; the
    browser reads `file.slice(0, limit + 1)` only (never the whole file) and hands that over. Both hosts take the
    limit from core (`curvyo-app` imports `MAX_GPL_BYTES` as it does `MAX_PALETTE_TEXT_BYTES`; the browser
    from a wasm getter). No line limit: 256 KiB bounds the work and the parse is one linear pass. Export
    needs no limit: 20 entries and names of at most 32 characters.
15. **The import edit** is a thin `PaletteLibrary::import_palette(id, read, now)` that reuses `at_cap`,
    `name_taken` and `add_record`: the name trimmed, cut to 32 characters, empty falls back to the
    "Palette N" rule of New **(Proposal)**, made unique ignoring case with " 2", " 3", ... cut to fit (criterion 27); the new
    record is selected, written as format 1 and outside history (criterion 26). `palettes.rs` already has
    about 540 lines before its tests (`CLAUDE.md` §5, ~500): the method and the name rule it shares with
    Copy go to `palette_import.rs` as a second `impl PaletteLibrary` block, or the PR justifies the size.
16. **Desktop dialogs**, new commands in `curvyo-app/src/palette_files.rs` (one responsibility: the `.gpl`
    file dialogs; `palettes.rs` keeps the stored records), modelled on `formats.rs` `import_formats_file`
    and `export_formats_file` and `svg_export.rs`'s parent window:
    - `pick_palette_file`: `tauri_plugin_dialog` open dialog, filter "GIMP palette" `gpl` plus "All files"
      `*` (criterion 24), parent the calling window; returns `{ name, bytes }` (bounded read, decision 14) or
      `None` when cancelled. It decodes nothing.
    - `export_palette_file(suggested_name, text)`: save dialog with the same filters and the core's
      proposed name, then `write_atomic` (criterion 37: whole or nothing); `false` when cancelled, the
      system's reason as the error.
    The page asks the session for the text before the dialog (it is ready at once), so one command does
    dialog and write, as Export formats does; the two-step path of `svg_export.rs` is not needed.
17. **Browser** (`frontend/src/platform/host.ts`): `pick_palette_file` is a hidden file input like
    `pickTextFile`, in its own function `pickPaletteFile(limit)` with `accept=".gpl"` (a hint; whether every browser still lets other
    files be chosen, criterion 24, is a demo check, and if one hides them the browser drops `accept`) and
    `pickProject`'s focus fallback for engines that send no `cancel`; it reads the bounded bytes in the page
    and uploads nothing (criterion 33). `export_palette_file` is the existing `downloadText` with the proposed
    name and returns `true` (criterion 37: nothing more on success).
18. **Session glue** (`curvyo-editor-wasm`, ADR 0001 §5): `import_gpl(bytes, file_name, now_ms)` mints the id
    with `Session::new_record_id` and returns JSON with the new id and the report, or the refusal text;
    `export_gpl(id)` returns JSON with the proposed file name, the text and the without-opacity count. Writes
    go out through `take_palette_writes` as every other palette edit.
19. **No record format change** (Frage 77n4 A): names are read and dropped, export names user entries by hex
    and "Basic" entries by their names in code. Format 1, decisions 2 and 3 and the fixtures of slice 1 stand.
    No new crate, no new dependency, no document `format_version` change.

### Consequences

- Golden fixtures in `curvyo-ui-core/tests/fixtures/gpl/` (criterion 39), already byte-exact under
  `.gitattributes` `**/tests/fixtures/** -text`: GIMP layout, Inkscape layout with `Name:` and `#` lines, an
  Ink/Stitch-style chart over 20 entries with duplicates, CRLF with a BOM, no `Name:`, a wrong first line, a
  value 256, a fourth number, an empty file, one over 256 KiB and a text with an invalid UTF-8 byte in a name (both
  generated as literals in `tests/palette_gpl_0022.rs`, not committed), and the byte-exact exports of a 20-entry palette and of one with alpha below FF.
  The fixtures are written by the program from a palette of our own, or hand-written in its exact layout;
  never a copy of a palette a program ships (GPL licensed). The property test of criterion 40 runs export then import over 0 to 20 entries.
- A second text format we write, but at the edge: GIMP's format is fixed, so there is no `format_version`
  to keep.
- `curvyo-storage-io` gains one public function (`read_at_most`); no other public API changes outside
  `curvyo-ui-core` and the session.
