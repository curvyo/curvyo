//! The Generator block of the Properties panel as the session serves it: the selected object's
//! rows as JSON, a value typed or stepped into a row, and the live preview of a stepped value
//! (`specs/0141-parametric-generators` UX notes §3 and §7).

use curvyo_document_core::{NodeId, ObjectSnapshot};
use curvyo_ui_core::instance::{self, InstanceError};
use serde_json::{Value, json};

use super::Preview;
use crate::session::Session;

impl Session {
    /// The generated objects of the selection.
    pub(in crate::session) fn selected_generated(&self) -> Vec<NodeId> {
        self.selection
            .ids()
            .iter()
            .copied()
            .filter(|id| self.document.is_generated(*id))
            .collect()
    }

    /// The Generator block of the Style tab: JSON of the one selected generated object (kind,
    /// whether its generator is available and its rows with their values), or `null` for no
    /// selection, several objects or another kind of object (UX notes §10 keeps one kind per
    /// block; mixed selections show none in this first slice).
    #[must_use]
    pub fn generated_panel_json(&self) -> String {
        if let Some(kind) = self.pending_subject() {
            return self.pending_panel_json(&kind);
        }
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            // The Checks group's results are dropped with the selection (`0170` criterion 59).
            self.generators.scan.borrow_mut().reset();
            return "null".to_owned();
        };
        // The face the text is set in, for the drag preview that regenerates outside a write.
        self.publish_code_glyphs(false);
        if self.selection.ids().len() != 1 {
            return "null".to_owned();
        }
        let Some(mut snapshot) = self.document.generated(id) else {
            return "null".to_owned();
        };
        // The fields follow a preview in flight (Pitch diameter while the Module is stepped).
        if let Some(preview) = self.generators.preview.as_ref().filter(|p| p.id == id) {
            snapshot.record = preview.record.clone();
        }
        let view = instance::view(&self.manufacturing.extensions, &snapshot);
        let rows = self.parts_rows(id, &view.parts);
        let Ok(mut value) = serde_json::to_value(&view) else {
            return "null".to_owned();
        };
        value["parts"] = Value::Array(rows);
        self.hide_colour_rows_on_laser_pages(&mut value);
        self.annotate_colour_rows(&snapshot.record.kind, &mut value);
        value["checks"] = self
            .checks_json(id, &snapshot, &view)
            .unwrap_or(Value::Null);
        value["series"] = self.series_json(id, &snapshot);
        // Module size and Width are read-only while a series runs: Width shows the largest symbol
        // (ADR 0111 decision 9, UX notes 16.8), and Edit raw and Symbology are read-only too.
        if self.series_view(id).is_some() {
            let largest = value["series"]["size"]["width"].as_f64();
            if let Some(rows) = value["rows"].as_array_mut() {
                for row in rows {
                    if matches!(row["param"]["key"].as_str(), Some("module_size" | "width")) {
                        row["editable"] = Value::Bool(false);
                    }
                    if row["param"]["key"] == "width"
                        && let Some(width) = largest
                    {
                        row["value"]["value"] = json!(width);
                    }
                }
            }
        }
        value["contrast_low"] = Value::Bool(self.code_contrast_is_low(id, &snapshot.record.kind));
        value["family"] = self.family_json(&snapshot.record.kind);
        // The face the text is set in is not loaded yet, or missing on this computer (ADR 0092 §3).
        value["loading"] = Value::Bool(self.code_loading(id));
        value["font_missing"] = Value::Bool(self.code_font_missing(id));
        value.to_string()
    }

    /// The kind of the block now shown: the pending object's, else the one selected generated
    /// object's.
    fn block_kind(&self) -> Option<String> {
        if let Some(kind) = self.pending_subject() {
            return Some(kind);
        }
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return None;
        };
        self.document
            .generated(id)
            .map(|snapshot| snapshot.record.kind)
    }

    /// The keys of the kind's colour parameters in schema order: the eyedropper's targets
    /// (`PaintTarget::GeneratedColour(n)` is the `n`-th).
    fn colour_keys(&self, kind: &str) -> Vec<&'static str> {
        instance::find_kind(&self.manufacturing.extensions, kind)
            .map(|found| {
                found
                    .kind
                    .params()
                    .filter(|param| matches!(param.kind, curvyo_extension_core::ParamKind::Colour))
                    .map(|param| param.key)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Gives every colour row its `colour_index` (the eyedropper's target) and the panel the
    /// `picking_colour` of the eyedropper now running for this block, `null` for none.
    pub(super) fn annotate_colour_rows(&self, kind: &str, value: &mut Value) {
        let keys = self.colour_keys(kind);
        if let Some(rows) = value["rows"].as_array_mut() {
            for row in rows {
                let at = row["param"]["key"]
                    .as_str()
                    .and_then(|key| keys.iter().position(|k| *k == key));
                if let Some(at) = at {
                    row["colour_index"] = json!(at);
                }
            }
        }
        value["picking_colour"] = match self.colour_pick_target() {
            Some(curvyo_ui_core::PaintTarget::GeneratedColour(n)) => json!(n),
            _ => Value::Null,
        };
    }

    /// The eyedropper's write: the `index`-th colour row of the block now shown takes `color`
    /// (the pending object's values, or one step of the selected object). `false` when there is
    /// no such row or the value did not change.
    pub(in crate::session) fn set_generated_colour(
        &mut self,
        index: usize,
        color: curvyo_document_core::Color,
    ) -> bool {
        let Some(kind) = self.block_kind() else {
            return false;
        };
        let Some(key) = self.colour_keys(&kind).get(index).copied() else {
            return false;
        };
        let text = json!([color.r, color.g, color.b]).to_string();
        serde_json::from_str::<Value>(&self.set_generated_value(key, &text))
            .is_ok_and(|answer| answer["written"] == true)
    }

    /// On a laser page colours are operations, not paints (`0144` criterion 25): the Finder
    /// colour and Background rows are hidden there and keep their stored values.
    pub(super) fn hide_colour_rows_on_laser_pages(&self, value: &mut Value) {
        if !self.active_page().kind.is_drawing()
            && let Some(rows) = value["rows"].as_array_mut()
        {
            rows.retain(|row| {
                !matches!(
                    row["param"]["key"].as_str(),
                    Some("finder_colour_on" | "finder_colour" | "background" | "background_colour")
                )
            });
        }
    }

    /// The Symbology group of the block: the family's heading, its kinds in manifest order and the
    /// current one; `null` for a kind without a family.
    pub(super) fn family_json(&self, kind: &str) -> Value {
        let Some(family) = instance::find_kind(&self.manufacturing.extensions, kind)
            .and_then(|found| found.kind.family)
        else {
            return Value::Null;
        };
        let kinds: Vec<Value> = instance::enabled_kinds(&self.manufacturing.extensions)
            .iter()
            .filter(|found| found.kind.family == Some(family))
            .map(|found| {
                json!({
                    "id": format!("{}/{}", found.manifest.id, found.kind.id),
                    "label": found.kind.label,
                })
            })
            .collect();
        json!({"label": family.label, "current": kind, "kinds": kinds})
    }

    /// Whether the fill of the code `id` is below 3 : 1 against the document background, so the
    /// Colours group says "Low contrast, may not scan" (`0144` criterion 9). Never for another kind
    /// of object, on a page that is not a drawing page (colours there are operations, `0101`) or
    /// while there is no light side: the code's Background when on, else the document background
    /// (criterion 26: the worst pair that is visible, the fill's worst stop and the Finder colour
    /// each against it).
    fn code_contrast_is_low(&self, id: NodeId, kind: &str) -> bool {
        if !instance::find_kind(&self.manufacturing.extensions, kind)
            .is_some_and(|found| found.kind.scanned)
            || !self.active_page().kind.is_drawing()
        {
            return false;
        }
        let paints = self
            .document
            .generated(id)
            .map(|snapshot| snapshot.record.part_paints)
            .unwrap_or_default();
        let light = if let Some(paint) = paints.get("background") {
            paint.fill
        } else {
            let background = self.shown_background();
            if background.paint == curvyo_document_core::BackgroundPaint::None {
                return false;
            }
            background.color
        };
        let Some(ObjectSnapshot::Path(path)) = self.document.object(id) else {
            return false;
        };
        curvyo_ui_core::code_contrast::is_low(&path.style.fill, light)
            || paints.get("finder").is_some_and(|paint| {
                curvyo_ui_core::code_contrast::colour_is_low(paint.fill, light)
            })
    }

    /// A value typed or stepped into the row `key` of the block, as JSON text (`12.5`, `true` or
    /// `"spokes"`): the generator clamps and derives, one step. Answers JSON
    /// `{"written": bool, "notices": [...]}`, or `{"error": "..."}`.
    pub fn set_generated_value(&mut self, key: &str, value: &str) -> String {
        if let Some(kind) = self.pending_subject() {
            return self.set_pending_value(&kind, key, value);
        }
        self.generators.preview = None;
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return json!({"error": "no generated object"}).to_string();
        };
        // The face the text is set in is a precondition, never a refusal of the content.
        if self.code_loading(id) {
            return json!({"error": "loading"}).to_string();
        }
        let Ok(parsed) = serde_json::from_str::<Value>(value) else {
            return json!({"error": "not a value"}).to_string();
        };
        let Some(snapshot) = self.document.generated(id) else {
            return json!({"error": "no generated object"}).to_string();
        };
        let Some(found) =
            instance::find_kind(&self.manufacturing.extensions, &snapshot.record.kind)
        else {
            return json!({"error": "unknown generator"}).to_string();
        };
        let Some(typed) = found
            .kind
            .params()
            .find(|param| param.key == key)
            .and_then(|param| instance::value_from_json(param, &parsed))
        else {
            return json!({"error": "not a value"}).to_string();
        };
        let name = self.generated_step_name(&snapshot.record, key, &typed);
        let outcome = self.recording_named_guarded(name, |this| {
            Some(instance::change_value(
                &this.document,
                &this.manufacturing.extensions,
                id,
                key,
                &typed,
            ))
        });
        self.generated_write_answer(id, outcome)
    }

    /// The history step name of writing `key` of the generated object whose record is `record`:
    /// "QR code: Content type", never a value (`0170` S5).
    fn generated_step_name(
        &self,
        record: &curvyo_document_core::GeneratedRecord,
        key: &str,
        typed: &curvyo_extension_core::ParamValue,
    ) -> Option<String> {
        let found = instance::find_kind(&self.manufacturing.extensions, &record.kind)?;
        // The two colours of a code keep their own step names (`0144` criterion 23).
        let colour_step = match key {
            "finder_colour_on" | "finder_colour" => Some("Change finder colour"),
            "background" | "background_colour" => Some("Change background"),
            _ => None,
        };
        self.kind_label(&record.kind).map(|label| {
            if let Some(step) = colour_step {
                return step.to_owned();
            }
            let param = found.kind.params().find(|p| p.key == key);
            let field = param.map_or(key, |p| p.label);
            // A typed code's payload is "Encoded content"; Raw text keeps the name of its one field.
            let raw_text = found
                .kind
                .params()
                .find(|p| p.key == "content_raw")
                .is_some_and(|p| p.read(&record.params).switch() == Some(true));
            let field = if key == "content" && raw_text {
                "Content"
            } else {
                field
            };
            // Reset of a thickness that follows the material (a stored 0) says so.
            let follows =
                key.ends_with("_thickness") && typed.length().is_some_and(|l| l.as_mm() == 0.0);
            if follows {
                format!("{label}: {field} follows thickness")
            } else {
                format!("{label}: {field}")
            }
        })
    }

    /// The answer of a write to a generated object, after the commit: remembers the values and
    /// the refusal of the new record.
    fn generated_write_answer(
        &mut self,
        id: NodeId,
        outcome: Option<Result<instance::Changed, InstanceError>>,
    ) -> String {
        match outcome {
            Some(Ok(changed)) => {
                self.remember_generated(id);
                // The frame after this commit generates nothing again to know the answer.
                if let Some(found) = self.document.generated_params(id) {
                    let params = found.params;
                    self.generators
                        .refusals
                        .borrow_mut()
                        .insert(id, (params, changed.refused));
                }
                json!({"written": changed.written, "notices": changed.notices})
            }
            Some(Err(InstanceError::UnknownKind)) => json!({"error": "unknown generator"}),
            _ => json!({"error": "refused"}),
        }
        .to_string()
    }

    /// Several values into the block in one step (`[["latitude", ...], ["longitude", ...]]`): the
    /// first key is the field the maker edited and names the step; the generator sees it as the
    /// edit (ADR 0108 Q8). Answers like [`Session::set_generated_value`].
    pub fn set_generated_values(&mut self, pairs: &str) -> String {
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(pairs) else {
            return json!({"error": "not a value"}).to_string();
        };
        if let Some(kind) = self.pending_subject() {
            return self.set_pending_values(&kind, &items);
        }
        self.generators.preview = None;
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return json!({"error": "no generated object"}).to_string();
        };
        if self.code_loading(id) {
            return json!({"error": "loading"}).to_string();
        }
        let Some(snapshot) = self.document.generated(id) else {
            return json!({"error": "no generated object"}).to_string();
        };
        let Ok(typed) = self.typed_pairs(&snapshot.record.kind, &items) else {
            return json!({"error": "not a value"}).to_string();
        };
        let Some((first, first_value)) = typed.first() else {
            return json!({"error": "not a value"}).to_string();
        };
        // A pasted position writes both fields in one step named for the pair (`0170` criterion 29).
        let pair = ["location_lat", "location_lon"]
            .iter()
            .all(|key| typed.iter().any(|(k, _)| k == key));
        let name = if pair {
            self.kind_label(&snapshot.record.kind)
                .map(|label| format!("{label}: Coordinates"))
        } else {
            self.generated_step_name(&snapshot.record, first, first_value)
        };
        let outcome = self.recording_named_guarded(name, |this| {
            let edits: Vec<(&str, _)> = typed
                .iter()
                .map(|(key, value)| (key.as_str(), value.clone()))
                .collect();
            Some(instance::change_several(
                &this.document,
                &this.manufacturing.extensions,
                id,
                &edits,
            ))
        });
        self.generated_write_answer(id, outcome)
    }

    /// The `[key, value]` pairs of a `set_generated_values` call as typed values of `kind`'s schema.
    pub(super) fn typed_pairs(
        &self,
        kind: &str,
        items: &[Value],
    ) -> Result<Vec<(String, curvyo_extension_core::ParamValue)>, ()> {
        let found = instance::find_kind(&self.manufacturing.extensions, kind).ok_or(())?;
        items
            .iter()
            .map(|item| {
                let [key, value] = item.as_array().map(Vec::as_slice).ok_or(())? else {
                    return Err(());
                };
                let key = key.as_str().ok_or(())?;
                let param = found
                    .kind
                    .params()
                    .find(|param| param.key == key)
                    .ok_or(())?;
                let typed = instance::value_from_json(param, value).ok_or(())?;
                Ok((key.to_owned(), typed))
            })
            .collect()
    }

    /// A value stepped into the row `key` of the block, shown without writing: the object is drawn
    /// as the generator would rebuild it (UX notes §7). The end of the gesture commits through
    /// [`Session::commit_generated_preview`] (or [`Session::set_generated_value`]);
    /// [`Session::cancel_generated_preview`] drops it. Answers
    /// JSON `{"notices": [...]}` or `{"error": "..."}`.
    pub fn preview_generated_value(&mut self, key: &str, value: &str) -> String {
        if let Some(kind) = self.pending_subject() {
            return self.preview_pending_value(&kind, key, value);
        }
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return json!({"error": "no generated object"}).to_string();
        };
        if self.code_loading(id) {
            return json!({"error": "loading"}).to_string();
        }
        self.publish_code_glyphs(false);
        let Ok(parsed) = serde_json::from_str::<Value>(value) else {
            return json!({"error": "not a value"}).to_string();
        };
        let typed = self
            .document
            .generated(id)
            .and_then(|snapshot| {
                instance::find_kind(&self.manufacturing.extensions, &snapshot.record.kind)
            })
            .and_then(|found| {
                found
                    .kind
                    .params()
                    .find(|param| param.key == key)
                    .and_then(|param| instance::value_from_json(param, &parsed))
            });
        let Some(typed) = typed else {
            return json!({"error": "not a value"}).to_string();
        };
        match instance::plan_value(
            &self.document,
            &self.manufacturing.extensions,
            id,
            key,
            &typed,
        ) {
            Ok(plan) => {
                self.generators.preview = Some(Preview {
                    id,
                    record: plan.record,
                    frame: plan.snapshot.frame,
                    overlay: false,
                    refused: plan.refused,
                    edit: Some((key.to_owned(), value.to_owned())),
                });
                json!({"notices": plan.notices}).to_string()
            }
            Err(_) => json!({"error": "refused"}).to_string(),
        }
    }

    /// Writes the value the preview in flight shows, as [`Session::set_generated_value`] does: the
    /// end of a colour drag or of a held arrow key (`0144` slice 4). The answer is the same JSON;
    /// with no value preview in flight it is `{"written": false, "notices": []}`.
    pub fn commit_generated_preview(&mut self) -> String {
        match self
            .generators
            .preview
            .take()
            .and_then(|preview| preview.edit)
        {
            Some((key, value)) => self.set_generated_value(&key, &value),
            None => json!({"written": false, "notices": []}).to_string(),
        }
    }

    /// Drops the preview in flight: Escape, or a field left without a commit.
    pub fn cancel_generated_preview(&mut self) {
        self.generators.preview = None;
    }

    /// Whether a preview is in flight that draws in place of the committed object.
    pub(in crate::session) fn generated_preview_in_place(&self) -> bool {
        self.generators
            .preview
            .as_ref()
            .is_some_and(|p| !p.overlay && self.selection.contains(p.id))
    }

    /// Replaces the outline of the previewed object in `objects` (the artwork of this frame) by the
    /// rebuilt one, in its own style.
    pub(in crate::session) fn apply_generated_preview(&self, objects: &mut [ObjectSnapshot]) {
        let Some(preview) = self.generators.preview.as_ref().filter(|p| !p.overlay) else {
            return;
        };
        for object in objects.iter_mut() {
            let ObjectSnapshot::Path(path) = object else {
                continue;
            };
            if path.id != preview.id {
                continue;
            }
            let snapshot = curvyo_document_core::GeneratedSnapshot {
                id: preview.id,
                record: preview.record.clone(),
                frame: preview.frame,
                series: None,
            };
            if let Some(shown) =
                curvyo_ui_core::instance_preview::outline_path(&snapshot, path.style.clone())
            {
                *path = shown;
            }
        }
    }
}
