//! Whether the tip of a Pencil stroke has rested at its end (`specs/0158-pen-display` slice 5
//! criteria 16 to 19; ADR 0095 amendment H3).
//!
//! The stillness starts at a tip more than r from where the last one started; its start is kept on
//! two clocks, the sample time of that tip and the frame time the host last reported, and "held"
//! is either clock's elapsed time reaching the Hold time. The two clocks are never compared with
//! each other, so a pen that sends nothing while still is held by the frame clock alone.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::time::Duration;

use curvyo_document_core::{Length, Point};

/// r, the stillness radius in screen px (the session converts it at the stroke's first sample).
pub const HOLD_RADIUS_PX: f64 = 4.0;
/// Once the preview shows, only a tip farther than this many r cancels it (UX notes 14.3).
pub const HOLD_CANCEL_RADII: f64 = 2.0;
/// The recogniser runs once this long into a stillness, when the Hold time is longer than
/// [`HOLD_RING_MIN`] (the ring's grace, UX notes 14.3).
pub const HOLD_GRACE: Duration = Duration::from_millis(150);
/// A Hold time this short or shorter shows no ring: the recogniser runs at the Hold time.
pub const HOLD_RING_MIN: Duration = Duration::from_millis(300);

/// What a sample or a frame did to the hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldStep {
    /// Nothing to do.
    None,
    /// The stillness is due for its one recogniser run: call [`HoldWatch::checked`].
    Check,
    /// The Hold time is reached and the recogniser was sure: the preview shows.
    Show,
    /// The tip left the shown preview's cancel radius: the preview goes.
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Waiting,
    Checked { sure: bool },
    Showing,
}

/// The hold of one stroke.
#[derive(Debug, Clone, PartialEq)]
pub struct HoldWatch {
    radius_mm: f64,
    hold_ms: f64,
    anchor: Option<Point>,
    since_sample: f64,
    last_sample: f64,
    since_frame: Option<f64>,
    last_frame: Option<f64>,
    phase: Phase,
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

impl HoldWatch {
    /// A watch of radius r (document mm) and the Hold time `hold` (0 never holds).
    #[must_use]
    pub fn new(radius: Length, hold: Duration) -> Self {
        Self {
            radius_mm: radius.as_mm(),
            hold_ms: millis(hold),
            anchor: None,
            since_sample: 0.0,
            last_sample: 0.0,
            since_frame: None,
            last_frame: None,
            phase: Phase::Waiting,
        }
    }

    fn restart(&mut self, point: Point, time_ms: f64) {
        self.anchor = Some(point);
        self.since_sample = time_ms;
        self.since_frame = self.last_frame;
        self.phase = Phase::Waiting;
    }

    /// The tip `point` at sample time `time_ms`: moving beyond r starts a new stillness, moving
    /// beyond 2r cancels a shown preview.
    pub fn tip(&mut self, point: Point, time_ms: f64) -> HoldStep {
        let away = self
            .anchor
            .map_or(f64::INFINITY, |a| libm::hypot(point.x - a.x, point.y - a.y));
        self.last_sample = time_ms;
        if self.phase == Phase::Showing {
            if away > HOLD_CANCEL_RADII * self.radius_mm {
                self.restart(point, time_ms);
                return HoldStep::Cancel;
            }
            return HoldStep::None;
        }
        if away > self.radius_mm {
            self.restart(point, time_ms);
        }
        self.advance()
    }

    /// A frame the host reported at `time_ms` (its animation frame, before the frame's samples).
    pub fn frame(&mut self, time_ms: f64) -> HoldStep {
        self.last_frame = Some(time_ms);
        if self.anchor.is_some() && self.since_frame.is_none() {
            self.since_frame = Some(time_ms);
        }
        if self.phase == Phase::Showing {
            return HoldStep::None;
        }
        self.advance()
    }

    /// How long the tip has rested, ms: the longer of the two clocks.
    #[must_use]
    pub fn held_ms(&self) -> f64 {
        let by_samples = self.last_sample - self.since_sample;
        let by_frames = match (self.since_frame, self.last_frame) {
            (Some(since), Some(last)) => last - since,
            _ => 0.0,
        };
        by_samples.max(by_frames)
    }

    fn check_at_ms(&self) -> f64 {
        if self.hold_ms > millis(HOLD_RING_MIN) {
            millis(HOLD_GRACE)
        } else {
            self.hold_ms
        }
    }

    fn advance(&mut self) -> HoldStep {
        if self.hold_ms <= 0.0 || self.anchor.is_none() {
            return HoldStep::None;
        }
        let held = self.held_ms();
        match self.phase {
            Phase::Waiting if held >= self.check_at_ms() => HoldStep::Check,
            Phase::Checked { sure: true } if held >= self.hold_ms => {
                self.phase = Phase::Showing;
                HoldStep::Show
            }
            _ => HoldStep::None,
        }
    }

    /// The recogniser's answer for this stillness; [`HoldStep::Show`] when it is sure and the
    /// Hold time is already reached.
    pub fn checked(&mut self, sure: bool) -> HoldStep {
        self.phase = Phase::Checked { sure };
        self.advance()
    }

    /// Whether the preview shows.
    #[must_use]
    pub fn showing(&self) -> bool {
        self.phase == Phase::Showing
    }

    /// Where the stillness began.
    #[must_use]
    pub const fn anchor(&self) -> Option<Point> {
        self.anchor
    }

    /// `tips` without the dwell at their end: the trailing tips within r of where the stillness
    /// began collapse to the first of them, so the recogniser judges the stroke as drawn and not
    /// the resting pen's jitter (criterion 16).
    #[must_use]
    pub fn without_dwell(&self, tips: &[Point]) -> Vec<Point> {
        let Some(anchor) = self.anchor else {
            return tips.to_vec();
        };
        let within = |p: &Point| libm::hypot(p.x - anchor.x, p.y - anchor.y) <= self.radius_mm;
        let resting = tips.iter().rev().take_while(|p| within(p)).count();
        let keep = tips.len() - resting.saturating_sub(1);
        tips[..keep].to_vec()
    }

    /// The dwell ring's share from 0 to 1 while the recogniser is sure, the grace is over and the
    /// preview does not show yet; `None` otherwise (and always for a Hold time of
    /// [`HOLD_RING_MIN`] or less).
    #[must_use]
    pub fn ring_share(&self) -> Option<f64> {
        let grace = millis(HOLD_GRACE);
        if self.phase != (Phase::Checked { sure: true }) || self.hold_ms <= millis(HOLD_RING_MIN) {
            return None;
        }
        let held = self.held_ms();
        (held >= grace).then(|| ((held - grace) / (self.hold_ms - grace)).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch() -> HoldWatch {
        HoldWatch::new(Length::from_mm(1.0), Duration::from_millis(500))
    }

    /// Feeds samples at `point` every 10 ms from `from` to `to`, answering every check with
    /// `sure`; the first step other than None and Check.
    fn rest(w: &mut HoldWatch, point: Point, (from, to): (u32, u32), sure: bool) -> HoldStep {
        for t in (from..=to).step_by(10) {
            let mut step = w.tip(point, f64::from(t));
            if step == HoldStep::Check {
                step = w.checked(sure);
            }
            if step != HoldStep::None {
                return step;
            }
        }
        HoldStep::None
    }

    #[test]
    fn criterion_18_490_ms_shows_nothing_and_500_ms_shows_the_preview() {
        let mut w = watch();
        assert_eq!(
            rest(&mut w, Point::new(0.0, 0.0), (0, 490), true),
            HoldStep::None
        );
        assert!(!w.showing());
        assert_eq!(w.tip(Point::new(0.0, 0.0), 500.0), HoldStep::Show);
        assert!(w.showing());
    }

    #[test]
    fn criterion_18_the_frame_clock_holds_when_the_samples_stop() {
        let mut w = watch();
        w.frame(1000.0);
        assert_eq!(w.tip(Point::new(0.0, 0.0), 7.0), HoldStep::None);
        assert_eq!(w.frame(1160.0), HoldStep::Check);
        assert_eq!(w.checked(true), HoldStep::None);
        assert_eq!(w.frame(1490.0), HoldStep::None);
        assert_eq!(w.frame(1500.0), HoldStep::Show);
    }

    #[test]
    fn criterion_18_drift_within_r_is_still_and_beyond_r_is_not() {
        let mut w = watch();
        w.tip(Point::new(0.0, 0.0), 0.0);
        w.tip(Point::new(0.9, 0.0), 250.0);
        let mut step = w.tip(Point::new(0.0, 0.9), 500.0);
        if step == HoldStep::Check {
            step = w.checked(true);
        }
        assert_eq!(step, HoldStep::Show);
        let mut w = watch();
        w.tip(Point::new(0.0, 0.0), 0.0);
        assert_eq!(w.tip(Point::new(1.1, 0.0), 250.0), HoldStep::None);
        assert_eq!(
            w.tip(Point::new(1.1, 0.0), 500.0),
            HoldStep::Check,
            "a new stillness"
        );
    }

    #[test]
    fn criterion_16_not_sure_shows_nothing_and_runs_once() {
        let mut w = watch();
        let mut checks = 0;
        for t in (0..=900).step_by(10) {
            if w.tip(Point::new(0.0, 0.0), f64::from(t)) == HoldStep::Check {
                checks += 1;
                assert_eq!(w.checked(false), HoldStep::None);
            }
        }
        assert_eq!(checks, 1);
        assert!(!w.showing());
    }

    #[test]
    fn criterion_17_a_slip_within_2r_keeps_the_preview_and_beyond_cancels_it() {
        let mut w = watch();
        assert_eq!(
            rest(&mut w, Point::new(0.0, 0.0), (0, 500), true),
            HoldStep::Show
        );
        assert_eq!(w.tip(Point::new(1.9, 0.0), 510.0), HoldStep::None);
        assert!(w.showing());
        assert_eq!(w.tip(Point::new(2.1, 0.0), 520.0), HoldStep::Cancel);
        assert!(!w.showing());
        // A later hold at the new end shows again.
        assert_eq!(
            rest(&mut w, Point::new(2.1, 0.0), (530, 1100), true),
            HoldStep::Show
        );
    }

    #[test]
    fn the_dwell_at_the_end_collapses_to_where_the_stillness_began() {
        let mut w = watch();
        let mut tips: Vec<Point> = (0..=20)
            .map(|x| Point::new(2.0 * f64::from(x), 0.0))
            .collect();
        for &tip in &tips {
            w.tip(tip, 0.0);
        }
        // The pen rests at (40, 0) and jitters within r = 1 mm.
        for k in 0..60 {
            let a = f64::from(k) * 2.4;
            let jitter = Point::new(40.0 + 0.9 * libm::cos(a), 0.9 * libm::sin(a));
            w.tip(jitter, f64::from(k) * 5.0);
            tips.push(jitter);
        }
        let kept = w.without_dwell(&tips);
        assert_eq!(kept.len(), 21, "the line and one point of the dwell");
        assert_eq!(kept[20], Point::new(40.0, 0.0));
        // Without a stillness the tips are kept as they are.
        let fresh = watch();
        assert_eq!(fresh.without_dwell(&tips).len(), tips.len());
    }

    #[test]
    fn hold_0_never_holds_and_a_short_hold_has_no_ring() {
        let mut w = HoldWatch::new(Length::from_mm(1.0), Duration::ZERO);
        assert_eq!(
            rest(&mut w, Point::new(0.0, 0.0), (0, 3000), true),
            HoldStep::None
        );
        let mut w = HoldWatch::new(Length::from_mm(1.0), Duration::from_millis(300));
        assert_eq!(w.tip(Point::new(0.0, 0.0), 0.0), HoldStep::None);
        assert_eq!(
            w.tip(Point::new(0.0, 0.0), 150.0),
            HoldStep::None,
            "no grace check"
        );
        assert_eq!(w.tip(Point::new(0.0, 0.0), 300.0), HoldStep::Check);
        assert_eq!(w.checked(true), HoldStep::Show);
        let mut w = watch();
        rest(&mut w, Point::new(0.0, 0.0), (0, 200), true);
        assert!(w.ring_share().is_some_and(|s| s > 0.0 && s < 0.2));
    }
}
