# Plan for cb8k Optimise for laser, slice 1: the Laser grey step and its use in the presets

Implementer, 2026-12-15. Slice 1 only (criteria 1 to 17); slice 2 (criteria 18 to 28) is a later run and
builds on `image_picture_kind.rs` and `Analysis::chroma` from here. Method and numbers: `adrs.md` L1, L2, L4, L5.

## Affected crates/modules
- `curvyo-image-core`: new `adjust_laser_grey.rs` (the step, run in bands); `adjust_step.rs`
  (`PixelStep::LaserGrey`); `adjust_run.rs` (Laser grey is the grey turn; `step_bytes` at index 0);
  `adjust_analysis.rs` (`Analysis::chroma`); goldens `laser_grey_isoluminant`, `laser_grey_patches`.
- `curvyo-laser-core`: `image_adjust_kinds.rs`, `image_adjust_fields.rs`, `image_adjust_field_specs.rs`
  (the kind and its two fields); `image_adjust_resolve.rs` (`pixel_steps` folds Channel mix and moves
  Laser grey up, L2); new `image_picture_kind.rs` (the colour check; slice 2 adds the kind rule);
  `image_preset.rs` (`derive` adds Laser grey on coloured pictures); preset goldens.
- `curvyo-document-core`: feature `image.laser_grey` v1 Readonly (`features.rs`, `features_used.rs`),
  golden `tests/fixtures/image_laser_grey_v1.curvyo`.
- `curvyo-editor-wasm`, `frontend`: the step kind in the view contract, the row's field widths, the glyph.
- Docs: ADR 0073 and 0072 amendments with index rows; `docs/design-system.md` and `docs/ui-elements.md`
  rows (last commit).

## Tasks
- [ ] 0. Step 0 measurements (`adrs.md` L7), results below.
- [ ] 1. `adjust_laser_grey.rs`: L1 in exact `i64`, square window of running sums, band-wise run; unit
  tests reproduce the L1 table and the red/green row (AC 4, 5, 6, 7).
- [ ] 2. Runner: Laser grey is `first_grey`; no `of_rgba` shortcut for it; `advance` does not turn the
  channels grey before it; the base grey is `grey_of` / `mixed_grey` (AC 3, 4); band-wise equals one-shot
  (AC 15); `step_bytes` counts 8 x for a channel-building grey turn at index 0 (L2 memory).
- [ ] 3. Goldens `laser_grey_isoluminant` and `laser_grey_patches` (inputs and outputs, PNG), native and
  wasm32 byte-identical (AC 8).
- [ ] 4. `Analysis::chroma`, filled in the full-picture pass (AC 9, 16).
- [ ] 5. laser-core kind `laser_grey`: fields `radius_um` 50 to 20,000 (0.05 to 20.00 mm), `contrast_pct`
  0 to 100, defaults 4 x Interval and 60 (AC 1, 2).
- [ ] 6. `pixel_steps`: an enabled Laser grey drops every Channel mix, takes the first one's weights as
  `base`, and runs before the first tone step that is not Denoise (AC 1, 3).
- [ ] 7. `is_coloured` and `derive` with criterion 9's numbers (AC 9, 10, 12).
- [ ] 8. Criterion 5 dot densities with Jarvis, criterion 7 order, budget test (AC 5, 7, 16).
- [ ] 9. Preset goldens regenerated for coloured pictures only; `preset_quality.rs` passes (AC 11, 12).
- [ ] 10. document-core feature `image.laser_grey`, golden, older-reading test (AC 13).
- [ ] 11. editor-wasm and frontend: add-toolbar button, row, fields, glyph (AC 1, 2, 14, 17).
- [ ] 12. ADR 0073 and 0072 amendments with index rows.
- [ ] 13. `docs/design-system.md` and `docs/ui-elements.md` rows, own last commit (AC 17).

## Decisions (Proposal)
- P1. Fold rule (L2): Channel mix steps and the first enabled Laser grey are taken out of the tone list;
  Laser grey is put back before the first remaining tone step that is not Denoise, but never later than
  where it was stored. A second enabled Laser grey stays where it is and is the identity on the grey.
- P2. Range text in the field style of the other steps: "Radius is 0.05 to 20.00 mm.", "Colour contrast is
  0 to 100 %.".
- P3. Work units of Laser grey: 12 per pixel (L2), calibrated in step 0.

## Step 0 results
(filled in while building)

## Validation
Unit tests of the L1 table; image-core goldens natively and with
`cargo test --target wasm32-unknown-unknown -p curvyo-image-core --test adjust_goldens`; preset goldens
diffed (grey pictures unchanged); thread CPU budget test; document-core golden with the older reading.
