# Machine list and operation pill on every output page

Status: Draft (2026-12-05; criteria 1 to 14 written, Frage 517 open with default A; waits for `ux-notes.md`; small fixes, one slice each)
Priority: Should
Origin: Customer, 2026-12-05, after trying PR #573 (translated): "Generic machines cannot be deleted. Add machine should offer predefined machines (W6 EU7, Cricut Maker 3, generic HPGL, generic GRBL), so the list may be empty and the generics can be deleted. Each machine in the list should be collapsible, plus a collapse-all button on top. The operation pill on the objects is missing everywhere except laser; the hover delete works on laser but not on CNC. Make the pill and its hover delete behave the same on every output page."
Depends on: `0159` criterion 20 (Machines tab on every page kind), `0165` criterion 6 (pill remove), `0164` (pill look), `0134` (machine profiles in the library)

## User value

As a maker with one machine I want a machine list that holds only what I own, and the same operation pill on every output page, so that the Machines tab stays short and objects look and behave alike on laser, plotter, embroidery and CNC pages.

## Slices (sizes: all small fixes)

- **Slice 1: Add machine offers predefined machines** (small; criteria 1 to 5; Frage 517).
- **Slice 2: collapsible machines** (small; criteria 6 to 8).
- **Slice 3: the pill and its hover delete on every output page** (small; criteria 9 to 14).

## Acceptance criteria

### Slice 1: Add machine offers predefined machines

1. Given the Machines tab (`0159` criterion 20), then **Add machine** opens a pick of **predefined machines**, grouped by kind: laser (the built-in laser profiles), plotter (Cricut Maker 3, Generic HPGL cutter, the GPGL machines of `0159` slice 6, ScanNCut, CutcutGo Maker), embroidery (Brother W6 EU7), CNC (Generic GRBL router, and the grblHAL, Mach and LinuxCNC profiles of `0161` slice 7), plus **Blank machine** of each kind (a copy of nothing: the kind's default numbers). Picking one adds a copy as the maker's own machine, selected and open for editing, in one undo-free step like today's Add (profiles are not document state). The pick lists the same predefined set whether or not the machine is already in the list.
2. Given every machine in the list, the generic ones included, then it has **Delete**; the delete is the inline confirm of the design system (trash, row turns soft red, press again), no dialog. There is no longer a machine that cannot be deleted. (**Frage 517 A**: applies to every built-in, not only the generics; B: only the generics.)
3. Given the list is empty (all machines of all kinds deleted), then the Machines tab shows the empty state "No machines. Add machine offers the predefined ones." with **Add machine**; nothing else is lost: laser, plotter, embroidery and CNC pages keep their **stored profile copy** (ADR 0097), draw, output and open as before.
4. Given a page whose machine was deleted from the list, then its picker keeps showing that machine by name (from the page's copy) and offers **Add to my machines** next to it (Proposal); picking another machine of the family works as today. Test: delete Generic GRBL router, the CNC page still exports its G-code unchanged (golden `cnc_grbl_*.nc`).
5. Given **Add page** of a kind (Laser, Plotter, Embroidery, CNC) while no machine of that kind is in the list, then the page is created with that kind's **predefined default** (the first of the pick in criterion 1), without asking, and its copy is stored on the page; the list stays empty (Proposal, permit over refuse). Test: empty list, Add page CNC gives a CNC page with the Generic GRBL router's numbers and the list is still empty. Machines synced from other devices (`0116`) follow the usual last-write rule; a delete syncs as a delete.

### Slice 2: collapsible machines

6. Given the Machines tab, then **each machine** is a collapsible row: the closed row shows the kind icon, the name and the page-use marker (if the active page uses it); the open row shows its settings as today. Open or closed is a per-user preference per machine (not in the project, not an undo step); a new machine opens, the others keep their state.
7. Given more than one machine, then a **Collapse all** button (`ChevronsUp`, name "Collapse all", 28 x 28 as the design system's bar buttons) sits on top of the list; one press closes every row, the machine of the active page included. When all rows are closed it reads "Expand all" (`ChevronsDown`) and opens them all (Proposal). Keyboard: the rows' headers are buttons with `aria-expanded`.
8. Given a closed row, then its Delete and Copy stay reachable from the closed header (the inline delete of criterion 2); a closed list of 20 machines fits without scrolling at the default panel height of 600 px (header height at most 28 px).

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
- Reordering machines, grouping by kind with their own collapse (Later).
- New pill looks or symbols (`0164`), the pill's anchors, any change of what an operation is.
- A machine marketplace or importing vendor profiles.

## Questions for the customer

Frage 517 (MACHINE-BUILTINS): Which machines can be deleted (slice 1)
- A: **every** machine, built-in or own, can be deleted and the list may be empty; Add machine's pick offers all built-ins again.
- B: only the generic machines (Generic HPGL cutter, Generic GRBL router, and their kin) can be deleted; the named ones (W6 EU7, Cricut Maker 3 ...) stay.
- C: changes (name them).
Recommendation A (your wording: "the list may be empty"; the pick is the way back). Default if unanswered: A.

## UX notes

(filled in by ux-engineer before Ready)

## Links

Requirements: R-MFG-CUT-003, R-MFG-EMB-001, R-MFG-CNC-004 (no new row; the product owner adds rows at Ready)  PR: -
