# ADR 0111: QR series: one template with a data source, instances derived in the session

**Status:** Proposed 2026-12-04 (architect), `needs-customer` (document model, file format). Built in slice 5 of `0170` on `story/qr-studio`; the gaps against decision 10 (jobs, print, thumbnails, streaming) are in `docs/technical-debt.md`. The
direction is Frage 507 A (default; the customer said "go on" on 2026-12-04): one template with its data
source, instances derived, Materialize later. Number to be reserved on `main` now (slice 5 joins the open PR #574).
Everything marked **(Proposal)** is vetoable at the demo. Spec
[`0170`](../../specs/0170-qr-studio/specification.md) slice 5, criteria 61 to 72. Replaces
[ADR 0108](0108-qr-content-types-typed-payload-builder-and-flat-content-keys.md) decision 12. Extends
[ADR 0080](0080-generated-objects-extension-trait-and-parametric-instances.md) §4 (one more register on
a generated leaf) and [ADR 0017](0017-image-nodes-and-embedded-assets.md) §2 /
[ADR 0047](0047-document-fonts.md) decisions 1, 2, 6 (a third asset user); follows
[ADR 0029](0029-live-pattern-fill.md) §6 to §8 (derived on read, memo outside the document, outputs call
the pure function) and [ADR 0033](0033-manufacturing-data-in-the-project-file.md) §2, §3.

**In plain words (for the customer).** A series is still one QR code object. It remembers the template
(the code with `{serial}` or `{column}` in its fields), the counter or the table, and the grid. The 100 or
10,000 codes are worked out when they are drawn, exported or cut, never stored one by one, so the file
stays small and the table stays editable. The table is stored inside the file. Files saved by this
version cannot be opened by older versions.

## Context

- A stored code is large: ADR 0091 §10 measured about 0.4 MB per commit at version 10 and 3.5 MB at
  version 40. 10,000 stored codes cannot be a document, a history or a sync stream.
- ADR 0080 §4 stores a generated object's outline and every consumer reads it; the generator sees only
  `GenerateRequest { kind, params, seed, edit, glyphs }`, no file and no table.
- A table may hold 5 MB; params are written whole on every edit (ADR 0080 §4).
- Presets copy params (ADR 0105); `switch_kind` drops keys the target lacks (ADR 0092 §2).
- The QR encoder (`qrcode` 0.15) has `bits::encode_auto` (version without building the matrix) and
  `QrCode::with_version` (a forced version).

Options (rejected in one line each):

- **Instances:** A, derived on demand in the session, never stored (chosen, Frage 507 A). B, one stored
  object per row (Frage 507 B): size above. C, the whole grid as the record's `parts`: the same size in
  one value, rewritten by every edit.
- **Series settings:** A, one sibling register `generated_series` (chosen): presets and the extension
  contract stay untouched, template edits never rewrite the table reference, document-core can see the
  table's asset hash. B, `series_*` keys in the params: presets would need a new contract flag, and the
  hash would be invisible to the asset pruner. C, a group node holding the template: two nodes to keep in
  step for no gain.
- **Table bytes:** A, a content-addressed asset `assets/<sha256>.bin`, the hash in the register (chosen,
  as pictures and fonts). B, the text in a Loro register: every Load or Reload adds up to 5 MB to the
  history, snapshots and sync for good. C, a path to the file on disk: not self-contained, leaks a local
  path, unreadable on another device.

## Decision

1. **Record.** A series is a generated leaf of kind `curvyo.codes/qr` with one more register:
   ```text
   generated_series : ONE map, written whole by every Data or Layout edit, Load, Reload, and by a
                      template edit that changes `rows` or `extent`
     source   : "none" | "counter" | "table"
     counter  : { start, end, step : integer, digits : 0..=18, prefix, suffix : text }
     table    : { asset : "<sha256 hex>", name : text }          absent = no table loaded
     date     : "YYYY-MM-DD"                                     absent = no date entered
     size     : "largest" | "own"
     layout   : { columns : 1..=1000, pitch_x, pitch_y : { "mm": n } | null (automatic) }
     label    : { text, font : FontRef | null, size : { "mm": n } }   absent = no label
     rows     : u32       derived: data rows of the source (written with the rest)
     extent   : [x0, y0, x1, y1]   derived: frame-local mm of every cell and label
   ```
   Damage refuses the file (document-core): not a map; an unknown `source`; `table.asset` not 64
   lower-case hex digits; `rows` not a u32; `extent` not four finite numbers within ±1e7 with
   `x0 <= x1`, `y0 <= y1`. Every other field is read by codes-core `batch::SeriesSettings::from_stored`; a
   bad value reads as its default, shown, never rewritten on read (ADR 0033 §3). A `table.asset` whose
   bytes are not in the file opens as "The table is missing from this file" with 0 rows, as a missing
   picture does. With `source` `none` the register is kept (settings and table come back with a pick,
   as a pattern is kept while the paint is Colour, ADR 0029 §1) and the object is an ordinary code.
2. **Template.** `generated.params` keep their shape (ADR 0108 decision 3); typed fields hold the
   placeholder text. **`content` and `parts` are always the first valid row** (the representative), so
   the record stays a valid single code and ADR 0108's invariant ("`content` is the byte string of the
   stored symbol") holds; the Encoded content row shows that row. A build with the Codes extension
   disabled draws only the representative (ADR 0080 §5) and **refuses every output of a series** ("This
   QR series needs the Codes extension"). Rules **(Proposal)**: Raw text is not a template, so turning
   Source on for a Raw text code first makes it type Text with `text_text = content` (same bytes, the same
   step); Edit raw is read-only while Source is not None; a row that needs a lower error-correction level
   is a row error (`too_long_at_level`), never a clamp of the template; the Symbology choice is read-only
   while Source is not None ("Set Source to None first"); with None, `switch_kind` drops the register
   (Undo restores); turning Source on is refused while the code has linked clones ("Unlink the clones of
   this code first"), and Create clone, Detach part, booleans, Combine and Stroke to path refuse on a
   series ("Convert the series to paths first").
   **The host's generate rule for a series:** `instance::generate` is never called with the template.
   Every call on a series leaf (a field edit with its `Edit::Param`, a style edit, a scale, the typing
   preview) gets the representative row's substituted params (decision 3); from the result the host writes
   the template's own field values back, takes `content` and `parts`, and treats any clamp of a style value
   as a row error. Edge cases: Source back to None keeps `content` (the first valid row's payload) until
   the next field edit, which then builds the placeholders as literal text; a `content_type` pick reads the
   representative's payload; Save as preset stores the template text (placeholders included, content rules
   of ADR 0105 unchanged); the slice 4 Checks test the representative, the pre-flight covers every row.
3. **Rows to params** (codes-core `src/batch/`, pure, no I/O; the host passes the table bytes it read
   from the asset store): `Rows::from(&SeriesSettings, Option<&[u8]>) -> Result<Rows, TableError>`;
   `row_params(schema, template, row) -> Result<StoredParams, Vec<FieldProblem>>` substitutes
   placeholders in every `Param.content` Text value and every text field of an Entries value, never in
   `content`, `content_type`, choices, switches, numbers or style; then the normal `instance::generate`
   funnel (no contract change). Substitution comes **before** the type's builder, so the builder escapes
   a cell for its format (vCard, Wi-Fi, percent-encoding): a cell is never spliced into a payload.
4. **Placeholders** (`batch/placeholders.rs`). Scanned left to right: `{{` writes `{`, `}}` writes `}`,
   `{name}` is replaced, where `name` is 1 to 64 characters without `{`, `}` or a control character and
   matches exactly (case-sensitive) a built-in (`serial`, `date`) or a header name of the table. So
   `{{serial}}` is the literal `{serial}` and `{{{serial}}}` is the value in braces. The cell is inserted
   verbatim (no trimming, no escaping). Errors, each a `FieldProblem` on the field (entry number in a
   list) with the byte offset of the brace, and each blocks the whole series: `unclosed_placeholder`,
   `lone_brace`, `empty_placeholder`, `unknown_placeholder` (a column name under Counter is unknown),
   `date_missing` (`{date}` used, no date entered). `{date}` writes the entered date as `YYYY-MM-DD`,
   never the clock; `{date:...}` is an unknown placeholder. Under Table, `{serial}` is the data row
   number, unpadded **(Proposal)**. The column dropdown of criterion 64 writes `{<column>}` as the
   field's text (one step), so a mapping is stored as placeholder text and nothing else.
5. **Counter** (`batch/counter.rs`). Start, End, Step integers within ±10^15 **(Proposal)**, Digits 0 to
   18, Prefix and Suffix literal text of at most 64 bytes (no placeholders). Step 0 is an error; Start
   beyond End in the Step's direction is an error; `count = (End - Start) / Step + 1` in checked `i64`
   (the division is exact-floor because the signs agree), above 10,000 an error naming the limit; the
   last value is `Start + (count - 1) * Step` (End need not be hit). A value is Prefix, `-` for a
   negative number, the magnitude zero-padded to Digits (never cut), Suffix: `-7` with Digits 3 is
   `-007`.
6. **Table** (`batch/table.rs`, hand-written RFC 4180). Input bytes, at most 5,000,000; a UTF-8 BOM is
   skipped; a UTF-16 or UTF-32 BOM, invalid UTF-8 or a NUL is `not_utf8` with the byte offset ("Save the
   table as UTF-8"). Records end at LF or CRLF outside quotes (a lone CR is data; a last line break is
   optional); blank records are skipped but keep their number. **Delimiter (Proposal, customer-visible):**
   the most frequent of tab, `;` and `,` in the header record outside quotes, ties in that order, none
   means one column, so a German Excel export (`;`) loads. A field starting with `"` is quoted (`""` is
   `"`, delimiters and line breaks inside are data); after the closing quote only a delimiter or the
   record end (`text_after_quote`); a `"` inside an unquoted field is `quote_in_field`; an open quote at
   the end is `unterminated_quote`; each with row and column. Header: the first non-blank record,
   required; names trimmed of spaces and tabs; an empty or duplicate name, `serial`, `date`, a brace or a
   control character is a header error. Rows: at most 10,000 non-blank; fewer cells than the header
   reads the rest as empty with the row warning `short_row`; more cells is the row error `long_row`; a
   cell over 8,192 bytes is `cell_too_long` (the field limit, never cut). Cells are text, never evaluated,
   never trimmed. File-level errors refuse the Load and keep the previous table; row numbers count the
   header as row 0. The parsed form keeps the text once plus `u32` cell ranges.
7. **CSV that Curvyo writes** (`batch/csv_write.rs`, used only if an export of payloads is built):
   comma, CRLF, UTF-8 with BOM; a cell starting with `=`, `+`, `-`, `@`, tab or CR gets a leading `'`; a
   cell holding a comma, quote, CR or LF is quoted with quotes doubled. Reading never executes anything.
8. **Pre-flight** (`batch/series.rs`, criteria 65, 66): one synchronous pass over every row in the commit
   that changes the series or its template, and on open: substitute, build, `qr::version_for(payload,
   level)` (codes-core addition over `qrcode::bits::encode_auto`, no matrix); it never stops at the first
   error and keeps no geometry. Result, session state, never stored except `rows` and `extent`:
   ```text
   SeriesCheck { rows, ok, template: Vec<FieldProblem>, table: Option<TableError>,
                 problems: Vec<RowProblem { row, problem: FieldProblem, severity: Error | Warning }>,
                 duplicates: { count, first: Vec<(row, first_row)> at most 10 },
                 versions: Option<(min, max)>, first_valid: Option<row>, module: Length }
   ```
   Problems in row order, then form order. Duplicates compare the SHA-256 of the payload bytes (a
   `{serial}` value only repeats through its payload, so there is one check); they warn and never block
   (Frage 506 A). `module` is `module_size`, the smallest module after layout, compared with the slice 4
   constants. The summary line reads `ok` of `rows`.
9. **Size and layout** (criteria 68, 69; `batch/layout.rs`). `module_size` is the truth in a series; the
   Width row shows the largest symbol's width read-only. **Largest version:** every row is encoded with
   `qr::encode_at(payload, level, version)` (`QrCode::with_version`) at the series' highest version;
   **Each by its own version:** own version, the same module. Cells run row by row, left to right then
   down (frame-local +x, then +y); cell `i` is column `i mod columns`, row `i div columns`, its centre at
   `(col * pitch_x, row * pitch_y)` from cell 0, which is centred on the frame origin. Rows are
   `ceil(count / columns)`, shown read-only **(Proposal)**. Automatic pitch is the largest cell (the
   symbol with its drawn quiet zone, plus the label) plus 5 mm. The label is the 1D human-readable text of
   ADR 0092 §3 (its font and glyph table, built for the label's characters, so umlauts are covered),
   centred under the symbol, part key `label`. A layout larger than the page's work area (or the page)
   warns with the number of cells that fit.
10. **Derived instances** (ui-core `series.rs`: `instances(record, settings, rows, range)` yields `Instance
    { row, cell, frame, parts }` or `Blocked { row }`, one at a time). The read pass sets `PathSnapshot.
    series_extent` (never stored, like `paint_runs`) from `extent` and the frame. The rule: **what asks
    where the object is reads the extent; what draws or outputs it expands the series**.

    | Consumer | Series behaviour |
    |---|---|
    | Bounds, selection box, hit test (the extent as a filled area), snapping, align, distribute, page membership, page auto-layout | `extent` through `series_extent`, no encoding |
    | Canvas | **instead of the stored outline** (never on top of it), the cells in the viewport through the encode cache (13); below 1 device pixel per module a cell is a flat square in the module colour at 25 % opacity **(Proposal)**; a blocked row's cell is a dashed frame with its row number (view only) |
    | SVG and PNG export, print, page thumbnail | instead of the stored outline, every row in row order, one `<g>` per series, one compound path per code, streamed |
    | Laser, plotter, embroidery and CNC jobs | instead of the stored outline, every row as a leaf of the series' operations (no per-part detach on a series), streamed |
    | Generator block | the representative; the Batch preview (11) |

    Every output and Convert **refuse while any row has an error** ("2 rows cannot be encoded: 17, 233.
    Fix or remove them."), so nothing is silently skipped (criterion 66).
11. **Preview** (criterion 67): rows 1, `(n + 1) div 2` and `n`, then the first three rows with an
    error, de-duplicated, in row order, each with its row number and payload; the stepper generates any
    row on demand. Session state only.
12. **Convert to paths** (criterion 69): one commit "QR series: Convert to paths": a group named "QR
    series" with, per row in row order, what Convert to paths of a single code gives (ADR 0080 §6, ADR 0091
    per-part paint), its label joined to its compound path. Capped at 32 MB of stored outline
    **(Proposal)**, estimated before any work as the representative's numbers times the row count; above
    it refuses with the number of codes that would fit. **Materialize** (each row an ordinary code with
    its concrete params) is Later; the history key `materialize_series` is reserved.
13. **Determinism, cache and memory.** Same template, settings and table bytes give the same payloads,
    extent and outlines on every platform and run (no clock, randomness or hash-map order; the QR seed is
    the leaf's). The encode cache is owned by the session (type in ui-core, as `PatternCache`), keyed by
    the concrete row params compared in full plus the forced version and the label face, valued by the
    parts, evicted least recently used above 64 MB **(Proposal)**, never in document-core, the file, the
    history, a recovery copy or a room. One changed row re-encodes only that row (criterion 70). Retained
    memory at 10,000 rows: the table text, its cell ranges, the pre-flight (about 100 bytes a row) and
    the cache cap; outputs hold one instance at a time beside what they write.
14. **Assets.** Load and Reload insert the exact bytes read (BOM included) as `assets/<sha256>.bin`
    (ADR 0047 decision 1, under `MAX_ASSET_BYTES`) and write the register in one step ("QR series: Load
    table", "QR series: Reload table"); the shell re-reads the file it remembers in this session, else
    asks again; no path is stored. `prune_assets`, the sync `referenced_assets` and recovery copies add
    the hashes that a series in the tree names (one document-core function beside `used_font_hashes`);
    copy and paste carry the asset as a picture's. Privacy as ADR 0108 decision 9: table and payloads
    travel only with the document.
15. **History.** Static keys `change_series` (subject `;field=<setting>`, "QR series: Columns"),
    `load_series_table`, `reload_series_table`, `convert_series` (ADR 0080 §7 grammar); never a value.
16. **`format_version`: the next free number at merge.** 96 is next on `main` today (95, machine
    families); open PRs #558 (clipping, writes 96) and #573 (machine families, writes up to 100) also
    take numbers, so expect about 101 and renumber at rebase (the rule in `document.rs`). Reason: an
    older build would draw and cut one code of a series, a silent partial read (ADR 0004 §9). As for
    every bump, the container stamps the current number on every save, so **every file saved by this
    build is refused by older builds**, with or without a series. Migration: none; a file of the
    previous number opens unchanged and nothing is written on open. Goldens in
    `curvyo-document-core/tests/fixtures/`: `qr_series_v<N>.curvyo` (a counter series, a table series with
    its asset, a label), `qr_series_damaged_v<N>.curvyo`, `qr_series_missing_table_v<N>.curvyo`; every
    hard-coded 95 is updated (`git grep -n '\b95\b' -- 'curvyo-document-core/tests'`).
17. **Tests.** codes-core (each file in `tests/all.rs`): `batch_table.rs` (the 100-row golden
    `tests/fixtures/batch/serials_100.csv` with umlauts, quoted commas and line breaks and a bad row,
    parsed to a `.json` golden; every error with row and column; comma, `;`, tab and ties; BOM; UTF-16
    refused; `proptest` parse of what `csv_write` writes), `batch_placeholders.rs` (grammar table,
    escapes, offsets; a text without braces is unchanged), `batch_counter.rs`, `batch_series.rs` (field
    errors, capacity, IBAN, vCard per row, never stopping; duplicates; versions; extent; the SHA-256 of
    the 100 payloads and the extent equal native and `wasm32`). ui-core: `series_layout_0170.rs`,
    `series_output_0170.rs` (the SVG export equals Convert, row order, refusal on blocked rows, Codes
    extension disabled). editor-wasm: `series_session.rs` (Load, Reload, a mapping change with undo and
    redo, save and reopen, the cache absent from the file, clone and switch refusals) and
    `cpu_time/series.rs`. Budgets (thread CPU, release): pre-flight of 100 rows at most 20 ms and of
    10,000 rows at most 1 s; styled generation of 100 codes at most 1 s and 10,000 at most 30 s; retained
    memory at 10,000 rows at most 200 MB, asserted from the retained structures' byte counts (no RSS).
    S1: the offline test of criterion 11 loads a table and exports a series.

## Consequences

- A 10,000-row series is one object, its settings a few hundred bytes plus one asset of the table.
- Every bounds-like consumer reads one new snapshot field; every drawing or output consumer expands the
  series through one iterator. A missed consumer shows one code instead of the grid, which the
  consumer table and `series_output_0170.rs` guard.
- A Load of 10,000 rows pauses for up to 1 s (the synchronous pre-flight) under a busy state.
- After two peers edit the same series at once the stored `extent` may be stale until its next edit.
- Every file saved by this build is refused by older builds (decision 16).
- Debt: Materialize; a series of Data Matrix codes; a series' parts cannot be detached.
