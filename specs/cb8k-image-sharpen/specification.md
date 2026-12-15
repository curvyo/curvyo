# Optimise for laser: a grey picture that keeps colour edges, so the dither shows them

Status: Draft (rewritten 2026-12-15 after the customer removed the Deblur step, Frage ge32 B; Fragen e91p A, c7cm A, 8cv8 A, gkxq B answered 2026-12-15; slice 2 criteria, architect and UX notes pending)
Priority: Should
Origin: Customer (2026-12-15, the goal of this spec; follow-up of `0135-image-optimisation`, accepted on 2026-12-08 as "not optimal" and on 2026-12-15 as "not quite right yet"). The algorithm class, the fields, the numbers and the preset recipes below are **Proposals** of the product owner until the customer answers the Fragen.

The folder keeps its old slug `image-sharpen`; the id `cb8k` is the name of this spec.

## User value

As a maker who engraves photos and colour graphics, I want the picture turned into a grey picture that is **clearly readable on the laser**, automatically and without making it prettier, so that two colours of the same brightness (red text on a green field) still give an edge I can see in the dithered dots.

The customer's words (2026-12-15, translated): "Take a picture and optimise it automatically for laser engraving. That's all a picture needs. It doesn't need to look prettier. Removing the background, yes, we need that. But mainly we need the picture in greyscale that is really clearly visible on the laser. We turn a colourful picture into a dithered black-and-white picture, and for that we need more difference between colours. For example, red and green at the same value and strength end up as no edge you can see on the laser."

**Today.** `curvyo-image-core/src/adjust_run.rs` turns the picture grey at the first grey step with the luminance of `0123` criterion 6 (or the fixed weights of Channel mix). Colours of equal luminance get the same grey and the edge between them is gone before Levels, Sharpen and the dither ever see it. Channel mix can only shift the weights for the whole picture. It cannot keep both a red/green edge and a blue/yellow edge in one picture.

**Reference tools.** GIMP has Colors > Desaturate > Color to Gray (GEGL `c2g`). darktable has the "color calibration" grey tab and the old "monochrome" module (global weights). Photoshop has Black & White (global weights per hue, with an Auto button). LightBurn has only a fixed grey conversion before its dither. None of them puts a local, edge-keeping conversion into a laser preset that is scaled to the dot size. We do that, deterministically, on the device.

## Words used below

- **Laser grey** (working name; Frage e91p): the new step. One-line meaning (Proposal; the customer called the meaning "roughly right" and named the stage, Frage wvf6): "Turns the colour picture into grey so that colours of the same brightness stay different greys, at the scale of the dots."
- **Isoluminant pair:** two colours whose luminance by `adjust_plane::luminance` (the `0123` grey) is the same byte, for example **(255, 0, 0)** and **(0, 76, 0)** (both 54) and **(220, 60, 60)** and **(60, 107, 60)** (both 94).
- **Dot density:** the share of burned dots of the dither in a region, in %.

## Known approaches (the architect chooses, ADR before Ready)

All are classic and need no model:
- **Color2Gray** (Gooch, Olsen, Tumblin, Gooch 2005): solves for greys whose neighbour differences match the colour differences within a radius; best quality, slow without a reduced neighbourhood.
- **GEGL c2g** (Kolås and Rizzi, STRESS/ACE): compares each pixel with random samples within a radius; good local result, stochastic, so a fixed seed is needed for byte-identical output.
- **Decolorize** (Grundland and Dodgson 2007): a global mapping along the picture's dominant colour-contrast axis, linear time; fast, keeps only global colour contrast.
- **Apparent greyscale** (Smith et al. 2008): luminance plus a chroma term, followed by a local unsharp mask of the chroma edges; this is decolorisation with local contrast, close to "sharpen for the dot size".
- **Contrast-preserving decolorisation** (Lu, Xu, Jia 2012): fits a low-order global polynomial so that colour contrasts survive; fast once fitted.

Constraints for the choice: integer or fixed-order arithmetic (byte-identical native and wasm32), in place within the memory of `0135` criterion 56, the budgets of criterion 13, and a result where the luminance order of clearly different colours is kept (criterion 7).

## Gap analysis against `0135` (2026-12-15)

- **Serves the goal:** the Preset + Strength idea; picture analysis (criterion 39); Levels with percentile clipping; Denoise; Sharpen at 1 x Interval (one dot); presets that scale every radius with the Interval (criterion 40); the dither picked per preset; Remove background as a manual step.
- **Missing:** (1) a grey conversion that keeps colour edges (this spec, slice 1); every preset reads luminance today. (2) An obvious one-click **Optimise for laser**: a new picture starts on Expert (criterion 25), and the maker has to know which of seven presets fits. (3) Remove background is never part of a preset (criterion 41 forbids presets from running an AI step), although the customer says it is needed. (4) Nothing in a preset depends on the material except the Interval; there is no per-material default (Image set of `0112` aside).
- **Surplus or confusing for "laser-ready, not prettier":** Dot raster and Newspaper are looks, not legibility. Curves and Channel mix are photo-editor tools that the new step mostly replaces for colour pictures. Upscale and AI denoise improve appearance more than legibility. Contours overlaps the Line art preset. The Strength ends "Gentle" and "Strong" do not say what changes.
- **Nothing is removed by this spec.** Hiding or removing items is Frage gkxq.

## Acceptance criteria

"Step", "stack", "Preset", "Strength", "Interval", "pipeline order", "Make editable", "Restore original", "Before and after" and "picture analysis" are as in `0135`. All criteria belong to slice 1 (the step and its use in presets). Numbers are Proposals.

### The step

1. Given a selected image, then the add-step list of its Adjustments group offers **Laser grey** (name: Frage e91p, default A). It sits in the pipeline **where the picture turns grey**: after Channel mix and Denoise, before Levels, Curves, Local contrast, Contours and Sharpen (Frage e91p explains why not at Sharpen's place). Every change is one undo step "Edit adjustments" (`0020`). It can be switched off, removed and moved like the other steps (moves keep the pipeline order of `0135`).
2. Given the step, then its fields are plain number fields with units: **Radius** in mm of the page (0.05 to 20.00, two decimals; default 4 x the Interval; how far around a pixel colour differences are compared, converted to pixels with the pixel pitch) and **Colour contrast** 0 to 100 % (default 60; how much of a colour difference becomes a grey difference). Out-of-range values are refused with the range in the message (`0123` criterion 12). No other fields (Proposal; the architect may ask for one more if the chosen method needs it).
3. Given Channel mix and Laser grey both switched on in one stack, then Laser grey uses the Channel mix weights as its base grey instead of the luminance, so both work together and nothing is silently switched off (Proposal, part of Frage e91p).
4. Given a picture with an alpha channel, then alpha is blended over white before the step (`0135` criterion 6). Given a picture that is already grey (every pixel has R = G = B), then the step's output equals the luminance grey **byte for byte**. Given Colour contrast 0 %, then the output equals the luminance grey (or the Channel mix grey, criterion 3) byte for byte.

### Colour edges survive into the dots

5. Given a 400 x 400 px test picture placed at 40 x 40 mm (1 px is one dot at Interval 0.1 mm, so the default Radius 0.4 mm is 4 px), left half (255, 0, 0), right half (0, 76, 0) (an isoluminant pair), Dither Jarvis, then, measured in the two **edge bands** (the strips 1 to 4 px left and right of the edge, along the whole edge, 1,600 dots each):
   - **control:** without the step, the bands have greys within 1 level of each other and dot densities within 2 percentage points (the edge is lost today; the test records both numbers);
   - **with the step at its defaults:** the mean greys of the two bands differ by at least **40 levels** and their dot densities by at least **15 percentage points**, so a line is visible in the dot map along the whole edge.
   The criterion asks for the edge only. Whether the areas far from the edge also become different greys depends on the method (global methods do, local ones return to the luminance), and either is accepted.
   The same holds for the second pair (220, 60, 60) and (60, 107, 60), and for the Photo preset at Strength 50 (criterion 9) instead of the bare step.
6. Given a test picture at the scale of criterion 5 with three pairs of touching flat patches of equal luminance, red (255, 0, 0) and green (0, 76, 0) (54), blue (0, 0, 255) and dark yellow (19, 19, 0) (18), magenta (200, 0, 200) and dark cyan (0, 72, 72) (57), then in the edge bands of every pair the mean greys are at least 30 levels apart, and within each patch, more than Radius away from any edge, the grey varies by at most 2 levels (flat areas stay flat; no halos inside them).
7. Given two colours whose luminance differs by at least 40 levels, then the step keeps their order (the lighter colour stays the lighter grey) on the test pictures of criteria 5 and 6 and on the three golden pictures of `0135` criterion 54; on the `0135` photo golden, the mean absolute difference from the luminance grey is at most 25 levels (the picture is not turned into a different picture).
8. Given the golden files, then `curvyo-image-core/tests/fixtures/adjust/` holds the inputs and expected outputs `laser_grey_isoluminant` and `laser_grey_patches` as PNG (`CLAUDE.md` §5), and the result is **byte-identical** natively and in `wasm32-unknown-unknown`, and on every run (fixed operation order; a seeded method uses a fixed seed).

### Presets use it automatically

9. Given a preset other than Expert and a picture the analysis finds coloured (Proposal: more than 1 % of its pixels with a chroma above 20 levels; a grey picture derives no Laser grey, so its dots stay exactly as today), then the preset's derived steps include Laser grey at its pipeline place, with Radius k x Interval and Colour contrast scaled by Strength. Which presets, and the numbers (Frage c7cm, default A): Photo 4 x Interval, 30 to 90 %; Graphics 2 x Interval, 50 to 100 %; Black and white 2 x Interval, 50 to 100 %; Line art 2 x Interval, 40 to 100 %; Dot raster 8 x Interval, 30 to 80 %; Newspaper 12 x Interval, 20 to 60 %. `0135` criterion 30 gains Laser grey in its list of tone steps a preset runs instead of the manual ones.
10. Given Make editable on a coloured picture with a preset, then Laser grey appears in the manual stack with the numbers resolved at that moment, like the other derived steps (`0135` criterion 29).
11. Given the preset goldens of `0135` criterion 54, then the derived-stack JSON and the dot maps are regenerated for the coloured golden pictures only, the grey ones are unchanged byte for byte, and `curvyo-laser-core/tests/preset_quality.rs` still passes at Strength 0, 50 and 100.
12. Given a document saved before this story with a preset on a coloured picture, then (Frage 8cv8, default A) opening it in the new build derives the new recipe, so its dots change; the Before and after view shows the change before a burn.

### Project file, undo, preview, budget

13. Given the project file, then `format_version` is not changed (ADR dqvc). A stack holding a Laser grey step is the feature **`image.laser_grey`**, `v: 1`, level **Required** (Proposal; an older build reads an unknown step kind as `StepDamage::UnknownKind` and would otherwise burn the edge away), `used` only when some picture's manual stack holds the step. A derived preset step is not stored and lists nothing, so an older build opens a preset picture and derives its old recipe without the step; this is accepted as for every derived step (`0135` criterion 28), unless Frage 8cv8 B adds a recipe marker. Golden `tests/fixtures/image_laser_grey_v1.curvyo` and a test that a reading without the key opens it, per `docs/guides/format-features.md`. The architect confirms name and level.
14. Given undo after any edit of the step or of a preset that derives it, then the registers are exactly as before; Restore original removes the step; copy and paste of adjustments, linked clones and Duplicate carry it as the other steps (`0135` criteria 9, 10, 24).
15. Given an edit of a field, then the reduced preview updates within **100 ms** thread CPU on a 2 Mpx pane mip and the exact dots settle within 500 ms of release (`0135` criterion 13).
16. Budgets (thread CPU time, `curvyo-editor-wasm/tests/cpu_time/`, never wall time; the architect confirms; Proposal): on a 4 Mpx image (2,000 x 2,000) Laser grey takes at most **300 ms** natively at a Radius of 4 px; the whole stack of the Photo preset with Laser grey stays below **1.5 s** (was 1.2 s in `0135` criterion 55); the colour check of criterion 9 adds at most 20 ms to the picture analysis; memory at most 2 x the working image (`0135` criterion 56).
17. Given the UI, then it follows `docs/design-system.md` (plain number fields with units, symbol buttons with tooltip and accessible name); the ux-engineer writes `ux-notes.md` before Ready, and `docs/design-system.md` gets the step's row.

## Fragen

**Frage e91p (LASER-GREY-PLACE): Where does the step sit, and what is it called?**
You said "at the sharpen step". The picture turns grey at the first grey step, so a step at Sharpen's place would come after Levels and Local contrast, where red and green are already one grey; it would have nothing left to save.
- A: a step **"Laser grey"** at the place where the picture turns grey (before Levels and Sharpen); it does the colour work, and the presets' Sharpen after it does the dot-size sharpening. With Channel mix on, it uses those weights as its base (criterion 3).
- B: one step at Sharpen's place that does both; all steps before it then run on three colour channels (about 3 x the time of Levels, Curves and Local contrast).
- C: no new step; a "Keep colour edges" field in Channel mix.
Recommendation: A. Default if unanswered: A.
Answered: **A**, customer 2026-12-15.

**Frage c7cm (LASER-GREY-PRESETS): Which presets use the step automatically?**
- A: all six presets, on coloured pictures only, with the numbers of criterion 9.
- B: only Photo, Graphics and Black and white.
- C: none; the maker adds it by hand.
Recommendation: A (you want it automatic; grey pictures are untouched). Default if unanswered: A.
Answered: **A**, customer 2026-12-15.

**Frage 8cv8 (LASER-GREY-OLD-FILES): What happens to projects saved before, with a preset on a colour picture?**
- A: they get the new recipe on opening; the dots change (better edges), shown in Before and after.
- B: they keep the old recipe until the preset is picked again (the file needs a recipe marker, an architect feature).
Recommendation: A (presets are derived, not stored, as `0135` criterion 28 says). Default if unanswered: A.
Answered: **A**, customer 2026-12-15: "egal, es gibt keine alten Dateien außerhalb der eingecheckten Tests; die Software ist nicht released." Only the checked-in fixtures and goldens are regenerated.

**Frage gkxq (LASER-ONE-CLICK): A one-click "Optimise for laser", and what to do with the rest? (slice 2, not built in slice 1)**
- A: add a first preset **"Laser (auto)"** that picks the kind of picture from the analysis and uses Laser grey; Remove background stays a manual step; nothing is hidden.
- B: as A, plus a "Remove background" switch on that preset (runs the model after the download consent of `0135` criterion 63), and Dot raster, Newspaper, Curves and Contours move behind Expert.
- C: keep everything as it is; slice 1 only.
Recommendation: B (your goal is one click; background removal is something you said you need). Default if unanswered: C until you answer; slice 1 does not depend on it.
Answered: **B**, customer 2026-12-15. Slice 2 is in scope.

### Answered and superseded

- Frage ge32: answered **B** on 2026-12-15 ("YAGNI, raus damit"): the Deblur step (Richardson-Lucy) was removed with its code.
- Frage wvf6: answered on 2026-12-15, "**A**, as greyscale conversion at the sharpen stage"; the meaning of the step above is that answer, and its place is Frage e91p.
- Frage 8wxa (Deblur time and quality targets): obsolete, the Deblur step is gone.
- Fragen cb8k (sharpen approach), 21e0 (Deblur name) and rw1n (sharpen for the trace): superseded by this rewrite. The trace question no longer applies, because Laser grey prepares the dots, not the outline (see Out of scope).

## Out of scope

- Deblur, deconvolution and learned sharpening (removed, Frage ge32).
- Per-material defaults.
- Any AI step or model, any download, cloud service, account or telemetry.
- Trace (`vectrace`) reading the adjusted picture.
- Colour-to-grey for cutting, plotting or embroidery; only the laser picture path.

## UX notes

(filled in by the ux-engineer before Ready)

## Links

Requirements: R-MFG-LASER (image preparation). Builds on: `0135-image-optimisation` (stack, presets, picture analysis; ADRs 0072 to 0077), `0123` raster engraving, `0112` test grids, ADR dqvc (`docs/guides/format-features.md`). PR: none yet.
