//! The lengths in the Node tool's operation bars as text in the display unit
//! (`specs/0172-node-edit-overhaul` criterion 99); strings and scalars only, every method a
//! pass-through to `curvyo-ui-core`.

use curvyo_document_core::Length;
use curvyo_ui_core::{format_bar_length, parse_bar_length};
use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// A typed bar length: `valid` is false for text that is no number.
#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct BarLengthView {
    pub valid: bool,
    /// The value kept inside the range, millimetres.
    pub mm: f64,
    /// The text was outside the range and was moved onto its end.
    pub limited: bool,
}

#[wasm_bindgen]
impl WasmSession {
    /// `mm` as a bar field shows it in the display unit, without the unit symbol.
    pub fn bar_length_text(&self, mm: f64) -> String {
        format_bar_length(Length::from_mm(mm), self.session.display_unit())
    }

    /// Typed `text` in the display unit as millimetres inside `min_mm` to `max_mm`.
    pub fn bar_length_parse(&self, text: &str, min_mm: f64, max_mm: f64) -> BarLengthView {
        match parse_bar_length(text, self.session.display_unit(), min_mm, max_mm) {
            Some(length) => BarLengthView {
                valid: true,
                mm: length.mm,
                limited: length.limited,
            },
            None => BarLengthView {
                valid: false,
                mm: 0.0,
                limited: false,
            },
        }
    }
}
