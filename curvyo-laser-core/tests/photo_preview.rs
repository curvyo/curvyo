//! A look at the Photo recipe on the customer's portraits (`specs/cb8k-image-sharpen` slice 5,
//! Frage y9kv): for each portrait in `tests/fixtures/portraits/`, downsized to 600 px on its
//! longest side and placed at one pixel a dot at Interval 0.1 mm, Laser (auto) and Photo at
//! Strength 0, 50 and 100 write one PNG each: the original grey, the adjusted grey and the
//! Jarvis dots side by side. Not a check; run it by hand and look at the pictures:
//!
//! ```text
//! PREVIEW_DIR=/some/dir cargo test --release -p curvyo-laser-core --test photo_preview -- --ignored
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod job_fixtures;

use curvyo_image_core::{Adjusted, GreyPlane, decode_working, encode_grey_png};
use curvyo_laser_core::adjust::{AdjustRegisters, Preset, adjust_picture, analysis_after};
use curvyo_laser_core::settings::{ImageSettings, Interval, OperationOptions};

const PORTRAITS: [&str; 3] = [
    "portrait_colour_light",
    "portrait_colour_wall",
    "portrait_grey",
];

/// The adjusted grey of `adjusted` over `original`.
fn grey_of(original: &GreyPlane, adjusted: &Adjusted) -> GreyPlane {
    match adjusted {
        Adjusted::Unchanged => original.clone(),
        Adjusted::Rgba(rgba) => GreyPlane::of_rgba(rgba),
        Adjusted::Grey(plane) => plane.clone(),
    }
}

/// The dot map text (`#` burns) as a grey picture, burned black.
fn dots_of(map: &str, width: u32, height: u32) -> GreyPlane {
    let mut grey = vec![255_u8; (width * height) as usize];
    for (y, line) in map.lines().take(height as usize).enumerate() {
        for (x, c) in line.bytes().take(width as usize).enumerate() {
            if c == b'#' {
                grey[y * width as usize + x] = 0;
            }
        }
    }
    GreyPlane {
        width,
        height,
        grey,
    }
}

/// `planes` side by side with a 4 px white gap.
fn side_by_side(planes: &[&GreyPlane]) -> GreyPlane {
    let gap = 4;
    let height = planes.iter().map(|p| p.height).max().unwrap();
    let width = planes.iter().map(|p| p.width + gap).sum::<u32>() - gap;
    let mut grey = vec![255_u8; (width * height) as usize];
    let mut left = 0;
    for p in planes {
        for y in 0..p.height {
            let from = (y * p.width) as usize;
            let to = (y * width + left) as usize;
            grey[to..to + p.width as usize].copy_from_slice(&p.grey[from..from + p.width as usize]);
        }
        left += p.width + gap;
    }
    GreyPlane {
        width,
        height,
        grey,
    }
}

#[test]
#[ignore = "writes preview PNGs for a person to look at; needs PREVIEW_DIR"]
fn photo_previews_of_the_portraits() {
    let dir = std::path::PathBuf::from(std::env::var_os("PREVIEW_DIR").expect("PREVIEW_DIR"));
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/portraits");
    let interval = Interval::from_hundredths(10).unwrap();
    for name in PORTRAITS {
        let bytes = std::fs::read(fixtures.join(format!("{name}.webp"))).unwrap();
        let image = decode_working(&bytes).unwrap().reduced_copy(600);
        let (w, h) = (image.width, image.height);
        let leaf = job_fixtures::picture(0.0, 0.0, f64::from(w) / 10.0, f64::from(h) / 10.0, image);
        let curvyo_laser_core::job::LeafGeometry::Image {
            pixels: Some(pixels),
            frame,
            ..
        } = &leaf
        else {
            unreachable!()
        };
        let original = GreyPlane::of_rgba(pixels);
        let analysis = analysis_after(pixels, &[]);
        println!(
            "{name}: {w} x {h}, resolves to {:?}, median {}, noise {}",
            Preset::LaserAuto.resolve(&analysis),
            analysis.histogram.median(),
            analysis.noise_tenths
        );
        for preset in [Preset::LaserAuto, Preset::Photo] {
            let resolved = preset.resolve(&analysis);
            let mut settings = ImageSettings::DEFAULT;
            for edit in resolved.dither_edits(100) {
                settings = settings.with(edit);
            }
            let options = OperationOptions {
                image: settings,
                ..job_fixtures::plain()
            };
            let leaf = job_fixtures::with_dither(leaf.clone(), job_fixtures::dither_of(&settings));
            for strength in [0_u8, 50, 100] {
                let registers = AdjustRegisters {
                    preset,
                    strength,
                    ..AdjustRegisters::default()
                };
                let (steps, adjusted) = adjust_picture(pixels, frame, &registers, 100);
                let grey = grey_of(&original, &adjusted);
                let map = curvyo_laser_core::job::raster_dot_map_adjusted(
                    &leaf, &options, interval, &adjusted,
                );
                let dots = dots_of(&map, w, h);
                let png = encode_grey_png(&side_by_side(&[&original, &grey, &dots])).unwrap();
                let file = format!("{name}_{}_s{strength}.png", preset.key());
                std::fs::write(dir.join(&file), png).unwrap();
                println!("  {file}: {steps:?}");
            }
        }
    }
}
