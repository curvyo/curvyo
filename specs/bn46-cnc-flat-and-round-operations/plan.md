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
