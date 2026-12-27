# ADRs for cac8 (machine follows the controller)

Architect, 2026-12-20. Short dated notes, no new ADR file: no new crate, no new dependency, no protocol message
for slices 1 to 3, no project `format_version` change. Everything here is a **(Proposal)** unless it quotes an ADR, a
criterion or a customer answer. The spec is [specification.md](specification.md); the code was read on `main`
at `77dcfad06`. **2026-12-22:** slice 3 adds dependency edges but no new package, crate or message (MS9 to MS17).
**2026-12-27:** slice 4 adds three messages, a connector file and a CNC record format step, so it has its own ADR
[nht4](../../docs/adr/nht4-machine-tool-table-held-by-the-connector.md) (MS18 to MS25); no new crate or dependency.

## ADRs this feature uses

| ADR | What it decides for this feature (one line) | Slice |
|---|---|---|
| [0038](../../docs/adr/0038-machine-profile-records.md) | The profile records in `machines/`; the remembered travel is a new record field there | 1 |
| [0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md) | The page copy; Take from machine changes it by the rules 0131 already uses; the travel marker is never copied | 1 |
| [0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) | Families share no machine trait and move their record versions on their own: laser and CNC each get their own take and comparison | 1 |
| [dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md) | Not used: nothing new reaches the project file, so no feature and no level | 1 |
| [fv64](../../docs/adr/fv64-machine-settings-read-and-write-through-the-connector.md) | `SettingsRead` and `SettingsWritten` carry the table the differences are computed from | 1, 2 |
| [me2y](../../docs/adr/me2y-machine-pane-as-a-side-pane-with-session-state.md) | Session-only pane state in editor-wasm: the last reported values per machine live there | 1, 2 |
| [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md) | Home of the copy and the parser (`connector-core`), `profile_from_entry` in the family crates (built as `profile_from(&Combination)`, MS14), entries are never limits; slice 3 builds the embedded copy only, amended 2026-12-22 (MS9) | 3 |
| [qhxy](../../docs/adr/qhxy-machine-database-vendored-from-a-pinned-release.md) | Entry shape, `PIN`, refresh script, pin job, Renovate, gate tests, `check_docs.py` checks; amended 2026-12-22 (MS12, MS17) | 3 |
| [e7py](../../docs/adr/e7py-open-connector-protocol.md) | Slice 4's tool-table messages are minor additions | 4 |
| [bkdk C7](../bkdk-canonical-machine-interface/adrs.md) | The connector's machine-config store and messages; slice 4 is a second record in it | 4 |
| [x7wr](../../docs/adr/x7wr-machine-config-held-by-the-connector.md) | The config's file, `base`, Reset rule and message order; the table copies them | 4 |
| [nht4](../../docs/adr/nht4-machine-tool-table-held-by-the-connector.md) | The tool table: type in `connector-core`, `tool-table.json`, three messages, older peers, the CNC record copy (format 21), numbers, pocket swap | 4 |

## What the code does today (answers to "Not verified")

1. **Connect.** `Welcome.controller.settings` (`ControllerSettings`: laser mode, `$30`, travel X Y, rates and
   accelerations X Y Z, travel Z) is filled when the connector identifies a GRBL controller
   (`curvyo-connector-io/src/grbl/controller.rs:303`) and refreshed by every later `$$` read, write re-read and restart
   check (`grbl/restart.rs` `take_settings`). After each controller turn the hub pushes a fresh `Welcome` to every
   subscriber when that info changed (`hub/link.rs` `publish_info`). The app's watch turns it into
   `WatchEvent::Controller` (`curvyo-connector-io/src/watch.rs:144`), and 0131's offer reads it
   (`MachineSizeOffer.tsx:37`). So no message is needed to know the values at connect, and another client's write
   reaches a watching app at once. Smoothie, Duet and LinuxCNC send `settings: None` (`smoothie/mod.rs:334`).
   `homing` is not in `ControllerSettings` on main (PR 727 adds it). The Settings tab reads only on a press
   (`SettingsTab.tsx` `pressRead`). The connector refuses a `ReadSettings` while running, paused, homing or jogging
   (`machine/settings_read.rs`).
2. **Read and Write fill the profile by themselves, on the laser only.** `machine_settings_take_read` and
   `machine_settings_take_written` both call `read_machine_of`, which applies `take_read`: rates and accelerations X Y,
   laser mode, `$30` **and the work area set to the travel** (`curvyo-laser-core/src/machine_profile_read.rs`; test
   `s1_c12_read_and_write_update_the_profile_fields`). The Motion group's **Read from machine** does the same
   (`MotionGroup.tsx:156`). **Use machine size** (0131) is laser-only (`machines/connection.rs`,
   `manufacturing/machine.rs:556`). `edit_cnc` has no `read_from_machine` arm (`machines/values.rs:419`): **a CNC
   profile never follows the controller and has no size offer.** That is the customer's 40 x 40 mill.
3. **Profile fields.** Laser record (format 15): `work_area`, rapid and acceleration X Y, laser mode, max power, the
   read marks `read_from_machine` and `entered_over_read` (format 9). No travel, no Z, no homing. CNC record (format
   19, `curvyo-cnc-core/src/profile_file.rs`): `work_area_mm`, `z_travel_mm`, `max_rate_mm_min[3]`,
   `acceleration_mm_s2[3]`, spindle min and max, safe and change heights. No travel X Y, no homing, no read marks.
   A page whose copy comes from a built-in has no user record: 0131's `use_machine_size` writes only the page copy then
   (`manufacturing/machine.rs:573`).
4. **Page copy.** The page size is the copy's work area (ADR 0039). The page block's Use machine size writes the
   active copy and the user record in one step (`use_machine_size`). The Machines tab edits the record, then offers
   to update the matching pages (Frage 434 C, `follow_machine`), which is a second step.
5. **Database.** No loader, picker or vendored copy exists in code. The list the customer saw is the built-in
   predefined machines of 0171 (`machines/hidden.rs` `predefined_of`). The simulator's database is not described in
   our specs or ADRs; ADR g98j pins the simulator for nightly tests only.
6. **Tools.** Library tools are `tools/<uuid>.json` (`curvyo-cnc-core/src/tool_file.rs`); the page holds copies
   (`tools.rs`). Tool numbers are per job (0161 criterion 72). The changer already maps each pocket to a tool number
   (`curvyo-cnc-core/src/changer_setup.rs` `Pocket { tool: u32 }`, record format 19). No bkdk message exists yet.
   The controller reports only the **current** tool length offset (`TLO` of `$#`, `PointsTable.tlo`,
   `curvyo-connector-core/src/points/text.rs:37`), not one per tool, so a table's lengths are typed or probed.
7. **Objects outside after a resize (C5).** The output group names them ("2 items lie outside the work area",
   `curvyo-editor-wasm/src/session/output/family_group.rs:330`). It is computed from the page on every view, so a
   resize shows it. A CNC Export is blocked by `curvyo-cnc-core/src/checks.rs` `outside_work_area`. True.
8. **Not settled from code:** the 0177 machine key (0177 is Draft; bkdk treats it as a placeholder too), and the
   customer's own project and page size (not seen).

## Decisions

**MS1: The values come from `Welcome`, not from a read (slices 1 and 2).** The app keeps, per machine in the
editor-wasm session (me2y), the last `ControllerSettings` it got. The sources are `Welcome` (connect and every push),
`SettingsRead`, and `SettingsWritten` (through `ControllerSettings::from_table`). No `ReadSettings` or `$$` is sent at
connect, so nothing costs anything on a slow link. No job-state rule is needed: the values are the connector's last
read, which a job does not change.
Rejected: a `ReadSettings` at connect. It is a second round trip, it is refused during a job, and it would add a rule
for when to retry. Consequence: the comparison covers the GRBL family only, until 10a to 10c fill `settings` for the
other kinds.

**MS2: A difference is "Take would change this field".** Each family has one pure take, next to its range and
rounding rules: laser `take_read` in `curvyo-laser-core/src/machine_profile_read.rs` (renamed `take_from_machine`),
and a new `take_from_machine` in `curvyo-cnc-core` (Z travel, rate and acceleration X Y Z, `$30` as spindle maximum).
Beside each take sits `differences(profile, read) -> Vec<Field>`. It returns the fields whose stored value the take
would change.
- **Tolerances.** Lengths differ above `PRESET_MATCH_TOLERANCE` (0.01 mm, document-core). Rates, accelerations, `S`
  and RPM differ after the profile's own rounding to whole numbers. Laser mode compares exactly. A value outside the
  profile's range is skipped by the take, so it shows no row (criterion 6).
- **Why this rule.** No rows remain after Take by construction. A fixed 0.01 tolerance on a whole-number field
  (`$110=20040.5`) would leave a row that Take can never clear.
- **Types.** Each family keeps its own `Field` enum (the laser's `ReadField` gains `TravelX` and `TravelY`). There is
  no shared type and no trait. The read input keeps the controller's numbers before the range check, with travel and
  Z travel as `Length`.
- **No `curvyoctl` caller.** `curvyoctl` holds no profile, so it has nothing to compare; adding a verb would be
  speculative.
- Rejected: the comparison in `connector-core`. It would have to learn both families' ranges and rounding, and the
  families do not depend on it.

**MS3: The remembered travel is a record-only field.** The laser record gets `travel_taken_mm: [x, y]` (format 16)
and the CNC record the same (format 20). Each is written only when set, so a record without it is written at its old
format, and the field is never copied to a page. This follows the precedent of `power_test`, `points` and `shape`.
**The project `format_version` and dqvc features are untouched**: the page already stores its work area.
- **Following or own.** The work area is "following" when the marker is absent or both sides equal it within
  0.01 mm. It is "own" otherwise.
- **The work-area row** shows when the area is following and differs from the controller's travel, or when any side
  is larger than the travel.
- **Travel rows** (X, Y) show when a marker exists and differs from the controller's travel.
- **Take** sets the marker to the travel. A following area becomes the travel; an own area keeps each side, capped at
  the travel.
- Z travel needs no marker, since the CNC record's `z_travel_mm` is the travel.
- Rejected: reusing the laser's read marks for following or own. The CNC record has none, and a mark cannot show a
  travel row.

**MS4: Take from machine is one undo step where the work area is a page's.** On the page's machine block it reuses
`use_machine_size`'s path: the page copy and the user record are written in one `machine_step` named "Take from
machine". In the Machines tab it edits the record in one step, and the pages follow through the existing offer
(Frage 434 C), exactly as an edit does today. Criterion 4 holds on the page; in the Machines tab the page change is the
offer's own step. A page whose copy comes from a built-in has no record and so no marker: it is always "following",
and Take writes only the page copy, as 0131 does.

**MS5: Deleted and renamed (slice 1, same PR as the code).**
- **Deleted:** the Motion group's Read from machine button and its call, `MachineSizeOffer`, and the wasm functions
  `read_machine_of`, `use_machine_size_of` and `machine_size_offer_of`. The Tauri command `connector_read_settings`
  stays, because the Settings tab's Read uses it.
- **No more profile fill:** the `read_machine_of` calls in `machine_settings_take_read` and
  `machine_settings_take_written` are removed. Read and Write only update the stored values and so the rows.
- **Replaced:** the S1-C12 test is replaced by one that asserts no profile change.
- **Renamed:** `"read_from_machine"` becomes `"take_from_machine"` in `edit_laser`, with a new arm in `edit_cnc`.
- **Kept:** the laser's read marks, which Take sets as before. The Settings tab's Read stays.
- **Why in slice 1.** Shipping the rows while Read still fills the profile would make Read a silent Take. Removing the
  fill therefore belongs in slice 1, not slice 2.

**MS6: Slices 1 and 2 stay independent of bkdk.** They use only `Welcome`, `SettingsRead` and `SettingsWritten`, which
all exist. Values reported by the controller are never machine config (bkdk C7). Slice 2 needs no code beyond MS1,
since `SettingsWritten` already feeds the stored values, so **slices 1 and 2 are one PR**.

**2026-12-21 (implementer, review fixes).** (a) A `$30` below the spindle minimum is skipped by Take, not clamped:
a row that Take cannot clear would break criterion 2 ("no row is left after Take"), so no row is shown for it either.
(b) A smaller Z travel pulls the safe height and the change height down with it (MS3), so the block shows "Safe
height" and "Change height" rows next to "Z travel" whenever the take moves them, in the same text style
("30 -> 8 mm"). (c) The shared comparison (`lengths_apart`, `sizes_apart`, `area_after`) lives in
`curvyo-document-core` next to `PRESET_MATCH_TOLERANCE`; each family keeps its own take and differences.
(d) The CNC read input holds the profile's own unit types (`FeedMmMin`, `AccelMmS2`, `Rpm`, `Length`); the session
converts and rounds the controller's numbers once, so what no profile value can hold is "not reported".

**MS7: Slice 4 is a second record in bkdk 1b's store.**
- **Store.** `tool-table.json` sits beside `machine-config.json` and uses the same store code in `-io`: one type
  instantiated for two records, with a separate `base` per record.
- **Messages.** Three e7py minors on the `GetMachineConfig` pattern: `GetToolTable`, `ToolTable { table, base }` and
  `SetToolTable { table, base }`. A stale `base` is refused with `ConfigChanged`, the code bkdk adds.
- **Rows.** A stored row holds number, library link, length and cutting values. **The pocket is shown in the table and
  stored once, in the changer of the machine config**: its `Pocket { tool }` already names the tool number, and
  storing it twice would let the two disagree. Editing a pocket from the table writes the config record with the
  config's `base`, not the table's.
- **Cutting values.** Under Frage fr9x A they are stored and shown, and read by no generator.
- **Tool numbers.** Criterion 27's numbers come from the table where the tool is in it.
- **Correction 2026-12-27:** the store is not "one type instantiated for two records": it is free functions with the
  file names as constants (`machine_config_store.rs`). They take the file names as a parameter instead, with no type and
  no trait (nht4 decision 2, MS19).

**MS8: Slice 3 waits for 1n95 slice A.** The loader and copy in `connector-core` (5wxg) do not exist, and the
repository's `v1` tag is open. Slice 3 adds no second picker (spec).
**Superseded 2026-12-22:** slice 3 builds 1n95 slice A's app side itself (spec, Ready), see MS9 to MS17. Under
Frage sd6m (A, answered 2026-12-22) it does not wait for the tag: until the customer sets `v1`, `PIN` names the commit of `main`, and the PR holds the `v1` pin. **2026-12-24:** the tag `v1` exists on `curvyo/machine-database` at the pinned commit `71ac7d9`; the "until" half is history.

## Slice 3: pick a machine from the database (architect, 2026-12-22)

Code read at `90e213a7a`. Data read at `curvyo/machine-database` commit `71ac7d9` (2026-12-17), which has no tag. (2026-12-24: `v1` now points at it.)
It holds 53 entries and 57.9 KB of TOML:
- 29 are pickable: laser `grbl` 13 (one of them with variants), CNC `grbl` 13, CNC `grblhal` 3;
- 5 are "not supported yet": CNC `redline` 3, `buildbotics` 1, `carbide-motion` 1;
- 19 are placeholders: laser 9, CNC 10.

Six entries carry `[settings]` and none carries `[tool_change]`. Everything below is **(Proposal)** unless it quotes
5wxg, qhxy or a criterion.

**MS9: Scope is the embedded copy only.**
- **Built:** the vendored copy, the parser with its variants, the pick in the app, the refresh script, the pin job and
  Renovate.
- **No wire change.** There is no `machine_db` field on `Hello` or `Welcome`, no `DbRelease`, and no `GetMachineDb`,
  `MachineDb`, `PutMachineDb` or `InvalidMachineDb`. 1n95 A-6 and A-7 stay in 1n95.
- **Not built, because no slice-3 criterion calls them (§5):**
  - `similar.rs` (S8-C8) and `write.rs` (S8-C15);
  - the mapping of `[tool_change]` to `ChangeSetup` (1n95 slice F);
  - any use of `[connection]` (the connector's side).
- **Parsed and checked, but unused:** `[tool_change]` and `[connection]`. An unknown key in them still fails.
- 5wxg is amended with a dated section for these deviations.

**MS10: The copy and `PIN` (criterion 29; qhxy 3 as moved by 5wxg 1).**
- **Layout.** `curvyo-connector-core/machine-database/` holds the release's `LICENSE`, `README.md`,
  `data/machines/*.toml` (only `.toml`) and `PIN`.
- **`PIN`** has three `key = "value"` lines: `tag`, `commit` (full SHA) and `sha256`. Python reads them with
  `tomllib` and Renovate with a regex.
  - Frage sd6m was answered A (customer, 2026-12-22): the PR holds `tag = "v1"`, which the customer sets on the commit once the loader accepts every entry of it.
  - ~~Until then, during the build, it reads `tag = "main"` with main's commit.~~ **2026-12-24:** the tag exists; `PIN` reads `tag = "v1"` with commit `71ac7d9`, and the job `machine-database-pin` checks it. A later release is a `PIN` bump with the same script.
- **`sha256`** is taken over the copy's files without `PIN`, sorted by `/`-separated relative path. Each file
  contributes `<path>\n<byte length>\n<bytes>`.
  - The script defines it.
  - The test `the_pin_hash_matches_the_copy` recomputes it from the folder, so a hand edit fails the local gate
    without network. A test may read files; the library code does no I/O.
- **`src/machine_db/entries.rs`** is generated and carries a "generated by `scripts/update_machine_database.py`, do not
  edit" header.
  - It holds a sorted `&[(&str, &str)]` of file name and `include_str!`.
  - It also holds the constants `PIN_TAG`, `PIN_COMMIT` and `PIN_SHA256`, which name the release the picker shows.
  - The test `the_entry_list_matches_the_folder` keeps it honest.
  - **2026-12-23:** the texts are inline raw strings, not `include_str!`, and without the `url` lines of the
    sources: the editor wasm would otherwise carry 74 vendor addresses, which the dist audits (reviewed hosts) rightly
    refuse and the app never reads. The test strips the same lines from the vendored file and compares; another test
    refuses any `http` in an embedded text. The parser still accepts `url` (the vendored files have it) and drops it.
- **Variant golden (5wxg 8).** Cargo cannot run Python, so the script writes the expected expansion itself.
  - It runs the pinned release's own `scripts/machines.py` over every entry and writes
    `curvyo-connector-core/tests/fixtures/machine_db/combinations.json`: per combination its id, name, values and the
    places left unknown.
  - The run uses `python3 -I`, a working directory outside the archive, and an archive unpacked with `tarfile`'s
    `data` filter.
  - The test `expansion_matches_the_release_script` compares the Rust expansion with it.

**MS11: The refresh script.** `scripts/update_machine_database.py <ref>` uses only the Python standard library.
- It resolves `<ref>` (tag, branch or SHA) to a full commit SHA through the GitHub API and downloads that commit's
  archive.
- It replaces the copy whole and writes `PIN`, `entries.rs` and `combinations.json`.
- `--check` does the same into a temporary folder, reading the commit from `PIN`. It exits 1 on any difference and
  names the files.
- The script is never run by `cargo` or a `build.rs`.
- Its offline parts (hash, `entries.rs` text) get a test `scripts/test_update_machine_database.py`, like
  `test_check_docs.py`.

**MS12: CI and Renovate (criterion 29).**
- **CI.** A job `machine-database-pin` in `ci.yml` runs `python3 -I scripts/update_machine_database.py --check`.
  - It runs on every pull request and in the nightly schedule.
  - It downloads about 60 KB, so a path filter would cost more than it saves.
  - The lead decides whether it is a required check.
  - **Foreign code in CI (2026-12-22).** `--check` runs the pinned release's own `scripts/machines.py` (MS10) on
    every pull request. It is pinned by the full commit SHA in `PIN` and checked against `sha256`, so a moved branch or
    a changed archive cannot change what runs. The PR's review guide names this job and the file it runs.
- **Renovate.** A `customManagers` regex entry on `curvyo-connector-core/machine-database/PIN`:
  - `datasource: github-tags` and `depName: curvyo/machine-database`;
  - it matches `tag = "(?<currentValue>v\d+)"` with `regex:^v(?<major>\d+)$` versioning.
  - While `PIN` reads `main` it matches nothing, so it stays inert until `v1`.
  - A `packageRules` entry sets `automerge: false` for it, because `renovate.json` merges green PRs by itself and a
    data change is something a person reads.
- **Correction to qhxy's context.** Renovate here is the self-hosted action (`.github/workflows/renovate.yml`), not
  the hosted app.
  - `postUpgradeTasks` are still not used. They would need `allowedCommands` in its global config, and Python and
    network inside Renovate's container, all unverified.
  - So a bump PR is red, from the pin job and `the_pin_hash_matches_the_copy`, until the lead or a Haiku agent runs
    the script on its branch (qhxy 3).

**MS13: The parser, in `curvyo-connector-core/src/machine_db/` (5wxg 1; criterion 30).**
- **Modules:** `mod.rs`, `entry.rs`, `variants.rs` and the generated `entries.rs`.
  - `entry.rs` has `parse(file, text) -> Result<Entry, EntryError { file, field, why }>` and
    `Sourced<T> { v, src, at }`.
  - `variants.rs` has `Entry::axes()`, `Entry::combination(&[variant id]) -> Combination` and `Entry::combinations()`.
    A key on which two chosen variants disagree is removed, its base value included, exactly as `machines.py` does.
  - `load() -> Vec<Result<Entry, EntryError>>` reads `entries.rs`.
- **Shape.** It is `SCHEMA.md` at the pinned commit, which is `schema = 1` including 5wxg 8's additions: `vendor`,
  `status`, `note`, `max_speed`, `homing`, `[laser]`, `[cnc]`, `[connection]`, `[variants]`.
  - `controller` stays a string of `[a-z0-9-]`, because the database's list is open. The family decides whether it
    knows it (MS14).
  - `[settings]` is a list of `$<n>` and number.
- **How it parses.** `toml::from_str::<toml::Table>` and then a walk by hand with one key list per table. Errors name
  file and field (`machine.work_area`, `variants[2].laser.s_max`), and the overlay of variants works key by key.
  - Rejected: `serde(deny_unknown_fields)` derive. Its error does not reliably name the table path, and it cannot check
    that `src` names a source.
- **Sanity range here.** The parser checks only physical sense.
  - An extent (`work_area`, `z_travel`, `table`) is greater than 0 and at most 10,000 mm.
  - A position, such as `tool_change.sensor`, which is in machine coordinates and may be negative, only has to be
    finite.
  - Speeds and rpm are finite and not negative.
  - The family's own ranges are MS14's.
- **Units are newtypes (§5):** `Millimetres` (`millimetres.rs`), `settings_units::Rpm`, and a new `MmPerMin` in
  `machine_db`, because `connector-core` has no feed type.
- **Bad-entry fixtures:** `curvyo-connector-core/tests/fixtures/machine_db_bad/*.toml`, one per rule, each expecting
  its file and field. The rules:
  - an unknown key at the top, in a table, and in a variant;
  - a value that is not `{ v, src, at }`;
  - a `src` that names no source;
  - an extent out of range;
  - an id that does not match the file name;
  - a placeholder without `note`;
  - `[machine]` without `kind`, `controller` or `work_area`;
  - `[laser]` on a mill;
  - an axis with one variant;
  - `schema` other than 1.
- **At run time** an entry that does not parse is listed with its reason, not left out (criterion 17). By the gate
  this cannot happen. This deviates from qhxy 4's "left out and logged", and is recorded in 5wxg's amendment.
- **Dependency.** `connector-core` gains `toml.workspace = true`.
  - `Cargo.lock` gains no package: `toml` 1.2.3 is already locked through `library-core`.
  - `cargo deny` sees nothing new: `toml` is MIT OR Apache-2.0, and that also fits ADR 72h7's later connector licence.
  - It builds for wasm32: `library-core` passes `core-wasm32` with the same workspace features.
  - Rejected homes: `library-core` (superseded by 5wxg) and `editor-wasm` (the connector needs the parser for 1n95
    A-6).

**MS14: `profile_from` in the family crates (5wxg 1's `profile_from_entry`).**
- **Where.** `curvyo-laser-core/src/machine_db_profile.rs` and `curvyo-cnc-core/src/machine_db_profile.rs`.
  - Each has `profile_from(&Combination) -> Result<Profile, FromEntryError { file, field, why }>`. 5wxg and qhxy call
    it `profile_from_entry`; it takes a `Combination` because a variant pick fills from the chosen combination (C32).
  - Each also has `output_format_of(controller: &str) -> Option<OutputFormat>`, an explicit table and never a
    fallback.
- **Crate edges.** `laser-core` and `cnc-core` gain a normal dependency on `connector-core`.
  - Correction to 5wxg 1: `cutter-core`'s edge is a dev-dependency (the CutcutGo goldens). So these are the first
    normal edges from a family crate to `connector-core`.
  - There is no cycle: `connector-core` depends on no `curvyo` crate. Both family crates are already in the wasm.
  - **Recorded 2026-12-23 (architect review):** `connector-core` also carries G-code (`gcode_line.rs`, `jog_end.rs`,
    `test_pattern.rs`), so the `0093` ac15 allow-list ("no io, network or gcode") names it as an exception. The family
    crates use only `curvyo_connector_core::machine_db`; a test in each family crate (`this_crate_reaches_connector_core_only_through_machine_db`) keeps it so.
  - **Combination kind.** `Combination` carries its entry's `Kind`; `profile_from` refuses the other family's kind
    (`machine.kind`), and `pick_state` lists the other family's entries as not supported.
  - **CNC table.** In `cnc-core` the table is `Dialect::database_key` in the dialect registry (the guard
    `extension_points_guard` forbids dialect names outside it), not a `match`; a dialect with `None` is not pickable.
- **Controller keys (1n95 A-3: never silently GRBL).**
  - Laser: `grbl` and `grblhal`.
  - CNC: `grbl`, `grblhal`, `mach3`, `mach4`, `linuxcnc` and `masso` by their own keys, and `smoothieware` as `Smoothie`
    (the database's spelling of cnc-core's `smoothie`).
  - Every other key is "not supported yet": `fluidnc`, `marlin`, `redline`, `buildbotics`, `carbide-motion`, `ruida`,
    `ezcad`, and any CNC-only key on a laser.
  - **Unmapped on purpose (2026-12-22, lead decision 7):** `cnc-core` also knows `duet`, `uccnc`, `grblm3`, `grblstm`
    and `generic` (`curvyo-cnc-core/src/gcode/dialects/mod.rs`, `ALL`). The table leaves them out, so an entry naming
    one is "not supported yet" too. The database has no such key yet, and `generic` would be a fallback, which the
    table never is. A key enters the table with the first entry that needs it.
  - Today's data uses none of the extra CNC keys, so the counts above hold.
- **Fields:**

  | Entry value | Laser profile | CNC profile |
  |---|---|---|
  | `machine.work_area` | work area | `work_area_mm` |
  | `machine.controller` | output format | output format |
  | `machine.max_speed` | maximum feed only (amended 2026-12-22) | maximum rate X and Y (Z keeps the default) |
  | `laser.s_max` | maximum power `S` | absent |
  | `laser.air_assist` | air assist | absent |
  | `cnc.z_travel` | absent | `z_travel_mm`; safe and change height capped as Take caps them (MS3) |
  | `cnc.spindle_rpm` | absent | spindle minimum and maximum |
  | name of the combination | profile name, cut to 60 characters | same |
  | not taken: `homing`, `optical_power_w`, `wavelength_nm`, `table`, `[connection]`, `[tool_change]` | no profile field | no profile field |

  - **Laser Rapid X and Y stay unset (2026-12-22, lead decision 3, UX 10.6).** An unset Rapid reads "Max feed" in the
    Motion group (`fields.rs`, `motion_view`: the default for Rapid is `max_feed`); a set one would read "Entered by
    hand", which a pick is not. The CNC row is unchanged.
  - A value that is missing takes the family's default for a new machine.
  - A value outside the family's range is an error naming file and field. `every_entry_loads_into_a_valid_profile`
    then fails, and the release is not pinned (5wxg table, qhxy 4).
- **Travel.** `SCHEMA.md` says `machine.work_area` *is* the travel, so criterion 18's "work area, travel" is one value.
  - `travel_taken_mm` (MS3) stays unset, because it marks a Take from the controller.
  - With no marker, the area counts as following, so after connecting the controller's travel shows as the work-area
    row (criterion 19).
  - No record format changes (criterion 34).
- **Tests in each family crate:**
  - `every_entry_loads_into_a_valid_profile` over every pickable combination of the family. Placeholders, unsupported
    keys and combinations without a work area are left out (criteria 30, 32).
  - Goldens in `tests/fixtures/machine_db/`, each pinning a fixture TOML (not vendored data) and the profile JSON:
    laser, laser with variants, and CNC. This meets CLAUDE.md §5's golden files for an importer.
  - qhxy 4's "CNC manual, sensor, changer" goldens come with the `[tool_change]` mapping (1n95 F).

**MS15: The pick, in `curvyo-editor-wasm/src/session/machines/database.rs` (criteria 17, 18, 32, 33).**
- **The state rule is in `*-core` (criterion 34).** Each family crate has `pick_state(&Entry) -> PickState`, next to
  `output_format_of`, with a table test. It returns one of: pickable, "not supported yet", or "known, not yet
  described". A variant combination without a work area is refused by `connector-core`'s `combination`, which also
  has a test there.
- **The fourth state, "Cannot be read: <field>" (C17, amended 2026-12-22).** It has no `Entry`, so `pick_state` cannot
  return it. It comes from `load()`'s `Err(EntryError { file, field, why })` (MS13).
  - The listing therefore takes `&[Result<Entry, EntryError>]`, not the vendored copy directly.
  - The vendored release never holds such an entry, because every entry must parse (MS13, C30). Its golden shows
    three states. The fourth is pinned by a native test fed from a `machine_db_bad` fixture,
    `an_entry_that_cannot_be_read_is_listed_with_its_field`, with its own golden line.
- **Listing.** `database_listing_json(family)` only formats the rows: id, name, line 2, state, and axes with their
  variants. It calls `database_listing(family, &load())`, which the fixture test calls with its own list.
- **Golden (criterion 34).** One golden listing of the vendored release: `curvyo-editor-wasm/tests/fixtures/machine_db_listing.txt`,
  one line per entry and state, in a native test. A pin bump updates it, so the data change shows in that PR.
- **A machine from a profile (2026-12-22, lead decision 2).** Today's `add_machine(predefined, random, now_ms)`
  (`hidden.rs`) takes only a predefined key and looks it up in `predefined_of`. It is split, behaviour unchanged:
  - `new_own_machine(&self, family, machine: Predefined, random, now_ms) -> Option<(String, Predefined)>` does the
    rest: the free name ("`name` 2"), `new_record_id` and `own`. It makes no step and stores nothing.
  - `add_machine` is the lookup, then `new_own_machine`, then `machine_step(MachineStep::Add, …, store_machine)` as
    today. Its tests stay as they are.
  - A database pick wraps `profile_from`'s result as `Predefined::Laser` or `Predefined::Cnc` and calls
    `new_own_machine` too.
- **The pick in the Machines tab.** `add_machine_from_database(entry id, variant ids, random, now_ms) ->
  Result<String, PickError>`:
  - It builds the combination in `connector-core` and refuses a combination without a work area (criterion 32).
  - It stores the machine in one step "Add machine", exactly as `add_machine`. **No page changes and the active page
    stays** (the `0171` rule, lead decision 1 and 9).
- **The pick in the Add page group.** `add_page_with_database_machine(process, entry id, variant ids, random,
  now_ms) -> Result<String, PickError>` returns the new page's id. Machine and page are **one** History step
  (criterion 18):
  - **Inner step function.** `machine_step_inner` (`undo.rs`) takes today the pages to write as `&[PageWrite]`, which
    only rewrites pages that exist (`write_pages` by node id). Its page part becomes a closure
    `page: impl FnOnce(&Document) -> bool` run inside the step's `document.batch`, and it takes the batch label.
    `machine_step_with` passes `write_pages` and `step.label()`, so Take is unchanged.
  - The new `machine_step_adding_page(label, body, page)` calls it with `body` storing the record and `page` adding
    the page.
  - **The page part is today's Add page.** The batch body of `add_output_page_with` (laser,
    `session/manufacturing/commands.rs`) and of `add_cnc_page` (`session/cnc/commands.rs`) moves into
    `add_laser_page_in(d, &profile)` and `add_cnc_page_in(d, &profile)`. Today's Add page and the pick both call them,
    so the new page gets the copy, work area and fixture sets the same way.
  - **Label.** The batch label is the family's Add page label (`add_output_page`, `add_cnc_page`), which History shows
    as "Add laser page" or "Add CNC page" (`curvyo-ui-core/src/history_names.rs`, ADR 0097 §1). That is the step
    criterion 18 calls "Add page". `commit_machine_edit` inside a batch defers to the batch's commit
    (`history/commit.rs`, `commit_with_label`), so document-core needs no change.
  - **Undo.** The record part is journalled under the step (`library_journal.record(target.step, …)`), and undo
    finds it by step, not label (`library_journal.rs`, `library_history_followup`). One Undo therefore removes the
    page and the machine.
  - **A refused page** makes no step, and the record goes back, as the Take path does. The revert's notice name
    becomes the step's label instead of the fixed "Take from machine".
  - Afterwards the page is activated and the machine remembered for the process, as Add page does today.
- Every value crosses the wasm boundary as JSON text (ADR 0001 §5).
- **Criterion 20's test.** `editor-wasm` holds no connector limits: the connector takes them from the controller's
  live settings and its own config (5wxg 6), and no `connector-core` limit function takes an `Entry` or a
  `Combination`. A native test in `editor-wasm` can therefore observe only the app's side. After a pick, the last
  reported values of every machine (me2y), which the differences compare against, are unchanged, and the vendor rows
  are edits that only Write sends (MS16). The name the spec gives, `a_pick_leaves_the_connector_limits_unchanged`,
  should say this (`a_pick_changes_no_reported_value`).
- **Browser build.** The copy reaches the wasm through `connector-core`, which `editor-wasm` already depends on. That
  adds about 58 KB of TOML text before compression. The PR reports it from `wasm-size`; there is no budget.
- **Built-ins and database rows both stay (Proposal, 2026-12-22, lead decision 9, no Frage).** Removing the `0171`
  built-ins would change accepted behaviour (CLAUDE.md §3). The UX notes (10.3) place both in one picker.

**MS16: The vendor's `[settings]` become changed rows (criterion 18).**
- The pick passes the combination's `$n` values to the same edit path as the Settings tab's Load
  (`machine_settings_load` and `set_edit`, `settings_api.rs`), keyed by the new record's id. The pane model is keyed
  by the profile id (`useMachineSettingsIo.ts` passes `profileId`), so the rows are there when that machine is
  connected later. Only Write sends them.
  - Locked rows are skipped there, as on Load.
  - The path works without a read table, because `model.read` is optional.
- This state is session-only, as the pane's state is (me2y), and nothing goes into the record (criterion 34).
  **(Proposal, 2026-12-22, lead decision 9, no Frage.)**
- **When the rows show.** The pane shows no settings rows before a read (`machine_pane/view.rs`), although the edits
  are kept without one (`machine_pane/mod.rs`). So the rows appear after the picked machine is connected in the same
  session, as criterion 18 now says.
- **Consequence:** closing the app before Write drops the rows. If the customer wants them kept, they become a
  record-only field with the usual record format step.

**MS17: No network, no foreign files (criterion 31; qhxy 5).** `scripts/check_docs.py` gains two checks.
- **No repository URL.** `github.com/curvyo/machine-database` must not appear outside `PIN`, `scripts/`, `docs/`,
  `specs/` and `curvyo-connector-core/machine-database/`.
  - The copy is exempt by name, because its `README.md` names its own repository (README line 73).
- **No LightBurn or Fusion file names.** The check matches **file names** in `git ls-files` (`.lbdev`, `.lbzip`,
  Fusion's machine-library extension), not file text.
  - The entry `xtool-d1-pro` cites the vendor's `.lbdev` download URL, which `SCHEMA.md` allows as a source.
- **Wasm32.** `connector-core`, `laser-core` and `cnc-core` are already in `core-wasm32`'s discovered matrix, so they
  need no CI change. The data is `&'static str`, and parsing it needs no I/O.
- qhxy is amended with a dated section for the exemption and the file-name reading.

## Slice 4: the machine's tool table (architect, 2026-12-27)

The code was read at `14101bba3` and the crate checkout `machine-formats` 94bd52f (v0.1.0). The ADR is
[nht4](../../docs/adr/nht4-machine-tool-table-held-by-the-connector.md). Everything below is **(Proposal)** unless it
quotes nht4, a criterion or Frage wzq1 A.

**MS18: The home is confirmed (criterion 28).**
- The type and its pure rules are in `curvyo-connector-core/src/tool_table/`: `mod.rs` and `pockets.rs`, each with a
  one-sentence doc comment.
- The store is in `curvyo-connector-io`.
- **No file of `curvyo/machine-formats` is changed or needed.**
  - `Pocket.tool: u32` is the T number (`src/gcode/config/changer.rs`).
  - The plan takes the first pocket of a run's number (`canonical/plan.rs` `pocket_of`).
  - `FeedMmMin` and `Rpm` are used as they are.
- Rejected homes, with the reasons in nht4:
  - `machine-formats-core`: a tag per rule change, and no writer reads the table;
  - `cnc-core`: the connector does not depend on it.

**MS19: Connector registration points, listed so that none is missed.**
- **Core.**
  - `message/mod.rs`: `GetToolTable`, `SetToolTable { table, base }`, `ToolTable { table, base }`, with raw JSON as
    for the config.
  - `codec.rs`: the three names.
  - `access.rs`: `SetToolTable` goes in the owner list beside `SetMachineConfig`; `GetToolTable` and `ToolTable` go in
    the any-paired list.
  - `message/reason.rs`: the docs of `ConfigChanged` and `InvalidConfig` name both records.
- **`-io`.**
  - `hub/tool_table.rs`: `TableState { held, subscribers }`, subscribe, set, and the restore log. It follows
    `hub/machine_config.rs`, without the job-machine `tell`.
  - `session/tool_table.rs` and a `table_updates` receiver. Its flush joins the pre-send chain beside
    `flush_machine_config` (`session.rs` about line 495) and the routing (about line 684).
  - `watch.rs`: `Ask::ToolTable` is sent after `Ask::MachineConfig`, with `WatchEvent::ToolTable(Message)` and
    `ToolTableUnsupported`.
  - `admin_log.rs`: `ToolTableSet { base, changes }` and `ToolTableDropped { detail }`.
  - `state_dir.rs`: the Reset keep list (line 94) gains `tool-table.json`.
- **Store.** `machine_config_store.rs` becomes `record_store.rs`, a behaviour-preserving rename. Its read, set-aside and
  `write` take the file name and the `.damaged` name. The store returns the bytes, and the hub calls
  `machine_config::load` or `tool_table::load` and, on an error, the set-aside. No trait. As built, `record_store.rs` has a `Record` struct (names of one record's files), `Loaded<T>` and a load that takes the parse closure, used by two concrete types (`Held`, `HeldTable`), so §5 holds.
- **Goldens.**
  - `tests/fixtures/messages/`: `get_tool_table.json`, `set_tool_table.json`, `set_tool_table_first.json`,
    `tool_table.json` and `tool_table_none.json`.
  - `tests/fixtures/tool_table/`: one fixture per rule of criterion 35, each expecting its path.

**MS20: The rules of criterion 35 (nht4 decision 1).**
- `number` is 1 to 99 and unique.
- `name` is trimmed, 1 to 40 characters.
- `tool_id` is unique. It may be any id an operation names, the built-ins (`builtin-*`) included.
- `length_mm` is 0 to 500.
- Feed and plunge are `FeedMmMin` (1 to 50,000), and `spindle_rpm` is the table's own `TableRpm` (1 to 100,000).
- `step_down_mm` is 0.1 to 25.
- There are at most 99 rows.
- A number that no pocket holds is valid.
- **Range checks.** The test `the_tool_table_ranges_are_the_library_ranges` in `curvyo-cnc-core/tests/` checks the
  step-down range and the name limit against `StepDown` and `MAX_TOOL_NAME_CHARS`. The guard of MS14 reads `src/`
  only, so the test may name `connector_core::tool_table`.

**MS21: The app's side.**
- **`curvyo-app/src/connector_tool_table.rs`.** It sends one `SetToolTable` over a fresh connection and reads the answer,
  as `connector_machine_config.rs` does. The table itself arrives on the watcher, whose events are forwarded as the
  config's are.
- **`curvyo-editor-wasm/src/session/machines/tool_table/`.** It holds the state per machine record id, as
  `ConfigLinks` does: raw table, `base`, owner, connector name, unsupported, and the write state. It has the
  take, lost, edit, outgoing and answer functions. Values cross as JSON text (ADR 0001 §5).
- **Pocket pick.** It is sent through the config link's `Outgoing`, with the config's `base`, so queueing,
  `ConfigChanged` and a lost connection behave as an Outputs edit does (MS23).
- **The Tools tab.** It is a view in `session/machine_pane/`; UX notes section 11 sets the layout. It shows for a CNC
  machine with a link or a copy.
- **No table.**
  - The browser build has no connector, so it has no tab and no table.
  - A built-in CNC machine has no user record (`config_subject` is `None`), so it has no link and no copy, as for
    the config.

**MS22: The copy and the numbers (criteria 24, 27, 39 to 41; nht4 decision 5).**
- **The copy.**
  - The CNC record format goes 20 → 21 with a record-only `tool_table`. `cnc-core` keeps it as an opaque JSON object,
    and `editor-wasm` reads it with `tool_table::read`.
  - It is written only when the content changed, never copied to a page, and the project `format_version` is
    untouched. The PR names format 21 (criterion 41).
  - A copy that does not read refuses that machine's CNC Export and Send with the refusal's words (`Source::Unreadable`, Frage r4q1: never numbered per job silently). It is possible only through a damaged copy.
  - A copy of a newer table format refuses that machine's CNC Export and Send (nht4 decision 4).
- **Numbering.** `curvyo-cnc-core/src/tool_runs.rs` gains
  `renumber(runs: &mut [ToolRun], linked: &[(&str, u32)], taken: &[u32])`.
  - **Rule.** A linked tool takes its row's number. Every other tool takes the next number in order of first run that no
    row uses, blank rows included (criterion 27).
  - **Tests.** Table T7 = Flat 3 mm with a job of Flat 3 mm and Drill 2 mm writes `T7` and `T1`. A blank T1 with a job
    of one unlinked tool writes `T2`.
  - **Callers.** It is called from one session helper at the three CNC job builds: `session/cnc/job.rs` about line
    277, and `job_run.rs` about lines 82 and 155.
  - **Cache key.** The job caches key on `linked` and `taken`, so a pushed table rebuilds the job.
  - **What stays.** `tool_numbers` and its one-tool label rule are unchanged.
- **Which page (criterion 40).** `linked` and `taken` come from the table of the machine record id that the page's machine names.
  Any other page gets no pairs.
- **Criterion 39.** No generator reads the table's cutting values; the G-code test compares with and without the
  table.

**MS23: The pocket of a row (criterion 25; nht4 decision 6).**
- **What a row shows.** A row's pocket is the first pocket whose `tool` is its number.
- **Picking a pocket.** Picking pocket `p` for T_a swaps numbers. It writes `pockets[p].tool = a`, and if T_a had a
  pocket `q`, `q` takes `p`'s old number. When T_a had no pocket, `p`'s old number is replaced; the tab allows that only
  when no row holds it, and refuses a pocket another row's number sits in by name ("Pocket 2 holds T2 Two"). So no
  number a row holds is doubled or lost. This is the UX recommendation of
  `ux-notes.md` open point 18 (a).
  - It is one `SetMachineConfig` with the config's `base`.
  - The table file is unchanged.
  - **What is offered** is the UX notes' (11.5: another row's pocket is listed unavailable). The rule also holds if the
    product owner offers every pocket, which would let a full magazine be rearranged from the table.
- The pure rules are `pockets.rs` `pocket_of(&MachineConfig, number)` and
  `pick(&mut MachineConfig, number, pocket)`, with a table test.

**MS24: `curvyoctl tools print | apply <file>` (criterion 37; nht4 decision 7).**
- It is `curvyo-connector-ctl/src/tools.rs`, a `Command::Tools` in `args.rs` with `--connector`, as `points` has.
- There is one test per verb, and no wall-time sleep.

**MS25: Older peers (criterion 21; nht4 decision 4).**
- An older connector answers `UnknownType`. The app then holds no link: it keeps the copy as stored (C21 and C24 below), and with
  no copy it has no table.
- An older app never asks and gets no push.

**Where slice 4's criteria cannot be met as written (for the product owner).**
- **C25.** "The owner clears it first from its own row" cannot be built: a v0.1.0 pocket always holds a T number, so
  there is nothing to clear to.
  - MS23 builds a number swap instead, as UX open point 18 (a) recommends. Criterion 25 needs that sentence.
  - With "not offered" kept, a magazine whose every pocket holds a row's number cannot be rearranged from the table,
    only in the changer's own group. Offering those pockets too (the swap moves the other row) is the
    permit-over-refuse option, and it is the product owner's call.
  - An empty pocket would need `Pocket.tool: Option<u32>` in a new config format in `machine-formats`, which no
    criterion needs (`docs/technical-debt.md`).
- **C21 and C24.** An older connector with a copy shows the copy read-only (C24), and the numbers come from it.
  C21's "none" holds only when there is no copy. This keeps the "no silent change" side.
- **C22.** Each `admin.log` line names the client and every change of one `Set` (`changes`). The tab sends one change
  per `Set`, so its lines name one change each. `curvyoctl tools apply` may name several.
- **C35.** "At least 1 rpm" is a rule of the table, because `machine_formats_core::units::Rpm` takes 0.

## Where a criterion cannot be met as written

- **C1, C7:** no read happens at connect (MS1). "Not while a job runs" is moot, and the rows from `Welcome` are current
  during a job too.
- **C2:** a fixed 0.01 tolerance on whole-number fields contradicts C4 (MS2).
- **C4:** one undo step only on the page block; the Machines tab follows Frage 434 C (MS4).
- **C14 and Out of scope "connector pushing a change":** already built. A write by `curvyoctl` or a second install
  re-reads at the connector, which pushes `Welcome` to every watching app.
- **C25:** the pocket is the changer's (MS7), so a pocket on a machine without a changer cannot arise, and "a pocket
  holds at most one tool" is the changer's rule.
- **C11:** "record-only like 3q0n S1b-C13" holds, but it means record formats laser 16 and CNC 20 (MS3).
- **C30 and C31:** amended in the spec on 2026-12-22 to what MS13, MS14 and MS17 hold. C30 leaves out placeholders,
  the 5 entries of an unsupported controller kind and the combinations without a work area, and all 53 entries still
  parse. C31 exempts the vendored copy by name, because its `README.md` names the repository, and reads file names
  only. Nothing is left to meet here.
- **C34 (2026-12-22):** the golden listing of the vendored release can show only three states. "Cannot be read" never
  occurs in a release that passes C30, so its line comes from a fixture test (MS15).
- **C18 (2026-12-22):** the one step of the Add page path is named as today's Add page of the family, "Add laser page"
  or "Add CNC page" in History, not the literal "Add page" (MS15). Both labels are free steps (`step_scope.rs`,
  `FREE_STEPS`), so the step's undo scope is that of Add page today.
- **C20 (2026-12-22):** `editor-wasm` has no connector limits to compare. The test observes the reported values
  (MS15).

## Notes of 2026-12-24 (architect, slice 3 open items)

- **MS14, the CNC table.** Accepted as built: `Dialect::database_key` in the registry. Each dialect states its key or
  `None`, so it is as explicit as a `match`, has no fallback, and satisfies `extension_points_guard`. The test
  `the_controller_table_never_falls_back` should walk `OutputFormat::ALL` against its expected table, so that a new
  `Some(key)` cannot pass unseen.
- **MS17, Fusion's file names.** Kept as criterion 31 states them: `.f3d` and `.f3z`. `.mch`, which is recalled as Fusion's
  machine-definition file but not verified, is added once a real Fusion machine library confirms it. This blocks
  nothing.
- **Criterion 33, the Add page group lists the database run only.** Accepted: it is one component and one pick. The
  built-ins stay reachable through the group's own Machine list, which the lead checks in the browser.
- **The tag `v1`.** It exists at the pinned commit (see MS8 and MS10 above). The texts that still say otherwise are
  `plan.md`'s slice 3 header and its item 1, which are the lead's to update.
