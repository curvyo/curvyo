# ADRs for laser job quality (job analysis, one sweep across objects, acceleration, Passes)

Architect, 2026-12-06. Covers slices 1, 3 and 4 of `specification.md` (draft of 2026-12-06,
Fragen 541 to 543 answered) and the engrave part of slice 5's candidate fixes; slice 2 (rapids,
the controller's `$` values read-only) only where it touches the estimate (J2). **No new ADR, no
new crate, no new external dependency.** One new internal dependency edge
(`curvyo-connector-ctl` -> `curvyo-laser-core`, J1). Two format counters move (J3, J4).
Everything below is a **(Proposal)** unless it quotes an ADR, a criterion or a customer answer.

## ADRs this feature depends on or amends

- [ADR 0064](../../docs/adr/0064-laser-job-builder-and-output-writers.md) §5 (order), §6 (hatch,
  overscan), §7 (moves), §9 (plan cache), §10 (Timeline and estimate). **Amended by J2, J5 to
  J10:** an Engrave block with Optimise ON gets a common scan grid, joined runs and one sweep
  across its objects; the estimate takes acceleration into account; Passes of the Engrave kinds
  are expanded in the plan. Option B of "One source for file, view and estimate" ("the tester's
  parser stays test-only") gets a deliberate exception: J1's G-code reader is production code,
  for diagnosis only, and never feeds the view.
- [ADR 0056](../../docs/adr/0056-laser-operation-tools-in-the-project-file.md) §6 (`op_options`
  per kind). **Amended by J4:** one key `optimise` on `engrave` and `engrave_outline`.
- [ADR 0038](../../docs/adr/0038-machine-profile-records.md) and
  [ADR 0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md). **Amended by J3:**
  two acceleration fields in the record (format 9) and in the page copy `mfg_profile`.
- [ADR 0068](../../docs/adr/0068-raster-dot-values-and-dithering.md) §2 and
  [ADR 0069](../../docs/adr/0069-raster-rows-output-and-settings.md): untouched. `scan_lines` is
  shared with `DotGrid::new`; the common-grid anchor is a new parameter only Engrave ON passes
  (J5), so raster goldens do not move. Raster's fixed `GAP_UM` (5 mm) stays; see J6 for why the
  vector rule differs.
- [ADR 0071](../../docs/adr/0071-connector-api-ctl-and-maintenance-mode.md): `curvyoctl` gets one
  offline command (J1). There is no crate `curvyo-ctl`; the spec's criterion 5 means `curvyoctl`
  (binary of `curvyo-connector-ctl`).
- [ADR 0004](../../docs/adr/0004-persistence-and-cross-machine-sync.md) §9 (a build refuses a file
  it would read wrongly) for the format bump of J4.
- [ADR 0011](../../docs/adr/0011-workspace-and-crate-layout.md) §2: new modules in
  `curvyo-laser-core` only.

## What the customer's file says (architect, 2026-12-06, measured with a throw-away script)

The file is Curvyo's own output (`; Curvyo job: Laser 1`, `M4`). Facts that decide the design:

1. **The 1.111 mm lead is today's formula**, not an assumed 50,000 mm/s²: `job_moves.rs`
   `run_out_um` = Overscanning 2 % (the default) × v²/(2 × `RUN_OUT_ACCELERATION` = 1000 mm/s²)
   at v = 20000 mm/min = 333 mm/s. At the machine's real `$120` = 2000 mm/s² the full run-up is
   v²/(2a) = 27.8 mm.
2. **Per-object grids.** Each leaf is hatched with its own first line half an Interval inside its
   own box (`job_plan_leaf.rs` `hatch_unit` -> `job_hatch.rs` `scan_lines`). The burn lines sit on
   4,266 distinct Y values whose steps are 0.1 (the Interval) and 0.014, 0.02, 0.063 ... (the
   offsets between objects). On one common 0.1 mm grid the same area is **1,627 rows** over
   184.7 mm.
3. **A reversal per gap.** A typical row: burn 2.4 mm, run-out 1.111 mm, `G0` back 0.37 mm,
   run-in 1.111 mm, burn, ... with gaps of 0.69 mm between runs.
4. **Time** (whole file, Engrave and Cut; a 2000/1800 mm/s², rapid 20040). At constant feed
   about 560 s. With J2's model (junction deviation 0.01 mm) about **3,160 s**; rest-to-rest per
   straight stroke (45,545 strokes, an upper bound) 3,220 s. The **one-sweep candidate alone**
   (engrave rows only, every gap joined, 10 mm overscan per row end, rest-to-rest per row, which
   J2 matches since row ends are reversals) is about **730 s** (680 s with a 5 mm cap, 900 s with
   the full 27.8 mm); J8 may still pick object by object on this file. The real run time would
   calibrate the model (request below).
5. **The non-burning/burning ratio is not the target.** One sweep crosses the gaps between the
   patches at S0: its non-burning length is 89 m of crossed gaps + 32.5 m of overscan against
   22.5 m of burn, a ratio of 5.4 (today about 6). It is fast because the head never stops, not
   because it travels less. The acceptance numbers (J11) are therefore stops, reversals, Y
   deltas and estimated time; the ratio is reported, not asserted as a goal.
6. **Line rate.** Scan rows of about 0.6 mm segments at 333 mm/s ask the controller for about
   550 G-code lines per second; a 115200 baud serial line carries roughly 450 lines of this
   length per second, and GRBL's planner buffer holds only some 15 to 35 blocks. The head may be
   starved by the line rate, not only by the order. J2 does not model this (its estimate is
   optimistic on short-segment rows); J1 reports the demanded line rate, and the `$I` request
   below tells the buffer sizes. If the line rate is the cause, slice 5 turns to fewer, longer
   lines (joining equal-S neighbours) rather than order.

## Decisions

**J1. The job analysis (slice 1, criteria 1 to 5).**
- **Where the numbers come from: one normalised segment list, two adapters (chosen).** A
  `Segment { from: PointUm, to: PointUm, burning: bool, rapid: bool, feed: FeedRate }` list in
  machine µm. Adapter 1: `gcode_read.rs` (Reads the XY moves of a GRBL G-code text into
  segments), modal `G0`/`G1`, `X`/`Y`/`F`/`S`, `M3`/`M4`/`M5`, `G21`/`G90`; `G20`, `G91`, arcs
  and anything else are counted as "lines not read" and named in the report, never guessed.
  Burning means `G1` with S > 0 after `M3`/`M4`. Adapter 2: `Timeline`'s walk over a `Job`
  (`job_timeline.rs`), so the synthetic acceptance tests measure jobs without writing text.
  `job_analysis.rs` (The numbers of a segment list) computes counts, lengths, the histogram,
  scan lines, feeds, reversals and the J2 estimate; `job_analysis_text.rs` (The analysis report
  as text) prints it. Rejected: **analysis over the `Job` only** (cannot read the customer's
  file, LightBurn's, or a file from an older build: criterion 1 is about a file); **G-code only**
  (acceptance tests would depend on the writer's text, and the preview could never show the
  numbers later).
- **Scan line (criterion 3), defined for the parser.** The scan axis is the axis (X or Y) along
  which most burn length runs. A scan line is a maximal run of consecutive segments, at least
  one burning, each running along the scan axis within 0.1 rad (|across| <= 0.1 × |along|); a
  segment outside that ends the line. Per line: across-coordinate at start and end, largest
  across delta inside the line, X-direction reversals inside the line. Pitch: the most common
  difference between consecutive distinct line positions, grouped with tolerance 0.005 mm; lines
  off that grid (position not within 0.005 mm of a multiple of the pitch from the first line) are
  counted. Other scan angles are reported as "scan angle not 0 or 90 degrees: scan line numbers
  not measured".
- **Extra numbers beyond criteria 1 to 4** (they explain the jitter): count and length of `S0`
  `G1` moves; rest-to-rest strokes (J2); reversals inside scan lines; non-burning/burning length
  ratio; estimated time at constant feed and with J2's model; the G-code lines per second the
  programmed feed demands on scan lines (median and 95th percentile over rows).
- **Command (chosen): `curvyoctl analyse <file> [--accel <x>,<y>] [--rapid <mm/min>]`**,
  offline, no connector, prints text (criterion 5); defaults `--accel 2000,2000` (J3's default)
  and `--rapid` the highest F in the file. `curvyo-connector-ctl` gains a path dependency on
  `curvyo-laser-core` (internal, no licence change; more compile time for a dev binary,
  accepted). Rejected: **a `[[bin]]` in `curvyo-laser-core`** (file I/O in a `-core` crate,
  `CLAUDE.md` §6); **a new `curvyo-laser-ctl` crate** (new crate without need, the lead's
  constraint); **a panel in the app** (UX notes may add it later over the same pure function).
- **Golden** (`CLAUDE.md` §5, every file reader): `curvyo-laser-core/tests/fixtures/gcode_analysis/`
  holds a small hand-written `.gcode` (two objects on offset grids, gaps, `S0` leads, one `G20`
  line) and its expected report text, compared byte for byte. The customer's file never enters
  the repo; its numbers go into the spec by hand (criterion 5).

**J2. One motion model for the estimate, the analysis and the optimiser
(`job_motion.rs`: The time a segment list takes under the machine's acceleration).**
- `Acceleration(u32)` mm/s², an integer newtype (`ProfileValues` and `Job` derive `Eq`).
  Directional acceleration of a move along unit `u`: `min(ax / |ux|, ay / |uy|)` (GRBL's per-axis
  limit; the zero component drops out).
- **Model (chosen): GRBL's own planner, simplified.** Junction speed between two moves by the
  junction-deviation formula with δ = 0.01 mm (GRBL's default `$11`, a constant, no profile
  field); a backward and a forward pass give each move's entry and exit speed; each move's time
  is its trapezoid (or triangle) between them. The job starts and ends at rest; a `Z` move and an
  S change with `laser_mode` off are stops. Linear in the number of moves. Unlimited lookahead
  is assumed (GRBL's finite buffer and the line rate are not modelled; the estimate is optimistic
  on rows of very short segments).
- **Determinism.** The join decision (J6) and the candidate pick (J8) choose the bytes of the file
  from these times, so the model uses only `+ - × ÷` and `sqrt` (correctly rounded on every
  target), never `sin`, `cos`, `pow` or `hypot`: sin(θ/2) of the junction is
  `sqrt((1 - cos θ) / 2)` with cos θ from the dot product (the reason of the comment on
  `Moves::extend`). Native and wasm32 then pick the same candidate on a near-tie. Rejected: **constant
  feed** (today; reversals cost nothing, so criterion 15 would measure nothing and the
  customer's job would read 560 s instead of the order of 3,000 s); **rest-to-rest per straight
  stroke** (simple and right for hatch, whose junctions are 0 or 180 degrees, but a flattened
  curve of a Cut would stop at every vertex and its estimate would explode).
- **The Timeline adopts it** (Frage 548, default A): `Timeline::of` computes times with this
  model; burn and travel lengths are unchanged; the summary keeps "About ..." (criterion 8:
  labelled an estimate). Travel speed is the profile's max feed until slice 2 reads `$110`/`$111`
  (criterion 8). Every displayed estimate changes (longer, closer to the run), so the timeline
  and summary tests change with it, in the slice 3 PR.
- **The optimiser's cost** (J6, J8) is the same function over candidate segment lists; the
  per-gap rule (J6) uses its closed form for one straight run.

**J3. Machine profile: Acceleration X and Y (slice 3).**
- `ProfileValues` gains `acceleration_x` and `acceleration_y`: `Acceleration`, default 2000
  mm/s² each, range 10 to 50,000 (out of range: the field's chip text, as Max feed). The Ortur LM3
  of the customer types 2000 and 1800 (`$120`, `$121`). The job builder reads them only for an
  Engrave block with Optimise ON (J5 to J7) and for the estimate (J2); Optimise OFF and every
  other kind write the same bytes as today.
- **Record format 9** (`machine_profile_file.rs`, `RECORD_FORMAT_VERSION` 8 -> 9): keys
  `acceleration_x_mm_s2` and `acceleration_y_mm_s2` after the focus pulse, always written.
  Formats 5 to 8 read 2000 for both and are not rewritten on read; a format 9 record read by an
  older build is `Newer` and skipped (existing rule, `deny_unknown_fields`). Damaged value in a
  format 9 record: the record is damaged (as every other record field). Goldens in
  `tests/fixtures/` (profiles): a format 9 record round trip, a format 8 record reading the
  defaults.
- **Page copy** (`machine_profile_copy.rs`, `mfg_profile`): the same two keys, read field by
  field, missing or unreadable reads 2000 (ADR 0039's rule). An older build ignores the keys
  (it plans without them), so the copy alone would not need a bump; J4's bump covers it anyway.
- When slice 2 reads `$120`/`$121` from the controller, the job still uses the profile's values
  (the file must not depend on whether a connector answered); showing the read values next to
  the fields is the UX notes' business.

**J4. The Optimise switch in the file (criteria 11, 13).** `op_options.optimise`, a bool, on
`engrave` and `engrave_outline` (the Engrave kinds that hatch; Engrave + Outline is included,
Proposal); every other kind reads it as `KeyOnKind` (damage, ADR 0056 §6). **Absent reads ON; the
key is written only when OFF** (the `0139` L2 rule for non-default keys), so an existing document
stores the same map as before. A build without the key reads `optimise: false` as an unknown key,
that is Damaged settings, and the operation would burn nothing: per ADR 0004 §9 **the document
`format_version` moves to the next free number after main's 102** (103 at the time of writing;
the number is fixed at the final PR). One bump for the whole story, also covering J3's copy keys.
Goldens (`curvyo-editor-wasm` or `curvyo-laser-core` document fixtures): an Engrave operation
with `optimise: false` at the new version; a version-102 document opening with Optimise ON.
Existing job goldens that must keep proving criterion 13 get `optimise: false` in their fixture;
goldens that are meant to show the default are regenerated in the same PR and named in its
Review guide.

**J5. A common scan grid per Engrave block (Optimise ON).** For each hatch set (scan angle, and
scan angle + 90 with Crosshatch) the block's first line lies half an Interval inside the
across-range of **all** hatch areas of the block (main run); every leaf is hatched on that grid
(`k` counted from the block's first line). `scan_lines` gains the anchor as a parameter (the
across-coordinate of line 0); `hatch` (OFF path) and `DotGrid::new` (raster) keep computing
their own, so their output does not move. Rejected: **a page-anchored grid** (stable under
moving other objects, but a single object would no longer get today's half-Interval margin, so
single-object jobs would change for no gain). Coordinates stay integer µm from the same f64
formula (ADR 0064 §2); two spans on one row have the same across-coordinate in µm by
construction.

**J6. Pieces: joined runs on one row (Optimise ON).** On one row (same `k`) all spans of all
objects are sorted along the scan direction. Two neighbouring spans with gap `g` are **joined**
(the head runs on at the burn feed with S0, no stop, no `G0`, no reversal) when the joined cost
is not higher than the split cost, from J2's closed form for straight runs with `a` the
directional acceleration and `d` the overscan length (J7):
`g / v  <=  2 · t_ramp(v, a, d) + t_travel(|g - 2d|, v_rapid, a)`, `t_travel` the rest-to-rest
trapezoid. With the customer's numbers (rapid about equal to the burn feed) every gap on a row is
joined; with a slow burn (F1000) and a fast rapid gaps of a few mm are split. Why not raster's
fixed 5 mm: a fixed length is right for one feed and wrong for the next; the rule above is the
same decision made per machine and feed. A maximal chain of joined spans is a **piece**. With
`laser_mode` off (M3) every S change stops the controller, so nothing is joined (each span is its
own piece) while the common grid and the sweep order still apply.
- In the plan, `PlannedPath` gains `joined: bool` (this span continues from the previous one at
  S0); `job_moves.rs` emits the gap as `MoveKind::RunOut(role)` (laser off at the burn feed),
  run-in only before a piece and run-out only after it. No new move kind: the GRBL writer
  (`G1 ... S0`), the Timeline and the Toolpath view read it as they read an overscan today. The
  doc comment of `RunOut` says "an overscan or a joined gap".

**J7. Overscan with Optimise ON.** Only at the two ends of a piece (J6), along the row, clamped to
the bed as today (`Moves::extend`). Length (Frage 547, default A): `min(v² / (2a), 10 mm)` with
the directional acceleration of J2; the Overscanning % field applies only with Optimise OFF
(today's formula and `RUN_OUT_ACCELERATION`, unchanged). The plan carries the length
(`PlannedRun` gains `overscan_um: Option<i64>`, `None` = today's percent formula in
`job_moves.rs`). Customer's job: 2 × 1,627 × 10 mm = 32.5 m of overscan instead of 57,756 × 1.111
mm = 64 m, the head at 200 mm/s (60 % of F20000) when the burn starts; M4 scales the power with the
speed, so the edge is not over-burnt.

**J8. Order across objects (criterion 12).** Two candidates per hatch set, each a complete path
list evaluated with J2 from the head's position:
- **One sweep:** rows in order across the block (ascending or descending, both directions of
  the first row: four variants, as today's hatch entries), each row's pieces in row direction,
  the direction alternating per non-empty row when Bidirectional is on (base direction on every
  row when off).
- **Object by object:** each hatch unit (leaf) as its own sweep on the common grid, with J6's
  joins inside the object (holes, letters), units in today's nearest order (`nearest_order`).
The cheaper one wins, ties go to the one sweep (criterion 12). Crosshatch's second set follows
the first the same way, entered from where the first ends. Line units in an Engrave main run (a
leaf of only open paths, `Lines::All`) follow the hatch in today's nearest order; the outline run
of Engrave + Outline is unchanged. Not now: **clusters** (one sweep per column of objects); the
customer's file spreads patches across 89 m of crossed gaps, so a cluster candidate may win
there, but it waits for slice 1's numbers on more jobs (`CLAUDE.md` §5, no speculative
options). Cost: linear in spans plus sorting rows; no timing criterion; a test of the
customer-sized fixture (30,000 spans) measures thread CPU time and runs at night if it takes
10 s or more (`docs/guides/test-suite.md`).

**J9. Plan, moves and the plan cache.** The planner (`job_plan.rs` for the dispatch,
`job_sweep.rs`: The rows and pieces of an Engrave block on one grid; `job_sweep_order.rs`: The
cheaper of the one-sweep and object-by-object orders, if `job_sweep.rs` passes 500 lines) decides
grid, pieces, joins, overscan length and order; `job_moves.rs` only turns them into moves.
`plan_block` and `PlanCache::plan` take the machine's motion values (`Motion { acceleration_x,
acceleration_y, rapid: FeedRate, laser_mode }` from `ProfileValues`). `plan_fingerprint` hashes,
for every Engrave-kind block, `optimise` and the Passes of the main and outline sets (J10
expands Passes in the plan in both modes, so a Passes edit must re-plan); for an Engrave block
with Optimise ON also the burn feed of both sets, the Overscanning % and `Motion`, so a speed edit
re-plans that block (accepted: the plan is linear). Other kinds hash as today.

**J10. Passes (criteria 16 to 18, Frage 543).** For the Engrave kinds the plan expands Passes:
`PlannedRun.paths` holds every pass, and `job_moves.rs` stops repeating those runs (it keeps
repeating every other kind's runs).
- **Optimise OFF:** each object (consecutive paths of one node in run order) N times in a row,
  each repeat identical (criterion 16). This is object-major, while today repeats the whole run
  per pass (pass-major): criterion 13 (byte-identical to today) holds for Passes 1 only; for
  N > 1 criterion 16 wins. **PO note: criterion 13 needs "with Passes 1".**
- **Optimise ON:** the J8 candidates are costed with all N passes: the one sweep N times, and
  with Bidirectional on every second pass runs the sweep backwards (last row first, each piece
  reversed) so no travel back is needed; with Bidirectional off every pass runs forward in the
  chosen direction. Object by object: each object N times in a row, by the same rule. Each
  burning path appears exactly N times (criterion 17).
- The outline run of Engrave + Outline is object-major in both modes. **Cut, Score, Cut-out and
  Image keep today's pass-major order** (a cut cools between passes; the spec's Passes slice is
  about engraving).
- Passes 1 with OFF: byte-identical to today (criterion 18). The UI number, preview and estimate
  count all N passes because they read the moves.

**J11. Tests and acceptance numbers (slices 1, 3, 4).** A synthetic fixture built in code (not
the customer's file): **"patch sheet"**, one Engrave operation, F20000, Interval 0.1 mm,
Bidirectional, Overscanning 2 %, acceleration 2000/1800, rapid 20000, `laser_mode` on: six
rounded-rect patches 30 × 20 mm in a 3 × 2 layout 5 mm apart, their Y origins offset by
0.037/0.014/0.063 mm against the 0.1 grid, each with four rectangular holes (five spans per row);
plus one outer ring with an inner shape (criterion 15). Measured with J1 over the built `Job`
(adapter 2), numbers asserted with explicit tolerances (`CLAUDE.md` §5):
1. OFF reproduces today's pathology: distinct row positions > rows of a common grid; reversals
   inside rows > 0; 1.111 mm (± 0.001) leads on every span.
2. ON: all row positions on one grid (largest across delta inside a row 0 µm; lines off the
   pitch 0); **reversals inside a row 0**; `G0` moves inside a row 0; rest-to-rest strokes per row
   ≤ 1 per piece; overscan only at piece ends, each `min(v²/2a, 10 mm)` ± 0.001 mm.
3. Coverage (criterion 14): the burned along-intervals per row equal the hatch spans of that mode
   within 0.01 mm, each covered once.
4. Estimate: ON ≤ OFF with tolerance 0 (criterion 15) on the outer/inner fixture and on the
   patch sheet; the patch sheet's expected ratio is recorded by the implementer from the first
   green run and asserted ± 1 % afterwards (a regression guard, not a target).
5. Ratio non-burning/burning is printed by the analysis and asserted only as computed by hand
   for a one-rectangle fixture (no gap: (2 × overscan + row steps) / burn).
6. Passes: N = 3 gives every burning path exactly 3 times (ON, OFF); OFF repeats are consecutive
   per object and identical within 0.001 mm; Passes 1 OFF equals today's golden byte for byte.
7. Cut unchanged: the existing Cut goldens pass untouched.
Timing tests, if any, measure thread CPU time (`curvyo-editor-wasm/tests/cpu_time/`), never wall
time.

**J12. Slices.** Slice 1: J1 and `job_motion.rs`'s estimate for the analysis (the Timeline
unchanged until slice 3). Slice 3: J2 (Timeline), J3, J4, J5 to J9, and J11 items 1 to 5 and 7.
Slice 4: J10 and J11 item 6. One `format_version` bump (J4) and one record format (J3), both in
slice 3; slice 4 changes no format. Per `CLAUDE.md` §4 slices 3 and 4 may ship as one PR if
slice 3 is not tried alone.

## Questions for the customer (numbers provisional: the PO edits the spec in parallel; next free was 547)

**Frage 547 (OVERSCAN-ON): How long is the overscan at the ends of a joined row with Optimise
ON?** A: the run-up the machine needs, v²/(2a) from the profile's acceleration, at most 10 mm;
the Overscanning % field then only applies with Optimise OFF (recommended, default). B: the
Overscanning % of that run-up in both modes (2 % gives 0.6 mm at F20000 and 2000 mm/s², too
short to reach speed). C: A with a 5 mm cap (a little faster, the burn starts at 140 mm/s).

**Frage 548 (ESTIMATE-ACCEL): Should the time estimate include acceleration?** A: yes, the
controller's way of braking and speeding up from the profile's Acceleration X/Y; every job's
estimate becomes longer and closer to the real run (recommended, default). B: keep constant
feed; Optimise then shows no time gain in the estimate even where the machine runs much faster.

**Request (to add to Frage 540):** how long the job `patches - Laser 1` really ran (minutes), to
check J2's model (about 3,160 s estimated at the machine's own `$120`/`$121`); the controller's
answer to `$I` (its `[OPT:...]` line gives the planner and receive buffer sizes); and whether the
laser is connected by USB serial or Wi-Fi (the line rate, finding 6).
