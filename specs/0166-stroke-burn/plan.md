# Plan for Burn the path or the stroke (`0166`)

Slice 1: Cut, Cut-out and Score. Slice 2: the Engrave kinds (criteria 14 to 16), same branch;
`takes_burn` gains the two Engrave kinds.

## Affected crates/modules

- `curvyo-ui-core`: new `stroke_area.rs` (B1), Stroke to path and the SVG export's strokes as
  paths call it.
- `curvyo-laser-core`: new `operation_burn.rs` (the `Burn` value, `takes_burn`,
  `built_in_burn`, `burn_of`, the item register codec, stroke outline references), the option
  key `burn` in `operation_options.rs`, `LeafInput.stroke` in `job_input.rs`, the path and
  stroke sets in the plan (`job_plan_leaf.rs`, split out of `job_plan.rs`), the fingerprint, two
  warn causes and their texts.
- `curvyo-document-core`: `BURN_PREFIX` beside `tabs.`, `path_own.`, `entry.`; format 71.
- `curvyo-editor-wasm`: `session/stroke_areas.rs` (memo), `session/output/leaf_burn.rs` (per
  leaf: resolve, fetch, map to page mm), the option and own-value commands, the view JSON, the
  look (no width expansion under the operation look; burn shapes), the Checks.
- `curvyo-render-core`: pill side padding 6 to 10 px.
- `frontend`: the Burns strip on the row, the item part rows, glyphs, `ToggleGroup` text.
- Docs: `0101` 24, `0110` OUTPUT A and 6 amendment lines, ADR 0046, 0053, 0056, 0064 notes,
  `ui-elements.md` §7 and §13, `design-system.md` row.

## Tasks

- [x] 1. Criterion 1 test first: the build before the story burns one path (the centre line) and
  the view draws two red items (fulfils AC 1). Result: confirmed (one burn piece, two drawn).
- [x] 2. Refactor commit B1: `stroke_area.rs`, no behaviour change (0085 goldens, parity and SVG
  export tests unchanged) (prepares AC 11).
- [x] 3. `operation_burn.rs` and the option key, codec and damage, test-first (AC 4, 6, 20).
- [x] 4. Plan: path and stroke sets per leaf, stroke loops as closed outlines with references
  `s<n>` (nesting, tabs, leads, start), Burn Stroke without area burns nothing, fingerprint
  (AC 7, 8, 9, 10, 12, 13).
- [x] 5. Warn causes NoStroke and SmallStrokePieces with texts (AC 9, 9b).
- [x] 6. Document core: `burn.` records go with the membership key; format 71, goldens
  `laser_burn_v71.curvyo`, `laser_burn_damaged_v71.curvyo`; renumbered hard-coded 70s; svg-core
  export goldens regenerated (format line only) (AC 3, 20, 21).
- [x] 7. Session: stroke area memo, leaf burn, Cut-out leaves by Burn, commands with undo steps
  "Edit settings", "Own burn", "Back to the operation's", view JSON (AC 4, 5, 6, 10, 11, 13).
- [x] 8. Views: the Operations view and the Toolpath draw the burn shapes, no fill plus outline
  pair; normal view unchanged; criterion 1 test turned into 10 and 17 (AC 17, 18, 19).
- [x] 9. GRBL goldens `burn_*.nc` of slice 1 (AC 2, 7, 8, 10, 12).
- [x] 10. Budgets (AC 22 for Cut): `job_builder_budget.rs` case and `stroke_burn_budget.rs`.
- [x] 11. Frontend: strip, Automatic burn, item rows; pill padding 10 px (AC 4, 5, 6, "Also in
  this PR").
- [x] 12. Docs: amendment lines, ADR notes, ui-elements and design-system rows.

## Slice 2 tasks

- [x] 13. `takes_burn` is every kind but Image; the built-in default Stroke for a width-profile
  path applies to Engrave and Engrave + Outline (Frage 465 B); options tests (AC 4, 6, 20).
- [x] 14. Plan: one hatch unit per outline set, numbered by the set's first outline (path before
  stroke), never merged; Engrave + Outline traces the stroke loops (AC 14, 15, 16).
- [x] 15. GRBL goldens `burn_stroke_engrave_rect`, `burn_both_engrave_rect`,
  `burn_stroke_outline_rect` with area and trace-length checks (AC 14, 15, 16).
- [x] 16. View: `stroke_hatch_list` (135 degrees) in render-core; the overlay hatches the burnt
  sets per look, the path's at 45 and the stroke's at 135 degrees; no hatch for an item that
  burns nothing (AC 9, 17; UX B8).
- [x] 17. Session tests: Engrave and Engrave + Outline jobs, the row and item part, the hatch
  slants, the no-stroke warn (AC 4, 5, 9, 14 to 17).
- [x] 18. Criterion 11 parity beyond the rectangle: open line with round caps, taper, dashes,
  text (AC 11).
- [x] 19. Budget: Engrave Both case in `job_builder_budget.rs` (AC 22).
- [x] 20. Docs: technical-debt entry for B12, design-system row, plan.

## Deviations from `adrs.md` (Proposal)

- B5: a Cut-out item keeps `leaves: Vec<Vec<LeafOutline>>`; the session puts in each leaf's
  selected areas (the path's, the stroke loops, or both as two areas), so the union is the same
  without a `CutOutLeaf` type. A damaged own value of a Cut-out leaf marks the item's records
  damaged.
- B6: `OutlineRef` is an outline index with bit 31 for the stroke set (`STROKE_OUTLINE`), so the
  existing `u32` outline fields order Path before Stroke and store `"s<n>"`.
- B8: the two warn facts are counted by the session (`leaf_burn.rs`) into `GateFacts`, which also
  sees Cut-out leaves, not in the plan.
- B11: placed pages' members keep today's look; the pill symbol of an item that burns nothing is
  not muted (only its canvas look is).
- B12: the `burn_goldens.rs` test runs natively; no wasm32 run in this PR (technical-debt entry
  needs an issue link, left to the lead).
- Goldens are `.gcode` like every other GRBL golden (the spec names `.nc`).
- Slice 2: the job hatches the stroke's area at the operation's Scan angle (the 135 degrees of UX
  B8 is the Operations view's look only); the stroke hatch uses the same nonzero rule as every
  hatch. Criterion 22 (a) has an Engrave Both case with B9's limits (3 x Path, 60 ms); B9 names no
  Engrave limit.
- Slice 2, criterion 11 for a text: Stroke to path makes new paths that leave the operation
  (`0085`), so the test puts them into a Cut of the same numbers before it compares the moves.

## Validation

Unit and session tests per criterion; GRBL goldens for the new shapes and the unchanged
existing goldens (criterion 2); the parity test of criterion 11 against Stroke to path; thread
CPU budgets in release. Touched crates' nextest, clippy, fmt; frontend tsc, oxlint, `npm test`;
`npm run build:wasm` once at the end.
