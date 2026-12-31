//! Writes the handwriting fixtures from the single-line faces the app ships (`specs/0158-pen-display`
//! slice 6 criterion 20; ADR 0095 W10): each glyph subpath one pen-down run, with a fixed-seed
//! wobble.

use std::path::{Path, PathBuf};

use curvyo_document_core::Point;
use curvyo_text_core::{FaceStore, LayoutOptions, Mm, layout};
use kurbo::PathEl;
use serde::{Deserialize, Serialize};

/// The written capital height of the fixtures, mm.
pub const WRITTEN_H_MM: f64 = 6.0;
/// The distance between two pen samples along a stroke, mm (about 100 Hz at 50 mm/s).
const SAMPLE_STEP_MM: f64 = 0.5;
/// Milliseconds per sample, pen up between strokes, pen up at a space.
const SAMPLE_MS: f64 = 10.0;
const LIFT_MS: f64 = 150.0;
const SPACE_MS: f64 = 400.0;

/// A face the fixtures are written in: name, file under `frontend/public/fonts/`, counted in the
/// CER (Hershey Script 1 is a cursive diagnostic only).
pub const FACES: [(&str, &str, bool); 4] = [
    ("EMS Allure", "ems-allure/EMSAllure.svg", true),
    (
        "EMS Readability",
        "ems-readability/EMSReadability.svg",
        true,
    ),
    ("Hershey Sans 1", "hershey-sans-1/HersheySans1.svg", true),
    (
        "Hershey Script 1",
        "hershey-script-1/HersheyScript1.svg",
        false,
    ),
];

/// The fixture texts: category, language, text (`\n` between the lines of a block).
pub const TEXTS: [(&str, &str, &str); 33] = [
    ("word", "de", "Haus"),
    ("word", "de", "Garten"),
    ("word", "de", "Laser"),
    ("word", "de", "Stift"),
    ("word", "de", "Kreis"),
    ("word", "en", "paper"),
    ("word", "en", "window"),
    ("word", "en", "machine"),
    ("word", "en", "Hello"),
    ("word", "en", "plywood"),
    ("sentence", "de", "Der Hund schläft im Garten."),
    ("sentence", "de", "Bitte die Platte schneiden."),
    ("sentence", "de", "Morgen fräsen wir das Schild."),
    ("sentence", "de", "Wir brauchen mehr Holz"),
    ("sentence", "de", "Das Licht ist zu hell."),
    ("sentence", "en", "The quick brown fox jumps."),
    ("sentence", "en", "Cut the box from plywood."),
    ("sentence", "en", "Send the file to the laser."),
    ("sentence", "en", "This line is written by hand."),
    ("sentence", "en", "Keep the pen on the paper."),
    ("digits", "de", "12.50 EUR"),
    ("digits", "de", "Tel. 0421 98765"),
    ("digits", "en", "3 x 4 = 12"),
    ("digits", "en", "(7/8) 100%"),
    ("digits", "de", "Nr. 42, 19:30!"),
    ("umlaut", "de", "Häuser"),
    ("umlaut", "de", "Größe"),
    ("umlaut", "de", "Übermaß"),
    ("umlaut", "de", "Äpfel & Öl"),
    ("umlaut", "de", "Fuß und Straße"),
    ("block", "de", "Einkauf\nMilch und Brot"),
    ("block", "en", "Note to self\ncall Anna at 5"),
    ("block", "de", "Maße prüfen\nvor dem Schnitt"),
];

/// One fixture case: what was written and its strokes, samples `[x mm, y mm, t ms]`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Case {
    /// Criterion 20's category.
    pub category: String,
    /// "de" or "en".
    pub language: String,
    /// The expected text, `\n` between lines.
    pub text: String,
    /// The pen-down runs in writing order.
    pub strokes: Vec<Vec<[f64; 3]>>,
}

/// The fixtures of one face.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceFixtures {
    /// The face's family name.
    pub face: String,
    /// Whether it counts in the CER.
    pub counted: bool,
    /// The cases.
    pub cases: Vec<Case>,
}

impl Case {
    /// The strokes as centre-line points in document mm.
    pub fn points(&self) -> Vec<Vec<Point>> {
        self.strokes
            .iter()
            .map(|s| s.iter().map(|&[x, y, _]| Point::new(x, y)).collect())
            .collect()
    }
}

/// The repository root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The fixture directory.
pub fn dir() -> PathBuf {
    root().join("curvyo-editor-wasm/tests/fixtures/handwriting")
}

/// The fixture file of face `name`.
pub fn file_of(name: &str) -> PathBuf {
    dir().join(format!("{}.json", name.to_lowercase().replace(' ', "-")))
}

/// The checked-in fixtures of every face.
pub fn load_all() -> Vec<FaceFixtures> {
    FACES
        .iter()
        .map(|(name, _, _)| {
            let bytes = std::fs::read(file_of(name)).unwrap();
            serde_json::from_slice(&bytes).unwrap()
        })
        .collect()
}

/// `SplitMix64`: the fixed-seed wobble, no `rand` dependency.
struct Wobble(u64);

impl Wobble {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        #[allow(clippy::cast_precision_loss)]
        let unit = (z >> 11) as f64 / (1u64 << 53) as f64;
        unit
    }
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// The written strokes of `text` in the face of `bytes`, wobbled from `seed`.
pub fn write(bytes: &[u8], text: &str, seed: u64) -> Vec<Vec<[f64; 3]>> {
    let mut store = FaceStore::new();
    let key = store.add(bytes.to_vec(), 0).unwrap();
    let face = store.get(&key).unwrap().clone();
    let laid = layout(&face, text, Mm(WRITTEN_H_MM), &LayoutOptions::default()).unwrap();
    let mut rng = Wobble(seed);
    let h = WRITTEN_H_MM;
    let mut out: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut t = 0.0;
    for line in &laid.lines {
        let slant = libm::tan(rng.between(-10.0, 15.0) * (core::f64::consts::PI / 180.0));
        let phase = rng.between(0.0, std::f64::consts::TAU);
        let base_y = 20.0 + line.baseline.0;
        let (mut last_x, mut new_x) = (line.start.0, line.start.0);
        for glyph in &line.glyphs {
            new_x += (glyph.origin.x - last_x) * rng.between(0.8, 1.2);
            last_x = glyph.origin.x;
            let wander = 0.1 * h * libm::sin(new_x / (8.0 * h) * std::f64::consts::TAU + phase);
            let outline = face.outline(glyph.glyph);
            let mut runs = runs_of(&outline.path, laid.mm_per_em);
            if runs.is_empty() {
                t += SPACE_MS;
                continue;
            }
            // Stroke order within a glyph: a fixed-seed swap of two runs.
            if runs.len() > 1 && rng.next() < 0.3 {
                let last = runs.len() - 1;
                runs.swap(0, last);
            }
            for run in runs {
                let jitter = (rng.between(-0.02, 0.02) * h, rng.between(-0.02, 0.02) * h);
                let stroke: Vec<[f64; 3]> = run
                    .iter()
                    .map(|&(x, y)| {
                        t += SAMPLE_MS;
                        let gx = new_x + x + jitter.0 - slant * y;
                        let gy = base_y + wander + y + jitter.1;
                        [round(gx), round(gy), t.round()]
                    })
                    .collect();
                out.push(stroke);
                t += LIFT_MS;
            }
        }
    }
    out
}

/// The pen-down runs of a glyph outline in mm relative to its origin (y down), resampled every
/// [`SAMPLE_STEP_MM`].
fn runs_of(path: &kurbo::BezPath, mm_per_em: f64) -> Vec<Vec<(f64, f64)>> {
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
    runs.into_iter().map(|r| resample(&r)).collect()
}

/// `run` sampled every [`SAMPLE_STEP_MM`] along its length, its ends kept.
fn resample(run: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = vec![run[0]];
    let mut carried = 0.0;
    for w in run.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = libm::hypot(b.0 - a.0, b.1 - a.1);
        let mut at = SAMPLE_STEP_MM - carried;
        while at < len {
            let k = at / len;
            out.push((a.0 + k * (b.0 - a.0), a.1 + k * (b.1 - a.1)));
            at += SAMPLE_STEP_MM;
        }
        carried = len - (at - SAMPLE_STEP_MM);
    }
    if let Some(&end) = run.last() {
        out.push(end);
    }
    out
}

/// `v` to 0.01 mm.
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Writes every face's fixture file.
pub fn generate() {
    std::fs::create_dir_all(dir()).unwrap();
    for (f, (name, file, counted)) in FACES.iter().enumerate() {
        let bytes = std::fs::read(root().join("frontend/public/fonts").join(file)).unwrap();
        let cases = TEXTS
            .iter()
            .enumerate()
            .map(|(i, (category, language, text))| Case {
                category: (*category).to_string(),
                language: (*language).to_string(),
                text: (*text).to_string(),
                strokes: write(&bytes, text, 0x0158_0006 + (f * 100 + i) as u64),
            })
            .collect();
        let fixtures = FaceFixtures {
            face: (*name).to_string(),
            counted: *counted,
            cases,
        };
        std::fs::write(file_of(name), serde_json::to_string(&fixtures).unwrap()).unwrap();
    }
}
