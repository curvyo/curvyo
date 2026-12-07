# ADRs for select-lasso-area

Status: Proposed 2026-12-07 (architect), written against the Ready `specification.md` (slice 1,
criteria 1 to 19) and `story/select-lasso-area` at `7aca5c0b1` (`curvyo-ui-core/src/{lasso_line.rs,
node_lasso.rs,hit_test_object.rs,marquee.rs,clip.rs,select_tool.rs,select_tool/gesture.rs}`,
`curvyo-render-core/src/{marquee_overlay.rs,select_box.rs}`, `curvyo-editor-wasm/src/session/
{select_gesture.rs,node_marquee.rs,draw.rs}`). Decisions marked **(Proposal)** are the architect's
and vetoable at the demo. **No new ADR, no new crate, no new dependency, no `format_version`
change** (a lasso writes nothing but the selection).

- `0175` `adrs.md` (Node tool lasso): `LassoLine`, the even-odd rule with `+ - * /` only, the
  0.001 mm line tolerance and `MarqueeOverlay::NodeLasso`, all reused here.
- `0014` `adrs.md`: the gesture kind fixed at the press (`SelectDrag::Lasso`), the combine rule.
- [ADR 0011](../../docs/adr/0011-workspace-and-crate-layout.md) §3: render-core mirrors ui-core shapes, no
  ui-core type in render-core (kept).

## Decisions (dated notes, 2026-12-07)

- **L1 Where the rule lives (criteria 7 to 14).** New `curvyo-ui-core/src/select_tool/lasso_area.rs`:
  "Which selection units a closed lasso area selects." The closed-polygon predicates of
  `node_lasso.rs` (`line_bounds`, `edges`, `crosses_odd`, `on_line`, `distance_squared_to_edge`)
  move unchanged into a new crate-private `curvyo-ui-core/src/lasso_polygon.rs` ("The predicates of
  a closed lasso polygon.") and gain one more, chord-touches-edge (proper crossing by orientation
  signs, else the least of the four point-to-segment squared distances against `tol²`). Both
  `node_lasso.rs` and `lasso_area.rs` call it; no second copy. Rejected: making geometry-core's
  `outline_touch::segment_distance` public (widens a core API for 15 lines, and it uses `sqrt`
  where the lasso compares squares) and `touching_outlines` (tests every object pair, O(n²)).
- **L2 Outline of an object.** The leaves of a unit (`Units`, a group is one unit) are read as
  `clip::leaf_outlines` does (text: laid-out glyphs; image: oriented frame; no path: box), with the
  cases `distance_to_object_with_artwork` already resolves (clone pictures, evaluated curves,
  width-point artwork); a unit whose artwork is not ready is skipped, as the marquee's
  `unit_extents` does. A leaf of a clip group that is not entered uses `ClipMask::visible_outlines`
  (the visible part), the clip leaf its own outline. Flattened with geometry-core
  `flatten_outline` at 0.01 mm (spec); straight edges stay exact, so criterion 12 is exact.
- **L3 The rule per unit, container rule for free.** A unit is selected when any chord of any of
  its outlines touches a lasso edge within 0.001 mm (`LINE_TOLERANCE`, shared), or, with no touch,
  one vertex of **every** outline is inside by even-odd. No extra "container" code: a loop inside a
  filled object touches nothing and the object's outline points are outside the loop (criteria 8,
  9); one of two leaves enclosed fails "every outline" (criterion 14). Fewer than 3 lasso points:
  crossing only.
- **L4 Determinism.** Decisions use `+ - * /` and comparisons only (no `sqrt`, `hypot`, trig);
  flattening is the kernel's bit-identical one. Inputs (rotated primitives) are the same values the
  marquee and hit test read. Native and wasm agree on every selection.
- **L5 Cost (criterion 19) (Proposal).** Broad phase first: unit extents (the marquee's
  `unit_extents`, clip- and artwork-aware) against the lasso bounds grown by the tolerance. The
  press records the extents and keeps the pickable `Arc`; outlines are flattened lazily per unit
  the first time the broad phase reaches it and memoized for the gesture (the document does not
  change under a drag; release still runs `retain_existing`). Narrow phase per unit: only lasso
  edges whose box overlaps the unit's extent take part, each chord pair box-checked before the
  exact test; a unit far inside the loop costs one even-odd pass. Result computed once per
  pointer event in `LassoDrag` (like `NodeLasso::inside`) and read by overlay, rings, legend,
  release. New thread-CPU test beside `curvyo-editor-wasm/tests/node_lasso_0175_cpu_time.rs`
  (2 000 objects x 20 nodes, 500 points, 8 ms).
- **L6 Overlay.** `MarqueeOverlay::NodeLasso` is renamed `AreaLasso` and drawn for both tools
  (one code path, colours from `theme::MARQUEE_CONTAIN`, `MARQUEE_FILL_ALPHA`, dash constants).
  Rings: the units' oriented boxes go into the Select decoration's existing `hovered` list
  (`select_box.rs`, `HOVER_BOX` + `HOVER_BOX_CASING`). Legend: one formatter `"{n} {noun} · {combine}"`
  shared with `node_marquee_readout`.
- **L7 Removed.** The Select tool's touch-line path: `GestureShape::Line`, `finish_lasso`'s call of
  `hit_test_objects_along_with_artwork`, the `"Touch (line)"` legend, the `MarqueeOverlay::Lasso`
  arm in `select_gesture.rs`. **Kept**: `hit_test_objects_along` (pencil erase and scribble, sketch
  lasso use it), `MarqueeOverlay::Lasso` and `MARQUEE_TOUCH` (sketch lasso, marquee touch box).
  Tests that pin the old Select lasso (`curvyo-ui-core/tests/{acceptance_advanced_selection_tester,
  advanced_selection_gestures,compound_path_select}.rs`, `curvyo-editor-wasm/tests/
  {advanced_selection,acceptance_advanced_selection_tester}.rs`, `curvyo-render-core/tests/
  acceptance_advanced_selection_tester.rs`) are amended to the new rule with a `s4h2` reference,
  not deleted; direct tests of `hit_test_objects_along` stay.

## API changes for review

- render-core: `MarqueeOverlay::NodeLasso` renamed `AreaLasso` (workspace-internal callers only).
- ui-core: `GestureShape::Line(Vec<Point>)` becomes `GestureShape::Area(Vec<Point>)`; new
  `SelectTool::lasso_inside(&self) -> &[NodeId]` (selected units, empty while not armed).
  `SelectTool::pointer_moved` keeps its signature (L5). `node_lasso`'s public API is unchanged.
