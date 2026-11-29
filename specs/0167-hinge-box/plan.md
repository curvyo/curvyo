# Plan for the hinge box, slice 1

Implementer, 2026-11-29, against `story/hinge-box` at `f19c3dcdb` (shared `fields/` built).

## Affected crates/modules

- `curvyo-generators-core`: new `src/hinge_box/` (`mod.rs`, `schema.rs`, `clamp.rs`,
  `walls.rs`, `pivot.rs`, `band.rs`, `tests.rs`); additive changes in `manifest.rs`, `lib.rs`,
  `values.rs` (`limit_degrees`), `plate.rs` (`Edge::Runs` for an edge with both a tab and
  notches), `part_layout.rs` (`place_rows`, three rows), `fields/slits.rs` (`rows` with a
  condition), `fields/hollow.rs` and `fields/seat.rs` (optional conditions). New tests
  `tests/hinge_box.rs`, `tests/shared_fields.rs`; four goldens; snapshot gains the kind.
- `curvyo-ui-core`: `instance_view.rs` (detachable kinds, part names per kind),
  `instance_warnings.rs` (`unknown_hinge`).
- `curvyo-editor-wasm`: `session/generators/parts.rs` (part name by kind), CPU-time tests, the
  segment lists of two session tests.
- `frontend`: `GeneratorsBar.tsx` and `LayerRow.tsx` glyph `PackageOpen`.
- Docs: spec status and the hollow Proposal, ADR 0106 Accepted, ADR index, design system rows.

## Tasks

- [x] 1. Schema: kind `hinge-box` between Gear and Rounded box, groups Size, Material, Hinge,
      Lid, Joints, Layout, Advanced from `fields/`; own rows `hinge`, `hinge_angle`,
      `hinge_radius`; snapshot gains the kind only (AC 1, 2, 3, 14, 16).
- [x] 2. Criterion 16 test `tests/shared_fields.rs` with the named exemptions (AC 16).
- [x] 3. Pin geometry `pivot.rs`: axis, tail, stop, lid with pins, bearings, discs; tests for
      a, L, delta, the stop sweep and the fits at 1.5, 3, 6 mm and kerf 0, 0.2 (AC 7, 8).
- [x] 4. Walls and frame `walls.rs`: the Box plates per hinge, ring tabs into the side walls
      only, notches 2t clear of the Band side tab; mating tests (AC 9, 15).
- [x] 5. Band lid `band.rs`: back leaf 5t + j (spec criterion 5), band theta (r + t/2), free
      leaf; slits only in the band; fingers into the back wall, one side tab notch per side (AC 5,
      6, 9).
- [x] 6. Clamps `clamp.rs`: thickness 1.5 to 6, Pin angle 110 to 150, Band radius bounds and the
      depth raise, hollow, Box joint clamps; hidden Band values never read for Pin (AC 3, 8, 10,
      11, 12).
- [x] 7. Layout in three rows, handles, Draft, Scale, part keys per hinge and frame (AC 4, 13).
- [x] 8. Goldens: default Pin, Pin 150 degrees with kerf 0.2, default Band, Band Wave r 6 at 180
      degrees (AC 17).
- [x] 9. Shell: Detach for this kind with its part names, `unknown_hinge` sentence, segment and
      layer glyph `PackageOpen` (AC 1, 13).
- [x] 10. CPU budget: a Band box with at least 400 slits and the default Pin box, 100 ms thread
      CPU each (AC 12).
- [x] 11. Docs: spec status and Proposals, ADR 0106 Accepted, index, design-system rows.

## Validation

Unit tests in `hinge_box/tests.rs` for the pin formulas against the ADR table, the stop sweep in
0.5 degree steps, the fits after the kerf offset; integration tests in `tests/hinge_box.rs` for
parts, mating, simple polygons, the hidden-value round trip and the clamps; four goldens; the
schema snapshot and every existing golden byte-identical; `cargo build -p
curvyo-generators-core --target wasm32-unknown-unknown`; the CPU test in release. Criterion 18
is the customer's laser.
