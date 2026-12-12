# qg91 Machine heads: UX notes

ux-engineer, 2026-12-09. Written from `specification.md` (Frage 1d73 B; z75e A and 908s answered by the customer 2026-12-10; 889b, xrkb, n9jc and 41dv at their defaults A, B, A, A), `specs/0171-machine-list-and-pills/ux-notes.md`, `specs/0160-embroidery/ux-notes.md` 22 (the Work area pick on the page), `docs/design-system.md` ("Interaction conventions": Inline delete confirm, Choice strip, No notice after a success), and the built `MachinesTab.tsx` (`MachineGroup`), `MachineBody.tsx` (`WorkAreasGroup`, `FollowBlock`), `machineFieldLines.ts`, `OutputGroup.tsx` and `OutputChecks.tsx`.

Customer rules applied:
- heads look and work like the embroidery and plotter work areas, the one list-in-a-machine that exists;
- no hint labels;
- no success notice;
- deletes are the inline delete confirm;
- nothing pops up in the panel;
- permit over refuse: a head limit warns through the existing speed check and never blocks Send.

**Numbering.** The spec's criteria use `MH`. The decisions here are **HU1 to HU12** (section 8) and the mismatches **HUX1 to HUX6** (section 9). Items marked (Proposal) are vetoable at the demo.

**No new token, no new glyph, no new component.** Every piece is a built one.

## 0. What is reused

| Part | Reused from | Change |
|---|---|---|
| Section with "+ <thing>" in its heading line; per item Name 196 + armed trash, then fields | `WorkAreasGroup` | Power and Max feed instead of Width and Height |
| Page pick under the profile pick | `MachineGroup` Work area pick (`InlinePickList`, `PICK` look) | "Head: …" |
| Page copy states "Differs from profile" (Reset) and "Not in your machines" | `MachineGroup`, `0171` | none; they cover a deleted head (HUX1) |
| Offer to update the pages after a profile edit | `FollowBlock` ("Keep pages" / "Update pages") | none |
| Speed check | `0029` checks, `OutputChecks` | the limit comes from the head |
| Warn check with a text button | `OutputChecks` | slice 2: an acting button (section 5) |

## 1. Heads in the Machines tab (criteria 1, 2, 7, 8)

### 1.1 Place (HU1)

- **Where:** in a maker's laser machine body (`MachineBody.tsx`), directly after the field lines (after Max feed, Max power and the switches) and before Motion, the place `WorkAreasGroup` takes on a plotter.
- **Not on built-in rows:** they are read-only plain lines. A predefined Ortur LM3 added through Add machine is the maker's own row and takes heads.
- **Other families:** no section in this story.

### 1.2 The heading line

- `SECTION_HEADING` **"Heads"** at the left.
- At the right, the bar `Button` with `Plus` and the label **"Head"**, as "+ Work area". Its accessible name is "Add head to Ortur LM3".
- A plain press, with no pick: nothing is prepared (no catalogue, out of scope).

### 1.3 Empty (criterion 1)

The heading line alone, with no empty text (as Work areas and Tools). The machine behaves as today.

### 1.4 A head block (criterion 2)

One `ARM_ZONE` per head, the `WorkAreasGroup` block: 4 px between lines, 8 px between heads.

| Line | Control | Look, range |
|---|---|---|
| 1 | **Name** `EntryField` 196 px, left aligned; the 28 px **trash** | 1 to 60 characters |
| 2 | **Power** `EntryField` 228 px, label "Power", unit "W", decimal | 0.1 to 1,000 W; empty allowed |
| 3 | **Max feed** `EntryField` 228 px, label "Max feed", unit "mm/min", decimal | 1 to the machine's Max feed; empty allowed |

- **Widths:** Power and Max feed each take a 228 px line. "Max feed" and "mm/min" leave too little room in a 112 px field (the `machineFieldLines.ts` rule for Default speed), and a 112 px Power beside a 228 px feed would break the column.
- **Empty field (HU2):**
  - An empty **Max feed** shows the machine's Max feed as its placeholder, for example "24,000", in `--field-derived-fg`, with the accessible description "Machine's value". That is the effective limit, not a guess.
  - An empty **Power** shows nothing, because watts are never guessed (criterion 7).
  - Clearing a field and committing stores "empty".
- **Add (HU3):** a press appends a head named **"Head 1"** ("Head 2", …, the first free number). Both numbers are empty, and the new Name field has the focus with its text selected.
  - The head is written at once, because it is valid as it stands. This differs from a maintenance task, which has no valid empty interval.
  - One undo step "Add head".
- **Edits:** commit on Enter or blur. Each is one undo step ("Edit head", or "Rename head" for the name), the same library edit path as a work area's fields.
- **Chips** (the field stays open, nothing written):
  - "Enter a name of 1 to 60 characters."
  - "Power is 0.1 to 1,000 W."
  - "Max feed is 1 to 24,000 mm/min." (the upper end is the machine's Max feed)
- **Delete (criterion 8):** the inline delete confirm of `WorkAreasGroup`.
  - It is one undo step "Delete head".
  - Names: "Delete LU3-40A 20 W" and "Press again to delete LU3-40A 20 W."
  - Unlike a work area, the last head has a trash too, because no heads is a valid state: deleting the last returns to today's behaviour.
- **Default (HU4):** the first head is the default for a new page, as the first work area is. There is no "Default" word, no star and no reorder in slice 1, matching the work areas.
- **Pages:** after any head edit, the built `FollowBlock` offers "Keep pages" / "Update pages" to the pages that use this machine, as every profile edit does (section 3).
- **Lowering the machine's Max feed** below a head's feed refuses nothing on the head. The head's effective limit is the lower of the two (HUX5), and the field keeps its number.

## 2. The head on the page (criteria 3, 4, 6)

### 2.1 Pick (HU5)

- **Where:** the Document tab's Machine group of a laser page (`MachineGroup`), directly under the profile pick row, where a plotter page shows its Work area pick.
- **Control:** `InlinePickList` in the `PICK` look, full width, closed label **"Head: LU3-40A 40 W"**.
- **Rows:** the page copy's heads in list order.
  - Each row has the name and a 12 px muted detail of what is set: "40 W · 18,000 mm/min", "20 W · 18,000 mm/min", "10 W". An empty value is left out.
  - The detail never shows the machine's value. Without a feed the row shows watts only, and with neither it is empty.
- **When shown:** whenever the page's machine copy has one or more heads, also with exactly one, because it says which limits apply. With no heads it is absent: hidden, not disabled.
- **Pick:**
  - one undo step **"Change head"** (criterion 6);
  - the time estimate, the Total and the checks redraw in the same frame;
  - a mouse pick returns the focus to the canvas, as the Work area pick does.
- **No notice** on a change, even when the speed check appears or goes.

### 2.2 What follows the head (criteria 4, 5)

- **The speed check** keeps its built text and look. The limit it quotes is the active head's effective feed.
  - It stays a warn and never blocks Send (permit over refuse).
  - The operation's Speed Value field bar keeps ending at the **machine's** Max feed (HU6): the bar is the controller's range, and the head's lower limit is a check, not a fence.
- **Nothing else changes in slice 1:** no watts shown, no material line, no G-code change (criterion 12).

## 3. Profile edits, page copies and a deleted head (criteria 8, 9)

- **A page keeps its own copy** of its machine, heads and active head included (`0171`).
- **An edit in the Machines tab** (add, rename, delete a head, change a number) is offered to the pages through `FollowBlock`:
  - **Update pages:** the page copies take the new head list. A page whose active head was deleted gets the **first remaining head**. A page whose machine lost its last head goes back to no heads, and its pick leaves.
  - **Keep pages:** the pages keep their copy. Their Machine group shows the built state row "Differs from profile" with Reset (`BookmarkCheck`), and the Head pick still lists the copy's heads.
- **Opening a project** whose page copy names a head the profile no longer has: the pick shows the copy's head by its name, and the built "Differs from profile" or "Not in your machines" row explains it. Nothing is lost (criterion 9).
- There is no new state word and no new row.

## 4. Keyboard and screen reader

- **Machines tab:** Tab order Add head, then per head Name, Power, Max feed. The trash is not a Tab stop (work area rule).
  - Accessible names: "Name", "Power, watts", "Max feed, millimetres per minute"; the empty Max feed carries the description "Machine's value, 24,000".
- **Document tab:** the Head pick is one Tab stop after the profile pick and its "…" button, before Material or Work area.
  - The list is the built `InlinePickList` (Up, Down, Enter, Escape).
- **No new shortcut.**

## 5. Slice 2 outline (no criteria yet; Frage 1d73 B, n9jc A)

**Superseded by section 12 (2026-12-12).** Kept for the history of HU7 and HU12; build from section 12.

- **Watts in the operation row:** a read-only 12 px muted line under the Power Value field, **"16 W of 40 W"**.
  - It uses the Chamfer depth line pattern of `bn46` 3.3: not a field and not a Tab stop, the Power field's `aria-describedby`.
  - It shows only when the active head has watts.
- **Head in the Output group:** the machine line adds the head: "**Ortur LM3** · LU3-40A 40 W · GRBL" (as built: the head sits between profile and dialect).
- **Mismatch (HU7):** a **warn check** in the Output group (ink with `TriangleAlert`, the built look). The design system has no amber.
  - Text: "<operation>: set for 10 W, head is 40 W." The operation name is the text button that unfolds the row, as built.
  - A trailing text button **"Scale power"** converts that operation's percentages (power × 10 / 40, capped at 100 %) in one undo step "Scale power" (Proposal: the first check button that acts instead of navigating).
  - Each operation has its own line. Ten lines or more fold into one line with "Scale all" (to be measured at slice 2).
  - "Keep" needs no button: the line never blocks. It stays until the numbers or the head match, or the maker scales.
- **Materials tab:** a saved setting shows its remembered watts as a muted detail. Scaling happens in the job, not in the library (spec out of scope: no bulk re-scale).

## 6. Texts (each at most 70 characters)

| Text | Where |
|---|---|
| "Heads"; "Head" (button), "Add head to <machine>" (name) | section, add button |
| "Head 1" | new head's name |
| "Name", "Power", "W", "Max feed", "mm/min" | field labels and units |
| "Machine's value" | empty Max feed description |
| "Head: <name>"; "40 W · 18,000 mm/min" | page pick; row detail |
| "Add head", "Edit head", "Rename head", "Delete head", "Change head" | History steps |
| "Delete <head>", "Press again to delete <head>." | trash names |
| "Enter a name of 1 to 60 characters.", "Power is 0.1 to 1,000 W.", "Max feed is 1 to 24,000 mm/min." | chips |
| slice 2: "16 W of 40 W"; "<operation>: set for 10 W, head is 40 W."; "Scale power" | outline |

## 7. Narrow width

- The body column is 228 px at every width.
  - "LU3-40A 40 W" fits the 196 px Name field at 14 px.
  - "24,000" plus "mm/min" fits 228 px.
- The Head pick's closed label ends in an ellipsis with the full name as tooltip and accessible name, as the profile pick.

## 8. Decisions for veto (Proposal)

- **HU1** Heads is a section of a maker's laser body after the field lines, in the work-area look; none on built-ins.
- **HU2** An empty Max feed shows the machine's value as a derived placeholder; an empty Power shows nothing.
- **HU3** Add head appends "Head n" with empty numbers, written at once, name focused.
- **HU4** The first head is the default, with no marker and no reorder in slice 1.
- **HU5** The Head pick sits under the profile pick in the Document tab's Machine group, shown with one head or more.
- **HU6** The Speed field's bar keeps ending at the machine's Max feed; the head limit acts through the speed check.
- **HU7** (slice 2) A head mismatch is a warn check with a trailing "Scale power" text button, not an amber line.
- **HU8** The last head can be deleted (no heads is valid).
- **HU9** Head edits go to the pages only through the built Keep pages / Update pages offer.
- **HU10** A pick change is one step "Change head" and shows no notice.
- **HU11** Row details in the pick never show the machine's value, only what the head sets.
- **HU12** (slice 2) Watts show as a read-only line under Power, "16 W of 40 W".

## 9. Mismatches for the product owner

- **HUX1 (criteria 8 and 9):** criterion 8 says deleting the active head makes the first remaining head active. But the active head lives on the page's copy, and the profile has none. Default section 3:
  - criterion 8 reads "deleting a head in the Machines tab offers Update pages; a page that follows and loses its active head takes the first remaining head";
  - a page that keeps its copy shows "Differs from profile" (criterion 9).
- **HUX2 (Design "Materials", Frage 1d73 B, n9jc A: "an amber line"):** the design system has no amber. Warnings are ink with `TriangleAlert`. Default HU7: say "a warn check" instead of "an amber line".
- **HUX3 (criterion 2, "feed 1 to the profile's range"):** default: 1 to the machine's Max feed. A later lower machine Max feed caps the effective limit without refusing the head's number.
- **HUX4 (Frage 889b A, observation for the demo; answered by the customer 2026-12-10, Frage z75e A: each page picks its head, no "Mounted" choice):** the customer said "say which one is **on the machine**". With the active head on each page, a physical swap means changing the pick on every open page.
  - Default: keep A. The pick is one press per page.
  - The "Mounted" choice in the Machines tab is not built (customer, Frage z75e A).
- **HUX5 (Design, "a field left empty means the machine's value"):** a filled head feed above the machine's own Max feed is not covered. Default: the effective limit is the lower of the two.
- **HUX6 (spec "UX notes"):** point the spec to this file. Slice 2 has no criteria yet, so section 5 is an outline.

## 10. Follow-ups outside this file (for the lead)

- **`docs/design-system.md` at acceptance:** a row "Machine heads (`qg91`)" for the section, the Head pick and the derived placeholder of an empty optional field.
- **At slice 2:** if HU7 is accepted, the "Interaction conventions" check rule gains "a check's trailing button may act (one undo step)".

## 11. Implementer checklist

- `MachineBody`: a `HeadsGroup` after the field lines for a maker's laser row, with:
  - Add head;
  - the Name + trash, Power and Max feed lines;
  - the derived placeholder;
  - the tab's `arm`;
  - undo steps.
- `MachineGroup`: the Head pick under the profile row while the copy has heads; "Change head" step.
- The speed check and the time estimate read the effective feed; the Speed bar keeps the machine's range.

---

Sections 12 to 18: slices 2 to 4 (criteria 13 to 57), ux-engineer, 2026-12-12. Checked against the built `SettingsNumberFields.tsx` (the 11 px `line` slot under a field), `OutputChecks.tsx` (one leading text button per check), `LaserSets.tsx` (`SetFields` heading line), `HeadsGroup.tsx`, `MachineBody.tsx` (section order), `MachineControls.tsx` (`JobBlock`, `Toolbar`), `InlinePickList.tsx` (detail is `shrink-0`) and `docs/design-system.md` ("Choice strip", "Value field", "Plain fields, not sliders"). Decisions continue as **HU13 to HU32**, mismatches as **HUX7 to HUX16**.

## 12. Slice 2: the head in the job (criteria 13 to 25)

### 12.1 Watts line under Power (criteria 13, 14; HU13)

- **Where:** in the operation's unfolded row and in the settings block under the list when one operation is selected, in the Power field's own column (112 px in the row, 118 px under the list), using the field's built 11 px `line` slot (`SettingsValueField`).
- **Stacking with "Material 60":** the built material line stays first, directly under the field; the watts line goes under it. Passes beside Power keeps its own material line aligned with Power's, and Speed starts under the taller column (`items-start`).
- **Look:** 11 px / 16 px, `--panel-muted-fg`, tabular: **"16 W of 40 W"**.
  - The first number is power % x head W / 100, rounded to 0.1 W, with no trailing zero and thousands separators: "2.5 W of 10 W", "1,000 W of 1,000 W" (the longest, about 95 px at 11 px, fits 112 px).
- **Live:** it follows the shown value during a drag and the active head in the same frame.
- **Absent, not reserved:** with no active head, a head without watts, or a mixed Power (several operations with different numbers) (criterion 14).
- **Not a field and not a Tab stop.** It is in the Power field's `aria-describedby`, so focus on Power reads "Power, 40 percent, 16 W of 40 W".

### 12.2 Remembered watts (criteria 15, 16)

- **Nothing shows in the operation row** for remembered watts (HU14). They surface only as the mismatch check (12.4), and match the head in every other case.
- **No notice** when a number is set or remembered.

### 12.3 Materials tab (criterion 17; HU15)

- **Where:** the set's 24 px heading line (`SetFields`: kind glyph, kind word, source at the right, trash).
- **Look:** directly after the kind word, 4 px, **"for 40 W"** 11 px `--panel-muted-fg`, `shrink-0`. The source text keeps the remaining room and keeps its ellipsis.
- **Name:** the set group's accessible name adds ", for 40 W" ("Engrave set of Ortur LM3, for 40 W").
- **A set with no watts** shows nothing. Nothing in the tab converts, and there is no button.

### 12.4 The mismatch check (criteria 18 to 22; HU7 refined, HU16 to HU18)

- **Where:** the Output group's Checks list (`OutputChecks`), warn look (ink, `TriangleAlert`, sr-only prefix as built), after the built warns, one line per mismatching operation in operation list order.
- **Line:** `[<operation>]` **": set for 10 W, head is 40 W."** `[Scale power]`
  - `<operation>` is the built leading text button: it unfolds that operation's row and focuses it.
  - **Scale power** is a second underlined text button in the same look, after the sentence, on the same text flow (it wraps with the text). It is the first check button that acts instead of navigating (HU7).
  - Watts are written as typed: "10 W", "12.5 W".
- **Tab order:** per line, the operation name, then Scale power; then the next line.
- **Scale power press:**
  - one undo step **"Scale power"**; the line leaves in the same frame; no notice (criterion 19);
  - keyboard focus moves to the next mismatch line's Scale power, else to the first button of the first remaining check, else to Send to machine;
  - a pointer press returns the focus to the canvas, as the built check buttons do.
- **Fold at 10 or more (criterion 20; HU17, Proposal):** the lines become one line:
  - `[12 operations]` **": set for other watts, head is 40 W."** `[Scale all]`;
  - "12 operations" is the leading text button: it unfolds the first mismatching operation;
  - **Scale all** scales every mismatching operation as criterion 19, in one undo step **"Scale all"**, focus as for Scale power.
  - Below 10, the single lines return.
- **"Keep" has no button** (Frage n9jc A): the line never blocks and never changes a number; it stays until the watts match or the maker scales (criteria 21, 22).
- **Head change or its undo:** lines appear, change or leave in the same frame; nothing is announced (a standing list).

### 12.5 The machine line in the Output group (criterion 23; HU18)

- The built line (`machineLineParts`): profile name in its built weight, then " · LU3-40A 40 W · GRBL" in the rest (the built line has no work area).
- The rest is cut with an ellipsis at the end; the full line is the title and the accessible text.
- Without an active head the line is as today.

## 13. Slice 3: spot size (criteria 26 to 33)

### 13.1 Spot size in the head block (criterion 26; HU19)

- **Line 4** of the head block (1.4), after Max feed: **Spot size** `EntryField` 228 px, label "Spot size", unit "mm", decimal, two decimals.
  - 228 px keeps the head block one column, as Power and Max feed.
  - **Empty** shows nothing (no placeholder): a spot is never guessed.
  - Chip: **"Spot size is 0.01 to 2 mm."** (field stays open, nothing written).
  - One undo step "Edit head"; the Keep pages / Update pages offer follows (criterion 30).
  - Accessible name "Spot size, millimetres". Tab order Name, Power, Max feed, Spot size.

### 13.2 The Head pick's row detail (criterion 26; HU20, Proposal)

- The detail adds the spot last: **"40 W · 18,000 mm/min · 0.08 mm"**; an empty value is left out, as before.
- **Fit:** that detail is about 175 px at 12 px; with the built `shrink-0` detail the name would get about 30 px. For the Head pick the name keeps at least 96 px and the **detail** is cut at its end with an ellipsis instead. The row's accessible name is "LU3-40A 40 W, 40 W · 18,000 mm/min · 0.08 mm" (the built "name, detail" form).

### 13.3 Interval and test grid defaults (criteria 27 to 29)

- **No new control and no mark.** A new Engrave, Engrave + Outline or Image shows the spot as its Interval number, an own value like any default (`0150` W8: no "came from" mark). The Test grid's Min and Max show their numbers.
- **No notice** when a default came from the spot.

## 14. Slice 4: add-ons and air flow (criteria 34 to 57)

### 14.1 The Add-ons section in the Machines tab (criteria 34, 35; HU21)

- **Where:** a maker's laser body, directly after Heads and before Motion (Proposal: heads and add-ons are both equipment on the head). No section on built-in rows or other families.
- **Heading line:** `SECTION_HEADING` **"Add-ons"** at the left; at the right the add control, an `InlinePickList` whose closed look is the bar `Button` with `Plus` and the label **"Add-on"**, name "Add add-on to Ortur LM3" (as "+ Task" in `zxzg`).
  - The list has one row, **"Air pump"**, no detail. It opens under the heading line and pushes the content (no popup).
  - **Hidden** once the machine has an Air pump, because no kind is left (at most one, criterion 34). It returns when the Air pump is deleted.
- **Empty:** the heading line alone, no empty text.
- **Pick:** appends the Air pump block with **Drive Connector hook** (Proposal: the customer's route, Frage 908s), **Default flow 100**, and as Hook the first air-pump add-on the paired connector announced (none if none). One undo step **"Add air pump"**. Focus goes to the Drive strip.

### 14.2 The Air pump block (criterion 35; HU22, HU23)

One `ARM_ZONE`, the work-area block: 4 px between lines.

| Line | Control | Look, range |
|---|---|---|
| 1 | the word **"Air pump"** 14 px ink, 196 px (no name field: the add-on has no name); then the 28 px **trash** | inline delete confirm |
| 2 | **Drive** Choice strip (`PresetStrip`), 228 px, two fixed rows: **"Controller (analog)"**, then **"Connector hook"** | about 150 px and 120 px at 14 px do not fit one 228 px row, so the strip breaks after the first cell |
| 3 | **Default flow** `EntryField` 228 px, label "Default flow", unit "%", whole | 0 to 100; 228 px because "Default flow" and "%" leave too little room in 112 px (the Default power rule of `machineFieldLines.ts`) |
| 4a | drive Controller: **Output** `EntryField` 112 px, label "Output", no unit, whole | 0 to 15 (Proposal) |
| 4b | drive Connector hook: **Hook** (below) | |

- **Hook line (HU23):**
  - **Announced:** a Choice strip, 228 px, one cell per air-pump add-on the paired connector announced (at most 2, criterion 45), the cell text the add-on id ("air"). Accessible name "Hook".
  - **Stored id not announced:** an extra last cell with the stored id, pressed, so nothing is lost; the Output check of 14.4 names the cause.
  - **None announced** (no connector address, not paired, unreachable, browser build, or an empty answer): a 20 px plain line, "Hook" left in `--panel-muted-fg`, at the right the stored id in ink if any, then **"Connect to choose"** muted ("air · Connect to choose"). The stored id stays (criterion 35).
  - **Connector predates add-ons:** the same plain line with **"Update the connector for add-ons"** instead of "Connect to choose".
- **Drive switch:** a selection is one undo step "Edit air pump". The value of the drive not shown stays in the record (Proposal; the architect confirms the record holds both, HUX12).
- **Edits:** commit on Enter or blur; each one undo step **"Edit air pump"**; the Keep pages / Update pages offer follows (criterion 37).
- **Chips:** "Default flow is 0 to 100 %." and "Output is 0 to 15."
- **Delete:** names "Delete air pump" and "Press again to delete air pump."; one undo step **"Delete air pump"**; the Add-on control returns.
- **Air assist** (the built switch in the field lines) is unchanged and stays where it is (criterion 34).

### 14.3 Air flow in the operation (criterion 36; HU24, HU25)

- **Where:** the operation's number block (unfolded row, and the settings block under the list), in the built `beside` row under Speed: after the hatch Interval when there is one, else alone at the left. Width as the half fields: 112 px in the row, 118 px under the list.
- **Control:** the settings Value field (`SettingsValueField`): label **"Air flow"**, unit "%", whole, bar 0 to 100, step 1 (Shift 10). Accessible name "Air flow, percent".
- **Shown** only while the page's machine copy has an Air pump; hidden, not disabled, otherwise.
- **Empty = the add-on's Default flow (HU25, Proposal):**
  - the field shows the Default flow number and its bar in `--field-derived-fg` (the derived placeholder look of an empty head Max feed), with the description "Add-on default";
  - a drag or a step on an empty field starts from the default and makes the number the operation's own;
  - **a cleared entry (Delete the text, Enter) returns to empty**: this is the one Value field where an empty entry is a value, because the spec gives empty a meaning (elsewhere a cleared entry keeps the number);
  - each change is one undo step **"Edit air flow"**.
- **0 %** shows "0 %" in ink (the pump stops for that operation).
- **Mixed** (several operations): as the other fields' mixed look.
- Tab order: after Speed and Interval.

### 14.4 Output checks for add-ons (criteria 39, 42; HU26)

Warn look (ink, `TriangleAlert`), standing lines in the Checks list, **no text button** (the cause is the firmware or the connector, not a place in the document):

- **"Analog air flow needs grblHAL: no flow written."** while the drive is Controller (analog) and the machine's dialect has no analog output.
- **"Air pump hook is not available on the connector: no air flow set."** while the drive is Connector hook and the paired connector's answer is known and lacks the hook id, marks it unusable, or the connector predates add-ons; also with an empty hook id.
- Not shown while no connector answer is known (no address, unreachable): Export writes the markers then (criterion 42).
- Neither blocks Send, Export or the gate.

### 14.5 Add-ons in the Connection group (criteria 43, 44, 54; HU27)

- **Where:** the Connection group, under the built connector state (`ConnectorGroup`), for every user (owner and member), read-only, no Tab stop.
- **With a non-empty answer:** a 20 px line **"Add-ons"** 12 px muted, then one plain line (`PLAIN_LINE`) per announced add-on:
  - left: the id in ink ("air");
  - right, usable: muted **"Air pump, flow"** or **"Air pump, on/off"**;
  - right, unusable: ink with `TriangleAlert` 12 px and the cause **"Hook missing"**, **"Not owned by root"**, **"Timed out"**, or the cause as the connector sends it;
  - a kind the app does not know shows its kind text as sent.
- **Empty answer:** no lines.
- **Connector predates add-ons (criterion 44):** one 12 px muted line **"Update the connector for add-ons"**, only while this machine has an Air pump with drive Connector hook (Proposal; otherwise it is noise on every older connector).
- **Failure at job end (criterion 54):** under the add-on's line a warn line (ink, `TriangleAlert`, 12 px): **"Air pump hook failed at job end: check the pump"**. It is a standing line, not announced. It leaves when the connector reports the next successful `end` or restarts (HUX11: the state comes from the connector, `adrs.md`).
- **No control** to enable, configure, install or rename a hook (criterion 43).
- **Unreachable, not paired or browser build:** no add-on lines at all (no last-known copy is kept, unlike maintenance); the Hook line reads "Connect to choose" (14.2).

### 14.5a Lost or damaged add-on data (criterion 37; HU32)

- **A page copy without an Air pump** (Update pages after a delete, or an older copy): the Air flow field is hidden; an operation's stored flow is kept and shows again when an Air pump returns. Nothing is written to the file for it.
- **"Differs from profile"** covers an add-on difference as it covers heads (criterion 37); no new state row.
- **A record or project from before:** no Add-ons, no Air flow field, today's behaviour.

### 14.6 A pause by a failed hook (criteria 52, 53; HU28)

- **State line** of the Machine controls job block, in the built alarm look (ink, `TriangleAlert`): **"Paused: Air pump hook failed (exit 1)"** or **"Paused: Air pump hook timed out"**. It is said once as an alert (the built `alerts` path).
- **Resume** is the toolbar's built Start slot named "Resume": it retries the call (criterion 53). A second failure shows the line again.
- **Owner only: "Resume without the add-on"**, an outline `Button` (bar size, `Play` 16 px), directly under the state line in the job block, left aligned, where Unlock sits for an alarm (the toolbar is full).
  - About 200 px, fits the 244 px footer.
  - One press, no arming (Proposal: the maker reads the cause on the line above); busy symbol after 150 ms; no notice.
  - After the press the line turns to Running; keyboard focus goes to Pause in the toolbar.
  - Tab order: after the state line, before the job list and the toolbar.
  - Accessible name "Resume without the air pump".
- **Member:** the button is hidden (rights are drawn, not greyed); Resume stays.
- **Stop** as built: the job stays listed for Restart from line.

## 15. Texts of slices 2 to 4 (each at most 70 characters)

| Text | Where |
|---|---|
| "16 W of 40 W" | watts line |
| "for 40 W" | Materials tab set heading |
| "<operation>: set for 10 W, head is 40 W."; "Scale power" | mismatch check |
| "12 operations: set for other watts, head is 40 W."; "Scale all" | folded check |
| "Scale power", "Scale all" | History steps |
| "Ortur LM3 · LU3-40A 40 W · GRBL" | Output machine line |
| "Spot size", "mm"; "Spot size is 0.01 to 2 mm." | head field; chip |
| "Add-ons"; "Add-on", "Add add-on to <machine>"; "Air pump" | section; add control; pick row and block word |
| "Drive"; "Controller (analog)", "Connector hook" | strip name; cells |
| "Default flow", "%", "Output", "Hook" | fields and lines |
| "Connect to choose", "Update the connector for add-ons" | Hook line, Connection group |
| "Default flow is 0 to 100 %.", "Output is 0 to 15." | chips |
| "Add air pump", "Edit air pump", "Delete air pump", "Edit air flow" | History steps |
| "Delete air pump", "Press again to delete air pump." | trash names |
| "Air flow"; "Add-on default" | operation field; its description |
| "Analog air flow needs grblHAL: no flow written." | Output check |
| "Air pump hook is not available on the connector: no air flow set." | Output check |
| "Add-ons"; "Air pump, flow", "Air pump, on/off"; "Hook missing", "Not owned by root", "Timed out" | Connection group |
| "Air pump hook failed at job end: check the pump" | Connection group |
| "Paused: Air pump hook failed (exit 1)", "Paused: Air pump hook timed out" | Machine controls state line |
| "Resume without the add-on"; "Resume without the air pump" | owner button; its name |

## 16. Decisions for veto (Proposal), slices 2 to 4

- **HU13** The watts line sits under Power in the field's `line` slot, under "Material 60" when both show; absent with no head watts or a mixed Power.
- **HU14** Remembered watts have no mark in the operation row; they show only as the mismatch check.
- **HU15** The Materials tab shows "for 40 W" after the set's kind word.
- **HU16** Scale power is a second underlined text button after the sentence; focus then goes to the next mismatch's Scale power, else the next check, else Send.
- **HU17** At 10 or more mismatches one folded line "12 operations: set for other watts, head is 40 W." with Scale all (step "Scale all").
- **HU18** The Output machine line inserts the head name between profile and work area.
- **HU19** Spot size is a 228 px line 4 of the head block; empty shows nothing.
- **HU20** In the Head pick, a long detail is cut at its end and the name keeps 96 px.
- **HU21** Add-ons sits after Heads; "+ Add-on" is a one-row inline pick, hidden while the Air pump exists.
- **HU22** The Drive strip has two fixed rows; Default flow 228 px; Output 112 px; a new Air pump starts on Connector hook with 100 %.
- **HU23** The Hook choice is a Choice strip of the announced ids (an inline list is for open-ended sets); none announced shows "Connect to choose" on a plain line.
- **HU24** Air flow is the last half field of the number block, in the `beside` row.
- **HU25** An empty Air flow shows the default in `--field-derived-fg`; a cleared entry returns to empty.
- **HU26** The two add-on Output checks have no text button.
- **HU27** The Connection group lists announced add-ons read-only; "Update the connector for add-ons" only when this machine uses a hook.
- **HU28** "Resume without the add-on" is an owner's one-press outline button under the pause line, not in the toolbar.
- **HU29** No notice anywhere in slices 2 to 4 (scaling, spot defaults, add-on edits, a skipped add-on).
- **HU30** The job-end failure line is a standing warn line in the Connection group.
- **HU31** Air pump edits are undo steps (library edits, as heads), unlike connector-held state.
- **HU32** Without an Air pump on the page copy the Air flow field is hidden and the stored flow kept; the Connection group keeps no last-known add-on list.

## 17. Mismatches, slices 2 to 4

- **HUX7 (criterion 36, "in the derived look of `0150`"):** `0150` has no derived look (its W8: no "came from the default" mark). Wording fixed in the spec to "the derived placeholder look (`--field-derived-fg`)"; look in 14.3.
- **HUX8 (criterion 26, Head pick detail):** "40 W · 18,000 mm/min · 0.08 mm" with the built `shrink-0` detail leaves the name about 30 px. Default HU20.
- **HUX9 (criterion 35, "a **Hook** pick"):** the design system keeps the inline list for open-ended sets; at most 2 announced add-ons is a Choice strip. Default HU23; "Connect to choose" stays verbatim.
- **HUX10 (criterion 42, Export "whenever the drive is Connector hook"):** a block with an empty hook id has no id for the marker. Default: no marker and the Output check of 14.4. The architect confirms in `adrs.md`.
- **HUX11 (criterion 54):** when the job-end failure line goes, and where the app reads it, is not stated. Default 14.5: until the connector reports a successful `end` or restarts; the state comes from the connector (architect).
- **HUX12 (criterion 35):** whether switching Drive keeps the other drive's value is not stated. Default: kept in the record (architect confirms the record holds both).
- **HUX13 (criterion 20):** the folded line's text is not given. Default HU17.
- **HUX14 (criterion 44):** where "Update the connector for add-ons" shows is not stated. Default HU27 plus the Hook line.
- **HUX15 (criterion 53):** where and how "Resume without the add-on" is offered is not stated. Default HU28.
- **HUX16 (criterion 13, "a read-only line under the Power field"):** the slot is shared with the built "Material 60" line. Default HU13.

## 18. Implementer checklist, slices 2 to 4

- `SettingsValueField` / `SettingsNumberFields`: a second line (the watts line) under the material line, in Power's `aria-describedby`; the Air flow field in the `beside` row with the derived empty state and "cleared entry = empty".
- `LaserSets` `SetFields`: "for 40 W" after the kind word; group name suffix.
- `OutputChecks`: an optional acting trailing button per check (`Scale power`, `Scale all`), focus rule of 12.4; the fold at 10; the two add-on checks without a button.
- Output machine line with the head name.
- `HeadsGroup`: Spot size line 4; Head pick detail truncation (`InlinePickList` option for this pick only).
- `MachineBody`: an `AddOnsGroup` after `HeadsGroup` (pick, block, Drive strip, Default flow, Output or Hook line, the tab's `arm`, undo steps).
- `ConnectorGroup`: the add-on lines, the older-connector line, the job-end failure line.
- `MachineControls` `JobBlock`: the pause line and the owner's "Resume without the add-on".
