//! The material simulation of the active CNC page (`specs/0161-cnc-output` slice 9, `adrs.md`
//! CN44 to CN46, `ux-notes.md` 24): the Material toggle, the height map built in ticks off the
//! frame path from the chords that time the job, the map at the play time, its readouts and
//! the warnings found on it.

use std::cell::{OnceCell, RefCell};
use std::collections::HashSet;
use std::sync::Arc;

use curvyo_cnc_core::height_map::{
    Grid, MapAt, MapBuild, MapJob, MapPlay, MapTool, MapWarning, TICK_VISITS, WarningKind,
    segments_of,
};
use curvyo_cnc_core::{CncJob, GcodeHeader, move_lines};
use curvyo_document_core::NodeId;

use super::super::Session;
use super::CncPage;
use super::arcs::{ARC_TOLERANCE_MM, chords};
use super::draw::head_fraction;
use super::job::CncJobView;
use super::map_tiles::MapTiles;

/// A job's map, as far as it is built.
struct Built {
    /// Which build it is, for the drawn tiles' key.
    id: usize,
    /// The job it was built from (by identity).
    job: Arc<CncJob>,
    /// The grid it was built over, with the page's stock (criterion 128).
    grid: Grid,
    build: MapBuild,
    /// Each move's G-code line, read once a warning needs it.
    lines: OnceCell<Vec<usize>>,
}

/// The builds and the map at the play time.
#[derive(Default)]
struct Held {
    /// The last finished build; drawn until the next one is done (UX 24.1, Busy).
    done: Option<Built>,
    /// The build of the current job while it runs.
    building: Option<Built>,
    /// The map at the play time and the build it was moved on.
    play: Option<(usize, MapPlay)>,
    next_id: usize,
}

/// The Material toggles and the map.
#[derive(Default)]
pub(in crate::session) struct Material {
    /// The pages (manufacturing nodes) whose Material is pressed: session state.
    pub(in crate::session) on: HashSet<NodeId>,
    held: RefCell<Held>,
    pub(in crate::session) tiles: MapTiles,
}

impl std::fmt::Debug for Material {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Material")
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

/// The grid of `page`'s map: its work area, with Stock on material only on the stock
/// (criterion 128).
fn map_grid(page: &CncPage) -> Grid {
    let size = page.page.size;
    let grid = Grid::for_area(size.width.as_mm(), size.height.as_mm());
    page.stock.map_or(grid, |s| {
        let (x, y) = (s.x.as_mm(), s.y.as_mm());
        grid.with_stock(
            (x, y),
            (x + s.width.as_mm(), y + s.length.as_mm()),
            s.thickness.as_mm(),
            s.into_bed.as_mm(),
        )
    })
}

/// Whether `built` is the map of `view`'s job over `grid`.
fn is_of(built: &Built, view: &CncJobView, grid: Grid) -> bool {
    Arc::ptr_eq(&built.job, &view.job) && built.grid == grid
}

/// The map job of `view` on `page`: the work area's grid, each job operation's tool, the moves
/// as the chords the Toolpath view draws and the planner times (criterion 112).
fn map_job(page: &CncPage, view: &CncJobView) -> MapJob {
    let tools: Vec<MapTool> = view
        .tool_ids
        .iter()
        .map(|id| MapTool::of(page.tool(id)))
        .collect();
    let tool_of: Vec<usize> = (0..tools.len()).collect();
    let tools = if tools.is_empty() {
        vec![MapTool::of(&page.tools[0])]
    } else {
        tools
    };
    let grid = map_grid(page);
    let segments = segments_of(&view.job, &tool_of, |from, m| {
        chords(from, m, ARC_TOLERANCE_MM)
    });
    MapJob::new(grid, tools, segments)
}

/// Where on `map`'s segments the play time `t` lies (the tool marker's place); the end
/// without a time.
fn map_at(map: &MapJob, view: &CncJobView, t: Option<f64>) -> MapAt {
    match t.and_then(|t| head_fraction(view, t)) {
        Some((index, f)) => map.at(index, f),
        None => map.at(usize::MAX, 0.0),
    }
}

/// "−4.20 mm".
pub(in crate::session) fn depth_text(z: f64) -> String {
    format!("{z:.2} mm").replace('-', "−")
}

impl Session {
    /// Whether the Material of CNC page `page` is pressed.
    pub(in crate::session) fn cnc_material_on(&self, page: &CncPage) -> bool {
        self.manufacturing.cnc.material.on.contains(&page.id)
    }

    /// Presses or releases Material on the active CNC page (criterion 106): session state, no
    /// step. Whether it is pressed now; `false` on another page.
    pub fn toggle_cnc_material(&mut self) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        let on = &mut self.manufacturing.cnc.material.on;
        if on.remove(&page.id) {
            // Material off leaves 3D (`ux-notes.md` 25.1).
            self.manufacturing.cnc.three_d.on.remove(&page.id);
            return false;
        }
        on.insert(page.id);
        true
    }

    /// Starts the build of the active CNC page's job when its map is not built or building.
    /// Whether a build runs.
    fn cnc_material_sync(&self) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        let view = self.held_cnc_job(&page);
        let grid = map_grid(&page);
        let mut held = self.manufacturing.cnc.material.held.borrow_mut();
        if held.done.as_ref().is_some_and(|d| is_of(d, &view, grid)) {
            held.building = None;
            return false;
        }
        if held
            .building
            .as_ref()
            .is_none_or(|b| !is_of(b, &view, grid))
        {
            held.next_id += 1;
            let id = held.next_id;
            held.building = Some(Built {
                id,
                job: Arc::clone(&view.job),
                grid,
                build: MapBuild::new(Arc::new(map_job(&page, &view))),
                lines: OnceCell::new(),
            });
        }
        true
    }

    /// Whether the active CNC page's map is being built (the host ticks it, as a pending job).
    pub(in crate::session) fn cnc_material_pending(&self) -> bool {
        self.cnc_material_sync()
    }

    /// One tick of the build: [`TICK_VISITS`] cell visits. Whether the build was finished by
    /// this call, so the host reads the views again.
    pub(in crate::session) fn cnc_material_advance(&self) -> bool {
        if !self.cnc_material_sync() {
            return false;
        }
        let mut held = self.manufacturing.cnc.material.held.borrow_mut();
        let Some(built) = held.building.as_mut() else {
            return false;
        };
        if !built.build.step(TICK_VISITS) {
            return false;
        }
        held.done = held.building.take();
        held.play = None;
        true
    }

    /// Calls `f` with the map to draw and its job and source id: the finished build's map at
    /// the play time (at its end when it is an older job's), else the running build's map as far
    /// as it is built; `None` before any build.
    pub(in crate::session) fn with_cnc_map<R>(
        &self,
        view: &CncJobView,
        f: impl FnOnce(&curvyo_cnc_core::height_map::HeightMap, &MapJob, usize) -> R,
    ) -> Option<R> {
        let mut held = self.manufacturing.cnc.material.held.borrow_mut();
        let held = &mut *held;
        if let Some(done) = &held.done {
            let map = done.build.job();
            let t = Arc::ptr_eq(&done.job, &view.job)
                .then_some(self.manufacturing.cnc.play)
                .flatten();
            let at = if Arc::ptr_eq(&done.job, &view.job) {
                map_at(map, view, t)
            } else {
                map.at(usize::MAX, 0.0)
            };
            let play = match &mut held.play {
                Some((id, play)) if *id == done.id => play,
                slot => &mut slot.insert((done.id, MapPlay::new(map.grid()))).1,
            };
            if play.at() != at {
                play.go_to(&done.build, at);
            }
            return Some(f(play.map(), map, done.id));
        }
        let building = held.building.as_ref()?;
        Some(f(
            building.build.map(),
            building.build.job(),
            usize::MAX - building.id,
        ))
    }

    /// Whether the active page's map is still being built for its current job.
    pub(in crate::session) fn cnc_material_building(&self) -> bool {
        self.manufacturing
            .cnc
            .material
            .held
            .borrow()
            .building
            .is_some()
    }

    /// "Removed: 12.4 cm³" of the map at the play time (criterion 109), `None` before a map.
    pub(in crate::session) fn cnc_removed_text(&self, view: &CncJobView) -> Option<String> {
        self.with_cnc_map(view, |map, _, _| {
            format!("Removed: {:.1} cm³", map.removed().cm3())
        })
    }

    /// The warnings of `view`'s finished map with each move's G-code line: the first of each
    /// kind, then every one (the markers); empty while the map is building.
    pub(in crate::session) fn cnc_material_warnings(
        &self,
        page: &CncPage,
        view: &CncJobView,
    ) -> Vec<(MapWarning, usize)> {
        let grid = map_grid(page);
        let held = self.manufacturing.cnc.material.held.borrow();
        let Some(done) = held.done.as_ref().filter(|d| is_of(d, view, grid)) else {
            return Vec::new();
        };
        let warnings = done.build.warnings();
        if warnings.is_empty() {
            return Vec::new();
        }
        let lines = done.lines.get_or_init(|| {
            let tool = view.list_index.first().map_or(&page.tools[0], |&list| {
                page.tool(&page.settings_of(&page.operations[list]).0.tool)
            });
            let rpm = view.job.runs.first().map_or(tool.rpm, |run| run.tool.rpm);
            let header = GcodeHeader {
                page: &page.page.name,
                tool,
                safe: page.copy.values.safe_height,
                change: &page.copy.values.change,
            };
            move_lines(&view.job, &header, page.copy.values.output_format, rpm)
        });
        warnings
            .iter()
            .map(|w| (*w, lines.get(w.move_index).copied().unwrap_or(0)))
            .collect()
    }

    /// The warn checks of the map (criterion 110): the first warning of each kind, its line the
    /// button that moves the play slider there.
    pub(in crate::session) fn cnc_material_checks(
        &self,
        page: &CncPage,
        view: &CncJobView,
    ) -> Vec<serde_json::Value> {
        let warnings = self.cnc_material_warnings(page, view);
        [
            WarningKind::RapidIntoMaterial,
            WarningKind::DeeperThanStepDown,
            WarningKind::CutIntoBed,
        ]
        .iter()
        .filter_map(|&kind| warnings.iter().find(|(w, _)| w.kind == kind))
        .map(|(w, line)| {
            serde_json::json!({
                "severity": "warn",
                "text": w.text(*line),
                "items": [],
                "operation": null,
                "move": w.move_index,
            })
        })
        .collect()
    }

    /// A press on a warning's line or marker (criterion 110, UX N49): the Toolpath view and
    /// Material turn on, Play pauses and the slider moves to the start of move `index`. Whether
    /// the page took it.
    pub fn cnc_show_move(&mut self, index: usize) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        let view = self.held_cnc_job(&page);
        if index >= view.job.moves.len() {
            return false;
        }
        if !self.toolpath_view_pressed(page.id) {
            self.toggle_toolpath_view(&page.page.id);
        }
        self.manufacturing.cnc.material.on.insert(page.id);
        self.pause_play();
        let start = index
            .checked_sub(1)
            .and_then(|k| view.move_end.get(k).copied())
            .unwrap_or(0.0);
        let total = view.total.get();
        let fraction = if total > 0.0 { start / total } else { 0.0 };
        self.set_play_position(fraction);
        true
    }

    /// The depth readout at the pointer (criterion 106): "−4.20 mm" over the work area while
    /// the Toolpath view and Material are on and no button is down.
    pub(in crate::session) fn cnc_material_readout(
        &self,
    ) -> Option<super::super::shapes::LiveReadout> {
        if self.button_down {
            return None;
        }
        let anchor = self.pointer_position?;
        let page = self.active_cnc()?;
        if !self.toolpath_view_pressed(page.id) || !self.cnc_material_on(&page) {
            return None;
        }
        let view = self.held_cnc_job(&page);
        let height = page.page.size.height.as_mm();
        let (x, y) = (anchor.x - page.page.origin.x, anchor.y - page.page.origin.y);
        let z = self.with_cnc_map(&view, |map, _, _| map.z_at(x, height - y))??;
        Some(super::super::shapes::LiveReadout {
            text: depth_text(if z.get() > -0.005 { 0.0 } else { z.get() }),
            anchor,
        })
    }
}

/// A warning's marker on the map (UX 24.3), in canvas CSS px.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MaterialMarker {
    /// Its centre.
    pub x: f64,
    /// Its centre.
    pub y: f64,
    /// The check text (its tooltip).
    pub text: String,
    /// The move a press moves the slider to.
    #[serde(rename = "move")]
    pub move_index: usize,
}

impl Session {
    /// The warnings' markers while the Toolpath view and Material are on (criterion 110).
    #[must_use]
    pub fn cnc_material_markers(&self) -> Vec<MaterialMarker> {
        let Some(page) = self.active_cnc() else {
            return Vec::new();
        };
        if !self.toolpath_view_pressed(page.id) || !self.cnc_material_on(&page) {
            return Vec::new();
        }
        let view = self.held_cnc_job(&page);
        let (origin, height) = (page.page.origin, page.page.size.height.as_mm());
        let transform = self.view();
        let three_d = self.cnc_3d_on_page(&page);
        self.cnc_material_warnings(&page, &view)
            .into_iter()
            .filter_map(|(w, line)| {
                // In 3D the marker sits where the camera shows the move (`ux-notes.md` 25.2).
                let (x, y) = if three_d {
                    self.cnc_3d_project(&page, w.at)?
                } else {
                    transform.document_to_screen(curvyo_document_core::Point::new(
                        origin.x + w.at.x(),
                        origin.y + height - w.at.y(),
                    ))
                };
                Some(MaterialMarker {
                    x,
                    y,
                    text: w.text(line),
                    move_index: w.move_index,
                })
            })
            .collect()
    }

    /// [`Session::cnc_material_markers`] as JSON (`[{"x", "y", "text", "move"}]`).
    #[must_use]
    pub fn cnc_material_markers_json(&self) -> String {
        serde_json::to_string(&self.cnc_material_markers()).unwrap_or_else(|_| "[]".to_owned())
    }
}

#[cfg(test)]
impl Session {
    /// Holds `map` as the finished map of the active page's current job (a hand-made segment
    /// list, so a test reaches warnings no built job raises).
    pub(in crate::session) fn hold_cnc_map_for_tests(&self, map: MapJob) {
        let page = self.active_cnc().unwrap();
        let view = self.held_cnc_job(&page);
        let mut build = MapBuild::new(Arc::new(map));
        assert!(build.step(usize::MAX));
        let mut held = self.manufacturing.cnc.material.held.borrow_mut();
        held.next_id += 1;
        held.done = Some(Built {
            id: held.next_id,
            job: Arc::clone(&view.job),
            grid: map_grid(&page),
            build,
            lines: OnceCell::new(),
        });
        held.building = None;
        held.play = None;
    }
}
