# ADRs for embroidery (slice 1: MVP)

Architect, 2026-11-27. This note covers slice 1 (criteria 1 to 20) of `specification.md` as it
stood on 2026-11-27. Later slices get dated notes here once they are Ready. Everything below is a
**(Proposal)** unless it quotes an ADR, a criterion or a customer answer (Fragen 420 to 424,
428 A, 430 A).

**Superseded 2026-11-28 (customer revision):** all hoop parts below (EM2 `hoop` and the hoops' fields, EM5 hoop fixture, EM7 hoop check, EM10 page, Set hoop, demo and hoop check, the 2026-11-28 note) are obsolete: **no hoops**, the embroidery page is a named work area of the profile's Work areas list (stored per page by name and size, resized about the centre), DST counts from its centre, the Machines tab is on every page kind (spec `Revision 2026-11-28`, criteria 3, 4, 21). Marked inline.

## ADRs this feature depends on

- [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) is the family
  decision. This spec uses its process id `curvyo.embroidery` (§1), the crates
  `curvyo-embroidery-core` and `curvyo-inkstitch-core` (§2), the port's licence mechanics (§7;
  Fragen 421 C and 430 A), records of kind `embroidery` (§4), the format rule (§6) and reading as
  paths with a Manual stitch (§9, Frage 432 A, slice 12; slices renumbered 2026-11-29).
- [ADR 0042](../../docs/adr/0042-page-kinds.md), [ADR 0046](../../docs/adr/0046-laser-operations-record.md),
  [ADR 0049](../../docs/adr/0049-laser-fixtures-in-the-project-file.md) and
  [ADR 0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md), as in
  `specs/0159-cutting-plotter/adrs.md`.
- [ADR 0006](../../docs/adr/0006-license.md) (note of 2026-11-27): Curvyo stays AGPL; the port
  crate is the one GPL exception.

## Groundwork

G1 to G3 of ADR 0097 §11 come first, once for all three specs (see
`specs/0159-cutting-plotter/adrs.md`). After G1 the port crate exists as an empty skeleton with
`LICENSE` and `NOTICE.md`. The plotter MVP comes before this slice, and its PL4 `path_order` is
used here.

## Feature-local decisions

**EM1. `curvyo-inkstitch-core`** (criterion 11).

- The exact SPDX id is **`GPL-3.0-or-later`**. Ink/Stitch's file headers say "Licensed under the
  GNU GPL version 3.0 or later" (checked 2026-11-27), so the crate's `license` field and every
  file's header use that id.
- Slice 1 modules, each ported from the named Ink/Stitch source:
  - `running_stitch`: `lib/stitches/running_stitch.py` (even spacing, repeats 1, 3 and 5);
  - `tatami_fill`: `lib/stitches/fill.py` and `tatami_fill.py` (rows, staggers, travel inside the
    area);
  - `satin_zigzag`: the zigzag of `lib/elements/satin_column.py`, for one line of constant width;
  - `ties`: Ink/Stitch's default lock stitches.
- The exact upstream paths and the pinned commit go into `NOTICE.md` when each file is ported.
- Input is flattened polygons and polylines as `kurbo::Point` in mm, with the port's own `Mm`
  newtype for parameters and explicit tolerances. Output is needle points in mm with a jump flag.
- Row clipping uses `i_overlay` `=9.0.1` (already in the tree). If its line clip does not cover
  the rows, the port uses its own scanline intersection. Travel graphs are the port's own code;
  `petgraph` only if that code outgrows one module (ADR 0097 §12). **Amended 2026-11-30 (EM39): the travel
  graph takes a second own module, `multigraph.rs`; `petgraph` stays out.**
- No `curvyo-*` dependency, and no new dependency (`kurbo` and `i_overlay` are locked).

**EM2. `curvyo-embroidery-core` modules.** Each has one responsibility and stays under 500 lines:

- `manifest`: the word "Embroidery".
- **Superseded 2026-11-28 (customer revision): one work area, 150 x 250 mm; the 100 x 100 mm hoop and "the hoops' sewing fields" are gone (criteria 1, 2)** `profile`, `profile_file` and `builtins`: W6 EU7 with id `w6-eu7`, output DST, the hoops' 150 x
  250 and 100 x 100 mm sewing fields, a maximum stitch of 12.1 mm and 600 stitches per minute.
  Records are of kind `embroidery`, first `format_version` 9 in `machines/`.
- **Superseded 2026-11-28 (customer revision): the module `hoop` is deleted; there is no hoop fixture, the work area is the page** `hoop`: fixture kinds `curvyo.embroidery/hoop-150x250` and `hoop-100x100`, centred on the page.
- `stitch`: the stitch model. A `Stitch { at, kind }` has `at` in whole tenths of a mm (the
  `TenthMm` newtype) and a kind of `Normal`, `Jump`, `Trim`, `ColourChange`, `Stop` or `End`.
- `plan`: the blocks of criterion 10: operations in list order, items nearest-next through
  geometry-core `path_order`, tie-in and tie-off, trim above 5 mm and jump below, a colour change
  between colours, and an end.
- `dst_write` and `dst_read`: the reader is public but used only by tests in slice 1. Slice 12
  turns its stitches into paths with a Manual stitch operation (Frage 432 A).
- `summary`: stitch count, colours, trims, thread length and time.

Embroidery-core decides everything that is not derived from Ink/Stitch: the narrow-satin rule of
criterion 9, operation ranges, block order and the hoop check.

**EM3. Rounding without drift** (criteria 15 and 17). The plan rounds each absolute needle point
to 0.1 mm once, and the DST deltas are differences of rounded absolutes. The error therefore
never accumulates, and the read-back matches within 0.1 mm. A step over 12.1 mm in X or Y is split
into jumps of at most 12.1 mm.

**EM4. DST encoding** (criteria 14 and 16).

- The 512-byte header is as criterion 14: `LA:` takes 16 characters cut on a character boundary,
  then the counts and extents in 0.1 mm, padded with spaces, then `0x1A`.
- Records are the standard 3-byte balanced-ternary encoding.
- A trim is the jump sequence fixed by the golden file and checked on the EU7 at the demo, a colour
  change is the stop record, and the file ends with the end record.
- pyembroidery (MIT) is the reference. A function transliterated from it carries the MIT notice in
  its file and in the crate's notice.
- No colours are written, and two exports are byte-identical.

**EM5. What the project stores** (criterion 20; the next free format at merge, N+2 of ADR 0097 §6,
73 at the merge of 2026-11-29):

- the output page with process `curvyo.embroidery`, and the `mfg_profile` copy;
- **Superseded 2026-11-28 (customer revision): no hoop fixture is stored (criterion 20)** the active hoop as one job fixture;
- operations as ADR 0046 nodes with `op_kind` `running`, `tatami` or `satin`. The thread colour is
  the operation node's existing colour text. `op_settings` hold
  `{ stitch_length_mm, repeats }`, `{ angle_deg, row_spacing_mm, max_stitch_mm }` or
  `{ zigzag_spacing_mm }`.

**Superseded 2026-11-28 (customer revision): damage is a work area of zero or negative size or a row spacing out of range, read as the default with a notice (criterion 20)** Damage: an unknown hoop reads as the default with a notice, and a value out of range reads as the
default with a notice. Older builds refuse the file because the number goes up.

**EM6. Preview and play** (criteria 12 and 13). The stitch list from `plan` is the single source.
`curvyo-editor-wasm` maps it onto the Toolpath view's draw list: stitches in thread colour, jumps
dashed, and trims and colour changes as marks. The 0029 play slider is reused, and its position is
session state. The summary comes from `summary` over the same list, so it equals the DST
read-back.

**Superseded 2026-11-28 (customer revision): `outside_field` runs over the page (the work area), text "Outside the work area" (criterion 4)** **EM7. Hoop check** (criterion 4). A pure `outside_field` over the needle points and the active
field feeds the output gate, as on the plotter (PL9).

**EM8. Licence surface.** Only the stitch list crosses from the port into `curvyo-editor-wasm`;
the port has no types in the editor's API. The front end's licence view lists Ink/Stitch
(GPL-3.0-or-later, with link) and pyembroidery (MIT); UX places it. `cargo deny` allows
`GPL-3.0-or-later` for `curvyo-inkstitch-core` only.

**EM9. wasm.** Both crates are on the CI wasm32 list automatically (ADR 0097 §10). One DST golden
and one port golden (tatami rows) are also compared in the wasm build.

## Note 2026-11-27: after the UX notes

**Superseded 2026-11-28 (customer revision): no hoop: DST counts from the work-area centre, which is the page centre; Translation and Start below stand, with "hoop centre" read as work-area centre** **EM10. DST coordinates count from the hoop centre** (UX M4).

- **Superseded 2026-11-28 (customer revision): page = the profile's work area, 150 x 250 mm on the EU7, no 20 mm margin, no hoop to centre, no Set hoop (criterion 1)** **Page.** The page is the largest sewing field plus 20 mm on each side, 190 x 290 mm for the
  EU7 (UX M5). Every hoop is centred on it, and "Set hoop" does not resize the page.
- **Translation.** The export maps a page point `(x, y)` (mm, Y down) to the DST position
  `(x - cx, cy - y)` with Y up, where `(cx, cy)` is the active hoop's centre. That centre is the
  page centre. The 0.1 mm rounding of EM3 then applies to these positions.
- **Start.** The machine starts at (0, 0), the hoop centre (Tajima convention). The file begins
  with jumps from (0, 0) to the first stitch when that stitch is elsewhere, and the header extents
  `+X`, `-X`, `+Y`, `-Y` are measured from (0, 0).
- **Superseded 2026-11-28 (customer revision): no hoop template; the 10 mm cross at the page centre must land on the W6's centre mark, which confirms DST from the centre** **Demo check.** The golden design `embroidery_mvp_two_colours` gets a 10 mm cross at the page
  centre. On the EU7 it must land on the hoop template's centre cross; that confirms the W6 reads
  DST from the hoop centre.
- **Superseded 2026-11-28 (customer revision): the check of EM7 is over the work area, "Outside the work area"** **Hoop check.** The check of EM7 uses the same centred field, so screen and file agree. Nothing
  on screen shows DST coordinates.

## Note 2026-11-28: ADR 0098 (UX revision `ux-unify.md`)

- **Superseded 2026-11-28 (customer revision): page = the active named work area of the profile (Work areas list, spec criteria 22, 23); no Set hoop; the Work area picker, Pick, Reset and a profile's work-area edit resize about the centre with `PageAnchor::Centre` (the DST origin stays at the page centre); the page stores the choice by name and size** **EM10's page and Set hoop sentences are superseded** by ADR 0098 decision 1. The page is the
  active hoop's sewing field, with no 20 mm margin (`PAGE_MARGIN_MM` and `page_mm` go). Set hoop,
  Pick and Reset resize about the page centre (`PageAnchor::Centre`). The DST translation from
  the page centre is unchanged.
- **Superseded 2026-11-28 (customer revision): tab gating for Machines: the Machines tab is on every page kind, not only output pages (criterion 21); the rest stands** The panel tabs, the shared views (`KindView` stitch kinds, the row's `thread`, `PlayView` `step`
  and `speed`) and the Machines tab are ADR 0098 decisions 2 to 4. The MVP's `EmbroideryPanel`
  is deleted.

## Note 2026-11-29: slice 2, the Operations view shows the stitches (Frage 437 A)

Architect, 2026-11-29, for criteria 24 to 33. The shared mechanics are OV1 to OV8 in
`specs/0159-cutting-plotter/adrs.md` (one per-item step, one membership read, the effect cache, the
live path, drawing, Export from scratch, budgets, no format change). This note adds what is
embroidery's own. Everything is a **(Proposal)** unless it quotes a criterion.

**EM11. The per-item stitches and the stitch cache.**
- **Split** (OV1). `curvyo-embroidery-core::plan` gains two public functions:
  - `item_stitches(kind, settings, &PlanItem, centre, max_stitch) -> ItemStitches`: today's
    `item_runs` plus `tied`, with each step already split to `max_stitch`. `ItemStitches` holds the
    runs in the DST frame and the narrow and no-area flags.
  - `assemble_plan`: the nearest order, then the enter, travel, trim and colour change between
    blocks, then the end.

  `build_plan` calls both, and the DST goldens stay byte-identical.
- **Why the split is safe.** The split moves out of `Emitter::sew` but gives the same points,
  because `sew` splits from the run's own previous point and a tied run has no repeats. Runs are
  never reversed by `nearest_order`, so an item's stitches do not depend on the order. The drawn
  stitches are therefore exactly the list's Normal stitches (criterion 25), and a narrow Satin is its
  running stitch by construction (criterion 26).
- **What the cache compares** (OV3). The `PlanItem`'s outlines and stroke width (not its
  stacking), the kind, the settings that kind reads, the work-area centre (the 0.1 mm rounding counts
  from it, EM3) and the profile's maximum stitch.
- **What it does not compare.** The thread colour (a colour change recolours the held stitches and
  regenerates none, criterion 30), the name, Show, Output and the list position.
- **Test hook** (OV7). `stitch_regenerations_for_tests()` reads 1 after a node-drag step of one of
  20 items and 0 after a thread colour change.
- **Drags** (criterion 31). A move drag draws the held stitches translated by the live delta
  (OV4). The release regenerates the item, and a tatami's page-aligned rows may then shift slightly.
  A node drag regenerates the item into its live slot on every pointer move (OV4), and the release
  promotes that slot without regenerating again.
- **Look.** Each stitch is a segment from needle point to needle point, `max(0.4 mm, 1 device px)`
  wide, in the thread colour over the contrast casing that `embroidery/draw.rs` already picks. The
  ties are drawn, and jumps, trims and colour changes are not (criterion 25).
- **Views.** `embroidery_job` assembles its plan from the cache (OV6), which removes the slice 1
  per-frame rebuild (`plan.md` Deviations). The summary therefore counts the same stitches
  (criterion 32). Export keeps calling `build_plan`.

**EM12. Budgets** (criterion 33; release, `Session::frame_draw_list`, OV7).
- **(a) 16 ms**, a frame with 20,000 held stitches: confirmed.
- **(b) one item regenerated.** A Running stitch or Satin on a 1 m line is confirmed at 16 ms. A
  100 x 100 mm Tatami at 0.25 mm is set to **25 ms, not 50 ms**, so that it agrees with (c):
  20 x 25 ms = 500 ms. A change for the PO.
- **(c) 500 ms**, confirmed and built **at once** in the edit's frame, not spread over frames. The
  host's tick loop (`job_pending`, `advance_job`) serves only the laser job (`job_cache.rs`), and a
  second loop for one budget is not worth it now. The edit stays one undo step.
- **If the release numbers miss (b) or (c),** the lead brings them to the architect. The remedy is
  then ADR 0069 §12's pattern: work units, not a clock; items not yet regenerated keep their old
  stitches; the Toolpath view, the summary and Export force the full plan.

## Note 2026-11-29: slices 3 and 4, line stitches (Fragen 492 A, 493 A)

Architect, 2026-11-29, for criteria 34 to 54. The shared decisions are S1 to S4 in
`specs/0159-cutting-plotter/adrs.md`: one format bump per slice, and the per-item step takes every
number that shapes the drawn line. This note adds what is embroidery's own. Everything is a
**(Proposal)** unless it quotes a criterion.

**EM13. Where the code goes** (criteria 38 and 49).
- **The rule.** Only code transliterated from an Ink/Stitch function goes in
  `curvyo-inkstitch-core`, with the SPDX header, and the upstream path and pinned commit in
  `NOTICE.md` (EM1, ADR 0097 §7).
- **New code.** Code written from the spec's own formulas goes in `curvyo-embroidery-core` (AGPL).
  It may call the port's public functions, because embroidery-core already depends on the port.
- **Bean: ported.** Upstream `bean_stitch` (`lib/stitches/running_stitch.py`) goes into
  `running_stitch.rs`, beside the ported `repeat_passes`, and is applied to the ported running
  stitch. If upstream's repeats do not give 2 x Repeats + 1 per stitch (criterion 35), Bean is new
  code in embroidery-core instead, with no GPL header.
- **Manual: new.** `manual_stitch.rs` takes the nodes, ignores the handles, and splits with
  `emit::split`. That split already makes equal parts, so a 30 mm segment gives 3 x 10 mm
  (criterion 36). Manual gets no ties.
  - **Finding for the PO:** `split` limits a stitch per axis (X or Y, as DST does, EM3), so
    criterion 36's "no longer than" reads "per axis".
- **Zigzag: new.** `zigzag_stitch.rs`. The ported `satin_zigzag` does not fit: it puts a left and a
  right point at each station, while criterion 37 advances Spacing / 2 between the sides.
  - **Stations.** At equal arc length along the line.
  - **Side.** Along the line's normal, on the bisector at a node.
- **E-stitch: new.** `e_stitch.rs`, on one line, not upstream's two-rail satin method (criterion
  47).
- **Ripple: new.** `ripple.rs`.
  - **Copies.** Offset copies through geometry-core `offset` (ADR 0003 §4): miter joins inward,
    round joins outward (criterion 48). An open path's copy is a one-sided parallel; geometry-core
    gains it as a pure function if its offset cannot return one side.
  - **Joins and ends.** Joins run from the end of each copy to the nearest point of the next. A copy
    that vanishes ends the ripple, and the per-item result carries the placed count.
- **Ties.** The ported ties apply to every kind except Manual.

**EM14. Modules.**
- **`operation.rs`** (432 lines) splits in two:
  - `operation.rs` keeps the kinds, the thread colour and the names;
  - `operation_settings.rs` takes each kind's settings, ranges and damage.
- **`plan.rs`** (328 lines). The per-kind dispatch moves to a new `item_runs.rs`: kind to runs, and
  whether the kind is tied. `plan` keeps `item_stitches` and `assemble_plan` (EM11).

**EM15. What an embroidery operation stores** (criteria 44 and 53; S1).
- **`op_kind`.** It takes `bean`, `manual` and `zigzag` (E3), then `e_stitch` and `ripple` (E4).
- **`op_settings`.** As EM5 does, the settings hold everything:
  - Bean: `{ stitch_length_mm, repeats }`;
  - Manual: `{}`;
  - Zigzag: `{ width_mm, spacing_mm }`;
  - E-stitch: `{ spacing_mm, width_mm, side }`, with `side` `"inside"` or `"outside"`;
  - Ripple: `{ lines, spacing_mm, direction, stitch_length_mm }`, with `direction` `"inward"` or
    `"outward"`.
- **No record change.** The embroidery record does not change.

**EM16. Cache and looks.**
- **Cache.** EM11's rule holds unchanged for the new kinds: the cache compares the settings each
  kind reads. "Placed: 3 lines" comes from the held per-item result, `ItemStitches` gaining a
  placed count.
- **Manual's dots.** The effect list draws Manual's needle dots from the held stitches. They need no
  cache entry of their own.

**EM17. Budgets.**
- **Criterion 45: confirmed.** A Bean on 1 m is about 1,200 points, a Zigzag about 1,000, and a
  Manual of 10,000 nodes is one pass without flattening.
- **Criterion 54: E-stitch confirmed.**
- **Criterion 54: Ripple's 25 ms is confirmed on one condition.** The work is 50 offsets of a
  20-node square (CN13's probe gives about 24 µs per offset) plus about 8,000 stitches. The plan's
  first task times it in release, together with EM12 (b). If it takes over 20 ms, the lead brings
  the numbers to the architect.

**Central files.**
- **E3:**
  - `curvyo-inkstitch-core/src/running_stitch.rs` and `NOTICE.md`;
  - `curvyo-embroidery-core/src/manual_stitch.rs`, `zigzag_stitch.rs`, `item_runs.rs`,
    `operation_settings.rs` and `plan.rs`;
  - `curvyo-editor-wasm/src/session/embroidery/effect.rs`.
- **E4:**
  - `curvyo-embroidery-core/src/e_stitch.rs`, `ripple.rs` and `operation_settings.rs`;
  - `curvyo-geometry-core/src/offset.rs`, only if the one-sided parallel is needed;
  - `curvyo-editor-wasm/src/session/embroidery/view_json.rs`.

## Note 2026-11-30: slices 5 to 8, satin columns, fills and fabrics (Fragen 494 A, 495 A, 418 A)

Architect, 2026-11-30, for criteria 55 to 104. S1 to S4 (`specs/0159-cutting-plotter/adrs.md`)
hold; the library rules L1 to L5 for P5, E8 and C5 are in the same file's note of 2026-11-30.
Upstream paths were checked at `42e771e9` on 2026-11-30 (every file named in criteria 62, 74 and
87 exists). Everything is a **(Proposal)** unless it quotes a criterion.

**EM18. What the port holds** (amends EM13).
- **Transliterated** Ink/Stitch functions, with header and `NOTICE.md` row (EM1, ADR 0097 §7).
- **Replacements of upstream library calls** that a ported function needs to run (shapely,
  networkx, numpy, inkex, `hashlib.blake2s`) stay in the port beside it, as `units.rs` and the
  scanline clip already do; each is named in the file's `NOTICE.md` "Changes" cell.
- **Our own features** (item to rails, guide assignment, Gradient, fabrics, Expand) live in
  `curvyo-embroidery-core` and pass plain polylines in mm into the port.
- No new dependency in E5 to E8: no `petgraph` (the port's `graph.rs` stays one module, the ADR
  0097 §12 condition), no `blake2` (EM21).

**EM19. E5, satin columns** (criteria 55 to 68).
- **Port**, `curvyo-inkstitch-core/src/satin_column/`: `rails.rs` (`rail_indices`, rung sorting,
  proportional and node pairing, automatic reversal, `plot_points_on_rails`), `top.rs`
  (`stitches.py` `_do_satin` on two rails), `underlay.rs` (centre walk, contour, zigzag, the order
  of `do_underlay_stitch_groups`), `compensation.rs` (mm only), `short_stitches.rs`
  (`inset_short_stitches_sawtooth`). Two entry points: `from_subpaths` (cases (a) and (b), `None`
  for no two rails) and `from_rails` (cases (c) and (d)). `satin_zigzag` is untouched (criterion
  66).
- **Own**, `curvyo-embroidery-core/src/satin_rails.rs`: (c) rails at plus and minus half the local
  width along the normal, from geometry-core `measured_polyline` and `width_profile`, sampled at
  most Zigzag spacing / 4 apart; (d) half the stroke width; the "no two rails" count.
- **Split first:** `operation_settings.rs` (501 lines) becomes `operation_settings/` with
  `line.rs`, `fill.rs`, `satin.rs` and `mod.rs`. `PlanItem` gains the optional width profile.

**EM20. E6, fills 1** (criteria 69 to 80).
- **Port:** `contour_fill.rs` (`offset_polygon`, the ring tree, inner to outer, single and double
  spiral, `_make_fermat_spiral`). Its ring offsets call `i_overlay` (already a port dependency)
  through the port's `offset.rs` (Round, Miter) inside the ported loop: the upstream function stays
  whole, with no callback and no trait. `tatami_fill.rs` (398 lines) splits into
  `tatami_fill/grating.rs` (`intersect_region_with_grating` with End row spacing, Staggers as a
  number) and `tatami_fill/runs.rs`; `fill_underlay.rs` is `fill_stitch.py`'s underlay (the
  port's tatami with the underlay numbers).
- **Own:** Expand and the underlay Inset grow or shrink the area through geometry-core `offset`
  (round joins) before the port gets it. At Expand 0 and Inset 0 no offset is called, so the
  goldens hold (criterion 78).

**EM21. E7, fills 2** (criteria 81 to 93).
- **Port:** `guided_fill.rs` (Copy rows, anchoring at the guide, staggers), `circular_fill.rs`
  (on E6's Fermat spiral), `meander_fill.rs` with `tiles.rs` (`lib/tiles.py`), `smoothing.rs`,
  `clamp_path.rs`, `graph.rs` (own adjacency, components, BFS shortest path for networkx) and
  `tile_svg.rs` (own reader, for inkex, of what `tiles.py` reads, checked on both shipped tiles:
  the root `width`, `height` and `viewBox`, whose viewport gives the shifts when no element has
  `class="para"`, as on diamond-square; the first element with `class="para"`, a `path` on
  hexagon and a `polygon` on N3-11a; the endpoints of every `path` subpath, with M, L, H, V and Z,
  absolute and relative; the own and ancestor `translate` and `matrix` transforms). `prng.rs` is own counter-mode
  splitmix64 over (seed, stream, index) in place of upstream's `blake2s`: same Seed gives the same
  path (criterion 83), but not Ink/Stitch's path.
- **Joining:** Guided and Circular sections are joined as the built Tatami joins them
  (`pull_runs`, then jumps, and the plan's trim rule). Upstream's `build_travel_graph` was not
  ported in slice 1 and belongs to slice 9 (travel).
- **Parallel offset** rows are one-sided parallels of the guide, made in embroidery-core by
  geometry-core `open_parallel` and passed in (the port has no one-sided offset and cannot use
  geometry-core). Copy is the port's.
- **Own:** `guide_lines.rs` (which guide an area takes, criterion 82, and its checks),
  `gradient.rs` (EM22), the Circular centre (centroid or own centre).
- **Own centres:** `centres.<key>` registers `{ u, v }` (0 to 1 of the bounding box) on the
  operation node. `curvyo-document-core/src/own_tabs.rs` (453 lines) and a new `own_centres.rs`
  share the per-item key and delete cleanup through an extracted `own_item_registers.rs` (two users
  now, §5).
- **EM8 amended:** tile ids, names and preview lines (plain polylines from the port) also cross
  into editor-wasm. The Pattern pick draws its glyph from those lines; upstream `preview.png` is
  not shipped. The stored Pattern is the tile id.

**EM22. Gradient rows, exact complement** (criterion 85).
- **Rows** are indexed `j = 0 .. n-1` by grating line (the first grating line that crosses the
  area is 0), not by segment: a row sews all its segments or none. Both operations of a pair have
  the same `n` (same item, Angle, Row spacing).
- **Inputs** are integers: From `F` and To `T` in whole percent (the field rounds on commit,
  half to even).
- **Error diffusion `D(F, T)`:** `Q = 100 (n - 1)`, `a_j = F (n-1-j) + T j`, `acc = Q / 2`;
  per row `acc += a_j`, and if `acc >= Q` the row is sewn and `acc -= Q`. For `n = 1` the row is
  sewn when `F >= 50`. All in `i64`.
- **Complement:** with `(F', T') = (100 - F, 100 - T)`, an operation whose `(F, T)` is
  lexicographically greater than `(F', T')` sews `D(F, T)`; a smaller one sews every row **not** in
  `D(F', T')`. Two operations whose From and To add up to 100 therefore partition the rows exactly,
  ties included.
- **Test:** a property test over every integer `F, T` in 0 to 100 and `n` in {1, 2, 3, 7, 120,
  401}: union is every row, intersection empty, except `F = T = 50` (finding 1).

**EM23. Meander tiles: what "confirmed" means** (criterion 87).
- **Checked 2026-11-30:** no per-tile licence. `tile.json` holds only id, name and an empty
  description. The SVG metadata is Inkscape's default `cc:Work` with no licence element. Neither
  PR #1803 nor the docs page `inkstitch.org/docs/stitches/meander-fill/` credits a source. The
  repository `LICENSE` is GPL-3.0.
- **hexagon** and **diamond-square** (plain lattices, added by Lex Neva in `b76146aa`,
  2022-09-22, moved to `tiles/<id>/` in `d278f6a5`) are ported under the repository licence. Each
  `NOTICE.md` row names the path, the adding commit (`b76146aa`), "authors: see git history"
  (later edited in `68542e7b` and `f7ab7251`), the pinned commit, and "repository licence, no
  per-tile notice, no third-party source".
- **N3-11a and every N-, P- and NC- tile** (added in `847e133f`, 2023-01-18) are named like a
  published tiling catalogue's ids, and their source is not stated. They are not ported until
  upstream names the source and its licence (finding 3).
- Ported tiles stay at `curvyo-inkstitch-core/tiles/<id>/tile.svg` and `tile.json`, embedded with
  `include_str!`; a test reads every embedded tile.

**EM24. E8, fabric records** (criteria 94 to 104; rules L1 to L5).
- **Record:** `materials/<uuid>.json`, `kind = "embroidery"`, first `format_version` **7** (one
  above the cutter material's 6 in `materials/` when it is introduced, ADR 0097 §4), at most 64 KiB.
- **Body:** `{ fill_density_mm, satin_density_mm, pull_comp_mm, fill_underlay, satin_underlay: {
  centre_walk, contour, zigzag }, stabiliser, topping }`, with `stabiliser` `none`, `tear_away`,
  `cut_away` or `wash_away`.
- **Built-ins:** six, in code with fixed ids (`woven-cotton`, ...), never written (ADR 0038 §4).
- **Modules:** `fabric.rs` (model, ranges), `fabric_builtins.rs`, `fabric_file.rs` (read, write,
  `merge_fabric_record` through library-core `merge_record`), `fabric_apply.rs`. The last is the
  pure resolution (kind, own settings, overrides, fabric values) to the effective settings, with
  criterion 98's table.
- **Page:** the register `x.curvyo.embroidery.fabric` `{ id, name, modified, values }` (the values
  last seen). An operation's `op_settings` gain `fabric_overrides`, the keys typed while a fabric
  applies.
- **Use fabric** writes only the page register. Typing writes the field and adds the key; Reset to
  fabric clears the keys. Own fields are never rewritten by a fabric, so "No fabric" shows them
  again (finding 6).
- **Refresh:** the values last seen follow the library at a fabric edit and at a save, as the
  laser's `session/materials/refresh.rs` (ADR 0054 §3).

**EM25. Stored shapes and bumps** (S1; numbers in build order, fixed at the final PR, 81 today).
- **E5, 82:** `satin_column` and its settings (criterion 67).
- **E6, 83:** `contour`, and on Tatami and Contour `expand_mm` and the underlay fields; on Tatami
  also `staggers` and `end_row_spacing_mm` (criterion 79).
- **E7, 84:** `guided`, `meander`, `circular` and `gradient`, the underlay fields on the first
  three, and `centres.<key>` (criterion 92).
- **E8, 86:** the fabric register and `fabric_overrides` (criterion 103). P5 takes 85 between E7
  and E8.
- Missing keys read as the defaults that sew as built (criteria 66, 78, 91, 102). The record
  formats count per kind (ADR 0097 §4).

**EM26. Cache keys** (EM11 extended).
- **E5:** the subpath structure (rails and rungs are the outlines) and the width profile.
- **E6:** the new fields.
- **E7:** the resolved guide's flattened polyline (Guided), the own or centroid centre
  (Circular), and From, To and `n` (Gradient).
- **E8:** the cache compares the **effective** settings after `fabric_apply`. A fabric edit then
  regenerates exactly the items whose effective values change.

**EM27. Budgets** (release, thread CPU time).
- **Criterion 68:** both 16 ms confirmed (1 m rails at 0.4 mm are about 5,000 top points plus the
  underlays).
- **Criterion 80:** as written, with its condition. The first task also times a 100 mm circle,
  because round joins add nodes ring after ring.
- **Criterion 93, Guided, Circular and Gradient 25 ms:** confirmed on one condition. The first
  task times a 100 x 100 mm Guided Copy (about 400 clipped arc copies) together with the Meander.
- **Criterion 93, Meander 50 ms:** as written, with the 40 ms condition.
- **Criterion 93, the centre drag:** see finding 4.
- **Criterion 104:** (a) confirmed. (b) confirmed at the built-in densities: at 0.40 mm a
  100 x 100 mm Tatami has about 250 rows, not 400, so 20 items with underlay take about 380 ms.
  They are built at once (EM12 (c)); if a fabric's numbers miss it, the ADR 0069 §12 work units
  apply.

**Central files.**
- **E5:** `curvyo-inkstitch-core/src/satin_column/rails.rs`, `underlay.rs` and `NOTICE.md`;
  `curvyo-embroidery-core/src/satin_rails.rs`, `operation_settings/satin.rs` and `item_runs.rs`;
  `curvyo-editor-wasm/src/session/embroidery/effect.rs`.
- **E6:** `curvyo-inkstitch-core/src/contour_fill.rs`, `offset.rs`, `tatami_fill/grating.rs` and
  `fill_underlay.rs`; `curvyo-embroidery-core/src/operation_settings/fill.rs`.
- **E7:** `curvyo-inkstitch-core/src/meander_fill.rs`, `tiles.rs`, `graph.rs` and
  `guided_fill.rs`; `curvyo-embroidery-core/src/gradient.rs` and `guide_lines.rs`;
  `curvyo-document-core/src/own_item_registers.rs`.
- **E8:** `curvyo-embroidery-core/src/fabric_file.rs` and `fabric_apply.rs`;
  `curvyo-editor-wasm/src/session/library_sync_kinds.rs` (L2).

**Findings for the PO.**
1. **Criterion 85:** a pair at From 50 / To 50 has identical settings and sews the same rows;
   no rule per operation can make it complementary. Every other pair is exact (EM22). Proposal:
   state the exception.
2. **Criteria 82 and 84:** "joined as upstream" reads "joined as the built Tatami" (jumps); the
   travel graph is slice 9.
3. **Criterion 83:** the tiles are **hexagon** (the default) and **diamond-square**. N3-11a
   waits for its source (EM23).
4. **Criterion 93:** a centre drag regenerates the item on every pointer move (OV4). 16 ms holds
   up to about 50 x 50 mm at 0.25 mm; a 100 x 100 mm item moves at its 25 ms.
5. **Criterion 101:** "a build before this slice skips it as newer" holds only for builds before
   G3. A build since G3 skips it silently as another family's record (L4).
6. **Criterion 97:** "No fabric" brings back each operation's own values from before the fabric.
7. **Criterion 83:** Seed repeats in Curvyo, but not Ink/Stitch's path for the same seed.
8. **Criterion 85:** From and To are whole percent; the field rounds on commit, half to even
   (EM22; for the UX notes).
9. **Criterion 74:** Expand and the underlay Inset are applied in embroidery-core through
   geometry-core (EM20), so they have no `NOTICE.md` row. The underlay stitching and the contour
   rings are in the port.

## Note 2026-11-30: slices 9 to 11, stitch order and direction, formats 1 and 2 (Frage 423 A, 424 A)

Architect, 2026-11-30, for criteria 105 to 133. S1 to S4 (`specs/0159-cutting-plotter/adrs.md`)
hold. Everything is a **(Proposal)** unless it quotes a criterion.

**EM28. Start point and direction: `0139`'s model, moved down** (criteria 105 to 107; the S3
pattern, ADR 0097 decision 2).
- **The move:** the codec in `curvyo-laser-core/src/cut_entry_records.rs` (`Direction`, the
  outline entry, `Entries`, `read_entries`) moves to `curvyo-document-core/src/own_entries.rs`,
  beside `PathFraction` (`own_tabs.rs`). Laser-core re-exports it and keeps `LeafPath` and its own
  rule. This is a `refactorer` commit, with every laser golden byte-identical.
- **The entry** becomes `{ start?, direction? }`, at least one of them.
  - **Laser:** its rule is unchanged (a start on a closed outline, a direction on an open one, both
    together is damage, as today).
  - **Embroidery:** it allows both on a closed line, because Reversed and a start point combine
    (criterion 106).
- **Automatic** stays the absence of a record, as `0139` (finding 1).
- **Applied in `curvyo-embroidery-core/src/item_direction.rs`** (new), before the port gets the
  line. A closed ring is rotated to its start through geometry-core `MeasuredPolyline` (S2). A
  reversed line is reversed; on a Satin column both rails are.
- **Editor:** `session/operations/start_markers.rs` serves embroidery pages too and takes the
  document-core types. The editor may depend on both families (S3).

**EM29. Fill Start and End** (criterion 108).
- **Register:** `fill_ends.<key>` `{ start?: { u, v }, end?: { u, v } }` on the operation node,
  codec `curvyo-document-core/src/own_fill_ends.rs`. It shares the `{ u, v }` reader with
  `own_centres.rs`, which moves into `own_item_registers.rs` (two users). The prefix joins
  `RECORD_PREFIXES`, so a deleted item takes its record with it (criterion 116).
- **Travel on:** the ported `find_stitch_path(start, end)` (EM31) honours both.
- **Travel off:** own code in `curvyo-embroidery-core/src/fill_ends.rs` picks the row order and the
  first row's direction that put the first needle point nearest Start and the last nearest End
  (finding 3). Contour and Circular take Start only.

**EM30. Order, trims and ties** (criteria 109, 111), own code in embroidery-core.
- **`stitch_order.rs`** (new):
  - **Nearest:** geometry-core `path_order`, as built.
  - **Drawing order:** the layer order, bottom first.
  - **Right to left and Left to right:** by the bounding box's right or left edge, ties top first.
  - **Automatic start and end** for those two: each item's rightmost and leftmost points. A set
    marker or Direction wins.
- **`plan.rs`** (314 lines): the trim rule reads the page's Trim over and each operation's Trim
  after; `item_runs.rs` reads Ties. At the defaults both give the built output (criterion 115).

**EM31. Travel** (criteria 110, 112). **Superseded 2026-11-30 in its port path, modules, `graph.rs` and
shapely bullets by EM39 to EM43** (upstream is `lib/stitches/tatami_fill.py`; the planner goes to
`tatami_fill/`; the travel graph is a new `multigraph.rs`, `graph.rs` is unchanged).
- **Port:** `curvyo-inkstitch-core/src/auto_fill/`, with headers and `NOTICE.md` rows, takes
  upstream's fill stitch graph, travel graph, stitch path and travel (`build_fill_stitch_graph`,
  `build_travel_graph`, `find_stitch_path`, `travel`, `path_to_stitches` and their helpers).
  - **Upstream path:** as I read upstream, these live in `lib/stitches/auto_fill.py`, not
    `fill.py`. The plan's first task confirms the paths at `42e771e9` (finding 2).
  - **Tatami:** with Travel on it runs this planner. With Travel off it stays the ported
    `legacy_fill` with `pull_runs` and jumps, which is the guard.
  - **Guided and Circular** sections are joined by the same travel (EM21).
- **`graph.rs`** gains a weighted shortest path, for networkx `shortest_path(weight=...)`, and the
  other networkx calls the port makes. If `graph.rs` would pass 500 lines, ADR 0097 §12's condition
  for `petgraph` is met, and the lead brings the line count to the architect first.
- **The shapely calls** of the travel code (buffer, within, nearest points) become own code beside
  `line.rs` and `offset.rs` (EM18).

**EM32. What E9 stores** (criterion 116; S1).
- **Operation:** `op_settings` gain `order`, `travel`, `trim_after` and `ties`. A stored operation
  without `travel` reads off, and new fill operations write on.
- **Item registers:** `entry.<key>` (EM28) and `fill_ends.<key>` (EM29).
- **Page:** the register `x.curvyo.embroidery.trim_over_mm`.
- **Bump: 89**, after C6's 88, fixed at the final PR. No record change.

**EM33. Cache** (EM11). **Amended 2026-11-30 (EM43): Ties and Direction are in the item key too.** The item key gains its `entry.<key>` and `fill_ends.<key>` records,
`travel` and `order`; Right to left and Left to right move the automatic start. Trim over, Trim
after and Ties act when the plan is assembled and stay out of the item key.

**EM34. Budgets E9** (criterion 117, release, thread CPU time).
- **Order of 1,000 items: confirmed.** It is a sort, or the `path_order` grid.
- **Tatami with Travel on: as written, with its 20 ms condition.**
- **The marker drag: 16 ms confirmed with Travel off.** With Travel on, the first task's travel
  measurement decides. The drag regenerates the item on every pointer move (EM27, finding 4).
- **The frame without an edit:** as criterion 33 (a).

**EM35. E10 and E11: one writer per format, one exhaustive match, no trait** (criteria 118 to
123, 128 to 131).
- **`OutputFormat`** gains `Jef`, `Exp` and `Pes` (E10), then `Vp3`, `Xxx` and `U01` (E11).
  `key`, `label` and `extension` are exhaustive matches.
- **`job_file.rs`** (new): `write_job(format, plan, header) -> Vec<u8>`, one match. A trait would
  add nothing: each format is one function from the same stitch list.
- **`stitch_steps.rs`** (new): the plan's absolute tenths become the records of a format. Deltas
  are taken of rounded absolutes (EM3), and a step over the format's limit is split into jumps.
  DST moves onto it in the first commit, with its goldens byte-identical (criterion 125).
- **Modules**, each under 500 lines:
  - E10: `jef_write.rs` with `jef_hoops.rs`, `exp_write.rs`, `pes_write.rs` (the PES v1 head),
    `pec_write.rs` (the PEC block and label) and `pec_thumbnail.rs`;
  - E10: `thread_charts.rs` (Janome's chart and the 64 PEC colours, data) and `thread_match.rs`;
  - E11: `vp3_write.rs`, `xxx_write.rs` and `u01_write.rs`.
- **Colour match** (criterion 120): sRGB to CIELAB (D65) is own code. The transfer is a 256-entry
  table, and the cube root is computed by Newton steps with `+ - * /`, so wasm and native pick the
  same index, as `offset.rs`.
- **pyembroidery:** one pin for every writer, the DST's commit `c16d1b46` in `NOTICE.md` (finding
  4). Each transliterated function or table carries the MIT notice in its file and a row in
  `NOTICE.md` (EM4). PES is written as pyembroidery's writer writes version 1 at that pin, and
  `plan.md` records the mode.
- **Readers** (criterion 123): `curvyo-embroidery-core/tests/readers/`, test code transliterated
  from pyembroidery's readers, with the MIT header and `NOTICE.md` rows. Slice 12 moves them into
  `src/` as importers. The DST reader stays where it is.
- **wasm:** one PES golden joins the wasm comparison (ADR 0097 §10). It runs the colour match and
  the thumbnails.

**EM36. The Licences view's data** (criterion 124; amends EM8).
- **Compiled in:**
  - `curvyo-inkstitch-core` exports `NOTICE` and `LICENSE_TEXT` (`include_str!` of its own
    `NOTICE.md` and `LICENSE`);
  - `curvyo-embroidery-core` exports `NOTICE`, whose file holds pyembroidery's MIT text;
  - `curvyo-editor-wasm/src/licences.rs` (new) includes Curvyo's root `LICENSE` and assembles
    `[{ name, spdx, notice, licence_text }]` as one JSON string for the front end.
- **No parsing:** the front end shows the texts as given; there is no Markdown parser in Rust.
- **Drift:** the files are included whole, so every row is in the list by construction. The test
  of criterion 124 still checks each `NOTICE.md` table row's upstream path in the list, which
  guards against a later summary.
- **Size:** about 80 KB of text in the wasm bundle, reported and not blocked (no budget is set).
- **Rejected: Vite `?raw` imports.** The front end would reach into crate directories, and the
  drift test would be TypeScript. A fetch is out by the criterion (offline).

**EM37. What E10 and E11 store** (criteria 126, 132).
- **Profile copy:** `output_format`. Bumps: **E10 91** and **E11 94**, fixed at the final PR.
- **Embroidery profile record formats 11 (E10) and 12 (E11) confirmed.** Always written, as PL17.
- **Damage:** an unknown format reads as DST with a notice.

**EM38. Budgets E10 and E11** (criteria 127, 133): confirmed. Each writer is one pass over the
20,000 stitches, and the PEC thumbnails are nine 48 x 38 rasters with one line per stitch.

**Central files.**
- **E9:**
  - `curvyo-document-core/src/own_entries.rs` and `own_fill_ends.rs`;
  - `curvyo-embroidery-core/src/stitch_order.rs`, `item_direction.rs`, `fill_ends.rs` and
    `plan.rs`;
  - **Superseded 2026-11-30 (EM42):** `curvyo-inkstitch-core/src/tatami_fill/` (`fill_graph.rs`,
    `travel_graph.rs`, `stitch_path.rs`), `multigraph.rs`, `clamp_path.rs` and `NOTICE.md` (was
    `auto_fill/`, `graph.rs` and `NOTICE.md`);
  - `curvyo-editor-wasm/src/session/operations/start_markers.rs`.
- **E10:**
  - `curvyo-embroidery-core/src/job_file.rs`, `stitch_steps.rs`, `jef_write.rs`, `pes_write.rs`,
    `pec_write.rs`, `thread_match.rs`, `profile_file.rs` and `NOTICE.md`;
  - `curvyo-editor-wasm/src/licences.rs`.
- **E11:** `curvyo-embroidery-core/src/vp3_write.rs`, `xxx_write.rs`, `u01_write.rs` and
  `profile_file.rs`.

**Findings for the PO.**
1. **Criterion 116:** Automatic is stored as no record, as in `0139` criterion 22, so the value
   `automatic` is never written.
2. **Superseded 2026-11-30 (plan P1, EM39):** upstream is `lib/stitches/tatami_fill.py`; criterion 112
   corrected. **Was:** **Criterion 112:** the travel graph is in upstream `lib/stitches/auto_fill.py`, as I read it.
   The plan confirms this at the pin and corrects the path.
3. **Superseded 2026-11-30 (EM40):** Travel off meets Start and ends on the far edge of the rows.
   **Was:** **Criterion 108:** with Travel off, End is met for an area sewn in one section. An area that
   splits into sections ends where its last section ends nearest End.
4. **Criteria 118 and 123:** "a pinned release" reads "the pinned commit `c16d1b46`", DST's pin
   in `NOTICE.md`.

## Note 2026-11-30 (2): E9 travel, the port of `tatami_fill.py`

Architect, 2026-11-30, for criteria 108, 110 to 112 and 117 (plan P1, P2, P9). Read at
`42e771e9`: `lib/stitches/tatami_fill.py` (953 lines), `lib/utils/clamp_path.py`,
`lib/utils/smoothing.py`, the travel joins of `guided_fill.py` and `circular_fill.py`, and
`fill_stitch.py` `do_tatami_fill`. Amends EM1, EM21 and EM31 to EM34. Everything is a
**(Proposal)** unless it quotes a criterion.

**EM39. No `petgraph`; a second own graph module** (amends EM1, EM31 and ADR 0097 §12's note).
- **Licence note (2026-11-30):** `multigraph/search.rs` and `eulerize.rs` are partly derived from
  networkx 3.4.2 (BSD-3-Clause, compatible with GPL-3.0-or-later); both carry its notice, and
  `curvyo-inkstitch-core/NOTICE.md` has their rows and the full text.
- **Licence passes, but it does not decide.** `cargo info petgraph`: 0.8.3, MIT OR Apache-2.0
  (on `deny.toml`'s list); not in the lock file. Its wasm32 build and maintenance were not checked
  further, because it loses on function.
- **What upstream needs and petgraph lacks:**
  - `networkx.eulerize`: a minimum-weight perfect matching on the odd nodes. petgraph has only
    `maximum_matching` and `greedy_matching`, both unweighted.
  - A `MultiGraph` with **keyed** parallel edges (`segment`, `outline`, `extra`, `travel`,
    `initial`, `segment-<n>`), each with its own data (`underpath_edges`, `geometry`, `weight`),
    removed by key.
  - Adjacency in networkx order: neighbours in insertion order, then keys in insertion order.
    `pick_edge` and the Hierholzer walk take the first edge, so this order is the stitch path.
    petgraph's `Graph` prepends each new edge to a node's list (`graph_impl/mod.rs`
    `add_edge`, checked in 0.8.3), so it iterates newest first.
  - The weighted `shortest_path(source, target, weight=...)`. Upstream pins no networkx version;
    in networkx 3.x this is a bidirectional Dijkstra, and the unweighted one in `eulerize` a
    bidirectional breadth-first search (as I read networkx 3.x; it is not installed here, so the
    implementer confirms it in networkx's `generic.py`). petgraph has neither; its `dijkstra`
    returns no path.
- So petgraph would hold the nodes and one search, and the port would still write the keys, the
  order, eulerize and the walk. **Rejected.** ADR 0097 §12's condition ("own graph code outgrows
  one module") is met in letter: the travel graph is a networkx `MultiGraph`, the meander's
  `graph.rs` is a networkx `Graph` (simple, integer nodes), and they stay two modules.
- **Own modules:**
  - `multigraph.rs`: nodes keyed by their exact coordinates (the bits of both `f64`, -0.0 read as 0.0, as
    networkx's float tuples, in a `BTreeMap` for lookup) with `outline` and `projection`; keyed
    edges with data; degree, `has_edge`, remove by key, connected components, `is_eulerian`;
    the two searches as above, with networkx's tie order (a missing `weight` counts 1). No `HashMap` iteration, so
    native and wasm walk the same path.
  - `eulerize.rs`: networkx `eulerize` (odd nodes, hop-count shortest paths, then the matching).
    The matching is exact by a bitmask search up to 16 odd nodes (least total hops, ties by node
    order) and nearest pairs first beyond, as the meander's `k_edge_augmentation`. By
    construction odd nodes are rare: one per outline with an odd node count, and pairs of those.
  - `graph.rs` is unchanged.

**EM40. Fill Start and End** (criterion 108; amends EM29, finding 3).
- **Travel on, as upstream:** `insert_node` puts the projections of Start and End onto the
  outline as nodes. The fill begins at the travel graph's node nearest Start and ends on the
  outline node nearest End ("we have to end on the outline").
  - A marker **on the edge** is met within the Row spacing plus 0.1 mm.
  - A Start **inside the area** is met within the travel grid: about 1 mm, or 0.5 mm below
    700 mm² (EM41).
  - An End **inside the area** is met at the nearest point of the outline, not at the marker.
- **Travel off:** as built in P8: Start is met, and the fill ends on the far edge of its rows.
  An even row count ends on Start's side; End picks among the orders that meet Start. The test
  of criterion 108 is split accordingly (PO fix of the same day).

**EM41. Shapely and the rest of the library calls** (amends EM31; EM18's rule).
- **The port cannot use geometry-core** (EM1, ADR 0097 §2). `i_overlay` does not help here
  either: none of the calls below is a polygon boolean.
- **Mapping:**

  | Upstream call | Own code |
  |---|---|
  | `shape.boundary`, `which_outline`, `project`, `interpolate`, `LineString.distance` | `polygon.rs` rings, `line.rs` (`nearest`, `project`, `interpolate`) |
  | `segmentize` (10 px) | `line.rs` |
  | `symmetric_difference`, `difference` and `snap` of the travel gratings | `tatami_fill/travel_edges.rs`: the gratings split at their mutual crossings (`line.rs` `crossings`, `cut_multiple`). A crossing is computed once and both pieces end on that point; a vertical piece's end within 0.005 px of a diagonal node takes the node (GEOS `snap`) |
  | `STRtree` with `crosses`, and `distance` to the simplified outline | `segment_index.rs`: a uniform grid of segment boxes (2 mm cells, the travel grating spacing). Rows of Guided and Circular are curves, so no row-index lookup |
  | `boundary.simplify(0.5 mm)`, `set_precision` | `contour_fill::simplify` (moved to `polygon.rs` if a third user appears) |
  | `clamp_path_to_polygon` (shapely `difference`, `prep`, `buffer`, `nearest_points`) | `clamp_path.rs`, transliterated; the border piece by cutting the ring at the exit and entry projections and taking the shorter arc, instead of a difference with two 0.01 px squares |
  | `smooth_path` (numpy) | `smoothing.rs`, transliterated over `running_stitch`'s `stitch_curve_evenly` |
  | `stitch_row`, `intersect_region_with_grating`, `even_running_stitch` | the port's own, `pub(crate)` |

- **`clamp_path.rs` and `smoothing.rs` are new in E9.** EM21 named them, but E7 did not port them
  (the meander leaves smoothing and clamping out). Criterion 110's "none in the hole" rests on
  the clamp.
- **Units.** The port stays in mm. The travel weights are computed in **px**, as the meander's
  walk is: a boundary edge weighs `3 × length`, an interior edge `length / (distance + 0.1)`.
  The first is a length and the second a ratio, so in mm their mix would shift by 3.78 and the
  routes would change. The other px constants are converted at 25.4 / 96 mm and named:
  area < 10,000 px² (about 700 mm²) halves the gratings; gratings 2 mm and √2 mm (scale 1);
  boundary nodes every 1 px; `segmentize` 10 px; snap 0.005 px; smoothness 2.
- **Underpath** stays an internal flag, not a setting. Tatami, Guided and Circular pass on, as
  upstream's defaults. Gradient passes off, as upstream's `linear_gradient_fill.py` does: each
  operation of a pair sews only its share of the rows, so travel under the other operation's rows
  would show. The underpath-off branches (boundary nodes every 1 px, travel on the outline only,
  and `find_stitch_path`'s `compose` and shortest path when Start and End are on different
  outlines) are therefore ported too.
- **Left out** (each a `NOTICE.md` "Changes" entry): gap-fill rows (`fill_gaps`, `remove_loops`, `fill_gap`); skip
  last; random stitch length; pull compensation (Curvyo's Tatami has none); tags; the `fallback`
  outline run (no rows keeps the built behaviour). The travel running stitch takes the
  operation's Max stitch length (criterion 110) and upstream's 0.2 mm tolerance.
- **Scope of Travel.** One item polygon at a time, as upstream's `do_tatami_fill` per polygon.
  Disjoint parts of one item still join by the built rule. A disconnected fill graph, where
  upstream raises, is planned per component and joined the same way, as upstream's Guided does.
  With Travel on, the fill underlay is planned with travel too, and the top layer starts at the
  underlay's last stitch, as upstream. With Travel off both stay as built (criterion 115).
  Contour and Meander have no travel upstream, so Travel changes nothing for them (PO list).

**EM42. Modules** (each under 500 lines; amends EM31's `auto_fill/`, which names no upstream
file at the pin).
- **Under `curvyo-inkstitch-core/src/tatami_fill/`**, where upstream's callers import from:
  - `travel_fill.rs`: `tatami_fill` (the Travel-on entry) and Tatami's `path_to_stitches`;
  - `fill_graph.rs`: `PathEdge`, `which_outline`, `project`, `build_fill_stitch_graph`,
    `insert_node`, `tag_nodes_with_outline_and_projection`, `add_edges_between_outline_nodes` and
    `graph_make_valid`;
  - `travel_edges.rs`: `travel_grating`, `build_travel_edges` and the noding;
  - `travel_graph.rs`: `build_travel_graph`, `add_boundary_travel_nodes`,
    `weight_edges_by_length`, `get_segments` and `process_travel_edges`;
  - `stitch_path.rs`: `nearest_node`, `find_stitch_path`, `pick_edge`,
    `collapse_sequential_outline_edges` and `travel`.
  - `mod.rs` (269 lines) keeps the Travel-off fill and dispatches.
- **At the crate root** (shared replacements): `multigraph.rs`, `eulerize.rs`,
  `segment_index.rs`, `clamp_path.rs` and `smoothing.rs`.
- **Beside their fills:** `guided_fill.rs` and `circular_fill.rs` gain their own upstream
  `path_to_stitches` (about 40 lines each) and the component split; `fill_underlay.rs` calls the
  Travel-on entry when Travel is on.
- **Gradient** (own, EM22) passes its kept rows to the same planner when Travel is on, with
  underpath off (EM41).
- `plan.md` P9 and its "Later" line still say `auto_fill/`; the implementer updates them.

**EM43. Cache key and budgets** (amends EM33 and EM34).
- **Cache.** As built in P8, `item_stitches` takes the operation's sewing settings, so the item
  key holds Order, Travel, Ties and Direction together with the item's `entry.<key>` and
  `fill_ends.<key>` records. Trim over and Trim after act at assembly and stay out (EM33's rule
  for them holds).
- **Budget fixture (criterion 117's condition, plan P2):**
  - a 100 x 100 mm square with ten round holes of 8 mm diameter, as 64-gons, centred at
    x = 15, 32.5, 50, 67.5 and 85 mm on y = 30 and 70 mm;
  - Tatami at the defaults: angle 0, Row spacing 0.25 mm, Max stitch 3 mm, Staggers 4, no
    underlay;
  - release, thread CPU time, the port's Travel-on entry alone, median of 20 runs.
- **Where the time goes:**
  - `process_travel_edges`: about 10,000 travel edges, each queried for crossing rows and for its
    distance to the outline;
  - one Dijkstra per travel, over the whole travel graph.
- **Levers that keep the output,** in this order, without asking:
  - the segment index for both queries;
  - a binary heap in the bidirectional search (the search itself is upstream's, EM39);
  - reused buffers.
- **Levers that change the output** need the architect: A* (other ties), coarser gratings, cached
  paths. If the fixture still takes over 20 ms, the lead brings the numbers, as criterion 117 says.
- The 25 ms (regenerate and draw) and the 16 ms marker drag with Travel on stand as EM34 has
  them, decided by that measurement. Order of 1,000 items and the idle frame are unchanged.

**Central files (E9, amends the list above).** `curvyo-inkstitch-core/src/tatami_fill/fill_graph.rs`,
`travel_graph.rs` and `stitch_path.rs`; `multigraph.rs`, `eulerize.rs` and `clamp_path.rs`;
`NOTICE.md`.

**For the PO (applied 2026-11-30).**
1. **Criterion 108:** with Travel off, Start is met and the fill ends on the far edge of its rows;
   the test is split into Travel off and Travel on (EM40).
2. **Criterion 111:** Ties off removes **eight** needle points per block (four in, four off).
3. **Criterion 112:** upstream is `lib/stitches/tatami_fill.py`, plus `lib/utils/clamp_path.py`,
   `lib/utils/smoothing.py` and the travel joins of `guided_fill.py`, `circular_fill.py` and
   `linear_gradient_fill.py`.
4. **Criterion 108, markers inside the area, Travel on (applied):** an End inside the area is met
   at the nearest outline point, and a Start inside within the travel grid, as upstream (EM40).
5. **Criterion 110 (open, for the PO and UX):** every fill has the Travel switch, but Contour and
   Meander sew one path and have no travel upstream, so the switch changes nothing there. Proposal:
   hide it for those two kinds. Default: shown and without effect.

## Note 2026-12-01: slices 12 to 14, reading files, patterns and lettering (Fragen 432 A, 498 C, 422 C; 503 and 505 open, default A)

Architect, 2026-12-01, for criteria 134 to 169. Bumps: `specs/0159-cutting-plotter/adrs.md` S6
(E12 none, E13 **96**, E14 **97**). Upstream was read at the pins: Ink/Stitch `42e771e9`
(`lib/patterns.py`, `lib/stitches/cross_stitch.py`, `cross_stitch_half.py`, `tartan_fill.py`,
`lib/tartan/`, `lib/lettering/`, `lib/elements/fill_stitch.py`) and its font submodule
`inkstitch/embroidery-fonts` at `084eac03`. Everything is a **(Proposal)** unless it quotes a
criterion, an ADR or a customer answer.

**EM44. The readers become product code** (criteria 134, 141, 143).
- **Module:** `curvyo-embroidery-core/src/read/`. `mod.rs` holds `ImportFormat` (from the
  extension) and `read(format, &[u8]) -> EmbroideryRead`. One file per format: `dst.rs` (moved
  from `src/dst_read.rs`), `jef.rs`, `exp.rs`, `pec.rs`, `pes.rs`, `vp3.rs`, `xxx.rs` and
  `u01.rs`, moved from `tests/readers/`.
- **Grammars:** each reader is extended to the full grammar as pyembroidery reads it at
  `c16d1b46`. Each file keeps its `AGPL-3.0-or-later AND MIT` header and gets its `NOTICE.md` row.
- **Output:** `EmbroideryRead { stitches, threads: Vec<{ rgb: Option, name: Option }>, truncated }`
  in the stitch model of slice 1. A reader returns what it read before damage and sets
  `truncated`, so criterion 139's rule is decided in one place, the importer.
- **Tests:** the writers' golden tests read back through these readers, and `tests/readers/`
  goes. No new dependency.

**EM45. Import into the document** (criteria 135 to 139).
- **Module:** `curvyo-editor-wasm/src/session/embroidery/import.rs`. It cuts the stitch list into
  runs: a jump, a trim or a colour change ends a run, and consecutive jumps are one travel. It
  then builds the layer, the groups per colour block and the open paths with corner nodes, and on
  an embroidery page the Manual operations, all in one history batch, "Import embroidery".
- **Placement:** uses the inverse of the writer's page-to-file mapping. Both directions become one
  function pair in `curvyo-embroidery-core/src/file_frame.rs`, tested as inverses, so the file
  origin lands on the work-area centre with no second formula.
- **Every needle point is kept as a node, repeats included.** The plan's first test checks that
  the Manual stitch sews a repeated node. If it merges repeats, that is a finding for the
  architect, not a silent change.
- **Colours:** the DST, EXP and U01 blocks take the eight colours of `ux-notes.md`. JEF and PES
  indices are mapped through `thread_charts.rs`, the tables the writers use.

**EM46. Byte-identical re-export** (criterion 140). It holds because every writer field comes from
something the import sets or the stitches themselves:
- **DST and PES label:** the page name (`job_file.rs`).
- **Derived from the stitches:** the JEF hoop code (`jef_hoops.rs`, from the extents) and the PEC
  thumbnail.
- **Jumps and trims:** the Trim over rule that made the golden.
- **JEF and PES:** RGB maps back to the same index only if the tables' RGB values are distinct. A
  test asserts that for both tables.
- **VP3:** writes each block's operation name as its thread name, so a VP3 block's Manual
  operation must take the file's thread name (finding 1).
- **Units:** tenths of a millimetre go to millimetres and back exactly, since the work-area centre
  is a whole tenth.

**EM47. Budgets E12** (criterion 145): confirmed. The import is one batch command, not one command
per path. The Manual stitches are the nodes, cached per item as criterion 33 (b).

**EM48. Pattern stitch** (criteria 147, 148). The bent repeat along the line is **Curvyo's own
code**: upstream's `_apply_stroke_patterns` adds points where a pattern crosses a stroke, which is
something else.
- **Where:** `curvyo-embroidery-core/src/pattern_stitch.rs`. It maps each motif point to the line
  point at its arc length plus its offset along that point's normal. The result goes to the port's
  `running_stitch` at Stitch length.
- **Motif:** the motif item's outline, flattened at slice 1's tolerance, in page coordinates.
- **No upstream code,** so no GPL header (ADR 0097 §7).

**EM49. Fill pattern** (criterion 149).
- **Amended 2026-12-02 (as built):** the port is `_apply_stroke_patterns` (the function that adds
  points where a pattern crosses a row). The setting
  is stored under `fill_pattern`, because `pattern` is Meander's key (criterion 156).
- **Add:** a port of `lib/patterns.py` (`_apply_stroke_patterns`, `_get_pattern_points`) into
  `curvyo-inkstitch-core/src/patterns.rs`, with a `NOTICE.md` row.
- **Ours,** in `curvyo-embroidery-core/src/fill_pattern.rs`: the tiling of the motif across the
  area at Spacing X and Y (upstream places one pattern element, untiled) and the **Shift** mode.
  The tiled motif lines go to the port's Add, or to Shift.
- **When:** the pattern is applied to a fill's stitches before its ties.
- **Speed:** each row tests only the motif copies whose bounding box it crosses.

**EM50. Cross stitch** (criterion 150; Frage 503 A).
- **Port:** `lib/stitches/cross_stitch.py`, `cross_stitch_half.py` and the cross geometry they
  import, go into `curvyo-inkstitch-core/src/cross_stitch/`. The plan confirms the path of the cross
  geometry module at the pin. Graph code reuses the port's `multigraph.rs` and `eulerize.rs`
  (EM39), so no `petgraph`.
- **Mapping:** Full X is `simple_cross`, Half is `half_cross`, Upright is `upright_cross`; the
  flipped and double crosses are not offered. Coverage is `fill_coverage`. The grid at the page
  origin is `canvas_grid_origin` on. Repeats is upstream's thread count.
- **Order:** upstream sews each connected region as Eulerian cycles over the cross edges, so
  travel runs under the arms, not row by row. Criterion 150's hand order is not upstream's
  (finding 3).
- **Amended 2026-12-02 (as built):** upstream's cycles pass through the cell centres, so needle
  points are on grid corners or cell centres. Travel is hidden on Cross stitch and on Tartan; a
  convex tartan stripe part is sewn back and forth.
- **Coverage:** computed per row strip (the area clipped to the strip once, then cut per cell),
  not one boolean per cell.

**EM51. Tartan, and one operation sewing several colours** (criterion 151; Frage 503 A).
- **Port:** `lib/stitches/tartan_fill.py` without herringbone, and the sett parts of `lib/tartan/`
  (stripes, symmetric reflection), into `curvyo-inkstitch-core/src/tartan/`.
- **Settings:** criterion 151's are Curvyo's, mapped onto upstream's. Angle 0 maps to upstream's
  angle (default −45). Row spacing gives rows per thread. Widths are in mm, not thread counts. The
  plan records the mapping (finding 4).
- **Plan:** `plan::Block` already carries its own `thread`. Tartan emits one block per sett
  colour, all with the same `operation`.
- **Central files:** everything that equates an operation with a colour reads the block's thread
  instead:
  - the colour change in the sewing order (`sewing_order.rs`, `emit.rs`);
  - `job_file.rs` `block_threads` and `block_names` (VP3 names "<operation> <n>");
  - `summary.rs`;
  - `thread_match.rs` and the JEF, PES and VP3 colour tables (`thread_charts.rs`);
  - the Operations and Toolpath views in `curvyo-editor-wasm/src/session/embroidery/`.
- **Guard:** every operation of the earlier kinds keeps one block colour, so its goldens are
  unchanged (criterion 155).

**EM52. The motif reference** (criteria 147, 149, 156).
- **Stored:** the operation stores the motif item's document node id and resolves it each build.
- **Missing item:** an id that names no item reads as "no motif": deleted, pasted into another
  document, or damaged. An Undo of the delete brings the motif back with no extra state.
- **No delete hook:** document-core does not repair a family's registers (ADR 0033 §4), so there
  is none (finding 6). The stale id is removed at the operation's next settings edit.
- **Not sewn:** the motif item is never sewn by its own operation, even when the assignment rule
  would include it.

**EM53. What E13 stores, and budgets** (criteria 156, 157).
- **Bump 96.** The kinds and settings are option keys as `operation_settings/` stores them, with
  the names of criterion 156.
- **The sett is one parameter:** one atomic JSON register value, as `x.curvyo.cnc.tools` holds its
  list (ADR 0033 §1). An empty sett reads as default with a notice.
- **Budgets:** Pattern stitch, Tatami with pattern and Tartan are confirmed. The Cross stitch at
  Cell 2 mm is confirmed at **25 ms**, not 16 (2,500 cells with Eulerian cycles; finding 7).

**EM54. Lettering order and joins** (criteria 158, 160, 167). The code is ours, in
`curvyo-embroidery-core/src/lettering.rs`.
- **Order:** a text item's glyph clusters in the text engine's layout order, each cluster one
  letter and one block. (Corrected 2026-12-02, EM62: the layout has no right-to-left runs.)
- **Joins:** each letter starts at its nearest point (a fill's Start of criterion 108). The join
  is a jump or a trim by Trim over. Order treats the text as one item.
- **Prerequisite:** the plan checks that the layout hands out outlines grouped by cluster. If not,
  that is the first task, in text-core.
- **Re-cut:** goldens holding text are re-cut in one commit with the set comparison of criterion
  167.

**EM55. Satin column on TrueType text** (criterion 159). Own code in
`curvyo-embroidery-core/src/glyph_satin.rs`.
- **Columns:** each glyph's centre lines and widths from `0117` (with `0110`'s width profile), one
  Satin column per branch through the port's `satin_column`.
- **Max width:** clamps the width and raises the warn line.
- **Cache:** per face hash, glyph id, size and the operation's sewing settings.

**EM56. Ink/Stitch fonts** (criteria 161 to 165, 168; Frage 505 A; ADR 0097 §7: data, never the
crate).
- **Format:** a folder with `font.json`, glyph SVGs (`ltr.svg`, and `rtl.svg` and others where
  present) and `LICENSE`.
- **Reading** is our own code in `curvyo-text-core/src/stitch_font/`, a font kind beside OpenType.
  The text engine's existing enums each get a third variant, `FaceKind::Stitch` and
  `Source::Stitch`, with exhaustive matches, no trait (corrected 2026-12-02, EM60).
  - **At add:** it reads `font.json` (`serde_json`, already in the tree, new to text-core) and
    indexes each `GlyphLayer-<char>` group of the SVG by byte range, without parsing it.
  - **On first use of a glyph:** it parses that glyph with `roxmltree` and svg-core's path and
    transform readers into ordered elements. Each element is its geometry in mm, its `inkstitch:*`
    attributes as a string map, and its commands (start and end markers).
  - **Layout:** from `font.json`: advances, kerning, leading, size range and letter case. The
    right-to-left variant is not read while the text engine has no bidi (EM62).
  - **Shapes** for other pages (criterion 162), from the same elements: a satin is the area
    between its rails, a fill its area, a run its stroke.
- **Sewing** (criterion 163) is in `curvyo-embroidery-core/src/stitch_font_sew.rs`. Each element's
  attributes are mapped to the settings of our kinds (satin column, tatami fill, running stitch),
  and the existing generators run. An attribute we do not support takes our default; the plan
  lists them (finding 9).
- **Port:** only upstream's lettering algorithms go into `curvyo-inkstitch-core/src/lettering/`,
  with `NOTICE.md` rows: the letter joins at the font's marked points, and the glyph element
  order. The plan names the functions at the pin.
- **Library:** a font the maker adds is one font library entry of kind `inkstitch` whose file is a
  zip of its folder (`font_archive.rs` reads zips). It syncs as fonts do. How the kind is stored
  and how a build before E14 skips it: EM59 (2026-12-02).
- **Not in the project.** A text stores its family and licence record id as any text does. The
  fonts are not shipped (Frage 507 B, default while open; a later A or C revises this). A missing user font falls back as `0075` says, with its
  notice. So criterion 168 takes no glyph data. The text's face kind is stored (EM60, 2026-12-02).
  - **Rejected: embedding the font in the project.** A font can be 21 MB, and a CC-BY-SA or GPL
    font embedded in a shared project is redistribution under ADR 0099's rule.
- **Starter set source:** the fonts are not in Ink/Stitch's tree. They are its submodule
  `inkstitch/embroidery-fonts`, which `42e771e9` pins at `084eac03` (140 folders; finding 8).
- **Starter set shipping:** as ADR 0020 §4, unmodified, each folder with a `font.toml`: family,
  the font's and the underlying font's SPDX ids, source path, repository and commit. The upstream
  repository becomes a git submodule at `084eac03` under `frontend/fonts-src/inkstitch/`, which is
  not served. The frontend build copies the folders listed in
  `frontend/public/fonts/inkstitch.toml` into the bundle.
  - **Rejected: committing the folders,** which adds about 265 MB to every clone's history.
  - **Rejected: downloading on first use,** a network use that needs the customer.
- **Size (only if Frage 507 is answered A or C):** by a preliminary pass, about 108 fonts pass ADR 0099's default rule, 265 MB of SVG
  uncompressed; the largest, `mai_en_fleur`, is 21 MB. Under 507 B nothing ships and the goldens use a small test font fixture in `tests/fixtures/` with a compatible licence; no submodule.
- **Lazy loading (only under 507 A or C):** the browser build fetches a font's files from its own origin only on first
  use, and the listing reads only `font.toml` and `font.json`.
- **Licence rule:** [ADR 0099](../../docs/adr/0099-font-licences-for-shipped-and-added-fonts.md)
  (`needs-customer`, Frage 506 proposed, default A).
  - The Licences view lists each starter font with its licence, author line and source.
  - `font.json`'s `font_license` is free text with upstream typos ("SCC-BY-SA 4.0", "Mublic
    Domain"). An alias table maps it to SPDX ids, in `curvyo-library-core/src/font_licence.rs`
    (moved there 2026-12-02, EM61).

**EM57. What E14 stores, and budgets** (criteria 168, 169).
- **Bump 97:** the Satin column's `max_width_mm` only.
- **Budgets:** confirmed.
  - Satin column, 50 ms: the centre lines of unchanged letters are cached (EM55).
  - Tatami: 25 ms.
  - Ink/Stitch font, 25 ms: the stitches per font, glyph and scale are cached, and only the new
    glyph is parsed.
  - Adding the largest font, 200 ms: an index scan with no glyph parse.

**Central files.**
- **E12:**
  - `curvyo-embroidery-core/src/read/` and `file_frame.rs`;
  - `curvyo-editor-wasm/src/session/embroidery/import.rs`;
  - the Import route in `curvyo-editor-wasm/src/wasm_embroidery.rs`.
- **E13:**
  - `curvyo-embroidery-core/src/{pattern_stitch,fill_pattern,plan,sewing_order,emit,job_file,summary}.rs`
    and `operation_settings/`;
  - `curvyo-inkstitch-core/src/{patterns.rs,cross_stitch/,tartan/}` and `NOTICE.md`.
- **E14:**
  - `curvyo-text-core/src/stitch_font/`;
  - `curvyo-embroidery-core/src/{lettering,glyph_satin,stitch_font_sew}.rs`;
  - `curvyo-inkstitch-core/src/lettering/`;
  - `curvyo-text-core/tests/included_fonts.rs` (ADR 0099's list);
  - `frontend/public/fonts/inkstitch.toml`;
  - `.gitmodules`.

**Findings for the PO.**
1. **Criterion 136:** on a VP3 block with a thread name, the Manual operation takes that name (as
   the group does), not "<file> n". Otherwise the VP3 re-export of criterion 140 differs, since VP3
   writes operation names as thread names.
2. **Criterion 140:** byte identity also needs distinct RGB values in the JEF and PEC tables (a
   test) and a Manual stitch that keeps repeated points (EM45).
3. **Criterion 150:** upstream does not sew cross stitch "row by row, hand order". It sews Eulerian
   cycles per connected region, with travel hidden under the arms. Recommendation: upstream's
   order. Drop the hand-order sentence.
4. **Criterion 151:** upstream's tartan defaults (angle −45, rows per thread, herringbone) differ.
   Curvyo's Angle 0 and Row spacing are mapped onto them, and herringbone is left out (add it to
   Out of scope).
5. **Criterion 147:** the bent repeat is Curvyo's own geometry, not upstream's stroke pattern, and
   it lives in embroidery-core. "Ink/Stitch's patterns" applies to the fill pattern's Add only.
6. **Criterion 156:** "deleting the motif item clears the motif in the same step" reads as "a motif
   id that names no item reads as no motif". Undo restores it.
7. **Criterion 157:** Cross stitch at Cell 2 mm within 25 ms, not 16.
8. **Criterion 161:**
   - "at the pinned commit `42e771e9`" reads "`inkstitch/embroidery-fonts` at `084eac03`, the
     submodule commit of `42e771e9`".
   - Which licences pass, and what Add font does with a folder whose licence is not on the list,
     is ADR 0099 and Frage 506.
9. **Criterion 163:** "as the font's digitiser made it" holds within the parameters the port
   supports. Others take our defaults, listed in `plan.md` and shown nowhere in the UI.

**EM58. First pass over the starter fonts** (input to the plan's per-font table, ADR 0099 rule 3).
`embroidery-fonts` `084eac03`: 140 folders. A keyword pass over `font.json` `font_license` and
`LICENSE` found 108 clean: OFL-1.1 94, CC-BY-SA-4.0 9, public domain 3,
CC-BY-SA-2.5 2. It flagged 32 more for a manual check. Out for certain: the NC and ND
fonts and `fold_inkstitch`. The others need reading, and some are likely clean (the `emilio_20`
family, `precious` under GPL-3.0). Folder (font licence): reason.

- `animals` (OFL-1.1): permission to Ink/Stitch
- `animaux` (OFL-1.1): permission to Ink/Stitch
- `aventurina` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying; underlying constraints
- `bluenesia_satin` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying
- `cherryforinkstitch` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying; underlying constraints
- `cherryforkaalleen` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying; underlying constraints
- `dejavufont` (CC-BY-SA-4.0): underlying constraints
- `dinomouse72` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying; underlying constraints
- `ellenika` (OFL-1.1): GPL mentioned
- `emilio_20` (CC-BY-SA-4.0): permission to Ink/Stitch
- `emilio_20_applique` (CC-BY-SA-4.0): permission to Ink/Stitch
- `emilio_20_bold` (CC-BY-SA-4.0): permission to Ink/Stitch
- `emilio_20_simple` (CC-BY-SA-4.0): permission to Ink/Stitch
- `emilio_20_simple_small` (CC-BY-SA-4.0): permission to Ink/Stitch
- `emilio_20_tartan` (CC-BY-SA-4.0): permission to Ink/Stitch
- `emilio_20_tricolore` (CC-BY-SA-4.0): permission to Ink/Stitch
- `flowery_crosses` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `flowery_multicolor` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `fold_inkstitch` (OFL-1.1): no LICENSE
- `handkerchief` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `infinipicto` (CC-BY-ND-4.0): ND; CC-BY-ND-4.0
- `ladies_present` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `learning_curve` (CC-BY-SA-4.0): permission to Ink/Stitch; underlying constraints
- `magic_crosses` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `milli_marif_bold` (OFL-1.1): permission to Ink/Stitch
- `monicha` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying; underlying constraints
- `nautical` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `nick_ainley` (CC-BY-SA-4.0): permission to Ink/Stitch; freeware underlying
- `precious` (OFL-1.1): permission to Ink/Stitch; GPL mentioned
- `priscilla` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0
- `tieralphabet` (OFL-1.1): permission to Ink/Stitch
- `very_crossy` (CC-BY-NC-SA-4.0): NC; CC-BY-NC-SA-4.0

## Note 2026-12-02: E14 Ink/Stitch fonts, the open questions of `plan.md` L6

Architect, 2026-12-02, against `story/machine-families-3` at `58d50fbb`. Answers items 2 and 3 of
the plan's "Open: Ink/Stitch fonts (L6)", fixes the order and corrects EM54 and EM56. Everything
is a **(Proposal)** unless it quotes a criterion, an ADR or a customer answer. No new ADR, crate
or dependency. The library list stays format 2 and the font library file format 2. The project
format is 97 if L6 lands in the PR that fixes 97, else the next free number (EM60).

**EM59. The library entry kind** (criteria 161, 165; plan L6 item 2).
- **What a build before E14 does (read in the code):** `read_entry` ignores registers it does not
  know, so it reads an Ink/Stitch entry as a font file.
  - Its host refuses to write the zip: `curvyo-storage-io/src/font_sync_files.rs`
    (`NotAFont`, `is_listable`) and `frontend/src/lib/browserSyncedFonts.ts` ("refused"); the page
    shows the existing "font-skipped" notice and lists nothing. The plan's "lists it as a font
    whose zip holds no face" does not happen.
  - It counts the zip in the 512 MiB budget (from the entry, always).
  - It carries the zip in its room snapshots only while the glue holds it in memory
    (`curvyo-editor-wasm/src/device_group_fonts.rs`: `referenced`, `wanted`). After a restart its
    host has no file to supply (`font_wants` asks only for hashes the host holds), so its next
    snapshot goes up without the zip and the relay prunes the zip's records (ADR 0062 decision 3).
    A device of E14 or later that holds the zip supplies it again from `stitch-fonts/` for its own
    next snapshot (its host reports those hashes in `font_host_hashes`). A device joining between
    the two gets the entry without bytes until then.
  - That is a skip without damage to the list or to any other entry, so no list format bump.
- **Decision:** a ninth register `<hash>.kind` in the `fonts` map, the string `"inkstitch"`.
  - Absent means a font file, as today. `font_set` writes it only for an Ink/Stitch entry, so
    every existing update golden stays byte-identical; `font_clear` deletes it.
  - The entry: `file_name` `<folder>.zip`, `folder` empty, `documents` empty (the zip carries
    `LICENSE`). The 16 MiB per file applies to the zip, the 512 MiB total is shared with font
    files; a larger zip gets the existing too-large notice.
- **Unknown kinds:** `FontEntry` gets `kind: FontEntryKind { File, InkStitch, Unknown }`. An
  `Unknown` entry (a later build's kind) counts in the budget and keeps its blobs in the snapshot,
  and is never delivered to the host. So the next kind gets from E14 the safe skip E14 gets today.
- **On the device:** the desktop host keeps the zips in `stitch-fonts/` beside the Curvyo font
  folder, the browser store under its own key prefix, so a build before E14 never lists them (also
  after a downgrade). The stitch write checks "a zip with a `font.json`" in place of `is_listable`.
- **Font library file (`0075` decision 1) unchanged, format 2.** A stitch family is keyed by its
  family key (`font.json` `name`) as any family. The built-in tag **Embroidery** is automatic only
  and never overridden, so no `[overrides.embroidery]` is written and a format-2 reader never meets
  an unknown override id (the reason `0076` decision 7 bumped). An older reader's
  `chosen = "embroidery"` falls back to All.
- **Rejected:**
  - **A separate root map** (as ADR 0105's `generator_presets`): it has the same relay gap
    (a build before E14 leaves its blobs out of every snapshot it writes, not only after a
    restart), and the zips fall out of the budget a build before E14 enforces (ADR 0062
    decision 6). It also duplicates the set, switch-off, delete and arrival code of the `fonts`
    map. It would only spare older builds the "font-skipped" notice.
  - **`kind` with list format 3:** `check_format` makes every build before E14 refuse the whole
    list, machines and materials included (ADR 0040 decision 11).
  - **No register, the kind read from the `.zip` name:** a hidden convention with no rule for a
    later kind.
- **Tests:**
  - `curvyo-document-core` (`library_fonts.rs` tests): an Ink/Stitch entry round-trips with its
    kind; a font-file entry writes no `kind` register; an entry with `kind = "zz_later"` reads as
    `Unknown` and counts in `font_total_bytes`.
  - `curvyo-editor-wasm` (`device_group_fonts_tests.rs`): an `Unknown` and an Ink/Stitch entry
    keep their blob in the snapshot; the `Unknown` one is not in `take_font_arrivals`.
  - `curvyo-storage-io`: the zip of the test font fixture is `NotAFont` for `write_synced_font`
    (pins what a build before E14 does with it).

**EM60. The text's face kind is stored** (criteria 162, 168; plan L6 item 3).
- **The plan's premise is not the code:** `FontKind` derives only `Serialize`, and
  `text_codec::read_font` reads an absent or any other `kind` as outline (`0076` decision 1: "no
  refusal for a value a later build may add"). A third value does not fail an older reader. It
  reads as outline.
- **Decision:** `FontKind::Stitch`, stored as `text_font.kind = "stitch"`, written by the maker's
  pick and never changed by matching.
  - The face: `face_hash` the zip's SHA-256 (the library entry's hash), `face_index` 0, `family`
    `font.json`'s `name`, `style` "Regular".
  - With its face present, drawing, shapes, sewing and refusals follow the stitch font. Without
    it they follow the substitute's kind (c); the stored kind then decides matching and the "Font
    missing" mark only. (`0076` could follow the stored kind throughout because its substitute
    is of the same kind.)
  - **Not embedded:** `Document::used_fonts` (`font_assets.rs`, the faces ADR 0047 embeds and
    keeps alive) leaves out `FontKind::Stitch` texts, so no zip goes into a project, its assets or
    its sync records (EM56, criterion 168, ADR 0099 decision 5).
- **Matching** (ADR 0020 §1), kind-aware as `0076` decision 1:
  - (a) a hash match of another kind counts as missing;
  - (b) family and style match among stitch faces only;
  - (c) no stitch font ships under Frage 507 B, so the substitute is the included sans face with
    the "Font missing" mark. On an embroidery page that text sews as an outline text by the
    operation's kind. The stored kind stays `stitch`, so the text returns to its font once the font
    is added. Under 507 A or C the substitute becomes a shipped stitch font (revisit then).
- **Bump:** a build of format 18 to 96 would read `stitch` as outline and, in step (b), could match
  an outline face of the same family. Ink/Stitch fonts are often named after their underlying
  TrueType font. That is a misread under ADR 0004 §9, so the kind needs a bump.
  - Format 97 is not released. If L6 lands in the PR that fixes 97, `stitch` is part of 97 (one
    more sentence in the `CURRENT_FORMAT_VERSION` doc comment). If L6 lands later, it takes the
    next free number.
  - Golden `text_stitch_v<N>.curvyo` with the Ink/Stitch text of criterion 168, read back with its
    kind; reading 96 is the identity.
  - Test: a document with a stitch text has no entry for it in `used_fonts`, and its saved file
    holds no asset under the zip's hash.
- **Rejected: deriving the kind from the listed face at read time** (`0076` decision 1 rejected
  the same). On a peer without the font the text is then an outline text: step (b) can match an
  outline face of the same family and draw it with no "Font missing" mark, and adding the font
  later does not bring the text back to it. An older build shows the same in both options (it
  refuses 97), so deriving saves only the format sentence.
- **Every `FontKind` use is audited** (about 70 outside tests in document-core, ui-core,
  render-core, editor-wasm and app). A comparison `== FontKind::SingleLine` silently treats `Stitch`
  as outline. The central ones become exhaustive matches: `text_paths.rs`, `texts.rs`,
  `ui-core::{font_match, text_convert, svg_export_parts}` and the cuttable check. Conversion, Weld
  and export of a stitch text use its shapes (criterion 162).
- **Extension interface unchanged.** `curvyo-extension-core/src/param.rs` stores a font parameter
  without `kind` and reads it as outline. Font parameters list outline faces only, so no stitch
  face reaches an extension.
- **Correction of EM56:** text-core already has `FaceKind { Outline, SingleLine }` and
  `Source { OpenType, Svg }` (`face.rs`). Each gets a `Stitch` variant; no second enum.

**EM61. The order of L6, `font_licence.rs` first** (ADR 0099 decision 1).
1. `curvyo-library-core/src/font_licence.rs` (pure). It holds ADR 0099's accept list as
   `FontLicence { spdx, credit, share_alike, template }`, with `by_spdx(id)` for records and
   `from_upstream(text)` for `font.json`.
   - **Alias table:** case and spaces folded. "SIL OFL 1.1", "SCC-BY-SA 4.0", "Mublic Domain",
     "Public Domain" and "CC-BY-SA 2.5" map to SPDX ids. Today's `font.toml` id `Hershey` maps to
     `LicenseRef-Hershey`.
   - **It replaces** `catalogue.rs::font_licence_is_known` (its `template` entries are the seven
     ids) and the allowed set in `curvyo-text-core/tests/included_fonts.rs`. text-core takes
     library-core as a **dev-dependency**; library-core depends on no workspace crate, so there is
     no cycle. That test's licence-text marker check stays.
   - **`catalogue.rs::needs_credit` stays.** It applies to template licences (`catalogue.rs`,
     `curvyo-app/src/online_state.rs`), not to the font list.
   - **The alias table lives here,** not in `stitch_font/licence.rs` (EM56). text-core hands out
     the raw `font_license` string and whether a `LICENSE` file exists, so the licence knowledge
     stays in one place.
   - **Added fonts under Frage 506 A:** `font.json`'s licence through `from_upstream`, and a
     `LICENSE` file, are checked. The underlying font's licence, named only in `LICENSE` prose, is
     not machine-read for an added font; for shipped fonts the per-font table records it (ADR 0099
     rule 2).
2. `curvyo-document-core`: `FontKind::Stitch` and `text_codec` (EM60); the `kind` register in
   `library_fonts.rs` (EM59); their goldens.
3. `curvyo-text-core/src/stitch_font/` and the `Stitch` variants (EM56, EM60).
4. `curvyo-embroidery-core/src/stitch_font_sew.rs` and `curvyo-inkstitch-core/src/lettering/`.
5. `curvyo-editor-wasm` (pick, matching, sync kind), the hosts (`stitch-fonts/`), the front end
   (Fonts tab, Embroidery tag, Licences row).
- **Tests of step 1** (`font_licence.rs` unit tests):
  - `template` is exactly the seven ids of `0138`;
  - every id of ADR 0099's list passes with its flags (CC-BY credit; CC-BY-SA and GPL share-alike);
  - `CC-BY-NC-SA-4.0`, `CC-BY-ND-4.0`, a freeware text and an unknown string are refused;
  - the aliases map as listed;
  - the catalogue tests and `included_fonts.rs` pass unchanged.

**EM62. Lettering order, a correction of EM54** (criterion 158).
- `curvyo-text-core/src/shape.rs` lays every line out left to right; bidi is out of scope of
  `0074`. The text engine gives no right-to-left runs, so a Hebrew or Arabic string is drawn and
  sewn in logical order from the left. Sewing follows what is drawn: the layout's cluster order.
- Frage 423 A reads "right to left" as a **stitch direction** (slice 9, Done), not as right-to-left
  lettering, so no customer answer asks for it in slice 14.
- **Finding for the PO (Proposal, default while unanswered):** criterion 158's "right to left in a
  right-to-left run" and its Arabic or Hebrew test leave slice 14. They go to a later story that
  brings bidi into the text engine, which changes how every right-to-left text draws, not only how
  it sews. The Out of scope line "right-to-left lettering (slice 14)" names that story. This does
  not block L6.

**Central files (L6).**
- `curvyo-library-core/src/{font_licence,catalogue}.rs`;
- `curvyo-document-core/src/{text_model,text_codec,library_fonts,font_assets,document}.rs`;
- `curvyo-text-core/src/{face.rs,stitch_font/}` and `tests/included_fonts.rs`;
- `curvyo-embroidery-core/src/stitch_font_sew.rs`, `curvyo-inkstitch-core/src/lettering/`;
- `curvyo-editor-wasm/src/device_group_fonts.rs`, `curvyo-ui-core/src/font_match.rs`;
- `curvyo-storage-io/src/font_sync_files.rs`, `frontend/src/lib/browserSyncedFonts.ts`.
