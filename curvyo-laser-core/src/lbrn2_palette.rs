//! `LightBurn`'s layer colours (criterion 9): the 30 entries of its palette by layer index
//! (Proposal: the values as `LightBurn` shows them, to verify against a file).

use curvyo_document_core::Color;

/// The palette, index 0 first.
const PALETTE: [(u8, u8, u8); 30] = [
    (0, 0, 0),
    (0, 0, 255),
    (255, 0, 0),
    (0, 224, 0),
    (208, 208, 0),
    (255, 128, 0),
    (0, 224, 224),
    (255, 0, 255),
    (180, 180, 180),
    (0, 0, 160),
    (160, 0, 0),
    (0, 160, 0),
    (160, 160, 0),
    (192, 128, 0),
    (0, 160, 255),
    (160, 0, 160),
    (128, 128, 128),
    (128, 128, 255),
    (255, 128, 128),
    (128, 255, 128),
    (255, 255, 128),
    (255, 192, 128),
    (128, 255, 255),
    (255, 128, 255),
    (64, 64, 64),
    (64, 64, 255),
    (255, 64, 64),
    (64, 160, 64),
    (160, 160, 64),
    (160, 96, 64),
];

/// The colour of the layer `index`; an index past the palette repeats it.
#[must_use]
pub fn layer_colour(index: u8) -> Color {
    let (r, g, b) = PALETTE[usize::from(index) % PALETTE.len()];
    Color { r, g, b }
}
