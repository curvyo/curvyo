//! Smoothieware's laser row: no beam word, `S` as a fraction, no air or home word (smoothieware.org *Laser cutter guide*,
//! unverified against real firmware, ADR zy8h).

use super::{AnalogAir, LaserRules, PowerWords, Scale};

pub(super) const ROW: LaserRules = LaserRules {
    name: "Smoothieware",
    home: None,
    units: Some("G21"),
    plane: Some("G17"),
    power: PowerWords::Motion,
    scale: Scale::Fraction,
    air: None,
    pin_outputs: false,
    hooks: false,
    analog_air: AnalogAir::Refuse,
};
