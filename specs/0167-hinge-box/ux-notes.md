# 0167 Hinge box: UX notes

ux-engineer, 2026-11-29, **revision 3** (aligned with ADR 0106 revision: Pin 110 to 150, bearings, parts per hinge; was revision 2 for Frage 481 C) (slice 1, product owner brief: Frage 481 C, one choice **Hinge: Pin | Band**, criteria 1 to 18; the lid is one plate that turns, the back wall and side walls stay plain Box plates, no strip, no rounded side-wall corner). Revision 1 was written for the slit strip only; sections 3, 6, 7, 9 and 11 are rewritten, 2, 4 and 5 amended, the rest stands. Checked against `specification.md` (Draft of
2026-11-29, criteria 1 to 18, Fragen 474 to 479 and 481 answered), `preview.md`, the shipped generators and
their notes: `specs/0141-parametric-generators/ux-notes.md` (sections 1 to 15; the contract),
`specs/0147-rounded-box/ux-notes.md` (sections 1 to 10; the curved top is the nearest precedent: the
strip that is lid and back in one piece, bent by a slit arc), `specs/0149-path-box/ux-notes.md`
(section 3, bend band and piece badges), `specs/0151-generator-ui-polish/ux-notes.md` (slice 2 set up
then place, slice 3 presets), `specs/0155-generator-joint-options/ux-notes.md` (the Advanced group),
`docs/design-system.md` (rows "Value field", "Parameter handle", "Parameter handle layout", "Corner
radius readout and chip texts", "Drag ghost", "Live preview outline", "Hidden, not disabled",
"Modifier badge", "Pending generator block", "Generator preset row") and the code as built
(`GeneratorsBar.tsx`, `GeneratorBlock.tsx`, `rounded_box/schema.rs`, `boxes/schema.rs`,
`instance_notice.rs`, `instance_view.rs`). `adrs.md` was not written yet; keys named here are the
spec's or the shipped ones and follow the ADR where it differs.

Customer rules applied: no popups in the panel, no operating tips or hint labels, no notice after a
success, hidden not disabled, plain fields. No new colour token, no new component: the Hinge box is a
further generator of the `0141` contract, so everything not named here is as there and as `0147`.
Every choice that no criterion fixes is **(Proposal)**, vetoable at the demo.

## 1. The Generators bar segment (criterion 1, Frage 474 A)

- **A further segment** of the `role="radiogroup"` "Generator": text **"Hinge box"** (the spec's
  name) with Lucide **`PackageOpen`** 16px (lucide-react 1.50) **(Proposal)**. The glyph is the Box's
  isometric cube with its top opened, so it reads "the box that opens" next to Box's closed cube.
  Checked against the other candidates: `Archive` is a lid on a front-view box but already means a
  file archive in `FormatsBrokenBlock.tsx`; `PanelTopOpen` reads as a window panel. `PackageOpen` is
  used nowhere else in the app.
- **Order.** Built-ins by the segment text (`0065` criterion 3, `0147` section 1): **Box, Box from
  path, Code, Gear, Hinge box, Rounded box**. The manifest entry goes between Gear and Rounded box.
  The spec's "next to Box, Gear and Rounded box" is met by the name rule; the two boxes with slit
  hinges do not sit side by side, as Box and Rounded box do not.
- **Width.** As wide as its name on one line, 84px at least (the built `segmentWidth`): about 110px.
  Six segments fit an 800px window's bar; a narrower bar wraps whole segments by the bar overflow
  rule, never a name.
- Arming, release, the pending block and placing are `0151` slice 2 unchanged (customer decisions of
  2026-11-28: a placement returns to Select with the new object selected). Pending subject **"New
  hinge box"**; steps **"Add hinge box"**, **"Hinge box: <field>"** (criterion 10),
  **"Convert hinge box to paths"**. Layers glyph `PackageOpen`, name "Hinge box"; subject line "Hinge
  box", "2 hinge boxes"; status bar "Hinge box · <page>". `noun()` in `instance_notice.rs` already
  gives "hinge box".
- **Presets** (`0151` slice 3) need nothing: the preset row is the block's first row, the automatic
  name is "Hinge box preset", the Library Generators set gets a "Hinge box" tile drawn from the
  default ghost.
- **For the implementer, touch points:** `GLYPHS` in `GeneratorsBar.tsx` (add `PackageOpen`), the noun
  to glyph map in `LayerRow.tsx` (`"hinge box": PackageOpen`), the manifest order comment in
  `curvyo-generators-core/src/manifest.rs`.

## 2. Ghost and placing (criterion 1)

- **Ghost** in the "Drag ghost" look, drawn from the pending values (`0151` section 2), in the flat
  layout of section 7, centred on its layout box, snapping as a move. It draws the **outer outline of
  every part of the chosen hinge** (Pin: lid with its pins and tail, the plates, bearings and discs; Band: lid and plates) **with their fingers and the hollow** and **no slits** (the `0147` section 2 rule: a
  slit field at low zoom is grey noise and costs a frame). The Band lid is its plain outline, the band is not drawn in the ghost. **(Proposal)**
- Click or Enter places at the ghost (`0151` section 2.6); one step "Add hinge box"; selected; Select.

## 3. The Generator block (criteria 1 to 3, 11, 14, 15)

The `0141` block as built: preset row first (`0151` P1), then a heading per group, every number a
Value field 244 x 28px, choices as choice strips, on/off as a `PanelSwitch` row, Advanced collapsed,
Parts (section 9, not slice 1), Convert to paths last. Groups and rows in schema order
**(Proposal)**:

| Group | Row | Element, default | Shown when |
|---|---|---|---|
| Size | Inner width, Inner depth, Inner height | length; 120, 80, 50 mm | always |
| Material | Thickness | length, 3 mm, 1.5 to 6 mm (criterion 11) | always |
| | Kerf compensation | length, 0 | always |
| Hinge | **Hinge** | choice strip **Pin / Band**, default **Pin**, cells 64 and 64px | always |
| | Opening angle | angle, 120 degrees; **Pin 110 to 150, Band 45 to 180** | always |
| | Hinge radius | length, **automatic** (3 t, 9 mm at 3 mm; Frage 476 A) | Hinge **Band** |
| | Slit pattern | choice strip **Straight / Offset / Wave**, default **Offset**, cells 80, 80, 84px | Band |
| | Slit width, Slit spacing | length, automatic (kerf + 0.3 mm; 0.22 x Hinge radius) | Band |
| | Slit rows | count, automatic | Band and Slit pattern Offset (as `0147`) |
| Lid | Finger hollow | switch, on | always |
| | Hollow width, Hollow depth | length, 20 and 10 mm (criterion 10 says 20 x 8; 11.5) | Finger hollow on |
| | Lid seat frame | switch, on, with its ring row(s) exactly as the Rounded box's Lid seat (`0147`, shared code, criterion 15) | always |
| Layout | Gap | length, 5 mm | always |
| Advanced | Joint pattern, Joint count, Joint size, Joint gap, Joint spread | as `0155` slices 3 and 4 | collapsed by default; Gap and Spread for Centred with count 2 or more |

- **The Hinge row** is the first row of the Hinge group, so the choice that decides which rows follow
  sits above them. A choice strip named **"Hinge"** with cells **"Pin"** and **"Band"** (Frage 481 C;
  Pin first because it is the default). It names itself; no caption, no hint text. **Hidden, not
  disabled**: choosing Pin removes Hinge radius and the four slit rows, choosing Band adds them, in the
  same frame; the group heading stays. Pin shows two rows in its group (Hinge, Opening angle); the
  bearing, pin and disc sizes derive from Thickness and have no rows (criterion 3).
- **Switching keeps the hidden values** (criterion 3): an own Hinge radius, slit pattern or slit value
  returns when Band is chosen again; an automatic one stays automatic. One undo step **"Hinge box:
  Hinge"**.
- **Opening angle** is a Value field with unit degrees, 120 by default, the same row and key for both
  hinges, so a switch keeps the angle; for Pin a value below the tail's least angle is clamped
  (section 5), for Band it runs 45 to 180.
- **Lid seat frame** sits in Lid beside the hollow rows because the frame is the closed stop for the lid
  in both hinges. Its row(s), label and track are the Rounded box's, from the shared code (criterion
  16); this box adds nothing to them.
- **Labels.** "Thickness", as the Box: one thickness for every part, so "Wall" says nothing. "Inner
  depth" and "Inner height", as the Box and the Rounded box, for the same keys (the spec writes "Depth"
  and "Height"; for the product owner, 11.1).
- **The "Hinge" heading holds the choice and, for Band, the slit rows**, not `0147`'s "Slits": the
  slits exist only for the hinge, and Hinge radius sizes them. The slit rows keep their labels, keys,
  automatic values and tracks, so a maker who knows the Rounded box finds the same fields; their
  group (Hinge, not Slits) is the named exemption of criterion 16. **Wall
  slits** and **Bend through tabs** are not in the schema: the shared `slits()` group must be built
  without both, not hidden by a condition.
- **Hinge radius** (Band) sits after Opening angle. Its automatic state is the `0147` section 3 look:
  value and unit in `--panel-muted-fg`, `aria-valuetext` "9 millimetres, automatic", tooltip "Hinge
  radius: 9 mm, automatic", reset icon hidden. A drag, click, arrow or typed value makes it the maker's
  own; the reset slot or Ctrl+Backspace returns it to automatic, step **"Hinge box: Automatic hinge
  radius"**. While automatic it follows Thickness (3 t); an automatic value that a dependent bound
  limits shows the used value, still muted, with no notice.
- **Slit spacing automatic follows the Hinge radius** (0.22 x r), so a radius change moves the muted
  spacing in the same frame; an own spacing stays, clamped if it no longer fits.
- **Finger width is one row: "Joint size" in Advanced** (the Box precedent, `0155` criterion 25 and
  `boxes/schema.rs` `joint_layout`); the spec lists no separate row (criterion 14). Default
  **automatic, 2 t** (muted "6 millimetres, automatic"), so it follows the 1.5 to 6 mm range.
  **(Proposal)**
- **No Joints group** in slice 1: no Clearance row in the spec. If the product owner adds it, it is a
  **Joints** group with that one row between Lid and Layout, as the Box (11.3).
- **No row for the pin, bearing or disc, a hard stop or a catch.** The Pin's stop is its tail, sized by
  Opening angle; the Band has no hard stop. Slice 2 adds a switch **Catch** under Lid; slice 3 a choice
  strip **Hinge side** at the top of Hinge and a **Lid overhang** length in Lid. Direction only, each
  its own criteria.
- **Strips and switches name themselves**: "Hinge", "Slit pattern", "Finger hollow", "Lid seat frame".
  No captions.

## 4. Tracks (as `0141` section 15.3)

Lengths show two decimals unless named; Kerf three. t is Thickness.

| Field | Track | Curve | Step (Shift, Ctrl) | Note |
|---|---|---|---|---|
| Inner width, Inner depth, Inner height | 10 to 500 mm, to the schema max | log | 1 (10, 0.1) | as the Box |
| Thickness | 1.5 to 6 mm (the schema range) | linear | 0.1 (1, 0.01) | criterion 9 |
| Kerf compensation | 0 to 0.5 mm | linear | 0.01 (0.1, 0.001) | as the Box |
| Opening angle | Pin 110 to 150, Band 45 to 180 degrees | linear | 1 (10, 0.1) | default 120; the range follows the Hinge choice |
| Hinge radius (Band) | 3 to 80 mm, to the schema max | log | 0.5 (5, 0.05) | automatic 3 t; dependent 2 t to the upper bound of section 5 |
| Slit width (Band) | 0.2 to 2 mm | linear | 0.05 (0.5, 0.005) | as `0147`; three decimals |
| Slit spacing (Band) | 0.5 to 20 mm | log | 0.1 (1, 0.01) | as `0147`; Wave raises the minimum |
| Slit rows (Band) | 1 to 10 | linear | 1 (10, -) | as `0147` |
| Hollow width | 5 to 60 mm | linear | 1 (10, 0.1) | default 20 mm |
| Hollow depth | 2 to 30 mm | linear | 0.5 (5, 0.05) | default 10 mm (11.5); at least half the width |
| Gap | 0 to 50 mm | linear | 1 (10, 0.1) | as the Box |
| Advanced rows | as `0155` | | | Joint size automatic 2 t |

## 5. Clamping (criteria 2, 8, 10, 11)

`0141` sections 6 and 15.2: applied clamped, the notice under the field, no dialog; the two forms
the built `clamp_notice` writes. Numbers at the defaults (120 x 80 x 50, 3 mm):

- Schema bound: "Thickness set to 1.5 mm, the minimum." / "Thickness set to 6 mm, the maximum."
- **Pin:** "Opening angle set to 110 degrees, the least this hinge box allows." / "Opening angle set to 150 degrees, the most this hinge box allows." (criterion 8). **Band:** "Opening angle set to 45 degrees, the minimum." / "180 degrees, the maximum."
- **Band:** "Hinge radius set to 6 mm, the least this hinge box allows." (2 t, or more where the band needs it
  for two slit columns, criterion 9)
- **Band:** "Hinge radius set to <n> mm, the most this hinge box allows." (the value that leaves the free
  leaf at least 4 t, criterion 11; the number follows the ADR and the Opening angle).
- "Inner depth set to <n> mm, the least this hinge box allows." (Band: a lid that cannot hold back
  leaf, band and free leaf; criterion 11, numbers from the ADR) / "Inner height set to <n> mm, the
  least this hinge box allows."
- "Hollow width set to <n> mm, the most this hinge box allows." (clear of the front wall's side
  fingers, criterion 8)
- "Hollow depth set to 25 mm, the most this hinge box allows." (h / 2, as `0147` §10.10) / "Hollow
  depth set to 10 mm, the least this hinge box allows." (half the width)
- Kerf compensation, Slit width, Slit spacing ("the least the Wave pattern allows"), Slit rows as
  `0147` section 5; the joint rows as `0155` ("Joint size: at most 24 mm on this edge").
- **Knock-on** in the same step, the sentence under the edited field names the other field: a smaller
  depth or a larger Opening angle clamps an own Hinge radius (Band); a switch from Band to Pin clamps an Opening angle below Pin's least (the sentence names Opening angle); a thicker material raises it to 2 t; a narrower box
  clamps the hollow width. Every sentence names a field, none names a part, none explains a cause
  (no-hint rule).

## 6. Knobs and canvas marks (criteria 4, 7)

**Knobs** (the `0141` section 9 "Parameter handle": 10px knob, 12px hit, readout chip, Shift whole
mm, double-click entry chip, one step per drag, Escape restores), in the object frame:

| Handle | Position | Drag | Readout |
|---|---|---|---|
| Inner width | bottom (2), middle of its right edge, on the finger root line | along its normal | "Inner width 120.0 mm" |
| Inner depth | bottom, middle of its back edge, on the root line | along its normal | "Inner depth 80.0 mm" |
| Inner height | front wall (3), top edge, midway between the hollow's right side and the edge's right end (the edge's middle with the hollow off) | along its normal | "Inner height 50.0 mm" |

- **Hinge radius has no knob** any more: the side walls are plain and the radius lives only on the
  Band lid, which its slits already show (revision 1 drew a knob on a rounded side-wall corner; that
  corner is gone). **No knob for Opening angle** either: an angle on a flat layout has no handle to
  drag, the field is the control **(Proposal)**.
- No knobs for Thickness, Kerf, slit values, the hollow, Gap or the joint rows (`0147` section 6).
- A value or knob drag shows the blue live preview of every part with its slits (`0141` section 7).

**Marks**, while the box is selected alone (not during a Select drag), `aria-hidden`, no hit area,
never cut, exported or in the job, gone with Object to path **(Proposal)**:

- **Part badges** (criterion 4: "the number is the badge"): the "Modifier badge" look of `0149`
  section 3 (16px circle, solid `--accent`, white 10px tabular digit, 1px white ring, DOM) at each
  part's middle; on the lid at the middle of the plate (Band: of the free leaf). Numbers follow
  criterion 4 and move up when the frame is off: **Pin 1 to 11, Band 1 to 7**. A part under 24px on
  screen leaves its badge out, which drops the Pin's bearings and discs at low zoom (17 and 9 mm). Left
  and right side walls, bearings and discs look alike mirrored: the numbers tell them apart.
- **Glue area (Pin only):** each side wall carries a 45 degree stripe hatch (1px every 4px,
  `--drag-ghost`, the `0149` bend band's look, no new token) over the footprint of the bearing's lobe on
  its outer face, so the maker sees where the bearing is glued; the same hatch marks the pin tab's end
  on the lid where the disc is glued. Never red: a placement fact, not a warning.
- **Band** has no hinge mark: the slits show the band, a hatch would hide the pattern the maker
  chose. No seam tick, no corner crosses.

## 7. Layout of the parts (criterion 13)

- **Flat layout** as `0147` §10.11 **(Proposal)**: the lid alone in the first row, lying with its front
  edge at the left (Pin: the pins and the tail at the back, the right end); the second row in number
  order, **bottom 2, front 3, back 4, left 5, right 6, seat frame 7**, `gap + kerf` apart; for Pin a
  **third row** with the small parts in number order, **left bearing 8, right bearing 9, left disc 10, right
  disc 11**, everything centred on the origin. The side walls lie with the front edge at the left and
  the top edge up; wall 6 is wall 5's outline flipped. One thickness, so no thickness runs.
- **Resize:** proportional only, corner handles, the factor on Inner width, depth and height; readout
  the layout's outer size ("W × H mm"). Opening angle, Hinge, Hinge radius (own or automatic),
  Thickness, Kerf, slit values, the hollow and Gap stay; a value that no longer fits is clamped and its
  sentence goes to the canvas notice slot on release.
- **Object to path** (Select bar) and **Convert to paths** (the block's last button): every plate and
  small part as separate closed paths, the slits as holes, selected, one step "Convert hinge box to
  paths".
- Files and an unknown kind: as `0141` section 12; nothing in the UI marks a format.

## 8. Operations (criterion 11)

The box is one object for `0101`, as the Rounded box of slice 1: assigning it to an operation
assigns every part; the Operations panel lists it once. One thickness and one sheet (the spec's user
value), so slice 1 needs no per-part control.

## 9. Detach part (no criterion in slice 1)

The Rounded box's Parts group (`0147` section 9, built) would fit unchanged: a **Parts** group after
Advanced and before Convert to paths, one row per part in number order, **Lid, Bottom, Front, Back, Left side, Right side, Seat frame** and for Pin **Left bearing, Right bearing, Left disc, Right disc**, each with its operation muted and **Detach** / **Attach**. The spec has no
criterion for it, and with one thickness the use is smaller than on the Rounded box (a different power
for the Band lid would be the case). **Not in slice 1** unless the product owner adds a criterion
(11.4); until then the block shows no Parts group (`part_name` returns none for this kind's keys).

## 10. Accessibility and keyboard

Tab order is screen order: preset button, Save as preset, the Size fields, Thickness, Kerf, Hinge (one stop, arrows inside), Opening angle, for Band Hinge
radius, Slit pattern (one stop, arrows inside) and the slit fields, Finger hollow (Space toggles) and its
fields, Lid seat frame, Gap, the Advanced header (Enter or Space opens it) and its rows, Convert to paths, then the
Style sections. Automatic values say so in `aria-valuetext`; badges and the glue hatch are
`aria-hidden` (their facts reach a screen reader through the field values and the notices). No new
key or chord; nothing animates. Large documents: the ghost has no slits and the slit preview is
coalesced per frame (`0141` section 7); criterion 10's CPU-time test covers the 400-slit box.

## 11. For the product owner and the architect

Open points, each with the default these notes are written at:

1. **Labels (PO).** Criterion 2 says "Material thickness", "Depth", "Height"; the notes use the Box's
   "Thickness", "Inner depth", "Inner height" (same keys, same words across kinds). Default: the
   Box's labels.
2. **Finger width twice (PO).** Criterion 2 lists Finger width, criterion 12 Joint size in Advanced.
   Default: one row, "Joint size" in Advanced, automatic 2 t (section 3). The architect names the key
   (`finger_width` as the Box, or `joint_width` as the Rounded box) and confirms it can be automatic.
3. **Clearance (PO).** The Box has a Joints group with Clearance; criterion 2 has none. Default: no
   Joints group; with Clearance, a Joints group between Lid and Layout.
4. **Detach part (PO, architect).** In no criterion. Default: not in slice 1. If added: the
   architect widens `DETACHABLE_KIND` in `curvyo-ui-core/src/instance_view.rs` (it names the
   rounded box only) and makes `part_name` kind-aware (today `base` reads "Inner base" and `left`
   "Left end plate", wrong for this box); the format follows ADR 0082 §10.
5. **Hollow defaults (PO, architect).** Criterion 8 says 20 x 8 mm "as `0147` criterion 13", but
   `0147`'s clamp keeps the depth at least half the width (a U notch), which makes 20 x 8 clamp to
   20 x 10 on the first edit. Default: **20 x 10 mm** (the spec's width, the U rule kept);
   alternative 16 x 8 as `0147`.
6. **Band bounds and Pin's least angle (architect).** Criterion 11 gives the free leaf at least 4 t as the
   Hinge radius bound and the tail's existence as Pin's range 110 to 150 degrees (ADR 0106 decision 4); the
   other clamp numbers in section 5 follow the ADR. Same for the least Inner height and depth.
7. **Marks (architect).** The Rounded box still emits `Marks::default()`, so `0147` §10.8 and §10.9
   were never built; this box would be the first with part badges. Section 6 needs a
   part badge (`overlay` in `curvyo-ui-core/src/path_box_marks.rs` draws only `Piece` badges from
   `on_parts`) and, for Pin, a glue area on side walls and pins: reuse `Mark::Piece`
   (documented as a wall piece; `on_parts` already draws it) or a `Mark::Part`. Default: badges and side wall bands in slice 1; if the architect defers
   the marks, they come with the `0151` canvas-marks slice for both boxes, and criterion 3's "the
   number is the badge" moves with them.
8. **Notices naming parts (PO).** Criterion 3 says the number is also "the name in notices"; every
   slice-1 notice is a clamp naming a field (section 5). Default: no notice names a part in slice 1.
9. **Hinge labels (PO).** "Hinge" with cells "Pin" and "Band"; the spec writes "pin pivot" and "living-hinge band". Default: the short words, the row names itself.
10. **Glue hatch (architect).** Section 6's glue area is a mark on side walls and lid pins; default: the same overlay as the badges; if deferred, only the badges ship and the hatch moves with the `0151` canvas-marks slice.
11. **Brief items not in the spec (lead).** Catch and hinge side are later slices; section 3 sketches only where their rows go.

To go into `docs/design-system.md` when Done: the Hinge box segment and glyph `PackageOpen`, the
"Hinge" group with its Pin | Band choice, the automatic Hinge radius, the part badges and the glue hatch.
