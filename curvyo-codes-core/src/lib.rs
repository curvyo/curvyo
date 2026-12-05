//! The codes extension (ADR 0091, `specs/0144-qr-and-barcodes`): a QR code, a Data Matrix or a
//! barcode as a live generated object, a pure function from a text and style parameters to closed outlines in millimetres.
//!
//! [`encode`] (text to module grid) and [`style`] (grid to outlines) are separate public
//! functions. No clock, no randomness, no I/O; the content never appears in a log or a message.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod batch;
pub mod clear_area;
pub mod content;
mod datamatrix;
mod finder;
mod grid;
pub mod linear;
mod manifest;
mod paint;
mod qr;
mod rows;
pub mod scan;
mod shapes;
mod style;
mod trace;
mod values;

use curvyo_extension_core::{Extension, GenerateRequest, Generated, Manifest};

pub use datamatrix::{encode_data_matrix, style_data_matrix};
pub use finder::FinderShape;
pub use grid::ModuleGrid;
pub use linear::Symbology;
pub use manifest::{DATA_MATRIX, FAMILY, PROCESS_ID, QR, manifest};
pub use qr::{EcLevel, EncodeError, encode, encode_at, version_for};
pub use style::{ModuleShape, Style, style};

/// The QR code `request` names with every symbol forced to `version` (1 to 40): what a series draws
/// under Largest version (ADR 0111 decision 9). The content must fit `version`, else no parts.
#[must_use]
pub fn generate_qr_at(request: &GenerateRequest<'_>, version: u8) -> Generated {
    qr::generate_with(request, Some(version))
}

/// The codes as a compiled-in extension.
#[derive(Debug, Clone, Copy)]
pub struct Codes;

/// The one value the registry holds (`curvyo-ui-core/src/extensions.rs`).
pub static CODES: Codes = Codes;

impl Extension for Codes {
    fn manifest(&self) -> Manifest {
        manifest()
    }

    fn generate(&self, request: &GenerateRequest<'_>) -> Option<Generated> {
        match request.kind {
            QR => Some(qr::generate(request)),
            DATA_MATRIX => Some(datamatrix::generate(request)),
            other => Symbology::from_id(other)
                .map(|symbology| linear::generate::generate(request, symbology)),
        }
    }
}
