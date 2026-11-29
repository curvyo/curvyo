//! The quality of handwriting to text with the shipped recogniser (`specs/0158-pen-display`
//! slice 6 criteria 18, 20, 21; ADR 0095 W3, W10).
//!
//! The fixtures are strokes written from the single-line faces the app ships; they are cleaner
//! than a hand, so their CER is an optimistic bound for print-like writing.

#![allow(clippy::unwrap_used, missing_docs)]

#[path = "handwriting/fixtures.rs"]
mod fixtures;
#[path = "handwriting/read.rs"]
mod read;

use std::collections::BTreeMap;
use std::time::Instant;

use curvyo_ui_core::handwriting::{GreyLine, MAX_COLUMNS, PEN_WIDTH, paddle_crop};
use vectrace::ocr::{LINE_HEIGHT, read_crop_text};

use fixtures::{FaceFixtures, dir, load_all};
use read::{Score, joined, model, read_strokes};

/// The pen widths the harness sweeps, as a share of H.
const WIDTHS: [f64; 3] = [0.08, 0.12, 0.16];
/// The guard fails when the case-sensitive CER rises by more than this many percentage points.
const GUARD_POINTS: f64 = 1.0;

/// Writes the fixtures; run once and on purpose.
#[test]
#[ignore = "writes tests/fixtures/handwriting; run on purpose"]
fn generate_fixtures() {
    fixtures::generate();
}

/// The CER of the counted faces at `pen_width`, and per face.
fn counted_cer(all: &[FaceFixtures], pen_width: f64) -> (Score, Vec<(String, Score)>) {
    let model = model();
    let mut total = Score::default();
    let mut per_face = Vec::new();
    for face in all.iter().filter(|f| f.counted) {
        let mut score = Score::default();
        for case in &face.cases {
            let got = joined(&read_strokes(&model, &case.points(), pen_width));
            score.add(&case.text, &got);
            total.add(&case.text, &got);
        }
        per_face.push((face.face.clone(), score));
    }
    (total, per_face)
}

/// Prints the PR's numbers: CER per face, width, language and category, the failing lines and
/// the time per line.
#[test]
#[ignore = "the measurement harness; prints the numbers of criterion 21"]
fn measure() {
    let all = load_all();
    let model = model();
    for &width in &WIDTHS {
        let mut table: BTreeMap<(String, String), Score> = BTreeMap::new();
        let (mut lines, started) = (0_usize, Instant::now());
        for face in &all {
            for case in &face.cases {
                let read = read_strokes(&model, &case.points(), width);
                lines += read.len();
                let got = joined(&read);
                for key in [
                    (face.face.clone(), format!("lang {}", case.language)),
                    (face.face.clone(), format!("cat {}", case.category)),
                    (face.face.clone(), "all".to_string()),
                ] {
                    table.entry(key).or_default().add(&case.text, &got);
                }
                if got != case.text {
                    println!(
                        "MISS w={width} {} | {:?} -> {:?} ({:.2})",
                        face.face,
                        case.text,
                        got,
                        read.iter().map(|l| l.confidence).fold(1.0, f64::min)
                    );
                }
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let per_line = started.elapsed().as_secs_f64() * 1000.0 / lines.max(1) as f64;
        println!("== pen width {width} H: {lines} lines, {per_line:.0} ms per line");
        for ((face, key), s) in &table {
            println!(
                "ROW w={width} | {face} | {key} | CER {:.1} % | CER nocase {:.1} % | words {:.0} % | {} chars",
                s.cer(),
                s.cer_nocase(),
                s.word_accuracy(),
                s.chars
            );
        }
        let (total, _) = counted_cer(&all, width);
        println!(
            "TOTAL w={width} counted faces: CER {:.1} % nocase {:.1} % words {:.0} %",
            total.cer(),
            total.cer_nocase(),
            total.word_accuracy()
        );
    }
}

/// Criterion 21's guard: the case-sensitive CER of the counted faces at [`PEN_WIDTH`] does not
/// rise by more than [`GUARD_POINTS`] over `baseline`.
#[test]
fn the_fixture_cer_does_not_rise_over_the_baseline() {
    let text = std::fs::read_to_string(dir().join("baseline")).unwrap();
    let recorded: f64 = text
        .lines()
        .find_map(|l| l.strip_prefix("cer_percent = "))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let (total, per_face) = counted_cer(&load_all(), PEN_WIDTH);
    assert!(
        total.cer() <= recorded + GUARD_POINTS,
        "CER {:.2} % over the recorded {recorded} % ({per_face:?})",
        total.cer()
    );
}

/// Three fixture lines through the whole path, in the default gate.
#[test]
fn smoke_three_fixture_lines_read_as_written() {
    let all = load_all();
    let model = model();
    let face = all.iter().find(|f| f.face == "Hershey Sans 1").unwrap();
    for text in ["Haus", "12.50 EUR", "Größe"] {
        let case = face.cases.iter().find(|c| c.text == text).unwrap();
        let got = joined(&read_strokes(&model, &case.points(), PEN_WIDTH));
        assert!(read::distance(&got, text) <= 1, "{text:?} read as {got:?}");
    }
}

/// Criterion 18: the shipped dictionary holds the German letters, the digits and the fixtures'
/// punctuation.
#[test]
fn the_dictionary_holds_the_german_letters_digits_and_the_fixture_punctuation() {
    let dict = std::fs::read_to_string(
        fixtures::root().join("frontend/public/models/paddleocr-latin/dict.txt"),
    )
    .unwrap();
    let have: Vec<&str> = dict.lines().collect();
    let wanted = "äöüÄÖÜß0123456789"
        .chars()
        .chain(fixtures::TEXTS.iter().flat_map(|(_, _, t)| t.chars()))
        .filter(|c| !c.is_whitespace());
    let missing: Vec<char> = wanted
        .filter(|c| !have.contains(&c.to_string().as_str()))
        .collect();
    assert!(missing.is_empty(), "missing {missing:?}");
}

/// ADR 0095 W3: a crop of [`MAX_COLUMNS`] reads, one more column is refused.
#[test]
fn the_widest_crop_reads_and_one_more_column_is_refused() {
    let model = model();
    let white = |width: usize| GreyLine {
        width,
        height: LINE_HEIGHT,
        pixels: vec![255; width * LINE_HEIGHT],
    };
    assert!(read_crop_text(&model, &paddle_crop(&white(MAX_COLUMNS))).is_ok());
    assert!(read_crop_text(&model, &paddle_crop(&white(MAX_COLUMNS + 1))).is_err());
}
