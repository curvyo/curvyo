# x0k2 Continue job: UX notes

ux-engineer, 2026-12-17, revised the same day after the customer's answers Frage 7jw6 **B** and Frage d3et **B** and the lead's decisions in `specification.md` and `adrs.md` ("Lead decisions"). These notes cover criteria 1 to 26 of `specification.md` and the customer's answers of 2026-12-17:
- Frage nwj8 A: the one-line meaning.
- ckph A: Continue job replaces Restart from line, one button.
- 7hac A: without limit switches the operator sets the work zero again and confirms it.
- 7jw6 B: a moved laser workpiece is found again by a reference point on the canvas. The operator jogs the head to it, and Curvyo writes the shifted offset (`adrs.md` X11).
- d3et B: a mill asks no "Same tool?". "Same tool" shows as done with **New tool** beside it (section 13).

They were checked against:
- `specs/0118-machine-control/ux-notes.md`: W1 and W2 (the footer, the toolbar never moves), W7, W13, W33, W34, W46 (user-origin cross), W59 (head ring and target ring), and the 2e addendum W65 to W78.
- `specs/0132-connector-job-queue/ux-notes.md`: sections 2, 3, 6, 11.
- `specs/3q0n-machine-setup-and-jog/ux-notes.md`: 0.6, 6.1, 6.7, 7.6, 7.10 (the point marks of the Jog tab), and 11.3 to 11.9 (the tool-change guide).
- `specs/bjx3-safety-notices/ux-notes.md` 13.3 (the checklist in place of the Restart confirm).
- `docs/design-system.md` rows "Operation bar", "Inline confirm" (Start variant), "Armed action", "List row", and the conventions "No notice after a success", "No operating tips", "Bar overflow".
- The built `JobList.tsx`, `RestartConfirm.tsx`, `SafetyChecklist.tsx`, `ToolChangeGuide.tsx`, `MachineToolbar.tsx`, `CropBar.tsx`, `SimplifyBar.tsx` and `lib/machineControls.ts` (`homeButton`, `restartCause`), `lib/jobList.ts`.

Customer rules applied:
- An operation is a tool with a bar and a canvas handle, never a panel section that pops up.
- Nothing moves Stop under the pointer.
- No hint or tip texts. No success notices; a notice only for a failure or something to act on.
- Inline armed confirms, no dialogs. No dropdown icons.
- Permit over refuse. Every text English.

Examples: owner app `Laptop`, member `Phone`, jobs `sign.gcode` (laser, 4,000 lines) and `box.gcode` (mill, 4,000 lines; interrupted in pass 3 of the 5 passes of the operation "Pocket 2").

Choices marked **(Proposal)** are vetoable at the demo; section 14 lists them as X1 to X31. No question is open.

## 1. Where it lives and how it opens (criteria 1, 2)

**Entry: the interrupted row (X1).** **Continue job** takes the place of Restart from line in the interrupted row of the Job list (`0132` section 11, W65, W67): the same 28 px symbol button (36 coarse), the same column left of Remove, owner only, absent for a member (drawn, not greyed). It keeps the glyph `ListRestart`, so the button an owner already knows stays where it was.
- Name and tooltip: **"Continue job"**.
- Accessible name: "Continue sign.gcode".
- It is a **toggle**: `aria-pressed` true while its flow is open, in the pressed look (`--toolbar-icon-active-bg` / `-fg`, like the Jog toggle). A second press closes the flow without sending.
- Greyed in place with its cause, by the order of section 9.
- The row itself is unchanged (W65: name, "Interrupted at line 1,234" or "near line", counts line).

**The flow is a tool: the Continue bar and the canvas markers (X2).**
- **Opening.** A press on Continue job puts the canvas into the **Continue job mode**, the way an Adjustments Crop row opens the Crop bar (`CropBar.tsx`). The tool's bar is replaced by the **Continue bar**: the design-system "Operation bar" (the same pill, 36 px rows, whole items wrap, `role="toolbar"` named by the operation, no visible title). The canvas gets the **entry marker**, and on a laser while its reference step is open the **reference marker** (section 6).
- **Nothing opens in the panel.** The Job list row stays as it is, with its button pressed. No block replaces the row, with two exceptions, both places that exist today:
  - the laser safety checklist when it is due (section 7);
  - the rows of a tool measurement, in the tool-change guide's place in the footer (section 11).
- **Stop.** Stop, Home, the job block and the state line stay in the Machine controls footer, so the toolbar never moves (W2) and Stop is in view the whole time.
- **One flow per app.** Another owner app has its own flow.

**What ends the mode (X3).** Each of these closes the mode without sending:
- Cancel in the bar; Escape (section 10); a second press on Continue job;
- picking a tool in the rail or by its letter;
- leaving the Operations tab or collapsing the panel, because the footer with Stop must stay in view while the flow can start the machine (the W1 reason);
- the interrupted row leaving the list: removed, or continued by another owner app.

Nothing that is already done is undone: a finished Home stays a fact of the machine. Reopening asks again only what is still unproven (section 2).
- Confirmations belong to the open flow and are asked again after a reopen; each one costs one press (X22).
- A press on **New tool** or **Workpiece moved** says something about the machine, not about the flow. It is kept for that interrupted entry in this app until Start or until the entry leaves the list (X29).
  - After a reopen, the step opens again. A tool measurement starts again at its first row, also one that had finished.
  - A mistaken press is undone by doing the step. A measured tool has the right length, and a reference confirm on an unmoved workpiece writes no shift.

The mode does **not** end on:
- a page change (the markers follow the active page, section 6);
- opening the Machine pane;
- Stop, an alarm or a lost connection. The steps follow the status (section 8). Ending would only make the operator press Continue job again.

## 2. The steps and how they show (criteria 1, 13, 14, 16, 22, 24)

The bar reads left to right in the spec's order: **Machine**, **Tool**, **Workpiece**, **Entry**, **Start**. Each is a group of the bar, with the bar's 1 px divider between groups.

**Which steps show (X4, X26).**
- **Not shown:** a step that is already proven when the flow opens shows nothing: no tick, no word, no space. This holds for the Machine step and the mill's Workpiece step.
- **Done with a button (Frage d3et B, Frage 7jw6 B).** The two steps Curvyo cannot prove, because it cannot see them, show as **done** with a button beside them:
  - on a mill job with a tool, the Tool step reads "Same tool" with **New tool**;
  - on a laser, the Workpiece step reads "Workpiece in place" with **Workpiece moved**.
  
  They ask nothing, and Start does not wait for them. The done form uses the `Check` and the past word of the table below. The button is the bar's secondary text button.
- **Replaced in place.** A press on New tool or Workpiece moved opens the step. The control that the open step needs (the measurement's first button, or the reference confirm) takes the pressed button's place, at the same left edge, with the 400 ms guard. So a double press on Workpiece moved never confirms the reference. The step's word changes length, so groups to its right may shift; the pointer is on the new control, not on them.
- **Stays to the end.** A step that was open or done-with-a-button at the opening stays in its place to the end. When it is done it turns into its done form, so no control to its right moves under the pointer.
- **Comes back.** A step can come back after it was proven, for example when the offset changes again or the head leaves the reference point (criterion 15), or an alarm drops the homing. It is then inserted at its place in the order, and the groups to its right move. This is the one case where they move: it is rare, and it answers a change on the machine.
- **Entry** is shown only on a mill (section 5). **Start** is always shown.

**The common case.** Stopped, then homed or still at the same position, nothing changed:
- laser: the Workpiece group (done, "Workpiece in place", **Workpiece moved**), then Start;
- mill: the Tool group (done, "Same tool", **New tool**), then Entry, then Start.

Slice 1 has neither group: its laser bar is Start alone, and its mill bar is Entry and Start (section 15).

**Step look (X5).** This is the tool-change guide's state vocabulary (`3q0n` 11.4), so a state reads the same in both places.

| State | Lead glyph (16 px) | Word | Control |
|---|---|---|---|
| Open, waiting for you | 8 px disc `--editor-accent` | the state (table below), 12 px `--toolbar-icon` | the step's button(s) |
| Working (the machine is on it) | `LoaderCircle` `motion-safe:animate-spin` | "Homing", "Measuring", the current row's label | the busy button keeps its place |
| Done | `Check` `--toolbar-icon` | past word (table below), 12 px `--panel-muted-fg` | none, or the button beside it (New tool, Workpiece moved) |
| Failed | `TriangleAlert` `--destructive` | the failure, 12 px `--destructive` | the button that clears it |

Bar buttons are the bar's text buttons (`Button size="bar"`, secondary, 28 px, 36 coarse). Each one ignores presses for 400 ms after it appears (`CONFIRM_GUARD_MS`), so a double press never answers two steps.

| Step | Shown when | Open word, controls | Done word |
|---|---|---|---|
| **Machine**, a machine that homes | not homed since the interruption **and** the machine position differs from the stored one by more than 0.01 mm (rule a, Frage 390 C), or Alarm | "Not homed" or "Alarm"; **Home** (`House` + "Home") | "Homed" |
| **Machine**, no homing (slice 4) | the controller was reset, lost power or alarmed since the stop (criterion 20) | "Position unknown", no control (the Workpiece step proves it); in Alarm "Alarm" + **Unlock** (`LockOpen` + "Unlock") | "Position is your word" (no tick, section 4) |
| **Tool** (slice 3, mill job with a tool) | always | opens on **New tool**: the measurement's current row, its label and its one button (section 11). Open by itself, without New tool: after a stop at a tool change, "Stopped at a tool change" + **New tool**; for a sensor job with no stored tool length, "Tool not measured" + **Measure** | at the opening "Same tool" with **New tool**; after a measurement "Tool measured" |
| **Workpiece**, mill (slice 2) | the work offset differs from the stored one; on a machine without homing, also when the position is unknown | "Work offset changed" or "Position unknown", then the changed axes; **Workpiece is set up** | "Workpiece set up" |
| **Workpiece**, laser (slice 2) | always | opens on **Workpiece moved**, and by itself on a changed offset or an unknown position: "Workpiece moved", "Work offset changed", "Position unknown", or after a cleared confirm "Head moved from the reference point"; **Head is on the point**; the reference marker on the canvas | at the opening "Workpiece in place" with **Workpiece moved**; after the confirm "Reference set" and the shift |
| **Entry** (mill) | always on a mill | the entry's name and line; **Earlier**, **Later** | (no done form; it is a choice) |
| **Start** | always | the question; **Cancel**, the action | (the bar closes) |

**Home in the bar** is the footer's Home: the same command (`model.command("home")`) and the same `homeButton` cause. Pressing it is one press. While the status reports Homing, the group shows "Homing" with the button busy, and the footer's Home is busy too (`0118` section 4). The bar never homes by itself.

## 3. Press counts (criterion 24)

The flow's presses are counted from the Continue job press up to and including the press that starts the machine. Not counted: presses in the Jog tab (jogging, Zero X Y, Zero Z, Set work zero here). That is the operator's own setup work, as in criterion 24.

| Case | Laser | Mill |
|---|---|---|
| Stopped, nothing changed, homed or same position | **2**: Continue job, Continue from line | **2**: Continue job, Continue from line |
| After an emergency stop or a reset (Alarm, not homed), a machine that homes | 3 (+ Home) | 3 (+ Home) |
| Work offset changed (written by somebody), homed | 3: Continue job, Head is on the point, Continue from line (the step opens by itself) | 3: Continue job, Workpiece is set up, Continue from line |
| Workpiece moved, offset unchanged | **4**: Continue job, Workpiece moved, Head is on the point, Continue from line | none (a mill is set up again with Set work zero here: the row above) |
| New tool, scenario A (manual, Z is set) | none | 4: Continue job, New tool, Z is set, Continue from line |
| New tool, scenario C (fixed sensor) | none | 4: Continue job, New tool, Measure, Continue from line |
| New tool, scenario B or D (plate) | none | 7: Continue job, New tool, Confirm "Probe clip is on the tool", Confirm "Plate is in place", Measure, Confirm "Probe clip is off", Continue from line |
| Stopped at a tool change (slice 3) | none | as New tool: 4 or 7 |
| Sensor job, same tool (scenario C) | none | 2 (the connector writes the stored length at Start) |
| Sensor job without a stored tool length | none | 3: Continue job, Measure, Continue from line |
| No limit switches, after a reset | **3**: Continue job, Head is on the point, Continue from line (+ Unlock in Alarm) | 3: Continue job, Workpiece is set up, Continue from line (+ Unlock in Alarm) |
| No limit switches, after a Stop or a connector crash, position unchanged | 2 | 2 |
| Each step back with Earlier | none | + 1 |
| Safety notice due (`bjx3`) | + 1 (the tick, section 7) | + 1 |

## 4. Machine step without homing (slice 4; criteria 20 to 22; X6)

- A machine that cannot home has no Home in the bar. It also has none in the footer: the footer's Home answers "Homing is not enabled (error 5)", as built. "Cannot home" is `$22=0` as read (`adrs.md` X8); unknown behaves as today.
- **Connector crash or a plain Stop, position unchanged** (Frage 7hac A): no Machine step and no open Workpiece step. The machine position proves itself (Frage 390 C). A laser still shows its Workpiece step done with Workpiece moved.
- **After a reset, a power loss or an alarm:**
  - The Machine group reads **"Position unknown"**. It has no control, because only the Workpiece step can clear it.
  - The Workpiece step is open with "Position unknown": on a mill with **Workpiece is set up**, on a laser with the reference marker and **Head is on the point** (`adrs.md` X11, criterion 21).
  - In Alarm, the Machine group carries **Unlock** (the footer's Unlock command) and reads "Alarm" until the alarm clears.
- **After the Workpiece confirm,** the Machine group reads **"Position is your word"** in `--toolbar-icon`, with the `3q0n` **You** chip (accessible name "You confirm") and no `Check`. Nothing on screen claims a measured position, and the connector's homed flag stays false (criterion 21). The words stay in the bar until it closes, so the operator sees on whose word Start runs.
- **A mill without homing** whose retract height is unknown releases no entry; Continue job is greyed "Retract height unknown" (section 9).
- A machine that homes keeps the flow of section 2 unchanged (criterion 22).

## 5. Entry point (criteria 2 to 6, 10, 23)

**Mill (X7).** The Entry group:
- **Name:** "Pass 3 of 5, Pocket 2", 12 px `--toolbar-icon`. One form for every pass, the first included ("Pass 1 of 5, Pocket 2"); k counts the pass starts of that operation, n is their number (lead decision).
- **Line:** 6 px after the name, "line 1,180" in 12 px `--panel-muted-fg`, tabular numbers.
- **Earlier:** `StepBack` + "Earlier". Name "Earlier entry"; tooltip "Earlier".
- **Later:** `StepForward` + "Later". Name "Later entry"; tooltip "Later".

Neither glyph is used elsewhere in Curvyo. The Play bar uses `Play` and `Pause`, and the job order uses `ArrowUp` and `ArrowDown`.

- **Earlier** goes to the previous pass start. At an operation's first pass it goes to the first pass of the previous operation of the same tool (criterion 4). It never crosses a tool change, and it skips every point the connector does not release (inside a change or a probe span).
- **Later** goes back the same way. It never goes past the proposed entry.
- Neither press moves the machine. They are never greyed by the machine's state, so the operator can choose while homing or measuring.
- Greyed in place (bar rule: `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and description):
  - Earlier with **"At the start of the job"**, or **"At the first cut of this tool"** when a tool change lies before it (criterion 4);
  - Later with **"At the proposed entry"**.
- **A job without a job map** (criterion 10: a foreign file, a job from an older app, a map that did not arrive): the name is "Line 1,180 of 4,000", with no pass word. Earlier and Later are **absent**, not greyed: there is nothing to step to. Nothing is refused.
- **Stopped at a tool change (slice 3).** Until the measurement of the new tool is done, the connector releases no entry. The Entry group then reads "Stopped at a tool change" in `--panel-muted-fg`, with Earlier and Later greyed in place with the same words, so nothing moves when the entry arrives. After the measurement it shows the first pass of the new tool's run.
- **What the operator sees of the pass:** the ring at the pass start on the canvas (section 6), the pass's name and line in the bar, and the head ring where the head stands. There is no second mark for the stretch that is cut again (criterion 2: one mark). The pass name says what runs first.

**Laser (X8).** The laser gets **no Entry group**. The entry is the exact line of today's rule (criterion 6). There is nothing to choose, so the Start group's question alone names it: "Continue sign.gcode from line 1,234 of 4,000?". The marker still shows where the head goes.

**Barred blocks (criterion 23).** The proposal, Earlier and the drag (slice 5) never land inside a tool change or a probe span; they land on a released pass start, named as any pass is. A foreign thread word can only come in a foreign file, which has no map: its entry is the line of today's rule, "Line n of total".

## 6. The canvas markers (criteria 2, 14; changes W78; X9, X10, X27, X28)

**Where both markers are drawn (lead decision; `adrs.md` X2).**
- The connector sends each marker as a **work XY**: the entry's travel target (`entry_points[].at`) and the laser's reference point (`reference`). The app places it with the transform its page's job was written with: on a laser the job's placement and user-origin shift, on a mill the work-zero placement of the CNC session. No live offset is used, so a marker stays on the design when the workpiece moved.
- They are drawn on the **active page whose machine profile is the one whose footer opened the flow**. On any other page there is no marker, and the bar alone names the entry.
- **The limit.** If the page was edited after the job was sent (moved objects, Set origin here), or the job came from another page or app, a marker shows where this page would put that work XY, not where the held job burns. The bar's line number stays right. No warning is shown (no hint text).
- Outside the page a marker is drawn on the pasteboard, as the user-origin cross is.
- Both are drawn in the WebGL draw list, screen-constant, `aria-hidden`, not exported and not selectable, under the user-origin cross and over the drawing and the toolpath. The view never pans or zooms to them.

**The entry marker.**
- **Look.** The **target ring** of `0118` W59: a 16 px ink ring, 2 px, with a 4 px white casing and **no centre dot**. It means "where the head goes", and the entry is exactly where the head goes on Start. No new mark is invented.
- **The head ring.** While the mode is on, the head ring (with its dot) shows the live head at `Status.position` (as W59 and `3q0n` 6.7). When the head stands at the entry, the dot sits in the ring. The exception is the laser reference step (below).
- **The play bar.** While the rings show, the play bar's own head is hidden and Play pauses (W34).
- **It follows the entry.** Earlier, Later and the drag move it in the same frame as the bar's text.

**The reference marker (laser, slice 2; X27).** It shows while the laser's Workpiece step is open, at the start of the job's first burning move (`adrs.md` X11).
- **Look.** It is a registration mark:
  - a 12 px ink ring, 2 px, crossed by two 2 px ink lines 20 px long, each with a 4 px gap at the centre;
  - a 4 px white casing, like the rings;
  - the label "Reference point", 11 px `--toolbar-icon` over the `--selection-casing` casing, 10 px to the upper right (the `3q0n` 7.10 point-name style).
- **Why it differs from the other marks.**
  - It has no centre dot and an open centre, so the start of the burned path under it stays visible.
  - The cross lines through the ring tell it apart from the target ring and the head ring.
  - It is not the user-origin cross, the work-zero cross, the 8 px controller-point diamond or the 6 px own-point dot of the Jog tab, which can show at the same time.
  - When nothing has burned yet, the point is the entry itself; the reference marker is then drawn under the entry ring.
- **Finding the point on the material.**
  - The marker sits on the job's own geometry: at the start of the first shape that burned, or, for a raster image, at the first fired pixel of its first scan line.
  - The operator finds the same place on the material by the shape around it. This could be the start of that cut line or that corner of the engraved image, which the canvas shows at any zoom.
  - A light raster burn may be faint on the material. What identifies the point is the geometry around the marker on the canvas, not a mark of its own. No text is added for this (customer rule).
- **No head ring while the reference step is open (X28).**
  - The head ring is placed by the controller's current offset. On a moved workpiece it sits off the reference marker by exactly the shift, while the head is correctly over the burned point.
  - If both were drawn, an operator could jog until they meet. That confirms a shift of zero, and the job burns at the old place.
  - So the operator jogs by the material: the nozzle, the jog step, a red-dot pointer if the machine has one.
  - The head ring returns when the step is done.

**Drag (slice 5, criterion 23; X10).**
- The entry ring is a handle. Hovering it shows it in `--editor-accent` with the `grab` cursor; `grabbing` while held. The reference marker is not a handle (Later: a point the operator picks, spec Out of scope).
- While dragged, it snaps to the **nearest released entry point** at or before the proposed entry (bkdk: a candidate the connector releases for this machine now). The bar's name and line follow live.
- Several passes can start at the same XY (depth passes). The drag then takes the **latest** of them, and Earlier steps further back from there.
- Released points get **no marks of their own** (criterion 2). A drop away from any point leaves the entry where the last snap put it.
- Escape during the drag returns the entry to where the drag began.
- The drag has no keyboard form: Earlier and Later are the keyboard path.
- No History step: the entry is not a document edit.

## 7. Start (criterion 7; `0132` criterion 12 b; X11, X12)

**The Start group** is the Inline confirm's **Start variant**, laid into the bar's end instead of a row's place. Its parts:
- **The question**, 12 px `--toolbar-icon`: "Continue box.gcode from line 1,180 of 4,000?" (the name is cut at 40 characters, as "Start <name>"). This is Frage 391 C's form with the new verb. It follows Earlier and Later.
- **Cancel**, 76 px.
- **The action, "Continue from line 1,180"**, 160 px, in the `--armed-accent` look.

Its rules:
- **No default button.** Enter on the canvas does nothing in this bar. This is unlike the Operation bar's Enter-applies, because criterion b asks for an explicit press.
- The action ignores presses for 400 ms after it is enabled and ignores a repeated keydown (`sendArm.ts`). There is no timeout.
- When the bar wraps, the question and its two buttons wrap as one item.

**Greyed.** The action is greyed in place with the first cause that applies:
1. The machine causes of section 9, in that order. They can arise while the bar is open, for example "Connection lost" or "A job is running" from another app.
2. Then the first open step, in step order:
   - Machine: "Not homed", "Alarm", "Homing", "Position unknown";
   - Tool: "Measuring", "Tool not measured";
   - Workpiece: "Work offset changed", "Workpiece moved", "Head moved from the reference point";
   - Entry: "Stopped at a tool change".

These are states, not instructions (the W68 rule), and each one names a step that is in view to its left. "Same tool" and "Workpiece in place" never grey Start.

**The press.**
- **Before sending,** the press re-reads the last status. If a cause applies by then, nothing is sent. The connector checks rules a to d again anyway.
- **What it sends:** `ContinueJob` with the entry line and the confirmations of the open flow (`adrs.md` X4). On a laser after a reference confirm it carries the head's machine XY, and the connector writes the shifted offset (criterion 25). The bar shows nothing about the write beyond the shift in the Workpiece group: it is part of Start.
- **While waiting:** the action is busy (`LoaderCircle`, `aria-busy`) until the answer arrives, or 5 s pass ("Timed out").
- **Accepted:**
  - The bar and the markers close. The row leaves the list with the next push, and the job block shows the job.
  - The focus goes to **Stop** in the toolbar (W72 kept), because the head moves next.
- **Refused:**
  - The bar stays open. The refusal reads once in the job block's failure line as an alert (the W71 place), in the connector's words, for example "Head moved from the reference point".
  - The steps re-read the status, so a refusal such as "Work offset changed" shows its step again.
  - The focus stays on the action, or on the step that came back.

**Laser safety notice due (`bjx3`; X12).** The checklist cannot sit in a 36 px bar.
- **Where it goes.** While the notice is due, the Start step is the `bjx3` 13.3 block in the Job list's interrupted-row place, from the moment the flow opens. It holds the Continue question, the checklist, the tick, Cancel and **"Confirm and start"**.
- **The bar** ends with Cancel only, so there is never a second confirm.
- **Greyed.** "Confirm and start" is greyed with the same causes as the action above.
- **Cost:** one press more than without the notice (the tick).
- Everything else in 13.3 stays: at most two waiting rows show, Stop stays in view, and Cancel in either place closes both.

## 8. While the flow waits on the machine

| Phase | Bar | Footer | Stop |
|---|---|---|---|
| Homing (this app's Home, or another app's) | Machine group "Homing", Home busy; Earlier, Later and Cancel stay enabled; the action greyed "Homing" | state line "Homing", toolbar Home busy (as built) | enabled, never asks |
| Unlocking (slice 4) | Unlock busy until the alarm clears | as built | enabled |
| Measuring (slice 3; section 11) | Tool group mirrors the current row: label, glyph, its button; "2 of 5" 12 px muted | the measurement's rows in the guide's place, heading "Tool measurement" | enabled |
| Probe did not touch (`Probed` without a contact) | Tool group failed: "Probe did not touch" + **Retry probe** | the guide's failure block look (`3q0n` 11.7) | enabled |
| Stop, an alarm or a lost connection during a measurement (criterion 19) | the measurement result is discarded and the measurement **starts again** at its first row; the Tool group shows that row. It never falls back to "Same tool", because the spindle now holds the new tool. Done steps stay done unless the status unproves them (an alarm: Machine comes back) | the rows reset to the first | |
| Sending the continue | the action busy | as built | enabled |
| Connection lost | steps keep their state; Home, Unlock, the step buttons and the action greyed "Connection lost"; the mode stays (reconnect resumes it) | "Connection lost" | |
| Moving to the entry, running | the bar is closed | "Moving to line 1,180", "Running from line 1,180", "Completed, lines 1,180 to 4,000" (W73, unchanged) | enabled |

**Where the measurement rows come from (lead decision; `adrs.md` X7).** The rows are app state of the flow. They are built from the answers to the existing commands: `Probed { contact }` for "Probe touched" and "Probe did not touch", and `PointsWritten` for "Work Z set". They do not come from `Status.change`. The guide's row component is reused for the look only.

- **Stop before the entry is reached** (criterion 8): the entry returns to the list unchanged (W74).
  - The app that pressed Stop shows no line.
  - Other apps show **"Not started: Continue from line 1,180"** (muted) until the next state change. This replaces "Not started: Restart from line 1,234".
  - Continue job is enabled again at once. A reset that keeps homed since connect asks for nothing new.
- **Stop after the entry:** as W74 and Frage 390 C. The job becomes the interrupted row again. A shifted laser offset stays (criterion 26), so a second Continue job asks nothing new about the workpiece.
- **No success notice anywhere.** A step's done form, the closing bar and the job block are the answers. No "Homed" toast, no "Continued", no notice when the shifted offset is written or restored (criterion 26 keeps the existing W9 Notice for a shift left behind).

## 9. Continue job's causes (rewrites W68; X13)

Continue job is greyed in place: `aria-disabled`, 40 %, reached by Left and Right in the row, two-line tooltip "Continue job" / cause, sr-only description. The first cause that applies wins.

A state that one press in the flow clears is **no longer a cause**. It becomes a step:
- "Not homed" and "Alarm" on a machine that homes;
- "Work offset changed" from slice 2;
- the unknown position of a machine without homing from slice 4.

1. "Connection lost" and the status-read text.
2. The NoController text.
3. From the job text and the stop:
   - "Starts at the head position" (a `G91` job);
   - "Cannot rebuild the state before line 1,234: <word>" (rule d, when no entry at or before the proposal can be rebuilt);
   - **slices 1 and 2 only:** "Stopped at a tool change" (criterion 3; from slice 3 it is the Tool step);
   - **slice 4, a mill without homing:** "Retract height unknown" (criterion 21).
4. The machine is busy: "Homing", "Jogging", "Framing", "A job is running", the waiting texts, "Sending", "Another job is ready".
5. "Controller state: <word>" (Door, Check, Sleep).
6. "Laser mode is off ($32=0)" (laser jobs).
7. "No position from the machine".
8. **Slice 1 only:** "Work offset changed". It becomes the Workpiece step in slice 2.
9. **Slices 1 to 3 only, on a machine that cannot home:** "Not homed" and "Alarm". They become the slice 4 Machine step.

**Removed:**
- "Restart is not available for mill jobs yet". Slice 1 is the mill.
- "start the job over" for a sensor job (slice 3, criterion 16).

## 10. Keyboard and focus (X14)

- **In the row:** as W76. Left and Right reach Continue job; Enter or Space toggles it (key down, repeat ignored). No key in the row starts the machine. No shortcut, no global chord.
- **Opening moves the focus into the bar** (the Operation bar rule), to the first of:
  1. the first open step's first button;
  2. Earlier (mill);
  3. Cancel.
  
  It never goes to New tool or Workpiece moved, because their steps are done. It never goes to the action, so Enter or Space at once never starts the machine. The laser's common case opens on Cancel, the mill's on Earlier.
- **Tab order in the bar:** left to right, the groups in step order (New tool and Workpiece moved included), then Cancel, then the action. Greyed controls keep their stop.
- **New tool or Workpiece moved pressed:** the focus stays on the control that took the button's place (section 2), behind its 400 ms guard.
- **A step finishing:** the focus goes to the next open step's first button, else to Earlier (mill), else to Cancel. It never goes to the action.
- **A busy button keeps the focus** (Home during homing, Measure during the probe). A cause change never moves the focus.
- **Escape**, in the Escape cascade: after a field's or a drag's own Escape, and before the selection clears (as `0118` W64 and Pick mode). It ends the mode and puts the focus on Continue job in the row.
- **Mouse presses** in the bar keep the focus in the bar.
- **The Machine pane:** opening it with the toolbar's Jog, to set the zero or to jog to the reference point, leaves the mode on. The pane's own focus rules apply (`3q0n` 0.6). Closing the pane returns the focus as built. The bar is still there.
- **At 800 x 600** the Machine pane opens full (`3q0n` 0.7). While the operator jogs, the canvas, the bar and the markers are hidden. The mode stays on, and closing the pane brings them back. The footer and Stop stay in view in the panel.
- **Narrow canvas:** the bar wraps by whole groups (the Operation bar rule). The Start group (question, Cancel, action) is one group, and no group scrolls sideways.

## 11. Workpiece and Tool in detail (slices 2, 3)

**Workpiece on a mill (criteria 11 to 13, 15; X15, X16).**
- **The changed axes.** After the open word, only the axes that changed show, each as "X 10.000 → 12.500" (12 px tabular `--panel-muted-fg`, minus as U+2212, the old value first).
  - The accessible description and the tooltip give all axes, old and new, so the step shows the old and new offset (criterion 11).
  - With an unknown position on a machine without homing, no values show, because nothing was measured.
- **Setting the zero again** happens where it is set today: the toolbar's **Jog** opens the Machine pane on Jog (`3q0n` 6.1), with **Zero X Y**, **Zero Z** and **Set work zero here** (7.6). The bar has no copy of the axis line and no Jog button. The tool-change guide works the same way (`3q0n` 11.1), so consistency replaces a hint. When the offset changes, the shown values follow it live.
- **The confirm: "Workpiece is set up".** One press, with the 400 ms guard, in the tool-change Confirm look (primary, `Check`). It is not an armed double press, so that criterion 24's "one press for each confirmation" holds. The confirmed offset goes with Start (`ContinueJob.workpiece`) and into `admin.log` with old and new (criterion 12).
- **A later change.** A change of the offset after the confirm clears it, and the step returns open (criterion 15).
- **The flow's own measurement is not a change (X25; `adrs.md` X6, X11 rule a).**
  - In scenarios A, B and D, a new tool writes the work Z offset itself: Zero Z in the Jog tab for A, the row "Work Z set" for B and D. Scenario C writes no offset.
  - A Z offset written by this flow's measurement becomes the new reference for Z. From then on the Workpiece comparison covers X and Y only, and Z only while no measurement has run in this flow.
  - So a new tool never asks "Workpiece is set up", and the counts of section 3 hold. The connector applies the same rule at Start (`tool: measured`).
- **Not shown** when the offset is unchanged and the machine is proven (criterion 13).

**Workpiece on a laser (criteria 14, 15, 20, 21, 25, 26; X16, X27, X28; `adrs.md` X11).**
- **At the opening:** done, "Workpiece in place", with **Workpiece moved** beside it. Nothing is asked.
- **Open.** The step opens:
  - on a press of **Workpiece moved**: word "Workpiece moved";
  - by itself when the controller's work offset differs from the stored one: "Work offset changed", with the changed axes as on a mill;
  - by itself on a laser without homing after a break: "Position unknown" (slice 4).
  
  While it is open, the reference marker shows (section 6) and Start is greyed with the step's word.
- **Jogging to it** happens in the Jog tab, as on a mill: the bar has no jog control and no copy of the position.
- **The confirm: "Head is on the point" (X16).**
  - The label states what the press vouches for, so no hint line is needed. "The point" is the one the canvas marks with "Reference point". Accessible name "Confirm: the head is on the reference point".
  - One press, with the 400 ms guard, in the tool-change Confirm look (primary, `Check`), not armed.
  - The press takes the head's machine XY from the last status. Start sends it as `ContinueJob.reference`.
- **Done:** `Check` "Reference set", then the shift the connector will write, in the changed-axes form: "X 0.000 → 1.240, Y 0.000 → −0.380" (old offset → new offset, X and Y only). Within 0.01 mm on both axes it reads "Reference set" alone, and nothing is written. There is no button beside it.
- **Cleared (criterion 15).** The confirm is cleared and the step returns open:
  - when the head moves more than 0.01 mm from where it was confirmed, with the word **"Head moved from the reference point"**;
  - when the offset changes, with "Work offset changed".
  
  The connector refuses with the same words if the head moved between the last status and the press.
- **What it is not:** the page's user origin and Set origin here are untouched (`adrs.md` X11). No rotation is corrected; one point proves a shift (spec Out of scope).
- **The write and its restore** (criteria 25, 26) have no UI of their own. The shift reads in the done form before Start, and `admin.log` keeps old and new. A shift left on the controller after a removal while busy shows the existing W9 Notice.

**Tool on a mill (criteria 16 to 19; X17, X18, X30).**
- **At the opening:** done, "Same tool", with **New tool** beside it (Frage d3et B). Start does not wait for it. A sensor job's stored length is written back by the connector at Start, so Same tool needs no measurement there either.
- **New tool** starts the measurement of the machine's scenario (`3q0n` slice 7). The press stands for the guide's "Tool is in": the operator has just changed it.
- **Open by itself** (no Same tool form):
  - **Stopped at a tool change** (slice 3): "Stopped at a tool change" with **New tool**. Same tool releases no entry there (criterion 16), so the step cannot show as done.
  - **A sensor job without a stored tool length** (criterion 17): "Tool not measured" with **Measure**, which runs scenario C's measurement.
- **The rows** use the row component of `3q0n` 11.2 (the same texts and chips). They show in the footer, in the guide's place, under the heading **"Tool measurement"** (no "1 of 2", no "T1 → T2"). The bar mirrors only the **current** row: its glyph, its label and its one button. The rows are the flow's app state (section 8).
- **One command, two places.** The bar's Confirm, Measure and Retry probe do what the footer row's buttons do, with one implementation.
- **The rows a measurement has**, outside a change, with the existing commands only (`adrs.md` X7):

  | Scenario | Rows | What the presses send |
  |---|---|---|
  | A (manual) | "Z is set" | nothing; the operator zeroes Z in the Jog tab (`SetZero` Z) before the confirm |
  | C (fixed sensor) | "Measure the tool", then "Probe touched" | Measure: `MovePath` to the description's sensor position, one `Probe` leg; the connector writes the length at Start |
  | B, D (plate) | "Probe clip is on the tool", "Plate is in place", "Measure the tool", then "Probe touched", "Work Z set", "Probe clip is off" | Measure: `MovePath` to a stored plate position if the description has one (else the head stays where the operator jogged it), one `Probe` leg, then `SetPoint` Z = the plate thickness |

  The change-hold rows 1 to 6 and Release are left out: the job is not held at a change, and Start is the release. Scenario C has no "Length stored" row, because the length is written at Start.
- **Done:** "Tool measured" once the last row is done. There is no button beside it. To measure once more, the operator presses Cancel and Continue job again (X29).
- **Stop during a measurement:** the measurement starts again at its first row (section 8, criterion 19).
- **Not shown** on a laser or a job without a tool (criterion 18).
- **No description** (no tool-change scenario stored for the machine): **New tool** runs scenario A ("Z is set"), the 5r7c "as today" rule.

## 12. Accessibility

- **The bar:** `role="toolbar"`, named "Continue box.gcode".
- **Groups:** each step group is a `role="group"` named by the step ("Machine", "Tool", "Workpiece", "Entry", "Start"), and its state word is in the group's description. A done-with-a-button group's description is its done word ("Same tool", "Workpiece in place"); its button is a normal control.
- **Workpiece on a laser:** while open, the group's description also gives the point: "Reference point X 12.000, Y 40.000" (work coordinates). The marker itself is `aria-hidden`.
- **Done steps** are plain text in the group, not controls.
- **The action:** accessible name "Continue box.gcode from line 1,180", `aria-disabled` with its cause, `aria-busy` while sending.
- **Live (one sr-only polite region of the bar):**
  - the entry after an Earlier, Later or drag ("Pass 2 of 5, Pocket 2, line 1,020");
  - a step that comes back ("Work offset changed", "Head moved from the reference point").
  
  The footer's regions keep saying the machine's states as built ("Homing" and the state after it, W7). The measurement rows are announced as the guide's rows are (`3q0n` 11.8), fed from the flow's row state instead of `Status.change`. Nothing is said twice.
- **Not live:** a step turning done (the next focus and the visible tick carry it), the markers, the head ring.
- **Not colour alone:** steps have a glyph and a word, the markers have shapes and the reference marker a label, greyed controls have names and causes.
- **Contrast:** existing tokens only (`--armed-accent` label 4.5:1 on white, `--destructive` 4.8:1, `--panel-muted-fg` 5.0:1).
- **Hit targets:** 28 px, 36 coarse.

## 13. Question for the customer (answered)

**Frage d3et (K0X2-SAMETOOL): Does Continue job ask "Same tool?" every time on a mill?**

**Answered B** (customer 2026-12-17, against the recommendation A). Designed in sections 2, 3 and 11 (X17, X18), criteria 16, 17, 19 and 24, `adrs.md` X7. The customer accepts that forgetting New tool after a broken cutter cuts at the wrong depth. No hint text and no second question guard it. `admin.log` records "same tool" with the owner.

- **A** Yes, every time. **Same** or **New** is one press, so the common mill case is 3 presses (Continue job, Same, Continue). A new tool is never run with the old tool's length.
- **B** No question. The Tool step shows "Same tool" as done, with a **New tool** button beside it for the case where the tool was changed. The common case is 2 presses, as on a laser. Forgetting to press New after a broken cutter cuts with a wrong length (into the work or into air).
- **C** Ask only when the stop was an alarm, a reset or a lost controller, not after a plain Stop. Two presses after a Stop. This depends on the stop cause being stored.

Recommendation was **A**; default if unanswered was **A**.

## 14. Decisions for veto (Proposal)

- **X1** Continue job takes Restart's place, glyph `ListRestart`, as a toggle with `aria-pressed`; owner only.
- **X2** The flow is a canvas mode: the Continue bar replaces the tool's bar (the Operation bar), and the markers sit on the canvas. Nothing opens in the footer except the `bjx3` checklist and the tool measurement rows in the guide's place.
- **X3** The mode ends on Cancel, Escape, a second press, a tool pick, leaving the Operations tab and the row leaving. It does not end on a page change, the Machine pane, Stop, an alarm or a lost connection.
- **X4** A proven Machine or mill Workpiece step is not shown. A step open at the opening stays in place, done or not, to the end.
- **X5** Steps use the tool-change guide's glyphs (disc, spinner, `Check`, `TriangleAlert`). Buttons have a 400 ms guard.
- **X6** Without homing: "Position unknown", then "Position is your word" with the You chip and no tick.
- **X7** On a mill, Earlier and Later are `StepBack` and `StepForward` with words, and are never greyed by the machine's state. A job without a map has no Earlier or Later. Every entry is named "Pass k of n, <operation>".
- **X8** A laser has no Entry group; the question names the line.
- **X9** The entry marker is the W59 target ring at the entry's travel target. It comes as work XY and the app places it with the page's job transform, on the active page of the footer's machine profile. The live head ring shows with it.
- **X10** Slice 5: the entry ring drags and snaps to the nearest released point. At one XY the latest pass wins. No candidate marks.
- **X11** The Start group is the Inline confirm Start variant in the bar: "Continue <name> from line <n> of <total>?", Cancel, "Continue from line <n>". Enter does not start. The focus goes to Stop after an accept.
- **X12** With the `bjx3` notice due, Start is the 13.3 block in the row's place from the opening.
- **X13** The W68 rewrite: states one press in the flow clears become steps, not causes.
- **X14** Opening focuses the first open step, never a done step's button and never the action. Escape returns the focus to Continue job.
- **X15** The Workpiece step shows only the changed axes, old → new. The zero is set, and the head jogged, in the Jog tab, with no copy in the bar.
- **X16** The workpiece confirms are one guarded press, not armed: "Workpiece is set up" on a mill, "Head is on the point" on a laser, done "Reference set" with the shift.
- **X17** Tool measurement reuses the guide's row look in the footer under "Tool measurement"; the bar mirrors the current row. The rows are app state from `Probed` and `PointsWritten`.
- **X18** New tool stands for "Tool is in". A measurement has no change-hold rows and no Release. A Stop during it restarts it.
- **X19** "Not started: Continue from line <n>" replaces the Restart line in other apps.
- **X20** The Machine step ships in slice 1 (Home, Alarm), so the most common stop (emergency stop, then Alarm) is not greyed.
- **X21** Machine and Workpiece are told apart this way: a changed **position** is the Machine step (rule a); a changed **offset** is the Workpiece step.
- **X22** Confirmations live with the open flow; a reopen asks again.
- **X23** No mark for the stretch that is cut again; the pass name in the bar carries it.
- **X24** State lines during the run keep the line numbers (W73 unchanged).
- **X25** A Z offset written by the flow's own tool measurement is the new Z reference, not a workpiece change.
- **X26** Mill Tool and laser Workpiece show as done with a button beside them. The control the open step needs replaces the button in place, behind the 400 ms guard.
- **X27** The reference marker is a registration mark (ring crossed by two lines with an open centre) labelled "Reference point". It comes as work XY and is placed like the entry marker.
- **X28** No head ring while the laser reference step is open, so nobody jogs the ring onto the marker and confirms a zero shift.
- **X29** A New tool or Workpiece moved press is kept for the interrupted entry until Start or the entry leaves. A reopen opens the step again, and a measurement starts at its first row.
- **X30** After a stop at a tool change (slice 3), the Tool step opens by itself with New tool. The Entry group reads "Stopped at a tool change" with Earlier and Later greyed until the measurement is done.
- **X31** Start's greyed cause for a pressed Workpiece moved is "Workpiece moved" (section 17, item 1).

## 15. Slices: which notes apply

| Slice | Notes | Not yet |
|---|---|---|
| **1** (mill entry, laser exact, replaces Restart) | 1 (X1 to X3); 2 with Machine (homing machine), Entry and Start only; 3 rows "nothing changed" and "after an emergency stop"; 5 without the tool-change row; 6 entry marker without the drag; 7; 8 rows Homing, Sending, Connection lost, Moving and running; 9 with items 3 ("Stopped at a tool change"), 8 and 9; 10; 12; 16 | Workpiece ("Work offset changed" stays cause 8); Tool; the laser reference; the machine without homing (cause 9); the drag |
| **2** (workpiece) | adds the mill Workpiece and the **laser reference step**: the Workpiece rows of 2, 3 rows "work offset changed" and "workpiece moved", 6 the reference marker and X28, 11 both Workpiece parts, 17 item 1; X26 for the laser; removes cause 8 | the laser without homing (its reference step opens by itself in slice 4) |
| **3** (tool) | adds the Tool rows of 2, the tool rows of 3, 5 the tool-change row, 8 Measuring rows, 11 Tool, X25, X26 for the mill, X29, X30; Frage d3et B; removes "Stopped at a tool change" as a cause and "start the job over" | |
| **4** (no limit switches) | adds 4, the Machine-without-homing row of 2, 3 rows "no limit switches"; the laser's reference step opening on an unknown position; "Retract height unknown"; removes cause 9 | |
| **5** (threads, drag, count) | adds the drag (6, X10), the barred-block rules of 5 for the drag; the press counts of 3 become tests | |

Slice 1 builds alone. Its bar is at most Machine, Entry and Start. Every other step's state is still a cause of the button, as today.

## 16. What is removed with Restart from line, and what changes

- **Code:** `RestartConfirm.tsx` goes, and the `JobList` confirm state (`confirm`, `cancelRestart`, `focusRestart`) with it. `RestartButton` becomes the Continue job toggle. `restartCause` becomes the section 9 order. In `lib/jobList.ts`, `restartLabel`, `restartName` and `restartQuestion` give way to the Continue texts. The dead code goes in the same PR (customer rule).
- **Texts removed:**
  - "Restart from line <n>";
  - "Restart <name> from line <n>";
  - "Restart <name> from line <n> of <total>?";
  - "Restart from line <n>" as the action;
  - "Not started: Restart from line <n>";
  - "Restart is not available for mill jobs yet";
  - "start the job over" (slice 3);
  - "Confirm and start from line <n>" as the checklist's accessible name, which becomes "Confirm and start: continue from line <n>".
- **Texts added:**
  - "Continue job", "Continue <name>", "Continue <name> from line <n> of <total>?", "Continue from line <n>", "Not started: Continue from line <n>";
  - Machine step: "Not homed", "Alarm", "Homing", "Homed", "Position unknown", "Position is your word";
  - Tool step: "Same tool", "New tool", "Tool measured", "Tool measurement", "Measure", "Stopped at a tool change";
  - Workpiece step: "Work offset changed", "Workpiece is set up", "Workpiece set up", "Workpiece in place", "Workpiece moved", "Head is on the point", "Confirm: the head is on the reference point", "Reference set", "Head moved from the reference point", "Reference point" (the marker's label);
  - entry words: "Pass <k> of <n>, <operation>", "line <n>", "Line <n> of <total>", "Earlier", "Later", "Earlier entry", "Later entry", "At the start of the job", "At the first cut of this tool", "At the proposed entry";
  - action causes: "Measuring", "Tool not measured";
  - Continue job causes: "Stopped at a tool change", "Retract height unknown".
- **Not used** (they were in the first draft of these notes): "Same tool?", "Same", "New", "Tool not answered", "Zero is the same point", "Same zero point", "Start of <operation>", "Start of the job", "Length stored".
- **Notes amended:**
  - `0118` W67 (name and toggle), W68 (section 9), W69, W70, W76 and W77 (the in-row confirm is gone; the Start group is in the bar), W71 (the busy state is on the bar's action), W74 (the Not started text), W78 (the markers);
  - `0132` section 11 (the row's actions and texts);
  - `bjx3` 13.3 (the Continue sentence in the block).
- **Design-system rows (land with the build):**
  - "Operation bar" gains the variant **Continue bar**: step groups, a done step with a button beside it, Entry, and the Start variant at its end with no Enter-applies.
  - "Inline confirm", Start variant: "Used by: Restart from line" becomes "the Continue bar (Continue job)".
  - "Job list (`0132`)": Continue job replaces Restart.
  - "Machine controls": the checklist place for Continue, and the tool measurement rows outside a change.
  - The target ring is now also the Continue entry marker.
  - New row **Reference marker** (section 6, X27).
  - No new token.

## 17. For the product owner and the architect

Settled since the first draft:
- The Machine step on a changed position, the Workpiece step on a changed offset: criteria 11 and 13 (X21).
- One guarded press for each confirm: criteria 12 and 14.
- "Not homed" and "Alarm" as the slice 1 Machine step: criterion 1.
- The marker arrives as work XY and the app places it: criterion 2 and `adrs.md` X2 (section 6).
- The laser step without explanatory text: criterion 14.
- "Tool not measured": criterion 17.
- The drag in slice 5: the spec's flow step 4.
- The list entry: `adrs.md` X2 (`entry_points`, `reference`).
- The continue request: X4 (`ContinueJob`).
- A measurement outside a change: X7 (existing commands; rows from `Probed` and `PointsWritten`).
- "Cannot home": X8 (`$22=0`).
- The flow's own Z: X6 and X11 rule a.
- The laser re-zero trap: X11 (the reference point).

Still open, none of them a customer question:
1. **PO, criterion 14, the greyed cause after Workpiece moved.** The criterion names only "Work offset changed" or "Position unknown". After a press on Workpiece moved with the offset unchanged, neither is true. These notes use **"Workpiece moved"** (X31). Please add it to the criterion's parenthesis.
2. **PO, criteria 16 and 17, slice 3 opening states.** After a stop at a tool change, the Tool step opens by itself with New tool, and the Entry group waits with "Stopped at a tool change" (X30). A sensor job without a stored length opens with Measure. Please add the first to criterion 16 if you want it tested.
3. **Architect, scenario A's "Z is set".** The connector accepts `tool: measured` only after a Z write since the interruption (X7). The bar's "Z is set" is never greyed, because the app cannot see a Zero Z done before the flow opened. A missing write is therefore a refusal at Start: please word it as a state ("Z not set since the stop"). The Tool step then returns to "Z is set".
4. **Architect, the head ring during the reference step (X28).** The head ring is not drawn while that step is open. This is app state only and needs nothing from the connector.

## Links

- Spec: [specification.md](specification.md); architecture: [adrs.md](adrs.md) (X2, X4, X7, X8, X11, "Lead decisions").
- Notes: `specs/0118-machine-control/ux-notes.md` (2e), `specs/0132-connector-job-queue/ux-notes.md` (11), `specs/3q0n-machine-setup-and-jog/ux-notes.md` (6, 7, 11), `specs/bjx3-safety-notices/ux-notes.md` (13.3).
- Code: `frontend/src/components/panel/JobList.tsx`, `RestartConfirm.tsx`, `SafetyChecklist.tsx`, `ToolChangeGuide.tsx`, `MachineToolbar.tsx`, `frontend/src/components/CropBar.tsx`, `SimplifyBar.tsx`, `frontend/src/lib/machineControls.ts`, `frontend/src/lib/jobList.ts`.
