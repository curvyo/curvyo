//! Marlin's laser row: inline power words, `S` 0 to 255, `G28` to home, no unit or plane word (marlinfw.org *M3*, *M4*, *M5*,
//! *Laser/Spindle*, unverified against real firmware, ADR zy8h).

use super::{AirWords, AnalogAir, LaserRules, PowerWords, Scale};

pub(super) const ROW: LaserRules = LaserRules {
    name: "Marlin",
    home: Some("G28"),
    units: None,
    plane: None,
    power: PowerWords::Inline {
        off: "M5",
        constant: "M3 I",
        dynamic: "M4 I",
        end: "M5 I",
    },
    scale: Scale::Fixed(255),
    air: Some(AirWords {
        on: "M8",
        off: "M9",
    }),
    pin_outputs: false,
    hooks: false,
    analog_air: AnalogAir::Refuse,
};
