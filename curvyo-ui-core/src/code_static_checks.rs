//! The lines of Encoding valid: the generator's last result and the static rules of the code as
//! stored, each a sentence with a severity (`specs/0170-qr-studio` criteria 54 to 57, ADR 0108
//! amendment A6). The numbers are constants, never options; they are rules of thumb and the
//! sentences say so. No sentence quotes a value of the content.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_codes_core::scan::{Ink, SymbolFacts, contrast_ratio, ink_anchors};
use curvyo_document_core::{Color, Point};

use crate::code_checks::{CheckState, CodeFacts, Statement, WhyLine, floor_to, line};
use crate::code_scan_input::GroundSource;
use crate::content_problems::Tier;

/// The contrast ratio below which a code fails and below which it only warns (criterion 55).
const CONTRAST_FAIL: f64 = 3.0;
const CONTRAST_WARN: f64 = 4.5;
/// The module sizes in millimetres below which a code warns and fails (criterion 56).
const MODULE_WARN_MM: f64 = 0.25;
const MODULE_FAIL_MM: f64 = 0.15;
/// The quiet zone the QR standard asks for, in modules (criterion 54).
const QUIET_STANDARD: u32 = 4;

/// The lines found, by how much they weigh.
#[derive(Default)]
struct Findings {
    failed: Vec<WhyLine>,
    warned: Vec<WhyLine>,
    info: Vec<WhyLine>,
}

pub(crate) fn ground_name(source: GroundSource) -> &'static str {
    match source {
        GroundSource::Background => "the Background",
        GroundSource::Document => "the document background",
        GroundSource::White => "white (no background)",
    }
}

/// The worst contrast ratio of the code's modules against `ground`, and whether it is a gradient's
/// worst module: a solid ink has the one ratio, a gradient is read at every module's centre.
fn module_contrast(ink: &Ink, centres: &[(f64, f64)], ground: Color) -> (f64, bool) {
    match ink {
        Ink::Solid(colour) => (contrast_ratio(*colour, ground), false),
        Ink::Gradient(gradient) => {
            let ratios: Vec<f64> = gradient
                .ramp
                .iter()
                .map(|colour| contrast_ratio(*colour, ground))
                .collect();
            let last = ratios.len().saturating_sub(1);
            let worst = centres
                .iter()
                .map(|&(x, y)| {
                    let q = gradient.map.apply_point(Point::new(x, y));
                    let t = if gradient.radial {
                        libm::hypot(q.x, q.y)
                    } else {
                        q.x
                    };
                    #[allow(clippy::cast_precision_loss)]
                    let at = if t.is_nan() {
                        0.0
                    } else {
                        t.clamp(0.0, 1.0) * last as f64
                    };
                    // invariant: `at` is in `0..=last`.
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let index = (at + 0.5).floor() as usize;
                    ratios.get(index).copied().unwrap_or(1.0)
                })
                .reduce(f64::min);
            (worst.unwrap_or(1.0), true)
        }
    }
}

/// The generator's last result (criterion 51): Failed with the field's sentence when it refused,
/// Warning when it built with notes.
fn generator(facts: &CodeFacts<'_>, found: &mut Findings) {
    let rows = &facts.view.rows;
    let first_error = rows
        .iter()
        .filter(|row| row.problem_tier == Some(Tier::Error))
        .find_map(|row| row.problem.as_deref());
    let notes = rows
        .iter()
        .filter(|row| row.problem_tier == Some(Tier::Warning))
        .count();
    if let Some(sentence) = first_error {
        found.failed.push(line(
            "generator",
            format!(
                "The content cannot be encoded: {}.",
                sentence.trim_end_matches('.')
            ),
        ));
    } else if facts.record.parts.is_empty() {
        found.failed.push(line(
            "generator",
            "The content cannot be encoded.".to_owned(),
        ));
    } else if notes > 0 {
        let plural = if notes == 1 { "" } else { "s" };
        found.warned.push(line(
            "generator",
            format!("Built with {notes} warning{plural} in the content."),
        ));
    }
}

/// The quiet zone (criterion 54).
fn quiet_zone(symbol: &SymbolFacts, source: GroundSource, found: &mut Findings) {
    if symbol.quiet == 0 {
        found
            .failed
            .push(line("quiet_zone", "No quiet zone".to_owned()));
    } else if symbol.quiet < QUIET_STANDARD {
        found.warned.push(line(
            "quiet_zone",
            format!(
                "Quiet zone is {} modules; {QUIET_STANDARD} is the QR standard",
                symbol.quiet
            ),
        ));
    }
    if source != GroundSource::Background && !symbol.inverted {
        found.info.push(line(
            "quiet_zone_around",
            "The result depends on what is around the code; other objects are not checked."
                .to_owned(),
        ));
    }
}

/// The contrast of the modules and of the Finder part against the ground (criterion 55); the
/// phrase "Contrast 21 : 1 on the document background" for the Passed line.
fn contrast(facts: &CodeFacts<'_>, symbol: &SymbolFacts, found: &mut Findings) -> String {
    let (ground, source) = facts.ground;
    let (modules, gradient) = module_contrast(facts.ink, &ink_anchors(facts.record), ground);
    let finder = facts
        .record
        .part_paints
        .get("finder")
        .map(|paint| contrast_ratio(paint.fill, ground));
    let ratio = finder.map_or(modules, |f| f.min(modules));
    let shown = floor_to(ratio, 1);
    let worst = if gradient && finder.is_none_or(|f| f >= modules) {
        " at its worst module"
    } else {
        ""
    };
    let name = ground_name(source);
    if ratio < CONTRAST_FAIL {
        found.failed.push(line(
            "contrast",
            format!("Contrast {shown} : 1{worst} on {name}, at least {CONTRAST_FAIL} : 1 needed"),
        ));
    } else if ratio < CONTRAST_WARN {
        found.warned.push(line(
            "contrast",
            format!("Contrast {shown} : 1{worst} on {name}, {CONTRAST_WARN} : 1 recommended"),
        ));
    }
    if !facts.filled {
        found.info.push(line(
            "no_fill",
            "The code has no fill; the test fills its modules in the line colour.".to_owned(),
        ));
    }
    if symbol.inverted {
        found.info.push(line(
            "inverted",
            "Not every scanner reads inverted codes".to_owned(),
        ));
    }
    format!("Contrast {shown} : 1{worst} on {name}.")
}

/// The module size in millimetres (criterion 56) and the logo's share of the error correction
/// budget (criterion 57).
fn size_and_logo(symbol: &SymbolFacts, found: &mut Findings) {
    let small = format!(
        "Modules {:.2} mm: small modules need a sharp process; test on the real material",
        floor_to(symbol.module_mm, 2)
    );
    if symbol.module_mm < MODULE_FAIL_MM {
        found.failed.push(line("module_size", small));
    } else if symbol.module_mm < MODULE_WARN_MM {
        found.warned.push(line("module_size", small));
    }
    if let Some(logo) = symbol
        .logo_share()
        .filter(|l| l.budget > 0 && l.cleared * 2 > l.budget)
    {
        let share = logo.cleared * 100 / logo.budget;
        let used = if share >= 100 {
            "all of".to_owned()
        } else {
            format!("{share} % of")
        };
        found.warned.push(line(
            "logo",
            format!(
                "The logo area uses {used} what error correction {} can recover. High error correction does not guarantee a read",
                logo.level.letter()
            ),
        ));
    }
}

/// Encoding valid: the worst line decides the state; a code without a finding says what was checked.
pub(crate) fn encoding(facts: &CodeFacts<'_>, symbol: &SymbolFacts) -> Statement {
    let mut found = Findings::default();
    generator(facts, &mut found);
    quiet_zone(symbol, facts.ground.1, &mut found);
    let checked = contrast(facts, symbol, &mut found);
    size_and_logo(symbol, &mut found);
    let state = if !found.failed.is_empty() {
        CheckState::Failed
    } else if !found.warned.is_empty() {
        CheckState::Warning
    } else {
        CheckState::Passed
    };
    let mut why = found.failed;
    why.extend(found.warned);
    if why.is_empty() {
        why.push(line(
            "checked",
            format!("Quiet zone {} modules. {checked}", symbol.quiet),
        ));
    }
    why.extend(found.info);
    Statement { state, why }
}
