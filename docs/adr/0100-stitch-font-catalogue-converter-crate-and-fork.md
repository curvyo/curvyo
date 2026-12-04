# ADR 0100: Stitch font catalogue: a converter crate in the workspace and Curvyo's fork as a Git catalogue

**Status:** Proposed 2026-12-02 (architect). Not `needs-customer`: the customer decided the catalogue,
the fork and the outline fonts (Frage 513 C) and the licence rule (Frage 512 B, ADR 0099). Asked
by `specs/0160-embroidery` slice 15 (criteria 170 to 182). It adds one crate (amends
[ADR 0011](0011-workspace-and-crate-layout.md) §2), one dependency, a font entry in the Git
catalogue index and a second ready entry (amends [ADR 0085](0085-online-template-sources-read-only.md)
decision 3), and two registers in the font library entry (extends `specs/0160-embroidery/adrs.md`
EM59). Details and tests: `specs/0160-embroidery/adrs.md` EM63 to EM71. The number is the next
free one in the machine families' range (index).

## Context

- **Frage 513 C:** the Ink/Stitch fonts are not bundled. They come as a catalogue in the library,
  made from Curvyo's fork of `inkstitch/embroidery-fonts`. Each font is also a normal outline
  font, and its stitch data is loaded only when it sews.
- **Criterion 171:** the conversion is a program in the Curvyo workspace, so it shares the stitch
  font reader of slice 14 (`curvyo-text-core::stitch_font`). Its crate, binary and place are this
  ADR's.
- **The conversion needs** the E14 reader and glyph shapes (text-core, criterion 162), the union
  of overlaps (geometry-core), the font's own sewing for the stitch preview (embroidery-core and
  the GPL `curvyo-inkstitch-core`), ADR 0099's list (library-core), and a font writer.
- **The Git catalogue** (`curvyo-catalogue.json`, `catalogue_format` 1, ADR 0085 decision 3)
  lists templates only. `Wire` ignores unknown keys.
- **Nothing in the workspace writes a font file.** text-core reads fonts with `skrifa =0.48.0`
  (`read-fonts 0.45`, `font-types 0.12`), pinned exactly by ADR 0020 §2.
- **The tools in `tools/` are Python** and never link workspace crates.
- **`curvyo/curvyo` is public.** A workflow in the fork can check it out without a token.

## Options considered

**Where the converter lives**

| Option | For | Against |
|---|---|---|
| **A. New crate `curvyo-stitchfonts-ctl`: a pure `[lib]` and a thin `[[bin]]` `curvyo-stitchfonts` (chosen)** | Shares the reader, shapes and sewing; unit and golden tests in the gate; the `-ctl` suffix already means "a command-line binary over the core crates" (ADR 0071, `curvyo-connector-ctl` with lib and bin) | One more crate |
| B. A Python script in the fork | No Rust build in the fork | A second reader and no sewing: criterion 171 and the stitch preview of 177 need ours; drawn and sewn could drift |
| C. A `[[bin]]` or example in `curvyo-embroidery-core` | No new crate | File I/O, a font writer and PNG output in a `*-core` package; its dev-dependencies grow for every test of the crate |
| D. A `[[bin]]` in `curvyo-app` | No new crate | The fork's CI would build Tauri and WebKit to convert fonts |

**How the outline font is written**

| Option | For | Against |
|---|---|---|
| **A. `write-fonts =0.54.0` (fontations; MIT OR Apache-2.0) (chosen)** | The version that depends on `read-fonts 0.45`, as locked by `skrifa =0.48.0`: no new transitive crate (`font-types`, `indexmap 2`, `kurbo 0.13`, `log` are locked); same family as the reader; builds `glyf`, `cmap`, `GPOS`, `GSUB`, `name`, `OS/2` | Pinned exactly and bumped with `skrifa` in one PR; no CFF writer, so the outlines are TrueType (`glyf`) |
| B. Own minimal `glyf` writer (`head`, `hhea`, `maxp`, `OS/2`, `hmtx`, `cmap`, `loca`, `glyf`, `name`, `post`, `kern`) | No dependency | About 800 lines of binary format code, checksums and table rules we would own; kerning in the old `kern` table only |
| C. Own CFF writer | `.otf` with cubic outlines | CFF charstrings and the CFF INDEX format are larger than B; the union gives line segments anyway |

**Previews:** an own supersampled segment rasteriser plus `png` (locked, MIT OR Apache-2.0)
against `tiny-skia` or `resvg`. Wide stitch lines on white need only capsules, about 60 lines; the
other two would be new crates for one picture per font.

## Decision

1. **Crate `curvyo-stitchfonts-ctl`** (native only, not built for wasm32 and outside the
   `core-wasm32` job, which takes `*-core` only; `#![forbid(unsafe_code)]`; AGPL-3.0-or-later with
   its `deny.toml` exception row).
   - **Library `curvyo_stitchfonts_ctl` (pure):** bytes in, bytes out, no filesystem or clock.
     Modules: `gate` (ADR 0099 on both layers), `outline` (shapes to TrueType glyphs), `ttf`
     (tables), `specimen`, `stitch_preview`, `raster`, `entry` (index entry and `font.toml`),
     `table` (`licences.md`) and `pr_body`.
   - **Binary `curvyo-stitchfonts`:** subcommands `convert` and `check`; reads and writes files
     only.
   - **Edges:** `→ text-core, embroidery-core, geometry-core, library-core` and
     `write-fonts`, `png`, `zip`, `sha2`, `serde_json`, `toml`. Through embroidery-core it links the
     GPL `curvyo-inkstitch-core`, as the app does (ADR 0097 §7). The binary is run only in CI, and its
     output is font data under each font's own licence.
   - **No crate depends on it.** If a later slice makes outline fonts in the app (Out of scope of
     slice 15), `outline` and `ttf` move to a core crate then.
2. **Outline font: TrueType outlines in `<id>.ttf`.**
   - The glyph shapes come from `stitch_font::shapes` (criterion 162, one function for drawing and
     converting). They are flattened, merged with the nonzero union of `curvyo-geometry-core`,
     scaled so that one em is the font's `leading` (as the E14 face), rounded to integer units (at
     least 1000 per em) and written as `glyf` contours, outer clockwise. Sewing keeps E14's
     layout; the drawn `.ttf` follows within half a unit per glyph.
   - Kerning goes to `GPOS` and ligature glyphs to `GSUB liga`. `fsType` is 0.
   - A fixed text in name ID 10 marks the file as a converter output. Only such bytes can borrow
     the stitch data of a same-named installed font (EM67), so a maker's own TrueType font of the
     same name is never sewn with stitches.
   - `head` dates are the upstream folder's last commit time, so the output is reproducible.
   - The file is named `.ttf`, since its outlines are `glyf` (finding 1 of EM71 for the PO; the
     customer's answer says "TTF/OTF").
3. **Catalogue index: a `fonts` array beside `templates`, `catalogue_format` stays 1.**
   - An additive list that older readers skip is not a misread (ADR 0004 §9). An older build
     shows the fork's catalogue as empty.
   - Field names and checks: EM65. Every fetched file has its SHA-256 in the entry.
   - The per-file limit is the font library's 16 MiB (`MAX_SYNCED_FONT_BYTES`). A font over it
     stays out with its reason in `licences.md`.
   - The reader requires a stated licence (plus credit when it needs one) but does not apply
     ADR 0099's list to a catalogue the maker adds. The list gates what Curvyo offers, and that
     is the conversion's output (Frage 512 B).
4. **Second ready entry** "Curvyo stitch fonts" at
   `https://raw.githubusercontent.com/curvyo/embroidery-fonts/catalogue/`. The host is the same
   as the first entry's, so no new host, no CSP change, and GET only on the maker's action.
5. **Library record:** an installed catalogue font is one font entry, keyed by the `.ttf`'s hash,
   with `kind` absent (a font file). It has two new registers: `stitch` (the zip's hash, size and
   name) and `origin` (catalogue address and font path). Builds without them list it as a plain
   outline font. Details: EM66.
6. **Project:** a text in a catalogue font is an outline text (`FontKind::Outline`, `face_hash`
   = the `.ttf`'s hash). No new field, so no `format_version` bump. The stitch zip never goes into
   a project. The `.ttf` is embedded as every outline font is (ADR 0047 decisions 2 and 7): it
   passed ADR 0099's list, so it is redistributable. That differs from criterion 181's "no font
   data", so it is finding 2 of EM71 for the PO.
7. **The fork `curvyo/embroidery-fonts`:**
   - `main` mirrors upstream; the workflow only fast-forwards it.
   - An orphan branch `catalogue` is the default branch. It holds the README, the workflow, the
     converter pin `tool.toml` (a `curvyo/curvyo` commit, a tag once tags exist), the reviewed table
     `review/underlying.toml`, and the output.
   - A weekly workflow on `catalogue` fast-forwards `main`, builds the pinned converter, runs
     `convert` and `check` and opens one pull request into `catalogue`.
   - The checks run inside that job, because a pull request opened with `GITHUB_TOKEN` starts no
     workflow. Steps: EM68.

## Consequences

- **One more crate** in the workspace build and clippy, and one exact pin (`write-fonts`). That
  pin moves with `skrifa`, and a bump re-cuts the converter's goldens and regenerates the whole
  catalogue (criterion 179).
- **The catalogue's bytes depend on the converter version** (`zip`, `flate2`, `write-fonts`,
  geometry). A converter bump that changes them shows Update on every installed font once. An
  unchanged converter keeps every unchanged folder's output byte-identical.
- **History growth:** each full regeneration adds the whole catalogue, about 100 to 250 MB
  compressed, to the fork's history. The README reports the size (criterion 182), and it is
  recorded as technical debt, not capped. Squashing the `catalogue` history means a force-push on
  a branch others read, so it waits for the customer.
- **Work outside `curvyo/curvyo`:** the customer creates and configures the fork (EM69), and the
  lead needs push and merge rights there.
- **A peer without the font installed** draws the embedded `.ttf` and sews the text as an outline
  text by the operation's stitch.
- This is not legal advice (as ADR 0006). The licence gate is ADR 0099's.
