# ADRs for CNC output (slice 1: MVP)

Architect, 2026-11-27. This note covers slice 1 (criteria 1 to 20) of `specification.md` as it
stood on 2026-11-27. Later slices get dated notes here once they are Ready. Everything below is a
**(Proposal)** unless it quotes an ADR, a criterion or a customer answer (Fragen 425, 426 C,
431 A).

**Superseded 2026-11-28 (customer revision):** all stock parts below (CN1 `stock`, CN2 stock fixture and depth damage, CN8 stock check, CN10 stock corner, the 2026-11-28 stock line) are obsolete: **no stock** in the MVP (optional slice 11; slices renumbered 2026-11-29), **CNC fixtures are the laser's**, the Machines tab is on every page kind (spec `Revision 2026-11-28`, criteria 3, 21 to 23). Marked inline.

## ADRs this feature depends on

- [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) is the family
  decision. This spec uses its process id `curvyo.cnc` (§1), the crate `curvyo-cnc-core` (§2),
  records of kind `cnc` with a connection (§4), the format rule (§6), the virtual GRBL in
  `curvyo-connector-core` served on a pty (§8), and CNC tools in `tools/` for slice 5 (§5, Frage
  431 A).
- [ADR 0042](../../docs/adr/0042-page-kinds.md), [ADR 0046](../../docs/adr/0046-laser-operations-record.md),
  [ADR 0049](../../docs/adr/0049-laser-fixtures-in-the-project-file.md) and
  [ADR 0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md), as in
  `specs/0159-cutting-plotter/adrs.md`.
- [ADR 0003](../../docs/adr/0003-geometry-kernel-booleans-offsetting-vcarving.md) §4: offsets on
  `i_overlay`'s offsetter through `curvyo-geometry-core`.
- [ADR 0035](../../docs/adr/0035-machine-connector-protocol.md) and `0127`: sending, and the line
  checks.

## Groundwork

G1 to G3 of ADR 0097 §11 come first (see `specs/0159-cutting-plotter/adrs.md`). G3 matters most
here, because Send (criterion 19) reads the connector address from a CNC profile record. PL4's
geometry-core `path_order` from the plotter MVP is used here.

## Feature-local decisions

**CN1. `curvyo-cnc-core` modules.** Each has one responsibility and stays under 500 lines:

- `manifest`: the word "CNC".
- `profile`, `profile_file` and `builtins`: Generic GRBL router with id `generic-grbl-router`, as
  criterion 2. The output format is a closed enum, `Grbl` only in slice 1. Records are of kind
  `cnc`, first `format_version` 9 in `machines/`, with the library-core `connection`.
- **Superseded 2026-11-28 (customer revision): the module `stock` is deleted; no stock object, the page is the work area, Z = 0 is the material top the maker touches off; stock is the optional slice 11 (criterion 3 withdrawn)** `stock`: one job fixture of kind `curvyo.cnc/stock` with params `width_mm`, `height_mm`,
  `thickness_mm` and `material`, anchored at the page origin. A fixture is never output, is drawn
  and feeds the gate, which is what criterion 3 asks.
- `tools`: the page's tool list.
- `profile_toolpath`: the Profile operation.
- `job`: 3D moves (rapid, plunge, feed).
- `write_grbl`.

Newtypes: `Depth`, `ToolDiameter`, `FeedMmMin`, `Rpm` and `StepDown`, all in mm or per minute.

**CN2. What the project stores** (criterion 20; the next free format at merge, N+3 of ADR 0097 §6,
74 at the merge of 2026-11-29):

- **Superseded 2026-11-28 (customer revision): no stock fixture is stored; the fixtures are the laser's (`0102`, `0113`, criterion 22), and their fixture strings stay the laser's** the output page with process `curvyo.cnc`, the `mfg_profile` copy, and the stock fixture;
- the tool list as one atomic register `x.curvyo.cnc.tools` on the manufacturing node. It is a
  list of `{ id, kind: "flat", diameter_mm, flutes, feed_mm_min, plunge_mm_min, rpm,
  step_down_mm }`; `id` is a UUID made from caller random bytes, as record ids are;
- Profile operations as ADR 0046 nodes with `op_kind` `profile`. `op_options` hold
  `{ side, depth_mm, tool, direction }`, and `op_settings` hold the typed feed overrides
  (criterion 5).

The tool library of slice 5 (records in `tools/`) will copy a tool into this list, as the profile
copy does. A deleted library tool never changes a project.

**Superseded 2026-11-28 (customer revision): "a depth beyond the stock" reads "beyond the profile's Z travel" (criterion 20)** Damage: a tool diameter of 0 reads as the default with a notice, and so does a depth beyond the
stock.

**CN3. The Profile toolpath** (criteria 6 to 9):

- The tool centre path is a geometry-core offset by the tool radius with round joins: outward for
  Outside, inward for Inside.
- An inner offset that vanishes is `TooNarrow` and blocks Export. An open path is `OpenPath`, and
  is skipped.
- Climb and Conventional set the path direction through geometry-core `direction` (spindle
  clockwise).
- There are `ceil(d / s)` passes at equal steps, the last at exactly `-d`.
- The order is holes first, then nearest-next, through `path_order`.
- Tolerances: 0.01 mm for the offset and for flattening.

**CN4. The GRBL writer** (criteria 12 to 14):

- the lines are as criterion 12: `G21 G90 G17 G94`, `M3 S`, safe height, plunge, feed and
  retract, then `M5` and `M30`;
- moves are `G1` only in slice 1, with no arcs, so `cavalier_contours` is not needed (ADR 0097
  §12);
- numbers have at most 3 decimals and no exponent, with `-0` written as `0`;
- lines are at most 79 characters, with no `?`, `!` or `~` outside comments;
- two exports are byte-identical.

The goldens are checked with `curvyo-connector-core`'s own line check (a dev-dependency) so the
two never disagree.

**CN5. The virtual GRBL** (criteria 15 to 18):

- **Responder.** `curvyo-connector-core::virtual_grbl` is pure and builds for wasm32. It takes
  bytes and the time the caller passes in, and returns bytes. It covers the GRBL 1.1 welcome line,
  `ok` and `error:N` from a table taken from the GRBL 1.1 documentation, `?` status, `!`, `~`,
  `0x18`, `$$`, `$H`, `$X`, soft-limit alarm 2, and the executed moves with their times. It
  rejects `M6` and `G81` with error 20.
- **Planner.** One pure function, `plan_time(gcode, &GrblSettings)`: trapezoid speed profiles, and
  junction deviation 0.01 mm. The settings come from the CNC profile (max rate, acceleration and
  travel per axis).
- **Example.** `curvyo-connector-io/examples/grbl_virtual.rs` (the name criterion 15 asks for)
  serves the responder on a pseudo-terminal, with the same pty setup as `grbl_pty.rs`, which stays
  for the laser's tests. By default it advances its own clock as fast as the host allows;
  `--real-time` is for the demo. The connector opens the path with its existing `grbl-serial`
  controller (`--serial <path>`), so the real controller code runs against it.
- **Preview time.** The Toolpath view's time (criteria 11 and 18) calls the same `plan_time` from
  `curvyo-editor-wasm`, which already depends on `curvyo-connector-core`. The two times are
  therefore identical by construction, not merely within 1 %.

**CN6. Send** (criterion 19). `session/output/send.rs` reads the connection from the page's
profile record through the library-core `connection` value, for any family that has one. The job
is G-code, so the connector protocol is unchanged in slice 1 (`PROTOCOL_VERSION` stays 0; ADR 0097
§8's `dialect` arrives with the plotter's send slice).

**CN7. Preview** (criterion 11). `curvyo-editor-wasm` maps the moves onto the Toolpath view's
existing draw list:

- cutting moves in one colour per operation, and rapids dashed;
- plunges as dots, and the tool width as a faint band;
- the pass depth in the readout.

The play slider of `0029` is reused. The 2.5D height map and the 3D view are slices 9 and 10 (Frage 426 C;
the height map goes in cnc-core, ADR 0097 §8).
- *Amended by `bn46-cnc-flat-and-round-operations`:* `MoveKind::Ramp` is drawn as a sloped stroke.

**Superseded 2026-11-28 (customer revision): no "outside the stock" check; one tool per job, too narrow and outside the work area remain (criterion 10)** **CN8. Checks** (criteria 4, 7 and 10): one tool per job, too narrow, outside the stock and
outside the work area. They are pure functions in cnc-core and feed the output gate as on the
plotter (PL9).

**CN9. Not in slice 1.** No new dependency, and no other dialects (grblHAL, Mach3, Mach4 and
LinuxCNC are slice 7, Frage 425 A). No tool changes and no `tools/` records.

## Note 2026-11-27: after the UX notes

**Superseded 2026-11-28 (customer revision): "the stock's top-left corner at the page origin" and "stock_height" go: work zero is the work area's front-left corner on the material top (G54), `Y = page_height - y`, `page_to_work` takes the page height; the rest of CN10 stands** **CN10. Work coordinates** (UX M6, N13). The page keeps the spec's picture: page origin top left,
Y down, and the stock's top-left corner at the page origin.

- **Superseded 2026-11-28 (customer revision): work zero at the work area's front-left corner, not the stock's; Z = 0 on the material top** **Work zero.** The G-code is written in work coordinates (G54) with **work zero at the stock's
  front-left corner on its top face**, as GRBL practice has it (the corner the maker touches off).
  "Front" is the page's bottom edge, the operator side, as in every CAM view from above.
- **Superseded 2026-11-28 (customer revision): `Y = page_height - y` (the work area's height), not `stock_height`; header comment "(Work zero: front left corner of the work area, Z 0 at material top)"** **Transform.** A page point `(x, y)` (mm) maps to `X = x`, `Y = stock_height - y`, and depths
  map to `Z = -depth`, with Z = 0 on the stock top. Rapids go to `+safe height`.
- **Code.** The pure functions `page_to_work` and `work_to_page` in `cnc-core` are the only place
  this happens. The writer uses the first; the Toolpath view and the virtual GRBL comparison
  (criterion 17) use the second. The header comment names the zero: `(Work zero: front left
  corner of the stock, Z 0 on top)`.
- **Origin corner.** The profile's Origin corner is not used by the CNC output: the work offset is
  the maker's touch-off, not the machine's homing corner. Following the UX rule that a field which
  changes nothing is removed (0159 C13), the CNC Machine block should not show it. This is a
  finding for UX and the product owner. The work-area check of criterion 10 stays page-based.
- **Virtual GRBL.** It starts with machine position = work position (no G54 offset) and GRBL's
  default `$20=0` (soft limits off), so slice 1 jobs run without a touch-off step. The soft-limit
  case of criterion 16 sets `$20=1` in its own test.
- **Later.** A choice of another work-zero corner is a later slice if the customer asks for one;
  none is built speculatively.

**CN11. Profile on a part with holes** (UX M1, criterion 6). Profile offsets the item's filled
region (its fill rule), not each outline on its own. Outside grows the region by the tool radius,
so the outer boundary moves outward and holes shrink: the part and its holes keep their drawn size.
Inside shrinks it, so the outer boundary moves inward and holes grow. A region piece that vanishes
is the `TooNarrow` case of CN3. Holes still run before their outer boundary (CN3). The product
owner can state this in criterion 6.

## Note 2026-11-28: ADR 0098 (UX revision `ux-unify.md`)

- **Superseded 2026-11-28 (customer revision): "the stock is drawn as a fixture with its label" goes: no stock is drawn; the page size and anchor stand** The page size and its anchor are unchanged (the origin corner). The stock is drawn as a fixture
  with its label.
- **Superseded 2026-11-28 (customer revision): tab gating for Machines: the Machines tab is on every page kind (criterion 21); Fixtures is the laser's tab (criterion 22); the CNC kind uses the customer's icon (criterion 23)** CNC pages get Operations, Fixtures, a new **Tools** tab (`PanelTab::Tools`) and Machines (ADR
  0098 decision 2).
- The views are shared: Profile outside and inside are two `KindView`s of one stored Profile kind
  with its Side. The play bar uses the shared `PlayView`, and `set_cnc_play` goes (decision 3).
- The MVP's `CncPanel` is deleted.

## Note 2026-11-29: slice 2, the Operations view shows the tool band (Frage 437 A)

Architect, 2026-11-29, for criteria 24 to 32. The shared mechanics are OV1 to OV8 in
`specs/0159-cutting-plotter/adrs.md`. This note adds what is CNC's own. Everything is a
**(Proposal)** unless it quotes a criterion.

**CN12. The band and its cache.**
- **Split** (OV1). `profile_loops` is already public, and it is the per-item step. `build_job` is
  split into `profile_loops` per item and a new public `job_from_loops`, which takes each item's
  `ItemLoops` with the page height and safe height. The G-code goldens stay byte-identical.
- **What the cache compares** (OV3). The outlines in page mm, the Side and the tool's diameter. It
  does not compare Depth, step-down, feeds, rpm or Direction: Direction only orients the job's
  loops (`directed`), so the look is unchanged and nothing regenerates (criterion 29).
- **Holes** (criterion 25). `profile_loops` offsets the whole filled region (CN11), so each hole has
  its own loop and an inside band by construction. `OpenPath` draws the Not assigned look, and
  `TooNarrow` draws the outline in the block look of `ux-notes.md` (criterion 27).
- **The band** (criterion 24, `ux-notes.md` section 17). Each tool-centre loop is stroked with
  `curvyo-geometry-core::stroke_outline`: the width is the tool's diameter, with round joins, giving
  one shape per loop. Its rings are built and tessellated once per cache entry, not per frame.
  - **Fill.** The rings are filled once in `--tool-band` (`--cut` at 20 %, with real alpha), so a
    loop's own inside corners do not darken, while the bands of different loops or Profiles overlap
    and darken, as UX asks.
  - **Precision.** The loops are polylines, so the rings are exact lines and arcs on the 0.001 mm
    grid. The band's edges then lie within CN3's 0.008 mm of the exact edge.
  - **Lines on top.** The centre loop is a 1-device-pixel `--cut` line and the item's outline a
    1-pixel ink line, each over the white casing.
  - **API.** `curvyo-render-core` gains one public fill of rings with holes, which wraps its
    crate-private `fill`.
- **Rejected:** a quad per segment and a disc per vertex in an opaque pre-blended colour, which is
  how the Toolpath view draws its band today. It is cheaper and runs no `i_overlay` pass, but it
  cannot darken where two bands overlap (UX's rule), and it gives the test no edges to read.
- **What the tests read.** A `#[doc(hidden)] pub` read gives each item's loops and band rings in
  page mm. Criterion 24: the band's edges against the rectangle and the circle, within 0.01 mm.
  Criterion 26: the loops against the XY of the job's cutting moves, within 0.01 mm.
- **Toolpath view** (criterion 31). It gains the arrowheads through the existing `ToolpathArrow`.
  Its own band keeps the per-segment `thick_line`, whose wedge gaps at convex corners are a finding
  for UX: the band of this note could serve both views.

**CN13. Budgets** (criterion 32; release, `Session::frame_draw_list`, OV7).
- **(b) 16 ms and (c) 16 ms** are confirmed.
- **(a) 100 ms and (d) 100 ms** are confirmed on one condition. 1,000 items' `profile_loops` plus
  their band rings are unmeasured: per item, one offset with exact pieces and one `stroke_outline`.
  The plan's first task times them in release on the 20-node item.
- **If they exceed 80 ms,** the lead brings the numbers to the architect before the view is built.
  There are no ticks in this slice.
- **Lead decision 2026-11-29 (Proposal), after the probe** (`stroke_outline` about 590 ms per
  1,000 items in release): the band is not a `stroke_outline` but the region between two offsets
  of the item that the offsetter already makes, filled even-odd in `--tool-band`: Outside between
  the outline (offset 0) and offset +2r, Inside between offset 0 and offset -2r (holes mirrored),
  on the line between -r and +r (slice 3). One more offset per item, about 24 ms per 1,000 items.
  `curvyo-cnc-core::band_rings` makes the rings, `curvyo-render-core::fill_rings` fills them.

## Note 2026-11-29: slices 3 and 4, pocket, drill, tabs and V-carve (Fragen 496 A, 497 A, 500 default A)

Architect, 2026-11-29, for criteria 33 to 60. The shared decisions are S1 to S4 in
`specs/0159-cutting-plotter/adrs.md`: one format bump per slice, a measured polyline in
geometry-core, tabs without a family-to-family dependency, and the cache input. This note adds what
is CNC's own. Everything is a **(Proposal)** unless it quotes a criterion.

**CN14. Slice 3 modules in `curvyo-cnc-core`.**
- **`operation.rs`** (314 lines). Its kinds are Profile, whose Side gains `OnLine`, then Pocket and
  Drill. Slice 4 adds V-carve. The options move to `operation_options.rs` once the file passes
  about 450 lines.
- **`tools.rs`** (240 lines). A tool's `Kind` is `Flat` or `Drill`, and slice 4 adds `Ball` and
  `VBit` with an angle and a tip. It holds the fields each kind has, the name from kind and
  diameter, and the tool pick's filter for each operation kind (criteria 35 and 48).
- **`profile_toolpath.rs`.** On the line, the loops are the outlines themselves, open paths
  included (criterion 34).
- **`pocket.rs`** (new; CN15).
- **`drill.rs`** (new).
  - **Points.** Each leaf is drilled at its bounding-box centre.
  - **Pecks.** The peck moves of criterion 38.
  - **Warn check.** It counts the holes larger than the drill (criterion 37).
- **`job.rs`.** Pecks, links and tab lifts are its existing rapid, plunge and feed moves.
- **`checks.rs`.** It holds the texts of the two warn checks (criteria 37 and 53).

**CN15. Pocket rings** (criterion 36).
- **Rings.** The first ring is the area offset by -r, through geometry-core `offset`, with the holes
  growing. Each later ring is a further offset by -Step-over, taken per piece once an offset splits.
- **Last step.** When a piece's next offset at Step-over is empty, one last ring is tried at -r, and
  the piece ends there. It is not a loop: after that ring the remaining inradius is below r, because
  Step-over is at most 90 %. Without this step, a Step-over above 50 % would leave a middle of up to
  Step-over minus r uncut (check (b)).
- **Links.** A link between rings is a cutting move when the straight segment lies inside the first
  ring's region (the region the tool centre may reach without gouging, check (a)). Otherwise it is a
  retract and a rapid.

**CN16. GRBL drill as `G0` and `G1`** (criterion 38).
- **Writer.** `write_grbl` already writes rapids as `G0` and plunges and cuts as `G1`. Pecks are
  plain job moves, so the writer does not change.
- **Constants.** `PECK_CLEAR_MM` = 0.5 and `PECK_REENTRY_MM` = 0.2, in `drill.rs`.
- **Virtual GRBL.** It already answers `G81` with error 20, and a test adds `G82` and `G83`. The
  golden test checks that no word `G8` appears.

**CN17. What a CNC page stores** (criteria 46 and 59; S1).
- **Profile.** Side `on_line`, and the tabs in `op_options`: `tab_count`, `tab_width_mm`,
  `tab_height_mm` and `tab_skip_inner`. Own tabs are `tabs.<key>` registers on the operation node,
  read through S3's codec with CNC's width range.
- **Pocket.** `op_kind` `pocket`, with `op_options` `{ depth_mm, step_over_pct, direction, tool }`.
- **Drill.** `op_kind` `drill`, with `op_options` `{ depth_mm, peck_mm, tool }`.
- **V-carve.** `op_kind` `vcarve`, with `op_options` `{ max_depth_mm, tool }`.
- **Tools.** In `x.curvyo.cnc.tools`, `kind` is `flat`, `drill`, `ball` or `v_bit`; the key already
  exists (CN2), and a missing one reads as `flat`. A V-bit adds `angle_deg` and `tip_mm`, and a
  drill writes no `step_down_mm`.
- **No record change.** Tools live in the project's register, and `tools/` is slice 5.

**CN18. V-carve** (criteria 52, 53, 55 and 57; amends ADR 0063 §3 and ADR 0003 §5 by their notes
of 2026-11-29).
- **The axis into the corners (geometry-core).**
  - **API.** A new public `carve_axis(outlines, tolerance) -> Result<CarveAxis, CentreLineError>`
    gives axis edges and rings as `(point, clearance)` samples in mm.
  - **The parameter.** It runs `medial_axis` with an `Ends` parameter. `Ends::Trimmed` is today's
    clean-up for centre lines, unchanged, and their goldens stay byte-identical. `Ends::Corners {
    tolerance }` is for carving, in a new `medial_axis/corners.rs`. The parameter has two users,
    centre lines and carving, so it is not a speculative flag.
  - **What carving keeps.** The raw graph already reaches every convex corner through its `Tip`
    nodes at radius 0. Carving skips the end trim, the steep trim and the corner settle. A leaf run
    is kept up to the first sample whose disc reaches within the tolerance of its tip, and a spur is
    dropped when its junction's disc already does.
  - **Effect.** A 90 degree corner keeps its run to about 0.034 mm of the tip, and the spurs of
    flattening noise go, so no stray retracts reach criterion 57.
  - **Tolerance.** 0.01 mm.
  - **Rejected: the trimmed `CentreLines`.** They cut the runs at the corners, which is the problem
    criterion 52 names.
- **Depth and the capped contour (`curvyo-cnc-core::vcarve`).**
  - **Formulas.** The capped radius is r_cap = min(Max depth x tan(A / 2) + Tip / 2, Diameter / 2).
    The depth at clearance c is z(c) = max(0, (c - Tip / 2) / tan(A / 2)).
  - **Where c <= r_cap.** The axis is split at c = r_cap, and these parts are cut at z(c).
  - **Where c > r_cap.** The tip leaves the axis and runs along `offset(region, -r_cap)`, the capped
    contour, at z(r_cap). That contour meets the axis exactly at the split points.
  - **What is cut.** The cut at Z = 0 is every point within 2 r_cap of the outline. The uncut middle
    is `offset(region, -2 r_cap)`: the warn check fires when it is not empty (criterion 53), and the
    look is the region minus it.
  - **Passes and order.** Step-down passes clamp each pass at min(z, k x step-down). Branches and
    contours run nearest-next through `path_order`, as `G1 X Y Z` moves, joined by a retract and a
    rapid.

**CN19. Tabs on the mill** (criteria 49 to 51).
- **`profile_tabs.rs`** (new). Tabs are placed on the item's outline through S3, with CNC's count
  rule.
- **Width (UX M12: criteria 49 and 50 agree).**
  - **On the outline.** Width is the bridge left in the material, measured along the outline. It is
    what is placed, stored, and dragged by the handles.
  - **On the tool path.** The job maps each tab's centre to the nearest arc of the tool centre path
    (`MeasuredPolyline::nearest`) and lifts over Width + D there. The tool's radius on each side then
    leaves a bridge of exactly Width on a straight side, and about Width at a corner.
- **`job.rs`.** Only the passes below the tab top get the lift: a `G1` to the tab top at the plunge
  feed, across at the feed, and back down.
- **Editor.** The laser's handles (S3) serve CNC pages, with the minimum piece equal to the tool
  diameter.

**CN20. Bands and cache** (criteria 42 and 55; amends CN12 by S4).
- **Looks.** Every look uses CN13's region between two offsets:
  - **On the line:** between -w/2 and +w/2. On an open path, an offset of the open polyline with
    round caps.
  - **Pocket:** the cleared area is `offset(offset(area, -r), +r)`. That is two offsets, and it
    equals the union of the rings' bands once check (b) holds; islands stay out.
  - **Drill:** one disc per point.
  - **V-carve:** the region minus `offset(region, -2 r_cap)`.
  - **Ball end mill and V-bit:** w is their cut width at Z = 0 (criterion 55).
  - **Tabs:** the band is interrupted over the span.
- **The cache compares** the outlines, the kind, the Side, the tool's kind, diameter, angle and tip,
  Step-over, Max depth, the Depth for ball end mills and V-bits only, and the tabs' Count, Width,
  Skip inner shapes and own-tabs register.
- **It does not compare** the feeds, rpm, Direction, Peck, the tab Height or a flat tool's Depth.

**CN21. Budgets.**
- **Criterion 47: (b) to (d) confirmed.**
- **Criterion 47: (a) 25 ms and (e) 500 ms confirmed on one condition.** A Pocket needs about 40
  ring offsets plus two for its look. The plan's first task times one 100 x 100 mm Pocket in
  release. If it takes over 20 ms, the lead brings the numbers to the architect.
- **Criterion 60: (a) confirmed,** as on the laser page (`0139` criterion 25), with the same spans.
- **Criterion 60: (c) and (d) confirmed.**
- **Criterion 60: (b) confirmed on one condition.** The carve axis of a 200-node letter is
  unmeasured, and ADR 0063 §10 gives no bound per letter. The plan's first task probes it in release
  on criterion 52's rectangle and ring, on a 120 degree hexagon (whether `Tip` nodes reach obtuse
  corners is unverified) and on a 200-node glyph. If one letter takes over 20 ms, the
  lead brings the numbers to the architect before V-carve is built.

**Central files.**
- **C3:**
  - `curvyo-cnc-core/src/pocket.rs`, `drill.rs`, `profile_toolpath.rs`, `tools.rs` and `job.rs`;
  - `curvyo-editor-wasm/src/session/cnc/effect.rs`.
- **C4:**
  - `curvyo-geometry-core/src/carve_axis.rs`, `medial_axis/corners.rs` and `outline_tabs.rs`;
  - `curvyo-document-core/src/own_tabs.rs`;
  - `curvyo-cnc-core/src/vcarve.rs` and `profile_tabs.rs`;
  - `curvyo-editor-wasm/src/session/operations/tabs.rs`.

**Findings for the PO.**
- **Criterion 53's test.** With r_cap = 5 mm, the tip runs 5 mm inside each edge and cuts 10 mm from
  each edge. A 30 mm strip therefore leaves a middle of 30 - 4 x 5 = 10 mm, not 20 mm.
- **Criterion 55.** "The union of discs along the axis" reads "along the tool path", which includes
  the capped contour (CN18).
- **Criterion 52.** "The tip follows the medial axis" holds where the depth is not capped.

## Note 2026-11-30: slice 5, the tool library (Fragen 418 A, 433 A)

Architect, 2026-11-30, for criteria 61 to 70. The library rules L1 to L5 are in
`specs/0159-cutting-plotter/adrs.md` (note of 2026-11-30). Everything is a **(Proposal)** unless
it quotes a criterion or an ADR.

**CN22. The tool record** (criteria 61 to 63, 67; ADR 0097 §5).
- **File:** `tools/<uuid>.json`, `kind = "cnc"`, first `format_version` **1** (a new directory),
  at most 64 KiB. The browser key is `curvyo.tools/<id>`. Losers are hidden `<uuid>.conflict.json`,
  as in `machines/`.
- **Body:** `{ named, tool: <the x.curvyo.cnc.tools entry without id>, feeds: [{ material,
  feed_mm_min, plunge_mm_min, spindle_rpm, step_down_mm }] }`, with at most 100 rows.
  - `named` turns true at the first rename (criterion 62).
  - Default is the tool's own numbers, not a row.
  - A Drill's rows hold plunge and spindle only.
- **Ranges** are machine-free (spindle 1 to 100,000 rpm). The page checks against its machine
  (finding 2).
- **Built-ins:** four, in code with fixed ids (`builtin-flat-3-175`, `builtin-ball-3-175`,
  `builtin-v90-12-7`, `builtin-drill-3`), with `Tool::new_of`'s numbers. They are never written,
  and Copy gives a UUID.
- **Modules:**
  - `curvyo-cnc-core/src/tool_file.rs`: read, write and `merge_tool_record` (L1);
  - `tool_feeds.rs`: the rows, with the material lookup case-insensitive and Default otherwise;
  - `tool_builtins.rs`.
  - `tools.rs` (464 lines) gains `name` and `named` and stays under 500 lines through the split.

**CN23. Library list and host** (criterion 67).
- **The map:** `curvyo-document-core/src/library_list.rs` gains `LibraryKind::Tool`, the map
  `tools` and `MAX_TOOL_TEXT_BYTES` = 64 KiB.
- **No list format bump.** The list format **stays 2**, as for `generator_presets` (ADR 0105 §4):
  a build without tools never reads the map, and entries of another shape are skipped. That amends
  ADR 0097 §5 (note of 2026-11-30); see finding 1.
- **Host:** `curvyo-app/src/tools.rs` lists, writes atomically and removes. It gates ids and
  `.conflict` names as `materials.rs` does, on `curvyo-storage-io`. The browser uses a `host.ts`
  prefix. Nothing is parsed natively.

**CN24. The project's tools** (criteria 64 to 66, 69).
- **Stored copies:** `x.curvyo.cnc.tools` stays the register and now holds the stored copies of
  the tools the page's operations use. Entries gain `name`, `named` and `feeds`, and an operation's
  `tool` is still the id.
- **Live and stored:** a library tool with that id wins (live). Otherwise the copy is used (stored,
  "Not in your library"). Copies follow the library at a tool edit and at a save (L5).
- **Slice 1 to 3 pages and `default`:** an absent register, or the id `default` without a copy,
  reads silently as the built-in Flat 3.175 mm (the guard, criterion 68). The notice of criterion
  69 is only for an unknown id without a copy.
- **Slice 4 pages** read as stored tools with nothing written. When Save to library meets a tool
  whose id is not a record id (`default`), it gives a fresh UUID and remaps that page's
  operations' `tool` in the same undo step.
- **Material:** the page register `x.curvyo.cnc.material` holds the material name; absent means
  Default.
- **Feeds** are resolved in cnc-core in this order: the operation's typed override, then the
  tool's row for the page's material, then Default, plus the warn check.
- **Bump:** C5 takes **87** (after E8's 86, fixed at the final PR, S1).

**CN25. Budgets** (criterion 70, release, thread CPU time): all confirmed.
- **(a)** As `0028`.
- **(b)** Feeds are not in the effect cache key (CN20), so a Material pick on 1,000 Profiles
  rewrites numbers only.
- **(c)** As criterion 32 (d).

**Central files.**
- `curvyo-cnc-core/src/tool_file.rs`, `tool_feeds.rs` and `tools.rs`;
- `curvyo-document-core/src/library_list.rs`;
- `curvyo-app/src/tools.rs`;
- `curvyo-editor-wasm/src/session/cnc/tool_library.rs` and `session/library_sync_kinds.rs`.

**Findings for the PO.**
1. **Criterion 67:** "the library list format goes up with the first tool entry" reads "stays 2"
   (CN23). A bump would make every build before C5 refuse the whole list.
2. **Criterion 61:** the tool's ranges cannot depend on a machine. The record checks wide bounds,
   and a spindle speed over the machine's maximum becomes a check on the page.
3. **Criterion 61:** the order of own tools is unspecified. The Proposal is by name, so there is
   no order file; UX may ask for drag order.

## Note 2026-11-30: slices 6 and 7, tool changes and dialects (Fragen 425 A, 500 A)

Architect, 2026-11-30, for criteria 71 to 94. S1 (`specs/0159-cutting-plotter/adrs.md`) holds:
one project bump per slice, fixed at the final PR. The GRBL 1.1 facts in CN28 and CN35 were read on
2026-11-30 in `gnea/grbl` (v1.1h): `grbl/gcode.c`, `doc/markdown/jogging.md` and
`doc/csv/alarm_codes_en_US.csv`. The plan quotes each with its source, as criterion 16's table does,
before the first golden. Everything is a **(Proposal)** unless it quotes a criterion.

**CN26. C6 modules in `curvyo-cnc-core`.**
- **Split first:** `job.rs` (517 lines) moves `Move`, `MoveKind`, `CncJob` and `lengths` into
  `job_moves.rs`, in a `refactorer` commit with every golden byte-identical.
- **`tool_runs.rs`** (new, pure): the run order (list order, or grouped in the Tool order), the
  tool numbers T1, T2, ... in run order, and the change points. It resolves the stored Tool order:
  an unknown id is dropped with a notice, a tool new to the job is appended in the order of its
  first operation in the list (criterion 74).
- **`tool_change.rs`** (new, pure): the steps of one change from the profile's fields:
  `Spindle off`, `Retract`, `ToChangeHeight`, `Pause(text)`, then with Probe `Probe { distance,
  feed }`, `SetZ(plate)`, `Retract`, `Pause(text)`, then `SpindleOn(rpm)`, `Dwell(s)`, `Retract`.
  One step list, two renderers: the writer's words (CN27) and the Toolpath view's moves, stops and
  readout (criterion 77, `session/cnc/plan.rs`). The steps are not job moves, so `lengths`, the
  effect cache and the per-item loops do not change.
- **`CncJob`** gains `runs: Vec<ToolRun { number, tool, rpm, first_move }>`. A one-tool job has
  one run and no change, so its file is byte-identical (criterion 81).
- **The trace reference** (criteria 17 and 80): the job's moves with each change's steps expanded
  by the same positional renderer the Toolpath view uses (`tool_change::positions`), the probe
  ending at the test's plate. The comparison is in work coordinates, the virtual GRBL's machine
  positions mapped through its offsets after each `G10 L20`.
- **`profile.rs`, `profile_file.rs`, `profile_copy.rs`:** the six fields of criterion 82.

**CN27. The GRBL tool change** (criteria 75, 76).
- **Words** as criteria 75 and 76, from `tool_change.rs`. The spindle start takes the new run's
  rpm; the job start keeps slice 1's `M3 S` with no dwell.
- **Comments:** `comment()` maps `(`, `)`, `?`, `!`, `~`, `%`, `;` and every non-printable
  character to `_`, one rule for every comment. `%` is new; no golden contains one.
- **Header:** a one-tool job keeps today's `Tool:` line. A job of several tools writes one line per
  tool, `T<n>: <tool>` in run order.

**CN28. GRBL 1.1 facts confirmed** (criteria 76, 78).
- **`M0`:** `gc_execute_line` calls `protocol_buffer_synchronize` (every queued move finishes),
  sets the feed hold and runs the suspend inside `protocol_execute_realtime`: the status reads
  `Hold:0` and `~` resumes. The `ok` for the `M0` line therefore comes only after the resume, and
  the first unanswered line is the `M0`.
- **Jog in Hold:** "A jog command will only be accepted when Grbl is in either the 'Idle' or 'Jog'
  states" (`jogging.md`); in Hold it answers an error. Criterion 76's information line is right.
- **Probe:** `G91 G38.2 Z-25 F50` is one valid block (distance mode and motion are different modal
  groups). `[PRB:x,y,z:1]` is in machine coordinates. Alarm 4 when the probe is already in its
  wrong state at the start (G38.2 and G38.3 already triggered, G38.4 and G38.5 not triggered).
  Alarm 5 when nothing is touched within the move: **G38.2 and G38.4 only**; G38.3 and G38.5 end
  without an alarm (finding 4).
- **`G10 L20 P0`:** P0 is the active coordinate system in GRBL 1.1. `G4 P` is in seconds. `M0`
  leaves the spindle as it is, so criterion 75's `M5` is needed.

**CN29. The virtual GRBL for C6** (`curvyo-connector-core::virtual_grbl`, criterion 78).
- **`parse.rs`:** G and M numbers become whole tenths (`G38.2` is 382), so `code()` stays exact
  and the tables can list `G10`, `G28`, `G28.1`, `G30`, `G30.1`, `G38.2` to `G38.5`, `G43.1`, `G49`,
  `G53`, `G92` and `G92.1`; `L` joins the value words. The `.1` setters are GRBL 1.1's and make
  `G28`, `G30` and `G92` testable (finding 5).
- **`coords.rs`** (new): the six work coordinate systems (`G10 L2` and `L20`), the `G92` offset, the
  `G43.1` tool length offset, the `G28` and `G30` positions and `G53` for one block. Machine =
  work + offsets. All offsets start at zero, so slice 1 jobs run as today (CN10).
- **`probe.rs`** (new): `G38.x` toward a plate at machine Z `probe_z` (none: never touches), the
  contact within 0.001 mm, `[PRB:...]` and alarms 4 and 5.
- **`M0`:** in the run loop. `mod.rs` (442 lines) first moves that loop into `run.rs`.
- **Planner time:** `plan_time` counts a probe move to its programmed end (the plate is unknown in
  the preview) and a pause as 0 s; the view appends "+ 2 tool changes" (criterion 77).
- **Example:** `grbl_virtual.rs` gains `--probe-z <mm>`.

**CN30. The pause through the connector** (criterion 79). No protocol change, `PROTOCOL_VERSION`
stays. The GRBL controller fills `Progress.line` with the lines GRBL **answered**
(`connector-io/src/grbl/controller.rs`, `stream.answered()`; the field's doc comment "Lines sent so
far" is corrected in the same commit). GRBL holds before answering the `M0` (CN28), so the `M0` is
line `line + 1`, and the app reads the comment line before it from its own job text. Start/Resume and Stop of `0118` open
for CNC pages in the footer's family gate; Home, Jog and the Connection group stay slice 8.

**CN31. What C6 stores** (criterion 82; S1).
- **Page:** the registers `x.curvyo.cnc.group_by_tool` (bool, absent = off) and
  `x.curvyo.cnc.tool_order` (tool ids). Bump: **88** after C5's 87, fixed at the final PR.
- **CNC profile record format 11 confirmed.** Record versions count per kind (ADR 0097 §4). As
  PL17, a build always writes 11, so a build before C6 skips every CNC record saved after it.
- **Format 10** reads as Probe off, Spin-up 3 s and Change height 30 mm, clamped to the Z travel when
  that is smaller (finding 6).

**CN32. Budgets C6** (criterion 83, release, thread CPU time): all confirmed. Grouping is a stable
sort of operations over cached loops; a drag or a switch reorders cached loops into a new job and
redraws the rings with no geometry.

**CN33. C7: one writer, one rule table, no trait** (criteria 84 to 87, 92).
- **`OutputFormat`** gains `GrblHal`, `Mach3`, `Mach4` and `LinuxCnc`; `key`, `label`,
  `extension` and `can_send` (GRBL, grblHAL) are exhaustive matches.
- **`write_grbl.rs` becomes `gcode/`:**
  - `mod.rs`: `write_gcode(job, header, format)`, the one move loop for every dialect;
  - `text.rs`: `number`, `comment` and the line rule;
  - `rules.rs`: `const fn rules(format) -> Rules`, one exhaustive match. It holds the preamble words,
    the path mode, the tool change style (`ManualPause`, or `M6` with offset none, `G43` or
    `G43 H<n>`), the drill style (`Plain` or `Canned`) and the dwell unit;
  - `manual_change.rs` (GRBL, CN27), `m6_change.rs` and `canned.rs`.
- **Rejected: a `Dialect` trait** (five implementations would satisfy §5). The dialects differ in a
  handful of data points and two blocks, while the move loop is most of the text and the source of
  the GRBL guard. A trait spreads the differences over five types and still needs the enum for the
  stored key and the pick.
- **Rejected: five writer functions.** Each would copy the move loop and the arc words, and the
  GRBL guard would have four copies to drift from.
- **Codes:** each comes from the controller's documentation recorded in `plan.md`. A test lists
  every word each dialect writes, so a code outside that list fails.

**CN34. Arcs as G2 and G3** (criteria 88, 90).
- **Where:** `curvyo-cnc-core/src/arc_fit.rs` (new, pure), a separate pass `fit_arcs(moves)` at the
  end of `build_job`. Every dialect writes arcs, so the job carries them; the writer, the views
  and the lengths read the same moves (criterion 90).
- **`Move`** gains `arc: Option<ArcTo { centre, clockwise }>` in work coordinates. Work Y is up, so
  the sense is taken after `page_to_work`.
- **The fit:**
  - **Input.** Runs of feed moves at constant Z (within 0.0005 mm). Plunges, tab lifts and V-carve
    are never fitted.
  - **Candidate.** The circle through the first, middle and last point of a run.
  - **Accept.** Every vertex lies within 0.009 mm of the circle, and every segment's chord-to-arc
    gap is at most 0.01 mm. That leaves 0.001 mm for the 3-decimal rounding.
  - **Limits.** At least three segments, one turning sense, radius 0.5 to 5,000 mm. A sweep over
    180 degrees is split into equal parts, so a circle is two lines.
  - **Cost.** Galloping extension with a bisection back, O(n log n) per path.
  - **Written numbers.** The fit rounds start, end and I J to 3 decimals as the writer will and
    accepts the arc only when the radii to start and end then differ by at most 0.002 mm (finding
    2). An arc the writer could not write never enters the job, so file and views stay one.
  - **Arithmetic.** `+ - * /` and `sqrt` only, so wasm and native agree, as `offset.rs`.
- **Written:** `G2`/`G3 X Y I J`, with I and J from the written start to the centre, exactly as the
  fit rounded them. GRBL 1.1 accepts a radius difference up to 0.005 mm (`gcode.c`).
- **Rejected: `cavalier_contours`** (ADR 0097 §12). It is a second offset engine beside ADR 0003
  §4's and would re-cut every Profile and Pocket through it. Circles drawn by the maker would still
  need fitting.
- **Rejected: fitting in the writer only.** The views would then draw chords while the file holds
  arcs (criterion 90).
- **The re-cut** of the earlier GRBL goldens is one commit. The old files move to
  `curvyo-cnc-core/tests/fixtures/flattened/` for criterion 88's comparison, which is vertex-based
  in both directions (finding 3). A second, permanent test compares every golden's job with and
  without `fit_arcs` within 0.01 mm. A later slice that re-cuts these toolpaths deletes
  `flattened/` in its PR.
- *Amended by `bn46-cnc-flat-and-round-operations`:* the fit is unchanged; a builder may emit arcs itself, and Bore's helix moves change Z (FR5).

**CN35. The virtual GRBL runs arcs** (criterion 89). `virtual_grbl/arc.rs` (new) is GRBL 1.1's
`mc_arc`:
- **Segments:** chords within `$12` (0.002 mm), with its small-angle correction.
- **Forms:** centre (`I J K`) and radius (`R`).
- **Errors:** the arc entries of criterion 16's table. Error 33 (invalid target) is a radius
  difference over 0.005 mm that is also over 0.001 x r, or over 0.5 mm (`gcode.c`); the radius form
  fails with GRBL's arc radius error.
- **One segmentation:** `arc_segments` is public. The Toolpath view draws with it and `plan_time`
  plans its chords, so the times agree by construction.

**CN36. Canned cycles** (criterion 87).
- **`G98`, not `G99`** (finding 1). `G98` retracts to the initial level, the safe height, between
  holes, as the GRBL drill moves do and as clamps on the page need. `G99` rapids at 0.5 mm over the
  material.
- **Words:** `R0.5`, `Z-<depth>`, `F<plunge>`, `Q<peck>` on `G83` only.
- **Comparison:** a drill's moves are compared by their plunges (X, Y and each peck's depth). The
  re-entry clearance of `G83` is the controller's own (finding 1).

**CN37. The test reader** (criterion 91). `curvyo-cnc-core/tests/support/gcode_read.rs` is test
code with no connector dependency. It reads `G0` to `G3`, `G90` and `G91`, and `G81` and `G83` with
`G98`, `G99`, `R`, `Q` and `G80`. It records `T M6` and `G43`, and interpolates arcs within
0.002 mm.
- *Amended by `bn46-cnc-flat-and-round-operations`:* the reader interpolates Z along arcs.

**CN38. What C7 stores** (criterion 93). The page's profile copy takes the four new
`output_format` keys. Bump: **92**, fixed at the final PR. **CNC profile record format 12
confirmed**, always written. An unknown format reads as GRBL with a notice.

**CN39. Budgets C7** (criterion 94, release, thread CPU time).
- **(b) 30 ms and (c) 100 ms: confirmed.** A dialect pick does not rebuild the job, because every
  dialect writes arcs; it rewrites the text.
- **(a) 150 ms: confirmed on one condition.** Fitting adds one pass over the flattened moves. The
  plan's first task times criterion 60 (a)'s job with fitting in release; if it takes over
  120 ms, the lead brings the numbers to the architect.

**Central files.**
- **C6:**
  - `curvyo-cnc-core/src/tool_runs.rs`, `tool_change.rs`, `job.rs`, `write_grbl.rs` and
    `profile_file.rs`;
  - `curvyo-connector-core/src/virtual_grbl/coords.rs`, `probe.rs` and `parse.rs`;
  - `curvyo-editor-wasm/src/session/cnc/plan.rs`.
- **C7:**
  - `curvyo-cnc-core/src/arc_fit.rs`, `gcode/mod.rs`, `gcode/rules.rs`, `gcode/canned.rs` and
    `profile.rs`;
  - `curvyo-connector-core/src/virtual_grbl/arc.rs`;
  - `curvyo-cnc-core/tests/support/gcode_read.rs`.
  - The re-cut also touches every reader of the GRBL goldens or `G1` text:
    `curvyo-cnc-core/tests/grbl_goldens.rs` and `slice3_goldens.rs` to `slice5_goldens.rs`,
    `curvyo-connector-io/tests/grbl_virtual_cnc.rs`, `curvyo-editor-wasm/src/session/cnc/tests.rs`
    and `curvyo-editor-wasm/tests/send_to_machine.rs`.

**Findings for the PO.**
1. **Criteria 87 and 91:** use `G98`, not `G99`, so holes are left at safe height as on GRBL. The
   drill comparison of criterion 91 reads "by plunge points and peck depths", because each
   controller sets its own `G83` re-entry clearance.
2. **Criterion 88:** "the end point within 0.001 mm of the arc of its centre" cannot hold for a half
   circle on 3-decimal numbers. Proposed reading: on the written numbers, the radii to start and end
   differ by at most 0.002 mm, else that run stays `G1` moves.
3. **Criterion 88's test:** read as every old move end within 0.01 mm of the new path, and every
   new move end within 0.01 mm of the old one.
4. **Criterion 78:** alarm 5 is raised for `G38.2` and `G38.4` only; `G38.3` and `G38.5` end
   without an alarm.
5. **Criterion 78:** add `G28.1`, `G30.1` and `G92.1`, GRBL 1.1's setters; without them `G28` and
   `G30` only go to machine zero.
6. **Criterion 82:** a profile whose Z travel is below 30 mm reads Change height as its Z travel.

## Note 2026-12-01: slices 8 to 11, machine controls, height map, 3D view and stock (Frage 426 C; 510 open, default A)

Architect, 2026-12-01, for criteria 95 to 131. Bumps: `specs/0159-cutting-plotter/adrs.md` S6
(C8, C9 and C10 none, C11 **99**). The protocol is 1 as PL29 defines it there. C8 adds commands to
protocol 1 on the same branch, with no second bump. Everything is a **(Proposal)** unless it
quotes a criterion or an ADR.

**CN40. Controls on a CNC page** (criteria 95 to 98, 102).
- **Footer:** the laser's footer of `0118`, one implementation, with its control set chosen by the
  page's family (PL33).
- **Protocol 1 additions:**
  - `JogAxis` gains `Z`, and `JogStep` gains 0.01 mm. In spindle mode the GRBL controller writes
    `M5` before a jog, and caps the Z feed at `$112`.
  - **`SetZero { axes: xy | z }`** is a new message and `ControllerCommand`. It writes
    `G10 L20 P1 X0 Y0` or `G10 L20 P1 Z0`. It is allowed in the states of `0118` criterion 8 and
    in the hold of CN41, and refused with `WrongState` otherwise.
  - Goldens for both in `curvyo-connector-core/tests/fixtures/messages/`.
- **Frame:** the text comes from `curvyo-cnc-core/src/frame.rs`, from the job's tool-centre paths:
  a rectangle, or the hull through `curvyo-geometry-core`. It is sent as a Frame job, as the
  laser's is.
- **Frame check in spindle mode:** `frame_text.rs`'s closed word list takes `M5`, `G0 Z`, and `G1`
  with X, Y and F. It refuses `M3`, `M4`, a positive `S`, and any Z below the frame's first Z (the
  safe height). The laser list is unchanged.
- **Frame goldens:** `cnc_frame_rectangle.nc` and `cnc_frame_hull.nc`.

**CN41. The hold at a tool change** (criterion 99).
- **The GRBL controller:**
  - At a job line that is exactly `M0`, it stops streaming instead of sending it.
  - It waits for an empty planner buffer and `Idle`, then reports `Paused` with the line and its
    comment.
  - Jog, SetZero and Home are allowed while held.
- **On Resume:**
  - If a jog or Home ran during the hold, the controller first sends `G90 G0 Z<z>`. `<z>` is the Z
    of the job's last `G0` before the `M0` (the change height of criterion 75), read with
    `modal.rs`. The protocol carries no safe height, and the line is in the job log.
  - It then continues with the line after the `M0`.
- **Scope:** only on the connector's stream. The exported file keeps its `M0`. The virtual GRBL's
  own `M0` hold of C6 stays for files run without the connector.

- **grblHAL's Tool state (Proposal, 2026-12-27, lead's decision; a fix inside criterion 99):** a
  grblHAL job writes `T<n> M6` (criterion 86), which grblHAL runs as a tool change and stands in its
  `Tool` state until a cycle start. The connector treats that state as the same hold: when the
  stream runs and a report says `Tool`, the stream stops sending and the job machine gets
  `Event::ToolHeld { words }` (an internal event, no wire field): `Paused` with `tool_change`
  "Tool change: T<n>", read from the n-th `M6` line of the prepared job (the lines were answered
  long before, so the job position cannot name it). **Resume** sends the cycle start `~` and the job
  runs on when grblHAL reports `Run` or `Idle`. **Stop** resets at once (grblHAL ignores `!` there),
  the same as at an `M0` hold. Jog, Zero and Home are not offered by the controller there
  (`stream_owns_link`): whether grblHAL takes a jog in its Tool state is not verified. Modes of
  `$341` that probe or move on their own (touch-off) are not covered. Test: `grbl_tool_state_0161`
  on the bench's GRBL, which gained a `tool_state` setting (`M6` stands as `Tool` until `~`).

**CN42. Spindle mode** (criteria 101, 104).
- **Config:** `[controller]` of `grbl-serial` gains `spindle` (bool, default false), equal to
  `--spindle`. The flag stays for the examples. `ControllerInfo.mode` reports it (PL29).
- **Refusals:** the app refuses on mode, and the connector refuses with `Rejected { ModeMismatch }`.
  The laser guard of Frage 240 B runs only in laser mode.
- **No further mechanism is needed:** the job's `dialect` and `mode` of PL29 carry it.
- **Config format:** `ControllerConfig` is `deny_unknown_fields`, so an older connector refuses a
  file with `spindle`; it does not ignore it. `CONFIG_FORMAT` goes to 2 with P9 (PL30) and holds
  `spindle` too (finding 1).

**CN43. Budgets C8** (criterion 105): confirmed. The frame text is one pass over the tool-centre
paths, and the hull is `O(n log n)`.

**CN44. The height map** (criteria 106 to 110, 112, 113): `curvyo-cnc-core/src/height_map/`, pure.
- **Grid:** cells of 0.25 mm, doubling until the work area has at most 4 million cells. Each cell
  holds the lowest Z reached. A newtype `Depth` over `f32` in mm keeps 0.001 mm over ±1,000 mm, and
  the API never shows a bare float.
- **Storage:** tiles of 64 × 64 cells, each with a changed flag.
- **Tools:** `ToolShape { Flat { r }, Ball { r }, Vee { half_angle, tip_r }, Drill { r } }`,
  each with `profile(d)` (height above the tip at radius d; none beyond the tool). This is one
  enum with exhaustive matches, no trait.
- **Sweep:** for a cell at p and a segment c(t), z(t), the cell gets
  `min over t of z(t) + profile(|p − c(t)|)`.
  - Flat-Z segments, almost every move, are solved in closed form from the distance to the
    segment.
  - Sloped segments (V-carve, plunges, ramps) are solved by golden-section search to 0.001 mm.
    The function is convex for all four shapes.
  - Only cells in the segment's bounding box grown by the tool radius are visited.
- **Input:** the virtual GRBL's executed segments, with arcs as its `$12` chords (CN35), handed
  over by `curvyo-editor-wasm`. There is no `cnc-core` to `connector-core` edge (ADR 0097 §8). The
  time, marker and map share one segment list (criterion 112).
- **Warnings** (criterion 110) are found during the same sweep:
  - **Rapid into material:** a `G0` whose swept tool would lower a cell.
  - **Cut deeper than the step-down:** the depth below the cell's value before the move is
    greater than step-down plus 0.01 mm, for flat and ball tools.
  - Both carry the move's line from the segment list.
- **Rejected: a voxel or dexel model.** It holds undercuts, which are out of scope (2.5D only), at
  several times the memory.
- **Rejected: sweeping on the GPU.** The map must exist in core for the warnings and the tests,
  and WebGL 2 has no compute.

**CN45. Play, scrub and building off the frame path** (criteria 109, 115).
- **Checkpoints:** taken every 500,000 cell updates. Each stores only the tiles changed since the
  previous one, as copies. A tile's history is a list of (checkpoint, copy).
- **Scrub to t:** each tile takes its latest copy at or before the checkpoint below t, then the
  sweep runs forward to t. That is under 25 ms of sweep plus about 6 MB of copies.
- **Memory:** the copies are capped at 128 MB. When the cap is reached the spacing doubles and
  every other checkpoint is dropped, so scrub gets slower but memory is bounded.
- **Play** sweeps only the segments since the last frame.
- **Building:** wasm has no thread here, so the first build of a job's map runs time-sliced in
  the session's idle step, at most 8 ms per frame. Until it reaches the play time, the 2D view
  shows the map as far as it is built. The look while building is the UX engineer's.
- **Budget** (criterion 115): confirmed, counted as the build's total thread CPU time.

**CN46. Drawing the map in 2D** (criteria 106, 115).
- **Atlas:** the tiles go into one R32F atlas texture of 2048 × 2048 cells (1,024 tiles; 4
  million cells take about 977). This works around WebGL 2's guaranteed texture size of 2048 for
  any work area. Changed tiles are uploaded with `write_texture` of their region.
- **Draw:** a quad per tile, whose fragment shader reads the atlas with `textureLoad`, so no
  filtering of R32F is needed. The depth colour ramp is the UX engineer's, passed as a uniform.
  The new pipeline is `curvyo-editor-wasm/src/gpu_height_map.rs`.
- **Readout:** the depth under the pointer comes from the map in core, not the GPU.

**CN47. The 3D view** (criteria 116 to 121, 123; Frage 510 A). **No new dependency, so no ADR**
(ADR 0097 §8).
- **Pipeline:** the view is a second pipeline on the existing `wgpu` 30 device with its WebGL 2
  backend, which already has a `Depth32Float` depth buffer (`gpu_pipeline.rs`). The new pipeline
  is `curvyo-editor-wasm/src/gpu_mesh3d.rs`.
- **Mesh:** the vertex shader moves a fixed grid in z by reading the 2D map's own atlas
  (`textureLoad`; WebGL 2 guarantees vertex texture fetch). Normals come from neighbouring cells
  in the shader. So the mesh is a per-tile choice of level, not a vertex buffer.
  - **Level per tile** (`curvyo-cnc-core/src/height_map/levels.rs`, pure): a tile whose cells lie
    within 0.01 mm of each other draws one quad. Every other tile is drawn at full grid, stride 1.
    When the total exceeds 2 million triangles, the busiest tiles switch to stride 2, and so on.
    **Lead decision 2026-12-02:** the calmest tiles coarsen first (as built in `levels.rs`), so
    the detailed tiles keep their full grid longest.
  - **Exact heights:** every vertex is a cell's height, exactly.
- **Play:** only changed tiles are re-uploaded, and their levels recomputed.
- **Toolpath:** drawn as `LineList`, dashed rapids in the shader. The tool is a small revolved
  mesh of its `ToolShape`, made once per tool.
- **Camera** (`curvyo-ui-core/src/orbit_view.rs`, pure):
  - orbit about the work-area centre, with the elevation clamped above the work plane;
  - zoom toward the pointer's ray hit on Z = 0;
  - pan;
  - reset;
  - its own small 4 × 4 perspective and view matrices in `f64`, handed over as `f32`.
  - **Rejected:** `glam` or `nalgebra` for one camera.
- **Tests** (criterion 121): the level choice and its bound, the changed tiles, the vertex-to-cell
  index math, and the camera's limits, zoom point and reset.
- **Rejected: a JS library such as three.js.** It is a second renderer and a second GPU context
  beside `wgpu`, and a heavy npm dependency.
- **Rejected: a CPU mesh of up to 2 million triangles.** It means about 48 MB of buffers, rebuilt
  per Play frame.
- **Budget** (criterion 123): confirmed. Entering 3D chooses levels and uploads the atlas once.

**CN48. Stock** (criteria 124 to 131).
- **Stored:** one atomic page register `x.curvyo.cnc.stock` with criterion 130's object, absent
  when off, as `x.curvyo.cnc.tools` is. Bump **99**.
- **Checks** in `curvyo-cnc-core/src/checks.rs`, beside criterion 7's block: the Depth limit
  (criterion 126) and outside-stock (criterion 127, tool radius included).
- **The map starts from the stock** (criterion 128): cells outside are empty and inside are 0. The
  bottom is −Thickness. A cut deeper than the bottom by more than Into the bed raises "Cut into
  the bed", once per operation.
- **The board** is the laser's board look of `0102`, one implementation.
- **Budget** (criterion 131): confirmed.

**Central files.**
- **C8:**
  - `curvyo-connector-core/src/{message.rs,frame_text.rs,jog.rs,config.rs,machine/}`;
  - `curvyo-connector-io/src/grbl/{hold,jog,controller}.rs`;
  - `curvyo-cnc-core/src/frame.rs`.
- **C9:** `curvyo-cnc-core/src/height_map/` and `curvyo-editor-wasm/src/gpu_height_map.rs`.
- **C10:** `curvyo-editor-wasm/src/gpu_mesh3d.rs`, `curvyo-cnc-core/src/height_map/levels.rs` and
  `curvyo-ui-core/src/orbit_view.rs`.
- **C11:** `curvyo-cnc-core/src/{stock.rs,checks.rs}` and `height_map/`.

**Findings for the PO.**
1. **Criterion 104:** "an older connector ignores an unknown key" is false. The configuration is
   `deny_unknown_fields`. `CONFIG_FORMAT` goes to 2 with P9 (PL30), so an older connector refuses
   the file as written by a newer version. That connector cannot speak protocol 1 anyway.
2. **Criterion 120 cannot occur.** The app does not start without WebGL 2 (`frontend/src/platform/host.ts`),
   and everything the view needs is guaranteed by WebGL 2. Recommendation: drop the criterion.
3. **Criterion 101:** the mechanism is PL29's `mode` field and the `spindle` key (CN42). The
   connector's refusal is `Rejected { ModeMismatch }`.
4. **Criterion 99:** the added line's Z is the job's last `G0` Z before the `M0` (CN41), so the
   connector needs no profile value.
5. **Criteria 119 and 121:** CN47 builds no CPU mesh. Read "a mesh of the height map's cells" as
   "a level per tile (one quad when flat within 0.01 mm, else the cell grid at a stride),
   displaced on the GPU from the map's cells". Read "the mesh build" tests as tests of the level
   choice and its 2-million-triangle bound, the changed tiles, and the vertex-to-cell index math
   (every vertex reads exactly one cell's height).

## Note 2026-12-05: slices 12 to 15, cutting length, clearing, Pocket offset and passes (customer feedback 2026-12-05; Fragen 520 A, 521 A staged)

Architect, 2026-12-05, for criteria 132 to 158. Frage 520 A: Adaptive and Plunge as a Clearing pick
on Pocket. Frage 521 A, staged: slice 14 (Offset) now, slice 15 (passes) after the demo of slice 14.
Lead, 2026-12-05: the Edge radius is the ball nose's own radius, never a free field. S1 of
`specs/0159-cutting-plotter/adrs.md` holds unless amended below. Everything is a **(Proposal)**
unless it quotes a criterion, an ADR or a customer answer.

**CN49. Splits first** (`CLAUDE.md` §5). `tools.rs` has 512 lines and `operation_options.rs` 620,
and both grow here. Before any slice 12 to 15 code, a `refactorer` commit with every golden
byte-identical:
- moves the tool's per-kind fields and limits out of `tools.rs` into `tool_kind.rs`;
- moves the Pocket and V-carve option reads and edits out of `operation_options.rs` into
  `pocket_options.rs` and `vcarve_options.rs`.

**CN50. Cutting length** (C12, criteria 132 to 135).
- **The field.** `Tool` gains `cutting_length: Option<CuttingLength>`. The newtype is in mm,
  0.1 to 100. Only a V-bit has it: `Some`, starting at its Diameter. Other kinds hold `None`.
  The built-in `builtin-v90-12-7` gets 12.7 mm.
- **The tool record goes to format 2.** `tool_file.rs` refuses an unknown key as Damaged
  (`TOOL_KEYS`). An older synced build would therefore list every edited V-bit as "Damaged tool",
  not "Needs a newer Curvyo".
  - Format 2 adds `cutting_length_mm`.
  - It is written **only for a V-bit record**. Other kinds keep writing 1: the lowest version that
    holds the content, as the library list does for fonts (ADR 0040 decision 11).
  - A format 1 V-bit reads its cutting length as its Diameter.
  - Finding 1.
- **The project's tool copies** (`x.curvyo.cnc.tools`) are read leniently (`Tool::of_json` ignores
  unknown keys), so they gain `cutting_length_mm` without a misread.
- **`go_deeper`** on the V-carve options is ignored by an older build. That build's limit was the
  Z travel already, so it misreads nothing. **C12 alone needs no project bump.** Its keys ride
  the bump of the PR it ships in (CN56).
- **The limit is a field range and a check, never a read clamp.**
  - The V-carve reader keeps its Z travel bound (CN17), so a stored Max depth above the cutting
    length is kept as stored (criterion 133).
  - The Value field's range is 0.1 mm to the cutting length, or to the Z travel with Go deeper.
  - The warn check of criteria 133 and 134 is a pure function in `checks.rs`.
- **Cache.** Neither the cutting length nor Go deeper is in the effect cache key (CN20), because
  neither changes a path.

**CN51. Where clearing lives** (C13, criteria 136 to 146). The new module `curvyo-cnc-core/src/clearing/`
is pure and builds for wasm32:
- `mod.rs`: `Clearing { Rings, Adaptive, Plunge }`. It dispatches per item on the pocket area
  (CN53) and returns `ItemLoops` plus plunge points.
- `cleared_map.rs`: the material model (CN52).
- `adaptive.rs` (the entry and the walls' contours) and `adaptive_walk.rs` (the engagement walk,
  its restarts and links).
- `plunge.rs` and `plunge_finish.rs`: the grid points and the finish.
- As built, beside the module: `pocket_options.rs` (the stored keys) and `job_pocket.rs` (an
  Adaptive's or Plunge's moves in the job).

Rings stays `pocket.rs`, unchanged, so the Rings guard (criterion 136) holds by construction.
`job.rs` emits the walk as feed moves at each step-down level and the holes as `G1 Z` plunges
with the peck moves of `drill.rs`. `arc_fit` (CN34) then fits arcs.

**CN52. The cleared-material model: a 2D bit raster, not the height map** (criteria 137, 139 and
140).
- **Shape.** `ClearedMap` is one bit per cell over the item's bounding box grown by the tool
  radius.
  - The cell is D / 100 (0.06 mm for a 6 mm tool), capped at 2^24 cells (2 MiB). Above the cap
    the cell grows.
  - The cell lengths are exact multiples of 0.001 mm, and every count is an integer, so wasm and
    native agree bit for bit.
  - As built (2026-12-09): the clearings' lengths and angles come from `libm` or exact
    operations, and the wasm build writes the bytes of the native golden
    `cnc_page_v109_pockets.nc` (Rings, Adaptive with an Offset, two Plunges;
    `frontend/tests/cncWasm.test.ts`). `Vec2::length` and geometry-core's flatten, which the
    offsets pass through, still use the platform's `hypot` (`docs/technical-debt.md`), so bit for
    bit holds where those agree; it is not guarded.
- **API.** `cut_disc` and `cut_capsule` (a tool moved along a segment), `uncut_in_capsule` (a
  count), and `uncut_within(p, r)`.
- **Why not the height map** (the question of criterion 139). It is the simulation, which checks
  the builder, so the builder must not depend on it.
  - Its 0.25 mm cells cannot steer to 0.05 mm.
  - It is fed from the virtual GRBL's segments in `curvyo-editor-wasm` (CN44).
  - The tests of criteria 137 and 147 stay independent because the builder and the height map are
    two models (finding 4).
- **Rejected: exact `i_overlay` booleans per step.** The Adaptive walk takes about 40,000 steps
  with about 10 trials each, far beyond the budget.
- **Rejected: exact booleans for the Plunge finish only.** That is fast enough (one union of the
  hole discs, then one subtraction per ring), but the engagement report of criterion 140 needs the
  raster anyway, and one model is simpler than two.
- **Tolerance.** The raster only decides where to cut. The cut geometry is always exact (offsets
  at 0.01 mm, CN3). Where the raster is unsure, it errs toward cutting:
  - a ring piece is kept where uncut cells lie within r plus one cell;
  - the walk's stop test counts with the same margin.
  So rounding can only add air cutting, never leave material.

**CN53. Pocket area and Offset** (C14, criteria 147 to 150).
- **The area.** The area is `offset(region, +Offset)` with round joins at 0.01 mm. It is the filled
  region (CN11), so holes shrink when it grows.
- **Then compensation.** Every clearing then works on that area exactly as before:
  `offset(area, -r)`.
- **Two offsets, not one of Offset minus r.** The order of criterion 147 (offset first, then the
  tool) gives other corners than a single offset of Offset - r would, so the two are not fused.
- **Offset 0** skips the first offset entirely, so the guard of criterion 148 is byte-identical.
- **An area that vanishes** is the warn check "1 item is gone at this offset" in `checks.rs`.
- **Cache.** Offset joins the cache key (CN20). The drawn offset outline of criterion 149 is the
  area's boundary.

**CN54. Adaptive** (criterion 137): an engagement-limited walk over `ClearedMap`. The idea is the
one of FreeCAD's Adaptive2d; the code is our own, on our raster and offsets.
- **Engagement.** It is the uncut area a step of length δ removes, divided by δ x D. On a straight
  cut, that is the radial engagement ae / D. δ is D / 20.
- **Entry.** A helix down in the largest free disc of the tool-centre region `offset(area, -(r +
  Leave))`. The centre is the medial axis's widest point (geometry-core `carve_axis`). The helix
  becomes arcs.
- **Walk.**
  - Each step picks its direction by bisection over at most ±δ / r of the previous direction, so
    every curve has a radius of at least r (criterion 137's arcs).
  - It aims at engagement equal to the target. A step that would exceed the target + 2 % is never
    taken.
  - The walk stops when no direction in range removes material or stays in the region.
  - Directions come from `libm` `sin` and `cos`, the workspace dependency geometry-core already
    uses. That is a new edge for cnc-core, not a new crate.
- **Next start and links.**
  - The next start is the uncut boundary point nearest the end, on the grid.
  - The link is a feed move when its capsule is fully cleared on the map; otherwise it is a
    retract and a rapid (criterion 137).
- **Walls.** Each level ends with one contour on `offset(area, -(r + Leave))`, the first ring of
  Rings. This is what makes the final shape equal Rings' within 0.05 mm. Floor Leave is the last
  level at Depth - Leave.
  - **Only the walk is turn-limited.** The ±δ / r limit applies to the walk, not to this contour,
    which follows the region's sharp convex corners.
  - **Corners.** The walk cannot reach those corners, so before the contour each corner's leftover
    material is taken by short clean-up walks on the same engagement rule, started from the
    cleared side.
  - **Probe.** The plan's probe measures the contour's peak engagement at the corners of
    criterion 137's pocket. Over the target + 5 %, the lead brings it to the architect.
- **Levels.** The 2D walk is computed once per item and emitted at each step-down level, so depth
  costs no extra build time.
- **Rejected: offset rings with fillets and a trochoidal entry.** At the first slot, and wherever
  offset pieces merge or split, engagement spikes to 100 %. Criterion 137 measures every point, so
  only a material model can bound it.
- **Rejected: porting Adaptive2d** (LGPL-2.1, on Clipper). That would bring a second offset engine
  beside ADR 0003 §4 and NOTICE rows, while the walk itself is about 400 lines on our raster.

**CN55. Plunge and its finish** (criteria 138 to 140).
- **Grid.** The grid is anchored at the centre of the tool-centre region's bounding box, so a
  symmetric pocket gets a symmetric grid. Staggered shifts every second row by half a step.
- **Points.** A point is kept when it lies in `offset(area, -(r + Leave))`, within 0.01 mm.
- **Order.** Nearest-next through `path_order`, with a retract to safe height between holes, as
  Drill (CN16 and CN36: clamps on the page).
- **Pecks** are `drill.rs`'s. They apply only when the tool has a Cutting length shorter than the
  Depth: in slice 13 that means V-bits, and flat end mills have none yet (criterion 143).
- **Finish.**
  - The holes are cut into the `ClearedMap`. Then each Rings ring, from the outside in, keeps only
    its pieces whose capsule meets uncut cells (CN52's margin), and each kept piece is cut into the
    map before the next ring. So no ring crosses a cleared hole (criterion 139).
  - The pieces are joined as CN15's links.
  - The largest engagement met is reported for criterion 140's line.
- **Spacing.** A changed Spacing rebuilds only the points and the finish. The area and the rings
  are cached per item.
  - As built: the per-item cache of the area and the rings was not built. A changed Spacing
    rebuilds the item's whole cut, within the 200 ms of CN59 (about 100 ms on the 100 mm pocket).

**CN56. What C12 to C15 store, and the bumps** (criteria 135, 145, 150 and 156; amends S1).
- **Pocket `op_options`.** They gain `clearing` (`rings`, `adaptive`, `plunge`),
  `engagement_percent`, `spacing_percent`, `pattern` (`grid`, `staggered`), `leave_mm`, `finish`
  and `offset_mm`.
- **V-carve.** Its options gain `go_deeper`.
- **Always written.** As S1 says, every key is written on every operation whose kind has it, with
  its default value. Criteria 135, 150 and 156's "no record when off or at 0" become "written with
  its default": one spelling per value (finding 2). A missing key reads as its default, and an
  unknown value reads as the default with a notice (S1).
- **One bump per final PR (amends S1's one bump per slice).** No build is released between slices
  of one PR, so one number covers every slice in the PR that adds a stored shape that an older
  build would misread:
  - C13 and C14 (an older build reads `clearing: adaptive` as Rings and ignores `offset_mm`), and
    `0160` E17 if it ships in the same PR, take **109** (the next free number at the final PR);
  - C15 ships after the demo of slice 14 (521 A staged) and takes the next free number at its own
    PR (**110** if 109 is merged);
  - C12 takes no project bump of its own, and 0171 takes none (its ML1).
  - All numbers are fixed at the final PR (Frage 431 A).
- **Goldens.** `cnc_page_v<N>.curvyo` gains a Pocket of each clearing with an Offset, and later
  one with three passes.

**CN57. Passes** (C15, criteria 151 to 158).
- **Stored.** Pass 1 is the operation's own options, unchanged, so a one-pass Pocket stays
  byte-identical (criterion 151).
  - `passes` is an atomic list of passes 2 to n, like `x.curvyo.cnc.tools`, and is written as `[]`
    on a one-pass Pocket.
  - Each entry holds every key of its kind: `name`, `tool`, `kind` (`clear` or `edge`),
    `offset_mm`, `depth_mm`, `step_down_mm`, the clearing keys of CN56, `leave_mm` and the feed
    overrides. There is no radius key and no `steps` key (criterion 156; the Steps field is gone,
    criterion 153, UX M30).
  - **An `edge` entry has no `depth_mm`.** Its Depth is R, derived from the tool as the radius is,
    so swapping the ball needs no other edit (criterion 153). A stray `depth_mm` on an `edge`
    entry is ignored on read.
  - "Add pass" copies the last pass: a copy, not inheritance. So "only fields that differ" would
    leave a pass's meaning to change silently when the operation changes (finding 2).
- **No pass ids.** Rows are by index, and there is no reorder in the spec.
- **Module.** `pocket_passes.rs` reads, edits and expands an operation into per-item pass runs.
- **Runs per pass.** `tool_runs.rs` (CN26) now orders **(operation, pass, item)** runs, not
  operations. A one-pass operation gives today's runs.
- **Group by tool with order constraints** (criterion 152). A run is *ready* when every earlier
  pass of the same operation on the same item has been emitted. Then:
  1. take the first tool in the Tool order that has a ready run;
  2. emit, in list order, every ready run of that tool, repeating until none is left;
  3. go back to step 1.

  Single-pass jobs are then exactly CN26's grouping. Example: Rough T1, Floor T2, Edge T1 on two
  items gives Rough A, Rough B, Floor A, Floor B, Edge A, Edge B, with two changes; Edge never runs
  before Floor (finding 3).
- **Cache and views.** The cache key and band are per (item, pass): each pass's tool shape, Offset
  and clearing. The readout names the pass, and the height map uses each pass's `ToolShape`
  (CN44).

**CN58. Edge radius: the ball's own radius** (criterion 153 as amended by the customer,
2026-12-05).
- **The round.** R is the ball's radius r_b, read from the pass's ball end mill (no Radius field).
  A ball whose tip is on the floor with its centre r_b from the finished wall leaves exactly a
  quarter round of r_b in the wall-to-floor corner.
- **Path.** The pass's Depth is R (criterion 153), so the pass works in the corner band from
  floor + R down to the floor.
  - **Levels.** The pass's Step-down sets the levels, at equal heights, the last with the tip on
    the floor; there is no Steps field (criterion 153, UX M30). Each level is one contour per item
    on `offset(area, -r_b)`.
  - **Why the centre never moves.** Every level keeps the tool centre at r_b from the wall. A
    higher ball never reaches past the final round, because it is r_b wide and centred higher
    than the last.
  - **No scallop.** The last level alone forms the round exactly; the earlier levels only take
    the band's material in smaller bites.
  - **The formula.** Criterion 153's `R - sqrt(R^2 - z_k^2)` is the round's surface (where it
    meets height z_k), not the tool path (finding 5).
- **The corner is kept for it.** A fillet needs material left in the corner square, r_b wide and
  r_b high. A flat pass at Offset 0 down to the floor clears that square, and no later pass can
  put the material back. So an Edge radius pass **reserves its corner**:
  - every earlier pass of the same Pocket cuts its levels deeper than floor + r_b on `area`
    offset by an extra -r_b;
  - a level at exactly floor + r_b is added where the step-downs do not land on it;
  - the flat floor then meets the ball's touch line r_b from the wall without a step.
  - **Rejected: a warn check only.** The maker would have to work out the offsets, against the
    customer's "permit over refuse".
- **Wrong tool.** A pass whose tool is not a ball end mill gets "Edge radius needs a ball end mill"
  and is skipped (criterion 153).
- **Test** (criterion 153's example). The height map's profile equals the quarter circle of 3 mm
  within 0.05 mm, with a step scallop of 0, and the floor is flat within 0.02 mm. With an 8 mm
  ball the round is 4 mm, and the reserved band follows the tool.
- **Amended (CN57, CN58 as built, 2026-12-11).**
  - Pass 1's name and kind are `pass_name`/`pass_kind` in the Pocket's `op_options`, always
    written; pass 1's typed step-down is `op_settings.step_down_mm`, written only when typed. A
    one-pass Pocket differs from 109 only by `pass_name`, `pass_kind` and `passes: []`.
  - The corner reserve is two units split at floor + r_b, each with its own equal levels.
  - A lone Edge pass runs. Without Group by tool, items run in stacking order.
  - The band is that of the largest-area unit.
  - The Edge contour is on its own Offset minus r_b: `offset(offset(outline, E), -r_b)`; an
    earlier pass's lower unit runs at Offset `min(offset, E) - r_b`.
  - At most 16 passes.

**CN59. Budgets** (criteria 146 and 157, release, thread CPU time).
- **Confirmed:**
  - the Edge path, 300 ms (one offset per level);
  - the Plunge re-build at a changed Spacing, 200 ms (CN55).
- **Confirmed on one condition:**
  - Adaptive, 800 ms (100 x 100 mm, 6 mm tool, 15 %; about 40,000 steps of about 10 trials over
    about 500 cells);
  - Plunge with its finish, 400 ms;
  - the three-pass build, 1.5 s (dominated by Adaptive). With an Edge radius pass, an earlier
    Adaptive pass runs two walks per item, above and below floor + r_b (CN58), and the probe
    counts both.

  The plan's first task probes these in release. If one exceeds 80 % of its budget, or the cap of
  CN52 makes the cell larger than D / 50, the lead brings the numbers to the architect before the
  walk is built.

**Central files.**
- **C12:** `curvyo-cnc-core/src/{tools,tool_kind,tool_file,tool_builtins,checks}.rs` and
  `vcarve_options.rs`.
- **C13:** `curvyo-cnc-core/src/clearing/` (all files), `job.rs` and `pocket_options.rs`.
- **C14:** `curvyo-cnc-core/src/clearing/mod.rs` (the area) and `checks.rs`.
- **C15:** `curvyo-cnc-core/src/{pocket_passes,tool_runs}.rs` and
  `curvyo-editor-wasm/src/session/cnc/effect.rs`.

**Findings for the PO.**
1. **Criterion 132:** "no `format_version` change in the library file" cannot hold. The tool record
   refuses unknown keys, so a V-bit record with `cutting_length_mm` goes to tool format 2 (V-bits
   only). An older build then shows it as "Needs a newer Curvyo" instead of "Damaged tool".
2. **Criteria 135, 150 and 156:** keys are always written with their default (S1), not left out at
   their default. For passes, every key of a pass is written, because Add pass copies. The
   exception is `depth_mm` on an Edge radius pass: it is left out, because the tool gives it
   (criterion 153). Criterion 156's key list should say so.
3. **Criterion 152:** Group by tool groups only *ready* runs (CN57). Rough T1, Floor T2, Edge T1
   keeps two tool changes; no grouping can move Edge before Floor.
4. **Criteria 137 and 147:** the height map's 0.25 mm cells (`BASE_CELL_MM`) cannot resolve
   0.05 mm.
   - **The fix.** A test-only constructor, `Grid::with_cell(width, height, cell)`, builds the map
     with a 0.01 mm cell over the test pocket. The app keeps `for_area`.
   - **Alternative.** The tests could compare the toolpath's swept area by exact offsets instead.
   - **Default:** the fine grid. It checks through the same sweep the customer sees.
5. **Criterion 153** (as amended):
   - **The formula.** `R - sqrt(R^2 - z_k^2)` describes the round's surface, not the ring path.
     The tool centre stays r_b from the wall on every level (CN58). Read as a centre offset, the
     formula would put the ball's centre on the wall and gouge it by r_b.
   - **The scallop** is 0 (no step scallop). Step-down only sets how many bites the band is taken in.
   - **The corner.** The test's Floor pass at Offset 0 would clear the corner square. The Edge
     radius pass therefore reserves its corner band from the earlier passes of its Pocket (CN58),
     and the test stays as written.
6. **Criterion 143:** Plunge pecks only when the tool has a Cutting length, which in this slice
   means V-bits only.
7. **Criterion 140:** "finish engagement at most 40 percent" is the measured maximum from the map,
   which is at most the Step-over except where a hole's ridge meets a wall.
