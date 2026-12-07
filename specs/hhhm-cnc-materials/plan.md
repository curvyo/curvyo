> **Superseded 2026-12-08:** the plan built the rejected model (PR #639, unmerged). The implementer writes a new plan from `specification.md`, starting with the section "Changes to what was built".

# Plan for CNC materials (slices 1 and 1b)

Status: slices 1, 1b and 3 built (commits 1 to 5 of `adrs.md`); slice 2 is not built. Slice 3 shipped
after Frage 3s83 A (customer, 2026-12-08): the starter values are marked estimates, not published-table values.

## Decisions made while building (all **(Proposal)**, vetoable at the demo)

- **Empty rows (deviation from CM1):** every number of a row may be absent, so "Add Ball end mill
  row" can add an empty row without shipping a built-in number. A row missing a number the kind
  needs is not used (Default runs, its own warn line); an unknown key or an out-of-range value is
  Damaged.
- **Pick carries the id (HM5 with CM5):** `set_cnc_material(name, id)`; two own materials of one
  name are both listed and the pick can name either; a tool-row-only name has no id.
- **No starter dependency in slices 1 and 1b (slice 3 then added them, see task 5):** no `builtin-*` branch, no starter order or look, no
  starter page in the project golden, and the Cutting speed entry does not mention starters.
- **CM6 (finding 5):** feed and plunge lines only for numbers whose Source is Material.
- **Name order, no windowing (UX 1, 2):** own materials list by name (the list has no creation time), and the group is not windowed (a folded row is one button; 200 rows are measured on the session side only).
- **The format bump is 106** (CM9), fixed at the final PR as the next free number at merge.

## Affected crates/modules
- `curvyo-cnc-core`: `units.rs` (ChipLoad, CuttingSpeed, PlungePct, DepthPct), `material.rs`,
  `material_feeds.rs`, `material_checks.rs`, `material_file.rs`, fixtures `materials/`.
- `curvyo-document-core`: `CURRENT_FORMAT_VERSION` 106.
- `curvyo-editor-wasm`: `session/cnc/material_library.rs`, `material_view.rs`, `tool_page.rs`,
  sync/list/journal arms (`library_sync*.rs`, `materials/`, `history.rs`, `library_journal.rs`),
  `wasm_cnc.rs`.
- `frontend`: `CncMaterialsGroup.tsx`, operation numbers, `cncMaterialsText.ts`, info tab;
  `docs/cnc-materials.md`.

## Tasks
- [x] 1. Units, material model with range messages, derivation, order and Source, limit checks
      (fulfils AC 1, 2, 3, 5, 7, 14, 15, 26, 27, 28, 29, 31). Commit 1.
- [x] 2. Record format 8 of kind `cnc` in `materials/`, merge, goldens, ADR 0097 note (AC 11).
      Commit 2.
- [x] 3. Library in the session, journal and sync arms, page register `material_copy`, resolution
      in `resolve_cnc_tools`, output group lines, Source in the operation view, format 106 with
      `cnc_page_v106` and `cnc_grbl_material_derived.nc`, budgets (AC 4 to 10, 12, 13, 16, 24, 25).
      Commit 3.
- [x] 4. Materials group, pick, Source lines, (i) buttons, About CNC materials page and
      `docs/cnc-materials.md` with its string test, spec status, design-system rows (AC 6, 12, 13,
      30, 32, 33). Commit 4.

- [x] 5. `material_starters.rs` (five starters, fixed `builtin-*` ids, never written), golden
      `cnc_starters.json`, the test that every starter on every built-in tool stays within 12,000 rpm
      and 500 mm/min; the group and the pick list them first ("Starting point: test on scrap", Duplicate
      only; an own record of the same name beats a starter in the pick); the About intro sentence,
      `docs/cnc-materials.md`, technical debt row (AC 22, 23). Commit 6 on the branch.

## Validation
Unit tests per formula and edge in core; record goldens in `tests/fixtures/materials/`; session
tests through the wasm session; the job golden runs on the virtual GRBL; `cargo nextest` per
package during work, the full gate once at the end. Not tried in a browser by the implementer.
