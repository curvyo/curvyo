# Plan: Add page plus and the image drag on a laser page (7v46)

Branch `story/add-page-plus`. Decisions: `adrs.md`; look: `ux-notes.md`. Frage b84g: decided A (customer, 2026-12-17).

## Affected crates and modules

- `curvyo-editor-wasm`: `session/drag_swap.rs` (`PictureDrag`), `session/draw.rs`,
  `session/operations/look.rs`, `session/output/raster_view.rs`, `session/output/raster_picture.rs`,
  `session/image_adjust/look.rs`; later `session/pages_json.rs`, `wasm_pages.rs`.
- `curvyo-document-core`: `pages.rs` (`add_page_origin` public, re-exported).
- `frontend`: `PageFrames.tsx`, a new `AddPagePlus.tsx` and a small shared kind-picker module.

## Tasks

Part A, the bug (first, own commit):
- [x] A1 (21, 22, 24, 25) `PictureDrag` map per drag (moved placement composed with committed
  placement inverse), built after `frame_swap`, applied to the cached dot pictures in
  `operation_looked_parts`; exports and the test caller pass an empty map (15).
- [x] A2 (23) the adjusted look keeps the committed key while a move drag is in flight.
- [x] A3 (27) Escape: the map is empty again, nothing was remade.
- [x] A4 copy drag: originals' dots stay, moved copies are added (ADR item 7).
- [ ] A5 (28) CPU-time budget test: not written in this run (see report).

Part B, the plus:
- [x] B1 (1, 2, 3, 20) `add_page_origin` public; `add_page_slot_json()`; Rust tests with 1, 2, 8 pages
  and a wrapped row, `null` without a page.
- [x] B2 (1, 4, 5, 17, 19) `AddPagePlus` in `PageFrames`: size and hide rules (pure function with unit tests).
- [x] B3 (6 to 9, 18) kind picker from the same list and `storedKind` as `AddPageGroup`; keys.
- [x] B4 (10 to 14) pick calls `add_page_of_kind`; stores the kind.

Part C, rework after the customer's feedback of 2026-12-17 (criteria 1, 2, 4, 5, 10, 14 to 16, 20, 29 to 51;
6 to 8 replaced by 29 to 34; Frage cgkx A; `ux-notes.md` wins over the criteria text where they differ):
- [x] C1 (5, 36, 51) `Session::show_add_page_slot` (view change only, no history step) and its wasm call; Rust
  tests in `acceptance_7v46_slot.rs`.
- [x] C2 (1, 2, 4, 29, 30, 36) `addPagePlus.ts`: 64/72 px plus; `plusLayout` returns the plus and, with room, the
  232 px box (`boxHeight` = 8 + P + 6 + min(n, 10) x r + 8, room rule, top-left placement clamped into the
  part of the slot in view, hide whole); unit tests. Reworked 2026-12-17 to the approved mockup.
- [x] C3 (29, 32, 38, 39, 51) `buildRows` (Drawing, Sketch, one row per configured machine, kind order, no row
  for a kind without machines) and `rememberedRow` (exact row, else the kind's first row, else Drawing);
  key `curvyo.addPage.row` (kind + machine); `curvyo.addPage.machine.<kind>` removed, `AddPageGroup` back
  to `main` except the exported kind key; unit tests.
- [x] C4 (29 to 39, 51, 10, 14) `AddPagePlus.tsx` without Radix: box with the plus, flat scrolling row list
  (10 rows at most), roving Tab stop, one press adds.
- [ ] C5 (41, 46) `labelControls` pure function (hide order of UX notes §7.2), unit tests.
- [ ] C6 (41 to 49) page label: machine button, Rename, armed Delete (`useDeleteArm`), read-only text only.
- [ ] C7 (all, browser) smoke check in the headless browser.

## Validation

Rust: `cargo nextest run --workspace -E 'package(curvyo-editor-wasm)'`; frontend: the affected test files
and `npx tsc -b --noEmit`. Criteria 15, 16: no export or format code is touched.

## Criteria coverage

| Criteria | Test |
|---|---|
| 21, 22, 24 | `output/tests/drag_picture_tests.rs` |
| 27 | `drag_picture_tests::criterion_27_*` |
| 23 | `image_adjust/look_tests.rs::a_drag_keeps_the_adjusted_look_*` |
| 2, 3 | `tests/acceptance_7v46_slot.rs` (1 to 14 pages, wrap, delete) |
| 20 | `tests/acceptance_7v46_budget.rs` (nightly; asserts in release) |
| 1, 2, 4, 29, 30, 36 (layout, box height, room rule) | `frontend/tests/addPagePlus.test.ts` |
| 29, 32, 38, 39, 51 (row list, order, remembered row) | `frontend/tests/addPagePlus.test.ts` |
| 5, 36, 51 (view) | `tests/acceptance_7v46_slot.rs::criteria_5_and_36_*` |
| 41, 46 (hide order) | `frontend/tests/pageLabelControls.test.ts` |
| 31, 33 to 35, 38, 42 to 45, 47 to 49 | browser smoke check (see report) |
