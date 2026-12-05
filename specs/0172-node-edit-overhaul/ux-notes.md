# 0172 Node edit overhaul: UX notes

ux-engineer, 2026-12-05. Revision 1, written against `specification.md` (Draft, criteria 1 to 80;
slice 5 only where it touches the layout, section 13). Where a sentence here differs from a
criterion, section 1 says so and why; the PO amends the criterion or tells the UX engineer.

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
| Tab | (slice 5a, not now) | | today Tab leaves the canvas in the Node tool; 5a's Tab-to-next-node needs its own focus decision when it is built |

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
