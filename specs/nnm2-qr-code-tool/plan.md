# Plan for the QR code tool (nnm2)

Branch `story/qr-code-tool`, stacked on `story/test-grid-style`. Built on `specification.md`
(criteria 1 to 9, Frage q6ax A: the whole code family moves) and `ux-notes.md` (the notes win where
they differ: M1 the tool returns to Select after a place, M2 Shift only, M3 square for QR code and
Data Matrix only, M4 the Library set stays). No document-model or format change: a placed code is
the same generated object, only the way to place it moves (criterion 6).

## Affected crates/modules

- `curvyo-editor-wasm`: `Tool::QrCode` (session, key table, wasm tool names); the tool reuses the
  Generators placement (`session/generators*`): entering arms the code kind of the session, a press
  and drag draws the box, `generator_kinds_json` no longer lists the code family, new
  `qr_code_kinds_json` for the bar. No change in `curvyo-codes-core` or the document.
- `frontend`: `QrCodeBar.tsx` (new), `ToolRail.tsx` (last button of More tools), `App.tsx`,
  `useGenerators.ts` / `GeneratorsBar.tsx` / `generatorsBarWords.ts` (Code segment and its dead
  code deleted), `useEditorSession.ts` (tool name).

## Tasks

- [x] T1. Session: `Tool::QrCode` with letter Q; entering it arms the family's remembered kind (QR
  first); the Generators tool no longer offers the code family. Criteria 1, 3, 5. Tests first in
  `curvyo-editor-wasm/tests/qr_code_tool_session.rs`.
- [x] T2. A click places the code centred at the press, one step "Add QR code", the tool returns to
  Select with the code selected. Criteria 2, 7. Test: placed record equals the one the old
  Generators route made (same params, same kind).
- [x] T3. Press and drag draws the box: square for QR code and Data Matrix, own proportions for
  1D codes, Shift from the centre; Width follows the box (Module size). Criterion 2. Test per case.
- [x] T4. Existing documents open unchanged: a document with codes made before opens with the same
  records and saves back equal. Criteria 6, 7. Test on the existing golden documents.
- [x] T5. Frontend: `QrCodeBar` (one `ToggleGroup` "Code"), rail button (`QrCode`, Q), `App.tsx`
  wiring, the Code segment and its glyph entries and words deleted from the Generators bar; source
  pins in `frontend/tests/qrCodeTool.test.ts`. Criteria 1, 3, 5, 8, 9.
- [x] T6. Full gate of `CLAUDE.md` §7.
