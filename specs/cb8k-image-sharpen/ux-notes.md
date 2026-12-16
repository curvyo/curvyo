# cb8k Optimise for laser: UX notes

ux-engineer, 2026-12-15. Written from `specification.md` (slices 1 and 2), `0135` `ux-notes.md` (§3.1 to §3.5, §8,
§16, P5, P8, P29), `docs/design-system.md` ("Image adjustments") and `docs/ui-elements.md` (§6 Toggle button, §7
Choice strip), and from the built `AdjustmentsGroup.tsx`, `PresetStrip.tsx`, `AdjustGlyphs.tsx` and
`AdjustStepRow.tsx`. Nothing new is added: no colour, token, component or shortcut. **(Proposal)** items can be
vetoed at the demo. E1 to E7 are deltas for the product owner.

## 1. Laser grey step (criteria 1, 2, 17)

- **Band and add toolbar.** Band B becomes Channel mix, Denoise, **Laser grey**, Levels, Curves, Local contrast,
  Contours, Sharpen.
  - Add-toolbar row 1 gets eight buttons: 8 x 28 + 7 x 4 = 252 of 256 px, so no wrap.
  - Tooltip and name: "Add Laser grey".
  - Row 1 stays hidden while the Preset is not Expert (`0135` P8). That rule already hides Curves and Contours, so
    criterion 25 changes nothing here.
- **Row.** As in `0135` §3.6, named "Laser grey".
  - Folded line 2 and derived line 2: "Radius 0.40 mm, Colour contrast 60 %".
  - Accessible name: "Laser grey, Radius 0.40 mm, Colour contrast 60 %".
- **Body.** Bar number fields, 28 px high, two rows of the 228 px body column **(Proposal)**:
  - **Radius**: 112 px, mm, two decimals (as Sharpen's Radius).
  - **Colour contrast**: about 148 px, %, on its own row. "Colour contrast 100 %" is longer than "Edge softness
    20 %", which needed 136 px. Size it with `fieldLabelWidth` so "100 %" never touches the label.
  - Refusals as in `0135` §3.8: "Between 0.05 and 20.00 mm", "Between 0 and 100 %".
- **Glyph (Proposal).** The eighth tone glyph: 16 x 16, ink, 1.5 px, round caps, no AI spark.
  - Shape: an 11 x 9 rectangle cut in two by a vertical line at its centre. The left half has three diagonal 1 px
    hatch strokes; the right half is empty.
  - It reads "two areas stay different greys, the edge kept".
  - It is distinct from Channel mix (three circles), Local contrast (two small squares) and Levels (bars).

## 2. Preset strip (criteria 19, 20, 24)

- **Rows (Proposal; verify at build at 14 px).** Today's row 1 already takes about 231 of 256 px, so
  `PRESET_BREAK` changes to three rows:
  - Row 1: **Laser (auto)** | Photo | Graphics
  - Row 2: Black and white | Line art | Expert
  - Row 3, behind Expert (§4): Dot raster | Newspaper
- **Laser (auto) cell.** Visible and accessible name "Laser (auto)". Tooltip "Laser (auto) · Dither: by picture".
- **Where the kind shows (Proposal).** The detected kind is **not** in the cell. Re-detection after Crop, Resize or
  Upscale would change the cell's width and reflow its row.
  - It is shown in the derived block's first line (12 px muted): **"From preset Laser (auto) · Photo"**.
  - Strength is left out for this preset. With the kind, the line would need about 320 px, and the Strength field
    40 px above shows the same number (E2).
  - The other presets keep "From preset Photo, Strength 50 %".
  - Ellipsis plus a whole-text tooltip stays as a safety. The kind is never the part that gets cut.
- **A pick.** One step "Edit adjustments". In the same frame the Dither strip presses the dither of the detected
  kind. No notice.

## 3. Remove background toggle (criteria 21 to 23)

- **Look.** A toggle button, not a switch: `docs/ui-elements.md` §6 forbids sliding switches (E1).
  - `ToggleButton` in the panel look, 256 x 28. The Remove background step glyph, then the label **"Remove
    background"**, which never changes.
  - Outline when off, "Pressed" when on. `aria-pressed`. No tooltip (a text button names itself).
- **Place.** Row 4b: under the Strength rows, before the dither mode's fields. Shown only while the Preset is Laser
  (auto).
- **One place for the step (Proposal, E3).** While the Preset is Laser (auto):
  - the toggle stands for the stack's Remove background step;
  - that step is not drawn as a row in the step list;
  - add-toolbar row 2 has no Remove background button;
  - under every other preset the step is an ordinary row again (criterion 23).
  Progress and Cancel therefore exist once.
- **Everything the row offered stays reachable.** Under the toggle, whenever it is shown, the last line is the
  folded **Model licence** disclosure (ADR 0076 decision 9). Whenever a result exists, there is "Stored result
  2.1 MB" with the outline **Remove stored result** (`0135` criterion 66, E14).
- **States.** The state row sits 4 px under the toggle and is built from the AI step's own parts (`0135` §8; the
  words are those of criteria 63 to 66):

| State | Toggle | Under the toggle (then the licence line) |
|---|---|---|
| Off | outline | nothing |
| Consent pending | **outline**: no step until Download (criterion 22) | the Model consent box: "Downloads the <model name> model (<size> MB) once from <host name>. Your picture does not leave this computer.", **Cancel** \| **Download** (Apply look, 400 ms guard), focus on Cancel |
| Downloading | pressed | 4 px bar, "Downloading 21 of 64 MB", **Cancel** |
| Running | pressed | 4 px bar, "Running · 62 %" (or "Running on one core · 62 %"), **Cancel** |
| Done | pressed | "Stored result 2.1 MB", Remove stored result; no notice. The canvas shows the checkerboard where nothing burns |
| Out of date | pressed | `TriangleAlert` 16, "Out of date. The stored result still burns.", **Run**, then the stored-result line |
| No result (cancelled, result or model removed) | pressed | **Run** and the model line ("Model not downloaded yet (38 MB).", "Download paused at ...") |
| Failed | pressed | **Try again**, then one of: "Model host not reachable. Everything else keeps working and stored results still burn." (muted); "The downloaded model did not match its checksum and was removed." (alert); the criterion 66 limit refusal "This result would be 70 MB; ..." (alert); the storage or no-longer-available lines of ADR 0076 decision 7 |

- **Presses and undo** (`0135` §14):
  - On: one step "Edit adjustments" (adds the step or switches it on), then its Run as "Run Remove background".
  - On while the model is missing opens the consent. Cancel, Escape, another tab or selection, or a second press on
    the toggle leave it off, with no undo step.
  - Download: "Edit adjustments", then the download and the Run.
  - Off: "Edit adjustments". The stored result is kept.
  - **Off during a download or a Run (Proposal):** cancels it and switches the step off in that same step. A partial
    download is kept for resuming. Panel controls are never greyed, so the press must mean something.
- **Focus.** As in `0135` §8: when the focused button is replaced, the button in its place takes the focus. When
  the state row empties, the focus goes to the toggle.
- **Tab order.** Strength slider, Strength field, the toggle, the state-row buttons, the licence disclosure, the
  dither fields, Make editable.

## 4. Behind Expert (criterion 24)

- **Same radiogroup (Proposal).** Row 3 belongs to the one `radiogroup` "Preset". It is rendered only while the
  Preset is Expert, Dot raster or Newspaper.
  - The arrows move over the rendered cells only, in reading order, without wrap. End reaches Expert first, then
    Newspaper once row 3 shows.
  - Visible cell names are "Dot raster" and "Newspaper" (`0135` P5's "Dots" goes, E5). Accessible names and
    tooltips as in `0135` §3.2.
- **Open-group look (Proposal).** While Dot raster or Newspaper is pressed, the Expert cell carries a 2 px
  `--toolbar-icon-active-bg` bar along its bottom edge, pointing down to the open row.
  - The strip still has exactly one pressed cell.
  - The 3:1 non-text contrast is met, which blue text on the panel would only just reach.
  - The dotted ring of `0166` means "Default" and is not reused.
- **Calm.** Nothing animates.
  - Row 3 (29 px) appears and goes in the frame of the pick, as Strength does.
  - The pressed cell and everything above it never move.
  - The Dither strip shifts only on the press that opens or closes the group. That press is a disclosure the maker
    asked for, below the pointer, and Expert hides Strength in the same frame (E6).
  - Moving between Expert, Dot raster and Newspaper moves nothing.

## 5. New pictures start on Laser (auto) (criterion 27)

- **Verdict.** The grey canvas is acceptable UX **on a laser page**, and it is what the customer asked for ("it
  does not need to look prettier"). The Select view shows what will burn as grey; the Operations view shows the dots.
- **What makes it clear.** No tip and no notice; both are forbidden.
  - The imported picture is selected. Its Style tab shows Laser (auto) pressed, the kind's dither pressed and "From
    preset Laser (auto) · Photo". **Superseded by slice 4 (§8, E12):** the Style tab shows the read-only pointer
    "Laser (auto) · Stucki"; the block itself is the picture's open row in its Image operation.
  - **Restore original** is enabled at once: one press gives the colour picture back (Expert, Floyd-Steinberg).
  - **Before and after** shows the original beside the dots. It is one press away and never opens by itself.
- **Known cost.** A maker on the Operations tab sees grey without the reason in view, because selection switches no
  tab (`0135` P3). One press on the Style tab shows it. **Slice 4 (§8):** once the picture is in an Image
  operation, its row there shows the preset and the dither in its summary line, so the reason is in view.
- **Other pages (Proposal, E4).** `adjust_target` (`curvyo-editor-wasm/src/session/image_adjust/picture.rs`) checks
  only "one image selected", not the page kind. A colour photo on a print-and-cut, design or embroidery page must
  not turn grey. Laser (auto) is therefore the start only for a picture imported or pasted onto a **laser page**;
  elsewhere a new picture stays on Expert.
- **Undo.** The import and the registers are one undo step, named as the import is today.

## 6. Rows for `docs/design-system.md` and `docs/ui-elements.md` (the implementer adds them)

`design-system.md`, section "Image adjustments":
- **Preset strip (replace):** "`PresetStrip`, `radiogroup` "Preset", fixed rows: Laser (auto), Photo, Graphics /
  Black and white, Line art, Expert / Dot raster, Newspaper.
  - The third row is rendered only while the Preset is Expert, Dot raster or Newspaper. Expert then carries a 2 px
    `--toolbar-icon-active-bg` bottom bar when it is not pressed itself.
  - Laser (auto) tooltip: "Laser (auto) · Dither: by picture". The kind is never in the cell; the derived line
    reads "From preset Laser (auto) · <kind>"."
- **Picture's Dither strip (amend):** "New picture: Floyd-Steinberg" becomes "the dither of the detected kind on a
  laser page; Floyd-Steinberg elsewhere and after Restore original".
- **Add toolbar, Bands, Step glyphs (amend):** Laser grey after Denoise, row 1 is 252 px, glyph as in `cb8k`
  `ux-notes.md` §1. Under Laser (auto), row 2 has no Remove background.
- **Laser grey body (new):** as in `cb8k` `ux-notes.md` §1.
- **Remove background toggle (new):** as in `cb8k` `ux-notes.md` §3. It covers the look, the place, the step not
  drawn twice, the state table and "off cancels".

`ui-elements.md`:
- §6 "When" and "Built": add "Remove background (Laser (auto), `cb8k`)".
- §7 Choice strip: add "A fixed row may be rendered only for some values (the Preset strip's Expert row). The arrows
  move over the rendered cells, and the parent cell carries a 2 px pressed-colour bottom bar."

## 7. Proposals and spec deltas

Proposals:
- P1: three strip rows.
- P2: the kind shown in the derived line.
- P3: the toggle replaces the step row and its add button under Laser (auto).
- P4: Off cancels a download or a Run.
- P5: the Expert bottom bar.
- P6: row 3 in the same radiogroup.
- P7: the Laser grey fields on two rows.
- P8: the glyph.
- P9: Laser (auto) as the start on laser pages only.

Spec deltas:
- **E1** Criteria 21 to 23: the "switch" is a toggle button (`docs/ui-elements.md` §6).
- **E2** Criterion 20: the line reads "From preset Laser (auto) · <kind>", without Strength.
- **E3** Criterion 23: under Laser (auto) the Remove background step is shown as the toggle with its state row,
  stored-result line and licence line, not as a row, and its add button is hidden.
- **E4** Criterion 27: "a picture newly imported or pasted onto a laser page"; on other pages it starts on Expert.
- **E5** Criterion 24 and `0135` P5: the cell reads "Dot raster", not "Dots".
- **E6** `0135` §3.1: the Dither strip moves when the Expert row opens or closes.
- **E7** `0135` §16 ("no automatic preset guess") and P29 ("a new picture's dither is Floyd-Steinberg") are
  withdrawn by criterion 27 for laser pages.

## 8. Slice 4: the picture block moves to the laser side (Frage g4m3 A, 2026-12-16)

ux-engineer, 2026-12-16. **The customer decided Frage g4m3 A.** The whole picture block leaves the Style tab
and moves onto the Image operation in the Operations tab of the laser page. The block is today's Adjustments
group (`AdjustmentsGroup.tsx`): Preset with Laser (auto), Strength, the Remove background toggle, the picture's
Dither strip and the step Value fields.
- **Data stays per picture.** `0135` Frage 272 A and Frage 283 B stay valid. Clones keep their own settings.
- **Reason.** The customer picked a dither on a drawing page and nothing visibly changed. The dots show only on
  the laser page and in the job. The operation's own Dither strip also looked like the same control.
- **Nothing new is added**: no colour, no token, no component and no shortcut.

**(Proposal)** items can be vetoed at the demo. P10 to P21 and E8 to E15 continue §7.

### 8.1 Pictures part of the unfolded Image row

- **Place (P10).** The **Pictures part** is the last part of an unfolded Image row's body.
  - It comes after the lower part (Bidirectional fill, Scan angle, Overscanning, Z offset).
  - It opens with a hairline and the sub-heading **"Pictures"**, in the "Tabs" sub-heading look: the 14 px Image
    kind glyph and 12 px semibold ink.
  - Operation-wide settings stay above it. Opening or folding a picture therefore moves nothing above the part.
- **When it shows.** Only while the operation holds at least one raster leaf: an own image, a linked clone, a
  clone member or a member of a placed page (`0123` criterion 46). Otherwise it is absent, not disabled.
- **Width (P11).** The part spans the whole content column, the width the Style tab gives the group today
  (measured 256 px with an overlay scrollbar). It cancels the body's 12 px indent, its 4 px right padding and the
  row's 2 x 4 px padding.
  - The Operations list is its own scroller (`OperationsSection.tsx`, `overflow-y-auto`). It takes the panel
    body's scrollbar style (`scrollbar-width: thin`, as `.properties-panel-body`), so the part is never narrower
    than the Style tab's group (Proposal). Verify at build that add toolbar row 1 and the toggle fit, as there.
  - The unfolded row's 3 px `--accent` bar ends at the part's hairline. The row ground continues to the end of
    the part.
  - Why: the body is only 232 px wide (256 − 8 − 12 − 4). Several sizes need more:
    - add toolbar row 1: 252 px;
    - the Remove background toggle and Make editable: 256 px;
    - step bodies: 228 px.
  - At full width every slice 1 to 3 size stays exactly as built, and nothing is re-flowed.
- **Picture list.** `role="list"` named "Pictures in <operation name>".
  - **Order**: as in the Layers tab, top first. Pictures reached through a placed page follow, in that page's
    Layers order.
  - **Row (40 px, the Materials row height).**
    - Line 1: `ChevronRight`/`ChevronDown` 12 px, 4 px, the Layers Image kind glyph 16 px, 4 px, then the name.
      The name is 13 px ink, the Layers row name (file name without folder, or the given name). It truncates,
      with the whole name as tooltip only when cut.
    - Line 2: the **summary**, 12 px muted (§8.4).
    - No thumbnail (P12): the Layers rows have none either, and opening a row selects the picture on the canvas,
      where its handles show which one it is.
    - Open look: `ChevronDown` and the name in semibold. The ground does not change, because the row ground is
      already the selected operation's.
    - A clone row is a row of its own (it has its own override and its own place). So is the same picture in a
      second placement.
  - **Unreadable picture** (`0123` criterion 36): no chevron. Line 2 reads "Cannot be read", 12 px muted with
    `TriangleAlert` 12 px. A press only selects it.
- **Open block.** An open row shows under it the Adjustments group as built (`0135` §3, `cb8k` §1 to §4 and
  slice 3), with three changes:
  - the group is named "Adjustments of <picture name>";
  - **row 2, the state line, is gone** ("Not engraved yet", "Numbers for Image 1, 0.10 mm"). Inside an operation
    the picture is engraved, and its numbers are this operation's (§8.3);
  - for a clone, the `0057` override row **Adjustments**, Original's | Own, is the first line under the header
    (P13; it moves out of the Style tab's clone block, `0135` §9 otherwise unchanged).
- **One open at a time (P14).** Opening a row folds the open one in the same frame, as operation rows do
  (`0111` 6.1). This keeps the row at most one block tall, even with 50 pictures.
- **Stored results line.** The line "Stored results 120 MB of 512 MB" counts the whole document. It moves to the
  last line of the Pictures part and appears once, not once per block.
- **Many pictures.** The picture rows are part of the unfolded row, which stays one window item of variable
  height (`0111` 6.1). Fifty folded rows are 2000 px. No inner windowing.

### 8.2 Which row is open; selection (P15)

**Opening a row**:
- A press on a folded row, or Enter, Space or Right on it, opens the row.
- It also **selects that picture's placement on the canvas**: the image, the clone, or the placed page that holds
  it. So the canvas handles, Crop on the canvas and Before and after all refer to the open picture.
- A press on the open row, or Left on it, folds it. The selection stays.
- Opening and folding are session state. They are never saved and are no history step.

**Selecting on the canvas** (or in Layers):
- It never unfolds an operation row and never switches tabs (`0135` P3, `0111` 6.1).
- When **the unfolded row is an Image operation** and exactly one of its pictures is selected (an image or a
  clone, not a placed page with several), that picture's row opens, the others fold, and the row scrolls into
  view (nearest).
- Any other selection leaves the picture rows as they are.

**When an Image row unfolds**, the row that opens is chosen in this order:
1. the selected picture of this operation;
2. otherwise the picture open there last in this session;
3. otherwise, when the operation has exactly one picture, that picture;
4. otherwise none.

**Crop on the canvas** is absent (hidden, not disabled) for a picture reached through a placed page. Its Crop
fields work. On the laser page the placed page is selected as a whole, so its member has no crop frame there.

### 8.3 One picture in several Image operations (P16)

The picture has a row in every Image operation that holds it. All those rows edit the same registers, so an edit
in one is shown in the others at once.

Inside a row, **this operation's Interval** is used:
- for the derived rows and their numbers;
- for Make editable (criterion 29);
- for the operation the Before and after pane opens with. Its Operation strip is preselected to this operation.

The canvas look still uses the first Image operation (`0135` criterion 60, unchanged).

### 8.4 The summary

One text is used in three places: the picture row's line 2, the Style tab pointer (§8.6) and the accessible name.
- **Format**: "<Preset> · <dither short name>", with the visible preset cell name and the dither short names of
  the Image row's line 3.
  - Examples: "Laser (auto) · Stucki", "Photo · Jarvis", "Dot raster · Halftone", "Grey 10–35 %".
  - Expert adds the number of manual steps when it has any: "Expert · Floyd · 3 steps".
- **Clone prefix**: "Original's · " or "Own · ".
- **Remove background** on under Laser (auto) adds " · No background".
- **Out of date**: an Out of date AI result puts the 12 px `TriangleAlert` before the line, as a folded step's
  line 2 does.
- **Overflow**: the line ends in an ellipsis, with the whole text as tooltip.

### 8.5 The operation's own Dither (gradient fills)

- **Unchanged** as built (`ImageSettingsGroup.tsx`, `0135` §10, P30). It is shown only while the operation holds
  a gradient fill. It is the last part of the Image settings, under the label **"Dither for gradient fills"**
  (12 px muted). That label is also the strip's accessible name.
- **The two strips are never adjacent** (P17). Between the operation's strip and any picture's strip lie:
  - the lower part (Bidirectional fill, Scan angle, Overscanning);
  - a hairline;
  - the "Pictures" sub-heading;
  - the picture's own row.

  The picture's strip sits in a group named after the picture. Its strip stays unlabelled, with the accessible
  name "Dither" (`0135` P28).
- An operation with only pictures shows no operation Dither at all, as today. So the common case has exactly one
  Dither strip per picture.

### 8.6 Style tab: the read-only pointer (P18)

**When it shows.** Exactly one image or image clone is selected, with the Select tool, on a drawing, sketch or
laser page, while the **document has at least one laser page**. The Style tab then shows, where the Adjustments
group was (after the clone block of a clone):

| Row | Content |
|---|---|
| Heading, 28 px | "Adjustments", 14 px semibold. No buttons |
| Line 1, 16 px | The summary (§8.4), 13 px ink. Ellipsis, whole text as tooltip |
| Line 2, 16 px | 12 px muted, where it burns: "Image 1 on Laser 1". On that laser page itself: "Image 1". In several operations: " and 2 more" is added. In none: **"Not in an Image operation"** |
| Jump, 4 px down | Outline text button, 256 x 28, no tooltip. **"Show on laser page"** on a drawing or sketch page; **"Show in Operations"** on the laser page. Accessible name "Show in Image 1 on Laser 1". Absent while the picture is in no Image operation |

**The group** is `role="group"` "Adjustments". It has no editable control: the block lives only on the laser side.

**The jump.** Its target is the first Image operation that holds the picture, in page order and then in
Operations-list order. Laser pages only, reached through the picture itself, a clone of it or a placed page. One
press does all of this, with no history step:
1. activates that page (row "Page activation");
2. shows the Operations tab;
3. selects and unfolds the row, folding any other row (a row press);
4. opens the picture's row;
5. selects the placement on that page;
6. scrolls the row into view (nearest);
7. puts the focus on the picture row. The ring shows only for the keyboard.

The jump does not pan or zoom. "Show in Operations" on the laser page does steps 2 to 4, 6 and 7; the selection is
already there.

**Not in an Image operation.** No button and no tip. On a laser page the Select bar's Image kind button already
assigns the picture. On a drawing page the picture burns once a laser page places that page.

**No laser page in the document**: the pointer is absent only while the picture's adjustments are at their
defaults (the test that greys Restore original). The Style tab of such an image looks as it did before `0135` (the
greyed style headers, `GreyedStyleHeaders`). A picture with adjustments (pasted from a laser page, or its laser page
deleted) still shows the pointer with its summary and "Not in an Image operation". The canvas shows it adjusted
(`0135` criterion 15), so the reason must stay in view.

**Other selections.** Several images, or an image together with paths, show no pointer (as before: no group).
Plotter, embroidery and CNC pages show no pointer either.

### 8.7 Keyboard and focus (P19)

**Route to a picture block.** There is no Operations-tab chord (no new chord):
1. the Operations tab button in the strip;
2. Tab to the row list;
3. Up or Down to the Image row, then Enter to unfold it;
4. Tab through the body: the set, the Image settings, the gradient Dither strip (one stop), the lower part;
5. the **picture list, one Tab stop** (roving; the stop is the open row, else the first);
6. Up, Down, Home and End move between pictures. Enter, Space or Right opens, Left folds;
7. Tab enters the open block in `0135` §13 order, as amended by `cb8k`. The Strength slider is gone (slice 3):
   - the header buttons;
   - for a clone, the override pill;
   - the Preset strip, then the Dither strip;
   - the Strength field;
   - the Remove background toggle, its state-row buttons and the licence disclosure;
   - the dither mode's fields;
   - Make editable;
   - the add toolbar, then the step list;
   - the fields of each open step body.
8. After the block's last control, Tab goes to the next operation row's list stop. Shift+Tab reverses all of it.

**Escape**, innermost first. Each level stops the key from reaching the next:
1. In a field: the field reverts (its own rule).
2. With the Model consent open: Cancel. The focus goes to the toggle or to Run (`cb8k` §3).
3. On an armed trash: it disarms.
4. Anywhere else in the block: the **focus goes to the picture row**, and the row stays open.
5. On a picture row: the focus goes to the operation row (the body's existing rule, `OperationBody`).

The Crop bar and the Before and after pane keep their own Escape, which applies while the focus is in them.

**Focus after a change.** When the picture whose row or block holds the focus leaves the operation (unassigned,
deleted, an undo), the focus goes to the next picture row. Failing that it goes to the previous one, and with no
picture left (the part is gone) to the operation row.

**Consent cancel triggers** (`cb8k` §3, `0135` §8) gain: folding the picture row, opening another picture's row
(another selection) and folding the operation row.

### 8.8 Empty states

| State | Shows |
|---|---|
| Image operation without items | Neither the Pictures part nor the operation Dither (as built) |
| Only gradient fills | The operation Dither with its label. No Pictures part |
| Only pictures | The Pictures part. No operation Dither |
| Pictures, none open | The rows with their summaries. Nothing under them but the Stored results line when it applies |
| Picture cannot be read | Its row, not openable (§8.1). The check line of `0123` criterion 36 as built |
| Style tab, picture in no Image operation | The pointer with "Not in an Image operation" and no button |
| Style tab, no laser page in the document | No pointer while the adjustments are at their defaults; otherwise the pointer with "Not in an Image operation" (§8.6) |

### 8.9 Unchanged from slices 1 to 3

- The Value fields everywhere, and Strength as one Value field (criterion 29).
- The 1000 ms picture wait and the live picture with no blank or flicker (criterion 30, `lib/pictureWait.ts`).
- The Preset strip rows, the Expert row, Laser (auto), the Remove background toggle and its states, and the
  Laser grey step.
- The undo steps and their names. Header buttons, Copy and Paste adjustments, Restore original and the Before and
  after pane, except that the pane opens with the row's operation (§8.3).

### 8.10 Proposals and spec deltas (slice 4)

Proposals:
- P10: the Pictures part last in the body.
- P11: it runs the full column width, and the accent bar ends at it.
- P12: no thumbnail.
- P13: the clone override row moves into the block.
- P14: one picture open at a time.
- P15: the selection rules of §8.2.
- P16: the row's operation's Interval.
- P17: the two strips separated.
- P18: the pointer and the jump.
- P19: the focus and Escape order.
- P20: no pointer without a laser page while the adjustments are at their defaults.
- P21: Crop on the canvas absent for placed-page members.

Spec deltas for the product owner:
- **E8** `0135` criterion 1 and §2, `cb8k` criteria 19 to 24 and 29: the group is the open picture row of the
  Image row's Pictures part. The Style tab shows the read-only pointer of §8.6.
- **E9** `0135` criteria 11, 29 and 60: inside a row, the derived numbers, Make editable and the Before and after
  default use that row's operation. The state line goes. "Not engraved yet" becomes the pointer's "Not in an Image
  operation".
- **E10** `0135` §9 and criterion 9: the Adjustments override row sits in the clone's picture block, not in the
  Style tab clone block.
- **E11** `0135` criterion 63 and `cb8k` §3: the consent also cancels on folding the picture or operation row.
- **E12** `cb8k` §5 and criterion 27: what makes Laser (auto) visible is the Image row's open picture, not the
  Style tab. The "Known cost" (grey without the reason in view) is resolved once the picture is in an Image
  operation.
- **E13** `0135` §13: the keyboard route is §8.7.
- **E14** Without a laser page in the document, a picture whose adjustments are at their defaults has the Style tab
  of before `0135`. With adjustments it shows the pointer.
- **E15** A picture on a laser page that is in no Image operation cannot be adjusted until it is assigned. That
  follows from g4m3 A; see the open point in the report.
