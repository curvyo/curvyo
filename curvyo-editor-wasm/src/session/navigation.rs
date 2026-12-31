//! `Session`'s pan/zoom glue (`specs/0004-canvas-navigation-and-
//! selection/specification.md`, acceptance criteria 1-11): the
//! screen↔document conversion, the wheel event (pan, or Ctrl-zoom about
//! the cursor), the middle-mouse/Space drag-pan gesture, resize, and the
//! zoom read-out. Split out of `session/mod.rs` (architect review: that
//! file grew past a size that still read as "one responsibility" once
//! navigation delegation landed directly in it) the same way
//! `session/select.rs` and `session/shapes.rs` already are — a child
//! module of `session`, so it reaches `Session`'s otherwise-private
//! `viewport` field and its methods join the same type's `impl Session`
//! `session/mod.rs` itself defines.

use curvyo_document_core::{Point, ViewTransform};
use curvyo_ui_core::{Viewport, edge_pan_delta};

use super::{Session, Tool};

/// How many wheel-delta pixels correspond to one "doubling" of zoom
/// (Ctrl+scroll, acceptance criterion 6) — not itself pinned by any
/// acceptance criterion (only the resulting range and the cursor-fixed
/// point are, criteria 6-8), chosen so an ordinary mouse-wheel notch
/// (~100px after the host's `deltaMode` normalization) feels like a
/// deliberate, moderate zoom step rather than a jump.
const ZOOM_WHEEL_SENSITIVITY_PX: f64 = 400.0;

/// Converts a wheel event's vertical delta (screen pixels, already
/// normalized by the host from whichever `deltaMode` the browser used)
/// into a multiplicative zoom factor for [`curvyo_ui_core::Viewport::
/// zoom_about`]: scrolling up (negative `delta_y`) zooms in (`factor >
/// 1`), scrolling down zooms out (`factor < 1`), continuously rather than
/// in fixed steps.
fn zoom_factor_from_wheel_delta(delta_y: f64) -> f64 {
    libm::exp2(-delta_y / ZOOM_WHEEL_SENSITIVITY_PX)
}

/// The pen rail's zoom step: two wheel notches (`specs/0158-pen-display` UX 9.3).
const PEN_ZOOM_STEP: f64 = 1.414;

impl Session {
    /// Shows the active page whole and as large as it fits in the canvas right of `free_left`
    /// and below `free_top` (CSS px), with a 24 px margin on the other sides: the pen window's Fit
    /// page and its first view (`specs/0158-pen-display` criterion 22).
    pub fn view_fit_page(&mut self, free_left: f64, free_top: f64) {
        self.pen_fit_insets = (free_left, free_top);
        let page = self.active_page();
        let max = Point::new(
            page.origin.x + page.size.width.as_mm(),
            page.origin.y + page.size.height.as_mm(),
        );
        self.viewport
            .fit_area(page.origin, max, free_left, free_top);
    }

    /// One tap of the pen rail's Zoom in or Zoom out: a factor of 1.414 about the point
    /// `screen_x`, `screen_y` (the free canvas's centre), within the zoom range of the wheel.
    pub fn zoom_step(&mut self, zoom_in: bool, screen_x: f64, screen_y: f64) {
        let factor = if zoom_in {
            PEN_ZOOM_STEP
        } else {
            1.0 / PEN_ZOOM_STEP
        };
        self.viewport.zoom_about(screen_x, screen_y, factor);
    }

    /// Puts the document's top-left corner 128 px in from the canvas's
    /// top-left corner at 100 % zoom (criterion 11a) until the canvas size is
    /// known; every size report then centres the document in the canvas
    /// (`resize_viewport`). The host calls it once
    /// for a project that was just created or opened (`WasmSession::new` and
    /// `open`), not `Session::new`: headless sessions keep the plain view of
    /// `0004`, which tests rely on. The view stays centred through window
    /// resizes until the first pan or zoom.
    pub fn show_default_view(&mut self) {
        self.viewport = Viewport::with_document_inset();
    }

    /// The current view transform, for the host's GPU layer to build
    /// this frame's screen transform from.
    #[must_use]
    pub fn view(&self) -> ViewTransform {
        self.viewport.view()
    }

    /// Converts canvas-relative CSS pixels to a document point via the
    /// current viewport (`specs/0004-canvas-navigation-and-selection/
    /// adrs.md`: "all screen↔document conversion happens in Rust") — the
    /// wasm pointer methods call this before dispatching to this
    /// module's own document-space entry points.
    #[must_use]
    pub fn screen_to_document(&self, screen_x: f64, screen_y: f64) -> Point {
        self.viewport.screen_to_document(screen_x, screen_y)
    }

    /// The view to come back to after switching documents, as text: the zoom factor and the
    /// document point at the canvas's centre (`specs/0095-workspace` criterion 10).
    #[must_use]
    pub fn saved_view_text(&self) -> String {
        let saved = self.viewport.saved_view();
        format!("{} {} {}", saved.zoom, saved.centre.x, saved.centre.y)
    }

    /// Shows the view of [`Session::saved_view_text`]; `false` and no change for other text.
    pub fn restore_view_text(&mut self, text: &str) -> bool {
        let numbers: Vec<f64> = text
            .split(' ')
            .filter_map(|part| part.parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .collect();
        let [zoom, x, y] = numbers.as_slice() else {
            return false;
        };
        self.viewport.restore_view(curvyo_ui_core::SavedView {
            zoom: *zoom,
            centre: Point::new(*x, *y),
        });
        true
    }

    /// The current zoom level's integer percentage read-out (acceptance
    /// criterion 9).
    #[must_use]
    pub fn zoom_percent(&self) -> i64 {
        self.viewport.zoom_percent()
    }

    /// A wheel event at canvas-relative CSS pixel `(screen_x, screen_y)`:
    /// Ctrl (Cmd) held zooms about that point (acceptance criterion 6);
    /// otherwise pans — Shift swaps a vertical-only wheel's `delta_y`
    /// onto the horizontal axis (acceptance criterion 2), while any
    /// native `delta_x` (a two-finger trackpad scroll) still applies on
    /// top, so a diagonal trackpad scroll pans diagonally either way.
    /// Never forwarded to the active tool (acceptance criteria 5, 24:
    /// "navigation input is offered to the viewport before the active
    /// tool").
    pub fn wheel(
        &mut self,
        delta_x: f64,
        delta_y: f64,
        screen_x: f64,
        screen_y: f64,
        shift: bool,
        ctrl: bool,
    ) {
        if ctrl {
            let factor = zoom_factor_from_wheel_delta(delta_y);
            self.viewport.zoom_about(screen_x, screen_y, factor);
        } else if shift {
            self.viewport.pan_by_screen_delta(delta_x + delta_y, 0.0);
        } else {
            self.viewport.pan_by_screen_delta(delta_x, delta_y);
        }
        self.refresh_colour_pick_hover(screen_x, screen_y);
        self.refresh_trace_pick_hover(screen_x, screen_y);
    }

    /// Starts a drag-pan gesture (middle-mouse or Space+primary,
    /// acceptance criteria 3, 4) at canvas-relative CSS pixel
    /// `(screen_x, screen_y)`. Never forwarded to the active tool — the
    /// host calls this instead of [`Session::pointer_down`] for exactly
    /// these two gestures, so the active tool's own in-progress state is
    /// untouched by construction (acceptance criterion 5).
    pub fn begin_pan(&mut self, screen_x: f64, screen_y: f64) {
        self.viewport.begin_drag_pan(screen_x, screen_y);
    }

    /// Continues the drag-pan gesture [`Session::begin_pan`] started,
    /// keeping its anchor document point exactly under the live cursor.
    pub fn pan_to(&mut self, screen_x: f64, screen_y: f64) {
        self.viewport.continue_drag_pan(screen_x, screen_y);
        self.refresh_colour_pick_hover(screen_x, screen_y);
        self.refresh_trace_pick_hover(screen_x, screen_y);
    }

    /// One frame of the edge pan of an object drag (`specs/0004-canvas-navigation-and-selection`
    /// criterion 20a): while a Select move, resize, rotate or skew drag holds the pointer in or
    /// past the canvas edge band, pans the view towards the edge by
    /// [`curvyo_ui_core::edge_pan_delta`] and feeds the unmoved pointer, now over other document
    /// ground, to the drag again, so the objects follow. `frames` is the elapsed time in 60 Hz
    /// frames, measured by the host. Returns whether the view moved; false, and no work, when
    /// no such drag is in flight.
    pub fn edge_pan_tick(&mut self, frames: f64) -> bool {
        if self.tool != Tool::Select || !self.button_down || !self.select.drag_in_flight() {
            return false;
        }
        let Some(pointer) = self.pointer_position else {
            return false;
        };
        let screen = self.viewport.view().document_to_screen(pointer);
        let (dx, dy) = edge_pan_delta(screen, self.viewport.canvas_size(), frames);
        if dx.abs() < f64::EPSILON && dy.abs() < f64::EPSILON {
            return false;
        }
        self.viewport.pan_by_screen_delta(dx, dy);
        let point = self.viewport.screen_to_document(screen.0, screen.1);
        let (shift, ctrl) = (self.held.shift, self.held.ctrl);
        self.pointer_hover(point, shift, ctrl);
        true
    }

    /// Ends the drag-pan gesture, if one is in flight.
    pub fn end_pan(&mut self) {
        self.viewport.end_drag_pan();
    }

    /// Whether a drag-pan gesture is currently in flight — the host's
    /// grab/grabbing cursor convention (`docs/design-system.md`'s "Pan
    /// cursor").
    #[must_use]
    pub fn is_panning(&self) -> bool {
        self.viewport.is_drag_panning()
    }

    /// Resizes the canvas, keeping the zoom and the document point at
    /// the viewport's own center fixed (acceptance criterion 10). A view that
    /// is still the untouched default keeps the document centred in the new
    /// size instead (`Viewport::centre_document`).
    /// A side pane covering the canvas's right part (`cover_right`) is left out: the viewport
    /// is the visible part.
    pub fn resize_viewport(&mut self, width: f64, height: f64) {
        self.canvas_css_width = width;
        self.viewport
            .resize((width - self.covered_right).max(0.0), height);
        let size = self.document.size();
        self.viewport
            .centre_document(size.width.as_mm(), size.height.as_mm());
    }

    /// A side pane now lies over the canvas's right `covered` CSS px (`0` for none,
    /// `specs/0077-font-preview` criterion 2): the canvas element keeps its size, the viewport
    /// (fit, centring, the off-screen and placement rules) shrinks to the visible part. Announce
    /// the width change first (`keep_view_origin_for_width_change`) to keep the top-left origin.
    pub fn cover_right(&mut self, covered: f64) {
        let covered = if covered.is_finite() {
            covered.max(0.0)
        } else {
            0.0
        };
        if (covered - self.covered_right).abs() < f64::EPSILON {
            return;
        }
        self.covered_right = covered;
        let (_, height) = self.viewport.canvas_size();
        self.resize_viewport(self.canvas_css_width, height);
    }

    /// The properties panel is about to open or close and change the canvas
    /// width by `delta` CSS pixels: that one resize keeps the view's top-left
    /// origin, so the document does not move on screen
    /// (`specs/0007-stroke-and-fill-styling` criterion 39).
    pub fn keep_view_origin_for_width_change(&mut self, delta: f64) {
        if delta.is_finite() {
            self.viewport.keep_origin_for_width_change(delta);
        }
    }

    /// Records the display's device pixel ratio (`window.devicePixelRatio`),
    /// which an axis-aligned selection box snaps to
    /// (`edit-interaction-polish` criterion 65). A value that is not a
    /// positive finite number reads as 1.
    pub fn set_device_pixel_ratio(&mut self, ratio: f64) {
        self.device_pixel_ratio = if ratio.is_finite() && ratio > 0.0 {
            ratio
        } else {
            1.0
        };
    }

    /// The device pixel ratio last set, 1 before any.
    #[must_use]
    pub fn device_pixel_ratio(&self) -> f64 {
        self.device_pixel_ratio
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::Point;

    use super::*;

    /// The document's left and right edge, top and bottom edge on screen.
    fn document_edges(session: &Session) -> ((f64, f64), (f64, f64)) {
        let size = session.document.size();
        let view = session.view();
        let (left, top) = view.document_to_screen(Point::new(0.0, 0.0));
        let (right, bottom) =
            view.document_to_screen(Point::new(size.width.as_mm(), size.height.as_mm()));
        ((left, right), (top, bottom))
    }

    /// `specs/0095-workspace` criterion 10: the view of a document comes back in the session that
    /// reopens it; other text changes nothing.
    #[test]
    fn a_saved_view_comes_back_in_a_reopened_session() {
        let mut first = Session::new(1);
        first.show_default_view();
        first.resize_viewport(1200.0, 900.0);
        first.wheel(0.0, -300.0, 400.0, 300.0, false, true);
        first.wheel(25.0, 60.0, 400.0, 300.0, false, false);
        let saved = first.saved_view_text();

        let mut again = Session::new(2);
        again.show_default_view();
        again.resize_viewport(1200.0, 900.0);
        assert!(again.restore_view_text(&saved));
        assert_eq!(again.zoom_percent(), first.zoom_percent());
        let close = |a: &Session, b: &Session| {
            let ((l1, r1), (t1, b1)) = document_edges(a);
            let ((l2, r2), (t2, b2)) = document_edges(b);
            [l1 - l2, r1 - r2, t1 - t2, b1 - b2]
                .iter()
                .all(|delta| delta.abs() < 1e-6)
        };
        assert!(close(&again, &first));
        assert!(!again.restore_view_text("broken"));
        assert!(close(&again, &first));
    }

    /// The customer's observation: a new project showed the document at the
    /// left. After the first size report it sits in the middle of the canvas
    /// right of the tool rail, and a later window resize keeps it there.
    #[test]
    fn a_new_project_is_centred_after_the_size_report_and_after_a_window_resize() {
        let mut session = Session::new(1);
        session.show_default_view();
        // A4 is 794 px wide at 100 %: a canvas wide enough for it with room.
        session.resize_viewport(1500.0, 1300.0);
        let ((left, right), (top, bottom)) = document_edges(&session);
        assert!(
            ((left - 128.0) - (1500.0 - right)).abs() < 1e-9,
            "{left} {right}"
        );
        assert!((top - (1300.0 - bottom)).abs() < 1e-9, "{top} {bottom}");

        session.resize_viewport(1100.0, 1290.0);
        let ((left, right), (top, bottom)) = document_edges(&session);
        assert!(
            ((left - 128.0) - (1100.0 - right)).abs() < 1e-9,
            "{left} {right}"
        );
        assert!((top - (1290.0 - bottom)).abs() < 1e-9, "{top} {bottom}");
    }

    /// After the first pan the view is the maker's own: a resize keeps the
    /// centre point as before.
    #[test]
    fn a_panned_view_is_not_centred_again() {
        let mut session = Session::new(1);
        session.show_default_view();
        session.resize_viewport(1500.0, 1300.0);
        session.wheel(30.0, 0.0, 400.0, 400.0, false, false);
        let centre = session.screen_to_document(750.0, 650.0);

        session.resize_viewport(1100.0, 1250.0);

        let after = session.screen_to_document(550.0, 625.0);
        assert!((centre.x - after.x).abs() < 1e-9 && (centre.y - after.y).abs() < 1e-9);
    }

    /// `0077` criterion 2: a pane over the canvas's right part shrinks the viewport to the
    /// visible part, keeps the view where it was when announced, and a later canvas resize
    /// keeps leaving the covered part out.
    #[test]
    fn a_pane_over_the_canvas_leaves_the_view_and_shrinks_the_viewport_to_the_visible_part() {
        let mut session = Session::new(1);
        session.show_default_view();
        session.resize_viewport(1500.0, 1300.0);
        session.wheel(30.0, 0.0, 400.0, 400.0, false, false);
        let corner = session.screen_to_document(0.0, 0.0);

        session.keep_view_origin_for_width_change(-500.0);
        session.cover_right(500.0);
        assert_eq!(session.viewport.canvas_size(), (1000.0, 1300.0));
        let after = session.screen_to_document(0.0, 0.0);
        assert!((corner.x - after.x).abs() < 1e-9 && (corner.y - after.y).abs() < 1e-9);

        session.resize_viewport(1400.0, 1300.0);
        assert_eq!(session.viewport.canvas_size(), (900.0, 1300.0));
        session.keep_view_origin_for_width_change(500.0);
        session.cover_right(0.0);
        assert_eq!(session.viewport.canvas_size(), (1400.0, 1300.0));
    }
}
