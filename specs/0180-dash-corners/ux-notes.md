# 0180 Dash corners: UX notes

ux-engineer, 2026-12-07. Covers criteria 1 and 14 (slice 1); the rest of slice 1 has no UI. Checked against `frontend/src/components/panel/StrokeSection.tsx`, `DashRows.tsx`, `components/ui/toggle-button.tsx`, `components/StyleGroup.tsx` (Italic mixed) and `docs/ui-elements.md` §6. No hint label, no tooltip text beyond the name, no notice.

## 1. Place and control

- **Place (D1, Proposal):** a third row of `DashRows`, directly under the Dashes row (the pattern entry) and above Join. The Dash row's control column is full (four 44px presets = 176px), so the switch cannot sit inside it.
- **Control:** the built `ToggleButton`, `look="panel"`: the 244 x 28 row-wide button (36px coarse), symbol at the left, label left-aligned, as Cuts last. Off: the outlined secondary look; on: `--toolbar-icon-active-bg` ground, white symbol and label.
- **Label:** "Fit dashes to corners" (also the accessible name); it does not change with the state. **Symbol (D2, Proposal):** Lucide `SquareDashed` (a dash on every corner of a square: the result it gives).
- **Shown** while at least one selected object's stroke has a pattern (`view.strokeDash` is a preset, a custom list or "mixed" with a pattern among them); not in the tree for Solid or no stroke. The rows under it (Join, Cap, Markers) move down 36px while it shows, as the width Point row does today.

## 2. States (criteria 1, 14)

| State | Look | `aria-pressed` |
|---|---|---|
| On (default for a new dash and for older documents) | pressed | `true` |
| Off | outlined | `false` |
| Mixed (the selected dashed strokes differ) | the Italic mixed look: `--toolbar-icon-active-bg` at 35 % as ground, `--toolbar-icon` symbol and label, hover `--editor-accent-hover` | `"mixed"` |

- `ToggleButton` gets `pressed: boolean | "mixed"` for this (Radix `Toggle` takes no mixed; set `aria-pressed="mixed"` on the root and the 35 % ground through `toggleClass`). The Italic button in `StyleGroup.tsx` is the precedent.
- Only the selected strokes **with a pattern** count for the state; Solid ones in the selection are ignored and a press does not write to them (D3, Proposal).
- **Press:** On becomes Off, Off becomes On, **Mixed becomes On** for all (criterion 14; the tri-state rule of the tick box). One undo step "Fit dashes to corners" / "Don't fit dashes to corners" (Proposal). The canvas redraws in the same frame; no notice.
- A change of the pattern (another preset, a typed list) keeps the switch's value (D4, Proposal); only a new dash on a stroke that was Solid and has no stored value starts On.
- An older document opens with every dashed stroke On; nothing says so (no notice, no history step, criterion 1).

## 3. Keyboard and focus

Tab order: Dash presets, Dashes field, **Fit dashes to corners**, Join. Enter and Space toggle (`docs/ui-elements.md` §6). After a mouse press the focus returns to the canvas (`onReturnFocus`), as the other Style rows. No shortcut.

## 4. For the product owner

- The built Dashes field is in **multiples of the stroke width** (`DashRows.tsx`: "x width", tooltip "Lengths in multiples of the stroke width"); the spec's "dash 6 mm, gap 4 mm" and criterion 7's mm figures should say "6 4 at a 1 mm stroke" or use widths.

## 5. Decisions for veto (Proposal)

- **D1** The switch is its own row under Dashes, not inside the Dash row.
- **D2** Symbol `SquareDashed`.
- **D3** State and press cover the dashed strokes of the selection only.
- **D4** Changing the pattern keeps the switch's value.

## 6. Slice 2

Architect, 2026-12-14: no new UI. Criterion 15's "Export as paths" is the existing **Strokes as paths** switch of Export SVG (`0024` criterion 146); nothing changes in the dialog or the Style tab.
