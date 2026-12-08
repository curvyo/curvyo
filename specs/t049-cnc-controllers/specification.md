# CNC controllers: the G-code of the mill in the dialect of the controller it runs on

Status: Done (PR #648), all four slices built together in one PR (customer 2026-12-08; Frage fw2m answered A; Fragen 56dm, dgrk, 58ma at their defaults A); every controller untested on hardware
Priority: Should
Origin: Customer (2026-12-07, translated: "here is a list of CNC controllers I would like to support", with the "GCode Flavor" list of another CNC program: GRBL, GRBL M3, grblHAL, GRBL-STM, Smoothie, LinuxCNC, UCCNC, Duet / RRF, Masso, Generic, Mach 3/4). Everything marked **(Proposal)** is the product owner's and vetoable at the demo. Builds on `0161` slice 7 (criteria 84 to 94, Frage 425 A) and `docs/guides/adding-a-machine-type.md` recipe A. Requirement: R-MFG-CNC-011 (extends R-MFG-CNC-005).

## User value

As a maker whose mill runs on Smoothie, Duet, Masso or UCCNC (not only GRBL) I want to pick my controller in the machine profile and get a file that the controller runs as written, so that I do not edit every file by hand (dwell in milliseconds, comment style, tool change word).

**What other tools do.** Fusion 360, VCarve, Carbide Create and LightBurn ship one post processor (or "GCode flavor") per controller family and let the maker edit a header and footer; the post processor is a text template. **We do better (Proposal):** one G-code writer with a small rule table per controller (as built since `0161` slice 7), so every controller gets the same toolpath, tab, arc and tool-change logic and a golden file that proves its words; no template language to learn.

## Built today (verified in the code, 2026-12-07)

- `curvyo-cnc-core/src/gcode/` is one writer (one move loop, one line rule) with a table per dialect in `gcode/dialects/` (`grbl`, `grblhal`, `mach3`, `mach4`, `linuxcnc`); adding a dialect is one descriptor file plus one registration line (`docs/guides/adding-a-machine-type.md`, recipe A). A dialect's facts: stored key, label, file type, extension, `can_send`, `manual_change` and `Rules` (preamble words, tool change style, drill style, dwell unit, a header note).
- Written by all five: comment header in `( )`, `G21 G90 G17 G94` (plus `G40 G49 G80` on four, `G91.1` on Mach, `G64` on Mach and LinuxCNC), `M3 S<rpm>`, `G0`/`G1`, arcs `G2`/`G3` with incremental `I J` (criterion 88 of `0161`), `G4 P<seconds>`, `M5`, safe height, `M30`, at most 79 characters per line, 3 decimals. No coolant, no line numbers, no spindle word other than `M3`.
- Differences today: tool change (GRBL: `M0` pause with probe; the others `T<n> M6` plus `G43 H<n>`, `G43` or nothing on grblHAL), Drill (GRBL plain moves; the others `G98`/`G81`/`G83`/`G80`), dwell (Mach with a decimal point), extension (`.nc`, `.tap` Mach, `.ngc` LinuxCNC).
- The profile pick is **Output format** (Machines tab, UX 22.1; the built Generic GRBL router shows "Output GRBL"). The customer's word is "controller"; the built label stays **Output format** (Proposal, renaming is a change of accepted text); this spec says "controller" for the machine and "Output format" for the pick.
- Live: **Send to machine** and the machine controls (Home, Jog, Frame, zero, pause) work through `curvyo-connector-io` (`grbl-serial`, `grbl-tcp`) for GRBL and grblHAL only (`can_send`, criterion 92); the other three are export only, "those controllers load files themselves". The other `-io` controllers are plotter languages (`hpgl-serial`, `gpgl-usb`). The only simulator is the virtual GRBL 1.1 (golden tests and planner time); it answers `M6` and `G8x` with error 20, so it never runs the other dialects; their goldens are checked by a test-only reader (criterion 91). The customer has no CNC machine (`0161` Origin).
- Not built: Smoothie, UCCNC, Duet / RRF, Masso, GRBL M3, GRBL-STM, Generic; editable headers or templates; line numbers; coolant; a second comment style; a dwell in milliseconds. Mach3 and Mach4 are two entries today (the list of the customer has one, "Mach 3/4"); both stay.

## What differs per controller

From public knowledge of each controller's documentation, **to verify** against its manual or a real file before the golden is accepted (the tester records the source in the golden's header comment or in `plan.md`). "Today" is what is built; **bold** is what a new dialect needs that the rule table does not have yet.

| Controller | Spindle | Dwell `G4` | Comments | Arcs (`G2`/`G3`, IJ) | Tool change | Canned cycles | End | Extension | Live |
|---|---|---|---|---|---|---|---|---|---|
| GRBL (today) | `M3 S`, `M5`; `M4` is laser mode | `P` seconds | `( )` | yes, incremental IJ | none: `M0` pause, probe | none: plain moves | `M30` | `.nc` | serial, network |
| grblHAL (today) | as GRBL, tool setter by plugin | `P` seconds | `( )` | yes | `T M6`, controller handles length | `G81` to `G83` | `M30` | `.nc` | serial, network |
| GRBL M3 | `M3 S` always (verify: Frage 58ma) | `P` seconds | `( )` | yes | as GRBL | none | `M30` | `.nc` | as GRBL |
| GRBL-STM (STM32 port) | as GRBL; some builds differ in the settings, not in G-code (verify) | `P` seconds | `( )` | yes | as GRBL | none | `M30` | `.nc` | as GRBL (untested) |
| LinuxCNC (today) | `M3 S`, `M4`, `M5` | `P` seconds | `( )` and `;` | yes, IJ incremental in G91.1 default of the file | `T M6`, `G43` | full | `M30` or `M2` | `.ngc` | none (loads files) |
| Mach3 (today) | `M3 S`, `M5` | `P` seconds; milliseconds if its setting says so (header note) | `( )` | yes, `G91.1` in the file | `T M6`, `G43 H` | full | `M30` | `.tap` | none |
| Mach4 (today) | as Mach3 | `P` seconds | `( )` | yes | `T M6`, `G43 H` | full | `M30` | `.tap` | none |
| UCCNC | `M3 S`, `M4`, `M5` (verify) | `P` seconds (verify) | `( )` | yes, IJ incremental (verify) | `T M6`, `G43 H` (verify) | `G81` to `G83` (verify) | `M30` | `.nc` or `.tap` | none |
| Masso | `M3 S`, `M5` | `P` seconds (verify) | `( )` | yes (verify) | `T M6`, `G43 H` (verify) | `G81` to `G83` (verify) | `M30` | `.nc`, `.tap` or `.gcode` (verify) | none |
| Smoothie | `M3 S` (S is RPM or 0 to 1 by its spindle or laser module config; verify) | **`P` milliseconds, `S` seconds** | `( )` and `;` | yes, IJ (verify) | none documented: **manual pause** (`M0`, verify) | none documented (verify) | **`M2` or none (verify)**, no `M30` | `.gcode`, `.nc` | serial or network exists (a later controller kind) |
| Duet / RRF (CNC mode, `M453`) | `M3 S`, `M5` after `M453` | **`P` milliseconds, `S` seconds** | **`;`** (verify `( )`) | yes (verify) | **tool macros, no `M6` (verify); manual pause or `T` only** | none documented (verify) | `M30` (verify) | `.gcode`, `.g`, `.nc` | HTTP or network upload and start, own protocol (later) |
| Generic | `M3 S`, `M5` | `P` seconds | `( )` | **can be turned off (arcs as `G1`)** | manual pause as GRBL (no `M6`) | none | `M30` | `.nc` | export only |

Other differences the writer may need, **Proposals** and all criteria below only where a dialect needs them: line numbers (`N10`) on request (Mach, LinuxCNC and older controllers take them; none requires them), the `%` program wrapper (LinuxCNC and some Fanuc style readers), a stop code `M0` versus `M1`, coolant (`M7`/`M8`/`M9`, out of scope in `0161`) and laser-mode quirks (`M4` and `$32=1` on GRBL: a mill uses `M3`, so no laser mode on CNC pages).

## Slices

Built together in one PR (customer 2026-12-08); each slice is still tried end to end (pick the controller, export, open the file; goldens are the proof, there is no hardware).

- **Slice 1: the GRBL family** (criteria 1 to 9; Fragen 56dm and 58ma): the picks **GRBL M3** and **GRBL-STM** next to GRBL and grblHAL; Send to machine and controls for them as for GRBL. Smallest; proves the "one descriptor file" recipe for this list.
- **Slice 2: the file-only Mach family** (criteria 10 to 15): **UCCNC** and **Masso** (Mach and LinuxCNC style, export only); the three built Mach and LinuxCNC entries are checked against the table above and corrected where a documented word differs (goldens re-cut once).
- **Slice 3: the other word sets** (criteria 16 to 25): **Smoothie** and **Duet / RRF** (dwell in milliseconds, `;` comments, no `M6`, other end code), file export only here; live streaming per Frage dgrk is its own later story.
- **Slice 4: Generic** (criteria 26 to 29): the conservative minimal dialect; editable header and footer only if Frage 56dm says so.

Order is a Proposal (Frage fw2m): cheap and certain first, the controllers with new rules next, Generic last because it is the least certain meaning.

## Acceptance criteria

### Slice 1: the GRBL family

1. Given a CNC profile in the Machines tab, then its **Output format** pick offers **GRBL, GRBL M3, grblHAL, GRBL-STM, Mach3, Mach4, LinuxCNC** in this order (the list grows by slice, criteria 10, 16, 26), each row with its extension as detail; the built Generic GRBL router stays GRBL; one undo step "Edit machine".
2. Given **GRBL M3** (meaning per Frage 58ma, default A: GRBL with the spindle always started as `M3 S<rpm>`, which is what the built GRBL already writes for a mill), then its file differs from GRBL's in nothing the Frage names; the golden `cnc_grblm3_two_parts.nc` pins it. If Frage 58ma is answered otherwise, this criterion is rewritten.
3. Given **GRBL-STM**, then its file equals GRBL's byte for byte (STM32 ports of GRBL 1.1 take the same G-code; verify against the port's documentation), its extension is `.nc`, and the table test names it as GRBL's twin.
4. Given a profile with GRBL M3 or GRBL-STM, then the tool change is GRBL's manual pause with the stick-out line and the probe fields (`manual_change` true), **Send to machine** and the machine controls are offered, and the virtual GRBL runs their goldens like GRBL's (criterion 92 of `0161`; the status of criterion 30 is the only text about it).
5. Given a project with a profile of a new key, then it stores `output_format` `grblm3` or `grblstm` under a `format_version` bump and the CNC profile record format bump (as criterion 93 of `0161`; numbers set by the architect); the golden `cnc_page_v<N>.curvyo` gains one; its damaged variant reads an unknown key as GRBL with a notice, and a build before skips the record as newer.
6. Given the old projects with GRBL, grblHAL, Mach3, Mach4 or LinuxCNC, then they open and export byte for byte as before (the existing goldens stay unchanged in this slice).
7. Given the dialect table, then one test lists, per dialect, every G, M and word it may write, so a word outside the dialect's documented list fails (as criterion 85 of `0161`), and one test per dialect checks its extension and `can_send` against the table of this spec.
8. Given Export job file, then the save dialog names the type ("GRBL M3 G-code", "GRBL-STM G-code", `.nc`) and two exports are byte-identical.
9. Given the new dialects, then the new descriptor files and one registration line are the only production edits besides the frontend list of picks (the guide's count of touch points is checked in the PR).

### Slice 2: UCCNC, Masso and the built Mach and LinuxCNC entries

10. Given the Output format pick, then it offers **UCCNC** and **Masso** after LinuxCNC, with the extensions of the table (`.nc` for both as the default; a second extension is not offered, Proposal).
11. Given UCCNC or Masso, then the file is written as the table says (`T<n> M6`, tool length offset `G43 H<n>`, canned drills, `G4 P` in seconds with a decimal point, `M30`), Send to machine and the controls are absent (export only, as Mach4), and the Connection group is absent as for Mach and LinuxCNC (UX 22.2).
12. Given the verification pass, then each of Mach3, Mach4 and LinuxCNC is compared word by word with its documentation; a difference found becomes a criterion of this slice (listed in the PR) and the three goldens are re-cut once; a test compares the re-cut moves with the old moves (every move end within 0.01 mm, as criterion 88 of `0161`).
13. Given the test-only reader of criterion 91 of `0161`, then it reads the UCCNC and Masso goldens (`cnc_<dialect>_two_parts`, `cnc_<dialect>_drill_peck`, `cnc_<dialect>_tool_change`) and their XYZ moves equal the job's within 0.01 mm.
14. Given a project with a UCCNC or Masso profile, then it stores `output_format` `uccnc` or `masso` under the next format bump; the golden project gains one page; unknown keys read as GRBL with a notice.
15. Given the four dialect tests of criteria 7 and 8, then they cover the two new dialects; the Mach3 and Mach4 entries stay two (the customer's "Mach 3/4").

### Slice 3: Smoothie and Duet / RRF

16. Given the Output format pick, then it offers **Smoothie** and **Duet / RRF**; their rows show `.gcode` and `.g`.
17. Given Smoothie or Duet / RRF, then every `G4` is written with `P` in **milliseconds** (a 3 s spin-up is `G4 P3000`); Mach's decimal-point rule is unchanged. A test reads the dwell of a tool change and fails on seconds (no drill writes a dwell).
18. Given Smoothie or Duet / RRF, then comments are written in the style the table gives (`;` to the end of the line; `( )` where the controller also takes them), with the same character cleaning and 79-character limit as criterion 13 of `0161` (a `;` or `(` inside a tool name is cleaned as today).
19. Given these two, then there is **no `M6`**: a tool change is a manual pause (`M0` where documented, else `M1`/a comment and a stop; the exact word is fixed when the manual is read and recorded in the golden), with the stick-out line and the probe fields of GRBL only if the controller's own probe word is the same (`G38.2`, verify; else the probe fields are absent).
20. Given these two, then the program ends with the code of the table (not `M30` where the table says so), and a Drill is plain moves where no canned cycle is documented.
21. Given Duet / RRF, then the file starts with the CNC-mode line `M453` and a comment that the machine must be in CNC mode (verify against the RRF documentation), so a file loaded on a printer-mode Duet is stopped by the maker, not run.
22. Given the Smoothie and Duet goldens (`cnc_smoothie_*`, `cnc_duet_*` as criterion 13), then the test-only reader reads them with the dwell unit and comment style of the dialect.
23. Given the two controllers, then Send to machine and the machine controls are absent in this slice (Frage dgrk, default A); Export only; no UI text says "not supported".
24. Given a project with these profiles, then the keys `smoothie` and `duet` are stored under the next format bump, goldens and damaged variant as criterion 14.
25. Given the rule table, then the new variants (`DwellUnit::Milliseconds`, comment style, end code, arcs allowed) are fields of `Rules` read by the one writer (no dialect comparison in the writer, as `docs/guides/adding-a-machine-type.md` section 2); a table test fails if a dialect's pick detail and extension differ.

### Slice 4: Generic

26. Given the Output format pick, then it offers **Generic** last (extension `.nc`), documented as "plain G-code that any controller reads": `G21 G90 G17 G94`, `G0`/`G1`, `M3 S`, `M5`, `M30`, `( )` comments, `G4 P` in seconds with a decimal point, arcs as `G1` moves (no `G2`/`G3`), a tool change as `M0` pause without probe, a Drill as plain moves.
27. Given Generic, then the file contains no `G2`, `G3`, `G43`, `G81` to `G83`, `M6`, `M4` and no word outside that list (the one word-list test of criterion 7 covers it).
28. Given Frage 56dm answered B or C, then Generic has the editable header and footer lines of that Frage; with the default A it has none and this criterion does not exist.
29. Given a project with a Generic profile, then the key `generic` is stored under the next format bump, goldens and damaged variant as criterion 14.

## Documentation overrides (2026-12-08)

Where a controller's documentation contradicts the "(verify)" table or a criterion above, the documentation wins; sources per controller are in `plan.md`. These replace the words of criteria 11, 17, 19 and 20 for the named controller:

- **Smoothie:** the dwell is `G4 S<whole seconds, rounded up>` (its `P` is seconds or milliseconds by build mode), comments are `;`, the tool change pause is `M600` (`M0` is not implemented), there is no end line (`M30` deletes a file); probe fields stay (`G38.2`).
- **Duet / RRF:** `G4 P` in milliseconds, comments are `;` only, the pause is `M226` (`M0` and `M2` stop the job), there is no end line (`M30` deletes a file), no probe fields, the stick-out line follows the probe fields.
- **Masso:** `G4 P` in milliseconds, `T<n> M6` without `G43` (the controller applies the length itself), preamble `G40 G80`.
- **UCCNC:** `G4 P` in milliseconds (its default), with a header note naming the controller setting "Measure dwell in seconds".
- **Criterion 12:** LinuxCNC was read against its documentation with no difference; the Mach3 and Mach4 manuals could not be read, so their goldens are unchanged and nothing was re-cut.
- **Criterion 9** holds for GRBL M3 and GRBL-STM; the other five needed the new rule fields of `adrs.md` CC1 in the writer.

## Hardware status (customer 2026-12-07, Frage fw2m A)

30. Given the Output format pick of a CNC profile, then **every** controller row shows the status **"Untested on hardware"** (small text under the name, text not colour only; verified against golden files and, for the GRBL family, the virtual GRBL of `0161`, never against a real machine), and the same words appear beside the format in the save dialog's type line of Export job file; the G-code file itself carries no status line (it would change every existing export and break criteria 3, 6 and 31; `adrs.md` CC6), and `plan.md` records the documentation each golden follows. The status is data per dialect in the one dialect table (`hardware_tested: bool`, false for all twelve); the pick shows the words while it is false. No (i), tip or warning on top (no hint labels by default); the words are the status, not a hint.
31. Given someone later tests a controller on real hardware (a file read back or a job run), then that one table flag is set to true in a PR that names the controller, machine and date, the row's status disappears for it, and nothing else changes; until then no test, doc or UI text says "supported" or "verified" for a controller without the qualifier "by golden files". Test: the dialect table test fails when a dialect has the flag true without a note naming its source of proof.

## Tests

- Golden files in `curvyo-cnc-core/tests/fixtures/` per new controller: `cnc_<dialect>_two_parts`, `cnc_<dialect>_drill_peck`, `cnc_<dialect>_tool_change` (as `0161` criterion 91); GRBL M3 and GRBL-STM run through the virtual GRBL too.
- One word-list test and one table test over all dialects (criteria 7, 15, 25, 27).
- No hardware test (the customer owns no controller, answer A of Frage fw2m, 2026-12-07; every controller is **dry**, criterion 30); `plan.md` names the documentation each golden follows.

## What changes accepted behaviour

- The Output format pick gains rows by slice, each with the status "Untested on hardware" (criterion 30; also on the five built entries, a text only, no behaviour change); the existing five keep their files (slice 2 may re-cut Mach and LinuxCNC where the documentation says so, listed in the PR).
- Nothing else; the editable templates and tool-change switches of the screenshot are not part of this story (Frage 56dm).

## Out of scope

- Editable G-code templates per profile (Job Header, Home) with a preview, unless Frage 56dm says otherwise.
- The switches Output Tool Change, Has Automatic Tool Changer, Has Tool Length Probe (the story keeps `0161` slice 6's manual change and `M6` per dialect), unless Frage 56dm says otherwise.
- Comment-character, escape-character and extension fields as profile settings (the dialect fixes them).
- Live streaming, jogging and machine controls for any controller other than GRBL family (Frage dgrk); a Smoothie, Duet, Masso, UCCNC, Mach or LinuxCNC simulator.
- Coolant, line numbers, `%` wrapper, cutter compensation, work offsets other than G54, 4th axis (unless a criterion above names it).
- Laser output (`0029`) and plotters.

## Questions for the customer (2026-12-07)

Frage 1 [56dm] (CNC-TEMPLATES): Do you also want the editable header and home templates and the tool-change switches of the screenshot
- A: no, a controller is a fixed set of rules; you change the file by choosing another controller.
- B: later, only for **Generic**: an editable header and footer line list per profile (no preview, no switches), as a separate story.
- C: for every controller: editable templates with a preview and the three tool-change switches.
Recommendation A (the templates and the switches are a second feature; C is a large story and each switch changes the writer for every controller). Default if unanswered: A. Does not block slice 1.

Frage 2 [dgrk] (CNC-SUPPORT-DEPTH): What "support" means per controller
- A: **export of files** for all; live (Send, jog, controls) stays for the GRBL family (GRBL, GRBL M3, grblHAL, GRBL-STM).
- B: as A, plus **live** for Smoothie (serial and network) and Duet / RRF (network upload and start) as later stories, each with its own controller kind in the connector.
- C: live for every controller that offers a network or serial interface (also Masso, UCCNC, LinuxCNC).
Recommendation A (you have no machine to prove a connector against; every controller kind is its own protocol and its own simulator work). Default if unanswered: A. Does not block slice 1.

Frage 3 [58ma] (CNC-GRBL-M3): What "GRBL M3" means
- A: GRBL where the spindle is always started with `M3 S<rpm>` (never `M4`), i.e. what a mill needs; here it writes the same as GRBL and exists as a pick so your list is complete.
- B: not a pick of its own: GRBL M3 and GRBL are the same entry, named "GRBL".
- C: something else (describe: for example "M3 with a fixed S, spindle controlled by the controller").
Recommendation B if the other program only needs it for lasers (`M3` constant power versus `M4`), A if you want your list shown complete. Default if unanswered: A (cheap, harmless, can be merged later). Does not block slice 1.

Frage 4 [fw2m] (CNC-CONTROLLER-ORDER): Which controllers do you own or will you test, and the order of the slices. **Answered A (customer, 2026-12-07):** the proposed order stays; the customer owns no controller, so every controller is "dry" (criterion 30).
- A: the order of this spec (GRBL family, UCCNC and Masso, Smoothie and Duet / RRF, Generic); goldens and the table are the only proof.
- B: you name the controller you own; its dialect goes first and its golden is checked against a real file from your machine (sample file as input).
- C: another order (name it).
Recommendation B if you own any of them (a real file from that controller beats every manual); otherwise A. Default if unanswered: A. Does not block slice 1.

## UX notes

(filled in by ux-engineer before Ready: the Output format pick grows from five to twelve rows; UX 22.1 says the inline list holds more than three rows; whether twelve rows still fit the inline list or need a scroll is the UX engineer's to say.)

## Links

Requirements: R-MFG-CNC-005, R-MFG-CNC-011.
Specs: `0161-cnc-output` (slice 7, criteria 84 to 94), `0026-machine-profile`, `0125-send-to-machine`, `0127-connector-grbl-serial`, `0173-connector-network`, `docs/guides/adding-a-machine-type.md`.
PR: #648
