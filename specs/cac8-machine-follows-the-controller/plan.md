# Plan for cac8: Machine follows the controller (slices 1 and 2, one PR)

Implementer, 2026-12-21. Branch `story/machine-follows-controller`. Criteria are the numbers of
`specification.md` (C1 to C16); MS1 to MS6 are the notes in `adrs.md`, UX 1 to 14 those of
`ux-notes.md`. Customer decisions: Frage 0bj4 B and Frage 5e5q A (LASER-FILL). Slices 3 and 4 are
not built.

## Affected crates/modules
- `curvyo-laser-core`: `machine_profile_read.rs` (take and differences), `machine_profile.rs`
  (`travel_taken`), `machine_profile_file*` (record format 16), `machine_profiles.rs`.
- `curvyo-cnc-core`: new `machine_read.rs` (take and differences), `profile.rs`
  (`travel_taken`), `profile_file.rs` (record format 20).
- `curvyo-document-core`, `curvyo-ui-core`: `ProfileChange::UseMachineSize` becomes
  `TakeFromMachine` (history name "Take from machine"; the old label stays readable in old
  histories).
- `curvyo-editor-wasm`: `machines/take.rs` (the block's JSON and both Take paths), `take_subject.rs`, `difference_rows.rs`, `read_input.rs` (split out in the review fixes), `machines/undo.rs`
  (`machine_step` can carry the page write), `machine_pane/settings_api.rs` (fill removed),
  `machines/connection.rs`, `manufacturing/machine.rs`, `machines/values.rs` (removals),
  `wasm_machines.rs`.
- `frontend`: `MachineDifferences.tsx` (new), `MachinesTab.tsx` (page group), `SettingsTab.tsx`,
  `MachineBody.tsx`, `MotionGroup.tsx`, `useWorkbenches.ts`, a small announcer for the one live
  region; `docs/design-system.md`.
- Specs: dated amendment lines in `3q0n` (S1-C12), `0131` (1, 2, 4), `0174` (6, Read button).

## Tasks
Core (Rust, tests first)
- [x] 1. Laser: `travel_taken` on `MachineProfile` (never on `ProfileValues`), `ReadField` gains
  `TravelX`/`TravelY` (never stored as marks), `take_from_machine` (renamed `take_read`) with the
  rule following/own/capped, `differences` built from the take on a clone (C2, C3, C6).
- [x] 2. Laser record format 16 `travel_taken_mm`, written only when set, damaged below 16;
  goldens `format15_*` unchanged, new `format16_travel_taken.json` (C11).
- [x] 3. CNC: `machine_read.rs` with `CncRead`, `CncField`, `take_from_machine`, `differences`
  (work area, travel X/Y, Z travel with its safe/change cascade, rates, accelerations, `$30`
  as spindle max kept at or above the minimum, family ranges 10 to 5,000 and 1 to 1,000 mm)
  (C2, C3, C6). Test: take, write, read back is `Ok`.
- [x] 4. CNC record format 20 `travel_taken_mm`, goldens: a format 19 record loads, a format 20
  record round-trips (C11).
- [x] 5. The customer's case as tests in both families: 400 x 400 mm page, travel 300 mm, "Work
  area 400 x 400 -> 300 x 400 mm", one Take clears it (C3, C12).

Session and app (Rust)
- [x] 6. `machines/take.rs`: `differences_json` for the active page and for a machine id from the
  controller's settings JSON (`ControllerSettings` of `Welcome`), rows with name, Curvyo text,
  machine text, spoken text (UX 2.1, 14); no read at connect, nothing changes (C1, C7).
- [x] 7. Take on the page (laser and CNC): page copy and user record in one step "Take from
  machine"; Undo restores page and record; no byte sent; objects outside untouched (C4, C5, C8).
- [x] 8. Take on a record from the Settings tab: the page path when the active page uses the
  machine, else the record in one step and the existing "Update pages" offer (C4).
- [x] 9. Settings write and re-read feed the same differences; Read and Write no longer change
  the profile; `3q0n` S1-C12 test replaced (C12 to C16, C11).
- [x] 10. Removals (UX 9, MS5): `read_machine_of`, `use_machine_size_of`, `machine_size_offer_of`,
  `machine_size_reported_of`, `Session::use_machine_size`, `machine_size_offer`,
  `machine_size_reported`, laser-core `machine_size_offer`, `fill_json` and its two calls, the
  `"work_area"` and `"read_from_machine"` arms of `edit_laser`; their tests ported or replaced.

Frontend
- [x] 11. `MachineDifferences` in the page's Machine group and the Settings tab; kept 28 px place,
  focus, `aria`, one app-level live region, member and owner (UX 1 to 8).
- [x] 12. Remove `MachineSizeOffer`, `readFromMachine.ts`, the Read from machine button, `sizeApi`;
  design-system rows (UX 9, 13).
- [x] 13. One frontend test per behaviour.

Docs
- [x] 14. Amendment lines in `3q0n`, `0131`, `0174`; spec Status stays "In progress" until the PR.

## Where the code differs from spec, ADR or UX notes (stop-and-report list)
1. MS1 keeps the last `ControllerSettings` per machine in the session. The link store of the app
   already holds them (it is fed by `Welcome`, which the connector pushes after every read and
   write), and 0131 passed them per call. The differences are therefore a pure function of the
   session and the settings passed in on each render: no second copy, no new message, same
   behaviour. Deviation from MS1's wording, not from a criterion.
2. MS5 says "a new arm in `edit_cnc`". `edit_cnc` returns `CncValues`, which are copied to the
   page and compared by `differs`; the remembered travel must stay on the record. CNC Take is its
   own path (`machines/take.rs`).
3. MS2 says "no shared type". Each family has its own `Amount` and `Field`; nothing is shared.
4. C14 is a regression of the existing push; tested through the pure differences from the
   `Welcome` settings, the connector side is not rebuilt.
5. The Operations footer's warning lines stay; the history label `use_machine_size` stays readable in
   the name tables for steps of older documents, but is no longer written.
6. Criterion 5 (objects outside a smaller area stay untouched) holds by construction: the take
   writes the page copy and size only, with the objects carried as a resize does; the review fixes
   added a session test (object count) and core tests that a travel take changes only the size,
   the travel taken and the mark.

## Review fixes (2026-12-21: tester, architect, UX)
- [x] R1 (A1) Safe height and Change height rows when a smaller Z travel moves them; (A2) damaged
  travel tests really damage `travel_taken_mm`; (A3) a refused page write makes no step and puts
  the records back, `take_from_machine_of` is false; (A4) `CncRead` holds unit types, no
  `Deserialize`; (A5) `take.rs` split, laser `differences` split; (A6) `lengths_apart`,
  `sizes_apart`, `area_after` once in `curvyo-document-core`; (A7) dead leftovers; (A8) `Axis`
  enum for rates and accelerations; (A9) notes in `adrs.md` and the spec.
- [x] R2 (U1) the reader bootstraps the link; (U2) the block above the state row; (U3) live line
  keyed by profile and place, cleared when a field leaves; (U4) `ml-auto`, `whitespace-nowrap`;
  (U5) focus only after a change, `spoken` is the value text from Rust.
- [x] R3 Tester gaps as session tests: objects outside, read changes nothing, report after a
  write, several rows, Settings tab path, built-in copy, only the record is written.

## Validation
Per-crate nextest after each commit; goldens for the two record formats; frontend tests; wasm32
check of the two core crates; browser check against the virtual GRBL
(`docs/guides/connector-without-a-machine.md`) is the lead's.
