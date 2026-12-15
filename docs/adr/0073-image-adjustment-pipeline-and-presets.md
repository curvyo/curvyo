# ADR 0073: The image adjustment pipeline and the presets: integer pixel steps in `curvyo-image-core`, presets and Strength in `curvyo-laser-core`, one adjusted image per picture and Interval

**Status:** Accepted (PR #435, 2026-11-20; architect, 2026-11-19), amended 2026-11-20 (architect review of the slice 1 build: §4 Contours gain, §7 cache place and byte limits, §8 the pane, §9 skip by budget, slice 2 decisions; Frage 283 B: the Dither on the picture, section below; Fragen 284 B and 300 A: Lowest power and the tone fields stay the operation's). No customer decision needed (inside spec `0135`; no new crate, no new third-party dependency, no format beyond [ADR 0072](0072-image-adjustments-on-the-image-object.md)). Decisions marked **(Proposal)** are vetoable at the demo. Spec: [`0135`](../../specs/0135-image-optimisation/specification.md) criteria 3, 5 to 7, 11 to 21, 25 to 41, 54 to 56, 60. Builds on [ADR 0068](0068-raster-dot-values-and-dithering.md) §1 to §3 and §6 (the `laser-core → image-core` edge, the grey plane, determinism), [ADR 0069](0069-raster-rows-output-and-settings.md) §5, §9, §12 (preview, caches, the resumable build) and [ADR 0017](0017-image-nodes-and-embedded-assets.md) §4 (working image, `mip_level`).

**In plain words (for the customer).** The improvements are computed fresh from the original picture whenever they are needed, with whole numbers only, so every computer gets the same dots. A preset turns your Strength and the dot size of the operation into concrete steps; a picture used in two operations is improved once per dot size.

## Context

The adjusted image replaces the working image as the input of the dot values (spec criterion 19), must be byte-identical on native and wasm (17), must not be stored (18), and must keep the empty stack equal to `0123` byte for byte (1, 54). Presets depend on the Interval of the operation being evaluated (40, 60), so the same picture can have two adjusted images.

## Options

| Option | Why it won or lost |
|---|---|
| **A. Pixel steps and the picture analysis in `curvyo-image-core` (pixel units only); stored-field typing, presets, Strength and the mm-to-pixel resolution in `curvyo-laser-core` (chosen; the spec's Proposal)** | image-core stays a pure pixel crate with no Curvyo dependency (ADR 0017 §4) and no laser concept; the preset table names Dither modes and reads the Interval, both laser-core's (ADR 0068 option A). |
| B. Everything in image-core | It would need the `Dither` enum and the Interval of a laser operation in a decoder crate; ADR 0068 rejected the same move for dithering. |
| C. A new crate `curvyo-adjust-core` | One consumer chain (laser-core, read by ui-core); `CLAUDE.md` §5. |
| Gaussian blur by a kernel table | Cost grows with the radius (Local contrast reaches hundreds of pixels); **three box passes** cost the same at every radius and are integer by construction (chosen). |
| Non-local means for Denoise (the spec's Proposal) | About 20 billion operations on 4 Mpx with a 7 x 7 patch and a 21 x 21 search: more than ten times the 800 ms budget. **A 5 x 5 bilateral filter with integer weight tables** (chosen) keeps edges and fits. |
| Cache by object revision (the spec's wording) | Two clones, two operations at one Interval and an undo would recompute; **a content key** (chosen) shares them. |

## Decision

1. **Modules** (each under 500 lines, one-sentence doc comment).
   - `curvyo-image-core`: `adjust_plane.rs` (a grey plane of the picture), `adjust_blur.rs` (three-pass box blur), `adjust_tone.rs` (Levels, Curves and Channel mix as tables), `adjust_detail.rs` (Sharpen and Contours), `adjust_clahe.rs` (Local contrast), `adjust_denoise.rs` (the bilateral filter), `adjust_geometry.rs` (Crop and Resize), `adjust_mask.rs` (stored AI results applied, ADR 0077), `adjust_analysis.rs` (histogram, percentiles, median, Otsu level, noise estimate), `adjust_run.rs` (runs a list of `PixelStep`s). Its parameters are pixels and greys only: radii as a `SubPx(u32)` newtype in 1/16 pixel. New edge `image-core → libm` (workspace pin, in the lock file, as ADR 0068) for the 256-entry tables only.
   - `curvyo-laser-core`: `image_adjust_fields.rs` (the stored fields of each step with ranges and defaults; the frontend reads them from Rust, as ADR 0061 §5), `image_preset.rs` (the seven presets as data and the Strength mapping), `image_adjust_resolve.rs` (the effective pixel steps of one picture at one Interval), and `job_raster_screen.rs` (ADR 0074).
2. **Stored fields** (ADR 0072 §1; ranges of spec criterion 5): `crop` `left_pct top_pct width_pct height_pct`; `resize` `width_px`; `channel_mix` `red_pct green_pct blue_pct`; `levels` `black_pct white_pct gamma_centi`; `curves` `in_0..in_7`, `out_0..out_7` (`_pct`, present pairs are the points); `local_contrast` `radius_um amount_pct`; `contours` `width_um sensitivity_pct`; `sharpen` `radius_um amount_pct threshold_pct`; `denoise` `strength_pct detail_pct`; `remove_background` `softness_pct threshold_pct`; `upscale` `factor` (2 or 4); `ai_denoise` `strength_pct`. Radii in mm of the page are converted with the **pixel pitch** of the step's input (page length of one pixel along the image's longer page axis, as ADR 0068 §3; it changes after Crop, Resize and Upscale), `f64 + - * /` from integers, rounded to 1/16 pixel.
3. **Order.** Three zones: **geometry** (`crop`, `resize`, `upscale`, `ai_denoise`, in this fixed order), **tone** (`channel_mix`, `denoise`, `levels`, `curves`, `local_contrast`, `contours`, `sharpen`, in the stored order, which the maker may change), **mask** (`remove_background`, last). New steps are inserted at the spec's place (criterion 3). A list read out of zone order is run in zone order, stable (ADR 0072 §1). Before the first tone step other than Denoise the picture becomes grey; with no Channel mix that is ADR 0066 §4's `over_white_grey`, so a lone neutral step reproduces `0123`'s grey exactly. Steps before it run per channel on RGBA (alpha composited over white first, criterion 6). AI steps: at most one per kind (Proposal).
4. **Arithmetic** (criterion 17; every constant below is frozen by the goldens of criterion 54).
   - **Blur:** three separable box passes whose widths come from sigma by integer square root ("boxes for Gauss"), running sums in `u32`, each pass rounded half up.
   - **Levels:** `B, W` = round(255 · pct / 100); `x` = clamp(round((g − B) · 255 / (W − B))); then `round(255 · (x/255)^(1/γ))` with `libm::pow`, **the same Gamma convention as `0123` (ADR 0068 §4): above 1 lightens**. Curves: monotone cubic (Fritsch-Carlson) in `f64 + - * /` sampled to a 256-entry table. Channel mix: `clamp(round((r·R + g·G + b·B) / 100))`.
   - **Local contrast (CLAHE):** tiles of side 2 x radius (at least 8 px) from the top-left, 256-bin `u32` histograms, clip limit = mean bin count x (1 + Amount / 25) in exact fractions, the excess spread evenly over all 256 bins in exact fractions (amended 2026-11-20: whole-count clips and the remainder on the lowest bins turned flat pictures on small tiles white), per pixel the bilinear blend of the four tile tables in 1/256; Amount 0 is no step.
   - **Sharpen:** unsharp mask, `d = g − blur(g)`; unchanged where `100·|d| < threshold_pct · 255`, else `clamp(g + d · amount / 100)`, rounding half away from zero.
   - **Contours** (Frage 278 A; the spec's method confirmed): difference of two blurs at sigma = width / 2 and 1.6 x that; where the pixel is darker than its surroundings, `255 − clamp(d · (100 + 15 · sensitivity) / 100)`, a gain of 1 x to 16 x, else 255 (amended 2026-11-20: the build's gain; the old `(16 + 15 · s / 100) / 16` reached only 2 x, too faint for a pen line).
   - **Denoise:** 5 x 5 bilateral, a fixed integer spatial table (sigma 1.5 px), range weights `round(256 · exp(−Δ² / 2σr²))` for Δ 0 to 255 by `libm::exp` with σr = 4 + (100 − detail) · 0.6 greys, then `g + (f − g) · strength / 100`. Golden `denoise_bilateral` (the spec's `denoise_nlm`).
   - **Resize:** separable area average, source spans in 1/65536 pixel, integer weights, rounding half up. **Crop:** pixel rectangle `floor(left · w / 100)` to `ceil((left + width) · w / 100)`.
   - **Analysis** (criterion 39) on the box mip of at most 1 Mpx after the geometry zone, grey by `over_white_grey`: percentile, median, Otsu (between-class variance compared by cross-multiplication in `u128`, ties to the lower grey), **noise estimate** in tenths of a grey level = `(14826 · m + 3000) / 6000` with `m` the median absolute response of Immerkær's kernel `[1 −2 1; −2 4 −2; 1 −2 1]` (its response has six times the noise sigma, so this is 1.4826 x MAD / 6).
5. **Presets** (`image_preset.rs`; spec criteria 31 to 38 as data). The derived steps are **quantised to the stored field units before they run**, so Make editable writes exactly what ran and the dots before and after it are byte-identical (criterion 29). Clip p becomes Black at percentile p and White at 100 − p, each rounded to whole %. The median target is reached with **γ = ln(m′) / ln(t)** in the convention of decision 4 (`m′` the median after the Black/White stretch, `t` the target, both in 0..1; the spec writes the inverse ratio for the other convention, same result), `libm::log`, rounded to hundredths and clamped to 0.10 to 4.00; `m′` within one grey of 0 or 1 gives 1.00. Black and white aims at the Otsu level the same way. "k x Interval" fields use the evaluated Interval in µm (criterion 40). A preset reads no power, speed or material set.
6. **Effective steps** (`resolve(picture registers, interval, frame, stored results) -> Vec<PixelStep>`). Expert: the enabled manual steps. Another preset: the geometry and mask zones of the manual stack, plus the preset's derived tone steps in place of the manual tone steps (criterion 30). One resolution per (picture, Interval): each Image operation resolves with its own Interval (criterion 60); the Select view, the canvas look and Make editable use the first assigned Image operation in the Operations list order, else 0.10 mm. A clone resolves from its adjustment source (ADR 0072 §2) and its own operation's Interval (criterion 61). A manual stack without a preset resolves the same at every Interval, so its adjusted image is shared.
7. **Derived, cached by content** (criterion 18). Output `Adjusted::Rgba(Arc<WorkingImage>) | Adjusted::Grey(Arc<GreyPlane>)`. An empty resolution is `Rgba` of the **same `Arc`** as today, so the empty stack is byte-identical with `0123` and costs nothing. The cache sits in `curvyo-laser-core` (`image_adjust_cache.rs`, `PyramidCache`) behind the job's `PlanCache::pictures`, so the job, the Operations preview and the Before and after pane share it (amended 2026-11-20; it was planned in the session). It keys adjusted images by `AdjustKey { asset, level, steps: Vec<PixelStep> }` (stored results by their hash). The made pictures and the at most two half-done runs share one byte limit, 288 MiB for the job's cache, and the canvas look keeps its own cache of 32 MiB, so a session holds at most 320 MiB of adjustments in wasm (Proposal; amended 2026-11-20, it was 256 MiB of pictures with the runs uncounted); past it the least recently used pictures, then the least recently worked runs, are dropped. Only the looks the last frame drew wait to be made, the newest first; a look keeps the picture's alpha (the dots composite over white); the ADR 0068 §3 grey pyramid is keyed by `AdjustKey` instead of the asset hash, and the job fingerprint of ADR 0069 §9 gains it. Nothing derived enters the document or the history. An unreadable asset keeps the stack and the `0123` warning (criterion 21).
8. **Before and after** (criteria 11 to 13). The After pane draws the job's sweeps of that one item from the ADR 0069 §5 draw cache, so its dots are the Toolpath view's and the file's; Before draws the working image; both halves share one zoom and pan. The pane is a canvas2D copy of those pixels in the frontend (amended 2026-11-20: no second render-core viewport): both halves take the picture's placed size, 100 % is the document's 100 % (one dot is Interval mm wide at 96 px per inch), below one device pixel per picture pixel the copy is scaled down smoothly (area-averaged, as the canvas look), above it the dots are drawn pixelated. While a field or the Strength is held, the session resolves on the mip level that fits the pane, with pixel parameters scaled by 2^−n, and dithers only the visible part on the `k·I` preview grid of ADR 0069 §5; on release the ADR 0069 §12 resumable loop builds the exact sweeps.
9. **Memory** (criterion 56, confirmed by a different means). Each step transforms one owned buffer in place, with a ring of at most its kernel height in rows (blur, bilateral) or one table per tile (CLAHE); the run holds the source `Arc` plus one buffer, so peak memory is about 2 x the working image for an RGBA chain and 1.5 x once grey. No row-band streaming across steps (the CLAHE tiles and large blur radii need whole planes). A step is skipped by budget, not by a failed allocation (amended 2026-11-20): a run holds at most `RUN_BYTES` (160 MiB, Proposal); the first step whose `step_bytes` exceed it and every step after it are not run, the picture is what the steps before it made, and the group shows the memory line of criterion 56.
10. **Budgets** (criterion 55, thread CPU, native, `curvyo-editor-wasm/tests/cpu_time/`) **confirmed** as written: on 4 Mpx each of Channel mix, Levels, Curves, Crop, Resize at most 40 ms, Sharpen 120 ms, Local contrast 400 ms, Denoise 800 ms, the whole stack 1.2 s; analysis 150 ms; a Strength drag 100 ms on the reduced view; the reduced Before and after 100 ms on a 2 Mpx mip. The PR states the wasm numbers.
11. **wasm.** image-core and laser-core stay on the wasm32 list; no new third-party crate (`libm` is locked); the job stays pixel-free (`0029` criterion 39).

## Slice 2 decisions (architect, 2026-11-20)

These bind slice 2 (spec criteria 51 and 52 are slice 2); slice 1 keeps the recipe keys `picture` and `strength` and material record format 4 (ADR 0072 §6).

- a. **A picture-grid cell is its own image node tagged `grid_cell`**, not a clone of the picture: it is regenerated in place (ADR 0057 §1) and owns its registers.
- b. **Strength is a recipe axis**, regenerated into each cell's `image_strength` as derived data; a hand edit of a cell is overwritten by the next regeneration, as ADR 0057 decides for operations.
- c. **The Picture pick copies the asset and the registers into the cells**; the recipe keeps `picture: "selected"`, never the asset or a stack.
- d. **The slice-2 format bump is shared with Crop** (ADR 0072 §8), with no new `GridPart`. The job reads the cells through the per-operation Interval path of decision 6, like any picture.
- e. **A picked cell writes power, speed, passes and interval only** (ADR 0058 §2); a preset pick on the source picture does not change the grid's Dither.

## The Dither on the picture (architect, 2026-11-20, Frage 283 B)

[ADR 0072](0072-image-adjustments-on-the-image-object.md) "Amendment: the Dither on the picture" stores the dither in the picture's `image_dither`. For this ADR:

- **§5 presets.** `Preset::dither_edits(interval_um)` stays the preset's data; ui-core folds it into the picture's current `DitherSettings` at the pick, at the Interval of the first assigned Image operation (0.10 mm with none), and writes the register, never an operation. No derived step reads the dither, so the resolution of §6 is unchanged.
- **§6 resolution and the job.** `AdjustRegisters` gains `dither: DitherSettings`, read from the adjustment source A(c) with the other registers, so `LeafGeometry::Image::adjust` carries it into the job. A picture leaf dithers with `ImageSettings::with_dither(adjust.dither)` (the operation's tone fields and Lowest power with the picture's four dither fields: mode, Threshold, screen size and angle; Fragen 284 B and 300 A, ADR 0072 A10); a gradient leaf with the operation's settings. `RasterSettings` becomes per leaf (`raster_settings(numbers, geometry)` in `job_raster_items.rs`, through `leaf_image_settings` in `job_raster_plan.rs`), and its `image` an owned copy.
- **§7 caches.** `AdjustKey` stays the resolved steps only: a dither change re-dithers (new sweep key, since `raster_fingerprint` hashes the leaf's settings and its `adjust`) and never re-adjusts. Two pictures in one operation are two items, two keys and two ditherers, so each gives the dots it gives alone.
- **§8 Before and after.** The subject line names the picture's dither, not the operation's; the pane's reduced After goes through the same per-leaf plan.
- **Test grid** (slice 2 decision e): the grid's recipe `dither` is the Ramp cells' only (ADR 0072 A9).

## Amendment: Laser grey and Laser (auto) (implementer, 2026-12-15, spec cb8k)

From `specs/cb8k-image-sharpen/adrs.md` L1 to L5 (no new numbered ADR; Fragen e91p A, c7cm A, gkxq B):

- **§1:** image-core gains `adjust_laser_grey.rs`. laser-core gains `image_picture_kind.rs` and
  `image_preset_levels.rs` (the Levels helpers of `image_preset.rs`, which passed 500 lines).
- **§2:** `laser_grey` has `radius_um` (50 to 20,000) and `contrast_pct` (0 to 100); defaults 4 x the
  Interval and 60.
- **§3:** Tone order is `channel_mix`, `denoise`, `laser_grey`, then the grey steps. An enabled Laser grey is
  the grey turn: resolution moves it up (stable, before the first tone step that is not Denoise) and folds
  the first enabled Channel mix into its `base`; no Channel mix runs then.
- **§4:** Laser grey as in cb8k L1 (one square window of running sums, exact `i64`, no seed). `Analysis`
  gains `chroma`; `Histogram` gains `otsu_classes` with slice 2.
- **§5:** Coloured pictures (more than 1 % of pixels with a chroma above 20) derive Laser grey after Denoise.
  `LaserAuto` resolves to the detected kind (cb8k L3, L4; slice 2). The pick and the import read an
  `Analysis` (slice 2).
- **§9:** `step_bytes` counts the grey turn at index 0 when the step builds the grey from the channels
  (Channel mix, Laser grey). Laser grey holds 2 x the working image.
- **§10:** Laser grey at most 300 ms at 4 Mpx. The stack at most 1.5 s. The analysis at most 25 ms more.
- **Slice 2 (2026-12-15):** `picture_kind` reads the luminance histogram only (Otsu classes more than 48
  greys apart with 90 % near a mean: Line art under a 20 % dark class, else Black and white; else Graphics
  when the 16 fullest of 64 bins 4 greys wide hold 80 %, else Photo; about 3 µs). `Preset::LaserAuto` is
  first in `ALL` and `resolve`s to the preset of the kind in `derive`; the pick and the import on a laser
  page write the resolved preset's dither (`pick_preset_for`). Dot raster and Newspaper stay presets, shown
  only behind Expert. The Remove background toggle is a view of the stack (cb8k L6): no register, no
  preset derives an AI step (§5 holds).

## Consequences

- Every golden dot map of `0123` stays valid (empty stack); any change to a constant above changes the adjustment goldens and is reviewed as such.
- A picture in two operations at two Intervals costs two adjusted images and two grey pyramids in memory.
- The canvas shows the adjusted image of the first Image operation; on a drawing page with no operation it is the 0.10 mm resolution.
- The later trace story can take the same `Adjusted` as its input (spec Links); nothing here blocks it.
- For the PO: Levels Gamma uses the `0123` convention (criterion 32's formula is inverted to match); `denoise_nlm` becomes `denoise_bilateral`; criterion 56's row bands become decision 9's in-place rule with the same bound; the cache key is content, not revision.
