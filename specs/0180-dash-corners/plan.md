# Plan: dash corners, slice 1 (criteria 1 to 14) and criterion 18

Branch `story/dash-corners` (stacked on `story/test-findings-2026-12-07`). Fragen 564 A and 565 A.
Slice 2 (criteria 15 to 17, SVG export) is not in this plan.

## Affected crates and modules

- `curvyo-document-core`: `style_model.rs` (`Stroke::dash_fit`), `style_codec.rs` (key
  `stroke_dash_fit`, absent or damaged reads ON, only `false` is written, ON deletes the key),
  `styles.rs` (`StyleEdit::StrokeDashFit`), `document.rs` (`format_version` 104), fixture
  `tests/fixtures/dash_fit_v104.curvyo`.
- `curvyo-geometry-core`: new `dash_fit.rs` (fitting per section) and `dash_sections.rs` (corners
  and sections of an outline); `stroke_dash.rs` (`DashPiece` public, `Measured` cursor);
  `stroke_outline.rs` (`StrokeShape::dash_fit`), `variable_stroke.rs`.
- `curvyo-render-core`: new edge to `curvyo-geometry-core` (ADR 0011 note of 2026-12-07); new
  `dash_fitted.rs` (fitted dashes as lyon sub-paths); `artwork.rs` picks it when the switch is ON.
- `curvyo-ui-core`: every `StrokeShape` built from a style carries the switch; `style_panel.rs`
  (switch state over the dashed strokes), `style_scope.rs` (the edit goes to dashed strokes only).
- `curvyo-cnc-core`: `StrokeShape` literals.
- `curvyo-editor-wasm`: `session/style.rs` setter, `style_view.rs`, `wasm_properties_panel.rs`,
  `recognise.rs` (style replay), CPU-time test.
- `frontend`: `DashRows.tsx` (third row), `toggle-button.tsx` (`pressed: boolean | "mixed"`),
  `useStylePanel` (view field and setter).

## Tasks

1. [x] Format: `Stroke::dash_fit`, codec, `StyleEdit::StrokeDashFit`, version 104, golden
   `dash_fit_v104.curvyo` (criterion 18; criterion 1 "older document reads ON").
2. [x] Geometry tests first, then `dash_sections.rs` and `dash_fit.rs` (criteria 2 to 9).
3. [x] `StrokeShape::dash_fit` in `stroke_outline` and the variable stroke (criteria 10, 12).
4. [x] Canvas: `render-core` ON path through `fitted_dash_pieces`; OFF untouched (criteria 11, 12).
5. [x] Criterion 12 test: canvas sub-path ends against the job's stroke outline (same outline).
6. [x] Panel state, scope, setter, view (criteria 1, 14).
7. [x] Criterion 13: CPU-time test of a node drag on a 1,000-node dashed path.
8. [x] Frontend row and mixed toggle (criteria 1, 14).
9. [x] Full gate.

## Readings (Proposal, open points for the demo)

- **Corners** are found on the curve pieces (the end tangent of one piece against the start
  tangent of the next, more than 1 degree), not on the anchors, so a closed path whose last node
  repeats the first has no false seam corner. A rounded corner (Frage 564 A) is a run of curved
  pieces, smooth inside and at both ends, with a straight piece on each side; its corner point is
  the run's arc-length middle.
- **Criterion 8** "shorter than one dash plus one gap" is read as shorter than one period of the
  pattern (for `6 4` the same thing).
- **Criterion 9** read as: (a) `n0 = max(1, round((L - ends) / period))`, its factor inside
  0.75 to 4/3 scales all; (b) else the nearest n (n0 - 1 or n0 + 1) whose factor is inside;
  (c) else, when the section is too long for every n inside the limit, the dashes are scaled by
  4/3 and the rest of the length goes to the gaps (in their ratio); (d) else (too short even at
  0.75, only with an open end) the unfitted pattern from the section start, cut at its end.
- A closed outline whose fitted dashes cover it whole draws solid.
- Undo label: the existing style step (ADR decision 7), not the UX notes' own labels.
- Screen marks (guides, operation looks) keep their plain dash rhythm (fit OFF in code).
- A foreign SVG `stroke-dasharray` imports with the fit OFF (criterion 16, pulled forward from
  slice 2 because the default is ON); Export as paths writes the fitted dashes (criterion 15).

## Validation

- `cargo nextest run --workspace -E 'package(<crate>)'` per crate while working; the full gate of
  `CLAUDE.md` §7 once at the end.
- Criteria 2 to 9 in `curvyo-geometry-core/tests/dash_fit_0180.rs`; 10 in the same file through
  `variable_stroke_outline`; 11 by the existing dash goldens (kept on OFF); 12 in
  `curvyo-render-core` (`dash_fitted.rs`); 1 and 14 in `curvyo-editor-wasm`
  session tests (`session/dash_fit_tests.rs`); 13 in the nightly `budget` binary
  (`dash_fit_drag_budget.rs`); 18 in `curvyo-document-core/src/dash_fit_format_tests.rs`.

# Plan: dash corners, slice 2 (criteria 15 to 18, SVG export)

Branch `story/dash-fit-export`. No new crate, dependency or ADR; architect notes in `adrs.md`
"Slice 2". Criterion 17 builds nothing with the default Frage 565 A; 18 was done in slice 1.

## Tasks

1. [x] Goldens first (criteria 15, 16): `curvyo-svg-core/tests/fixtures/export/export_dash_fit.*`
   (plain dasharray plus attribute on the ON element only) and `export_dash_fit_paths.*`
   (`strokes_as_paths`: fitted dash shapes, no attribute); regenerate `curvyo_all.svg` (intended diff:
   `path1` gains `curvyo:dash-fit="1"`).
2. [x] Unit tests first (criterion 16): `shadow.rs` (`1` reads; `true`, `0`, empty, absent read false;
   not read without the profile), `svg_import_shadow.rs` (agreement rule: no dasharray, stroke off),
   `svg_round_trip.rs` `style_text` compares `dash_fit`.
3. [x] `Shadow::dash_fit`, writer order after `curvyo:dash`, reader reads only `1` (criteria 15, 16).
4. [x] `curvyo-ui-core`: `export_stroke` sets it for fit ON with a pattern; Primitive arm copies it;
   `split()` keeps it off the fill part; `apply_shadow_style` turns ON only with stroke and dasharray
   (criteria 15, 16).
5. [x] `docs/svg-import.md` profile row and the v1 sentence (criterion 16); spec Status
   "Slice 2 Done (PR pending)".

## Validation

`cargo nextest run --workspace -E 'package(<crate>)'` for `curvyo-svg-core`, `curvyo-ui-core`,
`curvyo-editor-wasm`; full gate of `CLAUDE.md` §7 once at the end. The fit is never set OFF to hide a diff.
