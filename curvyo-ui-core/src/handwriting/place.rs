//! The converted text's size and origin from the written lines (ADR 0095 W7, W8;
//! `specs/0158-pen-display` slice 6 criteria 10, 14).

use curvyo_document_core::{Length, Point};

use super::lines::WrittenLine;

/// A line whose mean character confidence is below this is not read (criterion 14, Proposal).
pub const MIN_HAND_CONFIDENCE: f64 = 0.5;
/// The x-height to capital-height ratio of a face without an "x" or "H" (Proposal).
pub const FALLBACK_X_TO_CAP: f64 = 0.7;
/// The smallest and largest text size, mm.
const MIN_SIZE_MM: f64 = 0.1;
const MAX_SIZE_MM: f64 = 2000.0;
/// The size is rounded to this step, mm.
const SIZE_STEP_MM: f64 = 0.1;

/// Whether a line read as `text` with `mean_confidence` counts as read: not empty after trimming
/// and at least [`MIN_HAND_CONFIDENCE`] sure.
#[must_use]
pub fn line_is_read(text: &str, mean_confidence: f64) -> bool {
    !text.trim().is_empty() && mean_confidence >= MIN_HAND_CONFIDENCE
}

/// Whether `text` holds a letter that reaches the capital height: a capital, a digit, ß or an
/// ascender letter (b d f h k l t).
#[must_use]
pub fn reaches_cap_height(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_uppercase() || c.is_ascii_digit() || "ßbdfhklt".contains(c))
}

/// The text size from the read lines `(H, text)`: the median H, a line of x-height letters only
/// divided by `x_to_cap` (the face's x-height over its capital height), rounded to 0.1 mm and
/// clamped to 0.1 to 2000 mm; `None` for no line.
#[must_use]
pub fn text_size(read: &[(Length, &str)], x_to_cap: f64) -> Option<Length> {
    let ratio = if x_to_cap > 0.0 && x_to_cap.is_finite() {
        x_to_cap
    } else {
        FALLBACK_X_TO_CAP
    };
    let mut heights: Vec<f64> = read
        .iter()
        .map(|&(h, text)| {
            if reaches_cap_height(text) {
                h.as_mm()
            } else {
                h.as_mm() / ratio
            }
        })
        .collect();
    heights.sort_by(f64::total_cmp);
    let n = heights.len();
    let median = match n {
        0 => return None,
        _ if n % 2 == 1 => heights[n / 2],
        _ => f64::midpoint(heights[n / 2 - 1], heights[n / 2]),
    };
    let rounded = (median / SIZE_STEP_MM).round() * SIZE_STEP_MM;
    Some(Length::from_mm(rounded.clamp(MIN_SIZE_MM, MAX_SIZE_MM)))
}

/// The text's origin: the first read line's baseline at the ink's left edge `left_x`, moved
/// left by the laid-out first glyph's left bearing `bearing` so that the text's ink starts where
/// the writing did. The text stays level.
#[must_use]
pub fn text_origin(first: &WrittenLine, left_x: f64, bearing: Length) -> Point {
    Point::new(left_x - bearing.as_mm(), first.baseline.y_at(left_x))
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::Angle;

    use super::*;
    use crate::handwriting::baseline::Baseline;

    #[test]
    fn empty_or_unsure_lines_are_not_read() {
        assert!(line_is_read("Haus", 0.5));
        assert!(!line_is_read("Haus", 0.49));
        assert!(!line_is_read("  ", 1.0));
    }

    #[test]
    fn the_size_is_the_median_h_and_x_height_lines_are_scaled_up() {
        let h = Length::from_mm;
        assert_eq!(text_size(&[(h(6.04), "Haus")], 0.6), Some(h(6.0)));
        assert_eq!(text_size(&[(h(3.0), "noon")], 0.6), Some(h(5.0)));
        let size = text_size(&[(h(5.0), "A"), (h(7.0), "B"), (h(9.0), "C")], 0.6);
        assert_eq!(size, Some(h(7.0)));
        assert_eq!(text_size(&[], 0.6), None);
        assert_eq!(text_size(&[(h(3.0), "noon")], 0.0), Some(h(4.3)));
    }

    #[test]
    fn the_origin_is_on_the_first_baseline_at_the_left_edge_minus_the_bearing() {
        let line = WrittenLine {
            strokes: vec![0],
            marks: Vec::new(),
            kept: Vec::new(),
            h: Length::from_mm(6.0),
            baseline: Baseline {
                origin: Point::new(10.0, 20.0),
                angle: Angle::from_radians(0.1),
            },
        };
        let o = text_origin(&line, 10.0, Length::from_mm(0.5));
        assert!((o.x - 9.5).abs() < 1e-9 && (o.y - 20.0).abs() < 1e-9);
    }
}
