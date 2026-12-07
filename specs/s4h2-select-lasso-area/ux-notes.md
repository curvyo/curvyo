# s4h2 Select lasso as a closed area: UX notes

ux-engineer, 2026-12-07. Revision 1, written against `specification.md` (Ready, slice 1, criteria
1 to 19, Frage n412 A).

Read with: `specs/0175-editing-basics/ux-notes.md` section 5 (the Node lasso; reused, not
restyled), `docs/design-system.md` rows "Node lasso", "Node marquee", "Marquee/lasso stroke
weight", "Lasso line dash pattern", "Marquee/lasso modifier-state legend", "Modifier badge",
token `--hover-box`, conventions "Marquee and lasso cursors", "No operating tips by default".
Built code read: `frontend/src/lib/nudgeText.ts`.

Rules applied: one look for one gesture in both tools, no new token, no new colour, no animation,
no notice after a success. Every choice not fixed by a criterion is **(Proposal)**.

## 1. Where these notes differ from the criteria

None. Criterion 6 is made exact in section 5 (which count each sentence names).

## 2. Look during the drag (criteria 2 to 5)

The `MarqueeOverlay::NodeLasso` overlay, reused as it is: line 1.5 px, dashed 4 on / 3 off,
`--marquee-contain`; closing side from the pointer to the press in the same look; even-odd fill
`--marquee-contain-fill` (12 %); points at 2 screen px spacing at least; drawn above artwork and
selection boxes, under the legend. Nothing green.

| Part | Select tool |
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

Single-pointer and keyboard alternatives: box marquee, Ctrl+A, Tab (WCAG 2.5.1). Contrast is the
node lasso's (3.2:1 on the canvas).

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

`--marquee-touch` and `--marquee-touch-fill` **stay**: the marquee's touch mode still uses them.
Only their lasso use ends. Rows of `docs/design-system.md` to change in the build PR:

1. `--marquee-touch`: drop "and the lasso line".
2. `--marquee-contain`: add "and both lassos (Select and Node)".
3. `--hover-box`: add "also the Select lasso's pre-selection box".
4. "Lasso line dash pattern": the reason names both lassos (dash tells lasso from box, colour is shared).
5. "Marquee/lasso modifier-state legend": the Select lasso texts `5 objects · Replace` and the Select bar for its flip.
6. "Node lasso": "not the Select tool's touch line" becomes "the look of the Select lasso"; the Linux line is shared.
7. New row "Select lasso" beside "Node lasso" (sections 2 to 6 here).
8. "Linked clone marks", row "Collision with the rest": "Marquee and lasso (green, red)" becomes "Marquee (green or red), lasso (red)".
9. Shortcut table: new row "Select objects by lasso: Alt+drag (Select tool); Shift adds, Ctrl removes".

`0014` UX "Lasso line styling" and the legend text `Touch (line) · +Add` are superseded by this
spec (markers per the spec's Amends table); its cursor section stays valid.

## 9. Questions

None for the customer.
