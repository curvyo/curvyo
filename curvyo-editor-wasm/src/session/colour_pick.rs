//! `Session`'s eyedropper (`specs/0017-style-panel-rework` criteria 22 to 27,
//! `adrs.md` decision 3): while picking is on, a primary press on the canvas
//! takes the colour under it (`curvyo_ui_core::pick_colour`) and writes it as
//! the stroke or fill colour of the style scope, or as a gradient stop's colour
//! (`specs/0124-gradient-fill` criterion 3), in one commit; no tool sees
//! the press. Pan and zoom are navigation and keep working. The state is
//! ephemeral: a tool change, Escape, a right press or the host ends it.

use curvyo_document_core::{BackgroundPaint, DocumentBackground, ImageSnapshot, Point, StyleEdit};
use curvyo_ui_core::{ImagePixels, PaintTarget, PickedColour, hex_text, pick_colour_with_artwork};

use super::Session;
use curvyo_ui_core::colour_swatch::Swatch;

use super::colour_memory::ColourSide;

/// What the eyedropper holds.
#[derive(Debug, Default)]
pub(super) struct ColourPick {
    /// The paint being picked for; `None` when picking is off.
    target: Option<PaintTarget>,
    /// The colour a click at the pointer would take.
    hover: Option<PickedColour>,
    /// The release that follows a pick belongs to no gesture.
    swallow_release: bool,
    /// What the status region says about the pick just made, until the host takes it.
    announcement: Option<String>,
}

impl Session {
    /// Starts picking a colour from the drawing for `target` (the Pick
    /// button). Pressing it again ends picking.
    pub fn begin_colour_pick(&mut self, target: PaintTarget) {
        self.flush_style_preview();
        if self.colour_pick.target == Some(target) {
            self.end_colour_pick();
            return;
        }
        self.colour_pick.target = Some(target);
        self.colour_pick.hover = None;
    }

    /// Sets the sentence the status region says after the pick in flight.
    pub(super) fn set_pick_announcement(&mut self, text: String) {
        self.colour_pick.announcement = Some(text);
    }

    /// The sentence the status region says after a pick ("Background color set to
    /// #E8E8EBFF"), once: empty when there is nothing new.
    pub fn take_colour_pick_announcement(&mut self) -> String {
        self.colour_pick.announcement.take().unwrap_or_default()
    }

    /// Ends picking and writes nothing.
    pub fn end_colour_pick(&mut self) {
        self.colour_pick = ColourPick {
            swallow_release: self.colour_pick.swallow_release,
            announcement: self.colour_pick.announcement.take(),
            ..ColourPick::default()
        };
    }

    /// The paint being picked for, if picking is on.
    #[must_use]
    pub const fn colour_pick_target(&self) -> Option<PaintTarget> {
        self.colour_pick.target
    }

    /// The colour a click at the pointer would take, as `#RRGGBBAA`, and the
    /// paint it comes from; `None` while picking is off or where nothing is
    /// painted.
    #[must_use]
    pub fn colour_pick_hover(&self) -> Option<(String, PaintTarget)> {
        self.colour_pick
            .hover
            .map(|picked| (hex_text(picked.color, picked.opacity), picked.paint))
    }

    /// A primary press while picking: takes the colour and ends picking, or,
    /// where nothing is painted, writes nothing and keeps picking. Returns
    /// whether picking consumed the press.
    pub(super) fn colour_pick_press(&mut self, point: Point) -> bool {
        let Some(target) = self.colour_pick.target else {
            self.colour_pick.swallow_release = false;
            return false;
        };
        self.colour_pick.swallow_release = true;
        if let Some(picked) = self.pick_at(point) {
            let hex = hex_text(picked.color, picked.opacity);
            let applied = match target {
                PaintTarget::Stroke => {
                    let before = self.column_before_commit(ColourSide::Stroke);
                    let wrote =
                        self.apply_style_edit(&StyleEdit::StrokeRgba(picked.color, picked.opacity));
                    self.record_colour_commit(ColourSide::Stroke, &before);
                    wrote
                }
                PaintTarget::Fill => {
                    let before = self.column_before_commit(ColourSide::Fill);
                    let wrote =
                        self.apply_style_edit(&StyleEdit::FillRgba(picked.color, picked.opacity));
                    self.record_colour_commit(ColourSide::Fill, &before);
                    wrote
                }
                // One step "Edit gradient" on that stop of every edited gradient, alpha taken.
                PaintTarget::GradientStop(index) => {
                    self.set_gradient_stop_hex(index, &hex) == Ok(true)
                }
                // One step of the pending or the selected generated object's colour row.
                PaintTarget::GeneratedColour(index) => {
                    self.set_generated_colour(index, picked.color)
                }
                // The colour controls exist only while the paint is Solid, so a pick
                // keeps it (or makes it) Solid (`0040` criterion 37). A pick equal to
                // the stored value writes nothing and still ends picking.
                // The colour becomes the palette's last entry; nothing else changes (criterion 57).
                PaintTarget::Palette => {
                    self.pick_into_palette(Swatch::of(picked.color, picked.opacity))
                }
                PaintTarget::Background => {
                    let _ = self.document.set_background(DocumentBackground {
                        paint: BackgroundPaint::Solid,
                        color: picked.color,
                        opacity: picked.opacity,
                    });
                    true
                }
            };
            self.end_colour_pick();
            // Said once through the status region (`0040` criterion 39).
            if applied && target != PaintTarget::Palette {
                self.colour_pick.announcement =
                    Some(format!("{} color set to {hex}", target.title()));
            }
        }
        true
    }

    /// What a press at `point` would take: an object's paint first, else the stored
    /// background. The stored one, not a drag's preview: `begin_colour_pick` flushed it.
    fn pick_at(&self, point: Point) -> Option<PickedColour> {
        if self.document_read().visible.iter().any(|object| {
            curvyo_ui_core::profiled_paths(object)
                .into_iter()
                .any(|path| self.width_artwork(path).is_none())
        }) {
            return None;
        }
        pick_colour_with_artwork(
            // A hidden object is not sampled; a locked one is
            // (`specs/0050-layers-and-objects-panel` criteria 19 and 20).
            &self.document_read().visible,
            point,
            self.object_tolerance(),
            self.document.size(),
            DocumentBackground {
                paint: BackgroundPaint::None,
                ..self.document.background()
            },
            &|path| self.width_artwork(path),
            &|image| self.image_pixels_for_pick(image),
        )
        .or_else(|| {
            let bg = self.document.background();
            (bg.paint == BackgroundPaint::Solid
                && self.document.pages().iter().any(|p| {
                    p.size
                        .contains(Point::new(point.x - p.origin.x, point.y - p.origin.y))
                }))
            .then_some(PickedColour {
                color: bg.color,
                opacity: bg.opacity,
                paint: PaintTarget::Background,
            })
        })
    }

    /// The pixels `image` shows, for the eyedropper: its adjusted look when the canvas shows one,
    /// else the imported picture; `None` while neither is decoded (nothing is decoded here).
    fn image_pixels_for_pick(&self, image: &ImageSnapshot) -> Option<ImagePixels> {
        if let Some(look) = self.shown_look_picture(image.id) {
            return Some(ImagePixels {
                picture: look,
                is_look: true,
            });
        }
        self.decoded_working_image(&image.asset)
            .map(|picture| ImagePixels {
                picture,
                is_look: false,
            })
    }

    /// The pointer moved while picking: remembers what a click would take.
    /// Returns whether picking consumed the move (no tool hover then).
    pub(super) fn colour_pick_move(&mut self, point: Point) -> bool {
        if self.colour_pick.target.is_none() {
            return false;
        }
        self.colour_pick.hover = self.pick_at(point);
        true
    }

    /// A pan or zoom moved the document under the pointer at canvas pixel
    /// `(screen_x, screen_y)`: the colour a click would take is read again.
    pub(super) fn refresh_colour_pick_hover(&mut self, screen_x: f64, screen_y: f64) {
        if self.colour_pick.target.is_some() {
            let point = self.screen_to_document(screen_x, screen_y);
            self.colour_pick_move(point);
        }
    }

    /// The release of a press picking consumed: nothing for a tool to finish.
    pub(super) fn colour_pick_release(&mut self) -> bool {
        std::mem::take(&mut self.colour_pick.swallow_release)
    }
}
