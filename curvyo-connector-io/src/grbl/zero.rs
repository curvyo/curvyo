//! How `GrblController` writes Zero X Y and Zero Z (`specs/0161-cnc-output` criterion 97, adrs
//! CN40): one `G10 L20 P1` line, so the head's place becomes the work zero of `G54`.

use curvyo_connector_core::ZeroAxes;

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;

impl GrblController {
    /// Writes `axes`' line when nothing else owns the link (no stream but a reported tool
    /// change's hold, no stop, homing, jog, pulse or alarm) and it fits GRBL's buffer; the new
    /// work position comes with the next report.
    pub(super) fn set_zero(&mut self, axes: ZeroAxes) {
        let busy = self.stream_owns_link()
            || self.stop.is_some()
            || self.home_in_flight()
            || self.jogging()
            || self.pulse.is_some()
            || self.write.is_some()
            || self.alarmed;
        let line = axes.line();
        if busy || self.owed_bytes() + line.len() + 1 > self.rx_size {
            return;
        }
        self.out.extend_from_slice(line.as_bytes());
        self.out.push(b'\n');
        self.owed.push_back(Owed::Line(line.len() + 1));
    }
}
