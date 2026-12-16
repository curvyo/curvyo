//! Tester acceptance cases for `specs/cb8k-image-sharpen` in `curvyo-laser-core`, written from the
//! criteria before the implementation was read: the field ranges (2), Channel mix folding (3),
//! the edge in the Jarvis dot map with its control (5), the kind detection on the goldens and on
//! histograms at the rule's boundaries (18), Laser (auto) equals the preset of its kind (19), the
//! coloured check and the six recipes (9, 10), and grey pictures unchanged (9, 11).
#![allow(
    clippy::many_single_char_names,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_lossless,
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    missing_docs
)]

mod job_fixtures;

use curvyo_image_core::{Adjusted, Analysis, GreyPlane, Histogram, WorkingImage, decode_working};
use curvyo_laser_core::adjust::{
    AdjustRegisters, ManualStep, PictureKind, Preset, StepKind, StoredStep, adjust_picture,
    is_coloured, picture_kind,
};
use curvyo_laser_core::job::LeafGeometry;
use curvyo_laser_core::settings::{Dither, ImageSettings, Interval, OperationOptions};
use job_fixtures::{picture, plain};

fn golden(name: &str) -> WorkingImage {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-image-core/tests/fixtures/adjust")
        .join(format!("{name}.png"));
    decode_working(&std::fs::read(path).unwrap()).unwrap()
}

fn image(w: u32, h: u32, mut px: impl FnMut(u32, u32) -> [u8; 4]) -> WorkingImage {
    let mut pixels = Vec::new();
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

fn halves(l: [u8; 3], r: [u8; 3]) -> LeafGeometry {
    picture(
        0.0,
        0.0,
        40.0,
        40.0,
        image(400, 400, |x, _| {
            let [a, b, c] = if x < 200 { l } else { r };
            [a, b, c, 255]
        }),
    )
}

fn pixels_of(leaf: &LeafGeometry) -> (&WorkingImage, &[curvyo_document_core::Point; 4]) {
    match leaf {
        LeafGeometry::Image {
            pixels: Some(p),
            frame,
            ..
        } => (p, frame),
        _ => unreachable!(),
    }
}

fn tenth() -> Interval {
    Interval::from_hundredths(10).unwrap()
}

fn options(image: ImageSettings) -> OperationOptions {
    OperationOptions { image, ..plain() }
}

fn dots(leaf: &LeafGeometry, o: &OperationOptions, adjusted: &Adjusted) -> String {
    curvyo_laser_core::job::raster_dot_map_adjusted(
        &job_fixtures::with_dither(leaf.clone(), job_fixtures::dither_of(&o.image)),
        o,
        tenth(),
        adjusted,
    )
}

fn stored(steps: &[ManualStep]) -> Vec<StoredStep> {
    steps
        .iter()
        .map(|&s| StoredStep {
            enabled: true,
            step: Some(s),
        })
        .collect()
}

/// Mean grey and dot density (per mille) of the columns `xs` over all rows.
fn band(grey: &[u8], map: &str, xs: std::ops::Range<usize>) -> (f64, u32) {
    let rows: Vec<&[u8]> = map.lines().map(str::as_bytes).collect();
    assert_eq!(rows.len(), 400, "the dot map has one row per dot");
    let (mut g, mut d, mut n) = (0_u64, 0_u32, 0_u32);
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), 400);
        for x in xs.clone() {
            g += u64::from(grey[y * 400 + x]);
            d += u32::from(row[x] == b'#');
            n += 1;
        }
    }
    (g as f64 / f64::from(n), 1000 * d / n)
}

// ---- criterion 2: the fields -------------------------------------------------------------------

#[test]
fn c2_the_fields_and_their_ranges() {
    let fields = StepKind::LaserGrey.fields();
    let keys: Vec<_> = fields
        .iter()
        .map(|f| (f.key, f.unit, f.min, f.max))
        .collect();
    assert_eq!(
        keys,
        [
            ("radius_um", "mm", 50, 20_000),
            ("contrast_pct", "%", 0, 100)
        ],
        "Radius 0.05 to 20.00 mm, Colour contrast 0 to 100 %, no other fields"
    );
    let (radius, contrast) = (fields[0], fields[1]);
    assert_eq!(radius.typed(0.05), Ok(50));
    assert_eq!(radius.typed(20.0), Ok(20_000));
    assert_eq!(radius.typed(0.4), Ok(400));
    for bad in [0.04, 20.01, -1.0, f64::NAN] {
        let message = radius.typed(bad).unwrap_err();
        assert!(
            message.contains("0.05") && message.contains("20.00"),
            "{message}"
        );
    }
    assert_eq!(contrast.typed(0.0), Ok(0));
    assert_eq!(contrast.typed(100.0), Ok(100));
    for bad in [-1.0, 101.0] {
        let message = contrast.typed(bad).unwrap_err();
        assert!(
            message.contains('0') && message.contains("100"),
            "{message}"
        );
    }
    // Defaults: Radius 4 x Interval, Colour contrast 60 %.
    for interval in [50_u32, 100, 200, 500] {
        assert_eq!(
            StepKind::LaserGrey.default_step(interval),
            ManualStep::LaserGrey {
                radius_um: 4 * interval,
                contrast_pct: 60
            }
        );
    }
}

// ---- criterion 3: Channel mix and Laser grey ---------------------------------------------------

#[test]
fn c3_channel_mix_and_laser_grey_work_together_and_nothing_is_switched_off() {
    let leaf = halves([255, 0, 0], [0, 76, 0]);
    let (img, frame) = pixels_of(&leaf);
    let mix = ManualStep::ChannelMix {
        weights: [100, 0, 0],
    };
    let laser = StepKind::LaserGrey.default_step(100);
    let run = |steps: &[ManualStep]| {
        let registers = AdjustRegisters {
            steps: stored(steps),
            ..AdjustRegisters::default()
        };
        adjust_picture(img, frame, &registers, 100)
    };
    let (ran, adjusted) = run(&[mix, laser]);
    assert!(
        ran.contains(&mix)
            || ran
                .iter()
                .any(|s| matches!(s, ManualStep::LaserGrey { .. }))
    );
    let Adjusted::Grey(both) = adjusted else {
        panic!("grey")
    };
    let Adjusted::Grey(alone) = run(&[laser]).1 else {
        panic!("grey")
    };
    // A red filter makes red white and green black, so the pair is far apart far from the edge
    // as well; with Laser grey alone the flat areas are the luminance (54 both).
    let far = |g: &[u8], x: usize| g[200 * 400 + x];
    assert!(
        far(&both.grey, 20).abs_diff(far(&both.grey, 380)) > 100,
        "weights used"
    );
    assert_eq!(far(&alone.grey, 20), far(&alone.grey, 380));
    // Laser grey at 0 % with the mix folded in equals the mix alone.
    let zero = ManualStep::LaserGrey {
        radius_um: 400,
        contrast_pct: 0,
    };
    let Adjusted::Grey(folded) = run(&[mix, zero]).1 else {
        panic!("grey")
    };
    let Adjusted::Grey(mix_only) = run(&[mix]).1 else {
        panic!("grey")
    };
    assert_eq!(folded.grey, mix_only.grey);
}

// ---- criterion 5: the edge in the Jarvis dots --------------------------------------------------

#[test]
fn c5_the_edge_survives_jarvis_with_the_step_and_with_photo_50_and_is_lost_in_the_control() {
    let o = options(ImageSettings {
        dither: Dither::Jarvis,
        ..ImageSettings::DEFAULT
    });
    let bare = AdjustRegisters {
        steps: stored(&[StepKind::LaserGrey.default_step(100)]),
        ..AdjustRegisters::default()
    };
    let photo = AdjustRegisters {
        preset: Preset::Photo,
        strength: 50,
        ..AdjustRegisters::default()
    };
    for (l, r) in [([255, 0, 0], [0, 76, 0]), ([220, 60, 60], [60, 107, 60])] {
        let leaf = halves(l, r);
        let (img, frame) = pixels_of(&leaf);
        let luma = GreyPlane::of_rgba(img).grey;
        let (_, control) = adjust_picture(img, frame, &AdjustRegisters::default(), 100);
        let map = dots(&leaf, &o, &control);
        let (cl, cr) = (band(&luma, &map, 196..200), band(&luma, &map, 200..204));
        println!(
            "c5 control {l:?}/{r:?}: greys {:.1}/{:.1}, per mille {}/{}",
            cl.0, cr.0, cl.1, cr.1
        );
        assert!((cl.0 - cr.0).abs() <= 1.0, "control greys");
        assert!(
            cl.1.abs_diff(cr.1) <= 20,
            "control dot densities within 2 points"
        );
        for (name, registers) in [("step", &bare), ("photo 50", &photo)] {
            let (_, adjusted) = adjust_picture(img, frame, registers, 100);
            let Adjusted::Grey(g) = &adjusted else {
                panic!("{name}: grey expected")
            };
            let map = dots(&leaf, &o, &adjusted);
            let (a, b) = (band(&g.grey, &map, 196..200), band(&g.grey, &map, 200..204));
            println!(
                "c5 {name} {l:?}/{r:?}: greys {:.1}/{:.1} (apart {:.1}), per mille {}/{} (apart {})",
                a.0,
                b.0,
                (a.0 - b.0).abs(),
                a.1,
                b.1,
                a.1.abs_diff(b.1)
            );
            assert!((a.0 - b.0).abs() >= 40.0, "{name}: greys {a:?} {b:?}");
            assert!(
                a.1.abs_diff(b.1) >= 150,
                "{name}: dot densities {a:?} {b:?}"
            );
        }
    }
}

// ---- criteria 9 and 10: presets derive Laser grey on coloured pictures only --------------------

fn analysis_with(chroma_21: u32, total: u32) -> Analysis {
    let mut bins = [0_u32; 256];
    bins[100] = total;
    let mut chroma = [0_u32; 256];
    chroma[0] = total - chroma_21;
    chroma[21] += chroma_21;
    Analysis {
        histogram: Histogram { bins },
        noise_tenths: 10,
        chroma: Histogram { bins: chroma },
    }
}

#[test]
fn c9_coloured_means_more_than_one_percent_above_chroma_twenty() {
    assert!(!is_coloured(&analysis_with(0, 10_000)));
    assert!(
        !is_coloured(&analysis_with(100, 10_000)),
        "exactly 1 % is not more than 1 %"
    );
    assert!(is_coloured(&analysis_with(101, 10_000)));
    // A chroma of exactly 20 is not above 20.
    let mut a = analysis_with(0, 10_000);
    a.chroma.bins[0] = 0;
    a.chroma.bins[20] = 10_000;
    assert!(!is_coloured(&a));
}

fn laser_grey_of(steps: &[ManualStep]) -> Option<(usize, u32, u16)> {
    steps.iter().enumerate().find_map(|(i, s)| match *s {
        ManualStep::LaserGrey {
            radius_um,
            contrast_pct,
        } => Some((i, radius_um, u16::from(contrast_pct))),
        _ => None,
    })
}

#[test]
fn c9_the_six_recipes_scale_radius_with_the_interval_and_contrast_with_strength() {
    // (preset, k x Interval, contrast at 0, at 100)
    let table = [
        (Preset::Photo, 4, 30, 90),
        (Preset::Graphics, 2, 50, 100),
        (Preset::BlackWhite, 2, 50, 100),
        (Preset::LineArt, 2, 40, 100),
        (Preset::DotRaster, 8, 30, 80),
        (Preset::Newspaper, 12, 20, 60),
    ];
    let coloured = analysis_with(5_000, 10_000);
    let grey = analysis_with(0, 10_000);
    let mut failures = Vec::new();
    for (preset, k, c0, c100) in table {
        for interval in [100_u32, 200] {
            for strength in [0_u8, 50, 100] {
                let steps = preset.derive(strength, &coloured, interval);
                let want = (i64::from(c0) * 200
                    + (i64::from(c100) - i64::from(c0)) * i64::from(strength) * 2
                    + 100)
                    .div_euclid(200);
                match laser_grey_of(&steps) {
                    None => {
                        failures.push(format!("{preset:?} S{strength} I{interval}: no Laser grey"));
                    }
                    Some((i, radius, contrast)) => {
                        if radius.abs_diff(k * interval) > 10
                            || i64::from(contrast).abs_diff(want) > 1
                        {
                            failures.push(format!(
                                "{preset:?} S{strength} I{interval}: radius {radius} want {}, contrast {contrast} want {want}",
                                k * interval
                            ));
                        }
                        // After Denoise (if any), before Levels, Local contrast, Contours, Sharpen.
                        let before = steps[..i].iter().all(|s| {
                            matches!(
                                s,
                                ManualStep::Denoise { .. } | ManualStep::ChannelMix { .. }
                            )
                        });
                        let after = steps[i + 1..].iter().all(|s| {
                            !matches!(
                                s,
                                ManualStep::Denoise { .. } | ManualStep::ChannelMix { .. }
                            )
                        });
                        if !before || !after {
                            failures.push(format!(
                                "{preset:?}: Laser grey is not at the grey turn: {steps:?}"
                            ));
                        }
                    }
                }
                // A grey picture derives no Laser grey and the same steps as without the step.
                let grey_steps = preset.derive(strength, &grey, interval);
                if laser_grey_of(&grey_steps).is_some() {
                    failures.push(format!(
                        "{preset:?} S{strength}: Laser grey on a grey picture"
                    ));
                }
                if grey_steps.len() + 1 != steps.len() {
                    failures.push(format!(
                        "{preset:?} S{strength}: coloured has {} steps, grey {}",
                        steps.len(),
                        grey_steps.len()
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!(Preset::Expert.derive(50, &coloured, 100), Vec::new());
}

#[test]
fn c10_make_editable_data_is_the_derived_steps_with_the_numbers_resolved() {
    // `adjust_picture` returns the steps that ran in stored units, what Make editable writes.
    let leaf = halves([255, 0, 0], [0, 76, 0]);
    let (img, frame) = pixels_of(&leaf);
    let registers = AdjustRegisters {
        preset: Preset::Photo,
        strength: 50,
        ..AdjustRegisters::default()
    };
    let (ran, _) = adjust_picture(img, frame, &registers, 100);
    assert_eq!(
        laser_grey_of(&ran).map(|(_, r, c)| (r, c)),
        Some((400, 60)),
        "{ran:?}"
    );
}

#[test]
fn c11_goldens_that_are_grey_derive_no_laser_grey_and_coloured_ones_do() {
    let mut coloured_seen = Vec::new();
    for name in ["photo", "graphic", "pen", "kind_stamp"] {
        let img = golden(name);
        let a = Analysis::of(&img);
        let coloured = is_coloured(&a);
        let rgb_grey = img
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2]);
        println!("c11 {name}: coloured {coloured}, every pixel R=G=B {rgb_grey}");
        if rgb_grey {
            assert!(!coloured, "{name}: a grey picture is never coloured");
        }
        if coloured {
            coloured_seen.push(name);
        }
        for preset in [
            Preset::Photo,
            Preset::Graphics,
            Preset::BlackWhite,
            Preset::LineArt,
            Preset::DotRaster,
            Preset::Newspaper,
        ] {
            for s in [0, 50, 100] {
                let has = laser_grey_of(&preset.derive(s, &a, 100)).is_some();
                assert_eq!(has, coloured, "{name} {preset:?} S{s}");
            }
        }
    }
    println!("c11 coloured goldens: {coloured_seen:?}");
}

// ---- criterion 18: the kind of picture ---------------------------------------------------------

fn kind(img: &WorkingImage) -> PictureKind {
    picture_kind(&Analysis::of(img))
}

fn histogram_kind(bins: &[(usize, u32)]) -> PictureKind {
    let mut h = [0_u32; 256];
    for &(g, n) in bins {
        h[g] += n;
    }
    picture_kind(&Analysis {
        histogram: Histogram { bins: h },
        noise_tenths: 0,
        chroma: Histogram { bins: [0; 256] },
    })
}

#[test]
fn c18_the_goldens_give_their_kind() {
    assert_eq!(kind(&golden("photo")), PictureKind::Photo, "photo");
    assert_eq!(kind(&golden("graphic")), PictureKind::Graphics, "graphic");
    assert_eq!(kind(&golden("pen")), PictureKind::LineArt, "pen");
    let stamp = golden("kind_stamp");
    assert_eq!(kind(&stamp), PictureKind::BlackWhite, "kind_stamp");
    // The stamp covers 40 % of the paper: check the stand-in is what the criterion describes.
    let dark = GreyPlane::of_rgba(&stamp)
        .grey
        .iter()
        .filter(|&&g| g < 128)
        .count();
    let share = dark as f64 / (stamp.width * stamp.height) as f64;
    assert!(
        (0.35..=0.45).contains(&share),
        "stamp covers {share:.2} of the paper"
    );
}

#[test]
fn c18_a_coloured_logo_is_graphics_and_red_on_green_of_equal_brightness_never_black_and_white() {
    let logo = image(64, 64, |x, y| {
        let base: [u8; 3] = match (x / 16, y / 32) {
            (0, _) => [220, 30, 30],
            (1, 0) => [30, 40, 200],
            (2, _) => [40, 170, 60],
            _ => [255, 255, 255],
        };
        let n = ((x * 7 + y * 13) % 5) as u8;
        [
            base[0] - n.min(base[0]),
            base[1] - n.min(base[1]),
            base[2] - n.min(base[2]),
            255,
        ]
    });
    assert_eq!(kind(&logo), PictureKind::Graphics);
    // Red text on a green field: ~20 % text, same luminance (one spike), 3 levels apart and 48
    // apart (not more than 48).
    let field = |text: [u8; 3], bg: [u8; 3]| {
        image(100, 100, |x, y| {
            let on = (x / 10 + y / 10) % 5 == 0;
            let [a, b, c] = if on { text } else { bg };
            [a, b, c, 255]
        })
    };
    assert_eq!(
        kind(&field([255, 0, 0], [0, 76, 0])),
        PictureKind::Graphics,
        "54/54"
    );
    assert_eq!(
        kind(&field([255, 0, 0], [0, 80, 0])),
        PictureKind::Graphics,
        "54/57"
    );
    assert_ne!(
        kind(&field([255, 0, 0], [0, 76, 0])),
        PictureKind::BlackWhite
    );
}

#[test]
fn c18_the_two_tone_rule_at_its_boundaries() {
    // Classes 48 apart are not "more than 48 levels apart": Graphics (two spikes).
    assert_eq!(
        histogram_kind(&[(100, 5_000), (148, 5_000)]),
        PictureKind::Graphics
    );
    assert_eq!(
        histogram_kind(&[(100, 5_000), (149, 5_000)]),
        PictureKind::BlackWhite
    );
    // The dark class: 20 % is Black and white, below 20 % is Line art.
    assert_eq!(
        histogram_kind(&[(20, 2_000), (230, 8_000)]),
        PictureKind::BlackWhite
    );
    assert_eq!(
        histogram_kind(&[(20, 1_999), (230, 8_001)]),
        PictureKind::LineArt
    );
    assert_eq!(
        histogram_kind(&[(20, 4_000), (230, 6_000)]),
        PictureKind::BlackWhite
    );
    assert_eq!(
        histogram_kind(&[(20, 500), (230, 9_500)]),
        PictureKind::LineArt
    );
    // Fewer than 90 % within 24 levels of a class mean is not two-tone: a ramp is a Photo.
    let ramp: Vec<(usize, u32)> = (0..256).map(|g| (g, 100)).collect();
    assert_eq!(histogram_kind(&ramp), PictureKind::Photo);
    // One spike: no two classes, so never two-tone.
    assert_eq!(histogram_kind(&[(128, 10_000)]), PictureKind::Graphics);
    // 16 fullest of 64 bins hold at least 80 %: sixteen spikes in sixteen distinct 4-level bins
    // is Graphics, seventeen equal ones are not (16/17 = 94 % still holds), 65 equal ones are not.
    let spikes = |n: usize| (0..n).map(|i| (i * 4, 1_000)).collect::<Vec<_>>();
    assert_eq!(histogram_kind(&spikes(16)), PictureKind::Graphics);
    assert_eq!(
        histogram_kind(&spikes(64)),
        PictureKind::Photo,
        "64 equal bins: 25 % in 16"
    );
    assert_eq!(
        histogram_kind(&spikes(20)),
        PictureKind::Graphics,
        "16 of 20 equal bins is 80 %"
    );
    assert_eq!(
        histogram_kind(&spikes(21)),
        PictureKind::Photo,
        "16 of 21 equal bins is 76 %"
    );
}

// ---- criterion 19: Laser (auto) is the preset of its kind --------------------------------------

#[test]
fn c19_laser_auto_derives_the_stack_and_burns_the_dots_of_its_kind() {
    let cases = [
        ("photo", Preset::Photo, Dither::Atkinson, 0),
        ("graphic", Preset::Graphics, Dither::Ordered, 0),
        ("pen", Preset::LineArt, Dither::Threshold, 50),
        ("kind_stamp", Preset::BlackWhite, Dither::Threshold, 50),
    ];
    for (name, expected, dither, threshold) in cases {
        let img = golden(name);
        let a = Analysis::of(&img);
        assert_eq!(Preset::LaserAuto.resolve(&a), expected, "{name}");
        assert_eq!(
            Preset::Photo.resolve(&a),
            Preset::Photo,
            "a pick is unchanged"
        );
        // The dither of the detected kind (Photo Jarvis, Graphics Ordered, the rest Threshold 50).
        let mut settings = ImageSettings::DEFAULT;
        for edit in Preset::LaserAuto.resolve(&a).dither_edits(100) {
            settings = settings.with(edit);
        }
        assert_eq!(settings.dither, dither, "{name}");
        if dither == Dither::Threshold {
            assert_eq!(settings.threshold_pct, threshold, "{name}");
        }
        // Derived steps and dots, byte for byte, at Strength 0, 50, 100 and two Intervals.
        let leaf = picture(0.0, 0.0, 6.4, 6.4, img);
        let (pixels, frame) = pixels_of(&leaf);
        let o = options(settings);
        for strength in [0_u8, 50, 100] {
            for interval_um in [100_u32, 200] {
                let run = |preset| {
                    let registers = AdjustRegisters {
                        preset,
                        strength,
                        ..AdjustRegisters::default()
                    };
                    let (steps, adjusted) = adjust_picture(pixels, frame, &registers, interval_um);
                    (format!("{steps:?}"), dots(&leaf, &o, &adjusted))
                };
                assert_eq!(
                    run(Preset::LaserAuto),
                    run(expected),
                    "{name} S{strength} I{interval_um}"
                );
            }
        }
    }
}

#[test]
fn c19_the_kind_is_detected_again_after_an_upstream_change() {
    // A Crop to the dark stripe of a two-tone picture changes the kind the preset resolves to.
    let img = image(100, 100, |x, _| {
        if x < 30 {
            [20, 20, 20, 255]
        } else {
            [235, 235, 235, 255]
        }
    });
    assert_eq!(kind(&img), PictureKind::BlackWhite, "30 % dark");
    let leaf = picture(0.0, 0.0, 10.0, 10.0, img);
    let (pixels, frame) = pixels_of(&leaf);
    let registers = |steps: Vec<StoredStep>| AdjustRegisters {
        preset: Preset::LaserAuto,
        steps,
        ..AdjustRegisters::default()
    };
    let (plain, _) = adjust_picture(pixels, frame, &registers(Vec::new()), 100);
    let crop = StoredStep {
        enabled: true,
        step: Some(ManualStep::Crop {
            pct: [20, 0, 80, 100],
        }),
    };
    let (cropped, _) = adjust_picture(pixels, frame, &registers(vec![crop]), 100);
    let strip = |steps: &[ManualStep]| {
        steps
            .iter()
            .filter(|s| !matches!(s, ManualStep::Crop { .. }))
            .count()
    };
    assert_ne!(
        format!("{plain:?}"),
        format!("{cropped:?}"),
        "an upstream Crop re-derives ({} vs {} non-crop steps)",
        strip(&plain),
        strip(&cropped)
    );
}
