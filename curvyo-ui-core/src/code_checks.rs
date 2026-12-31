//! The three statements of the Checks group of a QR code, never merged into one verdict
//! (`specs/0170-qr-studio` criteria 51 and 54 to 58, ADR 0108 amendment A5 and A6): Encoding valid
//! (the generator's last result and the static rules of the code as stored), Decoder test (the last
//! report while it still describes the code) and Fit for the chosen manufacturing. Pure: the
//! session hands in the facts, this words them. No sentence quotes a value of the content.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_codes_core::scan::{Conditions, DecoderReport, FeatureSizes, Ink, SymbolFacts, Verdict};
use curvyo_document_core::{Color, GeneratedRecord};
use serde::Serialize;

use crate::code_scan_input::GroundSource;
use crate::instance_view::InstanceView;

/// How far over the tool a feature must be to pass without a warning (criterion 58).
const TOOL_MARGIN: f64 = 1.2;

/// The state of one statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    /// Not run yet, or the code changed since.
    NotRun,
    /// Nothing found.
    Passed,
    /// Something to look at.
    Warning,
    /// Something that fails.
    Failed,
    /// Cannot be said here.
    NotAvailable,
}

/// One sentence under a statement: a stable id for tests and the sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WhyLine {
    /// What the line is about (`quiet_zone`, `contrast`, ...).
    pub id: &'static str,
    /// The sentence.
    pub text: String,
}

/// A state and the lines that explain it, the one that decides first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Statement {
    /// The state.
    pub state: CheckState,
    /// The lines.
    pub why: Vec<WhyLine>,
}

/// What the code sits on, for the manufacturing statement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// A drawing or sketch page.
    Drawing,
    /// A laser, plotter or embroidery page.
    Machine,
    /// A CNC page: the largest tool diameter of the operations the code runs with, `None` when it
    /// runs with none.
    Cnc {
        /// The diameter in millimetres.
        tool_mm: Option<f64>,
    },
}

/// What the decoder test has to show.
#[derive(Debug, Clone, Copy)]
pub enum ScanState<'a> {
    /// No test ran in this session.
    NeverRun,
    /// A test ran and the code changed since.
    Stale,
    /// The last test describes the code as it is now.
    Current(&'a DecoderReport),
}

/// Everything the statements are made from.
#[derive(Debug, Clone, Copy)]
pub struct CodeFacts<'a> {
    /// The block's view: the generator's last result by its row problems.
    pub view: &'a InstanceView,
    /// The stored record.
    pub record: &'a GeneratedRecord,
    /// What the modules are painted in.
    pub ink: &'a Ink,
    /// Whether that is the object's fill; `false` for a code drawn as outlines only.
    pub filled: bool,
    /// The ground behind the code.
    pub ground: (Color, GroundSource),
    /// Where the code is.
    pub placement: Placement,
    /// The decoder test.
    pub scan: ScanState<'a>,
}

/// The Checks group of one code.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CodeChecks {
    /// Encoding valid.
    pub encoding: Statement,
    /// Decoder test.
    pub decoder: Statement,
    /// What the decoder read back, for the "Decoded text" disclosure; `None` unless it read a code.
    pub decoded: Option<String>,
    /// The decoded text with its secret hidden, for a Wi-Fi, payment or crypto code.
    pub decoded_masked: Option<String>,
    /// Fit for the chosen manufacturing.
    pub manufacturing: Statement,
    /// The conditions the next test runs under.
    pub conditions: Conditions,
}

pub(crate) fn line(id: &'static str, text: String) -> WhyLine {
    WhyLine { id, text }
}

/// `x` cut (not rounded) to `places` decimals, so a value that fails never reads as the limit.
pub(crate) fn floor_to(x: f64, places: i32) -> f64 {
    let scale = libm::pow(10f64, f64::from(places));
    (x * scale).floor() / scale
}

/// The conditions in the order of the pipeline as a phrase ("blur 2 px, rotation 15°"); empty for
/// none. Downsampling is the pixels per module the sentence names itself.
#[must_use]
pub fn conditions_phrase(c: Conditions) -> String {
    let mut parts = Vec::new();
    if c.rotation != 0 {
        parts.push(format!("rotation {}\u{b0}", c.rotation));
    }
    if c.tilt != 0 {
        parts.push(format!("tilt {}\u{b0}", c.tilt));
    }
    if c.growth != 0 {
        parts.push(format!("module growth {:+} %", c.growth));
    }
    if c.blur != 0 {
        parts.push(format!("blur {} px", c.blur));
    }
    if c.contrast_loss != 0 {
        parts.push(format!("contrast loss {} %", c.contrast_loss));
    }
    if c.noise != 0 {
        parts.push(format!("noise {}", c.noise));
    }
    parts.join(", ")
}

/// Decoder test: the last report while it describes the code, else Not run.
fn decoder(facts: &CodeFacts<'_>, content: &str) -> (Statement, Option<String>) {
    let report = match facts.scan {
        ScanState::NeverRun => {
            return (
                Statement {
                    state: CheckState::NotRun,
                    why: vec![line("not_run", "Press Run decoder test.".to_owned())],
                },
                None,
            );
        }
        ScanState::Stale => {
            return (
                Statement {
                    state: CheckState::NotRun,
                    why: vec![line(
                        "stale",
                        "The code changed since the last test.".to_owned(),
                    )],
                },
                None,
            );
        }
        ScanState::Current(report) => report,
    };
    let phrase = conditions_phrase(report.conditions);
    let with = if phrase.is_empty() {
        String::new()
    } else {
        format!(" with {phrase}")
    };
    let at = format!(
        "at {} pixels per module on {}{with}",
        report.pixels_per_module,
        match facts.ground.1 {
            GroundSource::Background => "the Background",
            GroundSource::Document => "the document background",
            GroundSource::White => "white",
        }
    );
    let mut why = Vec::new();
    let (state, decoded) = match &report.verdict {
        Verdict::Match => {
            why.push(line(
                "read",
                format!("Read back exactly by {} {at}.", report.decoder),
            ));
            (CheckState::Passed, Some(content.to_owned()))
        }
        Verdict::Other { bytes } => {
            why.push(line(
                "other",
                format!("{} read other bytes {at}.", report.decoder),
            ));
            (
                CheckState::Failed,
                Some(String::from_utf8_lossy(bytes).into_owned()),
            )
        }
        Verdict::Nothing => {
            why.push(line(
                "nothing",
                format!("No code found by {} {at}.", report.decoder),
            ));
            (CheckState::Failed, None)
        }
    };
    (Statement { state, why }, decoded)
}

/// Fit for the chosen manufacturing (criterion 58).
fn manufacturing(placement: Placement, features: FeatureSizes) -> Statement {
    match placement {
        Placement::Drawing => Statement {
            state: CheckState::NotAvailable,
            why: vec![line(
                "place",
                "Place the code on a machine page to check it.".to_owned(),
            )],
        },
        Placement::Machine => Statement {
            state: CheckState::NotAvailable,
            why: vec![line(
                "no_minimum",
                "No minimum size is stored for this material or machine".to_owned(),
            )],
        },
        Placement::Cnc { tool_mm: None } => Statement {
            state: CheckState::NotAvailable,
            why: vec![line(
                "no_operation",
                "Assign the code to an operation".to_owned(),
            )],
        },
        Placement::Cnc {
            tool_mm: Some(tool),
        } => {
            let smallest = features.smallest_mm();
            let state = if smallest < tool {
                CheckState::Failed
            } else if smallest < tool * TOOL_MARGIN {
                CheckState::Warning
            } else {
                CheckState::Passed
            };
            Statement {
                state,
                why: vec![line(
                    "tool",
                    format!(
                        "Smallest feature {:.2} mm (estimated) against a {:.2} mm tool",
                        floor_to(smallest, 2),
                        tool
                    ),
                )],
            }
        }
    }
}

/// The Checks group of the code `facts` describe, `conditions` being what the next test runs under.
#[must_use]
pub fn checks(facts: &CodeFacts<'_>, conditions: Conditions) -> CodeChecks {
    let symbol = SymbolFacts::of(&facts.record.params);
    let content = facts
        .record
        .params
        .get("content")
        .and_then(curvyo_extension_core::ParamValue::from_stored)
        .and_then(|value| value.text().map(str::to_owned))
        .unwrap_or_default();
    let (read_back, decoded) = decoder(facts, &content);
    let sensitive = crate::content_problems::is_sensitive(&facts.record.params);
    let decoded_masked = decoded.as_deref().filter(|_| sensitive).map(|text| {
        curvyo_codes_core::content::mask_secret(text)
            .unwrap_or_else(|| "\u{2022}\u{2022}\u{2022}".to_owned())
    });
    CodeChecks {
        encoding: crate::code_static_checks::encoding(facts, &symbol),
        decoder: read_back,
        decoded: decoded.filter(|_| !sensitive),
        decoded_masked,
        manufacturing: manufacturing(facts.placement, symbol.features),
        conditions,
    }
}
