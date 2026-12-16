# Plan for cb8k Optimise for laser: slice 1 (the Laser grey step and its use in the presets) and slice 2 (Laser (auto), the Remove background toggle, the Expert row)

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
- [x] 0. Step 0 measurements (`adrs.md` L7), results below.
- [x] 1. `adjust_laser_grey.rs`: L1 in exact `i64`, square window of running sums, band-wise run; unit
  tests reproduce the L1 table and the red/green row (AC 4, 5, 6, 7).
- [x] 2. Runner: Laser grey is `first_grey`; no `of_rgba` shortcut for it; `advance` does not turn the
  channels grey before it; the base grey is `grey_of` / `mixed_grey` (AC 3, 4); band-wise equals one-shot
  (AC 15); `step_bytes` counts 8 x for a channel-building grey turn at index 0 (L2 memory).
- [x] 3. Goldens `laser_grey_isoluminant` and `laser_grey_patches` (inputs and outputs, PNG), native and
  wasm32 byte-identical (AC 8).
- [x] 4. `Analysis::chroma`, filled in the full-picture pass (AC 9, 16).
- [x] 5. laser-core kind `laser_grey`: fields `radius_um` 50 to 20,000 (0.05 to 20.00 mm), `contrast_pct`
  0 to 100, defaults 4 x Interval and 60 (AC 1, 2).
- [x] 6. `pixel_steps`: an enabled Laser grey drops every Channel mix, takes the first one's weights as
  `base`, and runs before the first tone step that is not Denoise (AC 1, 3).
- [x] 7. `is_coloured` and `derive` with criterion 9's numbers (AC 9, 10, 12).
- [x] 8. Criterion 5 dot densities with Jarvis, criterion 7 order, budget test (AC 5, 7, 16).
- [x] 9. Preset goldens regenerated for coloured pictures only; `preset_quality.rs` passes (AC 11, 12).
- [x] 10. document-core feature `image.laser_grey`, golden, older-reading test (AC 13).
- [x] 11. editor-wasm and frontend: add-toolbar button, row, fields, glyph (AC 1, 2, 14, 17).
- [x] 12. ADR 0073 and 0072 amendments with index rows.
- [x] 13. `docs/design-system.md` and `docs/ui-elements.md` rows, own last commit (AC 17).

## Decisions (Proposal)
- P1. Fold rule (L2): Channel mix steps and the first enabled Laser grey are taken out of the tone list;
  Laser grey is put back before the first remaining tone step that is not Denoise, but never later than
  where it was stored. A second enabled Laser grey stays where it is and is the identity on the grey.
- P2. Range text in the field style of the other steps: "Radius is 0.05 to 20.00 mm.", "Colour contrast is
  0 to 100 %.".
- P3. Work units of Laser grey: 12 per pixel (L2), calibrated in step 0.
- P4. The contract fixture `laser_grey_step` shows a Laser grey row; the add-toolbar lists change in every
  fixture that shows them.
- P5. `docs/ui-elements.md` gets no row in slice 1: its rows of `ux-notes.md` §6 (toggle, Expert row) are
  slice 2's.

## Step 0 results (2026-12-15)
- (a) `adjust_laser_grey_tests.rs` reproduces `lg2.py` exactly: every row of the L1 table at 30, 60 and
  100 %, among them the red/green row `78 103 127 151 | 0 0 5 30`. No constant was tuned (factor 40 and
  3/8 as in L1).
- (b) Thread CPU, native release, 4 Mpx (`adjust_budgets::the_laser_grey_step_stays_within_its_budget`):
  Laser grey r = 4: 55 ms, r = 40: 56 ms (limit 300); 2 Mpx mip r = 4: 19 ms (limit 100); the Photo stack
  with Laser grey 454 ms (limit 1.5 s; without it 412 ms); the analysis with its chroma pass 18 to 23 ms
  (was budgeted 150 ms; the chroma pass is one more read of each pixel). 12 work units a pixel fits
  (about 14 ns a pixel against Denoise's 24 units at 32 ns). **wasm not measured**: there is no wasm
  CPU-time harness for image-core; the native numbers leave 5 x headroom.
- (c) **Not done on a real photo**: the repo holds no colour photo with a clean licence and none was
  added. Measured instead at Photo 50 (Radius 0.40 mm, 60 %): the `0135` photo golden moves 0 levels on
  average (its colour cast is uniform), the graphic and pen goldens 0, the isoluminant and patches
  pictures 1. The limit 25 stays; the lead or the tester should check it on a CC0 photo.
- (d) Slice 2.
- (e) Criterion 5, 400 x 400 px at 40 mm, Jarvis, edge bands 1 to 4 px (mean grey, dots per mille):
  control (255,0,0)/(0,76,0) 54/54, 785/795; (220,60,60)/(60,107,60) 94/94, 638/627. With the step at its
  defaults: 114.75/8.75, 485/1000 (106 levels, 51.5 points); 132/56, 404/835 (76 levels, 43.1 points).
  Photo at Strength 50: 255/3, 0/994 on both pairs (Levels stretches the two greys apart).
- Preset goldens: only the photo picture's JSONs (Photo, Dot raster, Newspaper at 0, 50, 100) gain the
  step; every dot map and the graphic and pen goldens are unchanged byte for byte.

## Validation
Unit tests of the L1 table; image-core goldens natively and with
`cargo test --target wasm32-unknown-unknown -p curvyo-image-core --test adjust_goldens`; preset goldens
diffed (grey pictures unchanged); thread CPU budget test; document-core golden with the older reading.

# Slice 2: Laser (auto), the Remove background toggle, the Expert row (criteria 18 to 28)

Implementer, 2026-12-15. Method and numbers: `adrs.md` L3, L4, L5, L6; `ux-notes.md` §2 to §6.

## Affected crates/modules
- `curvyo-image-core`: `Histogram::otsu_classes` (`adjust_analysis.rs`); golden picture `kind_stamp.png`.
- `curvyo-laser-core`: `image_picture_kind.rs` (`PictureKind`, `picture_kind`); `image_preset.rs`
  (`Preset::LaserAuto` first in `ALL`, `resolve`, `of_kind`, `behind_expert`, cell "Dot raster"); goldens
  in `tests/adjust_goldens.rs` (`laser_auto_mask.txt`), native and wasm32.
- `curvyo-document-core`: feature `image.preset_laser_auto` v1 Readonly, golden
  `tests/fixtures/image_preset_laser_auto_v1.curvyo` with the older-build reading.
- `curvyo-ui-core`: `pick_preset_for` (`image_adjust_edit.rs`); new `image_adjust_toggle.rs` (the toggle as
  a view of the stack).
- `curvyo-editor-wasm`: the pick with the analysis, `set_background_toggle`, `ai_result_current`; the view
  (rows behind Expert, `open_group`, the kind line, `background`, no Remove background row or button
  under Laser (auto)); `import_commit.rs` (a new picture on a laser page starts on Laser (auto)).
- `frontend`: `PresetStrip` (three rows, the open-group bar), `BackgroundToggle.tsx`, `AiSteps`
  toggle flow, the decoder.

## Tasks
- [x] 14. `otsu_classes` with the threshold of `otsu()`; `picture_kind` test first on histograms, then on
  the goldens: photo Photo, graphic Graphics, pen Line art, `kind_stamp` Black and white, the isoluminant
  pair, the 54/57 pair and a coloured logo Graphics (AC 18).
- [x] 15. `Preset::LaserAuto`: `resolve`, `derive` of the resolved preset; Laser (auto) equals the preset
  of its kind on the four goldens at Strength 0, 50, 100, JSON and dot map byte for byte, also on wasm32
  (AC 19).
- [x] 16. Golden `laser_auto_mask`: the stand-in mask on the photo golden runs last, background burns
  nothing (AC 23).
- [x] 17. document-core feature `image.preset_laser_auto`, golden, older reading (AC 28).
- [x] 18. ui-core `pick_preset_for` and the toggle functions; Make editable keeps the mask step (AC 19,
  20, 21).
- [x] 19. editor-wasm: pick, kind line, toggle view and command, Expert row, hidden row and button under
  Laser (auto); contract fixtures `laser_auto_toggle`, `laser_auto_consent`, `dot_raster_open` (AC 19 to
  24).
- [x] 20. Import onto a laser page starts on Laser (auto) in the import's one step; a drawing page stays on
  Expert (AC 27).
- [x] 21. Frontend: three strip rows, the open-group bar, the toggle with its consent and state rows; the
  `AiSteps` flow writes nothing before Download, makes no request before it, runs no Run on a current
  stored result, and Off cancels (AC 21, 22, 24).
- [x] 22. ADR 0073 amendment; `docs/design-system.md` and `docs/ui-elements.md` rows, own last commit
  (AC 28).

## Decisions (Proposal)
- P6. The pick takes the analysis from the picture cache; when the bytes cannot be read, a pick of Laser
  (auto) writes the Preset only (no dither).
- P7. The page of a new picture is the page under its centre, else the active page; only pictures from
  outside (`Planned::Image`) start on Laser (auto): pictures inside an SVG or a LightBurn project, and a
  paste of the picture copied last in Curvyo (the `paste_mask` fingerprint), keep Expert.
- P8. The toggle stands for the first switched-on Remove background step, else the first one; Off switches
  every one off. While the toggle asks for consent, a second press dismisses it (no write).
- P9. `ALL` is in strip order: Laser (auto), Photo, Graphics, Black and white, Line art, Expert, Dot raster,
  Newspaper; `PRESET_BREAK` is after Graphics and Expert.
- P10. Off cancels a running download or Run (`ux-notes.md` §3 P4) in the host flow, then writes the off.

## Measurements (2026-12-15)
- Kind detection: 2.8 µs a call, native release (a one-off timing of `picture_kind` on a 1 Mpx
  histogram, not a guard): far below the 5 ms of AC 18; it reads the histogram only, never the pixels.
- Laser (auto) goldens and `laser_auto_mask`: byte-identical natively and on `wasm32-unknown-unknown`
  (`cargo test --target wasm32-unknown-unknown -p curvyo-laser-core --test adjust_goldens` with
  `wasm-bindgen-test-runner`).
- Open from slice 1: AC 7's real colour photo (step 0 c), measured in slice 5.

## Changed `0135` tests (as "Changes to 0135" lists)
- `curvyo-editor-wasm/tests/acceptance_0135_tester.rs` `c1_the_group_shows_...`: strip keys in the new order
  with Laser (auto) first and Expert before Dot raster and Newspaper; cell "Dot raster"; Photo's tooltip
  at index 1 (criterion 25).
- `curvyo-editor-wasm/src/session/image_adjust/tests.rs` `c1_...`, `c27_...`, `c29_...`,
  `the_pictures_dither_strip_...`: cell indexes of the new order, 8 cells, "Dot raster".
- `curvyo-laser-core/tests/acceptance_0135_tester.rs` oracle `expected_steps`: an arm for Laser (auto)
  (never in its preset list; nothing loosened).
- `frontend/tests/adjustmentsView.test.ts` Photo test: six cells with Photo (criterion 24); the fixture list
  gains the three new states.
- The contract fixtures of `adjustments_view/` regenerate for the new cells (`open_group`, `background`).

# Slice 3: Value fields and a live picture (criteria 29, 30; customer review of PR #703)

## Why the picture did not follow (criterion 30)
Two causes, both in the host:
1. Every step field was an `EntryField` with `commitOnBlur`: Up and Down only changed the typed
   text, nothing was written before Enter or blur.
2. The canvas look of an adjusted picture is queued only while a frame is drawn
   (`look.rs` `look_image_into`, called from `draw_into`) and made in the host's ticks
   (`advance_job` → `advance_tick`). `useJobTicks` asks `job_pending()` once, in the effect right
   after the sync, which runs before the next animation frame draws. With no stale laser job (a
   drawing page, or a picture in no Image operation) the look was not queued yet, no tick loop
   started, and the look waited for the next sync, so for "a further action". On a laser page the
   stale job's ticks happened to pick the look up. The Rust test
   `c30_an_edit_queues_its_look_only_when_a_frame_draws` pins the session side of this.

## Where the wait lives: the host (TS), not the session
The recompute is started by the host's ticks (`useJobTicks`) and the session has no clock (callers
pass time in), so the 1000 ms wait is a host timer: `lib/pictureWait.ts` `PictureWait` with an
injected `setTimer`/`clearTimer` (as `StaleMarkTimer`). While it waits, `useJobTicks` starts no
tick loop (the job's and the look's: `advance_tick` works the job first, so the look cannot be
held alone); the frame keeps drawing the last made look (`look.shown`), so the old picture stays.
When it fires it syncs, and the ticks start. The tick loop now also runs for two frames after a
sync with nothing pending (`idleTick`), so a look queued by the next draw is picked up (cause 2).

## Affected modules
- `curvyo-editor-wasm`: `StepFieldView` gains `min` and `max` in the shown unit (Resize: the
  working width; Crop: the range as it stands, `curvyo_ui_core::crop_range` made public); contract
  fixtures `adjustments_view/` regenerated.
- `frontend`: `lib/adjustTrack.ts` (bar mapping, steps), `AdjustValueField.tsx` (the Value field
  with one write per gesture), `AdjustStepRow.tsx`, `AdjustmentsGroup.tsx`, `DitherStrip.tsx`
  (the picture's fields only), `AdjustStrength.tsx` (one Value field), `lib/pictureWait.ts`,
  `lib/jobTicks.ts`, `hooks/useJobTicks.ts`, `hooks/useAdjustments.ts`, `adjustmentsView.ts`.

## Tasks
- [x] 23. Rust: `min`/`max` on `StepFieldView`; test that every field's range is the spec's and
  Resize/Crop follow the picture and the crop (AC 29).
- [x] 24. Rust: test of cause 2, `c30_an_edit_queues_its_look_only_when_a_frame_draws` (AC 30).
- [x] 25. Frontend tests first: the group renders only Value fields (no `role="slider"`, no input)
  with each field's range; wheel notch one step, Shift+wheel the large step; the bar mappings
  (AC 29). `PictureWait` with a fake clock: three changes 500 ms apart recompute once, 1000 ms
  after the third; a step switch at once; `idleTick` keeps two frames (AC 30).
- [x] 26. `adjustTrack.ts`, `AdjustValueField.tsx`; step fields, the picture's dither fields and
  Strength as Value fields; "Gentle"/"Strong" gone (AC 29).
- [x] 27. `PictureWait`, `useAdjustments` defers value edits and releases structural ones,
  `useJobTicks` waits and keeps two idle frames (AC 30).
- [x] 28. Changed tests of 0135 and cb8k; `docs/design-system.md`, `docs/ui-elements.md` §9, §10,
  own last commit.

## Decisions (Proposal)
- P11. One write per gesture: a drag or a click writes at its end, a run of arrow keys or a wheel
  burst at its key-up (the wheel's key-up comes 350 ms after the last notch), a typed value at
  Enter. Strength keeps its hold/release, so its derived line follows a drag.
- P12. Bar mappings: logarithmic for the radii (Laser grey 0.05 to 20 mm, Local contrast 0.2 to
  20 mm, Sharpen 0.05 to 5 mm), Contours Line width (0.05 to 2 mm), Gamma (0.10 to 4.00) and
  Resize Width (16 px to the picture's width): there the useful values sit in the first percent of
  a linear bar. Channel mix's -200 to 200 % is a signed bar from its zero mark. All others linear.
  Wheel and arrow steps stay linear: one step of the field's decimals, Shift ten.
- P13. No reset slot on these fields (as the operation settings numbers, Frage 438 A).
- P14. Waits 1000 ms: a field value, Strength, a Curves point, Stretch, a Channel preset and the
  picture's dither fields. At once: a preset pick, Make editable, Restore original, a step's power
  toggle, and everything that changes the stack's shape (add, remove, move, paste, the dither
  mode, Own/Follow).
- P15. The picture's dither field ranges are mirrored in `adjustTrack.ts` (3 fields, the session's
  messages, as `settingsTrack.ts` does for the operation numbers); the step fields' ranges come from
  the session.
- P16. While the picture waits, the laser job's ticks wait too (one gate; see above); the Before
  and after pane's reduced live picture is still read with each sync.
- P17. The Before and after pane keeps its last view while the picture waits (its reduced After is
  built on read), unless the pane's own command (open, close, Split) changed it; the end of the
  wait reads it once.

## Changed tests (slice 3)
- `frontend/tests/acceptance_0135_tester.test.ts` c26: the keys and the bar on Strength's Value
  field track (same numbers); the slider-only "a" and "Enter" give no step assertions are gone
  (a Value field types on digits and opens typing on Enter).
- `frontend/tests/adjustText.test.ts`: the Strength slider helpers' tests moved onto
  `adjustTrack.ts` (step 1, large 10, ends, bar round trip); Home, End and "a" are in the 0135 test.
- `frontend/tests/adjustmentsView.test.ts`: the fixture list gains `every_number_step`.
- `frontend/tests/cropBar.test.ts`: its field data carries `min` and `max`.
- `curvyo-editor-wasm/src/session/image_adjust/contract_tests.rs`: state `every_number_step`; the
  `adjustments_view/` fixtures regenerated (`min`, `max` on every field).
- `frontend/tests/browser/image-adjust.cjs`, `image-adjust-tester.cjs`: Strength and the step
  fields as spinbuttons, typing through Enter (not run; image-adjust.cjs's preset list predates
  Laser (auto)).

# Slice 4: the picture block moves onto the Image operation (criteria 31 to 39, Frage g4m3 A)

Fragen 4tg3 and gppv are built with their defaults (A, A): an import assigns nothing, and a
selection never unfolds an operation row or switches tabs.

## Affected modules
- `curvyo-editor-wasm` `session/image_adjust/`: `picture_rows.rs` (new: the open picture row, session
  state, and the order an unfolding Image row opens a picture in), `pictures_view.rs` (new: the
  Pictures part of an unfolded Image row and the summary), `pointer.rs` (new: the Style tab pointer
  and the jump), `picture.rs` (`adjust_target` prefers the open row; the row's operation is the shown
  one), `view.rs` (no state line).
- `curvyo-editor-wasm` `session/operations/`: `view_json.rs` gains one field `pictures`;
  `tools.rs` keeps the order of the opened picture on unfold; `index.rs` gains an uncached build of
  another page's leaves for the pointer.
- `curvyo-laser-core`: `dither_short_name` (pub, the Image row's short dither names, the summary
  reuses them; additive API, named for the architect).
- `frontend`: `PicturesPart.tsx` (new), `AdjustmentsPointer.tsx` (new), `OperationBody.tsx`,
  `OperationsSection.tsx` (wiring only), `StyleSection.tsx`, `AdjustmentsGroup.tsx` (the clone
  override row, the picture's name), `lib/operationsView.ts`, `lib/adjustmentsView.ts`, the
  bindings in `wasm_image_adjust.rs`.

## Tasks
- [x] 29. Rust tests first: the open row selects its placement (image, clone, placed page) and
  `adjust_target` is the row's picture, also for a placed-page member; opening one folds the other;
  opening and folding are no history step; a canvas selection of one picture of the unfolded Image
  row opens its row, another selection leaves the rows; the four rules of the unfold order (AC 33,
  34).
- [x] 30. Rust: the open row's operation is the shown one: derived numbers and Make editable at
  that row's Interval, the pane's operation preselected (AC 35).
- [x] 31. Rust: the Pictures part of an unfolded Image row: rows in Layers order (own leaves top
  first, then placed-page members), a clone and a second placement rows of their own, absent with
  only gradient fills; the summary texts; an unreadable picture not openable; Stored results once
  (AC 31, 32, 36).
- [x] 32. Rust: the state line is gone from the group (AC 33); contract fixtures regenerated.
- [x] 33. Rust: the pointer view in each state and the jump's effects with an unchanged history;
  no pointer for a default picture without a laser page (AC 37, 27).
- [x] 34. Frontend tests first (node): the Pictures part (list name, rows, summary, chevron, open
  block inside the open row only, the operation's strip labelled "Dither for gradient fills" and
  never adjacent to a picture's strip), the roving list keys, Escape to the picture row, the
  pointer's lines and button (AC 31, 32, 36, 37, 38).
- [x] 35. Frontend: `PicturesPart`, the pointer in the Style tab, the clone override row in the
  block, the jump's focus (AC 31 to 38).
- [x] 36. `docs/ui-elements.md` rows, changed tests listed below, gate (AC 39).

## Decisions (Proposal)
- P18. The open picture row is session state `(operation, picture node, placement)`. While it is
  open on the active laser page, every adjustment command and view acts on its picture; otherwise
  the selection rule of `0135` stays (drawing-page tests and Copy/Paste keep working).
- P19. A canvas selection is told from the row's own by `ObjectSelection::changes()`: the row keeps
  the count of the selection it made; a later selection of exactly one picture of the unfolded
  Image row opens that row.
- P20. The summary's Grey has no range ("Laser (auto) · Grey"): the range is the operation's
  (Lowest power to Power), and the pointer has no operation.
- P21. The jump uses `activate_page_in_place` (no pan) and the reveal of a check button (an
  unfolded row stays unfolded); the host then selects, scrolls and focuses as a check's button.
- P22. Inside a row the group uses the row's operation even when the pane picks another; the pane
  shows its own pick (criterion 35).

## Changed tests (slice 4)
- `image_adjust/tests.rs` c1, c27, c12 and `tests/acceptance_0135_tester.rs` c27: the state line is
  gone (criterion 33); c27 reads the pointer's "Not in an Image operation" instead (E9).
- `image_adjust/ai_tests.rs` and `tests/acceptance_0135_slice3_tester.rs` c66: the Stored results
  line is read from the Pictures part, not the group (criterion 32).
- `adjustments_view/` fixtures without `state_line` and `stored_results`; `operations_view/`
  `options_image*.json` gain the Pictures part; new `pictures_view/` fixtures.
- `frontend/tests/adjustmentsView.test.ts`: no `storedResults` on the group;
  `machine_families_recheck.test.ts`: a row carries `pictures`.
- Not run, stale: `frontend/tests/browser/image-adjust*.cjs` still open the group in the Style tab
  and assert "Not engraved yet".

## Not built (open points)
- Criterion 38: the full Tab walk and the consent cancel on folding (the toggle's unmount
  dismisses it, as built in slice 2) are not tested in a browser.
- Criterion 34: a row opened by a canvas selection is not scrolled into view; the output group's
  check button (`reveal_operation_row`) does not run the unfold order.
- P11: the accent bar still runs the full row height; Crop on the canvas is not yet hidden for a
  placed-page member (the row carries `placed`).
- Criterion 32 deviation (P20): the summary's Grey has no range ("Grey", not "Grey 10–35 %").
- Cost: `adjust_target` now reads the unfolded Image row's leaves (cached) and statuses on each
  call; the pointer reads every other laser page's leaves uncached on each sync. Memoise
  `page_pictures` per drawing read if a CPU-time test or the demo shows it.
- `operations/view_json.rs` is 505 lines (+6 for the `pictures` field), to justify in the PR.
- Public API for the architect: `curvyo_laser_core::job::dither_short_name`,
  `curvyo_ui_core::{picture_summary, SummaryFacts, SummaryOwner}`.

# Slice 5: Photo gets stronger toward Strength 100 (criterion 40, Frage y9kv A)

## Tasks
- [x] Preview harness `curvyo-laser-core/tests/photo_preview.rs` (`#[ignore]`, `PREVIEW_DIR`):
  each portrait at 600 px, Laser (auto) and Photo at Strength 0, 50, 100, original grey,
  adjusted grey and Jarvis dots side by side (criterion 40).
- [x] `image_preset_photo::photo_steps` (own module, `image_preset.rs` stays below 500 lines):
  the `0135` numbers on 0 to 50, then on to the strong end (criterion 40); S0 and S50
  byte-identical (goldens unchanged).
- [x] `preset_quality.rs`: shadows lifted and more detail at 100 than at 50 on a 200 px
  portrait (criterion 40, 0.3 s in debug); criterion 7 on both colour portraits.

## Findings (Proposal)
- Today's 100 end was darker than 50: the median target 42 % on a light-background portrait
  (median 177, mostly background) gave Gamma 0.12 and crushed hair and sweater. The strong end
  aims the median at 78 % (Gamma 0.50 light, 1.75 wall, 0.63 grey portrait).
- Lead review of the first tune (median 78 %, Gamma free, CLAHE 30 x at 60 %): the wall
  portrait washed out (Gamma 1.75, dark hair light grey). Now the Gamma above Strength 50 stays at
  or below max(Gamma at 50, 0.85): wall 0.85, light 0.50 and grey 0.63 unchanged. A cap of 1.25
  still washed the hair out; 0.85 keeps its depth.
- CLAHE at 30 x Interval also lifted dark hair (each small tile is equalised on its own) and left
  blotches in the flat background; 50 x Interval at Amount 50 % keeps hair dark and the
  background calmer while skin, freckles and knit stay crisp.
- A three-point mapping (0, 50, 100) for Photo only, so S0 and S50 keep their bytes; the other
  presets stay linear.
- Criterion 7 on a real colour photo (step 0 c): Laser grey 0.4 mm, 60 % moves the two colour
  portraits by 0.13 and 0.12 levels on average (largest 14 and 16): well inside 25.

## Changed tests (slice 5)
- `adjust/preset_photo_s100.{json,txt}` regenerated; S0 and S50 unchanged.
- `acceptance_0135_tester.rs` c31_to_c37: the Photo reference runs on above Strength 50.
- Unit tests: the Photo Strength test moved to `image_preset_photo` (two pieces, the Gamma cap);
  the Levels test at 100 checks Dot raster's 2/98 clip; the Stretch test moved to
  `image_preset_levels`.

# Slice 6: Auto always on, the Advanced fold (criteria 41 to 51, Fragen gk7r B, gtga B)

## Affected modules
- `curvyo-ui-core`: `image_adjust_auto.rs` (new: the Laser (auto) start, "default adjustments"),
  `advanced_changed.rs` (new: the changed marker's description).
- `curvyo-editor-wasm` `session/image_adjust/`: `mod.rs` (Restore original to Laser (auto)),
  `view.rs` (`restore_enabled`, `changed`, `busy_rows`), `pointer.rs` (criterion 50's term);
  `session/operations/`: `auto_start.rs` (new: the pictures an Image assignment starts on Auto),
  `assign.rs`, `kind_press.rs` (the writes join the assignment's one step).
- `frontend`: `AdjustmentsHeader.tsx` (new: the header with the Advanced disclosure),
  `AdjustmentsGroup.tsx` (folded and open parts), `lib/advancedFold.ts` (new: the auto-open and
  the session state), `PicturesPart.tsx` and its provider (the state above the group),
  `lib/adjustmentsView.ts` (two fields).

## Tasks
- [x] 37. Rust tests first: "default adjustments" (a damaged preset or stack is not default) and
  the Laser (auto) start write (AC 48 to 50).
- [x] 38. Rust: Restore original sets Laser (auto), Strength 50, the kind's dither from the
  Floyd-Steinberg defaults, an empty stack, one step "Restore original"; greyed while so; a
  clone gets its own set; the dots equal criterion 19's; Expert + Floyd + no steps equal `0123`
  (AC 49, 50).
- [x] 39. Rust: the Select bar's Image button (reuse and new), a tick, a drag and a number key
  move a picture at default adjustments into Laser (auto), Strength 50 in the assignment's one
  step; a clone, a second assignment, an adjusted picture and a non-Image operation write
  nothing (AC 48).
- [x] 40. Rust: the view's `changed` ("Changed: Preset, Dither, 3 steps") and `busy_rows`
  (AC 43, 46); contract fixtures regenerated.
- [x] 41. Frontend tests first (node, SSR): folded and open DOM per preset, a clone and an
  Expert picture with steps; the disclosure's ARIA and the marker; the auto-open and the
  fold-cancel decisions as pure functions (AC 41 to 47).
- [x] 42. Frontend: the disclosure, the folded parts, the busy rows, the app-session state above
  the group, auto-open for Expert, folding cancels a step row's consent (AC 41 to 47); existing
  renders open Advanced first (AC 51).

- [x] 43. Customer bug 2026-12-16 (criterion 48 amendment): a selected linked clone of an image
  that follows an original at default adjustments starts on Laser (auto) as its own set in the
  assignment's one step (`operations/auto_start.rs`); the original is untouched. Paths that put a
  picture into an Image operation: the Select bar's Image press (`kind_press.rs`), tick, drag
  onto a row and number key (`assign.rs` `write_targets`); Place on…, a selection drop, a page
  drag and Paste assign nothing. Kept exclusions: Own clone, clone of an adjusted original,
  second assignment, placed-page frame and members, cloned-group members (no own register).
  Tests: `acceptance_cb8k_tester.rs` `c48_a_placed_clone_…`, `c48_a_clone_already_assigned_…`;
  `slice6_tests.rs` `c48_what_does_not_start_on_laser_auto` now expects the clone's own start.

## Decisions (Proposal)
- P23. The interval of the operation entered is moot for criterion 48: Laser (auto) resolves to
  Photo, Graphics, Black & white or Line art, whose dithers have no mm field; the pick uses
  `PICK_INTERVAL_UM`.
- P24. Criterion 48 reaches the image leaves of a selected group too (the group rule assigns
  them); a placed page's members never. Clones: see task 43.
- P25. A picture whose bytes cannot be read: Restore and the assignment write Laser (auto),
  Strength 50 and the Floyd-Steinberg defaults (no kind to resolve).
- P26. "Failed" (criterion 46) is a row whose model state is Unreachable, Withdrawn, No storage or
  Checksum, or whose last Run was refused.
- P27. "Default adjustments" excludes a damaged preset or stack (they read as Expert and empty,
  but an assignment must not overwrite them).

## Customer review (2026-12-16, screenshot of the open picture row)
- The block overflowed the row's right edge: the Pictures part now ends at the row's right
  padding, `min-w-0` down the block, Strength 228 px in the block, step bodies shrink.
- The white bar beside the blue unfolded row (the Operations list's scrollbar track) is gone:
  `.operations-list` has a thumb and no track.
- Tighter: 2 px gaps inside the block; no second "Adjustments" above the clone's switch.
- The properties panel is 290 px (was 280; `PANEL_WIDTH_PX`, design-system rows).
- Browser-only: no node test measures overflow (server renders have no layout).

## Changed tests (slice 6)
- Helpers `image_adjust::tests::image_op` and `contract_tests::engraved` put the picture back at
  default adjustments after the assignment (criterion 48 would start it on Laser (auto)); the
  `0135` tests start from the untouched original (criterion 50). `untouched_image_op` keeps it.
- Restore original (criterion 49): `tests.rs` c1, c59; `cb8k_tests.rs` c27 (untouched op);
  `acceptance_0135_tester.rs` c1, c1_c54_c59, c59 (Strength 50, not kept), c15;
  `acceptance_0135_dither_tester.rs` c59, c9_c67; `acceptance_0135_slice3_tester.rs` c59_c66;
  `acceptance_cb8k_tester.rs` c27 (Restore greyed on an import). The 0123-dots checks now run on
  criterion 50's path (Expert, Floyd-Steinberg, no steps); none was removed.
- Fixtures: every `adjustments_view/*.json` gains `changed` and `busy_rows`;
  `laser_auto_consent.json` `restore_enabled` false (it is the Laser (auto) start);
  `before_after_view/open_two_operations.json` the second operation's id counter (32 to 36: the
  assignment writes the registers).
- Frontend: `picturesPart_cb8k.test.ts` and the whole-group test of `adjustValueFields_cb8k.test.ts`
  open Advanced first (criterion 51).

## Not built (open points, slice 6)
- Criteria 42 and 47 in a browser: a press by pointer, Enter and Space, the focus staying, the
  button not moving, the folded and open Tab walk. Node tests render on the server only.
- Folding cancels a step row's consent and disarms a trash by unmounting them (as built for a
  folded picture row); no extra code, not tested in a browser.
- `Document::restore_original` (the Expert reset) is no longer called by the session; kept for
  its document-core tests and the test helpers.
