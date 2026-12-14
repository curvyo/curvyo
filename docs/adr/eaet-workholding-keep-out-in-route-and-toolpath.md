# ADR eaet: Workholding keep-out in the route and the toolpath

**Status:** Proposed 2026-12-14 (architect). The spec names it `workholding-keepout`. No
`needs-customer` question: new project content is a feature with a level (ADR dqvc, no
`format_version` bump), and the meaning is the spec's cautious Proposal (Raise over fixtures
only raises rapids). Asked by
[`specs/3q0n-machine-setup-and-jog`](../../specs/3q0n-machine-setup-and-jog/specification.md)
slice 15 (S15-C1 to C13). Builds on
[0049](0049-laser-fixtures-in-the-project-file.md) (fixtures in the project),
[dqvc](dqvc-project-file-features-instead-of-a-version-per-change.md),
[qyhc](qyhc-atc-sequence-and-tool-change-pane.md) (route check, `Obstacle`) and
[5r7c](5r7c-tool-change-description-sequence-and-tool-length.md) (route legs).

## Context

Fixtures are page objects of `0102` stored by `curvyo-document-core` (`manufacturing_fixtures.rs`,
kind as a stored word); their kinds are named in `curvyo-laser-core::fixture_kind` (`Clamp`,
`Stop`, `Screw`, `Pin`, `Holder`, `EngravedGrid`), which `curvyo-cnc-core` cannot see. qyhc
already plans a pure route check in `cnc-core` (`change_route.rs`: `Obstacle`, `obstacles`,
`check`, `LegFlag`) that flags every crossing because no fixture has a height. S15-C11 asks that
the route and the toolpath use **the same** function. Fixtures are in page coordinates, the
route in machine coordinates (qyhc note 33: the work offset is needed).

Options for the check:
- **A. One pure keep-out module in `cnc-core` that qyhc's route check calls** (chosen).
- **B. A second check for toolpaths beside the route's.** Rejected by S15-C11.
- **C. Detours around fixtures.** Out of scope (spec, whole epic).

## Decision

1. **Height in the project** (S15-C1, C2): the fixture node gains `x.curvyo.cnc.fixture_height`
   (`{ mm, origin: "typed" | "default" }`, 0 to 500 mm above the stock's top), and the CNC page
   gains `x.curvyo.cnc.raise_over_fixtures` (bool, written only when the maker changed it); both
   under **one feature `cnc.fixture_height` v1, readonly** in `curvyo-document-core/src/features.rs`.
   Golden `cnc_fixture_height_v1.curvyo`. A file without it opens and writes as today.
2. **Defaults are shown, not trusted** (S15-C2): `cnc-core::keep_out::default_height(kind_word)`
   gives `clamp` 20, `screw` 8, `pin` 0, `stop` 10 mm, `holder` and `engraved-grid` none
   **(Proposal; the spec's toe and strap clamps do not exist, there is one Clamp kind)**. A
   default is drawn as "default" and the check treats it **as unknown** (to the top of the Z
   travel) until the maker types a value or presses "Use"; `origin` records which.
3. **One check** (S15-C4), `curvyo-cnc-core/src/keep_out.rs`, pure:
   ```rust
   pub struct KeepOut { pub id: String, pub name: String, pub footprint: Vec<[f64; 2]>, pub top: Top }
   pub enum Top { Known(MachineZ), Unknown }          // Unknown = top of the Z travel
   pub struct Clearance { pub side: Millimetres, pub above: Millimetres }  // tool radius + 2, + 5
   pub fn crossings(legs: &[PathLeg], keep: &[KeepOut], clearance: Clearance, tol: Tolerance)
       -> Vec<Crossing>;                              // { leg, id, lowest_z, kind: Cut | Rapid }
   ```
   The footprint is grown by tool radius plus 2 mm (the S8-C10 constants), the tolerance is
   0.01 mm. Slice 9 comes first in the epic's order, so **slice 9 creates `keep_out.rs`** with
   every top `Unknown` and qyhc's `change_route::check` calls `crossings`; slice 15 adds the
   heights and nothing moves. Probing legs (ADR 658s) call it too.
4. **Page to machine** (S15-C10): editor-wasm builds the `KeepOut`s with the work offset from
   `Status.work_offset` or the last `ReadPoints` `G54` (qyhc note 33); without one, every result
   is "Not checked", nothing is shown as clear, and Start carries the You row "Fixtures not
   checked".
5. **Toolpath view** (S15-C5, C6): red segments and the count from `crossings` in the CNC
   session; the 3D preview and the Tool change pane draw the keep-out with its height. Cuts that
   enter a keep-out never block writing; Start adds the You row "The toolpath enters <fixture>"
   (`bjx3`).
6. **Raise over fixtures** (S15-C7 to C9): a post-pass in the writer,
   `curvyo-cnc-core/src/gcode/raise_over.rs`, rewrites **only rapids**: a rapid that crosses a
   keep-out below its top plus 5 mm becomes Z up to the highest crossed top plus 5 mm (never
   below the global retract), the XY move, and Z back. Default on when the page has a fixture,
   absent without. A page with no fixture, or none crossed, writes byte-identical output to
   today's goldens (`0161`, S7, S9). A property test parses written G-code and fails on any XY
   rapid or route leg inside a keep-out below its top plus clearance.
7. **Laser** (S15-C3): laser pages ignore the height; laser goldens unchanged.

## Consequences

- No crate, no dependency, no `cnc-core → laser-core` edge (the kind is a word). One project
  feature; `format_version` unchanged.
- S15-C12 (`[sim #56]` crash events) has no runnable target today (ADR g98j).
- Risk: treating defaults as unknown makes Raise over fixtures lift to the top of the Z travel
  until heights are typed; that is the cautious reading of S15-C2 and the product owner may relax
  it at the demo.
