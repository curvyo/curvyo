# QR code tool: the code family out of Generators, into a tool of its own in the toolbar

Status: Draft (Frage q6ax has a default; none blocks)
Priority: Should
Origin: Customer (2026-12-07, translated, after testing): "I want to take QR codes out of Generators and make them their own tool in the toolbar." Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Related: `0144` `qr-and-barcodes` and `0170` `qr-studio` (the object and its settings, unchanged), `0141` and `0151` (the Generators tool, revised), `0112` revision 2026-12-07 (grid settings in the Style tab, the same model).

## User value

As a maker who puts QR codes on cut and engraved parts I want to reach them from the toolbar like a rectangle or a text, so that I do not look for them among the box and gear generators.

## Built today (verified in `frontend/src`)

The Generators tool (`ToolRail`, "More tools" card, no letter) opens `GeneratorsBar`: one segment group "Generator", none armed on entry (`0151`); a segment arms, the next click places one object (centred at the click, `0141` UX notes). The **Code** segment places the code family (`0144` criterion 5: QR code, EAN, Code 128, Code 39, Data Matrix; the symbology last used, the first of a session is QR). The code's settings live in the **Generator block at the top of the Style tab** (`GeneratorBlock`, `QrContentGroup` and the other `Qr*` groups), not in the bar.

## Acceptance criteria

1. Given the toolbar, then there is a **QR code tool** with the `QrCode` glyph (tooltip "QR code tool", shortcut shown as for the other tools). **(Proposal)** It is the next button of the More tools card after Generators, shortcut **Q** (free today; Escape or S leaves it, as for every tool). The tool is available when the code generator kinds are on, as the Generators tool is today. The main card, full already (Select, Pen, Node, Rectangle, Ellipse, Polygon/star, Text, Pencil), is not extended.
2. Given the tool, when the maker presses on the canvas, then one code is placed with its centre at the press point, with the defaults of `0144` criterion 5 (content "https://example.com", the remembered values of the session where `0151` slice 2 remembers them), selected, one undo step "Add QR code"; the tool stays active and the next press places the next one (as the Generators tool does after a place, `0151`). **(Proposal)** A press and drag draws the code's box like the Rectangle tool does: the box is square, from the press corner (Shift or Alt as for the shape tools), and the Width of the code follows the box (`0144` criterion 5: Width writes Module size); a plain click uses the default width. Nothing is armed first: there is no segment to press (the customer rule of `0151` slice 1, nothing armed automatically).
3. Given the tool, then the options bar holds only the choice of **what** to place: **(Proposal, Frage q6ax A)** the group "Code" of toggle segments, one per symbology (QR code, Data Matrix, Code 128, Code 39, EAN-13, EAN-8, UPC-A as the built kinds are), exactly one pressed, QR code on entry, the pick remembered for the session. No parameter field is in the bar: the settings are in the Style tab (criterion 4). With Frage q6ax B the bar has no controls at all.
4. Given a selected code, then its settings are the **Generator block at the top of the Style tab**, unchanged in content, order and look (`0144` groups Content, Size, Modules, Finder, Error correction, Logo, Colours, Advanced and the `0170` groups), whichever tool is active when it is selected, and the options bar with the Select tool is the normal Select bar. This is the model `0112` criteria 34 to 38 give the test grid.
5. Given the Generators tool, then **its bar no longer offers a Code segment**: the code family is not placed from there. The Generators tool keeps Box, Gear and the other generators and is unchanged otherwise; when no kind remains it is not drawn (`0141` criterion 1). The Generators tool no longer handles code kinds in `useGenerators` and `generatorsBarWords`. Obsolete code is deleted in the same PR (the Code segment, its glyph entries `QrCode` and `Barcode` in `GeneratorsBar` if no other kind uses them, tests that placed a code from the Generators bar are moved to the new tool).
6. Given a document that holds QR codes or other codes (made with the Generators tool before this change), then it opens exactly as stored: same object, same parameters, same outline, same Style tab block; nothing is converted, nothing is lost; saving it again changes no byte of the code records. No `format_version` change is expected; the architect confirms in the PR (the object kind and its record are not touched, only the way a new one is placed).
7. Given the Properties and Style tabs, Convert to paths, scan checks, series (`0170`), clipboard, Undo and Redo, then they behave exactly as for a code made before; a code placed by the new tool is indistinguishable from one placed by the old Code segment with the same values.
8. Given keyboard use, then the tool is reachable by its shortcut and by Tab in the rail (one tab stop per button, as the other tools); the symbology group is a radiogroup with arrows; the first Escape returns the keyboard to the canvas, the second leaves the tool; no hint labels, no success notice after a place (only failures, e.g. "No solution", keep their existing lines).
9. Given the tool bar and the rail, then the accessible names are "QR code tool" and "Code" and no tooltip is longer than the other tools' (consistency: the design system's tool tooltip pattern).

## Out of scope

- New symbologies, new code settings, a settings dialog, or moving the groups of the Style block; the `0170` content types stay as built.
- Moving Box, Gear or other generators out of the Generators tool.
- Placing by pasting text or by file drop (`0170`'s clipboard route stays as built).

## Questions for the customer

**Frage q6ax [CODE-FAMILY]: the customer said QR codes. Does the new tool carry only the QR code, or the whole code family?** The Generators entry today is one "Code" segment for QR, Data Matrix and the 1D barcodes (`0144` criterion 5, slice 2).
- A: the whole family moves; the tool's bar has the symbology segments, QR first (criterion 3). One home for codes; nothing is left behind in Generators that is also a code.
- B: only the QR code moves; the barcodes and Data Matrix stay in Generators as a segment "Barcode"; the QR tool has no bar controls.
- C: only the QR code moves and the Symbology of an existing code stays a field in the Style block (nothing placed from the bar); same as B for placing.
Recommendation A. Default A if unanswered (the amount of work differs little; B and C split a family that shares one object and one block).

## Links

Requirements: R-EDIT-056
Revises: `0141` criterion 1 and `0151` slice 1 (the Generators bar loses the Code segment), `0144` criterion 5 (the Code segment becomes the QR code tool)
Depends on: `0144`, `0170`, `0141`, `0151`; shares the Style-tab model with `0112` revision 2026-12-07
PR: not yet
