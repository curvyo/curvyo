//! What one frame of the CNC 3D preview panel hands the GPU (`specs/aavx-cnc-3d-preview-panel`
//! criteria 2, 6 to 9, 11, `adrs.md` PV1 to PV3, CN47): the map's changed tiles, the board's
//! walls, the toolpath lines with the selected operations highlighted and the tool.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::ops::Range;
use std::sync::Arc;

use curvyo_cnc_core::height_map::{
    Grid, HeightMap, Levels, MapJob, ToolShape, Wall, atlas_cells, walls,
};
use curvyo_cnc_core::{CncJob, MoveKind, WorkPoint};
use curvyo_render_core::RgbaColor;
use curvyo_ui_core::{Matrix, Vec3};

use super::super::Session;
use super::CncPage;
use super::arcs::{ARC_TOLERANCE_MM, chords};
use super::draw::head_at;
use super::job::CncJobView;
use super::material::Viewer;
use super::tool_mesh::tool_triangles;

/// One vertex of a toolpath line: position in work mm, the distance along a rapid in mm (−1 on
/// a cutting move: solid), the colour.
pub type LineVertex = [f32; 8];

/// One vertex of the tool: position in work mm and its face's normal.
pub type ToolVertex = [f32; 6];

/// One vertex of a wall: its lattice column and row, 1 at the wall's top and 0 at its bottom,
/// and its outward direction in X and Y.
pub type WallVertex = [f32; 5];

/// The share of full opacity of the cutting moves of operations not selected (UX §4).
const DIMMED: f32 = 0.35;

/// A tile of the atlas to upload: its index and its cells row by row.
pub struct TileUpload {
    /// The tile.
    pub tile: usize,
    /// Its 64 × 64 cells, mm (`OFF_STOCK` off the stock).
    pub cells: Vec<f32>,
}

/// What one frame of the panel draws.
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
    /// The board's underside: the stock's bottom, else the deepest cut (criteria 6, 8), mm.
    pub bottom: f32,
    /// Whether cells off the stock are left out of the top (a stock's outline, PV3).
    pub masked: bool,
    /// Screen px per mm at the target (the rapids' dashes).
    pub px_per_mm: f32,
    /// The toolpath and the work area's outline, as line pairs.
    pub lines: Arc<[LineVertex]>,
    /// The board's walls, as triangles.
    pub walls: Arc<[WallVertex]>,
    /// The tool at the play position, as triangles; empty without a play position.
    pub tool: Vec<ToolVertex>,
}

/// What the last frame was read from, so an unchanged panel draws nothing (criterion 11).
#[derive(Debug, Clone, PartialEq)]
struct FrameKey {
    camera: curvyo_ui_core::OrbitView,
    size: (u64, u64),
    play: Option<u64>,
    source: usize,
    lines: usize,
}

/// A job, the operations it lights and its lines.
type HeldLines = (Arc<CncJob>, Vec<usize>, Arc<[LineVertex]>);

/// The levels, lines and walls as last handed over, and the last frame's key.
#[derive(Default)]
pub(in crate::session) struct PanelCache {
    /// The levels and the map source they were read from.
    levels: Option<(usize, Levels)>,
    /// The lines of the last job and highlight drawn.
    lines: Option<HeldLines>,
    /// The walls of the last grid drawn.
    walls: Option<(Grid, Arc<[WallVertex]>)>,
    key: Option<FrameKey>,
}

/// A colour as the shader's `vec4`, its alpha times `alpha`.
fn rgba(c: RgbaColor, alpha: f32) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0 * alpha,
    ]
}

/// The moves of the job operations `operations` (their indices in the job), as move ranges
/// (criterion 9).
pub(in crate::session) fn highlight_moves(job: &CncJob, operations: &[usize]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for (k, m) in job.moves.iter().enumerate() {
        if !operations.contains(&m.operation) {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.end == k => last.end = k + 1,
            _ => out.push(k..k + 1),
        }
    }
    out
}

/// The lines of `job`: each cutting move solid in `--cut` (at 35 % when `lit` names other
/// operations, criterion 9), each rapid dashed in `--lane-line`, then the work area's outline at
/// Z = 0 in ink.
#[allow(clippy::cast_possible_truncation)] // the shader takes f32
fn job_lines(job: &CncJob, lit: &[usize], (width, height): (f64, f64)) -> Arc<[LineVertex]> {
    let lane = rgba(curvyo_render_core::OP_LANE_LINE, 1.0);
    let ink = rgba(curvyo_render_core::OP_INK, 1.0);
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
    let mut bright = vec![lit.is_empty(); job.moves.len()];
    for range in highlight_moves(job, lit) {
        bright[range].fill(true);
    }
    let mut out = Vec::new();
    let mut at = WorkPoint::mm(0.0, 0.0, 0.0);
    for (k, m) in job.moves.iter().enumerate() {
        let rapid = m.kind == MoveKind::Rapid;
        let alpha = if bright[k] { 1.0 } else { DIMMED };
        let cut = rgba(curvyo_render_core::OP_CUT, alpha);
        let mut along = 0.0;
        let mut from = at;
        for to in chords(at, m, ARC_TOLERANCE_MM) {
            let (dx, dy, dz) = (to.x() - from.x(), to.y() - from.y(), to.z() - from.z());
            let length = (dx * dx + dy * dy + dz * dz).sqrt();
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

/// The walls of `grid` as triangles: two per wall, its top reading its vertices' cells.
#[allow(clippy::cast_precision_loss)] // lattice indices are far below 2^24
fn wall_triangles(walls: &[Wall]) -> Arc<[WallVertex]> {
    let mut out = Vec::with_capacity(walls.len() * 6);
    for w in walls {
        let v = |(c, r): (usize, usize), top: f32| -> WallVertex {
            [
                c as f32,
                r as f32,
                top,
                f32::from(w.out.0),
                f32::from(w.out.1),
            ]
        };
        let (a0, a1, b0, b1) = (v(w.from, 0.0), v(w.from, 1.0), v(w.to, 0.0), v(w.to, 1.0));
        out.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
    }
    out.into()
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

/// The map's changed tiles for `levels`, which start afresh when `reset`.
fn uploads_of(map: &HeightMap, levels: &mut Levels, reset: bool) -> Vec<TileUpload> {
    levels
        .update(map)
        .into_iter()
        .filter(|&t| !reset || map.tile_stamp(t) != 0)
        .map(|tile| TileUpload {
            tile,
            cells: atlas_cells(map, tile),
        })
        .collect()
}

impl Session {
    /// The job operations (indices in the job) of the operations selected in the Operations tab.
    pub(in crate::session) fn cnc_panel_lit(
        &self,
        page: &CncPage,
        view: &CncJobView,
    ) -> Vec<usize> {
        let selected: Vec<usize> = page
            .operations
            .iter()
            .enumerate()
            .filter(|(_, op)| self.manufacturing.cnc.panels.highlight.contains(&op.id))
            .map(|(k, _)| k)
            .collect();
        view.list_index
            .iter()
            .enumerate()
            .filter(|(_, list)| selected.contains(list))
            .map(|(k, _)| k)
            .collect()
    }

    /// The frame of the active page's open panel; `None` while it is closed, has no map yet, or
    /// nothing changed since the last frame and `force` is off (drawing on demand, PV2).
    #[must_use]
    pub fn cnc_panel_frame(&self, force: bool) -> Option<Frame3d> {
        if !self.cnc_panel_open() {
            return None;
        }
        let page = self.cnc_panel_page()?;
        let view = self.held_cnc_job(&page);
        let camera = self.cnc_panel_camera_now(&page);
        let size = self.cnc_panel_size();
        let area = (page.page.size.width.as_mm(), page.page.size.height.as_mm());
        let t = self.cnc_panel_play_time(&page);
        let lit = self.cnc_panel_lit(&page, &view);
        let bottom_of = |job: &MapJob| match &page.stock {
            Some(s) => -s.thickness.as_mm(),
            // Without a stock the slab is as deep as the deepest cut, at least 1 mm (Proposal).
            None => job.deepest().get().min(-1.0),
        };
        let mut cache = self.manufacturing.cnc.panels.cache.borrow_mut();
        let cache = &mut *cache;
        let (grid, reset, uploads, instances, deepest, bottom, source) = self.with_cnc_map_of(
            &view,
            Viewer::Panel,
            t,
            usize::MAX,
            |map, job, source, _| {
                let reset = cache
                    .levels
                    .as_ref()
                    .is_none_or(|(s, l)| *s != source || l.grid() != map.grid());
                if reset {
                    cache.levels = Some((source, Levels::new_unread(map.grid())));
                }
                let Some((_, levels)) = cache.levels.as_mut() else {
                    unreachable!("set above")
                };
                let uploads = uploads_of(map, levels, reset);
                (
                    map.grid(),
                    reset,
                    uploads,
                    instances_of(levels),
                    job.deepest(),
                    bottom_of(job),
                    source,
                )
            },
        )?;
        let lines = match &cache.lines {
            Some((job, held, lines)) if Arc::ptr_eq(job, &view.job) && *held == lit => {
                Arc::clone(lines)
            }
            _ => {
                let lines = job_lines(&view.job, &lit, area);
                cache.lines = Some((Arc::clone(&view.job), lit, Arc::clone(&lines)));
                lines
            }
        };
        let walls = match &cache.walls {
            Some((g, w)) if *g == grid => Arc::clone(w),
            _ => {
                let w = wall_triangles(&walls(&grid));
                cache.walls = Some((grid.clone(), Arc::clone(&w)));
                w
            }
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a key only
        let key = FrameKey {
            camera,
            size: (size.0.to_bits(), size.1.to_bits()),
            play: t.map(f64::to_bits),
            source,
            lines: Arc::as_ptr(&lines).cast::<u8>() as usize,
        };
        let same = cache.key.as_ref() == Some(&key) && uploads.is_empty() && !reset;
        if same && !force {
            return None;
        }
        cache.key = Some(key);
        let tool = panel_tool(&page, &view, t);
        #[allow(clippy::cast_possible_truncation)] // the shader takes f32
        Some(Frame3d {
            masked: grid.stock_floor().is_some(),
            grid,
            reset,
            uploads,
            instances,
            view_projection: camera.view_projection(size.0 / size.1),
            deepest: deepest.get() as f32,
            bottom: bottom as f32,
            px_per_mm: camera.px_per_mm(size.1) as f32,
            lines,
            walls,
            tool,
        })
    }

    /// Forgets what the GPU was handed: a frame that failed to draw lost its uploads, a closed
    /// panel freed its atlas, a new device has none; the next frame starts afresh.
    pub fn forget_cnc_panel_upload(&self) {
        let mut cache = self.manufacturing.cnc.panels.cache.borrow_mut();
        cache.levels = None;
        cache.key = None;
    }

    /// Draws the panel's next frame even though nothing in it changed (a resized surface).
    pub fn redraw_cnc_panel(&self) {
        self.manufacturing.cnc.panels.cache.borrow_mut().key = None;
    }

    /// `at` (work mm) projected by `page`'s panel camera, in CSS px of the surface.
    pub(in crate::session) fn cnc_panel_project(
        &self,
        page: &CncPage,
        at: WorkPoint,
    ) -> Option<(f64, f64)> {
        self.cnc_panel_camera_now(page)
            .project(Vec3::new(at.x(), at.y(), at.z()), self.cnc_panel_size())
    }
}

/// The tool at play time `t` as triangles in work mm; none without a play position.
fn panel_tool(page: &CncPage, view: &CncJobView, t: Option<f64>) -> Vec<ToolVertex> {
    let Some((index, at)) = t.and_then(|t| head_at(view, t)) else {
        return Vec::new();
    };
    let operation = view.job.moves[index].operation;
    let tool = view
        .tool_ids
        .get(operation)
        .map_or(&page.tools[0], |id| page.tool(id));
    tool_triangles(ToolShape::of(tool), Vec3::new(at.x(), at.y(), at.z()))
}
