# bn46 CNC flat and round operations: UX notes

ux-engineer, 2026-12-09. Written from `specification.md` (Frage npax A, x39a and m484 at their defaults A), `specs/0161-cnc-output/ux-notes.md` (sections 17 to 19 and 27 to 30), `specs/0160-embroidery/ux-notes.md` 31 (the kind group expander), `specs/0171-machine-list-and-pills/ux-notes.md` 3 (the pill), `docs/design-system.md` ("Interaction conventions", "Kind group expander") and the built `OperationKindGroup.tsx`, `FamilyBody.tsx`, `OperationGlyphs.tsx`, `family_view.rs`, `kind_press.rs`.

Customer rules applied: the family looks and works like its siblings; kind is shape, no new colour; no operating tips, hint labels or tooltips beyond the control's name; no success notice; hidden, not disabled; nothing pops up in the panel; permit over refuse; full bars get an expander, never a dropdown.

Items marked (Proposal) are vetoable at the demo; section 8 lists them as BN1 to BN16. Section 9 lists the mismatches BM1 to BM10 for the product owner, each with a default.

**No new token, no new colour, no new Lucide glyph.** There are four new kind glyphs (section 2).

## 0. What is reused

| Part | Reused from | Change |
|---|---|---|
| Kind buttons, press and Shift press, descriptions | `0111` 3; `0161` 18.2 | four kinds; Face with nothing selected (section 1.3) |
| ">>" / "<<" expander | `0160` 31; design system "Kind group expander" | first use on CNC pages; word "mill" |
| Rows, line 2 and line 3, the unfolded row | `0161` 6.2, 18.6, 28.1 | fields per kind (section 3) |
| Value fields with fill bars, strips, the Tool pick filtered by kind | `0161` 18.5, 18.6 (Frage 438 A); `PresetStrip` | Ramp angle, Angle, Width |
| Feeds, Safe range, Spindle, Reason lines, Step-down, Reset to tool | `hhhm`, as built in `FamilyBody.tsx` | none |
| Operations view: band, ink outline, red tool lines, unions filled once | `0161` 17.1, 18.3 (N22), 19.2 | the four kinds' looks (section 4) |
| Toolpath view, height map, 3D, play bar | `0161` 18.4, 24, 25 | none (sloped moves come from the builder) |
| Output group checks | `0161` 8, 18.6 | the skip lines (section 5) |
| Pill cells | `0171` 3 | the four glyphs |

**Where the settings live (BM1).** Every built CNC kind keeps its settings in its unfolded row in the Operations tab, and the four new kinds do the same. A row in the Operations list is not a "panel section that pops up": the row exists while the operation exists, and the maker unfolds it. There is no CNC "options bar". The design-system "Operation bar" (Simplify and the like, with Apply and Cancel) is a different pattern and is not used here. The "tool" of the customer's rule is the kind button in the Select bar, and the canvas shows the result live (section 4).

## 1. Select bar (criteria 1, 6, 7, 42)

### 1.1 Order and the expander (BN1, BN2)

- **Row 1 (unchanged):** Profile outside, Profile inside, Profile on the line, Pocket, Drill, V-carve. No built button moves.
- **Behind ">>" (the rarer kinds):** **Face, Bore, Chamfer, Dogbone slot**, in that order. This is the spec's order after V-carve. Later CNC kinds of `b2jm` (Rest pocket, Fluting, Texturing, the relief kinds) join the end of this list.
- **Expander:** the built component of `0160` 31, unchanged in look and behaviour:
  - closed `ChevronsRight`, name and tooltip **"More mill kinds"**;
  - open `ChevronsLeft` after Dogbone slot, **"Fewer mill kinds"**;
  - group `role="group"` **"More mill kinds"**.
  - "mill" is the word `0171` 3 already uses for the CNC kinds.
- **Stored state:** `curvyo.mill-kinds-row2`, closed by default. It is per user, not in the project and not an undo step.
- **Tabs toggle and "Operation's tabs":** they stay after the expander, as built. Closed: kinds, ">>", Tabs. Open: kinds, extras, "<<", Tabs.
- **Code:** `second_row()` in `family_view.rs` returns true for the four kinds. `row2Word()` in `OperationKindGroup.tsx` gains `"mill"` for CNC pages; today it falls back to "stitch".

### 1.2 Widths

- **Closed:** 7 cells, 7 x 28 + 6 x 4 = **220 px**, the same as embroidery. With the Tabs toggle it is 220 + 4 + 28 = 252 px; whether that still shares the first line with the switches at 324 px is measured at build.
- **Open:** 11 cells, 11 x 28 + 10 x 4 = **348 px**; 380 px with Tabs.
- **At the narrowest 324 px bar:**
  - the open group wraps inside itself, at most 9 cells (284 px) per 36 px line (`0160` 31.2);
  - line 1 holds the six built kinds, Face, Bore and Chamfer;
  - line 2 holds Dogbone slot, "<<" and the Tabs toggle while it shows;
  - "<<" never stands alone (E82).

### 1.3 Face with nothing selected (BN3, BM2)

Today the session sends no kind buttons while nothing is selected (`kind_press.rs`), so the Work area Face of criterion 6 would have no way in.

- **On a CNC page with nothing selected,** in the Select tool and outside an entered group, the Operation group shows **Face alone**:
  - one 28 px button with no expander;
  - name and tooltip "Face";
  - description **"Creates Face 2 for the work area"**.
- **A press, with or without Shift,** creates a new Face with Area **Work area**, named by the built rule ("Face 1", "Face 2"), with one step **"Add Face 2"**. The built press step "Assign to <name>" does not fit, because nothing is assigned.
  - The new row appears as the built create makes it.
  - Nothing is reused, because with nothing selected there is nothing to assign. Two Work area Faces are legitimate, for example one roughing and one finishing.
- **Inside an entered group with no member selected,** the bar stays absent, as built (`0111` 4.2).
- **Bar height:** the Face group can add a line to the nothing-selected Select bar at 324 px. That is measured at build and accepted; the design-system rows "Select bar layout" and "Machine family libraries..." carry the new figure at acceptance.

### 1.4 Face with a selection (BN4, BM3)

- **Plain press:** assigns to the last Face whose Area is **Shapes**, or creates "Face n" with Area Shapes.
  - A Work area Face is **never the target of a plain press**. Otherwise a maker who surfaced the board first and later faces one part would silently turn the surfacing Face into a Shapes Face.
  - The description reads "Assigns to Face 3" or "Creates Face 3".
- **Shift press:** always creates a new Shapes Face, as built.
- **Through the row:** assigning to a Work area Face through its row is deliberate. The built tick (`OperationRow.tsx` `TickBox`, tooltip "Assign to Face 1") stands in place of the glyph while items are selected. It does what criterion 7 says: the Area turns to Shapes, in the same step "Assign to Face 1".

### 1.5 Bore, Chamfer, Dogbone slot

These follow the built rule (`0161` 18.2):
- a press assigns to the last operation of the kind, or creates one;
- Shift creates a new one;
- the descriptions are "Assigns to Bore 1" and "Creates Chamfer 2".

An item may sit in several operations (criterion 42). Its pill shows one cell per operation, in list order.

## 2. Glyphs (criterion 1; BN5)

Rules of `0161` 18.1: a 16 x 16 grid, ink, `currentColor`, 1.5 px stroke unless named, polylines only (a circle is a regular 32-gon). A thin solid line is the item's outline, a dashed line is the tool path, and a section view is allowed (V-carve). `OperationGlyphs.tsx` and `operation_symbol.rs` draw the same coordinates, so the pill (`0171` 3) matches the bar.

| Kind | Glyph | Differs from |
|---|---|---|
| Face | 1 px solid square (1.25, 1.25) to (14.75, 14.75); inside it the zigzag polyline (4, 4.5) (12, 4.5) (12, 8) (4, 8) (4, 11.5) (12, 11.5), dashed 3 on 1.5: the raster | Pocket (nested squares, centre dot) |
| Bore | 1 px solid circle r 6.25 centred on (8, 8); dashed circle r 3.75 (3 on 1.5); solid 2 x 2 square (7, 7) to (9, 9): a round Pocket, rings inward | Drill (circle with a filled 3 x 3 point and no ring) |
| Chamfer | a section of a part's edge: 1 px solid (1.5, 5) to (7, 5) (the top) and (12, 10) to (12, 14.5) (the side); the broken edge 1.5 px solid (7, 5) to (12, 10) | V-carve (a V), Profile (plan squares) |
| Dogbone slot | 1 px solid rectangle (2.75, 4.75) to (13.25, 11.25); four 1.5 px circles of r 1.5 centred on its corners: the reliefs | every other kind; the only one with corner circles |

## 3. Rows and unfolded rows (criteria 2, 7, 8, 14, 18, 24, 27, 31, 35, 40, 47)

### 3.1 Kind words and names (BM4)

- The kind words are **"Face", "Bore", "Chamfer", "Dogbone slot"**. They are sentence case, like "Pattern stitch" and "Profile on the line".
- Operations are named "Face 1", "Bore 1", "Chamfer 1", "Dogbone slot 1".
- The stored kinds stay `face`, `bore`, `chamfer`, `dogbone`.

### 3.2 Lines 2 and 3 (`0161` 6.2, 28.2)

| Kind | Line 2 | Line 3 |
|---|---|---|
| Face | "Face · Work area" or "Face · 3 items" | "Ø 6 mm, 1 mm deep, 1 level, 50 %"; adds ", 45°" when Angle is not 0 and ", plunge" when Entry is Plunge |
| Bore | "Bore · 4 items" | "Ø 6 mm, 3 mm deep, 1 level, 40 %"; adds ", leave 0.3 mm" when Leave is not 0 (as Pocket) and ", plunge" |
| Chamfer | "Chamfer · Outside · 3 items" (as Profile) | "V 90° 12.7 mm, 1 mm wide, 1 mm deep" |
| Dogbone slot | "Dogbone slot · Inline · 6 items" | "Ø 3.175 mm, 3 mm deep, 2 levels, 40 %"; adds ", plunge" |

- "levels" counts the step-down levels (`0161` N59). "passes" stays reserved for Pocket's tool passes.
- " typed" after a typed feed and "T2 · " with two or more tools are added as built.
- A Face with Area Shapes and no items shows the built empty-operation state and writes nothing (criterion 7).

### 3.3 Unfolded rows, top to bottom

All numbers are settings Value fields with their fill bars: 228 px alone, 112 px in a pair. Each commit is one step **"Edit settings"**, and each strip press too. The built tail follows each table unchanged: Safe range, Spindle speed, Feed and Plunge with their Reason lines, Step-down, Reset to tool and Reset to page (`FamilyBody.tsx`). Values come from `hhhm` (criterion 2).

**Face**

| Control | Look | Range, default |
|---|---|---|
| Tool | Tool pick, **flat end mills only** (18.5 filter) | the page's flat end mill |
| **Area** | strip "Shapes" \| "Work area", 228 x 28, `role="radiogroup"` "Area" | as created (section 1) |
| Depth | 112, "mm", with the count line "1 level" at its right (N14, N59) | 0.1 to the Z travel, 1 mm; bar ends at the Z travel |
| Step-over | 228, "%" | 10 to 90 %, 50 %; bar ends at 90 |
| **Angle** | 228, "°" | 0 to 179°, 0; bar ends at 179 |
| **Entry** | strip "Ramp" \| "Plunge", 228 x 28, `role="radiogroup"` "Entry" | Ramp |
| **Ramp angle** | 228, "°"; shown while Entry is Ramp | 1 to 20°, 3°; bar ends at 20 |

There is no Direction strip, because a zigzag raster cuts both ways. There is no Leave field.

**Area pick (BN6, BM5):**
- **Shapes → Work area on a Face that holds items:** the items leave this Face in the same step "Edit settings", because a Work area Face holds no items (criterion 7). Their pill cells go. Undo brings them back. There is no notice.
- **Work area → Shapes:** leaves an empty Face that writes nothing (criterion 7).

**Bore**

| Control | Look | Range, default |
|---|---|---|
| Tool | Tool pick, flat and ball end mills | |
| Depth | 112, "mm", count line "2 levels" | 0.1 to the Z travel, 3 mm |
| Step-over | 228, "%" | 10 to 90 %, 40 % |
| **Leave** | 228, "mm" (Pocket's field, 28.1) | 0 to 1 mm, 0; bar ends at 1 |
| **Entry** | strip "Helix" \| "Plunge" | Helix |
| **Ramp angle** | 228, "°"; shown while Entry is Helix | 1 to 20°, 3° |
| Direction | built strip "Conventional" \| "Climb" | Conventional |

**Chamfer**

| Control | Look | Range, default |
|---|---|---|
| Tool | Tool pick, **V-bits only** | |
| **Side** | strip "Outside" \| "Inside" (Profile's strip without On the line), `role="radiogroup"` "Side" | Outside |
| **Width** | 228, "mm"; the bar ends at the upper limit | 0.1 mm up to the smaller of (Diameter − Tip) / 2 and the width the bit's Cutting length allows; default the smaller of 1 mm and that limit |
| depth line | under Width, plain 12 px muted: **"Depth 1 mm, from the bit's angle"** (the 30.3 form "…, from the tool"); not a field, not a Tab stop | follows Width and the bit |
| Direction | built strip | Conventional |

Chamfer has no Depth field, no Entry, no Ramp angle and no Step-over. The V tip enters by plunge (criterion 28). The built Step-down stays in the tail, because a typed step-down splits the cut (criterion 28).

**Dogbone slot**

| Control | Look | Range, default |
|---|---|---|
| Tool | Tool pick, flat end mills only | |
| **Style** | strip "Inline" \| "Side" \| "Minimal", 228 x 28, `role="radiogroup"` "Style" (BN7, BM6) | Inline |
| Depth | 112, "mm", count line | 0.1 to the Z travel, 3 mm |
| Step-over | 228, "%" | 10 to 90 %, 40 % |
| **Entry** | strip "Ramp" \| "Plunge" | Ramp |
| **Ramp angle** | as Face; shown while Ramp | 1 to 20°, 3° |
| Direction | built strip | Conventional |

### 3.4 Entry, one shared control (BN8)

- **Component:** one `EntryStrip` for Face, Bore and Dogbone slot. It is a `PresetStrip`, `role="radiogroup"` "Entry", with the cells the kind offers:
  - the ramped cell first and Plunge last, as Clearing puts Plunge last;
  - Face and Dogbone slot: "Ramp" \| "Plunge"; Bore: "Helix" \| "Plunge";
  - a kind never shows a cell it does not take (hidden, not disabled).
- **Ramp angle:** the Value field always sits directly under the strip and has the same label for Ramp and Helix (Words: "the slope of a ramp or helix").
  - While Entry is Plunge it is **hidden and keeps its value** (`0161` N58). Switching back shows it as it was.
- **Plunge on a cutter with Centre cutting = no:** the existing `hhhm` warn check in the Output group ("Flat 6 mm has no centre cut: pre-drill or start off the part."). Ramp and Helix never raise it (criterion 4). Nothing is added to the row.
- **Strips use text cells**, as every built operation strip does (Side, Direction, Clearing, Pattern). This also holds for Style (BN7): the canvas draws each style's relief in the same frame (section 4), so the shape is learned from the drawing, not from a pictogram. A pictogram cell would be the first in a `PresetStrip`.

### 3.5 Validation chips (the `0111` 6.4 rule: the text stays and nothing is written)

**Numbers in lines and chips** follow the Value field's display format (one rule for the row, the line and the chip), so the Chamfer line reads "Depth 1 mm, from the bit's angle" and "Depth 1.73 mm, from the bit's angle".


"Depth is 0.1 to 60 mm." (the upper end is the Z travel) · "Step-over is 10 to 90 %." · "Angle is 0 to 179°." · "Ramp angle is 1 to 20°." · "Leave is 0 to 1.0 mm." · "Width is 0.1 to 1.2 mm." (the upper end is the effective limit, so a width the cutting length cannot reach is refused with that limit in the text, criterion 27).

## 4. Canvas (criteria 5, 9, 23, 29, 38; BN9 to BN12)

### 4.1 Operations view

Each kind uses the `0161` 17.1 layers per item and operation: the `--tool-band` fill (unions filled once, N22), the item outline in ink, and the tool lines in `--cut`, each line over the white casing. Bands follow the zoom. Several operations on one item draw in list order, the later on top.

| Kind | Fill (`--tool-band`) | Red lines |
|---|---|---|
| Face | the union of the raster bands, filled once. The tool centre reaches the area's edge (x39a A), so the band overhangs the edge by r. Islands stay unfilled outside their offset | every raster line and every link at depth. The lines' direction is the Angle, visible at once |
| Face, Work area | the same over the page rectangle; the overhang lies on the pasteboard, drawn where it falls (17.4) | the raster over the page. **Show off** (`0101` 13.2) hides it like any operation (BN10) |
| Bore | the union of the ring bands: a disc of the hole, Leave narrower (BM10) | every ring and link; the wall ring's helix as one circle (criterion 23) |
| Chamfer | the V-bit band of criterion 29, 2·z·tan(Angle / 2) + Tip wide, centred on the tool-centre path (as `0161` 19.2 "V-bit band") | the tool-centre path, Tip / 2 off the outline |
| Dogbone slot | the union of the ring bands and the four reliefs, filled once, so each corner shows its style's shape (a circle on the corner, a notch into the end wall, or a small bulge) | every ring, link and corner excursion |

- **Not drawn,** as N19: depth, levels, ramps and helices as slopes, entry type, plunge dots and arrowheads. These belong to the Toolpath view.
- **Live (criterion 5):** an edit of Angle, Step-over, Width, Style, Side, Leave, Area or the tool redraws in the frame of the commit and on every pointer move of a fill-bar drag, and one undo redraws the old look. Depth, Entry, Ramp angle, feeds and Direction leave the look unchanged, as `0161` 17.4. There is no progress mark (N20).

### 4.2 No canvas handle yet (BN11)

- **Angle:** no handle. The red raster lines show the direction live while the maker types or drags the fill bar, and most faces run at 0° or 90°. A Work area Face also has no item to anchor a handle to.
- **Chamfer Width and Dogbone style:** no handle either. Width is a single number with a bar; Style is a three-way choice.
- **Later:** if the customer asks, the Parameter handle used for the Circular centre (design system row "Circular centre handle") is the pattern for an angle handle on a selected Shapes Face.

### 4.3 Toolpath view, height map, 3D

As built. Ramps and helices come from the builder as sloped moves: drawn as XY lines in the cut look, with the readout's Z following the marker (criterion 5). A Bore's helix draws over its wall ring. The plunge dot keeps its built meaning, where each pass starts. There is no new readout word (BN12).

## 5. Skipped items (criteria 3, 7, 17, 26, 34, 45; BN13, BN14, BM7)

**Where they show.** Skips appear as warn checks in the Output group (the `0029` 6.4 look), one line per operation and reason. Nothing else announces them: no dialog, no notice, no row line, no tooltip. Export and Send stay possible.
- The operation name is the text button that unfolds the row, as built.
- The count ("2 items") is the text button that selects the items, as built.
- Each line is at most 70 characters. A long operation name is cut first with an ellipsis, and the tooltip and accessible name carry it whole (the tool-library rule).

| Text (singular / plural) | Kind |
|---|---|
| "Face 1: 1 open path is not milled." / "… 2 open paths are not milled." | warn |
| "Bore 1: 1 item is not a circle; skipped." / "… 2 items are not circles; skipped." | warn |
| "Bore 1: 1 hole is no wider than the tool; use Drill." / "… 3 holes are no wider …" | warn |
| "Chamfer 1: 1 open path is not milled." | warn |
| "Chamfer 1: 1 item is too narrow for this tool." | warn (not a block, unlike Profile) |
| "Dogbone slot 1: 1 item is not a rectangle; skipped." / "… 2 items are not rectangles; skipped." | warn |
| "Dogbone slot 1: 1 slot is narrower than the tool." / "… 2 slots are narrower than the tool." | warn |

The longest with a 15-character name and a three-digit count is 57 characters.

**On the canvas,** a skipped item takes the **Output-off look** (`0161` N17): it is assigned but does not run, and its chips are muted. This holds for every reason in the table, including "no wider than the tool", because that is a warn here and not Profile's block. It also holds for a single skipped contour while the rest of the item is milled. The block look N18 stays for blocks.

## 6. Keyboard, screen reader, narrow width

- **Kind buttons:** in the built Tab order and with the built keys. Enter or Space presses; Shift+Enter or Shift+Space creates. The focus stays on the pressed button.
  - Expander as `0160` 31.1: a keyboard press moves the focus to the button in its new place.
- **Strips** (Area, Entry, Style, Side, Direction): one Tab stop each. Left and Right move and choose, as built.
  - When Entry turns to Plunge, Ramp angle leaves the Tab order and the focus stays on the strip.
- **Value fields:** the accessible names are "Depth, millimetres", "Step-over, percent", "Angle, degrees", "Ramp angle, degrees", "Leave, millimetres" and "Width, millimetres". Up and Down step as built.
  - Chamfer's Width has `aria-describedby` on the depth line, so the derived depth is heard on focus and after each commit.
- **Area switch that releases items:** the items' pills update. There is no live-region announcement (no success notice), and the History step is the record.
- **Narrow width:** the unfolded row is 228 px at every panel width.
  - Two-cell strips are 114 px per cell ("Work area" fits); three-cell strips are 76 px per cell ("Minimal" fits).
  - The Select bar wraps as in section 1.2.
- **No new shortcut.**

## 7. Texts (each at most 70 characters)

| Text | Where |
|---|---|
| "Face", "Bore", "Chamfer", "Dogbone slot" | kind names and tooltips |
| "More mill kinds" / "Fewer mill kinds" | expander and its group |
| "Creates Face 2 for the work area", "Assigns to Bore 1", "Creates Chamfer 2" | kind descriptions (assistive technology only) |
| "Area": "Shapes", "Work area"; "Entry": "Ramp", "Helix", "Plunge"; "Style": "Inline", "Side", "Minimal"; "Side": "Outside", "Inside" | strips |
| "Angle", "Ramp angle", "Leave", "Width", "Depth", "Step-over" | field labels |
| "Depth 1 mm, from the bit's angle" | Chamfer read-only line |
| "1 level" / "3 levels" | Depth count line |
| section 3.5 | validation chips |
| section 5 | warn checks |
| "Add Face 2", "Assign to Face 1", "Edit settings" | History steps ("Add Face 2" is new; the others are built) |

## 8. Decisions for veto (Proposal)

- **BN1** The six built kinds stay on row 1; Face, Bore, Chamfer and Dogbone slot sit behind ">>".
- **BN2** The expander word is "mill" ("More mill kinds"), stored as `curvyo.mill-kinds-row2`, closed by default.
- **BN3** With nothing selected, the Operation group on a CNC page shows Face alone, and a press creates a new Work area Face.
- **BN4** A plain Face press never targets a Work area Face; assigning through the row does, and turns it to Shapes.
- **BN5** The four glyphs of section 2.
- **BN6** Switching a Face to Work area releases its items in the same step.
- **BN7** Dogbone Style uses text cells with the epic's words "Inline", "Side", "Minimal" (from the customer's MillMage list).
- **BN8** One Entry strip (ramped cell first, Plunge last); Ramp angle sits under it, hidden with its value kept while Plunge.
- **BN9** The four Operations-view looks of section 4.1.
- **BN10** A Work area Face draws its band and raster over the whole page; Show off hides it.
- **BN11** No canvas handle in this story.
- **BN12** No new readout word in the Toolpath view.
- **BN13** Skip lines use the built "<operation>: …" form; a long name is cut first.
- **BN14** Every skipped item takes the Output-off look.
- **BN15** Chamfer shows its depth as a read-only line under Width.
- **BN16** Face's line 3 names Angle and Plunge only when they differ from the default.

## 9. Mismatches for the product owner

- **BM1 (criterion 1, "shown in the options bar of the operation and in its unfolded row"):** CNC operations have no options bar; every built kind keeps its fields in the unfolded row. Default: strike "the options bar of the operation and"; the fields live in the unfolded row only. An options bar for all CNC kinds would be a separate story and the customer's call, because it changes accepted behaviour.
- **BM2 (criteria 1, 6):** criterion 6 does not say how a Face is made with nothing selected, and the kind buttons are absent then today. Default BN3: state in criterion 6 that with nothing selected the Select bar offers Face alone.
- **BM3 (criteria 1, 7):** criterion 1's "a press assigns to the last operation of the kind" would turn a surfacing Face into a Shapes Face. Default BN4: a plain press skips Work area Faces.
- **BM4 (whole spec):** the UI kind word is "Dogbone slot" (sentence case, as "Pattern stitch"), not "Dogbone Slot". Default: sentence case in the UI; the spec may keep its heading.
- **BM5 (criterion 7):** the spec does not say what Shapes → Work area does to a Face's items. Default BN6: they leave the Face in the same undo step.
- **BM6 (criterion 35):** Style "Side" shares its word with the Side strip of Profile and Chamfer, a different meaning on the same page. The style words come from the customer's MillMage list (`b2jm` table), so the customer will recognise them. Default: keep "Side" (BN7). A note for the demo: "T-bone" is the maker's usual name for the sideways relief, if the customer prefers it (UI word only; the stored value stays `side`).
- **BM7 (criteria 7, 17, 26, 34):** the warn texts take the built check form "<operation>: <count> …" (`0161` 8, 18.6). The changed texts:
  - "Open path: not milled" becomes "Face 1: 1 open path is not milled.";
  - Chamfer's "is too small for this tool" becomes Profile's "is too narrow for this tool" (the same condition, the same words);
  - "3 holes are not wider than the tool: use Drill." becomes "Bore 1: 3 holes are no wider than the tool; use Drill." (one colon per line).
  
  Default: section 5.
- **BM8 (spec "UX notes" section):** point it to this file.
- **BM9 (brief, not spec):** the CNC bar holds six built kind buttons (three Profile sides), so it grows from 6 to 10, not from 4 to 8. This changes nothing in the spec.
- **BM10 (criteria 5, 23):** criterion 23 says Depth and Leave do not change the Operations view's look; criterion 5 says every drawn path equals the job's XY within 0.01 mm, and Leave moves the wall ring (13.4 mm instead of 14 mm at 0.3 mm). Both cannot hold. Default: criterion 5 wins, the look follows Leave (section 4.1); criterion 23 drops "and Leave".

## 10. Follow-ups outside this file (for the lead)

- **`specification.md`:** the "UX notes" section points here (BM8). Criteria 1, 6, 7, 17, 26, 34 and 35 are reworded per BM1 to BM7 once the product owner agrees.
- **`docs/design-system.md` at acceptance:**
  - the "Kind group expander" rule names CNC ("mill", `curvyo.mill-kinds-row2`);
  - the "Select bar layout" row gets the nothing-selected figure with Face;
  - a row "CNC flat and round operations (`bn46`)" covers the glyphs, the Entry strip, Area, Style, the Chamfer depth line and the skip look.

## 11. Implementer checklist

- `second_row()` holds the four kinds; `row2Word()` gains "mill"; stored key `curvyo.mill-kinds-row2`.
- The session sends the Face button alone while nothing is selected; a press creates a Work area Face; plain presses skip Work area Faces.
- The four glyphs in `OperationGlyphs.tsx` and `operation_symbol.rs`.
- Unfolded rows per 3.3:
  - Area strip, with the release of items;
  - Entry strip and Ramp angle, hidden with the value kept;
  - Angle, Leave and Width fields;
  - Chamfer's depth line with `aria-describedby`;
  - Style strip;
  - Tool pick filters;
  - the "levels" count lines;
  - lines 2 and 3.
- Operations-view looks of 4.1 with unions filled once; the Output-off look for skipped items.
- Skip warn lines of section 5 with the operation and count text buttons, and the name cut first.
