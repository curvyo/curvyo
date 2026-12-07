# Laser page polish: Bridge on text, Test grid tool, clone drop, operation pill remove

Status: Done (PR #534)
Priority: Should
Origin: Customer, 2026-11-28 (translated): "Now the Bridge text fix. Then: the test grid tool may only be visible when a laser page is active; now it is greyed out, it should be gone completely. When you drag a linked clone onto the laser page, the view jumps to the centre; expected: the view stays as it is. When you place a laser test grid, it stays in test grid placing; it should switch to selection, like all other tools. Then I want 3 px more padding left and right in the operation pill, and on hover over an operation an x should appear; one click arms it (red), the next click deletes it (we already have armed operations several times)."
Depends on: `0156` (Bridge), `0112` (Test grid), `0049` (linked clone), `0101` (operations, assignment), `0164` (operation pill, ToggleButton/armed looks).

## Acceptance criteria

1. **Bridge on text.** Given a text object (for example 10 mm high) on a laser page, when the maker presses Bridge, then the result has the size and place of the text's outlines (Object to path) within 0.01 mm, and Undo restores the text with its size, font and place unchanged. Test: a session test that bridges a 10 mm text and compares the result's bounds with Object to path, then undoes and compares the text node byte for byte (found in the UI review of PR #529: the text looked much smaller after Bridge and Undo did not restore its size).
2. **Test grid tool only on laser pages.** Given a page that is not a laser page, then the Test grid tool is absent from the tool rail (not greyed); on a laser page it is shown. The rail does not leave a gap. Test: rail model test per page kind.
3. **Linked clone dropped on a laser page keeps the view.** Given a linked clone dragged onto a laser page (or any page), when it is dropped, then the view (zoom and pan) is the same as before the drag. *Amended by `rdah-page-drop-keeps-active`:* and the active page is the same too; the in-place switch is gone. Test: session/frontend test comparing the view before and after the drop.
4. **Test grid placing returns to selection.** Given the Test grid tool, when the maker places a grid, then the tool switches to Select with the new grid selected, as every other placing tool does. Test: tool state after placement.
5. **Operation pill padding.** The operation pill on the canvas has 3 px more padding on the left and on the right than in `0164` (the symbols stay centred; the pill keeps clear of handles per `0164`). Test: render-core pill width test.
6. **Remove an operation from the pill.** Given the pill of an object on a laser page in View: Operations, when the pointer hovers one operation symbol, then that symbol shows an × in its cell; a click arms it (the cell turns red, the armed look of `--destructive`/inline delete confirm in `docs/design-system.md`); a second click on the armed cell removes the object from that operation (one undo step named like the existing unassign step); moving the pointer away, Escape, or a click elsewhere disarms it. Only one cell is armed at a time. Test: session tests for hover, arm, remove, disarm and undo; render-core test for the × and armed looks.

## Found on the way

Criterion 1 is not a geometry bug: the session test and the browser check show the bridged glyphs at the size and place of Object to path. The "smaller" look is the selection box: a text's box is its line box (20.2 mm high for a 10 mm "Hello"), the Bridge group's box the glyph bounds (about 11 mm). The test stays as the guard. Fixed in the same PR:

1. After Bridge the result group was selected by its group id, so no selection frame was drawn until a click; it is now selected by its leaves, as Group does.
2. A selected linked clone of a text, group or image drew its frame and handles at the document origin (none on screen after a zoom); its box is now the box of its drawn leaves.
3. Bridge on a linked clone of a text said "The selected object has no area.", on a placed page "Images can't be used with this command.". Weld reads no outline from such clones either, so Bridge keeps refusing them, now by their cause: "Linked clones can't be bridged. Use Unlink clone first." and "Placed pages can't be bridged.".
4. A library drop onto a slot of another laser page activated it with a pan; it now switches the page in place, as every drop of criterion 3. *Amended by `rdah-page-drop-keeps-active`:* the active page stays; the drop lands on the slot's page without activating it.
