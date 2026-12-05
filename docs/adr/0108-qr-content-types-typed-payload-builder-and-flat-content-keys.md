# ADR 0108: QR content types: a typed payload builder in `curvyo-codes-core`, flat content keys, `content` as the encoded truth

**Status:** Accepted for slices 1 to 3 (architect review 2026-12-04, as built on `story/qr-studio`, PR #574;
the review items of `specs/0170-qr-studio/adrs.md` "Architect review 2026-12-04" apply); the slice 4 amendment
at the end is Proposed 2026-12-04; slice 5 is decided by
[ADR 0111](0111-qr-series-one-template-with-a-data-source-and-derived-instances.md), which replaces decision 12.
Number reserved on `main` (`afb450010`). Not `needs-customer` as a
whole: no new crate, no `format_version` change, nothing leaves the machine. The contract serves every
answer of Fragen 503 (raw editing), 505 (other symbologies) and 506 (blocking); Frage 507 (serial
storage, slice 5) is a document-model question and `needs-customer`; KEPT-FIELDS is the UX notes'. Spec `specs/0170-qr-studio`, written
against its Draft specification and UX notes of 2026-12-04. Extends
[ADR 0080](0080-generated-objects-extension-trait-and-parametric-instances.md) §2 (contract additions),
[ADR 0091](0091-qr-and-barcode-codes-extension.md) §3 (what `content` means) and
[ADR 0105](0105-generator-presets-as-a-synced-per-user-library-kind.md) decision 2 (what is content).
Uses [ADR 0034](0034-extension-contract-compiled-in.md) §5 (keys and option ids are file format) and
[ADR 0033](0033-manufacturing-data-in-the-project-file.md) §3 (a missing or bad value reads as its default).

## Context

The QR kind (`curvyo-codes-core/src/qr/`) encodes one multiline `ParamKind::Text` `content` (at most
8,192 bytes) in byte mode, UTF-8, no ECI. Generator params are an opaque JSON map inside the atomic
`generated` record; `Values::read` writes every schema key and the host writes `Generated.params`
whole on each edit. A `Choice` has 2 to 8 options, drawn as a strip. `switch_kind` drops keys the
target kind lacks. A preset leaves out "every `ParamKind::Text` value" without Keep the content.
Data Matrix reuses the QR's `content()` group. The edit budget at version 40 Dot is 100 ms, 94 ms
measured. The customer's concept (2026-12-04) asks for typed content (17 types, a full vCard,
coordinates), an Encoded content preview, a raw mode, migration that keeps old codes' bytes, scan
checks and serial codes, offline and without telemetry. The UX notes add repeated entries with Add,
Remove and a cap, a Raw text state that keeps the previous type, parsers from a payload back into a
form, and a time zone of this computer that only the shell knows.

Options considered (rejected in one line each):

- **Where:** A, a module `content/` in `curvyo-codes-core` (chosen). B, a new crate for payloads:
  one consumer, CLAUDE.md §5. C, `curvyo-ui-core`: scan check and batch need it without the UI.
- **Storage:** A, flat keys in the existing params (chosen). B, one nested value per type with a
  bespoke form: rows, row problems, presets and batch column mapping all work per key today. C, a
  register beside `generated`: a format change and two writes per edit.
- **Repeated entries (phones, emails, websites, profiles, addresses):** A, one list value per part
  (chosen). B, numbered slot keys: Remove must shift later slots, a multi-key host operation, and a
  cap change renames keys.
- **Raw mode:** A, `content` is always the encoded payload, a `content_raw` flag marks Raw text (chosen).
  B, a `raw` option of `content_type`: loses the previous type the UX keeps. C, a `raw_text` backup:
  the generator cannot see the previous type.
- **Serializers and parsers:** hand-written (chosen); `url`/`idna` (UTS 46 tables in wasm), vCard,
  iCalendar or IBAN crates: each format is under 200 lines and its output rules are ours to pin.
- **Time zones:** A, the shell stores the offset of this computer's zone for the event's date;
  core does arithmetic only (chosen). B, a tz database (`chrono-tz`, `jiff`) in wasm: hundreds of
  KB. C, `TZID` without `VTIMEZONE`: not valid iCalendar. D, the zone passed in at generation:
  peers in other zones would encode other bytes.

## Decision

1. **Module.** `curvyo-codes-core/src/content/`: `mod.rs` (`Content`, `ContentType`, `build`),
   `fields.rs` (stored params to and from `Content`, the key table), `schema.rs` (one `groups()`
   function), `read.rs` (payload to fields), `uri.rs` (percent-encoding, URL, `tel:`, `mailto:`,
   `sms:`, `geo:`), `wifi.rs`, `vcard.rs`, `ical.rs` (with date and time parsing), `epc.rs` (with
   IBAN), `bip21.rs` (Bech32/Bech32m, Base58Check), `links.rs` (social, file, media, smart home,
   product). Serializers and readers take and return `Content` and know nothing of extension-core,
   so they can move to their own crate with a second consumer. Normal dependencies added:
   `sha2.workspace` and `serde_json.workspace`, both already in the crate's tree through
   document-core and extension-core; the lockfile gains nothing. Pure, no clock, randomness or I/O,
   wasm32 as today. No float formatting: amounts, coordinates and times are decimal text, validated
   and normalised as text.
2. **Typed model.** `enum Content { Text, Url, Phone, Email, Sms, Wifi, Contact, Location,
   Calendar, Payment, Crypto, Social, File, Media, Product, SmartHome, Json }` with typed field
   structs; `build(&Content) -> Result<Payload, Vec<FieldProblem>>`, `Payload { text, notes }`
   (notes are non-blocking), `FieldProblem { key, entry, id, limit }`; `read(ContentType, &str)`
   leniently (for a type pick) and `read_exact` (`build(read) == input` byte for byte). Type ids,
   file format: `text url phone email sms wifi contact location calendar payment crypto social file
   media product smart_home json`; a slice offers only the types it built.
3. **Keys.** `content` keeps its key and is **the encoded payload in every state**. `content_raw`
   (Switch, default **on**, `initial` off): on is Raw text, whose form is `content` itself, so every
   existing code and every code that comes back from another symbology is Raw text with its bytes.
   `content_type` (Choice, default `text`, `initial` `url` with `url_address` = `https://example.com`,
   so a new code has today's bytes) stays while Raw text is on: the previous type. Field keys
   `<type id>_<field>`, grammar `a-z0-9_`, at most 32 characters, each type its own, so a type switch
   loses nothing. Every key is written as today (about 70 keys, about 2 KB, against tens of KB of
   outlines); leaving defaults out was rejected because a preset with content must then overwrite
   absent keys too (ADR 0105 Apply keeps the target's value for a content key the preset lacks).
   `instance_switch::carried` starts a `Param.content` parameter the source kind lacks at its
   `default`, not its `initial`, so a code back from Data Matrix is Raw text, not the new-code URL.
4. **When `content` changes** (all inside the generator, from `Edit::Param(k)`):
   - `k` a field of the active type: `content_raw` off, `content := build(fields)`.
   - `k = content_type`: `content_raw` off; a form never filled on this code takes what the new
     type's lenient `read` finds in `content` (the UX crossing rules, without knowing the previous
     type), then `content := build(fields)`.
   - `k = content` (Edit raw, Frage 503): the active type keeps the typed bytes only when
     `read_exact` reads them; otherwise `content_raw` turns on with the type and fields kept. The
     spec's C (a confirm when leaving Edit raw) and the UX notes' A (no confirm) differ only in the
     shell; B is the same rule without the switch.
   - Any other edit or generation (style, scale, draft, regeneration, preset without content, open)
     encodes the stored `content` as is: a code's bytes change only on a content edit, and a newer
     serializer never changes a stored code.
   - A build or read that fails refuses: `parts: []`, the host keeps the stored parts (ADR 0091 §3),
     `content` keeps its last valid payload, fields are written as typed, and a `Warning` names the
     row (`param`) and, in a list, the entry numbers (`pieces`). A note (no `https`, no country
     code, error correction not M for a payment, invalid JSON) is a `Warning` with `param` while
     parts are drawn; `instance_warnings::is_row_problem` shows it under its row too. Invariant,
     tested: `content` is the byte string of the stored symbol. What refuses is Frage 506 (default
     A: empty required field, over capacity, a character the format cannot carry, a failed checksum).
   - KEPT-FIELDS default A keeps every type's fields; B (drop the Wi-Fi password and the payment
     and crypto fields of a type that is not active) is one rule in the same generator.
5. **Contract additions (extension-core, additive, `CHANGELOG.md`).**
   - `Choice` takes up to 24 options; `ChoiceOption` gains `detail` and `group` (caption), both
     optional; the shell draws more than 8, or any grouped list, as a pick list.
   - `ParamKind::Text { multiline, input: TextInput }`, `TextInput` = `Plain | Url | Email | Phone |
     Decimal | Date | Time | Secret`: a keyboard, mask and parsing hint; the stored value is text.
     Date and time parsing (`24.12.2026`, `5pm`) is the generator's: it writes the ISO text back.
   - `ParamKind::Entries { kinds: &[ChoiceOption], fields: &[EntryField], max: u8 }`,
     `EntryField { key, label, input }`, `ParamValue::Entries(Vec<Entry>)`, stored
     `{"entries": [{"type": "work", "number": "..."}]}` (`type` reserved; empty `kinds` writes no
     `type`). `accept` drops empty entries, caps at `max`, cuts each text at 8,192 bytes. Add is
     view state; a commit or a Remove writes the whole list, one step.
   - `Param.editable_when: Option<ShownWhen>`: read-only with Copy while it fails (Encoded content).
   - `Param.content: bool`: the maker's content; out of a preset without Keep the content (every
     existing Text is marked, so ADR 0105's behaviour is unchanged), never quoted in a notice or a
     history label, a column target of a batch (slice 5).
   - A derived text (Display name, Ends) is `Generated.automatic` for a Text stored empty, drawn
     muted as today; More fields folds by the shell's label rule, as Advanced does (no contract item).
6. **No `format_version` change.** The keys are additive inside opaque params and every build
   encodes `content`. **Known loss:** a build without the type (older, or before the slice that
   added it) shows the code as its plain Content with the right bytes and look, and **its next edit
   of that code drops the type and fields** (it writes only the keys it knows; Undo in that build
   restores; also live in a workspace room with mixed builds); the newer build then shows Raw text.
   Precedent: ADR 0092 (an older build drops the font asset). A bump (96 is next free on `main`)
   would make every older build refuse every file with a 0170 code. An unknown `content_type` id
   (a newer build's type) makes the code Raw text with its bytes (spec S6); an unknown entry `type`
   reads as the part's first kind.
   > **Note 2026-12-04 (slices 4 and 5 join PR #574).** Slice 5 bumps `format_version` (ADR 0111
   > decision 16) in the same PR as slices 1 to 3, and the container stamps the current number on every
   > save, so no released build will hold typed QR codes without the bump: after the merge **every file
   > saved by the new build is refused by older builds**, and the known loss above holds only between
   > branch builds. Spec S9 and Q7 take this wording (`specs/0170-qr-studio/adrs.md` item 19).
7. **Serializers.** The payload rules are the spec's criteria 2 to 6, 13 to 31 and 35 to 47; the
   implementer verifies each cited document (RFC 3966, 5724, 5870, 6068, 2426, 6350, 5545, EPC069-12,
   BIP-21/173/350, GS1 General Specifications) and names its version in the module doc. Decided here:
   - **vCard 4.0 forms (Frage 504):** `VERSION` directly after `BEGIN`; `TEL;TYPE=cell:<text>` (RFC
     6350 §6.4.1 keeps a text value valid), `TYPE` values in each RFC's case (3.0 upper, 4.0 lower);
     `PHOTO;VALUE=uri:` (3.0) and `PHOTO:` (4.0); no `CHARSET`; CRLF; folded at 75 octets, never
     inside a UTF-8 sequence, unfolded by every reader we test (RFC SHOULD, Proposal).
   - **Calendar:** core does dates and offsets only, no tz database. `calendar_zone` stores `utc`,
     `floating` or an IANA name; for a named zone (this computer's included) the shell writes
     `calendar_start_offset` and `calendar_end_offset` (`+01:00`) from `Intl` for the event's dates
     in the same commit as a start, end or zone edit (a new session call `set_generated_values`:
     several keys, one step, beside `set_generated_value`; its first key is the one the maker
     edited and is the `Edit::Param` the generator sees), so DST is the shell's and every peer
     encodes the same bytes. UID and DTSTAMP as criterion 37 (FNV-1a 64 hex over the event lines; DTSTAMP =
     the start in UTC, all day and floating at `T000000Z`), confirmed: RFC 5545 requires both, core
     has no clock, and a host-written stamp would change the bytes at every type pick.
   - **EPC:** IBAN mod-97 and the SEPA country length table, amounts as decimal text, LF separators,
     no trailing separator, 331 bytes at most; the object's error correction is never changed by the
     type (S7), a level other than M is a note.
   - **Wi-Fi:** `T:SAE` (criterion 13) stays behind the demo check's device test; if a phone in the
     test cannot join, WPA3-only falls back to `T:WPA` (one constant).
   - **Numbers** (coordinates, amounts, satoshi-precision BTC) are parsed and written as decimal text,
     never through `f64`, so native and wasm write the same bytes.
8. **Readers.** `read` per type, lenient, for a type pick and the scanner line of Raw text (ui-core
   calls it and words the line); `read_exact` for an Edit raw commit. A type without a reader yet
   reads nothing (a fresh form; Raw text on an Edit raw commit), so readers can land type by type.
9. **Privacy.** Field values live only in the document's generated record and travel where the
   document goes (save, recovery copy, a workspace room the maker joined, a share): never into
   logs, notices, history labels, the library index, presets without Keep the content, or the
   clipboard without Copy. No telemetry, no network when creating; the scanner line never opens a
   link. The Wi-Fi password is plain text in the document like every field (masked in the panel);
   no secret store.
10. **Budgets.** Building or reading an 8 KiB payload takes at most 1 ms (release, thread CPU time,
    a codes-core test); the version-40 edit budget of ADR 0091 §10 (100 ms) stays.
11. **Slice 4 (scan check), direction.** Codes-core `scan/` gets the scanline filler of
    `tests/support/` and decodes with `rqrr = "=0.11.0"`, now a product dependency (the report names
    decoder, version and pixels per module); ui-core composes fills, background, contrast, quiet zone
    and module size; it runs after an edit settles or on demand, never in the keystroke path;
    results are run-time only, never stored; `rxing` stays the second, dev-only decoder for
    false-positive and false-negative tests. The slice measures wasm size (Proposal: at most 100 KB
    gzip more) and thread CPU (at most 150 ms at version 40).
12. **Slice 5 (serial codes), direction; its own ADR with a `format_version` bump (Frage 507,
    `needs-customer`, default A).** One series object holds the template (a code's params whose fields
    hold `{column}`, `{serial}`) and its data source (a counter or the table text) once; instance
    payloads and geometry are derived on demand, for the view of the visible instances, an export or
    a job, row by row and never all at once; the bump makes an older build refuse the file instead of
    showing one code. CSV/TSV in codes-core `batch/table.rs`, hand-written RFC 4180 (delimiter from
    the first line, UTF-8, BOM stripped, other encodings refused with the byte offset); the platform
    reads the file; cells are text, never evaluated; a CSV that Curvyo writes prefixes cells starting
    with `= + - @`, tab or CR with `'`. Caps as criteria 62 and 63 (10,000 rows, 5 MB). A preflight
    builds and encodes every row without styling, in chunks the session schedules; an encode cache
    keyed by payload and style (criterion 70) lives in the session, never in a core crate.

## Consequences

- No new crate and no new lockfile entry in slices 1 to 3; extension-core gains the items of
  decision 5, so every `Param` literal sets `editable_when` and `content` and every `ChoiceOption`
  `detail` and `group` (through the row helpers); ui-core and the Generator block learn the
  Entries row, the pick list, the input hints and the read-only row.
- A switch from QR to another symbology drops the type and fields (ADR 0092 §2, Undo restores); the
  bytes cross where the target has `content`, and back on QR the code is Raw text
  (Frage 505 default A). Data Matrix keeps today's plain content row.
- Older builds drop type and fields on their next edit of a code (decision 6).
- A thumbnail or export draws the code, which carries the payload by nature.
- Debt: serializers and readers live in codes-core until a second consumer (NFC, variable text).
- Tests: goldens in `curvyo-codes-core/tests/fixtures/content/<type>/` (at least one valid and
  several invalid vectors per type, the BIP-173/350, IBAN and RFC 6068 examples); a decoder round
  trip per type through the styled output; `proptest` (already a workspace dev-dependency) for
  `read_exact(build(x))`, escape and unescape of Wi-Fi and vCard, folding that never splits UTF-8
  and unfolds to the input, and determinism; migration: a 0144 record opens as Raw text with the
  same bytes, a style edit keeps `content` and parts, a record stripped of the new keys (an older
  build) keeps its bytes; presets leave out every `content` param.

## Amendment 2026-12-04: slice 4, scan checks (criteria 51 to 60)

**Status:** Proposed 2026-12-04 (architect). Replaces decision 11. No `format_version` change: nothing of
the checks is stored. Everything marked **(Proposal)** is vetoable at the demo.

Options for where the decoder runs (rejected in one line each): **A**, `rqrr` compiled into the one editor
wasm and run in a worker (chosen); **B**, a Cargo feature: one wasm ships, so a feature saves nothing and
is a speculative flag (CLAUDE.md §5); **C**, a second, lazily loaded scan wasm: a second build artifact,
`wasm-bindgen` run and size row for an estimated 30 to 60 KB gzip; only the fallback of A1 below;
**D**, test-only (`rxing`/`rqrr` as dev-dependencies, as today): criterion 52 asks for the decoder in
the product.

**A1. Dependency.** `curvyo-codes-core`: the `rqrr` dev entry goes, `rqrr = { version = "=0.11.0",
default-features = false }` becomes a normal dependency (default features off drops `image`). Its tree
(correcting ADR 0091 §7, "no dependencies"): `g2p` 1.2.2, `g2poly` 1.2.2 (`MIT/Apache-2.0`), the
proc-macro `g2gen` 1.2.2 (build host only, not in the wasm) and `lru` 0.18.5 (`MIT`) with `hashbrown`
0.17.1 and `foldhash`, both already in the editor's tree; `rqrr` itself is `(MIT OR Apache-2.0) AND ISC`.
Every licence is on the `deny.toml` allow-list; task 4.1 runs `cargo deny check` (licenses, bans,
advisories, sources), `cargo tree -e normal -p curvyo-codes-core` and `cargo build -p curvyo-codes-core
--target wasm32-unknown-unknown`, and the PR text names each crate, licence and reason. No `getrandom`,
clock, thread or I/O enters the tree; `rxing` stays dev-only (the second opinion of `0144` criterion 4).

**A2. Wasm size: method and budget.** The size is the release `curvyo_editor_wasm_bg.wasm` built by
`frontend/scripts/build-wasm.sh`, measured as `gzip -9 -c <wasm> | wc -c`, exactly as the `wasm size`
workflow does. Task 4.1 measures it on the branch before and after the `Cargo.toml` change (same
toolchain, one after the other) and writes both numbers here and in the PR text; the PR's `wasm size` job
shows the delta against the newest `main` row of `metrics/wasm-size` and `wasm size (record)` appends the
row after the merge. That job **never fails on size**: the budget is a reviewed number. Budget
**(Proposal)**: at most **100 KB gzip** added; **raised to 150 KB gzip on 2026-12-04 (lead)**, see the measured numbers below. Over budget, the builder
stops and reports; the lead reopens the budget with the customer or the slice takes option C (then the
scan wasm gets its own row in `wasm_size_report.py`). No feature flag either way.

**Measured 2026-12-04 (slice 4 as built):** before 11,879,841 bytes gzip; with only the `rqrr` call linked 11,969,353
(+89,512, 87.4 KiB); with the whole slice 12,013,173 (**+133,332, 130.2 KiB**). Over the proposed 100 KB, accepted by
the lead with the budget raised to **150 KB gzip**: `rqrr` alone is 87 KiB (the estimate of 30 to 60 KB for option C was
too low) and the cost is 1.1 % of the editor wasm; no second lazy wasm, no feature flag.

**A3. Where it runs.** Pure functions in codes-core `src/scan/`, exported by `curvyo-editor-wasm` as one
call that takes a request and returns a report (JSON, like `trace_job`). The decoder test runs **only on
Run decoder test**, in a new `frontend/src/workers/scanWorker.ts` that instantiates the same compiled
module the page posts (the pattern of `traceWorker.ts`), created on the first run; a newer request
terminates and restarts it (a synchronous wasm call cannot be interrupted). The static checks (A6) are
cheap and computed in ui-core with the panel view on the main thread, never in the keystroke path (after
the edit commits). Nothing leaves the page: request and decoded bytes travel by `postMessage` inside the
app (S1); no check writes to the document, the history or a log.

**A4. Raster pipeline** (`scan/raster.rs`, `scan/conditions.rs`, `scan/decode.rs`), one fixed order, each
step a pure, deterministic function (same input, same bytes, native and wasm):
1. **Scene** (ui-core builds it from the generated record and the document): the parts in paint order as
   frame-local closed paths (Background part, modules, Finder part; a `job: false` part is painted, as it
   is on the canvas), each with its ink: a solid sRGB colour or the object's gradient as
   `document-core`'s `PlacedGradient` (evaluated per pixel centre with `colour_at`); under all of it the
   **document background** (`document_background.rs`; none reads as white and the statement says so); the
   module size in mm; the symbol width in modules; the `quiet_zone` in modules. The window is the symbol
   plus its quiet zone plus 2 modules, so a quiet zone of 0 is tested against the document background.
2. **Geometry conditions** on the flattened points before rasterising: rotation (any angle) and
   perspective tilt (a fixed projective map of the tilt angle about the horizontal axis), both through
   `libm` (`sin`, `cos`, `tan`), never `f64::sin`.
3. **Raster** at **10 pixels per module**: the filler of `tests/support/mod.rs` moved to `src/`
   (non-zero rule, cubics flattened at 12 steps, pixel centres, `+ - * /` only); each pixel takes the
   colour of the topmost layer covering its centre; colour to grey = WCAG relative luminance Y of the
   linearised sRGB colour, written as the 8-bit sRGB-encoded value of Y (`libm::pow`, rounded half up).
   Up to version 40 that is at most 1,890 x 1,890 pixels (3.6 MB of grey).
4. **Raster conditions**, in this order: module growth (dilation of the ink by the growth share of half a
   module, a disc of whole pixels; negative values erode); blur (three box passes of radius r, integer
   sums, rounded half up); contrast loss (`g' = 128 + (g - 128) * (100 - loss) / 100`, integer);
   downsampling (integer box average to 1 to 9 pixels per module); noise (uniform integer offsets of
   +-amplitude, clamped to 0..255, from PCG32 as `docs/guides/pcg32.md`, seed 1 widened to `u64`, one
   draw per pixel in row order; a copy in `scan/noise.rs`, checked against the
   repository's `tests/fixtures/tiling/pcg32.json`; the two copies go to `docs/technical-debt.md`). Limits
   **(Proposal)**: blur 0 to 10 px, rotation -180 to 180 degrees, tilt 0 to 60 degrees, noise 0 to 64,
   contrast loss 0 to 90 %, module growth -40 to +40 %, downsampling 1 to 10 px per module.
5. **Decode** with `rqrr`: `PreparedImage::prepare_from_greyscale`, the first grid, `decode_to` a byte
   buffer. **Passed** when the bytes equal `content` exactly; **Failed** for no grid, a decode error or
   other bytes. The report names `rqrr 0.11.0` (a constant beside the pinned version, tested equal to the
   `Cargo.lock` entry), the pixels per module and the conditions. Known false negative: an outer circle
   finder (ADR 0091 §7), listed in the Why line when that finder is chosen.

**A5. Three statements, never one verdict** (ui-core `code_checks.rs`). `CheckState` = `NotRun | Passed |
Warning | Failed | NotAvailable`; `Statement { state, why: Vec<WhyLine> }`, `WhyLine` an id plus its
numbers (ui-core words them; no value of the content is quoted, S1, S5):
- **Encoding valid:** the generator's last result for the stored params: Failed when it refused (`parts:
  []`, ADR 0091 §3), Warning when it gave notes (ADR 0108 decision 4), else Passed. Never Not run.
- **Decoder test:** Not run until pressed; the last report while its request equals the current one
  (compared in full, A7); after any change "Not run (the code changed since the last test)".
- **Fit for the chosen manufacturing:** A6's module size and CNC rule; Not available off a CNC page.
- The fixed note of criterion 51 is a constant line, always shown.

**A6. Static checks** (the numbers are constants, never options; rules of thumb, stated in the Why lines):
- **Quiet zone** (criterion 54): the `quiet_zone` value in modules (it is what the Background part and an
  inverted code draw); below 4 a warning, 0 a failure. Without a Background part and not inverted, the Why
  line adds "The quiet zone depends on what is around the code"; other objects inside it are not checked.
- **Contrast** (criterion 55): WCAG contrast ratio of every painted part (modules, Finder part) against
  its ground (the Background part, else the document background, else white, said so); a gradient at its
  worst module, sampling `colour_at` at every dark module centre; below 3 : 1 failed, below 4.5 : 1 a
  warning; light ink on a darker ground adds the info "Not every scanner reads inverted codes".
- **Module size** (criterion 56): `module_size` in mm, below 0.25 mm a warning, below 0.15 mm a failure,
  with "small modules need a sharp process; test on the real material"; no scan distance.
- **Logo** (criterion 57): the cleared modules' share of the level's budget (`clear_area::budget`, ADR
  0091 §5); above half of it a warning "High error correction does not guarantee a read". Module and
  finder styles have no rule of their own: the decoder test reads the real rendering.
- **CNC** (criterion 58): the tool is that of the CNC operations the code runs with (its nearest
  membership); several, the largest diameter; none, Not available "Assign the code to an operation".
  The smallest feature is an analytic estimate per module shape from `module_size` and `module_fill`
  (`scan/features.rs`: the narrowest dark part and the narrowest light gap, for example a Dot's gap is
  `module x (1 - fill)`), so the statement says "estimated"; a feature narrower than the tool diameter
  failed, within 1.2 times a warning. Laser, plotter and embroidery pages: Not available, "No minimum
  size is stored for this material or machine" (a minimum-size field is a new story, CLAUDE.md §3).

**A7. Data shapes and session state.** codes-core: `ScanScene` (A4.1, `Serialize`/`Deserialize`),
`Conditions` (seven integers, all 0 = none), `DecoderReport { decoder, pixels_per_module, conditions,
outcome: Match | Other { bytes } | Nothing }`, `FeatureSizes { dark_mm, light_mm }`, `contrast_ratio`.
ui-core: `CodeChecks { encoding, decoder, manufacturing: Statement }` from the record, the scene and the
last report. Session: one last report per selected code with the request it answered; it lives only in
the session (never in the document, the history, a preset, a recovery copy or the room), is dropped on
deselect, and reads "Not run" after a reopen. The decoded bytes are shown only in the Checks group.

**A8. Budgets** (thread CPU, release, `curvyo-editor-wasm/tests/cpu_time/`): one decoder test of a
version-40 code, Dot Separate, Background on, no condition **at most 150 ms**; the same with every
condition at its maximum **at most 400 ms** **(Proposal)**; the static checks of a version-40 code with a
gradient **at most 5 ms**. A version-10 test in codes-core is the fast regression guard.

**A9. Tests** (criterion 59). `curvyo-codes-core/tests/scan_decode.rs` and `scan_conditions.rs` (in
`tests/all.rs`): the 12 must-pass and 12 must-fail scenes as files in `tests/fixtures/scan/` (params plus
conditions plus expected outcome), the outer circle finder as the recorded false negative,
`false_positive/` and `false_negative/` folders that grow as cases appear; each condition at fixed values
gives a raster whose SHA-256 is a golden (native, and the `wasm32` determinism run of the crate); the
`Cargo.lock` version test. ui-core `codes_checks_0170.rs`: every threshold on both sides, gradient worst
module, document background, Not available per page kind, no wording with "guaranteed", "scans
everywhere" or "100 %", no check changes the record. The offline test of criterion 11 runs the checks.

**A10. Notes on decisions 11 and 12.** The encode cache and every derived instance are owned by the
session (a cache type may live in ui-core, as `PatternCache` does); "never in a core crate" in decision 12
means never in document-core or the file. Decision 12 is replaced by ADR 0111.
