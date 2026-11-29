# ADR 0106: Hinged box generator with a flat living hinge in the lid

**Status:** Proposed by the architect 2026-11-29 for spec
[`0167`](../../specs/0167-hinge-box/specification.md) (customer 2026-11-29, Frage 473 NEXT-GEN B).
**The number must be reserved on `main` by a chore PR before this lands** (0097 to 0104 are
reserved for the machine families, 0105 is taken). The product choice in Context (which hinge) is
the customer's: KURZ-ID HINGE-KIND, default A; everything else is a **(Proposal)** of the
architect, vetoable at the demo. Not `needs-customer` by topic: no new crate, no dependency, no
contract change in `curvyo-extension-core`, no `format_version` change (a new generator kind is
additive, ADR 0080 §5). Builds on [ADR 0082](0082-generator-plate-joints-corner-rule-and-rounded-box.md)
§1, §2, §6, §10, §11 and [ADR 0089](0089-generator-joint-options-tabs-on-the-curve-and-joint-layout.md)
decision 3 by reference; amends neither. Written against `curvyo-generators-core` at `ce39e2c5f`.

**In plain words (for the customer).** A new generator next to Box and Rounded box: a square box
with finger joints whose lid is one piece with a band of slits across it near the back. The back
strip of the lid is joined to the walls; the band bends when you lift the lid, so the lid opens
like a book and springs back shut. You set how far it opens and how tight the band may bend; the
band's length follows. The Rounded box with Top shape Curved already makes a box whose lid wraps
round the back edge; this one keeps a flat top and square corners.

## Context

- **A hinged lid exists already.** ADR 0082 §11 (Rounded box, Top shape Curved): one strip runs
  over the top (the lid), round a slit quarter bend and down the back; the end plates carry the
  quarter arc. Closed, that band is bent 90 degrees; opening unbends it. For a band of neutral
  length L, closed at 90 degrees, the inner radius is `r = 2L/pi - t/2`, which is exactly
  `corner_radius` there (`footprint::neutral_length`: sweep times (r + t/2)). So "a band of length
  L" on a wrap-round hinge is only another handle on today's Curved geometry, with its clamps
  (r >= 2t, two slit columns, the 2t gap rule).
- **What Curved cannot do:** a flat top on a square finger-jointed body (Curved needs the arc in
  the end plates), a hinge that is straight while the box is closed (its springback presses the
  lid shut instead of lifting it, ADR 0082 §11 "springback lifts the lid off the seat"), and a
  chosen opening angle.
- **Code that can carry a flat hinge band unchanged:** `wall.rs` (`Wall::contours`: outline,
  slit slots as holes or edge notches, tab notches from `Joint`s, finger `Ends` on the two short
  edges), `wall_bands.rs` (one band per `Shape::Bend` span, at least two columns), `slit_bend.rs`
  (`Band { from, to, height }`, axis-aligned along the strip; the columns are across it),
  `footprint.rs` (`Footprint::from_shapes`), `plate.rs` (Box plates, notch depth per edge, a tab
  edge), `joint_layout.rs` (`fit_fingers`, `finger_split`), `rounded_box::{own, slit_values_for}`,
  `rounded_box::layout::place`, `rounded_box::schema::slits` (already imported by `path_box/`).
- The slit columns of `slit_bend` run across the strip's height and out through its long edges.
  A band whose bend axis runs along a strip would be new geometry. The flat lid hinge below
  needs no such band: its axis runs across the lid strip.

## Options

Which hinge (HINGE-KIND, the customer's):

- **A. A flat hinge in the lid plane (recommended, default).** The lid is one part: a fixed back
  leaf joined to the back wall and the side walls, a slit band across the full width, and the
  free leaf. Closed, everything is flat; lifting the lid bends the band.
- **B. The wrap-round hinge.** That is today's Rounded box, Top shape Curved; nothing to build
  (at most a preset of that kind, ADR 0105). Rejected as the default: the customer asked for a
  new generator, and B adds none.
- **C. A as a Lid option of the Box** (`lid: hinged`). See "Where it lives" below.

Where A lives (the architect's):

1. **A new kind `hinge-box` in `curvyo-generators-core` (chosen).** Its own picker entry, icon
   and presets (ADR 0105 is keyed by kind), its own schema without rows that do not apply. An
   older build draws the stored outline, refuses a scale and keeps the record (ADR 0080 §5):
   nothing is regenerated wrongly. Cost: one manifest entry, one `lib.rs` arm, one glyph in
   `GeneratorsBar.tsx`, the part-name map per kind and the Detach gate in `instance_view.rs`.
2. **A Lid option of the Box.** Rejected: about ten rows behind `ShownWhen` in the Box schema;
   Box's one-row `layout()` takes `Plate`s only and would need the strip; an older build reads
   the unknown id as `none` and drops the lid on its first edit; and `box_default.txt` must stay
   byte-identical with the Box code changed.
3. **A `top_shape` of the Rounded box.** Rejected: its body is a slit strip with tab-and-slot
   plates or the curved-top profile; a square finger body is neither, and its joint key is
   `joint_width`, not the Box's `finger_width`.
4. **Through `path_box/`.** Rejected as in ADR 0082 §11 B: the lid is not a wall of a closed
   outline.

## Decision

1. **Kind.** `hinge-box`, stored `curvyo.generators/hinge-box`, const `HINGE_BOX`, label "Hinged
   box" (the UX notes may rename the label, not the id). Module `src/hinge_box/`: `mod.rs`
   (values, sizes, generate), `clamp.rs`, `lid.rs` (the strip), `plates.rs` (the five Box
   plates), `schema.rs`, `tests.rs`. No shared module changes behaviour; at most a `pub(crate)`.
2. **Geometry.** x across the width, y from the front to the back, z up; w, d, h the clear
   inside; one thickness t (Box, `thickness`). Outer W = w + 2t, D = d + 2t. Box plates and
   rules (ADR 0082 §1): `bottom` W by D owns its corner cubes; `front` W by h + t, uncapped, top
   plain (the seat) with the optional finger hollow; `back` W by h + 2t, capped: top fingered
   into the lid, upper corners notched (the lid owns those cubes); `left`, `right` D by h + t,
   top plain except one tab (below), upper corners open. Vertical joints keep the Box rule (front
   and back own the end pieces).
3. **The lid strip** (`lid.rs`): a `Wall` over `Footprint::from_shapes([back leaf, Bend,
   free leaf], t, 2t)`, developed from the back outer face (s = 0) to the front outer face
   (s = D), `height` = W. The shapes describe the lid **open at the full angle**: the Bend has
   sweep +theta and inner radius r, so its neutral length is the band's flat length
   **L = theta (r + t/2)**, and the existing band, column and slot code slits exactly that
   stretch. The plan points only fix the lengths.
   - **Back leaf** a = t + 2t + j + 2t (j = the Joint size): over the back wall, a margin, one
     tab of each side wall, a margin to the band. `Ends.start` is the Box lid's edge on the back
     wall: the zones over the side walls solid (the lid owns the cubes), the pieces of
     `finger_split(w)` between, the lid keeping the even ones, notches t deep, the same split as
     the back wall's top so the two agree.
   - **Side tabs:** one per side, centred at s = 3t + j/2, a `Joint` of thickness t, inset 0,
     `from_top` true and false (edge notches, as the curved top's end-plate tabs). The count and
     pattern rows of 0155 do not apply to them (two single tabs, not an edge of fingers).
   - **Band** s in [a, a + L]: one band, at least two columns (`MIN_COLUMNS`), bridge t, the
     pattern of `slit_values_for(v, (t, kerf, r), W)` (automatic spacing 0.22 r, rows
     round(W / 10t)). The columns run out through the lid's long edges, which lie on the side
     walls' plain top edges there, so no joint meets a slit.
   - **Free leaf** s in [a + L, D], at least b_min = 4t: no slot, tab or slit; its front edge is
     plain and flush with the front's outer face; it rests on the front and the side walls.
4. **Hinge parameters** (keys are file format, ADR 0034 §5): `hinge_angle` (Angle, 45 to 180
   degrees, default 120: the angle at which the band reaches r) and `hinge_radius` (automatic
   Length: a stored 0 is 3t). The band length is derived, never stored. Clamps, Dependent,
   permit over refuse: r >= max(2t, 2 least / theta - t/2) (theta in radians; two columns at the least spacing,
   raised silently as in §11); r <= r_max = (D - a - b_min) / theta - t/2, at r_max the state
   reads "max" (`Generated.states`, `limits`); if r_max < r_min, `inner_depth` is raised to the
   depth that holds a + L(r_min) + b_min, with the notice; a typed `slit_spacing` above L / 2 is
   clamped to L / 2 with the notice naming Spacing. Box clamps otherwise: t <= min(w, d, h) / 2,
   kerf <= min(t, 0.4 j), clearance <= 0.4 j; hollow width <= min(w - 2t, h), depth <= h / 2.
5. **Other keys,** reused from the Box (`inner_width`, `inner_depth`, `inner_height`,
   `thickness`, `kerf`, `clearance`, `gap`, `finger_width` as "Joint size" with the 0155 layout
   rows) and from the Rounded box (`slit_pattern`, `slit_width`, `slit_spacing`, `slit_rows`;
   `finger_hollow`, `hollow_width`, `hollow_depth`). No `lid`, `wall_slits` or `bend_tabs` row: the schema takes `slits(false)` and drops `bend_tabs`
   too; `slit_values_for` reads the absent `wall_slits` as not `all` (`Values::value` of a key
   outside the schema), as the path box does, so it stays unchanged.
6. **Kerf and clearance** keep their one meaning (ADR 0082 §2): every contour k/2 to the cut-away
   side; automatic slit width k + 0.3, typed at least k + 0.2 (`slit_values_for`). Clearance c on
   every finger joint as in the Box; on the side tabs the lid's notch widens by c/4 per side
   (`Joint.half_width` = j/2 + c/4) and the tab narrows by c/4 per side.
7. **Joints (spec `0155`).** `Joints::read(v, "finger_width")`, `fit_fingers(&[w, d, h], ..)`,
   `finger_split` for every finger edge, `pattern_warnings`, `used` for the muted Auto count, as
   `boxes::generate`.
8. **Parts and keys** (ADR 0082 §10 grammar), in layout, draw and numbering order: `lid`,
   `bottom`, `front`, `back`, `left`, `right` (the Box's keys; the order `rounded_box::layout::place`
   gives, the lid in the first row and the five plates in the second, as the curved top's strip
   first). The lid is one part (both leaves and the band); the back is its own part.
   `Part.paint` is `None` for all (ADR 0091).
9. **Detach** works as in ADR 0082 §10 with no document or format change (`part_keys` and
   `member.N#P` are kind-agnostic since format 65): `instance_view.rs` turns `DETACHABLE_KIND`
   into a list of two kinds and its part names into a map per kind (this kind: Bottom, Front,
   Back, Left side, Right side, Lid; the UX notes word them).
10. **Edits.** `Edit::Draft`: the lid as the plain W by D rectangle, the plates as they are.
    `Edit::Scale`: the three inner sizes; t, theta and a typed r stay, clamped. Handles: the
    Box's three size handles on the bottom and the front. No overlay marks (`draws_marks` stays
    false for this kind) unless the UX notes ask for a band mark.
11. **Format.** No `format_version` change: a new kind (ADR 0080 §5), parameters as data
    (ADR 0034 §5), part keys within the grammar, no part paint. A file without this kind's build
    draws the stored outline unchanged.
12. **Tests.**
    - The lid's length is D and the band's length is theta (r + t/2) within 1e-6 mm, at the
      defaults and three other angle and radius pairs; the uncut-band test on the band.
    - No slot, tab or slit on the free leaf, none within 2t of the band on the back leaf.
    - Occupancy and mating (as the Box's §9 test): along each of the twelve edges every piece
      and corner cube belongs to one part, at both back-top three-plate corners included; the
      lid's back-edge fingers and the back wall's top agree; the side tabs meet their notches.
    - Every outline a simple polygon at kerf 0 and 0.2; contours closed, holes reversed.
    - Each clamp of decision 4 with its notice; the "max" state at r_max.
    - Goldens `tests/fixtures/hinge_box_default.txt` and `hinge_box_offset_180.txt` (Offset,
      180 degrees, kerf 0.1, clearance 0.1). Every other golden stays byte for byte:
      `box_default.txt`, `rounded_box_*.txt`, `path_box_*.txt`, `gear_default.txt`.
    - Part keys in `tests/part_keys.rs`; the kind in `every_declared_kind_answers_at_its_defaults`.
    - Detach of the lid (ui-core and editor-wasm session tests, as `0147` criterion 15).
    - **CPU:** `curvyo-editor-wasm/tests/generators_cpu_time.rs` gains a hinge box of at least
      400 slots, pinned so it cannot get lighter: inner depth 300, inner width 500, 180 degrees,
      r at max, Offset, 20 rows, `slit_spacing` typed at its least; the test asserts the slot
      count with `slots_of`. At most 100 ms of thread CPU for the edit with its commit, and the
      pending ghost row in the same budget (`CURVYO_BUDGET_FACTOR` as every budget test).

## Consequences

- One more kind; the Box, the Rounded box, the Path box and the gear do not change.
- `hinge_box/` is the third user of `rounded_box::{own, slit_values_for, layout, schema::slits}`.
  Lifting them to crate level is a behaviour-preserving refactorer task, not part of this story.
- A later lid thickness of its own is additive: an automatic `lid_thickness`, stored 0 follows
  `thickness`; the notch depths per edge exist in `plate.rs` and `Joint.thickness`.
- Not decided here, later entries: a catch or magnet pocket, a rounded plan (a flat hinge needs a
  straight back), a band whose axis runs along a strip.
- Springback and whether the lid stays open past vertical are checked at the demo.

## Customer questions

- **HINGE-KIND** (the PO numbers it): A flat hinge in the lid of a square box (default,
  recommended); B the existing Rounded box with Top shape Curved is the hinged box, nothing new;
  C A, but as a Lid option of the Box. Default A.
