//! Turns a grey line raster into the shipped recogniser's line crop (ADR 0095 W3, W5).

use vectrace::ocr::LineCrop;

use super::render::GreyLine;

/// `grey` as a `PaddleOCR` line crop: each grey value three times, its own pixel rectangle as the
/// level quad, no padding (the turned read reads the same crop backwards).
#[must_use]
pub fn paddle_crop(grey: &GreyLine) -> LineCrop {
    // invariant: raster sizes are at most a few thousand px, exact in `f32`.
    #[allow(clippy::cast_precision_loss)]
    let (w, h) = (grey.width as f32, grey.height as f32);
    LineCrop {
        quad: [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
        width: grey.width,
        pad: [0, 0],
        rgb: grey
            .pixels
            .iter()
            .flat_map(|&g| [f32::from(g); 3])
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_grey_value_is_one_rgb_sample_and_the_quad_is_the_raster() {
        let grey = GreyLine {
            width: 2,
            height: 1,
            pixels: vec![0, 255],
        };
        let crop = paddle_crop(&grey);
        assert_eq!(crop.rgb, vec![0.0, 0.0, 0.0, 255.0, 255.0, 255.0]);
        assert_eq!(crop.quad[2], [2.0, 1.0]);
        assert_eq!(crop.pad, [0, 0]);
        assert_eq!(crop.width, 2);
    }
}
