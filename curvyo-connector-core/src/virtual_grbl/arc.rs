//! GRBL 1.1's arcs (`specs/0161-cnc-output` criterion 89, `adrs.md` CN35): `mc_arc` of
//! `motion_control.c`, the arc cut into chords within the arc tolerance `$12` with its
//! small-angle correction; the Toolpath view draws with the same chords.

/// Chords between two exact recomputations (`N_ARC_CORRECTION`).
const ARC_CORRECTION: u32 = 12;
/// The angle under which an arc of equal start and end is a full circle (`ARC_ANGULAR_TRAVEL_EPSILON`).
const ANGULAR_EPSILON: f64 = 5e-7;

/// The points GRBL moves through on the arc from `from` to `target` (machine mm) around the
/// centre `from + offset` in the XY plane with `radius`, clockwise for `G2`: the chords within
/// `tolerance` (`$12`), Z moved linearly, the last point exactly `target`.
#[must_use]
pub fn arc_segments(
    from: [f64; 3],
    target: [f64; 3],
    offset: [f64; 2],
    radius: f64,
    clockwise: bool,
    tolerance: f64,
) -> Vec<[f64; 3]> {
    let centre = [from[0] + offset[0], from[1] + offset[1]];
    let (mut r0, mut r1) = (-offset[0], -offset[1]);
    let (rt0, rt1) = (target[0] - centre[0], target[1] - centre[1]);
    let mut travel = libm::atan2(r0 * rt1 - r1 * rt0, r0 * rt0 + r1 * rt1);
    if clockwise {
        if travel >= -ANGULAR_EPSILON {
            travel -= std::f64::consts::TAU;
        }
    } else if travel <= ANGULAR_EPSILON {
        travel += std::f64::consts::TAU;
    }
    let per = (tolerance * (2.0 * radius - tolerance)).sqrt();
    let segments = (0.5 * travel * radius).abs() / per;
    // invariant: a chord count of an arc within the machine travel is small and not negative
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let segments = if segments.is_finite() {
        segments.floor() as u32
    } else {
        0
    };
    let mut out = Vec::with_capacity(segments as usize + 1);
    if segments > 0 {
        let theta = travel / f64::from(segments);
        let linear = (target[2] - from[2]) / f64::from(segments);
        let mut cos_t = 2.0 - theta * theta;
        let sin_t = theta * 0.166_666_67 * (cos_t + 4.0);
        cos_t *= 0.5;
        let mut count = 0;
        let mut z = from[2];
        for i in 1..segments {
            if count < ARC_CORRECTION {
                let ri = r0 * sin_t + r1 * cos_t;
                r0 = r0 * cos_t - r1 * sin_t;
                r1 = ri;
                count += 1;
            } else {
                let a = f64::from(i) * theta;
                let (sin_i, cos_i) = libm::sincos(a);
                r0 = -offset[0] * cos_i + offset[1] * sin_i;
                r1 = -offset[0] * sin_i - offset[1] * cos_i;
                count = 0;
            }
            z += linear;
            out.push([centre[0] + r0, centre[1] + r1, z]);
        }
    }
    out.push(target);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_circle_is_cut_within_the_tolerance() {
        let points = arc_segments(
            [10.0, 0.0, -1.0],
            [-10.0, 0.0, -1.0],
            [-10.0, 0.0],
            10.0,
            false,
            0.002,
        );
        assert!(points.len() > 50, "{}", points.len());
        let mut from = [10.0, 0.0];
        for p in &points {
            let r = libm::hypot(p[0], p[1]);
            assert!((r - 10.0).abs() < 1e-4, "{r}");
            assert!(p[1] >= -1e-9, "counter-clockwise from the east runs north");
            let mid = [f64::midpoint(from[0], p[0]), f64::midpoint(from[1], p[1])];
            // GRBL rounds the chord count down, so a chord may bulge a little past `$12`.
            assert!(10.0 - libm::hypot(mid[0], mid[1]) <= 0.002_1);
            from = [p[0], p[1]];
        }
        assert_eq!(*points.last().unwrap(), [-10.0, 0.0, -1.0]);
    }

    #[test]
    fn equal_start_and_end_is_a_full_circle() {
        let points = arc_segments(
            [5.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [-5.0, 0.0],
            5.0,
            true,
            0.002,
        );
        assert!(points.iter().any(|p| p[0] < -4.9));
    }
}
