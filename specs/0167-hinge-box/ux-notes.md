# 0167 Hinge box: UX notes

ux-engineer, 2026-11-29, **revision 5** (slice 4, the In wall hinge, criteria 34 to 41: section 16 is new, the Hinge row of section 3 gains the third cell; written by the lead with the UX role merged, every choice **(Proposal)**). Was **revision 4** (slices 2 and 3 and the alignment, against the product owner's draft criteria 19 to 33: sections 12 to 15 are new; sections 3, 4, 5, 9, 10 and 11 are corrected to the block as shipped in PR #544: the label "Lid seat", hollow 16 x 8 mm, the Joints group with Clearance, toggle buttons, choice cells that fill 244px, the shared Thickness track, the thickness clamp sentences, Detach built; the Lid overhang is out of scope). Was **revision 3** (aligned with ADR 0106 revision: Pin 110 to 150, bearings, parts per hinge; was revision 2 for Frage 481 C) (slice 1, product owner brief: Frage 481 C, one choice **Hinge: Pin | Band**, criteria 1 to 18; the lid is one plate that turns, the back wall and side walls stay plain Box plates, no strip, no rounded side-wall corner). Revision 1 was written for the slit strip only; sections 3, 6, 7, 9 and 11 are rewritten, 2, 4 and 5 amended, the rest stands. Checked against `specification.md` (Draft of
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
Value field 244 x 28px, choices as choice strips, on/off as a 244 x 28px toggle button (`docs/ui-elements.md` §6, the `Check` glyph), Advanced collapsed,
Parts (section 9, not slice 1), Convert to paths last. Groups and rows in schema order
**(Proposal)**:

| Group | Row | Element, default | Shown when |
|---|---|---|---|
| Size | Inner width, Inner depth, Inner height | length; 120, 80, 50 mm | always |
| Material | Thickness | length, 3 mm, 1.5 to 6 mm (criterion 11) | always |
| | Kerf compensation | length, 0 | always |
| Hinge | **Hinge** | choice strip **Pin / Band / In wall** (slice 4, section 16), default **Pin**, cells fill 244px (122 each as built; 80, 80, 84 with the third cell) | always |
| | Opening angle | angle, 120 degrees; **Pin 110 to 150, Band 45 to 180** | always |
| | Hinge radius | length, **automatic** (3 t, 9 mm at 3 mm; Frage 476 A) | Hinge **Band** |
| | Slit pattern | choice strip **Straight / Offset / Wave**, default **Offset**, cells 80, 80, 84px | Band |
| | Slit width, Slit spacing | length, automatic (kerf + 0.3 mm; 0.22 x Hinge radius) | Band |
| | Slit rows | count, automatic | Band and Slit pattern Offset (as `0147`) |
| Lid | Finger hollow | switch, on | always |
| | Hollow width, Hollow depth | length, 16 and 8 mm (the shared row, as built) | Finger hollow on |
| | Lid seat, Ring thickness | toggle button **"Lid seat"** (the shared label; the part is "Seat frame"), on; Ring thickness automatic, as the Rounded box (`0147`, shared code, criterion 15) | always; Ring thickness with Lid seat on |
| | Catch (slice 2) | toggle button, off | always (section 12) |
| Joints | Clearance | length, 0 (as the Box, as built) | always |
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
- **Lid seat** sits in Lid beside the hollow rows because the frame is the closed stop for the lid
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
  `boxes/schema.rs` `joint_layout`); the spec lists no separate row (criterion 14). As built:
  key `finger_width`, **6 mm, not automatic**, the Box's row exactly (criterion 16; revision 3's
  "automatic, 2 t" is void).
- **Joints group** with Clearance between Lid and Layout, as the Box (built in slice 1; revision 3 had none).
- **No row for the pin, bearing or disc, a hard stop or a catch.** The Pin's stop is its tail, sized by
  Opening angle; the Band has no hard stop. Slice 2 adds the toggle button **Catch** as the last row of
  Lid (section 12), slice 3 the choice strip **Hinge side** as the second row of Hinge (section 13).
  No Lid overhang row (out of scope).
- **Strips and switches name themselves**: "Hinge", "Hinge side", "Slit pattern", "Finger hollow", "Lid seat", "Catch".
  No captions.

## 4. Tracks (as `0141` section 15.3)

Lengths show two decimals unless named; Kerf three. t is Thickness.

| Field | Track | Curve | Step (Shift, Ctrl) | Note |
|---|---|---|---|---|
| Inner width, Inner depth, Inner height | 10 to 500 mm, to the schema max | log | 1 (10, 0.1) | as the Box |
| Thickness | 0.1 to 12 mm, the shared row's track (schema 0.1 to 50) | linear | 0.1 (1, 0.01) | no kind reports a thickness drag limit today, so the drag runs to 12 and the value clamps on release with its sentence (as built); section 14 |
| Kerf compensation | 0 to 0.5 mm | linear | 0.01 (0.1, 0.001) | as the Box |
| Opening angle | Pin 110 to 150, Band 45 to 180 degrees | linear | 1 (10, 0.1) | default 120; the range follows the Hinge choice |
| Hinge radius (Band) | 3 to 80 mm, to the schema max | log | 0.5 (5, 0.05) | automatic 3 t; dependent 2 t to the upper bound of section 5 |
| Slit width (Band) | 0.2 to 2 mm | linear | 0.05 (0.5, 0.005) | as `0147`; three decimals |
| Slit spacing (Band) | 0.5 to 20 mm | log | 0.1 (1, 0.01) | as `0147`; Wave raises the minimum |
| Slit rows (Band) | 1 to 10 | linear | 1 (10, -) | as `0147` |
| Hollow width | 5 to 60 mm | linear | 1 (10, 0.1) | default 16 mm |
| Hollow depth | 2 to 30 mm | linear | 0.5 (5, 0.05) | default 8 mm; at least half the width |
| Gap | 0 to 50 mm | linear | 1 (10, 0.1) | as the Box |
| Advanced rows | as `0155` | | | Joint size 6 mm, not automatic, as the Box (as built) |

## 5. Clamping (criteria 2, 8, 10, 11)

`0141` sections 6 and 15.2: applied clamped, the notice under the field, no dialog; the two forms
the built `clamp_notice` writes. Numbers at the defaults (120 x 80 x 50, 3 mm):

- Thickness (as built, section 14): "Thickness set to 1.5 mm, the least this hinge box allows." / "Thickness set to 6 mm, the most this hinge box allows." The row's own bounds (0.1, 50) never show here: a typed 0.05 or 80 gives the one sentence of the last clamp (`set_clamp` keeps one per key).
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
  depth set to 8 mm, the least this hinge box allows." (half the width, at the 16 mm default)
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

**Marks** (built, criteria 49 and 50, ADR 0106 Amendment 4: drawn as overlay strokes with the 16px disc of the Rounded box's badges, not as DOM; In wall: the same pin hatch, none on the cheek wall; the numbers are the generated part order), while the box is selected alone (not during a Select drag), `aria-hidden`, no hit area,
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
  the layout's outer size ("W × H mm"). Opening angle, Hinge, Hinge side, Catch, Hinge radius (own or automatic),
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
for the Band lid would be the case). **Built in slice 1** (PR #544, `hinge_box_part` in
`curvyo-ui-core/src/instance_view.rs`); slice 3 makes the names follow the Hinge side (section 13.4).

## 10. Accessibility and keyboard

Tab order is screen order: preset button, Save as preset, the Size fields, Thickness, Kerf, Hinge (one stop, arrows inside), Hinge side (one stop), Opening angle, for Band Hinge
radius, Slit pattern (one stop, arrows inside) and the slit fields, Finger hollow (Space toggles) and its
fields, Lid seat and Ring thickness, Catch, Clearance, Gap, the Advanced header (Enter or Space opens it) and its rows, Convert to paths, then the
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
   Settled: one row, "Joint size" in Advanced, `finger_width` 6 mm as the Box (as built; section 3). The architect names the key
   (`finger_width` as the Box, or `joint_width` as the Rounded box) and confirms it can be automatic.
3. **Clearance (PO; settled: built with a Joints group, revision 4).** The Box has a Joints group with Clearance; criterion 2 has none. Default: no
   Joints group; with Clearance, a Joints group between Lid and Layout.
4. **Detach part (PO, architect; settled: built in slice 1, revision 4).** In no criterion. Default: not in slice 1. If added: the
   architect widens `DETACHABLE_KIND` in `curvyo-ui-core/src/instance_view.rs` (it names the
   rounded box only) and makes `part_name` kind-aware (today `base` reads "Inner base" and `left`
   "Left end plate", wrong for this box); the format follows ADR 0082 §10.
5. **Hollow defaults (PO, architect; settled: 16 x 8 mm, the shared row, revision 4).** Criterion 8 says 20 x 8 mm "as `0147` criterion 13", but
   `0147`'s clamp keeps the depth at least half the width (a U notch), which makes 20 x 8 clamp to
   20 x 10 on the first edit. Revision 3 default was 20 x 10 mm (the spec's width, the U rule kept);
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
11. **Brief items not in the spec (lead; settled).** Catch and Hinge side are sections 12 and 13; open points of revision 4 are in section 15.

To go into `docs/design-system.md` when Done: the Hinge box segment and glyph `PackageOpen`, the
"Hinge" group with its Pin | Band choice, the automatic Hinge radius, the part badges and the glue hatch.

## 12. Slice 2: Catch (criteria 19 to 24)

**Row.** A toggle button **"Catch"** (244 x 28px, `Check` glyph, the panel look of every generator
on/off row; `aria-pressed`; Enter and Space toggle), **off** by default, the **last row of Lid**:
Finger hollow, Hollow width, Hollow depth, Lid seat, Ring thickness, **Catch** **(Proposal)**. Last,
not between the hollow and the seat, so the shared hollow and seat rows keep the order and
neighbours they have in the Rounded box (criterion 16) and no shipped row moves. It shows for both
hinges and whether Finger hollow and Lid seat are on or off (hidden, not disabled, needs no case
here). Undo step **"Hinge box: Catch"**. Tab order: after Ring thickness (or Lid seat), before
Clearance.

- **No lug rows** (criterion 20): lug and slot sizes derive from t; nothing in the block says them,
  no caption, no readout.
- **No knob, no mark.** The lugs are on the lid's outline and the slots on the catch wall, so the
  canvas shows them as cut; no badge, hatch or tick is added for the catch itself (the part badges
  of section 6 are built, criterion 49).
- **Live preview and ghost.** A press regenerates in the same frame (one step, no drag). The ghost
  (section 2) **draws the lugs and the slots** **(Proposal)**: they are four small contours of the
  outline and its holes, unlike a slit field, and they show at a glance that the catch is on before
  placing.
- **Inner height knob** stays on the catch wall's top edge, midway between the right end of the
  hollow (or, with Catch on, of the right lug's slot, whichever is further right) and the edge's
  right end **(Proposal)**, so it never sits on a slot.

**Clamp texts** (the built `clamp_notice` forms; the sentence sits under the Catch row because the
press caused it, and names the field that moved, never a part or a cause):

- "Hollow width set to <n> mm, the most this hinge box allows." (both lugs need 2 t either side of
  the hollow, criterion 22)
- Back or Front: "Inner width set to <n> mm, the least this hinge box allows." Left or Right (slice
  3, the catch wall runs along the depth): "Inner depth set to <n> mm, the least this hinge box
  allows." (the catch wall too short for two lugs)
- A later edit that would undo the room (a wider hollow, a smaller size) clamps the same way, under
  the edited row. Catch is never switched off by a clamp (criterion 22).

## 13. Slice 3: Hinge side (criteria 25 to 29)

### 13.1 Row

A choice strip **"Hinge side"**, cells **Back, Left, Right, Front** (the spec's order; Back first,
the default), the **second row of Hinge**: Hinge, **Hinge side**, Opening angle, then the Band rows
**(Proposal)**. Hinge stays first (shipped position; it decides which rows follow); Hinge side
applies to both hinges and hides nothing, so it sits next to the other both-hinge choice and above
Opening angle, which stays directly above the Band rows its bound feeds. Four names of at most five
letters, so the built `ChoiceRow` keeps one row (its 2 x 2 wrap is for names over eight letters):
four cells of 61px filling 244px. One Tab stop, arrows move and select, Home and End; one step
**"Hinge box: Hinge side"**; every other value kept (criterion 25). Revision 3's "at the top of
Hinge" is replaced.

### 13.2 Ghost and layout

The page axes do not turn (criterion 25 terms): Inner width runs along x, depth along y. Layout
**(Proposal)**, the three rows of section 7 kept, `place_rows` centring on the origin, so a switch
keeps the object's centre where it was:

- **Row 1, the lid**, in the slice 1 reading for every side: the catch edge (lugs) at the left, the
  hinge edge at the right (Pin: pins and tail; Band: back leaf). Left and Right: the lid's length
  along x is the outer width (plus a + L for Pin), its height the depth.
- **Row 2 in number order (13.4)**: bottom, catch wall, hinge wall, the two cheek walls, seat frame.
  The **bottom never turns** (width along x, depth along y), so the Inner width knob stays on its
  right edge and the Inner depth knob on its back edge for every side. Walls lie outer face up, top
  edge up, as built.
- **Row 3 (Pin)**: the bearings, then the discs, in number order.
- The **Inner height knob** follows the catch wall (part 3) with the hollow (section 12).
- The **ghost** is drawn from the pending values through the same layout, so a Hinge side press in
  the pending block redraws it in the same frame; the live preview of a placed box likewise.

**What the maker sees** (from criterion 27): Back and Front give the same sheet of contours, and so
do Left and Right; the switch shows on the canvas only between Back/Front and Left/Right (the lid's
proportions, which walls carry hollow and pins), and otherwise only in the Parts names (13.4). No
hint explains it (no-hint rule); see 15.1.

### 13.3 Clamp texts

The built forms, the field named as moved; the leaves and the radius run across the hinge wall, so
the field that is raised follows the side:

- Back or Front: "Inner depth set to <n> mm, the least this hinge box allows." (Band, the lid too
  short for back leaf, band and free leaf; as built)
- Left or Right: "Inner width set to <n> mm, the least this hinge box allows." (the same rule; the
  lid's leaves run along x)
- Band, every side: "Hinge radius set to <n> mm, the least this hinge box allows." / "the most this
  hinge box allows." (the bound from the lid's length across the hinge)
- A Hinge side press that raises a size: the sentence under the Hinge side strip, naming that size.
- Opening angle and Thickness: unchanged (sections 5, 14).
- Unknown stored side (an older or newer file): the warning line "The Hinge side is not known here;
  Back is used." (the shipped `unknown_hinge` sentence's form, `curvyo-ui-core/src/instance_warnings.rs`).

### 13.4 Part names and numbers

Numbers by role (criterion 26), **names by position, in the shipped words** **(Proposal)**: no
"wall" is added, so a Back box keeps exactly the names it has today (Parts group, Detach and Attach
accessible names). The names come from the key and the side; stored keys do not change (which key
holds which role is the architect's).

| No. | Back | Front | Left | Right |
|---|---|---|---|---|
| 1, 2 | Lid, Bottom | Lid, Bottom | Lid, Bottom | Lid, Bottom |
| 3 catch wall | Front | Back | Right side | Left side |
| 4 hinge wall | Back | Front | Left side | Right side |
| 5, 6 cheeks | Left side, Right side | Left side, Right side | Front, Back | Front, Back |
| 7 | Seat frame | Seat frame | Seat frame | Seat frame |
| 8, 9 (Pin) | Left bearing, Right bearing | Left bearing, Right bearing | Front bearing, Back bearing | Front bearing, Back bearing |
| 10, 11 (Pin) | Left disc, Right disc | Left disc, Right disc | Front disc, Back disc | Front disc, Back disc |

With Lid seat off the following numbers move up (criterion 4). `part_name` in
`curvyo-ui-core/src/instance_view.rs` needs the side as well as the key.

## 14. Alignment across Box, Rounded box, Path box, Hinge box (criteria 30 to 33)

**One label.** The `thickness` row says **"Thickness"** in all four kinds: label, tooltip
"Thickness", the Value field's accessible name "<kind> thickness" ("Rounded box thickness", built
from the label), the clamp sentences. Sites: `material::group("Wall thickness")` in
`rounded_box/schema.rs` and `path_box/schema.rs`; with one label left, `material::thickness(label)`
and `group(label)` lose their argument (engineering rule: no parameter with one value). Labels that
name a part stay: End plate thickness, Front thickness, Lid thickness, Ring thickness, Inner base
thickness, Cover thickness. The warning "The box is at its smallest for 3 mm walls." stays (no
label in it).

**The automatic words.** A part thickness that follows the material says **", follows thickness"**
**(Proposal)**, e.g. tooltip "Rounded box lid thickness: 3 mm, follows thickness",
`aria-valuetext` "3 millimetres, follows thickness". It said "follows wall thickness", already wrong
on the Hinge box's Ring thickness. Sites: `curvyo-editor-wasm/src/session/generators/panel.rs`
(the `follows wall thickness` format) and `frontend/src/lib/generatedView.ts` (`automaticWords`).

**One set of size defaults for new objects:** Inner width 120, Inner depth 80, Inner height 50 mm,
Thickness 3, Kerf 0, Clearance 0 (where present), Gap 5, Finger hollow 16 x 8 mm (where present),
Joint size as each kind has it (keys unchanged). The Box's only change is Inner width **100 to 120**:
the pending block reads 120, the default ghost is 126 mm wide outside, the Library Generators "Box"
tile is drawn from that ghost. Stored boxes and saved presets keep their values (ADR 0080).

**Thickness range and track.** The row stays 0.1 to 50 mm with the track 0.1 to 12 mm in every kind;
each kind's own bound is a dependent clamp applied on release (no kind reports a thickness drag limit, as built; unchanged by this alignment). **One clamp wording,
the two `clamp_notice` forms, for every kind:**

| Kind | Row bound | Kind bound |
|---|---|---|
| Box | "Thickness set to 0.1 mm, the minimum." | "Thickness set to <n> mm, the most this box allows." (half the smallest inner size) |
| Rounded box | as Box | "Thickness set to <n> mm, the most this rounded box allows." (curved top: a sixth of the smaller inner size) |
| Path box | as Box | "Thickness set to <n> mm, the most this path box allows." (from the outline's area) |
| Hinge box | never shown (the kind bound is tighter) | "Thickness set to 1.5 mm, the least this hinge box allows." / "Thickness set to 6 mm, the most this hinge box allows." (or half the smallest inner size) |

The sentence sits under the Thickness row and names no cause; one sentence per edit.

## 15. Open points of revision 4

1. **Hinge side has two outcomes, not four (customer, through the lead).** By criterion 27, Front
   is Back turned and Left/Right is Back with width and depth swapped: the cut sheets of Back and
   Front are the same, and so are Left and Right, and Left equals Back after swapping Inner width
   and Inner depth. The row adds names, not a shape. A: four cells as drafted (default, the
   customer asked for a side in Frage 475 B); B: no Hinge side row, swapping the two sizes does it
   (recommended: no option without a second outcome); C: two cells. Default if unanswered: A.
2. **Criterion 28 (PO):** "use the depth" for Left and Right reads the wrong way: there the leaves,
   the radius bound and the Pin's tail run along x, so the raised field is **Inner width** (13.3).
3. **Part names (PO):** criterion 26's examples "Front wall", "Left wall" would rename shipped
   Parts names ("Left side" and so on) and are missing from criterion 33's table. Default: the
   shipped words, by position (13.4).
4. **"Lid seat frame" (PO):** criteria 15, 19 and 26 write it; the shipped shared label is "Lid
   seat", the part "Seat frame". Default: labels as shipped.
5. **The automatic words (PO):** criterion 33's table should list ", follows wall thickness" to
   ", follows thickness" on the Rounded box's and Path box's part thickness rows (section 14).
6. **Catch on a Pin lid (architect):** the lugs stand on the lid's free edge, where the Pin lid's
   front edge is flush with the front wall's face; the ghost and the knob rule in section 12 follow
   whatever hook or tab the ADR picks.

To go into `docs/design-system.md` (row "Hinge box block") when Done: Catch as the last Lid row,
Hinge side as the second Hinge row with four 61px cells, names by position; and in the generator
rows, "Thickness" for every kind and ", follows thickness".

## 16. Slice 4: In wall (criteria 34 to 41)

Written by the lead with the UX role merged (customer 2026-11-29 after PR #547, reference picture);
every choice **(Proposal)**, vetoable at the demo. No new component, token or row.

### 16.1 Row

| Group | Row | Element, default | Shown when |
|---|---|---|---|
| Hinge | Hinge | choice strip **Pin / Band / In wall**, default Pin; cells 80, 80, 84px filling 244px (the Slit pattern strip's widths) | always |
| | Hinge side, Opening angle | as sections 13.1 and 3; Opening angle 110 to 150 degrees for In wall, as Pin | always |
| | Hinge radius and the four slit rows | as section 3 | Band only (In wall hides them, as Pin) |

- **Label "In wall"**, not "Wall": in a group that also holds Hinge side (Back, Left, Right, Front)
  a bare "Wall" reads as a place; "In wall" says the hinge is part of the wall, the customer's words
  ("built directly into the side wall"). Seven letters, so the built `ChoiceRow` keeps one row.
- **Third, after Band**: no shipped cell moves (the rule of section 12 for Catch), and the cell order
  is not a ranking. Pin stays first while it is the default; if the demo makes In wall the default
  (criterion 41), the order is revisited with it.
- Switching to or from In wall: one step **"Hinge box: Hinge"**, every hidden value kept; Pin to In
  wall shows the same rows, so nothing appears or disappears in the block; Band to In wall removes
  the Band rows in the same frame (hidden, not disabled). A Band Opening angle outside 110 to 150 is
  clamped with section 5's Pin sentence: "Opening angle set to 150 degrees, the most this hinge box
  allows."
- **No row for the ear** (its size derives from Thickness), no caption, no hint text.

### 16.2 Ghost, live preview, layout

- The ghost and the live preview draw the **ears** on both cheek walls and the **cut-outs** at the
  lid's back corners: they are the outline, and they tell In wall from Pin at a glance (Pin: plain
  side walls and two bearings in the third row).
- **Layout** (section 7 and 13.2): row 1 the lid (hinge edge at the right, the cut-outs and pins
  there), row 2 bottom, catch wall, hinge wall, the two cheek walls (now taller by the ear: the ear
  stands about 10 mm above the wall top at 3 mm and reaches past the hinge-side end), seat frame;
  **row 3 the two discs** only. `place_rows` spaces by the outlines, so the ears never touch a
  neighbour.
- **Knobs** unchanged (section 6): the Inner height knob stays on the catch wall, away from the ears.
- **No mark**: no glue hatch on the walls (there is no bearing to glue); the disc's glue place is
  the pin inside the ear, which the outline already shows.

### 16.3 Part names and numbers

As section 13.4 with the bearings removed: **8, 9 the discs** ("Left disc", "Right disc" for Back
and Front; "Front disc", "Back disc" for Left and Right). With Lid seat off the discs are 7 and 8.
The Parts group lists nine rows (eight without the frame). Detach and Attach as section 9.

### 16.4 Clamp texts

None new. Opening angle, Thickness and Inner height use the Pin's sentences of section 5 ("Inner
height set to 16 mm, the least this hinge box allows." at 3 mm). An older build shows "The Hinge is
not known here; Pin is used." for a stored In wall box (section 13.3's form, as shipped).

### 16.5 Open points of revision 5

1. **The default hinge** (customer, at the demo, criterion 41): Pin stays the default until the
   customer says otherwise; no Frage, keeping it changes no accepted behaviour.
2. **Label** "In wall" against "Ear" or "Wall": vetoable at the demo; the id `wall` is file format
   and does not follow the label.

To go into `docs/design-system.md` (row "Hinge box block") when Done: the Hinge strip's third cell
"In wall" (80, 80, 84px), the In wall rows as Pin's, the discs as parts 8 and 9.
