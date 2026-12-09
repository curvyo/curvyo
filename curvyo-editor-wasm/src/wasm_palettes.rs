//! The colour block's palettes, history and old colours as a `wasm-bindgen` surface
//! (`specs/0022-color-management`, ADR 54aq): the stored texts in, the host writes out, the block's
//! view as JSON; strings and scalars only (ADR 0001 §5). Every method passes straight to
//! `Session` (`session/palettes.rs`).

use curvyo_ui_core::colour_swatch::Swatch;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::session::{ColourSide, PaletteWrite};
use crate::wasm_api::WasmSession;

/// Unix milliseconds from the page's clock (a clock before 1970 reads as 0).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a clock far inside u64
fn millis(now_ms: f64) -> u64 {
    now_ms.max(0.0) as u64
}

#[wasm_bindgen]
impl WasmSession {
    /// Reads the host's palettes: `{"files": [{"name": "<id>.gpl", "text": "..."}], "legacy":
    /// [{"name": "<id>.json", "text": "..."}], "migrated": bool, "choice": "<text>" | null}`.
    /// Anything else lists none.
    pub fn load_palettes(&mut self, json: &str) {
        #[derive(serde::Deserialize, Default)]
        struct Listed {
            name: String,
            text: String,
        }
        #[derive(serde::Deserialize, Default)]
        struct Stored {
            #[serde(default)]
            files: Vec<Listed>,
            #[serde(default)]
            legacy: Vec<Listed>,
            #[serde(default)]
            migrated: bool,
            #[serde(default)]
            choice: Option<String>,
        }
        let stored: Stored = serde_json::from_str(json).unwrap_or_default();
        let pairs = |listed: Vec<Listed>| -> Vec<(String, String)> {
            listed.into_iter().map(|l| (l.name, l.text)).collect()
        };
        let (files, legacy) = (pairs(stored.files), pairs(stored.legacy));
        self.session
            .load_palettes(&files, &legacy, stored.migrated, stored.choice.as_deref());
    }

    /// Reads the host's `colour-history.json` text; empty for no file.
    pub fn load_colour_history(&mut self, text: &str) {
        self.session
            .load_colour_history((!text.is_empty()).then_some(text));
    }

    /// The history after the host read `stored` (empty for no file): the text to write with
    /// `hex` put first, empty when a newer file stands and nothing may be written.
    pub fn merge_colour_history(&self, stored: &str, hex: &str) -> String {
        let Some(swatch) = Swatch::from_hex(hex) else {
            return String::new();
        };
        self.session
            .merge_colour_history((!stored.is_empty()).then_some(stored), swatch)
            .unwrap_or_default()
    }

    /// The host wrote what `merge_colour_history` made: no entry is unsaved any more.
    pub fn colour_history_saved(&mut self) {
        self.session.colour_history_saved();
    }

    /// The host writes made since the last call, as JSON `[{"op": "write", "id", "text"} |
    /// {"op": "remove", "id"} | {"op": "choice", "text"} | {"op": "history", "hex"}]`.
    pub fn take_palette_writes(&mut self) -> String {
        let writes: Vec<Value> = self
            .session
            .take_palette_outbox()
            .into_iter()
            .map(|write| match write {
                PaletteWrite::Write { id, text } => json!({"op": "write", "id": id, "text": text}),
                PaletteWrite::Remove { id } => json!({"op": "remove", "id": id}),
                PaletteWrite::Choice { text } => json!({"op": "choice", "text": text}),
                PaletteWrite::Marker => json!({"op": "marker"}),
                PaletteWrite::History { swatch } => json!({"op": "history", "hex": swatch.hex()}),
            })
            .collect();
        Value::Array(writes).to_string()
    }

    /// The colour block's view for Stroke and Fill, the history and the palettes as JSON.
    pub fn colour_blocks_json(&mut self) -> String {
        self.session.colour_blocks_json()
    }

    /// A click or Enter on a swatch of History or Palette: `side` is `"stroke"` or `"fill"`, `hex`
    /// the `#RRGGBBAA`. One commit.
    pub fn apply_colour_swatch(&mut self, side: &str, hex: &str) -> bool {
        match (ColourSide::from_name(side), Swatch::from_hex(hex)) {
            (Some(side), Some(swatch)) => self.session.apply_colour_swatch(side, swatch),
            _ => false,
        }
    }

    /// The old button: every object takes its own old colour, one commit.
    pub fn restore_old_colours(&mut self, side: &str) -> bool {
        ColourSide::from_name(side).is_some_and(|side| self.session.restore_old_colours(side))
    }

    /// Applies entry `index` of the palette `palette` to the objects, with its thread link when it
    /// has a maker and a code; the project then uses that palette (criteria 68, 77).
    pub fn apply_palette_entry(&mut self, side: &str, palette: &str, index: u32) -> bool {
        ColourSide::from_name(side).is_some_and(|side| {
            self.session
                .apply_palette_entry(side, palette, index as usize)
        })
    }

    /// Add to my palettes: the id of the new user palette, empty when refused.
    pub fn add_to_my_palettes(&mut self, id: &str, now_ms: f64) -> String {
        self.session
            .add_to_my_palettes(id, millis(now_ms))
            .unwrap_or_default()
    }

    /// How many entries the last Copy palette or Add to my palettes left beyond 512, once.
    pub fn take_copy_beyond(&mut self) -> u32 {
        u32::try_from(self.session.take_copy_beyond()).unwrap_or(u32::MAX)
    }

    /// Makes the palette `id` the active one.
    pub fn select_palette(&mut self, id: &str) -> bool {
        self.session.select_palette(id)
    }

    /// New palette: its id, empty when refused.
    pub fn new_palette(&mut self, now_ms: f64) -> String {
        self.session.new_palette(millis(now_ms)).unwrap_or_default()
    }

    /// Copy palette: the copy's id, empty when refused.
    pub fn copy_palette(&mut self, source: &str, now_ms: f64) -> String {
        self.session
            .copy_palette(source, millis(now_ms))
            .unwrap_or_default()
    }

    /// Rename palette: empty when renamed, else the inline message of the refusal.
    pub fn rename_palette(&mut self, id: &str, typed: &str, now_ms: f64) -> String {
        match self.session.rename_palette(id, typed, millis(now_ms)) {
            Ok(None) => String::new(),
            Ok(Some(message)) => message,
            Err(refusal) => refusal.to_string(),
        }
    }

    /// Delete palette.
    pub fn delete_palette(&mut self, id: &str) -> bool {
        self.session.delete_palette(id).is_ok()
    }

    /// Add current color: empty when added, else the cause.
    pub fn add_current_colour(&mut self, side: &str, now_ms: f64) -> String {
        let Some(side) = ColourSide::from_name(side) else {
            return "No such color".to_owned();
        };
        match self.session.add_current_colour(side, millis(now_ms)) {
            Ok(()) => String::new(),
            Err(refusal) => refusal.to_string(),
        }
    }

    /// What the last pick into the palette did, once: JSON `{"added": bool, "index": n}`, empty
    /// when there was none.
    pub fn take_palette_pick(&mut self) -> String {
        self.session
            .take_palette_pick()
            .map_or_else(String::new, |pick| {
                json!({"added": pick.added, "index": pick.index}).to_string()
            })
    }

    /// Sets (or, with an empty `name`, clears) the name of entry `index` of the palette `id`.
    pub fn set_palette_entry_name(
        &mut self,
        id: &str,
        index: u32,
        name: &str,
        now_ms: f64,
    ) -> bool {
        self.session
            .set_palette_entry_name(id, index as usize, Some(name), millis(now_ms))
            .is_ok()
    }

    /// Remove entry `index` of the palette `id`.
    pub fn remove_palette_entry(&mut self, id: &str, index: u32, now_ms: f64) -> bool {
        self.session
            .remove_palette_entry(id, index as usize, millis(now_ms))
            .is_ok()
    }

    /// Moves entry `from` of the palette `id` to the place `to`.
    pub fn move_palette_entry(&mut self, id: &str, from: u32, to: u32, now_ms: f64) -> bool {
        self.session
            .move_palette_entry(id, from as usize, to as usize, millis(now_ms))
            .is_ok()
    }

    /// Imports a `.gpl` file as a new, active palette: JSON `{"id", "count", "unreadable",
    /// "duplicates", "beyond", "namesCut"}` or `{"error": "<sentence>"}`.
    pub fn import_gpl(&mut self, bytes: &[u8], file_name: &str, now_ms: f64) -> String {
        match self.session.import_gpl(bytes, file_name, millis(now_ms)) {
            Ok(done) => json!({
                "id": done.id,
                "count": done.count,
                "unreadable": done.report.unreadable,
                "duplicates": done.report.duplicates,
                "beyond": done.report.beyond,
                "namesCut": done.report.names_cut,
            })
            .to_string(),
            Err(error) => json!({"error": error}).to_string(),
        }
    }

    /// The `.gpl` file of the palette `id`: JSON `{"fileName", "text", "flattened"}` or
    /// `{"error": "<sentence>"}`.
    #[must_use]
    pub fn export_gpl(&self, id: &str) -> String {
        match self.session.export_gpl(id) {
            Ok(file) => json!({
                "fileName": file.file_name,
                "text": file.text,
                "flattened": file.flattened,
            })
            .to_string(),
            Err(error) => json!({"error": error}).to_string(),
        }
    }
}

/// The largest `.gpl` file the hosts read, bytes.
#[wasm_bindgen]
#[must_use]
pub fn max_gpl_bytes() -> u32 {
    u32::try_from(curvyo_ui_core::palette_gpl::MAX_GPL_BYTES).unwrap_or(u32::MAX)
}
