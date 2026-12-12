# Machine maintenance: the connector remembers what each machine needs and the Machines tab turns red when it is due

Status: Slice 1 Done (PR #666); Slices 2 and 3 Done (PR #675) (2026-12-12; criteria 18 to 38; Frage v1yq answered A; Frage ph9z answered by the customer 2026-12-10 (every machine has a connector); Frage 1dyh (embroidery counting) runs on its default B; architect notes `adrs.md` and UX notes `ux-notes.md` exist for the Days unit, the history and the family sections and get the unit strip, Cut metres and Spindle hours from the architect and the ux-engineer before the build; every open Frage has a safe default; built in one PR with the other two specs)
Priority: Should
Origin: Customer, 2026-12-09 (translated): "Different machines need different maintenance. E.g. my laser cutter needs its lens cleaned every 10 cutting hours. It would be cool if the connector remembers this and reports it in the UI. I imagine it is visible in the Machines tab and the tab is then marked red." Everything marked **(Proposal)** is the product owner's and vetoable at the demo.

## User value

As a maker who runs a machine for hours I want to give it maintenance tasks (name, interval) once, see them count down as the machine works, and see at a glance in the Machines tab when one is due, so that the lens is cleaned before a cut goes bad and I do not keep a notebook.

**One-line meaning (Proposal, to confirm):** a *maintenance task* belongs to one machine and has a name and an interval (hours of work, or days); the machine's connector counts the work it sees (a task belongs to the connector, which is the physical machine; machine profiles that share one connector share its tasks and count once in the badge); a task is *due* when the count reaches the interval and stays due until the maker marks it done. A task never blocks a job.

Naming (Proposal): the UI says "Maintenance". The connector's existing "maintenance mode" (`curvyo-connector-io/src/maintenance.rs`, ADR 0071: the setup window) is a different thing; code and protocol say "service task" to avoid the clash.

## What exists today (verified 2026-12-09)

- A machine is a profile in the machine list (`0026`, `0171`), edited in `frontend/src/components/workbench/MachinesTab.tsx` and `MachineBody.tsx`; every family has rows there (`0159` criterion 20). Profiles hold no maintenance data.
- The connector (`0064`, `0127`, `0128`, `0173`) is the one program that sees the jobs it streams. It keeps a state directory and appends one line per job outcome to `jobs.log` (`curvyo-connector-io/src/job_log.rs`: completed, stopped, failed, alarm), "never leaving the connector". It has owners and members (`0128`) and several clients may be paired to one connector. It holds no counters and no task list.
- Jobs exported as a file and run from another program or an SD card never touch the connector.
- The laser job has a time estimate and per-segment lengths (`curvyo-laser-core/src/job_timeline.rs`), but nothing records laser-on time.
- No spec covers maintenance, service or counters (searched `specs/`, `docs/requirements.md`).

## What other tools do

LightBurn, xTool Creative Space and Glowforge show no maintenance reminders. Prusa and Bambu printers count print hours and show a service hint on the printer. Our edge: the maker defines tasks per machine in plain words, the counter sits with the machine, and every client sees the same state.

## Design

- **Task:** name (max 60 characters), interval (a number plus a unit), counter, last done (date and counter value). Several tasks per machine.
- **Unit (customer, Frage v1yq A):** *Job hours* = time a job was running on the machine, pause excluded, the same for every family. His reason: laser-on time hardly matters, the lens gets dirty because the head travels through smoke. Also *Days* (slice 2). Later, only if asked: *Spindle hours* (CNC), *Stitches* (embroidery), *Cut metres* (plotter). Laser-on hours are dropped.
- **Tasks are free (customer):** every machine takes any number of tasks the maker adds himself (name, interval); Curvyo only ships prepared tasks to pick from (see Starter tasks). Shipping certain machines together with their tasks is a possible later slice, undecided (Out of scope).
- **Who counts:** the connector, from the jobs it runs: when a job ends (completed, stopped, failed, alarm) it adds the run time of that job. It counts what ran, not what was planned. A connector that was off counts nothing.
- **Where it persists (Proposal):** task list and counters live in the connector's state directory, next to `jobs.log`, because the connector is the one witness and several clients can be paired. Every paired client reads the same state; owners edit tasks (`0128`), any paired client may mark a task done. The task list goes only to paired clients, like the job list; through the relay (ADR 0070) it rides the same end-to-end encrypted channel as jobs, so it never leaves the connector except to its paired clients. No account, no telemetry. **Reset** of the connector wipes the state directory, so tasks and counters are gone with it (a reset connector is a new machine); the Reset confirm text says so. Frage dn40.
- **Jobs run elsewhere:** not seen; the counter line says "since <date>" (the date the count began) and the maker can correct a task by **Mark done** at any time. Every machine has a connector (customer, Frage ph9z, 2026-12-10: "Without a connector one cannot use a machine at all. Even a network machine goes through the connector."), so there is no machine without a place to keep tasks. *Days* tasks (slice 2) live on connector machines too; the connector's wall clock judges them (a Raspberry Pi without a real-time clock is wrong until NTP sets the time; the service guide says so).
- **Due and overdue:** a task is *due* at counter >= interval. *Overdue* is the same state with the overshoot shown ("12.4 of 10 h"). No third state before due (no amber) (Proposal; Frage 12nj).
- **The red mark:** the Machines tab gets a red badge with the **number of due tasks**; the number is the shape and text, red is the colour; the tab's accessible name says "Machines, 2 maintenance tasks due". In the machine's own row: a red pill "Due" and the text "Lens: 12.4 of 10 h". Nothing red when no task is due. If the connector is not reachable the app shows the last known state, marked "Last seen <date>" (kept on this device, not in the project file); with no known state it says "Not reachable"; Mark done is hidden while unreachable. Only jobs of the job kind count: Frame, Jog, Home and Go to point do not. A connector that predates maintenance shows "Update the connector to keep maintenance tasks". Details: `ux-notes.md`, `adrs.md`.
- **Never blocking:** Send, Start and Frame ignore maintenance state. No notice at send time.
- **Starter tasks (Proposal, Frage 78a8):** none are preloaded; **Add task** offers a pick of suggestions per family, plus "Custom". Laser: Clean lens (10 h), Clean mirrors (50 h), Check belts and rails (100 h), Clean the fan and exhaust (50 h). CNC: Lubricate rails (50 h), Check collet and spindle (100 h), Vacuum the machine (10 h). Embroidery: Oil the hook (8 h), Clean the bobbin case (8 h). Plotter: Clean the blade holder (20 h), Replace the blade (50 h). The numbers are the product owner's guesses, shown as editable defaults, never as manufacturer data.
**Customer, 2026-12-09: prepared tasks exist as a pick and own tasks can be added freely per machine (slice 1, criterion 15).**
- **Mark done:** resets the counter to 0 and writes a log line (date, counter at reset). The task keeps its last 10 entries (Proposal, Frage ckqt).

## Slices

- **Slice 1: job-hour tasks on a laser connector** (criteria 1 to 17): add own tasks, pick prepared ones, edit, delete; the connector counts job hours; due state; red badge and row text; Mark done. Try: fake connector, run a short job with a 1-minute task.
- **Slice 2: Days and history** (Ready; criteria 18 to 27): the unit Days on a connector machine, judged by the connector's clock, and the last-10 log of Mark done (Frage ckqt B). Try: the fake connector with a passed-in clock, a 1-day task, and ten Mark done presses.
- **Slice 3: other families** (Ready; criteria 28 to 38): CNC spindle hours, plotter cut metres, the Maintenance section on CNC, plotter and embroidery machines; embroidery stitches wait for a way to run embroidery through the connector (Frage 1dyh, default B: embroidery gets Days only). (The typed-hours idea for machines without a connector is dropped: Frage ph9z, 2026-12-10.) Try: the virtual GRBL with a CNC job and a 1-minute Spindle hours task; a fake HPGL plotter job of a 100 mm square against a 0.4 m task.

## Acceptance criteria

Prefix `MM`.

### Slice 1

1. Given a maker's laser machine (not built in) with a paired connector in the Machines tab, then its row has a **Maintenance** section with **Add task**; given the browser build, then the section shows "Needs the desktop app" (the words of `ConnectorGroup.tsx`, which shows them when the app is not the desktop app) and no Add task; given a connector that predates maintenance, then the section shows "Update the connector to keep maintenance tasks" and no Add task.
2. Given Add task and "Custom", then a new row appears with a name field (empty, focused) and an interval field in hours (a prepared pick fills both and focuses Interval); a task is saved when both are valid (name 1 to 60 characters, interval 0.1 to 100000 h) and refused with the field marked otherwise (no dialog); a new task that is not valid stays a draft, is never written and leaves when its row closes.
3. Given a saved task, then it shows "<counter> of <interval> h" with the counter at 0.0 h and no red anywhere.
4. Given a task and a job that ran 6 minutes and completed on this connector, then the counter reads 0.1 h after the job (rounded to 0.1 h, stored in seconds).
5. Given a job that was stopped after 3 minutes, failed or ended in an alarm, then those 3 minutes are counted; given a job rejected before it started, then nothing is counted.
6. Given a paused job, then the paused time is not counted.
7. Given the counter reaches the interval, then the task row shows the red pill "Due" and "<counter> of <interval> h", and the Machines tab shows a red badge with the number 1; given two machines with one due task each, then the badge shows 2.
8. Given a due task, then the badge, the pill and the text are distinguishable without colour (number, word "Due"); the tab's accessible name states the count.
9. Given Mark done on a due task, then the counter is 0.0 h, the pill and the badge disappear, and no confirmation notice appears.
10. Given the connector restarts, then counters and tasks are unchanged (state directory); given a second client paired to the same connector, then it shows the same counters.
11. Given a member client, then it sees the tasks and may Mark done, but Add, edit and delete are not offered; given an owner, all are offered (`0128`).
12. Given delete on a task, then the row shows the inline delete confirm of the design system (trash, row turns soft red, press again); no dialog.
13. Given a due task, then Send to machine, Start and Frame work exactly as without it and show no maintenance text.
14. Given the connector is unreachable when the app opens, then the last known due state is shown with "Last seen <date>" ("Not reachable" when never read), Mark done is hidden, kept on this device; no maintenance data is written to the `.curvyo` project file.
15. Given Add task, then it offers the prepared tasks of the machine's family as a pick (Laser: Clean lens 10 h, Clean mirrors 50 h, Check belts and rails 100 h, Clean the fan and exhaust 50 h) and "Custom"; picking one fills name and interval as editable values, "Custom" leaves them empty; given a machine, then any number of own tasks can be added and all stay editable; given a new machine, then it has no tasks until one is added.

16. Given Reset of the connector, then its tasks and counters are gone and the Reset confirm text says so.
17. Given Frame, Jog, Home or Go to point, then the counters do not change.

### Slice 2: Days and the history of Mark done

18. Given Add task on a laser machine, then the new task row has a **Unit** choice strip with **Job hours** (the default, as slice 1) and **Days**; the unit is chosen when the task is added and is not changed later (delete the task and add another) **(Proposal)**; a prepared task is always in Job hours; a task of slice 1 reads as Job hours.
19. Given a task in Days, then its interval is a whole number of days, 1 to 3,650, with the unit "d" inside the field, invalid values are marked with the chip "Interval is 1 to 3,650 days." and refused as in criterion 2; its counter line reads "3 of 30 d · since 9 Dec".
20. Given a Days task, then its counter is the number of whole 24-hour periods between the day it was added (or last marked done) and now, read from the connector's wall clock; it keeps counting while the connector is off or no job runs; it never shows below 0 when the clock steps back; the task is due at counter >= interval and shows the same pill, number and badge as an hours task ("31 of 30 d" in red).
21. Given Mark done on a Days task, then the counter is 0 d with "since <today>", the pill and badge go as in criterion 9, and no notice appears; given a change of its interval, then the counter is kept and the due state is judged at once.
22. Given a task of any unit and Mark done, then the task keeps an entry (date, the counter at the reset, the unit) and the **last 10 entries** are kept, newest first; given an eleventh Mark done, then the oldest entry is dropped; given Mark done on a counter that is already 0, then nothing changes and no entry is written (Frage ckqt B).
23. Given a task with at least one entry, then its block shows a folded **History** row (a chevron and the word "History", 12 px muted) that unfolds read-only lines "9 Dec · 12.4 of 10 h" (the counter at the reset and the interval at that time) or "9 Dec · 31 of 30 d"; a task with no entry shows no row; a member sees and unfolds it too; it adds no field, no Tab stop except the chevron and no notice.
24. Given a task saved by slice 1 with a last done, then it shows that one entry as its history after the update; given a connector state file of the format before, then it opens unchanged (golden `service.json` of format 1 and its upgrade), and the file is written in the next format; a connector of the build before reads the new file as damaged (it keeps `service.json.damaged` and starts without tasks), which is why the guide says "update the apps and the connector together" **(Proposal; the architect decides whether to write the new format only when a Days task or an entry exists)**.
25. Given a task is deleted, then its history goes with it; given the connector is Reset, then tasks, counters and history are gone (criterion 16).
26. Given the connector's clock is wrong (a Raspberry Pi without a real-time clock before the network time arrives), then Days tasks are wrong until the time is set; the service guide says so in one sentence; the counter logic takes the time as an argument and tests use a passed-in clock, never the wall clock (`CLAUDE.md` §5).
27. Given the protocol, then `ServiceTasks` entries carry the unit and the history additively on protocol 1 and each has a golden; given an app of slice 1 and a connector of slice 2, then the app must not show a Days task as hours **(Proposal: the architect picks the safe rule, for example a client that has not asked for units gets the unit text with the counter or no Days task; the PR states it)**.

### Slice 3: other families (units Spindle hours and Cut metres; embroidery per Frage 1dyh)

28. Given a maker's machine of the CNC, plotter or embroidery family with a paired connector, then its row has the **Maintenance** section with the same rules as criteria 1 to 17 (browser build, older connector, owner and member rights, unreachable connector, inline delete, Reset); the section was hidden for these families until now; built-in rows still show none.
29. Given Add task, then the Unit strip offers the units of the machine's family: laser **Job hours, Days**; CNC **Job hours, Spindle hours, Days**; plotter **Job hours, Cut metres, Days**; embroidery per Frage 1dyh (default: **Days**); the interval and the counter line use the unit's word: "3.2 of 10 h", "12.4 of 100 m", "3 of 30 d".
30. Given Add task on a CNC machine, then the prepared tasks are Lubricate rails (50 h), Check collet and spindle (100 h, **Spindle hours**) and Vacuum the machine (10 h), and on a plotter Clean the blade holder (20 h) and Replace the blade (50 h) (both Job hours, the unit being editable before the task is added); "Custom" leaves name and interval empty; the numbers are the product owner's guesses, editable, never manufacturer data (Frage 78a8 A); a machine with a family without a prepared list offers "Custom" only.
31. Given a CNC job in which the spindle ran for 6 minutes (`M3`/`M4` active with S above 0, in the lines the controller acknowledged) and the job completed, then every Spindle hours task shows 0.1 h; a job that was stopped, failed or ended in an alarm counts the spindle time up to that point; given a paused job (a feed hold, or the hold at a tool change), then the paused time is not counted even though the spindle may still turn **(Proposal, as Frage v1yq A)**; given a CNC job in which the spindle never turned, then nothing is counted.
32. Given Frame, Jog, Home, Go to point or a probe, then Spindle hours and Cut metres do not change (as criterion 17); Job hours on a CNC or plotter machine count as for the laser (criteria 4 to 6).
33. Given a plotter job sent as HPGL, GPGL or CutcutGo that cuts or draws a 100 x 100 mm square (400 mm with the blade or pen down) and completes, then every Cut metres task shows 0.4 m (within 0.1 % or 1 mm, whichever is larger); only moves made with the blade or pen down count (travel moves do not), curves count their path length, and a job that stops or fails counts the moves the device had acknowledged; the controller's buffer may run ahead of the knife, so a stopped job can over-count by at most the lines in its buffer, which the service guide states.
34. Given the dialect of the plotter job, then the length is read from what the connector streams (`PD` runs in the dialect's plotter units for HPGL, the pen-down moves for GPGL, the moves below the safe height for CutcutGo); a dialect it cannot read counts nothing and the task row says "This job type is not measured" **(Proposal)**; goldens: one job per dialect with its known length.
35. Given a Cut metres task, then its interval is 1 to 1,000,000 m with the unit "m" inside (invalid marked with the chip "Interval is 1 to 1,000,000 m."), the counter is stored in whole millimetres and shown rounded to 0.1 m, it is due at counter >= interval and shows the same pill, badge and text as the other units ("101.2 of 100 m"); a Spindle hours task has the range and the display of Job hours.
36. Given Mark done on a task of any unit, then the history of slice 2 keeps its entry with that unit's word; given two machines of different families on two connectors, each with a due task, then the badge shows 2.
37. Given the unit word, then it is part of the stored task and the wire message additively (as criterion 27); given a task whose unit the app does not know (a newer connector), then the app shows its name and "Update the app" and offers Mark done and delete only **(Proposal)**.
38. Given the pure counter logic, then Spindle hours, Cut metres and Days are fed by `RunClock`-style inputs passed in (spindle-on seconds, metres, now) and the existing 500-line rule for `message.rs` holds (new payload types in `service/wire.rs`).

## Tests

- Counter logic (add run time at job end, due at the interval, mark done) as a pure struct driven by a passed-in duration and clock, with unit tests for criteria 4 to 7 and 9; no wall-clock timing (`CLAUDE.md` §5).
- Connector integration test with the fake controller (`fake_controller.rs`): a job that stops, fails, pauses (criteria 4 to 6, 10); owner/member rights (11).
- Frontend tests for the badge count, the pill, the accessible name and the inline delete (7, 8, 12); an acceptance test that the project file carries no maintenance data (14).
- Slice 2: counter logic with a passed-in clock for Days (20, 21, 26), history trimming at 10 and the no-entry-at-zero case (22), the upgrade of a format 1 `service.json` with its golden (24), message goldens (27); frontend: unit strip, History row, member view (18, 19, 23).
- Slice 3: the same pure counter driven by spindle-on seconds and millimetres (31, 33, 35); connector integration tests on the fake controller / virtual GRBL: a CNC job with a known spindle-on time including a pause and a tool-change hold (31), one plotter job per dialect with a known length and a stopped job (33, 34), Frame and Jog count nothing (32); frontend: units per family, prepared lists, section on every family (28 to 30, 36, 37). Timing uses a passed-in duration, never wall time.

## Out of scope

- Reminders outside the app (mail, push, calendar), telemetry, anything leaving the machine.
- Blocking or warning at send time; automatic cost or spare-part tracking; manufacturer service data.
- Counting jobs exported and run elsewhere. (Machines without a connector do not exist: Frage ph9z, 2026-12-10.)
- Later, undecided: shipping certain machines together with their maintenance tasks; laser-on hours as a unit.
- A universal maintenance abstraction for all families before slice 3 shows the second family; slice 3 adds units, not a second kind of task.
- Slices 2 and 3: counting laser-on time; stitches for embroidery until embroidery jobs can run through the connector (Frage 1dyh); changing a task's unit after it is added; a task shared between connectors; counting spindle time of jobs run elsewhere; notifications; blade or spindle wear models.

## What changes accepted behaviour

Nothing existing changes: a connector without tasks behaves as today. Slices 2 and 3: tasks gain a unit and a history (additive on protocol 1; `service.json` moves to its next format, so a connector of the build before reads it as damaged, kept as `.damaged`, the apps and the connector are updated together), and the Maintenance section appears on CNC, plotter and embroidery machines where it was hidden. The connector API and state directory gain task records (architect: new messages and `service.json` in the state directory, a dated amendment of ADR 0071, no new crate, no format change).

## Fragen

**Frage v1yq (MAINT-COUNT): what counts as working hours?** Answered by the customer 2026-12-09: A.
A: time a job was running (pause excluded), same for every family. B: laser-on time computed from the streamed G-code (moves with power above 0), per family units later. C: the task picks (Job hours or Laser-on hours). Recommendation: C, built as A in slice 1 and B in slice 2. Default: A for slice 1.

**Frage dn40 (MAINT-STORE): where do tasks and counters live?**
A: in the connector's state directory (one witness for all clients). B: in the machine profile in the library (synced, but only the app that sent a job would count). C: tasks in the profile, counters in the connector. Recommendation: A. Default: A.

**Frage ph9z (MAINT-NOCONN): machines without a connector?** Answered by the customer 2026-12-10: "Without a connector one cannot use a machine at all. Even a network machine goes through the connector." So every machine has a connector and the case does not exist; the former options (no tasks, typed hours in the synced profile, estimated hours on export) are void and nothing is built for them. The remaining states are a connector that is not reachable (criterion 14), one that predates maintenance (criterion 1) and the browser build's "Needs the desktop app" (`frontend/src/components/workbench/ConnectorGroup.tsx` line 67, shown when the app is not the desktop app; kept because the code has it).

**Frage 78a8 (MAINT-STARTERS): starter tasks?**
A: none preloaded, a pick of suggestions under Add task. B: preloaded but off. C: preloaded and on for a new machine. Recommendation: A. Default: A.

**Frage ckqt (MAINT-LOG): what does Mark done keep?**
A: last done date only. B: the last 10 entries (date, counter at reset). C: unlimited log. Recommendation: B. Default: B.

**Frage 12nj (MAINT-RED): when is the tab red?**
A: red badge with the count from due; plus an amber hint from 90 % of the interval. B: red badge with the count from due only. C: red dot without a count. Recommendation: B. Default: B.

**Frage 1dyh (MAINT-EMB): embroidery stitches, when no embroidery job goes through the connector?** Embroidery machines read DST from a USB stick today and `0160` has no send, so the connector never sees a stitch; a Stitches counter would stay at 0 and look broken. A: the embroidery row gets the Maintenance section with Days only; Stitches (and the prepared embroidery tasks, Oil the hook 8 h and Clean the bobbin case 8 h) come with a send for embroidery. B (same as A, plus the section tells the maker so): under Add task, a line "Counts days only: embroidery jobs do not pass the connector." C: the app counts the stitches of a DST at Export and tells the connector (a second witness, contradicts Frage dn40 A and counts what was exported, not what ran). Recommendation: B. Default: B.

## Links

Requirements: R-MFG-013 (new), R-MFG-011
Depends on: `0064`, `0127`, `0128`, `0171` (machine list), `0159` criterion 20
UX notes: `ux-notes.md`; architect: `adrs.md`
Related: `0174` (reads controller settings), `0118`
PR: -
