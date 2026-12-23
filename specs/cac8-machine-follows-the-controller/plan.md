# Plan for cac8: Machine follows the controller (slices 1 and 2 merged in PR #735; slice 3 below)

Implementer. Slices 1 and 2: 2026-12-21, branch `story/machine-follows-controller` (merged). Slice 3:
2026-12-23, branch `story/continue-job-and-machine-database`. Criteria are the numbers of
`specification.md` (C1 to C16 for slices 1 and 2, C17 to C20 and C29 to C34 for slice 3); MS1 to MS17
are the notes in `adrs.md`, UX 1 to 14 and 10 those of `ux-notes.md`. Customer decisions: Frage 0bj4 B,
Frage 5e5q A (LASER-FILL), Frage s0vx A (DB-PICK) and Frage sd6m A (DB-PIN). Slice 4 is not built.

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
   already holds them (it is fed by `Welcome`, which the connector pushes after every read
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

# Slice 3: Pick a machine from the database (criteria 17 to 20 and 29 to 34)

Implementer, 2026-12-23. Data: `curvyo/machine-database` commit `71ac7d9` (53 entries), read with git
into the scratchpad and vendored; `PIN` reads `tag = "v1"` with that commit (Frage sd6m A, taken with `--archive`; the script
writes `main` for any ref that is not a `vN` tag, **Proposal**). The tag `v1` exists on the data repository at that commit
(2026-12-24); the job `machine-database-pin` is green once the pushed tree matches.

## Affected crates/modules
- `curvyo-connector-core`: `machine-database/` (copy and `PIN`), `src/machine_db/` (`mod.rs`, `entry.rs`,
  `variants.rs`, generated `entries.rs`), `toml` dependency (already locked), tests and bad-entry fixtures.
- `curvyo-laser-core`, `curvyo-cnc-core`: `machine_db_profile.rs` (`profile_from`, `output_format_of`,
  `pick_state`), a normal dependency on `curvyo-connector-core`, goldens in `tests/fixtures/machine_db/`.
- `curvyo-editor-wasm`: `session/machines/database.rs` (listing, the two picks, vendor settings rows),
  `hidden.rs` (`new_own_machine`), `undo.rs` (`machine_step_adding_page`), `manufacturing/commands.rs`
  `cnc/commands.rs` (`add_*_page_in`), `wasm_machines.rs`.
- `frontend`: `components/workbench/MachinePick.tsx` (new), `MachinesTab.tsx`, `panel/AddPageGroup.tsx`,
  `InlinePickList.tsx` (opt-in props only), `hooks/useWorkbenches.ts`, `lib/machinesView.ts`;
  `docs/design-system.md` row "Machine pick (cac8)".
- Scripts and CI: `scripts/update_machine_database.py` and its test, `scripts/check_docs.py` (two checks, the
  copy exempt from the link check), `.github/workflows/ci.yml` (job `machine-database-pin`), `docs.yml`,
  `renovate.json`, `.gitattributes` (`-text` for the copy).
- Docs: amendment lines in ADR 5wxg and qhxy (already dated 2026-12-22), spec Status stays "In progress".

## Tasks
Data and scripts
- [x] 1. `scripts/update_machine_database.py` with `--archive`/`--commit` for offline runs, `--check`, its test
  `scripts/test_update_machine_database.py` (hash, `entries.rs` text, update then check, a hand edit fails)
  (C29).
- [x] 2. Vendor commit `71ac7d9` through it; `.gitattributes` `-text` (C29).

Core (Rust, tests first)
- [x] 3. `connector-core` `machine_db`: `entry.rs` parser with one bad-entry fixture per rule, `variants.rs`
  expansion, `load()`; tests `the_entry_list_matches_the_folder`, `the_pin_hash_matches_the_copy`,
  `every_vendored_entry_parses`, `expansion_matches_the_release_script` (C30, C32).
- [x] 4. `laser-core` and `cnc-core` `machine_db_profile.rs`: `profile_from`, `output_format_of`, `pick_state`,
  `every_entry_loads_into_a_valid_profile`, goldens laser, laser with variants, CNC, the per-entry "not taken"
  report test (C17, C19, C30, C32, C34).

Session (Rust)
- [x] 5. `database_listing` and its golden `machine_db_listing.txt`; `an_entry_that_cannot_be_read_is_listed_with_its_field`
  (C17, C33, C34).
- [x] 6. `new_own_machine` split from `add_machine`; `add_machine_from_database` (one step "Add machine", no page
  change); vendor `$n` values as Settings-tab edits (C18, C20, MS16).
- [x] 7. `machine_step_adding_page`, `add_laser_page_in`, `add_cnc_page_in`, `add_page_with_database_machine`: one
  step, one undo; refused page leaves nothing (C18).
- [x] 8. `a_pick_changes_no_reported_value` (C20), a connected pick shows controller differences (C19).
- [x] 9. wasm bindings: listing, choice line, the two picks.

Frontend
- [x] 10. `MachinePick` (search, grouped two-line rows, unavailable rows with their reason, variant box, release
  line), opt-in props in `InlinePickList`; Machines tab Add machine and Add page group Add machine (C17, C32,
  C33); one test per behaviour.
- [x] 11. Design-system rows (UX 13).

Checks
- [x] 12. `check_docs.py` checks (repository URL outside the allowed places, LightBurn and Fusion file names) with
  self-tests (C31); CI job `machine-database-pin`, Renovate rule (C29).

## Where the code differs from spec, ADR or UX notes (stop-and-report list, slice 3)
1. `PIN` reads `v1` (sd6m A), and the tag `v1` now exists at that commit; the test `a_pick_leaves_the_connector_limits_unchanged`
   is named `a_pick_changes_no_reported_value` (MS15).
2. "Cannot be read" rows are listed in every family's database run, because an entry that does not parse has no
   kind. **(Proposal)**
3. `MachinePick` has its own listbox instead of opt-in props on `InlinePickList`; after the review fixes there is one
   pick in both places (Add machine with the database run, "Built in" and Blank in the Machines tab; the Add page
   group's pick lists the database run only, because its Machine list already holds the maker's machines). **(Proposal)**
4. The database address check also covers the repository's own settings files; `broken_links()` needs no
   exemption because it reads only `docs/` and `specs/`.


## Review fixes (2026-12-23: tester, architect, UX)
Applied: PIN `v1` with `script_sha256` (hash checked before `machines.py` loads), job `permissions: contents: read`
and `persist-credentials: false`, one clear line for a missing tag; one Add machine pick in both places (search
focus, roving focus, keys, variant box replaces the list, Add leaves the tree, exact texts, New row in the Add page
group); `Combination` carries its kind; CNC table in the dialect registry (`database_key`); vendor `[settings]`
only for grbl and grblhal; revert notice is the step's label; `loaded()` caches the parse; explicit family arms;
sizes (`changed_records`, one page arm in `add_page_with_database_machine`); module doc sentences; guard test for
the family crates' use of `connector-core`; ADR MS14 recorded; design-system rows.

## Known for the PR
- **Unverified:** the pick was not tried in a browser (no browser run in this session); only SSR, pure and source tests.
  Keyboard order, focus after Cancel and Escape, the live region and the sticky headings are untested by a user.
- **Proposals:** the Add page group's pick lists the database run only (no built-ins); the CNC table is
  `Dialect::database_key` (the architect asked for a `match`, the guard `extension_points_guard` forbids dialect names
  outside the registry); a `Combination` of the other family is refused in `profile_from` and its entries are
  "not supported" in `pick_state`; the exact `!=` of `machines.py` stays in `fold` (commented, the one section 5 exception).
- **Not applied:** `.mch` and any other Fusion extension in `check_docs.py` (the architect decided 2026-12-24: `.f3d`/`.f3z` stay as criterion 31 says; one is added only after it is verified on a real library; MS17 does not name the machine-library extension); the wasm `add_*` calls still return `""` for a refusal (the front
  end needs only success, UX 10.8 names no text); "Could not save the machine" alerts (UX 10.8) have no session path
  that fails today, so no alert is built.
- **Accepted behaviour changed:** none. `format_version` unchanged.
- **Review guide:** `connector-core` carries G-code, so the `0093` ac15 allow-list names it (MS14 records it).

## Closing round (implementer, 2026-12-24; architect, UX engineer, product owner)
- [x] C1. `parse.rs` is split: the table readers (machine, laser, CNC, connection, tool change, settings) are `parse/tables.rs`
  (parse.rs 396 lines, tables.rs 178). The 558-line justification above is withdrawn. (architect, sizes)
- [x] C2. `the_controller_table_never_falls_back` walks `OutputFormat::ALL` through an explicit `database_spelling` match with
  no wildcard, so a format added later breaks the test until the database's spelling for it is decided. (architect should)
- [x] C3. `MachinePick` says "1 machine" when there is one row (UX 10). Tag docs (this file, lines 106 to 109 and 163) say the
  tag `v1` exists at `71ac7d9`. (architect o)
- [x] C4. A session test for the lbrn2 import's marks-on default (`lbrn2_import_tests.rs`, one step). (architect should, x0k2 c35)

### Known for the PR (cac8 slice 3, final)
- **Unverified:** the pick was not tried in a browser (SSR, pure and source tests only); keyboard order, focus after Cancel and
  Escape, the live region and the sticky headings are untested by a user. The closing round's front-end changes were seen in
  no browser either.
- **Proposals:** the Add page group's pick lists the database run only (no built-ins); `Dialect::database_key` stands in for
  MS14's `match` (the architect accepted it 2026-12-24, the guard `extension_points_guard` forbids dialect names outside the
  registry); a `Combination` of the other family is refused in `profile_from`; "Cannot be read" rows appear in every family's
  run; the exact `!=` of `machines.py` stays in `fold`.
- **Accepted behaviour changed:** none. `format_version` unchanged.
- **Sizes:** `machine_db/parse.rs` split (396 + 178); `curvyo-connector-core/src/machine/list.rs` (544) is debt, a refactorer
  chore is planned (`docs/technical-debt.md`).
- **Embed (2026-12-23):** `entries.rs` holds each entry inline without its `url` lines (the dist audits found 74 vendor hosts in the
  wasm); the vendored files stay byte-identical, `Source` has no `url` (MS10).
- **Not applied:** the Fusion `.mch` extension in `check_docs.py` until verified on a real library; the wasm `add_*` calls
  return `""` for a refusal; no "Could not save the machine" alert (no session path fails today).
