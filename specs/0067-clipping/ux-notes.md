# 0067 Clipping: UX notes

ux-engineer, 2026-11-30. Written from `specification.md` (draft of 2026-11-30, criteria 1 to 44, slices 1 to 3; updated the same day for the customer's answers 522 A, 523 A, 524 A, 525 B, 526 B and the new criteria 3a to 3e and 21), `docs/design-system.md` ("Interaction conventions": no notice after a success, no operating tips, Select bar, Keyboard concept, Canvas notice slot, Action notice; rows "Select bar layout", "Flip buttons", "Guide (`0046`)", "Group toolbox", "Entered group", "Refusal outline", "Command glyphs", "Properties panel: Layers tab"), `docs/ui-elements.md` (§0 icon rule and states, §5 icon button, §13 bar, §15 tooltip, §16 notice) and the neighbours `0016` (UX notes §4 to §7), `0023` (criteria 8 to 28, UX notes), `0046` (marking style), `0050` (rows, names, flags), `0058`, `0124`.

Customer rules applied: no verbose hint or status labels on the surface (no counts, no "Done", no success notice); how a control works may be said in its tooltip; labels name a control or a state; every button has a symbol; dimmed, not hidden, only where a fixed block must not move. Items marked **(Proposal)** are the ux-engineer's and vetoable at the demo; section 8 lists them as P1 to P20. Nothing here needs a customer decision before slice 1 is built (section 9).

## 0. What is reused

| Part | Reused from | Change |
|---|---|---|
| Two bar icon buttons, always present, dimmed with a reason | Guide button (`GuideButton.tsx`, `0046`), Flip group (`FlipGroup.tsx`, `0056`) | a new `role="group"` "Clip" after Guide |
| Tooltip: name, rule, muted note by state | `0016` UX notes §7, row "Group toolbox" | texts in 2.3 |
| Refusal notice and red outline | row "Action notice" (refusal look), row "Refusal outline" | two new sentences, image frame and gradient shape as offenders |
| Entering, leaving, dimming, crumbs | row "Entered group" (`0023`), `OpenGroups.tsx` | crumb word "Clip group"; hidden content dimmed inside the group (3.2) |
| Marking style | `0046` (`--guide`, 1 screen px, dashed 2 / 2) | used for the clip while a clip group is entered |
| Hit rule "the line picks, the inside does not" | Guide (`0046` criterion 5 row text) | the clip inside an entered clip group |
| Objects panel row, eye, lock, drag | `LayerRow`, row "Properties panel: Layers tab" | two glyphs, one drag refusal |
| Group hint chip "Double-click to open" / "Enter opens it" | row "Entered group" | unchanged, shown for a clip group too |

## 1. Principle

A clip group is a group that shows its content only inside one shape. The maker learns nothing new: it is selected, moved, entered, left, deleted and duplicated like a group. Two differences are shown, and only where they matter: outside the group the canvas shows exactly the visible region (the production picture, nothing extra); inside the group the clip shows as a marking-style line and the hidden part of the content as dimmed artwork, so the maker sees what is cut away and can edit both.

## 2. Slice 1: commands

### 2.1 Where (criterion 1)

- A `role="group"` named **"Clip"** in the Select bar, **directly after the Guide button**, behind the 1 px 20 px divider, holding two 28 x 28 plain icon buttons 4 px apart (36 coarse): **Set clip**, **Release clip**. (Proposal P1.) Always rendered in the Select tool, whatever the selection (the Guide button's exception to "hidden, not disabled", extended: the always-present controls come first so nothing before them moves with the selection; the arrange and kind groups after it move right by about 85 px once, at build, never with the selection).
- Hidden only where Flip and Guide are hidden (a whole test grid selected, `gridCommandsHidden`), for the same reason.
- Not in the rail: column A is full ("Tool rail budget with Text") and column B overshoots on a laser page; the rail cap sends the 23rd command to the Select bar. Not in a context menu: the app has none (`0016` UX notes §1); one route, one place for notices. (Proposal P2.)
- The narrow class (`NARROW_SELECT_BAR_PX`, 690 px) is defined by what fits in one row; the Clip group adds about 85 px (25 px gap with its divider, two 28 px buttons, 4 px). The implementer re-measures at 800 x 600 with the panel open and records the new value and the row counts in "Select bar layout" (as `0046` did for Guide).

### 2.2 Glyphs (Proposal P3)

No Lucide glyph says "clip": `Crop` is the image crop (`CropBar.tsx`, `PhotoCrop.tsx`), scissors are banned ("Command glyphs": Cut is the clipboard's word), `SquareDashed` is Guide. So two own glyphs in `GroupGlyphs.tsx` (the Group / Ungroup family, a clip group being a group), by the "Command glyphs" rules: 16 x 16 viewBox, drawn at 16 px in the bar, 1.5 px absolute stroke, `currentColor`, solid = what shows, outline = context, gaps at least 2.8 units.

- **Set clip:** a rounded square (content, x 1.5 to 10.5, y 4.5 to 13.5, corners 1.5) and a circle (clip, centre 10 / 6, radius 4.75). The part of the square inside the circle is **solid**; the rest of the square is a 1.5 px outline (the hidden content, kept); the circle is **dashed** (2 on, 2 off, butt caps), the marking style the clip takes when entered.
- **Release clip:** the same square **whole and solid**, the dashed circle moved to the upper right, clear of the square by at least 2.8 units (centre and radius tuned on the sheet).
- Must read apart at 1x from **Intersection** (two outlined squares, solid overlap; on screen at the same time in the rail): the dashed circle is the difference. Checked on the glyph sheet at 1x, 1.25x, 2x in greyscale. Fallback if the pair does not read apart: drop the square's outline in Set clip (only the solid piece inside the dashed circle).
- The Objects panel uses Set clip's glyph as the kind glyph of a clip-group row and Lucide **`CircleDashed`** for the clip row (2.7).

### 2.3 Names, tooltips, states

Accessible names "Set clip" and "Release clip". Tooltip (`ui-elements.md` §15, bottom, max 260 px): line 1 the name (semibold) with the key, line 2 the rule, line 3 muted, the note by state; first match wins. Line 2 is the spec's tooltip text split at its colon (criterion 1). (Proposal P4.)

| Button | Line 1 | Line 2 (rule) | Line 3 (note) | Look |
|---|---|---|---|---|
| Set clip | "Set clip (Ctrl+7)"; browser build "Set clip" | "The top object clips the others." | fewer than two objects selected: "Select two or more objects." | dimmed |
| | | | top object neither a closed shape nor a text (open path, group, guide, clip group ...): "Needs a closed shape or a text on top." | enabled; a press refuses (2.4) |
| | | | a text on top: "The text stays editable." (Frage 526 B) | enabled |
| | | | slice 1, content holds an image or a gradient fill: "Pictures and shades cannot be clipped yet." | enabled; a press refuses |
| | | | otherwise: "Nothing is deleted." | enabled |
| Release clip | "Release clip" | "Clip and content become separate objects." | no clip group selected: "Select a clip group." | dimmed |
| | | | otherwise: none | enabled |

- **Dimmed** = `aria-disabled`, glyph at 40 %, no hover ground, keeps its Tab stop and its tooltip; a press does nothing and posts nothing (`ui-elements.md` "States"). Dimming means "not available now" and nothing else: a wrong top object or a picture is not that, because the press gives the useful answer with the offender in red (`0016` UX notes §4). The tooltip's note already says it before the press.
- Release clip with clip groups and other objects selected is enabled and acts on the clip groups only; the others stay selected with the released objects.
- No `aria-pressed`, no pressed look: they are commands. Focus after a press: the bar's `onReturnFocus` (mouse returns focus to the canvas, a key leaves it on the button).
- **After a success:** no notice (customer rule of 2026-10-31). The result is the feedback: Set clip leaves one selected clip group (Set clip dims, Release clip lights up, the panel's subject line reads "Clip group"); Release clip leaves clip and content selected. History steps "Set clip" and "Release clip".

### 2.4 Refusals (criteria 3, 4, 13, 17)

Refusal look of the "Action notice" (validation chip ground, `--field-invalid` ring and text, `CircleAlert`, `role="alert"`, 8 s or until the next action), **4 px under the Set clip button** for a press and in the **canvas notice slot** for the key (the Flip rule: a Select-bar command with a key). Offenders are drawn as the "Refusal outline" (2 px `--field-invalid`, white casing, open outlines, at most 200) while the notice shows. Texts are the spec's, not reworded:

| Case | Text | Red outline on |
|---|---|---|
| Top object neither a closed shape nor a text (criterion 3) | "Set clip needs a closed shape or a text on top. Nothing was changed." | the top object (a group or clip group: its leaves) |
| A text on top with no area: empty string, spaces only, single-line font, missing font (criterion 3c) | the same sentence (criterion 3c); no second wording | the text's glyph lines (single-line: centre lines, row "Refusal outline (amends, `0076`)"); an empty or spaces-only text: its selection box as the red outline (Proposal P17, there is no glyph to outline) |
| Slice 1, a picture or a shade in the content (criterion 4) | "Pictures and shades cannot be clipped yet. Nothing was changed." | every image (its frame) and every gradient-filled leaf, at any depth |
| A Boolean, Path or Offset command on a selection with a clip group (criterion 17) | "<Operation> does not work on groups. Release the clip or Ungroup first. Nothing was changed." | the clip groups' visible regions; posted where that command posts today |
| Locked (criterion 13) | not reachable: a locked object is never selected (`0050` criterion 14), so Set clip and Release clip never see one; no text added | none |

Both refusals of the first two rows apply: the first that matches wins, in table order.

### 2.5 Ungroup, Group and the other commands (criteria 7, 14, 16, 17)

- **Ungroup** (Grouping card, Ctrl+Shift+G) on a clip group releases it, exactly as Release clip. Its tooltip is unchanged ("Releases the objects of a group."): a clip group is a group. Ungroup stays dimmed only when no group of either kind is selected.
- **Group** on a selection with a clip group makes an ordinary group; the clip group becomes one of its rows.
- **Delete, Duplicate, Ctrl-copy move:** as for a group; no notice.
- **Linked clone** is absent while a clip group is selected (its rule "at least one object and no group" already covers it, criterion 16).
- **Object to path** is not shown for a clip group (a group kind, `0023` criterion 29).

### 2.6 Keyboard (Proposal P5)

| Action | Key | Notes |
|---|---|---|
| Set clip | **Ctrl+7** (Cmd+7), desktop only | Illustrator's "Make clipping mask". Chord class of the Keyboard concept: Select tool, canvas focused, once per press, gated like Ctrl+G; `preventDefault` only when it acts; with a dimmed button it does nothing and posts nothing. Matched by the typed character "7" with the physical `Digit7` as fallback (AZERTY types "è" there). Checked 2026-11-30: no row of the shortcut table or the code uses Ctrl plus a digit except Ctrl+0 (zoom reset, `0004`). **Browser build: none**, Chrome and Firefox switch to the seventh tab before the page can stop it (the "Next page" precedent, desktop only) |
| Release clip | **Ctrl+Shift+G** (Ungroup releases a clip group, criterion 7) | No own key: Illustrator's Alt+Ctrl+7 is AltGr+7 on Windows and on a German layout types "{" (the risk `0085` noted for Ctrl+Alt) |
| Enter, leave a clip group | Enter or double-click; Escape, double-click on empty canvas, a crumb | as `0023` |
| Bar buttons | Tab to the Clip group, Space or Enter | as Flip |

### 2.7 Objects panel (criteria 11, 12)

- **Clip-group row:** a group row (chevron, eye, lock, opacity readout) with Set clip's glyph as its kind glyph. Default name **"Clip group <id>"**, the form of `0050` criterion 7 ("Group <id>"); a name the maker gives it is kept (rename by F2 as any row) and goes with the group at Release clip. Row name for assistive tech "Clip group 3f9a1c, clip group, ...". (Proposal P6.)
- **Clip row:** always the **first row** under the group, whatever order the model stores (Frage 522), so the clip sits on top as in z-order. Kind glyph Lucide `CircleDashed` in `--guide` (the marking-style colour; shape, not colour, tells it apart: dashed against every solid kind glyph). Its own name stays ("Ellipse 3f9a1c"); the tooltip's muted line reads "Clip". Contrast of `--guide` on `--panel-bg` measured at build (3:1 needed for a glyph). (Proposal P7.)
- **Content rows:** unchanged, below the clip row.
- **Eye on the clip row:** toggles the clip's own flag as any eye; the clip stays in force (criterion 12), so the outside canvas does not change; inside the entered group the marking-style line is not drawn. The eye's tooltip adds the muted line "The clip still applies." (an explanation, so in the tooltip). The group's eye hides everything; the group's Opacity applies to the visible region.
- **Lock:** as any row (criterion 13).
- **Drag:** the clip row cannot leave its group: over any other target the cursor is `not-allowed` with the tooltip "Release clip to move the clip out."; a row dropped into a clip group lands below the clip row (the insertion line never shows above it); a row dropped on the clip row's upper half goes below it. Moving content out of the group by drag is allowed (as for any group). (Proposal P8.)
- **Delete the clip** (row or canvas): the group becomes an ordinary group (criterion 11): its glyph turns to `Group`, a default name to "Group <id>", the content shows unclipped. No notice; Ctrl+Z brings it back.
- **Collapsed** clip group with the selection inside: the existing "Contains the selection" diamond.

### 2.8 Properties panel (Proposal P9)

- Subject line "Clip group"; several: "2 clip groups"; mixed with other objects: "N objects" (`0023` criterion 11 form, a clip group counting as one). No count of the content.
- Style edits with a clip group selected go to the **content leaves only**; the clip keeps its style (criterion 6 keeps it for Release clip, and changing an undrawn style would surprise later). Mixed values show "Mixed" as for a group. (Needs the PO's nod, section 7.)
- No clip-specific block, no "About clipping" tab: Set clip is a command with no options, and the About pattern is for tools with several settings (`0117`). Everything a maker needs to know before the press is in the tooltip (2.3).

### 2.9 Tooltip or info panel

| Where | What |
|---|---|
| Tooltip | the rule ("The top object clips the others."), why a button is dimmed, why a press will refuse, "Nothing is deleted.", "The text stays editable.", the clip eye's "The clip still applies.", the text clip row's "Object to path to edit its nodes." (3.4), the Export SVG… line "Some laser and cutter programs ignore clip paths." (5.1) |
| Panel subject line | "Clip group" (a state, not a hint) |
| Canvas | nothing but the picture; the crumb word "Clip group" while entered |
| Notices | refusals only |
| Nowhere | counts, success lines, "clipped 3 objects", help text under controls |

## 3. Slice 1: canvas

### 3.1 Not entered (criteria 8, 9, 20)

- Drawn exactly as output: content inside the clip, no clip line, no extra mark. A clip group that is not selected looks like the shape it produces.
- **Hover, selection box, marquee, snapping, align, the drag ghost and the laser symbol pill** use the **visible region** and its box. One selected clip group draws the group box and handles of `0019`, nothing more.
- A press on the hidden part hits nothing; hover shows nothing there (the cursor tells the truth about what a click picks).
- The group hint chip after 600 ms over the selected box: "Double-click to open" / "Enter opens it" (existing).
- **Empty visible region** (criterion 20): nothing is drawn while not selected. While selected (by the panel or right after Set clip) the clip is drawn in the marking style and the box is the **clip's** box, so the maker sees where it is and can move or enter it. (Proposal P10; the spec says the box is the visible region's, which is empty here.)

### 3.2 Entered (criterion 10)

- Everything outside the group: the "Entered group" dimming (35 %, inert), unchanged.
- **Content inside the clip:** full strength. **Content outside the clip:** drawn at the same 35 % (`--context-dim`), so the maker sees what is hidden. Unlike the outside of the group it is **live**: hover box, hit and marquee work on it, because it is content the maker may move back in. (Proposal P11.) One dimming constant, two meanings told apart by hover: dimmed and inert outside the group, dimmed and live inside it.
- **The clip:** a marking-style line (`--guide`, 1 screen px, dashed 2 / 2, no fill, no casing), on top of the content. **Not** its own fill and stroke: a filled clip on top would cover the content it frames (the spec's "with its own fill and stroke" in criterion 10, section 7). The clip's style returns at Release clip. (Proposal P12.)
- **Hitting the clip:** its line within the usual 8 px picks it; its inside does not (the Guide rule), so a click inside picks the content under it. Selected, it has its normal box and handles; move, scale, rotate and the parameter handles of a primitive clip (corner radius, inner radius) work and the visible region follows each frame.
- **New objects** (Pen, shape tools, paste, drop) go into the content, on top of it and below the clip (criterion 11); they are clipped as soon as they exist.
- **Crumb:** the "Open groups" crumb of a clip-group level reads **"Clip group"** instead of "Group".

### 3.3 Node tool (criterion 10)

- With the clip selected in an entered clip group: its nodes, handles and segments as for any path, drawn on the marking-style line (the clip has no drawn stroke); the visible region and the dimmed hidden part follow every frame of a node or segment drag. No new preview: the Node tool's own preview applies.
- With a whole clip group selected (not entered) and the Node tool: as `0023` criterion 12, the nodes of every path leaf, the clip included; while the Node tool shows them, the canvas uses the entered look (clip as marking-style line, hidden content at 35 %), so a node outside the clip is never an invisible target. (Proposal P13.)
- A primitive or a compound path as the clip behaves as it does elsewhere in the Node tool (no new pill text).

### 3.4 A text as the clip (criteria 3, 3a to 3e; Frage 526 B)

- **Set clip with a text on top:** the text becomes the clip as it is, live; the result is the same clip group as with a shape (selected, no notice). The tooltip's note before the press reads "The text stays editable." (2.3). The letters' counters (O, A) are holes in the visible region, as a compound clip's holes.
- **Objects panel:** the clip row keeps the clip glyph `CircleDashed` in `--guide` (2.7; the role wins over the kind) and the text row's name rule of `0074` (the first 24 characters). Its tooltip: line 1 the whole name, muted line 2 **"Clip · text. Object to path to edit its nodes."** (Proposal P18; the one place that says how to get nodes, a tooltip, not a label).
- **Entered look:** every glyph outline of the text, counters included, is drawn as a marking-style line (`--guide`, 1 screen px, dashed 2 / 2, the dash restarting at the first node of each outline, as `0046` criterion 8 does per path); no glyph fill, no text colour. The text's own fill and stroke return at Release clip.
- **Hit:** a glyph line within 8 px picks the text; the inside of a letter picks the content under it (the Guide rule of 3.2). Selected, the text has its normal box and handles; the Select bar shows its Text group (Font, Size) and Object to path as for any selected text (`0074` criterion 11), and the visible region follows every change (criterion 3b).
- **Editing the string:** a double-click on a glyph line, or Enter with the text clip selected, opens text editing as everywhere (`0074`): caret, selection highlight and IME as built, the glyphs still drawn as the marking-style line (no switch to solid text while typing, so the maker sees the region being shaped), the visible region following each keystroke. Escape ends the edit, a second Escape clears the selection, a third leaves the clip group. Undo steps are the text's own (criterion 3b). (Proposal P19.)
- **Node tool:** a text has no nodes. With the text clip selected the Node tool shows no node glyphs and posts nothing, the same as for any text today; no pill, no notice (no new surface text). How to get nodes is the clip row's tooltip line above and Object to path's own tooltip. **Object to path** on the text clip turns it into the clip's outlines and the clip group stays a clip group with the same visible region (criterion 3a); then the Node tool edits it as in 3.3. The architect confirms that the converted clip is **one** compound path, not a group of letters (a group cannot be the clip, criterion 3). (Proposal P20.)
- **Text edited to nothing** (empty, spaces only) or a missing font later (criterion 3c): the clip group stays, the visible region is empty (3.1 empty case: while selected the clip's box shows; the entered look shows the fallback face's outlines for a missing font, and for an empty text only the text's caret while editing). No notice.

## 4. Slice 2: pictures and shades

- Criterion 4's refusal and its tooltip note go; Set clip's note is "Nothing is deleted." for pictures too.
- **Images:** the clip's edge anti-aliased at the zoom (criterion 24). The image's own Select-bar group ("Original size", Crop of `0058`) shows only for the image itself, selected inside the entered clip group (criterion 32); the clip group shows the Clip buttons. **Crop and clip stay apart:** Crop changes the picture's frame (Lucide `Crop`), Set clip limits any object by a shape (own glyph); neither tooltip mentions the other.
- **Gradient fill:** inside the entered group, a selected gradient shape keeps its gradient handles at full strength, also where they lie over the hidden part (overlays never dim, row "Entered group").
- **Trace** on an image inside a clip group (criterion 33): the Trace bar unchanged; its preview shows only the visible region. No notice that the hidden part was left out.
- **Laser page:** the Image operation preview shows dots inside the clip only; no new warning in the job gate (criterion 29); the symbol pill anchors to the visible region's box, and a leaf whose visible region is empty draws no pill. (Proposal P14.)
- **Export:** no new option, no notice (criteria 30, 31); the Export SVG… tooltip line of 5.1 covers pictures too.

## 5. Slice 3: SVG clip paths

- **No message**, as the spec says (criteria 36, 39): a clip path that imports becomes a clip group; one that cannot is ignored silently and the object comes in unclipped. The existing "Nothing in poster.svg could be imported." stays the only import notice.
- Imported clip groups are selected with the rest of the import and look like any clip group (3.1). The clip group takes the name the importer gives the clipped element (its label or id, `0024` naming); the clip row takes the `clipPath` child's label or the default "<Kind> <id>". (Proposal P15.)
- A `clip-path` whose `clipPath` child is a `<text>` still comes in unclipped (criterion 39); no message.

### 5.1 SVG export writes a clip path (criterion 21, Frage 525 B; belongs to slice 1)

- No dialog, no option, no switch, no notice after the export: the file holds the live clip of a picture as a `clipPath` (a text clip as its glyph outlines, criterion 3e); a shape, path or text is written as its clipped geometry (Frage 527 A, criterion 21).
- **The one hint** about the downside goes into the **Export SVG… button's tooltip** (the File tab's only "info panel" for export), as a muted second line under "Export SVG": **"Some laser and cutter programs ignore clip paths."** Shown only while the document holds a clip group (since Frage 527 A it concerns clipped pictures only; the sentence is unchanged, Proposal) (Proposal P16: a line that is always there for a case that is not there is noise). Not on the surface, not in the Export options, not in the export notice. The laser job needs no hint: it always gets real geometry (criterion 18).

## 6. Accessibility

- The Clip group is one more bar group in the Tab order after Guide; dimmed buttons stay focusable with their tooltip on focus.
- The selection announcer reads the new selection after Set clip and Release clip ("Clip group 3f9a1c selected"); no extra live region.
- The refusal notice is `role="alert"`; the red outline is never the only cue (the sentence names the cause).
- Under `pointer: coarse` the buttons are 36 px; nothing needs hover (the note line also shows on focus and long press of the tooltip trigger, as for Flip).
- Colour is never the only cue: the clip row's glyph is dashed, the clip line is dashed, the dimmed hidden part is told by hover.

## 7. For the product owner (criteria wording, no behaviour beyond the story)

1. Criterion 10: taken over by the PO (marking style only, P12). Criterion 21 adopted the export hint; 5.1 places it in the Export SVG… tooltip.
2. Criterion 12 "the name 'Clip group'": proposed "Clip group <id>" by `0050` criterion 7 (P6).
3. Criterion 1 tooltip "Set clip: the top object clips the others": shown as name line plus rule line (P4).
4. Not in the spec: style edits on a selected clip group reach the content only (P9); the hidden content is live inside an entered clip group (P11); an empty clip group shows the clip's box while selected (P10); the text clip stays a marking-style line while typing (P19). Each is reversible in this PR.
5. For the architect (criterion 3a): Object to path on a text clip must give one compound path, so the clip group survives (P20).

## 8. Proposals (vetoable at the demo)

P1 Clip group in the Select bar after Guide, always present · P2 no rail card, no context menu · P3 own glyphs in the Group family, `CircleDashed` for the clip row · P4 three-line tooltip · P5 Ctrl+7 desktop only, release by Ctrl+Shift+G · P6 default name "Clip group <id>" · P7 clip row first, green dashed glyph · P8 drag rules of the clip row · P9 subject line and style edits to content only · P10 empty clip group shows the clip's box while selected · P11 hidden content dimmed and live when entered · P12 clip as marking-style line only · P13 Node tool on a clip group uses the entered look · P14 symbol pill on the visible region · P15 import names · P16 the Export SVG… tooltip line only while the document holds a clip group · P17 an empty text refused with its box as the red outline · P18 text clip row tooltip "Clip · text. Object to path to edit its nodes." · P19 the text clip stays a marking-style line while its string is edited · P20 Object to path on a text clip keeps one clip (architect confirms).

## 9. Customer questions

None. The customer answered 522 A, 523 A, 524 A, 525 B, 526 B on 2026-11-30; these notes follow them (text clip 3.4, export hint 5.1). 2.7's "first row whatever the stored order" holds under 522 A.

## 10. Design-system rows to add at build

- **"Clip buttons (`0067`)"**, Select bar: the group, sizes, the tooltip table of 2.3, dimmed rules, refusals; and "Select bar layout" order (settings, Operation, Flip, Guide, **Clip**, arrange, kind groups ...) with the re-measured narrow class; the Guide row's "third exception" becomes "third and fourth".
- **"Command glyphs"**: briefs of Set clip and Release clip, the Intersection pair to keep apart.
- **"Entered clip group"**: canvas rules of 3.2 and 3.3 (hidden content at `--context-dim`, live; clip as marking-style line; clip hit by its line); "Entered group" crumb word "Clip group".
- **"Properties panel: Layers tab"**: "Kind glyphs" (clip group, clip), "Row" (clip row first, tooltip "Clip"), "Drag" (clip row stays), "Eye, lock" (clip eye tooltip).
- **"Refusal outline"**: images (frame) and gradient leaves as offenders in slice 1.
- **"Entered clip group"** also: a text clip's glyph outlines as marking-style lines, editing keeps them (3.4).
- **"Export SVG…"** (`0024` slice 4): the conditional tooltip line of 5.1.
- **Keyboard table**: "Set clip | Ctrl+7 (Cmd+7), desktop only; or the Select bar button"; the Group/Ungroup row notes that Ctrl+Shift+G releases a clip group.

## 11. Review checklist (UX review of each slice)

- Bar: Clip group after Guide in every Select-tool state; Set clip and Release clip dim and light up per 2.3 for: nothing, one object, two objects, an open path on top, a group on top, a picture in slice 1, a clip group, a clip group with others; tooltip lines exact; dimmed press posts nothing.
- Refusals: text, place (under the button; slot for Ctrl+7), 8 s, red outline on the right objects; a text on top is accepted, an empty or single-line text refused with the same sentence.
- Text clip: glyph outlines dashed green when entered, counters as holes, a letter's inside picks the content, double-click edits with the region following each key, Node tool shows nothing, clip row tooltip line, Object to path keeps the clip group.
- Export SVG… tooltip line present only with a clip group in the document.
- No success notice after Set clip, Release clip, Ungroup of a clip group, Delete of the clip.
- Canvas not entered: nothing but the visible region; the hidden part neither hovers nor hits; box and snapping on the visible region; empty clip group per 3.1.
- Entered: marking-style clip line, hidden content at 35 % and live, the outside inert, crumb "Clip group", Escape leaves; Node tool drag of a clip node updates the visible region every frame.
- Objects panel: glyphs, clip row first, names, eye tooltip, drag refusal, delete of the clip.
- Keys: Ctrl+7 acts only in the Select tool with the canvas focused, not in the browser build, not in a text field; Ctrl+Shift+G releases.
- 800 x 600 with the panel open: bar row counts recorded; nothing before the Clip group moves with the selection.
