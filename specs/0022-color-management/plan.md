# Plan for Color management (first slice)

Branch `story/color-management`. ADR 54aq (Proposed, accepted with the PR), `adrs.md`, UX notes U1 to U13 are the
contract. No new crate, no new dependency, no document-model change, no `format_version` change. Module names
are the architect's Proposal (54aq decision 11). Choices of this plan are marked **(Proposal)**.

## Affected crates/modules

- `curvyo-ui-core` (pure): `colour_swatch` (RGBA bytes, hex), `palette_record` (record text, choice file,
  fixtures), `palettes` (built-in "Basic", shown list, cap, names, edits returning `LibraryWrite`),
  `colour_history` (24 entries, text, put-first). Fixtures in `tests/fixtures/palettes/`.
- `curvyo-editor-wasm`: `session/palettes.rs` (lists, outbox, "old" capture, apply swatch, restore old,
  history recording hooks on the colour commits), `wasm_palettes.rs` (strings only).
- `curvyo-app/src/palettes.rs`: Tauri commands that move text (list / write / remove palette; read / write
  history and choice), registered in `main.rs`.
- `frontend`: `platform/host.ts` (`localStorage` commands), `lib/palettesFile.ts` (load and flush),
  `lib/palettesView.ts` (decoders), `hooks/useColourBlocks.ts`, components `ColourTabs`, `OldCurrentPair`,
  `SwatchGrid`, `PalettePane`, `HistoryPane`, `ColourBlock` + `StrokeSection` / `FillSection` wiring.
- Docs: `docs/design-system.md` (heights, "Color management"), `docs/technical-debt.md` (palette records not
  merged), spec status, `specs/0017` criterion 22 amended, `docs/adr/index.md` (54aq stays Proposed).

## Tasks

- [x] 1. Core: `colour_swatch` + `colour_history` with tests first (put-first, 24 cap, damaged and newer text,
  canonical text round trip) (AC 7, 8, 11, 21).
- [x] 2. Core: `palette_record` + golden fixtures (full, empty, each damage case, format 2, non-UUID name,
  history full/damaged, choice damaged/newer), `read, write, read` identity (AC 20, 21).
- [x] 3. Core: `palettes` (Basic with names, order by `created`, cap 2 shown, New "Palette N", Copy "<name> copy N",
  rename rules, delete, add current, remove entry, move entry, unreadable count) (AC 12 to 19, 21).
- [x] 4. Session: palettes and history state, loaded from host text, outbox of writes; "old" capture on a changed
  selection, restore old as one undo step, apply swatch as one commit, history recorded on the commit routes of
  the block (hex, picker commit, eyedropper, swatch click, restore) and not on Opacity / reverted drag / no-op
  (AC 5 to 8, 10, 14, 17, 19, 23). Palette edits never mark the project dirty or touch undo.
- [x] 5. wasm surface (`wasm_palettes.rs`) and acceptance tests through `Session` (AC 5 to 8, 10, 11, 14 to 19, 23).
- [x] 6. Host: Tauri commands `palettes.rs` with the id gate and size limits, unit tests; browser commands in
  `host.ts` (key `curvyo.palettes/<id>`, `curvyo.palette-choice`, `curvyo.colour-history`) (AC 20, 22).
- [x] 7. Frontend: tab strip, old/current pair, swatch grid, History tab, Palette tab (chooser, control row,
  armed removals, rename, drag and Alt+arrows reorder), unreadable label, refused-write notice per UX notes
  U1 to U11 (AC 1 to 4, 6, 9, 13 to 18, 21). Component tests for keys and roving tabindex.
- [x] 8. Amend `0017` criterion 22 (old swatch is a Tab stop), design-system rows, technical debt, spec status
  (AC 4, docs).
- [x] 9. Full gate once (§7), fix until green.

## Validation

Done and not done: the full gate ran green once (see the report); no browser run of the demo path happened (no
browser tool in the build session), so the pointer drag to reorder, the focus moves after a removal and the
look of the tabs are checked by code and by the pure rules in `frontend/tests/colour_management_0022.test.ts`
only. A history or palette click that changes no colour records nothing (criterion 7 read strictly, **Proposal**);
a restore of objects that end with different RGB records nothing (**Proposal**).

Acceptance tests from the spec criteria in `curvyo-ui-core/tests/` and `curvyo-editor-wasm/tests/`; golden
fixtures; frontend component tests (vitest). Browser check of the demo path if the browser tooling is up (memory
limit applied); otherwise reported as not done. Known limits are listed in the report.

## Notes for the PR (architect review)

- `curvyo-ui-core/src/palettes.rs` is over 500 lines because about 250 of them are its unit tests; the
  code is one responsibility (the palette list and its edits). Not split (no second job to move).
- The session glue is two modules: `session/palettes.rs` (palettes, host queue) and
  `session/colour_memory.rs` (old colours, history entries a commit leaves).

## Slice 2: `.gpl` import and export (criteria 24 to 40, ADR 54aq decisions 12 to 19, UX notes U14 to U19)

No new crate, no dependency, no record format change. Palette code stays under about 500 lines per module.

### Affected modules

- `curvyo-ui-core`: `palette_gpl.rs` (codec: `read_gpl`, `read_gpl_text`, `write_gpl`, `gpl_file_name`, `GplError`,
  report), `palette_import.rs` (second `impl PaletteLibrary`: `import_palette`, the name rule shared with Copy).
  Fixtures in `tests/fixtures/gpl/` written by hand for this story (no copies of GIMP or Inkscape palettes).
- `curvyo-storage-io`: `read_at_most(path, max_bytes)` beside `read_to_vec`; `folder_texts` uses it.
- `curvyo-editor-wasm`: `session/palette_files.rs` (`import_gpl`, `export_gpl`), `wasm_palettes.rs` additions.
- `curvyo-app/src/palette_files.rs`: `pick_palette_file`, `export_palette_file`, registered in `main.rs`.
- `frontend`: `host.ts` (browser pick and download), `lib/palettesFile.ts` (import and export calls),
  `lib/gplNotices.ts` (report and refusal wording), `PaletteFileButtons.tsx`, notice slot in `PalettePane`.
- Docs: design-system "Palette controls" row, technical debt, README note, browser check
  `frontend/tests/browser/color-management.cjs` extended.

### Tasks

- [x] 10. Codec `palette_gpl` test-first: goldens (GIMP, Inkscape, chart over 20 with duplicates, CRLF with BOM,
  no `Name:`, wrong first line, value 256 and a fourth number, empty), byte-exact export of 20 entries and of
  alpha below FF, property test export then import (AC 25 to 32, 34, 35, 39, 40).
- [x] 11. `palette_import`: `import_palette` with name rules and the cap (AC 24, 26, 27, 30).
- [x] 12. `read_at_most` with tests (AC 25 "never loads a huge file").
- [x] 13. Session glue `import_gpl` / `export_gpl` and wasm; session tests: new active palette, no undo step,
  not dirty, refusals, report (AC 26, 29 to 31, 34 to 36).
- [x] 14. Host: `palette_files.rs` commands, `host.ts` browser pick and download (AC 24, 33, 37).
- [x] 15. Frontend buttons, focus rules, notice slot and accessible status per U14 to U19 (AC 24, 31, 35 to 37).
- [x] 16. Docs, browser check extended, full gate once (AC all).

## Rescope R1 to R9 (criteria 41 to 89; sources: specification "Rescope of 2026-12-09", UX notes U20 to U31, ADRs 1v1w, 09q8, pbzb, 92ty, r5pn)

R10 (models and ICC) waits for the `spike/moxcms-cmyk` result and is not planned here. One story PR at the end. Frage
defaults apply (Frage 23: the 224 px block). Document-model changes R5, R7, R9 share one `format_version` bump (the
next free number at merge; origin/main holds 109 today, so 110 unless main moved).

### Order and commits

R1 to R3 build the store and the Palette tab; R4 the eyedropper into the palette; R5 to R7 and R9 change the project
file and the library; R8 adds extension palettes. One commit per slice, signed off, pushed after the slice's green subset.

### Tasks

- [x] R1.1 Core: `PaletteEntry` (colour, name, maker, code), `palette_store` (store text format 2 with `# curvyo:` lines,
  strict reader by rewrite-compare, migration of the format 1 records), `palette_gpl` tolerant reader and the writer
  with flattening, `palettes` without a built-in palette, active none, delete picks the next (AC 41 to 46).
- [x] R1.2 Session and hosts: `load_palettes(files, legacy, migrated, choice)`, marker write after the store files, Tauri
  `list_palettes` for `.gpl`, `list_legacy_palettes`, marker commands; browser keys `curvyo.palettes-gpl/`,
  `curvyo.palettes-store` (AC 20, 41, 43, 45, 46).
- [x] R1.3 Frontend: "No palettes yet." state, "No palette" causes, no Basic anywhere (AC 41, 42).
- [x] R2.1 Limits (512 entries, 100 palettes), `MAX_STORE_ENTRIES`, entry names edit (F2, Rename color), import report
  "{n} beyond {limit}", "{n} names cut" (AC 47 to 53).
- [x] R2.2 Palette tab at 224 px: palette button with the in-place list, palette row and color row, the scrolling grid,
  Page Up and Page Down, drag auto-scroll (AC 2, 13, 14, 50, 51).
- [x] R2.3 Budget test 100 x 512 in thread CPU time (AC 53).
- [x] R3.1 Export flattening notice "{n} colors flattened onto white" (AC 54, 55); the writer and flatten are in R1.
- [x] R4 Pick color into palette (AC 56 to 58).
- [x] R5 Colour history per project (AC 59 to 64).
- [x] R6 Palettes sync as a library kind (AC 65 to 69).
- [x] R7 Project copy of the palettes the project uses (criteria 68 to 72): root map `project_palettes` (`<id> = store text`, 200 copies, 512 KiB each) in `project_colours.rs`; the session notes a palette as used when one of its entries is applied from the Palette tab (`apply_palette_swatch`) and writes the copies at save with the history (refreshed when the library holds a newer `modified`, never removed); the chooser lists a copy the library and the extensions lack under its id, read-only with the cause "In this project"; **Add to my palettes** writes it into the library with its id. `read_copy` is the store reader at 1024 entries and 512 KiB with the id given (a provided id is not a UUID). Tests: `palettes_projects_0022.rs`, `project_colours.rs`.
- [x] R8 Palettes provided by extensions (criteria 73 to 76): `Extension::palettes()` with `ProvidedPalette`/`ProvidedEntry` (contract CHANGELOG), `palette_provided.rs` turns them into records and runs the rules (a bad chart is left out; a test over every compiled-in extension fails CI), the session lists them read-only after the user palettes with the cause "Provided by <extension name>"; Copy keeps 512 and reports "{n} beyond 512". No chart ships (Frage f6mp A); the test extension lives in `palettes_projects_0022.rs` and `palette_provided.rs`; `Session::set_palette_providers` is its hook (a used test double). The extension's name for the cause is the manifest `name`.
- [x] R9 Thread identity (criteria 77 to 82): `thread_link.rs` (registers `stroke_thread`/`fill_thread`, in-effect rule, `Document::thread_links`, `edit_style_linked` writes colour and link in one commit), the colour writer `write_changes` drops the register on any other RGB change or paint kind change, `thread_uses.rs` (`Document::thread_uses`, `Session::thread_uses`), the session writes the link when an entry with maker and code is applied (`apply_palette_entry`, by index) and keeps old links for the old button; clone, duplicate, copy and paste carry it through the style keys. SVG: `curvyo:stroke-thread` and `curvyo:fill-thread` as opaque `Shadow` strings, `svg_thread.rs` encodes and decodes (percent-encoded), the importer keeps a link where the paint is solid and on with the imported RGB; a paint that is off has no colour in the file, so no link is written for it (ADR 92ty decision 6 says nothing on this: Proposal). Tests: `thread_link_0022.rs`, goldens `thread_link_v110.curvyo` and `palette_copies_v110.curvyo`.

### Notes

- The two tester acceptance files of slices 1 and 2 (`acceptance_0022_tester.rs`, `acceptance_0022_slice2_tester.rs`)
  tested "Basic", the 20 entry cap and names dropped, all removed by customer answers; they are deleted, their
  still-valid cases are covered by `palette_gpl_0022.rs`, `palette_store_0022.rs` and the session tests. The tester
  writes acceptance tests for R1 onward from the criteria.

### Notes R4 and R5

- R5 deviates from ADR pbzb decision 4 in one detail (**Proposal**): the project history is kept in the session
  while the project is open and written into the root register in a reserved commit (`project_colours`) by
  `pack_for_save` and when a shared workspace file is packed, not in a commit after every colour step. Reason:
  the colour commits of 0017, 0020 and 0040 are asserted to be exactly one Loro change with a fixed number of
  operations, and a plain `pack` is used to inspect documents; a deferred write leaves all of them true, keeps
  undo, redo and go to version trivially outside history (the restore engine also skips the keys), and costs only
  that a shared workspace sees a member's history after that member saves. The format bump is 110 here (0161 took 109 on main).
- The svg export goldens of `curvyo-svg-core` carry the format number and moved from 108 to 110.

### Review fixes (R1 to R9)

- M1: the session keeps only what was recorded or noted since the last write (`pending_history`, `copy_updates`) and merges it into the stored registers at write time (ADR pbzb amendment); a copy is written only over an older one.
- M2: goldens `project_damaged_v110.curvyo`, `thread_link_edge_v110.curvyo` (document-core), `thread_link_v1.svg` (editor-wasm).
- L1: `session/colour_view.rs` (view JSON, helpers under 40 lines) and `session/project_colours.rs` split out of `palettes.rs`; `svg_export_parts::thread_attributes` out of `Parts::new`.
- L5: groups and captions in the chooser (My palettes, In this project, extensions). A conflict copy still sits at the end of the list (technical-debt line stays).

### R10 Colour models and the CMYK profile (criteria 83 to 89, ADR p9z7 as amended)

- [x] `curvyo-ui-core`: `colour_models.rs` (RGB, HSL, HSV, CMYK fields; exact 8-bit round trip over the 16-step cube; a grey keeps the last hue and saturation for display while an edit starts from saturation 0), `colour_cmyk.rs` (plain formula, `CmykProfile::read` with the 8 MiB and "Not a CMYK profile." refusals, relative colorimetric through moxcms `=0.8.1`, now a workspace dependency; the lock gains no package).
- [x] Reference profile `tests/fixtures/icc/reference-cmyk.icc` (2.7 MB): v2.1 header, Lab in the legacy encoding, `A2B1` 17 points, `B2A1` 65 points, profile ID and date zeroed or fixed so the builder (`tests/reference_cmyk/mod.rs`, shared with the editor-wasm budget test) reproduces the bytes. Round trip on the grid without 100 % ink: largest deviation **3** (limit 3); 100 % ink points stay in gamut; through whole-percent fields: **4** (not covered by the 3, recorded).
- [x] Budget (`curvyo-editor-wasm/tests/colour_cmyk_cpu_time.rs`, release): read and both transforms of a 7.7 MB profile 43 ms (budget 300 ms); one colour both ways 74 ns (budget 0.1 ms).
- [x] Session: `session/colour_model.rs` (model for both blocks, session only; preview, typed text, steps; load, restore, forget profile with host writes) and `wasm_colour_model.rs`. Fields are previewed through the style preview and committed by `commit_style_preview`; a typed value is one commit and one undo step; alpha is kept; a mixed selection shows Mixed fields and edits start from the first object's colour (Proposal).
- [x] Host: desktop `cmyk_profile.rs` (`cmyk-profile.icc` and `cmyk-profile.name` in the config folder, atomic writes), browser IndexedDB `curvyo-colour` / `profiles` / `cmyk` (`platform/cmykProfileStore.ts`); `lib/cmykProfile.ts` reads once and gives every session the profile.
- [x] Frontend: `ColourModelFields.tsx` (strip 28 px at y 124, fields 76 px at x 0/84/168, K in row 2 with the profile line, Forget and Load), reusing `ValueField` without the reset slot; the refusal shows in the block's notice slot. Browser check `color-management.cjs` covers strip, positions, typed hue, CMYK group names, refusal, load through the file chooser, reload and forget.
- Not tested: a real FOGRA39 profile (the demo check by hand); the desktop commands of `cmyk_profile.rs` (no Tauri test harness; the browser path is the one the script drives); a v4 profile with lut16 Lab (moxcms reads it at full range, ADR Consequences); Home and End on a field only preview (the ValueField contract), the release commits on blur through the next settle.
