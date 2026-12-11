# ADRs for Color management

Architect, 2026-12-08, for the first slice (tabs, old/current, history, built-in and user palettes, local
storage). **One new ADR (54aq, Proposed, `needs-customer`: persistence).** No new crate, no new
dependency, no document-model change, no `format_version` change. Choices marked **(Proposal)** are the
architect's and vetoable at the demo.

## ADRs this feature builds on

- [ADR 54aq](../../docs/adr/54aq-colour-palette-and-history-records.md): **new.** Where palettes, the active
  palette and the history live, their record shape and version, reading of damaged and newer records, the
  crate split. Realises the defaults of Frage ntae A, a3qx A and pzh9 A; accepted with the story PR.
- [ADR 0004](../../docs/adr/0004-persistence-and-cross-machine-sync.md) §6, §7, §9: one small file per
  record with UUID, `format_version` and `modified`; folder sync moves the data directory; a newer file is
  never partly read or written. 54aq follows all three; §8 (records in `curvyo-library-core`) is deferred
  as for the generator presets.
- [ADR 0038](../../docs/adr/0038-machine-profile-records.md) §1, §3, §4, §6: the reading rules (skip,
  count, never touch), the built-in in code with a non-UUID id, and the machine-local choice file in the
  config directory. 54aq copies them for palettes.
- [ADR 0105](../../docs/adr/0105-generator-presets-as-a-synced-per-user-library-kind.md) decisions 1 and 9:
  a per-user record in `curvyo-ui-core` on library-core's envelope, Tauri commands in `curvyo-app`, browser
  `localStorage`, a quota failure refuses the edit. 54aq follows the model, without sync.
- [ADR 0062](../../docs/adr/0062-synced-per-user-libraries.md): synced per-user libraries. Not used in this
  slice; later slice L2 adds palettes as a list kind with no record format change.
- [ADR 0096](../../docs/adr/0096-pen-window-a-second-webview-with-its-own-session-kept-equal-through-a-local-bridge.md):
  more than one session per app, hence 54aq decision 9 (history recorded read-put-write, lists re-read
  when a colour block tab is shown).
- [ADR 0001](../../docs/adr/0001-ui-framework-and-canvas-rendering.md) §5: strings and scalars across the
  wasm boundary; the session turns palette and history writes into host calls.

## Architect notes (2026-12-08)

1. **No document change.** "Old" (criterion 5) is session state captured on a selection change; "current"
   and the tab per block (criterion 3) are frontend memory. A history or palette click is an ordinary
   colour commit of `0017` (one step, `hex_text` / `parse_hex` of `style_entry`). Nothing new is stored in
   the project.
2. **Colour value.** Entries are four exact bytes (`Color` plus an alpha byte), not `Color` plus the
   `Opacity` float, so "all four bytes equal" is a byte comparison and a round trip never drifts. Applying
   an entry turns the byte into `Opacity` as the 8-digit hex field does.
3. **History recording lives in the session's colour-commit entry points** used by this block, not in the
   document: the Opacity field, an Escape-reverted drag and a no-op commit do not call it (criterion 7).
4. **For the PO (Proposal, 54aq decision 5):** with more than two readable user palettes on disk (folder
   sync, a later build) only the first two by creation are shown and New/Copy are inert; the spec needs a
   one-line wording for the hidden ones, or keep it silent. Damaged and newer records do not count toward
   the cap.
5. **For the PO (54aq decisions 7, 8):** a newer `colour-history.json` or `palette-choice.json` (after a
   downgrade) is never overwritten: the history then lives in memory for that run. Criterion 21 covers the
   damaged case only; add this or accept it as the default.
6. **Budgets.** At most 100 palette records of at most 4 KiB and one 4 KiB history file: no timing test
   needed beyond the existing session-open budget **(Proposal)**.
7. **Review points for the implementer's PR:** golden fixtures of 54aq Consequences; `read, write, read`
   identity of the canonical text; no `.broken` key in `host.ts` for palettes; the record never carries
   `kind`.

## Slice 2 (L1, `.gpl` import and export), architect 2026-12-08

Covered by the **addendum to ADR 54aq** (decisions 12 to 19), no new ADR. Criteria 24 to 40; Frage twar A,
77n4 A, jveq A.

1. **Codec:** `curvyo-ui-core/src/palette_gpl.rs` **(Proposal: the name)**, hand-written, no dependency.
   Bytes in at the edge (`read_gpl`: 256 KiB check, lossy UTF-8, BOM strip), then a text reader; the writer
   is text out. One decode path for both builds, tested in Rust (54aq decision 12, options J and K).
2. **Errors:** `GplError` (`thiserror`) with the spec's lines "File is too large.", "Not a GIMP palette.",
   "No colors found in the file."; skipped lines are a report struct, not errors (decision 13).
3. **Limits:** 256 KiB of file bytes; the desktop reads at most limit + 1 with a new
   `curvyo_storage_io::read_at_most`, the browser checks `File.size` first; no export limit (decision 14).
4. **Import edit:** `PaletteLibrary::import_palette` reuses the cap, name and `add_record` paths, so the
   palette is a format 1 record, selected, outside history. `palettes.rs` is already over ~500 lines
   before tests: the method goes to `palette_import.rs` or the PR justifies it (decision 15).
5. **Dialogs:** desktop `curvyo-app/src/palette_files.rs` (`pick_palette_file`, `export_palette_file`) on
   the pattern of `formats.rs` Import/Export formats, filters "GIMP palette" `gpl` and "All files", atomic
   write; browser `host.ts` reuses `pickTextFile` (given `accept` and `pickProject`'s focus fallback) and
   `downloadText` (decisions 16, 17).
6. **No record format change** (Frage 77n4 A): names dropped on import, hex names on export, "Basic" keeps
   its names. Frage 77n4 B would be format 2 with an entry name, the first step of L3 (decision 19).
7. **Fixtures:** `curvyo-ui-core/tests/fixtures/gpl/`, hand-written in each program's layout (not the GPL
   palettes they ship), byte-exact under the existing `-text` rule; list in 54aq's addendum Consequences.
8. **Review points:** no strict `from_utf8` on import; the size check is on bytes; the BOM strip is in core;
   export of the 20-entry and the alpha palette compared byte for byte; no new dependency in `Cargo.lock`.

## Rescope R1 to R10 (customer answers Frage 1 to 15), architect 2026-12-09

Six new ADRs, all Proposed and accepted with the story PR; ADR 54aq gains a note naming the decisions they
replace. Frage n5xp, 2hgb, 00d9, 2c4b, g9p3, f6mp and 57md are taken at their defaults (A, A, A, A, B, A, A).
No new crate. One dependency made direct (`moxcms`, already in `Cargo.lock`). One project `format_version` bump
(next free at merge: 110 after 0161 took 109) for R5, R7 and R9 together.

- [ADR 1v1w](../../docs/adr/1v1w-palette-store-as-gpl-text-with-curvyo-comment-lines.md): **new**, R1 to R3.
  `.gpl` store text with `# curvyo:` identity and entry lines, limits, strict store and tolerant import
  reader, export flattening, no built-in palette, migration of the format 1 JSON records.
- [ADR 09q8](../../docs/adr/09q8-palettes-as-a-synced-library-kind.md): **new**, R6. Fifth library kind,
  merge, conflict copy, the delete rule of criterion 67.
- [ADR pbzb](../../docs/adr/pbzb-project-colour-history-and-palette-copies-in-the-project-file.md): **new**,
  R5 and R7. Root keys `colour_history` and `project_palettes`, outside the restore engine, the bump.
- [ADR 92ty](../../docs/adr/92ty-thread-link-on-a-paint.md): **new**, R9. Style registers with the RGB they
  were applied with, SVG attributes, `thread_uses`.
- [ADR r5pn](../../docs/adr/r5pn-palettes-provided-by-extensions.md): **new**, R8. `Extension::palettes()`.
- [ADR p9z7](../../docs/adr/p9z7-cmyk-conversion-through-icc-profiles-with-moxcms.md): **new**, R10.
  `moxcms`, intent, persistence, reference profile, budgets, a spike before the plan.
- R4 (pick into the palette) needs no ADR: the picked colour is an ordinary entry add of ADR 1v1w decision 9.

### Readiness per slice (architect side; each also needs its UX notes)

| Slice | Architect | Remaining before Ready |
|---|---|---|
| R1 | 1v1w | UX "No palettes yet." state; PO: criteria 12 to 16, 36 aligned |
| R2 | 1v1w decisions 2, 3 | UX chooser for 100 palettes, grid for 512, entry rename; PO notes 2, 3 below |
| R3 | 1v1w decisions 4, 5 | UX notice wording; PO note 1 below |
| R4 | none needed | UX button and picking state |
| R5 | pbzb | UX two lists in the History tab |
| R6 | 09q8 | UX conflict copy and its notice |
| R7 | pbzb | UX "in this project" palettes, Add to my palettes |
| R8 | r5pn | UX read-only provided palettes |
| R9 | 92ty | UX: link in the cell and swatch tooltips only; nothing new in the panel unless the PO asks |
| R10 | p9z7, spike passed 2026-12-09 | UX Picker growth (U13); PO notes 5 and 10 below |

### For the PO (criteria to align; none is a customer decision)

1. Criterion 54's example is wrong: `#2F6FEE` at alpha 0x50 flattens to **190 210 250** (1v1w decision 5).
2. Criterion 17 (and 29): equal entries are equal in RGBA **and** maker and code, so a thread chart may hold two
   threads of one sRGB colour (1v1w decision 3).
3. Criterion 74: Copy palette (and Add to my palettes) of a provided palette over 512 entries keeps the first
   512 and reports "{n} beyond 512" (1v1w decision 2); criterion 69's cap is 1024 entries for a project copy.
4. Criterion 55: the `# curvyo:` line carries the full RGBA (not only the alpha); it is honoured on import only
   when its flattened colour equals the colour line, so a file recoloured in another program imports opaque.
5. Criterion 87: relative colorimetric **without** black point compensation (`moxcms` has none, p9z7 decision 3).
6. Criterion 53's budget is confirmed (200 ms thread CPU for 100 x 512, load and sync arrival).
7. Criterion 65: the conflict copy is named `<name> (conflict)`, made only where the local text lost.
8. Criterion 25 keeps 256 KiB: every user palette fits (worst case about 243 KiB at 512 entries).
9. Criterion 61 / Frage 2hgb: in a shared workspace the project history is everyone's (pbzb decision 6).
10. Criterion 88 (after the spike, p9z7 decisions 6 and 8): the round trip holds within 3 only for colours
    with every ink at most 75 %; a colour with a 100 % ink is on the gamut edge and only has to come back in
    gamut. The **(Proposal)** marker goes; the tolerance is measured. Wording in the R10 note below.

### Review points for the implementer's PR

- Store reader strict, import reader tolerant, one parser; `read, write, read` identity on the store goldens.
- The restore engine skips exactly `colour_history` and `project_palettes`; a commit writing only them is no step.
- Every colour route of the block drops the thread link in the same commit; readers apply the in-effect rule.
- `moxcms` is a direct dependency at the version `image` resolves; `Cargo.lock` gains no package.
- Migration marker written after the `.gpl` files; the JSON files are never written.
- R10: the reference profile is v2.1 with legacy Lab (p9z7 decision 6), `B2A1` of at least 65 points; if
  `encode` writes a profile ID (header bytes 84 to 99), the version patch zeroes or recomputes it.
- R10: the PR records the largest round-trip deviation on the decision 6 grid with a real FOGRA39 loaded by hand.

### Architect review of the R1 to R9 build (2026-12-09)

- Deviation R5/R7 (project history and copies written at save, not per colour commit): **accepted** as
  the amendment to ADR pbzb, on condition that the write merges with the stored register (pending
  entries in front; a copy only over an older `modified`) and clears the session's pending state.
- Deviation R9 (no SVG thread attribute on a paint that is off): **accepted** as the amendment to
  ADR 92ty decision 6.

### R10 spike result (2026-12-09)

`spike/moxcms-cmyk` passed (ADR p9z7 decision 8, amended with decision 6): `moxcms` reads an 8 MiB-class
profile and builds both transforms in 36 to 40 ms thread CPU native (budget 300 ms), builds for wasm32,
`cargo deny` passes. The round trip needs a 65-point `B2A` (17 points: up to 30/255 off) and holds within 3
only away from 100 % inks (2.9; with a 100 % ink up to 11, gamut clipping). The reference fixture is written
v2 with legacy Lab because `moxcms` reads lut16 Lab by header version. R10 is Ready on the architect side.
Proposed wording of criterion 88 for the PO:

> 88. Given a CMYK profile loaded, then for colours printed with each ink at 0, 25, 50 or 75 % (total ink
> at most 300 %), sRGB to CMYK to sRGB returns each 8-bit channel within 3 of the start; a colour with an
> ink at 100 % lies on the gamut edge and only has to come back in gamut. Tested on the reference profile of
> ADR p9z7 decision 6; the PR records the largest deviation seen with a real FOGRA39 loaded by hand.
