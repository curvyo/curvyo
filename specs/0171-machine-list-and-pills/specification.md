# Machine list and operation pill on every output page

Status: Ready (2026-12-05; criteria 1 to 14, UX notes MP1 to MP9 and the architect note ML1 to ML6 with ADR 0101 in, their findings and mismatches applied; Frage 517 A answered by the customer 2026-12-05; Fragen 522 and 523 are open with defaults, see below. Slices 1 to 3 may be built before the answers: they depend only on the defaults, which are safe; small fixes, one slice each)
Priority: Should
Origin: Customer, 2026-12-05, after trying PR #573 (translated): "Generic machines cannot be deleted. Add machine should offer predefined machines (W6 EU7, Cricut Maker 3, generic HPGL, generic GRBL), so the list may be empty and the generics can be deleted. Each machine in the list should be collapsible, plus a collapse-all button on top. The operation pill on the objects is missing everywhere except laser; the hover delete works on laser but not on CNC. Make the pill and its hover delete behave the same on every output page."
Depends on: `0159` criterion 20 (Machines tab on every page kind), `0165` criterion 6 (pill remove), `0164` (pill look), `0134` (machine profiles in the library)

## User value

As a maker with one machine I want a machine list that holds only what I own, and the same operation pill on every output page, so that the Machines tab stays short and objects look and behave alike on laser, plotter, embroidery and CNC pages.

## Slices (sizes: all small fixes)

- **Slice 1: Add machine offers predefined machines** (small; criteria 1 to 5; Frage 517 A answered; depends on the default of Frage 523, A: the synced hidden set of ADR 0101; safe because a later B or C changes where the hidden set is kept, not what the maker sees on this device).
- **Slice 2: collapsible machines** (small; criteria 6 to 8; depends on the default of Frage 522, A: the flat list; safe because B only puts the family sections back around the same rows).
- **Slice 3: the pill and its hover delete on every output page** (small; criteria 9 to 14; no open Frage).

## Acceptance criteria

### Slice 1: Add machine offers predefined machines

1. Given the Machines tab (`0159` criterion 20), then **Add machine** opens a pick of **predefined machines**, grouped by kind: laser (the built-in laser profiles), plotter (Cricut Maker 3, Generic HPGL cutter, the GPGL machines of `0159` slice 6, ScanNCut, CutcutGo Maker), embroidery (Brother W6 EU7), CNC (Generic GRBL router plus Blank CNC machine; the dialect is chosen in the machine's own settings, grblHAL, Mach or LinuxCNC as a field of a CNC machine of `0161` slice 7, not a separate profile; **Proposal**, corrected 2026-12-05 after the tester's finding, vetoable), plus **Blank machine** of each kind (a copy of nothing: the kind's default numbers). Picking one adds a copy as the maker's own machine **with a new id** (never the live built-in; ADR 0101 ML2), selected and open for editing, in one undo-free step like today's Add (profiles are not document state). The pick lists the same predefined set whether or not the machine is already in the list; a page whose stored copy still carries the built-in's id keeps the state of criterion 4 until the copy is picked again.
2. Given every machine in the list, the generic ones included, then it has **Delete**; the delete is the inline confirm of the design system (trash, row turns soft red, press again), no dialog. There is no longer a machine that cannot be deleted. Deleting an own machine is one undo step as today; deleting a built-in hides it for good on every device (the synced hidden set of ADR 0101, **Frage 523**, default A), so it is not an undo step: the armed second press is its guard, Ctrl+Z does not bring it back and no notice says so, and Add machine is the way back (UX MM6). (**Frage 517 A, answered by the customer 2026-12-05**: applies to every built-in, not only the generics; the list may be empty.)
3. Given the list is empty (all machines of all kinds deleted), then the Machines tab shows its top row with **Add machine** and under it the plain state "No machines." (no operating tip, UX MM1, MP2); nothing else is lost: laser, plotter, embroidery and CNC pages keep their **stored profile copy** (ADR 0097), draw, output and open as before.
4. Given a page whose machine was deleted from the list, then the Document tab's Machine group keeps showing that machine by name (from the page's stored copy) with the built state row "Not in your machines" and its **Save as machine** button (no new wording, UX MM2, MP3; a built-in's copy gets a fresh id, ADR 0101); picking another machine of the family works as today. Test: delete Generic GRBL router, the CNC page still exports its G-code unchanged (golden `cnc_grbl_*.nc`).
5. Given **Add page** of a kind (Laser, Plotter, Embroidery, CNC) while no machine of that kind is in the list, then the page is created with that kind's **predefined default** (the first of the pick in criterion 1), without asking, and its copy is stored on the page; the list stays empty (Proposal, permit over refuse). Test: empty list, Add page CNC gives a CNC page with the Generic GRBL router's numbers and the list is still empty. Machines synced from other devices (`0116`) follow the usual last-write rule; a delete syncs as a delete, for a built-in through the hidden set of ADR 0101 (**Frage 523**); a device on an older build still shows the built-ins.

### Slice 2: collapsible machines

6. Given the Machines tab, then it is **one flat list** with no family sections (order: the active page's family first, then Laser, Plotter, Embroidery, CNC; **Frage 522**, default A; UX MP1) and **each machine** is a collapsible row: the closed row is a 28 px header with the chevron toggle (`aria-expanded`), the kind icon, the name and the page-use marker (a 6 px accent dot on the machine the active page uses), and keeps Duplicate, the sync toggle of own machines and Delete; the machine's line 2 ("600 x 400 mm · GRBL") is the first line of the open body and part of the header's accessible name; the open row shows its settings as today. Open or closed is a per-user preference per machine (not in the project, not synced, not an undo step). A machine added by **Add machine** or **Duplicate**, and the one the Document tab's "..." asks for, **opens**; every other machine starts **closed**, one never seen before (after an update, or from sync) included, so the list stays short, and then keeps its state (UX MP7, MM5).
7. Given more than one machine, then a **Collapse all** button (`ChevronsUp`, name "Collapse all", 28 x 28 as the design system's bar buttons) sits in the top row of the list, right of Add machine, and shows while there is more than one machine; one press closes every row, the machine of the active page included. When all rows are closed it reads "Expand all" (`ChevronsDown`) and opens them all (Proposal). Keyboard: the rows' headers are buttons with `aria-expanded`.
8. Given a closed row, then its Delete and Copy stay reachable from the closed header (the inline delete of criterion 2); a closed list of 20 machines (top row 28 px, a 4 px gap, 20 headers of 28 px: 592 px) fits without scrolling in a **list body** of 600 px, the panel below the tab's header row (UX MM3; the panel itself is taller than 600 px for it).

### Slice 3: the pill and its hover delete on every output page

Facts for the build (verify first; do not trust this list): the customer sees the pill only on laser pages; the lead reports that CNC pages draw it but the hover delete does not reach it. The pill and the delete live in `curvyo-editor-wasm/src/session/operations/` (`look_overlay.rs`, `pill_remove.rs`, `family_look.rs`); `pill_remove.rs` removes an object only from an operation that holds it **by its own key**.

9. Given a page of each kind (Laser, Plotter, Embroidery, CNC) with an object assigned to an operation, then the object shows the **operation pill** (`0164`, `0165`, `0166`) with one symbol per operation it belongs to: the symbol of the operation's kind (the cut, draw, stitch and mill glyphs of each family's Select bar), in the same place, size, padding and collision rules on every kind. Test per kind: a rectangle assigned to one operation draws one pill cell; assigned to two, two.
10. Given the **hover delete** (`0165` criterion 6) on a pill symbol of any kind, then the pointer over a cell whose operation holds the object by its own key shows the ×, a press arms it, a second press removes the object from that operation in one undo step "Remove from `<name>`"; leaving the cell, Escape or a press elsewhere disarms it. It works identically on all four kinds; a symbol whose operation holds the object only through its group or a pick is not removable and shows no ×, on every kind alike. Test per kind, the same five steps (hover, press, press, undo, redo).
11. Given an object that belongs to an operation through its parent group, then the pill shows the symbol in the "inherited" look as on the laser page today, with no ×, on every kind (a build finding if a kind differs).
12. Given the Operations view and the Toolpath view (`0159`, `0160`, `0161` criteria 23 to 30 area), then the pill is drawn in the Operations view on every kind and follows the setting of the laser page (shown with its own look, hidden in the Toolpath view as on laser pages today). Test: switch views on each kind.
13. Given the pill code, then **one implementation** serves all kinds (`pill_remove.rs` and the draw path take the page's operations through the family-neutral operation list, never a kind-specific branch); the plan's first task lists which kinds fail today and why (the customer's report: all but laser).
14. Given this slice, then the project format does not change (the pill is a view).

## What changes accepted behaviour

- Built-in machines can be deleted and the list may be empty (criteria 2 and 3); until now at least the generic ones stayed. `0159` criterion 20's "delete" now applies to every row.
- The pill and its hover delete exist on every output page kind (criteria 9 and 10); `0165` criterion 6 spoke of the laser page only.

## Out of scope

- Restoring deleted built-ins by a separate "Restore defaults" button (Add machine is the way back).
- Reordering machines. Grouping by kind with their own collapse: the built family sections give way to the flat list of criterion 6 (Frage 522 A; with B they stay and the fold per row goes inside them).
- New pill looks or symbols (`0164`), the pill's anchors, any change of what an operation is.
- A machine marketplace or importing vendor profiles.

## Questions for the customer (517 answered; 522 and 523 open, defaults apply)

Frage 517 (MACHINE-BUILTINS): Which machines can be deleted (slice 1)
- A: **every** machine, built-in or own, can be deleted and the list may be empty; Add machine's pick offers all built-ins again.
- B: only the generic machines (Generic HPGL cutter, Generic GRBL router, and their kin) can be deleted; the named ones (W6 EU7, Cricut Maker 3 ...) stay.
- C: changes (name them).
Recommendation A (your wording: "the list may be empty"; the pick is the way back). Default if unanswered: A.
**Answered: A (customer, 2026-12-05).**

Frage 522 (MACHINE-LIST-FLAT): One flat machine list or the family sections with a fold per row (slice 2), and one word in the CNC Pocket
- A: **one flat list** of all machines, the active page's family first, a kind glyph on each row, one Add machine at the top with the predefined machines grouped by kind, and a fold per row with Collapse all (criteria 1 to 8). Today's family sections (Laser, Plotter, Embroidery, CNC, each with its fold and its own "+ Machine") go.
- B: keep the family sections and add the fold per row inside them; 20 closed rows then no longer fit a 600 px list body without scrolling (four section headers more), and criterion 8 is reworded.
- C: changes (name them).
Also decided here, with A or B: the CNC Pocket's built Depth line "3 passes" (it counts step-down levels) reads **"3 levels"** (`0161` UX N59), because slice 15 gives "passes" the meaning of tool passes (the Passes list). Say so in C if you want to keep "3 passes" (the list is then called "Tool passes").
Recommendation A (one fold level in a 244 px column; the customer rule of consistency). Default if unanswered: A, with the rename.

Frage 523 (MACHINE-DELETE-SYNC): What deleting a built-in machine does on your other devices (slice 1, ADR 0101; persistence and sync is the customer's call)
- A: a deleted built-in is hidden **on all your devices** (a synced set that only grows, ADR 0101); Add machine brings it back as an own copy; a device on an older build still shows it.
- B: hidden **on this device only**; each device deletes its own built-ins (nothing new is synced).
- C: built-ins are **copied into your library as ordinary machine records** the first time they are used or at first start; a delete is then an ordinary synced and undoable delete (a bigger change: every device gets the copies).
Recommendation A (criterion 5 already says "a delete syncs as a delete"; no new record kind). Default if unanswered: A.

## UX notes

See [`ux-notes.md`](ux-notes.md) (mismatches MM1 to MM6 applied 2026-12-05: criteria 1 to 8 reworded; the architect findings 1 to 3 applied in criteria 1, 2 and 5).

## Links

Requirements: R-MFG-CUT-003, R-MFG-EMB-001, R-MFG-CNC-004 (no new row; the product owner adds rows at Ready)  PR: -
