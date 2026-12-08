# Plan for CNC materials (rebuild to the customer's range model)

Status: built (PR #639), four fixup commits. Builds the model of `specification.md` (criteria 1 to 24) on top of PR #639's branch,
deleting the rejected per-tool-kind model (`adrs.md` MR1) in the same commits. Four commits, each a
`fixup!` of `feat(curvyo-cnc-core): CNC materials with derived feed and spindle speed, format 106`
(`adrs.md` slice plan). Answers of 2026-12-08 (customer): Frage ak9h A (1.5 % / 3 % of d), 16j2 A
(slider 25 % per page, per-operation override), 0twa A (depth per pass 50 % of d, V-carve full depth).

## Affected crates
`curvyo-cnc-core` (units, material, material_calc, material_feeds, material_file, material_starters,
cutter_checks, tool_kind, tools, tool_file, profile*, operation_options, job, gcode), `curvyo-editor-wasm`
(`session/cnc/material_*`, `tool_page`, `job`, `machines`, `wasm_cnc`), `curvyo-document-core`
(`document.rs` version-106 paragraph), `curvyo-ui-core` and `curvyo-document-core` history names
(step "Safe range"), `frontend` (Materials group, slider, operation numbers, About page), `docs`.

## Tasks
Commit 1, cutter fields and spindle minimum (criteria 6 to 10)
- [x] 1.1 `tool_kind.rs` (`ToolKind`, `FluteForm`), flutes on every kind, flute form, centre cutting;
      tool record format 3 with goldens `flat_downcut_no_centre.json`, `v_bit_one_flute.json`,
      `damaged_flute_form.json`; `has_flutes` and `V_BIT_FLUTES` deleted (criteria 6, 7).
- [x] 1.2 `cutter_checks.rs`: centre-cut, flute-form and spindle-range lines; the page's output group
      (criteria 8, 9; 13 for the typed and Tool numbers).
- [x] 1.3 Profile spindle minimum: record format 13, profile copy key, built-in 0, editor fields and
      the pair commit `spindle_range_rpm` (criterion 10).
- [x] 1.4 Tool line 2 words in the session view (UX 5); spec Fragen answered, criteria 8 and 10 amended.

Commit 2, range materials and the calculation (criteria 1 to 3, 11, 13 to 17, 22)
- [x] 2.1 `units.rs`: `FeedPerTooth`, `Span`, `SafeRange`; `pct_unit!`, `PlungePct`, `DepthPct` deleted (MR2).
- [x] 2.2 `material_calc.rs` test-first: window, pick, n, v_f, plunge, actual values, reasons, default
      step-down (MR3, MR4, MR5; criteria 11, 13 to 15, 17, 18, 22).
- [x] 2.3 `material.rs` (ranges and note, `edit`, copy body), `material_file.rs` (format 8 body, five damaged
      fixtures), `material_starters.rs` (nine starters, `cnc_starters.json`) (criteria 1 to 3).
- [x] 2.4 `material_feeds.rs` order of sources and `ToolNumbers` (criterion 16); `material_checks.rs` and the old
      fixtures deleted; editor `material_*.rs`, `wasm_cnc.rs` and the minimum frontend type changes.

Commit 3, slider, per-operation numbers, S changes, format 106 (criteria 12, 16, 18 to 20, 23, 24)
- [x] 3.1 `OperationSettings` `safe_range` and `rpm`, `operation_numbers`, V-carve one pass (criteria 12, 16, 19).
- [x] 3.2 `CncJob.speeds` and the mid-run `M3 S` in every dialect (MR7); no dwell after it, so criterion 81's one-tool file stays the same whatever the change fields say.
- [x] 3.3 Page register `safe_range`, `set_cnc_safe_range` (step "Safe range"), copy refresh (criteria 12, 20).
- [x] 3.4 Version-106 paragraph in `document.rs`, goldens `cnc_page_v106.curvyo`, `cnc_page_damaged_v106.curvyo`,
      `cnc_grbl_material_derived.nc`, CPU budgets (criteria 20, 23, 24).

Commit 4, frontend and docs (criteria 4, 5, 21)
- [x] 4.1 Materials group, range editor, Note, result line, starters (criteria 3 to 5).
- [x] 4.2 Cutter fields in the tool row, spindle min and max side by side in the machine body (no pair commit yet), page slider, operation row (criteria 6 to 16).
- [x] 4.3 About CNC materials page, `cncMaterialsText.ts`, `docs/cnc-materials.md` and the strings test (criterion 21).
- [x] 4.4 Docs: ADR 0097 note, technical-debt row deleted, R-MFG-CNC-010, design-system rows, spec status; MR1 `rg` check.

## Validation
Core: unit tests per formula and edge, record goldens in `tests/fixtures/`, one test per criterion row of the
worked examples. Session tests through the wasm session. The job golden runs on the virtual GRBL. During work
`cargo nextest run --workspace -E 'package(<crate>)'`; the full gate once at the end. Not tried in a browser.
