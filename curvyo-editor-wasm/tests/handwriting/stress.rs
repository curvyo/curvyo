//! A distorted hand for the tester's stress runs (`specs/0158-pen-display` slice 6, tester
//! round): the same single-line faces as the fixtures, but with what a hand does and the fonts
//! do not: per-letter baseline jitter, slant, size variation, uneven spacing, a rising line,
//! stroke wobble, any written height, any line spacing. Deterministic from a seed.

use curvyo_document_core::Point;
use curvyo_text_core::{FaceStore, LayoutOptions, Mm, layout};
use kurbo::PathEl;

/// One distortion; every field zero or neutral means "as the font draws it, plus the fixtures'
/// small endpoint jitter".
#[derive(Debug, Clone)]
pub struct Distort {
    /// Per-letter baseline jitter, uniform +-this share of H.
    pub jitter: f64,
    /// Slant of a whole line, uniform +-this many degrees, drawn once per line.
    pub slant_line: f64,
    /// Extra slant per letter, uniform +-this many degrees.
    pub slant_letter: f64,
    /// Per-letter size, uniform +-this share.
    pub size: f64,
    /// Advance multiplier per letter, uniform in this range (1.0, 1.0 is the font's spacing).
    pub spacing: (f64, f64),
    /// The line rises or falls by uniform 0.5 to 1 times this many degrees, random sign.
    pub rise: f64,
    /// Stroke wobble amplitude as a share of H (about one letter wavelength).
    pub wobble: f64,
    /// Written capital height, mm.
    pub h_mm: f64,
    /// Baseline distance of lines in H (the layout's own gap is replaced).
    pub line_gap: f64,
}

impl Distort {
    /// The font as drawn.
    pub const fn none() -> Self {
        Self {
            jitter: 0.0,
            slant_line: 0.0,
            slant_letter: 0.0,
            size: 0.0,
            spacing: (1.0, 1.0),
            rise: 0.0,
            wobble: 0.0,
            h_mm: 6.0,
            line_gap: 1.8,
        }
    }
}

/// `SplitMix64`.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        #[allow(clippy::cast_precision_loss)]
        let unit = (z >> 11) as f64 / (1u64 << 53) as f64;
        unit
    }
    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
    pub fn sym(&mut self, a: f64) -> f64 {
        self.between(-a, a)
    }
}

/// The written strokes of `text` (samples `[x, y, t ms]`, the first baseline at y = 20 + 0),
/// distorted. The first baseline's left end is at x = 0 before the distortion.
pub fn write(bytes: &[u8], text: &str, d: &Distort, seed: u64) -> Vec<Vec<[f64; 3]>> {
    let mut store = FaceStore::new();
    let key = store.add(bytes.to_vec(), 0).unwrap();
    let face = store.get(&key).unwrap().clone();
    let h = d.h_mm;
    let laid = layout(&face, text, Mm(h), &LayoutOptions::default()).unwrap();
    let mut rng = Rng(seed);
    let step = h / 12.0;
    let mut out: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut t = 0.0_f64;
    for (li, line) in laid.lines.iter().enumerate() {
        let slant_line = rng.sym(d.slant_line);
        let rise = if d.rise > 0.0 {
            let sign = if rng.next() < 0.5 { -1.0 } else { 1.0 };
            sign * rng.between(0.5, 1.0) * d.rise
        } else {
            0.0
        };
        let rise_tan = libm::tan(rise * (core::f64::consts::PI / 180.0));
        #[allow(clippy::cast_precision_loss)]
        let base_y = 20.0 + li as f64 * d.line_gap * h;
        let x0 = line.start.0;
        let (mut last_x, mut new_x) = (line.start.0, line.start.0);
        for glyph in &line.glyphs {
            new_x += (glyph.origin.x - last_x) * rng.between(d.spacing.0, d.spacing.1);
            last_x = glyph.origin.x;
            let outline = face.outline(glyph.glyph);
            let runs = runs_of(&outline.path, laid.mm_per_em, step);
            if runs.is_empty() {
                t += 400.0;
                continue;
            }
            let dy = rng.sym(d.jitter) * h;
            let scale = 1.0 + rng.sym(d.size);
            let slant =
                libm::tan((slant_line + rng.sym(d.slant_letter)) * (core::f64::consts::PI / 180.0));
            for run in runs {
                let jx = rng.sym(0.02) * h;
                let jy = rng.sym(0.02) * h;
                let (p1, p2, k) = (
                    rng.between(0.0, std::f64::consts::TAU),
                    rng.between(0.0, std::f64::consts::TAU),
                    rng.between(0.9, 1.6) * std::f64::consts::TAU / h,
                );
                let mut travelled = 0.0;
                let mut prev = run[0];
                let stroke: Vec<[f64; 3]> = run
                    .iter()
                    .map(|&(x, y)| {
                        t += 10.0;
                        travelled += libm::hypot(x - prev.0, y - prev.1);
                        prev = (x, y);
                        let (sx, sy) = (x * scale, y * scale);
                        let mut gx = new_x + sx - slant * sy + jx;
                        let mut gy = base_y + dy + sy + jy;
                        if d.wobble > 0.0 {
                            gx += d.wobble * h * libm::sin(k * travelled + p1);
                            gy += d.wobble * h * libm::sin(k * 1.3 * travelled + p2);
                        }
                        gy += (gx - x0) * rise_tan;
                        [
                            (gx * 100.0).round() / 100.0,
                            (gy * 100.0).round() / 100.0,
                            t.round(),
                        ]
                    })
                    .collect();
                out.push(stroke);
                t += 150.0;
            }
        }
    }
    out
}

/// The strokes as centre-line points.
pub fn points(strokes: &[Vec<[f64; 3]>]) -> Vec<Vec<Point>> {
    strokes
        .iter()
        .map(|s| s.iter().map(|&[x, y, _]| Point::new(x, y)).collect())
        .collect()
}

fn runs_of(path: &kurbo::BezPath, mm_per_em: f64, step: f64) -> Vec<Vec<(f64, f64)>> {
    let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut flat: Vec<(f64, f64)> = Vec::new();
    kurbo::flatten(path.iter(), 0.0005, |el| match el {
        PathEl::MoveTo(p) => {
            if !flat.is_empty() {
                runs.push(std::mem::take(&mut flat));
            }
            flat.push((p.x * mm_per_em, p.y * mm_per_em));
        }
        PathEl::LineTo(p) => flat.push((p.x * mm_per_em, p.y * mm_per_em)),
        PathEl::ClosePath => {
            if let Some(&first) = flat.first() {
                flat.push(first);
            }
        }
        _ => {}
    });
    if !flat.is_empty() {
        runs.push(flat);
    }
    runs.into_iter().map(|r| resample(&r, step)).collect()
}

fn resample(run: &[(f64, f64)], step: f64) -> Vec<(f64, f64)> {
    let mut out = vec![run[0]];
    let mut carried = 0.0;
    for w in run.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = libm::hypot(b.0 - a.0, b.1 - a.1);
        let mut at = step - carried;
        while at < len {
            let k = at / len;
            out.push((a.0 + k * (b.0 - a.0), a.1 + k * (b.1 - a.1)));
            at += step;
        }
        carried = len - (at - step);
    }
    if let Some(&end) = run.last() {
        out.push(end);
    }
    out
}
