//! Thin host bridge of the Machine pane's Settings tab (ADR me2y decision 4): the view, an edit,
//! revert, Load, Save and the write request, and the two answers the app brings back. All rules
//! live in the session and in `curvyo-connector-core`.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[allow(clippy::cast_possible_truncation)] // a Unix time in milliseconds
fn millis(now_ms: f64) -> i64 {
    now_ms as i64
}

#[wasm_bindgen]
impl WasmSession {
    /// The Settings tab of profile `id` as JSON; `link` is `{"cause","state","owner"}`.
    pub fn machine_settings_view_json(&self, id: &str, link: &str) -> String {
        self.session.machine_settings_view_json(id, link)
    }

    /// A typed Program field (header or footer lines) held to the limits of 50 lines and 255
    /// characters: `{"text","cut","max_lines","max_chars"}`.
    #[allow(clippy::unused_self)] // A call on the session like its neighbours; the rule is pure.
    pub fn machine_program_limit_json(&self, text: &str) -> String {
        crate::session::Session::machine_program_limit_json(text)
    }

    /// How many settings of profile `id` differ from the controller.
    pub fn machine_settings_changed(&self, id: &str) -> u32 {
        self.session.machine_settings_changed(id)
    }

    /// The panel waits for `"reading"` or `"writing"`, or for nothing (`""`).
    pub fn machine_settings_busy(&mut self, id: &str, busy: &str) {
        self.session.machine_settings_busy(id, Some(busy));
    }

    /// A read or write ended without an answer: the status line.
    pub fn machine_settings_failed(&mut self, id: &str, message: &str) {
        self.session.machine_settings_failed(id, message);
    }

    /// Takes the app's read answer as JSON `{"settings","table"}`. False when it is not one.
    pub fn machine_settings_take_read(&mut self, id: &str, answer: &str, now_ms: f64) -> bool {
        self.session
            .machine_settings_take_read(id, answer, millis(now_ms))
    }

    /// Takes the app's write answer as JSON `{"results","table"}`. False when it is not one.
    pub fn machine_settings_take_written(&mut self, id: &str, answer: &str, now_ms: f64) -> bool {
        self.session
            .machine_settings_take_written(id, answer, millis(now_ms))
    }

    /// The maker typed `text` into the row of `key`: `{}` or `{"error"}`.
    pub fn machine_settings_edit(&mut self, id: &str, key: &str, text: &str) -> String {
        self.session.machine_settings_edit(id, key, text)
    }

    /// A switch flips, or axis `bit` of a mask toggles. Whether it changed.
    pub fn machine_settings_toggle(&mut self, id: &str, key: &str, bit: u8) -> bool {
        self.session.machine_settings_toggle(id, key, bit)
    }

    /// Reverts the row of `key` to the value read.
    pub fn machine_settings_revert(&mut self, id: &str, key: &str) -> bool {
        self.session.machine_settings_revert(id, key)
    }

    /// Load: the file's text becomes edits; `{"skipped":[..]}` or `{"error"}`.
    pub fn machine_settings_load(&mut self, id: &str, text: &str) -> String {
        self.session.machine_settings_load(id, text)
    }

    /// Save: the `$n=v` lines of the values shown, empty with nothing to save.
    pub fn machine_settings_save_text(&self, id: &str) -> String {
        self.session.machine_settings_save_text(id)
    }

    /// The `WriteSettings` rows as `{"rows":[..]}`, `{}` when nothing differs.
    pub fn machine_settings_write_request(&self, id: &str) -> String {
        self.session.machine_settings_write_request(id)
    }

    /// Write on a file source opens the diff in place of the table; false when it does not (GRBL,
    /// nothing changed, rows that cannot go into the file).
    pub fn machine_settings_review_open(&mut self, id: &str) -> bool {
        self.session.machine_settings_review_open(id)
    }

    /// Back from the diff to the table; nothing was written.
    pub fn machine_settings_review_close(&mut self, id: &str) {
        self.session.machine_settings_review_close(id);
    }

    /// The Jog tab of profile `id` as JSON: whether it exists, the family, the origin corner
    /// and whether the pad draws a Z column.
    pub fn machine_jog_view_json(&self, id: &str, link: &str) -> String {
        self.session.machine_jog_view_json(id, link)
    }

    /// The typed step and speed of profile `id`: `{"step_error","speed_error","lines"}`.
    pub fn machine_jog_typed_json(&self, id: &str, step: &str, speed: &str) -> String {
        self.session.machine_jog_typed_json(id, step, speed)
    }

    /// A press with the typed values: `{"ok":{"distance","feed","clamps"}}` or `{"error"}`.
    pub fn machine_jog_request_json(
        &self,
        id: &str,
        axis: &str,
        step: &str,
        speed: &str,
    ) -> String {
        self.session.machine_jog_request_json(id, axis, step, speed)
    }

    /// A Ctrl press: ten times the step at the axis' rapid rate, same answer shape.
    pub fn machine_jog_rapid_request_json(
        &self,
        id: &str,
        axis: &str,
        step: &str,
        speed: &str,
    ) -> String {
        self.session
            .machine_jog_rapid_request_json(id, axis, step, speed)
    }

    /// Takes one jog-device input (`Input` as JSON) at the page's monotonic `now_ms`:
    /// `{"outs":[..],"view":[..]}` (pad presses and releases, disarm causes, the devices' state).
    pub fn machine_devices_json(&mut self, input: &str, now_ms: f64) -> String {
        self.session.machine_devices_json(input, now_ms)
    }

    /// Takes the app's points answer (`{"kind":"read"|"written","points","locks"}`) of profile
    /// `id`. False when it is not one.
    pub fn machine_points_take(&mut self, id: &str, answer: &str, now_ms: f64) -> bool {
        self.session.machine_points_take(id, answer, millis(now_ms))
    }

    /// The points list of profile `id` as JSON (rows, own points, the homing words); `link` is as
    /// the Settings tab's and `homed` is the last status's.
    pub fn machine_points_view_json(&self, id: &str, link: &str, homed: bool) -> String {
        self.session.machine_points_view_json(id, link, homed)
    }

    /// The Jog tab's Go to position row of `id` (`specs/kf5v`): `typed` is the three fields' texts
    /// as a JSON array, `status` the last `Status` message and `speed` the Speed text.
    pub fn machine_goto_json(
        &self,
        id: &str,
        link: &str,
        typed: &str,
        status: &str,
        speed: &str,
    ) -> String {
        self.session
            .machine_goto_json(id, link, typed, status, speed)
    }

    /// The legs of Go to or Lower Z: `{"legs","z_up"}` or `{"error"}`; `request` is
    /// `{"row"|"own","lower"}` and `head` `{"at":[x,y,z],"homed"}`.
    pub fn machine_points_go_json(&self, id: &str, request: &str, head: &str) -> String {
        self.session.machine_points_go_json(id, request, head)
    }

    /// The legs of a Measure press from the stored description: `{"legs","max_travel",
    /// "probe_feed","thickness","system"}` or `{"error"}`; `request` is `{"scenario"}` and `head`
    /// `{"at":[x,y,z],"homed"}`.
    pub fn machine_measure_legs_json(&self, id: &str, request: &str, head: &str) -> String {
        self.session.machine_measure_legs_json(id, request, head)
    }

    /// Adds an own point `{"name","x","y","z"}`: `{}` or `{"error"}`.
    pub fn machine_points_own_add(&mut self, id: &str, point: &str, now_ms: f64) -> String {
        self.session
            .machine_points_own_add(id, point, millis(now_ms))
    }

    /// Renames own point `index`: `{}` or `{"error"}`.
    pub fn machine_points_own_rename(
        &mut self,
        id: &str,
        index: u32,
        name: &str,
        now_ms: f64,
    ) -> String {
        self.session
            .machine_points_own_rename(id, index as usize, name, millis(now_ms))
    }

    /// Moves own point `index` to `{"x","y","z"}` (Set from here): `{}` or `{"error"}`.
    pub fn machine_points_own_move(
        &mut self,
        id: &str,
        index: u32,
        at: &str,
        now_ms: f64,
    ) -> String {
        self.session
            .machine_points_own_move(id, index as usize, at, millis(now_ms))
    }

    /// Deletes own point `index`: `{}` or `{"error"}`.
    pub fn machine_points_own_delete(&mut self, id: &str, index: u32, now_ms: f64) -> String {
        self.session
            .machine_points_own_delete(id, index as usize, millis(now_ms))
    }

    /// The Test runs step of profile `id` as JSON (UX 8); `ctx` is the link JSON plus the head's
    /// `at`, `homed` and `hold`. A member gets `{"available":false}`.
    pub fn machine_test_run_view_json(&self, id: &str, ctx: &str) -> String {
        self.session.machine_test_run_view_json(id, ctx)
    }

    /// A change of state or link told to the run of `id`: the actions it asks for as
    /// `{"actions":[..]}`.
    pub fn machine_test_run_sync(&mut self, id: &str, ctx: &str) -> String {
        self.session.machine_test_run_sync(id, ctx)
    }

    /// One event of the Test runs step; the actions to do as `{"actions":[..]}`, `{}` for an
    /// event that is not one.
    pub fn machine_test_run_event(
        &mut self,
        id: &str,
        event: &str,
        ctx: &str,
        now_ms: f64,
    ) -> String {
        self.session
            .machine_test_run_event(id, event, ctx, millis(now_ms))
    }

    /// The legs of the run's pattern from the head: `{"legs":[..]}` or `{"error"}`.
    pub fn machine_test_run_legs_json(&self, id: &str, ctx: &str) -> String {
        self.session.machine_test_run_legs_json(id, ctx)
    }

    /// The Calibrate step of profile `id` as JSON (UX 15); `ctx` is the link JSON plus the head's
    /// `at`, `homed` and `hold`. A member gets `{"available":false}`.
    pub fn machine_calibrate_view_json(&self, id: &str, ctx: &str) -> String {
        self.session.machine_calibrate_view_json(id, ctx)
    }

    /// A change of state, link or the clock told to the Calibrate step: `{"actions":[..]}`.
    pub fn machine_calibrate_sync(&mut self, id: &str, ctx: &str, now_ms: f64) -> String {
        self.session.machine_calibrate_sync(id, ctx, millis(now_ms))
    }

    /// One event of the Calibrate step; the actions to do as `{"actions":[..]}`, `{}` for an
    /// event that is not one.
    pub fn machine_calibrate_event(
        &mut self,
        id: &str,
        event: &str,
        ctx: &str,
        now_ms: f64,
    ) -> String {
        self.session
            .machine_calibrate_event(id, event, ctx, millis(now_ms))
    }

    /// The leg the next press of Mark sends: `{"legs":[..]}` or `{"error"}`.
    pub fn machine_calibrate_legs_json(&self, id: &str, ctx: &str) -> String {
        self.session.machine_calibrate_legs_json(id, ctx)
    }

    /// The Power step of profile `id` as JSON (UX 16); `ctx` is the link JSON plus `door` and
    /// `no_status`. A member gets `{"available":false}`.
    pub fn machine_power_view_json(&mut self, id: &str, ctx: &str) -> String {
        self.session.machine_power_view_json(id, ctx)
    }

    /// Place a ramp (UX 16.3): arms the Test grid tool with Rows None and Columns Power on the
    /// active page; the refusal, empty when armed.
    pub fn machine_place_ramp(&mut self, id: &str) -> String {
        self.session.machine_place_ramp(id)
    }

    /// Whether a power ramp lies on the active page (S12-C7).
    #[must_use]
    pub fn active_page_holds_ramp(&self) -> bool {
        self.session.active_page_holds_ramp()
    }

    /// The legs of a probe request, with the refusal that would stop the cycle (S16-C1, C9).
    pub fn machine_probe_plan_json(&mut self, request: &str) -> String {
        self.session.machine_probe_plan_json(request)
    }

    /// Starts a probe cycle of profile `id`; it moves nothing.
    pub fn machine_probe_start(&mut self, id: &str, request: &str) -> String {
        self.session.machine_probe_start(id, request)
    }

    /// The maker pressed the current leg: the one message to send, or a refusal.
    pub fn machine_probe_press(&mut self, id: &str) -> String {
        self.session.machine_probe_press(id)
    }

    /// What the controller said of the running leg.
    pub fn machine_probe_event(&mut self, id: &str, event: &str) -> String {
        self.session.machine_probe_event(id, event)
    }

    /// The Probe section's state.
    pub fn machine_probe_view_json(&mut self, id: &str) -> String {
        self.session.machine_probe_view_json(id)
    }

    /// The proposal of one axis, and with `apply` the one `SetPoint` that writes it.
    pub fn machine_probe_proposal_json(&mut self, id: &str, request: &str) -> String {
        self.session.machine_probe_proposal_json(id, request)
    }

    /// The connector's answer of the `SetPoint` an Apply handed out, as `{"axis","answer"}`: only
    /// a confirmed write spends the axis' row; else the row stays with the cause.
    pub fn machine_probe_written(&mut self, id: &str, request: &str) -> String {
        self.session.machine_probe_written(id, request)
    }

    /// Whether profile `id` has a Probe section, and its feed and plate.
    pub fn machine_probe_defaults_json(&self, id: &str) -> String {
        self.session.machine_probe_defaults_json(id)
    }

    /// Ends the cycle; nothing was applied.
    pub fn machine_probe_end(&mut self, id: &str) {
        self.session.machine_probe_end(id);
    }

    /// One event of the Power step; `{"actions":[..]}` (`fire`, `stop`), `{}` for an event that is
    /// not one.
    pub fn machine_power_event(&mut self, id: &str, event: &str, ctx: &str, now_ms: f64) -> String {
        self.session
            .machine_power_event(id, event, ctx, millis(now_ms))
    }

    /// The Set up tab of profile `id` as JSON; `link` is as the Settings tab's. A member gets
    /// `{"available":false}`.
    pub fn machine_setup_view_json(&self, id: &str, link: &str) -> String {
        self.session.machine_setup_view_json(id, link)
    }

    /// Takes the answers `{"field":"word",..}` of a step, stores them in the profile and makes
    /// the proposals changed rows. False when a field or a word is not known.
    pub fn machine_setup_answer(&mut self, id: &str, answers: &str, now_ms: f64) -> bool {
        self.session
            .machine_setup_answer(id, answers, millis(now_ms))
    }

    /// The `WriteSettings` rows of the Set up tab's summary as `{"rows":[..]}`, `{}` when none.
    pub fn machine_setup_write_request(&self, id: &str) -> String {
        self.session.machine_setup_write_request(id)
    }

    /// The Set up steps of the tool change for profile `id` as JSON: `{"available","stored",
    /// "min","max","read"}` (`specs/3q0n` S7-C24).
    pub fn machine_change_view_json(&self, id: &str) -> String {
        self.session.machine_change_view_json(id)
    }

    /// The typed answers `draft_json` with the "I don't know" guesses taken and the first
    /// refusal of an answered field, as JSON.
    pub fn machine_change_resolve_json(&self, id: &str, draft_json: &str) -> String {
        self.session.machine_change_resolve_json(id, draft_json)
    }

    /// Writes the description of `draft_json` into the machine record once; the words of what
    /// is missing or refused, empty when it was stored.
    pub fn machine_change_store(&mut self, id: &str, draft_json: &str, now_ms: f64) -> String {
        self.session
            .machine_change_store(id, draft_json, millis(now_ms))
    }
}
