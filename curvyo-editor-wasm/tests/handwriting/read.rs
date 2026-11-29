//! Reads written strokes with the shipped recogniser and scores the result
//! (`specs/0158-pen-display` slice 6 criterion 21).

use curvyo_document_core::Point;
use curvyo_ui_core::handwriting::{group_lines, paddle_crop, render_line};
use vectrace::ocr::{LINE_HEIGHT, OcrModel, read_crop_text};

use super::fixtures::root;

/// The shipped recogniser with its bundled weights.
pub fn model() -> OcrModel {
    let dir = root().join("frontend/public/models/paddleocr-latin");
    let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let alphabet = String::from_utf8(read("dict.txt")).unwrap();
    OcrModel::load(&read("det.onnx"), &read("rec.onnx"), &alphabet).unwrap()
}

/// One read line: its text and mean character confidence.
#[derive(Debug, Clone)]
pub struct ReadLine {
    /// The text as read, trimmed.
    pub text: String,
    /// The mean character confidence, 0 when nothing was read.
    pub confidence: f64,
}

/// The lines of `strokes`, top to bottom, each rendered with pen `pen_width` H and read.
pub fn read_strokes(model: &OcrModel, strokes: &[Vec<Point>], pen_width: f64) -> Vec<ReadLine> {
    group_lines(strokes)
        .iter()
        .map(|line| {
            let Some(grey) = render_line(line, strokes, LINE_HEIGHT, pen_width) else {
                return ReadLine {
                    text: String::new(),
                    confidence: 0.0,
                };
            };
            match read_crop_text(model, &paddle_crop(&grey)).unwrap() {
                None => ReadLine {
                    text: String::new(),
                    confidence: 0.0,
                },
                Some(l) => {
                    #[allow(clippy::cast_precision_loss)]
                    let mean = l.confidence.iter().sum::<f64>() / l.confidence.len().max(1) as f64;
                    ReadLine {
                        text: l.text.trim().to_string(),
                        confidence: mean,
                    }
                }
            }
        })
        .collect()
}

/// The edit distance between `a` and `b` in characters.
pub fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// A running score: edit distances, expected characters, words right, words.
#[derive(Debug, Clone, Copy, Default)]
pub struct Score {
    /// Case-sensitive edit distance.
    pub errors: usize,
    /// Case-insensitive edit distance.
    pub errors_nocase: usize,
    /// Expected characters.
    pub chars: usize,
    /// Expected words read exactly.
    pub words_right: usize,
    /// Expected words.
    pub words: usize,
}

impl Score {
    /// Adds the read `got` of the expected `want` (`\n` between lines).
    pub fn add(&mut self, want: &str, got: &str) {
        self.errors += distance(want, got);
        self.errors_nocase += distance(&want.to_lowercase(), &got.to_lowercase());
        self.chars += want.chars().count();
        let got_words: Vec<&str> = got.split_whitespace().collect();
        for w in want.split_whitespace() {
            self.words += 1;
            if got_words.contains(&w) {
                self.words_right += 1;
            }
        }
    }

    /// Case-sensitive CER, percent.
    pub fn cer(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let cer = 100.0 * self.errors as f64 / self.chars.max(1) as f64;
        cer
    }

    /// Case-insensitive CER, percent.
    pub fn cer_nocase(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let cer = 100.0 * self.errors_nocase as f64 / self.chars.max(1) as f64;
        cer
    }

    /// Words read right, percent.
    pub fn word_accuracy(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let acc = 100.0 * self.words_right as f64 / self.words.max(1) as f64;
        acc
    }
}

/// The read text of `lines`: the non-empty lines joined by `\n`.
pub fn joined(lines: &[ReadLine]) -> String {
    lines
        .iter()
        .map(|l| l.text.as_str())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
