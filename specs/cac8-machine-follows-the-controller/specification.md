# Machine follows the controller: travel, work area, rates and the machine's tools, read from the machine and taken over on a press

Status: In progress (slices 1 and 2: PR #735; slice 3: PR #752, pinned at `v1`; slice 4 waits for bkdk slice 1b; Frage fr9x open for slice 4, default A)
Priority: Should
Origin: Customer, 2026-12-17, after trying the connector against his machine simulator (translated): "We have to add the machines for our document type somehow, I have to pick one, and the library is not in there yet; it feels as if I cannot pick all the machines the database has. And the areas may not match at all: I changed X max travel and Z max travel to 300 mm in the settings I send through the connector to the mill, and I do not know what my work area is here; I think I set a 40 x 40 cm CNC mill as document type. That does not fit yet. Can we get this in sync and neat? Best would be to read it out of the machine, and when we change it in the settings our machine changes as well." Decisions of the same day: **Frage 0bj4 (MACHINE-SYNC) B** and **Frage wzq1 (TOOLS-HOME) A**, recorded under "Decided". Everything marked **(Proposal)** is the product owner's and vetoable at the demo.
Requirements: extends R-MFG-016 (machine settings), R-MFG-011 (connector), R-MFG-LASER-003 (work area); the database part is R-MFG-CNC-014 as specified in `specs/1n95-open-machine-connector`. No new requirement id (Proposal; the lead adds one if the customer wants it listed).

## User value

As a maker whose machine has its own settings I want Curvyo to show what the controller reports (how far each axis travels, how fast it may go) as soon as I am connected, to show me at once where my machine in Curvyo differs, and to take the machine's values over with one press, so that the work area on my page is the machine I really have, without typing numbers twice and without a program changing my documents behind my back.

**What other tools do.** LightBurn asks for the bed size in its device wizard and does not follow the controller afterwards; LaserGRBL, bCNC and Universal G-code Sender show the controller's `$` table next to their own screens and leave the two to the maker. Fusion 360 and VCarve keep a machine definition and a tool library on the computer, and a tool table at the machine (LinuxCNC `tool.tbl`, grblHAL tool tables) is a separate file. **We do better (Proposal):** Curvyo says where its picture of the machine differs from the controller's, names each value, and changes nothing until the maker presses one button; the machine's tool table lives with the machine, so two computers see the same tools.

## Decided (customer, 2026-12-17)

**Frage 0bj4 (MACHINE-SYNC): B.** Nothing changes by itself. The controller's values reach Curvyo with the connection and after every read or write of settings, and the operator sees at once where Curvyo's machine differs, with one button to take the values over. The button's name "Take from machine" is a Proposal.

**Frage wzq1 (TOOLS-HOME): A.** The connector holds the machine's tool table (tool, number, pocket, length, cutting values); the app reads and edits it there and keeps a copy for work without a connection. The same cutter used on two machines stands in two tables.

**Frage 5e5q (LASER-FILL): A (customer, 2026-12-21).** The laser's automatic profile fill on Read and Write, the Motion group's **Read from machine** and **Use machine size** (`0131`) go. Laser and mill behave alike: the block **Differs from machine** with **Take from machine**. He was shown the block and the button and answered A, which also **confirms the one-line meanings of "Machine differences" and "Take from machine"** below.

**Frage s0vx (DB-PICK): A (customer, 2026-12-22).** The meaning of "Pick a machine from the database" stands as written under Slice 3 (a Machines-tab pick changes no page; an Add page pick makes the machine and the page in one undo step). B (the pick only fills the new machine; the page follows by the update offer) and C were not chosen.

**Frage sd6m (DB-PIN): A (customer, 2026-12-22).** The app pins the release tag `v1` of `curvyo/machine-database`. He sets the tag himself once the app's loader accepts every entry of that commit; until then `PIN` names the commit of `main` the build uses, and **the PR must hold the `v1` pin**. B (pin `main`) as the final state was not chosen.

**Earlier, `specs/bkdk-canonical-machine-interface` Frage 3drq C:** the connector owns the machine config of a connected machine; the app keeps its profile for machines without a connector. This story fits that (see "How this fits `bkdk`").

## Three sources, in a clear order (Proposal; not contradicted by the customer)

| Source | What it knows | Where it lives | Wins when |
|---|---|---|---|
| **The controller** | travel (`$130` to `$132`), maximum rates (`$110` to `$112`), accelerations (`$120` to `$122`), spindle or laser `S` maximum (`$30`), laser mode (`$32`), homing | the machine; reported through the connector | connected: it is the truth about the machine; Curvyo shows it and offers it, never imposes it |
| **The profile** | kind of machine, name, origin corner, safe and change heights, spindle range and spin-up, what the maker typed on purpose (a smaller work area) | the machine profile of Curvyo (`0026`) | always for what only Curvyo knows; for controller values only until the maker presses Take from machine |
| **The machine database** | a ready-made machine's kind, work area, travel, limits, each with its source | `curvyo/machine-database` (`1n95`, ADR 5wxg) | only to fill a **new** machine before one is connected; never over a value the controller reported |

**Travel is not always work area (Proposal).** Clamps, a vice or an offset laser head can make the usable area smaller than the travel. So the **work area follows the travel unless the operator made it smaller on purpose**: a work area equal to the last travel taken over is "following"; a work area smaller than the travel, typed by the operator in the profile (`0098` criterion 15), is "own" and is never offered again as a difference. A work area **larger** than the controller's travel is a difference. Curvyo remembers the travel it last took over in the profile (new record field, below), because without that memory "smaller on purpose" and "out of date" look the same.

**A smaller area may leave objects outside.** Taking over a smaller work area never moves, deletes or blocks anything in an open document. Objects that now lie outside are shown by the check that exists (`0029` criterion 4b, `0161` criterion 10: the output group names them); that check may block Export or Send as it does today, which is the maker's cue to move them, not a new block of this story.

## One-line meanings (**Machine differences** and **Take from machine** confirmed by Frage 5e5q A, 2026-12-21; the tool table awaits slice 4)

- **Machine differences:** a list, shown while connected, of every value the controller reported that differs from the machine in Curvyo, each with its name, Curvyo's number and the machine's number; empty and invisible when nothing differs.
- **Take from machine:** one press that copies the controller's differing values into the machine's profile (and so into the page's work area), as one undo step on the page, and writes nothing to the controller.
- **The machine's tool table (slice 4):** the list of tools that belong to this machine, each with its number, magazine pocket, length and cutting values, kept at the connector so every computer that connects to the machine sees the same list.

## What the code does today (architect, 2026-12-20)

This is what the customer saw (see `adrs.md`, "What the code does today").

- The controller's values reach the app with `Welcome` when the connector identifies a GRBL controller, and again after every read, write or restart check; another client's write reaches a watching app at once. **No read is needed at connect.** Only GRBL and grblHAL send settings.
- **Read and Write already fill the profile by themselves, but only on the laser** (rates, accelerations X Y, laser mode, `S` maximum and the work area set to the travel), and the Motion group's **Read from machine** and **Use machine size** (`0131`) do the same on the laser only. **A CNC profile never follows the controller and has no size offer**: that is the customer's 40 x 40 mill.
- Neither profile has a travel X/Y or a homing field. The laser record has the work area, rates, accelerations, laser mode and maximum power; the CNC record has the work area, Z travel, rates, accelerations and spindle range.
- The Settings tab reads only on a press.

Slice 1 therefore also builds the CNC side, and **removes the laser's automatic fill together with "Read from machine" and "Use machine size"** (Frage 0bj4 B: nothing changes by itself). Without that, the new rows would sit beside a Read that silently takes.

## Slices (each one tryable end to end; smallest first; Proposal)

1. **Show the differences, Take from machine**, laser and CNC, for travel (so work area and Z travel) and rates (maximum rates, accelerations, `S` maximum, laser mode) on GRBL and grblHAL. Demo: connect to the virtual GRBL whose `$130` to `$132` differ from the profile, see the differences, press Take from machine, see the page's work area change in one undo step, press Undo.
2. **The same after a write of settings.** Demo: in the Settings tab change `$130` to 300, Write, and the differences show "Work area 400 × 400 → 300 × 400 mm" (on the first Take there is no stored travel yet, so no travel row); Take from machine; the rows are gone.
3. **Pick a machine from the database.** Demo: in the Machines tab's Add machine and in the Add page group for a laser or CNC page, every database entry is listed (those that cannot be picked yet say why); a pick in the Machines tab adds the machine and changes no page, a pick in Add page makes the machine and a page with its work area in one undo step; connect, the differences name only what the real controller reports otherwise. **Ready 2026-12-22: builds `1n95` slice A's app side itself (copy, loader, picker); the data repository exists (53 entries, 19 placeholders), the customer sets its `v1` tag once the app's loader accepts every entry of the pinned commit (Frage sd6m A): until then `PIN` names main's commit, and the PR holds the `v1` pin.**
4. **The machine's tool table in the connector.** Demo: two Curvyo installs on one connector see and edit the same tools; one works without the connection from the copy. **Waits for `bkdk` slice 1b.**

**Slices 1 and 2 are built together as one PR** (slice 2 needs no code beyond slice 1, since a write already feeds the same values) and **do not depend on `bkdk`**. They touch the profile and the Machine pane only and add no message.

## Slice 1: Show the differences

**What changes in the demo (Proposal).** While a machine is connected and the controller reported its settings, **the page's machine block** (where `0131` shows "Machine reports 400 x 850 mm" today) and the **Machine pane's Settings tab** show one row per difference: the value's name ("Work area", "Z travel", "X max rate", "Max power", ...), Curvyo's number and the machine's number, and one symbol button **Take from machine** that takes all rows at once. No row, no button when nothing differs. No toast, none after Take from machine. The maker sees it without pressing anything after connecting; it is not a panel section that pops up and down and carries no hint text. This replaces `0131`'s line **Use machine size** and the Motion group's **Read from machine** (both laser only today), which become the rows of this list for laser and CNC.

**Places.** The differences show in two places, through one component: **the page's Machine group** (Document tab of an output page) and the **Settings tab of the Machine pane**. They do **not** show in the Machines tab's machine body (folded by default; nothing replaces `MachineSizeOffer` there). Layout, states, row names and focus are in [ux-notes.md](ux-notes.md).

**The customer's case reads "Work area 400 × 400 → 300 × 400 mm".** On the first Take there is no stored travel yet (`travel_taken_mm` is empty), so the list shows the work-area row and **no** X travel row; an X travel row exists only after a first Take has stored the travel.

**Controllers that send no settings (Proposal).** Controllers other than GRBL and grblHAL (Smoothieware, Duet, LinuxCNC) send no settings today: the operator sees no differences list and no button, and no error; the Settings tab behaves as it does today.

**What is compared (GRBL and grblHAL; Proposal).** Only values the profile holds; a value the controller did not answer is not compared, never guessed (as `0174` criterion 6). A difference is a field that **Take from machine would change** (the family's own range and rounding), so no row is left after Take:

| Controller | Profile field | Note |
|---|---|---|
| `$130`, `$131` | travel X, Y; the page's work area when it follows the travel | not for a work area made smaller on purpose |
| `$132` | Z travel (CNC profile) | a laser has no Z travel; the row is absent |
| `$110` to `$112` | maximum rate (`0174` rapid) | per axis as the profile holds it |
| `$120` to `$122` | acceleration | |
| `$30` | maximum power `S` (laser) and spindle maximum (CNC) | |
| `$32` | laser mode | a laser only |

Homing (`$21`, `$22`) is in the customer's list of what the controller knows; **neither profile has a homing field**, so slice 1 leaves it in the Settings tab where it is.

**Criteria (draft; numbers fixed at Ready).**

1. Given a paired connector whose controller reported its settings (with the connection or after any read or write), when the app shows the machine, then it sends nothing to the controller (no read at connect) and nothing in the profile, the page or the project changes (recording controller: no byte; document unchanged).
2. Given the controller's travel, rates, accelerations or `S` maximum, and a profile where **Take from machine would change** a field (the family's own range and rounding; lengths differ above 0.01 mm), then one difference row per field is shown with Curvyo's number and the machine's number, and **Take from machine** is offered; given nothing would change, then neither row nor button is shown, and after Take no row is left.
3. Given a work area that equals the profile's last taken-over travel (following) and a controller travel that changed, then the work-area row is shown with the new travel (and a travel row too, once a travel was stored by an earlier Take); given a work area smaller than the travel that the maker typed in the profile (own, a travel was stored), then no work-area row is shown for it, and a travel row is shown if the travel itself differs; given a work area larger than the controller's travel, then the work-area row is shown. **Consequence, stated plainly:** given no stored travel yet (first connect after this ships) and a work area made smaller on purpose, then that area counts as following and the work-area row **offers once to grow it** to the controller's travel; the maker may leave it or press Take and type the smaller area again once, after which it is own and not offered again. **Known consequence (2026-12-21):** the travel last taken lives on the machine's record. A page of another document that still carries the old following travel counts as own after a Take elsewhere has moved the record's travel, and is then shown only as "Differs from profile", not as a work-area row.
4. Given the press of Take from machine on the page's Machine group, then the profile's differing fields take the controller's numbers, the page's work area follows as `0131` criterion 2 says (the page resizes about the origin corner, the library profile of a user profile takes the numbers, the built-in profile changes only the page's copy), the travel taken is remembered in the profile, the rows go away, no byte is sent to the controller, and it is **one undo step**; given Undo, then the page is as before. Given the press in the Settings tab, then the same holds when the active page uses the pane's machine; otherwise the profile takes the numbers in one step and the matching pages follow through the existing update offer (Frage 434 C), as an edit there does today.
5. Given objects of the open document outside a work area that became smaller, then nothing is moved, deleted or blocked by Take from machine, and the existing work-area check names them in the output group.
6. Given a controller value outside 1 to 10,000 mm for a travel or not a finite number, then no row is shown for it (as `0131` criterion 3); given a value the controller did not answer, then no row is shown for it.
7. Given a connector that is running a job or paused, then the rows show the connector's last reported values and nothing is sent; no rule about a running job applies.
8. Given a member of the connector, then the differences and Take from machine are available (they change the member's own profile and write nothing to the machine); given the browser build, then they are absent (as `0131` criterion 5).
9. Given a second paired app, then each shows its own differences against its own profile, and Take from machine in one changes only that app's profile.
10. Given a reconnect to the same machine after the maker edited the profile by hand, then the differences return (no memory of a refusal; `0131` criterion 4).
11. Given `0131`'s tests, then they pass with the row in its new place; the pure comparison (profile, remembered travel, controller values, tolerance) is one function in a `*-core` crate with a table test; no wall-clock sleeps; the browser build check; `0131`'s old laser-only code (Read from machine, Use machine size) is deleted in the same PR and the `3q0n` S1-C12 test is replaced by one that asserts no profile change; the project `format_version` is unchanged (a work area is stored already); the new record field `travel_taken_mm` is record-only, so the **profile record formats go up (laser 16, CNC 20)**, written only when set.

## Slice 2: The same after every write of settings

**Meaning.** The Settings tab's Write already re-reads the table afterwards (`3q0n` S1-C6), and the re-read reaches the app like every other report. This slice is the check that this feeds the same differences and that the profile no longer changes by itself at that point (built with slice 1).

**Criteria (draft).**

12. Given a Write of `$130=300` that the controller accepted and the re-read, on a 400 × 400 mm page with no stored travel yet (first Take), then the difference row "Work area 400 × 400 → 300 × 400 mm" is shown (no X travel row, as no travel is stored yet), and the profile and the page are unchanged until Take from machine is pressed; given a travel stored by an earlier Take, then an X travel row "400 → 300 mm" is shown as well.
13. Given a Write of a value that equals the profile's, then no row appears; given the Write of several rows, then every differing value has its row and one press takes them all.
14. Given a write by another client (`curvyoctl settings set`, a second install), then a watching app shows the difference at once, because the connector already pushes the changed values to every watching app (**already built**; this criterion is its regression test, not new work).
15. Given Load of a settings file and its Write (`3q0n` S1-C11), then the same holds: the written values show as differences, nothing in the profile changes by itself.
16. Given a locked row (`3q0n` slice 2) that was skipped by Write, then it does not appear as a difference caused by the write (the controller's value did not change).

## Slice 3: Pick a machine from the database

**What the customer saw.** The list he picks his machine from does not hold everything the database has. **Proposal:** the database picker specified in `specs/1n95-open-machine-connector` slice A (criteria 3, 4, 8) and slice F is **the** picker; this story adds where it is reachable and what the pick does to the page, and does not specify a second one.

**Proposals decided 2026-12-22 (vetoable at the demo, no new Frage).** A pick in the Machines tab does not switch the active page. Vendor rows are session-only (criterion 18). The built-in machines of `0171` and the database rows both stay in the picker (removing the built-ins would change accepted behaviour). `machine.max_speed` fills **Max feed only**; rapid rates are not set, so a picked laser reads "Max feed" and not "Entered by hand". Controller keys that `cnc-core` has but the database table leaves out (`duet`, `uccnc`, `grblm3`, `grblstm`, `generic`) are **unmapped**: an entry naming one is "not supported yet".

**Status of the parts (2026-12-22).** The data is the external repository `https://github.com/curvyo/machine-database` (CC0, 53 entries of which 19 are placeholders, no tag yet; the customer sets `v1` once the loader accepts every entry, Frage sd6m A). The app side (vendored copy, loader, picker) is **not on main**. **Slice 3 builds it**, with `1n95` slice A's criteria as written there (carried below), in the places ADR 5wxg and ADR qhxy give: copy and `PIN` in `curvyo-connector-core/machine-database/`, parser in `curvyo-connector-core/src/machine_db/`, `profile_from` in the family crates (`laser-core` and `cnc-core`, `machine_db_profile.rs`). `1n95` slice A's criteria 6 and 7 (release sync between app and connector) are **not** carried: they need the connector's side and stay in `1n95`. Slice 3 changes no wire message.

**Update 2026-12-23 (product owner):** the tag `v1` now exists on `curvyo/machine-database` and points at commit `71ac7d9`, the commit `PIN` names. Every "the customer sets `v1` once ..." and "until then `PIN` names the commit of `main`" in this file (Frage sd6m, criterion 29, slice 3 above) is therefore settled: `PIN` holds `tag = "v1"` for real and the job `machine-database-pin` can pass on it (not run here). A later release is a `PIN` bump with the same script.

**The meaning of the operation (confirmed by Frage s0vx A, customer 2026-12-22).** **Pick a machine from the database:** a list of every machine the database knows; one press on a pickable entry creates a machine of yours with that entry's kind, work area, travel and limits; in the Machines tab that is all (no page changes, the `0171` rule), and in the Add page group the new page is made with that work area, machine and page in one undo step "Add page"; it sends nothing to any machine and never changes a value a controller reported.

**Criteria (final, 2026-12-22). Numbers 17 to 20 keep their place; the carried and new criteria of slice 3 are 29 to 34 because 21 to 28 belong to slice 4 and must not move.** Carried from `1n95` slice A, named: **A-1** (repository, `PIN`, pin job; the app's half) is 29, **A-2** (entry shape, bad entry) is 30, **A-3** is 17, **A-4** is 18, **A-5** is 31, **A-8** is 32.

17. Given the Machines tab's **Add machine** (the `0171` top row) and the Add page group's machine pick (`0098`) for a laser or CNC page, then every entry of the app's machine database release is listed (53 at the pin of 2026-12-22): a pickable entry as a machine, an entry of a controller kind the app does not know yet as "not supported yet", a placeholder as "known, not yet described" and not pickable, an entry that cannot be parsed as "Cannot be read: <field>" with its reason and not pickable (`1n95` criterion 3); no entry is left out without a visible reason.
18. Given a pick in the Machines tab, then a user machine is created with the entry's kind, work area, travel and limits and **no page changes** (one undo step "Add machine"); given a pick in the Add page group, then the machine and a new page with that work area are made in **one** undo step "Add page" (one Undo removes both); in both, no byte is sent to any machine, and the entry's vendor-recommended settings are changed rows in the Settings tab that only Write sends (`1n95` criterion 4). The rows are session-only and show after a connect in the same session; closing the app before Write drops them (**Proposal**, 2026-12-22).
19. Given a machine picked from the database and later connected, then the three-source order holds: the controller's values are shown as differences when they differ from the entry's values, and the entry never overwrites a value the controller reported.
20. Given a database entry's value, then it is never a safety limit (ADR 5wxg); given a pick, then the connector's limits record is unchanged afterwards, tested by the native test `a_pick_leaves_the_connector_limits_unchanged` (the implementer may rename it).
29. (`1n95` A-1, app half.) Given the build, then the repository holds the vendored copy `curvyo-connector-core/machine-database/` with `LICENSE` (CC0 1.0), `README.md`, `data/machines/` and `PIN` (`tag`, commit SHA, SHA-256 over the sorted file list and contents), `scripts/update_machine_database.py <ref>` replaces it and regenerates `src/machine_db/entries.rs`, the test `the_entry_list_matches_the_folder` keeps the list honest, and the CI job `machine-database-pin` fails on any difference between the copy and the pinned release; the copy is never edited by hand. *Amended 2026-12-22 (Frage sd6m A, customer):* the PR holds `tag = "v1"` in `PIN`; the customer sets that tag on `curvyo/machine-database` once the app's loader accepts every entry of the commit, and until then `PIN` names the commit of `main` the build uses (a `PIN` bump with the same script, no code change).
    *Update 2026-12-23: the tag `v1` exists at the pinned commit; the "until then" half is history.*
30. (`1n95` A-2.) Given an entry file, then every value other than `schema`, `id`, `name`, `sources` is `{ v, src, at }`; an unknown key, a missing `src` or a value out of range fails with file and field (one bad-entry fixture per rule); given every entry of the vendored copy, then it parses in `connector-core` (all 53), and given every **pickable combination** of a family (a placeholder, the 5 entries of an unsupported controller kind and a combination without a work area are left out), then it loads into a valid profile of that family (`every_entry_loads_into_a_valid_profile`). (Amended 2026-12-22 to what `adrs.md` MS13 and MS14 can hold.)
31. (`1n95` A-5.) Given the build and the run, then no network access happens and no URL of the repository appears outside `PIN`, `scripts/`, docs, specs and the vendored copy (whose own `README.md` names it; the copy is exempt by name); no LightBurn or Fusion **file name** appears in `git ls-files` (names, not file text: the entry `xtool-d1-pro` cites a vendor `.lbdev` download as a source). (Amended 2026-12-22 to `adrs.md` MS17.)
    *Amended 2026-12-23 (product owner; the tester found a literal conflict with the tracked fixture `curvyo-laser-core/tests/fixtures/lbrn2/not_lightburn.lbrn2`):* the criterion bars **vendor device and machine-definition files** (LightBurn `.lbdev`, `.lbzip`, Fusion machine library `.f3d`, `.f3z`: the list lives in `scripts/check_docs.py` and grows when another is seen), not the LightBurn **project** files (`.lbrn2`) that Curvyo's own importer reads and tests (accepted behaviour of the LightBurn import; its fixtures stay). The check and its test (`a vendor file name is refused but a LightBurn project is not`) already say this. Whether the Fusion extensions are the right ones is open and harmless: a wrong extension bars nothing real; the architect confirms them when a Fusion machine library is first seen.
32. (`1n95` A-8.) Given an entry with variants, when the maker picks it, then the picker shows one choice per axis with the first variant preselected and fills the machine from the chosen combination; a value the chosen variants disagree on stays unset, and a combination without a work area cannot be picked.
33. Given the app with no connector and no network, then the picker lists and picks as in criteria 17 and 18 (the copy is in the app); given the Machines tab's **Add machine** (the `0171` top row) and the Add page group's machine pick (`0098`) for a laser or CNC page, then both open the same picker and the same pick (one component, no second list); the `7v46` canvas Add page box (own machines only, Frage cgkx B) and the Set up tab (`1n95` slice F) are **not** part of this criterion; *clarified 2026-12-23 (product owner): in the Add page group the pick lists the database run only, because the group's Machine list already holds the maker's machines; the Machines tab's Add machine lists the database run, the built-ins and Blank. Criterion 17's "every entry of the database" holds in both. Proposal; the lead checks that no built-in machine of `0171` becomes unreachable when a page is added;* given the browser build, then the picker works the same (the copy is data in the wasm).
34. Given the tests, then the loader and the pick are tested in `*-core` without I/O, the picker has one golden listing of the vendored release (pickable, not supported yet, known not yet described, cannot be read), no test sleeps on wall time, the project `format_version` is unchanged, and no record format changes (**Proposal**; a pick creates an ordinary user machine; if the architect finds a needed field, it enters as a record-only field with the usual record format step and is named in the PR).

## Slice 4: The machine's tool table in the connector

**How it works (Proposal, from Frage wzq1 A).** Each machine at a connector has one **tool table**: rows of tool number, tool length (measured or typed), and the cutting values the machine uses for that tool (feed, plunge, spindle speed, step-down; the fields of the library tool's default row, `0161` criterion 63). The app reads the table when it connects, edits it there (owner), and keeps a copy for work without a connection (read-only offline, with the cause in words, as `bkdk` does for the machine config). The same cutter used on two machines stands in two tables; the library's tool (`0161` slice 5) is the maker's design of the tool and stays in `tools/`.

**How it fits `bkdk`, in plain words (Proposal).** `bkdk` slice 1b makes the connector the home of the **machine config** (dialect, tool-change strategy, changer description with pockets, outputs, program lines) with the messages `GetMachineConfig`, `SetMachineConfig`, `MachineConfig`, a `base` hash and `ConfigChanged`, stored in the connector's state directory. The tool table uses **the same mechanism and the same store location**, as a **second record next to the machine config** (`tool-table.json` beside `machine-config.json`, same owner-writes and member-reads rule, same push on change, same `base` check, `curvyoctl` prints and applies it). It is a second record and not a part of the config because tools change on every job while the config changes rarely, and two owners editing different things must not collide on one `base`. **The order:** this story's slices 1 to 3 come first or at any time (they need none of it); slice 4 comes **after** `bkdk` slice 1b, which supplies the store and the messages. The two touch each other in one place: the changer's pockets in the machine config should **name tool numbers of the tool table** and not hold a second copy of a tool's data (the pockets then say "pocket 3 holds T5"); that is a change to `bkdk`'s "Machine config" text that its owner makes when slice 4 is scheduled, and it is not edited here. If the customer wants tools before `bkdk` slice 1b, slice 4 would carry its own store and be moved onto the config's mechanism later; that costs a migration, so the Proposal is to wait.

**Criteria (draft).**

21. Given a paired connector, then the app reads the tool table once when it connects and on every push of a change; an older connector answers `UnknownType` and the app treats it as having no table (as for the machine config).
22. Given an owner, then a tool row can be added, edited and deleted (trash, row turns soft red, second press removes, no dialog) and is stored at the connector, answered and pushed to every connected client, with one `admin.log` line per change naming client, tool number and field; given a `base` that is not the stored one, then the edit is refused with `ConfigChanged` and the current table (two owners never overwrite each other unseen).
23. Given a member, then the table is read-only and a write gets `Error { OwnerRequired }` with no state change and no request waiting.
24. Given the connection is lost, then the app's copy is shown read-only with the cause "Edit while connected to <connector>", every job can still be exported from it, and nothing edited offline can be lost.
25. Given a tool number, then it is unique in the table; given a tool row, then it shows its pocket from the changer of the machine config (`bkdk`), where the pocket names the tool number and is stored once, and editing a pocket from the table writes the config record with the config's own `base`, not the table's; the "a pocket holds at most one tool" rule and a pocket on a machine without a changer belong to the changer, not to the table.
26. Given a library tool placed in a machine's table, then the row keeps the tool's id as a link and holds its own copy of the numbers; editing the library tool later does not change the table, and editing the table never changes the library tool.
27. Given a job on a machine that has a tool table, then the **tool number** of a tool that is in the table is that table's number, in the file, the Toolpath view and the panel; a tool that is not in the table keeps the per-job number of `0161` criterion 72. (Changes `0161` criterion 72's "not stored on the tool"; see "Accepted criteria this story changes".)
28. Given the tests, then the table type and its rules are in the crate that holds the machine config, the messages have goldens like the machine config's, the connector's store survives a restart, `curvyoctl` has a test per verb (print, apply from a file), and no test sleeps on wall time.

## Accepted criteria this story changes

(The other specs are not edited here; each amendment is made in the PR that builds the slice.)

- `specs/3q0n-machine-setup-and-jog` **S1-C12** (Read and Write update the profile's field through the "Read from machine" fill rule, so the profile has no second copy): changed (slice 1). Read and Write no longer update the profile; the controller's value is shown as a difference and the profile takes it on Take from machine. "No second copy" is kept in this form: the profile holds the number the maker accepted, and the difference shows the moment the two part.
- `specs/0131-controller-bed-size` **criteria 1, 2 and 4**: the line "Machine reports ... **Use machine size**" becomes the work-area row of the differences list and its button becomes Take from machine, which also takes the other values; its behaviour (one undo step on the page, built-in profile copy only, library profile taken, no refusal memory) stays, and it now holds for the CNC too (laser only today). Its Out of scope "origin corner and limits from the controller" stays out; maximum rates, accelerations, `S` maximum and Z travel are now in.
- `specs/0174-laser-job-quality` **criterion 6 and the "Read from machine" button** (a read fills the profile): removed with the same change; criterion 26's `ReadSettings` message is unchanged and still serves the Settings tab's Read.
- `specs/0161-cnc-output` **criterion 72** (tool numbers are per job; a fixed number per tool is out of scope): changed for a tool that is in a machine's table (slice 4, criterion 27); unchanged for every other tool. Criteria 61 and 65 ("no machine gating", the library tools are the maker's) stay true for the library; the machine's table is a separate list.
- `specs/bkdk-canonical-machine-interface` "Machine config" (the changer's pockets with their tools): the pockets should name tool numbers of the table (slice 4); not changed here.

Not changed: the Operations tab's machine footer lines **"Laser mode differs"** and **"Max power differs"** (`0118` W9, `controller_warnings`) stay as accepted behaviour at Start; they speak about the job about to burn, at another moment than the differences list, and clear once Take has made the profile equal the controller.

Not changed: **Frage 546 A+ "never written back"** (`3q0n` slice 1 and `0174`): nothing here writes a Curvyo value to the controller; the direction is controller to Curvyo only, and writing a value to the controller stays the Settings tab's Write.

## How this fits `bkdk` (Frage 3drq C)

- **Machine config** (header and footer lines, tool-change description, outputs, dialect): the connector's, as `bkdk` says, and **not** touched by slices 1 to 3. The values this story compares are the ones `bkdk` leaves with the controller ("Reported by the controller, unchanged: work area (travel X Y Z), `S` maximum, laser mode, rapid rates and acceleration ... never config"), so `bkdk` and slices 1 to 3 do not overlap.
- **The profile** keeps what `bkdk` says it keeps (Change height, spindle range, tools, materials, own points, assistant answers). For a connected machine the profile's copy of the machine config follows the connector; the controller values of this story follow the maker's press. Two rules for two kinds of value, both visible: translation config follows the connector without asking (`bkdk`), machine geometry follows the controller only when the maker presses.
- **The tool table** is slice 4, the same store and mechanism as the config; see above.

## Out of scope / Later

- Writing a Curvyo value to the controller (stays the Settings tab's Write; Frage 546 A+).
- Reading homing into a profile field (neither profile has one).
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

## Not verified

- What the customer actually has set (profile, document type, page size): the project was not seen; "40 x 40 cm CNC mill" is his recollection, and the code reading above explains it.
- The state of `1n95` slice A's picker in the app: the list the customer saw is the built-in predefined machines; no loader, picker or vendored database copy exists in code yet (the repository has 53 entries, 19 placeholders). Slice 3 builds them (Ready 2026-12-22).
- Whether the controller reports a tool's length (grblHAL through `$#`/`TLO` for the current tool only, GRBL not); the table's lengths are typed or probed.
- The 0177 machine key in the tool table's messages (`bkdk` treats it as a placeholder too).

## UX notes

See [ux-notes.md](ux-notes.md) (slices 1 to 3 in full, written 2026-12-22; slice 4 as an outline, full notes when it is scheduled).

## Links

Specs: `3q0n-machine-setup-and-jog` (S1-C3, S1-C6, S1-C8, S1-C9, S1-C12, S4c-C2, Frage 546 A+), `0131-controller-bed-size`, `0174-laser-job-quality` (criteria 6, 26), `0026-machine-profile`, `0098-page-kinds`, `0161-cnc-output` (criteria 2, 10, 61 to 66, 72), `1n95-open-machine-connector` (slice A, F), `bkdk-canonical-machine-interface` (Machine config, slice 1b). ADRs: 5wxg, 0039. Requirements: R-MFG-016, R-MFG-011, R-MFG-CNC-014. PR: slices 1 and 2 #735 (merged); slices 3 and 4 none yet.
