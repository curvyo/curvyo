# ADR 0108: QR content types: a typed payload builder in `curvyo-codes-core`, flat content keys, `content` as the encoded truth

**Status:** Proposed 2026-12-04 (architect); number to be reserved on `main`. Not `needs-customer` as a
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
