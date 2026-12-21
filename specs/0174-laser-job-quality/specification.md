# Laser job quality: a calm engrave, a Travel feed and one sweep across objects

Status: Done (PRs #592, #606, #609, #617)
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
| 2 | Read controller settings (Frage 546 A+) and rapid moves: the connector reads `$$`, the machine profile's Rapid and Acceleration fields, laser mode, max power and work area are filled from it (Frage 549 C); Home and start written as G0 | 6 to 10, 25 and 26 to 30 |
| 3 | Optimise switch on the Engrave operation (default on): one scan order across objects when it is shorter, measured against Optimise OFF; the overscan and the estimate with acceleration (ADR notes J2 to J3, J5 to J9) | 11 to 15, 19 to 21 and 24 |
| 4 | Passes: everything engraved N times, each object N times or as the optimiser decides; Cut, Score, Cut-out and Image keep today's order | 16 to 18 |
| 5 | Effective-feed warning (Proposal) and the byte-identity rule after the change; the merge, grid and order fixes are in slice 3 (ADR notes J12) | 22 and 23 |

## Acceptance criteria

### Slice 1: Job analysis (diagnosis first)

1. Given an exported GRBL G-code file, when it is analysed, then the report lists: count of moves (G0 and G1), count of burning moves (laser on), count of travel moves, total burn length and total travel length in mm, and the burn/travel split in percent of path length.
2. The report has a segment-length histogram of burning moves with fixed bins (below 0.05, 0.05 to 0.1, 0.1 to 0.5, 0.5 to 1, 1 to 5, above 5 mm) and the share of moves in each bin.
3. For hatch (scan) lines the report lists, per scan line, the Y at its start and end and the largest Y delta inside the line (mm); it names the number of scan lines whose Y delta exceeds 0.005 mm and the line pitch the rest agree on (tolerance 0.005 mm).
4. The report lists the feed words used (F values) with their counts and the extreme feeds, so a travel at 22000 next to a burn at 20000 is visible.
5. The analysis is a documented command (`curvyoctl analyse <file>`, the binary of `curvyo-connector-ctl`, ADR 0071) that reads a file and prints the report as text; it runs on the customer's file from this job, and the numbers are put into this spec before slice 5 is written. It changes nothing in the document or the job.

### Slice 2: Read controller settings and rapid moves (Frage 541 B, Frage 546 A+, Frage 549 C, customer 2026-12-06 and 2026-12-07)

Non-burning moves are G0 rapids, so there is no Travel feed field. GRBL moves G0 at its own rapid rate (`$110` to `$112`) and acceleration (`$120` to `$122`), not at the job's F. The customer does not want to read these values by hand again and will not change his machine's acceleration (he says LightBurn does better with the same settings), so Curvyo reads them and uses them; it never writes them. It must work for every laser, not only his Ortur LM3 (GrblHAL 1.1f: `$110`=`$111`=20040, `$112`=600, `$120`=2000, `$121`=1800, `$122`=200).

6. Given a connector whose controller is a GRBL-family kind (GRBL, grblHAL), when the maker asks to read the settings and no job is running, then the connector sends `$$` and returns, where present, rapid rates `$110` to `$112`, accelerations `$120` to `$122`, max travel `$130` to `$132`, laser mode `$32` and max spindle `$30`; a value the controller does not report is absent, not zero. Test: the Ortur `$$` text above parses to exactly those rates and accelerations. **Amended 2026-12-21 by `specs/cac8-machine-follows-the-controller` (Frage 0bj4 B, Frage 5e5q A):** the profile is no longer filled by a read; the Motion group's "Read from machine" button is removed. The read request itself (criterion 26) stays and serves the Settings tab; what the controller reports shows as differences and is taken by **Take from machine**.
7. Given a connector whose controller kind is not GRBL-family (HPGL, GP-GL, fake) or no connector, when the read is requested, then the answer is "not available" without an error dialog and the profile is unchanged. Given a job is running, then the request is refused with that reason and nothing is sent to the controller.
8. The read is an additive, read-only request on the connector protocol (ADR 0127 or a new ADR, architect decides; the format of the protocol stays compatible) and writes no controller setting: the app sends no `$<n>=<v>` line, and the Machines tab has no edit control for a `$` setting.
9. Given a successful read (Frage 549 C), when it completes, then the machine profile's Rapid X and Y (mm/min), Acceleration X and Y (mm/s²), laser mode (`$32`), max power (`$30`) and work area X and Y (`$130` and `$131`, mm) are filled (Z moves are out of scope, so there are no Z fields; a reported `$112`, `$122` or `$132` is not stored). Each value is stored with its state, "read from the machine" or "entered by hand", and shows it. Rapid X/Y and Acceleration X/Y are machine profile fields (record format 9, ADR notes J17); laser mode, max power and work area are the profile's existing fields, and the architect's plan states how `$30` maps to the profile's max power unit. A Read from machine action sits next to them in the Machines tab. A hand-entered value stays editable, wins over a read one and is kept until the maker presses Read from machine again, which replaces every read value with the value read now. Without a connector nothing changes. **Amended 2026-12-21 by `specs/cac8-machine-follows-the-controller` (Frage 0bj4 B, Frage 5e5q A):** replaced: a read leaves the profile as it is; Rapid X and Y, Acceleration X and Y, laser mode, max power and the work area are taken on **Take from machine**, which marks them "From machine" as before.
10. Given a generated job, then every move to the start, between paths, to home and the return to origin at the end is written as G0 (no G1 for a non-burning move); burning moves keep their own F. The job time estimate and the preview timeline use the profile's Rapid fields (read or entered), otherwise the profile's max feed, and are labelled an estimate (criterion 21 for acceleration).

### Slice 3: Optimise across objects (Frage 542, customer 2026-12-06)

The customer wants optimisation as the default ("an easy way to beat LightBurn"): with two objects far apart in X it can be better to engrave them one after another, so the order is decided by length, not forced.

11. Given an Engrave operation, then it has an "Optimise" switch, ON by default; an older document reads as ON.
12. Given Optimise ON and several objects whose hatch lines lie on the same scan rows, when the job is generated, then the lines of all objects are emitted in one scan order (row by row across the operation, direction alternating when bidirectional) whenever its total travel is shorter than object by object; otherwise object by object; ties go to the one-sweep order.
13. Given Optimise OFF and Passes 1, then the job is object by object in the document order, byte-identical to today's (with Passes N greater than 1, criterion 16 changes the order).
14. Given either setting, then every point of every hatch line is covered exactly once, within 0.01 mm, and a Cut operation is unchanged (inside paths before the closed path that contains them, `job_order.rs`).
15. (Proposal, lead decision 2026-12-07, vetoable at the demo.) The preview shows the chosen order. In dynamic laser mode (M4), the time estimate with Optimise ON is lower or equal to OFF (tolerance 0) for a fixture of an outer and an inner shape in one Engrave operation, and for a solid fill without gaps (outer 100 x 100 mm, inner 40 x 40 mm, line spacing 0.1 mm). Measured in M4: solid fill 592.0 s ON and 592.0 s OFF. The Frage 556 fill measurement (590.7 s OFF, 639.8 s ON under answer A) was also M4 and is superseded by that M4 measurement under answer B. The M4 outer and inner fixture is not yet measured. In constant laser mode (M3) Optimise ON burns only at full speed with the run-up of Frage 547 A and Frage 556 B, and may therefore be slower than OFF, which burns unevenly at line ends: there the test prints both values and asserts nothing. Measured in M3: outer and inner shape 311.9 s ON against 217.8 s OFF; solid fill 846.3 s ON against 676.8 s OFF.

### Slice 4: Passes (Frage 543, customer 2026-12-06)

Passes is rarely needed for engraving, but when used everything is engraved N times: either each object N times, or, with Optimise ON, as the optimiser finds fastest (the same switch as Frage 542).

16. Given Passes N greater than 1 and Optimise OFF, when a job is generated, then each object is engraved N times in a row before the next, identical within 0.001 mm. This changes today's order for the Engrave kinds (today repeats the whole run per pass); Cut, Score, Cut-out and Image keep today's pass-major order.
17. Given Passes N greater than 1 and Optimise ON, then every burning path appears exactly N times in total, in the order the optimiser finds shortest (pass by pass across objects or object by object).
18. Given Passes 1 and Optimise OFF, then the job is byte-identical to today's; the UI shows the number the job uses; the preview and the time estimate count all N passes.

### Slice 5: Findings from the customer's job file (2026-12-06, Ortur LM3 `patches - Laser 1.gcode`, 116,026 lines, Engrave 1 + Cut 1, F20000, S800 burn, cut F1000 S1000)

Measured facts (not yet explained by slice 1's tool):

- 116,013 moves: 29,374 burn segments (23.7 m of burn, median length 0.557 mm, 40 % shorter than 0.5 mm), 28,883 G0 hops (75 m, median 1.2 mm), 57,756 S0 lead-in/lead-out G1 moves (64 m, every one exactly 1.111 mm: today's overscan formula at F20000, see below). Non-burning distance is about 6 times the burning distance.
- 36,636 reversals of the X direction within one scan line (burn run, lead-out, G0 back, lead-in of the next run).
- 4,266 distinct Y values with irregular steps (0.1, 0.014, 0.02, 0.063 mm ...): the scan lines of the objects are not on one common grid.
- The ideal time at constant feed is 606 s and ignores acceleration; on runs this short the machine never reaches 20000 mm/min.

Controller settings (customer's `$$`, read 2026-12-06, GrblHAL 1.1f, Ortur build). Derived from the settings, not yet from slice 1's report:

- Rapid rates `$110` = 20040 (X) and `$111` = 20040 (Y) mm/min. `$112` = 600 is the Z rate. The customer says the machine's maximum is 22000 mm/min.
- Accelerations `$120` = 2000 (X), `$121` = 1800 (Y), `$122` = 200 (Z) mm/s². Y is 1800, not 2000; the profile default of 2000 applies only when nothing was read.

Derived consequences (model: constant acceleration, rest at every reversal, no junction-deviation model):

- Reaching full speed needs v²/(2a) of run-up. At F20000 (333 mm/s) and a = 2000 mm/s² that is 27.8 mm, so a rest-to-rest run must be longer than about 55.6 mm (v²/a) to reach the programmed feed.
- Peak speed of a rest-to-rest run of length L is sqrt(a·L). For the 0.56 mm burn run that is about 2000 mm/min. The figure of about 2800 mm/min holds only if the head starts from rest and leaves the run at speed (sqrt(2aL)).
- The 1.111 mm lead is today's formula, not an assumed acceleration: Overscanning 2 % (the default) times v²/(2 × 1000 mm/s²) (`job_moves.rs` `run_out_um`, `RUN_OUT_ACCELERATION`) at v = 333 mm/s (F20000). Written as v²/(2a) that is a = 50,000 mm/s², 25 times the machine's 2000 mm/s². With 2000 mm/s², a 1.111 mm lead-in reaches only sqrt(2·2000·1.111) = about 4000 mm/min at the start of the burn.
- The median travel hop (1.2 mm, rest to rest) peaks at about 2900 mm/min. The 28,883 hops are limited by acceleration, so raising `$110`/`$111` (Frage 546 B) does not speed them up. A higher rapid rate only helps the long trips to home and to the start.
- The job time estimate in `job_timeline.rs` ignores acceleration, so it is wrong for this job.

Likely causes: the 1.111 mm lead on every short run (today's overscan formula, too short for 2000 mm/s²); a reversal at every gap instead of continuing forward at S0; scan lines of different objects not on a common Y grid (the last two still to confirm in slice 1's report).

Candidate fixes: merge runs on a line when the gap is short (continue forward at S0); a common Y grid across the operation; serpentine order across objects. Their criteria follow slice 1's report. Criteria 19 to 23 cover the acceleration part only.

Criteria 19 to 23 are Proposals (vetoable at the demo):

19. Given a machine profile, then it has Acceleration X and Y in mm/s², default 2000 each when nothing was read or entered; the value read from `$120`/`$121` or entered by hand is the one the job uses (criterion 9). Editing it writes no `$` line (criterion 8). For the Ortur read, X is 2000 and Y is 1800.
20. Given an Engrave hatch run with Optimise ON at feed F, then the overscan at each end of a piece (a chain of joined spans, ADR notes J6) depends on the laser mode (Frage 556 B). In constant mode (M3) it is min(v²/(2·a), 10 mm) along the row, with v = F/60 and a the directional Acceleration of the move (Frage 547 A); the Overscanning % field does not apply there and is greyed. In dynamic mode (M4) it is the short lead of today's formula, as with Optimise OFF: Overscanning % times v²/(2 × 1000 mm/s²), and the Overscanning % field applies and stays editable. A gap inside a piece gets no overscan. With Optimise OFF the Overscanning % of today's formula applies in both modes. Cut paths are unchanged. Test: at F20000 and a_X = 2000 in M3 each end is 10.00 mm; at F1000 it is 0.07 mm. In M4 at F20000 with Overscanning 2 % each end is 1.111 mm, and a change of the field changes it proportionally. Whether power follows speed cleanly in M4 during acceleration is confirmed by a burn test on the customer's machine at the demo (the basis of 556 B); if it does not, the M4 part of this criterion is reopened.
21. Given a job time estimate (Frage 548 A), then the estimate uses the planner model of ADR notes J2: each move's entry and exit speed follow from junction deviation 0.01 mm (GRBL's `$11`) in a backward and a forward pass; the job start and end are at rest, a Z move and an S change with laser mode off are stops, and each move is a trapezoid between its entry and exit speed. A move's acceleration is the per-axis projection as GRBL plans it: for the unit direction u of the move, a = min(a_X/|u_X|, a_Y/|u_Y|) over the axes the move moves in, so an axis-aligned move uses the acceleration of its axis alone. Rapid moves are capped at the rapid rate (criterion 10). Test: a 0.56 mm G1 along X at F20000, rest to rest, a = 2000 mm/s², takes 0.0335 s (tolerance 0.0005 s) against 0.0017 s at constant feed; a 0.56 mm G1 at 45 degrees (u = (0.7071, 0.7071)) with Ax 2000 and Ay 1800 mm/s², rest to rest, has a = about 2546 mm/s² and takes 0.0297 s (tolerance 0.0005 s); a 100 mm G0 at 20040 mm/min, rest to rest, takes 0.466 s (tolerance 0.005 s).
22. Given an Engrave operation whose median burn run, including its overscan, is shorter than v²/a (55.6 mm at F20000), then the operation shows a warning "effective feed about N mm/min", where N is the peak speed of the trapezoid over that run (criterion 21), rounded to 100 mm/min; the warning is hidden when the rounded N equals the Speed (UX notes LQ9). It is a warning on the operation, not a tip. Test: a 0.56 mm burn run at F20000 with the 10 mm overscan on each side (run length 20.56 mm) gives N = 12200. With the cap, a burn starts at about 12000 mm/min, still 60 % of the programmed feed; the cap trades overscan length for burn speed. In M4 the run length uses the short lead of criterion 20 instead of the 10 mm cap.
23. Criteria 13 and 18 ("byte-identical to today's", Optimise OFF and Passes 1) compare with the job as it was before this feature. Optimise OFF keeps the Overscanning % formula (Frage 547 A), so its output changes only where criterion 16 requires (Passes N greater than 1); with Optimise ON the output changes through criteria 11, 12 and 20.

24. (Proposal, benchmark against LightBurn; the customer: "LightBurn manages this even better with those settings, and I will not change the acceleration".) Given a synthetic patch sheet with the statistics of the customer's job (his file is not in the repo; the fixture is the patch sheet of ADR notes J11): two objects with hatch runs of 0.3 to 3 mm at line spacing 0.1 mm, their Y origins offset against the 0.1 mm grid (offsets such as 0.037 and 0.014 mm, as in his file), when the job is generated with Optimise OFF and with Optimise ON, then Optimise ON (a) has at least 80 percent fewer X reversals inside scan lines than OFF, (b) has at least 50 percent less estimated time (criterion 21) than OFF, (c) has no Y delta inside any scan line and no scan line off the common pitch, and (d) (Proposal, lead decision 2026-12-07, vetoable at the demo) has no G0 move between two runs of one object on a scan line; a handover from one object to another is allowed, at most objects minus one per pass (the planner may pick object by object when its estimate is lower, criterion 12). Measured in M4 on the patch sheet: 67.3 s ON against 646.4 s OFF (criterion 24 (b) is met there). The test prints the OFF and ON values of reversals, G0 moves, Y deltas, non-burning length, the non-burning/burning ratio and the estimated time. The ratio is printed, not asserted: one sweep crosses the gaps between objects. The architect's model for the customer's file gives 5.4 against 6 for the ratio and about 730 s against about 3,160 s for the time (ADR notes J2, J8). The thresholds in (a) and (b) are Proposals; slice 1's report on the real file may adjust them. The test runs with the Acceleration of the Ortur read (criterion 19) and with the default 2000.
25. Given the Ortur settings read through criterion 6, then the estimate of criterion 10 and 21 uses `$110`=20040 as rapid rate and 2000/1800 mm/s² as accelerations, and for a machine whose `$$` reports other values it uses those; the same test runs with a second, different `$$` text (a GRBL 1.1 answer without `$112`, `$122` and without grblHAL extras).

The Read request (architect notes J13 to J17; criteria 26 to 30 refine 6 to 8):

26. Given the connector protocol, then the read is one additive request `ReadSettings` answered `SettingsRead` with the controller's settings, or an error with code `WrongState`, `NotAvailable` or `NotRead`; the protocol version stays 1 and every earlier golden file is byte-identical. Test: the wire round trip of each message and of an error per code.
27. Given a connector older than the app, when the app sends `ReadSettings`, then the connector answers `UnknownType`, the connection stays open and the app shows "connector too old" next to Read from machine, without an error dialog; the profile is unchanged.
28. Given a job or a motion (jog, frame, focus, pulse, home) is running, or GRBL's last status is not Idle or Alarm, when a read is requested, then it is refused with `WrongState` naming the reason, and nothing is written to the controller. Given Idle, Receiving, Ready, Done or Alarm, the read is taken.
29. Given a read is in flight, when a second `ReadSettings` arrives, then it joins the first (no second `$$`) and gets the same answer; given the maker presses Read from machine again later, then a fresh `$$` is sent each time, never a cached answer.
30. Given a `$$` that ends in `error:<n>`, has no `$<n>=` line, has no `ok` within 5 s, or ends in a reset, alarm or lost link, then the answer is `NotRead` with a sentence naming the cause, the earlier values are kept and the profile is unchanged.

### Slice 3, added: stroke hatches join the same sweep (customer test 2026-12-07)

31. Given one Engrave operation with Optimise ON in which some objects burn their fill and one object is overridden to burn its **stroke** (`0166`, Burns Stroke), when the job is generated, then the stroke's hatch lines and the fill hatch lines of the other objects, which have the **same parameters** (interval, angle, feed, power, because they belong to one operation), are one set of lines on the common grid and are emitted in **one scan order** when criterion 12's cost pick chooses it (one sweep when its total travel is shorter, otherwise object by object). No span is dropped or merged, and the burnt length is identical with Optimise ON and OFF. Where a stroke outline overlaps the fill's rows, the object-by-object order can be cheaper and is then chosen. The stroke object is not engraved alone afterwards. Test: a fill rectangle and a stroked line object on the same scan rows; when the one-sweep order is chosen, the number of sweeps (a sweep is one row-by-row pass across the operation) is 1, every hatch point is covered exactly once within 0.01 mm (criterion 14), and the travel is at most that of the same two objects both as fills. The same holds for **Both** on one object (two hatches, no union, Frage 467 B of `0166`: they stay two sets of hatch units and join one sweep when criterion 12's cost pick chooses it). With Optimise OFF nothing changes (criterion 13). **Withdrawn for Optimise ON:** the builder's Proposal "path hatches sweep before stroke hatches (Frage 467 B)"; with Optimise OFF the order of `0166` stays.

## Out of scope

- S-curve moves, corner blending and any "smoothing" algorithm. The estimate with acceleration (ADR notes J2, junction deviation 0.01 mm, Frage 548) and the overscan length (criteria 19 to 23) are in scope, because the controller settings show that acceleration limits this job.
- Writing or changing any controller `$` setting from Curvyo (Frage 546 answered A+: read only, the customer will not change his acceleration; writing would change 0127's scope).
- Reading settings from non-GRBL controllers (HPGL, GP-GL, fake): "not available" only.
- Other machine families (plotter, embroidery, CNC), their travel stays as is.
- Z or focus moves.

## Open questions (all have defaults; none blocks slice 1 except the data)

**Frage 540 (LASER-JITTER-DATA): Send me the G-code export and your `$$` settings.** Only a request, no options: the exported G-code file of the job that jittered (and of the same job after any change you try) and the output of `$$` from the controller (acceleration `$120`/`$121`, max rates `$110`/`$111`, steps per mm `$100`/`$101`, junction deviation `$11`, laser mode `$32`). Without them slice 5 is a guess. Also send, in the same message: the real run time of the job `patches - Laser 1` in minutes (it checks the time model, about 3,160 s estimated at the machine's `$120`/`$121`); the controller's answer to `$I` (its `[OPT:...]` line gives the planner and receive buffer sizes); and whether the laser is connected by USB serial or Wi-Fi. The serial line rate may limit the job: scan rows of 0.6 mm segments at 333 mm/s ask for about 550 G-code lines per second, while a 115200 baud serial line carries about 450 lines of that length per second, so on short runs the head may wait for the line (finding 6 in `adrs.md`).

**Frage 541 (LASER-TRAVEL), answered B (2026-12-06):** G0 rapids at the controller's own rate; no Travel feed field.

**Frage 542 (LASER-ORDER), answered (2026-12-06):** not automatic only: an "Optimise" switch on the Engrave operation, ON by default.

**Frage 543 (LASER-REPEAT), answered (2026-12-06):** Passes is rarely needed for engraving; everything is engraved N times, each object N times or as the optimiser decides (same switch as 542).

**Frage 546 (CONTROLLER-SETTINGS), answered A+ (2026-12-07):** the connector reads the controller's `$` settings and Curvyo uses them (the customer does not want to read values by hand again); writing them stays out of scope. Works for every GRBL-family controller the connector drives; other kinds report "not available".

**Frage 547 (OVERSCAN-ON), answered A (customer, 2026-12-07): How long is the overscan at the ends of a joined run with Optimise ON?**

A: the run-up the machine needs, v²/(2a) from the profile's Acceleration, at most 10 mm. The Overscanning % field then applies only with Optimise OFF.

B: the Overscanning % of that run-up in both modes. 2 % gives about 0.6 mm at F20000 and 2000 mm/s², too short to reach speed.

C: A with a 5 mm cap. Less overscan and a little faster overall, but the burn starts at about 140 mm/s instead of about 200 mm/s.

Recommendation was A.

**Frage 548 (ESTIMATE-ACCEL), answered A (customer, 2026-12-07): Should the time estimate include acceleration?**

A: yes, the controller's way of braking and speeding up from the profile's Acceleration X and Y, with the planner model of ADR notes J2. Every estimate gets longer and closer to the real run.

B: keep constant feed. Optimise then shows no time gain in the estimate even where the machine runs much faster; criterion 15 and the time check of criterion 24 would show no difference, and criteria 21 and 22 do not apply.

Recommendation was A; the customer answered A.

**Frage 549 (READ-SCOPE), answered C (customer, 2026-12-07): What does Read from machine fill in the profile?** Answer C: Read from machine fills Rapid X/Y and Acceleration X/Y, laser mode `$32`, max power `$30` and the work area from `$130`/`$131`; each value is marked read from the machine; a hand edit wins until the next Read (criterion 9). The options below are kept as the record of the question.

A: only Rapid X/Y and Acceleration X/Y (criterion 9). Laser mode `$32`, max power `$30` and the travel `$130` to `$132` are read and may be shown, but the profile keeps its own values.

B: also laser mode `$32` and max power `$30`.

C: B and the work area from the travel.

Recommendation: A (those three already have their own meaning in the profile and the work area, and a wrong `$30` would change every power). Default if unanswered: A.

**Frage 556 (OVERSCAN-DYNAMIC), answered B (customer, 2026-12-07): How long is the overscan at the ends of a joined run with Optimise ON on a machine in dynamic laser mode (M4)?**

Context: Frage 547 A is built. With Optimise ON the overscan at each end of a joined run is min(v²/(2a), 10 mm) in every laser mode. Measured on a solid fill without gaps (outer 100 x 100 mm and inner 40 x 40 mm, line spacing 0.1 mm): Optimise OFF 590.7 s, Optimise ON 639.8 s, that is 8.3 % slower. Criterion 15 (Optimise ON never slower than OFF) was therefore not met under A on fills without gaps. Criterion 20 was written for A; it is now split by mode (answer B).

A: the overscan is v²/(2a) capped at 10 mm in every laser mode, as answered in 547 A.

B: with M4 only the short lead as with Optimise OFF (the Overscanning % of today's formula); the 10 mm rule applies only in constant mode (M3).

**Answer B (customer, 2026-12-07):** with Optimise ON in M4 the overscan at line ends is the short lead as with Optimise OFF; the Overscanning % field applies there and stays editable. The 10 mm rule (547 A) applies only in constant mode (M3). Criterion 20 is split by laser mode; criterion 15 asserts M4 fills and only prints M3 (Proposal, 2026-12-07).

Basis, not yet proven: in M4 the laser power follows the speed, so the run-up needs no long lead. Confirmed by a burn test on the customer's machine at the demo (product owner's note; vetoable there).

Recommendation was B (Proposal); the customer answered B. The default A no longer applies.

## UX notes

See `ux-notes.md` (ux-engineer, 2026-12-07): the Motion group with Read from machine and the state of each value, the Optimise toggle, Overscanning greyed with Optimise ON in M3 only (Frage 556 B; `ux-notes.md` LQ notes to be updated by ux-engineer), the effective-feed line, Passes, no analysis panel; Proposals LQ1 to LQ12 (vetoable at the demo), mismatches M1 to M6 reconciled in this spec (M1: criterion 9 without Z; M2: criterion 9 stores each value with its state; M6: criterion 22 hidden when N rounds to the Speed).

## Links

Requirements: R-MFG-LASER-001, R-MFG-LASER-005, R-MFG-LASER-003  PR: none yet
