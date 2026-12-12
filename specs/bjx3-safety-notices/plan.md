# Plan: bjx3 safety notices, slices 1 to 4

Branch `story/machine-maintenance-heads-notices` (shared with `zxzg` and `qg91`). Slice 1 only: criteria 1 to 15.
Texts verbatim from `specification.md`. Fragen: zbq9 B, 6aa3 A, gnxz A, cqw4 A; ph9z: every machine has a connector.

## Format and storage

- **No format change.** `format_version` stays 110 (the branch ships as one number, `qg91` took it); this story adds nothing to the project file, a record or the library (ADR notes S2).
- **The tick** lives in the webview's `localStorage`, key `curvyo.safety-notices`, value `{"laser": <text version>}`; unreadable or damaged storage shows the notice. The switch removes or writes the entry. Never in `.curvyo`, records or the library (criterion 8).

## Deviation from `adrs.md` S1 (reason: UX notes SUX2, no consequence lines)

`Hazard { word, text }` instead of `{ word, consequence, lines }`; `Notice` gains `heading`; the shape test follows criterion 9 (word, at most 70 characters, at most 8 lines).

## Tasks (build order)

- [x] **T1 core** (criteria 5, 7, 9, 11): `curvyo-library-core/src/safety_notice.rs` with `notice(Family)`, `shows(Family, Option<u32>)`, the laser text and its two fixed lines. Tests first: show rule, older tick, shape of the list, pinned `(version, sha256)` of the text.
- [x] **T2 wasm** (criteria 1, 13): free exports `safety_notices_json()` (every family with a text: key, heading, version, hazards, closing) and `safety_notice_shows(family, ticked)`; `family` on the Send button view (data, so no shell source names a family). Tests: JSON shape in Rust, `send.family` of a laser page.
- [x] **T3 frontend logic** (criteria 5 to 8, 11, 14, 15): `lib/safetyNotices.ts` (decode, guarded storage, tick, clear), `sendArm.ts` gains the "notice due" input (open the checklist instead of arming; no timeout). Tests first in `frontend/tests/acceptance_bjx3_safety.test.ts`.
- [x] **T4 frontend UI** (criteria 1 to 4, 9, 10, 12, 13, 14): `SafetyChecklist` block, wired in `OutputGroup`/`SendToMachine` (replaces the Export and Send row, Cancel focused, 400 ms guard, close triggers), Safety notices section at the end of the Machines tab with the switch and read-only view. SSR render tests for structure and accessibility.
- [x] **T5 docs**: `docs/design-system.md` rows (Inline confirm Checklist variant, Machines tab Safety notices).

## Slices 2 to 4 (criteria 16 to 38; branch `story/machine-followups-hooks`)

Frage 9qv9 A: no Embroidery text, block or row. Frame covers the Start waits for `0140`. Plotter "Fixing" line uses the wording of `ux-notes.md` SUX15 (the spec's draft is ambiguous). No format change, no dependency.

- [ ] **T6 core** (criteria 25, 27, 32, 34, 37): `CNC` and `PLOTTER` texts, `NOTICE_ORDER` (Laser, CNC, Plotter), pins, the enumeration and shape test over every family, per-family tick independence. Tests first.
- [ ] **T7 wasm** (criteria 29, 34, 35, 37): `safety_notices_json` iterates `NOTICE_ORDER`; test of order and the absence of embroidery; `shows` over the wire for cnc and cutter.
- [ ] **T8 frontend logic** (criteria 16 to 24): pure rules in `lib/safetyStart.ts` (which presses open the checklist; once-per-mode pulse memory), tests first in `tests/acceptance_bjx3_safety_starts.test.ts`.
- [ ] **T9 frontend UI** (criteria 16 to 24, 26, 28, 33): `SafetyChecklist` gains `action`, `sentence`, Cancel 76 px; footer variant in `MachineControls` (Start, Start after Stop, owner's Confirm start, jog pad and Frame row not rendered, two waiting rows); Restart from line as one block in `JobList`; Focus point pulse once per mode.
- [ ] **T10 Machines tab** (criteria 29, 34): rows in the JSON order (fixed Laser, CNC, Plotter), family word "Plotter" for `cutter`.
- Not automated: the 1080 px fit (UX measurement), the in-browser look.

## Validation

Rust: `cargo nextest run --workspace -E 'package(curvyo-library-core) | package(curvyo-editor-wasm)'`. Frontend: `npm test` (SSR renders, storage with a fake), `npx tsc -b --noEmit`, `npx oxlint`. The 1080 px fit (criterion 9) is a UX measurement, not automated.
