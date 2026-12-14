# Canvas context menu: Copy, Paste, Paste as new object, Duplicate

Status: Ready (2026-12-14; `0175` is merged, PR #615; UX notes M1 to M3 applied to the criteria, no open Frage; one read-only wasm export, `adrs.md`)
Priority: Could (polish)
Origin: Customer (2026-12-06, translated): "I have seen a right-click menu somewhere before ... I think it would be cool, but it is polish. Leave the right-click menu out of `0175`. Only shortcuts there."
Depends on: `0175-editing-basics` (the actions, the clipboard, ADR 0113), `0172-node-edit-overhaul` (the Node tool's menu items, the open-bar rule), `0117-centre-lines` (the Select tool's menu item).

## User value

As a maker I want Copy, Paste and Duplicate in the right-click menu with their keys shown, so that I find them without knowing the shortcuts.

## What exists (verified 2026-12-06)

Read from `frontend/src/components/NodeToolbar.tsx` (`NodeContextMenu`, `NodeMenuItems`, `SelectMenuItems`) and `Canvas.tsx` (Shift+F10 opens it), not run:

- One Radix context menu wraps the canvas; right-click, Shift+F10 and the Menu key open it. It opens in the **Select and Node tools** only; other tools keep their right-click (Pen finishes, creation tools cancel a placement, Trace closes a lasso).
- **Select tool:** one item, Find centre lines (`0117`), dimmed when it has no subject. **Node tool:** the node kind items (Make corner, smooth, symmetric, asymmetric), then Delete, Insert nodes, Make curve and the `0172` items (Delete keep shape and others), and Find centre lines last (none while its bar is open). Items are 28 px rows, 16 px glyph, 14 px label; a dimmed item has `aria-disabled`, 40 %.
- A right-click does not change the selection.
- No Edit menu exists (`0051` removed it); the Layers tab's Duplicate button is the only visible Duplicate until `0175`.

## Acceptance criteria

1. **(Amended 2026-12-14, UX notes M1: the visible route is this menu, there is no Edit menu on any platform, `0051`.)** Given the Select or Node tool, when the menu opens (right-click, Shift+F10 or the Menu key), then its **first group** is, in this order: **Copy**, **Paste**, **Paste as new object**, **Duplicate**, followed by a separator and the items of today; with no item after the group the separator is absent.
2. Each item shows its key right-aligned in 12 px muted text: Ctrl+C, Ctrl+V, Ctrl+Shift+V, Ctrl+D; on macOS "Cmd+C", "Cmd+V", "Cmd+Shift+V", "Cmd+D". Test: the four texts on a non-macOS and a macOS run.
3. **Copy** is enabled when an object is selected (Select tool) or a node or an object is selected (Node tool), else dimmed; it does what Ctrl+C does (`0175` criteria 2, 29, 30).
4. **Paste** is enabled when the window's clipboard holds objects or nodes (`0175` ADR 0113), else dimmed; it pastes the **held copy only** and never reads the system clipboard (no permission prompt), so a picture on the system clipboard is not pasted by the menu; Ctrl+V keeps the order of `0175` criterion 13. **(Amended 2026-12-14, UX notes M3:** this holds on every host, the web and the desktop; a desktop check of the copy marker without a prompt is out of scope.**)** In the Node tool it acts as Ctrl+V does for nodes (into the edited object, `0175` criterion 33), else as Ctrl+V for objects.
5. **Paste as new object** is shown **only while copied nodes are held** (with objects held it would do what Paste does) and does what Ctrl+Shift+V does (`0175` criterion 34).
6. **Duplicate** is enabled when an object is selected, else dimmed; it does what Ctrl+D does (`0175` criterion 4), also in the Node tool (objects, never nodes). **(Amended 2026-12-14, UX notes M2:** the Layers tab's Duplicate button shows the glyph `CopyPlus`, as this item, so one symbol means one act; `Copy` is the clipboard's Copy.**)**
7. Every item is one history step or none exactly as its key (Copy none; Paste, Paste as new object and Duplicate one); the notices and refusals are those of `0175` criteria 8, 9, 31, 38. A right-click still does not change the selection.
8. While a `0172` operation bar is open, Paste, Paste as new object and Duplicate are dimmed and do nothing when pressed (as their keys, `0175` criterion 37; the menu does not open at all while a bar is open today, `0172` criterion 98, which stands); Copy stays enabled where the menu opens.
9. Given a tool other than Select and Node, then nothing changes: no menu, the right-click does what it does today.

## Out of scope

- A menu bar or an Edit menu (customer decision, `0051`); Cut (no key claimed, `0175` out of scope).
- A menu in the Pen, shape and creation tools; "Paste in place" variants; Paste style.
- Reading the system clipboard from the menu.

## UX notes

`ux-notes.md` here (glyphs `Copy`, `ClipboardPaste`, `ClipboardPlus`, `CopyPlus`); sections 1 to 10, M1 to M3 applied above.

## Links

Requirements: R-EDIT-012  PR: none yet
Related: `0175-editing-basics`, `0172-node-edit-overhaul`, `0117-centre-lines`
