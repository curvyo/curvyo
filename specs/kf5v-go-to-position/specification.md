# Go to position: type X, Y and Z as absolute work coordinates and send the head there

Status: Draft (2026-12-17; customer decision Frage 4r3x A applied; written from the specs, not from the code)
Priority: Should
Origin: Customer, 2026-12-17 (translated): "What I still miss: when jogging we cannot enter absolute coordinates. That is missing, we need it." **Frage 4r3x (GOTO): A**, confirmed one-line meaning: the operator types X, Y and Z as absolute work coordinates (axes left empty stay), and the head travels there at the jog feed; on a mill Z goes first when it goes up and last when it goes down. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Requirements: extends R-MFG-017 (jog), R-MFG-LASER-003 and R-MFG-CNC-006 context; no new id (Proposal).

## User value

As a maker who knows where a point lies (a drawing says X 120, Y 45, Z 5; a vice corner; a hole to check) I want to type the position and have the head go there, so that I do not have to hold a jog arrow for a minute or count steps.

**What other tools do.** Universal G-code Sender and bCNC have a "go to" entry: typed X, Y, Z fields beside the jog pad that send one `G0` or `$J=G90` move; LightBurn's Move window has "Go to origin" and typed positions through its Move to. Most send one combined move, which on a mill can drag the tool through the material when Z is typed lower and XY far. **We do better (Proposal):** the Z leg is split off so Z rises before the head crosses and sinks only when it is above the place, and a target outside the travel says so in words instead of the controller's alarm.

## One-line meaning (to confirm: decided by the customer, 2026-12-17, Frage 4r3x A)

**Go to position** types X, Y and Z as absolute **work coordinates** (the numbers the Jog tab's position readout shows, in the controller's active work coordinate system, not the page's rulers); an axis left empty stays where it is; the head travels there at the jog feed with the laser or spindle off; on a mill Z goes first when it goes up and last when it goes down.

## What exists and what this adds

The Jog tab of the Machine pane (`specs/3q0n-machine-setup-and-jog` slice 4, built in PR #685) holds the pad, the typed step and speed, Zero XY and Zero Z, the position readout and the **Points list with Go to** (slice 4c): Go to a **point** moves to a stored place in machine coordinates, raises Z to the Change height first and never lowers it (S4c-C7 to S4c-C12). **Go to position is different:** the operator types the place, in work coordinates, and Z is the operator's to choose (Frage 4r3x). The motion rules (`0118` criteria 8 to 14), the jog feed, the keep-alive and Stop are inherited, not respecified.

## Slice (one)

**What changes in the demo (Proposal).** The Jog tab gains three fields X, Y and Z (Z only on a machine that has a Z axis: a CNC, or a laser with a motorised Z, `qg91`) and one **Go to** control, **in the Jog tab**, below or beside the pad; the exact place, look and whether the fields share a row with the position readout are the ux-engineer's. Needs: the fields show the work position and are empty by default (an empty field means "stay"); no popping panel section, no hint text, no success notice; the refusals below are shown in words next to the fields. Try on the virtual GRBL: type X 50, Y 30, press Go to, watch the readout; type Z 5 with Z currently at -2 and see Z rise first; type Z -3 with X Y far and see Z move last.

**Criteria (draft; numbers fixed at Ready).**

1. Given the Jog tab of an owner on a connected machine, then it has fields X, Y (and Z where the machine has a Z axis, `3q0n` S4-C9) and a Go to control; a member has no Jog tab and no fields (`0118` criterion 12, unchanged).
2. Given values typed in some fields and the others empty, when Go to is pressed (or Enter in a focused field, which is a press on a focused control, `0118` criterion 11), then only the typed axes move and every empty axis keeps its position; given every field empty, then Go to is disabled and sends nothing.
3. Given typed numbers, then they are work coordinates in millimetres (as every field of the Jog tab; the document unit is not used, **Proposal**), read as the controller's active work coordinate system (the `WPos` of the status), and the head ends where the readout shows exactly those numbers within 0.01 mm. Inch input and the document unit are **Later**.
4. Given a target with Z higher than the current Z (Z goes up), then Z moves first and the XY leg follows; given a target with Z lower than the current Z (Z goes down), then XY moves first and Z follows last; given only Z, or only XY, then one leg; given X, Y and a Z equal to the current Z (within 0.01 mm), then one XY leg. Test: recording controller on the virtual GRBL; the order of the lines for each case. This rule applies on a CNC; on a laser with a motorised Z the same order is used **(Proposal)**; a laser without Z has no Z field.
5. Given the legs, then each is sent as one jog line in absolute work coordinates (`$J=G90 G21 ... F<feed>`, **Proposal**, the architect confirms; the connector's jog cancel then ends it, ADR `sznq`), the legs are computed by the same function in the app and in `curvyoctl` (as `go_legs` of `3q0n` S4c-C7), and the connector does not tell a mill from a laser.
6. Given the feed, then the move uses the Jog tab's current **Speed** (the typed speed, else the step's feed as sent today, `0118` criterion 16), capped per leg at the controller's `$110` to `$112` (the Z leg at `$112`, an XY leg at the lower of `$110` and `$111`); a cap that bites is shown in words as in `3q0n` S4-C5 ("Speed clamped to $110 = 5,000 mm/min").
7. Given any Go to, then the laser or spindle is off for the whole motion: `M5` (and `M9`) is written before the first motion byte unless it is the last spindle word, and no line carries `M3`, `M4` or an `S` above 0 (`0118` criterion 9). Test: the byte log holds no `M3`, `M4`, no `S` other than `S0`.
8. Given the connector in `Idle`, `Ready` or `Done`, then Go to is accepted; given `Receiving`, `Running`, `Paused`, `AwaitingLocalStart`, `Homing`, `Jogging`, `NoController`, `Door`, `Check`, `Sleep`, then it is refused with the cause in words, no byte reaches the controller, and the control is disabled with that cause ("A job is running", "Homing", "Controller state: Door", as `0118` criterion 8); given `Alarm`, then it is refused with "Alarm".
9. Given a target whose machine position (work coordinate plus the work offset from the last status) lies outside the travel `$130` to `$132` **and the travel is known** (the machine is homed since connect, or homing is on and the connector knows the travel), then Go to is refused with the axis and the range ("X 520 is outside the travel, 0 to 400 mm", **Proposal** wording) and sends nothing; it is never silently moved to another place (`3q0n` S4c-C10). Given the machine is not homed and homing is off (`$22=0`), then nothing in Curvyo checks the travel, the controller's own soft limits decide and their words are shown (permit over refuse; `0118` criterion 17).
10. Given homing is on (`$22=1`) and the machine is not homed since connect, then Go to is refused with "Home first" and sends nothing (`3q0n` S4c-C12); given homing is off, then it runs.
11. Given a field that is not a finite number, then it is refused in the field with the word "Not a number" and nothing is sent; given no position from the machine yet (no status), then Go to is disabled with "No position from the machine" (`0118` W40 wording).
12. Given Stop (the Jog tab's or the Operations tab's), a lost connection or a missing keep-alive during a Go to, then the jog cancel (`0x85`) ends the motion, **no further leg is sent**, no motion stays queued, and the head stays where it was cancelled (recording controller and the simulator, as `3q0n` S4c-C11); a second press of Go to while one runs is not queued (the control is disabled with "Jogging").
13. Given a Go to that finished, then nothing is shown (no toast, no notice); the readout shows the position.
14. Given the log, then a Go to adds one `jobs.log` line `Go to: <client> X.. Y.. Z..` with the typed (not the empty) axes, once per press; the golden `jobs.log` gains it and old lines stay (as the `Jog: <client>` line of `0118`'s ADR). No `admin.log` line (nothing is written to the controller's settings).
15. Given `curvyoctl`, then `curvyoctl goto [--x <mm>] [--y <mm>] [--z <mm>]` sends the same legs, under the same rules (owner, states, travel, homing, speed cap, log), and prints the refusal words or nothing; it is one test per refusal and one for the happy path **(Proposal; the legs are the same function, so the parity is small)**.
16. Given the locks of `3q0n` slice 2, then Go to is unaffected (it is a motion, not a write), as Go to point is (`3q0n` S4c-C6).
17. Given the tests, then core covers the leg order and the travel and state refusals (table), the app's `connector_command` covers the new command, the wasm session covers the fields' enabling per role and state, `-io` covers the bytes against the virtual GRBL, the frontend covers the fields, no test sleeps on wall time, and `format_version` is unchanged (the typed values are session state; the connector message is additive).

## Accepted criteria this story changes

None changes meaning. This story adds a motion command next to Jog and Go to point; the inherited rules (`0118` criteria 8 to 14, 17 and 18; `3q0n` S4-C3 to S4-C8, S4c-C10 to S4c-C12) hold for it unchanged. **Extended:** `0118` criterion 8's list of motion commands gains Go to position, and `0118` criterion 12's member rule (a member's Jog and Go to point are refused with `OwnerRequired`) covers it. `0118` Out of scope and criterion 11 ("no arrow-key jog") are not touched: Enter in a field is the press of a focused control. Nothing in `3q0n` slice 5 (armed devices) applies; a gamepad or key never presses Go to.

## Out of scope / Later

- A switch to type **machine** coordinates instead of work coordinates (the customer's option B of Frage 4r3x, not chosen).
- Typing in the document unit, or inches.
- Typing page coordinates (the page's rulers, Y down) and a "go to the selected object" press.
- Saving a typed position as a point (the Points list of `3q0n` slice 4c has Add point; combining them is a later request).
- Raising Z first on every XY-only move (an XY-only target moves at the current Z, as a jog does; a mill's raise to the Change height belongs to Go to *point*).
- A laser without a motorised Z showing a Z field.
- Moving while a job is paused (the tool-change hold of `0161` criterion 99 allows jog; whether it allows Go to position is not decided here, so it does not, until asked).
- Controllers other than the GRBL family.
- Dwell, spindle or laser pulse at the target.

## Customer questions

None open. Frage 4r3x is answered A. The wording of the refusals, the use of millimetres only and the feed (the Jog tab's Speed) are **(Proposal)** with safe defaults and need no answer.

## Not verified (read from specs, not from code)

- That the Jog tab's position readout shows the controller's work position (`WPos`) and that the connector's `Status` holds the work offset (`0118` criterion 14 says so; the built code was not read).
- Whether `$J=G90 G21 ...` in the active work system is accepted by the GRBL and grblHAL the customer's machine runs (it is in the GRBL 1.1 jog syntax from memory; the simulator's answer was not checked), and whether the keep-alive and jog cancel need anything for a two-leg move.
- How the connector tracks "homed since connect" and the travel for the check of criterion 9 on a controller that reports no `$130` to `$132`; `3q0n` S4c-C10 words are reused.
- That a Z-up-first order is what the customer expects when only part of the axes is typed and XY crosses material at the current Z (an XY-only target does not raise Z; a Frage would follow if he disagrees).
- Whether `curvyoctl` already has a motion verb that this should extend rather than add (`3q0n` S6 proposes `jog arm`; `points go` is S4c-C14).
- The Jog tab's built layout (the ux-engineer places the fields).
- Whether `jobs.log` is the right place for the log line or the jog entry's own (`Jog: <client>`) is the model; taken from `specs/0118-machine-control/adrs.md` only.

## UX notes

(Filled in by the ux-engineer before Ready. The need: three fields and one control in the Jog tab, empty means stay, refusals in words beside the fields, no hint text, no success notice, Enter in a field presses Go to.)

## Links

Specs: `3q0n-machine-setup-and-jog` (slice 4, S4-C3 to S4-C9, slice 4c, S4c-C7 to S4c-C12), `0118-machine-control` (criteria 8 to 14, 16 to 18, ux-notes), `0161-cnc-output` (criteria 95 to 105, 99). ADR: `sznq`. PR: none yet.
