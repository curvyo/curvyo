//! The samples of one Pencil stroke, their widths and the tips the rope makes of them, kept as
//! each sample arrives (ADR 0095 decision 4 and amendment S1; `specs/0158-pen-display` slice 1
//! criteria 3, 7, 8, 15, slice 3 criteria 1 to 6, 8).
//!
//! The pen arrays (points, times, pressures, speed, widths, length) are the pen's own; the rope
//! changes positions only, so each tip carries the width of the pen sample that moved it.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Length, Point, Vec2};
use curvyo_geometry_core::{FittedStroke, LiveFit, StartPin, StrokeSample};

use super::PencilSettings;
use super::rope::Rope;
use crate::pen_sample::Pressure;
use crate::pencil_brush::DrawProfile;
use crate::pencil_pressure::{is_usable_pressure, smoothed_at};
use crate::speed_pressure::speed_pressure_at;

/// The shortest stroke that becomes a path, in millimetres (`0032` criterion 12).
pub const MIN_STROKE_LENGTH_MM: f64 = 0.1;
/// The fewest samples that become a path.
pub const MIN_STROKE_SAMPLES: usize = 2;
/// How many trailing widths a new sample can change: its own and, through the 3-sample mean and
/// the first sample's speed, the two before it.
const AFFECTED_WIDTHS: usize = 3;

/// Where a stroke's widths come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthSource {
    /// Pen pressure: some sample is neither 0 nor 0.5 (criteria 3, 7).
    Pressure,
    /// Simulated from speed: no pressure and "Simulate pressure" on (criterion 8).
    Speed,
    /// No profile: the stroke takes the style's width (criterion 7).
    Uniform,
}

/// One stroke in progress: document points, source-clock times, raw pressures and widths.
#[derive(Debug, Clone)]
pub struct PencilStroke {
    settings: PencilSettings,
    points: Vec<Point>,
    times: Vec<f64>,
    raw: Vec<f64>,
    speed: Vec<f64>,
    widths: Vec<Length>,
    usable: bool,
    length: f64,
    rope: Rope,
    /// The tips and the pen sample that moved each.
    tips: Vec<StrokeSample>,
    tip_source: Vec<usize>,
    live: LiveFit,
    /// The first tip whose width changed since the live fit last took the tips.
    dirty_from: usize,
}

impl PencilStroke {
    /// An empty stroke drawn with `settings` (taken at its start, criterion 9).
    #[must_use]
    pub fn new(settings: PencilSettings) -> Self {
        Self {
            settings,
            points: Vec::new(),
            times: Vec::new(),
            raw: Vec::new(),
            speed: Vec::new(),
            widths: Vec::new(),
            usable: false,
            length: 0.0,
            rope: Rope::new(settings.rope),
            tips: Vec::new(),
            tip_source: Vec::new(),
            // A preset's widths are the Style panel's ramps, set at the lift (ADR 0095 B8).
            live: LiveFit::new(
                settings.smoothing,
                (settings.draw_profile() == DrawProfile::Pressure)
                    .then(|| settings.widths.profile_tolerance()),
            ),
            dirty_from: 0,
        }
    }

    /// Appends a sample; only the trailing widths it affects are recomputed, unless it changes
    /// the width source (the first usable pressure), which recomputes all once.
    pub fn push(&mut self, point: Point, pressure: Option<Pressure>, time_ms: f64) {
        let before = self.source();
        if let Some(&last) = self.points.last() {
            self.length += libm::hypot(point.x - last.x, point.y - last.y);
        }
        let p = pressure.map_or(0.0, Pressure::value);
        self.usable |= pressure.is_some() && is_usable_pressure(p);
        self.points.push(point);
        self.times.push(time_ms);
        self.raw.push(p);
        let n = self.points.len() - 1;
        self.speed
            .push(speed_pressure_at(&self.points, &self.times, n));
        if n == 1 {
            self.speed[0] = speed_pressure_at(&self.points, &self.times, 0);
        }
        self.widths.push(self.settings.widths.max());
        let from = if self.source() == before {
            (n + 1).saturating_sub(AFFECTED_WIDTHS)
        } else {
            0
        };
        for i in from..=n {
            self.widths[i] = self.width_at(i);
        }
        for k in (0..self.tips.len()).rev() {
            if self.tip_source[k] < from {
                break;
            }
            self.tips[k].width = self.widths[self.tip_source[k]];
            self.dirty_from = self.dirty_from.min(k);
        }
        if let Some(tip) = self.rope.pull(point) {
            self.tips.push(StrokeSample {
                point: tip,
                width: self.widths[n],
            });
            self.tip_source.push(n);
        }
    }

    /// Starts the stroke on `point` (a continue: the end node it continues), leaving it along
    /// `tangent` when given (criteria 14, 15). Only right after the first sample.
    pub fn pin_start(&mut self, point: Point, tangent: Option<Vec2>) {
        if self.tips.len() != 1 {
            return;
        }
        self.rope.pin(point);
        self.tips[0].point = point;
        self.live.pin_start(StartPin { point, tangent });
    }

    /// Forces the stroke's first direction (a smooth join at the end node it continues).
    pub fn pin_tangent(&mut self, tangent: Vec2) {
        if let Some(first) = self.tips.first() {
            self.live.pin_start(StartPin {
                point: first.point,
                tangent: Some(tangent),
            });
        }
    }

    /// The pen's run so far, in millimetres.
    #[must_use]
    pub const fn length_mm(&self) -> f64 {
        self.length
    }

    /// Hands the tips to the live fit and refits its open chunk: once per frame.
    pub fn refresh(&mut self) {
        self.live.extend(&self.tips, self.dirty_from);
        self.live.refresh();
        self.dirty_from = self.tips.len();
    }

    /// The live fit, as of the last [`Self::refresh`].
    #[must_use]
    pub const fn live(&self) -> &LiveFit {
        &self.live
    }

    /// The fitted stroke at the lift: the live fit of every tip, then the rope's catch-up to the
    /// pen's last position (criteria 3, 9).
    #[must_use]
    pub fn fitted(&mut self) -> Option<FittedStroke> {
        self.live.extend(&self.tips, self.dirty_from);
        self.dirty_from = self.tips.len();
        let catch_up = self.points.last().and_then(|&pen| {
            self.rope.catch_up(pen).map(|point| StrokeSample {
                point,
                width: self.widths[self.widths.len() - 1],
            })
        });
        self.live.finish(catch_up)
    }

    /// The tip and the pen's position while they differ (the rope, criterion 7).
    #[must_use]
    pub fn rope(&self) -> Option<(Point, Point)> {
        let (tip, pen) = (self.rope.tip()?, *self.points.last()?);
        (tip != pen).then_some((tip, pen))
    }

    /// The tips in order.
    #[must_use]
    pub fn tips(&self) -> &[StrokeSample] {
        &self.tips
    }

    /// The tip where it is now (the pen's position without a rope).
    #[must_use]
    pub const fn tip(&self) -> Option<Point> {
        self.rope.tip()
    }

    /// The points the shape recogniser takes: the tips, then the rope's catch-up to the pen's
    /// last position (slice 5 criterion 19).
    #[must_use]
    pub fn recognition_tips(&self) -> Vec<Point> {
        let mut points: Vec<Point> = self.tips.iter().map(|tip| tip.point).collect();
        if let Some(catch_up) = self.points.last().and_then(|&pen| self.rope.catch_up(pen)) {
            points.push(catch_up);
        }
        points
    }

    /// The pen samples' own times of [`Self::recognition_tips`], one each, ms: each tip's the
    /// time of the sample that moved it, the catch-up's the last sample's (the rope moves
    /// positions, not times).
    #[must_use]
    pub fn recognition_times(&self) -> Vec<f64> {
        let mut times: Vec<f64> = self.tip_source.iter().map(|&i| self.times[i]).collect();
        let catch_up = self.points.last().and_then(|&pen| self.rope.catch_up(pen));
        if let (Some(_), Some(&last)) = (catch_up, self.times.last()) {
            times.push(last);
        }
        times
    }

    fn width_at(&self, i: usize) -> Length {
        let (widths, curve) = (self.settings.widths, self.settings.curve);
        match self.source() {
            WidthSource::Pressure => widths.width_for(curve, smoothed_at(&self.raw, i)),
            WidthSource::Speed => widths.width_for(curve, smoothed_at(&self.speed, i)),
            WidthSource::Uniform => widths.max(),
        }
    }

    /// Where the widths come from so far.
    #[must_use]
    pub const fn source(&self) -> WidthSource {
        if self.usable {
            WidthSource::Pressure
        } else if self.settings.simulate {
            WidthSource::Speed
        } else {
            WidthSource::Uniform
        }
    }

    /// Whether some sample had a usable pressure (criterion 7's has-pressure rule).
    #[must_use]
    pub const fn has_pressure(&self) -> bool {
        self.usable
    }

    /// The settings the stroke is drawn with.
    #[must_use]
    pub const fn settings(&self) -> &PencilSettings {
        &self.settings
    }

    /// The document points in order.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The width at each point.
    #[must_use]
    pub fn widths(&self) -> &[Length] {
        &self.widths
    }

    /// Fewer than two samples or shorter than 0.1 mm: nothing is created (criterion 15).
    #[must_use]
    pub fn is_too_short(&self) -> bool {
        self.points.len() < MIN_STROKE_SAMPLES || self.length < MIN_STROKE_LENGTH_MM
    }

    /// The samples the fit takes: the tips with their widths.
    #[must_use]
    pub fn fit_samples(&self) -> Vec<StrokeSample> {
        self.tips.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pencil_pressure::{PencilWidths, PressureCurve};

    fn settings(simulate: bool) -> PencilSettings {
        PencilSettings {
            simulate,
            ..PencilSettings::default()
        }
    }

    #[test]
    fn widths_follow_the_smoothed_pressure_as_samples_arrive() {
        let mut stroke = PencilStroke::new(settings(false));
        for (i, p) in [0.2, 0.2, 1.0, 0.2, 0.2].into_iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            stroke.push(
                Point::new(i as f64, 0.0),
                Some(Pressure::new(p)),
                i as f64 * 8.0,
            );
        }
        assert_eq!(stroke.source(), WidthSource::Pressure);
        let w = PencilWidths::default();
        for (got, smoothed) in
            stroke
                .widths()
                .iter()
                .zip([0.2, 0.2, 1.4 / 3.0, 1.4 / 3.0, 1.4 / 3.0])
        {
            let want = w.width_for(PressureCurve::Linear, smoothed).as_mm();
            assert!((got.as_mm() - want).abs() < 1e-9);
        }
    }

    #[test]
    fn the_first_usable_pressure_recomputes_every_width() {
        let mut stroke = PencilStroke::new(settings(false));
        stroke.push(Point::new(0.0, 0.0), Some(Pressure::new(0.0)), 0.0);
        stroke.push(Point::new(1.0, 0.0), Some(Pressure::new(0.0)), 8.0);
        assert_eq!(stroke.source(), WidthSource::Uniform);
        assert!((stroke.widths()[0].as_mm() - 2.0).abs() < 1e-12);
        stroke.push(Point::new(2.0, 0.0), Some(Pressure::new(0.9)), 16.0);
        assert_eq!(stroke.source(), WidthSource::Pressure);
        assert!(
            (stroke.widths()[0].as_mm() - 0.2).abs() < 1e-12,
            "re-read as pressure 0"
        );
    }

    #[test]
    fn all_half_or_none_pressures_are_uniform_unless_simulated() {
        for pressure in [None, Some(Pressure::new(0.5)), Some(Pressure::new(0.0))] {
            let mut stroke = PencilStroke::new(settings(false));
            for i in 0..5 {
                stroke.push(Point::new(f64::from(i), 0.0), pressure, f64::from(i) * 8.0);
            }
            assert_eq!(stroke.source(), WidthSource::Uniform);
            assert!(!stroke.has_pressure());
        }
        let mut stroke = PencilStroke::new(settings(true));
        for i in 0..5 {
            stroke.push(Point::new(f64::from(i), 0.0), None, f64::from(i) * 8.0);
        }
        assert_eq!(stroke.source(), WidthSource::Speed);
        // 125 mm/s everywhere: one width, the first sample included.
        let first = stroke.widths()[0].as_mm();
        assert!(
            stroke
                .widths()
                .iter()
                .all(|w| (w.as_mm() - first).abs() < 1e-9)
        );
        assert!(first > 0.2 && first < 2.0);
    }

    #[test]
    fn simulation_is_ignored_when_the_pen_has_pressure() {
        let mut stroke = PencilStroke::new(settings(true));
        for i in 0..4 {
            stroke.push(
                Point::new(f64::from(i), 0.0),
                Some(Pressure::new(0.8)),
                f64::from(i),
            );
        }
        assert_eq!(stroke.source(), WidthSource::Pressure);
    }

    #[test]
    fn too_short_strokes() {
        let mut stroke = PencilStroke::new(settings(false));
        stroke.push(Point::new(0.0, 0.0), None, 0.0);
        assert!(stroke.is_too_short());
        stroke.push(Point::new(0.05, 0.0), None, 1.0);
        assert!(stroke.is_too_short());
        stroke.push(Point::new(0.11, 0.0), None, 2.0);
        assert!(!stroke.is_too_short());
    }

    fn roped(rope_mm: f64, pressure: Option<f64>) -> PencilStroke {
        let mut stroke = PencilStroke::new(PencilSettings {
            rope: Length::from_mm(rope_mm),
            ..settings(false)
        });
        for i in 0..400 {
            let t = f64::from(i) * 0.25;
            stroke.push(
                Point::new(t, libm::sin(t / 10.0) * 5.0),
                pressure.map(|p| Pressure::new(p + 0.3 * libm::sin(t / 30.0))),
                f64::from(i) * 4.0,
            );
        }
        stroke
    }

    #[test]
    fn slice_3_criterion_2_tips_carry_the_width_of_the_sample_that_moved_them() {
        let stroke = roped(5.0, Some(0.5));
        assert!(stroke.tips().len() > 10 && stroke.tips().len() < 400);
        for (tip, &source) in stroke.tips().iter().zip(&stroke.tip_source) {
            assert_eq!(tip.width, stroke.widths()[source]);
        }
        // The pen arrays are the pen's own, so the too-short rule and widths ignore the rope.
        assert_eq!(stroke.points().len(), 400);
        let plain = roped(0.0, Some(0.5));
        assert_eq!(plain.widths(), stroke.widths());
        assert_eq!(plain.tips().len(), 400, "length 0: every sample is a tip");
    }

    #[test]
    fn the_recognition_times_are_the_moving_samples_times_one_per_tip() {
        for rope in [0.0, 5.0] {
            let stroke = roped(rope, None);
            let (tips, times) = (stroke.recognition_tips(), stroke.recognition_times());
            assert_eq!(tips.len(), times.len(), "rope {rope}");
            assert!(times.windows(2).all(|w| w[0] <= w[1]));
            assert!((times[times.len() - 1] - 399.0 * 4.0).abs() < 1e-9);
        }
    }

    #[test]
    fn slice_3_criterion_5_a_mouse_and_a_pen_give_the_same_tips() {
        let pen = roped(4.0, Some(0.5));
        let mouse = roped(4.0, None);
        let points = |s: &PencilStroke| s.tips().iter().map(|t| t.point).collect::<Vec<_>>();
        assert_eq!(points(&pen), points(&mouse));
    }

    #[test]
    fn slice_3_criterion_3_the_release_catches_up_with_the_pen() {
        let mut stroke = roped(8.0, None);
        let pen = *stroke.points().last().unwrap();
        let (tip, at) = stroke.rope().unwrap();
        assert_eq!(at, pen);
        assert!(libm::hypot(tip.x - pen.x, tip.y - pen.y) <= 8.0 + 1e-9);
        let fitted = stroke.fitted().unwrap();
        let end = fitted.anchors[fitted.anchors.len() - 1].0;
        assert!(libm::hypot(end.x - pen.x, end.y - pen.y) <= 0.01);
    }
}
