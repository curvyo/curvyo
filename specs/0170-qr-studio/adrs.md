# ADRs for the QR studio

Status: Proposed 2026-12-04 (architect), written against the Draft `specification.md` and `ux-notes.md`
of 2026-12-04 and `main` at `a36c89eab` (`curvyo-codes-core/src/{lib.rs,qr/,values.rs}`,
`curvyo-extension-core/src/{param.rs,extension.rs,manifest.rs}`, `curvyo-ui-core/src/{instance_view.rs,
instance_switch.rs,instance_warnings.rs,preset_values.rs}`, `frontend/src/components/panel/GeneratorBlock.tsx`,
`curvyo-document-core/src/generated_codec.rs`). Decisions marked **(Proposal)** are the architect's and
vetoable at the demo.

- [ADR 0108](../../docs/adr/0108-qr-content-types-typed-payload-builder-and-flat-content-keys.md) (new,
  Proposed): decides slices 1 to 3 and the direction of slices 4 and 5. Number to be reserved on `main`
  (next free after 0107; 0099 to 0104 stay the machine families').
- [ADR 0091](../../docs/adr/0091-qr-and-barcode-codes-extension.md) §3, §7, §10: `content` keeps its key and
  its refusal rule (dated note added); the decoders of §7 stay, `rqrr` becomes a product dependency in
  slice 4; the 100 ms budget of §10 stays.
- [ADR 0092](../../docs/adr/0092-codes-slice-2-1d-barcodes-symbology-switch-and-human-readable-text.md) §2:
  `switch_kind` unchanged; the type and fields are dropped on a switch, Undo restores.
- [ADR 0080](../../docs/adr/0080-generated-objects-extension-trait-and-parametric-instances.md) §2, §5: the
  contract grows additively (ADR 0108 decision 5); params stay opaque to document-core.
- [ADR 0105](../../docs/adr/0105-generator-presets-as-a-synced-per-user-library-kind.md) decision 2: content
  becomes every `Param.content` parameter (dated note added); behaviour of existing kinds unchanged.
- [ADR 0030](../../docs/adr/0030-stored-tiling-nodes.md): the precedent for a stored recipe with derived
  members, for slice 5's own ADR.

## Decisions

- **Q1 Where.** Module `curvyo-codes-core/src/content/`, no new crate (one consumer, CLAUDE.md §5); pure,
  wasm32 as today; `sha2` and `serde_json` become normal dependencies, both already in the crate's tree, so
  `Cargo.lock` gains nothing. Rejected: a payload crate (no second consumer), ui-core (scan check and batch
  need it without the UI).
- **Q2 Model.** `enum Content` of the 17 types with typed field structs; `build` (payload or field problems
  plus non-blocking notes), `read` (lenient, for a type pick, Import into the form and the scanner line) and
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
- **Q11 Scan check (slice 4, direction).** Raster (the test filler moved into `src/scan/`) plus
  `rqrr = "=0.11.0"` as a pinned product dependency in codes-core; ui-core composes paint, contrast, quiet
  zone, module size; runs after an edit settles or on demand, results never stored; `rxing` stays the dev
  second opinion. Wasm size (Proposal: at most 100 KB gzip) and CPU (at most 150 ms at version 40) are
  measured in that slice, with its ADR amendment.
- **Q12 Serial codes (slice 5, direction, `needs-customer`: Frage 507).** One series object with template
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
