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

## Validation

Per-crate `cargo nextest run --workspace -E 'package(<crate>)'`, clippy, then `npm run build:wasm`,
`tsc`, `npm test`, `oxlint`. Not the full gate (lead runs it).
