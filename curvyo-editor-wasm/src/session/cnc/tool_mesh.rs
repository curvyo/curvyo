//! The tool of the 3D view (`specs/0161-cnc-output` criterion 116, `adrs.md` CN47): its
//! [`ToolShape`] revolved about its axis as lit triangles.

use curvyo_cnc_core::height_map::ToolShape;
use curvyo_ui_core::Vec3;

use super::panel_frame::ToolVertex;

/// Segments around the axis.
const AROUND: usize = 32;
/// Points along a ball's quarter arc.
const ARC: usize = 8;
/// How far the drawn tool reaches above its tip, in diameters (Proposal).
const LENGTH_DIAMETERS: f64 = 3.0;

/// The profile of `shape` from the tip up: (radius, height above the tip) in mm.
fn profile(shape: ToolShape) -> Vec<(f64, f64)> {
    let r = shape.radius();
    let top = 2.0 * r * LENGTH_DIAMETERS;
    let mut out = vec![(0.0, 0.0)];
    match shape {
        ToolShape::Flat { .. } | ToolShape::Drill { .. } => out.push((r, 0.0)),
        ToolShape::Ball { .. } => {
            for k in 1..=ARC {
                #[allow(clippy::cast_precision_loss)] // a handful of points
                let a = k as f64 / ARC as f64 * std::f64::consts::FRAC_PI_2;
                out.push((r * libm::sin(a), r * (1.0 - libm::cos(a))));
            }
        }
        ToolShape::Vee { tip_r, .. } => {
            out.push((tip_r, 0.0));
            out.push((r, shape.profile(r).unwrap_or(0.0)));
        }
    }
    out.push((r, top));
    out.push((0.0, top));
    out
}

/// The triangles of `shape` with its tip at `tip`, each vertex with its face's normal.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // the shader takes f32
pub(in crate::session) fn tool_triangles(shape: ToolShape, tip: Vec3) -> Vec<ToolVertex> {
    let rings = profile(shape);
    let mut out = Vec::with_capacity(rings.len() * AROUND * 6);
    let point = |(r, h): (f64, f64), k: usize| {
        let a = k as f64 / AROUND as f64 * std::f64::consts::TAU;
        [
            tip.x + r * libm::cos(a),
            tip.y + r * libm::sin(a),
            tip.z + h,
        ]
    };
    let mut face = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-12 {
            return;
        }
        for p in [a, b, c] {
            out.push([
                p[0] as f32,
                p[1] as f32,
                p[2] as f32,
                (n[0] / len) as f32,
                (n[1] / len) as f32,
                (n[2] / len) as f32,
            ]);
        }
    };
    for pair in rings.windows(2) {
        for k in 0..AROUND {
            let (a, b) = (point(pair[0], k), point(pair[0], k + 1));
            let (c, d) = (point(pair[1], k), point(pair[1], k + 1));
            face(a, c, b);
            face(b, c, d);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c116_the_tool_stands_on_its_tip_within_its_radius() {
        for shape in [
            ToolShape::Flat { r: 1.5 },
            ToolShape::Ball { r: 1.5 },
            ToolShape::Vee {
                half_tan: 1.0,
                tip_r: 0.0,
                r: 6.35,
            },
        ] {
            let tip = Vec3::new(10.0, 20.0, -3.0);
            let t = tool_triangles(shape, tip);
            assert!(!t.is_empty() && t.len().is_multiple_of(3));
            #[allow(clippy::cast_possible_truncation)]
            let r = shape.radius() as f32;
            for v in &t {
                let (dx, dy) = (v[0] - 10.0, v[1] - 20.0);
                assert!((dx * dx + dy * dy).sqrt() <= r + 1e-3);
                assert!(v[2] >= -3.0 - 1e-4, "never below the tip");
            }
            // Its lowest points are the tip's.
            let lowest = t.iter().map(|v| v[2]).fold(f32::INFINITY, f32::min);
            assert!((lowest + 3.0).abs() < 1e-4);
        }
    }
}
