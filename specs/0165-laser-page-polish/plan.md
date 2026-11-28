# Plan for laser page polish (0165)

Implementer, 2026-11-28. Six small changes on `story/laser-page-polish`, one commit each, in the
order of the criteria. No `format_version` change, no document-model change, no new crate, no new
dependency.

## Affected crates/modules

- `curvyo-ui-core::kernel_operands` / `fuse_plan` and `curvyo-editor-wasm::session::fuse`
  (criterion 1, root cause found by the reproduction test first).
- `frontend/src/components/ToolRail.tsx` (criterion 2).
- `curvyo-editor-wasm::session::{clone_drop, select, row_drag}`: canvas drops activate their page
  in place (criterion 3).
- `curvyo-editor-wasm::session::test_grid::place` (criterion 4).
- `curvyo-render-core::operation_symbol` (criteria 5 and 6: side padding, the hover × and the
  armed cell).
- `curvyo-editor-wasm::session::operations` (criterion 6: the pill cells of the last frame, hover,
  arm, remove, disarm), `docs/design-system.md` and `docs/ui-elements.md` rows.

## Tasks

- [x] 1 Session test: a 10 mm text bridged has the bounds of Object to path within 0.01 mm; undo
  gives the text node back unchanged (criterion 1). Closed as not a geometry bug: the session and
  the browser check (lead, 2026-11-28) show the glyphs unchanged; the "smaller" look is the
  selection box (a text's line box, 20.2 mm for a 10 mm "Hello", against the Bridge group's glyph
  bounds, about 11 mm). The test stays as the guard.
- [x] 7 Found on the way (spec section of that name), one commit each, test first: the Bridge
  result selected by its leaves; a picture clone's frame from its drawn leaves; Bridge refusals
  for linked clones and placed pages; the library drop's in-place page switch.
- [x] 2 The Test grid button is not rendered off laser pages; source tests updated from the 0112
  "dimmed" rule to the 0165 "absent" rule (criterion 2).
- [x] 3 Session test: a Linked clone drop (and a Move/Copy drop) onto a laser page keeps zoom and
  pan; the drops use the in-place page switch (criterion 3).
- [x] 4 Session test: a Test grid press that places a grid leaves the tool at Select with the grid
  selected; a press on an existing grid only selects it (criterion 4).
- [x] 5 Render-core test: the pill is 6 px wider (3 px more padding left and right), symbols
  still centred, height unchanged (criterion 5).
- [x] 6 Render-core tests for the × and the armed cell; session tests for hover, arm, remove (one
  step `Remove from <name>`), disarm on leave, Escape and a press elsewhere, one armed cell at a
  time, undo. Only in the Select tool, only for an assignment by the object's own key, no 400 ms
  guard or 4 s timeout (Proposals) (criterion 6).

## Validation

Per step: the touched crates' nextest (filtered), clippy and fmt; for the frontend `tsc`, `oxlint`
and `npm test`. `npm run build:wasm` once at the end. The lead runs the full gate.
