//! The goldens of `specs/0135-image-optimisation` criteria 42, 43 and 54 on the laser side:
//! the two screen dithers on the ramp (`tests/fixtures/raster/halftone_dots_ramp_*.txt`,
//! `line_screen_ramp_*.txt`), a manual stack on the ramp (`ramp_adjusted_stack.txt`), and per
//! preset the derived stack as JSON and its dot map at Strength 0, 50 and 100 on its golden
//! picture (`tests/fixtures/adjust/preset_<name>_s<n>.{json,txt}`; the pictures are the
//! image-core goldens `photo.png`, `graphic.png`, `pen.png`). `CURVYO_UPDATE_GOLDEN=1` rewrites
//! the files natively; review the diff. The goldens are embedded with `include_bytes!` so the
//! same comparison runs natively and in Node on `wasm32-unknown-unknown` (ADR 0073 §1):
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-laser-core --test adjust_goldens
//! ```
//!
//! A new golden needs an empty file and a row in [`GOLDENS`] first.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

mod job_fixtures;

use curvyo_image_core::{WorkingImage, decode_working};
use curvyo_laser_core::adjust::{
    AdjustRegisters, ManualStep, PictureKind, Preset, StepKind, StoredStep, adjust_picture,
    picture_kind,
};
use curvyo_laser_core::job::LeafGeometry;
use curvyo_laser_core::settings::{Dither, ImageSettings, Interval, OperationOptions};
use job_fixtures::{grey_image, picture, plain};
use serde_json::{Value, json};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// Superseded by the Dither on the picture (2026-11-20): the picture leaf holds the dither the
/// operation's `options` name (ADR 0072 amendment A4), so the dot maps keep their bytes.
fn raster_dot_map(leaf: &LeafGeometry, options: &OperationOptions, interval: Interval) -> String {
    curvyo_laser_core::job::raster_dot_map(
        &job_fixtures::with_dither(leaf.clone(), job_fixtures::dither_of(&options.image)),
        options,
        interval,
    )
}

/// Superseded by the Dither on the picture (2026-11-20): as [`raster_dot_map`].
fn raster_dot_map_adjusted(
    leaf: &LeafGeometry,
    options: &OperationOptions,
    interval: Interval,
    adjusted: &curvyo_image_core::Adjusted,
) -> String {
    curvyo_laser_core::job::raster_dot_map_adjusted(
        &job_fixtures::with_dither(leaf.clone(), job_fixtures::dither_of(&options.image)),
        options,
        interval,
        adjusted,
    )
}

macro_rules! goldens {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("fixtures/", $name)))),*]
    };
}

/// Every stored golden under `tests/fixtures/`, embedded at compile time.
const GOLDENS: &[(&str, &[u8])] = goldens![
    "raster/halftone_dots_ramp_0.txt",
    "raster/halftone_dots_ramp_45.txt",
    "raster/line_screen_ramp_0.txt",
    "raster/line_screen_ramp_45.txt",
    "raster/ramp_adjusted_stack.txt",
    "adjust/preset_photo_s0.json",
    "adjust/preset_photo_s0.txt",
    "adjust/preset_photo_s50.json",
    "adjust/preset_photo_s50.txt",
    "adjust/preset_photo_s100.json",
    "adjust/preset_photo_s100.txt",
    "adjust/preset_graphics_s0.json",
    "adjust/preset_graphics_s0.txt",
    "adjust/preset_graphics_s50.json",
    "adjust/preset_graphics_s50.txt",
    "adjust/preset_graphics_s100.json",
    "adjust/preset_graphics_s100.txt",
    "adjust/preset_black_white_s0.json",
    "adjust/preset_black_white_s0.txt",
    "adjust/preset_black_white_s50.json",
    "adjust/preset_black_white_s50.txt",
    "adjust/preset_black_white_s100.json",
    "adjust/preset_black_white_s100.txt",
    "adjust/preset_line_art_s0.json",
    "adjust/preset_line_art_s0.txt",
    "adjust/preset_line_art_s50.json",
    "adjust/preset_line_art_s50.txt",
    "adjust/preset_line_art_s100.json",
    "adjust/preset_line_art_s100.txt",
    "adjust/preset_dot_raster_s0.json",
    "adjust/preset_dot_raster_s0.txt",
    "adjust/preset_dot_raster_s50.json",
    "adjust/preset_dot_raster_s50.txt",
    "adjust/preset_dot_raster_s100.json",
    "adjust/preset_dot_raster_s100.txt",
    "adjust/preset_newspaper_s0.json",
    "adjust/preset_newspaper_s0.txt",
    "adjust/preset_newspaper_s50.json",
    "adjust/preset_newspaper_s50.txt",
    "adjust/preset_newspaper_s100.json",
    "adjust/preset_newspaper_s100.txt",
    "adjust/laser_auto_mask.txt",
];

/// The image-core golden pictures.
const PICTURES: &[(&str, &[u8])] = &[
    (
        "photo",
        include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/photo.png"),
    ),
    (
        "graphic",
        include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/graphic.png"),
    ),
    (
        "pen",
        include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/pen.png"),
    ),
    (
        "isoluminant",
        include_bytes!(
            "../../curvyo-image-core/tests/fixtures/adjust/laser_grey_isoluminant_input.png"
        ),
    ),
    (
        "kind_stamp",
        include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/kind_stamp.png"),
    ),
    (
        "mask_stored",
        include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/mask_stored.png"),
    ),
    (
        "patches",
        include_bytes!(
            "../../curvyo-image-core/tests/fixtures/adjust/laser_grey_patches_input.png"
        ),
    ),
];

/// Writes `bytes` as the golden `name` when `CURVYO_UPDATE_GOLDEN` is set (native only).
#[cfg(not(target_arch = "wasm32"))]
fn update(name: &str, bytes: &[u8]) -> bool {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_none() {
        return false;
    }
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    true
}

#[cfg(target_arch = "wasm32")]
fn update(_: &str, _: &[u8]) -> bool {
    false
}

/// `bytes` against the stored golden `name` (written instead when updating).
fn check(name: &str, bytes: &[u8]) {
    if update(name, bytes) {
        return;
    }
    let stored = GOLDENS
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("missing golden {name}"))
        .1;
    assert!(stored == bytes, "{name} differs from its golden");
}

fn tenth() -> Interval {
    Interval::from_hundredths(10).unwrap()
}

fn options(image: ImageSettings) -> OperationOptions {
    OperationOptions { image, ..plain() }
}

/// The 16-step ramp of the `0123` goldens.
fn ramp() -> LeafGeometry {
    picture(
        0.0,
        0.0,
        3.2,
        3.2,
        grey_image(32, 32, |x, _| u8::try_from(x * 255 / 31).unwrap()),
    )
}

#[test]
fn screen_dot_maps_of_the_ramp() {
    for (dither, name) in [
        (Dither::Halftone, "halftone_dots_ramp"),
        (Dither::LineScreen, "line_screen_ramp"),
    ] {
        for angle in [0_u8, 45] {
            let image = ImageSettings {
                dither,
                screen_size_hundredths: 80,
                screen_angle_deg: angle,
                ..ImageSettings::DEFAULT
            };
            let text = raster_dot_map(&ramp(), &options(image), tenth());
            check(&format!("raster/{name}_{angle}.txt"), text.as_bytes());
            let lines: Vec<&str> = text.lines().collect();
            let burned = |column: usize| {
                lines
                    .iter()
                    .filter(|l| l.as_bytes().get(column) == Some(&b'#'))
                    .count()
            };
            assert_eq!(burned(0), lines.len(), "{name} {angle}: black burns");
            assert_eq!(burned(31), 0, "{name} {angle}: white burns nothing");
            assert!(burned(4) >= burned(26), "{name} {angle}: darker burns more");
        }
    }
}

#[test]
fn the_scan_angle_does_not_move_a_screen() {
    let image = ImageSettings {
        dither: Dither::Halftone,
        ..ImageSettings::DEFAULT
    };
    let mut turned = options(image);
    turned.scan_angle = curvyo_laser_core::settings::ScanAngle::from_degrees(90.0).unwrap();
    let burned = |o: &OperationOptions| {
        raster_dot_map(&ramp(), o, tenth())
            .bytes()
            .filter(|&b| b == b'#')
            .count()
    };
    assert_eq!(burned(&options(image)), burned(&turned));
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

fn pixels(leaf: &LeafGeometry) -> (&WorkingImage, &[curvyo_document_core::Point; 4]) {
    match leaf {
        LeafGeometry::Image {
            pixels: Some(p),
            frame,
            ..
        } => (p, frame),
        _ => unreachable!(),
    }
}

#[test]
fn an_empty_stack_is_the_0123_dot_map_and_a_stack_changes_it() {
    let leaf = ramp();
    let (image, frame) = pixels(&leaf);
    let o = options(ImageSettings {
        dither: Dither::Jarvis,
        ..ImageSettings::DEFAULT
    });
    let (_, empty) = adjust_picture(image, frame, &AdjustRegisters::default(), 100);
    assert_eq!(
        raster_dot_map_adjusted(&leaf, &o, tenth(), &empty),
        raster_dot_map(&leaf, &o, tenth()),
        "criterion 1: byte for byte"
    );
    let registers = AdjustRegisters {
        steps: stored(&[
            ManualStep::Levels {
                black_pct: 20,
                white_pct: 80,
                gamma_centi: 120,
            },
            StepKind::Sharpen.default_step(100),
        ]),
        ..AdjustRegisters::default()
    };
    let (_, adjusted) = adjust_picture(image, frame, &registers, 100);
    let text = raster_dot_map_adjusted(&leaf, &o, tenth(), &adjusted);
    check("raster/ramp_adjusted_stack.txt", text.as_bytes());
    assert_ne!(text, raster_dot_map(&leaf, &o, tenth()));
}

/// The image-core golden picture `name`, 6.4 mm square.
fn golden_picture(name: &str) -> LeafGeometry {
    let bytes = PICTURES.iter().find(|(n, _)| *n == name).unwrap().1;
    let image = decode_working(bytes).unwrap();
    picture(0.0, 0.0, 6.4, 6.4, image)
}

fn steps_json(steps: &[ManualStep]) -> Value {
    Value::Array(
        steps
            .iter()
            .map(|s| {
                let fields: serde_json::Map<String, Value> = s
                    .fields()
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), json!(v)))
                    .collect();
                json!({"kind": s.kind().key(), "enabled": true, "fields": fields})
            })
            .collect(),
    )
}

#[test]
fn every_preset_on_its_picture_at_three_strengths() {
    for (preset, input) in [
        (Preset::Photo, "photo"),
        (Preset::Graphics, "graphic"),
        (Preset::BlackWhite, "graphic"),
        (Preset::LineArt, "pen"),
        (Preset::DotRaster, "photo"),
        (Preset::Newspaper, "photo"),
    ] {
        let leaf = golden_picture(input);
        let (image, frame) = pixels(&leaf);
        let mut settings = ImageSettings::DEFAULT;
        for edit in preset.dither_edits(100) {
            settings = settings.with(edit);
        }
        let o = options(settings);
        for strength in [0_u8, 50, 100] {
            let registers = AdjustRegisters {
                preset,
                strength,
                steps: Vec::new(),
                ..AdjustRegisters::default()
            };
            let (steps, adjusted) = adjust_picture(image, frame, &registers, 100);
            let name = format!("preset_{}_s{strength}", preset.key());
            let mut text = serde_json::to_string_pretty(&steps_json(&steps)).unwrap();
            text.push('\n');
            check(&format!("adjust/{name}.json"), text.as_bytes());
            let map = raster_dot_map_adjusted(&leaf, &o, tenth(), &adjusted);
            check(&format!("adjust/{name}.txt"), map.as_bytes());
            // Make editable (criterion 29): the same steps as a manual stack burn the same dots.
            let editable = AdjustRegisters {
                preset: Preset::Expert,
                strength,
                steps: stored(&steps),
                ..AdjustRegisters::default()
            };
            let (_, again) = adjust_picture(image, frame, &editable, 100);
            assert_eq!(
                raster_dot_map_adjusted(&leaf, &o, tenth(), &again),
                map,
                "{name}"
            );
        }
    }
}

/// A flat 400 x 400 picture at 40 x 40 mm (one pixel a dot at 0.1 mm), left half `left`, right
/// half `right`.
fn halves(left: [u8; 3], right: [u8; 3]) -> LeafGeometry {
    let mut pixels = Vec::with_capacity(400 * 400 * 4);
    for _ in 0..400 {
        for x in 0..400 {
            let [r, g, b] = if x < 200 { left } else { right };
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    picture(
        0.0,
        0.0,
        40.0,
        40.0,
        WorkingImage {
            width: 400,
            height: 400,
            pixels,
            original_size: (400, 400),
            truncated: false,
            animated: false,
        },
    )
}

/// The mean grey and the dot density (per mille) of the band of columns `columns` over every row,
/// from the adjusted grey and the Jarvis dot map.
fn band(adjusted: &[u8], map: &str, columns: std::ops::Range<usize>) -> (f64, u32) {
    let rows: Vec<&[u8]> = map.lines().map(str::as_bytes).collect();
    let (mut grey, mut dots, mut count) = (0_u64, 0_u32, 0_u32);
    for (y, row) in rows.iter().enumerate() {
        for x in columns.clone() {
            grey += u64::from(adjusted[y * 400 + x]);
            dots += u32::from(row[x] == b'#');
            count += 1;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = grey as f64 / f64::from(count);
    (mean, 1000 * dots / count)
}

/// `specs/cb8k` criterion 5 (plan step 0 e): on the isoluminant halves with Jarvis the edge
/// bands (1 to 4 px each side) are lost without the step and at least 40 greys and 15 points of
/// dot density apart with it (bare step at its defaults, and Photo at Strength 50), for both
/// pairs.
#[test]
fn laser_grey_keeps_the_isoluminant_edge_in_the_jarvis_dots() {
    let o = options(ImageSettings {
        dither: Dither::Jarvis,
        ..ImageSettings::DEFAULT
    });
    let laser = AdjustRegisters {
        steps: stored(&[StepKind::LaserGrey.default_step(100)]),
        ..AdjustRegisters::default()
    };
    let photo = AdjustRegisters {
        preset: Preset::Photo,
        strength: 50,
        ..AdjustRegisters::default()
    };
    for (left, right) in [([255, 0, 0], [0, 76, 0]), ([220, 60, 60], [60, 107, 60])] {
        let leaf = halves(left, right);
        let (image, frame) = pixels(&leaf);
        let luma = curvyo_image_core::GreyPlane::of_rgba(image).grey;
        let (_, unchanged) = adjust_picture(image, frame, &AdjustRegisters::default(), 100);
        let map = raster_dot_map_adjusted(&leaf, &o, tenth(), &unchanged);
        let (l, r) = (band(&luma, &map, 196..200), band(&luma, &map, 200..204));
        println!("control {left:?}/{right:?}: greys {l:?} {r:?}");
        assert!(
            (l.0 - r.0).abs() <= 1.0 && l.1.abs_diff(r.1) <= 20,
            "{l:?} {r:?}"
        );
        for (name, registers) in [("step", &laser), ("photo 50", &photo)] {
            let (_, adjusted) = adjust_picture(image, frame, registers, 100);
            let curvyo_image_core::Adjusted::Grey(grey) = &adjusted else {
                panic!("grey");
            };
            let map = raster_dot_map_adjusted(&leaf, &o, tenth(), &adjusted);
            let (l, r) = (
                band(&grey.grey, &map, 196..200),
                band(&grey.grey, &map, 200..204),
            );
            println!("{name} {left:?}/{right:?}: grey, dots per mille {l:?} {r:?}");
            assert!((l.0 - r.0).abs() >= 40.0, "{name}: {l:?} {r:?}");
            assert!(l.1.abs_diff(r.1) >= 150, "{name}: {l:?} {r:?}");
        }
    }
}

/// `specs/cb8k` criterion 7 (plan step 0 c on the goldens): Laser grey at Photo 50 keeps the
/// order of greys 40 or more apart and moves the photo golden by at most 25 levels on average.
#[test]
fn laser_grey_keeps_the_order_of_clearly_different_greys() {
    let step = [ManualStep::LaserGrey {
        radius_um: 400,
        contrast_pct: 60,
    }];
    for name in ["photo", "graphic", "pen", "isoluminant", "patches"] {
        let image = decode_working(PICTURES.iter().find(|(n, _)| *n == name).unwrap().1).unwrap();
        let size = (image.width, image.height);
        let frame =
            job_fixtures::frame(0.0, 0.0, f64::from(size.0) / 10.0, f64::from(size.1) / 10.0);
        let pixel = curvyo_laser_core::adjust::pixel_steps(&step, &frame, size, size);
        let curvyo_image_core::Adjusted::Grey(out) = curvyo_image_core::run_steps(&image, &pixel)
        else {
            panic!("grey");
        };
        let luma = curvyo_image_core::GreyPlane::of_rgba(&image).grey;
        let (mut lowest, mut highest) = ([u8::MAX; 256], [0_u8; 256]);
        let mut moved = 0_u64;
        for (&y, &g) in luma.iter().zip(&out.grey) {
            lowest[usize::from(y)] = lowest[usize::from(y)].min(g);
            highest[usize::from(y)] = highest[usize::from(y)].max(g);
            moved += u64::from(y.abs_diff(g));
        }
        // Greys present (a grey that never occurs keeps lowest 255 and highest 0).
        let present = |y: usize| lowest[y] <= highest[y];
        for dark in (0..256).filter(|&y| present(y)) {
            for light in (dark + 40..256).filter(|&y| present(y)) {
                assert!(lowest[light] > highest[dark], "{name}: {dark} {light}");
            }
        }
        let mean = moved / luma.len() as u64;
        println!("{name}: mean move {mean}");
        if name == "photo" {
            assert!(mean <= 25, "{mean}");
        }
    }
}

/// A coloured logo with flat areas: white paper, a red, a blue and a green field, light noise.
fn coloured_logo() -> WorkingImage {
    let mut pixels = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64_u32 {
        for x in 0..64_u32 {
            let base: [u8; 3] = match (x / 16, y / 32) {
                (0, _) => [220, 30, 30],
                (1, 0) => [30, 40, 200],
                (2, _) => [40, 170, 60],
                _ => [255, 255, 255],
            };
            let n = u8::try_from((x * 7 + y * 13) % 5).unwrap();
            pixels.extend(base.map(|c| c.saturating_sub(n)));
            pixels.push(255);
        }
    }
    WorkingImage {
        width: 64,
        height: 64,
        pixels,
        original_size: (64, 64),
        truncated: false,
        animated: false,
    }
}

/// `specs/cb8k` criterion 18: the kind of the goldens. `kind_stamp.png` is an 80 x 80 stand-in
/// stamp (blocks of grey 24 on paper of grey 236 covering 40 %, ±12 of deterministic noise for
/// the JPEG grain).
#[test]
fn laser_auto_detects_the_kind_of_each_golden() {
    let kind = |image: &WorkingImage| picture_kind(&curvyo_image_core::Analysis::of(image));
    for (name, expected) in [
        ("photo", PictureKind::Photo),
        ("graphic", PictureKind::Graphics),
        ("pen", PictureKind::LineArt),
        ("kind_stamp", PictureKind::BlackWhite),
        ("isoluminant", PictureKind::Graphics),
    ] {
        let leaf = golden_picture(name);
        assert_eq!(kind(pixels(&leaf).0), expected, "{name}");
    }
    assert_eq!(kind(&coloured_logo()), PictureKind::Graphics, "logo");
    // Red text on a green field 3 greys apart: two classes too close, Graphics.
    let text = halves([255, 0, 0], [0, 80, 0]);
    assert_eq!(kind(pixels(&text).0), PictureKind::Graphics, "54/57");
}

/// `specs/cb8k` criterion 19: on each of the four goldens Laser (auto) derives the stack and burns
/// the dots of the preset of its kind, byte for byte, at Strength 0, 50 and 100, with the dither
/// that kind's pick writes.
#[test]
fn laser_auto_burns_the_preset_of_its_kind() {
    for (name, kind_preset) in [
        ("photo", Preset::Photo),
        ("graphic", Preset::Graphics),
        ("pen", Preset::LineArt),
        ("kind_stamp", Preset::BlackWhite),
    ] {
        let leaf = golden_picture(name);
        let (image, frame) = pixels(&leaf);
        let analysis = curvyo_image_core::Analysis::of(image);
        assert_eq!(Preset::LaserAuto.resolve(&analysis), kind_preset, "{name}");
        let mut settings = ImageSettings::DEFAULT;
        for edit in kind_preset.dither_edits(100) {
            settings = settings.with(edit);
        }
        let o = options(settings);
        for strength in [0_u8, 50, 100] {
            let run = |preset| {
                let registers = AdjustRegisters {
                    preset,
                    strength,
                    ..AdjustRegisters::default()
                };
                let (steps, adjusted) = adjust_picture(image, frame, &registers, 100);
                let json = serde_json::to_string_pretty(&steps_json(&steps)).unwrap();
                (json, raster_dot_map_adjusted(&leaf, &o, tenth(), &adjusted))
            };
            assert_eq!(
                run(Preset::LaserAuto),
                run(kind_preset),
                "{name} s{strength}"
            );
        }
    }
}

/// `specs/cb8k` criterion 23: Laser (auto) on the photo golden with the stand-in mask of `0135`
/// criterion 54 stored for its Remove background step: the mask runs last and the masked-out
/// pixels burn nothing.
#[test]
fn laser_auto_with_the_stored_mask() {
    use curvyo_document_core::{AssetHash, StepResult};
    use curvyo_laser_core::adjust::{ResultRef, pixel_steps};
    let png = PICTURES
        .iter()
        .find(|(n, _)| *n == "mask_stored")
        .unwrap()
        .1;
    let mask = decode_working(png).unwrap();
    let record = StepResult {
        asset: AssetHash::of(png),
        model: "stand-in".to_owned(),
        model_version: "1".to_owned(),
        input_hash: AssetHash::of(b"photo"),
        width_px: mask.width,
        height_px: mask.height,
    };
    let result = ResultRef::of(&record).unwrap();
    let remove = ManualStep::RemoveBackground {
        softness_pct: 5,
        threshold_pct: 50,
        result: Some(result),
    };
    let registers = AdjustRegisters {
        preset: Preset::LaserAuto,
        strength: 50,
        steps: stored(&[remove]),
        ..AdjustRegisters::default()
    };
    let leaf = golden_picture("photo");
    let (image, frame) = pixels(&leaf);
    let steps = registers.effective_steps(100, |_| curvyo_image_core::Analysis::of(image));
    assert_eq!(steps.last(), Some(&remove), "the mask last");
    let mut results = curvyo_image_core::StoredPixels::default();
    results.insert(
        result.asset_hash().to_bytes(),
        std::sync::Arc::new(mask.clone()),
    );
    let size = (image.width, image.height);
    let pixel = pixel_steps(&steps, frame, size, size);
    let adjusted = curvyo_image_core::run_steps_with(image, &pixel, &results);
    let o = options(ImageSettings {
        dither: Dither::Jarvis,
        ..ImageSettings::DEFAULT
    });
    let map = raster_dot_map_adjusted(&leaf, &o, tenth(), &adjusted);
    check("adjust/laser_auto_mask.txt", map.as_bytes());
    // Where the stored mask (20 x 20 over the 64 dots) is background (0) all around, nothing
    // burns.
    let rows: Vec<&[u8]> = map.lines().map(str::as_bytes).collect();
    let background_at = |mx: i64, my: i64| {
        (-1..=1).all(|dy| {
            (-1..=1).all(|dx| {
                let (x, y) = ((mx + dx).clamp(0, 19), (my + dy).clamp(0, 19));
                mask.pixel(u32::try_from(x).unwrap(), u32::try_from(y).unwrap())
                    .is_some_and(|p| p[0] == 0)
            })
        })
    };
    let mut background = 0;
    for (y, row) in (0_i64..).zip(&rows) {
        for (x, &dot) in (0_i64..).zip(row.iter()) {
            if background_at(x * 20 / 64, y * 20 / 64) {
                background += 1;
                assert_eq!(dot, b'.', "({x}, {y}) is background");
            }
        }
    }
    assert!(background > 0, "the mask has background");
}
