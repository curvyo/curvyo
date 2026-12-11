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
