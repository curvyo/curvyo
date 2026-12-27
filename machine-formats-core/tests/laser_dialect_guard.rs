//! S4-C1: no dialect word is written outside `laser/dialects/`. The laser writer and the laser
//! translation hold no `M`, `$` or `G` word in a string literal except the motion words.

use std::fs;

/// The words every laser dialect shares (ADR zy8h decision 2).
const ALLOWED: [&str; 4] = ["G0", "G1", "G90", "G91"];

/// Dialect words in the string literals of `source`: any `$`, or `M`/`G` followed by a digit at
/// the start of a word.
fn words_in_literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines().filter(|l| !l.trim_start().starts_with("//")) {
        for (index, literal) in line.split('"').enumerate() {
            if index % 2 == 0 {
                continue;
            }
            for word in literal.split(|c: char| c.is_whitespace() || c == '{' || c == '}') {
                let mut chars = word.chars();
                let dialect_word = word.contains('$')
                    || (matches!(chars.next(), Some('M' | 'G'))
                        && chars.next().is_some_and(|c| c.is_ascii_digit()));
                let bare: String = word
                    .chars()
                    .take_while(char::is_ascii_alphanumeric)
                    .collect();
                if dialect_word && !ALLOWED.contains(&bare.as_str()) {
                    found.push(word.to_owned());
                }
            }
        }
    }
    found
}

fn source(path: &str) -> String {
    let full = format!("{}/src/{path}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&full).unwrap_or_else(|e| panic!("{full}: {e}"))
}

#[test]
fn the_writer_holds_no_dialect_word() {
    let text = source("laser/writer.rs");
    let code = text.split("#[cfg(test)]").next().unwrap_or_default();
    assert_eq!(words_in_literals(code), Vec::<String>::new());
}

#[test]
fn the_laser_translation_holds_no_dialect_word() {
    let text = source("gcode/canonical/translate.rs");
    let from = text
        .find("\nfn laser(")
        .unwrap_or_else(|| panic!("fn laser not found"));
    let body = &text[from + 1..];
    let end = body[1..].find("\nfn ").map_or(body.len(), |i| i + 1);
    assert_eq!(words_in_literals(&body[..end]), Vec::<String>::new());
}

#[test]
fn the_guard_sees_a_dialect_word() {
    assert_eq!(
        words_in_literals(r#"self.line("M5"); x("G1 X"); y("$H")"#),
        ["M5", "$H"]
    );
}

/// The Air pump's own words, stated exceptions: `M67` (analog drive) and the `G4` dwell before a marker. Only the row
/// refusal keeps them out of a `FluidNC`, Smoothie or Marlin file (ADR zy8h decision 3).
const PUMP_WORDS: [&str; 2] = ["M67", "G4"];

#[test]
fn the_air_pump_holds_no_dialect_word_but_its_stated_ones() {
    let text = source("laser/addon.rs");
    let code = text.split("#[cfg(test)]").next().unwrap_or_default();
    let found: Vec<String> = words_in_literals(code)
        .into_iter()
        .filter(|w| !PUMP_WORDS.iter().any(|p| w.starts_with(p)))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}
