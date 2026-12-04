//! A small supersampled rasteriser of stitch lines (`specs/0160-embroidery` `adrs.md` EM67):
//! each stitch a capsule of a set width, 4 x 4 samples per pixel, one dark thread on white.

/// Samples per pixel side.
const SAMPLES: usize = 4;

/// A grey picture, row by row, one byte per pixel (0 black, 255 white).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grey {
    /// Its width in pixels.
    pub width: usize,
    /// Its height in pixels.
    pub height: usize,
    /// The pixels.
    pub pixels: Vec<u8>,
}

/// Distance squared from `p` to the segment `a`–`b`.
fn distance2(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (p.0 - a.0 - t * dx, p.1 - a.1 - t * dy);
    ex * ex + ey * ey
}

/// The pixel range `lo..hi` a coordinate span covers, clamped to `0..limit`.
fn span(lo: f64, hi: f64, limit: usize) -> std::ops::Range<usize> {
    // invariant: clamped to 0..=limit before the casts.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let (from, to) = (
        lo.floor().clamp(0.0, limit as f64) as usize,
        (hi.ceil() + 1.0).clamp(0.0, limit as f64) as usize,
    );
    from..to
}

/// Draws `lines` (pixel coordinates, y down) as capsules `width` pixels wide in `ink` on white.
#[must_use]
pub fn draw(lines: &[Vec<(f64, f64)>], size: (usize, usize), width: f64, ink: u8) -> Grey {
    let (columns, rows) = size;
    let mut cover = vec![0u16; columns * rows];
    let radius = width / 2.0;
    for line in lines {
        for pair in line.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            for row in span(from.1.min(to.1) - radius, from.1.max(to.1) + radius, rows) {
                for column in span(
                    from.0.min(to.0) - radius,
                    from.0.max(to.0) + radius,
                    columns,
                ) {
                    let mut bits = cover[row * columns + column];
                    for sample in 0..SAMPLES * SAMPLES {
                        // invariant: small whole numbers, exact in f64.
                        #[allow(clippy::cast_precision_loss)]
                        let at = (
                            column as f64 + ((sample % SAMPLES) as f64 + 0.5) / SAMPLES as f64,
                            row as f64 + ((sample / SAMPLES) as f64 + 0.5) / SAMPLES as f64,
                        );
                        if distance2(at, from, to) <= radius * radius {
                            bits |= 1 << sample;
                        }
                    }
                    cover[row * columns + column] = bits;
                }
            }
        }
    }
    let pixels = cover
        .iter()
        .map(|bits| {
            let covered = u32::from(u16::try_from(bits.count_ones()).unwrap_or(0));
            let shade = 255 - (255 - u32::from(ink)) * covered / 16;
            u8::try_from(shade).unwrap_or(255)
        })
        .collect();
    Grey {
        width: columns,
        height: rows,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_horizontal_stitch_covers_its_band_only() {
        let grey = draw(&[vec![(2.0, 5.0), (8.0, 5.0)]], (10, 10), 2.0, 0x20);
        assert_eq!(grey.pixels[5 * 10 + 5], 0x20);
        assert_eq!(grey.pixels[4 * 10 + 5], 0x20);
        assert_eq!(grey.pixels[10 + 5], 255);
        assert_eq!(grey.pixels[5 * 10 + 9], 255);
    }
}
