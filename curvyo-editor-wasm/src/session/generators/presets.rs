//! The maker's generator presets in a session (`specs/0151-generator-ui-polish` criteria 19 to
//! 23, ADR 0105 decision 9): the listed records, the host writes and the preset row of the
//! Generator block (the Library's set is `library_set.rs`). The rules live in
//! `curvyo_ui_core::preset_*`; this is the glue to the pending object, the selection and history.

use curvyo_document_core::NodeId;
use curvyo_extension_core::StoredParams;
use curvyo_laser_core::LibraryWrite;
use curvyo_ui_core::instance;
use curvyo_ui_core::preset_library::{PresetLibrary, PresetRefusal};
use curvyo_ui_core::preset_record::name_of;
use curvyo_ui_core::preset_values::{
    apply_params, changed_notice, has_content_param, holds_content, save_params, summary_line,
    update_params,
};
use serde_json::{Value, json};

use crate::session::Session;

/// The step name of a preset applied to a placed object (criterion 21).
const APPLY_STEP: &str = "Apply preset";

/// The presets of this session and what waits for the host.
#[derive(Debug, Default)]
pub(in crate::session) struct PresetState {
    /// The listed records.
    pub(in crate::session) library: PresetLibrary,
    /// The host writes not taken yet.
    outbox: Vec<LibraryWrite>,
    /// The preset last applied: the target (`NodeId::NONE` for the pending object), its id and the
    /// values the target had right after, so the row names it until the values change (UX notes
    /// P1.3; a value set back by hand names it again, **Proposal**).
    applied: Option<(NodeId, String, StoredParams)>,
}

/// The block a preset command acts on: the pending object of an armed kind or one placed object.
struct Target {
    kind: String,
    node: NodeId,
    params: StoredParams,
}

fn answer(result: Result<Value, String>) -> String {
    match result {
        Ok(value) => value.to_string(),
        Err(error) => json!({"error": error}).to_string(),
    }
}

impl Session {
    /// Reads the records the host listed, `[{"name": "<id>.json", "text": "..."}]` (ADR 0105
    /// decision 9: at open and after each write); anything else lists none.
    pub fn load_generator_presets_json(&mut self, json: &str) {
        #[derive(serde::Deserialize)]
        struct Listed {
            name: String,
            text: String,
        }
        let files: Vec<(String, String)> = serde_json::from_str::<Vec<Listed>>(json)
            .unwrap_or_default()
            .into_iter()
            .map(|listed| (listed.name, listed.text))
            .collect();
        self.generator_presets.library = PresetLibrary::load(&files);
    }

    /// The host writes made since the last call, in order, as JSON `[{"op": "write", "id",
    /// "text"} | {"op": "remove", "id"}]`. They are tapped for the device group's list, which
    /// keeps a preset out of the stream until its toggle was switched on (criterion 25).
    pub fn take_generator_preset_writes_json(&mut self) -> String {
        let writes = std::mem::take(&mut self.generator_presets.outbox);
        let kind = curvyo_document_core::LibraryKind::GeneratorPreset;
        let out: Vec<Value> = writes
            .iter()
            .map(|write| match write {
                LibraryWrite::Write { id, text } => {
                    self.library.tap_write(kind, id, text);
                    json!({"op": "write", "id": id, "text": text})
                }
                LibraryWrite::Remove { id } => {
                    self.library.tap_remove(kind, id);
                    json!({"op": "remove", "id": id})
                }
            })
            .collect();
        Value::Array(out).to_string()
    }

    pub(in crate::session) fn queue_preset_write(&mut self, write: LibraryWrite) {
        self.generator_presets.outbox.push(write);
    }

    /// The block the preset row belongs to: the pending object, else the one selected generated
    /// object of a kind this build has.
    fn preset_target(&self) -> Option<Target> {
        if let Some(kind) = self.pending_subject() {
            let params = self.pending_snapshot(&kind)?.record.params;
            return Some(Target {
                kind,
                node: NodeId::NONE,
                params,
            });
        }
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return None;
        };
        if self.selection.ids().len() != 1 {
            return None;
        }
        let stored = self.document.generated_params(id)?;
        instance::find_kind(&self.manufacturing.extensions, &stored.kind)?;
        Some(Target {
            kind: stored.kind,
            node: id,
            params: stored.params,
        })
    }

    /// The preset row of the Generator block as JSON (UX notes P1, P2, P7): `{kind, label,
    /// applied, content, rows: [{id, name, line, content}], empty}`, or `null` without a block.
    #[must_use]
    pub fn generator_presets_json(&self) -> String {
        let Some(target) = self.preset_target() else {
            return "null".to_owned();
        };
        let Some(found) = instance::find_kind(&self.manufacturing.extensions, &target.kind) else {
            return "null".to_owned();
        };
        let schema = found.kind.schema();
        let applied = self
            .generator_presets
            .applied
            .as_ref()
            .filter(|(node, id, params)| {
                *node == target.node
                    && *params == target.params
                    && self.generator_presets.library.preset(id).is_some()
            })
            .map(|(_, id, _)| id.clone());
        let presets = self.generator_presets.library.of_kind(&target.kind);
        let label = applied
            .as_deref()
            .and_then(|id| presets.iter().find(|preset| preset.id == id))
            .map_or_else(|| "Custom".to_owned(), |preset| preset.name.clone());
        let rows: Vec<Value> = presets
            .iter()
            .map(|preset| {
                json!({
                    "id": preset.id,
                    "name": preset.name,
                    "line": summary_line(&schema, &preset.params),
                    "content": holds_content(&schema, &preset.params),
                })
            })
            .collect();
        let noun = instance::noun(found.kind.label);
        json!({
            "kind": target.kind,
            "label": label,
            "applied": applied,
            "content": has_content_param(&schema),
            // Keep the content starts off for a secret (criterion 11b).
            "keep_default": !curvyo_ui_core::content_problems::is_sensitive(&target.params),
            "rows": rows,
            "empty": format!("No {noun} presets yet."),
            "list_name": format!("{} presets", found.kind.label),
        })
        .to_string()
    }

    /// Save as preset (criterion 19): the block's values as a new preset of its kind, `name`
    /// typed or `None` for the automatic name; no document step. Answers `{"id", "name"}` or
    /// `{"error"}`.
    pub fn save_generator_preset(
        &mut self,
        name: Option<&str>,
        keep_content: bool,
        now_ms: u64,
    ) -> String {
        answer(self.save_preset(name, keep_content, now_ms))
    }

    fn save_preset(
        &mut self,
        name: Option<&str>,
        keep_content: bool,
        now_ms: u64,
    ) -> Result<Value, String> {
        let target = self.preset_target().ok_or("no generator block")?;
        let found = instance::find_kind(&self.manufacturing.extensions, &target.kind)
            .ok_or("unknown generator")?;
        let params = save_params(&found.kind.schema(), &target.params, keep_content);
        let id = self.new_record_id();
        let write = self
            .generator_presets
            .library
            .save(&id, &target.kind, found.kind.label, name, params, now_ms)
            .map_err(|refusal| refusal.to_string())?;
        self.queue_preset_write(write);
        let name = self
            .generator_presets
            .library
            .preset(&id)
            .map(|preset| preset.name.clone())
            .unwrap_or_default();
        // The values are now this preset's (UX notes P4.3).
        self.generator_presets.applied = Some((target.node, id.clone(), target.params));
        Ok(json!({"id": id, "name": name}))
    }

    /// Picks the preset `id` in the block's row (criterion 21): the pending values become the
    /// preset's (no step, remembered), or the placed object's in one step "Apply preset". Answers
    /// `{"notice"}` (empty when nothing was changed to fit) or `{"error"}`.
    pub fn apply_generator_preset(&mut self, id: &str) -> String {
        answer(self.apply_preset(id))
    }

    fn apply_preset(&mut self, id: &str) -> Result<Value, String> {
        let target = self.preset_target().ok_or("no generator block")?;
        let preset = self
            .generator_presets
            .library
            .preset(id)
            .filter(|preset| preset.generator == target.kind)
            .cloned()
            .ok_or("The preset cannot be applied.")?;
        let found = instance::find_kind(&self.manufacturing.extensions, &target.kind)
            .ok_or("unknown generator")?;
        let schema = found.kind.schema();
        let applied = apply_params(&schema, &preset.params, &target.params);
        let notice = changed_notice(&schema, &applied.changed).unwrap_or_default();
        self.publish_code_glyphs(true);
        let after = if target.node == NodeId::NONE {
            let (record, _) =
                instance::new_record_with(&found, &applied.params).ok_or("unknown generator")?;
            self.remember_params(&target.kind, &record.params);
            let params = record.params.clone();
            self.generators.pending = Some(record);
            self.generators.preview = None;
            params
        } else {
            let node = target.node;
            let outcome = self.recording_named_guarded(Some(APPLY_STEP.to_owned()), |this| {
                instance::change_values(
                    &this.document,
                    &this.manufacturing.extensions,
                    node,
                    &applied.params,
                )
                .ok()
            });
            let changed = outcome.ok_or("refused")?;
            self.remember_generated(node);
            let params = self
                .document
                .generated_params(node)
                .map(|stored| stored.params)
                .unwrap_or_default();
            self.generators
                .refusals
                .borrow_mut()
                .insert(node, (params.clone(), changed.refused));
            params
        };
        self.generator_presets.applied = Some((target.node, id.to_owned(), after));
        Ok(json!({"notice": notice}))
    }

    /// Update preset (criterion 23): the preset `id` takes the block's current values; keys this
    /// build does not know stay; content only with `keep_content`. Answers `{}` or `{"error"}`.
    pub fn update_generator_preset(&mut self, id: &str, keep_content: bool, now_ms: u64) -> String {
        answer(self.update_preset(id, keep_content, now_ms))
    }

    fn update_preset(
        &mut self,
        id: &str,
        keep_content: bool,
        now_ms: u64,
    ) -> Result<Value, String> {
        let target = self.preset_target().ok_or("no generator block")?;
        let old = self
            .generator_presets
            .library
            .preset(id)
            .filter(|preset| preset.generator == target.kind)
            .cloned()
            .ok_or_else(|| PresetRefusal::Unavailable.to_string())?;
        let found = instance::find_kind(&self.manufacturing.extensions, &target.kind)
            .ok_or("unknown generator")?;
        let params = update_params(
            &found.kind.schema(),
            &target.params,
            &old.params,
            keep_content,
        );
        let write = self
            .generator_presets
            .library
            .update(id, params, now_ms)
            .map_err(|refusal| refusal.to_string())?;
        self.queue_preset_write(write);
        self.generator_presets.applied = Some((target.node, id.to_owned(), target.params));
        Ok(json!({}))
    }

    /// Rename (criterion 23): only the name and `modified` change; a readable record of a kind
    /// this build lacks may be renamed too. Answers `{"name"}` or `{"error"}`.
    pub fn rename_generator_preset(&mut self, id: &str, name: &str, now_ms: u64) -> String {
        let result = self
            .generator_presets
            .library
            .rename(id, name, now_ms)
            .map_err(|refusal| refusal.to_string())
            .map(|write| {
                self.queue_preset_write(write);
                let name = self
                    .generator_presets
                    .library
                    .preset(id)
                    .map(|preset| preset.name.clone())
                    .unwrap_or_default();
                json!({ "name": name })
            });
        answer(result)
    }

    /// Delete (criterion 23): the record goes, also one that does not read; no undo, objects
    /// placed from it stay as they are. Whether it was there.
    pub fn delete_generator_preset(&mut self, id: &str) -> bool {
        let Some(write) = self.generator_presets.library.delete(id) else {
            return false;
        };
        self.queue_preset_write(write);
        true
    }

    /// The name of the preset record `id` for a sync notice.
    pub(in crate::session) fn preset_name(&self, id: &str) -> Option<String> {
        let entry = self.generator_presets.library.get(id)?;
        match &entry.read {
            Ok(preset) => Some(preset.name.clone()),
            Err(_) => name_of(&entry.text),
        }
    }

    /// The exact text of the preset record `id`.
    pub(in crate::session) fn preset_text(&self, id: &str) -> Option<String> {
        self.generator_presets
            .library
            .get(id)
            .map(|entry| entry.text.clone())
    }
}
