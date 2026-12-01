//! Perforate's dashes (`specs/0159-cutting-plotter` criterion 33, `adrs.md` PL13): a flattened
//! path cut into dashes of the Cut length with gaps of the Gap length between them, both stretched
//! so that no short piece is left at the seam or the ends.

use curvyo_geometry_core::{MeasuredPolyline, PointUm};

use crate::operation_options::DashLengths;

/// The dashes of the path `points` (a closed path does not repeat its first point), each an open
/// run of points in the path's drawn direction, the first starting at its first point.
///
/// On a closed path of length L there are n = max(1, round(L / (Cut + Gap))) dash-and-gap
/// periods, on an open one n = max(1, round((L + Gap) / (Cut + Gap))) dashes and n - 1 gaps
/// ending on its last point; a path shorter than Cut is one piece, the whole path.
#[must_use]
pub fn dashes(points: &[PointUm], closed: bool, lengths: DashLengths) -> Vec<Vec<PointUm>> {
    let measured = MeasuredPolyline::new(points.to_vec(), closed);
    let length = measured.length();
    let (cut, gap) = (lengths.cut.um(), lengths.gap.um());
    if length <= 0.0 || length < cut || cut + gap <= 0.0 {
        let mut whole = points.to_vec();
        if closed && let Some(&first) = points.first() {
            whole.push(first);
        }
        return vec![whole];
    }
    let period = cut + gap;
    let (count, stretch) = if closed {
        let n = (length / period).round().max(1.0);
        (n, length / (n * period))
    } else {
        let n = ((length + gap) / period).round().max(1.0);
        (n, length / (n * cut + (n - 1.0) * gap))
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a count of at least 1 and at most the path's length over 0.4 mm
    let count = count as usize;
    let arcs = measured.vertex_arcs();
    (0..count)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            // exact: a dash index far below 2^53
            let start = i as f64 * period * stretch;
            let end = (start + cut * stretch).min(length);
            let mut dash = vec![measured.point_um(start)];
            let inner = arcs
                .iter()
                .zip(measured.points())
                .filter(|(arc, _)| **arc > start && **arc < end);
            for (_, &p) in inner {
                dash.push(p);
            }
            dash.push(if end >= length && !closed {
                measured.points()[measured.points().len() - 1]
            } else {
                measured.point_um(end)
            });
            dash.dedup();
            dash
        })
        .filter(|dash| dash.len() >= 2)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation_options::Hundredths;

    fn lengths() -> DashLengths {
        DashLengths {
            cut: Hundredths::new(200),
            gap: Hundredths::new(100),
        }
    }

    fn arc_mm(path: &[PointUm]) -> f64 {
        path.windows(2).map(|w| w[0].distance_mm(w[1])).sum()
    }

    #[test]
    fn a_40_mm_square_gets_53_stretched_dashes() {
        let square = [
            PointUm::new(0, 0),
            PointUm::new(40_000, 0),
            PointUm::new(40_000, 40_000),
            PointUm::new(0, 40_000),
        ];
        let dashes = dashes(&square, true, lengths());
        assert_eq!(dashes.len(), 53, "criterion 33");
        assert_eq!(
            dashes[0][0],
            PointUm::new(0, 0),
            "starts at the first point"
        );
        for dash in &dashes {
            let d = arc_mm(dash);
            assert!((d - 2.013).abs() <= 0.005, "dash {d}");
        }
        let gaps: f64 = 160.0 - dashes.iter().map(|d| arc_mm(d)).sum::<f64>();
        assert!((gaps / 53.0 - 1.006).abs() <= 0.005, "gap {}", gaps / 53.0);
    }

    #[test]
    fn a_100_mm_open_line_starts_and_ends_with_a_dash() {
        let line = [PointUm::new(0, 0), PointUm::new(100_000, 0)];
        let dashes = dashes(&line, false, lengths());
        assert_eq!(dashes.len(), 34, "criterion 33");
        for dash in &dashes {
            assert!((arc_mm(dash) - 1.980).abs() <= 0.005, "{}", arc_mm(dash));
        }
        assert_eq!(dashes[0][0], PointUm::new(0, 0));
        assert_eq!(dashes[33][1], PointUm::new(100_000, 0));
    }

    #[test]
    fn a_path_shorter_than_the_cut_length_is_cut_whole() {
        let line = [PointUm::new(0, 0), PointUm::new(1_500, 0)];
        assert_eq!(dashes(&line, false, lengths()), vec![line.to_vec()]);
    }
}
