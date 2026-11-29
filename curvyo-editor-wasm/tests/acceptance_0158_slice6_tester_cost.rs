//! Tester round for `specs/0158-pen-display` slice 6: how far a distorted hand can go before the
//! shipped recogniser stops being useful. The strokes come from the same single-line faces as
//! the implementer's fixtures but with per-letter jitter, slant, size, spacing, rise, wobble,
//! any height and any line spacing (`handwriting/stress.rs`). The file name ends in `_cost`, so it
//! is in the `budget` binary and runs in the nightly profile only; the measuring test is `#[ignore]`d too.
//!
//! Run once, in release, with `cargo test --release -p curvyo-editor-wasm --test
//! budget -- --ignored --nocapture acceptance_0158_slice6_tester_cost::stress_table`.
#![allow(
    dead_code,
    clippy::let_and_return,
    clippy::format_push_string,
    clippy::collapsible_if,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    missing_docs
)]

#[path = "handwriting/fixtures.rs"]
mod fixtures;
#[path = "handwriting/read.rs"]
mod read;
#[path = "handwriting/stress.rs"]
mod stress;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use curvyo_ui_core::handwriting::PEN_WIDTH;
use stress::Distort;

/// The counted faces (file under `frontend/public/fonts/`, name).
fn faces() -> Vec<(String, Vec<u8>, bool)> {
    fixtures::FACES
        .iter()
        .map(|(name, file, counted)| {
            (
                (*name).to_string(),
                std::fs::read(fixtures::root().join("frontend/public/fonts").join(file)).unwrap(),
                *counted,
            )
        })
        .collect()
}

/// Extra lines: mixed German and English with digits and punctuation.
const MIXED: [&str; 8] = [
    "Preis 3,90 EUR (inkl. MwSt.)",
    "Meeting at 14:30 im Büro",
    "Order 66: Größe 12 cm",
    "Tel. 0421 / 98765 - Anna",
    "Das ist 100% fertig, oder?",
    "Page 7 of 12 - Seite 7 von 12",
    "Zeit: 08:15 Uhr; Raum B2.",
    "Müller & Söhne, Straße 5",
];

/// Extra multi-line blocks with descenders above umlauts and dots.
const BLOCKS: [&str; 6] = [
    "Gyps jagen\nÜber Ähren",
    "Haus und Hof\njedes Jahr\nQuelle: Typ",
    "ä ö ü\ng j p y\nIt is fine!",
    "Maße prüfen\nvor dem Schnitt",
    "Einkauf\nMilch und Brot\nEier, Käse, Öl",
    "Note to self\ncall Anna at 5",
];

#[derive(Clone)]
struct Case {
    category: &'static str,
    text: String,
}

fn corpus(all: bool) -> Vec<Case> {
    let mut v: Vec<Case> = fixtures::TEXTS
        .iter()
        .map(|(cat, _, text)| Case {
            category: match *cat {
                "word" => "word",
                "sentence" => "sentence",
                "digits" => "digits",
                "umlaut" => "umlaut",
                _ => "block",
            },
            text: (*text).to_string(),
        })
        .collect();
    v.extend(MIXED.iter().map(|t| Case {
        category: "mixed",
        text: (*t).to_string(),
    }));
    if !all {
        // A third of it for the single-dimension sweeps.
        v = v
            .into_iter()
            .enumerate()
            .filter(|(i, _)| i % 3 == 0)
            .map(|(_, c)| c)
            .collect();
    }
    v
}

#[derive(Default, Clone)]
struct Row {
    score: read::Score,
    by_cat: BTreeMap<&'static str, read::Score>,
    lines_expected: usize,
    lines_got: usize,
    split_wrong: usize,
    misses: Vec<String>,
}

fn run(
    model: &vectrace::ocr::OcrModel,
    faces: &[(String, Vec<u8>, bool)],
    cases: &[Case],
    d: &Distort,
    seed0: u64,
    with_script: bool,
) -> Row {
    let mut row = Row::default();
    for (fi, (name, bytes, counted)) in faces.iter().enumerate() {
        if !counted && !with_script {
            continue;
        }
        for (ci, case) in cases.iter().enumerate() {
            let strokes = stress::write(bytes, &case.text, d, seed0 + (fi * 1000 + ci) as u64);
            let pts = stress::points(&strokes);
            let lines = read::read_strokes(model, &pts, PEN_WIDTH);
            let got = read::joined(&lines);
            row.score.add(&case.text, &got);
            row.by_cat
                .entry(case.category)
                .or_default()
                .add(&case.text, &got);
            let want_lines = case.text.lines().count();
            row.lines_expected += want_lines;
            row.lines_got += lines.len();
            if lines.len() != want_lines {
                row.split_wrong += 1;
            }
            if got != case.text && row.misses.len() < 400 {
                row.misses
                    .push(format!("{name} | {:?} -> {:?}", case.text, got));
            }
        }
    }
    row
}

struct Job {
    name: String,
    d: Distort,
    full: bool,
    cases: Option<Vec<Case>>,
    script: bool,
}

fn job(name: &str, d: Distort, full: bool) -> Job {
    Job {
        name: name.to_string(),
        d,
        full,
        cases: None,
        script: false,
    }
}

fn realistic() -> Distort {
    Distort {
        jitter: 0.08,
        slant_line: 15.0,
        slant_letter: 5.0,
        size: 0.15,
        spacing: (0.7, 1.3),
        rise: 3.0,
        wobble: 0.03,
        ..Distort::none()
    }
}

fn bad() -> Distort {
    Distort {
        jitter: 0.15,
        slant_line: 25.0,
        slant_letter: 10.0,
        size: 0.30,
        spacing: (0.5, 1.6),
        rise: 8.0,
        wobble: 0.08,
        ..Distort::none()
    }
}

fn jobs() -> Vec<Job> {
    let n = Distort::none;
    let mut v = vec![
        job("none (own generator)", n(), true),
        job(
            "jitter 5 %",
            Distort {
                jitter: 0.05,
                ..n()
            },
            false,
        ),
        job(
            "jitter 10 %",
            Distort {
                jitter: 0.10,
                ..n()
            },
            false,
        ),
        job(
            "jitter 15 %",
            Distort {
                jitter: 0.15,
                ..n()
            },
            false,
        ),
        job(
            "slant line +-10",
            Distort {
                slant_line: 10.0,
                ..n()
            },
            false,
        ),
        job(
            "slant line +-18",
            Distort {
                slant_line: 18.0,
                ..n()
            },
            false,
        ),
        job(
            "slant line +-25",
            Distort {
                slant_line: 25.0,
                ..n()
            },
            false,
        ),
        job(
            "slant letter +-10",
            Distort {
                slant_letter: 10.0,
                ..n()
            },
            false,
        ),
        job(
            "slant letter +-25",
            Distort {
                slant_letter: 25.0,
                ..n()
            },
            false,
        ),
        job("size +-10 %", Distort { size: 0.10, ..n() }, false),
        job("size +-20 %", Distort { size: 0.20, ..n() }, false),
        job("size +-30 %", Distort { size: 0.30, ..n() }, false),
        job(
            "spacing tight 0.7-0.9",
            Distort {
                spacing: (0.7, 0.9),
                ..n()
            },
            false,
        ),
        job(
            "spacing tight 0.5-0.7",
            Distort {
                spacing: (0.5, 0.7),
                ..n()
            },
            false,
        ),
        job(
            "spacing wide 1.3-1.5",
            Distort {
                spacing: (1.3, 1.5),
                ..n()
            },
            false,
        ),
        job(
            "spacing wide 1.8-2.2",
            Distort {
                spacing: (1.8, 2.2),
                ..n()
            },
            false,
        ),
        job(
            "spacing uneven 0.6-1.6",
            Distort {
                spacing: (0.6, 1.6),
                ..n()
            },
            false,
        ),
        job("rise +-2", Distort { rise: 2.0, ..n() }, false),
        job("rise +-5", Distort { rise: 5.0, ..n() }, false),
        job("rise +-8", Distort { rise: 8.0, ..n() }, false),
        job(
            "wobble 2 %",
            Distort {
                wobble: 0.02,
                ..n()
            },
            false,
        ),
        job(
            "wobble 4 %",
            Distort {
                wobble: 0.04,
                ..n()
            },
            false,
        ),
        job(
            "wobble 8 %",
            Distort {
                wobble: 0.08,
                ..n()
            },
            false,
        ),
        job("height 3 mm (none)", Distort { h_mm: 3.0, ..n() }, false),
        job("height 30 mm (none)", Distort { h_mm: 30.0, ..n() }, false),
        job(
            "height 3 mm (realistic)",
            Distort {
                h_mm: 3.0,
                ..realistic()
            },
            false,
        ),
        job(
            "height 30 mm (realistic)",
            Distort {
                h_mm: 30.0,
                ..realistic()
            },
            false,
        ),
        job(
            "MILD combined",
            Distort {
                jitter: 0.05,
                slant_line: 10.0,
                slant_letter: 3.0,
                size: 0.10,
                spacing: (0.85, 1.15),
                rise: 2.0,
                wobble: 0.015,
                ..Distort::none()
            },
            true,
        ),
        job("REALISTIC combined", realistic(), true),
        job(
            "HARDER combined",
            Distort {
                jitter: 0.10,
                slant_line: 18.0,
                slant_letter: 7.0,
                size: 0.20,
                spacing: (0.6, 1.4),
                rise: 5.0,
                wobble: 0.05,
                ..Distort::none()
            },
            true,
        ),
        job("BAD combined", bad(), true),
    ];
    // Diagnostic: the cursive face under the realistic hand.
    let mut s = job("cursive Script 1 (none)", n(), false);
    s.script = true;
    v.push(s);
    let mut s = job("cursive Script 1 (realistic)", realistic(), false);
    s.script = true;
    v.push(s);
    // Multi-line: line spacing in H under the realistic hand, only blocks.
    let blocks: Vec<Case> = BLOCKS
        .iter()
        .map(|t| Case {
            category: "block",
            text: (*t).to_string(),
        })
        .chain(
            fixtures::TEXTS
                .iter()
                .filter(|(c, _, _)| *c == "block")
                .map(|(_, _, t)| Case {
                    category: "block",
                    text: (*t).to_string(),
                }),
        )
        .collect();
    for gap in [2.0, 1.6, 1.3, 1.1, 0.95] {
        let mut b = job(
            &format!("blocks gap {gap} H (none)"),
            Distort {
                line_gap: gap,
                ..n()
            },
            false,
        );
        b.cases = Some(blocks.clone());
        v.push(b);
    }
    for gap in [2.0, 1.6, 1.3, 1.1, 0.95] {
        let mut b = job(
            &format!("blocks gap {gap} H (realistic)"),
            Distort {
                line_gap: gap,
                ..realistic()
            },
            false,
        );
        b.cases = Some(blocks.clone());
        v.push(b);
    }
    v
}

#[test]
#[ignore = "the tester's stress measurement; run once in release with --nocapture"]
fn stress_table() {
    let faces = Arc::new(faces());
    let jobs = Arc::new(jobs());
    let next = Arc::new(Mutex::new(0_usize));
    let results: Arc<Mutex<Vec<(usize, Row)>>> = Arc::new(Mutex::new(Vec::new()));
    let threads: usize = std::env::var("STRESS_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let only: Option<String> = std::env::var("STRESS_ONLY").ok();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (faces, jobs, next, results) = (
                Arc::clone(&faces),
                Arc::clone(&jobs),
                Arc::clone(&next),
                Arc::clone(&results),
            );
            let only = only.clone();
            scope.spawn(move || {
                let model = read::model();
                loop {
                    let i = {
                        let mut g = next.lock().unwrap();
                        let i = *g;
                        *g += 1;
                        i
                    };
                    let Some(j) = jobs.get(i) else { break };
                    if only.as_ref().is_some_and(|o| !j.name.contains(o.as_str())) {
                        continue;
                    }
                    let cases = j.cases.clone().unwrap_or_else(|| corpus(j.full));
                    let row = run(
                        &model,
                        &faces,
                        &cases,
                        &j.d,
                        0x6006_0000 + i as u64 * 7919,
                        j.script,
                    );
                    results.lock().unwrap().push((i, row));
                }
            });
        }
    });
    let mut rows = results.lock().unwrap().clone();
    rows.sort_by_key(|(i, _)| *i);
    println!(
        "TABLE name | CER % | CER nocase % | words right % | chars | lines expected/got | cases with wrong line count"
    );
    for (i, r) in &rows {
        println!(
            "TABLE {} | {:.1} | {:.1} | {:.0} | {} | {}/{} | {}",
            jobs[*i].name,
            r.score.cer(),
            r.score.cer_nocase(),
            r.score.word_accuracy(),
            r.score.chars,
            r.lines_expected,
            r.lines_got,
            r.split_wrong
        );
    }
    for (i, r) in &rows {
        let n = &jobs[*i].name;
        if n.starts_with("REALISTIC")
            || n.starts_with("MILD")
            || n.starts_with("HARDER")
            || n.starts_with("BAD")
            || n.starts_with("none")
        {
            for (cat, s) in &r.by_cat {
                println!(
                    "CAT {n} | {cat} | CER {:.1} | words {:.0} % | {} chars",
                    s.cer(),
                    s.word_accuracy(),
                    s.chars
                );
            }
            for m in &r.misses {
                println!("MISS {n} | {m}");
            }
        }
    }
}
