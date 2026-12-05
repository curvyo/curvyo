//! The simulated conditions of the decoder test (spec criterion 53, ADR 0108 amendment A4): rotation
//! and tilt act on the outlines, the others on the picture, in one fixed order. Every one is a pure,
//! deterministic function of its value; the noise has a fixed seed. Integer arithmetic throughout
//! the picture steps, so a picture is the same bytes native and in wasm.

use serde::{Deserialize, Serialize};

use super::noise::Pcg32;
use super::raster::Rendered;

/// The seed of the noise (criterion 53).
pub const NOISE_SEED: u64 = 1;

/// The pixels per module of the raster before any downsampling.
pub const PIXELS_PER_MODULE: u32 = 10;

/// The seven conditions, in the order they are applied; 0 is off for every one (downsampling too:
/// 0, or 10 and more, keeps the full raster).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    /// Rotation of the symbol in degrees, -180 to 180.
    pub rotation: i32,
    /// Perspective tilt about the horizontal axis in degrees, 0 to 60.
    pub tilt: i32,
    /// Module growth in percent of half a module, -40 to 40 (negative erodes).
    pub growth: i32,
    /// Blur radius in pixels, 0 to 10.
    pub blur: i32,
    /// Contrast loss in percent, 0 to 90.
    pub contrast_loss: i32,
    /// Pixels per module after downsampling, 1 to 9; 0 keeps the 10 of the raster.
    pub downsample: i32,
    /// Noise amplitude in grey levels, 0 to 64.
    pub noise: i32,
}

impl Conditions {
    /// The conditions with every value inside its limit.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            rotation: self.rotation.clamp(-180, 180),
            tilt: self.tilt.clamp(0, 60),
            growth: self.growth.clamp(-40, 40),
            blur: self.blur.clamp(0, 10),
            contrast_loss: self.contrast_loss.clamp(0, 90),
            downsample: if (1..PIXELS_PER_MODULE.cast_signed()).contains(&self.downsample) {
                self.downsample
            } else {
                0
            },
            noise: self.noise.clamp(0, 64),
        }
    }

    /// How many conditions are on.
    #[must_use]
    pub fn count(self) -> usize {
        let c = self.clamped();
        [
            c.rotation,
            c.tilt,
            c.growth,
            c.blur,
            c.contrast_loss,
            c.downsample,
            c.noise,
        ]
        .into_iter()
        .filter(|&v| v != 0)
        .count()
    }

    /// The pixels per module the decoder sees.
    #[must_use]
    pub fn pixels_per_module(self) -> u32 {
        match self.clamped().downsample {
            0 => PIXELS_PER_MODULE,
            k => k.unsigned_abs(),
        }
    }

    /// The most of every condition, the budget case of ADR 0108 A8.
    #[must_use]
    pub const fn maximum() -> Self {
        Self {
            rotation: 180,
            tilt: 60,
            growth: 40,
            blur: 10,
            contrast_loss: 90,
            downsample: 1,
            noise: 64,
        }
    }
}

/// Applies the picture conditions of `c` (growth, blur, contrast loss, downsampling, noise) in that
/// order.
pub(crate) fn apply(image: &mut Rendered, c: Conditions) {
    let c = c.clamped();
    if c.growth != 0 {
        grow(image, c.growth);
    }
    if c.blur > 0 {
        blur(image, c.blur.unsigned_abs() as usize);
    }
    if c.contrast_loss > 0 {
        let keep = 100 - c.contrast_loss;
        for g in &mut image.grey {
            // `g' = 128 + (g - 128) * (100 - loss) / 100`, integer, rounded toward zero.
            let v = 128 + (i32::from(*g) - 128) * keep / 100;
            *g = u8::try_from(v.clamp(0, 255)).unwrap_or(0);
        }
    }
    if c.downsample > 0 {
        downsample(image, c.downsample.unsigned_abs() as usize);
    }
    if c.noise > 0 {
        let mut rng = Pcg32::new(NOISE_SEED);
        let span = c.noise.unsigned_abs() * 2 + 1;
        for g in &mut image.grey {
            let draw = rng.next_u32() % span;
            let offset = i32::try_from(draw).unwrap_or(0) - c.noise;
            *g = u8::try_from((i32::from(*g) + offset).clamp(0, 255)).unwrap_or(0);
        }
    }
}

/// Module growth: the ink mask dilated (positive) or eroded (negative) by a disc of whole pixels, its
/// radius `|growth|` percent of half a module (5 pixels), rounded half up; a pixel the ink spreads to
/// takes the grey of the nearest ink pixel in scan order, a pixel it leaves shows what is under it.
fn grow(image: &mut Rendered, growth: i32) {
    let radius = (growth.unsigned_abs() as usize * 5 + 50) / 100;
    if radius == 0 {
        return;
    }
    let r = i32::try_from(radius).unwrap_or(0);
    let offsets: Vec<(i32, i32)> = (-r..=r)
        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| dx * dx + dy * dy <= r * r)
        .collect();
    let (w, h) = (image.w, image.h);
    let dilate = growth > 0;
    let mut grey = image.grey.clone();
    let mut mask = image.mask.clone();
    for y in 0..h {
        for x in 0..w {
            let at = y * w + x;
            let own = image.mask[at];
            if own == dilate {
                continue;
            }
            // Dilation: an outside pixel turns to ink when any ink pixel lies in the disc. Erosion:
            // an ink pixel turns back when any non-ink pixel lies in the disc.
            let mut found = None;
            for &(dx, dy) in &offsets {
                let (nx, ny) = (x.cast_signed() + dx as isize, y.cast_signed() + dy as isize);
                if nx < 0 || ny < 0 || nx >= w.cast_signed() || ny >= h.cast_signed() {
                    continue;
                }
                let n = ny.cast_unsigned() * w + nx.cast_unsigned();
                if image.mask[n] == dilate {
                    found = Some(n);
                    break;
                }
            }
            if let Some(n) = found {
                if dilate {
                    grey[at] = image.grey[n];
                    mask[at] = true;
                } else {
                    grey[at] = image.under[at];
                    mask[at] = false;
                }
            }
        }
    }
    image.grey = grey;
    image.mask = mask;
}

/// Blur: three passes of a box of radius `r` along rows and then columns, each sum integer and
/// rounded half up, the edge pixels repeated.
fn blur(image: &mut Rendered, r: usize) {
    let (w, h) = (image.w, image.h);
    let mut line = vec![0u8; w.max(h)];
    for _ in 0..3 {
        for y in 0..h {
            box_line(&mut image.grey[y * w..(y + 1) * w], r, &mut line[..w]);
        }
        let mut column = vec![0u8; h];
        for x in 0..w {
            for (y, slot) in column.iter_mut().enumerate() {
                *slot = image.grey[y * w + x];
            }
            box_line(&mut column, r, &mut line[..h]);
            for (y, value) in column.iter().enumerate() {
                image.grey[y * w + x] = *value;
            }
        }
    }
}

/// One box blur of `values` in place; `scratch` is as long as `values`.
fn box_line(values: &mut [u8], r: usize, scratch: &mut [u8]) {
    let n = values.len();
    let size = 2 * r + 1;
    let at = |i: isize| usize::try_from(i.clamp(0, n.cast_signed() - 1)).unwrap_or(0);
    let mut sum: usize = (-r.cast_signed()..=r.cast_signed())
        .map(|i| usize::from(values[at(i)]))
        .sum();
    for (i, slot) in scratch.iter_mut().enumerate() {
        *slot = u8::try_from((sum + size / 2) / size).unwrap_or(255);
        let out = at(i.cast_signed() - r.cast_signed());
        let inn = at(i.cast_signed() + r.cast_signed() + 1);
        sum = sum + usize::from(values[inn]) - usize::from(values[out]);
    }
    values.copy_from_slice(scratch);
}

/// Downsampling to `k` pixels per module: every output pixel is the integer average (rounded half up)
/// of the source pixels of its box, the box edges at `x * 10 / k` and `ceil((x + 1) * 10 / k)`.
fn downsample(image: &mut Rendered, k: usize) {
    let per = PIXELS_PER_MODULE as usize;
    let (w, h) = (image.w, image.h);
    let (ow, oh) = ((w * k).div_ceil(per), (h * k).div_ceil(per));
    let mut out = vec![0u8; ow * oh];
    for oy in 0..oh {
        let (y0, y1) = (oy * per / k, ((oy + 1) * per).div_ceil(k).min(h));
        for ox in 0..ow {
            let (x0, x1) = (ox * per / k, ((ox + 1) * per).div_ceil(k).min(w));
            let mut sum = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += usize::from(image.grey[y * w + x]);
                }
            }
            let n = ((y1 - y0) * (x1 - x0)).max(1);
            out[oy * ow + ox] = u8::try_from((sum + n / 2) / n).unwrap_or(255);
        }
    }
    image.w = ow;
    image.h = oh;
    image.grey = out;
    image.mask = Vec::new();
    image.under = Vec::new();
}
