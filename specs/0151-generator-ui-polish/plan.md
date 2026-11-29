# Plan for 0151 slice 4 (leftovers of the generator stories)

Branch `story/generator-leftovers` (from `main`). The slice block of `specification.md` lists each item with its
source criterion. No `format_version` change, no new crate, no new dependency. Slices 1 to 3 are Done, see the
history of this file in git.

## Affected
- `curvyo-ui-core`: `svg_export_parts.rs` (part strokes), `instance_view.rs` (Finder in the Parts group),
  `instance_preview.rs` (`ghost_tile`), `colour_pick.rs` (`PaintTarget::GeneratedColour`; additive).
- `curvyo-editor-wasm`: `session/generators/panel.rs` and `pending.rs` (colour index and `picking_colour`, the
  eyedropper write), `session/colour_pick.rs`, `session/generators/library_set.rs` and `wasm_generator_presets.rs`
  (`library_generator_ghost_json`).
- `frontend`: `lib/generatorsBarWords.ts`, `components/GeneratorsBar.tsx`, `components/libraryBrowser/GeneratorsSet.tsx`,
  `components/panel/GeneratorBlock.tsx` (`ColourRow`), `ColourBlock.tsx` (no-alpha wording), `DropBadgePill.tsx`.
- Budget tests in `curvyo-geometry-core`, `curvyo-document-core`, `curvyo-editor-wasm`: new `tests/cpu_time/mod.rs`
  in the first two, `CpuInstant` in all three.

## Tasks
- [x] 1. Gap check against `main`: items 1 to 5 still open; of the listed budget tests 3 already use thread CPU time
- [x] 2. Item 5, test first: `code_paint.rs` painted code with a stroke, with and without Strokes as paths
- [x] 3. Item 4, test first: Parts group of a QR (`code_paint.rs`) and Detach part of the Finder (`part_tests.rs`)
- [x] 4. Item 6: `CpuInstant` and `cpu_time_of`, swap the `Instant` import of the 14 test files, remove the debt entry
- [x] 5. Item 1: bar words and keys (`generatorsBar0151.test.ts` first), hint line, tooltips, Escape in the bar
- [x] 6. Item 2: `ghost_tile` and `library_generator_ghost_json` (tests first), drag out, double-click, ghost tiles
- [x] 7. Item 3: `GeneratedColour` target, colour index and `picking_colour` (`generator_colour_pick_0151.rs` first),
  `ColourRow` with `ColourBlock` and `ColourPicker`
- [x] 8. Spec block, status, 0144 note; full gate into `gate-leftovers.txt`

## Validation
Rust: `curvyo-ui-core/tests/code_paint.rs`, `curvyo-editor-wasm/tests/generator_colour_pick_0151.rs`,
`tests/generator_presets_0151.rs` (tile drawing), `src/session/output/tests/part_tests.rs`; the 14 budget test files
run in the gate (budgets only assert in release builds, as before). Frontend: `tests/generatorsBar0151.test.ts`,
`generator_presets_0151.test.ts`, `generatedView.test.ts`. No DOM test framework exists, so the bar's keyboard run,
the drag out and the picker are model tests and need the customer's demo.

## Not built / deviations
See the slice 4 table in `specification.md`: the disabled Box from path segment, roving focus in the Library set,
the sync toggle in the Library rows.
