# 0178 Canvas context menu: Copy, Paste, Duplicate: UX notes

ux-engineer, 2026-12-06. Split out of `0175-editing-basics` by the customer (2026-12-06: "Leave
the right-click menu out of 0175. Only shortcuts. Split it out, it is polish."). Written before
this story's `specification.md` exists; the PO writes it from these notes.

**Depends on `0175-editing-basics`**: the in-app clipboard, the keys Ctrl+C, Ctrl+V,
Ctrl+Shift+V, Ctrl+D, their notices, the selection after a paste or duplicate and the screen
reader announcements are defined and built there (`specs/0175-editing-basics/ux-notes.md`
sections 2 to 8). This story adds a pointer and menu route to the same acts and nothing else.

Read with: `docs/design-system.md` "Canvas notice slot", "No notice after a success", "Edit menu"
(withdrawn by `0051`); `docs/ui-elements.md` §0 (Icon rule, Common symbols, States), §12;
`specs/0172-node-edit-overhaul/ux-notes.md` 2.2, 17 and D12. Built code:
`frontend/src/components/NodeToolbar.tsx` (`NodeContextMenu`), `Canvas.tsx` (the menu's
`disabled` rule; Shift+F10 and the Menu key open it at the selection's centre),
`panel/LayersTab.tsx` (Duplicate, glyph `Copy`).

Every choice is **(Proposal)**, vetoable at the demo.

## 1. Where these notes differ from `0175` criteria (for the PO)

| # | Criterion of `0175` | Spec text | These notes | Why |
|---|---|---|---|---|
| M1 | 11 | "Edit menu entries Copy, Paste, Duplicate show the same keys; Paste is greyed with nothing held" | **no Edit menu**; the visible route is a new first group of the existing canvas context menu (section 2) | `0051` (customer) removed the menu bar on Linux, Windows and the browser; a new menu bar is a customer decision |
| M2 | 4 | (Duplicate reuses the Layers tab's button) | that button's glyph `Copy` becomes **`CopyPlus`**, as the menu's Duplicate | one symbol per act: `Copy` is the clipboard's Copy (ui-elements §0, Copy adjustments); in the menu Copy and Duplicate sit side by side |
| M3 | 13 | "the last copy wins" via the clipboard marker | holds for **Ctrl+V**. The menu's Paste pastes the held objects or nodes only and never a picture (section 3) | a menu click has no `paste` event; reading the system clipboard from a click asks for a browser permission. The architect confirms whether the desktop host can check the marker without a prompt; then the menu's Paste follows Ctrl+V exactly there |

## 2. The Edit group of the canvas context menu

The existing `NodeContextMenu` (one Radix context menu around the canvas, opened by right-click,
Shift+F10 or the Menu key) already opens in the **Select and Node tools**, also with nothing
selected (in the Select tool it holds only Find centre lines today). It gains the group below at
its top. Other tools keep their right-click and get no menu (Pen finishes the path, creation tools
cancel a placement, Trace closes a lasso). A right-click does not change the selection
(unchanged); the items act on the current selection.

| # | Item | Glyph | Shortcut text (right-aligned) | Enabled when | Shown |
|---|---|---|---|---|---|
| 1 | **Copy** | `Copy` | Ctrl+C | an object is selected (Select), or a node or an object is selected (Node) | always |
| 2 | **Paste** | `ClipboardPaste` (as Paste adjustments) | Ctrl+V | objects or nodes are held | always |
| 3 | **Paste as new object** | `ClipboardPlus` | Ctrl+Shift+V | nodes are held | only while **nodes** are held (with objects held it would do what Paste does) |
| 4 | **Duplicate** | `CopyPlus` | Ctrl+D | an object is selected | always |

Then a separator, then the menu as today (the Node items of `0172` 2.2 and 17, or Find centre
lines in the Select tool).

- **Look:** the menu's item look as built (28 px rows, 16 px glyph, 14 px label, `rounded-[5px]`,
  `data-highlighted:bg-muted`). The shortcut text is 12 px `--panel-muted-fg`, `tabular-nums`,
  at least 24 px from the label, right-aligned.
- **macOS:** "Cmd+C", "Cmd+V", "Cmd+Shift+V", "Cmd+D" (the spelled-out form of the tooltips,
  `nodeEditText.ts` precedent).
- **Dimmed:** `aria-disabled="true"`, 40 %, still reached by the arrow keys (the Find centre lines
  item's rule of `0172` 2.2; not Radix `disabled`, which skips the item), a press does nothing. A
  menu has no tooltip, so no reason line.
- In the Node tool, Copy's meaning follows `0175` criterion 29 (nodes when nodes are selected,
  else the object); its label stays "Copy".
- While a `0172` operation bar is open the menu does not open (unchanged, `0172` D12).
- After an item the menu closes and the focus returns to the canvas.
- **Layers tab:** the Duplicate button's glyph becomes `CopyPlus` (M2); its tooltip "Duplicate
  (Ctrl+D)" comes with `0175`.

## 3. What the items do

Exactly what their keys do in `0175` (criteria 2 to 14, 29 to 40): the same selection afterwards,
History steps and screen reader announcements. One difference (M3): **Paste** uses the held
objects or nodes and never reads a picture from the system clipboard; a picture is pasted by
Ctrl+V or by a drop, as in `0087`.

## 4. Notices

The menu has no notice slot of its own (`0172` precedent): what an item has to say goes to the
**canvas notice slot**, with the texts, kinds and durations of `0175` section 6 (skipped locked or
hidden objects, refusals of a locked target, single nodes not copied). The "Nothing selected." and
"Nothing to paste." notices cannot happen from the menu: those items are dimmed instead. Pen with
an unfinished path has no menu (its right-click finishes the path). No notice after a success.

## 5. Keys and conflicts

| Key | Here | Checked against | Result |
|---|---|---|---|
| Shift+F10, Menu key | open the menu at the selection's centre (built) | Shift+F10 in a browser opens its own context menu only when not prevented; the canvas handler prevents it when the canvas has focus (built); in a text field the field's own menu stays | unchanged |
| Arrows, Home, End, Enter, Escape | in the open menu (Radix) | canvas nudges and the Node Tab walk do not run while the menu has focus | no clash |
| Ctrl+C, Ctrl+V, Ctrl+Shift+V, Ctrl+D | shown as text only; the keys are `0175`'s | while the menu is open Radix holds the focus, so the chords do not reach the canvas; a chord pressed then does nothing (the menu stays) | no double act |
| Letter keys in the open menu | Radix type-ahead to an item | tool letters do not reach the canvas while the menu has focus | no clash |

## 6. Accessibility

- Keyboard-open by Shift+F10 and the Menu key (built); arrows, Enter; dimmed items
  `aria-disabled`; each item has `aria-keyshortcuts` ("Control+C", "Control+Shift+V", "Meta+C" on
  macOS).
- Focus back to the canvas on close.
- Menu rows 28 px, 36 px under `pointer: coarse`.

## 7. Strings (English, sentence case)

| Where | Text |
|---|---|
| Menu items | "Copy", "Paste", "Paste as new object", "Duplicate" |
| Shortcut texts | "Ctrl+C", "Ctrl+V", "Ctrl+Shift+V", "Ctrl+D" (macOS "Cmd+C", "Cmd+V", "Cmd+Shift+V", "Cmd+D") |

## 8. States

| State | Menu |
|---|---|
| Nothing selected, nothing held | Copy, Paste, Duplicate dimmed |
| Nothing selected, objects held | Paste enabled |
| Nodes held, Node tool, a path in the editing set | Paste (into the path) and Paste as new object enabled |
| Nodes held, Select tool | Paste and Paste as new object (both make a new path, `0175` criterion 35) |
| Operation bar open | the menu does not open |
| Text being edited, Pen with an unfinished path, other tools | no menu |

## 9. For `docs/design-system.md` when built (list only)

- **New row:** "Canvas context menu: Edit group" (section 2).
- **Amended rows:** "Edit menu" (the context menu group is the visible route on every platform);
  "Properties panel: Layers tab" (Duplicate `CopyPlus`); the shortcut rows of Copy, Paste, Paste as
  new object and Duplicate name the menu as the pointer route.
- **ui-elements §0 "Common symbols":** Paste `ClipboardPaste`, Paste as new object
  `ClipboardPlus`, Duplicate `CopyPlus`.

## 10. Questions

None for the customer. M1 to M3 go to the PO for this story's criteria; M3 also to the architect.
