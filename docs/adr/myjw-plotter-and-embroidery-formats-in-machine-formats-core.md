# ADR myjw: The plotter writers and the embroidery formats move into `machine-formats-core`

**Status:** Proposed (architect, 2026-12-27). Every part is **(Proposal)**. Not `needs-customer`: no new crate, no
external dependency, no stored format changes. The project's `format_version`, the cutter profile record and the
embroidery profile record stay as they are, and so do `connector.toml`, the machine config format and the wire. The customer
decided that every family's writers move and the generators stay (Frage ete8 A, 2026-12-16). Spec
[`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md) slice 5 (S5-C1 to S5-C11), feature note C31 in its
`adrs.md`. This ADR amends:
- [g155](g155-machine-formats-core-in-its-own-repository.md): two families (`plotter`, `embroidery`), a fifth and sixth
  edge, and the moved paths for the cut's `git filter-repo`;
- [0097](0097-cutting-plotter-embroidery-and-cnc-families.md) decision 2: the two crates no longer hold writers. The
  CutcutGo text rule is no longer "a copy by design";
- [0064](0064-laser-job-builder-and-output-writers.md) option B: the "revisit when a plotter or CNC family arrives" has
  happened;
- [g7d3](g7d3-machine-type-extension-points-are-descriptor-tables.md): the embroidery `FileFormat` table keeps its product
  columns, and its `write` and `read` columns become one `embroidery::Format` value.

## Context

Read in the code on 2026-12-27 (branch `story/bkdk-slices-2-to-5`):

**Plotter**
- `curvyo-cutter-core` holds five writers on `CutterJob`: `write_hpgl`, `write_gpgl`, `write_cutcutgo`, `write_dxf` and
  `write_svg`, 710 lines in all.
- Their edges are cutter types: `OpKind`, `CutterSettings`, `PathOptions` (carriage, blade, score tool, foil size, depth),
  `CutterValues`, `Clamp`, `DocumentSize` and `PointUm` from geometry-core.
- Two rules on those types are also read by the view (`editor-wasm` `view_json.rs`): `ForceRange::force_of` and
  `GpglSettings::speed_level`.
- `gcode_text.rs` (`number(um)`, `comment`) gives the same bytes as the formats crate's `gcode::text`
  (`push_micrometres`, `comment(Parens, ..)`), character map and 77-character cut included.
- Every plotter golden test builds its job with the builder: knife path, dashes, test cut cells and weeding.
- Export and Send call the writers from `editor-wasm` `session/plotter/export.rs`. Send hands the text to the connector
  with the dialect `hpgl`, `gpgl` or `gcode`.

**Embroidery**
- `curvyo-embroidery-core/src/formats/` (2,637 lines) holds seven formats: a writer and a reader each, and the PES
  thumbnail.
- Readers and writers share code:
  - DST's reader imports the writer's header size, control bits and `Extents`, and owns `DstError` (its `Damaged`, the
    reader's error; the writer's is `WriteError`, bkdk `adrs.md` C32 (c));
  - the JEF and PEC readers and writers share `thread_charts.rs`.
- `stitch_steps.rs` and `thread_match.rs` serve the writers only.
- The stitch types (`stitch.rs`: `TenthMm`, `StitchPoint`, `StitchKind`, `Stitch`) and `ThreadColour` carry no serde and are
  in no record.
- The embroidery goldens are stitch-plan end to end, and so are the import goldens through the readers. There is no machine
  link.

## Options

- **A. Plotter writers move on a job type of their own; embroidery formats move whole, readers with writers (chosen).**
- B. Plotter only; embroidery stays until an embroidery link is scheduled (the concept's point 3 rule, the spec's default).
  Lost:
  - against ete8 A;
  - the cut comes right after this slice, so a later move is a second history import into a published repository.
- C. Embroidery writers move, readers stay (the spec's first wording). Lost:
  - the DST reader would read the crate's writer internals, and the crate would publish a reader-only error variant;
  - a format's header layout and charts would sit in one repository and its reader in another, so every format fix spans
    two.
- D. Re-export the cutter types into the crate, or move `CutterValues`. Lost: the crate may name no Curvyo type (g155
  decision 1), and the profile's ranges and words are product facts (g155 decision 3).

## Decision

1. **`plotter` module** in `machine-formats-core`, beside `gcode` and `laser`. No trait or enum spans families (ADR 0097,
   CLAUDE.md §6).
   - **`PlotterJob`**: `title` (the whole header line of the CutcutGo file, worded by the caller), `size: Size { width: Mm, height: Mm }` (the page, or
     the Design Space sheet; mm `f64` as `DocumentSize` holds it, so the SVG header's `{:.3}` and inch check keep their
     bytes) and `operations`.
   - **`PlotterOperation`**: every field is resolved by Curvyo, so the writer reads no profile rule.

     | Field | What it holds | Written by |
     |---|---|---|
     | `name` | the operation's name | SVG, DXF, CutcutGo |
     | `kind` | `Kind::{Cut, Draw, Score, Perforate, Wavy, Deboss, EngraveLine, Foil}` | SVG and DXF colours |
     | `speed` | `Speed`, whole mm/s | HPGL `VS`, CutcutGo `F` |
     | `level` | `SpeedLevel`, GP-GL `!` | GP-GL |
     | `force` | `Force`, machine units | HPGL `FS`, GP-GL `FX` |
     | `passes` | `Passes`, already 1 for Draw | the writers that repeat |
     | `cut_through` | bool | CutcutGo depth |
     | `carriage` | `Carriage::{One, Two}`, already resolved by the machine's carriages | GP-GL `J` and tool number |
     | `clamp` | `Clamp::{A, B}` | CutcutGo `T0`/`T1` |
     | `tool` | `Option<String>`, the Design Space tool name of the label | SVG |
     | `material` | `Option<String>`, the Design Space setting | SVG |
     | `depth` | `Option<String>`, the Design Space depth word of a Cut through, worded by the caller from the panel's label | SVG |
     | `paths` | `Vec<PlotterPath { pieces: Vec<Vec<PointUm>> }>` | every writer |

     `PointUm` is the crate's own whole-micrometre point, as `laser::Um` is the laser's. Lengths are whole-µm integers
     named `_um` (as geometry-core's `PointUm`), and a float only appears as `Mm`. So the module adds no bare `f64`; the integers of its
     machine part are `Length` and `MmPerMin` (bkdk `adrs.md` C32 (b5)).
   - **`PlotterMachine`**: `name`, `origin: Origin::{TopLeft, BottomLeft}`, `gpgl_step_um`, and `cutcutgo` (Tool up and
     Tool down Z, `through_um` (how much deeper a Cut through lowers the tool), Z feed and Left margin, in µm and
     mm/min, as `CutcutgoSettings` holds them plus the resolved through depth).
   - **Writers**: `write_hpgl(&PlotterJob, &PlotterMachine)`, `write_gpgl(..)`, `write_cutcutgo(..)`, `write_dxf(&PlotterJob)`
     and `write_design_space(&PlotterJob)`. Each returns a `String` and never refuses, as today. There is no format enum:
     the app's `OutputFormat` match stays the one dispatch. A name the connector reads is `1n95` slice E.
   - **Also public**: `ETX`, `UNITS_PER_MM`, `cutcutgo_point`,
     `MAX_LAYER_CHARS` and `CUT_COLOURS`. `THROUGH_Z_UM` stays in `curvyo-cutter-core/src/cut_depth.rs`: the caller resolves it and passes it as
     `Cutcutgo::through_um` (g155 decision 3: product facts stay with the caller).
2. **What moves and what stays (plotter).**
   - The five files move by `git mv`: `write_hpgl.rs`, `write_gpgl.rs`, `write_cutcutgo.rs`, `write_dxf.rs` and
     `write_svg.rs` become `plotter/{hpgl,gpgl,cutcutgo,dxf,design_space}.rs`. Only their edges are rewritten.
   - `gcode_text.rs` is deleted: the CutcutGo writer calls `gcode::text::push_micrometres`, which becomes `pub(crate)`, and
     `comment(CommentStyle::Parens, ..)`. The two rules give equal bytes, so no copy stays. The cutter crate's `MAX_LINE`
     re-export goes, and its test reads `gcode::MAX_LINE`.
   - mm to µm uses `units::micrometres` (`machine-formats-core/src/units.rs`, `pub(crate)`). It is geometry-core's `um_of_mm` rule, so
     HPGL, GP-GL and DXF keep their bytes and no third copy is written.
   - `curvyo-cutter-core` stops exporting the moved items, as S5-C4 asks. Its callers switch to the crate:
     - `editor-wasm` `plotter/export.rs`: the writers and `UNITS_PER_MM`;
     - `tests/family_effect_budgets.rs`;
     - the cutter crate's own tests: `ETX`, `cutcutgo_point`, `MAX_LINE`.
   - What stays in `curvyo-cutter-core`, and why: each names a Curvyo type or is a product fact.
     - The builder, `CutterJob`, `ForceRange::force_of`, `GpglSettings::speed_level`, `carriage_of`, `Clamp::cutcutgo`,
       `CutcutgoSettings` and the tool names. One home for each rule: the view keeps calling these.
     - A new `sheet.rs`: `design_space_sheet`, `page_to_sheet` and `SHEET_MARGIN_MM` leave `write_svg.rs` before its
       `git mv`. They are the builder's frame.
     - One conversion module, `plotter_job.rs`: `plotter_job(&CutterJob, &CutterValues, size, name) -> PlotterJob`
       and `plotter_machine(&CutterValues) -> PlotterMachine`. The label's tool words ("Debossing tip", `Blade::tool_name`,
       foil size) move into it from `label_of`.
   - A new edge: `curvyo-cutter-core` → `machine-formats-core` (path, in the workspace). `curvyo-editor-wasm` already
     links the crate.
3. **The goldens stay with the builder.**
   - All 23 `cutter_*` fixtures and their tests stay in `curvyo-cutter-core/tests`, byte for byte. They are now written
     through the conversion and the crate: g155 decisions 2 and 8, the CNC and laser precedent. The tests need the
     builder, and the crate may not even dev-depend on a Curvyo crate.
   - Only the writer call lines of those tests change. Their assertions and fixtures do not.
   - The CutcutGo line check and the virtual GRBL run stay where they are, on the cutter crate's dev-dependency on
     `curvyo-connector-core`.
   - The crate gets its own goldens, `machine-formats-core/tests/fixtures/plotter/`, from a `PlotterJob` written out in
     the test. Together they reach both origins, passes, a dashed path, both carriages, clamp B, cut through, and a tool
     and material label. These are what the published repository's CI compares after the cut.
4. **Embroidery formats** (S5-C8): **move, writers and readers together**. Reasons:
   - It is the customer's answer (ete8 A).
   - The cut follows this slice, and a later move would need a second history import.
   - A reader and its writer share the record layout and the charts. Splitting them leaves a copy or a cross-repository
     dependency on internals, so a format lives whole in one place.

   There is no machine link to show it, so the proof is the bytes (S5-C7).
   - **Public items**: besides `StitchJob`, `Format`, `read_dst`, `DstRead`, `Extents`, `DstError` and `WriteError`, the module publishes
     `split` (the long-jump split of `stitch_steps`), which the stitch planner in `curvyo-embroidery-core/src/emit.rs` calls;
     `stitch_steps` therefore no longer serves the writers only. `JobError::NoWriter` and `can_read` are removed: every
     format has both a writer and a reader, so both were dead.
   - **No third copy**: the plotter and laser writers call `units::{micrometres, mm_of_um}`; no private copy of the rule remains
     in them. The two small private copies of slice 1 in `gcode/canonical` call it too (C32 (a)).
   - **`embroidery` module**:
     - `formats/*` and `read/mod.rs` move by `git mv`, and so do `thread_charts.rs`, `thread_match.rs`,
       `stitch_steps.rs` and the PES thumbnail;
     - so do `stitch.rs` and `ThreadColour`. They hold no serde and are in no record, and `curvyo-embroidery-core`
       re-exports them under the same paths. The stitch planner's list is the job's list without a copy, as the CNC
       generators end in `Program`.
   - **`StitchJob<'a>`**: today's `WriteInput`, made public: label, stitches, threads per colour block, block names.
   - **`Format::{Dst, Jef, Exp, Pes, Vp3, Xxx, U01}`** with `write(&StitchJob) -> Result<Vec<u8>, WriteError>` and
     `read(&[u8]) -> EmbroideryRead`, one `match` each. `read_dst`, `DstRead`, `Extents` and `DstError` keep their names; `WriteError { StepTooLong }` is new (C32 (c)).
   - **What stays in `curvyo-embroidery-core`**:
     - the stored key (the profile record's spelling) and the product columns (label, file type, maker, first record
       version), g155 decision 3. The `FileFormat` table's `write` and `read` columns become `format: embroidery::Format`
       (g7d3 amended);
     - `job_file.rs` (`block_threads`, `block_names`, `JobError`), the one place that builds a `StitchJob`;
     - the planner, profiles, hoops and the import into the document.
   - **One dev-dependency** (round 1): `machine-formats-core` gains `wasm-bindgen-test 0.3` under
     `[target.'cfg(target_arch = "wasm32")'.dev-dependencies]` (MIT OR Apache-2.0, already in `Cargo.lock` through the laser's
     tests), so CI compares the embroidery goldens in the wasm build too. It is never built for a native target or shipped.
   - A new edge: `curvyo-embroidery-core` → `machine-formats-core`. The moved files import only `std` and each other
     (read 2026-12-27), so the crate gains no dependency.
   - **Public API unchanged:** `curvyo-embroidery-core` re-exports every moved item under its current name:
     - the stitch types and `ThreadColour`;
     - `write_dst`, `read_dst`, `DstRead`, `EmbroideryRead`, `ReadThread`, `ReadBlock`, `FALLBACK_THREADS`;
     - `Extents`, `extents`, `DstError`, `WriteError`, `jef_colours`, `pec_colours`.

     `read(OutputFormat, &[u8])` stays there as a one-line map to `Format::read`. No caller changes.
   - Goldens:
     - every `embroidery_*` fixture and import fixture stays in `curvyo-embroidery-core/tests`, byte for byte, written
       and read through the crate;
     - the crate gets `tests/fixtures/embroidery/`: one literal stitch list in all seven formats, each read back.
5. **Guards.**
   - S5-C2's "the crate names no Curvyo type" is the existing `dependency-edges` CI step (g155 decision 4): without a
     `curvyo-*` dependency, such a name does not compile. No new test.
   - `curvyo-cutter-core/tests/writer_text_guard.rs` finds none of these in the cutter crate's `src/` string literals:
     `IN;`, `PU`, `PD`, `\u{3}`, `POLYLINE`, `<svg`.
   - `curvyo-embroidery-core/tests/format_guard.rs` finds none of these in its `src/` literals: `LA:`, `#PES`, `#PEC`,
     `%vsm%`. Both guards are listed in each crate's `tests/all.rs`.
6. **What an older peer does.** Nothing changes for one. The wire, `Dialect` (`gcode | hpgl | gpgl | rs274ngc`), the sent
   bytes, the connector, `connector.toml` and every stored format are untouched. An older connector receives byte-equal text.
7. **The cut (g155 decision 6).**
   - `git filter-repo` gains one `--path` per moved file and per earlier name of it:
     - the five plotter writers and `gcode_text.rs`;
     - `curvyo-embroidery-core/src/{formats,read}/...`, `thread_charts.rs`, `thread_match.rs`, `stitch_steps.rs` and
       `stitch.rs`.
   - The authorship check covers them.
   - **Provenance.** Of the moved embroidery files, 20 carry `SPDX-License-Identifier: AGPL-3.0-or-later AND MIT`. Their
     functions and tables are transliterated from pyembroidery (MIT, commit `c16d1b46`). The cut does three things:
     - it moves the matching `curvyo-embroidery-core/NOTICE.md` entries into the crate's `NOTICE.md`, with pyembroidery's
       copyright and MIT permission text;
     - it relabels those headers `(MIT OR Apache-2.0) AND MIT`;
     - it checks that no Ink/Stitch (GPL) code is among them. On 2026-12-27 a grep found none.
   - The crate's README lists `gcode`, `laser`, `plotter` and `embroidery`. It names Ruida, Epilog and xTool as `1n95`
     slices H to J, not built.

## Consequences

- About 3,600 lines of embroidery code (formats, readers, charts, steps, stitch types) and 710 of plotter code leave the
  family crates. The crate's `src/` grows from about 10,900 to about 15,200 lines.
- Each plotter export converts the job once and copies its points. `family_effect_budgets` and `plotter_send_budget` must
  still pass. A miss there makes the conversion borrow the pieces, not a writer change.
- An embroidery format fix becomes a crate release, as a dialect fix already is (g155 decision 8). Curvyo's end-to-end
  goldens keep failing this gate on a changed byte.
- A family crate still never depends on another family crate. Both depend only on the formats crate.

## Notes

- **2026-12-27, the cut ([ADR g155](g155-machine-formats-core-in-its-own-repository.md) note of the same day).** Decision 7
  is done: the 20 embroidery files with a pyembroidery port carry `(MIT OR Apache-2.0) AND MIT`, the crate's `NOTICE.md` holds
  the pyembroidery entries with its MIT text, and a grep found no Ink/Stitch code among them. The authorship check found one
  human author. The Licences view still shows one pyembroidery entry through `machine_formats_core::embroidery::NOTICE`
  (compiled into the crate). The two edges of this ADR (`curvyo-cutter-core`, `curvyo-embroidery-core` to the crate) are
  now edges to a git dependency at the tag `v0.1.0`.
