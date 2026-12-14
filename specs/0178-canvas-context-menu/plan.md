# Plan for Canvas context menu: Copy, Paste, Paste as new object, Duplicate

Written 2026-12-14 against `specification.md` (Ready, criteria 1 to 9), `adrs.md` and `ux-notes.md`. The acts exist from `0175`
(`Session::key_down` for Ctrl+C and Ctrl+D, `key_down` plus `paste_held` for Ctrl+V and Ctrl+Shift+V); the menu is a second route to them.

## Affected crates/modules
- `curvyo-editor-wasm`: `Session::clipboard_holds_nodes` and its `WasmSession` export (read-only; the only Rust change).
- `frontend`: new `lib/editMenu.ts` (the group's items, labels, key texts, enabled and shown rules; pure), `lib/clipboardCopyOutcome.ts`
  (the copied-marker / copied-image handling the key and the menu share), `components/NodeToolbar.tsx` (`NodeContextMenu`),
  `Canvas.tsx`, `hooks/useEditorSession.ts` (menu acts), `components/panel/LayersTab.tsx` (glyph `CopyPlus` already built).
- docs (last commit, additive): `docs/design-system.md`, `docs/ui-elements.md` (UX notes section 9).

## Tasks
- [ ] 1. `clipboard_holds_nodes` on `Session` and `WasmSession`: test first (empty, objects held, nodes held). (AC 5)
- [ ] 2. `lib/editMenu.ts` with node tests `frontend/tests/edit_menu_0178.test.ts` written first: order Copy, Paste, Paste as new object,
  Duplicate; non-macOS and macOS key texts; `aria-keyshortcuts`; Copy / Paste / Duplicate enabled rules per tool; Paste as new object only
  while nodes are held; the separator only when an item follows; a bar open dims Paste, Paste as new object and Duplicate, Copy stays. (AC 1, 2, 3, 4, 5, 6, 8)
- [ ] 3. Shared helper for the copy outcomes (`copied-marker`, `copied-image`, notice) used by `onKeyDown` and the menu; the menu's acts
  (Copy, Paste with `paste_held` never reading the system clipboard, Paste as new object, Duplicate) in `useEditorSession.ts`. (AC 3, 4, 5, 6, 7)
- [ ] 4. `NodeContextMenu` renders the group from the model (`aria-disabled`, 40 %, key text 12 px muted right-aligned, glyphs), `Canvas.tsx`
  passes it; other tools keep their right-click. (AC 1, 2, 8, 9)
- [ ] 5. Layers tab Duplicate glyph is `CopyPlus` (verified, built with `0175`). (AC 6, UX M2)
- [ ] 6. Docs rows in `docs/design-system.md` and `docs/ui-elements.md` as the last commit; status `Done (PR pending)`. (UX notes 9)

## Validation
Node tests above, the Rust test, the full gate of `CLAUDE.md` section 7. Browser check of the menu is the tester's and the customer's demo.
