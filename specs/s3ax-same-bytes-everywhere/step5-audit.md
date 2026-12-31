# Step 5 audit: vectrace and machine-formats-core (architect, 2026-12-31)

Source read: the pinned tags as Cargo resolved them, `~/.cargo/git/checkouts/vectrace-*/63857a6`
(tag `v0.1.2`) and `~/.cargo/git/checkouts/machine-formats-*/94bd52f` (tag `v0.1.0`), and the kurbo
fork `~/.cargo/git/checkouts/kurbo-*/235e493` (tag `curvyo-0.13.1-libm.1`). I only read and grepped.
I built nothing and ran no tests. ADR vtqk, decisions 1, 2, 7 and 13 and amendment 3, apply.

## 1. Inexact float calls

Count: lines that match the right-hand column of ADR vtqk's table. `Vec2::hypot` (kurbo, `sqrt`
only, exact) is listed but not counted.

### vectrace v0.1.2, `src/` outside `#[cfg(test)]`: 13 calls (8 plat, 2 deg, 3 `powi`)

| File:line | Call | Type | Reaches |
|---|---|---|---|
| `text_pass.rs:27,29` | `hypot` ×2 in `grown()` | f64 | **Output.** The grown text quad becomes the mask and the traced text outlines |
| `ocr/read.rs:300` | `hypot` | f32 | **Output (OCR).** `TextLine::positions`, the character positions in mm |
| `ocr/detect.rs:187-188` | `atan2`, `cos`, `sin` | f32 | **Output (OCR).** The box direction `u`, then the line crop, then the text and positions |
| `ocr/detect.rs:192` | `to_degrees` | f32 | Decision (`level`) |
| `ocr/lines.rs:22` | `to_radians().sin()` | f32 | Decision (joins boxes into lines) |
| `raster.rs:84` | `powi(2)` | f64 | Decision (the Otsu threshold), which then decides the outlines |
| `shapes/hole_band.rs:112,217` | `powi(2)` ×2 | f64 | Decision (spread, which picks the best stroke) |

Not counted:
- `text_pass.rs:270,285,322` are `Vec2::hypot` (exact).
- vectrace already brings its own `+ - * /` `atan2`/`sin_cos` (`shapes/math.rs`) and
  `corner_cos` (`params.rs:304`). Shapes and corners are clean.
- ADR vtqk's Context gives 22 calls. That count included test-module lines and `Vec2::hypot`.
  The 13 above are the code that runs in the product.

In-source test modules (every target is banned, decision 1): about 20 lines in `corners.rs` (6),
`fit.rs` (2), `params.rs` (1), `line.rs` (1), `shapes/fit.rs` (2), `shapes/band.rs` (1),
`shapes/math.rs` (4) and `shapes/star.rs` (1).

`tests/`: 133 lines in 28 files. The largest are `common/quality/fixtures.rs` (17),
`acceptance_0025_slice2_tester.rs` (15), `acceptance_0025_tester.rs` (14),
`common/quality/scenes_more.rs` (13) and `acceptance_0089_sliceM_tester.rs` (11).

What the goldens in `tests/` depend on:
- The picture makers in `tests/goldens.rs` (`cos`, `sin`, `powi`) are in the `#[ignore]` writer, and
  the pictures are stored files. `goldens.json` is "exact on native", in vectrace's CI (Linux only).
- The quality scenes (`common/quality/*`) draw their input rasters at run time with `sin` and `cos`.
  Their metrics are compared within +25 % of `baseline.json`, which is not a byte golden.
- `ocr_reference.rs`, `turned.rs` and `reference.rs` measure angles and lengths of results. I did
  not check whether they compare exactly or within a tolerance.

### machine-formats-core v0.1.0, `src/`: 12 calls (11 plat, 1 `powi`)

The count matches the ADR. No test module and no file in `tests/` calls one of these functions.

| File:line | Call | Reaches |
|---|---|---|
| `gcode/chords.rs:30,31,32,42,54,55` | `hypot`, `atan2` ×2, `acos`, `cos`, `sin` | **Output: the G-code bytes.** These are the `G1` chord points and the chord count `n` of every arc written as chords: Generic (`ArcWords::Chords`) and the helical arcs of Duet, Mach3, Mach4, Smoothie, UCCNC and Masso (`FlatArcs`) |
| `gcode/program.rs:144,153` | `atan2`, `powi(2)` | `arc_length` and `Move::length_from`. Curvyo uses them in `cnc-core` `lengths()`, `editor-wasm` `view_json.rs:132` and `job.rs:117`, and in the preview in `cnc/arcs.rs:39`. By reading, these are display values, not stored ones |
| `embroidery/stitch.rs:67` | `hypot` | `StitchPoint::distance_mm` is public. Its only caller is its own test, and Curvyo `src/` has none |
| `gcode/canned.rs:33`, `gcode/canonical/from_cnc.rs:211` | `hypot` | Decision (new hole: more than 1e-6 away) |
| `gcode/canonical/to_cnc.rs:515` | `hypot` | Decision (`on_circle`, within 5 µm) |

`embroidery/thread_match.rs` already avoids platform maths: it uses a table and a Newton `cbrt`
with `+ - * /` only.

## 2. Other system-dependent sources

**machine-formats-core:**
- No `HashMap`/`HashSet`, threads, `cfg(target_*)`, clocks or zip.
- Every writer prints integers or integer micrometres: `gcode/text.rs::number` through
  `micrometres` (i64), `laser/numbers.rs::coordinate`, `plotter/cutcutgo.rs::number`, `dxf.rs:130`
  and `canonical/units.rs::spell`.
- The one float format is `design_space.rs`, `{:.3}` of `mm_of_um(i64)`. 0 µm prints `0.000`, never
  `-0.000`, and the page sides are positive.
- Feeds and power are `u32`/`u8`.
- So the `-0` part of decision 1 (plan task 5.2) passes for machine-formats by reading, and its own
  tests pin it (`text.rs:76`, `writer.rs:481`, `units.rs:113`).

**vectrace:**
- No `HashMap`/`HashSet`, threads or `cfg(target_*)` in `src/`.
- The noise and hash functions (`analysis.rs:203`, `picker.rs:397`, `filter.rs:149`,
  `palette.rs:229`, `select.rs:242`) work on `u32`, so the result does not depend on the width of
  `usize`.
- `units.rs:87` uses `mul_add`, which is exact (on wasm32 it is compiler-builtins' `fma`).
- The output is geometry, with no float text.
- `rten` 0.28 (OCR) uses `rayon` and `num_cpus`, picks SIMD widths and FMA at run time, and has its
  own vector maths (`rten-vecmath`). Under decision 13 that is outside the native promise: OCR is
  identical only in wasm. Curvyo's `deny.toml:220` already wraps it, and libm cannot fix it.
- The `rustix` time dev-dependency is used by tests only.

## 3. Dependencies that compute floats

**vectrace: kurbo and rten.** No image or font crate in `[dependencies]`; `image` is a
dev-dependency used for decoding.
- kurbo in `src/` is `Point`, `Vec2`, `BezPath`, `Shape::area` and `bounding_box`. All of these
  are `+ - * /` and `sqrt`.
- The inexact kurbo entry points (`Circle`, `Ellipse`, `RoundedRect`, `Affine::rotate`) appear only
  in tests (`shapes/fit.rs:254-299`).
- Inside Curvyo, `Cargo.lock` has a single `kurbo` (the fork, `235e493`), so vectrace already
  builds on the fork there.
- vectrace's own `Cargo.lock` takes crates.io kurbo 0.13.1, which uses `std` maths. The production
  bits do not depend on that, but its tests and its CI then run a different kurbo from Curvyo's.

**machine-formats-core:** only `serde` and `thiserror`. Nothing in it computes floats, and kurbo
is not needed.

**What each repo's CI needs:**
- Both repos: a `clippy.toml` with the 56 `f64::*`/`f32::*` entries of Curvyo's `clippy.toml`.
  Leave out the zip entries: zip is not a dependency, so those paths would not resolve.
- Both repos: `[lints.clippy] all = "deny"` already includes `disallowed_methods` (style group),
  and both CIs already run `cargo clippy --all-targets -- -D warnings`.
- vectrace only, **(Proposal)**:
  - `[patch.crates-io]` with kurbo and polycool at the fork tag, as in Curvyo. Dependents ignore
    a `[patch]`, so this only changes vectrace's own builds.
  - `deny.toml` `[sources] allow-git = ["https://github.com/curvyo/kurbo"]`.
- Both CIs are Linux only, so their goldens cannot prove cross-system bytes. Curvyo's nightly is
  the proof (section 5).

Side finding in Curvyo's `clippy.toml`: the `f32::ln` reason says `libm::log`. It should say
`libm::logf`. This is a one-word fix for step 7.

## 4. Task list

### Repo curvyo/vectrace

Branch `fix/libm-float-functions`, one PR, tag `v0.1.3`. Size: small to medium, about 170 lines,
mechanical.

1. `Cargo.toml`:
   - add `libm = { version = "0.2.16", default-features = false }`, normal dependency (Curvyo
     already locks libm 0.2.16, so no new package there);
   - add the `[patch.crates-io]` fork entry (Proposal);
   - bump the version to 0.1.3.
2. `deny.toml`: add the `allow-git` entry. Add `clippy.toml` (the float block above).
3. Changes in `src/`:
   - `text_pass.rs:27,29`: `libm::hypot(a, b)`.
   - `ocr/read.rs:300`: `libm::hypotf`, because the quad is f32 there (check the type).
   - `ocr/detect.rs:187`: `libm::atan2f`.
   - `ocr/detect.rs:188`: `libm::cosf` and `libm::sinf`.
   - `ocr/detect.rs:192`: `angle.abs() * (180.0 / PI)`.
   - `ocr/lines.rs:22`: `libm::sinf(SAME_DIRECTION_DEGREES * (PI / 180.0))`.
   - `raster.rs:84`, `shapes/hole_band.rs:112,217`: `d * d`.
4. The f32 `to_degrees` check: std multiplies by the literal `57.295_779_513_082_32_f32`. Check
   whether `180.0_f32 / PI` gives the same bits. If it does not, use std's literal. The value only
   feeds a decision, but the bits should still match.
5. The ~20 in-source test lines and the 133 lines in `tests/`, by decision 2:
   - `shapes/math.rs` tests: compare against `libm::atan2`/`libm::sincos` instead of std.
   - Test helpers with many calls (`common/quality/*`) may take a local `use libm::{sin, cos}`.
6. Goldens:
   - `goldens.json` is expected unchanged. `powi(2)` and `x * x` give the same bits, and `grown()`
     only reaches text regions.
   - The quality scene inputs move by an ulp, still within their +25 % guard.
   - The OCR reference positions may move in the last digits. Regenerate them only if they are
     compared exactly, and list each in the PR.
7. CHANGELOG, then the PR. Once CI is green: tag `v0.1.3`.

### Repo curvyo/machine-formats

Branch `fix/libm-float-functions`, one PR, tag `v0.1.1`. Size: small, 12 lines plus a guard.

1. `Cargo.toml`: add `libm = { version = "0.2.16", default-features = false }`. Its own lock
   already has 0.2.16. Bump the version to 0.1.1.
2. Add `clippy.toml` (the float block).
3. Changes:
   - `gcode/chords.rs`: `libm::hypot`, `libm::atan2` ×2, `libm::acos`, and `libm::cos` and
     `libm::sin` as two separate calls.
   - `gcode/program.rs:144`: `libm::atan2`. Line 153: `let s = r * sweep; s * s + dz * dz`.
   - `embroidery/stitch.rs:67`, `gcode/canned.rs:33`, `gcode/canonical/from_cnc.rs:211`,
     `gcode/canonical/to_cnc.rs:515`: `libm::hypot`.
4. Goldens: none expected to move. Coordinates are rounded to µm, so an ulp only shows at a
   half-µm tie. If a golden moves, it should be by 1 µm in one coordinate. More than that is a bug
   (decision 9).
5. CHANGELOG, then the PR. Once CI is green: tag `v0.1.1`.

### Curvyo

Commits on `story/same-bytes-everywhere`, no PR of their own.

1. Workspace `Cargo.toml`: tags `v0.1.3` and `v0.1.1`. Then
   `cargo update -p vectrace -p machine-formats-core`; the CI check for one copy in the lock still
   holds. `deny.toml` stays unchanged, because its `allow-git` already lists both repos.
2. Commit: `build(deps): vectrace v0.1.3 and machine-formats-core v0.1.1 compute on libm`.
3. Regenerate in the same commit any Curvyo golden that moves, and list it for the PR.
4. Mark plan tasks 5.1 and 5.2 done. Task 5.2 is answered for machine-formats by section 2 above.

## 5. Proof in Curvyo

### Existing coverage

The nightly native matrix (Ubuntu, Windows, macOS) runs every workspace test on all three
systems, including:
- `curvyo-cnc-core/tests/bn46_operations.rs`. Its `cnc_generic_bore.nc` is the only golden that
  goes through `chords.rs`.
- The GRBL, Duet and Generic goldens of cnc-core.
- The laser, cutter and embroidery writer goldens.
- `editor-wasm` `trace_shapes_tests.rs:374`, the shape sections of vectrace's golden pictures,
  bit for bit, natively.

In wasm, `boolean-wasm-golden` runs on 3 systems at night:
- `laser-core` `raster_goldens` (GRBL files);
- `embroidery-core` `dst_goldens` and `format_goldens`.

`frontend/tests/traceWasm.test.ts:186` compares the wasm shape sections bit for bit with the native
record, but on Ubuntu only (the frontend job).

### Missing

These are proposals for step 5 or 7:
1. **CNC G-code in wasm.** No cnc-core golden runs in wasm, yet the editor writes CNC jobs in wasm.
   - Add a small `wasm_bindgen_test` golden, for example `curvyo-cnc-core/tests/chords_golden.rs`,
     with fixtures read through `include_str!`. `bn46_operations` reads them with `std::fs` and
     cannot run in wasm.
   - Cover `cnc_generic_bore.nc` and one FlatArcs helix. A Duet or Mach3 bore golden does not
     exist yet: add one.
   - Add it to the `boolean-wasm-golden` list.
2. **Trace in wasm on Windows and macOS.** Add a `wasm_bindgen_test` trace golden in ui-core or
   editor-wasm to `boolean-wasm-golden`:
   - the shape sections of the golden pictures;
   - one picture with a text region, so that `grown()` runs.
3. **OCR in wasm** (decision 13 promises OCR only there). No test runs the reader in wasm on any
   system. It needs the model in Node, which makes it heavy. I recommend the nightly only, as an
   open item for the lead.

### Not verified

- Which vectrace tests compare exactly and which within a tolerance.
- Whether glibc and libm differ for these exact inputs, so whether any golden actually moves.
- That no golden in Curvyo moves after the bump. This needs the gate.
- The callers of `length_from` beyond the grep: I did not trace whether any of them reaches stored
  bytes.
