//! The Picker tab's value fields and the CMYK profile of a session (`specs/0022-color-management`
//! R10, criteria 83 to 89, UX notes U29, ADR p9z7). The model and the loaded profile are session
//! state, never in the document: objects keep sRGB RGBA only (criterion 89).

use curvyo_document_core::Color;
use curvyo_document_core::StyleEdit;
use curvyo_ui_core::{
    CmykProfile, CmykProfileError, ColourModel, FieldText, ModelMemory, colour_of, field_text,
    fields_of,
};
use serde_json::{Value, json};

use super::Session;
use super::colour_memory::{ColourSide, Column};

/// The model, the profile and what the fields remember.
#[derive(Debug, Default)]
pub(in crate::session) struct ModelState {
    pub(super) model: ColourModel,
    pub(super) profile: Option<CmykProfile>,
    /// The file the loaded profile was read from, for the tooltip.
    pub(super) profile_file: String,
    pub(super) memory: [ModelMemory; 2],
}

fn word(side: ColourSide) -> &'static str {
    match side {
        ColourSide::Stroke => "Stroke",
        ColourSide::Fill => "Fill",
    }
}

/// The colour all objects of `column` share (alpha left out), `None` for a mix or no object.
fn shared(column: &Column) -> Option<Color> {
    let (_, first, _) = column.first()?;
    column
        .iter()
        .all(|(_, swatch, _)| swatch.color == first.color)
        .then_some(first.color)
}

impl Session {
    /// The model of the Picker tab's strip, for both blocks (UX notes U29).
    pub fn set_colour_model(&mut self, name: &str) -> bool {
        match ColourModel::from_name(name) {
            Some(model) => {
                self.models.model = model;
                true
            }
            None => false,
        }
    }

    fn model_profile(&self) -> Option<&CmykProfile> {
        self.models.profile.as_ref()
    }

    /// The fields of the chosen model for `side` as JSON: the group's name, the profile line and
    /// each field's text, bar share and value (`"Mixed"` fields have `mixed`).
    pub fn colour_model_json(&mut self, side: ColourSide) -> String {
        self.refresh_colour_old();
        let column = self.colour_column(side);
        let colour = shared(&column);
        let model = self.models.model;
        if let Some(c) = colour {
            self.models.memory[side.index()].remember(c);
        }
        let memory = self.models.memory[side.index()];
        let values = colour.map(|c| fields_of(model, c, self.model_profile(), &memory, true));
        let fields: Vec<Value> = model
            .fields()
            .iter()
            .enumerate()
            .map(|(i, field)| {
                let shown = values.map(|v| v[i].round());
                json!({
                    "label": field.label.to_string(),
                    "name": format!("{} {}", word(side), field.word),
                    "text": shown.map_or_else(String::new, |v| format!("{v:.0}")),
                    "bar": shown.map_or(0.0, |v| v / field.max),
                    "value": shown.unwrap_or(0.0),
                    "max": field.max,
                    "unit": field.unit,
                    "mixed": shown.is_none(),
                })
            })
            .collect();
        let cmyk = model == ColourModel::Cmyk;
        let profile_name = self.models.profile.as_ref().map(|p| p.name().to_owned());
        let group = match (&profile_name, cmyk) {
            (Some(name), true) => format!("CMYK, {name}"),
            (None, true) => "CMYK (no profile)".to_owned(),
            _ => String::new(),
        };
        json!({
            "model": model.name(),
            "group": group,
            "fields": fields,
            "profile": profile_name,
            "profileFile": self.models.profile_file,
        })
        .to_string()
    }

    /// The colour of `side` with field `index` of the model set to `value`, the other fields as the
    /// colour has them (a mix: as the first object has them).
    fn colour_with_field(&mut self, side: ColourSide, index: usize, value: f64) -> Option<Color> {
        // The other fields are what the fields show (criterion 85: a black keeps its last hue and
        // saturation), taken from the committed colour so a drag does not drift through the
        // rounding to 8 bits.
        let column = self.colour_column_at(side, false);
        let base = column.first()?.1.color;
        let model = self.models.model;
        let memory = self.models.memory[side.index()];
        let mut values = fields_of(model, base, self.model_profile(), &memory, true);
        let field = model.fields().get(index)?;
        values[index] = value.clamp(0.0, field.max);
        Some(colour_of(model, values, self.model_profile()))
    }

    /// A tick of a drag on field `index`: shown on the objects without writing. The release is the
    /// panel's settle (one commit, criterion 84).
    pub fn preview_colour_field(&mut self, side: ColourSide, index: usize, value: f64) {
        let Some(color) = self.colour_with_field(side, index, value.round()) else {
            return;
        };
        if !self.style.is_active() {
            self.refresh_colour_old();
        }
        self.preview_style_edit(match side {
            ColourSide::Stroke => StyleEdit::StrokeColor(color),
            ColourSide::Fill => StyleEdit::FillColor(color),
        });
    }

    /// Writes the colour with field `index` at `value` as one commit and one undo step, alpha kept.
    /// `false` when nothing changes.
    fn commit_colour_field(&mut self, side: ColourSide, index: usize, value: f64) -> bool {
        let before = self.column_before_commit(side);
        let Some(color) = self.colour_with_field(side, index, value) else {
            return false;
        };
        let edit = match side {
            ColourSide::Stroke => StyleEdit::StrokeColor(color),
            ColourSide::Fill => StyleEdit::FillColor(color),
        };
        let wrote = self.apply_style_edit(&edit);
        self.record_colour_commit(side, &before);
        wrote
    }

    /// Enter or Tab in field `index`: `"committed"`, `"unchanged"` (the typed value is the shown
    /// one) or `"invalid:number"` / `"invalid:range"`.
    pub fn set_colour_field_text(&mut self, side: ColourSide, index: usize, text: &str) -> String {
        let model = self.models.model;
        match field_text(model, index, text) {
            FieldText::NotANumber => "invalid:number".to_owned(),
            FieldText::OutOfRange => "invalid:range".to_owned(),
            FieldText::Value(value) => {
                let column = self.colour_column(side);
                if let Some(color) = shared(&column) {
                    let memory = self.models.memory[side.index()];
                    let shown = fields_of(model, color, self.model_profile(), &memory, true);
                    if (shown[index].round() - value).abs() < f64::EPSILON {
                        return "unchanged".to_owned();
                    }
                }
                if self.commit_colour_field(side, index, value) {
                    "committed".to_owned()
                } else {
                    "unchanged".to_owned()
                }
            }
        }
    }

    /// An arrow key on field `index`: `steps` whole units from the value shown, previewed; the
    /// key-up commits (the panel's gesture, as the Width field), so a held key is one undo step.
    pub fn step_colour_field(&mut self, side: ColourSide, index: usize, steps: i32) {
        let model = self.models.model;
        let column = self.colour_column(side);
        let Some(color) = column.first().map(|(_, swatch, _)| swatch.color) else {
            return;
        };
        let memory = self.models.memory[side.index()];
        let shown = fields_of(model, color, self.model_profile(), &memory, true);
        let Some(field) = model.fields().get(index) else {
            return;
        };
        let next = (shown[index].round() + f64::from(steps)).clamp(0.0, field.max);
        self.preview_colour_field(side, index, next);
    }

    /// Loads the CMYK profile `bytes` read from `file_name` (criterion 87): the host keeps its own copy of the bytes. A refused file changes nothing.
    ///
    /// # Errors
    /// [`CmykProfileError`], whose text is the line the panel shows.
    pub fn load_cmyk_profile(
        &mut self,
        bytes: &[u8],
        file_name: &str,
    ) -> Result<(), CmykProfileError> {
        let profile = CmykProfile::read(bytes, file_name)?;
        self.models.profile = Some(profile);
        file_name.clone_into(&mut self.models.profile_file);
        Ok(())
    }

    /// The app's stored profile, read at start: one that no longer reads is no profile and left
    /// untouched (ADR p9z7 decision 5).
    pub fn restore_cmyk_profile(&mut self, bytes: &[u8], file_name: &str) {
        if let Ok(profile) = CmykProfile::read(bytes, file_name) {
            self.models.profile = Some(profile);
            file_name.clone_into(&mut self.models.profile_file);
        }
    }

    /// Forget profile: back to the plain formula; the host removes its copy. `false` when there is
    /// none.
    pub fn forget_cmyk_profile(&mut self) -> bool {
        if self.models.profile.take().is_none() {
            return false;
        }
        self.models.profile_file.clear();
        true
    }
}
