// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces `lib/utils/prng.py` (`iter_uniform_floats`, on `hashlib.blake2s`)
// with own code; see `NOTICE.md`.

//! The port's repeatable random numbers: uniform floats from a seed, a stream name and an index,
//! counter-mode splitmix64 (`adrs.md` EM21: the same seed repeats in Curvyo, not Ink/Stitch's
//! sequence).

/// One splitmix64 step of `x`.
const fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Uniform floats in `[0, 1)` (upstream `iter_uniform_floats`).
pub(crate) struct UniformFloats {
    key: u64,
    counter: u64,
}

impl UniformFloats {
    /// The sequence of `seed`, the stream `stream` and the index `index`.
    pub(crate) fn new(seed: u32, stream: &str, index: u64) -> Self {
        let mut key = mix(u64::from(seed));
        for byte in stream.bytes() {
            key = mix(key ^ u64::from(byte));
        }
        Self {
            key: mix(key ^ index),
            counter: 0,
        }
    }
}

impl Iterator for UniformFloats {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        self.counter += 1;
        let bits = mix(self.key ^ mix(self.counter)) >> 11;
        #[allow(clippy::cast_precision_loss)] // 53 bits, exact
        Some(bits as f64 / (1_u64 << 53) as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_repeats_and_another_differs() {
        let a: Vec<f64> = UniformFloats::new(7, "meander-fill", 0).take(5).collect();
        let b: Vec<f64> = UniformFloats::new(7, "meander-fill", 0).take(5).collect();
        let c: Vec<f64> = UniformFloats::new(8, "meander-fill", 0).take(5).collect();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.iter().all(|v| (0.0..1.0).contains(v)));
    }
}
