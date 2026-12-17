# Machine follows the controller: travel, work area, rates and the machine's tools, read from the machine and taken over on a press

Status: Draft (2026-12-17; customer decisions Frage 0bj4 B and Frage wzq1 A applied; written from the specs, not from the code; slices 1 to 3 do not depend on `specs/bkdk-canonical-machine-interface`, slice 4 builds on its slice 1b)
Priority: Should
Origin: Customer, 2026-12-17, after trying the connector against his machine simulator (translated): "We have to add the machines for our document type somehow, I have to pick one, and the library is not in there yet; it feels as if I cannot pick all the machines the database has. And the areas may not match at all: I changed X max travel and Z max travel to 300 mm in the settings I send through the connector to the mill, and I do not know what my work area is here; I think I set a 40 x 40 cm CNC mill as document type. That does not fit yet. Can we get this in sync and neat? Best would be to read it out of the machine, and when we change it in the settings our machine changes as well." Decisions of the same day: **Frage 0bj4 (MACHINE-SYNC) B** and **Frage wzq1 (TOOLS-HOME) A**, recorded under "Decided". Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Requirements: extends R-MFG-016 (machine settings), R-MFG-011 (connector), R-MFG-LASER-003 (work area); the database part is R-MFG-CNC-014 as specified in `specs/1n95-open-machine-connector`. No new requirement id (Proposal; the lead adds one if the customer wants it listed).

## User value

As a maker whose machine has its own settings I want Curvyo to read what the controller knows (how far each axis travels, how fast it may go) when I connect, to show me at once where my machine in Curvyo differs, and to take the machine's values over with one press, so that the work area on my page is the machine I really have, without typing numbers twice and without a program changing my documents behind my back.

**What other tools do.** LightBurn asks for the bed size in its device wizard and does not follow the controller afterwards; LaserGRBL, bCNC and Universal G-code Sender show the controller's `$` table next to their own screens and leave the two to the maker. Fusion 360 and VCarve keep a machine definition and a tool library on the computer, and a tool table at the machine (LinuxCNC `tool.tbl`, grblHAL tool tables) is a separate file. **We do better (Proposal):** Curvyo says where its picture of the machine differs from the controller's, names each value, and changes nothing until the maker presses one button; the machine's tool table lives with the machine, so two computers see the same tools.

## Decided (customer, 2026-12-17)

**Frage 0bj4 (MACHINE-SYNC): B.** Nothing changes by itself. When Curvyo connects to a machine it reads the controller's values on its own, and the operator sees at once where Curvyo's machine differs, with one button to take the values over. The same after every write of settings. The button's name "Take from machine" is a Proposal.

**Frage wzq1 (TOOLS-HOME): A.** The connector holds the machine's tool table (tool, number, pocket, length, cutting values); the app reads and edits it there and keeps a copy for work without a connection. The same cutter used on two machines stands in two tables.

**Earlier, `specs/bkdk-canonical-machine-interface` Frage 3drq C:** the connector owns the machine config of a connected machine; the app keeps its profile for machines without a connector. This story fits that (see "How this fits `bkdk`").

## Three sources, in a clear order (Proposal; not contradicted by the customer)

| Source | What it knows | Where it lives | Wins when |
|---|---|---|---|
| **The controller** | travel (`$130` to `$132`), maximum rates (`$110` to `$112`), accelerations (`$120` to `$122`), spindle or laser `S` maximum (`$30`), laser mode (`$32`), homing | the machine; read through the connector | connected: it is the truth about the machine; Curvyo shows it and offers it, never imposes it |
| **The profile** | kind of machine, name, origin corner, safe and change heights, spindle range and spin-up, what the maker typed on purpose (a smaller work area) | the machine profile of Curvyo (`0026`) | always for what only Curvyo knows; for controller values only until the maker presses Take from machine |
| **The machine database** | a ready-made machine's kind, work area, travel, limits, each with its source | `curvyo/machine-database` (`1n95`, ADR 5wxg) | only to fill a **new** machine before one is connected; never over a value the controller reported |

**Travel is not always work area (Proposal).** Clamps, a vice or an offset laser head can make the usable area smaller than the travel. So the **work area follows the travel unless the operator made it smaller on purpose**: a work area equal to the last travel taken over is "following"; a work area smaller than the travel, typed by the operator in the profile (`0098` criterion 15), is "own" and is never offered again as a difference. A work area **larger** than the controller's travel is a difference. Curvyo remembers the travel it last took over in the profile (new record field, below), because without that memory "smaller on purpose" and "out of date" look the same.

**A smaller area may leave objects outside.** Taking over a smaller work area never moves, deletes or blocks anything in an open document. Objects that now lie outside are shown by the check that exists (`0029` criterion 4b, `0161` criterion 10: the output group names them); that check may block Export or Send as it does today, which is the maker's cue to move them, not a new block of this story.

## One-line meanings (to confirm by the customer before they are built)

- **Machine differences:** a list, shown while connected, of every value the controller reported that differs from the machine in Curvyo, each with its name, Curvyo's number and the machine's number; empty and invisible when nothing differs.
- **Take from machine:** one press that copies the controller's differing values into the machine's profile (and so into the page's work area), as one undo step on the page, and writes nothing to the controller.
- **The machine's tool table (slice 4):** the list of tools that belong to this machine, each with its number, magazine pocket, length and cutting values, kept at the connector so every computer that connects to the machine sees the same list.

## Slices (each one tryable end to end; smallest first; Proposal)

1. **At connect: read, show the differences, Take from machine** for travel (so work area and Z travel) and rates (maximum rates, accelerations, `S` maximum, laser mode) on GRBL and grblHAL. Demo: connect to the virtual GRBL whose `$130` to `$132` differ from the profile, see the differences, press Take from machine, see the page's work area change in one undo step, press Undo.
2. **The same after a write of settings.** Demo: in the Settings tab change `$130` to 300, Write, and the differences show X 300 against Curvyo's 400; Take from machine; the rows are gone.
3. **Pick a machine from the database.** Demo: in the Machines tab and when adding a CNC or laser page, every database entry is listed (those that cannot be picked yet say why), pick one, the page has its work area; connect, the differences name only what the real controller reports otherwise.
4. **The machine's tool table in the connector.** Demo: two Curvyo installs on one connector see and edit the same tools; one work without the connection from the copy. **Builds after `bkdk` slice 1b.**

Slices 1 to 3 touch the profile and the Machine pane only and need no new message beyond reading the settings (`0174` criterion 26). Slice 2 is small on purpose: it is slice 1's trigger moved to the end of a write, which the customer named.

## Slice 1: At connect, read and show the differences

**What changes in the demo (Proposal).** While a machine is connected and its settings were read, **the machine's own block** (where `0131` shows "Machine reports 400 x 850 mm" today) and the **Machine pane's Settings tab** show one row per difference: the value's name ("X travel", "Z travel", "X max rate", "Max power S", ...), Curvyo's number and the machine's number, and one symbol button **Take from machine** that takes all rows at once. No row, no button when nothing differs. No toast after a read, none after Take from machine. The exact place and look are the ux-engineer's; the need is that the maker sees it without pressing anything after connecting, that it is not a panel section that pops up and down, and that it carries no hint text. This replaces `0131`'s line **Use machine size**, which becomes the work-area row of this list.

**What is compared (GRBL and grblHAL; Proposal).** Only values the profile holds today; a value the controller did not answer is not compared, never guessed (as `0174` criterion 6):

| Controller | Profile field | Note |
|---|---|---|
| `$130`, `$131` | travel X, Y; the page's work area when it follows the travel | not for a work area made smaller on purpose |
| `$132` | Z travel (CNC profile) | a laser has no Z travel; the row is absent |
| `$110` to `$112` | maximum rate (`0174` rapid) | per axis as the profile holds it |
| `$120` to `$122` | acceleration | |
| `$30` | maximum power `S` (laser) and spindle maximum (CNC) | |
| `$32` | laser mode | a laser only |

Homing (`$21`, `$22`) is in the customer's list of what the controller knows; **no profile field for it is known** (see "Not verified"), so slice 1 compares it only if one exists and otherwise leaves it in the Settings tab where it is.

**Criteria (draft; numbers fixed at Ready).**

1. Given a paired connector whose controller answers the settings, when the app connects and no job is running, then it reads the settings on its own once, sends nothing to the controller but the read, and nothing in the profile, the page or the project changes (recording controller: only the read; document unchanged).
2. Given the read and a profile whose travel, work area, rates, accelerations or `S` maximum differ from the controller's by more than 0.01 mm (or 0.01 for a rate, acceleration or power), then one difference row per value is shown with Curvyo's number and the machine's number, and **Take from machine** is offered; given nothing differs, then neither row nor button is shown.
3. Given a work area that equals the profile's last taken-over travel (following) and a controller travel that changed, then the work-area row is shown with the new travel; given a work area smaller than the travel that the maker typed in the profile (own), then no work-area row is shown for it, and a travel row is shown if the travel itself differs; given a work area larger than the controller's travel, then the work-area row is shown.
4. Given the press of Take from machine, then the profile's differing fields take the controller's numbers, the page's work area follows as `0131` criterion 2 says (the page resizes about the origin corner, one undo step, the library profile of a user profile takes the numbers, the built-in profile changes only the page's copy), the travel taken is remembered in the profile, the rows go away, and no byte is sent to the controller. Given Undo, then the page is as before.
5. Given objects of the open document outside a work area that became smaller, then nothing is moved, deleted or blocked by Take from machine, and the existing work-area check names them in the output group.
6. Given a controller value outside 1 to 10,000 mm for a travel or not a finite number, then no row is shown for it (as `0131` criterion 3); given a value the controller did not answer, then no row is shown for it.
7. Given a connector that is running a job or paused, then no read happens (`3q0n` S4c-C2 rule) and the last differences, if any, are not shown as current; given the job ends, then the read happens once.
8. Given a member of the connector, then the differences and Take from machine are available (they change the member's own profile and write nothing to the machine); given the browser build, then they are absent (as `0131` criterion 5).
9. Given a second paired app, then each shows its own differences against its own profile, and Take from machine in one changes only that app's profile.
10. Given a reconnect to the same machine after the maker edited the profile by hand, then the differences return (no memory of a refusal; `0131` criterion 4).
11. Given `0131`'s tests, then they pass with the row in its new place; the pure comparison (profile, remembered travel, controller values, tolerance) is one function in a `*-core` crate with a table test; no wall-clock sleeps; the browser build check; the project `format_version` is unchanged (a work area is stored already; the new record field is record-only, like `3q0n` S1b-C13).

## Slice 2: The same after every write of settings

**Meaning.** The Settings tab's Write already re-reads the table afterwards (`3q0n` S1-C6). This slice makes that re-read feed the same differences, and ends the profile changing by itself at that point.

**Criteria (draft).**

12. Given a Write of `$130=300` that the controller accepted and the re-read, then the difference row "X travel: Curvyo 400, machine 300" is shown and the profile and the page are unchanged until Take from machine is pressed.
13. Given a Write of a value that equals the profile's, then no row appears; given the Write of several rows, then every differing value has its row and one press takes them all.
14. Given a write by another client (`curvyoctl settings set`, a second install), then the app notices it at its next read (connect, or the Read button), not before; the connector pushing a change on its own is **Later**.
15. Given Load of a settings file and its Write (`3q0n` S1-C11), then the same holds: the written values show as differences, nothing in the profile changes by itself.
16. Given a locked row (`3q0n` slice 2) that was skipped by Write, then it does not appear as a difference caused by the write (the controller's value did not change).

## Slice 3: Pick a machine from the database

**What the customer saw.** The list he picks his machine from does not hold everything the database has. **Proposal:** the database picker already specified in `specs/1n95-open-machine-connector` slice A (criteria 3, 4, 8) and slice F is **the** picker; this story adds only where it is reachable and what the pick does to the page, and does not specify a second one. If `1n95` slice A is not built when this slice is taken, this slice builds that picker with its criteria as written there, so there is one picker either way.

**Criteria (draft; reuse `1n95` slice A criteria 3, 4 and 8 unchanged).**

17. Given the Machines tab and the machine pick when a laser or CNC page is added, then every entry of the app's machine database release is listed: a pickable entry as a machine, an entry of a controller kind the app does not know yet as "not supported yet", a placeholder as "known, not yet described" and not pickable (`1n95` criterion 3); no entry is left out without a visible reason.
18. Given a pick, then a user machine is created with the entry's kind, work area, travel and limits, the page has that work area (one undo step), no byte is sent to any machine, and the entry's vendor-recommended settings appear as changed rows in the Settings tab that only Write sends (`1n95` criterion 4).
19. Given a machine picked from the database and later connected, then the three-source order holds: the controller's values are shown as differences when they differ from the entry's values, and the entry never overwrites a value the controller reported.
20. Given a database entry's value, then it is never a safety limit (ADR 5wxg); the connector's own limits are not changed by a pick.

## Slice 4: The machine's tool table in the connector

**How it works (Proposal, from Frage wzq1 A).** Each machine at a connector has one **tool table**: rows of tool number, magazine pocket (empty when the machine has none), tool length (measured or typed), and the cutting values the machine uses for that tool (feed, plunge, spindle speed, step-down; the fields of the library tool's default row, `0161` criterion 63). The app reads the table when it connects, edits it there (owner), and keeps a copy for work without a connection (read-only offline, with the cause in words, as `bkdk` does for the machine config). The same cutter used on two machines stands in two tables; the library's tool (`0161` slice 5) is the maker's design of the tool and stays in `tools/`.

**How it fits `bkdk`, in plain words (Proposal).** `bkdk` slice 1b makes the connector the home of the **machine config** (dialect, tool-change strategy, changer description with pockets, outputs, program lines) with the messages `GetMachineConfig`, `SetMachineConfig`, `MachineConfig`, a `base` hash and `ConfigChanged`, stored in the connector's state directory. The tool table uses **the same mechanism and the same store location**, as a **second record next to the machine config** (`tool-table.json` beside `machine-config.json`, same owner-writes and member-reads rule, same push on change, same `base` check, `curvyoctl` prints and applies it). It is a second record and not a part of the config because tools change on every job while the config changes rarely, and two owners editing different things must not collide on one `base`. **The order:** this story's slices 1 to 3 come first or at any time (they need none of it); slice 4 comes **after** `bkdk` slice 1b, which supplies the store and the messages. The two touch each other in one place: the changer's pockets in the machine config should **name tool numbers of the tool table** and not hold a second copy of a tool's data (the pockets then say "pocket 3 holds T5"); that is a change to `bkdk`'s "Machine config" text that its owner makes when slice 4 is scheduled, and it is not edited here. If the customer wants tools before `bkdk` slice 1b, slice 4 would carry its own store and be moved onto the config's mechanism later; that costs a migration, so the Proposal is to wait.

**Criteria (draft).**

21. Given a paired connector, then the app reads the tool table once when it connects and on every push of a change; an older connector answers `UnknownType` and the app treats it as having no table (as for the machine config).
22. Given an owner, then a tool row can be added, edited and deleted (trash, row turns soft red, second press removes, no dialog) and is stored at the connector, answered and pushed to every connected client, with one `admin.log` line per change naming client, tool number and field; given a `base` that is not the stored one, then the edit is refused with `ConfigChanged` and the current table (two owners never overwrite each other unseen).
23. Given a member, then the table is read-only and a write gets `Error { OwnerRequired }` with no state change and no request waiting.
24. Given the connection is lost, then the app's copy is shown read-only with the cause "Edit while connected to <connector>", every job can still be exported from it, and nothing edited offline can be lost.
25. Given a tool number, then it is unique in the table; given a pocket, then it holds at most one tool; a doubtful value (a pocket on a machine that has no changer) is stored as typed and flagged, never refused (permit over refuse).
26. Given a library tool placed in a machine's table, then the row keeps the tool's id as a link and holds its own copy of the numbers; editing the library tool later does not change the table, and editing the table never changes the library tool.
27. Given a job on a machine that has a tool table, then the **tool number** of a tool that is in the table is that table's number, in the file, the Toolpath view and the panel; a tool that is not in the table keeps the per-job number of `0161` criterion 72. (Changes `0161` criterion 72's "not stored on the tool"; see "Accepted criteria this story changes".)
28. Given the tests, then the table type and its rules are in the crate that holds the machine config, the messages have goldens like the machine config's, the connector's store survives a restart, `curvyoctl` has a test per verb (print, apply from a file), and no test sleeps on wall time.

## Accepted criteria this story changes

(The other specs are not edited here; each amendment is made in the PR that builds the slice.)

- `specs/3q0n-machine-setup-and-jog` **S1-C12** (Read and Write update the profile's field through the "Read from machine" fill rule, so the profile has no second copy): changed. Read and Write no longer update the profile; the controller's value is shown as a difference and the profile takes it on Take from machine. "No second copy" is kept in this form: the profile holds the number the maker accepted, and the difference shows the moment the two part.
- `specs/0131-controller-bed-size` **criteria 1, 2 and 4**: the line "Machine reports ... **Use machine size**" becomes the work-area row of the differences list and its button becomes Take from machine, which also takes the other values; its behaviour (one undo step, built-in profile copy only, library profile taken, no refusal memory) stays. Its Out of scope "origin corner and limits from the controller" stays out; maximum rates, accelerations, `S` maximum and Z travel are now in.
- `specs/0174-laser-job-quality` **criterion 6 and the "Read from machine" button** (a read fills the profile): same change as S1-C12 for the profile fill; criterion 26's `ReadSettings` message is unchanged and is what this story uses.
- `specs/3q0n-machine-setup-and-jog` **S1-C9 and S4c-C2** ("opening the pane, reconnecting ... nothing is written"; reads "never polled"): the settings are now also read once at connect, never while a job runs; still nothing is written.
- `specs/0161-cnc-output` **criterion 72** (tool numbers are per job; a fixed number per tool is out of scope): changed for a tool that is in a machine's table (slice 4, criterion 27); unchanged for every other tool. Criteria 61 and 65 ("no machine gating", the library tools are the maker's) stay true for the library; the machine's table is a separate list.
- `specs/bkdk-canonical-machine-interface` "Machine config" (the changer's pockets with their tools): the pockets should name tool numbers of the table (slice 4); not changed here.

Not changed: **Frage 546 A+ "never written back"** (`3q0n` slice 1 and `0174`): nothing here writes a Curvyo value to the controller; the direction is controller to Curvyo only, and writing a value to the controller stays the Settings tab's Write.

## How this fits `bkdk` (Frage 3drq C)

- **Machine config** (header and footer lines, tool-change description, outputs, dialect): the connector's, as `bkdk` says, and **not** touched by slices 1 to 3. The values this story compares are the ones `bkdk` leaves with the controller ("Reported by the controller, unchanged: work area (travel X Y Z), `S` maximum, laser mode, rapid rates and acceleration ... never config"), so `bkdk` and slices 1 to 3 do not overlap.
- **The profile** keeps what `bkdk` says it keeps (Change height, spindle range, tools, materials, own points, assistant answers). For a connected machine the profile's copy of the machine config follows the connector; the controller values of this story follow the maker's press. Two rules for two kinds of value, both visible: translation config follows the connector without asking (`bkdk`), machine geometry follows the controller only when the maker presses.
- **The tool table** is slice 4, the same store and mechanism as the config; see above.

## Out of scope / Later

- Writing a Curvyo value to the controller (stays the Settings tab's Write; Frage 546 A+).
- The connector pushing a settings change by itself so another app notices it at once (needs a new message; the next read shows it).
- Reading homing into a profile field (no field is known to exist).
- Controllers other than GRBL and grblHAL (LinuxCNC, Smoothie, Duet: `3q0n` slices 10a to 10c bring their settings; this story's comparison is by field, so they join without a new rule).
- Several machines per connector (`0177`; the machine key is a placeholder).
- Syncing the library tool's feeds from the table's cutting values or the reverse (Frage fr9x below).
- A refusal memory ("do not show this difference again").
- Moving objects of a document when the work area changes.
- The machine config of `bkdk` (header lines, tool-change description): not here.

## Customer questions

**Frage fr9x (TOOL-WINS): When a tool is in the machine's table, whose cutting values does a job use? Proposal below.**
The table holds cutting values (feed, plunge, spindle speed, step-down) and the library tool has them per material (`0161` criteria 63 and 64). A job needs one number.
- A. The job keeps using the library tool and its material row exactly as today; the table's cutting values are shown beside and used by nobody yet. Nothing in `0161` changes.
- B. For a tool that is in the page's machine's table, the table's values replace the library tool's Default row (a material row still wins when the page has a Material pick). Changes `0161` criteria 63 and 64.
- C. The table's values are only a ceiling: the job uses the library's value but never above the table's.
- Recommendation and default: **A**. It changes nothing accepted, and slice 4 is still worth building for the numbers, pockets and lengths that the table holds. B or C can follow when a real machine shows the need.

## Not verified (read from specs, not from code)

- What the app does at connect today: whether `Welcome` already carries the controller settings (`bkdk` says it does; `0131` relies on it) or the app must send `ReadSettings` at connect, and so whether "read on its own" costs a message.
- What the existing **Read from machine** button (`0174`) and `0131`'s **Use machine size** do in code, whether both exist, and whether Read or Write update the profile by themselves today as S1-C12 says. This is probably what the customer saw ("our machine changes as well" and "areas do not match"); it was not reproduced.
- Whether the profile holds a travel (X, Y, Z) at all: `0026` criterion 6 says the work area is the page's size and names no travel; `0161` criterion 2 names a Z travel for CNC. The "remembered travel" is therefore a **new profile record field** (record-only, no project `format_version` change, as `3q0n` S1b-C13); its exact shape and the record format number are the architect's.
- Whether a profile field for homing exists; none is named in `0026`, `0161` or `0174`.
- How the page's machine copy follows the profile (ADR 0039, `0098` criterion 15): which pages show "Differs from profile" after Take from machine and whether other pages keep their size as `0131` implies.
- Whether the work-area check (`0029` criterion 4b, `0161` criterion 10) names objects that lie outside after a resize as criterion 5 needs.
- The state of `1n95` slice A's picker in the app (the repository has 52 entries, 19 placeholders; the customer says the list in the app does not hold them) and whether "the library" he named is the Machines tab list or a different list.
- What the customer actually has set (profile, document type, page size): the project was not seen; "40 x 40 cm CNC mill" is his recollection.
- Whether the controller reports a tool's length (grblHAL does through `$#`/`TLO`, GRBL does not, `3q0n` section "What Curvyo can know"); on GRBL the table's length is typed or probed, not read.
- The 0177 machine key in the tool table's messages (`bkdk` treats it as a placeholder too).

## UX notes

(Filled in by the ux-engineer before Ready. The need: differences visible without a press after connecting, one button, no popping panel section, no hint text, no success notice, an inline confirm for deleting a tool row.)

## Links

Specs: `3q0n-machine-setup-and-jog` (S1-C3, S1-C6, S1-C8, S1-C9, S1-C12, S4c-C2, Frage 546 A+), `0131-controller-bed-size`, `0174-laser-job-quality` (criteria 6, 26), `0026-machine-profile`, `0098-page-kinds`, `0161-cnc-output` (criteria 2, 10, 61 to 66, 72), `1n95-open-machine-connector` (slice A, F), `bkdk-canonical-machine-interface` (Machine config, slice 1b). ADRs: 5wxg, 0039. Requirements: R-MFG-016, R-MFG-011, R-MFG-CNC-014. PR: none yet.
