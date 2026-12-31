//! The CNC 3D preview panel's session state (`specs/aavx-cnc-3d-preview-panel` criteria 1, 5,
//! 10, `adrs.md` PV2): per CNC page whether it is open, its camera and its own play position, and
//! the gestures of its camera.

use std::cell::RefCell;
use std::collections::HashMap;

use curvyo_document_core::NodeId;
use curvyo_ui_core::OrbitView;

use super::super::Session;
use super::CncPage;
use super::material::{Viewer, map_extent};
use super::panel_frame::PanelCache;

/// One page's panel, session state only (criterion 10).
#[derive(Debug, Clone, Default)]
pub(in crate::session) struct PagePanel {
    /// Whether it is open.
    pub(in crate::session) open: bool,
    /// The camera, made at the start view on first use.
    pub(in crate::session) camera: Option<OrbitView>,
    /// The play position in seconds of the planner's time; `None` shows the whole job.
    pub(in crate::session) play: Option<f64>,
    /// While Play runs: the clock of the last tick, ms.
    pub(in crate::session) playing: Option<f64>,
}

/// The panels of the CNC pages and what the last frame handed the GPU.
#[derive(Default)]
pub(in crate::session) struct Panels {
    /// Per page (manufacturing node).
    pub(in crate::session) pages: HashMap<NodeId, PagePanel>,
    /// The surface's CSS size.
    pub(in crate::session) size: (f64, f64),
    /// The operations selected in the Operations tab (criterion 9).
    pub(in crate::session) highlight: Vec<NodeId>,
    /// The levels, lines and walls as last handed over.
    pub(in crate::session) cache: RefCell<PanelCache>,
}

impl std::fmt::Debug for Panels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Panels")
            .field("pages", &self.pages)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// The active CNC page while the panel can open there: it has at least one CNC operation
    /// (criterion 1: the toggle is in the tree then, and absent otherwise).
    pub(in crate::session) fn cnc_panel_page(&self) -> Option<CncPage> {
        self.active_cnc().filter(|p| !p.operations.is_empty())
    }

    /// Whether the active page offers the 3D preview toggle (criterion 1): a CNC page with at
    /// least one operation; no Material, Toolpath view or stock needed.
    #[must_use]
    pub fn cnc_panel_available(&self) -> bool {
        self.cnc_panel_page().is_some()
    }

    /// Whether the panel of the active page is open; another page kind hides it (criterion 10).
    #[must_use]
    pub fn cnc_panel_open(&self) -> bool {
        self.cnc_panel_page().is_some_and(|p| {
            self.manufacturing
                .cnc
                .panels
                .pages
                .get(&p.id)
                .is_some_and(|s| s.open)
        })
    }

    /// The panel state of `page`, made on first use.
    pub(in crate::session) fn cnc_panel_state(&mut self, page: &CncPage) -> &mut PagePanel {
        self.manufacturing
            .cnc
            .panels
            .pages
            .entry(page.id)
            .or_default()
    }

    /// Opens or closes the panel of the active page (the Operations tab's toggle): session state,
    /// no step. Whether it is open now.
    pub fn toggle_cnc_panel(&mut self) -> bool {
        let Some(page) = self.cnc_panel_page() else {
            return false;
        };
        let open = !self.cnc_panel_state(&page).open;
        if open {
            self.cnc_panel_state(&page).open = true;
        } else {
            self.close_cnc_panel();
        }
        open
    }

    /// Closes the panel of the active page: its Play pauses and keeps its position, its map and
    /// what the GPU was handed are dropped (criterion 11).
    pub fn close_cnc_panel(&mut self) {
        if let Some(page) = self.active_cnc() {
            let state = self.cnc_panel_state(&page);
            state.open = false;
            state.playing = None;
        }
        self.drop_cnc_map_of(Viewer::Panel);
        self.forget_cnc_panel_upload();
    }

    /// The panel surface's CSS size.
    pub fn set_cnc_panel_size(&mut self, width: f64, height: f64) {
        self.manufacturing.cnc.panels.size = (width.max(1.0), height.max(1.0));
    }

    /// The panel's surface continues in this session, which the host opened in place of `old`
    /// (New, Open; `specs/aavx-cnc-3d-preview-panel` review 1): its size carries over, and the
    /// device's next frame uploads everything.
    pub fn cnc_panel_continue(&mut self, old: &Self) {
        self.manufacturing.cnc.panels.size = old.manufacturing.cnc.panels.size;
        self.forget_cnc_panel_upload();
    }

    /// The panel surface's CSS size.
    pub(in crate::session) fn cnc_panel_size(&self) -> (f64, f64) {
        let (w, h) = self.manufacturing.cnc.panels.size;
        (w.max(1.0), h.max(1.0))
    }

    /// The operations selected in the Operations tab, by their node ids' text (criterion 9).
    pub fn set_cnc_panel_highlight(&mut self, ids: &[String]) {
        self.manufacturing.cnc.panels.highlight =
            ids.iter().filter_map(|id| NodeId::from_text(id)).collect();
    }

    /// The start view of `page`'s panel: about its stock, else its work area (PV2), fitted to
    /// the surface's width and height (review U2).
    pub(in crate::session) fn cnc_panel_start_view(&self, page: &CncPage) -> OrbitView {
        let extent = map_extent(page);
        OrbitView::around(extent.origin, extent.size).fitted(self.cnc_panel_aspect())
    }

    /// The surface's width over its height.
    fn cnc_panel_aspect(&self) -> f64 {
        let (w, h) = self.cnc_panel_size();
        w / h
    }

    /// The camera of the active page's open panel, made at the start view on first use.
    fn cnc_panel_camera(&mut self) -> Option<&mut OrbitView> {
        let page = self.cnc_panel_page()?;
        let start = self.cnc_panel_start_view(&page);
        let state = self.cnc_panel_state(&page);
        if !state.open {
            return None;
        }
        Some(state.camera.get_or_insert(start))
    }

    /// The camera of `page`'s panel as the session holds it (the start view before any gesture).
    pub(in crate::session) fn cnc_panel_camera_now(&self, page: &CncPage) -> OrbitView {
        self.manufacturing
            .cnc
            .panels
            .pages
            .get(&page.id)
            .and_then(|s| s.camera)
            .unwrap_or_else(|| self.cnc_panel_start_view(page))
    }

    /// A drag of `dx`, `dy` CSS px on the panel's surface: orbits, or pans with `pan` (Shift or
    /// the middle button) (criterion 5). Whether the panel took it.
    pub fn cnc_panel_drag(&mut self, dx: f64, dy: f64, pan: bool) -> bool {
        let (_, height) = self.cnc_panel_size();
        let Some(camera) = self.cnc_panel_camera() else {
            return false;
        };
        if pan {
            camera.pan_px(dx, dy, height);
        } else {
            camera.orbit_px(dx, dy);
        }
        true
    }

    /// The wheel on the panel's surface: `notches` (up positive) zoom toward the pointer at CSS
    /// px `(x, y)` of the surface. Whether the panel took it.
    pub fn cnc_panel_wheel(&mut self, notches: f64, x: f64, y: f64) -> bool {
        let size = self.cnc_panel_size();
        let Some(camera) = self.cnc_panel_camera() else {
            return false;
        };
        camera.zoom_at(libm::pow(1.25_f64, notches), (x, y), size);
        true
    }

    /// A key on the focused surface (`0161` UX 25.3): the arrows orbit 15 degrees, + and − zoom
    /// 1.25 times toward the centre, Home resets. Whether the panel took it.
    pub fn cnc_panel_key(&mut self, key: &str) -> bool {
        let size = self.cnc_panel_size();
        let centre = (size.0 / 2.0, size.1 / 2.0);
        let aspect = self.cnc_panel_aspect();
        let Some(camera) = self.cnc_panel_camera() else {
            return false;
        };
        match key {
            "ArrowLeft" => camera.orbit_deg(15.0, 0.0),
            "ArrowRight" => camera.orbit_deg(-15.0, 0.0),
            "ArrowUp" => camera.orbit_deg(0.0, 15.0),
            "ArrowDown" => camera.orbit_deg(0.0, -15.0),
            "+" | "=" => camera.zoom_at(1.25, centre, size),
            "-" | "−" => camera.zoom_at(0.8, centre, size),
            "Home" => camera.reset(aspect),
            _ => return false,
        }
        true
    }

    /// Reset view in the panel's header. Whether the panel took it.
    pub fn cnc_panel_reset(&mut self) -> bool {
        self.cnc_panel_key("Home")
    }

    /// Puts the camera back where it was at a drag's press (Escape cancels a running drag, UX
    /// §5): the camera as `cnc_panel_camera_json` gave it.
    pub fn cnc_panel_restore_camera(&mut self, camera: Option<OrbitView>) {
        if let (Some(page), Some(camera)) = (self.cnc_panel_page(), camera) {
            self.cnc_panel_state(&page).camera = Some(camera);
        }
    }

    /// The camera of the active page's panel now, for a drag to restore on Escape.
    #[must_use]
    pub fn cnc_panel_camera_at_press(&self) -> Option<OrbitView> {
        self.cnc_panel_page()
            .map(|page| self.cnc_panel_camera_now(&page))
    }
}
