# ADRs for CNC flat and round operations (Face, Bore, Chamfer, Dogbone Slot)

Architect, 2026-12-09, for criteria 1 to 47 of `specification.md` as it stood on 2026-12-09 (Frage
npax A; x39a and m484 on their defaults A). Everything is a **(Proposal)** unless it quotes a
criterion, an ADR or a customer answer.

**No new ADR.** This story adds no crate, no dependency, no trait, no `unsafe` and no
document-core change. Operation kinds are process data under ADR 0033 §3 and ADR 0046 §1. The
third arc word (FR5) is one more field value in ADR g7d3's descriptor table, which is that ADR's
own rule. The decisions below amend feature notes of `0161` and `hhhm`, listed at the end.

## ADRs this feature depends on

- [ADR 0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md): `curvyo-cnc-core`
  (§2), the format rule (§6) as amended by `0159` S1 and `0161` CN56 (one bump per final PR).
- [ADR 0046](../../docs/adr/0046-laser-operations-record.md): operation nodes with `op_kind`,
  `op_options` and `op_settings`, and `member.` keys. An operation without members was already
  valid; FR4 only gives it a meaning for Face.
- [ADR 0003](../../docs/adr/0003-geometry-kernel-booleans-offsetting-vcarving.md) §4: offsets
  through `curvyo-geometry-core` (Face islands, Chamfer).
- [ADR g7d3](../../docs/adr/g7d3-machine-type-extension-points-are-descriptor-tables.md): the dialect
  table that FR5 extends.
- `specs/0161-cnc-output/adrs.md` CN3, CN11, CN15, CN20, CN34 to CN37, CN44, CN52, CN56;
  `specs/hhhm-cnc-materials/adrs.md` MR8.

## Feature-local decisions

**FR0. Order with `0161` slices 12 to 14.** These slices are being built now in the same
files: `operation_options.rs` (555 lines), `job.rs` (499), `pocket_options.rs` and `tools.rs`.
- **Start.** bn46 starts after slices 12 to 14 are committed on this branch, and it ships inside the same PR (#656), sharing its format 109.
- **Split first.** A `refactorer` commit comes before any bn46 code, with every golden
  byte-identical. It moves the drill pecks (`drill_moves`) and the nearest-next order
  (`nearest`) out of `job.rs` into `job_passes.rs` (`pocket_moves` was already in
  `job_pocket.rs`), so `job.rs` keeps the dispatch and gains only one match arm per kind.
- **The Adaptive helix of CN54.** Slice 13 writes it as chords: criterion 88 still forbids
  arcs that change Z there. Switching it to the helical arcs of FR5 would re-cut
  `cnc_grbl_adaptive.nc`, so that is not part of bn46.

**FR1. Kinds, modules and stored keys** (criteria 1, 14, 24, 31, 40).
- **`OpKind`** gains `Face`, `Bore`, `Chamfer` and `Dogbone`, appended to `ALL` after
  `VCarve` (the Select bar's order).
  - Their keys are `face`, `bore`, `chamfer` and `dogbone`; labels "Face", "Bore", "Chamfer",
    "Dogbone Slot".
  - `takes`: Face flat; Bore flat and ball; Chamfer V-bit; Dogbone flat.
  - A `const fn step_over_default` per kind gives Face 50 %, Bore 40 % and Dogbone 40 %.
    `step_over` stays in `PocketOptions` and is not moved now.
- **Modules** in `curvyo-cnc-core`, each pure, wasm32 and under 500 lines:
  - **Builders:** `face.rs`, `bore.rs`, `chamfer.rs` and `dogbone.rs`. Each makes its item's
    loops and emits its moves, as `vcarve` does.
  - **Options:** One `flat_options.rs` (`FlatOptions` in `OperationSettings.flat`: Area, Entry,
    Ramp angle, Angle, Style, Width) and `chamfer_options.rs` (the Width's bit-dependent limit and
    depth). Step-over and Leave stay in `PocketOptions`.
  - **Shared:** `entry.rs` (FR6) and `item_form.rs` (FR7).
  - **Rejected:** a trait over the kinds. `job.rs` dispatches through one exhaustive match, as
    for the four built kinds.
- **`ItemLoops`** gains `Raster` (Face), `Bore` and `Slot` (Dogbone). Chamfer reuses `Loops`.
- **Skips.** `OperationReport` gains one field, `skipped: Vec<(usize, Skip)>`, with
  `Skip { OpenPath, NotCircle, NoRoom, TooSmall, NotRectangle, Narrow }`. The count selects the
  items (criteria 3, 45). A Chamfer's vanished offset is `TooSmall`, a warn, never Profile's
  blocking `TooNarrow` (criterion 26).
- **Stored.** `op_kind` holds the key. `op_options` holds exactly the keys of criteria 14, 24,
  31 and 40, always written, one spelling per value:
  - `area`: `work_area` or `shapes`;
  - `entry`: `plunge`, `ramp` or `helix`;
  - `style`: `inline`, `side` or `minimal`;
  - `side`: Profile's spellings `outside` and `inside`;
  - `direction`: the existing spellings.

  Feeds stay in `op_settings`, as for every kind. A missing key reads as its default, and an
  unknown or out-of-range value as the default with a notice (S1).
- **Bump: one per final PR** (CN56).
  - If slices 1 and 2 ship in one PR, they take one number. If slice 1 ships alone, each slice
    takes its own.
  - The number is the next free one at merge and is not guessed here.
  - **A build before refuses the file.** S1's rule is that new `op_kind` values and new options
    take a bump; S1 sets this rule, not a misread found in today's reader.
  - bn46 extends format 109, which is not on main. A 109 file from an earlier build of this
    branch holds none of the new kinds and reads unchanged.
  - **No other format changes:** no new tool kind, and no change to the tool record, the CNC
    profile record, the material record or the library list.
- **Goldens.** `cnc_page_v<N>.curvyo` and its damaged variant gain the operations of criteria
  14, 24, 31 and 40. Every earlier golden stays byte-identical (criterion 43).

**FR2. Face** (criteria 6 to 13).
- **Centre region.** The tool centre may go anywhere in the filled region's outer area (CN11),
  except its holes grown by r: `offset(holes, +r)`, through geometry-core at 0.01 mm. The outer
  edge is not inset (Frage x39a A).
- **Lines.**
  - The count is n = ceil(width across / (Step-over x D)) + 1 lines, equally spaced, the first
    and last on the area's extreme edges.
  - Each line is clipped to the centre region with **inclusive** spans, so a line lying on a
    collinear edge is kept. A test covers criterion 9's 50 x 30 mm case.
  - The scan is Face's own, in `face.rs`. The laser's `job_hatch` is not used: its lines start
    half an interval inside the area, its rules are ADR 0064's, and cnc-core must not depend on
    laser-core (S3).
- **Order.** Zigzag: the lines in order across the area, alternating direction. A link between
  two spans is a cut when it lies in the centre region, else a retract and a rapid (CN15).
  After a retract, a span or an island contour is entered as a level's first span is: by the
  Entry along itself, never by a straight plunge on Ramp. Island contours are clipped to the
  area.
- **Levels.** CN3's levels. Each level starts at its first span's start, with the FR6 entry.
- **Ramp then back.** After the ramp reaches the level, the tool cuts back to the line's start
  at depth, then runs the whole line. The ramped stretch is then cut flat too; without that,
  criterion 12 fails at a step-over above 50 % (finding 1).
- **Island contours.** Raster lines alone leave material on an island's face between two lines.
  That point is sqrt(r² + (s/2)²), about 1.12 r at 50 %, from the nearest line end, and the link
  across the grown island retracts. So each level ends with one contour per hole on
  `offset(hole, +r)`, which is CN15's first ring restricted to the holes.
  - Test: a 50 x 30 mm area with a 10 x 10 mm island, checked as criterion 9.
  - FR9's 100-shape probe counts these contours.
- **No arcs.** `fitted` is false for Face, so the file is `G0` and `G1` only by construction
  (criterion 13).

**FR3. Bore and Dogbone in closed form** (criteria 17 to 20, 34 to 37).
- **Rings without offsets.** The rings of a circle are circles, and the rings of a rectangle are
  rectangles. Both are computed directly with CN15's ring rule, including its last ring at -r.
  - A test checks them against `pocket_rings` on the same shape, within 0.01 mm.
  - This keeps criterion 41's 1,000 items far inside the budget.
- **Bore.**
  - **Rings.** The wall ring radius is rho0 = R - r - Leave, then rho0 - k x s.
  - **Room.** The room test is rho0 >= 0.05 mm (criterion 17 with Leave included); a Bore with
    less room is skipped as `NoRoom`.
  - **Level order.** Per level: the helix down on the wall ring (FR6), then **one flat full turn
    of the wall ring at the level**, then the inner rings inward. Each ring is linked to the
    next by a radial cut, which lies in cleared material.
  - **Arcs are emitted directly.** Bore's moves carry their `ArcTo` themselves, two half-turns
    per circle, and bypass the fit (`Fitter::joins` rejects a move that has an arc).
  - **On the µm grid.** The centre and the start are snapped to the 0.001 mm grid, and each
    half-turn's end is the start mirrored through the centre. The written radii are then equal
    exactly, so GRBL's 0.005 mm arc check never fires.
  - **Small rings.** A ring under 0.5 mm radius (CN34's range) is emitted as straight moves within
    0.01 mm.
  - **Direction.** Its sense is Pocket's (`directed` with Inside).
- **Dogbone.**
  - **Rings.** The rings are rotated rectangles. Each of the four excursions is a cut at the
    level's Z, from C0 to the style's relief point and back, on the outermost ring.
  - **No arcs.** Every move is straight, so nothing is fitted (finding 4).
  - **After the ramp.** The ring at depth runs one full loop from where the ramp reached depth, so
    the ramped stretch is cut flat, as in FR2.
- **Bore's cache** compares Leave and Step-over. Leave moves the wall ring, so UX BM10's default
  holds (criterion 5 wins over criterion 23's "and Leave").
  - **Skips.** A slot narrower than D is skipped as `Narrow`.

**FR4. A Face on the work area** (criterion 7).
- **Stored.** `area` = `work_area`, and the operation holds no `member.` keys.
- **Read default: `shapes`.** A missing or unknown `area` reads as `shapes` (with a notice
  when unknown), so a Face never mills the whole page by accident.
- **Members win.** A `work_area` Face that has members after a merge reads as Shapes. The read
  rewrites nothing (ADR 0046 §3, finding 2).
- **The item.** `curvyo-cnc-core::face::work_area_item(page)` returns the page rectangle as one
  closed `ItemOutline`. The editor's `cnc_job` appends it as the operation's only item, with
  node `None`. `item_nodes` is already `Vec<Option<NodeId>>`.
  - The row's item count stays 0, and the word "Work area" is the UX's.
  - `outside_page` skips the item.
  - The work-area check already counts the page edge as inside (`EDGE_TOLERANCE_MM` 0.01 mm), so
    criterion 9 holds.
- **No item-driven reader breaks.**
  - The Operations view draws the band from the item's loops, keyed by outline in the per-item
    cache (CN20).
  - Hit-testing and selection use nodes, and a `None` node has none.
  - Not-assigned counts are leaf-based and unchanged.
- **Assigning.** Assigning an item to a Work area Face writes `area` = `shapes` in the same commit
  (one undo step).

**FR5. Helical arcs** (criteria 21, 22; lifts CN34's "never arcs" for Bore's helix only).
- **In the job.** A helix half-turn is one `Move` of the new `MoveKind::Ramp`, with `arc:
  Some(..)` and a falling Z, at most 180 degrees per move.
  - **Already handled:** the writer's `arc()` writes the Z word, `chords()` interpolates Z,
    `arc_length` counts dz, and `arc_segments` moves Z linearly. The view's chords, the readout
    and `plan_time` use the same segments, so time and position agree by construction.
  - **Virtual GRBL.** `parse.rs` `arc_action` already accepts a Z word on `G2` and `G3`. GRBL
    1.1's `mc_arc` moves the linear axis evenly, so `virtual_grbl` needs only tests
    (`tests_bn46.rs`): helical arcs run to their end and the tracked position is within 0.01 mm.
  - **Height map.** It already sweeps sloped chords, and a flat tool on a sloped segment has the
    closed form of CN44.
- **`ArcWords` gets a third value.** Today it is `Arcs | Chords`. It becomes:
  - `Helical`: `G2` and `G3` with the Z word;
  - `FlatArcs`: arcs at constant Z only; an arc that changes Z goes through the existing
    `chords()`;
  - `Chords`: Generic.

  The writer reads the field and never compares a dialect (g7d3). No earlier job has an arc
  that changes Z, so every golden stays byte-identical (criterion 43).
- **Per dialect.** `Helical`, quoted in `plan.md`: GRBL (GRBL M3 and GRBL-STM inherit it),
  grblHAL and LinuxCNC. No quote found, so `FlatArcs`: Mach3, Mach4, UCCNC, Masso, Smoothie and
  Duet.
  - **Generic:** `Chords`, as criterion 26 has it.
- **Moves are `Ramp`, not `Plunge`.** The new `MoveKind::Ramp` is a `G1`, `G2` or `G3` with XY
  motion and a falling Z, at the Plunge feed. Ramp legs use it as well.
  - **Rejected: `Plunge` with XY motion.** `cnc/draw.rs` draws every plunge as a dot plus an
    entry ring, while criterion 5 wants sloped moves.
  - **Consumers:**
    - the view draws `Ramp` as a cut stroke, with the plunge dot only at a Ramp that follows a
      rapid, so the dot still marks where a pass starts (UX 4.3);
    - `frame.rs` treats it as a cut;
    - `canned.rs` never sees it (Drill only);
    - the editor's feed map gives it the plunge feed.
  - **Comparisons the compiler does not catch.** The plan's first task lists every `== MoveKind::`
    and `!= MoveKind::` test of `Cut` and `Plunge`, for example `draw.rs` (painter close, pass-1
    arrows), `checks.rs` and `height_map/job.rs`, and decides each for `Ramp`.
- **The test reader.** `gcode_read::points()` puts `to[2]` on every chord. It must interpolate Z
  along the sweep, otherwise criterion 21 fails on every dialect that writes arcs (amends CN37).
- **Tolerances.**
  - Helix moves are on the µm grid (FR3).
  - Chords of a Z-changing arc stay within 0.01 mm (`FLATTEN_TOLERANCE_MM`; the Z deviation of a
    chord is below its XY sagitta).
  - Read-back: within 0.01 mm on every one of the twelve formats.
  - Planner time: equal by construction, and within 1 % against the virtual GRBL.

**FR6. Entry as shared data** (criteria 4, 10, 20, 37).
- **`entry.rs`.** It holds:
  - `Entry { Plunge, Ramp, Helix }` and the newtype `RampAngle` (1 to 20 degrees, default 3);
  - the pure moves: `ramp_legs(a, b, from_z, to_z, angle)`, back and forth on a straight segment,
    the last leg ending exactly at to_z;
  - `helix(centre, rho, start, from_z, to_z, angle, clockwise)`. Its number of turns is
    ceil(drop / (2 pi rho tan angle)), as half-turn `Ramp` moves.
- **Allowed per kind.** `OpKind::entries()`: Face Ramp and Plunge; Bore Helix and Plunge; Dogbone
  Ramp and Plunge; Chamfer none, since it always plunges with a V tip (criterion 28). A known
  value that is not allowed (`helix` on a Face) reads as the default with a notice.
- **Profile, Pocket, Drill and V-carve gain nothing now** (Out of scope). A later slice calls the
  same functions and adds its own `entry` key then, so no option is speculative.
- **Dogbone ramp.** Dogbone ramps on the longest side of the outermost ring, which matches
  criterion 37's test of 16.825 mm and 4 legs (finding 3).
- **Centre cut** (amends MR8).
  - `OperationSettings::enters_by_plunge()` is true for Profile, Pocket and Drill, and for Face,
    Bore and Dogbone on Plunge.
  - `centre_cut_line(tool, plunges: bool)` reads it instead of matching on the kind.
  - Ramp and Helix never fire the line.
  - The flute-form lines of criterion 9 gain Bore and Dogbone (criterion 4).

**FR7. Shape recognition: `curvyo-cnc-core/src/item_form.rs`** (criteria 17, 34).
- **Structural, on page-space outlines.** The job sees only page-space `ItemOutline`s, after
  rotation, clones and placed pages. The match works on anchors and handles, not on sampled
  points. The tolerance is `FORM_TOLERANCE_MM` = 0.01 mm.
- **The item has exactly one closed outline**, then:
  - **Circle:** 4 cubic segments whose anchors lie on one circle, with tangent handles of length
    `KAPPA` x r (document-core's `primitive_outline` builds it this way). An ellipse, an ellipse
    arc and a Rounded ellipse fail this.
  - **Regular polygon:** at least 16 straight segments, the vertices on one circle and the sides
    equal. Bore cuts the circle through the vertices.
  - **Rectangle:** 4 straight segments, opposite sides equal and the diagonals equal; any
    rotation. A rounded rectangle has curved segments and fails.
- **Rejected.**
  - **Reading the primitive from document-core.** The primitive and its composed transform
    would have to be carried through the output walk for clones and placements, for the same
    answer.
  - **A least-squares fit on samples.** The `KAPPA` circle is off by about 2.7e-4 x r, which
    passes 0.01 mm above r = 37 mm, and a fit would accept hand-drawn shapes.

**FR8. Chamfer** (criteria 26 to 30).
- **Loops.** `profile_loops(outlines, side, tip / 2)`. With Tip 0 the offset is skipped and the
  loops are the outlines themselves. The plan's first task checks that `radius` 0 gives that.
- **Depth.** z = Width / tan(A / 2). One pass by default; a typed step-down gives CN3's passes.
- **Moves.** The plunge enters at the path start, and the moves go through `push_loop`.
- **Arcs.** `fitted` is true, so the arcs are fitted at constant Z (criterion 30).
- **Look.** The band is CN20's V-bit band. The cache compares Width, Side, Tip and Angle.

**FR9. Budgets** (criteria 15, 32, 41; release, thread CPU time). All are confirmed.
- **Confirmed on a condition.** These two are timed by the plan's first task:
  - Face of 100 compound shapes within 150 ms (one hole offset per item, then the scan);
  - Chamfer of 1,000 items within 150 ms (one offset at Tip / 2 plus the band, about CN13's
    cost).

  If one takes more than 80 % of its budget, the lead brings the numbers to the architect.
- **Rebuild on a Step-over or Angle change (100 ms).** The grown-hole region is cached per item,
  so only the scan runs again.
- **Fine-grid tests** (criteria 12, 23, 29 and 38) use `Grid::with_cell` over the item's bounding
  box grown by r.
  - The cell is 0.02 mm: walls within 0.05 mm need a cell of at most 0.025 mm, and the floor
    tolerance is a Z tolerance.
  - A test that runs 10 s or more goes to the nightly profile (`docs/guides/test-suite.md`).
- **Goldens.** The goldens are the spec's own:
  - `cnc_grbl_face.nc`, `cnc_grbl_face_work_area.nc`, `cnc_grbl_bore.nc`, `cnc_generic_bore.nc`,
    `cnc_grbl_chamfer.nc` and `cnc_grbl_dogbone.nc`;
  - `cnc_page_v<N>.curvyo` and its damaged variant.

  The twelve-format read-back of criterion 21 is a test on in-memory text, not twelve files.
  `g_a_every_dialect_has_its_goldens` is unaffected.

## Amended notes (back-pointers for the lead to add in those files)

- `0161` CN34: the fit is unchanged. A builder may emit arcs itself, and Bore's helix moves change
  Z (FR5).
- `0161` CN7: `MoveKind::Ramp` is drawn as a sloped stroke.
- `0161` CN37: the reader interpolates Z along arcs.
- `hhhm` MR8: the centre-cut line reads `enters_by_plunge()`.
- `docs/guides/adding-a-machine-type.md` recipe A: the `arcs` field now has three values.

## Findings for the PO (each with its default)

1. **Criterion 10.** "the rest of the line is cut at Z-1": the ramped stretch is cut again flat
   (FR2), or criterion 12 fails at a Step-over above 50 %. Default: cut back, then cut the line.
2. **Criterion 7.**
   - A missing or unknown `area` reads as Shapes; only the creation with nothing selected writes
     `work_area`.
   - A merged `work_area` Face with members reads as Shapes.
   - Default: as written here.
3. **Criterion 37.** "first straight side" reads "the longest side of the outermost ring", which
   matches its test. Default: the longest.
4. **Criterion 39.** A rectangle's rings and its excursions are all straight, so a Dogbone writes
   no arc. Default: read as "`G1` moves". Criterion 36's Side style is straight as well.
5. **Criteria 17 and 34.**
   - Recognition is structural (FR7), so a path that is exactly a 4-cubic circle, a regular
     16-gon or a rectangle is accepted as the primitive is.
   - Default: accept (permit over refuse); the skip texts stay.
6. **Criteria 17 and 20.** The room test includes Leave (R - r - Leave >= 0.05 mm). At 0.05 mm of
   room, a 3 mm step-down at 3 degrees needs about 182 helix turns per level, which is
   effectively a plunge for a cutter without a centre cut.
   - Default: as specified (permit).
   - The PO may add a minimum helix radius, for example 0.25 x D, below which the line "Hole too
     tight for a helix: pre-drill" warns.
7. **Criteria 9 and 127.** A Work area Face with a smaller stock fires "cuts outside the stock".
   It is true, so default: the warn stays.
8. **Criterion 12 contradicts Frage x39a A.** With the tool centre on the edge, the cutter takes
   a band r wide outside a Shapes area, and more at concave outer corners. So "the material
   outside the area is untouched" cannot hold.
   - Default: read it as "outside `offset(area, +r)` is untouched, and islands are untouched".

UX notes (`ux-notes.md`, same date): no conflict with FR1 to FR9. BN6 (Shapes to Work area
releases the items) and BM10 (the look follows Leave) are taken as above.
