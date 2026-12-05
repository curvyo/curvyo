//! The scan checks of a QR code (`specs/0170-qr-studio` slice 4, ADR 0108 amendment 2026-12-04): the
//! scene a decoder test draws, the simulated conditions, the decoder, the contrast ratio and the size
//! of a code's smallest features. Pure functions of plain data: no clock, no randomness beyond the
//! fixed seed, no I/O, nothing sent anywhere.

pub mod conditions;
pub mod contrast;
pub mod decode;
mod features;
mod noise;
mod raster;
pub mod scene;

pub use conditions::Conditions;
pub use contrast::{contrast_ratio, grey_of, luminance};
pub use decode::{DECODER, DecoderReport, ScanRequest, Verdict, bitmap, decode_grey, run};
pub use features::{FeatureSizes, LogoShare, SymbolFacts};
pub use scene::{GradientInk, Ink, Layer, RAMP_LEN, Role, ScanScene, ink_anchors, scene_of};
