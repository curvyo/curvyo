# Machine setup and jog: machine settings panel, CNC tool change with assistant and machine database, comfortable jogging with a jog dial or gamepad

Status: In progress
Readiness (2026-12-13): slices 1, 1b, 2 and 3 have numbered acceptance criteria (section "Acceptance criteria"), reconciled with the final `ux-notes.md` (D1 to D11) and the architect's `adrs.md` (ADRs fv64, me2y, s0nm, xw54, hg07); every customer question is answered. They are built in the order 1, 1b, 2, 3 once the implementer's `plan.md` exists and the class-table numbers of S1b-C9 are reviewed with the customer. Slices 4 and later stay concept: each becomes its own spec when its criteria are written.
Priority: Should
Origin: Customer, 2026-12-13 (translated, complete): (1) A machine-settings panel in the preview side panel (the pane kind of the font preview and the CNC 3D preview), opened from the Machine tab, with many more machine settings, transferred to the machine through the connector; reference screenshots: LightBurn "Machine Settings" of a Ruida-style laser and bCNC's CNC settings; all settings also through `curvyoctl`; the connector can LOCK values. (2) CNC tool change: manual change, ATC, tool length sensor, touch plate; an ASSISTANT to set it up (coming from a custom CNC), a MACHINE DATABASE built into Curvyo, a GUIDE in the Operations panel that says what the operator does and what happens automatically; for ATC he wants to SEE what happens (safe Z travel, route to the tool length sensor around clamps and fixtures, the sensor's position). (3) More comfortable jogging for laser and CNC, in the machine settings and in the Operations tab, plus a jog dial, gamepad or similar at the desktop app or at the connector. Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Requirements: R-MFG-016 (machine settings panel and locks), R-MFG-017 (jog devices), R-MFG-CNC-013 (tool-change scenarios, assistant, guide), R-MFG-CNC-014 (machine database); extends R-MFG-LASER-003, R-MFG-011, R-MFG-CNC-006, R-MFG-CNC-011, R-MFG-014. All seven ids of this epic (with R-MFG-018, R-MFG-CNC-015, R-MFG-CNC-016) are in `docs/requirements.md` as Draft since 2026-12-13.

Revision 2026-12-13 (customer's answers to the concept, translated): the questions below are answered (recorded under each Frage); **scope added to the epic**: auto-calibration of axes (LightBurn's "Calibrate Axis"), laser power tests, camera, closed-loop feedback, workholding (clamps and fixtures the route avoids), probing the workpiece (edge finder, 3D probe) and toolpath changes for fixtures beyond the ATC route (slices 11 to 16); controller order GRBL family, then LinuxCNC, then Smoothie and Duet; the machine database is made freely available; the customer's CNC mill is far away, cold and without network, so **every slice must be demonstrable on a simulator** (section "What the simulator must provide"; the simulators are built in https://github.com/curvyo/machine-simulations by another session). New requirement ids (Proposal, not in `docs/requirements.md` yet): R-MFG-018 (axis calibration and power tests), R-MFG-CNC-015 (workholding keep-out), R-MFG-CNC-016 (workpiece probing).

**Decided by the customer 2026-12-13, after seeing the screen spikes:** (1) the machine pane has **three tabs**, **Set up** (the assistant), **Jog** (jogging and moving the machine) and **Settings** (the full fixed settings); Jog is its own tab, not a group, so one switches and does not see the rarely changed settings. **Build order of the tabs (Proposal, `ux-notes.md` D1, D2):** a tab is in the strip only when it is built and the viewer may use it (never greyed); Settings ships with slice 1, Set up with 1b, Jog with slice 4; a strip with one tab is not drawn. (2) In **Settings** every group is **always open**; one scrolls (replaces the collapsible groups of the first draft). (3) The **assistant** exists in addition to the full settings, for people who do not add a CNC mill often and do not know the values: it replaces typing many values by asking what the machine looks like, guessing safe values, and offering **test runs** (slice 1b, 4b). This answers Frage p712 / the UX candidate "where does the assistant start": it is a tab of the pane.

## User value

As a maker who owns a laser or a mill I want to see and change my machine's own settings (speeds, accelerations, travel, spindle, rotary, tool-change behaviour) from the same program that prepares the job, through the connector I already use, and to jog and change tools comfortably, so that I do not need a second program, a second laptop at the machine, or a hand-typed `$$` to get a machine ready and to run it safely.

**What other tools do.** LightBurn's Machine Settings reads and writes a Ruida controller's table over USB or network (group by group; Load/Save file; Read/Write controller). bCNC keeps its settings on the PC (units, feed and travel maxima, header and footer G-code, spindle RPM); the controller's `$` table is a separate screen. LaserGRBL, UGS and Candle have a `$` editor and a jog pad with keyboard, gamepad or pendant on the same PC. Fusion 360 and VCarve ship ready-made machine definitions, and carry the tool-change type (manual, ATC, with sensor) in the post processor. Mach3/4, LinuxCNC and grblHAL have wizards or macros for the tool-length sensor. **We do better (Proposal):** one panel, one connector path, one `curvyoctl` for every setting, a lock the connector enforces (so a second app or a typo cannot change a value), a tool change that is described once in the machine and then explained step by step in the Operations tab, and a plan view that shows where the ATC and the sensor are and how the head gets there.

## What exists today (verified 2026-12-13) and what is new

Nothing below is specified again; each new slice cites the row it builds on.

| Area | Built today | Where | New in this epic |
|---|---|---|---|
| Home, Jog (X, Y; hold-to-move; steps), Frame, Stop, motion rules (laser off, states, clamp to travel, keep-alive) | Done | `specs/0118-machine-control` criteria 8 to 21 (PR #453 and following); CNC adds Z jog, steps 0.01 to 10 mm, Zero X Y, Zero Z: `specs/0161-cnc-output` slice 8, criteria 95 to 105 (PR #573) | Typed step and speed, keyboard jog, a jog pad inside the settings panel, a jog source other than the on-screen pad (slices 4 to 6) |
| Keyboard, gamepad or pendant jog | Explicitly out of scope; motion rule 11 forbids a motion from "a key the maker did not press on a focused control" | `0118` Out of scope, criterion 11, ux-notes | A deliberate arm step (slices 5, 6) changes that rule |
| Read controller settings | Done for GRBL family: `ReadSettings` answered `SettingsRead` (`$110` to `$112`, `$120` to `$122`, laser mode, max power, bed size `$130` to `$132`); fills the profile; **never written back** (Frage 546 A+) | `specs/0174-laser-job-quality` slice 2, criterion 6 and 26; `specs/0131-controller-bed-size` | Write, a full table, groups, Load/Save file (slice 1). Changes accepted behaviour: "writing them stays out of scope" (Frage 546) |
| Connector roles and confirmations | Owner and member; `curvyoctl` (`identify`, `apply-config`, `pair`, `confirm-start`, `jobs`, `audit`, `clients`, `reset`); a member's motion waits for an owner; `admin.log`; 30-minute maintenance mode | `specs/0128-connector-api-and-ctl` (ADR 0071), `specs/0177-connector-multi-machine` (`--machine`, Draft) | A per-value lock that applies to every client including owners (slice 2) |
| Value locks | None. The only lock-like things are roles and the laser guard (`$32`, Frage 240 B) | `0128`, `0127` | Slice 2 |
| Connector hooks (a program on the connector host driven by Curvyo) | Accepted ADR, nothing built before `qg91` slice 4 | `docs/adr/gy9m-connector-hooks.md`, `specs/qg91-machine-heads` slice 4 | Reused for an input device at the connector (slice 6); no second extension mechanism |
| Machine profile (laser, CNC, embroidery) with rapid, acceleration, spindle range, Z travel, Change height, Probe switch (plate thickness, feed, distance), Spin-up | Done | `specs/0026-machine-profile`, `0161` criteria 75 to 77, `0131`, `0174` | Many more fields live in the machine, not in a second place: see the question of what sits where, below |
| Tool change on a CNC page: grouping by tool, change order, GRBL manual change (`M5`, retract, `M0`, optional probe with `G38.2`, spin-up), Play stops at each change, the connector holds the stream at `M0` and allows jog, zero and Home during the hold | Done (PR #563, #573) | `0161` criteria 71 to 83 and 99 | Scenarios beyond "manual, optionally probed": tool length sensor, touch plate on the workpiece, ATC (slices 7 to 10) |
| Per-dialect tool-change words (GRBL `M0`; the others `T<n> M6` plus `G43 H<n>`; Smoothie/Duet manual) | Done, export only for the non-GRBL dialects | `specs/t049-cnc-controllers` (PR #648) | Reused; this epic adds the machine's tool-change description, not new words per dialect |
| Editable header and footer G-code, tool-change switches (Output Tool Change, Has ATC, Has Tool Length Probe) | **Declined by default:** Frage 56dm default A "a controller is a fixed set of rules", not asked since | `t049` Out of scope and Frage 56dm | The customer's bCNC reference asks for header and footer text again: see Frage 72wk. Changes accepted behaviour if answered B or C |
| CNC stock on the canvas, 3D preview pane (pane kind), finer height map | Done (PR #678) and branch `story/cnc-stock-on-canvas` | `specs/aavx-cnc-3d-preview-panel`, `specs/5mrn-cnc-stock-on-canvas` | The ATC view (slice 9) reuses the stock and the fixtures; the settings panel reuses the pane kind |
| Machine heads and add-ons (laser) | Slice 1 Done; add-ons through controller (`M8`, `M67`) or a connector hook, Draft | `specs/qg91-machine-heads` | A spindle as "head" is `qg91`'s "later"; not touched here |
| Any non-GRBL controller reachable through the connector | **None.** Live control exists for GRBL and grblHAL only (`can_send`). **LinuxCNC is known to `t049` only as an export dialect** (`gcode/dialects/linuxcnc`: `.ngc`, `T<n> M6`, `G43`, no live connection, no settings); Smoothie, Duet, Masso, UCCNC, Mach are export only too. Ruida is named only as "not supported" in `0064`, `0127`, `0131`, `0029` | `t049` Frage dgrk A | Order decided (Frage 8dpk): GRBL family, then LinuxCNC, then Smoothie, then Duet; each a **new controller kind** with a connector protocol and a simulator (slice 10) |
| Safety checklist notices | Draft | `specs/bjx3-safety-notices`, R-MFG-015 | Reused wherever a step needs a human statement |
| Machine database / assistant | None | | Slice 8 and 9 |
| Test grids (power x speed), materials, kept tests by id | Done | `0112` (PR #353, #630), `0146`, `0028` | The power test (slice 12) is one more resolver of the same grid, not a second test system |
| Power scaling, head watts | Done on the laser head | `qg91-machine-heads` (commit "Scale power") | The measured power curve of slice 12 feeds that value |
| Fixtures (pins, screws, clamps, brackets) as page objects, fixture jobs, CNC page uses them | Done | `0102`, `0103`, `0113`, R-MFG-007, R-MFG-CNC-004 | Heights and keep-out for the route and toolpath check (slice 15) |
| Camera | **No spec exists.** `0121-print-and-cut` slice 3 depends on a "`0120` camera-calibration" that has no folder; `0121` lists what it needs from it (image to bed map with stated mm accuracy, snapshot, pixel to machine mm as a pure function) | `0121` Dependencies | Slice 13 only consumes `0120`; `0120` is its own concept, not respecified here |
| Closed-loop feedback | **Nothing.** No spec, ADR or requirement uses the term | | Meaning decided (Frage py0y A): measure and correct, confirmed by the maker (slice 14) |
| Probing | G38.2 in a manual tool change (probe switch on a plate, `0161`), probe pin state `Pn:P` in the status | `0161` criteria 75 to 77, 99 | Position, edge finder, 3D probe (slice 16) |
| Simulators | Virtual GRBL 1.1 inside the repo (pty, `--fake-controller`); it answers `M6` and `G8x` with error 20 | `0161`, `t049` | Replaced for demos by `curvyo/machine-simulations` for GRBL, grblHAL, LinuxCNC, Smoothie, Duet (requirements below) |

## What Curvyo can know, and what stays the operator's word

The customer's manual-change picture (stop, move to a safe or set position, motors locked, spindle off, change, measure, release, continue) mixes things a controller reports and things only a person knows. The rule (**Proposal**, it is a safety rule): **Curvyo shows a fact as a fact only when the controller reported it in the last status; everything else is a step the operator confirms with a press, in the operator's name, and the guide says "You confirm" and not "Done".** No text ever says "motors locked" or "spindle off" from an assumption.

| Fact | GRBL 1.1 (and the GRBL family of `t049`) | grblHAL | Others in `t049` | Ruida (if ever) |
|---|---|---|---|---|
| Machine is stopped at the pause (`Hold`/`Idle`, queue empty) | Reported (`?` state; `0161` criterion 99 already waits for empty buffer and Idle) | Reported | Not reachable (export only) | Unknown here |
| Position (machine, work) | Reported (`MPos`/`WPos`/`WCO`, `0118` criterion 13) | Reported | not reachable | |
| Spindle on or off | Only through the accessory field `A:` when the controller sends it (to verify against the real firmware before the slice relies on it); the spindle **speed** `FS:` is reported | `A:` and spindle state reported (verify) | not reachable | |
| Motors energised ("locked") | Not reported. Readable only as the setting: `$1` step idle delay, 255 = always energised, else released after that many ms. The panel may say "Motors stay on after a move (`$1` = 255)" as the **setting**, never as the state now | as GRBL (`$1`), verify | not reachable | |
| Which tool is in the spindle, tool length offset | Not reported (Curvyo's own memory only) | Tool number and TLO reported by `$G` / `$#` (verify) | not reachable | |
| Probe pin state | Reported (`Pn:P`) | Reported | not reachable | |
| Door, e-stop | Reported (`Door`, `Pn:D`, alarms) | Reported | not reachable | |
| Brake or "drives off" per motor | Not a controller concept at all | Not reported | not reachable | |

Consequence for the customer's wording "all motors locked (drives either on brake or off)": Curvyo can **describe the configured behaviour** (from `$1` and from the machine's tool-change description) and **ask the operator to confirm**, but cannot display "locked" as a measured state on any controller in the table. This contradicts nothing in the request, it limits the wording (see the report).

## The three parts, and the order

The three requests are independent enough to ship in this order of value and risk (**Proposal**). Every slice is tryable end to end on the virtual GRBL (`R-MFG-CNC-007`, the pty simulator, `--fake-controller`) and, where the customer has the machine, on his Ortur LM3. **His CNC mill is far away and offline (2026-12-13): hardware checks are rare, so no criterion may need real hardware to be demonstrated; every slice is shown on a simulator** (`curvyo/machine-simulations`, "What the simulator must provide"); a slice whose simulator requirement is missing is not Ready.

1. **Machine pane with tabs, Settings tab read and write, GRBL family** (part 1; smallest that proves the pane, the connector message and `curvyoctl`).
1b. **Setup assistant, first version** (Set up tab: what the machine looks like, safe guessed values as changed rows; no motion).
2. **Locks** (part 1).
3. **Machine data that is not the controller's: program lines and CNC fields** (part 1; bCNC's right-hand column).
4. **Comfortable jog on screen** (part 3; no new device; fills the Jog tab).
4c. **Points on the Jog tab** (controller positions, work zeros, own named points; Go to).
4b. **Test run in the assistant** (step up speed and acceleration with the maker's feel; direction check).
5. **Gamepad and keyboard at the desktop app** (part 3).
6. **Jog device at the connector** (part 3; needs ADR gy9m's mechanism or a sibling).
7. **Tool change, manual scenarios: touch plate and tool length sensor, with the guide** (part 2).
8. **Machine database; assistant steps for tool change** (part 2; the database feeds the assistant of slice 1b).
9. **ATC and the visible sequence** (part 2).
10. **Further controllers' settings: LinuxCNC, then Smoothie, then Duet** (part 1; Frage 8dpk answered; each is one sub-slice 10a, 10b, 10c).
11. **Axis calibration** (steps per mm from a measured known length; GRBL family first).
12. **Laser power tests** (power ramp and measured power curve).
13. **Camera as a measuring source** (blocked on `0120`).
14. **Closed-loop feedback** (meaning decided, Frage py0y A; built after slices 11, 12, 16).
15. **Workholding: fixtures with height and keep-out in route and toolpath.**
16. **Probing the workpiece: edge finder, then 3D probe.**

Order (**Proposal**): 1, 1b, 2, 3, 4, 4c, 4b, 5 to 9 as listed (the assistant lands right after slice 1 with classes only, gets its test runs after the jog slice, and its database and tool-change steps later; Frage vpxk A: tool-change scenarios in the order of slice 7 on GRBL and grblHAL, ATC on grblHAL first, all on the simulator), then 11 and 12 (they reuse slice 1's Write and `0112`'s grid), 15 and 16 (they reuse slice 7's positions, the pad and the stock), 10a to 10c, 13, 14. Slice 10 can move up if the customer's next machine runs LinuxCNC. The order puts jog before the large tool-change work because slice 7 reuses its pad and the arm step.

## Slice 1: Machine pane with tabs, Settings tab read and write, GRBL family

**What changes in the demo.** In the Machines tab the machine body gains a **Machine settings** button (28 px symbol) that opens the canvas area's side pane **Machine**, a new pane kind in the family of the page preview, the font preview and the 3D preview (split, divider, Full view, Close; one side pane at a time; `docs/design-system.md` row "Page preview pane"). The pane has **three tabs (decided by the customer 2026-12-13): Set up, Jog, Settings**, each in the strip only when it is built and the viewer may use it. **Slice 1 ships the pane with the Settings tab only (Proposal, `ux-notes.md` D1, D2):** the strip is not drawn while there is one tab (the tab's name stands in its place); **Set up** arrives with slice 1b and **Jog** with slice 4. Until slice 4 the jog pad in the Operations footer stays exactly as built, so the pad is never in two places and never moves twice. The last-used tab is remembered **per computer** (`curvyo.machine-pane`; D3, architect 6), not per session. The **Settings** tab holds a property/value table in groups, in the style of the LightBurn screenshot but without its Windows chrome:

- Groups are **never collapsed (decided by the customer 2026-12-13): every group is always open and the tab scrolls**. **There is no group index (Proposal, D4):** a sticky group heading names the group. Each row is a name, a value, a unit; a value's range appears only in the editor's refusal message ("Between 0 and 65,535"), never on focus (D5).
- For GRBL and grblHAL: the controller's own settings, named in words with the `$` number as the secondary text: speeds and accelerations (`$110` to `$112`, `$120` to `$122`), travel (`$130` to `$132`), spindle min and max (`$30`, `$31`), laser mode (`$32`), homing (`$21`, `$22`, `$23` to `$27`), step idle delay (`$1`), direction and limit masks, status report mask (`$10`); junction deviation and arc tolerance (`$11`, `$12`) sit in the Motion group (Proposal, D10). A switch row's visible word is its value, "On" or "Off" (D11). Unknown `$` settings are listed raw below, editable as numbers.
- Buttons: **Read** (from the controller, nothing sent while a job runs), **Write** (changed rows only, one `$<n>=<v>` per row, each acknowledged by `ok`), **Load** and **Save** (a file on the computer; one text file of `$n=v` lines, same shape as GRBL's own `$$` output so a pasted `$$` loads), and a status line that says only failures and the plain state ("Read at 14:05" is not a success notice, it is the table's timestamp; no toast after a successful read or write).
- Changed rows (value differs from what was read) show a dot; **Write** is enabled only when something differs; a row can be reverted with one press; no dialog.
- The table never writes on its own: not on open, not on reconnect, not on typing (`0118` criterion 11 read for settings).
- Try: open the panel on the virtual GRBL; change `$110`, Write, Read again, see the value; reload the app, Read again, see it kept by the virtual controller.

**How it reaches the machine.** One additive connector request pair beside `ReadSettings` of `0174` criterion 26: `WriteSettings` (a list of number and value) and `SettingsWritten` (per row `ok` or the controller's error text), under the rules of motion commands in `0118` criteria 8 and 12: refused unless Idle, Ready or Done; **only an owner may write** (decided by the customer 2026-12-13): a member's write is refused with `Error { OwnerRequired }` and nothing waits for an owner (slice 2); locked rows are skipped and reported; every write is logged in `admin.log` with client, number, old and new value; Stop never needs to cancel it (a write is milliseconds).

**`curvyoctl`.** `curvyoctl settings get [--machine <m>] [<key>...]`, `settings set <key>=<value>...`, `settings export -f file`, `settings import -f file`, `settings diff` (controller against a file), each the same message as the panel; the output of `get` is the `$$` shape, so it can be piped to a file the panel loads. Every setting the panel can write, `curvyoctl` can write (requirement of the customer, 2026-12-13).

**Draft criteria (clear enough now; numbers fixed at Ready).**

1. Given a GRBL or grblHAL machine with a paired connector, when the maker opens Machine settings and presses Read, then the table shows every `$n` the controller answered, grouped as above, in under 2 seconds on the virtual GRBL; a controller that did not answer a number shows the row empty and unknown, never a guessed default.
2. Given a changed row and Write, then the connector sends exactly the changed `$n=v` lines, waits for `ok` on each, reports each result, and the panel re-reads the table; an `error:3` (invalid statement) shows the controller's words in the status line, the row stays marked, and nothing else is written.
3. Given a running or paused job, a Hold or Alarm that GRBL refuses `$` settings in, or no connector, then Write is disabled with the cause in words ("A job is running"); Read is disabled in the same states.
4. Given a member of the connector, then Write is absent (the Settings tab is read-only), and a `WriteSettings` sent anyway gets `Error { OwnerRequired }` with no state change and no waiting request; given an owner, it runs at once.
5. Given Save and Load, then Save writes the table in `$n=v` lines sorted by number; Load reads a file with `$n=v` lines (and ignores blank lines and `;` comments), marks the rows that differ from the controller, and writes nothing until Write is pressed. The golden `tests/fixtures/machine_settings_grbl.txt` is a real `$$` of the Ortur from `0174` (the customer's own, 2026-12-06).
6. Given the profile, then settings the profile already holds (rapid, acceleration, laser mode, max power, bed size: `0174` criterion 6, `0131`) are **one value**: reading or writing the table updates the profile's field through the same fill rule as "Read from machine", and the profile has no second copy.
7. Given the tests, then core covers request and message by state and by role, `-io` covers the bytes against the virtual GRBL, the wasm session covers the panel's enabling, `curvyoctl` has a test per verb; no wall-clock sleeps (`CLAUDE.md` §5). The project format does not change (the pane is session state; the settings live in the controller, not in the project).

## Slice 1b: Setup assistant, first version (Set up tab)

**One-line meaning (Proposal, to confirm):** the *setup assistant* asks roughly what the machine looks like and turns the answers into **guessed safe values shown as changed rows** of the Settings tab; it never writes by itself, never moves the machine in this slice, and does not replace the full settings.

**Why.** For a maker who rarely adds a mill, `$110` or `$120` mean nothing. The assistant replaces typing many values by describing the machine; fine tuning stays in Settings (customer, 2026-12-13).

**What it asks** (each question one screen, **every one skippable, "I do not know" always an answer with a safe default**, Back always possible, answers shown as chips that can be changed; permit over refuse: nothing is refused, only marked):

1. **Kind:** laser (diode, CO2) or mill; for a mill a one-line description to pick from: light desktop (a 3018, a "Volksfraese"-class machine), medium (aluminium profile or steel frame), heavy (cast or welded, ball screws), something else / I do not know. The database of slice 8 later adds "like this machine" here.
2. **Rigidity** (mill only): light, medium, rigid, I do not know (prefilled from the kind, changeable). A laser has no rigidity question: its class comes from the drive and the kinematics.
3. **How each axis is driven:** belt, lead screw, ball screw, rack and pinion, I do not know; asked for X, with "same for Y" and a separate answer for Z on a mill (a mill's Z is usually a screw while X is a belt on some machines). Steps per mm are **never** asked or guessed here: they come from the controller's read, a typed value, or the calibration of slice 11.
4. **Kinematics:** a normal gantry (default), **CoreXY** (both motors move X and Y together) or a **moving bed** (the motor moves one direction, the bed the other; the assistant asks which axis the bed carries), I do not know. Effect (Proposal): the bed axis gets the lower acceleration (more mass moves); CoreXY limits X and Y to the same value; if the controller family cannot do CoreXY natively (to verify per family: plain GRBL has no CoreXY mode, grblHAL has one as an option), the assistant says so in words and leaves the choice to the maker.
5. **Limit switches:** yes, no, I do not know. Only a "yes" proposes homing rows; an unknown answer leaves homing as read (never switch homing on by a guess).
6. **Travel and spindle range** are not asked when the controller was read (they come from Read); asked only when there is no read, as numbers with "I do not know" leaving them untouched.

**What each answer feeds.** Max rate per axis (`$110` to `$112`), acceleration per axis (`$120` to `$122`), junction deviation (`$11` where the controller has it; else untouched), homing feeds and pull-off (`$24`, `$25`, `$27` only on a "yes"; `$21` and `$22` stay the maker's, S4; architect departure 4, ADR s0nm), direction mask (not guessed: slice 4b checks it), travel (`$130` to `$132`) and spindle (`$30`, `$31`) only from a read or typed numbers. The answers are also stored in the machine profile **record** (kind, rigidity class, drive per axis, kinematics; ADR s0nm): record-only content (a record format bump per family), **no project feature and no `format_version` change** (architect departure 3, replaces "a feature with a level"). They are also read later by the feeds suggestion of the CNC materials and tools (`hhhm-cnc-materials`; to verify how a machine limit enters) so that rigidity bears on feeds and speeds as the customer says; the assistant itself only sets machine values.

**What "safe" means (rule, Proposal; it is a safety rule, so the customer confirms it):**
- S1: each (kind, drive, rigidity, axis role) class in the data table has three numbers per setting: **start** (at most 50 % of typical), **typical** and **cap**. The assistant proposes the **start** value. A test run (slice 4b) may raise a value up to the **cap**, never above it.
- S2: a value above the cap exists only if the **maker types it in Settings**; the assistant never proposes, steps to or writes one. Where the maker's typed or read value is already higher than the cap, the assistant leaves it and shows it as "your value".
- S3: "I do not know" gives the lowest class that fits the kind; a guess never raises a value the controller already has: a proposal higher than the read value is shown as a changed row and marked, never applied by the assistant, and the maker presses Write.
- S4: nothing is guessed that decides geometry or safety stops: steps per mm, travel, direction, homing on (`$21`, `$22`), laser mode and max power stay as read or typed.
- S5: the class table is data in the repository (one file, reviewed with the customer at Ready, never fetched), with each row citing why; the numbers are not fixed in this concept.

**Which parts are also right for a laser, and which are CNC only.** Laser: kind, drive, kinematics (belt gantry, CoreXY lasers, moving bed all exist), limit switches, max rate, acceleration, junction deviation. CNC only: rigidity, a Z axis drive, spindle questions and the feeds-and-speeds link.

**What changes in the demo.** The Set up tab shows the questions as chips and pick rows; at the end a summary lists the proposed rows with old and new values; **Show in Settings** switches to the Settings tab with those rows marked changed; **Write** is the slice 1 Write. Try on the simulator: answer "light mill, belt X and Y, ball screw Z, gantry", see the start values, write them, Read again.

Criteria (draft; superseded by the binding S1b-* criteria below): the answers-to-values function is pure (core), golden tables per class; "I do not know" on every question yields the lowest class and a valid set of rows; no proposal exceeds its cap (property test); no row for steps per mm, travel without a read, direction or laser mode is ever proposed; a proposal never lowers or raises anything unless it is shown as a changed row; skipping every question leaves the Settings table unchanged; the profile record's answers round-trip and an older project opens unchanged (no `format_version` change).

## Slice 2: Locks

**Decided by the customer 2026-12-13:** (1) **Only an owner can change anything about the machine.** A member can change nothing on the mill, ever: no settings write, no setup, no test run, and no request that an owner could confirm (this replaces "owner confirms a member's request" of Frage yyy0 A and answers Frage cdqt: a member cannot set a lock, because a member cannot write anything). (2) **Purpose of a lock:** not against members (they cannot write anyway) but so that the **owner does not change things by accident**, and to **protect what was set up at the connector from Curvyo** (the app). (3) **Locks are set with `curvyoctl`, or at the connector itself** (its config, `connector.toml`, on the host). **Once locked, the Curvyo app cannot unlock**: **setting** a lock is allowed with `curvyoctl` as an owner from any computer (or in `connector.toml`), **lifting needs local access to the connector's host** (Frage 4v2s, answered B). The app shows the lock and "lifted only at the connector's host"; values stay readable (permit over refuse); **Write skips locked rows and says so**. (4) **"Lock everything"** stays (his earlier wish) as a `curvyoctl` action.

**One-line meaning (Proposal, to confirm):** a *lock* is a per-value rule held at the connector: the connector refuses every write of that value from the Curvyo app, including from an owner's app, until the lock is lifted with `curvyoctl` or in the connector's config; it protects a set-up value against an accidental change.

**Roles today (verified 2026-12-13, `0128`, `0118`, `0177`) and what this epic changes.** Owner and member exist per connector (ADR 0071; `0177` keeps them per machine). A member **can today**: send a job (`SubmitJob`) and see status; `Pause` and `Stop` at once (Frage 249 A, A13); `Start` and `Resume`, **Home** and **Frame**, which wait for an owner (`AwaitingLocalStart`, A13, `0118` criterion 12). A member **cannot today**: Jog and Go to point (`Error { OwnerRequired }`, the jog pad is absent in a member's app, `0118` criterion 12, Frage 380 A), Run from line, and every owner call (A9: config, pairing, clients, log, reset). This epic adds only: **settings write, the assistant's writes and the test run are owner-only**, a member's attempt gets `Error { OwnerRequired }` and nothing waits for an owner; **reading** settings stays as built (`0174` criterion 26; reading changes nothing). **It removes nothing that exists**; whether "nothing on the mill" also covers a member's Start, Home, Frame, job send is Frage 4n3k (default: it does not).

**What changes in the demo.**
- The **Settings tab** shows a lock symbol on a locked row (plain-text value, readable). **Text (Proposal, D7):** the group headings carry "n locked", and one short state line under the bar reads "12 locked at the connector <name> · curvyoctl settings unlock" ("Everything locked at …" when all are); **owner and date move to the lock glyph's accessible name and tooltip** ("Locked at the connector by <owner name> on <date>", or "Locked in connector.toml"), and join the state line when one owner set every lock. Lifting is said as "Lifted only at the connector's host" in the lock's wording **The app has no unlock and no lock control** (Frage 4v2s B: the app neither sets nor lifts). A member's app shows the Settings tab read-only with the same marks, **the whole pane read-only including the Program group (Frage qytx B)**; Set up and Jog tabs are absent for a member (as the jog pad is today).
- **Write** sends the unlocked changed rows and **skips the locked ones, saying so** in the status line ("2 rows locked, not written"); a changed locked row keeps its dot and the lock symbol; Load marks locked rows "locked, not changed"; the assistant's proposals and the test run's levels (slices 1b, 4b) skip locked rows the same way, and a test run stops stepping at a locked row.
- At the connector: `curvyoctl settings lock <key>...`, `unlock <key>...`, `locks` (who set it, when), and **`curvyoctl settings lock --all` / `unlock --all`** ("Lock everything", his wish, stored as the per-value rows: no group record, a row a later read adds starts unlocked and `locks` says "n of m locked"). The same locks can be written by hand in `connector.toml` (`[locks]` section, config `format` goes up by one; an older connector refuses a file it does not understand, as `0161` criterion 104); a hand edit is picked up at the next start or `curvyoctl apply-config`. The lock is held per machine (`0177`).
- **Setting vs lifting (Frage 4v2s B, answered by the customer 2026-12-13).** `lock`, `lock --all` and a `[locks]` entry may be set by an owner from any computer that holds an owner token (`curvyoctl login`, `0128` A8, A35), so a remote owner can lock the setup. **`unlock` and `unlock --all` need local access.** Checked today: `0128` offers one network API with tokens (`listen` address, TCP); there is no local-only call and no local socket; a "local" notion exists only as peer-address classes (A4, maintenance mode), `0173` NW13 marks the computer's own connector as `local` (loopback), and `0169` starts the connector as a sidecar of the app on the same computer. **So "local" is new connector surface (Proposal):** an `unlock` is accepted only when **both** hold: the peer address of the connection is **loopback or the host's own address** (the address the connection arrived at; architect departure 2, ADR xw54, replaces a second loopback listener) **and** the client identifies as `curvyoctl` (**the client kind travels in `Hello.software`, not in `Authenticated`, architect departure 1, ADR xw54**, because the app on the same computer, `0169`, also connects over loopback and must still not unlock). A remote owner's `unlock` gets `Error { UnlockLocalOnly }` (named, with the host's name; nothing changes); an app's `lock` or `unlock` gets `Error { LockedAtConnector }`. Editing `connector.toml` on the host stays and is picked up as above. The architect may replace the loopback check by a local Unix socket with file permissions (stronger, same behaviour for the maker); a tunnel on the host (an SSH forward, a reverse proxy) makes a remote peer look like loopback, which the docs say; a lock is not a safety device (below).
- A lock is a rule of the connector, **not a safety device** for the controller: anyone who types into the controller's own console, uses a USB cable to the board, or holds an owner token with `curvyoctl` bypasses it; the docs say that, nothing in the UI says "secure".

Criteria (draft): a write of a locked key from the app is skipped by the connector, which answers per row `Locked` with the key name, and nothing is sent to the controller for that row (recording-controller test: zero bytes); a mixed Write sends exactly the unlocked rows; a member's `WriteSettings`, a lock call and a test-run level get `Error { OwnerRequired }` and no message waits; `lock`, `unlock` and `--all` from `curvyoctl` as an owner work and are logged in `admin.log` with client, key and time; remote `unlock` and `unlock --all` by an owner are refused with `UnlockLocalOnly` and the lock stays; the same call from loopback by `curvyoctl` works and is logged (rig without hardware: the connector in a test process with a simulator, one connection from the loopback address and one from an injected non-loopback peer, as `0128` A4's tests; the QEMU rig of slice 6 runs the remote case across the guest's network); an `unlock` from loopback by the app client is refused with `LockedAtConnector`; a lock survives a connector restart and a reset of one machine (`0177`: per machine); `curvyoctl settings locks` lists locks with who set them and when; a hand-edited `[locks]` section is read and shown in the app; locks apply to every writer of the connector (settings of slice 1, assistant, test run, calibration of slice 11).

## Slice 3: Program lines and the CNC fields that are not the controller's

bCNC's second half: units, laser cutter flag, decimal digits, arc accuracy, start-up line (G90), DRO zero padding, **header gcode** and **footer gcode**. **Slice 3 builds only header and footer lines (architect departure 5, ADR hg07).** Decimal digits, arc accuracy and the separate start-up line are **out of scope of slice 3** (unchanged fixed writer rules per dialect; a later story if the customer asks). These are properties of how Curvyo **writes** or **shows** things, not of the controller. Most already exist as fixed rules per dialect (`t049`: 3 decimals, `G21 G90 G17 G94`, arcs with IJ, line length 79, header `M3 S`...) and the question of making them editable was declined by default (Frage 56dm A).

**What changes in the demo (Proposal; shape depends on Frage 72wk).** In the Settings tab, a group **Program** per machine profile with **Header lines** and **Footer lines**, each **one multi-line field** (Proposal, D8; not a list of rows with Add and Delete), in the machine's dialect, with a closed list of `{name}` variables per family that Curvyo's writer fills (ADR hg07: laser `{s_max}`; CNC `{tool}` and `{rpm}` of the first run; no template language). The lines are profile data, not the controller's: saved like a Machines tab field, **not part of Write, not in the Load/Save `$n=v` file, never locked** (Proposal, D9; locks are the connector's), shown also never read, disconnected and in the browser build. They are stored in the profile record and its page copy as new project content: a feature with a level (`laser.program_lines`, `cnc.program_lines`, readonly; ADR dqvc and hg07, `docs/guides/format-features.md`), never a bump of `format_version` by this story.

Criteria (draft; superseded by the binding S3-* criteria below): the lines are written exactly as typed before the first move and after the last (golden per dialect); a line that is not printable ASCII or exceeds the dialect's line length is flagged on the row (permit over refuse: it is written as typed and the flag is a warning, never a block); Send to machine and Export job file use the same lines; with no lines typed the output is byte-identical to today's goldens.

Not in this slice: LightBurn's Cut and Engraving **parameters** (idle speed, start speed, line shift speed, facula size, engraving factor, rotary, wireless panel speed): they belong to a Ruida-class controller (slice 10), not to GRBL; for GRBL the equivalent values are the `$` rows of slice 1 and `0174`'s rapid and acceleration.

## Slice 4: Comfortable jog on screen

**Decided by the customer 2026-12-13 (Frage hcyd): the jog pad lives only in the Machine pane's Jog tab** (its own tab, so one switches and does not see the rarely changed settings); **it arrives with slice 4 (Proposal, D1)**. The Operations tab's Machine controls keep a **Jog** button that opens the pane on the Jog tab; the pad in the Operations footer (`0118` criterion 15, `0161` slice 8) goes, which changes accepted behaviour by the customer's word. **Frage a9kf: B:** each jog device is armed on its own (slice 5). A member has no Jog tab, as today (`0118` criterion 12).

**What changes in the demo (Proposal).** The jog pad of `0118` / `0161` slice 8 is **one component, in one place: the Jog tab** (**slice 4 moves the existing pad there** and, in the same step, removes the Operations footer pad and turns the toolbar's Jog button into "open the pane on the Jog tab"; until then the footer pad stays as built, `ux-notes.md` D1; slice 4 is also where the Jog tab first appears in the strip). Additions to it: In order of the customer's likely first use: a typed step and a typed jog speed next to the steps (`0118` Frage 315 option B, never chosen), a **Z jog on a laser** with a motorised Z (`0118` Out of scope, `qg91`'s `motorised_z`), **go to a point** (the list of slice 4c), and the head's position drawn on the canvas while jogging (`0118` 2b has it for Frame). Hold-to-move, Stop, the states and the clamp to travel stay exactly as built (one implementation).

Criteria (draft): the pad exists once in code and shows only in the Jog tab (the Operations tab's Jog button opens that tab; no pad in the Operations footer); a typed step or speed is clamped to the controller's `$110` to `$112` and travel, with the clamp shown; Z jog on a laser is offered only when the profile says `motorised_z`; every motion rule of `0118` criteria 8 to 14 holds unchanged (the tests of that spec are the tests here).

## Slice 4c: Points on the Jog tab

**Decided by the customer 2026-12-13:** on the Jog tab one can **add find-again points** (reference points); the machine itself can hold one or two (the controller's stored positions), settable from Curvyo; the different **zero points** (work coordinate systems and the temporary offset) are settable too (set the active one's zero here, per axis or all; choose the active system); and there is **a list of the points one has, with Go to on every point.**

**Already defined (reused, not respecified).** `0161` criterion 97: **Zero X Y** and **Zero Z** on a CNC pad write `G10 L20 P1 ...` (G54). `0118` criterion 29 to 33: **Set origin here** stores a laser page's *user origin* on the page, written **nothing** to the controller (Frage 312 A; `0118` Out of scope names `G10`, `G92`, `G54`); **Go to point** (focus point, criterion 34) is owner-only. `0140` (Draft) criteria 9 to 14: a **Reference points** list in the machine profile (name, X, Y in machine mm; Add typed, Store position, Rename, Delete with inline confirm, synced with the profile `0116`; page points are `0140`'s). Slice 4c builds the list and its three row kinds on the Jog tab; `0140` keeps the job-start use of a point (a Start from pick). My earlier line that `R-MFG-LASER-007` is Done is wrong: `0140` is Draft; verify at Ready.

**One list, three kinds of rows** (section "Points" in the Jog tab, below the pad; each row: a kind symbol, name, X Y (Z) in machine mm, row actions):

1. **Controller positions: `G28` ("Home position") and `G30` ("Second position").** Stored in the controller. **Set from here** sends `G28.1` / `G30.1` (the head's machine position); typed coordinates are not offered (the words only store the current position; to type, jog first or use an own point). Read from `$#` (`[G28:..]`, `[G30:..]`). Owner-only, lockable (slice 2; GRBL keeps them in EEPROM, verify).
2. **Work zeros: `G54` to `G59`, and the temporary `G92`.** The row shows the offset in machine mm (from `$#`); the **active** system is marked (from `$G`). Actions: **Make active** (sends `G54`..`G59`); **Set work zero here** with a pick **X, Y, Z or All**: `G10 L20 P<n>` with `0` for the picked axes, or a typed value for the axis (the head's place becomes that work coordinate); for `G92` the row is shown only while non-zero, with **Set here** (`G92`) and **Clear** (`G92.1`; volatile after a reset, verify). **Relation to the old buttons:** Zero X Y and Zero Z of `0161` criterion 97 stay beside the pad and are the same operation as **Set work zero here** on the active system (X Y / Z picks, one implementation, the row shows the new offset after); on a laser, Set origin here stays the page's user origin and writes nothing, and the laser's work-zero rows are the new, explicit way to write `G10 L20` (owner, own press, never automatic). That **changes `0118`'s Out of scope** ("writing `G10`, `G92`, `G54`") by the customer's word, for these rows only.
3. **Own points (Curvyo).** Named points in machine coordinates, X and Y (Z optional, mill only): **Add point** (typed, or **Set from here**), **Rename** (edit in place), **Delete** (trash; the row turns soft red; press again; no dialog). They are **`0140`'s machine-profile reference points** (one list, one implementation; per machine, not in the project, synced with the profile, **not** at the connector, so `curvyoctl` does not see them by default). Page points and the page's user origin stay `0140`'s and `0118`'s.

**What Curvyo reads.** `$#` (offsets, `G28`, `G30`, `G92`, `TLO`, `PRB`) and `$G` (active system), on opening the tab and after each Set, never while a job runs (as slice 1 Read), never polled; the list shows only its timestamp, no success notice. A row the controller did not answer is empty, not guessed.

**Go to (new one-line meaning, Proposal): *Go to point* moves the head to the row's machine position at rapid with the laser or spindle off, as a motion command of `0118` (criteria 8 to 14: states, clamp to travel, Stop cancels with `0x85`, keep-alive, owner-only: a member has no Jog tab and is refused).** Curvyo sends its own `G53 G0` moves computed from the read offsets, never `G28`/`G30` words (they move all axes at once through an intermediate point, which the safe-Z rule cannot split). **Mill (Proposal, Frage ettp):** first raise Z to the profile's Change height (`0161`), then XY at that height, then stop: **Z is not lowered**. The row then offers **Lower Z** (a second press, only for a point that has a Z, to that Z); a point without Z never lowers. **Laser:** XY only, laser off, Z (a motorised Z of `qg91`) untouched. Going to a **work zero** goes to its machine position (XY, and Z by the same rule); going to a work-zero whose offset is zero on every axis is allowed ("at machine zero").

**Without homing (permit over refuse).** Go to and Set from here follow `0118` criterion 13/17 (homed since connect) **when the controller has homing enabled (`$22`)**: it is in Alarm or refuses until homed, and the row says "Home first". **With homing off, everything works** and a note on the list says "Homing is off: points are measured from where the machine was switched on"; **Set work zero here, Make active and typed own points need no homing** at all (they are relative). Verify the exact `0118` rule at Ready.

**Roles and locks.** Setting a controller position, a work zero or the active system is a write: **owner-only** (slice 2; a member's list is read-only and has no Go to, as it has no Jog tab), a locked row is skipped and says "locked, not written" (keys `G28`, `G30`, `G54`..`G59`, `G92`, "active system"); Go to is not a write and works on locked rows. Own points are the app's data: locks and roles do not apply to them.

**Other controllers (later slices, one line each).** LinuxCNC: same words (`G54`..`G59.3`, `G28.1`, `G30.1`, `G10 L20`), offsets in its parameter file, read through its status interface, no `$#`. Smoothie: `G54`..`G59`, `G10 L20` and `G28`/`G30` where its firmware has them (verify). Duet / RRF: `G10 L2`/`L20` for work coordinates; **`G30` there is bed probing, not a stored position**, so the "Second position" row does not exist on Duet.

**`curvyoctl` parity (Proposal).** A new verb group beside `settings` (`0128` has flat verbs; this follows slice 1's `settings`): `curvyoctl points list`, `points set <G28|G30|G54..G59|G92> [--here | --x <mm> --y <mm> --z <mm>] [--axes X,Y,Z]`, `points active <G54..G59>`, `points go <row>` (owner, same rules; `--lower` for the second step), `points clear G92`. They cover the controller rows only; own points would need to live at the connector, which `0140` does not do, so **parity for own points is not offered** unless the customer moves them (not asked; default stays).

Criteria (draft): `$#` and `$G` are parsed into rows by a golden (including the active mark and an unanswered row); Set from here sends exactly `G28.1`, `G30.1`, `G10 L20 P<n>` with the picked axes, `G92`, `G92.1` and nothing else (recording controller); Zero X Y and Zero Z of `0161` and Set work zero here on the active system produce the same bytes; a member's attempt gets `Error { OwnerRequired }` with no state change; a locked row is skipped and reported, Go to still works; Go to on a mill sends, in order, a Z raise, an XY move at that height, and no Z lowering, and Lower Z a second move only for a point with a Z; on a laser only `G53 G0 X Y` with the laser off; Stop at any point leaves no pending motion; with `$22=0` a Go to runs with the note, with `$22=1` and not homed it is refused with "Home first"; adding, renaming and deleting an own point (inline confirm) round-trips with the profile and an older profile opens unchanged; Delete never touches the controller.

## Slice 4b: Test run in the assistant

**One-line meaning (Proposal, to confirm; Frage r89n, answered A):** a *test run* moves the head through a fixed pattern inside the travel with the spindle off (laser off), at a stated speed and acceleration, so the maker can hear and see whether it is comfortable, and steps up level by level while the maker says yes; the level where the maker stops becomes ordinary changed rows.

**Why.** People have no feel for mm/min. "Can we go faster? Do you feel safe going faster?" replaces a number the maker cannot judge (customer, 2026-12-13).

**Before the first run (once per run, as a safety checklist of `bjx3`, the maker confirms each line):** the travel is clear (no workpiece, no clamp in the pattern's area, shown on the canvas as the pattern's rectangle); on a mill the spindle is off and Z is at the top of its travel (the run lifts Z to the top first, and only if the position is known); a hand is on the machine's own emergency stop; the start point is marked on the machine (tape or pencil) for the return check. The pattern's size is shown (default 50 x 50 mm, typed, clamped to the travel when it is known).

**What the run does.** Motion rules of `0118` criteria 8 to 14 hold unchanged (states Idle, clamp to travel, keep-alive, Stop; a member cannot start a test run, it is owner-only like every write); the spindle is sent off (`M5`; on a laser `S0`), no cutting move exists. The pattern per axis: back and forth along the axis, then the diagonal, then a square with sharp corners (it shows junction deviation and acceleration), three rounds, ending exactly at the start point. Levels: level 1 is the assistant's **start** value (slice 1b rule S1); each next level is +25 % (Proposal) up to the class **cap** (S2); at the cap the run says "That is the highest the assistant goes" and offers Settings.

**How levels apply.** A controller clamps moves to its own `$110` and `$120`, so a higher level means the trial values must be on the controller. Each level is therefore **one explicit press that writes the level's rows** (slice 1 Write, owner rules, locks, log in `admin.log`; a locked row refuses and the run says "locked, not changed" and stops stepping): the maker presses **Run level n**, which writes and runs. The previous values are kept for **Restore previous values**; **Stop restores the previous values unless the maker presses Keep** (Proposal, `ux-notes.md` 5y7j; the restore is a write on the connector's behalf of the maker's Stop, logged); a lost connection leaves the last written level and says so, and Restore previous values stays available. After each level: **Faster** / **Stay here** / **Too fast, go back one level**, and a **Return check**: "Did the head come back to your mark?" Yes / No / Not sure; a **No** is a lost step and counts as "too fast" for that level. **Stay here** or the cap ends the run; the chosen level's rows are the changed rows of the Settings tab and **Write** keeps them (they are already written; the row dots show the difference to the values before the run).

**How it stops.** The on-screen Stop of `0118`, any change of state to Hold or Alarm, a lost connection or focus (as slice 5's rules for jog) end the run at once; the run never continues by itself after a stop.

**Direction check (in the same flow, Proposal).** Before the first run, **Check directions**: the head jogs +X, then +Y, 5 mm each, on a press; the maker answers "Did the tool move to the right / away from you?" (a moving bed makes this unobvious); a "No" proposes the direction mask row (`$3`), a changed row, never applied by itself.

Criteria (draft): the level sequence and caps are a pure function (golden); the run's G-code is a golden per dialect for the pattern (spindle off in every line group, ends at start, inside travel); a run never starts outside Idle/Ready, without all checklist lines confirmed, or when the position is unknown and no typed size is confirmed; Stop at any point leaves no pending motion (recording test); each level writes exactly its rows and logs them; Restore writes the previous values exactly; on the simulator with the machine model (below), a level above the model's limit ends with the simulator's lost-steps report and the Return check answered "No" by the test script, so the run steps back one level and ends at the previous one.

Laser: all of this applies (gantry, belts; spindle off means laser off); CNC only: Z in the pattern, lifting Z first, the spindle line of the checklist.

## Slice 5: Gamepad and keyboard at the desktop app

**One-line meaning (Proposal, to confirm):** an *armed* jog input is one the maker switched on for this session in the jog pad; until armed, no key or button of any device moves the machine.

The browser's Gamepad API reads any gamepad (and many jog-dial HID devices that present as one) in the desktop app's web view without a new dependency (**to verify** in the Tauri web view on Linux; fall back: the connector route of slice 6). A **Devices** row in the Jog tab lists detected devices (keyboard, each gamepad or dial separately), each with **its own Arm toggle** (Frage a9kf B, decided by the customer 2026-12-13): arming a gamepad does not arm the keyboard, and disarming one leaves the others as they are. Mapping (Proposal): left stick or D-pad jog in X and Y, triggers or right stick Z, a face button changes the step, **Start/Back never starts or stops the job** (job control stays on screen), and **any button on any device is a Stop** only if the maker maps one (the on-screen Stop and the device's own emergency stop are the only guaranteed stops; the story does not promise a hardware stop). The keyboard (arrow keys, Page Up and Down) works only with the pad focused and armed.

Changes accepted behaviour: `0118` criterion 11 and Out of scope ("no arrow-key jog", "gamepad or pendant") and motion rule "never from a key the maker did not press on a focused control". Reason: customer, 2026-12-13. The rule survives in this form: an armed pad still never moves on its own (no motion on connect, on focus change or on a stuck stick at neutral), a device that disappears or a window that loses focus **cancels the jog at once** (jog cancel `0x85`, the keep-alive of `0118` criterion 18 already times out a lost client), and a member has no jog at all (refused with `Error { OwnerRequired }`, no Jog tab, `0118` criterion 12; unchanged, so a member cannot arm anything).

Criteria (draft): armed state is **per device**, per session and per window, never stored; losing focus, a lost device (that device only disarms), Stop, a job start or a connection loss disarms, and so do **10 minutes without any jog input** (Frage rva5, A plus C; one clock, injected in tests; the same 10 minutes as the connector's arm in slice 6); deadzone, step and the mapping are kept per device in the app's local storage (device-local, not in the project); a test with injected gamepad events and an injected clock covers arm, jog, release, disconnect, blur; no motion is possible with the pad disarmed (recording test).

## Slice 6: A jog device at the connector

The machine often has no computer beside it: a Raspberry Pi runs the connector (`0128`). A jog dial (USB HID, or an encoder wired to the Pi) or a gamepad plugged into the connector host moves the head with the app closed.

**Proposal.** An **input hook** of the connector (ADR gy9m's mechanism: an installable executable under the connector's rights, driven by the connector, `Frage f7gq` A) reads the device (Linux evdev, **no new dependency inside Curvyo**: the hook is its own small program) and sends jog commands over the connector's own local interface, under an owner's identity (the hook is configured by `curvyoctl hook add ...` and holds a client token like any client). Everything the connector refuses for a client (states, travel clamp, locks, the member rule) it refuses for the hook. An *arm* is a state of the connector (`curvyoctl jog arm`), time-limited (**Proposal** 10 minutes, renewed by any jog), so a forgotten device cannot move a machine hours later. A hook can show the controller's state on its device only if the device has a display; not in this slice.

Needs the architect: whether gy9m already covers "a hook that sends commands" (it describes hooks that the connector drives, outputs such as an air pump), or the input direction is its own decision (ADR below). Nothing here builds before that is answered. Slice 5 and slice 6 do not depend on each other. Order (Frage v22x: A first, then B): slice 5 before slice 6.

**Testable without a Raspberry Pi (customer, 2026-12-13; Proposal for the method).** The connector is built for the Pi's architecture (aarch64 Linux) and run in a QEMU guest (a stock Raspberry Pi OS or minimal Linux image); the input hook reads evdev, so the test creates a virtual input device (uinput inside the guest, or QEMU's own input injection `input-send-event`) and replays scripted events (dial turns, button presses, unplug) against a connector that talks to a simulator of the machine over TCP. The same test runs on the host without QEMU for speed; the QEMU run is the nightly step that proves the Pi image's rights, device paths and start-up. Criteria (draft): a scripted dial turn moves the simulated head by the configured step; no event moves it before `curvyoctl jog arm`; arm expires after 10 minutes of the guest's injected clock; unplugging the virtual device cancels the jog (`0x85`) and disarms; the member and lock rules refuse the hook exactly as they refuse an app client.

## Slice 7: Tool change, manual scenarios, and the guide

**One-line meaning (Proposal, to confirm):** the machine has one **tool-change description**: how a tool is changed on this machine (by hand or by a changer), where the head goes for it, and how the new tool's length is learned (not at all, tool length sensor, touch plate on the workpiece or the spoilboard, or the controller's own). Curvyo writes the job from that description and shows the **guide** from it.

**Manual change today** (`0161` criteria 75 to 77, 79, 99): `M5`, retract to Change height, `M0`, optional `G38.2` probe on a plate, spin-up. This slice generalises it into four scenarios the customer named (**Proposal**; order answered: Frage vpxk A, A to D as listed, GRBL and grblHAL, demonstrated on the simulator, not on the customer's mill):

- **A. Manual, no measuring** (today's default): stop, retract, change, the operator re-zeroes.
- **B. Manual, touch plate** (today's Probe switch): the probe clip, a plate of known thickness at a **position**; the head moves to the plate's X and Y (new: today it probes where it stands), touches, sets Z.
- **C. Manual, fixed tool length sensor** at a machine position: the head goes to the sensor's X and Y at safe height, probes, stores the tool length offset (`G43.1`/`G10 L20` per controller family); new fields: sensor X, Y, Z of the touch, probe feed, a **safe Z** and a **route** (a list of waypoints at safe Z around fixtures, since the fixtures are on the page: R-MFG-007).
- **D. Manual, plate on the workpiece** ("sometimes rather manual, contact plate on top of the workpiece"): as B with the plate on the stock's top (the stock of `5mrn` gives the top), Z of the work zero is set from it.

**The guide (Operations panel).** While a job has tool changes, the Operations tab shows an ordered **Tool change** list for the next change, one row per step, each step marked **Automatic** (Curvyo or the controller does it and the row shows its state from the controller's report: "At change position", "Stopped") or **You** (a press of the row's button confirms it: "Spindle is off", "Tool is in", "Probe clip is on the tool", "Release"). It is a state list, **not** a hint label: no step text is shown unless the step is in play; no tooltip prose (customer rule: no hint labels). Steps and their sources follow the table "What Curvyo can know"; where the controller cannot report a fact (spindle off, motors locked), the row is **You**. The job continues only after the last **You** row is confirmed (the `M0` hold of `0161` criterion 99 is the mechanism; the "release" is Resume). A step that is configured to be skipped is not listed. During the hold Jog, Home, Zero and Stop work as today (`0161` criterion 99).

Criteria (draft; written at Ready): per scenario a golden file per dialect that writes it (GRBL and grblHAL; the others only if their writer already has the words, `t049`); the guide's rows per scenario and their state per controller report as a table test; a row marked Automatic changes only on the controller's report, never on Curvyo's own send (virtual GRBL test where the report is withheld: the row stays "Waiting"); the Play bar of the Toolpath view shows the same list (`0161` criterion 77); the project's tool-change description is **new project content** with a feature level (ADR dqvc).

Out of scope here: ATC (slice 9), tool offsets table beyond the one length per tool, a tool-length database, laser-sensor tools.

## Slice 8: Machine database and the assistant's tool-change steps

**Machine database.** A curated list of ready-made machines (name, kind, work area, controller, spindle range, Z travel, tool-change description, sensor positions where the vendor documents them, settings recommended by the vendor) **shipped inside the app as data in the repository**, reviewed by the maker's own judgement, never fetched at run time, nothing sent anywhere (CLAUDE.md §3: no data leaves the machine). Picking an entry creates a machine profile and, where the controller and connector allow, offers the settings of slice 1 as a diff to apply (never applied without Write). Source: Frage 7z3y A (curated by us from vendors' public manuals; each entry cites its manual; **LightBurn's and Fusion's files are never read, copied or touched**). **The database is made freely available (customer, 2026-12-13):** it lives in its own public repository `https://github.com/curvyo/machine-database` (created by the customer, 2026-12-13; still empty), so other programs and makers may use and extend it; the app embeds a pinned release at build time (never fetched at run time). The licence is **CC0 1.0** (Frage nzc7, answered A by the customer 2026-12-13). Entries are plain TOML or JSON per machine under a `data/machines/` folder with one golden test per entry shape; a bad entry fails the build, not the app.

**The assistant (Set up tab, slice 1b) gets the database and tool-change steps here.** The database feeds the assistant's guess: "my machine looks like this one" picks an entry (or the most similar one by kind, drive, rigidity and kinematics, shown as "Similar to: <name>", changeable) and its vendor values replace the class's **start** values where the entry has them, still bound by the caps of rule S2 and still shown as changed rows; with no similar entry the classes of slice 1b apply. Further steps, each skippable and none writing without Write: (a) read the controller, (b) tool change: manual, touch plate, sensor or ATC, (c) for a sensor or plate: jog to it (the Jog tab) and **Set from here** (the head's position becomes the sensor position, safe Z from the current Z), (d) a trial of the sequence on a simulator and then on the real machine with the operator's hand on stop, (e) the calibration of slice 11. The end result is a profile entry the maker can **Save as machine** and, if wanted, share as a file. It is a tool with canvas and panel steps, not a wizard dialog.

Criteria (draft): every database entry loads into a profile that passes the profile's own validation; the assistant's steps are a pure state machine in core with a test per step; **no assistant step moves the machine without an explicit press**.

## Slice 9: ATC and the visible sequence

**What the customer wants to see.** What the changer does between "T2" and the next cut: safe Z, the route to the tool length sensor around clamps and fixtures, the sensor's position, the magazine pocket, and the order (tool back, pick, measure, back to work).

**Proposal.** A **Tool change view** in the machine's tool-change description (slice 7) and a plan view in the **3D preview pane** or its own pane kind (the pane family exists): a top view of the work area with the stock and the page's fixtures (R-MFG-007), the magazine pockets, the sensor, the safe-Z route as a line with arrows and a label per leg, played with the Toolpath's Play at each tool change, so the maker sees the head leave the part, go round the clamp, touch the sensor and return. The route is configured in the machine (a list of waypoints; Curvyo checks a leg against fixtures and warns, permit over refuse) and **written** as moves in the job for a controller without its own changer macro (one writer, not a macro language); for a controller with `M6` and its own macro (grblHAL with ATC plugin, LinuxCNC, Mach with a macro) Curvyo writes `T<n> M6` and the view shows the **configured** sequence labelled "Controller does this" (it cannot be seen from the controller; the plan view shows what the maker said the macro does).

**This is the point where the one-machine-family rule bites:** ATC is only specified for **grblHAL** (the GRBL family's changer-capable controller) first, then LinuxCNC (file export). No universal changer model before a second family needs it (CLAUDE.md §6). Which controller is first: grblHAL (Frage vpxk A, answered); demonstrated on the grblHAL simulator with an ATC sequence (see "What the simulator must provide").

Criteria: none yet. Slice 9 gets criteria only after slice 7 is built and the customer has tried the guide on his own mill; the view's one-line meanings, the route fields and the controller are Frage vpxk and an ADR (below).

## Slice 10: Further controllers' settings: LinuxCNC, then Smoothie, then Duet

Customer, 2026-12-13 (Frage 8dpk): GRBL family first, then LinuxCNC, then Smoothie and Duet. A Ruida laser is **not scheduled** (LightBurn's screenshot stays a reference for the table's look only). None of these is "slice 1 for another controller"; each is a new controller kind: a `-io` controller, a connector protocol, status mapping, job sending, a simulator to test against. One machine family at a time (CLAUDE.md §6): 10a, then 10b, then 10c, each its own PR when tryable. The pane's table model (group, name, unit, value, lock) stays data, not a trait; a trait appears only with the second real implementation.

- **10a LinuxCNC.** `t049` knows LinuxCNC only as an export dialect (`.ngc`, `T<n> M6`, `G43`); there is no live connection, no settings, `can_send` is false. So it is a **new controller kind** and needs: (1) a connection to a LinuxCNC host (candidate: its `linuxcncrsh` network interface or a small connector-side adapter; the architect decides, ADR `linuxcnc-live-controller`, **needs-customer** because it is a new controller kind with a remote-control surface); (2) settings that are **INI values** (`[AXIS_n]` MAX_VELOCITY, MAX_ACCELERATION, limits, `[TRAJ]`, `[SPINDLE]`) and HAL, not a `$` table, so slice 1's table gets a second source, named in words with the INI key as secondary text; read and write of the INI go through the connector, a write is "edit this file on the host", logged, locked like any row; (3) status (position, state, spindle, probe) mapped into the same fact table as GRBL; (4) tool change `T<n> M6` handled by the controller's own macro (the guide shows "Controller does this", slice 9); (5) a LinuxCNC simulator (see below). Criteria at Ready.
- **10b Smoothie.** Settings are `config-get`/`config-set` keys of its config file; same table, new source.
- **10c Duet / RRF.** Settings are `config.g` values and the object model (`M503`, `M409`); same table, new source.

## Slice 11: Axis calibration

**One-line meaning (Proposal, to confirm):** *Calibrate axis* makes the machine draw or mark a known commanded length on scrap, takes the length the maker measures with a caliper, and computes the steps per mm that make the two equal; nothing is changed until the maker presses Write.

**What the operator sees.** A **Calibrate** step of the **Set up** tab (a tool with canvas and panel steps; the only place steps per mm are ever proposed, rule S4 of slice 1b; also reachable from the Settings tab's steps rows by a "Calibrate" button): (1) pick the axis (X, Y, Z; on a laser X and Y, a rotary's axis if the profile has one), (2) **Mark** sends a job of two ticks a commanded length apart (default 100 mm, typed; on a CNC an air move with a pencil or a dial indicator, Z by a dial reading), (3) the maker types the measured length, (4) the panel shows old and new steps per mm (`$100` to `$102` on GRBL) as a changed row of slice 1 with the percentage, (5) **Write** (slice 1's rules: owner, log, locked rows refuse). LightBurn's "Calibrate Axis" is the reference (its device-specific details not re-checked in this session). We do better: the new value appears as an ordinary changed row, can be locked afterwards (slice 2), and the whole step runs against a simulator whose axis scale can be wrong on purpose.

Criteria (draft): new steps per mm = old x commanded / measured (a pure function with a golden table); a measured length outside 50 % to 200 % of the commanded one is flagged, not refused (permit over refuse); the Mark job writes only inside the travel; a second Calibrate run after Write on the simulator with the scripted error gives a measured length within 0.05 mm of the commanded one; `curvyoctl settings calibrate <axis> --commanded <mm> --measured <mm>` prints the proposal and writes only with `--write`.

## Slice 12: Laser power tests

**Already there:** the test grid of `0112` (power x speed cells, judged and kept by id, one material shared by all lasers) and `qg91`'s power scale; reuse, do not build a second test system.

**One-line meaning (Proposal, to confirm):** the *power test* has two parts: a **power ramp** (a row of squares at rising power, fixed speed, on the maker's material; the maker names the first square that marks, which is the machine's lowest effective power, and the first that does not get lighter, its saturation) and a **power curve** (the maker types a power meter's reading, in W, for each of 10 steps of S; Curvyo shows the curve and the linearity error and offers the measured scale to `qg91`'s power scale). The ramp is a new resolver of the Test grid tool (one axis); the curve is a typed table with no hardware connection.

Criteria (draft): the ramp places the squares as ordinary operations (the same resolver rules as `0112`); the picked lowest power is stored as a field of the laser profile (to verify whether the profile already has one; otherwise **new project content**, a feature with a level, ADR dqvc); the curve table is saved with the machine and never sent anywhere; the simulator's scripted S-to-W curve (non-linear on purpose) gives the same table the test types.

## Slice 13: Camera as a measuring source

There is **no camera spec**: `0121` print-and-cut names a `0120` camera-calibration that does not exist. This slice does not specify the camera; `0120` is its own concept (the customer to start it) and must give what `0121` lists (image to bed map with stated accuracy in mm, snapshot, a pure pixel to machine mm function). **This slice** only plugs that function in: in slice 11 the maker clicks the two ticks in the snapshot instead of using a caliper, and in slice 12 the ramp's first mark can be found in the snapshot. Not Ready before `0120` is Done; no criteria yet.

## Slice 14: Closed-loop feedback

**Meaning decided by the customer 2026-12-13 (Frage py0y A): measure and correct, confirmed by the maker.** Three rules hold (**Proposal**): Curvyo never adjusts anything on the machine while a job runs on its own; every correction is shown as a changed row or a proposal the maker confirms; the measurement source is a typed value, a probe or the camera of slice 13. Criteria at Ready, after slices 11, 12 and 16 are built (the loop is their confirm-and-write step reused).

## Slice 15: Workholding in the route and the toolpath

**Already there:** fixtures as page objects (pins, screws, clamps, brackets: `0102`, `0113`, R-MFG-007) that the CNC page uses (R-MFG-CNC-004); the stock (`5mrn`). **New:** a fixture has a **height** above the stock's top, and the machine's tool-change route (slice 9) and the toolpath treat a fixture's outline up to that height as a **keep-out**.

**What the operator sees.** Each clamp or fixture gets a Height in its properties (a number; defaults per kind, e.g. a toe clamp 20 mm, a pin 0, a screw its head). On a CNC page the Toolpath view draws a keep-out in the fixture's colour and flags: a cut or a rapid that enters the keep-out below its height (red segment, count in the status line, never a block); a rapid leg that crosses a fixture at safe Z below its height. The **Raise over fixtures** option (Proposal) lifts the rapids over any fixture to the highest keep-out plus a margin instead of the global safe Z when that is lower; an automatic XY detour around a fixture is **later** (the ATC route's waypoints of slice 9 stay hand-placed). Toolpath changes beyond the ATC route are exactly: the check, the flag, and the per-leg Z hop; the cutting moves themselves are never moved.

Criteria (draft): a fixture's height is stored with the fixture (new project content, feature level, ADR dqvc); the check is a pure function (path, fixtures, tool radius, margin) with a golden table; a path leg that touches a keep-out is listed with its object ids; Raise over fixtures changes only rapids, and the output of a page without fixtures is byte-identical to today's goldens; the simulator's crash detection (a scripted keep-out in the machine) is hit by the job before the option and not after.

## Slice 16: Probing the workpiece

**One-line meaning (Proposal, to confirm):** a *probe cycle* moves the head toward the workpiece at probe feed until the probe pin fires (`G38.2`), stores the contact position and sets a work coordinate from it; the maker confirms each cycle start, as in `0161` criterion 99.

- **16a Edge finder and Z touch:** one axis at a time: the maker jogs near an edge or the top, picks axis and direction, the cycle probes, and sets X, Y or Z zero (X and Y with the probe's or edge finder's radius added; Z with the plate thickness, as `0161` criteria 75 to 77). Also the position of a sensor or plate is "probed once and stored" for slice 7.
- **16b 3D probe** (a touch probe such as a 3D touch probe on a spindle holder): cycles **corner** (two edges), **centre of a hole or boss** (four contacts), **top surface**; each cycle shows its contact points on the canvas and writes the result as a work-coordinate offset or as a measured position the maker can use to place the job (alignment to a rotated stock is later).

What the operator sees: a **Probe** group next to Jog in the machine controls (slice 4's component), each cycle a button that starts only on a press and shows the probed points; `Pn:P` is shown as a fact (reported), contact is never inferred. Criteria (draft): per cycle a recording test on the simulator with the scripted workpiece (edge at X = 12.5 mm gives a work zero within the probe's repeatability), a no-contact run ends in the controller's alarm text and a clear notice, probing refuses outside Idle, the probe feed and the maximum travel come from the profile (`0161`'s Probe switch fields).

## Acceptance criteria

Slices 1, 1b, 2 and 3 are written below as numbered, binding criteria reconciled with `ux-notes.md` (D1 to D11) and `adrs.md` (2026-12-13); ids stay stable where the meaning stays, removed ids are not reused (ids `S1-C<n>`, `S1b-C<n>`, `S2-C<n>`, `S3-C<n>`); each is checked by a unit or core test, a recording-controller test against the virtual GRBL (the pty simulator, `--fake-controller`, R-MFG-CNC-007) or the machine simulations (https://github.com/curvyo/machine-simulations), never by hardware. They supersede the "Criteria (draft)" paragraphs of those slices above, which stay as the reasoning. The draft criteria of slices 4 and later are not binding yet. "A recording controller" is a controller double that keeps every byte the connector sent; "zero bytes" means that list is empty.

### Slice 1: Machine pane with tabs, Settings tab read and write, `curvyoctl settings`

- **S1-C1** Given a non-built-in GRBL-family machine in the Machines tab, when the maker presses Machine settings, then the side pane Machine opens with the Settings tab only (no tab strip is drawn while there is one tab; Set up arrives with slice 1b, Jog with slice 4; a tab is in the strip only when built and usable, never greyed), only one side pane is open at a time, and the last-used tab is remembered per computer (`curvyo.machine-pane`).
- **S1-C2** Given slice 1 is built, then the jog pad of `0118` / `0161` and its Jog toggle in the Operations footer are unchanged and exist once in code (the Jog tab and the move of the pad are slice 4), and every test of `0118` criteria 8 to 14 passes unchanged.
- **S1-C3** Given a GRBL or grblHAL machine and Read on the virtual GRBL, then the Settings tab lists every `$n` the controller answered in the groups of slice 1 (`$11` and `$12` in Motion), every group always open (no collapse, no group index; a sticky heading names the group), with the `$` number as secondary text, in under 2 s of CPU time of the test, and `$n` the controller did not answer shows an empty, unknown row, never a default.
- **S1-C4** Given `$` numbers the table has no name for, then they are listed raw below the groups and are editable as numbers; a value's range is shown only in the editor's refusal message, never on focus.
- **S1-C5** Given a changed row, then it shows a dot, can be reverted with one press without a dialog, and Write is enabled only while at least one row differs from the last Read.
- **S1-C6** Given Write, then the connector sends exactly one `$<n>=<v>` per changed row, waits for `ok` on each, answers `SettingsWritten` with a result per row, and the panel re-reads the table.
- **S1-C7** Given the controller answers `error:3` to one row, then the status line shows the controller's words, that row stays marked, and nothing further is sent.
- **S1-C8** Given a running or paused job, a Hold or Alarm that refuses `$` settings, or no connector, then Read and Write are disabled with the cause in words (for example "A job is running"). In Alarm only Write is disabled ("The machine is in Alarm"); Read stays offered, because GRBL answers `$$` in Alarm (`0174` J14) **(Proposal)**.
- **S1-C9** Given opening the pane, reconnecting or editing a cell, then nothing is written (recording controller: zero bytes until Write).
- **S1-C10** Given any successful Read, Write, Load or Save, then no toast or notice appears; the status line shows only a failure or the plain state and the table's own timestamp.
- **S1-C11** Given Save, then it writes the table as `$n=v` lines sorted by number; given Load of that file, a `$$` pasted from a controller, or a file with blank lines and `;` comments, then the rows that differ from the controller are marked changed and nothing is written until Write; the golden is `tests/fixtures/machine_settings_grbl.txt`, the real `$$` of the Ortur of `0174`.
- **S1-C12** Given a setting the machine profile already holds (rapid, acceleration, laser mode, max power, bed size: `0174` criterion 6, `0131`), then Read and Write update the profile's field through the same fill rule as "Read from machine", and the profile has no second copy of the value.
- **S1-C13** Given a member of the connector, then the Settings tab is read-only (no Write, Load or revert; the Program group of slice 3 is read-only too), and a `WriteSettings` sent anyway gets `Error { OwnerRequired }` with no state change and no request waiting for an owner; given an owner, the write runs at once.
- **S1-C14** Given a `WriteSettings` the connector accepted, then `admin.log` has one line per row with client, number, old value and new value; a refused one writes no such line.
- **S1-C15** Given `curvyoctl settings get [--machine <m>] [<key>...]`, then it prints the table in the `$$` shape so the output can be saved and loaded by the panel (golden), restricted to the keys named.
- **S1-C16** Given `curvyoctl settings set <key>=<value>...` as an owner, then it sends the same `WriteSettings` as the panel with the same rules (states, `OwnerRequired`, log) and prints a result per key; every setting the panel can write, `curvyoctl` can write (a table test over all writable keys).
- **S1-C17** Given `curvyoctl settings export -f <file>` and `settings import -f <file>`, then export writes the file the panel's Save writes and import marks and writes the file's differing rows through the same path as Write, byte for byte equal to the panel's (recording controller).
- **S1-C18** Given `curvyoctl settings diff -f <file>`, then it prints only the rows that differ between the controller and the file, old and new, and writes nothing.
- **S1-C19** Given the tests, then core covers request and message by state and by role, `-io` covers the bytes against the virtual GRBL, the wasm session covers the panel's enabling, `curvyoctl` has one test per verb, no test sleeps on wall time, and `format_version` is unchanged (the pane is session state; settings live in the controller).

### Slice 1b: Setup assistant, first version (Set up tab)

- **S1b-C1** Given the Set up tab, then it asks, one screen each, Kind (laser or mill, with the mill's class description), Rigidity (mill only), Drive per axis (X with "same for Y", Z separately on a mill), Kinematics (gantry, CoreXY, moving bed with the bed's axis, I do not know), Limit switches (yes, no, I do not know) and, only when no Read exists, Travel and Spindle range; every question is skippable, "I do not know" is always an answer, Back works, and answers show as chips that can be changed.
- **S1b-C2** Given the answers, then the proposed rows come from one pure core function with a golden table per class, and the same answers always give the same rows.
- **S1b-C3** Given "I do not know" on every question, or every question skipped, then the function returns the lowest class of the chosen kind with a valid row set; given every question skipped the Settings table is unchanged (S1b-C14).
- **S1b-C4** Given any answers, then no proposed value exceeds its cap (property test over all classes and answer combinations), and each proposed value is the class's start value (S1).
- **S1b-C5** Given a controller value or a typed value above the cap, then the assistant leaves it, shows it as "your value", and never proposes, steps to or writes a value above the cap (S2).
- **S1b-C6** Given a proposal higher than the value the controller has, then it is shown as a changed row and marked, never applied by the assistant (S3).
- **S1b-C7** Given any answers, then no row is ever proposed for steps per mm (`$100` to `$102`), travel (`$130` to `$132`) without a Read or typed numbers, the direction mask, laser mode, max power, or homing switched on (S4); homing rows appear only on the answer "yes" to limit switches, and then only the homing feed, seek and pull-off (`$24`, `$25`, `$27`); `$21` and `$22` are never proposed (ADR s0nm).
- **S1b-C8** Given CoreXY, then X and Y get the same value; given a moving bed, then the bed's axis gets the lower acceleration; given a controller family that cannot do CoreXY natively, then the assistant says so in words and the choice stays the maker's.
- **S1b-C9** Given the class table, then it is one data file in the repository (never fetched at run time, path set by the architect), every row cites its reason, every row has start, typical and cap with start at most 50 % of typical and typical at most cap (a test over the whole file), and a malformed file fails the build, not the app. The numbers below are a **(Proposal)**, cautious, and reviewed with the customer before this slice is built:

  | Class (kind, drive, rigidity) | Max rate `$110`-`$112` start / typical / cap, mm/min | Acceleration `$120`-`$122` start / typical / cap, mm/s2 |
  |---|---|---|
  | Laser, belt gantry (X, Y) | 3000 / 6000 / 12000 | 250 / 500 / 1000 |
  | Laser, moving bed (bed axis) | 2000 / 4000 / 8000 | 100 / 250 / 500 |
  | Laser, lead screw | 2000 / 4000 / 8000 | 150 / 300 / 600 |
  | Mill X, Y, light (belt or lead screw) | 500 / 1000 / 2000 | 20 / 40 / 80 |
  | Mill X, Y, medium (lead screw) | 750 / 1500 / 3000 | 30 / 60 / 120 |
  | Mill X, Y, rigid (ball screw, rack and pinion) | 1500 / 3000 / 6000 | 50 / 100 / 200 |
  | Mill Z, light or medium (lead screw) | 250 / 500 / 1000 | 10 / 20 / 40 |
  | Mill Z, rigid (ball screw) | 500 / 1000 / 2000 | 20 / 40 / 80 |

  Junction deviation `$11` (where the controller has it): 0.005 / 0.01 / 0.02 mm. "I do not know" takes the lowest class of the kind (laser: moving bed; mill: light). A drive "belt" on a mill counts as light whatever the rigidity answer.
- **S1b-C10** Given the summary, then it lists each proposed row with old and new value, Show in Settings switches to the Settings tab with exactly those rows marked changed, and Write is the Write of S1-C6.
- **S1b-C11** Given a locked row (slice 2), then the assistant's proposal skips it and says "locked, not changed".
- **S1b-C12** Given the whole assistant on the virtual GRBL, then it sends no byte to the controller until Write (recording controller), and never moves the machine in this slice.
- **S1b-C13** Given the assistant's answers (kind, rigidity class, drive per axis, kinematics), then they are stored in the machine profile record (laser and CNC record, a record format bump each; record-only, no project feature, ADR s0nm), round-trip through save and open, an older profile opens unchanged, and `format_version` is unchanged.
- **S1b-C14** Given a member, then the Set up tab is absent; a write from it is `Error { OwnerRequired }` as in S1-C13.
- **S1b-C15** Given the demo on the simulator ("light mill, belt X and Y, ball screw Z, gantry"), then the start values of S1b-C9 appear as changed rows, Write puts them on the controller, and a new Read returns them.

### Slice 2: Locks

- **S2-C1** Given a locked key and a `WriteSettings` from the app (owner or not), then the connector answers that row `Locked` with the key name and sends nothing to the controller for it (recording controller: zero bytes for that row).
- **S2-C2** Given a Write that mixes locked and unlocked rows, then exactly the unlocked rows are sent, the locked rows keep their dot and lock symbol, and the status line says "n rows locked, not written".
- **S2-C3** Given a member, then `WriteSettings`, a lock call and a test-run level each get `Error { OwnerRequired }` and no message waits for an owner; Pause, Stop, Start, Resume, Home, Frame and job send behave as today (Frage 4n3k A).
- **S2-C4** Given `curvyoctl settings lock <key>...` as an owner from any computer, then the connector holds the lock for that machine; given `curvyoctl settings locks`, then it lists each lock with who set it and when and "n of m locked"; both calls are logged in `admin.log` with client, key and time.
- **S2-C5** Given `curvyoctl settings lock --all`, then every row of the controller's table is locked and stored as per-value rows (no group record); a row a later Read adds starts unlocked, and `locks` says "n of m locked".
- **S2-C6** Given `curvyoctl settings unlock <key>...` or `unlock --all` from a peer that is neither loopback nor the host's own address (a test peer address injected), then the connector answers `Error { UnlockLocalOnly }` naming the host and the lock stays.
- **S2-C7** Given `unlock` or `unlock --all` from loopback or the host's own address by a client that identifies as `curvyoctl` (client kind in `Hello.software`), then the lock is lifted and logged in `admin.log`.
- **S2-C8** Given `lock` or `unlock` from the app client (kind `App` in `Hello.software`), from a local address or not, then it gets `Error { LockedAtConnector }` and nothing changes; the app has no lock or unlock control and says "Lifted only at the connector's host".
- **S2-C9** Given a `[locks]` section in `connector.toml` (config `format` raised by one), then it is picked up at the next start or `curvyoctl apply-config`, shown in the app, and an older connector refuses a file it does not understand (as `0161` criterion 104).
- **S2-C10** Given a connector restart, then locks survive; given a reset of one machine (`0177`), then only that machine's locks go.
- **S2-C11** Given the Settings tab, then a locked row shows a lock symbol with a readable value; the lock glyph's accessible name and tooltip say who locked it and when ("Locked at the connector by <owner> on <date>", or "Locked in connector.toml"); the group headings count "n locked"; one state line reads "n locked at the connector <name> · curvyoctl settings unlock" ("Everything locked at …" when all are; owner and date join it when one owner set every lock); Write counts unlocked changed rows only; and Load marks locked rows "locked, not changed".
- **S2-C12** Given any writer of the connector (Settings Write, the assistant, `curvyoctl settings set`, `import`, and later a test run or calibration), then the same lock check applies; no path writes a locked key (one test over all writers).
- **S2-C13** Given the docs, then they state that a lock is a rule of the connector and not a safety device (a console on the controller, a USB cable to the board and an owner token with `curvyoctl` bypass it, and a tunnel on the host looks like loopback), and no UI text says "secure".

### Slice 3: Program lines (header and footer) of the machine profile

Out of scope of slice 3 (removed criteria, ids not reused): Decimal digits, Arc accuracy and a separate Start-up line (old S3-C5; architect departure 5, ADR hg07). The writers keep their fixed rules per dialect; a later story if the customer asks.

- **S3-C1** Given Header lines and Footer lines in the Program group of the machine profile, then the output writes them exactly as typed, header lines after the dialect's own start-up lines and before the first move, footer lines after the last move, one per row, with a golden file per dialect.
- **S3-C2** Given a line that is not printable ASCII, is longer than the dialect's line length, names an unknown `{name}` or holds a modal change (`G20`, `G91`, `G18`, `G19`, `G93`), then the field shows a warning line and the line is still written as typed (never refused in the editor).
- **S3-C3** Given the same profile, then Send to machine and Export job file write the same lines (one writer).
- **S3-C4** Given no lines, then the output is byte-identical to today's goldens in every dialect.
- **S3-C6** Given a variable from the family's closed list (laser `{s_max}`; CNC `{tool}` and `{rpm}` of the first run; ADR hg07), then it is replaced in a header or footer line; any other text, an unknown `{name}` included, is written unchanged and there is no template language.
- **S3-C7** Given the machine profile, then the lines are new project content stored in the profile record and its page copy as features with a level (`laser.program_lines` and `cnc.program_lines`, readonly; ADR dqvc, `docs/guides/format-features.md`), round-trip through save and open, an older project opens unchanged, and `format_version` is unchanged.
- **S3-C8** Given a member, then the whole pane is read-only including the Program group (Frage qytx B, customer 2026-12-13: "a member can never change anything on the machine"); the fields are profile data, so no connector write is involved, the Program group is not part of Write or of the Load/Save file, and it is never locked.

## Out of scope (whole epic)

- Anything for a controller that is not GRBL or grblHAL before slice 10; export-only controllers stay export only (`t049` Frage dgrk A). A Ruida laser (not scheduled, Frage 8dpk).
- Firmware flashing, board-level configuration (stepper drivers' current, pins), bootloader, WiFi settings of the controller (that is the controller's own tool).
- The camera's own calibration (`0120`, its own concept); automatic live correction while a job runs (slice 14 rules).
- Calibrating a controller's closed-loop drives (servo tuning, PID); firmware flashing.
- Accounts, cloud sync of settings or the machine database, telemetry, an online machine store.
- Controlling a machine without the connector; G-code sender features of a general program (console, macros, a G-code editor).
- A hardware stop button promise: the guaranteed stops are the machine's own emergency stop and the on-screen Stop; a jog device never replaces them.
- Tool library, feeds and speeds, materials (`0161` slice 5): unchanged.
- Automatic XY detours of cutting moves around fixtures; a clamp placement helper; probing a rotated stock and aligning the job to it; scanning a surface into a height map by probing.

## Questions (all answered 2026-12-13, qytx included; none open)

Every Frage below carries the customer's answer. What is still only a Proposal, not asked, with its default: the class table's numbers (reviewed at Ready), the +25 % level step, the Go to details beyond Frage ettp, own points living in the machine profile, `curvyoctl points` for controller rows only, the loopback-plus-client-kind check for local access.

Frage [8dpk] (SETUP-CONTROLLER-FIRST): Which controllers get read and write of settings first?
- A: the GRBL family only (GRBL, GRBL M3, grblHAL, GRBL-STM): one `$` table, one virtual controller to test against; no hardware for the others.
- B: A, then Smoothie and Duet / RRF as slice 10 (each its own protocol and simulator).
- C: A, then a Ruida laser (LightBurn's screenshot), as its own epic.
Recommendation A. Default if unanswered: A. Does not block slice 1.
Answered by the customer 2026-12-13: the GRBL family first, then LinuxCNC, then Smoothie and Duet (A, then a reordered B; no Ruida). Slice 10 split into 10a to 10c.

Frage [yyy0] (SETUP-WRITE): Do you accept that Curvyo now **writes** the controller's settings (Frage 546 said "never write")?
- A: yes, a row at a time through Write, owner-only for a member's request, logged, never automatic.
- B: only through `curvyoctl`, not through the panel (the panel stays read-only).
- C: no, the panel reads and shows only; you change them elsewhere.
Recommendation A (the customer's request of 2026-12-13 is explicit; the rules above bound it). Default if unanswered: A. Changes accepted behaviour (Frage 546).
Answered by the customer 2026-12-13: A, **amended:** only an owner writes; a member cannot write and no member request waits for an owner (replaces "owner-only for a member's request" in A; slice 2).

Frage [72wk] (SETUP-PROGRAM-LINES): Header and footer G-code, and the tool-change switches (Frage 56dm said no): what now?
- A: free text lines, one list per machine profile, in the profile's own dialect, shown and flagged but never refused (permit over refuse).
- B: a fixed set of choices only (spindle start, a dwell, safe Z move), no free text.
- C: as before: no editable header or footer.
Recommendation A (bCNC's header and footer are what the customer showed; free text with a warning is the sensible result). Default if unanswered: A. Changes accepted behaviour (Frage 56dm).
Answered by the customer 2026-12-13: A.

Frage [qdaf] (SETUP-LOCK-MODEL): What does a lock apply to?
- A: per value (one key), owners lift it; a "lock all of this group" button locks every row of the group at once but is stored as the rows.
- B: per group only (Cut, Engraving, Rotary, ...).
- C: per role: a value is "owner only" (members cannot write it, owners can).
Recommendation A. Default if unanswered: A. Does not block slice 1; blocks slice 2.
Answered by the customer 2026-12-13: A, but his real wish is to lock the **whole** setup; A therefore offers "Lock everything" (and per group) as one action, stored as the per-value rows (slice 2). Reworked the same day: the lock is set and lifted only with `curvyoctl` or at the connector, "Lock everything" is a `curvyoctl` action (slice 2); "owners lift it" in A reads "an owner lifts it with `curvyoctl`".

Frage [qytx] (SETUP-PROGRAM-MEMBER): May a member of the connector edit the Program group (header and footer lines in his own machine profile)?
- A: yes. The lines are in his own profile and only shape the jobs he sends; locks do not apply.
- B: no. The pane is read-only for a member, the Program group too.
- C: yes, but the connector refuses a job from a member whose header or footer differs from the owner's.
Answered by the customer 2026-12-13, in his own word "a member can never change anything on the machine": **B**. The whole pane is read-only for a member, the Program group included (slice 3, S3-C8, `ux-notes.md` section 5). The Program group is profile data, not part of Write or of the Load/Save file, and never locked (D9).

Frage [cdqt] (may a member set a lock?): answered by the customer 2026-12-13: moot, a member can change nothing on the mill (slice 2).

Frage [4v2s] (SETUP-LOCK-WHERE): Where can a lock be set and lifted?
- A: only at the connector: with `curvyoctl` (as an owner, from any computer that holds an owner token) or in `connector.toml` on the host; the app only shows locks and where to lift them.
- B: as A, but **lifting needs local access to the connector's host**: `curvyoctl` run on the host (the connector checks that the peer address is the host's loopback; a remote owner's `curvyoctl` may set a lock but not lift one), or an edit of `connector.toml`. A local-only path is new: `0128` has one network API with tokens, no local-only call (the architect: loopback peer check or a local socket).
- C: the app may **set** a lock (never lift it); lifting as A.
Recommendation A, which is what you described. Under A a remote owner with `curvyoctl` can lift a lock; B closes that at the cost of a trip to the machine's host. Default if unanswered: A. Blocks slice 2 only.
Answered by the customer 2026-12-13: **B**: a lock is set at the connector (`curvyoctl` as an owner from any computer, or `connector.toml`), **lifting needs local access to the connector's host**; the app neither sets nor lifts. Slice 2 rewritten (loopback peer plus `curvyoctl` client kind, `UnlockLocalOnly`).

Frage [4n3k] (SETUP-MEMBER-SCOPE): Does "a member can change nothing on the mill" also cover what members can do today?
- A: no: only settings, setup, test runs and locks are owner-only; a member keeps sending jobs, Pause and Stop, and Start, Resume, Home and Frame waiting for an owner (and no jog, as today).
- B: also these: a member could send a job but nothing else (Start, Home, Frame go to an owner; Pause and Stop stay for everyone).
- C: a member sees status only, sends nothing.
Recommendation A (B and C remove accepted behaviour of `0128` and `0118`). Default if unanswered: A. Does not block slice 1 or 2.
Answered by the customer 2026-12-13: **A**: only settings, setup, test runs and locks are owner-only; members keep what exists today.

Frage [ettp] (SETUP-GOTO-Z): On a mill, how far does *Go to point* go in Z?
- A: raise Z to the Change height, move XY there, stop; **Lower Z** is a second press, only for a point that has a Z; a point without Z never lowers.
- B: raise, move XY, and lower to the point's Z in the same press.
- C: never lower Z by Go to; Z is only raised, you jog it down.
Recommendation A (a press that plunges a tool is the risky one). Default if unanswered: A. Does not block slice 4c's laser, controller-position or work-zero rows.
Answered by the customer 2026-12-13: A.

Frage [7z3y] (SETUP-MACHINE-DB): Where does the machine database come from?
- A: curated data written by us from vendors' public manuals, shipped as repository files under a permissive licence; each entry cites its manual.
- B: A plus an import of a community list under a compatible licence (candidates to check: the licence of LightBurn's `.lbdev` device library and Fusion 360's machine library do **not** allow this; open-source lists such as bCNC's or the "grbl-ports" tables must be checked case by case).
- C: no database; the assistant only.
Recommendation A (no data leaves the machine, licence clean, and the list grows by pull request). Default if unanswered: A. Does not block slices 1 to 7.
Answered by the customer 2026-12-13: A. LightBurn's and Fusion's files are never touched. The database is made freely available (slice 8; the licence is Frage nzc7).

Frage [v22x] (SETUP-INPUT-FIRST): Where does a jog device attach first?
- A: the desktop app through the Gamepad API and keyboard (slice 5), no connector work.
- B: the connector through an input hook (slice 6) first, because the machine has no screen beside it.
- C: both at once.
Recommendation A (cheapest and testable without a Raspberry Pi; the safety rule is the same). Default if unanswered: A.
Answered by the customer 2026-12-13: A first, then B. The connector side must be testable without a Raspberry Pi, for example with QEMU (slice 6).

Frage [rva5] (SETUP-JOG-ARM): Is "armed" the right safety model for keyboard, gamepad and hook jog?
- A: yes: off until armed per session, any loss of focus, device or connection disarms; the machine's own emergency stop stays the only hard stop.
- B: always on when the pad has focus (no arm step), as LightBurn's keyboard jog.
- C: armed and additionally time-limited (disarms after 10 minutes idle).
Recommendation C (a forgotten gamepad cannot move a machine; costs one extra press). Default if unanswered: A. Changes accepted behaviour (`0118` criterion 11 and Out of scope).
Answered by the customer 2026-12-13: A plus C: armed per session; loss of focus, device or connection disarms; and disarm after 10 minutes idle (slices 5 and 6).

Frage [vpxk] (SETUP-TOOLCHANGE-FIRST): Which tool-change scenario first, and which controller for ATC?
- A: the scenarios in the order of slice 7 (A manual, B touch plate at a position, C tool length sensor, D plate on the workpiece) on GRBL and grblHAL; ATC (slice 9) on grblHAL first.
- B: tool length sensor first (C), because your mill has one.
- C: start with ATC on grblHAL, then the manual scenarios.
Recommendation B if you have a sensor on the mill now, else A. Default if unanswered: A. Also asks: **which machine** do you build against (the virtual GRBL is the test, the real mill the demo)?
Answered by the customer 2026-12-13: A. He has a CNC mill, but it is far away, cold and without network, so hardware checks are rare: **everything must be demonstrable on a simulator** (GRBL, LinuxCNC, Smoothie, Duet; `curvyo/machine-simulations`, being built in another session).

Frage [p712] (UX candidate: where does the assistant start?): answered by the customer 2026-12-13: as a tab of the machine pane ("Set up", next to "Jog" and "Settings"), in addition to the full settings.

Frage [r89n] (SETUP-TEST-RUN): Do you accept the **Test run** and the assistant's safety rule?
- A: as in slices 1b and 4b: guessed values start at most 50 % of the class's typical value and never exceed the class cap unless you type a higher value yourself in Settings; a test run moves a fixed pattern inside the travel with spindle (laser) off, writes each level only on your press, steps up +25 % until you say stay or the cap is reached, and you check by eye and ear that the head returns to your mark.
- B: values and caps as in A, but **no test run**: the assistant only proposes start values and you fine-tune by hand.
- C: A, but the assistant never writes a test level: you apply each level yourself in Settings and then press Run.
Recommendation A. Default if unanswered: A.
Answered by the customer 2026-12-13: **A**: the test run as written, each level written on the maker's press.

Frage [py0y] (SETUP-CLOSED-LOOP): What does "closed-loop feedback" mean for Curvyo? (Nothing in the repo defines it; one line, before anything is built, CLAUDE.md §3.)
- A: **Measure and correct, run by the maker:** a measurement (typed, probe or camera) is compared with what was commanded, and Curvyo proposes the correction as a changed row or offset (axis scale of slice 11, power scale of slice 12, work zero of slice 16) that the maker confirms and writes; nothing changes during a job.
- B: **Live adjustment during a job:** a sensor or the camera changes feed, power or position while the job runs (a different safety class; needs its own ADR and a machine that supports it).
- C: **Show only:** the controller's own closed-loop state (servo or stepper alarm, following error, encoder) is read and shown in the settings pane and the status; Curvyo corrects nothing.
Recommendation A. Default if unanswered: A (slice 14 is then just the confirm-and-write loop on top of slices 11, 12, 13 and 16). Blocks slice 14 only.
Answered by the customer 2026-12-13: **A**: measure and correct, confirmed by the maker.

Frage [nzc7] (SETUP-DB-LICENCE): Under which licence is the freely available machine database published?
- A: **CC0 1.0** (public domain dedication; entries are facts from public manuals; anyone may reuse them without conditions).
- B: **CC BY 4.0** (reuse needs naming Curvyo).
- C: **ODbL 1.0** (database licence; derived databases must stay open).
Recommendation A (facts, no attribution burden for a small data list, no clash with the app's licence). Default if unanswered: A. The repository `curvyo/machine-database` exists since 2026-12-13 (public, empty); its `LICENSE` (CC0) and first entries arrive with slice 8.
Answered by the customer 2026-12-13: **A**: CC0 1.0. Publishing may now be planned.

## What the simulator must provide

For `curvyo/machine-simulations` (another session; the lead files these as issues there). Each line is one requirement a test can check; "(verify)" marks a firmware fact that must be read from the firmware's own documentation before the simulator copies it. All simulators: a transport the connector already uses (pty or TCP for GRBL family; the controller's own network interface for the others), reset between tests, no wall-clock dependence (an injectable clock).

**General (all slices)**
- SIM-G1: starts from a scripted scenario file (settings, work area, tool table, sensor and probe positions) and ends with a state dump the test reads.
- SIM-G2: a fault script (JSON/TOML) fires faults at a given line, time or position: dropped connection, delayed or garbled reply, `error:<n>` for a given line, alarm, a stuck buffer.
- SIM-G3: motion is simulated with acceleration and travel limits so a test reads the actual position and the time a move takes.

**Slices 1 to 3 (settings): GRBL / grblHAL**
- SIM-S1: `$$` prints every setting in GRBL's own shape, in number order; `$n=v` answers `ok`, or `error:3` for an unknown number or invalid value.
- SIM-S2: settings persist across a simulated reconnect and a reset, and survive until a scenario reset.
- SIM-S3: `$` writes in Run, Hold, Jog or Alarm answer the firmware's error (`error:8` Idle needed; verify per state).
- SIM-S4: `$I`, `$G`, `$#` answer with the firmware's text, with tool number and tool length offset on the grblHAL simulator (verify).
- SIM-S5: `$10` (status report mask) changes what `?` reports; `$1`, `$30`, `$31`, `$32` change observable behaviour (idle delay, spindle range, laser mode).

**Slice 4b (test run; new 2026-12-13)**
- SIM-M1: a machine model per scenario (per-axis maximum rate, maximum acceleration, a "lost steps" margin); a move whose rate or acceleration (the settings in force) exceeds the model's limit loses steps: the actual position drifts from the commanded one by a scripted amount.
- SIM-M2: the state dump reports commanded and actual position per axis and a `lost_steps` event with axis, time and size, so a test script can answer the Return check "No" exactly when the model stalls.
- SIM-M3: a loud/rough indicator (an event, not sound) when a level is within 10 % of the limit, so a test can script "Stay here" before the stall.
- SIM-M4: a scenario can mirror an axis (direction inverted, or a moving bed), so the direction check finds a wrong `$3`.

**Slices 4 to 6 (jog)**
- SIM-J1: `$J=` is accepted only in Idle or Jog, shows state `Jog`, is clamped by soft limits with the firmware's error (`error:15`).
- SIM-J2: jog cancel (`0x85`) stops a jog with deceleration and returns to Idle; a held jog stops when the connector's keep-alive stops (test: no cancel needed within the configured time).
- SIM-J3: feed hold, resume and reset (`!`, `~`, `0x18`) behave as the firmware, with the status state after each.
- SIM-P1 (slice 4c; `$#` is in SIM-S4, the setting words are new here): `G28.1`, `G30.1`, `G10 L20 P<n>` (and `L2`), `G92`, `G92.1` set the values `$#` prints, `G54` to `G59` change the active system that `$G` reports, and `G53 G0` moves in machine coordinates; persistence as the firmware (EEPROM for `G54`..`G59`, `G28`, `G30`; `G92` volatile, verify).
- SIM-P2: with homing enabled (`$22=1`) and not homed, motion words answer the firmware's alarm or error; with `$22=0` they run, so both branches of the Go to rule are testable.

**Slices 7 to 9 (tool change)**
- SIM-T1: status reports (`?`) carry state, `MPos`, `WPos` or `WCO`, `FS:`, `Pn:`, and the accessory field `A:` (spindle CW/CCW, coolant) as the firmware does, so a test can see "spindle off" reported (verify which firmware sends `A:`).
- SIM-T2: `M6` and `M0` hold the program with the firmware's state, resume with `~` (or the firmware's way), and during the hold jog, zero and Home work.
- SIM-T3: a configurable probe input: `G38.2` stops at a scripted contact (a tool length sensor at X, Y, Z; a touch plate with thickness; a workpiece surface and edges), sets `Pn:P` while in contact, answers `[PRB:x,y,z:1]`, and with no contact within travel raises the firmware's alarm.
- SIM-T4: grblHAL tool change with a magazine of N pockets: `T<n> M6` runs the changer sequence (safe Z, tool back, pick, move to the sensor, probe, update tool length offset) as visible, loggable moves; the tool-change mode setting selects manual, ATC or sensor (verify the number); a scripted failure at each step.
- SIM-T5: a scripted fixture keep-out in the machine; a move into it is reported as a "crash" event in the state dump (used by slice 15).

**Slices 11, 12, 16 (calibration, power, probing)**
- SIM-C1: a configurable true steps per mm per axis different from the setting (`$100`..`$102`), so a commanded 100 mm moves a different actual length; the dump gives the actual length (slice 11).
- SIM-C2: laser mode with a scripted S-to-watt curve (non-linear) and a "power meter" reading per S in the dump (slice 12).
- SIM-C3: a scripted workpiece (edges and a top at known positions) for slice 16's cycles, plus repeatability noise of a given size.

**Alarms and safety (all)**
- SIM-A1: hard limit and soft limit alarms (1, 2), `$X` unlock, `$H` homing with the homing settings and `$22`, door state `Door`, the probe-alarm cases (4, 5), and a scripted e-stop that stops motion and reports as the firmware does.

**LinuxCNC, Smoothie, Duet (slice 10)**
- SIM-L1: LinuxCNC: a network control interface (verify: `linuxcncrsh`) with enable, home, MDI (`T1 M6`, `G38.2`), position, state and spindle queries, a loadable INI with `[AXIS_n]` and `[TRAJ]` values that can be read and rewritten, and a tool change through the controller's own macro.
- SIM-L2: Smoothie: `config-get` and `config-set` of a config file's keys, `M119` endstop state, `G38.2` probing, serial or network.
- SIM-L3: Duet / RRF: `M503` and `config.g`, object model query `M409`, `M208` axis limits, `G38.2` probing, tool change through `tpre`/`tpost`/`tfree` macro files.
- SIM-L4: each of the three answers the status facts of the fact table ("What Curvyo can know") with the same names, or states in its README which it cannot report.

## ADRs the architect will need

Names only; `needs-customer` marked (CLAUDE.md §3):

- `machine-settings-protocol`: `ReadSettings` / `WriteSettings` and the lock error as additive messages, the order of the messages, the owner-only rule (a member gets `OwnerRequired`, nothing waits), the audit; **needs-customer** (writes controller settings, changes Frage 546; Fragen yyy0, qdaf).
- `connector-value-locks` (the customer decided Frage 4v2s B, so no needs-customer flag; the local-access check is new connector surface the architect designs): where locks live (`connector.toml` `[locks]`, config format, per machine `0177`), the `Locked` and `LockedAtConnector` answers, client kind in `Authenticated`, `UnlockLocalOnly`, the loopback peer plus client-kind check for `unlock` (or a local socket).
- `settings-pane-kind`: the Machine settings side pane as a pane kind of the page/font/3D preview family; no customer decision.
- `jog-input-arming`: arm state, cancel on loss, per-device storage, the amended motion rule; **needs-customer** (Frage rva5; safety).
- `connector-input-hooks`: whether gy9m covers an input direction or needs a sibling; **needs-customer** (code with the connector's rights, a second hook direction) unless gy9m is read as covering it.
- `machine-program-lines`: header and footer, decimal digits and where they live in the profile record and project; **needs-customer** only if Frage 72wk is not A; a format feature with a level (ADR dqvc), no `format_version` bump.
- `tool-change-description`: the machine's description (scenario, positions, route, sensor), its new project content and feature level, the writer words per dialect; format feature (dqvc); **needs-customer** for the scenario meanings (CLAUDE.md §3: one-line meaning of a new operation before it is built).
- `machine-database`: data format, folder, validation, licence of entries, loading at build time; **needs-customer** (Frage 7z3y: data and licence).
- `tool-change-guide-state`: the guide's rows as a pure state machine and the "reported or confirmed" rule in core; no customer decision.
- `setup-assistant-model`: answers to class to start/typical/cap values as a pure core function and a data table, the profile's new fields (format feature, dqvc), the test run as a state machine, a level written as an ordinary Write with restore; the safety rule and the test run are decided (Frage r89n A), no needs-customer flag.
- `jog-points`: the three row kinds, own points as `0140`'s profile list, the Go to move rule (`G53 G0`, safe Z first), the laser's `G10`/`G92` writes (amends `0118` Out of scope); **needs-customer** (Frage ettp; the amended Out of scope).
- `atc-sequence-view`: route model, collision check against fixtures, the plan view pane; **needs-customer** if the view reads a controller's macro; one controller first.
- `linuxcnc-live-controller` (and later Smoothie, Duet): a new controller kind, its connection, INI/config as a settings source; **needs-customer** (a new remote-control surface).
- `machine-calibration`: the pure calibration functions, the Mark job, the power-curve record and where it is stored; a format feature (dqvc) if stored in the project.
- `workholding-keepout`: fixture height, the keep-out check and Raise over fixtures; format feature (dqvc).
- `workpiece-probing`: the probe cycle state machine, 3D probe cycles, how results become work offsets; **needs-customer** for the cycle meanings.
- `machine-database-publication`: the repository, the pinned release, licence; **needs-customer** (Frage nzc7).
- `simulator-integration`: how tests and the demo start the simulators of `curvyo/machine-simulations` (a pinned release or a git tag, like `vectrace`), nightly step with QEMU.

## UX notes needed (ux-engineer, before Ready)

**Screen spikes come first:** static mock screens by the ux-engineer before slice 1 is Ready (settings pane with lock and Lock everything, jog group, the guide's rows, the Tool change view, the Calibrate and Probe flows), shown to the customer with the questions. Then: Machine pane layout at 800 x 600 and in Full view with its **three tabs (Set up, Jog, Settings; decided by the customer 2026-12-13)**; Settings with **all groups always open**, scrolling, and a group index; the lock and changed-row marks; the Set up tab's question screens (chips, "I do not know", Back, summary of changed rows) and the test run's level screen (Faster, Stay here, Too fast, Return check, Restore); the Jog tab and Machine controls as one component; the Devices row and Arm toggle; the guide's row states (Automatic, You, Waiting, Confirmed) as design-system rows; the Tool change view. No hint labels, no success toast, inline delete confirm for deleting a machine, a database entry or a lock.

## Links

Requirements: R-MFG-016, R-MFG-017, R-MFG-CNC-013, R-MFG-CNC-014 (new, Proposal); R-MFG-LASER-003, R-MFG-011, R-MFG-CNC-006, R-MFG-CNC-011, R-MFG-014, R-MFG-007, R-MFG-015. Builds on: `0102-laser-fixtures`, `0112-test-grid-and-materials`, `0121-print-and-cut` (camera, `0120` has no spec), the simulators in https://github.com/curvyo/machine-simulations, `0118-machine-control`, `0128-connector-api-and-ctl`, `0161-cnc-output`, `0174-laser-job-quality`, `t049-cnc-controllers`, `qg91-machine-heads`, `0177-connector-multi-machine`, `aavx-cnc-3d-preview-panel`, `5mrn-cnc-stock-on-canvas`, ADR 0071, ADR gy9m. PR: none yet.
