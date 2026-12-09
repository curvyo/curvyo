# Color management: palettes, thread palettes, colour history, other colour models

Status: Done (PR #660), built in slices 1, 2 and R1 to R10; per slice (state 2026-12-09):
- Slices 1 and 2 (criteria 1 to 40): Built on `story/color-management`, PR pending (`Done (PR #n)` is set in the PR). They were Ready on 2026-12-08 and stay as the record of what was built.
- **Rescope of 2026-12-09 (customer answers to Frage 1 to 15), slices R1 to R9, criteria 41 to 82: Ready (2026-12-09).** ADRs 1v1w, 09q8, pbzb, 92ty, r5pn (and the rescope section of `adrs.md`) and the UX notes U20 to U31 exist; the ADRs are Proposed and are accepted with the PR (persistence, sync, document model: `needs-customer`). The slices stand on the defaults of Frage 16 to 22 and Frage 23 (the 224 px block height U21 assumes); none of those blocks a build.
- **Slice R10 (criteria 83 to 89): Ready (2026-12-09).** The `spike/moxcms-cmyk` passed with amendments (ADR p9z7 decisions 6 and 8, criterion 88 and the architect's PO note 10 aligned); its UX notes (U29) exist.
Priority: Should (was Could; the customer moved it up, Frage 10 B; `docs/requirements.md` R-EDIT-017 follows)
Origin: Customer (the feature and the rescope decisions of 2026-12-09); slice order, numbers and wording of the criteria are **(Proposal)**, vetoable at the demo

After the MVP (the laser sequence in `specs/README.md`), on top of `0017-style-panel-rework`
(Done, #78). One story, one PR on `story/color-management` at the end (customer, 2026-12-09).

## User value

As a maker I want colour palettes that I can fill, name, reorder, import, export and that follow
me to my other computers and into my projects, the colours I used last at hand, thread palettes
from an embroidery extension whose thread I keep through every edit, and the other colour models
including CMYK with a colour profile, so that I pick a colour once, reuse it everywhere and, for
embroidery, end up with real threads.

The customer's reasons: colours matter, for embroidery most of all, so the palette has to be
customizable and extendable; thread palettes come later on top of it. It is one advanced
feature, "colour management", and it is explicitly not a wide bar like Inkscape's.

## What exists today (after `0017`)

Per colour: a swatch (display only), an eyedropper, an 8-digit RGBA hex field, an inline
saturation/value area and hue slider (always visible, no disclosure), and an Opacity value
field. No popup. No palette, no history, no other colour model, no current/old swatch pair.

## Reference tools

- **Inkscape:** a palette bar along the bottom plus a Swatches dialog; palettes are GIMP `.gpl`
  files. Wide, always visible, takes canvas height.
- **Ink/Stitch:** ships thread makers' charts as `.gpl`, installs a maker's own `.gpl`; the
  palette drives the thread names in print preview. The bar for the embroidery use (later slice).
- **LightBurn:** a fixed row of layer colours; colour is the layer. Not our model (style per
  object, roles separate, `R-MFG-002`).
- **GIMP:** colour dialog with several models, steppers, toggles, history. The customer: far
  too much, restless. Kept from it: the current/old swatch pair.
  What we do better than Inkscape: nothing on the canvas is taken away, the palette is in the
  panel's colour block, and the history is automatic.

## Guardrails from the customer (final)

- Inline, no popups, no popovers (`0017` panel rule).
- No fat bar. Whatever we add lives in the properties panel, in the colour block.
- Tabs, not stacked rows: colour history goes into a tab.
- No +/- buttons. No 0..100 / 0..255 toggles.
- A current and an old swatch side by side in the picker.
- Palettes are customizable and extendable; thread palettes come later.

## Slicing (Proposal)

**Built already (record, criteria 1 to 40):** slice 1 = Picker / Palette / History tabs,
current/old pair, history per app (24), the built-in "Basic" palette, user palettes (max 3, 20
entries) in our own record, local storage; slice 2 = `.gpl` import and export (Frage 1 C: `.gpl`
is part of the first slice).

**What the rescope changes in the built code**, in build order. Each slice is a vertical piece the
customer can try; the order puts what needs no new design first and the document-model changes
after the ADRs that decide them. One PR at the end.

| Slice | What | ADR | UX notes | Status |
|---|---|---|---|---|
| R1 | No built-in palette; `.gpl` text as the stored format; migration of the built records (Frage 4 B, 5 B, 16) | 1v1w | U22, U31 | Ready |
| R2 | Entry names kept; up to 100 palettes of 512 entries; import keeps the first 512 and reports (Frage 13 A, 14 B, 19) | 1v1w (2, 3) | U21 to U24, U28 | Ready (the 224 px of U21 is Frage 23, default A) |
| R3 | Export flattens translucent entries onto white and reports how many (Frage 15) | 1v1w (4, 5) | U28 | Ready |
| R4 | Eyedropper "pick into the palette" (Frage 8 A) | none needed (1v1w decision 9) | U25 | Ready |
| R5 | Colour history per project as well as per app (Frage 3 C, 17) | pbzb | U27 | Ready |
| R6 | Palettes sync as a library kind (Frage 2 B) | 09q8 | U22, U26 | Ready |
| R7 | Project copy of the palettes the project uses (Frage 2 C, 18) | pbzb | U22, U26 | Ready |
| R8 | Palettes provided by extensions (Frage 4 B, 21) | r5pn | U22, U26 | Ready |
| R9 | Thread identity: an applied entry keeps a link (maker, code) (Frage 6 B, 22) | 92ty | U30 | Ready |
| R10 | HSL / HSV / CMYK entry and ICC profile for CMYK (Frage 7 B, 20) | p9z7 | U29 | Ready (2026-12-09; spike passed with amendments) |

Why this order: R1 and R2 are the base every later slice stands on (the store and the sizes);
R3 and R4 are small and independent; R5 to R7 each change the document model or the sync design
and wait for their ADRs; R8 and R9 are the thread route (the embroidery extension is "already
roughly in", Frage 10 B) and need R6/R7 so a thread link can always be resolved; R10 stands alone
and goes last because it brings a dependency. R3, R4 and R10 can move earlier if an ADR is late.

## Acceptance criteria, slices 1 and 2 (built; the rescope below changes some of them)

Colours are RGBA, 8 bits per channel. "Committed" means the same as in `0017` (criteria 18, 19,
24): the edit is written to the document as one undo step, on release, key-up, Enter or Tab in
the hex field, or a click; the live preview frames before it are not commits. "Applying" a
colour to the selection means a commit on the stroke or fill of all selected objects. Everything
below is per colour block (Stroke and Fill each have their own).

### Tabs

1. Given a selection whose stroke (or fill) paint is Solid, then under its Color row there is a
   `tablist` with the tabs "Picker", "Palette", "History", in that order, 28 px high, text 14 px,
   each an inline control (no popup, no popover, no dropdown). The strip is one Tab stop; Left
   and Right move and select without wrapping, Home and End select the first and the last. With paint
   None or no selection the strip is not shown (as `0017` criterion 6).
2. Given any tab, then the tab content area is 224 px high (changed by the rescope; was 116), so the y position of the row below
   the block is the same in all three tabs. A tab switch is instant, no animation. The Picker tab
   shows exactly the saturation/value area and hue slider of `0017` criteria 17 to 21.
3. Given the maker picks a tab, then that tab stays for the Stroke block and, separately, for
   the Fill block until the app is closed; after a restart both start on Picker. It is not saved.

### Current and old

4. Given the Color row, then the single 28 px swatch is replaced by one 56 x 28 px pair: left
   "old", right "current", visible in all three tabs, one pair per colour. The eyedropper moves 28 px right
   and the hex field is 28 px narrower (152 px); the row height, the hex field's right edge and all
   other rows stay. "Current" shows the live colour at its alpha
   over a checkerboard (a diagonal hatch for a mixed colour) and is display only.
5. Given a selection, then "old" holds each selected object's colour (RGBA) as it was when the
   selection last changed to a different set of objects; with objects of different colours it
   shows the hatch. Edits made in this block, undo, redo and edits elsewhere do not change
   "old". Before any change both halves are equal. **(Proposal, deviates from the sketch):**
   switching or entering a tab does not capture a new "old".
6. Given "old" differs from the current colour of at least one selected object, then the left
   half is a button (Tab order in the row: old, eyedropper, hex field), named "Restore old
   stroke color" / "Restore old fill color" with the tooltip "Restore #RRGGBBAA" ("Restore
   original colors" when mixed). A press writes to every selected object its own old colour in
   one commit and one undo step; Paint on/off is not touched. When nothing differs the button is
   inert (`aria-disabled`, no commit, no undo step).

### History

7. Given a commit of the stroke or fill colour of the selection from any route in this block (a
   picker release or key-up, the hex field, the eyedropper, a history click, a palette click,
   the "old" button), then exactly one entry is recorded: the resulting RGB with the alpha the
   selected objects share, or alpha FF (100%) when they differ. A drag records one entry on
   release, never per frame; an Escape-reverted drag, a commit that changes nothing, and an
   Opacity-field edit record nothing.
8. Given the history, then it holds at most 24 entries, newest first. An entry equal to an
   existing one in all four bytes moves that entry to the front instead of adding a second. The
   25th distinct entry drops the oldest.
9. Given the History tab, then the entries are a grid, 10 cells per row, each cell a 24 x 24 px hit
   area with a 20 px swatch (grid 240 px wide at x 2 to 242 of the 244 px column), so 24 entries need 3 rows of 72 px, inside the 224 px
   area (R5: the tab holds two such lists, criterion 61). Each cell has a tooltip and accessible name with the 8-digit hex ("#2F6FEEFF"). The grid
   is one Tab stop (roving tabindex), arrow keys move in two dimensions, Enter and Space apply. An
   empty history shows the muted 12 px line "No colors yet." and no cells.
10. Given a click (or Enter) on an entry of History, then its RGBA is applied to the selection
    in one commit and one undo step, alpha included; for the stroke on an off stroke this turns
    the stroke on, for the fill it never turns a fill on (as `0017` criteria 9, 15, 24). The entry
    moves to the front (criterion 8). Undo takes the colour back and does not remove the entry.
    The eyedropper keeps working with the tab open.
11. Given the history, then it is one list per app: shared by Stroke and Fill, shared across all
    projects, not stored in the project file (no `format_version` change), not synced, not
    undoable. After closing and starting the app the list is the same, in the same order.

### Palettes

12. Given a fresh install, then one built-in palette "Basic" exists with 20 opaque entries in this
    order **(Proposal)**: #000000, #444444, #888888, #CCCCCC, #FFFFFF, #D32F2F, #F57C00, #FBC02D,
    #AFB42B, #388E3C, #00897B, #00ACC1, #1E88E5, #3949AB, #8E24AA, #D81B60, #6D4C41, #A1887F,
    #FF8A80, #82B1FF. It cannot be renamed, edited or deleted: the Add, Remove, Rename and Delete
    buttons are shown and greyed (`aria-disabled`, the cause as the second tooltip line, "Basic is
    built in"), and drag and Alt+arrows do nothing. It shows a lock glyph. "Copy palette" creates
    "<name> copy" (or "<name> copy 2", ...) with the same entries and makes it active. Copy works on
    any palette, not only "Basic" (Frage 11).
13. Given the Palette tab, then the active palette is chosen with a palette button (name, a glyph for
    a provided, project or conflict palette) that opens a list of the palettes in place of the rows
    below it, never as a popup, popover or dropdown (changed by the rescope; slices 1 and 2 built a
    strip of at most 3 names). The list shows all palettes (limit 100, criterion 49), scrolls inside
    itself, is operable by pointer and keys, and closes on a pick or Escape; a name wider than the
    button is cut with "..." and shown whole as a tooltip. "New palette" and "Copy palette" are greyed
    (`aria-disabled`) at the limit with a two-line tooltip: the button's name, then "Delete a palette
    first". If more palettes are on disk than the limit (a synced folder), the first 100 by creation
    show and New and Copy are greyed the same way. The active palette is the same for Stroke and Fill
    and is kept across restarts.
14. Given a palette grid, then it uses the History cell metrics (criterion 9), at most 512 entries in a
    user palette (changed by the rescope; was 20), shown in a viewport of 5 rows (50 entries) that
    scrolls inside itself, so palette button, grid and buttons fit in the 224 px area without the
    block growing (criteria 2, 51). A click or Enter on an entry applies its RGBA as in criterion 10
    and enters the history (criterion 7). The tooltip and accessible name is the 8-digit hex,
    preceded by the entry's name when it has one (criterion 47). A palette with no entries shows the
    muted line "No colors in this palette." and no cells.
15. Given "New palette", then an empty user palette named "Palette 1" (smallest free number) is
    created, selected and in rename mode. Rename: Enter commits, Escape cancels; the name is
    trimmed, 1 to 32 characters, and unique ignoring case, otherwise the field stays open with an
    inline message and nothing changes. Rename and delete are not offered for "Basic".
16. Given a user palette, "Delete palette" needs a second press: the first arms the button (armed look; name and tooltip "Press
    again to delete Workshop" for a palette named Workshop), the second within 4 s deletes, else it
    disarms; a confirmed delete removes the record, and if it was
    the active palette "Basic" becomes active. Deleting does not touch any object's colour.
17. Given a user palette and a Solid colour that is not mixed, "Add current color" appends the
    current RGBA as the last entry. It is inert (`aria-disabled`, with a tooltip saying why) for
    a mixed selection, a palette that is read-only, a full palette (512) and a colour already in the palette (equal RGBA
    and the same maker and code: two threads of one sRGB colour may both be in a thread palette).
18. Given an entry of a user palette, then "Remove entry" (a button, and the Delete key on the
    focused cell) arms on the first press ("Press again to remove #2F6FEEFF", disarms after 4 s) and
    removes on the second, because Ctrl+Z cannot take a removal back (criterion 19). Entries are reordered by drag within the grid (one drop = one move)
    and by Alt+Left / Alt+Right (one place) and Alt+Up / Alt+Down (one row, 10 places) on the
    focused cell, clamped at the ends; focus follows the moved entry. "Basic" shows the remove and
    reorder controls greyed (criterion 12).
19. Given any palette edit (criteria 15 to 18), then it is applied at once, stored at once, is not
    an undo step of the document, and does not mark the project dirty (`R-SYS-010`).

### Storage, offline, robustness

20. Given palettes (names, entries, order, the active palette) and the history, then after closing
    and starting the app they are as before. Desktop: files in the app's config or data directory;
    browser build: `localStorage` (record and file names are the architect's, as ADR 0038 did for
    machine profiles). Test: edit, restart, compare.
21. Given a stored palette record that is damaged or written by a newer version, then it is skipped
    for this run and left byte-for-byte untouched on disk, the other palettes load, and the Palette
    tab shows a visible alert mark (`CircleAlert`) with the count (1 or 2), and the full sentence "1
    palette could not be read." ("2 palettes could not be read.") as its tooltip and as screen-reader
    text; damaged and newer records do not count toward the cap of criterion 13. A damaged history file loads as an
    empty history and is replaced by the next recorded entry. A history or palette-choice file
    written by a newer build is never overwritten: the history then lives in memory for that run
    (ADR 54aq decisions 7 and 8).
22. Given no network connection, then criteria 1 to 21 work unchanged and the colour block makes no
    network request (`R-SYS-002`, `R-SYS-007`: nothing leaves the machine).
23. Given a selection of objects with different colours, then Picker shows no thumb (`0017`
    criterion 21), "current" shows the hatch, History and Palette clicks still apply to all
    selected objects, and "Add current color" is inert (criterion 17).

### Slice 2 (L1): GIMP `.gpl` import and export (Proposal, slice 2 of 0022, same PR)

The stored format stays our own record (Frage 5 A); `.gpl` is only a file format at the edge. The
file is chosen or named in the operating system's own file dialog (desktop) or the browser's file
input and download (browser build); a dialog is not a layer of the panel and does not break the
panel rule. How the `.gpl` format reads, as GIMP writes it and Inkscape and Ink/Stitch read and
write it (all three use the same plain text file): the first line is `GIMP Palette`; then optional
`Name: <name>` and `Columns: <n>` lines and `#` comment lines; then one colour per line, three
decimal integers 0 to 255 for red, green and blue separated by spaces or tabs, then an optional
name to the end of the line. There is no alpha, no thread maker and no code. Real files vary:
CRLF line endings, a UTF-8 byte order mark, blank lines, names with spaces, a palette without a
`Name:` line (Inkscape then uses the file name), `#` lines in the middle, and (Ink/Stitch thread
charts) hundreds of entries. Inkscape's swatch dialog shows the whole palette, scrolled; it has no
size cap, which is why caps need an explicit rule here.

#### Import

24. Given the Palette tab, then it has an **Import palette…** button next to the other palette
    actions (placement and look: ux-engineer, in the palette row of the Palette tab, nothing else moves). It is
    present in every palette and greyed in place (`aria-disabled`, two-line tooltip, the cause
    "Delete a palette first") at the palette limit (criterion 49), as New palette.
    A press opens the file dialog filtered to `.gpl` (all files also selectable); cancelling does
    nothing and says nothing.
25. Given a chosen file, then it is read as UTF-8 (invalid bytes replaced), a leading byte order
    mark and CRLF line endings are accepted, and the first line, trimmed of trailing blanks, must be
    `GIMP Palette`. Any other first line, an empty file, or a file over 256 KiB is refused with one
    line "Not a GIMP palette." (or "File is too large.") and nothing is created or changed. A chosen file
    that cannot be read at all (removed meanwhile, no permission, a read error) is refused with "Not
    read: <cause>." (the system's reason in lower case, for example "Not read: permission denied.")
    and nothing is created or changed.
26. Given a valid file, then a new user palette is created, becomes the active palette in both colour
    blocks, is stored at once, is not an undo step and does not mark the project dirty
    (criterion 19), and a success with nothing skipped shows no notice.
27. Given the header, then the palette name is the `Name:` value, else the file name without its
    extension, trimmed, cut to 32 characters, and made unique ignoring case by appending " 2", " 3",
    ... (cut so that the result stays within 32 characters). `Columns:` is read and ignored. `Name:` and `Columns:` count as header lines only before the first
    colour line; after it each is an unreadable line (criterion 28). An empty result after trimming
    falls back to "Palette N" as New palette does (criterion 15). A `#` line and blank lines anywhere
    are ignored.
28. Given a colour line, then three integers 0 to 255 separated by one or more spaces or tabs make
    an opaque entry (alpha FF) in file order; everything after them (the colour's name) is read and
    dropped in this slice (Frage 14), and counted. A line whose first three fields are not three
    integers 0 to 255 (a fourth number is read as part of the name, a value above 255, a negative
    value, text) is skipped and counted as "unreadable line". An alpha value is never inferred.
29. Given an entry whose colour is equal to an earlier usable entry of the file, then it is skipped and
    counted as "duplicate" (equal RGBA and the same maker and code; a palette never holds the same entry twice, criterion 17), also when it lies
    past the 512th entry. Each colour line is counted once, in this order: unreadable, duplicate,
    beyond 512.
30. Given more than 512 usable entries (the cap of criterion 14), then only the first 512 in file order
    are kept and the rest are counted as "beyond 512" (Frage 13), never split over several palettes
    and never partly refused.
31. Given a file with no usable colour at all, then no palette is created and the one line "No
    colors found in the file." is shown. Given a file with usable colours but some skipped, then the
    palette is created and a report is shown in the block's notice slot (an Action notice 4 px under the
    tab content area of the Stroke or Fill block whose button was pressed; not an inline line, not in
    both blocks) with the count per cause that applies, in this order: "{n} unreadable", "{n}
    duplicates" ("1 duplicate"), "{n} beyond 512", "{n} names cut", joined by ", " (for example
    "2 duplicates, 14 beyond 512"); "Names not kept." is gone (names are kept, criterion 48). The notice clears on the next action (a press anywhere, a key, a selection or tool
    change), when the Palette tab is left, or when another palette is chosen; a new notice replaces
    it; no popup, no counter, no sound. The accessible text is the full sentence per cause (U16).
32. Given a file that was exported by criterion 34, then importing it yields a palette with the same
    colours in the same order (alpha FF), whatever the name.
33. Given no network connection, then import and export work unchanged and make no network request
    (`R-SYS-002`, `R-SYS-007`). The browser build reads the file only in the page; nothing is
    uploaded.

#### Export

34. Given a palette (a user palette or "Basic") with at least one entry, then an **Export palette…**
    button writes it as a `.gpl`: line 1 `GIMP Palette`, line 2 `Name: <palette name>`, line 3
    `Columns: 10`, line 4 `#`, then one line per entry in palette order, in GIMP's own layout:
    red, green and blue right-aligned in width 3, separated by one space, then a tab, then the
    entry's name. Line endings are LF, the encoding UTF-8 without byte order mark. An entry with no
    name (every user entry, slice 1) is named by its 6-digit hex without `#` ("2F6FEE"); "Basic"
    entries keep their names ("Red 700"). The dialog proposes "<palette name>.gpl" with the
    characters `/ \ : * ? " < > |` and control characters replaced by `_`.
35. Given an entry with an alpha below FF, then the file holds its RGB only, and the notice (the slot
    of criterion 31, same clearing) says "{n} colors exported without opacity" (Frage 15); an entry is never exported with its alpha
    merged into the colour. A palette with all alpha FF shows no notice. (Replaced by criteria 54 and
    55 of the rescope.)
36. Given an empty palette, then Export palette is greyed with the cause "The palette is empty";
    present in every palette, as the other buttons.
37. Given a failed write (disk full, a folder without permission), then nothing is left half
    written, the palette is unchanged, and an Action notice "Not saved: <cause>." is shown as for
    a refused storage write (U10); a cancelled dialog does nothing and says nothing. In the browser
    build the file is handed to the browser's download; nothing more is shown on success.
38. Given the written file, then GIMP, Inkscape and Ink/Stitch accept it unchanged (checked with a
    reader that follows the rules above, not with the programs themselves; the programs are a
    manual check at the demo).

#### Files and tests

39. Every importer and exporter has golden-file tests in `tests/fixtures/` (CLAUDE.md section 5):
    at least a GIMP-written file, an Inkscape palette with a `Name:` line and `#` comments, an
    Ink/Stitch-style chart with more than 20 entries and duplicates, a CRLF file with a byte order
    mark, a file without `Name:`, a file whose first line is wrong, a file with value 256 and with
    a fourth number, and an empty file; the export of a palette with 20 entries and one with alpha
    below FF is compared byte for byte.
40. Given the codec (`read_gpl(bytes, file_name)` with the 256 KiB limit and lossy UTF-8 decoding,
    `read_gpl_text(text, file_name)`, `write_gpl(name, entries)`), then it is bytes or text in and text
    out in a `*-core` crate with no I/O, a control character in a palette name becomes a space in the
    `Name:` line, runs
    without a new dependency (a hand-written reader of about 100 lines), and has a property test:
    for any palette of 1 to 20 entries (criterion 31 refuses a palette without a colour), export then import returns the same colours in the same
    order (criterion 32).

## Rescope of 2026-12-09

The customer answered Frage 1 to 15 with a larger scope. Answers, then what they change, then the
criteria of the new slices.

### Customer answers

| Frage | Answer | Effect |
|---|---|---|
| 1 | C | `.gpl` belongs to the first slice (built as slice 2). |
| 2 | B and C | Palettes sync from the start (library kind, ADR 0004/0105 route) and a project carries a copy of the palettes it uses (document-model change). R6, R7. |
| 3 | C | Colour history per app and per project. R5. |
| 4 | B | No built-in "Basic" palette. Extensions can install palettes (compiled-in contract, ADR 0034/0080); the embroidery extension provides thread palettes; rights are checked one by one, default ship none. R1, R8. |
| 5 | B | `.gpl` itself is the stored palette format. R1, with the conflicts below (Frage 16). |
| 6 | B | An object applied from a palette entry keeps a link (maker, code). R9. |
| 7 | B | ICC profiles for CMYK and print-then-cut. R10 (entry and conversion; the print-then-cut output is its own story). |
| 8 | A | Eyedropper only the drawing, plus "pick into the palette". R4. |
| 9 | A | No manufacturing role on an entry. |
| 10 | B | Moved up; embroidery is already roughly in. Priority Should. |
| 11 | A | "Copy palette" works on any palette. |
| 12 | A | Empty-state lines name the state. |
| 13 | A and L6 | More than the cap keeps the first N and reports; bigger palettes, more than 3 palettes, names and tooltips are built before the PR. R2. |
| 14 | B | Entry names are kept (record, `.gpl`, tooltip, export). R2. |
| 15 | A and C | Export RGB, flatten translucent entries onto white, report how many. R3 (reading of "A+C" is a Proposal). |

### Known conflicts, stated here and not hidden

1. **Frage 5 B against the content of an entry.** `.gpl` has red, green, blue and a name. An entry
   also needs opacity (slices 1, 2), a thread maker and code (Frage 6 B, 4 B) and the project
   copy needs the palette's identity. Frage 16 asks how to carry them.
2. **Frage 4 B removes accepted built behaviour:** criteria 12 (the 20-colour "Basic", its lock,
   Copy from it), 13 (a chooser that starts with "Basic"), 14 ("Basic" names in tooltips), 16
   ("Basic" becomes active after a delete) and 36 (Export of "Basic") rest on it. The customer
   decided; no palette exists on a fresh install until the maker or an extension creates one.
3. **Frage 15 A and C against criteria 34 and 35:** "RGB only and say how many lost their
   opacity" becomes "flattened onto white and say how many".
4. **Frage 3 C and 2 C against criterion 11 and ADR 54aq:** history was "not in the project file,
   no `format_version` change, not synced"; palettes were "local, no sync"; the document model
   stored "nothing new". All three reverse. R5, R6, R7, R9 each change the project file.
5. **Frage 13 and L6 against the caps of criteria 13, 14, 17, 24, 30, 31:** 3 palettes and 20
   entries become the limits of Frage 19; the "beyond 20" report becomes "beyond {limit}".
6. **Frage 14 B against criterion 28, 31, 34 and ADR 54aq decision 19:** names were read and
   dropped, "Names not kept." was a notice, and the record had no name field.
7. **R10 against criterion 2 (116 px):** the model fields need a taller Picker tab, and criterion 2
   wants every tab the same height, so the block grows from 116 to 224 px in every tab (UX note U21;
   the whole panel 772 to 988 px). It is a visible change of the panel the customer accepted in
   `0017`: Frage 23.

### Accepted criteria that change

| Criterion | Change | Slice |
|---|---|---|
| 2 | The tab content area is 224 px (was 116) in every tab; the panel grows from 772 to 988 px (Frage 23) | R2, R10 |
| 9 | The History tab shows two lists inside the 224 px, project on top (3 rows of 72 px each) | R5 |
| 11 | History is also per project, stored in the project file, travels with it | R5 |
| 12 | Removed: no built-in palette, no lock for "Basic"; read-only provided palettes come with R8 | R1, R8 |
| 13 | The strip of palette names becomes a palette button with an in-place list; limit 100 (Frage 19); the chooser starts empty | R1, R2 |
| 14 | Cap of 20 entries replaced by 512; the grid scrolls inside its 5-row viewport; the empty state exists with no palette at all; entry names in tooltips | R1, R2 |
| 15 | "Palette N" rule unchanged; New is the first action on a fresh install | R1 |
| 17, 29 | Equal entries are equal in RGBA and maker and code (a thread chart may hold two threads of one sRGB colour) | R1 |
| 16 | After a delete the next palette (or none) is active, not "Basic" | R1 |
| 17 | "The palette is full" at the new limit | R2 |
| 19, 20, 21 | Palette edits and storage now go through the `.gpl` store and sync; the unreadable rule covers store files | R1, R6 |
| 24 | Import greyed at the new palette limit; "Delete a palette first" stays | R2 |
| 26 to 31 | Cap 20 becomes the limit; "{n} beyond 20" becomes "{n} beyond {limit}"; names are kept, "Names not kept." disappears | R2 |
| 28 | Names are read and kept | R2 |
| 34 | An unnamed entry is still named by its hex; "Basic" names disappear; named entries export their name; Frage 16 decides the extra lines | R1, R2 |
| 35 | Replaced by flattening onto white and "{n} colors flattened onto white" | R3 |
| 36 | Export of an empty palette stays greyed; no "Basic" | R1 |
| 38 to 40 | Fixtures and the codec follow the store format and the names | R1, R2 |
| 22, 33 | "No network request" stays for the colour block; sync (R6) is the library's own, switchable | R6 |

Criteria 1 to 10, 18, 23, 25, 32 and 37 stand unchanged (the 10 and 18 gain thread links and
names through the slices below).

### R1: no built-in palette, `.gpl` as the stored format (Frage 4 B, 5 B, 16)

41. Given a fresh install, then no palette exists: the Palette tab shows, in place of the palette button, the
muted line "No palettes yet." (a line that names the state, Frage 12 A), **New palette** and
**Import palette…** acting, and Add current color, Remove color, Copy, Rename, Delete and Export
greyed with the cause "No palette". Nothing creates a palette on its own (the ux-engineer
places the line).
42. Given the app code, then no palette is compiled in as a user palette; the only palettes that
exist without the maker's action are those an extension provides (R8).
43. Given a user palette, then its stored form is the `.gpl` text of the codec of criteria 38 to 40
(one file per palette in the data directory; the browser build keeps the same text in
`localStorage`); a palette written by Curvyo opens in GIMP and Inkscape with the same colours and
names (manual check at the demo). What `.gpl` cannot hold (opacity, thread maker and code, the
palette's identity, the link of R9) is carried as set by Frage 16; with the default A as `# curvyo:`
comment lines that GIMP and Inkscape ignore.
44. Given any palette within the limits, then writing it and reading it back gives the same name,
the same entries in the same order with the same RGBA, names, makers and codes (round-trip
property test over generated palettes); reading, rewriting and reading again is stable (no drift).
45. Given a store file that is not a valid `.gpl`, or has a `# curvyo:` version newer than this
build, then it is skipped for this run, left byte-for-byte untouched, counted in the unreadable
mark (criterion 21), and never rewritten.
46. Given the palette records of the built slices (format 1 records and the active-palette choice
of ADR 54aq), then on the first start of the new build each becomes a store file with the same name,
entries, order and alpha, the old files are left untouched, and an active palette that was "Basic"
becomes "none active". A fixture of format 1 records is the test.

### R2: names, more palettes, bigger palettes (Frage 13 A, 14 B, 19)

47. Given a palette entry, then it may have a name of 1 to 40 characters (trimmed; none by
default). Setting and clearing it is an inline edit in the Palette tab (F2 on the focused cell;
placement by the ux-engineer). The name is the first line of the cell's tooltip and part of its
accessible name ("Red 700, #D32F2FFF"); an unnamed entry shows the hex only.
48. Given a name, then it is stored in the palette, written into the `.gpl` name column on export
and read from that column on import (a colour line with a name keeps it, cut to 40 characters;
the report counts "{n} names cut"); the unnamed entry exports its 6-digit hex as before.
49. Given the limits of Frage 19 (default: at most 100 user palettes of at most 512 entries each; a
provided palette up to 1024 entries, a project copy up to 1024 entries; a store file, a library
entry and an imported file at most 256 KiB, a project copy at most 512 KiB, ADR 1v1w decision 2),
then Add current color, New palette, Copy palette and Import palette… are greyed with "The palette
is full" or "Delete a palette first" exactly at the limit, and not before.
50. Given more palettes than fit a row, then every palette is reachable by pointer and keyboard and the
active one is visible, in the palette button's in-place list (criterion 13), without a popup, popover
or dropdown (panel rule). The list groups My palettes, In this project and one group per extension,
with a caption only when a second group exists. Switching tabs never moves anything below the block
(criterion 2: 224 px).
51. Given a palette of more than 50 entries (5 rows), then the grid scrolls inside its viewport (no
block growth, no inner scroll elsewhere), every entry is reachable by pointer and by the grid's keys
(Page Up and Page Down move one view), reorder (drag, Alt+arrows, ten places per row) and remove work
over the whole list, and the roving position stays on one entry.
52. Given an import with more usable entries than the entry limit, then the first {limit} in file
order are kept, the rest are counted "{n} beyond {limit}" in the notice of criterion 31, and the
palette is created (Frage 13 A).
53. Given a store of 100 palettes of 512 entries, then opening the Palette tab shows the active
palette in one frame and the whole store loads at start in 200 ms of thread CPU time on the
reference machine (**Proposal**; the architect confirms the budget, ADR 54aq note 6 said no
timing test).

### R3: export flattens onto white (Frage 15 A and C)

54. Given an entry with alpha a below 255, then the exported colour columns hold, per channel c,
round((c x a + 255 x (255 - a)) / 255), clamped 0 to 255: a = 0 gives 255 255 255, a = 255 is
unchanged. Example: #2F6FEE at alpha 80 (0x50) exports as 190 210 250.
55. Given an export in which n entries were flattened, then the notice of criterion 31 (same
slot, same clearing) says "{n} colors flattened onto white" ("1 color flattened onto white"), and
nothing is said when all entries are opaque. With Frage 16 A the file also carries each real
RGBA in its `# curvyo:` lines, so importing it into Curvyo restores the opacity exactly; the line
is honoured only when its flattened colour equals the colour line, so a file recoloured in another
program imports opaque (ADR 1v1w). Any other program reads the flattened colour. An import of a
plain `.gpl` is opaque.

### R4: eyedropper into the palette (Frage 8 A)

56. Given the Palette tab with a palette that is not full, then a button **Pick color into
palette** (eyedropper glyph, in the control row, greyed with the cause when full or when no
palette exists) starts picking as in `0017` criteria 22 and 23 (cursor, hover preview, no
selection or edit by a press).
57. Given picking into the palette, when the maker clicks a point, then the colour of the topmost
painted stroke or fill under the point (rules of `0017` criterion 24), complete with its alpha, is
appended to the active palette and picking ends. It does not change the selection, the object,
the history or the undo stack. A colour already in the palette adds nothing and shows the notice
"Already in the palette". Escape ends picking and changes nothing.
58. Given the pick, then the entry is stored at once (criterion 19) and nothing outside the drawing
is picked (no screen-wide pick; Frage 8 A).

### R5: colour history per project (Frage 3 C, 17)

59. Given a commit that records a history entry (criterion 7), then the entry is recorded twice:
in the app history of criteria 7 to 11 and in the history of the project in use.
60. Given the project history, then it holds at most 24 entries, newest first, with the dedupe of
criterion 8, is saved in the project file and travels with it (document-model change and
`format_version` bump, the architect's ADR), is not synced as a library, and is not undoable.
61. Given the History tab, then both lists are shown at once, the project's on top and the app's below,
each with its caption ("This project", "All projects"), inline and with no switch between them
(24 entries are 3 rows each, both fit in 224 px); Frage 17 decides only which list is on top (default:
the project's). A click on an entry of either list applies it as criterion 10 and records it in both.
62. Given a project saved by an older build (no project history), then it opens with an empty
project history and no message; given a project file with a newer history version, the rules of
the format apply (opens read-only or is refused as every newer file).
63. Given apply, save, close, open, then the project history is as saved, in order; the app history
is unchanged by opening a project.

### R6: palettes sync (Frage 2 B)

64. Given the sync of the maker's own computers is on (the same switch and rules as the other
per-user libraries, ADR 0062 and 0105), then a user palette created, edited, reordered or
deleted on one computer is on the other after the library syncs, with the same id, name,
entries, names and order. The active palette stays machine-local.
65. Given two computers that edited the same palette while apart, then no colour is lost: the
merge rule of ADR 0062 keeps one version as the palette and the other as a visible palette
beside it (a "conflict" copy named "<name> (conflict)", the name cut so the whole stays within 32
characters and made unique, ADR 09q8); no question is asked.
66. Given the sync is off or there is no network, then every palette function works (R-SYS-002)
and nothing leaves the machine (R-SYS-007); content that does sync is end-to-end encrypted
(R-COLLAB-006).
67. Given a delete on one computer, then the palette is gone on the other after sync, unless it was
edited there after the delete (the rule of ADR 0062); palettes provided by extensions (R8) and
project-copy palettes (R7) are never synced as library entries.

### R7: project copy of the palettes the project uses (Frage 2 C, 18)

68. Given Frage 18 A, then a palette is "used by a project" once a colour of one of its entries was
applied to an object of that project from the Palette tab, or an object carries a thread link
(R9) into it. Palettes not used are never written into the project.
69. Given a project that uses palettes, then the project file holds, per used palette, a snapshot:
id, name, entries (RGBA, names, maker, code), up to 1024 entries and 512 KiB per copy and at most 200 copies
(ADR pbzb, 1v1w); saving refreshes
the snapshot from the library's current version of that palette when it exists (document-model
change and `format_version` bump, the architect's ADR).
70. Given a project opened on a computer that lacks a used palette, then the palette is in the
chooser, marked "in this project", usable for applying colours but read-only (no rename, delete, edit or
reorder; Copy, Export and applying work) until the maker presses **Add to my palettes**, which copies
it into the library with its id (the library then syncs it, R6). Without that action it is not
written to the library.
71. Given the library has a palette with the same id, then the library version shows; the project
snapshot stays as the fallback and is not shown twice. Removing a palette from the library does
not change any project.
72. Given the project file sent to someone, then it carries only the palettes it uses, with the
entries they hold, and says so in the Review notes of the format (privacy: nothing else of the
library leaves, R-SYS-007).

### R8: palettes provided by extensions (Frage 4 B, 21)

73. Given an enabled extension that provides palettes (the contract of ADR 0034/0080 gets a
palette part; the architect's ADR), then each provided palette (id, name, maker, entries with RGBA,
name, code) is in the chooser after the user palettes, marked with a lock glyph and the
extension's name as the second tooltip line, read-only: Add, Remove, Rename, Delete, Pick into
palette and reorder are greyed or inert with the cause "Provided by <extension>".
74. Given a provided palette, then "Copy palette" works (Frage 11 A) and makes a user palette with
the same entries, names, makers and codes, keeping the first 512 entries of one that has more and
reporting "{n} beyond 512" (the limit of a user palette, ADR 1v1w decision 2); Export palette… and
applying work; the provided palette itself is not stored in the library, not synced and not counted
toward the limits of Frage 19; it may hold up to 1024 entries.
75. Given the extension is disabled (`extensions.toml`), then its palettes are not in the chooser,
objects with thread links (R9) keep colours and links, and a project that used its palettes still
shows them from the project copy (R7).
76. Given the rights of thread charts (Frage 21 default: none shipped), then the app ships no maker's
chart until its licence is checked for that maker and recorded in the PR; the contract is tested
with a palette defined in the test only.

### R9: thread identity (Frage 6 B, 22)

77. Given a palette entry with a maker and a code, then applying it (click, Enter) to the stroke or
the fill of the selection writes the colour and a link (maker, code, name) on that paint of each
selected object in the same commit and the same undo step (document-model change and
`format_version` bump, the architect's ADR); the link is per paint, not per object.
78. Given an object with a link, then the link survives every edit that leaves that paint's RGB as
it is: move, resize, rotate, other paints, width, and the Opacity field (threads have no alpha).
Undo and redo take the link with the colour.
79. Given any other change of that paint's RGB (picker, hex field, eyedropper, history, an entry
without link, the "old" button of the colour before the link) then the link is dropped in the
same commit (Frage 22 A); the "old" button restores the colour with the link it had.
80. Given duplicate, copy and paste and a clone, then the link goes with the colour.
81. Given a document, then a function returns the threads it uses: per distinct (maker, code) the
name and the number of objects and, for colours without a link, the RGB; the embroidery job
(R-MFG-EMB-001 to 003) lists them in its thread list and the job summary says which colours have
no thread. The presentation is the embroidery story's; the function and its test are this story's.
82. Given SVG export and import, then the link survives a Curvyo round trip in attributes of the
Curvyo namespace and a plain SVG shows the colour only (R-SYS-006). A link whose palette is gone
keeps its stored maker, code and name.

### R10: HSL, HSV, CMYK and ICC (Frage 7 B, 20)

83. Given the Picker tab, then a Choice strip of models (RGB, HSL, HSV, CMYK; one shown at a time,
chosen per session) shows the value fields of the chosen model under the hue slider: label left,
value right, drag or type, no steppers and no reset icon (a colour channel has no default; the old
button is the colour's reset), as the value fields of `0017` criteria 34 to 48; the strip and the
fields need the 224 px of criterion 2 (Frage 23).
84. Given the fields, then ranges are H 0 to 360, S, L, V 0 to 100 (HSL, HSV) and C, M, Y, K 0 to
100 percent, shown rounded to whole numbers; a typed value commits on Enter or Tab as one
commit and one undo step and keeps each object's alpha (as the picker); a drag commits once on
release; a value left at what it was commits nothing. The fields show whole numbers, so reading a
field back is not an exact round trip (criterion 88 states what is held).
85. Given a grey or black colour, then the hue and saturation fields keep their last values (the
hue does not jump, `0017` criterion 20). Converting RGB to a model and back leaves every 8-bit
RGB unchanged for HSL and HSV in a test over all 16.7 million colours sampled at every 17th
value per channel.
86. Given no profile loaded, then CMYK is the plain formula, the text "No profile" is visible beside
the fields, and the field group's accessible name is "CMYK (no profile)" (screen readers only).
87. Given **Load CMYK profile…** (OS file dialog, `.icc` and `.icm`), a valid CMYK output profile of
at most 8 MiB, then CMYK values convert to and from sRGB through that profile (relative
colorimetric, without black point compensation, ADR p9z7 decision 3), the profile's name is shown,
and the choice is kept per app. A file that is not a CMYK profile, is damaged or too large is
refused with "Not a CMYK profile." / "File is too large." and nothing changes. **Forget profile**
returns to the plain formula (an app setting; no undo; greyed with "No profile loaded" when none).
Colours outside the profile's gamut are clipped to the nearest in-gamut colour; no mark.
88. Given a CMYK profile loaded, then for colours printed with each ink at 0, 25, 50 or 75 % (total ink at most 300 %), sRGB to CMYK to sRGB returns each 8-bit channel within 3 of the start; a colour with an ink at 100 % lies on the gamut edge and only has to come back in gamut. Tested on the reference profile of ADR p9z7 decision 6; the PR records the largest deviation seen with a real FOGRA39 loaded by hand. The 3 covers the exact CMYK value of a colour, not the whole-percent values the fields show: typing or reading back a value rounded to a whole percent is not held to it.
89. Given everything above, then objects keep storing sRGB RGBA only; no CMYK value or profile is
written to the project in this story (the print-then-cut output with ICC is the cutting-plotter
story, `R-MFG-CUT-002`), nothing is bundled (Frage 20 default), nothing goes over the network.

## Open questions (customer)

Defaults apply when unanswered; none blocks. Frage 1 to 15 are answered (table above); Frage 16 to 23 are open. `<n>` counts in
this session, `<id>` is the name in the repo.

**Frage 16 [n5xp] (0022): How the stored `.gpl` carries what `.gpl` cannot hold.** Frage 5 B makes
`.gpl` the stored palette format. `.gpl` has no opacity, no thread maker or code, no palette
identity (needed for sync and the project copy) and no thread link. *A (recommended, default):*
`.gpl` stays the stored format for colours and names; the rest goes into `# curvyo:` comment lines
that GIMP and Inkscape ignore (alpha per entry, maker, code, palette id, version). Everything
works as the customer asked; other programs see the colours and names. *B:* plain `.gpl` only:
every entry opaque, maker and code written into the name ("Madeira 1147 Cardinal"), no opacity
in palettes; simplest, loses opacity and makes the thread link depend on parsing a name. *C:* back
to our own record (Frage 5 A) with `.gpl` only for import and export; cleanest model, but not
what the customer answered. Default A.

**Frage 17 [2hgb] (0022): Which history list is on top.** Both lists are shown at once in the History
tab (24 entries are 3 rows each, both fit). *A (recommended, default):* the project's list on top
(what I used in this project), the app's below. *B:* the app's list on top. *C:* one list at a time
with a two-cell switch "This project | All projects" (the fallback of UX note U27, if "Tabs, not
stacked rows" is read as one list per tab). Default A.

**Frage 23 [q51d] (0022): Colour block height.** The model fields of R10 and 512-entry palettes need
more room than the 116 px of `0017`'s block plus tabs. *A (recommended, default):* the tab
content area is 224 px in every tab (Picker, Palette, History), so tabs never move anything below;
the whole panel grows from 772 to 988 px (Stroke and Fill each 108 px taller). *B:* keep 116 px and
scroll the model fields inside the Picker tab (the Picker area then scrolls, the other tabs stay
short). *C:* 224 px only while a model other than RGB is shown (the block then jumps in height).
Default A.

**Frage 18 [00d9] (0022): What "the palettes a project uses" means (project copy).** *A
(recommended, default):* a palette is copied into the project when a colour of one of its
entries is applied to an object of that project (or an object carries a thread link into it).
*B:* every user palette, always (simplest, but a shared project carries the maker's whole
library). *C:* only palettes the maker adds to the project by hand. Default A.

**Frage 19 [2c4b] (0022): Limits.** Palettes and entries per palette once the caps of 3 and 20
go. *A (recommended, default):* 100 palettes of at most 512 entries (a maker's thread chart has
about 200 to 400 colours; a record stays under 32 KiB). *B:* 30 palettes of 256 entries. *C:* no
limit (a file the size of the disk can then slow the app). Default A.

**Frage 20 [g9p3] (0022): Where the CMYK profile comes from.** *A:* bundle one freely
redistributable profile (needs a licence check, as for thread charts). *B (recommended, default):*
the maker loads their own `.icc`/`.icm`; nothing is bundled and CMYK without a profile is the plain
formula. *C:* both, with a bundled default. Default B (nothing to clear first).

**Frage 21 [f6mp] (0022): Which thread palettes the embroidery extension ships.** Ink/Stitch
ships fixed palettes per maker; the rights differ per maker. *A (recommended, default):* none
until each maker's licence is checked and recorded; the maker imports the maker's own `.gpl`
meanwhile. *B:* those whose licence is already clear. Default A.

**Frage 22 [57md] (0022): The thread link when the colour is edited.** *A (recommended,
default):* any change of that paint's RGB by another route drops the link, so the job never lists
a thread whose colour the object no longer shows. *B:* keep the link and mark the object as
"edited colour" in the job list. Default A.

### Questions answered or not needed any more

Frage 1 to 15 (see "Customer answers"). Frage 9 (no roles on entries) and Frage 8 B (screen-wide
picking) stay out of scope.

## Out of scope

- Palette bar on the canvas, and any popup, popover or dropdown.
- Adobe `.ase`, `.aco`, `.hex` palettes; importing several files at once, merging a file into an
  existing palette, drag and drop of a file from the file manager.
- Manufacturing roles on palette entries (Frage 9 A).
- Screen-wide eyedropper (Frage 8 A).
- Matching a colour to the nearest thread at job time, the presentation of the thread list in the
  job, and the embroidery file output: the embroidery stories (R9 delivers the link and the
  function that lists the threads).
- Writing the ICC profile into a project, print-then-cut colour output and soft proofing
  (the cutting-plotter story, `R-MFG-CUT-002`); colour-managed display.
- Shipping any thread maker's chart before its rights are checked (Frage 21).
- Automatic palette extraction from an image, "reduce to N colours" (a tracing story).
- Shared palettes during live collaboration beyond what the library sync gives (`R-COLLAB`).
- Undo for palette edits, and a "clear history" button.

## UX notes

Revised 2026-12-08 (ux-engineer) against criteria 1 to 23; replaces the sketch of 2026-10-08.
U14 to U19 (slice 2, criteria 24 to 40) were added the same day; where they change U6, U10, U11
or U13 the note is edited in place and marked "(U14)".
Sizes are px, x and y from the top-left of the 244 px content column. It extends the colour
block of `0017` (design system "Colour block", "Properties panel: Style section") and obeys the
panel rule (no popup, popover or dropdown), "No operating tips by default" and "No notice after
a success". Where a note differs from a criterion it says **conflict c<n>**; the PO aligns the
criterion or the lead asks the customer.

### U1 Block layout and heights

- Per colour (Stroke, Fill): Color row 28, gap 8, tab strip 28, gap 8, tab content 116, then the
  rows below as in `0017`. The block grows by 36: Stroke (Solid, no markers) 404 to 440, Fill
  (Solid) 224 to 260, whole panel 700 to 772 (832 to 904 with markers, 904 to 976 with a Middle
  shape). The design system's "Heights" row takes these numbers when the story is built.
- The tab content is exactly 116 high in every tab and nothing is laid out past it, no inner
  scroll (criterion 2). Overflow stays visible: the hue slider's 24 px target and 16 px thumb, the
  saturation/value thumb and the focus rings reach past the box as in `0017`. The validation
  chip, the Action notice and the drag ghost render in portals.

### U2 Color row: old and current (criteria 4 to 6)

- x: pair 0 to 56, gap 4, eyedropper 60 to 88, gap 4, hex field 92 to 244 (152 wide;
  `#DDDDDDDD` at 14 px tabular needs about 90). The eyedropper moves 28 right compared with
  `0017` and the hex field loses 28; row height, the hex field's right edge and all other rows
  stay. Criterion 4's "nothing else in the row moves" is read that way.
- Pair: one 56 x 28 element, `rounded-[5px]`, outer 1 px `--swatch-border`, 1 px white inner
  line, split into two 28 x 28 halves by a 1 px white line. Each half draws its colour at its
  alpha over the checkerboard (`--checker-a`, `--checker-b`, 7 px cells); a mixed colour is the
  45 degree hatch (4 px stripes, `--mixed-hatch`), as the `0017` swatch.
- **Old (left half)** is a `<button>`, always a Tab stop (the first of the block), name "Restore
  old stroke color" / "Restore old fill color".
  - Active (old differs from the current colour of at least one selected object): tooltip
    "Restore #2F6FEEFF", "Restore original colors" when old is mixed; hover: outer border
    `--toolbar-icon` at 100 %; focus-visible: 2 px `--editor-accent` ring with a 1 px
    `--toolbar-bg` offset around the left half only; a press restores (criterion 6). A pointer
    press returns focus to the canvas, Enter or Space keeps it.
  - Inert (nothing differs): `aria-disabled="true"`, Tab stop kept, tooltip "Old stroke color
    #2F6FEEFF" ("Old fill color ...", "Old colors: mixed"), **not dimmed** (a 40 % swatch shows
    a wrong colour), no hover change; a press does nothing and says nothing. Recorded as an
    exception to "Hidden, not disabled" (design-system section "Color management").
- **Current (right half):** display only, `aria-hidden`, no hover, not a Tab stop; the hex field
  names the colour.
- **Old is captured only when the selection changes to a different set of objects** (criterion 5,
  confirmed). Entering or switching a tab does not capture: the maker opens Palette or History in
  the middle of an edit to compare, and a capture there would wipe the restore point when it is
  needed. The last sentence of criterion 5 ("the UX notes below still say 'or tab entry'") is
  stale and can go.
- Old as a Tab stop amends `0017` criterion 22 (the swatch was not a Tab stop) when built.

### U3 Tab strip (criteria 1 to 3)

- 244 x 28, the Choice strip look: 1 px `--toolbar-icon` at 60 % border, three equal cells 1 px
  apart (81, 80, 81 including the border), 14 px text centred: "Picker", "Palette", "History".
  Unselected `--toolbar-icon` text, no ground; hover `--editor-accent-hover`; selected
  `--toolbar-icon-active-bg` ground with `--toolbar-icon-active-fg` text; focus-visible ring
  inside the cell (2 px `--editor-accent`, then 1 px `--toolbar-bg`).
- `role="tablist"` with `aria-label` "Stroke color" / "Fill color" (two tablists in one panel need
  different names); `role="tab"`, `aria-selected`, `aria-controls`; the content is
  `role="tabpanel"` `aria-labelledby` its tab. One Tab stop (the selected tab); Left and Right
  move and select, Home and End select the first and the last, **no wrap** (as the panel strip
  and the Choice strip): **conflict c1** (criterion 1 says wrapping).
- A switch is instant, in the same frame, and changes no height. A pointer press returns focus to
  the canvas, keys keep it on the strip. Per block, session only, both start on Picker
  (criterion 3).

### U4 Swatch grid (History and Palette; criteria 9, 10, 14)

- **Geometry:** cells are 24 x 24 hit areas with no gap between them, each with a 20 x 20 swatch
  centred (a 2 px margin all round), 10 per row, rows 24 high. The grid is 240 wide at x 2 to 242
  (criterion 9's "244 px wide" is the column; the grid is 240). Swatch: `rounded-[3px]`, 1 px
  `--swatch-border`, the colour at its alpha over a checkerboard of 5 px cells.
- **States**, all drawn in the 2 px margin so nothing moves: hover fills the margin with
  `--editor-accent-hover`; the **current cell** (Palette, user palettes only, U6) has a 2 px
  `--toolbar-icon` ring, shown also while the grid has no focus; focus-visible has a 2 px
  `--editor-accent` ring, which replaces the current-cell ring on that cell. History and "Basic"
  have no current cell.
- **No coarse-pointer variant:** 24 meets WCAG 2.2 SC 2.5.8, and 36 px cells break the 116 fit.
- **Semantics:** `role="grid"`, name "Color history" / "Colors of Workshop" (the palette's name),
  `aria-colcount="10"`, `aria-rowcount`; `role="row"`; each entry a `role="gridcell"` with a
  roving `tabindex`, `aria-label` "#2F6FEEFF" ("Red 700, #D32F2FFF" in "Basic"). In a user
  palette the current cell has `aria-selected="true"` and every cell
  `aria-keyshortcuts="Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown Delete"`.
- **Tooltip:** 400 ms, `side="left"`, text only: "#2F6FEEFF"; in "Basic" two lines, the name and
  under it the hex muted ("Red 700" / "#D32F2FFF").
- **Pointer:** a click applies (one commit, criterion 10), puts the roving position on that
  entry and returns focus to the canvas. Hover never previews on the canvas.
- **Keys** (grid focused): Left and Right previous and next entry, running across rows, stopping
  at the first and the last; Up and Down the same column one row up or down, Down with no cell
  below goes to the last entry, Up on the first row stays; Home and End the first and the last
  entry; Enter or Space applies; Escape as in U11. Moving never applies and never previews.
- **After an apply** from History the entry moves to the front (criterion 8) and the roving
  position (and keyboard focus) follows it to the first cell. When another route adds an entry
  while History is shown, the grid redraws in place; the roving position follows its entry, or
  goes to the first cell when its entry was dropped.
- **Empty:** no grid and no Tab stop; one 12 px `--panel-muted-fg` line, 16 px line height, at
  x 0 and y 4 in History, y 38 in Palette (the grid's top plus 4). History: "No colors yet." Palette:
  "No colors in this palette." **Conflict c9, c14:**
  the criteria's lines "Colors you apply appear here." and "Add the current color with +." are
  operating tips, ruled out since 2026-10-16 (they come from the sketch of 2026-10-08); a line
  that names the state replaces them. Keeping a tip is the customer's call.

### U5 History tab (criteria 7 to 11)

- The grid at y 0; 24 entries fill y 0 to 72, the 44 below stay empty. No other control
  ("clear history" is L6).

### U6 Palette tab (criteria 12 to 18)

- **Vertical:** chooser row y 0 to 28, gap 6, grid y 34 to 82 (2 rows), gap 6, control row
  y 88 to 116 = 116. With the cells' 2 px margin the visible gaps are 8, the panel's row gap;
  8 px gaps would need 120.
- **Chooser row:** palette strip x 0 to 212, gap 4, **New palette** x 216 to 244.
  - Palette strip: the Choice strip look and keys (`role="radiogroup"` named "Palettes", one Tab
    stop, Left and Right move and select without wrap, Home and End). Cells equal and filling 212
    with 1 px between: 212 for one palette, 105 and 106 for two, 70 each for three. Order "Basic",
    then the user palettes by creation (ADR 54aq decision 5). Name 14 px, 6 px padding each side,
    ellipsis; tooltip with the full name only when it is cut (criterion 13). "Basic" has a 12 px
    Lucide `Lock` (1.5 px stroke) 4 px before its name, accessible name "Basic, built-in".
    Selecting is instant; the active palette is shared by both blocks and stored; a pointer press
    returns focus to the canvas.
  - F2 on a focused user-palette cell, or a double-click on the active user-palette cell, opens
    Rename (U8). Delete on a focused user-palette cell arms Delete palette (U7).
- **Grid:** U4, at most 20 entries in 2 rows.
- **Control row:** seven 28 x 28 icon buttons (five in slice 1, two added by U14) in the Flip buttons' look (no border,
  `rounded-[5px]`, Lucide 16 px at 1.5 px absolute stroke, `--toolbar-icon` glyph, hover
  `--editor-accent-hover`, focus-visible 2 px `--editor-accent` ring with 1 px `--toolbar-bg`
  offset):
  - left, entry actions: **Add current color** `Plus` x 0 to 28, **Remove color** `Trash2`
    x 32 to 60;
  - right, palette actions: **Import palette…** `FileInput` x 88 to 116 and **Export palette…**
    `FileOutput` x 120 to 148 (U14), **Copy palette** `Copy` x 152 to 180, **Rename palette (F2)**
    `PencilLine` x 184 to 212, **Delete palette** `ListX` x 216 to 244 (not `Trash2`, so the two
    removals differ at a glance);
  - middle x 64 to 84 (U14; was x 68 to 144): the unreadable mark (U10), else empty.
  Tooltip and accessible name are the bold names above; a pointer press returns focus to the
  canvas.
- **Every control-row button and New palette is present in every palette**, so nothing appears or
  vanishes under the pointer when the palette changes. Where one cannot act it is greyed in place:
  `aria-disabled`, glyph at 40 %, Tab stop kept, two-line tooltip (name, then the cause, muted),
  the cause also as `aria-description`; a press does nothing and says nothing. Causes, the first
  that holds:

  | Button | Cause line |
  |---|---|
  | Add current color | "Basic is built in"; "The selected colors differ" (mixed); "The palette is full" (20); "Already in the palette" (all four bytes equal) |
  | Remove color | "Basic is built in"; "No color chosen" (no current cell) |
  | Copy palette, New palette | "Delete a palette first" (two user palettes shown, criterion 13) |
  | Rename palette, Delete palette | "Basic is built in" |
  | Import palette… (U14) | "Delete a palette first" (the condition of New palette, criteria 13, 24) |
  | Export palette… (U14) | "The palette is empty" (criterion 36) |

  **Conflict c12, c18:** they say "Basic" shows no edit, remove or reorder controls; here the
  buttons stay and are greyed on "Basic" (criterion 17 already says Add is inert on a built-in).
  Reorder has no button: on "Basic" a drag and Alt+arrows do nothing.
- **Copy on user palettes (Proposal, c12):** Copy is the same action on any palette ("Workshop
  copy", "Workshop copy 2"); criterion 12 names it for "Basic" only. If the PO keeps it for
  "Basic" only, the button is greyed on user palettes with "Only Basic can be copied".
- **Current cell** (user palettes): the entry Remove color acts on. Set by a click (which also
  applies), by keyboard focus moving in the grid, and by a move (drop or Alt+arrow: the moved
  entry). Cleared when the active palette changes. After a remove, the entry now at the same
  place becomes current, else the new last one; with keyboard focus in the grid the focus moves
  there; an emptied palette sends keyboard focus to Add current color.

### U7 Two-press removals (criteria 16, 18)

- Both are the design system's armed press (`useArm`, as Inline delete confirm and Armed action):
  the first press arms, the second acts; a press within 400 ms of arming is ignored; it disarms
  without notice after **4 s**, on Escape, on any other pointer press, when focus leaves the
  button (or the grid or chooser cell that armed it by key), when the palette, tab or selection
  changes, or when the block leaves the tree. One armed button in the app at a time. Armed look:
  the button filled `--destructive` with a white glyph, no size change. The armed name and
  tooltip say what the next press does, "Press again to remove #2F6FEEFF" / "Press again to
  delete Workshop"; a visually hidden polite status region (one per block) repeats it. No
  sentence in the panel, no countdown, no success notice.
- **Remove color:** Delete on the focused cell arms the Remove color button; Delete or Enter on
  that cell while armed removes (U6 says where focus goes).
- **Delete palette:** Delete on the focused chooser cell arms Delete palette; Delete or Enter on
  that cell while armed deletes. "Basic" becomes active (criterion 16); keyboard focus goes to the
  "Basic" chooser cell.
- **Conflict c16:** "Delete palette? Press again" within 5 s becomes the armed look with the name
  above within 4 s, as every other armed delete. **Conflict c18:** Delete on a cell does not
  remove at once; it arms first, because the removal cannot be undone (criterion 19) and the
  house rule arms every removal of a listed item that Ctrl+Z cannot take back.

### U8 New, Copy, Rename (criteria 12, 13, 15)

- **New palette:** creates "Palette N" (the smallest free N, names compared ignoring case),
  appends its chooser cell, makes it active and opens Rename with the name selected. Escape there
  keeps "Palette N" (the palette exists; Escape only drops the typed text).
- **Copy palette:** creates "<name> copy", else "<name> copy 2", ... (smallest free), active, not
  in rename mode (criterion 12); keyboard focus on its chooser cell.
- **Rename field:** replaces the whole chooser row (x 0 to 244, y 0 to 28; strip and New palette
  are out of the tree while it is open) with the Text field look of the hex field (white, 14 px,
  1 px `--toolbar-icon` at 60 % border, focus border `--editor-accent`), the text selected,
  `maxlength="32"`, `aria-label` "Palette name". Enter commits; Tab commits and moves on; Escape
  cancels; a press elsewhere commits a valid name and reverts an invalid one (as the formats
  list). The name is trimmed. An invalid Enter keeps the field open with a 2 px `--field-invalid`
  border, `aria-invalid` and the validation chip under the field, right-aligned, over the grid
  (nothing moves): "Enter a name." (empty after trimming), "Enter a name no other palette has."
  (equal ignoring case, "Basic" included); the chip clears on the next keystroke. A commit is
  stored at once (criterion 19); after Enter or Escape keyboard focus returns to the palette's
  chooser cell.

### U9 Reorder (criterion 18)

- **Drag** (user palettes; the Layers list rules): pointer events, not HTML5 drag and drop. It
  starts after 4 px of movement from a press on a cell (a 400 ms hold with `pointer: coarse`); a
  release before that is a click and applies; a drag never applies. Ghost: the 20 px swatch at
  70 % centred on the pointer; cursor `grabbing`. Insertion mark: a 2 px `--editor-accent` vertical line (`--accent` is near white on the panel),
  24 high, centred on the boundary between two cells (x = 2 + 24k, k 0 to 10) of the row under
  the pointer, at the boundary nearest the pointer; after the last entry for "at the end"; never at
  the dragged entry's own two boundaries (that is no move). More than 12 px outside the grid: no
  line, cursor `not-allowed`, a release cancels. Escape cancels. One drop is one move, stored at
  once, no animation; the moved entry becomes the current cell. On "Basic" a press and drag does
  nothing.
- **Keys:** Alt+Left and Alt+Right one place, Alt+Up and Alt+Down ten places (one row), clamped at
  the first and the last entry; focus and the current cell follow the entry; the status region
  says "Moved #2F6FEEFF to place 5 of 12." A clamped no-op says nothing. On "Basic" nothing
  happens.
- Alt+Left and Alt+Right are browser Back and Forward on Windows and Linux: `preventDefault` on the
  cell; checked in the browser build as for the Layers list, else `Shift+Alt+` the same keys on
  that platform.

### U10 Storage states (criteria 20, 21)

- **Unreadable palettes (changed by U14):** in the control row's middle, now x 64 to 84 (Import
  and Export took the rest), a mark instead of the words: Lucide `CircleAlert` 12 px (1.5 px
  stroke) and 2 px after it the count, 12 px tabular, both `--panel-muted-fg`, centred in the slot
  (a two-digit count uses the 4 px margins on both sides). Before U14 it read "1 unreadable" /
  "2 unreadable" at x 68 to 144. The tooltip on the mark and a visually hidden text carry the sentence
  "1 palette could not be read." ("2 palettes could not be read."); not a Tab stop. Shown in the
  Palette tab of both blocks while the count is above 0. Damaged and newer records do not count
  toward the cap (ADR 54aq decision 5). **Conflict c21:** the full line (about 165 px at 12 px)
  has no room in the 116 budget without moving the rows below between tabs (criterion 2); on
  screen it is shortened, the sentence stays the tooltip and the accessible text.
- **More than two readable user palettes** (folder sync, ADR 54aq decision 5): the first two are
  shown, New palette and Copy palette are greyed "Delete a palette first". No extra line here; the
  PO words one if wanted.
- **Refused write** (browser storage full, ADR 54aq decision 10): the edit is not applied; an
  Action notice in the refusal look (`role="alert"`, 8 s) 4 px under the button that caused it,
  right-aligned, at most 244 wide: "Not saved: browser storage is full." A failed history write
  shows nothing (the entry is kept for the run).
- A damaged history shows the empty state "No colors yet."

### U11 Focus order and keys

- **Tab order** in a block, screen order: Old, eyedropper, hex field, tab strip, then
  - Picker: saturation/value area, hue slider;
  - Palette: palette strip (or the rename field), New palette, grid (when it has entries), Add
    current color, Remove color, Import palette, Export palette (U14), Copy palette, Rename
    palette, Delete palette;
  - History: grid (when it has entries);
  then the rows under the block as in `0017`. Greyed buttons keep their stop. When a focused
  control leaves the tree and U6 to U8 name no target, focus goes to the block's tab strip (not
  the Paint group of `0017`, which is further away).
- **Keys:**

  | Where | Keys |
  |---|---|
  | Tab strip | Left, Right, Home, End |
  | Palette strip | Left, Right, Home, End; F2 renames; Delete arms Delete palette, Delete or Enter on the armed cell deletes |
  | Grid | arrows, Home, End; Enter or Space applies; user palette: Delete arms Remove color, Delete or Enter on the armed cell removes; Alt+arrows reorder |
  | Rename field | Enter, Tab, Escape; every key stays in the field |
  | Buttons | Enter, Space |

- Escape in the block: disarm, else cancel a drag, else close Rename, else return focus to the
  canvas (the panel's Escape chain); it never clears the selection. No key of the block reaches
  the canvas.

### U12 "Basic" names (criteria 12, 14)

The 15 colours are the Material Design colour palette (2014) with its names; the five greys are
named here. The 15 pairs were checked on 2026-12-08 against the palette as MUI ships it
(`packages/mui-material/src/colors/*.js`, v5.15.0).

| # | Hex | Name | # | Hex | Name |
|---|---|---|---|---|---|
| 1 | #000000 | Black | 11 | #00897B | Teal 600 |
| 2 | #444444 | Dark gray | 12 | #00ACC1 | Cyan 600 |
| 3 | #888888 | Gray | 13 | #1E88E5 | Blue 600 |
| 4 | #CCCCCC | Light gray | 14 | #3949AB | Indigo 600 |
| 5 | #FFFFFF | White | 15 | #8E24AA | Purple 600 |
| 6 | #D32F2F | Red 700 | 16 | #D81B60 | Pink 600 |
| 7 | #F57C00 | Orange 700 | 17 | #6D4C41 | Brown 600 |
| 8 | #FBC02D | Yellow 700 | 18 | #A1887F | Brown 300 |
| 9 | #AFB42B | Lime 700 | 19 | #FF8A80 | Red A100 |
| 10 | #388E3C | Green 700 | 20 | #82B1FF | Blue A100 |

### U13 Later slices (not built here)

- **L4 colour models:** value fields in the Picker tab under the hue slider, one model at a time
  chosen by a Choice strip; the content area then grows to the tallest tab for every tab, so
  nothing jumps between tabs.
- **L3 thread palettes:** the cell tooltip becomes two lines ("Madeira Polyneon 1147" /
  "Cardinal"); the grid does not change.
- **L1 import and export:** built in slice 2, see U14 to U19.
- **L6:** more than three palettes or more than 20 entries do not fit the 116 budget; they need a
  taller block or another chooser, decided with that slice.

### U14 Import and Export buttons (criteria 24, 34, 36)

- **Place:** the control row's free middle, joining the palette actions: **Import palette…**
  `FileInput` x 88 to 116, **Export palette…** `FileOutput` x 120 to 148, 4 px apart and 4 px
  before Copy palette, so the right group runs Import, Export, Copy, Rename, Delete from 88 to 244.
  The 28 px from Remove color (ends 60) to Import keep the entry actions and the palette actions
  apart. Nothing else in the 116 px area moves or grows; the unreadable label shrinks to a mark at
  x 64 to 84 (U10). Glyphs as the Document formats header (Import formats…, Export my formats…).
- **Look and names:** the control-row look of U6. Name and one-line tooltip "Import palette…" /
  "Export palette…" (the ellipsis says a file dialog follows, as "Export SVG…"). No shortcut.
- **Greyed in place** (U6 rule: `aria-disabled`, glyph at 40 %, Tab stop kept, two-line tooltip,
  cause as `aria-description`, a press does nothing and says nothing): Import with "Delete a
  palette first" whenever New palette is greyed (criterion 24, including the more-than-two-on-disk
  case of U10); Export with "The palette is empty" (criterion 36). Import does not depend on the
  active palette; Export acts on the active palette and works on "Basic".
- **While a dialog is open or a read or write runs**, further presses on either button are
  ignored; no busy state (a file is at most 256 KiB and is parsed in one frame).

### U15 Dialogs and focus (criteria 24, 34, 37)

- **Desktop:** the OS dialogs. Open: title "Import palette", filters "GIMP palettes (*.gpl)" then
  "All files". Save: title "Export palette", filter "GIMP palettes (*.gpl)", proposed name per
  criterion 34. Start folder: the dialog's own memory.
- **Browser:** Import presses a hidden `<input type="file" accept=".gpl">` (not in the Tab order);
  Export hands the file to the browser's download.
- **Focus.** The press records how it was made (pointer or key) before the dialog opens, because
  the dialog interrupts it; on return the button or the code sets focus explicitly (browser: on
  the input's `change` or `cancel` event).

  | Outcome | Key press | Pointer press |
  |---|---|---|
  | Import: cancelled | Import button | Import button |
  | Import: palette created (with or without a report) | the new palette's chooser cell (as Copy, U8) | canvas (U6 rule) |
  | Import: refused or not read (U17) | Import button | Import button |
  | Export: cancelled, written, downloaded, failed | Export button | canvas when written or downloaded, else Export button |

  A cancel says nothing (criteria 24, 37). The precedents are Copy palette (new cell) and Export
  SVG (cancel keeps the button, done sends a pointer press to the canvas).

### U16 Import report (criteria 26, 30, 31)

- **Clean import:** nothing is shown; the new active chooser cell and its grid are the feedback
  (criterion 26, "No notice after a success").
- **Something skipped:** the palette is created and the report shows in the block's notice slot,
  the one U10 uses for a refused write: an Action notice in the **status** look, 4 px under the
  control row, right-aligned to x 244, at most 244 wide, in a portal (U1), so the 116 px area does
  not grow. **Conflict c31:** criterion 31 asks for an inline line; with seven buttons the row has
  20 px left and the worst text is about 240 px, so inline would mean hiding Add and Remove while
  it shows or growing the block (criterion 2). The Action notice is the house's place for the
  result of a panel button (Document formats import, Add font).
- **Visible text** (12 px), the parts that apply, in the criterion's stated order, joined with ", ":
  "{n} unreadable", "{n} duplicates" ("1 duplicate"), "{n} beyond 20", for example
  "2 duplicates, 14 beyond 20". The criterion's own example "14 beyond 20, 2 duplicates"
  contradicts its stated order; these notes follow the order. Only names dropped: "Names not
  kept." One line; with all three parts it may wrap to two at 244 px.
- **Accessible text:** the visible notice is `aria-hidden`; the full wording goes into the block's
  visually hidden `role="status"` paragraph that is mounted from the start (the U7 region), one
  sentence per part: "Imported 20 colors." then "1 line could not be read." / "3 lines could not be
  read.", "1 duplicate color was left out." / "2 duplicate colors were left out.", "1 color beyond
  the first 20 was left out." / "14 colors beyond the first 20 were left out.", or "Color names were
  not kept." The accessible text says "lines" so it is not mistaken for the unreadable palettes
  of U10, whose mark can show at the same time.
- **Clears:** on the next action (house definition: a press anywhere, a key, a selection or tool
  change), when the Palette tab is left, when another palette is chosen, or when the block leaves
  the tree; no timer, no counter, no sound. Clearing removes the notice and empties the status
  paragraph. Criterion 31 keeps it until the tab is left or another palette is chosen; clearing it
  also on the next action is part of c31, because the notice lies over the rows under the block.
- **One block:** report, refusals and their announcements show only in the block (Stroke or Fill)
  whose button was pressed, never in both (the unreadable mark is the exception, U10). A new notice
  replaces the old one in the slot.

### U17 Import refusals (criteria 25, 31; gap)

- Shown in the same slot in the **refusal** look (`role="alert"`, 8 s or until the next action, as
  U10's refused write); nothing is created, the active palette stays: "Not a GIMP palette.", "File
  is too large.", "No colors found in the file."
- **Gap (Proposal):** no criterion covers a file that cannot be read after it was chosen (removed,
  no permission, a read error): "Not read: <cause>." with the system's reason in lower case, for
  example "Not read: permission denied." The PO adds it to criterion 25 or drops it.
- A refused storage write of the new palette (browser storage full) is U10's "Not saved: browser
  storage is full."; no palette is created.

### U18 Export notices (criteria 35, 37)

- **Opacity dropped** (criterion 35): after the file is written or handed to the download, the
  status look in the slot of U16, same clearing and accessible route: "1 color exported without
  opacity" / "14 colors exported without opacity"; accessible text the same sentence with a period.
  All alpha FF: nothing.
- **Failed write** (desktop, criterion 37): refusal look in the same slot, "Not saved: <cause>.":
  "Not saved: the disk is full.", "Not saved: no permission to write to this folder.", else the
  system's reason in lower case. The palette is unchanged; focus stays on Export (U15).

### U19 Keyboard route

- From the hex field: Tab to the tab strip, Right to Palette, Tab through the palette strip, New
  palette, grid, Add current color, Remove color, **Import palette…**, **Export palette…**, Copy,
  Rename, Delete (U11). Enter or Space on Import or Export opens the dialog; in the dialog every
  key is the system's. Escape in the block keeps its U11 chain; like any key it also clears a
  notice.
- Import by keyboard, start to end: Tab to Import, Enter, choose the file, Enter; focus lands on
  the new palette's chooser cell, a report is spoken by the status region; Tab reaches the grid.
- Export by keyboard: Tab to Export, Enter, Enter in the save dialog; focus is back on Export.

### U20 Rescope: what changes in U1 to U19 (criteria 41 to 89)

Written 2026-12-09 (ux-engineer) for slices R1 to R10. U20 to U31 describe the target state of
the one story PR; U1 to U19 stay the record of the built slices, and where they differ, U20
onward wins:

| Built note | Replaced by |
|---|---|
| U1 (content area 116) | U21: 224 in every tab |
| U3, U4, U7, U9 | stand; U4 gains the scrolling viewport (U23) |
| U5 (History tab) | U27 |
| U6 (strip chooser, one control row), U10 (mark place), U11 (Tab order), U12 ("Basic") | U22 to U25, U31; U12 is gone (criterion 42, no built-in palette) |
| U8 (New, Copy, Rename palette) | stands; "Basic" drops out of every rule |
| U13 (later slices) | U26 (provided), U29 (models), U30 (threads) |
| U16, U18 (texts) | U28 |

Conflicts with criteria are marked **conflict c<n>** as before.

### U21 One content height for every tab: 224 px (criteria 2, 50, 83)

- **Decision (Proposal): a taller block with every tab at the same height, and an inner scroll
  only inside the Palette tab for what is open-ended.** The tab content area is **224** in Picker, Palette and
  History (was 116). 224 is what the Picker needs with the model row and two field rows (U29);
  Palette and History use the same box, so switching tabs never moves a row below the block
  (criterion 2 keeps its rule, with 224 instead of 116; **conflict c2**).
- **Why not grow to fit:** a palette may hold 512 entries (1,024 provided), 52 to 103 grid rows,
  1,250 to 2,470 px. Laid out in the panel body it would put the entry buttons and the Opacity and
  Width rows under the block thousands of px away and move them on every tab switch, which is the
  reason History, Layers, the Workspace tree and the preset and profile inline lists are the
  panel's inner scroll areas. So the box is fixed, and only the palette grid (U23) and the palette
  list (U22) scroll inside it. Every tab growing to 224 is the cost of R10 (criterion 83 asks the
  tallest tab to set the height); Palette and History use the room instead of leaving it empty.
- **Heights** (U1 numbers + 108 per colour block): Stroke (Solid, no markers) 440 to 548, Fill
  (Solid) 260 to 368, whole panel 772 to 988 (904 to 1,120 with markers, 976 to 1,192 with a
  Middle shape). At 800 x 600 (viewport about 570) header and Stroke need 592: the Cap row and Fill
  are reached by scrolling (Fill already was).
- **Build order:** the 224 arrives with R2 (the grid needs it); until R10 lands on the branch the
  Picker's lower 108 px are empty. The customer sees only the end state (one PR).

### U22 Palette tab layout and the palette chooser (criteria 13, 41, 50, 70, 73)

- **Vertical:** chooser row y 0 to 28, gap 8, **palette row** y 36 to 64, gap 6, grid viewport
  y 70 to 190 (5 rows, U23), gap 6, **color row** y 196 to 224 = 224. With the cells' 2 px margin
  the visible gaps are 8. Palette actions are next to the chooser, color actions under the grid,
  so what a button acts on is the thing it sits next to.
- **Chooser row:** the **palette button** x 0 to 212 and **New palette** (`SquarePlus`) x 216 to 244.
  The palette button is the inline-pick button of the Generator preset row and the Machine block
  (`--field-border`, `rounded-[5px]`, 14 px name with ellipsis, `ChevronDown` / `ChevronUp` 16 px at
  the right, `aria-expanded`, `aria-controls` the list). Before the name a 12 px glyph slot (4 px
  gap) when the palette has a mark: `Lock` (provided, U26), `Paperclip` (in this project, U26),
  `Split` (conflict copy, U26). Name "Palette, Workshop" ("Palette, Workshop, provided by Ink/Stitch
  threads"); tooltip the full name only when cut. **Conflict c13:** the Choice strip of names
  (criterion 13) holds three names in 212 px; criterion 50 asks for 100. The design system keeps
  the Choice strip for fixed sets up to about eight and the inline list for open-ended sets
  (materials, profiles, presets), so the chooser becomes that pick for every count, not a strip
  that turns into a list at the fourth palette **(Proposal)**.
- **The palette list opens in place, never under the row:** a press (or Enter, Space, Down,
  Alt+Down) replaces y 36 to 224 (palette row, grid, color row) with a `role="listbox"` "Palettes";
  the chooser row stays, nothing below the block moves, no layer. Rows 28 px (List row look: hover
  `--editor-accent-hover`, the active palette `aria-selected` with `--value-fill` ground and the 3 px
  `--accent` bar), 8 px left padding, glyph slot 12 px, name 14 px with ellipsis, the entry count
  right-aligned 12 px tabular `--panel-muted-fg` ("212"). Groups in this order, each under a
  non-focusable 11 px `--panel-muted-fg` caption 20 px high (the QR Type pick's captions): **My
  palettes** (by creation, a conflict copy directly after its original), **In this project** (R7,
  only palettes not in the library, criterion 71), then one group per extension named by the
  extension ("Ink/Stitch threads"). A caption shows only when a second group exists. More rows than
  fit (188 px: about six) scroll inside the list as the grid does (U23: gutter in the right
  padding, wheel contained while it can scroll, the focused row kept in view). Opening (by key or pointer) moves focus to the active row, else
  the first row, and scrolls it into view.
- **List keys:** Up, Down, Home, End, Page Up, Page Down (six rows) move focus; first-letter
  type-ahead (the QR Type pick); Enter or Space makes the focused palette active and closes; Escape
  closes without a change; Tab closes and moves on. Focus after a pick by key or an Escape: the
  palette button; after a pointer pick: the canvas (U6 rule). The list also closes on a press on
  the palette button, a press outside the list, a tab or selection change, and New palette.
  Each block has its own list; the active palette stays shared by both blocks and stored.
- **Palette button keys** (closed): F2 opens Rename palette (U8; the field replaces the chooser row
  as before), Delete arms Delete palette (U7; Delete or Enter on the armed button deletes).
- **Palette row:** 28 x 28 icon buttons in the U6 look, 4 px apart: **Import palette…** `FileInput`
  x 0, **Export palette…** `FileOutput` x 32, **Copy palette** `Copy` x 64, **Add to my palettes**
  `ListPlus` x 96, **Rename palette (F2)** `PencilLine` x 128, **Delete palette** `ListX` x 160 to
  188; the unreadable mark (U10 look) right-aligned in x 192 to 244. Delete stays last.
- **Color row:** **Add current color** `Plus` x 0, **Pick color into palette** `Pipette` x 32 (U25),
  **Rename color (F2)** `PencilLine` x 64 (U24), **Remove color** `Trash2` x 96 to 124; x 128 to 244
  empty. Rename color shares the glyph of Rename palette: same act, the row says on what.
- **Greyed in place** (U6 rule unchanged: present in every palette and state, `aria-disabled`, glyph
  at 40 %, Tab stop kept, two-line tooltip, cause as `aria-description`). Causes, the first that
  holds ("<ext>" is the extension's name):

  | Button | Cause line |
  |---|---|
  | New palette, Import palette… | "Delete a palette first" (at the palette limit, criterion 49) |
  | Export palette… | "No palette"; "The palette is empty" |
  | Copy palette | "No palette"; "Delete a palette first" |
  | Add to my palettes | "No palette"; "Already in my palettes" (a library palette); "Provided by <ext>"; "Delete a palette first" |
  | Rename palette, Delete palette | "No palette"; "Provided by <ext>"; "Only in this project" |
  | Add current color | "No palette"; "Provided by <ext>"; "Only in this project"; "The selected colors differ"; "The palette is full"; "Already in the palette" |
  | Pick color into palette | "No palette"; "Provided by <ext>"; "Only in this project"; "The palette is full" |
  | Rename color, Remove color | "No palette"; "Provided by <ext>"; "Only in this project"; "No color chosen" |

  "No palette" also covers "palettes exist, none active" (criterion 46, migration only).
- **Tab order** (replaces U11 for this tab): palette button (or the rename field), New palette,
  Import, Export, Copy, Add to my palettes, Rename palette, Delete palette, grid (when it has
  entries), Add current color, Pick color into palette, Rename color, Remove color.

### U23 The grid for many entries (criteria 14, 51, 53)

- **Viewport:** y 70 to 190 in Palette, 120 high = 5 rows = 50 entries without scrolling. Cells,
  states and semantics as U4 (24 px cells, 10 per row at x 2 to 242). More than 5 rows scroll
  vertically inside the viewport; the viewport is x 0 to **256**: its thin scrollbar sits in the
  panel's 12 px right padding (x 244 to 256), so the grid keeps its x 2 to 242 and nothing moves
  when the bar appears. Rows snap (`scroll-snap-type: y mandatory`, each row `start`), so no cell
  is cut in half. The wheel scrolls the grid while it can scroll, contained
  (`overscroll-behavior: contain`); a grid that fits passes the wheel to the panel.
- **Keys** (U4 plus): Page Up and Page Down move five rows (one view), same column, clamped as Up and
  Down; every move keeps the focused cell in view (`block: nearest`). Alt+Up and Alt+Down still move
  an entry ten places (one row) and scroll with it.
- **Drag over a long palette:** with the pointer in the viewport's top or bottom 12 px, or up to
  12 px outside it, the grid scrolls one row per 120 ms and the insertion line follows; beyond 12 px
  outside, U9's cancel rule holds.
- **Scroll position:** per block, session only; to the top when another palette becomes active; an
  added or picked entry (U25) scrolls the end into view and becomes the current cell.
- **Scale:** rows are 24 px fixed and **all rows are rendered** (at most 1,024 cells per block, about
  2,000 small elements for both blocks), so the scrollbar is exact from the first frame, snapping
  always has its targets and the palette opens in one frame (criterion 53). No virtualisation.
- **History** never scrolls: 24 entries are 3 rows (U27).

### U24 Entry names and Rename color (criteria 47, 48)

- **Opens** with F2 on a focused cell or Rename color, both on the current cell (U6) of a user
  palette. The field replaces the **color row** (x 0 to 244, y 196 to 224; its four buttons leave
  the tree while it is open), the Text field look of U8, `maxlength="40"`, `aria-label` "Name of
  #2F6FEEFF", the current name selected, empty for an unnamed entry. The cell being named keeps the
  current-cell ring.
- **Enter** commits (trimmed); an empty field clears the name (the entry is unnamed again; this is
  how a name is removed). **Tab** commits and moves on; **Escape** cancels; a press elsewhere
  commits. No validation chip: any text of 1 to 40 characters is valid and names may repeat. Stored
  at once (criterion 19). After Enter or Escape focus returns to the cell; after a pointer start,
  to the canvas.
- **Tooltip** of a cell: line 1 the name, line 2 the hex muted ("Red 700" / "#D32F2FFF"); unnamed:
  the hex only. Accessible name "Red 700, #D32F2FFF" (criterion 47). With a thread: U30.

### U25 Pick color into palette (criteria 56 to 58)

- **Press** (enabled): the button takes the pressed look (`aria-pressed="true"`,
  `--toolbar-icon-active-bg` ground, `--toolbar-icon-active-fg` glyph) and picking starts with the
  `0017` cursor and hover chip. The Color row's eyedropper and this button exclude each other:
  starting one ends the other.
- **A click on the drawing** appends the colour (alpha included) as the last entry, which becomes
  the current cell and is scrolled into view; picking ends, the button returns to its rest look. No
  visible success notice (the new cell is the feedback); the block's status paragraph says "Added
  #2F6FEEFF to Workshop." A colour already in the palette adds nothing: the status notice "Already
  in the palette" in the slot of U16 (criterion 57), and that entry becomes the current cell and is
  scrolled into view.
- **Ends without a change** on Escape, a second press on the button, a tab or palette change, the
  palette list opening, or the block leaving the tree. Focus: started by key, stays on the button;
  started by pointer, the canvas (the canvas press itself).

### U26 Provided, project and conflict palettes (criteria 65, 70 to 75)

- **Provided (R8):** `Lock` 12 px before the name in the palette button and the list row; tooltip
  line 1 the name, line 2 muted "Provided by Ink/Stitch threads"; accessible name "<name>, provided by
  <ext>". Read-only: every editing button greyed with "Provided by <ext>" (U22 table); drag and
  Alt+arrows on its cells do nothing; F2 on a cell does nothing; Delete on a cell does nothing. Copy
  palette, Export palette… and applying work (criterion 74).
- **In this project (R7):** `Paperclip` 12 px, tooltip line 2 "Only in this project"; listed under the
  caption **In this project**. **Add to my palettes** copies it into the library with its id (criterion
  70); afterwards it shows as a library palette (no mark) and the button greys "Already in my
  palettes". **(Proposal, criteria silent):** until it is added, a project palette is read-only like a
  provided one ("Only in this project"), so an edit never forks the project copy from the library
  silently.
- **Conflict copy (R6):** a user palette, editable, listed directly after the palette it forked from.
  `Split` 12 px before its name; tooltip line 2 "Conflict copy". Name as ADR 09q8 decision 4 and
  criterion 65: "<name> (conflict)", e.g. "Workshop (conflict)", cut so the whole stays within 32
  characters, then made unique (" 2", " 3"); it is an ordinary palette and syncs. **(Proposal)** The
  mark is shown while the name still ends in " (conflict)" (optionally followed by " <n>"), so no
  stored flag is needed and a rename removes it.
- **Notice (ADR 09q8 decision 4, the house conflict notice of `0116` / `0151` P5):** a sync event, not
  a press in the block, so it goes to the **canvas notice slot** (status, 5 s, the name cut to 24
  characters), never to the block's Action-notice slot under the 224 px area: "Palette Workshop was
  edited on two devices; both kept." It is shown once, on the device that made the copy. No question,
  no badge on the tab; the active palette does not change. This keeps the 224 px area and the block's
  notice slot as they are.

### U27 History tab: two lists (criteria 59 to 63)

- **(Proposal) Both lists show at once**, project on top: caption "This project" y 0 to 16 (12 px
  `--panel-muted-fg`), grid y 20 to 92 (3 rows); caption "All projects" y 108 to 124, grid y 128 to
  200; 24 px free. Grid names "Colors used in this project" / "Colors used in all projects"
  (`aria-labelledby` the caption plus the block). Each grid is its own Tab stop (project first);
  arrows stay inside one grid. Empty: "No colors yet." at the grid's top plus 4 (y 24, y 132).
- An apply from either grid records in both (criterion 59); the entry moves to the front of both,
  and the roving position and focus follow it to the first cell of the grid that was used.
- **Conflict c61:** no switch between the lists. With 224 px both fit, so nothing is hidden behind a
  choice; Frage 17 then decides only which list is on top (default A: the project's), and "kept per
  session" has nothing to keep. **Fallback** if the customer reads his guardrail "Tabs, not stacked
  rows" as one list at a time: a two-cell Choice strip "This project | All projects" (244 x 28,
  session only, Frage 17 sets the start) at y 0, one grid at y 36 to 108; it fits 224 as well.

### U28 Notices (criteria 31, 48, 52, 55, 57)

- Slot, looks, clearing and the hidden status paragraph as U16 to U18, 4 px under the tab content
  area (now y 228).
- **Import report**, parts in this order joined by ", ": "{n} unreadable", "{n} duplicates" ("1
  duplicate"), "{n} beyond 512" (the entry limit), "{n} names cut" ("1 name cut"). "Names not kept."
  is gone. Accessible sentences as U16 plus "1 color beyond the first 512 was left out." and "2 names
  were cut to 40 characters."
- **Export, flattened (replaces U18 opacity):** "1 color flattened onto white" / "3 colors flattened
  onto white"; accessible text the same with a period. All opaque: nothing.
- **Pick into palette:** "Already in the palette" (U25).

### U29 Picker tab: color models and the CMYK profile (criteria 83 to 88)

- **Vertical:** saturation/value area y 0 to 96, hue slider y 104 to 116 (unchanged), gap 8,
  **model strip** y 124 to 152, gap 8, field row 1 y 160 to 188, gap 8, field row 2 y 196 to 224.
- **Model strip:** Choice strip `role="radiogroup"` "Stroke color model" / "Fill color model", four
  cells (61, 60, 60, 60 including the border): "RGB", "HSL", "HSV", "CMYK". **(Proposal)** One choice
  for both blocks, session only, starting on RGB.
- **Fields:** Value fields (`0017` look, drag, click, double-click to type, Shift coarse, Ctrl fine,
  Up and Down 1, Shift 10, Escape drops a drag, "Mixed" with no bar for a mixed selection), **76 px
  wide, three per row, 8 px apart** (x 0, 84, 168). Label one letter inside the left edge, value and
  unit at the right, 14 px tabular: R G B ("255"), H ("215°"), S L / S V and C M Y K ("40 %").
  Accessible names "Stroke red", "Stroke hue", "Stroke cyan", ... RGB, HSL and HSV fill row 1; row 2
  is reserved and empty, so changing the model moves nothing. CMYK: C, M, Y in row 1, K at x 0 to 76
  in row 2. **Conflict c83:** no reset icon on these fields. Width and Opacity reset to a default; a
  colour channel has none, the Old button is the colour's reset, and the 24 px reset slot does not
  fit 76 px fields.
- **CMYK profile (row 2, CMYK only):** profile name x 84 to 180, 12 px, ellipsis, full name and file
  name as tooltip; "No profile" in `--panel-muted-fg` when none. **Forget profile** `X` x 184 to 212
  and **Load CMYK profile…** `FileInput` x 216 to 244, U6 button look; Forget greyed "No profile
  loaded". The fields' group (`role="group"`) is named "CMYK (no profile)" or "CMYK, ISO Coated v2";
  **conflict c86**: the visible label is "No profile" beside K, the criterion's wording is the group
  name. **Gap c87 (Proposal):** the criteria have no way back to the plain formula; Forget profile is
  that way (an app setting, no undo, no arming: Load restores it). Load: the OS dialog "Load CMYK
  profile", filter "ICC profiles (*.icc, *.icm)"; a refusal ("Not a CMYK profile.", "File is too
  large.") in the refusal look of U17 in the slot; focus as U15 (Import).
- **Tab order:** saturation/value area, hue slider, model strip, the fields in reading order, Forget
  profile, Load CMYK profile… A typed value commits on Enter or Tab (criterion 84).

### U30 Threads: tooltip and the Color row (criteria 77 to 82)

- **Cell tooltip** of an entry with maker and code, three lines: the name ("Cardinal"), then muted
  the thread ("Madeira Polyneon 1147") and the hex ("#D32F2FFF"); no name: the thread then the hex.
  Accessible name "Cardinal, Madeira Polyneon 1147, #D32F2FFF". The grid itself does not change.
- **Color row:** when a selected object's paint carries a thread link, a 12 px Lucide `Spool`
  (`--panel-muted-fg`, not interactive) sits inside the hex field's right edge (8 px in; the hex
  text needs about 90 of 152 px). The hex field's tooltip and `aria-description`: "Thread: Madeira
  Polyneon 1147, Cardinal"; "Threads differ" when the selected paints carry different links or some
  none. The glyph leaves in the frame a commit drops the link (criterion 79). Old's tooltip names the
  thread it restores ("Restore #D32F2FFF, Madeira Polyneon 1147").

### U31 Empty states (criteria 41, 46; Frage 12 A)

- **No palette at all:** the chooser row shows, instead of the palette button, the muted 12 px line
  "No palettes yet." at x 0, centred in the 28 px row; New palette stays at x 216. No list, no grid,
  no "No colors in this palette." line; palette and color rows present, everything greyed "No
  palette" except New palette and Import palette… (U22 table). Tab order starts at New palette.
- **Palettes exist, none active** (after the migration, criterion 46): the palette button shows
  "No palette chosen" in `--field-placeholder`; its list works; the rest as above.
- **Active palette empty:** "No colors in this palette." at y 74 (grid top plus 4), no grid stop.
- **Deleting the active palette** makes the next one in list order active (else the previous, else
  none); focus goes to the palette button, or to New palette when none is left.
- **Keys** (additions to U11): palette button Enter, Space, Down, Alt+Down open the list; F2
  renames; Delete arms Delete palette. List as U22. Grid: Page Up, Page Down; F2 renames the entry.
  Rename color field: Enter, Tab, Escape. The Escape chain becomes: disarm, cancel a drag, close a
  rename field, close the palette list, end picking, else focus to the canvas.

## Links
Requirements: R-EDIT-017 (`docs/requirements.md`); related R-MFG-EMB-001 to
R-MFG-EMB-003, R-SYS-004
Depends on: `specs/0017-style-panel-rework/`
PR: TBD
