# Plan for 0151 slice 3 (generator presets)

Branch `story/generator-presets` (stacked on `story/generator-setup-first`, PR #535). Criteria 19 to 30 of
`specification.md`, ADR 0105, `adrs.md` slice 3 and the UX notes "Slice 3: presets". Frage 465 default A
(keep the content). No document `format_version` change, no new crate, no new dependency.

Slices 1 and 2 are Done, see the history of this file in git.

## Affected
- `curvyo-document-core`: `library_list.rs` (`LibraryKind::GeneratorPreset`, map `generator_presets`,
  `MAX_PRESET_TEXT_BYTES`; list format unchanged).
- `curvyo-laser-core`: `record_envelope::open`, `EnvelopeError` and `library_merge::decide` public (additive,
  ADR 0105 decision 6).
- `curvyo-ui-core`: new `preset_record.rs` (record text, envelope gate, name rules, merge, list rows) and
  `preset_values.rs` (save strip, apply overlay, update keep); `library_text.rs` (preset notices).
- `curvyo-editor-wasm`: new `session/generators/presets.rs` (the list, host writes, the block's row, save,
  apply, update, rename, delete) and `session/generators/library_set.rs` (the Library set, place without
  arming), `session/library_sync.rs` and `device_group_library.rs` (the fourth kind; a preset write never
  creates a stream entry), `wasm_generator_presets.rs` (bridge); `curvyo-ui-core::instance::change_values`.
- `curvyo-app`: new `src/generator_presets.rs` (list, write atomic, remove; ids gated).
- `frontend`: `platform/host.ts` (prefix `curvyo.generator-presets/`), `lib/generatorPresetsFile.ts`,
  `lib/generatorPresetsView.ts`, `hooks/useGeneratorPresets.ts`, `components/panel/GeneratorPresetRow.tsx` in
  `GeneratorBlock.tsx`, `components/libraryBrowser/GeneratorsSet.tsx`.

## Tasks
- [x] 1. ADR 0105 decision 4 assumption: an unknown root map survives `snapshot_state` (document-core unit
  test) (24, 26)
- [x] 2. Tests first, core: record round trip, goldens, unknown/newer/damaged, name rules, merge, save
  strip, apply overlay (added, removed, narrowed key), update keeps unknown keys, content rules (19, 20,
  21, 23, 24, 27, 28)
- [x] 3. document-core kind and laser-core visibility; ui-core `preset_record` and `preset_values` (19 to 24)
- [x] 4. Session: list loaded at open, save/apply/update/rename/delete, "Apply preset" undo step, writes
  queue, block row JSON, Library place without arming (19 to 23, 29)
- [x] 5. Sync: toggle off by default, no stream entry until switched on (also after a first sync),
  first sync skips presets, arrival, conflict copy as a visible local preset, switch-off, delete, server
  data free of `ZQX-CODE-7731` (25 to 28)
- [x] 6. CPU-time test: applying a preset to the biggest default ghost costs no more than a field edit (30)
- [x] 7. IO: `curvyo-app/src/generator_presets.rs`, `host.ts` prefix (24)
- [x] 8. Frontend: preset row in the block, Library Generators set (19 to 23, 25, 29, 30)
- [x] 9. Spec status, ADR 0105 status and index, design-system rows, technical debt; full gate into
  `gate-0151c.txt` (30)

## Validation
Rust: `curvyo-document-core` (unit test of the unknown root map, `tests/library_list_presets_0151.rs`),
`curvyo-sync-core/tests/library_stream.rs` (preset entry and off-marker goldens), `curvyo-ui-core/tests/
generator_presets_0151.rs` (record goldens, tolerance, content, names, limits), `curvyo-editor-wasm/tests/
generator_presets_0151.rs` (session and two-device sync over an in-memory relay) and
`tests/generator_presets_cpu_time.rs` (thread CPU time via `tests/cpu_time/`); `curvyo-app` unit tests of the
id gate; frontend `tests/generator_presets_0151.test.ts`; full gate into `gate-0151c.txt`.

## Not built / deviations
See the spec's "Slice 3 as built". In short: the label compares values; one "Keep the content" checkbox under
the row; the Library set has no drag-out, double-click, ghost tiles, sync toggle or roving focus; the
preset row's keyboard is the list's (one Tab stop) but the slice 2 Tab bridge is unchanged. The tester's
`acceptance_0116_tester.rs` got one match arm for the new `LibraryKind` (compile fix only).
