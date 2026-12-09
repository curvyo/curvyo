//! The colour the eyedropper takes from the drawing
//! (`specs/0017-style-panel-rework` criteria 24 and 25, `adrs.md` decision 3;
//! `specs/0040-document-background` criteria 28 to 34): the stored colour, with
//! its alpha, of the topmost object whose painted stroke or painted fill is under
//! the point, else the document background where the point is on the document.

use std::sync::Arc;

use curvyo_document_core::{
    BackgroundPaint, Color, DocumentBackground, DocumentSize, ImageSnapshot, ObjectSnapshot,
    Opacity, PlacedGradient, Point, Tolerance, visible_rect,
};
use curvyo_image_core::WorkingImage;

use crate::hit_test_object::{distance_to_object_with_artwork, fills_point_with_artwork};

/// Which paint of an object a colour came from, or goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintTarget {
    /// The stroke.
    Stroke,
    /// The fill.
    Fill,
    /// The document background: the source of a pick over the empty document,
    /// and the target of the Background block's eyedropper.
    Background,
    /// Stop `n` of the edited gradients (`specs/0124-gradient-fill` criterion 3): only a
    /// target, never the source of a pick.
    GradientStop(usize),
    /// The `n`-th colour row of the Generator block's kind (`specs/0151-generator-ui-polish`
    /// slice 4): only a target, never the source of a pick.
    GeneratedColour(usize),
    /// The active palette (`specs/0022-color-management` R4): only a target, never the source of
    /// a pick; the colour becomes its last entry and no object changes.
    Palette,
}

impl PaintTarget {
    /// The target named by the host (`"stroke"`, `"fill"`, `"background"`, `"stop-<n>"`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "stroke" => Some(Self::Stroke),
            "fill" => Some(Self::Fill),
            "background" => Some(Self::Background),
            "palette" => Some(Self::Palette),
            _ if name.starts_with("generated-") => name
                .strip_prefix("generated-")
                .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|n| n.parse().ok())
                .map(Self::GeneratedColour),
            _ => name
                .strip_prefix("stop-")
                .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|n| n.parse().ok())
                .map(Self::GradientStop),
        }
    }

    /// The word that starts the status sentence after a pick ("Background color set to ...").
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Stroke => "Stroke",
            Self::Fill => "Fill",
            Self::Background => "Background",
            Self::GradientStop(_) => "Gradient stop",
            Self::GeneratedColour(_) => "Generator colour",
            Self::Palette => "Palette",
        }
    }

    /// The name the host reads.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Stroke => "stroke".to_owned(),
            Self::Fill => "fill".to_owned(),
            Self::Background => "background".to_owned(),
            Self::GradientStop(n) => format!("stop-{n}"),
            Self::GeneratedColour(n) => format!("generated-{n}"),
            Self::Palette => "palette".to_owned(),
        }
    }
}

/// The pixels an image object shows, handed in by the caller that holds the decoded pictures.
#[derive(Debug, Clone)]
pub struct ImagePixels {
    /// The decoded picture.
    pub picture: Arc<WorkingImage>,
    /// Whether `picture` is the image's drawn look, which is already cropped to the visible part
    /// of the frame; otherwise it is the whole imported picture.
    pub is_look: bool,
}

/// The decoded pixels of an image object, or `None` when they are not at hand.
pub type ImagePixelLookup<'a> = dyn Fn(&ImageSnapshot) -> Option<ImagePixels> + 'a;

/// A colour picked from the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickedColour {
    /// The red, green and blue as stored.
    pub color: Color,
    /// The alpha as stored.
    pub opacity: Opacity,
    /// The paint it came from.
    pub paint: PaintTarget,
}

/// The colour under `point`, or `None` where nothing is painted. `objects` is
/// in z-order, bottom to top. Topmost first: the first object whose stroke
/// paints (`enabled`, any opacity) and whose outline is within `tolerance` of
/// the point gives its stroke colour; else, if its fill paints and contains
/// the point, its fill colour; else the next object down. An object whose
/// paint is None is not pickable by that paint. Unlike the Select tool's rule
/// this is topmost-first, not nearest-outline.
///
/// Where no object is painted, a point on the document (`size`, edges included)
/// takes the stored colour of a Solid `background`, alpha included; a None
/// background and the pasteboard take nothing.
#[must_use]
pub fn pick_colour(
    objects: &[ObjectSnapshot],
    point: Point,
    tolerance: Tolerance,
    size: DocumentSize,
    background: DocumentBackground,
) -> Option<PickedColour> {
    pick_colour_with_artwork(
        objects,
        point,
        tolerance,
        size,
        background,
        &crate::variable_artwork::synchronous_artwork,
        &|_| None,
    )
}

/// Picks a colour using already-computed variable-stroke artwork and the decoded pixels of the
/// images (`images`): an image is picked at its displayed pixel, topmost first like any object;
/// a fully transparent pixel lets the object below show through.
#[must_use]
pub fn pick_colour_with_artwork(
    objects: &[ObjectSnapshot],
    point: Point,
    tolerance: Tolerance,
    size: DocumentSize,
    background: DocumentBackground,
    artwork: &crate::VariableArtworkLookup<'_>,
    images: &ImagePixelLookup<'_>,
) -> Option<PickedColour> {
    let from_objects = objects.iter().rev().find_map(|object| {
        if let ObjectSnapshot::Image(image) = object {
            return image_colour(image, point, images);
        }
        let style = object.style();
        if style.stroke.enabled
            && distance_to_object_with_artwork(object, point, tolerance, artwork).is_some()
        {
            return Some(PickedColour {
                color: style.stroke.color,
                opacity: style.stroke.opacity,
                paint: PaintTarget::Stroke,
            });
        }
        if !fills_point_with_artwork(object, point, artwork) {
            return None;
        }
        // A gradient fill shows the shade at the point, not the stored solid colour; where the
        // shade is fully transparent the object below shows through.
        if let Some(gradient) = style.fill.painted_gradient()
            && let Some(frame) = object.gradient_box()
        {
            return gradient_colour(&PlacedGradient::new(gradient, &frame), point);
        }
        Some(PickedColour {
            color: style.fill.color,
            opacity: style.fill.opacity,
            paint: PaintTarget::Fill,
        })
    });
    from_objects.or_else(|| {
        (background.paint == BackgroundPaint::Solid && size.contains(point)).then_some(
            PickedColour {
                color: background.color,
                opacity: background.opacity,
                paint: PaintTarget::Background,
            },
        )
    })
}

/// The colour a placed gradient shows at `point`, un-premultiplied, with its alpha; `None` where
/// the shade is fully transparent.
fn gradient_colour(placed: &PlacedGradient, point: Point) -> Option<PickedColour> {
    let shade = placed.colour_at(point);
    if shade.a == 0 {
        return None;
    }
    let straight = |channel: u8| {
        let value = (u32::from(channel) * 255 + u32::from(shade.a) / 2) / u32::from(shade.a);
        u8::try_from(value.min(255)).unwrap_or(u8::MAX)
    };
    Some(PickedColour {
        color: Color {
            r: straight(shade.r),
            g: straight(shade.g),
            b: straight(shade.b),
        },
        opacity: Opacity::new(f64::from(shade.a) / 255.0).ok()?,
        paint: PaintTarget::Fill,
    })
}

/// The displayed colour of `image` at `point`: the nearest pixel of the frame as drawn (placement
/// with flips and rotation, crop), its alpha times the image's own opacity. `None` outside the
/// frame, without pixels, or on a fully transparent pixel.
fn image_colour(
    image: &ImageSnapshot,
    point: Point,
    images: &ImagePixelLookup<'_>,
) -> Option<PickedColour> {
    let ImagePixels { picture, is_look } = images(image)?;
    let unit = image.placement.inverse()?.apply_point(point);
    let visible = visible_rect(&image.adjustments.steps);
    let inside = |value: f64, from: f64, extent: f64| {
        (from..=from + extent).contains(&value) && extent > 0.0
    };
    if !inside(unit.x, visible.left, visible.width) || !inside(unit.y, visible.top, visible.height)
    {
        return None;
    }
    // Where the point falls in the pixel grid: a look is the visible part only.
    let (tx, ty) = if is_look {
        (
            (unit.x - visible.left) / visible.width,
            (unit.y - visible.top) / visible.height,
        )
    } else {
        (unit.x, unit.y)
    };
    let pixel_at = |t: f64, size: u32| {
        // The value is clamped to the grid, so the cast cannot truncate or wrap.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (t * f64::from(size))
            .floor()
            .clamp(0.0, f64::from(size) - 1.0) as u32;
        index
    };
    let [red, green, blue, alpha_byte] =
        picture.pixel(pixel_at(tx, picture.width), pixel_at(ty, picture.height))?;
    if alpha_byte == 0 {
        return None;
    }
    let alpha = f64::from(alpha_byte) / 255.0 * image.shown_opacity.get();
    Some(PickedColour {
        color: Color {
            r: red,
            g: green,
            b: blue,
        },
        opacity: Opacity::new(alpha.clamp(0.0, 1.0)).ok()?,
        paint: PaintTarget::Fill,
    })
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Document, Length, NodeId, RectBounds, StyleEdit};

    use super::*;

    const TOL: f64 = 1.0;
    const PAGE: DocumentSize = DocumentSize::from_mm(100.0, 50.0);
    /// A None background: the tests of the objects see only the objects.
    const NO_BACKGROUND: DocumentBackground = DocumentBackground {
        paint: BackgroundPaint::None,
        ..DocumentBackground::DEFAULT
    };

    fn pick(objects: &[ObjectSnapshot], point: Point) -> Option<PickedColour> {
        pick_colour(objects, point, tol(), PAGE, NO_BACKGROUND)
    }

    fn tol() -> Tolerance {
        Tolerance::from_mm(TOL)
    }

    fn square(document: &Document, x: f64, size: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(size),
            height: Length::from_mm(size),
        })
    }

    fn objects(document: &Document) -> Vec<ObjectSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.object(id))
            .collect()
    }

    fn red() -> Color {
        Color { r: 255, g: 0, b: 0 }
    }

    fn blue() -> Color {
        Color { r: 0, g: 0, b: 255 }
    }

    fn style(document: &Document, id: NodeId, edits: &[StyleEdit]) {
        for edit in edits {
            document.edit_style(&[id], edit).unwrap();
        }
    }

    #[test]
    fn a_point_on_the_stroke_picks_the_stroke_and_inside_picks_the_fill() {
        let document = Document::new(1);
        let id = square(&document, 0.0, 20.0);
        style(
            &document,
            id,
            &[
                StyleEdit::StrokeColor(red()),
                StyleEdit::FillEnabled(true),
                StyleEdit::FillColor(blue()),
                StyleEdit::FillOpacity(Opacity::new(0.5).unwrap()),
            ],
        );
        let all = objects(&document);
        let on_edge = pick(&all, Point::new(0.2, 10.0)).unwrap();
        assert_eq!((on_edge.color, on_edge.paint), (red(), PaintTarget::Stroke));
        let inside = pick(&all, Point::new(10.0, 10.0)).unwrap();
        assert_eq!(inside.color, blue());
        assert_eq!(inside.opacity, Opacity::new(0.5).unwrap(), "with its alpha");
        assert_eq!(inside.paint, PaintTarget::Fill);
    }

    #[test]
    fn nothing_painted_gives_none() {
        let document = Document::new(1);
        let _ = square(&document, 0.0, 20.0);
        let all = objects(&document);
        // Inside an unfilled rectangle and far outside: no paint there.
        assert_eq!(pick(&all, Point::new(10.0, 10.0)), None);
        assert_eq!(pick(&all, Point::new(100.0, 100.0)), None);
        assert_eq!(pick(&[], Point::new(0.0, 0.0)), None);
    }

    #[test]
    fn a_paint_of_none_is_not_pickable_by_that_paint() {
        let document = Document::new(1);
        let id = square(&document, 0.0, 20.0);
        style(
            &document,
            id,
            &[StyleEdit::StrokeEnabled(false), StyleEdit::FillColor(red())],
        );
        let all = objects(&document);
        assert_eq!(pick(&all, Point::new(0.2, 10.0)), None);
    }

    #[test]
    fn the_topmost_painted_object_wins_and_a_hole_lets_the_one_below_through() {
        let document = Document::new(1);
        let below = square(&document, 0.0, 40.0);
        let above = square(&document, 10.0, 10.0);
        style(
            &document,
            below,
            &[StyleEdit::FillEnabled(true), StyleEdit::FillColor(blue())],
        );
        style(
            &document,
            above,
            &[StyleEdit::FillEnabled(true), StyleEdit::FillColor(red())],
        );
        let all = objects(&document);
        assert_eq!(
            pick(&all, Point::new(15.0, 5.0)).map(|p| p.color),
            Some(red()),
            "inside the upper one"
        );
        assert_eq!(
            pick(&all, Point::new(30.0, 30.0)).map(|p| p.color),
            Some(blue()),
            "outside the upper one, the lower one shows"
        );
    }

    #[test]
    fn a_paint_with_opacity_zero_still_counts() {
        let document = Document::new(1);
        let id = square(&document, 0.0, 20.0);
        style(
            &document,
            id,
            &[
                StyleEdit::FillEnabled(true),
                StyleEdit::FillColor(red()),
                StyleEdit::FillOpacity(Opacity::new(0.0).unwrap()),
            ],
        );
        let picked = pick(&objects(&document), Point::new(10.0, 10.0)).unwrap();
        assert_eq!(picked.opacity.get(), 0.0);
    }

    #[test]
    fn the_tolerance_widens_the_stroke_the_point_must_hit() {
        let document = Document::new(1);
        let id = square(&document, 0.0, 20.0);
        style(&document, id, &[StyleEdit::StrokeColor(red())]);
        let all = objects(&document);
        assert!(pick(&all, Point::new(-0.5, 10.0)).is_some());
        assert!(pick(&all, Point::new(-3.0, 10.0)).is_none());
    }

    fn background(r: u8, alpha: f64) -> DocumentBackground {
        DocumentBackground {
            paint: BackgroundPaint::Solid,
            color: Color { r, g: 0, b: 0 },
            opacity: Opacity::new(alpha).unwrap(),
        }
    }

    fn pick_on(
        objects: &[ObjectSnapshot],
        point: Point,
        background: DocumentBackground,
    ) -> Option<PickedColour> {
        pick_colour(objects, point, tol(), PAGE, background)
    }

    /// Criterion 29: empty document area takes the stored colour, alpha included.
    #[test]
    fn the_empty_document_gives_the_stored_background_colour() {
        let picked = pick_on(&[], Point::new(50.0, 25.0), background(255, 128.0 / 255.0)).unwrap();
        assert_eq!(picked.paint, PaintTarget::Background);
        assert_eq!(picked.color, red());
        assert_eq!(
            picked.opacity.get(),
            128.0 / 255.0,
            "stored, not composited"
        );
    }

    /// Criterion 28: objects keep priority, also one that lies partly on the pasteboard.
    #[test]
    fn an_object_wins_over_the_background() {
        let document = Document::new(1);
        let id = square(&document, 90.0, 40.0);
        style(
            &document,
            id,
            &[StyleEdit::FillEnabled(true), StyleEdit::FillColor(blue())],
        );
        let all = objects(&document);
        let on_page = pick_on(&all, Point::new(95.0, 10.0), background(255, 1.0)).unwrap();
        assert_eq!((on_page.paint, on_page.color), (PaintTarget::Fill, blue()));
        let on_pasteboard = pick_on(&all, Point::new(120.0, 10.0), background(255, 1.0)).unwrap();
        assert_eq!(on_pasteboard.paint, PaintTarget::Fill);
    }

    /// Criterion 31: an unfilled interior takes the background, the stroke its colour,
    /// and a fill with opacity 0 is a paint.
    #[test]
    fn a_none_fill_lets_the_background_through_but_a_transparent_fill_does_not() {
        let document = Document::new(1);
        let id = square(&document, 10.0, 30.0);
        let all = objects(&document);
        let inside = pick_on(&all, Point::new(25.0, 15.0), background(255, 1.0)).unwrap();
        assert_eq!(inside.paint, PaintTarget::Background);
        let on_stroke = pick_on(&all, Point::new(10.2, 15.0), background(255, 1.0)).unwrap();
        assert_eq!(on_stroke.paint, PaintTarget::Stroke);
        style(
            &document,
            id,
            &[
                StyleEdit::FillEnabled(true),
                StyleEdit::FillColor(blue()),
                StyleEdit::FillOpacity(Opacity::new(0.0).unwrap()),
            ],
        );
        let transparent = pick_on(
            &objects(&document),
            Point::new(25.0, 15.0),
            background(255, 1.0),
        )
        .unwrap();
        assert_eq!(
            (transparent.paint, transparent.color),
            (PaintTarget::Fill, blue())
        );
        assert_eq!(transparent.opacity.get(), 0.0);
    }

    /// Criteria 32 to 34: a None background and the pasteboard pick nothing; the
    /// document rectangle is closed, with no tolerance.
    #[test]
    fn none_and_the_pasteboard_pick_nothing_and_the_edge_is_the_document() {
        assert_eq!(pick_on(&[], Point::new(50.0, 25.0), NO_BACKGROUND), None);
        let solid = background(255, 1.0);
        for outside in [
            (-0.001, 10.0),
            (100.001, 10.0),
            (10.0, -0.001),
            (10.0, 50.001),
        ] {
            assert_eq!(
                pick_on(&[], Point::new(outside.0, outside.1), solid),
                None,
                "{outside:?}"
            );
        }
        for edge in [(0.0, 0.0), (100.0, 50.0), (0.0, 50.0)] {
            assert!(
                pick_on(&[], Point::new(edge.0, edge.1), solid).is_some(),
                "{edge:?}"
            );
        }
    }

    // --- images: the displayed pixel under the point ---

    use curvyo_document_core::{Affine, AssetHash};

    /// 2x2: red, green / blue, transparent.
    fn picture() -> Arc<WorkingImage> {
        Arc::new(WorkingImage {
            width: 2,
            height: 2,
            pixels: vec![
                255, 0, 0, 255, 0, 255, 0, 128, //
                0, 0, 255, 255, 9, 9, 9, 0,
            ],
            original_size: (2, 2),
            truncated: false,
            animated: false,
        })
    }

    fn image_at(placement: Affine) -> ObjectSnapshot {
        // Any node id will do: the picker never reads it.
        ObjectSnapshot::Image(ImageSnapshot::new(
            Document::new(9).create_rect(RectBounds {
                origin: Point::new(0.0, 0.0),
                width: Length::from_mm(1.0),
                height: Length::from_mm(1.0),
            }),
            AssetHash::of(b"tiny"),
            placement,
        ))
    }

    fn pick_image(objects: &[ObjectSnapshot], x: f64, y: f64) -> Option<PickedColour> {
        let lookup = |_: &ImageSnapshot| {
            Some(ImagePixels {
                picture: picture(),
                is_look: false,
            })
        };
        pick_colour_with_artwork(
            objects,
            Point::new(x, y),
            tol(),
            PAGE,
            NO_BACKGROUND,
            &crate::variable_artwork::synchronous_artwork,
            &lookup,
        )
    }

    #[test]
    fn an_image_gives_the_pixel_under_the_point_with_its_alpha() {
        // 20 x 20 mm frame at (10, 10): each pixel is 10 x 10 mm.
        let all = [image_at(Affine::new(20.0, 0.0, 0.0, 20.0, 10.0, 10.0))];
        let red_px = pick_image(&all, 15.0, 15.0).unwrap();
        assert_eq!((red_px.color, red_px.opacity.get()), (red(), 1.0));
        let green_px = pick_image(&all, 25.0, 15.0).unwrap();
        assert_eq!(green_px.color, Color { r: 0, g: 255, b: 0 });
        assert!((green_px.opacity.get() - 128.0 / 255.0).abs() < 1e-9);
        assert_eq!(pick_image(&all, 15.0, 25.0).unwrap().color, blue());
        assert_eq!(pick_image(&all, 5.0, 5.0), None, "outside the frame");
    }

    #[test]
    fn a_rotated_and_flipped_frame_maps_the_point_back_to_its_pixel() {
        // Mirrored left to right (a < 0) and turned a quarter: unit (u, v) -> (-20v + 30, -20u + 30)...
        // x = 30 - 20 v, y = 10 + 20 u: the picture's top-left (red) is at (30, 10).
        let all = [image_at(Affine::new(0.0, 20.0, -20.0, 0.0, 30.0, 10.0))];
        assert_eq!(pick_image(&all, 25.0, 15.0).unwrap().color, red());
        // u = 0.75, v = 0.25 is the green pixel.
        assert_eq!(
            pick_image(&all, 25.0, 25.0).unwrap().color,
            Color { r: 0, g: 255, b: 0 }
        );
        // v = 0.75, u = 0.25: blue.
        assert_eq!(pick_image(&all, 15.0, 15.0).unwrap().color, blue());
    }

    #[test]
    fn a_transparent_pixel_lets_the_object_below_show_through() {
        let document = Document::new(1);
        let below = square(&document, 0.0, 40.0);
        style(
            &document,
            below,
            &[StyleEdit::FillEnabled(true), StyleEdit::FillColor(red())],
        );
        let mut all = objects(&document);
        all.push(image_at(Affine::new(20.0, 0.0, 0.0, 20.0, 10.0, 10.0)));
        // The bottom-right pixel is transparent: the red square shows.
        assert_eq!(pick_image(&all, 25.0, 25.0).unwrap().color, red());
        // The blue pixel above the square wins.
        assert_eq!(pick_image(&all, 15.0, 25.0).unwrap().color, blue());
    }

    #[test]
    fn a_vector_object_above_the_image_wins() {
        let document = Document::new(1);
        let above = square(&document, 10.0, 10.0);
        style(
            &document,
            above,
            &[StyleEdit::FillEnabled(true), StyleEdit::FillColor(red())],
        );
        let mut all = vec![image_at(Affine::new(20.0, 0.0, 0.0, 20.0, 10.0, 10.0))];
        all.extend(objects(&document));
        // Inside the square, over the blue pixel: the square's fill.
        assert_eq!(pick_image(&all, 15.0, 15.0).unwrap().color, red());
        assert_eq!(pick_image(&all, 15.0, 25.0).unwrap().color, blue());
    }

    #[test]
    fn an_image_without_pixels_is_not_picked() {
        let all = [image_at(Affine::new(20.0, 0.0, 0.0, 20.0, 10.0, 10.0))];
        assert_eq!(pick(&all, Point::new(15.0, 15.0)), None);
    }

    // --- gradient fills: the shade at the point ---

    use curvyo_document_core::{
        BoxPoint, FillPaint, GradientFill, GradientGeometry, GradientKind, GradientStops,
    };

    fn gradient_square(document: &Document, x: f64, stops: [(Color, u8); 2]) -> NodeId {
        gradient_square_with(document, x, stops, GradientGeometry::DEFAULT_LINEAR)
    }

    fn gradient_square_with(
        document: &Document,
        x: f64,
        stops: [(Color, u8); 2],
        geometry: GradientGeometry,
    ) -> NodeId {
        let id = square(document, x, 20.0);
        let fill = GradientFill {
            geometry,
            stops: GradientStops::two(stops[0], stops[1]),
        };
        style(
            document,
            id,
            &[
                StyleEdit::FillEnabled(true),
                StyleEdit::FillPaint(FillPaint::Gradient),
                StyleEdit::GradientGeometry(fill.geometry),
                StyleEdit::GradientStops(fill.stops),
            ],
        );
        id
    }

    #[test]
    fn a_linear_gradient_gives_the_shade_at_the_point() {
        let document = Document::new(1);
        let _ = gradient_square(&document, 0.0, [(red(), 255), (blue(), 255)]);
        let all = objects(&document);
        let start = pick(&all, Point::new(2.0, 10.0)).unwrap();
        assert_eq!(start.paint, PaintTarget::Fill);
        let middle = pick(&all, Point::new(10.0, 10.0)).unwrap();
        assert!(middle.color.r > 100 && middle.color.b > 100 && middle.color.g == 0);
        let end = pick(&all, Point::new(18.0, 10.0)).unwrap();
        assert!(end.color.b > end.color.r, "{end:?} vs {start:?}");
        assert!(start.color.r > start.color.b);
        assert_eq!(middle.opacity.get(), 1.0);
    }

    #[test]
    fn a_gradient_keeps_its_stop_alpha_and_a_clear_shade_falls_through() {
        let document = Document::new(1);
        let below = square(&document, 0.0, 20.0);
        style(
            &document,
            below,
            &[StyleEdit::FillEnabled(true), StyleEdit::FillColor(blue())],
        );
        // Opaque red at the left edge to fully clear at the middle, clear beyond (pad).
        let geometry = GradientGeometry::Linear {
            start: BoxPoint::new(0.0, 0.5).unwrap(),
            end: BoxPoint::new(0.5, 0.5).unwrap(),
        };
        let _ = gradient_square_with(&document, 0.0, [(red(), 255), (red(), 0)], geometry);
        let all = objects(&document);
        let left = pick(&all, Point::new(2.0, 10.0)).unwrap();
        assert_eq!(left.color, red());
        assert!(left.opacity.get() > 0.7);
        let half = pick(&all, Point::new(5.0, 10.0)).unwrap();
        assert!(half.opacity.get() > 0.3 && half.opacity.get() < 0.7);
        assert_eq!(half.color, red(), "straight colour, not premultiplied");
        let right = pick(&all, Point::new(15.0, 10.0)).unwrap();
        assert_eq!(right.color, blue(), "clear end: the square below shows");
    }

    #[test]
    fn a_vector_above_a_gradient_wins_and_a_radial_runs_from_the_centre() {
        let document = Document::new(1);
        let id = gradient_square(&document, 0.0, [(red(), 255), (blue(), 255)]);
        document
            .edit_style(&[id], &StyleEdit::GradientKind(GradientKind::Radial))
            .unwrap();
        let all = objects(&document);
        let centre = pick(&all, Point::new(10.0, 10.0)).unwrap();
        assert_eq!(centre.color, red());
        let near_edge = pick(&all, Point::new(17.0, 10.0)).unwrap();
        assert!(near_edge.color.b > centre.color.b);
        let top = square(&document, 0.0, 20.0);
        style(
            &document,
            top,
            &[
                StyleEdit::FillEnabled(true),
                StyleEdit::FillColor(Color { r: 0, g: 255, b: 0 }),
            ],
        );
        assert_eq!(
            pick(&objects(&document), Point::new(10.0, 10.0))
                .unwrap()
                .color,
            Color { r: 0, g: 255, b: 0 }
        );
    }

    #[test]
    fn target_names_round_trip() {
        for target in [
            PaintTarget::Stroke,
            PaintTarget::Fill,
            PaintTarget::Background,
            PaintTarget::GradientStop(0),
            PaintTarget::GradientStop(41),
        ] {
            assert_eq!(PaintTarget::from_name(&target.name()), Some(target));
        }
        assert_eq!(PaintTarget::GradientStop(2).name(), "stop-2");
        for wrong in ["both", "stop-", "stop-x", "stop--1"] {
            assert_eq!(PaintTarget::from_name(wrong), None, "{wrong}");
        }
    }
}
