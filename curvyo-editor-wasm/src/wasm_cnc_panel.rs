//! The CNC 3D preview panel's bindings (`specs/aavx-cnc-3d-preview-panel`): its toggle, camera,
//! own Play and its canvas with its own `wgpu` device (PV1). A further `impl WasmSession` block
//! (`wasm_api.rs` holds the struct).

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::gpu_panel::PanelGpu;
use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The pane's view as JSON (`null` where the Operations tab has no 3D preview toggle).
    #[must_use]
    pub fn cnc_panel_view_json(&self) -> String {
        self.session.cnc_panel_view_json()
    }

    /// The Operations tab's 3D preview toggle; whether the pane is open now. Session state.
    pub fn toggle_cnc_panel(&mut self) -> bool {
        let open = self.session.toggle_cnc_panel();
        if !open && let Some(gpu) = &mut self.panel_gpu {
            gpu.release();
        }
        open
    }

    /// Closes the pane (Close, Escape inside it, another pane opened). Frees its atlas.
    pub fn close_cnc_panel(&mut self) {
        self.session.close_cnc_panel();
        if let Some(gpu) = &mut self.panel_gpu {
            gpu.release();
        }
    }

    /// The operations selected in the Operations tab, as their ids' text (criterion 9).
    #[allow(clippy::needless_pass_by_value)] // wasm-bindgen takes the array by value
    pub fn set_cnc_panel_highlight(&mut self, ids: Vec<String>) {
        self.session.set_cnc_panel_highlight(&ids);
    }

    /// A drag of `dx`, `dy` CSS px on the surface: orbit, or pan with `pan`.
    pub fn cnc_panel_drag(&mut self, dx: f64, dy: f64, pan: bool) -> bool {
        self.session.cnc_panel_drag(dx, dy, pan)
    }

    /// The wheel on the surface: `notches` (up positive) toward CSS px `(x, y)` of the surface.
    pub fn cnc_panel_wheel(&mut self, notches: f64, x: f64, y: f64) -> bool {
        self.session.cnc_panel_wheel(notches, x, y)
    }

    /// A key on the focused surface; whether the panel took it.
    pub fn cnc_panel_key(&mut self, key: &str) -> bool {
        self.session.cnc_panel_key(key)
    }

    /// Reset view.
    pub fn cnc_panel_reset(&mut self) -> bool {
        self.session.cnc_panel_reset()
    }

    /// Notes the camera at a drag's press, for Escape to put it back.
    pub fn cnc_panel_hold_camera(&mut self) {
        self.held_camera = self.session.cnc_panel_camera_at_press();
    }

    /// Escape during a drag: the camera goes back to where it was at the press.
    pub fn cnc_panel_restore_camera(&mut self) {
        let camera = self.held_camera.take();
        self.session.cnc_panel_restore_camera(camera);
    }

    /// The pane's Play or Pause at the clock `now_ms`; whether it plays now.
    pub fn toggle_cnc_panel_play(&mut self, now_ms: f64) -> bool {
        self.session.toggle_cnc_panel_play(now_ms)
    }

    /// One animation frame of the pane's Play; whether it still plays.
    pub fn cnc_panel_play_tick(&mut self, now_ms: f64) -> bool {
        self.session.cnc_panel_play_tick(now_ms)
    }

    /// The pane's slider moved to `fraction` (0 to 1).
    pub fn set_cnc_panel_position(&mut self, fraction: f64) {
        self.session.set_cnc_panel_position(fraction);
    }

    /// The pane's slider keys: `percent` of the run.
    pub fn step_cnc_panel_position(&mut self, percent: f64) {
        self.session.step_cnc_panel_position(percent);
    }

    /// A marker pressed inside the pane: only the pane moves (criterion 3).
    pub fn cnc_panel_show_move(&mut self, index: usize) -> bool {
        self.session.cnc_panel_show_move(index)
    }

    /// Makes the panel's device on its `canvas` (`width` by `height` physical px, `css_width` by
    /// `css_height` CSS px). Call once, on the first open; the device stays for the session.
    ///
    /// # Errors
    /// A `JsValue` (a plain string) without WebGL 2: the pane says so (UX §7).
    pub async fn attach_cnc_panel(
        &mut self,
        canvas: HtmlCanvasElement,
        width: u32,
        height: u32,
        css_width: f64,
        css_height: f64,
    ) -> Result<(), JsValue> {
        self.panel_gpu = Some(PanelGpu::attach(canvas, width, height).await?);
        self.session.forget_cnc_panel_upload();
        self.session.set_cnc_panel_size(css_width, css_height);
        Ok(())
    }

    /// Takes over the panel's device and surface size from `old`, the session this one replaces
    /// (New, Open): call before `old` is freed, after any attach on it has settled, so the device
    /// is never lost with a freed session. The pane of the new document starts closed: the
    /// device keeps no tiles of the old one.
    pub fn cnc_panel_continue(&mut self, old: &mut WasmSession) {
        self.session.cnc_panel_continue(&old.session);
        if let Some(mut gpu) = old.panel_gpu.take() {
            gpu.release();
            self.panel_gpu = Some(gpu);
        }
    }

    /// The panel's canvas took a new size.
    pub fn resize_cnc_panel(&mut self, width: u32, height: u32, css_width: f64, css_height: f64) {
        self.session.set_cnc_panel_size(css_width, css_height);
        if let Some(gpu) = &mut self.panel_gpu {
            gpu.resize(width, height);
        }
        self.session.redraw_cnc_panel();
    }

    /// Draws the panel when it is open and something changed since its last frame (a closed
    /// panel costs nothing, criterion 11). Whether a frame was drawn.
    ///
    /// # Errors
    /// A `JsValue` (a plain string) when the frame could not be submitted.
    pub fn render_cnc_panel(&mut self) -> Result<bool, JsValue> {
        let Some(gpu) = &mut self.panel_gpu else {
            return Ok(false);
        };
        let Some(frame) = self.session.cnc_panel_frame(false) else {
            return Ok(false);
        };
        let result = gpu.draw(&frame);
        if result.is_err() {
            // The tiles read for this frame were not uploaded: the next one uploads all.
            self.session.forget_cnc_panel_upload();
        }
        result.map(|()| true)
    }
}
