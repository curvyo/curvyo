//! Thin host bridge of the Machines tab and the shared output-page commands (ADR 0098 decisions 3
//! to 5): the tab's view, a machine's field, duplicate, rename and delete, the offer to update
//! the pages, a laser machine's connection and size offer, the Machine group's pick, reset and
//! save, and a family row's field.

use curvyo_connector_core::MachineKind;
use wasm_bindgen::prelude::*;

use crate::session::machines::add_mine::Listed;
use crate::wasm_api::WasmSession;
use crate::wasm_operations::node;

/// The first 16 bytes of `random`, zero-padded: the caller passes `crypto.getRandomValues`.
fn sixteen(random: &[u8]) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    for (slot, byte) in bytes.iter_mut().zip(random) {
        *slot = *byte;
    }
    bytes
}

/// A JSON array of machine ids; a text that is none names no machine.
fn machine_ids(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

#[allow(clippy::cast_possible_truncation)] // a Unix time in milliseconds
fn millis(now_ms: f64) -> i64 {
    now_ms as i64
}

#[wasm_bindgen]
impl WasmSession {
    /// The Machines tab as JSON, `null` off an output page.
    pub fn machines_view_json(&self) -> String {
        self.session.machines_view_json()
    }

    /// Sets a machine's field from typed text: `{"notice"}` or `{"error"}` as JSON, `{}` when
    /// nothing changed.
    pub fn set_machine_value(&mut self, id: &str, field: &str, text: &str, now_ms: f64) -> String {
        match self
            .session
            .set_machine_value(id, field, text, millis(now_ms))
        {
            Ok(Some(notice)) => serde_json::json!({ "notice": notice }).to_string(),
            Ok(None) => "{}".to_owned(),
            Err(error) => serde_json::json!({ "error": error }).to_string(),
        }
    }

    /// The connector's answer for machine `id`, a `MachineConfig` message as JSON or the word
    /// `unsupported`, taken as this connection's current word (`specs/bkdk-canonical-machine-interface`
    /// S1b-C13, S1b-C19). `owner` is this app's role at the connector. Whether the copy changed.
    pub fn machine_config_take(
        &mut self,
        id: &str,
        answer: &str,
        owner: bool,
        connector: &str,
        now_ms: f64,
    ) -> bool {
        self.session
            .connector_config_take(id, answer, owner, connector, millis(now_ms))
    }

    /// The connection of machine `id` ended: its Setup row is absent and its copy edits as today.
    pub fn machine_config_lost(&mut self, id: &str, now_ms: f64) {
        self.session.connector_config_lost(id, millis(now_ms));
    }

    /// The config link of machine `id` for the Connection group and the rows as JSON, `null` while
    /// the connector is out of reach.
    pub fn machine_config_view_json(&self, id: &str) -> String {
        self.session.machine_config_view_json(id)
    }

    /// The last write of machine `id` as JSON `{key, state, text?}`, `null` for none; it outlives
    /// the link.
    pub fn machine_config_write_json(&self, id: &str) -> String {
        self.session.machine_config_write_json(id)
    }

    /// Move of machine `id`: `{"plan": {"config", "base"}}` to send, or `{"error"}`.
    pub fn machine_config_move(&mut self, id: &str) -> String {
        match self.session.machine_config_move(id) {
            Ok(plan) => format!("{{\"plan\":{plan}}}"),
            Err(error) => serde_json::json!({ "error": error }).to_string(),
        }
    }

    /// Keep the connector's setup for machine `id`: the copy takes it. Whether it changed.
    pub fn machine_config_keep(&mut self, id: &str, now_ms: f64) -> bool {
        self.session.machine_config_keep(id, millis(now_ms))
    }

    /// The config versions machine `id`'s connector reads (`formats.config` of the machine in `Machines` as a JSON
    /// array; empty for format 1 only).
    pub fn machine_config_formats(&mut self, id: &str, answer: &str) {
        self.session.machine_config_formats(id, answer);
    }

    /// The Outputs group of machine `id` as JSON (`null` while it is not shown); `addons` is the
    /// connection's `Addons` answer and `job_state` the machine's state word.
    pub fn machine_outputs_json(
        &self,
        id: &str,
        addons: &str,
        job_state: &str,
        pins: &str,
    ) -> String {
        self.session
            .machine_outputs_json(id, addons, job_state, pins)
    }

    /// An edit of the outputs of machine `id` (`{"op":"add"|"edit"|"delete", ...}`); the write
    /// waits in `machine_config_outgoing_json`. The empty string when made, else the words.
    pub fn machine_outputs_edit(&mut self, id: &str, command: &str) -> String {
        self.session
            .machine_outputs_edit(id, command)
            .err()
            .unwrap_or_default()
    }

    /// The edit of a row that waits to go to the connector, once, as JSON; empty when none waits.
    pub fn machine_config_outgoing_json(&mut self) -> String {
        self.session.machine_config_outgoing_json()
    }

    /// The connector's answer to a write of machine `id` (the host's `ConfigAnswer` as JSON): it
    /// ends the write; the copy follows from the watcher's push.
    pub fn machine_config_answer(&mut self, id: &str, answer: &str, now_ms: f64) {
        self.session
            .machine_config_answer(id, answer, millis(now_ms));
    }

    /// The connector's answer for machine `id`'s tool table, a `ToolTable` message as JSON or the
    /// word `unsupported` (`specs/cac8` slice 4, criteria 21 and 24). `owner` is this app's role at
    /// the connector. Whether the record's copy changed.
    pub fn machine_tool_table_take(
        &mut self,
        id: &str,
        answer: &str,
        owner: bool,
        connector: &str,
        now_ms: f64,
    ) -> bool {
        self.session
            .connector_tool_table_take(id, answer, owner, connector, millis(now_ms))
    }

    /// The connection of machine `id` ended: its table shows the copy, read-only.
    pub fn machine_tool_table_lost(&mut self, id: &str, now_ms: f64) {
        self.session.connector_tool_table_lost(id, millis(now_ms));
    }

    /// The Tools tab of machine `id` as JSON, `null` where the tab is absent.
    pub fn machine_tool_table_view_json(&self, id: &str) -> String {
        self.session.machine_tool_table_view_json(id)
    }

    /// An edit of the tool table of machine `id` (`{"op":"set"|"add"|"delete", ...}`); the write
    /// waits in `machine_tool_table_outgoing_json`. The empty string when made, else the words.
    pub fn machine_tool_table_edit(&mut self, id: &str, command: &str) -> String {
        self.session
            .machine_tool_table_edit(id, command)
            .err()
            .unwrap_or_default()
    }

    /// The pocket pick of tool `number` in machine `id`: one config write waits in
    /// `machine_config_outgoing_json`. The empty string when made, else the words.
    pub fn machine_tool_pocket_pick(&mut self, id: &str, number: u32, pocket: u32) -> String {
        self.session
            .machine_tool_pocket_pick(id, number, pocket as usize)
            .err()
            .unwrap_or_default()
    }

    /// The Tools tab of machine `id` closed: its last failure line is forgotten.
    pub fn machine_tool_failure_forget(&mut self, id: &str) {
        self.session.machine_tool_failure_forget(id);
    }

    /// The tool table write that waits to go to the connector, once, as JSON; empty when none waits.
    pub fn machine_tool_table_outgoing_json(&mut self) -> String {
        self.session.machine_tool_table_outgoing_json()
    }

    /// The connector's answer to a tool table write of machine `id`: it ends the write; the table
    /// follows from the watcher's push.
    pub fn machine_tool_table_answer(&mut self, id: &str, answer: &str, now_ms: f64) {
        self.session
            .machine_tool_table_answer(id, answer, millis(now_ms));
    }

    /// Duplicates machine `id` ("+ Machine" duplicates the built-in): the new id, empty when
    /// refused.
    pub fn duplicate_machine(&mut self, id: &str, random: &[u8], now_ms: f64) -> String {
        self.session
            .duplicate_machine(id, sixteen(random), millis(now_ms))
            .unwrap_or_default()
    }

    /// Add head to the maker's laser machine `id` (`specs/qg91-machine-heads`): one step, whether
    /// a head was added.
    pub fn add_machine_head(&mut self, id: &str, random: &[u8], now_ms: f64) -> bool {
        self.session
            .add_machine_head(id, sixteen(random), millis(now_ms))
    }

    /// The Head pick of the active laser page: one step "Change head", whether it changed.
    pub fn pick_machine_head(&mut self, head_id: &str) -> bool {
        self.session.pick_machine_head(head_id)
    }

    /// Add machine with the predefined machine `predefined` (a row of `predefined_machines_json`):
    /// its copy as an own machine, one step; the new id, empty when refused.
    pub fn add_machine(&mut self, predefined: &str, random: &[u8], now_ms: f64) -> String {
        self.session
            .add_machine(predefined, sixteen(random), millis(now_ms))
            .unwrap_or_default()
    }

    /// The predefined machines of Add machine, grouped by kind, as JSON.
    pub fn predefined_machines_json(&self) -> String {
        self.session.predefined_machines_json()
    }

    /// The rows of the machine database pick for `family` (`laser` or `cnc`) and the release the
    /// copy in the app names, as JSON (`specs/cac8` criterion 17).
    pub fn database_listing_json(&self, family: &str) -> String {
        self.session.database_listing_json(family)
    }

    /// The families the machine database has machines for, as JSON `[{family, word, process}]`.
    pub fn database_families_json(&self) -> String {
        self.session.database_families_json()
    }

    /// The second line of the choice `variants` (variant ids, comma separated, one per axis) of
    /// the entry `entry`, or why it cannot be picked: `{"line2"}` or `{"error"}` (criterion 32).
    pub fn database_choice_json(&self, family: &str, entry: &str, variants: &str) -> String {
        self.session.database_choice_json(family, entry, variants)
    }

    /// Pick in the Machines tab: the entry `entry` (and `variants`) as the maker's own machine in
    /// one step "Add machine", no page changes, nothing sent to any machine; the new id, empty when
    /// refused (criterion 18).
    pub fn add_machine_from_database(
        &mut self,
        family: &str,
        entry: &str,
        variants: &str,
        random: &[u8],
        now_ms: f64,
    ) -> String {
        self.session
            .add_machine_from_database(family, entry, variants, sixteen(random), millis(now_ms))
            .unwrap_or_default()
    }

    /// Pick in the Add page group: the machine and a page with its work area in one step; the new
    /// page's id, empty when refused (criterion 18).
    pub fn add_page_with_database_machine(
        &mut self,
        process: &str,
        entry: &str,
        variants: &str,
        random: &[u8],
        now_ms: f64,
    ) -> String {
        self.session
            .add_page_with_database_machine(
                process,
                entry,
                variants,
                sixteen(random),
                millis(now_ms),
            )
            .unwrap_or_default()
    }

    /// Reads the text of `machines-hidden.json`: the deleted built-in machines (ADR 0101).
    pub fn load_hidden_machines(&mut self, text: &str) {
        self.session.load_hidden_machines(text);
    }

    /// The Connection group of laser machine `id`: a library write without a step; the notice,
    /// empty for none.
    pub fn set_machine_connection_of(
        &mut self,
        id: &str,
        address: &str,
        port: &str,
        baud: f64,
        now_ms: f64,
    ) -> String {
        self.session
            .set_machine_connection_of(id, address, port, baud, millis(now_ms))
            .unwrap_or_default()
    }

    /// The connector of the profile `id` listed `machines` (a JSON array of ids): its only one is
    /// written into every profile on it when none holds one yet (`specs/0177` criterion 41).
    /// Whether a record was written.
    pub fn take_only_machine(&mut self, id: &str, machines: &str, now_ms: f64) -> bool {
        self.session
            .take_only_machine(id, &machine_ids(machines), millis(now_ms))
    }

    /// The maker's pick of the machine `machine` on the connector of the profile `id`; empty for
    /// none (`specs/0177` MM13). Whether the record changed.
    pub fn set_connector_machine(&mut self, id: &str, machine: &str, now_ms: f64) -> bool {
        self.session
            .set_connector_machine(id, machine, millis(now_ms))
    }

    /// "Add to my machines" for the machine `id` that a connector at `address` (empty for one
    /// reached by its room) lists as `name`, `kind` and `spindle`: one step (`specs/0177` MM18).
    /// The new profile's id, empty when refused.
    #[allow(clippy::too_many_arguments)] // the entry of the list, then what every Add takes
    pub fn add_connector_machine(
        &mut self,
        id: &str,
        name: &str,
        kind: &str,
        spindle: bool,
        address: &str,
        random: &[u8],
        now_ms: f64,
    ) -> String {
        let listed = Listed {
            id,
            name,
            kind: MachineKind::of(kind, spindle),
        };
        self.session
            .add_connector_machine(&listed, address, sixteen(random), millis(now_ms))
            .unwrap_or_default()
    }

    /// The connector on this computer started on `port` with `machines` (a JSON array of ids): the
    /// profiles on it follow (`specs/0177` criterion 59). `old_port` is the one before when this
    /// app changed it, 0 when it is not known. Whether a record was written.
    pub fn follow_local_port(
        &mut self,
        port: u16,
        old_port: u16,
        machines: &str,
        now_ms: f64,
    ) -> bool {
        let old = (old_port != 0).then_some(old_port);
        self.session
            .follow_local_port(port, old, &machine_ids(machines), millis(now_ms))
    }

    /// The profile `id` was paired again with a connector that lists `machines` (a JSON array of
    /// ids); `new_key` when the connector shows another key than before (`specs/0177` MM13).
    pub fn paired_again(&mut self, id: &str, new_key: bool, machines: &str, now_ms: f64) {
        self.session
            .paired_again(id, new_key, &machine_ids(machines), millis(now_ms));
    }

    /// The block "Differs from machine" of the active page (`id` empty) or of machine `id`, from
    /// the controller's settings as the connector reported them (`controller.settings` in `Machines`
    /// as JSON): `{"reported":true,"rows":[{key,name,text,spoken}]}`, or `null` when there is
    /// nothing to show (`specs/cac8`).
    pub fn machine_differences_json(&self, id: &str, settings_json: &str) -> String {
        self.session.machine_differences_json(id, settings_json)
    }

    /// Take from machine on the active page (`id` empty) or machine `id`: one undo step, nothing
    /// is sent to the controller. Whether anything changed.
    pub fn take_from_machine(&mut self, id: &str, settings_json: &str, now_ms: f64) -> bool {
        self.session
            .take_from_machine_of(id, settings_json, millis(now_ms))
    }

    /// Renames machine `id`. Whether it changed.
    pub fn rename_machine(&mut self, id: &str, name: &str, now_ms: f64) -> bool {
        self.session.rename_machine(id, name, millis(now_ms))
    }

    /// Deletes machine `id`, a built-in too; pages keep their copy. Whether it was deleted.
    pub fn delete_machine(&mut self, id: &str) -> bool {
        self.session.delete_machine(id)
    }

    /// Update pages of the offer after an edit: one step. Whether a page changed.
    pub fn follow_machine(&mut self) -> bool {
        self.session.follow_machine()
    }

    /// Keep pages: the offer closes.
    pub fn keep_machine_pages(&mut self) {
        self.session.keep_machine_pages();
    }

    /// Pick profile on the active output page of any family. Whether it changed.
    pub fn pick_output_profile(&mut self, id: &str) -> bool {
        self.session.pick_output_profile(id)
    }

    /// Reset from profile on the active output page. Whether it changed.
    pub fn reset_output_profile(&mut self) -> bool {
        self.session.reset_output_profile()
    }

    /// Save as machine on the active output page: the new id, empty when refused.
    pub fn save_output_profile(&mut self, random: &[u8], now_ms: f64) -> String {
        self.session
            .save_output_profile(sixteen(random), millis(now_ms))
            .unwrap_or_default()
    }

    /// Types `text` into the field `field` of family operation `id`'s unfolded row: the field
    /// message, empty when it took.
    pub fn edit_operation_field(&mut self, id: &str, field: &str, text: &str) -> String {
        node(id)
            .map(|id| self.session.edit_operation_field(id, field, text))
            .and_then(Result::err)
            .unwrap_or_default()
    }
}
