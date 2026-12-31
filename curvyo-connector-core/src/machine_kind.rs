//! What a machine is, told from its controller (`specs/0177` criterion 22, ADR r7rs).

use crate::config::ControllerConfig;
use crate::message::MachineSummary;

/// What a machine is, with the word every list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineKind {
    /// A laser.
    Laser,
    /// A mill or router: it runs spindle jobs.
    Mill,
    /// A cutting plotter.
    Plotter,
}

impl MachineKind {
    /// The kind of a machine with the controller `kind` (one of `ControllerConfig::KINDS`); the
    /// `spindle` key decides for GRBL, which drives both, and for the fake controller, which stands
    /// for either.
    #[must_use]
    pub fn of(kind: &str, spindle: bool) -> Self {
        match kind {
            "hpgl-serial" | "gpgl-usb" => Self::Plotter,
            "linuxcnc-rsh" | "smoothie-serial" | "smoothie-tcp" | "duet-http" => Self::Mill,
            "grbl-serial" | "grbl-tcp" | "fake" if spindle => Self::Mill,
            _ => Self::Laser,
        }
    }

    /// The kind of a machine with this controller.
    #[must_use]
    pub fn of_controller(controller: &ControllerConfig) -> Self {
        let spindle = matches!(
            controller,
            ControllerConfig::GrblSerial { spindle: true, .. }
                | ControllerConfig::GrblTcp { spindle: true, .. }
                | ControllerConfig::Fake { spindle: true, .. }
        );
        Self::of(controller.kind(), spindle)
    }

    /// The word: Laser, Mill or Plotter.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Laser => "Laser",
            Self::Mill => "Mill",
            Self::Plotter => "Plotter",
        }
    }
}

impl MachineSummary {
    /// What the machine is.
    #[must_use]
    pub fn machine_kind(&self) -> MachineKind {
        MachineKind::of(&self.kind, self.spindle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c22_every_controller_kind_has_its_word_and_grbl_and_the_fake_ask_for_the_spindle() {
        let words = |spindle| ControllerConfig::KINDS.map(|k| MachineKind::of(k, spindle).word());
        // In the order of `KINDS`: GRBL serial and TCP, HPGL, GP-GL, fake, LinuxCNC, Smoothieware
        // serial and TCP, Duet.
        assert_eq!(
            words(false),
            [
                "Laser", "Laser", "Plotter", "Plotter", "Laser", "Mill", "Mill", "Mill", "Mill"
            ]
        );
        assert_eq!(
            words(true),
            [
                "Mill", "Mill", "Plotter", "Plotter", "Mill", "Mill", "Mill", "Mill", "Mill"
            ]
        );
    }
}
