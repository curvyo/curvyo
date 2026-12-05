//! Draws a [`ScanScene`] as a grey bitmap at 10 pixels per module (ADR 0108 amendment A4 steps 2 and
//! 3): the outlines are turned and tilted as points, flattened (cubics at 12 steps, a straight
//! cubic as one line), filled by a scanline over an edge table with the non-zero rule at the pixel
//! centres, and every layer's colour becomes its grey level. Only `+ - * /` and `libm` are used,
//! so the same scene gives the same bytes native and in wasm.

use curvyo_document_core::Point;

use super::conditions::{Conditions, PIXELS_PER_MODULE};
use super::contrast::grey_of;
use super::scene::{Ink, Layer, RAMP_LEN, Role, ScanScene};

/// The most pixels along either side of the window (a version-40 code at the full raster is 1,890).
const MAX_SIDE: usize = 4_000;

/// A picture and, until it is downsampled, what lies under the ink and where the ink is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rendered {
    pub(crate) w: usize,
    pub(crate) h: usize,
    /// The grey levels, row by row.
    pub(crate) grey: Vec<u8>,
    /// The grey levels of the ground layers alone (what erosion shows again).
    pub(crate) under: Vec<u8>,
    /// Whether an ink layer covers the pixel's centre.
    pub(crate) mask: Vec<bool>,
}

/// The projective map of the geometry conditions on module units around the symbol's centre:
/// the rotation first, then the tilt about the horizontal axis seen from a camera two symbol
/// widths away. Row-major 3 x 3.
#[derive(Debug, Clone, Copy)]
struct Homography([f64; 9]);

impl Homography {
    fn new(conditions: Conditions, width: f64) -> Self {
        let rad = |degrees: i32| f64::from(degrees) * core::f64::consts::PI / 180.0;
        let (sin, cos) = (
            libm::sin(rad(conditions.rotation)),
            libm::cos(rad(conditions.rotation)),
        );
        let (ts, tc) = (
            libm::sin(rad(conditions.tilt)),
            libm::cos(rad(conditions.tilt)),
        );
        let camera = 2.0 * width.max(1.0);
        // tilt * rotation
        Self([
            cos,
            -sin,
            0.0,
            sin * tc,
            cos * tc,
            0.0,
            -sin * ts / camera,
            -cos * ts / camera,
            1.0,
        ])
    }

    fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.0;
        let w = m[6] * x + m[7] * y + m[8];
        (
            (m[0] * x + m[1] * y + m[2]) / w,
            (m[3] * x + m[4] * y + m[5]) / w,
        )
    }

    fn inverse(&self) -> Self {
        let m = &self.0;
        let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
            + m[2] * (m[3] * m[7] - m[4] * m[6]);
        let d = if det.abs() < 1e-12 { 1.0 } else { det };
        Self([
            (m[4] * m[8] - m[5] * m[7]) / d,
            (m[2] * m[7] - m[1] * m[8]) / d,
            (m[1] * m[5] - m[2] * m[4]) / d,
            (m[5] * m[6] - m[3] * m[8]) / d,
            (m[0] * m[8] - m[2] * m[6]) / d,
            (m[2] * m[3] - m[0] * m[5]) / d,
            (m[3] * m[7] - m[4] * m[6]) / d,
            (m[1] * m[6] - m[0] * m[7]) / d,
            (m[0] * m[4] - m[1] * m[3]) / d,
        ])
    }
}

/// How a layer is coloured.
enum Paint {
    Grey(u8),
    Ramp { greys: Vec<u8>, layer: usize },
}

/// The window: the transformed square of the symbol, its quiet zone and two modules more, as the
/// module-unit corner and the pixel size.
fn window(scene: &ScanScene, h: &Homography) -> ((f64, f64), (usize, usize)) {
    let half = (f64::from(scene.width) + 2.0 * f64::from(scene.quiet) + 4.0) / 2.0;
    let corners =
        [(-half, -half), (half, -half), (half, half), (-half, half)].map(|(x, y)| h.apply(x, y));
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (x, y) in corners {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let per = f64::from(PIXELS_PER_MODULE);
    // invariant: the side is at least 4 modules and at most a few hundred, so the cast fits.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = |lo: f64, hi: f64| (((hi - lo) * per - 1e-6).ceil().max(1.0) as usize).min(MAX_SIDE);
    (lo, (size(lo.0, hi.0), size(lo.1, hi.1)))
}

/// The polygons of `layer` in pixels: flattened, turned and tilted, the module unit scaled to
/// pixels from the window corner `origin`.
fn polygons(
    layer: &Layer,
    scene: &ScanScene,
    h: &Homography,
    origin: (f64, f64),
) -> Vec<Vec<(f64, f64)>> {
    let per = f64::from(PIXELS_PER_MODULE);
    let to_px = |x: f64, y: f64| {
        let (mx, my) = h.apply(x / scene.module_mm, y / scene.module_mm);
        ((mx - origin.0) * per, (my - origin.1) * per)
    };
    layer
        .paths
        .iter()
        .filter(|numbers| numbers.len() >= 2 && (numbers.len() - 2) % 6 == 0)
        .map(|numbers| {
            let mut points = vec![to_px(numbers[0], numbers[1])];
            let mut from = (numbers[0], numbers[1]);
            for cubic in numbers[2..].as_chunks::<6>().0 {
                let (c1, c2, to) = (
                    (cubic[0], cubic[1]),
                    (cubic[2], cubic[3]),
                    (cubic[4], cubic[5]),
                );
                let steps = if c1 == from && c2 == to { 1 } else { 12 };
                for step in 1..=steps {
                    let t = f64::from(step) / f64::from(steps);
                    let u = 1.0 - t;
                    let at = |a: f64, b: f64, c: f64, d: f64| {
                        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                    };
                    points.push(to_px(
                        at(from.0, c1.0, c2.0, to.0),
                        at(from.1, c1.1, c2.1, to.1),
                    ));
                }
                from = to;
            }
            points
        })
        .collect()
}

/// Fills `polygons` under the non-zero rule at the pixel centres of a `w` x `h` window, calling
/// `paint(row, from, to)` for every run of covered pixels.
#[allow(clippy::cast_precision_loss)] // the window is at most 4,000 pixels a side
fn fill(
    polygons: &[Vec<(f64, f64)>],
    w: usize,
    h: usize,
    mut paint: impl FnMut(usize, usize, usize),
) {
    let mut rows: Vec<Vec<(f64, i32)>> = vec![Vec::new(); h];
    for polygon in polygons {
        let closed = polygon.iter().zip(polygon.iter().cycle().skip(1));
        for (&(x0, y0), &(x1, y1)) in closed.take(polygon.len()) {
            // A horizontal edge (the same stored number twice) crosses no pixel centre.
            #[allow(clippy::float_cmp)]
            if y0 == y1 {
                continue;
            }
            let (lo, hi, dir) = if y0 < y1 { (y0, y1, 1) } else { (y1, y0, -1) };
            // The pixel rows whose centre `r + 0.5` lies in `lo <= y < hi`.
            // invariant: both bounds are clamped to `0..=h` before the cast.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (first, last) = (
                (lo - 0.5).ceil().clamp(0.0, h as f64) as usize,
                (hi - 0.5).ceil().clamp(0.0, h as f64) as usize,
            );
            let slope = (x1 - x0) / (y1 - y0);
            for (row, crossings) in rows.iter_mut().enumerate().take(last).skip(first) {
                #[allow(clippy::cast_precision_loss)]
                let y = row as f64 + 0.5;
                crossings.push((x0 + (y - y0) * slope, dir));
            }
        }
    }
    for (row, crossings) in rows.iter_mut().enumerate() {
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding != 0 {
                // invariant: clamped to `0..=w` before the cast.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (from, to) = (
                    (pair[0].0 - 0.5).ceil().clamp(0.0, w as f64) as usize,
                    ((pair[1].0 - 0.5).floor() + 1.0).clamp(0.0, w as f64) as usize,
                );
                if from < to {
                    paint(row, from, to);
                }
            }
        }
    }
}

/// The scene as a grey picture under the geometry conditions of `conditions`.
pub(crate) fn render(scene: &ScanScene, conditions: Conditions) -> Rendered {
    let c = conditions.clamped();
    let h = Homography::new(c, f64::from(scene.width));
    let (origin, (w, rows)) = window(scene, &h);
    let inverse = h.inverse();
    let mut under = vec![grey_of(scene.ground); w * rows];
    let mut grey = Vec::new();
    let mut mask = vec![false; w * rows];
    for role in [Role::Ground, Role::Ink] {
        if role == Role::Ink {
            grey.clone_from(&under);
        }
        for (index, layer) in scene
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| l.role == role)
        {
            let paint = match &layer.ink {
                Ink::Solid(colour) => Paint::Grey(grey_of(*colour)),
                Ink::Gradient(gradient) => Paint::Ramp {
                    greys: gradient.ramp.iter().map(|c| grey_of(*c)).collect(),
                    layer: index,
                },
            };
            let target = if role == Role::Ground {
                &mut under
            } else {
                &mut grey
            };
            let polys = polygons(layer, scene, &h, origin);
            fill(&polys, w, rows, |row, from, to| {
                for x in from..to {
                    let at = row * w + x;
                    target[at] = match &paint {
                        Paint::Grey(g) => *g,
                        Paint::Ramp { greys, layer } => {
                            ramp_grey(greys, scene, *layer, &inverse, origin, (x, row))
                        }
                    };
                    if role == Role::Ink {
                        mask[at] = true;
                    }
                }
            });
        }
    }
    Rendered {
        w,
        h: rows,
        grey,
        under,
        mask,
    }
}

/// The grey of a gradient layer at pixel `(x, row)`: the pixel centre back through the geometry
/// conditions into the frame of the scene, then the layer's map into gradient space.
fn ramp_grey(
    greys: &[u8],
    scene: &ScanScene,
    layer: usize,
    inverse: &Homography,
    origin: (f64, f64),
    (x, row): (usize, usize),
) -> u8 {
    let Ink::Gradient(gradient) = &scene.layers[layer].ink else {
        return 0;
    };
    let per = f64::from(PIXELS_PER_MODULE);
    #[allow(clippy::cast_precision_loss)]
    let (mx, my) = (
        (x as f64 + 0.5) / per + origin.0,
        (row as f64 + 0.5) / per + origin.1,
    );
    let (sx, sy) = inverse.apply(mx, my);
    let q = gradient
        .map
        .apply_point(Point::new(sx * scene.module_mm, sy * scene.module_mm));
    let t = if gradient.radial {
        libm::sqrt(q.x * q.x + q.y * q.y)
    } else {
        q.x
    };
    #[allow(clippy::cast_precision_loss)]
    let last = (RAMP_LEN - 1) as f64;
    // invariant: `t` is clamped to `0..=1` (a NaN reads as 0), so the index is `0..=255`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = if t.is_nan() {
        0
    } else {
        (t.clamp(0.0, 1.0) * last + 0.5).floor() as usize
    };
    greys.get(index).copied().unwrap_or(0)
}
