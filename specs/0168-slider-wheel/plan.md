# Plan for Slider wheel (`0168`)

Frontend only; no Rust, no new dependency, no format change.

## Affected modules

- `frontend/src/lib/sliderWheel.ts` (new): the pure rules (delta to px, key of a step, Shift, `canMove` at the ends, inert, `WheelBurst` with injected timers).
- `frontend/src/hooks/useSliderWheel.ts` (new): the one hook; a native non-passive `wheel` listener that presses the slider's own arrow key (synthetic `keydown`, repeated as a held key) and lets it go once 350 ms after the last turn. The step maths, the preview and the commit stay in each slider's key handler.
- Sliders: `RatioSlider`, `fontPreview/SizeSlider` (also the library browser), `panel/AdjustStrength`, `PlayBar`, `panel/ColourPicker` (area and hue), `panel/ValueField` (every value field: Stroke, Fill, Layers opacity, Background, Markers, Pattern, Text layout, Generator, Sketch Parameters, Trace, Centre lines, Settings numbers).
- `hooks/usePreviewGesture.ts`: the key-up of PageUp / PageDown commits (criterion 11).
- Docs: `docs/ui-elements.md` §9, `docs/design-system.md` rows "Slider", "Background scroll", `specs/README.md`.

## Tasks

- [x] 1. Pure rules test-first (`tests/sliderWheel.test.ts`, node:test; the repo has no DOM test setup, so the hook's DOM glue has no unit test) (AC 2, 3, 4, 5, 6 partly, 7 partly, 9).
- [x] 2. Guard test `tests/sliderWheelGuard.test.ts`, red first (AC 12).
- [x] 3. `useSliderWheel` and wiring of the five slider components, the colour picker's two sliders and `ValueField` (AC 1, 2, 4, 6, 8, 10).
- [x] 4. `usePreviewGesture` PageUp / PageDown key-up (AC 11).
- [x] 5. Docs.

## Sliders not converted

None. `ArcCurveGroups`' bar fields, `TestGridBar`, `CropBar`, `TilingBar`, entry chips, `EntryField` and the hex field are plain text number fields without a track, not sliders (scope); they keep the wheel for scrolling.

## Validation

Gate of `CLAUDE.md` §7. Manual at the demo: turn the wheel over Stroke width (one undo step per flick), Shift+wheel, a mixed value, the Play bar (disabled while nothing runs), Ctrl+wheel over the canvas still zooms.
