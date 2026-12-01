//! The test cut of an HPGL plotter page (`specs/0159-cutting-plotter` criteria 61, 62, 65,
//! `adrs.md` PL22, `ux-notes.md` 21.3, 21.4): the Test cut tool's press, the bar's fields with
//! the cells rebuilt, the Best and Second best marks, and Save as material.

use curvyo_cutter_core::{
    CutTest, CutterMaterial, CutterSet, CutterSettings, MaterialSpeed, MaterialTool, OpKind,
    SetSource, TEST_CUT_KIND, TestCutFields, TestMark, cell_shapes, material_name, test_cut_size,
    thickness_of,
};
use curvyo_document_core::{
    AnchorId, ItemRecord, MachineStep, NewAnchor, NewOperation, NodeId, OperationSnapshot, Point,
    member_key_text,
};
use curvyo_laser_core::new_record_id;
use serde_json::{Map, Value, json};

use super::super::Session;
use super::PlotterPage;

/// The step names (`ux-notes.md` 21.3, 21.4).
const ADD_TEST_CUT: &str = "Add test cut";
const EDIT_TEST_CUT: &str = "Edit test cut";
const SAVE_AS_MATERIAL: &str = "Save as material";

/// Whether `op` is a test cut.
pub(in crate::session) fn is_test_cut(op: &OperationSnapshot) -> bool {
    op.kind.as_deref() == Some(TEST_CUT_KIND)
}

/// The stored `op_options` map of `op`.
fn stored_options(op: &OperationSnapshot) -> Map<String, Value> {
    op.options
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

impl PlotterPage {
    /// Speed and Passes of the page's first Cut, else the profile's defaults (criterion 61).
    fn first_cut(&self) -> CutterSettings {
        self.operations
            .iter()
            .find(|op| Self::kind_of(op) == Some(OpKind::Cut))
            .map_or_else(
                || CutterSettings::defaults(&self.copy.values),
                |op| self.settings_of(OpKind::Cut, op).0,
            )
    }

    /// The fields of test cut `op` as read, with how many values were damaged (criterion 65).
    pub(in crate::session) fn test_cut_fields(
        &self,
        op: &OperationSnapshot,
    ) -> (TestCutFields, usize) {
        let defaults = TestCutFields::new(self.first_cut(), "");
        TestCutFields::read(&stored_options(op), &defaults, self.copy.values.max_speed)
    }

    /// The next free name "Test cut <N>".
    fn next_test_cut_name(&self) -> String {
        let taken: Vec<&str> = self.operations.iter().map(|op| op.name.as_str()).collect();
        (1..=taken.len() + 1)
            .map(|n| format!("Test cut {n}"))
            .find(|name| !taken.contains(&name.as_str()))
            .unwrap_or_default()
    }
}

/// The cell paths of a test cut at `origin`: per cell its square and triangle, with the cell.
fn cell_anchors(origin: Point, cells: u8) -> Vec<(u8, Vec<NewAnchor>)> {
    (0..cells)
        .flat_map(|cell| {
            cell_shapes(origin, cell).into_iter().map(move |points| {
                let anchors = points
                    .into_iter()
                    .zip(0u64..)
                    .map(|(p, n)| NewAnchor::corner(AnchorId::new(0, n), p))
                    .collect();
                (cell, anchors)
            })
        })
        .collect()
}

impl Session {
    /// Whether the Test cut tool is offered: the active page is an HPGL plotter page (criterion
    /// 61; Design Space has its own test cut).
    #[must_use]
    pub fn test_cut_tool_available(&self) -> bool {
        self.active_plotter()
            .is_some_and(|p| p.copy.values.output_format.writes_pressure())
    }

    /// The top-left of a test cut of `width` x `height` mm on `page`: `at` when it fits the page
    /// there, else the first free spot (`0028` criterion 3).
    fn test_cut_spot(
        &self,
        page: &PlotterPage,
        width: f64,
        height: f64,
        at: Option<Point>,
    ) -> Result<Point, String> {
        let origin = self.active_page().origin;
        let size = page.page.size;
        if let Some(at) = at {
            let (x, y) = (at.x - origin.x, at.y - origin.y);
            let tolerance = curvyo_laser_core::grids::GRID_TOLERANCE_MM;
            if x >= -tolerance
                && y >= -tolerance
                && x + width <= size.width.as_mm() + tolerance
                && y + height <= size.height.as_mm() + tolerance
            {
                return Ok(at);
            }
        }
        let occupied: Vec<(Point, Point)> = self
            .pickable_objects()
            .iter()
            .map(curvyo_ui_core::object_bounds)
            .map(|(min, max)| {
                (
                    Point::new(min.x - origin.x, min.y - origin.y),
                    Point::new(max.x - origin.x, max.y - origin.y),
                )
            })
            .collect();
        let length = curvyo_document_core::Length::from_mm;
        let spot =
            curvyo_laser_core::grids::free_spot(length(width), length(height), size, &occupied)
                .ok_or_else(|| {
                    curvyo_laser_core::grids::no_free_spot_text(length(width), length(height))
                })?;
        Ok(Point::new(origin.x + spot.x, origin.y + spot.y))
    }

    /// Creates, uncommitted inside the caller's batch, the cells of `fields` at `origin` as
    /// members of test cut `op` with their `cells.<key>` registers.
    fn write_cells(&self, op: NodeId, fields: &TestCutFields, origin: Point) -> Option<()> {
        let mut keys = Vec::new();
        let mut records = Vec::new();
        for (cell, anchors) in cell_anchors(origin, fields.cells) {
            let id = self.document.create_path(&anchors, true);
            let mut value = Map::new();
            value.insert("cell".into(), Value::from(cell));
            records.push((ItemRecord::Cell, member_key_text(&[id]), Some(value)));
            keys.push(vec![id]);
        }
        self.document.set_operation_members(op, &keys, true).ok()?;
        self.document
            .write_operation_records(op, &records, "test_cut_cells")
            .ok()?;
        Some(())
    }

    /// A press of the Test cut tool at `point` on an HPGL plotter page (criterion 61, UX 21.3):
    /// a test cut with the defaults at the press, else at the first free spot, one step "Add
    /// test cut", its cells selected and the tool back to Select. The operation.
    ///
    /// # Errors
    /// "No free spot ..." when the page has no room, empty off an HPGL page.
    pub fn test_cut_press(&mut self, point: Option<Point>) -> Result<NodeId, String> {
        if !self.test_cut_tool_available() {
            return Err(String::new());
        }
        let page = self.active_plotter().ok_or_else(String::new)?;
        let fields = TestCutFields::new(page.first_cut(), self.next_test_id().as_str());
        let (width, height) = test_cut_size(fields.cells);
        let origin = self.test_cut_spot(&page, width, height, point)?;
        let name = page.next_test_cut_name();
        let options = fields.write();
        let op = self.recording_named_counting(ADD_TEST_CUT.to_owned(), None, |this| {
            this.document.batch("add_test_cut", |d| {
                let new = NewOperation {
                    kind: TEST_CUT_KIND,
                    name: &name,
                    settings: None,
                };
                let op = d
                    .add_operation(page.id, &new, page.operations.len(), &[])
                    .ok()?;
                d.write_operation_options(op, &options).ok()?;
                this.write_cells(op, &fields, origin)?;
                Some(op)
            })
        });
        let op = op.ok_or_else(String::new)?;
        self.set_tool(super::super::Tool::Select);
        self.select_test_cut(op);
        Ok(op)
    }

    /// Selects every cell of test cut `op`.
    fn select_test_cut(&mut self, op: NodeId) {
        let members: Vec<NodeId> = self
            .document
            .operations(self.active_plotter().map_or(op, |p| p.id))
            .unwrap_or_default()
            .into_iter()
            .find(|o| o.id == op)
            .map(|o| o.members.iter().filter_map(|m| m.last().copied()).collect())
            .unwrap_or_default();
        self.selection.set(&members);
    }

    /// The test cut whose cells the selection holds, all of one test cut (UX 21.3).
    pub(in crate::session) fn selected_test_cut(&self) -> Option<(PlotterPage, OperationSnapshot)> {
        let page = self.active_plotter()?;
        let selected = self.selection.ids();
        if selected.is_empty() {
            return None;
        }
        let op = page.operations.iter().find(|op| {
            is_test_cut(op)
                && selected
                    .iter()
                    .all(|id| op.members.iter().any(|m| m.last() == Some(id)))
        })?;
        let op = op.clone();
        Some((page, op))
    }

    /// The cell of each member of test cut `op`, by its last node.
    pub(in crate::session) fn test_cut_cells(&self, op: &OperationSnapshot) -> Vec<(NodeId, u8)> {
        let records = self
            .document
            .operation_records(op.id, ItemRecord::Cell)
            .unwrap_or_default();
        op.members
            .iter()
            .filter_map(|member| {
                let node = *member.last()?;
                let cell = records
                    .get(&member_key_text(member))?
                    .get("cell")?
                    .as_u64()?;
                Some((node, u8::try_from(cell).ok()?))
            })
            .collect()
    }

    /// Sets the field `field` (`cells`, `pressure_from`, `pressure_to`, `speed`, `passes`) of test
    /// cut `op` to the typed `text` (UX 21.3), one step "Edit test cut"; a Cells edit rebuilds
    /// the cells where the first one is. Whether it changed.
    ///
    /// # Errors
    /// The field message.
    pub fn edit_test_cut(&mut self, op: NodeId, field: &str, text: &str) -> Result<bool, String> {
        let page = self.active_plotter().ok_or_else(String::new)?;
        let snapshot = page
            .operations
            .iter()
            .find(|o| o.id == op && is_test_cut(o))
            .cloned()
            .ok_or_else(String::new)?;
        let (fields, _) = page.test_cut_fields(&snapshot);
        let edited = fields.edit(field, text, page.copy.values.max_speed)?;
        if edited == fields {
            return Ok(false);
        }
        let rebuild = edited.cells != fields.cells;
        let origin = self.test_cut_origin(&snapshot);
        let old: Vec<NodeId> = snapshot
            .members
            .iter()
            .filter_map(|m| m.last().copied())
            .collect();
        let options = edited.write();
        let done = self.recording_named_counting(EDIT_TEST_CUT.to_owned(), None, |this| {
            this.document.batch("edit_test_cut", |d| {
                d.write_operation_options(op, &options).ok()?;
                if rebuild {
                    d.delete_objects(&old).ok()?;
                    this.write_cells(op, &edited, origin?)?;
                }
                Some(true)
            })
        });
        if rebuild {
            self.select_test_cut(op);
        }
        Ok(done.unwrap_or(false))
    }

    /// The top-left of test cut `op`'s cells: the corner of their bounds.
    fn test_cut_origin(&self, op: &OperationSnapshot) -> Option<Point> {
        op.members
            .iter()
            .filter_map(|m| self.document.object(*m.last()?))
            .map(|o| curvyo_ui_core::object_bounds(&o).0)
            .reduce(|a, b| Point::new(a.x.min(b.x), a.y.min(b.y)))
    }

    /// A press on a cell of the pick control (criterion 62): `mark` (`best`, `second`) on cell
    /// `cell` of test cut `op`, a second press clears it, one step "Edit test cut". Whether it
    /// changed.
    pub fn mark_test_cut(&mut self, op: NodeId, mark: &str, cell: u8) -> bool {
        let (Some(page), Some(mark)) = (self.active_plotter(), TestMark::parse(mark)) else {
            return false;
        };
        let Some(snapshot) = page
            .operations
            .iter()
            .find(|o| o.id == op && is_test_cut(o))
        else {
            return false;
        };
        let (fields, _) = page.test_cut_fields(snapshot);
        let Some(marked) = fields.marked(mark, cell) else {
            return false;
        };
        let options = marked.write();
        self.recording_named_counting(EDIT_TEST_CUT.to_owned(), None, |this| {
            this.document.write_operation_options(op, &options).ok()
        })
        .unwrap_or(false)
    }

    /// Save as material (criterion 62): the Best cell of test cut `op` becomes the Drag knife set
    /// (source `Test <id>`) of a new material named `name` with `thickness`, or of the existing
    /// material `into` of this machine ("Replace"), and the test enters its history; one step
    /// "Save as material". The material's id.
    ///
    /// # Errors
    /// The field message; empty without a Best cell or for an unknown material.
    pub fn save_test_cut_as_material(
        &mut self,
        op: NodeId,
        name: &str,
        thickness: &str,
        into: &str,
        random: [u8; 16],
    ) -> Result<String, String> {
        let page = self.active_plotter().ok_or_else(String::new)?;
        let snapshot = page
            .operations
            .iter()
            .find(|o| o.id == op && is_test_cut(o))
            .ok_or_else(String::new)?;
        let (fields, _) = page.test_cut_fields(snapshot);
        let best = fields.cell_settings(fields.best.ok_or_else(String::new)?);
        let speed = MaterialSpeed::new(u64::from(best.speed.get())).ok_or_else(String::new)?;
        let set = CutterSet {
            tool: MaterialTool::DragKnife,
            pressure: best.pressure,
            speed,
            passes: best.passes,
            source: SetSource::Test(fields.test_id.clone()),
        };
        let test = CutTest {
            id: fields.test_id.clone(),
            cells: fields.cells,
            pressure_from: fields.pressure_from,
            pressure_to: fields.pressure_to,
            speed,
            passes: fields.passes,
            best: fields.best,
            second: fields.second,
        };
        let now = self.cutter_now();
        let mut material = if into.is_empty() {
            CutterMaterial {
                id: new_record_id(random),
                modified: now,
                name: material_name(name)?,
                machine: curvyo_cutter_core::MachineTie {
                    id: page.copy.id.clone().ok_or_else(String::new)?,
                    name: page.copy.values.name.clone(),
                },
                thickness: thickness_of(thickness)?,
                design_space_setting: String::new(),
                sets: Vec::new(),
                tests: Vec::new(),
            }
        } else {
            let mut m = self
                .manufacturing
                .plotter
                .materials
                .find(into)
                .cloned()
                .ok_or_else(String::new)?;
            m.modified = now.max(m.modified.saturating_add(1));
            m
        };
        material.put_set(set);
        if !material.tests.iter().any(|t| t.id == test.id) {
            material.tests.push(test);
        }
        let id = material.id.clone();
        self.cutter_step(MachineStep::Edit, SAVE_AS_MATERIAL, |this| {
            this.put_cutter_material(material);
        });
        Ok(id)
    }

    /// The Test cut bar of the selected test cut (UX 21.3, 21.4), `null` when none is selected.
    #[must_use]
    pub fn test_cut_view_json(&self) -> String {
        let Some((page, op)) = self.selected_test_cut() else {
            return "null".to_owned();
        };
        let (fields, damaged) = page.test_cut_fields(&op);
        json!({
            "id": op.id,
            "name": op.name,
            "testId": fields.test_id,
            "cells": fields.cells,
            "pressureFrom": fields.pressure_from.get(),
            "pressureTo": fields.pressure_to.get(),
            "speed": fields.speed.get(),
            "passes": fields.passes.get(),
            "maxSpeed": page.copy.values.max_speed.get(),
            "pressures": fields.pressures().iter().map(|p| p.get()).collect::<Vec<_>>(),
            "best": fields.best,
            "second": fields.second,
            "bestLine": fields.best_line(),
            "materials": self.page_cutter_materials().iter().map(|m| json!({
                "id": m.id,
                "name": m.name,
            })).collect::<Vec<_>>(),
            "notice": (damaged > 0)
                .then_some("Some stored values could not be read and show their defaults."),
        })
        .to_string()
    }
}
