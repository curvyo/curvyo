//! Thin host bridge of the output group, the Toolpath view and Export job file
//! (`specs/0029-laser-job-preview-and-output`): views as JSON, the commands, the play bar and the
//! job file. Ids are the JSON texts of node ids, as the other bridges take them.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// A job file for the save dialog (criterion 27).
#[wasm_bindgen]
pub struct WasmJobFile {
    /// The file's bytes.
    #[wasm_bindgen(getter_with_clone)]
    pub bytes: Vec<u8>,
    /// The default name ("Untitled - Laser 1.gcode").
    #[wasm_bindgen(getter_with_clone)]
    pub name: String,
    /// The dialog's file type ("GRBL G-code").
    #[wasm_bindgen(getter_with_clone)]
    pub file_type: String,
    /// The extension without its dot ("gcode").
    #[wasm_bindgen(getter_with_clone)]
    pub extension: String,
    /// The token [`WasmSession::export_job_done`] takes after a successful write.
    pub token: u32,
}

/// A job for the connector (`specs/0125-send-to-machine` S6).
#[wasm_bindgen]
pub struct WasmSentJob {
    /// The job text's bytes: the file Export would write.
    #[wasm_bindgen(getter_with_clone)]
    pub bytes: Vec<u8>,
    /// The page's name.
    #[wasm_bindgen(getter_with_clone)]
    pub name: String,
    /// The machine profile whose pairing is used.
    #[wasm_bindgen(getter_with_clone)]
    pub profile_id: String,
    /// The connector's address.
    #[wasm_bindgen(getter_with_clone)]
    pub address: String,
    /// The token `send_job_done` and `send_job_failed` take.
    pub token: u32,
    /// The job's dialect: `gcode`, `hpgl`, `gpgl` or `rs274ngc` (canonical text, `specs/bkdk`
    /// S1b-C20) (`specs/0159` criterion 96).
    #[wasm_bindgen(getter_with_clone)]
    pub dialect: String,
    /// A G-code job's mode, `laser` or `spindle`; `undefined` for the cutter dialects.
    #[wasm_bindgen(getter_with_clone)]
    pub mode: Option<String>,
    /// A plotter job's step in µm for the connector's cut meter; `undefined` for G-code.
    pub step_um: Option<u32>,
    /// The tool-change plan of a CNC job with a description, as JSON (`specs/3q0n` slice 7);
    /// `undefined` otherwise.
    #[wasm_bindgen(getter_with_clone)]
    pub plan_json: Option<String>,
    /// The job map of a CNC job as JSON, where its passes start (`specs/x0k2-continue-job`
    /// adrs X1); `undefined` otherwise.
    #[wasm_bindgen(getter_with_clone)]
    pub map_json: Option<String>,
    /// The tool table of a canonical job as JSON (`SubmitJob.tools`, `specs/bkdk` S1b-C20);
    /// `undefined` for a job sent as dialect text.
    #[wasm_bindgen(getter_with_clone)]
    pub tools_json: Option<String>,
}

#[wasm_bindgen]
impl WasmSession {
    /// The output group of the active laser page's Operations tab as JSON, `null` on another
    /// page.
    #[must_use]
    pub fn output_group_json(&self) -> String {
        self.session.output_group_json()
    }

    /// The play bar as JSON (`{"fraction", "playing", "readout", "enabled"}`), `null` while the
    /// Toolpath view is not pressed.
    #[must_use]
    pub fn play_view_json(&self) -> String {
        serde_json::to_string(&self.session.play_view()).unwrap_or_else(|_| "null".to_owned())
    }

    /// The rings' labels in canvas CSS px (`[{"digit", "x", "y"}]`, `digit` `null` for the
    /// fixture glyph).
    #[must_use]
    pub fn toolpath_ring_labels_json(&self) -> String {
        self.session.toolpath_ring_labels_json()
    }

    /// The Toolpath view toggle in the label of laser page `page` (criterion 8). Whether it is a
    /// laser page. Session state, no step.
    pub fn toggle_toolpath_view(&mut self, page: &str) -> bool {
        self.session.toggle_toolpath_view(page)
    }

    /// The Material toggle of the active CNC page's play bar (`specs/0161` criterion 106).
    /// Whether it is pressed now. Session state, no step.
    pub fn toggle_cnc_material(&mut self) -> bool {
        self.session.toggle_cnc_material()
    }

    /// A press on a map warning's line or marker (`specs/0161` criterion 110): the Toolpath view
    /// and Material on, the slider at move `index`. Whether the page took it.
    pub fn cnc_show_move(&mut self, index: usize) -> bool {
        self.session.cnc_show_move(index)
    }

    /// The map warnings' markers in canvas CSS px (`[{"x", "y", "text", "move"}]`).
    #[must_use]
    pub fn cnc_material_markers_json(&self) -> String {
        self.session.cnc_material_markers_json()
    }

    /// Selects the items of a check line (JSON array of id texts). Whether it selected.
    pub fn select_output_items(&mut self, ids_json: &str) -> bool {
        self.session
            .select_output_items(&crate::wasm_operations::nodes(ids_json))
    }

    /// Unfolds operation row `id` for a check's button. Whether it did.
    pub fn reveal_operation_row(&mut self, id: &str) -> bool {
        crate::wasm_operations::node(id).is_some_and(|id| self.session.reveal_operation_row(id))
    }

    /// Picks the fixture jobs' material `id` (empty removes the pick). Whether it changed.
    pub fn set_fixture_material(&mut self, id: &str) -> bool {
        self.session.set_fixture_material(id)
    }

    /// Start: `start` is `machine_origin`, `head_position`, `home_then_origin` or, with a stored
    /// point, `user_origin` or `stored_point`. Whether it changed.
    pub fn set_start(&mut self, start: &str) -> bool {
        self.session.set_start(start)
    }

    /// The point pick of Start: option `index` of the view's `start.point.options`, one step.
    /// Whether it changed.
    pub fn set_start_point(&mut self, index: u32) -> bool {
        self.session.set_start_point(index)
    }

    /// The anchor of Start: a box point's spelling (`top_left` ... `bottom_right`), or the empty
    /// text for none; one step. Whether it changed.
    pub fn set_anchor(&mut self, key: &str) -> bool {
        self.session.set_anchor(key)
    }

    /// The work offset the controller reported, in machine mm (the `WCO` of its status): a
    /// profile point used as start is taken minus it. Whether it changed.
    pub fn set_work_offset(&mut self, x_mm: f64, y_mm: f64) -> bool {
        self.session.set_work_offset(x_mm, y_mm)
    }

    /// Set origin here and the typed X, Y pair (`specs/0118` criterion 29): stores the point in
    /// bed mm as the page's user origin with Start User origin, one step. Whether it changed.
    pub fn set_user_origin(&mut self, x_mm: f64, y_mm: f64) -> bool {
        self.session.set_user_origin(x_mm, y_mm)
    }

    /// The Reference marks switch of the active laser page (`specs/x0k2-continue-job` criterion 35):
    /// one step "Reference marks on" or "Reference marks off"; `false` when nothing changes.
    pub fn set_reference_marks(&mut self, on: bool) -> bool {
        self.session.set_reference_marks(on)
    }

    /// Drags reference mark `index` (0 or 1) to the page point `(x_mm, y_mm)` (criterion 36): one
    /// step "Move reference mark"; the mark stays inside the bed and 10 mm from the other one.
    pub fn move_reference_mark(&mut self, index: u32, x_mm: f64, y_mm: f64) -> bool {
        self.session.move_reference_mark(index, x_mm, y_mm)
    }

    /// The page's reference marks in canvas CSS px, `{"cut", "half", "marks"}`, or `null` when none is
    /// drawn (criterion 36); a `held` mark (0 or 1, else -1) stands where a pointer at `(x, y)` would
    /// drop it.
    #[must_use]
    pub fn reference_marks_canvas_json(&self, held: i32, x: f64, y: f64) -> String {
        self.session.reference_marks_canvas_json(held, x, y)
    }

    /// The reference mark (0 or 1) a press at canvas px `(x, y)` grabs, or -1 (Select tool, no object
    /// there).
    #[must_use]
    pub fn reference_mark_at(&self, x: f64, y: f64) -> i32 {
        self.session.reference_mark_at(x, y)
    }

    /// Drops reference mark `index` where a pointer at canvas px `(x, y)` stands: one step
    /// "Move reference mark".
    pub fn drop_reference_mark(&mut self, index: u32, x: f64, y: f64) -> bool {
        self.session.drop_reference_mark(index, x, y)
    }

    /// The typed X, Y pair of the User origin row: as `set_user_origin`, its own step
    /// "User origin" (`specs/0118` W43).
    pub fn type_user_origin(&mut self, x_mm: f64, y_mm: f64) -> bool {
        self.session.type_user_origin(x_mm, y_mm)
    }

    /// Add point (`specs/0140-laser-positioning` LP12): a typed point of the page list, one step.
    /// The empty text when it took, else the cause.
    pub fn add_page_point(&mut self, name: &str, x_mm: f64, y_mm: f64) -> String {
        self.session.add_page_point(name, x_mm, y_mm)
    }

    /// Store position on the page list (criterion 10): the head's position as "Point <n>", one step.
    pub fn store_page_point(&mut self, x_mm: f64, y_mm: f64) -> bool {
        self.session.store_page_point(x_mm, y_mm)
    }

    /// Renames page point `index`, one step. The empty text when it took, else the cause.
    pub fn rename_page_point(&mut self, index: u32, name: &str) -> String {
        self.session.rename_page_point(index, name)
    }

    /// Set here on a page point: it moves to the head's position, one step.
    pub fn set_page_point_here(&mut self, index: u32, x_mm: f64, y_mm: f64) -> bool {
        self.session.set_page_point_here(index, x_mm, y_mm)
    }

    /// Deletes page point `index`, one step.
    pub fn delete_page_point(&mut self, index: u32) -> bool {
        self.session.delete_page_point(index)
    }

    /// The eye of page point `index` (session state, no step).
    pub fn set_page_point_shown(&mut self, index: u32, on: bool) -> bool {
        self.session.set_page_point_shown(index, on)
    }

    /// The eye of point `index` of machine profile record `id` (session state, no step).
    pub fn set_profile_point_shown(&mut self, id: &str, index: u32, on: bool) -> bool {
        self.session.set_profile_point_shown(id, index, on)
    }

    /// The crosses of the points whose eye is on, in canvas CSS px (`[{"at", "name"}]`).
    #[must_use]
    pub fn page_point_marks_json(&self) -> String {
        self.session.page_point_marks_json()
    }

    /// The user origin's cross and dashed burn box in canvas CSS px (`{"cross", "box"}`).
    #[must_use]
    pub fn user_origin_marks_json(&self) -> String {
        self.session.user_origin_marks_json()
    }

    /// The go to point target of a canvas press at document `(x_mm, y_mm)` (`specs/0118` 34,
    /// adrs P1): `{"x", "y"}` in job file coordinates or `{"cause"}`; `null` off a laser page.
    #[must_use]
    pub fn focus_target_json(&self, x_mm: f64, y_mm: f64) -> String {
        serde_json::to_string(&self.session.focus_target(x_mm, y_mm)).unwrap_or_default()
    }

    /// The pulse a press asks for, `{"power_permille", "length_ms"}`, or `null` while the copy's
    /// Focus pulse or Laser mode is off (adrs P7).
    #[must_use]
    pub fn focus_pulse_json(&self) -> String {
        serde_json::to_string(&self.session.focus_pulse()).unwrap_or_default()
    }

    /// The target ring at the connector's clamped target (job file mm, W59); whether placed.
    pub fn set_focus_ring(&mut self, x_mm: f64, y_mm: f64) -> bool {
        self.session.set_focus_ring(x_mm, y_mm)
    }

    /// The target ring leaves. Whether one was shown.
    pub fn clear_focus_ring(&mut self) -> bool {
        self.session.clear_focus_ring()
    }

    /// The Continue job's entry ring at the work position, in the accent while `hot` (adrs X18);
    /// whether placed.
    pub fn set_entry_ring(&mut self, x_mm: f64, y_mm: f64, hot: bool) -> bool {
        self.session.set_entry_ring(x_mm, y_mm, hot)
    }

    /// The entry ring leaves. Whether one was shown.
    pub fn clear_entry_ring(&mut self) -> bool {
        self.session.clear_entry_ring()
    }

    /// Where the page places each work position of `work_xy` (`[x0, y0, x1, y1, ...]`): a JSON
    /// array with `[x, y]` in document mm, or `null` for a point it cannot place.
    #[must_use]
    pub fn place_job_points_json(&self, work_xy: &[f64]) -> String {
        let points: Vec<[f64; 2]> = work_xy.as_chunks::<2>().0.to_vec();
        serde_json::to_string(&self.session.place_job_points(&points))
            .unwrap_or_else(|_| "[]".to_owned())
    }

    /// The entry ring's centre in screen CSS px as `[x, y]`, or `null` while none shows.
    #[must_use]
    pub fn entry_ring_screen_json(&self) -> String {
        serde_json::to_string(&self.session.entry_ring_screen())
            .unwrap_or_else(|_| "null".to_owned())
    }

    /// The Continue job's reference markers at the work positions in `work_xy` (`[x0, y0, x1,
    /// y1]`, one or two points), the one at `next` (`-1` for none) in the accent; whether placed
    /// (`specs/x0k2-continue-job` ux-notes 6).
    pub fn set_job_reference_markers(&mut self, work_xy: &[f64], next: i32) -> bool {
        let points: Vec<[f64; 2]> = work_xy.as_chunks::<2>().0.to_vec();
        self.session
            .set_job_reference_markers(&points, usize::try_from(next).ok())
    }

    /// The reference markers leave. Whether any was shown.
    pub fn clear_job_reference_markers(&mut self) -> bool {
        self.session.clear_job_reference_markers()
    }

    /// The labels of the reference markers as a JSON array in screen CSS px (`text`, `x`, `y`,
    /// `next`).
    #[must_use]
    pub fn job_reference_marker_labels_json(&self) -> String {
        serde_json::to_string(&self.session.job_reference_marker_labels())
            .unwrap_or_else(|_| "[]".to_owned())
    }

    /// Moves the play slider to `fraction` (0 to 1) of the job's time.
    pub fn set_play_position(&mut self, fraction: f64) {
        self.session.set_play_position(fraction);
    }

    /// Steps the play slider by `percent` of the run (the arrow and page keys).
    pub fn step_play_position(&mut self, percent: f64) {
        self.session.step_play_position(percent);
    }

    /// The embroidery play bar's arrow keys: `count` needle points on or back (one per arrow,
    /// ten with Shift).
    pub fn step_play_stitches(&mut self, count: i32) {
        self.session.step_embroidery_play(i64::from(count));
    }

    /// The embroidery play bar's Speed segment: 1, 4 or 16.
    pub fn set_play_speed(&mut self, speed: u32) {
        self.session.set_play_speed(speed);
    }

    /// Play or Pause at the clock `now_ms`. Whether it plays now.
    pub fn toggle_play(&mut self, now_ms: f64) -> bool {
        self.session.toggle_play(now_ms)
    }

    /// One animation frame of Play at the clock `now_ms`. Whether it still plays.
    pub fn play_tick(&mut self, now_ms: f64) -> bool {
        self.session.play_tick(now_ms)
    }

    /// The job file of the active laser page (criterion 27); `undefined` while Export is
    /// disabled. Nothing is written to the project.
    pub fn export_job(&mut self, project_file: &str) -> Option<WasmJobFile> {
        let job = self.session.export_job(project_file)?;
        Some(WasmJobFile {
            bytes: job.bytes,
            name: job.name,
            file_type: job.file_type.clone(),
            extension: job.extension.to_owned(),
            token: job.token,
        })
    }

    /// The job of `token` was written as `name` (criterion 28): the step "Export job file" and
    /// Lasered at `now_ms`. The notice as `"<ms>:<text>"` (its second line after a `\n`), empty
    /// for an unknown token. Cancel or a failed write calls nothing.
    pub fn export_job_done(
        &mut self,
        token: u32,
        name: &str,
        downloaded: bool,
        now_ms: f64,
    ) -> String {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a clock in ms since 1970, positive and far below 2^53
        let now = now_ms.max(0.0) as u64;
        self.session
            .export_job_done(token, name, downloaded, now)
            .map(|(text, ms)| format!("{ms}:{text}"))
            .unwrap_or_default()
    }

    /// How the app stands to the page's connector: `browser`, `not_paired`, `no_longer_paired`,
    /// `key_changed` or `paired`. Session state, never saved.
    pub fn set_send_link(&mut self, link: &str) {
        self.session.set_send_link(link);
    }

    /// The profiles bound to an enrolled connector: a JSON object of profile id to machine room
    /// (`specs/yccg-cloud` ux-notes 22.5). Session state, never saved.
    pub fn set_cloud_bound(&mut self, json: &str) {
        self.session.set_cloud_bound(json);
    }

    /// How the page's connector stands for a start (`0134` SS9): the last status's state
    /// spelling (`""` before any status) and the controller's own word (`""` for none). Session
    /// state, never saved.
    pub fn set_send_machine(&mut self, state: &str, controller_word: &str) {
        self.session.set_send_machine(state, controller_word);
    }

    /// The dialect (`gcode`, `hpgl`, `gpgl`) and mode (`laser`, `spindle`, `""`) the page
    /// connector's controller reported (`specs/0159` criterion 95); `""` before it is known.
    /// Session state, never saved.
    pub fn set_send_controller(&mut self, dialect: &str, mode: &str) {
        self.session.set_send_controller(dialect, mode);
    }

    /// The dialect keys the page connector's controller takes, joined by commas (`specs/bkdk`
    /// S1-C29); `""` while unknown. Session state, never saved.
    pub fn set_send_dialect_keys(&mut self, keys: &str) {
        self.session.set_send_dialect_keys(keys);
    }

    /// The name the page connector reports for its controller (`ControllerInfo.name`, `specs/bkdk`
    /// S3j-C14); `""` while unknown. Session state, never saved.
    pub fn set_send_controller_name(&mut self, name: &str) {
        self.session.set_send_controller_name(name);
    }

    /// The canonical versions the page connector reads, joined by commas
    /// (`formats.canonical` of the machine in `Machines`, `specs/bkdk` S1b-C36); `""` while unknown.
    pub fn set_send_canonical(&mut self, versions: &str) {
        self.session.set_send_canonical(versions);
    }

    /// Whether the page connector's controller reported settings without an `S` maximum:
    /// `"none"` for that, anything else for not (`specs/bkdk` S1b-C21).
    pub fn set_send_s_max(&mut self, s_max: &str) {
        self.session.set_send_s_max(s_max);
    }

    /// What the page connector answered to `GetAddons` (`specs/qg91-machine-heads` criteria 42 to
    /// 44): `""` while unknown, `predates` for a connector before add-ons, else the JSON list of
    /// `Addons.addons`. Session state, never saved.
    pub fn set_connector_addons(&mut self, answer: &str) {
        self.session.set_connector_addons(answer);
    }

    /// Whether a press of Send to machine now also starts the job (`0134` UX P4), read at the
    /// arming and at the confirming press.
    #[must_use]
    pub fn send_will_start(&self) -> bool {
        self.session.send_will_start()
    }

    /// The job of the active laser page for the connector; `undefined` unless Send is enabled
    /// (the checks are read again at this moment). Nothing is written to the project.
    pub fn send_job(&mut self) -> Option<WasmSentJob> {
        let job = self.session.send_job()?;
        Some(WasmSentJob {
            bytes: job.bytes,
            name: job.name,
            profile_id: job.profile_id,
            address: job.address,
            token: job.token,
            dialect: job.shape.dialect_word().to_owned(),
            mode: job.shape.mode_word().map(str::to_owned),
            step_um: job.step_um,
            plan_json: job
                .plan
                .as_ref()
                .and_then(|p| serde_json::to_string(p).ok()),
            map_json: job.map.as_ref().and_then(|m| serde_json::to_string(m).ok()),
            tools_json: (!job.tools.is_empty())
                .then(|| serde_json::to_string(&job.tools).ok())
                .flatten(),
        })
    }

    /// The frame text of the active laser page for the connector (`specs/0118` 2b): `shape` is
    /// `rectangle` or `rubber_band`; `undefined` while the page cannot be framed ("Nothing to
    /// frame", "Outside the work area"). Nothing is written to the project, no history step.
    #[must_use]
    /// With `powered` (the connector's cap is above 0, `specs/0140` criterion 2) at the record's
    /// Frame power; without it, or at 0 %, today's dark frame.
    pub fn frame_bytes(&self, shape: &str, powered: bool) -> Option<Vec<u8>> {
        self.session
            .frame_bytes_at(crate::session::output_frame_shape(shape), powered)
    }

    /// The Frame power of the active laser page's machine record in per mille (`specs/0140`
    /// LP10): 0 while the page's Laser mode is off, for a CNC page and without a record.
    #[must_use]
    pub fn frame_power_permille(&self) -> u16 {
        self.session.frame_power().get()
    }

    /// The head ring of a running frame at the controller's position in millimetres; `relative`
    /// for Head position, where it is the offset from where the frame began. Whether the page
    /// has a job to show it on.
    pub fn set_frame_head(&mut self, x_mm: f64, y_mm: f64, relative: bool) -> bool {
        self.session.set_frame_head(x_mm, y_mm, relative)
    }

    /// Whether this page's frame runs (`Framing`, sent by this app); while it does, Alt+Arrow and
    /// Ctrl+Alt+Arrow nudge the selection (`specs/0140` criteria 5 and 6).
    pub fn set_frame_running(&mut self, running: bool) {
        self.session.set_frame_running(running);
    }

    /// The frame ended: the ring leaves. Whether one was shown.
    pub fn clear_frame_head(&mut self) -> bool {
        self.session.clear_frame_head()
    }

    /// The connector accepted the job of `token` (`0125` S10): the step "Send job to machine"
    /// and Lasered at `now_ms`. The notice as `"<ms>:<text>"`, empty when there is none and for
    /// an unknown token.
    pub fn send_job_done(&mut self, token: u32, now_ms: f64) -> String {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a clock in ms since 1970, positive and far below 2^53
        let now = now_ms.max(0.0) as u64;
        self.session
            .send_job_done(token, now)
            .map(|(text, ms)| format!("{ms}:{text}"))
            .unwrap_or_default()
    }

    /// The send of `token` got no answer in time: Send is enabled again, a late acceptance of
    /// `token` still commits once.
    pub fn send_job_timed_out(&mut self, token: u32) {
        self.session.send_job_timed_out(token);
    }

    /// The send of `token` ended without an accepted job: nothing is committed.
    pub fn send_job_failed(&mut self, token: u32) {
        self.session.send_job_failed(token);
    }
}
