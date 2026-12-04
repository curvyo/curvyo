//! The 3D view of the active CNC page (`specs/0161-cnc-output` criteria 116 to 118, 123,
//! `adrs.md` CN47, `ux-notes.md` 25): what one frame of it hands the GPU.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_cnc_core::height_map::{CellZ, Grid, Levels, ToolShape};
use curvyo_cnc_core::{CncJob, MoveKind, WorkPoint};
use curvyo_document_core::NodeId;
use curvyo_render_core::RgbaColor;
use curvyo_ui_core::{Matrix, OrbitView, Vec3};

use super::super::Session;
use super::CncPage;
use super::arcs::{ARC_TOLERANCE_MM, chords};
use super::draw::head_at;
use super::job::CncJobView;
use super::tool_mesh::tool_triangles;

/// One vertex of a toolpath line: position in work mm, the distance along a rapid in mm (−1 on
/// a cutting move: solid), the colour.
pub type LineVertex = [f32; 8];

/// One vertex of the tool: position in work mm and its face's normal.
pub type ToolVertex = [f32; 6];

/// A tile of the atlas to upload: its index and its cells row by row.
pub struct TileUpload {
    /// The tile.
    pub tile: usize,
    /// Its 64 × 64 cells, mm.
    pub cells: Vec<f32>,
}

/// What one frame of the 3D view draws.
pub struct Frame3d {
    /// The map's grid.
    pub grid: Grid,
    /// A map other than the last frame's: the atlas starts afresh.
    pub reset: bool,
    /// The tiles changed since the last frame.
    pub uploads: Vec<TileUpload>,
    /// Each tile drawn, with its stride, ordered by stride.
    pub instances: Vec<[u32; 2]>,
    /// The camera.
    pub view_projection: Matrix,
    /// The deepest cell of the finished job (the ramp's end), mm below the top.
    pub deepest: f32,
    /// Screen px per mm at the target (the rapids' dashes).
    pub px_per_mm: f32,
    /// The toolpath and the work area's outline, as line pairs.
    pub lines: Arc<[LineVertex]>,
    /// The tool at the play position, as triangles; empty without a play position.
    pub tool: Vec<ToolVertex>,
}

/// A job and its lines.
type HeldLines = (Arc<CncJob>, Arc<[LineVertex]>);

/// The 3D toggles, cameras and the levels as last read.
#[derive(Default)]
pub(in crate::session) struct ThreeD {
    /// The pages (manufacturing nodes) whose 3D is pressed: session state.
    pub(in crate::session) on: HashSet<NodeId>,
    cameras: HashMap<NodeId, OrbitView>,
    /// The levels and the map source they were read from.
    levels: RefCell<Option<(usize, Levels)>>,
    /// The lines of the last job drawn.
    lines: RefCell<Option<HeldLines>>,
}

impl std::fmt::Debug for ThreeD {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThreeD")
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

/// A colour as the shader's `vec4`.
fn rgba(c: RgbaColor) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

/// The lines of `job`: each cutting move solid in `--cut`, each rapid dashed in `--lane-line`,
/// then the work area's outline at Z = 0 in ink.
#[allow(clippy::cast_possible_truncation)] // the shader takes f32
fn job_lines(job: &CncJob, (width, height): (f64, f64)) -> Arc<[LineVertex]> {
    let cut = rgba(curvyo_render_core::OP_CUT);
    let lane = rgba(curvyo_render_core::OP_LANE_LINE);
    let ink = rgba(curvyo_render_core::OP_INK);
    let vertex = |p: WorkPoint, dash: f64, c: [f32; 4]| -> LineVertex {
        [
            p.x() as f32,
            p.y() as f32,
            p.z() as f32,
            dash as f32,
            c[0],
            c[1],
            c[2],
            c[3],
        ]
    };
    let mut out = Vec::new();
    let mut at = WorkPoint::mm(0.0, 0.0, 0.0);
    for m in &job.moves {
        let rapid = m.kind == MoveKind::Rapid;
        let mut along = 0.0;
        let mut from = at;
        for to in chords(at, m, ARC_TOLERANCE_MM) {
            let length = ((to.x() - from.x()).powi(2)
                + (to.y() - from.y()).powi(2)
                + (to.z() - from.z()).powi(2))
            .sqrt();
            let (a, b, c) = if rapid {
                (along, along + length, lane)
            } else {
                (-1.0, -1.0, cut)
            };
            out.push(vertex(from, a, c));
            out.push(vertex(to, b, c));
            along += length;
            from = to;
        }
        at = m.to;
    }
    let corners = [
        (0.0, 0.0),
        (width, 0.0),
        (width, height),
        (0.0, height),
        (0.0, 0.0),
    ];
    for pair in corners.windows(2) {
        out.push(vertex(WorkPoint::mm(pair[0].0, pair[0].1, 0.0), -1.0, ink));
        out.push(vertex(WorkPoint::mm(pair[1].0, pair[1].1, 0.0), -1.0, ink));
    }
    out.into()
}

impl Session {
    /// Whether the active CNC page shows its 3D view: its Toolpath view, Material and 3D are
    /// pressed (criterion 116).
    #[must_use]
    pub fn cnc_3d_on(&self) -> bool {
        self.active_cnc()
            .is_some_and(|page| self.cnc_3d_on_page(&page))
    }

    /// Whether `page` shows its 3D view.
    pub(in crate::session) fn cnc_3d_on_page(&self, page: &CncPage) -> bool {
        self.manufacturing.cnc.three_d.on.contains(&page.id)
            && self.cnc_material_on(page)
            && self.toolpath_view_pressed(page.id)
    }

    /// Presses or releases 3D on the active CNC page while its Material is on (criterion 116):
    /// session state, no step. Whether it is pressed now.
    pub fn toggle_cnc_3d(&mut self) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if !self.cnc_material_on(&page) {
            return false;
        }
        let on = &mut self.manufacturing.cnc.three_d.on;
        if on.remove(&page.id) {
            return false;
        }
        on.insert(page.id);
        true
    }

    /// Leaves 3D on every page: a press on a canvas tool (criterion 117, UX N50), Material
    /// turned off.
    pub(in crate::session) fn leave_cnc_3d(&mut self) {
        self.manufacturing.cnc.three_d.on.clear();
    }

    /// The camera of the active page in 3D, made at the start view on first use.
    fn cnc_camera(&mut self) -> Option<&mut OrbitView> {
        let page = self.active_cnc().filter(|p| self.cnc_3d_on_page(p))?;
        let size = (page.page.size.width.as_mm(), page.page.size.height.as_mm());
        Some(
            self.manufacturing
                .cnc
                .three_d
                .cameras
                .entry(page.id)
                .or_insert_with(|| OrbitView::new(size.0, size.1)),
        )
    }

    /// The canvas's CSS size: the 3D view fills it.
    fn canvas_size(&self) -> (f64, f64) {
        (self.canvas_css_width, self.viewport.canvas_size().1)
    }

    /// A drag of `dx`, `dy` CSS px in the 3D view: orbits, or pans with `pan` (Shift or the
    /// middle button). Whether the view took it.
    pub fn cnc_3d_drag(&mut self, dx: f64, dy: f64, pan: bool) -> bool {
        let (_, height) = self.canvas_size();
        let Some(camera) = self.cnc_camera() else {
            return false;
        };
        if pan {
            camera.pan_px(dx, dy, height);
        } else {
            camera.orbit_px(dx, dy);
        }
        true
    }

    /// The wheel in the 3D view: `notches` (up positive) zoom toward the pointer at CSS px
    /// `(x, y)`. Whether the view took it.
    pub fn cnc_3d_wheel(&mut self, notches: f64, x: f64, y: f64) -> bool {
        let size = self.canvas_size();
        let Some(camera) = self.cnc_camera() else {
            return false;
        };
        camera.zoom_at(1.25_f64.powf(notches), (x, y), size);
        true
    }

    /// A key in the focused 3D view (UX 25.3): the arrows orbit 15 degrees, + and − zoom 1.25
    /// times toward the centre, Home resets. Whether the view took it.
    pub fn cnc_3d_key(&mut self, key: &str) -> bool {
        let size = self.canvas_size();
        let centre = (size.0 / 2.0, size.1 / 2.0);
        let Some(camera) = self.cnc_camera() else {
            return false;
        };
        match key {
            "ArrowLeft" => camera.orbit_deg(15.0, 0.0),
            "ArrowRight" => camera.orbit_deg(-15.0, 0.0),
            "ArrowUp" => camera.orbit_deg(0.0, 15.0),
            "ArrowDown" => camera.orbit_deg(0.0, -15.0),
            "+" | "=" => camera.zoom_at(1.25, centre, size),
            "-" | "−" => camera.zoom_at(0.8, centre, size),
            "Home" => camera.reset(),
            _ => return false,
        }
        true
    }

    /// Reset view (criterion 117). Whether the view took it.
    pub fn cnc_3d_reset(&mut self) -> bool {
        self.cnc_3d_key("Home")
    }

    /// The camera of the active page in 3D, as the session holds it (the start view before
    /// any gesture).
    pub(in crate::session) fn cnc_camera_now(&self, page: &CncPage) -> OrbitView {
        self.manufacturing
            .cnc
            .three_d
            .cameras
            .get(&page.id)
            .copied()
            .unwrap_or_else(|| {
                OrbitView::new(page.page.size.width.as_mm(), page.page.size.height.as_mm())
            })
    }

    /// The frame of the 3D view for a surface of `aspect` (width / height), `None` while the
    /// active page is not in 3D or has no map yet.
    #[must_use]
    pub fn cnc_3d_frame(&self, aspect: f64) -> Option<Frame3d> {
        let page = self.active_cnc().filter(|p| self.cnc_3d_on_page(p))?;
        let view = self.held_cnc_job(&page);
        let camera = self.cnc_camera_now(&page);
        let size = (page.page.size.width.as_mm(), page.page.size.height.as_mm());
        let three_d = &self.manufacturing.cnc.three_d;
        let (grid, reset, uploads, instances, deepest) =
            self.with_cnc_map(&view, |map, job, source| {
                let mut held = three_d.levels.borrow_mut();
                let reset = held
                    .as_ref()
                    .is_none_or(|(s, l)| *s != source || l.grid() != map.grid());
                if reset {
                    *held = Some((source, Levels::new_unread(map.grid())));
                }
                let Some((_, levels)) = held.as_mut() else {
                    unreachable!("set above")
                };
                let uploads = levels
                    .update(map)
                    .into_iter()
                    .filter(|&t| !reset || map.tile_stamp(t) != 0)
                    .map(|tile| TileUpload {
                        tile,
                        cells: map.tile(tile).iter().map(|z| cell_f32(*z)).collect(),
                    })
                    .collect::<Vec<_>>();
                (
                    map.grid(),
                    reset,
                    uploads,
                    instances_of(levels),
                    job.deepest(),
                )
            })?;
        let lines = self.cnc_3d_lines(&view, size);
        let tool = self.cnc_3d_tool(&page, &view);
        #[allow(clippy::cast_possible_truncation)] // the shader takes f32
        Some(Frame3d {
            grid,
            reset,
            uploads,
            instances,
            view_projection: camera.view_projection(aspect),
            deepest: deepest.get() as f32,
            px_per_mm: camera.px_per_mm(self.canvas_size().1) as f32,
            lines,
            tool,
        })
    }

    /// Forgets what the GPU was handed: a frame that failed to draw lost its uploads, so the next
    /// frame starts the atlas afresh.
    pub fn forget_cnc_3d_upload(&self) {
        self.manufacturing.cnc.three_d.levels.replace(None);
    }

    /// The lines of `view`'s job, built once per job.
    fn cnc_3d_lines(&self, view: &CncJobView, size: (f64, f64)) -> Arc<[LineVertex]> {
        let mut held = self.manufacturing.cnc.three_d.lines.borrow_mut();
        if let Some((job, lines)) = held.as_ref()
            && Arc::ptr_eq(job, &view.job)
        {
            return Arc::clone(lines);
        }
        let lines = job_lines(&view.job, size);
        *held = Some((Arc::clone(&view.job), Arc::clone(&lines)));
        lines
    }

    /// The tool at the play position as triangles in work mm; none without a play position.
    fn cnc_3d_tool(&self, page: &CncPage, view: &CncJobView) -> Vec<ToolVertex> {
        let Some((index, at)) = self.manufacturing.cnc.play.and_then(|t| head_at(view, t)) else {
            return Vec::new();
        };
        let operation = view.job.moves[index].operation;
        let tool = view
            .tool_ids
            .get(operation)
            .map_or(&page.tools[0], |id| page.tool(id));
        tool_triangles(ToolShape::of(tool), Vec3::new(at.x(), at.y(), at.z()))
    }

    /// The warnings' markers of the active page in 3D, projected by its camera (UX 25.2).
    pub(in crate::session) fn cnc_3d_project(
        &self,
        page: &CncPage,
        at: WorkPoint,
    ) -> Option<(f64, f64)> {
        self.cnc_camera_now(page)
            .project(Vec3::new(at.x(), at.y(), at.z()), self.canvas_size())
    }
}

/// A cell's Z as the atlas holds it.
#[allow(clippy::cast_possible_truncation)] // a cell's Z is an f32 already
fn cell_f32(z: CellZ) -> f32 {
    z.get() as f32
}

/// Each tile and its stride, ordered by stride (one draw per stride).
#[allow(clippy::cast_possible_truncation)] // tiles and strides are far below 2^32
fn instances_of(levels: &Levels) -> Vec<[u32; 2]> {
    let count = levels.grid().tile_count();
    let mut out: Vec<[u32; 2]> = (0..count)
        .map(|t| [t as u32, levels.stride(t) as u32])
        .collect();
    out.sort_by_key(|i| (i[1], i[0]));
    out
}
