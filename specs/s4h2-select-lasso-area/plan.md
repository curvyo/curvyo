# Plan for Select lasso as a closed area (s4h2)

Implementer plan, written against `specification.md` (criteria 1 to 24), `adrs.md` L1 to L8 and
`ux-notes.md` (round 2, 2026-12-07: the outer envelope and the green Select lasso). Model tags: **[S]** Sonnet, **[O]** Opus-grade core logic (kept by the same
implementer here). No new crate, dependency or format change.

## Affected crates/modules
- `curvyo-geometry-core`: new `lasso_envelope.rs` (L8), golden test `lasso_envelope_golden.rs`.
- `curvyo-ui-core`: new `lasso_polygon.rs`, new `select_tool/lasso_area.rs`; `node_lasso.rs`,
  `select_tool/gesture.rs`, `select_tool.rs`, `hit_test_object.rs` (one fn made `pub(crate)`).
- `curvyo-render-core`: `marquee_overlay.rs` (`NodeLasso` -> `AreaLasso`), `select_box.rs` input.
- `curvyo-editor-wasm`: `session/select_gesture.rs`, `session/node_marquee.rs`, `session/draw.rs`,
  announcement, wasm binding for the lasso sentence, CPU-time test.
- `frontend`: tooltip constants (`nudgeText.ts`), Select rail tooltip, announcement wiring.
- Docs: `docs/design-system.md` (ux-notes section 8), spec status lines.

## Tasks
- [x] 1. [O] Move the closed-polygon predicates of `node_lasso.rs` into `lasso_polygon.rs` and add
  chord-touches-edge (fulfils AC 7, 12). Test first: chord crossing, endpoint touch, 0.0005 vs
  0.005 mm; the existing node lasso tests stay green unchanged.
- [x] 2. [O] `select_tool/lasso_area.rs`: outlines per unit (text glyphs, image frame, compound,
  clip group visible part, width artwork, evaluated curves, clones), broad phase by extents, the
  rule "crossing or entirely inside" (AC 7 to 14, 19 core part). Test first: one test per
  criterion example (rectangles, container, C shape, figure eight, tolerance, hidden/locked,
  group, clip group, ring, text, image).
- [x] 3. [O] Wire `LassoDrag`: index built at the press, result computed once per pointer event,
  `GestureShape::Area`, `SelectTool::lasso_inside`, release combines Shift/Ctrl/replace and
  clears on nothing, one step, Escape unchanged (AC 1, 15 to 18). Remove the touch-line path
  (`hit_test_objects_along_with_artwork` call, `GestureShape::Line`); amend the old tests with a
  `s4h2` note.
- [x] 4. [S] render-core and session: `MarqueeOverlay::AreaLasso` for both tools, pre-selection
  boxes via the hover list, legend `<n> objects · Replace`, minus badge, cursor, selection
  sentence (AC 2 to 6, 18). Tests in `session`; amend the old Select lasso session tests.
- [x] 5. [S] CPU-time test: 2 000 objects x 20 nodes, 500 points, under 8 ms (AC 19).
- [x] 6. [S] Frontend: Select rail tooltip, shared Linux-only constant, announcement wiring (AC 6).
- [x] 7. [S] `docs/design-system.md` rows (ux-notes section 8), spec status lines, tick plan.
- [x] 8. [O] L8, test first: `curvyo-geometry-core/src/lasso_envelope.rs` (`LassoEnvelope::{of,
  contains, rings, is_empty}`, one overlay pass, canonical rings) with unit tests and the golden
  `tests/lasso_envelope_golden.rs` (native and wasm32, start vertex independence) (AC 20 to 24).
- [x] 9. [O] ui-core: `lasso_polygon.rs` keeps the touch helpers (`crosses_odd` removed);
  `LassoArea::units_in(line, &LassoEnvelope)` (any crossing or every outline in the envelope);
  `NodeLasso::envelope()` and `anchors_in_lasso(.., &LassoEnvelope, ..)`; `SelectTool::
  lasso_envelope()`; the lasso result (envelope and units) is computed on first read per pointer
  position (cached in `LassoDrag`) so events no frame reads cost nothing. Old even-odd tests
  amended with an `s4h2` note (AC 2 to 5, 11, 20 to 24, `0175` 23 to 25).
- [x] 10. [S] render-core and session: `MarqueeOverlay::AreaLasso { line, envelope, contain }`,
  Select green (`--marquee-touch`), Node red; fill the envelope once (AC 2, 5). Session tests:
  no gap and no double patch in a spiral, node in a hole, acceptance tests 20 to 24
  (`tests/acceptance_s4h2_envelope.rs`).
- [x] 11. [S] CPU time: 5 000-point spiral envelope under 4 ms, the 500-point event with the
  envelope under 8 ms (`select_lasso_area_cpu_time.rs`).
- [x] 12. [S] `docs/design-system.md` rows (ux-notes section 8, 10 rows), CI wasm test list, spec
  status line back to Done (PR #619).

## Validation
Per-crate nextest, clippy `-D warnings` (native and wasm32 for touched core crates), frontend
`tsc`, `npm test`, `oxlint`. Manual try-out for the customer: Alt+drag in the Select tool.
