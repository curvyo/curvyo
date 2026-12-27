//! GRBL 1.1's laser row.

use super::{AirWords, AnalogAir, LaserRules, PowerWords, Scale};

pub(super) const ROW: LaserRules = LaserRules {
    name: "GRBL",
    home: Some("$H"),
    units: Some("G21"),
    plane: Some("G17"),
    power: PowerWords::Spindle {
        off: "M5",
        constant: "M3",
        dynamic: "M4",
    },
    scale: Scale::Controller,
    air: Some(AirWords {
        on: "M8",
        off: "M9",
    }),
    pin_outputs: false,
    hooks: true,
    analog_air: AnalogAir::Drop,
};
