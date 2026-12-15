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
    preset Laser (auto) · Photo".
  - **Restore original** is enabled at once: one press gives the colour picture back (Expert, Floyd-Steinberg).
  - **Before and after** shows the original beside the dots. It is one press away and never opens by itself.
- **Known cost.** A maker on the Operations tab sees grey without the reason in view, because selection switches no
  tab (`0135` P3). One press on the Style tab shows it.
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
