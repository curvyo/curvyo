//! Thin host bridge of plotter pages (`specs/0159-cutting-plotter` slices 1 and 5, ADR 0098): the
//! Add page machine list, the plotter Materials tab, the material pick and the test cut.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;
use crate::wasm_operations::{node, nodes};

/// The first 16 bytes of `random`, zero-padded: the caller passes `crypto.getRandomValues`.
fn sixteen(random: &[u8]) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    for (slot, byte) in bytes.iter_mut().zip(random) {
        *slot = *byte;
    }
    bytes
}

/// An id, or `invalid:<message>`.
fn id_or_message(result: Result<String, String>) -> String {
    result.unwrap_or_else(|message| format!("invalid:{message}"))
}

/// `Ok(_)` as empty text, an error as its message.
fn message<T>(result: Result<T, String>) -> String {
    result.err().unwrap_or_default()
}

#[wasm_bindgen]
impl WasmSession {
    /// The machine list of Add page with Plotter.
    pub fn plotter_profiles_json(&self) -> String {
        self.session.plotter_profiles_json()
    }

    /// Pick work area `index` of the active plotter or embroidery page's machine (lead decision
    /// 2026-11-28); whether it changed.
    pub fn pick_work_area(&mut self, index: usize) -> bool {
        self.session.pick_work_area(index)
    }

    /// The plotter Materials tab's rows for the active page's machine.
    pub fn cutter_materials_view_json(&self) -> String {
        self.session.cutter_materials_view_json()
    }

    /// New material: the new id, or `invalid:<message>`.
    pub fn add_cutter_material(&mut self, name: &str, thickness: &str, random: &[u8]) -> String {
        id_or_message(
            self.session
                .add_cutter_material(name, thickness, sixteen(random)),
        )
    }

    /// Rename: empty, or the name message.
    pub fn rename_cutter_material(&mut self, id: &str, name: &str) -> String {
        message(self.session.rename_cutter_material(id, name))
    }

    /// A value (`thickness_mm`, `design_space_setting`, `<tool>.<field>`): empty, or the message.
    pub fn edit_cutter_material(&mut self, id: &str, key: &str, text: &str) -> String {
        message(self.session.edit_cutter_material(id, key, text))
    }

    /// "+ Set" of `tool`; whether it was added.
    pub fn add_cutter_set(&mut self, id: &str, tool: &str) -> bool {
        self.session.add_cutter_set(id, tool)
    }

    /// The set's armed trash; whether it went.
    pub fn delete_cutter_set(&mut self, id: &str, tool: &str) -> bool {
        self.session.delete_cutter_set(id, tool)
    }

    /// Delete (the second press of the armed trash).
    pub fn delete_cutter_material(&mut self, id: &str) -> bool {
        self.session.delete_cutter_material(id)
    }

    /// Up, Down, drag: moves the material to `index` of the tab's rows.
    pub fn move_cutter_material(&mut self, id: &str, index: u32) -> bool {
        self.session.move_cutter_material(id, index as usize)
    }

    /// The material pick of the operations `ids` (a JSON array of ids); `""` for own numbers.
    pub fn use_cutter_material(&mut self, ids: &str, id: &str) -> bool {
        self.session.use_cutter_material(&nodes(ids), id)
    }

    /// Whether the Test grid slot holds the Test cut tool (an HPGL plotter page).
    pub fn test_cut_tool_available(&self) -> bool {
        self.session.test_cut_tool_available()
    }

    /// The Test cut bar of the selected test cut, `null` when none is selected.
    pub fn test_cut_view_json(&self) -> String {
        self.session.test_cut_view_json()
    }

    /// A field of the Test cut bar: empty, or the field message.
    pub fn edit_test_cut(&mut self, op: &str, field: &str, text: &str) -> String {
        node(op).map_or_else(String::new, |op| {
            message(self.session.edit_test_cut(op, field, text))
        })
    }

    /// A press on a cell of the pick control (`best`, `second`).
    pub fn mark_test_cut(&mut self, op: &str, mark: &str, cell: u8) -> bool {
        node(op).is_some_and(|op| self.session.mark_test_cut(op, mark, cell))
    }

    /// Save as material: `into` empty makes a new material; the id, or `invalid:<message>`.
    pub fn save_test_cut_as_material(
        &mut self,
        op: &str,
        name: &str,
        thickness: &str,
        into: &str,
        random: &[u8],
    ) -> String {
        node(op).map_or_else(String::new, |op| {
            id_or_message(self.session.save_test_cut_as_material(
                op,
                name,
                thickness,
                into,
                sixteen(random),
            ))
        })
    }
}
