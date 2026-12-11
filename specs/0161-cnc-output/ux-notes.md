# 0161 CNC output, slice 1 (MVP): UX notes

Revised 2026-11-28 by `docs/design-drafts/2026-11-machine-families/ux-unify.md` (one output page for all four families): the page stays the work area with the stock as a fixture (label included); the machine fields (Z travel, Spindle max, Safe height, Output, Connection) leave the Machine block for the Machines tab (supersedes 3 "Machine block"); Stock in the Fixtures tab and Tools in its own tab as 4 and 5 say; Side and Direction are Choice strips; Profile outside and inside are in the Select bar, rows, Output, Send and the machine controls footer in the Operations tab, Toolpath only at the page label, the play bar on the canvas, white laser fields. Withdraws the `plan.md` deviation "one panel in the Document tab".

**Superseded 2026-11-28 (customer revision):** no stock in the MVP and the laser's fixtures (customer, spec `Revision 2026-11-28`, criteria 3, 22): the page is the work area. The Machines tab is visible on every page kind (criterion 21). The CNC kind uses the customer's icon (criterion 23) wherever the kind is shown, not the placeholder glyph. Items marked Superseded below are obsolete.

ux-engineer, 2026-11-27. Slice 1 (criteria 1 to 20); section 17 adds slice 2 (criteria 24 to 32), sections 18 and 19 slices 3 and 4 (criteria 33 to 60), 2026-11-29; section 20 slice 5, sections 21 and 22 slices 6 and 7 (criteria 61 to 94), 2026-11-30; sections 23 to 26 slices 8 to 11 (criteria 95 to 131), 2026-12-01. Written from `specification.md` (Fragen 418, 425 to 428 answered), `docs/design-drafts/2026-11-machine-families/plan.md`, and checked against the laser page notes listed in `specs/0159-cutting-plotter/ux-notes.md` (header), whose sections 2 (Add page, kind chip) and 3 (shared output-page rules) apply here unchanged, plus `specs/0112-test-grid-and-materials/ux-notes.md` 7 (Materials tab rows), `specs/0125-send-to-machine/ux-notes.md` and `specs/0118-machine-control/ux-notes.md` (Send button, machine controls footer). Customer rules: the family looks and works like the laser page; no invented colour, kind is shape; no operating tips or hint labels; no success notice except the export notice; hidden, not disabled; no popups in the panel. Items marked (Proposal) are vetoable; section 13 lists them as N1 to N16.

Terminology: "tool band" is the strip a tool of diameter d sweeps; "ink" is `--toolbar-icon`; "virtual GRBL" as the spec.

## 0. What is reused

| Part | Reused from | Change for CNC |
|---|---|---|
| Add page, chip, Machine block, Output row, Connection group | `0159` 2, 3; `0098`; `0029` 8; `0064` | CNC fields; the Connection group stays (Send is in scope) |
| Fixtures tab | `0113` 3; holder look `0102` 5.2 | **Superseded 2026-11-28 (customer revision): no Stock section; the Fixtures tab is the laser's (criterion 22)** one section "Stock" |
| Materials tab | `MaterialsTab.tsx`, `MaterialRow.tsx` (`0112` 7) | a **Tools** tab in its place and pattern |
| Material pick and the typed lines | `MaterialPick.tsx`, `OperationSettingsBlock.tsx` (`0028` 8.3, 8.4) | a **Tool** pick; "typed" feeds; "Reset to tool" |
| Select-bar group, rows, unfolded row | `0111` 3, 6; `0029` 6.1 | two kind buttons; Side and Direction segments |
| Toolpath view, play bar | `0029` 3 to 5 | tool band, plunge dots, pass readout |
| Output group, Send, machine controls | `0029` 6.3 to 6.6; `0125` 2 to 5; `0118` 2 to 5 | no Start pick; Frame and Focus point absent |

## 1. Principle

**Superseded 2026-11-28 (customer revision): no stock: the page is the work area, Z = 0 is the material top the maker touches off** The page is the machine's bed with the stock on it. The maker assigns outlines to a profile outside or inside with one press, sees on the canvas which side the end mill will take away, and in the Toolpath view watches the tool centre run pass by pass with the width it cuts. The job is checked like a laser job, exported like one, and sent through the connector to the virtual GRBL exactly as to a real machine: nothing in the app knows the machine is simulated.

## 2. Tokens and symbols

One new token (added to `docs/design-system.md`):

| Token | Value | Use | Measured |
|---|---|---|---|
| `--tool-band` | `--cut` at 20 % (`#E2BDC5` over `--canvas-bg`; re-measured 2026-11-29 without a stock, section 17.2) | the strip a tool sweeps, centred on the tool-centre path, in the Operations and the Toolpath view | band against the canvas 1.39:1 (informational, like `--grid-minor`); the `--cut` centre line on the band 3.45:1, ink on the band 6.63:1; on the pasteboard and on overlapping bands the lines' white casing carries them (section 17.2) |

**Superseded 2026-11-28 (customer revision): no stock outline or stock ground** Existing: cutting moves `--cut`; rapids `--lane-line` dashed 4 on 3 (the laser's travel); plunge dots, rings, head and stock outline ink; stock ground `--toolbar-bg` (the holder board, `--cut` on it 4.30:1).

| Control | Symbol (16px custom on the 16 grid unless Lucide is named) |
|---|---|
| Profile outside | an 8px ink square inset 4px, around it a 1.5px `--cut` rounded square inset 1px |
| Profile inside | a 1.5px ink square inset 1px, inside it a 1.5px `--cut` rounded square inset 4px |
| Flat end mill (Tools tab rows, Tool pick) | a 4px-wide vertical shank with two diagonal flute strokes, flat end, ink |
| Tools tab | the flat end mill glyph |
| Stock (Fixtures tab on CNC pages) | **Superseded 2026-11-28 (customer revision): no Stock glyph** the holder glyph of `0102` 4.0 |
| Plunge | a 5px ink dot with a 1px white casing (canvas only) |

## 3. The page and the Document tab (criteria 1 to 3)

- **Superseded 2026-11-28 (customer revision): the reason "so the stock's top-left corner is at the page origin" goes; the page and the default stay, work zero per `adrs.md` CN10 as revised** **Page** = the profile's work area (300 x 300 mm), not editable, origin as the Origin corner control (built control), default **top left** so the stock's top-left corner sits at the page origin as the spec's Words say (N13, M6).
- **Superseded 2026-11-28 (customer revision): no stock on the canvas (N1)** **Stock** on the canvas (N1): the `0102` 5.2 board look, opaque `--toolbar-bg`, 1.5px ink outline with casing, from the page origin; label "Plywood · 10 mm" 11px ink in its corner at the origin side, drawn when the stock is at least 80 device px wide. Not hit, not selectable; its corners and centre are snap targets.
- **Superseded 2026-11-28 (customer revision): Safe height is measured above Z = 0, the material top** **Machine block**: profile row and state row (built); "Work area" line; Origin corner; **Z travel** (mm), **Spindle max** (rpm), **Safe height** (mm above the stock): the `0150` field look and commit rules, History "Edit Z travel", "Edit spindle max", "Edit safe height"; **Output** row "GRBL"; then the **Connection** group as built (`0064`). Laser-only rows absent (`0159` 3).

## 4. Fixtures tab: the Stock section (criterion 3)

**Superseded 2026-11-28 (customer revision):** the whole section is obsolete: no Stock section; the Fixtures tab is the laser's (criterion 22).

- Header "Fixtures", CNC chip. One section, heading "Stock". Rows (bar number field look, label inside left, unit inside right):
  1. **Width** (112, "mm") and **Height** (112, "mm") in one row.
  2. **Thickness** (112, "mm").
  3. **Material** (228, a text field, 1 to 40 characters, "Plywood").
- Ranges: Width and Height 1 to the work area; Thickness 0.1 to the Z travel. Outside: the typed text stays, validation chip, nothing written (`0111` 6.4) (criterion 3 "refused with the limit"). Each commit one step "Edit stock".

## 5. Tools tab (criterion 4)

- Strip entry after Operations, in the Materials tab's place (Materials is laser-only): the end mill glyph, name and tooltip "Tools"; only on CNC pages. Header "Tools", CNC chip.
- **Rows** (`0112` 7.3 look, 40px, 48 coarse): line 1 glyph, name ("Flat 3.175 mm"; F2 or double-click renames, 1 to 40 characters), armed trash; line 2 (11px muted) "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down". Creation order, no arrows.
- **+ Tool**: the `0113` 4.2 outline text button ("Tool"); adds "Flat 3.175 mm" with the defaults of criterion 4, unfolded, focus on Diameter; one step "Add tool". The name follows the diameter until the maker renames it (N2).
- **Unfolded tool** (body indented 16px, accent bar): Diameter (112, "mm") and Flutes (112, no unit) in one row; Feed (228, "mm/min"); Plunge (228, "mm/min"); Spindle (228, "rpm", up to the profile's Spindle max); Step-down (112, "mm"). One step "Edit tool" per commit.
- **Delete** (permit over refuse, N3): the armed trash of `0081`. A tool used by operations: the arming status reads "Press again to delete Flat 6 mm. Profile 2 then uses Flat 3.175 mm."; the second press removes it and moves those operations to the first remaining tool, one step "Remove tool". The last tool has no trash (hidden): a page always has a tool.

## 6. Operations: Profile (criteria 5 to 9)

### 6.1 Kind buttons

The `0111` 3 Operation group with **two** buttons, **Profile outside** and **Profile inside** (glyphs of section 2), both making the kind Profile with that Side (N4, M1). The reuse rule of `0111` 3.3 reads "the last Profile with that Side". Names and tooltips "Profile outside", "Profile inside".

### 6.2 Rows

- No Cuts last switch (absent); criterion 9 orders holes before their outline inside one operation, the list orders operations.
- Row of `0029` 6.1: line 2 run ring, "Profile · Outside · 3 items", time at the right (planner time, criterion 18); line 3 "Ø 3.175 mm, 10 mm deep, 4 passes, 800 mm/min" with "typed" after a typed feed ("800 mm/min typed").

### 6.3 Unfolded row (228px, `0111` 6.2 layout; the Tool pick where the laser has the Material pick)

1. **Tool** pick: `MaterialPick` look, full width x 28, end mill glyph, the tool's name at the right; inline list of the page's tools; one step "Use tool".
2. **Side**: `SegmentGroup` "Side", "Outside", "Inside"; one step "Edit settings".
3. **Superseded 2026-11-28 (customer revision): Depth is 0.1 mm to the profile's Z travel, default 3 mm (criterion 5)** **Depth** (112, "mm", 0.1 to the stock thickness, default the thickness) and a plain muted line at its right "4 passes" (the count from Depth and the tool's step-down, criterion 8; a state, not a tip).
4. **Direction**: `SegmentGroup` "Direction", "Conventional", "Climb"; default Conventional.
5. **Feed** (228, "mm/min") and **Plunge** (228, "mm/min"): the tool's values until typed; a typed field shows the `0028` 8.4 line "Tool 800" under it and the text button "Reset to tool" under the pair (N5).
- Commit, validation chip, one step "Edit settings" per commit (`0111` 6.4).

### 6.4 Operations view look (canvas)

**Superseded 2026-11-29 (Frage 437 A, slice 2):** section 17. The outline is ink now, the `--cut` line is the tool-centre path, and the band is centred on it (the same strip as below for Outside and Inside); the bullets below are obsolete where they differ.

- The item's outline: solid `--cut` 1 device px (it is cut along it).
- The **tool band** on the milled side: a strip one tool diameter wide (drawing scale) outside the outline for Outside, inside for Inside, in `--tool-band` (N6). The side is therefore visible before any toolpath is built.
- Not assigned, Output off, Show off as `0101` 13.2. Kind chips (`0101` 13.3) with the two glyphs.

## 7. Toolpath view and play bar (criteria 11, 17, 18)

- The `0029` 3 toggle on the page label. Drawn: the **tool centre path** solid `--cut` 1 device px over its **tool band** (the diameter, round caps and joins, `--tool-band`); **rapids** `--lane-line` dashed; a **plunge dot** where each pass starts; rings and arrowheads as `0029` 4. Passes at different depths share one drawn path (N7).
- **Head**: the `0029` ring, plus a 1px ink circle of the tool's diameter at the drawing's scale when it is at least 16 screen px across.
- **Play bar**: the laser's, time axis from the virtual GRBL's planner (criterion 18). Readout "2 min 3 s of 7 min 40 s · Z −5.00 mm" (the head's depth; "Z" and the minus as typed, tabular) (N8, M2).
- After the head: pale, as `0029` P7 (a cut path does not hide an earlier one the way stitches do).

## 8. Output group, Export, Send (criteria 10, 12 to 14, 19)

After the list, as `0029` 6.3: heading "Output", **machine line** "Generic GRBL router · GRBL", **checks**, **total**, the button row **Export job file** and, while the profile names a connector address, **Send to machine** (`0125` 2). No Start pick.

- **Checks** (`0029` 6.4 look and buttons):
  - **Superseded 2026-11-28 (customer revision): no stock check** block "2 items lie outside the stock." (criterion 10)
  - block "Profile 1 leaves the 300 × 300 mm work area." (the toolpath, criterion 10)
  - block "Profile 2 uses another tool. One tool per job for now." (criterion 4)
  - block "Profile 1: 1 item is too narrow for this tool." (criterion 7; the operation name unfolds the row, as `0029` P15, M3)
  - warn "Profile 1: 1 open path is not milled." (criterion 6)
  - warn "The machine is Generic GRBL router; its limits may not match yours."
  - the not-assigned, hidden and Output-off warns of `0029` 10.
- **Total**: "About 7 min 40 s", then "Runs 2 operations, 3 items." and "Cut 2.41 m · rapid 1.10 m · 8 passes".
- **Export**: save dialog "<project> - <page>.nc", file type "GRBL G-code (.nc)" (M4); notice and errors as `0159` 3. No step.
- **Send and machine controls**: the `0125` button, disabled states and state texts, and the `0118` footer (state line, progress, Pause, Stop, Home, Jog) as built; **Frame** and **Focus point** are absent on CNC pages (laser-only, `0159` 3). Done reads as for the laser.

## 9. The virtual GRBL in the app (criteria 15 to 19)

Nothing new in the app. The maker (or the demo) starts the virtual GRBL from the command line, starts the connector on its port and pairs it as any GRBL machine (`0127`, `0064`); the Connection group, the state line and the footer then behave as with real hardware, including GRBL's own error texts on a refused line (`0125` 5). The real-time option is a command-line flag, not a control (N9). No "simulated" badge: the profile name and the connector's device name already say which machine it is.

## 10. Keyboard

**Superseded 2026-11-28 (customer revision): no Stock fields** As `0159` 10, plus: Stock fields (Tab order Width, Height, Thickness, Material); Tools tab rows (list keys of `0112` 9), + Tool, the unfolded fields; Tool pick (Enter opens, arrows, Enter picks, Escape closes); Side and Direction segments (one Tab stop each, Left and Right). No new shortcut.

## 11. Texts (each at most 70 characters)

| Text | Kind |
|---|---|
| "2 items lie outside the stock." / "Profile 1 leaves the 300 × 300 mm work area." | **Superseded 2026-11-28 (customer revision): no stock check, only the work-area line** block |
| "Profile 2 uses another tool. One tool per job for now." | block |
| "Profile 1: 1 item is too narrow for this tool." | block |
| "Profile 1: 1 open path is not milled." | warn |
| "The machine is Generic GRBL router; its limits may not match yours." | warn |
| "Width is 1 to 300 mm." / "Thickness is 0.1 to 60.0 mm." / "Depth is 0.1 to 10.0 mm." / "Diameter is 0.1 to 25.0 mm." / "Spindle is 0 to 12,000 rpm." | validation chip (limits from the copy and the stock) |
| "Press again to delete Flat 6 mm. Profile 2 then uses Flat 3.175 mm." | arming status |
| "Exported Parts - CNC 1.nc." | export notice |

## 12. Accessible names, undo steps, states

- **Superseded 2026-11-28 (customer revision): no Stock fields** Names: Stock fields "Stock width, millimetres" and so on; Tools tab "Tools"; tool rows "<name>, <line 2>"; Tool pick "Tool"; radiogroups "Side", "Direction"; kind buttons "Profile outside", "Profile inside"; readout valuetext "2 min 3 s of 7 min 40 s, Z minus 5 millimetres".
- **Superseded 2026-11-28 (customer revision): no "Edit stock" step** Steps: "Add CNC page", "Edit stock", "Add tool", "Edit tool", "Rename tool", "Remove tool", "Assign to <name>", "Use tool", "Edit settings", "Reset to tool", "Edit Z travel", "Edit spindle max", "Edit safe height". None for views, slider, Play, picks opened, export.
- **Damaged values** (criterion 20): read as default with a notice.
- **Large**: 500 items with 10 passes: the Toolpath view draws one path per item (passes shared), the band as one stroked path; the planner time is computed off the frame, the readout shows "–" until it arrives (N10).

## 13. Decisions for veto (Proposal)

- **Superseded 2026-11-28 (customer revision): no stock** **N1** Stock in the holder-board look, labelled with material and thickness.
- **N2** A new tool is named from its diameter until renamed.
- **N3** Deleting a used tool moves its operations to the first remaining tool; the last tool cannot be deleted (no trash).
- **N4** Two Select-bar buttons, Profile outside and Profile inside. **Amended 2026-11-29 by N21 (section 18.2):** a third, Profile on the line.
- **N5** Feed and Plunge follow the tool until typed, with "Tool 800" and "Reset to tool" (the material pattern).
- **N6** The Operations view shows the tool band on the milled side (**amended 2026-11-29, Frage 437 A:** centred on the `--cut` tool-centre path, the outline in ink, section 17).
- **N7** Passes share one drawn path; the readout gives the depth.
- **N8** Play-bar readout adds the head's Z.
- **N9** No app control or badge for the virtual GRBL.
- **N10** Readout "–" until the planner time arrives.
- **N11** Tools tab in the Materials tab's place, CNC pages only.
- **N12** `--tool-band` at 20 % of `--cut`.
- **Superseded 2026-11-28 (customer revision): the reason is the work-area corner, not a stock corner** **N13** Origin corner default top left (the stock's corner at the page origin).
- **N14** Depth shows its pass count beside it.
- **N15** Frame and Focus point absent on CNC pages.
- **N16** No Cuts last switch on CNC pages.

## 14. Mismatches for the product owner and the architect

- **M1 (criterion 5):** one kind Profile with a Side pick stays; the Select bar offers it as two buttons (N4). Architect: what "Outside" means for an item with holes (criterion 6 says the part keeps its size, so its holes must keep theirs: holes are offset inward). Please state it in the criterion.
- **M2 (criterion 11):** "cutting moves in one colour per operation" conflicts with the accepted laser rule (no operation colours; rings carry identity). Proposal: every cutting move `--cut`, operations told apart by their run rings and the selected row; the readout shows the head's Z.
- **M3 (criterion 7):** "Too narrow for this tool" on the row: shown as a block check whose operation button unfolds the row (`0029` P15), not as a row line.
- **M4 (criterion 12):** file name `<page name>.nc` differs from the laser's "<project> - <page>" (as `0159` M6). The laser's GRBL export uses `.gcode`; `.nc` here as the spec says.
- **M5:** the spec's "UX notes" section should point to this file.
- **Superseded 2026-11-28 (customer revision): work zero is the work area's front-left corner on the material top (`adrs.md` CN10 as revised)** **M6 (Words "Stock", architect):** the stock's top-left corner is at the page origin and Z = 0 on its top; a real GRBL router's machine origin is usually front left with Y growing away from the operator. The page keeps the spec's top-left (N13); the export transform from page coordinates (Y down) to G-code work coordinates (Y up, zero at the stock corner the maker touches off) is the architect's to state.
- **M7 (slice 2, criterion 27):** an open path in a Profile is assigned, so the Not assigned look (no chip, criterion 28) hides its assignment. Proposal N17: the Output-off look (Not assigned with muted chips). Please change criterion 27 to read so.

## 15. Design system

**Superseded 2026-11-28 (customer revision): the "Stock (`0161`)" design-system row is not added** Token `--tool-band` added now. Rows at acceptance: "Stock (`0161`)", "Tools tab (`0161`)", "Tool pick and typed feeds (`0161`)", "Profile look and tool band (`0161`)", "Play bar Z readout (`0161`)".

## 16. Implementer checklist

- Add page CNC (`0159` 2); page = work area; Machine block CNC fields with the Connection group.
- **Superseded 2026-11-28 (customer revision): no Stock section, no stock drawn** Fixtures tab Stock section; stock drawn from the origin.
- Tools tab: rows, + Tool, unfolded fields, armed delete with reassignment, no trash on the last tool.
- Select bar Profile outside and inside; rows; unfolded Tool pick, Side, Depth with pass count, Direction, typed feeds.
- Operations view: outline plus tool band on the milled side; Toolpath view: centre path, band, rapids, plunge dots, head with tool circle, Z readout.
- Output group checks, total, Export ".nc", Send and the footer without Frame and Focus point.

## 17. Slice 2: the Operations view shows the cut (criteria 24 to 32)

ux-engineer, 2026-11-29 (Frage 437 A). Replaces section 6.4 and the slice 1 build's look (items in their own style with kind chips, `family_look.rs`). The look follows the laser's (`0101` 13.2, `0111` 5): the same toggle at the page label, the same rules; a CNC page draws what each Profile cuts away. Nothing in the panel changes.

### 17.1 Look of a Profile (criteria 24 to 26)

Per item and Profile, bottom to top:

1. **Tool band**: the tool-centre path stroked as wide as the tool's diameter (drawing scale, so it scales with the zoom; never widened, it is the measure), round caps and joins, filled once in `--tool-band`. One shape per path, so its own overlaps (inside corners) do not darken; bands of different paths or Profiles overlap and darken, which shows where the tool runs twice.
2. **Item outline**: every contour of the item (outer and holes), solid ink (`--toolbar-icon`), 1 device px, over the white casing of `0101` 13.2.
3. **Tool-centre path**: solid `--cut`, 1 device px, over the white casing.

- **Outside** therefore reads as a band outside the ink outline with the red line in its middle, **Inside** as the same inside; an Outside item with holes gets an inside band in each hole (criterion 25), so part and holes show the size they keep.
- The item's own fill and stroke are not drawn.
- **Not drawn** (criterion 26, N19): depth, step-down, passes (one band per path), direction, rapids, plunge dots, arrowheads, run rings. They are the Toolpath view's.
- Several Profiles on one item: each with its three layers, in list order, the later on top.

### 17.2 Measured (`--tool-band` = `--cut` at 20 %, WCAG 2.x)

There is no stock ground any more (customer revision 2026-11-28): the band lies on the page (`--canvas-bg` by default) and, outside the work area, on the pasteboard.

| Ground | Band | Band on ground | `--cut` line on band | Ink outline on band |
|---|---|---|---|---|
| `--canvas-bg` | `#E2BDC5` | 1.39:1 | 3.45:1 | 6.63:1 |
| white page | `#F4CFD5` | 1.43:1 | 4.13:1 | 7.93:1 |
| `--pasteboard-bg` | `#BB96A1` | 1.33:1 | 2.24:1 | 4.30:1 |
| two bands on `--canvas-bg` | `#DD9AA7` | | 2.59:1 | 4.98:1 |

- Where the red line falls under 3:1 (pasteboard, overlapping bands), its white casing carries it: `--cut` on white 5.88:1, ink on white 11.31:1. Both lines stay readable on every ground.
- The band is informational (like `--grid-minor`): the side is read from where the red line lies against the ink outline, both above 3:1; the band makes the cut width visible at a glance.
- **20 % stays** (N12): 15 % drops the band to 1.28:1 on the canvas, hard to see as an area; 25 % gains little (1.52:1) and darkens overlaps (ink on two bands 4.35:1). The Toolpath view uses the same token.

### 17.3 Items the Profile skips (criterion 27)

- **Open path** ("Open path: not milled"): the Output-off look (the Not assigned look with its chips muted): assigned, but it does not run (N17).
- **Too narrow for the tool** (the block check of criterion 7): every contour as a solid 1 device px ink line over the white casing, no band, no centre line, chips as built (N18). It differs from Not assigned (dimmed, dashed `--lane-line`, no chip) in line shape, weight and chip, and from a milled item by the missing red. No red and no new colour: nothing is cut, and red means "cut". The check's count selects the item. If the builder skips a single contour (a hole smaller than the tool) and mills the rest, only that contour takes this look.

### 17.4 States, live, outside (criteria 28 to 30, 32)

- Laser rules unchanged, as `0159` 18.2; fixtures drawn as built.
- An edit that changes a Profile's cut shows the new bands in the frame of the edit, during a drag on every pointer move; one undo the old bands in its frame. Depth, step-down, feeds and Direction leave the look unchanged. A tool diameter change of many items: no progress mark (N20).
- **Outside the work area**: drawn where it falls, on the pasteboard too; nothing clipped; the check names it.

### 17.5 Toolpath view (criterion 31)

Unchanged but for an arrowhead at each path start, the `0029` 4 look (as `0159` 8).

### 17.6 Decisions for veto (Proposal)

- **N17** An open path in a Profile is drawn in the Output-off look.
- **N18** The too-narrow block look: solid ink outline, no band, no red, chips kept.
- **N19** No depth, passes, direction, rapids or plunge dots in the Operations view.
- **N20** No progress mark while bands rebuild.

### 17.7 Implementer checklist

- Operations view per Profile: band (stroked tool-centre path, diameter wide, round, `--tool-band`, one fill per path), ink outline, `--cut` centre path; casings under both lines; list order.
- Holes of an Outside item get inside bands; open paths in the Output-off look; too-narrow items in the block look.
- Same-frame update and undo; cached per item by the page revision (criterion 32).
- Toolpath view: arrowhead at each path start.
- `docs/design-system.md`: token `--tool-band` re-measured; rows "Machines tab" and "Output page of any family" carry the slice 2 look (changed 2026-11-29).

## 18. Slice 3: Profile on the line, Pocket, Drill, the drill tool (criteria 33 to 47)

ux-engineer, 2026-11-29 (Frage 496 A). Section 17 holds for the new kinds. No new token or colour: everything the tool cuts is `--cut` and `--tool-band`, outlines ink.

### 18.1 Glyphs (criterion 33)

16 x 16 grid, ink, `currentColor`, 1.5 px stroke unless named, polylines only (a circle is a regular 32-gon); `OperationGlyphs.tsx` and `operation_symbol.rs` (`family_symbol`) draw the same coordinates. The built convention holds: a thin solid line is the item's outline, a dashed line the tool path.

| Kind | Glyph |
|---|---|
| Profile outside, inside | built |
| Profile on the line | a 1 px solid square (2.75, 2.75) to (13.25, 13.25) and, on it, the same square dashed 3 on 1.5 at 1.5 px: the path on the outline |
| Pocket | a 1 px solid square (1.25, 1.25) to (14.75, 14.75); a square (4.25, 4.25) to (11.75, 11.75) dashed 3 on 1.5; a solid square (7, 7) to (9, 9): rings inward |
| Drill | a 1 px circle of radius 5.5 centred on (8, 8) and a filled 3 x 3 square at its centre: a hole and its point. Not Lucide `Drill` (the Tools tab glyph) and not the Drill tool glyph (18.5) |

### 18.2 Select bar (criterion 33)

Order **Profile outside, Profile inside, Profile on the line, Pocket, Drill** (N21): N4's rule (one button per Side, a press makes a Profile with that Side) gains the third Side; 5 x 28 + 4 x 4 = 156 px. Names and tooltips the kind words; "Profile on the line" reuses the last Profile with that Side (`0111` 3.3).

### 18.3 Operations view (criterion 42)

Bottom to top per item and operation, as 17.1: area fill, item outline (ink 1 device px over casing), tool lines (`--cut` 1 device px over casing).

| Kind | Fill (`--tool-band`) | Red lines |
|---|---|---|
| Profile on the line | the band centred on the outline (half the tool each side); open paths too | the tool-centre path, which lies on the ink outline and covers it |
| Pocket | the union of all ring bands of the item, **filled once** (overlaps do not darken; islands stay unfilled, their outline ink) | every ring, and every link cut at depth (a retract-and-rapid link is travel and not drawn) |
| Drill | a disc of the drill's diameter at each point; overlapping discs of one operation filled once | a cross at each point, arms 4 screen px each side, screen-constant |

- Union filled once (N22): stacked 20 % layers darken (two on `--canvas-bg` give `#DD9AA7`, `--cut` on it 2.59:1); one fill keeps the slice 2 figures.
- A circle larger than the drill: its ink outline, the disc at its centre; the gap between them shows it (the warn check names it).
- Skipped and too-narrow items as 17.3 (Pocket's "too narrow" gets the N18 block look).

Measured (WCAG 2.x, script 2026-11-29; `--tool-band` = `--cut` at 20 %):

| Ground | Fill | `--cut` line on fill | Ink on fill | `--cut` on casing |
|---|---|---|---|---|
| `--canvas-bg` | `#E2BDC5` | 3.45:1 | 6.63:1 | 5.88:1 |
| white page | `#F4CFD5` | 4.13:1 | 7.93:1 | 5.88:1 |
| `--pasteboard-bg` | `#BB96A1` | 2.24:1 (the casing carries it) | 4.30:1 | 5.88:1 |

### 18.4 Toolpath view (criterion 43)

Rings, links, retracts and pecks from the builder as built (cutting moves `--cut` over the band, rapids dashed, a plunge dot per peck, arrowheads). Readout during a Drill: "2 min 3 s of 7 min 40 s · Z −4.00 mm · peck 2 of 3" ("peck" only while the head is in a Drill).

### 18.5 Tools tab: tool kinds (criterion 35)

- **Adding**: "+ Tool" becomes the Fixtures-tab add bar (`FixtureAddBar` look: 28 px glyph buttons, one Tab stop, arrows move) at the right of the "Tools" heading, one button per kind: **Flat end mill, Drill** (slice 4 adds Ball end mill and V-bit before Drill). Name and tooltip the kind word; a press adds that tool with its defaults, unfolded, focus on Diameter, one step "Add tool". The kind is fixed from then on (criterion 35): no Kind control on the tool.
- **Rows** line 1: the tool's glyph (16 px) before the name.
- **Tool glyphs** (16 grid, ink, 1.5 px; shank the closed polyline (6.25, 1) (9.75, 1) (9.75, 6) (6.25, 6) in each):

| Tool | Body below the shank |
|---|---|
| Flat end mill | closed (5.25, 6) (10.75, 6) (10.75, 15) (5.25, 15); 1 px flutes (5.25, 9) to (10.75, 7), (5.25, 13) to (10.75, 11) |
| Drill | closed (5.25, 6) (10.75, 6) (10.75, 13) (8, 15) (5.25, 13); 1 px flutes (5.25, 9) to (10.75, 7), (5.25, 12) to (10.75, 10) |
| Ball end mill (slice 4) | (5.25, 6) (10.75, 6) (10.75, 12) (10.4, 13.4) (9.4, 14.6) (8, 15) (6.6, 14.6) (5.6, 13.4) (5.25, 12) closed; 1 px flute (5.25, 9) to (10.75, 7) |
| V-bit (slice 4) | closed (5.25, 6) (10.75, 6) (10.75, 8) (8, 15) (5.25, 8); no flutes |

- Unfolded Drill tool: Diameter ("mm"), Plunge ("mm/min"), Spindle ("rpm"); no Flutes, Feed or Step-down.
- **Tool pick** of an operation lists only the kinds it takes (criterion 35), each with its glyph.

### 18.6 Rows and unfolded rows (criteria 34, 36, 37, 41)

Numbers are the settings Value field with its fill bar (Frage 438 A), 112 in a pair, 228 alone. Bar ends: Depth and Peck as criterion 41 (Z travel; the operation's Depth), Step-over 90 %, Feed and Plunge 5,000 mm/min as built (M9). Each commit one step "Edit settings".

| Kind | Line 2 / line 3 | Unfolded |
|---|---|---|
| Profile | "Profile · On the line · 3 items" / as built | Side strip gains **On the line** ("Outside", "Inside", "On the line" in one row) |
| Pocket | "Pocket · 2 items" / "Ø 3.175 mm, 3 mm deep, 3 passes, 40 %" | Tool pick; **Depth** ("mm") with its "3 passes" line (N14); **Step-over** ("%"); Direction strip; Feed + Plunge (typed lines as N5) |
| Drill | "Drill · 3 items" / "Ø 5 mm, 6 mm deep, peck 2 mm" | Tool pick; **Depth** + **Peck** ("mm"); Plunge (typed line as N5) |

Texts (at most 70 characters, measured): warn "3 holes are larger than the drill; drilled at their centre only." (64; M10); block "Pocket 1: 1 item is too narrow for this tool." (45); warn "Pocket 1: 1 open path is not milled." Validation: "Step-over is 10 to 90 %.", "Peck is 0 or 0.1 to 6.0 mm." (the upper end is the Depth).

### 18.7 Decisions for veto (Proposal)

- **N21** A third Select-bar button "Profile on the line".
- **N22** Pocket rings, drill discs and V-carve discs are one union filled once.
- **N23** Drill drawn as disc and a 4 px red cross.
- **N24** Tool kinds are chosen by an add bar of glyph buttons; no Kind control afterwards.
- **N25** Glyphs of 18.1 and tool glyphs of 18.5.

### 18.8 Mismatches for the product owner

- **M8 (criteria 33, 48):** the bar has no single Profile button (N4); Proposal N21 adds "Profile on the line". Also "the Operations tab's Add offers the same kinds": the built tab has no Add group; please strike it (as `0159` M9).
- **M9 (criterion 41):** "feeds at the machine's max feed" against the built bar end of 5,000 mm/min (design system, Frage 438 A row). Proposal: keep 5,000 for every family's Feed and Plunge.
- **M10 (criterion 37):** the warn check "3 holes are larger than the drill and are drilled at their centre only." is 71 characters; Proposal "3 holes are larger than the drill; drilled at their centre only." (64).

## 19. Slice 4: tabs, V-carve, ball end mill, V-bit (criteria 48 to 60)

ux-engineer, 2026-11-29 (Frage 497 A). Section 18 holds.

### 19.1 Glyphs and Select bar

| Kind | Glyph (rules as 18.1) |
|---|---|
| V-carve | polyline (2, 3) (8, 13) (14, 3): a V-groove |

Order **Profile outside, Profile inside, Profile on the line, Pocket, Drill, V-carve**, then the built **Tabs** toggle (`TabsGlyph`, 4 px gap) while a selected item runs in a Profile and the Toolpath view is off (criterion 51): 6 x 28 + 5 x 4 + 4 + 28 = 220 px.

### 19.2 Operations view (criterion 55)

| Item | Look |
|---|---|
| Tabs | over each tab span (Width + D along the tool-centre path) the band and the red tool-centre path are not drawn; the band pieces keep their round caps (radius D / 2), so the unfilled bridge is lens-ended: Width long on the tool-centre path, Width + D at the part's edge (the material left at full depth, M12). Across the bridge at its centre a 1.5 px ink bar over a 1 px white casing, as long as the band is wide (never under 8 screen px). The ink outline runs on (N26) |
| V-carve | the union of the cutting discs at Z = 0 filled once in `--tool-band`; the medial axis as `--cut` 1 device px over casing; the outline ink. An uncut middle stays unfilled |
| Ball end mill, V-bit band | as Profile, at the width criterion 55 gives; nothing else changes |
| Tab handles | on the selected item's outline, as `0139` (Parameter handle; drag, Add tab, Delete) |

Measured as 18.3 (the same three layers). The tab bar: ink on casing 11.31:1, ink on the band 6.63:1.

### 19.3 Toolpath view (criterion 56)

XYZ moves from the builder as built: tab lifts and V-carve depth changes are XY lines in the cut look; the readout's Z follows the marker ("Z −4.50 mm" over a tab).

### 19.4 Rows and unfolded rows (criteria 48, 49, 52, 54)

| Kind | Line 3 | Unfolded |
|---|---|---|
| Profile | as built | after Feed and Plunge, under a hairline, the **Tabs** block of `0139` (sub-heading with the Tabs glyph): **Count** (no unit) + **Width** ("mm"); **Height** ("mm"); **Skip inner shapes** (the built on/off look); "Placed: 3 per path" muted while fewer are placed. Value fields (criterion 54; M11) |
| V-carve | "V 90° 12.7 mm, max 3 mm" | Tool pick (V-bits only); **Max depth** ("mm"); Feed + Plunge |
| V-bit tool | line 2 "90° · tip 0 mm · 800 mm/min · 12,000 rpm" | **Angle** ("°", bar end 150) + **Diameter** ("mm"); **Tip** ("mm"); Feed; Plunge; Spindle; Step-down |
| Ball end mill tool | as Flat end mill | as Flat end mill |

Texts: warn "1 item is wider than the V-bit reaches; its middle stays." (57); warn "V-carve 1: 1 open path is not milled."; validation "Height is 0.1 to 6.0 mm." (upper end the Depth), "Angle is 20 to 150°.", "Tip is 0.00 to 1.00 mm.".

### 19.5 Decisions for veto (Proposal)

- **N26** The tab look: band and red path broken over the span, round caps leave the Width unfilled, an ink bar across.
- **N27** V-carve: the cut area at Z = 0 filled once, the axis red.
- **N28** Order of the Select bar with V-carve last before the Tabs toggle.

### 19.6 Mismatch for the product owner

- **M11 (criterion 54):** CNC Tabs numbers are Value fields; the laser's Tabs group (`0139`) keeps its bar number fields, so the two Tabs blocks differ. Left as is now; one of them follows the other in a later slice (customer's choice when it comes up).

- **M12 (architect and product owner, criteria 49, 50):** criterion 49 measures the tab Width along the item's outline, criterion 50 leaves a span of Width + D on the tool-centre path; with a tool of diameter D the bridge is then Width on the centre path and Width + D at the part's edge, so both cannot hold. Please state which Width the maker types (the drawing of 19.2 follows the builder either way).

### 19.7 Implementer checklist (slices 3 and 4)

- Glyphs of 18.1 and 19.1, tool glyphs of 18.5; bar order with the third Profile button and the Tabs toggle.
- Operations view: band, outline, red lines; unions filled once; drill discs and crosses; tabs and V-carve looks; Toolpath readout peck and Z.
- Tools tab add bar and kinds; Tool pick filtered by kind.
- Rows, Value fields, strips, Tabs block, texts.

## 20. Slice 5: tool library (criteria 61 to 70)

ux-engineer, 2026-11-30 (Fragen 418 A, 433 A). Sections 5 and 18.5 hold for row, glyph and add bar; the list becomes the maker's library, as the Machines tab and the laser's materials. No new token or colour.

### 20.1 Tools tab (criteria 61, 62, 65)

- **Order:** the four built-ins (Flat 3.175 mm, Ball 3.175 mm, V 90° 12.7 mm, Drill 3 mm), then the maker's own tools in creation order; then, only when there are any, the heading **In this project** (11 px semibold muted) with the stored tools the library lacks.
- **Line 1:** glyph, name, the Machines tab's **Duplicate** button (`Copy`, tooltip "Duplicate", name "Duplicate <name>", Ctrl+D; makes "<name> copy", unfolded, its name in rename; one step "Duplicate tool"), then on own tools the library sync toggle (`0116`) and the armed trash. Built-ins: no rename, sync or trash; their body is plain lines (the Machines tab built-in look).
- **Rename** (criterion 62): F2 or double-click, 1 to 40 characters, Enter or leaving commits, Escape cancels, empty reverts; one step "Rename tool".
- **Delete armed** (replaces N3 for library tools): "Press again to delete Upcut 6. Pages keep their copy." (53; a long name is cut with an ellipsis so the text keeps 70 characters, whole in the tooltip and accessible name); the second press one step "Delete tool"; pages that use it keep their stored copy (In this project).
- **In this project rows:** line 2 "Not in your library" (11 px muted) and the 24 px `BookmarkPlus` button "Save to library" in the trash slot, one step. Their body as built-ins (plain lines). Offered in the Tool pick after the library tools.
- **Damaged:** one row "Damaged tool" with the reason on line 2; not in any pick.
- The add bar (18.5) adds own library tools; nothing else changes there.

### 20.2 Feeds table in the unfolded tool (criterion 63)

Own tool, after Diameter and Flutes (and the kind's own fields of 18.5 and 19), Value fields as 18.6:

1. Heading **Feeds** (11 px semibold muted).
2. Block **Default** (heading 24 px, "Default" 12 px semibold, no rename, no trash): **Feed** (228, "mm/min"), **Plunge** (228, "mm/min"), **Spindle** (228, "rpm"), **Step-down** (112, "mm"): the tool's built fields in their built sizes, moved under the heading. A Drill: Plunge and Spindle only.
3. One block per material row, the same fields; heading 24 px: the material name 12 px semibold (F2 or double-click renames in place, 1 to 40 characters) and the armed trash 24 px at the right.
4. **+ Material** (outline 228 x 28, `Plus`): adds a row copied from Default with its name open in rename; the name starts as the page's Material when that is not Default and the tool has no row for it, else "Material <N>".

Each change one step "Edit tool". Built-in tools show the same blocks as plain lines.

### 20.3 Material pick on the page (criterion 64)

- In the Document tab's Machine group, directly under the profile row (CNC has no Work area pick), the Work area pick's component: label "Material: Default", inline list "Default" and the material names (sorted, case-insensitive duplicates merged). One step "Use material".
- **Operation rows:** the Feed and Plunge fields show the tool's row for the page's material; the `0028` 8.4 line under a typed field reads "Tool 1200" (the value the tool gives for this material); Reset to tool as N5. Line 3 unchanged.
- **Warn check** per tool without the material's row: "Flat 3.175 mm has no feeds for MDF; Default is used." (52). With long names the line keeps 70 characters: the tool name is cut first with an ellipsis (down to 12 characters), then the material name; the tooltip and the check's accessible name hold it whole.

### 20.4 Texts

Validation: "Name is 1 to 40 characters." (tools and material rows), the built ranges for the numbers. "Damaged tool" reasons as `0028` 10.4.

### 20.5 Decisions for veto (Proposal)

- **N29** Built-ins first, own tools, then "In this project"; Duplicate on every row; built-ins read-only plain lines.
- **N30** The Feeds table as blocks under one heading, Default first, the built fields moved into it.
- **N31** + Material names the new row after the page's Material when it can.
- **N32** The page's Material pick under the profile row; warn check cut to 70 characters tool name first.

### 20.6 Mismatches for the product owner

- **M13 (criterion 61):** "Copy" is the Machines tab's Duplicate (same glyph and Ctrl+D), so every library copies the same way; the copy's name stays "<name> copy".
- **M14 (criteria 61, N3):** with built-ins always present a page always has a tool, so deleting a used own tool no longer moves operations to another tool: they keep the stored copy (criterion 65). N3's "moves those operations to the first remaining tool" is replaced for library tools.

### 20.7 Implementer checklist

- Tools tab as a library: order, Duplicate, sync, armed trash, In this project with Save to library, damaged rows.
- Feeds blocks with Default and material rows; + Material naming.
- Material pick in the Machine group; feeds per material; "Tool 1200" lines; truncated warn check.

## 21. Slice 6: tool changes (criteria 71 to 83)

ux-engineer, 2026-11-30. Reused: the plotter's tool-change line on the play bar (`0159` 20.3, C28), the Materials list's reorder (`0112` 9: drag, Alt+Up and Alt+Down), the fabric information line (`0160` 22.5), the `0118` footer. No new token, colour or glyph beyond one Lucide symbol (`ArrowDownToLine` for Probe).

### 21.1 Tool numbers on the rows (criterion 72)

- While the job uses **two or more tools**, line 3 starts with the tool number and the tool's name in place of the "Ø" value: "T2 · Drill 3 mm, 6 mm deep, peck 2 mm", "T1 · Flat 3.175 mm, 10 mm deep, 4 passes, 800 mm/min". With one tool line 3 stays as built: no "T1" (N33).
- The line ends in an ellipsis at the row width; tooltip and accessible name hold it whole. An operation of which nothing runs gets no number.

### 21.2 Output group: Group by tool and the tool order (criteria 73, 74)

Under the machine line, above the checks, **only while the job uses two or more tools** (hidden, not disabled; with one tool both change nothing; the stored values stay) (N34):

1. `PanelSwitch` **Group by tool**; one step "Group by tool". No line under it.
2. The **tool order**, `role="list"` "Tool order": one 28 px row per tool in run order: "T1" (12 px semibold tabular, 20 px box), the tool glyph 16 px, the name 12 px ink, " · 2 operations" 12 px muted. The name is cut first with an ellipsis so the row fits 228 px; tooltip and accessible name whole ("T1, Flat 3.175 mm, 2 operations").
   - **Group by tool on:** the Materials list's reorder: drag a row (drop line and ghost as there), or Alt+Up / Alt+Down on the focused row; one Tab stop, Up, Down, Home, End move the focus. One step "Tool order"; the T numbers, line 3 of the rows and the run rings change in the same frame.
   - **Off:** the same rows as plain lines, run order, no drag, no focus stop, not greyed (they state what runs).
3. **Stick-out line** (GRBL, Probe off, at least one change), the `0160` 22.5 information look: the Flat end mill glyph 12 px muted, then 12 px ink "2 tool changes without probe: tools need the same stick-out." (60). Not a check: no warn colour, no focus, no press.

### 21.3 Total and Toolpath view (criterion 77)

- **Total**: "About 7 min 40 s + 2 tool changes" (the planner time of the moves, then the count; " + 1 tool change" singular). The other two total lines unchanged.
- **Play bar second line** (`0159` 20.3, C28), on a CNC page whose job has a tool change: before Play "Load: T1 Flat 3.175 mm."; standing at a change "Tool change: put in T2 Drill 3 mm." or, Probe on, "Tool change: put in T2 Drill 3 mm, then probe."; otherwise empty. The line is there, empty or not, whenever the job has a change, so the bar never changes height during a run; minimum bar width 440 px. A long name is cut first with an ellipsis; the tooltip and the polite live region hold it whole.
- Play stops at every change; the next Play continues; a slider drag passes changes without stopping. The readout ("· Z −5.00 mm") is unchanged. The probe move is the built plunge dot; no new canvas mark.

### 21.4 Machines tab: change and probe fields (criteria 75, 76)

In an own CNC machine's body, after Safe height, Value fields with their bars (18.6):

1. **Change height** (112, "mm", bar end the Z travel) + **Spin-up** (112, "s", bar end 30).
2. **Probe**: the capability `ToggleButton` (the Air assist look), Lucide `ArrowDownToLine`, label "Probe".
3. While Probe is on (absent while off, values kept): **Plate** (112, "mm"; accessible name "Plate thickness, millimetres") + **Distance** (112, "mm"; "Probe distance, millimetres"); **Probe feed** (228, "mm/min", bar end 500).

Each change one step "Edit machine". Built-in Generic GRBL router: plain lines "Change height 30 mm", "Spin-up 3 s", "Probe Off". Validation chips: "Change height is 5.0 to 60.0 mm." (from Safe height to the Z travel), "Spin-up is 0 to 30 s.", "Plate thickness is 0 to 50 mm.", "Probe feed is 10 to 500 mm/min.", "Probe distance is 1 to 60 mm.".

### 21.5 Machine controls on CNC pages (criterion 79)

- The `0118` footer on a CNC page whose machine names a connector address (GRBL and grblHAL, 22.3): heading "Machine controls", job block, toolbar **Start / Resume**, **Pause**, **Stop** (N37, M16), the `0118` glyphs, names, enabling, busy and state texts. Send job..., Home, Jog and Frame absent until slice 8 (Frame and Focus point stay laser-only, N15).
- At an `M0` the state line reads the connector's text, "Paused at line 412: Tool change: T2 Drill 3 mm" (wraps in the 212 px left of Unlock; the tool name as the file comment writes it); Resume sends the resume. The play bar is not tied to the machine.

### 21.6 Texts (at most 70 characters, measured)

| Text | Kind |
|---|---|
| "2 tool changes without probe: tools need the same stick-out." (60) | information line |
| "About 7 min 40 s + 2 tool changes" | total |
| "Load: T1 Flat 3.175 mm." / "Tool change: put in T2 Drill 3 mm, then probe." (46) | play bar line |
| "T1, Flat 3.175 mm, 2 operations" | tool order row name |
| "Change height is 5.0 to 60.0 mm." / "Probe feed is 10 to 500 mm/min." | validation chip |

Steps: "Group by tool", "Tool order", "Edit machine". Damaged Tool order or Plate thickness: the built damaged-value notices (criterion 82).

### 21.7 Decisions for veto (Proposal)

- **N33** Line 3 names "T<n> · <tool>" only while the job uses two or more tools.
- **N34** Group by tool and the tool order are shown only while the job uses two or more tools.
- **N35** Tool order rows reorder as the Materials list (drag, Alt+arrows); plain lines while grouping is off.
- **N36** The tool-change and Load texts on the plotter's second play-bar line; the Z readout stays.
- **N37** The CNC footer has Start / Resume, Pause and Stop.
- **N38** Probe fields shown only while Probe is on; Plate and Distance as short inside labels.

### 21.8 Mismatches for the product owner

- **M15 (criterion 72):** the example "T2 · Drill 3 mm" replaces line 3's "Ø" value (the rest of line 3 stays) and appears only with two or more tools (N33). Please word it so.
- **M16 (criterion 79):** Pause is not named. The `0118` toolbar has it and GRBL's feed hold is the gentle stop; Proposal N37 shows it with Start / Resume and Stop. Please add it, or say it waits for slice 8.
- **M17 (criterion 79):** "the Connection group stays in slice 8": since `ux-unify` the Connection group lives in the CNC machine's body in the Machines tab, and the slice 1 build sets the address on a saved profile (`plan.md`, Deviations). Please say whether the slice 6 footer needs the Machines tab's Connection group (Proposal: yes, it is the one place a CNC address is entered).
- **M18 (criterion 77):** "the readout says" is the play bar's second line (N36); the readout keeps time and Z.

### 21.9 Implementer checklist

- Line 3 "T<n> · <tool>" with two or more tools; ellipsis.
- Output group: Group by tool switch, tool order list (drag, Alt+arrows, plain when off), stick-out line; total "+ n tool changes".
- Play bar second line, stops at changes.
- Machines tab: Change height, Spin-up, Probe toggle with its three fields.
- Footer on CNC pages: Start / Resume, Pause, Stop; Paused state line.

## 22. Slice 7: dialects (criteria 84 to 94)

ux-engineer, 2026-11-30 (Frage 425 A). The format pick follows `0029` P23 (more than three formats: the inline list). No new token, colour or glyph; arcs change no look (criterion 90).

### 22.1 Output pick in the Machines tab (criterion 84)

- Own CNC machine, directly after the work-area fields: the Origin pick's component (`InlinePickList`, full width x 28), label "Output: GRBL", accessible name "Output format"; rows **GRBL**, **grblHAL**, **Mach3**, **Mach4**, **LinuxCNC**, each with its extension as the detail (".nc", ".nc", ".tap", ".tap", ".ngc"). One step "Edit machine".
- Built-in Generic GRBL router: plain line "Output GRBL". Row line 2 as built: "300 × 300 mm · LinuxCNC".

### 22.2 Fields per dialect (criteria 76, 86, 92)

| Dialect | Change height | Spin-up | Probe and its fields | Connection group |
|---|---|---|---|---|
| GRBL | shown | shown | shown | shown |
| grblHAL | absent | shown | absent | shown |
| Mach3, Mach4, LinuxCNC | absent | shown | absent | absent |

Absent fields keep their stored values; picking GRBL again shows them as they were (N39).

### 22.3 The page (criteria 84, 92)

- Output group machine line "Shop router · LinuxCNC". **Send to machine** and the Machine controls footer only on GRBL and grblHAL pages; absent on Mach3, Mach4 and LinuxCNC (hidden, not disabled).
- **Export**: the save dialog with the dialect's name and file type: "GRBL G-code" and "grblHAL G-code" (".nc"), "Mach3 G-code" and "Mach4 G-code" (".tap"), "LinuxCNC G-code" (".ngc"); notice "Exported Parts - CNC 1.ngc.".
- Tool changes read as 21.3 in every dialect ("then probe" on GRBL only); the stick-out line (21.2) on GRBL only: the other controllers keep their own tool lengths (criterion 86).
- No text says a dialect is untested on hardware (no hint labels; N40). The built "may not match yours" warn holds for every dialect.

### 22.4 Decisions for veto (Proposal)

- **N39** Fields a dialect does not use are absent and keep their values.
- **N40** No "untested" text for the new dialects.
- **N41** The Output pick sits after the work-area fields, with the extension as each row's detail.

### 22.5 Implementer checklist

- Output pick with five rows and extensions; built-in plain line.
- Field and Connection group visibility per dialect (22.2).
- Send and footer only for GRBL and grblHAL; export names and file types per dialect.

## 23. Slice 8: machine controls on a CNC page (criteria 95 to 105)

ux-engineer, 2026-12-01. The laser's footer of `0118` is reused as built: the toolbar, the 2a jog pad, the 2b Frame row, causes, busy states, the member rules, the keys. **Supersedes** 21.5's "Send job..., Home, Jog and Frame absent until slice 8" and N15's "Frame laser-only", and amends the design-system row "CNC machine controls". Focus point and Set origin here stay laser-only. Only GRBL and grblHAL pages with a connector address show the footer (22.3). In the browser build the footer is absent (criterion 102).

### 23.1 Footer (criterion 95)

- **Toolbar:** Home, Jog \| Send job..., Start / Resume, Pause, Stop, as on a laser page.
- **Frame row:** Frame and the "Rectangle \| Rubber band" pick above the toolbar.
- **Frame causes:** the laser's, with "Nothing to frame" meaning no item in a CNC operation.
- **Frame trace:** it runs at the safe height, so the canvas shows the `0118` W33 head ring and nothing new.

### 23.2 Jog pad on a CNC page (criteria 96, 97)

- **XY cross:** the laser's arrows, named by the origin corner (W20).
  - The **centre cell** is **Zero X Y**: Lucide `LocateFixed`, the glyph and the slot of the laser's Set origin here, which has the same meaning (here becomes zero).
  - The Focus point cell is empty.
- **Z column**, 4 px to the right of the cross, three cells (28 px, 36 coarse) level with the cross's rows:
  - **Z+**: the text "Z+", 12 px semibold, in the symbol button.
  - **Zero Z**: a custom glyph on the 16 grid, a 1.5 px line (2, 12)–(14, 12) and a 1.5 px line (8, 3)–(8, 12), a tool meeting the surface.
  - **Z−**: the text "Z−".

  Tooltips "Z+", "Zero Z", "Z−"; accessible names "Z plus", "Zero Z", "Z minus" (N42). Z+ and Z− follow the arrows' press, hold, step and release rules (W21). They join the arrows' roving: Up and Down move within the column, Left and Right move between it and the cross.
- **Zero X Y and Zero Z:**
  - Each is its own Tab stop after the arrows, as Set origin here.
  - Press: one command, no notice. The position readout changes, and the new work position is said once in the sr-only status (as Set origin here).
  - Causes: the arrows' causes.
- **Step pick** "0.01 \| 0.1 \| 1 \| 10", default 1, radios "0.01 mm" to "10 mm".
  - The step is an app setting on this computer, kept per family, so the laser's step does not change.
  - Measured: the cross and the Z column are 124 px (156 coarse), plus 12 px and the pill at about 130 px (146 coarse). That is more than 244 px, so on CNC pages the "Step (mm)" label and the pill always sit in a row of their own, 12 px under the cross (the built flex wrap) (N43).
- **Heights:** the pad is about 40 px taller than the laser's. In the worst case (2b, pad open, three-line alarm), the column above keeps about 180 px at 800 x 600; on a laser page it keeps 224 px (N43).
- **Readout:** the built position readout (`0118` criterion 14) gains Z, in work coordinates from `WCO`: "X 10.00 Y 0.00 Z −2.00".

### 23.3 Hold at a tool change (criterion 99)

- **State line:** as 21.5, "Paused at line 412: Tool change: T2 Drill 3 mm". The Start slot reads "Resume".
- **During the hold:** the arrows, Z+ and Z−, Zero X Y, Zero Z and Home are enabled (GRBL is Idle). Send job... and Frame are greyed with the cause "A job is running".
- **Resume:** the safe-height line it adds is not shown (it goes to the job log). There is no notice.

### 23.4 Connection and spindle mode (criteria 100, 101)

- **Connection group:** the one Connection group sits in the GRBL and grblHAL machine body (22.2), in place of the slice 1 Connector field. A stored address is kept.
- **Send causes:** "This connector runs a laser" on CNC and CutcutGo pages, and "This connector runs a spindle" on laser pages. Both are row 3 of the `0125` cause table (`0159` 25.3 and M19). The spec's "Switch it to Spindle (CNC)." is an instruction (M19).
- **`0169` launch form:** where it is built, a `PanelSwitch` "Spindle (CNC)" directly after the port pick.

### 23.5 Decisions for veto (Proposal)

- **N42** Zero X Y in the cross's centre (`LocateFixed`); a Z column with the text buttons "Z+" and "Z−" and the ⊥ glyph for Zero Z.
- **N43** On CNC pages the step pick has its own row under the cross; about 180 px is left for the column in the worst case at 800 x 600.
- **N44** The jog step is kept per family.

### 23.6 Mismatch for the product owner

- **M19 (criterion 101):** "This connector runs a laser. Switch it to Spindle (CNC)." Proposal: "This connector runs a laser." (a cause states a state; `0159` M19).

## 24. Slice 9: material simulation (criteria 106 to 115)

ux-engineer, 2026-12-01 (Frage 426 C). The map is drawn under the toolpath in the Toolpath view only. It adds two tokens and one glyph.

### 24.1 Play bar on a CNC page (criteria 106, 109)

- **Line 1:** Play, slider, readout "2 min 3 s of 7 min 40 s · Z −5.00 mm", 10 px, **Material**, 4 px, the **3D** slot (section 25).
  - **Material:** a 28 px symbol button, Lucide `Mountain` (not used elsewhere), with name and tooltip "Material". It is a toggle with `aria-pressed` and the Link-corners pressed look.
  - **3D slot:** reserved and empty while Material is off, so the slider never changes width when 3D appears (N45).
- **Line 2 is always present on a CNC page**, so the bar never changes height (amends 21.3's "whenever the job has a change"):
  - At the left: the tool-change text of 21.3.
  - At the right, while Material is on: "Removed: 12.4 cm³" (12 px tabular, " cm³" muted).
- **Width:** the bar's minimum width on a CNC page is 520 px.
  - Measured: Play 28 + 10, slider 120 + 10, the longest readout "12 min 30 s of 47 min 40 s · Z −12.00 mm" about 250 px, 10, toggles 60, and padding 16 come to about 504 px.
  - This replaces 21.3's 440 px (N46).
- **Session state:** Material is per page and off by default. It is not a History step and shows no notice.
- **Busy:** when the map takes over 150 ms to build (a toggle or an edit), Material shows the busy look (`LoaderCircle`, `aria-busy`). The previous map stays drawn until the new one replaces it.

### 24.2 The height map (criteria 106, 107)

- **Uncut material:** `--toolbar-bg` (`#DCDCE0`) over the whole work area (with stock: the stock rectangle, section 26).
- **Cut cells:** a linear ramp from `--depth-shallow` (`#BCBCC0`, ink at 20 % on `--toolbar-bg`) at the shallowest cut to `--depth-deep` (`#838387`, ink at 55 %) at the **deepest cell of the finished job**. The scale does not change while scrubbing (N47).
- **Toolpath over the map:**
  - The centre lines, rapids, plunge dots, rings and head are drawn as built over the map. The tool bands are not drawn while Material is on, because the map shows the width the tool takes (N48).
  - Measured: the `--cut` line on its white casing is 5.88:1. The casing on `--depth-deep` is 3.78:1, and ink on uncut material is 8.27:1. The shallowest cut against uncut material is 1.38:1 (informational, as `--tool-band`); the centre line on the cut marks the edge.
- **Depth readout:** the built readout chip at the pointer, "−4.20 mm" ("0.00 mm" over uncut material). It shows while Material is on and the pointer is over material, and not during a drag.
- **Operations view:** unchanged (criterion 111).

### 24.3 Warnings (criterion 110)

- **Warn checks** in the Output group (the `0029` 6.4 look), at most 70 characters:
  - "Rapid into material at line 412"
  - "Cut deeper than the step-down at line 87"

  The text "line 412" is a text button. It turns on the Toolpath view and Material if they are off, and moves the slider to that move; Play pauses. It is the keyboard route to the warnings.
- **Map marker:** shown while Material is on. A 16 px white disc (`--selection-casing`) with the `TriangleAlert` 12 px in ink, at the move's place.
  - Its hit radius is 12 px, and its tooltip is the check text. A press does what the check's text button does.
  - Markers are not Tab stops.

### 24.4 Decisions for veto (Proposal)

- **N45** The 3D slot is reserved, so nothing moves when 3D appears.
- **N46** The CNC play bar always has two lines and a 520 px minimum; "Removed" sits on line 2.
- **N47** The ramp is normalised to the finished job's deepest cell.
- **N48** No tool bands while Material is on.
- **N49** A press on a warning turns the view and Material on.

### 24.5 Mismatch for the product owner

- **M20 (criterion 109):** the "Removed: 12.4 cm³" readout goes on the bar's second line, not into the time readout (N46). Please word it so.

## 25. Slice 10: 3D view (criteria 116 to 123)

ux-engineer, 2026-12-01. Written for Frage 510 at its default A. If the customer answers otherwise, this section goes. There is no new token. One glyph is added.

### 25.1 Toggle and place (criteria 116, 120)

- **3D toggle:** in the slot of 24.1, Lucide `Rotate3d` (not used elsewhere), with name and tooltip "3D", `aria-pressed`. It is present only while Material is on.
- **Without WebGL 2:** the toggle is greyed in place with a two-line tooltip "3D" / "3D needs WebGL 2", as in `0125` 3.
- **When 3D is on**, the canvas viewport (between the tool rail and the panel) shows the 3D view in place of the page, the pasteboard and the rulers. These stay in place:
  - The **page label** with its toggles, fixed 12 px from the top-left of the view, so the Toolpath view can still be turned off.
  - The **play bar**, stuck 12 px above the bottom and left-aligned at the rail + 12 px.
  - **Reset view**, a 28 px symbol button `RotateCcw` (the "reset" glyph, as Reset centre), with name and tooltip "Reset view (Home)". It sits in the play-bar chrome (`--toolbar-bg`, radius 8, elevation shadow), 12 px from the top-right.
- **Per page, session state.** It is not a History step and shows no notice.
- **Turning 3D off:** turning off 3D, Material or the Toolpath view returns the 2D canvas exactly as it was (zoom and scroll kept).

### 25.2 Look (criterion 116)

- **Ground:** `--canvas-bg`. The work-area outline at Z = 0 is 1 device px ink.
- **Surface:** the 24.2 colours (uncut `--toolbar-bg`, cuts on the depth ramp), lit by one light from the front left, above (ambient 55 %, diffuse 45 %), so that 2D and 3D read alike. Without stock the material is a sheet with no sides.
- **Toolpath:**
  - Cutting moves: `--cut`, 1 device px. Rapids: `--lane-line` dashed 4 on 3 screen px.
  - The lines are depth-tested with a small bias, so lines in grooves show and lines inside uncut material are hidden.
- **Warning markers:** the markers of 24.3, always facing the camera.
- **Tool:** its shape (criterion 108) in `--toolbar-icon`, lit, at the play position. Ink on uncut material is 8.27:1 and on `--depth-deep` 2.99:1; the lighting adds the edge.

### 25.3 Camera and keys (criterion 117)

- **Start view:** from the front, 45° above, the work area fitted with a 10 % margin.
- **Mouse:**
  - Drag orbits around the work area's centre. The elevation stays between 5° and 90°, never below the work plane.
  - The wheel zooms toward the pointer, from 0.1× to 50× the start distance.
  - Shift+drag or a middle-button drag pans.
  - Cursors: `grab`, `grabbing` while orbiting, `move` while panning.
- **Keyboard:**
  - The view is one Tab stop after the page label: `role="application"`, `aria-roledescription` "3D view", name "Material in 3D", with the 2 px accent focus ring inside its edge.
  - While it has focus: the arrow keys orbit 15° per press, + and − zoom 1.25×, and Home resets.
  - Escape keeps its panel meanings.
- **Reduced motion:** no camera tweens. Reset is instant in any case.
- **Tool rail:** the rail stays usable. A press on a tool or a tool key leaves 3D and picks that tool (permit over refuse, N50). The panel works as always.
- **Edits:** an edit from the panel rebuilds the map and the mesh; Play pauses (built).
- **Busy:** a mesh build over 150 ms shows the busy look on the 3D toggle.

### 25.4 Decisions for veto (Proposal)

- **N50** A tool press leaves 3D and picks the tool; the rail is not greyed.
- **N51** The page label stays at the top-left of the 3D view; Reset view sits at the top-right.
- **N52** The 3D surface uses the 2D map colours, plus one light.

### 25.5 Mismatch for the product owner

- **M21 (criterion 117):** "the canvas tools are inactive in 3D". Proposal N50: a tool press leaves 3D instead of doing nothing.

## 26. Slice 11: stock (criteria 124 to 131)

ux-engineer, 2026-12-01. The board look of `0102` and the Value fields are reused. There is no new token or glyph.

### 26.1 Document tab (criterion 124)

- **Stock switch:** in the Machine group, directly after the "Material: <name>" pick, a `PanelSwitch` "Stock"; one step "Stock".
- **Fields while it is on** (Value fields with their bars, criterion 41), each change one step "Edit stock":
  - **Width** (112, "mm") + **Length** (112, "mm")
  - **X** (112, "mm") + **Y** (112, "mm")
  - **Thickness** (228, "mm")
  - **Into the bed** (228, "mm")
- **Validation chips:** "Width is 1 to 300 mm.", "Length is 1 to 300 mm.", "X is 0 to 100 mm." (the range left by Width), "Y is 0 to 150 mm.", "Thickness is 0.1 to 80 mm.", "Into the bed is 0 to 2.0 mm.". A refused value keeps its text and writes nothing (`0111` 6.4).
- **Switching off:** hides the fields. The values come back if it is switched on again before the project is closed (N53).

### 26.2 Canvas (criterion 125)

- **Board:** the `0102` board under the items and the toolpath, in every view: opaque `--toolbar-bg`, a 1.5 px ink outline with its casing.
- **Label:** "Plywood · 10 mm" (11 px ink) inside the front-left corner, drawn while the board is at least 80 device px wide. It reads "Stock · 10 mm" when the Material pick is Default.
- **Interaction:** the board is not hit and not selectable. Its corners and centre are snap targets, so parts can be laid on it (N54). It has no handles and no move: X and Y place it.
- **Lists:** the Fixtures tab does not list it.

### 26.3 Checks and the map (criteria 126 to 128)

- **Depth:** a typed Depth above the limit gets the chip "Depth is 0.1 to 10.3 mm.".
- **Block check:** "Profile 2 cuts 1.7 mm into the bed." Export and Send are blocked with the same cause.
- **Warn checks:** "Pocket 1 cuts outside the stock."; the map warning "Cut into the bed at line 230" (24.3 look, text button and marker).
- **Height map:** material only inside the stock. Outside it, the work area is drawn plain, with no ramp and no depth chip.
- **3D:** the stock is drawn as a block with lit sides, and through-cuts show the ground.

### 26.4 Decisions for veto (Proposal)

- **N53** Stock values are kept for the session while switched off.
- **N54** The stock's corners and centre are snap targets.

### 26.5 Implementer checklist (slices 8 to 11)

- CNC footer with the Frame row; the jog pad's Zero X Y, Z column and step row; Z in the readout; the hold rules.
- The Material toggle, the two-line bar, the map colours, the depth chip, the warnings and markers.
- The 3D toggle and view, Reset view, camera and keys, leaving 3D.
- The Stock switch and fields, the board and label, the checks.

## 27. Slice 12: V-carve depth limit (criteria 132 to 135)

ux-engineer, 2026-12-05. Value fields with their bars as 18.6 (Frage 438 A). No new token or glyph.

### 27.1 Cutting length on the V-bit (criterion 132)

- **Own V-bit, unfolded:**
  - **Cutting length** (Value field 228, "mm", bar end 100) goes directly after Angle + Diameter, before Tip (19.4's row "V-bit tool").
  - Each change is one step "Edit tool". Validation "Cutting length is 0.1 to 100 mm.".
  - A new V-bit starts at its Diameter.
- **Built-in V-bit:** the plain line "Cutting length 12.7 mm" (N56).
- **Line 2 of a V-bit tool** stays as built. The cutting length shows where it is used: the V-carve's Max depth bar.

### 27.2 Max depth and Go deeper than the bit (criteria 133, 134)

- **Max depth:** the bar ends at the tool's **Cutting length**.
  - Validation: "Max depth is 0.1 to 12.7 mm.".
  - A typed value above the end is refused as `0111` 6.4 does: the text stays and nothing is written.
- **Go deeper than the bit** (N55):
  - a `PanelSwitch` row (28 px) directly **under** Max depth, its label the switch's name; off by default; one step "Edit settings";
  - on, Max depth's bar ends at the Z travel and the chip reads "Max depth is 0.1 to 60 mm.";
  - switched off with a value above the cutting length, the value is kept, and the warn check of criterion 133 stands until the maker lowers it. Nothing is rewritten.
- **Warn checks** (Output group, at most 70 characters, operation name as the text button that unfolds its row):
  - "V-carve 1: Max depth 20 mm is deeper than the bit cuts (12.7 mm)." (66)
  - "V-carve 1 goes deeper than the bit cuts (12.7 mm)." (51), with the switch on.
- **Line 3** stays "V 90° 12.7 mm, max 3 mm". With the switch on and the value above the cutting length it adds ", deeper than the bit" (N55).

### 27.3 Decisions for veto (Proposal)

- **N55** Go deeper than the bit is a switch under Max depth; line 3 says ", deeper than the bit" while it applies.
- **N56** A built-in V-bit lists its Cutting length as a plain line.

## 28. Slice 13: Clearing (criteria 136 to 146; Frage 520 A)

ux-engineer, 2026-12-05. Clearing is a **pick in the Pocket's unfolded row**, not a new kind: the Select bar keeps one Pocket button and the pill keeps the Pocket glyph.

### 28.1 Pocket's unfolded row (criteria 136 to 139)

Top to bottom (Value fields 18.6; each change one step "Edit settings"):

| Field | When | Look |
|---|---|---|
| Tool pick | always | as built |
| Depth | always | as built, with its count line (28.4: "3 levels") |
| **Offset** | always | slice 14, 29.1 |
| **Clearing** | always | strip "Rings" \| "Adaptive" \| "Plunge" (`PresetStrip` one row, 228 x 28, `role="radiogroup"` "Clearing"; arrows move and choose) (N57) |
| Step-over | Rings; Plunge with Finish on | as built |
| **Engagement** | Adaptive | 228, "%", bar 5 to 50; "Engagement is 5 to 50 %." |
| **Spacing** + **Pattern** | Plunge | Spacing 112, "%", bar 50 to 100; Pattern strip "Grid" \| "Staggered" on its own 228 line under Spacing (112 wrapped "Staggered": browser review 2026-12-11); "Spacing is 50 to 100 %." |
| **Finish** | Plunge | `PanelSwitch` 28 px, on by default |
| **Leave** | always | 228, "mm", bar 0 to 1; "Leave is 0 to 1.0 mm." |
| Direction strip | Rings, Adaptive; Plunge with Finish on | as built |
| Feed + Plunge | always | as built (typed lines N5) |

- A field that the current strategy does not use is **hidden and keeps its value** (N58). Switching back shows it as it was.
- The strip's change is one step "Edit settings".

### 28.2 Line 3 and the output line (criteria 136, 140)

- **Line 3:**
  - Rings: "Ø 3.175 mm, 3 mm deep, 3 levels, 40 %".
  - Adaptive: "Ø 6 mm, 12 mm deep, Adaptive 15 %".
  - Plunge: "Ø 6 mm, 12 mm deep, Plunge 90 %, finish" (", finish" while Finish is on).
  - ", leave 0.3 mm" is added when Leave is not 0.
- **Output group:** the plain line (not a check) "Pocket 1: Plunge, 214 holes, finish engagement at most 40 %" under the machine line while a Plunge pocket exists. It reads "%" and not "percent" (M28).

### 28.3 Views (criterion 141)

- **Operations view:** the pocket's band as built (N22). Plunge points are drawn as rings of the tool's diameter, 1 device px in the operation colour, the look of Drill's points.
- **Toolpath view, height map and 3D:** as built for every operation. The readout names the strategy phase: "Pocket 1, plunge", "Pocket 1, finish".

### 28.4 Depth's count line (N59)

The built Depth line "3 passes" (N14) counts step-down levels. Slice 15 introduces **Passes** as tool passes. To keep one meaning per word, the Depth line becomes **"3 levels"** (line 3 the same). This changes built text (M29).

### 28.5 Decisions for veto (Proposal)

- **N57** Clearing is a three-cell strip in the Pocket's row, after Offset.
- **N58** Fields of the strategy not chosen are hidden with their values kept.
- **N59** The step-down count reads "levels", so that "passes" means tool passes only.

## 29. Slice 14: Pocket offset (criteria 147 to 150)

### 29.1 Offset field (criterion 147)

- **Field:** Value field 228, "mm", in the Pocket's row after Depth.
  - Range −50 to +50 mm. Validation "Offset is −50 to 50 mm.". Up and Down step 0.1 and pass through 0.
  - The text uses a true minus ("−1.0 mm"); a typed "-" is accepted.
- **Signed bar (N60):** the fill bar of `SettingsValueField` starts at the **centre** (0).
  - It fills to the right for a positive value and to the left for a negative one, in the built fill colour.
  - At 0 it is empty, with a 1 px tick at the centre in `--panel-muted-fg`, so the field reads as "signed" at a glance.
  - A drag on the bar is one step, as built.
  - This variant of the component is new (prop `signed`).
- **Line 3** adds ", offset −1 mm" when not 0.

### 29.2 Canvas and checks (criteria 147, 149)

- **Operations and Toolpath views,** Offset not 0: the offset outline is drawn as a 1 device px solid line in the operation's colour beside the item's own outline (N61). The tool's band covers the offset area. Islands' outlines offset the opposite way, drawn the same.
- **Warn check:** "Pocket 1: 1 item is gone at this offset." ("item" selects it).

### 29.3 Decisions for veto (Proposal)

- **N60** The signed fill bar grows from the centre.
- **N61** The offset outline is a thin solid line in the operation colour.

## 30. Slice 15: Pocket passes (criteria 151 to 158; Frage 521 A)

ux-engineer, 2026-12-05. The pass list reuses the Sett list pattern (`0160` 26.7): 28 px rows, inline rename, armed trash, "+ Pass". **The Edge radius is derived from the tool and is never a field** (lead rule, 2026-12-05; M30).

### 30.1 One pass and more (criterion 151)

- **One pass (the default):** the Pocket's unfolded row is 28.1, unchanged. At its end, before Feed + Plunge, comes **+ Pass** (outline text button 228 x 28, `Plus`).
  - The first press turns the row's own settings into pass 1 ("Rough"), adds a copy named "Floor", and opens the list.
  - One step "Add pass".
- **Two or more passes:**
  - The operation's row keeps only **Depth** (the operation's), **Direction** and the heading **Passes** with the list.
  - Every other field of 28.1 moves into the passes.
  - Line 3 reads "3 passes, 2 tools, 10 mm deep".

### 30.2 Pass list

`role="list"` "Passes". Each pass is a 28 px row, with these parts from the left:
- the chevron toggle (24 x 28, `aria-expanded`; the `0171` machine-row pattern);
- the tool kind's glyph, 16 px;
- the **name** (14 px, ellipsis; F2 or double-click renames in place, 1 to 40 characters, one step "Rename pass"; names default to "Rough", "Floor", "Edge" in order, then "Pass 4");
- the detail, 12 px muted: "Flat 10 mm · −0.5 mm" (tool, offset when not 0) or "Ball 6 mm · R 3 mm" for an Edge radius pass;
- the **armed trash** (Inline delete confirm, "Press again to delete pass Floor."; one step "Delete pass"). With one pass left the trash is not drawn, and the list goes back to the one-pass form of 30.1.

Behaviour of the list:
- **Order:** passes run top to bottom. Drag on the row or Alt+Up / Alt+Down reorders, one step "Move pass" (N64).
- **Fold:**
  - A new pass opens; Collapse all is not offered (a list is short).
  - Open state is per session.
- **+ Pass** sits under the list and copies the last pass.

### 30.3 A pass, unfolded (criteria 151, 153)

- **Kind strip:** "Clear" \| "Edge radius" (228 x 28, `role="radiogroup"` "Pass kind").
- **Tool pick:**
  - The page's tools; for Edge radius only ball end mills (criterion 158).
  - A tool change from the pass before shows the built tool-change line in the play bar; nothing extra in the row.
- **Clear:** Offset (29.1), Depth (bar ends at the operation's Depth), Clearing and its fields (28.1), Leave.
- **Edge radius** (criterion 153 as amended by the customer):
  - There is **no Radius field**. The row shows the read-only line "Edge radius R 3 mm, from the tool" (12 px muted), and the pass's Depth as the same R, shown and not editable.
  - Changing the tool changes both at once. A larger radius needs a larger ball.
  - The Tool pick lists ball end mills only, each with its radius as detail ("Ball 6 mm" / "R 3").
  - **No Steps field** (N63, M30): a ball of radius r run along the wall at offset r, down to the floor, leaves the quarter round of radius r by its own shape. Nothing is left for Steps to step.
- **Overrides** in every kind: Step-down, Feed, Plunge, with the typed lines "Tool 1200" and Reset to tool (N5, 20.3).
- Each change is one step "Edit pass".

### 30.4 Checks, readout and output (criteria 152 to 155)

- **Warn checks** (at most 70 characters; the pass name is the text button that opens its row):
  - "Pocket 1, Edge: needs a ball end mill." (the pass is skipped).
  - "Pocket 1, Floor cuts into the 3 mm edge radius." (N65): an earlier pass has already cut square the corner the ball should round. When this fires depends on the architect's answer to M31.
- **Output group:** "Pocket 1: 3 passes, 2 tools" (plain line).
- **Readout:** "Pocket 1, Edge" in the Toolpath view, the height map and 3D, with each pass simulated with its own tool shape.
- **Group by tool:** as built; the tool order rows count passes ("T2 Ball 6 mm · 1 pass, 1 operation").

### 30.5 Decisions for veto (Proposal)

- **N62** The pass list in the Sett list pattern, with a fold per pass.
- **N63** The Edge radius and its Depth are read-only lines from the ball's radius. There is no Steps field.
- **N64** Passes are reordered by drag or Alt+Up / Alt+Down.
- **N65** A warn check when an earlier pass cuts into the edge radius.

### 30.6 Mismatches for the product owner and the architect

- **M28** (criterion 140): "finish engagement at most 40 percent" becomes "at most 40 %" (the units rule).
- **M29** (built text): Depth's "3 passes" (N14) becomes "3 levels" (N59), because slice 15 gives "passes" another meaning.
- **M30** (criteria 153, 156, as amended by the customer on 2026-12-05):
  - The Radius field is gone; the radius comes from the tool, as N63 has it.
  - **Steps** stays as a Value field (4 to 64) and as the stored key `steps`. With R = the ball's radius, the ring formula `R - sqrt(R^2 - z_k^2)` describes a fillet the ball's own shape already cuts at the wall offset r, so Steps has nothing to step.
  - Proposal N63: drop Steps and its key too. The architect confirms the geometry.
  - The warn text becomes "Pocket 1, Edge: needs a ball end mill." (the check-line form with the operation and pass names).
- **M31** (criterion 153, its test example): Floor with the same flat mill at **Offset 0** cuts the wall-to-floor corner square before the Edge pass, and a ball cannot put material back.
  - The open point is whether one Offset per pass, applied over the pass's whole depth, can express "walls to final size, corner kept for the fillet". The Edge pass's Depth is fixed at R, so it cuts only the bottom R of the wall.
  - This is for the architect. The UX notes offer no numbers.
  - N65's trigger depends on the answer.

### 30.7 Implementer checklist (slices 12 to 15)

- Cutting length field and plain line, the Max depth bar end, Go deeper than the bit, the two warn texts.
- Clearing strip and the per-strategy fields with hidden values kept; line 3; the plunge output line; plunge point rings; "3 levels".
- Signed Offset field (`signed` bar), the offset outline, the "gone" warn.
- + Pass, the pass list (rows, fold, rename, trash, reorder), pass fields per kind, the read-only edge radius line, the checks and readouts.
