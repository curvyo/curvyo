# UX notes: CNC materials (rebuild, range model)

ux-engineer, 2026-12-08. Covers criteria 1 to 21 of `specification.md` (rebuild of 2026-12-08)
and replaces the notes of 2026-12-07 written for the per-tool-kind model (PR #639). Slice 2
(per-operation material) only where its place is reserved here. No new token, colour or glyph. No
popup, no success notice, no hint label. The (i) buttons and the About page are the customer's
deliberate request (2026-12-07, repeated 2026-12-08: "make a good help page"); the result and
Reason lines below are results and warnings, not tips.

Number display everywhere (Proposal, mismatch M4): cutting speed whole m/min, feed per tooth three
decimals ("0.050"), spindle speed whole rpm and feed whole mm/min with thousands separators, ties
rounded half up on the exact value (312.5 -> 313, 2,857.5 -> 2,858).

## 0. Built UI of PR #639: keep, change, delete

| Element (where built) | Verdict | What |
|---|---|---|
| Tab name, tooltip, header "Tools and materials" | keep | |
| Materials group: heading, `Plus` "New material", windowing, "In this project", damaged and newer rows (`CncMaterialsGroup.tsx`) | keep | |
| Material row: name, Duplicate (Ctrl+D), rename (F2, double-click), sync toggle, armed trash, `armText` | keep | |
| Row line 2 "Flat · Ball · V-bit · Drill" / "No rows" | delete | line 2 is the two ranges (section 2) |
| Starter line 2 and pick detail "Starting point: test on scrap" | delete | no estimate mark (criterion 3) |
| Kind blocks: heading, kind trash, `armRowText`, add-kind outline buttons | delete | one flat record (criterion 1) |
| "Speed by" strip (Spindle speed / Cutting speed) | delete | |
| Fields Spindle speed, Cutting speed, Chip load, Plunge %, Depth per pass %, Step-over % | delete | replaced by two range pairs and the Note (section 3) |
| Derived line under every material field ("= 722 mm/min for Flat 3.175 mm") | change | one result line per material body (3.3) |
| Starter body (per-kind inputs and results lines) | change | ranges, Note, source line, result line (section 4) |
| Five starters MDF, Plywood, Softwood, Hardwood, Acrylic | delete | nine table-book starters |
| Page Material pick with ids (`MachinesTab.tsx`), "Not in your library" + Save to library | keep | starter detail deleted; Safe range slider added under it (section 7) |
| Operation row Feed and Plunge `SettingsValueField` with Source line | keep | width back to 228 (no (i)) |
| Operation row Spindle speed read-only box (`CncOperationNumbers.tsx` `DerivedBox`) | change | `SettingsValueField`, overridable (criterion 16) |
| Operation row Step-down read-only box | keep | line text changes (8.4) |
| Source words Material, Tool, Default, Typed; "Typed · Material 720"; Reset labelled by source | keep | |
| Source lines "Material · from cutting speed 120 m/min", "Default · no Ball end mill row in MDF", "Default · MDF row out of range" | delete | |
| (i) beside Spindle speed, Cutting speed, Chip load (material) and Feed, Spindle speed (operation) | change | (i) only beside Cutting speed, Feed per tooth, Safe range, Flute form (criterion 21); the Feed and Spindle speed (i) of the operation row are deleted |
| `CncInfoButton`, the tab "About CNC materials", (i) focus and Escape return (`useTraceInfo`, return target) | keep | |
| About page text (`cncMaterialsText.ts`, `docs/cnc-materials.md`), strings test | change | text of 10.3; mechanism kept |
| `docs/cnc-materials.md` user part (first two paragraphs, "About" paragraph) | change | 10.4 |

## 1. Where things live

- **Library** (Tools and materials tab of a CNC page): tools, then the group **Materials**
  (starters first in criterion 3's order, then own materials in creation order, "In this project",
  damaged and newer rows). Windowed as built (criterion 23: 200 materials within 50 ms).
- **Page** (Document tab, Machine group): Material pick, then the **Safe range** slider (section 7).
- **Operation** (unfolded CNC row of `FamilyBody`): its own Safe range position and the calculated
  numbers with their Source and Reason lines (section 8).
- **Machine** (Machines tab, CNC machine body): Spindle min and max (section 6).

## 2. Material row, folded (40 px, 48 coarse)

- Line 1 as built. Line 2 (11 px `--panel-muted-fg`, one line, truncated): the two ranges,
  "250–500 m/min · 0.050–0.600 mm" (en dash, no spaces). "In this project": "Not in your
  library"; damaged: the reason; newer: "Newer version" (untouched, no body).
- Starter vs own: by the controls (a starter has Duplicate only) and its source line in the body;
  no colour, no badge.
- Accessible name "<name>, <line 2>" with the dash read as "to" ("MDF / HDF, 250 to 500 m/min,
  0.050 to 0.600 mm"); `aria-expanded`. One unfolded at a time; unfolding disarms a trash.

## 3. Own material, unfolded (criteria 1, 4, 5)

Body as built (`border-l-2` accent, `pl-3`, inner width 228 px), top to bottom:

### 3.1 Range editor (used for both ranges and for the machine's spindle, section 6)

1. **Label row**, 28 px: "Cutting speed, m/min" (12 px semibold `--toolbar-icon`) left; the (i)
   28 px right, name "About cutting speed". Second range: "Feed per tooth, mm", (i) "About feed
   per tooth". The unit is in the label so the 112 px fields need no suffix (the Rapid X / Y pair
   of the Motion group).
2. **Pair**, 28 px: two `EntryField`s, 112 + 4 + 112 = 228, prefix "Min" and "Max" inside left,
   value right, tabular. Accessible names "Cutting speed min, m/min", "Cutting speed max, m/min",
   "Feed per tooth min, mm", "Feed per tooth max, mm". The pair is a `role="group"` named after
   the label.
3. **Pair commit (permit over refuse):** the pair is committed when focus leaves the pair group
   or on Enter in either field (Enter commits, as everywhere in the app). Tab between Min and Max
   does not commit, so 300–500 -> 600–800 is typed in either order and only the final pair is
   checked. An invalid pair on Enter keeps the text and the chip and moves the focus to the
   partner field, ready for its number. Escape in either field restores both to the stored pair.
   One commit is one step "Edit material".
4. **Refused** (criterion 1; typed text stays, `aria-invalid`, 2 px `--field-invalid` border on
   the offending field, the `EntryField` chip under the pair, nothing written, nothing clamped).
   Texts, the range always named (the session's "X is A to B unit." pattern):
   - value out of bounds: "Cutting speed is 1 to 2,000 m/min.", "Feed per tooth is 0.001 to 2 mm."
   - min above max (chip on Min): "Cutting speed min is at most max (500 m/min).", "Feed per tooth
     min is at most max (0.100 mm)." (max shown as stored)
   - no number: "Enter a number."
   - More decimals than allowed are rounded and shown rounded (312.5 m/min -> 313; 0.0613 ->
     0.061): visible, not a refusal **(Proposal RE1)**.
5. Up/Down in a field: cutting speed 10 (Shift 50), feed per tooth 0.005 (Shift 0.05), each a
   pair commit; a step past the other end of the pair stops at it (the field the maker is in
   cannot jump over its partner).

### 3.2 Note

The `TestDetail` note look: label "Note" (12 px semibold), a wrapping `textarea` 228 px, 2 rows,
growing to 4, `maxLength` 200 (typing stops; no message), commit on blur, Escape restores, one
step "Edit material". Empty is fine; no placeholder text.

### 3.3 Result line (criterion 5)

Under the Note, 11 px muted, tabular, wraps (at most 2 lines), the body's last line:
"= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm" at the page's Safe range position, for the
**page's first tool** (UX-defined, D2): the tool of the first CNC operation in Operations-list
order; with no operation the first tool of the Tools list (the built-in Flat 3.175 mm). The "="
marks a result. A limit on the way is not repeated here (the operation row tells why). With the
page's Material on Default no line changes: the line still shows the material's own result.

### 3.4 New material

"New material" adds a copy of Softwood's numbers (criterion 4), unfolded, name in rename. Note empty.

## 4. Starter, unfolded (criterion 3)

Read-only: no rename, sync or trash; Duplicate (Ctrl+D) makes "<name> copy", own, unfolded, name
in rename, one step "Duplicate material". The body keeps the own material's structure so the eye
finds the same things in the same place:

1. Label row "Cutting speed, m/min" with its (i), then a plain line (14 px ink, tabular) "250 to
   500" in place of the pair.
2. Label row "Feed per tooth, mm" with its (i), then "0.050 to 0.600".
3. The Note when it has one, 12 px ink, wrapping, the customer's words as stored (criterion 3
   table), e.g. "1 or 2 flutes and minimum-quantity lubrication".
4. The source line, 11 px muted: "customer's table book, 2026-12-08" (criterion 3, verbatim;
   see M8).
5. The result line of 3.3.

No "estimate", "starting point", "test on scrap" anywhere. An own material of the same name beats
the starter in the page pick (criterion 3); in the group both are listed, the starter first.

## 5. Cutter fields in the tool row (criteria 6, 7, 9)

Own tool, unfolded, the fields before "Feeds · Default", in this order (all 228 px unless said):

1. Diameter; V-bit: Angle, Cutting length, Tip (as built).
2. **Flutes**, every kind (Drill and V-bit included), `EntryField` "Flutes", whole 1 to 8,
   refused "Flutes is 1 to 8.", Up/Down 1.
3. **Flute form**, Flat, Ball, V-bit (not Drill): `PresetStrip` 196 px, label "Flute form", three
   cells "Straight" | "Upcut" | "Downcut" (the shortened names keep "Spiral upcut" and "Spiral
   downcut" as cell tooltip and accessible name, the Choice strip rule), 4 px, (i) 28 "About flute
   form". Arrows choose; each choice one step "Edit tool".
4. **Centre cutting**, Flat only: `PanelSwitch` "Centre cutting", default on, one step "Edit tool".
5. **Result line** (criterion 5), 11 px muted, wraps: "= 24,000 rpm, 2,943 mm/min on MDF / HDF at
   25 %", shown while the page's Material is not Default and the tool has no own row for it
   (else that row is the source and no line). Every tool, not only used ones (D3).

Folded line 2 (built "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down") becomes "2 flutes,
upcut · 800 mm/min · ..." and on a Flat without centre cut "2 flutes, upcut, no centre cut ·
..." (the safety fact before the numbers; truncated, whole in the row name). Built-in tool body:
one plain line "2 flutes · Straight · Centre cutting" (Ball and V-bit without the last part,
Drill "2 flutes"), no (i).

## 6. Machine profile: spindle range (criterion 10)

CNC machine body (Machines tab): the built single field "Spindle max" becomes the range editor of
3.1 at the body's field width W: label row "Spindle, rpm" (on GRBL and grblHAL output formats
"Spindle, rpm ($31, $30)"), no (i); pair "Min" | "Max", each (W - 4) / 2. Pair commit as 3.1.3.
Refused: "Spindle min is 0 to 100,000 rpm.", "Spindle max is 1 to 100,000 rpm.", "Spindle min is at
most max (24,000 rpm)." (equal accepted; M5). One step "Edit machine"; the Machines tab's "Update
pages" offer as built. Built-in machine body: plain line "Spindle 0 to <max> rpm". A stored profile
without a minimum shows 0.

## 7. Page: Material pick and Safe range slider (criteria 3, 12, 20)

### 7.1 Material pick

As built ("Material: <name>", one step "Use material", "Not in your library" + Save to library).
Rows: Default, then starters in criterion 3's order, then own materials; **no detail text** (the
starter detail is deleted; names fit 244 px whole).

### 7.2 Safe range slider (the customer's explicit request, 2026-12-08: "with a slider for the safe range")

This is the panel's **second slider**, authorised by the customer's words (rule "Plain fields, not
sliders, in the panel": "a second one needs the customer"). It reuses the **Strength slider**
(`AdjustStrength.tsx`, design system row "Strength slider") unchanged in look and behaviour, at 244 px:

- Shown under the Material pick while the Material is not Default (it enters below the control
  just used, after the pick closes; nothing above moves).
- **Label row** 28 px: "Safe range" (12 px semibold) left, (i) 28 "About safe range" right.
- **Row 1:** slider 172 x 24 target (4 px track ink 25 %, fill `--accent`, 14 px white thumb,
  1.5 px `--accent` ring), 8 px, percent field 64 px ("25 %", `EntryField`, whole 0 to 100,
  "Safe range is 0 to 100 %."). `role="slider"`, name "Safe range", `aria-valuetext` "25 %, 313
  m/min, 0.061 mm per tooth".
- **Row 2:** "Careful" and "Bold" (12 px muted) under the slider's ends (the Strength slider's
  "Gentle" / "Strong": they name the ends of the scale, not a tip).
- **Result lines** (11 px muted, tabular, each one line, the slider's `aria-describedby`):
  "Flat 3.175 mm: 313 m/min, 0.061 mm per tooth" and "Window 0.050 to 0.095 mm". The tool is the
  page's first tool (3.3, D2), so the window is never ambiguous.
- Keys: Left/Down and Right/Up 5, Page Up/Down 25, Home 0, End 100; a drag snaps to 5 %. A typed
  whole number in the field is kept as typed (D4). One drag or one key run is one step "Safe
  range" (as Strength). Default 25 % on every page (Frage 16j2 default A).
- Moving it updates every operation that follows the page within 50 ms (criterion 23).

## 8. Operation row (criteria 11 to 16, 18, 19)

The unfolded CNC row, after Direction (V-carve and Drill: after Depth), in this order. Every
number keeps the built `SettingsValueField` (operation-settings rule, Frage 438 A), 228 px:

### 8.1 Safe range (196 + 4 + (i) 28)

- `SettingsValueField` "Safe range", %, bar 0 to 100, Up/Down 5 (Shift 25), shows the operation's
  effective position. Present on every CNC row while the page's Material is not Default (steady
  layout; it never comes and goes with a typed number).
- **Line slot** (Source style, one line, truncated): "Page" while it follows the page; "Typed ·
  Page 25 %" once moved on this operation (text, not colour, as "Typed · Material 720"); "Not
  used: typed numbers" or "Not used: the tool's own MDF / HDF row" when no number of this
  operation is calculated (a state, not a tip).
- **Result lines** under it while any number is calculated (11 px muted, tabular, one line each):
  "Cuts at 239 m/min, 0.061 mm per tooth" (the actual v_c' and f_z' of criterion 11, always shown,
  equal to the picks when nothing limits) and "Window 0.050 to 0.095 mm for 3.175 mm".
- **Reset to page**: outline text button with `RotateCcw`, in the row's foot (8.6), while the
  position is the operation's own; one step "Safe range"; focus to the Safe range field.
  Ctrl+Backspace on the field does the same (the value field gesture).

### 8.2 Spindle speed

`SettingsValueField` "Spindle speed", rpm, bar from the profile's min to max, Up/Down 100 (Shift
1,000), overridable (criterion 16 Proposal). Line slot: Source ("Material", "Tool", "Default",
"Typed · Material 24,000"). **Reason** under it when the actual cutting speed leaves the
material's range (M3): `TriangleAlert` 12 px + "Spindle-limited: cutting speed 239 m/min, below
the material's range." ("above" when the minimum raised it).

### 8.3 Feed and Plunge

Feed and Plunge as built, now both 228 (the Feed (i) is deleted). Line slot: Source. Under Feed:
- "Feed-limited: machine allows 2,000 mm/min." with `TriangleAlert` when the feed limit cut v_f;
- "Feed per tooth 0.042 mm is under the window: rubbing and burning risk." with `TriangleAlert`
  when f_z' falls under the window's low end (also in the output group, criterion 14).
Plunge's Source "Material" means 40 % of the calculated feed (About page says so; no line).

### 8.4 Step-down (read-only box, as built)

Line: "Default · 50 % of diameter" (criterion 18), "Tool" or "Typed" when typed there; V-carve
"Max depth · one pass" (criterion 19).

### 8.5 Line rules

- Source lines: one line, truncated, whole text in the field's description (as built).
- **Reason and warning lines wrap**, at most 2 lines (a 70-character line is about 2 x 40
  characters at 11 px in 228 px); never truncated. Each starts with `TriangleAlert` 12 px; the
  text is the field's `aria-description` after its Source.
- Result lines ("Cuts at", "Window") carry no glyph: they are results.
- With Source Tool or Typed on spindle and feed: no result, window or Reason lines (criterion 14);
  only the built machine-limit warns.
- **No "Feed per tooth limited by cutter diameter." line** (M2): the window line already shows it.

### 8.6 Row foot

Built "Reset to material" / "Reset to tool" (typed numbers) and the new "Reset to page" (own
position), each only while it applies, stacked 4 px apart, in the foot so nothing above moves.
Folded row line 3 unchanged.

## 9. Output group checks (criteria 8, 9, 13, 14)

Warn checks (one line, at most 70 characters, Export never blocked), wording **(Proposal, M1)**:
- "Flat 6 mm has no centre cut: pre-drill or start off the part." (61; the spec's line is 73)
- "Downcut 3 mm: chips pack at this depth." / "Upcut 3 mm may lift the top face of a sheet."
- the Spindle-limited, Feed-limited and rubbing lines of section 8, prefixed by the operation name
  as the built checks do, cut by the built 70-character rule (tool or operation name cut first).

## 10. (i) buttons and About CNC materials (criterion 21)

### 10.1 Buttons

`CncInfoButton` as built (Lucide `Info`, 28 px, plain button, no `aria-pressed`, a Tab stop after
its control). Exactly four kinds, nowhere else:

| Button | Beside | Entry |
|---|---|---|
| About cutting speed | Cutting speed label row (own material, starter) | Cutting speed |
| About feed per tooth | Feed per tooth label row (own material, starter) | Feed per tooth |
| About safe range | Safe range label row (page), Safe range field (operation) | Safe range |
| About flute form | Flute form strip (own tool) | Flute form and teeth |

Press: the About page at that entry, focus on its term; Escape returns to the tab, the unfolded
material, tool or operation and the (i) (as built); opened from the strip, Escape returns to the
canvas.

### 10.2 Page

As built: Properties-strip tab "About CNC materials", last, only while a CNC page is active, never
switching by itself; 244 px, own scroll, definition list, terms semibold ink, texts muted, entry
ids `cnc-info-<term>`. Two small tables (10.3, Feed per tooth): `table` with a caption, 11 px
tabular, three columns (d, window, pick at 25 %), 1 px `--panel-border` rules, no fill. Formula
symbols: the text writes "v_c", "v_f", "f_z"; the page renders the letter after "_" as `<sub>`,
`docs/cnc-materials.md` keeps "v_c" literally so the strings test compares plain text.

### 10.3 Text (final copy; the implementer puts it in `cncMaterialsText.ts` and `docs/cnc-materials.md`)

**Title:** About CNC materials

**Intro:** A CNC material holds two ranges from a table book: the cutting speed and the feed per
tooth. Curvyo calculates the spindle speed and the feed for the cutter of each operation and for
your machine, and says why when your spindle or your machine's feed limit cannot give what the
material wants.

**Cutting speed:** How fast the cutting edge moves through the material, v_c, in metres per minute
(m/min). A material gives it as a range, for example 250 to 500 m/min for MDF / HDF. The safe range
picks one speed inside it; at 25 % that is 312.5 m/min for MDF / HDF.

**Feed per tooth:** How much material each tooth takes per turn, f_z, in mm (also called chip
load). A material gives it as a range over all cutter sizes: a small cutter belongs at the low
end, a large one at the high end. Too much breaks a small cutter; too little rubs and burns on a
large one. So Curvyo cuts the material's range to a window between 1.5 % and 3 % of the cutter
diameter d: the top of the window is the smaller of the material's maximum and 3 % of d, the
bottom is the larger of the material's minimum and 1.5 % of d. Where the bottom would lie above
the top, the window is the single value at the top. Every operation shows the window it used.
Windows and the pick at a safe range of 25 %:

Caption: MDF / HDF, 0.05 to 0.6 mm

| Cutter | Window in mm | At 25 % |
|---|---|---|
| 1 mm | 0.030 to 0.030 | 0.0300 |
| 3.175 mm | 0.050 to 0.0953 | 0.0613 |
| 6 mm | 0.090 to 0.180 | 0.1125 |
| 8 mm | 0.120 to 0.240 | 0.1500 |
| 12 mm | 0.180 to 0.360 | 0.2250 |

Caption: Hardwood, 0.02 to 0.09 mm

| Cutter | Window in mm | At 25 % |
|---|---|---|
| 1 mm | 0.020 to 0.030 | 0.0225 |
| 3.175 mm | 0.0476 to 0.0900 | 0.0582 |
| 6 mm | 0.090 to 0.090 | 0.0900 |
| 8 mm | 0.090 to 0.090 | 0.0900 |
| 12 mm | 0.090 to 0.090 | 0.0900 |

A 1 mm cutter in MDF / HDF gets 0.030 mm, below the material's 0.05 mm, because 0.05 mm would be
5 % of its diameter; from 6 mm up a cutter in hardwood stays at the material's maximum of 0.09 mm.

**Spindle speed:** How fast the spindle turns, n, in revolutions per minute (rpm); it is written to
the job as the S word. n = v_c × 1000 / (π × d), with d the cutter diameter in mm (a V-bit's
diameter at its top). MDF / HDF at 312.5 m/min gives 31,330 rpm on a 3.175 mm cutter and 16,579 rpm
on a 6 mm cutter. Your machine's Spindle min and Spindle max limit n. On a 2,000 to 24,000 rpm
spindle the 31,330 rpm become 24,000 rpm, so the 3.175 mm cutter really cuts at 239 m/min, below
the material's 250 m/min, and the operation says: "Spindle-limited: cutting speed 239 m/min, below
the material's range." Acrylic on the same cutter is limited too, but its 239 m/min is still inside
its range of 200 to 500, so nothing is said. A large cutter meets the other end: 50 mm in stainless
steel at 50 m/min wants 318 rpm, the spindle turns at least 2,000 rpm, and the cutter cuts at 314
m/min, above the range. Every operation shows the cutting speed and feed per tooth it really cuts
at.

**Feed:** How fast the cutter moves through the material, v_f, in mm/min: v_f = n × z × f_z, with z
the number of teeth. Curvyo uses the spindle speed after its limit, so each tooth still takes the
feed per tooth the safe range picked. At 25 % on a 2,000 to 24,000 rpm spindle: MDF / HDF, 3.175 mm,
2 teeth: 24,000 rpm, 2,943 mm/min. MDF / HDF, 6 mm, 1 tooth: 16,579 rpm, 1,865 mm/min. Acrylic,
3.175 mm, 2 teeth: 24,000 rpm, 2,858 mm/min. Acrylic, 6 mm, 1 tooth: 14,589 rpm, 1,349 mm/min. Your
machine's feed limit caps v_f: at 2,000 mm/min the first example runs at 2,000 mm/min, each tooth
takes only 0.0417 mm, under the window's 0.050 mm, and the operation warns of rubbing and burning.
The plunge into the material is 40 % of the feed. A number you type on an operation or a tool's own
row for the material is used as it is; Reset brings back the calculated one.

**Safe range:** One slider places both picks inside their ranges: at 0 % the lowest cutting speed
and the lowest feed per tooth of the window, at 100 % the highest. v_c = minimum + position ×
(maximum − minimum), and the same for f_z inside the window. The page has one position, next to its
Material; an operation can have its own, and Reset to page returns it to the page's. It starts at
25 %: careful, but off the very bottom of the feed range, where a tooth rubs instead of cutting. Both
ends can hurt the cut. Too slow a feed at too many rpm: the tooth rubs instead of cutting, the edge
heats up and burns. Too fast a feed at too few rpm: each tooth takes too big a bite and the surface
tears out. So when the edge burns, move the slider up: each tooth takes a thicker chip and cuts
instead of rubbing. When the surface tears out or the cutter chatters, move it down.

**Flute form and teeth:** The teeth (flutes) are the cutting edges of a cutter, 1 to 8; the feed
grows with their number. Few teeth leave room for chips, which helps plastics and soft metals:
acrylic cuts best with one, copper with one or two. Spiral upcut lifts the chips out of the cut: it
clears deep slots, but can lift the top face of a sheet and tear out its top edge. Spiral downcut
presses the chips down: a clean top edge, but in a deep slot the chips can pack and overheat the
cutter. Straight pushes neither way: a neutral choice with a rougher finish. Curvyo calculates
nothing from the flute form. It warns when a downcut cutter goes deeper than twice its diameter and
when an upcut cutter cuts through a sheet.

**Centre cutting:** A centre-cutting end mill has edges across its tip and can plunge straight
down. One without a centre cut cannot: it needs a pre-drilled hole or a start off the part. Profile
and Pocket enter with a straight plunge, so for such a cutter the output group warns. Ball end
mills, V-bits and drills always cut at the centre.

**Depth per pass:** How deep each pass goes. Unless you type it, it is half the cutter diameter
(3.175 mm: 1.59 mm; 6 mm: 3 mm) for every material; the safe range does not change it. Metals
usually need less: type it on the operation or the tool. A V-carve cuts its full Max depth in one
pass, because it looks best that way; type a smaller step-down if your machine needs it.

**Materials:** The nine built-in materials come from the customer's table book, 2026-12-08. They
cannot be changed; Duplicate makes your own copy to change. Cutting speed in m/min, feed per tooth
in mm:
- Softwood: 300 to 500; 0.025 to 0.1.
- Hardwood: 200 to 450; 0.02 to 0.09.
- MDF / HDF: 250 to 500; 0.05 to 0.6.
- Plywood / chipboard: 250 to 500; 0.05 to 0.3.
- Acrylic: 200 to 500; 0.03 to 0.1. Best with a single-flute cutter and compressed air or
  minimum-quantity lubrication.
- Brass: 120 to 250; 0.02 to 0.06.
- Copper: 80 to 180; 0.015 to 0.04. One or two flutes and minimum-quantity lubrication.
- Steel (various): 50 to 120; 0.01 to 0.05. Rough values; the fine tuning is yours.
- Stainless steel: 40 to 80; 0.01 to 0.03. Keep the feed as constant as possible: cut, do not rub.
Metals need your judgement: cooling, the rigidity of your machine and a small depth per pass matter
more than any table. Curvyo proposes numbers inside a comfortable range; it does not decide for
you.

*(End of the copy.)* Note for the implementer, not page text: every number in 10.3 reproduces
with criterion 11 and the 1.5 % / 3 % window except as listed in M4 (2,858 needs exact
arithmetic). The 2026-12-07 intro sentence about estimates is gone.

### 10.4 `docs/cnc-materials.md` (user part above the shared text)

"A CNC material gives the mill its spindle speed and feed for the cutter in use. Pick one on a CNC
page (Document tab, Machine group, Material) and set the Safe range under it. Each operation shows
the numbers Curvyo calculated, where they come from, and why when your machine limits them. The nine
built-in materials stand first; they are read-only, and Duplicate makes your own copy to change.
Make your own in the Materials group of the Tools and materials tab: two ranges and a note. Set
your machine's Spindle min and max in the Machines tab. Nothing is clamped silently: a limit is
named on the operation and in the output group." Then "## About CNC materials" with 10.3.

## 11. Keyboard

- Tools tab: as built (Tab to "New material", row buttons, Enter or Space unfolds, F2 renames an
  own material, Ctrl+D duplicates any, Delete arms the trash, Escape outside a field to the canvas).
- Own material body Tab order: Cutting speed (i), Min, Max, Feed per tooth (i), Min, Max, Note.
  Starter body: the two (i). Tab between Min and Max does not commit; Enter in either commits the
  pair (an invalid pair moves the focus to the partner field).
- Tool body: Diameter, ..., Flutes, Flute form strip (one Tab stop, arrows choose), its (i), Centre
  cutting switch (Space).
- Page: Material pick, Safe range (i), slider, percent field.
- Operation row: ..., Direction, Safe range field, its (i), Spindle speed, Feed, Plunge, (tabs),
  Reset buttons. Ctrl+Backspace on Safe range returns it to the page's.

## 12. Accessibility

- Text, never colour, tells typed from calculated (Source words, "Typed · ..." line, Reset
  presence) and warning from result (`TriangleAlert` plus words; the glyph is `aria-hidden`).
- Result lines are the `aria-describedby` of the slider or field they belong to; Reason lines
  are the field's description; nothing is a live region except the armed-delete text (polite
  status region, as built).
- Slider `aria-valuetext` carries the percent and the two picks. Range fields' names carry
  "min"/"max" and the unit.
- Hit targets 28 px (24 px row buttons as built), coarse rows 48 px. Only existing tokens.

## 13. Undo steps

"Add material", "Duplicate material", "Rename material", "Delete material", "Edit material" (one
range pair commit, the Note), "Save to library", "Use material", "Safe range" (page slider run,
operation move, Reset to page), "Edit tool" (Flutes, Flute form, Centre cutting), "Edit machine"
(spindle pair), the built operation steps for Spindle speed, Feed, Plunge and their Reset.

## 14. Binding customer rules, how they apply

- **Inline delete confirm:** the material trash as built (soft red row, filled trash, second press,
  4 s, "Press again to delete MDF / HDF copy. Pages keep their copy."). Starters have no trash.
- **No success notices:** no toast after Duplicate, Save to library, a pair commit or a slider move.
- **No hint labels:** no captions or placeholders; Result and Reason lines are results and
  warnings; "Careful" / "Bold" name the scale's ends; the four (i) are the customer's deliberate
  request.
- **Permit over refuse:** the pair commits as a whole (3.1.3); extra decimals are rounded, not
  refused; a typed slider percent is kept; limits are named, never clamped silently, Export never
  blocked.
- **Expandable second row for full bars:** not applicable (no bar is touched).
- **Operations are tools, not properties / no popping sections:** the Safe range field is steady on
  every CNC row while a material is picked; result lines sit below the controls they follow.

## 15. Decisions (Proposal, vetoable at the demo)

- **D1** Page slider = the Strength slider (customer asked for a slider); operation override = the
  `SettingsValueField` every operation number already is (Frage 438 A).
- **D2** "The page's first tool" = the first CNC operation's tool, else the first library tool.
- **D3** Every tool row shows its result line on the page's material, not only tools in use.
- **D4** Keys and drag move in 5 % steps; a typed whole percent is kept.
- **D5** Range pairs commit as a pair on leaving the group (RE1: extra decimals rounded).
- **D6** The spindle range uses the same range editor; "$31, $30" in the label on GRBL and grblHAL.
- **D7** (i) also beside a starter's range labels (the place a newcomer reads first).

## 16. Mismatches for the product owner (proposals above; no answer needed unless vetoed)

- **M1 (criteria 8, 13):** the Spindle-limited lines are 72 characters and the centre-cut check 73,
  over the 70 the spec sets. Proposed: "Spindle-limited: cutting speed 239 m/min, below the material's
  range." (69) and "Flat 6 mm has no centre cut: pre-drill or start off the part." (61). Criterion
  15's short form "Spindle-limited: 239 m/min, below range (min 250)" is a third wording; the notes
  use the 69-character one.
- **M2 (criteria 15, 17):** criterion 17 shows "Feed per tooth limited by cutter diameter." whenever
  the window differs from the material's range, which for MDF / HDF is every cutter under 20 mm,
  while criterion 15 shows "none" for such rows. The notes drop that line: the always-shown
  window line says it.
- **M3 (criteria 13, 15):** criterion 13 fires on any clamped n, criterion 15's Acrylic row (n
  clamped, 239 m/min inside 200 to 500) shows none. Rule used: the Reason line fires only when the
  actual cutting speed leaves the material's range; the "Cuts at" line always shows the actual
  numbers (Acrylic 3.175 mm: "Cuts at 239 m/min, 0.060 mm per tooth").
- **M4 (criteria 12, 15) numbers not reproduced:** "25 %: 312 m/min" is 312.5, which rounds half up
  to 313 (the notes show 313); Acrylic 3.175 mm v_f = 24,000 x 2 x 0.05953125 = 2,857.5 exactly,
  2,858 half up, but double-precision gives 2,857.4999 -> 2,857: the core must round the exact value
  (architect). "40 % matches the built-in tool's 300/800" is 37.5 %. Criterion 15's "0 % and 100 %
  reproduce the ends of both ranges" is, for f_z, the ends of the window (criterion 17).
- **M5 (criterion 10):** "1 to 100,000, minimum below maximum" vs a Generic minimum of 0 and the
  edge test "maximum equal to the minimum accepted". The notes accept min 0 to 100,000, min at most
  max.
- **M6 (criterion 21):** the old "Source" entry is not in the new list; its content is the last two
  sentences of "Feed".
- **M7 (criterion 12):** "steps of 5 %" with a typed 27 % kept (D4).
- **M8 (criterion 3):** the source line "customer's table book, 2026-12-08" reads oddly to any user
  who is not the customer; kept verbatim, worth a look at the demo.

## 17. Design system (rows for `docs/design-system.md` when the slice is Done)

- "Plain fields, not sliders, in the panel": add the **Safe range** slider as the second customer
  exception (customer 2026-12-08), same look as Strength.
- "CNC materials group": rewrite: line 2 the two ranges; body two range editors, Note, result line;
  starters as plain lines with Note and source line; no kind blocks.
- New row "Range editor": label row with unit (and (i)), Min | Max pair 112 + 4 + 112, pair commit,
  "X min is at most max (N unit)."; used by CNC materials and the CNC spindle.
- "Derived line" -> "Result line": "= ..." in the library, "Cuts at ..." / "Window ..." on an
  operation, no glyph; "Reason line": `TriangleAlert` + text, wraps to 2 lines.
- "Source line": drop the cutting-speed and per-kind variants; add "Typed · Page 25 %", "Not used:
  ...", "Default · 50 % of diameter", "Max depth · one pass"; Spindle speed editable.
- "CNC materials info tab and page": entries of 10.3, the four (i) of 10.1, tables.
- "CNC tool library": Flutes on every kind, Flute form strip, Centre cutting switch, line 2 wording.

## 18. UI review checklist

1. Materials group: nine starters in criterion 3's order, line 2 "250–500 m/min · 0.050–0.600 mm"
   style, Duplicate only; no "estimate", "starting point" or "test on scrap" anywhere in the app.
2. Starter unfolded: label rows with (i), plain ranges, Note in the customer's words, source line,
   result "= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm" (MDF / HDF, 2,000 to 24,000 rpm, 25 %).
3. Own material: 300–500 -> 600–800 typed Min first then Max: accepted as one step; Min 600 with
   Max 500 and focus out: refused "Cutting speed min is at most max (500 m/min).", text kept,
   nothing written; Escape restores both.
4. Out of bounds: "Feed per tooth is 0.001 to 2 mm."; 0.0613 shows 0.061; Note stops at 200.
5. Nothing runs past 228 px in the body at 244 px panel width; the pair fits "Max 2000".
6. Tool: Flutes on all four kinds; Flute form on Flat, Ball, V-bit; Centre cutting on Flat only;
   line 2 "no centre cut" when off; (i) "About flute form".
7. Machine: Spindle Min | Max pair, "$31, $30" on GRBL; min 0 accepted, min = max accepted.
8. Page: Safe range appears under a picked material, 25 %, "Careful"/"Bold", result lines
   "Flat 3.175 mm: 313 m/min, 0.061 mm per tooth", "Window 0.050 to 0.095 mm"; arrows 5, Page 25,
   Home 0, End 100; a drag is one undo step "Safe range".
9. Operation, MDF / HDF, Flat 3.175 mm 2 flutes: Spindle 24,000 "Material", Reason "Spindle-limited:
   cutting speed 239 m/min, below the material's range." wrapped whole, Feed 2,943, Plunge 1,177,
   "Cuts at 239 m/min, 0.061 mm per tooth", "Window 0.050 to 0.095 mm for 3.175 mm".
10. Same with feed limit 2,000: Feed 2,000 with "Feed-limited: machine allows 2,000 mm/min." and the
    rubbing line; output group carries both as warn; Export works.
11. Acrylic 3.175 mm: 24,000 rpm, 2,858 mm/min, no Reason line. MDF / HDF 6 mm 1 flute: 16,579,
    1,865, no Reason line, no "limited by cutter diameter" line.
12. Move the operation's Safe range: line "Typed · Page 25 %", "Reset to page" in the foot; Reset
    and Ctrl+Backspace return it, one step each; nothing above the field moves.
13. Type a Feed: "Typed · Material 2,943", result lines stay for the spindle; type Spindle too:
    Safe range line "Not used: typed numbers", no result lines.
14. (i) exactly four kinds; none beside Feed or Spindle speed; Enter opens the page at the entry,
    Escape returns to the same row and (i). Page text equals 10.3 word for word; tables fit 244 px.
15. Centre cutting off on Flat 6 mm with a Profile: "Flat 6 mm has no centre cut: pre-drill or start
    off the part." in the output group; on: none.
16. Screen reader: slider value text "25 %, 313 m/min, 0.061 mm per tooth"; Reason lines read as
    descriptions; warnings are words, not only the glyph.
17. No toast, no hint line, no placeholder, no new tooltip besides the (i) names and the shortened
    Flute form cells.
