//! Snapping state for a drag in flight (`specs/0060-snapping`, `adrs.md`
//! decisions 3 to 5): reads the document's settings, gathers the target list
//! once at the press, holds the ephemeral result for drawing, and drops it on
//! release/Escape/tool change.

use std::sync::Arc;

use std::collections::HashSet;

use curvyo_document_core::{AnchorId, DocumentSnapping, DocumentVersion, NodeId, Page, Point};
use curvyo_ui_core::{SnapExclusions, SnapProbe, SnapResult, SnapSettings, SnapState, SnapTargets};

use super::object_cache::DocumentRead;

/// The gathered targets and the resolved settings of a drag in flight.
#[derive(Debug, Clone)]
pub struct SnappingDrag {
    /// The settings resolved with the current zoom.
    settings: SnapSettings,
    /// The flat list built once at the press, kept for the drag's whole life.
    targets: SnapTargets,
    /// The pages read at the press (and after a version change), for grid snapping: no
    /// document read per frame (`specs/0090-grid` criterion 15).
    pages: Vec<Page>,
    /// The moving selection's grid snap points for the Nodes choice, at the press.
    grid_nodes: Vec<Point>,
    /// The one held target per axis, ephemeral.
    state: SnapState,
    /// The last resolved result, for the marker.
    last_result: SnapResult,
    nodes_only: bool,
    boxes: Option<HashSet<NodeId>>,
    nodes: Option<HashSet<NodeId>>,
    anchors: HashSet<(NodeId, AnchorId)>,
    /// The Active fixtures' targets of this drag, kept through a regather (`specs/0102`).
    fixture_targets: Vec<curvyo_ui_core::SnapTarget>,
}

impl SnappingDrag {
    /// Builds the target list from `read` and `pages` with the given settings,
    /// excluding `excluded` nodes and anchors.
    pub fn new(
        read: &DocumentRead,
        pages: &[Page],
        settings: SnapSettings,
        exclusions: SnapExclusions<'_>,
        (artwork, clips): (
            &curvyo_ui_core::VariableArtworkLookup<'_>,
            &curvyo_ui_core::ClipMask,
        ),
    ) -> Self {
        let all = SnapSettings {
            objects: true,
            guides: true,
            nodes: true,
            page: true,
            ..settings
        };
        let targets = SnapTargets::gather_pages_with_artwork(
            &read.nodes,
            pages,
            &all,
            exclusions,
            artwork,
            clips,
        );
        let mut anchors = exclusions.anchors.cloned().unwrap_or_default();
        anchors.extend(exclusions.anchor);
        Self {
            settings,
            targets,
            pages: pages.to_vec(),
            grid_nodes: Vec::new(),
            state: SnapState::default(),
            last_result: SnapResult::default(),
            nodes_only: false,
            boxes: exclusions.boxes.cloned(),
            nodes: exclusions.nodes.cloned(),
            anchors,
            fixture_targets: Vec::new(),
        }
    }

    /// The last resolved result, for drawing the marker.
    pub fn last_result(&self) -> &SnapResult {
        &self.last_result
    }
}

/// The session's snapping state: the stored settings, the drag in flight, and
/// the resolved settings for the panel.
#[derive(Debug)]
pub struct SnappingState {
    /// The document's stored settings, read at open and after every peer
    /// change.
    stored: DocumentSnapping,
    /// The drag in flight, if any.
    drag: Option<SnappingDrag>,
    pub(super) version: Option<DocumentVersion>,
}

impl SnappingState {
    /// A fresh state with the defaults.
    pub fn new(stored: DocumentSnapping) -> Self {
        Self {
            stored,
            drag: None,
            version: None,
        }
    }

    /// Updates the stored settings (a peer wrote them).
    pub fn update_stored(&mut self, stored: DocumentSnapping) {
        self.stored = stored;
    }

    /// Whether a drag is in flight.
    pub fn drag_in_flight(&self) -> bool {
        self.drag.is_some()
    }

    /// Begins a drag with the current zoom (`mm_per_px = 1 / view.scale()`),
    /// gathering targets from `read` and `pages`, excluding `exclusions`, a clip group of
    /// `boxes.1` by its visible region (`specs/0067-clipping` criterion 9).
    pub fn begin_drag(
        &mut self,
        read: &DocumentRead,
        pages: &[Page],
        mm_per_px: f64,
        exclusions: SnapExclusions<'_>,
        boxes: (
            &curvyo_ui_core::VariableArtworkLookup<'_>,
            &curvyo_ui_core::ClipMask,
        ),
    ) {
        let settings = SnapSettings::from_document(self.stored, mm_per_px);
        self.drag = Some(SnappingDrag::new(read, pages, settings, exclusions, boxes));
    }

    /// The last resolved result, for drawing the marker.
    pub fn last_result(&self) -> Option<&SnapResult> {
        self.drag.as_ref().map(SnappingDrag::last_result)
    }

    /// The moving selection's grid snap points for the Nodes choice, at the press.
    pub(super) fn grid_nodes(&self) -> &[Point] {
        self.drag.as_ref().map_or(&[], |drag| &drag.grid_nodes)
    }

    pub(super) fn set_nodes_only(&mut self, enabled: bool) {
        if let Some(drag) = &mut self.drag {
            drag.nodes_only = enabled;
        }
    }

    /// Adds the Active fixtures' targets to the drag in flight (`specs/0102` criteria 24, 27).
    pub(super) fn set_fixture_targets(&mut self, extra: Vec<curvyo_ui_core::SnapTarget>) {
        if let Some(drag) = &mut self.drag {
            drag.fixture_targets = extra;
            drag.targets = with_fixtures(&drag.targets, &drag.fixture_targets);
        }
    }

    /// Ends the drag (release, Escape, tool change).
    pub fn end_drag(&mut self) {
        self.drag = None;
    }
}

mod records;
pub use records::{SnappingSettingsRecord, SnappingToolbarRecord};

/// `targets` without any fixture target, then `fixtures`.
fn with_fixtures(targets: &SnapTargets, fixtures: &[curvyo_ui_core::SnapTarget]) -> SnapTargets {
    let mut entries: Vec<curvyo_ui_core::SnapTarget> = targets
        .entries()
        .iter()
        .filter(|t| t.kind != curvyo_ui_core::TargetKind::Fixture)
        .copied()
        .collect();
    entries.extend_from_slice(fixtures);
    SnapTargets::new(entries)
}

impl super::Session {
    /// Starts a snapping drag for the current selection, gathering targets from the current
    /// document read. Called when a move or resize drag begins.
    pub(super) fn begin_snapping_drag_for_selection(&mut self) {
        let read = self.object_cache.read(&self.document, true, &self.fonts);
        let pages = self.document.pages();
        let mm_per_px = 1.0 / self.viewport.view().scale();
        let mut excluded_boxes = std::collections::HashSet::new();
        let mut excluded_nodes = std::collections::HashSet::new();
        for id in self.selection.ids() {
            excluded_boxes.insert(*id);
            excluded_nodes.insert(*id);
        }
        let exclusions = SnapExclusions {
            boxes: Some(&excluded_boxes),
            nodes: Some(&excluded_nodes),
            anchor: None,
            anchors: None,
        };
        let artwork = self.frozen_width_artwork();
        let clips = self.clip_mask(&read, self.context_group());
        self.snapping.update_stored(self.document.snapping());
        self.snapping.begin_drag(
            &read,
            &pages,
            mm_per_px,
            exclusions,
            (
                &|path| {
                    artwork
                        .get(&path.id)
                        .filter(|(source, _)| source == path)
                        .map(|(_, result)| Arc::clone(result))
                },
                &clips,
            ),
        );
        if let Some(drag) = &mut self.snapping.drag {
            drag.grid_nodes = curvyo_ui_core::grid_snap_nodes(&read.nodes, &excluded_boxes);
        }
        self.snapping.version = Some(self.document.version());
        let fixtures = self.fixture_snap_targets(false);
        if !fixtures.is_empty() {
            self.snapping.set_fixture_targets(fixtures);
        }
    }

    /// Starts a snapping drag for shape creation, gathering targets from the current
    /// document read. No boxes or nodes are excluded.
    pub(super) fn begin_snapping_drag_for_shape(&mut self) {
        let blocked_layer = self.context_group().is_none()
            && self
                .active_layer()
                .and_then(|id| self.document.node_registers(id))
                .is_some_and(|layer| !layer.visible || layer.locked);
        if self.document_preview_active() || blocked_layer {
            self.end_snapping_drag();
            return;
        }
        if self.snapping.drag.as_ref().is_some_and(|context| {
            context.boxes.is_none()
                && context.nodes.is_none()
                && context.anchors.is_empty()
                && !context.nodes_only
        }) && self.snapping.version.as_ref() == Some(&self.document.version())
        {
            return;
        }
        let read = self.object_cache.read(&self.document, true, &self.fonts);
        let pages = self.document.pages();
        let mm_per_px = 1.0 / self.viewport.view().scale();
        let exclusions = SnapExclusions {
            boxes: None,
            nodes: None,
            anchor: None,
            anchors: None,
        };
        let artwork = self.frozen_width_artwork();
        let clips = self.clip_mask(&read, self.context_group());
        self.snapping.update_stored(self.document.snapping());
        self.snapping.begin_drag(
            &read,
            &pages,
            mm_per_px,
            exclusions,
            (
                &|path| {
                    artwork
                        .get(&path.id)
                        .filter(|(source, _)| source == path)
                        .map(|(_, result)| Arc::clone(result))
                },
                &clips,
            ),
        );
        self.snapping.version = Some(self.document.version());
    }

    /// Resolves snapping for a move drag with the given probe (the raw position and box features).
    /// Returns the snap result, which includes the offset to apply.
    pub(super) fn resolve_snapping(&mut self, probe: &SnapProbe) -> SnapResult {
        self.resolve_snapping_direction(probe, None)
    }

    pub(super) fn resolve_snapping_direction(
        &mut self,
        probe: &curvyo_ui_core::SnapProbe,
        direction: Option<curvyo_document_core::Vec2>,
    ) -> curvyo_ui_core::SnapResult {
        // Creation, resize and single points snap the point under the pointer to the grid
        // (`specs/0090-grid` criterion 11): every real point of the probe.
        let grid_points: Vec<Point> = probe
            .points
            .iter()
            .filter_map(|&(x, y)| Some(Point::new(probe.x.get(x)?.value, probe.y.get(y)?.value)))
            .collect();
        self.resolve_snapping_grid(probe, &grid_points, direction)
    }

    /// Resolves snapping for `probe` against the indexed targets and for `grid_points` against
    /// the page grids (`specs/0090-grid` criteria 11 to 15).
    pub(super) fn resolve_snapping_grid(
        &mut self,
        probe: &curvyo_ui_core::SnapProbe,
        grid_points: &[Point],
        direction: Option<curvyo_document_core::Vec2>,
    ) -> curvyo_ui_core::SnapResult {
        self.snapping.update_stored(self.document.snapping());
        let version = self.document.version();
        if self.snapping.drag.is_some() && self.snapping.version.as_ref() != Some(&version) {
            let read = self.document_read();
            let pages = self.document.pages();
            let artwork = self.frozen_width_artwork();
            let clips = self.clip_mask(&read, self.context_group());
            if let Some(drag) = &mut self.snapping.drag {
                let all = SnapSettings {
                    objects: true,
                    guides: true,
                    nodes: true,
                    page: true,
                    ..drag.settings
                };
                drag.targets = SnapTargets::gather_pages_with_artwork(
                    &read.nodes,
                    &pages,
                    &all,
                    SnapExclusions {
                        boxes: drag.boxes.as_ref(),
                        nodes: drag.nodes.as_ref(),
                        anchor: None,
                        anchors: Some(&drag.anchors),
                    },
                    &|path| {
                        artwork
                            .get(&path.id)
                            .filter(|(source, _)| source == path)
                            .map(|(_, result)| Arc::clone(result))
                    },
                    &clips,
                );
                if !drag.fixture_targets.is_empty() {
                    drag.targets = with_fixtures(&drag.targets, &drag.fixture_targets);
                }
                drag.state.clear();
                drag.pages = pages;
            }
            self.snapping.version = Some(version);
        }
        let mm_per_px = 1.0 / self.view().scale();
        let effective_enabled = self.snapping_effective_enabled();
        if let Some(drag) = &mut self.snapping.drag {
            drag.settings = SnapSettings::from_document(self.document.snapping(), mm_per_px);
            if drag.nodes_only {
                drag.settings.objects = false;
                drag.settings.guides = false;
                drag.settings.page = false;
                drag.settings.grid = false;
            }
            drag.settings.enabled = effective_enabled;
        }
        let scale = self.view().scale();
        if let Some(drag) = &mut self.snapping.drag {
            let grid = curvyo_ui_core::GridSnapInput {
                pages: &drag.pages,
                points: grid_points,
                scale,
            };
            let result = curvyo_ui_core::resolve_with_grid(
                &drag.settings,
                &drag.targets,
                probe,
                &grid,
                direction,
                &mut drag.state,
            );
            drag.last_result = result.clone();
            result
        } else {
            SnapResult::default()
        }
    }

    /// Ends the snapping drag (release, Escape, tool change).
    pub(super) fn end_snapping_drag(&mut self) {
        self.snapping.end_drag();
    }

    /// Current modifier override, without changing the document switch.
    pub(super) fn snapping_effective_enabled(&self) -> bool {
        let stored = self.document.snapping();
        if !stored.x && !stored.y {
            return false;
        }
        if (self.workbench() == super::Workbench::Sketch
            && (self.sketch_tool() != super::SketchTool::Select
                || self
                    .sketch
                    .drag
                    .as_ref()
                    .is_some_and(|drag| drag.handle.is_none())))
            || (self.tool == super::Tool::Select && self.select.move_in_flight())
            || matches!(
                self.tool,
                super::Tool::Pen
                    | super::Tool::Rectangle
                    | super::Tool::Ellipse
                    | super::Tool::PolygonStar
            )
        {
            stored.enabled != self.held.alt
        } else {
            stored.enabled && !(self.held.ctrl && self.held.alt)
        }
    }

    /// A drawing press or idle hover shares one cached indexed context.
    pub(super) fn snap_creation_point(&mut self, point: Point) -> Point {
        self.begin_snapping_drag_for_shape();
        point.translated(self.resolve_snapping(&SnapProbe::point(point)).offset)
    }

    /// Whether snapping is temporarily suppressed by the current modifiers.
    pub(super) fn snapping_suspended(&self) -> bool {
        self.document.snapping().enabled && !self.snapping_effective_enabled()
    }

    /// The last snap result, for drawing the marker.
    pub(super) fn snap_result(&self) -> Option<&curvyo_ui_core::SnapResult> {
        self.snapping.last_result()
    }

    /// The snapping settings as a record.
    #[must_use]
    pub fn snapping_settings(&self) -> SnappingSettingsRecord {
        SnappingSettingsRecord::new(self.document.snapping())
    }

    /// The snapping toolbar state for the panel header.
    #[must_use]
    pub fn snapping_toolbar(&self) -> SnappingToolbarRecord {
        let stored = self.document.snapping();
        let suspended = self.snapping_suspended();
        let has_drag = self.button_down || self.operation_in_flight();
        SnappingToolbarRecord::new(stored, suspended, has_drag)
    }

    /// Toggles snapping enabled state. Returns the new state.
    pub fn toggle_snapping(&mut self) -> bool {
        let mut settings = self.document.snapping();
        settings.enabled = !settings.enabled;
        self.set_snapping(settings);
        self.document.snapping().enabled
    }

    /// Sets the Grid target switch (`specs/0090-grid` criterion 10). Returns whether anything
    /// changed.
    pub fn set_snapping_grid(&mut self, grid: bool) -> bool {
        let settings = self.document.snapping();
        self.set_snapping(curvyo_document_core::DocumentSnapping { grid, ..settings })
    }

    /// Sets the Fixtures target switch (`specs/0102-laser-fixtures` criterion 24): the register
    /// `snapping_fixtures`, one step. Returns whether anything changed.
    pub fn set_snapping_fixtures(&mut self, fixtures: bool) -> bool {
        let settings = self.document.snapping();
        self.set_snapping(curvyo_document_core::DocumentSnapping {
            fixtures,
            ..settings
        })
    }

    /// Sets the Centres target switch (`specs/0113-fixture-sets-and-pins` criterion 30): the
    /// register `snapping_centres`, one step. Returns whether anything changed.
    pub fn set_snapping_centres(&mut self, centres: bool) -> bool {
        let settings = self.document.snapping();
        self.set_snapping(curvyo_document_core::DocumentSnapping {
            centres,
            ..settings
        })
    }

    /// Sets the grid snap point, `"centre"`, `"box"` or `"nodes"` (criterion 11). Returns
    /// whether anything changed; an unknown name changes nothing.
    pub fn set_snapping_grid_point(&mut self, name: &str) -> bool {
        let Some(grid_point) = curvyo_document_core::GridSnapPoint::parse(name) else {
            return false;
        };
        let settings = self.document.snapping();
        self.set_snapping(curvyo_document_core::DocumentSnapping {
            grid_point,
            ..settings
        })
    }

    /// Sets snapping target kinds. Returns whether anything changed.
    #[allow(clippy::fn_params_excessive_bools)] // Host API exposes independent target switches.
    pub fn set_snapping_targets(
        &mut self,
        objects: bool,
        guides: bool,
        nodes: bool,
        page: bool,
    ) -> bool {
        let mut settings = self.document.snapping();
        if settings.objects == objects
            && settings.guides == guides
            && settings.nodes == nodes
            && settings.page == page
        {
            return false;
        }
        settings.objects = objects;
        settings.guides = guides;
        settings.nodes = nodes;
        settings.page = page;
        self.set_snapping(settings)
    }
}
impl super::Session {
    pub(super) fn snap_marker_list(&self) -> curvyo_render_core::DrawList {
        if !self.snapping_effective_enabled() {
            return curvyo_render_core::DrawList::default();
        }
        let Some(result) = self.snap_result() else {
            return curvyo_render_core::DrawList::default();
        };
        self.snap_marker_of(result)
    }

    /// The `0060` marker of `result`: one line per held axis extended by 8 screen px, and the
    /// cross (a job fixture's centre snap draws it too, `specs/0113` criterion 30).
    pub(super) fn snap_marker_of(
        &self,
        result: &curvyo_ui_core::SnapResult,
    ) -> curvyo_render_core::DrawList {
        use curvyo_document_core::Vec2;
        use curvyo_render_core::SnapMarkerSegment;
        use curvyo_ui_core::MarkerLine;
        let extra = 8.0 / self.view().scale();
        let segments: Vec<_> = result
            .marker
            .lines
            .iter()
            .map(|line| match *line {
                MarkerLine::Vertical { x, y0, y1 } => SnapMarkerSegment {
                    start: Point::new(x, y0 - extra),
                    end: Point::new(x, y1 + extra),
                    handle_out: Vec2::ZERO,
                    handle_in: Vec2::ZERO,
                },
                MarkerLine::Horizontal { y, x0, x1 } => SnapMarkerSegment {
                    start: Point::new(x0 - extra, y),
                    end: Point::new(x1 + extra, y),
                    handle_out: Vec2::ZERO,
                    handle_in: Vec2::ZERO,
                },
                MarkerLine::Curve(c) => SnapMarkerSegment {
                    start: c.start,
                    end: c.end,
                    handle_out: c.handle_out,
                    handle_in: c.handle_in,
                },
            })
            .collect();
        curvyo_render_core::build_snap_marker(&segments, result.marker.cross, self.view())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod feedback_tests;

#[cfg(test)]
mod creation_alt_tests;
