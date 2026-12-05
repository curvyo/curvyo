//! The determinism of the scan pipeline (`specs/0170-qr-studio` criterion 59, ADR 0108 amendment A9):
//! the bitmap of every condition at fixed values has a fixed SHA-256, natively and in Node on
//! `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-codes-core --test scan_golden
//! ```
//!
//! Rewrite the fixture after an intended change with
//! `SCAN_WRITE_GOLDEN=1 cargo test -p curvyo-codes-core --test scan_golden`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::format_push_string,
    missing_docs
)]

use curvyo_codes_core::CODES;
use curvyo_codes_core::scan::{
    Conditions, GradientInk, Ink, RAMP_LEN, ScanScene, bitmap, scene_of,
};
use curvyo_document_core::{Affine, Color, GeneratedRecord};
use curvyo_extension_core::{Extension, GenerateRequest, Param, Seed};
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const FIXTURE: &str = include_str!("fixtures/scan/goldens.json");

fn record() -> GeneratedRecord {
    let manifest = CODES.manifest();
    let schema = manifest.generators().next().unwrap().schema();
    let mut params = Param::defaults(&schema);
    params.insert(
        "content".to_owned(),
        curvyo_extension_core::ParamValue::Text("scan golden 0170".to_owned()).to_stored(),
    );
    params.insert(
        "module_shape".to_owned(),
        curvyo_extension_core::ParamValue::Choice("dot".to_owned()).to_stored(),
    );
    let generated = CODES
        .generate(&GenerateRequest {
            kind: "qr",
            params: &params,
            seed: Seed(0),
            edit: None,
            glyphs: None,
        })
        .unwrap();
    GeneratedRecord {
        kind: "curvyo.codes/qr".to_owned(),
        seed: 0,
        params: generated.params.clone(),
        parts: generated
            .parts
            .iter()
            .map(|p| {
                p.paths
                    .iter()
                    .map(curvyo_extension_core::ClosedPath::flat)
                    .collect()
            })
            .collect(),
        part_keys: generated.parts.iter().map(|p| p.key.to_string()).collect(),
        part_paints: generated
            .parts
            .iter()
            .filter_map(|p| p.paint.map(|paint| (p.key.to_string(), paint)))
            .collect(),
    }
}

fn scene(ink: &Ink) -> ScanScene {
    scene_of(&record(), ink, Color::WHITE).unwrap()
}

fn gradient() -> Ink {
    let ramp = (0..RAMP_LEN)
        .map(|i| Color {
            r: u8::try_from(i / 4).unwrap(),
            g: u8::try_from(i / 3).unwrap(),
            b: u8::try_from(40 + i / 2).unwrap(),
        })
        .collect();
    Ink::Gradient(GradientInk {
        map: Affine::new(1.0 / 20.0, 0.0, 0.0, 0.0, 0.5, 0.0),
        radial: false,
        ramp,
    })
}

fn hash((w, h, pixels): (usize, usize, Vec<u8>)) -> String {
    let mut sha = Sha256::new();
    sha.update(format!("{w}x{h}:").as_bytes());
    sha.update(&pixels);
    let mut out = String::new();
    for byte in sha.finalize() {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn cases() -> Vec<(String, String)> {
    let solid = Ink::Solid(Color {
        r: 16,
        g: 32,
        b: 74,
    });
    let one = |name: &str, c: Conditions| (name.to_owned(), hash(bitmap(&scene(&solid), c)));
    vec![
        one("none", Conditions::default()),
        one(
            "rotation_30",
            Conditions {
                rotation: 30,
                ..Conditions::default()
            },
        ),
        one(
            "tilt_30",
            Conditions {
                tilt: 30,
                ..Conditions::default()
            },
        ),
        one(
            "growth_plus_30",
            Conditions {
                growth: 30,
                ..Conditions::default()
            },
        ),
        one(
            "growth_minus_30",
            Conditions {
                growth: -30,
                ..Conditions::default()
            },
        ),
        one(
            "blur_3",
            Conditions {
                blur: 3,
                ..Conditions::default()
            },
        ),
        one(
            "contrast_loss_40",
            Conditions {
                contrast_loss: 40,
                ..Conditions::default()
            },
        ),
        one(
            "downsample_3",
            Conditions {
                downsample: 3,
                ..Conditions::default()
            },
        ),
        one(
            "noise_20",
            Conditions {
                noise: 20,
                ..Conditions::default()
            },
        ),
        one("every_condition", Conditions::maximum()),
        (
            "gradient_rotation_20".to_owned(),
            hash(bitmap(
                &scene(&gradient()),
                Conditions {
                    rotation: 20,
                    ..Conditions::default()
                },
            )),
        ),
    ]
}

#[test]
fn every_condition_gives_the_recorded_bitmap() {
    let now = cases();
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("SCAN_WRITE_GOLDEN").is_some() {
        let doc: Vec<_> = now
            .iter()
            .map(|(name, sha256)| serde_json::json!({"name": name, "sha256": sha256}))
            .collect();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/scan/goldens.json");
        std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
        return;
    }
    let stored: Vec<serde_json::Value> = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(stored.len(), now.len());
    for (golden, (name, sha256)) in stored.iter().zip(&now) {
        assert_eq!(golden["name"], *name);
        assert_eq!(golden["sha256"], *sha256, "{name}");
    }
}
