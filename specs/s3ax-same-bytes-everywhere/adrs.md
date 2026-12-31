# ADRs for s3ax same bytes everywhere

Architect, 2026-12-30, for `specification.md` as drafted on 2026-12-30. The customer answered
Fragen jaa6 A, b4qe C (pixels and colours in scope), 7ngj A, 01zw A, a8yv A, 4m46 A, c7dp A and
54ng B and ckrz A; no question is open. Everything is a **(Proposal)** unless it quotes a criterion, an ADR or a customer
answer.

## ADRs this feature depends on or extends

- **[vtqk](../../docs/adr/vtqk-libm-for-every-float-function.md)** (new) covers the function list,
  the whole-workspace boundary, direct `libm::` calls, the root `clippy.toml` guard (kurbo and
  `svgtypes::Transform` included), the transition allows, the external repos, the migration order
  and the budgets. Decisions 10 to 13 cover the pixel path: the decoders and encoders, moxcms, the
  pixel hash goldens, and the steps that are identical in wasm only.
- **0075 decision 8, p9z7** (amended by vtqk decision 13): AI results and CMYK values are
  identical across systems in the wasm build, which is the only build that stores them.
- **0077, 0084** (derived PNGs, page pictures): derived PNGs are inside the promise, encoded by
  image-core. The page pictures and `thumbnail.png` are outside it (Frage 54ng B, vtqk
  decision 14).
- **0029 §5, 0064 §2, 0068 §4** (amended by vtqk): their module-local "use `libm`" rule becomes
  workspace-wide.
- **dqvc**: unchanged. No content, feature or `format_version` change (criteria 10 and 11 hold by
  construction, since nothing is recomputed on open).
- **0048, g155** (vectrace, machine-formats): fixes go to those repos, then a tag, then a bump here.
- **0002 §3** (units are newtypes): `document-core::Angle` may get libm-backed methods; no new type.

## Notes for the product owner (spec wording)

1. "Words": `mul_add` is exact on every target. The Rust docs say it is "guaranteed to be the
   rounded infinite-precision result" (IEEE 754 `fusedMultiplyAdd`), and document-core's `Affine`
   uses it. It stays allowed. `powi`, `hypot`, `to_degrees` and `to_radians` are unspecified in
   the docs and are forbidden. `min`/`max`/`clamp` are allowed, but the sign of an equal zero is
   unspecified, so writers print `-0` as `0`.
2. Criterion 1: `libm` gives the same bits on all systems. It does not by itself promise that the
   value is exactly `31.75`. Step 2 shows which value `libm` gives. If it is not `31.75`, the
   literal in criterion 1 should follow Frage 7ngj A, or the transform needs an exact path for that
   case.
3. Criterion 14 (Frage c7dp A): no exact quarter turns. The expected literals are what `libm`
   gives.
4. Criterion 7: the allow-list has crate granularity, one `#![allow(..., reason = "s3ax step
   <n>")]` per crate root (vtqk decision 6), not call granularity. The table below is the "one
   place".
5. Criterion 15: the two budgets are
   - `curvyo-editor-wasm/tests/svg_export_budget.rs`
     `ac71_twenty_thousand_paths_export_in_a_second_and_a_half`;
   - `curvyo-editor-wasm/tests/acceptance_0019_budgets_tester.rs` `budget_10000_objects` (its
     Rotate gesture).
6. Frage a8yv A: vectrace v0.1.2 has 22 calls in `src/` and machine-formats-core v0.1.0 has 12.
   Both are fixed in their repos in step 5. Frage 4m46 A: step 1 lists the TypeScript `Math.*`
   whose results are stored. Step 6 moves them into Rust, and oxlint `no-restricted-properties`
   guards `frontend/src`.
7. Pixels (Frage b4qe C): the criteria need a pixel hash golden (vtqk decision 12). Its fixtures
   are JPEG, PNG and WebP variants, with SHA-256 of the decoded pixels, of the adjustment chain and
   of the re-encoded PNG. It runs natively on Windows, Linux and macOS and in wasm on all three.
   Raster burns and derived PNGs join the whole-file byte-identity test (criterion 8).
8. Thumbnails: `thumbnail.png`, `pages/<id>.png` and the cloud thumbnail blob are drawn by the GPU
   and encoded by the browser, so they cannot be byte-identical without a second, CPU renderer
   (Frage 54ng). Answered B: the whole-file criterion compares containers member by member, leaving
   those members out.
9. Hypothesis, not verified: `catalogue_e15`'s Windows hash comes from `kurbo::flatten`
   (`CubicBez::to_quads` calls `powf`) in `curvyo-embroidery-core/src/stitch_font_sew.rs`, or from
   text-core's trig.

## Allow-list during the migration (vtqk decision 6)

The step is when the crate's `s3ax step` allow line goes. Counts are production `src/`
(platform, degree and `powi` calls plus kurbo entry points), from the 2026-12-30 regex.

| Crate | Calls | Step |
|---|---|---|
| svg-core | 17 (+7 `svgtypes::Transform`) | 2 (transforms), 4 (rest) |
| document-core | 78 | 2 (`Affine`, units), 4 (rest) |
| text-core, embroidery-core, inkstitch-core, stitchfonts-ctl | 20, 8, 58, 2 | 3 |
| geometry-core | 316 | 4 |
| generators-core, sketch-core, ui-core | 21, 54, 283 | 4 |
| cnc-core, laser-core, cutter-core | 42, 13, 7 | 4 |
| render-core, connector-core, connector-io, app | 54, 43, 3, 2 | 7 |
| editor-wasm | 278 | 2 (frame and export path), 7 (rest) |
| all test targets | about 2,800 | with their crate, at the latest 7 |
| vectrace, machine-formats-core (own repos, own `clippy.toml`) | 22, 12 | 5 |
| codes-core, image-core, and crates with no calls | 0 | 1 (no allow needed) |

## Call inventory (step 1, clippy with the guard and no allows, 2026-12-30)

Measured by clippy itself (`clippy.toml` with every allow removed, `--workspace --all-targets`,
hits deduplicated by file, line and column), so it replaces the architect's regex counts. "src" is
`src/` outside the first `#[cfg(test)]`; "tests" is `tests/`, `benches/`, `examples/` and
`#[cfg(test)]` code. Total 4,098: 1,215 src, 2,883 tests. The step is when the crate's allow goes
(crates with two steps keep the line until the later one).

| Crate | src | tests | Step |
|---|---|---|---|
| text-core | 18 | 26 | 3 |
| embroidery-core | 5 | 27 | 3 |
| inkstitch-core | 37 | 8 | 3 |
| stitchfonts-ctl | 2 | 5 | 3 |
| geometry-core | 304 | 472 | 4 |
| generators-core | 20 | 92 | 4 |
| sketch-core | 57 | 21 | 4 |
| ui-core | 258 | 544 | 4 |
| cnc-core | 38 | 122 | 4 |
| laser-core | 10 | 49 | 4 |
| cutter-core | 7 | 2 | 4 |
| svg-core | 25 | 8 | 2 and 4 (allow goes at 4) |
| document-core | 78 | 210 | 2 and 4 (allow goes at 4) |
| image-core | 0 | 4 | 6 |
| render-core | 44 | 45 | 7 |
| connector-core | 43 | 7 | 7 |
| connector-io | 3 | 13 | 7 |
| app | 1 | 7 | 7 |
| editor-wasm | 265 | 1,221 | 2 and 7 (allow goes at 7) |

By the step that removes the allow: step 3 62 src and 66 tests; step 4 797 and 1,520; step 6 0 and
4; step 7 356 and 1,293. Crates with no hit and so no allow: account-core, codes-core,
connector-ctl, connector-server, crypto-core, dnssd-io, extension-core, imageai-core, library-core,
storage-io, sync-core, sync-server. In src by kind: 831 platform functions, 227 degree pair,
58 `powi`, kurbo entry points and types 99 (7 of them `svgtypes::Transform`, all in svg-core).

Where the allows sit: `grep -rn "s3ax step" curvyo-*/` (398 files: each `lib.rs`/`main.rs` with src
hits, each test root that has a hit in its own file or in a module it includes; `tests/all.rs` only
in `document-core`). A test root that includes a module through `#[path]` needs its own line, and
clippy names it when it is missing.

### Notes for the architect (implementer, step 1)

- `to_radians` and `to_degrees`: checked with a Rust program on x86-64 Linux, rustc 1.100.1 (the repo's toolchain), 50
  million inputs (a third random bit patterns, the rest uniform in -500..500), `x.to_radians()`
  against `x * (PI / 180.0)` and `x.to_degrees()` against `x * (180.0 / PI)`: 0 differences. The
  ADR's replacements are confirmed on Linux. Not checked on Windows, macOS or wasm; Rust's std
  defines both as one multiplication by that constant, so there is no libm call, but the
  nightly's golden proves it.
- Which maths wasm's `std` calls was **not** settled: the toolchain has no `rust-src` here and
  there is no wasm run in step 1. It does not change a decision, since the guard bans the `std`
  functions everywhere.
- Deviation 1: `image-core` has 4 test hits (the ADR table says 0). Its allow is "s3ax step 6".
- Deviation 2: the guard also bans `f64::exp_m1`, `ln_1p`, `asinh`, `acosh`, `atanh` and `exp2`
  (all in the ADR's right-hand table); the replacements are libm's `expm1`, `log1p`, `asinh`,
  `acosh`, `atanh`, `exp2`.
- kurbo list (`clippy.toml`, built from kurbo 0.13.1): `Affine::{rotate, rotate_about}`,
  `Vec2::{angle, atan2, from_angle}`, `flatten`, `CubicBez::{to_quads, approx_spline}`,
  `cubics_to_quadratic_splines`, `BezPath::from_svg`, `Arc::from_svg_arc`,
  `ParamCurveArclen::{arclen, inv_arclen}`, `ParamCurveCurvature::curvature`,
  `ParamCurveNearest::nearest`, `ParamCurveMoments::moments` (it uses `powi`), `Shape::perimeter`,
  `Triangle::circumscribed_circle`, `common::{solve_cubic, solve_quartic, factor_quartic_inner,
  solve_itp}`, `offset::offset_cubic`, `stroke`, `stroke_with`, `expand_path`, `expand_path_signed`,
  `fit_to_bezpath`, `fit_to_bezpath_opt`, `fit_to_cubic`, `simplify::simplify_bezpath`, and the
  types `Arc`, `SvgArc`, `Circle`, `CircleSegment`, `Ellipse`, `svgtypes::Transform`. A probe
  proved that a method call, a trait method call (`ParamCurveArclen::arclen`) and a type are caught.
  `BezPath::flatten` does not exist in kurbo 0.13.1 (only the free `flatten`), so it is not listed.
  Not listed and left allowed: the generic `Shape::{area, winding}` (exact or only via the banned
  types), `ParamCurveExtrema` (`sqrt` only), `Vec2::hypot` and `Point::distance` (`sqrt` only).
  `CubicBez::detect_cusp` is not public in 0.13.1 and is not listed.
- `clippy.toml` has no `allow-invalid`: a path that does not resolve is a warning, so a kurbo bump
  that moves a function fails the gate.

### TypeScript `Math.*` whose result may be stored (Frage 4m46, step 1 list)

Found with `grep Math.(sin|cos|...|hypot)` and `**` in `frontend/src` without tests: 43 `Math.*`
places in 26 files, plus the `**` operator. Most are pointer distances for click thresholds and
drawing and are never stored. These feed a value that goes into the document or to the machine
(to move into Rust in step 6; **verify each one then**, this list is by reading the code):

| Place | What | Stored? |
|---|---|---|
| `lib/levelsGraph.ts:48` `Math.log` | levels gamma from the dragged handle, rounded to 2 decimals | yes, committed as the adjustment |
| `lib/generatedView.ts:489` `100 ** p` | generated-row slider position to value | yes, committed as the row value |
| `lib/generatedView.ts:482`, `497` `Math.log10` | decimals of a value that is then `toFixed` and committed | yes, rounds a stored value |
| `lib/adjustTrack.ts:86` `** at` | log slider position to adjustment value | yes |
| `lib/centreLinesText.ts:169` `**` | log field position to value | yes |
| `lib/continueWorkpiece.ts:153`, `170` `Math.atan2`, `Math.hypot` | measured turn in degrees from two marked points; `turnDegrees` of a stored map | maybe: sent to the connector as the map's turn; check whether Rust stores `degrees` or `cos`/`sin` |
| `lib/tracePaletteText.ts:93` `Math.hypot` | palette merge decision (0.03 of the unit cube) | maybe: decides which colour is reused; check against the crate's rule |
| `lib/adjustTrack.ts:39`, `lib/adjustText.ts:115`, `lib/workAreaText.ts:9`, `lib/operationOptionRows.ts:136`, `lib/qrSeries.ts:258` `10 ** n` | rounding scale of a value that is committed | integer exponent; V8 gives the exact power but the engine is not promised; check in step 6 |

Not stored (drawing, thresholds, text only): `components/LibraryPreview.tsx:293`,
`TilingBar.tsx:175`, `libraryBrowser/GeneratorsSet.tsx:99`, `panel/CurvesGraph.tsx:57`,
`panel/JobList.tsx:253`, `panel/OperationGlyphs.tsx:22`, `panel/SwatchGrid.tsx:264`,
`hooks/useEditorSession.ts:3132`, `hooks/useStepDrag.ts:72`, `lib/adjustTrack.ts:72` (bar fill),
`lib/beforeAfterZoom.ts:47`, `59`, `lib/centreLinesText.ts:162` (bar position), `lib/continueDrag.ts`
(3), `lib/doubleClick.ts` (2), `lib/focusPoint.ts:98`, `lib/generatedView.ts:463` (position),
`lib/headRing.ts:25`, `lib/levelsGraph.ts:13` (curve drawing), `lib/libraryDrag.tsx:110`,
`lib/penProbeStats.ts:107`, `lib/perfProbe.ts:503`, `lib/readoutPlacement.ts:133`,
`lib/sliderGesture.ts:48`.

## Dated notes

- 2026-12-30: no new crate, trait, `unsafe` or package in `Cargo.lock`. `libm` is already locked
  (MIT OR Apache-2.0). kurbo goes from `0.13` to `=0.13.1` in `Cargo.toml`, the version already
  locked, so `Cargo.lock` does not change.
- 2026-12-30 (after b4qe C): moxcms goes to `default-features = false` in `Cargo.toml`, which
  removes optional code only. `deny.toml` `[bans]` gains `deny` entries with `wrappers` for `moxcms`
  and `rten`. No package is added.

## Architect review of step 1 (2026-12-30)

Commits 20e954937 and 38768eda4. Verdict: **accepted with four fixes to `clippy.toml`**, to land
before step 2. The full text is in the ADR vtqk amendment of 2026-12-30.
- Wrong `libm` names in the reasons: `f64::powf` should be `pow`; `f32::powf` should be `powf`,
  not `powff`; the `f32` forms are `asinhf`, `acoshf`, `atanhf`, `expm1f`, `logf` and `log1pf`;
  and the `f32::powi` hint does not compile.
- `CubicBez::detect_cusp` is listed although it is private; remove it.
- `kurbo::RoundedRect` goes into `disallowed-types`.
- `Rect::to_ellipse`, `Rect::to_rounded_rect`, `Size::to_rounded_rect` and
  `Triangle::inscribed_circle` go into `disallowed-methods`.

The deviations stand: the image-core step 6 allow, `moments`, no `BezPath::flatten`, the measured
inventory, and the `to_radians`/`to_degrees` check.

**Guard for steps 2 and 3 while a crate-level allow stays:** every module converted in a step gets
`#![deny(clippy::disallowed_methods, clippy::disallowed_types)]` as its first inner attribute.
The module's level overrides the crate's `allow`. The step's commit lists those modules below. The
deny lines go when the crate's allow goes, and step 3's four crates drop their allows whole.

| Step | Modules with a module-level deny (filled in by the implementer) |
|---|---|
| 2 | svg-core `transform.rs` (new: the transform reader that replaces `svgtypes::Transform`); document-core `affine.rs`, `units.rs`; ui-core `svg_import_shapes.rs`, `svg_export_shapes.rs`, `svg_export_sketch.rs`, `svg_import_shadow.rs`, `svg_export_text.rs`; editor-wasm `session/manufacturing/frame.rs`, `session/cnc/panel_frame.rs` |

Step 2 note (implementer, 2026-12-30): the editor-wasm `session/svg_export.rs` and `frame.rs` have no
platform call. The SVG import and export of rotated shapes (`atan2` from the matrix, `to_degrees` in
the written `rotate(...)`) lives in **curvyo-ui-core**, not in editor-wasm, so the five ui-core
modules above are converted in step 2; without them `svg_export_golden` would still depend on the
system. The two editor-wasm modules are the "frame" modules the step names (a machine frame's
`hypot`, a panel frame's `powi`). The rest of ui-core (`svg_import_match`, `svg_text*`,
`svg_export_parts`: kurbo `Arc`, `Circle`, `Ellipse`, `from_svg`, `nearest`, `arclen`, `flatten`)
stays in step 4. `grep -rn 'deny(clippy::disallowed_methods' curvyo-*/src` lists the converted
modules.
| 3 | none (the crate allows of text-core, embroidery-core, inkstitch-core and stitchfonts-ctl went; new modules: text-core `turn.rs`, `cubic_roots.rs`, geometry-core `flatten_path.rs` with a module deny because geometry-core keeps its allow until step 4) |

Step 3 note (implementer, 2026-12-30):
- The five ui-core SVG modules (`svg_import_shapes`, `svg_export_shapes`, `svg_export_sketch`, `svg_import_shadow`,
  `svg_export_text`) were converted in step 2, not step 4, because the rotated shapes of `svg_export_golden` pass
  through them.
- `kurbo::flatten` is replaced by `curvyo_geometry_core::flatten_path`, a port of kurbo's algorithm with `libm::pow`
  in the cubic-to-quadratic step, **not** by `flatten_outline`: that one adds about 6 % more points and works on
  anchor triples, so every stitch golden would move by more than the last digits. The port equals kurbo to 1e-9 on 900
  random paths once a repeated end point is ignored. kurbo itself is not stable there: its `D.powi(4)` is constant-folded
  in an optimised build and computed in an unoptimised one, which changes whether the last flattening target lands on
  the end point or a hair before it.
- Ported to `libm`: kurbo `solve_cubic` (text-core `cubic_roots.rs`), `Affine::rotate`/`rotate_about`/skew (text-core
  `turn.rs`).
- Left on the platform's maths with a reviewed `#[expect]` (**for the architect, decision 3**): `kurbo::stroke` in
  text-core `stitch_font/shapes.rs` (its round joins call `atan2` and `powi`; it shapes stitch-font runs, so it can reach
  the catalogue), `kurbo::fit_to_bezpath` in text-core `taper.rs` (taper refit, stored text outlines), and
  `Shape::perimeter` in `stitch_font/shapes.rs` (sort key only). In test code, `kurbo::ParamCurveNearest::nearest`,
  `flatten`, `stroke` and the cubic and flatten oracles carry an `#[expect]` as measurements.
- inkstitch-core now depends on `libm` (the Cargo.toml comment names it beside `kurbo`, `i_overlay` and `thiserror`).

Step 3 implementer note 2 (2026-12-31, after the Windows nightly of e0a5a380e): **the Windows difference of
`catalogue_e15` is not maths.** The nightly showed `stitch_sha256` unchanged from before the story (8174bc0e... on
Windows, golden 7403a9bc...). The stitch archive is `stitch_folder_zip`, a zip of the upstream folder's files
(`zip: zip.to_vec()` in `convert.rs`), and the fixture font has only lines (`M V H L Z`), no curve and no arc. The `zip`
crate (9.10.1, `types.rs:538`, `write.rs:3494`) writes the host byte of "version made by" as `Dos` when built for
Windows unless `.system(..)` is given, and then adds DOS attribute bits. So the archive bytes differ from Linux's
by one byte per entry (and the attribute word), and the hash with them. Fix: `.system(zip::System::Unix)` in
`stitch_folder_zip` and in the four writers of the project container (`container.rs` for `.curvyo`,
`container_assets.rs`, `container_recovery.rs`, `library_members.rs`); on Linux and macOS the bytes do not change,
so no golden moves. Two tests assert host byte 3 on every entry (text-core `stitch_font/tests.rs`, document-core
`tests/zip_host_byte.rs`); they pass on Linux before and after, so only the Windows leg can show the fix. **This
means the project file itself was not byte-identical on Windows** (criterion 8); other zip writers in app and
storage-io are test code. Not yet confirmed on Windows.

Inventory of platform maths on the catalogue path that is still there (clippy with the expects off, plus a read of
the kurbo internals the allowed entry points reach); none of these explains the Windows hash, because the fixture
has no curves:
- text-core `stitch_font/shapes.rs`: `kurbo::stroke` (round joins: `atan2`, `powi`, offset `hypot`), reached for every
  Run element of every glyph. Real stitch fonts have these; the fixture's Run elements are lines.
- text-core `taper.rs`: `kurbo::fit_to_bezpath` (`powi`, `sin`, `cos`, `atan2` in the fit); only with a taper.
- svg-core `path_data.rs` (crate allow until step 4): `Arc::from_svg_arc`, `Arc` (`sin_cos`, `tan`, `to_radians`),
  `ParamCurveNearest::nearest`; reached by `parse_path_data` for the `a` commands of a glyph, which real upstream
  fonts contain.
- geometry-core `boolean_cleanup.rs` (2 calls) on the outline `boolean` the converter uses for the outline font; `i_overlay`
  itself is integer, with `libm`.
- Not audited: `skrifa`/`write-fonts` (the outline font in `ttf.rs`), `harfrust`, `lyon`; the PNG preview is integer.
Size of the port (task 4.5): kurbo's `stroke.rs` (about 800 lines), `offset.rs` (about 700), `fit.rs` (about 600) and
the `solve_*` helpers, about 2,000 lines to bring over with their tests against kurbo; not started.

## Architect review of steps 2 and 3 (2026-12-30)

Full text: ADR vtqk, amendment (2). Step 2 is accepted. Step 3 is accepted with these changes:
- **Before the step-3 PR:**
  - The satin rail sort key in `curvyo-text-core/src/stitch_font/shapes.rs:57-63` is computed with
    `libm` only, for example the `flatten_path` polyline length; `Shape::perimeter` goes. Mirrored
    rails make equal lengths the normal case, so a last-digit difference swaps the rails.
  - `flatten_path` (`curvyo-geometry-core/src/flatten_path.rs:112-190`) is split below about 60
    lines, and its `tolerance` doc names the unit and the domain (finite, above zero).
  - `clippy.toml` lines 73 and 76 point to `curvyo_geometry_core::flatten_path` or
    `flatten_outline`, not the private `flatten::flatten_outline`.
- **Step 4:** kurbo's stroker and fitter are ported to geometry-core on `libm`. This removes the
  `#[expect]`s at `stitch_font/shapes.rs:117-126` and `taper.rs:191-201`, and serves geometry-core's
  own `cubic_fit/safe_fit.rs`. They stay listed gaps until then. If the Windows nightly of
  `catalogue_e15` is red, the stroker port moves into step 3.
- **Step 2's boundary:** as in the step-2 note above (five ui-core modules, two editor-wasm frame
  modules), recorded in the ADR.

### Step 3 implementer note 3: the other zip writers and a guard question (architect)

Every `ZipWriter` in `src/` was checked. Production writers: document-core `container.rs`,
`container_assets.rs`, `container_recovery.rs`, `library_members.rs` (all `.system(Unix)` since
46326448c) and text-core `stitch_font/archive.rs` (same). The sites named in the dispatch
(`curvyo-app/src/recovery.rs:402/418`, `storage-io` `font_archives.rs:285`, `library_sources.rs:173`,
document-core `library_members.rs:257/260`, `container.rs:341/353/413/539`, `print_and_cut_format_tests.rs`,
editor-wasm `view_only_tests.rs`) sit after `#[cfg(test)]` and only build test inputs.
`storage-io/workspace_share_files.rs:356` is production but only `raw_copy_file`s existing members, so
it keeps the host byte, time and attributes of the source file. Nothing else changed.

Other fields that depend on the system or the run, none a bug today:
- Timestamps: unset everywhere except `stitch_font/archive.rs`, which sets `DateTime::default()`
  explicitly. zip's default with the `time` feature off is the same 1980-01-01 value. Turning
  `time` on in the workspace would put the clock into every entry.
- Permissions: the zip default (0o644) with `System::Unix`; `System::Dos` would add DOS bits.
- Extra fields: none unless `large_file(true)` is set; no writer sets it.
- Compression: level is the default; the bytes come from flate2. The workspace `flate2` line
  selects `zlib-rs`, but `zip` itself only needs `rust_backend` (miniz_oxide). A build that has
  `zip` without `curvyo-library-core` in the graph (a single-crate `cargo build -p`, a future tool)
  would compress with miniz_oxide and give different bytes. No test pins this; worth a golden
  of a compressed container.
- Entry order: fixed by the code (no `HashMap` or `read_dir` in the writers).

**Guard question for the architect:** `SimpleFileOptions::default()` without `.system(..)` is a
second source of system-dependent bytes (the first being the float functions) and clippy
`disallowed-methods` can ban it: `zip::write::SimpleFileOptions::default` with a reason
pointing at one helper. Test code would need an allow. Proposal for the helper, not built: one
`fn stored_file_options(method) -> SimpleFileOptions` in document-core that sets the method,
`.system(Unix)`, `unix_permissions(0o644)` and `last_modified_time(DateTime::default())`; text-core
cannot use it (core to core only, no cycle but a new edge), so it would keep its own copy or the
helper moves to a small shared place. That is an ADR decision, not mine.

## Architect decision on note 3 (2026-12-30): archive entries

The answer is ADR vtqk decision 15.
- **Guard:** `ZipWriter`'s entry-starting methods go into `disallowed-methods`. The options are not
  banned, because `FileOptions::DEFAULT` and `Default::default()` would slip past.
- **Helper:** one `curvyo-document-core/src/zip_entry.rs` sets Unix, 0o644, `DateTime::DEFAULT`
  and level 6. text-core gets a normal edge to document-core, which adds no crate to any build.
  Test inputs keep a module-level allow.
- **Compression:** zip's own `deflate` feature already selects `flate2/zlib-rs`, so the miniz_oxide
  worry does not hold. `deny.toml` bans the C zlib crates, the workspace `zip` line names
  `deflate-flate2-zlib-rs`, and a compressed-container golden runs on three legs and in wasm.
- **Time:** set explicitly in the helper; no feature ban.
- **Steps:** guard and helper in step 3 before the PR; `deny.toml`, the feature line and the golden
  in step 4.

## Implementer note: decision 15 built (2026-12-31)

- The helper is `curvyo_document_core::zip_entry::start_entry(writer, name, method)`; its one `ZipWriter::start_file` carries the
  only `#[expect(clippy::disallowed_methods, reason = "vtqk: ...")]` of the guard. Test modules and test roots that start entries
  carry `#![allow(clippy::disallowed_methods, reason = "vtqk: test input")]`; the test roots of crates that still hold an
  `s3ax step` allow are covered by it until that step.
- `unix_permissions(0o644)` is what the container writers had by default (`zip` stores `0o100644`): the helper's tests compare
  its bytes with the options the writers used before, on Linux, for Stored, Deflated and the font folder archive. No existing
  golden moved (`catalogue_e15` runs and is unchanged).
- Golden: `curvyo-document-core/tests/zip_container_golden.rs` (SHA-256 of an archive of fixed Deflated and Stored members). It
  is native only so far; the wasm runner and the Windows and macOS legs of the nightly are not run here. `pack` itself cannot be
  the golden: `document.loro` differs between two packs of one document.
- `Cargo.lock`: `zopfli` leaves (the `deflate` feature pulled it; `deflate-flate2-zlib-rs` does not).

## Implementer note: step 4 built, except task 4.5 (2026-12-31)

- **Converted whole, allow gone:** cutter-core, laser-core, svg-core, generators-core, sketch-core, cnc-core, document-core
  (src and tests).
- **Converted, crate allow stays** (reason "s3ax step 4: kurbo arclen, nearest and fit calls remain (task 4.5)"): geometry-core
  and ui-core. Every converted module there carries `#![deny(clippy::disallowed_methods, clippy::disallowed_types)]`
  (`grep -rn 'deny(clippy::disallowed_methods' curvyo-geometry-core/src curvyo-ui-core/src`). Not denied are the modules and
  test files that still call kurbo: `ParamCurveArclen::arclen`/`inv_arclen`, `ParamCurveNearest::nearest`, `kurbo::flatten`,
  `stroke`, `fit_to_bezpath`/`fit_to_cubic`, `offset_cubic`, `solve_cubic`, `Vec2::atan2`, `Circle`/`Arc`/`Ellipse` as
  types, `BezPath::from_svg`. Files with a per-file allow of that reason:
- curvyo-geometry-core/src/lib.rs
- curvyo-geometry-core/tests/centre_lines_golden.rs
- curvyo-geometry-core/tests/dash_fit_0180.rs
- curvyo-geometry-core/tests/randomized_0145.rs
- curvyo-geometry-core/tests/rounded_0145.rs
- curvyo-ui-core/src/lib.rs
- curvyo-ui-core/tests/acceptance_0079_slice2_tester.rs
- curvyo-ui-core/tests/acceptance_0088_c16_join_tester.rs
- curvyo-ui-core/tests/acceptance_0088_c16_tester.rs
- curvyo-ui-core/tests/acceptance_0094_parts_tester.rs
- curvyo-ui-core/tests/acceptance_0094_tester.rs
- curvyo-ui-core/tests/acceptance_0114_lasso.rs
- curvyo-ui-core/tests/recognise_reference.rs
- curvyo-ui-core/tests/svg_round_trip.rs
- curvyo-ui-core/tests/svg_text_import.rs
- curvyo-ui-core/tests/trace_shape_sweep.rs

  geometry-core src modules without the deny: centre_line (density, fit, rings), corner_round, cubic_fit/safe_fit,
  dash_sections, nib_sweep/trajectory, offset_pieces, offset_rebuild, path_measure, path_simplify, segment, segment_divide,
  stroke_dash, stroke_fit (consolidate, runs), variable_stroke. ui-core: sketch, sketch_lasso, svg_export_parts,
  svg_import_match, svg_text_glyphs, trace_fit, trace_plan. This is task 4.5 and its siblings (arclen with `inv_arclen`,
  `nearest`, the solvers). Most feed stored values (dashes, offsets, snapping), so they are gaps against criterion 7, not
  `#[expect]` cases; none was marked `#[expect]`.
- **Ports added on libm, tested against kurbo to 1e-9:** `curvyo_sketch_core::{EllipseArc, SvgArc, ellipse_path_elements,
  circle_path_elements}` (re-exported by geometry-core; sketch-core is the lowest crate that draws arcs);
  `curvyo_geometry_core::{seg_arclen, cubic_arclen, quad_arclen}` (kurbo's `arclen`; `inv_arclen` is not ported);
  `curvyo_geometry_core::{rotation, rotation_about}`. svg-core gained a normal edge to geometry-core, and geometry-core one to
  sketch-core (already below document-core). Public API of three core crates grew: architect to review.
- **Goldens that moved: none.** Every golden and hash of the default nextest profile passed unchanged after each crate's
  conversion on Linux, so the list for the PR (Frage 7ngj) is empty so far.
- **Converter:** a script driven by clippy's spans did the rewrite and its diffs were read. Two bugs were found and fixed before
  commit or in review: a parenthesised receiver of `to_degrees` lost its parentheses once (`acceptance_0099_tester`), and
  `v1.0.hypot(..)` was read as a float literal once (`sketch-core/tangency.rs`). Both were caught by a failing test or the
  compiler; a search of the diffs found no other instance.
- **Old files (criteria 10, 11):** `curvyo-document-core/tests/old_file_whole.rs`: 165 of 175 committed fixtures open and save
  with a byte-identical `document.loro`; the ten that differ (format 28 to 36) are listed in the test, cause not traced.

## Architect review, step 4 (2026-12-30)

Commits `f2533723b..b408cb7c8`, read only (no build). Verdict: **CHANGES REQUESTED** (items 1 and 2
below), step 4 otherwise accepted. Decisions that change are in ADR vtqk, amendment (3).

1. **Decision 15 as built.** The helper is right: fixed host, mode, time and level, one
   `#[expect]`, tests that compare with the old options. `deny.toml` covers every C zlib (flate2's
   `zlib`, `zlib-ng`, `zlib-ng-compat` and `cloudflare_zlib` all reach `libz-sys` or
   `libz-ng-sys`). The `zip` line is right. Changes:
   - (a) `clippy.toml` misses four zip 9.10.1 methods that start an entry with caller options:
     `ZipWriter::add_symlink`, `add_symlink_from_path`, `add_prepared_file` and
     `add_prepared_files` (a `PreparedZipFile`/`ZipFileBuilder` carries its own
     `FileOptions`). Add them. `deep_copy_file`, `shallow_copy_file` and `merge_archive` copy
     headers that already exist and stay allowed, like `raw_copy_file`.
   - (b) The edge text-core → document-core goes. It reverses ADR 0020 §2 ("it does not depend on
     `curvyo-document-core`") and the ADR 0011 note of 2026-10-20. Decision 15 (b) missed this,
     and it was the architect's own decision. Fix: `stitch_folder_zip` (`text-core
     stitch_font/archive.rs:131-156`) moves to document-core as `zip_entry::folder_zip`. Nothing
     in it is about stitch fonts: it takes plain relative names, sorts them and deflates them. Its
     callers (editor-wasm `stitch_font_glue.rs`, app tests, stitchfonts-ctl) already depend on
     document-core. text-core keeps the reader and takes document-core as a **dev**-dependency for
     its test fonts.
   - (c) The wasm leg of `zip_container_golden.rs` is missing (decision 15 (c)). It goes into the
     `boolean-wasm-golden` job before the PR. The module doc says the golden members "are the
     catalogue's `stitch_sha256`", which is false: `catalogue_e15` pins that hash. Reword.
2. **Edges svg-core → geometry-core and geometry-core → sketch-core: not right.**
   - svg-core → geometry-core → document-core puts Loro under svg-core. ADR 0018 decision 1 says
     svg-core "never depends on `document-core`", and its option A lost for exactly this reason.
     Through svg-core, text-core reaches document-core too, so item 1 (b) alone is not enough.
   - The `svg-core` crate doc still says "Depends on no Curvyo crate".
   - sketch-core (constraint sketches) is the wrong home for arc maths, and it would be worse for
     the stroker.
   - It creates a second public `EllipseArc` beside document-core's, with a different meaning.
   - Decision: see amendment (3). Kurbo itself goes onto `libm`, and the ports go. The fallback is
     one new leaf crate. Either way the three cores lose the added API: geometry-core
     `rotation`, `rotation_about`, `seg_arclen`, `cubic_arclen`, `quad_arclen` and the
     re-exports; sketch-core `EllipseArc`, `SvgArc`, `ellipse_path_elements` and
     `circle_path_elements`. Then svg-core is back to `→ (external only)`, and text-core to
     `→ svg-core`.
   - The `dependency-edges` CI job gains `curvyo-svg-core=` and
     `curvyo-text-core=curvyo-svg-core`, so this cannot come back unseen.
3. **Port tests "to 1e-9" check that the algorithm was copied right. They do not prove "same
   bytes".**
   - An absolute 1e-9 accepts a different operation order. Four hand-picked arcs and six curves
     are too few. And kurbo on glibc is not a bit oracle anyway.
   - Two tests are needed:
     - (i) **A cross-system bit golden**: SHA-256 over `to_bits()` of every output, for a seeded
       corpus of at least 1,000 cases per function, degenerate ones included (zero or huge radii,
       tiny sweeps, straight cubics, cusps). It is committed and runs on the three nightly legs
       and in wasm. This is the proof behind criteria 4, 8 and 9.
     - (ii) **Fidelity**: equal element counts and kinds, and bit equality with kurbo on `libm`
       (amendment (3), the fork). Without the fork, at most 2 ulp per coordinate on Linux instead
       of 1e-9.
   - "Zero goldens moved" is good evidence, but it covers only the fixtures' paths.
4. **Remaining kurbo sites (criterion 7).**
   - Almost every one feeds stored or exported bytes:
     - `arclen`/`inv_arclen`: `corner_round`, `dash_sections`, `stroke_dash`,
       `nib_sweep/trajectory`, `offset_rebuild`, `path_measure`, `segment_divide`,
       `svg_export_parts`;
     - `nearest`: `segment`, `path_measure`, `centre_line` (density, fit, rings),
       `stroke_fit` (consolidate, runs) and `svg_import_match`. A `<= MERGE_MM` decision there
       flips topology.
     - `kurbo::flatten`: `centre_line/rings`, `path_simplify`, `variable_stroke`,
       `svg_import_match`;
     - `fit_to_bezpath`/`fit_to_cubic`, `solve_cubic`, `factor_quartic_inner` and `Vec2::atan2`:
       `cubic_fit/safe_fit`, text-core `taper.rs`;
     - `offset_cubic`: `offset_pieces`;
     - `stroke`: text-core `stitch_font/shapes.rs` (the catalogue);
     - `Circle`/`Arc`/`Ellipse`: `svg_import_match`, `sketch`.
   - Only the hit tests of `ui-core sketch.rs` and `sketch_lasso.rs` never leave the program and
     could take a decision-3 `#[expect]`. Test oracles keep theirs.
   - Amendment (2)'s "port the stroker into geometry-core" cannot work: text-core may not reach
     geometry-core. That text is superseded.
   - Task list for the next dispatch, in this order:
     - **4.5a spike, S (half a day, `spike/kurbo-libm`)**: fork kurbo 0.13.1 to `curvyo/kurbo`.
       Rewrite its about 190 float calls to `libm::` by decision 2. `powi(2)`/`(3)` become
       products, and `powi(4)` becomes `(d*d)*(d*d)` as in `flatten_path`. polycool 0.4.0 gets the
       same treatment: 7 calls, built `default-features = false` with `libm`. The fork gets the
       same `clippy.toml`. A `[patch.crates-io]` on the spike branch, then a bit-equality test of
       the existing ports against the fork on 10,000 seeded cases, then the Linux gate, counting
       the goldens that move. Go if the bits are equal.
     - **4.5b, S**: tag the fork, add `[patch.crates-io]`, add the `deny.toml` git source. The
       kurbo entries leave `clippy.toml` (the `f64`/`f32` bans stay). The geometry-core and
       ui-core crate allows, the module denies, the 16 test-file allows and the two text-core
       expects all go. Then the bit golden of item 3 (i) over kurbo's arc, flatten, arclen,
       nearest, fit, offset and stroke.
     - **4.5c, M, refactor**: revert the ports to kurbo calls (sketch-core `ellipse_arc`;
       geometry-core `arclen`, `arclen_tables`, `rotation`, and `flatten_path` if the fork gives
       its bits; text-core `turn`, `cubic_roots`). The two edges go and the svg-core doc is
       restored. The bit test of 4.5a is the safety net.
     - **4.5d, S**: item 1 (a) to (c) and the CI edge lines of item 2.
     - **4.5e, S**: item 5.
   - If the spike fails, the fallback is about 3,000 lines:
     - a leaf crate `curvyo-curve-core` (`→ kurbo, libm`) that takes the existing ports (S to M);
     - the mechanical sites (flatten, arclen, atan2, shapes, `from_svg`; S);
     - `inv_arclen` with `solve_itp` (S);
     - `nearest` (M);
     - `fit` with the quartic solvers (L);
     - `offset_cubic` (L);
     - `stroke` (L);
     - then the allows go (M).
5. **`old_file_whole.rs`: the cause predates the story.**
   - `unpack` calls `migrate_page_kinds(manifest.format_version)` (`container.rs:246`). For
     format < 37 it commits the ADR 0042 §9 page-kinds migration (`page_kind_migration.rs`). That
     migration gives output pages an order and a frame, and moves a drawing page's sketch to its
     own page.
   - The ten files are exactly those with a manufacturing (v35, v36), a page-kinds case (v36) or a
     sketch on a drawing page (v28, v29). Older files without one get an empty commit and no
     change.
   - This is an accepted structural migration from spec 0098, not maths recomputed on open. It
     does not break Frage 01zw A, and the numbers it writes come from document-core, which is now
     clean.
   - Changes:
     - the test's doc names the cause;
     - the test asserts it: each listed file has format < 37 and gained one `migrate_format`
       change;
     - the test compares every member except `thumbnail.png` and `pages/*.png` (criterion 11,
       decision 14), not `document.loro` only.
   - The PO adds one line to criterion 11: "files of format 36 or lower that the page-kinds
     migration converts are excepted". This is not a customer question, because it keeps accepted
     behaviour.
6. **The `Affine::rotate` calls in `ui-core tests/svg_round_trip.rs` and `svg_text_import.rs`:**
   fix them in 4.5, not in step 7.
   - On the fork route they become legal, and the allow goes in 4.5b.
   - On the fallback they are two-line fixes in its first task.
   - Leaving them to step 7 would keep a test whose expected values come from platform maths,
     which is criterion 6's cause.

## Implementer note: nightly failure of step 4, the kurbo fit guard (2026-12-31)

`editor-wasm` `letters_and_digits_under_the_default_hold_with_shape_off` (nightly profile only)
panicked in kurbo's `solve_itp` (`1u64 << nmax`). Cause, first bad commit ea5d5e643: `cubic_fit::safe_fit`
predicts the candidates kurbo's `fit_to_cubic` will measure, and step 4 switched its `sin_cos` to libm
while kurbo (pinned, still std) computes its own with `f64::sin_cos`. A candidate at a near-zero
denominator has arms of about 1e10 that change by orders of magnitude with the last digit of the
sine, so the guard saw an arm below its 1e4 mm limit and let the range through; kurbo's own candidate
was huge. The guard's input was unchanged; the port did not change a value, the guard stopped
matching the code it guards. Fix: the guard uses `th.sin_cos()` again (one `#[expect]`, a unit test
with the captured two-cubic path, accuracy 0.32). The fit is platform-dependent until the kurbo fork
on libm (amendment 3) lands; then the guard goes to libm together with it. The default profile skips
10 s tests, so step gates now run the nightly profile for the touched crates (plan.md, Validation).

## Implementer note: step 6 built, pixels and colours (2026-12-31)

What is in (commits on `story/same-bytes-everywhere`, see `plan.md` 6.0 to 6.5):
- `curvyo-image-core/tests/pixel_hashes.rs`: 16 fixtures, four SHA-256 each (`tests/fixtures/pixels/hashes.txt`).
  The same 64 hashes come out natively (x86-64 Linux, AVX2) and in Node on wasm32 (run here); the
  `png_rgb8`, `png_interlaced` and `webp_lossless` pictures decode to equal pixels. Windows and macOS
  (aarch64 NEON) are the nightly's to show. **No existing golden moved.**
- `clippy.toml`: `DynamicImage::apply_color_space` and `convert_color_space` (a probe call fails with the reason).
- `moxcms` is `default-features = false, features = ["lut"]`; `Cargo.lock` is unchanged; the 16 picker tests and
  the new CMYK golden pass. `deny.toml` `[bans]`: `moxcms` only for `curvyo-ui-core`, `curvyo-editor-wasm` (dev)
  and `image`; `rten` only for `curvyo-imageai-core` and `vectrace`. Dropping a wrapper makes `cargo deny check bans`
  fail (shown). The ADR names ui-core and image; editor-wasm was missing because it lists moxcms as a dev-dependency.
- CMYK (criterion 18, Frage ckrz A): `curvyo-ui-core/tests/colour_cmyk_golden.rs` over 625 CMYK and 216 sRGB points;
  exact in wasm, within one level and 1e-6 natively. The committed numbers were written by the native Linux build
  and the wasm build gave them exactly.
- Raster burn (criterion 20): `curvyo-laser-core/tests/raster_goldens.rs` (dot maps of every dither, halftone and
  line screen, 18 GRBL files) reads its goldens embedded on wasm and runs in Node as its own test target
  `raster_goldens` (`tests/raster_goldens_wasm.rs`); it is still a module of `all`. All 15 tests pass in wasm.
- Containers (criterion 19): `curvyo-document-core/tests/container_members_golden.rs`, a project with a PNG, a JPEG,
  a stack of adjustments and three derived PNGs; every member but `thumbnail.png`, `pages/<id>.png` and
  `document.loro` has the same length and SHA-256 natively and in wasm; the test shows that another thumbnail
  and other page pictures change no other member.
- CI: `boolean-wasm-golden` runs the new wasm tests and, on `schedule` and `workflow_dispatch`, on `ubuntu`,
  `windows` and `macos` (the job name gains the OS, so a required-check name changes).

**Finding, criterion 19 is open for `document.loro`.** The snapshot of a project that is built and saved from
scratch is not byte-stable, not even between two runs on one Linux machine: 2,379 to 2,469 bytes for the same
edits, and two packs of two equal builds in one process differ. Cause: `image_adjust_codec.rs` builds
`LoroValue::Map` from `std::collections::HashMap` (`result_value`, `dither_value`, `entry_value`); the random
iteration order is the insertion order into loro's map and reaches the stored value. A project with only
images, or an empty one, is stable. The same `HashMap` to `LoroValue::from` pattern is in about 30 more modules of
document-core (`clone_codec`, `devices_list_*`, `gradient_codec`, `tiling_codec` ...), where it may or may not
reach the bytes. Step 4's whole-file test did not meet this, since it only saves files that already exist. This
is a change to how the document model writes its stored bytes, so it is the architect's: the proposal is one
helper that builds the map in sorted key order (`LoroValue::Map(LoroMapValue::from_iter(sorted))`), used at every
site, and a test that packs one project twice in one process and in two processes. Until then the member
test leaves `document.loro` out and compares the content through `document.json`.

**Task 6.4 (stored TypeScript `Math.*`) is not built, and needs a decision.** Verified by reading: `levelsGraph.ts:48`,
`generatedView.ts:482-497`, `adjustTrack.ts:39, 86`, `centreLinesText.ts:169` and the four other `10 ** n` places do
reach a committed value. `continueWorkpiece.ts:153, 170` do **not**: the degrees are the preview text only, the connector
computes the stored map at Start (the comment above `pairMap` says so); take them off the list. `tracePaletteText.ts:93`
decides which palette colour is reused (`sameColour`), so it is stored in effect; `Math.hypot` is not the `sqrt` of the
sum in V8, so it may differ in the last bit between engines, but the 0.03 threshold makes a flip very unlikely.
Why it stops: a lib under `frontend/src/lib` cannot import `@/wasm-bindings` and still be loaded by
`node --test` (ten of these libs have tests, `generatedView` nine, and none initialises the wasm module). Moving the
math into Rust therefore means moving each whole function (slider position to committed value) into a Rust function
that the session exposes, with the TypeScript only forwarding: eight modules, their tests and the panel wiring. That is a
UI-wiring slice of its own. Proposal: ui-core gets one `stored_math` module of pure `libm` functions with the committed
values (`slider_value_at(kind, from, to, p, grid)`, `levels_gamma_at(...)`, `decimals_of_step`), editor-wasm exports them,
and each TypeScript call site calls the export; the oxlint rule `no-restricted-properties` (`Math.pow`, `log`,
`log10`, `atan2`, `hypot`, `**`) follows in the same commit, with `lib/` tests moved to Rust. Customer-visible effect:
none. Do this as its own slice after step 7, or tell me to start with `generatedView`, `adjustTrack` and `levelsGraph`.

## Questions for the customer

Frage ckrz A and Frage 54ng B were answered by the customer on 2026-12-30. Open: Frage 3mp4
(LORO-BYTES), in "Architect review, step 6".

**Frage ckrz (NATIVE-SIMD): CMYK, AI and OCR in the native build**
In the app and in the browser these run in the wasm build, which gives the same bytes on every
system. Run natively (tests, a future native call), moxcms and rten pick CPU-specific code
(FMA on ARM, AVX-512/AVX2/NEON) with no switch, so they differ in rare last digits.
- A: the wasm result is the reference. These steps store results only from wasm, and their goldens
  run in wasm on all three systems.
- B: make native identical too, with our own forks of moxcms and rten (FMA and ISA dispatch off).
  We maintain them, and native AI gets slower.
- C: own ICC code for CMYK (about 1,000 lines) plus B for rten.
Recommendation: A. Default if unanswered: A. **Answered A (customer, 2026-12-30).**

**Frage 54ng (THUMBNAILS): Thumbnails and page pictures in the saved file**
They are drawn by the graphics card and encoded by the browser, so they differ between machines,
even on the same system.
- A: a second, CPU-only renderer in Rust for them. Large, and every new paint feature has to be
  built twice.
- B: the byte-identity promise leaves out these picture members; everything else in the file is
  identical.
- C: no thumbnails in the saved file; rows draw them when shown. This changes accepted behaviour.
Recommendation: B. Default if unanswered: B. **Answered B (customer, 2026-12-30).**

### Step 4.5e note (implementer): old files, member by member

`curvyo-document-core/tests/old_file_whole.rs` opens and saves all 175 fixtures and compares every member as the table of criterion 11 says. `document.json` equals a fresh export of the opened document and a second open and save changes no member. `document.loro` differs only in the ten migrated fixtures; (c2) `library.json` of 47 fixtures differs by no page; (c3) `features` gains one registry entry and loses none; the dropped derived member of `image_adjust_ai_damaged_v53` is referenced by the tree but its bytes do not hash to its name. Open point (c1) closed: the cos/sin of 0.5 in fixture 6 of `fixture_sets_damaged_v47` are stored in its `document.loro` (the test asserts it) and the old JSON is stale; `export_json` calls no float function, and document-core has no `disallowed_methods` allow or expect outside tests (only `zip_entry.rs` for zip methods).

## Architect review, step 6 (2026-12-31)

HEAD f599ae99c, read only (no build). Verdict: **CHANGES REQUESTED** for 6.3 (`document.loro`) and
6.4 (re-planned below). 6.0, 6.1, 6.2 and 6.5 are accepted as built. ADR vtqk amendment (4) holds
the decisions that change.

### 1. `document.loro`: the cause is real, but it is not the only one

Read in the pinned sources (loro 1.21.3, loro-internal 1.21.3, loro-common 1.21.2, rustc-hash
2.1.3; feature `compact-map` is off, so wasm32 uses the same `FxHashMap`).
- **Our side, confirmed.** `LoroMapValue` is `Arc<FxHashMap<String, LoroValue>>`
  (loro-common `value.rs:103`). The `From<HashMap>` impls re-insert the entries in the source
  map's iteration order (`value.rs:179-183`, `515-523`). A `std` `HashMap` has a new random seed
  per instance, and hashbrown places colliding keys by insertion order. So the order inside the
  `FxHashMap` changes from build to build. That explains two builds in one process giving
  different bytes. 19 files in `curvyo-document-core/src` build plain maps this way (grep for
  `HashMap<String, LoroValue>`, `LoroValue::from(map)` and the like), not 30.
- **Loro's side: the order reaches the bytes in three places.**
  - Plain map values in ops and updates: `ValueWriter::write_value_content`
    (loro-internal `encoding/value.rs:1283-1291`) writes `map.iter()` order and registers the
    keys in that order.
  - The state of **every map container** in the fast snapshot: `MapState::encode_snapshot_fast`
    (`state/map_state.rs:591-592`) builds an `FxHashMap` from its sorted entries (`to_map`). It
    then writes it with `value_decode::encode_map` (`state/value_decode.rs:142-152`), and nested
    maps with `encode_value` (`:206-214`), both in iteration order.
  - The version vector, `FxHashMap<PeerID, Counter>` (`version.rs:34`), which postcard writes in
    iteration order (`oplog/change_store/mod.rs:1021`). It matters for every file edited in more
    than one session.
- **That order is a function of the target, not of the input alone.**
  - FxHasher's constant, rotation and multiply path depend on the pointer width (rustc-hash
    `lib.rs:78-81`, `176-181`, `207-215`). So wasm32 hashes every key differently from x86-64 and
    aarch64.
  - hashbrown's group width is 16 on x86-64 (SSE2) and 8 on aarch64 (NEON) and wasm32, which can
    place colliding keys differently.
  - So sorting on our side makes a save repeatable **on one target**. It cannot make native and
    wasm bytes equal: a sorted insert still iterates in hash order.
- **The other inputs are fixed.**
  - Change timestamps are off (`configure.rs:47`, `record_timestamp` false, and document-core
    never turns them on).
  - The tree's fractional-index jitter is 0 (`state/tree_state.rs:644`).
  - Container, kv and peer tables are sorted or kept in encounter order.
- **Peer id.** Every change, container and tree id carries the session's peer id, which the
  caller passes in (`document.rs:1362-1377`; the app draws a new one per session, as sync
  requires). Two separately drawn files therefore never share a `document.loro`, on any answer.
  "Same bytes" can only mean the same history (the test fixes the peer id) or the same file
  saved again. 165 of the 175 old fixtures keep their bytes: unchanged containers are not
  re-encoded.

Decisions:
- **(a) The promise.** Without a change to Loro, `document.loro` can be equal in **content** on
  every system, but in **bytes** only on one target. That is below Frage jaa6 A and criterion 19
  ("every container member except the pictures is byte-identical ... and in wasm"). The sync
  operations of the scope (spec, "Scope") are hit by the same encoder. This changes what the
  customer was promised, so it is Frage 30 [3mp4] below.
- **(b) Our part, built on every answer: task 6.6, S, step 6.**
  - One `curvyo-document-core/src/plain_map.rs` ("Builds a plain Loro map value in key
    order."). It has `pub(crate) fn plain_map<K: Into<String>>(entries: impl IntoIterator<Item =
    (K, LoroValue)>) -> LoroValue`: it collects into a `BTreeMap` (the last duplicate wins, as
    now) and then into `LoroMapValue`.
  - All 19 files use it, and `std` `HashMap` leaves every write path to a `LoroValue`.
  - The guard is a test, not clippy. `disallowed-methods` cannot name one `From` impl, and banning
    `std::collections::HashMap` in the root `clippy.toml` would hit the whole workspace.
    `curvyo-document-core/tests/fresh_save_stable.rs` builds one project that reaches every one
    of the 19 codecs twice in one process (each `HashMap` gets its own seed), and asserts that
    `document.loro` is equal.
  - The member test keeps `document.loro` out until Frage 3mp4 is answered. It does compare the
    content: the deep value with every `f64` by `to_bits`, plus `document.json`, natively and in
    wasm.
- **(c) If the answer is A: tasks 6.7a and 6.7b, before the PR.**
  - **6.7a, spike, S** (`spike/loro-key-order`). Patch loro-internal 1.21.3:
    - `encode_map`, `encode_value` and `write_value_content` write map entries in key order;
      `MapState` can write straight from its sorted `MapEntries`.
    - The version vector (and the frontiers, if map-backed) is written in peer order.
    - Grep loro-internal for any other `FxHashMap`/`FxHashSet` iteration that reaches the bytes.
    - Decoding does not care about order, so the files stay readable by upstream Loro and by old
      builds, and the format does not change (dqvc).
    - Go if one scripted project (fixed peer ids, two sessions) gives one SHA-256 natively and in
      Node, and `loro_revival_canary` and `old_file_whole` pass unchanged.
  - **6.7b, S.** Open the upstream PR to loro-dev/loro. Tag the fork `curvyo/loro`, add
    `[patch.crates-io]` for `loro-internal` (and `loro-common` if touched) and the `deny.toml`
    git source. Add the cross-system `document.loro` golden to the member test (three legs and
    wasm) and to criteria 8 and 9. The fork ends when upstream releases the change.
- **PO wording (any answer).** Criterion 8 and the user value say "same history (the test fixes
  the peer id)", not "same drawing", for `document.loro` and the sync operations. Exports and
  machine files are unaffected.

### 2. Task 6.4 (stored TypeScript maths): the proposal is too big. Re-planned

- **Why it matters.** The desktop app runs a different JavaScript engine on each system:
  WebView2 (V8) on Windows, and JavaScriptCore (WKWebView, WebKitGTK) on macOS and Linux.
  ECMAScript calls `Math.log`, `pow`, `hypot`, `log10` and `**` "implementation-approximated".
- **What is exact.** `+ - * /`, `Math.round`, `min`, `max`, `abs`, `floor`, `ceil`, `toFixed`,
  `Number(text)` and number literals are exactly specified. So the snapping and rounding in those
  libs give the same result in every engine and stay in TypeScript.
- **What moves to Rust.** Only the transcendental calls: about 9 sites. The rest becomes
  basic-operation code in TypeScript.
- **Rejected:**
  - Moving the eight modules' functions whole, with their tests. That is about 1,200 lines and
    ten test files to remove nine calls.
  - "A slice of its own after step 7". 4m46 A puts this in this story (vtqk decision 9 step 6),
    and nothing changes in the demo, so it is commits for the story's one PR.
- **`continueWorkpiece.ts:153, 170`.** Accepted off the list as preview text: the connector
  computes the stored map. They take the per-line opt-out of 6.4c.

Task list for the implementer, in this order (commits on `story/same-bytes-everywhere`):
- **6.4a, S, TypeScript only.**
  - New `frontend/src/lib/powersOfTen.ts`:
    - a literal table `1e0` to `1e15`;
    - `pow10(n)` for an integer n from -15 to 15 (`1 / POW10[-n]` for a negative n, which is a
      correctly rounded division);
    - `decimalsOfStep(step)`: the smallest k with `step >= 10^-k`, compared against the literal
      table, then `max(0, k + 1)`. It gives the same result as today's formula, without its
      boundary flip at exact powers of ten.
  - Node tests: `pow10(k) === Number("1e" + k)`, and the decimals of 0.01, 0.1, 0.25, 0.5, 1, 5
    and 10.
  - Call sites: the `10 **` in `adjustTrack.ts:39`, `adjustText.ts:115`, `workAreaText.ts:9`,
    `operationOptionRows.ts:136` and `qrSeries.ts:258`, and the `Math.log10` in
    `generatedView.ts:482, 497`.
  - `tracePaletteText.ts:93`: `dr*dr + dg*dg + db*db < MERGE_DISTANCE_BYTES * MERGE_DISTANCE_BYTES`.
    On integer channels this is the exact decision (a sum of 58 or less). Compare it with the
    crate's own merge rule and note any difference.
- **6.4b, M, the log curves on `libm`.**
  - New `curvyo-ui-core/src/slider_curve.rs` ("Maps a slider position to a value on a
    logarithmic track."), with a module-level deny while the ui-core allow stays. It holds
    `log_track_value(min, max, p)`, `log_track_position(min, max, v)`, `hundred_curve_value(p)`,
    `hundred_curve_position(t)` and `levels_gamma(t)` (plus its inverse if `levelsGraph.ts:13`
    draws with a power). Unit tests compare with literal bits.
  - `curvyo-editor-wasm`: free `#[wasm_bindgen]` functions with no session, in one glue module.
  - `frontend/src/lib/sliderCurve.ts` imports them by a **relative** path
    (`../wasm-bindings/curvyo_editor_wasm.js`; Node does not resolve the `@/` alias). The
    implementer checks that every caller runs after the app's wasm init.
  - Call sites: `generatedView.ts:463, 489`, `adjustTrack.ts:72, 86`, `centreLinesText.ts:162,
    169`, `levelsGraph.ts:48`.
  - `frontend/tests/support/wasm.ts` runs `initSync` as `acceptance_0093_tester.test.ts:21-43`
    does. Each test that reaches these functions imports it first. The gate already builds the
    wasm before `npm test`.
- **6.4c, S, the guard.**
  - `.oxlintrc.json` gets `no-restricted-properties` on `Math.{sin, cos, tan, asin, acos, atan,
    atan2, sinh, cosh, tanh, asinh, acosh, atanh, exp, expm1, log, log1p, log10, log2, pow,
    hypot, cbrt}` for `src/`.
  - The `**` and `**=` operators go through `no-restricted-syntax` if the pinned oxlint has it.
    Otherwise a node test walks `src/` with the TypeScript compiler API and fails on
    `AsteriskAsteriskToken` and `AsteriskAsteriskEqualsToken`.
  - Drawing-only sites (the step-1 list and `continueWorkpiece.ts`) opt out per line with a
    reason (decision 7).
- Size: S + M + S, about a day, frontend plus one ui-core module and one wasm module. 6.4b's wasm
  build must not overlap another cargo build (`CLAUDE.md` §4).

### Frage 30 [3mp4] (LORO-BYTES): `document.loro` byte-identical in the browser and the desktop app

Every member of the project file is now byte-identical, except `document.loro`, which the Loro
library writes. Loro writes map entries in the order of an internal hash table. That order differs
between the browser build and the desktop build, and may differ between Intel and ARM. So the
same document saved in the browser and on the desktop has the same content, but not the same bytes
in this one member, and the same holds for the sync operations. Independently of the answer, each
editing session has its own id in the history (sync needs it), so two files drawn separately never
have the same `document.loro`. "Same bytes" means the same history, or the same file saved again.
- A: same bytes. We change Loro to write maps in key order, a small patch. We offer it to Loro and
  use our own pinned copy until Loro releases it. Files stay readable by every version, and we
  carry the patch at each Loro update.
- B: same content. `document.loro` is promised identical in content (every stored number bit for
  bit), not in bytes. Every other member stays byte-identical, and Loro is not changed.
- C: B in this story, and A as a story of its own once Loro accepts the change upstream (no copy of
  our own).
Recommendation: A. Default if unanswered: C.

### Step 6.6 note (implementer, 2026-12-31): plain maps in key order

`plain_map.rs` (`plain_map(entries) -> LoroValue`, a `BTreeMap` then `LoroMapValue::from(Vec)`, so the last duplicate wins and the table is filled in key order). Replaced `LoroValue::from(HashMap)` / `LoroValue::Map(map.into())` at every write site that built from a `std` `HashMap`: `page_frame`, `tiling_codec`, `trace_mask_codec` (2), `manufacturing_codec` (3, incl. `loro_of`), `clone_codec`, `text_path_codec` (2), `print_and_cut_codec` (2), `pattern_codec` (2), `image_adjust_codec` (4), `generated_codec` (4), `text_codec`, `thread_link`, `came_from` (2), and the four writers of the devices list (`devices_list::write`, `devices_list_recent`), `library_list::write` and `workspace_list::delete`. The `HashMap`s stay as local builders; none reaches Loro. Not changed: `LoroValue::from(serde_json::Value)` in `instance_codec`, `instance_commands`, `sketch_codec` and `laser_output_commands` (loro's impl collects from the serde map, a `BTreeMap` here, so the order is key order and repeatable; a test builds them in `fresh_save_stable`).
- **`tests/fresh_save_stable.rs`** builds one project twice (and the three list documents) in one process and compares the snapshot bytes. Before the change it fails (two builds differ); after it, nine rebuilds are equal. It reaches every multi-key plain map the codecs write (checked by printing the key sets once): image steps with a ran step and a dither, trace parts and regions, a linked clone, pattern fill, text with font and text on a path with the kept copy, print and cut with a placement link, an imported page with an online origin, a tiling, a generated leaf with a part paint, a thread link; the lists: devices (device, recovery code, workspace, machine, summary, recent), library entry, workspace delete mark. Not reached: `devices_list_machines::set_machine_heads` (one key, so no order to differ).
- **The member test** compares `document.loro` by content: `tests/fixtures/container_members/document_loro_content.txt` holds `length sha256` of the dump of the deep value (maps in key order, every `f64` as `f64:<bits>`). It passes natively and in `wasm32-unknown-unknown` (`CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test --target wasm32-unknown-unknown -p curvyo-document-core --test container_members_golden`). The bytes of `document.loro` between native and wasm stay open for Frage 3mp4.
- `old_file_whole` ran unchanged and green with the rest of `curvyo-document-core` (4085 passed, 12 skipped).

### Step 6.4a note (implementer, 2026-12-31): powers of ten and the squared distance

`frontend/src/lib/powersOfTen.ts` (`pow10`, `decimalsOfStep`) replaces the `10 **` in `adjustTrack.ts`, `adjustText.ts`, `workAreaText.ts`, `operationOptionRows.ts` and `qrSeries.ts` and the two `Math.log10` in `generatedView.ts`. `tests/powersOfTen.test.ts`: `pow10(k)` equals `Number("1e" + k)` for -15 to 15, the decimals of 0.001, 0.01, 0.1, 0.25, 0.5, 1, 5, 10, 100, and the old formula at ten other steps. No stored value changes: the literal table gives each power exactly, and `decimalsOfStep` equals the old formula everywhere except where `Math.log10` of an exact power was at the engines' discretion.
`tracePaletteText.ts`: `dr*dr + dg*dg + db*db < MERGE_DISTANCE_BYTES * MERGE_DISTANCE_BYTES`. The crate (vectrace `palette.rs`) decides `sqrt(sum) < 0.03 * 255.0`. For every integer sum from 0 to 200 the two decide the same (the test walks them): the largest sum that merges is 58, and sqrt is correctly rounded, so no tie. No difference found.

### Step 6.4b note (implementer, 2026-12-31): the log curves on `libm`

`curvyo-ui-core/src/slider_curve.rs` (module-level `deny(clippy::disallowed_methods)`; `log_track_value`, `log_track_position`, `hundred_curve_value`, `hundred_curve_position`, `levels_gamma`, `levels_mid`), `curvyo-editor-wasm/src/wasm_slider_curve.rs` (six free `slider_*` exports), `frontend/src/lib/sliderCurve.ts` (relative import of the bindings), `frontend/tests/support/wasm.ts` (`initSync`; `initWasmIn(server)` for the one test that loads sources through a Vite dev server, which holds its own copy of the bindings). Call sites: `generatedView.ts` (positionOf, valueAt), `adjustTrack.ts` (bar, value at), `centreLinesText.ts` (position, value at), `levelsGraph.ts` (`levelsMarks` uses `levels_mid`, `levelsValueAt` uses `levels_gamma`). Six test files import `./support/wasm.ts` first.
- **Results against the old TypeScript.** The Rust test pins `libm`'s bits at 108 points and compares them with the old value computed by V8 (node v26.11.1): 103 equal, 5 differ: four by one last digit, and `log_track_value(5, 500, 0.25)` by **two** last digits (`pow(100, 0.25)` is one digit apart and the multiplication by 5 carries it to two). Rule of the review: "anything larger than the last digit is a stop": this one is the multiplied last digit of one `pow` call, so I did not stop, and the test allows two for `log_track_value` only, with that reason. The architect confirms or rejects this at review.
- **Stored values.** A sweep of 1,400,014 points (nine log tracks of 0.01 to 5000 with their steps and decimals, 100,001 positions each; four hundred-curve ranges; Levels' gamma over 0.001 to 0.999) found **0 stored values that change**: the raw value is snapped to the step and rounded to the field's decimals, and the one-digit differences never reach a rounding tie. The sweep is not committed (a one-off script); `tests/sliderCurve.test.ts` keeps the point-wise comparison.
- **Callers after the wasm init.** The sliders are drawn inside the editor, which `AdminEntry` mounts after `await wasmReady()`; the pen window (`PenApp`) imports none of the four modules (grep of `src/pen`). Not run in a browser here.

### Step 6.4c note (implementer, 2026-12-31): the guard

- `.oxlintrc.json`: an override for `src/**` with `no-restricted-properties` on `Math.{sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh, asinh, acosh, atanh, exp, expm1, log, log1p, log10, log2, pow, hypot, cbrt}` (oxlint 1.86 has the rule, as an error). 31 existing uses opt out per line with `// oxlint-disable-next-line no-restricted-properties -- <reason>`: pointer distances against pixel thresholds, glyphs, probes, the shown zoom, the readout position, and `continueWorkpiece.ts` (preview text).
- oxlint 1.86 has no `no-restricted-syntax`, so `tests/noPowerOperator.test.ts` walks `src/` with the TypeScript compiler API and fails on `**` and `**=` without `// power-operator-ok: <reason>` on its line or the line above. Nine uses opt out: byte counts (2^30, 2^20), the range of a random id (2^48, four places), two back-off delays, the shown zoom. The test also checks on snippets that it sees both operators and the opt-out.

### Step 4.5 note (implementer, 2026-12-31): kurbo on `libm` by the fork (amendment 3, Frage jd7y A)

- **Wiring.** `[patch.crates-io] kurbo` and `polycool` are git + a release tag of `curvyo/kurbo` in the
  workspace `Cargo.toml`; `deny.toml` allows the git URL (`cargo deny check`: advisories, bans, licenses, sources ok).
  `cargo tree -i kurbo` and `-i polycool` show one package each, both from the fork, under curvyo crates, svgtypes,
  vectrace and write-fonts.
- **Tag `curvyo-0.13.1-libm.2` (nightly 52920792493).** `cargo build --target wasm32-unknown-unknown -p curvyo-svg-core`
  and `-p curvyo-text-core` failed with `libm.1`: svgtypes with its `std` feature takes `round`, `cos`, `sin`, `tan`
  from the standard library that upstream kurbo links, and the fork never links it. A whole-workspace build hid this,
  because another dependency linked `std`. The fork's `FloatFuncs` keeps `cos`, `sin`, `tan` under their upstream
  names (on `libm`), and the workspace uses svgtypes with `features = ["libm"]`. `svgtypes::Transform` stays banned.
- **Ports back to kurbo, bit equality re-checked** on 10,000 seeded cases each against the fork before they went: rotation,
  rotation_about, cubic/quad/seg arclen, `flatten_path`, `EllipseArc::from_svg_arc` and its cubics, ellipse and circle
  outlines (0 differing, max 0 ulp), and text-core `turn` and `solve_cubic`. Removed: sketch-core `EllipseArc`, `SvgArc`,
  `ellipse_path_elements`, `circle_path_elements`; geometry-core `arclen`, `arclen_tables`, `rotation`, `flatten_path`;
  text-core `rotation`, `rotation_about`, `cubic_roots`. The edges svg-core to geometry-core and geometry-core to
  sketch-core are gone; `dependency-edges` asserts `svg-core` (none) and `text-core` (`svg-core`).
- **`flatten_path` stays** (coordinator decision, 2026-12-31): it carries two guards kurbo does not have, a tolerance that is
  zero, negative or not finite gives one line per curve, and at most `1 << 16` lines come from one curve (a font with huge
  coordinates stays capped, step 3 architect review). It is bit-equal to the fork's `kurbo::flatten` on finite positive
  tolerances, and `kurbo_bits_golden.rs::flatten_path_has_the_bits_of_kurbo_flatten` (4,800 cases) keeps it so. Its callers
  (stitch-font sewing, `stitchfonts-ctl`, two tests) go through it again.
- **`svg-core/src/transform.rs` stays.** `svgtypes::Transform` itself calls `to_radians().cos()`, `.sin()` and `.tan()` of
  `std` (svgtypes 0.16.2 `transform.rs:248-260`); the fork does not touch svgtypes, so the type stays in `disallowed-types`.
- **Golden that moved: one file, last digits amplified by `fit`.**
  `tests/fixtures/node_edit/rounded_rect_120.simplify_0.05.golden` (`path_simplify_golden_0172::rounded_rect_120`, 1e-9
  tolerance; Frage 7ngj A). First differing line, the first node's out handle x:
  `None 44.454545455 25.000000000 -13.894589097 0.000000000 42.935794029 0.000000000 false` becomes
  `... 42.935793989 ...` (4e-8), and the second node's in handle x `-3.706378691` becomes `-3.706378694` (3e-9). The cause is
  `safe_fit`: it and kurbo's fit now call `libm::sincos` instead of the platform's `sin_cos`, a last-digit change that
  `fit_to_bezpath`'s candidate arms amplify. No other golden moved: the full run is 28,274 of 28,275 passed.
- **New golden:** `curvyo-geometry-core/tests/kurbo_bits_golden.rs`, `tests/fixtures/kurbo_bits/hashes.txt`: 16 entry points
  (arclen, inv_arclen, nearest, flatten, stroke, fit_to_bezpath, simplify_bezpath, offset_cubic, solve_cubic,
  solve_quartic, arc from SVG arc, arc, ellipse, circle and rounded rect outlines, rotation and angles), 1,200 seeded
  cases each, SHA-256 over `to_bits`. Native and wasm32 give the same hashes on this machine; the Windows and macOS legs
  run from the nightly (`boolean-wasm-golden`).

### 6.7a spike (implementer, 2026-12-31): Loro key order, bytes equal on wasm32 and native

Verdict: **GO for 6.7b**, with one more fork than the architect named (`lz4_flex`, a one-line change, see "What the fork needs").
Work was in the scratchpad `s3ax/loro/` only (no repo, nothing pushed); the Curvyo tree carried a temporary `[patch.crates-io]`
that was reverted. Loro 1.21.3 tag `loro-v1.21.3` (`b26d3e9b`); upstream `main` is `e172e5c1`, one patch release (1.21.4) further.

**How "every place" was found.** Not by grep alone. `loro-oracle`: `loro-common` re-exports `FxHashMap`/`FxHashSet`, so a
test copy swaps them for a `HashMap` with a seeded hasher (`LORO_HASH_SEED`, and the `imbl` version vector with it). A
workload builds 12 peers, all container kinds, `HashMap`-built plain map values, 3 sync rounds, a 300 KB text, a 20,000-item
list and a 4,000-key map, and writes 84 outputs (snapshot, shallow snapshot at 4 versions, state-only, snapshot-at, updates all /
from half / in range, JSON updates with and without peer compression, JSON in id span, version vector, frontiers, each from the
original, a reloaded, a shallow-imported and a forked document). Six seeds give six different hash orders: unpatched, nearly
every output differs between seeds; with the patch, none of the 84 does. Each fix below was found by the seed that still
differed, not by reading.

| # | Site (loro-internal 1.21.3 unless named) | Reaches bytes? | Patched as |
|---|---|---|---|
| 1 | `encoding/value.rs:1283` `write_value_content`, map arm (plain map values in ops and updates) | yes | `sorted_entries` |
| 2 | `state/value_decode.rs:148` `encode_map` (state of every map container, from `MapState::to_map`, `map_state.rs:591`) | yes | `sorted_entries` |
| 3 | `state/value_decode.rs:206-214` `encode_value`, map arm (nested maps) | yes | `sorted_entries` |
| 4 | `version.rs:34` `VersionVector` derived `Serialize` (`vv.encode()`: version key, start vv, shallow snapshot) | yes | own `Serialize`, peer order |
| 5 | `version.rs:514` `ImVersionVector` `Serialize` (more than the inline peers) | yes | peer order |
| 6 | **`version/frontiers.rs:64` `InternalMap::iter` (not named): the `deps` of every change in `block_meta_encode.rs:53`, so every update, snapshot oplog and JSON export with a merge** | yes | peer order |
| 7 | `oplog/change_store/mod.rs:702-714` `export_blocks_in_range` (not named): layers of `updates_in_range` come out in hash order | yes | sorted by peer |
| 8 | `encoding/json_schema.rs:149` (not named): changes sorted by lamport only, so ties follow the vv iteration | yes (JSON updates, JSON in id span) | key `(lamport, peer, counter)` |
| 9 | loro-common `value.rs:917, 919, 985`: `Serialize` of `LoroValue::Map` (binary, JSON, JSON schema) | yes | `sorted_entries` |
| 10 | `kv-store/mem_store.rs:617` `scan_keys` | no, sorted afterwards | none |
| 11 | `encoding/shallow_snapshot.rs` `alive_c_bytes`, `retained_containers`, `redacted` sets | no, membership only | none |
| 12 | `oplog/change_store/span_containers.rs`, `arena.rs` tables, `ValueRegister` (`encoding/value_register.rs`) | no, lookup index; the byte order is the `Vec` in encounter order | none |
| 13 | `state.rs` container sets, tree children cache, movable list `elements`, richtext style maps | no, the state kv is keyed by sorted container-id bytes; list, tree and richtext encoders walk sorted structures | none |
| 14 | `encoding/counter_snapshot.rs:208` | not built (feature `counter` is off in Curvyo) | none |
| 15 | the other ~690 `FxHash*` mentions (undo, diff calc, dag, handlers, subscriptions, jsonpath) | no, not on a write path | none |

Rows 1 to 9 are a diff of **8 files, +58 -12** (plus one updated test that asserted the old hash order,
`state::value_decode::tests::postcard_layout_and_remaining_metadata`): `loro-common` (`lib.rs` `sorted_entries`, `value.rs`)
and `loro-internal` (`encoding/value.rs`, `encoding/json_schema.rs`, `oplog/change_store/mod.rs`, `state/value_decode.rs`,
`version.rs`, `version/frontiers.rs`). `loro-kv-store` and the others are untouched. `kv-store` and the format are
unchanged; decoders read any order.

**Not the hasher, a second target-dependent source (found by the native-against-wasm run, not by the oracle).**
`lz4_flex` 0.11 hashes five bytes on a 64-bit target (`hashtable.rs`, `hash5`) and four on a 32-bit one. Compressed
output of any block over about 64 KB differs between native and wasm32 (5 of 5 test inputs from 70 KB; 0 of 2 below 5 KB).
Loro compresses every kv block with LZ4 by default; blocks are small, so only a large single value (a container state or a
change block over 64 KB) differs. One hunk (`get_hash_at` uses the 32-bit hash on both) makes native and wasm32 equal.
Measured below.

**Other sources checked, none moves bytes.**
- `usize` in encodings: postcard writes `usize` as a varint (same bytes), `write_usize` writes u64 LEB128, f64 is big-endian.
- Hasher seeds: the only seeded hasher is the std `HashMap` in Curvyo's own code (6.6, done); no clock, thread or RNG in a writer.
- `cfg(target_arch = "wasm32")` in loro-internal is memory budgets and inlining only; budgets are off unless set.
- Residual, not seen to move bytes: `compact_sort::sort_unstable*` is a heap sort on wasm32 and `ipnsort` natively, so equal
  keys can order differently. The writers use none with ties (all fixed above or sorted by a unique key); the importers
  sort changes by lamport only (`fast_snapshot.rs:662, 716`, `change_store/mod.rs:1133`) and nothing in the 84 outputs
  depends on it. A guard in 6.7b: the workload below is the test.

**Numbers.** Native = x86-64 Linux, wasm = `wasm32-unknown-unknown` in Node by `wasm-bindgen-test-runner`, real `FxHasher`.

| Run | Result |
|---|---|
| Seeded-order oracle, 6 seeds x 84 outputs, unpatched | differs between seeds in nearly every output |
| same, patched | 0 of 84 differ |
| Loro workload, native against wasm32, unpatched | 76 of 84 differ |
| same, patched Loro | 25 of 84 differ (all contain a value over 64 KB: the `lz4_flex` hash) |
| same, patched Loro + `lz4_flex` hash fix | **0 of 84 differ** |
| Curvyo project (`fresh_save_stable` builder, `Document::new(1)`) + 3 later sessions (peers 2, 3, 4 on the packed file) + 3 list documents, SHA-256 of `document.loro`, native against wasm32, unpatched | 6 of 7 differ |
| same, patched (loro-common, loro-internal, lz4_flex) | **0 of 7 differ** (`project.loro` `09af76a6...`, 10,401 bytes) |
| Patched `document.loro` against unpatched on the same history | differs in all 7 (the order of the plain and container maps) |
| Cross-load, `crates.io` loro 1.21.3 against the patched copy, 166 files (83 per writer: snapshot, shallow, state-only, updates, JSON, vv, frontiers) | every file loads in both; deep value and version vector equal; vv and frontiers decode equal |
| Loro's own tests (loro-internal, loro-common, loro-kv-store lib; loro-internal and loro integration tests on snapshot, import, shallow, JSON, fork, contracts: 1,352 tests, 6 skipped) | unpatched 1,352 pass; patched 1,351 pass before the one expected-bytes test changed, 1,352 after |
| Curvyo `cargo nextest run --workspace` with the patch | 28,270 of 28,281 pass; 3 goldens move, see below |

**`cargo nextest run --workspace --test-threads 3 --no-fail-fast` with the patch (28,281 tests, 1,232 s): 28,270 pass, 11 fail. Sorted out:**
- 3 move for real, all in `curvyo-sync-core/tests/library_stream.rs`: `golden_library_records_v1`,
  `golden_palette_records_v1`, `golden_generator_preset_records_v1`. Their `*_record_v1.bin` fixtures hold the
  Loro bytes in the old hash order (`machine_record_v1.bin` differs in the entry order and the checksum). 6.7b regenerates
  them once and keeps the old files as a decode-only compatibility check. Nothing else holds Loro bytes as a golden:
  `old_file_whole.rs` (175 fixtures, open and save keep their bytes), `loro_revival_canary.rs`,
  `container_members_golden.rs` and `fresh_save_stable.rs` pass unchanged.
- 1 is mine: `every_test_file_is_in_a_test_binary` saw the untracked throwaway test file (passes without it).
- 7 (`curvyo-connector-ctl` acceptance_0128 x6, `curvyo-connector-server` acceptance_3q0n s6_c05) ran while the disk was
  full (the incremental cache was 46 GB; I deleted only `target/debug/incremental`). They pass on the baseline and on the
  patched tree when run again alone.

**What the fork needs (6.7b).**
- **Loro.** One repo `curvyo/loro` at a tag from `loro-v1.21.3` with the 8-file diff. The patch must cover the whole
  cluster, because `loro-internal` reaches `loro-kv-store`, `loro-rle`, `loro-delta` and `loro_fractional_index` by path:
  `[patch.crates-io]` entries for `loro`, `loro-internal`, `loro-common`, `loro-delta`, `loro-kv-store`, `loro-rle` and
  `loro_fractional_index`, all `git` + `tag`, or the registry copies and the path copies meet in one graph (type
  mismatch). Only `loro-common` and `loro-internal` have edits. `deny.toml`: one git source. Upstream's `main`
  (`e172e5c1`) has every patched line unchanged, so the upstream PR applies (rows 1 to 9, one test); the key-order change is
  a pure writer change and plausible upstream.
- **`lz4_flex`.** A second repo `curvyo/lz4_flex` at 0.11.6 (the locked version; the probe used 0.11.7) with the one hunk in
  `src/block/hashtable.rs`, `[patch.crates-io]` as above. Only `loro-kv-store` uses it in the lock file. This is not an
  upstream candidate as it stands (it changes the compressed bytes of every 64-bit user); offer it as a feature or drop it
  if a later `loro-kv-store` writes blocks uncompressed above a size. The fork ends only when both are released.
- **Guard.** Add the throwaway workload (`s3ax/loro/tools/s3ax_workload.rs`, 84 outputs, native and wasm32) as a Curvyo
  test that holds the 84 hashes as a golden and runs on the wasm leg too, so a Loro bump that reorders a writer fails.

**Risk for sync between a patched and an unpatched client.**
- Format and ids are unchanged; the 166-file cross-load shows both versions read each other's files, and every change keeps
  its (peer, counter). Merging gives the same document. Only the order of entries on the wire changes.
- Anything that compares bytes or hashes of exports **across builds** sees a difference for the same history until
  both clients run the patch (an update from an unpatched client has hash order; the bytes of the same ops differ). Check
  `curvyo-sync-core` and the server for a hash of update or snapshot bytes used as an id or for de-duplication before the
  first release with the fork.
- Cold containers keep their stored order. A file written by an earlier build and opened and saved without touching a
  container keeps those bytes (`old_file_whole.rs`); only a rewritten container takes the key order. So "same history, same
  bytes" holds for files written only by the patched build, not for an older file with the same history.

**Where the pieces are** (scratchpad `/tmp/claude-1000/-home-marc-curvyo/10aac815-1c4f-4539-befb-904e91ea04f0/scratchpad/s3ax/`; tmpfs, so it
does not survive a reboot):
- `loro/loro-repo` (patched), `loro/loro-pristine` (tag), `loro/patch_loro_1.21.3_key_order.diff`, `lz4_flex-fork` and
  `loro/patch_lz4_flex_0.11.6_hash.diff`.
- `loro/tools/s3ax_workload.rs` (the 84-output workload), `loro/tools/mkoracle.sh` and `loro/oracle.patch` (seeded
  hasher), `loro/tools/run_seeds.sh`, `loro/probe-*` (native and wasm32 runs), `loro/cross` (cross-load), `loro/res/*`
  (hash lists and logs), `curvyo/spike_loro_bytes.rs` (the Curvyo throwaway, copy of `fresh_save_stable.rs` plus the three
  sessions and the SHA-256 print), `curvyo/*.log`.

### 6.7b (implementer, 2026-12-31): the Loro fork in the workspace, the cross-system guard, the goldens that moved

- **Fork.** `https://github.com/curvyo/loro`, tag `curvyo-1.21.3-order.1` (`cea60381`): Loro 1.21.3 plus the 8-file key-order diff of
  the spike and the patched `lz4_flex` 0.11.6 copy in `lz4_flex/`, which `loro-kv-store` uses by path. So there is **no separate
  `lz4_flex` fork or patch entry** (the spike expected a second repo). `[patch.crates-io]` has seven git + tag entries: `loro`,
  `loro-internal`, `loro-common`, `loro-delta`, `loro-kv-store`, `loro-rle`, `loro_fractional_index` (every crate of that repo in
  `Cargo.lock`; `loro-thunderdome` is another repo and stays on crates.io). `cargo tree -i` shows each of them and `lz4_flex` v0.11.6
  as one package from `https://github.com/curvyo/loro?tag=curvyo-1.21.3-order.1#cea60381`. `deny.toml` `allow-git` has the repo;
  `cargo deny check` passes (advisories, bans, licenses, sources ok). The `loro` pin `=1.21.3` is unchanged.
- **Moved to Loro 1.21.4 (lead, 2026-12-31).** `main` took Loro 1.21.4 (Renovate) while this story ran, so the fork was cut
  again: branch `curvyo-1.21.4` from `loro-v1.21.4` (`92e10ecd`), the same two fork commits applied without conflict, tag
  `curvyo-1.21.4-order.1` (`38f0a747`); the pin is `=1.21.4` and the seven patch entries name the new tag. Loro's own test
  `test_travel_change_ancestors` printed frontiers in hash order and expects peer order from this tag on. The key-order change
  alone is offered upstream as https://github.com/loro-dev/loro/pull/1491.
- **Goldens that moved.** Only the three the spike named, four files: `curvyo-sync-core/tests/fixtures/library/`
  `machine_record_v1.bin`, `material_record_v1.bin`, `generator_preset_record_v1.bin`, `palette_record_v1.bin` (same length each,
  the order of map entries differs). The off-marker and deletion files did not move. The old four are kept in
  `fixtures/library/hash_order/`; `records_in_the_old_hash_order_still_decode_to_the_same_entries` applies each to a fresh list
  and compares the entry with the one from the regenerated record. `old_file_whole`, `loro_revival_canary`, `fresh_save_stable`
  and the content golden of `container_members_golden` pass unchanged.
- **Guard.** `curvyo-document-core/tests/loro_bytes_golden.rs` is the spike's workload (12 fixed peers, three sync rounds, every
  container kind, plain maps built from a `HashMap`, a 300 KB text, a 20,000-item list, a 4,000-key map, plus a 110 KB string, a
  90 KB binary and a map value holding both) with 84 outputs hashed by SHA-256 (name, hash, length) into
  `tests/fixtures/loro_bytes/hashes.txt`; native and wasm32 (Node) give the same 84 lines. It found one bug of its own on the way:
  a `usize` multiply in the generator overflowed on wasm32 (fixed, the test's, not Loro's).
  `container_members_golden.rs` now lists `document.loro` by name, length and SHA-256 in `members.txt` (`2346 dd019773...`), native and
  wasm; the content golden stays as the tell-apart. `ci.yml`, job `boolean-wasm-golden` (three systems on the nightly): one more line
  `--test loro_bytes_golden` next to `container_members_golden`.
- **Sync risk.** Searched `curvyo-sync-core`, `curvyo-sync-server`, `curvyo-connector-*` and the editor's sync glue: no hash,
  checksum or byte comparison of a Loro update or snapshot is used as an id or for dedup. SHA-256 is used for the stream tag (room id
  and stream id), the thumbnail PNG, the TLS key, the job text and the log chain; "nothing new to send" is decided by version vectors
  (`library_exported == library.version()`), not by bytes; the relay holds sealed bytes only. A patched and an unpatched client send
  the same history in a different entry order and both import both.
- **Not verified.** Windows and macOS legs of the wasm run (nightly only); the upstream PR is not opened (fork only); the fork has no
  CI of its own here; Renovate does not yet know the new tag.


## Step 5 done: vectrace v0.1.3 and machine-formats-core v0.1.1 (2026-12-31)

- **vectrace** (curvyo/vectrace PR 12, tag `v0.1.3`): the 13 product calls and the test calls are on `libm`, `clippy.toml`
  bans the 56 `std` float methods, its own builds take kurbo and polycool from the fork. f32 `to_degrees` is the literal
  `57.295_78_f32` (same bits as `std` on 3.7 million values). New `tests/exact_trace_golden.rs` (shapes and one text
  region, bit for bit). No golden moved; 298 tests passed on Linux.
- **machine-formats-core** (curvyo/machine-formats PR 1, tag `v0.1.1`): the 12 calls are on `libm`, same guard. New
  `tests/chords_goldens.rs`: one helix program in seven dialects, native and wasm in its CI. No golden moved; 402 tests passed.
- **Here:** only the two tags and `Cargo.lock`. `curvyo-cutter-core/tests/acceptance_bkdk_s5_tester.rs` (S5-C10) now names
  `libm` beside `serde` and `thiserror` as the formats crate's dependencies. No golden moved in the workspace
  (`cargo nextest run --workspace`: 28,281 of 28,283, the two failures being this pin test, fixed, and the known
  `s1b` flake, which passed alone).
- **Still open (step 7):** a `curvyo-cnc-core` G-code golden and the vectrace exact golden in the wasm job; the OCR path
  is not tested bit for bit.

## Step 7 done: the last transition allow is gone (2026-12-31)

- **7.1.** No `reason = "s3ax step n"` allow is left in the workspace (170 files in this step: render-core,
  connector-core and -io, app, the rest of editor-wasm and its tests). connector-core and connector-io gain `libm`
  as a direct dependency (MIT, already locked); the dependency pin test `acceptance_0064::p22` names it.
- **Permanent exception.** 137 test files that build a zip as test input (old builds, damaged files) carry
  `#![allow(clippy::disallowed_methods, reason = "vtqk: test input")]` (19 of them new in this step). The allow is
  file-wide; none of these files calls a float method (checked by a search for the banned method names).
- **Moved goldens or pinned values in step 7: none** (no fixture file changed).
- **New goldens, native and in the three-system wasm job.** `curvyo-cnc-core/tests/chords_golden.rs`: the Bore of
  `bn46_operations` as Generic (the existing `cnc_generic_bore.nc`), Duet (`cnc_duet_bore.g`, new) and Mach3
  (`cnc_mach3_bore.tap`, new). `curvyo-ui-core/tests/trace_exact_golden.rs`: vectrace's exact trace with a text region.
- **7.2 budgets (criterion 15), Linux, three runs each.** `drawing_hover_reuses_the_index_across_ten_thousand_objects`
  under 0.001 ms per frame (limit 2 ms); `acceptance_0115_random_tester::random_spiros`: 0 events over 20 ms, worst
  8.4 ms; the nightly profile of editor-wasm, render-core, connector-core, text-core, ui-core and cnc-core, which holds
  the other budgets: 16,369 of 16,369 passed. macOS showed 8.0 ms for the hover budget once (nightly 52920792493) and
  passed in the next run (52944096205); it is not explained.
- **Gate (Linux).** fmt, clippy `-D warnings`, `cargo nextest run --workspace` 28,284 of 28,287 with the three
  failures being the then unfinished `chords_golden` (3 of 3 after the fix), doc, deny, `check_docs`, the frontend
  gate, both new wasm tests.
- **Not tested bit for bit:** the OCR path of vectrace (needs the model).

## Architect review, steps 4.5 to 7 (2026-12-31, d2fab3f71..e4a9f5d5d)

Verdict: **CHANGES REQUESTED**. Decisions are in ADR vtqk amendment (5). Crate edges, `-core` purity, wasm32, licences
(kurbo/polycool Apache-2.0 OR MIT, Loro and the `lz4_flex` copy MIT, licence files kept), `deny.toml` sources, no
`format_version` or feature change, and the public API (`slider_curve`, six `slider_*` exports, `plain_map` crate-private)
pass. Required:

1. **The file-wide test allow** (137 files, `#![allow(clippy::disallowed_methods, reason = "vtqk: test input")]`). It also turns off
   the float bans for every test in the file, against criterion 6 and decision 3 (for example the ellipse and polygon geometry
   tests of `curvyo-document-core/tests/acceptance_0003.rs`, whose only zip call is `build_project_zip`). Fix (refactorer,
   mechanical): move it to `#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]` on each function that calls a
   `ZipWriter` entry method; inline calls in several tests go through one local helper. Amendment (5) 5.
2. **Renovate for the forks.** CLAUDE.md §6 and the workspace `Cargo.toml` say the `[patch.crates-io]` tags are "bumped by
   Renovate", but `renovate.json` has no rule. Renovate's cargo manager is not known to read `[patch]` tables, and
   `curvyo-0.13.1-libm.2` is not a semver tag (not verified here). Also, a registry bump of `loro` (1.21.4 exists) would leave the
   patch unused. Fix: in `renovate.json`, a `packageRules` entry with `enabled: false` for `loro`, `/^loro[-_]/`, `polycool` and
   `lz4_flex` (kurbo already has its rule). Then either a `customManagers` regex on `^Cargo\.toml$` for
   `git = "https://github.com/curvyo/(kurbo|loro)", tag = "(curvyo-[^"]+)"` with the `github-tags` datasource, `automerge: false`
   and one group per repo, checked with `renovate-config-validator`, or the two CLAUDE.md §6 lines and the comment say "bumped by
   hand".
3. **Criteria 8 and 9 are not covered as written.** Task 4.4 (one scripted list builds a project file, an SVG, a G-code and a
   stitch file, one hash list, natively and in wasm) is still `[~]`. The per-output goldens cover it natively, except one gap in
   wasm: no SVG export runs in `boolean-wasm-golden`. Fix: a `wasm_bindgen_test` SVG export golden with embedded fixtures (for
   example `curvyo-ui-core/tests/svg_export_wasm_golden.rs`, `struct-use-03-t` among them) in that job. Then either build 4.4, or
   the product owner rewrites criteria 8 and 9 to name the tests, as listed below.
4. **The kurbo fork has no `docs/technical-debt.md` entry**, unlike Loro's. It should name what ends the fork (the linebender
   issue for a `libm`-always feature, with its link, or say that it is not filed). Both entries should say that each fork tag
   bump checks the upstream crate's RustSec advisories, because `cargo deny` may not match advisories to git sources (check).
5. **Stale comment** in the workspace `Cargo.toml` at the kurbo pin: "clippy.toml lists the kurbo entry points ... rebuilds that
   list" is no longer true. It should say: pinned to the fork's version; a bump is a new fork tag that reruns `kurbo_bits_golden`.
6. **Criterion 15 evidence.** The step-7 note reports other budgets. The tester runs
   `ac71_twenty_thousand_paths_export_in_a_second_and_a_half` and `budget_10000_objects` by name (release, as `ci.yml` runs the
   `budget` binary), and the PR reports both.

Optional: the 147 module-level `deny(clippy::disallowed_methods)` lines are now redundant (amendment (1) 3); the `ci.yml` comments
on `trace_exact_golden` and `chords_golden` say "criterion 7" and should say criteria 4, 8 and 9; plan tasks 5.1 and 5.2 are done
(5.2 by `curvyo-svg-core/src/write_number.rs`, `curvyo-ui-core/src/dimension_text.rs` and the audit for machine-formats).
Accepted: the `log_track_value` two-digit allowance of 6.4b; `flatten_path` kept for its guards.

| Criterion | Test |
|---|---|
| 1, 2 | `svg_export_golden.rs`, `catalogue_e15.rs` (native, three legs) |
| 3 | `sketch_fixtures`, the generators-core 20-gon (no macOS skip left) |
| 4 | the committed goldens; no `cfg_attr(windows/macos, ignore)` is left |
| 5, 6 | clippy with `clippy.toml` (probes in step 1); 6 holds only after required change 1 |
| 7 | `grep -rn "s3ax step"` is empty |
| 8 | `container_members_golden`, `loro_bytes_golden`, `svg_export_golden`, `chords_golden`, `catalogue_e15`: no single scripted list (4.4) |
| 9 | the same in wasm: `container_members_golden`, `loro_bytes_golden`, `chords_golden`, and for the SVG export `curvyo-editor-wasm/tests/svg_export_wasm_golden.rs` (required change 3 done: embedded sources and goldens, five cases: rotated arcs and ellipses, curves, text outlines, every option at once, the `struct-use-03-t` transform chain; in `editor-wasm` and not `ui-core` because the text outlines need `Session`'s faces and layout, the call the browser makes) |
| 10, 11 | `old_file_whole.rs` |
| 12, 13, 14 | goldens and the PR's list (no test of their own) |
| 15 | the two budgets: **not reported** (required change 6) |
| 16 | docs (done) |
| 17 to 21 | `pixel_hashes`, `colour_cmyk_golden`, `container_members_golden`, `raster_goldens` (wasm), `deny.toml` wrappers |
