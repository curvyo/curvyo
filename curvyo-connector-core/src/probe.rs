//! One probing leg: its bounds, the line it writes and why it is refused (`specs/3q0n` S16-C2 to
//! C5, ADR 658s decision 1). The cycles that chain legs live in `curvyo-cnc-core`; the connector
//! runs one leg at a time and never continues by itself.
//!
//! The line is `G91 G38.2 <axis><sign><travel> F<feed>`: incremental, bounded by the travel, at
//! the configured feed. `G90` follows only after the leg's answer and never in an alarm.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::jog::{JogAxis, TravelBox};
use crate::millimetres::Millimetres;

/// The shortest travel of a leg, in mm (safety rule 1).
pub const MIN_TRAVEL_MM: f64 = 1.0;
/// The longest travel a leg may ask for, in mm (a sanity bound).
pub const MAX_TRAVEL_MM: f64 = 500.0;
/// The soft travel limit is kept this far, in mm (safety rule 1).
pub const LIMIT_MARGIN_MM: f64 = 1.0;
/// The largest probe feed, in mm/min (a sanity bound).
pub const MAX_FEED: f64 = 2_000.0;

/// The direction of a probing leg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeSign {
    /// Towards larger values.
    Plus,
    /// Towards smaller values.
    Minus,
}

impl ProbeSign {
    /// 1 or -1.
    #[must_use]
    pub fn factor(self) -> f64 {
        match self {
            Self::Plus => 1.0,
            Self::Minus => -1.0,
        }
    }
}

/// How a leg ended at the controller.
#[derive(Debug, Clone, PartialEq)]
pub enum ProbeResult {
    /// `[PRB:x,y,z:1]`: the probe touched at this machine position.
    Contact([Millimetres; 3]),
    /// `ALARM:4`, `ALARM:5` or an `error:` line: no contact, with the controller's words.
    NoContact {
        /// The sentence.
        text: String,
    },
    /// The probe pin was closed before the leg: nothing was written.
    Closed,
    /// The controller side wrote nothing and says why (a stale status, a state word).
    Refused {
        /// The sentence.
        detail: String,
    },
    /// The leg failed after it was written (a hold, a door, a reset, a refused `G90`).
    Failed {
        /// The sentence.
        detail: String,
    },
}

/// Why a leg is not run, in the sentence the app shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProbeRefusal {
    /// The travel is under 1 mm or beyond the sanity bound, or the feed is not usable.
    #[error("The probe travel or feed is outside what a leg may ask for.")]
    Request,
    /// The machine is not `Idle`.
    #[error("Not idle.")]
    NotIdle,
    /// The controller reports a state word.
    #[error("Controller state: {0}.")]
    Word(&'static str),
    /// Homing is on and the machine is not homed.
    #[error("Home first.")]
    HomeRequired,
    /// The leg would end within 1 mm of the soft travel limit or beyond it.
    #[error("Less than 1 mm to the travel limit.")]
    OutsideTravel,
    /// The last status is older than 2 s or none arrived.
    #[error("No recent status.")]
    NoRecentStatus,
    /// The controller reports an open door (`Pn:D`).
    #[error("The door is open.")]
    Door,
}

/// The bounds of one request: a finite travel of 1 to 500 mm and a feed of 1 to 2,000 mm/min.
#[must_use]
pub fn probe_request_refusal(travel: Millimetres, feed: f64) -> Option<ProbeRefusal> {
    let travel_ok = travel.0.is_finite() && (MIN_TRAVEL_MM..=MAX_TRAVEL_MM).contains(&travel.0);
    let feed_ok = feed.is_finite() && (1.0..=MAX_FEED).contains(&feed);
    (!(travel_ok && feed_ok)).then_some(ProbeRefusal::Request)
}

/// The refusal of the travel: homed with a known travel, the leg may not end within 1 mm of the
/// limit or beyond it. Unhomed or with the travel unknown, the controller's own limits decide
/// (permit over refuse).
#[must_use]
pub fn probe_travel_refusal(
    from: [f64; 3],
    axis: JogAxis,
    sign: ProbeSign,
    travel: Millimetres,
    within: Option<&TravelBox>,
    homed: bool,
) -> Option<ProbeRefusal> {
    let within = within.filter(|_| homed)?;
    let i = axis.index();
    let (low, high) = match axis {
        JogAxis::X => (within.min[0], within.max[0]),
        JogAxis::Y => (within.min[1], within.max[1]),
        JogAxis::Z => {
            let [low, high] = within.z?;
            (low, high)
        }
    };
    let room = match sign {
        ProbeSign::Plus => high - from[i],
        ProbeSign::Minus => from[i] - low,
    };
    (travel.0 > room - LIMIT_MARGIN_MM + 1e-9).then_some(ProbeRefusal::OutsideTravel)
}

/// The line of one leg: `G91 G38.2 X20.000 F100`, newline included.
#[must_use]
pub fn probe_line(axis: JogAxis, sign: ProbeSign, travel: Millimetres, feed: f64) -> String {
    let mut line = String::from("G91 G38.2 ");
    let _ = writeln!(
        line,
        "{}{:.3} F{feed:.0}",
        axis.letter(),
        sign.factor() * travel.0
    );
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s16_c03_the_line_is_incremental_bounded_and_at_the_feed() {
        let l = |a, s, t, f| probe_line(a, s, Millimetres(t), f);
        assert_eq!(
            l(JogAxis::X, ProbeSign::Plus, 20.0, 100.0),
            "G91 G38.2 X20.000 F100\n"
        );
        assert_eq!(
            l(JogAxis::Y, ProbeSign::Minus, 20.0, 100.0),
            "G91 G38.2 Y-20.000 F100\n"
        );
        assert_eq!(
            l(JogAxis::Z, ProbeSign::Minus, 2.5, 20.0),
            "G91 G38.2 Z-2.500 F20\n"
        );
    }

    #[test]
    fn s16_c02_travel_and_feed_bounds() {
        let t = |m, f| probe_request_refusal(Millimetres(m), f);
        assert_eq!(t(20.0, 100.0), None);
        assert_eq!(t(1.0, 1.0), None);
        for (m, f) in [
            (0.99, 100.0),
            (501.0, 100.0),
            (f64::NAN, 100.0),
            (20.0, 0.0),
            (20.0, 2_001.0),
            (20.0, f64::INFINITY),
        ] {
            assert_eq!(t(m, f), Some(ProbeRefusal::Request), "{m} {f}");
        }
    }

    #[test]
    fn s16_c02_a_homed_leg_keeps_a_millimetre_from_the_soft_limit() {
        let within = TravelBox::new([200.0, 200.0], [false, false]);
        let r = |from: [f64; 3], axis, sign, t, homed| {
            probe_travel_refusal(from, axis, sign, Millimetres(t), Some(&within), homed)
        };
        // 30 mm of room towards the end of X (limit 0): 29 mm is allowed, 29.5 is not
        let from = [-30.0, -100.0, 0.0];
        assert_eq!(r(from, JogAxis::X, ProbeSign::Plus, 29.0, true), None);
        assert_eq!(
            r(from, JogAxis::X, ProbeSign::Plus, 29.5, true),
            Some(ProbeRefusal::OutsideTravel)
        );
        // towards the minus end: -200 limit, 170 mm of room
        assert_eq!(r(from, JogAxis::X, ProbeSign::Minus, 169.0, true), None);
        assert_eq!(
            r(from, JogAxis::X, ProbeSign::Minus, 170.0, true),
            Some(ProbeRefusal::OutsideTravel)
        );
        // not homed: the controller decides
        assert_eq!(r(from, JogAxis::X, ProbeSign::Plus, 100.0, false), None);
    }
}
