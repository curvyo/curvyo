# ADRs for cac8 (machine follows the controller)

Architect, 2026-12-20. Short dated notes, no new ADR file: no new crate, no new dependency, no protocol message
for slices 1 to 3, no project `format_version` change. Everything here is a **(Proposal)** unless it quotes an ADR, a
criterion or a customer answer. The spec is [specification.md](specification.md); the code was read on `main`
at `77dcfad06`.

## ADRs this feature uses

| ADR | What it decides for this feature (one line) | Slice |
|---|---|---|
| [0038](../../docs/adr/0038-machine-profile-records.md) | The profile records in `machines/`; the remembered travel is a new record field there | 1 |
| [0039](../../docs/adr/0039-machine-profile-copy-in-the-project-file.md) | The page copy; Take from machine changes it by the rules 0131 already uses; the travel marker is never copied | 1 |
| [0097](../../docs/adr/0097-cutting-plotter-embroidery-and-cnc-families.md) | Families share no machine trait and move their record versions on their own: laser and CNC each get their own take and comparison | 1 |
| [dqvc](../../docs/adr/dqvc-project-file-features-instead-of-a-version-per-change.md) | Not used: nothing new reaches the project file, so no feature and no level | 1 |
| [fv64](../../docs/adr/fv64-machine-settings-read-and-write-through-the-connector.md) | `SettingsRead` and `SettingsWritten` carry the table the differences are computed from | 1, 2 |
| [me2y](../../docs/adr/me2y-machine-pane-as-a-side-pane-with-session-state.md) | Session-only pane state in editor-wasm: the last reported values per machine live there | 1, 2 |
| [5wxg](../../docs/adr/5wxg-machine-database-in-connector-core-synchronised-by-release.md) | The database loader and copy in `connector-core`; slice 3 needs it built | 3 |
| [e7py](../../docs/adr/e7py-open-connector-protocol.md) | Slice 4's tool-table messages are minor additions | 4 |
| [bkdk C7](../bkdk-canonical-machine-interface/adrs.md) | The connector's machine-config store and messages; slice 4 is a second record in it | 4 |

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

**MS8: Slice 3 waits for 1n95 slice A.** The loader and copy in `connector-core` (5wxg) do not exist, and the
repository's `v1` tag is open. Slice 3 adds no second picker (spec).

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
