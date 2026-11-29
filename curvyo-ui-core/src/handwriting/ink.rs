//! Which committed strokes are waiting to be read, and when their pause is over (ADR 0095 W1,
//! W6; `specs/0158-pen-display` slice 6 criteria 4, 12).

use curvyo_document_core::{NodeId, PathSnapshot};

/// The countdown ring shows from this long after the lift, ms (criterion 4).
pub const RING_DELAY_MS: f64 = 500.0;

/// One ink stroke: its node and its path as written.
#[derive(Debug, Clone, PartialEq)]
pub struct InkStroke {
    /// The path's node.
    pub id: NodeId,
    /// The path at its commit; the stroke counts only while the document holds exactly this.
    pub snapshot: PathSnapshot,
}

/// The time of the last lift in both clocks (ADR 0095 H3): the sample clock and the host's frame
/// clock, never compared with each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lift {
    /// The lift sample's time, ms.
    pub sample_ms: f64,
    /// The host's last frame time at the lift, ms, when one was reported.
    pub frame_ms: Option<f64>,
}

/// Where the pause after the last lift stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Countdown {
    /// Nothing waits, the trigger is disarmed, or the ring does not show yet.
    Quiet,
    /// The ring shows, filled this share (0 to 1).
    Ring(f64),
    /// The pause is over: convert now.
    Due,
}

/// The ink set: the strokes written since the last conversion, release or start of the mode.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InkSet {
    strokes: Vec<InkStroke>,
    lift: Option<Lift>,
    armed: bool,
}

impl InkSet {
    /// The strokes an undone conversion gave back: ink again, with the pause trigger disarmed
    /// until a stroke is added or erased or Convert is pressed (criterion 12).
    #[must_use]
    pub fn returned(strokes: Vec<InkStroke>) -> Self {
        Self {
            strokes,
            lift: None,
            armed: false,
        }
    }

    /// Adds a stroke lifted at `lift`; the pause starts again and the trigger is armed.
    pub fn add(&mut self, stroke: InkStroke, lift: Lift) {
        self.strokes.push(stroke);
        self.lift = Some(lift);
        self.armed = true;
    }

    /// Keeps the strokes `keep` says still count; a stroke that went arms the trigger (an erased
    /// stroke, criterion 12) from `lift`. Whether any went.
    pub fn retain(&mut self, keep: impl Fn(&InkStroke) -> bool, lift: Lift) -> bool {
        let before = self.strokes.len();
        self.strokes.retain(|s| keep(s));
        let gone = self.strokes.len() != before;
        if gone && !self.strokes.is_empty() {
            self.lift = Some(lift);
            self.armed = true;
        }
        gone
    }

    /// The strokes in writing order.
    #[must_use]
    pub fn strokes(&self) -> &[InkStroke] {
        &self.strokes
    }

    /// Whether no stroke waits.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Empties the set (a release, a job start, a replaced document).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Takes the strokes out, leaving the set empty.
    pub fn take(&mut self) -> Vec<InkStroke> {
        let strokes = std::mem::take(&mut self.strokes);
        self.clear();
        strokes
    }

    /// The countdown at the clocks' latest times for a pause of `pause_ms` (0 is Off: only
    /// Convert converts). Either clock having run the pause makes it due.
    #[must_use]
    pub fn countdown(
        &self,
        sample_ms: Option<f64>,
        frame_ms: Option<f64>,
        pause_ms: f64,
    ) -> Countdown {
        let Some(lift) = self.lift.filter(|_| self.armed && !self.strokes.is_empty()) else {
            return Countdown::Quiet;
        };
        if pause_ms <= 0.0 {
            return Countdown::Quiet;
        }
        let since = |now: Option<f64>, then: Option<f64>| match (now, then) {
            (Some(now), Some(then)) => now - then,
            _ => 0.0,
        };
        let elapsed = since(sample_ms, Some(lift.sample_ms)).max(since(frame_ms, lift.frame_ms));
        if elapsed >= pause_ms {
            Countdown::Due
        } else if pause_ms > RING_DELAY_MS && elapsed >= RING_DELAY_MS {
            Countdown::Ring((elapsed - RING_DELAY_MS) / (pause_ms - RING_DELAY_MS))
        } else {
            Countdown::Quiet
        }
    }
}

#[cfg(test)]
#[path = "ink_tests.rs"]
mod tests;
