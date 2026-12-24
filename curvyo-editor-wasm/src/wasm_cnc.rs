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

/// The guide's string table (`specs/3q0n` S7-C11): every row's label and chip, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn cnc_tool_change_strings_json() -> String {
    crate::session::tool_change_strings_json()
}

/// The failure's two lines (what happened, what to do) for a `Failure` as the connector's
/// status carries it (`{"code": "probe_no_contact", "text": ...}`), as JSON; `[]` when it
/// does not read.
#[wasm_bindgen]
#[must_use]
pub fn cnc_tool_change_failure_json(failure_json: &str) -> String {
    crate::session::tool_change_failure_json(failure_json)
}

/// The Play bar's tool line for a guide view: `view_json` is the connector's `GuideView`.
#[wasm_bindgen]
#[must_use]
pub fn cnc_tool_change_play_line(view_json: &str, of: u32, from_tool: Option<u32>) -> String {
    crate::session::tool_change_play_line(view_json, of, from_tool)
}

/// The work offset as the session takes it: X and Y, and Z when there is one.
fn offset_vec(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> Option<Vec<f64>> {
    let mut out = vec![x?, y?];
    out.extend(z);
    Some(out)
}

#[wasm_bindgen]
impl WasmSession {
    /// The rows of every change of the active CNC page's job, each Waiting, for the guide
    /// before a connector runs it and for the Play bar (`specs/3q0n` S7-C18); `[]` without a
    /// description.
    #[must_use]
    pub fn cnc_change_views_json(&self) -> String {
        self.session.cnc_change_views_json()
    }

    /// The Tool change view of the change `change` (0-based) of the active CNC page as JSON
    /// (`specs/3q0n` slice 9, `ux-notes.md` 13); `null` without a usable changer or change.
    /// `offset_x` and `offset_y` are the controller's work offset, when it reported one.
    #[must_use]
    pub fn cnc_tool_change_view_json(
        &self,
        change: u32,
        offset_x: Option<f64>,
        offset_y: Option<f64>,
        offset_z: Option<f64>,
    ) -> String {
        self.session
            .cnc_tool_change_view_json(change, offset_vec(offset_x, offset_y, offset_z))
    }

    /// The change (0-based) the Play bar stands at, when the page has a changer; the Tool change
    /// view plays it (`specs/3q0n` S9-C17).
    #[must_use]
    pub fn cnc_play_change(&self) -> Option<u32> {
        self.session.cnc_play_change()
    }

    /// "Raise safe Z" of the Tool change view for change `change` (S9-C4): whether the safe Z of
    /// that change in the files written from now on was raised.
    pub fn cnc_raise_safe_z(
        &mut self,
        change: u32,
        offset_x: Option<f64>,
        offset_y: Option<f64>,
        offset_z: Option<f64>,
    ) -> bool {
        self.session
            .cnc_raise_safe_z(change, offset_vec(offset_x, offset_y, offset_z))
    }

    /// Raise over fixtures of the active CNC page (`specs/3q0n` S15-C7): its value, `undefined`
    /// while the page has no fixture.
    #[must_use]
    pub fn cnc_raise_over_fixtures(&self) -> Option<bool> {
        self.session.cnc_raise_over_fixtures()
    }

    /// Sets Raise over fixtures; whether it changed.
    pub fn set_cnc_raise_over_fixtures(&mut self, on: bool) -> bool {
        self.session.set_cnc_raise_over_fixtures(on)
    }

    /// The controller's work offset, when it reported one (`specs/3q0n` S15-C10); none clears it.
    pub fn set_cnc_work_offset(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) {
        self.session.set_cnc_work_offset(offset_vec(x, y, z));
    }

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

    /// The CNC page's Material pick: `name` of the CNC material `id` (empty for a tool row's
    /// name or Default), one step "Use material"; whether it changed.
    pub fn use_cnc_material(&mut self, name: &str, id: &str) -> bool {
        self.session.use_cnc_material(name, id)
    }

    /// The CNC page's Safe range in whole percent, one step "Safe range"; whether it changed.
    pub fn set_cnc_safe_range(&mut self, percent: u32) -> bool {
        self.session.set_cnc_safe_range(percent)
    }

    /// "New material" of the Materials group; the new id, empty when nothing changed.
    pub fn add_cnc_material(&mut self, random: &[u8]) -> String {
        self.session
            .add_cnc_material(sixteen(random))
            .unwrap_or_default()
    }

    /// F2 on own material `id`; the message, empty when it read.
    pub fn rename_cnc_material(&mut self, id: &str, name: &str) -> String {
        message(self.session.rename_cnc_material(id, name))
    }

    /// A field of own material `id` (`cutting_min`, `cutting_max`, `fz_min`, `fz_max`, `note`, or
    /// a whole range as `cutting` or `fz` with "min:max"); the range text, empty when it read.
    pub fn edit_cnc_material(&mut self, id: &str, field: &str, text: &str) -> String {
        message(self.session.edit_cnc_material(id, field, text))
    }

    /// Duplicate (Ctrl+D) of a listed material; the new id, empty when nothing changed.
    pub fn duplicate_cnc_material(&mut self, id: &str, random: &[u8]) -> String {
        self.session
            .duplicate_cnc_material(id, sixteen(random))
            .unwrap_or_default()
    }

    /// The armed trash of own material `id`; whether it was deleted.
    pub fn remove_cnc_material(&mut self, id: &str) -> bool {
        self.session.remove_cnc_material(id)
    }

    /// Save to library of the page's copy `id`; whether it was added.
    pub fn save_cnc_material_to_library(&mut self, id: &str) -> bool {
        self.session.save_cnc_material_to_library(id)
    }

    /// The Select bar's Stock toggle (`specs/5mrn-cnc-stock-on-canvas` criterion 1): `hidden`,
    /// `off` or `pressed`; the context-menu item follows it.
    #[must_use]
    pub fn stock_toggle_state(&self) -> String {
        self.session.stock_toggle_code().to_owned()
    }

    /// The Stock toggle's press: Convert to stock or Release stock, one step (criteria 2, 8).
    pub fn toggle_stock(&mut self) -> bool {
        self.session.toggle_stock()
    }

    /// The Style tab's Stock block as JSON, `null` unless the stock alone is selected
    /// (criterion 5).
    #[must_use]
    pub fn stock_style_json(&self) -> String {
        self.session.stock_style_json()
    }

    /// Thickness of the selected stock, one step "Edit thickness": the field message, empty
    /// when taken.
    pub fn edit_stock_thickness(&mut self, text: &str) -> String {
        self.session
            .edit_stock_thickness(text)
            .err()
            .unwrap_or_default()
    }

    /// Into the bed of the selected stock, one step "Edit into the bed": the field message,
    /// empty when taken.
    pub fn edit_stock_into_bed(&mut self, text: &str) -> String {
        self.session
            .edit_stock_into_bed(text)
            .err()
            .unwrap_or_default()
    }

    /// The objects that are a CNC page's stock, as `{peer, counter}` ids: their Layers rows read
    /// "<name> · Stock" (criterion 2).
    #[must_use]
    pub fn stock_nodes_json(&self) -> String {
        let nodes: Vec<curvyo_document_core::NodeId> = self.session.stock_object_ids();
        serde_json::to_string(&nodes).unwrap_or_else(|_| "[]".to_owned())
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

    /// The 1-based line of the `M6` a `LinuxCNC` wait stands at, for the line `shown` the
    /// controller reported (`specs/bkdk` UX 1.4); `undefined` without the job text or an `M6`.
    #[must_use]
    pub fn cnc_wait_line(&self, shown: usize) -> Option<u32> {
        self.session.cnc_wait_line(shown)
    }
}
