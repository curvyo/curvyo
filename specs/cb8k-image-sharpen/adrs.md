# ADRs for cb8k Optimise for laser (Laser grey, Laser (auto))

Architect, 2026-12-15, for `specification.md` as of 2026-12-15 (Fragen e91p A, c7cm A, 8cv8 A, gkxq B). Everything is a **(Proposal)** unless it quotes a criterion, an ADR or a customer answer.

**No new numbered ADR.** There is no new crate, no new dependency, no trait, no `unsafe` and no `format_version` change. Fragen e91p and gkxq carry the customer's consent to the new step kind and the new preset value. The implementer writes the amendment paragraphs at the end into ADRs 0073 and 0072 as dated sections, with their index rows.

**This feature builds on:**
- ADR 0073 §1 to §10: pipeline, presets, memory, budgets.
- ADR 0072 §1 and §5: registers and damage.
- ADR dqvc with `docs/guides/format-features.md`.
- ADRs 0075 to 0077: Remove background, its consent and its stored mask, reused unchanged.
- ADR 0068 §6: the same bytes on native and wasm32.

## L1. Laser grey: one square window, one colour term with a combined sign

**Options.**
- Color2Gray: a global solve, too slow.
- GEGL c2g: random samples, so it needs a seed, and flat areas get grain.
- Decolorize and Lu-Xu-Jia: global linear maps, which leave one blind direction in the colour plane.
- **Chosen:** a local term in the manner of Smith 2008. Its magnitude is the 2D colour difference, so no hue is blind. Its sign is decided mainly by luminance, so order is kept.

**Planes**, red, green and blue composited over white as `channels()` does:
- `Y`, the base grey: `luminance()`, or `channel_mix_grey()` with the folded weights (L2).
- `A = 2(R − G)` and `B = R + G − 2B`. Each has weights that sum to 0, so a neutral pixel gives 0.

**Window.** One square box of half-width `r = round_px(radius)`, with clamped edges and `N = (2r + 1)²`. It reaches exactly Radius, so `r = 0` is the identity. `gauss_blur` (three boxes at a sigma) reaches about 3 x Radius and would break criterion 6, so the window is new code: running sums.

**Per pixel, in exact `i64`:**
- `dY = N·Y − ΣY`, `dA = N·A − ΣA`, `dB = N·B − ΣB`.
- `M = hi + 3·lo / 8`, where `hi` and `lo` are the larger and smaller of `|dA|` and `|dB|`.
- `T = contrast_pct · M / 200`.
- `s` is the first non-zero of `sign(40·dY + dA + dB)`, `sign(dA)`, `sign(dB)`. The term `dA + dB` is the fixed axis `3R − G − 2B`, warm colours lighter.
- The output is `Y` when `s = 0` or `T ≤ |dY|`. Otherwise it is `clamp((2(ΣY + s·T) + N).div_euclid(2N))`.

**Why the sign uses a factor 40.** `dY`, `dA` and `dB` all scale with the share of the window that lies across the edge. Every comparison above is therefore a ratio, and all pixels of a straight edge band take the same branch, so bands are monotone. The factor 40 lets a brightness step of 40 levels beat the largest axis difference (1,530), which gives criterion 7. A brightness step under about 20 levels can be overruled by the axis: a nearly isoluminant pair is signed by its colour.

**Guarantees by construction:**
- At 0 %, `T = 0`. On a neutral picture, `A = B = 0`. In both cases the output is `Y`.
- `Y` is made by today's `grey_of` and `mixed_grey`, including the whole-picture neutral rule. So criterion 4 holds byte for byte, and both cases are explicit skips as well.
- More than `r` from any edge, every difference is 0, so the output is exactly `Y` (criterion 6).

**Integer prototype of exactly these formulas.** `r = 4`, a straight edge, the band is 1 to 4 px, mean greys. These are step 0's expected values.

| pair (luminance) | 60 % | 30 % | 100 % | needed |
|---|---|---|---|---|
| (255,0,0)/(0,76,0) (54/54) | 114.8/8.8 → **106** | 60 | 152 | 40 |
| (220,60,60)/(60,107,60) (94/94) | 132/56 → **76** | 38 | 125 | 40 |
| (0,0,255)/(19,19,0) (18/18) | 0/63.8 → **64** | 38 | 94 | 30 |
| (200,0,200)/(0,72,72) (57/57) | 106/14 → **92** | 50 | 134 | 30 |
| (255,0,0)/(0,80,0) (54/57) | 116/10 → 106, red lighter | 60 | 153 | monotone |
| (255,0,0)/(0,132,0) (54/94), axis against brightness | 10/152, order kept | 31/117 | 3/196 | crit. 7 |
| (255,0,0)/white (54/255) | unchanged | unchanged | 26/255 | crit. 7 |

The red/green row at 60 % is `78 103 127 151 | 0 0 5 30`.

On the `0135` photo golden the step changes nothing, because its colour cast is uniform. On a worst case of random 8 px colour blocks it changes greys by 19 on average at 60 % and by 35 at 90 % (R2).

## L2. Where it sits: Laser grey is the grey turn

**Resolution, laser-core `pixel_steps`.** When the tone band holds an enabled Laser grey:
- It runs before every tone step except Channel mix and Denoise. A list stored otherwise is run with it moved up (stable), as ADR 0073 §3 does for lists out of zone order. The UI keeps its arrows above Levels.
- No Channel mix runs. The first enabled Channel mix gives its weights as the `base`, and the first Channel mix is also the one that turns the picture grey today.

This gives `PixelStep::LaserGrey { radius: SubPx, contrast_pct: u8, base: Option<[i16; 3]> }`, where `None` means `luminance()`.

**Runner, image-core `adjust_run.rs`.**
- Laser grey is not per channel, so it becomes `first_grey`.
- The index-0 shortcut `Planes::Grey(of_rgba)` excludes it.
- `advance` does not switch planes for it. Its `LaserGreyRun` reads the three channel planes and writes a new grey plane a band of rows at a time (criterion 15), then the planes become `Grey(out)`.
- On a grey plane it is the identity.

**New module** `adjust_laser_grey.rs`. Its doc: "The Laser grey step: a grey of three channel planes that keeps local colour differences as grey differences."
- For each output row, the box sums of the entering and the leaving row are rebuilt from the channels.
- Column sums are `3 × width` `i64`.
- About 12 work units per pixel, calibrated in step 0.

**Memory.**
- The run holds the RGBA source, three channel planes, the output plane and O(width) sums: **8 x pixels, 2 x the working image**, the same as today's grey turn.
- `step_bytes` counts 8 x at the grey turn **including index 0**. Today a Channel mix at index 0 is counted at 6 x, wrongly; fix it in the same change.

## L3. Colour check and kind of picture (criteria 9, 18)

**Statistics in image-core `adjust_analysis.rs`.**
- `Analysis` gains `chroma: Histogram`, 256 bins of `max − min` of R, G and B over white. It is filled in the same full-picture pass that makes the grey plane (every pixel, at most 20 ms at 4 Mpx). `of_plane` leaves every count in bin 0.
- `Histogram::otsu_classes() -> Option<(level, (w0, sum0), (w1, sum1))>` returns `None` when one class is empty, as for a single spike.

**Thresholds in laser-core**, new `image_picture_kind.rs`, next to the preset table (ADR 0073 option A). All integer:
- **Coloured:** `100 · Σ_{c>20} chroma[c] > total`.
- **Two-tone:** all three must hold:
  - `otsu_classes` is `Some`.
  - The two classes are more than 48 levels apart: `sum1·w0 − sum0·w1 > 48·w0·w1`.
  - `10·near ≥ 9·total`, where a bin `g` is near when `|g·w0 − sum0| ≤ 24·w0` or `|g·w1 − sum1| ≤ 24·w1`.
- **Two-tone kinds:** Line art when `5·w0 < total`, else Black and white.
- **Otherwise:** Graphics when the **16 fullest of 64 bins 4 levels wide** hold at least 80 %, else Photo.

**Run on the goldens:**

| picture | result | why |
|---|---|---|
| `photo` | Photo | 64 % in 16 bins |
| `graphic` | Graphics | 100 % in 16 bins |
| `pen` | Line art | 100 % near, dark class 8.5 % |
| stamp stand-in | Black and white | dark class 40 % |
| isoluminant red/green | Graphics | one spike |
| 54/57 red/green | Graphics | classes only 3 levels apart |

- The spec's "16 fullest bins" of one grey each gives `graphic` **Photo** (57.7 %). Its flat areas carry ±3 levels of noise, hence the 4-level bins.
- Red text on a green field of the same or nearly the same brightness therefore gets Graphics: Ordered dither plus Laser grey. It is never given a 50 % Threshold, which would burn both fills black.
- The histogram is the luminance one. Using the Laser grey output would be a cycle, because the radius depends on the kind.

## L4. Presets and Laser (auto)

- `Preset::LaserAuto` (`laser_auto`) comes first in `ALL`.
- `Preset::resolve(self, &Analysis)` returns the preset of the detected kind, and returns every other preset unchanged. `derive`, the derived line and `dither_edits` use the resolved preset.
- `pick_preset` and the import of criterion 27 take an `Analysis` from `analysis_after_with`, the cache's own path. The import pays for it once, at most 175 ms at 4 Mpx.
- `derive` puts `ManualStep::LaserGrey` after Denoise and before Levels, on coloured pictures only, with criterion 9's numbers.
- Field specs: `radius_um` 50 to 20,000 and `contrast_pct` 0 to 100. Defaults are 4 x Interval and 60.
- If `image_preset.rs` (442 lines) passes 500, the Levels helpers move to `image_preset_levels.rs`.

## L5. Format: two features, level Readonly

| name | v | level | `used` (document-core `features_used.rs`, raw keys) |
|---|---|---|---|
| `image.laser_grey` | 1 | Readonly | an image, or a clone with `own_adjustments`, whose `image_adjustments` holds an entry of kind `"laser_grey"`, enabled or not |
| `image.preset_laser_auto` | 1 | Readonly | an image, or a clone with `own_adjustments`, with `image_preset` set to `"laser_auto"`, grid cells included |

**Why Readonly.** An older build keeps the unknown kind or value, does not run it and counts it in the check line (ADR 0072 §5). It can show the picture, and in view only it burns nothing (Frage c53f, default B). dqvc says "lowest true level", and a skipped new kind is "readonly at least", as with `embroidery.lettering`. **If Frage c53f is answered A or C, both features become Required before the first release.**

**Goldens.**
- `curvyo-document-core/tests/fixtures/image_laser_grey_v1.curvyo` and `image_preset_laser_auto_v1.curvyo`, each with the reading-without-key test.
- `curvyo-image-core/tests/fixtures/adjust/laser_grey_isoluminant.png` and `laser_grey_patches.png`, each with its input.

Every new import lists `image.preset_laser_auto` (criterion 27). That is harmless while nothing is released.

## L6. The Remove background switch is a view of the stack

- The switch is `on` exactly when the picture holds an enabled `remove_background` step (ui-core, next to `image_adjust_ai.rs`). There is no register, no feature and no new step.
- **Turning it on:**
  1. Check `ModelState`.
  2. If the model is missing, show the existing `consent_line` (ADR 0076). Nothing is written before Download, so Cancel leaves no undo step.
  3. Write one step "Edit adjustments" that adds the step or switches it on.
  4. Run it as the Run button does: its own step "Run Remove background" (ADR 0077).
- **Turning it off** is `set_enabled(false)`. The stored mask is kept.
- No preset derives an AI step (ADR 0073 §5 holds). Make editable keeps the mask step, because it sits in the mask band.

## L7. Risks and step 0

**Risks.**
- **R1. Sign speckle.** Where the luminance is nearly flat and the colour difference runs almost across the axis, the sign can flip from pixel to pixel in noise. On a hue wheel with ±8 noise the greys move by 2.8 on average.
- **R2. Busy colourful pictures change a lot** (19 to 35 greys). The `0135` photo golden passes criterion 7 trivially.
- **R3. Shape limits.** One side clips near black (the blue/yellow pair). The square window gives a different ramp on diagonals, so criterion 6 is measured in Chebyshev distance.
- **R4. Levels clipping.** A preset's Levels reads the luminance histogram and may clip the new greys.
- **R5. Cost of the new default.** Every new picture is adjusted, which means an analysis at import and pressure on the 320 MiB cache limit.
- **R6. The feature level** depends on Frage c53f.

**Step 0**, before wiring the presets. Record the results in `plan.md`.
- (a) The module, with unit tests that reproduce the L1 table and its row.
- (b) Thread CPU time at 4 Mpx with `r = 4` and `r = 40`, native and wasm, and the preview on a 2 Mpx mip. The limits are 300 ms and 100 ms.
- (c) The mean absolute difference at Photo 50 on a real colour photo. Use a self-made or CC0 one, checked in only if its licence is clean. The limit is 25.
- (d) The L3 table.
- (e) The dot densities of criterion 5 with Jarvis.

If a limit fails, tune only the factor 40, the 3/8 coefficient or the preset ranges, and tell the architect.

## For the PO (spec deltas)

- **Criteria 13 and 28:** the level is **Readonly**, not Required, and depends on Frage c53f. The goldens go to `curvyo-document-core/tests/fixtures/`.
- **Criterion 18:**
  - Two-tone also needs two non-empty Otsu classes more than 48 levels apart.
  - "16 fullest bins" means bins 4 greys wide. Otherwise `graphic` reads as Photo.
- **Criterion 6:** "more than Radius away" is measured in Chebyshev distance.
- **Criterion 4:** this holds for the step's own input. A stack of Channel mix, Denoise and Laser grey at 0 % runs Denoise on colour, because Channel mix is folded, so its bytes differ from today's Channel mix followed by Denoise on grey.

## Amendments (implementer, dated 2026-12-15)

**ADR 0073, "Laser grey and Laser (auto)" (spec cb8k):**
- **§1:** image-core gains `adjust_laser_grey.rs`. laser-core gains `image_picture_kind.rs` (and `image_preset_levels.rs` if needed).
- **§2:** `laser_grey` has `radius_um` (50 to 20,000) and `contrast_pct` (0 to 100).
- **§3:** Tone order is `channel_mix`, `denoise`, `laser_grey`, then the grey steps. An enabled Laser grey is the grey turn: resolution moves it up (stable) and folds the first enabled Channel mix into its `base`.
- **§4:** Laser grey as in cb8k L1. `Analysis` gains `chroma`, and `Histogram` gains `otsu_classes`.
- **§5:** Coloured pictures derive Laser grey. `LaserAuto` resolves to the detected kind (cb8k L3, L4). The pick and the import read an `Analysis`.
- **§9:** `step_bytes` counts the grey turn at index 0. Laser grey holds 2 x the working image.
- **§10:** Laser grey at most 300 ms at 4 Mpx. The stack at most 1.5 s. The analysis at most 25 ms more.

**ADR 0072, "cb8k":**
- **§1:** The kinds gain `laser_grey`, and `image_preset` gains `laser_auto`. They are written under the features `image.laser_grey` and `image.preset_laser_auto` (ADR dqvc), with no format number.
- **§5:** Unchanged.
