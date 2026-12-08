# ADRs for t049 CNC controllers

Architect, 2026-12-08, for `specification.md` with all four slices built together in one PR on
main (customer 2026-12-08). Fragen 56dm, dgrk and 58ma are designed on their defaults (A, A, A):
no templates, export for all and live only for the GRBL family, GRBL M3 is its own pick that
writes what GRBL writes. Every controller is "Untested on hardware" (criteria 30, 31).
Everything here is a **(Proposal)** unless it quotes a criterion or an ADR.

## ADRs this feature depends on

- **ADR g7d3** (machine-type extension points are descriptor tables) and
  `docs/guides/adding-a-machine-type.md` recipe A: each new dialect is one descriptor file plus
  four adjacent lines in `gcode/dialects/mod.rs` (variant, `ALL`, `mod`, `facts()` arm). Followed,
  not changed.
- **`specs/0161-cnc-output/adrs.md`** CN33 (one writer, per-dialect `Rules`), CN34 (written
  numbers), CN37 (test-only reader), CN38 (what slice 7 stored: format 92, record format 12,
  unknown key reads GRBL with a notice), CN39 (a dialect pick never rebuilds the job).
- **ADR 0097** §4 (record envelope; the CNC record version moves on its own) and §6 (project
  bumps). **ADR 0004** §9 (an older build refuses a newer file by version).

**No new ADR.** No crate, trait, dependency, `unsafe`, host command or plugin surface is added;
the core stays free of I/O (§5, §6). All changes are new values and new variants inside the
descriptor shape g7d3 already decided. The decisions below are dated notes.

## Decisions

**CC1. New `Rules` fields and variants** (`curvyo-cnc-core/src/gcode/rules.rs`; criteria 17 to
21, 25, 26). The writer reads each one with a `match` on the rule, never on the dialect.

| Rule | Type | Values |
|---|---|---|
| dwell | `DwellUnit` gains `Milliseconds` | `G4 P<whole ms>` (3 s is `P3000`). Smoothie, Duet. UCCNC, Masso, Generic take the existing `SecondsWithPoint` (criteria 11, 26). The `==` in `Writer::dwell` becomes a `match`. |
| comment | new `CommentStyle { Parens, Semicolon }` | `(text)` or `;text`. Same character cleaning and line limit as today (criterion 18). Duet `Semicolon` (verify); everyone else `Parens`, Smoothie too, since it reads both. |
| end | new `end: &'static [&'static str]` | The lines after `G0 Z<safe>`, as `preamble` is the lines before. `&["M30"]` today. Smoothie and Duet take the manual's word; an empty list is allowed if a manual has none. No enum: the words are data, like the preamble, and no third shape is invented (§5). **Do not write `M30` on Duet**: in RepRapFirmware `M30` deletes a file (verify). |
| arcs | new `ArcWords { Arcs, Chords }` | `Chords` (Generic only): the writer cuts each arc move into `G1` lines from the written start to the arc end within `FLATTEN_TOLERANCE_MM` (0.004 mm, the toolpath's own flattening budget). This keeps CN39: the job keeps its arcs, `move_lines` counts the chord lines itself. Rejected: export calls `build_job_flat` for Generic. That makes the job depend on the dialect, so a pick would rebuild it. |
| tool change | `ChangeStyle::ManualPause` becomes `ManualPause { stop: &'static str, probe: bool }` | GRBL family and Generic `stop: "M0"`. Smoothie and Duet take the pause word of their manual. In RRF `M0` stops or cancels the job, and the pause words are `M226`/`M291` (verify before accepting a golden). `probe: false` (Generic; Smoothie and Duet unless the manual documents `G38.2` and `G10 L20`): the writer drops the `Probe` and `SetZ` steps whatever the profile's stored `probe` value says. |
| preamble `M453` | **no new field** | Duet's `preamble` is `&["M453", UNITS]` and its existing `note` is the CNC-mode header comment (criterion 21). |

- `Dialect` gains `probe()`, read from `rules.change`. `curvyo-editor-wasm/src/session/cnc/tool_order.rs:174` and `machines/fields.rs:424`
  read it, so Generic shows no probe fields and never writes `G38.2` or `G10`. The
  `manual_change` field stays the "is a pause" fact, and the unit test that ties it to
  `ChangeStyle` is updated.
- `write_frame` keeps `( )`: only `can_send` dialects frame, and all of them are `Parens`.
- Drill: Smoothie, Duet and Generic take the existing `DrillStyle::Plain`; UCCNC and Masso take
  `Canned`, and UCCNC and Masso take `M6(Numbered)`.

**CC2. Hardware status lives on `Dialect`, not `Rules`** (criteria 30, 31). The new field is
`hardware: Option<&'static str>`. `None` means "Untested on hardware". `Some(proof)` is the
controller, machine, date and PR of the real test. This replaces the spec's `hardware_tested:
bool` (Proposal), so the state "flag true without a note" cannot be written at all. Criterion
31's test checks that a `Some` note is not empty and names a date. A public
`OutputFormat::hardware_tested() -> bool` feeds the view. It is not in `Rules`, because the twins
share GRBL's `Rules` (CC3) and would inherit a later GRBL proof. The status words are composed in
the view (pick row, save-dialog type line). `file_type` stays unchanged.

**CC3. GRBL M3 and GRBL-STM are full descriptor files with GRBL's rules** (criteria 2, 3, 4, 9).
`dialects/grblm3.rs` and `dialects/grblstm.rs` each have their own key, label, `file_type`,
`extension` `nc`, `can_send: true`, `manual_change: true` and `hardware`. Both take
`rules: super::grbl::FACTS.rules`, so they cannot drift from GRBL. The table test asserts
`rules == grbl`. A slice-7 test writes each scenario in GRBL and in each twin and asserts the
texts are equal byte for byte. Each twin has its three goldens (the guard of
`extension_points_guard.rs` needs them); they are data, not code. Production edits for the
twins: two files and the four registry lines. Criterion 9 holds; the PR states the count.

**CC4. One project bump, one record bump** (criteria 5, 14, 24, 29).
- **`format_version` 108** for all seven keys `grblm3`, `grblstm`, `uccnc`, `masso`, `smoothie`,
  `duet`, `generic`. The doc block in `curvyo-document-core/src/document.rs` follows the
  wording of version 92. The keys are opaque there and read by the CNC extension.
- **CNC profile record format 14** (`curvyo-cnc-core/src/profile_file.rs`), always written as 12
  and 13 were (CN38). `parse` accepts every known key whatever the record's version.
- **Goldens** (`curvyo-editor-wasm/tests/cnc_page_format_v108.rs`):
  - `cnc_page_v108.curvyo` is `cnc_page_v106.curvyo` plus seven CNC pages. Each page is on its
    own copy of the Generic GRBL router, with one of the new keys and a 50 x 30 mm Profile
    Outside.
  - The test reads each key back and checks the machine line, `fileType`, the extension, whether
    Send is present, and one distinguishing line: `M453` on Duet, a `;` comment on Duet, no `G2`
    or `G3` on Generic.
  - `cnc_page_damaged_v108.curvyo` holds `fanuc` in one copy. It reads as GRBL with the notice
    and is not rewritten on read.
- **Older builds:** a build that stops at 107 refuses both files by version. A build with
  record format 13 skips a record of 14 as `Newer` and never overwrites it. A file of 107 or
  lower opens and exports byte for byte as before (criterion 6; the five existing dialects'
  goldens are unchanged).

**CC5. The test-only reader and the GRBL family on the virtual GRBL** (criteria 13, 17, 22, 4).
- `curvyo-cnc-core/tests/support/gcode_read.rs` stays dialect-agnostic (the `rules.rs` types are
  `pub(crate)`). `words_of` cuts the comment at the first `(` or `;`. Without that, a `;` header
  gives empty numbers and `value('Z')` panics. Dwells stay recorded as written.
- `slice7_goldens.rs` (or a sibling `t049_goldens.rs`) gets these test-side arms, each test data
  like `documented()`:
  - the expected dwell text per dialect;
  - the comment start;
  - the end lines;
  - arcs or chords.
- In the same file, `assert_lines` and c85's comment filter learn `;`.
- `c88` (every dialect writes arcs) excludes Generic, which gets the inverse check of
  criterion 27.
- Criterion 17's "dwell of a drill" has no subject: no Drill writes `G4`. The test reads the
  tool-change dwell only.
- `curvyo-connector-io/tests/grbl_virtual_cnc.rs` adds the six GRBL M3 and GRBL-STM goldens to
  its list. They run to completion like GRBL's. grblHAL stays out, because the virtual GRBL
  answers `M6` with error 20.

**CC6. Golden provenance** (criterion 30's "golden's header comment", Tests section). The writer
writes **no** status line into the G-code. Such a line would change every existing export,
which breaks criterion 6. It would also make criterion 31's flag flip change the files. The
documentation source and "verified by golden files only" are recorded per dialect in `plan.md`
(the spec's Tests section allows it). This needs the product owner to reword criterion 30 (see
the open point below).

## Files the PR touches (central)

`gcode/rules.rs`, `gcode/mod.rs` (dwell, comment, end, chords), `gcode/text.rs` (comment style),
`gcode/manual_change.rs` (stop word, probe), `gcode/dialects/mod.rs` plus seven descriptor files,
`profile_file.rs`, `curvyo-document-core/src/document.rs`, the two editor fact readers of CC1,
`docs/guides/adding-a-machine-type.md` (section 2 Dialect row: `hardware`; recipe A: the twin
pattern).

## Open point (product owner, not the customer)

Criterion 30 asks for the status "in the golden's header comment". As written, this conflicts
with criteria 3, 6 and 31 (CC6). Default: provenance in `plan.md`, no line in the file.
