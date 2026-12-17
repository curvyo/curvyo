# Continue job: bring an interrupted job back to work in one guided flow

Status: Draft (2026-12-17; Fragen 7jw6 and d3et open, each with a default)
Priority: Should (Proposal)
Origin: Customer, 2026-12-17 (translated, complete): A machine can stop for many reasons: the connector crashes, the emergency stop was pressed, the workpiece flew off, a cutter broke, or (later, an AI camera detection) milling cannot go on. The operator repairs things, and then the machine has to be started again. The idea: go back to the home reference to make sure the workpiece is where it should be, then continue from that point. It must be as simple as possible to operate; it is stupid to do it all by hand and then step forward through the program. Cutting something again is not bad on a mill, nothing more is removed. On a laser it matters, it gets darker, so a laser must continue quite precisely where it stopped. A thread cut twice is bad; it must be done in one go, but that part is lost anyway when the machine stops. The product owner's four gaps (below) and the one-flow shape are Proposals the customer accepted as the story's content; every other choice marked **(Proposal)** is vetoable at the demo.

Companion files: `adrs.md` (architect, decisions X1 to X10, owns Frage 7jw6) and `ux-notes.md` (ux-engineer, owns Frage d3et). This file says what the customer can observe; the others say how.

## Problem and goal

Today an interrupted job has one button, **Restart from line n** (`0132` criterion 12, `0118` criteria 38 and 39). It does not fit what happens after a real stop:

1. **The entry line is fixed.** It is the last acknowledged line minus the planner size. After a broken cutter the operator needs to go further back, and cannot.
2. **A new tool has another length.** Nothing makes the operator measure it before the cut goes on.
3. **The workpiece was set up again.** Homing proves the machine, not the workpiece. A changed work offset refuses the restart ("Work offset changed", `0132` criterion 12 a), exactly when the operator has repaired and set zero again.
4. **A machine without limit switches cannot home.** Today it gets no restart at all ("Not homed").

Goal: after the repair, the operator presses **Continue job** once and is led through only the steps that are needed, then the job carries on at the right place. No hand work, no stepping through the program.

**One-line meaning (Frage nwj8 A, customer 2026-12-17):** *Continue job* brings an interrupted job back to work: it checks that the machine, the tool and the workpiece are where the job expects them (asking only for what it cannot prove), proposes the place to start again, and runs the job on from there.

**Where to start again (Proposal):**
- **Laser and any burn job:** the exact line, as today (a few segments near the stop may burn twice, none is skipped). No "earlier".
- **Mill:** the start of the pass that was running, with an **Earlier** step back to the previous pass, then operations of the same tool. Cutting again is harmless on a mill. Earlier never goes back across a tool change (the spindle holds the later tool).
- **Threads and similar** (bkdk's barred restart points: tool change, probe, thread): never inside; only the start of the operation. Curvyo writes no thread today; the rule matters for foreign words and for change and probe spans.

## What exists today and what changes

| Today | Source | Slice that changes it |
|---|---|---|
| Entry line is the acknowledged line minus the planner size, never before the run's first line | `0132` c12 d, `0118` c39 | 1 (mill: the floor is the first cut of the current tool; a laser keeps today's rule) |
| Mill jobs refused: "Restart is not available for mill jobs yet" | `0118` c38 amendment 2026-12-17 (Frage zgx8 A) | PR 719 (assumed merged first) lifts it; slice 1 removes the text |
| Spindle restart retracts to a safe Z, spins up with a dwell, descends at feed | PR 719 `fix/mill-restart-retract` (open) | used by slice 1, unchanged; a machine without homing retracts differently (slice 4) |
| A mill entry after a probed or planned tool change, or after a grblHAL canned drill, is refused ("Cannot rebuild the state before line n") | `adrs.md` table, `modal::before` | 1 (released at pass starts of Curvyo's own jobs; canned drills stay a known limit) |
| Work offset changed: refused, "Work offset changed" | `0132` c12 a, `0118` c14, c38, W68 | **2** (mill: becomes a step; laser: depends on Frage 7jw6) |
| Not homed / Alarm: refused (a cause) | `0132` c12 a, `0118` c13, W68 | **1** on a machine that homes (becomes the Machine step: Home, Unlock); **4** on a machine that cannot home |
| Tool length not asked after a restart; a sensor job (scenario C) is refused "start the job over" | `3q0n` S7-C16 asks only inside a planned change hold; `adrs.md` X7 | **3** |
| Restart is a button in the job row; no mark on the canvas | `0118` ux-notes W67, W78 | 1 (button becomes Continue job, a toggle; W78 changes) |
| Confirm: "Restart <name> from line n of total?", armed press, no default | `0132` c12 b, Frage 391 C | stays as the Start step of the flow (armed, no default, Enter does nothing) |
| `admin.log` line per restart (job, name, line, owner) | `0132` c13 | 1 (entry line and kind); 2 to 4 add the confirmations |
| Wire message `RestartFromLine` | `0132`, e7py | stays as an alias for the proposed entry; no app sends it any more |

## The flow, step by step

One guided flow, opened from the interrupted job's row as a canvas tool: the **Continue bar** (an options bar with step groups) and one entry marker on the canvas; nothing pops up in the panel (customer rule; `ux-notes.md` sections 1 and 2). A step appears only when it is needed; a step that is already proven when the flow opens is not shown. The steps, in order:

1. **Machine.** On a machine that homes: not proven where it is (not homed and the machine position differs from the stored one by more than 0.01 mm, or Alarm): **Home** (or **Unlock** in Alarm), one press. A changed machine **position** is a Machine matter, never a Workpiece one. On a machine that cannot home: slice 4.
2. **Tool.** Mill only, slice 3. "Same tool?" with Same / New (Frage d3et, default A: asked every time). New: the tool length is measured as the machine's tool-change description says (`3q0n` slice 7: touch plate, sensor, plate on the workpiece; scenario A is the operator pressing "Z is set"). The step ends when the length is measured.
3. **Workpiece.** Slice 2. The controller's work **offset** differs from the stored one. Then: set zero again in the Jog tab with **Set work zero here** (`3q0n` S4c), then press **Workpiece is set up**. The step shows the changed axes, old and new. A changed offset alone is no longer a refusal on a mill. A Z offset written by this flow's own tool measurement is the new Z reference, not a change.
4. **Entry.** Mill only. The proposed entry shows as a marker on the canvas and as a name and line in the bar; **Earlier** and **Later** step through released entry points (Later never goes past the proposal). Slice 5 lets the operator also drag the marker, only to released points.
5. **Start.** The existing armed confirm, "Continue <name> from line n of total?", no default. Pressing it moves to the entry safely (mill: retract, spin up, descend at feed; laser: laser off) and runs the job on.

Every state that stops Start names its step in the bar or its cause in words. The operator never has to puzzle (customer: permit over refuse).

## Acceptance criteria

Criteria are numbered across slices and the numbers stay fixed (`adrs.md` and `ux-notes.md` refer to them). **Slice 1 is the smallest useful one.** Tests on the virtual GRBL for core and connector; golden files for any new message (protocol additive).

### Slice 1: Continue job with an earlier entry on a mill

1. Given an interrupted job and an owner, when the owner opens the job row, then it offers **Continue job** in place of **Restart from line** (Frage ckph A; it is a toggle: a second press closes the flow without sending), and a member sees the row but no button (as today). It is greyed with its cause in words, by the order of `ux-notes.md` section 9. A state that one press in the flow clears is a step, not a cause: on a machine that homes, "Not homed" and "Alarm" are the Machine step from this slice on (Home, Unlock). Until slice 2, "Work offset changed" stays a cause; until slice 4, "Not homed" and "Alarm" on a machine that cannot home stay causes.
2. Given the flow is open on a mill job, then the bar shows the entry as a position and a name ("Pass 3 of 5, Pocket 2", and its line) and the canvas shows one entry marker at the point the connector's move to the entry goes to, drawn on the active page whose machine profile is the one of the machine footer; on any other page there is no marker and the bar alone names the entry. The marker is the only canvas mark this feature adds (the head ring is an existing mark; changes ux-notes W78). A job without a job map (criterion 10) shows "Line n of total" and no pass name.
3. Given a mill job interrupted inside a cut, then the proposed entry is the start of the pass that was running, not later than the line today's restart would offer (`0132` criterion 12 d), and not before the first released entry point of the tool that is in the spindle. Given a tool change lies between that line and the last acknowledged line, then slice 1 offers no entry and the cause reads "Stopped at a tool change" (slice 3 lifts this).
4. Given the entry is a pass start, when the owner presses **Earlier**, then the entry moves to the start of the previous pass; at an operation start it moves to the start of the previous operation of the same tool; at the first released point of that tool Earlier is disabled with "At the start of the job" (when a tool change lies before it: "At the first cut of this tool"). **Later** undoes it and is disabled at the proposed entry with "At the proposed entry".
5. Given a job with a tool change, probe or foreign thread word, then no entry lies inside it and Earlier never crosses a tool change: the entries stay within the run of the tool in the spindle, and a point inside a change or probe span of the job's stored change plan is not released. A known limit: a grblHAL job has no released point after its first canned drill cycle (row in `docs/technical-debt.md`).
6. Given a laser job, then the proposed entry is the exact line of today's rule (`0132` criterion 12 d), there is no Earlier and no Later, and the bytes of the restart are those of today's restart (a golden shared with `0132` criterion 12 tests).
7. Given an entry on a mill, when the owner confirms, then the connector sends the PR 719 sequence: retract to the safe height, spindle on with its dwell, travel above the entry, descend at feed, then the job from the entry (checked line by line on the virtual GRBL, also for an entry after a planned or probed tool change), and the list entry becomes the current job at the entry. The old wire message `RestartFromLine` is handled as a continue with the proposed entry.
8. Given Stop, an alarm or a loss before the entry is reached, then the entry returns to the list unchanged (as `0118` W74), other apps read "Not started: Continue from line n", and Continue job is enabled again at once.
9. Given a continue, then `admin.log` records one `continue-job` line with the owner, job, entry line and the kind (proposed, earlier by n steps), written when Start is pressed. Later slices add each confirmation with its old and new values to that line (extends `0132` criterion 13).
10. Given a mill job whose text has no job map (a foreign file, a job sent by an older app, a map that did not arrive), then the proposal is the line of today's rule, Earlier and Later are absent (not greyed), and nothing is refused for this reason (permit over refuse).

### Slice 2: the workpiece was set up again

11. Given a mill job and the controller's work offset differs from the stored one, when Continue job opens, then the bar shows the **Workpiece** step with the changed axes, old and new, and the work zero is set again with **Set work zero here** in the Jog tab; the flow no longer refuses with "Work offset changed" (changes `0132` criterion 12 a, `0118` criteria 14 and 38 and W68; accepted behaviour). A changed machine position alone opens the Machine step, not this one. Laser: Frage 7jw6 (criterion 14).
12. Given the Workpiece step, then Start stays greyed ("Work offset changed") until the owner presses **Workpiece is set up**: one press, ignored for 400 ms after the button appears, not an armed double press (so that criterion 24's one press per confirmation holds); the old and new offset are logged with Start in `admin.log`.
13. Given the offset is unchanged and the machine is proven (homed, or the position is unbroken at the stop position within 0.01 mm, `0118` Frage 390 C), then the Workpiece step is not shown and nothing is asked.
14. Given a laser job, with Frage 7jw6 at its default A: a changed offset keeps today's refusal as a cause ("Work offset changed", no step), and the Workpiece step exists on a laser only when the position is unproven (slice 4), with the one-press confirm "Workpiece has not moved" and no explanatory text. The entry stays the exact line. With answer C the step and its wording are the mill's, the laser confirm reads "Zero is the same point", and criterion 11 holds for lasers; with answer B this criterion is replaced by a reference-point step in its own slice.
15. Given the confirm was given and then the offset changes again before Start, then the confirm is cleared and the step returns; the connector refuses a confirmed offset that is no longer the controller's, and the bar shows the step again.

### Slice 3: a new tool needs its length

16. Given a mill job with a tool, then the Tool step asks "Same tool?" once per open flow (Frage d3et, default A); **Same** continues, **New** starts the measurement of `3q0n` slice 7 for the machine's scenario (A: operator confirms "Z is set"; C: the sensor measures; B, D: the probe sequence with its guide rows, shown in the footer under "Tool measurement"). A Z offset written by the measurement itself is the new Z reference: it is never "Work offset changed" and never asks the Workpiece confirm. A sensor job (scenario C) is measured again even for Same after a Stop (the soft reset clears the tool length), and "start the job over" goes. A stop inside a tool change gets its entry here: after a measured new tool, the first pass of the new tool's run. Other answers: B has no question and a **New tool** button (one press less); C asks only after an alarm, reset or lost controller.
17. Given New and the measurement not finished, then Start is disabled with "Tool not measured" (and "Tool not answered" while the question is open; cause order of `ux-notes.md` section 7); a probe that does not touch ends as `3q0n` S7-C9.
18. Given a laser job or a job without a tool, then the Tool step is not shown.
19. Given Stop, an alarm or a loss during the measurement, then the measurement result is discarded and the step starts again (as `3q0n` S7-C17); steps already proven stay done unless the status unproves them.

### Slice 4: machines without limit switches

20. Given a machine that cannot home (`$22=0` as read from the controller; unknown behaves as today), then the Machine step does not offer Home; the position is proven by the Workpiece step with its confirm whenever the controller was reset, lost power or alarmed since the stop (the position is then unknown; in Alarm the Machine group offers Unlock), and not at all after a connector crash or a plain Stop with an unchanged position (Frage 7hac, A).
21. Given such a machine and the Workpiece step confirmed, then Start is possible and the Machine group reads "Position is your word" (the connector's homed flag stays false; nothing claims a measured position). Start retracts in work coordinates to the job's safe height, else to the highest Z of the rapids before the entry, never with `G53`; if neither is known no entry is released ("Retract height unknown"). Laser: criterion 14 decides what the confirm says and whether a re-zero is allowed.
22. Given a machine that can home, then nothing in this slice changes its flow.

### Slice 5: the drag, and the cost

23. Given the entry marker, then it can be dragged: it snaps to the nearest released entry point at or before the proposal (several passes at one XY: the latest), Escape during the drag restores the entry, and no marker can be placed inside a tool change, probe or foreign thread word; Earlier and Later remain the keyboard path.
24. Given all steps, then the presses from the **Continue job** press up to and including the press that starts the machine are exactly: laser, nothing changed: 2 (Continue job, Continue from line); mill, nothing changed: 3 (Continue job, Same, Continue from line; 2 before slice 3 or with answer B of Frage d3et); plus one for Home, one for each confirmation, one for each Earlier, one for the laser safety tick when due; new tool: 4 for scenario A or C, 7 for B or D (`ux-notes.md` section 3). Presses in the Jog tab are the operator's setup work and are not counted. Tested on the virtual GRBL for: stop with nothing changed, after a reset with Home, moved workpiece, new tool.

## Accepted behaviour this story changes

Each needs the customer's veto chance at the demo; the first four are inside the answers already given.
- **Restart from line is replaced** by Continue job, with its texts ("Restart <name> from line", "Not started: Restart from line n") and the in-row confirm (Frage ckph A).
- **"Work offset changed" is no longer a refusal on a mill** but the Workpiece step (slice 2); on a laser it follows Frage 7jw6.
- **"Not homed" and "Alarm" are no longer refusals** on a machine that homes (Machine step, slice 1); on one that cannot home they become the Workpiece confirm (slice 4, Frage 7hac A).
- **Mill jobs can be restarted** ("Restart is not available for mill jobs yet" goes; PR 719 and Frage zgx8 A).
- A mill entry may now lie before the ceiling of today's rule, at a pass start of the tool in the spindle (`0132` criterion 12 d, `0118` criterion 39 apply fully only to lasers).
- A mill entry after a probed or planned tool change, formerly refused, is allowed at pass starts of Curvyo's own jobs.
- A sensor job (scenario C) is restartable after a measurement (slice 3; "start the job over" goes).
- The canvas gets one mark for a restart entry (W78 changes) and the Restart confirm lives in a bar instead of the row.
- The armed confirm of `0132` criterion 12 b stays as Start; the workpiece confirm is one guarded press, not armed.

## Out of scope / Later

- A camera stop (a detection that milling cannot go on) is only one more cause of the interrupted state, not part of this story; its own spec joins the cause list (`785t` camera, later).
- Restarting a job that did not stop (a plain resume after Pause stays `Resume`).
- Resuming inside a tool change or a probe (bkdk bars those points; the entry is the operation start).
- Continuing a thread in the middle (never offered; Curvyo writes no thread today).
- Embroidery, cutting plotter and other families: their entry rules come with their writers (one family at a time, `CLAUDE.md` §6). This story covers laser and mill.
- Moving restart points to the canonical program (bkdk); restart stays on dialect text and on the job map sent beside it.
- Hint or tip texts, success toasts, dialogs (customer rules).

## UX notes

See `ux-notes.md` (ux-engineer, 2026-12-17): the Continue bar and entry marker (sections 1, 5, 6), step look and press counts (2, 3), causes (9), keyboard (10), Workpiece and Tool (11).

## Answered questions

- **Frage nwj8 (K0X2-MEANING): A** (customer 2026-12-17). The one-line meaning stands as written: "Continue job brings an interrupted job back to work: it checks that the machine, the tool and the workpiece are where the job expects them (asking only for what it cannot prove), proposes the place to start again, and runs the job on from there."
- **Frage ckph (K0X2-REPLACE): A** (customer 2026-12-17). Continue job replaces **Restart from line**; the old button, its confirm and its fixed entry go in the same PR, the safety rules a to d of `0132` criterion 12 stay inside Continue job.
- **Frage 7hac (K0X2-NOHOME): A** (customer 2026-12-17). On a machine without limit switches the operator sets the work zero again and confirms the workpiece (slice 4); shown as "Position is your word". Not needed after a connector crash with an unchanged position.

## Open questions

Each has a default and the spec holds with the default; nothing blocks slices 1, 3 and 5 except as noted.
- Frage 7jw6 (X0K2-LASER-ZERO), text in `adrs.md`: how does a laser job continue after the workpiece moved? Recommendation and default **A** (only if the workpiece did not move; a changed G54 is refused as today). Changes: criteria 11 (laser part), 14, 15 and 21 (laser part); B adds a reference-point slice and rewrites 14; C makes 14 the mill's step with the confirm "Zero is the same point".
- Frage d3et (K0X2-SAMETOOL), text in `ux-notes.md`: does Continue job ask "Same tool?" every time on a mill? Recommendation and default **A** (every time). Changes: criterion 16 (B: no question and a New tool button; C: asked only after an alarm, reset or lost controller, which needs the stop cause stored) and criterion 24 (B: one press less on a mill; C: one less after a plain Stop).

## Not verified (assumed about code and other specs)

Settled by `adrs.md` (no longer open): the text carries no pass or operation start (a job map beside the text, X1); `Set work zero here` is built; the stored interruption carries acknowledged line, position and offset; the change plan is per job and was memory-only (stored, X5); `ProbeZ` does not exist (slice 3 uses `Probe` and `SetPoint`, or a new owner message, X7); `admin.log` records no confirmations today (extended); a laser re-zero collides with the user origin (Frage 7jw6).

Still unknown:
- That PR 719 merges first and that its retract, spin-up and descent are right on a real mill (it says "not yet tried on a machine"). Slice 1 needs it; criterion 7 repeats its sequence.
- That the pass-start rule gives one start per item and depth for every operation kind (pocket, adaptive, face, bore, chamfer, V-carve); only drilling and the pass writer were read.
- That GRBL's soft reset clears the tool length offset, and which boards reset when the port opens (a reset loses the position; criteria 20 and 21 rely on detecting it).
- That the virtual GRBL accepts an entry after a probed or planned change (the path is untested), and where the app maps the entry to the canvas for a CNC job.
- How a measurement outside a change is carried: the app drives `Probe` and `SetPoint` (architect X7) or a new owner message that reports as the guide does (UX section 17, point 10); not decided between the two files.
- Whether a stop cause is stored (needed only for answer C of Frage d3et).
- `3q0n` S7-C6 says a restart into a scenario C job "snaps back to the first line of the change"; the code refuses the whole job; one of the two is corrected (slice 3).
- The admin event type and any parser of `admin.log` lines.

## Links

Requirements: R-MFG-013 (a started job runs to its end), R-MFG-CNC-013 (tool change), R-MFG-LASER-003.
Specs: `0132-connector-job-queue` (criteria 6, 12, 13), `0118-machine-control` (13, 14, 38, 39, ux-notes W67, W68, W74, W78), `3q0n-machine-setup-and-jog` (S4c, S7), `bkdk-canonical-machine-interface` (restart candidates and points, K4), `bjx3-safety-notices` (13.3).
Files here: `adrs.md`, `ux-notes.md`.
PR: none yet (branch `chore/spec-x0k2-continue-job`; depends on PR 719).
