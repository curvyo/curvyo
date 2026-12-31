//! Reads an SVG `transform` list into a matrix, with every angle function from `libm`.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::f64::consts::PI;

use kurbo::Affine;
use svgtypes::{TransformListParser, TransformListToken};

/// The matrix of a `transform` attribute, `None` for text that is not a valid transform list.
///
/// The list is read by `svgtypes`' token parser and multiplied left to right exactly as
/// `svgtypes::Transform` does, but `rotate`, `skewX` and `skewY` use `libm`, so the bytes are the
/// same on every system (ADR vtqk). An empty list is the identity.
pub(crate) fn parse(text: &str) -> Option<Affine> {
    let mut ts = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for token in TransformListParser::from(text) {
        let next = match token.ok()? {
            TransformListToken::Matrix { a, b, c, d, e, f } => [a, b, c, d, e, f],
            TransformListToken::Translate { tx, ty } => [1.0, 0.0, 0.0, 1.0, tx, ty],
            TransformListToken::Scale { sx, sy } => [sx, 0.0, 0.0, sy, 0.0, 0.0],
            TransformListToken::Rotate { angle } => {
                let v = angle * (PI / 180.0);
                let a = libm::cos(v);
                let b = libm::sin(v);
                [a, b, -b, a, 0.0, 0.0]
            }
            TransformListToken::SkewX { angle } => {
                [1.0, 0.0, libm::tan(angle * (PI / 180.0)), 1.0, 0.0, 0.0]
            }
            TransformListToken::SkewY { angle } => {
                [1.0, libm::tan(angle * (PI / 180.0)), 0.0, 1.0, 0.0, 0.0]
            }
        };
        ts = multiply(&ts, &next);
    }
    Some(Affine::new(ts))
}

/// `ts1 * ts2` in the operation order of `svgtypes`, so plain matrices give the same bits.
fn multiply(ts1: &[f64; 6], ts2: &[f64; 6]) -> [f64; 6] {
    let [a1, b1, c1, d1, e1, f1] = *ts1;
    let [a2, b2, c2, d2, e2, f2] = *ts2;
    [
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
        a1 * e2 + c1 * f2 + e1,
        b1 * e2 + d1 * f2 + f1,
    ]
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "tests assert by panicking")]
mod tests {
    use super::*;

    const DEG: f64 = PI / 180.0;

    fn coeffs(text: &str) -> [f64; 6] {
        parse(text).expect("a valid list").as_coeffs()
    }

    #[test]
    fn plain_matrices_are_read_exactly() {
        assert_eq!(coeffs(""), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(
            coeffs("matrix(1 2 3 4 5 6)"),
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]
        );
        assert_eq!(coeffs("translate(7 8)"), [1.0, 0.0, 0.0, 1.0, 7.0, 8.0]);
        assert_eq!(coeffs("translate(7)"), [1.0, 0.0, 0.0, 1.0, 7.0, 0.0]);
        assert_eq!(coeffs("scale(2 3)"), [2.0, 0.0, 0.0, 3.0, 0.0, 0.0]);
        assert_eq!(coeffs("scale(2)"), [2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
        // The first item is the outermost: a point is scaled first, then moved.
        assert_eq!(
            coeffs("translate(10 20) scale(2)"),
            [2.0, 0.0, 0.0, 2.0, 10.0, 20.0]
        );
        assert_eq!(
            coeffs("scale(2) translate(10 20)"),
            [2.0, 0.0, 0.0, 2.0, 20.0, 40.0]
        );
    }

    #[test]
    fn rotate_uses_libm_bits() {
        let v = 45.0 * DEG;
        let (s, c) = (libm::sin(v), libm::cos(v));
        assert_eq!(coeffs("rotate(45)"), [c, s, -s, c, 0.0, 0.0]);
        let v = 90.0 * DEG;
        assert_eq!(
            coeffs("rotate(90)"),
            [
                libm::cos(v),
                libm::sin(v),
                -libm::sin(v),
                libm::cos(v),
                0.0,
                0.0
            ]
        );
    }

    #[test]
    fn rotate_about_a_point_is_translate_rotate_translate() {
        let about = coeffs("rotate(30 10 20)");
        let chain = coeffs("translate(10 20) rotate(30) translate(-10 -20)");
        assert_eq!(about, chain);
        // The centre stays where it is, to within the last digits of `libm`.
        let m = parse("rotate(30 10 20)").expect("valid");
        let p = m * kurbo::Point::new(10.0, 20.0);
        assert!((p.x - 10.0).abs() < 1e-12 && (p.y - 20.0).abs() < 1e-12);
    }

    #[test]
    fn skews_use_libm_tan() {
        let t = libm::tan(30.0 * DEG);
        assert_eq!(coeffs("skewX(30)"), [1.0, 0.0, t, 1.0, 0.0, 0.0]);
        assert_eq!(coeffs("skewY(30)"), [1.0, t, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_bad_list_is_none() {
        assert!(parse("rotate(").is_none());
        assert!(parse("spin(3)").is_none());
        assert!(parse("translate(1 2) nonsense").is_none());
    }

    #[test]
    fn commas_and_no_spaces_read_like_spaces() {
        assert_eq!(
            coeffs("translate(7,8)scale(2,3)"),
            coeffs("translate(7 8) scale(2 3)")
        );
        assert_eq!(
            coeffs("matrix(1,2,3,4,5,6)"),
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]
        );
    }
}
