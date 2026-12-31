# Adding a machine type

How to add a G-code dialect, a laser output format, an embroidery file format, a cutter language,
a connector controller or a built-in machine without spreading knowledge of it through the
workspace. The rule behind this guide is [ADR g7d3](../adr/g7d3-machine-type-extension-points-are-descriptor-tables.md)
(Proposed). Section 1 is the measurement of 2026-12-06 (branch
`chore/machine-type-extension-points` from `main` 7463fbcf0); the rows of axes A, C and E1 were
re-measured after refactors R1, R2 and R4 (same branch, 2026-12-07). Section 2 is the target
shape. Section 3 has the recipes; axes A, C and E1 follow them now, the others still follow the
"today" column of section 1 until their refactor lands.

**Since the cut (2026-12-27, ADR g155 decision 6) `machine-formats-core` is no workspace member.** A path that starts
with `machine-formats-core/` below is a path in https://github.com/curvyo/machine-formats (a git dependency at a release
tag in the workspace `Cargo.toml`). A change there is a PR in that repository, a tag, and a bump of the tag here (Renovate
opens it); a golden of the crate is compared in its CI, and Curvyo's end-to-end goldens in the family crates fail here on
a changed byte. No file of the crate can be edited in this checkout.

## 1. Today's touch points

**Method.** `git log --stat` cannot isolate one member. All four CNC dialects came in one commit
(9949addd2, slices 2 to 11), and `grbl-tcp` (536ffaceb, 78 files) is mostly Avahi. Each count
below therefore comes from `git grep -I -l` on the newest member's names (Rust variant, stored key,
display label, golden file name), outside `specs/` and `docs/`. The bundled commit's stat is an
upper bound only. Hits are then sorted into classes:

- **essential**: the new behaviour itself (writer, reader, rules, controller, golden data).
- **registration**: places that must name the member so it is reachable (enum variant, `ALL`,
  `mod` line).
- **scattered**: knowledge duplicated from somewhere else (a second extension list, a match that
  only forwards, a label table in a test, an `== X` capability check).
- **format**: the stored-key version bump (project `format_version` and its two goldens, the
  record format version).
- **comment**: names the member in prose only. Comment hits are not counted.

| Axis | Newest member | Code files naming it | essential | registration | scattered | format | Frontend |
|---|---|---|---|---|---|---|---|
| A CNC G-code dialect | `LinuxCnc` | 15 (comment-only 5); **after R1: 2 production files** (`dialects/linuxcnc.rs`, `dialects/mod.rs`) | `gcode/dialects/linuxcnc.rs` (descriptor with its `Rules`), 3 goldens | `gcode/dialects/mod.rs` (enum, `ALL`, `mod` line, `facts()` arm) | before: `machines/fields.rs` (second extension match, `== Grbl`), `tool_order.rs` (2x `== Grbl`), `slice7_goldens.rs` (`DIALECTS` row). After: none in production; the compiler asks for 3 test edits (the `documented` arm in `slice7_goldens.rs`, the `dialect_index` arm of the guard, the pinned member lists of the 2 unit tests in `dialects/mod.rs`) | `document.rs`, `cnc_page_format_v92.rs`, 2 `.curvyo` goldens | 0 |
| B Laser output format | `Grbl` (only member) | n/a | writer and frame writer | `machine_profile.rs` (enum, `ALL`, `as_str`), `job_write.rs` (5 matches) | Output field is plain text (`fields.rs`); no pick, no parse in `values.rs` | record format in `machine_profile_file.rs`, `document.rs` | 0 |
| C Embroidery file format | `U01` | 16; **after R2 and R2b: 2 production files** (`formats/u01/`, `formats/mod.rs`) plus the 2 guarded text copies | `formats/u01/write.rs`, `formats/u01/read.rs`, 3 goldens, `NOTICE.md` (licence) | `formats/u01/mod.rs` (the descriptor), `formats/mod.rs` (enum, `ALL`, `mod` line, `facts()` arm); `lib.rs` and `read/mod.rs` take no per-format line any more, `ImportFormat`, the `job_file.rs` arm and `first_version_of` are gone | `curvyo-app/src/project.rs` `EMBROIDERY_EXTENSIONS` and `frontend/src/platform/host.ts` `IMPORT_ACCEPT`: not derived (the app does not depend on embroidery-core and no existing host or wasm call carries file types; adding either for one list is not worth it), guarded by two table tests; the compiler asks for the `format_index` arm of the guard; goldens need a row in `format_goldens.rs`; the `formats/mod.rs` unit test pins the list | `first_record_version` in the descriptor and `RECORD_FORMAT_VERSION`, `document.rs`, `embroidery_page_format_v94.rs` and goldens | 1 (`host.ts`) |
| D Cutter language, no own settings | `Dxf` | 15 | `machine-formats-core/src/plotter/dxf.rs`, goldens, `support/dxf_read.rs`, `dxf_goldens.rs`, `dxf_tests.rs` | `profile.rs` (enum, `ALL`, 4 matches, 5 `matches!`), `lib.rs`, test `mod` lines (`tests/all.rs`, `plotter/mod.rs`) | `plotter/export.rs` (writer arm, `send_shape` arm, `file_type` with `_ =>`), `tools.rs` `!= Dxf`, `weeding_row.rs` 2x `!= Dxf`, `builtins.rs` (the ScanNCut) | `profile_file.rs`, `document.rs`, `plotter_page_format_v93.rs` and goldens | 0 |
| D Cutter language with own settings | `CutcutGo` | 42 | as above plus `cutcutgo.rs`, `clamps.rs`, `cut_depth.rs` | as above | as above plus `play.rs`, `job.rs`, `view_json.rs`, `material_view.rs`, `fields.rs`, `values.rs` | as above plus the stored `cutcutgo` settings | 4 (comments and capability flags only) |
| E1 Connector protocol | `gpgl-usb` | 5 by name, about 12 with its second layer | `gpgl/controller.rs`, `gpgl/mod.rs` (a `Controller` impl) | `connector-core/config/controller.rs` (variant plus 4 arms), wire `Dialect` in `message.rs` with `golden_messages.rs`, `ControllerChoice` in `hub.rs`, arms in `server.rs`, `hub/link.rs`, `supervisor.rs` | before R4: `editor-wasm/session/output/send_shape.rs` `SendDialect` (a copy of `Dialect`: parse, spelling, cause texts); after R4 it is gone and `Dialect` has `ALL`, `word`, `parse` and `controller_cause`. Still: `frontend/src/lib/connectorText.ts` `dialect` union (guarded since R4), `plotter/export.rs` `send_shape` arm | `config.rs` `format` 2 | 1 |
| E2 Connector transport | `grbl-tcp` | 12 by name, about 11 source files | `tcp_link.rs`, test simulator | `config/controller.rs` variant plus arms, `Endpoint` in `controller_link.rs` (5 matches), `ControllerChoice` with arms in `hub.rs`, `hub/link.rs`, `supervisor.rs`, `server.rs` | `connector-server/src/main.rs` description, `connector-core/launch.rs` and `frontend/src/lib/connectorLaunch.ts` (the in-app launch form, `Controller` union) | `config.rs` `format` 3 | 2 |
| F1 Built-in machine | `silhouette-portrait-3` | 4 | `builtins.rs` const and `BUILTINS` row | `lib.rs` `pub use` of the const | tests that name it | none (code only, never stored) | 0 (test only) |
| F2 Machine family | `cnc` | dozens | a `*-core` crate, `session/cnc/` (32 files), the body components | `Family` in `library-core/record_kind.rs`, `FamilyBodyView` | 15 Rust files match on `Family::` | per-family record kinds | about 38 files |

**What is already right.**

- The frontend knows no output format keys. It renders the pick rows, extensions and capability
  flags the view JSON sends. The only key list in TypeScript is `host.ts` `IMPORT_ACCEPT`.
- CNC `rules()` is a descriptor already: one `Rules` value per dialect from one exhaustive match.
  The other per-format facts are still five separate matches in `profile.rs`.
- Built-in machines are already a table (`BUILTINS: &[Builtin]`), and the 0171 predefined pick
  reads it.
- The connector already has its protocol seam: the `Controller` trait with four implementations
  (GRBL, HPGL, GP-GL, fake) plus a test double.

**Where compile-time safety is real, and where it is missing.**

- An exhaustive `match` over a format enum is cheap: a new variant turns each one into a compile
  error at the exact spot.
- The hazard is the silent sites, which compile without complaint and send the new member down a
  default branch:
  - **11 capability comparisons (`==` and `!=`)**: `fields.rs:417` and
    `cnc/tool_order.rs:130,174` (`== Grbl`, 3 CNC; gone since R1, they read `manual_change`); `tools.rs:161` and `weeding_row.rs:33,73`
    (`!= Dxf`), `job.rs:168,358` (`DesignSpaceSvg`), `play.rs:21` (`CutcutGo`) and
    `view_json.rs:320,501` (`Gpgl`, `Hpgl`) (8 cutter).
  - **4 settings gates, counted apart**: `fields.rs:227,240` and cutter `profile_copy.rs:219,229`.
    They show or read a member's own stored settings, so they stay feature code.
  - **`_ =>` arms**: cutter `set_text` and `plotter/export.rs::file_type`.
  - **Duplicated lists**: `EMBROIDERY_EXTENSIONS` and `IMPORT_ACCEPT` (guarded since R2).
  - **Missing `ALL` entries**: a variant left out of `ALL` compiles, but it never shows in the
    pick.

## 2. Target shape

**One registry file per axis.** Each axis has one file that holds, close together:

- the closed enum (the typed, stored id);
- its `ALL`;
- one `mod <member>;` line per member;
- one exhaustive `const fn facts(self) -> &'static <Descriptor>` whose arms point at each member
  module's `pub(crate) const FACTS: <Descriptor>`.

A **descriptor** is a plain struct of data and `fn` pointers: key, label, file type, extension,
the named capability facts, and the writer or reader. No trait objects: the members are values,
not types, and a `fn` pointer table is as testable as a trait while keeping the exhaustive match.
Everything else (pick rows, save-dialog types, extension filters, `parse`, send shape, golden
discovery) is derived from `ALL` and `facts()`.

**Adding a member** takes one new file (`<member>.rs`) and four adjacent lines in the registry
file: the variant, the `ALL` entry, the `mod` line and the match arm. The compiler catches a
missing arm; the table test of section 4 catches a missing `ALL` entry. Golden files are data
written by `CURVYO_BLESS=1`, not code. The guard of section 4 fails until they exist.

| Axis | Registry file (target) | Descriptor | Writer signature |
|---|---|---|---|
| A | `curvyo-cnc-core/src/gcode/dialects/mod.rs`, one file per dialect beside it | `Dialect { key, database_key: Option<&str>, label, file_type, extension, pick_detail, can_send, manual_change, hardware: Option<&str>, rules: Rules }` (`database_key` is the controller key the machine database writes for the dialect, `None` until the dialect may be picked from it (`cac8` MS14); `hardware: None` is "Untested on hardware", `Some(proof)` names controller, machine, date and PR of a real test; `probe()` is derived from `rules.change`). `pick_detail` is the dotted `".ngc"`, because `PickRowView.detail` is `&'static str`; a table test checks it equals `.` plus `extension` | unchanged: `write_gcode` reads `rules` |
| B | `curvyo-laser-core/src/job_write.rs` (already the one entry point) | none now (one member; §5). The second format introduces `LaserFormat { key, name, extension, file_type, write, write_frame, send }` | `fn(&Job) -> Vec<u8>` and `fn(&Job, FrameShape) -> Option<Vec<u8>>` |
| C | `curvyo-embroidery-core/src/formats/mod.rs`, one file (or folder) per format with its writer and reader | `FileFormat { key, label, file_type, maker, first_record_version, write: Option<fn(&StitchJob) -> Result<Vec<u8>, DstError>>, read: Option<fn(&[u8]) -> EmbroideryRead> }`. `ImportFormat` becomes `FileFormat` filtered by `read.is_some()` | `StitchJob { producer, label, stitches, threads, names }` (in `machine-formats-core`; `Format::write` dispatches) |
| D | `curvyo-cutter-core/src/formats/mod.rs`, one file per language | `CutterFormat { key, label, extension, media_type, file_type: fn(&CutterValues) -> &'static str, sets_numbers, writes_pressure, has_clamps, has_materials, scores, weeding_cut_row, set_text, send: Option<(&'static str, &'static str)> }` (the writer is not a field: `editor-wasm/plotter/export.rs` converts with `curvyo-cutter-core/src/plotter_job.rs` and calls the crate) | `fn(&PlotterJob) -> String` (`fn(&PlotterJob, &PlotterMachine) -> String` where the machine matters), in `machine-formats-core/src/plotter/` |
| E1 | `curvyo-connector-io/src/controllers.rs`: one exhaustive `fn controller_for(dialect, settings) -> Box<dyn Controller>` | the existing `Controller` trait (4 impls plus a test double) | n/a |
| E2 | `Endpoint` in `controller_link.rs` stays the transport registry | the existing `LinkStream` | n/a |
| F1 | `builtins.rs` per family (already) | `Builtin` (already) | n/a |
| F2 | none: a family is a feature (ADR 0097) | n/a | n/a |

**Kept enums, and why.**

- The format enums stay, because they are the stored ids: `parse` must reject an unknown key, and
  every remaining match over them must stay exhaustive.
- `ControllerConfig` stays a serde-tagged enum with per-kind fields and `deny_unknown_fields`. It
  is the user-edited `connector.toml` schema, so its validation must name every field of every
  kind.
- The wire `Dialect` (`connector-core/message.rs`) stays a closed enum. It is part of the
  connector protocol (ADR 0035), and a new value is a protocol change with its golden messages.

**Rules after the refactor.**

- Outside its registry file, a member variant is never named in production code. Code asks the
  descriptor for a named fact, never `== Format::X`, and never matches with `_ =>` over a format
  enum.
- Settings that only one member has (GP-GL's carriage and maker, CutcutGo's Z heights, GRBL's
  probe) are stored fields of the family's values. They stay ordinary feature code, and their
  presence is a descriptor fact.

**Rejected shapes** (details in the ADR):

- A `macro_rules!` that declares the enum, `ALL` and the match from one line per member.
- A `build.rs` that generates the registry from the files in a folder.
- Link-time registration (`inventory`, `linkme`).
- `Box<dyn Format>` registries.

## 3. How to add one (after the refactor)

Every recipe ends with: run the affected crates' tests, then `CURVYO_BLESS=1` for the new goldens.
Review the goldens by hand against the machine's documentation. Update `docs/requirements.md` and
the feature spec.

### A. A CNC G-code dialect (FluidNC, say)

1. Create `curvyo-cnc-core/src/gcode/dialects/fluidnc.rs` with
   `pub(crate) const FACTS: Dialect = Dialect { key: "fluidnc", label: "FluidNC", file_type: "FluidNC G-code", extension: "nc", pick_detail: ".nc", can_send: true, manual_change: …, hardware: None, rules: Rules { … } }`.
   Cite the controller documentation in the module doc.
2. In `gcode/dialects/mod.rs`, add the variant `FluidNc`, the `ALL` entry, `mod fluidnc;` and the
   arm `Self::FluidNc => &fluidnc::FACTS`.
3. `CURVYO_BLESS=1 cargo nextest run --workspace -E 'package(curvyo-cnc-core)'` writes
   `cnc_fluidnc_{drill_peck,tool_change,two_parts}.nc`. The golden test iterates `ALL`. The test
   edits the compiler asks for (measured on `t049-cnc-controllers`, seven dialects): the
   dialect's arm in `tests/t049_goldens.rs` `documented()` and `canned()` (the codes its
   documentation lists; test data, not a production const, §5), its arm in `dialect_index` of
   `curvyo-editor-wasm/tests/extension_points_guard.rs`, and the table tests in
   `dialects/tests.rs` that pin the list (keys, extensions, `can_send`, probe; they fail until
   the list there is extended). The Output pick, save dialog, file filter, Send availability and the
   manual tool change flag follow from the descriptor.
   **A twin** (a controller that writes another's words under its own name, GRBL M3 and GRBL-STM
   of `t049`) is one file with `rules: super::grbl::FACTS.rules`, plus the four registry lines,
   its three goldens (data) and the test arms above: two production files for two twins, and the
   table test asserts the rules are equal. A controller with words the rule table lacks (Smoothie,
   Duet, Masso, UCCNC, Generic in `t049`) adds the field or variant to `src/gcode/rules.rs` of the formats crate's repository (a PR there, a tag, a bump here), which the one
   writer reads; the writer never compares a dialect.
   Since `bn46-cnc-flat-and-round-operations` the `arcs` field has three values (`Helical`, `FlatArcs`, `Chords`); a dialect without a quoted helical arc stays on `FlatArcs`.
4. Stays manual: the project `format_version` bump for the new stored key (Frage 559 was answered A on 2026-12-07: the bump stays, see section 6), and the docs.

### B. A second laser output format (Marlin, say)

There is no table yet (§5: one member). The PR that adds the second format:

1. Turns `job_write.rs` into the registry of shape A, with `LaserFormat` and `grbl.rs`,
   `marlin.rs` as member files.
2. Makes the laser Output field a pick. It uses the shared output-pick helper of refactor R5 and
   the parse in `machines/values.rs`, as CNC does.
3. Adds the record format version and `format_version` bump.
4. For Send, needs a connector protocol (axis E1), unless the format's dialect is already spoken
   there. Ruida is binary and runs over UDP, so it is E1 and E2 as well.

### C. An embroidery file format (Husqvarna HUS, say)

1. In the formats crate's repository, create the folder `src/embroidery/formats/hus/` (bkdk slice 5, ADR myjw: the writers and readers
   live in the formats crate, `StitchJob` is their input) with `write.rs` and `read.rs`. A format that shares a block with
   another (PES with PEC) keeps the block as a further file of its folder. Add the variant to `embroidery::Format` and its arms of
   `Format::{write, read}` in `embroidery/mod.rs`.
2. Add the variant and its arms to the stored table `curvyo-embroidery-core/src/formats/mod.rs` (`OutputFormat`: key,
   label, maker and `first_record_version` stay Curvyo's; its `format` column points to the crate's `Format`). The writer
   dispatch, the import filter (`of_file_name` returns every format, as each one reads) and the pick come from the table.
3. Add the goldens: the crate's own `tests/fixtures/embroidery/literal.hus` in its repository (written and read back), and
   the end-to-end `embroidery_mvp_two_colours.hus` for a writer, `embroidery_long_jump.hus` and
   `embroidery_import/<source>.hus` for a reader in `curvyo-embroidery-core/tests/fixtures`. The golden tests discover them
   from `ALL`.
4. Stays manual:
   - a bullet in the crate repository's `NOTICE.md` when the code is ported (licence; the guard checks that
     `src/embroidery/formats/<key>/write.rs` and `read.rs` are named; the Licences view reads this notice and the
     embroidery-core one as one pyembroidery entry);
   - the format magic only in the crate: `curvyo-embroidery-core/tests/format_guard.rs` fails when a magic or header word
     appears in the family crate;
   - the arm in `format_index` of `extension_points_guard.rs`, the golden rows in
     `format_goldens.rs` and `import_goldens.rs`, and the key list in the unit test of
     `formats/mod.rs`;
   - the two extension copies in `curvyo-app/src/project.rs` and `frontend/src/platform/host.ts`
     (guarded, see section 4);
   - the version bumps.

**An embroidery machine with a direct protocol** has no Send path today: there is no embroidery
send shape, no protocol and no connector kind. The first one is a story with an ADR (it is axis E1
plus a new Send path on the embroidery page), not an extension. Later ones follow E1.

### D. A cutter language (Roland CAMM-GL, say)

1. In the formats crate's repository, create the writer `src/plotter/camm_gl.rs`, a
   `fn(&PlotterJob) -> String` on the crate's job type (the caller words `title`; the crate names no
   product). Map the cutter's values to the job in `curvyo-cutter-core/src/plotter_job.rs`. Create
   `curvyo-cutter-core/src/formats/camm_gl.rs` with `pub(crate) const FACTS: CutterFormat`. All the
   capability facts are set explicitly: no defaults, so each one is a decision.
2. Add four lines in `formats/mod.rs`.
3. Add the goldens `cutter_camm_gl_<case>.<ext>` in `curvyo-cutter-core/tests/fixtures` and, in the crate's repository, one from a hand-written `PlotterJob` in `tests/fixtures/plotter`.
4. Optional, a built-in machine: one const and one `BUILTINS` row (F1).
5. A language that needs its own machine settings (like CutcutGo's Z heights) is not an extension.
   It adds stored fields to `CutterValues`, the record and copy readers, the fields view and the
   field edit, and it bumps the format. It is a slice with its own spec criteria.

### E1. A connector protocol (Marlin, or an embroidery machine's serial protocol)

1. Create `curvyo-connector-io/src/<proto>/controller.rs` with an `impl Controller`.
2. Add one arm in `controllers.rs` `controller_for`, the one place that maps a `ControllerConfig`
   kind to its controller (a kind on a new transport also needs its `Endpoint`, see E2). Add the
   kind to `ControllerConfig::KINDS` and `kind()`, and a fixture
   `tests/fixtures/config/connector_<kind with _>.toml` (the guard asks for it).
3. Add a wire `Dialect` value in `connector-core/message.rs`, with its golden message. This is a
   protocol change (ADR 0035).
4. Add a `ControllerConfig` variant in `connector-core/config/controller.rs`, with validation, label and
   `format` version. This is a `connector.toml` schema change (ADR 0071).
5. The frontend's `dialect` union in `connectorText.ts` is guarded against `Dialect`
   (`g_e_the_typescript_dialect_union_matches_the_wire`). The editor-wasm send shape uses the wire
   `Dialect` itself since R4, so it has nothing to edit.

The true minimum is 4 files: two published interfaces, the config file and the wire protocol, are
versioned separately and must be edited on purpose.

### E2. A connector transport (Bluetooth serial, say)

1. Create `curvyo-connector-io/src/<transport>_link.rs` with `open() -> Box<dyn LinkStream>`.
2. Add one `Endpoint` variant with its arms in `controller_link.rs`.
3. Add the `ControllerConfig` variant in `config/controller.rs`, as in E1.
4. Add it to the in-app launch form (`launch.rs`, `connectorLaunch.ts`) only if the form is to
   offer it. That is a UX decision, not a registration step.

### F1. A built-in machine

1. Add one `const` and one `BUILTINS` row in the family's `builtins.rs`. The 0171 Add-machine pick
   lists it.
2. Add a test of its numbers in the same file.
3. Refactor R7 drops the per-const `pub use` from `lib.rs`; tests use `builtin("<id>")`.

### F2. A machine family

Not an extension point (ADR 0097: one ADR per family, no shared machine trait). The shared places
derive from `Family::ALL`, and the new family's crate, session module and body components are the
feature.

## 4. Guard tests

Two kinds of guard, both in `curvyo-editor-wasm/tests/extension_points_guard.rs`. Editor-wasm
depends on every family core and on `connector-core`, so one test file can read every table.
The guards follow the style of `curvyo-ui-core/tests/acceptance_0093_tester.rs`
`ac15_the_extension_crates_have_no_io_network_or_gcode`.

**Source scans** (read `../<crate>/src/**/*.rs`, skip `*_tests.rs`, `tests/` and comment lines):

| Guard | Fails when |
|---|---|
| `g_a_cnc_dialect_names_stay_in_the_registry` | `OutputFormat::{Grbl,GrblHal,Mach3,Mach4,LinuxCnc}`, or a quoted dialect key, appears in `curvyo-cnc-core/src` outside `gcode/dialects/` and `builtins.rs`, or anywhere in `curvyo-editor-wasm/src` |
| `g_c_embroidery_format_names_stay_in_the_registry` | an embroidery `OutputFormat::`/`ImportFormat::` variant or quoted key appears outside `formats/` and `builtins.rs` |
| `g_d_cutter_format_names_stay_in_the_registry` | a cutter `OutputFormat::` variant appears outside `formats/` and `builtins.rs`. This catches the `== X` and `!= X` checks |
| `g_no_wildcard_over_a_format_enum` | a `match` whose scrutinee is a format enum has a `_ =>` arm (a simple scan: `_ =>` within a match block that names `OutputFormat::`) |
| `g_b_laser_format_names_stay_in_job_write` | `laser_core::OutputFormat::` variants appear outside `job_write.rs`, `machine_profile*.rs` |

While the refactors are pending, each scan carries an **allow-list with counts** of today's sites,
for example `("curvyo-editor-wasm/src/session/plotter/weeding_row.rs", 2)`. The existing debt
passes and any new spread fails. Each refactor shrinks its list to empty.

**Table tests** (iterate the registry):

| Guard | Checks, for every row of `ALL` |
|---|---|
| `g_every_table_round_trips` | `parse(key) == Some(member)`; the key is unique; the label is non-empty; an exhaustive match maps each variant to its index in `ALL`, so a variant missing from `ALL` fails (A, C, D, laser, `Family`) |
| `g_a_every_dialect_has_its_goldens` | `curvyo-cnc-core/tests/fixtures/cnc_<key>_<case>.<extension>` exists for the three slice-7 cases. Read with `std::fs` (`include_bytes!` cannot iterate) |
| `g_c_every_format_has_its_goldens` | a writer has `embroidery_mvp_two_colours.<key>`; a reader has `embroidery_import/pyembroidery_shift.<key>` (`embroidery_long_jump.*` has no `.dst`, so it is not the rule) |
| `g_c_every_ported_format_is_in_the_notice` | `curvyo-embroidery-core/NOTICE.md` names the member's file |
| `g_c_import_filters_match_the_readers` | `curvyo-app/src/project.rs` `EMBROIDERY_EXTENSIONS` and `frontend/src/platform/host.ts` `IMPORT_ACCEPT` hold exactly the readable keys (text scan; the app does not depend on embroidery-core) |
| `g_d_every_language_has_a_golden_and_a_send_spelling_that_parses` | a golden `cutter_<stem>_*.<extension>` exists (stems from a short map for the two older names, `mat12` and `scanncut`); `send` spellings pass `SendShape::parse` |
| `g_e_ts_dialect_union_matches_the_wire` | the `dialect?:` union in `frontend/src/lib/connectorText.ts` equals the spellings of `connector_core::Dialect` |
| `g_e_every_controller_kind_has_a_config_fixture` | each `ControllerConfig` kind has a fixture in `connector-io/tests/fixtures/config/` that reads and validates, named `connector_<stem>.toml` with `-` as `_` and a short stem map for today's names (`grbl-serial` is `connector_grbl.toml`). `hpgl-serial` and `gpgl-usb` have none today; they are added with the guard |
| `g_f_builtins_are_valid` | per family, `BUILTINS` ids are unique, `builtin(id)` finds each, its profile `is_valid()`, and `DEFAULT_BUILTIN` is in `BUILTINS` |

## 5. Refactors, ranked

Ranking is by pay-off (how likely a new member is: the customer named G-code dialects and
embroidery formats and protocols) against cost and risk. Every step is **behaviour-preserving**:
no stored key, no golden byte and no `format_version` changes. The existing goldens are the
safety net.

| # | Refactor | Pay-off | Cost | Risk | Who |
|---|---|---|---|---|---|
| R1 | A: `profile.rs` matches and `rules.rs` into `gcode/dialects/` with one file per dialect; `fields.rs` extension match reads `pick_detail`; the 3 `== Grbl` checks become `manual_change`; `slice7_goldens` iterates `ALL`; guards A | high | small | low (`manual_change` must equal today's `== Grbl`; check against `0161` criteria 75 and 76 and `ux-notes.md` 22.3 before merging the flag) | `refactorer` after the architect names the flag |
| R2 | C: `OutputFormat` and `ImportFormat` into one `FileFormat` table in `formats/`, writer and reader moved per format, `WriteInput`, `NOTICE.md` paths, golden tests from `ALL`; guards C including the two extension copies | high | medium | low | `refactorer` |
| R3 | D: writer dispatch from `editor-wasm/plotter/export.rs` into `cutter-core/formats/`; `file_type`, `send_shape`, the 8 cutter comparisons and the 2 wildcard arms become named facts; guards D | medium | medium | medium: naming the facts needs judgement | architect names the facts, then `refactorer` |
| R4 | E: `SendDialect` in editor-wasm replaced by `connector_core::Dialect` (editor-wasm already depends on it), cause texts become a `Dialect` method; `controllers.rs` with one `controller_for`; guards E | medium | small | low | `refactorer` |
| R5 | One output-pick helper in `machines/fields.rs` for CNC, embroidery and cutter, rows from the table | low (enables B) | small | low | `refactorer`, with R1 to R3 |
| R6 | B: nothing until the second laser format (§5) | n/a | n/a | n/a | the story that adds it |
| R7 | F1: drop per-const `pub use` of built-ins; guard F | low | small | low | `refactorer` |

**Done on this branch:** R1, R2, R2b (the writer and reader code moved into `formats/<key>/`, `JobError::NoWriter`) and R4 with R4b (`controllers.rs` `controller_for`, `ControllerConfig::KINDS`, the guard `g_e_every_controller_kind_has_a_config_fixture` and a scan that keeps the kind names in `controllers.rs`, both in `curvyo-connector-io/tests/controller_kind_guard.rs`), each one commit, plus one commit with their guards. The
guard file now holds the table tests `g_a_*`, `g_c_*`, `g_e_*` (dialect and format round trip,
goldens, `NOTICE.md`, both import filter copies, the TypeScript dialect union), the scans
`g_a_cnc_dialect_names_stay_in_the_registry` and `g_c_embroidery_format_names_stay_in_the_registry`
(allow-list: the two built-in default formats, one each) and `g_no_wildcard_over_a_format_enum`
(a `_ =>` or a binding arm over a format enum; allow-list: the cutter `file_type`, pending R3).
Not yet: guards D, B, `g_f`.

Order: R1 (with its guards), R2, R4, R3, R5, R7. Each refactor is commits on the branch that
carries it (CLAUDE.md §4). The guards land with their refactor, and allow-lists cover what is not
yet done.

## 6. What stays manual, and why

- **Golden files.** They are data and the reference for review. `CURVYO_BLESS=1` writes them, and
  a person reads them against the controller's documentation. The guard demands them; it cannot
  judge them.
- **Licence provenance** (`NOTICE.md`, SPDX lines). A port from pyembroidery or another project
  must be recorded by hand. The guard checks only that the entry exists.
- **Stored ids and version bumps.** A new key in a stored profile is unknown to an older build.
  Today each addition bumps the record format version and the project `format_version`, with two
  `.curvyo` goldens and a test, so an older build refuses the file rather than export the wrong
  dialect. Whether that stays is the customer's decision, Frage 559 (OUTPUT-KEY-VERSION). He answered A on 2026-12-07: the bump stays.
- **The connector's config schema and wire protocol.** These are published interfaces (ADR 0071,
  ADR 0035), so a new kind or dialect is edited there on purpose.
- **The frontend extension filter and the app's native dialog filter.** They are text copies
  (the app does not link embroidery-core, and the browser picker is built in TypeScript). They are
  guarded rather than derived. Deriving them would need a wasm call before the picker opens or a
  new app dependency, which is not worth it for one list.
- **Docs.** `docs/requirements.md`, the feature spec and its criteria, and the design-system row
  when the pick changes.
- **A member with its own settings** (CutcutGo, GP-GL's maker, GRBL's probe). That is feature
  work, by design.
