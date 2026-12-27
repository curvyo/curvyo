//! `FluidNC`'s laser row: GRBL's words, no analog air output (wiki.fluidnc.com was unreachable on 2026-12-27; no documented
//! difference found, ADR zy8h).

use super::AnalogAir;

pub(super) const ROW: super::LaserRules = super::LaserRules {
    name: "FluidNC",
    analog_air: AnalogAir::Refuse,
    ..super::grbl::ROW
};
