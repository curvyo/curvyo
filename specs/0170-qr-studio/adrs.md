# ADRs for the QR studio

Status: slices 1 to 3 Accepted (architect review 2026-12-04 of `story/qr-studio`, PR #574; review below);
slice 4 Proposed (ADR 0108 amendment); slice 5 Proposed (ADR 0111, `needs-customer` by kind, direction
Frage 507 A). First written 2026-12-04 against the Draft `specification.md` and `ux-notes.md` and `main` at
`a36c89eab`; the slice 4 and 5 parts against `story/qr-studio` at `28b6ff562` (`curvyo-codes-core/src/{content,qr,
clear_area.rs,style.rs}`, `curvyo-extension-core/src/param.rs`, `curvyo-document-core/src/{generated_codec.rs,
images.rs,container.rs,assets.rs}`, `curvyo-ui-core/src/{object_bounds.rs,pattern_cache.rs,preset_values.rs}`,
`.github/workflows/wasm-size.yml`, `Cargo.lock`). Decisions marked **(Proposal)** are the architect's and
vetoable at the demo.

- [ADR 0108](../../docs/adr/0108-qr-content-types-typed-payload-builder-and-flat-content-keys.md)
  (Accepted for slices 1 to 3): decides slices 1 to 3; its **amendment** at the end decides slice 4 (the
  `rqrr` dependency, wasm size, the worker, the raster pipeline, the static checks, the three statements).
- [ADR 0111](../../docs/adr/0111-qr-series-one-template-with-a-data-source-and-derived-instances.md) (new,
  Proposed, `needs-customer`): slice 5, the series record, the table asset, placeholders, CSV/TSV, the
  pre-flight, layout, derived instances and the `format_version` bump. **Number to be reserved on `main`
  now:** PR #558 (`story/clipping`) carries its own `0108-clip-groups-...`, which collides with `main`'s
  0108 and will take the next free number at its rebase.
- [ADR 0091](../../docs/adr/0091-qr-and-barcode-codes-extension.md) §3, §7, §10: `content` keeps its key and
  its refusal rule (dated note added); the decoders of §7 stay, `rqrr` becomes a product dependency in
  slice 4; the 100 ms budget of §10 stays.
- [ADR 0092](../../docs/adr/0092-codes-slice-2-1d-barcodes-symbology-switch-and-human-readable-text.md) §2:
  `switch_kind` unchanged; the type and fields are dropped on a switch, Undo restores.
- [ADR 0080](../../docs/adr/0080-generated-objects-extension-trait-and-parametric-instances.md) §2, §5: the
  contract grows additively (ADR 0108 decision 5); params stay opaque to document-core.
- [ADR 0105](../../docs/adr/0105-generator-presets-as-a-synced-per-user-library-kind.md) decision 2: content
  becomes every `Param.content` parameter (dated note added); behaviour of existing kinds unchanged.
- [ADR 0029](../../docs/adr/0029-live-pattern-fill.md) §6 to §8: the precedent ADR 0111 follows (derived on
  read, memo owned by the session, outputs call the pure function). ADR 0030 (stored instances) was the
  rejected one: stored codes are 0.4 to 3.5 MB each (ADR 0091 §10).
- [ADR 0017](../../docs/adr/0017-image-nodes-and-embedded-assets.md), [ADR 0047](../../docs/adr/0047-document-fonts.md):
  the table is a third kind of asset (`assets/<sha256>.bin`), pruned and synced as pictures and fonts.

## Decisions

- **Q1 Where.** Module `curvyo-codes-core/src/content/`, no new crate (one consumer, CLAUDE.md §5); pure,
  wasm32 as today; `sha2` and `serde_json` become normal dependencies, both already in the crate's tree, so
  `Cargo.lock` gains nothing. Rejected: a payload crate (no second consumer), ui-core (scan check and batch
  need it without the UI).
- **Q2 Model.** `enum Content` of the 17 types with typed field structs; `build` (payload or field problems
  plus non-blocking notes), `read` (lenient, for a type pick, Import into the form; the scanner line is removed, review of #574) and
  `read_exact` (byte-identical, for an Edit raw commit). Stable type ids are file format.
- **Q3 Storage.** Flat keys in the generated params: `content` is **the encoded payload in every state**;
  `content_raw` (absent = on = Raw text, so every old code and every code back from another symbology is
  Raw text with its bytes); `content_type` (absent = `text`; kept while Raw text, the previous type);
  `<type>_<field>` per type, each type its own keys so a switch loses nothing; every key written as
  today (about 2 KB). `switch_kind` starts a content key the source kind lacks at its default, not its
  new-object value, so a code back from Data Matrix is Raw text. Rejected: one nested value per type (bespoke form, loses the per-key machinery), a
  register beside `generated` (format change).
- **Q4 Repeats.** `ParamKind::Entries` (kinds, fields, cap), one list value per part (Phones, Emails,
  Websites, Social profiles, Addresses), stored `{"entries": [...]}`; empty entries are not stored; a
  commit or Remove writes the list in one step. Rejected: numbered slot keys (Remove must shift keys, a
  multi-key host operation).
- **Q5 When the payload changes.** Only on an edit of `content_type` or of a field of the active type
  (rebuild), or of `content` (Edit raw: kept in the type when `read_exact` reads it, else Raw text). Style
  edits, scale, presets without content and open encode the stored `content` as is, so a newer serializer
  never changes a stored code. A failed build refuses (no new parts, last valid payload kept, fields
  written as typed, the row and entry named), as `0144` criterion 13.
- **Q6 Contract (extension-core, additive).** Choice up to 24 options with optional `detail` and `group`
  (pick list); `TextInput` hint on Text (`Url`, `Email`, `Phone`, `Decimal`, `Date`, `Time`, `Secret`);
  `ParamKind::Entries`; `Param.editable_when` (read-only row: Encoded content); `Param.content` (presets,
  notices, batch mapping). Derived texts use `Generated.automatic`; More fields folds by the shell's label
  rule as Advanced does.
- **Q7 Format.** **No `format_version` change** in slices 1 to 3 (next free on `main`: 96). Known loss: a
  build without the type opens the code with its bytes and look but **drops the type and fields on its
  next edit** of that code (also in a mixed-build workspace room); precedent ADR 0092. Slice 5 bumps.
- **Q8 Serializers and readers.** Hand-written, one module per format, goldens per type; no `url`/`idna`,
  vCard, iCalendar or IBAN crate. Numbers are decimal text, never `f64`. vCard 4.0 forms confirmed (plain
  text `TEL` valid by RFC 6350 §6.4.1). Calendar: no tz database; the shell stores the zone's offsets for
  the event's dates (`calendar_start_offset`, `calendar_end_offset`) in the same commit (new session call
  `set_generated_values`), so every peer
  writes the same bytes; UID and DTSTAMP as criterion 37, confirmed.
- **Q9 Privacy.** Fields live only in the document's record and travel where the document goes (save,
  recovery copy, a workspace room the maker joined, a share); never in logs, notices, history labels, the
  library index, presets without Keep the content; no telemetry, no network when creating.
- **Q10 Budgets.** Build or read of an 8 KiB payload at most 1 ms (thread CPU); the version-40 edit stays
  inside ADR 0091's 100 ms (94 ms measured, so the build may not add more than 1 ms).
- **Q11 Scan check (slice 4; decided by the ADR 0108 amendment, below).** Raster (the test filler moved into `src/scan/`) plus
  `rqrr = "=0.11.0"` as a pinned product dependency in codes-core; ui-core composes paint, contrast, quiet
  zone, module size; runs after an edit settles or on demand, results never stored; `rxing` stays the dev
  second opinion. Wasm size (Proposal: at most 100 KB gzip) and CPU (at most 150 ms at version 40) are
  measured in that slice, with its ADR amendment.
- **Q12 Serial codes (slice 5; decided by ADR 0111, below).** One series object with template
  and data source stored once; instances derived on demand for view, export and job, row by row; its own
  ADR with a `format_version` bump; CSV/TSV parsed in codes-core (hand-written RFC 4180, UTF-8 only);
  formula prefix on every CSV Curvyo writes; any encode cache lives in the session.

## Spec changes the PO should take (Proposal unless a Frage is named)

1. **S9:** answered by Q3 and Q7: keys `content` (payload), `content_raw`, `content_type`, per-type fields,
   lists for repeated parts; no `format_version` change in slices 1 to 3.
2. **Criterion 8:** add "a code edited in a build without its type keeps bytes and look but loses type and
   fields; this build then shows it as Raw text" (Q7).
3. **S1:** the fields also travel with the document into a workspace room the maker joined (end-to-end
   encrypted sync), not only a saved file or an export.
4. **S6:** "unknown stored values read as Raw text": holds for an unknown type id and for a code that
   comes back to QR from another symbology (Frage 505 default A); an unknown entry type reads as the
   part's first type.
5. **Criterion 7 (Frage 503):** the contract serves A, B and C alike; the spec's default C and the UX notes'
   default A differ only in the confirm when leaving Edit raw (lead to settle one default).
6. **Criterion 13:** `T:SAE` for WPA3 only goes into the Wi-Fi demo check (join a WPA3-only network); if it
   fails, WPA3 only writes `T:WPA`.
7. **Criteria 35 and 36:** a named zone (this computer's included) is converted with the offset stored at
   the edit, so opening the file in another zone never changes the code; the zone list is the shell's.
8. **Criterion 17 (Frage 504):** the plain `TEL;TYPE=...:<text>` form is confirmed for 4.0; `TYPE` in each
   RFC's case.
9. **Criterion 47:** Compact runs a codes-core function and writes the field, one step.
10. **Criterion 52:** the decoder is `rqrr` 0.11.0, pinned; the report names it; known false negative: an
    outer circle finder (`0144`, ADR 0091 §7).
11. **Criteria 61 and 70 (Frage 507):** a series file needs a `format_version` bump (older builds refuse it);
    the encode cache is session state, never saved.
12. **S5:** history labels name the field ("QR code: Password"), never a value.

## Conflicts for the lead (settled 2026-12-04)

- Frage 503 default: A (raw edits behind Edit raw, no confirm); spec and UX notes carry the same labels.
- Location default mode: the `geo:` URI; the OpenStreetMap link is the selectable second mode.
- UX notes §16 item 6 "the time zone is passed into the core": stored as offsets at the edit instead (Q8);
  passing it at generation would let peers in other zones write other bytes.

## Notes

- 2026-12-04: Choice options are capped at 8 only by a doc comment (`param.rs`); no test or shell code
  asserts it, so 24 is a doc and front-end change.
- 2026-12-04: `curvyo-library-core` indexes page summaries (`library.json`: names, kinds, sizes), no params;
  page thumbnails draw the code, which carries the payload by nature.
- 2026-12-04: the EPC limits (331 bytes, level M, version 13) and the Wi-Fi hex-quoting rule are from
  memory of EPC069-12 and the ZXing convention; the implementer verifies them against the current texts
  before slice 2 and 3 (ADR 0108 decision 7).

## Architect review 2026-12-04 (slices 1 to 3 as built, `plan.md` "Review items for the architect")

**APPROVE**, with one small change requested (item 3) for the next commit on the branch.

1. **`Entry` (extension-core, public API change): accepted.** `PartialEq` ignores field order and `Eq` is
   sound (no `Hash` is derived, and `ParamValue` derives none, so no Hash/Eq contract is broken);
   `Serialize` writes the stored shape; `entries_from_stored` reads a JSON object, so duplicate keys cannot
   come from a file, and `entry_accepted` puts the fields into the schema's order before any write. The
   `CHANGELOG.md` line is enough for a 0.x crate. Non-blocking: a test that no `EntryField.key` of any
   schema is `type` (the reserved key).
2. **Slice 3 key table: confirmed** against `curvyo-codes-core/src/content/fields.rs` `field_keys` (file
   format from now on): `calendar_{title,start_date,start_time,end_date,end_time,all_day,zone,zone_name,
   location,description,url,start_offset,end_offset,fold,ambiguous}`, `payment_{version,name,iban,bic,amount,
   purpose,remit_kind,remit,info}`, `crypto_{address,amount,label,message}`, `social_{platform,profile}`,
   `media_url`, `file_{url,label}`, `product_{mode,url,gtin,lot,serial,expiry,resolver}`,
   `smart_home_{mode,address}`, `json_{text,validate}`; type id `smart_home`. Calendar storage (zone name
   row, offsets holding `+01:00`, `ambiguous` or `skipped`, `calendar_fold`, `calendar_ambiguous`), UID and
   DTSTAMP as built: confirmed.
3. **`crypto_network`: change requested.** It is a read-only Text row outside `field_keys`, but
   `Values::read` writes every schema key, so the display text "Bitcoin (bitcoin:, BIP-21)" is stored in
   every QR record and a later wording would show the old text in old files. Fix: the QR generator writes
   the build's constant for that key on every generation and nothing reads the stored value (one test);
   the key name stays reserved. The read-only row by a never-true `editable_when` is accepted (no contract
   item).
4. **Accepted as built:** Payment (two-decimal amount, `IBAN_LENGTHS`, BIC country warning, the 331-byte
   error on `content`); `FieldProblem.subject` and `Fix.key` (codes-core and ui-core, not extension-core);
   `sha2` and `serde_json` as normal dependencies; File Label not the layer name (it would need a host rule
   or a `Generated` field, a later decision, not this story).
5. **Correction to ADR 0091 §7:** `rqrr` 0.11.0 has dependencies (`g2p`, `g2poly`, the proc-macro `g2gen`,
   `lru`); listed in the ADR 0108 amendment A1.

## Slice 4 (ADR 0108 amendment, Proposed)

- **Q13 Decoder.** `rqrr = "=0.11.0"`, default features off, a normal dependency of codes-core; licences all
  allowed; no feature flag; one editor wasm. Size by the `wasm size` job's method (`gzip -9` of the release
  wasm), budget 100 KB gzip (Proposal); the job never fails, so the number is reviewed; over it, stop and ask.
- **Q14 Run.** Run decoder test only on demand, in a new `scanWorker.ts` that instantiates the same module
  (pattern of `traceWorker.ts`); static checks in ui-core after the commit; nothing stored or logged.
- **Q15 Pipeline.** Scene (parts with colours or gradient, the document background, else white) → rotation
  and tilt on points (`libm`) → raster 10 px per module, grey = sRGB-encoded WCAG luminance → growth, blur,
  contrast loss, downsampling, noise (PCG32 seed 1) in that order, integer arithmetic → `rqrr` `decode_to`,
  bytes equal `content`.
- **Q16 Statements.** Encoding valid (the generator's last result), Decoder test (Not run until pressed and
  after every change), Fit for the chosen manufacturing (CNC: the tool of the operations the code runs with,
  largest diameter, against an analytic smallest feature, "estimated"; laser, plotter, embroidery: Not
  available). Budgets: 150 ms at version 40, 400 ms with every condition (Proposal), static checks 5 ms.

## Slice 5 (ADR 0111, Proposed, `needs-customer`)

- **Q17 Record.** One QR leaf with the register `generated_series` (source, counter, table asset hash and
  name, date, size rule, layout, label, derived `rows` and `extent`); `content` and `parts` stay the first
  valid row; the table bytes are an asset; instances, the pre-flight and the encode cache are session state.
- **Q18 Text rules.** Placeholders `{name}`, `{{`, `}}`, built-ins `{serial}` and `{date}` (ISO, entered,
  never the clock), reserved as header names; substitution before the type's builder; CSV/TSV hand-written
  RFC 4180 with tab, `;` or `,` detected from the header (Proposal: `;` for German Excel); formula prefix on
  every CSV Curvyo writes.
- **Q19 Consumers.** Bounds-like consumers read the stored extent; drawing and outputs expand the series
  through one iterator and refuse while a row has an error; Convert to paths capped at 32 MB of outline.
- **Q20 Format.** The next free `format_version` at merge (96 on `main` today; PRs #558 and #573 also take
  numbers, so expect about 101); every file saved by this build is refused by older builds.

## Keys and names for slices 4 and 5 (file format where stored)

| What | Name | Stored |
|---|---|---|
| Slice 4 checks, reports, conditions | `ScanScene`, `Conditions`, `DecoderReport`, `CodeChecks`, `Statement`, `CheckState` | never |
| Decoder name in the report | `rqrr 0.11.0` | never |
| Series register on a generated leaf | `generated_series` with `source` (`none`, `counter`, `table`), `counter` {`start`, `end`, `step`, `digits`, `prefix`, `suffix`}, `table` {`asset`, `name`}, `date`, `size` (`largest`, `own`), `layout` {`columns`, `pitch_x`, `pitch_y`}, `label` {`text`, `font`, `size`}, `rows`, `extent` | yes |
| Table bytes | `assets/<sha256>.bin` | yes |
| History keys | `change_series`, `load_series_table`, `reload_series_table`, `convert_series`; reserved `materialize_series` | commit header |
| Placeholder built-ins | `serial`, `date` | in field text |
| Snapshot field (read pass only) | `PathSnapshot.series_extent` | never |

## Spec changes the PO should take for slices 4 and 5 (Proposal unless a Frage is named)

13. **51:** Encoding valid is never Not run (it is the generator's last result); Decoder test reads Not run
    after any change of the code.
14. **52:** the test runs on demand in a background worker; Passed compares bytes; the 100 KB budget is a
    reviewed number (the size job never fails); a code without a background is tested on the document
    background, else white, and says so.
15. **53:** the limits of A4 step 4 and the fixed order of the conditions; rotation and tilt act on the
    outlines, the others on the image; noise seed 1.
16. **54:** the quiet zone is the code's `Quiet zone` value; without Background (and not inverted) the Why
    line says it depends on what is around the code; neighbouring objects are not checked.
17. **55, 56, 57:** the ground is the Background part, else the document background, else white; the
    gradient is checked at its worst dark module; module size is `Module size`; the logo share uses the
    clear-area budget of `0144`.
18. **58:** the tool is that of the CNC operations the code runs with (largest diameter); no operation reads
    Not available "Assign the code to an operation"; the feature size is an estimate from module size and
    fill, worded "estimated"; embroidery pages are Not available too.
19. **61 and S9:** "the next free `format_version` at merge" instead of 96; **every file saved by this
    version is refused by older versions** (also without a series; since slices 4 and 5 join PR #574, this
    replaces Q7's "older builds drop the fields on their next edit" for released builds, ADR 0108 note
    under decision 6); the spec's "next free Frage is 509" is stale: #573 takes 509 to 516, so 517; a Raw text code becomes type Text when
    Source is turned on; Edit raw and Symbology are read-only in a series; Source cannot be turned on while
    the code has linked clones; clones, booleans and Detach part refuse on a series.
20. **62:** integers within ±10^15, Digits 0 to 18, the sign before the padded number (`-007`), Prefix and
    Suffix literal text of at most 64 bytes; Step 0 is an error.
21. **63:** "stored inside the document" = an asset in the file; 5 MB = 5,000,000 bytes; `;` is detected
    (German Excel) besides tab and comma; header names are trimmed, must be unique and non-empty and may not
    be `serial` or `date`; shorter rows read empty cells with a warning, longer rows are errors; Reload
    re-reads the file picked in this session, else asks for it again; no file path is stored.
22. **64:** the full grammar of ADR 0111 decision 4 (`{{{serial}}}` writes the value in braces); the column
    dropdown writes `{column}` as the field text; under Table `{serial}` is the data row number; `{date}`
    writes `YYYY-MM-DD` only.
23. **65, 66:** a row that needs a lower error correction is a row error; placeholder errors block the whole
    series; duplicates mean duplicate payloads; the smallest module after layout is `Module size`;
    **export, jobs and Convert refuse while any row has an error**.
24. **67:** the canvas draws the whole grid; the first valid row is what Encoded content shows and what a
    build without the Codes extension draws; the middle row is `(n + 1) div 2`.
25. **68, 69:** `Module size` is fixed in a series and Width is read-only; **Rows is derived** from the count
    and Columns (read-only); the label uses the 1D code text's font; Convert to paths is capped (32 MB of
    outline, about 80 codes at version 10 or a few thousand small ones) and its message names how many fit
    (Changed 2026-12-05, customer review of #574: the panel has no Convert button; Object to path of the Select bar runs it).
26. **70:** add the pre-flight budgets (100 rows at most 20 ms, 10,000 rows at most 1 s, which a Load or a
    template commit of 10,000 rows waits for under a busy state); memory is asserted from the retained
    structures; the encode cache is capped at 64 MB.
27. **71:** the writer also quotes as RFC 4180, writes CRLF and a UTF-8 BOM; built only with an export.
28. **72:** goldens as ADR 0111 decision 17; undo of a mapping change is the undo of a field text edit.

## Plan changes the implementer should take

- **4.1** adds the tree of A1 to the PR text; measures the size as A2 and stops above budget. **4.2** moves
  the filler to `src/scan/raster.rs`, adds colour and `decode_to`, and a test that the report's version equals
  `Cargo.lock`. **4.3** follows the A4 order; the PCG32 copy goes to `docs/technical-debt.md`. **4.4** adds
  `scan/features.rs` and `scan/contrast.rs` in codes-core and `code_checks.rs` in ui-core. **4.5**'s open
  point is answered: `scanWorker.ts`, on demand only.
- **5.1** writes `generated_series`, its damage rules, `PathSnapshot.series_extent`, `used_table_hashes` for
  prune, sync and recovery, and the format bump at merge. **5.2** adds `batch/csv_write.rs`. **5.3** adds
  `qr::version_for` and `qr::encode_at`. **5.4** puts the instance iterator and the cache type in ui-core
  `series.rs`, owned by the session. **5.5** adds the consumer table of ADR 0111 decision 10 (exports,
  print, thumbnails, the four job kinds, refusal on blocked rows and with the Codes extension disabled) and
  the Convert cap; consider splitting it into 5.5a layout and 5.5b outputs (each M to L).
- Crypto Network fix of the review (item 3) in the first commit of slice 4.

## Notes

- 2026-12-05: rebased on `main` after PR #573 (machine families) took 96 to 100: slice 5's `format_version` is
  **101** (`CURRENT_FORMAT_VERSION` in `document.rs`; goldens `qr_series_v102.curvyo` and its two damaged
  siblings). Every hard-coded pin of an older build's tests follows the constant or is `>=` its own number. The
  numbers "96" elsewhere in this folder and ADR 0111 describe the number at the time of writing.
