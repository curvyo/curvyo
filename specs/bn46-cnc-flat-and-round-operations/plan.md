# Plan: CNC flat and round operations (Face, Bore, Chamfer, Dogbone slot)

implementer, 2026-12-09, on `story/cnc-pocket-clearing` (the story is added to the open PR of that branch).
Criteria numbers are those of `specification.md`; decisions FR0 to FR9 of `adrs.md`, BN1 to BN16 of `ux-notes.md`.

## Decisions taken here (Proposal)

- **Format.** `main` is at `format_version` 108; 109 (Pocket clearing) is unreleased and in this PR. No second bump:
  format 109 is extended. `build_v109` in `curvyo-editor-wasm/tests/cnc_page_format_v109.rs` gets a new page
  "CNC 13" (index 12) with the four new kinds, so `cnc_page_v109_pockets.nc` and the Pockets page assertions stay
  byte-identical. The damaged variant gains Step-over 0 %, Ramp angle 0, an unknown Area, a Leave of 5 mm, an unknown
  Entry, Width 0, an unknown Side, Ramp angle 0 and an unknown Style on the new page's operations (criteria 14, 24, 31, 40).
- **Option modules.** One `flat_options.rs` (Area, Entry, Ramp angle, Angle, Style, Width as `ChamferWidth`) and `chamfer_options.rs` instead of
  four near-identical `*_options.rs` files; Step-over and Leave reuse `PocketOptions` (restricted per kind by
  `OpKind::pocket_keys`). `operation_options.rs` gives up `read_typed` and `read_tabs` to
  `operation_options_read.rs` and `passes` to `operation_passes.rs` so it does not grow; `chamfer.rs` holds `chamfer_item`, the dispatch is one exhaustive match in `job::item_loops`.
- **Chamfer depth** is derived (`Width / tan(Angle / 2)`) and kept in `OperationSettings::depth`; it stores `width_mm`, not `depth_mm`.
- **Face islands inside holes** (an island within a hole) are treated as part of the grown hole and not faced.
- **Face between unlinked spans** and at each island contour: entered as the first span is (Ramp along the span or the contour's first edge; Plunge goes straight down), so criterion 4's warn holds for the whole Face.
- **Small Bore rings** (radius under 0.5 mm) are chords for the flat turn and for the helix (half turns as sloped `Ramp` chords): CN34 allows no arc under 0.5 mm.
- **Island contours** are cut to the area (`BooleanOp::Intersection` with the outer shapes), and a link between spans is a cut only when no edge of the outlines or grown holes crosses it.

## Helical arcs: quotes per dialect (FR5)

Sources fetched 2026-12-09.
- GRBL: `grbl/motion_control.c` (gnea), comment above `mc_arc`: "axis_linear is the direction of helical travel".
  GRBL M3 and GRBL-STM write GRBL's rules (`specs/t049-cnc-controllers/plan.md`): `Helical`.
- grblHAL: `core/motion_control.c`: "plane.axis_linear is the direction of helical travel": `Helical`.
- LinuxCNC: https://linuxcnc.org/docs/html/gcode/g-code.html, G2 G3: "Multi turn helical arcs are supported and give
  motion useful for milling holes or threads." and the Z word of a helix; incremental IJ is the default: `Helical`.
- Mach3, Mach4, Duet, Smoothie, Masso, UCCNC: no quote found, stay `FlatArcs` (an arc that changes Z is written as chords).
- Generic: `Chords`.

## Tasks (core first, test first)

1. [x] Shared plumbing: four `OpKind`s, `MoveKind::Ramp` (every comparison decided: `arc_fit` joins `Cut` only, `frame`
   counts `Ramp` as a cut, `draw` draws it as a cut stroke without a dot, the rest treats `!= Rapid` as cutting),
   `ArcWords::{Helical, FlatArcs, Chords}`, the test reader interpolates Z along arcs, `entry.rs`, `item_form.rs`
   (criteria 1, 4, 17, 21, 34).
2. [x] Options and storage: `flat_options`, `chamfer_options`, keys per kind, exact key sets asserted
   (criteria 14, 24, 31, 40).
3. [x] Builders and moves: `face.rs`, `bore.rs`, `dogbone.rs`, Chamfer through `profile_moves` (criteria 7 to 11,
   17 to 20, 26 to 28, 34 to 37).
4. [x] Core tests `curvyo-cnc-core/tests/bn46_operations.rs`, goldens `cnc_grbl_face.nc`, `cnc_grbl_face_work_area.nc`,
   `cnc_grbl_bore.nc`, `cnc_generic_bore.nc`, `cnc_grbl_chamfer.nc`, `cnc_grbl_dogbone.nc`; twelve-format read-back of
   the Bore; helical arcs on the virtual GRBL (`tests_bn46.rs`); the goldens stream to their end through the connector
   (nightly list). Areas are checked on the test's own fine raster (`support/swept.rs`), not on `Grid::with_cell`
   (criteria 9 to 13, 19 to 23, 28, 30, 36 to 39).
5. [x] `curvyo-editor-wasm`: work-area item (`Family::ambient`), Face alone and plain-press rules, Area switch and tick
   in one step, skip warn lines, centre-cut line, looks, v109 golden extended, budgets `cnc_flat_budget.rs`
   (criteria 1 to 7, 14, 15, 24, 31, 32, 40, 41, 45).
6. [x] Frontend: expander key `curvyo.mill-kinds-row2`, glyphs, rows (`FlatBody.tsx`), bars (criteria 1, 47).
7. [x] Gate.

## Not built or built differently

- **(Proposal)** One `flat_options.rs` and `chamfer_options.rs` instead of FR1's four options modules, and the
  `face_item`, `bore_item`, `dogbone_item` and `chamfer_item` builders; `work_area_item` lives in `face.rs`.
- **(Proposal)** Chamfer follows V-carve's step-down rule under a Material source (one pass, step-down = its depth);
  its feed is not limited by Z.
- Modules over 500 lines that grew: `curvyo-editor-wasm/src/session/cnc/job.rs` (527 to 555, the work-area item and
  two small helpers), `curvyo-render-core/src/operation_symbol.rs` (995 to 1006, the four `Glyph` variants; their
  drawing is in `cnc_flat_symbol.rs`), `frontend/src/components/panel/FamilyBody.tsx` (1249 to 1270; the fields are in
  `FlatBody.tsx`). `view_json.rs` (744 to 712), `effect.rs` (627 to 606) and `operation_options.rs` (560 to 474) got smaller.
- The Face is not checked in a browser: Face alone in the Select bar depends on `SelectToolbar` drawing the Operation
  group with nothing selected.

- The height-map tests on `Grid::with_cell` (criteria 12, 23, 29, 38) are not written; the same facts are measured on the
  test's own raster of swept cells, which is independent of the builder's material model. Chamfer's sloped face (29) is not measured.
- Chamfer's Width has no `aria-describedby` on the depth line (the shared Value field takes none).
- Frame and rebuild budgets of criteria 15, 32 and 41 are not measured (only the builds, which run in the `budget` binary, release, nightly).
- Criterion 44: a Pocket has no cutting-length warn in the code, so Bore has none either.

## Follow-ups (b2jm row 1, Frage s40h default A, 2026-12-12)

1. [x] Criterion 29: `c29_the_chamfers_sloped_face_rises_in_a_straight_line_on_the_height_map` (`curvyo-cnc-core/tests/bn46_followups.rs`). It runs the real Chamfer job through `MapJob` and `MapBuild` and compares each cell centre with the exact line within 0.05 mm. The grid's 0.25 mm cells do not matter there, so no `Grid::with_cell` is needed.
2. [x] Criteria 15, 32, 41 frame budgets in `curvyo-editor-wasm/tests/cnc_flat_frame_budget.rs` (`budget` binary):
   - a frame without an edit on a Face of 100 compound shapes, 1,000 Chamfer items, 1,000 Dogbone slots and 1,000 Bore circles;
   - a Step-over and an Angle change of one 200 x 200 mm Face (Proposal: the criterion names no area, and 300 mm does not fit the default page);
   - a Width change of the 1,000 Chamfers;
   - one move-drag step of a slot and of a circle.
3. [x] `0161` criterion 143 and `bn46` criterion 44: `cutting_length_line` (`cutter_checks.rs`) is in the output group's numbers lines. Test: `c143_a_pocket_deeper_than_the_bits_cutting_length_warns`. Pocket and Bore take no V-bit, so no session test can reach it.
4. [x] Criterion 12: an island inside a hole is faced. `grown_holes` offsets every outline below the top level reversed, so the hole less its islands is grown. The island joins the clip area, and a contour may be a hole of the clip. Test: `c12_an_island_inside_a_hole_is_faced_and_gets_its_own_contour` (`face_tests.rs`, split from `face.rs`).
5. [x] Splits, behaviour-preserving:
   - `session/cnc/job.rs` 588 to 360, with the run cache in `job_run.rs` (251);
   - `operation_symbol.rs` 1006 to 408, with `kind_symbol.rs` (344) and `stitch_symbol.rs` (272).
   The `docs/technical-debt.md` entry is removed.
6. The `unmeasured` key of `service.json` belongs to `zxzg`'s Cut metres counter, not to frame budgets. Nothing here uses it.

Not run: the frame budgets in release. A release build of the workspace did not finish within 580 s in this checkout, so the numbers are measured by the nightly performance job. In debug the frames without an edit took 3 to 38 ms, the rebuilds 63 to 497 ms and the move steps 44 to 55 ms. `0161`'s `c32_a_thousand_profile_items...` passes the same budgets in release at night. In debug on the same machine it measures 27 ms frames, 51 ms move steps and a 458 ms diameter rebuild, about the same as these, so they are likely to pass; the nightly job decides.

