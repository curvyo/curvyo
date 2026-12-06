//! The Node bar's X and Y fields over `wasm-bindgen` (`specs/0172-node-edit-overhaul` criteria 81,
//! 82); strings and scalars only, every method a pass-through to `Session`.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// What the X and Y fields show.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct NodePositionView {
    /// At least one node is selected.
    pub enabled: bool,
    /// The X text in the display unit.
    #[wasm_bindgen(getter_with_clone)]
    pub x: String,
    /// The Y text in the display unit.
    #[wasm_bindgen(getter_with_clone)]
    pub y: String,
    /// How many selected nodes the fields stand for.
    pub count: u32,
}

#[wasm_bindgen]
impl WasmSession {
    /// The X and Y fields' state.
    pub fn node_position_state(&self) -> NodePositionView {
        let state = self.session.node_position_state();
        NodePositionView {
            enabled: state.enabled,
            x: state.x,
            y: state.y,
            count: u32::try_from(state.count).unwrap_or(u32::MAX),
        }
    }

    /// Types `text` into `axis` (`"x"` or `"y"`): `"committed"`, `"unchanged"`, `"invalid:number"`,
    /// `"invalid:far"` or `"refused"`.
    pub fn node_position_set(&mut self, axis: &str, text: &str) -> String {
        self.session.node_position_set(axis, text)
    }

    /// Delete, keep shape (the bar's button); whether the document changed.
    pub fn node_delete_keep_shape(&mut self) -> bool {
        self.session.node_delete_keep_shape()
    }

    /// The notice of the last Delete, keep shape, once (see `Session::take_node_delete_notice`).
    pub fn take_node_delete_notice(&mut self) -> String {
        self.session.take_node_delete_notice()
    }

    /// Whether the Clean up button is shown (see `Session::clean_up_available`).
    #[must_use]
    pub fn clean_up_available(&self) -> bool {
        self.session.clean_up_available()
    }

    /// Clean up: `"changed"`, `"nothing"` or `"refused"`, then `;locked:<n>;hidden:<n>` for the
    /// skipped objects.
    pub fn clean_up(&mut self) -> String {
        let outcome = self.session.clean_up();
        let word = if outcome.changed {
            "changed"
        } else if outcome.nothing {
            "nothing"
        } else {
            "refused"
        };
        format!("{word};locked:{};hidden:{}", outcome.locked, outcome.hidden)
    }

    /// The Divide into value, 2 to 20.
    #[must_use]
    pub fn node_divide_parts(&self) -> usize {
        self.session.node_divide_parts()
    }

    /// Types `text` into Divide into: `"ok"`, `"invalid:number"` or `"invalid:range"`.
    pub fn node_divide_set(&mut self, text: &str) -> String {
        self.session.node_divide_set(text)
    }

    /// Insert nodes: how many nodes were added (0: nothing happened).
    pub fn node_insert_nodes(&mut self) -> usize {
        self.session.node_insert_nodes()
    }
}
