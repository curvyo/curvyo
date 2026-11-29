# UX notes: 0158 pen display (slice 1 Pressure Pencil, slice 2a Pen window, slice 2b Pen layout and Follow view, slice 3 Stroke quality, slice 4 Brushes, slice 5 Shape builder, slice 6 Handwriting)

UX engineer, 2026-11-27. Slice 1 only (criteria 1 to 17 of `specification.md`, Frage 414 A). Checked
against `frontend/src/components/ToolRail.tsx`, `frontend/src/workbenches/builtin.tsx`,
`frontend/src/components/PenModeBar.tsx`, `frontend/src/App.tsx` (overlay row), the width editing
rows of `0110`/`0115` and `docs/design-system.md`. The design-system rows "Pencil tool", "Pencil bar",
"Pencil eraser" and "Tool rail architecture" are updated to match these notes. Own choices are
marked **(Proposal)**; the customer can veto them at the demo.

## 1. Rail slot, glyph, key, tooltip

- **Slot: the eighth button of the Tools card, after Text.** The 0032 rows placed the Pencil seventh,
  after Polygon/Star; Text (`0074`) took that slot in ship order, and its row already says "the Pencil
  takes the slot after it". A new creation tool appends at the bottom of the Tools card; no built
  button moves. Not in the "More tools" card (Offset, Measure, Test grid, Generators): those are path
  and job tools, the Pencil is a creation tool beside the Pen.
- **Glyph:** Lucide `PencilLine`, 20px, as the other tools (`Pencil` is the History tab's Change kind,
  `PenTool` is the Pen, `LineSquiggle` is the Pen bar's Freehand mode).
- **Key `P`:** free. `letter_action` in `curvyo-editor-wasm/src/session/key_table.rs` binds b, n, e,
  o, t, i, `*`, r, s, m, k, h, v; nothing in the frontend reads P; the sketch rail has no letters. A
  tool letter in every state, like `B`, `N`, `E`, `T` (no selection entry behind it). Ignored under the
  general letter gate (drag, chip, focused control, unfinished Pen path, modifiers, repeat).
- **Tooltip and name:** "Pencil tool (P)" in every state (P has no Select-tool meaning, so no "Esc, P"
  variant; the old row's "Esc, P" is dropped). No hint line (customer rule, no operating tips).
- **Workbenches:** drawing and output pages (`vectorRail` serves both). Not on sketch pages (own rail).
- **Rail height.** The Tools card becomes 8 x 44 + 4 = 356px, ending 368px below the viewport top; the
  Group, More tools and Import cards move down 44px (the announced exception (2) of "Tool rail
  architecture"). Column A then ends 624px below the top off laser pages (580 today) and 668 / 712px on
  a laser page with Test grid / Generators, past the 582px of the 640px minimum window. Today column A
  has no scrolling (no `overflow-y` in `ToolRail.tsx`), so at the minimum window Import is cut off.
  **(Proposal)** build the existing "Too short" rule for column A with this slice: the Tools card stays
  fixed, the cards below it scroll inside the column (`overflow-y: auto`, thin scrollbar, a focused
  button scrolled into view). This is the rail rework of `docs/technical-debt.md` ("Rails scroll and a
  single column on small screens", customer 2026-11-23) reduced to column A; the alternative is to
  accept the overshoot as Frage 403 did for column B. **Needs the lead** (see report).
- **Keyboard on the rail:** unchanged model; the Tools card keeps one Tab stop per tool (8 stops), the
  roving-toolbar change stays a separate decision.

## 2. Pencil bar

Shown whenever the Pencil is the active tool, for a mouse too (the 0032 rule "absent until a pen was
seen" is withdrawn: a mouse needs Smoothing and Simulate pressure). The pressure readout of 0032 is
gone (the Pen probe of slice 0 shows it). `role="toolbar"` "Pencil options", the look of the Pen bar
(pill, `--toolbar-bg`, panel shadow, rows of 36px, 28px controls, `text-sm`, groups 25px apart with the
1px 20px 25% divider). **Placement:** the Pen bar's place (`PEN_BAR_PLACE`: centred from a 1100px wide
canvas, right-aligned below it, so it clears the page name label).

Order, left to right **(Proposal)**: the control every stroke uses first, then the switch, then the
group the switch governs, so turning the switch never moves anything left of the pointer.

| # | Control | Type (design system) | Default | Range, steps | Accessible name |
|---|---|---|---|---|---|
| 1 | Smoothing | value field of the Pen bar's Freehand Smoothing (`TraceField` / `ValueField`, label inside left, `%` inside right, 150px) | 40 % | 0 to 100, arrows 1, Shift 10 | "Pencil smoothing" |
| 2 | Simulate pressure | `ToolbarSwitch` (label then switch, the whole row is the target) | off | | "Simulate pressure" |
| 3 | Min, Max | two value fields as Smoothing, 112px each, 4px apart, labels "Min" and "Max" inside left, `mm` inside right, two decimals | 0.2 mm, 2 mm | 0.05 to 20 and 0.1 to 50; arrows 0.1, Shift 1, Ctrl 0.01 | "Minimum width", "Maximum width" |
| 4 | Curve | segmented text group (`ToggleGroup` bar items, 3 x 52px): Soft, Linear, Firm | Linear | | `role="radiogroup"` "Pressure curve" |
| 5 | (state) "No pen pressure" + "Pen probe..." | muted state label, then a 28px text button in the Edit width button look | not shown | see section 4 | label `role="status"` |

- **Min and Max.** Max is never below Min: a Max typed or dragged below Min is raised to Min and the
  field shows the raised value (0032); a Min above Max raises Max to the same value, so the value the
  maker just set is kept **(Proposal)**. Typed values: Enter commits, Escape restores, an invalid entry
  outlines the field with the field's own message, as every value field.
- **Smoothing** is the Pencil's own session value, not shared with the Pen's Freehand Smoothing
  **(Proposal)**: Frage 414 A keeps Freehand untouched, and a shared value would make one tool change
  the other.
- **When Curve, Min and Max are dimmed.** Dimmed (40 %, `aria-disabled="true"`, still focusable and in
  the Tab order, no hover ground, no edit, value still shown), not hidden, so the bar never changes width
  under the pointer. Dimmed exactly when the next stroke cannot use them: Simulate pressure is off **and**
  either no pen has been seen in this session (mouse only) or the last pen stroke had no pressure.
  Otherwise active (a pen seen and not yet shown to lack pressure, a pen stroke with pressure, or
  Simulate pressure on). Their tooltip gets the unavailable line "Needs pen pressure or Simulate
  pressure." (the reason line of a dimmed rail button, "Laser pages only.", not an operating tip).
  Smoothing and Simulate pressure are never dimmed. With a pen that has pressure, Simulate pressure
  stays operable and is ignored (criterion 8); it is not dimmed, because the same session can switch to
  a mouse.
- **When a change applies:** from the next stroke (criteria 4, 9); a change during a stroke is not
  possible because the bar takes no focus and no pointer while a stroke runs.
- **Lifetime:** session state, never in the document; kept across New and Open for the app run
  **(Proposal: these settings belong to the hand, not to the drawing)**; back to the defaults at the
  next app start.
- **800 x 600 (overlay row about 356px, panel open).** Wraps by whole groups: row 1 Smoothing and
  Simulate pressure (150 + 25 + about 160 + padding, about 351px), row 2 Min and Max (228px), row 3
  Curve; 108px. Row 4 holds the state group when it shows (144px). Measured at build in the browser
  build; if row 1 does not hold both, the Smoothing field shrinks to 136px (not the Pen bar's). The
  wrap is accepted, as for the 0032 bar: the bar stays inside the overlay row and never runs under the
  panel. At 1440 x 1000 it is one row of about 790px (about 1010px with the state group).

## 3. Drawing: cursor, preview, release, Escape

- **Cursor:** `crosshair` on the canvas while the Pencil is active, for mouse and pen, hovering or in
  contact (as the 0032 row). The arrow over the bar and the rail. A hovering pen moves the pointer as a
  mouse does and starts nothing (criterion 11); the Pencil draws no hover highlight on objects (it does
  not pick them).
- **Live preview (criterion 10), row "Live preview outline":** with pressure, or with Simulate pressure
  on, the hollow 1.5px `--preview-new` outline of the variable-width stroke a release would commit,
  white casing over filled artwork, no fill; without pressure and without simulation the 1.5px blue
  line of the centre line. The preview turns from line to outline in the frame the first usable pressure
  arrives (the first sample that is neither 0 nor 0.5; with simulation, from the second sample, when a
  speed exists). At least one update per animation frame up to 2000 samples.
- **Release:** in one frame the preview goes and the black object appears within 0.15 mm of it, selected
  as a finished Pen path is; the tool stays the Pencil, so the next stroke starts at once. Undo step
  "Pencil stroke".
- **Escape** during a stroke: the preview goes, nothing is written, the rest of the contact is ignored
  until the pen lifts (no new stroke starts mid-contact). The first step of the Escape cascade; a second
  Escape leaves to the Select tool, as for the Pen.
- **Hidden or locked target layer:** on the press nothing starts and the Pen's notice shows ("Layer Cut
  is locked. Unlock it or choose another layer." / "... is hidden. Show it ..."), no preview.
- **Too short** (fewer than 2 samples or under 0.1 mm, criterion 15): nothing is created, no notice
  **(Proposal)**: a tap of the pen is common and a notice per tap would nag. The selection is unchanged.
  *(Amended by 12.5 for slice 3: a too-short contact on an object selects it, on empty canvas clears
  the selection.)*
- **Right-click** (often the barrel button in the driver) does nothing in the Pencil **(Proposal)**;
  barrel bits are carried and unused (criterion 11).

## 4. States and messages

- **No pen pressure.** After a pen stroke (pointer type pen) that had no pressure (criterion 7), the bar
  shows its last group: "No pen pressure" (14px, `--panel-muted-fg`, a state label, `role="status"` so it
  is announced once) and a 28px text button **"Pen probe..."** that opens the probe page of slice 0
  (`openPenProbe`, the same page as the File tab's button). The group stays while the state lasts (for
  the session) and goes after the next pen stroke with pressure. No alert, no dialog, nothing on the
  canvas. The stroke itself is the uniform stroke of criterion 7 (or the simulated one).
- If the platform reports the pen as a mouse (WebKitGTK without the native route, `adrs.md` note), the
  app cannot tell a pen is there; the stroke is a mouse stroke and no state shows. The Pen probe stays
  reachable from the File tab.
- **No other new messages.** Erasing nothing writes nothing and says nothing.

## 5. Eraser end (criterion 12)

- **Cursor:** while the eraser end is in range over the canvas, the eraser cursor: a 16px circle (the 8px
  hit reach as a radius) in 1px black with the white halo of the Pen cursors, hotspot at its centre, and
  a 12px Lucide `Eraser` glyph at its lower right, so it is not read as a crosshair **(Proposal)**;
  `crosshair` where custom cursor images are ignored. Back to the crosshair when the tip end returns.
- **Before contact:** the object the eraser would delete (8px rule of `0014`, topmost hit, hidden and
  locked objects never) shows the Select tool's hover box (`--hover-box`), as the criterion says.
- **During contact:** every object the eraser path has come within 8px of keeps the hover box, the set
  grows as it moves; no trail is drawn **(Proposal)** (the highlighted objects are the answer to "what
  goes", and a trail would be a new overlay kind). The render side needs the hover box for a set, not
  one object.
- **Lift:** the highlighted objects are deleted in one step "Erase"; they leave the selection, the rest of
  the selection stays **(Proposal)**. Nothing touched: no commit. **Escape** during contact drops the
  highlight and deletes nothing.
- Only with the Pencil active and only on the canvas; over the bar or the rail the eraser end presses like
  the tip.

## 6. Pen ergonomics in this slice

- **Targets:** the bar's 28px controls in 36px rows and the 40px rail buttons are above the 24px
  minimum; on the Kamvas 13 (about 166 ppi) a 28px control is about 4.3 mm, enough for a pen. No pen-size
  variant in slice 1 (that is the Pen layout of slice 2).
- **No hover-only affordances:** every bar control is named on the control; tooltips repeat names and the
  dimmed reason only. Nothing is revealed by hover.
- **No double-click needed:** drawing is press, move, lift; a tap on a value field types, a drag changes
  it; the value fields already take the 8px slop for any pointer that is not a mouse
  (`useSliderPointer`), so a pen tap does not nudge a value. On Linux a pen the webview reports as
  "mouse" gets the 3px slop; accepted for slice 1.
- **The bar takes no focus** from a press on the canvas; while a stroke runs the bar does not react to the
  pointer.

## 7. Accessibility and keyboard

- Tool: `P`; rail button `aria-pressed`, name "Pencil tool (P)", focus ring of the rail. Drawing is
  pointer-only, like the Pen's freehand; nothing else in the tool needs a key except Escape.
- Bar: Tab order after the canvas, as every bar; inside, one Tab stop per control: Smoothing, Simulate
  pressure (Space), Min, Max, Curve (one stop, Left and Right choose, no wrap, Home, End), Pen probe...
  (Enter, Space). Value fields: arrows (Shift 10x, Ctrl 1/10), Home, End, Enter, F2 or a digit to type,
  as the Pen bar's Smoothing. A mouse press on a bar control hands focus back to the canvas,
  as the Pen bar does; a key press keeps it.
- Dimmed fields: `aria-disabled` plus the reason in the tooltip and `aria-description`. Contrast as built
  components (no new colour; the eraser highlight reuses `--hover-box`).
- Undo names "Pencil stroke" and "Erase" in the History tab.

## 8. Forward look: the fixed Pen layout (slice 2)

The Pen layout (Frage 413 A, fixed) will show a few tools and a slim property strip with large targets.
So that slice 1 does not paint us into a corner: the Pencil settings live in the session, not in the bar
component, so a second bar or strip can show the same values; the bar controls are the shared
components (`ValueField`, `ToolbarSwitch`, `ToggleGroup`) that the strip can render at a 40px target size
instead of copying them; the bar order (Smoothing first, width settings after the switch) is the order
the strip keeps; the eraser needs no UI at all, which suits a canvas-only toggle. An **Eraser tool
button** in the Pen layout (the spec's list) would set the Pencil's eraser behaviour for the tip, for
pens without an eraser end. The "No pen pressure" state and the Pen probe link move into the strip
unchanged. *(Superseded for slice 2 by sections 9 and 10: the strip renders the shared components
at 48px, not 40px.)*

# Slice 2: Pen window

UX engineer, 2026-11-27. Parts 2a (criteria 1 to 20) and 2b (criteria 1 to 9) of `specification.md`,
ADR 0096, Fragen 409 A, 413 A, 415 A. Checked against `frontend/src/App.tsx` (overlay row, no menu),
`ToolRail.tsx`, `workbenches/builtin.tsx`, `PencilBar.tsx`, `NodeToolbar`, `panel/FileTab.tsx` and
`PenProbe.tsx` (the diagnostics slot), `lib/viewTool.ts` (the unused Pan and Zoom state of `0093`),
`session/navigation.rs`, `session/pages.rs` and `session/layers.rs` (active page and active layer are
session state, so per window), and `docs/design-system.md`. Design-system rows added or amended:
"Pen display section", "Pen window", "Pen rail", "Pen window states", "Pen window steps", "Pen
layout", "Pen strip", "Pen layer pick", "Canvas only", "Follow view", "Pen window frame", token
`--pen-view-frame`. Own choices are **(Proposal)**. Customer facts this depends on: handedness (the
rail side) and what the Kamvas pen's barrel buttons send (section 9.6).

## 9. Part 2a: Pen window

### 9.1 "Open pen window" in the main window

- **Place: the File tab, a "Pen display" section in its diagnostics slot**, above the existing
  **Pen probe...** button (end of the tab, after Quit and Extensions) **(Proposal)**. Reason: there is
  no menu since `0051`, the rail holds tools, and the File tab already holds the other pen-display
  command. Desktop only; the browser build draws neither the section nor the button (criterion 1).
  No key, no chord (**Proposal**: once per session; a chord can come with the shortcut review).
- **Look:** the File tab's outline text button, 244 x 28px (36px coarse), then the Pen probe
  button 8px below as today. `section` named "Pen display", no heading text.
- **States of the one button (label is the state):**

| State | Label | Behaviour |
|---|---|---|
| Closed | **Open pen window** | Creates the window labelled `pen` |
| Opening (press to the pen window's first frame) | **Opening pen window...** | `aria-busy`, presses ignored, not dimmed |
| Open | **Show pen window** | Raises, un-minimises and focuses the pen window; no second window (criterion 1) |
| Failed (no first frame within 10 s, or the window could not be made) | back to **Open pen window** | Canvas notice, alert, 8 s: "The pen window could not be opened." |

- A close of the pen window by the window manager or a crash (criterion 10) turns the label back to
  **Open pen window** in the frame the main window learns of it; no notice.
- Close of the project (criterion 12) closes the pen window; New and Open keep it, it reloads.

### 9.2 What the pen window shows (2a)

- **Canvas** filling the window, the default tool **Pencil** (**Proposal**; also 2b's edge case),
  the view on open: **Fit page** of the main window's active page (criterion 12 for New and Open;
  **Proposal** for the first open: the open handshake must carry the main window's active page id,
  architect). No rulers, no status bar, no Properties panel, no page list, no collaboration pill,
  no presence pointers.
- **The pen rail** (left, design-system row "Pen rail") built at its final 48px size already in 2a
  **(Proposal: building it at 40px first and resizing in 2b is wasted work)**. Cards, top to bottom:
  1. **Tools:** Pencil (`PencilLine`, "Pencil tool (P)"), Select (`MousePointer`, "Select tool (S or
     Esc)"), Node (`MousePointer2`, "Node tool (N)"). Radio, `aria-pressed`, the rail look.
  2. **Edit:** Undo (`Undo2`), Redo (`Redo2`), Delete (`Trash2`). Commands, not tools. Undo and Redo
     act on this window's own steps (criterion 6); tooltip "Undo: Pencil stroke (Ctrl+Z)", "Redo:
     Erase (Ctrl+Shift+Z)"; dimmed (`aria-disabled`, 40 %, still named) when this window has nothing
     to undo or redo. The "Undid: ..." notice of `0020` shows in the pen window's notice slot.
     **Delete** does what the Delete key does in the active tool: Select and Pencil delete the
     selected objects (the Pencil leaves its last stroke selected, so "draw, Delete" removes it),
     Node deletes the selected nodes or the selected width point; dimmed when there is nothing to
     delete; one step "Delete" as the key.
  3. **View:** Zoom in (`ZoomIn`), Zoom out (`ZoomOut`), Fit page (`Fullscreen`), Pan (`Hand`). See
     9.3.
- **Why Delete and the View card (contradiction with the spec's list "Select, Node, Pencil, Undo,
  Redo"):** with a pen alone there is no Delete key, no wheel and no Space. Without Delete an
  older stroke can only go by Undo of everything after it; without zoom and pan the window shows
  the fitted page only and fixing a node at 10 mm scale is not possible. Both are needed in 2a for
  "draw and fix a stroke with the pen alone" **(Proposal; the PO adds them to 2a criterion 1 or a
  new criterion)**.
- **The active tool's bar**, in the main window's overlay row place (top, right of the rail):
  - Pencil: the Pencil bar of slice 1 unchanged (28px controls; 48px comes with the strip in 2b).
  - Node: the Node bar without the Centre lines button (it opens a main-window bar with an info
    page) **(Proposal)**; Insert, Delete, the convert buttons, Line, Curve, Join, Split, Close path
    and the width edit toggle stay. Insert (between selected nodes) is the pen route to a new node,
    no double-click needed.
  - Select: **no bar** in the pen window **(Proposal)**. The Select bar holds align, operation kinds,
    Trace, Recognise, tiling, place-on and text controls that open main-window bars and panels;
    the pen window's Select is for picking and moving strokes. Contradiction with "the active
    tool's own bar" of 2a for Select only.
- **Keys** while the pen window has focus: the shared ones work (Ctrl+Z, Ctrl+Shift+Z, Delete,
  Escape, Space-pan, P, S, N, Ctrl+S which saves in the main window, criterion 9). Letters of tools
  that are not in the pen window (B, R, E, T, I, O, M, ...) and Ctrl+O, Ctrl+N, Ctrl+I do nothing, no
  notice (the `0093` precedent for foreign tool keys) **(Proposal)**.
- **Layer and page the pen draws into:** the pen session's active layer (front-most until a
  selection sets it, as `session/layers.rs` does; the shared selection therefore sets it from the
  main window too) and its active page (a tap on another page's frame activates it, as today).
  2a shows neither; 2b adds the layer (section 10.3).
- **Sketch pages** in the pen window: shown, but the pen tools act on drawing and output pages
  only; a press on a sketch page shows the notice "Sketch pages are edited in the main window."
  **(Proposal)**.

### 9.3 Pan and zoom with a pen alone

- **Zoom in / Zoom out:** one tap zooms by a factor of 1.414 (two wheel notches; four taps = 4x)
  about the centre of the free canvas (right of the rail, below the bar), range 2 % to 8000 % as
  the wheel; dimmed at the end of the range **(Proposal)**.
- **Fit page:** the active page whole in the free canvas, centred, with 24px margin; the session's
  page-and-guides fit (`show_page_and_guides`) without its "only when outside" condition
  **(Proposal)**.
- **Pan (Hand)** is a latching toggle (the `lib/viewTool.ts` "pan" state, now per window): while
  pressed, a tip drag pans in any tool and the tool's bar and state stay; cursor `grab` / `grabbing`
  (row "Pan cursor"). It releases on a second tap and when a tool is chosen, so the next tip touch
  draws as the maker expects **(Proposal)**. A pen hovering does not pan.
- **Barrel button:** no new binding in slice 2 (out of scope). If the driver sends the middle mouse
  button, a barrel-held drag already pans (the existing middle-button pan); a right button does
  nothing in the Pencil (slice 1). The Hand toggle is the route that works with every driver.
- No zoom readout in the pen window (the canvas is the product; the status bar stays in the main
  window).

### 9.4 Title, selection, notices

- **Window title:** "Pen window — Poster.curvyo — Curvyo" ("Pen window — Untitled — Curvyo", in a
  workspace "Pen window — Box job / Sides / Lid — Curvyo"), never the "*" dirty marker: the main
  window owns the unsaved state (criterion 9) **(Proposal)**.
- **The other window changed the selection:** no notice, no flash, no animation. The selection box
  and handles appear in the frame the selection arrives, as for a local selection, and the main
  window's Properties panel shows the new selection; that is the cue (a notice per stroke would nag:
  every Pencil stroke selects itself). **(Proposal)** One guard: while a value field in the
  receiving window is being typed in or dragged, or a chip is open, the arriving selection waits
  until that field commits or is cancelled, so a typed value never lands on another object; this
  holds the selection for longer than "a frame later" of criterion 4 (PO to confirm).
- **Notices** in the pen window use its own canvas notice slot (centred in the free canvas, 12px
  above the bottom). Texts: criterion 15 "The text was deleted in the other window.", the Pen's
  locked or hidden layer notices, "Undid: ...", errors of criterion 13 (never a dialog).

### 9.5 "Waiting for the main window" and "Out of sync, reloading" (row "Pen window states")

Both use the Document preview's pause pattern without its blue frame (it means "preview"):

- the rail and the bar at 40 % and `inert`; the canvas keeps drawing the document as it is; the
  arrow cursor; pen samples and presses on the canvas are ignored; a stroke or drag in progress is
  cancelled as by Escape (nothing written, criterion 8);
- the persistent banner in the pen window's notice slot, `role="status"`, announced once:
  **"Waiting for the main window"** (criterion 13) or **"Out of sync, reloading..."** (criterion 18);
  no button (the dialog is on the other screen, the pen cannot reach it);
- ends in the frame the main window's dialog closes, or the full project has been shown; after a
  reload the tool and view stay, the selection is empty, and this window's undo starts empty (the
  main window keeps every step); one notice "Reloaded from the main window." **(Proposal)**.
- Canvas-only (2b) does not hide the banner.

### 9.6 History tab, first run, placement

- **History tab (main window):** a step of this device's pen window shows **"Pen window"** in the
  author place of line 2 (where "You" stands), glyph and operation name unchanged ("Pencil stroke,
  1 path, Pen window, 12:03"); a collaborator's pen window step shows **"Pen window of Marc"**
  (criterion 17). The main window's Undo and Redo (History tab and keys) act on its own steps only,
  so their tooltips name its own last step. The pen window has no History tab.
- **First-run hint "drag this window onto your tablet": none** (customer rule of 2026-10-16, no
  operating tips). The window opens at the remembered place, or where the compositor puts it; the
  maker drags it once and it comes back there (criterion 16). Nothing explains the remembered
  placement: it is consistent, so it needs no words. If the customer wants a hint, that is their
  call (question in the report).
- **Remembered placement:** size always, position and screen where honoured, and the **maximised
  state** (an additive field of `pen_window.json`; on a 1920 x 1080 pen display the maker will
  maximise it) **(Proposal, criterion 16 lists size and position only)**. On Wayland the window
  opens where the compositor puts it every time; no message.
- **Default size:** 1200 x 720 instead of "about 960 x 600" **(Proposal)**: the 2b rail needs 640px
  of height in one column (section 10.2); 720 also fits inside a 1366 x 768 screen.
- **Closing the pen window** is the window manager's close button (the pen can tap it); no in-app
  Close button **(Proposal)**.

## 10. Part 2b: Pen layout and Follow view

### 10.1 The fixed layout (Frage 413 A)

One layout, no setting, no customise button, nothing stored about it. Every control is a 48 x 48px
target (`size-12`), 4px inside a card, cards 56px wide, 8px apart, inset 12px from the window's left
and top edge (the rail's `--rail-inset`). At about 166 ppi (Kamvas 13, scale 1.0) 48px is about
7.3 mm. Chrome sits at the top and left only; the bottom and the right edge, where a right hand
rests on a tilted display, carry nothing interactive (only the notice banner, which takes no
input). The 12px inset keeps targets off the bezel edge, where pen accuracy is worst, and off the
desktop's hot corner (GNOME Activities at the top-left screen corner).

| Place | Content |
|---|---|
| Rail, left column | Tools: **Pencil, Eraser, Select, Node** (200px). Edit: **Undo, Redo, Delete** (152px). View: **Zoom in, Zoom out, Fit page, Pan, Follow view** (248px) |
| Strip, top, right of the rail | The Pen strip (10.3), 56px high, left-aligned 12px right of the rail |
| Top-right corner | The **Canvas only** toggle, its own 56 x 56px card, 12px from the right and top edges |
| Bottom centre | The notice slot (no controls) |

- **Order (Proposal):** by frequency for drawing, Pencil first (the main window keeps Select first;
  the pen window is its own curated layout). Eraser next to the Pencil because the two alternate.
- **Height:** 12 + 200 + 8 + 152 + 8 + 248 = 628px plus a 12px bottom inset: 640px. At 1920 x 1080
  and at 1366 x 768 (about 730px inside the title bar) one column holds it. Below 640px the View card moves to a second column beside the first, top-aligned (the
  main rail's two-column model, not a setting) **(Proposal)**.
- **Width at 1366 x 768:** rail 80px, strip about 560px, corner toggle 68px: about 660px stay clear
  in the top row; the canvas runs under the floating chrome as in the main window, so it keeps 94 %
  of the window width (criterion 8's 60 % holds by a wide margin; the criterion is better read as
  "no control clipped or overlapped").
- **Handedness: the rail stays left for everyone, no mirror switch** (a switch is the configuration
  the customer declined). Reasons: the main window's rail is left (one model for the maker's eye);
  the Kamvas 13's express keys sit on its left bezel in the default orientation, where a right-hander's off hand already rests;
  the drawing hand of a right-hander covers the bottom-right, which stays empty. If the customer is
  left-handed, the fixed layout is mirrored once, for everyone, as a product decision (a fact to ask,
  not a setting) **(Proposal)**.
- **No hover-only affordance:** every control is named by its glyph and accessible name; tooltips
  (pen hover shows them after 400ms, `side="right"` for the rail, `bottom` for the strip) repeat the
  name and the key only. **No double-click:** every function is a tap or a drag; Insert node,
  Delete and Fit page replace the double-click and key routes; double-clicks the shared Select tool
  understands (enter a group, edit a text) may still work, nothing depends on them.
- **Palm and edges:** the Kamvas 13 has no touch as far as known, so a resting palm triggers
  nothing; a touch pointer is ignored by the Pencil (slice 1 criterion 11) and by every pen-layout
  control (`pointerType === "touch"` presses do nothing) **(Proposal)**, so a later touch model does
  not need a rework.

### 10.2 Rail controls added in 2b

- **Eraser** (`Eraser`, "Eraser"): a radio item of the Tools card. On: the tip erases as the eraser
  end does (criterion 2, row "Pencil eraser": cursor, hover box set, "Erase" on lift); the strip stays
  the Pencil's, so nothing jumps between the two. A second tap on the pressed Eraser returns to the
  Pencil **(Proposal)**. Not remembered: a new pen window starts with the Pencil. The pen's real
  eraser end works in the Pencil and in the Eraser. *(Amended by 12.2: with the Eraser the strip
  shows only Erase: Object | Segment.)*
- **Follow view** (`Link`, "Follow view"), a toggle at the end of the View card, `aria-pressed`, the
  active-tool look when on. Off by default. Tap on: this window takes the main window's centre and
  zoom at once; afterwards every pan, zoom, Fit page and Zoom button in either window moves the other
  (criterion 5). Tap off: both keep their views. Remembered in `pen_window.json`. The main window has
  no Follow control **(Proposal)**; the frame (10.5) shows it.

### 10.3 The Pen strip (challenge of the PO's colour, Max width, Smoothing)

- **Proposal: Layer, Max width, Smoothing; colour leaves the strip.** In Curvyo the colour is not the
  machine instruction (`0101`, customer 2026-11-10: "away with the colours"); a new stroke takes the
  operation of its layer or page (slice 1 criterion 13), so the layer decides what the laser or plotter
  does with the stroke. Without a layer control the pen window draws into whatever layer the last
  selection made active, which the maker cannot see on the tablet. Colour stays the current stroke
  style; it is changed in the main window's Style panel. (PO to decide; if colour stays, it is a
  fourth item: a 48px swatch button that opens the Style panel's colour picker as a popover below it.)
- **Look:** a pill as the Pencil bar (`--toolbar-bg`, panel shadow), 56px high, items 48px high,
  groups 25px apart with the 1px 20px divider, `role="toolbar"` "Pen options". Order: Layer, Max
  width, Smoothing, then the "No pen pressure" state of slice 1 (state label and a 48px "Pen probe..."
  button). Shown with the Pencil and the Eraser; with Node the Node bar's pen subset (below); with
  Select nothing.
- **Layer** ("Pen layer pick" row): a 48px button, 180px wide, the layer's name (ellipsis) and a
  chevron; a tap opens a list of the active page's layers, front-most first, 48px rows, the active
  one with the 3px accent bar of the Layers list, hidden and locked layers with their glyph and
  chooseable (drawing on them shows the Pen's notice). Choosing sets the pen window's active layer
  (session state, no step, no document change); a tap outside or Escape closes the list. A page
  without layers: the button reads "Page", dimmed. A selection made in either window moves it, as
  the active layer follows the selection today.
- **Max width and Smoothing:** the slice-1 value fields at 48px height, 150px wide, the same params,
  ranges and defaults (criterion 3); drag to change (8px slop for a pen), tap to type with a
  keyboard. Min, Curve and Simulate pressure keep the window's values and are not in the strip.
- **Node with the pen layout:** the Node bar rendered at 48px with Insert, Make corner, Make smooth,
  Make line, Make curve, Join, Split and the width edit toggle (about 440px); Delete is the rail's;
  Close path and Centre lines are not offered **(Proposal)**.

### 10.4 Canvas only

- The corner toggle (`Maximize2`, "Canvas only"; on: `Minimize2`, "Show tools", `aria-pressed`)
  stays in the **same place** in both states, so the pen goes back to where it pressed. On: rail and
  strip are not drawn, the canvas fills the window, the pen draws with the current tool; off: the
  layout comes back unchanged. Remembered in `pen_window.json` (criterion 4). Undo with the tools
  hidden: one tap on the toggle, then Undo (Ctrl+Z still works on a keyboard).

### 10.5 The pen window frame in the main window

- **Look (row "Pen window frame"):** four corner brackets, 2px `--pen-view-frame` (an alias of
  `--toolbar-icon`, ink: 9:1 on `--canvas-bg`, 5.6:1 on `--pasteboard-bg`), legs 16px, joined by a
  1px solid line in the same ink at 40 %, the white 1px `--selection-casing` on both, and a label tab
  "Pen window" (12px, `--toolbar-bg` pill, ink text) outside above the top-left bracket. Not dashed
  (selection is dashed), not accent (selection, preview), not filled and no shadow (a page),
  not a peer colour (presence). Screen-space, constant at every zoom.
- Overlay only: never in the document, export, hit tests, snapping or machine output; no hover, no
  cursor change; the parts outside the main canvas are clipped, nothing marks an off-screen frame
  **(Proposal)**. Updated in the frame the pen window's view message arrives (criterion 6); a
  minimised pen window keeps its last frame.
- **Toggle "Show pen view":** there is no View menu (`0051`), so it is a switch in the File tab's
  Pen display section, 8px under the **Show pen window** button (the Export options switch look),
  in the tree only while the pen window is open, on each time it opens **(Proposal; contradicts 2b
  criterion 6's "View-menu toggle")**.

## 11. Forward look: where later slices attach (not built)

The radial pop-up palette (later list) opens at the pen tip in the pen window only, from a barrel
button once bindings exist, and holds the Tools card's items plus Undo; it adds no rail card. The
shape builder's separate mode (slice 5, Frage 411 C) is a toggle in the Pen strip after Smoothing
("Shapes"), not a fifth rail tool, so the rail does not grow; the hold-still trigger needs no control,
only the conversion cue on the canvas. The handwriting box (slice 6) is a rail tool "Write" in the
Tools card that docks its box under the strip at the top, away from the resting hand. Each keeps the
48px target, the top-and-left rule and "nothing configurable".

# Slice 3: Stroke quality on the go

UX engineer, 2026-11-28. Criteria 1 to 34 of slice 3 in `specification.md` (3a Stabiliser, 3b Live
fit, 3c Continue and redraw, 3d Erase to the crossing), Frage 470 (open, default A). Checked against
`frontend/src/components/PencilBar.tsx`, `ToolbarSwitch.tsx`, `ui/toggle-group.tsx`,
`frontend/src/pen/{PenApp,PenRail,PenStrip}.tsx`, the rows "Pen target cue", "Pen cursors",
"Segment hover highlight", "Entered group" (`--context-dim`), "Live preview outline" and the slice 1
and 2 rows of `docs/design-system.md`. Design-system rows amended: "Pencil bar", "Pencil eraser",
"Pen strip"; added: "Pencil stabiliser rope", "Pencil edit target", "Redraw preview", "Segment erase
highlight", token `--pen-rope`. Own choices are **(Proposal)**. Measurements: main screen 96 px per
inch (1 px = 0.26 mm at 100 %); Kamvas 13 1920 x 1080 on 13.3 inch, about 166 ppi (1 px = 0.153 mm
of glass).

## 12. Slice 3

### 12.1 Pencil bar (main window)

Order, left to right **(Proposal)**, grouped by what the control acts on: the line's path, then its
width, then existing paths, then the eraser. The slice-1 groups keep their order; Stabiliser joins
Smoothing because both shape the line and are set together.

| # | Group | Control | Type (design system) | Default | Range, steps | Accessible name |
|---|---|---|---|---|---|---|
| 1 | Line | Smoothing (slice 1), then **Stabiliser**, 4px apart | value field as Smoothing (`TraceField`, label "Stabiliser" inside left, `px` inside right, 150px, no decimals) | 0 px | 0 to 100, arrows 1, Shift 10, Home 0, End 100 | "Pencil stabiliser" |
| 2 | Width | Simulate pressure (slice 1) | `ToggleButton` | off | | |
| 3 | Width | Min, Max (slice 1) | value fields | | | |
| 4 | Width | Curve (slice 1) | `ToggleGroup` text | | | |
| 5 | Paths | **Edit selected path** | `ToggleButton`, look "bar", `PenLine` (the spec's "check" is the toggle button of `0164`, which replaced the sliding switch) | on (Frage 470 A) | | "Edit selected path" |
| 6 | Eraser | **Erase**: a 16px Lucide `Eraser` glyph (`aria-hidden`, the group's visible name) then a two-item text `ToggleGroup` (bar items, 2 x 64px, 28px): **Object**, **Segment** | | Object | | `role="radiogroup"` "Erase" |
| 7 | (state) | "No pen pressure" + "Pen probe..." (slice 1) | | | | |

- **Stabiliser 0 shows "0 px"**, no "Off" word: Smoothing 0 shows "0 %" too, one rule for both.
- **Tooltips** (the component's required "what it does", no operating tip): Stabiliser "Stabiliser:
  the line trails the pen on a string of this length"; Edit selected path "Edit selected path: a
  stroke from its end continues it, a stroke from its line back to its line redraws that part";
  Object "Erase whole objects"; Segment "Erase up to the nearest crossings".
- **Never dimmed.** Erase stays operable for a mouse (it applies to the pen's eraser end only, which
  the app cannot know about before it is used); Stabiliser and Edit selected path work for a mouse.
- **A change applies from the next stroke** (3a edge case); the bar takes no pointer during a stroke.
- **Widths:** groups about 304 (Smoothing, Stabiliser), 185, 253, 181, 191, 173px with dividers; one
  row of about 1310px plus the state group. At 1440 x 1000 (row about 1000px) two rows; from about
  1920 wide one row.
- **800 x 600** (overlay row about 356px): wraps by whole groups, Smoothing and Stabiliser on row 1,
  then one group per row: up to six 36px rows (216px), the state group a seventh. If Curve and Erase
  fit one row at build, they share it. Accepted as the slice-1 wrap: the bar stays inside the overlay
  row and never runs under the panel. Measured at build in the browser build.

### 12.2 Pen strip and rail (pen window)

**Decision (Proposal): the strip shows per tool, no second fixed row, no flyouts.**

- **With the Pencil:** Layer | Max width | Smoothing, Stabiliser | Edit selected path | (state). The
  slice-2b items keep their places; Stabiliser at 48px, 150px, 4px after Smoothing; the switch row
  48px high (the whole label row is the target, about 175px). About 892px; the state group adds about
  255px.
- **With the Eraser:** only **Erase: Object | Segment**, a 48px text `ToggleGroup` (2 x 96px), the
  first item of the strip, so it sits 12px right of the rail and about 80px from the Eraser button.
  No Layer, Max width, Smoothing or Stabiliser: none of them acts on erasing. This amends 10.2's
  "the strip stays the Pencil's" (that was a strip of controls that did nothing under the Eraser).
- **The pen's eraser end in the Pencil** uses the window's Erase setting, set under the Eraser button.
  The Kamvas 13's pen has, as far as the lead knows, no eraser end (unconfirmed), so the Eraser button
  is this customer's route and the setting sits where it is used.
- **Why not a second row:** a fixed second 56px row takes 64px off the top of every stroke for
  settings that change rarely, and pushes Fit page down. **Why not a flyout** from the Pencil or
  Eraser button: the design system has no flyouts from a rail, a flyout is a two-tap hidden state
  and closes over the canvas where the pen goes next. **Why not next to the Eraser button:** the rail
  is one 56px column; a segment pair does not fit, and a rail item that is not a tool or a command
  breaks the rail's model.
- **Fit at 1366 x 768 (maximised):** the strip has 1366 - 80 (rail) - 80 (corner card) = 1206px;
  the Pencil strip with the state group (about 1147px) fits in one row. In the 1200 x 720 default
  window (1040px) the state group wraps onto a second strip row by whole groups, the slice-1 bar's
  wrap rule (the strip pill grows to 2 x 56px only while the state shows). At 1920 x 1080 one row.
  Nothing is clipped at any of the three.
- 48px targets throughout; the switch is toggled by a tap anywhere on its row; the segment items are
  48 x 96px. Touch presses do nothing (10.1).

### 12.3 Canvas: Stabiliser rope (3a criterion 7, row "Pencil stabiliser rope")

- During a stroke with L > 0: a **1px dashed line (3 on, 2 off) in `--pen-rope`** (`--toolbar-icon`
  at 70 %, new token) from the tip (where the blue preview ends) to the pen position, with the white
  1px `--selection-casing` on both sides over artwork. Screen-space, constant at every zoom.
- Told apart from the stroke by hue (the preview is `--preview-new` blue), weight (1px against
  1.5px) and pattern (dashed against solid). No dot at either end: the preview ends at the tip and
  the cursor is at the pen.
- Gone in the release frame (the catch-up stretch of criterion 3 is in the committed object and the
  last preview). Nothing on hover: the rope exists only while a stroke runs (no radius circle,
  **Proposal**: a calm canvas; the rope's lag is felt at once).
- **Threshold:** criterion 7 says the rope shows while tip and pen differ by more than 0.5 mm. At 800 %
  zoom that is 15px of gap with no rope, at 25 % a sub-pixel line. **Proposal:** 2 screen px instead
  (PO to amend the criterion).

### 12.4 Canvas: live fitted preview (3b)

- The row "Live preview outline" unchanged in look: the hollow 1.5px `--preview-new` outline with
  pressure or simulation, the 1.5px blue line without, white casing over artwork. Only its geometry
  changes: the fitted curve instead of the raw samples.
- The last 12 mm may still change (criterion 10); it is **not** drawn differently (**Proposal**: a
  second style for "unsettled" would flicker along the end of every stroke).
- **The preview shows the snapped ends** (WYSIWYG of 3b), so a lift never jumps: a continuing stroke
  is drawn from E from its first sample (14, 15); while a redraw is armed (12.5) its first and last
  points are drawn on the two cut points; while a continuing stroke would close (17) its end is drawn
  on F. When the redraw stops being armed, the start returns to the first contact point in the same
  frame (at most 8px). Criterion 9 needs this to hold for 14, 17 and 19 (see report).

### 12.5 Canvas: continue and redraw (3c, rows "Pencil edit target", "Redraw preview")

**Edit target (Proposal, changes the SPP of 13 to 21; question PEN-TARGET in the report).** The Pencil edits
only a selected plain path the maker selected **on purpose**: by the Select or Node tool (click,
marquee, Ctrl+A), the Layers list, a selection that arrives from the other window that was made on
purpose there, Undo or Redo, or a **Pencil tap** on it (below). The Pencil's own new stroke is
selected (slice 1 criterion 1, so Delete still removes it) but is **not** an edit target; a stroke
that continued or redrew the target leaves it the target.

- **Why.** With the spec as written the stroke just drawn is the target. 16px around an end is 4.2 mm
  at 100 % on the main screen and, on the Kamvas at Fit page of an A4 (zoom about 0.85), about 5 mm of
  document; 8px around the line is half that. Hatching at 2 to 5 mm (the common laser and plotter
  fill by hand) then joins the next line to the last one when it starts at the same side (continue
  from the first node, reversed) or at the other side (zigzag hatching, continue from the last node),
  and replaces it when the lines are closer than 8px (start and end on the line, criterion 19).
  Lettering does the same: the bar of a "t", the second stroke of an "n", the cross stroke of an "f" start
  where the last stroke ended. The result is a wrong path, found only after several strokes
  and fixed only by undoing them. A direction test (continue only when the stroke heads away from
  the end) would catch some hatching but not zigzags or redraws, and is not predictable; a smaller
  radius makes intended continues miss. The Illustrator Pencil has the same answer: "Edit selected
  paths" on, "Keep selected" off.
- **Pencil tap.** A contact that criterion 15 calls too short (under 2 samples or under 0.1 mm) on an
  object (the 8px rule of `0014`, topmost) selects it as a Select-tool click does; on empty canvas it
  clears the selection. Nothing is created and no step is written, as today. This is the pen-only
  route to choose a target (one tap instead of Select, tap, Pencil) and to start fresh. The tester
  checks on the recorded pen samples that a real tap stays under 0.1 mm; if Kamvas taps run longer,
  the 8px pen slop is the follow-up (a change to criterion 15, then a question).
- **Seen on the canvas.** A target that is an open path shows its two end nodes as the idle node
  glyph (14px, white fill, `--node-stroke` outline, the shape of the node's kind), always, while the
  Pencil is active and Edit selected path is on. A fresh stroke does not, so the maker sees which
  path the Pencil will edit before the pen lands. Every Pencil stroke is open, so a selected closed
  plain path is always a target picked on purpose; it shows only its selection box. No glyphs with
  Edit selected path off.
- **Continue ring:** with the pen (hovering or a mouse moving) within 16px of an end node of the
  target, the row "Pen target cue" ring: the 18px `--accent-hover` ring around the glyph. During a
  continuing stroke the ring stays on E and the preview starts at E (12.4). While the pen is within
  16px of the other end F and the close of criterion 17 would happen, F gets the ring too; the lift
  closes. The cursor stays the crosshair (**Proposal**: under a pen nib on the glass a cursor variant
  is not seen; the ring and the snapped preview are the cue).
- **Redraw, shown progressively:** the replaced stretch is shown exactly while a lift now would redraw
  (criterion 22): the stroke started within 8px of the target's line, the pen is now within 8px of
  it, and the two points are 8px or more apart along it. Then the stretch between the two cut points
  is drawn at 35 % strength (`--context-dim`, as artwork outside an entered group; drawn as a band in
  the document background colour at 65 % over the stretch, the object's stroke width plus 2px, butt
  caps), the two cut points as 10px hollow Corner squares (white fill, `--preview-new` ring; they
  become Corner nodes, criterion 19), and the blue preview runs from cut point to cut point. On a
  closed target the shorter arc is dimmed and the dimming moves to the other arc as the pen passes
  halfway. When the pen leaves the line the dimming and squares go in that frame and the preview
  becomes a new path's. Not shown only at the end: the maker must see before lifting whether the
  stroke will replace or add.
- **Drawing across the target** (start and end off its line) is always a new path (criterion 21);
  starting on the line and ending elsewhere too. **A new stroke at the target's end:** tap empty
  canvas first (clears the selection), or turn Edit selected path off.
- **Draw order:** artwork, redraw veil, blue preview, rope, cut squares, end glyphs, rings, chips.
- **Results:** no notice after a continue or redraw (out of scope); the History tab names "Continue
  stroke" and "Redraw stroke"; P stays selected and the target.

### 12.6 Canvas: Segment eraser (3d, row "Segment erase highlight")

- **Cursor:** the slice-1 eraser cursor (16px circle, white halo) with a 12px Lucide `Scissors` glyph
  at its lower right instead of `Eraser`, so the mode is told at the nib, also in Canvas only where
  the strip is hidden. The same cursor for the eraser end and the Eraser button's tip.
- **Hover:** the piece that would go is a **4px band in `--hover-box`** (accent 65 % with its 65 %
  casing) along the piece's line, the Node tool's segment band shape: constant screen width, butt
  caps at the cut points (so the band ends exactly where the cut falls), round caps at a path end. No
  hover box around the object. When the piece is a whole closed object or a filled shape's outline,
  the fill that goes with it (pieces have Fill None, criterion 28) is drawn at 35 % strength, so a
  filled rectangle does not lose its fill by surprise **(Proposal)**.
- **Contact:** every touched piece keeps its band; the set grows; no trail (as Object mode). Escape
  drops the bands and erases nothing. **Lift:** one step "Erase".
- **Objects Segment cannot cut** (group, compound path, text, picture, clone, generated object): no
  band, no hover box (the highlight is always the truth about what goes); after a lift that touched
  one, the canvas notice (status, the slot's default time): "Segment erase works on paths and shapes.
  Use Object to erase other things." once per window and app run.
- **Object mode** keeps the slice-1 cursor and hover box unchanged (criterion 25).

### 12.7 Shared project and other notices

- Shared project (criterion 24): continue, close and redraw on a uniform target work silently; a
  target that already carries a width profile is not a target: no end glyphs, no ring, no dimming,
  the stroke is new, and a pressure stroke shows the existing once-per-session notice of 2a criterion
  23. No new notice text.
- Segment erase in a shared project: unchanged (pieces of a uniform path are uniform).
- No other new message: Escape, a too-short stroke and an erase that touches nothing say nothing.

### 12.8 Accessibility and keyboard (main window)

- Tab order in the Pencil bar: Smoothing, Stabiliser, Simulate pressure, Min, Max, Curve, Edit
  selected path (Space toggles), Erase (one stop; Left and Right choose, Home and End, no wrap; the
  choice is a commit), Pen probe... A mouse press hands focus back to the canvas, a key press keeps
  it (slice 1). Stabiliser takes the value-field keys (arrows, Shift 10x, Home, End, Enter, F2 or a
  digit to type, Escape restores).
- **No new shortcut** (**Proposal**: these are set once per session; a key can come with the shortcut
  review). Drawing stays pointer-only.
- Names and states are on the controls: `role="switch"` with `aria-checked`, `role="radiogroup"`
  "Erase" with `aria-checked` items, the field's `aria-valuenow` and unit. The canvas cues (rope,
  rings, end glyphs, veil, bands) are pointer feedback only and carry no state a keyboard user needs;
  the History tab names the step after each lift.
- Contrast: the end glyphs carry the ring's contrast as in "Pen target cue"; the rope 4.1:1 on
  `--canvas-bg`, 2.6:1 on `--pasteboard-bg` with the white casing (informational, the preview carries
  the line); the bands as `--hover-box`; the veil as `--context-dim` (about 2.4:1 black on canvas,
  visible and receding).
- Pen window: the same names; the strip is a `role="toolbar"` "Pen options" as in 2b.

# Slices 4 and 5: Brushes, Shape builder

UX engineer, 2026-11-29. Slice 4 criteria 1 to 30 (4a Calligraphy and Marker, 4b Blob, 4c Width
presets) and slice 5 criteria 1 to 34 (5a Recognition, 5b Triggers, 5c Scribble delete) of
`specification.md`. Checked against `frontend/src/components/PencilBar.tsx`,
`frontend/src/pen/{PenApp,PenRail,PenStrip,PenLayerPick,penLayout}.tsx`, `ui/toggle-group.tsx`,
`ui/toggle-button.tsx`, `lib/widthPresets.ts`, `lib/barLayout.ts`, `specs/0164-ui-consistency`
(Frage 457 A: bars wrap, no "More" menu; Frage 460 B: a bar shows only what applies) and the
design-system rules "Bar overflow: expandable second row, never a dropdown icon" (customer
2026-10-24) and "Hidden, not disabled". Design-system rows amended: "Pencil bar", "Pen strip",
"Pen rail", "Live preview outline"; added: "Pencil brush controls", "Outline brush preview",
"Calligraphy nib marker", "Blob merge highlight", "Hold dwell ring", "Shape snap preview",
"Shape mode cursor", "Scribble delete highlight", token `--preview-fill`. Own choices are
**(Proposal)**. Widths are estimates from the built controls; the build measures them in the
browser build at 1920, 1366 and 800 px and the PR lists the measured row counts.

## 13. Slice 4: Brushes, and the structure of the Pencil's options

### 13.1 Structure: Brush first, only what the brush uses, rare values on row 2

The Pencil now has 16 controls; a flat bar is 9 rows at 800 x 600 and does not fit the pen strip
at 1366. **Decision (Proposal):**

1. **Brush first.** The Brush choice (Round | Calligraphy | Marker) is the first group of the
   Pencil bar and the second of the pen strip (after Layer, which keeps its 2b place).
2. **Only what the brush uses is shown** (the design-system rule "Hidden, not disabled", as the
   Select bar of `0164` Frage 460 B). Brush sits left of everything it governs, so a change never
   moves a control under the pointer; the bar only gets shorter or longer to the right. A hidden
   control keeps its value and returns with its brush.
3. **Rarely changed values on row 2**, the house expander of "Bar overflow" (a `ChevronsDown` /
   `ChevronsUp` button at the end of row 1, the same pill, closed by default, the changed-value dot).
   **Not a "More" popover:** the customer ruled out overflow menus and popovers for bars twice
   (2026-10-24, and `0164` Frage 457 A). The rule for both windows: **row 1 holds what you draw
   with** (brush, its shape values, size, what the stroke does to existing paths, Shape mode);
   **row 2 holds how the hand is read** (Smoothing, Stabiliser, Simulate pressure, Min, Curve) and,
   in the main window, Erase.
4. **Within a brush, the slice-1 rule stays:** a control that the current Profile or the missing
   pressure makes ineffective is dimmed, not hidden (13.3), so turning Simulate pressure on or
   choosing a Profile never changes the bar's width.

Contents per brush (left to right; `|` separates groups, `,` items of one group, 4px apart):

| Where | Round | Calligraphy | Marker |
|---|---|---|---|
| Main bar, row 1 | Brush \| Profile \| Max \| Edit selected path \| Shape mode, Hold \| (state) \| expander | Brush \| Nib angle, Max \| Blob \| (state) \| expander | Brush \| Max \| Blob \| (state) \| expander |
| Main bar, row 2 | Smoothing, Stabiliser \| Simulate pressure \| Min, Curve \| Erase | the same | the same |
| Pen strip, Pencil, row 1 | Layer \| Brush \| Profile \| Max \| Edit selected path \| (state) \| expander | Layer \| Brush \| Nib angle, Max \| Blob \| (state) \| expander | Layer \| Brush \| Max \| Blob \| (state) \| expander |
| Pen strip, Shapes tool (14.1), row 1 | Layer \| Hold \| Profile \| Max \| Edit selected path \| (state) \| expander | | |
| Pen strip, row 2 | Smoothing, Stabiliser \| Simulate pressure \| Min, Curve | the same | the same |

- The expander is the last item of row 1, 4px after the last control of the last group (no divider
  before it), so it never wraps onto a line of its own. Names "More pencil options" / "Fewer pencil
  options"; the pen strip's "More pen options" / "Fewer pen options".
- **Pill width (Proposal, a deviation from "Bar overflow"):** row 2 of the Pencil bar and of the pen
  strip may be as wide as the overlay row allows, and the pill is as wide as its wider row. Row 1
  changes width with the brush and row 2 does not; with "never wider than row 1" the same row 2
  would wrap differently per brush (three lines with Marker at 1366).
- The pen strip's Eraser strip (Erase Object | Segment), the Node strip and Select (none) are
  unchanged (12.2). The pen strip's row 2 open state is **not stored** (Frage 413 A: nothing is
  stored about the Pen layout): closed whenever the pen window opens, kept while it is open and
  across tools. The main bar's is the per-user preference `curvyo.pencil-bar-row2` of the rule.
- Row 2 stays open until its button is pressed again (the rule); it covers 36px (main) or 56px
  (pen) more of the canvas top while open, and no control of row 1 moves.
- This amends 12.1 (order and rows of the Pencil bar), 12.2 (pen strip row 1) and 11 (the Shape
  toggle in the strip after Smoothing).

**Widths (Proposal; main bar items 28px, pen items 48px; 25px between groups, 8px pill padding in
the main bar, 4px in the strip):**

| Control | Main bar | Pen strip |
|---|---|---|
| Brush, 3 text items | Round 60, Calligraphy 92, Marker 64: 216 | 72, 112, 80: 264 |
| Profile, 5 icon items | 5 x 32: 160 | 5 x 48: 240 |
| Nib angle, Max, Min, Hold (value fields) | 112 each (Angle, Hold), Max 112, Min 112 | Angle 130, Hold 130, Max 150, Min 150 |
| Smoothing, Stabiliser | 150 + 4 + 150: 304 | the same at 48px: 304 |
| Edit selected path | 166 | 175 |
| Shape mode / Blob (toggle buttons) | 120 / 80 | rail / 110 |
| Simulate pressure; Curve | 160; 3 x 52: 156 | 175; 3 x 72: 216 |
| Erase (glyph and 2 text items) | 148 | (Eraser strip) |
| Expander | 28 | 48 |
| Layer | | 180 |

| Row (state group not shown) | Width | 1920 (main row about 1480, strip 1760) | 1366 (main about 926, strip 1206) | 800 x 600 (main 340 inside) |
|---|---|---|---|---|
| Main row 1, Round | about 1040px | 1 line | 2 lines (Shape group and expander wrap) | 4 lines (Brush; Profile, Max; Edit selected path; Shape mode, Hold, expander) |
| Main row 1, Calligraphy | about 620px | 1 | 1 | 3 (Brush; Nib angle, Max; Blob, expander) |
| Main row 1, Marker | about 505px | 1 | 1 | 2 (Brush; Max, Blob, expander) |
| Main row 2 (open) | about 975px | 1 | 2 (Erase wraps) | 4 (Smoothing, Stabiliser; Simulate pressure; Min, Curve; Erase) |
| Pen row 1, Round | about 1170px | 1 | 1 (about 35px spare) | |
| Pen row 1, Calligraphy / Marker / Shapes | 975 / 840 / 1035px | 1 | 1 | |
| Pen row 2 (open) | about 910px | 1 | 1 | |

- **800 x 600, main bar:** closed Round is 4 lines (144px), down from slice 3's 6 plus the state
  line; open Round is 8 lines (288px), the state group a ninth. Accepted as the slice-1 and slice-3
  wrap: the bar stays inside the overlay row and never runs under the panel.
- **Pen strip at 1366 x 768 maximised:** every brush and the Shapes tool fit row 1 in one line, row 2
  in one line; nothing clipped. The "No pen pressure" state group (about 255px) wraps onto a second
  line as built (12.2). If the Round row measures wider than 1206px at build, Edit selected path
  becomes the 48px icon-only toggle (its name and tooltip unchanged, -127px). In the 1200 x 720
  default window (1040px) the Round row wraps Edit selected path and the expander onto a second line.
- **Everything is reachable with a pen alone:** row 1 by one tap, row 2 by two (the expander, then
  the control); Min, Curve and Simulate pressure, which the 2b strip left out, are now reachable in
  the pen window too.

### 13.2 The new controls

| Control | Type (design system) | Default | Range, steps | Accessible name | Tooltip |
|---|---|---|---|---|---|
| **Brush** | text `ToggleGroup`, bar items | Round | Round, Calligraphy, Marker | radiogroup "Brush" | Round "Round: a line with a width profile; a plotter draws its centre line"; Calligraphy "Calligraphy: a filled shape drawn with a flat nib; a plotter draws its outline"; Marker "Marker: a filled shape with round ends; a plotter draws its outline" (criterion 12) |
| **Profile** | icon `ToggleGroup`, bar items, 16px glyphs (20px in the pen strip) | Pressure | Pressure, Uniform, Taper start, Taper end, Taper both | radiogroup "Width profile", items by their names | Pressure "Pressure: the pen's pressure sets the width"; the other four the Style panel's (`lib/widthPresets.ts`: "Uniform: the stroke width everywhere", "Taper start: thin at the start", ...) |
| **Nib angle** | value field (`TraceField`), label "Angle" inside left, `°` inside right, no decimals | 45 | 0 to 179, arrows 1, Shift 15, Home 0, End 179, no wrap | "Nib angle" | "Nib angle: 0° is horizontal, counted counter-clockwise" |
| **Blob** | `ToggleButton`, bar look, Lucide `Blend` | off | | "Blob" | "Blob: a stroke that overlaps shapes of the same fill on this layer merges with them" |

- **Glyphs.** Profile reuses the four Style-panel band glyphs (`WIDTH_PRESET_GLYPHS`) so the draw-time
  choice and the panel's buttons read as one family; **Pressure** is a fifth glyph of the same
  family: a band with two swells (thick, thin, thick), drawn in the same 24px box. The five are
  checked side by side at 1x on the glyph sheet. `Blend` (two overlapping circles) is used nowhere
  else. Brush stays text: three names a maker reads at once beat three invented nib glyphs, and the
  bar's other choices (Curve, Erase) are text too.
- **Max** keeps its label; for Calligraphy and Marker it is the nib length or marker width at full
  pressure (criterion 1), with the tooltip "Max: the width at full pressure". **Min** likewise.
- A change applies from the next stroke (edge case); the bar takes no pointer during a stroke.
- Blob's value is kept while Round hides it and returns with Calligraphy or Marker (criterion 15).

### 13.3 Hidden and dimmed

| Control | Round, Pressure | Round, Uniform | Round, Taper | Calligraphy, Marker |
|---|---|---|---|---|
| Profile, Edit selected path, Shape mode, Hold | shown | shown | shown | **hidden** |
| Nib angle | hidden | hidden | hidden | Calligraphy only |
| Blob | hidden | hidden | hidden | shown |
| Max | dimmed while no pressure (slice 1 rule) | shown: Uniform draws at Max (lead, 2026-11-29, slice 4 criterion 24) | shown | shown (W = Max without pressure, criterion 4) |
| Min, Curve | dimmed while no pressure (slice 1) | dimmed | dimmed, reason "Needs the Pressure profile." | dimmed while no pressure (slice 1) |
| Simulate pressure | shown | dimmed | dimmed, reason "Needs the Pressure profile." | shown |
| Smoothing, Stabiliser, Erase | shown | shown | shown | shown |

- Dimmed is the slice-1 look: 40 %, `aria-disabled`, focusable, no edit, the reason as the tooltip's
  line and `aria-description`. The first matching reason wins.
- **This replaces "dimmed" in criteria 11, 15, 23 of slice 4 and 15 of slice 5 by "not shown"**
  (Proposal; PO to amend). Why: a dimmed control explains nothing a maker needs (Calligraphy has no
  profile to choose) and costs a third of the bar; the dim rule stays for controls that the same
  brush can use after one more change. The tooltip "Blob needs Calligraphy or Marker." of criterion
  15 is not needed.

### 13.4 Canvas: live outline, nib marker, Blob

- **Live outline of Calligraphy and Marker (criterion 9, row "Outline brush preview"):** the row
  "Live preview outline" (1.5px `--preview-new`, white casing over artwork) on the outline of what
  has been drawn so far, **plus a fill of `--preview-fill`** (`--preview-new` at 20 %, new token)
  inside it (Proposal; criterion 9 says hollow). Why: the result of an outline brush is a fill, and a
  hollow sweep of a written word is a tangle of double lines that hides the letterform; the tint
  also tells at a glance that this stroke becomes a filled shape and a Round one (hollow, as built)
  a line. The tint is blue, not the stroke colour (blue new, black old). Compound holes are not
  tinted. On lift the object replaces it in the same frame.
- **Round with a Profile preset:** the built hollow outline, with the taper of the stroke so far
  (Taper end and Taper both move their thin end along as the stroke grows; the lift matches the
  last preview).
- **Nib marker (row "Calligraphy nib marker"):** with Calligraphy, while the pointer (mouse or a
  hovering pen) is over the canvas and no stroke runs, a hollow rectangle at the pointer, centred
  on the hotspot, W = Max long and 0.15 W (at least 2px) thick, at the nib angle, at its true size
  on screen; shorter than 16px on screen, it is drawn as a 16px line at the angle (the angle stays
  readable at any zoom). 1px `--toolbar-icon` with the white casing, under the crosshair. Hidden
  during a stroke (the preview's flat ends show the nib) and over chrome. Marker and Round: no
  marker, the crosshair only.
- **Blob (row "Blob merge highlight"):** nothing before the stroke (the stroke decides what merges).
  During an outline stroke with Blob on, each candidate of criterion 16 that the outline drawn so far
  overlaps gets the 1.5px `--preview-new` outline with casing on its own outline (no tint): it
  becomes part of the new shape. The set grows as the stroke runs; Escape drops it. The test runs
  per batch with the bounding-box prefilter of criterion 22; if it cannot keep criterion 9's budget
  the highlight is dropped, never approximated (the highlight is always the truth). On lift the
  merged shape replaces all of them; no notice.
- Draw order: artwork, Blob highlights, live outline (tint, then line), nib marker, cursor.

### 13.5 Notices

- Taper preset in a shared project: the spec's "Width profiles are not available in a shared
  project yet." once per session (criterion 26), the status look. No other new notice: no notice
  after a merge, a brush change or an outline stroke (customer rule: no success notices).

### 13.6 Accessibility and keyboard (main window)

- Tab order, row 1: Brush (one stop; Left and Right choose, Home and End, no wrap; the choice is a
  commit), Profile (one stop, the same keys), Nib angle, Max, Edit selected path, Blob, Shape mode,
  Hold, Pen probe..., the expander; row 2 when open: Smoothing, Stabiliser, Simulate pressure, Min,
  Curve, Erase. Hidden controls are not in the DOM or the Tab order. A mouse press hands focus
  back to the canvas, a key press keeps it (slice 1).
- The expander: `aria-expanded`, `aria-controls`, Enter and Space keep focus on it; the changed dot
  names the changed row-2 controls in its description and tooltip line ("Changed: Stabiliser,
  Curve"). Row 2 defaults: Smoothing 40 %, Stabiliser 0 px, Simulate pressure off, Min 0.2 mm,
  Curve Linear, Erase Object.
- **No new shortcut** (Proposal, as 12.8). The canvas cues are pointer feedback and carry no state
  a keyboard user needs; History names "Calligraphy stroke" and "Marker stroke".
- Contrast: the tint is informational (the 1.5px outline carries the shape, 4.6:1 on
  `--canvas-bg`); the nib marker's ink 9:1 with the casing on any artwork.
- Pen window: the same names; Brush and Profile items are 48px targets; `pointerType === "touch"`
  presses do nothing (10.1).

## 14. Slice 5: Shape builder

### 14.1 Where Shape mode and Hold sit

- **Main window:** a group "Shape" on row 1 after Edit selected path (Round only): **Shape mode**
  (`ToggleButton`, bar look, Lucide `Shapes`, off, name "Shape mode", tooltip "Shape mode: a stroke
  that looks like a line or a shape becomes one; a scribble over objects deletes them") and **Hold**
  4px after it (value field, label "Hold" inside left, `s` inside right, one decimal, 0 to 2, default
  0.5, arrows 0.1, Shift 0.5, Home 0, End 2, 0 shows "0.0 s"; name "Hold time"; tooltip "Hold: keep
  the pen still this long at the end of a stroke to turn it into a shape; 0 turns it off"). Hold
  stands with Shape mode because both are about shapes, though Hold also works with Shape mode off.
  The rail is full (row "Tool rail architecture"), so the main window has no Shape tool.
- **Pen window: a rail tool "Shapes", not a strip switch (Proposal; amends 2b criterion 1 and UX 11).**
  The Tools card becomes Pencil, Eraser, **Shapes**, Select, Node (Lucide `Shapes`, name "Shapes",
  tooltip as Shape mode's). Shapes is the Pencil with Shape mode on and the Round brush, whatever
  the Pencil's Brush is (the Pencil's Brush is kept and returns with the Pencil); a second tap on
  the pressed Shapes returns to the Pencil (the Eraser's rule); a new pen window starts with the
  Pencil. Its strip (13.1): Layer, **Hold**, Profile, Max, Edit selected path, expander; row 2 as the
  Pencil's. Hold lives in this strip only (one value per window, used by the Pencil too). Why a rail
  tool is better for a pen:
  1. **A mode that deletes needs to be a tool state.** With Shape mode a zigzag deletes objects
     (5c); the rail's active-tool look at the left edge, where the maker looks for "what does my
     pen do", says so; a pressed toggle somewhere in the strip is easy to forget, and in Canvas only
     only the cursor badge (14.2) remains, as for the Eraser.
  2. **The Eraser precedent:** the pen window already turns a Pencil mode the hand alternates with
     into a rail tool 48 to 96px from the Pencil. Pencil, Shapes and Eraser then alternate with
     one tap each, in one column.
  3. **The strip fits.** Without the switch and Hold, the Pencil's row 1 fits 1366 in one line.
  Cost: the Tools card grows by 48px, the rail to 12 + 248 + 8 + 152 + 8 + 248 + 12 = **688px**
  (fits the about 730px of a 1366 x 768 window and 1080); the View card moves to the second column
  below 688px instead of 640px (amends 2b criterion 8, `ONE_COLUMN_HEIGHT`). Select and Node move
  48px down; the layout is not yet tried on the tablet, so no habit is broken. Main and pen window
  differ here as they do for the Eraser (no Eraser button in the main window).

### 14.2 Shape mode on the canvas (row "Shape mode cursor")

- **Cursor:** with Shape mode on (main) or the Shapes tool (pen), the Pencil's crosshair becomes a
  24px crosshair image (1px black with the white halo of the Pen cursors, hotspot at the centre)
  with a 12px Lucide `Shapes` badge at its lower right, the badge rule of the eraser cursors (12.6);
  `crosshair` where cursor images are ignored. So the mode is seen at the nib, also in Canvas only.
- The stroke previews as any Round stroke (criterion 20: no shape preview without a hold); at the
  lift the shape replaces it in the same frame. No notice, no flash.

### 14.3 Hold: the dwell ring and the shape preview (rows "Hold dwell ring", "Shape snap preview")

- **Dwell ring.** When the tip has been still (within r, criterion 18's "held") for 150ms and the
  recogniser, run once when the stillness began, is sure: a ring centred on the held tip, 40px across
  (about 6 mm on the Kamvas, so it shows around the nib, not under it), a 3px track in
  `--toolbar-icon` at 25 % and a 3px arc in `--preview-new` that fills clockwise from 12 o'clock over
  the rest of the Hold time, so it is full exactly when the preview appears; white casing 1px inside
  and outside. Screen-space. Not sure: no ring, nothing changes (criterion 16). Hold 0.3 s or
  less: no ring, the preview appears directly. Hatching and lettering pause briefly at corners;
  the 150ms grace keeps them from flashing rings.
- **Shape preview.** When the Hold time is reached: the ring goes; the fitted shape is drawn as the
  row "Live preview outline" (1.5px `--preview-new`, hollow, casing); the raw stroke's preview stays
  where it is at **35 % strength** (it is what goes). No label naming the kind (the outline shows it;
  no chatter). The preview ends where the tip is (criterion 19).
- **Lift** commits the shape (two steps, criterion 1); the preview is replaced by the shape in that
  frame. **Moving away** removes the preview in the frame the tip leaves, the raw preview returns to
  full strength and the stroke carries on; a later hold can show a new ring and preview.
  **Escape** removes everything and writes nothing.
- **Cancel radius (question PEN-HOLD-SLIP for the PO):** criterion 17 cancels at r = 4 px. A pen
  lifted off glass often slips 2 to 6px in its last samples, so a held shape would be lost at the
  lift. **Proposal:** once the preview shows, it is cancelled only beyond 2r = 8px (hysteresis); the
  start of a hold stays at r.
- In Shape mode a hold shows the ring and the preview as well (criterion 20).

### 14.4 Scribble delete (row "Scribble delete highlight")

- **While a scribble qualifies and hits 1 to 20 objects** (criteria 25, 26, 28): each hit object
  shows the `--hover-box` (the look of the Eraser's "this goes", row "Pencil eraser"; a group as one
  box), and the stroke's own preview drops to 35 % strength (it will not be written). When the
  stroke stops qualifying, both return in that frame.
- **Above 20 hits:** the boxes go (nothing will be deleted; the highlight is always the truth), the
  stroke stays at 35 % (it will not be written either, criterion 27), and at the lift the refusal
  notice (the refusal look, `role="alert"`, 8s) says **"The scribble touches 25 objects, more than
  20. Nothing was changed."** (Proposal: the house rule ends refusals with "Nothing was changed.";
  the spec has "Nothing was deleted.").
- The lift deletes in one step "Scribble delete"; no notice after a successful delete (no success
  notices). A scribble that hits nothing is an ordinary stroke and looks like one throughout.
- Draw order: artwork, hover boxes, the 35 % stroke preview, cursor.

### 14.5 Notices

- Only the cap refusal of 14.4. No notice when a stroke is not recognised, converts, is held, or
  when a hold is cancelled (criterion 6: "with no notice"). Notices in the pen window use its own
  slot at the bottom centre.

### 14.6 Accessibility and keyboard (main window)

- Shape mode: Space toggles, `aria-pressed`; Hold takes the value-field keys (arrows, Shift, Home,
  End, Enter, F2 or a digit to type, Escape restores). Tab order in 13.6.
- **No new shortcut** for Shape mode (Proposal; it can come with the shortcut review). In the pen
  window Shapes has no key (as the Eraser).
- The ring, the previews and the highlights are pointer feedback; History names "Convert to shape"
  and "Scribble delete" after the lift, and the cap refusal is announced (`role="alert"`).
- Contrast: the arc `--preview-new` 4.6:1 on `--canvas-bg` with the casing; the hover boxes as
  `--hover-box`; the 35 % stroke reads as receding, the full-strength shape outline carries the
  state.

# Slice 6: Handwriting to text (experiment)

UX engineer, 2026-11-29. Slice 6 criteria 1 to 21 (6a Writing and converting, 6b Privacy, quality
and the drop rule) of `specification.md`, written for Frage 484 at default B. Checked against
`frontend/src/components/TextBar.tsx` (row 1: Font, Size, Alignment, Style, On path, expander; row 2:
Writing mode, Glyph orientation, Glyphs), `frontend/src/pen/penLayout.ts` (`TOOLS`,
`ONE_COLUMN_HEIGHT`), the Recognise rows of `0088`, `vectrace::ocr` (`read_crop_text` returns a line
only above a mean character confidence of 0.6; per-character confidences exist but are not shown, see
15.7) and sections 10, 13 and 14 here. Design-system rows added: "Handwriting mode", "Handwriting
tool (pen)", "Handwriting ink", "Handwriting line guide", "Handwriting pause ring", "Handwriting
notices", token `--handwriting-ink`; amended: "Text bar", "Pen rail", "Pen strip", keyboard table.
Own choices are **(Proposal)**. This amends section 11 (the "handwriting box" docked under the strip
is gone: the maker writes on the canvas where the text shall stand).

## 15. Slice 6: Handwriting

### 15.1 Where the mode lives

- **Name in both windows: "Handwriting"**, not "Write": the Text bar's row 2 already has a "Writing
  mode" group (horizontal / vertical), and "Write" next to it reads as the same thing. The History
  step is "Handwriting to text" (criterion 16), so the word the maker sees is the same everywhere.
  Glyph Lucide `Signature` (a squiggle on a line), used nowhere else.
- **Main window: a mode of the Text tool (Proposal).** A text `ToggleGroup` of bar items as the
  first group of the Text bar, radiogroup "Text mode": **Type** (default, today's tool) and
  **Handwriting**. Why the Text tool and not the Pencil bar or a rail tool:
  1. The result is a text object in "the face and style the Text tool would create now" (criterion
     8); the Text bar's Font and Style are exactly those values, so the maker sets the font before
     writing in the bar that holds it. In the Pencil bar every Pencil control would be dead in this
     mode (criterion 2 switches off brush, profile, continue, Shape mode).
  2. The main rail is full (row "Tool rail architecture", "Tool rail budget with Text"); a further
     tool is a customer decision.
  3. `T` reaches it, and "I want text" is the maker's intention whichever way the text is made.
- **Pen window: a rail tool "Handwriting" (Proposal)**, the Shapes precedent of 14.1 (a mode that
  makes strokes disappear is a tool state, seen at the left edge where the maker looks for "what does
  my pen do"; the pen window has no Text tool and no keyboard, so this is its only way to make text).
  Tools card: **Pencil, Eraser, Shapes, Handwriting, Select, Node** (the creation tools together; Select
  and Node move 48px down; the layout is not yet tried on the tablet). A second tap on the pressed
  Handwriting returns to the Pencil (the Eraser's rule); a new pen window starts with the Pencil.
- **Rail height with Handwriting:** Tools 6 x 48 + 8 = 296px; one column needs 12 + 296 + 8 + 152
  + 8 + 248 + 12 = **736px** (was 688). **1920 x 1080** (the Kamvas 13, about 1040px inside the title
  bar): one column, about 300px spare, nothing clipped. **1366 x 768** (about 730px inside the title
  bar): 6px short, so the View card moves to the second column (the built fallback of 10.1, now below
  736px: `ONE_COLUMN_HEIGHT` 688 to 736); nothing is clipped, but the strip starts 64px further right
  (about 1142px left for it), so the Pencil's Round row 1 (about 1170px) wraps Edit selected path and
  the expander onto a second strip line there, as it already does in the 1200 x 720 default window
  (13.1). Accepted: the target device is 1080 high.
- **In and out with a pen alone:** in by one tap on the rail tool; out by a tap on any other tool or a
  second tap on Handwriting. Main window: in by `T` or the Text tool, then Handwriting in the bar; out
  by Type, another tool, or Escape's cascade (15.3). The mode is per window, session only, kept while
  the window lives (the Text tool reopens in its last mode), never stored (criterion 16).
- **Cursor (row "Handwriting mode"):** the Pencil crosshair with a 12px `Signature` badge at the
  lower right, the "Shape mode cursor" rule; `crosshair` where images are ignored. No hover box over
  texts or paths (the mode draws; a Pencil tap still selects, criterion 2).

### 15.2 The bar and the strip

| Where | Content (left to right, `\|` between groups) |
|---|---|
| Main Text bar, Handwriting, no text in edit mode | Text mode \| Font \| Alignment \| Style \| Pause, Convert \| "Experimental" |
| Main Text bar, a text in edit mode | Text mode (Handwriting pressed) \| today's Text bar for that text (Font, Size, Alignment, Style, On path, expander) |
| Main Text bar, Type | Text mode \| today's Text bar, unchanged |
| Pen strip, Handwriting tool | Layer \| Pause \| Convert \| "Experimental" (no row 2, no expander) |

- **Hidden in Handwriting mode** ("Hidden, not disabled"): **Size** (the size follows the writing,
  criterion 9; the line guide shows it, 15.4), **On path** (handwriting is read as straight lines),
  the **expander and row 2** (Writing mode, Glyph orientation, Glyphs; **Proposal: the result is
  horizontal text even when the Text tool's writing mode is vertical**, PO to confirm, 15.8). Font,
  Alignment and Style stay: the result takes them. Max width is not shown: the ink uses the Pencil's
  Max (criterion 2); it matters only for strokes that stay as drawn.
- **Pause:** value field (`TraceField`), label "Pause" inside left, `s` inside right, one decimal,
  0 to 5, steps 0.5 (arrows 0.5, Home 0, End 5), default 1.5; 0 shows "Off"; 112px main, 130px pen
  (48px). Name "Handwriting pause"; tooltip "Pause: convert this long after the pen lifts; Off
  converts only on Convert". Per window, session only (criterion 1).
- **Convert:** the blue finish button of Trace and Recognise ("Convert", 72 x 28px main, 104 x 48px
  pen), 4px after Pause. Name "Convert handwriting"; tooltip "Convert (Enter)" in the main window,
  "Convert" in the pen window. **Dimmed while no ink waits** (40 %, `aria-disabled`, focusable,
  tooltip reason line "Nothing written yet."), a recorded exception of "Hidden, not disabled": the
  pen learns it by place, and a button that appears under a hovering pen at the first lift is worse
  than a dimmed one; a tap on it does nothing and shows no notice (criterion 3). During a job it
  stays enabled for new ink only.
- **"Experimental":** a state label, not a control: 12px `--toolbar-icon` muted, the last item of
  the row, not a Tab stop, `aria-hidden` (its words are in the mode's `aria-description`). It names
  the state of the feature (the customer may drop it, criterion 21), so the label rule allows it;
  no "beta" badge, no colour, no dismiss. The Handwriting item's and the rail tool's tooltip read
  "Handwriting (experimental): write with the pen; after a pause or Convert the writing becomes
  text".
- **Widths:** main row about 144 (Type 48, Handwriting 96) + 28 (Font) + 124 + 196 + 188 (Pause,
  Convert) + 84 (label) + 4 x 25 + 16 = about 880px: one line at 1366 (overlay row about 926px), 4
  lines at 800 x 600 by whole groups (Text mode, Font; Alignment; Style; Pause, Convert, label).
  Pen strip about 180 + 130 + 104 + 90 + 3 x 25 + 8 = about 590px: one line at every size.

### 15.3 Writing: ink, lines, Escape

- **Ink look (row "Handwriting ink", token `--handwriting-ink`):** every stroke of the window's ink
  set is drawn over its own path in `--handwriting-ink` (an alias of `--preview-new`, 4.6:1 on
  `--canvas-bg`), at its true uniform width, no width profile, no casing. The live preview while a
  handwriting stroke runs is the same look (true width, ink colour), not the 1.5px preview line, so
  the lift changes nothing on screen. So "ink to be read" is blue (the house "blue = not final yet")
  and an ordinary Pencil stroke is its own colour. When the ink is released (Escape, tool switch,
  unreadable) the overlay goes in that frame and the strokes show in their own style: that is the
  signal that they are drawing now. The overlay is session state of the writing window: the other
  window shows the same strokes as ordinary paths.
- **Line guide (row "Handwriting line guide"; Proposal, PO to add a criterion):** after each lift the
  session groups the ink set into lines (criterion 4) and draws, per line, a **baseline** (1px solid
  `--handwriting-ink` at 50 %) and a **cap line** at H above it (1px dashed 3 on 3, same ink at
  50 %), both from the line's left ink edge to 0.5 H past its right edge, with the white 1px casing,
  screen-space width, in document position. Nothing before the first stroke, no box, no ruled
  paper, no setting. Why: it answers "how lines are told apart" (two guides = two lines; a dot that
  joins the wrong line shows at once), it **shows the size before the conversion** (the text's
  capital height will sit between the two lines, criterion 9), and it is the truth of the grouping,
  never a constraint: the maker writes where they like. A pre-drawn guide was rejected: it needs a
  size before anything is written and a place, and the core measures the baseline anyway.
- **Draw order:** artwork, line guides, ink overlay, pause ring or busy cue, cursor.
- **Escape (main window):** during a stroke it cancels that stroke (slice 1); with ink waiting it
  **releases** the ink (criterion 3), no notice; with no ink it is the Text tool's cascade. **Pen
  window:** no key; a tap on another tool (or on the pressed Handwriting) releases the ink (edge case
  "switches tool"). **Discarding** ink with a pen alone is one eraser-end swipe in Object mode across
  the strokes (one "Erase" step) or Undo per stroke; no Discard control **(Proposal)**.

### 15.4 Trigger: the pause ring (row "Handwriting pause ring")

- **Default: the pause (1.5 s), with Convert always there** (criterion 1). The ring is the Hold ring's
  look at half size, placed where the eye already is: **24px across, centred 16px right of the end of
  the last-written line's guide**, halfway between its baseline and cap line; 3px track
  `--toolbar-icon` at 25 %, 3px arc `--handwriting-ink` filling clockwise from 12 o'clock, white
  casing inside and outside, screen-space. It appears **0.5 s after the lift** (letter and word gaps
  are 0.3 to 1 s, so a normal writing rhythm shows no flashing) and fills over the rest of the Pause,
  so it is full exactly when the conversion starts. A stroke that begins hides it and restarts the
  wait. Pause 0.5 s or less: no ring. Pause Off: no ring. `prefers-reduced-motion`: the arc fills in
  4 steps instead of continuously (the ring is information, not decoration).
- **Not converting while thinking:** the ring makes the coming conversion visible a second ahead; a
  slow writer sets Pause to Off and taps Convert; and an early conversion costs one Undo, which brings
  the ink back as ink (15.6) so the maker writes on and the whole note converts as one.
  **Question PEN-HW-HOVER (PO):** a pen hovering within the ink's box (grown by 1 H) could hold the
  ring at its current fill until the pen leaves or goes out of range, as a hand resting near the
  paper while thinking; a mouse would not hold it. It changes criterion 3 ("a new stroke restarts the
  wait"). Default if unanswered: not built.

### 15.5 Recognising: the busy cue

- In the frame the job starts (pause or Convert) the ring becomes the **busy cue**: the same 24px
  place, a 90° arc of `--handwriting-ink` turning once per second on the 25 % track (the
  `LoaderCircle` motion; under reduced motion a still full ring at 50 %), and the job's ink drops to
  **50 % strength**. Convert without a pause shows the busy cue directly.
- **Input stays possible** (criterion 7): a new stroke is full-strength ink of a new set with its own
  guides and ring, so the two sets read apart at a glance (50 % = being read, 100 % = waiting).
- Result in the frame it arrives: the job's ink and its guides go, the text appears in the same
  frame. A discarded result (a stroke of the set changed or undone) ends the cue without a notice.
- Main window: a polite hidden live region says "Reading handwriting" once per job when it runs
  past 1 s; nothing in the pen window (no notice for a normal run, customer rule).

### 15.6 The result and correcting it

- **Main window** (criterion 10): the text is selected and in edit mode with the caret at the end;
  the Text bar shows the edit content with Handwriting still pressed. Escape ends the edit and
  returns to the Handwriting bar. **A pen-down outside the text ends the edit (its step) and starts an
  ink stroke in the same press (Proposal)**, so the maker writes on without an extra tap.
- **Pen window:** the text is selected only (both windows, shared selection); the tool stays
  Handwriting; the next stroke starts a new ink set.
- **Correcting with a pen alone (Proposal): Undo, no new control.** The rail's Undo ("Undo:
  Handwriting to text") removes the text and, **while the window is in the Handwriting mode, gives
  the strokes back as the current ink set** (ink look, guides, no ring until the next lift or
  Convert, not selected), so the maker erases the misread word with the eraser end, writes it again,
  and the whole set converts again. With the mode off they come back as criterion 11 says (ordinary,
  selected). **Contradicts criterion 11** ("selected"; the ink-set return is new): PO to amend. A
  "Not right: write again" button was rejected (Undo already does it, at the same 48px place, and a
  second control for one step is clutter); an alternatives list is out of scope. Typed fixes stay
  the main window's job (Enter on the selected text, criterion 10).
- In the main window, Ctrl+Z in the edit mode with nothing typed ends the edit and undoes the
  conversion (the ink returns as above); with typing it undoes the typing first (`0074`).

### 15.7 Failure, quality, honesty

- **Unreadable** (criterion 13): the overlay and guides go (the strokes show in their own style:
  released), and the notice **"Could not read the handwriting. The strokes stay as drawn."** shows in
  the window's notice slot, `role="status"`, 5 s, once per attempt. No glyph.
- **The reader does not start** (the model or the pool fails; Proposal, PO to add): the same release
  and **"The handwriting reader did not start. The strokes stay as drawn."**, `role="alert"`, 8 s.
- **No confidence shown.** `vectrace::ocr` has per-character confidences and uses them only to accept
  a line; this slice shows no number, no colour per word and no guessed-letter marks (a misread word
  looks like the rest). The label "Experimental" and the drop rule (criterion 21) set the
  expectation. Question PEN-HW-GUESS (PO, later): reuse the `0088` "Guessed letters" pattern to put
  the caret on the least sure word instead of the end.
- No success notice after a conversion (customer rule); the text is the feedback.

### 15.8 Accessibility and keyboard (main window)

- Tab order of the Handwriting bar: Text mode (one stop; Left and Right, Home, End, no wrap; the
  choice is a commit), Font, Alignment, Style, Pause, Convert. A mouse press hands focus back to the
  canvas, a key press keeps it.
- **Enter on the canvas converts while ink waits** (Proposal); with no ink, Enter is the Text tool's
  (`0074`). Escape as 15.3. **No new shortcut** for the mode (`T`, then the bar); the pen window has
  no key for it (as Eraser and Shapes).
- Names: radiogroup "Text mode" with "Type" and "Handwriting" (`aria-description` "Experimental"),
  "Handwriting pause", "Convert handwriting"; rail tool "Handwriting" with `aria-pressed`. The ink,
  guides, ring and busy cue are pointer feedback (`aria-hidden`); History names "Pencil stroke" and
  "Handwriting to text".
- Contrast: ink 4.6:1 on `--canvas-bg`; the 50 % guides are secondary and carry the casing; the
  ring's arc as the Hold ring's.
- Pen window: every control 48px, tap or drag only, no hover or double-click needed; touch presses
  do nothing (10.1).

### 15.9 Open for the PO (defaults in brackets)

- PEN-HW-GUIDE: add a criterion for the line guide (15.3) [built as described].
- PEN-HW-UNDO: criterion 11, Undo returns the strokes as the ink set while the mode is on (15.6)
  [built so].
- PEN-HW-HOVER: hover holds the pause (15.4) [not built].
- PEN-HW-VERTICAL: the result is horizontal even with a vertical writing mode (15.2) [horizontal].
- PEN-HW-START: the "reader did not start" notice (15.7) [built].
