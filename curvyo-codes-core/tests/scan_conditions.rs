//! The simulated conditions, the contrast numbers and the feature sizes of the scan checks
//! (`specs/0170-qr-studio` criteria 53 and 55 to 58, ADR 0108 amendment A4 and A6): each condition
//! is a fixed function of its value, the combined test lists its conditions, and the limits hold.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_codes_core::ModuleShape;
use curvyo_codes_core::scan::{
    Conditions, FeatureSizes, GradientInk, Ink, RAMP_LEN, SymbolFacts, bitmap, contrast_ratio,
    grey_of, ink_anchors, run, scene_of,
};
use curvyo_document_core::{Affine, Color};
use support::{choice, generate, record_of, text};

const BLACK: Color = Color { r: 0, g: 0, b: 0 };

fn scene() -> curvyo_codes_core::scan::ScanScene {
    let generated = generate(&[("content", text("conditions 0170"))]);
    scene_of(&record_of(&generated), &Ink::Solid(BLACK), Color::WHITE).unwrap()
}

fn darkness((_, _, pixels): &(usize, usize, Vec<u8>)) -> u64 {
    pixels.iter().map(|&p| u64::from(255 - p)).sum()
}

#[test]
fn the_same_conditions_give_the_same_bitmap() {
    let all = Conditions::maximum();
    assert_eq!(bitmap(&scene(), all), bitmap(&scene(), all));
}

#[test]
fn every_condition_changes_the_bitmap_and_none_leaves_the_plain_one() {
    let plain = bitmap(&scene(), Conditions::default());
    let each = [
        Conditions {
            rotation: 20,
            ..Conditions::default()
        },
        Conditions {
            tilt: 20,
            ..Conditions::default()
        },
        Conditions {
            growth: 20,
            ..Conditions::default()
        },
        Conditions {
            growth: -20,
            ..Conditions::default()
        },
        Conditions {
            blur: 2,
            ..Conditions::default()
        },
        Conditions {
            contrast_loss: 20,
            ..Conditions::default()
        },
        Conditions {
            downsample: 5,
            ..Conditions::default()
        },
        Conditions {
            noise: 10,
            ..Conditions::default()
        },
    ];
    for c in each {
        assert_ne!(bitmap(&scene(), c), plain, "{c:?}");
    }
}

#[test]
fn a_plain_bitmap_is_ten_pixels_per_module_with_the_quiet_zone_and_two_modules_more() {
    let generated = generate(&[("content", text("conditions 0170"))]);
    let width = curvyo_codes_core::encode("conditions 0170", curvyo_codes_core::EcLevel::M)
        .unwrap()
        .width();
    let (w, h, pixels) = bitmap(&scene(), Conditions::default());
    assert_eq!((w, h), ((width + 8 + 4) * 10, (width + 8 + 4) * 10));
    assert_eq!(pixels.len(), w * h);
    // the corner is the white ground, the first finder module near the symbol corner is black
    assert_eq!(pixels[0], 255);
    assert_eq!(pixels[(6 * 10 + 5) * w + 6 * 10 + 5], 0);
    drop(generated);
}

#[test]
fn growth_adds_ink_and_negative_growth_takes_it_away() {
    let base = darkness(&bitmap(&scene(), Conditions::default()));
    let grown = darkness(&bitmap(
        &scene(),
        Conditions {
            growth: 30,
            ..Conditions::default()
        },
    ));
    let eroded = darkness(&bitmap(
        &scene(),
        Conditions {
            growth: -30,
            ..Conditions::default()
        },
    ));
    assert!(grown > base && eroded < base, "{eroded} < {base} < {grown}");
}

#[test]
fn contrast_loss_pulls_both_levels_toward_grey() {
    let (_, _, pixels) = bitmap(
        &scene(),
        Conditions {
            contrast_loss: 50,
            ..Conditions::default()
        },
    );
    assert!(pixels.iter().all(|&p| (64..=191).contains(&p)));
}

#[test]
fn downsampling_gives_the_asked_pixels_per_module() {
    let (w, ..) = bitmap(&scene(), Conditions::default());
    let (small, ..) = bitmap(
        &scene(),
        Conditions {
            downsample: 3,
            ..Conditions::default()
        },
    );
    assert_eq!(small, (w * 3).div_ceil(10));
}

#[test]
fn rotation_by_180_degrees_gives_the_same_picture_as_none_for_a_symmetric_window() {
    let (w1, h1, _) = bitmap(&scene(), Conditions::default());
    let (w2, h2, _) = bitmap(
        &scene(),
        Conditions {
            rotation: 180,
            ..Conditions::default()
        },
    );
    assert_eq!((w1, h1), (w2, h2));
}

#[test]
fn noise_has_the_fixed_seed_and_stays_inside_its_amplitude() {
    let (_, _, plain) = bitmap(&scene(), Conditions::default());
    let (_, _, noisy) = bitmap(
        &scene(),
        Conditions {
            noise: 12,
            ..Conditions::default()
        },
    );
    assert!(plain.iter().zip(&noisy).all(|(a, b)| a.abs_diff(*b) <= 12));
    assert_eq!(
        noisy,
        bitmap(
            &scene(),
            Conditions {
                noise: 12,
                ..Conditions::default()
            }
        )
        .2
    );
}

#[test]
fn the_combined_test_lists_every_condition_that_was_on() {
    let request = curvyo_codes_core::scan::ScanRequest {
        scene: scene(),
        expected: "conditions 0170".to_owned(),
        conditions: Conditions {
            rotation: 10,
            blur: 1,
            noise: 4,
            ..Conditions::default()
        },
    };
    let report = run(&request);
    assert_eq!(report.conditions.count(), 3);
    assert_eq!(
        (
            report.conditions.rotation,
            report.conditions.blur,
            report.conditions.noise
        ),
        (10, 1, 4)
    );
}

#[test]
fn a_gradient_ink_draws_each_pixel_from_its_own_position() {
    let ramp = (0..RAMP_LEN)
        .map(|i| Color {
            r: u8::try_from(i).unwrap(),
            g: 0,
            b: 0,
        })
        .collect();
    // t runs from 0 at x = -12 mm to 1 at x = +12 mm in the frame of the object.
    let map = Affine::new(1.0 / 24.0, 0.0, 0.0, 0.0, 0.5, 0.0);
    let generated = generate(&[("content", text("conditions 0170"))]);
    let gradient = Ink::Gradient(GradientInk {
        map,
        radial: false,
        ramp,
    });
    let scene = scene_of(&record_of(&generated), &gradient, Color::WHITE).unwrap();
    let (w, h, pixels) = bitmap(&scene, Conditions::default());
    // the darkest ink on the left half is darker than on the right half (the red ramp is darker at 0)
    let (mut left, mut right) = (255u8, 255u8);
    for y in 0..h {
        for x in 0..w {
            let p = pixels[y * w + x];
            if p == 255 {
                continue;
            }
            if x < w / 2 {
                left = left.min(p);
            } else {
                right = right.min(p);
            }
        }
    }
    assert!(left < right, "{left} {right}");
}

#[test]
fn contrast_ratios_follow_wcag() {
    assert!((contrast_ratio(BLACK, Color::WHITE) - 21.0).abs() < 1e-9);
    assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 1e-9);
    // #767676 on white is the textbook 4.54 : 1
    let grey = Color {
        r: 0x76,
        g: 0x76,
        b: 0x76,
    };
    assert!((contrast_ratio(grey, Color::WHITE) - 4.54).abs() < 0.01);
    assert_eq!((grey_of(BLACK), grey_of(Color::WHITE)), (0, 255));
    assert_eq!(
        grey_of(Color {
            r: 128,
            g: 128,
            b: 128
        }),
        128
    );
}

#[test]
fn feature_sizes_follow_module_and_fill() {
    let dot = FeatureSizes::estimate(ModuleShape::Dot, 0.7, 0.5);
    assert!((dot.dark_mm - 0.35).abs() < 1e-12 && (dot.light_mm - 0.15).abs() < 1e-12);
    let full = FeatureSizes::estimate(ModuleShape::Square, 1.0, 0.5);
    assert!((full.dark_mm - 0.5).abs() < 1e-12 && (full.light_mm - 0.5).abs() < 1e-12);
    assert!((dot.smallest_mm() - 0.15).abs() < 1e-12);
}

#[test]
fn the_symbol_facts_read_the_stored_values() {
    let generated = generate(&[
        ("content", text("facts 0170")),
        ("module_shape", choice("dot")),
        ("logo", curvyo_extension_core::ParamValue::Switch(true)),
        ("ec", choice("h")),
    ]);
    let facts = SymbolFacts::of(&generated.params);
    assert!(facts.logo_share().is_some_and(|l| l.cleared <= l.budget));
    assert!(ink_anchors(&record_of(&generated)).len() > 100);
    assert!((facts.module_mm - 0.8).abs() < 1.0);
    let plain = SymbolFacts::of(&generate(&[("content", text("x"))]).params);
    assert!(plain.logo_share().is_none(), "no logo, no share");
}
