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

Placement only, to be detailed when slice 2 starts.

- **Watts in the operation row:** a read-only 12 px muted line under the Power Value field, **"16 W of 40 W"**.
  - It uses the Chamfer depth line pattern of `bn46` 3.3: not a field and not a Tab stop, the Power field's `aria-describedby`.
  - It shows only when the active head has watts.
- **Head in the Output group:** the machine line adds the head: "**Ortur LM3** · LU3-40A 40 W · 400 × 400 mm".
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
