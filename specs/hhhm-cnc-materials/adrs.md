# ADRs for hhhm CNC materials (range model)

Architect, 2026-12-08, for the rebuilt `specification.md` (slice 1, criteria 1 to 24; slice 2 only
where a stored shape must not block it). This file replaces the notes CM1 to CM10 written for the
rejected per-tool-kind model; none of them holds any more. Everything here is a **(Proposal)**
unless it quotes a criterion or an ADR. Fragen ak9h, 16j2 and 0twa are designed on their defaults
(A, A, A).

## ADRs this feature depends on

- **ADR 0097** §4 (record envelope, `kind`, versions per kind per directory), §5 (CNC tools), §6
  (project bumps). Extended, not replaced: a fourth kind `cnc` in `materials/` (Frage xrad A), and
  a CNC material that holds ranges, from which the app calculates a tool's numbers. **No new ADR**:
  no crate, directory, trait, host command or dependency is added. The dated note under ADR 0097
  that #639 added is rewritten (slice plan, commit 4).
- **ADR 0054** and `0150` (stored numbers keep a page running when the library lacks the record):
  MR11.
- **ADR 0055** (`material-order.json` holds every kind's ids).
- **`specs/0161-cnc-output/adrs.md`** CN1 (units as newtypes), CN20 (the effect cache key holds no
  feed, spindle speed or step-down), CN22 to CN24 (tool record, library, page tool copies), CN50
  (a tool record is written at the lowest format that holds its content).

## Decisions

**MR1. What happens to the code of PR #639.** The rebuild deletes; it never layers the new model
over the old one. After the last commit, this search finds nothing:
`rg -w 'ChipLoad|PlungePct|DepthPct|pct_unit|SpeedBy|MaterialRow|V_BIT_FLUTES|has_flutes|STARTING_POINT|row_numbers|RowFault|NumbersCheck|check_text|limit_checks|kind_word|switch_cnc_material_speed|add_cnc_material_row|remove_cnc_material_row' curvyo-cnc-core curvyo-editor-wasm/src/session/cnc curvyo-editor-wasm/src/wasm_cnc.rs curvyo-editor-wasm/tests`.
- The search is scoped on purpose: the laser and cutter code legitimately use `MaterialRow`,
  `check_text` and `kind_word`.
- The CNC frontend files and `docs/cnc-materials.md` are checked for the words "estimate",
  "Starting point" and "row" of a tool kind.

`curvyo-cnc-core/src/`:
- `units.rs` **reshaped**: `CuttingSpeed` stays. `ChipLoad` is **renamed and widened** to
  `FeedPerTooth` (MR2). `pct_unit!`, `PlungePct` and `DepthPct` are **deleted**. `Span<T>` and
  `SafeRange` are added (MR2).
- `material.rs` **reshaped**: keeps `MATERIAL_COPY_FIELD`, `CncMaterial { id, modified, name }`,
  `renamed`, `copy_json` and `of_copy_json` (new body, MR11), and the private `number` text parser.
  **Deletes** `kind_word`, `SpeedBy`, `MaterialRow`, `Field`, `row`, `with_row`, `without_row`,
  `edit_field(kind, ..)`, `switch_speed`, `rows_json` and `rows_of_json`. **Adds** the fields
  `cutting: Span<CuttingSpeed>`, `fz: Span<FeedPerTooth>` and `note: String` (at most 200
  characters), `edit(field, text)` for `cutting_min`, `cutting_max`, `fz_min`, `fz_max` and
  `note` (refusal text names the range; a min above its max is refused, nothing clamped,
  criterion 1), `SAFE_RANGE_FIELD` (MR11), and `CncMaterial::new(id, name, modified)`, which takes
  Softwood's numbers (criterion 4).
- `material_calc.rs` **new**: the pure calculation of MR3 and MR4.
- `material_feeds.rs` **reshaped** to the order of sources (MR5). It keeps `NumberSource` and
  `ToolNumbers` (new fields) and `numbers_for` (new signature). **Deletes** `V_BIT_FLUTES`,
  `Derived`, `RowFault`, `RowNumbers`, `row_numbers`, `derive`, `rpm_from_cutting`,
  `NumbersCheck` and `check_text`. The private `cut` and `fitted` text helpers move to
  `cutter_checks.rs`.
- `material_checks.rs` **deleted** (`limit_checks`). Material numbers are limited by
  construction, so the feed and plunge lines have nothing left to check. The typed-spindle line
  moves to `cutter_checks.rs`.
- `cutter_checks.rs` **new**: the warn lines of an operation's cutter (MR8).
- `material_file.rs` **kept in structure**: `read_cnc_material_record`,
  `write_cnc_material_record`, `is_cnc_material_record`, `merge_cnc_material_record`,
  `MaterialError` and format 8 stay. The body changes from `rows` to ranges and a note (MR10).
- `material_starters.rs` **reshaped**: it keeps `starters`, `starter`, `is_starter` and
  `STARTER_IDS` (now nine). **Deletes** `STARTING_POINT`, the `Starter` and `Numbers` shapes,
  `row` and the test that keeps the starters under the built-in router. **Adds** `STARTER_SOURCE`
  (MR12).
- `tools.rs`, `tool_file.rs`, `profile.rs`, `profile_file.rs`, `profile_copy.rs`, `builtins.rs`,
  `operation_options.rs`, `job.rs` and `gcode/mod.rs`: additive (MR6, MR7, MR9, MR11).
  `ToolKind::has_flutes` is **deleted**.
- `lib.rs`: the exports follow.

`curvyo-cnc-core/tests/`:
- `material_records.rs` and `material_goldens.rs` are rewritten.
- In `fixtures/materials/`, `cnc_material_all_kinds.json`, `cnc_material_empty.json` and
  `cnc_material_unfinished_row.json` are deleted. They are replaced by `cnc_material.json` and one
  `cnc_material_damaged_<reason>.json` per reason (MR10).
- `cnc_starters.json` and `fixtures/cnc_grbl_material_derived.nc` are regenerated (MR13).
- `cnc_grbl_material_feeds.nc` (0161, merged) stays byte for byte.

`curvyo-editor-wasm/src/session/cnc/`:
- `material_library.rs` **kept**, with type changes only.
- `material_commands.rs` **reshaped**:
  - It keeps add, Duplicate, rename, delete, Save to library, `use_cnc_material` and the journal
    plumbing.
  - `edit_cnc_material(id, field, text)` takes the MR1 fields.
  - **Deletes** `switch_cnc_material_speed`, `add_cnc_material_row` and `remove_cnc_material_row`.
  - **Adds** `set_cnc_safe_range(pct)`, the page step "Safe range".
- `material_page.rs` **reshaped**:
  - It keeps `stored_material_copy`, the live-first `resolve_cnc_tools` and
    `refresh_cnc_material_copies`.
  - `resolve_cnc_tools` now also passes the page's `SafeRange` and the profile copy.
  - **Adds** a per-operation `operation_numbers(op)`, used by the job and the operation row.
  - `numbers_checks` is rewritten to the MR8 lines.
- `material_view.rs` **rewritten**:
  - **Deletes** `short_word`, `line_tool`, `field`, `speed_field`, `other_fields`,
    `starter_lines` and `kind_block`.
  - `material_row` shows the six numbers, the note and criterion 5's result line.
  - `cnc_material_options` (the pick) is kept.
  - `operation_sources` shows the Source, the slider row, the Reason lines, and v_c' and f_z'.
- `material_tests.rs` and `material_starter_tests.rs` are rewritten.
- `material_sync_tests.rs` is kept, with the new record bodies.
- `session/cnc/material.rs` is the 0161 slice 9 height-map simulation. It is **not** part of this
  feature: do not touch it.
- `mod.rs`: `CncPage` gains `safe_range: SafeRange`. The tool command and profile editor fields
  go into `tool_commands.rs` and `session/machines/fields.rs` and `values.rs`. The bindings go into
  `wasm_cnc.rs`.

Elsewhere:
- `curvyo-editor-wasm/tests/`: `cnc_page_format_v106.rs` and the fixtures `cnc_page_v106.curvyo`
  and `cnc_page_damaged_v106.curvyo` are regenerated (MR11), and `cnc_material_cpu_time.rs` is
  updated.
- `curvyo-document-core/src/document.rs`: the version-106 doc paragraph is rewritten (MR11).
- Frontend: `CncMaterialsGroup.tsx`, `CncOperationNumbers.tsx`, `CncInfo.tsx`,
  `cncMaterialsText.ts` and their two tests.
- Docs: `docs/cnc-materials.md` is rewritten, and the technical-debt row "The CNC starter
  materials are unverified..." is deleted (criterion 3).

**MR2. Units** (CLAUDE.md §5, CN1), in `units.rs`:
- `CuttingSpeed`: whole m/min, 1 to 2,000 (u16), as built.
- `FeedPerTooth` (was `ChipLoad`):
  - Whole µm, 1 to **2,000** (u16; 0.001 to 2 mm, criterion 1).
  - `from_mm(mm)` accepts a value within 1e-6 of a whole µm, the explicit read tolerance of a
    three-decimal value.
  - `um()`, `nm() -> i64` and `mm()`.
- `Span<T: Copy + PartialOrd>`, a validated pair: `new(min, max) -> Option<Self>` (min ≤ max),
  `min()` and `max()`. Two concrete uses justify the generic (§5): `Span<CuttingSpeed>` and
  `Span<FeedPerTooth>`. The spindle range does **not** use it: `CncValues` keeps `spindle_max` and
  gains `spindle_min` (MR9), so no merged code changes shape.
- `SafeRange(u8)`: whole percent 0 to 100 in steps of 5 (criterion 12). `new(n) -> Option` refuses
  anything else. `DEFAULT = 25` (Frage 16j2 A). `get()`.
- Reused: `Rpm`, `Flutes` (1 to 8), `ToolDiameter` (0.1 to 25 mm, `um()`), `FeedMmMin`,
  `StepDown`, `Depth`.

**MR3. Fixed point, not f64, for f_z.**
- **Representation:**
  - The stored ends are whole µm.
  - The window ends are whole **nanometres** (`i64`). They are exact, because 1.5 % and 3 % of a
    diameter in whole µm are `d_um × 15` and `d_um × 30` nm.
  - The picked f_z is in **hundredths of a nm**: `low × 100 + p × (high − low)`, with p in whole
    percent. It is exact.
  - The picked v_c is in **hundredths of m/min**: `vc_min × 100 + p × (vc_max − vc_min)`.
- **Why:** f64 loses the 0.001 mm steps exactly where they matter. 0.015 × 3.175 is
  0.047624999… in f64, and the Acrylic 3.175 mm row's feed is exactly 2,857.5 mm/min. Half-up, that
  is 2,858 (the spec's value) only in integers. That row is the regression pin.
- **The only f64 step** is n, because it involves π. Every comparison (window collapse, the
  diameter cut, spindle and feed limits, rubbing) is between integers and needs no tolerance.

**MR4. The calculation, `material_calc.rs`** (criteria 11, 13, 14, 17, 18). It holds pure functions,
no document and no I/O.

```rust
pub const FZ_BAND_LOW_PER_MILLE: i64 = 15;   // 1.5 % of d (Frage ak9h A)
pub const FZ_BAND_HIGH_PER_MILLE: i64 = 30;  // 3 % of d
pub const PLUNGE_PCT: u64 = 40;
pub struct FzWindow { pub low_nm: i64, pub high_nm: i64, pub by_diameter: bool }
pub fn fz_window(fz: Span<FeedPerTooth>, d: ToolDiameter) -> FzWindow;
pub struct MachineLimits { pub spindle_min: Rpm, pub spindle_max: Rpm, pub feed: FeedMmMin, pub plunge: FeedMmMin }
impl MachineLimits { pub fn of(values: &CncValues, moves_z: bool) -> Self; } // feed = lowest max_rate of X,Y (and Z if moves_z); plunge = Z's
pub enum Reason { SpindleLimited { actual_vc: u32, above: bool }, FeedLimited { limit: u32 }, PlungeLimited { limit: u32 }, Rubbing { actual_fz_centi_nm: i64 } }
pub struct Calculated { pub vc_centi: u32, pub fz_centi_nm: i64, pub window: FzWindow, pub rpm: Rpm, pub feed: FeedMmMin, pub plunge: FeedMmMin, pub actual_vc_centi: u32, pub actual_fz_centi_nm: i64, pub reasons: Vec<Reason> }
pub fn calculate(material: &CncMaterial, tool: &Tool, limits: &MachineLimits, p: SafeRange) -> Option<Calculated>;
pub fn reason_text(reason: &Reason) -> String;      // at most 70 characters
pub fn default_step_down(d: ToolDiameter) -> StepDown;
```

**Order of steps.** Each step uses the previous step's rounded number.
1. **Window:**
   - `high = min(fz_max_nm, d_um × 30)` and `low = max(fz_min_nm, d_um × 15)`.
   - If `low > high`, then `low = high`.
   - `by_diameter` is true when the window differs from the material's range.
2. **Pick:** `vc_centi` and `fz_centi_nm` as in MR3. One p drives both.
3. **Spindle speed:**
   - `n_raw = (vc_centi × 10_000 / (π × d_um)).round()` (f64, half away from zero).
   - `n = clamp(n_raw, spindle_min, spindle_max)`.
   - If `spindle_max` is 0, the result is `None`, and the tool runs on its Default numbers.
4. **Feed:**
   - `vf_raw = (n × z × fz_centi_nm + 50_000_000) / 100_000_000`, in whole mm/min, half up.
   - z is the tool's flutes, on every kind.
   - If `vf_raw > ⌊limits.feed⌋`, then `v_f = ⌊limits.feed⌋` and the reason is `FeedLimited`.
   - v_f is at least 1, the unit's floor.
5. **Plunge:**
   - `plunge = (v_f × 40 + 50) / 100`, then limited to `⌊limits.plunge⌋` (reason `PlungeLimited`,
     finding 9). It is at least 1.
   - **A Drill's plunge is v_f itself:** a drill's feed is its plunge, n × z × f_z (finding 8).
6. **Actual values:**
   - `actual_vc_centi = round(n × π × d_um / 10_000)`.
   - `actual_fz_centi_nm = v_f × 10^8 / (n × z)`. For display it is rounded to 3 decimals, half up
     ("0.042").
7. **Reasons:**
   - `SpindleLimited` only when n was limited **and** the whole-m/min v_c' (half up) lies outside
     `[vc_min, vc_max]`. `above` is true when the minimum raised it (finding 4).
   - `Rubbing` only when feed-limited and `v_f × 10^8 < low_nm × 100 × n × z` (criterion 14).
   - No Reason for the diameter cut: the slider row shows the window (finding 5).
   - `SpindleLimited` and `Rubbing` are also output-group warns (criteria 13 and 14). The others
     are row lines only.

**Depth per pass:** `default_step_down(d)` returns `max((d_um + 1) / 2, 100)` µm (half up), so 3.175 mm
gives 1.588 mm (shown as 1.59) and 6 mm gives 3 mm. A tool under 0.2 mm takes 0.1 mm, the smallest
step-down.

**Display:** v_c shows whole m/min, half up, so 312.5 shows as 313 (finding 6). f_z and the window
ends show 3 decimals, half up.

**MR5. Test pins** (criteria 15, 17, 22). I recomputed every number in integer arithmetic.
Position 25 %, spindle 2,000 to 24,000 rpm, no feed limit unless stated:

| Case | window (mm) | f_z pick | n_raw → n | v_f | plunge | v_c' | reasons |
|---|---|---|---|---|---|---|---|
| MDF 3.175, z 2 | 0.050–0.09525 | 0.0613125 | 31,330 → 24,000 | 2,943 | 1,177 | 239 | SpindleLimited below |
| MDF 6, z 1 | 0.090–0.180 | 0.1125 | 16,579 | 1,865 | 746 | 313 | none |
| Acrylic 3.175, z 2 | 0.047625–0.09525 | 0.05953125 | 27,570 → 24,000 | **2,858** (exactly 2,857.5) | 1,143 | 239 | none (inside 200–500) |
| Acrylic 6, z 1 | 0.090–0.100 | 0.0925 | 14,589 | 1,349 | 540 | 275 | none |
| MDF 3.175, z 2, feed limit 2,000 | as row 1 | as row 1 | 24,000 | 2,000 | 800 | 239 | SpindleLimited, FeedLimited, Rubbing (f_z' 0.04167) |
| Stainless **25 mm**, z 2 | 0.030–0.030 | 0.030 | 637 → 2,000 | 120 | 48 | 157 | SpindleLimited above |

- **Window table of criterion 17:** every cell is right. MDF 1 mm gives 0.030 for both ends,
  Hardwood 3.175 mm gives 0.047625 to 0.090 with a pick of 0.05821875, and Hardwood 8 and 12 mm
  give 0.090 for both ends.
- **Ends of the slider:** p = 0 % and p = 100 % give the window ends and the range ends. MDF 6 mm,
  z 1, spindle 0 to 100,000: at 0 % n is 13,263 and v_f 1,194; at 100 % n is 26,526 and v_f 4,775.
- **Further pins:**
  - Spindle minimum 0, and a maximum equal to the minimum.
  - v_f floor: Stainless, 25 mm, z 1, spindle 0 to 13. n is limited to 13, and 13 × 0.030 is 0.39,
    which rounds to 0. The pin asserts v_f is 1.

**MR6. Order of sources and the numbers per operation** (criteria 16, 18, 19, 24).
- **The order is unchanged:** Typed (per number on the operation), then Tool (the tool's own row
  of the page's name, `0161` criterion 63), then Material (`calculate`), then Default (the tool's
  own numbers).
- **API:**
  - `numbers_for(tool: &Tool, page: &PageMaterial<'_>, limits: &MachineLimits) -> ToolNumbers { tool, source, calc: Option<Calculated> }`.
  - `PageMaterial { name: Option<&str>, material: Option<&CncMaterial>, safe_range: SafeRange }`.
  - Under Material, the returned tool carries rpm n, feed v_f, plunge and `default_step_down(d)`.
- **A tool-row-only name** (the page's Material names no CNC material, and the used tool has no
  row of that name) still gives **Default** plus the merged `no_feeds_text` line (`0161` criterion
  64), never Material.
- **Step-down from the material applies only when the Source is Material.** The tool's stored
  `step_down` stays its Default number. Without a material every job and golden is unchanged
  (criterion 24, finding 7). An operation has no typed step-down override; none is added.
- **Numbers are per operation:** an operation may override the slider (criterion 12), and its
  feed limit depends on its kind. `operation_numbers(tool, page, values, settings)` in
  `material_feeds.rs`:
  - takes `p = settings.safe_range.unwrap_or(page.safe_range)` and
    `MachineLimits::of(values, kind == VCarve)`;
  - for a **V-carve** under Material, sets the step-down to `min(settings.depth, StepDown::MAX)`
    (full Max depth in one pass up to 25 mm, criterion 19).
  - The editor builds each `JobOperation.tool` from it.
  - The Tools tab rows (criterion 5) use `numbers_for` at the page's p with the X and Y limit.
- **Typed spindle speed (criterion 16, Proposal):**
  - `OperationSettings.rpm: Option<Rpm>`, key `rpm` in `op_settings`, applied as
    `s.rpm.unwrap_or(op.tool.rpm)`, as feed is in `job.rs:305`.
  - The tool's `edit` keeps refusing an rpm above `spindle_max`.

**MR7. The S word inside one tool run.**
- **The problem:** `tool_runs` starts a run only when the tool id changes, and `gcode/mod.rs`
  writes `M3 S` only at the start and at each tool change. Two operations on one tool with
  different n (an operation's own slider, or a typed rpm) would run the second at the first's
  speed, at the wrong chip load.
- **Decision:**
  - The editor puts each operation's final rpm, typed or calculated, into its
    `JobOperation.tool.rpm`.
  - `ToolRun.tool` is already a clone of the first operation's tool, so the start `M3 S`,
    `tool_change.rs` and `gcode/m6_change.rs` stay as they are.
  - `CncJob` gains `speeds: Vec<Rpm>`, one per job operation (`op.tool.rpm`), in `job.rs`.
  - `write` in `gcode/mod.rs` writes `M3 S<n>` and the profile's spin-up `G4` at the first move of
    an operation whose speed differs from the running one, where no tool change happens. That is
    the only new G-code, and it works in every dialect.
  - **Runs are not split by speed:** that would insert tool changes.
- A job whose operations share their run's speed writes the same bytes, so every earlier golden is
  unchanged. The new golden is MR13.

**MR8. Warn lines** (criteria 8, 9, 13, 14), in `cutter_checks.rs`. Each line is at most 70
characters, uses the `fitted` cut rule (the tool name is cut first), appears once per tool, and is
never a block.
- `centre_cut_line(tool, kind)`:
  - Fires for a Flat with `centre_cutting == false` in a Profile, a Pocket or a **Drill
    operation**. A Drill operation takes a Flat end mill (`OpKind::takes`) and plunges it straight
    (finding 11).
  - Never fires for a Drill tool, a Ball, a V-bit or a V-carve.
  - The spec's text is 73 characters. Proposed: "Flat 3.175 mm has no centre cut: pre-drill or start
    off the part." (65; finding 1).
- `flute_form_line(tool, kind, depth, stock_thickness: Option<Length>)`:
  - Downcut on a Pocket or Profile deeper than 2 × d.
  - Upcut on a Pocket or Profile with depth ≥ stock thickness, only when a stock exists. No number
    is derived from the flute form.
- `spindle_range_line(tool_rpm, values)`, for Tool, Typed and Default sources only:
  - Above the maximum: the merged 0161 text "<tool> runs at N rpm, over the machine's M rpm.",
    restored from `origin/main` `tool_page.rs::tool_checks`.
  - Under a non-zero minimum: "<tool> runs at N rpm, under the machine's M rpm." (Proposal).
  - Typed numbers are never changed (criterion 14).
- **Kept unchanged:** the merged `no_feeds_text` line (`0161` criterion 64), for a tool-row-only
  Material name that a used tool has no row of. Its slice 5 tests stay.
- `reason_text`: the spec's Spindle-limited line is 72 characters. Proposed: "Spindle-limited: 239
  m/min, below the material's range." (55). The rubbing line is exactly 70.
- *Amended by `bn46-cnc-flat-and-round-operations`:* the centre-cut line reads `enters_by_plunge()`.

**MR9. Cutter and profile fields; record formats** (criteria 6, 7, 10). Each record follows its own
file's precedent.
- **Tool** (`tools.rs`, 573 lines):
  - `ToolKind` and a new `FluteForm { Straight, SpiralUp, SpiralDown }` (stored as `straight`,
    `upcut`, `downcut`) move to a new `tool_kind.rs`, so `tools.rs` falls under 500 lines.
  - `Tool` gains `flute_form` and `centre_cutting: bool`, kept on every kind like `angle` is.
  - **Stored only where it means something and differs from the default:**
    - `flute_form` is stored on Flat, Ball and V-bit when it is not Straight.
    - `centre_cutting: false` is stored on a Flat only.
    - `flutes` is stored on V-bit and Drill when it is not 2.
  - Flat and Ball keep writing `flutes` as today.
  - A missing key reads as the default. An unknown form, or a key on a kind that cannot hold it,
    is damage: it reads as the default and is counted (criterion 20).
- **Tool record** (`tool_file.rs`, merged format 2, CN50: the lowest format that holds the content):
  - `TOOL_FORMAT_VERSION = 3`. A record carrying any of the new keys is written as 3. Otherwise it
    stays at 2 (a V-bit with a cutting length) or 1.
  - The new keys in a format 1 or 2 record are damage, as `late_key` is today.
  - Page tool copies (`x.curvyo.cnc.tools`) use the same `to_json`.
  - Result: every existing tool record, tool golden and page copy stays byte-identical.
  - New goldens: `flat_downcut_no_centre.json` and `v_bit_one_flute.json` (both format 3), and
    `damaged_flute_form.json`.
- **Profile record** (`profile_file.rs`, merged format 12, whose precedent is to write the newest
  format and require its keys):
  - `RECORD_FORMAT_VERSION = 13` with `spindle_min_rpm`.
  - Below 13, the key is damage, and an absent key reads 0.
  - From 13, the key is required, and a minimum above the maximum is Damaged.
  - `CncValues.spindle_min: Rpm`. `is_valid` adds `spindle_min ≤ spindle_max`, so equal is
    allowed (finding 3).
  - The built-in Generic GRBL router has a minimum of 0 (`builtins.rs`).
  - The profile editor field is "Spindle minimum ($31)", in `session/machines/fields.rs`.
- **Profile copy** (`profile_copy.rs`):
  - The key `spindle_min_rpm` is added.
  - An absent key reads 0.
  - A minimum above the maximum reads 0 and is counted (criterion 20).

**MR10. The CNC material record** (criterion 2).
- `materials/<uuid>.json`, kind `cnc`, **format 8 reused**. Nothing of #639 is merged (Frage 431 A).
- **Body:** `{ format_version: 8, id, kind: "cnc", modified, name, cutting_m_min: [min, max], fz_mm: [min, max], note }`.
  - `deny_unknown_fields`, every key required, `note` written even when empty, canonical (read,
    write, read is the identity), 64 KiB limit as before.
- **Damaged reasons, one fixture each:**
  - a value out of range;
  - a min above its max;
  - an f_z that is not a whole µm;
  - a note over 200 characters;
  - an unknown key (this covers a branch-built record with `rows`: it lists as Damaged and can be
    deleted).
- The sync, list and journal arms #639 added in `library_sync_kinds.rs`, `library_sync.rs`,
  `materials/` and `library_journal.rs` are shape-agnostic and stay.

**MR11. What the page stores** (criteria 12, 20).
- **The Material pick:** the name register `x.curvyo.cnc.material` (merged) and
  `x.curvyo.cnc.material_copy` = `{ id, name, modified, cutting_m_min, fz_mm, note }` (the record
  body without envelope).
  - Live first, by id: the library, then a starter, then the copy, as built.
  - The copy is refreshed at a material step and at save.
  - A copy without id or name, or with a bad range, is **ignored** and counted, so the page runs on
    Default numbers with the damage notice. It is never rewritten on read.
- **The slider on the page:**
  - The page register `x.curvyo.cnc.safe_range` holds a whole percent.
  - Absent reads 25. A value that is not a `SafeRange` is damage and reads 25.
  - Moving it is one step, "Safe range".
- **The slider on an operation:** `OperationSettings.safe_range: Option<SafeRange>`, key
  `safe_range_pct` in `op_settings`. `None` follows the page. Reset removes the key. The undo step
  is "Safe range".
- **`operation_options.rs`** (730 lines): the module code stays about 500 lines, and its tests
  move to `operation_options_tests.rs`.
- **Slice 2 (reserved, not built):** an operation's own material pick stores the same copy body in
  `op_settings.material`.

**MR12. Project format: 106 is kept.**
- **Why:** 105, 106 and 107 all live unmerged in #639, and main is at 104. A branch build's files
  may not open after the merge (Frage 431 A), so 106 is redefined, not bumped to 108.
- **What 106 now holds:**
  - the reshaped `material_copy`;
  - `safe_range`;
  - the `op_settings` keys `safe_range_pct` and `rpm`;
  - the tool-copy keys `flutes` (V-bit, Drill), `flute_form` and `centre_cutting`;
  - the profile-copy key `spindle_min_rpm`.
- A build at 105 ignores these keys and would write other S, F and pass depths, so it refuses the
  file by version. A file of 105 or lower opens and exports unchanged.
- The doc paragraph of version 106 in `document.rs` is rewritten to this list.
- **Goldens:**
  - `cnc_page_v106.curvyo` holds a page on an own material, with page p 25 and one operation with
    its own p 50, and a Flat with Spiral downcut and no centre cut.
  - `cnc_page_damaged_v106.curvyo` holds a copy with min above max, an unknown flute form, a
    spindle minimum above the maximum, and `safe_range` 23.
  - `cnc_page_v100.curvyo` stays the "format before" test.

**MR13. Starters, goldens and budgets** (criteria 3, 23, 24).
- **Compiled-in data** (`material_starters.rs`): one `const` table of
  `(id, name, vc_min, vc_max, fz_min_um, fz_max_um, note)`, never written and never synced.
- **Ids** (kept where the material is the same):
  - `builtin-softwood` and `builtin-hardwood`;
  - `builtin-mdf` (name "MDF / HDF") and `builtin-plywood` ("Plywood / chipboard");
  - `builtin-acrylic`;
  - `builtin-brass`, `builtin-copper`, `builtin-steel` ("Steel (various)") and `builtin-stainless`
    ("Stainless steel").
- The numbers in µm are exactly criterion 3's: 25–100, 20–90, 50–600, 50–300, 30–100, 20–60,
  15–40, 10–50 and 10–30.
- `STARTER_SOURCE = "customer's table book, 2026-12-08"`. `cnc_starters.json` pins all nine.
- **Job golden** `cnc_grbl_material_derived.nc`:
  - Profile: 2,000 to 24,000 rpm, 3,000 mm/min, so it does not use the built-in router (finding
    10).
  - A Profile on MDF with Flat 6 mm, z 1.
  - A Profile with Flat 3.175 mm, z 2 (spindle-limited).
  - A second operation on the same 3.175 mm tool with its own p 50, so an `M3 S` line comes
    without a tool change (MR7).
  - It runs on the virtual GRBL.
- **Budgets:** criterion 23's are kept.
  - The calculation runs once per page tool and once per operation, never per item.
  - Feed, S and step-down stay out of the effect cache key (CN20).
  - `cnc_material_cpu_time.rs` gains "move the slider on 1,000 Profiles".

## Slice plan (one implementer, 4 commits; the lead folds them into `62e4670c5`)

PR #639 already has 5 commits. To stay within §8, fold this rebuild into the material commit
`62e4670c5` before review (force-with-lease is allowed on this branch).
- The implementer commits each step as `fixup! feat(curvyo-cnc-core): CNC materials …`, so the
  lead can autosquash.
- The rebase crosses `19b3e930b` (format 107). Expect a conflict in the version paragraphs of
  `document.rs`. Each commit builds and
passes `cargo nextest run --workspace -E 'package(curvyo-cnc-core) | package(curvyo-editor-wasm)'`.

1. **`feat(curvyo-cnc-core)`: cutter fields and spindle minimum** (criteria 6 to 10).
   - **Core:** `tool_kind.rs`, `tools.rs` and `tool_file.rs` (format 3 with goldens);
     `profile.rs`, `profile_file.rs` (13), `profile_copy.rs` and `builtins.rs`; `cutter_checks.rs`
     (centre cut, flute form, `spindle_range_line`).
   - **Deletes** `has_flutes`, and `V_BIT_FLUTES` with its use in `material_feeds.rs`.
   - **Editor:** the tool fields, the profile field and the page lines.
2. **`feat(curvyo-cnc-core)`: range materials and the calculation** (criteria 1 to 3, 11, 13 to 17,
   22).
   - **Core:** `units.rs` (MR2), `material.rs`, `material_calc.rs` with the MR5 pins,
     `material_feeds.rs`, `material_file.rs` with the goldens, and `material_starters.rs` with
     `cnc_starters.json`.
   - **Editor:** `material_*.rs`, `wasm_cnc.rs`, and the minimum frontend type changes so the
     build passes.
   - **Deletes, in the same commit:** `material_checks.rs`, the three old fixtures and every MR1
     symbol.
3. **`feat(curvyo-editor-wasm)`: slider, per-operation numbers, S changes and format 106**
   (criteria 12, 16, 18 to 20, 23, 24).
   - `operation_options.rs` (+ tests file), `operation_numbers`, `job.rs` speeds and
     `gcode/mod.rs` (MR7).
   - The page register, `set_cnc_safe_range`, and the 106 doc paragraph and goldens.
   - `cnc_grbl_material_derived.nc` and the budgets.
4. **`feat(frontend)`: Materials group, slider, operation numbers and About** (criteria 4, 5, 21).
   - The frontend files of MR1, rewritten to `ux-notes.md`; `docs/cnc-materials.md` and its text
     test.
   - The ADR 0097 note rewritten: `cnc` kind, format 8, ranges and calculation, nine
     compiled-in starters with the customer's values, 106.
   - The technical-debt row deleted, and the spec set to `Status: Done (PR #639)`.
   - Then run the MR1 `rg`, which must find nothing, and the full gate.

## Findings for the PO (spec text; the code follows the decision named)

1. **Two lines exceed 70 characters.** Criterion 8's centre-cut line is 73 and criterion 13's
   Spindle-limited line is 72. Shorter texts are in MR8.
2. **Criterion 15's 50 mm edge is impossible:** `ToolDiameter` is at most 25 mm. MR5 pins 25 mm
   instead: n = 637 is raised to 2,000, v_c' = 157 m/min "above", and v_f = 120.
3. **Criterion 10 contradicts itself.** It says "1 to 100,000" and "minimum below maximum", while
   the built-in router has a minimum of 0 and criterion 15 accepts a maximum equal to the minimum.
   Decided: the minimum is 0 to 100,000 and min ≤ max.
4. **Criterion 13 versus criterion 15 row 3:** the table shows no Reason when n is limited but v_c'
   stays inside the range. Decided as the table: the line appears only when v_c' leaves the range.
5. **Criterion 17's "Feed per tooth limited by cutter diameter." line would show on every row of
   criterion 15** (the window differs from the material's range in all of them), but the table
   says "none". Decided: no line. The slider row's "window … for d" explains it. Reword criterion
   17's second bullet.
6. **Criterion 12's "25 %: 312 m/min"** is 312.5. Half up, as everywhere else, it shows as 313.
7. **Criteria 18 and 19 (50 % of d, and a one-pass V-carve) apply only when the Source is
   Material.** Otherwise every existing job and golden would change (criterion 24).
8. **A Drill's plunge is not specified.** Decided: v_f = n × z × f_z (a drill's feed is its plunge).
9. **A plunge above Z's max rate is not specified.** Decided: it is limited, with the row line
   "Plunge-limited: Z allows 500 mm/min." (36 characters).
10. **On the built-in Generic GRBL router** (12,000 rpm, 500 mm/min on every axis), every
    calculated job is feed-limited and most show the rubbing warn. This is a demo note: show it on
    a profile of 2,000 to 24,000 rpm.
11. **The centre-cut check also fires for a Drill operation with a Flat end mill**, which plunges
    straight.
12. **The spec is silent on an `M3 S` line between two operations of one tool** (MR7). It is a new
    G-code line, but nothing in earlier jobs changes.

## Not verified

- Nothing was built or run. The numbers come from my own fixed-point script, not from Rust.
- That GRBL, grblHAL, LinuxCNC, Mach3 and Mach4 accept a mid-program `M3 S<n>` while the spindle
  runs, as MR7 assumes (true for GRBL to my knowledge; not tried on the virtual GRBL).
- That no customer device holds branch-built `cnc` records or 106 files of the old shape. If one
  does, they read as Damaged or as an ignored copy (MR10, MR11).
- That the job's time estimate and `move_lines` need nothing besides the new `speeds`.
- That `operation_options.rs` really falls to about 500 lines once the tests move out.
