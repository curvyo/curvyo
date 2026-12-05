# UX notes: machine list and operation pill on every output page

ux-engineer, 2026-12-05. Written for criteria 1 to 14 with Frage 517 at its default A. This file covers the Machines tab (`docs/design-system.md` row "Machines tab", amended here) and the canvas symbol pill (row "Canvas symbol pill (`0164`)"). There is no new token or colour, and no popup, hint label, success notice or toast. **(Proposal)** items carry the ids MP1 to MP9. They are vetoable at the demo (section 4).

Built state read on 2026-12-05 (`frontend/src/components/workbench/MachinesTab.tsx`):
- The tab has **one folding section per family** ("Laser · 3", fold state `sectionFolded`), each with its own "+ Machine".
- Machine rows are 40 px with two lines and their body always shown (customer 2026-11-29).
- Built-in rows have no trash.

The customer's request of 2026-12-05 ("each machine collapsible") reverses the 2026-11-29 decision "every row always unfolded".

## 1. Slice 1: Add machine and the empty list (criteria 1 to 5)

### 1.1 The list (MP1)

- **One flat list** replaces the family sections (MP1). Order:
  1. the active page's family first,
  2. then Laser, Plotter, Embroidery, CNC,
  3. within a family, as today.
- Each row's kind glyph (criterion 6) tells the families apart.
- Only enabled families are listed, as today.
- The library notices of a family ("1 machine could not be read. …") go to the top of the list, as built status lines.
- Why MP1: the sections' headers and the rows' own chevrons would be two fold levels in a 244 px column. Criterion 8's 20 rows do not fit with four section headers (section 2.3). The spec's Out of scope also puts "grouping by kind with their own collapse" in Later.

### 1.2 Top row

The top row is 28 px, the list's first line, and does not scroll with the list. It holds:
- **Add machine**: an outline text button with `Plus` and the label "Add machine", 28 px high, left.
- **Collapse all** / **Expand all** (section 2.2), right.

### 1.3 The predefined pick (criterion 1)

**Add machine** opens an inline list under the top row: the `InlinePickList` look, full width, no popup.
- **Group headings**: one per enabled family, page's family first. A heading is 24 px with the family's kind glyph 16 px and the word "Laser" / "Plotter" / "Embroidery" / "CNC", 12 px semibold `--panel-muted-fg`. Headings are not rows (the Library tree's group heading look). Arrows skip them.
- **Rows**: 28 px; name left, detail right in 12 px muted (the machine's line 2, "600 x 400 mm · GRBL"). The family's predefined machines come in the order of criterion 1.
- **Blank row**: last in each group, "Blank <kind> machine" with the detail "Default numbers".
- The pick lists the same set whether or not a machine is already in the list. It shows no "added" mark (criterion 1).
- **Keys and pointer**:
  - Enter, Space or a press picks.
  - Escape closes and returns focus to Add machine.
  - Tab leaves and closes.
- **A pick** adds the copy as the maker's own machine:
  - the row is open and scrolled into view,
  - its Name field is open in rename (built "+ Machine" behaviour, UX unify 4.2),
  - with "<name> 2" when the name is taken.
- No notice follows a pick.
- **Component change**: `InlinePickList` gains a non-selectable heading row kind. That is the only component change.

### 1.4 Delete on every row (criterion 2, Frage 517 A)

- Every row, built-in or own, carries the trash. It is the Inline delete confirm, as own rows have today:
  - the row turns `--destructive-soft` and the trash a filled `--destructive` square,
  - the armed name is "Press again to delete Generic GRBL router. Pages keep their copy.",
  - the 400 ms guard and the 4 s timeout apply, Escape disarms, and `Delete` on the focused header arms it.
- Built-in rows keep everything else as built: no rename, no sync toggle, and a body of plain lines.
- **Undo:** deleting an own machine stays one undo step, as built. Deleting a built-in hides it for good: it joins the synced hidden set of ADR 0101 (Proposed, `needs-customer`), which has no un-hide.
  - That delete is therefore not an undo step; the armed second press is its only guard.
  - Ctrl+Z after it does not bring the row back, and no notice says so.
  - The way back is Add machine, which adds an own copy with the same numbers (MM6).

### 1.5 Empty list (criterion 3)

- The top row with **Add machine** stays, without Collapse all.
- Under it, 24 px down, "No machines." in 14 px `--panel-muted-fg` (MP2).
- Nothing else changes in any page or tab.

### 1.6 A page whose machine was deleted (criterion 4)

- The Document tab's Machine group keeps the machine's name on the profile button, from the page's copy.
- It shows the **built** state row "Not in your machines" with **Save as machine** (`BookmarkPlus`), unchanged (MP3). This is ADR 0101 §5's "Add to my machines" path, today's Save as profile: a built-in id gets a fresh UUID.
- The picker lists the other machines of the family as today.

### 1.7 Add page with no machine of the kind (criterion 5)

- No change in the UI: the page appears as Add page makes it today. Its picker shows the predefined default's name with the state row of 1.6.

## 2. Slice 2: collapsible machines (criteria 6 to 8)

### 2.1 Machine row

**Closed header**, 28 px (`pointer-coarse` 36 px), left to right:
- the **chevron** button: `ChevronRight` closed, `ChevronDown` open, 16 px glyph, 24 x 28. It is the row's toggle: `aria-expanded`, `aria-controls` the body, name "<name>".
- the **kind glyph**, 16 px `--panel-muted-fg`.
- the **name**: 14 px, one line, ellipsis, full name in the tooltip. This is the built name button and keeps its built input:
  - double-click renames,
  - F2, Ctrl+D, S and Delete work as built,
  - **Right** opens the row and **Left** closes it (the tree convention).
- the **page-use marker** (MP4): a 6 px `--editor-accent` dot, only on the row of the machine the active page uses. Its name is "Used by this page" (in the header's accessible name, not a tooltip label).
- **Duplicate** (`Copy`), the sync toggle (own rows), the trash (every row): 28 px buttons as built.

**The rest of the row:**
- **Line 2** ("600 x 400 mm · GRBL") leaves the header. It is the first line of the open body (12 px muted). It is also in the closed header's accessible name, "<name>, 600 x 400 mm · GRBL" (MP5).
- **Open** shows the built body unchanged.
- Opening or closing is instant, with no animation.
- A single press on the name does not toggle (MP6). This avoids a double-click toggling twice before it renames.
- **Stored state**: open or closed is stored per machine id in `curvyo.machine-rows-open`. It is not in the project and not an undo step. A missing entry means closed, except:
  - a machine added by Add machine or Duplicate starts open,
  - the "…" request from the Document tab's Machine group (built `requestRow`) opens its row and focuses its header.

### 2.2 Collapse all / Expand all (criterion 7)

- It is a 28 x 28 icon button at the right of the top row, the bar button look, shown while the list has **more than one** machine:
  - while any row is open: `ChevronsUp`, name and tooltip "Collapse all"; one press closes every row;
  - while every row is closed: `ChevronsDown`, "Expand all"; one press opens them all.
- The focus stays on the button; its glyph and name change in place.
- Pressing it disarms an armed trash (the Inline delete confirm rule "expand or collapse").

### 2.3 Fit (criterion 8)

- The top row is 28 px, plus a 4 px gap, plus 20 closed headers of 28 px: 592 px.
- That fits a 600 px **list body**. It does not fit a 600 px panel, which also holds the tab's header row (mismatch MM3).
- A closed header keeps Duplicate and the trash (criterion 8). Rename of a closed row is F2 or a double-click on the name.

## 3. Slice 3: the pill and its hover delete on every output page (criteria 9 to 14)

The pill is one look on Laser, Plotter, Embroidery and CNC pages. The design-system row "Canvas symbol pill (`0164`)" is amended from "Laser page" to "every output page".

| Item | Rule |
|---|---|
| Place, size, padding, collisions | As the row: 22 px high, 16 px cells 4 px apart, 6 px above the object, at the corner while it shows handles. Identical on every kind |
| Symbols | The Select bar's kind glyph of each operation the object is in (`OperationGlyphs.tsx` / `operation_symbol.rs`: cut, score, draw, the stitch kinds, the mill kinds, Lettering of `0160` slice 17), one cell per operation, in the operations' list order |
| Inherited | An object in an operation through its group: the cell in the inherited look of the laser page, never an ×. This also covers an object in an operation through a pick |
| Hover delete | Select tool only: an ink × in a removable cell under the pointer; a press arms (`--destructive` ground, white ×); a second press removes, one step "Remove from <name>"; leaving the cell, Escape or a press elsewhere disarms. Same on every kind |
| Views | Drawn in the Operations view and hidden in the Toolpath view, on every kind as on the laser page today |

No new state, no new text, no format change. Diagnosing why a kind fails today is the plan's first task (criterion 13), not the UX notes'.

## 4. Decisions for veto (Proposal)

- **MP1** One flat list ordered by family (the page's first) replaces the folding family sections; the kind glyph on each row.
- **MP2** The empty state reads only "No machines." with Add machine above it.
- **MP3** A page whose machine was deleted reuses the built "Not in your machines" / Save as machine row.
- **MP4** The page-use marker is a 6 px accent dot.
- **MP5** Line 2 moves from the header into the open body.
- **MP6** The chevron toggles, and so do Right and Left on the name; a press on the name does not.
- **MP7** Machines added by Add machine or Duplicate start open; all others start closed.
- **MP8** One Add machine at the top with a grouped pick replaces each section's "+ Machine".
- **MP9** The pick's group headings are a new non-selectable row kind of `InlinePickList`.

## 5. Mismatches for the product owner

- **MM1** (criterion 3): "No machines. Add machine offers the predefined ones." is an operating tip, which the customer rule of 2026-10-16 forbids. Proposal MP2.
- **MM2** (criterion 4): "Add to my machines" exists as the built "Not in your machines" state with **Save as machine**. Proposal MP3: reuse it, no new wording.
- **MM3** (criterion 8): 20 closed rows fit a 600 px list body (592 px), not a 600 px panel with its header. Proposal: read "list body of 600 px".
- **MM4** (Out of scope, "grouping by kind with their own collapse (Later)"): grouping with collapse is built (per-family sections). MP1 removes it. The criterion's kind icon per row fits the flat list.
- **MM6** (criterion 2 with ADR 0101): an own machine's delete is undoable, but a built-in's is not, because the hidden set only grows. The armed confirm is the guard, and Add machine the way back. If the customer expects Ctrl+Z to restore it, the ADR needs an un-hide.
- **MM5** (criterion 6, "a new machine opens, the others keep their state"): it holds. A machine never seen before starts closed (MP7), so the list stays short after an update.

## 6. Implementer checklist

- Flat list, top row (Add machine, Collapse all / Expand all), grouped pick with heading rows, Blank rows.
- Trash on built-in rows; the empty state.
- Row header 28 px: chevron toggle, kind glyph, name, page-use dot, Duplicate, sync, trash; Right and Left; stored open state; open on add and on the "…" request.
- Pill and hover delete on all four kinds from one code path; tests per kind as criteria 9 to 12.
