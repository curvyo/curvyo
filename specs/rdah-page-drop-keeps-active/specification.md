# Page drop keeps the active page: dropping an object on another page never activates it

Status: Done (PR pending)
Priority: Should
Origin: Customer (2026-12-07, Frage jnhh PAGE-DROP-ACTIVE, answer B, translated: dropping an object on another page must never make that page active; the active page stays). Related: `0059`, `0098` criterion 23, `0106` criterion 2, `0165` criterion 3, `0061`.

## User value

As a maker who moves things between pages I want the active page to stay where I set it however an object reaches another page, so that the tools, tabs and rulers do not change under my hands and every way of moving behaves the same.

## What exists today (read-only reading of `curvyo-editor-wasm/src/session`, 2026-12-07; the tester confirms each line by test before the fix)

The rule is inconsistent: some paths activate the target page, some keep the active page.

- **Activate today (the defect):** the drop of a **linked clone** (move or copy mode, `clone_drop.rs` `place_linked_clones`, `select.rs` release via `clone_drop_target`) calls `activate_page_in_place(target)`; a drop of a **sketch row** or **page row** onto a page (`row_drag.rs`: clone of a sketch, `Place page` onto a laser page) activates the page in place; **Place on laser** (`place_on.rs`) activates the laser page **with a pan** (`activate_page`); a **library import** drop onto a slot (`0165` criterion 4) switches the page in place.
- **Keep the active page today:** a plain drag-release of an ordinary object over another page, an arrow-key nudge, Align and Distribute (they act on the active page's objects, `0061` criterion c14, c15), numeric position fields, and undo and redo (the active page is ephemeral and not a history step, `0059` criterion 13). Paste lands on the active page.
- The accepted specs that say "a drop activates the page in place": `0098` criterion 23 and `0165` criterion 3 (changed here, see below).

## Acceptance criteria

The rule: **the page that was active before the gesture is the active page after it**, the view does not move (`0098` criterion 23 stays for what it says about the view), and the dropped or moved objects are selected as before. Ownership of an object (which page it belongs to by position, `0059`) is unchanged: the object still belongs to the page it lies on.

1. Given an ordinary object dragged by the Select tool and released over another page's frame, then the active page, the tool rail and the open tab are the same as before the drag (test: active page id before and after, with two pages of different kinds).
2. Given a **linked clone** dragged onto another page in move or copy mode and released, then the clone lands there and the active page is unchanged (today it activates the target; `clone_drop.rs`, `select.rs`).
3. Given a **sketch row** or a **page row** (Place page) dragged from the page list onto a page and released, then the clone or placed page lands there and the active page is unchanged (today it activates the target; `row_drag.rs`).
4. Given **Place on laser** (`0093` criteria 5 and WB-PLACE-DEFAULT A) and **Place clone on** (`0099` criterion 11), then the clones land on the target page and the active page is unchanged and the view does not pan (today `place_on.rs` activates with a pan). A button on the target's own row is not a drop: it may follow the explicit pick rule of `0098` criterion 24 only where the button's own label says it opens that page.
5. Given a **library drop** onto a slot of another laser page (`0165` criterion 4), then the copies land there and the active page is unchanged.
6. Given **arrow-key nudge**, **Shift+arrow** and **Alt+arrow** moving the selection so that it crosses into another page's frame, then the active page is unchanged (as today; pinned by a test so it stays).
7. Given **paste** (Ctrl+V, `0175`) with the pointer over another page or the selection last used there, then the paste lands on the **active** page as today and the active page is unchanged; Paste in place and Duplicate behave the same.
8. Given **Align and Distribute** (`0061`) that moves objects onto or across another page, then the active page is unchanged; the reference is the active page as accepted (`0061` c14, c15).
9. Given the **numeric position** fields (X, Y in the Select bar and the Transform fields) set so that the object lies on another page, then the active page is unchanged.
10. Given **undo and redo** of any step of criteria 1 to 9, then the active page is the one active at that moment (the active page is not a history step, `0059` criterion 13), the selection is restored as before, and the view does not move.
11. Given a drop of several objects across more than one page, then the active page is unchanged and the notice rules of `0165` stay as they are.
12. Given an **explicit page pick** (a row of the page list, `Ctrl+Page Down` and `Ctrl+Page Up`, double-click or Enter on an out-of-context object, a page command: `0098` criteria 8 and 24, `0106` criteria 13 to 16), then the active page changes as accepted; only drops and moves of objects are affected by this story.
13. Given the nine landing paths of criteria 1 to 9, then **one** test table walks every path and asserts "active page id unchanged and view matrix unchanged (tolerance 0)", so a new path added later cannot activate silently. No path calls `activate_page` or `activate_page_in_place` except the explicit picks of criterion 12 (a grep-style test or a single function through which landing code passes; the implementer chooses).
14. Given thread CPU time (`CLAUDE.md` §5), then none of the paths costs more than before (no budget change).

## Changes to accepted specs

- `0165` criterion 3 ("Linked clone dropped on a laser page keeps the view", and its criterion 4 note "switches the page in place, as every drop") is amended: the view stays **and the active page stays**; the in-place switch is gone.
- `0098` criterion 23 names "a drop onto it" as canvas work that activates a page in place: the drop is removed from that list; a press on empty canvas inside a frame still activates it in place.
- `0099` criteria 8 and 11 (clone drop and Place clone on) gain "the active page stays".
- Each edit is a one-line note in the three specs, in the same PR as the fix.

## Out of scope

- Changing which page an object belongs to, how the owner page is found, or page ownership itself (`0059`).
- Any change to a press on an object or on empty canvas (`0106` criterion 2, `0098` criterion 8).
- Selecting the dropped objects on the target page's tabs (the active tabs stay).

## UX notes

None (removes a switch; no new UI). The architect is not needed: no crate, API or format change.

## Links

Requirements: R-EDIT-012
Code read: `curvyo-editor-wasm/src/session/{clone_drop,select,row_drag,place_on,pages}.rs`
PR: none yet
