//! The Pencil's shape builder on the `wasm-bindgen` surface (`specs/0158-pen-display` slice 5, ADR
//! 0095 amendment H6): Shape mode, the pen window's Shapes tool, Hold and the frame clock. A
//! further `impl WasmSession` block, every method a pass-through to `Session`.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// Whether Shape mode (the main window's switch) is on.
    #[must_use]
    pub fn pencil_shape(&self) -> bool {
        self.session.pencil_shape()
    }

    /// Turns Shape mode on or off; from the next stroke.
    pub fn set_pencil_shape(&mut self, on: bool) {
        self.session.set_pencil_shape(on);
    }

    /// Whether the pen window's Shapes tool is on.
    #[must_use]
    pub fn pencil_shapes_tool(&self) -> bool {
        self.session.pencil_shapes_tool()
    }

    /// Turns the pen window's Shapes tool on or off (the Pencil with Shape mode and Round).
    pub fn set_pencil_shapes_tool(&mut self, on: bool) {
        self.session.set_pencil_shapes_tool(on);
    }

    /// The Hold time in seconds, 0 to 2 (0 is off).
    #[must_use]
    pub fn pencil_hold(&self) -> f64 {
        self.session.pencil_hold()
    }

    /// Sets the Hold time in seconds (rounded to 0.1, clamped to 0 to 2); false for not a number.
    pub fn set_pencil_hold(&mut self, seconds: f64) -> bool {
        self.session.set_pencil_hold(seconds)
    }

    /// The animation frame's time (`performance.now`), called once per frame before
    /// `pen_samples` whenever samples are sent or the pen is down: the hold's frame clock. The
    /// host contract: every frame's `pen_samples` carries only that frame's samples and follows
    /// this call directly (see `pen_samples`).
    pub fn pen_frame(&mut self, time_ms: f64) {
        self.session.pen_frame(time_ms);
    }

    /// The kind of the shape preview that shows (`line`, `arc`, `circle`, `ellipse`,
    /// `rectangle`, `polygon`, `star`), or `undefined`.
    #[must_use]
    pub fn pencil_shape_kind(&self) -> Option<String> {
        self.session.pencil_shape_kind().map(str::to_owned)
    }
}
