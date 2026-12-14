//! The note that GRBL may stand in the relative distance mode (`specs/3q0n` S16-C4, S7-C9): a
//! line with `G91` written and no `G90` answered since sets it, and `G90` goes out at the first
//! moment GRBL takes a line again, so no later file without its own `G90` moves relative.

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;

/// The line that puts GRBL back into the absolute distance mode.
pub(super) const G90: &[u8] = b"G90\n";

impl GrblController {
    /// A line of the connector's own went out: a `G91` in it sets the note.
    pub(super) fn note_distance(&mut self, line: &str) {
        if curvyo_connector_core::distance_word(line) == Some(true) {
            self.relative = true;
        }
    }

    /// GRBL answered a `G90` line with `ok`: the note clears unless a `G91` line still waits.
    pub(super) fn absolute_taken(&mut self) {
        let probe = self
            .owed
            .iter()
            .any(|o| matches!(o, Owed::Probe { g90: false, .. }));
        let stream = self
            .stream
            .as_ref()
            .is_some_and(crate::grbl::stream::Stream::relative_in_flight);
        if !probe && !stream {
            self.relative = false;
        }
    }

    /// GRBL takes lines again (the `ok` of an unlock or a homing, a stream's start, an Unlock
    /// without an alarm): `G90` once while the note is set. Never between a stream's lines in
    /// flight, whose answers come first.
    pub(super) fn restore_absolute(&mut self) {
        let in_flight = self.stream.as_ref().is_some_and(|s| s.in_flight() > 0);
        if !self.relative
            || in_flight
            || self.owed.contains(&Owed::Absolute)
            || self.owed_bytes() + G90.len() > self.rx_size
        {
            return;
        }
        self.out.extend_from_slice(G90);
        self.owed.push_back(Owed::Absolute);
    }

    /// A report: a job held after a measuring probe failed (S7-C9) stands `Idle`, unlocked by
    /// the connector, with nothing in flight: the first moment GRBL takes `G90` again.
    pub(super) fn restore_when_parked(&mut self) {
        let held = self
            .stream
            .as_ref()
            .is_some_and(|s| s.change_reported() && s.in_flight() == 0);
        let free = self.owed.is_empty()
            && self.stop.is_none()
            && self.jog.is_none()
            && self.probe.is_none()
            && self.points.is_none()
            && self.write.is_none()
            && self.read.is_none()
            && self.fresh.is_none()
            && self.pulse.is_none();
        if self.relative && held && free && !self.alarmed && self.state == "Idle" {
            self.restore_absolute();
        }
    }

    /// GRBL's answer to the connector's own `G90`.
    pub(super) fn on_absolute_answer(&mut self, code: Option<u16>) {
        if code.is_none() {
            self.absolute_taken();
        }
    }
}
