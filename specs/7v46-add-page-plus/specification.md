# Add page by a plus on the canvas, and a moved image on a laser page moves with its frame

Status: Done (PR #718)
Priority: Should
Origin: Customer (2026-12-16, translated). Request 1: next to the last page on the canvas, at the place where the next page would hypothetically appear, show a plus sign; a click lets me pick which kind of page to add. Request 2 (bug): when I move a photo on the laser page, only the red frame moves during the drag, not the picture; on the drawing page the picture moves with it.

Both requests ship in one PR. Choices marked **(Proposal)** are the product owner's and vetoable at the demo.

## User value

As a maker working on the canvas I want to add the next page where I am looking, at the place it will appear, so that I do not go to the Document tab and back.

As a maker placing a photo on a laser page I want to see the picture move under my pointer, so that I can put it exactly where it should burn.

**What other tools do.** Inkscape adds pages from the Page tool or a dialog, never from a mark on the canvas; Affinity and Illustrator offer artboards from a tool or a panel. Figma and Miro show a "+" at the edge of the last frame or board. We follow that: the plus sits where the page will be, so the result is predictable.

## Words used below

- **Add page slot:** the rectangle where Add page puts the next page, `add_page_origin` (`curvyo-document-core/src/pages.rs`, `specs/0109-page-autolayout` criterion 29) for a page of the size of the last page in the list.
- **Kind:** Drawing, Sketch or Laser, from the workbench registry (`specs/0098-page-kinds` criterion 18).

## Acceptance criteria

### The plus

1. Given a project with one or more pages, then the canvas shows one plus sign, centred in the Add page slot, as a screen-constant control (about 40 px, 48 px on a coarse pointer, Proposal; exact look in the UX notes) with the accessible name "Add page". It is drawn on the canvas layer only: it is not an object, is not selected, is not in the page list, and is not part of the document.
2. Given pages laid out in a row, a grid, or a row that has wrapped (`0109` criterion 29), then the plus sits exactly where the page added now would appear: its centre equals the centre of the slot Add page uses (test with 1, 2, 8 pages, and a case where Add page starts a new row).
3. Given a page that is added, resized, deleted, reordered or dragged (`0109`), or an undo or redo of these, then the plus is at the new slot in the next frame and never overlaps a page.
4. Given the slot lies outside the visible view, then the plus is not drawn there and nothing else changes (no edge arrow; Proposal). The plus is `min(40 px, the slot's shorter side on screen)` (48 px on a coarse pointer) and never grows with zoom-in; given the view is zoomed out so far that this is under 24 px, the plus is not drawn, so it never covers a neighbour page (UX notes §1.1).
5. Given the plus under the pointer, then the cursor is a pointer and a tooltip reads "Add page". Given the Select tool or any drawing tool is active, then a press on the plus opens the picker and does not start a drag, a selection rectangle or a drawing stroke.

### The picker

6. Given a press on the plus (or Enter or Space when it is focused with the keyboard), then a small picker opens next to the plus (no dialog, no change of the panel), listing the kinds registered in the workbench registry, each with its glyph and word as in `0098` criterion 6: Drawing, Sketch, Laser. A kind not offered by Add page in the panel (for example Laser with the Laser workbench switched off, `0098` criterion 18 b) is not offered here either; both lists come from the same source.
7. Given the picker, then it can be used without a pointer: Tab or the arrow keys move between kinds, Enter or Space picks one, Escape closes it without a change and returns focus to the plus, and a press outside the picker closes it without a change.
8. Given the picker is open and the maker pans or zooms the view, then it stays attached to the plus (or closes; test pins one, Proposal: stays attached). Given another page becomes active while it is open, then it closes.
9. Given the picker with the kind remembered from the last Add page on this computer (`curvyo.addPage.kind`), then that kind is the one focused first. Picking from the plus stores the kind the same way, so the panel's group preselects it next time.

### Adding

10. Given the picker, when the maker picks Drawing, then a drawing page "Page N" exists at the slot of criterion 1, with the size of the last drawing page, as `0098` criterion 2. Picking Sketch gives "Sketch N" as criterion 3 of `0098`. Picking Laser gives "Laser N" with the machine profile chosen under Frage b84g (decided A: the machine last picked), as criterion 4 of `0098`. The command is the existing `add_page_of_kind` (`curvyo-editor-wasm/src/session/pages.rs`); the plus adds no second way to create a page.
11. Given a kind whose page has another size than the last page (a laser page of 400 x 300 mm after an A4 drawing page), then the new page starts at the plus's slot origin, as `add_page_origin` computes for its own size: the page may start at a different position than the plus centre, and never overlaps a neighbour (`0109`).
12. Given a page added from the plus, then one undo removes it (with a laser page's machine data) and one redo restores it: a single history step named "Add page", "Add sketch page" or "Add laser page", as in `0098` criteria 2 to 4.
13. Given a page added from the plus, then it is the active page, the tools and tabs follow its kind in the same frame (`0098` criterion 8), the page list marks it, and focus lands on its row as the panel's Add does. The view does not jump: pan and zoom stay as they were (tolerance 0), unless the new page lies outside the view, then it is brought into view (the customer clicked a point on screen and expects to see the result; Proposal).
14. Given the page was added, then the plus has moved to the next slot and the picker is closed.

### Not part of the work

15. Given a project with the plus visible, when the maker exports SVG, PNG or PDF, saves the project, prints, takes a page thumbnail (`page_frame`, `curvyo-editor-wasm/src/session/thumbnail.rs`) or generates laser output, then the result is byte-identical to the one made before this slice for the same project (golden fixtures unchanged), and no plus or picker appears in it.
16. Given the project file, then the plus and the picker store nothing in it, and it adds no `format_version` change.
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

**Frage 1 [b84g] (PLUS-LASER): What does the picker do for Laser, which needs a machine?**
- A: One click per kind; Laser uses the machine last picked (as the panel's group preselects it). The maker changes the machine afterwards as today.
- B: Picking Laser opens a second step with the machine list under the picker.
- C: The plus opens the panel's Add page group with the Kind preselected (no canvas picker).
- Recommendation: A (fewest clicks; same rule as `0098` criterion 4 "last pick").
- Default if unanswered: A.
- **Decided: A** (customer, 2026-12-17).

## Out of scope

- A plus before the first page, or between pages; one plus only, at the next slot.
- Duplicating a page, choosing a size or name in the picker (the Document tab does that).
- Changing the Add page group in the panel, the page layout or `0109` rules.
- Any other drag preview change (shapes, text); only the image on a laser page.
- Changing the look of Laser (auto) itself.

## UX notes

See `ux-notes.md` (plus look, size and zoom behaviour, picker, focus, after a pick, image drag look). Criterion 4 follows its §1.1 (the plus is hidden, not kept at 24 px, when the slot is under 24 px on screen). ADRs and feature-local decisions: `adrs.md`.

## Links

Requirements: `docs/requirements.md` (pages, laser page)  Specs: `0059-multiple-pages`, `0098-page-kinds`, `0099-sketch-pages`, `0109-page-autolayout`, `0123`, `0135`  PR: none yet
