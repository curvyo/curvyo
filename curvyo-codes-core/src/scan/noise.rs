//! The seeded noise of the scan conditions: M. E. O'Neill's PCG32 (`pcg32_oneseq`), a copy of the
//! generator of the tiling variance (`curvyo-ui-core/src/tiling/pcg32.rs`, `docs/guides/pcg32.md`) so
//! that a core crate does not depend on ui-core; the two copies are listed in `docs/technical-debt.md`
//! and both are checked against `tests/fixtures/tiling/pcg32.json`.

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const INCREMENT: u64 = 1_442_695_040_888_963_407;

/// One PCG32 stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pcg32 {
    state: u64,
}

impl Pcg32 {
    /// The stream of `seed`: state 0, one step, add the seed, one step.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        let mut rng = Self { state: 0 };
        rng.step();
        rng.state = rng.state.wrapping_add(seed);
        rng.step();
        rng
    }

    const fn step(&mut self) {
        self.state = self.state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
    }

    /// The next output.
    pub const fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.step();
        // invariant: the shifts leave 32 significant bits and 5 bits, the truncations are exact.
        #[allow(clippy::cast_possible_truncation)]
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        #[allow(clippy::cast_possible_truncation)]
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/tiling/pcg32.json");

    #[test]
    fn the_first_outputs_match_the_reference_c_implementation() {
        let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
        for sequence in fixture["sequences"].as_array().unwrap() {
            let mut rng = Pcg32::new(sequence["seed"].as_u64().unwrap());
            for output in sequence["outputs"].as_array().unwrap() {
                assert_eq!(u64::from(rng.next_u32()), output.as_u64().unwrap());
            }
        }
    }
}
