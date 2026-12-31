# ADR vtqk: The same bytes on every system: `libm` for every float function, a fixed pixel path and fixed archive entries, kept there by clippy

**Status:** Accepted, decisions 1 to 16 (architect, 2026-12-30; amended after the reviews of steps 1 to 7, see the end; amendment (3) moves kurbo onto `libm` by a fork (Frage jd7y A, 2026-12-31): `curvyo/kurbo`, now at tag `curvyo-0.13.1-libm.2`; amendment (4) refines decision 7 for TypeScript and adds decision 16, Loro's map order, decided by Frage 3mp4 A (2026-12-31) and built as amendment (5) states: `curvyo/loro` at tag `curvyo-1.21.3-order.1`, with an `lz4_flex` copy inside; amendment (5) records steps 4.5, 5, 6.7 and 7 as built and narrows decision 15 (a)'s test allow). The scope is the customer's:
- Frage jaa6 WIN-BYTES, answered A on 2026-12-30: files byte-identical on Windows, Linux and
  macOS, with geometry computed by `libm`.
- Frage b4qe PIXEL-BYTES, answered C: pixels and colours are in scope.
- Fragen 7ngj A, 01zw A, a8yv A, 4m46 A, c7dp A, 54ng B (thumbnails, decision 14) and ckrz A (wasm
  is the reference, decision 13).

Scope: every source of bytes that differ between systems for the same input in a stored or
exported file. Float functions (decisions 1 to 9) and the pixel path (10 to 14) are covered, and
so, since step 3, are zip archive entries (decision 15). Not `needs-customer` by itself: there is no platform, document model, format,
persistence or licence change. Spec `specs/s3ax-same-bytes-everywhere`. Amends ADR 0029 §5, 0064
§2 and 0068 §4 by note: their "use `libm`" rule becomes workspace-wide. Amends ADR 0075 decision
8 and ADR p9z7 by note (decision 13).

## Context

**What failed.** The Windows nightly writes `31.750000000000007` for `31.75` in
`curvyo-editor-wasm/tests/svg_export_golden.rs` (`struct-use-03-t`, after `rotate(45 ...)`) and
another `stitch_sha256` in `curvyo-stitchfonts-ctl/tests/catalogue_e15.rs`; both are
`#[cfg_attr(windows, ignore)]` since PR #787. The SVG case goes through
`svgtypes::Transform::from_str`, which computes the rotation with `cos`/`sin` through kurbo's
`FloatFuncs`, and those call `std` when kurbo's `std` feature is on (it is).

**What the Rust docs promise** (doc.rust-lang.org, `f64` and `f32`, read 2026-12-30, toolchain
1.100.1):

| Exact on every target | Unspecified ("non-deterministic ... varies by platform, Rust version, and can even differ within the same execution") |
|---|---|
| `+ - * /` (roundTiesToEven, IEEE 754-2008), `sqrt`, `mul_add` ("guaranteed to be the rounded infinite-precision result"), `div_euclid`, `rem_euclid`, `abs`, `floor`, `ceil`, `round`, `round_ties_even`, `trunc`, `fract` ("always returns the precise result") | `sin`, `cos`, `tan`, `sin_cos`, `asin`, `acos`, `atan`, `atan2`, `sinh`/`cosh`/`tanh` and inverses, `exp`, `exp2`, `exp_m1`, `ln`, `ln_1p`, `log`, `log2`, `log10`, `powf`, **`powi`**, `cbrt`, **`hypot`**, **`to_degrees`**, **`to_radians`** |

`min`, `max` and `clamp` are exact except that, for equal zeros, "either `0.0` or `-0.0` is
returned non-deterministically". NaN bit patterns are not portable (`f32` page, "NaN bit
patterns"). `recip` has no precision note.

**What `libm` 0.2.16 is** (its source in the registry): the C maths library in pure Rust,
MIT. Architecture code exists only for `sqrt`, `fma`, `floor`, `ceil`, `rint`, `trunc`, `fabs`,
which are correctly rounded anyway, and only with the `arch` feature, which the workspace pin turns
off (`default-features = false`). Everything else is the same Rust source on every target, and
Rust neither contracts `a * b + c` into an FMA nor reorders float operations, so the same inputs
give the same bits on x86-64, aarch64 and wasm32. `libm` does not state this as a guarantee; the
nightly goldens on three systems and the wasm golden jobs are the proof. By contrast `std` calls
the MSVC CRT, glibc or Apple's libm natively and compiler-builtins' own copy on
`wasm32-unknown-unknown`, and LLVM may fold a call with constant arguments with the build host's
library (known LLVM behaviour, not in the Rust docs).

**Measured call sites** (2026-12-30, regex over `src/` without `#[cfg(test)]` module tails;
"plat" = unspecified functions of the table without the degree pair, "kurbo" = kurbo entry points
of decision 4; approximate: an own method named `sin` counts too):

| crate | plat | deg | powi | kurbo | libm today |
|---|---|---|---|---|---|
| geometry-core | 211 | 28 | 25 | 52 | 17 |
| ui-core | 183 | 63 | 12 | 25 | 0 |
| editor-wasm | 177 | 81 | 4 | 16 | 0 |
| document-core | 60 | 17 | 1 | 0 | 0 |
| render-core | 51 | 3 | 0 | 0 | 0 |
| sketch-core | 49 | 0 | 5 | 0 | 0 |
| connector-core | 35 | 2 | 6 | 0 | 0 |
| inkstitch-core | 34 | 3 | 0 | 21 | 0 |
| cnc-core | 33 | 3 | 3 | 3 | 28 |
| svg-core | 7 | 2 | 0 | 8 (+7 `svgtypes::Transform`) | 0 |
| laser-core, cutter-core, embroidery-core, text-core, generators-core | 6, 6, 5, 4, 3 | 2, 1, 2, 6, 17 | 2, 0, 0, 0, 0 | 3, 0, 1, 10, 1 | 3, 0, 0, 0, 169 |
| connector-io, stitchfonts-ctl, app | 3, 1, 0 | 0 | 0 | 0, 1, 2 | 0 |
| **total** | **868** | **230** | **58** | **143** | 227 |

Tests (`tests/` and in-source test modules) hold about 2,800 more, 1,239 of them in editor-wasm.

**External crates.** kurbo 0.13.1 routes its float calls to `std` whenever its `std` feature is on;
the workspace, vectrace and write-fonts (default features) all turn it on. Its public functions
that reach an unspecified function: `Affine::rotate`/`rotate_about`/`svd`, `Vec2::angle`/`atan2`/
`from_angle`, `flatten` and `BezPath::flatten` (cubics through `CubicBez::to_quads`, `powf`),
`Arc`, `SvgArc`, `Circle`, `CircleSegment`, `Ellipse`, `BezPath::from_svg`, arc length,
`nearest` (cubic and quartic solvers), curvature, `detect_cusp`, offset, stroke, `fit_to_bezpath`,
`simplify_bezpath`, moments. `Vec2::hypot`/`length` and `Point::distance` use `sqrt` only and are
exact (which corrects the 0166 B12 note in `docs/technical-debt.md`). vectrace v0.1.2 has 22 such
calls in `src/` (12 plat, 3 deg, 7 `powi`), machine-formats-core v0.1.0 12 (11 plat, 1 `powi`).

**The pixel path** (sources in the registry, read 2026-12-30; versions as locked):

| Step | Crate | What the source does | Same bytes everywhere? |
|---|---|---|---|
| PNG decode | png 0.18.1, fdeflate 0.3.7, miniz_oxide | Integer only. Gamma and ICC are not applied unless asked | Yes |
| JPEG decode | zune-jpeg 0.5.15 via image 0.25.10 | Integer IDCT, upsampling and YCbCr/CMYK conversion. AVX2 and NEON paths are chosen at run time; their source says they produce "bit identical results with scalar code". image turns on the SIMD features (default features), and `DecoderOptions` has no public switch: `set_use_unsafe(false)` alone leaves `use_avx2()` true (`zune_use_avx2 \| zune_use_unsafe`) | Yes by the author's claim; wasm runs scalar |
| WebP decode | image-webp 0.2.4 | Integer, no `target_feature` code | Yes |
| Colour space on decode | image `apply_color_space`/`convert_color_space` (moxcms 0.8.1) | Never called by us today | Must stay unused |
| PNG encode, zip deflate | image `PngEncoder` (Fast: fdeflate), png (High: flate2), zip; flate2 1.1.11 on zlib-rs 0.6.8 | Integer. zlib-rs dispatches at run time only `compare256`, `slide_hash` and the checksums, each a function with one exact result; `hash_calc` is not dispatched | Yes |
| Our pixel code | image-core adjustments (ADR 0073), laser raster (0068), stitch preview | Integer and `libm` tables | Yes, under decision 1 |
| CMYK picker | moxcms 0.9.3, pxfm 0.2.1 (BSD-3-Clause OR Apache-2.0) | Default features add run-time AVX2+FMA and SSE4.1 transforms. `mlaf` is `mul_add` when built for aarch64 with NEON (always) or for x86 with `target_feature = "fma"`, and `a * b + c` otherwise; pxfm has about 400 such `cfg`s | **No** natively (aarch64 differs from x86); yes in wasm (no FMA, no SIMD path) |
| AI results (ADR 0075, 0077), OCR (vectrace) | rten 0.28.0 | rten-simd picks AVX-512, AVX2, NEON or wasm simd128 at run time: other widths, other FMA use, so other summation order. No feature or switch. rayon natively | **No** natively; yes in wasm (simd128 without relaxed-simd, `.cargo/config.toml`, has no fused operations) |
| Thumbnails | `thumbnail.png`, `pages/<id>.png` (ADR 0084), the cloud thumbnail blob | Drawn by the GPU renderer (wgpu) and encoded by the browser's `canvas.toBlob` (`frontend/src/lib/pageThumbnail.ts`, `pagePictures.ts`) | **No**: GPU rasterisation and browser encoders differ |

In the product, the CMYK picker, AI inference and OCR already run only in the editor's wasm
(browser and desktop webview, ADR 0078 workers). curvyo-app calls none of them natively.

### Options considered

Boundary:
- **Per call, "stored or exported" only.** Rejected: a value computed for the screen becomes
  stored when a drag commits; no tool can tell the two apart, so the rule would rest on review alone.
- **A list of crates** (cores in; render-core, -io and -app out). Rejected: it saves little
  (render-core's 51 calls run in wasm, where `std` already uses a software libm), and a function
  moved between crates leaves the boundary silently.
- **The whole workspace, every target.** Chosen.

Mechanism:
- **Direct `libm::` calls.** Chosen: libm's API already is the right one, 6 crates use it
  already, and a reader sees which library runs.
- **A maths module in geometry-core with wrappers.** Rejected: indirection without behaviour, and
  codes-, image- and connector-core have no edge to geometry-core.
- **A new crate `curvyo-math-core`.** Rejected: a crate that only re-exports `libm`.
- **An extension trait (`x.det_sin()`).** Rejected: §5, one implementation, and method syntax hides
  which library runs.
- **Round exported numbers instead.** Rejected: hides most last-digit noise, but a value near a
  rounding boundary still differs, and the exported values change. Not what the customer chose.
- **kurbo's `libm` feature.** Rejected: it only works when no crate in the build enables kurbo
  `std`. write-fonts does, by default features, so a workspace test build would silently run
  `std` maths while the wasm build ran `libm`.
- **Wait for `core_float_math`** (rust-lang/rust#137578). Rejected: unstable on 1.100.

Guard:
- **Root `clippy.toml`, `disallowed-methods` and `disallowed-types`.** Chosen: the paths are
  resolved by type, so method syntax, re-exports and kurbo's trait methods are caught. Primitive
  paths work: clippy's own UI test configures `"f32::clamp"`. The lint is in `clippy::style`, and
  the workspace already denies `clippy::all`, so the gate fails with the path, the reason and the
  replacement.
- **A regex guard test over the sources.** Rejected as the guard: misses aliases and kurbo calls,
  and flags our own `sin` methods.
- **A `clippy.toml` per crate.** Rejected: clippy reads one file without merging, so the list
  would be copied once per crate.

Pixel path:
- **Force zune-jpeg's scalar path.** Not possible: image constructs the decoder with SIMD flags
  on. Decoding with zune-jpeg directly would bypass image's JPEG glue for an integer path that is
  claimed identical anyway. Rejected; the hash goldens of decision 12 test the claim on all three
  paths.
- **moxcms and rten made identical natively** (forks with FMA and ISA dispatch off, or our own ICC
  code). Lost to "computed in wasm only" (decision 13): the product already does that, and forks
  are code we would maintain. This is Frage ckrz.
- **A CPU renderer for thumbnails.** That is a second renderer that must keep up with every paint
  feature. Against it, the identity promise could leave out the thumbnail members. This is Frage
  54ng.

## Decision

1. **Forbidden** in every workspace member and every target (lib, bin, tests, benches, examples),
   for `f64` and `f32`: the right-hand column of the table above. **Allowed:** the left-hand
   column, plus `min`/`max`/`clamp`. Every writer that prints a number prints `-0` as `0` (ADR
   0064 §2 already does this for GRBL; step 5 checks the others).
2. **Replacements:** `x.sin()` becomes `libm::sin(x)` (`f32`: `libm::sinf`), and so on, with
   `sin_cos` as `libm::sincos`. `powi(2)` becomes `x * x`, `powi(3)` becomes `x * x * x`, and any
   other `powi(n)` becomes `libm::pow(x, f64::from(n))`. `to_radians()` becomes `x * (PI / 180.0)`
   and `to_degrees()` becomes `x * (180.0 / PI)`. Step 1 checks once that this matches `std` 1.100's
   bits on Linux. `hypot` becomes `libm::hypot`, and a vector length stays `Vec2::hypot` (`sqrt`). A
   unit newtype that wraps an angle (`document-core::Angle`, ADR 0002 §3) may get libm-backed
   methods; there is no new module, trait or crate.
3. **No exceptions are planned.** The only escape is `#[expect(clippy::disallowed_methods, reason =
   "vtqk: <why the value never leaves the program>")]` on one item, reviewed by the architect and
   listed in `specs/s3ax-same-bytes-everywhere/adrs.md`.
4. **kurbo and svgtypes.** The kurbo entry points of the Context are in `disallowed-methods`, and
   `kurbo::{Arc, SvgArc, Circle, CircleSegment, Ellipse}` and `svgtypes::Transform` are in
   `disallowed-types`. The authoritative list is `clippy.toml`, built in step 1 from kurbo 0.13.1's
   source, with no `allow-invalid`. Replacements:
   - rotations: `kurbo::Affine::new` from `libm::sin`/`cos`, or document-core's `Affine`;
   - angles: `libm::atan2(v.y, v.x)`;
   - flattening: `curvyo_geometry_core::flatten::flatten_outline`, which exists for this reason;
   - arcs: document-core `ellipse_arc`;
   - SVG transforms: svg-core reads `svgtypes::TransformListParser` tokens and builds the matrix with
     `libm`;
   - nearest, arc length, offset, stroke, fit, simplify: a kernel function where one exists,
     otherwise decision 3.

   kurbo is pinned exactly (`=0.13.1`, **Proposal**), so a bump is a reviewed PR that rebuilds the
   list from the new source.
5. **Edges.** Each crate that calls `libm` gets `libm = { workspace = true }` (normal or dev). No
   new package enters `Cargo.lock`, and `deny.toml` is unchanged.
6. **Transition.** Step 1 adds the full list at once. Every crate not yet clean carries
   `#![allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "s3ax step <n>: not yet
   on libm")]` in each crate root (lib.rs/main.rs and each integration-test root). That grep is the
   allow-list, with one row per crate in the spec's `adrs.md`. A crate loses its line in the commit
   that makes it clean, and after step 5 no line is left.
7. **External repos and the frontend** (Fragen a8yv A, 4m46 A). In this story, vectrace and
   machine-formats-core get the same `clippy.toml` and their fixes in their own repos, then a tag,
   then the bump here (CLAUDE.md §6). Step 1 lists every TypeScript `Math.*` whose result is stored.
   Such values move into Rust, and oxlint `no-restricted-properties` on `Math.*` in `frontend/src`
   keeps new ones out. Drawing-only code may opt out per line, with a reason. Known gaps, recorded
   in `docs/technical-debt.md`:
   - kurbo internals behind entry points left allowed by decision 3;
   - lyon (render-core tessellation, screen only);
   - harfrust/skrifa (not audited).

   i_overlay computes on integers, and i_float uses `libm`.
8. **Files and sync** (Fragen 01zw A, 7ngj A, c7dp A). No content, feature or `format_version`
   change (ADR dqvc). Stored numbers and stored pixels are never recomputed on open. Quarter turns
   get no exact path. An old and a new build sync as before: each peer's operations carry the values
   that peer computed. A value derived on read (pattern fill, generated object,
   text outline) may differ in the last digit between an old and a new build until both are
   updated. That is accepted: it differs between systems today. There is no "maths generation"
   marker (§5, speculative).
9. **Order.** Each step is commits on `story/same-bytes-everywhere` with the gate green.
   1. The guard, the allows, the kurbo pin, the inventory, and the TypeScript `Math.*` list.
   2. svg-core transforms, document-core `Affine` and units, and editor-wasm's frame and export
      path; `svg_export_golden` runs on Windows.
   3. text-core, embroidery-core, inkstitch-core, stitchfonts-ctl and `kurbo::flatten`;
      `catalogue_e15` runs on Windows.
   4. geometry-core, the rest of document-core, generators-, sketch-, ui-, cnc-, laser- and
      cutter-core, and the rest of svg-core; the macOS skips go.
   5. The vectrace and machine-formats fixes, in their repos and tagged, then bumped here.
   6. The pixel path (decisions 10 to 13): the pixel hash goldens, the moxcms features, the
      `cargo deny` wrappers, and the stored values that TypeScript computes moved into Rust.
   7. render-core, connector-core and -io, app, the rest of editor-wasm and all tests. The last
      allow goes; then budgets and docs.

   A golden is regenerated in the commit whose code moves it, and the PR lists it (Frage 7ngj A).
   A golden that moves by more than the last digits is a bug.
10. **Decoders and encoders stay as they are.** These are png, zune-jpeg and image-webp through
    image, and PNG and zip deflate through fdeflate, flate2 and zlib-rs. Their native SIMD paths
    are integer, and decision 12 proves them on x86 AVX2 (Linux, Windows), aarch64 NEON (macOS) and
    wasm. image's colour-space functions (`DynamicImage::apply_color_space`, `convert_color_space`,
    the image-side moxcms 0.8.1) go into `disallowed-methods`. image and moxcms stay pinned
    exactly, so a bump is a reviewed PR that reruns decision 12. No speed change.
11. **moxcms without its run-time SIMD.** It becomes `default-features = false` with only the
    features the picker needs (at least `lut`; the picker's tests decide), so x86 native has no AVX2+FMA or SSE4.1 path. Picker cost is a few
    colours per edit. This leaves aarch64's compile-time FMA (`mlaf`, pxfm), which decision 13
    handles.
12. **The proof.** A pixel hash golden (`curvyo-image-core/tests/pixel_hashes.rs`, fixtures in
    `tests/fixtures/pixels/`) runs over JPEG (baseline, progressive, 4:2:0, 4:4:4, CMYK, EXIF
    turned), PNG (8- and 16-bit, palette, interlaced, alpha) and WebP (lossy, lossless, alpha). It
    stores one SHA-256 each of the decoded working pixels, of the image-core adjustment chain's
    output, and of the re-encoded PNG. It runs natively on the nightly's three legs and in wasm
    (`wasm-bindgen-test-runner` in Node, as `boolean-wasm-golden`). The nightly also runs the wasm
    golden jobs on its Windows and macOS legs. The spec's byte-identity test of whole files (its
    criterion 8) gains a picture, an adjustment and a raster burn.
13. **Steps that are identical only in wasm** (Frage ckrz A, customer, 2026-12-30).
    - CMYK conversion, AI inference (imageai-core) and OCR (vectrace) compute stored results only in
      the wasm build, as they do today. Their goldens run in wasm on all three systems. Native
      builds of these steps are outside the promise, and their native tests compare with a
      tolerance or to a native-only reference.
    - `cargo deny` `[bans]` gets `deny` entries with `wrappers` for `moxcms` (ui-core, image) and
      `rten` (imageai-core, vectrace), so no other crate takes them up.
    - This amends ADR 0075 decision 8 ("not promised identical across targets"): identical across
      systems in wasm.
14. **Thumbnails outside the promise** (Frage 54ng B, customer, 2026-12-30). The promise covers
    every container member except `thumbnail.png` and `pages/<id>.png`, and covers the cloud
    thumbnail blob only by its hash register. Tests compare containers member by member and leave
    those members out. No CPU renderer.
15. **Archive entries** (step 3 found it: `catalogue_e15`'s Windows hash came from `zip`, not
    maths). zip 9.10.1, with no `system` set, writes the build's host into "version made by" and
    DOS attributes on Windows. So `.curvyo` itself was never byte-identical on Windows. Commit
    46326448c sets `System::Unix` in the five production writers. To keep it so:
    - (a) **Guard.** `clippy.toml` `disallowed-methods` gets `zip::ZipWriter`'s entry-starting
      methods: `start_file`, `start_file_with_options`, `start_file_from_path`, `add_directory`,
      `add_directory_from_path`, `raw_copy_file_touch` (the list from zip's source, no
      `allow-invalid`).
      - Banning the options instead (`FileOptions::default`) would miss `FileOptions::DEFAULT`, an
        associated constant clippy cannot ban, and `Default::default()`, which names no type.
      - The only allowed caller is the helper of (b), behind an `#[expect]`. Test modules that build
        test inputs carry `#![allow(clippy::disallowed_methods, reason = "vtqk: test input")]`.
      - `raw_copy_file` and `raw_copy_file_rename` stay allowed: they copy a member's bytes
        unchanged (`storage-io/workspace_share_files.rs`), and an old file's member stays as it is
        (Frage 01zw A).
    - (b) **One helper**, `curvyo-document-core/src/zip_entry.rs` ("the entry options every
      archive Curvyo writes uses", **Proposal**). Its functions start an entry on a `ZipWriter`
      with these fixed settings:
      - the method;
      - `System::Unix`;
      - `unix_permissions(0o644)`;
      - `last_modified_time(DateTime::DEFAULT)`;
      - for Deflated, `compression_level(Some(6))` explicitly.

      text-core gains a normal edge to document-core. Every crate that depends on text-core
      (app, editor-wasm, storage-io, embroidery-core, stitchfonts-ctl, ui-core) already depends on
      document-core, so no build gains a crate. Rejected:
      - a `curvyo-zip-core` crate (a crate and an ADR for twenty lines, §5);
      - svg-core (wrong responsibility);
      - two copies (the byte rule would drift).
    - (c) **Compression backend.** zip's `deflate` feature is `deflate-zopfli` +
      `deflate-flate2-zlib-rs` (zip 9.10.1's own `Cargo.toml`). So any build with our `zip` line
      compresses with flate2 on zlib-rs, not miniz_oxide. The implementer's note 3 worry does not
      hold.
      - Two things could still change the bytes. flate2 prefers a C zlib (`any_c_zlib`, in
        `ffi/mod.rs`'s `cfg` order) over zlib-rs if any crate enables one, so `deny.toml` `[bans]`
        denies `libz-sys` and `libz-ng-sys`. And a zlib-rs or flate2 bump may change the output.
      - The workspace `zip` line becomes `features = ["deflate-flate2-zlib-rs"]` (**Proposal**):
        the backend is named, and zopfli, which only levels above 9 use, leaves the build.
      - A golden of a container with a Deflated member (its SHA-256 and the `stitch_sha256` of
        one catalogue font) runs natively on the three legs and in wasm. A bump that moves it is
        listed as 7ngj says.
    - (d) **Timestamps.** The helper sets `DateTime::DEFAULT` explicitly, so zip's `time`,
      `chrono` and `jiff` features no longer matter to any writer that passes the guard of (a). No
      feature ban is needed; a `cargo deny` feature ban would be a second check of the same thing.
    - (e) **Steps.**
      - Step 3, before its PR: (a) and (b), because the PR's Windows claim rests on 46326448c and
        the guard keeps it.
      - Step 4, with the whole-file test 4.4: (c)'s `deny.toml` lines, the `zip` feature line and
        the compressed-container golden.

## Consequences

- **Goldens.** Linux values move wherever glibc and libm round differently. Both are within an ulp,
  so this should be rare, but the count is unknown until step 2 runs. A golden can move in more
  than one step, because a crate converted later feeds an earlier one's output.
- **Speed.** The editor runs in wasm, where `std` maths already is a software libm, so no change
  is expected there. Native paths (tests, the app's native calls, the connector) may cost more per
  call than glibc; this is not measured here (no build). Spec criterion 15's budgets are
  `curvyo-editor-wasm/tests/svg_export_budget.rs`
  `ac71_twenty_thousand_paths_export_in_a_second_and_a_half` (1.5 s) and
  `acceptance_0019_budgets_tester.rs` `budget_10000_objects` (its Rotate gesture). Any budget that
  fails in a step is reported in the PR, never loosened in silence.
- **wasm size.** libm's functions replace compiler-builtins' copies once the last `std` call goes;
  `wasm-size.yml` reports the change.
- **Churn.** 1,215 production and 2,883 test call sites as clippy counts them (step 1), mostly mechanical.
- **Pixels.** Nothing gets slower in decoding, encoding or AI. The proof rests on zune-jpeg's
  "bit identical" claim and zlib-rs's pure dispatched functions, so it is an empirical proof on
  three CPU families, not a guarantee. A CPU without AVX2 (old x86) runs the scalar JPEG path,
  which wasm already covers.
- **Archives.** One helper and one guard for every zip entry. A zip, flate2 or zlib-rs bump is
  a reviewed PR that reruns the compressed-container golden.
- **Not solved.** The gaps of decision 7; native moxcms and rten (decision 13); GPU thumbnails
  (decision 14);
  NaN payloads; and quarter turns, which stay inexact (Frage c7dp A).
- **Enables.** One set of goldens for Linux, macOS, Windows and wasm, and no per-system `ignore`.

## Amendment 2026-12-30: architect review of step 1 (commits 20e954937, 38768eda4)

Verdict: **accepted with the four fixes in 4 below**, to land as a `chore(workspace)` commit
before step 2 starts.

1. **Deviations that stand.**
   - image-core's four test hits keep an `s3ax step 6` allow.
   - `ParamCurveMoments::moments` joins the kurbo list; moments.rs calls `powi`.
   - `BezPath::flatten` does not exist in kurbo 0.13.1, so the Context's wording means the free
     `kurbo::flatten` only.
   - The clippy-measured inventory replaces this ADR's regex counts: 1,215 production and 2,883
     test hits (Consequences, "Churn").
   - `to_radians`/`to_degrees` match decision 2's multiplications bit for bit (50 million inputs,
     x86-64 Linux). The nightly goldens cover the other systems.
2. **One crate-level allow per crate stands**, also for svg-core, document-core and editor-wasm,
   whose conversion spans two steps. Decision 6's "after step 5" reads "after step 7".
3. **Guard for a crate whose allow outlives its step** (steps 2 and 3 and every later partial
   conversion):
   - Each module converted in that step gets `#![deny(clippy::disallowed_methods,
     clippy::disallowed_types)]` as its first inner attribute. A lint level on a module overrides
     the crate-level `allow`, so a new platform call in a converted module fails the gate.
   - `grep -rn 'deny(clippy::disallowed_methods' <crate>/src` lists the converted modules. The
     step's commit names them in `adrs.md`.
   - The deny lines go in the commit that drops the crate's allow, since the workspace's
     `clippy::all = deny` makes them redundant then.
   - Step 3's four crates become clean whole, so their allows simply go.
   - The module deny guards the module's own calls only. Functions it calls in a crate not yet
     converted are proved by the step's goldens (`svg_export_golden`, `catalogue_e15` on Windows),
     not by the lint.
4. **Fixes to `clippy.toml` (must change).**
   - Wrong replacement names in the reasons (criterion 5 shows them to the developer):
     - `f64::powf` should say `libm::pow`, not `powf` (the `f32` function);
     - `f32::powf` should say `libm::powf`, not the non-existent `powff`;
     - the `f32` forms are `libm::asinhf`, `acoshf`, `atanhf`, `expm1f`, `logf`, `log1pf`, and
       `logf(x) / logf(base)` for `log`;
     - the `f32::powi` hint `f32::from(n)` does not compile for `i32`; write
       "x * x, x * x * x, or libm::powf with the exponent as an f32 literal".
   - `kurbo::CubicBez::detect_cusp` is in the file, although the plan note says it is not. It is
     private in 0.13.1; remove it.
   - Missing: `kurbo::RoundedRect` in `disallowed-types`, because its `path_elements` builds a
     `kurbo::Arc` (`sin_cos`, `tan`, `powf`). No call site today.
   - Also missing: `kurbo::Rect::to_ellipse`, `kurbo::Rect::to_rounded_rect`,
     `kurbo::Size::to_rounded_rect` and `kurbo::Triangle::inscribed_circle` in `disallowed-methods`.
     `disallowed-types` fires only where the type's path is written, so a method that returns a
     banned type needs its own entry.


## Amendment 2026-12-30 (2): architect review of steps 2 and 3 (commits 41c28c05c, 10c372473)

Verdict: **step 2 accepted. Step 3 accepted with three changes**, listed in 1 and 2 below.

1. **Expects left in text-core** (decision 3 allows an `#[expect]` only for a value that never
   leaves the program).
   - **`kurbo::stroke`** (`curvyo-text-core/src/stitch_font/shapes.rs:117-126`): not acceptable as
     it stands. Its result is a stitch-font glyph's drawn shape, which reaches layout, export and
     convert-to-path, and possibly the catalogue.
     - Fix: in step 4, port kurbo 0.13.1's stroker with what it needs (`stroke.rs`, the cubic
       offset of `offset.rs`, the fitter of `fit.rs`, the `common` solvers, and arc length and
       inverse arc length) into geometry-core on `libm`. Do it as `flatten_path` was done: kurbo's
       algorithm and operation order, kurbo's MIT/Apache attribution, modules under 500 lines.
     - geometry-core's own `cubic_fit/safe_fit.rs` calls `fit_to_bezpath` too, so the same port
       serves it.
     - Not the kernel's `stroke_outline`: that is another algorithm and would move every
       stitch-font outline.
     - If the Windows nightly of `catalogue_e15` is red, this port moves into step 3, before the
       PR.
   - **`kurbo::fit_to_bezpath`** (`curvyo-text-core/src/taper.rs:191-201`): not acceptable as a
     permanent gap, because tapered text outlines are stored. Fixed by the same step 4 port; until
     then it is a listed gap.
   - **`Shape::perimeter` as a sort key** (`curvyo-text-core/src/stitch_font/shapes.rs:57-63`):
     not acceptable. Must change in step 3, before the PR.
     - The reason given is wrong. The two rails of a satin are often mirror images (symmetric
       letters), so equal lengths are the normal case, not a rare tie.
     - A last-digit difference then flips the order, swaps `first` and `second`, and changes the
       area's start and winding, so the bytes change.
     - kurbo's cubic arc length chooses its quadrature with `powi`, which already differs between
       builds, as the implementer showed for `D.powi(4)`.
     - Fix: a key computed with `+ - * /`, `sqrt` and `libm` only (for example the polyline
       length of `flatten_path` at the outline tolerance). Bit-equal keys then keep input order
       through the stable sort. A golden that moves by a rail swap is listed in the PR.
2. **`curvyo_geometry_core::flatten_path`**: accepted in place of `flatten_outline`, which would
   add about 6 % more points and move every stitch golden.
   - Choosing `(D * D) * (D * D)`, the unoptimised value, is accepted. It records that
     `kurbo::flatten` gave different points in the debug builds the goldens come from and in the
     release builds the product runs.
   - Against CLAUDE.md §5 these points hold: the module doc is one sentence without "and"; the
     file has 293 lines; there is no `unwrap`; casts carry their reason; `MAX_QUADS` bounds
     hostile input.
   - Change (§5 function size): `flatten_path` (`curvyo-geometry-core/src/flatten_path.rs:112-190`,
     78 lines) gets its `CurveTo` arm split into a function such as `flatten_cubic`.
   - Change (doc): the `tolerance` doc says it is in the path's own unit (em in text-core) and must
     be finite and above zero. A zero or NaN tolerance today yields up to `MAX_QUADS` points per
     curve.
   - Change: `clippy.toml` lines 73 and 76 name `curvyo_geometry_core::flatten::flatten_outline`,
     a private path. They become `curvyo_geometry_core::flatten_path` (kurbo's point set) or
     `curvyo_geometry_core::flatten_outline` (the kernel's).
   - Decision 4's "flattening" replacement reads the same way: `flatten_path` where kurbo's points
     must be kept, `flatten_outline` for kernel outlines.
3. **Where step 2's boundary runs** (reading of decision 9):
   - svg-core `transform.rs` (new), and the transform reading in `reader.rs`, `uses.rs`,
     `clip_path.rs`, `gradient.rs` and `text.rs`;
   - document-core `affine.rs` and `units.rs`;
   - ui-core `svg_import_shapes.rs`, `svg_export_shapes.rs`, `svg_export_sketch.rs`,
     `svg_import_shadow.rs` and `svg_export_text.rs`, because the `atan2` and `to_degrees` behind
     a written `rotate(...)` live there;
   - editor-wasm `session/manufacturing/frame.rs` and `session/cnc/panel_frame.rs`.

   editor-wasm `session/svg_export.rs` and `frame.rs` have no platform call. The rest of ui-core's
   SVG modules stays in step 4. The four exported fixtures that moved differ in the last digits
   only (Frage 7ngj A).
4. **`curvyo-svg-core/src/transform.rs`**: accepted.
   - Grammar: the SVG 1.1 transform list, through svgtypes' own token parser: `matrix`;
     `translate` and `scale` with one or two numbers; `rotate` with one or three numbers (svgtypes
     expands the centre into translate, rotate, translate); `skewX`; `skewY`; comma and space
     separators. CSS and SVG 2 forms (`rotate(45deg)`, `translateX`, lengths with units) are not
     read, as before.
   - Multiply order: left to right, `ts = ts × next`, with svgtypes' formula and operation order,
     so lists without angles keep their bits.
   - Errors: the first bad token gives `None`, and the caller falls back to the identity or skips,
     as `parse::<svgtypes::Transform>().ok()` did.
   - Suggested, not required: one test with commas and no spaces (`rotate(45,10,20)`,
     `translate(1,2)scale(3)`).

## Amendment 2026-12-30 (3): architect review of step 4 (commits f2533723b..b408cb7c8)

Verdict: **changes requested**. Findings are in `specs/s3ax-same-bytes-everywhere/adrs.md`,
"Architect review, step 4". These decisions change:

1. **Decision 4, kurbo (decided, Frage jd7y A, after the spike of task 4.5a).** kurbo itself computes on
   `libm`. Each kurbo entry point is no longer replaced by our own port.
   - A fork `curvyo/kurbo` of 0.13.1 rewrites every float call in kurbo's source by decision 2
     (about 190 calls). polycool 0.4.0, kurbo's root solver, gets the same: 7 calls, taken
     without `std`.
   - The fork carries the same `clippy.toml`, gets a tag, and enters through `[patch.crates-io]`.
     That covers every kurbo user in the build, write-fonts, svgtypes and vectrace included.
   - This is decision 7's pattern for external code. An issue to linebender asks for an upstream
     `libm`-always feature. If they accept it, the fork ends.
   - Then:
     - the kurbo entries of `clippy.toml` go;
     - so do the step-4 allows of geometry-core and ui-core and the two text-core `#[expect]`s;
     - the step-3 and step-4 ports (`flatten_path` where its bits agree, `EllipseArc`, `seg_arclen`,
       `rotation`, text-core `turn` and `cubic_roots`) go back to kurbo calls, after a bit-equality
       test against the fork.
   - Rejected:
     - porting stroke, offset, fit, nearest and the solvers (about 3,000 lines that we would own,
       and every new kurbo call needs another port or ban);
     - kurbo's own `libm` feature (see Options: write-fonts turns `std` on).
   - **Fallback** if the spike fails: one new leaf crate `curvyo-curve-core` ("kurbo 0.13.1's
     curve algorithms on `libm` in kurbo's operation order"; `→ kurbo, libm`;
     `forbid(unsafe_code)`; wasm32). It holds every port, and sketch-core, svg-core, text-core and
     geometry-core depend on it. This amendment is its crate ADR, and it adds a note to ADR 0011.
2. **Edges.** svg-core stays `→ (external only)` (ADR 0018 decision 1), or `→ curve-core` on the
   fallback. text-core stays `→ svg-core` (ADR 0020 §2). The edges svg-core → geometry-core,
   geometry-core → sketch-core and text-core → document-core of step 4 go. The `dependency-edges`
   CI job asserts both crates.
3. **Decision 15 (b), amended.** The folder archive writer (`stitch_folder_zip`) moves to
   `curvyo-document-core/src/zip_entry.rs`, so text-core needs no normal edge to document-core
   (dev only, for test fonts). Decision 15's statement that "text-core gains a normal edge" is
   withdrawn, because it contradicted ADR 0020 §2.
4. **Decision 15 (a), extended.** `ZipWriter::add_symlink`, `add_symlink_from_path`,
   `add_prepared_file` and `add_prepared_files` join `disallowed-methods`.
5. **Amendment (2) 1, "port the stroker into geometry-core"**, is superseded by 1 above. text-core
   cannot reach geometry-core.
6. **Acceptance of a port or of kurbo-on-libm.** It is a committed SHA-256 over the `to_bits()` of
   a seeded corpus, on the three nightly legs and in wasm. A comparison to 1e-9 against kurbo on
   the platform's maths is not enough.

## Amendment 2026-12-31 (4): architect review of step 6 (HEAD f599ae99c)

Findings are in `specs/s3ax-same-bytes-everywhere/adrs.md`, "Architect review, step 6". These
decisions change:

1. **Decision 7, TypeScript (Proposal).** Basic operations, `Math.round`, `min`, `max`, `abs`,
   `floor`, `ceil`, `toFixed`, `Number(text)` and literals are exactly specified by ECMAScript.
   A stored value that uses only these stays in TypeScript.
   - A `10 ** n` becomes a literal table, a decimals count becomes a comparison with literals,
     and the palette distance becomes a squared comparison.
   - Only the transcendental calls (`log`, `pow`/`**`) move: into `curvyo-ui-core`
     `slider_curve.rs` on `libm`, exposed as free `curvyo-editor-wasm` functions.
   - Reason: the three systems run different engines (WebView2 is V8; WKWebView and WebKitGTK
     are JavaScriptCore), and ECMAScript leaves those functions implementation-approximated.
   - The guard adds `**` and `**=` (oxlint `no-restricted-syntax`, or a test over the TypeScript
     syntax tree).
   - Rejected: moving the eight libs' functions into Rust whole, about 1,200 lines to remove nine
     calls.
2. **Decision 16 (new): plain Loro maps in key order.**
   - **Our side, Accepted.** Every plain `LoroValue::Map` that document-core writes is built by
     one helper in key order (`plain_map.rs`), never from a `std` `HashMap`. A test packs one
     project twice in one process.
   - **Loro's side, pending Frage 3mp4.** loro 1.21.3 writes map containers' state, nested
     plain maps and the version vector in `FxHashMap` order. That order depends on the pointer
     width (FxHasher) and on hashbrown's group width. So `document.loro` and the sync updates
     differ between the wasm and the native build even for the same history.
   - On answer A, a fork `curvyo/loro` (pinned by tag, `[patch.crates-io]`, offered upstream)
     writes them in key or peer order. That is decision 7's pattern for external code and
     amendment (3)'s for kurbo. There is no format change, since decoding does not care about
     order.
   - On B or C, criterion 19 promises the content of `document.loro`, not its bytes. Content
     means the deep value with every `f64` by bits.
   - `document.loro` is a persistence member, which is why this is the customer's decision.

## Amendment 2026-12-31 (5): architect review of steps 4.5, 6.4, 6.6, 6.7, 5 and 7 (d2fab3f71..e4a9f5d5d)

Verdict: **changes requested**. Findings are in `specs/s3ax-same-bytes-everywhere/adrs.md`,
"Architect review, steps 4.5 to 7". These decisions are recorded as built or change:

1. **Decision 4 as built.** kurbo 0.13.1 and polycool 0.4.0 come from `curvyo/kurbo` tag
   `curvyo-0.13.1-libm.2` through `[patch.crates-io]`; `clippy.toml` bans no kurbo entry point.
   svgtypes takes its `libm` feature, because with `std` it links the platform's `cos`, `sin`,
   `tan` and `round`. `svgtypes::Transform` stays in `disallowed-types` (it calls `std` itself).
   `curvyo_geometry_core::flatten_path` stays for its two guards (bad tolerance, `1 << 16` lines a
   curve), bit-tested against the fork's `kurbo::flatten`. `kurbo_bits_golden.rs` is the
   acceptance of amendment (3) 6. The kurbo pin `=0.13.1` stays: a bump is a new fork tag.
2. **Decision 16 as built (Frage 3mp4 A).** `curvyo/loro` tag `curvyo-1.21.4-order.1` (first cut
   from 1.21.3 as `curvyo-1.21.3-order.1`, moved when `main` took Loro 1.21.4) is Loro
   1.21.4 with the key- and peer-order writers of the 6.7a spike (8 files in `loro-common` and
   `loro-internal`). The same repo carries a copy of `lz4_flex` 0.11.6 (MIT, its licence kept)
   whose match finder hashes four bytes on every target; `loro-kv-store` uses it by path, so there
   is no separate fork and no patch entry for it. Seven `[patch.crates-io]` entries (`loro`,
   `loro-internal`, `loro-common`, `loro-delta`, `loro-kv-store`, `loro-rle`,
   `loro_fractional_index`) take the whole cluster, or registry and git copies would meet in one
   graph. `deny.toml` allows the git source. No format change: decoders read any order, and
   patched and unpatched builds read each other's files and merge to the same document. The sync
   wire records that moved (`curvyo-sync-core/tests/fixtures/library/*_record_v1.bin`) are
   regenerated; the old ones stay as a decode check. Guards: `loro_bytes_golden.rs` (84 outputs)
   and `document.loro` by bytes in `container_members_golden.rs`, natively and in wasm on three
   systems. **What ends the fork:** a Loro release that writes these tables in a fixed order and
   compresses the same on 32- and 64-bit targets (`docs/technical-debt.md`).
3. **Decision 7 as built.** vectrace `v0.1.3` and machine-formats-core `v0.1.1` compute on `libm`
   and carry the float block of `clippy.toml`. The TypeScript log curves run in
   `curvyo-ui-core::slider_curve` through six free `curvyo-editor-wasm` exports. The allowance of
   two last digits for `log_track_value(5, 500, 0.25)` against the old V8 value is accepted: it is
   one ulp of one `pow` carried by a multiplication, the result is pinned by bits, and no stored
   value changes.
4. **Decisions 5 and 6 closed.** No `s3ax step` allow is left. connector-core, connector-io and
   render-core gain the edge `→ libm` (already locked, MIT). The redundant module-level
   `deny(clippy::disallowed_methods)` lines of amendment (1) 3 may stay or go in a refactor commit.
5. **Decision 15 (a), narrowed.** A test that builds a zip as test input does not carry a
   module- or file-wide allow, because that allow also turns off the float bans for every other
   test in the file (criterion 6, decision 3). The function that calls a `ZipWriter` entry method
   carries `#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]`; where several
   tests call the methods inline, they go through one local helper with that `expect`.
   `grep -rn 'vtqk: test input'` is the list; `expect` fails once the call goes.
6. **The forks and their updates.** kurbo, polycool, the Loro crates and `lz4_flex` are git
   sources. A bump is a new fork tag, made by hand or by a Renovate rule that reads the
   `[patch.crates-io]` tags. Registry bumps of the patched crates are switched off in
   `renovate.json`, because they would leave the patch unused. Each fork has an entry in
   `docs/technical-debt.md` that names what ends it, and the bump of a fork tag also checks the
   upstream crate's RustSec advisories.
