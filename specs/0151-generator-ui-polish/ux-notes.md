# 0151 Generator UI polish: UX notes, slice 2 (set up, then place)

> **Customer decisions of 2026-11-28 (after PR #535), superseding every "stays armed" below:** a placement
> by click or Enter (and a place from the Library) returns to the Select tool with the new object selected
> and the segment released; the right mouse button never places or changes the arming in the Generators
> tool; with nothing armed, a click on an object selects it and switches to Select, a click on empty canvas
> does nothing. See `specification.md`, "Customer decisions of 2026-11-28 (on the merged slice 2)".

ux-engineer, 2026-11-28. Criteria 9 to 18 of `specification.md`; the base is concept A of `ux-preview.md`
section 2 and its mockup frames 1 to 3. Read against the shipped slice 1 (`GeneratorsBar.tsx`,
`GeneratorBlock.tsx`, `PropertiesPanel.tsx`, `session/generators.rs`, `generators/source.rs`,
`generators/handles.rs`, `session/keys.rs`), the UX notes of `0141` (sections 1, 2, 3, 7, 13), `0144`
(2, 5, 11.3, 11.4, 11.7), `0147` (2), `0149` (1.2, 2, 4) and `docs/design-system.md`. Every choice not
written in a criterion is **(Proposal)**. No new token, no new component, no hint line, no notice text.

Words: **armed**, **segment** as in slice 1; the **pending object** as in the spec; the **pending block**
is the Generator block of the pending object.

## 0. Three places where these notes differ from the criteria (for the product owner)

1. **Subject line wording (criterion 9).** The subject is "New " plus the kind's sentence noun (the
   `noun()` of `curvyo-ui-core/src/instance_notice.rs`, the same word as the step "Add <kind>"): "New box",
   "New gear", "New rounded box", **"New path box"** (not "New box from path"), and for the Code segment
   the armed symbology, **"New QR code"**, **"New EAN-13"** (not "New code"). Reason: after the click the
   same block reads "Path box" / "EAN-13" (criterion 11, `0149` section 4, `0144` section 11.3), so only
   the word "New" goes. A symbology switch changes the subject in place. **(Proposal)**
2. **Box from path keeps the shipped pick mode (criteria 5 and 14).** What shipped is `0149` section 1.2:
   the segment is never disabled, the box is built from the **outline clicked** (Enter: from the
   selection). The criteria's "armed only while one closed object is selected, disarmed when it stops"
   was not built in slice 1. With "stays armed" it would also disarm the segment at every placement,
   because the new path box is selected and is not an outline, and a disabled segment needs an exception
   to "Hidden, not disabled". So: pick mode, as section 5 here. The hint "Select one closed shape first."
   is moot. **(Proposal)**
3. **No knobs while armed (criterion 11).** Knobs are drawn and dragged in the Select tool only
   (`handles.rs`); the tool stays Generators after a placement, and there a press means "place". One
   meaning per press: the placed object shows its selection marks and its block, the knobs come back in
   Select (the second Escape). The alternative, "a press on a knob of the selected object drags it, beats
   placing", puts a drag target inside the place target at the very spot where the next click lands.
   **(Proposal)**

## 1. Arming: the Style tab and the pending block (criteria 9, 17)

1. **Arming switches to Style.** A press on a segment (mouse or keyboard) makes **Style** the active tab
   and shows the panel body if it was hidden, from every tab, History, Layers and File included. This is
   the stated exception of `0141` section 2, moved from "on placing" to "on arming"; placing keeps it
   too (criterion 11), so a maker who went to Layers while armed sees the placed object in Style.
   Focus does not move (a mouse press returns it to the canvas, a key press keeps it on the segment, as
   built). **(Proposal)**
2. **Style is enabled while armed**, also with an empty selection (today dimmed and `aria-disabled`
   then; recorded exception `0043` of "Hidden, not disabled"). Released with nothing selected, it dims
   again.
3. **Header row.** Tab name "Style", subject line "New gear" (section 0 item 1), 12px
   `--panel-muted-fg`, ellipsis and tooltip as every subject line, not a live region. Not the only place
   for the fact: the pressed segment (`aria-pressed`) and the block's group name say it too.
4. **The pending block** is the Generator block of the kind, **built from the same schema and the same
   component**: same groups and order, headings, Value fields with their tracks, switches, strips, reset
   slots, clamps, conditional rows (hidden, not disabled), Advanced collapsed or open as for a placed
   object. `role="group"`, named by the subject ("New gear"). Then nothing: **no Stroke, no Fill**, no
   Opacity, no clone or page blocks. **Out of the tree** in the pending block (they act on an object that
   does not exist): Convert to paths, Replace outline, the parts list with Detach and Attach. The 16px
   gap before Convert to paths goes with it.
5. **A selection that exists at arming stays** (criterion 17): selected, its selection box drawn, not in
   the panel. Several selected objects, a group, a text: the same.
6. **On the canvas nothing changes at arming** except the ghost (section 2) and the crosshair.
7. **Release** (press the armed segment, Escape, leaving the tool, the kind's extension switched off):
   block and ghost go in that frame. The tab: if Style is still the active tab and nothing was placed,
   the tab **returns to the one active before arming** (Document, Layers, History, ...); if something was
   placed, Style stays and shows the selection; if the maker chose another tab while armed, nothing
   changes. **(Proposal)**

## 2. The ghost and its resting point (criterion 10)

1. **Look and size** as built: the "Drag ghost" look (1.5px `--drag-ghost` on the white casing, no
   fill), true size, the reduced drawing per kind (`0141` section 2, `0147` section 2, `0144` sections 2
   and 11.3), an 8px ring under 6px on screen, snapping as a Select move. **Drawn from the pending
   values**, not the factory values.
2. **Pointer over the canvas:** centred on the pointer, as built.
3. **Pointer leaves the canvas** (to the panel, the bar, the rail, out of the window): the ghost **stays
   where it was last drawn**, in the same look; it does not fade or blink. Over the Generators bar counts
   as off the canvas.
4. **Pointer not over the canvas since arming:** the ghost rests at the **centre of the visible canvas**.
5. **The resting point is a document point**, so pan and zoom keep it on the same spot of the drawing.
   When pan or zoom puts it outside the visible canvas, it moves to the centre of the visible canvas.
   **(Proposal)**
6. **Enter places at the ghost** (pointer over the canvas: the pointer; else the resting point). This is
   slice 1's "at the pointer, else the centre of the visible canvas" plus the resting point, so what is
   drawn is where Enter places. **(Proposal)**
7. **Live while editing.** Every tick of a Value field drag, every step and every keystroke of a text
   field redraws the ghost at its resting point. Ticks coalesce to the frame, the latest wins, the
   previous ghost stays until the next is ready: never blank, never half a gear (`0141` section 7).
   Values the generator refuses: the ghost keeps the last outline it could draw.
8. **After a placement** the ghost is not drawn until the pointer moves over the canvas again (it would
   lie exactly on the object just placed); the resting point stays the click point, so Enter places a
   second one there, as two Enters do today. **(Proposal)**
9. Box from path has no pointer ghost (`0149` section 2); section 5.

## 3. Placing, the panel after the click, and back to "New <kind>" (criteria 11, 12, 15, 17)

1. **Click** on the canvas (or press-drag-release, or Enter with focus on the canvas): one object with
   the pending values, centred there, on top of the active layer, selected (the click replaces the
   selection), one step "Add gear" / "Add EAN-13". The segment stays armed, the tool stays Generators.
2. **The panel shows the placed object in the same frame**, and the block does not move: the subject
   turns "New gear" to "Gear", Convert to paths and the Style sections (Stroke, Fill, Opacity) join below,
   Replace outline and the parts list appear where they belong. Every edit is an undo step as today.
   Scroll position is kept (the block is the same block, not a tab change). No knobs (section 0 item 3).
3. **The next object** starts from the remembered values (criterion 12), which are now the placed
   object's: editing the placed gear (Teeth 40) also sets up the next one, and the ghost follows its
   commits when the pointer is back on the canvas. That is why the panel **does not go back to "New
   <kind>" by itself** after a click: one block, one meaning, and the object just placed stays in front
   of the maker. **(Proposal)**
4. **When "New <kind>" is shown:** from arming until the selection changes; and again whenever the
   selection becomes **empty** while armed (Undo of the placement that restores an empty selection,
   Delete; Escape does not empty it, it releases). **When the selection is shown instead:** after any change of
   the selection while armed (a placement, a Layers row, Undo or Redo that restores a selection,
   Ctrl+A); the segment stays armed and the ghost keeps the remembered values (criterion 17). To set up
   the next one apart from the placed one: press the segment twice (release, arm). **(Proposal)**
5. **A press in the panel never places and never releases** (like the bar, `data-placement-keeps`): a
   field drag that ends over the canvas does not place either.
6. **Remembered values** (criterion 12): the reset slots show and reset against the **factory value**,
   never against the remembered one. A reset in the pending block is an edit (it counts for the memory,
   criterion 12, last sentence) and no undo step. Nothing of it is in the file, the app settings or the
   History list.
7. **Undo** (criterion 15): edits of the pending block are not steps; Ctrl+Z while armed undoes the
   document's last step as always and leaves the pending values alone. Undo of the placement removes the
   object, the segment stays armed, the pending values are the ones placed.
8. **Pages and layers** as built: a locked or hidden target layer refuses the placement with today's
   notice; a sketch page has no More tools card.

## 4. Codes before placing (criterion 13)

1. Arming Code arms the session's last symbology (QR code first), as built; the subject reads "New QR
   code". The block's first group is **Symbology**, then Content and the rest, exactly as `0144` sections 3
   and 11.4.
2. **A press in the Symbology strip switches the pending code**: no step, the subject ("New EAN-13") and
   the bar glyph (`QrCode`, `Barcode`) follow in the same frame, the carry-over rule of `0144` section 11.4
   applies (an untouched default follows the symbology, typed content is kept).
3. **Content** previews the ghost on every keystroke; commits as on a placed code (Enter or Ctrl+Enter
   commit and return to the canvas, Tab and a press elsewhere commit, Escape restores). The check digit
   rules of `0144` section 11.7 apply at the commit, with the 3s status "Check digit corrected." under
   the field.
4. **Invalid content:** the error line of `0144` sections 5 and 11.7 under the field (`TriangleAlert`
   12px, 12px `--field-invalid`, 2px border, `aria-invalid`, `aria-describedby`, announced once,
   lasting). The ghost keeps the last valid code of this pending object; when there was none (the
   remembered content is invalid), the ghost of the symbology's default content. No new look. **Placing
   is not blocked**: the placed code carries the No solution outline and the same line, as `0144` section 5.
5. Content is remembered with the other values (criterion 13, **Proposal** of the PO); its reset slot
   leads back to the symbology's default content (`0144` section 11.3 table), not to an empty field.
6. **Font row:** a press opens the Fonts tab as on a placed code; a face picked there writes to the
   pending code, the segment stays armed, and the Fonts subject line reads "New EAN-13: Source Sans 3
   Regular" (the "Next text: ..." precedent). **Loading font:** the block shows "Loading font…" with the
   rows inert, and a click places nothing until the face is there, as built. **(Proposal)**

## 5. Box from path (criterion 14; section 0 item 2)

1. **Armed in every selection** (pick mode, `0149` section 1.2). The block "New path box" shows the path
   box's groups (Size, Joints, ...) and **no source row** (`0149` section 4: the block draws none), no
   Replace outline.
2. **Hover:** an eligible outline under the pointer is outlined 2px `--hover-box` with its corner crosses,
   bend hatch and seam tick, drawn with the **pending Corner angle** (today the default 25°), redrawn live
   while Corner angle is dragged in the panel and the pointer rests over that outline. Cursor `pointer`
   there, the arrow elsewhere. This is the existing hover with one value changed, so it is in this
   slice; the marks on a **selected** outline without a hover stay out (slice 2b). **(Proposal)**
3. **Click** on an eligible outline, or **Enter** with one eligible outline selected: the box is built
   with the pending values beside the outline (`0149` section 4), one step "Add path box", selected, the
   panel turns to "Path box" (section 3.2). **The segment stays armed** (criterion 11's rule for every
   segment; slice 1 still returned to Select here), so the next outline click builds the next box.
   Refusals as built ("Select one closed outline. Nothing was changed." and the two texts of `0149` 1.1,
   canvas notice slot), the segment stays armed. **(Proposal)**
4. **Select bar Box from path** (no tool, no arming) builds with the remembered values of criterion 12,
   because GEN-VALUES says a new object of a kind starts from them. **(Proposal)**
5. **Replace outline** stays what it is: a pick for the selected box, its block keeps "Path box", no
   pending object; Escape returns to Select at once, as built.

## 6. Keyboard and Escape (criterion 16)

1. **Tab bridge.** While armed, Tab on the bar's Tab stop goes to the **first control of the pending
   block** (the Symbology strip for codes, the first Value field otherwise); Shift+Tab on that control
   goes back to the bar's pressed segment. Inside the block, Tab order is screen order (`0141` section
   13). Shift+Ctrl+F reaches the same first control from anywhere, as today. **(Proposal)**
2. **A field behaves as in the Properties panel:** a Value field opens its entry with Enter or F2; Enter
   in the entry commits and returns focus to the canvas, so a **second Enter places**. Enter never
   places from a field. **For the implementer:** the keydown that commits (Enter, Ctrl+Enter in Content)
   and the one that restores (Escape in a field being typed) are consumed there and do not reach the
   canvas's place or release handling.
3. **Escape cascade while armed**, one step per press, key repeat ignored:
   1. a field being typed is restored (focus stays in it);
   2. a drag in flight is cancelled (a Value field drag, a press-drag on the canvas; the release then
      places nothing);
   3. the armed segment is released (focus goes to the canvas, since the block it was in is gone;
      from the bar it stays on the segment);
   4. the tool is left for Select.
   Escape on the tab strip keeps its rule (focus to the canvas, nothing else) and is not a cascade step.
   Replace outline: Escape returns to Select at once.
4. **No pointer needed** except for the place itself: arm (Space or Enter on the segment), Tab into the
   block, set the values, Escape or Enter to the canvas, Enter to place at the ghost.
5. No new key, letter or chord.

## 7. Empty and edge states

| State | Bar | Panel | Canvas |
|---|---|---|---|
| Tool active, nothing armed | No segment pressed | As before arming: the selection, or Document; Style dimmed with nothing selected | Arrow, no ghost |
| Armed, never over the canvas | Segment pressed | "New <kind>" block | Ghost at the centre of the visible canvas |
| Armed, pointer off the canvas | Pressed | "New <kind>", or the selection (section 3.4) | Ghost at rest |
| Armed, values the generator refuses | Pressed | The block with its clamp notice or reason line as for a placed object | Last drawable ghost |
| Box from path armed, no eligible outline | Pressed | "New path box" | No hover; click on nothing does nothing, Enter refuses (section 5.3) |
| Code, font loading | Pressed, "Loading font…" tooltip | "Loading font…", rows inert | Ghost as soon as drawable; click places nothing yet |
| Kind switched off while armed | Released (none) | Block gone | Ghost gone |
| No generator enabled | Bar not drawn (as built) | Unchanged | Arrow |

## 8. Accessibility

- The pending block is `role="group"` named "New gear"; fields carry the names they carry on a placed
  object ("Gear teeth"). Arming is announced by `aria-pressed` on the segment; the subject is not a live
  region (row "Header"). The code error line is announced once, as built.
- Contrast and hit targets: existing tokens and components only. Nothing animates.
- Large documents: the ghost is the reduced drawing, coalesced per frame; the CPU-time test per kind of
  criterion 18 covers the biggest default ghost (thread CPU time, `curvyo-editor-wasm/tests/cpu_time/`).

## 9. Lines this supersedes when slice 2 is Done

- `0141` section 1 "no parameters before placing (they are in the panel once the object exists)";
  section 2 "Off the canvas it is gone" (now: it rests), "Placing shows the Style tab" (now also on
  arming, section 1.1), "Enter places at the pointer ..., else at the centre" (now: at the ghost);
  section 3 "the Generator block of a selected generated object" (also of the pending object).
- `0149` section 1.2 and section 4 "back to Select" after a pick from the bar (now stays armed; Replace
  outline unchanged); section 1.2 "at the default Corner angle (25°)" (now the pending one).
- `ux-preview.md` section 2, concept A step 4 "selected, Select tool" (the tool stays, slice 1 criterion 5).

## 10. For `docs/design-system.md` when Done

- **Active tab:** arming a generator shows Style (and the body) from every tab; release returns to the
  tab before arming when nothing was placed.
- **Hidden, not disabled:** the `0043` Style tab exception is lifted while a generator is armed.
- **Escape cascade:** the Generators line "field restored, drag cancelled, armed generator released,
  tool left".
- **Drag ghost:** the generator ghost rests at its last point (a document point) while the pointer is off
  the canvas, at the centre of the visible canvas before it has been on it; Enter places at it.
- **Generator block:** a new row "Pending generator block" (subject "New <kind>", no Stroke and Fill, no
  object actions, no undo steps, reset against the factory value).

---

# Slice 3: presets (UX notes, aligned with the criteria 19 to 30 and ADR 0105, 2026-11-28)

ux-engineer, 2026-11-28. Customer 2026-11-28: generator presets live in the maker's profile and travel
to the other devices by sync when a toggle is on. Built on slice 2 (sections 1 to 10 above, shipped in
PR #535) and on concept C of `ux-preview.md` section 2, reduced to its presets. Precedents, copied rather
than invented: the Machine block's profile picker (`0026` UX notes sections 2, 3, 5; design-system row
"Machine block (profile picker)"), the library sync toggle of `0116` (UX notes sections 1 to 5; row
"Library sync toggle (`0116`)"), the Trace Preset rule "after an edit, Custom" (row "Trace Preset
button and menu"), the Inline delete confirm and the canvas notice slot. **Every choice is (Proposal)**
unless the criteria say otherwise. The product owner aligned these notes with the spec and ADR 0105 (the lead decided: the Library is in this slice, PRESET-SYNC default B, content kept by default). No new token, no new component, no popup, no hint
line. Every text with a name or a number is formatted in Rust (`curvyo-ui-core`).

Words: a **preset** is a named, stored set of values for one generator kind (every row of the kind's
block: Symbology and Content for a code, Corner angle for a path box, the font face of a code). The
**preset row** is the block's first row; the **preset list** is the inline list it opens.

## P0. Readings and choices (for the product owner and the architect)

1. **"The maker's profile"** is read as the per-user libraries of `0116` (fonts, machine profiles,
   materials): presets are one more per-user library, per device, not in the document, not per
   workspace. Not the machine profile.
2. **Presets live in two places that list the same records:** the Generator block's preset row, pending and
   placed (P1 to P4), and a built-in **Generators** set in the Library browser (P9; customer wish C,
   decided by the lead). The Generators bar stays as it is (arming is its job); the segment gets **no
   menu**. Placing from the Library never arms a segment. **(Proposal)**
3. **No link from a placed object to its preset.** Applying copies the values; the object stores no
   preset id, so the file format does not change and there is no "Differs from preset" state. The
   preset row shows where the values came from by the Trace rule (session state, no value comparison,
   P1.3). **Update preset** (criterion 23) overwrites a stored preset from the block's current values
   (P2.4, P4.6). **(Proposal)**
4. **Content is part of a preset by default** (criterion 28, Frage 465 PRESET-CONTENT default A): a code's
   text is kept unless the maker unticks "Keep the content" (P4.5). A preset without content leaves the
   target's content as it is.
5. **Session memory stays unsaved** (slice 2 criterion 12; the spec's Out of scope "saving the
   remembered values anywhere"). A preset exists only where the maker pressed Save as preset.

## P1. The preset row

1. **Place.** First row of the Generator block, in the pending block ("New gear") and in the block of a
   placed object ("Gear"), above the Symbology group of a code and the first group of every other kind.
   No heading (the button names itself, as the Machine block's profile row). 8 px to the first group's
   heading below. Absent for a generated object whose kind this version does not have or whose extension
   is off (that object has no block, `0141` section 12).
2. **Controls**, 28 px high, together 244 px: the **preset button** (212 px, the `0026` profile button:
   white ground, 1 px `--field-border`, `rounded-[5px]`, the label at the left with an ellipsis,
   `ChevronDown` 16 px at the right, `ChevronUp` while open, `aria-expanded`, tooltip "Preset" `side="left"`),
   4 px, the **Save as preset** icon button (28 x 28, `BookmarkPlus`, name and tooltip "Save as
   preset"). Both always present, also with no preset yet.
3. **Label of the button** (the Trace rule): the name of the preset last applied to these values in
   this session, until any value of the block is edited (a field commit, a strip press, a reset slot, a
   knob drag on a placed object); then, and whenever no preset was applied, **"Custom"**. Stored state,
   no comparison of values: setting the values back by hand keeps "Custom". The pending object keeps
   its label with its remembered values (release and arm again: still "Box 3 mm plywood"); a placed
   object reads "Custom" after a reload (P0 item 3). Accessible name "Preset, Box 3 mm plywood" /
   "Preset, Custom".
4. **Rename and delete in the list change the label**: a rename of the applied preset shows the new
   name; a delete of it shows "Custom".

## P2. The preset list

1. **Open and close** as the `0026` profile list: the button toggles the list **directly under the
   preset row**, pushing the block down (the inline-group exception, no popup). It closes on a pick, a
   second press of the button, Escape (focus back to the button), a tab change, the armed segment
   released, the selection changed, and a press on the canvas (that press still does what it does: in
   the Generators tool it places, P3.2).
2. **Contents.** The presets of **this kind only**, A to Z by name (case-insensitive, then by the time
   saved). A code block lists the **armed symbology's** presets only (ADR 0105 kind per symbology); applying never switches the symbology. At most 5 rows,
   then it scrolls inside itself (220 px); 200 rows draw within the `0026` budget.
3. **Focus on open**: the row of the applied preset, else the first row. The list is **one Tab stop**
   (`role="listbox"` "Gear presets"), Up, Down, Home, End, Page Up and Page Down between rows.
4. **Row** (44 px, the `0026` list row): check slot 16 px (`Check` on the applied preset while the label
   names it), name 14 px with an ellipsis, line 2 12 px `--panel-muted-fg`: the preset's values that
   differ from the factory value, in block order, at most three, " · " between, then "+ 2 more" when
   there are more ("Thickness 3 mm · Kerf 0.12 mm · Inner width 120 mm + 2 more"); a code starts with
   its content ("4006381333931") unless the preset has none; none differs: "Factory values". Display unit and number
   rules of the panel. At the right, 24 x 28 each, not Tab stops: **Rename** `Pencil` (F2), **Update** `Save` (U, armed: "Press again to overwrite preset X with the current values.", with the "Keep the content" checkbox for a code, off for a preset saved without content until ticked), the **sync
   toggle** `CloudSync` (S, P5), **Delete** `Trash2` (Delete). Hover `--editor-accent-hover`; the applied
   row has the selected look (`--value-fill`, 3 px `--accent` bar). Tooltip on the name, line 1 the full
   name, line 2 the full line 2.
5. **Pick** (a press on the row, Enter or Space on the focused row): applies the preset (P3), closes the
   list, focus to the preset button (keyboard) or the canvas (mouse, as every panel press in the tool).
6. **Rename**: F2 or `Pencil` turns the name into the in-place `EntryField` (text selected, 1 to 60
   characters, cut at the limit as typed); Enter or a press elsewhere commits, Escape restores. Empty
   restores silently. A name already used by another preset of the kind is refused with the reason
   "A preset of that name exists." (criterion 19; arrivals and conflict copies may repeat a name, line 2
   tells them apart). Not a History step.
7. **Delete**: the **Inline delete confirm** (`Trash2`, armed `--destructive-soft` row, "Press again to
   delete preset Box 3 mm plywood.", 400 ms guard, 4 s). A library change, **no undo**, no History step.
   A synced preset is deleted on every paired device with the `0116` criterion 11 notice; with its
   toggle off only here. Focus after it: the next row, else the previous, else the preset button.

## P3. Apply a preset, place from it

1. **In the pending block:** the pending values become the preset's values in the same frame, no undo
   step, the subject stays "New gear", the ghost redraws at its resting point (slice 2 section 2.7), the
   segment stays armed, the reset slots show which fields differ from the factory value. It counts as an
   edit for the session memory (slice 2 criterion 12): the next object of the kind starts from it.
   **Place** is then the slice 2 click or Enter: one step "Add gear", the label still names the preset.
   Fastest route: segment, preset button, row, canvas (four presses; the keyboard route of slice 2
   section 6.4 with one Tab stop more).
2. **In the block of a placed object:** the object's values become the preset's values, **one undo step
   "Apply preset"**, the object regenerated around the anchor a value commit uses today (no new rule).
   For a path box the outline stays (a preset holds no outline); for a code the symbology switches as a
   strip press would (`0144` section 11.4). Since the placed object's values set up the next one (slice 2
   section 3.3), they are remembered too.
3. **A preset never places by itself** (no double-click to place, no drag from the list): the canvas is
   the one place where things are put.
4. **Values this version cannot take** (P8): cut or replaced as listed there, with one Action notice
   under the preset button (status, the panel's notice timing): "Teeth limited to 200." for one value
   (the clamp text the field would show), "3 values of this preset were changed to fit." for more. Not a
   success notice: it reports a change the maker did not make.

## P4. Save as preset

1. **From the pending block and from a placed object**, the same button, the same result: a new preset
   of the kind with **every value the block shows** (also the ones equal to the factory value, so a later
   change of a factory value never changes a saved preset).
2. **Name** (criterion 19): "<Kind> preset" ("Gear preset", "Path box preset"; a code by its symbology noun as the
   slice 2 subject, "QR code preset", "EAN-13 preset"), and if taken among this
   kind's presets "Gear preset 2", "Gear preset 3", ... (the `0026` "copy 2" rule). The list opens with
   the new row **in rename** (its `EntryField` focused, the text selected), so the maker types the name
   at once; Enter or Escape keeps what is there (Escape: the automatic name). **(Proposal)**
3. The values are now this preset's: the label shows its name (P1.3).
4. **No History step**, nothing in the document, no success notice. A write failure: "Could not save
   the preset." (`role="alert"`, under the button, the `0131` save-anchor pattern); the list does not
   open.
5. **Keep the content (Frage 465 PRESET-CONTENT, default A).** For a generator with a text value (the Code
   family) the new row carries a checkbox "Keep the content", **on**; off leaves the text out of the record,
   so applying that preset keeps the target's content (never writes it empty). A row with kept content
   and its toggle on shows the 12 px note "contains the code text" on line 2 (criterion 28b). **(Proposal)**
6. **Update** (criterion 23): the armed `Save` row button (P2.4) overwrites the preset with the block's
   current values; a preset saved without content gets content only when "Keep the content" is ticked in
   that confirm; values this version does not know stay in the record (ADR 0105 decision 3). One library
   change, no History step, the label names the preset again.
7. **A new preset syncs only when switched on** (PRESET-SYNC default B, lead decision): its toggle starts
   **off**, and a preset never switched on is not in the sync stream at all. The first pairing never
   switches presets on (criterion 25).

## P5. Sync

Exactly the `0116` library sync toggle, one more placement, no new rule:

1. **Toggle** in the preset row's control slot (`h-7 w-6`), immediately before Delete (after Rename);
   `button` with `aria-pressed`, Lucide `CloudSync` 16 px at 1.5 px; the off, on, syncing (`RefreshCw`,
   `aria-busy`) and offline (`CloudOff`) looks of `0116` section 1, the glyph showing the group's
   library-stream state. Name "Sync Box 3 mm plywood to my devices"; tooltip line 1 "Sync to my devices
   (S)", line 2 "In sync with 2 devices." / "Syncing..." / "Offline.". **`S` on the focused row**
   toggles it (the machine and material lists' key; during a rename `S` types). Not a Tab stop. No
   armed press for off (`0116` section 4).
2. **No paired device:** toggles greyed in place (40 %, `aria-disabled`, "Pair a device to sync."), the
   stored state still shown; one state line "Pair a device to sync generator presets." (12 px
   `--panel-muted-fg`, `role="status"`) at the top of the open list, above the rows, while this device is
   in no group.
3. **Off** stops this one preset syncing; the copies on the other devices stay there as local presets
   (`0116` criterion 10).
4. **Arrivals** in the canvas notice slot (status, 5 s, at most 70 characters, names cut to 24; the built
   `0116` texts, no device name travels): "Generator preset Box 3 mm plywood arrived." (the `0116` one-item form "Machine profile <name>
   arrived."; not the kind word, which would read "Gear preset Gear preset 2 arrived."); in the batch count of `0116` section 5 as one more kind: "3 fonts, 2
   machine profiles and 4 generator presets arrived." Only a preset new to the device is an arrival;
   an edit (a rename) of one it holds is applied without a notice. An open list shows an arriving row
   in its place (A to Z) without moving the focused row.
5. **Same name** on both devices, or a conflict (criterion 27): both are kept (told apart by id). The
   loser of an offline conflict is a **visible local preset** "<name> (from your devices)" (toggle off,
   with a notice "Preset <name> was edited on two devices; both kept."); no merge prompt. **(Proposal)**
6. No success notice; no Share-tab block (`0116` F4).

## P6. Keyboard and focus

1. **Tab order in the block:** preset button, Save as preset, (the open list, one stop), then the
   first group as before. **The slice 2 Tab bridge** (section 6.1) and Shift+Ctrl+F therefore reach the
   **preset button** first: it is the block's first control in screen order. **(Proposal)**; the
   alternative "the bridge skips to the first value" is cheaper by one Tab but breaks screen order.
2. **Escape** in the open list closes it (focus to the button) and is not a step of the slice 2
   cascade; with the list closed, the cascade is unchanged (field restored, drag cancelled, armed
   generator released, tool left). In a rename, Escape restores the name only.
3. Enter in the list applies, never places (slice 2 section 6.2: Enter never places from the panel).
4. No new chord. The row keys F2, S and Delete are the ones the machine list already has.

## P7. Empty and edge states

| State | Preset row | Preset list | After a press |
|---|---|---|---|
| No preset of this kind yet | "Custom" | One 28 px row, 12 px `--panel-muted-fg`, "No gear presets yet." (a state, not a tip; `role="status"`) | Save as preset fills it |
| Presets, none applied | "Custom" | Rows, no check, focus on the first | |
| Applied, not edited | "Box 3 mm plywood" | Check and selected look on its row | |
| Applied, then edited | "Custom" | No check; its row keeps the `--editor-accent-hover` ground (the Trace menu's "came from" mark) | |
| Applied preset deleted (here or by sync) | "Custom" | Row gone | |
| Not paired | as above | State line on top, toggles greyed | |
| Write failure | as before | not opened | "Could not save the preset." alert |
| Library unreadable | as above | One row "Cannot read the presets." (12 px, `TriangleAlert` 12 px) | Save as preset still tries (and reports a failure) |
| Code, font of the preset not installed here | the name | as usual | The face is applied as stored; the block shows the code's built missing-face state (`0144`/ADR 0092; the architect confirms there is one) |

## P8. A preset of an unknown or changed kind (ADR 0105 decision 3)

The record is `{generator "<extension>/<kind>", name, modified, params}`; the read rule of ADR 0080 section 2
is the only tolerance (no per-kind schema version).

1. **Unknown kind, a switched-off extension, a newer `format_version`, a damaged text:** the preset is in
   no block list (no segment, no block) but **is listed disabled in the Library Generators set** (P9) with
   the reason ("Generator not available", "Needs a newer Curvyo", "Cannot be read"). It is kept as it is
   and synced verbatim, never rewritten. **Delete** and the **sync toggle** work; Apply and Update do not;
   Rename only for an unknown or disabled kind. It shows again in the block once the kind is back.
   **(Proposal)**
2. **Changed kind** (a parameter added, removed or renamed, a range changed, a choice gone): the row is
   applicable; line 2 is built from the current schema.
   - a key the kind no longer has: ignored on apply, **kept in the record** (an older device reads it back);
   - a key the kind has and the preset lacks: the **new-object value** (factory with `initial`, not the
     remembered one, so a preset gives the same result on every device);
   - a value out of range: clamped; a choice gone: its default; each counts for the P3.4 notice;
   - **content keys the preset lacks** (saved without content): the target's own (pending or placed), the
     session memory else the factory value on a Library place.
   Nothing is written back to the preset by applying.

## P9. The Library: a built-in Generators set (in this slice)

Concept C of `ux-preview.md` section 2, in the Library browser (`0137`, `0152`), beside the block's row
(both list the same records; lead decision, customer wish C). **Proposals** (the look reuses the Library's
tile and row components; no new token):

1. **Set.** A built-in **Generators** set in the Library browser, built from the registry and the
   session's list, never a scanned source and not in `library-index.json` (ADR 0105 decision 10). One
   **tile per kind** (Box, Gear, Rounded box, Path box, and the Code family's symbologies), drawn from the
   kind's default ghost, its presets as rows under it (name, line 2 as P2.4).
2. **Place from it** (criterion 22): press, double-click, Enter or a drag out of a tile or a preset row
   places one object at the drop point or the visible centre, selected, one undo step "Add <kind>"; a tile
   uses the last-used values (slice 2 criterion 12), a preset row its values. **It does not arm the
   segment** and ends in the Select tool (customer 2026-11-28); the Library places, the bar arms. (This is the exception to
   P3.3, for the Library only: the block's list still never places.) Path box needs one closed selected
   object and is **disabled with the reason** "Select one closed shape first." otherwise.
3. **Row controls** as P2.4 except Update (it needs a block): Rename (F2), sync toggle (S), Delete (armed,
   no undo); same arrival and conflict notices (P5). A disabled preset (P8.1) is greyed with its reason,
   still with Delete and toggle.
4. **Empty:** a kind without a preset shows its tile only. **Keyboard and names:** tiles and rows are one
   list with roving focus, accessible names as P10.

## P10. Accessibility

- Preset button: name "Preset, <label>", `aria-expanded`, `aria-controls` the list. List `role="listbox"`
  named "<Kind> presets", rows `role="option"` with `aria-selected` on the applied one; row controls
  are sibling buttons reached by the row keys, their names carry the preset's name ("Rename Box 3 mm
  plywood", "Delete Box 3 mm plywood", the sync name of P5.1).
- The state line, the empty row, the arrival notice and the armed trash are polite statuses; the write
  failure is an alert. Contrast and hit targets: existing tokens and the `0026` and `0116` slots
  (24 x 28 at least). Nothing animates.
- Large libraries: line 2 is formatted in Rust once per list open and per change, not per frame.

## P11. Lines this supersedes when slice 3 is Done

- Slice 2 section 6.1: the Tab bridge and Shift+Ctrl+F reach the preset button, not the first value
  (P6.1). Section 1.4 "The pending block ... Then nothing": the preset row precedes the groups.
- Slice 2 section 7 table: the "Armed, never over the canvas" and placed rows gain the preset row.
- The design-system row "Pending generator block": "the values last used per kind are session memory
  (never saved)" stays true; it gains "Presets: the preset row (row "Generator preset row")".
- `ux-preview.md` section 3 item 3 ("C's presets ... as a Library feature"): presets are in the block
  **and** in the Library Generators set (P9).

## P12. For `docs/design-system.md` when Done

- **Generator preset row:** first row of the Generator block (pending and placed), preset button 212 px
  with the Trace "Custom" rule, Save as preset `BookmarkPlus`, the inline preset list (rows 44 px, line
  2 the differing values, Rename, sync, armed Delete, one Tab stop, F2 / S / Delete).
- **Library sync toggle (`0116`)** placements: "generator preset row: before Delete, `S`; the state
  line 'Pair a device to sync generator presets.' on top of the open list".
- **Arrival notice texts:** "Generator preset <name> arrived." and the batch count kind "generator presets".
- **Inline delete confirm**, "Used by": Delete preset. **Update preset** armed row button; **Library Generators set** (tile per kind, preset rows, place without arming).

## P13. Questions for the customer (decided)

- **PRESET-SYNC:** decided by the lead as B: a toggle per preset, off until switched on (Proposal, vetoable at the demo).
- **PRESET-PLACES:** decided by the lead: the block's row **and** the Library Generators set (customer wish C); no menu on the bar segments.
- **PRESET-CONTENT (Frage 465)** is asked in the spec: A keep content by default, B leave it out by default; default A (P4.5).
