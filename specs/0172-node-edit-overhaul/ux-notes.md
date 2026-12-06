# 0172 Node edit overhaul: UX notes

ux-engineer, 2026-12-05. Revision 1, written against `specification.md` (Draft, criteria 1 to 80).
Revision 2 (2026-12-06): slice 5 (criteria 81 to 98, Interplay, Frage 550) in sections 16 to 24,
written against the built slices 1 to 4 (PR #588); deviations D9 to D15 in section 1; the Tab row
of section 10 replaced. Where a sentence here differs from a criterion, section 1 says so and why;
the PO amends the criterion or tells the UX engineer.

Read with: `docs/design-system.md` rows "Close path group", "Find centre lines", "Centre lines bar",
"Modifier badge", "Move axis guide", "Live transform readout", "Bend readout and badge", "Action
notice", "Select bar layout", "Node glyph", "Live preview outline", "Trace value field", "Edit width",
the conventions "No notice after a success", "Bar overflow" and "No operating tips by default", and the
shortcut table; `docs/ui-elements.md` §0 (States, Copy, Icon rule), §5, §6, §9, §10, §13, §15, §16. Built
code: `frontend/src/components/NodeToolbar.tsx`, `ClosePathGroup.tsx`, `lib/penText.ts`,
`lib/nodeText.ts`, `App.tsx` (the `NodeToolbar` call), `components/ToolRail.tsx` (Node tool button).

Rules applied: no popups (the app has none since 2026-11-18; operations with numbers get a bar that
replaces the tool's bar, as Find centre lines does), dimmed-not-hidden in bars except where the
customer asked for hidden (Close path), no notice after a success, every button with a symbol, one
accent colour, no new colour, all copy English and sentence case. Every choice not fixed by a criterion
is **(Proposal)**, vetoable at the demo.

## 1. Where these notes differ from the criteria (for the PO)

| # | Criterion | Spec text | These notes | Why |
|---|---|---|---|---|
| D1 | 34, 35, 44, 48, 59, 61, 77 | "popover" with Apply and Cancel | an **operation bar** that replaces the Node bar (or Select bar) in place while open (section 6) | customer 2026-11-18: the app has no popups; the Centre lines bar and the Trace bar are the pattern |
| D2 | 43, 55, 73, 33 | success notices with counts ("Simplified 3 paths: 240 to 38 nodes ...") | no notice after a clean Apply; a notice only for skipped or side effects (section 6.6). The counts are in the bar's readout **before** Apply | customer rules 2026-10-31 and 2026-11-27 (no success notice, no counts of what came out) |
| D3 | 22 | 14 px start ring, start node glyph filled `--accent` | 26 px ring, the glyph keeps its own fill | the node glyph is 14 px (the ring would sit on it); a filled glyph means "selected" and must not mean anything else |
| D4 | 15 | no "Δ" readout on a node nudge | the nudge readout of the Select tool ("Δ 3.0, 0.0 mm") shows for nodes too | consistency with `0044`; the same key gives the same feedback in both tools |
| D5 | 18 | focus moves to the **next** control after Close path disappears | Close path moves to the **end** of the Node bar (section 3), so focus moves to the previous control | a hidden group in the middle would shift Find centre lines and Edit width by about 220 px whenever the selection changes between open and closed paths |
| D6 | 21 | one arrow per segment of 24 px or more | the same, plus: a run of short segments gets an arrow every 96 px, and a long segment whose midpoint is off screen gets its arrow at the middle of its visible part (section 5.2) | a zoomed-out trace (thousands of short segments) would otherwise show no direction at all; a zoomed-in long segment would show none either |
| D7 | 20, 21 | the view in the Node tool | the toggle and the view also in the Select tool, next to Reverse in the Select bar (section 7) | Reverse in the Select bar without a way to see the direction is blind |
| D8 | 16 | Close path hidden "in the Node tool or the Pen" | the Pen has no Close path group (it closes by a press on the first node, `0034`); only the Node bar changes | nothing to build in the Pen |
| D9 | 82 | X and Y accept "unit-aware expressions ... `12.5+3`" | they accept what every length field accepts today, `parse_length` (`curvyo-ui-core/src/display_unit_text.rs`): a number with point or comma, a leading sign, U+2212, an optional `mm`, `cm` or `in` suffix ("2 cm", "0,5in"). "12.5+3" is **refused** | no field of the app evaluates arithmetic (`parse_entry_number` takes one number); an expression parser is new scope and would make X and Y the only fields that take it. The PO drops "12.5+3" from the criterion or opens a story for all fields |
| D10 | 83, 84 | Tab and the X/Y fields together; no way named from the canvas to the fields | **Enter** in the Node tool with nodes selected and the canvas focused puts the focus in **X** with its text selected (section 18.4) | Tab is consumed on the canvas (criterion 83), so without Enter a keyboard-only maker cannot reach X and Y without leaving the tool (criterion 84 would fail); it is also the non-destructive way out of the canvas (WCAG 2.1.2) |
| D11 | 83 | Tab gated by "no drag, no entry chip or text field" | also not a node walk while an **operation bar** is open: Tab then moves the focus as everywhere | a Tab-selected node is a selection change, which closes the bar without writing (criterion 77); the maker would lose the preview by pressing Tab |
| D12 | 82, 98 | X, Y, Divide into, Insert nodes, Delete keep shape, Clean up **dimmed** while a preview bar is open | they are **not in the tree**: the operation bar replaces the Node bar (section 6.1, built in `App.tsx`); the context menu does not open while a bar is open; their keys are consumed with no effect (section 22) | nothing can be dimmed that is not shown; the rule's intent (no document change under a preview) holds |
| D13 | 85 | a new button "Insert nodes" beside the existing "Insert node" | **one** button: the existing Insert node (`Plus`) becomes **Insert nodes** and uses Divide into; at 2 on a clicked segment it does what Insert node does today, except that the new node sits at the middle by arc length | two `Plus` buttons side by side cannot be told apart; the clicked-segment midpoint moves on curves only (on a straight segment it is the same point). The PO confirms it is not "changing accepted behaviour" (`0002`); if it is, Insert node keeps `t = 0.5` at n = 2 and only n > 2 uses arc length |
| D14 | 87 | notice "Cleaned: 12 duplicate nodes, 2 stray points" after Clean up | **no notice after a clean Clean up** (D2); "Nothing to clean up." when nothing was found; a notice only for skipped items | customer rules 2026-10-31 and 2026-11-27 (no success notice, no counts of what came out). The press is never silent: either a History step "Clean up" (and the node count in the status bar falls) or the "Nothing to clean up." notice |
| D15 | 93 | the field "then reads Chamfer distance" | the visible label inside the field is **Radius** or **Distance**; the accessible name is "Corner radius, millimetres" or "Chamfer distance, millimetres" | "Chamfer distance" does not fit inside a 150 px field with a value and a unit |

## 2. The Node bar

### 2.1 Order (left to right, also the Tab order)

| # | Group (`role="group"` name) | Controls | Width | Shown |
|---|---|---|---|---|
| 1 | Node kind | Make corner, Make symmetric, Make asymmetric (unchanged) | 84 px | always |
| 2 | (none, unchanged) | Insert node, Delete node, Make line, Make curve, Join, Split | 188 px | always |
| 3 | **Direction** (new) | **Show path direction** (toggle), **Reverse direction** | 60 px | always |
| 4 | **Reduce** (new) | **Simplify…**, **Smart simplify…**, **Remove small paths…** | 92 px | always |
| 5 | Centre lines | Find centre lines… (unchanged) | about 150 px | with a selection (unchanged) |
| 6 | (none) | Edit width (unchanged) | 96 px | one stroked path selected (unchanged) |
| 7 | Close path | label, Sharp, Smooth (**moved here, last**) | 208 px | only with an open path or open outline (section 3) |

- Groups 3 and 4 are icon-only 28 x 28 plain icon buttons (ui-elements §5), 16 px Lucide glyph at
  1.5 px absolute stroke (`GLYPH`), 4 px apart, like group 2. Their names are in the tooltip and the
  `aria-label` (compact bar rule of `0164`). Group 3's toggle is `ToggleButton look="icon"`.
- Glyphs (Proposal): Show path direction `Navigation2`; Reverse direction `ArrowRightLeft`;
  Simplify… `Waypoints`; Smart simplify… `Gauge`; Remove small paths… `BrushCleaning`. None is in use
  for another act (checked against ui-elements §0 "Common symbols" and the Node and Select bars).
  `Sparkles` and `WandSparkles` are avoided on purpose: Smart simplify is not an AI run (Frage 530).
- Dividers: each group from 3 on draws its **own leading** 1 px 20 px 25 % divider (`mx-1 h-5 w-px
  bg-border`, as today), so a group that is not in the tree takes its divider with it and no divider
  ever trails or doubles.
- Width: about 1030 px with every group shown, about 820 px without Close path. Whole groups wrap
  (`flex-wrap`, unchanged; no row-2 expander: every control here is frequent). At 800 x 600 with the
  panel open the bar has three rows; at 1440 x 900 with the panel open, two (Close path on row 2);
  with the panel collapsed at 1440, one.
- Slice 5 changes this order: section 17 (revision 2) is the order from 5a on.
- **Pen window** (`pen` prop, 48 px buttons): adds group 3 only (Direction). The Reduce group and its
  bars are not offered there (no layout for the operation bars at 48 px; Proposal).

### 2.2 Context menu (right-click in the Node tool)

After Split, a separator, then **Reverse direction**, **Simplify…**, **Smart simplify…**, **Remove
small paths…** with the same glyphs and the same enabled rule as the bar (a dimmed item is
`aria-disabled`, 40 %, as Find centre lines' item); then the existing separator and Find centre
lines…. Show path direction is not in the menu (a view setting, not an act on what was clicked).

## 3. Close path only for open paths

- **Rule.** The group is in the tree when the editing set holds at least one open path or open
  outline of a compound path, whatever its node count: in `penText.ts` add
  `closePathShown(state) = closable + skipped + (closableOutlines ?? 0) + (skippedOutlines ?? 0) > 0`.
  Not shown: the group, its label, both buttons and its leading divider are not rendered (no
  `hidden`, no `display: none` placeholder, nothing focusable, nothing announced).
- **Shown and dimmed** exactly as today when every open one has fewer than 3 nodes
  (`closeDimmed`, tooltip note "Select an open path or outline with 3 or more nodes."). Shown and
  enabled otherwise. Tooltips, names and notices unchanged.
- **Layout.** The group is the last of the bar (D5), so showing or hiding it moves no other control;
  only the bar's right end (or its last row) changes. No animation, same frame as the selection change.
- **Focus after a keyboard press closed the last open path** (criterion 18): the group leaves the
  tree in the frame the path closes; focus goes to the last focusable control left in the bar (Edit
  width if shown, else Find centre lines…, else Remove small paths…). Implementation: `ClosePathGroup`
  sets a "focus after close" flag on a keyboard press (`event.detail === 0`); `NodeToolbar` focuses
  the last `button` of its `[data-context-bar]` in a layout effect when the group unmounts with the
  flag set. A mouse press keeps today's rule (focus to the canvas).

## 4. Direction group

**Show path direction** (toggle). `aria-pressed`, tooltip "Show path direction". Off by default, on
until switched off, reset by an app restart (criterion 20); not stored in the document, no undo
step. The pressed look is ui-elements "Pressed". A mouse press returns focus to the canvas (toggle
rule); Space and Enter toggle.

**Reverse direction** (command). Tooltip "Reverse direction", muted second line "Start and end swap;
the shape stays." Enabled with at least one plain or compound path in the selection (groups searched
at any depth); otherwise dimmed (`aria-disabled`, 40 %, stays a Tab stop, no hover), tooltip muted
line "Select a path." No pressed state. A press with the view off does not switch the view on (the
maker chooses; Proposal). Notice only when something was skipped (section 6.6).

## 5. Direction overlay (canvas, `curvyo-render-core`)

### 5.1 Marks

| Mark | Look | Where |
|---|---|---|
| Arrow | open chevron, 1.5 px line, round caps and join, apex 2.5 px ahead of the anchor point, arms 5 px back and 5 px to each side (10 px across, 5 px deep), 1 px `--selection-casing` each side | at the anchor point (5.2), apex along the tangent in the path's direction |
| Start ring | circle 26 px outer diameter, 2 px line, 1 px casing outside and inside | centred on the first node |
| End bar | 26 px long, 3 px thick, butt caps, 1 px casing | centred on the last node of an **open** path, across the end tangent |

- Colour: a new alias token **`--direction-mark` = `--accent`** (`--editor-accent` in `index.css`,
  `#2F6FEE`); no new hue. On `--canvas-bg` about 3.7:1, on white about 4.5:1; the white casing keeps it
  readable over black and dark artwork.
- Sizes are screen pixels at every zoom. The ring (26 px) sits outside the 14 px node glyph (its
  corners reach 9.9 px) and the 18 px hover ring; the end bar shows 6 px on each side of the glyph.
  The ring and the bar are a pair of the same extent: start round, end flat.
- **Draw order**, bottom to top: artwork, the selected segment's highlight and the segment hover band,
  arrows, end bar, start ring, handle lines, handles, node glyphs, readouts and badges (DOM). So
  marks never hide a node, a handle or the selection look (criterion 22).
- Not hit-testable: a press on an arrow is a press on the segment under it (a bend), on the ring a
  press on the node.
- **Themes.** Only the light theme exists (design-system, top). The marks are drawn over document
  content whose ground is the document's stored background, which a UI theme does not change, so the
  canvas marks keep the same values in a later dark theme; only the pasteboard darkens and the casing
  covers that. The DOM pieces (chip, badge, bars) use theme tokens and follow a dark theme by
  value swap.

### 5.2 Where arrows go (density by zoom)

1. Every segment whose length on screen is 24 px or more gets one arrow at its midpoint by arc
   length (criterion 21).
2. **(Proposal, D6)** A run of consecutive segments each shorter than 24 px gets an arrow every 96
   screen px of the run's arc length, the first 48 px after the run's start; a run under 48 px gets
   none. A traced outline zoomed out still shows its direction; zoomed in, its segments pass 24 px and
   rule 1 takes over.
3. **(Proposal, D6)** A segment whose midpoint is outside the viewport but which crosses the viewport
   gets its arrow at the middle of its visible part.
4. Cap: 400 arrows per path, those nearest the viewport centre (criterion 24); start ring and end bar
   always.
5. Recomputed on every frame the geometry or the view changes (drag, bend, nudge, zoom, pan;
   criterion 25). Hidden while an operation bar is open (6.5).

Compound paths: every outline has its own arrows, ring and (if open) bar (criterion 26).

### 5.3 "Starts here" chip

The hint-chip surface ("Transform handle hint chip": `--toolbar-bg`, `--toolbar-icon`, 12 px, 8 px
radius, `pointer-events: none`, `aria-hidden`), one line "Starts here", 600 ms after the pointer rests
within 16 px of a start ring with the view on; placed 12 px up and right of the pointer once; gone on
press, key, or leaving the 16 px. Never during a drag.

## 6. Operation bars: Simplify, Smart simplify, Remove small paths

### 6.1 Shared rules (the Centre lines bar's rules)

- A press on the button (or Ctrl+L for Simplify) **replaces the Node bar in place** (Select bar in
  the Select tool) with the operation's bar: the same pill, 36 px rows, whole items wrap,
  `role="toolbar"` with the operation's name as `aria-label`, no visible title.
- Layout: the fields, then the **readout**, then at the far right **Cancel** (secondary, `X`) and
  **Apply** (the Centre lines bar's Apply: primary, `Check`, 75 x 28 px, tooltip "Apply (Enter)").
- **Opening** puts focus on the first field with its value selected. **Closing** (Apply, Cancel,
  Escape) gives the tool's bar back; focus returns to the opener button when the bar was opened from
  the keyboard on that button, otherwise to the canvas.
- **Keys:** Enter on the canvas, on a toggle or on Apply, or Ctrl+Enter anywhere in the bar, applies
  (one step). Enter inside a field commits that field only. Escape: first restores a field being
  typed in, then cancels the bar. Ctrl+Z and Ctrl+Shift+Z cancel the bar and are consumed: no undo
  happens under a preview (criterion 78). Ctrl+L in the open Simplify bar applies (so Ctrl+L, Ctrl+L
  simplifies at the remembered tolerance; Proposal).
- **Cancelled without a write** by: Cancel, Escape, a tool change, a selection change (a press on
  empty canvas or another object), Undo, Redo (criteria 44, 59, 77).
- While open, the canvas still pans and zooms; node, handle and segment presses do nothing; arrow
  keys do not nudge; letters are ignored (a bar control has focus or the gate treats the bar like an
  open chip).
- Values are remembered for the session (Tolerance, Amount, Keep corners, Corner angle, Smaller
  than); a new session starts at the defaults (Proposal).
- **Fields:** the Trace value field (`TraceField`, the shared `ValueField`: drag in the field, a
  click to type, Enter, F2 or a digit to type, the wheel per `0168`) at 150 x 28 px, label inside the
  left edge, unit inside the right edge in the **display unit**; values stored in mm. mm shows 3
  decimals, inch 4. A wheel burst or a drag updates the preview per step.
- **Readout:** 12 px `--toolbar-icon`, `tabular-nums`, `aria-hidden`, min width 240 px (the buttons do
  not jitter), items 12 px apart on one line, wrapping as one item. Its numbers are the measured
  preview, never the field value. A visually hidden `role="status"` region repeats it 500 ms after the
  last change (not per drag step).
- **Busy:** a computation running longer than 150 ms shows "Working…" in place of the readout
  numbers, Apply turns busy (`LoaderCircle` spinning under `motion-safe`, `aria-busy`, presses
  ignored) and Cancel stays live (criteria 45, 64, 75).

### 6.2 Simplify bar (`aria-label` "Simplify")

| Control | Spec |
|---|---|
| Tolerance | value field, default 0.1 mm, 0.001 to 10 mm, **log track** (`v = 0.001 · 10000^p`, the Thick parts pattern), arrows 0.01 mm, Shift 0.1, Ctrl 0.001; typed values outside the range clamp and show the "limited" tag |
| Readout | "Nodes 240 to 38" · "Max deviation 0.070 mm"; with paths left as they were, a third item "2 unchanged" |

### 6.3 Smart simplify bar (`aria-label` "Smart simplify")

| Control | Spec |
|---|---|
| Amount | value field, "%", 0 to 100, default 30, linear track, arrows 1, Shift 10; with a 4-node path it snaps to reachable counts (criterion 76) |
| Nodes | number field 96 px, label "Nodes" inside, no unit. One path: editable, typing N sets Amount (criterion 62). Several paths: the total, `aria-readonly`, value in `--field-derived-fg`, tooltip "Total of 3 paths. Select one path to type a count." |
| Keep corners | toggle button, bar look, `Square` glyph (the Corner node glyph) and label "Keep corners", pressed by default |
| Corner angle | number field 96 px, label "Angle" inside, unit "°", 5 to 90, default 35, arrows 1, Shift 10; in the tree only while Keep corners is pressed (as the Centre lines Offset field) |
| Readout | "Nodes 240 to 168" · "Max deviation 0.120 mm" (criterion 68); when corners must go, a third item with a 12 px `TriangleAlert`: "2 corners had to be removed." |

States: Amount 0 %: readout "Nothing to do", Apply dimmed, tooltip line "Nothing to do". Fewer than
4 nodes: Amount and Nodes dimmed (`aria-disabled`), readout "Too few nodes to reduce.". All nodes
protected: readout "All nodes are corners at 25°." (criterion 79).

### 6.4 Remove small paths bar (`aria-label` "Remove small paths")

| Control | Spec |
|---|---|
| Smaller than | value field, default 0.5 mm, 0.001 to 1000 mm, log track (`v = 0.001 · 10^(6p)`), arrows 0.1 mm, Shift 1, Ctrl 0.01 |
| Readout | "Removes 14 of 212 paths" · (only when > 0) "3 locked or hidden skipped" |

With nothing to remove: readout "Nothing smaller than 0.500 mm", Apply dimmed with that line as its
tooltip's muted line.

### 6.5 Canvas while a bar is open

- Simplify and Smart simplify: the committed artwork stays ("black old"); each affected path's new
  outline is the Live preview outline (1.5 px `--preview-new`, white casing over filled artwork) and its
  nodes are 4 px `--preview-new` squares with a 1 px casing (criterion 46). The editing set's node
  glyphs, handles and direction marks are **not drawn** while the bar is open, so only the surviving
  nodes are visible (criterion 72).
- Remove small paths: every path that would go is drawn at 35 % with the 1.5 px `--preview-new`
  outline over it (criterion 50); nothing else changes.
- No hint chip, no badge, no readout chip at the pointer while a bar is open.

### 6.6 After Apply

No notice after a clean Apply (D2): the canvas and the History step ("Simplify", "Smart simplify",
"Remove small paths") are the feedback. An **Action notice** (status, 4 px under the opener button of
the bar that returns, right-aligned, 3/5/8 s by length) only when something was skipped or a side
effect happened; Ctrl+L as opener puts it in the canvas notice slot. Texts in section 11.

## 7. Select bar

Two groups appended after the existing groups, before Edit width (which stays last), icon-only (the
compact Select bar rule), same glyphs and tooltips as the Node bar:

- **Direction**: Show path direction, Reverse direction. In the tree when the selection holds a plain
  or compound path at any depth; the view then draws for those paths in the Select tool too (D7).
- **Reduce**: Simplify… and Smart simplify… (in the tree under the same condition), Remove small
  paths… (in the tree with any selection). A Select-bar control is shown, not dimmed, when the
  selection holds what it acts on (bar rule "never shown disabled for an unrelated selection").
- Their operation bars replace the Select bar as the Trace bar does.

No rail entry: the Path toolbox's column B is full at 800 x 600 (design-system "Tool rail
architecture") and the app has no menu bar.

## 8. Axis lock on node and handle drags (slice 1)

Exactly the Select tool's indicators (rows "Modifier badge", "Move axis guide", "Live transform
readout"), drawn by the same code paths:

- **Lock badge**: 16 px disc, white ground, 1.5 px `--accent` ring, 10 px `--accent` double arrow
  (horizontal for x, vertical for y), centre 16 px left of and 16 px below the pointer, mirrored at the
  canvas edge; switches in the frame the axis does; appears in the frame Shift goes down after the drag
  threshold and goes in the frame it is released (window key events, not the next pointer move; on
  WebKitGTK the next move corrects it). Not before the press: Shift at the press still adds to the
  selection.
- **Origin axes**: two full-viewport 1 px lines through the **dragged node's** position at the press
  (for a handle: the handle end's position at the press), `--axis-guide` on the locked axis,
  `--axis-guide-idle` on the other.
- **Readout**: "Δ 12.5, 0.0 mm" 12 px up and right of the pointer from the drag threshold on, for
  every node and handle drag, locked or not (the bend's rule; Proposal); the locked axis reads "0.0".
  For a handle drag it is the handle end's displacement.
- All three go on release, Escape and a cancelled pointer. The marquee keeps its own badges; a bend
  keeps its own lock (unchanged).

## 9. Nudge (slice 1)

Arrow 1 mm, Shift+Arrow 10 mm, with the Select tool's gate (canvas focused, no drag, no chip, no
field, no operation bar). Readout as the Select tool's nudge readout (D4): "Δ 3.0, 0.0 mm", 16 px right
of and below the centre of the selected nodes' bounds, `aria-hidden`, gone 800 ms after the last
move. The far-away refusal is the existing canvas notice. Rail tooltip in section 11.

## 10. Keyboard

| Key | Where | Does | Conflict check |
|---|---|---|---|
| Shift (held, after the drag threshold) | Node tool, node or handle drag | axis lock | Shift at the press keeps "add to selection" (`0002`); bend keeps its Shift (`0031`) |
| Arrow, Shift+Arrow | Node tool, nodes selected | nudge 1 mm, 10 mm | the Node tool had no arrow binding (`key_table.rs` acts in Select and Offset only); Ctrl, Alt, Cmd + Arrow not consumed (Alt+Arrow belongs to `0140` framing) |
| Ctrl+L (Cmd+L) | Select and Node tools, canvas focused, a path selected | opens the Simplify bar; in the open bar, applies | free in the app (Shift+Ctrl+L is the Layers tab, a different chord). Browser build: Ctrl+L is the address bar; `preventDefault` at canvas scope; **check in Chrome, Firefox and Safari** (Cmd+L) as was done for Shift+Ctrl+L. Ignored in a text field, in text edit mode, during a drag, with a chip open, on repeat |
| Enter, Ctrl+Enter, Escape, Ctrl+Z | an operation bar | apply, apply, cancel, cancel | as the Centre lines bar |
| Show path direction | none (Proposal) | | a letter would take a tool slot; "no letter shortcut until usage shows one is needed" (Scale stroke width precedent) |
| Reverse direction, Smart simplify, Remove small paths | none (Proposal) | | Inkscape has no default key for Reverse; Shift+Ctrl+L is taken; Tab, Space or Enter on the button |
| Tab, Shift+Tab | Node tool, canvas focused, an editing set | next or previous node (slice 5a) | replaced by section 18 (revision 2): Tab no longer leaves the canvas while the Node tool has an editing set; Enter goes to the X field, Escape twice to the Select tool |

Shortcut table rows to add are in section 14.

## 11. Strings (English, sentence case)

| Where | Text |
|---|---|
| Rail tooltip, Node tool | "Node tool (N)" / "Drag nodes or segments. Shift: one axis" / muted "Arrows nudge 1 mm, Shift 10 mm. Ctrl+A selects all." (criterion 19; the muted line is the Select tool's) |
| Toggle | name and tooltip "Show path direction" |
| Reverse | name "Reverse direction"; tooltip "Reverse direction" / muted "Start and end swap; the shape stays."; dimmed muted line "Select a path." |
| Simplify button | name "Simplify… (Ctrl+L)"; tooltip "Simplify… (Ctrl+L)" / muted "Fewer nodes within a tolerance."; dimmed "Select a path." |
| Smart simplify button | name "Smart simplify…"; tooltip "Smart simplify…" / muted "Removes a share of the nodes, corners kept."; dimmed "Select a path." |
| Remove small paths button | name "Remove small paths…"; tooltip "Remove small paths…" / muted "Deletes selected paths smaller than a size."; dimmed "Select objects, or Select all (Ctrl+A) first." |
| Field labels | "Tolerance", "Amount", "Nodes", "Keep corners", "Angle", "Smaller than" |
| Readouts | "Nodes 240 to 38", "Max deviation 0.070 mm", "2 unchanged", "2 corners had to be removed.", "Removes 14 of 212 paths", "3 locked or hidden skipped", "Working…", "Nothing to do", "Too few nodes to reduce.", "All nodes are corners at 25°.", "Nothing smaller than 0.500 mm" |
| Apply, Cancel | "Apply", tooltip "Apply (Enter)"; "Cancel", tooltip "Cancel (Esc)" |
| Chip | "Starts here" |
| Notices after Apply (only these) | "2 paths kept their nodes." (Simplify, unchanged ones); "Skipped: 1 locked path, 3 shapes (not paths)." (any of the three or Reverse; parts left out at zero; "1 hidden path", "2 locked paths" as counted); "1 empty group removed." (Remove small paths); sentences joined by one space |

Plural rules as `penText.ts` (`1 path`, `2 paths`). Sentences are written once in a new
`lib/nodeEditText.ts`; Rust sends codes and counts (the `penText.ts` pattern).

## 12. Disabled, empty and edge states

| State | Node bar | Select bar |
|---|---|---|
| Nothing selected | groups 3 and 4 dimmed with their reasons; Show path direction stays enabled (a setting) | groups 3 and 4 not in the tree |
| Only primitives, clones, text, images | Reverse, Simplify, Smart simplify dimmed "Select a path."; Remove small paths enabled | Direction and Simplify/Smart not in the tree; Remove small paths shown |
| Clone-only or generated-only Node bar | unchanged (text only, Centre lines) | — |
| Every selected path closed | Close path group absent | — |
| Open paths all under 3 nodes | Close path shown, dimmed | — |
| Selection holds only locked or hidden paths | buttons enabled; the opened bar's readout says "Nothing to do" plus the skip count ("3 locked or hidden skipped"); Apply dimmed | same |
| Operation bar open, tool switched | bar closes, no write | same |

## 13. Accessibility

- **Tab order** = section 2.1 order. Each icon button one Tab stop; the Node kind buttons stay
  separate stops (unchanged). Operation bars: fields in order, the toggle, Angle, Cancel, Apply; the
  readout is not focusable.
- Focus ring: 2 px `--editor-accent`, 1 px offset in `--toolbar-bg`, `:focus-visible` only. A dimmed
  button keeps full-strength focus ring (the dimming is on the glyph, as Join).
- Dimmed = `aria-disabled="true"`, never the `disabled` attribute, tooltip carries the reason
  (ui-elements §0 States).
- Toggle `aria-pressed`; Keep corners `aria-pressed`; read-only Nodes field `aria-readonly`; busy
  Apply `aria-busy`.
- Live regions: the existing hidden `role="status"` of the Node bar announces notices; each operation
  bar has its own debounced status region (6.1). Badges, chips, readouts and canvas marks are
  `aria-hidden`.
- Hit targets 28 px; 36 px under `pointer: coarse` (`pointer-coarse:size-9`).
- Motion: no animation anywhere here; the busy spinner only under `motion-safe`.
- Large documents: the arrow cap (5.2), and a busy Apply that never blocks Cancel.

## 14. For `docs/design-system.md` when slice 1 or 2 is Done

- Token row `--direction-mark` (alias of `--accent`); new rows "Direction marks", "Starts here chip",
  "Operation bar" (6.1, citing Centre lines), "Simplify bar", "Smart simplify bar", "Remove small
  paths bar".
- Amend "Close path group" (shown only with an open path, last in the Node bar), "Find centre lines"
  and "Edit width" (no longer before or last), "Bend readout and badge" (the node and handle drag
  share it), rail tooltip of the Node tool.
- Shortcut table: "Keep a node or handle drag on one axis", "Nudge nodes", "Simplify (Ctrl+L)", rows
  for the three bars' keys, and "Reverse direction, Smart simplify, Remove small paths, Show path
  direction: none".

## 15. Questions

None for the customer: the popup rule and the notice rule are the customer's already. D1 to D8 go
to the PO as criterion amendments; D5 (Close path last) and the glyphs are vetoable at the demo.

Revision 2: none new for the customer (Frage 550 answered A on 2026-12-06; the Stop at field of 21.1 is not built). D9 to D15
go to the PO. D13 needs the PO's yes that a curve's midpoint by arc length is not a change of
accepted behaviour; default if unanswered: the D13 fallback (`t = 0.5` at n = 2).

## 16. Slice 5: rules carried over

Revision 2 (2026-12-06). Everything in sections 2 to 13 holds for slice 5 unless a section below
says otherwise: dimmed-not-hidden in the Node bar (`aria-disabled`, 40 % on the glyph, still a Tab
stop, the reason as the tooltip's muted line: the Join pattern), shown-or-absent in the Select bar,
no notice after a success, one accent, no new colour, no animation. Strings are written once in
`lib/nodeEditText.ts`; Rust sends codes and counts. Every choice here not fixed by a criterion is
**(Proposal)**, vetoable at the demo.

Lengths in the new fields and readouts are in the **document's display unit** (criteria 81, 90):
mm and cm 3 decimals, inch 4, trailing zeros trimmed, U+2212 for a minus in readouts; stored in mm.
(The built Simplify, Smart simplify and Remove small paths fields show mm whatever the display unit;
that is a finding for those bars, not a model for the new ones.)

## 17. Node bar order from slice 5 on (replaces the table of 2.1)

| # | Group (`role="group"` name) | Controls | Width | Sub-slice | Shown |
|---|---|---|---|---|---|
| 1 | Node kind | Make corner, Make symmetric, Make asymmetric (unchanged) | 84 px | | always |
| 2 | **Nodes** (the group gets this name) | **Insert nodes** (was Insert node, D13), **Divide into** field, Delete node, **Delete, keep shape**, Make line, Make curve, **Round corners…**, Join, Split | about 360 px | 5b, 5c | always |
| 3 | **Position** (new) | **X** field, **Y** field | 204 px | 5a | always |
| 4 | Direction | Show path direction, Reverse direction (unchanged) | 60 px | | always |
| 5 | Reduce | Simplify…, Smart simplify…, Remove small paths…, **Clean up** | 124 px | 5b | always |
| 6 | Centre lines | unchanged | about 150 px | | as today |
| 7 | (none) | Edit width (unchanged) | 96 px | | as today |
| 8 | Close path | unchanged, **stays last** (D5) | 208 px | | open path only |

- Why this order: node-level controls (kind, edit, position) left, path-level operations (direction,
  reduce, centre lines, width, close) right. Insert sits next to the field that sets how many it
  inserts; the two deletes sit together; Round corners sits with Make line and Make curve (the
  controls that reshape at a node). Position is the first group a maker reads after the node acts,
  as in Inkscape's node bar and Illustrator's Control panel (both put X and Y after the node acts).
- Width about 1340 px with all groups, about 1130 without Close path: two rows at 1440 x 900 with
  the panel open (the break falls after Position or after Reduce, whole groups), three at 1280, four
  at 800 x 600. No row-2 expander (every control is frequent). Each new group draws its own leading
  divider (2.1).
- Each sub-slice adds only its controls: 5a group 3; 5b Divide into, Delete keep shape, Clean up and
  the rename of Insert; 5c Round corners.
- **Pen window** (48 px buttons): unchanged by slice 5 (no fields at 48 px; Insert nodes there
  always divides into 2; Delete keep shape, Round corners and Clean up are not offered; Proposal).
- **Context menu** (2.2): after Delete node add **Delete, keep shape**; after Make curve **Round
  corners…**; after Remove small paths… **Clean up**. Same glyphs, same enabled rule, dimmed items
  `aria-disabled` at 40 %. X, Y and Divide into are not in the menu.

## 18. 5a: X and Y fields, Tab walk

### 18.1 The fields

| Property | Spec |
|---|---|
| Look | The "Bar number field" (design-system): 100 x 28 px each (the Move entry chip's X and Y width), 4 px apart, white ground, 14 px tabular text right-aligned, the label "X" or "Y" inside the left edge (12 px `--toolbar-icon`, as the placement chip), the display-unit symbol inside the right edge. An `input`, not a `ValueField`: no drag in the field, no wheel, no arrow stepping (the canvas arrows nudge by the same steps; Proposal) |
| Value | One node: its anchor. Several (any paths of the editing set): the centre of the axis-aligned box of the selected **anchors** (handles never count). Document coordinates as the rulers and the Move entry chip's Absolute mode read them: origin top-left, Y down, after the object's and its groups' transforms (a node of a rotated path shows where it is drawn) |
| Follows | Every frame the shown value changes: a node or handle drag, a bend, a nudge, Tab, Undo, Redo, a node paste (`0175`). Not while the field is being edited (its typed text stays until committed or restored) |
| Commit | Enter, Tab or Shift+Tab out of the field, or a press anywhere else commits: every selected node moves by (typed minus exact current value) on that axis only, handles along, one `move_anchors` commit, one step ("Move nodes"). Text equal to the **shown** text records nothing (so a shown 12.5 for an exact 12.50004 does not snap the node). A press on the canvas commits **before** the press acts, to the nodes that were selected when typing began; if that selection changes any other way before the commit (Undo, a History click), the typed text is dropped |
| Focus after | Enter: back to the canvas (the panel field rule), so Tab walks on at once. Tab: into Y (from X) or to the next bar control (from Y). Shift+Tab: the reverse. A press elsewhere: where it went |
| Escape | Restores the shown value and returns the focus to the canvas; writes nothing; the node selection stays (the cascade's "restore a bar field" step) |
| Parse | `parse_length` in the display unit: "20", "20,5", "−3", "2 cm", "0.5in". Anything else is refused (D9) |
| Invalid | Refused text or a result beyond ±1e7 mm for **any** selected node: the 2 px `--field-invalid` look, `aria-invalid`, the 12 px message line under the field, focus stays, nothing written. Messages: "Enter a number" (no number), "Too far from the document." (the nudge refusal's words). Cleared on the next keystroke |
| Dimmed | No node selected (a selected segment or handle alone counts as none): empty, `aria-disabled`, `readonly`, 40 %, still a Tab stop, tooltip muted line "Select a node." |
| Name | `aria-label` "Node X, millimetres" / "Node Y, millimetres" (unit word by display unit: millimetres, centimetres, inches); with several nodes `aria-description` "Centre of 3 selected nodes" |
| Tooltip | "X" (or "Y"); with several nodes the muted line "Centre of 3 nodes." (a state, not a tip); dimmed: "Select a node." |

Tests the tester can run from the criterion: a node at (12.5, 40) shows "12.5" and "40"; X typed 20
and Enter gives (20, 40) and one History step; nodes at (10, 10) and (30, 50) show 20 and 30; X typed
25 moves both by +5; "12.5+3" shows the invalid look and writes nothing.

### 18.2 Tab and Shift+Tab on the canvas

- **When Tab walks.** Node tool, canvas focused, an editing set with at least one path, no drag, no
  entry chip, no text field, **no operation bar** (D11). Then Tab and Shift+Tab are always consumed
  (`preventDefault`), whether a node changes or not (at the end of an open path nothing changes).
  With an empty editing set (nothing selected, or only primitives, clones, text) Tab is not handled
  and leaves the canvas as in every other tool. During a drag (a button held) Tab is consumed and
  does nothing, so the focus never leaves mid-drag (the Pen's rule, `0072` criterion 14).
- **What it selects**: criterion 83 (next or previous in stored order of the path of the active node;
  wraps on a closed path; stops on an open one; never jumps to another path; with no node selected
  the first node of the first path, Shift+Tab the last of the last). The selection is replaced; the
  X and Y fields follow in the same frame. Held Tab: every auto-repeat walks once more.
- **Ctrl+Tab, Alt+Tab, Ctrl+Shift+Tab**: not handled (the browser and the window manager own them).
- **Pan**: when the node lies outside the visible canvas (under the bar or the panel counts as
  outside), the smallest pan that puts it 24 px inside; at once, no animation, never a zoom.

### 18.3 Focus ring and the active node

- The **canvas keeps the focus** during the walk; the DOM focus ring of the canvas is not redrawn per
  Tab and nothing else in the DOM takes focus.
- The **active node** carries the keyboard cue: its glyph is selected (filled, as any selected node)
  and it also gets the 18 px hover ring (`--accent-hover`) while the walk is keyboard-driven, until
  the pointer next moves over the canvas. This is the focus-visible equivalent inside the canvas
  (WCAG 2.4.7); no new mark, no new colour.
- Screen readers: a visually hidden polite `role="status"` of the canvas says "Node 4 of 20" per
  walk step ("Node 20 of 20, end of path" when an open path stops the walk; "Node 1 of 20" after a
  wrap). The position is not spoken; the X and Y fields hold it.

### 18.4 Into the fields and out of the canvas (D10)

- **Enter** in the Node tool, canvas focused, at least one node selected, no operation bar, no chip:
  the focus goes to **X** with its text selected (the move chip's "type at once" habit). With no node
  selected Enter is not handled (as today). With an operation bar open Enter keeps its bar meaning
  (applies, 6.1).
- The keyboard loop for criterion 84: Tab to a node, Enter, type X, Tab, type Y, Enter (back on the
  canvas), Tab to the next node. Arrows nudge in between.
- **Leaving the canvas** (no keyboard trap, WCAG 2.1.2): Enter, then Tab through the bar; or Escape
  twice (clear the nodes, then the Select tool, where Tab leaves the canvas as before). The canvas's
  `aria-description` in the Node tool says "Tab moves between nodes. Enter edits the position."
  (screen readers only; nothing is drawn, no visible tip).
- Rail tooltip of the Node tool (section 11), muted line becomes: "Arrows nudge 1 mm, Shift 10 mm.
  Tab selects the next node. Ctrl+A selects all." (it names keys, as the line does today).

## 19. 5b: Insert nodes, Delete keep shape, Clean up

### 19.1 Divide into and Insert nodes

| Control | Spec |
|---|---|
| Insert nodes | The existing `Plus` button, renamed (D13). Enabled with a clicked segment or with two or more selected nodes that are neighbours on a path (criterion 85's run rule). Dimmed reason "Select a segment, or two neighbouring nodes." (it moves from the native `disabled` to `aria-disabled`, the Join pattern). Tooltip "Insert nodes" / muted line "Divides into 3 parts." (the field's current value; a state) |
| Divide into | Bar number field, 104 px, label "Divide into" inside the left edge (12 px), whole number right-aligned, no unit; default 2, 2 to 20; Up and Down step 1 (it is a count, not a position); Enter commits the field only and returns to the canvas (6.1 "Enter inside a field commits that field only"); Escape restores; refused text ("1", "21", "2.5", "x"): invalid look and the message "Enter a whole number from 2 to 20". `aria-label` "Divide into, parts". Not dimmed by the selection (it is a setting) but absent with the bar (D12). Remembered for the session (section 22) |
| Result | No notice. The new nodes are selected, the old selection kept (criterion 85), so the X and Y fields show their joint centre |

### 19.2 Delete, keep shape

| Item | Spec |
|---|---|
| Button | After Delete node. Glyph `SquareMinus` (the square is the node glyph; `Trash2` stays plain Delete; Proposal). Name "Delete, keep shape"; tooltip "Delete, keep shape (Ctrl+Delete)"; dimmed reason "Select a node." The Delete node tooltip gains its key: "Delete node (Delete)" |
| Keys | **Ctrl+Delete**, and **Ctrl+Backspace** (Cmd+Backspace on macOS, whose laptops have no forward Delete), gated as Delete (canvas focused, Node tool, no drag, chip, Pen path or operation bar), once per press, never on repeat (a held key must not eat a path) |
| Deviation | When the fit misses 0.05 mm: Action notice (status, 5 s) "Shape changed by up to 0.31 mm." (display unit; two decimals in mm and cm, three in inch). Under the bar's buttons for a button press, in the canvas notice slot for the key |
| Refusal | A path that would drop below 2 nodes (open) or 3 (closed) keeps its nodes; alone: notice "Not deleted: a path keeps at least 2 nodes." (or "a closed path keeps at least 3 nodes."); in a mixed selection the others go and the notice adds "1 path kept its nodes." |

### 19.3 Clean up

| Item | Spec |
|---|---|
| Button | Fourth in the Reduce group (Node and Select bar), glyph `CopyX` (duplicates removed; Proposal), name and tooltip "Clean up", muted line "Merges duplicate nodes, removes stray points."; dimmed with nothing selected: "Select a path." In the Select bar it is in the tree when the selection holds a plain or compound path at any depth (7). Immediate, no bar, no "…" |
| After a press | One step "Clean up". **No notice when something was cleaned** (D14). "Nothing to clean up." (status, 3 s) when nothing matched; no step. Skipped items: "Skipped: 1 locked path, 2 hidden paths." (the existing `skippedNoticeText`). Node bar notice slot (4 px under the buttons) or the Select bar's |
| Canvas | Nothing drawn (no preview: 0.001 mm cannot be seen). The node count in the status bar falls in the same frame |

## 20. 5c: Round corners bar

The fourth operation bar, all rules of 6.1 (in place, Apply and Cancel, Enter, Ctrl+Enter, Escape,
closed without writing by a tool or selection change and by Undo or Redo, 50 ms preview, "Working…"
past 150 ms, debounced status region).

| Control | Spec |
|---|---|
| Opener | **Round corners…** in group 2 of the Node bar (17), glyph `SquareRoundCorner` (the Select bar's rectangle Radius already uses it for the same act), tooltip "Round corners…" / muted "Rounds or chamfers the selected corners."; enabled when a selected node is of kind Corner and not the end of an open path; dimmed reason "Select a corner node." Not in the Select bar (it acts on nodes) |
| Bar | `role="toolbar"`, `aria-label` "Round corners" |
| Radius | `ValueField` 150 px (as the other bars), label "Radius" inside, display unit, default 2 mm, 0.01 to 1000 mm, log track (`v = 0.01 · 10^(5p)`), arrows 0.1 mm, Shift 1, Ctrl 0.01; typed values outside clamp and show the "limited" tag. Name "Corner radius, millimetres" |
| Chamfer | `ToggleButton look="bar"`, glyph `Octagon` (a square with cut corners), label "Chamfer", `aria-pressed`, off by default. Pressed: the field's label reads "Distance", its name "Chamfer distance, millimetres" (D15); the **number stays** (2 mm radius becomes a 2 mm setback; one field, one value; Proposal), the preview switches in the same frame |
| Readout | Items in order: "Rounds 4 corners" (or "Chamfers 4 corners"); with a reduction a `TriangleAlert` item "Radius limited to 3.2 mm at 2 corners" ("Distance limited to …"; the smallest reduced value, the count); "1 corner too short"; "3 not corners" (criterion 92: straight passes, sharper than 30°, ends, Smooth and Symmetric); "2 shapes skipped (not paths)" (primitives, criterion 94). Nothing to round: the single item "Nothing to round", Apply dimmed with that line as its tooltip's muted line |
| Preview | As 6.5 for Simplify: the committed outline stays black, the new outline is the Live preview outline (1.5 px `--preview-new`, white casing), the new nodes 4 px `--preview-new` squares; node glyphs, handles and direction marks of the editing set are not drawn while the bar is open. Skipped and limited corners get no mark of their own (the readout counts them; no clutter) |
| After Apply | One step "Round corners" (or "Chamfer corners"). No notice for a clean Apply; a notice with what the readout warned of: "Radius limited to 3.2 mm at 2 corners. Skipped: 1 corner too short, 3 not corners." |

## 21. Smart simplify: Stop at deviation (not built), readouts that say why

### 21.1 The field: **Not built (Frage 550 answered A, customer 2026-12-06)**

Kept for the record only; criterion 97 is withdrawn. Do not build.

| Item | B (stop on by default) | C (field exists, off by default) |
|---|---|---|
| Place | After Angle (or after Keep corners when Angle is hidden), before the readout | same |
| Look | `ValueField` 150 px, label "Stop at" inside, display unit; name "Stop at deviation, millimetres" | same |
| Default text | "Auto" in `--field-derived-fg` (the derived look of the Nodes field) | "Off" in `--field-derived-fg` |
| Tooltip muted line | "Auto: 5 % of each path's diagonal." With one path also the value: "Auto: 5 % of the diagonal, 3.79 mm." | "Off." |
| Typed | A length (0.001 to 1000 mm) shows in the normal ink and applies to every selected path; 0 shows "Off" | same |
| Back to the default | Empty text and Enter, or Ctrl+Backspace (Cmd) in the field (the panel field's reset key) | same |
| Track | Log, 0.001 to 1000 mm, as Smaller than; a drag or the wheel from Auto starts at the Auto value of the first path | from Off starts at 0.1 mm |

The Amount track ends at the reachable maximum (built), so a stop by the limit shortens it like the
crossing guard.

### 21.2 "Why it stopped" (criterion 95; the "(deviation limit)" reason is not built)

| Bar | Today (built) | From slice 5 |
|---|---|---|
| Simplify | "2 unchanged" | the reason per kind, each its own item: "2 unchanged: the area would change", "1 unchanged: it would cross itself" (criterion 41's two guards; Rust sends a reason code per outline). One path: "Unchanged: the area would change". The first item "Nodes 240 to 105" already names how many stay, so no second count (criterion 95 test: "Nodes 240 to 105" plus "N unchanged: the area would change") |
| Smart simplify | "Reaches 40 nodes" | "Reaches 40 nodes (crossing)"; the "(deviation limit)" form is not built (Frage 550 A) |

No `TriangleAlert` on these: they explain a limit, they do not warn of damage (the glyph stays for
"corners had to be removed" and "Radius limited"). The status region repeats them as today.

## 22. Remembered values (criterion 96) and controls under a preview (criterion 98)

**Remembered** for the running app, Apply and Cancel alike, never in the file or the Preferences,
the defaults again after a restart; a remembered value looks like any value (no "changed" mark, no
reset slot; typing over is the reset):

| Bar or field | Kept |
|---|---|
| Simplify | Tolerance |
| Smart simplify | Amount and its mode (percent, or Nodes when a count was typed), Keep corners, Angle, Stop at (typed value, Auto or Off). A remembered Nodes count reopens clamped to the reachable range; with several paths selected the bar reopens in percent with the percent that count meant |
| Remove small paths | Smaller than |
| Round corners | the value and Chamfer |
| Node bar | Divide into |

The bar reopens with that value **and its preview** (criterion 96 test). The session (Rust) keeps the
values, because it opens the bars; the TypeScript defaults in `nodeEditText.ts` stay as the first
values only (F3: the built bar reopens at the default).

**Under a preview** (Simplify, Smart simplify, Remove small paths, Round corners open; D12):

- The Node bar and the Select bar are not in the tree, so X, Y, Divide into, Insert nodes, Delete
  keep shape, Clean up and Round corners cannot be reached; nothing is dimmed.
- The context menu does not open (node presses do nothing, 6.1).
- Keys consumed with no effect and no notice: Delete, Backspace, Ctrl+Delete, Ctrl+Backspace, Ctrl+V,
  Ctrl+Shift+V, Ctrl+D (Interplay), as Ctrl+Z already is. Ctrl+C keeps working. Tab and Shift+Tab
  move the focus (D11). Enter applies the bar (6.1). Arrows do not nudge (6.1).

## 23. Keys, glyphs, strings

### 23.1 Conflict check (shortcut table of `docs/design-system.md` and `0175`)

| Key | Slice 5 meaning | Checked against | Result |
|---|---|---|---|
| Tab, Shift+Tab | node walk (Node tool, canvas, editing set) | Pen: Tab opens the entry chip (`0072`, Pen only); Text: Tab goes to the Text bar (Text only); entry chips and bar fields: Tab between fields (`dom_blocked` or chip open, gated off); rail: Tab between toolboxes (focus not on the canvas); `0175`: none | free in the Node tool (`key_table.rs` `tab_action` acts in the Pen only) |
| Enter | focus to X (Node tool, nodes selected) | Select and Text: enter a group (`enter_acts`, those tools only); Pen: finish; Offset, Measure, creation tools: their own; operation bars: apply (bar open wins); `0175`: none | free in the Node tool |
| Ctrl+Delete, Ctrl+Backspace (Cmd+Backspace) | delete, keep shape | Ctrl+Backspace resets a **focused** panel value field (field focus, gated off on the canvas); Delete and Backspace stay plain delete; `0175` claims no delete key and no Ctrl+X; Linux Ctrl+Alt+Delete is not involved (no Alt) | free on the canvas; **check in the browser build** that Chrome, Firefox and Safari do not act on Ctrl+Backspace or Cmd+Backspace outside a text field |
| Escape | restore an edited X or Y and return to the canvas | the cascade's first step "restore a bar field" | unchanged meaning |
| Up, Down in Divide into | step the count | arrows nudge only with the canvas focused (`dom_blocked`) | no clash |
| Insert nodes, Clean up, Round corners, Chamfer, Stop at | no key (Proposal) | Inkscape's Insert key would be free, but no Mac has it and "no key until usage shows one is needed" | none |

### 23.2 Glyphs (all in the installed `lucide-react`; none used for another act in the Node or Select bar)

| Control | Glyph | Note |
|---|---|---|
| Insert nodes | `Plus` | unchanged ("Add" in ui-elements §0) |
| Delete, keep shape | `SquareMinus` | `Trash2` stays plain Delete; `Eraser` is taken ("Discard, Wipe", the Pencil eraser) |
| Round corners… | `SquareRoundCorner` | the same act as the Select bar's rectangle Radius |
| Chamfer (toggle) | `Octagon` | |
| Clean up | `CopyX` | `BrushCleaning` is Remove small paths; `Sparkles` and `WandSparkles` mean AI and Automatic |
| X, Y, Divide into, Stop at | none | text labels inside the field |

### 23.3 Strings (English, sentence case)

| Where | Text |
|---|---|
| X, Y | labels "X", "Y"; names "Node X, millimetres", "Node Y, millimetres"; description "Centre of 3 selected nodes"; tooltip muted "Centre of 3 nodes."; dimmed "Select a node."; messages "Enter a number", "Too far from the document." |
| Tab walk (screen reader) | "Node 4 of 20", "Node 20 of 20, end of path"; canvas description "Tab moves between nodes. Enter edits the position." |
| Rail tooltip, Node tool | muted line "Arrows nudge 1 mm, Shift 10 mm. Tab selects the next node. Ctrl+A selects all." |
| Insert nodes | name "Insert nodes"; muted "Divides into 3 parts."; dimmed "Select a segment, or two neighbouring nodes." |
| Divide into | label "Divide into"; name "Divide into, parts"; message "Enter a whole number from 2 to 20" |
| Delete node | tooltip "Delete node (Delete)" |
| Delete, keep shape | name "Delete, keep shape"; tooltip "Delete, keep shape (Ctrl+Delete)" (macOS "Cmd+Backspace"); dimmed "Select a node."; notices "Shape changed by up to 0.31 mm.", "Not deleted: a path keeps at least 2 nodes.", "Not deleted: a closed path keeps at least 3 nodes.", "1 path kept its nodes." |
| Clean up | name "Clean up"; muted "Merges duplicate nodes, removes stray points."; dimmed "Select a path."; notices "Nothing to clean up.", "Skipped: 1 locked path." |
| Round corners | button "Round corners…"; muted "Rounds or chamfers the selected corners."; dimmed "Select a corner node."; bar "Round corners"; labels "Radius", "Distance", "Chamfer"; names "Corner radius, millimetres", "Chamfer distance, millimetres"; readouts "Rounds 4 corners", "Chamfers 4 corners", "Radius limited to 3.2 mm at 2 corners", "Distance limited to 3.2 mm at 2 corners", "1 corner too short", "3 not corners", "2 shapes skipped (not paths)", "Nothing to round"; History "Round corners", "Chamfer corners" |
| Stop at (not built, Frage 550 A) | label "Stop at"; name "Stop at deviation, millimetres"; values "Auto", "Off"; muted "Auto: 5 % of each path's diagonal.", "Auto: 5 % of the diagonal, 3.79 mm.", "Off." |
| Readouts (21.2) | "2 unchanged: the area would change", "1 unchanged: it would cross itself", "Unchanged: the area would change", "Reaches 40 nodes (crossing)", "Reaches 7 nodes (deviation limit)" |
| History | "Move nodes" (X, Y), "Insert nodes", "Delete nodes", "Delete nodes, keep shape", "Clean up" |

Plurals as `penText.ts` ("1 corner", "2 corners"; "1 path kept its nodes", "2 paths kept their
nodes").

### 23.4 States

| State | Node bar | Select bar |
|---|---|---|
| Nothing selected | X, Y dimmed empty; Insert nodes, Delete keep shape, Round corners, Clean up dimmed with reasons; Divide into enabled | Clean up not in the tree |
| Path selected, no node | X, Y dimmed; Clean up enabled; Insert nodes enabled only with a clicked segment | Clean up shown |
| Only Smooth or Symmetric nodes, or only end nodes | Round corners dimmed "Select a corner node." | n/a |
| Corner nodes that all fail the geometry (too sharp, straight pass) | Round corners enabled; its bar says "Nothing to round", Apply dimmed | n/a |
| A clone-only or generated-only selection | unchanged text-only bar (no slice 5 controls) | unchanged |
| An operation bar open | not in the tree (D12) | not in the tree |
| Large documents | X and Y read the box of the selected anchors once per frame at most; Clean up and Insert nodes are one commit; Round corners previews 200 corners within 50 ms (criterion 90), "Working…" past 150 ms | same |

### 23.5 Accessibility additions to section 13

- Tab order of the bar is the order of section 17; inside Position: X, then Y.
- The X, Y and Divide into fields: visible label inside the field and an `aria-label` that contains
  it (WCAG 2.5.3), `aria-invalid` with the message line as `aria-describedby`, dimmed with
  `aria-disabled` and `readonly`, never the `disabled` attribute (stays a Tab stop with its reason).
- Hit targets: fields 28 px high, 36 px under `pointer: coarse`.
- Live regions: the canvas walk status (18.3); the bars' existing debounced regions carry the new
  readout items; notices through the Node bar's or the canvas notice slot's region as today.
- No motion: the Tab pan is instant; the preview has no transition.

## 24. For `docs/design-system.md` when 5a, 5b and 5c are Done (list only; not edited now)

- **New rows (Spacing and sizing table):** "Node position fields" (18.1); "Node walk" (18.2, 18.3,
  including the 18 px ring on the active node during a keyboard walk); "Divide into field" (19.1);
  "Delete, keep shape" (19.2); "Clean up" (19.3); "Round corners bar" (20, citing "Operation bar");
  ("Stop at deviation field": not built, Frage 550 A.)
- **Amended rows:** "Simplify bar" (the reasons of 21.2 replace "2 unchanged"); "Smart simplify bar"
  ("Reaches … (crossing)" and "(deviation limit)", the Stop at field); "Operation bar" (values
  remembered for the session, the controls under a preview of 22); the Node bar order row or "Close
  path group" (the order of section 17, Close path still last); the Node tool rail tooltip.
- **Shortcut table, new rows:** "Select the next or previous node: Tab, Shift+Tab (Node tool, canvas
  focused, an editing set; consumed while it walks; not with an operation bar open)"; "Edit the
  position of the selected nodes: Enter (Node tool, nodes selected) focuses X; Enter commits and
  returns to the canvas; Escape restores"; "Delete nodes, keep shape: Ctrl+Delete or Ctrl+Backspace
  (Cmd+Backspace)".
- **Shortcut table, amended rows:** "Delete selected node(s)" (consumed without effect under a
  preview); "Escape cascade" (the X and Y fields restore and return to the canvas); "Insert nodes,
  Clean up, Round corners: none" added to the no-key row of section 14.
- **ui-elements §0 "Common symbols", feature-specific line:** Delete keep shape `SquareMinus`, Round
  corners `SquareRoundCorner`, Chamfer `Octagon`, Clean up `CopyX`.
- **Interaction conventions, "Keyboard concept":** a canvas tool may keep Tab while it walks its own
  items (the Node tool, like the Pen with a path in progress), provided Enter or Escape leaves it.
