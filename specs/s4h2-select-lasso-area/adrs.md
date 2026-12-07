# ADRs for select-lasso-area

Status: Proposed 2026-12-07 (architect), amended 2026-12-07 (L8, outer envelope), written against the Ready `specification.md` (slice 1,
criteria 1 to 19) and `story/select-lasso-area` at `7aca5c0b1` (`curvyo-ui-core/src/{lasso_line.rs,
node_lasso.rs,hit_test_object.rs,marquee.rs,clip.rs,select_tool.rs,select_tool/gesture.rs}`,
`curvyo-render-core/src/{marquee_overlay.rs,select_box.rs}`, `curvyo-editor-wasm/src/session/
{select_gesture.rs,node_marquee.rs,draw.rs}`). Decisions marked **(Proposal)** are the architect's
and vetoable at the demo. **No new ADR, no new crate, no new dependency, no `format_version`
change** (a lasso writes nothing but the selection).

- `0175` `adrs.md` (Node tool lasso): `LassoLine`, the 0.001 mm line tolerance and
  `MarqueeOverlay::NodeLasso`, all reused here; its even-odd inside test is replaced for both
  lassos by the outer envelope (L8, amended criteria 2 to 5, 11, 20 to 24 here, `0175` 23 to 25).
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
- **L3 The rule per unit, container rule for free (amended 2026-12-07, L8).** A unit is selected
  when any chord of any of its outlines touches a lasso edge (every drawn edge, all loops and the
  closing side) within 0.001 mm (`LINE_TOLERANCE`, shared), or, with no touch, one vertex of
  **every** outline lies in the closed envelope (`LassoEnvelope::contains`, L8). With no touch an
  outline cannot cross the envelope's boundary (a subset of the drawn line), so one vertex decides
  the whole outline. No extra "container" code: a loop inside a filled object touches nothing and
  the object's outline points are outside the envelope (criteria 8, 9); one of two leaves enclosed
  fails "every outline" (criterion 14). Empty envelope (fewer than 3 points, no area): crossing
  only.
- **L4 Determinism (amended 2026-12-07, L8).** The touch test uses `+ - * /` and comparisons only
  (no `sqrt`, `hypot`, trig); the inside test is the boolean kernel's integer arithmetic on its
  0.001 mm grid (snap = one multiplication and `round`, then `i64`/`i128` only); flattening is the
  kernel's bit-identical one. Inputs (rotated primitives) are the same values the
  marquee and hit test read. Native and wasm agree on every selection.
- **L5 Cost (criterion 19) (Proposal).** Broad phase first: unit extents (the marquee's
  `unit_extents`, clip- and artwork-aware) against the lasso bounds grown by the tolerance. The
  press records the extents and keeps the pickable `Arc`; outlines are flattened lazily per unit
  the first time the broad phase reaches it and memoized for the gesture (the document does not
  change under a drag; release still runs `retain_existing`). Narrow phase per unit: only lasso
  edges whose box overlaps the unit's extent take part, each chord pair box-checked before the
  exact test; a unit far inside the loop costs one envelope test (L8). Result computed once per
  pointer event in `LassoDrag` (like `NodeLasso::inside`) and read by overlay, rings, legend,
  release. New thread-CPU test beside `curvyo-editor-wasm/tests/node_lasso_0175_cpu_time.rs`
  (2 000 objects x 20 nodes, 500 points, 8 ms).
- **L6 Overlay (amended 2026-12-07).** `MarqueeOverlay::NodeLasso` is renamed `AreaLasso` and
  drawn for both tools (one code path; colour by tool, criterion 2: Select `MARQUEE_TOUCH`, Node
  `MARQUEE_CONTAIN`; `MARQUEE_FILL_ALPHA`, dash constants). The dashed line is the whole drawn
  path; the fill is the envelope's rings from L8 (computed in ui-core, render-core gets plain
  rings, ADR 0011 §3).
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

- **L8 The outer envelope (2026-12-07, customer photo; replaces even-odd in both lassos).**
  *Definition*: the envelope of the line closed back to the press is the closed set of points
  every path to infinity must cross the line to leave; holes from overlapping, spiralling or
  self-crossing loops are inside. *Computation*, once per pointer event in
  `NodeLasso::pointer_moved` and, for the Select lasso, once per pointer position on the first read
  (`LassoDrag` caches the result until the pointer moves; implementer's choice, the 20 000-event
  guard test of `0014` would otherwise spend one overlay per event nobody draws) (the line ends at the pointer, so every event
  changes it): snap the closed line to the kernel's 0.001 mm grid (`boolean_grid::snap_polygon`);
  frame `F` = the line's grid bounds grown by 1 mm; one overlay `F − line` with
  `FillRule::NonZero`, `IntOverlayOptions::ogc()` (`Overlay::new_custom`, `Solver::default()`);
  the result shape whose outer ring is `F` is the outside; **its holes are the envelope's rings**
  (canonicalised with `canonical_millimetres`). *Why holes of the outside and not "non-zero, drop
  holes, keep outer rings" (candidate a as posed)*: a zero-winding face can be enclosed by lobes
  of opposite winding that meet only at crossing points (a ring of figure-eight lobes); those
  lobes are separate shapes, the face is a hole of none, and it would wrongly stay empty. In OGC
  output the outside's interior is connected, so such a face is a separate shape and falls into
  the outside's hole. The OGC holes have disjoint interiors, so the fill is the union whatever the
  rule: `fill_rings` stays as it is. Faces walled only by an exact back-and-forth retrace on the
  grid (net winding 0) are outside: they enclose no area; the line itself still counts by touch.
  *Inside test*: `contains(p)` snaps `p` and runs an integer non-zero winding test over the rings,
  a point on a ring is inside; box prefilter first. An outline farther than 0.001 mm from the line
  but within about 0.002 mm of a crossing may follow the grid; no criterion lies there (all
  fixtures sit on whole millimetres, exact on the grid). *Start-vertex independence*
  (criterion 24): the overlay result is a set, the rings are canonical. *Cost (criteria 19, 24)
  (Proposal)*: one sweep, O((n + k) log n) for n edges and k self-crossings; estimated well under
  1 ms at 5 000 points, the CPU test decides: `select_lasso_area_cpu_time.rs` gains a 5 000-point
  three-loop spiral (envelope alone under 4 ms) and keeps the 500-point / 2 000-object case under
  8 ms with the envelope included. *Where*: new `curvyo-geometry-core/src/lasso_envelope.rs` ("The
  region a closed freehand line separates from the outside."), the only crate with the grid and
  `i_overlay` (already a dependency there, pinned `=9.2.1`; ui-core does not depend on it and
  must not). ui-core `lasso_polygon.rs` becomes thin: `crosses_odd` goes, `line_bounds`, `edges`,
  `on_line`, `distance_squared_to_edge`, `chords_touch` stay (touch only). Node lasso: anchor
  inside iff `on_line || envelope.contains`. Rejected: (b) own arrangement and flood from outside
  (float intersection points need snap rounding to stay topologically consistent, i.e. a second
  copy of the kernel, ~400 lines); (c) raster mask (resolution- and zoom-dependent, inexact at
  the boundary, breaks criteria 12 and 24). No new crate, dependency or ADR.

## API changes for review

- render-core: `MarqueeOverlay::NodeLasso` renamed `AreaLasso`, now
  `AreaLasso { line: Vec<Point>, envelope: Vec<Vec<Point>>, contain: bool }` (dashed line, fill
  rings, colour; workspace-internal callers only).
- geometry-core (L8): `pub struct LassoEnvelope` with `LassoEnvelope::of(line: &[Point]) -> Self`
  (closes the line; empty for fewer than 3 points, no area, or a point beyond
  `MAX_COORDINATE_MM`), `contains(&self, Point) -> bool`, `rings(&self) -> &[Vec<Point>]`,
  `is_empty(&self) -> bool`; re-exported from `lib.rs`.
- ui-core (L8): `NodeLasso::envelope(&self) -> &LassoEnvelope` and
  `SelectTool::lasso_envelope(&self) -> Option<&LassoEnvelope>` for the overlay;
  `LassoArea::units_in(&self, line, &LassoEnvelope)`; `node_lasso::anchors_in_lasso` gains the
  envelope parameter.
- ui-core: `GestureShape::Line(Vec<Point>)` becomes `GestureShape::Area(Vec<Point>)`; new
  `SelectTool::lasso_inside(&self) -> &[NodeId]` (selected units, empty while not armed).
  `SelectTool::pointer_moved` keeps its signature (L5). `node_lasso`'s public API is unchanged.
