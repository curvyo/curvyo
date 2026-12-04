//! Thin host bridge of CNC pages (`specs/0161-cnc-output` slice 1, ADR 0098): the Add page machine
//! list and the tool commands of the Tools tab.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// The first 16 bytes of `random`, zero-padded: the caller passes `crypto.getRandomValues`.
fn sixteen(random: &[u8]) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    for (slot, byte) in bytes.iter_mut().zip(random) {
        *slot = *byte;
    }
    bytes
}

/// `Ok(_)` as empty text, an error as its message.
fn message(result: Result<bool, String>) -> String {
    result.err().unwrap_or_default()
}

#[wasm_bindgen]
impl WasmSession {
    /// The machine list of Add page with CNC.
    pub fn cnc_profiles_json(&self) -> String {
        self.session.cnc_profiles_json()
    }

    /// A button of the Tools tab's add bar (`flat`, `drill`); the new tool's id, empty when
    /// nothing changed.
    pub fn add_cnc_tool(&mut self, kind: &str, random: &[u8]) -> String {
        self.session
            .add_cnc_tool(kind, sixteen(random))
            .unwrap_or_default()
    }

    /// A tool field; the message, empty when it read.
    pub fn edit_cnc_tool(&mut self, id: &str, field: &str, text: &str) -> String {
        message(self.session.edit_cnc_tool(id, field, text))
    }

    /// Deletes tool `id`; whether it was deleted.
    pub fn remove_cnc_tool(&mut self, id: &str) -> bool {
        self.session.remove_cnc_tool(id)
    }

    /// The host's list of `tools/` as `[{name, text}]` (`specs/0161` criterion 67).
    pub fn load_cnc_tools(&mut self, json: &str) {
        self.session.load_cnc_tools_json(json);
    }

    /// The host writes of the tool library since the last call, as a JSON array.
    pub fn take_cnc_tool_writes(&mut self) -> String {
        self.session.take_cnc_tool_writes_json()
    }

    /// F2 or a double-click on own tool `id`; the message, empty when it read.
    pub fn rename_cnc_tool(&mut self, id: &str, name: &str) -> String {
        message(self.session.rename_cnc_tool(id, name))
    }

    /// Duplicate (Ctrl+D) of a listed tool; the new own tool's id, empty when nothing changed.
    pub fn duplicate_cnc_tool(&mut self, id: &str, random: &[u8]) -> String {
        self.session
            .duplicate_cnc_tool(id, sixteen(random))
            .unwrap_or_default()
    }

    /// Save to library of the page's copy `id`; the library id, empty when nothing changed.
    pub fn save_cnc_tool_to_library(&mut self, id: &str, random: &[u8]) -> String {
        self.session
            .save_cnc_tool_to_library(id, sixteen(random))
            .unwrap_or_default()
    }

    /// "+ Material" of own tool `id`; the new row's index, -1 when none was added.
    pub fn add_cnc_tool_feed(&mut self, id: &str) -> i32 {
        self.session
            .add_cnc_tool_feed(id)
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1)
    }

    /// A field of material row `index` of own tool `id`; the message, empty when it read.
    pub fn edit_cnc_tool_feed(
        &mut self,
        id: &str,
        index: usize,
        field: &str,
        text: &str,
    ) -> String {
        message(self.session.edit_cnc_tool_feed(id, index, field, text))
    }

    /// A material row's armed trash; whether it was deleted.
    pub fn remove_cnc_tool_feed(&mut self, id: &str, index: usize) -> bool {
        self.session.remove_cnc_tool_feed(id, index)
    }

    /// The CNC page's Material ("Default" or a Feeds row's name); whether it changed.
    pub fn set_cnc_material(&mut self, name: &str) -> bool {
        self.session.set_cnc_material(name)
    }

    /// The Stock switch of the active CNC page (`specs/0161-cnc-output` criterion 124), one
    /// step "Stock". Whether it changed.
    pub fn set_cnc_stock(&mut self, on: bool) -> bool {
        self.session.set_cnc_stock(on)
    }

    /// A stock field of the active CNC page (criterion 124), one step "Edit stock": the field
    /// message, empty when taken.
    pub fn edit_cnc_stock(&mut self, field: &str, text: &str) -> String {
        self.session
            .edit_cnc_stock(field, text)
            .err()
            .unwrap_or_default()
    }

    /// Group by tool on the CNC page (`specs/0161` criterion 73); whether it changed.
    pub fn set_cnc_group_by_tool(&mut self, on: bool) -> bool {
        self.session.set_cnc_group_by_tool(on)
    }

    /// Moves tool `id` to place `to` of the CNC page's Tool order (criterion 74); whether it
    /// changed.
    pub fn move_cnc_tool(&mut self, id: &str, to: usize) -> bool {
        self.session.move_cnc_tool(id, to)
    }

    /// The Paused line of the CNC job this app sent, held after `answered` lines
    /// (`specs/0161` criterion 79): "Paused at line 412: Tool change: T2 Drill 3 mm".
    #[must_use]
    pub fn cnc_paused_line(&self, answered: usize) -> Option<String> {
        self.session.cnc_paused_line(answered)
    }
}
