# ADR g7d3: Machine type extension points are descriptor tables

**Status:** Proposed 2026-12-06 (architect), branch `chore/machine-type-extension-points`. This ADR
is not `needs-customer`: it adds no crate and no dependency, and changes no stored key,
`format_version` or golden byte. The one persistence question it raises, whether a new output key
still bumps the format, is Frage 559 (OUTPUT-KEY-VERSION), answered A by the customer on 2026-12-07 (keep bumping). Origin: the customer,
2026-12-07: adding a machine type must be loosely coupled (Open/Closed), ideally one new file and
no edits elsewhere, and this must be ensured and documented. Recipes, measurements and guards are
in [`docs/guides/adding-a-machine-type.md`](../guides/adding-a-machine-type.md).

Relation to earlier ADRs:

- Refines [ADR 0064](0064-laser-job-builder-and-output-writers.md) decision "How a format plugs
  in", option A (a closed enum and one `match` per fact). The enum stays; the per-fact matches
  become one descriptor.
- Builds on [ADR 0097](0097-cutting-plotter-embroidery-and-cnc-families.md): families share
  records and crates, not a machine trait. That stays.
- Leaves [ADR 0035](0035-machine-connector-protocol.md) and
  [ADR 0071](0071-connector-api-ctl-and-maintenance-mode.md) unchanged: the wire `Dialect` and the
  `connector.toml` kinds stay closed.


Note 2026-12-27 ([ADR myjw](myjw-plotter-and-embroidery-formats-in-machine-formats-core.md), bkdk slice 5): the embroidery
`FileFormat` table keeps its stored key and product columns. Its `write` and `read` columns become one
`format: machine_formats_core::embroidery::Format`, whose `write` and `read` are one `match` each in the formats crate.
Recipe C of `adding-a-machine-type.md` follows with the build.

## Context

The measurement of 2026-12-06 (guide section 1) counted the code files that name the newest member
of each axis:

- CNC dialect `LinuxCnc`: 15 (5 of them comment-only).
- Embroidery format `U01`: 16.
- Cutter language `Dxf`: 15. `CutcutGo`, which has its own settings: 42.
- Connector protocol `gpgl-usb`: about 12 with its second layer.
- Built-in machine: 2.

The frontend already knows no format key except one import filter string, and CNC `Rules` and the
`BUILTINS` tables already have the target shape.

The cost is not the exhaustive matches; the compiler finds those. The cost is three things the
compiler cannot see:

- **Capability checks written as `== Format::X` or `_ =>`.** There are 11 comparisons and 2
  wildcard arms, mostly in `curvyo-editor-wasm`. A new member silently takes the default branch.
  Four more comparisons gate a member's own stored settings and stay feature code.
- **Duplicated lists.** Examples: the CNC extension in `machines/fields.rs`, the embroidery
  extensions in `curvyo-app` and in `host.ts`, `ImportFormat` beside the embroidery
  `OutputFormat`, and `SendDialect` beside the wire `Dialect`.
- **Writer dispatch on the wrong side.** The cutter writers are chosen in the wasm session; CNC
  and embroidery choose theirs in the core.

Each format change also bumps the stored formats (record format version, project
`format_version`, two `.curvyo` goldens). That is the true floor beyond "one file".

### Options

**How a member registers.**

- **A. Closed enum plus one exhaustive descriptor match per axis, members in their own files
  (chosen).** One registry file holds the enum, `ALL`, the `mod` lines and
  `const fn facts(self) -> &'static Descriptor`. Each member file holds its descriptor `const` and
  its writer or reader.
  - Adding a member is one file plus four adjacent lines in the registry.
  - A missing arm does not compile, and a missing `ALL` entry fails a table test.
  - Precedents: CNC `rules()` and the `BUILTINS` tables.
- B. A `macro_rules!` that declares enum, `ALL` and match from one line per member (precedent:
  laser `bounded_integer!`). Rejected: it saves three lines per member at the price of an enum
  that rustdoc, code navigation and the review guide no longer show as written. Kept as the
  fallback if the four lines prove error-prone.
- C. A `build.rs` that generates the registry from the files in a folder. This is literally one
  file with no edits elsewhere, and needs no dependency. Rejected: the enum would be generated and
  invisible to readers and tools, there would be a build script per family, and a stored key
  would come from a file name.
- D. Link-time registration (`inventory`, `linkme`). This is the only way to "zero edits" without
  generated code. Rejected: it needs a new dependency, is unreliable on `wasm32-unknown-unknown`,
  which every `*-core` must build for (CLAUDE.md §6), and gives up exhaustiveness.
- E. `Box<dyn Format>` registries. Rejected: the members are values, not types. A trait object
  adds indirection and loses the exhaustive match that guards the stored ids.

**Where a capability lives.**

- **A. A named field of the descriptor, read by every caller (chosen).**
- B. `== Format::X` at the caller (today). Rejected: silent for every new member.

## Decision

1. **Per axis, one registry file and one descriptor struct of data and `fn` pointers**:
   - CNC dialects `curvyo-cnc-core/src/gcode/dialects/`;
   - embroidery file formats `curvyo-embroidery-core/src/formats/`, which merges `ImportFormat`
     into the one table (`read`/`write` are `Option<fn>`);
   - cutter languages `curvyo-cutter-core/src/formats/`, which moves the writer dispatch out of
     `curvyo-editor-wasm`;
   - connector protocols: one `controller_for` in `curvyo-connector-io/src/controllers.rs` over
     the existing `Controller` trait.

   The field lists are in the guide, section 2. The `*-core` crates stay pure and wasm-clean.
2. **The enum stays the stored, typed id.** `parse` rejects unknown keys. Outside the registry
   file, production code never names a member variant, never compares with `==`, and never
   matches with `_ =>` over a format enum. It asks the descriptor.
3. **Everything else is derived from `ALL` and `facts()`**: pick rows and their detail, save-dialog
   type, extension, send shape, import filter, golden discovery and table tests.
4. **Exceptions, which stay closed enums edited on purpose:**
   - `ControllerConfig`: the `connector.toml` schema, serde-tagged with per-kind fields.
   - The wire `Dialect`: the connector protocol.
   - `Family`: a family is a feature, with one ADR each (ADR 0097).
   - The laser `OutputFormat`: one member, so §5 says no table until the second arrives. The PR
     that adds it adopts this shape.
5. **Guards** (guide section 4), in `curvyo-editor-wasm/tests/extension_points_guard.rs`:
   - source scans that keep variant names and stored keys inside their registry (with an
     allow-list and counts while a refactor is pending);
   - a no-wildcard scan;
   - table tests: round trip, `ALL` completeness, a golden per member, a `NOTICE.md` entry per
     ported format, the two copied extension lists, and the TypeScript dialect union against the
     wire enum.
6. **Refactors R1 to R7** (guide section 5) are behaviour-preserving: no stored key, golden byte or
   `format_version` changes. They are suitable for the `refactorer` once the architect has named
   the capability facts (R1 `manual_change`, the R3 cutter facts).

## Question for the customer

Frage 559 (OUTPUT-KEY-VERSION): Does a new output format still need a new project file version?

Today every new stored output key (a dialect, a file format, a cutter language) bumps the record
format version and the project `format_version`. An older Curvyo then refuses the whole project
file, rather than export a machine's job in the wrong dialect.

- **A. Keep it as today.** Every addition bumps the format, and an older build refuses the file.
  Nothing changes.
- **B. One last bump, then the output key is open (recommended).**
  - From then on, an older build keeps an output key it does not know, unchanged.
  - It shows that machine's page with a notice ("needs a newer Curvyo") and refuses its Export
    and Send.
  - Later additions need no format bump, and older builds still open the rest of the project.
- **C. No bump.** An unknown key reads as the built-in's format with a notice (today's damage
  path). Risk: an older build exports a job in the wrong dialect after the notice is dismissed.

**Answered A by the customer, 2026-12-07:** every added output format still bumps the record
format version and the project `format_version`. The refactors did not depend on the answer.

## Consequences

- **What it takes to add one.** A G-code dialect, an embroidery format or a cutter language
  without its own settings is one new file, four lines in one registry file, blessed goldens and
  docs. Under the customer's answer A to Frage 559, it is also the stored-format bump. A connector
  protocol is at least four files, because two published interfaces change.
- **What stays manual:**
  - goldens, which must be reviewed against the machine's documentation;
  - licence provenance;
  - the two text copies of the embroidery import extensions (guarded, not derived);
  - members with their own settings, which remain feature work.
- **Wrong capability checks fail the gate.** A new `== Format::X` in the session fails a guard
  instead of slipping a future member into a default branch.
- **The existing exhaustiveness is kept**: a new variant still breaks the build at every match
  that must decide.
- **What it does not solve.** An older build still cannot know a newer key. Frage 559 B (a last
  bump that keeps an unknown key and refuses its export with a notice) would make later
  additions format-free. That is the customer's call.
