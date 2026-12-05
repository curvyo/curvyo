# 0160 Embroidery, slice 1 (MVP): UX notes

Revised 2026-11-28 by `docs/design-drafts/2026-11-machine-families/ux-unify.md` (one output page for all four families): the page is the active hoop's sewing field, the hoop frame drawn around it on the pasteboard and Set hoop resizing about the centre (supersedes 3 "Page", M5); the machine fields (Speed, Max stitch, Output) leave the Machine block for the Machines tab (supersedes 3 "Machine block"); the Hoop pick and Repeats are Choice strips; the three stitch kinds are in the Select bar, rows and Output in the Operations tab, Toolpath only at the page label, the play bar (with Speed) on the canvas, white laser fields. Withdraws the `plan.md` deviation "one panel in the Document tab".

**Superseded 2026-11-28 (customer revision):** no hoops (customer, spec `Revision 2026-11-28`): the embroidery page is the profile's rectangular work area, DST counts from its centre, the Machines tab is visible on every page kind (criterion 21). Items marked Superseded below are obsolete.

ux-engineer, 2026-11-27. Slice 1 (criteria 1 to 20); section 17 adds slice 2 (criteria 24 to 33), sections 18 and 19 slices 3 and 4 (criteria 34 to 54), 2026-11-29; sections 20 to 22 slices 5 to 8, sections 23 and 24 slices 9 to 11 (criteria 105 to 133), 2026-11-30; sections 25 to 27 slices 12 to 14 (criteria 134 to 169), 2026-12-01; section 28 slice 15 (criteria 170 to 182), 2026-12-02. Written from `specification.md` (Fragen 420 to 424, 427, 428 answered), `docs/design-drafts/2026-11-machine-families/plan.md`, and checked against the laser page notes listed in `specs/0159-cutting-plotter/ux-notes.md` (header), whose sections 2 (Add page, kind chip) and 3 (shared output-page rules) apply here unchanged. Customer rules: the family looks and works like the laser page; no operating tips or hint labels; no success notice except the export notice; hidden, not disabled; no popups in the panel; kind is shape; **no font controls in the embroidery view** (Fragen 422 C, 423). Items marked (Proposal) are vetoable; section 13 lists them as E1 to E18.

Terminology: "block" is one item of one operation (criterion 10); "thread colour" is an operation's colour; "ink" is `--toolbar-icon`.

## 0. What is reused

| Part | Reused from | Change for embroidery |
|---|---|---|
| Add page, chip, Machine block, Output row | `0159` 2, 3; `0098`; `0029` 8 | profile W6 EU7, output DST |
| Fixtures tab | `0113` 3 | **Superseded 2026-11-28 (customer revision): no Fixtures section of its own; the Fixtures tab is the laser's** one section "Hoop" |
| Select-bar Operation group, rows, unfolded row | `0111` 3, 6; `0029` 6.1 | three kinds; a thread swatch on the row |
| Colour editing | the inline `ColourPicker` (`ColourPicker.tsx`, `0017` criteria 17 to 21) | opened inside the unfolded row |
| Toolpath view, play bar | `0029` 3 to 5 | stitch look; stitch axis; speed segments |
| Output group, checks, total, Export | `0029` 6.3 to 6.6, 7 | embroidery texts; no Start pick |

## 1. Principle

**Superseded 2026-11-28 (customer revision): the page is the profile's work area, a plain rectangle, with no hoop** The page is the hoop. The maker assigns lines and areas to Running stitch, Tatami fill or Satin with the same three-symbol press as on a laser page; each operation is one thread colour and the list order is the sewing order. The Toolpath view sews the design stitch by stitch from the same list that writes the DST, so what plays is what the machine will do. Nothing about fonts is added: text is drawn with the normal Text tool and Fonts tab and simply assigned like any other item.

## 2. Tokens and symbols

No new colour token. Thread colours are the maker's data, not tokens; they get a visibility rule instead:

- **Thread casing** (E1): every stitch line, satin zigzag and fill hatch in a thread colour is drawn over a 1px casing on each side in **white** (`--selection-casing`) or **ink**, whichever contrasts more with that thread. Measured worst case over the whole sRGB cube (5-step grid): 3.36:1 (a mid olive `#7D9614`), so every thread line reads at 3:1 or better against its casing on any ground. Examples: white thread 11.3:1 on its ink casing; black 21:1 on white; `#808080` 3.95:1 on white.
- Jumps `--lane-line` dashed 4 on 3 (the laser's travel); trims and the head ink; run rings as `0029` 4.

| Control | Symbol (16px custom on the 16 grid, ink, unless Lucide is named) |
|---|---|
| Running stitch | three 3px dashes on a horizontal line, 1.5px |
| Tatami fill | a square of four rows of short dashes, alternate rows offset by half a dash (brick) |
| Satin | a 6px-high zigzag band across the glyph, 1.25px |
| Hoop (Fixtures tab glyph on embroidery pages) | **Superseded 2026-11-28 (customer revision): no Hoop glyph** a rounded rectangle with a smaller one inside |
| Trim mark | Lucide `Scissors` 10px |
| Speed | text segments "1×", "4×", "16×" |

## 3. The page, the hoop and the Document tab (criteria 1 to 4)

- **Superseded 2026-11-28 (customer revision): page = the profile's work area, 150 x 250 mm on the EU7, no 20 mm margin, no hoop to centre** **Page**: the profile's largest hoop's sewing field plus 20 mm on each side (190 x 290 mm for the EU7), not editable (criterion 1). The hoop is centred on it.
- **Superseded 2026-11-28 (customer revision): no hoop drawing (frame, sewing field, template marks, snap points; the sub-bullets below)** **Hoop drawing** (E2), at the drawing's scale, the `0102` holder look (no new colour):
  - **Frame**: a band 12 mm wide, 8 mm outside the sewing field, outer and inner corners rounded (14 and 10 mm), opaque `--toolbar-bg` ground, 1.5px ink outline on both edges with casing. A mounting tab 40 x 16 mm on the left side, centred, same look (where the hoop attaches to the arm; to confirm at the demo).
  - **Sewing field**: a 1px solid ink rectangle with casing; the hoop template marks: a 6 mm ink tick inward at the middle of each side and a 10 mm cross at the centre, 1px ink. Everything inside the field is the page background (the fabric).
  - Orientation: 150 mm wide, 250 mm high (long side front to back) (E3).
  - Not hit, not selectable; the field's corners, side middles and centre are snap targets (fixture points of `0060`).
- **Superseded 2026-11-28 (customer revision): the Hoop line is the Work area line** **Machine block**: profile row and state row (built), "Hoop" line (plain text, the Work area look) "150 × 250 mm", **Speed** field ("stitches/min", 100 to 1,500, default 600; the `0150` field look; History "Edit speed"), "Max stitch" plain line "12.1 mm" (the DST limit, not editable in slice 1), **Output** row "DST". Laser-only rows absent (`0159` 3).

## 4. Fixtures tab: the Hoop section (criterion 3)

**Superseded 2026-11-28 (customer revision):** the whole section is obsolete: no Hoop section and no hoop fixture; the Fixtures tab is the laser's.

- Header "Fixtures", Embroidery chip. One section, heading "Hoop". One row: `SegmentGroup` `role="radiogroup"` "Hoop", one segment per hoop of the profile ("150 × 250 mm", "100 × 100 mm"); more than three hoops (a copied profile) use the `OutputPick` inline list instead. One step "Set hoop". The page size does not change (it is the largest hoop's); the frame and field redraw centred.
- Nothing else in the tab in slice 1.

## 5. Operations (criteria 5, 6, 9, 10)

### 5.1 Kind buttons

The `0111` 3 Operation group with **three** buttons: **Running stitch**, **Tatami fill**, **Satin**, glyphs of section 2, names and tooltips the kind words. Press rules as `0111` 3.3. An item a kind cannot take (an open path in Tatami fill) is still assigned and named by a check (section 7) (E4, permit over refuse).

### 5.2 Rows

- **No Cuts last switch** on embroidery pages (absent): the list order is the sewing order.
- **Line 1**: glyph, then a **thread swatch** 12 x 12px (thread colour, 1px `--swatch-border`), 4px, the name (16px narrower than on a laser row), Show, Output, trash, Up, Down (E5).
- **Line 2**: run ring (filled with the thread colour when this operation starts a new colour, section 6.1), "Satin · 2 items", the time at the right (stitches at the profile speed).
- **Line 3**: Running "2.5 mm, 1 ×"; Tatami "0°, 0.25 mm, 3 mm"; Satin "0.4 mm". "typed" never appears (no fabric presets in slice 1). Since slice 8 a value typed over the fabric shows " typed" (22.4).
- Accessible name adds the colour name: "Satin 1, red, run 3, 1 min 4 s" (the colour word of `colourName` in `frontend/src/lib/tracePaletteText.ts`, the Trace palette's naming).

### 5.3 Unfolded row (`0111` 6.2 layout, 228px)

1. **Thread**: the `OutputPick` look (full width x 28, label "Thread" inside left, at the right the 12px swatch and the hex "#C8102E"). A press unfolds the inline `ColourPicker` of `0017` directly under it, inside the row body (no popup); a pick or a hex entry commits on release or Enter, one step "Set thread colour"; Escape closes it.
2. Kind numbers (criterion 6), the bar number field look, label inside left, unit inside right:
   - Running stitch: **Stitch length** (112, "mm", 1 to 10, one decimal) and **Repeats** as a `SegmentGroup` "1×", "3×", "5×" (three values only, so a pick, not a field) (E6).
   - Tatami fill: **Angle** (112, "°", 0 to 179, whole degrees) and **Row spacing** (112, "mm", 0.10 to 2.00), **Max stitch** (112, "mm", 1 to 10, one decimal).
   - Satin: **Zigzag spacing** (112, "mm", 0.20 to 2.00). The width is the item's stroke (criterion 6); no field, no explanation.
3. Commit, validation chip and one step "Edit settings" per commit as `0111` 6.4.

### 5.4 Operations view look (canvas)

**Superseded 2026-11-29 (Frage 437 A, slice 2):** the Operations view draws the stitches each operation sews (section 17); the abstract dash, hatch and zigzag look below is obsolete. The kind chips stay.

| Kind | Look (thread colour, with the thread casing) |
|---|---|
| Running stitch | the item's line dashed 6 on 2 screen px, 1.5px |
| Tatami fill | the closed areas hatched at the operation's Angle, 1px lines 5 screen px apart, no outline |
| Satin | a zigzag along the line, its amplitude half the stroke width at the drawing's scale, 6 screen px per zag, 1px |
| Not assigned, Output off, Show off | as `0101` 13.2 |

The look is abstract and cheap (it does not generate stitches); the stitches are the Toolpath view's. Kind chips over a selected object (`0101` 13.3) use the three glyphs.

## 6. Simulation: Toolpath view and play bar (criteria 12, 13)

### 6.1 Look

- The `0029` 3 toggle ("Toolpath view", `Route`) on the page label.
- **Stitches**: a straight line from needle point to needle point in the thread colour, 1 device px (2 px from 400 % zoom), with the thread casing; needle points as 2px dots only where a stitch is at least 12 screen px long.
- **Jumps**: `--lane-line` dashed 4 on 3 (the laser's travel look). **Trims**: the `Scissors` mark 10px ink in a 14px white circle at the trim point (E7). **Colour change**: the run ring of the operation that starts a new colour is filled with the new thread colour, its digit in white or ink by the casing rule (E8); a ring without a colour change stays white. Tie-ins and tie-offs are ordinary stitches.
- **Rings and arrowheads** as `0029` 4.
- **After the head: not drawn** (E9). On a laser page the rest shows pale; stitches overlap (a later fill covers an earlier run), so pale future stitches would hide the sewn ones. Before the head everything is drawn at full weight; the head is the `0029` ring.

### 6.2 Play bar

The `0029` 5 bar, left to right: **Play** (28px), **slider**, **readout**, **Speed**.

- **Axis**: stitch number (E10). Keys: Left and Right one stitch, Page Up and Page Down 10 %, Home, End (E11; the laser's 1 % arrow step is replaced because a stitch is the unit worth stepping).
- **Readout** 12px tabular: "1,204 of 8,960 · ■ 2 of 3" (stitch number, then a 10px swatch of that stitch's thread and the colour block's number; "of" muted) (E12). `aria-valuetext`: "Stitch 1,204 of 8,960, colour 2 of 3, red".
- **Speed**: `SegmentGroup` "Speed", "1×", "4×", "16×", 28px, segments 32px. **1× is the machine's speed** (the profile's 600 stitches per minute, 10 per second), so 16× sews 8,960 stitches in 56 s (E13). Default 16×. Session state, not a step.
- **Width**: the bar's minimum width is 440px on an embroidery page (the laser's 360px does not hold the speed segments) (E14).
- Start position, Play, Pause, edit-pauses, reduced motion as `0029` 5.

## 7. Output group and Export (criteria 4, 12, 14 to 18)

After the list, as `0029` 6.3: heading "Output", **machine line** "W6 EU7 · DST", **checks**, **total**, **Export**. No Start pick.

- **Checks** (`0029` 6.4 look; the name or count is the select or go-to button):
  - **Superseded 2026-11-28 (customer revision): the check reads "Outside the work area" (criterion 4)** block "Tatami fill 1: 2 items lie outside the hoop." (criterion 4)
  - block "Nothing runs. Assign items to an operation."
  - warn "Satin 1: 1 item is too narrow and runs as running stitch." (criterion 9; a check, not a canvas notice, so it stays while true, E15)
  - warn "Tatami fill 1: 1 item has no closed area." (E4)
  - the not-assigned, hidden and Output-off warns of `0029` 10.
- **Total** (criterion 12): "About 14 min 56 s" (13px semibold), then "Runs 3 operations, 5 items." and "8,960 stitches · 2 colours · 4 trims · thread 41.2 m" (12px muted, tabular).
- **Export**: save dialog "<project> - <page>.dst", file type "Tajima DST" (M3); notice and errors as `0159` 3. No step (nothing stored changes).

## 8. No font controls (Fragen 422 C, 423)

Nothing is added for lettering: no font pick in the Select bar group, the rows, the unfolded body, the Fixtures tab or the output group. The Text tool and the Fonts tab stay exactly as on every page (removing them would change accepted behaviour); a text object is assigned like any other item and stitched by its glyph outlines or strokes (criterion 5).

## 9. Keyboard

**Superseded 2026-11-28 (customer revision): no Hoop segments** As `0159` 10, plus: Hoop segments (one Tab stop, Left and Right); Thread pick (Enter opens the picker, its built keys, Escape closes); Repeats segments; play-bar slider keys of 6.2; Speed segments (one Tab stop, Left and Right). No new shortcut.

## 10. Texts (each at most 70 characters)

| Text | Kind |
|---|---|
| "Tatami fill 1: 2 items lie outside the hoop." | **Superseded 2026-11-28 (customer revision): the check reads "Outside the work area" (criterion 4)** block |
| "Satin 1: 1 item is too narrow and runs as running stitch." | warn |
| "Tatami fill 1: 1 item has no closed area." | warn |
| "Stitch length is 1.0 to 10.0 mm." / "Angle is 0 to 179°." / "Row spacing is 0.10 to 2.00 mm." / "Max stitch is 1.0 to 10.0 mm." / "Zigzag spacing is 0.20 to 2.00 mm." / "Speed is 100 to 1,500 stitches/min." | validation chip |
| "8,960 stitches · 2 colours · 4 trims · thread 41.2 m" | total |
| "Exported Badge - Embroidery 1.dst." | export notice |

## 11. Accessible names

**Superseded 2026-11-28 (customer revision): no Hoop radiogroup** Hoop radiogroup "Hoop"; kind buttons "Running stitch", "Tatami fill", "Satin"; thread pick "Thread" (value "red, #C8102E"); Repeats radiogroup "Repeats"; fields "Stitch length, millimetres", "Angle, degrees", "Row spacing, millimetres", "Max stitch, millimetres", "Zigzag spacing, millimetres"; slider "Run position" (valuetext of 6.2); Speed radiogroup "Speed"; machine field "Speed (stitches per minute)".

## 12. Undo steps and states

- **Superseded 2026-11-28 (customer revision): no "Set hoop" step** Steps: "Add embroidery page", "Set hoop", "Assign to <name>", "Set thread colour", "Edit settings", "Edit speed". None for the toggles, slider, Play, Speed, opening a pick, export.
- **Superseded 2026-11-28 (customer revision): a work area of zero or negative size reads as the default with a notice (criterion 20)** **Damaged hoop or numbers** (criterion 20): read as default with a notice; nothing marks the page.
- **Large**: 50,000 stitches: the Toolpath view draws the stitches up to the head from a cached path per colour block; scrubbing redraws only the block under the head; needle dots only where they fit (6.1).

## 13. Decisions for veto (Proposal)

- **E1** Thread casing: white or ink, whichever contrasts more (worst case 3.36:1, measured over the full 8-bit sRGB cube 2026-11-29, section 17.2).
- **Superseded 2026-11-28 (customer revision): no hoop drawing** **E2** Hoop drawn as a 12 mm frame band 8 mm outside the sewing field with a left mounting tab and template marks.
- **E3** 150 wide x 250 high.
- **E4** An item a kind cannot stitch is assigned and named by a warn check.
- **E5** Thread swatch on line 1 after the glyph.
- **E6** Repeats as three segments 1×, 3×, 5×.
- **E7** Trims marked by a small scissors in a white circle.
- **E8** A colour change fills the operation's run ring with the new thread.
- **E9** Stitches after the head are not drawn (unlike the laser's pale rest).
- **E10** The slider's axis is the stitch number.
- **E11** Arrows step one stitch.
- **E12** Readout "1,204 of 8,960 · ■ 2 of 3".
- **E13** 1× is the profile's machine speed; default 16×.
- **E14** Embroidery play bar at least 440px wide.
- **E15** "Too narrow for satin" is a warn check, not a transient notice.
- **E16** No Cuts last switch; list order is sewing order.
- **Superseded 2026-11-29 (Frage 437 A): the Operations view draws the stitches (section 17)** **E17** The Operations view look is abstract (dash, hatch, zigzag); stitches only in the Toolpath view.
- **Superseded 2026-11-28 (customer revision): no hoop; the page is not hit or selectable** **E18** Page and hoop are not hit or selectable; the field's marks are snap targets.

## 14. Mismatches for the product owner and the architect

- **M1 (criterion 13):** "1x, 4x, 16x" has no base; Proposal E13 (1× = machine speed). The readout carries stitch number and colour (spec), unlike the laser's time-only readout.
- **M2 (criterion 9):** the notice "Too narrow for satin" becomes a warn check with the operation and count (E15).
- **M3 (criterion 14):** the file name `<page name>.dst` differs from the laser's "<project> - <page>" (as `0159` M6).
- **Superseded 2026-11-28 (customer revision): DST counts from the work-area centre, which is the page centre (criterion 14)** **M4 (criterion 12, architect):** DST positions count from the design's start, which the W6 places at the hoop centre; the page and its rulers count from the page's top-left. The export must translate by the hoop centre (page centre); the readouts show no coordinates, so nothing on screen depends on it.
- **M5 (criterion 1):** page = largest sewing field + 20 mm; the drawn frame (8 mm gap, 12 mm band) fills that margin exactly.
- **M6:** the spec's "UX notes" section should point to this file.

## 15. Design system

**Superseded 2026-11-28 (customer revision): the "Hoop (`0160`)" design-system row is not added** No token. Rows at acceptance: "Hoop (`0160`)", "Thread casing (`0160`)", "Stitch look (`0160`)", "Play bar: stitch axis and Speed (`0160`)", "Thread swatch on operation rows (`0160`)".

## 16. Implementer checklist

- **Superseded 2026-11-28 (customer revision): the Machine block's Hoop line is the Work area line** Add page Embroidery (`0159` 2); page size; Machine block with Hoop line, Speed, Max stitch, Output.
- **Superseded 2026-11-28 (customer revision): no hoop drawing, no Hoop segments, no "Set hoop" step** Hoop drawing of section 3; Fixtures tab Hoop segments; step "Set hoop".
- Three kind buttons; rows with swatch, ring, time, line 3; unfolded Thread pick with the inline picker; numbers and chips.
- Operations view looks with the thread casing.
- Toolpath view: stitches, jumps, trims, colour-change rings, nothing after the head; play bar with stitch axis, readout, Speed, 440px minimum.
- Output group checks, total, Export "Tajima DST"; nothing font-related added anywhere.

## 17. Slice 2: the Operations view shows the stitches (criteria 24 to 33)

ux-engineer, 2026-11-29 (Frage 437 A). Replaces section 5.4 and the slice 1 build's look (items in their own style with kind chips, `family_look.rs`). The look follows the laser's (`0101` 13.2, `0111` 5): the same toggle at the page label, the same rules; the embroidery page draws its output, the thread. Nothing in the panel changes.

### 17.1 Stitch look (criteria 24, 25)

- **Each stitch** is a straight line from needle point to needle point, in the operation's thread colour, **0.4 mm** wide at the drawing's scale (about 1.5 px at 100 %), never thinner than 1 device px, round caps and joins, so a running stitch reads as one line bending at its needle points and a satin's zags meet. Tie-ins and tie-offs are ordinary stitches.
- Fills and satins read as solid areas of thread, as sewn: a tatami row 0.4 mm wide at 0.25 mm spacing covers the area at every zoom. The kinds are told apart by shape (line, band, area) and by the kind chips.
- The item's own fill and stroke are not drawn.
- **Not drawn** (criterion 25, E19): needle dots, jumps, trims, colour changes, travel, arrowheads, run rings. They are the Toolpath view's (section 6), which this slice does not change (criterion 32).
- The thread colour is the stated exception to the two-colour rule (criterion 24).

### 17.2 Thread casing and draw order

- Every stitch line lies over the **thread casing** of section 2 (E1): 1 device px on each side, white (`--selection-casing`) or ink (`--toolbar-icon`), whichever contrasts more with the thread; chosen once per operation (one thread). The built Toolpath painter already does this (`embroidery/draw.rs`); the Operations view uses the same painter at 0.4 mm.
- **Order**: per block (one item in one operation), all casings first, then all thread lines over them, never interleaved per stitch, so a fill's rows show no casing between them and the block reads as one area with one casing edge. Blocks in the stitch list's order (the sewing order, operations in list order): what is sewn later lies on top, its casing over the earlier thread, as on the fabric.
- Measured (WCAG 2.x) over the full 8-bit sRGB cube: the worst thread against its casing is **3.36:1**, at relative luminance 0.26, where white and ink tie (for example `#8A7BF6`, `#7D9614`). This replaces the 5-step grid figure of section 2.

| Thread | Casing | Thread on casing | Thread on `--canvas-bg` without casing |
|---|---|---|---|
| white `#FFFFFF` | ink | 11.31:1 | 1.22:1 |
| cream `#F5F5DC` | ink | 10.22:1 | 1.11:1 |
| gold `#FFD700` | ink | 8.06:1 | 1.15:1 |
| grey `#808080` | white | 3.95:1 | 3.23:1 |
| red `#C8102E` | white | 5.88:1 | 4.81:1 |
| blue `#1E50A0` | white | 7.75:1 | 6.34:1 |
| black `#000000` | white | 21:1 | 17.17:1 |

Ink casing on `--canvas-bg` 9.25:1, on `--pasteboard-bg` 5.73:1; a white casing goes only under threads darker than luminance 0.26, which stand at least 3.36:1 against it. A white or cream thread on the light page is therefore drawn with a dark edge and stays visible (the reason for criterion 24's casing).

### 17.3 Items that sew nothing or less (criteria 26, 27)

- **Satin narrower than 0.5 mm**: drawn as the running stitch it sews, no extra mark; the warn check of criterion 9 stays (section 7).
- **An item that sews nothing** (an item a kind cannot stitch, E4, for example an open path in Tatami fill): drawn in the Output-off look (the Not assigned look with its chips muted), so it does not vanish; the warn check names it (E20, M7).
- Laser rules unchanged, as `0159` 18.2: Not assigned, Show off, Output off, several operations in list order, the chips as built, toggle unpressed draws own styles and no chips; select, move and edit work in both states.
- **Outside the work area** (criterion 28): stitches drawn where they fall, on the pasteboard too; nothing clipped; the check names the operation.

### 17.4 Live, cache and drags (criteria 29 to 31, 33)

- After an edit the new stitches replace the old ones as soon as they are built, within the criterion 33 budget. No spinner, progress, stale mark or fade (E21). Items not yet regenerated (criterion 33 c, if the work is spread over frames) keep their previous stitches until replaced; nothing is blanked, so nothing flashes.
- **Thread colour**: recoloured in the frame of the edit, the casing choice re-evaluated.
- **Move drag**: the cached stitches move rigidly with the item on every pointer move; on release they are regenerated in place and may shift slightly (tatami rows are aligned to the page), with no transition (E22, criterion 31). **Node drag**: regenerated on every pointer move.
- **Undo**: the old stitches in the frame of the undo where the cache still holds them, else within the budget.

### 17.5 Decisions for veto (Proposal)

- **E19** No needle dots, jumps, trims, colour changes or rings in the Operations view. **Amended 2026-11-29 by E24 (section 18.3):** a Manual stitch shows its needle dots.
- **E20** An item that sews nothing is drawn in the Output-off look.
- **E21** No progress or stale mark while stitches regenerate; old stitches stay until replaced.
- **E22** A move drag carries the cached stitches; regenerated on release without transition.

### 17.6 Mismatch for the product owner

- **M7 (criteria 24, 27):** an item its operation cannot stitch (E4) would draw nothing under criterion 24 and vanish. Proposal E20: the Output-off look, as `0161` criterion 27 draws an open path in a Profile. Also: criterion 24's "casing of `0101` UX notes 13.2" is white only, which would hide a white thread on a light page; the casing meant is the thread casing of E1 (white or ink). Please name E1 in the criterion.

### 17.7 Implementer checklist

- Operations view: stitches from the stitch-list builder, 0.4 mm, at least 1 device px, round caps, thread colour; casings of a block under its threads; sewing order.
- Nothing of the Toolpath view in the Operations view; Toolpath view unchanged.
- Narrow satin as running stitch; an item that sews nothing in the Output-off look; outside stitches not clipped.
- Cache per item and operation; recolour without regeneration; move drag carries the cached stitches; no progress marks.
- `docs/design-system.md` rows "Machines tab" and "Output page of any family" carry the slice 2 look (changed 2026-11-29).

## 18. Slice 3: Bean, Manual, Zigzag (criteria 34 to 45)

ux-engineer, 2026-11-29 (Frage 492 A). Section 17 holds for the new kinds: each stitch in the thread colour, 0.4 mm, over the thread casing, from the stitch-list builder. No new token or colour.

### 18.1 Glyphs (criterion 34)

16 x 16 grid, ink, `currentColor`, 1.5 px stroke unless named, polylines only; `OperationGlyphs.tsx` and `operation_symbol.rs` (`family_symbol`) draw the same coordinates.

| Kind | Glyph |
|---|---|
| Running | built (dashes 2.5 on 1.5 on y = 8) |
| Bean | the Running line at 2.5 px stroke, dashes 3 on 1.5, butt caps: a bold running stitch (the weight is the meaning) |
| Manual | polyline (2, 12) (6, 5) (10, 11) (14, 4) at 1 px, with a filled 3 x 3 square centred on each of the four nodes |
| Zigzag | polyline (2, 10) (4, 6) (6, 10) (8, 6) (10, 10) (12, 6) (14, 10): open and wide, along the line (Satin's built glyph is a dense zigzag across a band) |
| Tatami, Satin | built |

### 18.2 Select bar (criterion 34)

Order **Running, Bean, Manual, Zigzag, Tatami, Satin**: 6 x 28 + 5 x 4 = 188 px. Press rules as `0111` 3.3.

### 18.3 Operations view (criterion 40)

- Bean, Manual and Zigzag draw their stitches as section 17.1. A Bean's three passes over each stitch overlap and draw as one line (the chip tells it from Running).
- **Manual needle points** (criterion 40; **amends E19** for this kind only): a 2 device px square dot in the thread colour at every needle point, over a 1 device px thread casing (the operation's casing colour of E1), drawn after the stitches. Other kinds keep E19 (no needle dots in the Operations view).
- Measured: the thread on its casing is at least 3.36:1 (E1, section 17.2); the dots use the same pair.
- Toolpath view: unchanged (section 6); its summary counts Bean's repeats (criterion 41).

### 18.4 Rows and unfolded rows (criteria 35 to 37, 39)

Numbers are the settings Value field with its fill bar ending at the range's upper end (Frage 438 A), 112 px in a pair, 228 alone, label inside left, unit inside right; each commit one step "Edit settings". Line 3 lists the values in field order, as the built kinds.

| Kind | Line 3 | Unfolded, after the Thread pick (5.3) |
|---|---|---|
| Bean | "2.5 mm, 1 ×" | **Stitch length** ("mm") + **Repeats** ("×", 1 to 3, a Value field: a number, unlike Running's three-value strip E6) |
| Manual | none (the row keeps its height; line 3 is empty) | nothing but the Thread pick |
| Zigzag | "2 mm, 2 mm" | **Width** ("mm") + **Spacing** ("mm") |

Validation messages: "Stitch length is 1.0 to 10.0 mm.", "Repeats is 1 to 3.", "Width is 0.3 to 10.0 mm.", "Spacing is 0.4 to 10.0 mm.".

### 18.5 Decisions for veto (Proposal)

- **E23** Bean glyph: the Running line bold; Manual: nodes on a polyline; Zigzag: an open zigzag along the line.
- **E24** Manual shows its needle points as 2 px dots (amends E19 for Manual only).
- **E25** Manual's row has an empty line 3.

### 18.6 Mismatch for the product owner

- **M8 (criteria 34, 46):** "the Operations tab's Add offers the same kinds": the built tab has no Add group (kinds are added from the Select bar, `0111`). Please strike it (as `0159` M9).

## 19. Slice 4: E-stitch, Ripple (criteria 46 to 54)

ux-engineer, 2026-11-29 (Frage 493 A). Sections 17 and 18 hold.

### 19.1 Glyphs

| Kind | Glyph (grid and rules as 18.1) |
|---|---|
| E-stitch | base line (2, 12) to (14, 12); arms (4, 12) to (4, 5), (8, 12) to (8, 5), (12, 12) to (12, 5): a blanket stitch |
| Ripple | three concentric regular 32-gons centred on (8, 8), radii 6.5, 4 and 1.5 |

### 19.2 Select bar and the overflow (criterion 46)

**Superseded 2026-11-30 by 20.2 (criterion 55): the group gets its own row 2.** Order **Running, Bean, Manual, Zigzag, E-stitch, Ripple, Tatami, Satin**: eight buttons, 252 px. The group wraps whole and gets no row-2 expander, by the measurement of `0159` 20.2 (it fits a line of its own at the narrowest bar, 268 of 324 px; up to nine controls fit) (E26).

### 19.3 Operations view (criterion 51)

E-stitch and Ripple draw their stitches as section 17.1, the arms and the joins between Ripple copies included (they are stitches). No needle dots (E19).

### 19.4 Rows and unfolded rows (criteria 47, 48, 50)

| Kind | Line 3 | Unfolded, after the Thread pick |
|---|---|---|
| E-stitch | "2.5 mm, 2 mm, Inside" | **Spacing** ("mm") + **Width** ("mm"); **Side** Choice strip (`PresetStrip`, label "Side"): "Inside", "Outside" |
| Ripple | "5 lines, 2 mm, Inward, 2.5 mm" | **Lines** (no unit) + **Spacing** ("mm"); **Direction** Choice strip: "Inward", "Outward"; **Stitch length** ("mm"); under Lines, while fewer are placed, the muted line "Placed: 3 lines" (12px `--panel-muted-fg`, the `0139` "Placed" look, read-only) |

Validation messages: "Spacing is 0.5 to 20.0 mm.", "Width is 0.5 to 10.0 mm.", "Lines is 2 to 50.", "Spacing is 0.3 to 20.0 mm.", "Stitch length is 1.0 to 10.0 mm.". Each commit or strip pick one step "Edit settings".

### 19.5 Decisions for veto (Proposal)

- **E26** (superseded by E28 and E29, 2026-11-30) The eight-kind Operation group wraps whole; no row-2 expander.
- **E27** E-stitch glyph a blanket stitch; Ripple three concentric rings.

### 19.6 Mismatch for the product owner

- **M9** (withdrawn 2026-11-30 by M10) **(criterion 46):** "when the buttons do not fit the bar, the toolbar's overflow rule applies": they fit a line of their own at every window width; please reword to "the Operation group wraps whole" (as `0159` M10).

### 19.7 Implementer checklist (slices 3 and 4)

- Glyphs Bean, Manual, Zigzag, E-stitch, Ripple in TSX and render-core; bar order of 19.2; no expander.
- Stitches as section 17; Manual's needle dots with casing.
- Rows, Value fields, strips, the Placed line.

## 20. Slice 5: Satin column (criteria 55 to 68)

ux-engineer, 2026-11-30 (Frage 494 A). Sections 17 and 18 hold: every stitch in the thread colour, 0.4 mm, over the thread casing, from the stitch-list builder. No new token or colour.

### 20.1 Glyph (criterion 55)

Grid and rules as 18.1.

| Kind | Glyph |
|---|---|
| Satin column | two rails at 1.5 px, widening to the right: (2, 5) to (14, 3) and (2, 11) to (14, 13); between them a 1 px zigzag (3, 11.17) (4.5, 4.58) (6, 11.67) (7.5, 4.08) (9, 12.17) (10.5, 3.58) (12, 12.67) (13.5, 3.08): a column whose width follows its rails (Satin's built glyph is a constant zigzag with no rails) |

### 20.2 Select bar: the Operation group gets its own row 2 (criteria 55, 69, 81)

**Amends E26 and 19.2, and the design-system row "Output page of any family"** (the group wrapped whole with no expander). With 9 kinds now and 14 after slice 7 the customer's bar rule applies (`docs/design-system.md`, "Bar overflow: expandable second row, never a dropdown icon").

- **Row 1 (common kinds, in criterion 81 order):** Running, Bean, Tatami, Contour, Satin, Satin column, then the expander. **Row 2 (rarer kinds):** Manual, Zigzag, E-stitch, Ripple, Guided, Meander, Circular, Gradient. Before slice 6 row 1 has no Contour; before slice 7 row 2 ends at Ripple. Each slice adds its kinds in these places (E28).
- **Measured** (`0159` 20.2 method): row 1 is 6 kinds and the expander, 7 x 28 + 6 x 4 = 220 px. With the switches (60 px and the 25 px group gap) and the 8 px paddings it is 321 px, so at the narrowest bar (324 px) the Operation group stays on the first line beside the switches; it never wraps. Row 2 is 8 x 28 + 7 x 4 = 252 px of the 308 px inner width, one line.
- **Expander:** the bar rule's `ChevronsDown` / `ChevronsUp` button, 28 x 28, the last control of the Operation group, 4 px after Satin column. Name "More stitch kinds" / "Fewer stitch kinds", `aria-expanded`, `aria-controls` on row 2. Open or closed is a per-user preference `curvyo.stitch-kinds-row2` (closed for a new user), not in the project, not an undo step.
- **Row 2:** `role="group"` "More stitch kinds", the kind buttons of `OperationKindGroup` (same press, Shift and description rules), a line at the bottom of the pill with the bar rule's 1 px separator. Closed, its buttons are not in the DOM. Tab reaches row 2 after every row-1 control, as the Text row 2.
- **No "Changed" dot:** kind buttons hold no value, so the bar rule's accent dot does not apply.
- **With the Text row 2 too** (a text selected on an embroidery page): each group keeps its own expander at its own end; the rows stack at the bottom of the pill in row-1 order, stitch kinds above the text options. The two chevrons sit at the ends of different groups and have different names, so they do not read as one (E29).
- **Entered group** (the pill holds only the Operation group, so row 1 is 220 px): the same expander; row 2 keeps the rule "never wider than row 1" by wrapping inside its group, five kinds on its first line (5 x 28 + 4 x 4 = 156 px) and the rest on the next.

### 20.3 Drawing the rails and rungs (criterion 56)

No new tool. The maker draws rails with the Pen or Pencil and joins them with the rail's Combine; rungs are short lines drawn across both rails and combined with them. A width-profile path is drawn with the Width tool (`0110`); a plain line works through its stroke width. In the normal view the item draws its own stroke, so rails and rungs are visible while they are edited; in the Operations view only the stitches are drawn (criterion 64), and the Node tool's path outline still shows the subpaths of a selected item. An item that gives no two rails shows the Output-off look and the warn check of criterion 56 (56 characters); the check is the only feedback, no canvas mark on the rungs.

### 20.4 Operations view (criterion 64)

Underlay stitches and top stitches as section 17.1, underlay first, the top over it, both in the thread colour. No needle dots (E19).

### 20.5 Row and unfolded row (criteria 57, 61, 63)

- **Line 3:** "<Zigzag spacing>, <Pull compensation>" and the underlays that are on, joined with " + ": "0.4 mm, 0 mm"; "0.4 mm, 0.2 mm, Walk + Contour + Zigzag" (39 characters). Ellipsis at the row width, the whole line in the tooltip.
- **Unfolded, after the Thread pick** (Value fields as 18.4, 228 alone, 112 in a pair):
  1. **Zigzag spacing** (228, "mm").
  2. **Pull compensation** (228, "mm").
  3. Heading **Short stitches** (11 px semibold muted, the "Work areas" heading look), then **Inset** (112, "%") + **Distance** (112, "mm"); Distance 0 is a valid value (off), no extra switch.
  4. Heading **Underlay**, then three `PanelSwitch` rows, **Centre walk**, **Contour**, **Zigzag**, 8 px apart. While a switch is on, its two fields sit directly under it (4 px): Centre walk **Stitch length** (112, "mm") + **Repeats** (112, "×"); Contour **Stitch length** + **Inset** (112, "mm"); Zigzag **Spacing** + **Inset** (112, "mm"). The Zigzag Inset shows half the Contour inset until typed; no marker (it is not an override of a library).
- Each commit or switch one step "Edit settings".
- Validation (at most 70 characters): "Zigzag spacing is 0.20 to 2.00 mm.", "Pull compensation is -0.50 to 2.00 mm.", "Inset is 0 to 50 %.", "Distance is 0 to 2.00 mm.", "Stitch length is 1.0 to 10.0 mm.", "Repeats is 1 to 9.", "Inset is -1.00 to 5.00 mm.", "Spacing is 0.50 to 10.00 mm.".

### 20.6 Decisions for veto (Proposal)

- **E28** Row 1 of the Operation group: Running, Bean, Tatami, Contour, Satin, Satin column; the other eight kinds in its row 2.
- **E29** The Operation group has its own expander and row 2, next to the Text expander; no "Changed" dot.
- **E30** Satin column glyph: two widening rails with a zigzag between them.
- **E31** No canvas mark for rungs or items without rails; the warn check tells it.

### 20.7 Mismatches for the product owner

- **M10 (criteria 46, 55):** criterion 46 and E26 ("wraps whole, no second-row expander") are replaced by 20.2; criterion 55 already says so. `0159` C25 stays for the plotter (eight kinds fit).

## 21. Slices 6 and 7: fills (criteria 69 to 93)

ux-engineer, 2026-11-30 (Frage 495 A). Sections 17 and 18 hold; fills and their underlays are drawn as the stitches they sew (criteria 76, 89), the underlay under the top layer. No new token or colour.

### 21.1 Glyphs (criteria 69, 81)

Grid and rules as 18.1. Ripple already owns concentric rings, so Contour is squares and Circular a spiral.

| Kind | Glyph |
|---|---|
| Contour | three nested closed squares, centred on (8, 8), sides 12, 7 and 2 |
| Guided | three arcs, dashed 3 on 1 as Tatami's rows: polyline (2, 6) (5, 4) (8, 3.5) (11, 4) (14, 6), and the same moved down by 4 and by 8: rows that follow a curve |
| Meander | one solid polyline (2, 13) (2, 3) (6, 3) (6, 13) (10, 13) (10, 3) (14, 3) (14, 13): one continuous line |
| Circular | a spiral centred on (8, 8): r = 1 + 5.5 θ / (4π) for θ = 0 to 4π, sampled every π/12, two turns |
| Gradient | four lines from x = 2 to 14, dashed 3 on 1 as Tatami's, at y = 2.5, 4.5, 7.5 and 12.5: rows thinning out |

### 21.2 Select bar (criteria 69, 81)

Contour in row 1 after Tatami; Guided, Meander, Circular and Gradient at the end of row 2 (20.2).

### 21.3 The fill block (Tatami, Contour, Guided, Meander, Circular)

One shared block at the end of every fill's unfolded row, in this order (Value fields as 18.4):

1. **Expand** (112, "mm"), except Guided (criterion 82 gives it none).
2. **End row spacing** (Tatami, Circular): a `PanelSwitch` "End row spacing"; while on, a 228 field "mm" directly under it (criterion 75). Off stores no value.
3. Heading **Underlay** (11 px semibold muted) with one `PanelSwitch` "Underlay"; while on, under it: **Angle** (112, "°") + **Row spacing** (112, "mm"), **Inset** (112, "mm") + **Max stitch** (112, "mm"). Gradient has no Underlay heading (criterion 86).

Line 3 of a fill ends with ", underlay" while Underlay is on.

### 21.4 Rows and unfolded rows (criteria 70, 72, 82 to 85)

Each kind: the Thread pick, the kind's own fields, then the fill block (21.3). Choice strips are `PresetStrip`; a strip whose words do not fit three across takes two rows (as the plotter Blade strip).

| Kind | Line 3 | Own fields, after the Thread pick |
|---|---|---|
| Tatami | built, then ", underlay" | built (Angle, Row spacing, Max stitch); **Staggers** (112, no unit) after Max stitch |
| Contour | "0.25 mm, 2.5 mm, Inner to outer" | **Row spacing** + **Stitch length** (112 each); **Strategy** strip "Inner to outer" \| "Single spiral" in row 1, "Double spiral" in row 2; **Join** strip "Round" \| "Mitered"; `PanelSwitch` **Clockwise** |
| Guided | "Copy, 0.25 mm, 3 mm" | **Strategy** strip "Copy" \| "Parallel offset"; **Row spacing** + **Max stitch**; **Staggers** (112) |
| Meander | "N3-11a, 100 %, 0°" | **Pattern** pick (21.5); **Scale** (112, "%") + **Angle** (112, "°"); **Stitch length** (112, "mm"); **Seed** (112, no unit) and 4 px right of it the seed button (21.6) |
| Circular | "0.25 mm, 2.5 mm" | **Row spacing** + **Stitch length**; after the fill block, last under a hairline, the item part of 21.7 while a selected item runs in it |
| Gradient | "0°, 0.25 mm, 100 % to 0 %" | **Angle** + **Row spacing**; **Max stitch** + **Staggers**; **From** (112, "%") + **To** (112, "%"); no fill block (criteria 85, 86: no Expand, no underlay) |

Each commit, strip pick or switch one step "Edit settings". Validation: "Row spacing is 0.10 to 2.00 mm.", "Stitch length is 1.0 to 10.0 mm.", "Expand is -2.00 to 2.00 mm.", "Staggers is 1 to 20.", "End row spacing is 0.10 to 2.00 mm.", "Angle is 0 to 179°.", "Row spacing is 0.30 to 5.00 mm." (underlay), "Inset is -1.00 to 5.00 mm.", "Max stitch is 1.0 to 10.0 mm.", "Scale is 10 to 400 %.", "Seed is 0 to 9999.", "From is 0 to 100 %.", "To is 0 to 100 %.".

### 21.5 Meander Pattern pick (criteria 83, 88)

The Work area pick look (`OutputPick`, full width x 28, label "Pattern" inside left, at the right the tile's 16 px preview and its name). A press unfolds the inline list under it inside the row body (no popup): one 28 px row per tile, preview 16 px and the name 13 px, the picked one with `Check`. The preview is the tile's own lines from the port's `tile.svg`, fitted into the 16 grid with its aspect kept, 1 px ink, non-scaling stroke (drawn from data, nothing hand-made per tile, so new tiles need no UI work). Tile names as upstream ("N3-11a", "hexagon", "diamond-square"). One step "Edit settings".

### 21.6 Seed button (criterion 88)

The design system's **Re-roll seed button** (28 x 28, Lucide `Dices`, one name and one look for every seed button): name and tooltip "Re-roll seed", one step "New seed" (the built step name). See M11.

### 21.7 Circular centre handle (criterion 84)

- The **Parameter handle** (10 px knob) at the centre of each selected item in a Circular operation, in the normal view and the Operations view; not in the Toolpath view, during a move, resize, rotate or skew drag, or beyond 50 items (the tab-handle rules of `0139`). Hit radius 12 px.
- Drag moves the centre freely (no snap, no readout); release one step "Move centre"; the rows redraw live during the drag (16 ms, criterion 93).
- **Item part** of the unfolded Circular row (the `0139` item part, under a hairline, while a selected item runs in it): the 12 px muted readout "Centroid" or "Own centre"; with an own centre the 28 px `RotateCcw` button "Reset centre" (tooltip the same), one step "Reset centre". Delete or Backspace on the current handle does the same.

### 21.8 Guide line look (criterion 89)

Operations view only: the guide line in the thread colour, 1 device px, dashed 8 on 4 screen px, over a 3 device px thread casing (E1), drawn after the stitches so it stays visible over the fill. It cannot read as Not assigned (1 px dashed `--lane-line`, 4 on 3, grey, no casing) or as Running (stitches 0.4 mm, dashes at true stitch length). Measured: the thread on its casing is at least 3.36:1 (17.2). Not drawn in the Toolpath view (it is not sewn). In the normal view the guide line is the item's own stroke.

### 21.9 Texts

Warn checks (criterion 82): "Guided 1: 1 item has several guide lines; the first is used." (60), "Guided 1: 2 items have no guide line; sewn as tatami." (53).

### 21.10 Decisions for veto (Proposal)

- **E32** Glyphs: Contour nested squares, Guided dashed arcs, Meander a square wave, Circular a spiral, Gradient thinning dashed rows.
- **E33** One fill block (Expand, End row spacing switch, Underlay switch with four fields) at the end of every fill row.
- **E34** Meander tiles in an inline list with previews drawn from the tile data.
- **E35** Circular centre: the Parameter handle, no snap or readout; Reset centre in the item part and by Delete.
- **E36** Guide line: thread colour, 1 device px, dashed 8 on 4 over the thread casing, Operations view only.

### 21.11 Mismatches for the product owner

- **M11 (criterion 88):** the seed button is named "Re-roll seed" (`Dices`), the one name of every seed button (design system); please read "New seed" as that button. Its undo step stays "New seed".
- **M12 (criterion 85):** Gradient has no Expand (not listed); fine, but say so, since every other fill has it.

## 22. Slice 8: fabrics (criteria 94 to 104)

ux-engineer, 2026-11-30 (Frage 418 A). The laser's Materials tab (`0112` 7) and material model hold; one implementation with the laser's tab and the Machines tab. No new token or colour.

### 22.1 Fabrics tab (criteria 94 to 96)

- **Strip entry** in the Materials tab's place (after Operations, before Machines): Lucide `Shirt` (unused so far), name and tooltip "Fabrics"; only on embroidery pages. Header "Fabrics" with the Embroidery chip.
- Top to bottom: **New fabric** (the "New material" button, 244 x 28), the list.
- **New fabric form** (the `0112` 7.2 form): **Name** only (228, default "Fabric <N>", 1 to 60 characters), Cancel and Add. Add makes an own fabric with Woven cotton's values (M13), selected and unfolded, focus on Fill density; one step "Add fabric".
- **Rows** (`MaterialRowView`, 40 px, 48 coarse): built-ins first in criterion 96's order, then the maker's own in their own order (Up, Down and drag as Materials). Line 1: name, the Machines tab's **Duplicate** button (`Copy` 16 px, tooltip "Duplicate", name "Duplicate <name>", Ctrl+D; makes "<name> copy", unfolded, its name in rename; one step "Duplicate fabric"), then on own rows the library sync toggle (`0116`) and the armed trash. Built-in rows have no rename, sync toggle, trash or arrows. Line 2 (11 px muted): "<stabiliser> · fill 0.40 mm · satin 0.40 mm" ("No stabiliser" for None).
- A press unfolds the row (one at a time, as Materials). Rename by F2 or double-click (one step "Rename fabric").
- **Delete armed:** "Press again to delete Knit copy. Pages keep its values." (55; a long name is cut with an ellipsis so the text keeps 70 characters, whole in the tooltip and accessible name); second press one step "Delete fabric"; pages that use it go to the stored state of 22.3.
- **Damaged and newer records:** as `0028` 10.4: "Damaged fabric" with the reason on line 2, "Needs a newer Curvyo"; not in the pick.

### 22.2 Unfolded fabric (criterion 95)

Own fabric, body indented 8 px, 228 px, Value fields as 18.4:

1. **Fill density** (112, "mm") + **Satin density** (112, "mm").
2. **Pull compensation** (112, "mm").
3. `PanelSwitch` **Fill underlay**.
4. Heading **Satin underlay**, then three `PanelSwitch` rows **Centre walk**, **Contour**, **Zigzag** (the Satin column's words; none on means none).
5. **Stabiliser** strip (`PresetStrip`, 2 x 2): "None" \| "Tear-away", "Cut-away" \| "Wash-away".
6. `PanelSwitch` **Topping**.

Each change one step "Edit fabric", reachable by undo only in its session (`0028` criterion 32). **Built-in fabric:** the same order as plain lines (label left 12 px muted, value right 13 px tabular, the Machines tab built-in look): "Fill density 0.40 mm", "Satin underlay Centre walk + Zigzag", "Stabiliser Cut-away", "Topping Off"; no fields.

### 22.3 Fabric pick on the page (criteria 97, 100)

- In the Document tab's Machine group, directly under the **Work area** pick, the same component: label "Fabric: <name>" ("Fabric: No fabric" by default), inline list "No fabric", the built-ins, then the own fabrics; damaged ones are not listed. A pick is one step "Use fabric".
- **Missing fabric** (deleted or not on this computer): the Machine group's state row pattern under the pick: "Fabric not in your library" (12 px) with the 28 px `BookmarkPlus` button "Save to library" (one step), as "Not in your machines" with Save as machine. The pick keeps the stored name.

### 22.4 Operation rows with a fabric (criterion 98)

- A field that takes the fabric's value shows it plainly. A **typed** value is the laser's override: under the field the `0028` 8.4 line "Fabric 0.40" (11 px muted), and on line 3 the value gets " typed" ("0°, 0.30 mm typed, 3 mm"). A switch the maker turned against the fabric gets the line "Fabric: on" or "Fabric: off" under it.
- **Reset to fabric**: the text button under the row's last field (the CNC "Reset to tool" look, `0161` N5), shown only while the row has an override; one step "Reset to fabric".

### 22.5 Output group (criterion 99)

The first line of the Output group, above the checks: `Shirt` 12 px muted, then the text 12 px ink: "Fabric: Knit (T-shirt). Cut-away stabiliser." (44), ", topping" added when on ("Fabric: Towel (terry). Tear-away stabiliser, topping." 53), "No stabiliser." for None. Not a check: no warn colour, no focus, no press. A long own name is cut with an ellipsis so the line keeps 70 characters; the tooltip holds it whole. No line with "No fabric".

### 22.6 Decisions for veto (Proposal)

- **E37** Fabrics tab icon `Shirt`; Duplicate on every row, built-ins read-only plain lines.
- **E38** A new fabric starts from Woven cotton's values.
- **E39** Fabric pick under the Work area pick; missing state as the Machine group's state row.
- **E40** Override lines "Fabric 0.40" and "Fabric: on/off"; Reset to fabric only while an override exists.
- **E41** The fabric information line heads the Output group.

### 22.7 Mismatches for the product owner

- **M13 (criterion 94):** a new own fabric's values are not stated; Proposal E38 (Woven cotton's).
- **M14 (criterion 94):** "Copy" is the Machines tab's Duplicate (same glyph, name "Duplicate", Ctrl+D), so every library copies the same way; the copy's name stays "<name> copy".

### 22.8 Implementer checklist (slices 5 to 8)

- Glyphs of 20.1 and 21.1 in TSX and render-core; the Operation group's row 1 and row 2 with its expander and stored state (20.2).
- Rows and unfolded rows of 20.5, 21.3 and 21.4; Pattern pick with data previews; Re-roll seed; Circular handle and item part; guide line look.
- Fabrics tab from the Materials tab component; Fabric pick and its state row; override lines and Reset to fabric; the Output group line.

## 23. Slice 9: stitch order and direction (criteria 105 to 117)

ux-engineer, 2026-11-30 (Frage 423 A). The laser's start and direction model of `0139` is reused: its item part (3.2), start marker (5.2) and Operations-view chevron (6.1), one implementation. No new token or colour.

### 23.1 Sewing direction on the canvas (criterion 105)

Operations view, while an item is selected (at most 50 items, not during a transform drag, the `0139` handle limits), drawn from the job's needle points:

- **Line kinds:** a **start dot** (6 px ink disc, 1.5 px white casing) at the first needle point of the item's block; the `0139` 6.1 **chevron** (open, ink, 5 px arms, white casing) every 96 screen px along the sewn path, pointing the way the needle goes, and one at the last needle point. Satin and Satin column: along the centre line between the rails, not on the zigzag. A path under 48 screen px: the dot only.
- **Closed line:** the start marker of 23.3 stands at the entry; no dot under it (one mark per point).
- **Fills:** the Start and End markers of 23.4 mark entry and exit; no chevrons inside the area (they would sink in the rows; M15).
- **Toolpath view:** an arrowhead at every block start, always (the `0029` 4 look, as built for paths). Jumps, trims and colour changes stay Toolpath-only (criterion 113).

### 23.2 Item part (criteria 106 to 108)

The `0139` 3 item part, last in the unfolded row of an embroidery operation (the row reads: kind fields, the fill block, a hairline and the Order block of 23.5, a second hairline and this part), while a selected item runs in it (heading as `0139` 3.1). Rows, each only where it applies:

1. **Start** (closed lines and fills): readout "Automatic" (muted), "Set", "Set on 2 of 3 items"; while any start or end is set, the outline button **Automatic** (name "Automatic start"), which returns starts and ends of the selected items: one step "Automatic start".
2. **End** (Tatami, Guided, Meander, Gradient): readout only, "Automatic" or "Set".
3. **Direction** (line kinds, open and closed): the built full-width pill under the muted label, "Automatic" | "As drawn" | "Reversed"; one step "Direction". On a Satin column it reverses both rails.

### 23.3 Start marker on closed lines (criterion 107)

The `0139` 5.2 triangle (set: solid `--accent`; Automatic: white with a 1.5 px `--accent` ring, resting where the needle enters), tip along the sewing direction; drag along the path, node snap 8 px, Alt suspends, readout "Start · 12.50 mm"; release "Move start point"; Delete or Backspace on a set marker "Automatic start". **Difference (E42):** the Automatic marker shows whenever the item is selected, in the normal and the Operations view; embroidery has no Tabs toggle (the Select bar's row 1 is 321 of 324 px). Not in the Toolpath view.

### 23.4 Fill Start and End markers (criterion 108)

- **Start**: the 23.3 triangle, its tip along the first row's direction (the fill angle). **End**: a 9 px square (E43). Kind is shape: neither can read as the round Parameter handle of the Circular centre (21.7).
- Set: solid `--accent`; Automatic: white with a 1.5 px `--accent` ring at the job's real entry or exit point. Hit radius 12 px, cursor `pointer`.
- Drag freely inside the area or on its edge; outside the area the marker holds at the nearest area point. No readout (as the Circular centre). Release one step "Move start point" or "Move end point"; the item redraws on every pointer move (criterion 117).
- Delete or Backspace on a set marker returns it to Automatic: "Automatic start" or "Automatic end" (M16).
- Contour and Circular: Start only. Shown in the normal and the Operations view, not in the Toolpath view, during transform drags, beyond 50 items or on an area under 48 screen px.

### 23.5 Operation settings (criteria 109 to 111)

After the kind fields and the fill block of every embroidery unfolded row, before the item part (23.2), under a hairline, heading **Order** (the fill block's heading look, 11 px semibold muted):

1. **Order** `PresetStrip` 2 x 2: "Nearest" \| "Drawing order", "Right to left" \| "Left to right".
2. **Travel** `PanelSwitch` (fills only).
3. **Trim after** strip, one row of three: "Automatic" \| "Always" \| "Never".
4. **Ties** `PanelSwitch`.

Each change one step "Edit settings"; several selected rows take it together (built). No line under any of them. Line 3 unchanged.

### 23.6 Output group: Trim over (criterion 111)

Under the machine line and the fabric line, above the checks: **Trim over** Value field (228, "mm", bar end 50); one step "Edit settings". Validation "Trim over is 1 to 50 mm.". The total's trim count follows (built).

### 23.7 Views (criterion 113)

Travel stitches are stitches: drawn in the thread colour with its casing, no own look. Everything else as 17 and 6.

### 23.8 Decisions for veto (Proposal)

- **E42** Automatic start markers show whenever the item is selected (no Tabs toggle on embroidery pages).
- **E43** Fill Start a triangle along the first row, End a square; no readout.
- **E44** Start dot and chevrons every 96 screen px on selected line items; none inside fills.
- **E45** One Automatic button resets starts and ends; End has a readout only.
- **E46** Order, Travel, Trim after and Ties under one "Order" heading at the end of the row.
- **E47** Trim over in the Output group under the machine line.

### 23.9 Mismatches for the product owner

- **M15 (criterion 105):** "arrowheads along the path" holds for the line kinds; on fills the Start and End markers show entry and exit (E44). Please word it so.
- **M16 (criterion 108):** the undo names list only "Automatic start"; Delete on a set End marker needs "Automatic end". Please add it.

### 23.10 Implementer checklist

- Start dot and chevrons on selected line items (Operations view); block-start arrowheads in the Toolpath view.
- Item part rows Start, End, Direction; Automatic button.
- Closed-line start marker with the Automatic marker always shown; fill Start triangle and End square.
- Order block (Order strip, Travel, Trim after, Ties); Trim over in the Output group.

## 24. Slices 10 and 11: formats and the Licences view (criteria 118 to 133)

ux-engineer, 2026-11-30 (Frage 424 A). The format pick follows `0029` P23 and the CNC dialects (`0161` 22.1); the Licences view uses the canvas area's side pane (`0077`, `0152`). No new token or colour.

### 24.1 Output pick in the Machines tab (criteria 118, 128)

- Own embroidery machine: the Origin pick's component (`InlinePickList`, full width x 28) after the work-area fields, label "Output: DST", accessible name "Output format"; rows (name, then the maker as detail): **DST** Tajima, **JEF** Janome, **EXP** Melco, **PES** Brother; slice 11 adds **VP3** Pfaff, **XXX** Singer, **U01** Barudan. One step "Edit machine".
- Built-in W6 EU7: plain line "Output DST". Row line 2 "150 × 250 mm · PES".
- The page: Output group machine line "My EU7 · PES" (its `…` Edit machine button reaches the pick); Export with "<project> - <page>.pes" and the file type "Brother PES" ("Janome JEF", "Melco EXP", "Pfaff VP3", "Singer XXX", "Barudan U01"); notice as built.
- Thread colours: the row swatch stays the operation's colour; JEF and PES write the nearest chart colour without a notice or a second swatch (E48). The PEC label is not shown.

### 24.2 Licences view (criterion 124)

- **Opener:** in the File tab, at the right of the last line "Curvyo <version>", a text button **Licences** (the `text-link` look, 12 px); both builds. Like the Preview and Browse openers it is a toggle: `aria-pressed` while the pane shows Licences, a second press closes it.
- **Pane:** the canvas area's one side pane (`0077` rows "Pane": split 35 %, divider, Full view, Close, Escape closes and returns focus to the opener), `role="region"` "Licences"; it replaces Font preview, Page preview and Library browser as they replace each other. View state: share, full, chosen entry.
- **Header** (one 28 px row): "Licences" 13 px semibold, Full view, Close.
- **From 560 px of pane width:** a 216 px list column (the Library browser facet column look) with one 40 px row per entry, line 1 the name 13 px ("Curvyo", "Ink/Stitch", "pyembroidery"), line 2 the licence 11 px muted ("AGPL-3.0-or-later", "GPL-3.0-or-later", "MIT"); `role="listbox"` "Licences", one Tab stop, Up, Down, Home, End. **Under 560 px:** a three-segment radiogroup row above the text instead.
- **Text part** (own scroll, `role="document"`, focusable, 16 px padding): the name 16 px semibold; plain 12 px lines "Licence GPL-3.0-or-later", "Source https://github.com/inkstitch/inkstitch", "Commit <hash>" (monospace); Ink/Stitch also the heading "Ported files" and one file per line (12 px monospace); pyembroidery its copyright line; then the full licence text in 12 px monospace, `white-space: pre-wrap`, at most 80 characters wide, so its own line breaks stay. Addresses are selectable plain text, not links: the view fetches and opens nothing (E49).
- No loading state (generated at build time); works offline.

### 24.3 Decisions for veto (Proposal)

- **E48** No palette swatch or notice for JEF and PES colour mapping.
- **E49** Licences in the side pane, opened from the File tab's version line; addresses as plain text.
- **E50** File types named by maker and format ("Brother PES").

### 24.4 Mismatch for the lead

- **M17 (brief "format choice in the Output group"):** criterion 118 puts the pick on the machine, as the CNC dialects and the laser's P23; these notes follow the spec. A pick in the Output group would let one machine write different formats per page; if the customer wants that, it is a spec change.

### 24.5 Implementer checklist

- Output pick with four, then seven formats; built-in plain line; export names and file types.
- Licences opener, side pane with list or radiogroup, text part with monospace licence text.

## 25. Slice 12: read embroidery files (criteria 134 to 145)

ux-engineer, 2026-12-01 (Fragen 432 A, 424 A). The one Import of `0058` and `0024`, its busy state, drop and notices are reused. There is no new button, dialog or token.

### 25.1 Picker and drop (criterion 134)

- **Picker filters**, in this order:
  - "Drawings and images (...)", unchanged.
  - "Embroidery files (*.dst, *.jef, *.exp, *.pes, *.vp3, *.xxx, *.u01)", new.
  - "All files".

  Amends the design-system row "Import button".
- **Drop:** an embroidery file dropped on the canvas imports like a picked one. On an embroidery page the file's origin rule (criterion 136) wins over the drop point. On other pages the drop point is the centre, as `0058` (E51).
- **Busy and notices:** as `0024`. From 1 MiB, "Importing poster.dst..." shows in the notice slot. "Nothing in poster.dst could be imported." shows as status for 3 s. There is no message after a success or after a partial read (criterion 139).

### 25.2 What appears (criteria 135 to 137)

- **Layers tab:** one new layer on top, named after the file, active. Its groups are "Colour 1", "Colour 2", ... (or the VP3 thread names) in file order. All groups are selected with the Select tool, as `0058`.
- **Operations tab (embroidery page):** one Manual row per colour block, appended folded after the existing rows. Each is named "poster 1", "poster 2", ... with the block's thread swatch. Line 3 is as built for Manual. The list scrolls to the first new row; focus stays on the canvas.
- **One step** "Import embroidery" takes back the layer and every new row.
- **Too large:** a design larger than the work area gets the built check of criterion 4. Nothing moves.

### 25.3 Thread colours for DST, EXP and U01 (criterion 138)

Eight fixed colours, used in this order and repeated. The order is chosen so that neighbours differ in hue and in lightness. Each is drawn over the E1 thread casing.

| # | Colour | Hex | Contrast to white | Contrast to ink (`#3A3A3F`) |
|---|---|---|---|---|
| 1 | black | `#1A1A1A` | 17.4 | 1.54 |
| 2 | red | `#C62828` | 5.62 | 2.01 |
| 3 | blue | `#1565C0` | 5.75 | 1.97 |
| 4 | gold | `#F9A825` | 1.97 | 5.74 |
| 5 | green | `#2E7D32` | 5.13 | 2.21 |
| 6 | orange | `#EF6C00` | 3.08 | 3.67 |
| 7 | purple | `#6A1B9A` | 9.39 | 1.20 |
| 8 | teal | `#00838F` | 4.52 | 2.50 |

Every colour reaches 3:1 or better against its casing: the white casing for 1, 2, 3, 5, 7 and 8, and the ink casing for 4 and 6, by the E1 rule (E52). These are data, not tokens.

### 25.4 Decisions for veto (Proposal)

- **E51** A dropped embroidery file on an embroidery page is placed by its own origin, not at the drop point.
- **E52** The eight fallback thread colours of 25.3, black first.
- **E53** The new rows are appended folded; the list scrolls to the first; focus stays on the canvas.

### 25.5 Implementer checklist

- The filter row "Embroidery files"; drop routing by extension.
- Layer, groups and paths; Manual rows; one step; the fallback colours.

## 26. Slice 13: patterns (criteria 146 to 157)

ux-engineer, 2026-12-01. Written for Frage 509 at its default A. If the customer answers otherwise, 26.7 goes. Sections 17, 20.2, 21.3 and 23.5 hold. There is no new token or colour.

### 26.1 Glyphs (criterion 146)

Grid and rules as 18.1, ink.

| Kind | Glyph |
|---|---|
| Pattern stitch | a 1.5 px line from (1, 12) to (15, 12), with three open 1.25 px diamonds standing on it, centred at x = 4, 8, 12: top (x, 5.5), right (x + 2, 8.5), bottom (x, 11.5), left (x − 2, 8.5). A motif repeated along a line |
| Cross stitch | four X's of 1.25 px in a 2 x 2 grid of 6 px cells from (2, 2) to (14, 14), each inset 1 px: (3, 3)–(7, 7) and (7, 3)–(3, 7), and the same moved by 6 in x, in y, and in both |
| Tartan | a 1 px square (1.5, 1.5)–(14.5, 14.5); inside it, vertical stripes 2.5 px wide at x = 5.5 and 1 px wide at x = 11, and horizontal stripes 2.5 px at y = 5.5 and 1 px at y = 11, edge to edge. A plaid |

### 26.2 Select bar: row 2 becomes two lines (criterion 146)

**Amends 20.2 and the design-system row "Operation group row 2".**

- Row 1 is full (321 of 324 px), so the three new kinds go to row 2.
- Eleven kinds take 11 x 28 + 10 x 4 = 348 px, more than the 308 px inner width. At most nine fit on one line.
- Row 2 therefore has **two lines, one per family**:
  - Line kinds: Manual, Zigzag, E-stitch, Ripple, **Pattern stitch** (5 kinds, 156 px).
  - Fills: Guided, Meander, Circular, Gradient, **Cross stitch**, **Tartan** (6 kinds, 188 px).
- Both lines are narrower than the entered-group row 1 (220 px), so the entered-group bar uses the same two lines. The "five kinds per line" wrap of 20.2 goes (E54).
- One `role="group"` "More stitch kinds" holds both lines. Tab and arrow keys run through them in reading order. Lines are 4 px apart.

### 26.3 Motif (criteria 147, 149, 153)

- **Motif row** (28 px, full width), in the Pattern stitch row and in the Fill pattern group:
  - At the left: "Motif: Path 12" (12 px ink). The name is a text button, underlined, that selects the motif item on the canvas (the check-name rule, `0029` P15). With no motif set, the row reads "No motif" in muted text.
  - At the right: **Set motif**, the `0113` outline text button.
  - While a motif is set, a 24 px `X` button "Clear motif" sits after Set motif; one step "Clear motif".
  - The name is cut first with an ellipsis.
- **Set motif** takes the one selected path: one step "Set motif".
  - When the selection is not one path, the button is greyed in place (`aria-disabled`, with a two-line tooltip giving the cause), the `0125` pattern (E55). Causes: "Not one path selected"; for Pattern stitch also "Not an open path".
  - A path that runs in this operation leaves it in the same step, because a motif is not sewn by its own operation.
  - Repeat length takes the motif's length (clamped) in the same step.
- **Motif look:** shown while its operation's row is unfolded, in the normal and the Operations view (not the Toolpath view).
  - The look: `--accent`, 1.5 device px, round dots 1.5 on 3 screen px, over a 3 device px `--selection-casing`, along the motif path, drawn over the item's own style.
  - It cannot be confused with the guide line (thread colour, dashes 8 on 4), with Not assigned (grey, 4 on 3) or with a selection (solid) (E56).

### 26.4 Pattern stitch row (criteria 147, 148)

- After the Thread pick: the Motif row; **Repeat length** (112, "mm") + **Width** (112, "%"); **Stitch length** (112, "mm"). Then the Order block (23.5) and the item part (23.2).
- Line 3: "4 mm, 100 %, 2.5 mm". With no motif: "No motif: running stitch" (criterion 147).
- Validation:
  - "Repeat length is 1 to 50 mm."
  - "Width is 10 to 400 %."
  - "Stitch length is 1.0 to 10.0 mm."

### 26.5 Fill pattern group (criterion 149)

- In every fill row, after the fill block (21.3), under a hairline, heading **Fill pattern**. Meander's tile pick is already labelled "Pattern", so the heading keeps the two apart (E57). Gradient has no fill block, so the group comes after its own fields.
- Content:
  - The Motif row.
  - While a motif is set: **Spacing X** (112, "mm") + **Spacing Y** (112, "mm"), then the **Mode** strip "Add" \| "Shift" (two 112 px cells).
  - Values are kept while hidden.
- Line 3 ends with ", pattern" while a motif is set.
- Validation: "Spacing X is 2 to 200 mm.", "Spacing Y is 2 to 200 mm.".

### 26.6 Cross stitch row (criterion 150)

- After the Thread pick:
  - **Cell** (112, "mm") + **Angle** (112, "°").
  - **Coverage** (112, "%") + **Repeats** (112, "×").
  - **Method** strip "Full X" \| "Half" \| "Upright", with accessible names "Full X", "Half (/)" and "Upright (+)".
  - Then the Order block with Travel (a cross stitch takes areas).

  There is no fill block.
- Line 3: "3 mm, Full X, 50 %".
- Validation:
  - "Cell is 1 to 10 mm."
  - "Angle is 0 to 89°."
  - "Coverage is 1 to 100 %."
  - "Repeats is 1 to 3."

### 26.7 Tartan row and the sett (criterion 151; Frage 509 A)

- **Row swatch:** up to four equal vertical bands of the sett's colours, in first-appearance order. The ring keeps the built colour-change fill (E58).
- **No Thread pick:** the sett holds the colours.
- **Sett** heading (11 px semibold muted), then `role="list"` "Sett", one 28 px row per stripe:
  - A 20 px colour swatch button, named "Stripe 2 colour, red". It unfolds the built inline Thread picker under the stripe row (no popup; Escape closes).
  - 8 px, then **Width** (112, "mm").
  - At the right, the armed trash of `0081` (the row turns `--destructive-soft`; press again). The last stripe has no trash.
  - Reorder as the Materials list: drag a row (drop line and ghost), or Alt+Up / Alt+Down from any control of the row.
- **+ Stripe** (the `0113` outline text button, "Stripe") adds a copy of the last stripe and moves focus to its swatch.
- Every add, remove, move, colour and width change is one step "Edit sett".
- A new Tartan operation starts with red `#C62828` 10 mm and black `#1A1A1A` 5 mm (the spec's test sett) (E59).
- After the sett: **Symmetric** `PanelSwitch`; **Angle** (112, "°") + **Row spacing** (112, "mm"); **Stitch length** (112, "mm"); then the Order block with Travel.
- Line 3: "3 colours, 0°, 0.6 mm".
- Validation:
  - "Width is 0.5 to 100 mm."
  - "Angle is 0 to 179°."
  - "Row spacing is 0.2 to 5.0 mm."
  - "Stitch length is 1.0 to 10.0 mm."

### 26.8 Views and output (criteria 151, 153)

- The stitches are drawn as built (section 17).
- In the Toolpath view, a Tartan run counts as one colour block per sett colour. The play-bar readout "■ 2 of 5" and the colour-change rings count them as any colour change does.

### 26.9 Decisions for veto (Proposal)

- **E54** Row 2 has two lines, line kinds then fills, also in the entered-group bar.
- **E55** Set motif is greyed with a cause, not hidden: it is the only way to set a motif.
- **E56** Motif look: accent dots over a white casing while the row is unfolded.
- **E57** The heading "Fill pattern"; a Clear motif button.
- **E58** The Tartan row swatch shows up to four sett colours; Tartan has no Thread pick.
- **E59** The default sett is red 10 mm and black 5 mm; + Stripe copies the last stripe.

### 26.10 Implementer checklist

- Three glyphs; row 2 in two lines.
- The Motif row, Set and Clear, and the motif look.
- Pattern stitch, Cross stitch and Tartan rows; the sett list (swatch, width, armed trash, reorder, + Stripe); the Fill pattern group in every fill.

## 27. Slice 14: lettering (criteria 158 to 169)

ux-engineer, 2026-12-01. Written for Frage 511 at its default A. Section 8 holds: no font control is added to the embroidery page; the Text tool and the Fonts tab are unchanged. Reading order and routing need no UI: the Toolpath view shows them.

### 27.1 Satin column on TrueType text (criterion 159)

- **Max width** (112, "mm") after Pull compensation. It is shown while the operation holds a TrueType text, and the value is kept otherwise, because two-rail columns ignore it (E60). Validation: "Max width is 1 to 12 mm.".
- **Too-wide letters:** a warn check in the Output group, "Satin column 1: letters wider than 8 mm are sewn at 8 mm." (57). The operation name unfolds its row (`0029` P15). The spec's ": use a fill" is a tip (M18).

### 27.2 Ink/Stitch font text in an operation (criterion 163)

- **Line 3** reads "Font's own stitches" when every item of the operation is a text in an Ink/Stitch font. With other items mixed in, line 3 is as built, and the operation's numbers stay shown because they sew those items (E61, M18).
- **Size check:** a warn check, "Text outside the font's sizes (75 to 150 %).". "Text" is the text button that selects those texts.

### 27.3 Adding an Ink/Stitch font (criterion 161)

- The Fonts tab's **Add font** stays a file picker. It already takes `.zip` (`0083`), so an Ink/Stitch font folder is taken **as a zip of the folder** or **dropped as a folder** on the tab body (the built drop outline). Neither adds a new button or a folder dialog (E62, M18).
- **Notices:** the built Action notice under Add font.
  - Accepted: "Abril.zip: 1 font added.".
  - Refused: "Abril.zip: its licence (CC BY-NC 4.0) does not allow it in Curvyo." The name is cut at 24 characters, the line is at most 70.
  - A folder without a licence file: "Abril: no licence file. Nothing was added.".
- **Library row:** an Ink/Stitch font carries the built tag **Embroidery** (the `0075` tag look), so the tag strip can filter for it. It needs no other mark (E63). Its preview (`0077`) and the font pick draw its glyph shapes (criterion 162).
- **Starter set:** listed with the built-in fonts. In the Licences view (24.2) it is one list row, "Ink/Stitch fonts", after Ink/Stitch. Its text part lists each font with its licence, source path and commit, then each distinct licence text once (E64).
- **Missing font:** the built `0075` fallback and its notice.

### 27.4 Decisions for veto (Proposal)

- **E60** Max width is shown only while the operation holds a TrueType text.
- **E61** "Font's own stitches" only when all of the operation's items are Ink/Stitch texts.
- **E62** An Ink/Stitch folder is added as a zip or by dropping the folder.
- **E63** The automatic tag "Embroidery" on Ink/Stitch fonts.
- **E64** One Licences row for the whole starter set.

### 27.5 Mismatches for the product owner

- **M18:**
  - Criterion 159: "the row shows the warn line ...: use a fill" is a tip in a row. Proposal: a warn check stating the state, as in 27.1.
  - Criterion 163: "its row's third line reads 'Font's own stitches'" fails when the operation also holds other items. Proposal: E61.
  - Criterion 161: "Add font takes a folder" does not fit a file picker. Proposal: E62.

### 27.6 Implementer checklist

- Max width with its visibility rule; the two warn checks; line 3 for Ink/Stitch text.
- Zip and folder drop for Add font; the notices; the Embroidery tag; the Licences row.

## 28. Slice 15: stitch font catalogue (criteria 170 to 182)

ux-engineer, 2026-12-02. Written for Frage 513 C and 512 B, ADR 0100 (EM63 to EM71). Everything is the `0138` Online section, the `0152` browser and the `0083` Info mode with one new item kind, **Font**; the Fonts tab and the Text bar get no new control. No popup, no hint label, no success notice, no toast. **(Proposal)** items are vetoable at the demo (E65 to E72, section 28.9). The customer asked for previews "in the font manager's quality": they are the `0077` tile's look (white card, the face's own glyphs large and ink, a quiet skeleton while loading).

### 28.1 The ready entry and the rows in the Library tab (criteria 175, 176)

- **Ready entry:** a second row in the Online group directly under the Curvyo catalogue's, the same anatomy (32 px, `Globe` at 55 %, name "Curvyo stitch fonts" muted, outline text button **Add** 24 x 52, tooltip line 2 muted "raw.githubusercontent.com"). Nothing is fetched while it is only offered. Added, it is a Git catalogue row (`GitBranch`) whose state text counts what it holds ("84", `0138` 4); Remove brings the ready entry back.
- **Font row** (under the source, once fetched): 52 px like a template row, with a 16 px `Type` glyph where the template thumbnail is (E65: the tab fetches no previews; the previews are the browser's). Line 1 the name 14 px; line 2 12 px muted: the licence name as the `0138` link cell, " · ", author, " · ", size ("450 KB", the `.ttf` and the zip together). Nothing else on the row: no tag, no star.
- **Action slot** (right, 56 px, one of): **Install** (outline text button 24 px); `LoaderCircle` 14 px in the button's place after 150 ms while it runs, `aria-busy`; **Installed** (`Check` 14 px and the word, 12 px muted, not a button); **Update** (outline text button 24 px). Install and Update are Tab stops; Enter or Space presses. The row's own press does nothing (a font has no pages to expand).
- **Failure:** line 2 becomes `CircleAlert` 14 px `--destructive` and the reason, 12 px muted: "Does not match its catalogue entry." (`0138` 8; nothing was added), "Offline.", "Could not be installed." The button stays and tries again.
- **Accessible name:** "Abril Fatface, stitch font by Jane Doe, licence OFL 1.1, 450 kilobytes, not installed" (last part "installed", "update available", "no longer in the catalogue").
- **No longer in the catalogue** (criterion 179): an installed font whose origin names this source but whose path is missing from the fetched index keeps a row under the source: line 2 reads "No longer in the catalogue", the action slot shows Installed. It is the only case where a row exists without an index entry (E69).

### 28.2 Font tiles in the browser (criteria 175, 177)

Facets, sort, search, Size, keys and states are `0152`, unchanged; the Source row "Curvyo stitch fonts" and the Category list from the fonts' tags are the only additions. Colour and Customizable follow the existing rule for items without colour data. The Sets view gets the group "Curvyo stitch fonts" under the Curvyo catalogue's, its card (`GitBranch`, name, "84 fonts"; "12 templates · 84 fonts" when both kinds are in one index); the ready entry card says "Not added".

- **Tile:** the `0152` tile (S + 16 wide, S x S preview, name line 12 px, meta line with the licence chip first, then "Curvyo stitch fonts" 11 px muted); tooltip line 1 the name, line 2 "Curvyo stitch fonts · OFL 1.1 · Jane Doe · 450 KB". Accessible name "Abril Fatface, Curvyo stitch fonts, OFL 1.1, installed".
- **Preview, the maker's sample empty** (the Font preview's sample field, `0077`; the browser has no sample field of its own): the **specimen** drawn as inline SVG from the checked bytes with `fill="currentColor"` in `--toolbar-icon`, fitted to the width with 8 px side margins and centred, aspect kept, never taller than the preview. It is a picture of the font, sharp at every Size, and needs no `.ttf`.
- **Preview, a sample typed:** the sample set in the font's `.ttf` as the `0077` tile sets it: one line, left aligned at 8 px, cut hard at the preview's right edge (no "…"), ink `--toolbar-icon`, em = S / 4, vertically centred. The specimen shows until the `.ttf` is checked and read, then the sample replaces it in place (same box, nothing moves). The `.ttf` of a visible tile is fetched only while a sample is typed (E66).
- **Loading:** the `--tile-skeleton` bar of `0152` 6.2 until the specimen is there; never another font's glyphs.
- **State chip** (bottom right inside the preview, the page-count chip's look: 16 px, `--panel-bg`, 1 px `--tile-edge`): installed `Check` 12 px; update available `RefreshCw` 12 px and the word "Update" from S 128 up; accessible name and tooltip "Installed" / "Update available". Not installed: no chip. Under 96 px the icon only.
- **Press model:** a press selects; **double-click or Enter opens the font's place** (28.4), the way a multi-page document opens its pages. Nothing installs by a double-click or a key (a download is the maker's explicit act, E67). No drag: a font has no drop target.
- **No longer in the catalogue** (28.1): the tile draws the installed `.ttf` as `0077` does (the name in its own face, em from S); its meta line is the licence chip and "No longer in the catalogue", the source word dropped.

### 28.3 Detail bar (criteria 176, 179)

- Box 96 x 96 (narrow 72): the specimen, as the tile at that size. Line 1 name 14 px; line 2 "Curvyo stitch fonts" (the place); line 3 the licence link · author (the **new** licence while an update is on offer: the licence line is the one thing the maker reads before Update); line 4 12 px muted: "450 KB · 92 glyphs · Not installed", or "Installed", "Update available", "Update available · licence was MIT" (only when it changed), "No longer in the catalogue".
- **Buttons** (right, stacked 4 px, outline text 28 x 112; narrow 28 px icon buttons): **Install** (`Download`) or **Update** (`RefreshCw`) when it applies, then **Show stitches** (`Spool`), the font's second level. While Install runs the button shows `LoaderCircle` in place of its label. Done: the button is not drawn, line 4 reads "Installed", no notice. Failure: line 4 is `CircleAlert` and the reason of 28.1; the button stays. They act on the current tile (hidden, not disabled, while a different tile is hovered, `0152` U16).
- Update replaces the files in place; the texts keep their font (criterion 179). No Remove here: Remove is the Fonts tab's inline-confirm trash (E67).

### 28.4 The font's place (Show stitches; criterion 177)

A place of the browser as the Hosting guide is: Back "Back to all items", one scroll region (`role="region"`, "Font <name>", `tabindex="0"`), 16 px padding, content at most 640 px wide; subject line "Abril Fatface · Curvyo stitch fonts". From the top:

1. The specimen on a white card (`--tile-bg`, 1 px `--tile-edge`, 8 px radius, 16 px padding) at the content width, in `--toolbar-icon`.
2. 12 px below, the **stitch preview** PNG on its own white card, the same width (1200 x 300, shown at 2x when the width allows, never scaled above 1200), `alt` "Abril Fatface sewn in its own stitches". While it loads: the skeleton bar. It is fetched when the place opens, not for tiles.
3. 16 px below, a `dl` as Info's (label column 96 px 14 px muted, value 14 px, selectable): **Licence** (name as link), **Font licence** (only when `underlying_licence` is present, e.g. "OFL 1.1"), **Author**, **Credit** (the text, wraps), **Glyphs**, **Sizes** ("75 to 150 %"), **Files** ("450 KB and 38 KB"). Rows without a value are not drawn.

Escape and Alt+Left go Back first (`0152` 11). A font that cannot be fetched: line "Offline." or the reason in place of the images, 14 px muted, 24 px from the top.

### 28.5 An installed catalogue font in the font lists (criteria 176, 178)

- **Once.** One family row in Curvyo fonts (the entry keyed by the `.ttf`), in the Fonts tab, the preview tiles (`0077`), the Text bar's font pick and Document Fonts: nothing lists it twice and nothing marks it as two files. It is an ordinary outline family: the name in its own face (the `.ttf`), star, tags, Remove trash. Remove is `0081`'s inline confirm unchanged ("Press again to remove Abril Fatface from Curvyo fonts."); both files go, the browser's tile is Install again.
- **Tag Embroidery:** one built-in tag "Embroidery" (E72) on every Ink/Stitch font, catalogue or added (E63 of slice 14; criterion 176's "Stitches" is the same tag, M19). A built-in strip cell (no Rename, no Delete), order All, Favourites, Cuttable, Single line, **Embroidery**, Script, Sans, Serif, Initials, then own A to Z; chip order the same (Embroidery third among the production tags, so it stays out of "+N" with Cuttable and Single line). Chip tooltip "Set for stitch fonts". Empty list text "No font in Embroidery yet.".
- **Info** (`0083`) is unchanged for the `.ttf`: the Licence and credit rows come from its name table, the Documents row lists the zip's `LICENSE` as `0083` 3 does. One row is added after File: **Source**, "Curvyo stitch fonts"; the row is absent (not "Not stated") for a font without an origin.

### 28.6 Two same-named families (criterion 176)

A folder-added font (kind stitch, criterion 161) and an installed catalogue font of the same name are two families and both stay. They look alike (same name, same tag), so a name shared by **two or more families in the whole library** (all blocks and Document Fonts, whatever the strip or search shows, so a filter never changes a name) gets a **source word** after it, 12 px `--panel-muted-fg`, in the UI font, separated by 4 px: **"catalogue"** for an installed catalogue font, **"added"** for one added from a folder (E71). The name in its own face ellipsises first; the word never does.

- Shown wherever the family name is shown: the Fonts tab family row, the `0077` tile footer, Info's header subline (after the style), the Font button's accessible name ("Font: Abril Fatface, catalogue, Regular") and the Missing row's name.
- A name that stops being shared loses the word at once (the maker removes one of the two). No word on a name that is shared only across kinds the old rule already tells apart (the same family as a single-line and an outline font keep their `0076` look).
- A text keeps the kind it was set in (EM60), so the word is also what tells him which of the two a text uses.

### 28.7 Added Ink/Stitch fonts in Info (criterion 161; Frage 512 B)

Info keeps its 13 rows (`0083` 2) for a stitch folder: Format "Ink/Stitch font", File "<name>.zip · 38 KB", Glyphs from `font.json`, the rows it does not state "Not stated". Only **Licence** changes:

- **A licence is present:** the **raw text** (the licence file's text, else `font.json`'s `font_license`), clamped to 3 lines with the built Show all / Show less, `white-space: pre-wrap`, selectable. No name is guessed from it, no check, no badge.
- **None:** the value "Licence unknown" in `--panel-muted-fg`, the look of "Not stated". Not a notice and no warning colour (Embedding's rule: it never blocks anything).
- The licence file also appears in Documents as for any font folder. The Add font notices for a folder are 27.3's; a refused non-Ink/Stitch folder is the only refusal.

### 28.8 States and keyboard

| State | Look |
|---|---|
| Source not fetched | the Sets card or tab row of `0138`; no tile |
| Offline | per source as built (tab row "Offline", card row 3 `WifiOff`); installed fonts work offline and their Fonts tab rows are unaffected |
| Specimen fails or its hash differs | the skeleton bar stays; tile usable; the place shows the reason |
| `.ttf` hash differs (sample) | the specimen stays |
| Install refused | 28.1 and 28.3 |

Keys: no new shortcut. Tile Enter opens the place; Install, Update and Show stitches are detail-bar Tab stops after Pick elements' slot; in the tab Install and Update are Tab stops of the row. Polite region: "Abril Fatface installed" is **not** announced as a notice (no success notices); the detail bar's line 4 changes in the polite region as `0152` 11 already specifies. When the pressed button goes away (Install done), focus moves to the current tile.

### 28.9 Decisions for veto (Proposal)

- **E65** The Library tab's font rows carry no previews; previews belong to the browser.
- **E66** A catalogue font's tile shows the specimen; the `.ttf` is fetched only while the Font preview's sample is typed, then the sample replaces the specimen.
- **E67** Install and Update are buttons (tab row, detail bar), never a double-click, Enter or drag; Remove stays in the Fonts tab only.
- **E68** The stitch preview lives in the font's place (Show stitches), not in the 96 px detail box.
- **E69** An installed font missing from the index keeps a tile and a row with "No longer in the catalogue".
- **E70** Double-click or Enter on a font tile opens its place.
- **E71** The source words "catalogue" and "added", shown only for a shared name.
- **E72** "Embroidery" is a built-in strip cell and chip.

### 28.10 Mismatches for the product owner

- **M19:** criterion 176 names the tag "Stitches"; slice 14 (27.3, E63) and the customer's wording use "Embroidery". Proposal: one tag, "Embroidery".
- Criterion 176: "its tile and row have Install (in place of Load)": in the browser no tile has a button and nothing loads by a press; Install is the detail bar's and the tab row's (E67).
- Criterion 177: "visible fonts' `.ttf` are fetched" and "the tile's detail shows the stitch preview": E66 and E68. Test and budget (100 ms for 40 local `.ttf`) stay as written, with a sample typed.
- Criterion 179: "its tile's second line": E69, which needs the installed entries listed with their origin (architect, EM66 `origin`).
- Criterion 176 leaves the same-name question to the UX: 28.6.

### 28.11 Implementer checklist

- Ready entry row, font rows and action slot (28.1); the Sets group, Source and Category rows.
- Font tile: specimen as inline SVG with `currentColor`, the sample line, skeleton, state chip, tooltip, accessible name (28.2).
- Detail bar lines and buttons (28.3); the font's place (28.4); no Remove outside the Fonts tab.
- The built-in Embroidery tag; the source word rule over the whole library (28.5, 28.6); Info's Source row, raw licence text and "Licence unknown" (28.5, 28.7).
- Tests against the fixture catalogue: Install, hash mismatch, Update, "No longer in the catalogue", Offline.

## 29. Slice 16: stitch fonts in the library, tidied (criteria 183 to 186)

ux-engineer, 2026-12-05. These are small changes to section 28. The browser, the tab rows and the place keep their anatomy. There is no popup, hint label or success notice.

### 29.1 Specimen, its fallback and the stitch preview (criteria 183, 184)

- **Built state (2026-12-05).** `FontSpecimen.tsx` draws the skeleton bar until the specimen arrives, and keeps it for good when the fetch fails or the SVG cannot be read. A tile then looks as if it were still loading. The cause of the customer's empty tiles is the plan's first task (criterion 183, a to c).
- **Three states** wherever a specimen is drawn (the tile, the detail bar's box and the place's specimen card):

  | State | Look |
  |---|---|
  | Loading | The `--tile-skeleton` bar, as built |
  | Drawn | The specimen, as built (28.2) |
  | **No preview** | The fetch failed, the hash differs, or the SVG cannot be read. Shown in the same box with nothing moving: the font's name in the UI font, 14 px `--toolbar-icon`, centred, one line with an ellipsis, and under it "No preview" in 11 px `--panel-muted-fg` (E73). Under 96 px of tile size the name alone. Opening the place or Refresh fetches again |

  This replaces 28.8's row "Specimen fails or its hash differs: the skeleton bar stays".
- **Order in the tile:** the preview is the tile's top, above the name line, as built (criterion 184's "before the name" holds).
- **Stitch preview PNG:**
  - It stays in the font's place, reached by Show stitches, double-click or Enter (E68).
  - The detail bar's 96 px box shows the specimen. The 1200 x 300 PNG is unreadable at 96 x 24 px (M20).

### 29.2 Frage 515 items (open after PR #573)

These are already specified. Build them as written:
- **Source words** "catalogue" / "added": 28.6 (E71), shown where a name is shared. The tile's meta line already names the source "Curvyo stitch fonts".
- **Credit, Sizes, Files rows**: 28.4 item 3.
  - Built `FontPlace.tsx` draws only Licence, Author and a "Font" facts row.
  - Add **Font licence**, **Credit**, **Glyphs**, **Sizes** ("75 to 150 %") and **Files** ("450 KB and 38 KB") in 28.4's order.
  - The "Font" row goes; its facts are Glyphs and Files.
- **"Licence was X"**: 28.3 line 4, "Update available · licence was MIT", only when the licence changed.

### 29.3 Install all (criteria 185, 186)

- **Place:** the Library tab, on the **"Curvyo stitch fonts" source row**, which is the catalogue's header in the Online section (E74).
  - A `Download` 24 x 24 action sits between Refresh and Remove. The slot is 80 px, the size the Token action already uses. The ready source has no token action.
  - It follows the source row's built action visibility.
  - It is shown while at least two fonts that the tab's search shows are not installed.
  - The browser gets no button: tiles and cards have none (`0152`). Its state chips change as fonts install.
- **Tooltip and name:**
  - Line 1 "Install all", line 2 (muted) "143 fonts, 38 MB": the not-installed fonts the tab's **search** shows, with their total size.
  - Accessible name "Install all, 143 fonts, 38 megabytes".
  - Tab: a Right-reachable action cell like Refresh. Ctrl+Enter on the source row presses it.
- **Running:**
  - The action becomes **Cancel** (`CircleStop`, name "Cancel install all") in the same cell, not a Tab stop of its own.
  - The row's count cell reads "Installing 12 of 143" (12 px muted, tabular). The source name ellipsises first, and the tab's polite status region repeats the line at each font.
  - Each font row shows its own built `LoaderCircle` and then "Installed", exactly as a single Install.
  - A font installed by hand meanwhile is skipped.
  - The tab, the browser and the canvas stay usable.
- **Cancel:** the font being fetched is dropped, and nothing of it is kept. Fonts already installed stay. The count cell returns to the count, with no notice.
- **End:**
  - All installed: the count cell returns to the count, and nothing else shows.
  - Some failed: one row under the source row, 28 px. It shows `CircleAlert` 14 px `--destructive` and "3 not installed: Abril, Bodoni, Cursive" in 12 px, cut with an ellipsis (the whole list in the tooltip and the accessible name), then **Retry** (outline text button 24 px), which retries only those.
  - The row stays until Retry, Refresh or the next Install all. This failure line is the one notice allowed.

### 29.4 Decisions for veto (Proposal)

- **E73** A failed specimen shows the name in the UI font and "No preview", never an endless skeleton.
- **E74** Install all is an action of the catalogue's source row in the Library tab. Its filter is the tab's search. The browser's Category facet does not apply.
- **E75** While running, Cancel takes the action's place and the count cell carries the progress.

### 29.5 Mismatches for the product owner

- **M20** (criterion 184): "a tile's detail shows the stitch preview PNG under the specimen". The detail box is 96 x 96 (narrow 72) and the PNG is 4:1. Proposal: E68 stays, and the stitch preview is in the font's place.
- **M21** (criterion 185): "the current tag and search filter". The Library tab, where the catalogue's header is, has a search but no tag filter. Proposal: E74, the tab's search only.

## 30. Slice 17: Lettering operation (criteria 187 to 194; Frage 518 A)

ux-engineer, 2026-12-05.
- Lettering is a **stitch kind like the others**: a Select bar kind button, one row in the Output group whose settings are in its unfolded row, the pill symbol, and its stitches in the Operations and Toolpath views.
- There is no separate options bar: no embroidery kind has one. The rule "operations are tools with an options bar" is about geometric operations; a stitch kind's options are its row.
- There is no popup and no hint label.

### 30.1 Glyph and button (criterion 187)

- **Glyph** (E76, 16 grid, 1.5 px strokes as `OperationGlyphs.tsx`):
  - a capital A from (2, 14) to (7, 2) to (12, 14), with its crossbar at y 10;
  - a needle as one line from (10, 3) to (15, 15);
  - its eye as a 1 x 2 px slot at (10.5, 4).
- The same polyline goes into `operation_symbol.rs` for the pill.
- **Button:** the last of the group's extra kinds (section 31), after Tartan. Name and tooltip "Lettering". The assistive description is "Assigns to Lettering 1" or "Creates Lettering 1" as every kind has. A press with non-text items selected assigns only the texts.

### 30.2 Row and unfolded row (criterion 188)

**Lines:**
- Line 2: "Lettering · 2 texts".
- Line 3: "Font's own stitches · trim between words" when every text is in an Ink/Stitch font. Otherwise "Fill and satin · trim between words", or "Running · trim between words" for single-line fonts only; "Mixed · …" when kinds mix.

**Unfolded, top to bottom** (Value fields as section 20; each change one step "Edit settings"):

| Field | Look and rule |
|---|---|
| Thread | The built thread pick of every embroidery kind |
| **Size** | Value field 228, "%". Shown while the operation holds an Ink/Stitch text (E77); its value is kept otherwise. The bar ends at the font's range from `font.json` (with several fonts, their common range). Validation chip "Size is 75 to 150 %.". A typed value outside the range is clamped to the end, and the chip names the range |
| **Max width** | 27.1's field, while the operation holds an outline-font text |
| **Trim** | Strip "Between words" \| "Between letters" \| "Never", 228 |
| Order block | The built block. Its **Trim after** strip is not drawn on a Lettering row: Trim replaces it (E78) |

### 30.3 Texts not sewn and checks (criteria 187, 189, 191)

All of these are lines of the Output group's checks, at most 70 characters, never blocks:
- **A stitch-font text in no operation:** the warn check "2 texts are not sewn yet." followed by the outline text button **Add Lettering** (24 px). It creates one Lettering operation holding those texts, one step "Add Lettering" (E79). "Texts" is the text button that selects them. Nothing is created without a press. **Sew** and a Select bar kind press create it as criterion 189 says.
- **A non-text item in Lettering:** "Lettering 1: 1 item is not a text; not sewn." ("item" is the text button that selects it).
- **Missing characters:** "Lettering 1: 'ß' and 'Ä' are not in Abril." Each character is listed once; past 70 characters: "Lettering 1: 6 characters are not in Abril." with the list in the tooltip.
- **A stitch-font text in another stitch kind:** line 3 "Font's own stitches" as built (E61). The new line "Sewn as the font's digitiser made it" is not added (M22).

### 30.4 Stitch preview (criterion 190)

- **Operations view:** the Lettering items draw their stitches as every stitch kind does (criterion 24 look: thread lines, travel muted, the selected item's direction marks), at every zoom (E80). The 60 px letter height is the test's zoom, not a draw threshold.
- **While the Text tool edits the text,** the stitches redraw after each edit within criterion 194's budget. The old stitches stay until the new ones are ready, with no flicker and no empty frame.
- **Toolpath view and stitch simulation:** play it as any operation. The readout names it ("Lettering 1").

### 30.5 Decisions for veto (Proposal)

- **E76** The Lettering glyph: an A with a needle.
- **E77** Size is shown only while the operation holds an Ink/Stitch text.
- **E78** Lettering's Trim replaces the Order block's Trim after on its row.
- **E79** "2 texts are not sewn yet." with the button Add Lettering, in place of the instruction "Not sewn yet: add Lettering".
- **E80** Stitches are drawn at every zoom.

### 30.6 Mismatches for the product owner

- **M22:**
  - Criterion 189: "Not sewn yet: add Lettering" is an instruction in a text. Proposal: E79, a state plus a button.
  - Criterion 189's quiet line "Sewn as the font's digitiser made it" repeats the built line 3 "Font's own stitches" (E61). Proposal: keep the built line.
  - Criterion 187: "Not a text: not sewn" gets the check-line form "Lettering 1: 1 item is not a text; not sewn.".
- **M23** (criterion 188): Trim overlaps the Order block's built "Trim after" (Automatic, Always, Never). Proposal: E78. The plan maps Between words and Between letters onto the trim builder, and Never onto Trim after = Never.

## 31. Slice 18: the ">>" / "<<" expander (criteria 195 to 197; Frage 519)

ux-engineer, 2026-12-05. These notes amend 20.2 and 26.2: row 2 of the Operation group goes. The design-system rule "Bar overflow" is rewritten for **kind groups** (the Operation group of the Select bar). It applies on every machine page's operation bar (Frage 519 A, widened by the customer, criterion 197). Today only the embroidery and plotter kind groups have rarer kinds (`family_view.rs` `second_row`). Laser and CNC have none, and take the same component when one appears. Bars of mixed controls keep their row 2: the Text row of the Select bar, the Text, Pencil, Pen and Trace bars (E83).

### 31.1 Look and behaviour (criteria 195, 196)

- **Closed:** row 1's kinds, then the expander as the group's last control:
  - Lucide `ChevronsRight` (">>"), 28 x 28, 16 px at 1.5 px, no pressed fill;
  - name and tooltip "More stitch kinds" (plotter: "More cut kinds");
  - `aria-expanded="false"` and `aria-controls` the extra kinds' group.
- **Open:**
  - The extra kinds follow **in the same line where the button was**, as `role="group"` "More stitch kinds".
  - After the last of them comes `ChevronsLeft` ("<<"), "Fewer stitch kinds", `aria-expanded="true"` (E81).
  - The first extra kind takes the place of ">>", so the eye finds the new kinds where it pressed.
- **Focus and Tab order:**
  - A keyboard press moves the focus to the button in its new place (<< after opening, >> after closing). A mouse press returns the focus to the canvas, as built.
  - Tab order closed: kinds, >>. Open: kinds, extras, <<.
- Open and close are instant, with no animation. Closed, the extras are not in the DOM or the Tab order.
- **Stored state:** `curvyo.stitch-kinds-row2` and the plotter's built key keep their names, so a maker's state carries over. They are not in the project and not an undo step.
- **Extra kinds:**
  - Embroidery, 12: Manual, Zigzag, E-stitch, Ripple, Pattern stitch, Guided, Meander, Circular, Gradient, Cross stitch, Tartan, Lettering.
  - Plotter, 5: Wavy, Perforate, Deboss, Engrave line, Foil.

### 31.2 Width and wrapping (criterion 195)

- **Closed:** the embroidery group is 220 px, as built (six kinds and >>).
- **Open:** 19 cells, 19 x 28 + 18 x 4 = **604 px**.
- **At 800 px** the group fits in the first line after the switches (64 + 25 + 604 = 693 px). The groups after it (Flip, Guide and the rest) wrap to the next line by whole groups.
- **At 324 px**, the narrowest bar:
  - the open group wraps **inside itself** into 36 px lines of at most 9 cells (284 px). Lines start at the group's left edge;
  - "<<" never stands alone on a line: it is kept with the last kind (E82);
  - three lines: 9, 8 and 2 cells.
- **No scroll rail.** A scrolling strip inside the bar hides kinds and breaks the bar's "wraps by whole groups" rule.
- **Groups after it move** when it opens, and only then. This is the customer's "right beside it": the extras push what follows, and nothing opens in another place. It replaces, for this expander only, the bar rule "no row 1 control moves" (M25).
- **Entered-group bar:** the same, with the group alone in the bar.
- **Row 2 separator:** the 1 px separator and the kinds' row 2 are gone. The Text row 2 of the Select bar stays at the bottom of the pill as built.

### 31.3 Decisions for veto (Proposal)

- **E81** `ChevronsRight` / `ChevronsLeft` are the >> and << glyphs. "<<" sits after the last extra kind.
- **E82** The open group wraps inside itself, "<<" stays with the last kind, and there is no scroll rail.
- **E83** The inline expander is for kind groups (equal icon buttons). Bars of mixed controls keep row 2.

### 31.4 Mismatches for the product owner

- **M24** (criterion 195): the list of rarer kinds names 9. Built row 2 holds 11 (adding Pattern stitch, Cross stitch and Tartan, slice 13), and Lettering makes 12.
- **M25** (criterion 196):
  - "the other groups of the bar are not moved" cannot hold for kinds shown beside the button in a bar where Flip and the rest follow the Operation group. Proposal: they reflow by whole groups when it opens (31.2).
  - The Tab order "row 1 controls, >>, the extra kinds" becomes "kinds, extras, <<", because the button moves after them.
- **M26** (criterion 195): "the group scrolls inside its own rail" contradicts the bar's wrap rule. Proposal: E82, wrapping inside the group.
- **M27** (criterion 197): the remaining difference (the Text, Pencil, Pen and Trace bars keep row 2) is stated as a rule by E83: kind groups get ">>", bars of mixed controls keep row 2. Proposal: no `docs/technical-debt.md` entry, because the two looks serve two kinds of content. Laser and CNC have no rarer kinds today, so only embroidery and plotter change.

### 31.5 Implementer checklist (slices 16 to 18)

- The specimen's No preview state in the tile, the detail box and the place. The place's rows Font licence, Credit, Glyphs, Sizes and Files. The source words and "licence was X" as 28.3 and 28.6.
- Install all on the source row: tooltip, Cancel, progress in the count cell, the failure row with Retry, no notice on success.
- Lettering: glyph in both glyph files, the kind button, the row's lines and fields, Trim replacing Trim after, the checks with Add Lettering, stitches in both views.
- The >> / << expander in `OperationKindGroup` for embroidery and plotter: in-group wrap, the "<<" pair rule, focus, and removal of `OperationKindRow2` and its separator.
