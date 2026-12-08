# Image sharpen: make a soft, blurry or low-resolution picture sharper before it is engraved or traced

Status: Draft (customer 2026-12-08: "es fehlt noch ein Modell, um ein Bild schaerfer zu machen"; approach not chosen, Fragen cb8k, 21e0 and rw1n below)
Priority: Should
Origin: Customer (follow-up of `0135-image-optimisation`, accepted as Done but "not optimal" on 2026-12-08). The approaches, numbers and the model class are **Proposals** of the product owner until the customer answers.

## User value

As a maker who engraves or traces photos that are soft, out of focus, shaken or small (a phone picture of a customer's pet, a scanned logo, a 600 px web image), I want one step that makes the picture sharper without halos, so that edges and fine detail survive the dither and the dots, and a trace finds clean outlines. Today I can only run an unsharp mask (a contrast boost along edges); it cannot bring back detail that the blur removed, and a strong setting rings (light and dark halos).

**Reference tools.** Photoshop (Smart Sharpen with Remove: Lens Blur or Motion Blur; Camera Shake Reduction), GIMP (Unsharp Mask, G'MIC deconvolution), darktable (Sharpen, Contrast equalizer, Diffuse or Sharpen with deconvolution presets), digiKam (Refocus, a deconvolution), Topaz Sharpen AI and Real-ESRGAN class models (learned deblur). LightBurn has only its Image Adjust sliders (no sharpen model). We do better by running on the device, keeping the result as a stored derived asset so a second machine burns the same dots (the mechanism of `0135` criteria 48 and 63), and never sending the picture anywhere.

## What exists (checked in the code, 2026-12-08)

- `0135` **Sharpen** step: an unsharp mask with Radius (mm, converted with the pixel pitch), Amount 0 to 500 % and Threshold; kind `sharpen` in the adjust stack (`curvyo-document-core/src/document.rs`, `curvyo-editor-wasm/src/session/image_adjust/`, golden `sharpen_unsharp`; budget 120 ms on 4 Mpx, criterion 55). Presets (Strength slider) use it with radius 1 x Interval.
- `0135` other steps: Denoise (bilateral), Local contrast (CLAHE), Contours, Levels, Curves, Channel mix, Crop, Resize, Remove background.
- `0135` slice 3 AI tools through `curvyo-imageai-core` (`rten`, ADR 0075; `models.toml`): **Upscale** (`realesr-animevideov3`), **AI denoise** (`ffdnet-color`), Remove background (`u2netp`). Models are never bundled, downloaded on demand with a pinned SHA-256 (ADR 0076, Frage 280 A), the raw output is stored in the project as a derived asset (ADR 0077, criterion 48), research-trained weights accepted with a permissive licence (Frage 281 A).
- Dither strip, Picture pick, Image set and test grids of `0123` and `0112` read the adjusted picture; nothing there needs to change.
- Trace (`vectrace`, ADR 0048) reads the picture's working image; whether it reads the adjusted stack is not part of this story unless Frage rw1n says so.

## What is missing

1. No step that restores detail lost to blur: the unsharp mask only raises local contrast, adds halos at high Amount and amplifies noise and JPEG blocks.
2. No learned sharpen or deblur model. Upscale makes more pixels but is trained for clean line art and video frames and does not target defocus or shake; AI denoise removes noise, not blur.
3. No measure of sharpness anywhere in the tests, so "sharper" is not testable.

## Words used below

- **Edge width:** the 10 % to 90 % rise distance, in pixels, of a step edge across the picture, measured on the synthetic test images of criterion 14 (slanted-edge method, ISO 12233 style, so it is also usable on a photo of a chart).
- **Overshoot:** the largest value beyond the edge's plateau after sharpening, in % of the step height (ringing).
- **Sharpen model / Deblur:** the new step; the name in the UI is a customer question (Frage 21e0).

## Candidate approaches (the customer decides, Frage cb8k below)

| | What | For | Against |
|---|---|---|---|
| **A** | Classic deterministic deblur in a `*-core` crate (`curvyo-image-core`): Richardson-Lucy or Wiener deconvolution with a Gaussian or disc point-spread function of a stated radius, a halo guard (clamp to the local min and max), and an optional noise guard. No model file, no download, no new crate, no new dependency. | Works offline at once, exact and byte-identical native and wasm32 (integer or fixed-order float code), fast (target under 1 s on 12 MP), nothing to licence. Fits `0135`'s "plain number fields" rule (Radius, Amount). | Needs the maker to tell the blur size (a field; an auto estimate is a Could); cannot invent detail; noise amplification needs the guard; weak on motion blur and heavy defocus. |
| **B** | A small learned sharpen or deblur model (an ONNX file run by the existing `curvyo-imageai-core` runtime, `rten`, wasm32). Weights are **not bundled** (Frage 280 A of `0135`): downloaded on demand from the pinned origin, SHA-256 pinned, stored result in the project (criterion 48 mechanism). Licence Apache-2.0, MIT, BSD or CC0 only; the architect lists name, licence, size and hash per model in an ADR extension of 0075 to 0077. | Best visible result on real blurry photos, handles defocus and mild shake without a radius field, same Run, progress, Cancel, "Out of date" and stored-result behaviour as the other AI steps (no new infrastructure). | Needs a model with a permissive licence and permissive training data (customer already accepted research-dataset training in Frage 281 A, but this model must be found and measured); a download (size target under 100 MB, Proposal); hallucinated texture is possible and must be bounded (criterion 11); runs only on Run, not live. |
| **C** | Both: A first (ships quickly, no download), B added as a second method of the same step ("Method": Classic or Model). | The maker gets a working step at once and the best quality later; one stack row, one stored-result path. | Two engines to maintain and to test; B waits for a model decision. |

**Recommendation: C, in two slices.** Slice 1: A, because it needs no decision on a model or a download, ships a measurable gain, and fixes the one weakness of today's Sharpen (halos). Slice 2: B, when a model passes the licence and measurement gates of criterion 12 and 13. If the customer wants only the model, B alone is possible, but then nothing is delivered until a model is found. Default if unanswered: **C**, slice 1 only is started.

## Acceptance criteria

All numbers are measured on the synthetic images of criterion 14 unless stated. "Step", "stack", "Strength", "Run", "Restore original", "stored result" and "Out of date" are as in `0135`. Criteria marked (B) belong to slice 2 and to approach B or C; the others to slice 1 (approaches A or C).

### The step

1. Given a selected image, then its Adjustments group offers a **Deblur** step (name and place: Frage 21e0, default as here) in the step list of `0135`, runnable on any picture; it is inserted in the pipeline after Denoise and before Local contrast (Proposal; a Deblur on a noisy picture works best after Denoise), every change is one undo step "Edit adjustments" (`0020`), it can be switched off, removed and moved like the other steps, and the existing **Sharpen** (unsharp mask) is unchanged.
2. Given the Classic method, then its fields are plain number fields with units, no sliders: **Blur radius** in mm of the page (0.05 to 5.00, two decimals; default the Interval of the raster item, as the Sharpen radius; converted to pixels with the pixel pitch), **Amount** 0 to 200 % (default 100; the mix between the input and the deconvolved result), **Noise guard** 0 to 100 % (default 30; higher keeps noise and JPEG blocks from being amplified). Out-of-range values are refused with the range in the message.
3. Given a picture with an alpha channel, then alpha is blended over white as in `0135` criterion 6 before the step; given a colour picture, then the step runs on luminance and puts the result back into the colours (no colour fringes; Proposal), unless the picture is already grey.
4. Given the Preset strip and Strength of `0135`, then no preset is changed by this story (presets keep their unsharp mask); Deblur is added by hand. Whether a preset such as "Photo, soft" may add it is an open improvement, not part of this story.

### Quality (measured)

5. Given a synthetic slanted-edge image (1,000 x 1,000 px, edge contrast 200 grey levels) blurred by a Gaussian of sigma 2.0 px, when Deblur Classic runs with Blur radius equal to the blur and Amount 100 %, then the **edge width** is at most **60 %** of the blurred image's edge width (a factor of 1.67 sharper), and the same on a disc blur of radius 3 px.
6. Given the same images, then the **overshoot** is at most **3 %** of the step height at Amount 100 % (the existing Sharpen at Amount 300 % is the counter-example: above 10 %; the test records both numbers).
7. Given a flat grey patch with Gaussian noise of standard deviation 4 grey levels, then after Deblur with Noise guard 30 % its standard deviation is at most **1.5 x** the input's (Sharpen at Amount 300 % exceeds 3 x; recorded).
8. Given an already sharp picture (a 1-px-wide step edge, no blur), then Deblur with Amount 100 % leaves the edge width within 0.3 px and the overshoot at most 3 %; flat areas and pure black or white stay unchanged (no change greater than 1 grey level).
9. Given Amount 0 %, then the output equals the input byte for byte (the step does nothing, no error).

### Determinism, undo, preview, budget

10. Given the Classic method, then the result is **byte-identical** native and `wasm32-unknown-unknown` for the golden inputs (fixed operation order, no threads-dependent sums; test in `curvyo-image-core/tests` run on both, CI as the other `*-core` wasm checks), and the same input gives the same bytes on every run.
11. (B) Given the Model method, then it is bounded: the step's Strength-like field **Amount** 0 to 100 % blends the model output with the step input in integer arithmetic (as AI denoise, `0135` criterion 47); at Amount 100 % the overshoot is at most **6 %** and no output pixel differs from the input's local 5 x 5 range by more than 12 % of the range (a hallucination bound; Proposal numbers, tuned on the test images).
12. (B) Given the model, then it has a permissive licence (Apache-2.0, MIT, BSD, CC0; not research-only or non-commercial weights), the architect lists name, licence, size, SHA-256 and training data in an ADR (extending 0075 to 0077, `cargo deny` for any new runtime dependency; none is expected because `rten` is already in), the file is **at most 100 MB** (Proposal), is downloaded only on the first Run after the consent line of `0135` criterion 63, integrity-checked per criterion 64, and nothing about the picture leaves the machine, no account, no telemetry.
13. (B) Given a 1 MP input, then the model Run completes within **30 s** thread CPU time on the build host with CPU only (Proposal, as the Upscale target in `0135` criterion 50), with progress and Cancel; the result is stored as a derived asset (`0135` criterion 48), the dots burn identically on a machine without the model and offline, and a changed upstream marks the step "Out of date" as for the other AI steps. On the synthetic images of criterion 14 it reaches an edge width of at most **60 %** of the blurred image's (as criterion 5) and the SSIM against the unblurred original at least **0.05** above the blurred image's.
14. Given the test images, then they are generated by code in `curvyo-image-core/tests` (slanted edge, Gaussian and disc blur, noise patch, sharp step) with the edge-width and overshoot measures as test helpers, plus golden PNGs in `curvyo-image-core/tests/fixtures/adjust/` (`deblur_gauss2`, `deblur_disc3`, `deblur_sharp_input`) per `CLAUDE.md` §5.
15. Given a 12 MP picture (4,000 x 3,000), then Deblur Classic runs within **2.0 s** thread CPU time natively and **6 s** in wasm32 (budget tests in `curvyo-editor-wasm/tests/cpu_time/`, never wall time; Proposal numbers, the architect confirms), in place with at most 2 x the working image in memory (`0135` criterion 56), and a 4 MP picture in at most 0.7 s native.
16. Given the editor, then the preview shows the picture before and after (the **Before and after** toggle of `0135`), the Classic method updates the preview within 500 ms for a 4 MP picture after a field change (it may run on the reduced preview image with the same code, and the full result is what burns), and "Restore original" and undo remove the step's effect completely.

### Interplay and limits

17. Given the step is in a stack, then the stack's cache, the "Out of date" rule, copy and paste of adjustments, linked clones, Duplicate and the project file behave exactly as for the other steps of `0135`; the new step kind is one new value of the step `kind` register and needs a `format_version` increase only if the step list is a closed enum in the format (the architect says; an older build refuses the file as "saved by a newer version").
18. Given a document with a Deblur step opened in a build without it, then the file is refused as "saved by a newer version" and nothing is cut with the step missing.
19. Given the UI, then it follows `docs/design-system.md` and the customer rules (plain number fields, symbol-only buttons with tooltip and accessible name, no invented colours, no hint labels); the ux-engineer writes the notes before Ready.
20. Given the docs, then `docs/requirements.md` gets the R-MFG-LASER line (image preparation includes sharpen), `docs/design-system.md` the row of the step, and (B) the ADR extension of criterion 12.

## Questions for the customer

Frage 1 [cb8k] (SHARPEN-APPROACH): Which way to a sharper picture?
- A: classic deconvolution in the core, no model file.
- B: a learned sharpen model, downloaded on demand like the other AI tools.
- C: both, classic first, model second.
Recommendation: C. Default if unanswered: C, slice 1 (the classic step) is built, the model waits for your answer.

Frage 2 [21e0] (SHARPEN-NAME): What is the step called, and does it replace today's Sharpen?
- A: new step "Deblur" beside the unchanged Sharpen (this spec).
- B: one step "Sharpen" with a Method field (Unsharp mask, Deblur, Model); the old fields stay under the first method.
- C: new step "Sharpen+" or another name.
Recommendation: A (a plain second step; nothing existing changes, nothing to migrate). Default if unanswered: A.

Frage 3 [rw1n] (SHARPEN-TRACE): Should a sharper picture also feed the trace?
- A: engraving only (the adjusted picture as `0135` already feeds it); trace is untouched.
- B: the trace reads the adjusted picture too, so sharpen also helps tracing a blurry logo.
Recommendation: A (trace is `vectrace`, a separate crate and story; a follow-up if wanted). Default if unanswered: A.

## Out of scope

- Super-resolution enlargement (more pixels): `0135` Upscale.
- Noise removal: `0135` Denoise and AI denoise.
- Motion-blur path drawing, blind deconvolution with a hand-drawn kernel, focus stacking, lens profiles.
- Automatic blur estimation (a Could for a later slice); preset changes (criterion 4).
- Any cloud service, account or telemetry; bundling weights in the app or web build.
- Trace changes (Frage rw1n).
- Face or portrait specific models.

## UX notes

(filled in by the ux-engineer before Ready)

## Links

Requirements: R-MFG-LASER (image preparation; criterion 20). Builds on: `0135-image-optimisation` (stack, Sharpen, AI tools, stored results; ADRs 0072 to 0077), `0123` raster-engraving, `0058` bitmap-import, `0112` test grids. PR: none yet.
