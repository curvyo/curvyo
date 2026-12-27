# ADR g155: The writers in `machine-formats-core`, repository `curvyo/machine-formats`

**Status:** Proposed (architect, 2026-12-23); licence and published history chosen by the customer:
MIT OR Apache-2.0 with the full history of the moved files (Frage js0z A, 2026-12-23).
The customer has also decided four things: the writers of every family move and the generators
stay (Frage ete8 A, 2026-12-16); the crate is pure and linked by the app and by the connector
(Frage w2m7 A); it lives in its own repository `curvyo/machine-formats`, which he created and which
is empty (2026-12-17). The crate name, the edges, the move recipe and the order are **(Proposal)**.
Spec [`bkdk`](../../specs/bkdk-canonical-machine-interface/specification.md), feature notes C1, C3
and C8 to C10 in its `adrs.md`. This ADR follows [0048](0048-vectrace-crate.md) (vectrace) and
[72h7](72h7-connector-in-its-own-repository.md) (relicensing check, `git filter-repo`). It amends
[0011](0011-workspace-and-crate-layout.md), [0064](0064-laser-job-builder-and-output-writers.md) and
[g7d3](g7d3-machine-type-extension-points-are-descriptor-tables.md) through reader's notes, which
are added in slice 1's PR.

## Context

- The CNC writer is `curvyo-cnc-core/src/gcode/`: one move loop and 12 dialect tables. The laser
  writer is `curvyo-laser-core/src/job_write*.rs`. The spike of 2026-12-17 (`spike/canonical-gcode`)
  wrote all 92 CNC and 86 laser goldens byte for byte from a typed program, in a crate that depends
  on no Curvyo crate.
- Some files hold more than writing:
  - The dialect tables also hold product facts: `can_send`, `pick_detail` and `manual_change`.
    For example, `dialects/linuxcnc.rs` has `can_send: false`.
  - The laser ramp and ticks (`job_write_ramp*`, `job_write_ticks*`) import test recipes.
  - `OutputFormat` is a **stored** choice: `cnc-core/src/profile_file.rs` parses it, the laser
    profile file has stored its spelling since format 6, and the profile copy in the project (ADR
    0039) holds it.
- CLAUDE.md §4 says: one checkout, nothing outside the project directory.
- vectrace was built inside the workspace and then cut out with its history (ADR 0048, 72h7 option
  A). The authorship check that the relicensing needs (72h7 decision 3) reads this repository's
  history, with its `Signed-off-by` lines.

Options:
- **A. A temporary workspace member during slice 1, then cut out in a `chore/` PR of its own
  after slice 1 (chosen).**
- B. Work directly in a clone of `curvyo/machine-formats`. Lost for four reasons:
  - The clone would be outside the project directory.
  - Every step would need a tag.
  - Two gates would run while the code is still moving.
  - The code would be published before it has stopped moving.
- C. Keep the crate in this workspace for good. Lost: the customer chose its own repository.

## Decision

1. **The crate.** `machine-formats-core` has one module per family; `gcode` comes first.
   - Rules: `#![forbid(unsafe_code)]`, builds for `wasm32-unknown-unknown`, no filesystem, clock,
     threads or UI text.
   - No `curvyo-*` dependency, not even a dev-dependency.
   - Dependencies: `thiserror`, and `serde` with derive from slice 1b (the stored machine config,
     ADR x7wr). Nothing else without a note here.
   - Public items:
     - `VERSION`: the crate version, `0.1.0` while it is a workspace member and equal to its tag
       without the `v` after the cut (S1-C38).
     - `gcode::Program` and its instructions.
     - `gcode::ToolTable`.
     - `gcode::MachineConfig`: in slice 1 it is the writer's input, built in memory; from 1b it
       is also stored.
     - `gcode::DialectKey`.
     - `gcode::ControllerFacts`.
     - `gcode::write_dialect(...) -> Result<Translation, TranslateError>`. A `Translation` holds
       the text, the line map, the hold steps and the warnings.
       (Note 2026-12-24, as built in slice 1: the entry is `gcode::canonical::write_dialect(&Parsed,
       &str key, &Facts) -> Result<Translation, Refusal>`; `Refusal` is the parse's type, so one text
       function words both; `ControllerFacts` is `Facts`; `Translation` has `text`, `line_map`, `holds`
       and `warnings`. Newly public for the family crates: `to_spindle_job`, `SpindleJob`,
       `Unsupported`, `Extra` and `Origins`.)
     - `gcode::write_canonical` and `gcode::parse_canonical` (ADR bw87).
     - `gcode::CHORD_TOLERANCE`.
2. **What moves** (by `git mv`, so `git log --follow` works):
   - From `curvyo-cnc-core/src/gcode/`:
     - `rules.rs`, `writer.rs`, `text.rs`, `canned.rs`, `chords.rs`, `header.rs`;
     - `m6_change.rs`, `manual_change.rs`, `setup_change.rs`, `changer_write.rs`,
       `pass_starts.rs`;
     - the spelling part of `dialects/*`.
   - From `curvyo-laser-core`: `job_write.rs`, `job_write_grbl.rs`, `job_write_addon.rs`.
   - The family crates' end-to-end fixtures stay where they are and stay byte-equal, now written
     through the crate (decision 8). The crate gets its own canonical `.ngc` goldens with one output
     per dialect key (ADR bw87, decision 8).
3. **What stays in Curvyo:**
   - every generator, including the laser ramp and ticks. They now end in a `Program`.
   - the profile records with their stored spellings. `OutputFormat` stays in both family crates
     unchanged, and one function per crate maps it to a `DialectKey`. No profile, record or project
     format changes.
   - the product facts of a dialect: pick label, `pick_detail`, file extension, `can_send` and
     `manual_change`. They stay in a table in the family crate, keyed by `OutputFormat`.
   - the frame writers (`gcode/frame.rs`, `job_write_frame.rs`, `job_frame.rs`), until 1n95 slice
     D.
   - `checks.rs`, which imports `CHORD_TOLERANCE`. The generator's `FLATTEN_TOLERANCE_MM` stays its
     own.
   - every sentence the user sees.
4. **Edges.** Four crates use the formats crate:
   - `curvyo-cnc-core` → `machine-formats-core`;
   - `curvyo-laser-core` → `machine-formats-core`;
   - `curvyo-connector-core` → `machine-formats-core`;
   - `curvyo-editor-wasm`, only through the family crates, unless it needs a type directly.

   While the crate is a member, the `dependency-edges` job in CI asserts that it has no `curvyo-*`
   dependency; that job is S1-C4's check. After the cut, its own CI asserts the same.
5. **From slice 1 until the cut (slice 1b too, if it is built first),** the crate is a workspace member `machine-formats-core/`. This ADR is the one
   CLAUDE.md §5 asks for.
   - Its licence field stays `AGPL-3.0-or-later` until the cut PR **(Proposal)**: the relicensing
     to MIT OR Apache-2.0 (Frage js0z A) takes effect when the crate is published.
   - CI's `discover-core-crates` finds it by its suffix.
6. **The cut** is its own `chore/` PR, after slice 1 has merged. It is not part of slice 1. Unlike
   other `chore/` PRs it **waits for the customer's word** and never merges on green CI alone,
   because it publishes code under a new licence.
   - **Licence and history (Frage js0z A, customer 2026-12-23):** MIT OR Apache-2.0, with the full
     history of the moved files, filtered by `git filter-repo`. His answer of 2026-12-23 is
     recorded as the written consent of the only human author that commit messages and author
     e-mail addresses become public. Not chosen: one squashed first commit (B), AGPL (C),
     Apache-2.0 only (D).
   - The authorship check of 72h7 decision 3 still runs at the cut: `git log` over every moved and
     moved-from path, in this repository, recorded in the PR. A second human author found then
     stops the cut until that author consents.
   1. Make the working clone under this checkout's ignored `target/` (`target/machine-formats-cut/`),
      so nothing is outside the project directory, and delete it after the push.
      - Run `git filter-repo` with one `--path` for `machine-formats-core/` and one `--path` per
        moved file and per earlier name of it, never per old directory, so that files that stay
        (`gcode/frame.rs`, `checks.rs`, the generators) do not enter the published history. A
        moved file's history is published whole, with the parts that stayed in Curvyo. Then move
        the crate to the repository root.
      - Before the first push the lead shows the customer what will be published: the filtered
        log with author names, e-mail addresses and messages, and the file list. A push cannot be
        taken back.
      The first push to the empty repository is the customer's, or made on his word.
   2. Add `LICENSE-MIT` and `LICENSE-APACHE` and a README that says "relicensed from
      AGPL-3.0-or-later by its author, <date>".
   3. Add CI:
      - fmt, clippy `-D warnings`, nextest, the wasm32 build and doc `-D warnings`;
      - `cargo deny` without copyleft;
      - DCO;
      - the no-`curvyo-*` check;
      - "the tag equals `VERSION`".
   4. Tag `v0.1.0`.
   5. In this repository:
      - drop the member;
      - add `machine-formats-core = { version = "0.1.0", git = "https://github.com/curvyo/machine-formats", tag = "v0.1.0" }`
        to the workspace `Cargo.toml`;
      - add the URL to `deny.toml` `allow-git`;
      - make `discover-core-crates` append `"machine-formats-core"` by name, as it does for
        vectrace;
      - add a Renovate group `machine-formats-core`;
      - copy `hello_mill.ngc` and its `mill-grbl` and `mill-linuxcnc` goldens into
        `curvyo-connector-core/tests/fixtures/canonical/` for the connector's test of S1-C23 (ADR bw87,
        Consequences).
   6. The lead adds the repository to CLAUDE.md §6.
   7. Notes go into ADRs 0006 and 0011.
7. **One version.** `Cargo.lock` holds exactly one `machine-formats-core`. A CI step like the rten
   check of ADR 0075 §5 enforces it.
   - The reason: `MachineConfig` and `Program` cross from the family crates into `connector-core`,
     and two versions would be two types.
   - When the connector leaves this workspace (72h7), app and connector pin tags of their own. They
     then meet only on the wire, which is guarded by `Welcome.formats.version` (ADR 3vpj) and the
     config's `format` (ADR x7wr).
8. **Releases.** A dialect fix is three steps: a PR in `curvyo/machine-formats`, a tag, and a bump
   here.
   - A release whose bytes differ for an unchanged input lists each difference in its notes, and
     raises the minor while the crate is 0.x.
   - Renovate's bump may automerge. Curvyo's end-to-end fixtures stay here (`curvyo-cnc-core/tests/fixtures`
     and the laser fixtures, now written through the crate), so a changed byte fails this gate.
   - A local `[patch]` entry is for trying only and is never committed.
   - Not on crates.io for now.

## Consequences

- About 2,500 lines leave the family crates. The writer edges (about 12 CNC and 15 laser types) are
  replaced by `Program`, `ToolTable`, `MachineConfig` and `ControllerFacts`.
- `deny.toml` gets a second `allow-git` entry, and `Cargo.lock` gets a second git source.
- Open branches that touch `cnc-core/src/gcode/` or `laser-core/src/job_write*` conflict with the
  move. The move therefore starts after PR 752 merges, and nothing else is open on those paths.
- Slice 1 is built and shipped with the crate as a workspace member, and so is slice 1b if it is
  built before the cut. Decision 6 comes after slice 1 as a `chore/` PR of its own, like the
  connector's move in 72h7 decision 6.
- The cut moves the `canonical/` and `refuse/` goldens out of this gate. The tests that need the
  generators (S1-C6, S1-C19) and Curvyo's end-to-end fixtures stay here, so a bump that changes a
  byte still fails this gate.

## Notes

- **2026-12-25, slice 1b step 1.** `serde_json` is a dev-dependency of the crate, for the config goldens
  only (architect: approved). The crate's new public items for the stored config are `Coord`, `Xy`,
  `WorkXy`, `HookId`, `AirFlow`, `AirOutput`, `AirChoice`, the two sections, `PauseProbe`,
  `ConfigHeader`, `FormatError` and the unit `ProbeDistance`. `gcode::MachineConfig` is now the stored
  config the connector holds, no longer slice 1's writer input.
- **2026-12-27, bkdk slice 5 ([ADR myjw](myjw-plotter-and-embroidery-formats-in-machine-formats-core.md)).** The crate
  holds four families: `gcode`, `laser`, `plotter` (HPGL, GP-GL, CutcutGo, DXF, Design Space SVG) and `embroidery` (DST,
  JEF, EXP, PES, VP3, XXX, U01, readers included). Ruida, Epilog and xTool are `1n95` slices H to J, not built. Decision 4
  gains two edges: `curvyo-cutter-core` and `curvyo-embroidery-core` to `machine-formats-core`. Decision 6's
  `filter-repo` paths gain the moved files that myjw decision 7 lists.
- **2026-12-27, the cut is done.** On the customer's order (2026-12-27) it was made inside the bkdk branch and its one PR,
  not as the `chore/` PR "shown first" that decision 6 asks for: invisible work is commits on the story branch, never its
  own PR (CLAUDE.md section 4), and the order says so. The first push and the tag `v0.1.0` were made by the lead on his word.
  - **Published:** https://github.com/curvyo/machine-formats, branch `main`, tag `v0.1.0` = commit `94bd52fb`, MIT OR
    Apache-2.0, its own CI green. The tree differs from the workspace member only in the manifest, the licence files, the
    SPDX lines of 20 embroidery files, README, NOTICE and the crate doc, a debt list, and two tests (below).
  - **Authorship check (72h7 decision 3):** one human author over every moved and moved-from path. 13 older commits of the
    public history carry no `Signed-off-by`; the README says so.
  - **Step 5 here, in the same commit:** the member and the directory are gone (`git rm`); the workspace `Cargo.toml` pins
    `machine-formats-core = { version = "0.1.0", git = ..., tag = "v0.1.0" }` next to vectrace and the six crates (cnc, laser, cutter, embroidery, connector-core, editor-wasm)
    take it as `.workspace = true`; `deny.toml` `allow-git` has the URL and the AGPL exception row is
    deleted (the crate needs none); `discover-core-crates` appends the crate by name; CI's `dependency-edges` entry and the
    wasm embroidery golden step of the crate are deleted (its own CI runs both); a CI step asserts one copy in `Cargo.lock`
    (decision 7); Renovate has the group `machine-formats-core`.
  - **Tests that changed home:** S4-C14 (the guide has its section) is `curvyo-laser-core/tests/formats_edge_bkdk.rs` and
    names the crate repository's goldens; the cross-crate half of S5-C4 (no Curvyo crate defines `micrometres` or
    `mm_of_um`) is in `curvyo-cutter-core/tests/acceptance_bkdk_s5_tester.rs`; the tests that read the crate's own files
    (S1-C3/C4 in `curvyo-cnc-core`) are replaced by one test that the crate is a git dependency at a tag and no member.
  - **Fixtures:** every golden a Curvyo test read from the crate's directory is copied into
    `curvyo-connector-core/tests/fixtures/{canonical,machine_config}/` (not only the three of step 5); the other crates'
    tests read them there. A bump that changes a byte fails here against these copies.
  - **Licences view:** unchanged in behaviour. The pyembroidery notice is `machine_formats_core::embroidery::NOTICE`, which
    the crate compiles in from its `NOTICE.md`; no file of the dependency is read from disk, so one pyembroidery entry
    lists every ported file (ux-notes.md 10.2).
  - Step 6 (CLAUDE.md section 6) is the lead's; step 7 is the notes in ADRs 0006 and 0011.
