# 0179 LightBurn import: UX notes

ux-engineer, 2026-12-07. Covers criteria 1, 8, 12, 13, 15 and 19 (16 and 22 join the same notice). Checked against `frontend/src/App.tsx` (`ErrorDialog`, `CanvasNotice`), `components/ErrorDialog.tsx`, `components/CanvasNotice.tsx` (its `persistent` slot), `components/HistoryPreview.tsx` and `docs/design-system.md` rows "Import button", "SVG notices and refusals". No new button, panel, dialog or token. No message after a clean import.

## 1. Entry (criterion 1)

- **Open...** (File tab): a filter "LightBurn projects (*.lbrn2)" after "Curvyo projects and SVG drawings (*.curvyo, *.svg)", before "All files". The content decides (root `LightBurnProject`).
- **Drop on the canvas:** a `.lbrn2` file is accepted with the built outline; it lands as Frage 561 A says (a new page, not at the drop point).
- **Import button** (Ctrl+I, Proposal L1): the same filter after "Embroidery files", same result, so the one import entry takes every file Open takes.
- **Busy:** from 1 MiB "Opening job.lbrn2..." in the notice slot, cursor `wait`, `aria-busy`, as `0024`.
- File names in every text are cut at 24 characters, ellipsis in the middle, extension kept (`0024`).

## 2. Refusals: nothing imported (criteria 1, 13)

The built `ErrorDialog` (AlertDialog, one OK, stays until OK or Escape), title **"Can't open file"**, one sentence ending "Nothing was changed.":

- Wrong root: "job.lbrn2 is not a LightBurn project. Nothing was changed."
- Damaged: "job.lbrn2 is damaged at line 214: <fault>. Nothing was changed." with `<fault>` one of: "the XML is not valid", "the file ends too early", "a rectangle has no width" (pattern "a <shape> has no <field>": shape rectangle, ellipse, path, text, group, image; field width, height, radius, points, transform, layer, text), "a transform is not a number". The line is the XML line of the first fault.

## 3. Report after an import with something to act on (criteria 8, 12, 15, 16, 19, 22)

**Component (L2, Proposal):** one report in the `persistent` slot of `CanvasNotice` (where `HistoryPreview` shows its banner): the canvas-chip surface, 12px `--toolbar-icon`, max 480px, `whitespace-pre-line`, `role="status"` polite, one line per kind below, and a secondary `Button` **OK** (`Check`, 28px) at its right. It **stays until OK**, the next Open, Import or drop (which replaces it), or Ctrl+Z of "Import LightBurn file". No timer, no focus move; OK is a Tab stop as Back to live is. Above a History banner when both show.

Lines, in this order, each at most 70 characters, only those that apply:

| Criterion | Line |
|---|---|
| 8, text kept as paths | "Font Arial Rounded not found, text kept as paths." |
| 8, nearest font used | "Font Arial Rounded not found, used Source Sans 3." |
| 12, 22 | "Skipped: 3 barcodes, 1 array, 2 unknown elements." |
| 15 | "Offset Fill read as Fill: C02, C05." |
| 16 | "Min power dropped on 2 layers." |
| 19 | "Work area differs: file 600 x 400 mm, machine 430 x 390 mm." |

- Several fonts: one line per font up to three, then "and 2 more fonts not found."; layer lists stop after three names with "and 2 more".
- Skip kinds, singular and plural: tab set, variable text, array, script, barcode, unreadable image, unknown element; counted kinds in this order, "1 array" / "3 arrays".
- Sizes in the display unit, whole millimetres, " x " with spaces, as the Machine block.

## 4. Decisions for veto (Proposal)

- **L1** The Import button and its picker accept `.lbrn2` too.
- **L2** The report is a persistent canvas-slot notice with OK, not a dialog: the maker sees the drawing it is about. Design system row "Canvas notice slot" gains it when built.
- **L3** A text kept as paths gets a line too (criterion 8 names only the nearest-font case): the text is no longer editable, which is a thing to act on.
