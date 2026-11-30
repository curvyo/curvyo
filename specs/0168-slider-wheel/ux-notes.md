# 0168 Slider wheel: UX notes

Lead, 2026-11-30 (UX role merged, short; every choice **(Proposal)**).

1. **Where.** Under the pointer, no focus needed and none taken; the thumb's hover tint already shows which slider the wheel will act on. No new visual, no tooltip line, no label (customer rules: no operating tips).
2. **How much.** One notch is the keyboard step the slider's tooltip names ("Shift: coarse"); Shift is the large step. Wheel up increases, as the arrow up key does and as most sliders in other tools.
3. **No jump.** The panel does not scroll while the pointer is over a slider, also at its end. The cost: scrolling a long panel with the wheel changes a slider the pointer passes over. A wheel turn that starts over the panel's scroll gutter or a label is not affected. If the demo shows this is a nuisance, the alternative is to let the event through at the end of the range (Frage if wanted).
4. **Undo.** A burst (350 ms idle ends it) is one history entry and shows the live preview, so a quick flick is one undo step, not twenty.
5. **Disabled, read-only, Ctrl.** They scroll or zoom as before; nothing is blocked that was free.
6. **Help text.** The slider tooltips' second line ("Click to set, double-click to type, drag to change ...") gets no wheel sentence: the wheel is the expected behaviour of a slider, not a feature to explain.
