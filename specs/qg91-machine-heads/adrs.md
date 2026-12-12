# ADRs for qg91 machine heads

Architect, 2026-12-09, for `specification.md` as it stood on 2026-12-09 (Frage 1d73 answered B;
889b, xrkb and n9jc designed on their defaults A, B and A). Everything is a **(Proposal)** unless
it quotes a criterion, an ADR or a customer answer.

**No new numbered ADR for slices 1 to 3.** Heads are new values in an existing record and in the
page's existing machine copy. That is the shape ADR 0065 (air assist) and `specs/0150` used:
amendment notes to ADR 0038 §2 and ADR 0039 §1 and §5. There is no crate, dependency, trait or
`unsafe`, and no change to sync rules.

**Slice 4 (add-ons) needs its own ADR**, `needs-customer` (H8): drafted 2026-12-10 as
[ADR gy9m](../../docs/adr/gy9m-connector-hooks.md), accepted 2026-12-11 (Frage f7gq: A).

## ADRs this feature depends on

- **ADR 0038** §2, §3 (profile record, damaged or newer records skipped and never touched) and
  **ADR 0062** (records synced per user): heads ride the record.
- **ADR 0039** §1, §5 (the page's machine copy, "Differs from profile"); **ADR 0098** (machine
  follow: Reset, Update after a local edit).
- **ADR 0065** §3, §4: `air_assist` writes `M8`/`M9` (`job_write_grbl.rs`); and the reason a copy
  key needs a bump (an older build rewrites the whole `mfg_profile` map and drops unknown keys).
- **ADR 0064** (the job and its feed clamp), **ADR 0004** §9 (an older build refuses a newer file),
  **ADR 0033** §7 (bump rule).

## Decisions

**H1. The record** (`curvyo-laser-core`, new module `machine_profile_heads.rs`; criteria 1, 2, 7,
11).
- **Why a new module.** `machine_profile.rs` is at 904 lines and has a debt entry
  (`docs/technical-debt.md`), so nothing more goes into it.
- **`Head` fields:**
  - `id`: a random UUID from caller bytes, as record ids are (ADR 0038);
  - `name`: 1 to 60 characters;
  - `optical_power: Option<OpticalPower>`: a newtype in whole tenths of a W, 0.1 to 1,000 W;
  - `max_feed: Option<FeedRate>`.
- **The list.** `ProfileValues` gains `heads: Vec<Head>`, at most 16, as the work areas are. An
  empty list means today's behaviour, and the first head is the default.
- **Not in slice 1:** acceleration overrides and spot size (finding 3). No slice-1 criterion reads
  them, so storing them now would be speculative (§5). Each comes with its own slice.
- **Laser profile record: the next record format** (the number is set at merge). The record is
  `deny_unknown_fields` and always written at the current version.
  - `heads` is always written, `[]` when empty. Older formats read it as empty.
  - **Sync consequence.** A device on an older build skips every laser record that the new build
    writes, heads or not. That machine disappears from its list until the device updates. The
    record is never overwritten (ADR 0038 §3, ADR 0062). Criterion 11 holds; this sentence goes
    in the PR.
  - **Spec correction.** "Older readers ignore it" is wrong.
- **Goldens** in `curvyo-laser-core/tests/fixtures/machine_profiles/`:
  - a three-head LM3 record (criterion 3);
  - the previous `newer_format.json` moves up one format.

**H2. The page copy** (`machine_profile_copy.rs`; criteria 3, 6, 9, 10).
- **New keys** in `mfg_profile`:
  - `heads`: one atomic JSON list, as embroidery's `work_areas` in `profile_copy.rs`;
  - `active_head`: the head `id`; absent means the first head.
- **The copy carries its own list.** So a head deleted or renamed in the machine list never changes
  a page (criterion 9; ADR 0098: the copy is the page's machine).
- **Embroidery comparison.** Embroidery needs no active key, because its page size is the pick.
  A head has no such proxy, so `active_head` is stored.
- **Reading `active_head`.** An id that is not in the copy's list reads as the first head, with the
  copy's damage notice. When the list is empty, it is ignored.
- **"Differs from profile"** compares `heads` exactly and never compares `active_head`, which is a
  page choice like the fixture pick.
- **Reset and Update** replace `heads`. They keep `active_head` when its id is still in the list,
  else the first head.
- **The edit.** Picking a head writes `active_head` in one commit, so one undo step (criterion 6).
  For co-editors it is a last-writer-wins register like any page-machine key.
- **`format_version`: one bump at the final PR** (ADR 0065 §4's reason: an older build would drop
  both keys on a field edit). A build before it refuses the file (ADR 0004 §9).
- **As built (H1, H2).** Record format 10; project format 110, shared with 0161 slice 15. The copy
  writes `heads`/`active_head` only when the copy has heads; the record always writes `heads`.
  A head's Max feed takes 1 to 24,000 mm/min as criterion 2 says (UX 1.4's chip); the reader still
  keeps any stored `FeedRate`, so nothing is refused on open.
  - **Migration:** none. An older file opens with no heads and is not rewritten (criterion 10).
- **Goldens** in `curvyo-document-core/tests/fixtures/`:
  - `laser_heads_v<N>.curvyo`: three heads, the second one active;
  - its damaged variant: an unknown `active_head`, and a head with power `"40 W"`;
  - every earlier golden stays byte-identical.

**H3. One resolver for the effective limit** (criteria 4 to 6, 12).
- **The function.** `ProfileValues::effective(&self, active: Option<&str>) -> ProfileValues`
  returns the values with the active head's `max_feed`. An empty head feed means the machine's.
- **The cap.** The value is capped at the machine's `max_feed`: a head never makes the machine
  faster (finding 2).
- **Every job reader takes the effective values.** The editor builds `Job.machine` and the speed
  check context from `effective(..)`. So these follow by construction, with no change at each read:
  - the written feed clamp (`job_numbers.rs` `RunNumbers::of`);
  - the frame feed (`job_write_frame.rs`);
  - the time estimate (`job_timeline.rs`);
  - the gate (`operation_settings_rule.rs` `over_feed`).
- **The plan's first task** lists every `max_feed` read in `curvyo-editor-wasm/src/session` and
  routes it through the resolver. The Machines tab rows keep the record's own values.
- **The G-code.** It carries no head name and no watts. The `; Machine:` header stays the profile
  name.

**H4. Modes are heads** (Frage xrkb B). "LU3-40A 40 W" and "LU3-40A 20 W" are two entries. There
is no nested list and no mode concept.

**H5. Slice 2: watts in the job** (Frage 1d73 B, n9jc A).
- The laser **material record** gains the watts a setting was made for. That is its own record
  bump in slice 2's PR.
- The page's operation settings gain the watts they were set at. That is a project bump in slice
  2's PR.
- Scale power is a pure function in `curvyo-laser-core`: power x old W / new W, capped at 100 %.
  It needs exact percent arithmetic within `PowerPercent`'s step.
- Nothing is built for slice 2 in slice 1.

**H6. Slice 3: spot size** (Frage 41dv). `Head.spot` comes with its record bump, its line-interval
and kerf defaults and the test grid range. Nothing is built for it before.

**H7. CNC and embroidery.** No shared head type (§5, §6: one family until the second needs it). A
CNC spindle head would be a `curvyo-cnc-core` record field of its own, decided then.

**H8. Slice 4: a new ADR, "Machine add-ons driven by the connector" (`needs-customer`).** It
touches the platform (Raspberry Pi hardware access), the connector config and protocol, and
possibly a dependency.
- **Frage 908s answered 2026-12-10** (customer, translated): "A+B; it can also be a USB device. I
  would propose an installable hook for the connector." So both paths are built: the controller
  path (B: `M8`/`M9`, analog flow by `M67`) and a connector path (A) through a hook. What an
  "installable hook" is, is [ADR gy9m](../../docs/adr/gy9m-connector-hooks.md) (Accepted
  2026-12-11, Frage f7gq answered A: executable hooks in
  root-owned directories, enabled by name in `connector.toml` with integer arguments). Nothing is
  built before slice 4 starts; it then builds A. The options
  below are kept as asked.
- **Left to this file when slice 4 starts:** where the flow value lives (operation or machine
  profile, per add-on the controller or the connector path) and its record and project bumps;
  gy9m fixes only the connector side and the job marker.
- **Decision to make.** How the connector sets an air pump's flow.
- **A.** Linux PWM through sysfs (`/sys/class/pwm`) in `curvyo-connector-io`: plain file writes, no
  new dependency, Linux only. A `[addons]` table in `connector.toml`. The flow is a value in the job
  or in a message.
- **B.** Through the controller only: `M8`/`M9` as today (on/off). Analog flow by `M67`/`M68` where
  the firmware has an analog output (grblHAL). No connector hardware at all.
- **C.** A separate network device (an ESP relay) that the connector or app talks to: a new device
  protocol and a second device to pair.
- **Recommendation:** B for on/off (already built), then A for flow. **Default:** B (nothing new).
- **Answer:** A+B, by an installable hook (above).

## Slices 2 to 4 (architect, 2026-12-12)

For criteria 13 to 57 as the PO wrote them on 2026-12-12. All three slices ship in **one PR**
together with `zxzg` slices 2 and 3 and `bjx3` slices 2 to 4. H9 to H22 replace the bump
sentences of H5 and H6 (one bump per number for the whole PR, not one per slice). No new crate
and no new numbered ADR: slice 4 builds ADR gy9m (refined in its section "As built / refined
2026-12-12"), and the laser dialect value amends ADR 0065 (note of 2026-12-12 there).

**H9. Format numbers of this PR** (each raised once, by the first commit that needs it; later
commits of the PR extend the same number, because nothing between them is released).

| Number | From, to | What it carries | First needed by |
|---|---|---|---|
| Project `format_version` | 110, 111 | `op_settings.set_for_w`, head `spot_mm` in the copy's `heads`, `mfg_profile.addons`, `mfg_profile.output_format` `grblhal`, `op_settings.air_flow_pct` | slice 2 |
| Laser material record | 5, 6 | `set_for_w` on a set (and on a pick set) | slice 2 |
| Laser machine-profile record | 10, 11 | head `spot_mm`, `addons`, `output_format` `grblhal` | slice 3 |
| `CONFIG_FORMAT` (connector) | 3, 4 | `[[addons]]` | slice 4 |
| `PROTOCOL_VERSION` (connector) | stays 1 | nothing: every message change is additive (H18) | - |

- If `main` took 111 (or record 11, material 6) before the merge, the PR takes the next free
  number; the lead checks at the rebase.
- **Older readers** (project file: superseded by H23). A build before this PR refuses a 111 project (ADR 0004 §9) and skips the
  laser and material records the new build writes, never overwriting them (criteria 11, 24, 31,
  37). That is the same consequence as slice 1 and goes in the PR text once.
- **Migration: none.** Every new key is optional on read; a 110 project, a format 10 laser record
  and a format 5 material record open unchanged and are not rewritten on open.
- **Goldens, one per slice, never regenerated by a later slice:**
  - `curvyo-document-core/tests/fixtures/laser_watts_v111.curvyo` (slice 2),
    `laser_spot_v111.curvyo` (slice 3), `laser_air_pump_v111.curvyo` (slice 4, both drives on
    two pages) and `laser_addon_damaged_v111.curvyo` (flow 101, an unknown drive);
  - `curvyo-laser-core/tests/fixtures/machine_profiles/format11_spot_air_pump.json`, and
    `materials/format6_set_for_w.json`;
  - the previous `newer_format.json` fixtures move up one number; every earlier golden stays
    byte-identical.

**H10. Remembered watts** (slice 2; criteria 13 to 17, 24, 25).
- **Type.** `OpticalPower` (H1, whole tenths of a W) is the one watts type; spelled
  `set_for_w` (a number with at most one decimal, like `optical_power_w`).
- **Per operation, not per set.** `StoredSettings` gains `set_for_w: Option<OpticalPower>`: the
  watts the operation's numbers were set for. Engrave + Outline has two powers but was set on one
  head; when its two sets come from a material whose sets carry different watts, the main set's
  watts win (Proposal).
- **When it is written** (criterion 15), in `operation_settings_edit.rs`: on a typed power, a
  material pick or refresh, a reset to the default. The value is the material set's `set_for_w`
  when the numbers come from a set that has one, else the active head's watts, else the key is
  removed. Nothing else writes it.
- **Material record** (`material_record.rs`, `material_record_file.rs`): `Set` gains
  `set_for_w: Option<OpticalPower>`, written only when present. It is set where a Test grid cell
  becomes the material's set (`0112` criterion 24), from the page's active head. Earlier sets
  have none and are never changed.
- **Sync** (criterion 25): the field rides the record; no new rule.

**H11. Mismatch and Scale power** (criteria 18 to 22), new module
`curvyo-laser-core/src/head_watts.rs` (pure).
- `mismatch(set_for: Option<OpticalPower>, head: Option<OpticalPower>) -> Option<(OpticalPower,
  OpticalPower)>`: `Some` only when both exist and their tenths differ (exact integers, no
  tolerance needed, §5).
- `scale_power(p: PowerPercent, from: OpticalPower, to: OpticalPower) -> PowerPercent`, integer
  only: `tenths_pct * from_tenths_w / to_tenths_w`, rounded half up, then clamped to
  `PowerPercent::MIN_TENTHS..=MAX_TENTHS` (1 to 100 %). 10 % for 10 W on 40 W is 2.5 %, 40 % for
  40 W on 10 W is 100 % (criterion 19). **Finding:** a result below 1 % becomes 1 %, the field's
  minimum (Proposal; the PR states it).
- **What Scale power changes.** Every power of the operation: main, outline, their typed
  overrides, and an Image operation's Grey mode lowest power (`lowest_power_tenths`, 0 to 100 %,
  same formula, clamped to 0 to 100 % and never above the scaled power). **Finding for the PO:**
  criterion 19 says "every other number stays", but lowest power is a power; left unscaled, 20 %
  lowest under a main power scaled to 2.5 % breaks the image. Default: scaled (Proposal). On an operation linked to a material it writes power **overrides** (the link stays,
  as a typed power does today); then `set_for_w` becomes the head's watts. One commit = one undo
  step "Scale power"; Scale all is one commit over every mismatching operation.
- **The check line** is a gate row of kind warn built in the editor from `mismatch`; it never
  blocks (criterion 21). The G-code never sees watts: `Job` carries no watts field, so
  byte-identity follows by construction; one golden proves it.
- **Head in the machine line** (criterion 23): a view string in the editor, no stored change.

**H12. Spot size** (slice 3; criteria 26 to 32), in `machine_profile_heads.rs`.
- `SpotSize(u16)`: whole hundredths of a mm, 1 to 200 (0.01 to 2.00 mm), its own newtype; the
  same step and range as `Interval`, so `Interval::from_hundredths(spot)` is exact and needs no
  rounding.
- `Head.spot: Option<SpotSize>`, spelled `spot_mm` (two decimals) in the record and in the copy's
  `heads` list, written only when present. "Differs from profile" compares it with the other head
  fields (criterion 30).
- **New operation interval** (criterion 27): where the editor creates an Engrave, Engrave +
  Outline or Image operation, the interval is the picked material set's interval if it has one,
  else the active head's spot, else today's default. Existing operations are never touched
  (criterion 28): nothing re-reads the spot after creation.
- **Test grid range** (criterion 29): a new grid's Interval axis gets min = spot / 2 (hundredths,
  rounded half up) and max = 2 x spot, both clamped to 1 to 200 hundredths; a grid on the page
  keeps its values. A pure function next to `test_param.rs`'s range.
- **No kerf** (criterion 33): nothing is stored or derived for kerf.

**H13. The air pump add-on in the record and the page copy** (slice 4; criteria 34 to 37), new
module `curvyo-laser-core/src/machine_profile_addons.rs` (`machine_profile.rs` stays closed, H1).
- **Types.**
  - `FlowPercent(u8)`: whole percent 0 to 100.
  - `AnalogOutput(u8)`: 0 to 15 (criterion 35, Proposal; grblHAL's real limit is the board's
    count of free analog outputs, H16).
  - `HookAddonId(String)`: `[a-z0-9-]{1,32}`, the id the connector announced. laser-core does
    not depend on `curvyo-connector-core` and does not start to (ADR 0011 edges); the three-line
    check is duplicated and a test in `curvyo-editor-wasm` (which depends on both) checks that
    both accept and refuse the same table of ids.
  - `AirPump { default_flow: FlowPercent, drive: Drive, output: AnalogOutput, hook: Option<HookAddonId> }`
    with `enum Drive { Controller, Hook }`. Both drive values are kept so switching the strip
    back restores the other field (criterion 35: "the stored id stays").
- **Where.** `ProfileValues.addons: Vec<Addon>` with `enum Addon { AirPump(AirPump) }`, at most
  one entry (criterion 34; one kind, one pump). Record: `addons` always written (`[]` when
  empty), as `heads`. Copy: `mfg_profile.addons` as one atomic JSON list, written only when
  non-empty, compared exactly for "Differs from profile", replaced by Reset and Update.
- **JSON of one entry:** `{"kind": "air-pump", "default_flow_pct": 100, "drive": "controller",
  "output": 0, "hook_id": "air"}` (`hook_id` left out when none). An unknown `kind` or `drive`, a
  flow above 100 or an output above 15 is the copy's or record's existing damage path.
- **Operation flow** (criterion 36): `StoredSettings.air_flow_pct: Option<FlowPercent>`, absent =
  the add-on's default; written only by the Air flow field. Without an add-on the key is ignored
  (kept, never shown), so removing and re-adding the pump restores the numbers.
- **`air_assist` stays** as built (ADR 0065): `M8`/`M9` are written exactly as today, the add-on
  only adds the flow lines of H14 and H15.

**H14. The laser dialect value `grblhal`** (criteria 38, 39).
- `OutputFormat` today is `[Grbl]` only, but criteria 38 and 39 branch on a grblHAL laser. It
  gains `GrblHal` (stored `"grblhal"`, label "grblHAL", same file extension), riding record 11 and
  project 111 (ADR 0065: a new value is a format change). The writer is the GRBL writer; the only
  difference is that `M67` lines are written. A grblHAL job without an add-on is byte-identical to
  the same job on `grbl` (golden).
- **Why not read the dialect from the connector:** Export is made from the profile alone (criterion
  42), and the connector reports a firmware name, not what the maker wants written.

**H15. What the job writer emits** (criteria 38 to 42), new module
`curvyo-laser-core/src/job_write_addon.rs`, called by `job_write_grbl.rs` at the start of each
operation, before its first travel, with the laser off.
- **Input.** `Job` gains `air: Option<AirOut>` where `enum AirOut { Analog { output }, Marker {
  id, flow_capable: bool } }`, plus each operation's resolved `FlowPercent` (operation value,
  else default). The editor resolves it:
  - `Controller` drive on `grblhal`: `Analog`; on `grbl`: `None` and the warn row "Analog air flow
    needs grblHAL: no flow written." (criterion 39);
  - `Hook` drive for **Export**: `Marker` always (criterion 42; `flow_capable` true, since the file
    does not know the connector);
  - `Hook` drive for **Send**: `Marker` only when the paired connector's `Addons` lists the id as
    usable, with its `flow`; otherwise `None` and the warn row "Air pump hook is not available on
    the connector: no air flow set." (criterion 42).
- **Lines.** Written when the operation's value differs from the previous operation's, always for
  the first operation:
  - `Analog`: `M67 E<output> Q<flow>`; after the last operation `M67 E<output> Q0`.
  - `Marker`: `G4 P0`, then `(curvyo addon <id> <value>)`; value = flow, or 0/100 when
    `flow_capable` is false (criterion 41). No marker after the last operation: the connector's
    `end` event turns the pump off (gy9m decision 2).
- **Marker grammar** is owned by `curvyo-connector-core::addon` (H17). laser-core formats it with
  one `format!`; a test in `curvyo-editor-wasm` runs every marker the laser writer emits for a
  three-operation job through the core parser.
- **Gate rows** in `job_gate_rows.rs`, kind warn; the checks are inputs the editor passes in, the
  gate holds no connector state.

**H16. `M67` on grblHAL, checked against grblHAL's source on 2026-12-12** (`grblHAL/core`
`gcode.c`, `crossbar.c`).
- `M67` is queued with motion (`add_output_command`); `M68` is immediate. So the controller path
  needs no `G4 P0`, and `M68` must not be used (the buffer would change the flow before the
  previous operation's moves finish).
- `E` must be below the number of free analog outputs, else `Value out of range`; without any
  analog output `M67` is `Unsupported command`.
- `Q` is checked against `xbar_get_analog_range(port)`: for a **PWM** port the range is open
  (no max), and the driver maps Q through the port's configured input range; for a **servo**
  port 0 to 360; for a plain **DAC** port 0 to 2^resolution - 1 (raw value).
- **Decision (Proposal):** Q is the flow in whole percent, 0 to 100, which fits a PWM port set up
  for a 0 to 100 input range. On a DAC or servo output it is wrong. Not testable in CI (spec
  Tests); the demo checks it on the customer's board, and the PR says so. If his output is not a
  0 to 100 PWM port, a "Q at full flow" field is a small follow-up within this story.
- **Failure:** a board that refuses `M67` answers `error`, and the job fails at that line, as any
  refused line today. The first `M67` stands before the first operation's first move, so a board
  with no analog output fails before anything burns.

**H17. The connector side** is ADR gy9m as refined on 2026-12-12 (its section "As built /
refined"): `curvyo-connector-core::addon` (configuration, marker, events, failure decision,
messages), `curvyo-connector-io::hooks` (folders, checks, runner, spawn), the streamer's hold on
the marker, `--hooks-dir`, the shipped `pwm-sysfs` hook, `CONFIG_FORMAT` 4.

**H18. Protocol: stays 1, every change is additive and asked for** (criteria 43, 44, 52, 53).
- The handshake needs equal versions (`handshake.rs`), so a 2 would cut every older app from every
  newer connector and back. All changes are optional fields or new messages.
- **Unknown fields are ignored, not refused** (only `ConnectorConfig` is `deny_unknown_fields`),
  so a new field must never change the meaning of an old one. The rules:
  - `GetAddons` / `Addons`: answered only to the connection that asked; pushed on a change of an
    add-on's usability only to connections that asked; an older connector answers `UnknownType`.
  - `Status` gains `addon_failure: Option<AddonFailure { id, cause }>`, filled only for
    connections that sent `GetAddons`; the state is the existing `Paused`, never a new `State`
    value (an older app's decoder would drop the link on an unknown variant).
  - `Resume` gains `skip_addons: bool` (left out when false); a member's `skip_addons` is
    `OwnerRequired`. No new `ErrorCode`.
- **Goldens** (criterion 57) in `curvyo-connector-core/tests/fixtures/messages/`: `get_addons`,
  `addons` (one usable, one "Hook missing"), `status_paused_addon`, `resume_skip_addons`; the
  marker lines in `fixtures/addon/markers.txt` (valid and invalid); config `connector_addons.toml`
  and `.json`.

**H19. The app side of add-ons** (criteria 43, 44): the watcher (`watch.rs`) sends `GetAddons`
after the first `Status`, as it sends `GetServiceTasks`, and forwards `Addons` as a new
`WatchEvent`; the frontend keeps the last answer per connector in memory (`connectorLink.ts`) and
passes it to the editor at Send. No persistence. `Error { UnknownType }` reads as "Update the
connector for add-ons".

**H20. Size rules.** `machine_profile.rs` (904), `message.rs` (707) and `config.rs` (754) are over
§5's limit: new types go into the new modules named above; `message.rs` gets only enum arms and
`config.rs` only the `addons` field, both counted in the PR.

**H21. Tests and what CI cannot test.**
- laser-core: `scale_power` and `mismatch` tables (19, 18), spot to interval and grid range with
  the clamps (27, 29), record 11 and material 6 round trip, damage cases, `M67` and marker
  writers with goldens and the byte-identical cases (no add-on; `grblhal` without add-on;
  mismatching watts) (12, 21, 34, 38 to 41).
- document-core: the four v111 goldens of H9 (project file: superseded by H23, five feature goldens).
- editor-wasm: the marker round trip and id table (H13, H15), Send without the announced id
  writes no marker (42), the resolver of `AirOut` (39, 42).
- Connector: gy9m refinement R10.
- **Not in CI:** the `M67` scale on a real grblHAL board (H16) and PWM on a real Raspberry Pi.

**H22. Failure behaviour, summed up.** Mismatched watts: a warn line, nothing changes. Analog flow
on GRBL: no `M67`, a warn line. Hook not announced: no marker, a warn line. Board refuses `M67`:
the job fails at that line. A hook call fails: the connector pauses (gy9m decision 3). Never a
blocked Send.

**As built (H9 to H12, slices 2 and 3; implementer 2026-12-12).**
- **Numbers:** project 111, laser record 11, material record 6, each raised once. `newer_format.json` fixtures
  moved to 12 (laser) and 7 (material). Goldens: `laser_watts_v111.curvyo`, `laser_spot_v111.curvyo`,
  `machine_profiles/format11_spot.json`, `materials/format6_set_for_w.json`. The H9 name
  `format11_spot_air_pump.json` is left to slice 4; this golden holds spots only, and slice 4's `addons: []`
  will change record 11's canonical text, so it needs a golden of its own rather than regenerating this one.
- **`set_for_w` in `op_settings` is strict:** a value that is no whole tenth of 0.1 to 1,000 W is the damage
  `BadWatts` (the operation reads as Damaged settings, as every other bad key of the register). A `set_for_w` or
  `spot_mm` key in a record of the format before is damage, as `heads` in a format 9 record.
- **When the watts are stamped:** a typed Power, Use material, Use pick, Reset to material, a material refresh
  (also the save refresh, per page head) and a **new operation** (Proposal: otherwise a new operation never shows a
  mismatch after a head swap). Own numbers keeps them; a typed speed or passes keeps them; the derived fill at save
  writes none. With no head watts nothing is remembered, also when the material set has watts (criterion 14 over
  15; H10's "set's watts else head's" applies only while the head has watts).
- **Material sets:** judging a cell stores the watts of the active page's head when that page's machine is the
  test's laser, else none; a typed set keeps none; Unmark of Best keeps the watts with its numbers (Proposal).
- **Scale power** also scales an Image operation's Grey lowest power (H11 finding, a deviation from criterion
  19's "every other number stays"); the power is clamped to 1 to 100 % (a result below 1 % becomes 1 %). Both
  registers are written by one new command `write_operation_settings_and_options` in one step.
- **Machine line (criterion 23):** the built laser line has no work area ("Ortur LM3 · GRBL"), so the head name
  is inserted after the profile name: "Ortur LM3 · LU3-40A 40 W · GRBL".
- **Spot (H12):** `SpotSize` lives in `head_spot.rs` (`machine_profile_heads.rs` stays under 500 lines). A new
  grid's Interval axis reads the spot through `RecipeDefaults.spot`; an existing grid that changes an axis to
  Interval takes the same default (a freed parameter takes the defaults, criterion 6 of `0112`).

**As built (H13 to H22, slice 4; implementer 2026-12-12).**
- **Numbers:** project 111 and laser record 11 extended, not raised again; `CONFIG_FORMAT` 4 only for a file with
  `[[addons]]`; protocol stays 1. **Deviation (Proposal):** the record writes `addons` only when not empty (H13 said
  always, `[]` when empty), so `format11_spot.json` keeps its bytes and record 11 with an Air pump has its own golden
  `format11_spot_air_pump.json`. `addons` or `grblhal` in a format 10 record is damage.
- **Laser core:** `machine_profile_addons.rs` (`FlowPercent`, `AnalogOutput`, `HookAddonId`, `Drive`, `AirPump`,
  `Addon`), `op_settings.air_flow_pct` (damage `BadFlow`; a material pick, a refresh and Own numbers keep it),
  `OutputFormat::GrblHal` ("grblHAL", "Untested on hardware" in the pick). `job_write_addon.rs`: `AirOut::for_export`,
  `Block.flow`, `Job.air`; the lines go before a block's first move after `M5` under M3, `M67 E<n> Q0` after the final
  `M5`, no marker after the last operation. Send writes through `write_with_air` with the air of the connector's answer.
- **Gate rows (deviation):** the two add-on checks are built in the editor (`output/addon_send.rs`), as slice 2's
  mismatch lines, not in `job_gate_rows.rs`; they never block. An Air pump on the Hook drive without an id shows the
  "not available" check and writes no marker (HUX10).
- **Connector:** core `addon` (config with string fields checked by `check_addons`, so a refusal names its field;
  marker; events; `on_failure`; wire types and `with_failure`). io `hooks` (folders, pure `verdict`, `call`, `Runner`,
  `pwm_sysfs::run`, `sha256_hex`) and `hub/addons.rs`: the GRBL `Stream` holds a job behind a gate until `start` ran and
  at each marker until the lines before it are answered and `set` ran (the marker counts as an answered line, never
  sent); a failed call injects the host's Pause; Resume retries; an owner's `Resume { skip_addons }` skips (a member's
  is `OwnerRequired`); the job's end queues `end`; at start `start_hooks` writes the audit lines and `end stopped`.
  `Status.addon_failure` reaches only connections that sent `GetAddons`. `Addons` carries `end_failed` (HUX11: until
  the next successful `end` or a restart). The marker of an unknown id passes as the empty line `prepare` makes of a
  comment, with a terminal line (the journal, not `jobs.log`: deviation). The watcher sends `GetAddons` after
  `GetServiceTasks` and tells the two `UnknownType` answers apart by their order.
- **Not built in this slice:** the server-level end-to-end test of the `curvyo-hook-pwm-sysfs` binary (R9's second
  test; the logic is tested in `-io`), a hub-level test of Restart from line's values (the core's `values_before` is
  tested), `curvyoctl` integration tests with `[[addons]]` (the core table and the hub's `ApplyConfig` test cover the
  refusals).
- **Not testable in CI:** the `M67` Q scale on a real grblHAL board (H16) and PWM on a real Raspberry Pi with
  `dtoverlay=pwm` and the unit drop-in (criterion 56); both are for the demo.

**H23. Project content as features, not format 111 (implementer, rebase onto ADR dqvc, 2026-12-12).**
`main` froze the project `format_version` at 110 (ADR dqvc). The project half of H9 is therefore not a
number: `CURRENT_FORMAT_VERSION` stays 110 and each new kind of project content is a feature in
`curvyo-document-core/src/features.rs`, listed in a file's manifest only while the document holds it
(`features_used.rs`), its keys written only when not the default (as H10 to H14 already said). The
laser record 11, material record 6, `CONFIG_FORMAT` 4 and `service.json` 2 are separate files with
their own versions and stay as built (ADR dqvc covers the project file only). Levels, by what a build
without the feature does (read on `main`'s laser core):

| Feature | Keys | Level | Why not lower |
|---|---|---|---|
| `laser.head_watts` v1 | `op_settings.set_for_w` | readonly | The strict `op_settings` reader reads an unknown key as Damaged settings: the operation runs nothing (named by the warn check "Damaged settings") and an edit rewrites the settings without the key. A fingerprint cannot help, since the key sits inside the map the older reader rejects. |
| `laser.head_spot` v1 | head `spot_mm` in the copy's `heads` | readonly | The older build burns the same (the spot only seeds defaults) but drops the key on its next edit of `mfg_profile` (ADR 0065 §4), so its save would lose content (ADR dqvc decision 9). |
| `laser.air_pump` v1 | `mfg_profile.addons` (not empty), `op_settings.air_flow_pct` | readonly | The older build runs no pump, drops `addons` on a copy edit and reads an operation with a flow as Damaged settings. |
| `laser.grblhal` v1 | `mfg_profile.output_format` `grblhal` | readonly | The older build reads the copy's format as damaged ("The machine profile of this page is damaged.", Start blocked) and would write a format of its own on a copy edit. |

- **Readonly, not required (Proposal; the veto point for the customer).** By ADR dqvc decisions 3 and 4,
  `required` is for content an older build cannot even show right; each of these it shows as stored, so
  `readonly` is the lowest true level, the same as a new operation kind. What that still allows: an older
  build can Send such a file. An operation holding `set_for_w` or `air_flow_pct` then runs nothing, with
  the warn line "Damaged settings" (rank 25, Warn, not Block); a copy with a hook-driven Air pump and no
  per-operation flow sends **silently** without the pump's markers (the older copy reader ignores
  `addons`). Raising any of the four to `required` is a one-line change in `features.rs` if the customer
  prefers a refusal to that.
- **`since`** is `0.1.0` for all (Proposal: the workspace version the first release carries).
- **Labels** `scale_power`, `scale_all`, `edit_air_flow` are history step labels, not content: an older
  build names an unknown label "Edit" (`curvyo-ui-core` `history_names.rs`), so they need no feature.
- **Goldens** (renamed by feature, regenerated with the feature list): `laser_head_watts_v1.curvyo`,
  `laser_head_spot_v1.curvyo`, `laser_air_pump_v1.curvyo`, `laser_air_pump_damaged_v1.curvyo`,
  `laser_grblhal_v1.curvyo` (grblHAL without an add-on). Each has a test that a build without the
  feature (the manifest entry one version higher) opens it read-only, shows it and refuses to save, and
  that the document without the keys lists no feature. The svg export fixtures are back at 110.

## Build order of the PR (all three specs, 2026-12-12)

Each step builds and passes the gate on its own. The PR's five commits (§8): {1, 2} safety
notices; {3} maintenance units and history; {4} spindle hours and cut metres; {5, 6} watts and
spot; {7, 8, 9} add-ons, hooks, guides.

1. `bjx3` S6 to S8: CNC and plotter texts, the family order, the enumeration test (library-core
   only).
2. `bjx3` S5: frontend: Start, restart, focus pulse, CNC and plotter presses, Machines tab rows.
3. `zxzg` MM8 to MM12: connector-core service units, Days, history, `service.json` 2, wire flag,
   goldens; then `-io` store, Days tick, hub; editor and frontend for the Unit strip and History.
4. `zxzg` MM13 to MM15: spindle clock and cut meter in core, the streamers feed them,
   `SubmitJob.step_um`; editor and frontend: units per family, sections on every family.
5. `qg91` H9 to H11: material record 6, project 111, `set_for_w`, `head_watts.rs`; editor and
   frontend (slice 2).
6. `qg91` H12: record 11, spot, interval default, grid range; editor and frontend (slice 3).
7. `qg91` H13 to H16: add-on record and copy keys, `grblhal`, `job_write_addon.rs`, gate rows.
8. gy9m R1 to R9: connector-core `addon`, `CONFIG_FORMAT` 4, `-io` `hooks` and runner, the
   streamer hold, pause and resume, `--hooks-dir`, `pwm-sysfs`, fixture hooks and tests.
9. H19 and the frontend of slice 4; `docs/guides/connector-hooks.md`, the service guide
   sentences, ADR 0071 and 0065 amendments already written, index rows.

Steps 3 and 4 come before 8 because both change the GRBL streamer (`grbl/stream.rs`): the meters
first, the marker hold on top. Steps 5 to 7 share project 111 and record 11; 5 raises project and
material, 6 raises the laser record, 7 only extends.

## Slice order (slice 1, as written 2026-12-09)

1. **Slice 1, the first one the customer can try end to end** (criteria 1 to 12; one PR,
   record bump and project bump). The commits:
   - (a) core: `Head`, the record, the copy keys, `effective`, goldens;
   - (b) editor: the job built from `effective`, the Machines tab Heads rows, the page pick;
   - (c) frontend.

   To try it: the LM3 with three heads; the estimate and the speed check follow the pick.
2. Slice 2: watts, Scale power, head in the job summary (material record bump, project bump).
3. Slice 3: spot size (laser record bump).
4. Slice 4: add-ons, on ADR gy9m option A (H8; Frage f7gq answered A, 2026-12-11).

## Findings for the PO (each with its default)

1. **Criterion 12 contradicts the code.** `RunNumbers::of` writes an operation's `F` at most at
   `max_feed` (`0029` criterion 21), and the frame feed is clamped too. A head with a lower limit
   therefore changes the written G-code. Only a machine without heads stays byte-identical.
   - Default: reword as "byte-identical for a machine without heads; with a head, feeds above its
     limit are written at the limit, as with the machine's max feed today; no head name or watts in
     the file".
2. **Criterion 2: "feed 1 to the profile's range".** Default: the field takes `FeedRate`'s range,
   and the effective value is capped at the machine's max feed (H3). A higher value is kept but has
   no effect.
3. **Acceleration overrides** (Design) have no criterion. A 40 W head is heavier, so the PO may add
   one. Default: not in slice 1, which keeps one record bump per slice that reads the field.
4. **"What exists today" says `air_assist` is "only used by the job gate".** It writes `M8`/`M9`
   per block (ADR 0065). Default: correct the sentence.
5. **The sync side effect of H1** (older devices skip the record) should be stated in the spec's
   "What changes accepted behaviour". Default: add it.
