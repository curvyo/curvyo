# 0151 Generator UI polish: UX notes, slice 2 (set up, then place)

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
