# Plan for the hinge box, slice 1

Implementer, 2026-11-29, against `story/hinge-box` at `f19c3dcdb` (shared `fields/` built).

## Affected crates/modules

- `curvyo-generators-core`: new `src/hinge_box/` (`mod.rs`, `schema.rs`, `clamp.rs`,
  `walls.rs`, `pivot.rs`, `band.rs`, `tests.rs`); additive changes in `manifest.rs`, `lib.rs`,
  `values.rs` (`limit_degrees`), `plate.rs` (`Edge::Runs` for an edge with both a tab and
  notches), `part_layout.rs` (`place_rows`, three rows), `fields/slits.rs` (`rows` with a
  condition), `fields/hollow.rs` and `fields/seat.rs` (optional conditions). New tests
  `tests/hinge_box.rs`, `tests/shared_fields.rs`; four goldens; snapshot gains the kind.
- `curvyo-ui-core`: `instance_view.rs` (detachable kinds, part names per kind),
  `instance_warnings.rs` (`unknown_hinge`).
- `curvyo-editor-wasm`: `session/generators/parts.rs` (part name by kind), CPU-time tests, the
  segment lists of two session tests.
- `frontend`: `GeneratorsBar.tsx` and `LayerRow.tsx` glyph `PackageOpen`.
- Docs: spec status and the hollow Proposal, ADR 0106 Accepted, ADR index, design system rows.

## Tasks

- [x] 1. Schema: kind `hinge-box` between Gear and Rounded box, groups Size, Material, Hinge,
      Lid, Joints, Layout, Advanced from `fields/`; own rows `hinge`, `hinge_angle`,
      `hinge_radius`; snapshot gains the kind only (AC 1, 2, 3, 14, 16).
- [x] 2. Criterion 16 test `tests/shared_fields.rs` with the named exemptions (AC 16).
- [x] 3. Pin geometry `pivot.rs`: axis, tail, stop, lid with pins, bearings, discs; tests for
      a, L, delta, the stop sweep and the fits at 1.5, 3, 6 mm and kerf 0, 0.2 (AC 7, 8).
- [x] 4. Walls and frame `walls.rs`: the Box plates per hinge, ring tabs into the side walls
      only, notches 2t clear of the Band side tab; mating tests (AC 9, 15).
- [x] 5. Band lid `band.rs`: back leaf 5t + j (spec criterion 5), band theta (r + t/2), free
      leaf; slits only in the band; fingers into the back wall, one side tab notch per side (AC 5,
      6, 9).
- [x] 6. Clamps `clamp.rs`: thickness 1.5 to 6, Pin angle 110 to 150, Band radius bounds and the
      depth raise, hollow, Box joint clamps; hidden Band values never read for Pin (AC 3, 8, 10,
      11, 12).
- [x] 7. Layout in three rows, handles, Draft, Scale, part keys per hinge and frame (AC 4, 13).
- [x] 8. Goldens: default Pin, Pin 150 degrees with kerf 0.2, default Band, Band Wave r 6 at 180
      degrees (AC 17).
- [x] 9. Shell: Detach for this kind with its part names, `unknown_hinge` sentence, segment and
      layer glyph `PackageOpen` (AC 1, 13).
- [x] 10. CPU budget: a Band box with at least 400 slits and the default Pin box, 100 ms thread
      CPU each (AC 12).
- [x] 11. Docs: spec status and Proposals, ADR 0106 Accepted, index, design-system rows.

## Validation

Unit tests in `hinge_box/tests.rs` for the pin formulas against the ADR table, the stop sweep in
0.5 degree steps, the fits after the kerf offset; integration tests in `tests/hinge_box.rs` for
parts, mating, simple polygons, the hidden-value round trip and the clamps; four goldens; the
schema snapshot and every existing golden byte-identical; `cargo build -p
curvyo-generators-core --target wasm32-unknown-unknown`; the CPU test in release. Criterion 18
is the customer's laser.

# Plan for slices 2 (catch) and 3 (hinge side) and the alignment

Implementer, 2026-11-29, on `story/hinge-box-catch-side` at `ac06c91f6` (ADR 0106 Amendment 2,
UX notes revision 4, Fragen 482 A and 483 A defaults).

## Affected crates/modules

- `curvyo-generators-core`: new `hinge_box/catch.rs` (lug, cheek and notch runs, the press,
  the catch-wall least length and the hollow bound) and `hinge_box/side.rs` (the hinge frame: the
  side, its size keys, the quarter turn of the plan parts); `hinge_box/{mod,schema,clamp,walls,
  band,pivot}.rs` take the catch and the frame keys; `plate.rs` one additive rule (a hollow on an
  `Edge::Runs` top); `contour.rs` an exact quarter turn; `fields/material.rs` and
  `fields/size.rs` lose their one-value arguments (Thickness, width 120). Tests in
  `hinge_box/tests.rs`, `tests/hinge_box.rs`, `tests/shared_fields.rs`, `tests/part_keys.rs`;
  four new goldens; `generator_schemas.txt` and `box_default.txt` re-blessed.
- `curvyo-ui-core`: `part_name(kind, params, key)` names by position; `unknown_hinge_side`.
- `curvyo-editor-wasm`: `parts.rs` passes the params; `panel.rs` ", follows thickness".
- `frontend`: `generatedView.ts` automatic words.
- Docs: spec status, design-system row, one-line notes in `0141`, `0147`, `0149`, requirements.

## Tasks

- [x] 12. Schema: `catch` last in Lid, `hinge_side` second in Hinge; snapshot (AC 19, 25).
- [x] 13. Catch geometry: cheeks on the catch wall, notches on the Pin and Band lids, `plate.rs`
      hollow on `Runs`; press and gap tests at t 1.5/3/6 and kerf 0/0.1/0.2 (AC 20, 21).
- [x] 14. Catch clamps: hollow width bound, catch-wall least length raised on its key; frame
      no-overlap, lift sweep, simple polygons, mating with Catch on (AC 22, 23).
- [x] 15. Hinge side frame: key map for every size read and clamp, plan parts turned, names by
      position in ui-core, unknown side notice; equivalence test, key set per side (AC 25 to 28).
- [x] 16. Goldens `hinge_box_pin_catch`, `hinge_box_band_catch`, `hinge_box_pin_left`,
      `hinge_box_band_front`; slice 1 goldens unchanged (AC 24, 29).
- [x] 17. Alignment: "Thickness" everywhere, ", follows thickness", Box width 120; re-bless the
      snapshot and `box_default`; tests that pin the old words or width follow (AC 30 to 33).
- [x] 18. Docs: spec status, design system, the "renamed in `0167`" notes.

## Validation

Unit tests for the catch runs and the lift sweep (Pin about its axis, Band about the band's
middle) at the defaults and the least depth; integration tests for the press on part edges, the
clamps and notices, the side equivalence (Left, Right: w and d swapped and turned; Front: turned)
within 1e-6 mm; the four goldens; every other golden byte for byte; the wasm build of the core.

# Plan for slice 4 (Hinge in the wall)

Implementer, 2026-11-29, on `story/hinge-in-wall` at `e9db430bf` (ADR 0106 Amendment 3, UX notes
revision 5 section 16).

## Affected crates/modules

- `curvyo-generators-core`: `hinge_box/schema.rs` (third `hinge` option `wall`, "In wall");
  `hinge_box/mod.rs` (`Hinge::Wall`, one hinge read, the discs-only small parts, the cheek
  pieces); new `hinge_box/ear.rs` (the ear spliced into the cheek wall's contour, the lid's pins
  spliced into its corner cut-outs); `hinge_box/clamp.rs` (Wall as Pin, the fourth finger span
  `h - R_o`); `hinge_box/walls.rs` (hinge-wall corners `Corner::Notched` R_o deep, the hinge-side
  finger runs from R_o, frame tabs from R_o + 2t); `hinge_box/pivot.rs` (`circle` shared in the
  module); `fields/joints.rs` (`fit_finger_spans` over any number of spans, `fit_fingers`
  delegates, Box unchanged). `plate.rs` unchanged. New tests `hinge_box/wall_tests.rs`,
  `tests/hinge_box_wall.rs`; two goldens; the hinge-box entry of `generator_schemas.txt`.
- `curvyo-ui-core`: nothing (disc names exist per side); a part-name test for the discs.
- `curvyo-editor-wasm`: the default In wall box in the CPU budget test.
- `frontend`: nothing (the choice strip is generic).
- Docs: spec status, ADR 0106 Amendment 3 accepted with notes, design-system row.

## Tasks

- [x] 19. Schema and read: option `wall` "In wall" third, default `pin`; `Hinge::Wall` read by one
      function; rows as Pin (AC 34).
- [x] 20. Fourth span: `fit_finger_spans`; Wall fits `h - R_o` with the other three (AC 38).
- [x] 21. Hinge corners: hinge wall notched t by R_o at the top, both hinge-side vertical runs
      from R_o on the fourth split, catch side unchanged; mating test at five thicknesses (AC 38).
- [x] 22. Ear: convex hull of the axis circle R_o and the two points, spliced into the cheek
      wall, hole R_h; fits and ring tests at t 1.5/3/6, kerf 0/0.2 (AC 36).
- [x] 23. Lid: back corners notched t by a + L + R_o + q, pins spliced on the cut-out edge;
      sweep test 0 to theta in 0.5 degree steps (AC 37).
- [x] 24. Parts and frame: discs only (9 parts, 8 without frame), frame tabs from R_o + 2t;
      part keys, simple polygons, side equivalence, layout without overlap (AC 35, 39).
- [x] 25. Goldens `hinge_box_wall`, `hinge_box_wall_150_left`; schema snapshot re-blessed for
      the hinge-box entry only; every other golden byte for byte; CPU budget (AC 40).
- [x] 26. Docs: spec status, ADR 0106 Amendment 3 accepted, design-system row (AC 34 to 41).

## Validation

Unit tests in `hinge_box/wall_tests.rs` (ear, lid, sweep, corners), integration tests in
`tests/hinge_box_wall.rs` (parts, fits after the kerf, layout, goldens); the existing hinge-box
loops gain `wall`; goldens blessed by test filter only and `git status tests/fixtures` shows the
snapshot and the two new files; wasm build of the core; criterion 41 is the customer's laser.

## Slice 5: part badges and glue marks (criteria 49 and 50)

- `curvyo-extension-core`: `Mark::Glue`; `Piece.length` doc on a part.
- `curvyo-generators-core`: `hinge_box/marks.rs` (badges by layout place, glue areas), `pivot.rs`
  (`glue_area`, `pin_span`, shared lobe), tests in `hinge_box/mark_tests.rs`.
- `curvyo-ui-core`: `path_box_marks.rs` (hatch, the 24 px rule on parts), `instance.rs`
  (`draws_marks` for the hinge box).
- Docs: ADR 0106 Amendment 4, criteria 49 and 50, design-system row.

- [x] 27. Badges: numbers by layout place for every hinge, side and frame, on the material (AC 49).
- [x] 28. Glue areas: Pin lobes and pin ends, In wall pin ends, Band none (AC 50).
- [x] 29. Overlay: hatch in the stripe tone, 24 px rule on parts, `draws_marks` (AC 49, 50).
