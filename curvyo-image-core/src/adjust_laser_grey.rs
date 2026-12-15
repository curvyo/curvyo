//! The Laser grey step: a grey of three channel planes that keeps local colour differences as grey
//! differences (`specs/cb8k-image-sharpen` `adrs.md` L1, L2).
//!
//! Per pixel, in exact integers over one square window of half-width `r` with clamped edges
//! (`N = (2r + 1)²` pixels): the base grey `Y`, `A = 2(R − G)` and `B = R + G − 2B` give
//! `dY = N·Y − ΣY`, `dA = N·A − ΣA` and `dB = N·B − ΣB`; the colour term `T = pct · M / 200` with
//! `M = hi + 3·lo / 8` of `|dA|` and `|dB|`; its sign the first non-zero of `40·dY + dA + dB`,
//! `dA`, `dB`. The output is `Y` when the sign is 0 or `T ≤ |dY|`, else
//! `clamp(round((ΣY + s·T) / N))`. No seed, no float: the same bytes on every target.

use crate::adjust_plane::{GreyPlane, clamp_byte};

/// The weight of the brightness difference in the sign (L1): a brightness step of 40 levels beats
/// the largest axis difference, so clearly different greys keep their order.
const SIGN_LUMA: i64 = 40;

/// The work units of one output pixel (L2, calibrated in plan step 0).
pub(crate) const LASER_GREY_WORK: u64 = 12;

/// The Laser grey of three channel planes worked a band of rows at a time (`specs/0135`
/// criterion 13): the box sums of each column slide down one row per output row.
#[derive(Debug, Clone)]
pub(crate) struct LaserGreyRun {
    base: GreyPlane,
    out: Vec<u8>,
    /// The window's half-width in pixels.
    half: i64,
    contrast: i64,
    /// The next output row.
    row: u32,
    /// Per column the sums of `Y`, `A` and `B` over the window's rows of `row`.
    columns: Vec<[i64; 3]>,
}

impl LaserGreyRun {
    /// The run on `channels` (red, green, blue over white) with the base grey `base` (the
    /// luminance or the Channel mix grey of the same channels), half-width `r` px and Colour
    /// contrast `contrast_pct`. At 0 %, `r = 0` or on a neutral picture the output is `base`.
    pub(crate) fn new(
        channels: &[GreyPlane; 3],
        base: GreyPlane,
        r: u32,
        contrast_pct: u8,
    ) -> Self {
        let neutral = channels[0].grey == channels[1].grey && channels[1].grey == channels[2].grey;
        let identity = contrast_pct == 0 || r == 0 || neutral;
        let width = base.width as usize;
        let mut run = Self {
            out: if identity {
                base.grey.clone()
            } else {
                vec![0; base.grey.len()]
            },
            row: if identity { base.height } else { 0 },
            columns: if identity {
                Vec::new()
            } else {
                vec![[0; 3]; width]
            },
            half: i64::from(r),
            contrast: i64::from(contrast_pct.min(100)),
            base,
        };
        if !identity {
            for dy in -run.half..=run.half {
                run.add_row(channels, clamp(dy, run.base.height), 1);
            }
        }
        run
    }

    /// Works rows until about `work` units are spent (at least one row); whether every row is
    /// done.
    pub(crate) fn work(&mut self, channels: &[GreyPlane; 3], work: &mut u64) -> bool {
        let height = self.base.height;
        while self.row < height {
            self.output_row(channels, self.row as usize);
            let row = i64::from(self.row);
            self.add_row(channels, clamp(row - self.half, height), -1);
            self.add_row(channels, clamp(row + self.half + 1, height), 1);
            self.row += 1;
            *work = work.saturating_sub(LASER_GREY_WORK * u64::from(self.base.width));
            if *work == 0 {
                break;
            }
        }
        self.row >= height
    }

    /// The grey plane made.
    pub(crate) fn finish(self) -> GreyPlane {
        GreyPlane {
            width: self.base.width,
            height: self.base.height,
            grey: self.out,
        }
    }

    /// Adds `sign` times row `row` of `Y`, `A` and `B` to the column sums.
    fn add_row(&mut self, channels: &[GreyPlane; 3], row: usize, sign: i64) {
        let start = row * self.base.width as usize;
        for (x, column) in self.columns.iter_mut().enumerate() {
            let values = values_at(&self.base, channels, start + x);
            for (sum, value) in column.iter_mut().zip(values) {
                *sum += sign * value;
            }
        }
    }

    /// Writes output row `y` from the column sums, a horizontal window sliding along them.
    fn output_row(&mut self, channels: &[GreyPlane; 3], row: usize) {
        let width = self.base.width;
        let half = self.half;
        let count = (2 * half + 1) * (2 * half + 1);
        let mut sums = [0_i64; 3];
        for dx in -half..=half {
            add(&mut sums, self.columns[clamp(dx, width)], 1);
        }
        let start = row * width as usize;
        for x in 0..width {
            let i = start + x as usize;
            let values = values_at(&self.base, channels, i);
            self.out[i] = pixel(values, sums, count, self.contrast);
            let x = i64::from(x);
            add(&mut sums, self.columns[clamp(x - half, width)], -1);
            add(&mut sums, self.columns[clamp(x + half + 1, width)], 1);
        }
    }
}

/// `Y`, `A = 2(R − G)` and `B = R + G − 2B` of pixel `i`.
fn values_at(base: &GreyPlane, channels: &[GreyPlane; 3], i: usize) -> [i64; 3] {
    let [red, green, blue] = [0, 1, 2].map(|c| i64::from(channels[c].grey[i]));
    [
        i64::from(base.grey[i]),
        2 * (red - green),
        red + green - 2 * blue,
    ]
}

fn add(sums: &mut [i64; 3], column: [i64; 3], sign: i64) {
    for (sum, value) in sums.iter_mut().zip(column) {
        *sum += sign * value;
    }
}

/// The output grey of one pixel with `values` (`Y`, `A`, `B`) and the window `sums` of `count`
/// pixels (L1).
fn pixel(values: [i64; 3], sums: [i64; 3], count: i64, contrast: i64) -> u8 {
    let [grey, ..] = values;
    let [diff_y, diff_a, diff_b] = [0, 1, 2].map(|k| count * values[k] - sums[k]);
    let (high, low) = (
        diff_a.abs().max(diff_b.abs()),
        diff_a.abs().min(diff_b.abs()),
    );
    let term = contrast * (high + 3 * low / 8) / 200;
    let sign = [SIGN_LUMA * diff_y + diff_a + diff_b, diff_a, diff_b]
        .into_iter()
        .map(i64::signum)
        .find(|&s| s != 0)
        .unwrap_or(0);
    if sign == 0 || term <= diff_y.abs() {
        return clamp_byte(grey);
    }
    clamp_byte((2 * (sums[0] + sign * term) + count).div_euclid(2 * count))
}

/// `i` clamped to `0..size`.
fn clamp(i: i64, size: u32) -> usize {
    usize::try_from(i.clamp(0, i64::from(size.max(1)) - 1)).unwrap_or(0)
}

#[cfg(test)]
#[path = "adjust_laser_grey_tests.rs"]
mod tests;
