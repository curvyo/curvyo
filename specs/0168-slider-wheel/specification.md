# Slider wheel: every slider also answers the mouse wheel

Status: Ready (built on `story/slider-wheel`; Done with its PR)
Priority: Should
Origin: Customer, 2026-11-30: "all our sliders must also be operable with the mouse wheel". Everything marked **(Proposal)** is the lead's and vetoable at the demo.

## User value

As a maker I want to point at any slider, Ratio, Size, Strength, Play position, the colour area and hue, or any value field (Stroke width, opacity, a generator's parameters), and turn the mouse wheel to nudge it, so that I tune a value without aiming at a thumb or touching the keyboard.

## Scope

"Slider" means every control with `role="slider"` and every value field (`role="spinbutton"`, the drag-to-set bar of `docs/design-system.md` "Value field"). Plain number fields without a track (document size, hex, chips) are not sliders and stay as they are. A new slider needs the one hook (criterion 12).

## Acceptance criteria

1. **(Proposal)** A wheel turn over an enabled slider changes it by one **arrow-key step** of that slider, wheel up increases, wheel down decreases. The slider needs no focus. A value field with a `track` curve steps in its own mapping, exactly as its arrow key does.
2. **(Proposal)** Shift makes the step large: the slider's PageUp / PageDown step where it has one (Ratio, Size, Strength, Play position, the Parameters row), else its Shift+arrow step (the other value fields, colour area and hue).
3. **(Proposal)** The wheel is consumed while the pointer is over the slider: the page or panel does not scroll, at the end of the range too (so a panel does not jump when a slider reaches its end). A turn at the end changes nothing and starts no undo step.
4. **(Proposal)** A burst of turns is **one undo step** and shows the live preview like a drag or a held arrow key; the burst ends 350 ms after the last turn. Nothing is written before it ends.
5. A disabled (`aria-disabled`) or read-only (`aria-readonly`) slider ignores the wheel: the event goes on and scrolls as usual.
6. **(Proposal)** A "Mixed" or automatic value becomes a typed value at the first turn, from the position the slider shows (the same as its arrow key does).
7. Ctrl or Cmd plus wheel is left to the browser and the canvas zoom: the slider does nothing and consumes nothing.
8. Sliders inside a modal, the library browser or the library preview behave the same; while an operation runs and the window swallows the wheel, the slider gets none.
9. One turn is one step: a wheel delta of 30 px or more (3 lines, a page counts 300 px), or smaller deltas that add up to 30 px, make one step, never more than one step per event; the first turn of a burst acts at once whatever its size. Shift+wheel is read from the horizontal delta the browser produces; a horizontal swipe without Shift is no turn.
10. The step logic is the slider's own keyboard logic (the wheel presses its arrow key), so a change to a slider's keys changes its wheel too, and the one-commit rule of held keys (`usePreviewGesture`, the Ratio sliders' key run) is the burst's.
11. PageUp and PageDown key-ups commit a held preview like the arrows (they were missing in `usePreviewGesture`; the Parameters row's PageUp was never committed at the key-up).
12. Every slider found by the inventory uses the one hook `useSliderWheel`; a guard test lists the slider files, so a new slider without the hook fails the build.

## Out of scope

Number fields without a track, list scrolling inside a slider's popup, wheel zoom of the canvas, a setting to turn the wheel off (**Proposal**: not needed until a maker asks).

## Links

`ux-notes.md`, `plan.md`, `docs/ui-elements.md` §9, `docs/design-system.md` rows "Slider" and "Background scroll".
