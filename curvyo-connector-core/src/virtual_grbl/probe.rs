//! The virtual GRBL's probe (`specs/0161-cnc-output` criterion 78, `adrs.md` CN29): a plate whose
//! top lies at a machine Z, touched when the tool reaches it; `G38.2` to `G38.5` stop where the
//! probe's state changes, as GRBL 1.1's `mc_probe_cycle` does.

/// One of GRBL 1.1's probe moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeKind {
    /// `G38.2` and `G38.3` seek contact; `G38.4` and `G38.5` seek its loss.
    pub toward: bool,
    /// `G38.2` and `G38.4` raise alarm 5 when nothing changes within the move.
    pub alarm: bool,
}

impl ProbeKind {
    /// The kind of `G38.<n>` given in tenths (382 to 385).
    #[must_use]
    pub fn of(tenths: i64) -> Option<Self> {
        match tenths {
            382 => Some(Self {
                toward: true,
                alarm: true,
            }),
            383 => Some(Self {
                toward: true,
                alarm: false,
            }),
            384 => Some(Self {
                toward: false,
                alarm: true,
            }),
            385 => Some(Self {
                toward: false,
                alarm: false,
            }),
            _ => None,
        }
    }
}

/// Where a probe move ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeEnd {
    /// The machine point it stops at.
    pub at: [f64; 3],
    /// Whether the probe's state changed.
    pub contact: bool,
}

/// One thing the probe can touch, in machine coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Solid {
    /// A wall at `face` on `axis` (0 X, 1 Y); the material lies at larger values with `plus`.
    Edge { axis: usize, face: f64, plus: bool },
    /// A round hole of radius `r` around `(cx, cy)` in the material: touched at its wall.
    Hole { cx: f64, cy: f64, r: f64 },
}

/// The workpiece the probe touches (S16-C13, ADR 658s decision 7): a plate or stock top at a
/// machine Z, axis-aligned walls and a round hole. The probe's tip is a ball of `tip` mm, so it
/// touches when its centre is within that of the surface. Walls and holes exist only up to
/// `ceiling` (machine Z), so a probe above the stock touches nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    plate: Option<f64>,
    solids: Vec<Solid>,
    tip: f64,
    ceiling: f64,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            plate: None,
            solids: Vec::new(),
            tip: 0.0,
            ceiling: f64::INFINITY,
        }
    }
}

impl Scene {
    /// A plate whose top lies at machine Z `z`; `None`: nothing to touch.
    #[must_use]
    pub fn plate(z: Option<f64>) -> Self {
        Self {
            plate: z,
            ..Self::default()
        }
    }

    /// A stock top at machine Z `z` (the same as a plate).
    #[must_use]
    pub fn with_top(mut self, z: f64) -> Self {
        self.plate = Some(z);
        self
    }

    /// The probe's ball radius in mm.
    #[must_use]
    pub fn with_tip(mut self, radius: f64) -> Self {
        self.tip = radius;
        self
    }

    /// Walls and holes exist only at or below machine Z `z`.
    #[must_use]
    pub fn with_ceiling(mut self, z: f64) -> Self {
        self.ceiling = z;
        self
    }

    /// A wall at machine `face` on `axis` (0 X, 1 Y), material at larger values with `plus`.
    #[must_use]
    pub fn with_edge(mut self, axis: usize, face: f64, plus: bool) -> Self {
        self.solids.push(Solid::Edge { axis, face, plus });
        self
    }

    /// A round hole of radius `r` around machine `(cx, cy)` in the material.
    #[must_use]
    pub fn with_hole(mut self, cx: f64, cy: f64, r: f64) -> Self {
        self.solids.push(Solid::Hole { cx, cy, r });
        self
    }

    /// Whether the probe closed with its tip's centre at `p`.
    #[must_use]
    pub fn touches(&self, p: [f64; 3]) -> bool {
        if self.plate.is_some_and(|top| p[2] <= top + 1e-9) {
            return true;
        }
        if p[2] > self.ceiling + 1e-9 {
            return false;
        }
        self.solids.iter().any(|s| match *s {
            Solid::Edge { axis, face, plus } if plus => p[axis] >= face - self.tip - 1e-9,
            Solid::Edge { axis, face, .. } => p[axis] <= face + self.tip + 1e-9,
            Solid::Hole { cx, cy, r } => libm::hypot(p[0] - cx, p[1] - cy) >= r - self.tip - 1e-9,
        })
    }
}

/// The finest step the search along a probe move takes, in mm.
const STEP: f64 = 0.01;

fn along(from: [f64; 3], target: [f64; 3], t: f64) -> [f64; 3] {
    let mut at = [0.0; 3];
    for axis in 0..3 {
        at[axis] = from[axis] + (target[axis] - from[axis]) * t;
    }
    at
}

/// The move of `kind` from `from` to `target` in `scene`: `None` when the probe is already in
/// the state it seeks (alarm 4).
#[must_use]
pub fn probe(kind: ProbeKind, from: [f64; 3], target: [f64; 3], scene: &Scene) -> Option<ProbeEnd> {
    if scene.touches(from) == kind.toward {
        return None;
    }
    let miss = ProbeEnd {
        at: target,
        contact: false,
    };
    let length = (0..3)
        .map(|i| (target[i] - from[i]) * (target[i] - from[i]))
        .sum::<f64>()
        .sqrt();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a bounded count
    let steps = ((length / STEP).ceil() as usize).clamp(1, 200_000);
    let mut before = 0.0;
    for i in 1..=steps {
        let t = f64::from(u32::try_from(i).unwrap_or(u32::MAX))
            / f64::from(u32::try_from(steps).unwrap_or(u32::MAX));
        if scene.touches(along(from, target, t)) == kind.toward {
            let (mut low, mut high) = (before, t);
            for _ in 0..50 {
                let mid = f64::midpoint(low, high);
                if scene.touches(along(from, target, mid)) == kind.toward {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            return Some(ProbeEnd {
                at: along(from, target, high),
                contact: true,
            });
        }
        before = t;
    }
    Some(miss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_stops_at_the_plate_within_a_micrometre() {
        let kind = ProbeKind::of(382).unwrap();
        let end = probe(
            kind,
            [0.0, 0.0, 30.0],
            [0.0, 0.0, 5.0],
            &Scene::plate(Some(12.0)),
        )
        .unwrap();
        assert!(end.contact);
        assert!((end.at[2] - 12.0).abs() < 1e-3);
        assert_eq!(
            probe(kind, [0.0, 0.0, 10.0], [0.0; 3], &Scene::plate(Some(12.0))),
            None
        );
        let miss = probe(
            kind,
            [0.0, 0.0, 30.0],
            [0.0, 0.0, 20.0],
            &Scene::plate(Some(12.0)),
        )
        .unwrap();
        assert!(!miss.contact);
    }

    #[test]
    fn s16_c13_the_scene_stops_the_probe_at_a_wall_a_hole_and_a_top_within_a_micrometre() {
        let kind = ProbeKind::of(382).unwrap();
        // a wall at X -12.5, material at smaller X, a 1 mm ball: the centre stops 1 mm short
        let wall = Scene::default().with_tip(1.0).with_edge(0, -12.5, false);
        let end = probe(kind, [0.0; 3], [-20.0, 0.0, 0.0], &wall).unwrap();
        assert!(end.contact && (end.at[0] + 11.5).abs() < 1e-3, "{end:?}");
        // a hole of radius 6 around (10, 0): from its middle the centre stops at 5 mm
        let hole = Scene::default().with_tip(1.0).with_hole(10.0, 0.0, 6.0);
        let end = probe(kind, [10.0, 0.0, 0.0], [20.0, 0.0, 0.0], &hole).unwrap();
        assert!(end.contact && (end.at[0] - 15.0).abs() < 1e-3, "{end:?}");
        // walls exist only up to the ceiling: above it the probe goes by
        let low = Scene::default()
            .with_edge(0, -5.0, false)
            .with_ceiling(-10.0);
        let end = probe(kind, [0.0, 0.0, 0.0], [-20.0, 0.0, 0.0], &low).unwrap();
        assert!(!end.contact);
        // already touching is alarm 4
        assert_eq!(
            probe(kind, [-12.0, 0.0, 0.0], [-20.0, 0.0, 0.0], &wall),
            None
        );
    }
}
