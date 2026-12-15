# Optimise for laser: a grey picture that keeps colour edges, so the dither shows them

Status: In progress (PR #703; slices 1 and 2 built 2026-12-15; slice 3 (criteria 29, 30, customer review 2026-12-15) building; open: criterion 7 is not yet measured on a real colour photo (plan step 0 c), criterion 16 has no wasm32 CPU-time numbers; Fragen e91p A, c7cm A, 8cv8 A, gkxq B answered; architect and UX notes in this folder)
Priority: Should
Origin: Customer (2026-12-15, the goal of this spec; follow-up of `0135-image-optimisation`, accepted on 2026-12-08 as "not optimal" and on 2026-12-15 as "not quite right yet"). The step, its place and its use in presets (Fragen e91p A, c7cm A) and the one-click preset with the Expert grouping (Frage gkxq B) are the customer's decisions of 2026-12-15; the algorithm class, the fields, the numbers, the kind detection and the new-picture default are **Proposals** of the product owner.

The folder keeps its old slug `image-sharpen`; the id `cb8k` is the name of this spec.

## User value

As a maker who engraves photos and colour graphics, I want the picture turned into a grey picture that is **clearly readable on the laser**, automatically and without making it prettier, so that two colours of the same brightness (red text on a green field) still give an edge I can see in the dithered dots.

The customer's words (2026-12-15, translated): "Take a picture and optimise it automatically for laser engraving. That's all a picture needs. It doesn't need to look prettier. Removing the background, yes, we need that. But mainly we need the picture in greyscale that is really clearly visible on the laser. We turn a colourful picture into a dithered black-and-white picture, and for that we need more difference between colours. For example, red and green at the same value and strength end up as no edge you can see on the laser."

**Today.** `curvyo-image-core/src/adjust_run.rs` turns the picture grey at the first grey step with the luminance of `0123` criterion 6 (or the fixed weights of Channel mix). Colours of equal luminance get the same grey and the edge between them is gone before Levels, Sharpen and the dither ever see it. Channel mix can only shift the weights for the whole picture. It cannot keep both a red/green edge and a blue/yellow edge in one picture.

**Reference tools.** GIMP has Colors > Desaturate > Color to Gray (GEGL `c2g`). darktable has the "color calibration" grey tab and the old "monochrome" module (global weights). Photoshop has Black & White (global weights per hue, with an Auto button). LightBurn has only a fixed grey conversion before its dither. None of them puts a local, edge-keeping conversion into a laser preset that is scaled to the dot size. We do that, deterministically, on the device.

## Words used below

- **Laser grey** (Frage e91p A): the new step. One-line meaning (Proposal; the customer called the meaning "roughly right" and named the stage, Frage wvf6): "Turns the colour picture into grey so that colours of the same brightness stay different greys, at the scale of the dots."
- **Isoluminant pair:** two colours whose luminance by `adjust_plane::luminance` (the `0123` grey) is the same byte, for example **(255, 0, 0)** and **(0, 76, 0)** (both 54) and **(220, 60, 60)** and **(60, 107, 60)** (both 94).
- **Dot density:** the share of burned dots of the dither in a region, in %.
- **Laser (auto)** (Frage gkxq B): the new first preset. One-line meaning (Proposal): "Looks at the picture, picks the recipe that suits it and keeps colour edges, for the laser."
- **Kind of picture:** the one of Photo, Graphics, Black and white or Line art that Laser (auto) detects (criterion 18).
- **Remove background toggle:** the toggle button (`docs/ui-elements.md` §6, not a sliding switch) that Laser (auto) shows for the picture's Remove background step (criteria 21 to 23).
- **Behind Expert:** not shown in the Adjustments group until the maker presses Expert in the Preset strip; still offered there, still read from every file and still burned as before (criteria 21 and 22).

## Known approaches (the architect chose, `adrs.md` L1)

All are classic and need no model:
- **Color2Gray** (Gooch, Olsen, Tumblin, Gooch 2005): solves for greys whose neighbour differences match the colour differences within a radius; best quality, slow without a reduced neighbourhood.
- **GEGL c2g** (Kolås and Rizzi, STRESS/ACE): compares each pixel with random samples within a radius; good local result, stochastic, so a fixed seed is needed for byte-identical output.
- **Decolorize** (Grundland and Dodgson 2007): a global mapping along the picture's dominant colour-contrast axis, linear time; fast, keeps only global colour contrast.
- **Apparent greyscale** (Smith et al. 2008): luminance plus a chroma term, followed by a local unsharp mask of the chroma edges; this is decolorisation with local contrast, close to "sharpen for the dot size".
- **Contrast-preserving decolorisation** (Lu, Xu, Jia 2012): fits a low-order global polynomial so that colour contrasts survive; fast once fitted.

Constraints for the choice: integer or fixed-order arithmetic (byte-identical native and wasm32), in place within the memory of `0135` criterion 56, the budgets of criterion 16, and a result where the luminance order of clearly different colours is kept (criterion 7).

Chosen (`adrs.md` L1): a local term in the manner of Smith 2008, in one square window of half-width Radius, in exact integer arithmetic, with no seed.

## Gap analysis against `0135` (2026-12-15)

- **Serves the goal:** the Preset + Strength idea; picture analysis (criterion 39); Levels with percentile clipping; Denoise; Sharpen at 1 x Interval (one dot); presets that scale every radius with the Interval (criterion 40); the dither picked per preset; Remove background as a manual step.
- **Missing:** (1) a grey conversion that keeps colour edges (this spec, slice 1); every preset reads luminance today. (2) An obvious one-click **Optimise for laser**: a new picture starts on Expert (criterion 25), and the maker has to know which of seven presets fits. (3) Remove background is never part of a preset (criterion 41 forbids presets from running an AI step), although the customer says it is needed. (4) Nothing in a preset depends on the material except the Interval; there is no per-material default (Image set of `0112` aside).
- **Surplus or confusing for "laser-ready, not prettier":** Dot raster and Newspaper are looks, not legibility. Curves and Channel mix are photo-editor tools that the new step mostly replaces for colour pictures. Upscale and AI denoise improve appearance more than legibility. Contours overlaps the Line art preset. The Strength ends "Gentle" and "Strong" do not say what changes.
- **Nothing is removed by this spec.** Slice 2 moves Dot raster, Newspaper, Curves and Contours behind Expert (Frage gkxq B); the file format and existing documents keep all of them.

## Acceptance criteria

"Step", "stack", "Preset", "Strength", "Interval", "pipeline order", "Make editable", "Restore original", "Before and after" and "picture analysis" are as in `0135`. Numbers are Proposals.

Slices (both ship in one PR, `CLAUDE.md` §4):
- **Slice 1** (criteria 1 to 17): the Laser grey step and its use in the presets.
- **Slice 2** (criteria 18 to 28): the preset Laser (auto), its Remove background toggle and the Expert grouping.

### Slice 1: Laser grey

#### The step

1. Given a selected image, then the add toolbar of its Adjustments group (`0135` criterion 1, the tone row) offers **Laser grey** (Frage e91p A). It sits in the pipeline **where the picture turns grey**: after Channel mix and Denoise, before Levels, Curves, Local contrast, Contours and Sharpen (Frage e91p: at Sharpen's place red and green would already be one grey). Every change is one undo step "Edit adjustments" (`0020`). It can be switched off, removed and moved like the other steps (moves keep the pipeline order of `0135`).
2. Given the step, then its fields are plain number fields with units: **Radius** in mm of the page (0.05 to 20.00, two decimals; default 4 x the Interval; how far around a pixel colour differences are compared, converted to pixels with the pixel pitch) and **Colour contrast** 0 to 100 % (default 60; how much of a colour difference becomes a grey difference). Out-of-range values are refused with the range in the message (`0123` criterion 12). No other fields (Proposal; the architect may ask for one more if the chosen method needs it).
3. Given Channel mix and Laser grey both switched on in one stack, then Laser grey uses the Channel mix weights as its base grey instead of the luminance, so both work together and nothing is silently switched off (Frage e91p A).
4. Given a picture with an alpha channel, then alpha is blended over white before the step (`0135` criterion 6). Given a picture that is already grey (every pixel has R = G = B), then the step's output equals the luminance grey **byte for byte**. Given Colour contrast 0 %, then the output equals the luminance grey (or the Channel mix grey, criterion 3) byte for byte. These hold for the step's own input: in a stack of Channel mix, Denoise and Laser grey, Channel mix is folded into Laser grey (`adrs.md` L2), so Denoise runs on colour and the bytes differ from today's Channel mix followed by Denoise on grey; that is accepted.

#### Colour edges survive into the dots

5. Given a 400 x 400 px test picture placed at 40 x 40 mm (1 px is one dot at Interval 0.1 mm, so the default Radius 0.4 mm is 4 px), left half (255, 0, 0), right half (0, 76, 0) (an isoluminant pair), Dither Jarvis, then, measured in the two **edge bands** (the strips 1 to 4 px left and right of the edge, along the whole edge, 1,600 dots each):
   - **control:** without the step, the bands have greys within 1 level of each other and dot densities within 2 percentage points (the edge is lost today; the test records both numbers);
   - **with the step at its defaults:** the mean greys of the two bands differ by at least **40 levels** and their dot densities by at least **15 percentage points**, so a line is visible in the dot map along the whole edge.
   The criterion asks for the edge only. Whether the areas far from the edge also become different greys depends on the method (global methods do, local ones return to the luminance), and either is accepted.
   The same holds for the second pair (220, 60, 60) and (60, 107, 60), and for the Photo preset at Strength 50 (criterion 9) instead of the bare step.
6. Given a test picture at the scale of criterion 5 with three pairs of touching flat patches of equal luminance, red (255, 0, 0) and green (0, 76, 0) (54), blue (0, 0, 255) and dark yellow (19, 19, 0) (18), magenta (200, 0, 200) and dark cyan (0, 72, 72) (57), then in the edge bands of every pair the mean greys are at least 30 levels apart, and within each patch, more than Radius away from any edge (Chebyshev distance, the square window of `adrs.md` L1), the grey varies by at most 2 levels (flat areas stay flat; no halos inside them).
7. Given two colours whose luminance differs by at least 40 levels, then the step keeps their order (the lighter colour stays the lighter grey) on the test pictures of criteria 5 and 6 and on the three golden pictures of `0135` criterion 54; on the `0135` photo golden, the mean absolute difference from the luminance grey is at most 25 levels (the picture is not turned into a different picture). The 25 levels are also measured in plan step 0 (`adrs.md` L7 c) at Photo, Strength 50, on a real colour photo (self-made or CC0, checked in only with a clean licence); the limit may be revised there, with the reason written in `plan.md` and the spec.
8. Given the golden files, then `curvyo-image-core/tests/fixtures/adjust/` holds the inputs and expected outputs `laser_grey_isoluminant` and `laser_grey_patches` as PNG (`CLAUDE.md` §5), and the result is **byte-identical** natively and in `wasm32-unknown-unknown`, and on every run (fixed operation order; a seeded method uses a fixed seed).

#### Presets use it automatically

9. Given a preset other than Expert and a picture the analysis finds coloured (Proposal: more than 1 % of its pixels with a chroma above 20 levels; a grey picture derives no Laser grey, so its dots stay exactly as today), then the preset's derived steps include Laser grey at its pipeline place, with Radius k x Interval and Colour contrast scaled by Strength. All six presets (Frage c7cm A), with the numbers (Proposal): Photo 4 x Interval, 30 to 90 %; Graphics 2 x Interval, 50 to 100 %; Black and white 2 x Interval, 50 to 100 %; Line art 2 x Interval, 40 to 100 %; Dot raster 8 x Interval, 30 to 80 %; Newspaper 12 x Interval, 20 to 60 %. `0135` criterion 30 gains Laser grey in its list of tone steps a preset runs instead of the manual ones.
10. Given Make editable on a coloured picture with a preset, then Laser grey appears in the manual stack with the numbers resolved at that moment, like the other derived steps (`0135` criterion 29).
11. Given the preset goldens of `0135` criterion 54, then the derived-stack JSON and the dot maps are regenerated for the coloured golden pictures only, the grey ones are unchanged byte for byte, and `curvyo-laser-core/tests/preset_quality.rs` still passes at Strength 0, 50 and 100.
12. Given the checked-in fixtures and goldens that hold a preset on a coloured picture, then they are regenerated with the new recipe in this PR (Frage 8cv8 A: the software is not released, so there are no other old files); there is no migration and no recipe marker.

#### Project file, undo, preview, budget

13. Given the project file, then `format_version` is not changed (ADR dqvc). A stack holding a Laser grey step is the feature **`image.laser_grey`**, `v: 1`, level **Readonly** (`adrs.md` L5: an older build keeps the unknown step kind, does not run it, counts it in the check line and, in view only, burns nothing), `used` only when some image, or a clone with its own adjustments, holds a step of kind `laser_grey`, enabled or not. A derived preset step is not stored and lists nothing (`0135` criterion 28). Golden `curvyo-document-core/tests/fixtures/image_laser_grey_v1.curvyo` and a test that a reading without the key opens it, per `docs/guides/format-features.md`. If Frage c53f is answered A or C, `image.laser_grey` and `image.preset_laser_auto` (criterion 28) both become **Required** before the first release.
14. Given undo after any edit of the step or of a preset that derives it, then the registers are exactly as before; Restore original removes the step; copy and paste of adjustments, linked clones and Duplicate carry it as the other steps (`0135` criteria 9, 10, 24).
15. Given an edit of a field, then the reduced preview updates within **100 ms** thread CPU on a 2 Mpx pane mip and the exact dots settle within 500 ms of release (`0135` criterion 13).
16. Budgets (thread CPU time, `curvyo-editor-wasm/tests/cpu_time/`, never wall time; the architect confirms; Proposal): on a 4 Mpx image (2,000 x 2,000) Laser grey takes at most **300 ms** natively at a Radius of 4 px; the whole stack of the Photo preset with Laser grey stays below **1.5 s** (was 1.2 s in `0135` criterion 55); the colour check of criterion 9 adds at most 20 ms to the picture analysis; memory at most 2 x the working image (`0135` criterion 56).
17. Given the UI, then it follows `docs/design-system.md` (plain number fields with units, symbol buttons with tooltip and accessible name); the ux-engineer writes `ux-notes.md` before Ready, and `docs/design-system.md` gets the step's row.

### Slice 2: Laser (auto), Remove background, the Expert grouping

#### Laser (auto)

18. Given the picture analysis of `0135` criterion 39 and the colour check of criterion 9, then a **kind of picture** is detected in integer arithmetic from the 256-bin luminance histogram (rule and numbers as `adrs.md` L3): let D and L be the means of the two Otsu classes; the picture is two-tone when both classes are non-empty, D and L are more than 48 levels apart, and at least 90 % of the pixels lie within 24 levels of D or of L; and it is **Line art** when the dark class holds less than 20 % of the pixels, else **Black and white**; otherwise it is **Graphics** when the 16 fullest of 64 bins 4 grey levels wide hold at least 80 % of the pixels, else **Photo**. Test: the three golden pictures of `0135` criterion 54 (photo, flat graphic, pen drawing) give Photo, Graphics and Line art; a new golden `kind_stamp` (a black stamp covering 40 % of white paper, JPEG-noised) gives Black and white; a coloured logo with flat areas gives Graphics; red text on a green field of the same or nearly the same brightness (one spike, or two classes 48 levels apart or less) gives Graphics, never Black and white; the detection is byte-identical native and wasm and adds at most 5 ms to the analysis budget of `0135` criterion 55.
19. Given the Preset strip (`0135` criterion 25), then **Laser (auto)** is its **first** cell, tooltip "Laser (auto) · Dither: by picture". Picking it is one undo step "Edit adjustments" that writes Preset Laser (auto) and, as `0135` criterion 27 says for any preset, the Dither mode and fields of the preset of the detected kind (Photo: Jarvis; Graphics: Ordered; Black and white and Line art: Threshold 50 %). Its derived steps are exactly those of the preset of the detected kind at the same Strength and Interval (`0135` criteria 32 to 35), including Laser grey on a coloured picture (criterion 9); they are live like every preset (`0135` criterion 28): Strength, the Interval and an upstream change (Crop, Resize, Upscale, AI denoise) re-derive them, and the kind is detected again then. The dither is written only at the pick (`0135` criterion 27) and stays when the kind changes later; picking Laser (auto) again writes the dither of the current kind. Test: for each of the four goldens of criterion 18, the derived-stack JSON and the dot map of Laser (auto) equal those of the preset of its kind, byte for byte, at Strength 0, 50 and 100.
20. Given Preset Laser (auto), then the derived block's line reads "From preset Laser (auto) · <kind>", without the Strength, which the Strength field above shows (`0135` criterion 28; the other presets keep "From preset <name>, Strength <n> %"), and Make editable (`0135` criterion 29) turns the derived steps of the detected kind into the manual stack, sets Preset to Expert, and keeps the dither, the Strength and the Remove background step of criterion 21; the dots before and after the click are identical byte for byte.

#### Remove background toggle

21. Given Preset Laser (auto), then below Strength the group shows one **toggle button** **Remove background** (`docs/ui-elements.md` §6, not a sliding switch; not pressed for a new picture; place and states in `ux-notes.md` §3); it is not shown for any other preset. The toggle is a shortcut to the existing Remove background step of `0135` criterion 47, not a new step or register: it is **pressed** exactly when the picture's stack holds a Remove background step that is switched on. Turning it on, in one undo step "Edit adjustments", adds that step with its defaults (Edge softness 5 %, Threshold 50 %) at its pipeline place (last, `0135` criterion 3), or switches on the one that is there, and then starts its Run as a press of its Run button would: the Run is its own undo step "Run Remove background" (`0135` `ux-notes.md` §8) and its result is stored as a derived asset (`0135` criterion 48). Turning it off switches the step off (and cancels a running download or Run, `ux-notes.md` §3) and keeps the stored result, so turning it on again with an unchanged input needs no Run.
22. Given the model is not on the device, then turning the toggle on first shows the consent line of `0135` criterion 63 ("Downloads the <model name> model (<size> MB) once from <host name>. Your picture does not leave this computer." with Download and Cancel) before any request; Cancel leaves the toggle **not pressed** and the stack unchanged (no undo step), Download downloads, checks the hash (`0135` criterion 64) and runs. The offline and not-downloaded states, the progress bar and Cancel are those of `0135` criterion 65; while there is no stored result the picture is skipped with a warning in the job until the step has run (`0135` criterion 66, ADR 0077 §4; lead decision 2026-12-15, Proposal: the accepted rule wins over the first wording, which let the picture burn without a mask) and the state row under the toggle shows the step's state line. Test: with the network captured, a picture on Laser (auto) with the toggle off makes no request; turning it on makes no request before Download; the one request is the fixed model URL with no body.
23. Given the toggle on and a stored result, then the mask is applied last and masked-out pixels burn nothing (`0135` criteria 47 and 53); an upstream change marks it "Out of date" and keeps burning the stored result until Run (`0135` criterion 48). While the Preset is Laser (auto), the Remove background step is shown only as the toggle with its state row, stored-result line and Model licence line, not as a row of the step list, and the add toolbar has no Remove background button (`ux-notes.md` §3). Picking another preset, or Expert, keeps the Remove background step (it always runs, `0135` criterion 30), and it then shows as an ordinary row of the stack; Restore original removes it (`0135` criterion 59). Test: golden `laser_auto_mask` with the stored stand-in mask `mask_stored` of `0135` criterion 54 on the photo golden.

#### Behind Expert

24. Given the Preset strip, then it shows, in this order, **Laser (auto)**, **Photo (detailed)**, **Graphics (flat areas)**, **Black and white (hard edges)**, **Line art (outlines and handwriting)**, **Expert**. **Dot raster** and **Newspaper** are **behind Expert**: a second row of two cells "Dot raster" and "Newspaper" (tooltips as in `0135` criterion 25) appears under the strip only while the Preset is Expert, Dot raster or Newspaper; while the Preset is Dot raster or Newspaper, that cell is pressed and the Expert cell shows as the open group (UX decides the look). Picking either is the ordinary preset pick of `0135` criterion 27. The arrow keys move over the visible cells only. Test: with Preset Photo the group offers no control named Dot raster or Newspaper; after a press of Expert both are offered; a pick of Dot raster keeps the row visible.
25. Given the add toolbar (`0135` criterion 1), then **Curves** and **Contours** are **behind Expert**: their buttons appear only while the Preset is Expert, as for the whole tone row today (`0135` `ux-notes.md` §3.5, P8, which this criterion confirms and does not change). Line art (and Laser (auto) on a line-art picture) still derives Contours, shown read-only in the derived block.
26. Given a document or a pasted picture that has Preset Dot raster or Newspaper, or a stack with a Curves or Contours step, then it opens and burns **exactly as before**, byte for byte: nothing is removed from the file format, the `preset` register keeps its values, the steps keep their kinds, the two dither modes Halftone dots and Line screen stay in the Dither strip (`0135` criterion 44), and existing steps are shown as ordinary rows wherever they are. Test: the `0135` preset goldens of Dot raster and Newspaper at Strength 0, 50 and 100 (on the grey golden pictures; the coloured ones change only by criterion 11) and the step goldens `curves_s` and `contours_dog` are unchanged.

#### New picture, format, budget

27. Given a picture newly imported or pasted from outside onto a **laser page** (not a document opened, not Duplicate, a clone or Paste of an existing picture, which carry their own Preset, `0135` criterion 10), then it starts on **Laser (auto)**, Strength 50, toggle off, with the dither of its detected kind written as by a pick (Proposal; the customer's goal is "take a picture and optimise it automatically for laser"; replaces "a new picture has Preset Expert" of `0135` criteria 1 and 25 on laser pages). On any other page (print and cut, design, embroidery) a new picture starts on Expert as today, so a colour photo there never turns grey. Consequences stated for the customer's veto: the canvas shows the adjusted picture (`0135` criterion 15), so a colour photo appears grey right after import; trace (`vectrace`) still reads the original (Out of scope); Restore original still sets Expert and gives the `0123` dots (`0135` criterion 59). Test: importing each golden of criterion 18 onto a laser page gives Preset Laser (auto) and the dots of criterion 19 without a further click; the import and these registers are one undo step; importing the photo golden onto a non-laser page gives Preset Expert.
28. Given the project file, then `format_version` is not changed (ADR dqvc); the preset value Laser (auto) is the feature **`image.preset_laser_auto`**, `v: 1`, level **Readonly** (`adrs.md` L5; Required if Frage c53f is answered A or C, criterion 13), `used` only when some image, or a clone with its own adjustments, has that Preset, grid cells included; the toggle adds nothing beyond the existing Remove background step. Golden `curvyo-document-core/tests/fixtures/image_preset_laser_auto_v1.curvyo` and the reading-without-key test. The UI follows `docs/design-system.md`; `docs/design-system.md` and `docs/ui-elements.md` get the rows of `ux-notes.md` §6.

#### Changes to `0135`

- Criterion 1: "A new picture has Preset Expert" becomes Laser (auto) on laser pages (criterion 27); "an empty stack changes nothing" stays and is tested with Expert.
- Criterion 25: seven cells become six plus the Expert row (criterion 24); Laser (auto) is first; the new-picture default changes on laser pages (criterion 27); the cell reads "Dot raster", not "Dots" (`0135` P5).
- Criterion 27: the pick of Laser (auto) writes the dither of the detected kind (criterion 19).
- Criteria 28 and 29: the derived line names the kind; the Laser (auto) line drops the Strength; Make editable keeps the Remove background step (criterion 20).
- Criterion 30: gains Laser grey in its list of tone steps (criterion 9).
- Criterion 41: unchanged for the derived recipe (no preset derives an AI step); the toggle of criterion 21 adds an ordinary manual Remove background step on the maker's click, after the consent of criterion 63.
- Criterion 54: gains the goldens of criteria 8, 18, 19 and 23; the coloured preset goldens are regenerated (criterion 11).
- Criterion 55: the stack budget becomes 1.5 s (criterion 16).
- `ux-notes.md` §3.2 (Preset strip) and §3.5 P8 (confirmed for Curves and Contours, criterion 25); §3.1: the Dither strip moves when the Expert row opens or closes (criterion 24); §16 ("no automatic preset guess") and P29 ("a new picture's dither is Floyd-Steinberg") are withdrawn on laser pages (criterion 27).

### Slice 3: Value fields and a live picture (customer review of PR #703, 2026-12-15)

29. Given the Adjustments group of a picture, then **every number in it is the panel's standard Value field** (`docs/ui-elements.md` §10, `panel/ValueField.tsx`: label inside the left edge, unit inside the right, the fill bar showing the value in its range, drag to set, mouse wheel one step and Shift+wheel the large step, `useSliderWheel`'s burst rule), as the Style tab's Opacity and Width are: every field of every step (Laser grey, Levels, Local contrast, Contours, Sharpen, Denoise, Channel mix, Crop, Resize, the dither fields of the picture) and **Strength**, which becomes one Value field "Strength" (0 to 100 %) and loses its separate slider and the "Gentle" / "Strong" labels (customer: "the value fields there are not the usual sliders ... in the screenshot there is still slider plus field; we have standard sliders for that"). Ranges, steps, defaults, error texts and undo grouping stay those of each step; a typed value out of range keeps the existing message. This withdraws the Strength exception of design-system "Plain fields, not sliders, in the panel" and `0135` criterion 26's slider. Test: a frontend test renders the group for a picture with each step and finds no `role="slider"` and no plain entry field, only Value fields with the field's range; a wheel notch on a field changes it by one step, Shift+wheel by the large step.
30. Given a change of any adjustment value (typing, drag, wheel, arrow keys, Strength, a preset pick), then the **picture on the canvas and in Before and after follows without a further action**: the new value is written at once (one undo step per burst, as today), and the adjusted picture is recomputed **1000 ms after the last change** (customer: "a bit of cooldown so the picture is not redrawn in the millisecond range, I would give 1500 ms", then "make the delay only 1000 ms", 2026-12-15); a change inside the 1000 ms restarts the wait, so a drag or a wheel burst recomputes once at its end. A preset pick, Make editable, Restore original and switching a step on or off recompute at once (no wait). While a recompute waits or runs, the old picture stays visible (no blank, no flicker). Test: with a fake clock, three changes 500 ms apart recompute once, 1000 ms after the third; a step switch recomputes at once; the canvas picture after the wait equals the picture of a fresh open with the same values.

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
- Any new AI step or model, cloud service, account or telemetry; the toggle of criterion 21 uses the existing Remove background step and the one download of `0135` criterion 63, nothing else.
- Removing Dot raster, Newspaper, Curves or Contours from the file format or from documents (criterion 26).
- A kind of picture beyond the four of criterion 18 (Dot raster and Newspaper are looks, never detected).
- Trace (`vectrace`) reading the adjusted picture.
- Colour-to-grey for cutting, plotting or embroidery; only the laser picture path.

## UX notes

In `ux-notes.md` (2026-12-15); its deltas E1 to E7 are in the criteria above. Architecture in `adrs.md` (2026-12-15, no new numbered ADR; amendments to ADRs 0072 and 0073).

## Links

Requirements: R-MFG-LASER (image preparation). Builds on: `0135-image-optimisation` (stack, presets, picture analysis; ADRs 0072 to 0077), `0123` raster engraving, `0112` test grids, ADR dqvc (`docs/guides/format-features.md`). PR: none yet.
