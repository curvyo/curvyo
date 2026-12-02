# Machine families: UX polish review (2026-12-02)

ux-engineer, branch `story/machine-families-3` at `676e580e`. Driven in the browser (Vite dev server,
Playwright, Chromium, 1440 x 1000, deviceScaleFactor 1). Checked against `docs/ui-elements.md` (the
0164 rules), `docs/design-system.md`, `ux-unify.md` (with its customer revision), the three
`ux-notes.md` files and the customer rules: no popups in the panel, no hint labels, no success
notices, inline delete with the red trash and a 4 s disarm, full bars get an expandable second row,
keep it simple.

**Verdict: CHANGES REQUESTED.** There are 7 P1, 17 P2 and 10 P3 findings, plus 3 questions for the customer.

## What passed

- **No popups in the panel.** The Work area, Fabric, Machine, Output/Origin and CNC Tool picks open
  as inline lists inside the panel flow (`role="listbox"` inside `.properties-panel-body`, no
  portal). The Thread pick opens the colour picker inline.
- **Inline delete.** Machines-tab rows, work-area rows, tool rows and sett stripes use the red
  filled trash with the soft-red row. The trash is still armed at 3.5 s and disarmed at 4.5 s.
- **Expandable second row.** The embroidery Select bar's "More stitch kinds" (`ChevronsDown`)
  unfolds a second row with the rarer kinds. It uses no dropdown and no menu.
- **Follow block (4.5).** "1 page uses … Update it too?" with Keep pages and Update pages shows
  inline after a Machines-tab edit, takes no focus and sits above Connection.
- **"…" on the Document tab.** It opens the Machines tab on that machine's family section.
- **CNC play bar.** The arrows step, the Z readout is correct, and the Material (height map) and 3D
  toggles are icon-only with tooltips. The 3D toggle shows only while Material is on.
- **Fonts tab.** An Ink/Stitch zip added through Add font gets the Embroidery tag and filters under it.
- **Tabs per family.** Plotter: Operations, Materials, Machines. Embroidery: Operations, Fabrics,
  Machines. CNC: Operations, Fixtures, Tools, Machines. The Machines tab also shows on drawing pages.

## Not exercised live

- **Not tried:**
  - the jog pad and the machine-controls footer: they render only in Tauri with a paired
    connector (`isTauri`), so the browser shows neither;
  - plotter and CNC Send to machine;
  - the Ink/Stitch folder drop;
  - the CNC material warning markers (`MaterialMarkers.tsx`).
- **Read from code only:** the JogPad findings below.
- **Inconclusive:** the weeding box and weed lines. With one item and a 3 mm margin, the lines
  were not visibly drawn in either view (screens 32, 33). Retest with two items and a larger box.

## P1: blocks the demo

| # | Where | What is wrong | What it should be |
|---|---|---|---|
| 1 | `workbench/MachinesTab.tsx`, `MachineBody.tsx` (row unfolding) | **All bodies are unfolded at once.** Every built-in row's body is always open, and an own row adds a second open body. The Plotter section (8 built-ins) is about three screens long (screens 11, 13, 87). | ux-unify 4.2 says one body is open at a time. Rows are folded to their 40 px row by default. Enter or a press unfolds one row and folds the previous one. The "…" opens its machine's row |
| 2 | `MachineBody.tsx` built-in body lines | **Raw ids and mixed casing.** It shows "Origin top_left" and "bottom_left", and laser "on"/"off" while the plotter shows "On"/"Off" (screens 11, 87). It writes "12000 rpm" where the Tools tab writes "12,000 rpm". | Use the words of the own body's pick ("Bottom left", "Top left"), sentence-case On/Off everywhere, and thousands separators in plain lines |
| 3 | `workbench/CncToolsTab.tsx` tool body fields | **Values collide with units.** Feed and Plunge draw "800" over "mm/min" so the text is unreadable. Diameter "3.175" is clipped to "75". Spindle reads "12000rpm" (screen 91). | Use `NumberField`, which pads the value by the unit's measured width and the label by its measured width (`ui-elements` §10). Diameter and Flutes need room for 5 digits |
| 4 | `panel/FamilyBody.tsx` Tartan "Sett" rows (about line 724) | **The row overflows the panel.** The thread pick is 228 px, and the Width field and the stripe trash after it are cut off at the right edge (screen 56). | Two lines per stripe: the thread pick (228) on the first; Width (112) and the trash on the second. Or a 116 px thread pick, swatch and hex only. Nothing may pass 244 px |
| 5 | `hooks/usePlayBar.ts` `key()`, the `view.step` branch | **The embroidery play bar ignores the arrow keys.** Home, then five ArrowRight presses, still reads "0 of 5,108". ArrowLeft at the end and Shift+Arrow do nothing either (`0160` E10, E11). The same keys work on CNC. Suspected cause: the fraction plus one step rounds back to the same stitch, and Shift is dropped by `Math.sign`. | Step one stitch per arrow and ten per Shift+Arrow, for example by sending a stitch index to the session instead of a fraction. This is a functional bug: route it to the implementer |
| 6 | `panel/OperationRow.tsx` on embroidery pages | **Row names are cut to about 7 characters** ("Tatami f…", "Runnin…", "Pattern …", "Cross s…"). Line 1 holds the checkbox, swatch, name, Show, Output, trash, Up and Down (screens 44, 56). | Keep the name readable to at least 14 characters. Proposal: on family rows, Up and Down show only on hover or focus of the row, as the list-row actions do (`ui-elements` §18), with the space kept free while they are hidden. Alternative: shorter default names ("Tatami 1", "Running 1") |
| 7 | `FamilyBody.tsx` Order block (`TRIMS` and `DIRECTIONS` strips, lines 482-497, 586-648) | **Two unlabelled choice strips.** "Automatic / Always / Never" has no visible label (its `aria-label` is "Trim after"). "Start: Automatic" sits right above "Automatic / As drawn / Reversed", so three "Automatic" words stack with no caption saying what each is (screens 48, 58). | A caption that names the control (allowed, it is not a hint): "Trim after" over the first strip and "Direction" over the second. Replace "Start: Automatic" with "Start" plus the value, on the label/value grid |

## P2: should be fixed

| # | Where | What is wrong | What it should be |
|---|---|---|---|
| 8 | Unfolded operation bodies: plotter Weeding, embroidery fills, CNC Skip inner shapes (`FamilyBody.tsx`, `ToggleButton look="panel"`) | **Right edges do not line up.** Toggle buttons are 248 px wide and end 20 px past the 228 px fields and strips of the same body (screens 29, 46, 75). | Inside an unfolded row every control spans 228 px (the body width). `ToggleButton` takes the body width there |
| 9 | `SettingsValueField` pairs at 112 px | **Labels touch values:** "Spacing25 mm", "Coverage50 %", "Pressure 40 %" and "Rows 0.25 mm" are tight (screens 32, 58). | Pad the value by the label's measured width plus 8 px (as `BarNumberField`, W19), or use shorter inside words ("Space", "Cover") |
| 10 | Machines-tab fields (`FIELD_FRAME` in `MachineBody.tsx`) | **The gap between value and unit varies:** "6000mm/min", "1000mm/min", then "1000   S", "3   s" and "600   stitches/min" (screens 86, 87). | Use `NumberField` with the measured unit, a fixed 4 px gap and the unit inside the right edge |
| 11 | `MachineBody.tsx`, own bodies | **Right edges are ragged:** Width/Height end at 290, Output pick 300, Name 268 plus the trash at 300, Probe 300 (screens 82, 86). | One body column: 228 px controls, pairs 112 + 4 + 112. A work-area row is Name (196) plus the 28 px trash |
| 12 | `MachinesTab.tsx` row line 1 | **Names are truncated** ("Generic GRBL r…", "GRBL router copy" clipped in the rename field). An own row carries Add page of, Duplicate, Sync and Delete (screens 13, 86). | ux-unify 4.2 puts name, sync and trash on line 1 and Duplicate on every row. "Add page of …" (`FilePlus2`) is not in the notes. Drop it (Add page and the Document-tab pick cover it) or move it into the unfolded body. The rename field takes the full name width |
| 13 | Embroidery Output total (`OutputGroup.tsx`) | **"thread 14.2 m" breaks** before "m" on its own line (screens 44, 56). | Join number and unit with a non-breaking space in every total and readout |
| 14 | `CncToolsTab.tsx` header actions | **Unclear add buttons.** The four tool glyphs in the "Tools" heading are add buttons named "Flat end mill", "Ball end mill", "V-bit" and "Drill", with nothing that says they add (screen 72). | Name and tooltip "Add flat end mill" etc. Proposal: one "+ Tool" outline button (`Plus`) that opens the kind choice inline, as "+ Machine" does |
| 15 | `CncToolsTab.tsx` row line 2 | **Line 2 wraps** to two or three lines ("… · 1 mm / down"), so row heights vary (screens 72, 91). | One line, truncated, with the full text in the row's accessible name (it is already there). The 40 px row rule |
| 16 | `FabricsTab.tsx` and `CutterMaterialsTab.tsx` New forms | **Older form layout.** Labels sit above the fields, there is no inline form box and no "New fabric"/"New material" title, Cancel and Add have unequal widths, and Thickness has no unit (screens 90, 92). The laser New material form already does it right (screen 95). | Reuse the laser `NewMaterialForm` look: the inline form box, label inside, unit "mm", and Cancel and Add of equal width, 8 px apart |
| 17 | `FamilyBody.tsx` text buttons (`TEXT_BUTTON`, line 390: "+ Stripe", "Set motif", "Reset to fabric", "Automatic") | **Wrong button look.** These use the old 4 px outline at 12 px with no symbol. "+ Stripe" uses a "+" text character. | `Button variant="secondary"` with its symbol (`Plus` for "Stripe", `RotateCcw` for "Reset to fabric", and so on) (`ui-elements` icon rule) |
| 18 | `FamilyBody.tsx` motif row (line 662) | **Disabled button in the panel.** "Set motif" is greyed (`aria-disabled`, 50 % opacity), which breaks both "hidden, not disabled" in the panel and the 40 % rule. | Hide "Set motif" while it cannot act. The "No motif" line stays. If the cause must stay visible, put it to the customer (the `0160` UX 26.3 note chose greyed) |
| 19 | `FamilyBody.tsx` fill block | **Same word twice:** the heading "Underlay" sits directly over the toggle button "Underlay" (screen 46). | Drop the heading. The toggle names the setting |
| 20 | Plotter Select bar (`OperationKindGroup`) | **No second row on the plotter.** It shows all eight plotter kinds in one row, which wraps the bar. Embroidery already moves its rare kinds to "More …" (screen 24 against 45). | The same rule as embroidery: Cut, Score and Draw in row 1; Wavy, Perforate, Deboss, Engrave and Foil behind "More cut kinds" |
| 21 | `PlayBar.tsx` on CNC | **Blank second line.** The bar is 56 px high with an empty second line until Material is on (screen 77). | 36 px single row. The second line ("Removed: …") appears only while it has text |
| 22 | 3D view (`ThreeDView.tsx` with `PageFrames.tsx`) | **Page label hidden.** In 3D the page label and its two view toggles jump to the canvas's top-left, 36,36, under the tool rail. The rulers stay although they no longer measure anything (screens 79, 81). | Hide the page label and the rulers while 3D is shown. The bar's 3D toggle and "Reset view" are the way back |
| 23 | Add page Kind strip (`AddPageGroup.tsx`) | **Grey filler.** A dark-grey block fills the strip after the six 32 px cells (screens 20, 20b). | The strip hugs its cells (`w-fit`). Six cells take 197 px |
| 24 | `JogPad.tsx` (static, lines 48, 530-556) | **Private controls.** It has its own `PRESSED` constant and its own Step radiogroup (no `SEGMENT_STRIP`, no Home/End, outer focus ring), "Step (mm)" as a label above the strip, and "Z+"/"Z−" as text glyphs. | `ToggleGroup` with the panel's segment look and "mm" as the unit. `PRESSED` from `ui/looks.ts`. Z glyphs `ArrowUpToLine`/`ArrowDownToLine` with the name "Z up"/"Z down" |

## P3: nice to have

| # | Where | What | Should be |
|---|---|---|---|
| 25 | Machines tab header | The panel header "Machines" is followed by a second heading "Machines". Section headings "Laser · 1" have no kind glyph. | One header. Section headings carry the kind chip glyph (ux-unify 4.2) |
| 26 | Tools tab | Same: "Tools" in the header, then the "Tools" section heading | One |
| 27 | Machines-tab built-in "Work areas" lines | "150 x 250 mm   150 × 250 mm": the name repeats the size, with "x" in the name and "×" in the size | Show the size only when the name differs from it |
| 28 | Plotter Output total | "draw 0.00 m" on a job with no Draw operation; the empty "Marking" lane heading stays | Leave out zero parts and empty lane headings |
| 29 | `ConnectorGroup` inside a machine body | The 12 px "Connection" heading is followed by a 14 px "Connector" heading | One heading level |
| 30 | CNC "Fixture jobs (0)" | Count in brackets | The count muted at the right (`ui-elements` §17 disclosure row) |
| 31 | Page-label kind chip, CNC | The customer's glyph at 12 px is an unreadable grey block | 16 px in the label, or a simplified 12 px cut of it |
| 32 | Tools tab "Feeds" then "Default" | Two heading levels for one group | One heading "Feeds · Default" |
| 33 | Fonts tag strip | "Embroidery" fills a whole third row | Let the strip size cells to their words (it wraps by rows) |
| 34 | Plotter Select-bar glyph colours | Cut, Wavy and Perforate are red and the other five grey | Fine if red marks "cuts through". Otherwise one ink colour |

## Old-style spots (the technical-debt entry says about 19; the real count is 39)

`rounded-md`, a bare `rounded` (4 px), `rounded-sm`, `text-[13px]`, 14 px glyphs, 16 px chevrons
and `<Icon size={16}>` without the 1.5 px stroke. Fix with `ui/looks.ts` (`iconButtonClass`,
`buttonClass`, `fieldClass`, `GLYPH`, `SMALL_GLYPH`) or the `ui/` components:

- `workbench/MachinesTab.tsx`: 41, 43, 75, 99, 113, 124, 264, 411, 413 (chevrons 14, should be 12),
  423 (Plus 14), 431 (notice `rounded-md`, should be the 8 px Notice) (11)
- `workbench/MachineBody.tsx`: 47, 86, 98, 317, 326, 337, 380, 393 (8)
- `workbench/CncToolsTab.tsx`: 144, 163 (rename input, should be `RenameField`), 212 (3)
- `panel/CutterMaterialsTab.tsx`: 24, 106, 252, 310, 354 (5)
- `panel/FabricsTab.tsx`: 99, 241, 311, 324 (4)
- `panel/FamilyBody.tsx`: 390 (`TEXT_BUTTON`), 1072 (`TabsGlyph` 14) (2)
- `PlayBar.tsx`: 161 (`rounded-sm` swatch), 198 (Speed segments, `rounded`) (2)
- `panel/ThreadPick.tsx`: 99 (13 px), 106 (chevron 16, should be 12) (2)
- `panel/CutTestDetail.tsx`: 145 (1)
- `PageFrames.tsx`: 201 (glyph 14 in the page-label toggle) (1)

There are also about 15 glyphs set by hand to `size={16} strokeWidth={1.5} absoluteStrokeWidth`
(MachinesTab, MachineBody, CncToolsTab). They look right but should spread `GLYPH`; that is
refactorer work.

## ToggleButton against switch

No sliding switch is left in the family components. Every on/off control is a `ToggleButton`
(Weeding Box and Weed lines, End row spacing, Underlay, Travel, Ties, Symmetric, Skip inner shapes,
Probe, Laser mode, Stock), and the CNC Material and 3D toggles are icon toggles. The one gap is
width (P2 8).

## Questions for the customer (the lead batches them)

- **Frage A (MF-STITCH-NOTICE): the success notice after adding an Ink/Stitch font.**
  "curvyo_stitch_test.zip: 1 font added." follows `0160` 27.3, but your rule is no success
  notices (and 0164 dropped counts).
  - A: remove the notice (the new row is the confirmation).
  - B: keep it.
  - Recommendation and default: A.
- **Frage B (MF-STITCH-TAG): the Cuttable tag on stitch fonts.** The test Ink/Stitch font got both
  "Embroidery" and "Cuttable".
  - A: an Ink/Stitch font gets only "Embroidery".
  - B: keep both.
  - Recommendation and default: A.
- **Frage C (MF-MOTIF-GREY): Set motif while it cannot act.**
  - A: hide it (the panel rule).
  - B: keep it greyed with the cause as its tooltip (the `0160` UX 26.3 note).
  - Recommendation and default: A.

Screenshots: `/tmp/claude-1000/-home-marc-curvyo/f041f263-7bfb-4b51-8c3d-e5fc7fda6191/scratchpad/ux/`
(names start with the screen numbers used above).

## Re-check 2026-12 (after `15742af1..9189c7e3`)

ux-engineer, branch `story/machine-families-3` at `9189c7e3`. Wasm rebuilt (up to date), Vite on port 1421, Playwright,
Chromium 1440 x 1000, deviceScaleFactor 1. Machine rows stay always unfolded (customer's decision); P1 1 is judged only on
"built-in rows compact and readable". Screenshots: `/tmp/claude-1000/-home-marc-curvyo/f041f263-7bfb-4b51-8c3d-e5fc7fda6191/scratchpad/ux2/`.
Not drivable in the browser (Tauri only): JogPad, machine-controls footer; the JogPad is checked from code.

**Verdict: CHANGES REQUESTED.** Of the 34 findings 28 pass, 3 pass in part (P1 2, P1 6, P3 28), 2 fail (P2 10, P3 33) and 1 is unchanged by choice (P3 34). Two defects are still visible (R1, R2); the rest is P3.

| # | Result | Evidence |
|---|---|---|
| P1 1 | PASS (as decided) | Built-in rows are 3 to 12 label/value lines (screens 11, 87), one body column, no scroll surprises. "Add page" sits in the body. |
| P1 2 | PASS in part | Machines tab: "Top left", "Bottom left", On/Off, "12,000 rpm", "6,000 mm/min" all fine. The Tools tab built-in body still writes "Spindle 12000 rpm" (screen 72b). See R4. |
| P1 3 | PASS | CNC tool body: "3.175 mm" whole, 228 px fields, nothing clipped (screen 91). The unit gap is still wrong, see R1. |
| P1 4 | PASS | Tartan Sett: thread pick 228 px, Width 112 px plus trash on line 2, nothing past 244 px (screen 47-row2). |
| P1 5 | PASS | Home reads 0; five ArrowRight read 5; Shift+ArrowRight +10; ArrowLeft -1; End 7,832; End then ArrowLeft 7,831; Shift+ArrowLeft 7,821. |
| P1 6 | FAIL in part | Folded rows read in full ("Running stitch 1", "Pattern stitch 1"). A hovered, focused or open row gives the name about 64 px: "Tatami f…", "Runnin…", "Pattern …", "Cross s…" (screens 44c, 47-row1/4). See R2. |
| P1 7 | PASS | "Trim after" and "Direction" captions, "Start" with its value on the label/value grid (screen 48). |
| P2 8 | PASS | Weeding, Underlay, End row spacing, Travel, Ties, Skip inner shapes: all 228 px, in line with the fields (screens 28, 46, 75). |
| P2 9 | PASS | "Pressure 40 %", "Rows 0.25 mm", "Coverage 50 %", "Max 3 mm": label and value clear of each other. |
| P2 10 | FAIL | Own embroidery Speed: "600stitches/min" overlaps (value over "stitches"). Feed, Plunge, "Max speed 800mm/s": value touches the unit (zoom screens 82-speed, 91-feed). "mm", "rpm", "%" and "s" are fine. See R1. |
| P2 11 | PASS | Every own-body control ends at 1418; Width and Height pair 112 + 4 + 112; work-area row is Name plus 28 px trash (screens 82, 87). |
| P2 12 | PASS | "Add page" moved into the body; name, Duplicate, Sync, Trash on line 1; "W6 EU7 copy" whole; "Generic HPGL cutter …" cut only at 3 icons; rename field takes the full row. |
| P2 13 | PASS | "… · thread" wraps with "22.1 m" kept together (screen 44). |
| P2 14 | PASS | Names and tooltips read "Add flat end mill", "Add ball end mill", "Add V-bit", "Add drill". The four glyphs still carry no "+" (optional: one "+ Tool" button). |
| P2 15 | PASS | Tool line 2 is one line with an ellipsis; all rows 40 px (screen 72). |
| P2 16 | PASS | New fabric and New material: form box, title, label inside, "mm" unit, Cancel and Add both 112 px, 4 px apart (screens 90, 92). |
| P2 17 | PASS | "+ Stripe" with `Plus`; "Reset to fabric" and "Set motif" are the Button look with symbols. |
| P2 18 | PASS | "Set motif" is gone while it cannot act; "No motif" stays (Frage MF-MOTIF-GREY A). |
| P2 19 | PASS | No "Underlay" heading over the toggle (screen 46). |
| P2 20 | PASS | Plotter bar: Cut, Score, Draw and "More cut kinds"; Wavy, Perforate, Deboss, Engrave, Foil in row 2 (screens 24, 24b). |
| P2 21 | PASS | CNC play bar is one line; "Removed: 9.9 cm³" shows only with Material on (screens 77, 79). |
| P2 22 | PASS | In 3D the page label and the rulers are hidden (screen 79). The bar's toggles are the way back. See R3. |
| P2 23 | PASS | Add page Kind strip is `w-fit`, 199 px, no filler (screen 20). |
| P2 24 | PASS (code only) | `JogPad.tsx`: `ToggleGroup` named "Step", `HELD` from `ui/looks`, `ArrowUpToLine`/`ArrowDownToLine` named "Z up"/"Z down". |
| P3 25 | PASS | One "Machines" header; section headings carry the kind glyph (screen 87). |
| P3 26 | PASS | One "Tools" header (screen 72). |
| P3 27 | PASS | Built-in work areas show the size only when the name differs ("150 × 250 mm"). |
| P3 28 | PASS in part | "Cut 0.30 m · travel 0.12 m" (no "draw 0.00 m"). The empty "Marking" lane heading stays (open decision, `technical-debt.md`). |
| P3 29 | PASS | "Connection" and the connector block share one 12 px heading level. |
| P3 30 | PASS | "Fixture jobs" with the count muted at the right (screen 75). |
| P3 31 | PASS | The CNC kind chip in the page label is 16 px and reads as a glyph. |
| P3 32 | PASS | "Feeds · Default" is one heading (screen 91). |
| P3 33 | FAIL (open) | "Embroidery" still fills the whole third tag row (254 px). Known, in `technical-debt.md`: it needs a look for the row end first. |
| P3 34 | Unchanged | Cut, Wavy, Perforate red, the rest ink. Accepted as "red marks cuts through". |
| Old-style spots | PASS | The grep over the 11 listed files finds no `rounded-md`, `rounded-sm`, bare `rounded`, `text-[13px]` or 14 px glyph. Only two `OperationGlyph size={16}` remain in `CutterMaterialsTab.tsx` (they are not stroke glyphs). |
| Frage A | PASS | No notice after adding `curvyo_stitch_test.zip`. |
| Frage B | PASS | The new stitch font has only the "Embroidery" tag. |

### New defects found in the re-check

- **R1 (P2, visible)** `MachineBody.tsx`, `CncToolsTab.tsx` unit gutter: with a long unit the value collides. "Speed" 600 over "stitches/min" is unreadable;
  "800mm/min", "300mm/min", "200mm/s" have no gap while "3.175 mm" has 4 px. The gutter seems to be measured for "mm" and does not
  grow with the unit's width. Fix: pad the input by the unit's measured width plus 4 px in every field (`unitGutter.ts`).
- **R2 (P1 6 follow-up)** `OperationRow.tsx`: the hover/focus arrows take their width from the name. On hover the name jumps from 128 to 64 px and
  re-truncates ("Tatami f…"). An open row is always focused, so it always shows the short name. A single row has no arrows, yet still keeps about 44 px
  free. Fix: render the placeholder spans only when an arrow exists, and move the arrows out of line 1 (for example on line 2 at the right, in place of the duration
  while hovered), or overlay them on the right end of line 1.
- **R3 (P3)** 3D view: a 24 px white band stays on top and at the left where the rulers were (screen 79). Fix: let the 3D canvas fill the frame, or keep the canvas
  background in the band.
- **R4 (P3)** Tools tab, built-in tool body: repeats row line 2 as its first line and writes "Spindle 12000 rpm" without the separator the row uses. Own machine bodies show
  "Output HPGL" at 14 px next to 12 px lines and "Max stitch" as a read-only line among fields. The "Name" field value touches the right edge in the New fabric and New material forms.
