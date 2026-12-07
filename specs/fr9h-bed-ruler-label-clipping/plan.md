# Plan: bed ruler labels (slices 1 and 2)

Crates: `curvyo-editor-wasm` (`session/fixtures/tape_box.rs` new, `labels.rs`), `curvyo-laser-core`
(re-export of `TAPE_BAND_MM`, no new API), frontend (`FixtureLabels.tsx` draws only).

## Decisions
- **Text-box size (open point 1):** no font measuring. One constant pair in `tape_box.rs`:
  11 px height, 7 px advance per character (digit or minus; rounded up from the tabular digit
  advance so a text is never taken as narrower). The session also owns the host offsets (2 px
  along the tape, 1 px across) and sends the **top left corner of the box** as the label's `x`,
  `y`; the frontend applies no transform to a tape number. The offsets therefore live only in Rust.
- **Origin corners (open point 2):** the rule is geometric (frame and bands in screen space), so it
  does not depend on the origin; the numbers' texts follow the layout. Tests cover all four corners.
- **Bands (criterion 1 vs 5):** criterion 1 says "outside every other band", criterion 5 shows "0"
  and the far number on the bottom/top tape, which lie beside the left/right band. Both hold only
  if the top and bottom numbers are not kept off the left and right bands. Rule built: left and
  right numbers keep off every other band; top and bottom numbers keep off the other horizontal band.

## Tasks
- [x] Text-box arithmetic and fit rule, pure (`tape_box.rs`) - criteria 1, 3, 4
- [x] `tape_labels` uses it; ticks and layout untouched - criteria 1, 2, 7
- [x] Tests: example lists and sweep (corners x 16 tape sets x 4 zooms x 3 beds) - criteria 5, 6, 8
- [x] `0102` criterion 17 amended - criterion 6

## Slice 2: grid padding (criteria 9 to 12), Frage 9xq3 A
Crates: `curvyo-laser-core` (`GridPadding`, `GridArea`, `layout`, `Lattice`, `grid_spec`),
`curvyo-document-core` (format 107, the label `set_grid_padding`), `curvyo-editor-wasm`
(`fixtures/params.rs`, `commands.rs`, `draw.rs`, `snap.rs`, `labels.rs`, `tape_box.rs`, `view_json.rs`),
frontend (`FixtureBody.tsx`, `fixturesView.ts`).
- Storage **(Proposal, lead)**: additive keys on the grid fixture's params, absent reads 0, written
  only while non-zero; the project `format_version` is 107 (every save writes the current number, as
  for 104 and 106, no lazy bump: nothing is written on open).
- The layout is made over the inset (the bed minus the padding, each side at most half the extent) from
  the inset's own corner and moved into place; the page frame stays the bed.
- [x] Layout, lattice and stored read with the unit tests in `grid_layout.rs`, `fixture_stored.rs` - criteria 10, 11
- [x] Field, limit with notice, one step "Set grid padding", key removed at 0 (`padding_tests.rs`) - criteria 9, 11
- [x] Bands, ticks, snap lines and tape numbers follow the inset (`tape_box.rs`, `padding_tests.rs`) - criteria 10, 12
- [x] Golden `fixtures_grid_padding_v107.curvyo` and the file without keys - criterion 11
- [x] Padding disclosure in the grid row, decoder and contract JSON - criterion 9

