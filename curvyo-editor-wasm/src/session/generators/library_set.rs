//! The Library's built-in Generators set (`specs/0151-generator-ui-polish` criteria 20, 22 and 29,
//! UX notes P9, ADR 0105 decision 10): a tile per kind with its presets, built from the registry
//! and the session's presets, never a scanned source; placing from it does not arm a segment.

use curvyo_document_core::{NodeId, Point};
use curvyo_extension_core::Param;
use curvyo_ui_core::instance::{self, KindRef};
use curvyo_ui_core::instance_source;
use curvyo_ui_core::preset_record::{Preset, PresetReadError, generator_of, name_of};
use curvyo_ui_core::preset_values::{apply_params, holds_content, summary_line};
use serde_json::{Value, json};

use crate::session::{Session, Tool};

/// The reason a Box from path tile or row cannot place (criterion 22).
const NEEDS_OUTLINE: &str = "Select one closed shape first.";

/// Why a record is listed disabled (UX notes P8.1), `None` for one that applies.
fn disabled_reason(
    found: Option<&KindRef>,
    read: &Result<Preset, PresetReadError>,
) -> Option<String> {
    match read {
        Err(error) => Some(error.to_string()),
        Ok(_) if found.is_none() => Some("Generator not available".to_owned()),
        Ok(_) => None,
    }
}

impl Session {
    /// The Library's built-in Generators set as JSON (criteria 20 and 22, UX notes P9): `[{kind,
    /// label, disabled, presets: [{id, name, line, content, disabled}]}]`, a tile per kind in
    /// registry order, then the records of kinds this build lacks or cannot read under
    /// `kind: ""`.
    #[must_use]
    pub fn library_generators_json(&self) -> String {
        let settings = &self.manufacturing.extensions;
        let source_ready = self.library_source().is_some();
        let mut tiles: Vec<Value> = instance::enabled_kinds(settings)
            .into_iter()
            .map(|found| {
                let kind = format!("{}/{}", found.manifest.id, found.kind.id);
                let schema = found.kind.schema();
                let presets: Vec<Value> = self
                    .generator_presets
                    .library
                    .of_kind(&kind)
                    .into_iter()
                    .map(|preset| {
                        json!({
                            "id": preset.id,
                            "name": preset.name,
                            "line": summary_line(&schema, &preset.params),
                            "content": holds_content(&schema, &preset.params),
                            "disabled": Value::Null,
                        })
                    })
                    .collect();
                let disabled =
                    (found.kind.source.is_some() && !source_ready).then_some(NEEDS_OUTLINE);
                json!({
                    "kind": kind,
                    "label": found.kind.label,
                    "disabled": disabled,
                    "presets": presets,
                })
            })
            .collect();
        let unavailable: Vec<Value> = self
            .generator_presets
            .library
            .entries()
            .filter_map(|entry| {
                let generator = match &entry.read {
                    Ok(preset) => Some(preset.generator.clone()),
                    Err(_) => generator_of(&entry.text),
                };
                let found = generator
                    .as_deref()
                    .and_then(|generator| instance::find_kind(settings, generator));
                let reason = disabled_reason(found.as_ref(), &entry.read)?;
                let name = match &entry.read {
                    Ok(preset) => Some(preset.name.clone()),
                    Err(_) => name_of(&entry.text),
                };
                Some(json!({
                    "id": entry.id,
                    "name": name.unwrap_or_else(|| "Preset".to_owned()),
                    "line": generator.unwrap_or_default(),
                    "content": false,
                    "disabled": reason,
                    "renamable": entry.read.is_ok(),
                }))
            })
            .collect();
        if !unavailable.is_empty() {
            tiles.push(json!({
                "kind": "",
                "label": "Not available",
                "disabled": Value::Null,
                "presets": unavailable,
            }));
        }
        Value::Array(tiles).to_string()
    }

    /// The default ghost of `kind` as the drawing of its Library tile (`0151` slice 4 item 2, UX
    /// notes P9): `{d, width, height}` in millimetres, empty for a kind without a ghost (a Box
    /// from path has no outline of its own) or one this build lacks. Asked once per kind and kept
    /// by the page.
    #[must_use]
    pub fn library_generator_ghost_json(&self, kind: &str) -> String {
        let Some(found) = instance::find_kind(&self.manufacturing.extensions, kind) else {
            return String::new();
        };
        if found.kind.source.is_some() {
            return String::new();
        }
        self.publish_code_glyphs(true);
        instance::new_ghost_record(&found)
            .and_then(|record| curvyo_ui_core::instance_preview::ghost_tile(&record))
            .map(|tile| {
                json!({"d": tile.d, "width": tile.width, "height": tile.height}).to_string()
            })
            .unwrap_or_default()
    }

    /// The one closed outline a Box from path tile builds on.
    fn library_source(&self) -> Option<NodeId> {
        let &[id] = self.selection.ids() else {
            return None;
        };
        (!self.document.is_generated(id)
            && self
                .document
                .object(id)
                .is_some_and(|object| instance_source::outline_of(&object).is_some()))
        .then_some(id)
    }

    /// Places one object of `kind` from the Library (criterion 22): with the preset `preset`'s
    /// values, else the values last used; at `at`, else the middle of the visible canvas;
    /// selected, one step "Add `<kind>`"; it ends in Select, no segment armed. Empty on
    /// success, else the reason.
    pub fn place_from_library(
        &mut self,
        kind: &str,
        preset: Option<&str>,
        at: Option<Point>,
    ) -> String {
        match self.library_place(kind, preset, at) {
            Ok(()) => String::new(),
            Err(reason) => reason,
        }
    }

    fn library_place(
        &mut self,
        kind: &str,
        preset: Option<&str>,
        at: Option<Point>,
    ) -> Result<(), String> {
        let found = instance::find_kind(&self.manufacturing.extensions, kind)
            .ok_or("Generator not available")?;
        if self.included_sans_loading(kind) {
            return Err("Loading font\u{2026}".to_owned());
        }
        let schema = found.kind.schema();
        let last = self
            .base_params(kind)
            .unwrap_or_else(|| Param::defaults(&schema));
        let params = match preset {
            Some(id) => {
                let preset = self
                    .generator_presets
                    .library
                    .preset(id)
                    .filter(|preset| preset.generator == kind)
                    .ok_or("The preset cannot be applied.")?;
                apply_params(&schema, &preset.params, &last).params
            }
            None => last,
        };
        self.publish_code_glyphs(true);
        let name = Some(format!("Add {}", instance::noun(found.kind.label)));
        let placed = if found.kind.source.is_some() {
            let source = self.library_source().ok_or(NEEDS_OUTLINE)?;
            self.recording_named_guarded(name, |this| {
                Some(instance_source::place_from_source_with(
                    &this.document,
                    &this.manufacturing.extensions,
                    kind,
                    source,
                    Some(&params),
                ))
            })
            .ok_or("refused")?
            .map_err(|refusal| refusal.to_string())?
        } else {
            let centre = at.unwrap_or_else(|| {
                let (width, height) = self.viewport.canvas_size();
                self.viewport.screen_to_document(width / 2.0, height / 2.0)
            });
            self.recording_named_guarded(name, |this| {
                instance::place_with(
                    &this.document,
                    &this.manufacturing.extensions,
                    kind,
                    centre,
                    &params,
                )
                .ok()
            })
            .ok_or("refused")?
        };
        self.remember_generated(placed);
        self.note_refusal_of(placed);
        // As a placement from the bar, it ends in Select with the object selected and no segment
        // armed (customer 2026-11-28).
        let _ = self.disarm_generator();
        self.set_tool(Tool::Select);
        self.selection.set(&[placed]);
        Ok(())
    }
}
