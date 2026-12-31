//! The rigid map of a workpiece that moved and turned: its turn and shift, built from reference
//! points and applied to points and vectors (`specs/x0k2-continue-job` adrs X11, X12, X13).

use serde::{Deserialize, Deserializer, Serialize};

use super::SAME;
use crate::millimetres::Millimetres;

/// Two reference points closer than this (mm) prove no turn: the entry keeps one point (adrs X13).
pub const MIN_SPREAD: f64 = 10.0;

/// The distances of the confirmed points and of the reference points may differ by this much
/// (mm) before the confirms are refused (criterion 29, adrs X13).
pub const MATCH: f64 = 0.5;

/// How far a rotation may stray from a unit one: `|cos² + sin² − 1|`.
const UNIT: f64 = 1e-12;

/// A turn about the Z axis, as its cosine and sine: no angle and no `atan2`, so the map is the
/// same on every target (adrs X13). Degrees exist only for display and the log.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Turn {
    cos: f64,
    sin: f64,
}

impl Default for Turn {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// What a stored or received turn says before it is checked.
#[derive(Deserialize)]
struct Raw {
    cos: f64,
    sin: f64,
}

impl<'de> Deserialize<'de> for Turn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(deserializer)?;
        Self::new(raw.cos, raw.sin)
            .ok_or_else(|| serde::de::Error::custom("cos and sin do not make a unit rotation"))
    }
}

impl Turn {
    /// No turn.
    pub const IDENTITY: Self = Self { cos: 1.0, sin: 0.0 };

    /// The turn of `cos` and `sin`; `None` unless `|cos² + sin² − 1| ≤ 1e-12` and both are finite.
    #[must_use]
    pub fn new(cos: f64, sin: f64) -> Option<Self> {
        let unit =
            cos.is_finite() && sin.is_finite() && (cos * cos + sin * sin - 1.0).abs() <= UNIT;
        unit.then_some(Self { cos, sin })
    }

    /// The cosine.
    #[must_use]
    pub fn cos(self) -> f64 {
        self.cos
    }

    /// The sine.
    #[must_use]
    pub fn sin(self) -> f64 {
        self.sin
    }

    /// Whether it turns nothing.
    #[must_use]
    #[allow(clippy::float_cmp)] // exact: the identity is the one value that takes the byte-identical path
    pub fn is_identity(&self) -> bool {
        self.sin == 0.0 && self.cos == 1.0
    }

    /// The turn that undoes this one.
    #[must_use]
    pub fn inverse(self) -> Self {
        Self {
            cos: self.cos,
            sin: -self.sin,
        }
    }

    /// `v` turned: a vector, or a point about the origin.
    #[must_use]
    pub fn vector(self, v: [f64; 2]) -> [f64; 2] {
        [
            self.cos * v[0] - self.sin * v[1],
            self.sin * v[0] + self.cos * v[1],
        ]
    }

    /// The angle in degrees, counter-clockwise in the machine's frame; for the bar and the log only.
    #[must_use]
    pub fn degrees(self) -> f64 {
        libm::atan2(self.sin, self.cos) * (180.0 / core::f64::consts::PI)
    }
}

/// How the workpiece moved, in the machine's frame: `m' = turn · m + shift`. Kept with the entry,
/// so a second interruption applies it again and a new confirm replaces it (criteria 26, 33).
/// A one-point map and a map stored by slice 2 have no turn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rigid {
    /// The turn about Z; absent in a stored map of one point.
    #[serde(default, skip_serializing_if = "Turn::is_identity")]
    pub turn: Turn,
    /// The shift of machine X and Y, in millimetres.
    pub shift: [Millimetres; 2],
}

/// Why two confirmed points make no map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointsError {
    /// The reference points lie closer than [`MIN_SPREAD`]: one point is all there is.
    TooClose,
    /// The confirmed points are this far (mm, signed) further apart than the reference points:
    /// negative means closer together. The workpiece did not only move, or a wrong mark was hit.
    Apart(f64),
}

impl PointsError {
    /// "The points are 1.20 mm further apart than the marks" (criterion 29).
    #[must_use]
    pub fn text(self) -> String {
        match self {
            Self::TooClose => "The reference points are too close together".to_owned(),
            Self::Apart(d) if d >= 0.0 => {
                format!(
                    "The points are {:.2} mm further apart than the marks",
                    d.abs()
                )
            }
            Self::Apart(d) => {
                format!(
                    "The points are {:.2} mm closer together than the marks",
                    d.abs()
                )
            }
        }
    }
}

fn xy(p: [Millimetres; 2]) -> [f64; 2] {
    [p[0].0, p[1].0]
}

fn length(v: [f64; 2]) -> f64 {
    libm::hypot(v[0], v[1])
}

impl Rigid {
    /// A shift without a turn: where the head stood on the one reference point `at_confirm` minus
    /// where the point stood when the job ran, `point` plus `run_offset` (adrs X11).
    #[must_use]
    pub fn shift_of(
        at_confirm: [Millimetres; 2],
        point: [f64; 2],
        run_offset: [Millimetres; 2],
    ) -> Self {
        Self {
            turn: Turn::IDENTITY,
            shift: std::array::from_fn(|i| {
                Millimetres(at_confirm[i].0 - (point[i] + run_offset[i].0))
            }),
        }
    }

    /// The map that takes the reference points `p` (machine XY as the job ran) to the confirmed
    /// head positions `q`: the turn between the two chords, the midpoints meeting (adrs X13).
    /// A turn that moves the farther reference point by `SAME` or less is left out.
    ///
    /// # Errors
    /// [`PointsError::TooClose`] when the reference points are closer than [`MIN_SPREAD`],
    /// [`PointsError::Apart`] when the distances differ by more than [`MATCH`].
    pub fn from_points(
        p: [[Millimetres; 2]; 2],
        q: [[Millimetres; 2]; 2],
    ) -> Result<Self, PointsError> {
        Self::from_points_reaching(p, q, 0.0)
    }

    /// As [`Self::from_points`], for lines that lie up to `reach` mm from the midpoint of `p`: a
    /// turn is left out only when it moves every one of them by `SAME` or less, the reference
    /// points included (adrs X13, review round 2026-12-24).
    ///
    /// # Errors
    /// As [`Self::from_points`].
    pub fn from_points_reaching(
        p: [[Millimetres; 2]; 2],
        q: [[Millimetres; 2]; 2],
        reach: f64,
    ) -> Result<Self, PointsError> {
        let (p, q) = (p.map(xy), q.map(xy));
        let a = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
        let b = [q[1][0] - q[0][0], q[1][1] - q[0][1]];
        let (la, lb) = (length(a), length(b));
        if !(la >= MIN_SPREAD && la.is_finite() && lb.is_finite()) {
            return Err(PointsError::TooClose);
        }
        if (lb - la).abs() > MATCH {
            return Err(PointsError::Apart(lb - la));
        }
        let cos = (a[0] * b[0] + a[1] * b[1]) / (la * lb);
        let sin = (a[0] * b[1] - a[1] * b[0]) / (la * lb);
        // The farther reference point lies `la / 2` from the midpoint; a turn moves it by
        // `la * sin(θ/2)` (Proposal: below `SAME` the turn is left out).
        // `2 sin(θ/2)` is `sqrt(2 - 2 cos)`; it times the distance from the midpoint is the move.
        let moved = (la / 2.0).max(reach) * (2.0 * (1.0 - cos).max(0.0)).sqrt();
        let turn = if moved <= SAME {
            Turn::IDENTITY
        } else {
            // Renormalised: the quotients above are unit only up to rounding.
            let norm = libm::hypot(cos, sin);
            // The pair is unit up to rounding; a degenerate one is no usable pair of points.
            Turn::new(cos / norm, sin / norm).ok_or(PointsError::TooClose)?
        };
        let mid_p = [
            f64::midpoint(p[0][0], p[1][0]),
            f64::midpoint(p[0][1], p[1][1]),
        ];
        let mid_q = [
            f64::midpoint(q[0][0], q[1][0]),
            f64::midpoint(q[0][1], q[1][1]),
        ];
        let turned = turn.vector(mid_p);
        Ok(Self {
            turn,
            shift: [
                Millimetres(mid_q[0] - turned[0]),
                Millimetres(mid_q[1] - turned[1]),
            ],
        })
    }

    /// The machine point `m` after the move.
    #[must_use]
    pub fn point(&self, m: [f64; 2]) -> [f64; 2] {
        let t = self.turn.vector(m);
        [t[0] + self.shift[0].0, t[1] + self.shift[1].0]
    }

    /// The machine point that the move took to `m`: the inverse of [`Self::point`].
    #[cfg(test)]
    #[must_use]
    pub fn inverse_point(&self, m: [f64; 2]) -> [f64; 2] {
        self.turn
            .inverse()
            .vector([m[0] - self.shift[0].0, m[1] - self.shift[1].0])
    }

    /// The map on the text's work XY: where the text point `w` is written so that the head
    /// stands where the workpiece's point went, in the controller's frame now. `run_offset` is
    /// the work offset the job ran with, `live_offset` the controller's now (adrs X12 "the text
    /// frame": `M(w + run) − live`).
    #[must_use]
    pub fn text_map(&self, run_offset: [Millimetres; 2], live_offset: [Millimetres; 2]) -> TextMap {
        let run = self.turn.vector(xy(run_offset));
        TextMap {
            turn: self.turn,
            shift: std::array::from_fn(|i| run[i] + self.shift[i].0 - live_offset[i].0),
        }
    }

    /// The work XY in the text's frame where the head stands when it is at machine `m`: the inverse
    /// of the map, so a head ring drawn there stays on the design (ux-notes X37).
    #[cfg(test)]
    #[must_use]
    pub fn design_point(&self, m: [Millimetres; 2], run_offset: [Millimetres; 2]) -> [f64; 2] {
        let back = self.inverse_point(xy(m));
        [back[0] - run_offset[0].0, back[1] - run_offset[1].0]
    }
}

/// A map of the text's work XY: `w' = turn · w + shift`, in the controller's frame now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMap {
    turn: Turn,
    shift: [f64; 2],
}

impl TextMap {
    /// A plain shift of the text's X and Y by `by`.
    #[cfg(test)]
    #[must_use]
    pub fn shifted(by: [f64; 2]) -> Self {
        Self {
            turn: Turn::IDENTITY,
            shift: by,
        }
    }

    /// The map that undoes this one.
    #[cfg(test)]
    #[must_use]
    pub fn inverse(&self) -> Self {
        let back = self.turn.inverse();
        let moved = back.vector(self.shift);
        Self {
            turn: back,
            shift: [-moved[0], -moved[1]],
        }
    }

    /// The turn.
    #[must_use]
    pub fn turn(&self) -> Turn {
        self.turn
    }

    /// The shift of a plain shift, or of the origin of a turned frame.
    #[must_use]
    pub fn shift(&self) -> [f64; 2] {
        self.shift
    }

    /// Whether the map moves anything: a turn, or a shift of more than [`SAME`] on an axis.
    #[must_use]
    pub fn moves(&self) -> bool {
        !self.turn.is_identity() || super::moves(self.shift)
    }

    /// The text point `w` as written.
    #[must_use]
    pub fn point(&self, w: [f64; 2]) -> [f64; 2] {
        let t = self.turn.vector(w);
        [t[0] + self.shift[0], t[1] + self.shift[1]]
    }

    /// The text vector `v` (an incremental move, an arc's `I` and `J`) as written: turned, never shifted.
    #[must_use]
    pub fn vector(&self, v: [f64; 2]) -> [f64; 2] {
        self.turn.vector(v)
    }
}
