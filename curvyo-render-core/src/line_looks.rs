//! Two screen-constant line looks of the plotter's tools (`specs/0159-cutting-plotter`
//! `ux-notes.md` 20.3), shared by the Operations view and the Toolpath view: a line in a repeating
//! dash pattern, and a stylised wave centred on a line. Both carry their phase along a run.

use curvyo_document_core::Point;

use crate::DrawList;
use crate::color::RgbaColor;
use crate::glyphs::push_thick_line;

/// Engrave's dash-dot in px: 6 on, 2 off, a 1.5 dot, 2 off (`ux-notes.md` 20.3).
pub const ENGRAVE_PATTERN_PX: [f64; 4] = [6.0, 2.0, 1.5, 2.0];
/// Wavy's wave in px: 2 amplitude, 8 wavelength (`ux-notes.md` 20.3).
pub const WAVY_WAVE_PX: (f64, f64) = (2.0, 8.0);

/// Draws `a` to `b` in `pattern` (on, off, on, off ... in mm), starting `phase` mm into it;
/// returns the phase at `b`.
pub fn push_pattern_line(
    list: &mut DrawList,
    (a, b): (Point, Point),
    width: f64,
    color: RgbaColor,
    pattern: &[f64],
    phase: f64,
) -> f64 {
    let length = a.vector_to(b).length();
    let period: f64 = pattern.iter().sum();
    if !length.is_finite() || length <= 0.0 || period <= 0.0 {
        return phase;
    }
    let step = a.vector_to(b).scaled(1.0 / length);
    let mut at = -phase;
    'walk: loop {
        for (index, &part) in pattern.iter().enumerate() {
            if at >= length {
                break 'walk;
            }
            let (start, end) = (at.max(0.0), (at + part).min(length));
            if index % 2 == 0 && end > start {
                push_thick_line(
                    list,
                    a.translated(step.scaled(start)),
                    a.translated(step.scaled(end)),
                    width,
                    color,
                );
            }
            at += part;
        }
    }
    (phase + length) % period
}

/// Draws `a` to `b` as a wave of `(amplitude, wavelength)` mm centred on it, starting `phase` mm
/// into a wavelength, in pieces of at most an eighth of the wavelength; returns the phase at `b`.
pub fn push_wave_line(
    list: &mut DrawList,
    (a, b): (Point, Point),
    width: f64,
    color: RgbaColor,
    (amplitude, wavelength): (f64, f64),
    phase: f64,
) -> f64 {
    let length = a.vector_to(b).length();
    if !length.is_finite() || length <= 0.0 || wavelength <= 0.0 {
        return phase;
    }
    let step = a.vector_to(b).scaled(1.0 / length);
    let normal = curvyo_document_core::Vec2::new(-step.y, step.x);
    let at = |t: f64| {
        let wave = libm::sin(std::f64::consts::TAU * (phase + t) / wavelength) * amplitude;
        a.translated(step.scaled(t)).translated(normal.scaled(wave))
    };
    let piece = wavelength / 8.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a positive finite ratio; a page-sized line at a fine zoom stays far below u32::MAX
    let pieces = (length / piece).ceil().clamp(1.0, f64::from(u32::MAX)) as u32;
    let mut from = at(0.0);
    for k in 1..=pieces {
        let to = at(length * f64::from(k) / f64::from(pieces));
        push_thick_line(list, from, to, width, color);
        from = to;
    }
    (phase + length) % wavelength
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_line_draws_its_on_parts_and_carries_the_phase() {
        let mut list = DrawList::default();
        let (a, b) = (Point::new(0.0, 0.0), Point::new(23.0, 0.0));
        let phase = push_pattern_line(
            &mut list,
            (a, b),
            1.0,
            crate::OP_INK,
            &ENGRAVE_PATTERN_PX,
            0.0,
        );
        assert!((phase - 0.0).abs() < 1e-9, "two whole periods of 11.5");
        // Four on parts, two triangles each.
        assert_eq!(list.triangles.len(), 4 * 6);
    }

    #[test]
    fn a_wave_stays_within_its_amplitude_of_the_line() {
        let mut list = DrawList::default();
        let (a, b) = (Point::new(0.0, 0.0), Point::new(16.0, 0.0));
        push_wave_line(&mut list, (a, b), 0.1, crate::OP_CUT, WAVY_WAVE_PX, 0.0);
        assert_ne!(list.triangles.len(), 0);
        assert!(
            list.triangles.iter().all(|v| v.position.y.abs() <= 2.1),
            "amplitude 2"
        );
        assert!(list.triangles.iter().any(|v| v.position.y.abs() > 1.9));
    }
}
