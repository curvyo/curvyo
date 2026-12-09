# ADR p9z7: CMYK conversion through an ICC profile with `moxcms`

**Status:** Proposed 2026-12-09 (architect); spike passed 2026-12-09, decisions 6 and 8 amended. Not `needs-customer`: a permissive dependency that passes
`cargo deny` (CLAUDE.md §3); the customer's answers Frage 7 B (ICC profiles for CMYK) and the default of
Frage g9p3 B (the maker loads their own profile, nothing bundled) are realised as given. Spec
`specs/0022-color-management`, slice R10 (criteria 83 to 89). Accepted with that story's PR. Choices
marked **(Proposal)** are the architect's.

## Context

R10 adds HSL, HSV and CMYK fields to the Picker tab. HSL and HSV are formulas beside
`curvyo-ui-core/src/colour_hsv.rs`, with no dependency (criterion 85). CMYK through a maker's profile
(criteria 86 to 88) needs an ICC engine: parse a profile of up to 8 MiB, build sRGB to CMYK and CMYK to
sRGB transforms (LUT-based output profiles: `A2B`/`B2A` tags), in a `*-core` crate that builds for
`wasm32-unknown-unknown`. Objects keep sRGB RGBA only (criterion 89); the profile never enters a project.

### Options considered

| Option | Licence | wasm32 | Why it won or lost |
|---|---|---|---|
| **A. `moxcms` 0.8.1 (chosen)** | BSD-3-Clause OR Apache-2.0; its one dependency `pxfm` the same | pure Rust; SIMD paths are gated by target, so wasm32 compiles the plain path | **Already in `Cargo.lock`** through `image` 0.25.10 and already built for wasm32 in `curvyo-ui-core` and `curvyo-image-core`, so `cargo deny` already passes it; no new crate enters the tree. Parses LUT profiles (`lut8`, `lut16`, `mAB`, `mBA`), CMYK in and out, all four intents. Has a profile writer (`ColorProfile::encode`) for a test profile. Lacks black point compensation (commented out in 0.8.1). |
| B. `lcms2` (Little CMS) | MIT | C library through `lcms2-sys`: needs a C toolchain and libc for `wasm32-unknown-unknown`, FFI `unsafe` | The reference engine, with BPC. Lost: not buildable for the browser build without a C cross toolchain, and FFI `unsafe` in our tree needs its own ADR. |
| C. `qcms` | MIT | pure Rust | Firefox's engine. Lost: CMYK only as input (CMYK to RGB), no RGB to CMYK. |
| D. Our own ICC reader | ours | yes | Lost: about 1,500 lines of tag parsing and interpolation the spec does not ask us to own. |

## Decision

1. **Dependency.** `moxcms = "=0.8.1"` in the workspace (the version `image` already resolves, so the lock
   gains no package), used by `curvyo-ui-core` only, default features as `image` builds them. Renovate
   bumps it with `image`. The licence and the reason go into the PR's review guide.
2. **Module** `curvyo-ui-core/src/colour_cmyk.rs` **(Proposal: the name)**, one responsibility: CMYK
   values of a colour. Bytes in, values out, no I/O. `CmykProfile::read(bytes)` refuses more than
   `MAX_CMYK_PROFILE_BYTES` = 8 MiB ("File is too large.") before parsing, and anything whose data colour
   space is not CMYK or that lacks a direction for the intent ("Not a CMYK profile."), damage included
   (`thiserror` enum with the spec's lines). It keeps the profile's name (its description tag, else the
   file name) and both transforms.
3. **Intent: relative colorimetric, without black point compensation** **(Proposal; the PO amends
   criterion 87)**, because `moxcms` 0.8.1 has none and writing BPC ourselves (black point detection plus
   the scaling) is not worth it before the print-then-cut story (`R-MFG-CUT-002`) needs real output. Out of
   gamut colours are mapped by the profile's own `B2A` table, which is the clipping of criterion 87.
   Conversions run on `f64` values, rounded to whole percent and 8-bit channels at the edge.
4. **No profile** (criterion 86): the plain formula `K = 1 - max(R, G, B)` and back, in the same module.
5. **Persistence** (per app, machine-local, never synced, never in a project, nothing over the network).
   Desktop: the loaded bytes copied to `cmyk-profile.icc` in `app_config_dir()` (write atomic), read with
   `curvyo_storage_io::read_at_most`. Browser: IndexedDB database `curvyo-colour`, store `profiles`, key
   `cmyk`, the bytes and the file name (an 8 MiB profile does not fit `localStorage`; fonts set the
   precedent). A stored profile that no longer reads is treated as no profile and left untouched until the
   next load replaces it. The file dialog (`.icc`, `.icm`) is the slice 2 pattern of `palette_files.rs`.
6. **Reference profile and tolerance** (criterion 88; amended after the spike, decision 8). The test
   profile is **ours**: a CMYK output profile built in code from the plain formula plus a dot-gain curve,
   paper white and a solid black inside the sRGB cube, encoded with `moxcms`'s writer. Its bytes are
   committed as `curvyo-ui-core/tests/fixtures/icc/reference-cmyk.icc`, and a test checks the builder
   still makes them. No third-party profile is committed.
   - **Tables:** `A2B1` lut16 with 17 grid points, `B2A1` lut16 with **at least 65** (17 was up to 30/255
     off). Size: 17⁴·3·2 + 65³·4·2 bytes, about 2.7 MB, one binary fixture.
   - **Header v2.1, Lab in the legacy 16-bit encoding** (L\* 0..100 to 0..0xFF00, a\*, b\* to
     (v + 128)·256), because real press profiles (FOGRA39 and kin) are v2 and `moxcms` 0.8.1 reads lut16
     Lab by the header version (see Consequences). The builder sets the version after `encode`.
   - **Round trip:** for each CMYK grid point with every ink at 0, 25, 50 or 75 % (total ink at most
     300 %; at 4 × 75 % the cap excludes none, so all 256 points count), CMYK to sRGB, rounded to 8 bits,
     is the start; sRGB to CMYK (`f64`, not rounded) to sRGB, rounded to 8 bits, returns each channel
     within **3** of the start. Measured on the reference profile (2026-12-09): the largest deviation on this grid is **3** (so no headroom), and through the whole-percent fields the fields show (each CMYK value rounded to a whole percent before converting back) **4**; the whole-percent case is not
     covered by the 3.
   - **Points with a 100 % ink** lie on the gamut edge, where the `B2A` table clips (up to 11 off in the
     spike). They are checked only to stay in gamut: CMYK to sRGB lands in 0..1 per channel on the `f64`
     output, before any clamp. No round-trip tolerance.
   - **Real profile:** the PR records the largest deviation on the same grid with a real FOGRA39 (v2)
     loaded by hand in the demo. If it exceeds 3, the tolerance is revisited here, never loosened in the
     test.
7. **Budgets** (thread CPU time, `curvyo-editor-wasm/tests/cpu_time/`) **(Proposal)**: reading the 8 MiB
   limit's worth of profile and building both transforms at most 300 ms; one colour both ways at most
   0.1 ms after that. HSL and HSV: the round trip of criterion 85 over the sampled cube is exact.
8. **Spike result** (`spike/moxcms-cmyk`, 2026-12-09, never merged; evidence
   `curvyo-ui-core/examples/cmyk_spike.rs` on that branch). Asked: sRGB to CMYK and back with a LUT output
   profile at relative colorimetric, native and wasm, and decision 7 measured; else R10 ships HSL, HSV and
   plain CMYK only. **Passed; the fallback is not taken.**
   - Reads and both transforms work; a profile of the 8 MiB class (33-point tables) reads; read plus both
     transforms 36 to 40 ms thread CPU native (budget 300 ms). The per-colour budget is left to the R10
     timing test.
   - `curvyo-ui-core` with `moxcms` builds for `wasm32-unknown-unknown`; `cargo deny` passes.
   - Round trip (the decision 6 path): with 17-point tables up to 30/255 off. With a 65-point `B2A`:
     points without a 100 % ink within 2.9, all inks at most 50 % within 2.2, points with a 100 % ink up
     to 11 off (gamut clipping). Hence decision 6's grid without 100 % and the 65-point `B2A`; the
     tolerance of 3 stands, with 0.1 headroom.
   - `moxcms` 0.8.1 reads lut16 Lab at full range (0..0xFFFF) under a v4 header and at the legacy scale
     (0xFF00) under a v2 header; hence decision 6's v2 header.

## Consequences

- A direct dependency on a crate we already link; the wasm bundle grows only by the code paths now used
  (measured by the wasm size record).
- No BPC: a profile with a high black point maps the deepest shadows a little lighter than Little CMS
  with BPC would. Visible only in print output, which is the cutting-plotter story's.
- Golden fixtures: the reference profile (about 2.7 MB), an RGB profile and a truncated file (refused), and
  a file over 8 MiB generated in the test.
- Observed `moxcms` 0.8.1 behaviour: a v4 profile carrying lut16 Lab tables is read at full range, so its
  colours would be off by a fraction of a Lab unit. Real press profiles are v2 and are read at the legacy
  scale; we do not work around it. If a maker's v4 profile shows it, it is reported upstream.
- The round trip through the whole-percent CMYK fields is not covered by the tolerance of 3 (decision 6).
