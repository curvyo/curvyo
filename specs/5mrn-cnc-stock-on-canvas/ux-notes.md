# UX notes: CNC stock on the canvas (`5mrn`)

ux-engineer, 2026-12-12. Slice 1 only; slice 2 (camera) waits for `0120` (Frage kt2m A). Written for Frage t8ry A and Frage zae3 A. **(Proposal)** throughout, vetoable at the demo. No new token or colour. One new glyph: Lucide `Cuboid` (unused in `src`). No popup, hint label or success notice.

## 1. Principle

The stock is an object with a role, like a guide (`0046`): a mark on the object, not a form. Marking is an action on the selection, so it lives in the Select bar and the context menu. The thickness is a property of the selected stock, so it lives in the Style tab. The Machines tab loses its Stock block and nothing takes its place.

## 2. Convert and release (criteria 1, 2, 3, 8)

- **Stock toggle (Select bar):**
  - Where: on a CNC page, a group of its own placed **last** in the Select bar, after the Operation kind group. Being last, no earlier control moves when it comes or goes (the Bridge rule).
  - Look: one 28 x 28 button, `Cuboid` 16 px at 1.5 px, with name and tooltip "Stock" and no second line. It is a toggle with `aria-pressed` in the Guide pressed look (`--toolbar-icon-active-bg` / `-fg`).
  - Not pressed: a press converts the selection to stock, one step "Convert to stock".
  - Pressed (the stock is selected): a press releases it, one step "Release stock".
  - Visibility follows "Hidden, not disabled". The toggle is in the tree only when the selection is exactly one closed path, a closed primitive (rectangle, ellipse, polygon, star) or the stock. It is absent for several objects, an open path, text, an image or a group, and absent on laser, plotter, embroidery and drawing pages.
- **Context menu (Select tool):** one item after "Find centre lines". It reads "Convert to stock" or "Release stock", follows the same rule, and is absent where the toggle is absent. It opens by a right-click or the context-menu key (built).
- **No keyboard shortcut** (S1). The keyboard route is Tab to the Select bar group and then Space, or the context-menu key.
- **Replacing (Frage zae3 A):** converting while the page has a stock asks nothing, because the step is reversible. In the same step the old stock becomes an ordinary object with the style it had before its own Convert (S2, mismatch M3).
- **After Convert:** the stock stays selected, the toggle shows pressed, and the Style tab shows the Stock block (section 4). No notice.
- **Delete:** Delete or Backspace on the stock removes it like any object: at once, no confirm, undoable. The page then has no stock.
- **Operation kind group with the stock selected:** with only the stock selected, the group is absent (the stock is not an item). With the stock and other objects selected, a kind press assigns the others and skips the stock silently (permit over refuse, S3).

## 3. The board on the canvas (criteria 2, 4, 7)

- **Look:** the `0161` 26.2 board along the object's own outline in every view (design, Operations, Toolpath):
  - an opaque `--toolbar-bg` fill;
  - a 1.5 px ink outline over its white casing.

  Its own fill and stroke are not drawn while it is stock; they are kept for Release. A rotated rectangle or a free shape draws as itself.
- **Stacking:** the board is drawn under every item, every fixture and the toolpath, whatever its place in the Layers list.
  - Bring to front, Send to back, Page Up and Page Down leave its drawing unchanged and write no step for it (S4).
  - The Layers row keeps the object's name and adds " · Stock" (12 px muted, the " · Slot 2" pattern), with `Cuboid` as its kind glyph.
- **Hit (S5, mismatch M1):** the stock is picked **on its outline only**, as a guide is ("a click inside a closed guide does not pick it; the line does").
  - Inside the board counts as empty canvas: a press there deselects, and a marquee can start there. Without this, every press between the parts would grab the board.
  - Hover highlights the outline (the accent at 20 %).
  - Other ways to select it: the Layers row, Tab, and a marquee that encloses it.
  - **Ctrl+A leaves the stock out** (S6), so "select all, move" places the job on the board.
- **Handles:** once selected, it has the normal Select handles: resize, rotate and skew, Shift and Ctrl as for any object.
  - A primitive keeps its own handles (rectangle radius, polygon points) and stays a primitive.
  - The Node tool edits a path stock.
  - Moving the stock never moves the parts on it (S7).
- **Snapping:** the stock's nodes, corners and centre snap as any object's do (N54 kept).
- **Label (criterion 7):** "Plywood · 18 mm" ("Stock · 18 mm" for the Default material), 11 px ink.
  - Always horizontal on screen, inside the board.
  - Anchored at the **outline point nearest the front-left corner of its bounding box** (front = the bed's front, S8). The same anchor feeds `aavx` criterion 7.
  - Drawn while the board is at least 80 device px wide (as built). Not hit, not selectable.

## 4. Style tab: the Stock block (criterion 5)

- **Stock alone selected:** the Style tab shows one block, heading "Stock" (`SECTION_HEADING`), in place of Paint, Stroke, Fill, Opacity and Markers. The panel subject line reads "Stock".
  - **Thickness:** a Value field 228 px, "mm", whose bar runs from 0.1 mm to the machine's Z travel; default 10 mm. One step "Edit thickness".
  - **Into the bed:** a Value field 228 px, 0 to 2 mm, default 0.3 mm. One step "Edit into the bed" (S9, M4).
  - Value field rules (built): a drag previews and commits once, arrows step 0.1 (Shift 1), Ctrl+Backspace resets, Escape reverts.
- **Refusals:** a value out of range keeps its text and writes nothing. The field message gives the range in the `0161` 26.1 words: "Thickness is 0.1 to 80 mm." (the Z travel), "Into the bed is 0 to 2.0 mm.".
- **Stock with other objects selected (S10, M5):** the Style tab shows the normal blocks for the others and leaves the stock out of them; there is no Stock block. The subject line counts the others only.
- **Not in the block:** no Material control. The material stays the page's pick (criterion 7).

## 5. Machines tab (criterion 9)

The Stock switch and its six fields go. Nothing replaces them: no line pointing to the canvas (no hint labels). The Machine block's order closes up; the Material pick is the last row before the next group.

## 6. Notices (each at most 70 characters)

- Migration of an old `stock: {...}` record: silent; the board appears where it was.
- Damaged thickness (criterion 10): "Stock thickness was out of range. It is now 10 mm." (status look, canvas notice slot, once per open).
- The checks keep their `0161` words: "Profile 2 cuts 1.7 mm into the bed.", "Pocket 1 cuts outside the stock.".

## 7. Keyboard

| Key | Where | Does |
|---|---|---|
| Tab, then Space or Enter | Select bar Stock toggle | Convert or Release |
| Context-menu key / Shift+F10 | canvas, Select tool | Opens the menu with the Stock item |
| Delete, Backspace | stock selected | Removes it (undoable) |
| Arrows, M, R, S, K, H, V | stock selected | As for any object |

No new letter or chord.

## 8. Decisions for veto (Proposal)

- **S1** No shortcut for Convert or Release.
- **S2** A replaced stock gets back its pre-Convert style.
- **S3** Kind buttons skip the stock in a mixed selection.
- **S4** Arrange commands do not change the board's drawing.
- **S5** The stock is hit on its outline only.
- **S6** Ctrl+A leaves the stock out.
- **S7** Moving the stock does not move parts.
- **S8** The label anchor is the outline point nearest the box's front-left corner.
- **S9** The step "Edit into the bed".
- **S10** With a mixed selection there is no Stock block.

## 9. Mismatches for the product owner

- **M1 (criteria 2, 4):** "stays selectable and movable … like any object". Add: "picked on its outline only (S5); inside the board a press is a press on empty canvas; Ctrl+A leaves it out (S6)". Test: a press inside the board deselects, and a press on its outline selects it.
- **M2 (criterion 1):** "the object's menu (or the Select bar)". Name both places: the Select bar toggle "Stock" (`aria-pressed`) and the Select tool context menu item "Convert to stock" / "Release stock". Also add: "a closed path, a closed primitive or the stock itself"; groups, clones, compound paths and text are not offered (M6).
- **M3 (criterion 3):** "outline, no stock mark" is ambiguous. Use: "the old stock becomes an ordinary object with the style it had before it was converted". Criterion 8's Release does the same.
- **M4 (criterion 5):** Into the bed has no step name. Use "Edit into the bed".
- **M5 (criterion 5):** add the case of the stock selected with other objects (S10).
- **M6 (criterion 1):** a compound path whose outlines are all closed (a board with a cut-out): is it offered? Recommendation: not in slice 1 (hidden); a later revision can add it, because `aavx` 6 would need a prism with holes. Default: hidden.
- **M7 (criterion 7):** "front-left corner" is not defined for a rotated or free outline. Use S8 and name it in `aavx` criterion 7 too.
- **M8 (criterion 2):** add that the board is drawn under everything whatever its Layers place, and that its Layers row reads "<name> · Stock" (S4).
- **M9 (Removed):** the design-system row "CNC stock" says the Document tab, but the spec and the code say the Machines tab. The row is replaced when this slice lands (UX owner).
