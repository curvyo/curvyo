//! Thin host bridge for the slider curves of `curvyo_ui_core::slider_curve`. The numbers are the
//! core's (`libm`, the same on every system); this file only hands them over.

use curvyo_ui_core::slider_curve as curve;
use wasm_bindgen::prelude::*;

/// The value at position `p` (0 to 1) of a log track from `min` to `max`.
#[wasm_bindgen]
#[must_use]
pub fn slider_log_track_value(min: f64, max: f64, p: f64) -> f64 {
    curve::log_track_value(min, max, p)
}

/// The position (0 to 1) of `v` on a log track from `min` to `max`.
#[wasm_bindgen]
#[must_use]
pub fn slider_log_track_position(min: f64, max: f64, v: f64) -> f64 {
    curve::log_track_position(min, max, v)
}

/// The share of the span at position `p` of the generator sliders' hundred curve.
#[wasm_bindgen]
#[must_use]
pub fn slider_hundred_curve_value(p: f64) -> f64 {
    curve::hundred_curve_value(p)
}

/// The position of the share `t` of the span on the hundred curve (-1 below its left end).
#[wasm_bindgen]
#[must_use]
pub fn slider_hundred_curve_position(t: f64) -> f64 {
    curve::hundred_curve_position(t)
}

/// The Levels gamma whose mid grey sits at fraction `t` between the black and white points.
#[wasm_bindgen]
#[must_use]
pub fn slider_levels_gamma(t: f64) -> f64 {
    curve::levels_gamma(t)
}

/// The fraction between the black and white points at which `gamma` puts mid grey.
#[wasm_bindgen]
#[must_use]
pub fn slider_levels_mid(gamma: f64) -> f64 {
    curve::levels_mid(gamma)
}
