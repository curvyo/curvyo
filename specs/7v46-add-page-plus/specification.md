# Add page by a plus on the canvas, and a moved image on a laser page moves with its frame

Status: In progress
Priority: Should
Origin: Customer (2026-12-16, translated). Request 1: next to the last page on the canvas, at the place where the next page would hypothetically appear, show a plus sign; a click lets me pick which kind of page to add. Request 2 (bug): when I move a photo on the laser page, only the red frame moves during the drag, not the picture; on the drawing page the picture moves with it.

Feedback 2026-12-17 (translated, after trying PR #718): "The plus is still too small, and the page kinds could be listed directly below it, there is room there. I do not like the menu that opens. You cannot choose the machine well, and you cannot change it well on the page afterwards. A delete-page armed button at the page title would be cool. Likewise renaming." Criteria 29 to 50 answer it; the popup picker (criteria 6 to 9) is replaced and Frage b84g is superseded.

Both requests ship in one PR. Choices marked **(Proposal)** are the product owner's and vetoable at the demo.

## User value

As a maker working on the canvas I want to add the next page where I am looking, at the place it will appear, so that I do not go to the Document tab and back.

As a maker placing a photo on a laser page I want to see the picture move under my pointer, so that I can put it exactly where it should burn.

**What other tools do.** Inkscape adds pages from the Page tool or a dialog, never from a mark on the canvas; Affinity and Illustrator offer artboards from a tool or a panel. Figma and Miro show a "+" at the edge of the last frame or board. We follow that: the plus sits where the page will be, so the result is predictable.

## What changed after the demo (2026-12-17)

The plus is larger and the kinds stand as a list under it, on the canvas, in the empty slot (no menu). The machine is visible and pickable when a machine page is added, and the page label on the canvas gets a machine pill, Rename and an armed Delete. Replaced criteria stay in place, struck through in words ("Replaced by ..."), so the numbers of the image-drag criteria do not move.

## Words used below

- **Add page slot:** the rectangle where Add page puts the next page, `add_page_origin` (`curvyo-document-core/src/pages.rs`, `specs/0109-page-autolayout` criterion 29) for a page of the size of the last page in the list.
- **Add page list:** the visible column of kinds under the plus (criteria 29 to 36); it replaces the picker.
- **Page label:** the screen-sized label above each page frame on the canvas (`PageFrames.tsx`, `0098` criterion 6): name, kind chip, view toggles.
- **Kind:** Drawing, Sketch or Laser, from the workbench registry (`specs/0098-page-kinds` criterion 18).

## Acceptance criteria

### The plus

1. Given a project with one or more pages, then the canvas shows one plus sign, centred in the Add page slot, as a screen-constant control (**amended 2026-12-17:** 64 px, 72 px on a coarse pointer, Proposal, was 40 px; exact look in the UX notes) with the accessible name "Add page". It is drawn on the canvas layer only: it is not an object, is not selected, is not in the page list, and is not part of the document.
2. Given pages laid out in a row, a grid, or a row that has wrapped (`0109` criterion 29), then the plus sits exactly where the page added now would appear: its centre equals the centre of the slot Add page uses (test with 1, 2, 8 pages, and a case where Add page starts a new row). While the Add page list shows (criterion 29) the plus and the list are one block centred in the slot, so then the plus is centred on the slot horizontally only (UX notes §1.5).
3. Given a page that is added, resized, deleted, reordered or dragged (`0109`), or an undo or redo of these, then the plus is at the new slot in the next frame and never overlaps a page.
4. Given the slot lies outside the visible view, then the plus is not drawn there and nothing else changes (no edge arrow; Proposal). The plus is `min(64 px, the slot's shorter side on screen)` (72 px on a coarse pointer; amended 2026-12-17) and never grows with zoom-in; given the view is zoomed out so far that this is under 24 px, the plus is not drawn, so it never covers a neighbour page (UX notes §1.1).
5. Given the plus under the pointer, then the cursor is a pointer and a tooltip reads "Add page". Given the Select tool or any drawing tool is active, then a press on the plus (while the list is hidden, criterion 36) fits the view to the slot and does not start a drag, a selection rectangle or a drawing stroke.

### The picker (replaced 2026-12-17)

6. **Replaced by criteria 29 to 31.** (Was: a press on the plus opens a small popup picker listing the kinds.)
7. **Replaced by criterion 33.** (Was: keyboard use of the popup: Tab or arrows, Enter or Space, Escape, press outside.)
8. **Replaced by criterion 34.** (Was: the popup stays attached while panning or zooming, closes when another page becomes active.)
9. **Kept, moved to criterion 32.** (The kind remembered in `curvyo.addPage.kind` is focused first and stored on a pick.)

### The Add page list and the machine (new 2026-12-17)

29. Given the plus is drawn and the slot has room for the list (criterion 36), then directly under the plus, inside the slot rectangle and on the canvas layer, a visible list shows one row per kind registered in the workbench registry, in registry order, each row with the kind's glyph and word as in `0098` criterion 6 (Drawing, Sketch, Laser, and the Plotter, Embroidery and CNC kinds of `0159` when their workbenches are on). No press is needed to see it; nothing opens. The list is the same list as the panel's Add page group offers (same source; a kind that group does not offer is not here). Rows are screen-sized (36 px high, 44 px on a coarse pointer, 176 px wide, Proposal; exact look in the UX notes), the list is not an object, not selected, not in the page list and not in the document (as criterion 1).
30. Given the list, then it moves with the plus and the slot: after a pan, a zoom, an add, a resize, a delete, a reorder, a drag or an undo or redo it is under the plus at the new slot in the next frame (as criteria 2 and 3), and never overlaps a page.
31. Given a press (or Enter or Space) on a kind row, then a page of that kind is added at the slot with the same command as before (`add_page_of_kind`), exactly as criteria 10 to 14 say; a kind without a machine is added at once, in one click.
32. Given the list, then the kind remembered from the last Add page on this computer (`curvyo.addPage.kind`) is the first one focused by the keyboard and is marked (check or accent edge, UX notes); a pick stores the kind the same way, so the panel's group preselects it next time (the old criterion 9).
33. Given the list used without a pointer, then the plus is one Tab stop and the list is a second, single roving Tab stop (Tab goes plus, then the list, entering on the marked kind of criterion 32; not one Tab stop per row), Up and Down arrow keys move between kind rows, Enter or Space picks, and each row has the accessible name "Add <kind> page" (a machine row, criteria 37 to 39, "<kind> machine: <name>"). The list is a `role="group"` named "Add page". There is no popup, no focus trap and nothing to close; Escape does nothing here except disarm or close an open machine list (criterion 37).
34. Given another page becomes active or the maker pans or zooms, then the list stays as it is (it belongs to the slot, not to a page); an open machine list inside it (criterion 37) closes when another page becomes active, not on pan or zoom.
35. Given the Radix dropdown picker of PR #718, then it is gone from the code (no `DropdownMenu` in `AddPagePlus.tsx`), and nothing else in the app loses a dropdown because of it.
36. Given the slot on screen is smaller than the list needs (the plus, a 4 px gap, the list box's 6 px border and padding, 36 px per kind, 24 px per output kind for its machine line, and 84 px reserved for an open machine list: at most 176 x (plus + 4 + 6 + 36 x kinds + 24 x output kinds + 84) px, with the plus 64 px, 72 px on a coarse pointer; Proposal, UX notes §3.1), then the plus is drawn alone as in criterion 4 and a press on it fits the view to the slot (a view change only: no history step, no page added), after which the list shows; given the slot is out of view or under 24 px, criterion 4 applies unchanged. The list is never drawn over another page and never clipped by the slot (it hides whole, not in part).

#### Choosing the machine when adding (supersedes Frage b84g)

37. Given a kind that needs a machine (every output kind: Laser, Plotter, Embroidery, CNC), then its row in the list shows the machine that would be used, as a visible second line "<machine name>" with a `ChevronDown` (12 px, muted), without a press. The machine shown is the one last picked for that kind in this app (as the panel's group preselects, `chosenMachine`), or the first of the kind's list when none was picked, or the kind's predefined default when the list is empty (`0171` criterion 5). A press on that second line opens the kind's machines **inline under the row** (not a popup; the built `InlinePickList` of the Machine block: rows 36 px (44 px on a coarse pointer), name, work area in 12 px muted, the current machine in the selected look, at most 5 rows then it scrolls; Escape or a press on the line again closes it). A pick in it chooses the machine for that kind and closes the list; it does not add a page. The kind row's own press then adds with that machine (criterion 38).
38. Given a laser page added from the list with the shown machine "Epilog 400" (any machine of the kind's list), then the new page's machine copy is that machine, not the last-added one: `add_page_of_kind(kind, profile)` receives the id the list shows (the existing `profile` argument; no new command). One undo removes the page with its machine copy (as `0098` criterion 12).
39. Given a kind with an empty machine list, then the second line reads "No machines" in muted text, no chevron and no inline list; a press on the kind row adds a page with the kind's predefined default machine, as `0171` criterion 5 says (same words, no new rule). Given a kind without a machine (Drawing, Sketch), then it has no second line.
40. Given the machine shown for a kind in the list, then it is the same value as the panel's Add page group shows for that kind and the one remembered per kind in the new local key `curvyo.addPage.machine.<kind>`, beside `curvyo.addPage.kind`; a pick in either place writes it and both places read it first (then the session's chosen machine, then the first of the kind's list), so a pick in the list changes what the panel group preselects, and the reverse (as criterion 32 for the kind). It is a per-user choice on this computer, not in the project file.

### The page label on the canvas (new 2026-12-17)

41. Given a page whose frame is at least 96 px wide on screen (the label shows the word at that width, `0098` UX notes §5), then its page label on the canvas has, after the kind chip and the view toggles, three screen-sized controls that are real buttons: a **machine pill** (output pages only), **Rename** (`Pencil`) and **Delete page** (`Trash2`), each in a 24 px hit area (32 px coarse), each with a tooltip and an accessible name ("Machine: <name>", "Rename page", "Delete page"). Under 96 px wide the controls are not drawn and the panel's page row is the way (as `0098` criterion 6 drops the word). The controls never make the label wider than its frame: the name truncates first (as `0098` §5), then the machine pill's text, then the controls hide from the right end (Delete first, then Rename, then the pill's text keeping its glyph), never overlapping the name's first 4 characters (Proposal). They are drawn on the canvas layer only (as criterion 1), follow pan and zoom, and are not part of any export, save or thumbnail (as criterion 15).
42. Given an output page (Laser, Plotter, Embroidery, CNC) of any page, active or not, when the maker presses the machine pill, then an inline list of that family's machines opens directly under the label (canvas layer, same look and rules as criterion 37: the built `InlinePickList` rows, 36 px (44 px coarse), the page's machine in the selected look, at most 5 rows then it scrolls, no popup, Escape or a press elsewhere closes it, keyboard: arrows, Enter, Escape). A pick switches that page's machine with the existing pick (`pick_output_profile`, `curvyo-editor-wasm/src/session/machines/block.rs`, one history step "Pick profile", exactly as the Machine block does in the Document tab); the label shows the new machine's name in the next frame and the panel's Machine block shows the same one. The list opens with that page's machine focused.
43. Given the pick of criterion 42 on a page that is not the active one, then opening the machine list does not activate the page; a pick calls `activate_page` for that page and then `pick_output_profile`, so that page changes machine and becomes active, the previously active page does not change machine, and exactly one history step "Pick profile" exists.
44. Given the machine pick of criterion 42 gives the page another work area, then what happens to the page's size and its objects is exactly what the Machine block's pick does today (`0098`, `0026`; this story changes no rule), and one undo restores machine, size and layout. Given the machine of a page was deleted from the list (`0171` criterion 4), then the pill reads its stored copy's name with "Not in your machines" in the tooltip's second line, and the inline list still offers the family's machines.
45. Given Delete page on the label, then it is an **armed press**, the destructive look of the Inline delete confirm (`0081`; `--destructive-soft` ground, filled `--destructive` trash). This is a recorded exception: a reversible action normally never asks, and the armed delete on the label is kept at the customer's request (`docs/design-system.md`, "Inline delete confirm"). The panel's page row is unchanged by this story (out of scope): the first press arms and deletes nothing (the button and the label's name stay in place, the accessible name and tooltip become "Press again to delete <name>", a polite status repeats it, the press keeps focus); a second press within 400 ms is ignored; a second press after that deletes the page with the existing `delete_page(id)` (objects stay on the pasteboard, one undo restores the frame, as `0059` criterion 6, and the pages behind close the hole, `0109`). It disarms silently after 4 s, on Escape, on a press elsewhere, when focus leaves, and when the page set changes. A repeated keydown is ignored. Pressing it on a page that is not active does not make that page active before the second press (the armed state shows on its own label). The deleted page's neighbour becomes active as `delete_page` does today.
46. Given the project has only one page, then Delete page is not shown on that page's label (the core refuses the last page, `PageError::LastPage`; the panel does not show the button either, `0059` criterion 6); given the core still refuses a delete (for example a layout that cannot close the gap), then the label's button disarms and the maker sees the panel's existing refusal notice if the panel shows one, else nothing changes. Test: one page, no button; two pages, both show it, and deleting one hides it on the other.
47. Given Rename on the label (the `Pencil` button, or a double press on the name text, Proposal), then the name turns into the same text field the page row uses (`RenameField`; same rules: Enter commits, Escape cancels, a blank name is refused as in the row) in place at the label, with the old name selected; the commit is `rename_page(id, name)` and one undo step as `0059` criterion 13; the label, the page row and the panel header show the new name in the next frame. While the field is open, pan and zoom do not close it and the label does not truncate under the field's caret. Renaming a page that is not active does not make it active; this holds for the `Pencil` button only, because the first press of a double press on the name activates the page (`0099`), so the double press on an inactive page activates it before the field opens.

### Label controls: shared rules (new 2026-12-17)

48. Given the controls of criteria 41 to 47 and a press on any of them while a drawing tool or the Select tool is active, then the press goes to the control only: no drag, no selection rectangle, no stroke and no deselect; the label's own press on its name (select page, `0099`) is as before. A press on empty canvas next to a control deselects as before (as criterion 19).
49. Given the read-only views (criterion 17), then the machine pill shows the machine name as text only, and Rename and Delete are not drawn; the Add page list is not shown (criterion 17).
50. Given the label controls and the Add page list, then they add no `format_version` change, no stored state in the project file, and no new Rust command except a page-id variant of the machine pick if the plan chooses it (criterion 43); every other call is an existing one (`add_page_of_kind`, `pick_output_profile`, `rename_page`, `delete_page`).

### Adding

10. Given the Add page list, when the maker picks Drawing, then a drawing page "Page N" exists at the slot of criterion 1, with the size of the last drawing page, as `0098` criterion 2. Picking Sketch gives "Sketch N" as criterion 3 of `0098`. Picking Laser gives "Laser N" with the machine the list shows (criteria 37 to 39; **amended 2026-12-17**, was: the machine last picked, Frage b84g decided A, now superseded), as criterion 4 of `0098`. The command is the existing `add_page_of_kind` (`curvyo-editor-wasm/src/session/pages.rs`); the plus adds no second way to create a page.
11. Given a kind whose page has another size than the last page (a laser page of 400 x 300 mm after an A4 drawing page), then the new page starts at the plus's slot origin, as `add_page_origin` computes for its own size: the page may start at a different position than the plus centre, and never overlaps a neighbour (`0109`).
12. Given a page added from the plus, then one undo removes it (with a laser page's machine data) and one redo restores it: a single history step named "Add page", "Add sketch page" or "Add laser page", as in `0098` criteria 2 to 4.
13. Given a page added from the plus, then it is the active page, the tools and tabs follow its kind in the same frame (`0098` criterion 8), the page list marks it, and focus lands on its row as the panel's Add does. The view does not jump: pan and zoom stay as they were (tolerance 0), unless the new page lies outside the view, then it is brought into view (the customer clicked a point on screen and expects to see the result; Proposal).
51. Given the list shows and the maker presses the plus, then a page of the marked kind (criterion 32) is added with the machine its row shows, exactly as a press on the marked row does (criterion 31); while the list is hidden the press fits the view to the slot (criterion 5).
14. Given the page was added, then the plus and the list have moved to the next slot and any open machine list is closed.

### Not part of the work

15. Given a project with the plus visible, when the maker exports SVG, PNG or PDF, saves the project, prints, takes a page thumbnail (`page_frame`, `curvyo-editor-wasm/src/session/thumbnail.rs`) or generates laser output, then the result is byte-identical to the one made before this slice for the same project (golden fixtures unchanged), and no plus, list or label control appears in it.
16. Given the project file, then the plus, the list and the label controls store nothing in it, and it adds no `format_version` change.
17. Given the read-only views (a shared project opened for viewing, if the build has one), then the plus is not shown.

### No regression

18. Given the Document tab's Add page (+) and its inline group (`0098` criterion 1), then it works as before, including Escape and Enter.
19. Given a press on empty canvas next to the plus, then it deselects as before; the plus's hit area is only the control itself.
20. Given a project with 200 pages (`0059` criterion 14), then drawing the plus and finding the slot add at most 1 ms of thread CPU time per frame (test under `curvyo-editor-wasm/tests/cpu_time/`, Proposal for the figure; the slot is computed once per document version).

### Bug: dragging an image on a laser page

21. Given a laser page with an image on it and an Image operation assigned (or the default Laser (auto) look; the image shows its look as the page draws it), when the maker presses on the image and drags, then during the drag the picture content, in the same look the page shows before the drag (grey look, dots, adjusted look), moves with the pointer together with the selection frame. At every pointer move the content has moved by the same offset as the frame (tolerance 0.01 mm); a dot picture covers its raster rows, not the frame, so the offsets are compared, not the corners (adrs.md item 9).
22. Given the drag of criterion 21, when the maker releases, then the picture is at the dropped position, in the same look, with no flash of the old place or of a bare frame, and one undo returns it to the start position in one step (as today).
23. Given an image with Adjustments (brightness, threshold, dither; `0135`) on a laser page, then criterion 21 holds for its adjusted look too, the look is not made again during the drag (no extra work per pointer move beyond the move itself), and after the drop the look matches the new place.
24. Given an image inside a group or a clone of a picture (`0123`) on a laser page, then dragging the group, the clone, or the original moves all pictures live, as for a single image.
25. Given a multi-selection of an image, a path and a text on a laser page, when dragged, then all three move live; the path and text behave as today.
26. Given an image on a drawing page (or a sketch page that can hold one), when dragged, then it moves live as today, and a drag of an image between a drawing page and a laser page shows the picture in the look of the page under the pointer's start (as today; no change).
27. Given a drag started and cancelled with Escape, then the picture and frame return to the start, the look is as before, and no history step exists.
28. Given a laser page with a 24-megapixel image, when the maker drags it for 2 seconds, then each pointer move takes at most as much thread CPU time as the same drag on a drawing page plus 5 ms (test under `curvyo-editor-wasm/tests/cpu_time/`; budget set by the implementer's plan, Proposal).

## Notes for the implementer (bug, not fixed here)

Likely cause area, not verified by running it: on a laser page the Operations look replaces an image by its raster dot picture. `Session::operation_looked_parts` (`curvyo-editor-wasm/src/session/operations/look.rs`) appends `preview_raster_objects` (`curvyo-editor-wasm/src/session/output/raster_view.rs`) for Image operations. `preview_pictures` caches those pictures under a `PreviewKey` of `document.version()`, the manufacturing id, the library generation, the view scale and the held strength. During a drag the document version does not change (the move preview is not committed), so the cached picture stays at the old place while the selection frame (red) follows the pointer. Look at how the move drag overlays a preview transform and where `operation_looked_parts` / `preview_raster_objects` / `picture_clone_leaves` (`operations/look_picture.rs`) read the objects: they must read the same moved geometry as the frame. A second area to check: the adjusted-look memo `look_key` in `curvyo-editor-wasm/src/session/image_adjust/look.rs` keys on the image's corners, so a changing corner during the drag makes a new key and queues a new look per pointer move (criterion 23). The frame's textures are chosen in `frame_images` (`curvyo-editor-wasm/src/session/image_cache.rs`).

Plus, for request 1: the Add page code is `PagesBlock.tsx` and `AddPageGroup.tsx` (`frontend/src/components/panel/`), `workbenches.addPage` in `frontend/src/hooks/useWorkbenches.ts`, `add_page_of_kind` in `curvyo-editor-wasm/src/wasm_pages.rs` and `session/pages.rs`, the slot in `add_page_origin` (`curvyo-document-core/src/pages.rs`). Canvas controls and the page frame drawing are in `frontend/src/components/Canvas.tsx` and `curvyo-render-core/src/document_area.rs`. The slot is geometry and belongs in the core (a getter on the session returning the slot rectangle); the plus and picker are frontend.

## Fragen

**Frage 1 [b84g] (PLUS-LASER): What does the picker do for Laser, which needs a machine?** Superseded 2026-12-17.
- A: One click per kind; Laser uses the machine last picked (as the panel's group preselects it). The maker changes the machine afterwards as today.
- B: Picking Laser opens a second step with the machine list under the picker.
- C: The plus opens the panel's Add page group with the Kind preselected (no canvas picker).
- Decided: A (customer, 2026-12-17), **then superseded by the customer's feedback of the same day** ("You cannot choose the machine well, and you cannot change it well on the page afterwards"). Criteria 37 to 40 (the machine is shown and pickable in the list) and 42 to 44 (the machine pill on the page label) replace it; the closest of the old options is B, done as an inline second line, not a second step.

**Frage cgkx (PLUS-MACHINE-PICK): Does picking a machine in the Add page list add the page, or only choose the machine?** (criterion 37)
- A: Only chooses; the kind row's press adds with the shown machine (two presses to add a page with another machine, one press for the usual one; the machine stays visible and changed before anything is made).
- B: A press on a machine row adds the page at once with that machine (one press, but the page appears the moment a machine is touched).
- Recommendation: A (adding is the bigger step, the pick stays reversible without an undo, and it matches the panel's group).
- Default if unanswered: A.

## Out of scope

- A plus before the first page, or between pages; one plus only, at the next slot.
- Duplicating a page, choosing a size or name in the Add page list (the Document tab does that). Editing a machine's settings (the "..." button and the Machines tab do that). A bulk delete or rename of several pages.
- A machine pill on pages that have no machine (Drawing, Sketch).
- Changing the Add page group in the panel, the page layout or `0109` rules.
- Any other drag preview change (shapes, text); only the image on a laser page.
- Changing the look of Laser (auto) itself.

## UX notes

See `ux-notes.md` (plus look, size and zoom behaviour, picker, focus, after a pick, image drag look). **The ux-engineer owes an update** for criteria 29 to 50 (plus size 64 px, list look, machine second line and inline list, label controls and their hide order, armed Delete look) and for the removal of the dropdown picker, before the implementer starts; the old picker sections (§3) are replaced by the list. Criterion 4 follows its §1.1 (the plus is hidden, not kept at 24 px, when the slot is under 24 px on screen). ADRs and feature-local decisions: `adrs.md`.

## Links

Requirements: `docs/requirements.md` (pages, laser page)  Specs: `0059-multiple-pages`, `0098-page-kinds`, `0099-sketch-pages`, `0109-page-autolayout`, `0123`, `0135`  PR: #718 (open, story not accepted); feedback 2026-12-17 in the Origin line; `0171-machine-list-and-pills` criterion 5 (predefined default), `0059` criteria 5, 6, 13 (Delete page, rename), `0081` (Inline delete confirm)
