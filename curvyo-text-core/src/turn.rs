//! Degrees to radians and the shear factor of a skew, on `libm`.

use std::f64::consts::PI;

/// Degrees to radians: one multiplication, the same bits on every system (ADR vtqk decision 2).
pub(crate) fn radians(degrees: f64) -> f64 {
    degrees * (PI / 180.0)
}

/// The shear factor of a skew by `degrees`.
pub(crate) fn skew_factor(degrees: f64) -> f64 {
    libm::tan(radians(degrees))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrees_are_one_multiplication() {
        assert_eq!(radians(180.0).to_bits(), PI.to_bits());
        assert_eq!(radians(90.0).to_bits(), (90.0 * (PI / 180.0)).to_bits());
        assert_eq!(skew_factor(0.0), 0.0);
    }
}
