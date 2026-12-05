# Laser job quality: a calm engrave, a Travel feed and one sweep across objects

Status: Draft (slice 1 is Ready as soon as Frage 540 is answered; the fix slices wait for its numbers)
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
| 2 | Travel feed per machine profile, used for every non-burning move | 6 to 10 |
| 3 | Engrave across objects: one scan order for all hatch lines of an operation | 11 to 15 |
| 4 | Passes: what the customer expects of a repeat, tested | 16 to 18 |
| 5 | Jitter fixes chosen from slice 1's numbers (criteria written after the data) | open |

## Acceptance criteria

### Slice 1: Job analysis (diagnosis first)

1. Given an exported GRBL G-code file, when it is analysed, then the report lists: count of moves (G0 and G1), count of burning moves (laser on), count of travel moves, total burn length and total travel length in mm, and the burn/travel split in percent of path length.
2. The report has a segment-length histogram of burning moves with fixed bins (below 0.05, 0.05 to 0.1, 0.1 to 0.5, 0.5 to 1, 1 to 5, above 5 mm) and the share of moves in each bin.
3. For hatch (scan) lines the report lists, per scan line, the Y at its start and end and the largest Y delta inside the line (mm); it names the number of scan lines whose Y delta exceeds 0.005 mm and the line pitch the rest agree on (tolerance 0.005 mm).
4. The report lists the feed words used (F values) with their counts and the extreme feeds, so a travel at 22000 next to a burn at 20000 is visible.
5. The analysis is a documented command (`curvyo-ctl`, ADR 0071) that reads a file and prints the report as text; it runs on the customer's file from this job, and the numbers are put into this spec before slice 5 is written. It changes nothing in the document or the job.

### Slice 2: Travel feed (Frage 541, A)

6. Given a machine profile, then it has a Travel feed field in mm/min whose default is the profile's max feed, so a profile that never touches it behaves exactly as today.
7. Given a Travel feed below the max feed, when a job is generated, then every non-burning move (to the start, between paths, to home, the return to origin at the end) is written at the Travel feed; burning moves keep their own feed.
8. The job time estimate and the preview timeline use the Travel feed for those moves (`job_timeline.rs`), within 1 percent of the sum of length divided by feed.
9. The Travel feed is capped by the max feed (a larger entry is limited, with the usual limit notice) and is at least 1 mm/min.
10. The field is stored in the machine profile record with the format change the architect names; an older document reads as Travel feed = max feed.

### Slice 3: Engrave across objects (Frage 542, A)

11. Given one Engrave operation holding several objects whose hatch lines lie on the same scan rows, when the job is generated, then the lines of all objects are emitted in one scan order (row by row across the operation, direction alternating when bidirectional), not object by object.
12. Given the same, then the burnt result equals the object-by-object result: every point of every hatch line is covered exactly once, within 0.01 mm.
13. Given a Cut operation, then nothing changes: inside paths still run before the closed path that contains them (`job_order.rs`).
14. Given objects that do not share scan rows (far apart in Y), then the order may stay object by object when that is shorter; the rule is the shorter total travel of the two orders, ties to the one-sweep order.
15. The job preview shows the new order, and the time estimate (criterion 8) is lower or equal for a fixture of an outer and an inner shape in one Engrave operation (tolerance 0).

### Slice 4: Passes (Frage 543, A)

16. Given an operation with Passes N greater than 1, when a job is generated, then the operation's burning paths appear N times in the job, identical to each other within 0.001 mm, in the order of pass 1 completely, then pass 2, and so on (A: whole operation per pass).
17. Given Passes 1, then the job is byte-identical to today's.
18. The UI field for Passes shows the number the job uses; the preview and the time estimate count all N passes.

## Out of scope

- Acceleration planning, a "smoothing" or corner blending algorithm, S-curve moves: not before slice 1's numbers show they are the cause.
- Changing the controller's `$$` settings from Curvyo (the app only reads them, Frage 540).
- Other machine families (plotter, embroidery, CNC), their travel stays as is.
- Z or focus moves.

## Open questions (all have defaults; none blocks slice 1 except the data)

**Frage 540 (LASER-JITTER-DATA): Send me the G-code export and your `$$` settings.** Only a request, no options: the exported G-code file of the job that jittered (and of the same job after any change you try) and the output of `$$` from the controller (acceleration `$120`/`$121`, max rates `$110`/`$111`, steps per mm `$100`/`$101`, junction deviation `$11`, laser mode `$32`). Without them slice 5 is a guess.

**Frage 541 (LASER-TRAVEL): How are non-burning moves written?** A: an own Travel feed field per machine profile, written as G1 (recommended, default); B: G0 rapids at the controller's own rate (no number in Curvyo; the speed then depends on `$110`/`$111`, and the preview time becomes an estimate).

**Frage 542 (LASER-ORDER): When are several objects engraved in one sweep?** A: automatic, Curvyo decides per operation: all hatch lines of the operation in one scan order across objects, inside-before-outside only for cuts (recommended, default); B: a switch "Across objects" on the operation.

**Frage 543 (LASER-REPEAT): What does Passes mean?** A: the operation's Passes repeats the whole operation N times (default); B: the repeat is per object (each object N times before the next). If unclear: what exactly did you do (field, value, what the job and the machine did)? Today's code already repeats the paths of an operation run (see above), so slice 4 first reproduces what you saw.

## UX notes

(ux-engineer, before slice 2 is Ready: the Travel feed field in the machine profile, the analysis report as a panel or only `curvyo-ctl`.)

## Links

Requirements: R-MFG-LASER-001, R-MFG-LASER-005, R-MFG-LASER-003  PR: none yet
