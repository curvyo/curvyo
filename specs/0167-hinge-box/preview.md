# 0167 Hinge box: preview of the two hinges (Frage 481 HINGE-TYPE)

ux-engineer, 2026-11-29. A preview for the customer's decision, not UX notes: nothing here is built
or Ready, and **every dimension in it is (Proposal)**. It shows the two answers to Frage 481 on the
same box so they can be compared by eye.

Mockup: `/tmp/claude-1000/-home-marc-curvyo/10a500d5-50f8-4db7-97a4-b180a9add59e/scratchpad/hinge-preview.html`
(static, light theme, inline SVG, no scripts, tokens of `docs/design-system.md`; the lead moves it to
`docs/design-drafts/` if it is kept). Built by `hinge_preview_build.py` in the same folder; the
figures quoted in the page are computed from the drawn geometry, not typed.

## What the page shows

The same box twice: 120 x 80 x 60 mm inside, 3 mm plywood (outer 126 x 86 x 66 mm), finger width
6 mm, the lid seat frame of criterion 15 built in (ring 6 mm wide, top flush with the walls), finger
hollow 20 x 10 mm in the front wall, lid opening to 120 degrees. Per variant:

1. Side view closed and side view open at 120 degrees (to scale, the closed position dashed), and
   the opened box from the front right.
2. The flat cut layout with numbered parts, the hinge features in the accent colour, glued areas
   hatched, and a parts list.
3. Assembly steps, what speaks for and against it.

A table at the end sets the two side by side.

## Variant B, living-hinge band (ADR 0106 decisions 2 and 3)

- Lid 126 x 86 mm, one plate: fixed back leaf 21 mm (`t + 2t + j + 2t`), slit band 22 mm
  (`theta * (r + t/2)`, r = 9 mm), free leaf 43 mm. Offset slit pattern at 2 mm pitch: 10 lines, 35
  slits, 1.1 m of slit.
- The back leaf sits on the back wall's fingers (back wall 66 mm high) and on one tab of each side
  wall. The seat frame has no tabs into the back wall.
- Seven plates. Cut length 4.9 m. Open: 119 mm high, nothing behind the box. The fixed leaf and the
  curled band stay over the box: 108 x 44 mm of the frame's 108 x 68 mm opening is free.
- No hard stop: the band's length sets the angle. Whether the lid stays open and how long the band
  lives is the test cut of criterion 14.

## Variant P, pin pivot (the customer's description)

Read as: a ring on each side wall, a pin on each side of the lid, and a round disc with a slot glued
onto the pin so that a round part turns in the ring.

- Lid a plain plate 126 x 95.4 mm with a 3 x 4 mm pin on each side. The axis lies 4 mm behind the
  back outer face at the lid's mid-thickness, so the lid's back edge swings outside the box and
  clear of the seat frame.
- **Stop:** the lid's tail behind the axis (5.4 mm) meets the back wall's outer face at 120
  degrees. Tail length follows the angle, `(a - t/2 * sin(theta)) / -cos(theta)` with a = 4 mm;
  usable from about 110 to 180 degrees. The closed lid overhangs the back by 9.4 mm.
- Ring plate (2): ring of 17 mm outer diameter with a 9.4 mm hole, drawn out into a lobe that is
  glued onto the side wall's outer face. Slotted disc (2): 9 mm, slot 3 x 4 mm. The box itself is a
  plain finger-jointed box with the frame.
- Seven plates and four small parts. Cut length 4.0 m. Open: 142 mm high, the lid leans 50 mm
  behind the box. The whole frame opening (108 x 68 mm) is free. The rings stand 3 mm out on each
  side and 7 mm above the lid.

## Open points behind the drawing

1. **Ring glued on or part of the side wall (architect, customer at the demo).** Drawn glued on, as
   Frage 481 B words it: the side walls stay plain Box plates and the lid locates the rings during
   assembly. Cut as one piece with the side wall it needs no glue for the ring, but the lid then
   has to be narrowed between the two ears. Default: glued on.
2. **A bare pin in a round hole** turns too (a 3 x 4 mm pin in a 5.3 mm hole) and saves the two
   discs; it wears faster and rattles. Default: with the disc, as the customer described it.
3. **Back overhang in P.** The fixed stop needs the axis behind the back wall, hence the 9.4 mm
   overhang. Without a stop the axis could sit over the back wall and the lid would end flush, but
   then nothing holds the open lid and it levers on the pins.
4. **Seat frame as "the stop".** In both variants the frame only carries the closed lid (criterion
   15); it does not limit the opening. In B nothing limits it, in P the tail does.
5. **Fields this implies** (direction only, no UX notes yet): B keeps the Hinge group of
   `ux-notes.md` section 3 plus Opening angle. P would replace the slit rows by Opening angle, Pin
   width and Ring diameter (automatic from the thickness), and its layout gains the four small
   parts; `ux-notes.md` is revised after Frage 481 is answered.
