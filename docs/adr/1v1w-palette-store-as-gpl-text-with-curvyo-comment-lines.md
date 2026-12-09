# ADR 1v1w: The palette store is `.gpl` text with `# curvyo:` comment lines

**Status:** Proposed 2026-12-09 (architect); `needs-customer` (persistence). It realises the customer's
answers Frage 4 B (no built-in palette) and 5 B (`.gpl` is the stored format) and the defaults of Frage
n5xp A (what `.gpl` cannot hold goes into `# curvyo:` comment lines) and 2c4b A (100 palettes of at most
512 entries) of `specs/0022-color-management`, slices R1, R2 and R3 (criteria 41 to 55). Accepted with
that story's PR. Choices marked **(Proposal)** are the architect's, vetoable at the demo.

Relation to earlier ADRs:

- Amends [ADR 54aq](54aq-colour-palette-and-history-records.md): decisions 1 to 5 (record file, format 1
  JSON, reading, the built-in "Basic", list order and cap), 7 (the fallback of the active choice), 12 and 14
  (the codec and its limits) and 19 (names dropped) are replaced for palettes by this ADR. Decisions 6, 8
  (app history), 9 (several sessions), 10 (write failures), 11 (crate placement), 13 and 15 to 18 stand.
- Follows [ADR 0004](0004-persistence-and-cross-machine-sync.md) §6 and §9 (one small file per record with
  an id, a version and a `modified`; a newer file is never partly read) and the reading rules of
  [ADR 0038](0038-machine-profile-records.md) §1 and §3 (skip, count, never touch).
- [ADR 09q8](09q8-palettes-as-a-synced-library-kind.md) syncs these texts; [ADR pbzb](pbzb-project-colour-history-and-palette-copies-in-the-project-file.md)
  stores them in projects; [ADR r5pn](r5pn-palettes-provided-by-extensions.md) adds read-only palettes; the
  entry's maker and code feed the thread link of [ADR 92ty](92ty-thread-link-on-a-paint.md).

## Context

The customer wants `.gpl` as the stored palette format (Frage 5 B) and no built-in palette (Frage 4 B).
`.gpl` holds red, green, blue and a name per line. A Curvyo palette also needs an id and a `modified`
(sync, project copy), a format version (ADR 0004 §9), each entry's alpha (slices 1 and 2) and an entry's
thread maker and code (R8, R9). GIMP, Inkscape and Ink/Stitch skip every line that starts with `#`.

Sizes, worst case with the limits below: a colour line is at most about 175 bytes (12 for the numbers and
the tab, a 40-character name of up to 160 bytes); an entry line at most about 300 (RGBA, a maker of 40
characters, a code of 24, percent-encoded). 512 entries are at most about 243 KiB, 1024 about 486 KiB. A
real thread chart is about 65 bytes per entry: 400 entries are about 26 KiB.

### Options considered

- **A. `.gpl` text, with one `# curvyo: palette` identity line and one `# curvyo: entry` line before each
  colour that needs more than RGB and a name (chosen, Frage n5xp A).** Other programs read the colours
  and names; Curvyo reads everything back exactly.
- **B. Plain `.gpl` only (Frage n5xp B).** No alpha, maker and code parsed out of the name, no id. Lost:
  sync and the project copy need an id; opacity would be dropped from every palette.
- **C. Keep the JSON record of ADR 54aq, `.gpl` at the edge (Frage n5xp C).** Cleanest, but not the
  customer's answer.
- **Entry data: D. one entry line next to its colour line (chosen)** against **E. one block of all entry
  data at the end, keyed by index.** E breaks silently when another program reorders or deletes a line; D
  is checked against its own colour line.
- **Alpha: F. the entry line holds the full RGBA (chosen)** against **G. only the alpha.** The colour line
  holds the colour flattened onto white (R3), and flattening is lossy, so the RGB cannot be recovered from
  the flattened colour and the alpha.

## Decision

1. **Store text** (format 2; format 1 is ADR 54aq's JSON, so one sequence covers both). The canonical
   writer writes exactly this; LF, UTF-8 without BOM, trailing newline:
   ```text
   GIMP Palette
   Name: Workshop
   Columns: 10
   # curvyo: palette format_version=2 id=6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f created=1765190400000 modified=1765190400000
   #
     0   0   0	Black
   # curvyo: entry rgba=2F6FEE50
   190 210 250	2F6FEE
   # curvyo: entry maker=Madeira%20Polyneon code=1147
   177   5  37	Cardinal Red
   ```
   - The colour line is GIMP's layout of slice 2 (`{:>3} {:>3} {:>3}\t<name>`). Its RGB is the entry's RGB
     flattened onto white (decision 5); for an opaque entry that is the RGB itself.
   - An entry line stands **directly before** its colour line and only when the entry has an alpha below
     FF, a maker or a code. Keys in this order, each at most once: `rgba=RRGGBBAA` (only when the alpha is
     below FF), `maker=`, `code=`. Values are percent-encoded for `%`, space, `=`, and control characters;
     other UTF-8 stays as it is.
   - The name column holds the entry's name; an unnamed entry writes the 6-digit hex of its real RGB
     ("2F6FEE"), and a name equal to that hex (ignoring case) reads as no name. Setting a name equal to the
     entry's own hex stores no name **(Proposal)**, so the round trip of criterion 44 is exact.
2. **Limits** (Frage 2c4b A). Palette name 1 to 32 characters, entry name 1 to 40, maker 1 to 40, code 1 to
   24, trimmed, control characters refused. At most 512 entries in a user palette, 1024 in a provided one
   (ADR r5pn) and in a project copy (ADR pbzb). Text caps, checked on bytes: `MAX_PALETTE_TEXT_BYTES` = 256
   KiB for a store file, a library stream entry (ADR 09q8) and an imported file (criterion 25 unchanged);
   `MAX_PALETTE_COPY_BYTES` = 512 KiB for a project copy. At most 100 readable user palettes are shown
   (decision 7). Copy palette or Add to my palettes of a palette over 512 entries keeps the first 512 and
   reports "{n} beyond 512" as an import does (Frage 13 A) **(Proposal; criterion 74 says "the same
   entries")**.
3. **Two readers on one parser** (`curvyo-ui-core/src/palette_gpl.rs`, the slice 2 codec, extended).
   - **Store reader**, strict: it accepts exactly what the writer writes. A missing or second identity
     line, an `id` that differs from the file name or stream key, an unknown key, an entry line without a
     colour line after it, an `rgba` whose alpha is FF, an `rgba` whose flattened colour differs from its colour line,
     a value out of range, more entries than the limit or a text over the cap is **damage**. A
     `format_version` above 2 is **newer**; it is read before the size check (54aq decision 8). Both are
     skipped for this run, counted in the unreadable mark (criterion 21) and never rewritten, renamed or
     deleted. Read, write, read is the identity.
   - **Import reader**, tolerant (criteria 25 to 32, 48, 52): the identity line is ignored and the
     palette always gets a fresh id, so re-importing an export never collides. An entry line is honoured
     when the next line is a colour line whose RGB equals the line's flattened `rgba` (or, without `rgba`,
     any colour line: maker and code only); otherwise it is ignored and the colour line stands, opaque.
     Names are kept, cut to 40 characters and counted ("{n} names cut"). Entries beyond 512 are counted
     "{n} beyond 512". A palette line of a newer format imports as plain `.gpl` **(Proposal)**.
   - Duplicates: two entries are equal when RGBA, maker and code are all equal **(Proposal; the PO aligns
     criterion 17)**. A thread chart can hold two threads with one sRGB value; a plain palette keeps the
     four-byte rule of slice 1.
4. **Export** is the same writer without the identity line (a file handed to another person carries no
   id or times); the dialog and the browser download are slice 2's. A palette with any entry below FF
   shows "{n} colors flattened onto white" (criterion 55), worded by the frontend from the count the writer
   returns.
5. **Flattening** (R3, criterion 54), integer arithmetic so every build writes the same bytes: per
   channel `(c * a + 255 * (255 - a) + 127) / 255`. The criterion's example is wrong: `#2F6FEE` at alpha
   0x50 is **190 210 250**, not 217 227 249 (for the PO).
6. **Files and keys.** Desktop: `palettes/<id>.gpl` in the data directory, beside the old `<id>.json`;
   files whose name is not `<uuid>.gpl` are ignored and never touched. Browser: `localStorage`
   `curvyo.palettes-gpl/<id>` holding the same text; the old prefix `curvyo.palettes/` is left alone. Ids,
   the file-name rule and `new_record_id` stay library-core's. At most 200 store files are read per start
   in file-name order **(Proposal)**.
7. **No built-in palette** (Frage 4 B, criteria 41, 42). `basic` leaves the code. The chooser lists the
   readable user palettes by `created`, then id (first 100), then provided palettes (ADR r5pn), then
   project copies (ADR pbzb); New, Copy, Import and Pick into palette are greyed at 100. The choice file of
   54aq decision 7 keeps format 1: an id that names no listed palette (`basic` included) reads as **no
   active palette**; nothing is written for that.
8. **Migration** (criterion 46), once per data directory. When the marker `palettes/store.json`
   (`{ "format_version": 2 }`; browser key `curvyo.palettes-store`) is absent, every readable format 1
   record `<id>.json` becomes `<id>.gpl` with the same id, `created`, `modified`, name, entries, order and
   alpha, unless that `.gpl` already exists; then the marker is written. The JSON files are never written,
   renamed or deleted, so a downgrade still finds them. A damaged or newer JSON record is not migrated and is
   counted in that run's unreadable mark. The marker stops a palette deleted later (here or by sync) from
   coming back from its JSON on the next start.
9. **Edits** stay 54aq decision 6: each edit returns the host write of the whole text with a new
   `modified`; a write over the cap is refused with the reason, as a browser quota failure is.

## Consequences

- Golden fixtures in `curvyo-ui-core/tests/fixtures/palettes/` (CLAUDE.md §5): the store text above, an
  empty palette, a 512-entry palette, each damage case of decision 3, a format 3 text, a GIMP-resaved
  store file (identity line gone: damage), a set of format 1 JSON records with their expected `.gpl`
  migration results, and the byte-exact export of a translucent palette. The slice 2 fixtures stay; those
  whose expectations change with names kept are updated in the same commit.
- Property tests: store write then read over generated palettes of 0 to 512 entries (names, alpha, maker,
  code) gives the same palette (criterion 44); export then import gives the same RGBA, names, makers and
  codes (criteria 32, 55).
- Budget (criterion 53, confirmed): reading 100 store files of 512 entries takes at most 200 ms of thread
  CPU time on the reference machine, in `curvyo-editor-wasm/tests/cpu_time/`; the parse is one linear pass.
- `palette_record.rs` keeps the format 1 reader for the migration only; `palettes.rs` (over ~500 lines)
  loses "Basic" and is split or justified in the PR (CLAUDE.md §5).
- A palette opened and saved in GIMP loses its `# curvyo:` lines; as a store file it is then damage, as an
  import it is a plain palette. That is the price of Frage 5 B and is said in the PR.
- No new crate, no new dependency, no project `format_version` change in this ADR.
