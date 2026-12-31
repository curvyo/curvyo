// The curves of the logarithmic sliders, from `curvyo-ui-core`'s `slider_curve` through the wasm
// module (ADR vtqk decision 7, task 6.4b): `Math.log`, `Math.pow` and `**` are approximated
// differently by the engines of the desktop app, and these curves decide stored numbers (a log
// bar's value, Levels' gamma). The relative path is on purpose: Node's test runner does not
// resolve the `@/` alias. Every caller runs after the wasm module is initialised (a slider is
// drawn inside an open editing session); a node test imports `tests/support/wasm.ts` first.

import {
  slider_hundred_curve_position,
  slider_hundred_curve_value,
  slider_levels_gamma,
  slider_levels_mid,
  slider_log_track_position,
  slider_log_track_value,
} from "../wasm-bindings/curvyo_editor_wasm.js";

/** The value at position `p` (0 to 1) of a log track from `min` to `max`. */
export const logTrackValue = (min: number, max: number, p: number): number => slider_log_track_value(min, max, p);

/** The position (0 to 1) of `v` on a log track from `min` to `max`. */
export const logTrackPosition = (min: number, max: number, v: number): number =>
  slider_log_track_position(min, max, v);

/** The share of the span at position `p` of the generator sliders' hundred curve. */
export const hundredCurveValue = (p: number): number => slider_hundred_curve_value(p);

/** The position of the share `t` of the span on the hundred curve; -1 below its left end. */
export const hundredCurvePosition = (t: number): number => slider_hundred_curve_position(t);

/** The Levels gamma whose mid grey sits at fraction `t` between the black and white points. */
export const levelsGamma = (t: number): number => slider_levels_gamma(t);

/** The fraction between the black and white points at which `gamma` puts mid grey. */
export const levelsMid = (gamma: number): number => slider_levels_mid(gamma);
