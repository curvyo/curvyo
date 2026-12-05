//! Reads the bitmap of a scene with the pinned independent decoder and says what it found: the
//! decoder test of criterion 52 (ADR 0108 amendment A4 step 5).

use serde::{Deserialize, Serialize};

use super::conditions::{self, Conditions};
use super::raster;
use super::scene::ScanScene;

/// The decoder's name and version as the report states them; a test holds it equal to the
/// `Cargo.lock` entry of `rqrr`.
pub const DECODER: &str = "rqrr 0.11.0";

/// A decoder test to run: the scene, the text the code must read back as and the conditions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanRequest {
    /// What is drawn.
    pub scene: ScanScene,
    /// The payload the code carries (S1: it never leaves the app).
    pub expected: String,
    /// The simulated conditions.
    pub conditions: Conditions,
}

/// What the decoder read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// Exactly the payload.
    Match,
    /// A code was read, with other bytes.
    Other {
        /// The bytes that were read.
        bytes: Vec<u8>,
    },
    /// No code was found, or its error correction failed.
    Nothing,
}

/// The result of one decoder test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecoderReport {
    /// The decoder and its version.
    pub decoder: String,
    /// The pixels per module the decoder saw.
    pub pixels_per_module: u32,
    /// The conditions the test ran under, within their limits.
    pub conditions: Conditions,
    /// What was read.
    pub verdict: Verdict,
}

/// The first grid of the greyscale bitmap `pixels` (`width` x `height`, row by row), decoded to bytes;
/// `None` when no grid is found or its error correction fails.
#[must_use]
pub fn decode_grey(width: usize, height: usize, pixels: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || pixels.len() < width * height {
        return None;
    }
    let mut image =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| pixels[y * width + x]);
    let grids = image.detect_grids();
    let grid = grids.first()?;
    let mut bytes = Vec::new();
    grid.decode_to(&mut bytes).ok()?;
    Some(bytes)
}

/// Runs the decoder test: draws the scene under the conditions and reads it back.
#[must_use]
pub fn run(request: &ScanRequest) -> DecoderReport {
    let conditions = request.conditions.clamped();
    let mut image = raster::render(&request.scene, conditions);
    conditions::apply(&mut image, conditions);
    let verdict = match decode_grey(image.w, image.h, &image.grey) {
        Some(bytes) if bytes == request.expected.as_bytes() => Verdict::Match,
        Some(bytes) => Verdict::Other { bytes },
        None => Verdict::Nothing,
    };
    DecoderReport {
        decoder: DECODER.to_owned(),
        pixels_per_module: conditions.pixels_per_module(),
        conditions,
        verdict,
    }
}

/// The greyscale bitmap the decoder test would read, for the golden tests of the conditions:
/// `(width, height, pixels)`.
#[must_use]
pub fn bitmap(scene: &ScanScene, conditions: Conditions) -> (usize, usize, Vec<u8>) {
    let conditions = conditions.clamped();
    let mut image = raster::render(scene, conditions);
    conditions::apply(&mut image, conditions);
    (image.w, image.h, image.grey)
}
