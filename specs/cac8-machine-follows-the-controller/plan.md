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

# Slice 4: The machine's tool table in the connector (criteria 21 to 28 and 35 to 41)

Implementer, 2026-12-27, branch `story/cac8-tool-table`. Criteria are the numbers of `specification.md` (C21 to C28, C35
to C41); MS18 to MS25 are the notes of `adrs.md`, section 11 the notes of `ux-notes.md`, ADR
[nht4](../../docs/adr/nht4-machine-tool-table-held-by-the-connector.md). Frage wzq1 A (meaning) and Frage fr9x A (the
library tool's values win; the table's cutting values are read by no generator) are built. No new crate or dependency;
`curvyo/machine-formats` is untouched (MS18). Each step is one commit that leaves the touched crates green; tests are written
first for core logic; every wire message and the record format get goldens.

## Affected crates/modules
- `curvyo-connector-core`: new `src/tool_table/` (`mod.rs`, `pockets.rs`), `message/mod.rs`, `message/reason.rs`, `codec.rs`,
  `access.rs`, fixtures `tests/fixtures/tool_table/` and `tests/fixtures/messages/`.
- `curvyo-connector-io`: `machine_config_store.rs` becomes `record_store.rs`; new `hub/tool_table.rs`,
  `session/tool_table.rs`; `session.rs`, `watch.rs`, `admin_log.rs`, `state_dir.rs`.
- `curvyo-connector-ctl`: new `tools.rs`, `args.rs`, `main.rs`. `curvyo-app`: new `connector_tool_table.rs`, watcher
  forwarding in `connector_machine_config.rs`' neighbours.
- `curvyo-cnc-core`: `tool_runs.rs` (`renumber`), `profile_file.rs` (record format 20 to 21, record-only `tool_table`),
  a test in `tests/` keeping the ranges equal to the table's.
- `curvyo-editor-wasm`: new `session/machines/tool_table/`, `session/cnc/job.rs` and `job_run.rs` (one numbering helper),
  a Tools view in `session/machine_pane/`, `wasm_machines.rs` bindings.
- `frontend`: `ToolsTab.tsx` (new), `MachinePane.tsx`, `machinePaneStore.ts` (`MachineTab` gains "tools", `itemWidth` 64),
  `docs/design-system.md`.
- Docs: `docs/guides/connector-without-a-machine.md`, `docs/technical-debt.md`, dated amendment lines in `0161` (C72) and
  `bkdk` (Machine config), spec Status.

## Tasks
Core (Rust, tests first)
- [x] 1. (built 2026-12-27, see "Built" below) `connector-core` `tool_table/`: write first one fixture per rule of C35 (number range and repeat, name empty and
  over 40, repeated `tool_id`, length range, feed, plunge, rpm below 1, step-down range, more than 99 rows, each expecting its
  dotted path; a number no pocket holds is valid), the unknown-format and newer-format cases, and `pockets.rs` table tests
  for `pocket_of` and the swap `pick` (first pocket of the number; swap with the row's old pocket; no changer shows "—").
  Then `ToolTable { format: 1, tools }`, `TableTool`, `load`, and the rules (MS18, MS20, MS23). In `curvyo-cnc-core/tests/`
  `the_tool_table_ranges_are_the_library_ranges` (step-down and name limit equal the library's); tech-debt entry for the
  copied limits. (C25, C26 rule, C28, C35, C41)
- [x] 2. (built 2026-12-27, see "Built, step 2") `connector-core` wire: `GetToolTable`, `SetToolTable { table, base }`, `ToolTable { table, base }` as raw JSON in
  `message/mod.rs`, `codec.rs`, `access.rs` (owner list and any-paired list), docs of `ConfigChanged` and `InvalidConfig`
  naming both records; goldens `get_tool_table.json`, `set_tool_table.json`, `set_tool_table_first.json`, `tool_table.json`,
  `tool_table_none.json`, round-trip and access tests (member set is `OwnerRequired`). Additive: no existing golden changes.
  (C21, C23, C28)
- [x] 3. (built 2026-12-27, see "Built, step 3") `connector-io`: (a) behaviour-preserving rename `machine_config_store.rs` to `record_store.rs`, file names passed in,
  config tests unchanged; (b) `hub/tool_table.rs`, `session/tool_table.rs` (flush in the pre-send chain and routing),
  `watch.rs` (`Ask::ToolTable` after the config, `ToolTable` and `ToolTableUnsupported` events), `admin_log.rs`
  (`ToolTableSet`, `ToolTableDropped`), `state_dir.rs` Reset keeps `tool-table.json`. Tests: write, restart, same table and
  `base`; two clients, the stale set gets `ConfigChanged` then the current `ToolTable`, nothing stored; push to every asking
  client; member `OwnerRequired` with no state change; damaged file moves to `.damaged`; newer format held, never rewritten;
  Reset keeps the file; one `admin.log` line names client, number and field; no wall-time sleeps. (C22, C23, C28, C36)
- [x] 4. (built 2026-12-27, see "Built, step 4") `connector-ctl` `tools print` and `tools apply <file>` (`tools.rs`, `args.rs`, `--connector`), one test per verb
  including the refusal text on stderr and the member's "Owner required". `curvyo-app` `connector_tool_table.rs`: one
  `SetToolTable` over a fresh connection, one `GetToolTable` per connect (recording connector), watcher forwarding, an
  older-connector stub answering `UnknownType`. (C21, C22, C37)
- [x] 5. (built 2026-12-27, see "Built, step 5") `cnc-core`: first the tests `renumber` (table T7 = Flat 3 mm with Flat 3 mm and Drill 2 mm gives `T7`, `T1`; blank T1
  with one unlinked tool gives `T2`; no pairs leaves today's goldens unchanged) and the record format 21 golden
  (record-only `tool_table` kept opaque, read of a 20 record, old record unchanged); then `renumber(runs, linked, taken)` in
  `tool_runs.rs` and `profile_file.rs`. (C27, C39 rule, C41)

Session (Rust)
- [x] 6. (built 2026-12-27, see "Built, step 6") `editor-wasm`: `session/machines/tool_table/` (state per machine record id: raw table, `base`, owner, connector name,
  unsupported, write state; take, lost, edit, outgoing, answer; values as JSON text), the copy written to the record only
  when the content changed and never to a page, a copy that does not read counts as none, a newer-format copy refuses that
  machine's CNC Export and Send. One numbering helper called at the three job builds (`job.rs`, `job_run.rs` x2) with the page's
  machine only (C40), job caches keyed on `linked` and `taken`. Pocket pick as one `SetMachineConfig` with the config's `base`
  through the config link, table file unchanged. Tools tab view JSON (states of 11.2, rows, doubtful flags, pocket list,
  add list with "In the table as T7"). Tests: one `SetToolTable` per field commit, add and delete; pick pocket 2 for T5 gives
  `pockets[2].tool == 5` and the table untouched; export with the connector stopped writes T5 from the copy; G-code with a
  table equals G-code without it apart from the T number; a pushed table rebuilds the job; an old connector with a copy shows
  the copy read-only. (C21 to C27, C38 rows, C39, C40)

Frontend
- [x] 7. (built 2026-12-27, see "Built, step 7") `ToolsTab.tsx`, strip with a fourth cell and a member's two-cell strip, `MachineTab` "tools", `itemWidth` 64, absent in
  the browser build and for other families; unfolded row with eight fields, inline delete confirm, pocket list, add list,
  failure line, texts of 11.12; the design-system rows of UX section 13 (the new row, the three amendments). One test per
  behaviour. (C38, C41)

Docs
- [x] 8. (built 2026-12-27, see "Built, step 8") `connector-without-a-machine.md` section "The machine's tool table (cac8 slice 4)" with the six try-it steps; amendment
  lines in `0161` C72 and `bkdk`; `docs/technical-debt.md` (copied limits, empty pocket needs a newer config format);
  spec Status "Done (...; slice 4: PR pending)"; the PR names record format 21 and that `format_version` is unchanged.
  (C41, amendments)

## Where the code differs from spec, ADR or UX notes (stop-and-report list, slice 4)
1. C25 "the owner clears it first from its own row" is replaced by the number swap (MS23, UX 18 (a)); the criterion text is the
   product owner's to restate.
2. C21's "none" for an older connector holds only with no copy (MS25); with a copy it is shown read-only.
3. The Rpm rule "at least 1" is the table's, not the unit's (MS20).

## Validation
Per-crate nextest after each commit (`package(curvyo-connector-core)`, `-io`, `-ctl`, `cnc-core`, `editor-wasm`, `curvyo-app`);
wasm32 check of both core crates; the full gate once before the lead pushes; `scripts/check_docs.py`. The browser check of UX
section 14 against the virtual GRBL is the lead's (one agent drives the browser).

### Built, step 1 (2026-12-27)
- `curvyo-connector-core/src/tool_table/mod.rs`: `ToolTable`, `TableTool`, newtypes `ToolNumber` (1 to 99, whole), `ToolLength` (0 to 500),
  `StepDownMm` (0.1 to 25), `TableRpm` (1 to 100,000; `Rpm` has no serde, so the table's own wrapper), `FeedMmMin` from the formats crate;
  `read`, `file_text`, `load` (`HeldTable { value, base, newer }`), `stored_newer`, `changes`, `numbers`, `TableRefusal`. `machine_config::at` is
  `pub(crate)` and shared. `pockets.rs`: `pocket_of`, `pick` (number swap; refuses a config with no changer or a missing pocket).
- Tests: `tests/tool_table_cac8.rs` with one fixture per rule in `tests/fixtures/tool_table/` (path and text asserted), formats, file and
  `base`, changes, numbers, pockets; `curvyo-cnc-core/tests/tool_table_ranges_cac8.rs` keeps the ranges equal to the library's.
- Decisions (Proposal): a name is stored trimmed; an empty `tool_id` is refused; `pick` for a number that holds no pocket overwrites the
  pocket's old number (that number then holds no pocket); the 99-row check runs before the row checks.
- C25 restated by the code: the criterion text still says "the owner clears it first", the build is the swap (item 1 of the list above).
- Left for steps 2 to 8: wire messages, store and hub, ctl, app, `renumber`, record format 21, session, frontend, docs. The tech-debt entries
  for the copied limits and the empty pocket already exist.

### Built, step 2 (2026-12-27)
- `curvyo-connector-core`: `Message::GetToolTable`, `SetToolTable { table, base }`, `ToolTable { table, base }` (raw JSON, additive) in `message/mod.rs`;
  the three names in `codec.rs` `KNOWN_TYPES` (72 to 75); `access.rs`: `SetToolTable` in the owner list, `GetToolTable` and `ToolTable` any paired
  client's (member set is `OwnerRequired`); docs of `ConfigChanged` and `InvalidConfig` name both records. No new error code, no existing golden changed.
- Tests: `tests/golden_tool_table_cac8.rs` (registered in `tests/all.rs`): goldens `get_tool_table`, `set_tool_table_first`, `set_tool_table`,
  `tool_table_none`, `tool_table` in `tests/fixtures/messages/`, a newer table in a set stays a message, access by role and mode, unknown-type for
  an older connector, the golden table passes `tool_table::read`.
- `connector-io` still has no handler: until step 3 a `GetToolTable` reaches its catch-all arm. `access::kind` got `#[allow(clippy::too_many_lines)]`
  (one flat table).

### Built, step 3 (2026-12-27)
- `curvyo-connector-io`: `machine_config_store.rs` is `record_store.rs` (behaviour kept; `Record { file, damaged }`, `MACHINE_CONFIG`, `TOOL_TABLE`,
  `KEPT`; `load` takes the record and the reader, so the two records share one generic over two concrete types; `write` takes the record).
  `hub/tool_table.rs` (`TableState`, `subscribe_tool_table`, `tool_table`, `set_tool_table`, restore log), `session/tool_table.rs`
  (`on_tool_table`, `flush_tool_table` in the pre-send chain, routing in `session.rs`), `AdminEvent::ToolTableSet { base, changes }` and
  `ToolTableDropped` (`admin.log` words `tool-table-set`, `tool-table-dropped`), `state_dir.rs` Reset keeps every record of `KEPT`.
- Tests: `tests/tool_table_cac8.rs` (store, `base`, restart, member read and `OwnerRequired`, push to asking clients only, stale `base`
  then the current table, rule refusal with its path, damaged file aside, newer file held and never rewritten, Reset keeps the file);
  the config tests are unchanged apart from the renamed constants.
- `watch.rs`: `Ask::ToolTable` after the config, events `ToolTable` and `ToolTableUnsupported` (unit tests for both); `curvyo-app` `connector.rs`
  forwards them as `WatchView::ToolTable { table }` and `ToolTableUnsupported` (the minimum for the exhaustive match; the app's own tool table
  module, one `GetToolTable` per connect and `SetToolTable` is step 4). Not built: nothing of step 3 is open; the full gate (frontend, doc build) was not run.

### Built, step 4 (2026-12-27)
- `curvyo-connector-io` `job_send.rs`: `Connection::tool_table_call` (a `SetToolTable` answered as a `ConfigWrite`, `Stored`/`Changed` carrying the
  `ToolTable`) and `tool_table_get` (`GetToolTable`; a refusal by code); `machine_config_call` and the table's call share one private `write_call`
  (behaviour kept). `watch.rs` unit test: `UnknownType` after the table's ask is `ToolTableUnsupported`.
- `curvyo-connector-ctl`: `tools.rs` (`ToolsVerb`, `tools`), `Command::Tools` with `--connector` in `args.rs`, the `tools` help text and
  `HELP` lines. `print` writes the stored table as pretty JSON, nothing while there is none; `apply <file>` reads the file first, reads the
  `base` itself just before the set, prints nothing on success, and answers the connector's words path first, "Owner required" and
  "Changed by another owner. Nothing was stored." on stderr, exit 1; usage errors exit 2. Tests: `tests/tools_cac8.rs` (print and apply
  round trip, apply over a table it has just read, rule refusal with path and nothing stored, unreadable and non-JSON file, a member prints
  and gets "Owner required", usage), plus unit tests of the verbs and the words.
- `curvyo-app`: `connector_tool_table.rs` (`connector_tool_table_command`, one `SetToolTable` over a fresh connection), **not yet registered in `main.rs`**: the host test
  `every_command_the_page_invokes_is_registered_in_the_host` forbids a registered command the page never calls, so step 7 registers it with the Tools tab;
  it answers with the config's `ConfigAnswer` (its `config` field holds the `ToolTable` message), so `connector_machine_config.rs` gained
  `answer_of` shared by both. Tests: first store on a `null` base, stale base answers the current table, rule refusal with its path,
  `UnknownType` is `Unsupported` and `OwnerRequired` its own word.
- The watcher's one `GetToolTable` per connect and the push forwarding are step 3's (`watch.rs`, `connector.rs`; the `send_tracked` watcher
  test sees the table event after the config's). Not built as a test: a "recording connector" that counts frames and an "old-connector stub"
  over a real TLS socket; the one send is in `watch_with` and the `UnknownType` mapping is the unit test above. Nothing else of step 4 is open.
- Full gate, frontend and wasm32 not run in this step.


### Built, step 5 (2026-12-27)
- `curvyo-cnc-core` `tool_runs.rs`: `renumber(runs, linked, taken)` (exported). A linked tool takes its row's number; every other tool the next
  number, counting from 1 in order of first run, that no row (`taken`) and no linked tool uses; a tool's runs keep one number; no pairs and no rows
  leave `tool_runs`' numbers. Tests: the T7/T1 case, blank T1 gives T2, non-ascending numbers, the unchanged case (C27).
- `profile_file.rs`: `RECORD_FORMAT_VERSION` 20 to 21, `CncProfile.tool_table: Option<serde_json::Value>` (record only, kept opaque, a JSON object,
  damaged below 21 or when not an object, written as 21 only when there is a copy; otherwise as before). Tests in `profile_file/tests.rs` (round trip,
  unknown keys kept, a 20 record reads with none, below 21 damaged, newer 22). Existing "newer" literals 21 moved to 22 and the three
  `RECORD_FORMAT_VERSION == 20` assertions to 21 (the format bump itself; no behaviour test changed). `CncProfile` literals in `builtins.rs` and
  `editor-wasm` `cnc/commands.rs` got `tool_table: None` (C41, C27).
- Left: no golden file of its own for record 21 (the existing record tests are inline text, as for 17 to 20); C39 (G-code equal with and without
  table) is step 6 where the session calls `renumber`. Gate checked: fmt, clippy workspace, nextest `curvyo-cnc-core` and editor-wasm cnc/machine tests;
  frontend, wasm32 and doc build not run.

### Built, step 6 (2026-12-27)
- `curvyo-editor-wasm/src/session/machines/tool_table/`: `mod.rs` (state per machine record id: raw table, `base`, owner, connector, `unsupported`, awaiting push; `connector_tool_table_take` and `_lost`, the write's answer and
  outgoing JSON; the copy written to the record only when its content changed, never to a page), `edit.rs` (`set` of a field, `add`, `delete`; one `SetToolTable` of the whole table on the table's `base`; the new table
  read with `tool_table::read` first, so a refusal carries its path and nothing is sent), `numbers.rs` (the source of a machine's jobs: the link's table while a connector that knows tables is connected, else the record's copy;
  `tool_numbering`, `cnc_numbered`, the newer-format cause), `view.rs` (the Tools tab JSON of 11.2 to 11.8: state, line, rows with pocket label and pocket list, doubtful marks, add list with "In the table as T7", last write).
- Pocket pick: `config_link/pocket.rs`, `machine_tool_pocket_pick` writes one `SetMachineConfig` on the config's `base` and patches only `spindle.changer.pockets[i].tool` of the raw config (nothing else is re-serialised);
  `config_pockets` reads the connector's config while linked, else the record's copy.
- Numbering: `renumber` runs in `cnc_run` (the cached run, its patch and assemble paths) and in the Export run (`cnc_export_run`); `CncRunParams` gained the table's `Numbering` (kept out of `same_paths`, so a pushed table takes the
  cheap patch branch) and the held view's key gained it too (a push changes neither document nor page).
- Export and Send refuse while the machine's table is of a newer format: "Update Curvyo to read the machine's tool table" (**Proposal**, new words).
- wasm: `machine_tool_table_take / _lost / _view_json / _edit / _outgoing_json / _answer`, `machine_tool_pocket_pick` in `wasm_machines.rs`.
- Tests: `machines/tool_table/tests.rs` (C21 states, C22 edit write and base, C22/C26 add and delete, 99 rows, C23 member and invalid path and lost, C24 copy, C25 pick and no-config, C35 refusals, C38 doubtful marks, no-tab cases) and
  `cnc/tool_table_cac8_tests.rs` (C27 numbers, C39 G-code equal apart from T numbers, C24 copy numbers with the connector stopped or older, a pushed table rebuilds the held job (mutation-checked), C40 another machine, newer table refuses Export).
- Decisions (**Proposal**): a connected connector that holds no table clears the record's copy (a connected table is the truth); a failure text that names a row and field on screen goes to that field (`write.target`) and not the
  failure line; the doubtful feed mark uses the lower of the X and Y max rate.
- Deviation from the UX notes, under item 2 of the list above: with an older connector (`UnknownType`) and a copy the tab state is `older` and shows the copy read-only (MS25), with Add greyed "This machine needs a newer connector"; UX 11.2
  said no rows. The tab and the numbering agree this way.
- Not built here: the frontend (step 7), docs (step 8). The wasm bindings are not yet called by the app host (`curvyo-app` forwards the watcher's `ToolTable` event and the answers: step 7 wires it with the tab).


### Built, step 7 (2026-12-27)
- `frontend/src/components/machinePane/ToolsTab.tsx` (bar with "+ Tool" and the count, state and failure lines, rows with fold, inline delete confirm, unfolded body of eight fields, pocket list, add list, read-only plain lines)
  and `lib/machineToolTable.ts` (take and flush wiring like the config's, the view types, and every pure rule the tab uses: strip tabs, fields of a write, pocket and add rows, failure lines, focus after delete).
- `MachinePane.tsx`: the strip comes from `stripTabs` (a member now gets Settings, Tools), `itemWidth` 64, the tab only with `isTauri` and a view from the session (C41); `machinePaneStore.ts` knows `tools`, `openingTab` lets a member open on it.
- Wiring: `connectorLink.ts` `toolTable` slot (events `toolTable`, `toolTableUnsupported`, cleared on loss), `useWorkbenches.ts` (`takeTables` with the config's, `flushToolTableWrite` in `run`, `machines.toolsView/toolsEdit/toolsPocket`),
  `platform/host.ts` browser stand-in; `curvyo-app` registers `connector_tool_table_command` (the `allow(dead_code)` of step 4 is gone).
- `docs/design-system.md`: new row "Tool table (`cac8` slice 4)" after the Outputs group, the slice 4 exception in "Hidden, not disabled", the tool table in "Inline delete confirm" Used by. There is no description of the Machine pane's strip in the file to amend, so the strip facts (fourth cell, `itemWidth` 64, a member's two-cell strip) are in the new row.
- Tests: `frontend/tests/machineToolTable_cac8.test.ts` (16: take once and role wait, older and lost words, flush and failed call, strip and fallback, remembered tab, row and pocket and add words, field write targets, failure lines, focus after delete, plain values, browser build). Four older source-grep tests (`jog_3q0n_s4`, `jog_devices_3q0n_s5`, `acceptance_3q0n_s5_tester`, `qr_pick_list`) read the strip's old literal or the list-class guard; their greps now name `stripTabs` and allow `ToolsTab`, their behaviour claims are unchanged.
- Left: no DOM test of the component (the suite has none; the browser check of UX 14 is the lead's); an edit of a row's Number remounts the row, so it folds (rows are keyed by number) and the focus goes to the region; "region takes the focus when a state change removes the focused control" is only done for a row deleted elsewhere; the add list's list class is the 320 px one, the glyph per kind is the library's. Not checked in a browser or against the virtual GRBL.

### Built, step 8 (2026-12-27)
- `docs/guides/connector-without-a-machine.md`: section "The machine's tool table (cac8 slice 4)" with the six try-it steps, the without-app test command, record format 21 and the unchanged `format_version`.
- Amendment lines in `0161` C72 and `bkdk` "Machine config" and both `docs/technical-debt.md` entries (copied limits, empty pocket) were already written in the spec and earlier steps; checked, not duplicated.
- Spec `Status:` set to Done (slice 4: PR pending); the lead fills in the PR number.
- Left: the browser check of UX section 14 against the virtual GRBL (lead). The guide's app steps were not driven. The PR description must name record format 21 and that `format_version` is unchanged.

### Known for the PR (Slice 4: The machine's tool table in the connector)
Implementer, closing round 2026-12-27 (tester, UX and architect rounds 1 to 3 closed; the lead writes the PR description from this).
- **Sizes over CLAUDE.md §5 (justify in the PR; debt rows in `docs/technical-debt.md`).**
  - Modules that were over 500 lines and grew: `curvyo-app/src/connector.rs` 1193 to 1201, `curvyo-connector-core/src/message/mod.rs`
    890 to 915, `curvyo-connector-io/src/session.rs` 788 to 797, `hub.rs` 730 to 736, `admin_log.rs` 677 to 702,
    `curvyo-connector-ctl/src/args.rs` 620 to 637, `frontend/src/lib/connectorLink.ts` 670 to 682, `frontend/src/hooks/useWorkbenches.ts`
    554 to 568, `config_link/mod.rs` 521 to 522, `machines/mod.rs` 535 to 537, `curvyo-app/src/main.rs` 550 to 552,
    `session/mod.rs` 2629 to 2634. Each is one more message arm, call or wiring line in a flat table; the debt rows carry the counts.
  - Slice-owned modules kept under 500 by splits: `record_calls.rs` (out of `job_send.rs`), `tool_table/{edit,numbers,view,view_tests}.rs`,
    `ToolsTab`, `ToolRowView`, `ToolFields`, `ToolAddBar`. `tool_table/tests.rs` is 499 lines, the tester files 495 and 427.
  - Functions over about 60 lines: none left in the slice's code (`machine_tool_pocket_pick` 60, `tool_table_view` 56 after the
    splits `refuse_taken_pocket`, `patch_pockets`, `add_json`, `tab_state`, `pocket_choices`). Two `#[allow(clippy::too_many_lines)]`
    with reasons stand as flat message tables: `curvyo-connector-io/src/session.rs:625` (the request match) and
    `curvyo-connector-core/src/access.rs:47` (the role row of every message type).
- **Proposals (vetoable at the demo):** criterion 24 loses "(or the connector is an older one)" (confirmed by the lead 2026-12-27); criterion 25
  refuses a pocket another row's number sits in, by name ("Pocket 2 holds T2 Two"), and replaces a free pocket's old number when the row
  had no pocket; MS25 restated in ux-notes 11.2 and open point 20; "No pocket" for a row no pocket holds; a connector that holds no
  table clears the record's copy; "Not saved: Owner required" for a member's pocket pick; the tab is called "Tools" (ux-notes 12 item 17 is
  the PO's); `curvyoctl tools print` writes keys alphabetically. Frage fr9x and Frage d8pk stay open, default A built.
- **Accepted behaviour changed:** a member now gets the machine pane's strip (Settings, Tools) and the strip's cells are 64 px wide for every
  tab (was 76). The CNC record becomes **format 21 when a tool table copy exists, written on connect with no user action**; `format_version` of the project is
  unchanged. An older Curvyo skips that machine as newer, and on a synced data folder the newer-wins merge can lose another
  device's real edit of the same machine (ADR nht4 Consequences). Wire is additive (three message types, new access rows); an older
  connector answers `UnknownType` and the tab says so.
- **Words and failures are Rust's:** the row lines, the link line, the read-only values, the failure line and the pocket busy flag come in the
  view JSON; a new session call `machine_tool_failure_forget` clears the tab's last failed write when the tab closes (UX 11.8).
- **Not checked:** the Tools tab in a browser (the customer's UX 14 check; the focus rules 11.9, the stable row keys and the busy
  triggers are tested at the source level, not in a DOM); the job export from the copy and the pocket pick against a real changer;
  the older-connector path as a binary (no recording connector exists for it, so it is covered by the `watch.rs` unit test, the
  editor-wasm "older" step and the real-service watcher test; also under "Not verified" in the spec); exactly one `GetToolTable` per
  connect counted by a recording connector.
- **Last review items (closing round 2):** the focus goes to the region after every render in which the control that last had it
  left the page (a row deleted elsewhere, the connection lost, a member, "+ Tool" greyed); a blur to a click that takes no focus
  forgets it. `pocketBusy` follows any config write in flight, so the pick's "Saving" never shows as an alert. The view JSON now
  carries `lengthLine`, `description`, `countLine`, the add list's `line` ("In the table as T7") and `blank`, so the page builds no
  words; the dead `link`, `libraryName` and `pocket` fields are gone. **(Proposal)** `toolId` stays: a library row another owner
  renumbers keeps its component by it, so a field being typed in is not rebuilt (11.8).
