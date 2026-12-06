//! The Text tool's `wasm-bindgen` surface (`specs/0074-text-objects`): the input sink's messages,
//! the Text bar, the Fonts tab, the fonts the host lists and hands in, and Object to path. Every
//! method is a pass-through to `Session`; strings and scalars only (ADR 0001 §5).

use curvyo_text_core::WeightBand;
use curvyo_ui_core::{CaretMove, FontBlock, Greyed, Pressed, StyleButton, TextInput, TextRefusal};
use wasm_bindgen::prelude::*;

use crate::session::{ObjectToPathOutcome, StyleOutcome, TextSizeOutcome};
use crate::wasm_api::WasmSession;

/// The code of a refusal for texts that do not convert (criteria 24, 29): `"fonts_loading"`
/// when a face's bytes have not arrived, `"single_line_texts"` for single-line texts refused by
/// a command on areas (`0076` criterion 19), else `"missing_fonts"`.
pub(crate) const fn refusal_kind(refusal: &TextRefusal) -> &'static str {
    if refusal.no_area {
        "single_line_texts"
    } else if refusal.loading {
        "fonts_loading"
    } else {
        "missing_fonts"
    }
}

/// What the Text bar shows.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct TextBarStateView {
    /// Shown: the Text tool, or a selection with a text.
    pub shown: bool,
    /// "Source Sans 3 Regular"; empty for "Mixed".
    #[wasm_bindgen(getter_with_clone)]
    pub font: String,
    /// A subject face is missing on this computer.
    pub missing: bool,
    /// How many different faces the subject texts use.
    pub faces: u32,
    /// How many of them are missing.
    pub missing_faces: u32,
    /// The size in mm; NaN for "Mixed".
    pub size_mm: f64,
    /// The one edited or selected text the font preview follows; empty for none.
    #[wasm_bindgen(getter_with_clone)]
    pub sample_node: String,
    /// That text's first line, at most 200 characters.
    #[wasm_bindgen(getter_with_clone)]
    pub sample: String,
    /// The Style group (`specs/0078-font-style-buttons`), as JSON: `{"weights": [button; 5],
    /// "italic": button}`, a button `{"pressed": "off"|"on"|"mixed", "greyed": null | {"kind":
    /// "not_in"|"not_in_as_italic"|"not_in_as_upright"|"not_in_any"|"font_missing", "name",
    /// "count"}}`.
    #[wasm_bindgen(getter_with_clone)]
    pub style_json: String,
    /// The pressed alignment (`specs/0079-text-layout-controls` criterion 1): `"left"`,
    /// `"centre"`, `"right"`, `"justify"`, or empty when the subject texts differ.
    #[wasm_bindgen(getter_with_clone)]
    pub align: String,
    /// The pressed writing mode (criterion 20): `"horizontal"`, `"vertical-rl"`,
    /// `"vertical-lr"`, or empty when the subject texts differ.
    #[wasm_bindgen(getter_with_clone)]
    pub writing_mode: String,
    /// The pressed glyph orientation: `"auto"`, `"upright"`, `"sideways"`, or empty.
    #[wasm_bindgen(getter_with_clone)]
    pub orientation: String,
}

/// A Style button as JSON.
fn style_button_json(button: &StyleButton) -> serde_json::Value {
    let pressed = match button.pressed {
        Pressed::Off => "off",
        Pressed::On => "on",
        Pressed::Mixed => "mixed",
    };
    let greyed = button.greyed.as_ref().map(|greyed| {
        let (kind, name, count) = match greyed {
            Greyed::NotIn(name) => ("not_in", name.as_str(), 0),
            Greyed::NotInAsItalic(name) => ("not_in_as_italic", name.as_str(), 0),
            Greyed::NotInAsUpright(name) => ("not_in_as_upright", name.as_str(), 0),
            Greyed::NotInAny(count) => ("not_in_any", "", *count),
            Greyed::FontMissing => ("font_missing", "", 0),
        };
        serde_json::json!({ "kind": kind, "name": name, "count": count })
    });
    serde_json::json!({ "pressed": pressed, "greyed": greyed })
}

/// The weight band of a button's code.
fn weight_band(code: &str) -> Option<WeightBand> {
    Some(match code {
        "extra-light" => WeightBand::ExtraLight,
        "light" => WeightBand::Light,
        "regular" => WeightBand::Regular,
        "bold" => WeightBand::Bold,
        "extra-bold" => WeightBand::ExtraBold,
        _ => return None,
    })
}

/// A press's outcome as JSON `{"set", "left", "upright"}`, or empty when nothing happened.
fn style_outcome_json(outcome: Option<StyleOutcome>) -> String {
    outcome.map_or_else(String::new, |o| {
        serde_json::json!({ "set": o.set, "left": o.left, "upright": o.upright }).to_string()
    })
}

/// What Object to path did: `kind` is `"ignored"`, `"converted"`, `"series_refused"` (`face` holds the sentence), `"missing_fonts"` (`count`
/// texts; `face` names the face when there is one) or `"fonts_loading"`.
#[wasm_bindgen]
#[derive(Debug, Clone, Default)]
pub struct ObjectToPathView {
    /// The outcome code.
    #[wasm_bindgen(getter_with_clone)]
    pub kind: String,
    /// The texts to blame.
    pub count: u32,
    /// The one missing face, "Source Serif 4 Bold"; empty for several.
    #[wasm_bindgen(getter_with_clone)]
    pub face: String,
}

fn caret_move(code: &str) -> Option<CaretMove> {
    Some(match code {
        "left" => CaretMove::Left,
        "right" => CaretMove::Right,
        "up" => CaretMove::Up,
        "down" => CaretMove::Down,
        "home" => CaretMove::LineStart,
        "end" => CaretMove::LineEnd,
        "word-left" => CaretMove::WordLeft,
        "word-right" => CaretMove::WordRight,
        _ => return None,
    })
}

fn block(code: &str) -> Option<FontBlock> {
    Some(match code {
        "curvyo" => FontBlock::Curvyo,
        "included" => FontBlock::Included,
        "system" => FontBlock::System,
        _ => return None,
    })
}

#[wasm_bindgen]
impl WasmSession {
    /// Whether a text is in edit mode: the host keeps focus in the hidden input sink.
    #[must_use]
    pub fn text_editing(&self) -> bool {
        self.session.text_editing()
    }

    /// Typed, pasted or composed characters at the caret. Returns whether the character limit
    /// cut them (the notice of criterion 31).
    pub fn text_insert(&mut self, text: &str) -> bool {
        self.session
            .text_input(TextInput::Insert(text.to_owned()))
            .limited
    }

    /// A character from the glyph table (`specs/0082-glyph-table` criteria 12 to 14): at the
    /// caret, or in the one selected text at its end, or as a new text centred on the visible
    /// drawing. JSON `{"editing", "limited"}`.
    pub fn insert_from_glyph_table(&mut self, ch: &str) -> String {
        let outcome = self.session.insert_from_glyph_table(ch);
        serde_json::json!({ "editing": outcome.editing, "limited": outcome.limited }).to_string()
    }

    /// The face the glyph table shows, as JSON `{family, style, missing, index}` or `null`.
    #[must_use]
    pub fn glyph_subject(&self) -> String {
        self.session.glyph_subject_json()
    }

    /// Backspace (`backward`) or Delete.
    pub fn text_delete(&mut self, backward: bool) {
        self.session.text_input(if backward {
            TextInput::DeleteBackward
        } else {
            TextInput::DeleteForward
        });
    }

    /// A caret move: `"left"`, `"right"`, `"up"`, `"down"`, `"home"`, `"end"`, `"word-left"`,
    /// `"word-right"`; `extend` with Shift.
    pub fn text_move(&mut self, code: &str, extend: bool) {
        if let Some(to) = caret_move(code) {
            self.session.text_input(TextInput::Move { to, extend });
        }
    }

    /// Alt+arrows in edit mode (`specs/0079-text-layout-controls` criterion 29): `right` −1 or 1
    /// (Left, Right), `up` 1 or −1 (Up, Down), `coarse` with Shift; the session maps them to the
    /// kerns by the writing mode. Returns the readout ("Kern +0.3, 0.0 mm"), empty when nothing
    /// changed.
    pub fn text_kern(&mut self, right: i32, up: i32, coarse: bool) -> String {
        self.session.text_kern(right, up, coarse)
    }

    /// Ctrl+A in edit mode.
    pub fn text_select_all(&mut self) {
        self.session.text_input(TextInput::SelectAll);
    }

    /// The IME composition so far and its caret (UTF-16 offset in it); empty ends it.
    pub fn text_preedit(&mut self, text: &str, caret_utf16: u32) {
        let mut units = 0_u32;
        let caret = text
            .char_indices()
            .find(|(_, c)| {
                let before = units;
                units += u32::try_from(c.len_utf16()).unwrap_or(1);
                before >= caret_utf16
            })
            .map_or(text.len(), |(i, _)| i);
        self.session.text_input(TextInput::Preedit {
            text: text.to_owned(),
            caret,
        });
    }

    /// Ctrl+Z (`redo` false) or Ctrl+Shift+Z inside edit mode.
    pub fn text_undo(&mut self, redo: bool) {
        self.session.text_input(if redo {
            TextInput::Redo
        } else {
            TextInput::Undo
        });
    }

    /// The selected characters (Copy and Cut; Cut then deletes them).
    #[must_use]
    pub fn text_selected(&self) -> String {
        self.session.text_selected()
    }

    /// Takes the notice that edit mode ended without its text being written.
    pub fn take_text_write_failed(&mut self) -> bool {
        self.session.take_text_write_failed()
    }

    /// Takes the notice "A text holds at most 10000 characters."
    pub fn take_text_limit_notice(&mut self) -> bool {
        self.session.take_text_limit_notice()
    }

    /// Ends edit mode as its one step; returns whether it was on.
    pub fn finish_text_edit(&mut self) -> bool {
        self.session.finish_text_edit()
    }

    /// Writes the session as its step and edit mode goes on (Save in edit mode).
    pub fn checkpoint_text_edit(&mut self) {
        self.session.checkpoint_text_edit();
    }

    /// The caret's blink phase.
    pub fn set_text_caret_on(&mut self, on: bool) {
        self.session.set_text_caret_on_if_changed(on);
    }

    /// The caret's canvas point in CSS px, `[x, y]`, or empty outside edit mode: where the sink
    /// sits for the IME window.
    #[must_use]
    pub fn text_caret_point(&self) -> Vec<f64> {
        self.session
            .text_caret_screen_point()
            .map(|(x, y)| vec![x, y])
            .unwrap_or_default()
    }

    /// The edited string and its selection (scalar positions) as JSON `{"text", "start",
    /// "end"}`, or `"null"`: what the sink mirrors.
    #[must_use]
    pub fn text_sink_json(&self) -> String {
        self.session.text_sink_state().map_or_else(
            || "null".to_owned(),
            |(text, start, end)| {
                serde_json::json!({ "text": text, "start": start, "end": end }).to_string()
            },
        )
    }

    /// What the Text bar shows.
    #[must_use]
    pub fn text_bar(&self) -> TextBarStateView {
        let bar = self.session.text_bar();
        TextBarStateView {
            shown: bar.shown,
            font: bar.font,
            missing: bar.missing,
            faces: bar.faces,
            missing_faces: bar.missing_faces,
            size_mm: bar.size_mm.unwrap_or(f64::NAN),
            sample_node: bar.sample_node,
            sample: bar.sample,
            style_json: serde_json::json!({
                "weights": bar.style.weights.iter().map(style_button_json).collect::<Vec<_>>(),
                "italic": style_button_json(&bar.style.italic),
            })
            .to_string(),
            align: crate::wasm_text_layout::align_code(self.session.text_alignment()).to_owned(),
            writing_mode: crate::wasm_text_layout::writing_mode_code(
                self.session.text_writing_mode(),
            )
            .to_owned(),
            orientation: crate::wasm_text_layout::orientation_code(
                self.session.text_glyph_orientation(),
            )
            .to_owned(),
        }
    }

    /// A press on a weight button: `"extra-light"`, `"light"`, `"regular"`, `"bold"`,
    /// `"extra-bold"`. Returns the outcome JSON, empty when it was greyed or already pressed.
    pub fn press_text_weight(&mut self, code: &str) -> String {
        style_outcome_json(weight_band(code).and_then(|band| self.session.press_weight(band)))
    }

    /// A press on Italic; the outcome JSON, empty when it was greyed.
    pub fn press_text_italic(&mut self) -> String {
        style_outcome_json(self.session.press_italic())
    }

    /// A press on a family row or a preview tile whose face is `face_index` of the listed file
    /// `id`: the subject texts keep their style where the family has it (`0078` criterion 22).
    pub fn pick_font_family(&mut self, id: &str, face_index: u32) {
        self.session.pick_font_family(id, face_index);
    }

    /// The face a preview tile of that family shows, as JSON `{"id", "faceIndex"}`, or `"null"`.
    #[must_use]
    pub fn family_tile_face(&self, id: &str, face_index: u32) -> String {
        self.session.family_tile_face(id, face_index).map_or_else(
            || "null".to_owned(),
            |(id, index)| serde_json::json!({ "id": id, "faceIndex": index }).to_string(),
        )
    }

    /// The Size field's value: `"set"`, `"max"`, `"min"` (the notices of criterion 12) or
    /// `"invalid"`.
    pub fn set_text_size(&mut self, mm: f64) -> String {
        match self.session.set_text_size(mm) {
            TextSizeOutcome::Set => "set",
            TextSizeOutcome::ClampedToMax => "max",
            TextSizeOutcome::ClampedToMin => "min",
            TextSizeOutcome::Invalid => "invalid",
        }
        .to_owned()
    }

    /// The Size field's live value while an arrow key is held; NaN ends it.
    pub fn preview_text_size(&mut self, mm: f64) {
        self.session.preview_text_size(mm.is_finite().then_some(mm));
    }

    /// A pick in the Fonts tab: the face `face_index` of the listed file `id`.
    pub fn pick_font(&mut self, id: &str, face_index: u32) {
        self.session.pick_font_face(id, face_index);
    }

    /// The faces the host listed for `block` (`"curvyo"`, `"included"`, `"system"`), as JSON:
    /// `{"faces": [{"id", "family", "style", "index", "kind"?}], "skipped": ["name"]}`; `kind` is
    /// `"single_line"` for a single-line face, `"stitch"` for an Ink/Stitch font, else absent.
    pub fn set_font_list(&mut self, block_code: &str, json: &str) {
        let Some(block) = block(block_code) else {
            return;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
        let faces = value["faces"]
            .as_array()
            .map(|faces| {
                faces
                    .iter()
                    .map(|face| {
                        (
                            text(&face["id"]),
                            text(&face["family"]),
                            text(&face["style"]),
                            face["index"]
                                .as_u64()
                                .and_then(|i| u32::try_from(i).ok())
                                .unwrap_or(0),
                            match face["kind"].as_str() {
                                Some("single_line") => curvyo_document_core::FontKind::SingleLine,
                                Some("stitch") => curvyo_document_core::FontKind::Stitch,
                                _ => curvyo_document_core::FontKind::Outline,
                            },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let skipped = value["skipped"]
            .as_array()
            .map(|names| names.iter().map(text).collect())
            .unwrap_or_default();
        self.session.set_font_list_with_kinds(block, faces, skipped);
    }

    /// The installed catalogue fonts' stitch zips (`specs/0160-embroidery` EM67), as JSON
    /// `[{"ttf_hash", "family", "style", "stitch_id"}]`: an embroidery operation sews a text in
    /// that `.ttf` from the zip's listed Ink/Stitch face.
    pub fn set_catalogue_stitch(&mut self, json: &str) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
        let pairs = value
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|row| {
                        (
                            text(&row["ttf_hash"]),
                            text(&row["family"]),
                            text(&row["style"]),
                            text(&row["stitch_id"]),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.session.set_catalogue_stitch(pairs);
    }

    /// The host ids of the font files to read and hand in with [`WasmSession::add_font_file`].
    #[must_use]
    pub fn wanted_font_files(&self) -> Vec<String> {
        self.session.wanted_font_files()
    }

    /// The bytes of the listed file `id`, once per file per session (criterion 33). Returns
    /// whether a face of it could be read.
    pub fn add_font_file(&mut self, id: &str, bytes: &[u8]) -> bool {
        self.session.add_font_file(id, bytes)
    }

    /// Embeds the fonts the texts use and lists them as the Document Fonts block
    /// (`specs/0107-document-fonts`); the Fonts tab calls it when it is shown.
    pub fn sync_document_fonts(&mut self) {
        self.session.sync_document_fonts();
    }

    /// The font file of the embedded face listed as `id`, for Install (criterion 14).
    #[must_use]
    pub fn document_font_file(&self, id: &str) -> Option<Vec<u8>> {
        self.session.document_font_file(id)
    }

    /// What the Fonts tab lists and marks, as JSON (see `Session::fonts_tab_json`).
    #[must_use]
    pub fn fonts_tab_json(&self) -> String {
        self.session.fonts_tab_json()
    }

    /// Object to path of the selection (criterion 22), with its refusal (criterion 29).
    pub fn object_to_path(&mut self) -> ObjectToPathView {
        if self.session.refuse_images() {
            return ObjectToPathView {
                kind: "images".to_owned(),
                ..ObjectToPathView::default()
            };
        }
        let view = |kind: &str, count: usize, face: String| ObjectToPathView {
            kind: kind.to_owned(),
            count: u32::try_from(count).unwrap_or(u32::MAX),
            face,
        };
        match self.session.object_to_path() {
            ObjectToPathOutcome::Ignored => {
                // A QR series that cannot convert says why, under the button (`0170`).
                let refusal = self.session.take_generated_refusal();
                if refusal.is_empty() {
                    view("ignored", 0, String::new())
                } else {
                    view("series_refused", 0, refusal)
                }
            }
            ObjectToPathOutcome::Converted => view("converted", 0, String::new()),
            ObjectToPathOutcome::Refused(refusal) => {
                let face = match refusal.missing_faces.as_slice() {
                    [one] => one.clone(),
                    _ => String::new(),
                };
                view(refusal_kind(&refusal), refusal.offenders.len(), face)
            }
        }
    }

    /// The face named in a path command's refusal of texts, "Source Serif 4 Bold", or empty
    /// for several: the selection is still the refused one.
    #[must_use]
    pub fn text_refusal_face(&self) -> String {
        self.session.text_refusal_face()
    }

    /// The canvas points of the "Font missing" tags, flat `[x, y, x, y, ...]` in CSS px.
    #[must_use]
    pub fn missing_font_marks(&self) -> Vec<f64> {
        self.session
            .missing_font_marks()
            .into_iter()
            .flat_map(|(x, y)| [x, y])
            .collect()
    }
}
