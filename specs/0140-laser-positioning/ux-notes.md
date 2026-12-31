# 0140 Laser positioning: UX notes

ux-engineer, 2026-12-30. Covers criteria 1 to 16 of `specification.md` (updated 2026-12-30) with
the defaults of Frage wfxe A, mkjm A and pj7n A. Checked against `docs/design-system.md` (rows
"Frame row", "Machine controls", "Reference control", "User origin marker", "Hidden, not
disabled", "Eye, lock", "Nudge", the keyboard map), `specs/0118-machine-control/ux-notes.md`
(W28 to W64), `specs/3q0n-machine-setup-and-jog/ux-notes.md` section 7 and the built
`FrameRow.tsx`, `PadCells.tsx` (`FocusPointButton`), `PointsSection.tsx`, `PointRow.tsx`,
`OutputGroup.tsx` (`OutputPick`, `UserOriginRow`), `FixtureRowItem.tsx`, `PinScrewBody.tsx`,
`FixtureBody.tsx` (`GridFields`) and `curvyo-editor-wasm/src/session/machines/fields.rs`
(`pulse_fields`). No hint labels, no popups, no success notices, no new colour token, no new
pattern where one exists. Decisions LP1 to LP26 are **(Proposal)** unless the spec fixes them.

## 1. Loop toggle in the Frame row (criteria 1, 3, 4, 7, 8)

**LP1 Place and look.** In `FrameRow.tsx`, between **Frame** and the frame pick: Frame, 4px,
**Loop**, 8px, the pick "Rectangle | Rubber band". The `SymbolButton` size (28px, 36 coarse),
glyph Lucide **`Repeat`** (exported by the installed `lucide-react`, unused in `frontend/src`;
`RefreshCw` is taken), symbol only. Pressed look as the Focus point toggle (`FocusPointButton`):
`aria-pressed`, off transparent `--toolbar-icon`, on `--toolbar-icon-active-bg` / `-fg`. Name and
tooltip **"Loop"** (tooltip `top`, 400 ms, no shortcut text). `SymbolButton` gains a `pressed`
prop for it (the look exists as `ACTIVE`).

**LP2 Width.** Fine pointer: 28 + 4 + 28 + 8 + 161 = **229px**, within 244px. Coarse: 36 + 4 + 36 +
8 + 169 = 253px, over 244px: with a coarse pointer the row wraps (`flex-wrap`, 4px row gap) and
the pick moves to a second line under Frame and Loop, as the jog pad's step pick wraps under the
cross. Frame and Loop never move; the toolbar never moves (W28).

**LP3 What Loop is.** A mode of the next Frame press, like the shape pick (W30): per-page session
state, default off, not saved, not synced, not a History step, no notice, lost on reload.
Greyed only when the connector does not announce the frame loop (an older connector without
`Welcome.frame`, adrs P2): `aria-disabled`, 40 %, `aria-pressed="false"`, Tab stop kept,
two-line tooltip "Loop" / **"Needs a newer connector"** (the `cac8` word), sr-only description;
Frame keeps its one-shot frame. A connector whose controller does not loop (`Welcome.frame.looped`
false: only GRBL laps, ADR zc4t decision 5) greys it the same way with **"Not for <controller>
yet"** (built Proposal, kept by the UX review). No other cause greys it (it moves nothing). Absent wherever the Frame row is absent: the browser build has no
Machine controls toolbar and no Frame row ("Needs the desktop app", criterion 7), so nothing
extra is built for it. Present in member and owner apps (W35).

**LP4 States.** The Frame button keeps all its built causes, busy look and Confirm frame slot.

| State | Loop | Frame | State line (the footer's one line) | Announced |
|---|---|---|---|---|
| Off | not pressed | as built | as built ("Framing" while a frame runs) | as built |
| On, nothing runs | pressed | enabled as built | unchanged | no |
| Looping | pressed | busy (driven by `Framing`, as built) | **"Framing · loop"** | once, polite |
| Re-planning after a change (criterion 4) | pressed | busy | unchanged: no word per edit, the laser and the head ring show the new outline from the next lap | no |
| A replacement leaves the work area or travel | pressed | busy | "Framing · loop" plus the second line (LP5) | once, alert |
| Loop released while looping | not pressed at once | busy until the lap ends | **"Framing · last lap"** until the state leaves Framing | once, polite |
| Stop, Pause, alarm | keeps its state | as built | as built (W38: no line after Stop) | as built |
| Connection lost | keeps its state | greyed "Connection lost" | "Connection lost" as built | as built |
| The connector refuses the frame power (`FramePower`, adrs P1) | keeps its state | enabled | the built failure line: **"Frame power refused: laser mode ($32) is off, or $30 is unknown or below Max power."** (`FramePower` does not say which of its three causes; with Frame power at most 5 %, "above the cap" means the profile's Max power is above `$30`; UX review 2026-12-31); the GRBL driver's own refusal names its cause: "Frame power refused: above the controller's 5 % cap.", "Frame power refused: laser mode ($32=1) is off." or "Frame power refused: maximum S ($30) unknown." | once, alert |

Pressing Loop while a one-shot frame runs changes nothing for that run; it applies to the next
press. After a reconnect nothing restarts: a loop starts only from a Frame press (`0118`
criterion 11). With Frame power above 0 % each Framing line ends with **" · laser 1.0 %"**
("Framing · laser 1.0 %", "Framing · loop · laser 1.0 %"; one decimal, the profile record's
value); see LP8.

**LP5 Outside the work area while looping (criterion 4).** The built second-line slot under the
state line (the "Not started: <reason>" line, `CircleAlert` 12px, `--destructive`, 12px text):
**"Outside the work area. Framing the last outline that fits."** It shows while the newest plan
is refused and leaves when a later change fits again or the loop ends. Nothing above the toolbar
except this line changes height; the toolbar stays the bottom row.

**LP6 Confirmations (criterion 8).** A loop is one start: with `--require-local-start` the line
reads "Waiting for the start at the machine" once before the first lap; a member's looping frame
makes the owner's slot read "Confirm frame" once (W35). Replaced frames never wait again. A Loop
press never skips or answers a confirmation.

**LP7 Keyboard and screen reader.** Tab order: ..., Frame, **Loop**, the frame pick (one stop),
the toolbar. Enter or Space toggles on key down, key repeat ignored; focus stays on Loop. Escape
keeps its panel meanings (it does not release Loop). Screen reader: "Loop, toggle button,
pressed"; the state words of LP4 come from the footer's existing sr-only `status` and `alert`
regions.

## 2. Frame power in the machine profile (criterion 2)

**LP8 Field.** Frame power is in the profile **record only**, not in the page's profile copy
(adrs P1), so it is edited in the **Machines tab's machine body** (`session/machines/fields.rs`),
one row after **Pulse length** (`pulse_fields` order: Laser mode, Focus pulse, Pulse power, Pulse
length, **Frame power**), and the Document tab's Machine block shows no Frame power row and no
"Differs from profile" for it. GRBL profiles only, absent otherwise, as the pulse rows; a
built-in shows it as a plain line. Commit, clamp and notice rules of W60 word for word.

| Field | Control | Unit | Range, step | Accessible name | Default | History label |
|---|---|---|---|---|---|---|
| Frame power | number field | "%" | 0 to 5 (the cap of Frage pj7n A), one decimal | "Frame power, %" (as every Machines tab field, "<label>, <unit>"; UX review 2026-12-31) | 0 | "Edit frame power" |

Clamp notices (Action notice under the field, status, 3 s): "Frame power limited to 5 %." /
"Frame power limited to 0 %." / "Frame power rounded to 1.3 %.". With Frage pj7n B the cap and
the notice read 10 %; with C there is no cap notice above 100 %. No hint text under the field.

**LP9 Greyed by Laser mode.** While the copy's Laser mode is off: greyed in place exactly as W62
and its pulse siblings (the field becomes the plain 20px line "Frame power · 1 %", a Tab stop
`role="group"` named "Frame power, 1 %", `aria-disabled`, 40 %, value kept, tooltip line 2 and
sr-only description **"Laser mode is off"**). The frame then runs at 0 %, whatever the kept value.

**LP10 What the maker sees above 0 %.** No warning line. The power is named where the frame is:
the Frame button's tooltip reads **"Frame · laser 1.0 %"** (one line; with a cause it is the
built two-line tooltip, the name "Frame" only) and its `aria-description` "Laser 1.0 %"; a
connector that takes no powered frame greys Frame (first cause after the built ones) with
**"Frame power needs a newer connector"** (no `Welcome.frame`) or **"No frame power for
<controller> yet"** (a cap of 0); each
Framing state line ends with " · laser 1.0 %" (LP4). At 0 % everything reads as today.

## 3. Page points and the profile points (criteria 9, 10, 13, 15, 16; Frage wfxe A)

**LP11 Two lists, each in one place.** The profile list stays where `3q0n` built it, in the Jog
tab's Points grid; its caption reads **"Profile points · machine coordinates"** (was "Own
points · ..."), so the word matches the picker's mark. The page list is in the **Output group**
(criterion 9), so it works in the browser build and without a connector. The Jog tab shows no
page group: one place per list, and the Machine pane sits beside the Properties panel, so the
maker jogs in the pane and stores in the panel without switching. Both lists are
`PointRowLine` rows (one component, S4c-C13).

**LP12 Page points block.** In `OutputGroup.tsx` on a laser page (not on a family page), after
the Start block (Start pick and the rows of section 4) and after Reference marks (x0k2 18.2 keeps
Reference marks right after the Start block), before the checks:

- **Heading row**, 28px: "Page points" in the panel's 12px label style, 6px, then 11px
  `--panel-muted-fg` "3 · work coordinates" (the count, none at 0; the unit words as the Jog
  tab's captions, because page points are in the job file's work coordinates like the user
  origin, adrs P3, and profile points are in machine coordinates), flex, then two 24px `Cell`s 4px apart:
  **Store position** (`LocateFixed`) and **Add point** (`Plus`). Greyed Add point at 100 points:
  "100 points at most".
- **Rows**, a **new two-line form of `PointRowLine`** (the built row is one line; 3q0n 7.4 names
  this form for panes under 440px but it was not built): 44px, name and cells on line 1, the
  coordinates "X 120.000 Y 85.500" 12px muted tabular on line 2. Lead `MapPin` (the profile rows' glyph). Three fixed
  24px cells: **eye**, **Set here**, **trash**. No Go to here (Go to is the Jog tab's, Out of
  scope).
- **Add line**: the built `AddLine` (name "Point 4" selected, X and Y 88px prefilled with the
  head's position (work coordinates, as Set origin here stores it) when this app has one, else empty; tick "Add point", cross "Cancel"),
  in its two-line form: the name fills line 1 after the lead, line 2 (indented 24px) holds X and Y,
  each named inside its left edge ("X", "Y", the Node position fields' look), then the tick and the
  cross. Keep or Cancel returns the focus to Add point. No Z field on a page point (laser).
- Empty list without a user origin: the heading row only.

**LP13 Store position (criterion 10).** One press adds the head's position from the last status
(on the page list in work coordinates, exactly what Set origin here stores; on the profile list in
machine coordinates, as the Jog tab's Set here; adrs P3) as "Point <n>" (n = the list's count plus one, duplicates allowed as 7.7) to the list the
button sits in, one undo step "Store position", no notice; the focus stays on the button and the
sr-only status says "Point 4 stored" once. Present only in the desktop app with the page's
machine paired; absent in the browser build and while unpaired (hidden, not disabled). Greyed in
place with the W40 causes, first wins: "Connection lost", the status-read text, the NoController
text, "No position from the machine", "Machine is moving", "Alarm", "Controller state: <word>",
"Not homed". A member may store (it reads, it sends nothing). **The profile list gets the same
button:** a 28px icon button `LocateFixed` "Store position" in the Points heading row between
Read and Add point, same causes, adds to the profile list. Add point stays the typed path in
both lists.

**LP14 Row actions.**

| Action | Glyph | Name and tooltip | Notes |
|---|---|---|---|
| Eye | `EyeOff` (hidden) / `Eye` (shown) | "Show Corner jig" | `aria-pressed`; the `FixtureJobRow` look; default hidden; session state per point (not saved, not synced, not a History step) |
| Set here | `LocateFixed` | "Set Corner jig here" | stores the head's position into the row; LP13's presence and causes |
| Delete | `Trash2` | "Delete Corner jig"; armed "Press again to delete Corner jig" | `useDeleteArm`, 3q0n 7.8 |
| Rename | none | F2 or double-click on the name | `RenameField`, 1 to 64 characters, "Needs a name" |

The profile rows in the Jog tab gain the eye as a fourth fixed column before Go to; the other Jog
groups leave that column empty, so the actions stay aligned. **No reorder in either list**
(LP15): rows keep the order they were added; the picker lists them in that order. The spec asks
for no order, and offering it in one list only would break "one list, one implementation".

**LP16 User origin as the first fixed row (Frage wfxe A).** Once a user origin is stored (W42),
the page list's first row is **"User origin"**: lead `LocateFixed`, the coordinates, no eye (its
cross follows W46: shown while User origin is picked), Set cell **"Set origin here"** (the W41
action: stores the head's position and picks User origin, one undo step), no trash and no rename
(W44: gone only by undo). The `UserOriginRow` X and Y fields under the Start pick stay as built
while User origin is picked. It is not offered by the point pick (it is its own Start value).
With Frage wfxe B or C these notes change: B makes it an ordinary row, C drops this row.

**LP17 Crosses on the canvas (criterion 13).** The User origin marker's cross (4px square, four
6px arms, 2px `--toolbar-icon` over the 1px `--selection-casing`, screen-constant) at the point
mapped to the page by the origin corner (a profile point first through the reported work offset,
adrs P3), plus its **name**: 11px `--toolbar-icon` with a 1px
`--selection-casing` text casing, 4px right of the right arm, vertically centred, at most 24
characters then "…". Drawn for every point whose eye is on, and for the point the Start pick uses
while it is picked (as W46 draws the user origin), both views, on the pasteboard when off the
bed; `aria-hidden`, `pointer-events: none`, not hit, not exported, hidden while the page's
shorter side is under 48 screen px. Profile points show on every laser page of that profile;
page points on their page. The origin corner marker (`0102`) is unchanged.

## 4. Start pick: Stored point, point pick and anchor (criteria 11, 12; Frage mkjm A)

**LP18 Start values.** Order: Machine origin, Head position, Home, then machine origin, **Stored
point**, User origin. Stored point is absent while neither list holds a point (W42's rule; the
fixed User origin row of LP16 does not count). Either value may appear later and is inserted at
its place, so the values above it never move. A pick is one undo step "Start: Stored point".

**LP19 Point pick.** While Stored point is picked, 4px under the Start pick: an `OutputPick`
labelled **"Point"**, `MapPin`, value the point's name. Options: the profile points, then the page
points, each with the built trailing note (`PickOption.note`, 11px) **"Profile"** or **"Page"**;
no captions; the picked option keeps its note beside the check. Picking Stored point picks the
first option. A pick is one undo step "Start point" (the label table is static, so the step names
no point; UX review 2026-12-31). The point pick is a Tab stop after the Start pick, with the built keys of
`OutputPick` (arrows move, Enter or Space picks, Escape closes).

**LP20 Missing point.** A chosen point that was deleted leaves the Start pick on Stored point
(it reads "Stored point") and the point pick's value reading **"Point missing"** (criterion 11,
as `START_DAMAGED` reads "Damaged"), and blocks the output with the check **"Start point
is missing. Pick one above."** (the `led` form: "Start point" is the button and opens the point
pick; 39 characters). Never guessed. When the page gets another machine profile, the pick
returns to Machine origin in the same undo step as the profile pick (W45, Frage 345 C), for
profile and page points alike.

**LP20a Work offset unknown (adrs P3).** While Start is Stored point with a **profile** point
and this app holds no status with a work offset for the page's machine (Export without a
connector, before the first status), a line in the Notice look of `0118` W9 sits under the point
pick: **"Work offset unknown, taken as 0."** It is not announced on its own and leaves with the
first status. With a reported non-zero offset the built W9 Notice "Work offset on the
controller: X, Y" stays beside the pick; there is no extra confirmation (adrs P3 drops it).

**LP21 Anchor.** The look, size and names of the design-system "Reference control": a 3 x 3 grid
of 24px cells, 2px gaps (76 x 76px), each a 14px square outline with a 4px dot at the point it
names, the pressed cell in `--toolbar-icon-active-bg` / `-fg`; names in DOM order "Top left",
"Top centre", "Top right", "Left middle", "Centre", "Right middle", "Bottom left", "Bottom
centre", "Bottom right". To its right, 8px: the label **"Anchor"** (12px label style) and under
it the value 12px muted: the pressed cell's name or **"None"**.

- Placement: 4px under the Start block's last row (under the point pick for Stored point, under
  the User origin X/Y row for User origin, under the Start pick for Head position).
- **Shown for Stored point, User origin and Head position; absent for Machine origin and Home,
  then machine origin** (LP22: hidden, not disabled, as the User origin row comes and goes with
  the pick; this departs from criterion 11's greyed "Absolute has no anchor", a word the UI never
  shows).
- **Semantics (LP23), a deliberate difference from the Reference control:** nine toggle buttons
  (`aria-pressed`) in a `role="group"` named "Anchor", at most one pressed. Default **none
  pressed**, which keeps today's behaviour per Start value (criterion 11). A press on an
  unpressed cell presses it and releases the other; a press on the pressed cell releases it
  (back to None). Each change is one undo step: "Anchor: Bottom left", "Anchor: none". A
  radiogroup cannot return to none, and selection following focus would write a step per arrow
  key.
- Keyboard: one Tab stop (roving tabindex on the pressed cell, on "Top left" when none is
  pressed); arrows move the focus by the layout without wrapping, Home first, End last; Space or
  Enter toggles on key down, key repeat ignored, and the focus stays on the cell (only a pointer
  press hands the focus back to the canvas). Each cell's tooltip is its name, below it. Screen reader: "Anchor, group; Bottom left,
  toggle button, pressed".
- Saved with the page (criterion 15); kept when the Start value changes and used again when an
  anchored value is picked.

**LP24 Outside the work area (Frage mkjm A).** The built block, measured on the shifted job:
**"3 items lie outside the 400 × 300 mm bed by 12 mm."** (the `job_gate_text.rs` text: "×", the
distance as W50; "1 item lies ..." in the singular). Export, Send to machine and Frame are
greyed by it as by every block. With mkjm B or C these notes need a line for the warning.

## 5. Nudging while a frame runs (criteria 5, 6)

**Nothing is shown** before or while the keys work: no hint near the Frame row and no shortcut
text in the Loop or Frame tooltips (the playbook rule and W29: no shortcut text). The keys are
found through the keyboard map, which gets this row (to be added to `docs/design-system.md`,
"Keyboard shortcuts established so far", in the story's PR):

| Nudge while framing (`0140`) | `Alt+Arrow` = 1 mm, `Ctrl+Alt+Arrow` = 0.1 mm (macOS: `Option+Arrow`, `Cmd+Option+Arrow`) in document millimetres, only while this app's frame runs (`Framing`, once or looped) on a laser page and the canvas is focused; otherwise not consumed | `0140` criteria 5 and 6; feedback as "Nudge" (the move readout, "Moved 0.1 mm right."); one undo step "Nudge", repeats within the built 600 ms window coalesced; nothing selected: nothing happens, not consumed |

On macOS Ctrl maps to Cmd as everywhere in the keyboard map; this also keeps VoiceOver's
Ctrl+Option keys free. Feedback is the built "Nudge" feedback (move readout "Δ 0.1, 0.0 mm",
the hidden live region); in a loop the laser follows from the next lap, a one-shot frame does
not change. Whether a visible hint is wanted is the customer's (Frage rcy7).

**Frage rcy7 (FRAME-NUDGE-HINT): Should the app show that Alt+Arrow nudges while a frame runs?**
- **A** No hint; the keyboard map lists the keys (the rule since 2026-10-16).
- **B** A muted line "Alt+Arrow nudges" under the Frame row while a frame runs.
- **C** The keys in the Loop tooltip ("Loop · Alt+Arrow nudges").
Recommendation **A**. Default if unanswered: **A**.

## 6. Use as reference point on a fixture (criterion 14; delete with it if Frage 282 says no)

**LP25 Place.** Line 1 of a fixture row is full (check, glyph, name, Lock, eye, trash), so the
button is the last line of the **unfolded body** of a **pin** (`PinScrewBody`, after Jobs) and a
**grid** (`GridFields`, after Padding): a secondary bar `Button` `MapPinPlus` + **"Use as
reference point"**, accessible name "Use Pin 1 as reference point", tooltip the same. Absent for
the other kinds and in a read-only set (criterion 46 of `0113`); present on a locked fixture (it
only reads).

**LP26 What it copies.** A grid: its Origin X and Y; a pin: the centre of its first pin (column 1,
row 1). The page list takes it as it is (work coordinates); the profile list takes it plus the
reported work offset (adrs P3, slice 5). A job fixture
adds to the **page** list, a machine set's fixture to the **profile** list, named after the
fixture ("Pin 1"), a plain copy (no link). Adding to the page list is one undo step "Use as
reference point"; adding to the profile list has no undo step, as the Jog tab's library writes
(review of 0140, accepted Proposal). No notice; the
sr-only status says "Pin 1 added to the page points" (or "... profile points") once; greyed at
100 points with "100 points at most". Focus stays on the button.

## 7. Strings (English, exact)

"Loop" · "Framing · loop" · "Framing · last lap" · " · laser 1.0 %" · "Outside the work area.
Framing the last outline that fits." · "Frame · laser 1.0 %" · "Laser 1.0 %" · "Frame power" ·
"Frame power, %" · "Frame power needs a newer connector" · "No frame power for GRBL 1.1h yet" · "Not for GRBL 1.1h yet" · "Edit frame power" · "Frame power limited to 5 %." ·
"Frame power limited to 0 %." · "Frame power rounded to 1.3 %." · "Laser mode is off" · "Needs a
newer connector" · "Frame power refused: laser mode ($32) is off, or $30 is unknown or below Max power." ·
"Frame power refused: above the controller's 5 % cap." · "Frame power refused: laser mode ($32=1)
is off." · "Frame power refused: maximum S ($30) unknown." · "Work offset unknown,
taken as 0." · "3 · work coordinates" · "Profile
points · machine coordinates" · "Page points" · "Store position" · "Add point" · "100 points at
most" · "Point 4" · "Point 4 stored" · "Show Corner jig" · "Set Corner jig here" · "Delete Corner
jig" · "Press again to delete Corner jig" · "Needs a name" · "User origin" · "Set origin here" ·
"Stored point" · "Start: Stored point" · "Point" · "Profile" · "Page" · "Start point"
· "Point missing" · "Start point is missing. Pick one above." · "Anchor" · "None" · the nine cell
names of LP21 · "Anchor: Bottom left" · "Anchor: none" · "3 items lie outside the 400 × 300 mm
bed by 12 mm." · "Nudge" · "Use as reference point" · "Use Pin 1 as reference point" · "Pin 1
added to the page points" · "Pin 1 added to the profile points".

Causes reused unchanged: the W40 list (LP13), the Frame row's causes, "Needs the desktop app".

## 8. Accessibility and sizes

Hit targets: 28px symbol buttons (36 coarse), 24px cells (the Jog tab's rule), anchor cells 24px
(the Reference control's), bar buttons as built. Contrast: existing tokens only. Not colour
alone: pressed look plus `aria-pressed` (Loop, eye, anchor), the state line's words, the cross's
shape plus its name. Tab order in the Output group: Start pick, point pick, User origin X and Y,
Anchor (one stop), Reference marks, Page points Store position, Add point, then each row (name,
eye, Set here, trash), the checks. Greyed controls keep their Tab stop and say their cause as
description.

## 9. What cannot be shown well

- **Re-planning in a loop** has no visible state: a switch waits for the lap end (seconds), and
  a word per nudge would flicker; the laser and the head ring are the feedback.
- **Fixture copy and Store position into a list on another tab** (a set fixture's profile point,
  shown in the Jog tab): only the sr-only status confirms it until that tab is opened.
- **Ctrl+Alt+Arrow on Linux desktops** may be taken by the window manager (workspace switch on
  GNOME and others); the build check of criterion 6 should include it, with `Shift+Alt+Arrow` as
  the fallback the spec names.
