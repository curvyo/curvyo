# Laser job quality: a calm engrave, a Travel feed and one sweep across objects

Status: Draft (slice 1 is Ready as soon as Frage 540 is answered; the fix slices wait for its numbers; Fragen 541 to 545 answered 2026-12-06, Frage 546 answered A+ 2026-12-07: read the controller's settings now, never write them)
Priority: Must
Origin: Customer (2026-12-06, translated), after the first productive laser job in Curvyo (Ortur LM3 over GRBL; max feed 22000, standard 16000, current setting 20000 mm/min). He also has LightBurn habits. Everything marked **(Proposal)** is the product owner's.
Depends on: `0029-laser-job-preview-and-output`, `0101-laser-operations`, `0139-laser-cut-path-options`, `0118-machine-control`.

## User value

As a maker who engraves with a diode laser I want the head to move calmly and the lines to sit at one height, the trips to home and to the start to be fast but gentle, and one operation to engrave several objects in one sweep, so that the result is clean and the job is short.

## What the customer saw (translated)

1. The laser jitters. Engrave lines are not all at the same height, the Y axis moves slightly all the time, in X the travel seems slower or faster than the burn. Sometimes the optimisation is very good. With several objects (outer and inner) it is most effective to laser everything in one sweep, but that depends on the objects. All of it was one engrave operation; Curvyo should plan that better.
2. Travel to home and to the start is too slow.
3. "The repeated loop does not work yet."

## Today's code (read 2026-12-06)

- `curvyo-laser-core/src/job_order.rs`: paths of a block are ordered per unit (inside before outside, then nearest start); `job_hatch.rs` makes the scan lines; `job_moves.rs` turns them into moves, extends each hatch line by the overscan run-out.
- `job_timeline.rs`: travel at the machine's maximum feed (`MachineProfile::max_feed`), no acceleration; the job writer (`job_write_grbl.rs`) emits it as G1.
- `job_moves.rs` `block()`: `for _ in 0..numbers.passes.get() { for path in &run.paths ... }`, so Passes already repeats the paths of one run; what the customer saw is not yet understood (Frage 543).

## Slices

| Slice | Delivers | Criteria |
|---|---|---|
| 1 | A job analysis of a G-code file: numbers that show where the jitter comes from | 1 to 5 |
| 2 | Read controller settings (Frage 546 A+) and rapid moves: the connector reads `$$`, the machine profile's Rapid and Acceleration fields are filled from it; Home and start written as G0 | 6 to 10 and 25 |
| 3 | Optimise switch on the Engrave operation (default on): one scan order across objects when it is shorter, measured against Optimise OFF | 11 to 15 and 24 |
| 4 | Passes: everything engraved N times, each object N times or as the optimiser decides | 16 to 18 |
| 5 | Acceleration in the job: overscan length, time estimate, effective-feed note (Proposal); merge runs, common Y grid and serpentine order follow slice 1's report | 19 to 23 |

## Acceptance criteria

### Slice 1: Job analysis (diagnosis first)

1. Given an exported GRBL G-code file, when it is analysed, then the report lists: count of moves (G0 and G1), count of burning moves (laser on), count of travel moves, total burn length and total travel length in mm, and the burn/travel split in percent of path length.
2. The report has a segment-length histogram of burning moves with fixed bins (below 0.05, 0.05 to 0.1, 0.1 to 0.5, 0.5 to 1, 1 to 5, above 5 mm) and the share of moves in each bin.
3. For hatch (scan) lines the report lists, per scan line, the Y at its start and end and the largest Y delta inside the line (mm); it names the number of scan lines whose Y delta exceeds 0.005 mm and the line pitch the rest agree on (tolerance 0.005 mm).
4. The report lists the feed words used (F values) with their counts and the extreme feeds, so a travel at 22000 next to a burn at 20000 is visible.
5. The analysis is a documented command (`curvyo-ctl`, ADR 0071) that reads a file and prints the report as text; it runs on the customer's file from this job, and the numbers are put into this spec before slice 5 is written. It changes nothing in the document or the job.

### Slice 2: Read controller settings and rapid moves (Frage 541 B, Frage 546 A+, customer 2026-12-06 and 2026-12-07)

Non-burning moves are G0 rapids, so there is no Travel feed field. GRBL moves G0 at its own rapid rate (`$110` to `$112`) and acceleration (`$120` to `$122`), not at the job's F. The customer does not want to read these values by hand again and will not change his machine's acceleration (he says LightBurn does better with the same settings), so Curvyo reads them and uses them; it never writes them. It must work for every laser, not only his Ortur LM3 (GrblHAL 1.1f: `$110`=`$111`=20040, `$112`=600, `$120`=2000, `$121`=1800, `$122`=200).

6. Given a connector whose controller is a GRBL-family kind (GRBL, grblHAL), when the maker asks to read the settings and no job is running, then the connector sends `$$` and returns, where present, rapid rates `$110` to `$112`, accelerations `$120` to `$122`, max travel `$130` to `$132`, laser mode `$32` and max spindle `$30`; a value the controller does not report is absent, not zero. Test: the Ortur `$$` text above parses to exactly those rates and accelerations.
7. Given a connector whose controller kind is not GRBL-family (HPGL, GP-GL, fake) or no connector, when the read is requested, then the answer is "not available" without an error dialog and the profile is unchanged. Given a job is running, then the request is refused with that reason and nothing is sent to the controller.
8. The read is an additive, read-only request on the connector protocol (ADR 0127 or a new ADR, architect decides; the format of the protocol stays compatible) and writes no controller setting: the app sends no `$<n>=<v>` line, and the Machines tab has no edit control for a `$` setting.
9. Given a successful read, when it completes, then the machine profile's Rapid fields (X, Y, Z in mm/min) and Acceleration fields (X, Y, Z in mm/s²) are filled and each shows its state, "read from the machine" or "entered by hand"; a Read from machine action sits next to them in the Machines tab. A hand-entered value stays editable, wins over a read one and is kept until the maker presses Read from machine again, which replaces it with the read value. Without a connector nothing changes.
10. Given a generated job, then every move to the start, between paths, to home and the return to origin at the end is written as G0 (no G1 for a non-burning move); burning moves keep their own F. The job time estimate and the preview timeline use the profile's Rapid fields (read or entered), otherwise the profile's max feed, and are labelled an estimate (criterion 21 for acceleration).

### Slice 3: Optimise across objects (Frage 542, customer 2026-12-06)

The customer wants optimisation as the default ("an easy way to beat LightBurn"): with two objects far apart in X it can be better to engrave them one after another, so the order is decided by length, not forced.

11. Given an Engrave operation, then it has an "Optimise" switch, ON by default; an older document reads as ON.
12. Given Optimise ON and several objects whose hatch lines lie on the same scan rows, when the job is generated, then the lines of all objects are emitted in one scan order (row by row across the operation, direction alternating when bidirectional) whenever its total travel is shorter than object by object; otherwise object by object; ties go to the one-sweep order.
13. Given Optimise OFF, then the job is object by object in the document order, byte-identical to today's.
14. Given either setting, then every point of every hatch line is covered exactly once, within 0.01 mm, and a Cut operation is unchanged (inside paths before the closed path that contains them, `job_order.rs`).
15. The preview shows the chosen order, and for a fixture of an outer and an inner shape in one Engrave operation the time estimate with Optimise ON is lower or equal to OFF (tolerance 0).

### Slice 4: Passes (Frage 543, customer 2026-12-06)

Passes is rarely needed for engraving, but when used everything is engraved N times: either each object N times, or, with Optimise ON, as the optimiser finds fastest (the same switch as Frage 542).

16. Given Passes N greater than 1 and Optimise OFF, when a job is generated, then each object is engraved N times in a row before the next, identical within 0.001 mm.
17. Given Passes N greater than 1 and Optimise ON, then every burning path appears exactly N times in total, in the order the optimiser finds shortest (pass by pass across objects or object by object).
18. Given Passes 1, then the job is byte-identical to today's; the UI shows the number the job uses; the preview and the time estimate count all N passes.

### Slice 5: Findings from the customer's job file (2026-12-06, Ortur LM3 `patches - Laser 1.gcode`, 116,026 lines, Engrave 1 + Cut 1, F20000, S800 burn, cut F1000 S1000)

Measured facts (not yet explained by slice 1's tool):

- 116,013 moves: 29,374 burn segments (23.7 m of burn, median length 0.557 mm, 40 % shorter than 0.5 mm), 28,883 G0 hops (75 m, median 1.2 mm), 57,756 S0 lead-in/lead-out G1 moves (64 m, every one exactly 1.111 mm: a fixed overscan). Non-burning distance is about 6 times the burning distance.
- 36,636 reversals of the X direction within one scan line (burn run, lead-out, G0 back, lead-in of the next run).
- 4,266 distinct Y values with irregular steps (0.1, 0.014, 0.02, 0.063 mm ...): the scan lines of the objects are not on one common grid.
- The ideal time at constant feed is 606 s and ignores acceleration; on runs this short the machine never reaches 20000 mm/min.

Controller settings (customer's `$$`, read 2026-12-06, GrblHAL 1.1f, Ortur build). Derived from the settings, not yet from slice 1's report:

- Rapid rates `$110` = 20040 (X) and `$111` = 20040 (Y) mm/min. `$112` = 600 is the Z rate. The customer says the machine's maximum is 22000 mm/min.
- Accelerations `$120` = 2000 (X), `$121` = 1800 (Y), `$122` = 200 (Z) mm/s². Y is 1800, not 2000; the profile default of 2000 applies only when nothing was read.

Derived consequences (model: constant acceleration, rest at every reversal, no junction-deviation model):

- Reaching full speed needs v²/(2a) of run-up. At F20000 (333 mm/s) and a = 2000 mm/s² that is 27.8 mm, so a rest-to-rest run must be longer than about 55.6 mm (v²/a) to reach the programmed feed.
- Peak speed of a rest-to-rest run of length L is sqrt(a·L). For the 0.56 mm burn run that is about 2000 mm/min. The figure of about 2800 mm/min holds only if the head starts from rest and leaves the run at speed (sqrt(2aL)).
- The fixed 1.111 mm overscan equals v²/(2a) at a = 50,000 mm/s², 25 times the machine's acceleration. With 2000 mm/s², a 1.111 mm lead-in reaches only sqrt(2·2000·1.111) = about 4000 mm/min at the start of the burn.
- The median travel hop (1.2 mm, rest to rest) peaks at about 2900 mm/min. The 28,883 hops are limited by acceleration, so raising `$110`/`$111` (Frage 546 B) does not speed them up. A higher rapid rate only helps the long trips to home and to the start.
- The job time estimate in `job_timeline.rs` ignores acceleration, so it is wrong for this job.

Likely causes: a fixed 1.111 mm overscan (sized for 50,000 mm/s²) on every short run; a reversal at every gap instead of continuing forward at S0; scan lines of different objects not on a common Y grid (the last two still to confirm in slice 1's report).

Candidate fixes: merge runs on a line when the gap is short (continue forward at S0); a common Y grid across the operation; serpentine order across objects. Their criteria follow slice 1's report. Criteria 19 to 23 cover the acceleration part only.

Criteria 19 to 23 are Proposals (vetoable at the demo):

19. Given a machine profile, then it has Acceleration X and Y in mm/s², default 2000 each when nothing was read or entered; the value read from `$120`/`$121` or entered by hand is the one the job uses (criterion 9). Editing it writes no `$` line (criterion 8). For the Ortur read, X is 2000 and Y is 1800.
20. Given an Engrave hatch run at feed F, then its lead-in and its lead-out are each min(v²/(2·a_X), 10 mm), with v = F/60 and a_X the Acceleration X. A side where the next burn run on the same scan line continues in the same direction gets zero. Cut paths are unchanged. Test: at F20000 and a_X = 2000 each side is 10.00 mm; at F1000 it is 0.07 mm.
21. Given a job time estimate, then each move is a trapezoid from rest to rest, except that a move continuing in the same direction joins the next move at the lower of their two feeds; a reversal, the job start and the job end are at rest. A move uses the lower of Acceleration X and Y when it moves in both axes, otherwise the acceleration of the axis it moves in. Rapid moves are capped at the rapid rate (criterion 10). Test: a 0.56 mm G1 at F20000, rest to rest, a = 2000 mm/s², takes 0.0335 s (tolerance 0.0005 s) against 0.0017 s at constant feed; a 100 mm G0 at 20040 mm/min, rest to rest, takes 0.466 s (tolerance 0.005 s).
22. Given an Engrave operation whose median burn run, including its overscan, is shorter than v²/a (55.6 mm at F20000), then the operation shows a warning "effective feed about N mm/min", where N is the peak speed of the trapezoid over that run (criterion 21), rounded to 100 mm/min. It is a warning on the operation, not a tip. Test: a 0.56 mm burn run at F20000 with the 10 mm overscan on each side (run length 20.56 mm) gives N = 12200. With the cap, a burn starts at about 12000 mm/min, still 60 % of the programmed feed; the cap trades overscan length for burn speed.
23. Criteria 13 and 18 ("byte-identical to today's") compare with the job as it was before slice 5. From slice 5 on, the Engrave output changes only through criterion 20.

24. (Proposal, benchmark against LightBurn; the customer: "LightBurn manages this even better with those settings, and I will not change the acceleration".) Given a synthetic fixture with the statistics of the customer's job (his file is not in the repo): two objects, hatch runs of 0.3 to 3 mm, line spacing 0.1 mm, on a common Y grid, when the job is generated with Optimise ON and with Optimise OFF, then Optimise ON cuts the non-burning distance by at least 80 percent and the number of X reversals per scan line by at least 80 percent against OFF, and the estimated time (criterion 21) drops accordingly, by at least 50 percent (all three thresholds are Proposals; slice 1's report on the real file may adjust them). The test prints the OFF and ON numbers. It runs with the Acceleration of the Ortur read (criterion 19) and with the default 2000.
25. Given the Ortur settings read through criterion 6, then the estimate of criterion 10 and 21 uses `$110`=20040 as rapid rate and 2000/1800 mm/s² as accelerations, and for a machine whose `$$` reports other values it uses those; the same test runs with a second, different `$$` text (a GRBL 1.1 answer without `$112`, `$122` and without grblHAL extras).

## Out of scope

- S-curve moves, corner blending, a junction-deviation model and any "smoothing" algorithm. The trapezoid estimate and the overscan length (criteria 19 to 23) are in scope, because the controller settings show that acceleration limits this job.
- Writing or changing any controller `$` setting from Curvyo (Frage 546 answered A+: read only, the customer will not change his acceleration; writing would change 0127's scope).
- Reading settings from non-GRBL controllers (HPGL, GP-GL, fake): "not available" only.
- Other machine families (plotter, embroidery, CNC), their travel stays as is.
- Z or focus moves.

## Open questions (all have defaults; none blocks slice 1 except the data)

**Frage 540 (LASER-JITTER-DATA): Send me the G-code export and your `$$` settings.** Only a request, no options: the exported G-code file of the job that jittered (and of the same job after any change you try) and the output of `$$` from the controller (acceleration `$120`/`$121`, max rates `$110`/`$111`, steps per mm `$100`/`$101`, junction deviation `$11`, laser mode `$32`). Without them slice 5 is a guess.

**Frage 541 (LASER-TRAVEL), answered B (2026-12-06):** G0 rapids at the controller's own rate; no Travel feed field.

**Frage 542 (LASER-ORDER), answered (2026-12-06):** not automatic only: an "Optimise" switch on the Engrave operation, ON by default.

**Frage 543 (LASER-REPEAT), answered (2026-12-06):** Passes is rarely needed for engraving; everything is engraved N times, each object N times or as the optimiser decides (same switch as 542).

**Frage 546 (CONTROLLER-SETTINGS), answered A+ (2026-12-07):** the connector reads the controller's `$` settings and Curvyo uses them (the customer does not want to read values by hand again); writing them stays out of scope. Works for every GRBL-family controller the connector drives; other kinds report "not available".

## UX notes

(ux-engineer, before slice 2 is Ready: the Read from machine action, the read/hand-entered state on the Rapid and Acceleration fields in the Machines tab, the Optimise switch on the operation, the analysis report as a panel or only `curvyo-ctl`.)

## Links

Requirements: R-MFG-LASER-001, R-MFG-LASER-005, R-MFG-LASER-003  PR: none yet
