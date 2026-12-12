# Feature specs

The convention for writing specs: status values, the MVP sequence, the `format_version` plan,
numbering and the layout of a feature folder. A feature's status is only the `Status:` line of its
own `specification.md`; there is no feature list.

Spec-driven development, adapted from
[spec-driven-dev-kit](https://github.com/trojava/spec-driven-dev-kit) for
this project's roles and file layout (see `CLAUDE.md` §2, §4).

## Status values

The `Status:` line in a feature's own `specification.md` is the only place where its status is
recorded. There is no list of features, no table of states and no "next free number" anywhere
else (the website generates its overview from these lines). The first words of the line are one of:

- `Draft`: written, waiting for the customer to schedule it.
- `Ready`: specification, ADRs and UX notes exist, open questions have defaults.
- `In progress`: a branch exists.
- `Done (PR #n)`: merged and accepted.
- `Slice n Done`, `Slices n to m Done`, `Part A Done`, `Stage 1 Done`: a partial form for a
  feature built in several steps; the rest of the line says what is still open. The website shows
  these as "Partly done".

Anything after the allowed first words is free text (dates, PR numbers, open Fragen).
`scripts/check_docs.py` checks the first words. The old feature list, its state history and the
build-order proposal are in git history before the commit "docs(specs): drop the feature list
from the README".

## The MVP and its sequence

The laser MVP (`docs/requirements.md`, "MVP (confirmed)") is the 16 slices below. Scope: **laser-only,
local-only, single-user, one controller dialect** (GRBL-family G-code),
confirmed by the customer on 2026-10-02. Cutting plotter, embroidery, CNC,
real-time collaboration, the asset connector and the plugin interface are each
later slices once the MVP ships.

Every MVP slice is **Must** priority; the MVP has no Should or Could. A slice
may fold in a `Proposal` requirement that only makes sense next to the
Customer one beside it.

Two requirements are not their own slice because every slice must already
satisfy them: **R-SYS-002** (offline-capable) and **R-SYS-007** (no
telemetry). A slice that needs the network, or phones home for anything the
maker did not trigger, has a bug, not a variant.

### Spec number versus slice label

The old MVP list numbered the slices 1 to 16 and gave folders the same
number. Since the customer asked for one consecutive numbering of all specs,
the folder number is the position of the spec, and the slice label is only used in this
section and in old specs. The two agree for 0001 to 0007. After that they differ:
slice 8 `undo-redo` is 0020, slice 9 `boolean-operations` is 0016, slice 10
`layers-and-grouping` is split into 0023 `groups` and 0039 `layers` (the layers
half is delivered by 0050 `layers-and-objects-panel`, which replaced the
placeholder 0039), and slices 11 to 16 are 0024 to 0029. Existing text that says "slice 5" or "slice 8"
means the old label. Text that says `0005` or `specs/0005-object-transform/`
means the folder.

### Order and dependencies between MVP slices

Slice labels, as in "Spec number versus slice label" above.

- **1 before everything**: nothing to draw on or persist without a project
  file and a canvas. It uses the `.curvyo` container and `document.loro`
  backing decided in ADR 0004 §1.
- **2 before 3**: primitives are "editable as paths after creation"
  (R-EDIT-002) and "object to path" (R-EDIT-004) needs a path-editing surface
  to convert into. The shape tools are a thin layer over it.
- **4 to 6 were inserted after the customer tried slices 1 to 3 by hand**
  (2026-10-05): pan/zoom and a general Select tool (4), scale and rotate by
  handles (5), join, split and a third node type (6). They run before styling
  at the customer's request, because styling is hard to judge on objects you
  cannot select, transform or view at a useful zoom.
- **8 (`undo-redo`) after 2 to 3 and 5 to 7, before 9 and 10**: undo is
  cross-cutting (ADR 0002 §9, ADR 0004 §2, peer-scoped and CRDT-backed), but
  "covers every editing operation" (R-EDIT-008) can only be checked once
  several operations exist. Pan, zoom and selection are view state and have no
  undo surface. Slices 9 and 10 each add a criterion that their new operation
  is undoable through the mechanism slice 8 sets up, rather than repeating its
  work. 0016 (slice 9) was specified ahead of it. The customer's undo text arrived on 2026-10-10 and is specified in
  0020 (slice 8), with the object history and branches in 0041 and 0042. How
  0016 handled its undo criterion until 0020 exists was 0016's own decision.
- **11 (SVG round trip) after 7 and 10**: round-tripping a real Inkscape file
  is only a meaningful test once paths, primitives, styling, groups and
  layers exist.
- **12 (`raster-trace`, 0025) after 0058 `bitmap-import`**: tracing needs an
  image object to trace; the customer asked for the import first (2026-10-14).
  0058 has no slice label because it came from customer feedback.
- **13 to 16 last and in that order**: a job needs a machine profile (13)
  before roles can target one (14); roles and a machine before a material test
  is worth running (15); all three before the capstone export (16), where
  R-SYS-008's "no job without a machine profile" gate applies.

### `format_version` plan

The latest merged story writes `format_version` **37** (0098 page kinds; built on 0026 machine profile 36, 0093 laser workbench shell 35, 0092 page frames 34, 0069 tiling 33, 0071 pattern fill 32, 0070 dimensions 31, 0090 grid 30,
0066 constraint-sketcher revision 4 format 29, 0066 format 28, 0060 snapping 27 and 0059 multiple-pages 26). The table records the format decisions.
Each change that alters the on-disk shape takes the next number at merge, and
a reader refuses a file with a higher number ("saved by a newer version").

| Version | Taken by | State |
|---|---|---|
| 7 | 0007 `stroke-and-fill-styling` | Done, merged (#54) |
| 8 | 0016 `boolean-operations` (compound path, PR #73) | Done, merged |
| 9 | 0017 `style-panel-rework` (odd dash lists) and 0018 `stroke-markers`, one PR | Done, merged (#78) |
| none | 0015 `document-size-and-rulers` | No bump (its `adrs.md`, decision 1) |
| 10 | 0040 `document-background` (background paint and colour registers in the document root) | Done, merged (#90) |
| 11 | 0023 `groups` (a group node with children: the register `group: true`, tree children as members) | Done, merged (#102). Golden: `groups_v11.curvyo` |
| 12 | 0050 `layers-and-objects-panel` (the `layer` marker and the registers `name`, `visible`, `locked`, `opacity` on any node; an older build would draw a hidden node and could output it) | Done (#118) |
| none (architect, 2026-10-12) | 0054 `combine-open-paths` (Combine starts writing `closed: false` in the per-outline register that exists since 8, and touching or crossing outlines; older builds already read both) | Done (#154); no bump (customer default, 2026-10-12) |
| 13 | 0049 `linked-clone` (a clone node: `clone_link` = `{origin, matrix}`; an older build would read a node without an outline) | Done (#121). Golden: `clone_v13.curvyo` (a chain of three, a compound root, a converted rectangle), damaged `clone_matrix_five_v13.curvyo`, orphans `clone_orphan_and_ring_v13.curvyo` |
| 14 | 0057 `clone-overrides` (a placement flag, an own style and an own opacity on the clone node; an older build would draw a clone with own style in its original's colours, which matters for embroidery) | Done (#138). Golden: `clone_overrides_v14.curvyo`, damaged `clone_overrides_flag_damaged_v14.curvyo` |
| 49 | 0124 `gradient-fill` (the style registers `fill_paint = gradient`, `fill_gradient` and `fill_gradient_stops`, each a compact text; an older build would draw no fill where the gradient is) | Done (PR #389). Golden: `gradient_fill_v49.curvyo` |
| 50 | 0123 `raster-engraving` (the Image settings `dither`, `threshold_pct`, `brightness_pct`, `contrast_pct`, `gamma`, `invert`, `lowest_power_pct` in an Image operation's `op_options`; the recipe kind `image` with `dither` in the test grid recipe (no `fill`; ADR 0069 §13), material record format 3 with the fourth set Image (Frage 270 B) and the Image test's kind and dither (Frage 237, built A; the remembered grid choice stays at its format 2, ADR 0069 §8); an older build would read them as damage, hatch gradient shapes and drop images; ADR 0069 §10) | Done (PR #394). Goldens: `raster_engraving_v50.curvyo`, `raster_engraving_damaged_v50.curvyo` |
| 51 | 0135 `image-optimisation` slice 1 (the image registers `image_preset`, `image_strength`, `image_dither` (one map: mode, threshold, screen size and angle; Frage 283 B, Lowest power stays the operation's by Frage 284 B, ADR 0072 amendment), `image_adjustments`, `own_adjustments` on a clone, the operation's dither values `halftone` and `line_screen` with `screen_size_mm`, `screen_angle_deg` for its gradient leaves, the test-grid recipe `picture` and `strength` axis; material record format 4; ADR 0072 §8; an older build would burn the unadjusted picture) | Done (PR #435). Goldens: `image_adjust_v51.curvyo`, `image_adjust_damaged_v51.curvyo` |
| 52 | 0135 `image-optimisation` slice 2 (the stack kinds `crop` (`left_pct`, `top_pct`, `width_pct`, `height_pct`; the drawn frame is the placement's visible part, `image_placement` keeps the whole picture), `resize` (`width_px`), `channel_mix` (`red_pct`, `green_pct`, `blue_pct`), `curves` (`in_0` to `in_7`, `out_0` to `out_7`, the present pairs are the points); the Image test grid's picture cells as image nodes tagged `grid_cell` with the picture's registers and the cell's Strength; ADR 0072 §8; an older build would engrave the uncropped picture) | Done (PR #441). Golden: `image_adjust_crop_v52.curvyo` |
| 53 | 0135 `image-optimisation` slice 3 (the AI step kinds and their `result`, `assets/derived/<sha256>.png`; ADR 0077) | Done (PR #447) |
| 54 (next free at merge) | 0141 `parametric-generators` (a leaf `shape = "generated"` with one atomic `generated` {kind, seed, params, parts} and `generated_frame`; the stored outline is the geometry in every build; ADR 0080) | Ready (2026-11-23) |
| 55 | 0121 `print-and-cut` slice 1 (a leaf `shape = "registration_mark"` with `mark_number`, `mark_centre`, `mark_diameter`, `mark_line` in a group tagged `registration_marks`; the register `x.curvyo.laser.print_and_cut` on a placement; an older build refuses the file; ADR 0081) | Done (PR #457). Goldens: `print_and_cut_v55.curvyo`, `print_and_cut_damaged_v55.curvyo` |
| 56 | 0145 `shape-spiro-handles` slice 1 (the optional `q` register, the Rounded tangent factor, on a polygon and star; absent means `q = 0`; an older build refuses the file as saved by a newer version; `0145` `adrs.md` decision 4: one bump per slice) | Done (PR #461). Golden: `rounded_v56.curvyo` |
| 57 | 0145 `shape-spiro-handles` slice 2 (the optional `q` register on an ellipse too, ignored while it has an arc; an older build refuses the file as saved by a newer version) |
| 58 | 0137 `document-library` (the optional `came_from` record on a page and an object, ADR 0084; the container members `library.json` and `pages/<page id>.png` are written at save and need no number; `0138` adds its online keys to the same record; an older build refuses the file) | Done (PR #470). Goldens: `came_from_v57.curvyo`, `came_from_damaged_v57.curvyo` |
| 59 | 0150 `operation-always-has-numbers` (the machine profile copy `mfg_profile` may hold `default_power_pct` and `default_speed_mm_min`; an operation without `op_settings` reads as the copy's pair; an older build refuses the file as saved by a newer version; ADR 0039 note) | Done (PR #468). Golden: `operation_defaults_v59.curvyo` |
| 60 | 0145 `shape-spiro-handles` slice 3 (Randomized on a polygon and star, seeded vertices; an older build refuses the file as saved by a newer version) | Done (PR #475). Golden: `randomized_v60.curvyo` |
| 61 | 0118 `machine-control` slice 2c (the optional register `x.curvyo.laser.user_origin_um` on a laser page's manufacturing and the Start spelling `user_origin`; 59 is 0150 (#468), 60 is 0145 slice 3 (#475); an older build would read that Start as damaged, so it refuses the file) | Built. Goldens: `user_origin_v61.curvyo`, `user_origin_damaged_v61.curvyo` |
| 62 (renumberable at rebase; 61 is 0118 slice 2c) | 0099 `sketch-pages` revision, slice 1 (`exposed_params` on a sketch, `instance_params` and `instance_fallback` on a clone; an older build would draw every clone with the sketch's values) | Done (PR #482). Goldens: `sketch_instances_v62.curvyo`, `sketch_instances_damaged_v62.curvyo` |
| 63 | 0118 `machine-control` slice 2d (the machine profile copy `mfg_profile` may hold `focus_pulse`, `focus_pulse_power_permille` and `focus_pulse_length_ms`; profile record format 8, 7 is 0150's; 62 is 0099 slice 1; an older build would drop the three keys on its next Machine block edit, so it refuses the file) | Built. Goldens: `focus_pulse_v63.curvyo`, `focus_pulse_damaged_v63.curvyo` |
| 64 (renumberable at rebase; 63 is 0118 slice 2d) | 0099 `sketch-pages` revision, slice 2 (an optional `link` string on `exposed_params` entries for link groups, the clone register `instance_unlinked`, a list of keys; an older build draws the same shapes but its edits would not couple the linked values and its limit edit would strip the links, so it refuses the file; `adrs.md` A13) | Done (PR #493) |
| 66 (65 is 0155 generated part keys) | 0146 `material-test-picks` (the atomic `material` map of an operation's `op_settings` may carry `pick`: `second_best`, `fastest` or `deepest`, absent = Best; an older build would read such a link as Damaged settings; ADR 0093) | Done (PR #517). Goldens: `material_pick_v66.curvyo`, `material_pick_damaged_v66.curvyo` |
| 72 (69 stays unused: it was reserved for this branch; 70 and 71 are main's) | 0159 `cutting-plotter` slice 1 (a plotter output page: process `curvyo.cutter`, profile copy, its work area by name and size, Cut and Draw operations; an older build would not know the page's operations, so it refuses the file) | Built on `story/machine-families`. Goldens: `plotter_page_v72.curvyo`, `plotter_page_damaged_v72.curvyo` |
| 73 | 0160 `embroidery` slice 1 (an embroidery output page: process `curvyo.embroidery`, profile copy, its work area by name and size, stitch operations with thread colours) | Built on `story/machine-families`. Goldens: `embroidery_page_v73.curvyo`, `embroidery_page_damaged_v73.curvyo` |
| 74 | 0161 `cnc-output` slice 1 (a CNC output page: process `curvyo.cnc`, profile copy, tool list, Profile operations) | Built on `story/machine-families`. Goldens: `cnc_page_v74.curvyo`, `cnc_page_damaged_v74.curvyo` |
| 75 | ADR 0098 decision 6 (a laser operation's `op_options` may hold `air: false`; an older build would switch the air on for the whole job) | Built on `story/machine-families`. Goldens: `air_per_operation`, `air_stored_without_capability` (job output) |
| 101 (76 to 100 are main's machine families; renumbered from 87 and 96 at the rebases of 2026-12-01 and 2026-12-05) | 0067 `clipping` slices 1 and 2, one bump (a clip group: a group whose `clip` register names its clip child, a closed shape or a live text; it may hold images and Gradient fills; an older build would draw, cut and burn the whole content) | Built (PR #558); goldens `clip_group_v101.curvyo`, `clip_group_damaged_v101.curvyo` |
| none: features (110 frozen, ADR dqvc) | qg91 `machine-heads` slices 2 to 4 and 0160 `embroidery` slice 17, each new content a project feature, all `readonly` (an older build would read the operation as Damaged settings, drop the key on a Machine block edit or skip the operation kind, so it opens the file read-only): `laser.head_watts` (`op_settings.set_for_w`), `laser.head_spot` (head `spot_mm` in the copy), `laser.air_pump` (`mfg_profile.addons`, `op_settings.air_flow_pct`), `laser.grblhal` (`output_format` `grblhal`), `embroidery.lettering` (`op_kind` `lettering` with `trim`); the files of their own versions: laser machine record 11 (head `spot_mm`, `addons`, `grblhal`), material record 6 (`set_for_w` on a set and a pick set), connector `CONFIG_FORMAT` 4 for a file with `[[addons]]`, protocol stays 1 (`qg91` `adrs.md` H23, `0160` `adrs.md` EM75) | Built on `story/machine-followups-hooks`. Goldens: `laser_head_watts_v1.curvyo`, `laser_head_spot_v1.curvyo`, `laser_air_pump_v1.curvyo`, `laser_air_pump_damaged_v1.curvyo`, `laser_grblhal_v1.curvyo`, `embroidery_lettering_v1.curvyo`, `embroidery_lettering_damaged_v1.curvyo`; records `machine_profiles/format11_spot.json`, `machine_profiles/format11_spot_air_pump.json`, `materials/format6_set_for_w.json`; connector `fixtures/config/connector_addons.json`, `.toml` |
| none | 0067 `clipping` slice 3 (SVG `clip-path` import: reads only; it writes the clip groups of slice 1) | Built (PR #558) |
| next free at merge | 0058 `bitmap-import` (an image node kind: asset hash, frame map, name; the bytes sit in `assets/` of the container; an older build would show nothing where the picture is) | Ready; the next free number at merge |
| 16 | 0021 `ellipse-arcs-and-shaping` (a list register `ellipse_arc` on the ellipse and a `curve` register on ellipse, polygon and star; an older build would cut an arc as a whole ellipse) | Done (#153). Golden: `arc_pie_v16`, `arc_arc_v16`, `arc_chord_v16`, `curve_ellipse_v16`, `curve_polygon_star_v16.curvyo`; damaged `arc_with_curve_damaged_v16`, `curve_five_damaged_v16`, `arc_unknown_kind_damaged_v16.curvyo` |
| next free at merge | 0033 `stroke-brushes` stage 1 (the style registers `stroke_brush`, `stroke_brush_seed`, `stroke_brush_p.*` on a path; an older build would draw a plain stroke and a job would cut the centre line). Stage 2 takes a further number for embedded definitions | Ready (stage 1, 2026-10-17), after the MVP. Golden: `brush_v<N>.curvyo` |
| none (ADR 0014 Q2 A, accepted 2026-10-10) | 0041 `object-history` (the optional keys `history_floor` and `clone_of`, ADR 0014 §7) | Done (#103); the keys are additive and older builds ignore them (as 0015's `display_unit`) |
| 15 | 0046 `document-shapes` (stage 1: the node register `guide`, ADR 0019; an older build would cut the template as artwork) | Done (#150) |
| 17 | 0074 `text-objects` (a text node) | Done (#165) |
| 18 | 0076 `single-line-fonts` (`text_font.kind`; an older build would draw a single-line text as an outline font) | Done (#171) |
| 20 | 0079 `text-layout-controls` slice 3 (`text_writing_mode`, `text_glyph_orientation` on a text; an older build would draw a vertical text as one horizontal line). Provisional: `0080` renumbers if it merges first | Built (slice 3). Golden: `text_layout_v20.curvyo` |
| 19 | 0079 `text-layout-controls` slice 1 (`text_align`, `text_letter_space`, `text_word_space`, `text_line_space`, `text_rotation` on a text; an older build would draw a centred, spaced or turned text left-aligned, tight and upright). Provisional: `0080` renumbers if it merges first | Built (slice 1) |
| 26 | 0059 `multiple-pages` (ordered spatial frames in independent root registers; ADR 0024) | Done (PR #224). Golden: `pages_v26.curvyo`. Old-file compatibility waived by the customer, 2026-10-29. |
| 28 | 0066 `constraint-sketcher` (parametric intent records and solution checkpoints; ADR 0026) | Built. Goldens: `sketch_*_v28.curvyo` |
| 29 | 0066 `constraint-sketcher` customer revision 4 (sketch relations `HorizontalDistance`, `VerticalDistance`) | Built. Goldens: `sketch_*_v29.curvyo` |
| 30 | 0090 `grid` (per-page `page.<id>.grid_*` registers including the origin corner `grid_origin`; `snapping_grid`, `snapping_grid_point`) | In review on `story/0090-grid`. Golden: `grid_v30.curvyo`; damaged `grid_spacing_zero_v30`, `grid_subdivision_one_v30`, `grid_mode_unknown_v30`, `grid_angle_nan_v30`, `grid_shown_type_v30`, `grid_origin_unknown_v30`, `snapping_grid_point_unknown_v30.curvyo`. Old-file compatibility waived (2026-10-30) |
| none | 0020, 0042, 0043, 0044, 0045, 0047 | 0020 saves the history that `document.loro` already holds (step headers in commit messages) and adds one optional root key, `history_wiped` (ADR 0014 §7); 0042 derives branches from the log; 0043 and 0044 write nothing; 0045 keeps formats in a user file outside the project; 0047 writes paths, an existing kind. 0042 keeps whatever version is current when it merges. A bump for history would come only with soft delete (ADR 0014 Q7 B), which the customer gets back only if a Loro upgrade breaks the canary |
| none | 0051 | No bump: the saved file is untouched; the collapsed state of the panel is a per-user preference outside the project, and the dirty flag is view state |
| none | 0030, 0031, 0034, 0035, 0036, 0037, 0038, 0048 | No bump: they write existing object kinds (0035 to 0037 and 0048 use the compound path of 0016) |
| none | 0056 | No bump: a mirrored object is written with the fields of its own kind (rotation, radii, frame angle, anchors); no negative length and no matrix is stored (its criterion 26) |
| none | 0024 | No bump: an import writes existing kinds and registers (a linked clone uses the register of 0049); no passthrough bag (BAG A, decided 2026-10-16); a bag would take the next free number if SVG ever becomes a native format |
| none | 0072 | No bump: a typed node is an ordinary corner node of the path in progress, written by the existing finish commit |
| none | 0052, 0053 | No bump: a placement writes the same kinds and fields as a create-drag; the node marquee changes view state only, and Delete and Join use their existing commits |
| none | 0032 | No bump: a pressure stroke is stored as an ordinary closed path (its Question 2, A); a stored width profile (B) would take the next free number together with 0033 |
| 31 | 0070 `measure-and-dimension` (a `shape = "dimension"` leaf with references to measured geometry, ADR 0027) | Done. Goldens: `dimension_v31.curvyo`, `dimension_*_v31.curvyo` |
| 32 | 0071 `pattern-fill` (style keys `fill_paint` and `fill_pattern`, ADR 0029) | Done (PR #248). Golden: `pattern_v32.curvyo` |
| 33 | 0069 `tiling` (a group with the `tiling` recipe and `tiling_sources`; instances keyed by `tiling_cell`, members by `tiling_member`; ADR 0030) | Done (PR #247). Golden: `tiling_v33.curvyo`; damaged `tiling_on_a_leaf`, `tiling_layout_unknown`, `tiling_result_unknown`, `tiling_count_zero`, `tiling_count_over_limit`, `tiling_number_nan`, `tiling_sources_malformed`, `tiling_cell_malformed`, `tiling_member_malformed` (`_v33.curvyo`); residue `tiling_residue_v33.curvyo` opens |
| 34 | 0092 `cooperative-editing` (page size in one `page.<id>.frame` register so concurrent resizes converge; ADR 0031) | Done (PR #253) |
| 35 | 0093 `laser-workbench-shell` (a manufacturing node with `mfg_*` registers, placement and fixture leaves, `page.<id>.owner` for its output page; ADR 0032, ADR 0033) | Done (PR #255). Goldens: `laser_workbench_v35.curvyo`, `manufacturing_unknown_process_v35.curvyo` |
| 36 | 0026 `machine-profile` (one atomic `mfg_profile` map with the profile id and copied values, never the connection; `mfg_machine_name` of format 35 read as Generic laser; ADR 0039) | Done (PR #258). Goldens: `machine_profile_v36.curvyo`, `machine_profile_damaged_v36.curvyo`, `mfg_profile_not_a_map_v36.curvyo`, `laser_workbench_v36.curvyo` |
| 37 | 0098 `page-kinds` (`page.<id>.kind` register, output pages listed and in the plane, the page owns the manufacturing; format-36 files convert at open in one `migrate_format` commit; ADR 0042) | Done (PR #279). Goldens: `page_kinds_v37`, `page_kind_damaged_v37`, `page_kind_unknown_v37`, `page_kinds_migration_v36` |
| 38 | 0100 `bring-content-in` (a `clone_link` origin may be a group, text or image; placed pages move, turn and scale on their laser page; ADR 0045) | Done (PR #296). Golden: `bring_content_in_v38.curvyo` |
| 39 | 0101 laser-operations (operation nodes under the manufacturing node; ADR 0046) | Done (PR #305). Golden: `operations_v39.curvyo` |
| 40 | 0102 laser-fixtures (fixture slot nodes, the active register, fixture_matrix; ADR 0049; profile record format 2, ADR 0050) | Done (PR #313). Golden: `fixtures_v40.curvyo` |
| 41 | 0103 fixture-jobs (job nodes under a fixture; profile record format 3; ADR 0052) | Done (PR #330). Golden: `fixture_jobs_v41.curvyo` |
| 42 | 0110 `pen-modes-variable-stroke` (a path's `curve_kind` with Spiro or B-spline control points as its anchors, a Spiro placement register, independent width points; ADR 0053) | In progress. Golden: `pen_modes_v42.curvyo` |
| 43 | 0028 `material-test-library` (`op_settings` and `op_grid` on operations, the test grid keys on groups and their items, the root marker `x.curvyo.laser.material_edit`; ADR 0054; material record format 1, ADR 0055) | Done (PR #333). Goldens: `laser_settings_v43.curvyo`, `laser_settings_damaged_v43.curvyo`, `test_grid_hand_edited_v43.curvyo`, `test_grid_orphan_row_v43.curvyo` |
| 44 | 0111 `laser-operation-tools` (group assignment on the existing member keys, `op_options` register, Interval in `op_settings.main`; ADR 0056; profile record 4 `motorised_z`) | Done (PR #350). Golden: `operation_tools_v44.curvyo` |
| 45 | 0114 `image-trace-mask` (an image node's trace mask as keyed registers `trace_part`, `trace_settings`, `trace_region`; ADR 0061) | Done. Goldens: `trace_mask_v45.curvyo`, `trace_mask_damaged_v45.curvyo` |
| 46 | 0112 `test-grid-and-materials` (the test grid object with derived operations; ADR 0057; material record 2, ADR 0058) | Done (PR #353). Goldens: `test_grid_v46.curvyo`, `test_grid_damaged_v46.curvyo`, `test_grid_orphan_rows_v46.curvyo` |
| 47 | 0113 `fixture-sets-and-pins` (fixture sets, job fixtures, pin kind; ADR 0059; profile record 5, ADR 0060) | Done (PR #365) |
| 48 | 0029 `laser-job-preview-and-output` (page registers `x.curvyo.laser.fixture_material` and `x.curvyo.laser.start`; `air_assist` and `output_format` in the profile record and page copy, profile record 6; the job itself has no format; ADR 0065) | Done (PR #371). Goldens: `laser_output_v48.curvyo`, `laser_output_damaged_v48.curvyo` |
| none | 0099 `sketch-pages` (writes only existing registers: `kind` by Convert to paths, the sketch claim, `clone_link`, `own_placement`; membership is read, not stored) | Done (PR #287). Golden: `sketch_pages_v37.curvyo` |
| 27 | 0060 `snapping` (seven document-root registers: enabled, the four target flags, capture and release px) | In progress (2026-10-30). Golden: `snapping_v27.curvyo`; old-file compatibility waived by the customer. |

A spec does not hard-code a version number it does not own; it says "next free
at merge". A slice names a number only when it is the next bump to merge: 0016
named 8, 0040 names 10. If another bump merges first, that slice's tests
compare against its own named constant and the rebase renumbers it; this table
is then corrected in the same PR.

## Numbering

**Old folders** `NNNN-slug` (0001 to 0178) keep their 4-digit number for good. Nobody renumbers.

**New folders** are `<id>-<slug>`, where `<id>` is a random 4-character id printed by
`scripts/new_id.py` (alphabet 0-9 a-z without i, l, o, u; always at least one letter, so an id never
looks like an old number). Two branches that work in parallel no longer fight over "the next
number": the ids differ, and there is no "next free" number. `scripts/check_docs.py` (CI)
fails on an id used twice; in the very rare clash, one branch runs `scripts/new_id.py` again and
renames its folder and links.

**ADRs** follow the same rule: `docs/adr/0001` to `0113` keep their numbers, new ones are
`docs/adr/<id>-<slug>.md` (`ADR <id>`), with one row in `docs/adr/index.md` (that file merges
row by row, `.gitattributes`).

**Customer questions** are named by an id too: `Frage <id> (<KURZ-ID>)`. In a conversation each
question also carries a number that counts up within the session (`Frage 2 [k7m2] ...`), so the
customer can answer "2: A"; the repo only ever records the id. Old questions keep their 3-digit
numbers.

Branches, PR titles and prose refer to a feature by its slug alone (`story/<slug>`), with no
number or id. Paths and links use the full `<id>-<slug>`. A slug may change while its spec has no
branch and no PR; a spec's id never changes.

## Layout of a feature folder

One folder per feature: `specs/<id>-<feature-slug>/`.

### `specification.md` — what and why (product-owner)

```text
# <feature title>

Status: Draft | Ready | In progress | Done
Priority: Must | Should | Could
Origin: Customer | Proposal

## User value
As a <maker role> I want <capability> so that <outcome>.

## Acceptance criteria
1. Given ..., when ..., then ...

## Out of scope
- ...

## UX notes
(filled in by ux-engineer before Ready)

## Links
Requirements: ...  PR: ...
```

### `adrs.md` — which decisions apply (architect)

```text
# ADRs for <feature title>

- [ADR 000X](../../docs/adr/000X-slug.md): <one line on what it decides
  for this feature>

## Feature-local decisions
Anything too small for a full ADR, dated:

- YYYY-MM-DD: <decision> — <why>
```

### `plan.md` — how it gets built (implementer)

```text
# Plan for <feature title>

## Affected crates/modules
- ...

## Tasks
- [ ] 1. <task> (fulfils AC 1, 2)
- [ ] 2. <task> (fulfils AC 3)

## Validation
How this gets verified beyond the tester's acceptance tests (e.g. golden
files, property tests, manual check with hardware).
```

## Lifecycle

Same stages as `CLAUDE.md` §4:

1. **Ready** — `specification.md` + `adrs.md` exist, UX notes attached if
   the feature has UI.
2. **Build** — implementer writes `plan.md`, then works on branch
   `story/<feature-slug>` in a worktree, checking off tasks as it goes.
3. **Verify** — tester works from `specification.md` only; `ux-engineer`
   and `architect` review per `CLAUDE.md` §4.
4. **Demo** / **Done** — as in `CLAUDE.md` §4; `specification.md` gets
   `Status: Done` and the PR link.

**One PR per slice (customer rule, 2026-10-09).** A slice is one story and
one PR on one branch. A large slice is built as milestones (commits on that
branch, each green), not as several PRs; the customer accepts the slice once,
against its review guide. A part the customer does not need for the slice moves
out as its own spec.

A feature folder's `specification.md` is the single source of truth for
what "done" means. `plan.md` tracks progress; it is not a second backlog.
