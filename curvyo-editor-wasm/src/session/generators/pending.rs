//! The pending object of an armed Generators segment and the values last used per kind
//! (`specs/0151-generator-ui-polish` slice 2, architect notes 1 to 5): tool state of the session,
//! never document state. The rules live in `curvyo_ui_core::instance`; this is the glue.

use std::collections::BTreeMap;

use curvyo_document_core::{Affine, FontRef, GeneratedRecord, GeneratedSnapshot, NodeId, Point};
use curvyo_extension_core::{Param, ParamKind, ParamValue, StoredParams};
use curvyo_render_core::DrawList;
use curvyo_ui_core::instance::{self, InstanceError};
use serde_json::{Value, json};

use super::Preview;
use crate::session::Session;

/// The frame of a pending object: it has no place yet.
pub(super) const NO_FRAME: Affine = Affine::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);

impl Session {
    /// The kind whose block the panel shows as the pending object: a segment is armed in the
    /// Generators tool, no Replace outline pick is open, and the selection is still the one held
    /// when it was armed (or empty), so another selection shows its own properties (criterion 17).
    pub(in crate::session) fn pending_subject(&self) -> Option<String> {
        if !self.tool.is_generator() || self.generators.replace.is_some() {
            return None;
        }
        let kind = self.generator_kind();
        if kind.is_empty() {
            return None;
        }
        let selection = self.selection.ids();
        (selection.is_empty() || selection == self.generators.armed_selection.as_slice())
            .then_some(kind)
    }

    /// Records the state a press on a segment starts from: the selection that stays unchanged, a
    /// ghost that rests in the middle until the pointer is over the canvas, the pending object of
    /// the kind from the values last used.
    pub(in crate::session) fn begin_pending(&mut self) {
        self.generators.armed_selection = self.selection.ids().to_vec();
        self.generators.rest = None;
        self.generators.ghost_hidden = false;
        self.generators.preview = None;
        let kind = self.generator_kind();
        self.generators.pending = (!kind.is_empty())
            .then(|| self.record_from_memory(&kind))
            .flatten();
    }

    /// Drops the pending object: the segment was released or the tool left.
    pub(in crate::session) fn end_pending(&mut self) {
        self.generators.pending = None;
        self.generators.preview = None;
    }

    /// The record of a new object of `kind` from the values last used (the factory values for a
    /// kind not used yet). A value that is an outline is never kept: it comes from the selection.
    fn record_from_memory(&self, kind: &str) -> Option<GeneratedRecord> {
        let found = instance::find_kind(&self.manufacturing.extensions, kind)?;
        let params = self
            .generators
            .memory
            .get(kind)
            .cloned()
            .unwrap_or_else(|| Param::defaults(&found.kind.schema()));
        self.publish_code_glyphs(true);
        Some(instance::new_record_with(&found, &params).map_or_else(
            || GeneratedRecord {
                kind: kind.to_owned(),
                seed: 0,
                params: params.clone(),
                parts: Vec::new(),
                part_keys: Vec::new(),
                part_paints: BTreeMap::new(),
            },
            |(record, _)| record,
        ))
    }

    /// The pending object as a snapshot, the record held or built from the memory.
    pub(super) fn pending_snapshot(&self, kind: &str) -> Option<GeneratedSnapshot> {
        let record = match self.generators.pending.as_ref() {
            Some(held) if held.kind == kind => held.clone(),
            _ => self.record_from_memory(kind)?,
        };
        Some(GeneratedSnapshot {
            id: NodeId::NONE,
            record,
            frame: NO_FRAME,
            series: None,
        })
    }

    /// The values a new object of `kind` starts from: `None` for the factory values.
    pub(super) fn base_params(&self, kind: &str) -> Option<StoredParams> {
        self.generators.memory.get(kind).cloned()
    }

    /// Remembers `params` as the last used values of `kind`, without any outline value.
    pub(in crate::session) fn remember_params(&mut self, kind: &str, params: &StoredParams) {
        let Some(found) = instance::find_kind(&self.manufacturing.extensions, kind) else {
            return;
        };
        let mut kept = params.clone();
        for param in found.kind.params() {
            if matches!(param.kind, ParamKind::Path) {
                kept.remove(param.key);
            }
        }
        self.generators.memory.insert(kind.to_owned(), kept);
    }

    /// Remembers the stored values of the generated object `id`: it was placed or one of its
    /// values was written by this session (never an undo, a redo or a remote edit).
    pub(in crate::session) fn remember_generated(&mut self, id: NodeId) {
        if let Some(found) = self.document.generated_params(id) {
            self.remember_params(&found.kind, &found.params);
        }
    }

    /// The values last used per kind as opaque JSON, for the host to hand to the next session.
    #[must_use]
    pub fn generator_memory_json(&self) -> String {
        serde_json::to_string(&self.generators.memory).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Takes the values another session last used (see [`Session::generator_memory_json`]);
    /// anything that is not that JSON changes nothing.
    pub fn set_generator_memory_json(&mut self, text: &str) {
        let Ok(memory) = serde_json::from_str::<BTreeMap<String, StoredParams>>(text) else {
            return;
        };
        self.generators.memory = memory;
        if self.pending_kind_armed() {
            self.begin_pending_keeping_state();
        }
    }

    fn pending_kind_armed(&self) -> bool {
        !self.generator_kind().is_empty()
    }

    /// Rebuilds the pending object after the memory changed, keeping the arming's other state.
    fn begin_pending_keeping_state(&mut self) {
        let kind = self.generator_kind();
        self.generators.pending = self.record_from_memory(&kind);
        self.generators.preview = None;
    }

    /// The face the pending object's text is set in, if its kind has a Font row.
    #[allow(clippy::option_option)] // outer: has a font row; inner: the included sans
    fn pending_font(&self) -> Option<Option<FontRef>> {
        let record = self.generators.pending.as_ref()?;
        let found = instance::find_kind(&self.manufacturing.extensions, &record.kind)?;
        let param = found
            .kind
            .params()
            .find(|param| matches!(param.kind, ParamKind::Font))?;
        match param.read(&record.params) {
            ParamValue::Font(font) => Some(font),
            _ => None,
        }
    }

    /// The font the pending code names, for the glyph tables the funnel reads.
    pub(in crate::session) fn pending_font_ref(&self) -> Option<FontRef> {
        self.pending_font().flatten()
    }

    /// Whether the face of the pending code is not loaded yet: its rows wait.
    fn pending_loading(&self, kind: &str) -> bool {
        self.included_sans_loading(kind)
            || self
                .pending_font()
                .is_some_and(|font| self.code_face(font.as_ref()).is_none())
    }

    /// The Generator block of the pending object: the same rows as for a placed object, the
    /// subject "New <kind>", no parts and no outline row (`0151` criterion 9).
    pub(in crate::session) fn pending_panel_json(&self, kind: &str) -> String {
        self.publish_code_glyphs(true);
        let Some(snapshot) = self.pending_snapshot(kind) else {
            return "null".to_owned();
        };
        let mut snapshot = snapshot;
        if let Some(preview) = self
            .generators
            .preview
            .as_ref()
            .filter(|p| p.id == NodeId::NONE)
        {
            snapshot.record = preview.record.clone();
        }
        let view = instance::view(&self.manufacturing.extensions, &snapshot);
        let Ok(mut value) = serde_json::to_value(&view) else {
            return "null".to_owned();
        };
        value["parts"] = Value::Array(Vec::new());
        self.hide_colour_rows_on_laser_pages(&mut value);
        self.annotate_colour_rows(kind, &mut value);
        value["contrast_low"] = Value::Bool(false);
        value["family"] = self.family_json(kind);
        value["loading"] = Value::Bool(self.pending_loading(kind));
        value["font_missing"] = Value::Bool(
            self.pending_font_ref()
                .is_some_and(|font| self.fonts.is_missing(&font)),
        );
        value["pending"] = Value::Bool(true);
        value["subject"] = Value::String(format!("New {}", instance::noun(&view.label)));
        value.to_string()
    }

    /// A value typed into the pending object's row: the generator clamps and derives, nothing is
    /// written to the document and no step is recorded; the values are remembered (criteria 12
    /// and 15).
    pub(in crate::session) fn set_pending_value(
        &mut self,
        kind: &str,
        key: &str,
        value: &str,
    ) -> String {
        self.generators.preview = None;
        match self.plan_pending(kind, key, value) {
            Ok(plan) => {
                self.remember_params(kind, &plan.record.params);
                self.generators.pending = Some(plan.record);
                json!({"written": true, "notices": plan.notices}).to_string()
            }
            Err(error) => error,
        }
    }

    /// Several values typed into the pending object's rows together (`set_generated_values`): the
    /// first key is the edited one; nothing is written to the document and no step is recorded.
    pub(in crate::session) fn set_pending_values(&mut self, kind: &str, items: &[Value]) -> String {
        self.generators.preview = None;
        let refuse = |text: &str| json!({"error": text}).to_string();
        if self.pending_loading(kind) {
            return refuse("loading");
        }
        let Ok(typed) = self.typed_pairs(kind, items) else {
            return refuse("not a value");
        };
        let Some(snapshot) = self.pending_snapshot(kind) else {
            return refuse("no generated object");
        };
        self.publish_code_glyphs(true);
        let fill = curvyo_document_core::Style::default().fill.color;
        let edits: Vec<(&str, ParamValue)> = typed
            .iter()
            .map(|(key, value)| (key.as_str(), value.clone()))
            .collect();
        match instance::plan_values_snapshot(
            &self.manufacturing.extensions,
            snapshot,
            Some(fill),
            &edits,
        ) {
            Ok(plan) => {
                self.remember_params(kind, &plan.record.params);
                self.generators.pending = Some(plan.record);
                json!({"written": true, "notices": plan.notices}).to_string()
            }
            Err(_) => refuse("refused"),
        }
    }

    /// A value stepped into the pending object's row, shown by the ghost without being kept.
    pub(in crate::session) fn preview_pending_value(
        &mut self,
        kind: &str,
        key: &str,
        value: &str,
    ) -> String {
        match self.plan_pending(kind, key, value) {
            Ok(plan) => {
                self.generators.preview = Some(Preview {
                    id: NodeId::NONE,
                    record: plan.record,
                    frame: NO_FRAME,
                    overlay: false,
                    refused: plan.refused,
                    edit: Some((key.to_owned(), value.to_owned())),
                });
                json!({"notices": plan.notices}).to_string()
            }
            Err(error) => error,
        }
    }

    /// The plan of setting `key` to the JSON text `value` on the pending object, or the JSON
    /// answer of the refusal.
    fn plan_pending(
        &self,
        kind: &str,
        key: &str,
        value: &str,
    ) -> Result<curvyo_ui_core::instance::ValuePlan, String> {
        let refuse = |text: &str| json!({"error": text}).to_string();
        if self.pending_loading(kind) {
            return Err(refuse("loading"));
        }
        let parsed = serde_json::from_str::<Value>(value).map_err(|_| refuse("not a value"))?;
        let found = instance::find_kind(&self.manufacturing.extensions, kind)
            .ok_or_else(|| refuse("unknown generator"))?;
        let typed = found
            .kind
            .params()
            .find(|param| param.key == key)
            .and_then(|param| instance::value_from_json(param, &parsed))
            .ok_or_else(|| refuse("not a value"))?;
        self.plan_pending_typed(kind, key, &typed)
    }

    pub(in crate::session) fn plan_pending_typed(
        &self,
        kind: &str,
        key: &str,
        typed: &ParamValue,
    ) -> Result<curvyo_ui_core::instance::ValuePlan, String> {
        let snapshot = self
            .pending_snapshot(kind)
            .ok_or_else(|| json!({"error": "no generated object"}).to_string())?;
        self.publish_code_glyphs(true);
        let fill = curvyo_document_core::Style::default().fill.color;
        instance::plan_value_snapshot(
            &self.manufacturing.extensions,
            snapshot,
            Some(fill),
            key,
            typed,
        )
        .map_err(|error| match error {
            InstanceError::UnknownKind => json!({"error": "unknown generator"}).to_string(),
            _ => json!({"error": "refused"}).to_string(),
        })
    }

    /// The Symbology press on the pending code: the armed kind moves to `target` in place, no
    /// step, the values carried as for a placed code (`0144` criterion 20); the target kind's
    /// memory takes the result.
    pub(in crate::session) fn switch_pending_kind(&mut self, kind: &str, target: &str) -> bool {
        if self.included_sans_loading(target) || self.pending_loading(kind) {
            return false;
        }
        let Some(snapshot) = self.pending_snapshot(kind) else {
            return false;
        };
        self.publish_code_glyphs(true);
        let Ok((record, switched)) =
            instance::switch_record(&self.manufacturing.extensions, &snapshot.record, target)
        else {
            return false;
        };
        self.remember_params(&switched.kind, &record.params);
        self.generators.pending = Some(record);
        self.remember_family_kind(&switched.kind);
        true
    }

    /// A face picked in the Fonts tab for the pending code. `false` when the armed kind has no
    /// Font row.
    pub(in crate::session) fn set_pending_font(&mut self, kind: &str, font: &FontRef) -> bool {
        if self.pending_font().is_none() {
            return false;
        }
        if font.kind == curvyo_document_core::FontKind::SingleLine {
            return true;
        }
        self.generators.extra_font = Some(font.clone());
        let plan = self.plan_pending_typed(kind, "font", &ParamValue::Font(Some(font.clone())));
        self.generators.extra_font = None;
        if let Ok(plan) = plan {
            self.remember_params(kind, &plan.record.params);
            self.generators.pending = Some(plan.record);
        }
        true
    }

    /// The point the ghost is drawn at and Enter places at: the last point the pointer was over
    /// the canvas since arming while it is still in view, else the middle of the visible canvas
    /// (`0151` criterion 10).
    pub(in crate::session) fn ghost_point(&self) -> Point {
        let (width, height) = self.viewport.canvas_size();
        let view = self.viewport.view();
        let seen = |point: Point| {
            let (x, y) = view.document_to_screen(point);
            (0.0..=width).contains(&x) && (0.0..=height).contains(&y)
        };
        if let Some(point) = self.pointer_position.filter(|point| seen(*point)) {
            return point;
        }
        self.generators
            .rest
            .filter(|point| seen(*point))
            .unwrap_or_else(|| self.viewport.screen_to_document(width / 2.0, height / 2.0))
    }

    /// The ghost under the pointer, drawn from the pending values (or the stepped value in
    /// flight): the real outline of what a press would place (`0151` criterion 10).
    pub(in crate::session) fn pending_ghost(
        &self,
        view: curvyo_document_core::ViewTransform,
    ) -> DrawList {
        let kind = self.generator_kind();
        if kind.is_empty() || !self.tool.is_generator() || self.generators.ghost_hidden {
            return DrawList::default();
        }
        let params = match self
            .generators
            .preview
            .as_ref()
            .filter(|p| p.id == NodeId::NONE)
        {
            Some(preview) => preview.record.params.clone(),
            None => match self.generators.pending.as_ref() {
                Some(held) if held.kind == kind => held.params.clone(),
                _ => return DrawList::default(),
            },
        };
        let mut memo = self.generators.ghost.borrow_mut();
        if memo
            .as_ref()
            .is_none_or(|(held, held_params, _)| *held != kind || *held_params != params)
        {
            let Some(found) = instance::find_kind(&self.manufacturing.extensions, &kind) else {
                return DrawList::default();
            };
            self.publish_code_glyphs(true);
            let Some(record) = instance::new_ghost_record_with(&found, &params) else {
                return DrawList::default();
            };
            *memo = Some((kind, params, record));
        }
        let Some((_, _, record)) = memo.as_ref() else {
            return DrawList::default();
        };
        let Some(path) = curvyo_ui_core::instance_preview::ghost_path(
            record,
            self.code_drag_centre()
                .unwrap_or_else(|| self.ghost_point()),
        ) else {
            return DrawList::default();
        };
        curvyo_render_core::build_drag_ghost(
            &[curvyo_document_core::ObjectSnapshot::Path(path)],
            view,
        )
    }
}
