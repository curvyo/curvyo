# Plan for embroidery

## Slice 1: MVP (criteria 1 to 20)

### Affected crates/modules

- `curvyo-inkstitch-core` (GPL-3.0-or-later, `adrs.md` EM1): `units` (`Mm`, `Angle`),
  `running_stitch`, `tatami_fill`, `satin_zigzag`, `ties`; `kurbo` the only dependency;
  `NOTICE.md` pins upstream `42e771e9` and lists each ported file with its changes.
- `curvyo-embroidery-core` (EM2): `stitch` (`TenthMm`, `StitchPoint`, `Stitch`), `hoop`,
  `profile`, `profile_file` (record format 9, kind `embroidery`), `profile_copy`, `builtins`,
  `operation`, `plan`, `emit`, `summary`, `dst_write`, `dst_read`; goldens in `tests/fixtures/`,
  also compared on wasm32 (`tests/dst_goldens.rs`, CI `boolean-wasm-golden` job); `NOTICE.md` for
  the two functions transliterated from pyembroidery (MIT, `c16d1b46`).
- `curvyo-editor-wasm`: new `session/embroidery/` (`commands`, `operations`, `job`, `draw`,
  `export`, `view_json`, `tests`) and `wasm_embroidery.rs`; hooks in Add page, the manufacturing
  view, the frame (hoop under the page), the draw list (Toolpath view), Export job file, the
  machine library load and the library sync.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 73 (doc only, the records are opaque); test
  literals renumbered. Goldens `embroidery_page_v73.curvyo`, `embroidery_page_damaged_v73.curvyo`
  in `curvyo-editor-wasm/tests/fixtures/`.
- `curvyo-ui-core`: history names Set hoop, Edit speed; step scopes.
- `frontend`: the shared output page of ADR 0098 (the panel is deleted),
  `lib/embroideryView.ts`, the embroidery machine list of Add page, the embroidery commands in
  `useWorkbenches`.

### Tasks

- [x] E1. Port: running stitch with repeats, tatami fill (grating, sections, staggers), simple
  satin, half-stitch ties; geometry tests in mm before rounding (7, 8, 9, 10, 11).
- [x] E2. Stitch model in tenths from the hoop centre, Y up; hoops and the centred field check;
  W6 EU7 built-in, record format 9 with merge, profile copy (1, 2, 3, 4).
- [x] E3. Operation kinds, numbers with Ink/Stitch defaults, ranges and messages, thread colour
  (5, 6).
- [x] E4. Plan: items through the port, ties, rounding once (no drift), nearest-next items, trims
  above 5 mm, jumps, colour changes, steps over 12.1 mm split, end (7 to 10, 15).
- [x] E5. Summary; DST writer (header, balanced ternary, trim as jumps 2, -4, 2, stop record) and
  test reader; goldens `embroidery_running.dst`, `embroidery_tatami.dst`, `embroidery_satin.dst`,
  `embroidery_mvp_two_colours.dst` with read-back, extents, 30 mm travel, byte-identical (12, 14 to
  18).
- [x] E6. Session: Add page with copy and hoops, Pick and Save as profile, Edit speed, Set hoop
  (1 to 3).
- [x] E7. Session: the three kinds, numbers and thread, plan from the leaves with stroke widths,
  checks outside the hoop, narrow satin and no area (4 to 6, 9).
- [x] E8. Session: hoop drawing, Toolpath view in thread colours up to the play position, play as
  session state, Export job file `<project> - <page>.dst` without a step (3, 12 to 14, 18).
- [x] E9. Library load and sync of embroidery records by their own merge (2).
- [x] E10. Format 73 with the two goldens (20).
- [x] E11. Frontend panel with play bar, Add page machine list (1 to 6, 12 to 14 visible).
- [ ] Criterion 19 is the customer's sewn test on the EU7 (fact 3).

### Revision 2026-11-28 (ADR 0098, `docs/design-drafts/2026-11-machine-families/ux-unify.md`)

- [x] U1. The page is the machine work area (the active hoop's sewing field, Set hoop resizes about the hoop centre); writer goldens unchanged.
- [x] U2. The family panel is withdrawn and deleted: the page uses the laser's Operations tab
  (rows, unfolded body, output group with Export), Select-bar kinds, the Fixtures tab (Hoop), the
  Machines tab, the page-label Toolpath toggle and the canvas play bar (one stitch per arrow, the thread swatch).
- [x] U3. The play bar's Speed segments 1×, 4×, 16× (E13, default 16×, 1× the machine's stitches
  per second, bar at least 440 px, E14); the rounded hoop frame (14 and 10 mm corners) with the
  40 x 16 mm mounting tab on the left (E2); the 12 px thread swatch after a row's glyph (E5).

### Deviations (Proposal, for the UX and architect review)

- The thread colour is stored as `thread_colour` in `op_settings`: an operation node has no
  colour register (EM5 assumed one). A new operation's thread is its first item's fill colour for
  a Tatami fill and its stroke colour for Running stitch and Satin.
- Tatami sections are joined by jumps (criterion 8 allows it); the travel graph of Ink/Stitch's
  `tatami_fill.py` is not ported. Every run (a line, an outline, a fill section) is a block with
  its own tie-in and tie-off; a travel over 5 mm inside one item is also trimmed.
- The half-stitch tie is ported verbatim: three needle points away from the start (0.5, 1, 0.5
  lock lengths of 0.5 to 1.5 mm) and back, four short stitches; criterion 10 reads it as "three
  short stitches".
- DST `ST:` counts the records after the header (a trim is three), `+X`/`-X`/`+Y`/`-Y` are the
  needle points' extents with the hoop centre included; a colour change writes no trim before it.
- Trims are an ink cross on a white disc, a colour change a disc of the new thread at its point
  (not the filled run ring); the frame's edges carry no casing.
- The licence view of EM8 does not exist in the front end yet; Ink/Stitch and pyembroidery are
  credited in the two crates' `NOTICE.md` files.
- The stitch plan is rebuilt for every view and frame (no cache): fine for the MVP designs, a
  cache is needed for designs of tens of thousands of stitches.

### Customer revision 2026-11-28 (lead-approved; `ux-unify.md` "Customer revision 2026-11-28")

- [x] R1. No hoop styling: the hoop frame, tab, ticks, centre cross, hoop fixtures and Set hoop
  are deleted (`curvyo-embroidery-core` `hoop.rs`, now `field.rs` with the outside check only).
  The page is a plain rectangle, the machine's work area, centred on the DST origin (EM10
  unchanged).
- [x] R2. **Lead decision 2026-11-28 (Proposal):** an embroidery record holds named work areas
  (as the cutter's, R2 of `0159`): W6 EU7 "150 x 250 mm" and "100 x 100 mm". Record format 10
  (format 9 still reads, its hoops become work areas). Edited in the Machines tab.
- [x] R3. The page stores its work area in `x.curvyo.embroidery.work_area`; the Machine group's
  Work area pick resizes the page about its centre in one step "Pick work area"; the DST bytes of
  the same design do not change.
- [x] R4. Embroidery pages have no Fixtures tab; the check reads "outside the work area".
- Tests changed on purpose: `embroidery/tests.rs` criteria 1, 3, 4, 20 (and the hoop-frame draw
  test deleted); `tests/embroidery_page_format.rs` (v70 goldens kept, their hoop fixture now
  ignored); `frontend/tests/embroidery_0160.test.ts`; embroidery-core `builtins`,
  `profile_copy`, `profile_file`, `field`.

### Validation

- `cargo nextest run -p curvyo-inkstitch-core -p curvyo-embroidery-core`;
  `cargo test --target wasm32-unknown-unknown -p curvyo-embroidery-core --test dst_goldens`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/embroidery/)'` and
  `--test embroidery_page_format`.
- `frontend/tests/embroidery_0160.test.ts`; the full `CLAUDE.md` §7 gate once at the end.

## Slice 2: Operations view shows the stitches (criteria 24 to 33, Frage 437 A)

Shared mechanics in `0159` `plan.md` slice 2 (OV1 to OV8); this adds EM11 and EM12.

### Affected crates/modules

- `curvyo-embroidery-core`: `plan.rs` public `item_stitches` (`ItemStitches`) and
  `assemble_plan`; `build_plan` calls both, DST goldens byte-identical (EM11).
- `curvyo-editor-wasm`: new `session/embroidery/effect.rs` (stitch cache and look);
  `embroidery/job.rs` assembles from the cache, Export builds fresh.

### Tasks

- [x] E2.1 `item_stitches` + `assemble_plan` split, goldens byte-identical (25, 26, EM11).
- [x] E2.2 Nearest-assigned-operation membership (lead decision 2026-11-29; 27).
- [x] E2.3 Stitch cache: compares outlines, stroke width, kind, the kind's numbers, centre and
  maximum stitch, not the thread; `stitch_regenerations_for_tests` (29, 30, 31).
- [x] E2.4 Look: each stitch 0.4 mm (at least 1 device px) in the thread colour over the white or
  ink casing, per block casings under threads, sewing order; an item that sews nothing in the
  Output-off look; nothing clipped (24, 26, 27, 28).
- [x] E2.5 Toolpath view, summary and checks from the committed cache; Export fresh (25, 32).
- [x] E2.6 Budgets (a) 16 ms, (b) 16 / 25 ms, (c) 500 ms, release (33, EM12).

### Deviations and measurements

- Blocks are drawn per operation in list order and per item in stacking order, not in the
  nearest sewing order (same-thread overlaps only differ in their casing).
- `Emitter::sew` is gone: the items arrive split (`sew_split`); DST goldens byte-identical.
- Budgets, release, thread CPU (`tests/family_effect_budgets.rs`, 2026-11-29): (a) 3 to 5 ms (at
  least 20,000 stitches asserted), (b) running 1 m line 0.6 ms, 100 x 100 mm tatami 4 ms, (c) 20 tatamis 56 to 88 ms. The Satin
  case of (b) is not measured separately (Running and Satin share the per-item step).
- Tests changed on purpose: `embroidery/tests.rs` (the plan's `PlanBuild::Export`).

### Validation

- `cargo nextest run -p curvyo-embroidery-core`; `git diff --exit-code -- curvyo-embroidery-core/tests/fixtures`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/embroidery|family/)'`.
- `cargo nextest run --release -p curvyo-editor-wasm --test family_effect_budgets`.

## Slice 3: line stitches 1 (Bean, Manual, Zigzag; criteria 34 to 45, Frage 492 A)

### Affected crates/modules

- `curvyo-inkstitch-core` (GPL): `running_stitch.rs` gains the port of upstream `bean_stitch`
  (one repeat count, no ignored tags); `NOTICE.md` names it (EM13).
- `curvyo-embroidery-core` (AGPL): `operation.rs` split (EM14) into `operation.rs` (kinds,
  names, thread) and `operation_settings.rs` (fields, ranges, damage; `Field::of` per kind since
  Running's and Bean's `repeats` differ); new `item_runs.rs` (per-kind dispatch, whether tied),
  `manual_stitch.rs`, `zigzag_stitch.rs`; goldens `embroidery_bean.dst`, `embroidery_manual.dst`,
  `embroidery_zigzag.dst`.
- `curvyo-render-core`: `Glyph::BeanStitch`, `ManualStitch`, `ZigzagStitch` (UX 18.1).
- `curvyo-editor-wasm`: Select-bar kinds and rows (`family_view.rs`, `output_page.rs`,
  `embroidery/view_json.rs`), Manual's needle dots in `embroidery/effect.rs` (EM16), budgets.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 77 (doc only); goldens
  `embroidery_page_v77.curvyo` and its damaged variant; v73 goldens kept as the format before.
- `frontend`: kinds, glyphs, words and the Value fields of the new rows.

### Tasks

- [x] E3.1 Bean port beside `repeat_passes`; 2 x Repeats + 1 per stitch (35, 38).
- [x] E3.2 Split `operation.rs`; Bean, Manual, Zigzag kinds with numbers, ranges, messages (34 to
  37, 39, 44).
- [x] E3.3 `item_runs.rs`; Manual (nodes, no ties, split per axis) and Zigzag (stations of equal
  arc length, normal or bisector) as new code (36 to 38).
- [x] E3.4 DST goldens of the three kinds, read back, byte-identical; slice 1 goldens unchanged
  (42, 43).
- [x] E3.5 Session: Select-bar order Running, Bean, Manual, Zigzag, Tatami, Satin; rows and line 3;
  Manual's dots; Toolpath summary (34, 39 to 41).
- [x] E3.6 Glyphs in render-core and the front end (34, UX 18.1).
- [x] E3.7 Format 77 with the v77 goldens (44).
- [x] E3.8 Budgets in release, thread CPU (45).

### Deviations and measurements

- Bean is the port of upstream `bean_stitch` (EM13): its repeats give 2 x Repeats + 1 per stitch;
  upstream repeats the first point in place, and the plan's dropping of a repeated point makes
  criterion 35's 121 and 201 needle points.
- Running's and Bean's `repeats` share the stored key with different ranges (1, 3, 5 and 1 to 3),
  so a field is looked up per kind (`Field::of`; `Field::parse` is gone).
- Zigzag starts on the left of the drawn direction (Proposal); a closed line takes the bisector at
  its seam.
- The settings Value fields of Bean and Zigzag sit in one pair each (Length and Repeats, Width and
  Spacing, 112 px).
- Budgets, release, thread CPU (`tests/family_effect_budgets.rs`, 2026-11-29): Bean 1 m 0.7 ms,
  Zigzag 1 m 0.6 ms, Manual of 10,000 nodes 11.5 ms (the frame after the release; 17 to 18 ms by
  2026-11-30, 4.5 ms since the stitch input takes the item's node from the drawing read instead of
  reading the 10,000-node path out of the document twice), frames without
  an edit 0.15 to 1.4 ms. **For the lead:** the release of that Manual move itself (the document
  commit of 10,000 anchors) takes about 87 ms; it is not stitch work and not budgeted here.
- Tests changed on purpose: `embroidery/tests.rs` criterion 5 (six kinds), `output_page.rs` (the
  shared views' kinds), every format-version literal 76 to 77.

### Validation

- `cargo nextest run -p curvyo-inkstitch-core -p curvyo-embroidery-core`;
  `git diff --exit-code -- curvyo-embroidery-core/tests/fixtures/embroidery_{running,tatami,satin,mvp_two_colours}.dst`.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/embroidery|family/)'`, `--test
  embroidery_page_format`; `cargo test --release -p curvyo-editor-wasm --test
  family_effect_budgets`; the full `CLAUDE.md` §7 gate once at the end.

## Slice 4: line stitches 2 (E-stitch, Ripple; criteria 46 to 54, Frage 493 A)

`adrs.md` EM13 to EM17; `ux-notes.md` 19.

### Affected crates/modules

- `curvyo-geometry-core`: new `open_parallel.rs`, the one-sided parallel of an open polyline
  (`offset` refuses open paths, EM13).
- `curvyo-embroidery-core` (AGPL, no GPL header): `OpKind::EStitch`, `Ripple`; picks Side and
  Direction beside the numbers (`operation_settings.rs`, its tests move to
  `operation_settings_tests.rs`); new `stations.rs` (the station walk and normals, moved out of
  `zigzag_stitch.rs`), `e_stitch.rs`, `ripple.rs`; `ItemStitches::placed` and
  `StitchPlan::placed`; goldens `embroidery_estitch.dst`, `embroidery_ripple.dst`.
- `curvyo-render-core`: `Glyph::EStitch`, `Ripple` (UX 19.1).
- `curvyo-editor-wasm`: bar order, rows, numbers from the kind's fields, line 3, the Placed line,
  budgets.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 80; goldens `embroidery_page_v80.curvyo` and
  its damaged variant; the v77 goldens kept as the format before.
- `frontend`: kinds, glyphs, rows, strips and the Placed line.

### Tasks

- [x] E4.1 Ripple core and its release timing first (architect's condition, 54): 100 x 100 mm,
  Lines 50, Spacing 1 mm; over 20 ms is reported to the lead (48, 49, 54).
- [x] E4.2 `open_parallel` in geometry-core; Ripple on an open path (48, 49).
- [x] E4.3 Stations shared with Zigzag (goldens byte-identical); E-stitch (47, 49).
- [x] E4.4 Kinds, numbers, picks with damage, messages (46 to 48, 50, 53).
- [x] E4.5 DST goldens of the two kinds, read back, byte-identical; earlier goldens unchanged (52).
- [x] E4.6 Session: bar order, rows, line 3, Placed line, Operations and Toolpath view, summary
  (46, 48, 50, 51).
- [x] E4.7 Glyphs in render-core and the front end (46, UX 19.1).
- [x] E4.8 Format 80 with the v80 goldens (53).
- [x] E4.9 Budgets in release, thread CPU (54).

### Deviations and measurements

- E4.1 probe (release, wall clock, core only): the Ripple of 100 x 100 mm, Lines 50, Spacing 1 mm
  takes 0.6 to 0.8 ms (4,218 needle points), far under the architect's 20 ms; nothing to report.
- Each copy is offset from the line itself (k x Spacing), not from the copy before; a closed
  copy's rings are wound as the line and started at their nearest point to where the run ends,
  several rings of one copy nearest-next. Any refusal of `offset` ends the ripple like a vanished
  copy (Proposal).
- `open_parallel` meets the moved segments at their crossing where the side turns inward and
  joins them (miter clipped at 4 x |d|, or round) where it turns outward; crossings of parts
  further apart are left (Proposal).
- A closed E-stitch line has n base points (the seam's once) and ends back on its first without a
  second arm (Proposal).
- "Placed: N lines" shows the fewest lines placed over the operation's items (Proposal).
- A row's `numbers` now hold the kind's own fields by their stored keys (E-stitch's and Ripple's
  `spacing_mm` and `width_mm` have their own ranges); the front end's bars take the kind too.
- The settings tests moved to `operation_settings_tests.rs`; `operation_settings.rs` is still 501
  lines, nearly all its field table (to justify in the PR).
- Since format 80 the plotter v79 goldens are a format before and no longer rewritten.
- Budgets, release, thread CPU (`tests/family_effect_budgets.rs`, 2026-11-30): E-stitch 1 m
  0.6 ms, Ripple 100 x 100 mm Lines 50 Spacing 1 mm 1.2 ms (25), frames without an edit 0.15 to
  0.24 ms.
- Tests changed on purpose: the kind lists of `embroidery/tests.rs`, `line_stitch_tests.rs` and
  `output_page.rs` (eight kinds), every format-version pin 79 to 80.

### Validation

- `cargo nextest run -p curvyo-geometry-core -p curvyo-embroidery-core`; `git status --short
  curvyo-embroidery-core/tests/fixtures` shows only the two new goldens.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/embroider|family|stitch/)'`, `--test
  embroidery_page_format`; `cargo test --release -p curvyo-editor-wasm --test
  family_effect_budgets`; the full `CLAUDE.md` §7 gate once at the end.

## Slice 5: satin columns (Satin column, underlays, pull compensation, short stitches; criteria 55 to 68, Frage 494 A)

`adrs.md` EM18, EM19, EM25 to EM27; `ux-notes.md` 20.

### Affected crates/modules

- `curvyo-inkstitch-core` (GPL, transliterated, per-file header and `NOTICE.md` row): new
  `satin_column/` with `rails.rs` (`rail_indices`, the implied rungs at the nodes, automatic
  reversal, the sections, `plot_points_on_rails`), `top.rs` (`_do_satin`), `underlay.rs` (centre
  walk, contour, zigzag), `compensation.rs` (`offset_points`, `apply_push_comp`),
  `short_stitches.rs`, `mod.rs` (`to_stitch_groups`' assembly) and `line.rs` (the shapely calls);
  `units::Offset`, a signed length.
- `curvyo-embroidery-core` (own code): `OpKind::SatinColumn`; `operation_settings.rs` split into
  `operation_settings/` (`mod.rs`, `line.rs`, `fill.rs`, `satin.rs`) with signed values, switches
  and the zigzag underlay inset that follows half the contour's until typed; `satin_rails.rs`
  (one path to two rails); `PlanItem::width_points`; `StitchPlan::no_rails`; goldens
  `embroidery_satin_column_{rails,width,ring,underlays}.dst`.
- `curvyo-render-core`: `Glyph::SatinColumn`.
- `curvyo-editor-wasm`: the kind in the Select bar's new order with `KindButtonView::second_row`,
  the press, rows (line 3, numbers, switches), the no-rails warn check, the width points in the
  stitch input and its shift test, a variable stroke's drawn outline kept from the live input;
  format 82 with `embroidery_page_v82.curvyo` and its damaged variant; budgets.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 82; the pins of every format test.
- `frontend`: kind, word, glyph, the Satin column body (Short stitches and Underlay headings, three
  switches with their strips), the tracks, the Operation group's expander and row 2
  (`curvyo.stitch-kinds-row2`).

### Tasks

- [x] E5.1 Split `operation_settings.rs` (behaviour kept, tests green) (EM19).
- [x] E5.2 Port: rails and rungs, node and proportional pairing, reversal, stations (56, 58).
- [x] E5.3 Port: pull compensation, short stitches, the three underlays in order (59 to 61).
- [x] E5.4 Settings: keys, ranges, messages, switches, damage, the derived zigzag inset (57, 61, 67).
- [x] E5.5 Own rails of one path from its width profile or stroke (56 c, d, 58 b, 62).
- [x] E5.6 Plan: the no-rails count, one tied run per column; four DST goldens read back,
  byte-identical, every earlier golden unchanged (64 to 66).
- [x] E5.7 Session: bar order and row 2 flag, press "Satin column 1", rows, warn check, the
  Operations view and summary equal to the file, cache input with width points (55 to 57, 63, 64,
  EM26).
- [x] E5.8 Frontend: glyph, body, tracks, expander and row 2 (55, 63, UX 20).
- [x] E5.9 Format 82 with the v82 goldens; the CNC v81 goldens become a format before (67).
- [x] E5.10 Budgets in release, thread CPU (68).

### Deviations and measurements

- **Width profile in criterion 58 (b)**: the `0110` profile interpolates between its points by
  smoothstep, so "0.5 mm growing linearly to 2.5 mm" holds at the two ends; the test checks every
  needle point at half the profile's local width within 0.1 mm (Proposal: criterion 58 (b) reads
  "half the local width").
- **The implied rungs** of two rails without rungs cut the rails at their nodes directly (a rung
  from node to node crosses each rail there) instead of intersecting a scaled rung line; same
  result, linear time. A crossing at a shared vertex counts once (shapely's intersection).
- **No two rails** (criterion 56): an item of three or more subpaths of which no other subpath
  crosses both rails, fewer than two subpaths with points, or one path with no stroke. Upstream
  would guess the two longest; Curvyo leaves it out with the warn check.
- **Joins**: the underlays and the top are joined by upstream's 2.5 mm running stitches
  (`add_running_stitches`); the join to the next group ends on that group's first point.
- **Underlay switches** are the built `ToggleButton` (the CNC Tabs' Skip inner shapes look) with
  Lucide `Minus`, `Equal` and `Activity` glyphs; `PanelSwitch` is not a component of the panel
  (Proposal, for the UX review).
- **Live input of a variable stroke**: the frame draws a path with a width profile as its filled
  outline, which made the item live and sewed it from the outline (no rails, Output-off look);
  such an item now keeps its committed stitches while the frame's object is that outline (a
  drag of it redraws at the release). The effect's shift test also compares the width points.
- Budgets (release, thread CPU, `family_effect_budgets`, 2026-11-30, load under 1): a Satin
  column with all three underlays on 1 m rails (two circles 3 mm apart) rebuilt after a move
  3.3 ms (16), on a 1 m path with 200 width points 9.3 ms (16, most of it the variable stroke's
  own outline), frames without an edit 0.5 to 1.5 ms (16).
- Tests changed on purpose: the kind lists of `embroidery/tests.rs`, `line_stitch_tests.rs` and
  `output_page.rs` (the new bar order); every format pin 81 to 82; the CNC v81 goldens read-only.

### Validation

- `cargo nextest run -p curvyo-inkstitch-core -p curvyo-embroidery-core`; `git status --short
  curvyo-embroidery-core/tests/fixtures` shows only the four new goldens.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/satin_column|embroider|stitch/)'`, `--test
  embroidery_page_format`; `cargo nextest run --release --profile nightly -p curvyo-editor-wasm
  --test family_effect_budgets -E 'test(/e68/)' -j1`; the full `CLAUDE.md` §7 gate once at the end.

## Slice 6: fills 1 (Contour fill; fill underlay, end row spacing, expand and staggers; criteria 69 to 80, Frage 495 A)

`adrs.md` EM18, EM20, EM25 to EM27; `ux-notes.md` 21.

### Affected crates/modules

- `curvyo-inkstitch-core` (GPL, transliterated, header and `NOTICE.md` row): `tatami_fill.rs`
  split into `tatami_fill/` (`mod.rs`, `grating.rs` with End row spacing and Staggers as a
  number, `runs.rs` with `pull_runs` and the rows' stitches); `contour_fill.rs` (`offset_polygon`,
  the ring tree, inner to outer, single and double spiral, `_make_fermat_spiral`); `offset.rs`
  (the shapely ring offsets through `i_overlay`, Round and Miter, integer math); `fill_underlay.rs`
  (`fill_stitch.py` `do_underlay`).
- `curvyo-embroidery-core` (own): `OpKind::Contour`; `operation_settings/fill.rs` gains Expand,
  Staggers, End row spacing (an off state), the underlay switch and its four numbers, the Contour
  numbers and picks; `fill_area.rs` (Expand and the underlay Inset through geometry-core
  `offset`, round joins; no offset at 0); five DST goldens.
- `curvyo-render-core`: `Glyph::Contour`.
- `curvyo-editor-wasm`: the kind in row 1 after Tatami, press "Contour 1", rows (line 3, numbers,
  picks, switches), the Operations view and summary from the builder; format 83 with
  `embroidery_page_v83.curvyo` and its damaged variant; budgets.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 83; the format pins.
- `frontend`: kind, word, glyph, the Contour body, the shared fill block (Expand, End row spacing,
  Underlay) on Tatami and Contour, Staggers on Tatami.

### Tasks

- [x] E6.1 Budget probe: 100 x 100 mm Contour at 0.25 mm and a 100 mm circle in release (80).
- [x] E6.2 Port split of `tatami_fill` (behaviour kept, goldens unchanged) (78).
- [x] E6.3 Port: End row spacing and Staggers in the grating and rows (72).
- [x] E6.4 Port: ring offsets, the ring tree, inner to outer, single and double spiral (70, 71, 74).
- [x] E6.5 Port: the fill underlay (73, 74).
- [x] E6.6 Settings: keys, ranges, picks, switches, the off End row spacing, damage (70, 72, 73, 75, 79).
- [x] E6.7 Own: Expand and the underlay Inset through geometry-core (72, 73, 74).
- [x] E6.8 Plan and goldens: five DST goldens read back, byte-identical, every earlier golden
  unchanged (76 to 78).
- [x] E6.9 Session: bar order, press "Contour 1", rows, Operations view and summary (69, 75, 76).
- [x] E6.10 Frontend: glyph, Contour body, fill block, Staggers (69, 75, UX 21).
- [x] E6.11 Format 83 with the v83 goldens (79).
- [x] E6.12 Budgets in release, thread CPU (80).

### Deviations and measurements

- **Grating direction** (criterion 72): the rows start at the side the grating's normal points
  away from; at Angle 0 that is the top of the area on the page (Y down), so End row spacing
  grows the gaps from the top edge (0.25 mm) to the bottom (0.494 mm): 84 rows on the 50 x 30 mm
  rectangle, 120 without.
- **Inner to outer's entry line** (criterion 70): upstream enters each child ring at the first
  point of its parent within 1.5 x Row spacing; started from the page origin (upstream's default
  start), every ring is entered at its corner nearest the origin, so the run descends from the
  outline to the innermost ring along one straight line (the square's diagonal, a ray around a
  hole) and the running stitch places needle points on it between the rings. Every other needle
  point lies on a ring within 0.1 mm; the tests check that, the entry line excepted (Proposal:
  criterion 70 reads "every needle point on a ring or on the entry line").
- **Offsets** (EM20): one `i_overlay` outline of the polygon with its holes per ring step (the
  outline shrunk and the holes grown together) on a fixed 0.001 mm grid in integer math, round
  joins at 18 degrees (shapely's resolution 5), miters at upstream's limit 10; each ring then
  simplified within 0.01 px as upstream, without which round joins multiply the nodes ring by ring.
- **Underlay join** (criterion 73): the underlay's last section runs into the top's first in one
  run through a straight 2.5 mm running stitch (upstream's running join; its travel graph is slice
  9), so no trim falls between them (Proposal).
- **End row spacing switched on** starts at twice the Row spacing, at most 2 mm (Proposal).
- `curvyo-inkstitch-core` now depends on `i_overlay` (MIT, already in the lock file through
  geometry-core), allowed by its `Cargo.toml` rule (ADR 0097 §2).
- Probe (E6.1, release, wall clock, 2026-11-30): a 100 x 100 mm Contour at 0.25 mm 1.8 ms; a
  100 mm circle 44 ms, 36 ms of it the 200 ring offsets (over the 20 ms of criterion 80's
  condition: for the architect).
- **Switches** (Clockwise, Underlay, End row spacing) are the built `ToggleButton`, as slice 5's
  underlays (`PanelSwitch` is not a component of the panel; Proposal, for the UX review).
- Budgets (release, thread CPU, `family_effect_budgets` `e80`, 2026-11-30): a 100 x 100 mm Contour
  at 0.25 mm rebuilt after a move 5.0 ms (25), a 100 x 100 mm Tatami with underlay 2.3 ms (30),
  frames without an edit 0.35 to 0.39 ms (16); probe, a 100 mm circle Contour 36 ms (no budget;
  over criterion 80's 20 ms condition, for the architect).
- Tests changed on purpose: the kind lists of `embroidery/tests.rs`, `line_stitch_tests.rs`,
  `satin_column_tests.rs` and `output_page.rs` (Contour after Tatami); the Tatami defaults'
  written map in `operation_settings/tests.rs` (the new keys); every format pin 82 to 83.

### Validation

- `cargo nextest run -p curvyo-inkstitch-core -p curvyo-embroidery-core`; `git status --short
  curvyo-embroidery-core/tests/fixtures` shows only the five new goldens.
- `cargo nextest run -p curvyo-editor-wasm -E 'test(/contour|embroider|stitch/)'`, `--test
  embroidery_page_format`; the budgets in release; the full `CLAUDE.md` §7 gate once at the end.

## Slice 7: fills 2 (Guided, Meander, Circular, Linear gradient; criteria 81 to 93, Frage 495 A)

`adrs.md` EM18, EM21 to EM23, EM25 to EM27; `ux-notes.md` 21.

### Affected crates/modules

- `curvyo-inkstitch-core` (GPL): `guided_fill.rs` (Copy rows anchored at the guide, staggers),
  `circular_fill.rs` (on E6's Fermat spiral), `meander_fill.rs`, `tiles.rs`, `tile_svg.rs`,
  `graph.rs`, `prng.rs`; the tiles `hexagon` and `diamond-square` under `tiles/<id>/`.
- `curvyo-embroidery-core` (own): the four kinds and their settings; `guide_lines.rs` (which guide
  an area takes and the two checks); `gradient.rs` (EM22); the Circular centre; Parallel offset
  rows by geometry-core `open_parallel`; five DST goldens.
- `curvyo-document-core`: `own_item_registers.rs` shared by `own_tabs.rs` and a new
  `own_centres.rs`; `CURRENT_FORMAT_VERSION` 84.
- `curvyo-render-core`: four glyphs.
- `curvyo-editor-wasm`: the kinds at the end of row 2, rows, Pattern pick data, Re-roll seed, the
  Circular centre handle and item part, the dashed guide line; format 84; budgets.
- `frontend`: kinds, words, glyphs, bodies, Pattern pick, seed button, centre handle.

### Tasks

- [x] E7.1 Budget probe: 100 x 100 mm Meander and Guided Copy in release (93).
- [x] E7.2 Port: Guided Copy and its rows; Parallel offset rows passed in (82, 87).
- [x] E7.3 Port: Circular on the Fermat spiral (84, 87).
- [x] E7.4 Port: tiles, tile reader, graph, prng and the meander walk (83, 87).
- [x] E7.5 Own: guide assignment and checks, Gradient rows (EM22 property test), Circular centre
  (82, 84, 85).
- [x] E7.6 Settings and the underlay on Guided, Meander and Circular (82 to 86, 88, 92).
- [x] E7.7 Plan and goldens: five DST goldens, every earlier golden unchanged (89 to 91).
- [x] E7.8 Own centres in document-core (84, 92).
- [x] E7.9 Session and frontend: kinds, rows, Pattern pick with its tile previews, Re-roll seed
  (81, 88); the centre handle, its item part and the guide line look (84, 89).
- [x] E7.10 Format 84 with the v84 goldens (92), own centres included.
- [x] E7.11 Budgets in release, thread CPU (93), the centre drag included.

### Deviations and measurements

- **Circular rows** (criterion 84): upstream sews the circles as contour fill's double spiral, in
  through every other circle and out through the rest, so each arm's distance from the centre
  changes by twice the Row spacing per turn and the two arms interleave one Row spacing apart.
  The test checks 2 mm per turn per arm and rows on 1 mm steps (Proposal: criterion 84 reads
  "the rows lie one Row spacing apart").
- **Circular on a circle**: the outermost circle of the spiral runs along a circular outline and
  leaves it in slivers, so a circle is a few runs, not one.
- **Meander coverage** (criterion 83): the walk grows by random detours of at most 7 and 10
  edges as upstream, so it need not reach every node; on the default hexagon every point of a
  60 x 40 mm rectangle lies within a tile cell (6.9 mm) of a stitch (worst 4.4 mm), on
  diamond-square a hole of 25 mm remains at Seed 0. The test checks the coverage on hexagon only
  (Proposal: criterion 83's coverage reads "on the default tile").
- **Meander tile names** are upstream's `tile.json` names ("hexagonal lattice", "diamonds and
  squares"); ids `hexagon` and `diamond-square` are stored. N3-11a is not ported (EM23), so
  21.4's line-3 example reads "hexagonal lattice, 100 %, 0°".
- **Guided rows** (criterion 82): stitches at fixed steps from each row's staggered start (as
  upstream's stagger positions), cut where the row crosses the outline; parts of neighbouring
  rows join a section when their ends are within 5 x Row spacing (at least 1 mm) and the join
  lies inside or on the outline (the port's stand-in for upstream's travel graph, slice 9).
- **Guide assignment** (criterion 82): groups are numbered by the caller; with no guide in the
  area's groups the nearest guide to the middle of its bounds is taken (Proposal).
- **Circular centre**: the centroid of the area after Expand (upstream's `shape.centroid` of the
  fill shape) or the item's own centre.
- Probe (E7.1, release, wall clock, 2026-11-30): a 100 x 100 mm Meander at 100 % 2.2 ms
  (hexagon), 1.4 ms (diamond-square); a 100 x 100 mm Guided Copy along an arc 1.0 ms (427 rows);
  a 100 x 100 mm Circular at 0.25 mm 30 ms (332 parts, most of it the spiral's 20 points per
  stitch length before simplification).
- **Own centres** (criteria 84, 92): `own_item_registers.rs` now holds what every per-item
  register shares (the families and prefixes, the key text, the removal with the membership and
  the item), `operation_records.rs` the reads and writes, `own_centres.rs` the `{ u, v }` model
  (shares rounded to 10^-6). The box is the **area's** bounding box (its closed outlines before
  Expand), so an item of one path stores its centre in its own box; a group item in a Circular
  stores one `{ u, v }` that each of its areas applies to its own box (Proposal). A drag past the
  box stops at its edge (Proposal: the register cannot hold a centre outside it). A damaged
  register (outside the box, unknown field, not a number) sews from the centroid, counts into the
  page's damaged-values notice and stays unchanged; it is never "runs nothing" as a damaged tab
  register is.
- **Centre handle** (UX 21.7): the Parameter handle on each selected item of a Circular
  operation, after the tabs and start markers in the pointer chain; the drag feeds its centre to
  the stitch cache on every move (the held Operations view look is bypassed while it is live),
  release one step "Move centre"; Delete or Backspace on the current handle and the item part's
  Reset centre (`edit_operation_field` "reset_centre", its own step) one step "Reset centre".
- **Cache shift** (EM26): a cached item is moved instead of rebuilt only without a guide and
  with its own centre moved as far as its outlines; before, a dragged guide or centre over an
  unmoved area kept the old rows.
- **Guide line** (criterion 89, UX 21.8): the builder returns a Guided guide's line in the stitch
  frame (`ItemStitches::guide_line`); the Operations view draws it after every stitch, dashed 8
  on 4 screen px, 1 device px in the thread over a 3 device px casing, and no longer as an item
  that runs nothing.
- **Pattern pick** is the built `OutputPick` (the Work area pick look) with an optional 16 px
  glyph per option and at the button; the Meander body draws each tile's lines from the session
  (1 px, non-scaling), nothing per tile in the frontend.
- **Port speed-ups** (output unchanged, every DST golden byte-identical): Douglas-Peucker and the
  ring reorder search squared distances, `Line::substring` finds its vertices by bisection.
- Budgets (release, thread CPU, `e93_a_circular_centre_drag_redraws_per_move`, 2026-11-30): a
  Circular centre drag at 0.25 mm, per move and its frame: 50 x 50 mm 6.8 ms (16), 100 x 100 mm
  23.2 ms (25; 26.3 ms before the speed-ups); a 100 x 100 mm Circular rebuilt 20.6 ms (25).
- Probe (release, thread CPU, 2026-11-30): the 100 mm circle Contour stays 36 ms (criterion 80's
  20 ms not reached; within the 40 ms accepted as Proposal). Profiled: the 199 ring offsets
  through `i_overlay` are all of it (about 180 us each on the simplified 256-gon rings); a faster
  offset would change the 0.001 mm grid result and with it the E6 goldens (criterion 91).
- **Re-roll seed** sends `seed` = `next` through the operation field edit: the next Seed (0 after
  9999), one step "New seed".
- **Guides in the live frame**: the stitch cache reads each area's guide from the committed
  document, so a dragged guide redraws its areas at the release.
- Budgets (release, thread CPU, `family_effect_budgets` `e93`, 2026-11-30): 100 x 100 mm items at
  0.25 mm rebuilt after a move: Guided Copy 4.0 ms (25), Meander 2.6 ms (50), Circular 22.8 ms
  (25, after a one-pass resample of the spiral rings; 28.9 ms before), Gradient 1.1 ms (25);
  frames without an edit 0.2 to 0.4 ms (16).
- Tests changed on purpose: the kind lists of `embroidery/tests.rs`, `line_stitch_tests.rs`,
  `satin_column_tests.rs` and `output_page.rs` (the four kinds at the end of row 2); every format
  pin 83 to 84.

## Slice 8: fabrics (criteria 94 to 104, Frage 418 A)

`adrs.md` EM24 to EM27, `0159` `adrs.md` L1 to L5; `ux-notes.md` 22.

### Affected crates/modules

- `curvyo-embroidery-core`: `fabric.rs` (values, ranges, edits), `fabric_builtins.rs` (six, fixed
  ids), `fabric_file.rs` (format 7 in `materials/`, merge), `fabric_apply.rs` (criterion 98's
  table, effective settings, overrides, the page link, the output line); goldens
  `tests/fixtures/fabrics/` and `embroidery_fabric_knit.dst`.
- `curvyo-document-core`: `refresh_process_registers` (the save refresh of a register in the
  material refresh's reserved commit); `CURRENT_FORMAT_VERSION` 86 (85 is P5's).
- `curvyo-ui-core`: `PanelTab::Fabrics` after Operations on an embroidery page.
- `curvyo-editor-wasm`: `session/embroidery/fabrics.rs` (library, Fabrics tab commands, journal
  kind `Fabric`), `fabric_page.rs` (link, pick, effective settings, refresh), `fabric_view.rs`;
  overrides carried by every operation write; `library_sync_kinds.rs` split out of
  `library_sync.rs` with the fabric arms (L2); Machine group, output group and row fields;
  `wasm_embroidery.rs`; format 86 goldens; budgets.
- `frontend`: `FabricsTab.tsx`, the Fabric pick and its state row in `MachineGroup`, override
  lines and Reset to fabric in `FamilyBody.tsx`, the Output line, `useWorkbenches` fabrics.

### Tasks

- [x] E8.1 Core: fabric values, six built-ins, record read/write/merge with goldens (95, 96, 101).
- [x] E8.2 Core: resolution table, overrides, link, output line; Knit DST golden, earlier goldens
  unchanged (97 to 99, 102).
- [x] E8.3 Session: fabric library from `materials/`, Fabrics tab commands with session-only undo
  (94, 95), Fabric pick, overrides, Reset to fabric, live edit, missing state and Save to library
  (97 to 100).
- [x] E8.4 Sync: `materials/` arms dispatch on `kind` (L2), a fabric converges between devices (100).
- [x] E8.5 Format 86 with the v86 goldens (103).
- [x] E8.6 Frontend: Fabrics tab, Fabric pick, override lines, Reset to fabric, Output line (94 to
  99).
- [x] E8.7 Budgets in release, thread CPU (104).
- [x] E8.8 Own fabrics' order (L3, UX 22.1), L4's first-pump test, the Embroidery chip (UX 22.1).

### Deviations and measurements

- **Damaged link values** (criterion 103) read as Woven cotton's value of that field, with the
  page's damaged-values notice (Proposal).
- **Other records in `materials/`**: the fabric reader checks `kind` before anything else, so a
  laser or cutter material (any size), an unknown kind or a record without `kind` is skipped
  silently; only `kind = "embroidery"` can be "Damaged fabric" or "Needs a newer Curvyo".
- **Steps**: the Fabrics tab's steps use the Machines tab's root marker (`commit_machine_edit`)
  with their own History names ("Add fabric", "Duplicate fabric", "Rename fabric", "Edit fabric",
  "Delete fabric", "Save fabric to library"); the library journal keeps the record texts (kind
  `Fabric`), so their undo is reachable only in the session (`0028` criterion 32). "Use fabric"
  and "Reset to fabric" are document steps.
- **Values last seen** follow the library after every Fabrics-tab step, a sync arrival and at a
  save, in the reserved commit of the material refresh (no step, no history row).
- **Line 3** marks a typed Row spacing, Zigzag spacing or Pull compensation " typed" ("0°, 0.3 mm
  typed, 3 mm, underlay"); the "Fabric 0.40" line sits under the field (the Value field's
  `line`), "Fabric: on/off" under a switch turned against the fabric.
- **Sync arrival notice** of a fabric is the materials one ("Material X arrived from your
  devices.") (Proposal).
- Budgets (release, thread CPU, `family_effect_budgets` `e104`, 2026-11-30): the Fabrics tab
  with 200 fabrics 1.6 ms (50); Knit picked on a page with 20 Tatamis of 100 x 100 mm, the
  regeneration and its frame 42 ms (500).
- **Own fabrics' order** (L3): Up, Down, Alt+arrows and drag move an own fabric in the shared
  `material-order.json` (no step, as Materials); every other family's id keeps its position and
  only ids no file in `materials/` has are pruned (`reorder_family` in laser-core, used by the
  laser move too). The Fabric pick lists the own fabrics in the same order.
- **L4:** the group glue hands the session, once at the first pump after a resume, every entry
  the list held; the session applies those with no local record (an older build skipped them).
- **Header chip:** the Fabrics tab is page-scoped, so its header carries the Embroidery chip;
  the tester test `acceptance_0098_tester.test.ts` AC6's tab list gains `fabrics`
  (lead-authorised, deliberate).

## Slice 9: stitch order and direction (criteria 105 to 117, Frage 423 A)

### Affected crates/modules

- `curvyo-document-core`: `own_entries.rs` (the `entry.<key>` codec moved down from laser-core,
  a start and a direction together allowed), `own_fill_ends.rs` (`fill_ends.<key>`, `{ u, v }`
  markers as own centres), `own_item_registers.rs` (the prefix joins `RECORD_PREFIXES`).
- `curvyo-laser-core`: `cut_entry_records.rs` reads through the moved codec and keeps its rule
  (both together is damage); laser goldens unchanged.
- `curvyo-embroidery-core`: `sewing_order.rs` (Order, Travel, Trim after, Ties in
  `op_settings`), `item_direction.rs`, `stitch_order.rs`, `fill_ends.rs`, `emit.rs` (Trim over,
  Trim after), `plan.rs` (`ItemSewing` per item, `SewingOrder` per operation, Trim over per
  page), `item_runs.rs` (a fill turned toward its targets).
- Later: `curvyo-inkstitch-core/src/tatami_fill/` (travel, EM42), `curvyo-editor-wasm` (records,
  settings, markers, chevrons, format 89), the front end.

### Tasks

- [x] P1. Upstream path at `42e771e9` confirmed: `lib/stitches/auto_fill.py` does not exist;
  `build_fill_stitch_graph`, `build_travel_graph`, `find_stitch_path`, `travel` and
  `path_to_stitches` are in `lib/stitches/tatami_fill.py` (953 lines; finding 2 corrected).
- [x] P2. Time the travel graph of a 100 x 100 mm Tatami with ten round holes (117's condition):
  `curvyo-editor-wasm/tests/embroidery_travel_budget.rs` (thread CPU, release, median of 20,
  asserted at 20 ms). First port 28.7 ms; with the output-keeping levers of EM43 (segment index
  for both queries, the search's tables kept between searches, reused buffers, bounds before the
  exact tests) 16.6 ms on the dev VM (wall, release, alone). Under 20 ms: no numbers for the
  architect.
- [x] P3. `entry.<key>` codec to document-core, laser re-reads it (106, 107, 116).
- [x] P4. `fill_ends.<key>` codec and prefix (108, 116).
- [x] P5. Order settings: read, write, edit, damage as default (109 to 111, 116).
- [x] P6. Direction and start point of line items; Right to left and Left to right start
  (106, 107, 109).
- [x] P7. Order of items: Drawing, Right to left, Left to right (109).
- [x] P8. Trim over, Trim after, Ties (111); fill Start and End with Travel off (108).
- [x] P9a. Goldens `embroidery_direction`, `_fill_start_end`, `_right_to_left`, `_trims`
  (114); every earlier golden unchanged (115).
- [x] P9. Travel graph port (EM39 to EM43) into `curvyo-inkstitch-core/src/tatami_fill/`
  (`fill_graph`, `travel_edges`, `travel_graph`, `stitch_path`, `travel_fill`) and the crate
  root (`multigraph`, `eulerize`, `segment_index`, `clamp_path`, `smoothing`), with NOTICE rows
  (110, 112); Guided, Circular, Gradient and the underlay travel; golden
  `embroidery_travel_hole` (114); `graph.rs` unchanged.
- [x] P10. Editor: the records (`entry.<key>` by outline index, `fill_ends.<key>` in the item's
  box) and the order settings into `PlanItem::sewing` and `PlanOperation::sewing`
  (`session/embroidery/sewing.rs`), the cache key (the stitch input carries the operation's
  `SewingOrder`, the assembly key Trim over and each operation's settings), Trim over on the
  page (`x.curvyo.embroidery.trim_over_mm`), format 89 with goldens `embroidery_page_v89` and
  its damaged variant (113, 116); new fill operations write Travel on; the order settings are
  written only when they differ from the defaults, so an untouched operation keeps its file.
- [x] P11 (part). The Order block (Order 2 x 2, Travel on Tatami, Guided, Circular and Gradient
  only, Trim after, Ties), the item part (Start and End readouts, Automatic, Direction) and Trim
  over in the Output group (`ux-notes.md` 23.2, 23.5, 23.6); the commands for the fill markers
  (`item_fill_start`, `item_fill_end`), Automatic start and end, one step each (106 to 111).
- [x] P11 (rest). The canvas: start dot and chevrons on selected line items, block-start
  arrowheads in the Toolpath view, the closed-line start marker and the fill Start triangle and
  End square with their drags (105, 107, 108 handles, `ux-notes.md` 23.1, 23.3, 23.4); the
  budgets of the marker drag and of 1,000 items (117). `session/embroidery/markers.rs`,
  `marker_drag.rs`, `marks_geometry.rs`, the arrowheads in `draw.rs`; the laser's start triangle
  and chevron moved to the family-neutral `session/operations/path_marks.rs`; the closed start
  from `curvyo-embroidery-core` `closed_start` (the arc `directed` turns the outline at). Tests
  `marker_tests.rs`, budgets `tests/embroidery_order_budget.rs` (release, thread CPU, dev VM
  2026-11-30): the order of 1,000 items 0.09 to 0.14 ms by Order (budget 50 ms); a Start marker
  drag on a 50 x 50 mm Tatami with Travel off 0.52 ms per move with its frame (budget 16 ms);
  with one of the 20 Tatamis of 33 (a) selected, a frame without an edit 0.82 ms and a hover
  move with its frame 0.76 ms (budget 16 ms).

### Deviations and measurements (Proposal)

- **networkx:** upstream pins no version; the searches match networkx 3.4.2 (read in its
  `generic.py`: `shortest_path` with a weight is `bidirectional_dijkstra`, without one
  `bidirectional_shortest_path`): forward first, one counter for both heaps, ties by push order,
  a multigraph edge weighing its lightest key (a missing weight 1). networkx's `copy()` and
  `MultiGraph(G)` reorder each node's neighbours (earlier nodes first), which the walk follows.
  The two transliterated searches and the networkx parts of `eulerize` carry networkx's
  BSD-3-Clause notice (`multigraph/search.rs`, `eulerize.rs`; `NOTICE.md` rows and full text).
- **Travel scope:** per polygon (outline and its holes, outline 0 the outer one, projections
  from each ring's first point); the polygons of one item in order of their distance from Start,
  each after the first starting where the last ended, only the last aiming at End; disjoint
  parts still join by the built rule. A disconnected fill graph is planned per part.
- **Automatic with Travel on:** the fill begins at upstream's first fill-graph node and ends near
  it; Right to left and Left to right pass the rightmost and leftmost points.
- **Underlay with Travel on:** planned with travel from Start; the top starts at the underlay's
  last needle point (as upstream); the 2.5 mm join stays and is one short stitch there.
- **Gradient with Travel on:** its own tatami rows (not upstream's intersected lines) with
  underpath off, the travel before the first row and after the last left out (upstream
  `remove_start_end_travel`; Curvyo has no "stop at ending point").
- **Guided and Circular:** travel gratings at angle 0 (no guide angle; Circular has no fill
  angle); a Circular spiral in one part stays one run.
- **A repeated needle point** (a travel's end and the next row's start) is sewn once.
- **Travel switch** (lead decision): shown on Tatami, Guided, Circular and Gradient only; Contour
  and Meander have no travel upstream.
- **Entries on embroidery** are keyed by the outline's index (`"0"`, `"1"`), as the laser's
  Cut-out keys them.
- **Fill Start and End with Travel off:** the fill's runs as sewn, all reversed, and for Tatami
  and Gradient with every row sewn the other way (rows kept in order); the variant nearest both
  wins, Start counted twice. A snake of an even row count that begins at a corner ends on the
  same side, so criterion 108's test (Start bottom-left, End top-right, 50 x 30 mm at 0.25 mm:
  120 rows) meets Start within 0.35 mm and ends on the top edge, at the top-left corner. For the
  product owner: the test's End holds with Travel on (P9) or an odd row count.
- **Ties:** a block's ties are the tie-in's four and the tie-off's four needle points (the built
  `ties.rs`), so Ties off removes eight per block, not six (criterion 111's wording).
- **Canvas marks (P11):** chevrons follow the midpoints of a block's stitches (a satin's centre
  line, a bean stitch's repeats folded); their direction is taken over the last 12 screen px (at
  least 2 mm) so a tie stitch never turns one. The block-start arrowhead and a fill Start's tip
  point to the first needle point 2 mm on (past the tie-in). The arrowheads are cut at the play
  head with the stitches (E9). A closed line's start marker sits on its flattened outline at the
  arc `directed` uses; an item of closed outlines shows no dot. A Satin column shows no start
  marker (its rails turn by Direction only). A fill marker dragged outside the area (holes
  outside, even-odd) holds at the nearest edge point; a drag writes the dragged item only.
- **Ties and Direction** are part of the item's stitches (`item_stitches` takes the operation's
  `SewingOrder`), not applied at assembly as EM33 has it; the cache key gains them (P10).
- **A Satin column** turns its rails by a set Direction only; Right to left does not turn it
  automatically (its rails would have to turn together).
- **Order settings** live beside the numbers in `op_settings` but are read by their own reader
  (`sewing_order.rs`), so `operation_settings/mod.rs` (484 lines) does not pass 500.
- The 111 test pair is two circles with an 8 mm travel (each sewn from its rightmost point).

### Validation

- `cargo nextest run -p curvyo-embroidery-core -p curvyo-document-core -p curvyo-laser-core`
  (`stitch_order`, `dst_goldens`, the codecs' unit tests).

## Slice 10: formats 1 (JEF, EXP, PES/PEC; the Licences view; criteria 118 to 127, Frage 424 A)

### Affected crates/modules

- `curvyo-embroidery-core`: `stitch_steps.rs` (the step splitter; DST moved onto it),
  `job_file.rs` (`write_job`, one match), `jef_write.rs` with `jef_hoops.rs`, `exp_write.rs`,
  `pes_write.rs`, `pec_write.rs`, `pec_thumbnail.rs`, `thread_charts.rs`, `thread_match.rs`,
  `profile.rs` (`OutputFormat` Jef, Exp, Pes), `profile_file.rs` (record format 11), `NOTICE`,
  `NOTICE.md` rows; test readers in `tests/readers/`, goldens in `tests/format_goldens.rs`.
- `curvyo-inkstitch-core`: `NOTICE` and `LICENSE_TEXT` exported.
- `curvyo-document-core`: format 91 (opaque).
- `curvyo-editor-wasm`: the Output pick (`machines/fields.rs`, `values.rs`, `FieldKind::Pick`),
  `embroidery/export.rs` (`write_job`), `licences.rs` (`licences_json`), goldens
  `embroidery_page_v91.curvyo` and its damaged variant, budget `embroidery_format_budget.rs`;
  `curvyo-inkstitch-core` moves from dev-dependencies to dependencies (the Licences view; it was
  in the build through embroidery-core, the lock file is unchanged).
- Front end: `MachineBody.tsx` (the pick), `InlinePickList.tsx` (`ariaLabel`), `FileTab.tsx`
  (the Licences opener), `LicencesPane.tsx`, `hooks/useLicencesPane.ts`, `lib/licences.ts`,
  `App.tsx` (the side pane).

### Tasks

- [x] L0 (lead decision 2026-12-01, Proposal): on the Silhouette Cameo 5 a Cut defaults to Tool 2
  (`0159` plan.md, uncertain items; criterion 69 wording note for the PO there).
- [x] L1. `stitch_steps.rs`; DST onto it, its 29 goldens byte-identical (125).
- [x] L2. Thread charts and the CIELAB match (120, 122); EXP, JEF with hoops, PEC and PES v1
  writers (119 to 122); `write_job`; Export job file writes the machine's format (118).
- [x] L3. Test readers and goldens `embroidery_mvp_two_colours` and `embroidery_long_jump`
  (`.jef`, `.exp`, `.pes`), read back to needle points, counts, extents, colours, thumbnails
  count; two writes byte-identical; 40 mm travel is four JEF jumps (119, 123).
- [x] L4. Record format 11 (126); format 91 with goldens and the damaged variant (126).
- [x] L5. The Output pick in the Machines tab, row line 2, machine line (118, UX 24.1).
- [x] L6. The Licences view: notices compiled in, `licences.rs`, the drift test, the File tab
  opener and the side pane (124, UX 24.2).
- [x] L7. Budget (127): release, thread CPU, median of 9, dev VM 2026-12-01: DST 0.67 ms, JEF
  0.60 ms, EXP 0.50 ms, PES 1.01 ms (budget 50 ms each).

### Deviations from pyembroidery and uncertainties (Proposal)

pyembroidery read at `c16d1b46` (cloned 2026-12-01). The PES mode is version 1, not truncated
(pyembroidery's default): `#PES0001`, one `CEmbOne` with `CSewSeg` segments and the colour log,
then the PEC block. Cross-check: pyembroidery's own readers (run on the goldens from the clone)
read the JEF, EXP and PES goldens of the two-colour design to the same 1,264 needle points as its
DST reader reads `embroidery_mvp_two_colours.dst`, one colour change, three trims, and its PEC
thumbnail shows the design the right way up.

- **Travel jumps stay split at 12.1 mm by the plan** (DST's limit; the plan, the simulation and
  criterion 15's tests depend on it). `stitch_steps` splits again at the format's limit (JEF and
  EXP 127, PEC 2047 tenths), so only a step the plan did not split would differ; criterion 119's
  40 mm travel is four jumps either way, and a PES long jump is four 10 mm jumps, not one.
- **JEF trims:** pyembroidery writes none by default; Curvyo writes its `trims` mode (three zero
  jumps `80 02 00 00`, `trim_at` 3) so the trims reach the machine and read back (123). Whether a
  Janome machine cuts on them is unverified (no machine).
- **JEF date:** fourteen `0` characters instead of the write time (criterion 119).
- **JEF extents:** the four sides from the work-area centre (left, top, right, bottom) instead of
  pyembroidery's symmetric half sizes; the hoop edge distances per side, all `-1` when one side
  leaves the hoop.
- **JEF hoop:** the smallest of pyembroidery's five hoops (by area: 50 x 50, 110 x 110,
  126 x 110, 140 x 200, 200 x 200 mm) that holds twice the farther side on each axis (`<=`);
  none holds: 200 x 200 (pyembroidery's `get_jef_hoop_size` uses `<`, never picks 110 x 110 for a
  small design and falls back to 110 x 110).
- **Colours:** nearest by CIELAB (D65) CIE76, ties to the lowest index, the charts' placeholder 0
  never written (criterion 120); pyembroidery uses its own red-mean distance, JEF's non-repeat
  patch and PEC's unique palette, which Curvyo leaves out: two operations of near colours may
  get one chart colour. The two-colour design: Janome 42 (Cardinal Red) and 12 (Blue), PEC 48
  (Carmine) and 2 (Blue), checked against an independent Python CIELAB.
- **PEC label:** cut to 16 characters as criterion 122 says (pyembroidery cuts to 8 and pads to
  16); characters outside printable ASCII as spaces. Whether older Brother machines show more
  than 8 is unverified.
- **PEC trims:** pyembroidery marks every jump after the first with the trim code; Curvyo marks
  only the first jump after a trim, the others with the jump code, so a short travel within one
  colour is not cut and the trims read back (123).
- **PEC and PES bounds:** the needle points' bounding box (pyembroidery's `bounds` also counts
  jumps and the centre); the PEC size, the thumbnails and the `CEmbOne` frame use it.
- **Thumbnails:** each needle point one pixel, as pyembroidery draws them (not lines; EM38's
  "one line per stitch" is read as one mark per stitch).
- **Output pick accessible name:** "Output format" (UX 24.1), the visible text "Output: PES".
- **Licences view data:** the Ink/Stitch and pyembroidery sources and commits are constants in
  `licences.rs`, checked against the notices by the drift test; the "Ported files" are the
  notices' table rows' first cells and bullet rows' first code spans (line scanning, no Markdown
  parser); pyembroidery's licence text is the notice's fenced block. Each entry also shows its
  notice in full ("Notice", monospace), so the networkx BSD-3-Clause notice inside the Ink/Stitch
  notice reaches the app; the view shows the three entries of the criterion.
- **Tests changed on purpose:** the File tab's button lists of `acceptance_0051_tester`,
  `fileTab` and `exportSvgSection` gain the Licences opener (criterion 124, UX 24.2 put it
  there).
- **Cameo 5 Cut carriage** is left out of `differs` (not stored), so a page on an own copy of the
  Cameo 5 does not read as differing (`an_own_cameo_5_page_does_not_differ_from_its_machine`).
- **CI:** the wasm golden job runs `format_goldens` beside `dst_goldens` (EM35).
- **Goldens of format 91** are written by a session and are not byte-reproducible between runs
  (as the v90 ones); the tests read them.

### Validation

- `cargo nextest run -p curvyo-embroidery-core` (`format_goldens`, `dst_goldens` unchanged,
  writers' unit tests); `-p curvyo-editor-wasm --lib -E 'test(/format_tests|licences|machines/)'`;
  `--test embroidery_page_format_v91`; the budget with `--release --profile nightly --test
  embroidery_format_budget`; `frontend/tests/licences.test.ts`.
- Not tried: a Janome, Melco or Brother machine; the wasm comparison of the PES golden in Node
  (`format_goldens` is written for it, not run here).

## Slice 11: formats 2 (VP3, XXX, U01; criteria 128 to 133)

Implementer, 2026-12-01. Branch `story/machine-families-2`. pyembroidery read at `c16d1b46` (the
clone of 2026-12-01): `Vp3Writer.py`, `XxxWriter.py`, `U01Writer.py`, their readers and
`EmbEncoder.py` (the needle numbering).

### Affected crates/modules

- `curvyo-embroidery-core`: `profile` (`Vp3`, `Xxx`, `U01`: keys, labels, file types "Pfaff
  VP3", "Singer XXX", "Barudan U01", makers), `stitch_steps` (`steps_split` with a jump limit of
  its own, `records` in pyembroidery's Y-down frame; `steps` unchanged), new `vp3_write`,
  `xxx_write`, `u01_write`, `job_file` (`write_job` takes the operation names, `block_names`),
  `profile_file` (record 12), `NOTICE.md`; goldens `embroidery_mvp_two_colours.{vp3,xxx,u01}`,
  `embroidery_long_jump.{vp3,xxx,u01}`; test readers `tests/readers/{vp3,xxx,u01}_read.rs`.
- `curvyo-document-core`: format 94 note and bump.
- `curvyo-editor-wasm`: `session/embroidery/export.rs` (the operation names for VP3); goldens
  `embroidery_page_v94.curvyo` and its damaged variant; the budget of criterion 127 covers the
  three formats through `OutputFormat::ALL` (criterion 133).

### Tasks

- [x] E11.1 Core: the three formats, keys and labels, record 12 (128, 132).
- [x] E11.2 Core: writers, step split, goldens and test readers (128 to 131).
- [x] E11.3 Session: Output pick rows, export names and types, VP3 thread names (128, 129).
- [x] E11.4 Format 94 goldens with a VP3 page, damaged variant (132).
- [x] E11.5 Budget (133).

### Deviations from pyembroidery and uncertainties (Proposal)

- **Step limits** as each writer's settings: VP3 needle steps 255 and jumps 3200 tenths, XXX 124,
  U01 127. Curvyo splits a long step into equal parts (as for DST, JEF, EXP, PES), not
  pyembroidery's jump-then-needle contingency; the plan's stitches never exceed 12.1 mm.
- **Bounds:** the needle points' bounding box, as E10 (pyembroidery's `bounds` counts every
  record).
- **VP3:** "Curvyo" replaces "Produced by     Software Ltd" in both places; each colour block's
  thread name is the name of its first operation (two operations of one thread in a row are one
  block); catalog number and brand empty. The end is written as a trim (`80 03`), as
  pyembroidery writes it, so a read-back counts one trim more; a block's start from the centre
  is truncated to whole tenths as pyembroidery does, so needle points read back within 0.1 mm
  (criterion 131), not exactly.
- **U01:** a needle set `08 + n` stands before the first stitch and at each colour change, the
  needle 1 to 5 in turn (pyembroidery's default `needle_count` 5), as its encoder writes a colour
  change for U01; the test reader treats a needle set before the first needle point as no colour
  change.
- **XXX:** header B (pyembroidery's `write`), the colour table padded to 21 slots.
- **The test readers** read the files as pyembroidery's readers do, Y up for the plan's frame;
  VP3's reader keeps pyembroidery's `abs_x != 0 and abs_y != 0` rule for a block's start move.
- `write_job` gains the operation names (one per plan operation), so VP3 can name its threads.
- **Tests changed on purpose:** the Output pick's rows (`format_tests.rs`) gain VP3, XXX and U01;
  the unknown spelling of the format tests is now `hus`; record tests write format 12.

### Validation

- `cargo nextest run -p curvyo-embroidery-core`; `git status curvyo-embroidery-core/tests/fixtures`
  shows only the six new goldens; every earlier golden is byte-identical.
- `cargo nextest run -p curvyo-editor-wasm --test embroidery_page_format_v94` and the session
  test `criterion_128_vp3_xxx_and_u01_export_with_their_names_and_types`; the budget with
  `--profile nightly` in release: VP3 0.66 ms, XXX 0.59 ms, U01 0.88 ms (50 each).

## Slice 12: read embroidery files (criteria 134 to 145, Frage 432 A)

Implementer, 2026-12-01. Branch `story/machine-families-3`. pyembroidery read at `c16d1b46`
(`DstReader.py`, `JefReader.py`, `ExpReader.py`, `PesReader.py`, `PecReader.py`,
`Vp3Reader.py`, `XxxReader.py`, `U01Reader.py`, `EmbPattern.interpolate_trims`). No format bump
(criterion 144, ADR 0097 decision 9).

### Affected crates/modules

- `curvyo-embroidery-core`: new `read/` (`mod.rs`: `ImportFormat`, `read`, `EmbroideryRead`,
  `ReadThread`, the eight fallback colours; `dst.rs` moved from `dst_read.rs`, `jef.rs`,
  `exp.rs`, `pec.rs`, `pes.rs`, `vp3.rs`, `xxx.rs`, `u01.rs` moved from `tests/readers/`), new
  `file_frame.rs` (page mm to file tenths and back; `plan.rs` uses it), `thread_charts` (index to
  RGB), `NOTICE.md` rows; `tests/readers/` goes; third-party fixtures
  `tests/fixtures/embroidery_import/`.
- `curvyo-editor-wasm`: new `session/embroidery/import.rs` (layer, groups, paths, Manual
  operations, one batch "Import embroidery"), `session/image_import.rs` (the Import button's
  batch routes an embroidery file by its extension, picker and drop alike), `svg_import.rs`
  (`import_centre` shared), `wasm_embroidery.rs` binding, `wasm_image_import.rs` (busy notice
  from 1 MiB), the budget `tests/embroidery_import_budget.rs`.
- `curvyo-ui-core`: history name and step scope of `import_embroidery`.
- `curvyo-app`: the Import dialog's filter "Embroidery files"; `frontend/src/platform/host.ts`:
  the browser picker's accept list. Drop needs no change (the session routes by name).
- `docs/design-system.md`: the Import button row's amendment loses "draft".

### Tasks

- [x] E12.1 Session first test: a Manual stitch sews a repeated node and a one-node path (EM45).
- [x] E12.2 Core: readers as product code, full grammars, `truncated`, threads (134, 138, 139, 143).
- [x] E12.3 Core: `file_frame` pair tested as inverses (136, 140); JEF/PEC tables distinct (140).
- [x] E12.4 Core spike: every writer golden read, cut into runs, Manual plan, written byte-identical (140).
- [x] E12.5 Session: import onto an embroidery page and another page, one step, notices (135 to 139, 142).
- [x] E12.6 Session: the goldens imported and re-exported byte-identical (140).
- [x] E12.7 Third-party fixtures with pyembroidery's counts (141).
- [x] E12.8 wasm binding, picker filter and drop routing (134, ux-notes 25).
- [x] E12.9 Budgets (145).
- [x] E12.10 Import budget follow-up: no whole-document read in the import; the list scrolls to
  the first new row (ux-notes 25); criterion 140 names the `embroidery_trims.dst` exception.

### Deviations from pyembroidery and the ADRs, findings (Proposal)

- **Finding (criterion 140, for the architect and the PO):** `embroidery_trims.dst` was sewn
  with Trim over 10 mm, Trim after Always on one operation and Never on another, all in one
  colour. Imported, it is one Manual operation that cannot carry two Trim after rules, and
  criterion 140 says the import follows the rule. Its needle points and colour changes come back
  exactly (Trim over 10 mm set on the page), its trims follow the rule; it is the one golden of 41
  that is not byte-identical. The test names the exception; the criterion should name it too.
- **Manual stitch (criterion 36, EM45's first test):** it merged a repeated node and dropped a
  one-node path. Both are now sewn ("the needle goes down at each node"; criterion 135's single
  stitch); every earlier golden is unchanged.
- **Runs in core:** `EmbroideryRead::blocks` cuts the stitch list into colour blocks and runs in
  `curvyo-embroidery-core` (EM45 put it in the session), so the core test of criterion 140 and
  the session share one rule; the paths and operations are made in the session (criterion 143).
- **Readers:** DST runs pyembroidery's `interpolate_trims` at three jumps (Curvyo's trim
  sequence reads as before); JEF reads three zero jumps as a trim, then pyembroidery's 3 mm
  interpolation; PEC's duplicate colour as a stop is left out with its repeated thread and sewn
  on; a DST sequin mode record is a jump, a sequin eject a needle point; a U01 needle set or stop
  after the first needle point is a colour change; a JEF index 0 is a colour change without a
  colour (fallback); a VP3 block start is rounded to whole tenths (exact for our own files).
  Every read is bounds checked: a damaged file gives what came before the damage.
- **EXP has no header**, so any bytes named `.exp` read as stitches, as pyembroidery reads them;
  criterion 139's "not the format" cannot hold for EXP.
- **Direction:** one Entry register per operation on its group, outline 0 As drawn, covers every
  one-outline run (one record write per block, not per run).
- **Names:** a VP3 thread name names the group and the operation; group names are "Colour n" by
  the block's place among blocks with stitches.

### Validation

- `cargo nextest run -p curvyo-embroidery-core`: the goldens read back through the product
  readers (`format_goldens.rs`, `dst_goldens.rs`), `import_goldens.rs` (every golden re-written
  byte-identical, cut files, third-party counts), chart colours distinct.
- `cargo nextest run -p curvyo-editor-wasm --lib embroidery::import_tests`: criteria 134 to 140,
  142 through the session, every golden imported and exported again.
- Budget (`cargo nextest run --release -p curvyo-editor-wasm --test budget --profile nightly
  e145`), 50,000 stitches in eight colours, 1,000 runs: first frame after the import 27 ms
  (budget 100 ms), a frame without an edit 10 ms (16 ms), the import **270 ms (budget 200 ms,
  over)**. Finding for the architect: reading and laying out the file takes 1 ms; the document's
  `insert_drawing` of the 50,000 anchors alone takes 230 ms on a fresh document (the Loro write
  of 0024's budget note, about 4.6 us per anchor). Criterion 135 keeps every needle point as a
  node, so the budget cannot hold without a cheaper anchor write in `curvyo-document-core` or a
  new budget; the test asserts 200 ms and fails in the nightly release run until decided.
- **Follow-up 2026-12-01 (E12.10), thread CPU in release, quiet machine (load below 2):**

  | Part of the import | Before | After |
  |---|---|---|
  | Read, lay out, mint ids | 1 ms | 1 ms |
  | `insert_drawing` write (50,000 anchors) | 200 ms | 200 ms |
  | Commit of the step | 22 ms | 22 ms |
  | Whole-document read for the active layer and the selection | 40 ms | 0 (next frame) |
  | **Import (test median)** | **264 ms** | **218 ms** |
  | First frame after it (budget 100 ms) | 27 ms | 67 ms |

  The whole-document read moved to the first frame, which needs it anyway: the unchosen active
  layer is now the front-most top-level layer read from the top level alone (layers do not
  nest), and the import drops no inert object from its new groups (they are new in a new
  visible, unlocked layer). The anchor write is Loro's floor, not ours: a bare Loro document of
  the same shape (50,000 maps of five keys in movable lists) takes 135 to 160 ms to write and
  20 ms to commit; one map key is one operation (about 0.4 us), so the 300,000 operations of
  the unchanged format cannot get cheaper. Tried without effect: building the anchor maps
  detached and attaching once, and sharing the kind and zero-handle values (same operations;
  within noise). A path costs 7 us apart from its anchors. **Open for the architect:** 200 ms
  holds only with fewer operations per anchor (a format change) or a new number (about 230 ms
  with margin); the test still asserts 200 ms.

## Slice 13: patterns (criteria 146 to 157, Frage 498 C, Frage 509 default A)

Format 96 on the branch (criterion 156; fixed at the final PR). Built 2026-12-02 on
`story/machine-families-3`.

### Upstream files at the pin `42e771e9` (checked 2026-12-02)

- `lib/patterns.py` (95 lines): `_apply_stroke_patterns`, `_get_pattern_points`.
- `lib/stitches/cross_stitch.py` (353), `lib/stitches/cross_stitch_half.py` (146) and the cross
  geometry module at `lib/stitches/utils/cross_stitch.py` (486; EM50 asked the plan to confirm
  this path).
- `lib/stitches/tartan_fill.py` (828) and `lib/tartan/utils.py` (353; `stripes_to_shapes`,
  `_stripes_to_sett`). `lib/tartan/palette.py`, `colors.py`, `svg.py` are not ported (no palette
  codes, no SVG output).

### Affected crates/modules

- `curvyo-inkstitch-core`: `cross_stitch/` (`cells`, `cycles`), `tartan/`, `patterns`, `clip`
  (own replacement of the shapely calls), `tatami_fill::drawn_rows_travel`; `NOTICE.md` rows.
- `curvyo-embroidery-core`: `OpKind` Pattern stitch, Cross stitch, Tartan; ten fields
  (`operation_settings/pattern.rs`); `op_patterns` (motif, sett, fill pattern stored beside the
  numbers); `pattern_input`, `pattern_stitch`, `fill_pattern` (own code); per-run threads in
  `ItemStitches` and the one-pass-per-thread assembly in `plan.rs`; four DST goldens.
- `curvyo-render-core`: the three chip glyphs.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 96 (the number only; the values are opaque).
- `curvyo-editor-wasm`: `embroidery/patterns.rs` (the motif read in page mm, the motif look),
  the commands in `embroidery/operations.rs`, the row view, the Select bar kinds; tests
  `pattern_tests.rs`, `tests/embroidery_page_format_v96.rs`, budget `e157`.
- `frontend`: glyphs, kind words, row 2 in two lines, the three rows, the Fill pattern group,
  the sett list.

### Tasks

- [x] T1 Ports: cross stitch cells and cycles, half crosses, tartan, pattern crossings (150, 151, 149).
- [x] T2 Kinds, fields, stored motif, sett and fill pattern with damage as default (146, 152, 156).
- [x] T3 Pattern stitch bent repeat, fill pattern tiling, Add and Shift (147 to 149).
- [x] T4 Per-run threads, one colour block per sett colour across items (151).
- [x] T5 DST goldens `embroidery_pattern_stitch`, `_fill_pattern` (Add, Shift), `_cross_stitch`
  (Full X, Half), `_tartan` (three colours, Symmetric on); every earlier golden byte-identical
  (154, 155).
- [x] T6 Set motif, Clear motif, Edit sett, fill pattern values; the motif never sewn by its own
  operation; a stale id dropped at the next settings write (147, 149, 151, 156, EM52).
- [x] T7 Format 96 goldens `embroidery_page_v96.curvyo` and its damaged variant (156).
- [x] T8 Budgets (157), the motif look (153), the UI rows (146, 26.1 to 26.7).

### Mapping onto upstream (finding 4)

- **Cross stitch:** Full X is `simple_cross`, Upright `upright_cross`; Half sews the "/"
  diagonal (upstream's flipped half cross) so the strip's "Half (/)" holds. Repeats r is
  upstream's thread count 2r for full and upright crosses (each arm r times) and a bean stitch
  of r - 1 for half crosses. Coverage is `fill_coverage` with upstream's +0.0001. The grid is at
  the page's origin (upstream `canvas_grid_origin` on) and turns about it.
- **Tartan:** Curvyo's Angle is upstream's `rotate`; the rows stay at upstream's default
  `tartan_angle` of -45 degrees to the stripes. One row per thread: warp and weft rows alternate
  at half the Row spacing, so each set's rows lie Row spacing apart. Widths are mm. Herringbone,
  offsets, palette codes and narrow-stripe running stitches are left out.

### Deviations and findings (Proposal, for the architect and the product owner)

- **EM49 names the wrong function for Add.** `_apply_fill_patterns` removes fill points inside a
  closed pattern; criterion 149's Add (a needle point at every crossing, the count equal to the
  crossings) is the insertion loop of `_apply_stroke_patterns` with `_get_pattern_points` at
  interval 1, offset 0. That is what is ported; the SPDX header and `NOTICE.md` say so.
- **Storage key `fill_pattern`, not `pattern`.** Criterion 156 names a fill's group `pattern`,
  which Meander's tile pick already stores; the group is `fill_pattern` `{ motif, spacing_x_mm,
  spacing_y_mm, mode }`. A motif is the node id as `document.json` writes it.
- **Criterion 150 "every needle point on a grid corner".** Upstream's cycles pass through each
  cross's centre (travel under the arms, EM50), so the test reads "on a grid corner or a cell
  centre" (a 1.5 mm grid at Cell 3 mm) and counts the 200 arms as consecutive needle-point pairs.
- **Tartan routing.** Each stripe's part of the area is sewn on its own; a convex part (every
  stripe of a convex area) back and forth with straight joins inside it, any other through the
  port's travel fill along that part's outline. Upstream routes a colour's rows through one
  travel graph of the whole area: 59 ms for six stripes at 100 mm against the 50 ms budget, the
  back-and-forth 4 ms. Within each colour the warp stripes come before the weft stripes.
- **Travel is not offered** on Cross stitch and Tartan rows (UX 26.6, 26.7 show the Order block
  with Travel): both route themselves (cycles, travel inside each stripe), so the switch would
  change nothing; the Order block shows Order, Trim after and Ties.
- **Defaults while unset:** Repeat length reads the motif's length until set (Set motif writes
  it); Spacing X and Y read the motif's box plus 2 mm until typed, and the fields show empty
  until then (open: show the resolved default).
- **A deleted motif** shows the "Some stored values could not be read" notice while its stale id
  stays (criterion 156 asks the notice for the damaged file; the same read gives it after a
  delete). Undo of the delete brings the motif back without a notice.
- **UI simplified (open for the UX review):** the motif name is plain text, not the button that
  selects the motif; a stripe's trash removes at once (no armed second press) and stripes move
  by Alt+Up and Alt+Down only (no drag); the Tartan row's swatch shows the operation's thread,
  not up to four sett colours (the view sends `swatch` for it).

### Validation

- `cargo test -p curvyo-inkstitch-core -p curvyo-embroidery-core`; DST goldens
  `--test dst_goldens` (33 designs, the four new ones written with `CURVYO_UPDATE_GOLDEN=1`).
- Session: `cargo test -p curvyo-editor-wasm --lib pattern_tests`; format:
  `--test all embroidery_page_format_v96` (written with `CURVYO_WRITE_FIXTURES=1`).
- Budgets, thread CPU, release, quiet machine (`--test budget e157`), each the move's live frame
  and its release timed together:

  | Case | Budget | Measured |
  |---|---|---|
  | Pattern stitch on a 1 m line | 16 ms | 1.3 ms |
  | 100 x 100 mm Tatami with a fill pattern | 25 ms | 7.0 ms |
  | 100 x 100 mm Cross stitch at Cell 2 mm | 25 ms | 4.7 ms |
  | 100 x 100 mm Tartan of six stripes | 50 ms | 12.3 ms |
  | A frame without an edit (each) | 16 ms | 0.3 to 0.9 ms |

## Slice 14: lettering (criteria 158 to 169, Fragen 511 A, 512 A, 513 B while open)

Format 97 on the branch (criterion 168; fixed at the final PR). Built 2026-12-02 on
`story/machine-families-3`. Upstream read at `42e771e9` (`lib/lettering/`, `tests/lettering/
fonts/testfont`).

### Affected crates/modules

- `curvyo-embroidery-core`: `PlanItem::lettering` (the letters of a text item in reading
  order, its face kind); `lettering` (order and nearest joins, criteria 158, 160);
  `glyph_satin` (Satin column on outline text, criterion 159); `Field::MaxWidth`
  (`max_width_mm`); `ItemStitches::too_wide` and `StitchPlan::too_wide`; DST goldens.
- `curvyo-editor-wasm`: the text item's letters from `TextOutline::glyph_outlines` and its
  `FontKind` at both item builders (`job.rs`, `effect.rs`); the Max width row and its visibility
  (`holds_outline_text`); the warn check; format 97 goldens; budgets.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 97 (the number only).
- `frontend`: the Max width field, the warn check text.
- Ink/Stitch fonts (161 to 163, 165, the Ink/Stitch golden of 166 and 168, the font budgets of
  169): `curvyo-text-core/src/stitch_font/`, `curvyo-library-core/src/font_licence.rs`,
  `curvyo-embroidery-core/src/stitch_font_sew.rs`, the library kind `inkstitch`, the Fonts tab.

### Tasks

- [x] L1 Letters on the plan item; reading order and nearest joins for fills and line kinds;
  jump or trim by Trim over; the text's own Start and End seed the first and last letter
  (158, 160, 108).
- [x] L2 Satin column on outline text: centre lines per glyph (`0117`, Join tips), local width,
  Max width clamp and the warn check; single-line text in Satin column at its stroke width
  (159, 160).
- [x] L3 Max width stored (`max_width_mm`), format 97, the v97 goldens and the damaged variant
  (168).
- [x] L4 DST goldens `embroidery_lettering_tatami`, `_satin`, `_single_line`; every earlier
  golden byte-identical (166, 167).
- [x] L5 Budgets: one letter typed into 20 letters in Satin column and in Tatami (169).
- [x] L6 Ink/Stitch fonts (161 to 163, 165; the Ink/Stitch golden of 166, the Ink/Stitch text
  of 168, the add-font budget of 169), built 2026-12-02 in the order of EM61, see "Ink/Stitch
  fonts (L6)" below.

### Deviations and findings (Proposal, for the product owner and the architect)

- **Criterion 158, test size.** "minimum" at 20 mm in Source Sans 3 has letters 4.8 mm apart
  and the dot of the "i" ends 6.4 mm from the "n" (a fill ends inside its letter), so it has
  trims under Trim over 5 mm. The test runs at 15 mm (no trim). "AB CD" at 20 mm with a word
  gap above 5 mm has exactly one trim.
- **Criterion 158, right to left: left out of slice 14 (EM62, corrected 2026-12-02).**
  `curvyo-text-core/src/shape.rs` shapes every line left to right (bidi is out of scope of
  `0074`), so the layout has no right-to-left runs (EM54 corrected). Reading order is the
  layout's cluster order. Frage 423 A is a stitch direction (slice 9), not right-to-left
  lettering; the Hebrew and Arabic test goes with the later story that brings bidi into the text
  engine (PO finding of EM62, default while unanswered).
- **How a fill letter is sewn (own code):** area by area (an "i": stem, then dot), each area
  entered nearest the last end and aiming its end at the nearest anchor of the next area or
  letter; a line letter's strokes nearest-next, each entered at its nearer end (closed: its
  nearest point). Manual and Ripple sew a text as built (no letter routing). A text's per-outline
  start points (106, 107) do not apply to its letters; its fill Start and End markers and the
  operation's side do (first and last letter).
- **Criterion 159.** A part no centre line describes (a round dot) is filled with the default
  Tatami. EM55's centre-line cache is not built: the budget holds without it (13.5 ms of 50).
  "TrueType" reads as "outline font": the goldens use Source Sans 3 (CFF in OTF).
- **Clones** of a text get no letters (the clone draws its picture's leaves).
- **Criterion 167.** No earlier golden holds text: the re-cut set is empty and every earlier DST
  golden passes byte-identical.
- **v97 goldens** are about 353 KB each: ADR 0047 embeds the text's face (Source Sans 3) as it
  embeds any used face.

### Ink/Stitch fonts (L6)

Built 2026-12-02 to the defaults of Fragen 511 A, 512 A and 513 B, in the order of EM61.

- **Licences (EM61 step 1):** `curvyo-library-core/src/font_licence.rs`, ADR 0099's list with
  `credit`, `share_alike` and `template` and the alias table; `catalogue::font_licence_is_known`
  is its `template` entries; `included_fonts.rs` checks every record against it.
- **Document (EM59, EM60):** `FontKind::Stitch` stored as `kind = "stitch"`, **format 99** (the
  next free number after 98; goldens `embroidery_page_v99.curvyo` and its damaged variant);
  `used_fonts` leaves stitch texts out; the library entry's `kind` register and
  `FontEntryKind { File, InkStitch, Unknown }` (in `FontDetails`, written by
  `font_set_of_kind`; `font_set` keeps its signature).
- **FontKind audit (EM60):** `FontKind::is_single_line` is the one exhaustive check of the
  drawing sites (`texts.rs`, `text_paths.rs`, `text_convert`, `svg_export_parts`); every other
  `== SingleLine` comparison treats a stitch text as an outline text, which its shapes are
  (criterion 162); the fallbacks (`text_fonts`, `text_bar`) give the included sans; matching
  is kind-aware already (`font_match`, test added); the cuttable check and `FaceKind` matches
  are exhaustive; the extension interface is unchanged.
- **Reader:** `curvyo-text-core/src/stitch_font/` (archive, `font.json`, byte-range glyph index,
  glyph parse on first use, transforms, shapes). `FaceKind::Stitch`, `Source::Stitch`;
  `Face::stitch_glyph`, `Face::stitch_scale`, `TextLayout::glyph_frames`, `stitch_font_info`,
  `stitch_folder_zip`.
- **Port (165):** `curvyo-inkstitch-core/src/lettering/` (`commands.rs` from `lib/commands.py`,
  `params.rs` from `lib/elements/element.py` and the `@param` defaults); `NOTICE.md` rows.
- **Sewing (163):** `curvyo-embroidery-core/src/stitch_font_sew.rs` through
  `Lettering::stitch`; the editor hands the placed elements (`session/embroidery/stitch_text.rs`)
  when the resolved face is an Ink/Stitch font; a missing font sews its substitute by the
  operation's kind (EM60 (c)).
- **Add font (161) and UX 27.3:** `stitch_font_check` (licence through `from_upstream`, the
  licence file required, the two refusal notices), the browser's own database
  `curvyo-stitch-fonts`, a zip through the picker or a dropped folder (zipped by
  `stitch_folder_zip`, sorted names, fixed timestamp), the automatic built-in tag **Embroidery**
  (never overridden, never written), "Font's own stitches" on line 3 (E61), the size warn check.
- **Sync (EM59):** `entry_kind: "inkstitch"` from the page to `library_font_set`, arrivals carry
  `entry_kind`, the browser keeps arrived zips in its stitch store.

Deviations and findings (Proposal):

- **Glyph file name:** upstream reads `ltr.svg`, else the legacy `→.svg` (`font_variant.py`
  at `42e771e9`); both are read. `.svg.xz` files and variant folders are not read.
- **Units:** glyph geometry and `font.json` lengths are in the SVG's user units; one em is the
  font's `leading`; mm per unit from `width` over the `viewBox` width (else CSS pixels); the
  baseline from the `baseline` guide (Inkscape states it from the page bottom). Upstream places
  a word's first glyph by its left edge; here every glyph keeps its drawn offset.
- **Not ported (finding 9, Curvyo's defaults):** auto-satin, back-and-forth lines, trim options,
  colour sort, cross-stitch pattern scaling, the right-to-left variant, ligature and Arabic
  glyph selection (`a.init`), the `trim` and `stop` commands, `ignore_layer`. Of the element
  parameters only those of Curvyo's satin column (zigzag spacing, pull compensation, short
  stitches, the three underlays), tatami (angle, row spacing, max stitch length, staggers, fill
  underlay) and running stitch (length, repeats, bean repeats) are read; a fill is always
  tatami with travel, a stroke always a running stitch. Glyph names are not NFC-normalised.
- **Shapes (162):** a run is drawn as a 0.4 mm stroke at the font's own size; overlapping
  elements are wound alike so they fill as one under nonzero.
- **Text on a path** in an Ink/Stitch font sews its shapes by the operation's kind.
- **Desktop (finished 2026-12-02):** the desktop keeps Ink/Stitch zips in `stitch-fonts/` beside
  the Curvyo font folder (`curvyo-storage-io/src/stitch_font_files.rs`: `list_stitch_fonts`,
  `add_stitch_font`, `remove_stitch_fonts`). `font_folder_list` lists each zip as one face of
  kind `stitch` in the Curvyo block, so `font_bytes` hands the zip, the page hashes it for
  `font_host_hashes` and supplies it again after a restart; `add_font_files` and
  `add_dropped_fonts` take a zip holding an Ink/Stitch font through the browser's check, now
  `curvyo-ui-core::check_stitch_font` (the wasm `stitch_font_check` is its JSON), and report it
  in `stitch` (the page words the notices as the browser's); a dropped folder goes as the zip the
  engine makes of it; `remove_font_files` and `trash_font_files` take kept zips away;
  `add_synced_stitch_fonts` refuses a zip the check refuses, as the browser does. The page sends
  `entry_kind: "inkstitch"` by the listed face's kind on both hosts (it read the browser's id
  prefix). Host-seam tests: `curvyo-app` `fonts::stitch_tests`, `synced_fonts` `em59_*`,
  `curvyo-storage-io` `stitch_font_files`. Criterion 161 holds in both builds.
- **Browser:** the Fonts tab row and preview of an Ink/Stitch font are drawn by the engine (as a
  single-line face's); Remove deletes its zip; the info panel's licence is `font.json`'s
  `font_license`.
- **Tester test touched:** `curvyo-ui-core/tests/acceptance_0075_tester.rs` lists the built-in
  tags; Embroidery is appended (UX 27.3), as `0076` appended Single line.

Validation (L6): `cargo test -p curvyo-library-core font_licence`, `-p curvyo-text-core --lib
stitch_font`, `-p curvyo-inkstitch-core lettering`, `-p curvyo-embroidery-core --test all c163`,
`--test dst_goldens` (`embroidery_lettering_inkstitch.dst`), `-p curvyo-editor-wasm --test all
embroidery_page_format_v99`, `--lib stitch_font_glue em59`; budgets `--release --test budget
e169`: Ink/Stitch font letter typed 7.3 ms of 25 ms; Add font of a generated 300-glyph font
(about 21 MB of SVG) 30 ms of 200 ms.

### Validation

- `cargo test -p curvyo-embroidery-core` (`--test dst_goldens`, `CURVYO_UPDATE_GOLDEN=1` for new
  files); `cargo test -p curvyo-editor-wasm --test all embroidery_page_format_v97`
  (`CURVYO_WRITE_FIXTURES=1`); budgets `--release --test budget e169`.
- Budgets, thread CPU, release (`--test budget e169`), one letter typed into "Embroideredlettering"
  at 10 mm, the input and its frame timed together:

  | Case | Budget | Measured |
  |---|---|---|
  | Satin column | 50 ms | 13.5 ms |
  | Tatami | 25 ms | 15.0 ms |

### UX polish (machine families row 33, lead decisions 2026-12-02, Proposal)

- **Frage MF-STITCH-NOTICE A:** adding an Ink/Stitch font shows no "1 font added." notice (no
  success notices); refusals and "already there" stay (UX 27.3 reworded by the product owner).
- **Frage MF-STITCH-TAG A:** an Ink/Stitch font carries only Embroidery, never Cuttable by itself.
- **Frage MF-MOTIF-GREY A:** "Set motif" is hidden while it cannot act (UX 26.3 chose greyed).
- **E11 arrows:** an arrow steps one needle point of the readout (jumps, trims and the End record
  are passed), Shift+arrow ten; Page Up and Page Down keep 10 %.

### Frage 512 B: no licence refusals at Add (criterion 161, ADR 0099 decision 4 amended)

- [x] `curvyo-text-core` `stitch_font`: `font.json`'s `font_license` is optional (no OFL default
  any more) and the folder's licence file is kept as text (the first by name, at most 256 KiB);
  `font_info` of an Ink/Stitch face states the licence file's text, else `font_license`, else
  none. Test `c161_the_info_states_the_raw_licence_and_glyph_count`.
- [x] `curvyo-ui-core::check_stitch_font` only reads (family, size range, the licence as stated,
  "Licence unknown" without one); its two refusals are gone, only "not an Ink/Stitch font"
  stays. Tests `c161_a_non_commercial_font_and_one_without_licence_are_accepted` (was the
  refusal test) and `c161_the_test_font_is_read_with_its_licence_text`.
- [x] Both hosts: the wasm `stitch_font_check(bytes)` JSON loses `refused`, `credit` and
  `share_alike`; the browser store, the desktop's `add_stitch_zip` (outcome `refused` and its
  `notice` gone) and `add_synced_stitch_fonts` keep any Ink/Stitch zip. The info panel shows
  "Licence unknown" for an Ink/Stitch face that states none (`font_preview_glue.rs`, the
  constant of `library_online_text`). Host test `c161_a_picked_inkstitch_zip_is_kept_listed_and_removed`
  now adds a non-commercial folder without a licence file.
- ADR 0099's list stays for what Curvyo offers: `included_fonts.rs`, the converter's gate
  (slice 15) and the template subset.

## Slice 15: stitch font catalogue, the converter (criteria 170 to 182; ADR 0100, EM63 to EM71)

Built 2026-12-02 on `story/machine-families-3`: the core (the converter crate and the
catalogue's font entry). The app side (ready entry, Font tiles, Install/Update, the `stitch` and
`origin` registers, sewing from the stitch zip) and the fork parts (170, 175 live, 179, the
workflow, README sizes, `pr-body.md`) follow.

### Affected crates/modules

- **New crate `curvyo-stitchfonts-ctl`** (ADR 0100 decision 1, ADR 0011 note; `deny.toml` row):
  `review` (the reviewed table), `gate` (ADR 0099 rule 2 on both layers, licence names),
  `mapping` (glyphs, `cmap`, ligatures, metrics as a font spec), `outline` (shapes to integer
  contours), `ttf`, `ttf_tables`, `ttf_layout` (the TrueType file), `specimen`, `stitch_preview`,
  `raster`, `entry` (index entry, `font.toml`), `table` (`licences.md`), `convert` (one run),
  `check`; binary `curvyo-stitchfonts` (`convert`, `check`).
- `curvyo-text-core`: `stitch_font_tables` (names, advances, kerning, keywords, leading of an
  Ink/Stitch font), `font_info`'s `curvyo_stitch_outline` with `STITCH_OUTLINE_MARKER`; the
  stitch face is boxed in `Source` (enum size).
- `curvyo-library-core`: `FontCatalogueEntry` (`catalogue_font.rs`), `Catalogue::fonts`,
  `MAX_FONTS`, `MAX_CATALOGUE_FONT_BYTES`, `is_catalogue_path`.
- `curvyo-embroidery-core`: `stitch_paths` moved here from `curvyo-editor-wasm`'s
  `stitch_text.rs` (behaviour kept), so the converter and the app place glyph elements alike.
- Dependencies: `write-fonts =0.54.0` (MIT OR Apache-2.0, `tables` feature; locks no other new
  crate), `png 0.18` (already locked). `renovate.json` groups `write-fonts` with `skrifa`.
  `cargo deny check`: advisories, bans, licenses, sources ok.

### Tasks

- [x] Spike: a two-glyph font written with `write-fonts` reads back through `FaceStore` and
  `font_info` (licence, credit, `fsType` 0, marker, cap height) (`ttf::tests`).
- [x] 173: `gate` with every exclusion and both layers (`c173_both_layers_and_every_exclusion`);
  `licences.md` rows for in and out folders; `check` passes the output and fails on an id off
  the list (`c173_the_check_fails_on_an_id_off_the_list`).
- [x] 174: `FontCatalogueEntry` round-trips through `Catalogue::parse`; a templates-only index
  parses as before; bad hash, over-limit size and CC BY without credit are skipped
  (`curvyo-library-core` `catalogue_font::tests`).
- [x] 172: outline contours merged, wound clockwise (holes counter-clockwise), `i16` and point
  limits with simplification within 0.5 unit (`outline::tests`); "HOLI" set in the `.ttf` and
  drawn by 162 within 0.1 mm per glyph at 20 mm cap height, licence, credit and marker in the
  info (`c172_the_outline_font_draws_as_the_stitch_font_within_a_tenth`).
- [x] 171, 180: the fixture catalogue converted byte for byte as `tests/fixtures/catalogue/expected/`
  and twice identical (`c171_c180_...`); the stitch zip is `stitch_folder_zip`'s
  (`c171_the_stitch_zip_is_the_dropped_folders_zip`); the off-list fixtures `nc_font`
  (CC-BY-NC-SA 4.0) and `no_licence` have only their rows (`c173_off_list_folders_have_only_their_rows`).
- [x] 177: specimen SVG in whole font units and a 1200 x 300 grey stitch preview
  (`c177_the_previews_are_a_grey_png_and_an_svg`); looked at once, upright.
- [x] The binary run on a copy of the fixture gives `expected/` exactly and its `check` passes.
- [x] App side, host and library (175, 176, 179 Update/gone, 181; built 2026-12-03):
  - `READY_STITCH_FONTS_ADDRESS` with the same host pin, the second ready row (`c175_...`),
    font rows with Install, Installed, Update and "No longer in the catalogue"
    (`c176_a_font_row_...`, `c179_a_font_missing_...`), `fetch_font_file` and the host's
    `fetch_font` with hash mismatch, Update and Offline against the converter's `expected/`
    served by a fake (`online_fonts_tests`), commands `online_add_ready_stitch_fonts`,
    `online_font_install`, `online_installed_set`.
  - Library list: the `stitch` and `origin` registers (`em66_...` tests), the zip's blob in the
    snapshot and the budget, `font_set_catalogue`.
  - Sewing from the zip (178; EM67 steps 1 and 2): `set_catalogue_stitch`,
    `catalogue_stitch_face`, test `embroidery_catalogue_font` (job file equal to the folder-added
    font's, none for a same-named own font, the zip asked for only when an embroidery operation
    sews).
  - Page: ready row, font row with Install/Update/Installed, `FontSync::installCatalogue`, the
    arrival writes the zip, the pairs reach the session.
- [x] App side, built 2026-12-04 (Frage 514 A: the host record):
  - The installed record is the host's `catalogue-fonts.json` beside `font-library.toml`
    (`online_fonts.rs`, `online_installed_get`); the library list's registers mirror it when a
    group exists (`useFontSync`), Installed, Update, Gone and the sewing pairing read it. Test
    `c176_the_installed_record_is_host_side_and_needs_no_group`. ADR note under EM66.
  - Browser: `ItemKind::Font` tiles (`library_browser_fonts.rs`, tests `c175_...`,
    `c176_c179_...`), Category from the tags, the Sets card ("84 fonts", the ready card "Not
    added"), detail bar Install, Update, Show stitches, the font's place (`FontPlace.tsx`),
    the specimen drawn from the checked SVG's path data (`fontSpecimen.ts`), state chip,
    `online_font_picture` (specimen and stitch preview, hash-checked, once per session; test
    `c177_the_pictures_are_checked_and_fetched_once`).
  - Font lists: a catalogue zip is not listed as a family (`fonts_tab_json`), the `.ttf` family
    carries Embroidery (test `c176_the_catalogue_zip_is_not_a_family_of_its_own`); Info's
    Source row from the host record.
  - EM67 step (2) test `em67_step_two_an_embedded_older_ttf_sews_with_the_installed_zip`.
  - 182 budgets in thread CPU time: Install (two 8 MiB files) under 300 ms, host part of 40 `.ttf`
    under 100 ms (`c182_...`).
- [ ] App side, still open (defaults below): the `.ttf` sample in the browser tile (the Font
  preview's sample lives in that pane's state; default: the specimen always), source words
  "catalogue"/"added" (28.6), the place's Font licence, Credit, Sizes and Files rows and
  "licence was ..." on Update (the place shows Licence, Author, size and glyphs), a gone font's
  tile in its own face, the Online section is desktop-only so the browser could not drive it.
- [x] Fork side (170, 179 workflow, `pr-body.md`, README sizes): `catalogue` pushed to `curvyo/embroidery-fonts`
  at `7b153e5e` (2026-12-04), then `1748c02` the same day: `review/underlying.toml` filled for the 101
  "not reviewed yet" folders by the lead's agent after reading each `LICENSE` (Frage 516 A, Proposal,
  the customer reviews later; every row has a `note`). `convert` and `check` (also `--upstream`) pass:
  **88 of 142 folders in the catalogue**, 39 MB of `fonts/`, 33.06 MB of `.ttf` plus stitch zip, largest
  file 1.71 MB (limit 16 MiB; `MAX_FONTS` 10 000). Of the 101: 88 in; out 13: freeware underlying
  or a permission for Ink/Stitch alone (8: aventurina, bluenesia_satin, cherryforinkstitch,
  cherryforkaalleen, dinomouse72, learning_curve, monicha, nick_ainley), `precious` (GPL-3 text
  against an OFL label, permission for the Ink/Stitch project, no-resale clause), `roman_ags`
  (underlying LPPL-1.3c, not on the list), `fold_inkstitch` (Reserved Font Name "Fold"),
  `califragilistic` ("glyph too complex"), `barstitch_mandala` (specimen 1.4 MiB over the 1 MiB
  picture limit; its row is left out with a comment because the converter does not turn an
  over-limit picture into a reason). Judgement calls to look at: no Reserved Font Name recorded
  where the catalogue name differs from it (ADR 0099: "upstream name uses one"); `animals`, `animaux`,
  `tieralphabet` in (the emoji author allows use "for Ink/Stitch fonts under OFL"); `ellenika` as
  OFL (Clara is OFL or GPL); `emilio_20*` (7) as underlying CC-BY-SA-4.0 (LICENSE states CC BY-SA
  without a version); `tt_directors`, `tt_masters` (demo fonts, OFL stated in the text);
  `circular_3letters_monogram` credit names no author. Also out for another reason, not mine: 8 NC, 1
  ND, 2 `SCC-BY-SA 2.5` (`geneva_*`: "SCC-BY-SA 2.5" is not an alias of CC-BY-SA-2.5 in
  `font_licence.rs`, a one-line alias if the customer wants them), 19 path rule, 11 not Ink/Stitch.
  Added `.github/workflows/verify.yml` (`on: pull_request`, EM68). **Open:** `convert` does not yet write
  `pr-body.md` or `tool.toml` itself (EM63; `scripts/report.sh` writes the body); `tool.toml` pins
  `38d80a51`, which is not on `curvyo/curvyo` until this branch is pushed (the crate is unchanged
  since); the customer sets Actions, default branch and the `licence-change` label.

### Deviations and findings (Proposal)

- **Review row fields:** `font.json` states no author and no credit, so `review/underlying.toml`
  rows carry optional `author` and `credit` beside EM63's fields; a CC BY font (own or
  underlying) without a reviewed credit is out ("credit missing in the review table").
- **Gate order and reasons:** path rule, readable font, licence file, stated licence, own licence
  on the list, review row, underlying licence (`none`, an SPDX id; `freeware` is off the list),
  Ink/Stitch-only, relabelled, Reserved Font Name, credit, then the conversion's "over 16 MiB" and
  "glyph too complex". A missing `font_license` is "no licence stated" (no OFL default since
  512 B).
- **Line metrics** are the stitch face's (ascender 0.8, descender -0.2, gap 0 em), EM64's
  "Baseline" bullet, so both faces put baselines alike; `sCapHeight` is the face's H-measured cap
  height.
- **Forced letter case:** the `cmap` maps the other case to the same glyph (`letter_case`
  upper or lower), so "holi" draws as "HOLI" in both.
- **Glyph ids:** `.notdef` 0, the stitch font's glyphs 1..n in layer order, the space n+1; a
  missing character advances by the space as the stitch face does.
- **Pictures' text:** the name and "AaBbCc 0123" each cut to the characters the font has; a
  sample left empty becomes the font's own glyph characters (the fixture: "HILO"). The stitch
  preview sews the sample line with the default Running operation, ties on.
- **`LICENSE`** is the folder's first licence file by name, written as `LICENSE`.
- **Fixture zip bytes:** `curvyo-text-core`'s `curvyo_stitch_test.zip` was deflated by a build
  with only `flate2`'s zlib-rs back end; the app and the converter link `flate2`'s default back
  end too and deflate differently. The files inside are equal; the converter's zip equals what
  `stitch_folder_zip` gives in the app's build.
- **`check`** also takes `--upstream` to check that `licences.md` lists every folder once, and
  checks that each entry's underlying licence matches its review row.
- **Installed record needs a group (finding, 2026-12-03):** EM66 stores `stitch` and `origin` in the
  library list's `fonts` map, but the page holds that list only through a device group
  (`WasmDeviceGroup`, paired devices). Without a paired device nothing records an installed
  catalogue font, so the row cannot read Installed and the sewing cannot pair the zip. Safe
  default until the architect answers: a host-side record (`catalogue-fonts.json` beside
  `font-library.toml`) that the list mirrors when a group exists.
- **Stitch text placement (fix):** `stitch_text` placed glyph elements in document millimetres,
  while every other item is in page millimetres; on any embroidery page not at the document origin
  the text lay outside the work area. It now maps through the active page's origin (found by the
  `embroidery_catalogue_font` test).
- **Zip in the font lists:** the installed zip is a listed Ink/Stitch file, so until the font
  lists hide catalogue zips (28.5, 28.6) it also shows as an added stitch family.
- **Converter ref:** `--converter`, else `tool.toml`'s `commit` in the output folder.

### Validation

`cargo nextest run -p curvyo-stitchfonts-ctl` (`CURVYO_UPDATE_GOLDEN=1` rewrites `expected/`),
`-p curvyo-library-core catalogue_font`, `-p curvyo-text-core tables`; `cargo deny check`;
`cargo run -p curvyo-stitchfonts-ctl -- convert ...` on a copy of the fixture, then `check`.

## Slice 16: stitch fonts in the library, tidied (criteria 183 to 186; UX notes 29; the Frage 515 default A items)

### Affected crates/modules

- `curvyo-ui-core`: `library_online*` (the source row's Install all), `library_browser*` (the font
  place's rows). `curvyo-app`: `online_fonts.rs` (a failed picture is not kept).
- `frontend`: `FontSpecimen`, `lib/specimenLoader.ts`, `lib/installAll.ts`, `OnlineRows`, `LibraryTab`,
  `FontPlace`.

### Tasks

- [x] **Verify the specimen bug first (183).** The live fork `curvyo/embroidery-fonts`, branch
  `catalogue`, is up: 88 fonts, and every `specimen.svg` and `stitches.png` I fetched matches its
  hash and the 1 MiB picture limit. So (a) and (b) are not the cause on the server's side. Found in
  our code: `font_picture` kept a failed fetch for the whole session (`None` in `font_pictures`),
  the frontend kept `null` the same way, every tile of a 88-font page asked at once after 100 ms (a
  burst the host can refuse), and `FontSpecimen` drew the skeleton for good on a failure. One of
  those turns a single refused request into an empty tile until restart. Not reproduced in the
  customer's build (no access). Test `c183_a_failed_picture_is_asked_again`, loader tests in
  `acceptance_0160_slice16.test.ts`.
- [x] Failures are not kept (host and loader), six requests at most at once, "No preview" with the name
  when a specimen cannot be had (183, UX 29.1).
- [x] **Install all (185, 186):** `OnlineExtra.install_all` (count, size, items; at least two fonts the
  search shows and not installed), the source row's Download and Cancel actions, "Installing n of m"
  in the count cell, one failure line with Retry; `runInstallAll` is a pure sequence (tests: a wrong
  hash is listed, Cancel stops after the first).
- [x] **Frage 515 default A items:** the font place rows Font licence, Credit, Glyphs, Sizes, Files
  (`FontFacts`); the "Font" row goes.
- [ ] Still not built after the bn46 follow-ups (2026-12-12, Frage s40h A): source words "catalogue" / "added" (28.6 reaches the Fonts
  tab, tiles, Info and the Font button's name over the whole library, a slice of its own) and
  "Licence was X" on Update (the installed record keeps no licence to compare, so it needs a record
  change, architect first).
- [ ] 184: the detail box already shows the specimen and the place the stitch preview (built in
  slice 15); no change.

### Validation

`cargo nextest run --workspace -E 'package(curvyo-ui-core)'`, `-E 'package(curvyo-app) and test(/c177|c183/)'`,
`npm test`, `tsc -b --noEmit`, `oxlint`. Not run: a browser or Tauri session against the live
catalogue, `build:wasm` (no wasm export changed).

## Slice 17: the Lettering operation (criteria 187 to 194; EM73 to EM75; built 2026-12-12 on `story/machine-followups-hooks`, Frage s40h default A)

### Affected crates/modules

- `curvyo-embroidery-core`:
  - `OpKind::Lettering` (`lettering`, after Tartan, a rarer kind) and `Field::LetteringTrim` (`trim`: `between_words`, `between_letters`, `never`) in `operation.rs` and `operation_settings`;
  - new `lettering_outline.rs` (EM74's split and the per-letter runs);
  - per-run `joins` in `KindRuns` and `ItemStitches`, `Emitter::enter_joined`, and `StitchPlan::not_text`.
- `curvyo-editor-wasm`:
  - new `session/embroidery/lettering_job.rs` (unsewn stitch texts, missing letters, the check lines, `add_lettering`);
  - `with_word_gaps` in `job.rs`, and a space as an empty stitch letter in `stitch_text.rs`;
  - `KindView::Lettering`, line 3 "Between words", the wasm `add_lettering`.
- `curvyo-render-core`: `Glyph::Lettering` (`stitch_symbol.rs`).
- `frontend`:
  - the kind, label and glyph;
  - the Trim strip on the row (`FamilyBody.tsx`);
  - "Add Lettering" as the check line's acting button (`OutputGroup.tsx`, `outputView.ts`, `useOutput.ts`).
- Format: the project feature `embroidery.lettering` v1, readonly (ADR dqvc; `format_version` stays 110, `adrs.md` EM75). Goldens `embroidery_lettering_v1.curvyo` and `embroidery_lettering_damaged_v1.curvyo`.

### Tasks

- [x] **Verify first (190):** the fixture's stitch text sews and draws once a Lettering holds it. The thread-coloured triangles are inside the letters' box (`c189_c190_...`). The customer's build was not reproduced; the slice 15 placement fix (page mm) is the likely cause.
- [x] 187: the kind, after Tartan in the rarer kinds; a non-text item is left out with "Lettering 1: 1 item is not a text; not sewn." (`c187_...` core tests, `lettering_job.rs`).
- [x] 188: the text sews by its font. A stitch font sews as digitised (equal needle points to Tatami's). A single-line font sews as Running. An outline font is filled on its wide part (a disc of 8 mm fits) and sewn as satin columns on its narrow part. Trim covers words, letters or never; inside a letter it always jumps (`c188_...` in `tests/lettering_operation.rs`).
- [x] 189: "1 text is not sewn yet." with the action "Add Lettering". The press puts the unsewn stitch-font texts into a Lettering in one step.
- [x] 191: each character the font lacks is named once (`Face::missing_chars`), in UX 30.3's words.
- [x] 192: `lettering` and `trim` are always written. An unknown trim reads as Between words with the notice. Goldens `embroidery_lettering_v1` and its damaged variant, feature `embroidery.lettering`.
- [x] 193: every earlier golden passes unchanged (full `curvyo-embroidery-core` and `curvyo-editor-wasm` runs).
- [x] 194: `e194_a_forty_letter_text_in_a_lettering` (`embroidery_lettering_budget.rs`). In debug, 45 ms for the stitch font and 86 ms for Source Sans 3 (the EM75 probe).
- [ ] Later (Proposal, spec line after criterion 194): 188 **Size** field (the text's size in percent of the font's design size on the row, a text edit): not built. A Lettering of several texts at different sizes needs a rule first (Proposal for the PO: shown only while all its stitch-font texts share one size).
- [x] Frage 515 "Licence was X" on Update (slice 16's open item, built with slice 17): no record change. The host reads the installed `.ttf`'s licence (name ID 13, which the converter writes from the same SPDX id as the index's `licence.name`, criterion 172). `FontInstall::Update { licence_was }` carries it when the index names another, and the row's second line ends "· Licence was X". Tests: `f515_an_update_that_changes_the_licence_names_the_old_one` (`curvyo-app`, the fixture catalogue with its index licence changed) and the row line in `c176_a_font_row_has_install_installed_or_update`.
- [ ] Frage 515 source words "catalogue" / "added" (28.6): still not built. UX 28.6 sets the word by a name shared across the whole library: all font blocks and Document Fonts. It is then shown in the Fonts tab row, the tile footer, Info's subline, the Font button's name and the Missing row. That needs a shared-name pass over every block's family list, which no row builder has today. That pass is the blocker, so the narrow version was not built.
- [ ] Later (Proposal, spec line after criterion 194): 189 a Lettering **created on Sew**: not built. The state line and Add Lettering are the only ways in (Proposal: nothing is created behind the maker's back).
- [x] UX 30 aligned: the glyph of 30.1, line 3 "Mixed · trim between words" and its siblings (30.2), and Trim after hidden on a Lettering row (E78). The missing-character line reads "Lettering 1: 'A' is not in Curvyo Stitch Test.", or "6 characters ..." past 70 characters (30.3). Add Lettering's history step is the kind press's own label, not "Add Lettering" (Proposal).

### Deviations (Proposal)

- **Word gaps.** The text engine gives a space no outline entry. The editor inserts a 0 at each run of white space when the drawn glyphs are one per other character (`with_word_gaps`). With a ligature there are no word gaps, and Between words then behaves as Never. A stitch font's space is an empty letter.
- **The narrow part's satin** uses the Satin column defaults, whose Max width is 8 mm. The wide part uses the Tatami defaults.
- **The check action** is `"action": "add_lettering"` on the family check. The output group shows it as the acting button "Add Lettering", like Scale power.

## Slice 18: the ">>" / "<<" expander (criteria 195 to 197; UX notes 31)

### Affected crates/modules

- `frontend` only: `OperationKindGroup.tsx` (the expander and the inline extra kinds),
  `SelectToolbar.tsx` (row 2 of the Operation group goes), `tests`.

### Tasks

- [x] **195:** `>>` (`ChevronsRight`) as the last control; open, the extra kinds then `<<`
  (`ChevronsLeft`) in the same line; the group wraps inside itself in lines of 9 cells.
- [x] **196:** the stored preference and its keys stay; `aria-expanded`, `aria-controls`; the button is
  one DOM node moved by React (keeps keyboard focus); closed, the extras are not in the DOM.
- [x] **197:** the same component on every machine page's Operation group (it is one component, the
  plotter uses it too); `OperationKindRow2` and its renders in `SelectToolbar` are deleted; the Text
  row and the Text, Pencil, Pen and Trace bars keep `ChevronsDown`.

Deviations (Proposal): the 9-cells-per-line wrap is the group's natural flex wrap at the bar's
width, not a fixed limit; "<<" is kept with the last extra kind by a no-wrap pair. Lettering joined
the extras with slice 17 (2026-12-12). The old test titles "second row" in
`machine_families_polish.test.ts` stay (the tester's); a new test covers the expander.

### Validation

`npm test`, `tsc -b --noEmit`, `oxlint`; a render test closed and open for embroidery and plotter.
Not run: the 324 px and 800 px frames in a browser.
