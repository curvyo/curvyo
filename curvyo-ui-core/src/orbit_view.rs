//! The orbit camera of the CNC 3D view (`specs/0161-cnc-output` criterion 117, `adrs.md` CN47,
//! `ux-notes.md` 25.3): a perspective camera that orbits, zooms and pans about a work area.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

/// A point or direction in work millimetres: X right, Y away from the front, Z up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    /// X in mm.
    pub x: f64,
    /// Y in mm.
    pub y: f64,
    /// Z in mm.
    pub z: f64,
}

impl Vec3 {
    /// `(x, y, z)` mm.
    #[must_use]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    fn scale(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }

    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    fn unit(self) -> Self {
        let len = self.dot(self).sqrt();
        if len > 0.0 {
            self.scale(1.0 / len)
        } else {
            self
        }
    }
}

/// The lowest elevation above the work plane, degrees (UX 25.3).
pub const MIN_ELEVATION_DEG: f64 = 5.0;
/// The highest elevation: straight down.
pub const MAX_ELEVATION_DEG: f64 = 90.0;
/// The start view's elevation.
pub const START_ELEVATION_DEG: f64 = 45.0;
/// The nearest zoom, as a share of the start distance.
pub const MIN_ZOOM: f64 = 0.1;
/// The farthest zoom, as a multiple of the start distance.
pub const MAX_ZOOM: f64 = 50.0;
/// The vertical field of view, degrees.
pub const FOV_DEG: f64 = 40.0;
/// The margin around the work area in the start view, as a share of its size.
const MARGIN: f64 = 0.1;
/// Degrees of orbit per screen px of drag.
const DEG_PER_PX: f64 = 0.3;

/// A column-major 4 × 4 matrix, as the shader takes it.
pub type Matrix = [[f32; 4]; 4];

/// The camera: where it looks, from which direction and how far.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitView {
    /// The box looked at: its front-left corner and its width and depth, mm.
    corner: (f64, f64),
    area: (f64, f64),
    target: Vec3,
    /// Degrees about Z from the front (0 looks along +Y).
    azimuth: f64,
    /// Degrees above the work plane.
    elevation: f64,
    distance: f64,
    /// The view's width over its height the start view fits.
    aspect: f64,
}

impl OrbitView {
    /// The start view of a work area of `width` by `depth` mm: from the front, 45 degrees from
    /// above, fitted with a 10 % margin.
    #[must_use]
    pub fn new(width: f64, depth: f64) -> Self {
        Self::around((0.0, 0.0), (width, depth))
    }

    /// The start view of the box of `width` by `depth` mm whose front-left corner is `corner`
    /// (the stock's, `specs/aavx-cnc-3d-preview-panel` `adrs.md` PV2): from the front, 45 degrees
    /// from above, about its centre, fitted with a 10 % margin.
    #[must_use]
    pub fn around(corner: (f64, f64), (width, depth): (f64, f64)) -> Self {
        let area = (width.max(1.0), depth.max(1.0));
        Self {
            corner,
            area,
            target: Vec3::new(corner.0 + area.0 / 2.0, corner.1 + area.1 / 2.0, 0.0),
            azimuth: 0.0,
            elevation: START_ELEVATION_DEG,
            distance: Self::start_distance(area, 1.0),
            aspect: 1.0,
        }
    }

    /// The start view fitted to a view of `aspect` (width over height): a portrait view fits the
    /// box across its narrower width too (`specs/aavx-cnc-3d-preview-panel` review U2).
    #[must_use]
    pub fn fitted(self, aspect: f64) -> Self {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        Self {
            distance: Self::start_distance(self.area, aspect),
            aspect,
            ..self
        }
    }

    /// The distance at which the work area with its margin fits the field of view, across both
    /// its height and its width at `aspect`.
    fn start_distance(area: (f64, f64), aspect: f64) -> f64 {
        let radius = 0.5 * (area.0 * area.0 + area.1 * area.1).sqrt() * (1.0 + MARGIN);
        let half_v = libm::tan((FOV_DEG * (core::f64::consts::PI / 180.0)) / 2.0);
        let half = libm::atan(half_v).min(libm::atan(half_v * aspect.min(1.0)));
        radius / libm::sin(half)
    }

    /// Back to the start view fitted to a view of `aspect` (Reset view, Home).
    pub fn reset(&mut self, aspect: f64) {
        *self = Self::around(self.corner, self.area).fitted(aspect);
    }

    /// The point looked at.
    #[must_use]
    pub const fn target(&self) -> Vec3 {
        self.target
    }

    /// Degrees about Z from the front.
    #[must_use]
    pub const fn azimuth_deg(&self) -> f64 {
        self.azimuth
    }

    /// Degrees above the work plane.
    #[must_use]
    pub const fn elevation_deg(&self) -> f64 {
        self.elevation
    }

    /// The distance from the eye to the target, mm.
    #[must_use]
    pub const fn distance(&self) -> f64 {
        self.distance
    }

    /// Turns the view by `azimuth` and `elevation` degrees; the elevation stays between 5 and
    /// 90 degrees, so the view never goes below the work plane.
    pub fn orbit_deg(&mut self, azimuth: f64, elevation: f64) {
        self.azimuth = (self.azimuth + azimuth).rem_euclid(360.0);
        self.elevation = (self.elevation + elevation).clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG);
    }

    /// A drag of `dx`, `dy` screen px orbits (right turns the work area right, down tilts up).
    pub fn orbit_px(&mut self, dx: f64, dy: f64) {
        self.orbit_deg(-dx * DEG_PER_PX, dy * DEG_PER_PX);
    }

    /// The eye.
    #[must_use]
    pub fn eye(&self) -> Vec3 {
        let (az, el) = (
            self.azimuth * (core::f64::consts::PI / 180.0),
            self.elevation * (core::f64::consts::PI / 180.0),
        );
        let back = Vec3::new(
            libm::sin(az) * libm::cos(el),
            -libm::cos(az) * libm::cos(el),
            libm::sin(el),
        );
        self.target.add(back.scale(self.distance))
    }

    /// The camera's right, up and forward directions.
    fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let az = self.azimuth * (core::f64::consts::PI / 180.0);
        let right = Vec3::new(libm::cos(az), libm::sin(az), 0.0);
        let forward = self.target.sub(self.eye()).unit();
        let up = right.cross(forward).unit();
        (right, up, forward)
    }

    /// Moves the target by a drag of `dx`, `dy` screen px in a view `height` px tall, so the
    /// point under the pointer at the target's depth follows it.
    pub fn pan_px(&mut self, dx: f64, dy: f64, height: f64) {
        let (right, up, _) = self.basis();
        let mm_per_px =
            2.0 * self.distance * libm::tan((FOV_DEG * (core::f64::consts::PI / 180.0)) / 2.0)
                / height.max(1.0);
        let shift = right.scale(-dx * mm_per_px).add(up.scale(dy * mm_per_px));
        self.target = self.target.add(shift);
    }

    /// Zooms by `factor` (above 1 nearer) toward the point where the ray through screen px
    /// `(x, y)` of a `width` by `height` view meets the work plane Z = 0; toward the target when
    /// the ray misses it. The distance stays within 0.1 to 50 times the start distance.
    pub fn zoom_at(&mut self, factor: f64, (x, y): (f64, f64), (width, height): (f64, f64)) {
        let start = Self::start_distance(self.area, self.aspect);
        let distance = (self.distance / factor.max(1e-6)).clamp(start * MIN_ZOOM, start * MAX_ZOOM);
        let k = 1.0 - distance / self.distance;
        if let Some(hit) = self.ray_hit_plane((x, y), (width, height)) {
            self.target = self.target.add(hit.sub(self.target).scale(k));
        }
        self.distance = distance;
    }

    /// Where the ray through screen px `(x, y)` meets Z = 0, `None` when it does not.
    #[must_use]
    pub fn ray_hit_plane(&self, (x, y): (f64, f64), (width, height): (f64, f64)) -> Option<Vec3> {
        let (right, up, forward) = self.basis();
        let t = libm::tan((FOV_DEG * (core::f64::consts::PI / 180.0)) / 2.0);
        let aspect = width.max(1.0) / height.max(1.0);
        let nx = (2.0 * x / width.max(1.0) - 1.0) * t * aspect;
        let ny = (1.0 - 2.0 * y / height.max(1.0)) * t;
        let dir = forward.add(right.scale(nx)).add(up.scale(ny));
        let eye = self.eye();
        if dir.z >= -1e-12 {
            return None;
        }
        let s = -eye.z / dir.z;
        Some(eye.add(dir.scale(s)))
    }

    /// The near and far planes: everything of the work area and its tool lies between.
    fn depth_range(&self) -> (f64, f64) {
        let size = self.area.0.max(self.area.1);
        let near = (self.distance * 0.01).max(0.01);
        (near, self.distance + 4.0 * size + 1_000.0)
    }

    /// The view-projection matrix for a view of aspect `width / height`, clip Z in 0 to 1.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // the shader takes f32
    pub fn view_projection(&self, aspect: f64) -> Matrix {
        let m = self.view_projection_f64(aspect);
        let mut out = [[0.0_f32; 4]; 4];
        for (c, column) in m.iter().enumerate() {
            for (r, v) in column.iter().enumerate() {
                out[c][r] = *v as f32;
            }
        }
        out
    }

    /// [`OrbitView::view_projection`] in `f64`, column-major.
    fn view_projection_f64(&self, aspect: f64) -> [[f64; 4]; 4] {
        let (right, up, forward) = self.basis();
        let eye = self.eye();
        let (near, far) = self.depth_range();
        let f = 1.0 / libm::tan((FOV_DEG * (core::f64::consts::PI / 180.0)) / 2.0);
        let a = aspect.max(1e-6);
        // Rows of the view matrix: right, up, -forward (a right-handed camera looking along -z).
        let view_rows = [
            [right.x, right.y, right.z, -right.dot(eye)],
            [up.x, up.y, up.z, -up.dot(eye)],
            [-forward.x, -forward.y, -forward.z, forward.dot(eye)],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let proj_rows = [
            [f / a, 0.0, 0.0, 0.0],
            [0.0, f, 0.0, 0.0],
            [0.0, 0.0, far / (near - far), near * far / (near - far)],
            [0.0, 0.0, -1.0, 0.0],
        ];
        let mut out = [[0.0_f64; 4]; 4];
        for (r, prow) in proj_rows.iter().enumerate() {
            for c in 0..4 {
                out[c][r] = (0..4).map(|k| prow[k] * view_rows[k][c]).sum();
            }
        }
        out
    }

    /// Screen px `(x, y)` of the work point `p` in a `width` by `height` view and its clip depth;
    /// `None` behind the eye.
    #[must_use]
    pub fn project(&self, p: Vec3, (width, height): (f64, f64)) -> Option<(f64, f64)> {
        let m = self.view_projection_f64(width.max(1.0) / height.max(1.0));
        let v = [p.x, p.y, p.z, 1.0];
        let clip: Vec<f64> = (0..4)
            .map(|r| (0..4).map(|c| m[c][r] * v[c]).sum())
            .collect();
        if clip[3] <= 1e-9 {
            return None;
        }
        let (nx, ny) = (clip[0] / clip[3], clip[1] / clip[3]);
        Some((f64::midpoint(nx, 1.0) * width, (1.0 - ny) / 2.0 * height))
    }

    /// Screen px per mm at the target's depth in a view `height` px tall (the rapids' dashes).
    #[must_use]
    pub fn px_per_mm(&self, height: f64) -> f64 {
        height
            / (2.0 * self.distance * libm::tan((FOV_DEG * (core::f64::consts::PI / 180.0)) / 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: (f64, f64) = (800.0, 600.0);

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn c117_the_start_view_is_from_the_front_45_degrees_up_with_the_area_fitted() {
        let v = OrbitView::new(300.0, 200.0);
        assert_eq!((v.azimuth_deg(), v.elevation_deg()), (0.0, 45.0));
        assert_eq!(v.target(), Vec3::new(150.0, 100.0, 0.0));
        let eye = v.eye();
        assert!(eye.y < 100.0 && eye.z > 0.0, "in front of the area, above");
        assert!(near(eye.z, 100.0 - eye.y, 1e-9), "45 degrees");
        // Every corner of the area lies inside the view.
        for corner in [(0.0, 0.0), (300.0, 0.0), (0.0, 200.0), (300.0, 200.0)] {
            let (x, y) = v.project(Vec3::new(corner.0, corner.1, 0.0), VIEW).unwrap();
            assert!(
                (0.0..=VIEW.0).contains(&x) && (0.0..=VIEW.1).contains(&y),
                "{corner:?}"
            );
        }
        // The target is at the view's centre.
        let (x, y) = v.project(v.target(), VIEW).unwrap();
        assert!(near(x, 400.0, 1e-6) && near(y, 300.0, 1e-6));
    }

    #[test]
    fn c117_orbit_never_goes_below_the_work_plane_nor_past_straight_down() {
        let mut v = OrbitView::new(300.0, 300.0);
        v.orbit_deg(0.0, -100.0);
        assert_eq!(v.elevation_deg(), MIN_ELEVATION_DEG);
        assert!(v.eye().z > 0.0);
        v.orbit_px(0.0, 10_000.0);
        assert_eq!(v.elevation_deg(), MAX_ELEVATION_DEG);
        // Straight down still has a well-defined frame.
        let m = v.view_projection(1.0);
        assert!(m.iter().flatten().all(|x| x.is_finite()));
        v.orbit_deg(370.0, 0.0);
        assert!(near(v.azimuth_deg(), 10.0, 1e-9));
    }

    #[test]
    fn c117_zoom_toward_the_pointer_keeps_the_point_under_it() {
        let mut v = OrbitView::new(300.0, 300.0);
        let at = (600.0, 200.0);
        let hit = v.ray_hit_plane(at, VIEW).unwrap();
        v.zoom_at(1.25, at, VIEW);
        let (x, y) = v.project(hit, VIEW).unwrap();
        assert!(near(x, at.0, 1e-6) && near(y, at.1, 1e-6), "({x}, {y})");
        assert!(v.distance() < OrbitView::new(300.0, 300.0).distance());
    }

    #[test]
    fn c117_zoom_stays_within_its_limits_and_reset_returns_to_the_start() {
        let start = OrbitView::new(300.0, 300.0);
        let mut v = start;
        for _ in 0..100 {
            v.zoom_at(2.0, (400.0, 300.0), VIEW);
        }
        assert!(near(v.distance(), start.distance() * MIN_ZOOM, 1e-9));
        for _ in 0..100 {
            v.zoom_at(0.5, (400.0, 300.0), VIEW);
        }
        assert!(near(v.distance(), start.distance() * MAX_ZOOM, 1e-6));
        v.orbit_deg(30.0, 20.0);
        v.pan_px(50.0, -20.0, VIEW.1);
        v.reset(1.0);
        assert_eq!(v, start);
    }

    #[test]
    fn c117_pan_moves_the_target_with_the_pointer() {
        let mut v = OrbitView::new(300.0, 300.0);
        let before = v.target();
        v.pan_px(100.0, 0.0, VIEW.1);
        // A drag to the right moves the scene right: the target moves left (−X from the front).
        assert!(v.target().x < before.x);
        assert!(near(v.target().z, 0.0, 1e-9));
        let (x, _) = v.project(before, VIEW).unwrap();
        assert!(near(x, 500.0, 1e-6), "{x}");
    }

    /// `p` through the `f32` matrix the GPU gets, to screen px of a `VIEW`.
    fn through_gpu(v: &OrbitView, p: Vec3) -> (f64, f64) {
        let m = v.view_projection(VIEW.0 / VIEW.1);
        let p = [p.x, p.y, p.z, 1.0];
        let clip: Vec<f64> = (0..4)
            .map(|r| (0..4).map(|c| f64::from(m[c][r]) * p[c]).sum())
            .collect();
        let (nx, ny) = (clip[0] / clip[3], clip[1] / clip[3]);
        (f64::midpoint(nx, 1.0) * VIEW.0, (1.0 - ny) / 2.0 * VIEW.1)
    }

    #[test]
    fn c7_the_label_anchor_projects_where_the_gpu_draws_its_corner() {
        // `specs/aavx-cnc-3d-preview-panel` criterion 7, PV6: a 200 x 150 mm stock at (40, 30),
        // its front-left top corner, at two orbit angles and a zoom.
        let mut v = OrbitView::around((40.0, 30.0), (200.0, 150.0));
        assert!(near(v.target().x, 140.0, 1e-9) && near(v.target().y, 105.0, 1e-9));
        let corner = Vec3::new(40.0, 30.0, 0.0);
        let mut seen = Vec::new();
        for step in 0..3 {
            match step {
                1 => v.orbit_deg(70.0, 20.0),
                2 => v.zoom_at(2.5, (300.0, 400.0), VIEW),
                _ => {}
            }
            let label = v.project(corner, VIEW).unwrap();
            let drawn = through_gpu(&v, corner);
            assert!(
                near(label.0, drawn.0, 1.0) && near(label.1, drawn.1, 1.0),
                "{label:?} {drawn:?}"
            );
            seen.push(label);
        }
        // The label moves with the board.
        assert!(
            seen.windows(2)
                .all(|w| libm::hypot(w[0].0 - w[1].0, w[0].1 - w[1].1) > 10.0)
        );
        // Reset returns to the box's start view, not the work area's.
        v.reset(1.0);
        assert_eq!(v, OrbitView::around((40.0, 30.0), (200.0, 150.0)));
    }

    #[test]
    fn u2_a_portrait_view_fits_the_box_across_its_width_too() {
        // A 450 x 800 px pane: the 200 x 150 mm board's corners all lie inside it.
        let view = (450.0, 800.0);
        let aspect = view.0 / view.1;
        let inside = |v: &OrbitView| {
            [(40.0, 30.0), (240.0, 30.0), (40.0, 180.0), (240.0, 180.0)]
                .into_iter()
                .all(|(x, y)| {
                    let (px, py) = v.project(Vec3::new(x, y, 0.0), view).unwrap();
                    (0.0..=view.0).contains(&px) && (0.0..=view.1).contains(&py)
                })
        };
        assert!(!inside(&OrbitView::around((40.0, 30.0), (200.0, 150.0))));
        let mut v = OrbitView::around((40.0, 30.0), (200.0, 150.0)).fitted(aspect);
        assert!(inside(&v));
        // A landscape view keeps the start distance as it was; Home fits the view's aspect.
        assert_eq!(
            OrbitView::around((40.0, 30.0), (200.0, 150.0))
                .fitted(1.6)
                .distance(),
            OrbitView::around((40.0, 30.0), (200.0, 150.0)).distance()
        );
        v.orbit_deg(40.0, 10.0);
        v.reset(aspect);
        assert!(inside(&v));
    }
}
