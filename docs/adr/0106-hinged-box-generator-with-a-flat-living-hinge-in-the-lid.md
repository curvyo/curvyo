# ADR 0106: Hinged box generator with a pin pivot or a living-hinge band

**Status:** Accepted with the story PR of spec `0167` slice 1 (#544), 2026-11-29; Amendment 2 accepted
with the story PR (#547) 2026-11-29 (slices 2, 3, alignment); Amendment 3 (the In wall hinge, spec
slice 4) proposed by the architect 2026-11-29, accepted with its story PR (#TBD) 2026-11-29; proposed by the
architect 2026-11-29 for spec
[`0167`](../../specs/0167-hinge-box/specification.md) (customer 2026-11-29, Frage 473 NEXT-GEN B),
revised the same day for Frage 481 HINGE-TYPE C (both hinges as a choice). The file keeps its first
name because the spec links it. **The number must be reserved on `main` by a chore PR before this
lands** (0097 to 0104 are reserved for the machine families, 0105 is taken). The two hinges are the
customer's (Frage 481 C); the `hinge` row, its default `pin` and every dimension below are
**(Proposal)** of the lead and the architect, vetoable at the demo. Not `needs-customer` by topic: no
new crate, no dependency, no contract change in `curvyo-extension-core`, no `format_version` change
(a new generator kind is additive, ADR 0080 §5). Builds on
[ADR 0082](0082-generator-plate-joints-corner-rule-and-rounded-box.md) §1, §2, §6, §10, §11 and
[ADR 0089](0089-generator-joint-options-tabs-on-the-curve-and-joint-layout.md) decision 3 by
reference; amends neither. Written against `curvyo-generators-core` at `f33ea7bef` (the shared
`fields/` of Amendment 1 built).

**In plain words (for the customer).** A new generator next to Box and Rounded box: a square box with
finger joints, a lid seat frame inside the top, and a flat lid that you choose to hang one of two
ways. **Pin** (the default, your idea): the lid is a plain plate with a small pin on each side of its
back edge; a slotted disc is glued onto each pin and turns in a ring plate glued onto each side wall.
The lid's short tail behind the pins hits the back wall at the opening angle, so the lid stops there
and stays open by its own weight. **Band**: the lid is one plate with a band of slits across it near
the back; its back strip is joined to the walls, the band bends when you lift the lid.

## Context

- **Frage 481 C:** both hinges, as a choice. Preview `specs/0167-hinge-box/preview.md` (UX) drew both
  on a 120 x 80 x 60 mm box in 3 mm plywood.
- **A wrap-round hinged lid exists already**: the Rounded box, Top shape Curved (ADR 0082 §11): lid,
  slit quarter bend and back wall as one strip. Spec `0167` criteria 3 to 6 (first draft) described
  that strip on a square box; decisions 2, 3 and 8 of this ADR's first version described a flat band
  in the lid plane. This revision settles it: **there is no wrap-round strip**; the Band hinge is the
  flat band in the lid, the Pin hinge a loose lid on two pivots.
- **Code that carries both unchanged:** `plate.rs` (`Edge::Tabs` stands tabs out of an edge by the
  edge's depth: the pins; `Edge::Fingered` with a `Split`: the frame notches), `wall.rs`,
  `wall_bands.rs`, `slit_bend.rs`, `footprint.rs` (the Band lid as a `Wall` bend),
  `contour.rs` (`arc`, `line_to`, `circle_circle`: the bearing outline, the disc), `joint_layout.rs`,
  `part_layout.rs`, `boxes/plates.rs`, and `fields/` (size, material, joints, slits, hollow, seat,
  gap).
- **The stop of the preview does not hold everywhere.** With the axis 4 mm behind the back wall and
  the stop where the tail's lower back corner meets the back wall's outer face, that corner reaches
  the wall above its top from about 138 degrees at 3 mm (nothing to stop it), and at 6 mm the
  default 120 degrees already misses the wall by 2 mm; at 4 mm the 4.5 mm disc also overlaps the side
  wall's face by 0.5 mm. Decision 4 derives the axis from t and the angle instead.

## Options

Which hinges (Frage 481, the customer's): A Band only; B Pin only; **C both as a choice (answered)**.

How to offer two hinges (the architect's):

1. **One kind `hinge-box` with a Choice row `hinge` (`pin` | `band`) (chosen).** One picker entry,
   one preset library (ADR 0105 is keyed by kind), one Detach map; the shared rows (size, material,
   joints, hollow, seat, gap, Opening angle) sit once and keep their values across a switch; the
   Band rows hide behind `ShownWhen::Is { key: "hinge", choice: "band" }` as the Rounded box hides
   its curved rows behind `top_shape`.
2. **Two kinds** (`pin-box`, `band-box`). Rejected: two picker entries for one box (Frage 474 A asked
   for one separate generator), two preset libraries, a switch that loses the document's object.
3. **The Box's Lid option, a Rounded box top shape, the path box.** Rejected in the first version and
   still: about ten rows behind `ShownWhen` in the Box, a strip body that is not a square finger box,
   a lid that is not a wall of a closed outline.

Where the pivot axis sits (Pin, the architect's):

- **a. Fixed 4 mm behind the back wall (the preview).** Rejected: the stop fails above about 138
  degrees at 3 mm and at the default angle at 6 mm; the disc rubs on the side wall (Context).
- **b. Derived from t and the angle (chosen),** decision 4: the hole clears the side wall, and the
  tail meets the back wall at least t/2 below its top.
- **c. Over the back wall, the lid flush, no stop.** Rejected: nothing holds the open lid, it levers
  on the pins (preview open point 3), and Frage 477 B asked for a stop.

## Decision

1. **Kind.** `hinge-box`, stored `curvyo.generators/hinge-box`, const `HINGE_BOX`, label "Hinge box"
   (UX notes). Module `src/hinge_box/`: `mod.rs` (values, sizes, generate per hinge), `schema.rs`,
   `clamp.rs`, `walls.rs` (the five Box plates and the frame notches per hinge), `pivot.rs` (Pin:
   lid, pins, bearings, discs, stop), `band.rs` (Band: the lid strip), `tests.rs`. Shared rows and
   readers come from `fields/` only (Amendment 1 decision 6); no shared module changes behaviour.
2. **The `hinge` row** (key and option ids are file format, ADR 0034 §5): Choice `hinge`, options
   `pin` ("Pin") and `band` ("Band"), default `pin`, first row of the Hinge group. Rows shown for
   `band` only: `hinge_radius`, `slit_pattern`, `slit_width`, `slit_spacing`, `slit_rows`. A hidden
   value is kept (`ShownWhen` hides, never clears). Both ids ship in the same release.
3. **Body and frame, both hinges.** x across the width, y from the back outer face to the front, z
   up; w, d, h the clear inside; one thickness t for every part; W = w + 2t, D = d + 2t. Box plates
   and rules (ADR 0082 §1): `bottom` W by D owns its corner cubes; vertical joints keep the Box rule
   (front and back own the end pieces); `front` top plain with the optional finger hollow. **Frame:**
   `lid_seat` (default on) and `ring_thickness` from `fields/seat.rs`; ring width 2 x Ring thickness,
   top flush with the walls' top, `ring_limit`, opening `Footprint::rounded_rect` of radius 0 inset
   by the ring width; its tabs enter notches in the **two side walls' top edges only**
   (`Edge::Fingered` with a `Split`, `plate.rs` unchanged), never the front (the hollow needs a plain
   edge) or the back (Band: fingered into the lid). The frame carries the closed lid; it stops the
   lid closing past the top, never the opening.
   - **Pin:** the Box without a lid joint: `back` W by h + t, uncapped, top plain; `left`, `right` D
     by h + t, top corners open, tops plain except the frame notches.
   - **Band:** decision 2 of the first version, unchanged: `back` W by h + 2t, capped, top fingered
     into the lid, upper corners notched (the lid owns those cubes); `left`, `right` D by h + t with
     one tab up into the lid each; the frame notches keep 2t clear of that tab.
4. **Pin geometry** (`pivot.rs`), all from t, the clearance c and the angle theta; q = 0.2 mm is
   the running gap (**Proposal**, a constant, not a row).
   - **Axis** parallel to x, at the lid's mid-thickness (z = wall top + t/2), a behind the back outer
     face: **a = max(R_h, a_stop(theta))**, with R_h the bearing hole radius below and
     a_stop = -cos(theta) L* + (t/2) sin(theta), L* = t (1 - cos(theta)/2) / sin(theta).
   - **Tail** behind the axis: **L = (a - (t/2) sin(theta)) / -cos(theta)**. Opened to theta, the
     tail's lower back corner meets the back wall's outer face at depth
     delta = L sin(theta) - (t/2)(1 - cos(theta)) below the wall top; the rule is **delta >= t/2**
     (equal where a = a_stop). That contact is the **stop**; no other part of the lid touches a wall
     on the way (the lid's underside ahead of the axis rises; behind it, the tail stays behind the
     back face until theta).
   - **Opening angle** `hinge_angle`: Pin 110 to 150 degrees, a dependent clamp of the shared row
     (45 to 180, decision 6) with the notice naming Opening angle and the limit. Below 110 the tail
     grows long, above 150 the axis moves far back (a, L in the table).
   - **Lid** a plain plate (W - 2q) by (D + a + L): front edge flush with the front's outer face,
     back edge a + L behind the back face, q in from each side wall's outer face so it turns between
     the bearings. No finger, slot or slit.
   - **Pins:** one `Edge::Tabs` on each long edge of the lid, centred L from its back edge, b = 4t/3
     wide along the edge, standing out t + q (flush with the bearing's outer face). The pin's section
     is t by b.
   - **Disc** (`disc-left`, `disc-right`): a circle of radius R_d = 3t/2 with a centred slot t by b,
     each side widened by c/4 (the joint meaning of ADR 0082 §2; glued onto the pin). The slot's
     half-diagonal is 5t/6, so the rim is at least 2t/3.
   - **Bearing** (`bearing-left`, `bearing-right`; the preview's "ring plate", renamed so it is not
     the frame's `ring`): the convex hull of the axis circle of radius R_o = 17t/6 and a glue lobe of
     radius R_b = 11t/3 centred R_b in front of the back outer face and 16t/3 below the wall top
     (R_b shrinks so the lobe stays inside the side wall's face), with the hole R_h = R_d + q. It is
     glued onto the side wall's outer face; the closed lid locates it at assembly. a >= R_h keeps
     the hole and the disc off the side wall's face (gap q).
   - **Kerf** keeps its one meaning (ADR 0082 §2): every contour k/2 to the cut-away side, so the
     cut parts have the nominal sizes above. The running fits (disc in hole, lid between bearings)
     come from q alone, never from `clearance` (default 0); the glued slot takes c.
   - **Clamps,** Dependent, permit over refuse: the angle as above; Box clamps otherwise (t <=
     min(w, d, h) / 2 and the `fields/joints.rs` clamps), the frame's `ring_limit`, the hollow's
     limits. One thickness range for both hinges (1.5 to 6 mm, Amendment 1 decision 6); whether a
     1.5 mm pin holds is a demo check.

   | t (mm) | theta | a | L | overhang a + L | delta | R_d / R_h / R_o | b |
   |---|---|---|---|---|---|---|---|
   | 1.5 | 120 | 2.45 | 3.6 | 6.1 | 2.0 | 2.25 / 2.45 / 4.25 | 2 |
   | 3 | 110 | 4.7 | 9.6 | 14.3 | 7.0 | 4.5 / 4.7 / 8.5 | 4 |
   | 3 | **120** | **4.7** | **6.8** | **11.5** | 3.6 | 4.5 / 4.7 / 8.5 | 4 |
   | 3 | 150 | 8.2 | 8.6 | 16.8 | 1.5 | 4.5 / 4.7 / 8.5 | 4 |
   | 6 | 120 | 9.2 | 13.2 | 22.4 | 6.9 | 9 / 9.2 / 17 | 8 |
   | 6 | 150 | 16.4 | 17.2 | 33.6 | 3.0 | 9 / 9.2 / 17 | 8 |

   At the default the axis is 4.7 mm (not 4) behind the back and the overhang 11.5 mm (not 9.4):
   the hole clears the side wall (Context). The bearing stands t out of each side wall and 7t/3
   above the closed lid.
5. **Band geometry** (`band.rs`): decisions 3, 4 and 6 of the first version, unchanged. A `Wall` over
   `Footprint::from_shapes([back leaf, Bend, free leaf], t, 2t)` from s = 0 (back outer face) to
   s = D, height W, the Bend at sweep +theta and inner radius r so the band's flat length is
   **L = theta (r + t/2)**; back leaf a = 6t + j with `Ends.start` the Box lid edge on the back wall's
   fingers and one side tab each at s = 3t + j/2 (`Joint` half width j/2 + c/4); band s in
   [a, a + L] slit by `fields::slits::read(v, (t, kerf, r), W)`, at least two columns, out through
   the lid's long edges over the side walls' plain tops; free leaf at least 4t, plain. Keys
   `hinge_angle` (45 to 180, default 120) and `hinge_radius` (automatic, stored 0 = 3t); clamps
   r >= max(2t, 2 least / theta - t/2), r <= (D - a - 4t) / theta - t/2 with the "max" state,
   `inner_depth` raised when r_max < r_min, a typed `slit_spacing` above L / 2 clamped, each with its
   notice. No band of material runs uncut across the band (`0147` criterion 4 test).
6. **Rows.** From `fields/` (Amendment 1 decision 6): size, `thickness`, kerf, clearance,
   `advanced(JointSize::Finger)` (`finger_width` as Joint size), slits without `wall_slits` and
   `bend_tabs` (Band only), hollow and seat rows with conditions that do not name `lid`, gap. Own
   rows in `hinge_box/schema.rs`: `hinge` and `hinge_angle` (Angle, 45 to 180, default 120, both
   hinges, so a switch keeps it; the Pin range is the clamp of decision 4) and `hinge_radius` (Band).
   No `lid`, `wall_slits` or `bend_tabs` key; `fields::slits::read` reads the absent `wall_slits` as
   not `all`, as the path box does. The slit rows sit in the Hinge group (UX notes), so
   `fields/slits.rs` gains `rows(wall_slits, bend_tabs, when)`: the rows with each own condition
   joined to `when` by the existing `ShownWhen::All` (Slit rows: `All [Is hinge band, Is
   slit_pattern offset]`, static slices); `group(..)` wraps `rows(.., None)` so the other kinds'
   schema snapshot stays byte for byte. No contract change: `Is`, `All` and the `angle` row
   constructor (`schema.rs`, as `corner_angle`) exist.
7. **Joints (spec `0155`).** `fields/joints.rs` finger fit for every finger edge (`fit_fingers` over
   w, d, h, `finger_split`, `pattern_warnings`, the used count), as `boxes::generate`.
8. **Parts and keys** (ADR 0082 §10 grammar: 1 to 15 of `a-z`, `0-9`, `-`), in layout, draw and
   numbering order; `Part.paint` is `None` for all (ADR 0091):
   - **Pin:** `lid`, `bottom`, `front`, `back`, `left`, `right`, `ring`, `bearing-left`,
     `bearing-right`, `disc-left`, `disc-right` (11; 10 without the frame). Layout rows: the lid; the
     five plates; the frame, the bearings and the discs.
   - **Band:** `lid`, `bottom`, `front`, `back`, `left`, `right`, `ring` (7; 6 without the frame).
     Layout rows: the lid; the five plates; the frame.
   - Switching `hinge` changes the key set, as the Rounded box's Top shape does today (flat and
     curved keys differ, `tests/part_keys.rs`); a `member.N#P` whose key the new hinge lacks follows
     the existing ADR 0082 §10 behaviour, no new rule.
9. **Detach** as ADR 0082 §10, no document or format change: `instance_view.rs` turns
   `DETACHABLE_KIND` into a list and its part names into a map per kind (this kind: Lid, Bottom,
   Front, Back, Left side, Right side, Frame, Left bearing, Right bearing, Left disc, Right disc; the
   UX notes word them).
10. **Edits.** `Edit::Draft`: every part's outline without slits (the Band lid as its plain
    rectangle). `Edit::Scale`: the three inner sizes (`fields/size.rs`); t, `hinge`, theta, a typed
    r stay, clamped. Handles: the Box's three size handles. No overlay marks (`draws_marks` false; reversed by Amendment 4).
11. **What an older build does.** (a) A build without this kind draws the stored outline, refuses a
    scale and keeps the record (ADR 0080 §5); Object to path works on the stored outline. (b) Both
    `hinge` ids ship in this story's one PR, so no shipped build knows one and not the other (not
    true for the third id `wall`: Amendment 3 decision 9 applies (c)). (c) A
    later third id read by this build reads `pin` with the notice `unknown_hinge` (the
    `Values::unknown` and `pattern_warnings` precedent); the file still opens exactly as stored and
    only the next edit regenerates. **Format:** no `format_version` change: a new kind, parameters as
    data (ADR 0034 §5), part keys within the grammar, no part paint.
12. **Tests.**
    - **Pin:** for t in {1.5, 3, 6} and theta in {110, 120, 135, 150}: sweep the lid from 0 to theta
      in 0.5 degree steps and assert no lid point enters a wall before theta, and at theta the first
      contact is on the back wall's outer face with delta >= t/2 (1e-6 mm); a >= R_h; disc in hole
      with gap q, lid between bearings with gap q per side, slot = pin + c/4 per side, all within
      1e-6 mm at kerf 0 and after the k/2 offset at kerf 0.2; the bearing lobe inside the side
      wall's face; the angle clamp with its notice at 100 and 170 degrees.
    - **Band:** the first version's tests: lid length D and band length theta (r + t/2) within 1e-6
      mm at the defaults and three angle and radius pairs; the uncut-band test; no slot, tab or slit
      on the free leaf, none within 2t of the band on the back leaf; the lid's back-edge fingers and
      the back wall's top agree; the side tabs meet their notches; each clamp with its notice and the
      "max" state.
    - **Both:** occupancy and mating along the twelve edges (the Box's §9 test), the frame's tabs
      against the side-wall notches, frame top flush and opening = footprint inset by the ring
      width within the kerf; every outline a simple polygon at kerf 0 and 0.2, contours closed,
      holes reversed; part keys per hinge and per frame on/off in `tests/part_keys.rs`; the kind in
      `every_declared_kind_answers_at_its_defaults`; a `hinge` switch keeps the Band values; the
      schema snapshot gains the kind; Detach of the lid (ui-core and editor-wasm session tests, as
      `0147` criterion 15).
    - **Goldens** in `tests/fixtures/`: `hinge_box_default.txt` (Pin, defaults, frame on),
      `hinge_box_pin_150.txt` (Pin, 150 degrees, t 6, kerf 0.1, clearance 0.1, frame off),
      `hinge_box_band.txt` (Band, defaults, Offset), `hinge_box_band_wave.txt` (Band, Wave, r 6,
      spec criterion 13). Every other golden and `generator_schemas.txt` for the other kinds stay
      byte for byte.
    - **CPU** (`curvyo-editor-wasm/tests/generators_cpu_time.rs`, thread CPU, `CURVYO_BUDGET_FACTOR`):
      a Band hinge box of at least 400 slots, pinned so it cannot get lighter (inner depth 300,
      inner width 500, 180 degrees, r at max, Offset, 20 rows, `slit_spacing` at its least; the slot
      count asserted with `slots_of`), at most 100 ms for the edit with its commit and the pending
      ghost row in the same budget; a Pin hinge box at its defaults in the same 100 ms (its four
      small parts add a few dozen segments; the Band case is the heavy one).

## Implementation notes (slice 1, 2026-11-29)

Where the build differs from the text above, the spec's criteria won; each is vetoable at the demo:

- **Band back leaf** is `5t + j` (spec criterion 5: 21 mm at the defaults, so back 21 + band 22 +
  free 43 = 86 mm), not `6t + j`; the side tab stays at `3t .. 3t + j` and the radius bound uses
  the same leaf.
- **`plate.rs`** gained one additive edge kind, `Edge::Runs` (explicit notches and tabs on one
  edge): the Band side wall's top carries the tab up into the lid and the frame's notches, which
  neither `Fingered` nor `Tabs` can hold together. Every other plate is unchanged (goldens).
- **Shared code**, additive: `part_layout::place_rows` (the Pin's third row), `Values::limit_degrees`
  (the Pin angle clamp), `fields/slits.rs` `rows(.., when)`, and the hollow and seat switches with
  an optional condition (shown always here).
- **Frame tabs** are automatic and Even (width 2 x Ring thickness, about one per 30 mm), not the
  Advanced joint layout, which sizes the fingers only.
- **Pin golden** `hinge_box_pin_150.txt` is the spec's 150 degrees with Kerf 0.2 (frame on).
- **Bearing lobe** shrinks to fit the side wall; the Pin raises Inner height to at least 16 t / 3
  so the lobe keeps a thickness of wall below it.
- No "max" state word for the radius; its slider end comes from `limits`.

## Consequences

- One more kind; the Box, the Rounded box, the Path box and the gear do not change.
- `pivot.rs` adds the first glued small parts of a generator; the bearing hull and the slotted disc
  stay private to it until a second generator needs them (§5).
- The pin geometry has no rows: if the demo shows a pin too weak or a fit too tight, the constants
  (b, R_d, q) change in one place and the goldens move; a row is a later, additive entry.
- A later lid thickness of its own is additive (an automatic `lid_thickness`); a catch, a hinge on a
  chosen side and a rounded plan are later entries (spec slices 2 and 3).
- `preview.md`'s "about 110 to 180 degrees" for Pin and its 4 mm axis and 9.4 mm overhang are
  superseded by decision 4 (110 to 150 degrees; 4.7 mm and 11.5 mm at the default).
- Springback of the Band, whether the Band lid stays open, and how a 1.5 mm pin wears are demo checks.

## Customer questions

- **Frage 481 HINGE-TYPE: answered C** (2026-11-29): both hinges as a choice. None open from this
  ADR; the default `pin`, the 110 to 150 degree Pin range and the derived pin sizes are Proposals
  shown at the demo.

## Amendment 1 (2026-11-29): shared box fields, one implementation

**Why.** Frage 474 A (customer, translated): a separate generator, "but the code needs some
generalisation so the common features really are set the same way"; spec `0167` criterion 16.
This amendment replaces the Consequences line "Lifting them to crate level is a
behaviour-preserving refactorer task, not part of this story": the lift is now the first commits
of `story/hinge-box`, before the first hinge-box commit. It is independent of Frage 481 (band or
pin pivot) and of which hinge geometry decisions 2, 3 and 8 end up describing. **(Proposal)**, no
new crate, no dependency, no key rename, no `format_version` change.

### Audit (at `ce39e2c5f`)

The Generator block is schema-driven (`curvyo-ui-core/src/instance_view.rs` builds rows from
`Param`s; `GeneratorBlock.tsx` keys on the label "Path box" for one `slit_spacing` word,
`corner_angle` and `pitch_diameter`): a row that is equal in the schema is equal in the block. The
gear shares only the constructors of `schema.rs` and stays out. What the box kinds share today:

| Field (keys) | Box | Rounded box | Path box | Same today? |
|---|---|---|---|---|
| Size `inner_width`, `inner_depth`, `inner_height` | `boxes/schema.rs`, 100/80/50, `INNER_RANGE` | `rounded_box/schema.rs`, 120/80/50, `INNER` | height only, `INNER` | range, track, step equal; width default differs; two consts of one value |
| `thickness` | "Thickness", Material | "Wall thickness", Material | as Rounded (`material()`) | range (0.1, 50), track 0.1..12 equal; label differs |
| Part thicknesses (`plate_thickness`, `cover_thickness`, `ring_thickness`, `lid_thickness`) | none | `following()`, `FOLLOWING` | `FOLLOWING` copied | equal; list duplicated |
| `kerf` | literal | literal | via `material()` | equal, two literals |
| `clearance` | Joints group | none | none | Box only |
| Joint size | `finger_width`, (0.5, 200), default 6, Log 0.5..50, patched into `advanced()` | `joint_width`, automatic, (1, 200), Linear 1..30 | as Rounded | key, range, default, track differ (key is file format) |
| 0155 Advanced (`joint_pattern`, `joint_count`, `joint_gap`, `joint_spread`) | `advanced(None, CENTRED)` | same | same | equal; Box's Joint size swapped by a loop |
| `gap` | Layout, literal | `layout()` | via `layout()` | equal, two literals |
| Slits (`slit_pattern`, `wall_slits`, `bend_tabs`, `slit_width`, `slit_spacing`, `slit_rows`) | none | `slits(true)` + `conditioned` | `slits(false)` | one constructor; reader `slit_values_for` lives in `rounded_box/` |
| Finger hollow (`finger_hollow`, `hollow_width` 16, `hollow_depth` 8) | none | in `lid()`, conditions `SEATED`/`HOLLOW_ON` on key `lid` | `lid()` | rows equal; clamps differ per geometry (flat: front straight, curved: `w - 2e` and `h/2`, path: `hollow.rs`) |
| Lid seat (`lid_seat`, `ring_thickness`) | **none** (Lid is `none`/`flat`/`fingers`) | in `lid()`, ring `tabbed` + `rounded_rect` opening, `ring_limit` | `lid()`, ring opening by boolean offset | rows equal; opening differs |
| Readers | `raw_mm`, `edited` (Scale), `params()` | the same three, copied | the same three, `edited` differs (outline) | copied three times |
| Automatic reports | `joint_layout::used` | slit width/spacing/rows block in flat and curved | the same block, own spacing | copied three times |
| Least slit spacing (Wave / 0.88) | none | `slit_values_for`, `curved_top/clamp.rs` | `path_box/mod.rs` | copied three times |
| Finger fit (`Joints::read`, `fit_fingers`, `apply`, `finger_split`, used count) and the Box clamps (t <= smallest/2, j <= smallest, c <= 0.4 j, k <= min(t, 0.4 j)) | `boxes::generate` | none | none | Box only; the hinge box needs it as is |

### Decision

1. **A module tree `src/fields/`** in `curvyo-generators-core` (a module, not a crate), one module per
   shared field group, each holding that group's rows and its reader, so a field one generator
   changes changes for all: `size.rs` (the three inner rows with the width default as argument,
   one `INNER` range, the Scale edit of the three sizes), `material.rs` (`thickness(label)`,
   `kerf()`, `following()`, `FOLLOWING`, the used part thicknesses), `joints.rs` (`clearance()`,
   `advanced(JointSize)` with `JointSize::{Finger, Tab}` replacing the Box's loop, `JOINT_PATTERN`
   and `CENTRED` moved from `schema.rs`, the Box joint clamps j <= smallest, c <= 0.4 j,
   k <= min(t, 0.4 j) and the finger fit; the Box's t <= smallest / 2 stays in `boxes/`), `slits.rs` (rows with the
   `wall_slits` and `bend_tabs` rows each optional, `read` = today's `slit_values_for`,
   `least_spacing`, the three automatic reports), `hollow.rs` (rows with their conditions as an
   argument, `read`, `limit(widest, deepest)` with the caller computing both as today), `seat.rs`
   (rows with conditions as an argument, `ring_limit`, the ring piece on a `rounded_rect`
   footprint), `gap.rs` (the Layout row). `schema.rs` keeps only the row constructors;
   `values.rs` gains `Values::own` (today `rounded_box::own`) and `raw_mm`;
   `rounded_box/layout.rs` moves to `src/part_layout.rs` (Box, Rounded, Path and Hinge use it or
   may).
2. **Geometry-specific clamps stay with their generator** (thickness limits, the hollow's widest
   and deepest, the path box's ring opening and spacing report): they are different rules, not
   copies.
3. **Behaviour preserved, checked by a new safety net.** Commit 1 adds a schema snapshot
   (`tests/fixtures/generator_schemas.txt`: every kind, group, row with key, label, tooltip, kind
   and bounds, step, decimals, automatic, default, `shown_when`, track, `initial`, in order).
   `StoredParams` is a key-sorted map and `Values::read` writes every schema key into the output,
   so a shared group must reproduce each kind's exact row set: the snapshot, every golden
   (`box_default`, `rounded_box_*`, `path_box_*`, `gear_default`) and `tests/part_keys.rs` stay
   byte-identical on every commit, and `cargo build -p curvyo-generators-core --target
   wasm32-unknown-unknown` passes.
4. **No key rename.** `finger_width` (Box) and `joint_width` (Rounded, Path) stay two keys: a rename
   is a file-format change and `needs-customer`; recommended no, default no. The hinge box takes
   `finger_width` through `JointSize::Finger` (decision 5).
5. **Criterion 16 test** (`tests/shared_fields.rs`): for every key in two or more kinds, the rows
   are equal in key, label, kind, bounds, step, decimals, automatic, track and group, except the
   named exemptions of today: inner width default (Box 100, Rounded 120), `thickness` label
   ("Thickness" Box, "Wall thickness" Rounded and Path), `shown_when` of the Rounded box's curved
   conditions, and for the hinge box any per-kind default the customer accepts (Slit pattern
   Offset, spec criterion 1), the group of its slit rows (Hinge, not Slits) and the `shown_when` of
   its slit, hollow and seat rows (slits hang on `hinge`; none names `lid`). Joint size is compared by `JointSize`, not by key. The hinge box
   joins each comparison its fields belong to.
6. **Hinge box rows from `fields/` only**: size, `thickness(..)`, kerf, clearance,
   `advanced(JointSize::Finger)`, slits without `wall_slits` and `bend_tabs`, hollow and seat rows
   with conditions that do not name `lid` (the hinge box has no `lid` key; `SEATED`, `HOLLOW_ON`
   on an absent key read off and would hide the rows), gap. Its 1.5 to 6 mm thickness (spec
   criterion 9) is a dependent `limit_mm` with its notice, so the row stays the shared row.

### The frame as the lid stop (criterion 15, Frage 477 B)

- **The Box has no frame.** Its Lid is None, Flat (a loose plain plate) or Fingers; the seat ring
  exists only in the Rounded box and the Path box. The customer's "frame" is the Rounded box's
  Lid seat ring.
- **What carries over unchanged:** the keys `lid_seat` and `ring_thickness` with their rows, the
  ring width 2 x Ring thickness, the top flush with the walls' top edge, `ring_limit`, the opening
  as `Footprint::rounded_rect` inset by the ring width (radius 0 is valid: a bend under
  `ZERO_STRAIGHT` is dropped, `footprint.rs`), the tabs of width 2 x Ring thickness through
  `joint_layout`.
- **What is new:** the attachment. In the Rounded box the ring's tabs enter edge notches of the slit
  strip (`Wall` joints, `from_top`); the hinge box's walls are `plate.rs` plates. **(Proposal)** The
  ring's tabs go into the two side walls only: their top edges get the notches as `Edge::Fingered`
  with the widths of a `Split`, so `plate.rs` is unchanged. The front wall stays plain on top: it
  carries the finger hollow, and `plate.rs` allows a hollow only on a plain top edge. The back
  wall gets none either (closed by Frage 481 C, decision 3: Band fingers it into the lid; Pin keeps
  one rule for both hinges). The ring is `wall_plates::tabbed` (tabs on the two side runs)
  plus `opening`. A test mates ring tabs and wall notches. Tabs into the front would need a hollow
  on a fingered edge, new geometry in `plate.rs`, rejected for slice 1.
- **What it stops:** the lid closing past the walls' top (it rests on walls and ring), and it holds
  the side walls square at the top. It does not limit the opening and does not hold the lid shut.
- **Collisions (closed by Frage 481 C, decisions 3 and 4):** the frame's tabs enter only the side
  walls, so no wall top is both a frame joint and a lid joint; on the Band hinge they keep 2t clear
  of the side walls' lid tabs; on the Pin hinge the lid's tail swings behind the back wall and the
  bearings sit outside the side walls, so neither meets the frame. There is no wrap-round strip, so
  no bend fills the frame's back corner.

### Consequences of the amendment

- Two refactor commits first on `story/hinge-box` (plan in `specs/0167-hinge-box/adrs.md`), no
  change in the demo, within the PR's 1 to 5 commits (`CLAUDE.md` §8); the hinge-box commits then
  add no copy of a shared row or reader. The criterion 16 test of decision 5 is the tester's,
  written from the spec, and ships with the hinge-box commits.
- Two label and default differences stay until the customer decides (spec issues in `adrs.md`).
- The disagreement between the first version's decisions 2, 3 and 8 and spec criteria 3 to 6 (a
  wrap-round strip of back wall, band and lid, five plates) is settled by the revision for Frage 481
  C: no strip; decisions 3 to 5 and 8 above; the spec follows.

## Amendment 2 (2026-11-29): catch, hinge side, common fields aligned

**Why.** Spec `0167` slices 2 and 3 and the alignment (criteria 19 to 33, customer 2026-11-29:
"fine-tuning later, ok for now, continue"; Frage 474 A, Frage 475 B). One story PR with three slices.
Written against `curvyo-generators-core` at `11fbeb762` (slice 1 shipped, PR #544). Everything here
is **(Proposal)**, vetoable at the demo. No new crate, no dependency, no contract change in
`curvyo-extension-core`, no key rename, no `format_version` change: two new keys whose defaults are
the slice 1 geometry, so every stored hinge box regenerates byte for byte.

### Options

How a lug in the lid plane reaches a slot of the front wall (the closed lid lies on the walls' tops,
so something of the front wall has to stand up into the lid's layer):

- **a. Cheeks (chosen).** Each lug is lid material between two notches of the lid's free edge; two
  **cheeks** stand t up out of the front wall's top into those notches, and the gap between them is
  the slot. The lid keeps its flush front edge, the front wall its height and plain top elsewhere.
- **b. Capped front.** The front wall rises t to the lid's top over its whole width with two slots;
  the lid is cut back by t along the whole free edge except the lugs. Rejected: the whole front
  edge changes look, the lid no longer rests on the front wall, and the front's corner cubes need a
  new owner rule.
- **c. Barbed split tenon** (a snap that clicks, a sprung tongue with a hook over the lid's top).
  Rejected for now: a new edge kind with an overhanging profile in `plate.rs`, a split into the front
  wall, nubs above the lid; spec criterion 21 asks for a press fit. It stays the upgrade if the demo
  shows that friction does not hold.

Which part keys a side change keeps: **per role (chosen)** against per position, decision 6.

### Decision

1. **Key `catch`** (Switch, label "Catch", default **off**, no `initial`: new boxes and every stored
   box read off; spec criterion 19), the last row of the Lid group (UX notes §12), both hinges. No
   other catch row: the lug sizes derive from t, the press is a constant.
2. **Catch geometry** (`hinge_box/catch.rs`), in the hinge frame of decision 6 (the **catch wall** is
   role `front`, W' its outer length). t the thickness, q = 0.2 mm the running gap of decision 4,
   **p = 0.1 mm the press** (`CATCH_PRESS`, a constant: the snap allowance; a row later is
   additive). Two catches, their centres at **W'/4 and 3W'/4** along the catch wall, mirrored about
   its centre. Per catch, along the wall, centre x_c:
   - **Lug:** the lid's own material over [x_c - t, x_c + t] (2t wide), front face flush with the
     catch wall's outer face, reaching t + q in from the free edge (t through the wall, q behind it).
   - **Cheeks:** two tabs t wide standing t up out of the catch wall's top (tops flush with the lid's
     top), inner faces at x_c +- (t - p/2): the slot is **2t - p**, so each press face takes p/2.
     The press faces are planes normal to x, so turning the lid about the x axis never changes the
     interference; friction holds the lug until it has lifted t.
   - **Lid notches:** one round each cheek, from the cheek's outer face less q to the lug's face,
     t + q deep from the free edge: q clear of the cheek on its outer side and behind it, where the
     lid's lower edge moves forward by at most about (t/2)^2 / 2R while lifting (R = D + a for the
     Pin, the distance to the band's middle for the Band; about 0.15 mm at t = 6 and the least
     sizes, still under q; the sweep of decision 5 checks it).
   - **Kerf** keeps its one meaning (ADR 0082 §2): every contour k/2 to the cut-away side, so lug,
     slot and gaps are nominal after compensation. **Clearance is not applied** (`Edge::Runs` takes
     none; the Band's notches are `Ends.start` steps, which take none).
   - At t = 3 mm and the default box (W' = 126): lugs 28.5 to 34.5 and 91.5 to 97.5 mm, one catch
     12.3 mm wide (4t + 2q - p).
3. **Where it is drawn.** Catch wall top: `Edge::Runs` with the four cheeks as tabs (inset -t).
   Pin lid: its front edge (edge 3) `Edge::Runs` with the four notches (inset t + q), positions less
   q because the lid is q in from each side. Band lid: `Ends.start` steps at x = t + q over the
   notches. **`plate.rs` gains one additive rule:** a top edge with a finger hollow may be
   `Edge::Runs` whose runs keep clear of the hollow's span (today a `debug_assert` asks for
   `Plain`); a plain top with a hollow walks as today, so every slice 1 golden stays byte for byte.
4. **Clamps, permit over refuse.** Each catch keeps **2t** from the corner fingers (its outer notch
   at least 3t from the wall's outer end), from the hollow and from the other catch:
   - **Hollow width** at most W'/2 - 8t - 2q + p (38.7 mm at the default box), the existing hollow
     notice; Catch is never switched off by a clamp.
   - **Catch wall** at least W' = 20t + 4q - 2p outer, and with Finger hollow on at least
     16t + 4q - 2p + 10 (the hollow row's least width 5 mm must still fit): inner 31.6 (hollow on;
     27.6 off) / 54.6 / 108.6 mm at t = 1.5 / 3 / 6, the key of that wall's inner size raised
     (decision 6) with the `0147` notice.
   - The hollow's depth keeps its meaning (the catch wall's top does not move); the frame is
     untouched: the cheeks stand above the ring's top (flush with the walls' top), the notches are
     in the lid, so frame, catch wall and lid share no area at the closed pose.
   - The corner rule is untouched: the front stays uncapped, its vertical joints and corners as
     slice 1; the Band's back leaf, the Pin's tail and pins are at the other end of the lid.
5. **Catch tests.** Lug minus slot = p within 0.03 mm at t in {1.5, 3, 6} and kerf in {0, 0.1,
   0.2} (criterion 21), measured on the part's edges, i.e. the drawn path moved back by k/2 (the
   drawn lug is 2t + k and the drawn slot 2t - p - k); the q gaps within 1e-6 mm at kerf 0; the closed-pose
   no-overlap of frame, catch wall and lid (criterion 22); a sweep of the lid from 0 to 15 degrees
   in 0.25 degree steps, Pin about its axis and Band about the band's middle on the neutral line, at
   the defaults **and at the least depth the clamps allow**: no lid point enters a cheek but on the
   press faces; every outline simple at kerf 0 and 0.2; the clamps with their notices; the mating of
   criterion 9 with Catch on.
6. **Key `hinge_side`** (Choice "Hinge side", ids `back` (default), `left`, `right`, `front`, file
   format, all four in this PR), the second row of the Hinge group (UX notes §13.1). A stored box
   without it reads `back`; an unknown id reads `back` with the warning `unknown_hinge_side` (decision
   11 (c)). **Hinge frame** (`hinge_box/side.rs`, one map, no scattered conditionals): the generator
   builds everything as slice 1 in a frame whose back is the hinge wall; for `back`/`front` the
   frame's width and depth are Inner width and Inner depth, for `left`/`right` Inner depth and Inner
   width. One function maps a frame size to its physical key, and every read or clamp that names a
   size key goes through it (`band_radius`'s depth read and raise, the catch wall's least length,
   the hollow's limits); geometry that takes the frame's sizes
   (`radius_bounds`, `ring_tab_centres`, `band::leaves`, `pivot.rs`) needs no change. For Left and
   Right the leaves, the radius bound and the Pin's tail run along x, so they raise **Inner width**
   (spec criterion 28 says depth; UX notes §15.2 is right). The Pin's axis offset depends on t and
   the angle only.
   - **Part keys stay per role:** `back` the hinge wall, `front` the catch wall, `left`/`right` the
     cheek walls, `bearing-*`/`disc-*` on them, `lid`, `bottom`, `ring`; the same set in the same
     order for every side (criterion 26 numbers by role). Why: (i) a Detach membership `N#P` (ADR
     0082 §10) keeps its part's function and outline through a side change, so an operation never
     jumps onto another outline; per position, `back`'s operation would move from the hinge wall to
     a plain wall and `bearing-left` would go dormant for Left and Right under new keys
     `bearing-front`/`-back`; (ii) the record's `part_keys` keep their length and order;
     (iii) `back` is the identity, so slice 1 records are unchanged. Cost: for three sides the keys
     no longer name positions; keys are never shown.
   - **Names by position** (UX notes §13.4 table): `curvyo-ui-core` `pub fn part_name(kind, key)`
     gains the record's stored params and reads `hinge_side` for this kind (a public API change in
     ui-core, no contract change); other kinds ignore it. An operation name Detach wrote ("Cut 3 mm ·
     Front") is the maker's text and is not rewritten after a switch.
   - **Layout and handles:** the three rows unchanged; the bottom is built in page axes (width along
     x) for every side, so the width and depth handles stay on it; the height handle follows the
     catch wall, off the cheeks (UX notes §12).
   - **No `lid_overhang` key** (spec: out of scope): the Pin's tail stays the only overhang and lies
     behind the hinge wall for every side. A later overhang on the free edge is additive; with Catch
     on, its notches would close into mortises once the web reaches t.
7. **Side tests.** Criterion 27's equivalence: for Left, Right, Front the parts equal the Back box's
   with w and d swapped and turned (Left, Right) or turned (Front), within 1e-6 mm at kerf 0, both
   hinges, Catch off and on, three sizes, three thicknesses; the key set and order equal for the four
   sides (`tests/part_keys.rs`); a ui-core session test: Detach `front` on a Back box, switch to Left,
   the job still cuts the catch wall with its own operation and the Parts row names it "Right side";
   the unknown id notice; every slice 1 golden byte for byte.
8. **What an older build does.** The slice 1 build (PR #544) knows the kind but not the keys: it shows
   the stored outline (ADR 0080), and on its next edit of that object writes its own parameter set
   without `catch` and `hinge_side`, so a Left box regenerates as a Back box of the stored sizes. The
   precedent of every additive key (`0147` slice 2 `top_shape`, `0155`); no `format_version` bump.
9. **Common fields aligned (criteria 30 to 33).** Spec criteria 30 to 33 supersede the earlier spec
   items 11 (keep "Wall thickness") and 14 (Box width 100 as an exemption) under Frage 474 A.
   - **Label:** the `thickness` row says "Thickness" in all four kinds; `material::thickness(label)`
     and `material::group(label)` lose their argument (one value, `CLAUDE.md` §5); the automatic
     words ", follows wall thickness" become ", follows thickness" (`curvyo-editor-wasm`
     `session/generators/panel.rs`, `frontend/src/lib/generatedView.ts`). No stored effect.
   - **Box Inner width default 100 to 120:** the row's `default` changes, not an `initial`, and
     `size::rows(width)` loses its argument. A stored value is kept because every record holds the
     full normalised map (`curvyo-ui-core/src/instance.rs` `record_of` writes `Generated.params`,
     every schema key, since `0141`), and every preset holds one (ADR 0105 decision 2). The one side
     effect: a damaged or mistyped stored `inner_width` now reads 120, not 100.
   - **Stays per kind:** Joint size (`finger_width` fixed 6 mm in Box and Hinge box, `joint_width`
     automatic in Rounded and Path box; compared by `JointSize`), Slit pattern (Offset in the hinge
     box), the slit rows' group. These three are the remaining exemptions of `tests/shared_fields.rs`;
     the thickness label and the inner width default leave it.
10. **Re-blessing, the whole PR.** `tests/fixtures/generator_schemas.txt`: hinge-box (gains `catch`
    and `hinge_side`), rounded-box and path-box (`thickness` label and tooltip), box (`inner_width`
    default). Goldens: `box_default.txt` re-blessed (126 mm outside); new `hinge_box_pin_catch.txt`,
    `hinge_box_band_catch.txt`, `hinge_box_pin_left.txt`, `hinge_box_band_front.txt`; every other
    golden byte for byte (the four hinge goldens read Catch off and Back). Tests to follow the new
    words or width: `frontend/tests/generatedView.test.ts`, `curvyo-ui-core/tests/acceptance_0147_slice2_tester.rs`,
    `curvyo-generators-core/tests/{acceptance_0147,acceptance_0149,rounded_box_curved}.rs` where they
    name "Wall thickness", and any test that places a default Box and pins 100 or 106 mm
    (`acceptance_0141`, ui-core and editor-wasm session tests, the Library "Box" tile); the PR lists
    each. Document-core fixtures open stored boxes and do not move.

### Implementation notes of Amendment 2 (2026-11-29)

Where the build differs from the text above, each **(Proposal)**, vetoable at the demo:

- **Plan parts in page axes:** the bottom **and the seat frame** are turned into the page axes for
  Left, Right and Front (a quarter turn each way, half a turn); walls, lid and small parts are drawn
  as built. So Front differs from Back only in those two parts' turn and the names; Left and Right
  likewise (criterion 27's test turns the same two parts).
- **Names for Right** follow the UX notes 13.4 table literally (`left` "Front", `right` "Back",
  bearings and discs "Front ..." on `*-left`), the same as for Left.
- **Ghost of the Band lid:** `Edit::Draft` keeps the Band lid a plain rectangle (decision 10), so
  its notches do not show in the ghost; the cheeks on the catch wall and the Pin lid's notches do.
- **Box preset golden** `box_v1.json` is not re-blessed: its test now stores the former 100 mm
  width, as a stored preset keeps its value.
- `plate.rs` is over 500 lines with its unit tests (about 400 without).

### Consequences of Amendment 2

- `hinge_box/` gains `catch.rs` and `side.rs`; `plate.rs` one additive rule; ui-core `part_name`
  one argument. No shared module changes behaviour for the other kinds beyond decision 9.
- The press p and the cheek width t are constants: if the demo shows the lid too loose or too tight,
  they change in one place and the catch goldens move; a barbed snap (option c) is the next step.
- Back and Front cut the same sheet, Left and Right too (criterion 27); whether the row keeps four
  cells is the customer's (UX notes §15.1). The architecture serves either: two cells would map onto
  the same frame.
- Changing the Box default and two labels changes accepted behaviour (`CLAUDE.md` §3): the lead
  confirms with the customer in one batched Frage, default "apply".

## Amendment 3 (2026-11-29): the In wall hinge (spec `0167` slice 4)

**Why.** Customer 2026-11-29 after PR #547 (translated): "#547 is very cool, we keep it, but it is
still different from what I thought: the hinge can be built directly into the side wall, see the
picture. That is a nice simple box." It is the open point of slice 1 ("a bearing cut as one piece
with the side wall needs no glue but narrows the lid between two ears"). Written against
`curvyo-generators-core` at `337c5efe1` (PR #547). Everything here is **(Proposal)**, vetoable at the
demo. No new crate, no dependency, no contract change in `curvyo-extension-core`, no key, no
`format_version` change: one new option id of the existing `hinge` choice.

**What the picture shows.** A finger-jointed box (fingers on all four vertical corners and the base),
wall tops level all round. Each side wall rises at its back top corner into a round **ear** in the
wall's own plane, about 3 t in radius, its centre near the back corner and about a t above the
wall top. The right ear shows a round axle end inside a round hole with a dark ring round it, a
running gap: a round part turns in a round hole, flush with the wall's face. The flat lid, open
about 100 to 110 degrees, has its back end between the two ears; no bearing plate, no glued block,
no dowel end stands out. The "rounded back corners" of the lid are the ears in front of them, not a
cut in the lid. The closed pose and the back are not visible.

### Options

Axle (what turns in the ear's hole):
- **a. The Pin's pin and slotted disc (chosen).** The lid's pin (t by 4t/3, decision 4) reaches into
  the ear's hole, the slotted disc is glued onto it inside the hole and turns there with q. The same
  two parts as the Pin, already in the customer's demo (Frage 479: "a small pin glued into a circle
  with a slot"), all from one sheet, and the round axle end in a round hole the picture shows.
- **b. A wooden dowel of a given diameter through both ears.** Rejected: the axis lies in the flat
  lid's mid-plane, so a rod across the box runs through the lid; the lid would need glued knuckle
  blocks under its back edge and a drilled bore, and a second material breaks the spec's user value
  (one sheet, no metal or second material).
- **c. The bare pin in a hole the size of its diagonal** (no disc). Rejected: out of scope in slice 1
  (no bare pin), its four corners wear the plywood hole and the lid starts to rattle.

Where the lid lies:
- **a. On the walls, its back corners cut out round the ears (chosen).** The Pin lid unchanged in
  front (q in from the outer faces, resting on all four tops and the frame); only its back end
  between the ears. Wall tops stay level, as in the picture; catch and hollow are untouched.
- **b. Between the cheek walls along its whole length.** Rejected: the lid stands t above the cheek
  walls' tops, rests on the front and back walls only, and the catch's notch positions move.
- **c. Between raised cheek walls, flush.** Rejected: the cheek walls rise t over the front and back,
  against the level tops in the picture, and the Box corner rule changes at all four corners.

Stop: **the Pin's tail on the hinge wall's outer face (chosen)**, unchanged and tested. A nose on
the ear that the lid rests on is rejected: new geometry, and the lid is cut clear of the ear so
nothing of it reaches the ear.

Drawing the ear: **splice it into the cheek wall's finished contour in `hinge_box/` (chosen)**. A new
`plate.rs` corner kind is rejected (`plate.rs` is over its size budget, Amendment 2 notes; `Round` is
a quarter arc tangent to both edges, an ear is not); a boolean union is rejected (`contour.rs` has
none, and one outline needs none).

### Decision

1. **Option `wall`** of the `hinge` choice, label **"In wall"** (UX notes revision 5), the third cell
   after Pin and Band (no shipped cell moves); default stays `pin`. `mod.rs`'s `Hinge` gains `Wall`;
   the two reads `"band" => Band, else Pin` (`generate`, `sizes_for_tests`) become a match with
   `"wall" => Wall`, an unknown id still Pin with `unknown_hinge`. Rows: as Pin (no radius or slit
   rows; `ShownWhen` unchanged because those name `band` only).
2. **Pivot unchanged.** `Pivot::new(t, theta)` as decision 4: axis at the lid's mid-thickness,
   **a = max(R_h, a_stop(theta))**, tail L, R_d = 3t/2, R_h = R_d + q, R_o = 17t/6, b = 4t/3, the
   table of decision 4, Opening angle 110 to 150 degrees. Why a >= R_h still holds: the disc must
   stay q behind the hinge wall's outer face; with a = a_stop (3.5 mm at the default) the disc would
   reach 1 mm in front of it and rub on the hinge wall's corner end at the cheek wall's inner face.
   One pivot for both pin hinges keeps one set of tests and numbers.
3. **The ear** (`hinge_box/ear.rs`, **(Proposal)** a new module: "the cheek wall's hinge end
   merged with the axis circle"). Section plane of `pivot.rs` (y from the hinge wall's outer face
   to the catch wall, z up from the wall top). The ear is the convex hull of the axis circle
   (centre (-a, t/2), radius R_o) and the two points **P_top = (R_o, 0)** on the top edge and
   **P_side = (0, -R_o)** on the hinge-side edge. It replaces the cheek wall's corner run P_top,
   corner, P_side by: tangent from P_top to the circle, the arc over the top and round the back,
   tangent to P_side (`pivot.rs`'s `hull` logic for a circle and a point, shared within
   `hinge_box/`). The hole R_h on the axis is a hole contour of the cheek wall. At t = 3 mm, 120
   degrees: the ear stands 10t/3 = 10 mm above the wall top (7t/3 above the closed lid, as the
   bearing), 13.2 mm behind the hinge wall's outer face (16.7 at 150 degrees); its ring round the
   hole is at least R_o - R_h = 4t/3 - q (1.8 / 3.8 / 7.8 mm at t = 1.5 / 3 / 6).
4. **Hinge corners.** The ear's circle overlaps the corner column (the t by t column where hinge
   wall and cheek wall meet) below the wall top, so **the cheek walls own the two hinge-side corner
   columns from the top down to R_o**: the hinge wall gets two corner cut-outs t wide and R_o deep
   at its top (`Corner::Notched` with the top edge's depth R_o, if `plate.rs` draws that as is;
   otherwise one additive rule, listed in the PR), the cheek wall is solid there, so no finger slot
   comes nearer the hole than the ring. Below, the two hinge-side vertical joints are fingered over
   the run **h - R_o** by the same finger rule (`fit_fingers` with a fourth span; Joint size and
   the Advanced layout as for every edge); `Sizes.finger` gains that split. The catch-side corners,
   the base and every other edge keep `finger.2` and stay as built. **Least Inner height** stays
   the Pin's 16t/3 (8 / 16 / 32 mm at t = 1.5 / 3 / 6), which leaves the shortened run 5t/2 (3.75 /
   7.5 / 15 mm), enough for the fit's least piece; no new clamp. If the fit asks for more at the
   least Joint size, the implementer raises Inner height with the existing notice and reports the
   bound in the PR. The fourth run counts like the other three for the Joint size bound ("Joint
   size: at most <n> mm on this edge", the tightest run bounds it, as today) and for the Advanced
   used values; at the same size In wall can bound Joint size lower than Pin, which is accepted.
5. **Lid.** `Pivot::lid` plus two cut-outs: at each back corner, from the lid's back edge to
   **R_o + q in front of the hinge wall's outer face** (20.2 mm long at the default, a + L + R_o + q),
   **t** deep across (from q to t + q in from the cheek wall's outer face). The pins stand on the
   cut-out's edge, b wide, centred on the axis, t + q out, so the pin's end is flush with the cheek
   wall's outer face (q beyond the lid plate's nominal edge). **Drawn by a contour splice** like the
   ear: the lid plate is built without its Pin tabs, then each back corner run (from the cut-out's
   start on the long edge round the corner to the back edge) is replaced by cut-out, pin, cut-out,
   back edge. `Edge::Runs` cannot hold it (a run ending at an Open corner, with the pin inside a
   notched corner's square), so `plate.rs` stays unchanged. The lid's back part lies between the ears with q each side; in front it rests
   on the cheek walls as the Pin lid. Catch notches (Amendment 2 decision 3) unchanged.
6. **Discs** `disc-left`, `disc-right`, the Pin's disc (slot widened by c/4), glued onto the pin
   inside the ear's hole, flush with both faces of the cheek wall; it holds the lid on the axis and
   is the bearing. No bearing part. Assembly order (the lid with its pins spans W, the ears' inner
   faces are W - 2t apart): bottom, catch wall, hinge wall and one cheek wall; the lid's pin into
   that ear; the second cheek wall slid on along x so its fingers and its hole take the other pin
   together; the discs glued on from outside last, glue kept off the hole.
7. **Frame, catch, hollow, side.** The frame's tabs start 2t in front of the ear:
   `ring_tab_centres` `from` is **R_o + 2t** for Wall (2t for Pin, as built), so no frame notch lies
   under the ear and the frame still drops in from above. Catch and finger hollow sit on the catch
   wall and do not change. Hinge side (Amendment 2 decision 6): the ears are on the cheek walls'
   hinge ends in the hinge frame, so every side follows; criterion 27's equivalence holds for Wall.
8. **Parts and keys** (decision 8 grammar), in layout and numbering order: `lid`, `bottom`, `front`,
   `back`, `left`, `right`, `ring`, `disc-left`, `disc-right` (9; 8 without the frame). Layout rows:
   the lid; the five plates and the frame; the discs. Pin to Wall keeps the discs' Detach
   memberships; a `bearing-*` membership follows ADR 0082 §10 as a switch to Band does today, no new
   rule. Names (ui-core `part_name`) unchanged: the disc names exist per side (UX notes 13.4).
9. **What an older build does.** PR #547 and #544 know the kind but not `wall`: decision 11 (c)
   applies. The stored outline is shown as stored (ADR 0080); the notice "The Hinge is not known
   here; Pin is used." shows; the next edit there regenerates the object as a Pin box of the stored
   sizes (the additive precedent of Amendment 2 decision 8). No `format_version` change.
10. **Tests.**
    - **Sweep** (decision 12's Pin sweep with Wall): t in {1.5, 3, 6}, theta in {110, 120, 135,
      150}, 0.5 degree steps from 0 to theta. The **ear region** is the part of the cheek wall's
      outline above the wall top (z > 0) or behind the hinge wall's outer face (y < 0): no lid point
      nearer it than q - 1e-6 mm (the tightest place is the closed pose, the cut-out's end against
      P_top). The closed lid resting on the cheek wall's top in front of P_top is the existing "no
      lid point enters a wall" rule, not the ear gap. The first contact before theta is the tail on
      the hinge wall's outer face with delta >= t/2.
    - **Fits:** disc in hole with q, slot = pin + c/4 per side, pin end flush with the cheek wall's
      outer face, the lid's back part q from each ear, all within 1e-6 mm at kerf 0 and after the k/2
      offset at kerf 0.2; no contour of the cheek wall nearer the hole than R_o - R_h.
    - **Joints:** the mating test of criterion 9 at five thicknesses, both runs (the hinge-side run
      from R_o and the catch-side run); the cut-outs of the hinge wall equal the solid of the cheek
      wall within the kerf.
    - **Rest:** every outline simple with its holes reversed at kerf 0 and 0.2; part keys for Wall,
      frame on and off (`tests/part_keys.rs`); criterion 27's equivalence with Wall; the kind's
      default answer with `hinge` `wall`; CPU: a default Wall box in the Pin's 100 ms.
    - **Goldens:** new `hinge_box_wall.txt` (Wall, defaults, frame on) and
      `hinge_box_wall_150_left.txt` (Wall, 150 degrees, kerf 0.2, Hinge side Left, Catch on).
      `generator_schemas.txt` re-blessed for the hinge-box entry only (the third option); every
      other golden byte for byte.

### Implementation notes (slice 4, 2026-11-29)

Built as decided; where the text left a choice open:

- **Hinge corners:** `Corner::Notched` with the top edge's depth R_o draws the t by R_o cut-out
  as is (`extent` and `corner_nodes` take that depth); `plate.rs` is unchanged. Both hinge-side
  vertical runs are `Fingers::new(R_o, h, ..)` on the fourth split.
- **Fourth span:** `fields/joints.rs` gains `fit_finger_spans` over any number of spans;
  `fit_fingers` (the Box) delegates with its three, so its output is unchanged. The hinge box
  passes `h - R_o` for In wall only; `Sizes.hinge_run` holds that split.
- **Ear and lid** (`hinge_box/ear.rs`): one splice that replaces a corner between two lines. The
  ear is the tangent from P_side, the arc of R_o round the back and over the top, the tangent to
  P_top; the lid is the Pin lid with plain long edges and its two back corners `Corner::Notched`
  (`depths` t and a + L + R_o + q), each pin spliced into its cut-out's edge.
- **Least Inner height** stays 16t/3 for In wall; no further bound was needed.

### Consequences of Amendment 3

- `hinge_box/` gains `ear.rs` and a third arm in `mod.rs`, `clamp.rs` (Wall as Pin) and `walls.rs`
  (the hinge corners, the ear splice, the frame's `from`), and a lid splice. `plate.rs`, `boxes/`
  and `fields/` keep their behaviour (decision 4 names the one `plate.rs` fallback); `fit_fingers` takes one more span for this kind only.
- Pin and In wall share one pivot: a change of b, R_d or q moves both, and their goldens.
- The ear has no rows; if the demo shows it weak at 1.5 mm, R_o changes in one place.
- At small inner depths the frame keeps no tab once the run in front of the ear is shorter than a
  tab (below about 17.5 mm inner depth at 3 mm, about 35 mm at 6 mm), as the Band does today below
  about 24 mm at 3 mm (`ring_tab_centres`); no new clamp.
- Which hinge is the default stays Pin; switching the default is the customer's (`CLAUDE.md` §3),
  asked at the demo (spec criterion 41), a one-line change of the schema `default`.

## Amendment 3 follow-up: default and axle hole

Customer, PR #550 review 2026-11-30: In wall becomes the default `hinge` (an absent id reads In
wall; an unknown id still reads Pin, decision 11), and the axle hole becomes a row `hinge_hole`
(Pin and In wall, automatic at its least). No format change: a new row is additive, and a box stored
without `hinge` before this change now reads In wall (pre-release, customer: old files do not
matter). Frage 484 HINGE-EAR A (customer, 2026-11-30): the In wall pin sits at the lid's very back
(the lid's tail is the pin's half width, no stop); the axis lies `pin/2 + t/2` behind the back wall,
the least that lets the lid's back corner turn clear of the wall's top edge through a full half
turn, and the ear's ring is one thickness (11.2 mm behind the wall at 3 mm, from 13.2 mm). The
Opening angle row is hidden for In wall (the stored value is kept); the lid opens freely. Pin and
Band are unchanged.

## Amendment 3 follow-up 2: pin of one thickness, catches near the ends

Customer, PR #553 review 2026-11-30 (**not** a row): the disc is a circle with a slot open to its
rim, closed one thickness from the far side, and the lid's pin fills it (diameter less one
thickness, was 4 t / 3 long); the pin sits at the very back of the lid and the In wall axis lies
`pin reach + t/2` behind the wall. Frage 485 A: each
catch's centre is 6 t from its end of the catch wall, at most a quarter of it (amends Amendment 2
decision 2's quarter and three quarters).

## Amendment 4 (2026-11-30): part badges and glue marks (spec `0167` criteria 49 and 50)

Customer 2026-11-30: finish the hinge box; the number of a part is the badge on the canvas and the
maker sees where the pivot is glued. This reverses decision 10's "No overlay marks".

- **Badges.** `Generated.marks.on_parts` holds one `Mark::Piece` per part, numbered by the part's
  place in `parts` (lid, bottom, catch wall, hinge wall, cheek walls, frame when on, then the
  bearings and discs), so the numbers move up with the frame off and are those of criteria 4 and
  35 for every hinge. `at` is the middle of the part's bounding box when that is material, else the
  grid point of it with most room round it (the seat frame's band, a disc beside its slot); the Band
  lid's badge sits on the free leaf. `length` is the part's shorter side (the free leaf's for the
  Band lid).
- **Variant (additive).** `Mark::Glue { outline }`, a convex polygon in the object's frame, on a
  part; the overlay hatches it with the 45 degree stripes of a bend band (`Tone::Stripe`, never the
  warning tone). One new variant, no field renamed: no `format_version` change (marks are never
  stored, cut, exported or in the job).
- **Rule of `Mark::Piece.length` on a part.** Zero means the size does not matter (the Rounded
  box's pieces, unchanged); a positive length below 24 screen pixels leaves the badge out, as a
  footprint stretch does.
- **Glue.** Pin: the bearing's hull cut to the side wall's outer face (`Pivot::glue_area`) on each
  cheek wall, and the outermost thickness of each pin on the lid, where the disc is glued. In wall:
  the same pin ends, nothing on the cheek wall. Band: none.
- **Shell.** `draws_marks` is true for the hinge box; `marks_of` regenerates the box as it does for
  the path box.
