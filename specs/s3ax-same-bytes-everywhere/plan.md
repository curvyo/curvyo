# Plan for same bytes on Windows, Linux, macOS and in the browser

Implementer, 2026-12-30. Spec `specification.md`, ADR `docs/adr/vtqk-libm-for-every-float-function.md`,
`adrs.md`. Branch `story/same-bytes-everywhere`. All steps are commits; the gate runs green after
each. Goldens are regenerated in the commit whose code moves them (criterion 13).

## Affected crates/modules

- Step 1: root `clippy.toml`, `Cargo.toml` (kurbo pin), one `#![allow(.., reason = "s3ax step n")]` in
  each crate root and test root that still has calls (see `adrs.md`, "Call inventory").
- Step 2: `curvyo-svg-core` (transforms, `svgtypes::Transform`), `curvyo-document-core` (`Affine`,
  units), `curvyo-editor-wasm` (frame and export path), `svg_export_golden.rs`.
- Step 3: `curvyo-text-core`, `-embroidery-core`, `-inkstitch-core`, `-stitchfonts-ctl`,
  `kurbo::flatten` call sites, `catalogue_e15.rs`.
- Step 4: `-geometry-core`, rest of `-document-core`, `-generators-core`, `-sketch-core`,
  `-ui-core`, `-cnc-core`, `-laser-core`, `-cutter-core`, rest of `-svg-core`; the macOS skips.
- Step 5: external repos `vectrace` and `machine-formats-core`, then tag and bump here.
- Step 6: `curvyo-image-core` (`tests/pixel_hashes.rs`, fixtures), `Cargo.toml` (moxcms features),
  `deny.toml`, `frontend/` (stored `Math.*` values into Rust, oxlint rule), wasm golden job.
- Step 7: `-render-core`, `-connector-core`, `-connector-io`, `-app`, rest of `-editor-wasm`, all
  tests, docs.

## Tasks

Step 1, the guard (this commit set)
- [x] 1.1 Root `clippy.toml`: every function of the ADR table for `f64` and `f32`, the kurbo entry
  points, `disallowed-types` for `kurbo::{Arc, SvgArc, Circle, CircleSegment, Ellipse}` and
  `svgtypes::Transform`; each entry's reason names the `libm` replacement (fulfils AC 5, 6)
- [x] 1.2 One crate-level allow with reason "s3ax step n" per crate root and test root with calls
  (fulfils AC 7)
- [x] 1.3 kurbo pinned `=0.13.1`, `Cargo.lock` unchanged (ADR decision 4)
- [x] 1.4 Call inventory per crate and step in `adrs.md`, from clippy itself (AC 7)
- [x] 1.5 List of TypeScript `Math.*` places whose result is stored, in `adrs.md` (Frage 4m46)
- [x] 1.6 Settle `to_radians`/`to_degrees` bits (50 million values, equal) and record in `adrs.md`

Step 2, SVG and frames
- [x] 2.1 (Result: the golden of `struct-use-03-t` did not move, so `libm` gives `31.75` there; unit tests of `transform.rs` pin the `libm` bits.) Test first: `libm` rotation of `struct-use-03-t` gives one value on all systems; show which
  value the frame centre has (AC 1, 13)
- [x] 2.2 svg-core reads `svgtypes::TransformListParser` tokens and builds the matrix with `libm`;
  `svgtypes::Transform` leaves svg-core (AC 1, 5)
- [x] 2.3 document-core `Affine` rotation and unit conversions on `libm` (AC 1, 10 to 12, 14)
- [x] 2.4 ui-core's SVG import/export of rotated shapes and editor-wasm's two frame modules on `libm` (the rotation code lives in ui-core, see `adrs.md`); remove `cfg_attr(windows, ignore)` from
  `svg_export_golden.rs`; regenerate goldens that move in the last digit, list each (AC 1, 4, 13)
- [x] 2.5 Nothing is recomputed on open (the conversion touches only the SVG reader and the writers); the project-file tests of document-core and editor-wasm pass unchanged (AC 10, 11). A dedicated old-file test is left for step 4's whole-file test (AC 8)

Step 3, stitches and text
- [x] 3.1 The flatten path is replaced by `curvyo_geometry_core::flatten_path` (a `libm` port of kurbo's algorithm) with a test against kurbo on 900 random paths (AC 2); whether `powf` there is the cause of the Windows hash is not shown without a Windows run
- [x] 3.2 Replace `kurbo::flatten` and trig in text-core, embroidery-core, inkstitch-core,
  stitchfonts-ctl with `libm` and `curvyo_geometry_core::flatten_path` (not `flatten_outline`, which would
  move every stitch golden); drop the four allows (AC 2, 5)
- [x] 3.4 The Windows `stitch_sha256` difference was the zip host byte (`Dos` on Windows): fixed with `.system(Unix)` in `stitch_folder_zip` and the four project-file writers of document-core, tests assert the byte (AC 2, 8)
- [x] 3.3 (no stitch golden moved) Remove `cfg_attr(windows, ignore)` from `catalogue_e15.rs`; regenerate `stitch_sha256`
  once, list the diff (AC 2, 13)

Step 4, geometry and the rest of the cores
- [x] 4.1 (the kurbo arclen, nearest and fit sites closed by the fork, task 4.5) geometry-core (316 calls): kernel functions on `libm`, `powi` to products (AC 4, 5)
- [x] 4.2 (the ui-core kurbo sites closed by the fork, task 4.5) (cutter, laser, svg, generators, sketch, cnc, document-core done; ui-core but its kurbo sites) rest of document-core and svg-core; generators-, sketch-, ui-, cnc-, laser-, cutter-core;
  one allow dropped per crate in its commit (AC 4, 7)
- [x] 4.3 Un-skip `sketch_fixtures` (two goldens) and the 20-gon of generators-core on macOS,
  remove the skip from `docs/technical-debt.md` (AC 3)
- [x] 4.5 (the fork replaces the port: amendment 3 of ADR vtqk, Frage jd7y A, 2026-12-31) kurbo and polycool on `libm`
  by the fork `curvyo/kurbo` (tag `curvyo-0.13.1-libm.2`), so `kurbo::stroke`, `fit_to_bezpath`, `flatten`, `arclen`,
  `nearest` and the rest need no port and no `#[expect]` (AC 4, 7, 8, 9):
  - [x] 4.5a spike: the ports equal the fork bit for bit on 10,000 seeded cases each (rotation, arclen, flatten, arcs,
    ellipse, circle, text-core `solve_cubic`), re-checked on 2026-12-31 before the ports went
  - [x] 4.5b `[patch.crates-io]` at the tag, `deny.toml` git source, the kurbo entries leave `clippy.toml`, every
    step-4 allow and the two text-core `#[expect]`s go, `safe_fit` calls `libm::sincos` as the fork's fit does, the bit
    golden `curvyo-geometry-core/tests/kurbo_bits_golden.rs` (16 entry points, 1,200 seeded cases each, native and wasm)
  - [x] 4.5c the ports go back to kurbo calls: sketch-core `EllipseArc`, `SvgArc`, `ellipse_path_elements`,
    `circle_path_elements`; geometry-core `arclen`, `arclen_tables`, `rotation` (`flatten_path` stays for its guards, bit-tested against the fork); text-core `rotation`,
    `rotation_about`, `cubic_roots`; the edges svg-core to geometry-core and geometry-core to sketch-core are gone.
    `svg-core/src/transform.rs` stays: `svgtypes::Transform` calls `to_radians().cos()/sin()/tan()` of `std` itself
  - [x] 4.5d the `dependency-edges` job also asserts `curvyo-svg-core=` and `curvyo-text-core=curvyo-svg-core`
- [x] 4.6 Archive entries (ADR decision 15): `curvyo-document-core/src/zip_entry.rs` is the one place an entry is
  started (Unix host, mode 0o644, `DateTime::DEFAULT`, level 6 for Deflated); the five production writers use it
  (text-core gets the edge to document-core); `clippy.toml` bans `ZipWriter`'s entry-starting methods;
  `deny.toml` bans `libz-sys` and `libz-ng-sys`; `zip` has the `deflate-flate2-zlib-rs` feature line (zopfli leaves
  `Cargo.lock`); golden `tests/zip_container_golden.rs`. No Linux byte moved (`zip_entry` tests compare with the
  options the writers had before, and `catalogue_e15` is unchanged) (AC 2, 8)
- [x] 4.5e Whole-file test over the 175 fixtures, member by member as the table of criterion 11 (`tests/old_file_whole.rs`; AC 10, 11)
- [x] 4.4 (built as tests/old_file_whole.rs for old files and one byte golden per kind of output, native and wasm, as criteria 8 and 9 now say; the single scripted hash list is not built, Proposal) Whole-file test: one scripted operation list builds project file, SVG, G-code and stitch
  file, hashes compared to one committed list; the same list in the wasm test runner (AC 8, 9)

Step 5, external crates
- [x] 5.1 Audit `vectrace` v0.1.2 (22 calls) and `machine-formats-core` v0.1.0 (12) with the same
  `clippy.toml`; fix in their repos, tag, bump here (AC 4)
- [x] 5.2 Check every writer prints `-0` as `0` (ADR decision 1)

Step 6, pixels and colours (detailed 2026-12-31; the order is the order of the commits)
- [x] 6.0 image-core's four test hits (`tests/acceptance_0135_tester.rs`: `exp` x3, `powf`) go to `libm::exp`
  and `libm::pow`; the crate's last `s3ax step 6` allow goes. The tests compare with tables that already
  use `libm`, so they must pass unchanged (AC 4, 7)
- [x] 6.1 `curvyo-image-core/tests/pixel_hashes.rs` and `tests/fixtures/pixels/` (generator script, 16 files, `hashes.txt`; four hashes each: decoded, Denoise colour output, the grey chain, the PNG; the same hashes natively and in Node, shown on this Linux machine): JPEG baseline, progressive, 4:2:0, 4:4:4, CMYK, EXIF-turned; PNG 8- and 16-bit, palette,
  interlaced, alpha; WebP lossy, lossless, alpha. Per fixture one SHA-256 of the decoded working pixels,
  of the output of one fixed adjustment chain (Levels, Curves, Sharpen, Contours, Resize) and of the
  re-encoded PNG, in one committed list; embedded with `include_bytes!` so the same file runs natively
  and in Node (`wasm-bindgen-test`, like `adjust_goldens.rs`); `CURVYO_UPDATE_GOLDEN=1` prints the list
  (AC 17)
- [x] 6.2 moxcms `default-features = false, features = ["lut"]` in the workspace `Cargo.toml` (the picker's
  tests decide the list); `deny.toml` `[bans]` `deny` entries with `wrappers` for `moxcms` and `rten`;
  `clippy.toml` gets image's `apply_color_space` and `convert_color_space` (the two
  `DynamicImage` methods), with a reason naming ADR vtqk decision 10; a test-side probe that the ban
  fires is shown in the commit message (AC 21)
- [x] 6.3 (CMYK golden, raster wasm run and member test done; `document.loro` is compared by content, bytes wait for Frage 3mp4, see 6.6) CMYK in wasm only: the CMYK picker's test for the converted bytes becomes a wasm golden
  (`colour_cmyk` committed SHA-256 of the bytes, run natively as "native is outside the promise":
  tolerance against the stored reference); a container member-by-member comparison test that leaves out
  `thumbnail.png` and `pages/<id>.png` (a second test over the same project saved twice with a
  picture, an adjustment and a derived PNG); a raster burn (dither, halftone, line screen) hash list,
  native and wasm (AC 18, 19, 20)
- [x] 6.6 `curvyo-document-core/src/plain_map.rs` (plain maps in key order) used by every codec that wrote a map from a `std` `HashMap`; `tests/fresh_save_stable.rs` (one project reaching 17 codecs and the three list documents, built twice in one process, equal `document.loro`; red before, green after, shown in the commit); the member test compares the content of `document.loro` (deep value, every `f64` by `to_bits`, native and wasm); `old_file_whole` unchanged and green (AC 8, 9, 19; ADR vtqk decision 16)
- [x] 6.4 (6.4a powersOfTen.ts and the squared distance; 6.4b the log curves on libm; 6.4c the `Math.*` ban and the `**` guard; `continueWorkpiece.ts` is a preview and opts out; see `adrs.md` step 6.4a/b/c notes) The stored TypeScript `Math.*` values into Rust, one by one as the list in `adrs.md` says
  (Frage 4m46 A): each is verified first (stored or not); stored ones become a core function with a
  `libm` body and a wasm export, the TypeScript calls it; oxlint `no-restricted-properties` for
  `Math.{sin,cos,tan,asin,acos,atan,atan2,exp,log,log10,log2,pow,hypot,sinh,cosh,tanh}` and `**`
  where the list says the value is stored; every UI text stays in `curvyo-ui-core` (AC 4, 5)
- [x] 6.7a (spike, see `adrs.md` "6.7a spike") Loro key order and the `lz4_flex` hash on a fork
- [x] 6.7b the fork in the workspace (`[patch.crates-io]` x7, `deny.toml`), `tests/loro_bytes_golden.rs` (84 outputs, native and wasm), `document.loro` in `container_members_golden`, the four moved sync goldens regenerated with the old ones kept as a decode check, CLAUDE.md §6, technical debt (AC 8, 9, 19; see `adrs.md` "6.7b")
- [x] 6.5 Nightly: wasm golden jobs on the Windows and macOS legs (`boolean-wasm-golden` in `ci.yml` gets the three-OS matrix on `schedule`/`workflow_dispatch` and the `pixel_hashes` line; not run on Windows or macOS here) (AC 17)
- Not in step 6: kurbo call sites, the geometry-core and ui-core step-4 allows, the svg-core,
  geometry-core and sketch-core edges (task 4.5, the kurbo fork)

Step 7, close
- [x] 7.1 render-core, connector-core and -io, app, rest of editor-wasm, all tests on `libm`; the
  last allow goes (AC 6, 7)
- [x] 7.2 Budgets `ac71_twenty_thousand_paths_export_in_a_second_and_a_half` and
  `budget_10000_objects` still pass; a failure is reported (AC 15)
- [x] 7.3 Docs: `docs/technical-debt.md`, `docs/guides/test-suite.md` rule, `CLAUDE.md` section 5 line
  (AC 16)

## Validation

- Step 1: clippy with the guard and every allow is green; a temporary forbidden call in a crate
  without an allow fails with the message naming `libm` (done, see PR notes); a temporary kurbo and
  `svgtypes` probe fails likewise. No source behaviour changes, so no nextest run in step 1.
- Steps 2 to 4: golden diffs read by the reviewer (last digit only), nightly on Windows and macOS.
- A step's gate is the full gate of `CLAUDE.md` section 7 once before the lead pushes, plus the
  nightly profile (`--profile nightly --no-fail-fast`) for every crate the step touched: the
  default profile skips the 10 s tests, and step 4 passed it while one nightly test failed.
- To list what remains: `grep -rn "s3ax step" curvyo-*/` is the allow-list; clippy without the
  allows (`-W clippy::disallowed_methods`) gives the call count per crate.
