//! The scene the decoder test draws: a code's parts with their inks over the ground, in the frame of
//! the object (millimetres, the symbol's centre at the origin, y down), plus the numbers the
//! raster needs. It is plain data that crosses to the scan worker as JSON (ADR 0108 amendment A3,
//! A4 step 1); the host builds it, nothing here reads a document.

use curvyo_document_core::{Affine, Color, GeneratedRecord};
use serde::{Deserialize, Serialize};

use crate::qr::schema as qr_schema;
use crate::values::Values;

/// How many entries the ramp of a gradient ink has (`t` from 0 to 1 in equal steps).
pub const RAMP_LEN: usize = 256;

/// What paints a layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Ink {
    /// One colour.
    Solid(Color),
    /// A gradient, sampled once into a ramp so the worker needs no gradient model.
    Gradient(GradientInk),
}

/// A gradient ink: the colours at `t = i / (RAMP_LEN - 1)`, already over the ground, and the map from
/// the frame of the scene into gradient space.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradientInk {
    /// From the scene's frame (millimetres) into gradient space (`u`, `v`).
    pub map: Affine,
    /// Whether `t` is the length of `(u, v)` rather than `u`.
    pub radial: bool,
    /// [`RAMP_LEN`] colours.
    pub ramp: Vec<Color>,
}

/// What a layer is in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// Under the code: the Background part. The growth condition leaves it alone.
    Ground,
    /// The code itself: modules and finders.
    Ink,
}

/// One painted part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// The part's role.
    pub role: Role,
    /// Its subpaths as the record stores them: `2 + 6n` numbers each (start, then `c1 c2 to` per
    /// cubic), closed, in millimetres.
    pub paths: Vec<Vec<f64>>,
    /// What paints it.
    pub ink: Ink,
}

/// The picture to render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanScene {
    /// One module in millimetres.
    pub module_mm: f64,
    /// The symbol's width in modules.
    pub width: u32,
    /// The quiet zone in modules.
    pub quiet: u32,
    /// What lies around the code: the document background, else white.
    pub ground: Color,
    /// The layers in paint order.
    pub layers: Vec<Layer>,
}

/// The scene of the QR code whose record is `record`: the Background part, the modules (in `code`
/// ink) and the Finder part, in the record's order. `None` for a record without parts or a kind
/// other than QR.
#[must_use]
pub fn scene_of(record: &GeneratedRecord, code: &Ink, ground: Color) -> Option<ScanScene> {
    if record.parts.is_empty() || !record.kind.ends_with("/qr") {
        return None;
    }
    let schema: Vec<_> = qr_schema::groups()
        .into_iter()
        .flat_map(|group| group.params)
        .collect();
    let values = Values::read(&schema, &record.params);
    let layers = record
        .parts
        .iter()
        .enumerate()
        .map(|(at, paths)| {
            let key = record.part_keys.get(at).map_or("code", String::as_str);
            let paint = record.part_paints.get(key);
            match (key, paint) {
                ("background", Some(paint)) => Layer {
                    role: Role::Ground,
                    paths: paths.clone(),
                    ink: Ink::Solid(paint.fill),
                },
                (_, Some(paint)) => Layer {
                    role: Role::Ink,
                    paths: paths.clone(),
                    ink: Ink::Solid(paint.fill),
                },
                (_, None) => Layer {
                    role: Role::Ink,
                    paths: paths.clone(),
                    ink: code.clone(),
                },
            }
        })
        .collect();
    let module_mm = values.mm("module_size");
    let quiet = values.count("quiet_zone");
    // Width is derived from the module size: `module x (symbol + 2 x quiet)` (`qr::resolve_size`).
    let total = (values.mm("width") / module_mm).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = (total - 2.0 * f64::from(quiet)).clamp(0.0, 1000.0) as u32;
    Some(ScanScene {
        module_mm,
        width,
        quiet,
        ground,
        layers,
    })
}

/// The anchor points of the code's own ink, in the frame of the scene (millimetres): the end of
/// every segment of the part that is painted in the object's ink (the modules and, without a Finder
/// colour, the finders). They lie on the edge of an ink module, so a gradient read there is the
/// gradient where the ink is; the static contrast check takes its worst module from them.
#[must_use]
pub fn ink_anchors(record: &GeneratedRecord) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for (at, paths) in record.parts.iter().enumerate() {
        let key = record.part_keys.get(at).map_or("code", String::as_str);
        if record.part_paints.contains_key(key) {
            continue;
        }
        for numbers in paths {
            if numbers.len() >= 2 {
                points.push((numbers[0], numbers[1]));
            }
            for cubic in numbers.get(2..).unwrap_or_default().as_chunks::<6>().0 {
                points.push((cubic[4], cubic[5]));
            }
        }
    }
    points
}
