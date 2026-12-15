//! Tester acceptance cases for `specs/cb8k-image-sharpen` in `curvyo-image-core`, written from the
//! criteria (4 to 8, and 18's statistics) before the implementation was read: the step is run
//! through `run_steps`, its edge numbers are measured on flat test pictures, identity (grey
//! picture, 0 %) is byte for byte, and an independent integer reference of the formulas of
//! `adrs.md` L1 is compared byte for byte on random colour pictures.
#![allow(
    clippy::many_single_char_names,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_lossless,
    clippy::cast_possible_wrap,
    clippy::needless_range_loop,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_image_core::{
    AdjustRun, Adjusted, Analysis, GreyPlane, PixelStep, SubPx, WorkingImage, channel_mix_grey,
    decode_working, run_steps,
};

fn image(w: u32, h: u32, mut px: impl FnMut(u32, u32) -> [u8; 4]) -> WorkingImage {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&px(x, y));
        }
    }
    WorkingImage {
        width: w,
        height: h,
        pixels,
        original_size: (w, h),
        truncated: false,
        animated: false,
    }
}

struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 >> 8
    }
}

fn step(radius_px: u32, contrast_pct: u8) -> PixelStep {
    PixelStep::LaserGrey {
        radius: SubPx(radius_px * SubPx::PER_PX),
        contrast_pct,
        base: None,
    }
}

fn luma(img: &WorkingImage) -> Vec<u8> {
    GreyPlane::of_rgba(img).grey
}

/// The grey plane of a run; an `Unchanged` or `Rgba` result is read as the luminance.
fn grey(img: &WorkingImage, steps: &[PixelStep]) -> Vec<u8> {
    match run_steps(img, steps) {
        Adjusted::Grey(p) => p.grey,
        Adjusted::Unchanged => luma(img),
        Adjusted::Rgba(i) => luma(&i),
    }
}

fn fixture(name: &str) -> WorkingImage {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/adjust")
        .join(format!("{name}.png"));
    decode_working(&std::fs::read(path).unwrap()).unwrap()
}

fn mean(grey: &[u8], w: u32, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> f64 {
    let (mut sum, mut n) = (0_u64, 0_u64);
    for y in ys {
        for x in xs.clone() {
            sum += u64::from(grey[(y * w + x) as usize]);
            n += 1;
        }
    }
    sum as f64 / n as f64
}

/// 400 x 400 left half `l`, right half `r` (criterion 5).
fn halves(l: [u8; 3], r: [u8; 3]) -> WorkingImage {
    image(400, 400, |x, _| {
        let [a, b, c] = if x < 200 { l } else { r };
        [a, b, c, 255]
    })
}

// ---- criterion 4: identity ---------------------------------------------------------------------

#[test]
fn c4_a_grey_picture_comes_out_as_the_luminance_byte_for_byte() {
    let mut r = Lcg(5);
    let img = image(61, 47, |_, _| {
        let v = (r.next() % 256) as u8;
        [v, v, v, 255]
    });
    for (radius, contrast) in [(1, 60), (4, 100), (9, 100), (200, 100)] {
        assert_eq!(
            grey(&img, &[step(radius, contrast)]),
            luma(&img),
            "radius {radius} px, {contrast} %"
        );
    }
}

#[test]
fn c4_colour_contrast_zero_is_the_luminance_or_the_channel_mix_grey() {
    let mut r = Lcg(9);
    let img = image(53, 41, |x, y| {
        let blocky = ((x / 7 + y / 5) % 3) as u8 * 80;
        [
            blocky.wrapping_add((r.next() % 40) as u8),
            (r.next() % 256) as u8,
            blocky,
            255,
        ]
    });
    for radius in [1, 4, 12] {
        assert_eq!(
            grey(&img, &[step(radius, 0)]),
            luma(&img),
            "radius {radius}"
        );
    }
    let weights = [30_i16, 59, 11];
    let want: Vec<u8> = img
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| channel_mix_grey(p[0], p[1], p[2], weights))
        .collect();
    let with_base = PixelStep::LaserGrey {
        radius: SubPx(64),
        contrast_pct: 0,
        base: Some(weights),
    };
    assert_eq!(
        grey(&img, &[with_base]),
        want,
        "0 % with a Channel mix base"
    );
    // A non-trivial base also changes the result at 60 % (the weights are used, criterion 3).
    let red_filter = PixelStep::LaserGrey {
        radius: SubPx(64),
        contrast_pct: 60,
        base: Some([100, 0, 0]),
    };
    assert_ne!(grey(&img, &[red_filter]), grey(&img, &[step(4, 60)]));
}

#[test]
fn c4_alpha_is_blended_over_white_before_the_step() {
    let mut r = Lcg(2);
    let colours: Vec<[u8; 3]> = (0..16)
        .map(|_| [r.next() as u8, r.next() as u8, r.next() as u8])
        .collect();
    let transparent = |x: u32, y: u32| (x / 3 + y / 3).is_multiple_of(4);
    let with_alpha = image(40, 30, |x, y| {
        let c = colours[((x / 5 + y / 5) % 16) as usize];
        if transparent(x, y) {
            [c[0], c[1], c[2], 0]
        } else {
            [c[0], c[1], c[2], 255]
        }
    });
    let over_white = image(40, 30, |x, y| {
        let c = colours[((x / 5 + y / 5) % 16) as usize];
        if transparent(x, y) {
            [255, 255, 255, 255]
        } else {
            [c[0], c[1], c[2], 255]
        }
    });
    assert_eq!(
        grey(&with_alpha, &[step(3, 80)]),
        grey(&over_white, &[step(3, 80)])
    );
}

// ---- criteria 5 and 6: edges survive -----------------------------------------------------------

#[test]
fn c5_isoluminant_pairs_keep_an_edge_and_the_control_loses_it() {
    for (l, r) in [([255, 0, 0], [0, 76, 0]), ([220, 60, 60], [60, 107, 60])] {
        let img = halves(l, r);
        let y = luma(&img);
        let control = (
            mean(&y, 400, 196..200, 0..400),
            mean(&y, 400, 200..204, 0..400),
        );
        assert!(
            (control.0 - control.1).abs() <= 1.0,
            "control {l:?} {r:?}: {control:?}"
        );
        let g = grey(&img, &[step(4, 60)]);
        let (a, b) = (
            mean(&g, 400, 196..200, 0..400),
            mean(&g, 400, 200..204, 0..400),
        );
        println!(
            "c5 {l:?}/{r:?}: bands {a:.1} / {b:.1}, apart {:.1}",
            (a - b).abs()
        );
        assert!((a - b).abs() >= 40.0, "{l:?}/{r:?}: {a} {b}");
    }
}

/// Three strips of touching flat patches of equal luminance (criterion 6), each 400 x 100 with
/// the edge at x = 200.
type Pair = ([u8; 3], [u8; 3]);

fn patches() -> (WorkingImage, [Pair; 3]) {
    let pairs = [
        ([255, 0, 0], [0, 76, 0]),
        ([0, 0, 255], [19, 19, 0]),
        ([200, 0, 200], [0, 72, 72]),
    ];
    let img = image(400, 300, |x, y| {
        let (l, r) = pairs[(y / 100) as usize];
        let [a, b, c] = if x < 200 { l } else { r };
        [a, b, c, 255]
    });
    (img, pairs)
}

#[test]
fn c6_three_pairs_separate_at_the_edge_and_flat_areas_stay_flat() {
    let (img, pairs) = patches();
    let g = grey(&img, &[step(4, 60)]);
    let y = luma(&img);
    for (i, (l, r)) in pairs.iter().enumerate() {
        let i = i as u32;
        // Rows well inside the strip, so the strip's own top and bottom edges are far away.
        let rows = i * 100 + 20..i * 100 + 80;
        let (a, b) = (
            mean(&g, 400, 196..200, rows.clone()),
            mean(&g, 400, 200..204, rows.clone()),
        );
        println!(
            "c6 pair {i} {l:?}/{r:?}: {a:.1} / {b:.1}, apart {:.1}",
            (a - b).abs()
        );
        assert!((a - b).abs() >= 30.0, "pair {i}: {a} {b}");
        // The pair really is isoluminant.
        assert!(
            y[((i * 100 + 50) * 400 + 50) as usize]
                .abs_diff(y[((i * 100 + 50) * 400 + 350) as usize])
                <= 1
        );
        // Flat: more than Radius (4 px, Chebyshev) from any edge, the grey varies by at most 2
        // within each patch (Radius + 1 to be safe about "more than").
        for (xs, side) in [(0..200_u32, "left"), (200..400, "right")] {
            let (mut lo, mut hi) = (255_u8, 0_u8);
            for yy in rows.clone() {
                for xx in xs.clone() {
                    let dx = if xx < 200 { 199 - xx } else { xx - 200 };
                    if dx > 4 {
                        let v = g[(yy * 400 + xx) as usize];
                        lo = lo.min(v);
                        hi = hi.max(v);
                    }
                }
            }
            assert!(hi - lo <= 2, "pair {i} {side} patch varies {lo}..{hi}");
        }
    }
}

// ---- criterion 7: order ------------------------------------------------------------------------

/// Whether the lighter of two colours 40 or more levels apart stays the lighter grey.
fn order_kept(img: &WorkingImage, g: &[u8]) -> Result<(), String> {
    let y = luma(img);
    let (mut lowest, mut highest) = ([u8::MAX; 256], [0_u8; 256]);
    for (&yy, &gg) in y.iter().zip(g) {
        lowest[yy as usize] = lowest[yy as usize].min(gg);
        highest[yy as usize] = highest[yy as usize].max(gg);
    }
    let present = |v: usize| lowest[v] <= highest[v];
    for dark in (0..256).filter(|&v| present(v)) {
        for light in (dark + 40..256).filter(|&v| present(v)) {
            if lowest[light] <= highest[dark] {
                return Err(format!(
                    "luma {light} (lowest grey {}) is not lighter than luma {dark} (highest grey {})",
                    lowest[light], highest[dark]
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn c7_clearly_different_brightness_keeps_its_order_and_the_photo_barely_moves() {
    let mut pictures: Vec<(String, WorkingImage)> = vec![
        ("halves 54/54".into(), halves([255, 0, 0], [0, 76, 0])),
        ("halves 94/94".into(), halves([220, 60, 60], [60, 107, 60])),
        ("patches".into(), patches().0),
        ("red/white".into(), halves([255, 0, 0], [255, 255, 255])),
        ("red/green 54/94".into(), halves([255, 0, 0], [0, 132, 0])),
    ];
    for name in ["photo", "graphic", "pen"] {
        pictures.push((name.to_owned(), fixture(name)));
    }
    let mut failures = Vec::new();
    for (name, img) in &pictures {
        let g = grey(img, &[step(4, 60)]);
        if let Err(e) = order_kept(img, &g) {
            failures.push(format!("{name}: {e}"));
        }
        let y = luma(img);
        let moved: u64 = y
            .iter()
            .zip(&g)
            .map(|(&a, &b)| u64::from(a.abs_diff(b)))
            .sum();
        let mad = moved as f64 / y.len() as f64;
        println!("c7 {name}: mean absolute move {mad:.2}");
        if name == "photo" {
            assert!(mad <= 25.0, "photo golden moved {mad} levels on average");
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ---- criterion 8: goldens, determinism ---------------------------------------------------------

#[test]
fn c8_the_goldens_are_reproduced_and_every_run_is_identical() {
    for name in ["laser_grey_isoluminant", "laser_grey_patches"] {
        let input = fixture(&format!("{name}_input"));
        let want = luma(&fixture(name));
        let default = step(4, 60);
        let got = grey(&input, &[default]);
        assert_eq!(got, want, "{name}: the stored PNG");
        assert_eq!(grey(&input, &[default]), got, "{name}: a second run");
        // The stepped run (the preview's band by band) is the one-shot run.
        let mut run = AdjustRun::new(&input, &[default]);
        while !run.advance(1_000) {}
        let Adjusted::Grey(p) = run.finish() else {
            panic!("grey")
        };
        assert_eq!(p.grey, got, "{name}: stepped run");
    }
}

// ---- an independent reference of adrs.md L1 ----------------------------------------------------

fn reference(img: &WorkingImage, radius: i64, contrast: i64) -> Vec<u8> {
    let (w, h) = (img.width as i64, img.height as i64);
    let y = luma(img);
    let px = |x: i64, yy: i64| {
        let (x, yy) = (x.clamp(0, w - 1), yy.clamp(0, h - 1));
        let i = ((yy * w + x) * 4) as usize;
        (
            i64::from(img.pixels[i]),
            i64::from(img.pixels[i + 1]),
            i64::from(img.pixels[i + 2]),
            i64::from(y[(yy * w + x) as usize]),
        )
    };
    let n = (2 * radius + 1) * (2 * radius + 1);
    let mut out = Vec::new();
    for yy in 0..h {
        for xx in 0..w {
            let (r0, g0, b0, y0) = px(xx, yy);
            let (a0, bb0) = (2 * (r0 - g0), r0 + g0 - 2 * b0);
            let (mut sy, mut sa, mut sb) = (0, 0, 0);
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let (r, g, b, yv) = px(xx + dx, yy + dy);
                    sy += yv;
                    sa += 2 * (r - g);
                    sb += r + g - 2 * b;
                }
            }
            let (dy_, da, db) = (n * y0 - sy, n * a0 - sa, n * bb0 - sb);
            let (hi, lo) = (da.abs().max(db.abs()), da.abs().min(db.abs()));
            let m = hi + 3 * lo / 8;
            let t = contrast * m / 200;
            let sign = |v: i64| v.signum();
            let s = [sign(40 * dy_ + da + db), sign(da), sign(db)]
                .into_iter()
                .find(|&v| v != 0)
                .unwrap_or(0);
            out.push(if s == 0 || t <= dy_.abs() {
                y0 as u8
            } else {
                ((2 * (sy + s * t) + n).div_euclid(2 * n)).clamp(0, 255) as u8
            });
        }
    }
    out
}

#[test]
fn the_step_equals_an_independent_integer_reference_of_the_adr() {
    let mut r = Lcg(77);
    let blocks = image(48, 36, |x, y| {
        let mut s = Lcg((x / 6 + 8 * (y / 6)) + 1);
        let c = [s.next() as u8, s.next() as u8, s.next() as u8];
        let n = (r.next() % 5) as u8;
        [c[0].saturating_sub(n), c[1], c[2].saturating_add(n), 255]
    });
    let edge = halves([255, 0, 0], [0, 76, 0]);
    let small = image(30, 30, |x, _| {
        if x < 15 {
            [255, 0, 0, 255]
        } else {
            [0, 76, 0, 255]
        }
    });
    for (name, img, radius, contrast) in [
        ("blocks r4 60", &blocks, 4, 60),
        ("blocks r1 100", &blocks, 1, 100),
        ("blocks r7 30", &blocks, 7, 30),
        ("small r4 60", &small, 4, 60),
        (
            "small r40 90 (window larger than the picture)",
            &small,
            40,
            90,
        ),
    ] {
        assert_eq!(
            grey(img, &[step(radius as u32, contrast as u8)]),
            reference(img, radius, contrast),
            "{name}"
        );
    }
    let _ = edge;
}

// ---- edge pictures -----------------------------------------------------------------------------

#[test]
fn degenerate_pictures_do_not_panic_and_stay_deterministic() {
    let one = image(1, 1, |_, _| [255, 0, 0, 255]);
    assert_eq!(grey(&one, &[step(4, 100)]), luma(&one));
    let column = image(1, 9, |_, y| [(y * 28) as u8, 0, 255 - (y * 28) as u8, 255]);
    assert_eq!(
        grey(&column, &[step(4, 100)]),
        grey(&column, &[step(4, 100)])
    );
    let row = image(9, 1, |x, _| [(x * 28) as u8, 255 - (x * 28) as u8, 0, 255]);
    assert_eq!(
        grey(&row, &[step(0, 100)]),
        luma(&row),
        "radius 0 is the identity"
    );
    let white = image(8, 8, |_, _| [255, 255, 255, 255]);
    assert_eq!(grey(&white, &[step(2, 100)]), vec![255; 64]);
    let clear = image(8, 8, |_, _| [10, 200, 30, 0]);
    assert_eq!(
        grey(&clear, &[step(2, 100)]),
        vec![255; 64],
        "transparent is white"
    );
    let _ = Analysis::of(&white);
}

// ---- the colour statistics (criteria 9, 18) ----------------------------------------------------

#[test]
fn the_analysis_chroma_histogram_counts_max_minus_min_over_white() {
    let img = image(10, 10, |x, _| match x {
        0..=4 => [128, 128, 128, 255],
        5..=7 => [255, 0, 0, 255],
        _ => [200, 190, 190, 0],
    });
    let a = Analysis::of(&img);
    let total: u32 = a.chroma.bins.iter().sum();
    assert_eq!(total, 100);
    assert_eq!(
        a.chroma.bins[0], 70,
        "grey and transparent (white) pixels have no chroma"
    );
    assert_eq!(a.chroma.bins[255], 30, "pure red");
    let grey_only = Analysis::of(&image(4, 4, |x, _| {
        [x as u8 * 60; 3]
            .map(|v| v)
            .into_iter()
            .chain([255])
            .collect::<Vec<_>>()
            .try_into()
            .unwrap()
    }));
    assert_eq!(grey_only.chroma.bins[0], 16);
}
