//! The reference CMYK output profile of ADR p9z7 decision 6, built in code: the plain formula plus
//! a dot-gain curve, paper white 0.95 and a solid black of 0.08 so the gamut lies inside the sRGB
//! cube, `A2B1` and `B2A1` as `lut16` with Lab in the legacy 16-bit encoding under a v2.1 header
//! (real press profiles are v2). Shared by the ui-core tests and the editor-wasm budget test.

#![allow(
    dead_code,
    clippy::many_single_char_names,
    clippy::field_reassign_with_default,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use moxcms::{
    ColorDateTime, ColorProfile, DataColorSpace, LutDataType, LutStore, LutType, LutWarehouse,
    Matrix3d, ProfileClass, ProfileText, RenderingIntent, Xyzd,
};

/// Grid points of the `A2B1` table (4D).
pub const A2B_GRID: usize = 17;
/// Grid points of the `B2A1` table (3D).
pub const B2A_GRID: usize = 65;
const LEGACY: f64 = 65280.0;
const WHITE: [f64; 3] = [0.9642, 1.0, 0.8249];

fn lin(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}
fn enc(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * libm::pow(c, 1.0 / 2.4) - 0.055
    }
}
fn srgb_to_lab(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(lin);
    let x = 0.436_074_7 * r + 0.385_064_9 * g + 0.143_080_4 * b;
    let y = 0.222_504_5 * r + 0.716_878_6 * g + 0.060_616_9 * b;
    let z = 0.013_932_2 * r + 0.097_104_5 * g + 0.714_173_3 * b;
    let f = |t: f64| {
        if t > 216.0 / 24389.0 {
            libm::cbrt(t)
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let (fx, fy, fz) = (f(x / WHITE[0]), f(y / WHITE[1]), f(z / WHITE[2]));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}
fn lab_to_srgb(lab: [f64; 3]) -> [f64; 3] {
    let fy = (lab[0] + 16.0) / 116.0;
    let (fx, fz) = (fy + lab[1] / 500.0, fy - lab[2] / 200.0);
    let inv = |t: f64| {
        if t * t * t > 216.0 / 24389.0 {
            t * t * t
        } else {
            (116.0 * t - 16.0) / (24389.0 / 27.0)
        }
    };
    let (x, y, z) = (inv(fx) * WHITE[0], inv(fy) * WHITE[1], inv(fz) * WHITE[2]);
    [
        enc(3.133_856_1 * x - 1.616_866_7 * y - 0.490_614_6 * z),
        enc(-0.978_768_4 * x + 1.916_141_5 * y + 0.033_454 * z),
        enc(0.071_945_3 * x - 0.228_991_4 * y + 1.405_242_7 * z),
    ]
}
fn gain(x: f64) -> f64 {
    x + 0.12 * libm::sin(std::f64::consts::PI * x)
}
fn ungain(e: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = f64::midpoint(lo, hi);
        if gain(mid) < e { lo = mid } else { hi = mid }
    }
    f64::midpoint(lo, hi)
}
/// The model's colour of C, M, Y, K in `[0, 1]`.
pub fn model_rgb(cmyk: [f64; 4]) -> [f64; 3] {
    let [c, m, y, k] = cmyk.map(gain);
    [
        (1.0 - c) * (1.0 - k),
        (1.0 - m) * (1.0 - k),
        (1.0 - y) * (1.0 - k),
    ]
    .map(|v| 0.08 + 0.87 * v)
}
fn model_cmyk(rgb: [f64; 3]) -> [f64; 4] {
    let rgb = rgb.map(|v| ((v - 0.08) / 0.87).clamp(0.0, 1.0));
    let k = 1.0 - rgb[0].max(rgb[1]).max(rgb[2]);
    let d = (1.0 - k).max(1e-9);
    let ink = |v: f64| ungain((1.0 - v / d).clamp(0.0, 1.0));
    [ink(rgb[0]), ink(rgb[1]), ink(rgb[2]), ungain(k)]
}
fn lab16(l: [f64; 3]) -> [u16; 3] {
    [
        ((l[0] / 100.0) * LEGACY).clamp(0.0, 65535.0) as u16,
        (((l[1] + 128.0) / 255.0) * LEGACY).clamp(0.0, 65535.0) as u16,
        (((l[2] + 128.0) / 255.0) * LEGACY).clamp(0.0, 65535.0) as u16,
    ]
}
fn unlab16(v: [f64; 3]) -> [f64; 3] {
    [
        v[0] / LEGACY * 100.0,
        v[1] / LEGACY * 255.0 - 128.0,
        v[2] / LEGACY * 255.0 - 128.0,
    ]
}
fn identity(channels: usize) -> LutStore {
    LutStore::Store16((0..channels).flat_map(|_| [0u16, 65535]).collect())
}

/// The profile's bytes with a 4D `A2B1` of `a` grid points and a 3D `B2A1` of `b`.
pub fn build(a: usize, b: usize) -> Vec<u8> {
    let at = |i: usize, n: usize| i as f64 / (n - 1) as f64;
    let mut a2b = Vec::with_capacity(a * a * a * a * 3);
    for c in 0..a {
        for m in 0..a {
            for y in 0..a {
                for k in 0..a {
                    let cmyk = [at(c, a), at(m, a), at(y, a), at(k, a)];
                    a2b.extend(lab16(srgb_to_lab(model_rgb(cmyk))));
                }
            }
        }
    }
    let mut b2a = Vec::with_capacity(b * b * b * 4);
    for l in 0..b {
        for aa in 0..b {
            for bb in 0..b {
                let lab = unlab16([at(l, b) * 65535.0, at(aa, b) * 65535.0, at(bb, b) * 65535.0]);
                let cmyk = model_cmyk(lab_to_srgb(lab));
                b2a.extend(cmyk.map(|v| (v * 65535.0).round() as u16));
            }
        }
    }
    let lut = |grid: usize, inc: u8, outc: u8, clut: Vec<u16>| {
        LutWarehouse::Lut(LutDataType {
            num_input_channels: inc,
            num_output_channels: outc,
            num_clut_grid_points: grid as u8,
            matrix: Matrix3d::IDENTITY,
            num_input_table_entries: 2,
            num_output_table_entries: 2,
            input_table: identity(inc as usize),
            clut_table: LutStore::Store16(clut),
            output_table: identity(outc as usize),
            lut_type: LutType::Lut16,
        })
    };
    let mut profile = ColorProfile::default();
    // A fixed date, so the same code makes the same bytes.
    profile.creation_date_time = ColorDateTime {
        year: 2026,
        month: 12,
        day_of_the_month: 9,
        hours: 0,
        minutes: 0,
        seconds: 0,
    };
    profile.color_space = DataColorSpace::Cmyk;
    profile.pcs = DataColorSpace::Lab;
    profile.profile_class = ProfileClass::OutputDevice;
    profile.rendering_intent = RenderingIntent::RelativeColorimetric;
    profile.white_point = Xyzd::new(0.9642, 1.0, 0.8249);
    profile.description = Some(ProfileText::PlainString("Curvyo reference CMYK".to_owned()));
    profile.lut_a_to_b_colorimetric = Some(lut(a, 4, 3, a2b));
    profile.lut_b_to_a_colorimetric = Some(lut(b, 3, 4, b2a));
    let mut bytes = profile.encode().unwrap();
    // Header v2.1 (real press profiles are v2: moxcms reads their lut16 Lab at the legacy scale) and
    // a zero profile ID (bytes 84 to 99), so the same code makes the same bytes.
    bytes[8] = 2;
    bytes[9] = 0x10;
    bytes[84..100].fill(0);
    // The writer stamps the time of writing; a fixed one (2026-12-09 00:00:00) keeps the bytes stable.
    for (i, v) in [2026u16, 12, 9, 0, 0, 0].into_iter().enumerate() {
        bytes[24 + 2 * i..26 + 2 * i].copy_from_slice(&v.to_be_bytes());
    }
    bytes
}

/// The reference profile of the fixture.
pub fn reference() -> Vec<u8> {
    build(A2B_GRID, B2A_GRID)
}
