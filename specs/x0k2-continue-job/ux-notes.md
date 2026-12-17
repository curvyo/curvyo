# x0k2 Continue job: UX notes

ux-engineer, 2026-12-17. These notes cover criteria 1 to 24 of `specification.md` and the customer's answers of 2026-12-17: Frage nwj8 A (the one-line meaning), ckph A (Continue job replaces Restart from line, one button) and 7hac A (without limit switches the operator sets the work zero again and confirms it).

They were checked against:
- `specs/0118-machine-control/ux-notes.md`: W1 and W2 (the footer, the toolbar never moves), W7, W13, W33, W34, W59 (head ring and target ring), and the 2e addendum W65 to W78.
- `specs/0132-connector-job-queue/ux-notes.md`: sections 2, 3, 6, 11.
- `specs/3q0n-machine-setup-and-jog/ux-notes.md`: 0.6, 6.1, 6.7, 7.6, 7.10, and 11.3 to 11.9 (the tool-change guide).
- `specs/bjx3-safety-notices/ux-notes.md` 13.3 (the checklist in place of the Restart confirm).
- `docs/design-system.md` rows "Operation bar", "Inline confirm" (Start variant), "Armed action", "List row", and the conventions "No notice after a success", "No operating tips", "Bar overflow".
- The built `JobList.tsx`, `RestartConfirm.tsx`, `SafetyChecklist.tsx`, `ToolChangeGuide.tsx`, `MachineToolbar.tsx`, `CropBar.tsx`, `SimplifyBar.tsx` and `lib/machineControls.ts` (`homeButton`, `restartCause`), `lib/jobList.ts`.

Customer rules applied:
- An operation is a tool with a bar and a canvas handle, never a panel section that pops up.
- Nothing moves Stop under the pointer.
- No hint or tip texts. No success notices; a notice only for a failure or something to act on.
- Inline armed confirms, no dialogs. No dropdown icons.
- Permit over refuse. Every text English.

Examples: owner app `Laptop`, member `Phone`, jobs `sign.gcode` (laser, 4,000 lines) and `box.gcode` (mill, 4,000 lines; interrupted in pass 3 of the operation "Pocket 2").

Choices marked **(Proposal)** are vetoable at the demo; section 14 lists them as X1 to X25. One question for the customer: Frage d3et (section 13).

## 1. Where it lives and how it opens (criteria 1, 2)

**Entry: the interrupted row (X1).** **Continue job** takes the place of Restart from line in the interrupted row of the Job list (`0132` section 11, W65, W67): the same 28 px symbol button (36 coarse), the same column left of Remove, owner only, absent for a member (drawn, not greyed). It keeps the glyph `ListRestart`, so the button an owner already knows stays where it was.
- Name and tooltip: **"Continue job"**.
- Accessible name: "Continue sign.gcode".
- It is a **toggle**: `aria-pressed` true while its flow is open, in the pressed look (`--toolbar-icon-active-bg` / `-fg`, like the Jog toggle). A second press closes the flow without sending.
- Greyed in place with its cause, by the order of section 9.
- The row itself is unchanged (W65: name, "Interrupted at line 1,234" or "near line", counts line).

**The flow is a tool: the Continue bar and the entry marker (X2).**
- **Opening.** A press on Continue job puts the canvas into the **Continue job mode**, the way an Adjustments Crop row opens the Crop bar (`CropBar.tsx`). The tool's bar is replaced by the **Continue bar**: the design-system "Operation bar" (the same pill, 36 px rows, whole items wrap, `role="toolbar"` named by the operation, no visible title). The canvas gets the **entry marker** (section 6).
- **Nothing opens in the panel.** The Job list row stays as it is, with its button pressed. No block replaces the row and the footer does not change height, with one exception: the laser safety checklist when it is due (section 7).
- **Stop.** Stop, Home, the job block and the state line stay in the Machine controls footer, so the toolbar never moves (W2) and Stop is in view the whole time.
- **One flow per app.** Another owner app has its own flow.

**What ends the mode (X3).** Each of these closes the mode without sending:
- Cancel in the bar; Escape (section 10); a second press on Continue job;
- picking a tool in the rail or by its letter;
- leaving the Operations tab or collapsing the panel, because the footer with Stop must stay in view while the flow can start the machine (the W1 reason);
- the interrupted row leaving the list: removed, or continued by another owner app.

Nothing that is already done is undone: a finished Home stays a fact of the machine. Reopening asks again only what is still unproven (section 2). Confirmations belong to the open flow and are asked again after a reopen; each one costs one press.

The mode does **not** end on:
- a page change (the marker follows the active page, section 6);
- opening the Machine pane;
- Stop, an alarm or a lost connection. The steps follow the status (section 8). Ending would only make the operator press Continue job again.

## 2. The steps and how a proven step is shown (criteria 1, 13, 22, 24)

The bar reads left to right in the spec's order: **Machine**, **Tool**, **Workpiece**, **Entry**, **Start**. Each is a group of the bar, with the bar's 1 px divider between groups.

**Which steps show (X4).**
- A step that is already proven when the flow opens is **not shown at all**: no tick, no word, no space.
- A step that was open at the opening **stays in its place to the end**. When it is done it turns into its done form: `Check` 16 px and a short past word. So no control to its right moves under the pointer.
- A step can **come back** after it was proven, for example when the offset changes again (criterion 15) or an alarm drops the homing. It is then inserted at its place in the order, and the groups to its right move. This is the one case where they move: it is rare, and it answers a change on the machine.
- **Entry** is shown only on a mill (section 5). **Start** is always shown.

**The common case.** Stopped, then homed or still at the same position, nothing changed:
- laser: the bar is the Start group alone;
- mill: the Tool question (Frage d3et), then Entry, then Start.

**Step look (X5).** This is the tool-change guide's state vocabulary (`3q0n` 11.4), so a state reads the same in both places.

| State | Lead glyph (16 px) | Word | Control |
|---|---|---|---|
| Open, waiting for you | 8 px disc `--editor-accent` | the state (table below), 12 px `--toolbar-icon` | the step's button(s) |
| Working (the machine is on it) | `LoaderCircle` `motion-safe:animate-spin` | "Homing", "Measuring", the guide row's label | the busy button keeps its place |
| Done | `Check` `--toolbar-icon` | past word (table below), 12 px `--panel-muted-fg` | none |
| Failed | `TriangleAlert` `--destructive` | the failure, 12 px `--destructive` | the button that clears it |

Bar buttons are the bar's text buttons (`Button size="bar"`, secondary, 28 px, 36 coarse). Each one ignores presses for 400 ms after it appears (`CONFIRM_GUARD_MS`), so a double press never answers two steps.

| Step | Shown when | Open word, controls | Done word |
|---|---|---|---|
| **Machine**, a machine that homes | not homed since the interruption **and** the machine position differs from the stored one by more than 0.01 mm (rule a, Frage 390 C), or Alarm | "Not homed" or "Alarm"; **Home** (`House` + "Home") | "Homed" |
| **Machine**, no homing (slice 4) | the controller was reset, lost power or alarmed since the stop (criterion 20) | "Position unknown", no control (the Workpiece step proves it); in Alarm "Alarm" + **Unlock** (`LockOpen` + "Unlock") | "Position is your word" (no tick, section 4) |
| **Tool** (slice 3, mill) | always on a mill job with a tool (Frage d3et A) | "Same tool?"; **Same**, **New** | "Same tool", "Tool measured" |
| **Workpiece** (slice 2) | the work offset differs from the stored one; on a machine without homing, also when the position is unknown | "Work offset changed" or "Position unknown", then the changed axes; **Workpiece is set up** (mill) or **Zero is the same point** (laser) | "Workpiece set up", "Same zero point" |
| **Entry** (mill) | always on a mill | the entry's name and line; **Earlier**, **Later** | (no done form; it is a choice) |
| **Start** | always | the question; **Cancel**, the action | (the bar closes) |

**Home in the bar** is the footer's Home: the same command (`model.command("home")`) and the same `homeButton` cause. Pressing it is one press. While the status reports Homing, the group shows "Homing" with the button busy, and the footer's Home is busy too (`0118` section 4). The bar never homes by itself.

## 3. Press counts (criterion 24)

The flow's presses are counted from the Continue job press up to and including the press that starts the machine. Not counted: presses in the Jog tab (jogging, Zero X Y, Set work zero here). That is the operator's own setup work, as in criterion 24.

| Case | Laser | Mill (Frage d3et A) |
|---|---|---|
| Stopped, nothing changed, homed or same position | **2**: Continue job, Continue from line | **3**: Continue job, Same, Continue from line |
| After an emergency stop or a reset (Alarm, not homed) | 3 (+ Home) | 4 (+ Home) |
| Workpiece set up again (offset changed), homed | 3 (+ Zero is the same point) | 4 (+ Workpiece is set up) |
| New tool, scenario A (manual, Z is set) | none | 4: Continue job, New, Confirm "Z is set", Continue from line |
| New tool, scenario C (fixed sensor) | none | 4: Continue job, New, Measure, Continue from line |
| New tool, scenario B or D (plate) | none | 7: Continue job, New, Confirm "Probe clip is on the tool", Confirm "Plate is in place", Measure, Confirm "Probe clip is off", Continue from line |
| No limit switches, after a reset | 3: Continue job, Zero is the same point, Continue from line (+ Unlock in Alarm) | 4 (+ Same) |
| Each step back with Earlier | none | + 1 |
| Laser safety notice due (`bjx3`) | + 1 (the tick, section 7) | + 1 |

With Frage d3et B, every mill count without a new tool is one less: 2 in the common case.

## 4. Machine step without homing (slice 4; criteria 20 to 22; X6)

- A machine that cannot home has no Home in the bar. It also has none in the footer: the footer's Home answers "Homing is not enabled (error 5)", as built. "Cannot home" means `$22=0` in the last Settings read, or the connector's own flag (architect).
- **Connector crash, position unchanged** (Frage 7hac A): no Machine step and no Workpiece step. The machine position proves itself (Frage 390 C).
- **After a reset, a power loss or an alarm:**
  - The Machine group reads **"Position unknown"**. It has no control, because only the Workpiece step can clear it.
  - The Workpiece step is open with "Position unknown" and its confirm.
  - In Alarm, the Machine group carries **Unlock** (the footer's Unlock command) and reads "Alarm" until the alarm clears.
- **After the Workpiece confirm,** the Machine group reads **"Position is your word"** in `--toolbar-icon`, with the `3q0n` **You** chip (accessible name "You confirm") and no `Check`. Nothing on screen claims a measured position, and the connector's homed flag stays false (criterion 21). The words stay in the bar until it closes, so the operator sees on whose word Start runs.
- A machine that homes keeps the flow of section 2 unchanged (criterion 22).

## 5. Entry point (criteria 2 to 6, 10, 23)

**Mill (X7).** The Entry group:
- **Name:** "Pass 3 of Pocket 2", 12 px `--toolbar-icon`. At an operation start: "Start of Pocket 2". At the run's first line: "Start of the job".
- **Line:** 6 px after the name, "line 1,180" in 12 px `--panel-muted-fg`, tabular numbers.
- **Earlier:** `StepBack` + "Earlier". Name "Earlier entry"; tooltip "Earlier".
- **Later:** `StepForward` + "Later". Name "Later entry"; tooltip "Later".

Neither glyph is used elsewhere in Curvyo. The Play bar uses `Play` and `Pause`, and the job order uses `ArrowUp` and `ArrowDown`.

- **Earlier** goes to the previous pass start. At an operation start it goes to the previous operation's start (criterion 4). It skips every block bkdk bars: inside a tool change, a probe or a thread (criterion 5).
- **Later** goes back the same way. It never goes past the proposed entry.
- Neither press moves the machine. They are never greyed by the machine's state, so the operator can choose while homing or measuring.
- Greyed in place (bar rule: `aria-disabled`, 40 %, Tab stop and tooltip kept, cause as tooltip line 2 and description):
  - Earlier with **"At the start of the job"** (criterion 4);
  - Later with **"At the proposed entry"**.
- **A foreign file without pass or operation marks** (criterion 10): the name is "Line 1,180 of 4,000", with no pass word.
  - If the text has operation starts, Earlier steps by them.
  - If it has none, Earlier and Later are **absent**, not greyed: there is nothing to step to. Nothing is refused.
- **What the operator sees of the pass:** the ring at the pass start on the canvas (section 6), the pass's name and line in the bar, and the head ring where the head stands. There is no second mark for the stretch that is cut again (criterion 2: one mark). The pass name says what runs first.

**Laser (X8).** The laser gets **no Entry group**. The entry is the exact line of today's rule (criterion 6). There is nothing to choose, so the Start group's question alone names it: "Continue sign.gcode from line 1,234 of 4,000?". The marker still shows where the head goes.

**Threads and barred blocks (criterion 23).** The proposal, Earlier and the drag (slice 5) never land inside a barred block. When the entry would fall inside one, it is that operation's start: "Start of Thread M6".

## 6. The entry marker on the canvas (criterion 2; changes W78; X9, X10)

- **Look.** The **target ring** of `0118` W59: a 16 px ink ring, 2 px, with a 4 px white casing and **no centre dot**. It means "where the head goes", and the entry is exactly where the head goes on Start. No new mark is invented.
  - It is drawn in the WebGL draw list, screen-constant, `aria-hidden`, not exported and not selectable.
  - It is drawn under the user-origin cross and over the drawing and the toolpath.
- **The head ring.** While the mode is on, the head ring (with its dot) shows the live head at `Status.position` (as W59 and `3q0n` 6.7). When the head stands at the entry, the dot sits in the ring.
- **The play bar.** While the two rings show, the play bar's own head is hidden and Play pauses (W34).
- **Where it is drawn.** At the entry's travel target, the point the connector's move goes to (rule d), mapped to the page the way the head ring is: machine coordinates, then the origin corner, then the page.
  - It is drawn on the **active page when that page's machine profile is the one whose footer opened the flow**.
  - Any such page shows it, also when the job came from Send job... or another app. The connector knows the target; the page does not have to know line n. This removes the reason of W78.
  - On any other page there is no marker, and the bar alone names the entry.
  - Outside the page the ring is drawn on the pasteboard, as the user-origin cross is.
- **It follows the entry.** Earlier, Later and the drag move it in the same frame as the bar's text. The view never pans or zooms to it.
- **Drag (slice 5, criterion 23; X10).**
  - The ring is a handle. Hovering it shows it in `--editor-accent` with the `grab` cursor; `grabbing` while held.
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
2. Then the first open step, in step order: "Not homed", "Alarm", "Homing", "Position unknown", "Tool not answered", "Measuring", "Tool not measured", "Work offset changed".

These are states, not instructions (the W68 rule), and each one names a step that is in view to its left.

**The press.**
- **Before sending,** the press re-reads the last status. If a cause applies by then, nothing is sent. The connector checks rules a to d again anyway.
- **While waiting:** the action is busy (`LoaderCircle`, `aria-busy`) until the answer arrives, or 5 s pass ("Timed out").
- **Accepted:**
  - The bar and the marker close. The row leaves the list with the next push, and the job block shows the job.
  - The focus goes to **Stop** in the toolbar (W72 kept), because the head moves next.
- **Refused:**
  - The bar stays open. The refusal reads once in the job block's failure line as an alert (the W71 place), in the connector's words.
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
| Measuring (slice 3; section 11) | Tool group mirrors the guide's current row: label, glyph, its button; "2 of 5" 12 px muted | the tool-change guide's rows (`ToolChangeGuide`), heading "Tool measurement" | enabled |
| Probe did not touch | Tool group failed: "Probe did not touch" + **Retry probe** | the guide's failure block as built (`3q0n` 11.7) | enabled |
| Stop, an alarm or a lost connection during a measurement (criterion 19) | the measurement result is discarded; the Tool group returns to "Same tool?"; done steps stay done unless the status unproves them (an alarm: Machine comes back) | as built | |
| Sending the continue | the action busy | as built | enabled |
| Connection lost | steps keep their state; Home, Unlock and the action greyed "Connection lost"; the mode stays (reconnect resumes it) | "Connection lost" | |
| Moving to the entry, running | the bar is closed | "Moving to line 1,180", "Running from line 1,180", "Completed, lines 1,180 to 4,000" (W73, unchanged) | enabled |

- **Stop before the entry is reached** (criterion 8): the entry returns to the list unchanged (W74).
  - The app that pressed Stop shows no line.
  - Other apps show **"Not started: Continue from line 1,180"** (muted) until the next state change. This replaces "Not started: Restart from line 1,234".
  - Continue job is enabled again at once. A reset that keeps homed since connect asks for nothing new.
- **Stop after the entry:** as W74 and Frage 390 C. The job becomes the interrupted row again.
- **No success notice anywhere.** A step's done form, the closing bar and the job block are the answers. No "Homed" toast, no "Continued".

## 9. Continue job's causes (rewrites W68; X13)

Continue job is greyed in place: `aria-disabled`, 40 %, reached by Left and Right in the row, two-line tooltip "Continue job" / cause, sr-only description. The first cause that applies wins.

A state that one press in the flow clears is **no longer a cause**. It becomes a step: "Not homed" and "Alarm" on a machine that homes, "Work offset changed" from slice 2, and the unknown position of a machine without homing from slice 4.

1. "Connection lost" and the status-read text.
2. The NoController text.
3. From the job text: "Starts at the head position" (a `G91` job), "Cannot rebuild the state before line 1,234: <word>" (rule d, when no entry at or before the proposal can be rebuilt).
4. The machine is busy: "Homing", "Jogging", "Framing", "A job is running", the waiting texts, "Sending", "Another job is ready".
5. "Controller state: <word>" (Door, Check, Sleep).
6. "Laser mode is off ($32=0)" (laser jobs).
7. "No position from the machine".
8. **Slice 1 only:** "Work offset changed". It becomes the Workpiece step in slice 2.
9. **Slices 1 to 3 only, on a machine that cannot home:** "Not homed" and "Alarm". They become the slice 4 Machine step.

**Removed:** "Restart is not available for mill jobs yet". Slice 1 is the mill.

## 10. Keyboard and focus (X14)

- **In the row:** as W76. Left and Right reach Continue job; Enter or Space toggles it (key down, repeat ignored). No key in the row starts the machine. No shortcut, no global chord.
- **Opening moves the focus into the bar** (the Operation bar rule), to the first of:
  1. the first open step's first button;
  2. Earlier (mill);
  3. Cancel.
  
  It never goes to the action, so Enter or Space at once never starts the machine.
- **Tab order in the bar:** left to right, the groups in step order, then Cancel, then the action. Greyed controls keep their stop.
- **A step finishing:** the focus goes to the next open step's first button, else to Earlier (mill), else to Cancel. It never goes to the action.
- **A busy button keeps the focus** (Home during homing). A cause change never moves the focus.
- **Escape**, in the Escape cascade: after a field's or a drag's own Escape, and before the selection clears (as `0118` W64 and Pick mode). It ends the mode and puts the focus on Continue job in the row.
- **Mouse presses** in the bar keep the focus in the bar.
- **The Machine pane:** opening it with the toolbar's Jog to set the zero leaves the mode on. The pane's own focus rules apply (`3q0n` 0.6). Closing the pane returns the focus as built. The bar is still there.
- **At 800 x 600** the Machine pane opens full (`3q0n` 0.7). While the operator sets the zero, the canvas, the bar and the marker are hidden. The mode stays on, and closing the pane brings them back. The footer and Stop stay in view in the panel.
- **Narrow canvas:** the bar wraps by whole groups (the Operation bar rule). The Start group (question, Cancel, action) is one group, and no group scrolls sideways.

## 11. Workpiece and Tool in detail (slices 2, 3)

**Workpiece (criteria 11 to 15; X15, X16).**
- **The changed axes.** After the open word, only the axes that changed show, each as "X 10.000 → 12.500" (12 px tabular `--panel-muted-fg`, minus as U+2212, the old value first).
  - The accessible description and the tooltip give all axes, old and new, so the step shows the old and new offset (criterion 11).
  - With an unknown position on a machine without homing, no values show, because nothing was measured.
- **Setting the zero again** happens where it is set today: the toolbar's **Jog** opens the Machine pane on Jog (`3q0n` 6.1), with **Zero X Y**, **Zero Z** and **Set work zero here** (7.6). The bar has no copy of the axis line and no Jog button. The tool-change guide works the same way (`3q0n` 11.1), so consistency replaces a hint. When the offset changes, the shown values follow it live.
- **The confirm.**
  - The words on a mill: **"Workpiece is set up"**.
  - The words on a laser: **"Zero is the same point"** (criterion 14). The label states what the press vouches for, so no hint line is needed for the darker burn. Accessible name "Confirm: the work zero is the same point on the workpiece as before".
  - One press, with the 400 ms guard, in the tool-change Confirm look (primary, `Check`). It is not an armed double press, so that criterion 24's "one press for each confirmation" holds.
  - The press stores the old and new offset with the confirmation for `admin.log` (criterion 12).
- **A later change.** A change of the offset after the confirm clears it, and the step returns open (criterion 15).
- **The flow's own measurement is not a change (X25).**
  - In scenarios A, B and D, a new tool writes the work Z offset itself: Zero Z in the Jog tab for A, the row "Work Z set" for B and D. Scenario C writes only the tool length offset.
  - A Z offset written by this flow's measurement becomes the new reference for Z. From then on the Workpiece comparison covers X and Y only, and Z only while no measurement has run in this flow.
  - So a new tool never asks "Workpiece is set up", and the counts of section 3 hold.
  - The connector applies the same rule at Start, so rule a does not refuse it (section 17).
- **Not shown** when the offset is unchanged and the machine is proven (criterion 13).

**Tool (criteria 16 to 19; X17, X18).**
- **"Same tool?"** with **Same** and **New** (Frage d3et A).
  - **Same** is done at once: "Same tool".
  - **New** starts the measurement of the machine's scenario (`3q0n` slice 7). The press stands for the guide's "Tool is in": the operator has just changed it.
- **The rows** are the guide's rows (the row component of `3q0n` 11.2, the same texts and chips). They show in the footer's `ToolChangeGuide` under the heading **"Tool measurement"** (no "1 of 2", no "T1 → T2"). The bar mirrors only the **current** row: its glyph, its label and its one button.
- **One command, two places.** The bar's Confirm, Measure and Retry probe send what the guide's buttons send, with one implementation (D29's rule: never two different paths).
- **The rows a measurement has**, outside a change:
  - scenario A: "Z is set";
  - scenario C: "Measure the tool", then "Probe touched" and "Length stored";
  - scenarios B and D: "Probe clip is on the tool", "Plate is in place", "Measure the tool", then "Probe touched", "Work Z set", "Probe clip is off".
  
  The change-hold rows 1 to 6 and Release are left out: the job is not held at a change, and Start is the release.
- **Done:** "Tool measured" once the last row is done.
- **Not shown** on a laser or a job without a tool (criterion 18).
- **No description** (no tool-change scenario stored for the machine): **New** runs scenario A ("Z is set"), the 5r7c "as today" rule.

## 12. Accessibility

- **The bar:** `role="toolbar"`, named "Continue box.gcode".
- **Groups:** each step group is a `role="group"` named by the step ("Machine", "Tool", "Workpiece", "Entry", "Start"), and its state word is in the group's description.
- **Done steps** are plain text in the group, not controls.
- **The action:** accessible name "Continue box.gcode from line 1,180", `aria-disabled` with its cause, `aria-busy` while sending.
- **Live (one sr-only polite region of the bar):**
  - the entry after an Earlier, Later or drag ("Pass 2 of Pocket 2, line 1,020");
  - a step that comes back ("Work offset changed").
  
  The footer's regions keep saying the machine's states as built ("Homing" and the state after it, W7). The tool-change announcer keeps the measuring rows (`3q0n` 11.8). Nothing is said twice.
- **Not live:** a step turning done (the next focus and the visible tick carry it), the marker, the head ring.
- **Not colour alone:** steps have a glyph and a word, the marker has a shape, greyed controls have names and causes.
- **Contrast:** existing tokens only (`--armed-accent` label 4.5:1 on white, `--destructive` 4.8:1, `--panel-muted-fg` 5.0:1).
- **Hit targets:** 28 px, 36 coarse.

## 13. Question for the customer

**Frage d3et (K0X2-SAMETOOL): Does Continue job ask "Same tool?" every time on a mill?**
- **A** Yes, every time. **Same** or **New** is one press, so the common mill case is 3 presses (Continue job, Same, Continue). A new tool is never run with the old tool's length.
- **B** No question. The Tool step shows "Same tool" as done, with a **New tool** button beside it for the case where the tool was changed. The common case is 2 presses, as on a laser. Forgetting to press New after a broken cutter cuts with a wrong length (into the work or into air).
- **C** Ask only when the stop was an alarm, a reset or a lost controller, not after a plain Stop. Two presses after a Stop. This depends on the stop cause being stored.

Recommendation **A**. The broken cutter is the case the customer named first, and one press is cheaper than a wrong Z. Default if unanswered: **A** (criterion 16 as written).

## 14. Decisions for veto (Proposal)

- **X1** Continue job takes Restart's place, glyph `ListRestart`, as a toggle with `aria-pressed`; owner only.
- **X2** The flow is a canvas mode: the Continue bar replaces the tool's bar (the Operation bar), and the entry marker sits on the canvas. Nothing opens in the footer except the `bjx3` checklist.
- **X3** The mode ends on Cancel, Escape, a second press, a tool pick, leaving the Operations tab and the row leaving. It does not end on a page change, the Machine pane, Stop, an alarm or a lost connection.
- **X4** A step proven at the opening is never shown. A step open at the opening stays in place, done or not, to the end.
- **X5** Steps use the tool-change guide's glyphs (disc, spinner, `Check`, `TriangleAlert`). Buttons have a 400 ms guard.
- **X6** Without homing: "Position unknown", then "Position is your word" with the You chip and no tick.
- **X7** On a mill, Earlier and Later are `StepBack` and `StepForward` with words, and are never greyed by the machine's state. A file without marks has no Earlier or Later.
- **X8** A laser has no Entry group; the question names the line.
- **X9** The marker is the W59 target ring at the connector's travel target, on any active page of the same machine profile, with the live head ring.
- **X10** Slice 5: the ring drags and snaps to the nearest released point. At one XY the latest pass wins. No candidate marks.
- **X11** The Start group is the Inline confirm Start variant in the bar: "Continue <name> from line <n> of <total>?", Cancel, "Continue from line <n>". Enter does not start. The focus goes to Stop after an accept.
- **X12** With the `bjx3` notice due, Start is the 13.3 block in the row's place from the opening.
- **X13** The W68 rewrite: states one press in the flow clears become steps, not causes.
- **X14** Opening focuses the first open step, never the action. Escape returns the focus to Continue job.
- **X15** The Workpiece step shows only the changed axes, old → new. The zero is set in the Jog tab, with no copy in the bar.
- **X16** The workpiece confirm is one guarded press, not armed. A laser's label is "Zero is the same point".
- **X17** Tool measurement reuses the guide's rows in the footer under "Tool measurement"; the bar mirrors the current row.
- **X18** New stands for "Tool is in". A measurement has no change-hold rows and no Release.
- **X19** "Not started: Continue from line <n>" replaces the Restart line in other apps.
- **X20** The Machine step ships in slice 1 (Home, Alarm), so the most common stop (emergency stop, then Alarm) is not greyed.
- **X21** Machine and Workpiece are told apart this way: a changed **position** is the Machine step (rule a); a changed **offset** is the Workpiece step.
- **X22** Confirmations live with the open flow; a reopen asks again.
- **X23** No mark for the stretch that is cut again; the pass name in the bar carries it.
- **X24** State lines during the run keep the line numbers (W73 unchanged).
- **X25** A Z offset written by the flow's own tool measurement is the new Z reference, not a workpiece change.

## 15. Slices: which notes apply

| Slice | Notes | Not yet |
|---|---|---|
| **1** (mill entry, laser exact, replaces Restart) | 1 (X1 to X3); 2 with Machine (homing machine), Entry and Start only; 3 rows 1 and 2; 5; 6 without the drag; 7; 8 rows Homing, Sending, Connection lost, Moving and running; 9 with items 8 and 9; 10; 12; 16 | Workpiece ("Work offset changed" stays cause 8); Tool; the machine without homing (cause 9); the drag |
| **2** (workpiece) | adds the Workpiece rows of 2, 3 row 3, 11 Workpiece; removes cause 8 | |
| **3** (tool) | adds the Tool rows of 2, 3 rows 4 to 6, 8 Measuring rows, 11 Tool and X25; Frage d3et | |
| **4** (no limit switches) | adds 4, the Machine-without-homing row of 2, 3 row 7; removes cause 9 | |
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
  - "Confirm and start from line <n>" as the checklist's accessible name, which becomes "Confirm and start: continue from line <n>".
- **Texts added:**
  - "Continue job", "Continue <name>", "Continue <name> from line <n> of <total>?", "Continue from line <n>", "Not started: Continue from line <n>";
  - step words: "Not homed", "Alarm", "Homing", "Homed", "Position unknown", "Position is your word", "Same tool?", "Same", "New", "Same tool", "Tool measured", "Tool measurement", "Work offset changed", "Workpiece is set up", "Zero is the same point", "Workpiece set up", "Same zero point";
  - entry words: "Pass <k> of <operation>", "Start of <operation>", "Start of the job", "line <n>", "Line <n> of <total>", "Earlier", "Later", "Earlier entry", "Later entry", "At the start of the job", "At the proposed entry";
  - action causes: "Tool not answered", "Measuring", "Tool not measured".
- **Notes amended:**
  - `0118` W67 (name and toggle), W68 (section 9), W69, W70, W76 and W77 (the in-row confirm is gone; the Start group is in the bar), W71 (the busy state is on the bar's action), W74 (the Not started text), W78 (the marker);
  - `0132` section 11 (the row's actions and texts);
  - `bjx3` 13.3 (the Continue sentence in the block).
- **Design-system rows (land with the build):**
  - "Operation bar" gains the variant **Continue bar**: step groups, Entry, and the Start variant at its end with no Enter-applies.
  - "Inline confirm", Start variant: "Used by: Restart from line" becomes "the Continue bar (Continue job)".
  - "Job list (`0132`)": Continue job replaces Restart.
  - "Machine controls": the checklist place for Continue.
  - The target ring is now also the Continue entry marker.
  - No new token.

## 17. For the product owner and the architect

1. **PO, criteria 11 and 13.** "Machine position differs" is rule a's proof of the **machine**, so it opens the Machine step (Home), not the Workpiece step. On a homing machine, a Home always changes the position, so with the spec as written every Home would ask a workpiece confirm. The Workpiece step opens on a changed offset, and on a machine without homing on an unknown position (X21).
2. **PO, criterion 12, "armed".** Read it as one press with the 400 ms guard, so that criterion 24's "one for each confirmation" holds (X16).
3. **PO, criterion 1.**
   - "Not homed" and "Alarm" on a homing machine are the Machine step from slice 1, not causes (X20).
   - "Work offset changed" stays a cause in slice 1 until slice 2.
   - "Not homed" on a machine that cannot home stays a cause until slice 4.
4. **PO, criterion 2.** The marker is drawn on the active page when it uses the footer's machine profile, at the connector's travel target, mapped like the head ring. Elsewhere there is no marker. The head ring also shows; it is an existing mark.
5. **PO, criterion 14.** The laser's step has no explanatory text. Its confirm reads "Zero is the same point".
6. **PO, criterion 17.** "Measure the tool first" becomes **"Tool not measured"**: states, not instructions, as W68 did with "Home first".
7. **PO, flow step 4.** Dragging the marker is slice 5 (criterion 23). Slice 1 has Earlier and Later only.
8. **Architect, the list entry.** It carries:
   - the proposed entry's line, name (pass, operation) and travel target in machine coordinates;
   - the released entry points (line, name, target) back to the run's first line;
   - the cause of section 9, recomputed with every status, so the app greys with the connector's rule (W68's `restart_cause`, renamed).
9. **Architect, the continue request.** It carries the entry line and the confirmations (workpiece with old and new offset, tool measured, position on the operator's word) for `admin.log` (criterion 9). The connector checks rules a to d again.
10. **Architect, measuring outside a change.** A measurement-only sequence (`ProbeZ` or a `Status.change` without a job hold) with the rows of section 11, reported as `Status.change` so that the guide and the announcer work unchanged.
11. **Architect, the "cannot home" flag** for slice 4: from `$22` or the connector's own read.
12. **PO and architect, criteria 11 and 13 against 16 (X25).** A measurement that writes the work Z offset must not count as "Work offset changed". The continue request carries the measured Z, and rule a takes it as the new Z reference. Without this, every new tool in scenarios A, B and D asks for a workpiece confirm, and the connector refuses the continue.
13. **PO and architect, the laser re-zero trap.** On a laser the centre of the jog cross is **Set origin here**. It edits the page's user origin and writes no `G10` (Frage 312). It changes neither the job the connector holds nor the controller's offset. So a laser operator who re-zeroes with it gets no Workpiece step, and the job burns at the old place.
    - The Workpiece step only sees the Points' **Set work zero here** (`3q0n` 7.6).
    - What a continued job does after Set origin here is open. This is the spec's "Not verified" item 3. These notes do not design around it.

## Links

- Spec: `specs/x0k2-continue-job/specification.md`.
- Notes: `specs/0118-machine-control/ux-notes.md` (2e), `specs/0132-connector-job-queue/ux-notes.md` (11), `specs/3q0n-machine-setup-and-jog/ux-notes.md` (6, 7, 11), `specs/bjx3-safety-notices/ux-notes.md` (13.3).
- Code: `frontend/src/components/panel/JobList.tsx`, `RestartConfirm.tsx`, `SafetyChecklist.tsx`, `ToolChangeGuide.tsx`, `MachineToolbar.tsx`, `frontend/src/components/CropBar.tsx`, `SimplifyBar.tsx`, `frontend/src/lib/machineControls.ts`, `frontend/src/lib/jobList.ts`.
