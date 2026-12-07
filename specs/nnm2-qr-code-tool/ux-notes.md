# nnm2 QR code tool: UX notes

ux-engineer, 2026-12-07. From `specification.md` criteria 1 to 9 (Frage q6ax A: the whole code family moves), `docs/design-system.md` (rows "Tool rail architecture", "Toolbox card", "Live preview outline", "Live transform readout", "Pending generator block", keyboard map) and the built `ToolRail.tsx`, `GeneratorsBar.tsx`, `GeneratorBlock.tsx`. Items marked (Proposal) are vetoable at the demo; M1 to M5 are for the product owner.

## 1. Rail button (criteria 1, 8, 9)

- `ToolRail.tsx`, "More tools" card (`role="toolbar"`, vertical): a `ToolButton` after Generators, the last button. `tool="qr-code"`, glyph Lucide `QrCode` at `RAIL_GLYPH` (20px, 1.5px absolute stroke), `label="QR code tool"`, `shortcut="Q"`; the name and tooltip come from the `ToolButton` pattern: "QR code tool (Q)". No `hint` prop. Drawn while the code kinds are on (as `generatorsAvailable` for the other kinds), on every page kind where Generators is.
- **Q** selects the tool in every state (a tool letter like B, N, E, T, P; Q is free in `keys.rs` and the frontend). Escape cascade: drag cancelled, then keyboard to the canvas from the bar, then the tool is left for Select; S leaves it.
- Rail budget: column A grows by 44px; the "Too short" rule (cards under Tools scroll) already covers it (M5).

## 2. Options bar (criteria 3, 8, 9)

- New `components/QrCodeBar.tsx`, rendered in `App.tsx` for `editor.tool === "qr-code"`, at the place of `GeneratorsBar`: the one-line pill of `GeneratorsBar` (`--toolbar-bg`, `--panel-elevation-shadow`, 8px radius, `min-h-9`, `px-2 py-1`, `data-placement-keeps`).
- One control: `ToggleGroup` with `bar` and `wrap`, `label="Code"`, `tooltipSide="bottom"`, items 28px high, words only in `text-sm` (no glyph, as the Style block's Symbology group), each item its word plus 24px wide (`ToggleOption.width`). Order and words from the session's family (`view.family.kinds`, the Symbology group's order). Exactly one pressed: QR code on the first entry of a session, then the pick last used.
- Radiogroup: one Tab stop, arrows move and pick, Home and End; a pick by pointer returns focus to the canvas (`onReturnFocus`). Escape in the bar returns the keyboard to the canvas.
- No hint line (`hintLine` is not used), no parameter field, no second row and no expander: every item is a peer (Proposal). A narrow bar wraps whole items.

## 3. Placing on the canvas (criteria 2, 8)

The tool is the armed state of the Generators tool for the code kind; it reuses that machinery and the shape tools' create-drag (Proposal).

- **Hover:** the Generator ghost of the pending code centred at the pointer (row "Pending generator block"); cursor the placing cursor of `0052`.
- **Click** (release under the 3px threshold of `release_starts_placement`): one code centred at the press with the pending values (default Width); not the `0052` placement chip.
- **Press and drag** (3px or more): the ghost hides; the box of the code a release would commit is drawn as the "Live preview outline" (1.5px `--preview-new`, hollow, white casing over artwork), from the press corner, with the "Live transform readout" chip "W × H mm" 12px up and right of the pointer. **Shift:** from the centre, with the pivot marker at the press point (the Rectangle's rule); Ctrl and Alt do nothing (the box keeps the code's own aspect, M2, M3). Snapping as the Rectangle's create-drag. Release: Width = the box width (Module size follows, `0144` criterion 5).
- **Enter** on the focused canvas places at the ghost (as Generators).
- After a place: one step "Add <noun>" ("Add QR code", "Add EAN-13"), the code selected, the tool **returns to Select** (M1). Q places the next one.
- Refusals keep their existing lines; no success notice.

## 4. Style tab (criteria 4, 7)

- A selected code: `GeneratorBlock` unchanged, first in the Style tab, with any tool; the Select tool shows the normal Select bar.
- While the tool is active the Style tab shows the "Pending generator block" "New QR code" (as an armed Code segment does today; entering the tool shows the Style tab, Proposal). Its Symbology group and the bar's Code group are two views of one value and stay in step.

## 5. Removed from the Generators tool (criterion 5)

- `GeneratorsBar.tsx`: the Code segment; the `GLYPHS` entries `QrCode` and `Barcode` (only `curvyo-codes-core/src/manifest.rs` names them). `lib/generatorsBarWords.ts`: `FAMILY_MAKES.code` and the code hint. `useGenerators` stops listing code kinds as segments. With no kind left, the Generators button is not drawn (`0141` criterion 1).
- Kept: the Library "Generators" set and code presets (M4).

## 6. Mismatches for the product owner

- **M1** Criterion 2 "the tool stays active ... as the Generators tool does": the Generators tool returns to Select after a place (`0151` criterion 5, customer 2026-11-28), as the shape tools and the Test grid tool do. Notes follow the built rule.
- **M2** Criterion 2 "Shift or Alt as for the shape tools": the shape tools use Shift (from centre) and Ctrl (square); Alt is avoided on Linux.
- **M3** Criterion 2 "the box is square": true for QR code and Data Matrix only; 1D codes keep their own aspect.
- **M4** The spec is silent on the Library Generators set (`0151` P9) and its code presets; notes keep them.
- **M5** The design system calls column A full (a new family of commands needs the customer); the customer asked for this button, so the row's count is updated at acceptance.
- Design system at acceptance: keyboard map row "QR code tool | Q"; "Tool rail architecture" button count; the Generators bar without Code; a row "QR code tool and bar (`nnm2`)". The accessible name follows `ToolButton` ("QR code tool (Q)"), not the bare "QR code tool" of criterion 9.
