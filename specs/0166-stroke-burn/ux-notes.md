# 0166 Stroke burn: UX notes

ux-engineer, 2026-11-28. Written from `specification.md` (draft 2026-11-28, criteria 1 to 22, Answers 464 A, 465 B, 466 A, 467 B, 468 A, 469 A, "Also in this PR"), `docs/ui-elements.md` (§0 shared rules, §6 toggle button, §7 segmented control, §13 canvas symbol pill, §15 tooltip, §16 notice, §17 panel row), `docs/design-system.md` ("Interaction conventions": no verbose surface, hidden not disabled, no popups in the panel, no success notice; "Properties panel: Layers tab" for the inherited look) and the built notes `specs/0139-laser-cut-path-options/ux-notes.md` (unfolded row, item part, Direction pill, Automatic start, undo names), `specs/0101-laser-operations/ux-notes.md` 13 (canvas look, two colours), `specs/0029-laser-job-preview-and-output/ux-notes.md` 4 and 6.4 (Toolpath, Checks), `specs/0123` (a leaf an Image operation cannot burn takes the muted look). Code read: `OperationBody.tsx`, `OperationOptionsPart.tsx`, `OperationTabsPart.tsx`, `OperationPathPart.tsx`, `CloneBlock.tsx` (`OverrideRow`), `ui/toggle-group.tsx`, `OperationGlyphs.tsx`, `session/operations/look.rs`, `curvyo-render-core/src/operation_symbol.rs`.

Customer rules applied: shared components only, every button with a symbol, two canvas colours (red `--cut`, pale-orange `--engrave-hatch`) plus ink, no invented colour, labels name controls and states, no result counts or chatter on the surface (tooltips may explain), hidden not disabled in the panel. Items marked (Proposal) are vetoable at the demo; section 14 lists them as B1 to B12.

Terminology as `0139`: "unfolded row", "lower part", "item part", "ink" (`--toolbar-icon`). "Burnt outlines" are the outlines an item burns by its Burns value (the path's, the stroke's, or both). "Default look" is the new segment state of section 2.3.

## 0. What is reused

| Part | Reused from | Change |
|---|---|---|
| Segmented control | `ui/toggle-group.tsx` `ToggleGroup` (`ui-elements.md` §7, `SEGMENT_STRIP`, `SEGMENT_ITEM`) | items show glyph and visible label; one new item state, the Default look (2.3) |
| Lower part | `OperationOptionsPart.tsx`, `lowerPart()` | Burns is its first row on every kind but Image, so every such row now has a lower part |
| Override pill | `OverrideRow` (`CloneBlock.tsx`, `0057`, `0139` 3.2) | row "Burns" in the item part |
| Item part | `OperationItemPart` (`OperationTabsPart.tsx`) | now on every kind but Image, with Burns first; Cut rows keep Tabs, Path options, Start, Direction below it |
| Reset button | `IconButton` 28 px plain, the "Operation's width" pattern of `0139` | "Automatic burn" (`WandSparkles`, the Automatic start symbol) |
| Muted look | `KindLook::muted` (Output off, `0101` 13.2; Image cannot burn, `0123`) | an item with nothing to burn in its operation (7.1) |
| Checks | `OutputChecks.tsx` (`0029` 6.4) | two warn lines (section 8) |
| Pill | `operation_symbol.rs` `PILL_SIDE_PADDING_PX` | 6 to 10 px (section 13) |

## 1. Principle

Burns answers one question per operation: "what of this item does the laser follow?". It sits first in the operation's own settings, because tabs, leads, start and hatch all act on what it picks. The untouched state is visible as such: the value each item gets on its own is marked, not pressed, so the maker can tell "I chose Stroke" from "Stroke because it is a width-profile path". The Operations view and the Toolpath then show only what burns; the normal drawing view never changes.

## 2. Burns on the operation row (criteria 4, 6)

### 2.1 Where

- In the lower part of the unfolded row, directly under the hairline, **before** every other lower-part row (the Engrave fill toggles and Scan angle, Overscanning, Z offset, Tabs, Path options). (Proposal B1.)
- On Cut, Cut-out, Score, Engrave and Engrave + Outline. **Absent** on Image, Unknown and damaged rows (hidden, not disabled). Shown whether or not the operation holds an item with a stroke (the operation default is set before items arrive).

### 2.2 Anatomy

- Line 1: the label **"Burns"**, 12 px `--panel-muted-fg`, 24 px row (the built Direction layout of `0139`: a muted label over the strip, because a 60 px label column leaves no room for three labelled segments).
- Line 2, 28 px (36 coarse): the strip, 196 px, then 4 px, then a 28 px slot for the Automatic button (2.4). The strip keeps its 196 px whether the button shows or not, so nothing moves.
- Strip: `ToggleGroup`, panel look, three items of 64 px, 1 px apart: **Path**, **Stroke**, **Both**, each a 16 px glyph and the word, 4 px gap, centred, 12 px text (the 0139 segment pills' size; 14 px does not fit "Stroke" with its glyph in 64 px). `ToggleGroup` today draws `icon` only; the implementer passes the label as a visible part of the item (a `text` field on `ToggleOption`) and keeps `label` as the accessible name.
- Glyphs (new, in `OperationGlyphs.tsx`, 16 px, 1.5 px, `currentColor`, ink; not red, the strip is not a kind) all on one S-curve from (2, 12) to (14, 4) (Proposal B2):
  - **Path:** the S-curve as one line.
  - **Stroke:** the closed outline of a 4 px band along the same curve (two parallel curves joined by round caps), no centre line.
  - **Both:** the band outline and the centre line inside it.
- Tooltips (left, `ui-elements.md` §15): line 1 the name; line 2 (muted) only on a segment in the Default look: "Default". Tooltip of the strip itself: none (the segments carry it).

### 2.3 Unset: the Default look (criterion 4, Frage 465 B)

The operation's Burns is unset by default. Unset, no segment is pressed; instead every value that some item of the operation burns by the built-in default is drawn in the **Default look** (Proposal B3, Frage 480):

- transparent ground, glyph and label in ink, a 1 px **dotted** inset ring in `--toolbar-icon-active-bg` (3.2:1 on the panel ground). A dotted ring is the app's existing "inherited, not own" mark (Layers tab, inherited Hidden and Lock).
- Which segments: Path when the operation holds an item without a width profile, Stroke when it holds a width-profile path; both marked when it holds both kinds; Path alone when it holds no item.
- Hover on a Default-look segment: the hover ground of `ui-elements.md` "States", ring kept.
- A press on any segment sets the operation's value: that segment takes the Pressed look, the Default marks go.
- The same look is used in the item part for the value an item inherits (3.2). Nowhere else.

### 2.4 Back to unset

- While the operation's Burns is set, the slot after the strip holds a 28 px plain `IconButton` with `WandSparkles`, name and tooltip **"Automatic burn"**, tooltip line 2 "Stroke for width-profile paths, Path for the rest" (a tooltip may explain, Frage 458 A). A press returns the operation to unset: one step "Edit settings". While unset the slot is empty.
- Same act and symbol as 0139's "Automatic start": return to what the app picks.

## 3. The item part (criteria 5, 9, Frage 464 A)

### 3.1 Where and when

- In the unfolded body of every kind but Image, after the lower part, under a hairline, while the canvas selection holds an item that runs in this operation (the 0139 rule). For Score, Engrave and Engrave + Outline the item part is new and holds only the Burns rows; Cut and Cut-out keep Tabs, Path options, Start and Direction under them.
- The Burns rows show only while a selected item in this operation has a stroke (spec "Words"). An item without one always burns its Path (criterion 9), so an own value would mean nothing (hidden, not disabled; Proposal B4).
- `role="group"` "Selected items in <operation name>", as built.

### 3.2 Rows (first in the item part, before Tabs)

1. **`OverrideRow` "Burns"**: "Operation's" | "Own" (228 px). Mixed own and inherited items: none pressed, sr-only "Mixed" (the `0057` rule).
2. **The strip** of 2.2, 196 px, no Automatic slot (the pill is the way back):
   - **Operation's:** the value each selected item gets (the operation's value, or its built-in default) in the Default look; two marked when the selected items differ.
   - **Own:** the own value in the Pressed look. Selected items with different own values: a radio group presses one at most, so none is pressed and the values present show the Default look (Proposal B5).
   - A press on a segment while Operation's: the selected items get that own value, one step **"Own burn"**. A press while Own: one step "Edit settings" (as own path options).
   - "Own" in the pill copies each item's current effective value (output unchanged), step **"Own burn"**. "Operation's" drops the own values, step **"Back to the operation's"**.
3. Cut, Cut-out: Tabs, Path options, Start and Direction follow the **burnt outlines** (Proposal B6): a 30 mm open line with Stroke is a closed loop, so it gets Path options and a Start row and loses Direction; Both shows the Start row for the closed loops and Direction for the open centre line. Tab handles and start markers sit on the burnt loops (criterion 12). No other change to those rows.

### 3.3 Which items carry an own Burns (spec UX item 7)

No row marker (Proposal B7). The spec points to "a marker on the row as the own tabs", but the built `0139` has none; the Operations view already shows a different outline for an item whose own value differs, and the item part shows Own when it is selected.

## 4. Operations view (criteria 9, 17; two colours and ink only)

The view draws the **burnt outlines** in the kind's look of `0101` 13.2, and nothing else of the item:

| Kind | Path | Stroke | Both |
|---|---|---|---|
| Cut | 1 px solid `--cut` on the path's outlines (an open path: its centre line) | the same line on each loop of the stroke outline (outer and holes) | both sets, same look |
| Cut-out | the dashed 2 px line on the outer contour | the outer contour of the stroke's area (spec issue 1) | as Stroke (spec issue 1) |
| Score | ink dots on the path | ink dots on the stroke loops | both |
| Engrave | `--engrave-hatch` at 45 degrees in the path's closed areas | `--engrave-hatch` at **135 degrees** in the stroke's band (nothing in a ring's hole) | both hatches: where they overlap they cross, so the area burnt twice (Frage 467 B) reads as a cross-hatch (Proposal B8) |
| Engrave + Outline | hatch plus 1 px ink on the path outlines | 135-degree hatch plus ink on the stroke loops | both hatches, ink on both loop sets |

- **Width-profile path:** never the fill-plus-outline pair of `push_width_expanded` here. Default (Stroke): only its tapered outline in red; Path: only its centre line; Both: outline and centre line. Its fill is hatched only on an Engrave kind with Path or Both.
- **Nothing to burn** (Frage 469 A: an item with no stroke whose value, own or the operation's, is Stroke): that operation draws it in the **muted look** (1 px dashed `--lane-line` outline, no hatch, the Not assigned look), and its symbol in the pill in `--panel-muted-fg`, as a leaf an Image operation cannot burn (`0123`). Another operation that does burn it draws its own look on top (list order, `0101` 13.2). With Both such an item draws its Path, nothing muted.
- Tab gaps and bars, leads, overcut and start chevrons of `0139` 6.1 sit on the burnt loops.
- Dashes (Frage 468 A): with Stroke the pieces are drawn as they burn, each closed.
- Budget: the stroke outline comes from the architect's cache (criterion 22); the view adds no geometry work per frame of its own.

## 5. Toolpath view (criteria 12, 15, 17)

Nothing new to draw: the view draws the job's moves (`0029` 4). Confirmed looks: each stroke loop is a burn piece with its own arrowhead at its start (a 2 mm stroked rectangle with Stroke shows two, the inner loop first); a Both rectangle three; the band hatch and, with Both, the second hatch are hatch moves in the kind look; tabs, leads and overcut on stroke loops as `0139` 6.3; the numbered ring stays at the run's start. No handle, marker or Default look.

## 6. Normal view

The drawing's own style, never changed by Burns (criterion 18). A selected item's tab handles and start markers sit on its burnt loops (3.2 row 3).

## 7. States

### 7.1 Empty, mixed, damaged, large

- **Operation without items:** the strip shows Path in the Default look (2.3).
- **Mixed selection** (items with and without stroke, in this and other operations): the item part speaks for the stroked items in this operation; Burns rows absent when none is stroked.
- **Clone, group, placed page:** the item part speaks for the selected level, as `0139`; a leaf shows the level's value (criterion 5).
- **Locked items:** editable (Burns is output, not geometry, as `0139` C10).
- **Damaged** `burn` key: the row's damaged state of `0028`; lower part and item part absent.
- **Large:** 200 stroked items with Stroke redraw within the criterion 22 budget; the strip and item part do no per-item work beyond the session's answer.

## 8. Checks lines (criteria 9, Frage 468 A)

Warn lines (`TriangleAlert`, ink), the leading count with its noun a text button that selects the items (`0029` 6.4); at most 70 characters; only for items in an operation with Output on:

| Text | When |
|---|---|
| "3 items have no stroke and burn nothing." / "1 item has no stroke and burns nothing." | an item with no stroke has Stroke (own or the operation's) in some operation (spec issue 3 on the wording) |
| "3 items have dash pieces under 1 mm that may fall out." / "1 item has dash pieces under 1 mm that may fall out." | a dashed stroke burnt with Stroke or Both in a Cut or Cut-out leaves a closed piece under 1 mm (Proposal B9: not on Score or Engrave, which cut nothing out) |

No notice after a press, no line saying what Burns changed (no success notice, no result counts).

## 9. Keyboard and focus

| Action | Route |
|---|---|
| Strip (operation and item part) | one Tab stop; arrows move and set, Home and End; Space and Enter set the focused item. Unset (no item pressed): Tab lands on the first Default-look item, nothing changes until an arrow, Space or Enter; each change is one step |
| Automatic burn | Tab stop after the strip; Enter and Space. It disappears on press: focus moves to the strip's first Default-look item (the "control that disappears hands focus to the control before it" rule) |
| Burns pill | one Tab stop before the strip; arrows set (as built `OverrideRow`) |
| Escape | in the body: back to the row (`0111` 8) |
| Mouse press | the focus returns to the row (`onReturnFocus`), as every body control |

Tab order in the body: upper part, lower part (Burns strip, Automatic burn, then the existing rows), item part (Burns pill, Burns strip, then Tabs and the rest).

## 10. Undo steps

| Act | Step |
|---|---|
| Operation strip press, arrow change, Automatic burn | "Edit settings" |
| Item part: "Own" in the pill, or a strip press while Operation's | "Own burn" |
| Item part: "Operation's" in the pill | "Back to the operation's" |
| Item part: strip press while Own | "Edit settings" |

No step for focus, hover or unfolding.

## 11. Accessible names

| Element | Name | State or description |
|---|---|---|
| Operation strip | radiogroup "Burns"; radios "Path", "Stroke", "Both" | `aria-checked`; a Default-look radio described "Default" (sr-only, `aria-describedby`) |
| Automatic burn | "Automatic burn" | |
| Item pill | radiogroup "Burns"; radios "Operation's", "Own" | mixed: "Mixed" |
| Item strip | radiogroup "Own burn"; radios "Path", "Stroke", "Both" | as the operation strip |

## 12. Texts

Visible: "Burns", "Path", "Stroke", "Both", "Operation's", "Own", the two warn lines of section 8. Tooltips: "Path", "Stroke", "Both", line 2 "Default"; "Automatic burn" with line 2 "Stroke for width-profile paths, Path for the rest". Nothing else on the surface.

## 13. Operation pill (Also in this PR)

- `PILL_SIDE_PADDING_PX` 6 to **10 px** (4 px more left and right than `0165`); height 22 px, 3 px above and below, cells, gaps and centring unchanged. Width `20 + 16n + 4(n − 1)` px (one symbol 36 px, two 56 px).
- Unchanged: anchors, the 4 px handle clearance (computed with the new width), collision skip, the 500 cap, the × and armed cell of `0165` (cells move 4 px inward, hit areas follow the cells).
- `ui-elements.md` §13 changes its "6 px left and right" and the width formula in the same PR.

## 14. Decisions for veto (Proposal)

- **B1** Burns is the first row of the lower part.
- **B2** Three own glyphs on one S-curve: line, band outline, band outline with centre line.
- **B3** The unset state marks the default value(s) with a dotted ring (Default look) instead of a fourth segment (Frage 480).
- **B4** The item part's Burns rows only for stroked items.
- **B5** Mixed own values in the item strip: none pressed, the present values in the Default look.
- **B6** Tabs, Path options, Start and Direction rows and handles follow the burnt outlines.
- **B7** No row marker for items with an own Burns.
- **B8** The stroke's hatch is drawn at 135 degrees, so Both's twice-burnt overlap reads as a cross.
- **B9** The dash warn line on Cut and Cut-out only.
- **B10** "Automatic burn" with `WandSparkles` returns the operation to unset.
- **B11** 12 px segment labels (14 px does not fit), as the 0139 pills.
- **B12** The muted look for an item that burns nothing in a Stroke operation, the `0123` precedent.

## 15. Design-system rows to add at acceptance

`ui-elements.md` §7: the Default look of a segment (dotted inset ring in `--toolbar-icon-active-bg`) and segments with glyph and label; §13: the pill's 10 px side padding. `design-system.md`: "Laser burns (`0166`)" beside "Laser tabs" and "Laser path options" (strip, Automatic burn, item rows, 135-degree stroke hatch). No new token, no new colour.

## 16. Spec issues (for the product owner; the spec is not touched here)

1. **Cut-out and stroke loops.** The kind table says Cut-out cuts "every closed loop of the stroke outline", but a Cut-out runs only the outer contour of the union of the item's leaves (`0101` criterion 23). Proposal: Cut-out with Stroke cuts the outer contour of the stroke's area; with Both the outer contour of the union of path area and stroke area (for a centred stroke the same as Stroke); add a Cut-out case to criterion 7.
2. **No criterion for the dash warn line** (Frage 468 A). Proposal: a criterion 9b with the texts of section 8, Cut and Cut-out only, and one test.
3. **Criterion 9 wording** "... burn nothing in Stroke operations." misses an item whose **own** Burns is Stroke in a Path operation. Proposal: "<n> items have no stroke and burn nothing." (singular "1 item has no stroke and burns nothing.").
4. **UX list item 7** points to an own-tabs row marker that does not exist. Proposal: drop it (B7).
5. **Item part on Score and Engrave kinds** is new (today Cut and Cut-out only); criterion 5 implies it. Proposal: name it in "What changes in the demo".
6. **Burnt outlines and the 0139 rows** (B6) are not stated: an open line with Stroke gains Start and loses Direction. Proposal: one sentence under criterion 12.

## Links

Spec: `specs/0166-stroke-burn/specification.md`. ADRs: `specs/0166-stroke-burn/adrs.md` (architect). Built notes: `specs/0139-laser-cut-path-options/ux-notes.md`, `specs/0101-laser-operations/ux-notes.md`, `specs/0029-laser-job-preview-and-output/ux-notes.md`, `specs/0165-laser-page-polish/specification.md`. Rules: `docs/ui-elements.md`, `docs/design-system.md`.
