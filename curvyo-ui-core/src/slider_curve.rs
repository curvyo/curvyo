//! Maps a slider position to a value on a logarithmic track, and back.
//!
//! These curves decide a number that is stored (a log bar's value, Levels' gamma), so they run on
//! `libm` here and the browser calls them through the wasm module: the JavaScript engines of the
//! desktop app approximate `Math.log`, `Math.pow` and `**` differently (ADR vtqk decision 7,
//! amendment 4). The snapping and rounding around them stay in TypeScript, which is exact.

#![deny(clippy::disallowed_methods)]

/// The value at position `p` (0 to 1) of a log track from `min` to `max`: `min * (max/min)^p`.
#[must_use]
pub fn log_track_value(min: f64, max: f64, p: f64) -> f64 {
    min * libm::pow(max / min, p)
}

/// The position (0 to 1) of `v` on a log track from `min` to `max`: `ln(v/min) / ln(max/min)`.
#[must_use]
pub fn log_track_position(min: f64, max: f64, v: f64) -> f64 {
    libm::log(v / min) / libm::log(max / min)
}

/// The share `(100^p - 1) / 99` of the span at position `p` of the generator sliders' curve.
#[must_use]
pub fn hundred_curve_value(p: f64) -> f64 {
    (libm::pow(100.0, p) - 1.0) / 99.0
}

/// The position of the share `t` of the span on the same curve: `ln(1 + 99 t) / ln(100)`, and -1
/// below the track's left end, where `1 + 99 t` is not positive.
#[must_use]
pub fn hundred_curve_position(t: f64) -> f64 {
    let inner = 1.0 + 99.0 * t;
    if inner > 0.0 {
        libm::log(inner) / libm::log(100.0)
    } else {
        -1.0
    }
}

/// The Levels gamma whose mid grey sits at fraction `t` between the black and white points:
/// `ln(t) / ln(0.5)` (the caller keeps `t` inside 0.001 to 0.999).
#[must_use]
pub fn levels_gamma(t: f64) -> f64 {
    libm::log(t) / libm::log(0.5)
}

/// The fraction between the black and white points at which `gamma` puts mid grey: `0.5^gamma`
/// (the inverse of [`levels_gamma`]; the caller keeps `gamma` at 0.01 or more).
#[must_use]
pub fn levels_mid(gamma: f64) -> f64 {
    libm::pow(0.5, gamma)
}

#[cfg(test)]
#[allow(
    clippy::unreadable_literal,
    clippy::excessive_precision,
    reason = "the tables hold the bits and inputs as printed"
)]
mod tests {
    use super::*;

    const LOG_TRACK_VALUE: [(f64, f64, f64, u64, u64); 44] = [
        (0.1, 100.0, 0.0, 0x3fb999999999999a, 0x3fb999999999999a),
        (0.1, 100.0, 0.001, 0x3fb9c70702b3d85c, 0x3fb9c70702b3d85c),
        (0.1, 100.0, 0.1, 0x3fc98a13577c93c0, 0x3fc98a13577c93c0),
        (0.1, 100.0, 0.25, 0x3fe1feb33c1c381f, 0x3fe1feb33c1c381f),
        (
            0.1,
            100.0,
            0.3333333333333333,
            0x3fefffffffffffff,
            0x3fefffffffffffff,
        ),
        (0.1, 100.0, 0.5, 0x40094c583ada5b53, 0x40094c583ada5b53),
        (0.1, 100.0, 0.7, 0x40292db2b73b2f83, 0x40292db2b73b2f83),
        (0.1, 100.0, 0.75, 0x4031c86531b4ac69, 0x4031c86531b4ac69),
        (0.1, 100.0, 0.9, 0x40490f3253c017a2, 0x40490f3253c017a2),
        (0.1, 100.0, 0.999, 0x4058d3f1556f843f, 0x4058d3f1556f843f),
        (0.1, 100.0, 1.0, 0x4059000000000000, 0x4059000000000000),
        (1.0, 1000.0, 0.0, 0x3ff0000000000000, 0x3ff0000000000000),
        (1.0, 1000.0, 0.001, 0x3ff01c6461b06739, 0x3ff01c6461b06739),
        (1.0, 1000.0, 0.1, 0x3fffec982d5bb8b0, 0x3fffec982d5bb8b0),
        (1.0, 1000.0, 0.25, 0x40167e600b234626, 0x40167e600b234626),
        (
            1.0,
            1000.0,
            0.3333333333333333,
            0x4023ffffffffffff,
            0x4023ffffffffffff,
        ),
        (1.0, 1000.0, 0.5, 0x403f9f6e4990f227, 0x403f9f6e4990f227),
        (1.0, 1000.0, 0.7, 0x405f791f6509fb63, 0x405f791f6509fb63),
        (1.0, 1000.0, 0.75, 0x40663a7e7e21d783, 0x40663a7e7e21d783),
        (1.0, 1000.0, 0.9, 0x407f52fee8b01d8a, 0x407f52fee8b01d8a),
        (1.0, 1000.0, 0.999, 0x408f08edaacb654e, 0x408f08edaacb654e),
        (1.0, 1000.0, 1.0, 0x408f400000000000, 0x408f400000000000),
        (0.01, 4.0, 0.0, 0x3f847ae147ae147b, 0x3f847ae147ae147b),
        (0.01, 4.0, 0.001, 0x3f849a6306ba17e0, 0x3f849a6306ba17e0),
        (0.01, 4.0, 0.1, 0x3f92a47ff47d98cc, 0x3f92a47ff47d98cc),
        (0.01, 4.0, 0.25, 0x3fa6e5b7d16657e1, 0x3fa6e5b7d16657e1),
        (
            0.01,
            4.0,
            0.3333333333333333,
            0x3fb2dcbbd814f685,
            0x3fb2dcbbd814f685,
        ),
        (0.01, 4.0, 0.5, 0x3fc999999999999a, 0x3fc999999999999a),
        (0.01, 4.0, 0.7, 0x3fe53666c636dad2, 0x3fe53666c636dad2),
        (0.01, 4.0, 0.75, 0x3fec9f25c5bfedda, 0x3fec9f25c5bfedda),
        (0.01, 4.0, 0.9, 0x400193b43862cff2, 0x400193b43862cff2),
        (0.01, 4.0, 0.999, 0x400fcf108df314f3, 0x400fcf108df314f3),
        (0.01, 4.0, 1.0, 0x4010000000000000, 0x4010000000000000),
        (5.0, 500.0, 0.0, 0x4014000000000000, 0x4014000000000000),
        (5.0, 500.0, 0.001, 0x401417a20235d16b, 0x401417a20235d16b),
        (5.0, 500.0, 0.1, 0x401fb2a734897868, 0x401fb2a734897868),
        (5.0, 500.0, 0.25, 0x402f9f6e4990f228, 0x402f9f6e4990f226),
        (
            5.0,
            500.0,
            0.3333333333333333,
            0x4037353bd4393a75,
            0x4037353bd4393a75,
        ),
        (5.0, 500.0, 0.5, 0x4049000000000000, 0x4049000000000000),
        (5.0, 500.0, 0.7, 0x405f66095d5c7f52, 0x405f66095d5c7f52),
        (5.0, 500.0, 0.75, 0x4063c3a4edfa9758, 0x4063c3a4edfa9758),
        (5.0, 500.0, 0.9, 0x4073b7a8a4390b7e, 0x4073b7a8a4390b7e),
        (5.0, 500.0, 0.999, 0x407f1b3e4b73d051, 0x407f1b3e4b73d051),
        (5.0, 500.0, 1.0, 0x407f400000000000, 0x407f400000000000),
    ];

    const LOG_TRACK_POSITION: [(f64, f64, f64, u64, u64); 24] = [
        (0.1, 100.0, 0.1, 0x0000000000000000, 0x0000000000000000),
        (0.1, 100.0, 0.2, 0x3fb9b019c0d4a2a9, 0x3fb9b019c0d4a2a9),
        (
            0.1,
            100.0,
            0.37000000000000005,
            0x3fc83e472d110156,
            0x3fc83e472d110156,
        ),
        (0.1, 100.0, 50.05, 0x3feccb2c39163f94, 0x3feccb2c39163f94),
        (0.1, 100.0, 90.0, 0x3fef830d321a9caa, 0x3fef830d321a9caa),
        (0.1, 100.0, 100.0, 0x3ff0000000000000, 0x3ff0000000000000),
        (1.0, 1000.0, 1.0, 0x0000000000000000, 0x0000000000000000),
        (1.0, 1000.0, 2.0, 0x3fb9b019c0d4a2a9, 0x3fb9b019c0d4a2a9),
        (1.0, 1000.0, 3.7, 0x3fc83e472d110156, 0x3fc83e472d110156),
        (1.0, 1000.0, 500.5, 0x3feccb2c39163f94, 0x3feccb2c39163f94),
        (1.0, 1000.0, 900.0, 0x3fef830d321a9caa, 0x3fef830d321a9caa),
        (1.0, 1000.0, 1000.0, 0x3ff0000000000000, 0x3ff0000000000000),
        (0.01, 4.0, 0.01, 0x0000000000000000, 0x0000000000000000),
        (0.01, 4.0, 0.02, 0x3fbd9dcd21439835, 0x3fbd9dcd21439835),
        (
            0.01,
            4.0,
            0.037000000000000005,
            0x3fcbf36bb7448956,
            0x3fcbf36bb7448956,
        ),
        (0.01, 4.0, 2.005, 0x3fec4fb0532e3dcc, 0x3fec4fb0532e3dcc),
        (0.01, 4.0, 3.6, 0x3fef6ff15e35b24c, 0x3fef6ff15e35b24c),
        (0.01, 4.0, 4.0, 0x3ff0000000000000, 0x3ff0000000000000),
        (5.0, 500.0, 5.0, 0x0000000000000000, 0x0000000000000000),
        (5.0, 500.0, 10.0, 0x3fc34413509f79fe, 0x3fc34413509f79fe),
        (5.0, 500.0, 18.5, 0x3fd22eb561ccc100, 0x3fd22eb561ccc100),
        (5.0, 500.0, 252.5, 0x3feb40ae75c94136, 0x3feb40ae75c94136),
        (5.0, 500.0, 450.0, 0x3fef4493cb27eafe, 0x3fef4493cb27eafe),
        (5.0, 500.0, 500.0, 0x3ff0000000000000, 0x3ff0000000000000),
    ];

    const HUNDRED_CURVE_VALUE: [(f64, u64, u64); 11] = [
        (0.0, 0x0000000000000000, 0x0000000000000000),
        (0.001, 0x3f0871c965b1d2bf, 0x3f0871c965b1d2bf),
        (0.1, 0x3f7832ffe8496084, 0x3f7832ffe8496084),
        (0.25, 0x3f965d895905a209, 0x3f965d895905a208),
        (0.3333333333333333, 0x3fa2d55104e2c1e5, 0x3fa2d55104e2c1e5),
        (0.5, 0x3fb745d1745d1746, 0x3fb745d1745d1746),
        (0.7, 0x3fcf2f19b7f83d5c, 0x3fcf2f19b7f83d5c),
        (0.75, 0x3fd3cbea34bacb17, 0x3fd3cbea34bacb17),
        (0.9, 0x3fe41243e5566a03, 0x3fe41243e5566a03),
        (0.999, 0x3fefd9fb2215874f, 0x3fefd9fb2215874f),
        (1.0, 0x3ff0000000000000, 0x3ff0000000000000),
    ];

    const HUNDRED_CURVE_POSITION: [(f64, u64, u64); 10] = [
        (-0.05, 0xbff0000000000000, 0xbff0000000000000),
        (0.0, 0x0000000000000000, 0x0000000000000000),
        (0.001, 0x3f94fda648573949, 0x3f94fda648573949),
        (0.01, 0x3fc32068a75f4684, 0x3fc32068a75f4684),
        (0.1, 0x3fe0994c870a8a67, 0x3fe0994c870a8a67),
        (0.25, 0x3fe6928b25f4be5d, 0x3fe6928b25f4be5d),
        (0.5, 0x3feb40ae75c94136, 0x3feb40ae75c94136),
        (0.75, 0x3fee062baf28da16, 0x3fee062baf28da16),
        (0.9, 0x3fef468d809ef7db, 0x3fef468d809ef7db),
        (1.0, 0x3ff0000000000000, 0x3ff0000000000000),
    ];

    const LEVELS_GAMMA: [(f64, u64, u64); 10] = [
        (0.001, 0x4023ee7b471b3a95, 0x4023ee7b471b3a95),
        (0.01, 0x401a934f0979a371, 0x401a934f0979a372),
        (0.1, 0x400a934f0979a371, 0x400a934f0979a371),
        (0.25, 0x4000000000000000, 0x4000000000000000),
        (0.3, 0x3ffbca9c6f53897b, 0x3ffbca9c6f53897b),
        (0.5, 0x3ff0000000000000, 0x3ff0000000000000),
        (0.6, 0x3fe79538dea712f5, 0x3fe79538dea712f5),
        (0.75, 0x3fda8ff971810a5e, 0x3fda8ff971810a5e),
        (0.9, 0x3fc374d65d9e608e, 0x3fc374d65d9e608e),
        (0.999, 0x3f57a6210ffb7151, 0x3f57a6210ffb7151),
    ];

    const LEVELS_MID: [(f64, u64, u64); 9] = [
        (0.1, 0x3feddb680117ab12, 0x3feddb680117ab12),
        (0.25, 0x3feae89f995ad3ad, 0x3feae89f995ad3ae),
        (0.5, 0x3fe6a09e667f3bcd, 0x3fe6a09e667f3bcd),
        (0.75, 0x3fe306fe0a31b715, 0x3fe306fe0a31b715),
        (1.0, 0x3fe0000000000000, 0x3fe0000000000000),
        (1.3, 0x3fd9fdf8bcce533d, 0x3fd9fdf8bcce533d),
        (2.0, 0x3fd0000000000000, 0x3fd0000000000000),
        (2.5, 0x3fc6a09e667f3bcd, 0x3fc6a09e667f3bcc),
        (4.0, 0x3fb0000000000000, 0x3fb0000000000000),
    ];

    /// The distance in the last digit between two finite doubles of the same sign.
    fn ulps(a: f64, b: f64) -> u64 {
        a.to_bits().abs_diff(b.to_bits())
    }

    /// `libm`'s bits are pinned (`new`), and the old JavaScript value is at most `within` last
    /// digits away.
    fn check(name: &str, inputs: &[f64], got: f64, old: u64, new: u64, within: u64) {
        assert_eq!(got.to_bits(), new, "{name}{inputs:?}: libm moved");
        assert!(
            ulps(got, f64::from_bits(old)) <= within,
            "{name}{inputs:?}: {got:e} against the old {:e}",
            f64::from_bits(old)
        );
    }

    #[test]
    fn log_track_value_is_the_old_value_or_one_digit_off() {
        for (min, max, p, old, new) in LOG_TRACK_VALUE {
            // 2: the multiplication by `min` carries a last-digit difference of `pow` up to two
            // last digits (5, 500, 0.25); the stored value is rounded to a step afterwards.
            check(
                "log_track_value",
                &[min, max, p],
                log_track_value(min, max, p),
                old,
                new,
                2,
            );
        }
    }

    #[test]
    fn log_track_position_is_the_old_value_or_one_digit_off() {
        for (min, max, v, old, new) in LOG_TRACK_POSITION {
            check(
                "log_track_position",
                &[min, max, v],
                log_track_position(min, max, v),
                old,
                new,
                1,
            );
        }
    }

    #[test]
    fn hundred_curve_is_the_old_value_or_one_digit_off() {
        for (p, old, new) in HUNDRED_CURVE_VALUE {
            check(
                "hundred_curve_value",
                &[p],
                hundred_curve_value(p),
                old,
                new,
                1,
            );
        }
        for (t, old, new) in HUNDRED_CURVE_POSITION {
            check(
                "hundred_curve_position",
                &[t],
                hundred_curve_position(t),
                old,
                new,
                1,
            );
        }
    }

    #[test]
    fn levels_curve_is_the_old_value_or_one_digit_off() {
        for (t, old, new) in LEVELS_GAMMA {
            check("levels_gamma", &[t], levels_gamma(t), old, new, 1);
        }
        for (gamma, old, new) in LEVELS_MID {
            check("levels_mid", &[gamma], levels_mid(gamma), old, new, 1);
        }
    }

    #[test]
    fn the_ends_of_a_track_are_exact() {
        assert_eq!(
            log_track_value(0.1, 100.0, 0.0).to_bits(),
            0.1_f64.to_bits()
        );
        assert_eq!(log_track_position(1.0, 1000.0, 1.0), 0.0);
        assert_eq!(hundred_curve_value(0.0), 0.0);
        assert_eq!(hundred_curve_position(0.0), 0.0);
        assert_eq!(hundred_curve_position(-0.05), -1.0);
    }
}
