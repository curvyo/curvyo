# Plan for the QR studio (typed QR content, scan checks, serial codes)

Written 2026-12-04 against `specification.md`, `adrs.md`, `ux-notes.md` (final revision, read after the UX
engineer's last edit) and ADR 0108 (Proposed), on `main` at `a36c89eab` (`CURRENT_FORMAT_VERSION` 95, next free
96). One PR per slice, each branched from `main` after the one before is merged: `story/qr-studio-types` (slice 1),
`story/qr-studio-wifi-contact-location` (2), `story/qr-studio-more-types` (3), `story/qr-studio-scan-checks`
(4), `story/qr-studio-serial` (5). Invisible plumbing is commits of the slice that first needs it, never its own
PR. Slices 1 and 2 are Ready; **slices 3 to 5 are provisional** until their ADR amendment (3, 4) or own ADR
(5, Frage 507) and their Ready status exist: they are planned now so the order is visible and are re-read then.
Sizes: S under half a day, M about a day, L two or more days (a task over L is split before it starts). Every
task is test first: the failing test (golden, property, migration, budget) is committed with or before the code.

## Affected crates/modules

- `curvyo-extension-core`: the contract additions of ADR 0108 decision 5 (`param.rs`, `extension.rs`,
  `CHANGELOG.md`).
- `curvyo-codes-core`: new module `src/content/` (`mod.rs`, `fields.rs`, `schema.rs`, `read.rs`, `uri.rs`,
  `wifi.rs`, `vcard.rs`, `ical.rs`, `epc.rs`, `bip21.rs`, `links.rs`), `src/qr/{mod,schema}.rs`, `src/rows.rs`
  (row helpers set the new `Param` fields); slice 4 `src/scan/`, slice 5 `src/batch/`. Tests are new files in
  `curvyo-codes-core/tests/`, each listed in its `tests/all.rs` (the guard `every_test_file_is_in_a_test_binary`
  fails otherwise).
- **Dependencies, each added by the task that first needs it** (CLAUDE.md §5; ADR 0108 decision 1 names `sha2`
  and `serde_json`, both already in the tree so the lockfile gains nothing): slices 1 and 2 change no
  `Cargo.toml`; task 3.3 adds `sha2.workspace` (Base58Check); task 3.4 moves `serde_json.workspace` from
  dev to normal (JSON validate and Compact; first file `content/links.rs`); task 4.1 removes the `rqrr` dev
  entry and adds `rqrr = "=0.11.0"` as a normal dependency. Each such task runs `cargo tree -e normal -p
  curvyo-codes-core`, `cargo deny check` and `cargo build -p curvyo-codes-core --target
  wasm32-unknown-unknown`, and names the licence and reason in the PR text.
- `curvyo-ui-core`: `preset_values.rs`, `preset_record.rs`, `instance_switch.rs`, `instance_view.rs`,
  `instance_value.rs` (`change_values` is the base of `set_generated_values`), `instance_warnings.rs`,
  `instance_notice.rs`; slice 4 the check composition; slice 5 the series record and layout. New test files go
  into `curvyo-ui-core/tests/all.rs` as well (same guard).
- `curvyo-generators-core`, `curvyo-laser-core` (`test_param.rs`, `manifest.rs`): only the mechanical `Param`
  literal updates; `curvyo-generators-core/tests/fixtures/generator_schemas.txt` regenerates (it prints
  `Param` with `{:?}`, so every kind's rows gain the new fields; the diff is reviewed as "new fields only").
- `curvyo-editor-wasm`: `session/generators/panel.rs`, `wasm_generators.rs` (`set_generated_values`),
  `tests/codes_cpu_time.rs`, `tests/codes_session.rs` (new files listed in `tests/all.rs`).
- `curvyo-document-core`: slice 5 only (`document.rs` `CURRENT_FORMAT_VERSION` 96, series record, codec).
- `frontend`: `src/components/InlinePickList.tsx`, `src/components/panel/GeneratorBlock.tsx` (rows) and new
  small files beside it (Entries row, Encoded content block, label-inside text field), `src/lib/` for the pure
  logic, tests as `frontend/tests/*.test.ts` (node test runner, the repo's convention).
- **`useSliderWheel` rule (Proposal, lead may veto):** every new slider or value field uses
  `src/hooks/useSliderWheel.ts` and its test asserts the hook is attached. In slices 1 to 3 the Latitude,
  Longitude and Amount rows are **text fields with the label-inside NumberField anatomy** (`TextInput::Decimal`,
  stored as decimal text, right-aligned, unit inside), **not** `ValueField`s: the wheel must not change a
  coordinate or an amount by accident and the stored value is text; so slices 1 to 3 add no slider or value
  field. If the lead prefers `ValueField`, those rows take the hook and the tests assert it. Slice 4 (blur,
  rotation, tilt, noise, contrast loss, module growth) and slice 5 (Start, End, Step, Digits, Columns, Rows,
  Pitch) add real value fields and use the hook.
- Docs: spec status, ADR 0108 (Accepted per slice), ADR 0091/0105 dated notes (already drafted),
  `docs/adr/index.md`, `docs/design-system.md` (the draft row "QR content types (`0170`, draft)" becomes final per
  slice), `specs/README.md`, `docs/requirements.md` (R-EDIT row, the PO's), `docs/technical-debt.md`.

## Decisions fixed here (all Proposal)

- **Contract first.** All ADR 0108 contract additions land in slice 1 (tasks 1.1 to 1.3), in ADR order, before
  any type code, as the brief asks. `Entries` and `set_generated_values` have no UI consumer until slice 2, so
  in slice 1 they are covered by unit and session tests only (CLAUDE.md §5 "no speculative flags" is met by
  their named consumers: vCard rows and the Location paste in slice 2; the lead may move 1.2 and 1.3 to slice 2).
- **`enum Content` grows by the types a slice builds** (five in slice 1, then Wi-Fi, Contact, Location, then
  nine), so there is no dead variant; the picker lists only built types (ADR 0108 decision 2).
- **Key names are file format** (ADR 0034 §5, ADR 0108 decision 3): `content`, `content_raw`, `content_type`,
  `<type id>_<field>`, for example `url_address`, `phone_number`, `email_to`, `email_cc`, `email_bcc`,
  `email_subject`, `email_body`, `sms_number`, `sms_message`, `text_text`. The table is written in
  `content/fields.rs` in task 1.5; **the architect confirms it before slice 1 merges**.
- **Golden layout** `curvyo-codes-core/tests/fixtures/content/<type id>/{valid,invalid}/<name>.in` (stored keys,
  one `key=value` per line, entry lists as JSON) with `<name>.payload` (exact bytes, CRLF kept) for a valid
  vector and `<name>.problem` (field key, entry number, problem id) for an invalid one; one generic test walks
  every folder, so a new vector is a new file.
- **Wiring stays thin:** decisions live in codes-core or ui-core and are tested there; the frontend holds view
  state only (open lists, Show, Edit raw draft). **The gate runs once per slice** into a file (`gate-0170-<n>.txt`,
  not committed); during work only the affected crates.

## Contract additions (ADR 0108 decision 5), in ADR order, all slice 1

| Item | Task |
|---|---|
| `Choice` up to 24 options, `ChoiceOption.detail` and `.group`, pick list above 8 or when grouped | 1.1 |
| `ParamKind::Text { multiline, input: TextInput }` (`Plain Url Email Phone Decimal Date Time Secret`) | 1.1 |
| `Param.editable_when` (read-only row with Copy: Encoded content, Crypto Network, Payment Format) | 1.1 |
| `Param.content` (presets, notices, history, batch mapping) | 1.1, 1.4 |
| `ParamKind::Entries`, `ParamValue::Entries`, `EntryField` (the list kind) | 1.2 |
| `set_generated_values` (several keys, one step, the first key is the `Edit::Param`) | 1.3 |

## Slice 1: typed content for Text, URL, Phone, Email, SMS (criteria 1 to 12, 11a to 11c)

**Demo script (criterion 12).** 1. Place a QR code from the Generators bar: it is type URL with
`https://example.com`. 2. Pick Email; fill To, Subject and Body with an umlaut; open Encoded content and read it;
press Copy. 3. Scan the code with your own phone. **Report: does the draft open with the right text?** 4. Turn on
Edit raw and type a text that is no email: the code becomes Raw text; press Ctrl+Z: the form is back. 5. Open a
file saved before this story. **Report: is the code unchanged (look and scan)?** 6. On an old code holding a URL
press "Use the URL type" and report whether the code looks the same.

- [x] 1.1 **Contract A** (S; enables criteria 1, 3 to 6, 7, S9): `ChoiceOption.detail` and `group`, up to 24
  options (the "at most 8" doc comment and `accept`), `TextInput` on `ParamKind::Text`, `Param.editable_when`,
  `Param.content`; every `Param` literal gets the new fields through the row helpers (`rows.rs`, generators-core
  `schema.rs` and `fields/*`, `path_box/schema.rs`, laser-core `test_param.rs`, the literals in document-core
  `instance_value.rs` and `pattern_model.rs` if they are extension `Param`s); `CHANGELOG.md`; the schema snapshot
  regenerated with `UPDATE_GOLDENS=1`. Tests first: `param.rs` unit tests (24 options accepted, 25 refused,
  serde of detail and group, `editable_when` holds, `TextInput` stored as text). Files:
  `curvyo-extension-core/src/param.rs`, `CHANGELOG.md`, the literal sites, `generator_schemas.txt`.
- [x] 1.2 **Contract B, Entries** (M; enables criteria 16, 22): `ParamKind::Entries { kinds, fields, max }`,
  `EntryField`, `ParamValue::Entries(Vec<Entry>)`, stored `{"entries": [{"type": "work", "number": "..."}]}`,
  `accept` (empty entries dropped, capped at `max`, each text cut at 8,192 bytes, an unknown `type` reads as the
  first kind), `to_stored`/`from_stored`, `Values::read` in codes-core, `instance_view.rs` row and
  `value_from_json`, `preset_values.rs`, `CHANGELOG.md`, the snapshot. Tests first: unit tests and `proptest`
  (store, read, store is stable; cap; unknown type), a preset test (an Entries param with `content: true`
  leaves the preset without Keep). Files: `param.rs`, `curvyo-codes-core/src/values.rs`,
  `curvyo-ui-core/src/instance_view.rs`.
- [x] 1.3 **`set_generated_values`** (M; enables criterion 29, S5): a ui-core function beside `change_values`
  that writes several keys in one commit with the first key as the `Edit::Param`;
  `Session::set_generated_values` in `session/generators/panel.rs`, its binding in `wasm_generators.rs`. Tests
  first (`curvyo-editor-wasm/tests/codes_session.rs`): one undo step, redo, a refused build writes the fields as
  typed and keeps the last parts, the history label names the first key's label and never a value.
- [x] 1.4 **Presets by `Param.content`** (S; mechanism of 11b): `curvyo-ui-core/src/preset_values.rs` leaves out
  every `Param.content` instead of every Text (the `is_text` test at its line 15); every existing Text is
  marked `content: true`, so every existing preset test passes unchanged. Test: a non-Text content param.
- [x] 1.5 **The content module for five types** (L; criteria 2 to 6, 11, 11a, S6, S9): `content/{mod,fields,uri}.rs`
  and the five builders, the key table; `build` (payload or `FieldProblem`s with `key`, `entry`, `id`, `limit`,
  plus notes), percent-encoding and hand-written Punycode (no `url` or `idna` crate), URL rules (scheme required,
  `javascript:` `data:` `vbscript:` `file:` warnings, http warning, spaces to `%20`, IDN host to ASCII), phone
  cleaning, email (`cc`, `bcc`, `subject`, `body`, `%0D%0A`, syntactic check), SMS (`sms:<n>?body=`, 160-character
  info). Tests first: goldens `tests/fixtures/content/{text,url,phone,email,sms}/` (at least one valid and three
  invalid vectors each; umlauts, an emoji, CJK, line breaks, an empty optional field, exact capacity and one byte
  over, the RFC 6068 examples), **every valid vector rendered through the QR output and read back by the
  independent decoder (`rqrr`, still a dev dependency, through `tests/decoder.rs` and `tests/support`) and
  compared byte for byte (criterion 11)**, `proptest` on determinism and on percent-encoding. Files:
  `tests/content_goldens.rs`, `tests/content_props.rs`, `tests/content_decoder.rs`, all in `tests/all.rs`.
- [x] 1.6 **Readers** (M; criteria 7, 8, S6): `content/read.rs` `read` (lenient: the crossing rules of UX 4.1, the
  scanner line of Raw text) and `read_exact` (`build(read(x)) == x`) for the five types; the URL suggestion rule
  (offered only when the URL type reproduces the same bytes). Tests first: `proptest` `read_exact(build(x))`,
  the crossing cases, the suggestion cases. File `tests/content_read.rs`.
- [x] 1.7 **Generation rules** (L; criteria 1, 3, 7 to 9, 11c, S5 to S7, S9): `qr/schema.rs` (keys `content_raw`
  default on, `content_type` default `text` with `initial` `url`, `url_address` `initial`
  `https://example.com`, the Content group order of UX 1), `qr/mod.rs` (ADR decision 4: an edit of
  `content_type` or an active field rebuilds, an edit of `content` stays in the type only when `read_exact` reads
  it else Raw text, any other edit encodes the stored `content`; a failed build refuses with `parts: []` and a
  `Warning` naming the row; notes are `Warning`s with `param` while parts are drawn; invariant "content is the
  byte string of the stored symbol"). Tests first: **migration tests with byte-identical SVG goldens**: a record
  without the new keys, one per existing 0144 golden (`qr_v1_square_merged`, `qr_dot_separate`,
  `qr_inverted_merged`, `qr_v3_rounded_logo_circle_h`, `qr_background_finder`), generates the identical SVG, opens
  as Raw text, keeps `content` and parts on a style edit, a record stripped of the new keys keeps its bytes; the
  new code (`initial` URL) has today's default geometry; a preset without content leaves `content`; the last
  valid payload is kept on error; a type switch keeps every style parameter (S7). File
  `tests/content_generation.rs`.
- [x] 1.8 **Symbology switch** (S; criterion 1, S6, Frage 505 A): `curvyo-ui-core/src/instance_switch.rs`
  `carried` starts a `Param.content` parameter the source kind lacks at `default` (not `initial`), so a code back
  from Data Matrix is Raw text with its bytes; test in `curvyo-ui-core/tests/codes_instance.rs` (QR URL to Data
  Matrix and back; 1D to QR; Data Matrix and 1D keep today's plain content row).
- [x] 1.9 **Shell sentences, notes and labels** (M; criteria 9, 10, 11c, S3, S5): ui-core words the field problems
  and notes (`instance_warnings.rs`, the sentences of UX 3.3 and 5, never content), the tier follows
  `is_row_problem(warning, drew_nothing)`, the undo step name "QR code: <field label>" from the changed key (check
  how the commit label is formed in `instance_value.rs` first), the scanner line per type and for Raw text
  (calls `read`), notices never quote content. Tests first, file `curvyo-ui-core/tests/codes_content_0170.rs`
  (in `tests/all.rs`): one sentence per problem id, errors outrank warnings per field, the label holds no value
  for a 10 KB value, no "will" or "guaranteed" in any scanner line, undo and redo of a field edit and of a type
  switch.
- [x] 1.10 **Session** (S; S5, S8): `curvyo-editor-wasm/tests/codes_session.rs`: type switch, field edit, Edit raw
  commit that reads back and one that does not (Raw text, Undo restores type and fields), save and reopen
  restore type, fields, raw state and all style parameters, a pending code keeps its type and fields (`0151` 4.5).
- [x] 1.11 **Budgets and purity** (S; criteria 11, S1, S8): `curvyo-editor-wasm/tests/codes_cpu_time.rs` gets the
  1 000-byte regeneration at most 100 ms (thread CPU, release) and the version 40 edit at most its 94 ms plus
  1 ms; a codes-core test builds and reads an 8 KiB payload at most 1 ms; `tests/content_pure.rs` scans
  `src/content/**` for `std::net`, `std::fs`, `std::time`, `SystemTime`, `Instant`, `rand` and float formatting and
  fails on a hit (the offline test of criterion 11; criterion 49 reuses it); `cargo tree -e normal -p
  curvyo-codes-core` shows no network crate; the wasm32 build.
- [x] 1.12 **Frontend** (L; criteria 1, 7, 8, 10, 11a, S8): `InlinePickList` gains option groups with non-focusable
  captions, a symbol per row, `aria-selected` on the chosen row, focus on the chosen row at open, first-letter
  type-ahead, a 72 px button with a 244 px list (a test pins that the existing callers do not change); the Content
  type row (five types, symbols, details), "Raw text" and "Mixed"; the label-inside one-line field with the
  `TextInput` hints in `GeneratorBlock.tsx`; the scanner line; the Encoded content foldout (read-only block up
  to 12 lines, control pictures, "47 of 2,331 bytes", Copy, Edit raw with Ctrl+Enter and Escape); the capacity
  line; the "Looks like a URL" suggestion; focus to the first field after a pick. Pure logic first in
  `frontend/src/lib/qrContentView.ts` (groups, details, type-ahead, byte readout, control pictures) and
  `qrEditRaw.ts` (draft dropped on off, restored on Escape) with `frontend/tests/qr_content_view.test.ts`,
  `qr_pick_list.test.ts`, `qr_edit_raw.test.ts`. No slider or value field here.
- [ ] 1.13 **Docs** (S; criterion 12 as the PR demo list): ADR 0108 Accepted for slice 1 (number reserved on `main`
  by the lead first; recheck `origin/main`), spec `Status` line, `specs/README.md` row, the design-system rows
  (Content type pick, scanner line, label-inside field, Encoded content), `docs/requirements.md` R-EDIT row (PO),
  the PR text: demo list first, Review guide (central files `content/{mod,fields,uri}.rs`, `qr/{schema,mod}.rs`,
  `param.rs`, `preset_values.rs`; no dependency change; no `format_version` change; the known loss for older
  builds), how to try, Origin line.
- [ ] 1.14 **Full gate once** (CLAUDE.md §7) into a file; `scripts/check_docs.py` included.

**Slice 1 build notes (2026-12-04, branch `story/qr-studio`).** Tasks 1.1 to 1.12 are built; 1.13 holds the
spec Status line, the `specs/README.md` row and the design-system row, while ADR 0108 stays Proposed (the
architect's), `docs/requirements.md` is the PO's and the PR text is the lead's; 1.14 is the gate, run once at the
end. Where the build differs from this plan: `content/punycode.rs` is a new file (hand-written RFC 3492, kept apart
from `uri.rs`); `qr/content_rules.rs` holds the rules of ADR 0108 decision 4 and `ui-core/src/content_problems.rs`
the sentences, tiers, fixes, scanner lines and readout; `curvyo-codes-core/Cargo.toml` gains `proptest` (already
in the workspace) as a dev-dependency and a `budget` test binary (`tests/budget.rs`, thread CPU time without a new
crate: `/proc/thread-self/schedstat`, the library budget's precedent); a generation with `edit: None` of a typed
code still runs the form's builder so a field left invalid keeps its line and outline, and a form that no longer
gives the stored bytes (a preset with content from before the types) becomes Raw text with its bytes; the
Text type's other two invalid vectors (3.1 asks for three) are the capacity pair in `content_decoder.rs`; the
frontend adds no slider or value field, so the `useSliderWheel` guard has nothing new to assert. **Budgets
(1.11), for the lead or the architect to accept:** a typed 1,000-byte code regenerates in about 20 ms, a typed
version 40 Square Merged edit in about 42 ms and a typed version 40 Dot Separate edit in about 90 ms against 88.7
ms for the same bytes as Raw text (single thread, release; the budget is asserted at 95 ms, not as "plus 1 ms" of
the raw figure, because two sessions timed one after the other differ by 1 to 3 ms); the two existing Dot
Separate tests of `0144` measure 88.7 ms alone and 110 to 117 ms among parallel tests, and the one "with both
colours" 104 ms alone, over its 100 ms on this machine (not re-measured on `main`); the 8 KiB build and read of
the content module cost 40 to 180 microseconds each against the 1 ms budget (`curvyo-codes-core/tests/budget.rs`).

## Slice 2: Wi-Fi, Contact (a full vCard), Location (criteria 13 to 34)

**Demo script (criteria 14, 26, 32).** 1. Make a Wi-Fi code for your WPA3-only network (WPA3 only, `T:SAE`) and one
with a hex-only password; join with your phone. **Report: does each join?** 2. Make a card with two phones
(Mobile, Work), an email, a work address, a website and a note with an umlaut; scan it, then repeat in vCard 4.0.
**Report: does the phone offer to save a contact with all fields and the right characters?** 3. Paste
"52.5200, 13.4050" from a map app into Latitude; scan the geo link and the OpenStreetMap link. **Report: does a map
open at the right point?** 4. Pick Raw text on an old vCard code and press Import into the form; read the
"not kept" list. 5. Save a Wi-Fi code as a preset: Keep the content starts off.

- [x] 2.1 **Wi-Fi** (M; criteria 13 to 15, S1): `content/wifi.rs` (`T:WPA|SAE|WEP|nopass`, `S`, `P`, `H:true`, fixed
  order, escaping of `\ ; , : "`, the hex-only quoting, length checks, None with a password is a note), the `T:SAE`
  fallback as one constant, reader and `read_exact`. **Before building, verify the hex-quoting rule and the field
  list against the current Wi-Fi QR texts and record the version read in the module doc.** Tests first: goldens
  `tests/fixtures/content/wifi/`, `proptest` escape and unescape, `rqrr` read-back. File `tests/content_wifi.rs`.
- [x] 2.2 **vCard serializer** (L; criteria 16 to 23, 25): `content/vcard.rs` (N, FN automatic and overridable,
  NICKNAME, ORG, TITLE, ROLE, TEL, EMAIL, ADR, URL, NOTE, BDAY, PHOTO, X-SOCIALPROFILE, 3.0 and 4.0 forms, CRLF,
  escaping, folding at 75 octets never inside a UTF-8 sequence, no REV or UID, `FN` required, birthday per
  version, photo link only, field checks of criterion 22, the large-code note above QR version 15). Tests first:
  the goldens of criterion 25 (minimal, organisation only, full card in 3.0 and 4.0, umlauts, CJK, emoji, a line
  break in the note), the invalid vectors, **a folding test at every position of a 4-byte emoji and CJK line**,
  `proptest` folding never splits UTF-8 and unfolding restores the line, a **test-only vCard parser**
  (`tests/support/vcard.rs`) so the decoded, unfolded text parses to the entered fields, `rqrr` read-back. File
  `tests/content_vcard.rs`.
- [x] 2.3 **vCard reader and Import** (M; criterion 24): `read` for Contact (N, FN, ORG, TITLE, ROLE, TEL, EMAIL,
  ADR, URL, NOTE, BDAY, PHOTO, X-SOCIALPROFILE) returning the lines it cannot place so the shell can say "3 lines
  not kept" and cancel unless "Keep raw text"; `read_exact` for an Edit raw commit. Tests first: `read_exact
  (build(card))` property, unplaced lines counted, nothing converts without the call. File
  `tests/content_vcard_read.rs`.
- [x] 2.4 **Location** (M; criteria 27 to 31): `content/uri.rs` `geo:` (plain and `?q=lat,lon(label)`), the three map
  links, decimal text coordinates never through `f64` (at most 6 decimals, trailing zeros trimmed, `-0` as `0`),
  the paste parser (separators, brackets, degrees and decimal minutes, degrees, minutes, seconds with N, S, E, W,
  the decimal-comma error with its fix, the swapped "Latitude first" hint), ranges, no altitude (criterion 30).
  Default Mode Geo link, Map choice OpenStreetMap. Tests first: `tests/fixtures/content/location/` (Berlin, each
  hemisphere, 0,0, poles, 180, -180, a label with umlauts and parentheses, the pasted formats; invalid 90.0001,
  181, `52,5200`, empty, text), `rqrr` read-back. File `tests/content_location.rs`.
- [x] 2.5 **Shell rules for the three types** (M; criteria 15, 23, 33, 11b): ui-core sentences (UX 5.5, 6.4, 7),
  the Wi-Fi mask (Encoded content shows `••••••••`, Copy copies the real text, Edit raw turns Show on),
  **presets of sensitive types** (Wi-Fi: Keep the content starts off, the preset row's line 2 shows the network
  name never the password, Keep off stores styles only; a per-type constant that 3.5 extends), `preset_values.rs`
  and `preset_record.rs`. 11b has no sensitive type in slice 1, so it is covered here and re-run in 3.5. Tests
  first: `curvyo-ui-core/tests/codes_content_0170_slice2.rs` and
  `curvyo-ui-core/tests/generator_presets_0151.rs`, both in `tests/all.rs`.
- [x] 2.6 **Frontend** (L; criteria 13 to 24, 27 to 29, S3, S8): `EntriesRow` (type pick 72 px, field 140 px, Remove 24
  px at once, caption Add hidden at the cap, an empty part shows one unstored entry, focus after Add and Remove,
  no reordering, names "Phone 2"), the More fields disclosure with the filled count, the Secret field with Show
  (`aria-pressed`, hidden again on deselect), the typed date field (the generator writes the ISO text back),
  segmented Format, the four-choice Wi-Fi Security, the Location Mode and Map rows, the paste handler calling
  `set_generated_values` with the label "Coordinates", Import into the form with the not-kept list, the S1
  statement "Stored in this document and shared with it." Pure logic first in `frontend/src/lib/qrEntries.ts` (add,
  remove, focus target, next unused type, cap) and `qrPaste.ts` (asks the core, never parses a second time);
  tests `frontend/tests/qr_entries.test.ts`, `qr_secret_field.test.ts`, `qr_paste.test.ts`. Latitude and
  Longitude are text fields (see the `useSliderWheel` rule); no slider.
- [x] 2.7 **Standing rules and convert** (M; criteria 33, 34, S1, S5 to S8): `curvyo-ui-core/tests/code_paint.rs` the
  full card in Merged and Separate: Convert to paths, SVG export, Object to path and the 0144 output options as
  for a Text code; `codes_session.rs` undo and redo of a row added and removed, save and reopen of a card with
  every row; `codes_cpu_time.rs` the full card at 1 000 bytes within 100 ms; the purity and offline tests of
  1.11 cover the three new types.
- [x] 2.8 **Docs and gate** (S; criteria 14, 26, 32 as the PR demo list): spec status, ADR 0108 notes (verified Wi-Fi
  text, `T:SAE` result after the demo, vCard forms), design-system rows (repeated entry, More fields, password
  field), README row, PR text (Review guide: `wifi.rs`, `vcard.rs`, `uri.rs`, `param.rs` Entries, `panel.rs`; no
  dependency change; no `format_version` change); full gate once into a file.

**Slice 2 build notes (2026-12-04, branch `story/qr-studio`).** Tasks 2.1 to 2.8 are built; the full gate ran once
at the end and is green (fmt, clippy `-D warnings`, 20,498 nextest tests, rustdoc, `build:wasm`, `tsc`, 1,996 frontend
tests, `oxlint` with its existing warnings, `check_docs.py` 0 findings). Where the build differs from the plan, and the decisions the lead or the architect confirms
(all **Proposal**):

- **Source check (2.1).** Read: the ZXing wiki "Barcode Contents", Wi-Fi section (fields `T S P H`, the five escaped
  characters, "enclose in double quotes if it is an ASCII name, but could be interpreted as hex"), RFC 6350 sections
  3.2, 4.3 and 6.4.1. `T:SAE` is not on the ZXing page; the Android Settings source `WifiQrCode.java` (AOSP `main`, read through the
  fetch tool's summary) defines `SECURITY_SAE = "SAE"`. No phone reader was tried, so it stays a demo check with one
  constant (`wifi.rs` `WPA3_ONLY_TYPE`); RFC 2426 and RFC 5870 were not re-fetched; EPC was not
  checked (slice 3). Module docs say so.
- **Hex quoting (criterion 14).** A hex-only SSID is always quoted; a hex-only password is quoted unless it is the raw
  key of its security (64 hex digits for WPA and WPA3, 10 or 26 for WEP), because quoted it would read as a passphrase
  of the wrong length. `"Cafe"` is hex-only (the golden uses `Cafe Bar`).
- **vCard 4.0 birthday (criterion 19).** RFC 6350 section 4.3 allows only the basic date form and says
  `YYYY-MM-DD` is disallowed, so 4.0 writes `BDAY:19800517` and `BDAY:--0517`; 3.0 writes `1980-05-17`. The
  field still takes `--MM-DD` and the typed forms, and writes ISO text back at commit (`1980-05-17`, `--05-17`).
- **3.0 `N` (criterion 17).** RFC 2426 makes `N` mandatory, so a 3.0 card with no name part writes `N:;;;;`; 4.0
  leaves it out.
- **Preferred first row (criterion 16).** A part with two or more entries marks its first as preferred (`TYPE=...,PREF`
  in 3.0, `PREF=1` in 4.0); a single entry is not marked. Phone "Other" writes no `TYPE`.
- **URI values** (`URL`, `PHOTO`, the profile links) are not escaped (RFC 2426 types them `uri`), only whitespace and
  control characters are percent-encoded; every text value is escaped. A card ends with a line break after
  `END:VCARD`.
- **Social links (criterion 21).** `content/social.rs` holds the platform table and the name-to-link templates of
  criterion 42 that X-SOCIALPROFILE needs; slice 3's Social type reuses it. A full `http(s)` link is taken as typed
  whatever its host.
- **Swapped coordinates (criterion 29).** "Latitude first" is shown when the latitude is more than 91 degrees out and
  the longitude would do as a latitude; a typo just over 90 stays a range error. The Swap fix button of the UX notes
  is not built (the criterion asks for the hint only). Paste: a comma with a space, a semicolon, a tab or spaces
  separate; a lone comma between two whole numbers (`52,5200`) is a decimal comma, not a pair.
- **Contract.** `Entry` serialises as it is stored (`{"type": "work", "number": ...}`) and two entries are equal
  whatever the order of their stored keys (a list stored by a file came back in key order and read as the default);
  both in `CHANGELOG.md`. No new dependency, no `format_version` change.
- **Shell.** The schema view groups More fields by the group label (no key list in the frontend); the Wi-Fi mask is
  the core's (`mask_secret`), the shell only chooses between the two texts; Import offers its pairs from the core
  (`ContentView.import`) and the shell writes them with `set_generated_values`; a raw edit of a Contact that cannot be
  read back becomes Raw text, which then offers Import. Large card info line: version above 15.
- **Not built / reading.** Phone and Email entries cannot be reordered (VCARD-ORDER); an unknown stored entry kind
  makes the whole list read as empty in the panel view (the generator reads it as the first kind, S6), a rare case
  of a hand-edited file.
- **0144 Dot Separate budgets.** The two tests read 94 to 97 ms and 99 to 103 ms alone on `main` and 110 to 114 ms
  among parallel tests there; on the slice 1 tree 89.7 and 100.3 ms alone and 110 to 120 ms in parallel: pre-existing
  and machine-bound, not slice 1's doing.


## Slice 3: Calendar, Payment, Crypto, Social, File, Media, Product, Smart home, JSON (criteria 35 to 50, built on `story/qr-studio`)

**Demo script (criterion 50).** 1. Build a Payment code with your own IBAN; scan it with your banking app.
**Report: is the transfer form filled, and did the wording in Curvyo suggest more than the app does?** 2. Type a
wrong IBAN digit, a wrong GTIN check digit and a wrong Bitcoin checksum once each and read the field errors.
3. Build a calendar event and a Bitcoin link and scan them. 4. Build a GTIN and a GS1 Digital Link, a Smart home
link with `token=` (the warning) and JSON with Compact.

- [x] 3.1 **Payment** (L; criteria 38 to 40, 48): `content/epc.rs` (BCD 002 or 001, UTF-8, SCT, guideline order, LF
  without trailing separators, 331 bytes at most), IBAN (spaces out, upper case, SEPA length table, mod 97), BIC
  pattern, amount as decimal text, Reference or Message not both; the error-correction note with the one-click
  "Set to M" (S7 holds). **Verify the EPC limits and the 001 or 002 BIC rule against the current EPC069-12 text
  first** and name the version in the module doc. Tests first: valid IBANs of DE, FR, NL, AT, CH, GB, invalid ones
  (one wrong digit, a swapped pair, a wrong length), goldens `tests/fixtures/content/payment/`, `rqrr` read-back
  as decoded text with LF. File `tests/content_payment.rs`.
- [x] 3.2 **Calendar** (L; criteria 35 to 37, 48): `content/ical.rs` (VCALENDAR lines, folding and escaping reused
  from vCard, UTC, floating and all-day forms with the exclusive end day, offsets read from
  `calendar_start_offset` and `calendar_end_offset`, UID by FNV-1a 64 hex plus `@curvyo.invalid`, DTSTAMP the
  start, date and time text parsing); shell side `frontend/src/lib/zoneOffset.ts` computes the offsets with `Intl`
  and writes them with the edited key through `set_generated_values` (1.3). Tests first: all-day goldens over a
  month and a year end, both sides of a daylight-saving change in `frontend/tests/zone_offset.test.ts` (fixed
  zones and dates), same fields same payload, a changed field changes the UID, the skipped hour is an error, the
  repeated hour needs the maker's choice (open point). File `tests/content_calendar.rs`.
- [x] 3.3 **Crypto** (M; criterion 41): **Cargo.toml: add `sha2.workspace`** (MIT OR Apache-2.0, already in the tree;
  first user is `content/bip21.rs`); BIP-21 query, Base58Check and Bech32 or Bech32m with the published BIP-173
  and BIP-350 vectors, testnet error, case-mix error, amount up to 8 decimals as text; the read-only Network row
  by `editable_when` (open point). Checks: `cargo tree -e normal -p curvyo-codes-core`, `cargo deny check`,
  wasm32 build. File `tests/content_crypto.rs`.
- [x] 3.4 **Links types** (M; criteria 42 to 47): **Cargo.toml: `serde_json.workspace` from dev to normal** (first
  file `content/links.rs`, JSON validate with line and column and `compact()`); Social (platform templates, handle
  to URL, credentials error), File (URL, label not encoded), Media (Spotify URI and short links to https), Product
  (Page, GTIN with the GS1 check digit, Digital Link with AIs 10, 21, 17), Smart home (secret-in-query warning),
  JSON. Same dependency checks as 3.3. Goldens and invalid vectors each; file `tests/content_links.rs`.
- [x] 3.5 **Picker and shell** (M; criteria 11b, 49): nine more picker rows, ui-core sentences, Payment and Crypto
  added to the Keep-off rule of 2.5 (tested), JSON Compact (one step, saving shown), Product and Crypto rows;
  frontend tests as in 2.6.
- [x] 3.6 **Standing rules** (M; criteria 48, 49): checksum functions' published example numbers plus one-digit
  negatives, `content_pure.rs` extended to every builder, the decoder round trip per type, CPU time of a full
  card and a long calendar event.
- [ ] 3.7 **Docs and gate** (S; criterion 50 as the PR demo list): spec status, ADR 0108 notes, design-system rows,
  PR text with the dependency lines, full gate once.

**Slice 3 build notes (2026-12-04, branch `story/qr-studio`).** Tasks 3.1 to 3.6 are built, 3.7 holds the docs
(this text, the spec Status line, the `specs/README.md` row, the design-system row) and the gate, run once at the end
(result below); ADR 0108 stays Proposed (the architect's), the PR text is the lead's. Where the build differs from the
plan or decides what it left open (all **Proposal**, the architect confirms):

- **Sources (3.1).** EPC069-12 **version 3.0** (13 September 2022) was fetched from the EPC document library and read:
  error correction M, at most QR version 13 "or 331 byte payload", character sets 1 to 8, BIC mandatory in 001 and
  optional in 002 ("mandatory for ... non-EEA countries": not checked, the form never warns about it), field limits 70,
  34, 12, 4, 35 (reference) **or** 140 (text), 70, LF or CRLF separators, no separator after the last populated element.
  **Not verified:** whether a version after 3.0 exists (one search showed none); the IBAN length table is from the SWIFT
  registry as known and the SEPA list (EPC409-09) was not fetched, so a country outside the table is a warning
  ("EPC transfers cover SEPA countries"), never an error. RFC 5545, BIP-21, BIP-173, BIP-350 and the GS1 General
  Specifications were **not re-fetched**; the example numbers in the tests (IBAN, GTIN, Bitcoin) are the published ones
  as known, each confirmed by its checksum (a wrong memory cannot pass a checksum), and a Python reference written
  separately produced the Payment and Calendar goldens (so the Rust output was compared with an independent
  implementation, UID hash and folding included). Module docs say so.
- **Amount** is written with two decimals (`EUR12.50`), the guideline also allows `EUR12.3`; Bitcoin amounts without
  trailing zeros. **UID** follows the ADR (FNV-1a 64 over the event's unfolded lines, written as 16 hex digits and
  `@curvyo.invalid`; the hashed bytes are in `ical.rs`'s module doc because they are file format), not the lead's
  brief "sha2 for the UID": `sha2` is a normal dependency of `curvyo-codes-core` for Base58Check (task 3.3) only.
- **Dependencies:** `sha2.workspace` and `serde_json.workspace` (dev to normal, JSON validity only) in
  `curvyo-codes-core`, both MIT OR Apache-2.0 and already in the tree: `Cargo.lock` gains one line (the dependency
  edge), `cargo deny check` passes (advisories, bans, licenses, sources ok), `cargo tree -e normal` shows no network
  crate, the wasm32 build passes.
- **Calendar storage (the open point of 3.2).** `calendar_zone` is a choice `local | utc | floating`; the zone **name**
  is a read-only text row `calendar_zone_name` written by the shell when "This computer" is picked (every later edit
  computes offsets from that stored name, never from the machine's zone, so an edit on another peer cannot move the
  event). `calendar_start_offset` and `calendar_end_offset` hold `+01:00`, or `ambiguous` or `skipped` for the two
  daylight-saving cases (hidden rows, stored, never shown). The repeated hour: a choice `calendar_fold`
  (`ask | before | after`, default `ask`) shown only while a hidden switch `calendar_ambiguous` is on; while the offset
  reads `ambiguous` the core refuses with "Ambiguous: pick before or after the change" under that choice. A skipped
  hour is an error under the time. The shell writes the edited field, the zone name, both offsets and the flag in one
  `set_generated_values` call (`frontend/src/lib/qrCalendar.ts`, `zoneOffset.ts`); typed dates and times
  (`24.12.2026`, `5pm`) are read by the core (`normalise_calendar_text`, one new wasm call) and written back as ISO
  text at commit. `read` for Calendar reads UTC, floating and all-day events (a zoned event reads back as UTC with
  the same bytes). Start and End are two rows each (date, time), not a side-by-side pair.
- **Read-only rows (open point of 3.3).** Crypto's Network is a **Text row** with `editable_when` set to a condition
  that never holds (`ShownWhen::Any` of nothing), stored default "Bitcoin (bitcoin:, BIP-21)", outside the key table
  so never encoded; `Choice` keeps its two-option minimum. Payment's Format is an editable segmented 002 | 001 (spec 38
  and UX 5.6; the contract table above calling it read-only is stale).
- **Payment** note "error correction is not M" is a note of the QR generator (`qr/content_rules.rs`, key `content`),
  shown under the Encoded content with the fix "Set to M" which writes `ec`; `Fix` in ui-core gained an optional target
  key for that. The level is never changed by itself. The 331-byte limit is the error `payment_too_long` on `content`.
- **Types.** Social: a profile link of another host is a warning, credentials in a link an error, a name outside the
  platform's character set a warning. Media: `spotify:<kind>:<id>` and `youtu.be/<id>` become https links, a provider
  word ("YouTube") shows under the form. File: the Label is stored, **not encoded, and not yet the layer name**
  (naming the object's layer from a generator row needs a `Generated` field or a host rule: for the architect, not
  invented). Product: three modes, GTIN with the GS1 check digit, Digital Link with AI 10, 21 (character set 82, at most
  20) and 17 (`YYMMDD`, 2000 to 2099), resolver default `https://id.gs1.org`; the wording is "syntax checked".
  Smart home: https endpoint (http a warning) or deep link (script schemes an error), secret query names a warning.
  JSON: Validate warns with line and column, the payload is the text as typed (LF); **Compact is hand-written**
  (white space outside strings only, so key order, numbers and escapes never change; `serde_json` only checks
  validity) and the shell writes the compacted text with `set_generated_value` (one step "QR code: JSON"), its
  tooltip states the saving.
- **Readers.** Lenient readers exist for Calendar, Payment, Crypto, Media, File, Smart home, Social (as Other) and
  Product (GTIN or web page) and JSON that parses, so `read_exact` covers every golden; an Edit raw commit of an
  event keeps its type only when its bytes equal what the form would write (the UID hashes the fields, so an edited
  title with the old UID becomes Raw text).
- **Sensitive types (11b).** Payment and Crypto start Save as preset with Keep the content off, also as Raw text;
  the preset row's second line shows the recipient's name or "Bitcoin link", never the IBAN or the address; both forms
  end with "Stored in this document and shared with it." (the existing line, driven by the sensitive flag).
- **Tests.** About 25 golden vectors per type are files under `tests/fixtures/content/<type>/`; the generic decoder
  test reads every valid one back through `rqrr`; `tests/content_slice3.rs` has the published numbers with one-
  character-changed negatives, the 331-byte pair, UID rules and JSON Compact properties;
  `content_slice3_generation.rs`, `curvyo-ui-core/tests/codes_content_0170_slice3.rs`,
  `curvyo-editor-wasm/tests/codes_session_slice3.rs` and `frontend/tests/{zone_offset,qr_calendar,qr_types_slice3}.test.ts`
  (fixed zones only) cover the rest; the purity test scans the new files too. The preset golden
  `qr_with_content_v1.json` was regenerated (new keys only). No `useSliderWheel` rows were added: amounts, GTIN and
  dates are text fields, as the plan's rule says, and a test asserts the QR form uses no value field.
- **Not tried in a browser or on a phone:** every form of this slice, the pick lists, the Before | After choice,
  Compact, the Set to M link; no real banking app, wallet or calendar app scanned a code (criterion 50 is the
  customer's demo).
- **Gate (run once at the end, into files):** `cargo fmt --check`, clippy `-D warnings`, nextest (20,541 tests, all
  passed), rustdoc `-D warnings`, `build:wasm`, `tsc`, frontend tests (2,018 passed, 0 failed), `oxlint` (its existing
  warnings only), `check_docs.py` 0 findings, `cargo deny check` ok, wasm32 build of `curvyo-codes-core` ok. Release CPU
  time (`budget` binary, thread CPU): a 1,000-byte event 30 ms (field edit) and 31 ms (style edit), a typed version 40
  Dot Separate edit 93.0 ms against 92.1 ms for the same bytes as Raw text (budget 95); the two pre-existing `0144`
  Dot Separate tests read about 100 to 108 ms in the parallel budget run, as on slice 1 and 2 (not chased).

## Review items for the architect

- **`Entry` (slice 2, `curvyo-extension-core`)** serialises as it is stored (`{"type": "work", "number": ...}`) and
  compares equal whatever the order of its stored keys: a public API change of a core crate; it is in the
  `CHANGELOG.md`; please review.
- **Slice 3 key table** (file format, `content/fields.rs` `field_keys`): `calendar_{title,start_date,start_time,
  end_date,end_time,all_day,zone,zone_name,location,description,url,start_offset,end_offset,fold,ambiguous}`,
  `payment_{version,name,iban,bic,amount,purpose,remit_kind,remit,info}`, `crypto_{address,amount,label,message}`
  (`crypto_network` is a read-only row outside the table), `social_{platform,profile}`, `media_url`,
  `file_{url,label}`, `product_{mode,url,gtin,lot,serial,expiry,resolver}`, `smart_home_{mode,address}`,
  `json_{text,validate}`; type id `smart_home`.
- **Calendar storage** as above (zone name, offsets with the words `ambiguous` and `skipped`, `calendar_fold`,
  `calendar_ambiguous`); UID by FNV-1a 64 as the ADR says; DTSTAMP the start, date and floating starts at `T000000Z`.
- **Read-only Text row for Crypto's Network** with a never-true `editable_when` instead of a one-option `Choice`.
- **Payment details:** amount with two decimals; IBAN length table and SEPA flags (`epc.rs` `IBAN_LENGTHS`); a BIC
  whose country differs from the IBAN's is a warning; the 331 limit is an error on `content`.
- **`FieldProblem.subject`** (a fixed word a sentence names: the IBAN's country) and **`Fix.key`** (a fix that writes to
  another row) are small additions of codes-core and ui-core, not of extension-core.
- **File Label as the layer name is not built** (needs a `Generated` field or a host rule).
- **Dependencies:** `sha2` and `serde_json` as normal dependencies of `curvyo-codes-core` (see above).
- **Slice 4 (reading to confirm):** the static rules (quiet zone, contrast, module size, logo share) are lines of the
  **Encoding valid** statement, the worst line deciding its state, as UX notes 15.3 says; ADR 0108 A5 puts module size in
  the manufacturing statement, which is Not available off a CNC page and would hide criterion 56 everywhere else. Also
  new: `rqrr =0.11.0` as a normal dependency (+133,332 bytes gzip, budget raised to 150 KB), `libm` and `serde` in
  codes-core, `curvyo-codes-core` in `curvyo-editor-wasm`; the PCG32 copy in `scan/noise.rs` (a second copy of
  `tiling/pcg32.rs`, to list in `docs/technical-debt.md`); `scan_golden` in the wasm CI line.

## Slice 4: scan checks with `rqrr` (criteria 51 to 60, Draft: needs the ADR amendment first)

**Demo script (criterion 60).** 1. Select a good code, a code with a small module size and a code with a
low-contrast colour; open Checks. 2. Press Run decoder test on each, then add blur and rotation. 3. Scan the
same three with your phone. **Report: every difference between the three statements and what the phone does**
(only differences matter, there is no pass mark). 4. On a CNC page with a tool, read the manufacturing statement.

- [x] 4.1 **Dependency and baseline** (S; criterion 52): remove the `rqrr` dev entry, add `rqrr = "=0.11.0"` as a normal
  dependency of `curvyo-codes-core` (default features off); `cargo deny check` (`(MIT OR Apache-2.0) AND ISC`,
  ISC is allowed; re-check `g2p`, `lru`); `cargo tree -e normal -p curvyo-codes-core`; the gzip wasm size before
  and after (`tools/metrics/wasm_size_report.py`, budget at most 100 KB) goes into the ADR amendment and PR text.
- [x] 4.2 **Raster and decode** (M; criteria 52, 59): `src/scan/` takes the scanline filler from `tests/support/` (10
  px per module, quiet zone, document background, paint colours, gradient, logo clear area, module style) and
  `decode` names decoder and version; tests first: the 12 must-pass and 12 must-fail sets
  `tests/fixtures/scan/`, a folder for false-positive and false-negative regressions, the outer circle finder as
  the recorded known false negative; CPU at version 40 at most 150 ms. Files: `curvyo-codes-core/src/scan/`,
  `tests/scan_decode.rs`, `curvyo-editor-wasm/tests/codes_cpu_time.rs`.
- [x] 4.3 **Conditions** (M; criteria 53, 59): blur, downsampling, rotation, perspective tilt, noise (seed 1),
  contrast loss, module growth as pure deterministic functions. Tests: same input same bitmap, the combined test
  lists its conditions. Files `curvyo-codes-core/src/scan/conditions.rs`, `tests/scan_conditions.rs`.
- [x] 4.4 **Static checks and statements** (M; criteria 51, 54 to 58): ui-core composes quiet zone (below 4 warning,
  0 failed), WCAG contrast per painted part with the gradient's worst module (3:1 failed, 4.5:1 warning, inverted
  info), module size (0.25 and 0.15 mm), logo share against the recovery share, **the three statements
  (Encoding valid, Decoder test, Fit for the chosen manufacturing) never merged into one verdict with the fixed
  note of criterion 51**, the CNC tool diameter against the smallest feature, "Not available" on laser and plotter
  pages; results never stored. Tests first: `curvyo-ui-core/tests/codes_checks_0170.rs` (in `tests/all.rs`),
  including that no check changes the object or its payload and no wording promises a scan.
- [x] 4.5 **Run model** (M; S1, S8): runs after an edit settles or on demand, off the keystroke path and the main
  thread (open point: how existing background jobs are scheduled), "Checking..." with `aria-busy`, results
  describe the last commit. Files `curvyo-editor-wasm/src/session/generators/panel.rs` (or the job module found),
  test `curvyo-editor-wasm/tests/codes_checks_session.rs` (in `tests/all.rs`).
- [x] 4.6 **Frontend** (L; criteria 51 to 57): Checks group (three lines with glyphs, Why lines, the fixed note),
  Run decoder test, Conditions rows (sliders and value fields, **each with `useSliderWheel`**, a test asserts
  it), the decoded-text block; tests as in 2.6.
- [x] 4.7 **Docs and gate** (S; criterion 60 as the PR demo list): ADR amendment with size and CPU, spec status,
  design-system rows, PR text with the `rqrr` licence line, full gate once.

**Built 2026-12-04 on `story/qr-studio` (commits `feat(curvyo-codes-core)`, `feat(curvyo-ui-core)`, `feat(frontend)`).**

- **Wasm size (task 4.1, ADR 0108 A2), `gzip -9` of `frontend/src/wasm-bindings/curvyo_editor_wasm_bg.wasm`:**
  before 11,879,841 bytes; with only the decoder call (`rqrr` linked, nothing else) 11,969,353 (+89,512, 87.4 KiB);
  with the whole slice 12,013,173 (+133,332, 130.2 KiB). **Over the 100 KB budget; the lead decided (2026-12-04) to accept
  +130 KiB (about 1.1 % of the 11.9 MB gzip editor wasm), no second lazy wasm, and to raise the reviewed budget to
  150 KB gzip** (`rqrr` alone is 87 KiB, the A1 estimate of 30 to 60 KB was too low, the relative cost is 1.1 %).
- **Licences (`cargo deny check`: advisories, bans, licenses, sources ok):** `rqrr` 0.11.0 `(MIT OR Apache-2.0) AND
  ISC`; `g2p`, `g2poly`, `g2gen` 1.2.2 `MIT/Apache-2.0`; `lru` 0.18.5 `MIT`. `cargo build -p curvyo-codes-core
  --target wasm32-unknown-unknown` builds; `cargo tree -e normal -p curvyo-codes-core` shows `rqrr`, `g2p`,
  `g2poly`, `g2gen` (proc-macro), `lru`, `hashbrown`, `libm`.
- **CPU (release, thread CPU time, `curvyo-editor-wasm/tests/codes_scan_cpu_time.rs`):** decoder test at version
  40 Dot Separate with Background 112 ms (budget 150), every condition at its maximum 95 ms (budget 400), the
  static checks of a version-40 code with a gradient 1.2 ms (budget 5).
- **Deviations from the ADR text, for the architect:** (1) the static checks do not encode the content again
  (10 ms at version 40): the gradient's worst module is read at the anchors of the code's own outlines
  (`scan::ink_anchors`), the logo share encodes only while the logo is on; (2) an outer Circle finder does not
  exist (ADR 0091 section 7: a stored `circle` reads the default), so the "Known gap" line has no case and was
  not built; (3) a code with the fill off (the default of a placed code) is drawn as outlines: the test fills its
  modules in the line colour and Encoding valid says so (info line `no_fill`); (4) the downsampling condition is
  stored as 0 for off (the frontend maps the field's 10 to 0); (5) `rqrr` reads no inverted code (black on white
  with Inverted on): that is a must-fail fixture, and the info line "Not every scanner reads inverted codes" stays.

## Slice 5: serial and variable codes (criteria 61 to 72, built on `story/qr-studio`; ADR 0111)

**Demo script (criterion 72).** 1. Choose Source Table and load a 100-row list of serial numbers. 2. Read the
Batch preview (first, middle, last, wrong rows) and the summary line. 3. Lay the series out as a grid with a label
under each code. 4. Change one row and one mapping; undo them; save and reopen. **Report: are the grid and the
numbers right?**

- [x] 5.1 **ADR and format** (L; criteria 61, S9): the own ADR (Frage 507 answered), `CURRENT_FORMAT_VERSION` 96 in
  `curvyo-document-core/src/document.rs`, the series record (template params, data source stored once, derived
  instances never stored; precedent ADR 0030), codec and damage rules, an older build refuses the file; every
  hard-coded 95 (`curvyo-document-core/tests/trace_mask_format.rs` lines 307 and 383, plus a grep) and the
  format doc updated. Tests first: a 95 file opens unchanged, a 96 series file round trips, the encode cache is
  not in the file.
- [x] 5.2 **Counter and table** (M; criteria 62, 63, 71): `src/batch/{counter,table}.rs` (count formula, 10 000 cap,
  hand-written RFC 4180 CSV and TSV, delimiter from the first line, BOM, 10 000 rows and 5 MB caps, formula
  prefix on every CSV Curvyo writes). Tests first: a 100-row golden (umlauts, quoted commas, quoted line
  breaks, a bad row), `proptest` parse of what the writer writes. Files `curvyo-codes-core/src/batch/`,
  `tests/batch_table.rs`.
- [x] 5.3 **Placeholders and per-row build** (L; criteria 64 to 66): `{column}`, `{serial}`, `{{`, `{date}` from an entered
  date, field mapping to a column, per-row validation through the one builder, the whole-series pre-flight
  (duplicates warn, too long errors, version spread, smallest module after layout), the summary line; tests
  first, native and `wasm32` determinism. Files `src/batch/{placeholders,series}.rs`, `tests/batch_series.rs`.
- [x] 5.4 **Session and preview** (L; criteria 67, 68, 70): `curvyo-editor-wasm/src/session/generators/series.rs`
  (derived instances on demand in chunks, the encode cache keyed by payload and style, the Batch preview of
  first, middle, last and up to three wrong rows, Size for all); budgets: 100 codes at most 1 s, 10 000 at most
  30 s of thread CPU and at most 200 MB. Tests `curvyo-editor-wasm/tests/series_session.rs` and
  `series_cpu_time.rs` (both in `tests/all.rs`).
- [x] 5.5 **Layout and convert** (M; criterion 69): Columns, Rows, Pitch, Order, Label under the code, the
  work-area warning, one compound path per code grouped in row order, "QR series: Convert to paths" one undo
  step. Files `curvyo-ui-core/src/series_layout.rs`, test `curvyo-ui-core/tests/series_layout_0170.rs` (in
  `tests/all.rs`).
- [x] 5.6 **Frontend** (L; criteria 61 to 69): the Data group (Source, Counter fields, Table picker with Reload,
  mapping dropdowns, preview stepper, Layout rows; **every number field and slider uses `useSliderWheel`**,
  asserted in a test); tests as in 2.6.
- [x] 5.7 **Standing rules, docs and gate** (M; criterion 72 as the PR demo list): save and reopen, undo and redo of a
  mapping change, S1 and S5 to S8, ADR and spec status, PR text with the `format_version` change first, full gate.

**Build notes (the implementer, 2026-12-04).** What was built, and where it differs from the tasks above:

- **5.1** `format_version` **96** (`curvyo-document-core/src/document.rs`; the number is "the next free at merge", the lead renumbers
  there only, every pin in the tests follows `CURRENT_FORMAT_VERSION`); `generated_series` in
  `src/generated_series.rs` (codec, damage rules, `change_generated_with_series`, `used_table_hashes`), `PathSnapshot.series_extent`,
  goldens `qr_series_v102`, `qr_series_damaged_v102`, `qr_series_missing_table_v102`. `specs/README.md` has no "format_version plan"
  section; the lead keeps the numbers (96 here, #558 and #573 take 96 to 100).
- **5.2, 5.3** `curvyo-codes-core/src/batch/{counter,table,placeholders,csv_write,rows,series,settings,layout}.rs`,
  `qr::{version_for, encode_at}`, `generate_qr_at`; tests `batch_*.rs`, `batch_golden.rs` (native and `wasm32`), `batch_cpu_time.rs`.
  `Rows::from` returns a `RowsError` (counter, table, missing) where the ADR says `TableError`. The layout maths is in codes-core
  (`batch/layout.rs`, ADR) and not in ui-core (`series_layout.rs`, plan); the ui-core test names follow the ADR.
  **`{serial}` under a table is the displayed record number** (blank lines keep their number), so it matches the row numbers of every message.
  The template check covers the text fields of the **active content type** only (**Proposal**: a stale placeholder in a hidden type is no error).
- **5.4** `curvyo-ui-core/src/series.rs` (view, edits, host generate rule, cells, `EncodeCache`, Convert), session
  `curvyo-editor-wasm/src/session/generators/series.rs`; tests `series_session.rs`, `budget` `series_cpu_time.rs`. The cache key is two
  64-bit hashes of the whole row key text (no `sha2` in ui-core).
- **5.5** Convert to paths, the 32 MB cap and the refusals: `series_layout_0170.rs`, `series_output_0170.rs`. **Not built** (listed in
  `docs/technical-debt.md`): jobs of the four families, print and thumbnails (a job is refused while a series is in the document),
  streaming of outputs (SVG export is capped at the Convert cap), a per-row Background in Convert, the dashed frame of a blocked cell.
- **5.6** `QrSeriesGroups.tsx` (Data, Size for all, Layout), the Column pick in one-line content fields, read-only Module size, Width,
  Symbology and Edit raw; `frontend/tests/qr_series.test.ts`. The Column pick is not in multi-line or repeated-entry fields.
- **5.7** The schema snapshot is unchanged: the series is a register, not a `Param`.

## Criteria coverage

Slice 1: 1 (1.7, 1.8, 1.12), 2 to 6 (1.5), 7 (1.6, 1.7, 1.12), 8 (1.7, 1.8, 1.12), 9 (1.9, 1.12), 10 (1.9, 1.12),
11 (1.5, 1.11), 11a (1.5, 1.12), 11b (1.4, 2.5, 3.5), 11c (1.7, 1.9), 12 (demo script, 1.13). Slice 2: 13 to 15
(2.1, 2.5), 16 to 23 (2.2, 2.6), 24 (2.3, 2.6), 25 (2.2), 26 (demo script), 27 to 31 (2.4), 32 (demo script), 33
(2.5, 2.7), 34 (2.7). Slice 3: 35 to 37 (3.2), 38 to 40 (3.1), 41 (3.3), 42 to 47 (3.4), 48 to 49 (3.6), 50 (demo
script). Slice 4: 51 (4.4, 4.6), 52 (4.1, 4.2), 53 (4.3), 54 to 58 (4.4), 59 (4.2, 4.3), 60 (demo script). Slice 5:
61 (5.1), 62 to 63 (5.2), 64 to 66 (5.3), 67 to 68 (5.4), 69 (5.5), 70 (5.4), 71 (5.2), 72 (5.7, demo script).
Standing rules S1 to S9 are tested in 1.5, 1.7, 1.9 to 1.11 and re-run per slice (2.7, 3.6, 4.5, 5.7).

## Order and dependencies between slices

1. Slice 1 first: it carries the whole contract, the `content/` module and the Raw text migration. Nothing in
   slices 2 to 5 starts before it is merged (one checkout, one branch at a time).
2. Slice 2 needs 1.2 and 1.3 (Entries, `set_generated_values`) and 1.7; slice 3 needs the sensitive-type rule of
   2.5 and `set_generated_values` for the Calendar offsets.
3. Slice 4 needs only slice 1 but is best after slice 3 so the round-trip fixtures cover every type; it may run
   before 3 if the customer wants the checks sooner. It relies on the paint parts of `0144` (Done).
4. Slice 5 needs slices 1 to 3 (the template is any code) and uses slice 4's module-size constants for one
   pre-flight line (skipped when slice 4 is absent); it alone changes `format_version` and needs Frage 507.
5. Slices 3 to 5 become Ready only with their ADR amendment or ADR; the tasks are re-read then.

## Risks and open items

- **EPC limits** (331 bytes, level M, version 13, 001 or 002 BIC rule): verified against EPC069-12 version 3.0 in 3.1
  (slice 3 build notes); the **Wi-Fi hex-quoting rule** was checked in 2.1.
- **`T:SAE` for WPA3 only** stays a demo check on the customer's phones; the fallback is one constant.
- **Older builds drop typed fields on their next edit** of a code (ADR 0108 decision 6, also in a mixed-build
  workspace room): stated in the PR text of slice 1; the migration test with a record stripped of the new keys
  covers the read side.
- **Key names** (1.5) are file format: the architect confirms before slice 1 merges.
- **Criterion 11b has no sensitive type in slice 1:** covered in 2.5, re-run in 3.5.
- **Read-only rows by `editable_when`** (Crypto Network): built as a read-only Text row (slice 3 build notes), for the
  architect to confirm.
- **Calendar repeated hour:** stored as `calendar_fold` plus the offset word `ambiguous` (slice 3 build notes), not in
  ADR 0108; the architect confirms or amends.
- **Spec versus UX notes:** the final `ux-notes.md` now agrees with the spec on the vCard caps (8, 8, 4, 4, 8),
  Role, PO box and extended address, the four-choice Wi-Fi Security and the Location Mode plus Map rows; where
  a later edit differs the build follows the spec and the lead confirms. The `adrs.md` "Conflicts" section
  (Frage 503, map default) is out of date: both are decided (503 A, `geo:` default); the architect refreshes it.
- **Number reservation:** the ADR 0108 and spec 0170 numbers are reserved on `main` by a chore PR before slice 1's
  PR; recheck `origin/main` (also for `format_version` 96 before slice 5).
- **Background runs of the scan checks** (4.5) depend on how long jobs are scheduled today; if no pattern fits it
  needs the architect.
- **Wasm size of `rqrr`** may exceed 100 KB gzip: then the check loads lazily or the budget is reopened with the
  customer.

## Review of PR #574 (customer, 2026-12-05)

Tasks done on `story/qr-studio` after the demo (criteria 73 to 76, the criteria marked "Changed 2026-12-05"):

- [x] **R.1** Typed text vanished. Cause: a text field previewed every key (`preview_generated_value`), and the panel
  JSON follows a preview, so at blur the stored text equalled the draft, nothing was written and the preview was
  cancelled: the field fell back to the old value and the problem line came back. Fix: a local draft that never reads
  a value that follows it (`frontend/src/hooks/useDraftField.ts`). Tests: `curvyo-editor-wasm/tests/codes_review_0170.rs`
  (every text field of the 17 types, placed and pending; the Contact name rule in both versions; an invalid form keeps text
  and the last valid bytes), `frontend/tests/qr_draft_field.test.ts` (criteria 73, 74).
- [x] **R.2** No work per key: the draft is written on blur, Enter and after 400 ms (`draftIdle.ts`); series fields too.
- [x] **R.3** Data group inside Advanced (criterion 61 note). **R.4** Explanatory lines removed
  (`content_problems.rs` scanner lines and `ContentView.help`, `code_checks.rs` note, `STORED_LINE`; criterion 75).
- [x] **R.5** No Convert to paths in a QR block; Object to path converts a series (`text_path.rs`, `series_refused`;
  criterion 76). **R.6** Colours: no defect in the colour rows, see the PR text (they apply only to a code that draws).
