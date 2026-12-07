# s4h2 Select lasso as a closed area: UX notes

ux-engineer, 2026-12-07. Revision 1, written against `specification.md` (Ready, slice 1, criteria
1 to 19, Frage n412 A). Revision 2 (same day, the customer's amendment after trying both lassos,
criteria 2 to 5, 11, 20 to 24): the Select lasso is **green**, both lassos fill their **envelope**
with no gap, the dashed line still shows the whole drawn path. Sections 1, 2, 5 and 8 changed.

Read with: `specs/0175-editing-basics/ux-notes.md` section 5 (the Node lasso; reused, not
restyled), `docs/design-system.md` rows "Node lasso", "Node marquee", "Marquee/lasso stroke
weight", "Lasso line dash pattern", "Marquee/lasso modifier-state legend", "Modifier badge",
token `--hover-box`, conventions "Marquee and lasso cursors", "No operating tips by default".
Built code read: `frontend/src/lib/nudgeText.ts`.

Rules applied: one shape for one gesture in both tools, the colour says the rule (green takes what
it touches, red only what is inside, as the marquee), no new token, no new colour, no animation, no
notice after a success. Every choice not fixed by a criterion is **(Proposal)**.

## 1. Where these notes differ from the criteria

None. Criterion 6 is made exact in section 5 (which count each sentence names).

Criterion 4 names a "legend dot": the legend has **no** colour dot (row "Marquee/lasso
modifier-state legend": text on `--toolbar-bg`, built as a text readout, as the marquee's and the
Node lasso's). **(Proposal)** none is added: the line and fill next to the pointer already carry
the colour, and a dot would be a new element in the marquee and both lassos. If the customer means
the line, it is green (section 2).

## 2. Look during the drag (criteria 2 to 5)

The `MarqueeOverlay::AreaLasso` overlay of the Node lasso, reused with the colour as its one
parameter (Amended 2026-12-07):

| Part | Select tool | Node tool (unchanged colour) |
|---|---|---|
| Line | the **whole drawn path**, every loop and crossing of it (not only the outer contour), 1.5 px, dashed 4 on / 3 off, `--marquee-touch` (`#1C9347`) | same, `--marquee-contain` (`#E5484D`) |
| Closing side | pointer back to the press, same look | same |
| Fill | the **envelope** (every region the closed path separates from the outside, holes of overlapping, spiralling or self-crossing loops included), `--marquee-touch-fill` (12 %), painted **once**: no gap, and no darker patch where loops overlap | same, `--marquee-contain-fill` (12 %) |
| Red / green | nothing red | nothing green |

Points at 2 screen px spacing at least; drawn above artwork and selection boxes, under the legend.
The line shows every loop so the hand sees what it drew; the fill shows exactly what selects.

| Part | Select tool (unchanged by Revision 2, blue) |
|---|---|
| Pre-selection mark | on every object the rule hits at the current pointer: the Select tool's **hover box** (its oriented box, 1 px solid `--hover-box`, 65 %, white casing), the "ring" of an object. A group, clip group or text gets one box (the object, never a leaf). Drawn under the lasso line, above artwork; live per frame |
| Already selected | keeps its dashed selection box and gets the hover box too, as a selected node keeps its glyph and gets the ring |
| Plain pointer hover | not drawn during the drag (only the rule's boxes show) |
| Large object | a crossed large object shows its whole box, clipped at the canvas; a background the loop lies inside shows **no** box, so the container rule is visible before the release |
| Hidden, locked | no box, not counted |

Rings and count are what the rule hits, whatever the modifier (as the Node lasso): with Ctrl the
boxes show the objects the release removes if they are selected.

## 3. Legend and badge (criterion 4)

Row "Marquee/lasso modifier-state legend", text by the pointer, tabular figures, `aria-hidden`:
`5 objects · Replace`, `5 objects · +Add`, `5 objects · −Remove` (U+2212); `1 object`,
`0 objects`. Placement as the marquee: flips at the **Select bar** (4 px clear) and at the canvas
edges, never into the last 14 px. Shift and Ctrl change word and badge live; Ctrl shows the minus
badge by the cursor, also with Alt held, before the press and during the drag. Shift: no badge.

## 4. Cursor (criterion 1)

The existing lasso cursor (arrow with dashed squiggle, white halo, hotspot at the tip, `crosshair`
fallback): while Alt is held with no button down **anywhere over the canvas**, also over an object,
a handle or a locked object (an Alt press there is a lasso, `0014` 17; this differs on purpose from
the Node tool, where Alt over a node does nothing), and from the press to the release even if Alt
is let go. Unchanged from today.

## 5. After the release; screen reader (criteria 6, 15 to 18)

Line, fill, boxes and legend go in the release frame; the selection boxes and the Layers rows show
the result. No notice, also for 0 objects. Polite `role="status"` of the canvas (the Ctrl+A
precedent, `selectedAnnouncement` in `nudgeText.ts`), **(Proposal)** for the counts:

| Result | Sentence |
|---|---|
| Plain or Shift, selection not empty afterwards | `Selected 5 objects.` / `Selected 1 object.` (the count of the whole selection afterwards) |
| Plain, nothing hit | `Selection cleared.` |
| Ctrl, k objects left the selection (k ≥ 1) | `Removed 3 objects from the selection.` / `Removed 1 object from the selection.` |
| Shift or Ctrl with no change, Escape, a click under 3 px | nothing |

Single-pointer and keyboard alternatives: box marquee, Ctrl+A, Tab (WCAG 2.5.1).

**Contrast (Revision 2, computed, WCAG relative luminance; colour-vision distance as CIELAB ΔE
after Machado 2009 simulation).** The green line equals the red one in contrast, so the amendment
costs nothing:

| Pair | Select (green) | Node (red) |
|---|---|---|
| Line on `--canvas-bg` / on white / inside its own 12 % fill | 3.2 / 3.95 / 2.8 :1 | 3.2 / 3.9 / 2.8 :1 |
| Blue hover box or ring (`--hover-box`, white casing) on the 12 % fill | 1.9:1 to the fill (as the Node lasso today) | 1.9:1 |
| Line hue against the blue box or ring, ΔE: normal / protan / deutan / tritan | 97 / 84 / 77 / 21 | 97 / 67 / 87 / 119 |

Green and blue stay apart for normal, protan and deutan vision (ΔE 77 or more). For tritan vision
they come closer (ΔE 21, still a visible difference), and they never rely on colour alone: the
lasso line is **dashed** and freehand, the hover box is a **solid** 1 px box with a white casing
around one object (the ring a 18 px circle on a node), and the box sits under the line. The 12 %
green fill shifts the canvas by 1.14:1 (the red fill the same), so the blue boxes inside it read
about as on the bare canvas (1.9:1 against 2.2:1).
Red against green is never on screen together (one tool, one lasso).

## 6. Select tool rail tooltip

Muted line (`SELECT_KEYS_TOOLTIP`) becomes "Arrows nudge 1 mm, Shift 10 mm. Ctrl+A selects all.
Alt+drag: lasso." On **Linux only** a third muted line, the Node tool's built string "Your window
manager may take Alt+drag; change it in its settings." (one shared constant for both tools, chosen
by `navigator.platform` as `nodeToolMutedLines`). It names keys, not a tip.

## 7. Keys and the conflict check

| Key | Checked against | Result |
|---|---|---|
| Alt at the press | lone-Alt `preventDefault` already covers the Select tool; Alt after a move press is `0060` snapping inversion and the cloning drag's Move badge (decided at the press, so never a lasso) | no change |
| Shift, Ctrl during the lasso | marquee and Node lasso combine keys | same meaning |
| Escape | cascade step "cancel a drag" | restores the selection (criterion 18) |
| Alt+Arrow (`0140` framing), Alt+Left/Right (Layers list) | no drag involved | no clash |
| Linux window managers taking Alt+drag | section 6; the box marquee stays | as the Node tool |

No new key, no conflict.

## 8. `--marquee-touch` and the design system (list only; edit when built)

Revision 2: `--marquee-touch` and `--marquee-touch-fill` **keep** their lasso use (the Select
lasso is green); `--marquee-contain` covers only the Node lasso. `docs/design-system.md` was edited
for Revision 1 (commit `f5d6d13c2`, red); the rows to change back or on in the build PR:

1. `--marquee-touch`: "The Select lasso no longer uses it (`s4h2`: both lassos are red)" becomes "and
   the Select lasso (`s4h2`): line, closing side and envelope fill".
2. `--marquee-touch-fill`: add "and the Select lasso's envelope fill".
3. `--marquee-contain`: "and both lassos (Select and Node, `s4h2`)" becomes "and the Node lasso
   (`0175`)".
4. `--hover-box`: stays as written (pre-selection box of the Select lasso; blue, unchanged).
5. "Lasso line dash pattern": the reason becomes "the dash tells lasso from box; the colour tells the
   rule as on the marquee (green: the Select lasso takes what it touches, red: the Node lasso only
   what is inside)".
6. "Marquee/lasso modifier-state legend": stays as written (no colour dot, section 1).
7. "Node lasso": "the look of the Select lasso" becomes "the shape of the Select lasso, in red";
   "its even-odd interior" becomes "its envelope (holes of overlapping loops included, filled
   once, no gap); the line shows the whole drawn path".
8. "Select lasso": **Look** becomes "the Node lasso's overlay in green: 1.5px dashed 4 / 3
   `--marquee-touch`, closing side in the same look, the whole drawn path; envelope fill
   `--marquee-touch-fill`, nothing red"; **Rule** becomes "an outline point in the envelope
   (0.001 mm)"; the rest stays.
9. "Linked clone marks", row "Collision with the rest": "lasso (red)" becomes "lasso (green in the
   Select tool, red in the Node tool)".
10. Shortcut row "Select objects by lasso": "the closed red area" becomes "the closed green area".

`0014` UX "Lasso line styling" is superseded for the shape (closed, filled, rings); its green stays.
The legend text `Touch (line) · +Add` is superseded by `5 objects · +Add`; its cursor section stays
valid.

## 9. Questions

None for the customer.
