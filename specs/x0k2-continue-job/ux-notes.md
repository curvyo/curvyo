# x0k2 Continue job: UX notes

ux-engineer, 2026-12-17, revised the same day after the customer's answers Frage 7jw6 **B**, Frage d3et **B** and Frage 6v2g **B** and the lead's decisions in `specification.md` and `adrs.md` ("Lead decisions"). These notes cover criteria 1 to 41 of `specification.md` and the customer's answers of 2026-12-17:
- Frage nwj8 A: the one-line meaning.
- ckph A: Continue job replaces Restart from line, one button.
- 7hac A: without limit switches the operator sets the work zero again and confirms it.
- 7jw6 B: a moved laser workpiece is found again by a reference point on the canvas. The operator jogs the head to it, and the connector shifts the job's lines; nothing is written to the controller (`adrs.md` X11, X12).
- d3et B: a mill asks no "Same tool?". "Same tool" shows as done with **New tool** beside it (section 13).
- 6v2g B: two reference points find a moved **and turned** workpiece. The job makes two small marks first (laser: burned crosses; mill: shallow spots with a pointed or flat first tool), on by default, or the operator marks the workpiece by hand and sets both points before Start. After an interruption the operator drives to both, and the job continues shifted and turned (`adrs.md` X12 to X16). The customer asked for a small surface: one mechanism, no extra options.

Revised 2026-12-22 for slices 2 to 8. The check was made against `adrs.md` as amended that day (the dated notes on X6, X7, X11 and X14, X8 revised with its home gate, X9's names and `message.rs` split, the new `adrs.md` X18, and items 14 and 15 of its "Where the criteria cannot be met as written") and against the readiness pass. Revised again the same day after a docs review, to agree with the spec's Frage vqt3 and Frage ftcn and with X8 and X18 as amended. Dated lines in sections 2 to 4, 6, 8, 9, 11, 12 and 14 to 18 cover:
- the Workpiece step after a connector crash (Frage vqt3);
- a mill without homing that has a stored change plan;
- the Tool step's opening state from the wire (`tool_need`);
- the drag handle of slice 5 (16 px);
- the reference marker beside the entry ring;
- a CNC page without stock (Frage ftcn).

New Proposals are X43 to X51. Revised 2026-12-23 after the reviews of slices 2 to 8, to agree with the product owner's amendments of that day (criteria 17, 18, 20, 23, 30, 32, 33) and the built code: X52 to X57, and dated lines in sections 2 to 9, 11, 12 and 16. A bare "X<n>" in these notes means this file's section 14. The architect's items are always written "`adrs.md` X<n>".

They were checked against:
- `specs/0118-machine-control/ux-notes.md`: W1 and W2 (the footer, the toolbar never moves), W7, W13, W33, W34, W46 (user-origin cross), W59 (head ring and target ring), and the 2e addendum W65 to W78.
- `specs/0132-connector-job-queue/ux-notes.md`: sections 2, 3, 6, 11.
- `specs/3q0n-machine-setup-and-jog/ux-notes.md`: 0.6, 6.1, 6.7, 7.1 to 7.6 (the Points section of the Jog tab and its point marks), 7.10, and 11.3 to 11.9 (the tool-change guide).
- `specs/0029-laser-job-preview-and-output/ux-notes.md` 6.3 (the Output group and its Start pick) and `specs/0161-cnc-output/ux-notes.md` 8 (the CNC Output group).
- `specs/bjx3-safety-notices/ux-notes.md` 13.3 (the checklist in place of the Restart confirm).
- `docs/design-system.md` rows "Operation bar", "Inline confirm" (Start variant), "Armed action", "List row", "Take head position", "User origin marker", "Registration mark look", `--reg-mark`, "Tool order (CNC)", and the conventions "No notice after a success", "No operating tips", "Bar overflow".
- The built `JobList.tsx`, `RestartConfirm.tsx`, `SafetyChecklist.tsx`, `ToolChangeGuide.tsx`, `MachineToolbar.tsx`, `CropBar.tsx`, `SimplifyBar.tsx` and `lib/machineControls.ts` (`homeButton`, `restartCause`), `lib/jobList.ts`.

Customer rules applied:
- An operation is a tool with a bar and a canvas handle, never a panel section that pops up.
- Nothing moves Stop under the pointer.
- No hint or tip texts. No success notices; a notice only for a failure or something to act on.
- Inline armed confirms, no dialogs. No dropdown icons.
- Permit over refuse. Every text English.

Examples: owner app `Laptop`, member `Phone`, jobs `sign.gcode` (laser, 4,000 lines) and `box.gcode` (mill, 4,000 lines; interrupted in pass 3 of the 5 passes of the operation "Pocket 2").

Choices marked **(Proposal)** are vetoable at the demo; section 14 lists them as X1 to X51. No question is open. Two were answered A by the customer on 2026-12-22 and are named in the spec's "Answered questions"; these notes follow both answers:
- Frage vqt3 (X0K2-CRASH-RUN), in `specification.md`: whether a machine without limit switches asks for the workpiece confirm after a connector crash while a job ran. **Answered A** (2026-12-22), ask (sections 3 and 4).
- Frage ftcn (X0K2-NOSTOCK), in `adrs.md`: where a mill's marks go on a page without stock. **Answered A** (2026-12-22), no marks until a stock exists (section 18.2).

## 1. Where it lives and how it opens (criteria 1, 2)

**Entry: the interrupted row (X1).** **Continue job** takes the place of Restart from line in the interrupted row of the Job list (`0132` section 11, W65, W67): the same 28 px symbol button (36 coarse), the same column left of Remove, owner only, absent for a member (drawn, not greyed). It keeps the glyph `ListRestart`, so the button an owner already knows stays where it was.
- Name and tooltip: **"Continue job"**.
- Accessible name: "Continue sign.gcode".
- It is a **toggle**: `aria-pressed` true while its flow is open, in the pressed look (`--toolbar-icon-active-bg` / `-fg`, like the Jog toggle). A second press closes the flow without sending.
- Greyed in place with its cause, by the order of section 9.
- The row itself is unchanged (W65: name, "Interrupted at line 1,234" or "near line", counts line).

**The flow is a tool: the Continue bar and the canvas markers (X2).**
- **Opening.** A press on Continue job puts the canvas into the **Continue job mode**, the way an Adjustments Crop row opens the Crop bar (`CropBar.tsx`). The tool's bar is replaced by the **Continue bar**: the design-system "Operation bar" (the same pill, 36 px rows, whole items wrap, `role="toolbar"` named by the operation, no visible title). The canvas gets the **entry marker**, and while the Workpiece step's reference step is open, one or two **reference markers** (section 6).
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
  - A mistaken press is undone by doing the step. A measured tool has the right length, and reference confirms on an unmoved workpiece send the job unshifted and unturned (within 0.01 mm, `adrs.md` X13).

The mode does **not** end on:
- a page change to a page of the same machine (the markers follow the active page, section 6); a change to a page of another machine ends it, because the job list with Stop belongs to the machine in view (amended 2026-12-18 after the review of slice 1);
- opening the Machine pane;
- Stop, an alarm or a lost connection. The steps follow the status (section 8). Ending would only make the operator press Continue job again.

## 2. The steps and how they show (criteria 1, 13, 14, 16, 22, 24, 28, 40)

The bar reads left to right in the spec's order: **Machine**, **Tool**, **Workpiece**, **Entry**, **Start**. Each is a group of the bar, with the bar's 1 px divider between groups.

**Which steps show (X4, X26, X38).**
- **Not shown:** a step that is already proven when the flow opens shows nothing: no tick, no word, no space. This holds for the Machine step and for the Workpiece step of a mill entry **without** reference points.
- **Done with a button (Frage d3et B, Frage 7jw6 B, criterion 40).** The steps Curvyo cannot prove, because it cannot see them, show as **done** with a button beside them:
  - on a mill job with a tool, the Tool step reads "Same tool" with **New tool**;
  - on a laser, and on a mill entry with two reference points (slice 8), the Workpiece step reads "Workpiece in place" with **Workpiece moved**.
  
  They ask nothing, and Start does not wait for them. The done form uses the `Check` and the past word of the table below. The button is the bar's secondary text button.
- **Replaced in place.** A press on New tool or Workpiece moved opens the step. The control that the open step needs (the measurement's first button, or the first reference confirm) takes the pressed button's place, at the same left edge, with the 400 ms guard. So a double press on Workpiece moved never confirms a reference. The step's word changes length, so groups to its right may shift; the pointer is on the new control, not on them.
- **Stays to the end.** A step that was open or done-with-a-button at the opening stays in its place to the end. When it is done it turns into its done form, so no control to its right moves under the pointer.
- **Comes back.** A step can come back after it was proven, for example when the offset changes again or the head leaves the reference point (criteria 15, 28), or an alarm drops the homing. It is then inserted at its place in the order, and the groups to its right move. This is the one case where they move: it is rare, and it answers a change on the machine.
- **Shows late (amended 2026-12-23, spec criterion 20 as clarified, UX 8 of the slice 4 review; X53).** On a machine without limit switches, a reset at a tool change makes both the Tool step and "Position unknown" due. The connector names the tool first, so the bar opens with the Tool step only. When the measurement is done, the Machine group ("Position unknown") and the open Workpiece step are inserted as in "Comes back", and said once (section 12). Start reads "Tool not measured" until then and "Position unknown" after. There is no wire flag for showing both at once (Proposal of the product owner; the architect adds a `ListEntry` flag if the customer wants both from the opening).
- **While nothing can be read** (Connection lost, or no status yet after a reconnect), every group keeps the form it last had: a done group stays done (its glyph and word), an open one stays open. No group shows a word of its own for the gap; the action carries the cause ("Connection lost", "No position from the machine", section 8).
- **Entry** is shown only on a mill (section 5). **Start** is always shown.

**The common case.** Stopped, then homed or still at the same position, nothing changed:
- laser: the Workpiece group (done, "Workpiece in place", **Workpiece moved**), then Start;
- mill without reference points: the Tool group (done, "Same tool", **New tool**), then Entry, then Start;
- mill with two reference points (slice 8): Tool, Workpiece (both done with their button), Entry, Start. The bar is longer; it wraps by whole groups (section 10), and both done groups are short words with one button.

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
| **Machine**, no homing (slice 4) | the controller was reset, lost power or alarmed since the stop, or the connector crashed while a job ran (criterion 20, Frage vqt3 A; section 4) | "Position unknown", no control (the Workpiece step proves it); in Alarm "Alarm" + **Unlock** (`LockOpen` + "Unlock") | "Position is your word" (no tick, section 4); "Position known" (muted, no tick, no chip) when the step was shown and the connector then proved the position without a confirm (amended 2026-12-23, X52) |
| **Tool** (slice 3, mill job with a tool) | always | opens on **New tool**: the measurement's current row, its label and its one button (section 11). Open by itself, without New tool (from `ListEntry.tool_need`, section 11): after a stop at a tool change (`stopped_at_change`), "Stopped at a tool change" + **New tool**; for a sensor job with no stored tool length (`length_missing`), "Tool not measured" + **Measure** | at the opening "Same tool" with **New tool**; after a measurement "Tool measured" |
| **Workpiece**, mill without reference points (slice 2) | the work offset differs from the stored one; on a machine without homing, also when the position is unknown | "Work offset changed" or "Position unknown", then the changed axes; **Workpiece is set up** | "Workpiece set up" |
| **Workpiece**, mill with two reference points (slice 8) | always | opens on **Workpiece moved**: the two-point step (row below). Open by itself on a changed offset or an unknown position: "Work offset changed" or "Position unknown" with **Workpiece is set up** and **Workpiece moved** beside it (X38) | at the opening "Workpiece in place" with **Workpiece moved**; after the confirms "Reference set" and the map (section 11) |
| **Workpiece**, laser, one point (slice 2) | always | opens on **Workpiece moved**, and by itself on a changed offset or an unknown position: "Workpiece moved", "Work offset changed", "Position unknown", or after a cleared confirm "Head moved from the reference point"; **Head is on the point**; the reference marker on the canvas | at the opening "Workpiece in place" with **Workpiece moved**; after the confirm "Reference set" and the shift |
| **Workpiece**, two points (slice 6, laser; slice 8, mill) | as the row of its machine | the same words, then **Head is on 1**, which becomes **Head is on 2** in place after its press (X32); both markers on the canvas. Failed: the distance mismatch or a refusal at Start (section 11) with **Head is on 1** again | "Reference set" and the map |
| **Entry** (mill) | always on a mill | the entry's name and line; **Earlier**, **Later** | (no done form; it is a choice) |
| **Start** | always | the question; **Cancel**, the action | (the bar closes) |

**Home in the bar** is the footer's Home: the same command (`model.command("home")`) and the same `homeButton` cause. Pressing it is one press. While the status reports Homing, the group shows "Homing" with the button busy, and the footer's Home is busy too (`0118` section 4). The bar never homes by itself.

## 3. Press counts (criteria 24, 38)

The flow's presses are counted from the Continue job press up to and including the press that starts the machine. Not counted: presses in the Jog tab (jogging, Zero X Y, Zero Z, Set work zero here, **Set reference 1** and **2**). That is the operator's own setup work, as in criteria 24 and 38.

| Case | Laser | Mill |
|---|---|---|
| Stopped, nothing changed, homed or same position | **2**: Continue job, Continue from line | **2**: Continue job, Continue from line |
| After an emergency stop or a reset (Alarm, not homed), a machine that homes | 3 (+ Home) | 3 (+ Home) |
| Work offset changed (written by somebody), homed, one point or none | 3: Continue job, Head is on the point, Continue from line (the step opens by itself) | 3: Continue job, Workpiece is set up, Continue from line |
| Work offset changed, homed, two points | 4: Continue job, Head is on 1, Head is on 2, Continue from line | 3 with Workpiece is set up (shift only); 5 with Workpiece moved and the two confirms |
| Workpiece moved, offset unchanged, one point | **4**: Continue job, Workpiece moved, Head is on the point, Continue from line | none (without points a mill is set up again with Set work zero here: the row above) |
| Workpiece moved, offset unchanged, two points | **5**: Continue job, Workpiece moved, Head is on 1, Head is on 2, Continue from line | **5**: the same presses; Z set again in the Jog tab is not counted |
| Two points, the distance check failed | + 2 (both confirms again) | + 2 |
| Two points, Start refused ("Cannot turn line n", "leaves the travel") | + 3 (both confirms and Start again), or Cancel | + 3, or Cancel |
| One point, Start refused ("Cannot shift line n", "The shifted job leaves the travel", amended 2026-12-23) | + 2 (the confirm and Start again), or Cancel | none (a mill without points sets the zero again; nothing is shifted) |
| New tool, scenario A (manual, Z is set) | none | 4: Continue job, New tool, Z is set, Continue from line |
| New tool, scenario C (fixed sensor) | none | 4: Continue job, New tool, Measure, Continue from line |
| New tool, scenario B or D (plate) | none | 7: Continue job, New tool, Confirm "Probe clip is on the tool", Confirm "Plate is in place", Measure, Confirm "Probe clip is off", Continue from line |
| Stopped at a tool change (slice 3) | none | as New tool: 4 or 7 |
| Sensor job, same tool (scenario C) | none | 2 (the connector writes the stored length at Start) |
| Sensor job without a stored tool length | none | 5 (amended 2026-12-23, adrs X7: a Z write comes before the contact): Continue job, Measure (opens the rows), Z is set, Measure, Continue from line |
| "Z not set since the stop" refused at Start (scenario A) | none | + 2 (Z is set, Continue from line), after Zero Z in the Jog tab |
| No limit switches, after a reset, one point or none | **3**: Continue job, Head is on the point, Continue from line (+ Unlock in Alarm) | 3: Continue job, Workpiece is set up, Continue from line (+ Unlock in Alarm) |
| No limit switches, after a reset, two points | **4**: Continue job, Head is on 1, Head is on 2, Continue from line (+ Unlock in Alarm) | 3 with Workpiece is set up (shift only), or 5 with Workpiece moved and the two confirms (+ Unlock in Alarm) |
| No limit switches, after a Stop, or a connector crash with the machine at rest, position unchanged (the head not jogged since the stop) | 2 | 2 |
| No limit switches, after a Stop and a jog (amended 2026-12-23, criterion 20 as clarified: the head no longer stands where the stop left it) | as after a reset: **3**, or **4** with two points | as after a reset: 3, or 5 with Workpiece moved and two points |
| No limit switches, a reset at a tool change (mill; X53) | none | as New tool, + 1 for Workpiece is set up once "Position unknown" shows: 5 (scenario A or C) or 8 (B or D) |
| No limit switches, a connector crash during a run (Frage vqt3 A, answered 2026-12-22), or a head within 0.01 mm of 0 on every axis (amended 2026-12-22, `adrs.md` X8) | as after a reset: **3**, or **4** with two points (+ Unlock in Alarm, which identify's reset during a drain gives as `ALARM:3`) | as after a reset: 3, or 5 with Workpiece moved and two points (+ Unlock in Alarm) |
| Each step back with Earlier | none | + 1 |
| Safety notice due (`bjx3`) | + 1 (the tick, section 7) | + 1 |

## 4. Machine step without homing (slice 4; criteria 20 to 22; X6)

- A machine that cannot home has no Home in the bar. It also has none in the footer: the footer's Home answers "Homing is not enabled (error 5)", as built. "Cannot home" is `$22=0` as read (`adrs.md` X8); unknown behaves as today.
- **Connector crash or a plain Stop, position unchanged** (Frage 7hac A): no Machine step and no open Workpiece step. The machine position proves itself (Frage 390 C). A laser still shows its Workpiece step done with Workpiece moved.
- **After a connector crash (amended 2026-12-22, `adrs.md` X8 revised; Frage vqt3 A, answered 2026-12-22, narrows Frage 7hac A; criterion 20; X43).** "Position unchanged" now has a test, run once by the connector at the first machine position after it reconnects. The live machine position must lie within 0.01 mm of the stored one on every axis, and must **not** lie within 0.01 mm of 0 on every axis (machine zero, what a board that was just switched on reads).
  - **The test holds** (a Stop, then a crash with the head standing where it was stored, not at machine zero): as the line above, nothing is asked.
  - **The test fails.** After a connector crash while a job ran, a machine without limit switches asks for the workpiece confirm as after a reset, because the head moved after the last stored position (criterion 20). The same holds for a board that was reset or switched off. The case is the reset case below, word for word: "Position unknown" shows, the Workpiece step (mill) or the reference step (laser) opens by itself, and Unlock shows in Alarm.
  - Answered A on 2026-12-22. Had he answered **B**, a crash during a run would ask nothing and the section 3 crash row would read 2; not chosen.
  - Nothing in the bar says that the connector restarted. The step's word "Position unknown" is the state.
  - **A machine that homes** is not affected. Rule a (section 2) gives "Not homed" and Home when the head moved.
- **After a reset, a power loss or an alarm:**
  - The Machine group reads **"Position unknown"**. It has no control, because only the Workpiece step can clear it.
  - The Workpiece step is open with "Position unknown": on a mill with **Workpiece is set up** (and **Workpiece moved** when the entry has two points), on a laser with the reference marker(s) and **Head is on the point** or **Head is on 1** (`adrs.md` X8, X11, criterion 21).
  - In Alarm, the Machine group carries **Unlock** (the footer's Unlock command) and reads "Alarm" until the alarm clears.
- **After the Workpiece confirm,** the Machine group reads **"Position is your word"** in `--toolbar-icon`, with the `3q0n` **You** chip (accessible name "You confirm") and no `Check`. Nothing on screen claims a measured position, and the connector's homed flag stays false (criterion 21). The words stay in the bar until it closes, so the operator sees on whose word Start runs.
- **A plain Stop, then a jog (amended 2026-12-23, criterion 20 as clarified by the product owner).** The head no longer stands where the stop left it, so the reset case applies: "Position unknown", the Workpiece or reference step open by itself. It fails safe and costs one press.
- **A reset at a tool change (mill; X53).** The Tool step shows first; "Position unknown" and the open Workpiece step show when the measurement is done (section 2, "Shows late").
- **A mill without homing** whose retract height is unknown releases no entry; Continue job is greyed "Retract height unknown" (section 9).
- **Which machine has no Home (amended 2026-12-22, `adrs.md` X8 "The home gate").** The app reads it from `ControllerSettings.homing` (`$22`), already on the wire: where it reads `false`, neither the bar nor the Machine step offers Home, and "Not homed" is never shown as a step or a cause for a mill entry. Where it is unknown, the flow is as on a machine that homes (criterion 22).
- **A mill without homing with a stored tool-change plan (amended 2026-12-22, `adrs.md` X8).** The plan's positions are machine positions, which mean nothing after a reset on such a machine, so the entry stays refused. Continue job is greyed in place with S7-C23's words **"Tool change needs a homed machine"** (section 9), not "Not homed", because a Home there cannot run. There is no step for it and no press in the flow clears it.
- **The connector's "require home" setting (`adrs.md` X8).** With it on, a machine without homing starts no job, a continue included. The flow adds nothing for it: a Start press is refused with the existing words "Home the machine first" in the job block's failure line, as a plain Start is today (section 17, item 16).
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
- **Stopped at a tool change (slice 3).** Until the measurement of the new tool is done, the connector releases no entry. The Entry group then reads "Stopped at a tool change" in `--panel-muted-fg`, with Earlier and Later greyed in place with the same words, so nothing moves when the entry arrives (criterion 16). The line is absent while it waits. The app cannot see yet whether the job has a map (no `entry_points` arrive), so Earlier and Later are drawn greyed on every mill entry that waits; when the entry arrives they stay on a job with a map and leave on a foreign file (rare, amended 2026-12-23). After the measurement it shows the first pass of the new tool's run.
- **While the line goes out** (Start pressed, no answer yet), Earlier and Later are greyed in place with **"Sending"** (amended 2026-12-23): the entry cannot change under a press that is on its way.
- **What the operator sees of the pass:** the ring at the pass start on the canvas (section 6), the pass's name and line in the bar, and the head ring where the head stands. There is no second mark for the stretch that is cut again (criterion 2: one mark). The pass name says what runs first.

**Laser (X8).** The laser gets **no Entry group**. The entry is the exact line of today's rule (criterion 6). There is nothing to choose, so the Start group's question alone names it: "Continue sign.gcode from line 1,234 of 4,000?". The marker still shows where the head goes.

**Barred blocks (criterion 23).** The proposal, Earlier and the drag (slice 5) never land inside a tool change or a probe span; they land on a released pass start, named as any pass is. A foreign thread word can only come in a foreign file, which has no map: its entry is the line of today's rule, "Line n of total".

## 6. The canvas markers (criteria 2, 14, 28; changes W78; X9, X10, X27, X28, X36, X37)

**Where the flow's markers are drawn (lead decision; `adrs.md` X2, X12).**
- The connector sends each marker as a **work XY** in the text frame: the entry's travel target (`entry_points[].at`), the laser's one reference point (`reference`) and the two reference points (`references`). The app places them with the transform its page's job was written with: on a laser the job's placement and user-origin shift, on a mill the work-zero placement of the CNC session. No live offset and no turn is used, so a marker stays on the design when the workpiece moved or turned.
- They are drawn on the **active page whose machine profile is the one whose footer opened the flow**. On any other page there is no marker, and the bar alone names the entry.
- **The limit.** If the page was edited after the job was sent (moved objects, Set origin here, a moved reference mark), or the job came from another page or app, a marker shows where this page would put that work XY, not where the held job burns. The bar's line number stays right. No warning is shown (no hint text).
- Outside the page a marker is drawn on the pasteboard, as the user-origin cross is.
- All are drawn in the WebGL draw list, screen-constant, `aria-hidden`, not exported and not selectable, under the user-origin cross and over the drawing, the page's reference marks (section 18) and the toolpath. The view never pans or zooms to them.

**The entry marker.**
- **Look.** The **target ring** of `0118` W59: a 16 px ink ring, 2 px, with a 4 px white casing and **no centre dot**. It means "where the head goes", and the entry is exactly where the head goes on Start. No new mark is invented.
- **The head ring.** While the mode is on, the head ring (with its dot) shows the live head at `Status.position` (as W59 and `3q0n` 6.7). When the head stands at the entry, the dot sits in the ring. The exception is the reference step (below).
- **The play bar.** While the rings show, the play bar's own head is hidden and Play pauses (W34).
- **It follows the entry.** Earlier, Later and the drag move it in the same frame as the bar's text.

**The reference markers (laser slice 2, one point; slices 6 and 8, two points; X27, X36).** They show while the Workpiece step's reference step is open: one at the start of the job's first burning move (`adrs.md` X11), or two at the entry's reference points (`adrs.md` X12).
- **Look.** A registration mark:
  - a 12 px ink ring, 2 px, crossed by two 2 px ink lines 20 px long, each with a 4 px gap at the centre;
  - a 4 px white casing, like the rings;
  - the label, 11 px `--toolbar-icon` over the `--selection-casing` casing, 10 px to the upper right (the `3q0n` 7.10 point-name style): **"Reference point"** for the one point, **"Reference 1"** and **"Reference 2"** for two.
- **Which one is next (X36).** With two points, the marker whose confirm the bar is waiting for is drawn in `--editor-accent` (ring, lines and label); the other in ink. After both confirms both are ink. The number in the label and the number on the bar's button are the same, so no text explains the order.
- **Why it differs from the other marks.**
  - It has no centre dot and an open centre, so the burned cross, the spot or the start of the burned path under it stays visible.
  - The cross lines through the ring tell it apart from the target ring and the head ring.
  - It is not the user-origin cross, the work-zero cross, the 8 px controller-point diamond or the 6 px own-point dot of the Jog tab, which can show at the same time.
  - When nothing has burned yet, the one point is the entry itself; the reference marker is then drawn under the entry ring.
- **Beside the entry ring (amended 2026-12-22, `adrs.md` X11 note "its own draw item"; X48).** While the reference step is open, the entry ring and the reference marker(s) both show. The head ring stays hidden (X28).
  - **Draw order.** The reference markers are drawn first, then the rings, then the head ring. Where a marker and the entry ring overlap, the ring is on top.
  - **Exactly on one point** (the laser case above). The entry ring and its casing cover the marker's ring and the outer half of its lines. What remains is the cross's inner stubs inside the entry ring, plus the label. Together they read as one mark: the head goes to the reference point. Nothing is nudged apart.
  - **Close but apart.** Each mark is drawn at its true place, with no offset to avoid the other.
  - **Labels.** They are host text over the canvas (the `print_and_cut_labels` pattern), so they lie over every canvas mark, with the `--selection-casing` casing. The label's lower-left corner sits 10 px right of and 10 px above the marker's centre, 14 px from the centre. That clears the entry ring and its casing (13 px) when the two coincide, so no special case is needed.
  - **Focus point (laser).** It is greyed **"Continue job"** while a reference step is open. A Focus point press on the marker would send the head to where the page puts the point under the current offset, which is the old place on a moved workpiece: the trap of X28 in one press. Outside the reference step Focus point works as built. Its target ring then means what the entry ring means, "where the head goes", and the two can show together (`adrs.md` X18 gives the entry ring its own field).
- **Finding the point on the material.**
  - Two points made by the job sit on the page's reference marks (section 18): the burned cross or the cut spot is under the marker's open centre.
  - Two points set by hand sit where the operator's own marks are; the canvas shows where the page would put them.
  - The one point sits on the job's own geometry: at the start of the first shape that burned, or, for a raster image, at the first fired pixel of its first scan line. When the text gives no position before its first burning move (it burns from its first moving line), the point is the **end** of that move; the entry's own place only when nothing burns (amended 2026-12-23, `adrs.md` X11 note of the slice 2 review). The operator finds the same place on the material by the shape around it. A light raster burn may be faint; what identifies the point is the geometry around the marker on the canvas. No text is added for this (customer rule).
- **No head ring while the reference step is open (X28).**
  - The head ring is placed by the controller's current offset. On a moved workpiece it sits off the reference marker by exactly the shift (and turn), while the head is correctly over the mark.
  - If both were drawn, an operator could jog until they meet. That confirms a shift of zero, and the job burns at the old place.
  - So the operator jogs by the material: the nozzle, the jog step, a red-dot pointer if the machine has one.
  - The head ring returns when the step is done.

**The head ring on a shifted or turned job (X37; `adrs.md` X12).** Once the reference step is done, and while a shifted or turned job runs, the head ring is drawn through the **inverse** of the entry's map (`turn.rs` gives both directions; `ListEntry` and the job block carry `turn`). So the ring sits on the design where the head stands on the workpiece, and the dot reaches the entry ring when the head reaches the entry. Without a map the ring is placed as today.
- **Where it applies (amended 2026-12-23, X54).** The Frame row's ring while the flow is open (outside a reference step) and the Jog tab's ring, also while the turned job runs. **Not while a frame runs:** Frame traces the page's own job box as placed, unshifted and unturned, so its ring follows the frame as built (`headPlace`); through the inverse it would leave the outline it traces. The canvas has no job progress mark, so nothing else follows the map.

**Drag (slice 5, criterion 23; X10).**
- The entry ring is a handle (on a mill with two or more placed points only, amended 2026-12-22, X44). Hovering it shows it in `--editor-accent` with the `grab` cursor; `grabbing` while held. The reference markers are not handles (Later: a point the operator picks, spec Out of scope); the page's reference marks are moved on the page, not in the flow (section 18).
- While dragged, it snaps to the **nearest released entry point** at or before the proposed entry (bkdk: a candidate the connector releases for this machine now). The bar's name and line follow live.
- Several passes can start at the same XY (depth passes). The drag then takes the **latest** of them, and Earlier steps further back from there.
- Released points get **no marks of their own** (criterion 2). The ring always stands on the released point nearest to where it would be, however far the pointer is from every point, and a drop puts the entry there (amended 2026-12-23, criterion 23 as clarified: the marker is never left nowhere). Only Escape or a cancelled pointer restore the entry the drag began with.
- Escape during the drag returns the entry to where the drag began.
- The drag has no keyboard form: Earlier and Later are the keyboard path.
- No History step: the entry is not a document edit.

**Drag, amended 2026-12-22 (`adrs.md` X18; X44 to X47).**
- **Mill only (X44).** A laser entry has one point (`adrs.md` X2: the ceiling), so its entry ring is **not a handle**: no accent on hover, no `grab` cursor. A handle that cannot move would be false. The same holds for a mill entry with one placed point: a job without a map, or one whose other points this page cannot place. There Earlier and Later are absent too (section 5).
- **Where it can be dragged.** Only where the entry ring is drawn: the active page of the footer's machine (section 6). With no ring on the canvas there is no drag, and Earlier and Later stay. A point this page cannot place is no snap target, but Earlier still reaches it, and the bar names it.
- **Hit area (X45).** 16 px screen-space around the ring's centre, at any zoom: the design system's "Handle hit-test radius", the same as every other canvas handle and as `adrs.md` X18 (lead's decision 2026-12-22).
- **The canvas in the mode (X46).** A press within the ring's 16 px starts the drag and wins over an object under it: in the flow the ring is the one thing to move. Every other press behaves as slice 1 built it (the Select tool, which the mode runs on). Pan and zoom work as always. A laser page has no handle (X44), so Focus point's press is never in conflict with a drag.
- **While dragging.** The ring jumps from snap to snap and never floats between points. The bar's name and line follow at once. The keyboard focus stays where it was, and a drop does not move it. The polite region says the new entry once, at the drop (section 12), not at every snap.
- **Ending a drag.** A pointer cancel (the pointer is lost, a touch is interrupted) restores the entry, as Escape does. A release outside the canvas drops at the last snap. The first Escape ends the drag only; the next one ends the mode (section 10).
- **During the reference step (mill with two points; X47).** The drag stays available: the entry is a separate choice from the reference points. A hovered entry ring and the next reference marker can both be `--editor-accent` for that moment. The two shapes (a plain ring; a crossed ring with a label) and the label tell them apart. Neither reference marker is a handle, and a press on a marker that lies outside the ring's 16 px does nothing.
- **Reach.** The drag reaches what Earlier reaches: the points the connector lists (the latest 100 of the current operation, then the first of each earlier one). No marks show for them (criterion 2).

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
   - Tool: "Measuring", "Tool not measured". "Tool not measured" holds whenever the Tool step is open and unmeasured, also after a stop at a tool change before **New tool** is pressed (amended 2026-12-23, criterion 17 as amended by the product owner);
   - Workpiece: "Work offset changed", "Workpiece moved", "Head moved from the reference point", "The points are 1.20 mm further apart than the marks" (or "closer together"), and after a refusal at Start its words ("Cannot turn line 1,234: G18", "The turned job leaves the travel on X", and for one point "Cannot shift line 1,234: G92", "The shifted job leaves the travel on X") until the confirms are given again;
   - Entry: "Stopped at a tool change" (in practice never Start's word: the Tool step before it is open whenever the Entry waits).

These are states, not instructions (the W68 rule), and each one names a step that is in view to its left. The one exception is a stop at a tool change before New tool: the Tool step reads "Stopped at a tool change" and Start reads "Tool not measured", the state Start waits for (criterion 17). "Same tool" and "Workpiece in place" never grey Start.

**The press.**
- **Before sending,** the press re-reads the last status. If a cause applies by then, nothing is sent. The connector checks rules a to d again anyway.
- **What it sends:** `ContinueJob` with the entry line and the confirmations of the open flow (`adrs.md` X4). After reference confirms it carries the head's machine XY of each (`references`), and the connector sends the job's lines from the entry shifted, and with two points turned (criteria 25, 30). Nothing is written to the controller. The bar shows nothing about it beyond the map in the Workpiece group: it is part of Start.
- **While waiting:** the action is busy (`LoaderCircle`, `aria-busy`) until the answer arrives, or 5 s pass ("Timed out").
- **Accepted:**
  - The bar and the markers close. The row leaves the list with the next push, and the job block shows the job.
  - The focus goes to **Stop** in the toolbar (W72 kept), because the head moves next.
- **Refused:**
  - The bar stays open. The refusal reads once in the job block's failure line as an alert (the W71 place), in the connector's words, for example "Head moved from the reference point", "Z not set since the stop", "Cannot turn line 1,234: G18".
  - The steps re-read the status, so a refusal such as "Work offset changed" shows its step again. "Z not set since the stop" returns the Tool step to "Z is set" (criterion 17). A turn refusal ("Cannot turn line n", "leaves the travel") clears both reference confirms and shows the Workpiece step failed with the same words and **Head is on 1** (X35). A shift refusal of one point ("Cannot shift line n", "The shifted job leaves the travel on X") clears the confirm and shows the step failed with **Head is on the point** (X35, amended 2026-12-23).
  - The focus stays on the action, or goes to the step that came back: the Workpiece step's confirm, or the Tool step's button ("Z is set", New tool, Measure) after a tool refusal.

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
| Jogging to a reference point | the confirm greyed "Machine is moving" until the status reads Idle (X32) | as built | enabled |
| Measuring (slice 3; section 11) | Tool group mirrors the current row: label, glyph, its button; "2 of 5" 12 px muted | the measurement's rows in the guide's place, heading "Tool measurement" | enabled |
| Probe did not touch (`Probed` without a contact) | Tool group failed: "Probe did not touch" + **Retry probe** | the guide's failure block look (`3q0n` 11.7) | enabled |
| The plate's Z write was not taken (`PointsWritten` without "written", amended 2026-12-23, Proposal) | Tool group failed: "Work Z not set" + **Retry probe** | as above | enabled |
| The path to the described position was refused (amended 2026-12-23, Proposal) | Tool group failed with the Jog tab's words ("Home first", "Outside the travel", "The machine is busy", "No sensor position is stored", and the built fallbacks "The connector did not take it" and "Not available"; amended 2026-12-23: a path that ends where no position is read says "No position from the machine") + **Retry probe** | as above | enabled |
| Stop, an alarm or a lost connection during a measurement (criterion 19) | the measurement result is discarded and the measurement **starts again** at its first row; the Tool group shows that row. It never falls back to "Same tool", because the spindle now holds the new tool. Done steps stay done unless the status unproves them (an alarm: Machine comes back) | the rows reset to the first | |
| Sending the continue | the action busy | as built | enabled |
| Connection lost | steps keep their state; Home, Unlock, the step buttons and the action greyed "Connection lost"; the mode stays (reconnect resumes it) | "Connection lost" | |
| The connector restarted while the flow is open (amended 2026-12-22, `adrs.md` X8; X43) | as Connection lost, and after the reconnect, until the first status that carries a machine position: the steps keep their state, and the action is greyed with "No position from the machine" (section 9). The app shows no step of its own guess. The steps then follow the first list after that status. The connector runs its check on that first position and announces the list in the same `Machine::handle` call (`adrs.md` X8 "What the list shows around a connector restart"), so no "Position unknown" shows and then disappears (section 17, item 15). If the check fails, the Machine and Workpiece steps come back as in section 2 "Comes back" and are announced once (section 12). If it holds, nothing changes in the bar. **The one exception (`adrs.md` X8):** when identify found the controller in Alarm, the first list can show the entry proven and the Alarm list right after it unproves it. The bar then follows "Comes back": the Machine group returns with "Alarm" and **Unlock**, the Workpiece step opens with "Position unknown", announced once. Start cannot run on the moment in between: its press re-reads the status (section 7), and the connector checks its gate again | as built | enabled once connected |
| Moving to the entry, running | the bar is closed; the head ring through the inverse map on a shifted or turned job (X37) | "Moving to line 1,180", "Running from line 1,180", "Completed, lines 1,180 to 4,000" (W73, unchanged) | enabled |

**Where the measurement rows come from (lead decision; `adrs.md` X7).** The rows are app state of the flow. They are built from the answers to the existing commands: `Probed { contact }` for "Probe touched" and "Probe did not touch", and `PointsWritten` for "Work Z set". They do not come from `Status.change`. The guide's row component is reused for the look only.

- **Stop before the entry is reached** (criterion 8): the entry returns to the list unchanged (W74).
  - The app that pressed Stop shows no line.
  - Other apps show **"Not started: Continue from line 1,180"** (muted) until the next state change. This replaces "Not started: Restart from line 1,234".
  - Continue job is enabled again at once. A reset that keeps homed since connect asks for nothing new.
- **Stop after the entry:** as W74 and Frage 390 C. The job becomes the interrupted row again. The shift or turn stays with the entry (criteria 26, 33): Continue job opens with "Workpiece in place" followed by that map (section 11) and applies it again; a new reference confirm replaces it, measured from the original points.
- **No success notice anywhere.** A step's done form, the closing bar and the job block are the answers. No "Homed" toast, no "Continued", no notice about the shift or turn. Nothing is written to the controller, so there is nothing to restore and no Notice for a shift left behind.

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
   - **slice 4, a mill without homing:** "Retract height unknown" (criterion 21), and for an entry with a stored tool-change plan "Tool change needs a homed machine" (section 4; `adrs.md` X8, added 2026-12-22).
4. The machine is busy: "Homing", "Jogging", "Framing", "A job is running", the waiting texts, "Sending", "Another job is ready".
5. "Controller state: <word>" (Door, Check, Sleep).
6. "Laser mode is off ($32=0)" (laser jobs).
7. "No position from the machine".
8. **Slice 1 only:** "Work offset changed". It becomes the Workpiece step in slice 2.
9. **Slices 1 to 3 only, on a machine that cannot home:** "Not homed" and "Alarm". They become the slice 4 Machine step.

A turn or shift that cannot be made ("Cannot turn line n", "Cannot shift line n", "The turned job leaves the travel", "The shifted job leaves the travel") is never a cause of Continue job: the button opens the flow, the other ways stay open, and the map is refused only at Start (section 7).

**"Work offset changed" from slice 2 (amended 2026-12-23, `adrs.md` X6 note of the slice 2 review).** A changed offset is the Workpiece step, never a cause, with one exception: an entry that runs in a work system other than G54 keeps "Work offset changed" as the cause of Continue job and has no step (the confirm is refused there). The laser's reference step is offered only when the row carries `reference` (an older connector sends none, `adrs.md` X11).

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
- **Head is on 1 pressed:** the focus stays on the same control, now **Head is on 2**, behind a new 400 ms guard. After a distance mismatch or a turn refusal the focus goes to **Head is on 1**.
- **A step finishing:** the focus goes to the next open step's first button, else to Earlier (mill), else to Cancel. It never goes to the action.
- **A busy button keeps the focus** (Home during homing, Measure during the probe). A cause change never moves the focus.
- **Escape**, in the Escape cascade: after a field's or a drag's own Escape, and before the selection clears (as `0118` W64 and Pick mode). It ends the mode and puts the focus on Continue job in the row.
- **Mouse presses** in the bar keep the focus in the bar.
- **The Machine pane:** opening it with the toolbar's Jog, to set the zero or to jog to a reference point, leaves the mode on. The pane's own focus rules apply (`3q0n` 0.6). Closing the pane returns the focus as built. The bar is still there.
- **At 800 x 600** the Machine pane opens full (`3q0n` 0.7). While the operator jogs, the canvas, the bar and the markers are hidden. The mode stays on, and closing the pane brings them back. The footer and Stop stay in view in the panel.
- **Narrow canvas:** the bar wraps by whole groups (the Operation bar rule). The Start group (question, Cancel, action) is one group, and no group scrolls sideways.

## 11. Workpiece and Tool in detail (slices 2, 3, 6, 8)

**Workpiece on a mill without reference points (criteria 11 to 13, 15; X15, X16).**
- **The changed axes.** After the open word, only the axes that changed show, each as "X 10.000 → 12.500" (12 px tabular `--panel-muted-fg`, minus as U+2212, the old value first).
  - The accessible description and the tooltip give all axes, old and new, so the step shows the old and new offset (criterion 11).
  - With an unknown position on a machine without homing, no values show, because nothing was measured.
  - **Where the values come from (amended 2026-12-22, `adrs.md` X6 note).** They come from `ListEntry.offset_change`, which the connector fills from its own comparison. The app compares nothing, so the step and the connector's gate cannot disagree. The field updates live, so the values follow a change as before. While the field is absent (the live or the stored offset is unknown), there is no step: Continue job stays greyed with the existing cause "No position from the machine".
  - **A sensor job after a Stop, same tool (amended 2026-12-22, `adrs.md` X7 note).** A reset drops the tool length from the reported Z. The connector counts that as unchanged, so no Workpiece step shows, and section 3's 2 presses hold.
  - **An entry stored before slice 3** has no stored tool length. It keeps the plain comparison, so after a Stop of a sensor job the step opens with "Work offset changed" and a Z line ("Z −12.000 → −27.350"). **Workpiece is set up** or a **New tool** measurement (X25) clears it. This affects only entries interrupted before the update. No text explains it (customer rule).
- **Setting the zero again** happens where it is set today: the toolbar's **Jog** opens the Machine pane on Jog (`3q0n` 6.1), with **Zero X Y**, **Zero Z** and **Set work zero here** (7.6). The bar has no copy of the axis line and no Jog button. The tool-change guide works the same way (`3q0n` 11.1), so consistency replaces a hint. When the offset changes, the shown values follow it live.
- **The confirm: "Workpiece is set up".** One press, with the 400 ms guard, in the tool-change Confirm look (primary, `Check`). It is not an armed double press, so that criterion 24's "one press for each confirmation" holds. The confirmed offset goes with Start (`ContinueJob.workpiece`) and into `admin.log` with old and new (criterion 12).
- **A later change.** A change of the offset after the confirm clears it, and the step returns open (criterion 15).
- **The flow's own measurement is not a change (X25; `adrs.md` X6, X11 rule a).**
  - In scenarios A, B and D, a new tool writes the work Z offset itself: Zero Z in the Jog tab for A, the row "Work Z set" for B and D. Scenario C writes no offset.
  - A Z offset written by this flow's measurement becomes the new reference for Z. From then on the Workpiece comparison covers X and Y only, and Z only while no measurement has run in this flow.
  - So a new tool never asks "Workpiece is set up", and the counts of section 3 hold. The connector applies the same rule at Start (`tool: measured`).
- **Not shown** when the offset is unchanged and the machine is proven (criterion 13).

**Workpiece on a laser, one point (criteria 14, 15, 20, 21, 25, 26, 34; X16, X27, X28; `adrs.md` X11).** This is the step whenever the entry has no two reference points (a foreign file, marks off, none set by hand, a stop before the marks were done).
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
  - Greyed in place with **"Machine is moving"** while the status is not Idle (a jog reports Idle only when it ends; `adrs.md` X13, the Take head position rule), and with the bar's machine causes.
  - The press takes the head's machine XY from that Idle status. Start sends it as `ContinueJob.references` with one point.
- **Done (X34):** `Check` "Reference set", then the shift as the connector will apply it, in the head's terms: "Shift X 1.240, Y −0.380 mm" (12 px tabular `--panel-muted-fg`, signed, minus as U+2212). Within 0.01 mm on both axes it reads "Reference set" alone, and the job goes out as sent. There is no button beside it.
- **Cleared (criterion 15).** The confirm is cleared and the step returns open:
  - when the head moves more than 0.01 mm from where it was confirmed, with the word **"Head moved from the reference point"**;
  - when the offset changes, with "Work offset changed".
  
  The connector refuses with the same words if the head moved between the last status and the press.
- **A shift Start cannot make (amended 2026-12-23, criterion 32 as amended; X35).** "Cannot shift line 1,234: G92" and "The shifted job leaves the travel on X" come from the connector at Start: the step shows Failed with these words, the confirm is cleared, the control is **Head is on the point**, and the focus goes to it.
- **What it is not:** the page's user origin and Set origin here are untouched (`adrs.md` X11). Nothing is written to the controller. One point proves a shift, not a turn: a turned workpiece is corrected only with two points (below).

**Workpiece with two reference points (slice 6 laser, slice 8 mill; criteria 26 to 30, 32, 33, 40; X32 to X35, X38; `adrs.md` X12, X13, X16).** The entry has two points when the job made its marks (section 18) and the stop came after them, or when the operator set both by hand before Start (section 18). Nothing in the flow says where the points came from.
- **At the opening:** done, "Workpiece in place", with **Workpiece moved** (laser and mill). When the entry already carries a map from an earlier confirm (criteria 26, 33), the done form adds it: "Workpiece in place · Shift X 1.240, Y −0.380 mm, turned 0.42° counter-clockwise". Start applies it again.
- **Open.** As the one-point step: on **Workpiece moved** ("Workpiece moved"), or by itself on a changed offset ("Work offset changed") or an unknown position ("Position unknown"). Both markers show (section 6).
- **The two confirms, one control (X32).** The control reads **Head is on 1**; its press turns it into **Head is on 2** in the same place, behind a new 400 ms guard. The order is fixed, so the canvas marker in `--editor-accent` and the button always name the same point.
  - Accessible names "Confirm: the head is on reference 1" and "Confirm: the head is on reference 2". After the first press the group's state word reads "Reference 1 set" until the second.
  - Each press takes the head's machine XY from an Idle status; the control is greyed "Machine is moving" while the head moves, so a press at the end of a jog cannot take a position on the way.
  - Only the latest confirm is guarded: jogging away from reference 1 to reach reference 2 is the step's own work and clears nothing. After both, the head leaving reference 2 by more than 0.01 mm clears confirm 2 only: "Head moved from the reference point", control **Head is on 2**. An X or Y offset change clears both (criterion 28); on a mill a Z write does not (below).
- **The distance check (criterion 29; X33).** After the second press the app compares the two distances (`turn.rs` through `curvyo-editor-wasm`, the connector's own function). Off by more than 0.5 mm: both confirms are cleared, the step shows **Failed** with the spec's words, "The points are 1.20 mm further apart than the marks" or "The points are 1.20 mm closer together than the marks", and the control is **Head is on 1** again. The words say what was measured; Curvyo cannot tell which point was wrong, so both are taken again.
- **Done (X34):** `Check` "Reference set", then the map in the head's terms: "Shift X 1.240, Y −0.380 mm, turned 0.42° counter-clockwise" (two decimals of a degree; the shift is the move of the midpoint between the two points, in machine XY). A turn below 0.01 mm at the farther point is left out ("Shift X 1.240, Y −0.380 mm"); a midpoint that moved 0.01 mm or less leaves the shift out: **"Turned 0.42° counter-clockwise"** (amended 2026-12-23, X55); within 0.01 mm of no map at all it reads "Reference set" alone and the job goes out as sent (`adrs.md` X13).
- **The direction word (amended 2026-12-23, criterion 30 as amended; X34, X56).** The word is the direction **as seen on the page on the canvas**. The connector's angle `a` is counter-clockwise positive in machine XY. The canvas draws the page with Y down, and the job's machine XY maps to the page by the page machine's **origin corner** (`laser-core` `job_moves.rs` `machine_point`: a right corner counts X leftwards, a bottom corner counts Y upwards):
  - laser, origin `bottom_left` or `top_right`, and every CNC page (work zero front-left, Y up, `cnc-core` `work.rs`): the word follows the sign of `a` (positive reads "counter-clockwise");
  - laser, origin `top_left` or `bottom_right`: the word follows the sign of `−a`.
  
  The corner is the origin of the laser machine copy the page's job was written with (the Machine block's `origin`), never the page grid's ruler origin. The same rule holds wherever the map is said: the done form, "Workpiece in place · ..." with a stored map, and the group's accessible description. The shift and `admin.log`'s `turn <a> deg` stay in machine terms.
- **A turn Start cannot make (criterion 32; X35).** "Cannot turn line 1,234: G18" and "The turned job leaves the travel on X" come from the connector at Start (section 7): the step shows Failed with these words, both confirms are cleared, and the control is **Head is on 1**. Placing the workpiece closer to its old angle and confirming again, or Cancel, are the ways on. Curvyo's own jobs never meet the first.
- **On a mill (criterion 40; X38).** The same step for X and Y. Z is set again where it always is: **Zero Z** or **Set work zero here** in the Jog tab. A Z write while the step is open is the new Z reference, never "Work offset changed", and clears no confirm. The done form then adds the Z change in the changed-axes form: "Reference set · Shift X 1.240, Y −0.380 mm, turned 0.42° counter-clockwise · Z −12.000 → −11.850". Without a Z write nothing about Z shows.
  - **Workpiece moved stays in the group on a mill with points**, also when the step opened by itself on a changed offset or an unknown position: then the group shows "Work offset changed" (or "Position unknown"), the changed axes, **Workpiece is set up** and **Workpiece moved**. Workpiece is set up keeps slice 2's shift by the new zero (no turn); Workpiece moved replaces both buttons with **Head is on 1**. An operator who set the zero again after the stock turned still has the way to the turn.
- **Without two points** a mill keeps the first part of this section (set zero again, shift only), and a laser keeps the one point.

**Tool on a mill (criteria 16 to 19; X17, X18, X30).**
- **At the opening:** done, "Same tool", with **New tool** beside it (Frage d3et B). Start does not wait for it. A sensor job's stored length is written back by the connector at Start, so Same tool needs no measurement there either.
- **New tool** starts the measurement of the machine's scenario (`3q0n` slice 7). The press stands for the guide's "Tool is in": the operator has just changed it.
- **Open by itself** (no Same tool form):
  - **Stopped at a tool change** (slice 3): "Stopped at a tool change" with **New tool**. Same tool releases no entry there (criterion 16), so the step cannot show as done. Start's greyed cause here is **"Tool not measured"**, not the step's word (amended 2026-12-23, criterion 17; section 7).
  - **A sensor job without a stored tool length** (criterion 17): "Tool not measured" with **Measure**, which runs scenario C's measurement.
  - **Where the opening state comes from (amended 2026-12-22, `adrs.md` X7 note "the Tool step's opening state on the wire").** From `ListEntry.tool_need`: `stopped_at_change` gives the first case, `length_missing` the second, and an absent field gives "Same tool" with **New tool**. The app reads nothing from `restart_cause` for the Tool step. The connector keeps those words in `restart_cause` only for older apps, which grey their button with them; this app shows them as the Tool step's state and Start's greyed cause, never as the cause of Continue job. After a measurement, `stopped_at_change` stays on the entry; the step reads "Tool measured", and the Entry group shows the first pass of the new tool's run (section 5).
- **The rows** use the row component of `3q0n` 11.2 (the same texts and chips). They show in the footer, in the guide's place, under the heading **"Tool measurement"** (no "1 of 2", no "T1 → T2"). The bar mirrors only the **current** row: its glyph, its label and its one button. The rows are the flow's app state (section 8).
- **One command, two places.** The bar's Confirm, Measure and Retry probe do what the footer row's buttons do, with one implementation.
- **Glyphs (amended 2026-12-23, the guide's own, `ToolChangeGuide.tsx`):** Confirm `Check`; **Measure** `ArrowDownToLine`, in the bar (also the opening **Measure** of a sensor job without a length) and in the footer; Retry probe `RotateCcw`; New tool `PackagePlus`. `RotateCcw` means Retry probe and the Continue action only.
- **The rows a measurement has**, outside a change, with the existing commands only (`adrs.md` X7):

  | Scenario | Rows | What the presses send |
  |---|---|---|
  | A (manual) | "Z is set" | nothing; the operator zeroes Z in the Jog tab (`SetZero` Z) before the confirm |
  | C (fixed sensor) | "Measure the tool", then "Probe touched" | Measure: `MovePath` to the description's sensor position, one `Probe` leg; the connector writes the length at Start |
  | B, D (plate) | "Probe clip is on the tool", "Plate is in place", "Measure the tool", then "Probe touched", "Work Z set", "Probe clip is off" | Measure: `MovePath` to a stored plate position if the description has one (else the head stays where the operator jogged it), one `Probe` leg, then `SetPoint` Z = the plate thickness |

  The change-hold rows 1 to 6 and Release are left out: the job is not held at a change, and Start is the release. Scenario C has no "Length stored" row, because the length is written at Start.
- **"Z is set" without a Z write (criterion 17; `adrs.md` X7).** The app cannot see a Zero Z done before the flow opened, so "Z is set" is never greyed. If no Z write came since the stop, the connector refuses Start with **"Z not set since the stop"** (section 7): the Tool step returns to "Z is set" in the Failed look with that word, and the operator zeroes Z in the Jog tab and presses it again.
- **Done:** "Tool measured" once the last row is done. There is no button beside it. To measure once more, the operator presses Cancel and Continue job again (X29).
- **Stop during a measurement:** the measurement starts again at its first row (section 8, criterion 19).
- **Not shown** on a laser. A mill job always shows it, also a foreign file whose text names no tool: the operator may have changed the tool by hand (criterion 18 as amended 2026-12-23).
- **No description** (no tool-change scenario stored for the machine): **New tool** runs scenario A ("Z is set"), the 5r7c "as today" rule.

## 12. Accessibility

- **The bar:** `role="toolbar"`, named "Continue box.gcode".
- **Groups:** each step group is a `role="group"` named by the step ("Machine", "Tool", "Workpiece", "Entry", "Start"), and its state word is in the group's description. A done-with-a-button group's description is its done word ("Same tool", "Workpiece in place", with a stored map its text); its button is a normal control.
- **Workpiece, reference step:** while open, the group's description also gives the point(s) in work coordinates: "Reference point X 12.000, Y 40.000", or "Reference 1 X 5.000, Y 5.000; reference 2 X 305.000, Y 205.000". The markers themselves are `aria-hidden`.
- **Done steps** are plain text in the group, not controls.
- **The action:** accessible name "Continue box.gcode from line 1,180", `aria-disabled` with its cause, `aria-busy` while sending.
- **Live (one sr-only polite region of the bar):**
  - the entry after an Earlier, Later or drag ("Pass 2 of 5, Pocket 2, line 1,020"); for a drag, once at the drop (amended 2026-12-22, X46);
  - a step that comes back or fails ("Work offset changed", "Head moved from the reference point", "The points are 1.20 mm further apart than the marks"), and a step that first shows after the opening ("Position unknown" after a reset at a tool change, X53), once;
  - "Reference 1 set" after the first of two confirms, because the button's new name alone is not announced on every screen reader.
  
  The footer's regions keep saying the machine's states as built ("Homing" and the state after it, W7). The measurement rows are announced as the guide's rows are (`3q0n` 11.8), fed from the flow's row state instead of `Status.change`. Nothing is said twice.
- **Not live:** a step turning done (the next focus and the visible tick carry it), the markers, the head ring.
- **Not colour alone:** steps have a glyph and a word, the markers have shapes and labels (the next reference marker is accent **and** named by the button's number), greyed controls have names and causes.
- **Contrast:** existing tokens only (`--armed-accent` label 4.5:1 on white, `--destructive` 4.8:1, `--panel-muted-fg` 5.0:1, `--editor-accent` as on the canvas today).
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
- **X3** The mode ends on Cancel, Escape, a second press, a tool pick, leaving the Operations tab and the row leaving. It does not end on a page change within the same machine (a page of another machine ends it, amended 2026-12-18), the Machine pane, Stop, an alarm or a lost connection.
- **X4** A proven Machine step, and a proven mill Workpiece step without reference points, is not shown. A step open at the opening stays in place, done or not, to the end.
- **X5** Steps use the tool-change guide's glyphs (disc, spinner, `Check`, `TriangleAlert`). Buttons have a 400 ms guard.
- **X6** Without homing: "Position unknown", then "Position is your word" with the You chip and no tick.
- **X7** On a mill, Earlier and Later are `StepBack` and `StepForward` with words, and are never greyed by the machine's state. A job without a map has no Earlier or Later. Every entry is named "Pass k of n, <operation>".
- **X8** A laser has no Entry group; the question names the line.
- **X9** The entry marker is the W59 target ring at the entry's travel target. It comes as work XY and the app places it with the page's job transform, on the active page of the footer's machine profile. The live head ring shows with it.
- **X10** Slice 5: the entry ring drags and snaps to the nearest released point, however far the pointer is; only Escape or a cancel restore (amended 2026-12-23). At one XY the latest pass wins. No candidate marks. (Mill only, amended 2026-12-22, X44.)
- **X11** The Start group is the Inline confirm Start variant in the bar: "Continue <name> from line <n> of <total>?", Cancel, "Continue from line <n>". Enter does not start. The focus goes to Stop after an accept.
- **X12** With the `bjx3` notice due, Start is the 13.3 block in the row's place from the opening.
- **X13** The W68 rewrite: states one press in the flow clears become steps, not causes.
- **X14** Opening focuses the first open step, never a done step's button and never the action. Escape returns the focus to Continue job.
- **X15** The Workpiece step shows only the changed axes, old → new. The zero is set, and the head jogged, in the Jog tab, with no copy in the bar.
- **X16** The workpiece confirms are one guarded press each, not armed: "Workpiece is set up" on a mill, "Head is on the point" (one point) or "Head is on 1" and "Head is on 2" (two points); done "Reference set" with the map. Every reference confirm is greyed "Machine is moving" while the head moves.
- **X17** Tool measurement reuses the guide's row look in the footer under "Tool measurement"; the bar mirrors the current row. The rows are app state from `Probed` and `PointsWritten`.
- **X18** New tool stands for "Tool is in". A measurement has no change-hold rows and no Release. A Stop during it restarts it.
- **X19** "Not started: Continue from line <n>" replaces the Restart line in other apps.
- **X20** The Machine step ships in slice 1 (Home, Alarm), so the most common stop (emergency stop, then Alarm) is not greyed.
- **X21** Machine and Workpiece are told apart this way: a changed **position** is the Machine step (rule a); a changed **offset** is the Workpiece step.
- **X22** Confirmations live with the open flow; a reopen asks again.
- **X23** No mark for the stretch that is cut again; the pass name in the bar carries it.
- **X24** State lines during the run keep the line numbers (W73 unchanged).
- **X25** A Z offset written by the flow's own tool measurement, or in the Jog tab while a mill's two-point step is open, is the new Z reference, not a workpiece change.
- **X26** Mill Tool, laser Workpiece and the Workpiece of a mill entry with two points show as done with a button beside them. The control the open step needs replaces the button in place, behind the 400 ms guard.
- **X27** A reference marker is a registration mark (ring crossed by two lines with an open centre), labelled "Reference point" (one) or "Reference 1" and "Reference 2" (two). It comes as work XY and is placed like the entry marker.
- **X28** No head ring while a reference step is open, so nobody jogs the ring onto a marker and confirms a zero map.
- **X29** A New tool or Workpiece moved press is kept for the interrupted entry until Start or the entry leaves. A reopen opens the step again, and a measurement starts at its first row.
- **X30** After a stop at a tool change (slice 3), the Tool step opens by itself with New tool. The Entry group reads "Stopped at a tool change" with Earlier and Later greyed until the measurement is done.
- **X31** Start's greyed cause for a pressed Workpiece moved is "Workpiece moved" (criterion 14).
- **X32** Two points are confirmed in a fixed order by one control in place, "Head is on 1" then "Head is on 2". Only the latest confirm is guarded by the 0.01 mm rule; jogging from 1 to 2 clears nothing.
- **X33** A distance mismatch shows the step failed with the spec's words, clears both confirms and returns to "Head is on 1".
- **X34** The done form shows the map in the head's terms, "Shift X <x>, Y <y> mm, turned <a>° clockwise / counter-clockwise" (shift only for one point), not old → new offsets. "Workpiece in place" shows a map carried from an earlier confirm. On a mill a Z written in the step adds "Z old → new".
- **X35** "Cannot turn line n: <word>" and "The turned job leaves the travel on <axis>" are refusals at Start: the Workpiece step fails with them and both confirms are cleared. They are never a cause of Continue job. The shift words of one point do the same (X57).
- **X36** With two points, the marker whose confirm is next is drawn in `--editor-accent`, the other in ink.
- **X37** After the reference step and while a shifted or turned job runs, the head ring is drawn through the inverse of the entry's map, so it stays on the design (not while a frame runs: X54).
- **X38** On a mill entry with two points, Workpiece moved stays in the Workpiece group in every state, beside Workpiece is set up when the step opened by itself.
- **X39** Set reference 1 and 2 live in the Jog tab's Points section, as a row group "Job references" for the job Start would start next (section 18), with the "Set from here" look of `3q0n` 7.4. Not on the job list's rows.
- **X40** The page's **Reference marks** switch is one `ToggleButton` row (the toggle button replaces the switch, `docs/ui-elements.md` section 6) in the Operations tab's Output group: on a laser page directly after the Start pick, on a CNC page after the machine line (and Tool order). It stays on and enabled when the job cannot make marks; a muted reason line under it says why. The row is absent when the machine's format never carries marks.
- **X41** The page's marks are drawn as job content, in the look of what makes them (the laser operation whose settings they burn with; the mill's cut look), at real size with a screen minimum and their number. They are the first moves in the Toolpath view and the play bar and count in the total time.
- **X42** A mark is moved by dragging it in the Select tool (move only, one undo step "Move reference mark"), kept inside the work area and 10 mm from the other mark. Switching the marks off and on again puts both back at their default places; there is no reset button and no position field.

Added 2026-12-22 for slices 2 to 8 (`adrs.md` as amended that day):
- **X43** After a connector restart on a machine that cannot home, the bar draws no step until the connector's first list after its position check. A crash during a run (Frage vqt3 A, answered 2026-12-22), or a head within 0.01 mm of 0 on every axis, is the reset case: "Position unknown", the Workpiece or reference step open by itself, Unlock in Alarm. Nothing names the restart. A list that shows the entry proven for a moment before identify's Alarm follows is handled by the "Comes back" rule (section 8).
- **X44** Only a mill entry ring with two or more placed points is a handle. A laser entry ring, and a mill entry with one placed point, gets no hover accent and no `grab` cursor.
- **X45** The entry ring's hit area is 16 px screen-space, the design system's "Handle hit-test radius", as in `adrs.md` X18 (lead's decision 2026-12-22).
- **X46** In the Continue mode a press within 16 px of a mill entry ring starts its drag and wins over an object under it. Every other press behaves as slice 1 built it. A pointer cancel restores like Escape; a release outside the canvas drops at the last snap. A drag is announced once, at the drop.
- **X47** The drag stays available while a mill's two-point reference step is open. The hovered ring and the next marker may both be accent for that moment; their shapes and the label tell them apart.
- **X48** A reference marker and the entry ring are never nudged apart. The ring lies over the marker, and the label (host text, 14 px from the centre) clears the ring and its casing.
- **X49** Focus point (laser) is greyed "Continue job" while a reference step is open, so that one press cannot send the head to the old place on a moved workpiece.
- **X50** On a CNC page the reason lines go in this order, the first that applies wins: "No marks: the first tool is a ball nose", "No marks: no stock on the page" (Frage ftcn A, answered 2026-12-22), "No marks: no room beside the work".
- **X51** On a page without stock, a moved pair of marks (kept from when a stock existed) is drawn and cut. A drag keeps it inside the work area and 10 mm from the other mark; there is no stock inset to keep it in.

Added 2026-12-23 after the reviews of slices 2 to 8 (the product owner's amendments of that day in `specification.md`):
- **X52** On a machine without limit switches, a Machine group that was shown and whose position the connector then proved without a confirm reads "Position known" (muted, no tick, no chip). Nothing claims homing or the owner's word.
- **X53** After a reset at a tool change on a machine without limit switches, the Tool step shows first; "Position unknown" and the open Workpiece step are inserted when the measurement is done and said once. No wire flag (Proposal of the product owner).
- **X54** The head ring follows the inverse map in the Frame row (flow open) and the Jog tab, not while a frame runs: Frame traces the page's own unshifted box.
- **X55** A two-point map whose midpoint moved 0.01 mm or less reads "Turned <a>° clockwise" or "Turned <a>° counter-clockwise", without a zero shift.
- **X56** The direction word is the canvas's: the machine angle's sign, negated on a laser whose machine origin is `top_left` or `bottom_right` (section 11).
- **X57** The one-point refusals "Cannot shift line <n>: <word>" and "The shifted job leaves the travel on <axis>" fail the step like the turn refusals (X35), with Head is on the point.
## 15. Slices: which notes apply

| Slice | Notes | Not yet |
|---|---|---|
| **1** (mill entry, laser exact, replaces Restart) | 1 (X1 to X3); 2 with Machine (homing machine), Entry and Start only; 3 rows "nothing changed" and "after an emergency stop"; 5 without the tool-change row; 6 entry marker without the drag; 7; 8 rows Homing, Sending, Connection lost, Moving and running; 9 with items 3 ("Stopped at a tool change"), 8 and 9; 10; 12; 16 | Workpiece ("Work offset changed" stays cause 8); Tool; the laser reference; the machine without homing (cause 9); the drag; reference points |
| **2** (workpiece) | adds the mill Workpiece and the **laser one-point step**: the Workpiece rows of 2, 3 rows "work offset changed" and "workpiece moved" (one point), 6 the reference marker and X28, X37 for the shift, 8 row "Jogging to a reference point", 11 the mill and laser one-point parts (done form "Shift X, Y"), X26 for the laser; removes cause 8. Amended 2026-12-22: the changed axes from `offset_change` (11), the marker beside the entry ring (6, X48), Focus point greyed during the reference step (X49) | the laser without homing (its reference step opens by itself in slice 4); two points |
| **3** (tool) | adds the Tool rows of 2, the tool rows of 3 (with "Z not set since the stop"), 5 the tool-change row, 8 Measuring rows, 11 Tool, X25, X26 for the mill, X29, X30; Frage d3et B; removes "Stopped at a tool change" as a cause and "start the job over". Amended 2026-12-22: a same-tool sensor job shows no Workpiece step after a Stop; an entry stored before slice 3 shows its Z line (11); the Tool step's opening state from `tool_need` (2, 11) | |
| **4** (no limit switches) | adds 4, the Machine-without-homing row of 2, 3 rows "no limit switches"; the laser's reference step opening on an unknown position; "Retract height unknown"; removes cause 9. Amended 2026-12-22: the connector-crash test with Frage vqt3 A (4, the crash row of 3, the restart row of 8 with its Alarm exception; X43); no Home where `ControllerSettings.homing` reads false, and the cause "Tool change needs a homed machine" for an entry with a change plan (4, 9) | |
| **5** (threads, drag, count) | adds the drag (6, X10), the barred-block rules of 5 for the drag; the press counts of 3 become tests. Amended 2026-12-22: the drag of `adrs.md` X18 with X44 to X47 (mill only, 16 px, the canvas in the mode, the end of a drag); the entry ring has its own field, so Focus point no longer takes it away (`adrs.md` X18) | |
| **6** (two points set by hand, laser) | adds 11 "Workpiece with two reference points" for the laser (X32 to X35); 6 two numbered markers (X27, X36) and X37 with the turn; 2 the two-point row; 3 the two-point laser rows; 7 the new greyed causes and the turn refusals; 12 the two-point description; 18.1 the "Job references" rows (X39) | marks made by the job; the mill |
| **7** (the laser job makes its marks) | adds 18.2 to 18.4 on laser pages: the switch after the Start pick (X40), the reason "Start is Head position", the crosses on the canvas (X41), the drag (X42), undo steps | the mill |
| **8** (the mill) | adds the mill's two-point step and X38, the mill's done form with Z; 2 the mill-with-points row and its common case; 3 the two-point mill rows; 18.1 on CNC pages; 18.2 to 18.4 on CNC pages with the reasons "first tool is a ball nose" and "no room", and the row absent for a dialect without Send. Amended 2026-12-22: the reason "no stock on the page" and its order (X50), a moved pair without stock (X51) | |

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
  - Tool step: "Same tool", "New tool", "Tool measured", "Tool measurement", "Measure", "Stopped at a tool change", "Z not set since the stop" (connector refusal, `adrs.md` X7);
  - Workpiece step: "Work offset changed", "Workpiece is set up", "Workpiece set up", "Workpiece in place", "Workpiece moved", "Head is on the point", "Confirm: the head is on the reference point", "Head is on 1", "Head is on 2", "Confirm: the head is on reference 1", "Confirm: the head is on reference 2", "Reference 1 set", "Reference set", "Shift X <x>, Y <y> mm", "turned <a>° clockwise", "turned <a>° counter-clockwise", "Head moved from the reference point", "Machine is moving" (the existing Take head position cause), "The points are <d> mm further apart than the marks", "The points are <d> mm closer together than the marks", "Cannot turn line <n>: <word>", "The turned job leaves the travel on <axis>" (the last four from the spec and `adrs.md` X12, X13), "Cannot shift line <n>: <word>", "The shifted job leaves the travel on <axis>" (added 2026-12-23, criterion 32 as amended), "Turned <a>° clockwise", "Turned <a>° counter-clockwise" (added 2026-12-23, X55), "Reference point", "Reference 1", "Reference 2" (the markers' labels);
  - Machine step without homing, added 2026-12-23: "Position known" (X52);
  - Tool step failures (section 8, amended 2026-12-23): "Probe did not touch", "Work Z not set", "Retry probe", the Jog tab's path words, and the list name "Tool measurement steps" of the footer rows;
  - Entry, added 2026-12-23: "Sending" (Earlier and Later's cause while the line goes out; an existing word);
  - entry words: "Pass <k> of <n>, <operation>", "line <n>", "Line <n> of <total>", "Earlier", "Later", "Earlier entry", "Later entry", "At the start of the job", "At the first cut of this tool", "At the proposed entry";
  - action causes: "Measuring", "Tool not measured";
  - Continue job causes: "Stopped at a tool change", "Retract height unknown", "Tool change needs a homed machine" (the existing S7-C23 words, now also a cause; added 2026-12-22);
  - Jog tab (section 18.1): "Job references", "Reference 1", "Reference 2", "not set", "Set reference 1", "Set reference 2", "Set reference 1 for <name>"; refusals "The job has started", "Too close to reference 1", "Too close to reference 2" (spec);
  - Output group (section 18.2): "Reference marks", "No marks: Start is Head position", "No marks: the first tool is a ball nose", "No marks: no stock on the page" (added 2026-12-22, Frage ftcn A), "No marks: no room beside the work";
  - Focus point cause (section 6, added 2026-12-22): "Continue job";
  - undo steps: "Reference marks on", "Reference marks off", "Move reference mark" (spec).
- **Not used** (they were in earlier drafts of these notes): "Same tool?", "Same", "New", "Tool not answered", "Zero is the same point", "Same zero point", "Start of <operation>", "Start of the job", "Length stored", the old → new offset form for a reference confirm, and any Notice for a shift left on the controller (nothing is written).
- **Doc amendments (amended 2026-12-22).** None is applied yet; each lands with the build, in the PR of the slice named, and `plan.md` lists each one as a task (`adrs.md` X10). Slice 1 (merged) left the "Restart from line" rows of `docs/design-system.md` and `0118` W65 to W78 as they were, so its items are carried into slice 2's PR. The slice is the one whose demo first shows the change.
- **Notes amended:**
  - slice 2 (with slice 1's carry-over): `0118` W67 (name and toggle), W68 (section 9), W69, W70, W76 and W77 (the in-row confirm is gone; the Start group is in the bar), W71 (the busy state is on the bar's action), W74 (the Not started text), W78 (the markers), W55 (Focus point's cause "Continue job" while a reference step is open, X49), W59 (the head ring through the inverse map, X37); `0132` section 11 (the row's actions and texts); `bjx3` 13.3 (the Continue sentence in the block);
  - slice 3: `3q0n` S7-C6 corrected to the built behaviour (`adrs.md` X10);
  - slice 6: `3q0n` 7.1 and 7.4 (the "Job references" row group);
  - slice 7: `0029` 6.3 (the Reference marks row in the laser Output group); slice 8: `0161` 8 (the same row in the CNC Output group).
- **Design-system rows:**
  - slice 2 (with slice 1's carry-over): "Operation bar" gains the variant **Continue bar** (step groups, a done step with a button beside it, a confirm that changes in place, Entry, and the Start variant at its end with no Enter-applies); "Inline confirm", Start variant: "Used by: Restart from line" becomes "the Continue bar (Continue job)"; "Job list (`0132`)": Continue job replaces Restart; the target ring is also the Continue entry marker, and the head ring row gains X37; new row **Job reference marker** (section 6, X27, X36; the on-screen labels stay "Reference point", "Reference 1", "Reference 2");
  - slice 3: "Machine controls": the checklist place for Continue, and the tool measurement rows outside a change;
  - slice 5: the target ring row names the entry ring as a handle (16 px, X44, X45);
  - slice 6: "Points section" (`3q0n`): the "Job references" group (X39);
  - slice 7: new row **Job reference marks (page)**: the switch, the reason line, the look and the drag (section 18, X40 to X42); slice 8 adds the CNC reasons (X50, X51).
  - No new token. The row names follow the code's `job_reference` names (`adrs.md` X9), apart from the typed move's "Reference control" and `--reference-mark`.

## 17. For the product owner and the architect

Settled since the first draft:
- The Machine step on a changed position, the Workpiece step on a changed offset: criteria 11 and 13 (X21).
- One guarded press for each confirm: criteria 12, 14 and 28.
- "Not homed" and "Alarm" as the slice 1 Machine step: criterion 1.
- The marker arrives as work XY and the app places it: criterion 2 and `adrs.md` X2 (section 6).
- The laser step without explanatory text: criterion 14.
- "Tool not measured": criterion 17.
- The drag in slice 5: the spec's flow step 4.
- The list entry: `adrs.md` X2 (`entry_points`, `reference`, `references`).
- The continue request: X4 (`ContinueJob`, `references`).
- A measurement outside a change: X7 (existing commands; rows from `Probed` and `PointsWritten`).
- "Cannot home": X8 (`$22=0`).
- The flow's own Z: X6, X11 rule a and X16.
- The laser re-zero trap: X11 (the reference point), and no controller write at all: X12.
- The head ring during the reference step and a turned run: X28 here, `adrs.md` X12.

Applied by the architect and the product owner (kept with their numbers, as the spec cites them):
1. **"Workpiece moved"** as Start's greyed cause after a press on Workpiece moved: criterion 14 (X31).
2. **Slice 3 opening states:** the Tool step opens by itself with New tool after a stop at a tool change, and the Entry group waits with "Stopped at a tool change": criterion 16 (X30).
3. **Scenario A's "Z is set"** without a Z write since the stop is refused at Start as **"Z not set since the stop"**: criterion 17, `adrs.md` X7.

Settled on 2026-12-17 by the lead, now in `specification.md` (criteria 2, 27, 28, 32, 36, 39) and `adrs.md` (X14, X16) as these notes ask; kept here as the record:
4. **Architect and PO, criterion 32 "Start stays greyed".** "Cannot turn line n" and "leaves the travel on X" need the remainder text and the travel, and the confirms reach the connector only with `ContinueJob`. The app may not hold the text (a foreign file, a job from another client). These notes show both as a **refusal at Start** (X35). If they should grey Start before the press, the app needs them from the connector (for example a check on the confirmed points), or criterion 32 reads "Start is refused".
5. **PO and architect, criterion 28 "the last confirmed point".** The operator must leave reference 1 to reach reference 2. These notes guard only the latest confirm and fix the order 1 then 2 (X32), which matches `adrs.md` X13 (the connector checks `Q2`). Please word criterion 28 so.
6. **Architect, an X or Y offset change during the two-point step.** Criterion 28 clears the confirms; X16 says such writes are absorbed (the confirms are machine XY). These notes follow the criterion (clear both; a mill's Z write clears nothing). Drop the clearing if it serves nothing.
7. **PO, criterion 2 "The marker is the only canvas mark this feature adds".** Slices 2, 6 to 8 add the reference markers and the page's reference marks. Please limit that sentence to slice 1 or to the entry.
8. **Architect, the marks in the job's box.** The Frame, the bed check and the total time should include the marks (the operator frames to see where they land on the material, X41). `adrs.md` X14 does not say whether the job bounds that Frame uses contain them.
9. **Architect, a moved mark closer than 10 mm.** X14 leaves a moved mark unchecked; X13 then falls back to one point. These notes keep the drag 10 mm away from the other mark (X42), so the switch never silently makes a pair that cannot turn.
10. **PO, criterion 27 "held or waiting in the list".** These notes offer Set reference for the job Start would start next only (X39), not for every waiting row: marks set now belong to the workpiece on the bed now. A later waiting job gets its points when it is next.
11. **PO, the spec's "UX notes" section** still says slices 6 to 8 are not in these notes; they are now (sections 2, 3, 6, 7, 11, 18).

Raised 2026-12-22:

12. **The entry ring's hit area.** Answered: 16 px screen-space everywhere (lead's decision 2026-12-22); `adrs.md` X18 now says so (X45).
13. **Focus point during the reference step (X49).** Answered: a frontend cause, no connector change; `adrs.md` X10 lists the `0118` W55 amendment as a slice-2 task.
14. Items 8 and 9 above are answered by `adrs.md` X14 (the job's box with the marks, and the 10 mm rule); this file keeps them as the record.
15. **The list around a connector restart.** Answered by `adrs.md` X8 "What the list shows around a connector restart": before the first position the entry carries "No position from the machine" and no unproven step, and the check and its list go out in the same `Machine::handle` call. Its one exception (identify found Alarm) is designed in section 8's restart row.
16. **For the lead, the "require home" refusal on a machine without homing (`adrs.md` X8).** With that connector setting on, a `$22=0` machine is refused with "Home the machine first", a Home that cannot run there. These notes keep the existing words (section 4) and add none; whether the setting should be offered at all on such a machine is outside this story.
17. **For the lead, a word clash.** The marker labels "Reference point", "Reference 1" and "Reference 2" are this story's words (criterion 14, 28). The design system already uses "Reference point" as the name of the typed move's nine-point radiogroup and `--reference-mark` (red) for its canvas marks. The two read apart by place (a control name in the Move chip; a label on a crossed ring in the Continue mode), and these notes never use `--reference-mark` for this story's markers or marks (section 18.3). The labels stay as the spec words them unless the customer wants a change.
18. **Settled 2026-12-23 by the product owner** (`specification.md`, the dated lines of criteria 17, 18, 20, 23, 30, 32, 33) and written into these notes: Start reads "Tool not measured" before New tool at a stop at a change; a mill always shows the Tool step; a Stop then a jog without limit switches asks one confirm; a reset at a tool change shows the Tool step first (X53, no wire flag); a drop always snaps; the direction word is the canvas's (X56); the shift refusals (X57); an entry that holds a turn always gets the two-point step, never one point.

## 18. Reference points by hand and reference marks on the page (slices 6 to 8)

One mechanism with two sources (`adrs.md` X12): the job makes the marks, or the operator sets the points by hand. The flow of sections 2 and 11 does not care which. The customer asked for a small surface: one row group in the Jog tab, one switch on the page, the marks themselves on the canvas. No fields for the positions, no own marking tool, no third point.

### 18.1 Set reference 1 and 2 (slice 6; slice 8 on a mill; criterion 27; X39)

**Where.** In the Jog tab's **Points** section (`3q0n` 7), as a row group **"Job references"** before "Work zeros". The operator is in the Jog tab anyway, jogging onto his mark; the rows sit where every other "set the head's position as a point" action sits (Set work zero here, Set from here), so consistency replaces a hint. At 800 x 600 the pane opens full and the rows stay in view while jogging.

**When it shows.** Owner apps only, while the connector holds a job that has not started and that Start would start next: the held job of the job block, else the first waiting row of the job list. Absent otherwise, as the Temporary offset row is absent while it is zero; absent when the connector answers `SetJobReference` with `UnknownType` (an older connector: no hand points, `adrs.md` X15). Another waiting job gets its rows when it is next.

**Rows** (the `3q0n` 7.4 grid and its fixed action columns):
- Caption row: "Job references · box.gcode · machine coordinates" (the name middle-cut to keep one line).
- Two rows, lead glyph `Crosshair`, names **"Reference 1"** and **"Reference 2"**; the coordinates as the other rows ("X 40.000 Y 60.000", 3 decimals, machine XY as the connector stored them), or **"not set"** muted.
- Actions: the Go to cell stays empty (as on the Temporary offset row), **Set** (`LocateFixed`, name **"Set reference 1 for box.gcode"**, tooltip "Set reference 1"), no third action. A second Set replaces the point (criterion 27). To change source, the operator sets both again; there is no clear.
- **What it sends:** `SetJobReference { job_id, index }`; the connector takes the head's position itself. While waiting the Set cell is busy (`LoaderCircle`). The row's coordinates are the answer; no notice.
- **Greyed** with the Take head position causes: "Machine is moving" (Running, Homing, a jog), "Controller state: <word>", "No position from the machine", "Connection lost", in the first-cause-wins order of 7.
- **Refused** in the connector's words in the Points section's failure line (alert): "Too close to reference 1" (or 2), "The job has started" (the race: the job started from another app).
- The job list row and the job block are unchanged; the points belong to the job, and the canvas shows nothing for them before the job runs (a hand mark is not in the design).
- **Not counted** in the press counts (setup before Start, criterion 38). Each press is one `admin.log` line (criterion 27).

### 18.2 The Reference marks switch (slices 7, 8; criteria 35, 39; X40)

**Where.** One 28 px `ToggleButton` row (amended 2026-12-23: `PanelSwitch` does not exist in the frontend), **"Reference marks"**, in the Operations tab's **Output** group:
- laser page: directly after the **Start** pick (`0029` 6.3). Start says where the job is placed; the marks are how it is found again, and Start = Head position is one reason the job makes none.
- CNC page: directly after the machine line, and after **Tool order** when that shows (`0161` 8). The marks are cut with the first tool, which Tool order decides.

It is found where every other "how is this job produced" setting of the page is (machine line, Start, Tool order), one row below the common path's operation rows, never in the bar, never in a menu. It takes no Tab stop beyond its own and needs no label beyond its name.

**Absent** when the page's machine writes a format that never carries marks (a LightBurn file or an add-on writer on a laser, a CNC dialect without Send; criteria 35, 39, `adrs.md` X14): the format is fixed per machine, so the row would be a dead control on every such page. Nothing is drawn on those pages.

**States.**
- **On** on every laser and CNC page this build creates (Frage 6v2g B); **off** on pages of documents saved before (criterion 35, Proposal). The switch is never greyed: it is the operator's choice and is kept when the job cannot follow it.
- **Reason line** (X40). When the switch is on and the job makes no marks, one line under it, 12 px `--panel-muted-fg`, a state, not a tip:
  - "No marks: Start is Head position" (laser, criterion 38);
  - "No marks: the first tool is a ball nose" (mill, criterion 39);
  - "No marks: no room beside the work" (mill: no corner place inside the stock, outside the keep-out zones and the grown toolpaths, criterion 39).
  - **Added 2026-12-22 (`adrs.md` X14 note "a CNC page without stock"; Frage ftcn A, answered 2026-12-22, narrows Frage 6v2g B "on by default"; criterion 39; X50):** "No marks: no stock on the page". It shows on a CNC page with no stock and no moved pair, which includes every new mill page until a shape is converted to stock (`5mrn`). The switch stays on and is never greyed. Converting a shape to stock makes the marks appear at their default places and removes the line, with no notice. Removing the stock again brings the line back, unless the pair was moved (X51).
  - **Order on a CNC page (X50; first that applies wins):** "the first tool is a ball nose", then "no stock on the page", then "no room beside the work". The tool reason comes first because drawing a stock does not help it, so the operator never draws a stock for marks that still would not come.
  - Answered A on 2026-12-22. Under B the "no stock" line would go and the marks take laser-like places; under C a new mill page would have a stock and the line never show; neither chosen.
  With marks made, no line. The switch's accessible description is the reason line, when there is one.
- **Press:** one undo step, "Reference marks on" or "Reference marks off". Off removes the register (`adrs.md` X14), so switching on again puts both marks back at their default places; this is the reset for moved marks.

### 18.3 How the marks look on the page (criteria 36, 39; X41)

They will be burned or cut, so they look like the job, not like an aid. On by default, an operator sees them beside his work on the first view of a new page. Amended 2026-12-22 (Frage ftcn A, answered 2026-12-22): this holds for a **laser** page. A new **mill** page shows its marks once it has a stock, and until then shows the reason line of 18.2.
- **Laser:** each mark is the cross the job burns, two 6 mm lines at real size, drawn in the look of the operation whose speed and power it uses (the job's operation with the least energy: its colour and line as in the Operations view), plus its number "1" or "2" (11 px, the same colour, screen-constant, 3 px up and right of the cross's end). A cross is never drawn smaller than 12 px across on screen.
- **Mill:** each mark is the spot the first tool cuts, a filled disc of the spot's real width (a V-bit or drill at 0.3 mm depth, a flat end mill its diameter) in the cut look (`--cut`, as a Profile's tool band), with a 1 px `--cut` ring and its number as on a laser. Never smaller than 8 px across on screen.
- **Never** the registration-mark green (`--reg-mark`, "never runs"), never the red `--reference-mark` of the typed move's nine reference points, never the user-origin cross, never the flow's reference marker: those mean "does not burn".
- They draw only on a page whose job has something to burn or cut (their places come from the job's bounds); with no marks made (18.2) nothing is drawn.
- **Toolpath view and play bar:** the marks are the job's first moves (mark 1, then mark 2), as the job runs them; the total time counts them; Frame covers them (section 17, item 8).
- Not in the Layers panel, not selectable, not exported as artwork (they are output of the job, as the toolpath is), not hit by a marquee.

### 18.4 Moving a mark (criterion 36; X42)

- **In the Select tool**, a mark is a handle: hovering within 8 px of its cross or disc (the object hit-test tolerance) shows it in `--editor-accent` with the `move` cursor. **Objects win:** a mark is grabbed only where no object is hit, so a press or marquee meant for the work near a corner never moves a mark. A press and drag moves only that mark; it follows the pointer, kept inside the work area (laser: by the mark's half size, X14) or the stock inset by the tool radius (mill) and at least 10 mm from the other mark (it stops at that distance). Escape during the drag puts it back. A drop is one undo step **"Move reference mark"**; both marks' places are then stored (`at`), and a moved mark is not checked against the work (criterion 36).
- **A CNC page without stock (amended 2026-12-22, `adrs.md` X14 note; X51).** Marks show here only as a moved pair (`at`), kept from when the page had a stock. They are drawn, cut and dragged as any moved mark, kept inside the work area and 10 mm from the other mark. There is no stock inset to keep them in. Switching the marks off and on again on such a page removes the pair and shows the line "No marks: no stock on the page" (18.2).
- No snapping beyond the tool's own, no rotate or resize, no position fields, no keyboard form (the default places and the reset of 18.2 are the keyboard path). Another tool shows the marks but does not move them.

## Links

- Spec: [specification.md](specification.md); architecture: [adrs.md](adrs.md) (X2, X4, X7, X8, X11 to X16, "Lead decisions").
- Notes: `specs/0118-machine-control/ux-notes.md` (2e), `specs/0132-connector-job-queue/ux-notes.md` (11), `specs/3q0n-machine-setup-and-jog/ux-notes.md` (6, 7, 11), `specs/0029-laser-job-preview-and-output/ux-notes.md` (6.3), `specs/0161-cnc-output/ux-notes.md` (8), `specs/bjx3-safety-notices/ux-notes.md` (13.3).
- Code: `frontend/src/components/panel/JobList.tsx`, `RestartConfirm.tsx`, `SafetyChecklist.tsx`, `ToolChangeGuide.tsx`, `MachineToolbar.tsx`, `frontend/src/components/CropBar.tsx`, `SimplifyBar.tsx`, `frontend/src/components/machinePane/PointsSection.tsx`, `frontend/src/lib/machineControls.ts`, `frontend/src/lib/jobList.ts`.
