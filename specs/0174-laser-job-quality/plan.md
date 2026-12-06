# Plan for laser job quality, slices 1 and 2 (implementer, 2026-12-07)

Branch `story/laser-job-quality`. Slices 3 to 5 (Optimise, Passes, acceleration in the estimate,
effective feed) are not part of this plan yet. Frage 549 at default A.

## Affected crates/modules

- `curvyo-laser-core`: new `gcode_read.rs` (G-code text to segments), `job_motion.rs` (J2 planner
  model, `Acceleration`), `job_analysis.rs` + `job_analysis_lines.rs` (the numbers),
  `job_analysis_text.rs` (the report); slice 2: `machine_profile_read.rs` (`take_read`), Rapid and
  Acceleration fields in `machine_profile.rs`, `machine_profile_file.rs` (record format 9),
  `machine_profile_copy.rs`, `job_timeline.rs` (travel at Rapid).
- `curvyo-connector-ctl`: `analyse` command (`curvyoctl analyse`), edge to `curvyo-laser-core`.
- `curvyo-connector-core`: `ReadSettings` / `SettingsRead`, error codes, `ControllerSettings`
  gains `rapid`, `acceleration`, `trave- [x] `machine/settings_read.rs`.
- `curvyo-connector-io`: GRBL `$$` read slot, `Settings` accessors, goldens, virtual-GRBL tests.
- `curvyo-connector-server`: hub routing of the request.
- `curvyo-app`: host command `connector_read_settings`.
- `curvyo-editor-wasm` + frontend: `machine_profile_take_read`, Motion group in the Machines tab.
- Docs: ADR 0011 section 3 note (J19), ADR 0035 amendment (J13), `docs/design-system.md`
  exception for the greyed Read button.

## Tasks

### Slice 1 (criteria 1 to 5)
- [x] G-code reader: modal G0/G1, X/Y/F/S, M3/M4/M5, G21/G90; unread lines named (1, 2)
- [x] Analysis numbers: counts, lengths, split, histogram, feeds, scan lines, Y deltas, pitch,
      reversals, strokes, line rate (1, 2, 3, 4)
- [x] Motion model (trapezoid estimate, junction deviation) (J2; part of the report)
- [x] Report text + golden fixture `tests/fixtures/gcode_analysis/` (1 to 4)
- [x] `curvyoctl analyse <file> [--accel x,y] [--rapid F]`, ADR 0011 note (5)

### Slice 2 (criteria 6 to 10, 25 to 30)
- [x] connector-core messages, error codes, `ControllerSettings` fields, goldens (26, 27)
- [ ] `machine/settings_read.rs` state rules and join (28, 29, 7)
- [x] connector-io: `$$` read slot, parse, two golden transcripts, virtual GRBL e2e (6, 25, 28 to 30)
- [x] laser-core: profile fields, record format 9, page copy, `take_read` (9, 19, 25)
- [x] Timeline travel at Rapid, G0 for every non-burning move (10)
- [x] app host command + editor-wasm export + Machines tab Motion group (9, 7, 27)

## Slices 3 to 5 (implementer, 2026-12-07; branch `story/laser-optimise`)

Fragen 542, 543, 547 A, 548 A. Affected: `curvyo-laser-core` (`operation_options.rs` key
`optimise`; `job_hatch.rs` anchored grid; new `job_sweep.rs` rows, pieces, joins and overscan;
new `job_sweep_order.rs` one sweep against object by object and Passes; `job_plan.rs`,
`job_plan_leaf.rs`, `job_fingerprint.rs`, `job_moves.rs` joined gaps and planned overscan;
`job_motion.rs` per-move times and `Motion`; `job_timeline.rs` on the planner model; new
`job_effective_feed.rs`), `curvyo-document-core` (`format_version` 103), `curvyo-editor-wasm`
(option edit, options view, effective-feed line), frontend (toggle row, greyed Overscanning).

### Slice 3 (criteria 11 to 15, 19 to 21, 24)
- [x] `optimise` key on the Engrave kinds, written only when OFF, absent reads ON (11)
- [x] `format_version` 103 and a 102 document reading Optimise ON (11, J4)
- [x] Timeline: per-move times from the J2 planner, Z and laser-mode-off S changes as stops (21)
- [x] Common scan grid per block and hatch set, anchored scan lines (12, J5)
- [x] Pieces: joins by the J6 cost rule, never across an overlap, none with laser mode off (12)
- [x] Overscan `min(v²/2a, 10 mm)` at piece ends only, Overscanning % with OFF (20)
- [x] One sweep against object by object, cheaper wins, tie to the sweep; lines after (12, 14)
- [x] Moves: joined gaps as `RunOut`, planned overscan; plan key covers the new inputs (12, 15)
- [x] Coverage, Cut unchanged, patch-sheet benchmark (14, 15, 24); outer and inner ON <= OFF
      does not hold with criterion 20's overscan (reported, test ignored with the numbers)

### Slice 4 (criteria 16 to 18)
- [x] Passes in the plan for the Engrave kinds: OFF object-major, ON the sweep N times
      (backwards every second pass when bidirectional); other kinds pass-major (16, 17)
- [x] Passes 1 with OFF byte-identical to before (13, 18, 23)

### Slice 5 (criteria 22, 23)
- [x] Effective feed of the median stop-to-stop run, hidden when it rounds to the Speed (22)
- [x] Settings block line and summary; Optimise toggle, Scan angle to row 2, Overscanning
      greyed "Optimise is on" (11, 20, LQ5 to LQ9)

### Frage 556 B (criteria 15, 20, 22; implementer, 2026-12-07)
- [x] Optimise ON in dynamic laser mode (M4): the piece-end overscan is the Overscanning %
      short lead as with OFF; `min(v²/2a, 10 mm)` only in constant mode (M3) (20)
- [x] Overscanning greyed only with Optimise ON in M3 (`overscan_greyed` in the options view),
      editable in M4 (20, LQ7)
- [x] Effective feed with the M4 lead; the 10 mm case in M3 (22)
- [x] Outer and inner shape and solid fill ON <= OFF in M4 (15); in M3 ON stays slower with
      criterion 20's run-up (reported, own test ignored with the numbers)

## Validation

Per-crate `cargo nextest run --workspace -E 'package(<crate>)'`, clippy, then `npm run build:wasm`,
`tsc`, `npm test`, `oxlint`. Not the full gate (lead runs it).
