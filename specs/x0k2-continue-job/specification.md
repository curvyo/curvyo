# Continue job: bring an interrupted job back to work in one guided flow

Status: Draft (2026-12-17; Fragen 7hac, ckph and nwj8 open, each with a default)
Priority: Should (Proposal)
Origin: Customer, 2026-12-17 (translated, complete): A machine can stop for many reasons: the connector crashes, the emergency stop was pressed, the workpiece flew off, a cutter broke, or (later, an AI camera detection) milling cannot go on. The operator repairs things, and then the machine has to be started again. The idea: go back to the home reference to make sure the workpiece is where it should be, then continue from that point. It must be as simple as possible to operate; it is stupid to do it all by hand and then step forward through the program. Cutting something again is not bad on a mill, nothing more is removed. On a laser it matters, it gets darker, so a laser must continue quite precisely where it stopped. A thread cut twice is bad; it must be done in one go, but that part is lost anyway when the machine stops. The product owner's four gaps (below) and the one-flow shape are Proposals the customer accepted as the story's content; every other choice marked **(Proposal)** is vetoable at the demo.

## Problem and goal

Today an interrupted job has one button, **Restart from line n** (`0132` criterion 12, `0118` criteria 38 and 39). It does not fit what happens after a real stop:

1. **The entry line is fixed.** It is the last acknowledged line minus the planner size. After a broken cutter the operator needs to go further back, and cannot.
2. **A new tool has another length.** Nothing makes the operator measure it before the cut goes on.
3. **The workpiece was set up again.** Homing proves the machine, not the workpiece. A changed work offset refuses the restart ("Work offset changed", `0132` criterion 12 a), exactly when the operator has repaired and set zero again.
4. **A machine without limit switches cannot home.** Today it gets no restart at all ("Not homed").

Goal: after the repair, the operator presses **Continue job** once and is led through only the steps that are needed, then the job carries on at the right place. No hand work, no stepping through the program.

**One-line meaning (Proposal, to confirm, Frage nwj8):** *Continue job* brings an interrupted job back to work: it checks that the machine, the tool and the workpiece are where the job expects them (asking only for what it cannot prove), proposes the place to start again, and runs the job on from there.

**Where to start again (Proposal):**
- **Laser and any burn job:** the exact line, as today (a few segments near the stop may burn twice, none is skipped). No "earlier".
- **Mill:** the start of the pass or operation that was running, with an **Earlier** step back to the previous pass, then operations. Cutting again is harmless on a mill.
- **Threads and similar** (bkdk's barred restart points: tool change, probe, thread): only the start of the operation. There is no point inside it.

## What exists today and what changes

| Today | Source | Slice that changes it |
|---|---|---|
| Entry line is the acknowledged line minus the planner size, never before the run's first line | `0132` c12 d, `0118` c39 | 1 (mill only; a laser keeps it) |
| Mill jobs refused: "Restart is not available for mill jobs yet" | `0118` c38 amendment 2026-12-17 (Frage zgx8 A) | goes with PR 719 (assumed merged first) |
| Spindle restart retracts to a safe Z, spins up with a dwell, descends at feed | PR 719 `fix/mill-restart-retract` (open) | used by slice 1, unchanged |
| Work offset changed: refused, "Work offset changed" | `0132` c12 a, `0118` c14, c38, W68 | **2** (accepted behaviour changes) |
| Tool length not asked after a restart | `3q0n` S7-C16 asks only inside a planned change hold | **3** |
| Not homed: refused. Homed since connect is the only proof of position | `0132` c12 a, `0118` c13 | **4** |
| Restart is a button in the job row; no mark on the canvas | `0118` ux-notes W67, W78 | 1 (button becomes Continue job; W78 changes) |
| Confirm: "Restart <name> from line n of total?", armed press, no default | `0132` c12 b, Frage 391 C | stays, now the last step of the flow |
| `admin.log` line per restart | `0132` c13 | 1 (adds entry kind and the confirmations) |

## The flow, step by step

One guided flow in the Operations tab, opened from the interrupted job's row. It is a tool with an options bar and a handle on the canvas, not a popping panel section (customer rule). A step appears only when it is needed; a step that is already true is not shown.

1. **Machine.** Homed since connect? If not and the machine can home: **Home** (one press). If it cannot home: step 1b (slice 4).
2. **Tool.** Mill only. The tool changed since the stop? The operator marks it (Proposal: the flow asks once, "Same tool?" with Same / New). New: the tool length is measured with what `3q0n` slice 7 has (the machine's tool-change description: touch plate, sensor, plate on the workpiece; scenario A is the operator pressing "Z is set"). The step ends when the length is measured or confirmed.
3. **Workpiece.** The controller's work offset differs from the stored one, or the machine position differs from the stop position (`0118` Frage 390 C). Then: set zero again with the Jog tab's **Set work zero here** (`3q0n` S4c), then **confirm** that the workpiece is set up for the job. The flow shows old and new offset. A changed offset alone is no longer a refusal.
4. **Entry.** The proposed entry point is shown as a marker on the canvas and as a number in the options bar: laser exact; mill start of pass; **Earlier** and **Later** steps (mill only; Later never goes past the stop). The operator can drag the marker only to released entry points (bkdk: a candidate the connector releases for this machine now).
5. **Start.** The existing armed confirm names the job and the entry ("Continue <name> from <entry>?"). Pressing it moves to the entry safely (mill: retract, spin up, descend at feed; laser: laser off) and runs the job on.

Every step that fails gives the cause in words and the one press that clears it. The operator never has to puzzle (customer: permit over refuse).

## Acceptance criteria

Criteria are numbered across slices. **Slice 1 is the smallest useful one.** Tests on the virtual GRBL for core and connector; golden files for any new message (protocol additive).

### Slice 1: Continue job with an earlier entry on a mill

1. Given an interrupted mill job and an owner, when the owner opens the job row, then it offers **Continue job** (the **Restart from line** button of `0132` criterion 12 is replaced by it, Frage ckph), greyed with its cause in words by the same cause order as `0118` W68; a member sees the row but no button (as today).
2. Given Continue job opens on a mill job, then the options bar shows the entry as a number and a name ("Pass 3 of operation Pocket 2") and the canvas shows a marker at its start point; the marker is the only canvas mark this feature adds (changes ux-notes W78).
3. Given a mill job interrupted inside a cut, then the proposed entry is the start of the pass that was running, never before the run's first line, and not later than the line today's restart would offer.
4. Given the entry is a pass start, when the owner presses **Earlier**, then the entry moves to the start of the previous pass; at the start of an operation the next step goes to the start of the previous operation; at the run's first line Earlier is disabled with "At the start of the job". **Later** undoes it and is disabled at the proposed entry.
5. Given a job with a tool change, probe or thread between two entry points, then Earlier and Later skip every block that bkdk bars (inside a tool change, a probe, a thread); the entry is then the start of that operation.
6. Given a laser job, then the proposed entry is the exact line of today's rule (`0132` criterion 12 d), there is no Earlier and no Later, and the bytes of the restart are those of today's restart (a golden shared with `0132` criterion 12 tests).
7. Given an entry on a mill, when the owner confirms, then the connector sends the PR 719 sequence: retract to the safe height, spindle on with its dwell, travel above the entry, descend at feed, then the job from the entry (checked line by line on the virtual GRBL), and the list entry becomes the current job at the entry.
8. Given Stop, an alarm or a loss before the entry is reached, then the entry returns to the list unchanged (as `0118` W74).
9. Given a continue, then `admin.log` records the owner, job, entry line, the kind (proposed, earlier by n steps) and each confirmation (extends `0132` criterion 13).
10. Given a mill job text whose entry points cannot be derived (a foreign file without pass or operation marks), then the proposal is the line of today's rule, Earlier steps back by operation start only if the text has one, and otherwise Earlier is absent; nothing is refused for this reason (permit over refuse).

### Slice 2: the workpiece was set up again

11. Given the controller's work offset or machine position differs from the stored one, when Continue job opens, then the flow shows the **Workpiece** step with the old and new offset and the **Set work zero here** action of `3q0n` S4c, instead of refusing with "Work offset changed" (changes `0132` criterion 12 a, `0118` criteria 14 and 38 and W68; accepted behaviour).
12. Given the Workpiece step, then the next step is disabled until the owner presses an explicit **Workpiece is set up** (armed, no default); the confirm is stored with the old and new offset in `admin.log`.
13. Given the offset is unchanged and the machine position equals the stop position within 0.01 mm (`0118` Frage 390 C), then the Workpiece step is not shown and nothing is asked.
14. Given a laser job, then the same step and wording apply, and the entry stays the exact line; the step text says the work zero must be the same point on the workpiece as before (the laser burns darker if it is not), without a hint label.
15. Given the confirm is given and then the offset changes again before Start, then the confirm is cleared and the step returns.

### Slice 3: a new tool needs its length

16. Given a mill job, then the Tool step asks "Same tool?" once; **Same** continues, **New** starts the measurement of `3q0n` slice 7 for the machine's scenario (A: operator confirms "Z is set"; B, C, D: the probe sequence with its guide rows).
17. Given New and the measurement not finished, then Start is disabled with "Measure the tool first" (the cause joins W68's order after the work offset); a probe that does not touch ends as `3q0n` S7-C9.
18. Given a laser job or a job without a tool, then the Tool step is not shown.
19. Given Stop, an alarm or a loss during the measurement, then the measurement result is discarded and the step starts again (as `3q0n` S7-C17); the earlier steps stay done.

### Slice 4: machines without limit switches

20. Given a machine that cannot home (`$22=0`, or no limit switches), then the Machine step does not offer Home; the flow proves the position by the Workpiece step of slice 2 always when the controller was reset, lost power or alarmed since the stop (the machine position is then unknown), and not at all after a connector crash with an unchanged position (Frage 7hac, Proposal A).
21. Given such a machine and the Workpiece step confirmed, then Start is possible and the flow says "Position is your word" in the Machine row (the connector's homed flag stays false; nothing claims a measured position).
22. Given a machine that can home, then nothing in this slice changes its flow.

### Slice 5: threads, the bar of the flow, and the cost

23. Given an entry inside a thread or any barred block, then no marker can be placed there and the proposal and Earlier keep to the operation start (bkdk; the thread case of criterion 5).
24. Given all steps, then one **Continue job** press from an interrupted state reaches Start in exactly: one press for Home, none for a step not needed, one for each confirmation, one for Start (the count is tested on the virtual GRBL for the cases: stop with nothing changed, new tool, moved workpiece).

## Out of scope / Later

- A camera stop (a detection that milling cannot go on) is only one more cause of the interrupted state, not part of this story; its own spec joins the cause list (`785t` camera, later).
- Restarting a job that did not stop (a plain resume after Pause stays `Resume`).
- Resuming inside a tool change or a probe (bkdk bars those points; the entry is the operation start).
- Continuing a thread in the middle (never offered).
- Embroidery, cutting plotter and other families: their entry rules come with their writers (one family at a time, `CLAUDE.md` §6). This story covers laser and mill.
- Moving restart points to the canonical program (bkdk); restart stays on dialect text.
- Hint or tip texts, success toasts, dialogs (customer rules).

## UX notes

(To be filled in by ux-engineer before Ready.) Open for UX: the flow as a tool with options bar and canvas marker (Proposal above), the step list when only one step is needed, and the change to W78.

## Open questions

**Frage nwj8 (K0X2-MEANING): The one-line meaning of Continue job.**
Text: "Continue job brings an interrupted job back to work: it checks that the machine, the tool and the workpiece are where the job expects them (asking only for what it cannot prove), proposes the place to start again, and runs the job on from there."
- A: confirmed as written.
- B: changed (say how).
Recommendation: A. Default if unanswered: A, nothing is built before it is answered (`feedback_confirm_operation_meaning`).

**Frage ckph (K0X2-REPLACE): One button or two.** Continue job replaces **Restart from line** (accepted behaviour of `0132` criterion 12 and `0118` criteria 38, 39 is changed: the old button, its confirm and its fixed entry go; the safety rules a to d stay inside Continue job).
- A: Continue job replaces it (one way, old code deleted in the same PR).
- B: both stay: Restart from line for the fast case, Continue job for the guided one.
Recommendation: A, one way is simpler for the operator and the laser entry is the same line. Default if unanswered: A.

**Frage 7hac (K0X2-NOHOME): Machines without limit switches.** Home cannot prove the machine. What does Continue job offer?
- A: The operator sets the work zero again and confirms the workpiece (slice 4): that is the proof, shown honestly as "Position is your word". Not needed after a connector crash with an unchanged position.
- B: No Continue job on such machines (as today: no restart).
- C: As A, plus the operator first drives the head to a point they named earlier (a "Park position" or own point of `3q0n` slice 4c) and confirms it, as a reference before setting zero.
Recommendation: A. C is more work and the operator zeroes anyway. Default if unanswered: A.

## Not verified (assumed about code and other specs)

- That PR 719 merges first and that its retract, spin-up and descent are right on a real mill (the spec of `0118` says "tried on a machine"). Slice 1 needs it; criterion 7 repeats its sequence.
- That a mill job's text or the translator's block map can name the start of a pass and of an operation. The bkdk spike read only line-level candidates; the restart candidates are blocks and drill cycles. If pass starts are not in the text, slice 1 needs a marker comment in the output (an architect decision, a format or writer change in `-core`).
- That `Set work zero here` (`3q0n` S4c) is built, and that the work offset a laser Start writes with `user_origin` (`0118` Frage 312, "Curvyo writes no G10") does not collide with a re-zero: the comparison "same work offset" for a laser Start from the user origin is not read.
- That `3q0n` slice 7's scenarios and the `ProbeZ` message exist on main for criterion 16 (the spec is binding, the code state is unread), and that a Hold-less measurement outside a planned change works (S7 measures at a hold of a running job).
- That the controller keeps its machine position after a connector crash (true for GRBL), and that a reset is detected reliably (`0118` criterion 13 says so).
- That the stored interruption (`0132` adrs L6, L8) carries enough (acknowledged line, machine position, offset) for criteria 11 and 13; read from specs only.
- Where the confirm of criterion 12 is stored and whether `admin.log` already records confirmations (`3q0n` S7-C20 does for the guide).
- That 0161's "tool change plan" is one description per machine and applies on a job already part-run.

## Links

Requirements: R-MFG-013 (a started job runs to its end), R-MFG-CNC-013 (tool change), R-MFG-LASER-003.
Specs: `0132-connector-job-queue` (criteria 6, 12, 13), `0118-machine-control` (13, 14, 38, 39, ux-notes W67, W68, W74, W78), `3q0n-machine-setup-and-jog` (S4c, S7), `bkdk-canonical-machine-interface` (restart candidates and points, K4).
PR: none yet (branch `chore/spec-x0k2-continue-job`; depends on PR 719).
