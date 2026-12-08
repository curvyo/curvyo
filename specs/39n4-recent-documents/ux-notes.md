# UX notes: recent documents

Follows `docs/design-system.md`. The rows are the rows of Recent workspaces (`0095` ux-notes section 2), with a document icon instead of the folder icon.

1. **Place.** In the File tab, directly below the six file buttons, 12 px (`mt-3`) below them; the Export SVG section follows. Desktop only. Hidden while the list is empty.
2. **Header.** One line: "Recent" (14 px, semibold, `--toolbar-icon`) left, "Clear list" (12 px text link, `TEXT_LINK_CLASS`) right. Clear list acts at once: the list holds shortcuts only and nothing can be lost.
3. **Row.** 40 px high (44 px on coarse pointers): `FileText` glyph, file name (14 px, truncated) over the folder (12 px, `--panel-muted-fg`, truncated at the left so the end of the path stays visible), remove button `X` (28 px target, 36 px coarse) at the right. The row's tooltip is the full path; the remove button's is "Remove <name> from recent".
4. **Missing.** The second line reads "Not found", the row is 55 % opaque. A press does nothing except moving the focus to the row's remove button.
5. **Keyboard.** Every row and every remove button is a tab stop; Enter or Space opens a row. After a mouse press the focus goes back to the canvas, as for the file buttons.
6. **Names for assistive tech.** Row: "<name>, <folder>" or "<name>, not found". Remove: "Remove <name> from recent".
