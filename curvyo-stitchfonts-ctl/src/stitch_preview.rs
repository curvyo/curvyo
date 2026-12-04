//! The stitch preview of a catalogue font (`specs/0160-embroidery` criterion 177, `adrs.md`
//! EM67): the sample line sewn in the font's own stitches by the embroidery crate, fitted into
//! 1200 x 300 pixels, one dark thread on white, as an 8-bit grey PNG.

use curvyo_document_core::Point;
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ItemSewing, Lettering, Mm as StitchMm, OpKind,
    PatternInput, PlanItem, SewingOrder, StitchElement, StitchPart, StitchText, item_stitches,
    stitch_paths,
};
use curvyo_text_core::{Face, LayoutOptions, Mm, StitchElementKind, layout};

use crate::raster::{Grey, draw};

/// The picture's size in pixels.
pub const SIZE: (usize, usize) = (1200, 300);
/// The margin around the stitches, in pixels.
const MARGIN: f64 = 24.0;
/// The thread's grey (`#202020`).
const INK: u8 = 0x20;
/// The drawn thread width at the font's own size, in mm.
const THREAD_MM: f64 = 0.4;

/// `line` laid out in the stitch font `face` at its own size (`cap_mm` cap height), each glyph's
/// elements placed in page mm.
fn stitch_text(face: &Face, line: &str, cap_mm: f64) -> StitchText {
    let Ok(laid) = layout(face, line, Mm(cap_mm), &LayoutOptions::default()) else {
        return StitchText::default();
    };
    let letters = laid
        .glyph_frames()
        .into_iter()
        .filter_map(|(glyph, frame)| {
            let glyph = face.stitch_glyph(glyph)?;
            Some(
                glyph
                    .elements
                    .iter()
                    .map(|element| StitchElement {
                        part: match element.kind {
                            StitchElementKind::Satin => StitchPart::Satin,
                            StitchElementKind::Fill => StitchPart::Fill,
                            StitchElementKind::Run => StitchPart::Run,
                        },
                        paths: stitch_paths(&(frame * element.path.clone())),
                        params: element.params.clone(),
                        commands: element
                            .commands
                            .iter()
                            .map(|c| (c.name.clone(), frame * c.at))
                            .collect(),
                    })
                    .collect(),
            )
        })
        .collect();
    StitchText { letters }
}

/// The needle points of `line` sewn in the font's own stitches with the default operation, in
/// mm, y up; one list per run (jumps and trims are between runs, not drawn).
#[must_use]
pub fn sewn_runs(face: &Face, line: &str, cap_mm: f64) -> Vec<Vec<(f64, f64)>> {
    let item = PlanItem {
        outlines: Vec::new(),
        stroke_width: StitchMm::saturating(0.0),
        width_points: Vec::new(),
        stacking: 0,
        guide: None,
        centre: None,
        sewing: ItemSewing::default(),
        lettering: Some(Lettering {
            letters: Vec::new(),
            single_line: false,
            stitch: Some(stitch_text(face, line, cap_mm)),
        }),
    };
    let stitches = item_stitches(
        (
            OpKind::Running,
            EmbroiderySettings::default(),
            &PatternInput::default(),
        ),
        SewingOrder::default(),
        &item,
        Point { x: 0.0, y: 0.0 },
        DST_MAX_STITCH,
    );
    stitches
        .runs
        .iter()
        .map(|run| run.iter().map(|p| (p.x.mm(), p.y.mm())).collect())
        .collect()
}

/// `runs` (mm, y up) fitted into [`SIZE`] with [`MARGIN`], y down, and the pixels per mm.
fn fitted(runs: &[Vec<(f64, f64)>]) -> (Vec<Vec<(f64, f64)>>, f64) {
    let points = || runs.iter().flatten();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in points() {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 > x1 {
        return (Vec::new(), 1.0);
    }
    // invariant: SIZE's sides are small whole numbers, exact in f64.
    #[allow(clippy::cast_precision_loss)]
    let (w, h) = (SIZE.0 as f64 - 2.0 * MARGIN, SIZE.1 as f64 - 2.0 * MARGIN);
    let scale = (w / (x1 - x0).max(1e-9)).min(h / (y1 - y0).max(1e-9));
    #[allow(clippy::cast_precision_loss)]
    let (ox, oy) = (
        (SIZE.0 as f64 - (x1 - x0) * scale) / 2.0,
        (SIZE.1 as f64 - (y1 - y0) * scale) / 2.0,
    );
    let placed = runs
        .iter()
        .map(|run| {
            run.iter()
                .map(|&(x, y)| (ox + (x - x0) * scale, oy + (y1 - y) * scale))
                .collect()
        })
        .collect();
    (placed, scale)
}

/// The grey picture of `runs`.
#[must_use]
pub fn picture(runs: &[Vec<(f64, f64)>]) -> Grey {
    let (placed, scale) = fitted(runs);
    draw(&placed, SIZE, (THREAD_MM * scale).max(1.0), INK)
}

/// `grey` as an 8-bit grey PNG with a fixed filter and compression.
///
/// # Panics
/// Never: the header and data match the picture's own size.
#[must_use]
pub fn png_bytes(grey: &Grey) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let (w, h) = (
            u32::try_from(grey.width).unwrap_or(0),
            u32::try_from(grey.height).unwrap_or(0),
        );
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        encoder.set_filter(png::Filter::Paeth);
        // invariant: the header and data match the picture's own size, so writing to a Vec
        // cannot fail.
        #[allow(clippy::expect_used)]
        let mut writer = encoder.write_header().expect("PNG header");
        #[allow(clippy::expect_used)]
        writer.write_image_data(&grey.pixels).expect("PNG data");
    }
    out
}
