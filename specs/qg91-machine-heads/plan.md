# Plan for qg91 Machine heads, slice 1 (heads with limits on a laser profile)

Implementer, 2026-12-11. Criteria 1 to 12 of `specification.md` (prefix `MH`); decisions from `adrs.md` (H1 to H4) and
`ux-notes.md` (HU1 to HU12). Fragen built on their answers or defaults: xrkb B (a mode is its own head), n9jc A and
1d73 B and 41dv A (slices 2 and 3, nothing built), z75e A (each page picks), 889b A. Everything marked
**(Proposal)** is vetoable at the demo.

## Numbers

| What | Number |
|---|---|
| Project `CURRENT_FORMAT_VERSION` (`curvyo-document-core/src/document.rs`) | **109 to 110**: the page copy `mfg_profile` gains `heads` and `active_head` (an older build rewrites the whole map on a field edit and drops both, ADR 0065 §4); label `pick_head`. No migration; a file of 109 opens unchanged with no heads and every export golden only changes its `format_version` |
| Laser profile record format (`machine_profile_file.rs`) | **9 to 10**: `heads` always written (`[]` when empty), formats 5 to 9 read it empty, the key in a format 9 or older record is damage. `newer_format.json` moves to 11 |
| Head ranges | name 1 to 60 characters, power 0.1 to 1,000 W (tenths, `OpticalPower`), max feed `FeedRate` (1 to 100,000), at most 16 heads |

## Affected crates and modules

- `curvyo-laser-core`: new `src/machine_profile_heads.rs` (`Head`, `OpticalPower`, edits, JSON of record and copy,
  `ProfileValues::effective`); `heads` in `ProfileValues`; `active_head` in `ProfileCopy` (`machine_profile_copy.rs`
  keys `heads`, `active_head`); record format 10 (`machine_profile_file.rs`); goldens in `tests/fixtures/machine_profiles/`.
- `curvyo-document-core`: `ProfileChange::PickHead` and its label, format 110 and its doc comment, golden
  `tests/fixtures/laser_heads_v110.curvyo` and its damaged variant, the export goldens' version number.
- `curvyo-ui-core`: history names `pick_head`.
- `curvyo-editor-wasm`: `machines/heads.rs` (Machines tab rows, edits as steps), `machine_input` and every other
  `max_feed` reader of the page through `ProfileCopy::effective`, the Head pick on the Machine group, wasm exports.
- `frontend`: `HeadsGroup` in `MachineBody.tsx`'s siblings, the Head pick in `MachineGroup`, view types, host calls.
- Docs: `docs/design-system.md` rows, `docs/guides` if a guide names the record format, spec stays untouched except
  its `Status:` (the lead sets it).

## Tasks (build order, each test-first)

- [x] **1. Core: head, units, edits** (MH 1, 2, 7). `machine_profile_heads.rs`: `OpticalPower` (tenths of a W,
  1 to 10,000), `Head { id, name, optical_power, max_feed }`, `HeadError` (`thiserror`, the three chips' texts),
  `add_head` (first free "Head n", at most 16), `set_head_name/power/feed` (empty power or feed stores "empty",
  out of range is an error and changes nothing), `delete_head`. Tests first (unit): name 1 and 60 ok, 61 and
  blank refused, power 0.1 and 1000 ok, 0 and 1000.1 refused, feed 1 and 100000 ok, 0 refused, power stored as
  entered (40 gives 40.0, 0.1 stays 0.1), the 17th head refused, first free number after a delete.
- [x] **2. Core: the effective limit** (MH 3, 4, 5, 12). `ProfileValues::effective(active)`: the active head's feed
  capped at the machine's, an empty head feed or no heads gives the machine's; unknown id reads as the first head.
  Tests first: 18000 head on a 24000 machine gives 18000, on a 12000 machine gives 12000, "Laser 10 W" with empty
  feed gives the machine's, no heads is the identity.
- [x] **3. Core: record format 10** (MH 10, 11). `heads` in the record, validation (ids, names, duplicates, at most
  16), goldens `format10_heads.json` (three LM3 heads, byte for byte), the previous `format9_motion.json` reads as
  no heads and writes as 10, `heads` in a format 9 record is damage, `newer_format.json` is 11. Tests first.
- [x] **4. Core: the page copy** (MH 8, 9, 10). `ProfileCopy.active_head`, keys `heads` and `active_head` written only
  with heads (so a page without heads stores byte for byte what it stored), read per head (a damaged head skipped
  and counted, a damaged power or feed reads empty and counts, an unknown active id reads as the first head and
  counts), `differs` compares heads and never the active head, `ProfileCopy::of_keeping` (Reset and Update keep the
  pick while its id is in the list, else the first). Tests first.
- [x] **5. Document: format 110 and `PickHead`** (MH 6, 10). Version constant and doc comment, label, history name,
  goldens `laser_heads_v110.curvyo` and `laser_heads_damaged_v110.curvyo`, export goldens. Tests first.
- [x] **6. Editor: the job follows the head** (MH 4, 5, 6, 12). Every `max_feed` read of the page that is a limit
  (job input, speed check text, row numbers) goes through `ProfileCopy::effective`; the Speed field's bar, the
  typed-number range, the test grid and materials keep the machine's value (HU6). Tests first: estimate and gate
  with the 18000 case, G-code byte-identical without heads, a lower limit clamps `F` and the frame feed.
- [x] **7. Editor: pick a head** (MH 3, 6). `pick_machine_head` (one step "Change head"), `heads` in the Machine
  group JSON, Reset and Update pages keep the pick. Tests first: one undo step, estimate recalculates, a stored
  unknown pick reads as the first.
- [x] **8. Editor: the Machines tab** (MH 1, 2, 3, 7, 8). `heads` in `MachineRowView` (own laser rows only), keys
  `head.<i>.name|power|feed|delete`, `add_machine_head` (random id from the caller), steps "Add head", "Rename head",
  "Edit head", "Delete head", the follow offer after each. Tests first.
- [x] **9. Frontend** (MH 1, 2, 3, 8). `HeadsGroup` (work-area look, inline delete, derived placeholder), the Head
  pick in `MachineGroup`, types and host calls. Tests first (vitest acceptance file).
- [x] **10. Docs** design-system rows; spec Status is the lead's.

## Validation

`cargo fmt`, clippy (native and wasm32 for `curvyo-editor-wasm`), nextest for `curvyo-laser-core`,
`curvyo-document-core`, `curvyo-ui-core`, `curvyo-editor-wasm`, then `npm run build:wasm`, `tsc`, `npm test`, `oxlint`.

## Commits (3)

1. `feat(curvyo-laser-core)`: tasks 1 to 4 (record format 10, copy keys, effective limit).
2. `feat(curvyo-editor-wasm)`: tasks 5 to 8 (format 110, the job follows, the pick, the Machines tab).
3. `feat(frontend)`: tasks 9 and 10.

---

# Plan for slices 2 and 3 (head in the job; spot size and test grid)

Implementer, 2026-12-12. Criteria 13 to 33 (`MH`); decisions `adrs.md` H9 to H12 and the build order steps 5 and
6; `ux-notes.md` sections 12, 13, 15 and 17 (HU13 to HU20, HUX7 to HUX16). Frage 41dv built on recommendation B.
Slice 4 (criteria 34 to 57) is not part of this plan.

## Numbers

| What | Number |
|---|---|
| Project file | features `laser.head_watts` (`op_settings.set_for_w`) and `laser.head_spot` (head `spot_mm` in the copy's `heads`), readonly; `format_version` stays 110 (ADR dqvc, `adrs.md` H23; first built as format 111, replaced at the rebase) |
| Laser material record (`material_record_file.rs`) | **5 to 6**: `set_for_w` on a set and a pick set, written only when present; the key in a format 5 or older record is damage; `newer_format.json` moves to 7 |
| Laser machine-profile record (`machine_profile_file.rs`) | **10 to 11**: head `spot_mm`, written only when present; the key in a format 10 record is damage; `newer_format.json` moves to 12 |

## Tasks (build order, each test-first)

- [x] **11. Core: `head_watts.rs`** (MH 15, 18, 19, 20). `mismatch(set_for, head)` (exact tenths), `scale_power` (integer,
  half up, clamped 1 to 100 %), `scale_lowest` (0 to 100 %, never above the scaled power), `remembered(set_w, head_w)`
  (`head_w.map(|h| set_w.unwrap_or(h))`: nothing without head watts, criterion 14 over 15). Tests: 10 % 10 W on 40 W is
  2.5 %, 40 % 40 W on 10 W is 100 %, 1 % 10 W on 1000 W is 1 %, equal tenths no mismatch.
- [x] **12. Core: `set_for_w` in `op_settings`** (MH 15, 24). `StoredSettings.set_for_w`, key `set_for_w` (watts, one
  decimal), a bad value is the damage `BadWatts`; Scale power on stored settings (own numbers change, a link gets power
  overrides). Tests: round trip, damage, absent reads none.
- [x] **13. Core: material record 6** (MH 16, 17, 24, 25). `Set.set_for_w`, written only when present (sets and pick
  sets); `judge` takes the watts; `unmark` keeps them (Proposal); typed sets carry none. Goldens
  `materials/format6_set_for_w.json`, every format 5 golden reads unchanged, `set_for_w` in format 5 is damage,
  `newer_format.json` is 7.
- [x] **14. Core: spot size** (MH 26, 27, 29, 30, 31). `head_spot.rs`: `SpotSize` (hundredths, 1 to 200), `Head.spot`,
  chip "Spot size is 0.01 to 2 mm.", `spot_mm` in the record and the copy, `new_interval(set_interval, spot)`,
  `grid_interval_range(spot)` (s/2 half up, 2s, clamped); `RecipeDefaults.spot`. Record 11, golden
  `machine_profiles/format11_spot.json`, `spot_mm` in format 10 is damage, `newer_format.json` is 12.
- [x] **15. Document: format 111, `scale_power` and `scale_all`** (MH 19, 20, 24, 31). Version and doc comment, one
  command writing `op_settings` and `op_options` of several operations in one step, labels and history names, goldens
  `laser_watts_v111.curvyo` and `laser_spot_v111.curvyo`, export goldens' version. Replaced at the rebase onto ADR
  dqvc: features `laser.head_watts`, `laser.head_spot` (`adrs.md` H23), goldens `laser_head_watts_v1.curvyo`,
  `laser_head_spot_v1.curvyo`, export goldens back at 110.
- [x] **16. Editor: remembered watts and the checks** (MH 13 to 23). Stamp `set_for_w` on a typed Power, Use material,
  Use pick, a material refresh, Reset to material and a new operation (Proposal); Own numbers keeps it. Settings view
  sends the head's watts; Output checks get the mismatch lines with an acting button and the fold at 10; Scale power
  and Scale all; the machine line names the head; the Materials tab set view sends its watts; judging stamps the page's
  head watts when the page's machine is the test's. Tests: one undo step, G-code byte-identical with a mismatch.
- [x] **17. Editor: spot size** (MH 26 to 30, 32). `head.<i>.spot`, the Head pick's detail, a new Engrave / Engrave +
  Outline / Image takes the spot as its interval unless the material set has one, a new Test grid's Interval axis.
- [x] **18. Frontend** (MH 13, 17 to 20, 23, 26). Watts line under Power, `for 40 W` in the set heading, the check's
  acting button and the fold, the Spot size line, the Head pick's detail truncation. Vitest.
- [x] **19. Docs** design-system rows, `adrs.md` as built, `specs/README.md` format row.

## Commits (3)

1. `feat(curvyo-laser-core)`: tasks 11 to 14 (material record 6, laser record 11).
2. `feat(curvyo-editor-wasm)`: tasks 15 to 17 (project 111).
3. `feat(frontend)`: tasks 18 and 19.

---

# Plan for slice 4 (add-ons, air pump flow)

Implementer, 2026-12-12. Criteria 34 to 57 (`MH`); decisions `adrs.md` H13 to H22, ADR gy9m (option A, "As built /
refined" R1 to R10); `ux-notes.md` section 14 (HU21 to HU32). Build order steps 7 to 9 of `adrs.md`.

## Numbers

| What | Number |
|---|---|
| Project file | features `laser.air_pump` (the copy's `addons`, `op_settings.air_flow_pct`) and `laser.grblhal` (`output_format` `grblhal`), readonly (`adrs.md` H23) |
| Laser machine-profile record | stays **11** (raised by slice 3): `addons` (written only when not empty, Proposal: keeps `format11_spot.json` byte-identical) and `grblhal`; either in a format 10 record is damage |
| `CONFIG_FORMAT` (connector) | **3 to 4**, needed only by a file with `[[addons]]` |
| `PROTOCOL_VERSION` | stays 1: `GetAddons`, `Addons`, `Status.addon_failure`, `Resume.skip_addons` are additive |

## Tasks (build order, each test-first)

- [x] **20. Core: the Air pump** (MH 34, 35, 37). `machine_profile_addons.rs`: `FlowPercent`, `AnalogOutput`,
  `HookAddonId`, `Drive`, `AirPump`, `Addon`, edits with chips, record and copy JSON (strict and lenient).
  Golden `machine_profiles/format11_spot_air_pump.json`.
- [x] **21. Core: `air_flow_pct` and `grblhal`** (MH 36, 38, 39). `StoredSettings.air_flow_pct` (damage `BadFlow`;
  a material pick and refresh keep it), `OutputFormat::GrblHal` (label "grblHAL", same extension).
- [x] **22. Core: the writer** (MH 38 to 41). `job_write_addon.rs`: `AirOut` (`for_export`), `block_flow`, the
  `M67` and marker lines at each changed flow, laser off; `Job.air`, `Block.flow`. Goldens in
  `tests/fixtures/output/addons/`.
- [x] **23. Document: format 111 extended** (MH 37). Doc comment, goldens `laser_air_pump_v111.curvyo`,
  `laser_addon_damaged_v111.curvyo`. Replaced at the rebase onto ADR dqvc by the features of `adrs.md` H23.
- [x] **24. Connector core `addon`** (MH 40, 41, 45, 47, 48, 50, 52 to 54, 57). Configuration and validation
  (`CONFIG_FORMAT` 4 only with `[[addons]]`), marker grammar, events and their environment, `values_before`, failure
  decision, `GetAddons`/`Addons`, `Status.addon_failure`, `Resume.skip_addons`, goldens.
- [x] **25. Connector io `hooks`** (MH 46, 48, 51, 55, 56). Folders and the pure verdict, spawn with the cleared
  environment, runner thread with an injected limit, `pwm_sysfs::run`, the SHA-256 audit line.
- [x] **26. Streamer, hub and server** (MH 49 to 55). Marker hold in `grbl/stream.rs`, runner calls outside the hub
  lock, pause on failure, Resume and Resume without the add-on, `end stopped` at start, `--hooks-dir`, the
  `curvyo-hook-pwm-sysfs` binary, `apply-config` refusals.
- [x] **27. Editor** (MH 34 to 39, 42 to 44). Machines tab add-on keys and steps, the Air flow field, `AirOut` for
  Send from the connector's answer, the two Output checks, `GetAddons` in the watcher, id table and marker round
  trip against the connector core.
- [x] **28. Frontend** (MH 34 to 36, 43, 44, 52, 53). `AddOnsGroup`, the Air flow field, Connection group lines,
  the pause line and "Resume without the add-on".
- [x] **29. Docs** `docs/guides/connector-hooks.md`, `specs/README.md` rows, `adrs.md` as built.

## Not automated

The `M67` Q scale on a real grblHAL board (H16) and PWM on a real Raspberry Pi (criterion 56): the customer tries both
at the demo.
