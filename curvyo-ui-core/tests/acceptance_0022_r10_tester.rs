//! Independent acceptance tests of `specs/0022-color-management` R10, criteria 83 to 89 (HSL, HSV,
//! CMYK fields and the CMYK ICC profile), through the public functions of `curvyo-ui-core` only.
//! Written from the specification and ADR p9z7 decision 6 before the implementation was read
//! (tester playbook). Criteria about the Picker tab's layout, notices, buttons, file dialogs,
//! persistence in the desktop and browser hosts, "No profile" text and accessible names are NOT
//! TESTED here (UI and host; browser check or demo by hand).

#![allow(clippy::expect_used, missing_docs)]

use curvyo_document_core::Color;
use curvyo_ui_core::{
    CmykProfile, CmykProfileError, ColourModel, FieldText, MAX_CMYK_PROFILE_BYTES, ModelMemory,
    colour_of, field_text, fields_of, hsv_to_rgb, plain_cmyk, plain_rgb,
};

const TOLERANCE: f64 = 1e-6;

/// The 16 levels of a channel: every 17th value (criterion 85 sampling), 16^3 colours.
const LEVELS: [u8; 16] = [
    0, 17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255,
];

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b }
}

fn no_memory() -> ModelMemory {
    ModelMemory::default()
}

/// The reference profile of ADR p9z7 decision 6, committed as a fixture.
fn reference_bytes() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/icc/reference-cmyk.icc"
    );
    std::fs::read(path).expect("reference profile fixture exists")
}

fn reference_profile() -> CmykProfile {
    CmykProfile::read(&reference_bytes(), "reference-cmyk.icc")
        .expect("the reference profile reads as a CMYK profile")
}

/// The error of a refused file; panics when the file is accepted.
fn refusal(bytes: &[u8]) -> CmykProfileError {
    match CmykProfile::read(bytes, "x.icc") {
        Err(e) => e,
        Ok(_) => panic!("the file is accepted, not refused"),
    }
}

fn channel_gap(a: Color, b: Color) -> i32 {
    [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
        .iter()
        .map(|&(x, y)| (i32::from(x) - i32::from(y)).abs())
        .max()
        .expect("three channels")
}

/// Every ink combination with each ink at 0, 25, 50 or 75 percent (all 256 points; 4 x 75 = 300).
fn grid_without_full_ink() -> Vec<[f64; 4]> {
    let steps = [0u8, 25, 50, 75];
    let mut out = Vec::new();
    for c in steps {
        for m in steps {
            for y in steps {
                for k in steps {
                    out.push([c, m, y, k].map(|v| f64::from(v) / 100.0));
                }
            }
        }
    }
    out
}

// ---- Criterion 83: the strip of models and the fields of each model -------------------------

#[test]
fn c83_strip_holds_rgb_hsl_hsv_and_cmyk_with_their_field_counts() {
    let models = [
        ColourModel::Rgb,
        ColourModel::Hsl,
        ColourModel::Hsv,
        ColourModel::Cmyk,
    ];
    let counts: Vec<usize> = models.iter().map(|m| m.fields().len()).collect();
    assert_eq!(counts, vec![3, 3, 3, 4]);
    for m in models {
        assert_eq!(
            ColourModel::from_name(m.name()),
            Some(m),
            "every model is found again by its own name"
        );
    }
}

#[test]
fn c83_fields_carry_the_letters_of_the_model() {
    let letters = |m: ColourModel| -> Vec<char> { m.fields().iter().map(|f| f.label).collect() };
    assert_eq!(letters(ColourModel::Hsl), vec!['H', 'S', 'L']);
    assert_eq!(letters(ColourModel::Hsv), vec!['H', 'S', 'V']);
    assert_eq!(letters(ColourModel::Cmyk), vec!['C', 'M', 'Y', 'K']);
}

// ---- Criterion 84: ranges and whole-number reading of typed values -------------------------

#[test]
fn c84_ranges_are_hue_360_and_percent_for_the_rest() {
    let maxima = |m: ColourModel| -> Vec<f64> { m.fields().iter().map(|f| f.max).collect() };
    assert_eq!(maxima(ColourModel::Hsl), vec![360.0, 100.0, 100.0]);
    assert_eq!(maxima(ColourModel::Hsv), vec![360.0, 100.0, 100.0]);
    assert_eq!(maxima(ColourModel::Cmyk), vec![100.0, 100.0, 100.0, 100.0]);
}

#[test]
fn c84_typed_values_are_read_as_whole_numbers_within_the_range() {
    assert_eq!(
        field_text(ColourModel::Hsl, 0, "12.4"),
        FieldText::Value(12.0)
    );
    assert_eq!(
        field_text(ColourModel::Hsl, 0, "12.6"),
        FieldText::Value(13.0)
    );
    assert_eq!(
        field_text(ColourModel::Hsl, 0, "360"),
        FieldText::Value(360.0)
    );
    assert_eq!(
        field_text(ColourModel::Hsl, 0, "361"),
        FieldText::OutOfRange
    );
    assert_eq!(field_text(ColourModel::Hsl, 0, "-1"), FieldText::OutOfRange);
    assert_eq!(
        field_text(ColourModel::Hsl, 1, "100.4"),
        FieldText::Value(100.0)
    );
    assert_eq!(
        field_text(ColourModel::Hsv, 2, "101"),
        FieldText::OutOfRange
    );
    assert_eq!(
        field_text(ColourModel::Cmyk, 3, "50%"),
        FieldText::Value(50.0)
    );
    assert_eq!(
        field_text(ColourModel::Hsl, 0, "120°"),
        FieldText::Value(120.0)
    );
    assert_eq!(
        field_text(ColourModel::Cmyk, 0, "12,6"),
        FieldText::Value(13.0)
    );
    assert_eq!(
        field_text(ColourModel::Cmyk, 0, "abc"),
        FieldText::NotANumber
    );
}

// ---- Criterion 85: grey keeps hue and saturation; HSL and HSV round trip exactly ------------

#[test]
fn c85_grey_and_black_keep_the_last_hue_and_saturation() {
    let mut memory = no_memory();
    memory.remember(rgb(0, 0, 255)); // blue: hue 240, saturation 100 in HSL and HSV
    for grey in [rgb(128, 128, 128), rgb(0, 0, 0), rgb(255, 255, 255)] {
        let hsl = fields_of(ColourModel::Hsl, grey, None, &memory, true);
        assert!(
            (hsl[0] - 240.0).abs() < TOLERANCE,
            "grey keeps the blue hue in HSL, got {hsl:?} for {grey:?}"
        );
        assert!(
            (hsl[1] - 100.0).abs() < TOLERANCE,
            "grey keeps the last saturation in HSL, got {hsl:?} for {grey:?}"
        );
    }
}

#[test]
fn c85_hsl_and_hsv_round_trip_every_sampled_colour_exactly() {
    for r in LEVELS {
        for g in LEVELS {
            for b in LEVELS {
                let c = rgb(r, g, b);
                for model in [ColourModel::Hsl, ColourModel::Hsv] {
                    let values = fields_of(model, c, None, &no_memory(), true);
                    let back = colour_of(model, values, None);
                    assert_eq!(back, c, "{model:?} round trip of {c:?} via {values:?}");
                }
            }
        }
    }
}

#[test]
fn c85_primaries_and_greys_have_their_known_hsl_and_hsv_values() {
    let check = |model: ColourModel, c: Color, want: [f64; 3]| {
        let got = fields_of(model, c, None, &no_memory(), true);
        for i in 0..3 {
            assert!(
                (got[i] - want[i]).abs() < 1e-6,
                "{model:?} {c:?}: field {i} is {} want {}",
                got[i],
                want[i]
            );
        }
    };
    check(ColourModel::Hsl, rgb(255, 0, 0), [0.0, 100.0, 50.0]);
    check(ColourModel::Hsl, rgb(0, 255, 0), [120.0, 100.0, 50.0]);
    check(ColourModel::Hsl, rgb(0, 0, 255), [240.0, 100.0, 50.0]);
    check(ColourModel::Hsl, rgb(0, 255, 255), [180.0, 100.0, 50.0]);
    check(ColourModel::Hsv, rgb(255, 0, 0), [0.0, 100.0, 100.0]);
    check(ColourModel::Hsv, rgb(0, 0, 255), [240.0, 100.0, 100.0]);
    check(ColourModel::Hsv, rgb(0, 0, 0), [0.0, 0.0, 0.0]);
    check(ColourModel::Hsl, rgb(0, 0, 0), [0.0, 0.0, 0.0]);
    check(ColourModel::Hsl, rgb(255, 255, 255), [0.0, 0.0, 100.0]);
    // Greys: saturation 0, lightness and value 128 / 255 as a percentage.
    let grey = 100.0 * 128.0 / 255.0;
    for (model, want_lightness) in [(ColourModel::Hsl, grey), (ColourModel::Hsv, grey)] {
        let got = fields_of(model, rgb(128, 128, 128), None, &no_memory(), true);
        assert!(
            got[1].abs() < TOLERANCE,
            "{model:?} grey saturation {}",
            got[1]
        );
        assert!(
            (got[2] - want_lightness).abs() < TOLERANCE,
            "{model:?} grey lightness or value {}",
            got[2]
        );
    }
}

#[test]
fn c85_public_hsv_functions_round_trip_the_sampled_cube() {
    for r in LEVELS {
        for g in LEVELS {
            for b in LEVELS {
                let c = rgb(r, g, b);
                // The same colour through the free functions in the value form.
                let values = fields_of(ColourModel::Hsv, c, None, &no_memory(), true);
                assert_eq!(
                    hsv_to_rgb(values[0], values[1] / 100.0, values[2] / 100.0),
                    c
                );
            }
        }
    }
}

// ---- Criterion 86: no profile means the plain formula --------------------------------------

#[test]
fn c86_without_a_profile_cmyk_is_the_plain_formula() {
    let k_of = |c: Color| fields_of(ColourModel::Cmyk, c, None, &no_memory(), true);
    assert_eq!(k_of(rgb(0, 0, 0)), [0.0, 0.0, 0.0, 100.0]);
    assert_eq!(k_of(rgb(255, 255, 255)), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(k_of(rgb(255, 0, 0)), [0.0, 100.0, 100.0, 0.0]);
    assert_eq!(k_of(rgb(0, 0, 255)), [100.0, 100.0, 0.0, 0.0]);
    let grey = k_of(rgb(128, 128, 128));
    assert!(grey[0] == 0.0 && grey[1] == 0.0 && grey[2] == 0.0);
    assert!(
        (grey[3] - 100.0 * (1.0 - 128.0 / 255.0)).abs() < 1e-6,
        "K of grey 128 is {}",
        grey[3]
    );
}

#[test]
fn c86_plain_cmyk_and_rgb_are_inverse_on_the_sampled_cube() {
    for r in LEVELS {
        for g in LEVELS {
            for b in LEVELS {
                let c = rgb(r, g, b);
                assert_eq!(plain_rgb(plain_cmyk(c)), c);
                let values = fields_of(ColourModel::Cmyk, c, None, &no_memory(), true);
                assert_eq!(colour_of(ColourModel::Cmyk, values, None), c);
            }
        }
    }
}

// ---- Criterion 87: the profile file -------------------------------------------------------

#[test]
fn c87_the_size_limit_is_8_mib() {
    assert_eq!(MAX_CMYK_PROFILE_BYTES, 8 * 1024 * 1024);
}

#[test]
fn c87_a_file_over_8_mib_is_refused_as_too_large() {
    let bytes = vec![0u8; MAX_CMYK_PROFILE_BYTES + 1];
    let err = refusal(&bytes);
    assert_eq!(err, CmykProfileError::TooLarge);
    assert_eq!(err.to_string(), "File is too large.");
}

#[test]
fn c87_a_file_of_exactly_8_mib_is_not_refused_for_size() {
    // Within the limit it is parsed and refused as damaged, not as too large.
    let bytes = vec![0u8; MAX_CMYK_PROFILE_BYTES];
    let err = refusal(&bytes);
    assert_eq!(err, CmykProfileError::NotCmyk);
}

#[test]
fn c87_damaged_empty_and_non_cmyk_files_are_not_cmyk_profiles() {
    let reference = reference_bytes();
    let truncated = &reference[..reference.len() / 2];
    for (label, bytes) in [
        ("empty", Vec::new()),
        ("garbage", (0..200u8).collect::<Vec<u8>>()),
        ("truncated reference", truncated.to_vec()),
        (
            "sRGB profile",
            moxcms::ColorProfile::new_srgb()
                .encode()
                .expect("an sRGB profile encodes"),
        ),
    ] {
        let err = refusal(&bytes);
        assert_eq!(err, CmykProfileError::NotCmyk, "{label}");
        assert_eq!(err.to_string(), "Not a CMYK profile.", "{label}");
    }
}

#[test]
fn c87_the_reference_profile_reads_and_has_a_name() {
    let profile = reference_profile();
    assert!(!profile.name().is_empty(), "the profile name is shown");
}

#[test]
fn c87_a_loaded_profile_changes_the_cmyk_conversion() {
    let profile = reference_profile();
    let grey_half_ink = [0.0, 0.0, 0.0, 0.5];
    let with_profile = colour_of(ColourModel::Cmyk, [0.0, 0.0, 0.0, 50.0], Some(&profile));
    let plain = colour_of(ColourModel::Cmyk, [0.0, 0.0, 0.0, 50.0], None);
    assert_ne!(
        with_profile, plain,
        "the profile is used, not the plain formula"
    );
    assert_eq!(profile.rgb_of(grey_half_ink), with_profile);
}

#[test]
fn c87_out_of_gamut_colours_come_back_in_gamut() {
    let profile = reference_profile();
    // Full ink on every plate is outside the sRGB cube of the profile: it must still map into 0..1.
    for cmyk in [
        [1.0, 1.0, 1.0, 1.0],
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, 0.0],
    ] {
        for v in profile.rgb_unclamped(cmyk).expect("the transform runs") {
            assert!((-1e-9..=1.0 + 1e-9).contains(&v), "{cmyk:?} gives {v}");
        }
    }
}

// ---- Criterion 88: round trip through the reference profile -------------------------------

#[test]
fn c88_round_trip_without_full_ink_stays_within_3_on_every_grid_point() {
    let profile = reference_profile();
    let mut worst = 0;
    let mut worst_at = [0.0; 4];
    let grid = grid_without_full_ink();
    assert_eq!(grid.len(), 256);
    for cmyk in grid {
        let start = profile.rgb_of(cmyk);
        let back = profile.rgb_of(profile.cmyk_of(start));
        let gap = channel_gap(start, back);
        if gap > worst {
            worst = gap;
            worst_at = cmyk;
        }
    }
    println!("c88 largest deviation {worst} at {worst_at:?}");
    assert!(worst <= 3, "largest deviation {worst} at {worst_at:?}");
}

#[test]
fn c88_round_trip_through_the_ui_functions_stays_within_3() {
    let profile = reference_profile();
    for cmyk in grid_without_full_ink() {
        let percent = cmyk.map(|v| v * 100.0);
        let start = colour_of(ColourModel::Cmyk, percent, Some(&profile));
        let values = fields_of(ColourModel::Cmyk, start, Some(&profile), &no_memory(), true);
        let back = colour_of(ColourModel::Cmyk, values, Some(&profile));
        assert!(
            channel_gap(start, back) <= 3,
            "UI round trip of {percent:?}: {start:?} to {back:?}"
        );
    }
}

#[test]
fn c88_points_with_full_ink_only_have_to_be_in_gamut() {
    let profile = reference_profile();
    let levels = [0.0, 0.25, 0.5, 0.75, 1.0];
    let mut checked = 0;
    for c in levels {
        for m in levels {
            for y in levels {
                for k in levels {
                    let cmyk = [c, m, y, k];
                    let total: f64 = cmyk.iter().sum();
                    if total > 3.0 + 1e-12 || !cmyk.contains(&1.0) {
                        continue;
                    }
                    checked += 1;
                    for v in profile.rgb_unclamped(cmyk).expect("the transform runs") {
                        assert!((-1e-9..=1.0 + 1e-9).contains(&v), "{cmyk:?} gives {v}");
                    }
                    let back = profile.cmyk_of(profile.rgb_of(cmyk));
                    assert!(
                        back.iter()
                            .all(|v| v.is_finite() && (-1e-9..=1.0 + 1e-9).contains(v))
                    );
                }
            }
        }
    }
    assert!(checked > 0);
}

// ---- Criterion 89: sRGB RGBA only, the value type is 8-bit RGB -----------------------------

#[test]
fn c89_colours_convert_to_and_from_plain_8_bit_rgb_only() {
    // The conversions hand back the document's 8-bit RGB Color; no CMYK value is stored in it.
    let profile = reference_profile();
    let c: Color = profile.rgb_of([0.1, 0.2, 0.3, 0.4]);
    let _ = (c.r, c.g, c.b);
    let c2: Color = colour_of(ColourModel::Cmyk, [10.0, 20.0, 30.0, 40.0], Some(&profile));
    assert_eq!(c2, profile.rgb_of([0.1, 0.2, 0.3, 0.4]));
}
