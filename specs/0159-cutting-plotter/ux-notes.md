# 0159 Cutting plotter, slice 1 (MVP): UX notes

Revised 2026-11-28 by `docs/design-drafts/2026-11-machine-families/ux-unify.md` (one output page for all four families): the page is the active mat's cut area, the mat drawn around it (supersedes 4 "Page", 5.3 veil and cut-area line, C4); the Kind switch is one row of 32px symbol buttons (supersedes 2 and C1); the machine fields leave the Machine block for the Machines tab (supersedes 4 "Machine block"); Mat size and Grip are Choice strips (6); Cut and Draw are in the Select bar, the rows and Output in the Operations tab, Toolpath only at the page label, the play bar on the canvas, white laser fields. Withdraws the `plan.md` deviation "one panel in the Document tab".

**Superseded 2026-11-28 (customer revision):** no mats (customer, spec `Revision 2026-11-28`): the plotter page is the profile's rectangular work area, the grid is the page grid of `0090`, the Machines tab is visible on every page kind (criterion 20). Items marked Superseded below are obsolete.

ux-engineer, 2026-11-27. Slice 1 (criteria 1 to 18); section 18 adds slice 2 (criteria 23 to 30), sections 19 and 20 slices 3 and 4 (criteria 31 to 55), 2026-11-29; section 21 slice 5, sections 22 to 24 slices 6 to 8 (criteria 56 to 91), 2026-11-30; sections 25 and 26 slices 9 and 10 (criteria 92 to 113), 2026-12-01. Written from `specification.md` (Fragen 416 to 420, 427 to 429 answered), `docs/design-drafts/2026-11-machine-families/plan.md` and the three mat photos in that folder, and checked against the built laser page: `specs/0098-page-kinds/ux-notes.md` (Add page, kind chip), `specs/0101-laser-operations/ux-notes.md` (row, kind looks, casing, Cuts last), `specs/0111-laser-operation-tools/ux-notes.md` (Select-bar Operation group, unfolded row), `specs/0029-laser-job-preview-and-output/ux-notes.md` (Toolpath view, play bar, output group, checks, total, Export), `specs/0150-operation-always-has-numbers/ux-notes.md` (Default pair), `specs/0102-laser-fixtures/ux-notes.md` and `specs/0113-fixture-sets-and-pins/ux-notes.md` (Fixtures tab, fixture looks), `docs/design-system.md` ("Interaction conventions"). Customer rules applied: the new families look and work like the laser page; no operating tips or hint labels; no success notice except the export notice; hidden, not disabled; no popups in the panel; kind is shape, colour only says "cut"; nothing moves under the pointer. Items marked (Proposal) are vetoable at the demo; section 14 lists them as C1 to C16. `0160-embroidery/ux-notes.md` and `0161-cnc-output/ux-notes.md` refer to sections 2 and 3 of this file.

Terminology: "ink" is `--toolbar-icon`; "field" is the mat's printed 12 x 12 in (or 12 x 24 in) grid area; "sheet" is the whole plastic mat; "mat origin" is the field's top-left corner as fed (next to the logo).

## 0. What is reused

| Part | Reused from | Change for the plotter |
|---|---|---|
| Add page, kind chip | `AddPageGroup.tsx`, `KindChip` (`0098` 1, 2) | three more kinds, rows of two (section 2) |
| Machine block | `MachineBlock.tsx` (`0026`, `0029` 8, `0150` 2) | plotter fields; laser-only rows hidden (section 4) |
| Fixtures tab | `FixturesTab.tsx` (`0113` 3) | **Superseded 2026-11-28 (customer revision): no Mat section; the Fixtures tab is the laser's (`0102`, `0113`)** one section "Mat" instead of Machine sets and Job fixtures (section 6) |
| Select-bar Operation group | `SelectToolbar.tsx` (`0111` 3) | two kind buttons, Cut and Draw |
| Operation row, unfolded row, Cuts last | `OperationRow.tsx`, `OperationSettingsBlock.tsx` (`0101` 4, `0111` 6, `0029` 6.1) | plotter numbers; no Material pick in slice 1 |
| Operations view, Toolpath view, play bar | `PageFrames.tsx`, the `0029` 3 to 5 look | Draw look added; Design Space play axis (section 8) |
| Output group, checks, total, Export | `OutputGroup.tsx`, `OutputChecks.tsx` (`0029` 6.3 to 6.6, 7) | no Start pick; plotter texts (section 9) |

## 1. Principle

**Superseded 2026-11-28 (customer revision): the page is the profile's work area, a plain rectangle; the grid is the page grid of `0090`, nothing is drawn as a mat** A plotter page is the maker's mat. The page frame is the mat's printed field, so the rulers, the positions in the panel and the positions in the file all count from the same corner the maker sees on the real mat. The sheet, its printing and its notch are drawn around and over that field exactly as on the photos, in the grip's colour, so the maker recognises his mat at a glance; the printing is reference, never content. Everything else is the laser page: the same Select-bar buttons, rows, toggles, checks and Export, with two kinds instead of five.

## 2. Add page and page identity (all three families)

- **Kind switch** (`0098` 2): six kinds, Drawing, Sketch, Laser, **Plotter**, **Embroidery**, **CNC**. Three to a row does not fit: in the 228px content width a third-width segment is 74px, and "Embroidery" at 13px (about 70px) plus the 14px glyph and 4px gap needs about 90px. The segments therefore wrap **two to a row** (three rows of 114px segments), by the "Bar overflow" rule (whole segments, never a split word) (C1). Keys unchanged: one Tab stop, Left and Right move through all six in reading order.
- **Glyphs** (Lucide, 14px in the switch, 12px in the chip): Plotter `Slice`, Embroidery `Spool`, CNC `Drill` (C2). `Scissors` stays free for the embroidery trim mark (`0160` 2).
- **Machine list**: shown for every output kind (Laser, Plotter, Embroidery, CNC), listing only that family's profiles (criterion 2). Preselected: the last profile picked for that kind, else the family's built-in (Cricut Maker 3, W6 EU7, Generic GRBL router). The remembered profile is kept per kind (C3).
- **Names and steps**: "Plotter N", "Embroidery N", "CNC N"; History "Add plotter page", "Add embroidery page", "Add CNC page".
- **Kind chip** in the page list row, panel header, canvas label and status bar (`0098` 1): "Plotter", "Embroidery", "CNC". Width check: "Embroidery" with its glyph is about 75px at 11px, about the width of "Laser (off)", so the `0098` 3 rule holds (the name keeps about 65px; tooltip and header carry the rest).
- **Row line 2 and status bar**: "<profile> · <page size>" as on a laser page ("Cricut Maker 3 · 12 × 12 in" shown in the document unit: "304.8 × 304.8 mm").
- **Superseded 2026-11-28 (customer revision): the Machines tab is on every page kind (criterion 20), and Fixtures is the laser's tab** **Tabs** of an output page of these families: File, Document, Style, Layers, History, Fonts, Snapping, Grid, Share as on a laser page, plus Operations and Fixtures; Materials only on laser pages (CNC has Tools, `0161` 5). Tool rail unchanged (Text included).

## 3. Shared output-page rules (all three families)

- **Laser-only controls are absent, not disabled**: Laser mode, Max power, Motorised Z axis, Air assist, the Start pick, Fixture jobs, Machine sets, Job fixtures, the Test grid tool, Frame and Focus point. They leave the tree on these pages.
- **The Output row** (`0029` 8) shows the profile's format read-only: "Design Space SVG", "HPGL", "DST", "GRBL".
- **Casing**: every operation, stitch and toolpath line is drawn over a 1px casing on each side (`0101` 13.2), so it never depends on the mat, hoop or stock under it.
- **The export notice and the error dialog** are the laser's (`0029` 7): one canvas notice "Exported <file>." (browser "Downloaded <file>."), 3 s; Cancel does nothing.
- **Light theme only**, as every canvas token so far; the new tokens get no dark values.

## 4. The page and the Document tab

- **Superseded 2026-11-28 (customer revision): page = the profile's work area (292.1 x 292.1 mm Cricut, 600 x 1000 mm Generic HPGL), origin per profile, no mat origin, no Set mat** **Page = the active mat's printed field** (C4, mismatch M1): 12 x 12 in (304.8 x 304.8 mm) or 12 x 24 in (304.8 x 609.6 mm), not editable, origin at the mat origin. The ruler zero, the panel positions, the export positions (criterion 11) and the mat's cm numbering share one corner. Switching the mat changes the page size in the same step. A profile without mats (Generic HPGL) keeps page = work area (600 x 1000 mm), origin as its Origin corner.
- **Machine block** of a plotter page, top to bottom: profile button row and state row (built), then:
  - **Superseded 2026-11-28 (customer revision): one "Work area" line for every profile, no "Cut area" line** Mat profile: "Cut area" line (plain text, the `0098` 9 Work area look) with the active mat's cut area, "292.1 × 292.1 mm". No Origin corner control (the mat fixes it).
  - Matless profile: "Work area" line, Origin corner (built control, default bottom left).
  - **Max speed** (mm/s), **Default pressure** (%) and **Default speed** (mm/s): the `0150` 2 fields and commit rules with the words changed; History "Edit default pressure", "Edit default speed". On a Design Space SVG profile these three fields are absent (they change nothing there, as the row numbers of C13); their values stay stored in the copy (criterion 8).
  - **Output** row, read-only (section 3).
- Connection group: absent in slice 1 (sending is slice 9).

## 5. The mat on the canvas (criteria 3 to 5)

**Superseded 2026-11-28 (customer revision):** the whole section (5.1 to 5.4: mat geometry, printing, sheet, cut area, `--mat-*` tokens) is obsolete; nothing of a mat is drawn.

### 5.1 Measured geometry (12 x 12 in mat)

Method: in each photo the four field corners were picked at 4 to 6 times zoom on a pixel grid and mapped onto an exact 12 x 12 in square by a projective transform; the sheet corners (as the intersection of the straight edges next to each rounded corner), the notch and the centre cross were mapped through it. Three mats: StandardGrip (`cricut-mat-standardgrip.jpg`), LightGrip (`cricut-mat-lightgrip.jpg`), StrongGrip (`cricut-mats-stack.jpg`, top mat). The field size is the input (printed 1 in grid), not a result. Checks: the centre cross maps to (6.00, 6.01), (5.98, 5.98), (6.02, 6.03) in; the cm-15 tick to 5.935 in (5.906 exact, 0.7 mm off).

| Quantity | Measured (min to max of the samples) | Drawn (C5) |
|---|---|---|
| Field (printed grid) | input | 12 x 12 in, 304.8 x 304.8 mm |
| Sheet margin left | 0.43 to 0.57 in | 0.5 in (12.7 mm) |
| Sheet margin right | 0.46 to 0.54 in | 0.5 in (12.7 mm) |
| Sheet margin top (logo side) | 0.95 to 1.06 in | 1.0 in (25.4 mm) |
| Sheet margin bottom | 0.94 to 1.05 in | 1.0 in (25.4 mm) |
| Sheet | from the margins | 13 x 14 in, 330.2 x 355.6 mm, corner radius 3 mm |
| Notch: a hole in the bottom margin, not an edge cut (M2) | flat top 1.14 to 1.15 in wide, centre at x 5.93 to 5.95 in, top 0.33 to 0.37 in below the field, apex 0.71 in below | inverted triangle, top edge 29 mm wide centred at x = 152.4 mm, top 9 mm and apex 18 mm below the field, corners rounded 1.5 mm |
| Grid line width | 2 to 3 px at about 60 px per in, JPEG-blurred: 0.6 to 1.0 mm | 0.6 mm |
| Centre cross | at the field centre; heavier than the grid; arms read 7 to 12 mm | arms 9 mm each side, 1.2 mm wide |
| Cut area (not printed, not measurable from the photos) | none | 11.5 x 11.5 in, centred, 0.25 in (6.35 mm) inside the field (C6, M3) |

**Uncertainty.** About 60 px per inch, corner picks to about 2 px, no lens correction, and the StandardGrip lay over a laptop edge (one grid line near the bottom mapped 0.3 in off there). The sheet values are therefore good to about ±0.1 in (±2.5 mm); the drawn values are the round numbers every sample brackets. None of this reaches the output: the file counts from the field corner, which is exact. Two facts would settle the sheet: the customer measures the sheet's width and height with a ruler (M4). The **12 x 24 in mat** is extrapolated: same margins, sheet 13 x 26 in, notch centred in its bottom margin, cut area 11.5 x 23.5 in centred; to be confirmed by a photo (spec fact 1).

### 5.2 Printing (Mat grid on)

As on the photos, in `--mat-print` (white), at the mat's scale (it thins when zoomed out, like the bed tapes of `0102` 5.1):

- **Grid**: lines every 25.4 mm across the field, the field's border included; 0.6 mm wide, never under 1 device px.
- **Centre cross**: at the field centre (152.4, 152.4 mm on the 12 x 12 mat; 152.4, 304.8 mm on the long mat), arms 9 mm, 1.2 mm wide, over the grid lines.
- **cm rulers** (counted from the mat origin): along the top edge in the top margin and along the left edge in the left margin. A 2.5 mm tick outward from the field edge at every whole cm; the number 1 to 30 (1 to 60 on the left of the long mat) centred on its tick, beyond it, digits 3 mm high, upright as fed.
- **Inch numbers** (counted from the field's bottom-right corner, as printed): along the right edge in the right margin and along the bottom edge in the bottom margin; each inch line runs on as a 2 mm tick past the field edge; the number centred on it, 3 mm high, **turned 180 degrees** as on the mat (C7). Right edge: 1 at the line 1 in above the bottom, up to 12 at the top corner (24 on the long mat); bottom edge: 1 at the line 1 in left of the right corner, up to 12 at the left corner.
- **Grip word**: the grip's name ("StandardGrip") 3 mm high in the top margin at the right end, and turned 180 degrees in the bottom margin at the left end, as printed (C8).
- **No logo.** The Cricut word mark is a trademark and is not drawn; its place in the top-left and bottom-right margins stays empty (C8).
- **Small zoom**: numbers and the grip word are not drawn below 6 device px digit height; ticks below 3 device px apart; grid lines stay at 1 device px down to 4 px apart, then go. The sheet, notch, cut area and veil always draw.
- The printing is not hit, not selectable, not a snap target unless snapping to the grid is on (criterion 5), never exported.

### 5.3 Sheet, cut area, colours

- **Sheet**: filled with the grip colour (section 2 of the tokens below), 1px ink outline, corners rounded 3 mm, drawn under the page; the margins lie on the pasteboard around the page frame. The notch is a hole: it shows the pasteboard.
- **Cut area** (C6): the band between the field edge and the cut area is veiled with `--mat-print` at 45 % (the mat reads lighter where the blade cannot go; veil against mat 1.46:1, informational); the cut area's edge is a 1px solid ink line (5.1:1 on every grip colour). Inside the cut area the mat shows at full colour.
- **Page background**: on a mat page the document background is not drawn inside the frame; the mat is the ground. The page frame line is the field's border (drawn as the printed border when the grid is on, as a 1px ink line when it is off).
- **Draw order**, bottom to top: pasteboard, sheet, veil, printing, cut-area line, items (their looks of section 7.3), origin marker, selection.
- **Grid off** hides grid, cross, rulers, inch numbers and the grip word; sheet, notch, veil and cut-area line stay (criterion 5).

### 5.4 Tokens (light; measured with the WCAG 2.x formula)

| Token | Value | Photo sample (room light) | White print on it | Ink on it | `--cut` on it |
|---|---|---|---|---|---|
| `--mat-lightgrip` | `#8FB3CC` | `#9FA5AB` | 2.21:1 | 5.11:1 | 2.66:1 |
| `--mat-standardgrip` | `#9CB87D` | `#9E9C70` | 2.20:1 | 5.15:1 | 2.68:1 |
| `--mat-stronggrip` | `#B6A7DB` | `#A599AE` | 2.20:1 | 5.14:1 | 2.67:1 |
| `--mat-fabricgrip` | `#D6A1B7` | no photo (C9) | 2.18:1 | 5.19:1 | 2.70:1 |
| `--mat-print` | `#FFFFFF` | white | | 11.3:1 | 5.88:1 |

- The four grips share one luminance (white print about 2.2:1, ink about 5.1:1), so switching the grip changes the hue and nothing else. The hues follow the photos, cleaned of the room's yellow cast.
- The white printing at 2.2:1 is informational, like `--grid-minor`: the app's rulers and the panel carry every position; the printing is for recognition.
- `--cut` on a mat is 2.67:1, under 3:1; the casing rule (section 3) puts every cut line on white, 5.88:1, as `0101` 13.1 argued for the pasteboard.

## 6. Fixtures tab: the Mat section (criteria 3, 5)

**Superseded 2026-11-28 (customer revision):** the whole section is obsolete: no Mat section, no mat size, grip or Mat grid; the Fixtures tab is the laser's.

- Present on plotter pages whose profile has mats; absent on matless profiles (Generic HPGL). Header "Fixtures" with the Plotter chip. One section, heading "Mat" (the `0113` 3 heading). Machine sets and Job fixtures are absent (section 3).
- Rows, top to bottom, 244px column, 8px apart:
  1. **Size**: `SegmentGroup` `role="radiogroup"` "Mat size", one segment per mat of the profile ("12 × 12 in", "12 × 24 in"; the mat's own unit, whatever the document unit), 28px (36 coarse). One step "Set mat"; the page size changes with it (section 4).
  2. **Grip**: the `OutputPick` look (full width x 28, label "Grip" inside left, the value at the right with a 12px swatch of the grip colour before the word, `ChevronDown`), inline list of the four grips each with its swatch; current with `Check`. One step "Set grip". The swatch is shape-plus-word: the grip word is always beside it.
  3. **Mat grid**: label "Mat grid" left, `PanelSwitch` at the right edge (the `0029` 8 switch row), default on. One step "Mat grid" (criterion 5).
- The grip is the page's (one pick), kept when the size changes (C10).
- Snapping: the cut-area corners are snap targets (fixture points of `0060`); the field corners, the grid and the centre cross snap only while snapping to the grid is on (criterion 5) (C11).

## 7. Operations: Cut and Draw (criteria 7 to 9)

### 7.1 Kind buttons in the Select bar

The `0111` 3 Operation group with **two** buttons: **Cut** (the laser's Cut glyph, `--cut`, same meaning: the blade follows each outline) and **Draw** (custom 16px glyph: an S-curve 1.5px ink with a 3px dot at its start, the pen down). Names and tooltips "Cut", "Draw"; descriptions "Assigns to <name>" / "Creates <Kind> <N>"; press rules, Shift press and group rules of `0111` 3.3 and 4 unchanged.

### 7.2 Operations tab

- **Cuts last** switch on by default for a new plotter page (criterion 9: Draw before Cut), sections "Marking" (Draw) and "Cutting" (Cut) as `0101` 4.1 (C12).
- **Row** of `0029` 6.1: line 1 as built; line 2 run ring, "Cut · 6 items", time at the right; line 3 the numbers.
  - HPGL page: line 3 "40 %, 200 mm/s, 2 ×" for Cut, "40 %, 200 mm/s" for Draw ("typed" never appears: slice 1 has no material).
  - Design Space SVG page (C13, M5): line 2 has no time; line 3 reads "Set in Design Space" (11px muted). The numbers stay stored (criterion 8, so a switch to an HPGL profile shows them) but are not shown and cannot be edited: fields that change nothing are removed (hidden, not disabled). Such a row does not unfold; its press only selects.
- **Unfolded row** (HPGL page; `0111` 6.2 layout, no Material pick in slice 1): Cut: Pressure (112, "%") and Passes (112, "×") in one row, Speed (228, "mm/s"). Draw: Pressure and Speed. No lower part. Commit, validation chip and one step "Edit settings" as `0111` 6.4.

### 7.3 Operations view look (canvas)

**Amended 2026-11-29 (Frage 437 A, slice 2):** the full look, the lines each kind is drawn on, the casing and the states are section 18; the table below stays true.

| Kind | Look |
|---|---|
| Cut | solid `--cut` line, 1 device px, on each outline (the laser Cut look) |
| Draw | solid ink line, 1.5px, on the centre line of each item |
| Not assigned, Output off, Show off | as `0101` 13.2 |

Kind chips over a selected object (`0101` 13.3) with the Cut and Draw glyphs.

## 8. Toolpath view and play bar (criterion 10)

- The `0029` 3 to 5 toggle, look and bar. Cut moves solid `--cut` 1px, Draw moves solid ink 1.5px, travel `--lane-line` dashed 4 on 3, arrowheads and run rings as built. Passes are drawn once.
- **HPGL page**: slider axis and readout are time, as the laser ("1 min 2 s of 3 min 40 s").
- **Design Space page** (C14): Design Space sets speeds, so there is no time. The slider runs over path length and the readout reads "0.62 of 1.80 m". Play still plays the whole job in 10 s.

## 9. Output group and Export (criteria 6, 11 to 16)

After the list, as `0029` 6.3: heading "Output", **machine line** ("Cricut Maker 3 · Design Space SVG", "Generic HPGL cutter · HPGL"), **checks**, **total**, **Export**. No Start pick.

- **Superseded 2026-11-28 (customer revision): only the check "Outside the work area" (criterion 6), no mat cut area** **Checks** (`0029` 6.4 look and buttons): block "3 items lie outside the mat's cut area." / "… outside the 600 × 1000 mm work area." (criterion 6; the count is a select button); block "Nothing runs. Assign items to an operation."; warn "The machine is Generic HPGL cutter; its limits may not match yours."; the not-assigned, hidden and Output-off warns of `0029` 10 unchanged.
- **Total**: HPGL "About 3 min 40 s" then "Runs 2 operations, 7 items." and "Cut 1.24 m · draw 0.56 m · travel 0.88 m". Design Space: no time line; the other two lines.
- **Export** (`0029` 6.6): the save dialog with "<project> - <page>.svg", file type "Design Space SVG", or ".plt", "HPGL" (C15, M6). Notice and error as section 3. After a successful export nothing else changes (no fixture jobs on a plotter page).

## 10. Keyboard

As the laser page: kind buttons in the Select bar (Enter, Space, Shift+Enter), digits 1 to 9 assign to operation n, rows and unfolded bodies (`0111` 8), Toolpath view and bar (`0029` 9). Fixtures tab: Tab through Mat size (one stop, Left and Right select), Grip (Enter opens, arrows, Enter picks, Escape closes), Mat grid (Space). No new shortcut.

## 11. Texts (each at most 70 characters)

| Text | Kind |
|---|---|
| "3 items lie outside the mat's cut area." | **Superseded 2026-11-28 (customer revision): only "... outside the 600 x 1000 mm work area." remains (criterion 6)** block |
| "3 items lie outside the 600 × 1000 mm work area." | block |
| "The machine is Generic HPGL cutter; its limits may not match yours." | warn |
| "Set in Design Space" | row line 3 |
| "Pressure is 1 to 100 %." / "Speed is 1 to 800 mm/s." / "Passes is 1 to 10." / "Enter a whole number." | validation chip (the 800 is the copy's Max speed) |
| "Default pressure limited to 100 %." / "Default speed limited to 800 mm/s." | Action notice (`0150` 2) |
| "Exported Card - Plotter 1.svg." / "Downloaded …" | export notice |

## 12. Accessible names

**Superseded 2026-11-28 (customer revision): no Mat size radiogroup, Grip pick or Mat grid switch** Kind switch segments "Plotter", "Embroidery", "CNC"; Mat size radiogroup "Mat size", segments "12 × 12 in", "12 × 24 in"; Grip pick "Grip" (value the grip); Mat grid switch "Mat grid" (`aria-checked`); kind buttons "Cut", "Draw"; Design Space row name "Cut 1, run 2, set in Design Space"; machine fields "Max speed (mm/s)", "Default pressure (percent)", "Default speed (mm/s)"; Output line "Output: Design Space SVG". The mat drawing is `aria-hidden` (canvas).

## 13. Undo steps and states

- **Superseded 2026-11-28 (customer revision): no "Set mat", "Set grip" or "Mat grid" step** Steps: "Add plotter page", "Set mat", "Set grip", "Mat grid", "Assign to <name>", "Edit settings", "Edit default pressure", "Edit default speed", "Edit max speed", "Export job file" (a step only if the export changes stored state; on a plotter page it changes none, so no step, C16). No step for the toggles, the slider, Play, opening a pick, a cancelled dialog.
- **Superseded 2026-11-28 (customer revision): a work area of zero or negative size reads as the default with a notice (criterion 17)** **Damaged mat value** (criterion 17): the page reads the default mat (12 x 12 in StandardGrip, grid on); it is read as default with a notice (criterion 17); nothing on the page marks it.
- **Superseded 2026-11-28 (customer revision): no mat drawing; the grid is the usual page grid layer** **Nothing runs**, **many items**: as `0029` 13; the mat drawing is one cached layer per zoom step (it never redraws on an item edit).

## 14. Decisions for veto (Proposal)

- **C1** Six kinds wrap two to a row in the Kind switch.
- **C2** Glyphs: Plotter `Slice`, Embroidery `Spool`, CNC `Drill`.
- **C3** The last picked profile is remembered per kind.
- **Superseded 2026-11-28 (customer revision): no mats; the page is the work area** **C4** The plotter page is the active mat's printed field (origin = mat origin); a matless profile's page is its work area.
- **Superseded 2026-11-28 (customer revision): no sheet** **C5** Sheet 13 x 14 in with 0.5 in side and 1.0 in top and bottom margins; notch, line and cross sizes of 5.1.
- **Superseded 2026-11-28 (customer revision): no cut area veil or line** **C6** Cut area centred, 0.25 in inside the field; veil outside it and a 1px ink edge.
- **Superseded 2026-11-28 (customer revision): no mat printing** **C7** Inch numbers turned 180 degrees and counted from the bottom-right corner, as printed.
- **Superseded 2026-11-28 (customer revision): no grip word** **C8** The grip word drawn as printed; no Cricut logo.
- **Superseded 2026-11-28 (customer revision): no grip colours** **C9** FabricGrip colour from the published pink, not from a photo.
- **Superseded 2026-11-28 (customer revision): no grip** **C10** One grip per page, kept across a size change.
- **Superseded 2026-11-28 (customer revision): no cut-area or field corners; grid snapping is the page grid's (`0060`, `0090`)** **C11** Cut-area corners are snap targets; field corners, grid and centre cross only with grid snapping on.
- **C12** Cuts last on by default; Draw is Marking, Cut is Cutting.
- **C13** On a Design Space page the numbers are hidden, line 3 reads "Set in Design Space", the row does not unfold. **Amended 2026-11-29 by C22 (section 19.4):** a row with a pick or a number Curvyo writes unfolds and line 3 names it.
- **C14** Design Space play axis is path length, readout in metres.
- **C15** File name "<project> - <page>.<ext>" as the laser export.
- **C16** No history step for an export on a plotter page.

## 15. Mismatches for the product owner and the architect

- **Superseded 2026-11-28 (customer revision): no mats; the page is the work area and the SVG is at work-area size** **M1 (criteria 1, 4, 11):** criterion 1 makes the page the profile's work area; with two mat sizes, a page origin at the mat origin and an SVG at mat scale, the page should be the active mat's printed field (C4). Architect: page size follows the mat (a mat switch resizes the page in one step).
- **Superseded 2026-11-28 (customer revision): no mat notch** **M2 (criterion 4 a):** the notch is a hole in the bottom margin (top 9 mm below the field, 7 mm above the sheet edge), not a cut-out of the bottom edge.
- **Superseded 2026-11-28 (customer revision): no mat cut area** **M3 (criterion 4 c):** "offsets of the cut area measured from the photos" cannot be done: the cut area is not printed. Proposal C6; verified at the demo by cutting an 11.5 in square placed at 0.25, 0.25 in through Design Space (fact 2).
- **Superseded 2026-11-28 (customer revision): no mat photos or sheet measurements** **M4 (facts):** add two facts: the sheet's width and height measured with a ruler, and a photo of a 12 x 24 in mat.
- **M5 (criterion 8):** "always has numbers" holds in storage; on a Design Space page the operation numbers and the Machine block's Max speed, Default pressure and Default speed are not shown or editable (C13, section 4).
- **M6 (criterion 11):** the file name `<page name>.svg` differs from the laser's "<project> - <page>"; Proposal C15 keeps one rule; the golden files are unaffected.
- **Superseded 2026-11-28 (customer revision): no mat printing** **M7 (criterion 5):** the printing also carries the grip word and the inch ticks; the inch numbers run along the right and bottom edges counted from the bottom-right corner, turned 180 degrees (photos); on the long mat the right edge counts to 24 (extrapolated).
- **M8:** the spec's "UX notes" section should point to this file.

## 16. Design system (added now: tokens; rows at acceptance)

- **Superseded 2026-11-28 (customer revision): no `--mat-*` tokens are added** Tokens `--mat-lightgrip`, `--mat-standardgrip`, `--mat-stronggrip`, `--mat-fabricgrip`, `--mat-print` (added to "Color tokens" with this draft).
- **Superseded 2026-11-28 (customer revision): the "Mat (`0159`)" design-system row is not added** Rows at acceptance: "Mat (`0159`)" (geometry, printing, veil, draw order), "Kind switch: six kinds, two to a row", "Kind chip: Plotter, Embroidery, CNC", "Output page of a non-laser family" (the section 3 rules), "Draw look (`0159`)".

## 17. Implementer checklist

- Add page: six kinds two to a row; machine list per family; names, steps, chips.
- **Superseded 2026-11-28 (customer revision): page = the work area, no mat switch** Page = active mat field; mat switch resizes; matless profile keeps its work area.
- **Superseded 2026-11-28 (customer revision): no mat drawing, no tokens of 5.4** Mat drawing of 5.1 to 5.3 at mat scale with the zoom rules; tokens of 5.4; no logo; grid off hides the printing only.
- **Superseded 2026-11-28 (customer revision): no Fixtures-tab Mat section, no mat steps** Fixtures tab Mat section: size segments, grip pick with swatches, Mat grid switch; steps.
- Machine block: plotter fields, laser-only rows absent, Output row.
- Select bar Cut and Draw; Cuts last default on; rows with line 3; Design Space rows without numbers, no unfold.
- Operations and Toolpath looks; Design Space play axis in metres.
- Output group without Start; checks, total, Export with file type; notices.

## 18. Slice 2: the Operations view shows the operation's effect (criteria 23 to 30)

ux-engineer, 2026-11-29 (Frage 437 A). Replaces the slice 1 build's look (items in their own style with kind chips, `family_look.rs`). The look is the laser's (`0101` 13.2, `0111` 5): the same toggle at the page label, the same rules, the plotter's two kinds. Nothing in the panel changes.

### 18.1 Look per kind (criteria 23, 24)

| Kind | Line | Drawn on (the lines of criterion 7, from the job builder) |
|---|---|---|
| Cut | solid `--cut`, 1 device px | each line the blade follows: a closed shape's outline (holes included, filled or not), an open path itself, a text object's glyph outlines, a single-line text's strokes |
| Draw | solid ink (`--toolbar-icon`), 1.5 px, round caps and joins (C17) | the line the pen follows: the centre line (a filled circle is one closed line), a single-line text's strokes |

- Every line lies over the white casing of `0101` 13.2 (1 px `--selection-casing` on each side). The widths are screen widths, the same at every zoom: neither blade nor pen has a width worth drawing.
- The item's fill and its own stroke are not drawn; nothing of the item shows but its operation lines.
- **Draw order**: operations in list order, the later on top; inside one operation, the casings of all its lines under all its lines. Selection, hover box and handles over everything, as on a laser page.
- **Not drawn** (criterion 27, C19): travel, arrowheads, run rings, knife or pen marks. They are the Toolpath view's.
- Passes, Pressure and Speed change nothing (criterion 26, C18): Passes 3 draws one line. A Design Space page draws the same look.

Measured (WCAG 2.x, light theme):

| Pair | Contrast |
|---|---|
| `--cut` on its casing / on `--canvas-bg` / on `--pasteboard-bg` | 5.88:1 / 4.81:1 / 2.98:1 (the casing carries it) |
| ink on its casing / on `--canvas-bg` / on `--pasteboard-bg` | 11.31:1 / 9.25:1 / 5.73:1 |

Cut and Draw are told apart by weight and colour (red says "cut", the accepted rule) and by the kind chips.

### 18.2 States (criteria 25, 29)

- As the laser page, unchanged: Not assigned dimmed with the 1 px dashed `--lane-line` outline and no chip; Output off in the Not assigned look with muted chips; Show off draws nothing of its items; several operations on one item in list order; the kind chips as built (500 cap, `0101` 13.4); toggle unpressed: every item in its own style, no chips. Select, move and the edit tools work in both states.
- **Outside the work area**: drawn where it lies, on the pasteboard too (the casing keeps it visible there); nothing clipped, no extra mark; the output group's check names it.
- The toggle is per page, session state, not saved, not a step.

### 18.3 Live and undo (criteria 28, 30)

- The new look appears in the frame of the edit, during a drag on every pointer move; one undo shows the old look in its frame. No transition, no flash, no "updating" mark.
- Many items: every line is drawn (1 px lines need no level of detail); the chips keep the `0101` 13.4 cap.

### 18.4 Toolpath view (criterion 27)

Unchanged but for what the slice 1 build left out: Draw moves are solid ink 1.5 px (section 8; not the laser's dotted Score stroke) and every run ring carries its operation's digit (`0029` 4).

### 18.5 Decisions for veto (Proposal)

- **C17** Draw line 1.5 px solid ink, round caps and joins.
- **C18** Passes, Pressure and Speed do not change the look.
- **C19** No travel, arrowheads or run rings in the Operations view.

### 18.6 Implementer checklist

- Operations view: Cut red 1 device px, Draw ink 1.5 px, from the job builder, with casing; no fill, no own stroke; list order.
- States as the laser page; outside lines drawn, not clipped.
- Same-frame update and undo; cached per item by the page revision (criterion 30).
- Toolpath view: Draw solid ink, digits in every run ring.
- `docs/design-system.md` rows "Machines tab" and "Output page of any family" carry the slice 2 look (changed 2026-11-29).

## 19. Slice 3: Score, Perforate, blade offset, overcut (criteria 31 to 44)

ux-engineer, 2026-11-29 (Frage 490 A). The slice 2 rules (section 18) hold for the new kinds. No new token, no new colour: red `--cut` only where the blade cuts (Perforate), ink where a tool presses (Score). Shape carries the kind.

### 19.1 Glyphs (criterion 31)

16 x 16 grid, 1.5 px stroke, `currentColor`, butt caps unless named; `OperationGlyphs.tsx` and `curvyo-render-core/src/operation_symbol.rs` draw the same coordinates (polylines only). Red glyphs are `--cut` (render-core: the `red` match of `symbol()` gains Perforate and, slice 4, Wavy).

| Kind | Colour | Glyph |
|---|---|---|
| Cut | red | built (the laser Cut square) |
| Perforate | red | the Cut square (2.25, 2.25) to (13.75, 13.75), dashed 1.5 on 1.5 (the laser Cut-out's 4 on 2 is not used on a plotter page, and the two stay apart by dash length) |
| Score | ink | the laser Score glyph, built (five 1.5 px dots on y = 8): plotter Score and laser Score both mark a line without cutting (criterion 38) |
| Draw | ink | built (pen nib) |

### 19.2 Select bar (criterion 31)

- Operation group order on every plotter page: **Cut, Perforate, Score, Draw**. Press rules, Shift press, descriptions as `0111` 3.3. Names and tooltips the kind word.
- The group is 4 x 28 + 3 x 4 = 124 px; nothing else in the bar changes.

### 19.3 Operations view and Toolpath view (criteria 38, 39)

| Kind | Operations view | Drawn on |
|---|---|---|
| Score | dotted ink, 1.5 px, round dots every 3 screen px (the laser Score look, `0101` 13.2) | the centre line (criterion 32), from the job builder |
| Perforate | solid `--cut`, 1 device px, one dash per written dash, at its true length (drawing scale); the gaps empty | the dashes of criterion 33 |

- Every line over the white casing (1 px each side); a dash's casing ends with the dash, so the gaps show the ground.
- Zoomed out until a gap is under one device pixel, the dashes run together; no level of detail is added (C20). The chip tells Perforate from Cut.
- Blade offset and Overcut do not change the Operations view (criterion 38): it draws the knife-tip line.
- **Toolpath view**: Score dotted ink 1.5 px, Perforate red dashes; the knife lifts inside one Perforate path are not drawn (no travel dashes between dashes); blade-offset arcs and the overcut are drawn as written, in the move's look (red for Cut and Perforate). Run rings, arrowheads, travel as built.

Measured (WCAG 2.x, light theme, script 2026-11-29): `--cut` on its casing 5.88:1, on `--canvas-bg` 4.81:1, on `--pasteboard-bg` 2.98:1 (the casing carries it); ink on its casing 11.31:1, on `--canvas-bg` 9.25:1, on `--pasteboard-bg` 5.73:1.

### 19.4 Rows and unfolded rows (criteria 32 to 36)

Numbers are the settings Value field with its fill bar (`SettingsValueField`, Frage 438 A): 112 px in a pair, 228 px alone; label inside left, unit inside right. Bar ends: Speed at the machine's Max speed, every other at its range's upper end. Each commit one step "Edit settings".

| Kind | HPGL page: line 3 | HPGL page: unfolded, top to bottom |
|---|---|---|
| Cut | "40 %, 200 mm/s, 2 ×" (built) | Pressure + Passes; Speed; **Blade offset** ("mm") + **Overcut** ("mm") |
| Perforate | "2 mm cut, 1 mm gap · 40 %, 200 mm/s" | **Cut length** ("mm") + **Gap length** ("mm"); Pressure + Passes; Speed; Blade offset (228) |
| Score | "40 %, 200 mm/s, 1 ×" | Pressure + Passes; Speed |

Design Space page (criterion 36; **amends C13**): a row unfolds only when it holds something Curvyo writes; line 3 names that, else "Set in Design Space".

| Kind | Design Space page: line 3 | Unfolded |
|---|---|---|
| Cut | "Set in Design Space" (slice 3; slice 4 section 20.4) | no unfold (slice 3) |
| Perforate | "2 mm cut, 1 mm gap" | Cut length + Gap length |
| Score | "Scoring stylus" or "Scoring wheel" | **Tool** Choice strip (`PresetStrip`, label "Tool"): "Scoring stylus", "Scoring wheel" in one row; the wheel cell only while the machine has it on (criterion 45) or it is the stored value. One cell left: the strip is absent, line 3 still names the tool. One step "Edit settings" |
| Draw | "Set in Design Space" (built) | no unfold (built) |

- A line 3 longer than the row truncates at its end; the row tooltip and the accessible name carry the whole text (the built row rule).
- Validation messages (at most 70 characters): "Cut length is 0.20 to 50.00 mm.", "Gap length is 0.20 to 50.00 mm.", "Blade offset is 0.00 to 2.00 mm.", "Overcut is 0.00 to 5.00 mm."; Pressure, Speed, Passes as section 11.
- Sections of the list with Cuts last on: Score in Marking with Draw, Perforate in Cutting with Cut (criterion 37).

### 19.5 Design Space SVG colours (criterion 40)

| Group | Stroke |
|---|---|
| Cut groups | the built cycle `CUT_COLOURS` (unchanged; criterion 42) |
| Draw | `#000000` (built) |
| Score | `#17BECF` |
| Perforate | `#E377C2` (its own colour, not a slot of the Cut cycle, so the Cut groups' colours never shift; M14) |

None of these is black or a `CUT_COLOURS` value. They are file colours only; the canvas keeps the two-colour rule.

### 19.6 Decisions for veto (Proposal)

- **C20** Perforate dashes at true length, no level of detail; zoomed out they run together.
- **C21** Perforate glyph: the Cut square dashed 1.5 on 1.5; Score reuses the laser Score glyph and look.
- **C22** A Design Space row unfolds only for what Curvyo writes; line 3 names it, except a Fine-point Cut, which keeps "Set in Design Space" (amends C13).
- **C23** Score's Tool strip lists the tools the machine has on, plus a stored one it lacks; one cell left, no strip.
- **C24** SVG colours Score `#17BECF`, Perforate `#E377C2`.

### 19.7 Mismatches for the product owner

- **M9 (criteria 31, 46):** "the Operations tab's Add offers the same kinds": the built Operations tab has no Add group since `0111` (kinds are added from the Select bar; `OperationsSection.tsx` renders none). Please strike the clause; nothing is built for it.
- **M14 (criterion 40):** "the Perforate group in the Cut colour" against criterion 49's "each kind has its own stroke colour": Proposal C24 gives Perforate its own colour, so a Perforate group never takes a Cut-cycle slot.

### 19.8 Implementer checklist

- Glyphs Perforate (red, render-core `red` match) and the reused Score; bar order Cut, Perforate, Score, Draw.
- Operations view: Score dotted ink, Perforate red dashes with per-dash casing; Toolpath view: dashes, no lifts drawn, offset arcs and overcut as written.
- Value fields and Choice strip of 19.4; Design Space rows unfold per C22.
- SVG colours of 19.5.

## 20. Slice 4: Deboss, Engrave, Wavy, Foil; blades; tool change (criteria 45 to 55)

ux-engineer, 2026-11-29 (Frage 491 A). Section 19's rules hold. Red for Wavy (it cuts), ink for Deboss, Engrave and Foil (they press or scratch).

### 20.1 Glyphs (criteria 46, 52)

Grid and rules as 19.1.

| Kind | Colour | Glyph |
|---|---|---|
| Wavy | red | closed: top edge y = 3.5 − 1.25 sin(π (x − 2.25) / 2.875) for x = 2.25 to 13.75 in steps of 0.25 (two waves), right edge straight down to y = 12.5, bottom edge y = 12.5 + 1.25 sin(π (x − 2.25) / 2.875) back to x = 2.25, left edge straight up |
| Deboss | ink | polyline (2, 6) (6, 6) (8, 10) (10, 6) (14, 6): a line pressed in |
| Engrave | ink | line (2, 8) to (14, 8); three 1 px strokes (3.5, 11) to (5.5, 5), (7, 11) to (9, 5), (10.5, 11) to (12.5, 5): a scratched line (own kind id, M15) |
| Foil | ink | closed polyline (5.25, 5.5) (10.75, 5.5) (12.5, 6.25) (13.25, 8) (12.5, 9.75) (10.75, 10.5) (5.25, 10.5) (3.5, 9.75) (2.75, 8) (3.5, 6.25): a ribbon |

### 20.2 Select bar and the overflow (criterion 46)

- Order on a Maker 3 page: **Cut, Wavy, Perforate, Score, Deboss, Engrave, Foil, Draw** (criterion 46). A kind whose tool is off is absent (not dimmed).
- **Overflow (C25):** the Operation group never splits and gets no row-2 expander. Measured: eight 28 px buttons with 4 px gaps are 252 px. With the switches before it (60 px and the 25 px group gap) row 1 needs 353 px with the 8 px paddings; the narrowest bar is 324 px (800 px window, panel open, `docs/ui-elements.md` 13 "Narrow class"), where the built whole-group wrap (Frage 457 A) puts the group on a line of its own: 252 + 16 = 268 px of 324. The group fits a line of its own up to nine controls (9 x 28 + 8 x 4 = 284 px of 308 inner); ten would not (316 px). The buttons are 28 px at every pointer (no coarse size in `OperationKindGroup`). The Select bar's one expander stays the Text row 2; a second chevron would collide with it, and hiding a kind behind it would cost a press for the page's main action.

### 20.3 Operations view and Toolpath view (criterion 52)

Every look is screen-constant in width, over the white casing, from the job builder's lines (the Toolpath view uses the same looks, criterion 52).

| Kind | Look | Drawn on |
|---|---|---|
| Wavy | solid `--cut`, 1 device px, a wave of 2 screen px amplitude and 8 screen px wavelength centred on the line, in screen space as the laser hatch (C26) | the outline (Cut rule) |
| Deboss | solid ink, 3 px | the centre line |
| Engrave | ink 1.5 px, dash-dot: 6 on 2, dot 1.5 (round cap) on 2 | the centre line |
| Foil | ink, a hollow ribbon: a 4 px ink line with a 2 px white (`--selection-casing`) line over it, so two 1 px ink edges | the centre line |
| Cut with any Blade | as Cut (the blade does not change the look) | |

The ink looks are told apart by shape: Draw solid 1.5, Score dotted, Engrave dash-dot, Deboss solid 3, Foil hollow; none is grey or 4 on 3, so none reads as Not assigned (1 px dashed `--lane-line`). Foil Size does not change the look (as Passes, C18). Measured: ink on casing 11.31:1 (the Foil ribbon's edges and the Deboss line), `--cut` Wavy on casing 5.88:1; on `--canvas-bg` 9.25:1 and 4.81:1; on `--pasteboard-bg` 5.73:1 and 2.98:1 (casing).

**Not on this machine** (criterion 50): the items in the Output-off look (Not assigned with muted chips).

**Tool change in the Toolpath view** (criterion 51), Design Space pages whose machine has clamps:
- The play bar gets a second line under Play and the slider, across the bar's inner width (12 px ink, one line): at the start "Load: pen in clamp A, Debossing tip in clamp B."; while Play stands at a tool change "Tool change: put the Fine-point blade in clamp B."; otherwise empty. The line is there, empty or not, on every page whose machine has clamps, so the bar never changes height during a run. On such pages the bar's minimum width is 440 px (as embroidery E14): the longest text, "Load: Scoring stylus in clamp A, Debossing tip in clamp B." (58 characters), is about 365 px at 12 px of the 424 px inside; a longer one truncates at its end, the full text in the tooltip and the polite live region. Play stops at each tool change; the next Play press continues.
- No canvas mark: the run ring of the operation that needs the change is where the head stands.
- Total line: "Cut 1.24 m · draw 0.56 m · travel 0.88 m · 2 tool changes" (the count only when above 0).

### 20.4 Rows and unfolded rows (criteria 47, 48, 50)

Design Space page (C22):

| Kind | Line 3 | Unfolded |
|---|---|---|
| Cut | "Set in Design Space" with Fine-point (unchanged from slice 1); "Deep-point blade", "Rotary blade", "Knife blade" otherwise | **Blade** Choice strip, label "Blade": "Fine-point", "Deep-point" in row 1, "Rotary", "Knife" in row 2 (each only while the machine has it on, or stored) |
| Wavy, Deboss, Engrave | "Set in Design Space" | no unfold |
| Foil | "Foil medium" (fine, bold) | **Size** Choice strip: "Fine", "Medium", "Bold" |

A Fine-point Cut row looks exactly as in slice 1 except that it unfolds for its Blade strip.

**Not on this machine** (criterion 50): line 3 reads "Not on this machine" (11px `--panel-muted-fg`); line 2 has no time; the row unfolds only if it has a strip (so the maker can pick another tool or blade). Warn checks, one per operation (at most 70 characters, measured): "Foil 1: this machine has no foil tool; it is left out." (54), "Wavy 1: this machine has no wavy blade; it is left out.", "Deboss 1: this machine has no debossing tip; it is left out.", "Engrave 1: this machine has no engraving tip; it is left out." (61), "Score 1: this machine has no scoring wheel; it is left out.", "Cut 1: this machine has no rotary blade; it is left out." (knife likewise).

### 20.5 Machines tab: the Tools field (criterion 45)

- In a Design Space profile's row body, after the Work areas group: heading "Tools" (the "Work areas" heading look, 11 px semibold muted), then one on/off per tool in this order: **Scoring wheel, Debossing tip, Engraving tip, Wavy blade, Foil tool, Rotary blade, Knife blade**, each the built capability look (`ToggleButton`, full row width, as Air assist and Motorised Z), one per line, 8 px apart. Glyph: the kind glyph of what it enables (Scoring wheel Score, Debossing tip Deboss, Engraving tip Engrave, Wavy blade Wavy, Foil tool Foil, Rotary and Knife blade Cut); `ToggleButton`'s `icon` prop takes a component, not only a `LucideIcon` (implementer).
- Each press one undo step "Edit machine" (the built machine step) with the library journal; the Select bar and the Operations view follow in the same frame (criterion 55).
- **Built-in Maker 3**: a body of plain lines as every built-in row: the heading "Tools" and seven lines "<tool>" with "On" at the right (the built plain-line look). Duplicate to change them.
- **HPGL profile**: no Tools heading and no lines.
- Accessible names: the tool word, `aria-pressed`; the section `aria-label` "Tools".

### 20.6 Design Space SVG colours (criterion 49)

| Group | Stroke |
|---|---|
| Wavy | `#BCBD22` |
| Deboss | `#7F7F7F` |
| Engrave | `#393B79` |
| Foil (every size) | `#D4AF37` |
| Cut with Deep-point, Rotary or Knife blade | the Cut cycle as any Cut (it is a Cut group; criterion 53 holds) |

### 20.7 Decisions for veto (Proposal)

- **C25** The Operation group wraps whole; no row-2 expander for kinds.
- **C26** Wavy drawn as a screen-space wave on the outline, not the cut edge.
- **C27** Ink looks Deboss solid 3 px, Engrave dash-dot, Foil hollow ribbon; Foil Size and Blade do not change the look.
- **C28** The tool-change and Load texts on a second play-bar line; Play stops at each change.
- **C29** Tools switches in the capability look with the kind glyphs; built-in Maker 3 as plain lines.
- **C30** SVG colours Wavy `#BCBD22`, Deboss `#7F7F7F`, Engrave `#393B79`, Foil `#D4AF37`.

### 20.8 Mismatches for the product owner and the architect

- **M10 (criterion 46):** "when the buttons do not fit the bar, the toolbar's overflow rule applies (an expandable second row)": they always fit a line of their own (20.2); Proposal C25: the built whole-group wrap. Please reword to "the Operation group wraps whole".
- **M11 (criteria 24, 52):** the stylised wave is not on the blade's path, so criterion 24's equality holds for Wavy's line (the outline the wave is centred on), not for the drawn wave.
- **M12 (criterion 45):** built-in rows show plain lines, not switches; the test "the Maker 3 row lists seven switches, all on" reads "seven tool lines, all On".
- **M13 (criteria 36, 47):** "the row has no unfold except Foil's Size pick" also holds for Cut's Blade strip (criterion 48) and Score's Tool strip (criterion 32); see C22. Criterion 36's "the Tool pick of Score is shown": C23 hides the strip when only the stylus is left (a one-cell choice); line 3 still names the tool.
- **M15 (architect, criteria 47, 54):** the plotter Engrave scratches a centre line; `OperationKind` and `KIND_WORDS` already use `engrave` for the laser's area hatch. The plotter kind needs its own id (stored name and session kind), so glyph, look and chip do not collide.

### 20.9 Implementer checklist

- Glyphs Wavy (red), Deboss, Engrave (own id), Foil; bar order of 20.2; no expander.
- Looks of 20.3 in both views; Not on this machine in the Output-off look.
- Play bar second line, stops, total count.
- Rows and strips of 20.4; warn checks.
- Machines tab Tools field (capability toggles; built-in plain lines; none on HPGL).
- SVG colours of 20.6.

## 21. Slice 5: cutter materials and the test cut (criteria 56 to 66)

ux-engineer, 2026-11-30 (Frage 418 A; Frage 501 at its default A). The laser's Materials tab (`0112` 7, 8), the test picks (`0146`) and the Test grid tool (`0112` 3, 4) hold, one implementation each. No new token or colour.

### 21.1 Materials tab (criteria 56, 57)

- **Strip entry** after Operations, before Machines (plotter pages have no Fixtures): `SwatchBook`, "Materials", on every plotter page; header with the Plotter chip. Lists the cutter materials of the page's machine only.
- **New material**: the `0112` 7.2 form; Thickness two decimals, 0.01 to 10 mm.
- **Rows** as `0112` 7.3. Line 2: on an HPGL machine "<n> sets · <n> tests" ("No sets"); on a Design Space machine the Design Space setting ("Medium Cardstock - 80 lb"), or "No Design Space setting".
- **Unfolded, HPGL machine** (body 228 px): **Thickness** (112, "mm"); one **set block per tool**: heading 24 px with the glyph of the kind the tool serves (Drag knife the Cut glyph, Scoring tool Score, Pen Draw), the tool word 12 px semibold, at the right the source ("Typed", "Test K7Q2M") and the set's armed trash; fields **Pressure** (112, "%") + **Passes** (112, "×"), **Speed** (228, "mm/s"). Then **+ Set** (outline 228 x 28, `Plus`), shown while a tool of the machine has no set: a press unfolds in place a `radiogroup` of those tools (28 px rows, glyph and word) with Cancel; a pick adds the set with empty fields, source "Typed", focus in Pressure, one step "Add set". Then "Tests (n)" and the test rows (`0112` 8.1).
- **Unfolded, Design Space machine:** **Thickness** and the **Design Space setting** text field (228, label inside "Design Space", 0 to 60 characters, one step "Edit material"); no sets, no tests: Curvyo writes no numbers for Design Space (criterion 8) and has no test cut there (C31, M16).
- Set field commits one step "Edit material", as the laser.

### 21.2 Material pick on the operation (criteria 58 to 60)

- The laser's `MaterialPick` heads the unfolded row on every plotter page, as on a laser row (`0111` 6.2); its list holds the machine's cutter materials. A pick is one step "Use material". Several selected rows take it together.
- **HPGL page:** the numbers follow the set of the operation's tool; a typed number is the laser's override (the `0028` 8.4 line "Material 40" under the field, " typed" on line 3). With no set for the tool, line 3 reads "No Drag knife set in Vinyl" (11 px muted; a long material name is cut with an ellipsis so the line keeps 70 characters, whole in the tooltip and accessible name) and the fields keep the operation's own numbers.
- **Design Space page:** every row now unfolds (for the pick; before, only rows with a strip did: Cut's Blade, Score's Tool, Foil's Size). Line 3, first that applies: "Not on this machine" (20.4); with a material, the tool word when it is not the kind's default (C22), then "Set in Design Space: <setting>" (the setting, else the material's name): "Set in Design Space: Medium Cardstock - 80 lb" (45), "Rotary blade · Set in Design Space: Felt"; without a material, as slices 1 to 4. A long line ends in an ellipsis at the row width, the tooltip and accessible name hold it whole.

### 21.3 Test cut tool (criterion 61)

- **Rail:** on an HPGL plotter page the "More tools" card's third slot (the laser's Test grid tool slot) holds the **Test cut tool**; on a Design Space page and every other non-laser page it is removed from the tree, as the Test grid off laser pages (`0112` 3.1). Glyph (16 grid at 20 px, ink, 1.5 px): the closed square (2.5, 2.5) (13.5, 2.5) (13.5, 13.5) (2.5, 13.5) and the triangle (8, 4.9) (11.5, 10.96) (4.5, 10.96). Name and tooltip "Test cut tool". No letter key.
- **On the canvas:** as the Test grid tool (`0112` 3.2): a press on empty page places the test cut at the press point, else at the first free spot; one step "Add test cut"; the tool returns to Select. Selected look, move, Duplicate and Delete as the test grid. Cells drawn in the Cut look; one Cut chip on the box; no burned labels.
- **Test cut bar** (in place of the Select bar for a selected test cut; `role="toolbar"` "Test cut <id>", the Test grid bar pill, one row wrapping by whole groups): **Test id** (64); **Material** (the Trace Preset button look, 200; the machine's materials and "New material"); **Pressure**: "From" (104, "%"), "To" (104, "%"), "Cells" (88, 1 to 10); **Shared**: "Speed" (128, "mm/s"), "Passes" (88, "×"). Commit, validation and regeneration as `0112` 4.3; one step "Edit test cut".
- **Row:** one Operations row "Test cut 1"; line 2 "Test cut · 5 cells"; line 3 "20 to 60 %, 20 mm/s, 1 ×"; unfolded only the `0112` 6 source line ("Vinyl · K7Q2M"), the bar edits it.

### 21.4 Test detail and picks (criterion 62)

- The `0112` 8.2 test detail; the result table is one row of the cells, each column headed by its pressure ("20 %"), the `0146` pick cells.
- **Pick control:** the `0146` component with two cells only, one row: **Best** \| **Second best** (112 x 28 each, 228). No Fastest or Deepest cells (not dimmed: absent).
- Pick line under the table: "Best: 40 %, 20 mm/s, 1 ×" (24). **Save as material** as `0112`. The `0146` pick overlay shows on a selected test cut too.

### 21.5 Texts

Validation: "Cells is 1 to 10.", "Pressure is 1 to 100 %.", "Speed is 1 to <max> mm/s.", "Passes is 1 to 10.", "Thickness is 0.01 to 10.00 mm.", "Design Space setting is at most 60 characters.". Delete armed: the built "Press again to delete Vinyl. Its 2 tests go with it.".

### 21.6 Decisions for veto (Proposal)

- **C31** A Design Space machine's material shows only Thickness and the Design Space setting; an HPGL machine's only the sets.
- **C32** The Test cut is a rail tool in the Test grid slot with its own bar, as the laser's test grid is built.
- **C33** Pick control with Best and Second best only, in one row.
- **C34** Every Design Space row unfolds for the material pick; a long setting ends in an ellipsis.

### 21.7 Mismatches for the product owner

- **M16 (criterion 57):** a material is for one machine, so a Design Space machine's material never uses sets and an HPGL machine's never uses the Design Space setting; C31 shows each only where it is used. The record may still hold both.
- **M17 (criterion 61):** the Operations tab has no Test grid button as built: the test grid is a rail tool (`0112` 3) placed by a press, not added "at once". Please read criterion 61 as the Test cut tool of 21.3 (press places; the first free spot when the press point does not fit).

### 21.8 Implementer checklist

- Materials tab on plotter pages with the machine's materials; set blocks per tool and "+ Set"; the Design Space body.
- Material pick on every plotter row; HPGL overrides; Design Space line 3 with ellipsis.
- Test cut tool, glyph, bar, row; test detail with one cell row; two-cell pick control; overlay.

## 22. Slice 6: GPGL machines (criteria 67 to 75)

ux-engineer, 2026-11-30 (Frage 417 A). A GPGL page is an HPGL page (criterion 68): sections 19 to 21 hold, one implementation; wherever they say "HPGL page" or "HPGL machine" (numbers, set blocks, the Materials row's line 2 "<n> sets · <n> tests", the Test cut tool in the rail), GPGL is included. No new token, colour or glyph.

### 22.1 Machines tab (criteria 67, 69)

- The plotter section lists the four GPGL built-ins after the Maker 3 and Generic HPGL cutter; built-in bodies as plain lines, among them "Carriages 2" and "Output GPGL". Row line 2 "304.8 × 304.8 mm · GPGL".
- Own GPGL machine: **Carriages** strip "1" \| "2" (two 112 px cells, label "Carriages" over it, the Blade strip look), after the work areas; one step "Edit machine".

### 22.2 Carriage pick (criterion 69)

- On a two-carriage page every unfolded row has a **Carriage** strip "Tool 1" \| "Tool 2" directly under the Material pick (where a Design Space row has its Blade strip); one step "Edit settings". A one-carriage page has no strip.
- Line 3 on a two-carriage page starts with the carriage: "Tool 2 · 40 %, 20 mm/s, 1 ×".
- Under the Pressure and Speed pair, a muted 11 px line with what the file writes: "Force 13 · speed 4" (criterion 70's mapping; a state, as the CNC pass count, C35).

### 22.3 Play bar and output (criteria 69, 70, 72)

- The second play-bar line of 20.3 on every two-carriage page: "Load: blade in Tool 1, pen in Tool 2."; at a change "Tool change: put the pen in Tool 1."; tool words blade (Cut, Perforate), scoring tool (Score), pen (Draw). Play stops at each change.
- Output group machine line "Silhouette Cameo 4 · GPGL"; time total as HPGL. Export "<project> - <page>.gpgl", file type "Silhouette GPGL" (Graphtec: "Graphtec GPGL"). Send to machine absent.

### 22.4 Decisions for veto (Proposal)

- **C35** Two-carriage rows: Carriage strip under the Material pick, "Tool n · " on line 3, the "Force 13 · speed 4" line.
- **C36** Carriages as a two-cell strip on own GPGL machines.

### 22.5 Implementer checklist

- GPGL built-ins in the Machines tab; Carriages strip on own machines.
- Carriage strip, line 3 prefix, force and speed line; Load and change line; export name and type.

## 23. Slice 7: DXF for ScanNCut (criteria 76 to 83)

ux-engineer, 2026-11-30. A DXF page draws and plays as a Design Space page (criterion 80; sections 8, 18, 20.3). No new token, colour or glyph.

- **Machines tab:** built-in "Brother ScanNCut SDX", plain lines, line 2 "296 × 296 mm · DXF".
- **Select bar:** Cut, Perforate, Draw.
- **Rows:** numbers hidden (criterion 77); line 3 "Set on the ScanNCut" for Cut and Draw (the Design Space wording), Perforate its lengths as built. Only Perforate unfolds (its lengths).
- **Materials:** no Material pick on the rows (criterion 77) and, since nothing then uses a material, no Materials tab on a DXF page (C37, M18).
- **Toolpath view:** no time; the slider over path length, "0.62 of 1.80 m".
- **Output group:** machine line "Brother ScanNCut SDX · DXF"; total without time; Export "<project> - <page>.dxf", file type "DXF R12"; Send to machine absent.

### 23.1 Decisions for veto (Proposal)

- **C37** No Materials tab and no Material pick on a DXF page.
- **C38** Line 3 "Set on the ScanNCut".

### 23.2 Mismatch for the product owner

- **M18 (criterion 77):** "the row has no unfold except Perforate's lengths" leaves no Material pick, so "the Materials tab shows Thickness only and a link writes nothing" has nothing to act on. Proposal C37: no Materials tab on DXF pages. The alternative is the Design Space rule (C34: every row unfolds for the pick, line 3 "Set on the ScanNCut: <material>"); please pick one.

## 24. Slice 8: CutcutGo (criteria 84 to 91)

ux-engineer, 2026-11-30. Written for Frage 502 at its default A (built as the spec says); if the customer answers otherwise this section goes. The Maker 3's clamps and tool-change line (20.3) and the HPGL rows hold. No new token, colour or glyph.

### 24.1 Machines tab (criterion 84)

- Built-in "Cricut Maker (CutcutGo)": plain lines, among them "Tool up Z 0 mm", "Tool down Z −10 mm", "Z feed 10 mm/min", "Left margin 40 mm", "Output CutcutGo"; line 2 "292.1 × 292.1 mm · CutcutGo".
- Own copy, Value fields after the work areas: **Tool up Z** (112, "mm") + **Tool down Z** (112, "mm"); **Z feed** (228, "mm/min"); **Left margin** (228, "mm", bar end 100). One step "Edit machine" each. Validation: "Left margin is 0 to 100 mm.", "Tool down Z is below Tool up Z.".

### 24.2 The page (criteria 85, 86, 88)

- Select bar Cut, Perforate, Score, Draw. Rows as HPGL without **Pressure** (absent, its value kept): Speed and Passes, Blade offset and Overcut; line 3 "20 mm/s, 1 ×". Material sets show Speed and Passes only; the Materials row's line 2 "<n> sets" (no tests).
- **No Test cut tool** in the rail (it varies Pressure, which CutcutGo does not write; C41): removed from the tree as on Design Space pages.
- Play bar: the clamps line of 20.3, "Load: pen in clamp A, blade in clamp B."; time axis (Speed is known).
- Output group machine line "Cricut Maker (CutcutGo) · CutcutGo". Export "<project> - <page>.nc", file type "CutcutGo G-code"; Send to machine absent. No text about hardware tests (no hint labels).

### 24.3 Decisions for veto (Proposal)

- **C39** Pressure absent on CutcutGo rows and sets; line 3 without it.
- **C40** Tool up Z and Tool down Z as a pair, Z feed and Left margin alone.
- **C41** No Test cut tool on CutcutGo pages; Materials line 2 without tests.

### 24.4 Implementer checklist (slices 6 to 8)

- Built-ins and own-machine fields of 22.1, 24.1; Carriage strip and lines of 22.2.
- DXF page as Design Space without materials; export names and types for GPGL, DXF, CutcutGo; Send absent on all three.

## 25. Slice 9: send (criteria 92 to 103)

ux-engineer, 2026-12-01 (ADR 0097 §8). One implementation with the laser and the CNC: the `0064` Connection group, the `0125` Send button with its cause table, the `0118` footer and the `0132` job list. **Supersedes** "Send to machine absent" in 22.3 and 24.2 for GPGL and CutcutGo pages, and section 4's "Connection group: absent". Design Space and DXF pages keep no Connection group, no Send and no footer (hidden, not disabled). No new token, colour or glyph.

### 25.1 Machines tab (criteria 92, 102)

- An own HPGL, GPGL or CutcutGo machine's body ends with the **Connection group** as on a laser or CNC machine. Built-in rows have no Connection group (they get one once copied). This is the CNC rule.
- **Flow control** (HPGL only): a two-cell strip "XON/XOFF" \| "RTS/CTS" (112 px cells, label "Flow control" over it, the Carriages strip look of 22.1). It is the first row of the Connection group, before the connector address, because it describes the cable, not the pairing. One step "Edit machine". A built-in HPGL row shows the plain line "Flow control XON/XOFF".
- A damaged flow control reads as XON/XOFF with the built damaged-value notice.

### 25.2 Link line: protocol (criterion 94)

An app of protocol 1 meeting a connector of protocol 0: the link line's failure look (`CircleAlert`, `--destructive`). The text is "This connector is older than the app." (37 characters). The spec's "Update the connector." is an instruction (M19). Send is greyed with the same text as its cause. Nothing is sent.

### 25.3 Send to machine (criteria 95, 96)

- The `0125` button beside Export, the same glyph, names, arming (`0134`) and busy look, on HPGL, GPGL and CutcutGo pages whose machine names a paired connector.
- **Causes:** row 3 of the `0125` cause table ("format the connector does not speak") now uses the dialect of the connector's last `ControllerInfo`:
  - "This connector drives a GRBL machine"
  - "This connector drives an HPGL cutter"
  - "This connector drives a GPGL cutter"
  - "This connector runs a laser" (a CutcutGo page meeting a connector in laser mode, `0161` criterion 101; M19)
  - "This connector runs a spindle" (a laser page meeting a connector in spindle mode)

  Before the app knows the dialect, Send stays enabled (reachability is never guessed, `0125` S3). A refusal by the connector (`DialectMismatch`) reads in the state line with the same text in the refusal look. The job list is unchanged.

### 25.4 Machine controls footer (criteria 97 to 99)

- **Footer:** heading, job block, job list, and the toolbar **Start / Resume**, **Pause**, **Stop**. It has the CNC slice 6 toolbar (N37), and it is absent in the browser build and without a paired connector.
  - Send job..., Home, Jog, Frame and Focus point are absent on every plotter page (hidden, not disabled) (C42). Send job... sends a file from disk, and a plotter page sends its own job. A CutcutGo page has the same toolbar, even though its connector is GRBL.
- **Progress** on HPGL and GPGL: bytes, not lines.
  - Bar: `aria-valuetext` "420 of 12,000 commands".
  - Counts line: "420 / 12,000 commands" (spec 0159 criterion 94: commands, not bytes).
  - Done line: "Completed, 12,000 commands".

  CutcutGo counts lines as GRBL (C43).
- **State texts (at most 70 characters):**
  - Pause holds after the current command; the state line reads "Paused".
  - Stop: "Stopped. The cutter finishes what it has already received." (59), polite. This replaces "Stopped at line <n>" on HPGL and GPGL.
  - GPGL not ready: "Cutter not ready: <word>." (for example "Cutter not ready: no media."). Neutral, no glyph, held bar, polite once. When the device reports ready, the line returns to "Running" with no notice.
  - Lost device: "Failed: Cutter disconnected" in the state line and the job list (the `0127` alert look).
- The play bar is not tied to the machine (as `0161` 21.5).

### 25.5 Connector launch (criterion 93)

Where `0169`'s launch form is built, its controller pick gains "HPGL serial" and "GPGL USB" after "GRBL serial". "HPGL serial" takes the port and baud fields of GRBL. "GPGL USB" takes one optional field "Device" (vendor:product, empty = first found). There is no new UI in `curvyo-connector-ctl` beyond its options.

### 25.6 Decisions for veto (Proposal)

- **C42** The plotter footer has Start / Resume, Pause and Stop. It has no Send job..., Home, Jog or Frame.
- **C43** HPGL and GPGL progress in commands (spec criterion 94); CutcutGo in lines.
- **C44** Flow control is the first row of the Connection group, as a two-cell strip.

### 25.7 Mismatch for the product owner

- **M19 (criteria 94, 101):**
  - "...Update the connector." and "...Switch it to Spindle (CNC)." are instructions. Causes and link lines state a state (`0125` 3, customer rule 2026-10-16).
  - Proposal: "This connector is older than the app.", "This connector runs a laser." and "This connector runs a spindle.".

### 25.8 Implementer checklist

- Connection group and the Flow control strip on own HPGL, GPGL and CutcutGo machines; absent on Design Space and DXF machines.
- Send causes from the dialect and the spindle mode; protocol link line.
- Footer with three buttons; byte progress; the Stopped, not-ready and disconnected texts.

## 26. Slice 10: weeding (criteria 104 to 113)

ux-engineer, 2026-12-01 (Frage 499 A). There is no new tool, token or glyph. The box and the weed lines are the operation's own output, drawn as its parts are drawn.

### 26.1 Unfolded Cut row (criteria 104, 108)

The order follows the row's built layout (Material pick, Carriage strip, numbers). Value fields as criterion 41; strips are `PresetStrip`.

1. **Depth** strip "Kiss cut" \| "Cut through" (two 112 px cells), directly above the Pressure and Speed pair. While Cut through is picked, **Through pressure** (228, "%") follows directly under the strip, before Pressure. On a CutcutGo page the strip shows with no Through pressure field, because Z carries the depth. On a Design Space page only the strip shows. On a DXF page the strip is absent.
2. At the end of the row, under a hairline, heading **Weeding** (11 px semibold muted, the fill block's heading look):
   - `PanelSwitch` **Box**.
   - `PanelSwitch` **Weed lines**.
   - While either is on: **Margin** (228, "mm"). The weed lines use Margin too when Box is off (criterion 106), so Margin follows both switches and does not sit under one of them (C45).
   - While Weed lines is on: **Direction** strip "Horizontal" \| "Vertical" \| "Both" (one row of three where the words fit, else the built two-row rule), then **Spacing** (112, "mm") + **Gap** (112, "mm").

   Values are kept while hidden.
3. Each change is one step "Edit settings". Wavy on a Maker 3 page has the same Weeding group. Perforate, Score and the pen kinds have none.

**Line 3:**
- Cut through puts "Through" before the pressure: "Through 90 %, 20 mm/s, 1 ×". On a Design Space page line 3 reads "Set in Design Space: <setting> - Cut through" (the criterion 60 rule).
- With weeding on, ", box", ", weed lines" or ", box, weed lines" is added (as the fills' ", underlay").
- An ellipsis at the row width; the whole line is in the tooltip.

**Validation:**
- "Margin is 0 to 50 mm."
- "Spacing is 5 to 200 mm."
- "Gap is 0.5 to 10 mm."
- "Through pressure is 1 to 100 %."

There is no material marker on Through pressure (it is always typed).

### 26.2 Canvas (criteria 107, 109)

- In the Operations view, the box and the weed lines are drawn in the Cut look of their operation from the same builder as the file. They have no hit target, no hover and no handle, and they cannot be selected.
- In the normal view they are not drawn: they are output, not items.
- In the Toolpath view they run after the parts in their real order (parts, weed lines, box) and are counted in the total and the time.

### 26.3 Decisions for veto (Proposal)

- **C45** One Margin field shown while Box or Weed lines is on.
- **C46** Depth strip above Pressure; Through pressure under it only while Cut through is picked.
- **C47** Weeding not drawn in the normal view.
- **C48** Line 3 "Through 90 %" and ", box, weed lines".

### 26.4 Implementer checklist

- Depth strip and Through pressure per page format; the Weeding group with its switches, Margin, Direction, Spacing and Gap.
- Operations and Toolpath view drawing, with no hit target; line 3 suffixes.
