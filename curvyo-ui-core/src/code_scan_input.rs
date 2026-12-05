//! What the scan checks of a QR code are fed with, from the document: the ink its modules are painted
//! in (a colour, or the object's gradient sampled into a ramp), the ground behind it and the scan
//! request the worker runs (`specs/0170-qr-studio` criteria 52 and 55, ADR 0108 amendment A4 step 1).

use curvyo_codes_core::scan::{
    Conditions, GradientInk, Ink, RAMP_LEN, ScanRequest, ScanScene, scene_of,
};
use curvyo_document_core::{Affine, Color, Fill, GeneratedRecord, PlacedGradient, Stroke};
use curvyo_extension_core::ParamValue;

/// What lies behind a code, which the statements name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundSource {
    /// The code's own Background part.
    Background,
    /// The document background.
    Document,
    /// White: nothing is behind the code.
    White,
}

/// The ground behind the code `record` and where it comes from: the Background part, else the
/// document background (`None` when it paints nothing), else white.
#[must_use]
pub fn ground_of(record: &GeneratedRecord, document: Option<Color>) -> (Color, GroundSource) {
    if let Some(paint) = record.part_paints.get("background") {
        (paint.fill, GroundSource::Background)
    } else if let Some(colour) = document {
        (colour, GroundSource::Document)
    } else {
        (Color::WHITE, GroundSource::White)
    }
}

/// `ink` laid over `ground` at `alpha` (0 to 255), channel by channel, rounded half up.
fn over(ink: [u8; 3], alpha: u8, ground: Color) -> Color {
    let mix = |i: u8, g: u8| {
        let (a, i, g) = (u32::from(alpha), u32::from(i), u32::from(g));
        u8::try_from((i * a + g * (255 - a) + 127) / 255).unwrap_or(255)
    };
    Color {
        r: mix(ink[0], ground.r),
        g: mix(ink[1], ground.g),
        b: mix(ink[2], ground.b),
    }
}

/// The ink of the code's modules and whether it is the object's fill: the fill (a gradient as a
/// ramp placed by `placed` in the frame `frame`, else the solid colour at its opacity), over
/// `ground`. A code without a fill is drawn as outlines; the test fills its modules in the
/// outline's colour (`false`), and with neither paints nothing, so its ink is the ground.
#[must_use]
pub fn ink_of(
    fill: &Fill,
    stroke: &Stroke,
    placed: Option<&PlacedGradient>,
    frame: Affine,
    ground: Color,
) -> (Ink, bool) {
    if !fill.enabled {
        let ink = if stroke.enabled {
            let alpha = opacity_byte(stroke.opacity.get());
            Ink::Solid(over(
                [stroke.color.r, stroke.color.g, stroke.color.b],
                alpha,
                ground,
            ))
        } else {
            Ink::Solid(ground)
        };
        return (ink, false);
    }
    (filled_ink(fill, placed, frame, ground), true)
}

/// `opacity` (0 to 1) as an alpha byte.
fn opacity_byte(opacity: f64) -> u8 {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round();
    // invariant: clamped to `0..=255` above.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = alpha as u8;
    byte
}

/// The ink of an enabled fill.
fn filled_ink(fill: &Fill, placed: Option<&PlacedGradient>, frame: Affine, ground: Color) -> Ink {
    if let Some(placed) = placed.filter(|_| fill.painted_gradient().is_some()) {
        #[allow(clippy::cast_precision_loss)]
        let last = (RAMP_LEN - 1) as f64;
        let ramp = (0..RAMP_LEN)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let c = placed.stops().colour_at(i as f64 / last);
                // The stops are premultiplied: what is left of the ground is `255 - a`.
                let behind = |g: u8| u32::from(g) * u32::from(255 - c.a);
                let channel = |p: u8, g: u8| {
                    u8::try_from((u32::from(p) * 255 + behind(g) + 127) / 255).unwrap_or(255)
                };
                Color {
                    r: channel(c.r, ground.r),
                    g: channel(c.g, ground.g),
                    b: channel(c.b, ground.b),
                }
            })
            .collect();
        return Ink::Gradient(GradientInk {
            map: placed.to_gradient().compose(frame),
            radial: placed.is_radial(),
            ramp,
        });
    }
    let alpha = opacity_byte(fill.opacity.get());
    Ink::Solid(over(
        [fill.color.r, fill.color.g, fill.color.b],
        alpha,
        ground,
    ))
}

/// The decoder test of the code `record`: its scene and the text it must read back; `None` for a
/// record without parts, of another kind or without a content text.
#[must_use]
pub fn request_of(
    record: &GeneratedRecord,
    ink: &Ink,
    ground: Color,
    conditions: Conditions,
) -> Option<ScanRequest> {
    let expected = record
        .params
        .get("content")
        .and_then(ParamValue::from_stored)?
        .text()?
        .to_owned();
    let scene: ScanScene = scene_of(record, ink, ground)?;
    Some(ScanRequest {
        scene,
        expected,
        conditions,
    })
}
