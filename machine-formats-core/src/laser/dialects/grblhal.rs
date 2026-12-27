//! grblHAL's laser row: GRBL's words, plus pin outputs and the analog air pump.

use super::{AnalogAir, LaserRules};

pub(super) const ROW: LaserRules = LaserRules {
    name: "grblHAL",
    pin_outputs: true,
    analog_air: AnalogAir::Write,
    ..super::grbl::ROW
};
