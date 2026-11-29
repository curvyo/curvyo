# ADRs for the hinge box

Status: Proposed 2026-11-29 (architect), revised the same day for Frage 481 HINGE-TYPE C (both
hinges as a choice). Read against `curvyo-generators-core` at `f33ea7bef` (`fields/`, `plate.rs`,
`wall.rs`, `wall_bands.rs`, `slit_bend.rs`, `footprint.rs`, `contour.rs`, `joint_layout.rs`,
`part_layout.rs`, `boxes/`) and `curvyo-ui-core/src/instance_view.rs`. Decisions marked
**(Proposal)** are the lead's or the architect's and vetoable at the demo. Criteria are named by
topic where the PO's renumbering is pending.

- [ADR 0106](../../docs/adr/0106-hinged-box-generator-with-a-flat-living-hinge-in-the-lid.md)
  (new, Proposed; **number to be reserved on `main`**; file name kept, title now "with a pin pivot
  or a living-hinge band"): decides this feature. One kind `hinge-box` with a Choice `hinge`
  (`pin` default, `band`); the Box body and the Rounded box's seat frame (tabs into the side walls
  only) for both; the Pin geometry (lid, pins, slotted discs, bearings, the tail stop, fits) and
  the Band geometry (the flat slit band in the lid); keys, clamps, part keys per hinge, Detach, what
  an older build does, goldens per hinge, CPU budget; no `format_version` change. Amendment 1: the
  shared `fields/` module (built).
- [ADR 0082](../../docs/adr/0082-generator-plate-joints-corner-rule-and-rounded-box.md): corner rule
  (§1), kerf and clearance (§2), slit pattern and two columns per bend (§6), part keys and Detach
  (§10). Unchanged.
- [ADR 0089](../../docs/adr/0089-generator-joint-options-tabs-on-the-curve-and-joint-layout.md)
  decision 3: `joint_layout.rs` for every finger edge, Box's `finger_width` as Joint size. Unchanged.
- [ADR 0080](../../docs/adr/0080-generated-objects-extension-trait-and-parametric-instances.md) §5
  and [ADR 0034](../../docs/adr/0034-extension-contract-compiled-in.md) §5: a new kind is additive;
  keys and option ids (`hinge`, `pin`, `band`) are file format. Unchanged.
- [ADR 0091](../../docs/adr/0091-qr-and-barcode-codes-extension.md) "Per-part paint": not used.
  [ADR 0105](../../docs/adr/0105-generator-presets-as-a-synced-per-user-library-kind.md): presets
  per kind, one library for both hinges.

## Findings

1. **One kind, a Choice row.** Two kinds would mean two picker entries, two preset libraries and a
   switch that replaces the object; `ShownWhen::Is` already hides the Rounded box's curved rows by
   `top_shape`, so the Band rows hide the same way.
2. **The preview's pin stop does not hold everywhere** (computed from its own construction): with
   the axis 4 mm behind the back wall, the tail's corner passes over the back wall's top from about
   138 degrees at 3 mm, at 6 mm it misses at the default 120 degrees, and the 4.5 mm disc overlaps
   the side wall's face by 0.5 mm. ADR 0106 decision 4 derives the axis: a = max(hole radius,
   the distance that puts the contact t/2 below the wall top); Pin angle 110 to 150 degrees. At the
   default: axis 4.7 mm, overhang 11.5 mm (preview: 4 and 9.4; `preview.md` says "110 to 180").
3. **No new shared code for the pin**: `plate.rs` `Edge::Tabs` makes the pins, `contour.rs` arcs
   and `circle_circle` the bearing hull and the disc; they stay private to `hinge_box/pivot.rs`.
4. **The wrap-round strip of the first spec draft is gone**: no rounded side-wall corner, no
   five-plate strip; the Band lid is the flat band of the first ADR version, unchanged.

## Spec items for the PO (Frage 481 C; H1 to H12, beside items 11 to 16 below)

- H1. **User value and criterion 1:** a flat lid hung by Pin (default) or Band; "the lid is one piece
   with the back wall" and "the lid and the back wall are cut as one strip" go; the default box
   gains Hinge Pin and the frame on.
- H2. **Criterion 2 (rows):** Hinge (Pin, Band), Opening angle (both, 120 degrees; Pin clamped to 110
   to 150, Band 45 to 180), Hinge radius and the four slit rows for Band only; Joint size in
   Advanced as the Box; no rows for pin, disc or bearing sizes (derived from the thickness).
- H3. **Criterion 3 (parts):** per hinge, in order. Pin: Lid, Bottom, Front, Back, Left, Right, Frame,
   two Bearings, two Discs (11; 10 without the frame). Band: Lid, Bottom, Front, Back, Left, Right,
   Frame (7; 6 without). Terms "strip" and "band as quarter circle" replaced.
- H4. **Criteria 4 to 6 rewritten:** Band: lid length = outer depth, band length theta (r + t/2)
   within 1e-6 mm; slits only in the band, none within 2t of a tab; back wall fingered into the
   lid's back strip, one side tab per side wall; all wall corners square. Pin: the lid a plain plate,
   pins t by 4t/3, disc radius 1.5 t with a slot, bearing hole disc + 0.2 mm, lid 0.2 mm in from each
   side; axis, tail and stop as ADR 0106 decision 4 with the stop test (contact on the back wall's
   face at least t/2 below its top, nothing touches before).
- H5. **Criterion 7:** Pin lid edges sit 0.2 mm in from the side walls' faces (running gap), not flush;
   the slot fits the pin with the joint clearance; the running fits do not use Clearance.
- H6. **Criterion 9:** one thickness range 1.5 to 6 mm for both; the radius notices are Band only; the
   Pin angle clamp notice; a 1.5 mm pin is a demo check.
- H7. **Criterion 11:** resize keeps Hinge and angle; Layout rows: lid; five plates; frame (Pin: plus
   bearings and discs); Object to path gives every part.
- H8. **Criterion 13 (goldens):** `hinge_box_default` (Pin), `hinge_box_pin_150`, `hinge_box_band`,
   `hinge_box_band_wave` (Wave, r 6).
- H9. **Criterion 10 (budget):** the 400-slit case is a Band box; a Pin box at defaults in the same
   100 ms.
- H10. **Criterion 14 (demo):** both hinges cut; Pin: does it stop at 120 degrees and stay open, does
    the disc turn freely at the customer's kerf; Band as before.
- H11. **Criterion 15:** the frame stops the lid closing (tabs into the side walls only); the Pin's
    tail is the opening stop; Band has no opening stop. Out of scope: drop "pins" and "a stop that
    limits the opening angle"; keep "metal hinges, magnets".
- H12. **Older builds:** a build without the kind shows the stored outline and refuses a scale; both
    hinge ids ship together; an unknown hinge id reads Pin with a notice.

## Shared fields: refactor plan (ADR 0106 Amendment 1, 2026-11-29; built as `f34f8b485`, `f33ea7bef`)

Frage 474 A and criterion 16. A refactorer executes these on `story/hinge-box` before the first
hinge-box commit, as two commits (the PR holds 1 to 5, `CLAUDE.md` §8; Conventional Commits, scope
`curvyo-generators-core`). **Every commit:** `tests/fixtures/generator_schemas.txt`, every golden
(`box_default`, `rounded_box_*`, `path_box_*`, `gear_default`) and `tests/part_keys.rs` unchanged
byte for byte; `cargo nextest run -p curvyo-generators-core`, clippy, `cargo build -p
curvyo-generators-core --target wasm32-unknown-unknown`. No key, label, range, default, row order,
group or `shown_when` changes; if a step needs one, stop and report.

1. `refactor(curvyo-generators-core): pin the generator schemas, lift the shared readers`
   - First, before any move: `tests/schema_snapshot.rs` writes each kind's groups and rows (key,
     label, tooltip, kind with bounds, step, decimals, automatic, default, `shown_when`, track,
     `initial`) to text and compares with `tests/fixtures/generator_schemas.txt`, generated from
     the current code.
   - Pure moves, imports only: `rounded_box::own` to `Values::own`; the three `raw_mm` to
     `values::raw_mm`; the three `params()` to `schema::flatten(groups())`;
     `rounded_box/layout.rs` to `src/part_layout.rs` (`Piece`, `Placed`, `place`);
     `slit_values_for` to `src/fields/slits.rs` as `read`.
2. `refactor(curvyo-generators-core): shared box fields in fields/`
   - Rows: `fields/size.rs` (one `INNER`, rows with the width default as argument),
     `fields/material.rs` (`thickness(label)`, `kerf()`, `following()`, `FOLLOWING`),
     `fields/joints.rs` (`clearance()`, `advanced(JointSize)` with `Finger` = today's Box row and
     `Tab` = today's `joint_width` row, replacing the Box's loop; `JOINT_PATTERN`, `CENTRED` moved
     from `schema.rs`), `fields/slits.rs` rows (the wall slits and bend tabs rows each optional),
     `fields/hollow.rs` and `fields/seat.rs` rows (conditions as argument; Rounded and Path pass
     today's `LID_ON`, `SEATED`, `HOLLOW_ON`), `fields/gap.rs`. `conditioned` stays in
     `rounded_box/schema.rs`.
   - Readers: `fields/size.rs` Scale edit of the three inner sizes (defaults from the schema rows;
     Box and Rounded); `fields/material.rs` used part thicknesses (Rounded flat, Path);
     `fields/slits.rs` `least_spacing` (three copies) and the slit width, spacing and rows
     automatic reports (Rounded flat, curved top; the path box passes its own spacing value),
     entries in today's order; `fields/hollow.rs` `read` and `limit(widest, deepest)`, callers keep
     computing both; `fields/seat.rs` `ring_limit` and the ring piece from `rounded_box::plates`;
     `fields/joints.rs` the Box joint clamps (j <= smallest, c <= 0.4 j, k <= min(t, 0.4 j)) and
     the finger fit (`Joints::read`, `fit_fingers`, `apply`, the three splits, the used count) from
     `boxes::generate`; the Box's thickness clamp t <= smallest / 2 stays in `boxes/`.
   - `boxes/mod.rs` `Sizes::horizontal` and `wall` become `boxes/plates.rs` functions with an
     explicit capped argument, for the hinge box's bottom and walls.

Not the refactorer's: the criterion 16 test (`tests/shared_fields.rs`, ADR 0106 Amendment 1
decision 5) is an acceptance test the tester writes from the spec; it ships with the hinge-box
commits, with the named exemption table (inner width default, `thickness` label, the curved top's
`shown_when`, per-kind defaults the customer accepts) and Joint size compared by `JointSize`.

Each `fields/` module's doc comment names its group in one sentence ("The slit fields every
slit-bent box shows, from row to used value."); none passes ~500 lines. No trait, no generic, no
flag without two callers (`JointSize` and the two optional slit rows each have both).

## Spec issues for the PO (criterion 16 against today's code)

Criterion 16 asks for equal label, range and default; today's code differs, and changing a
shipped kind is the customer's decision. Defaults keep every shipped kind unchanged:

11. **Thickness label:** Box "Thickness", Rounded and Path "Wall thickness", spec criterion 2
    "Material thickness". A: the hinge box says "Thickness" as the Box, the others stay (default);
    B: all say "Thickness"; C: all say "Material thickness". B and C change shipped labels and the
    accessible names in `GeneratorBlock.tsx` (UX). Recommendation A.
12. **Thickness range:** criterion 9 (1.5 to 6 mm) against the shared row (0.1 to 50). Proposal: the
    row stays shared, 1.5 to 6 is a dependent clamp with its notice; criterion 9 should say so.
13. **Joint size:** criterion 2 says "Finger width (default 2 times the thickness, as the Box)"; the
    Box's `finger_width` is a fixed 6 mm (Log track 0.5 to 50) shown only in Advanced as "Joint
    size" (`0155` criterion 25). Proposal: as the Box exactly; criterion 2 drops the main row.
14. **Defaults:** finger hollow width 20 mm in criterion 8, 16 mm in the shared row; Slit pattern
    Offset in criterion 1, Straight in the shared row; inner width 120 (as Rounded, Box 100).
    Proposal: hollow 16 (shared); Offset and 120 as per-kind defaults on the exemption list.
15. **Key rename** (`finger_width` and `joint_width` into one): not proposed; it would change the
    file format (`needs-customer`). Default: no rename.
16. **The frame (criterion 15):** the Box has none; the Rounded box's seat ring carries over with
    its keys and rules; its tabs enter notches in the two side walls' top edges only, for both
    hinges (the front carries the hollow, the Band's back wall is fingered into the lid; new mating
    test); it stops the lid closing, not opening (ADR 0106 decision 3, Amendment 1 "The frame").
