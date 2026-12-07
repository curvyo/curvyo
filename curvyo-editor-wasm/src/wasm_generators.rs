//! The Generators tool and the Generator block's `wasm-bindgen` surface
//! (`specs/0141-parametric-generators`): strings and scalars only (ADR 0001 §5); every method
//! passes straight to `Session` (`session/generators.rs`).

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

#[wasm_bindgen]
impl WasmSession {
    /// The kinds the Generators bar offers, as JSON `[{id, label, segment, source, icon, loading}]`.
    #[must_use]
    pub fn generator_kinds_json(&self) -> String {
        self.session.generator_kinds_json()
    }

    /// The symbologies of the QR code tool's bar, as JSON `[{id, label, loading}]`; empty when the
    /// code kinds are switched off.
    #[must_use]
    pub fn qr_code_kinds_json(&self) -> String {
        self.session.qr_code_kinds_json()
    }

    /// The QR code tool's bar choice: arms the symbology; `false` for another kind.
    pub fn set_qr_code_kind(&mut self, kind: &str) -> bool {
        self.session.set_qr_code_kind(kind)
    }

    /// The kind the tool places (`<extension>/<kind>`).
    #[must_use]
    pub fn generator_kind(&self) -> String {
        self.session.generator_kind()
    }

    /// The bar's choice.
    pub fn set_generator_kind(&mut self, kind: &str) {
        self.session.set_generator_kind(kind);
    }

    /// A press on a segment of the bar: arms the kind, or releases it when it is the armed one.
    pub fn toggle_generator_kind(&mut self, kind: &str) {
        self.session.toggle_generator_kind(kind);
    }

    /// Places the chosen kind with its centre at the document point `(x, y)`; one step.
    pub fn place_generated(&mut self, x: f64, y: f64) -> bool {
        self.session.place_generated(x, y)
    }

    /// The values last used per generator kind as opaque JSON (`specs/0151` criterion 12), for the
    /// host to hand to the session that takes the editor next; never stored.
    #[must_use]
    pub fn generator_memory_json(&self) -> String {
        self.session.generator_memory_json()
    }

    /// Takes the values another session last used; anything that is not that JSON changes nothing.
    pub fn set_generator_memory_json(&mut self, text: &str) {
        self.session.set_generator_memory_json(text);
    }

    /// The Generator block of the pending object while a segment is armed (`"pending": true`),
    /// else of the one selected generated object, as JSON, or `null`.
    #[must_use]
    pub fn generated_panel_json(&self) -> String {
        self.session.generated_panel_json()
    }

    /// A value typed or stepped into a row of the block (JSON text); the answer is JSON
    /// `{written, notices}` or `{error}`.
    pub fn set_generated_value(&mut self, key: &str, value: &str) -> String {
        self.session.set_generated_value(key, value)
    }

    /// Several values into the block in one step, as JSON `[["key", value], ...]`: the first key
    /// is the edited field and names the step (`0170`); answers like `set_generated_value`.
    pub fn set_generated_values(&mut self, pairs: &str) -> String {
        self.session.set_generated_values(pairs)
    }

    /// One edit of the series of the selected QR code (`source`, `counter_start`, `date`, `size`,
    /// `columns`, `pitch_x`, `label_text`, ...; the value is JSON), one step "QR series: <field>"
    /// (`0170` slice 5); answers `{written, notices}` or `{error}`.
    pub fn set_series_value(&mut self, field: &str, value: &str) -> String {
        self.session.set_series_value(field, value)
    }

    /// Loads or reloads the table the shell read from a file (`0170` criterion 63); answers like
    /// `set_series_value`.
    pub fn load_series_table(&mut self, name: &str, bytes: &[u8], reload: bool) -> String {
        self.session.load_series_table(name, bytes, reload)
    }

    /// The row the Batch preview's stepper shows, by row number; `false` for a row that is not there.
    pub fn set_series_preview_row(&mut self, number: u32) -> bool {
        self.session.set_series_preview_row(number)
    }

    /// The conditions the next decoder test runs under, as JSON (a missing one is off), session
    /// state of the selected QR code (`0170` criterion 53); `false` when none is selected.
    pub fn set_code_scan_conditions(&mut self, text: &str) -> bool {
        self.session.set_code_scan_conditions(text)
    }

    /// The decoder test of the selected QR code as JSON `{key, request}` for the scan worker;
    /// empty when there is nothing to test (`0170` criterion 52).
    #[must_use]
    pub fn code_scan_request_json(&self) -> String {
        self.session.code_scan_request_json()
    }

    /// The scan worker's answer `{key, report}`: kept while it still describes the selected code;
    /// `false` when it was dropped. Never written to the document or the history.
    pub fn set_code_scan_report(&mut self, text: &str) -> bool {
        self.session.set_code_scan_report(text)
    }

    /// The position a pasted text holds, as JSON `{"latitude": "52.52", "longitude": "13.405"}`
    /// (decimal degrees with a point), or `null` when the text is no pair (`0170` criterion 29). The
    /// parsing is the core's; the shell only asks.
    #[must_use]
    pub fn parse_pasted_coordinates(&self, text: &str) -> String {
        curvyo_ui_core::content_problems::pasted_coordinates(text).map_or_else(
            || "null".to_owned(),
            |(latitude, longitude)| {
                serde_json::json!({"latitude": latitude, "longitude": longitude}).to_string()
            },
        )
    }

    /// A typed calendar date (`kind` `"date"`) or time (`"time"`) as the form writes it back, as a
    /// JSON string, or `null` when it reads as neither (`0170` criterion 36): the shell asks before
    /// it computes the zone's offsets. The parsing is the core's.
    #[must_use]
    pub fn normalise_calendar_text(&self, kind: &str, text: &str) -> String {
        curvyo_ui_core::content_problems::normalised_calendar_text(kind, text).map_or_else(
            || "null".to_owned(),
            |text| serde_json::json!(text).to_string(),
        )
    }

    /// A value stepped into a row, shown without writing; the answer is JSON `{notices}` or
    /// `{error}`. The commit is `commit_generated_preview` or `set_generated_value`.
    pub fn preview_generated_value(&mut self, key: &str, value: &str) -> String {
        self.session.preview_generated_value(key, value)
    }

    /// Writes the value the preview in flight shows (the end of a colour drag); answers like
    /// `set_generated_value`.
    pub fn commit_generated_preview(&mut self) -> String {
        self.session.commit_generated_preview()
    }

    /// Drops the preview of a stepped value.
    pub fn cancel_generated_preview(&mut self) {
        self.session.cancel_generated_preview();
    }

    /// The Symbology group's press: switches the selected code to the kind `kind` in one step
    /// (`0144` criterion 20, ADR 0092 §2); `false` when nothing was switched.
    pub fn switch_generated_kind(&mut self, kind: &str) -> bool {
        self.session.switch_generated_kind(kind)
    }

    /// Detach part `key` of the selected rounded box: it gets a copy of the box's operations of its
    /// own (`0147` criterion 15); one step "Detach part". `false` when nothing changes.
    pub fn detach_generated_part(&mut self, key: &str) -> bool {
        self.session.detach_selected_part(key)
    }

    /// Attach part `key` of the selected rounded box: it runs with the box's operations again; one
    /// step "Attach part". `false` when it was not detached.
    pub fn attach_generated_part(&mut self, key: &str) -> bool {
        self.session.attach_selected_part(key)
    }

    /// Convert to paths of the selected generated objects; one step.
    pub fn convert_selected_generated(&mut self) -> bool {
        self.session.convert_selected_generated()
    }

    /// Whether the Select bar shows Box from path: one closed outline is selected.
    #[must_use]
    pub fn box_from_path_shown(&self) -> bool {
        self.session.box_from_path_shown()
    }

    /// Box from path on the selected outline; empty on success, else the refusal sentence.
    pub fn apply_box_from_path(&mut self) -> String {
        self.session.apply_box_from_path()
    }

    /// Replace outline: arms the pick of a new outline for the selected path box.
    pub fn begin_replace_outline(&mut self) -> bool {
        self.session.begin_replace_outline()
    }

    /// The status of an opened file with generator objects this build cannot rebuild, once.
    pub fn take_generated_notice(&mut self) -> String {
        self.session.take_generated_notice()
    }
}

/// The Parameters override of clones of a sketch and Expose (`specs/0099-sketch-pages` criteria 23
/// and 24): strings, numbers and flags only; every method passes straight to `Session`
/// (`session/sketch_instance.rs`).
#[wasm_bindgen]
impl WasmSession {
    /// The Parameters row of the selected clones as JSON, or `null`.
    #[must_use]
    pub fn sketch_instance_json(&self) -> String {
        self.session.sketch_instance_json()
    }

    /// A value stepped into the field `key`, shown without writing; JSON `{notices, no_solution}`.
    /// `only_this` (Shift at the gesture's start on a linked value) changes it alone.
    pub fn preview_sketch_instance_value(
        &mut self,
        key: &str,
        number: f64,
        only_this: bool,
    ) -> String {
        self.session
            .preview_sketch_instance_value(key, number, only_this)
    }

    /// Drops the preview of a stepped field.
    pub fn cancel_sketch_instance_preview(&mut self) {
        self.session.cancel_sketch_instance_preview();
    }

    /// A value typed or stepped into the field `key`; JSON `{written, notices}` or `{error}`.
    /// `only_this` as for `preview_sketch_instance_value`; a typed value passes `false`.
    pub fn set_sketch_instance_value(&mut self, key: &str, number: f64, only_this: bool) -> String {
        self.session
            .set_sketch_instance_value(key, number, only_this)
    }

    /// Back to the sketch's value of `key`, or Original's for an empty `key`; one step.
    pub fn reset_sketch_instance(&mut self, key: &str) -> bool {
        self.session.reset_sketch_instance(key)
    }

    /// Own: every value shown becomes the clones' own; one step.
    pub fn own_sketch_instance(&mut self) -> bool {
        self.session.own_sketch_instance()
    }

    /// Exposes `key` of the active sketch; empty on success, else the refusal sentence.
    pub fn sketch_expose(&mut self, key: &str, name: &str) -> String {
        self.session.sketch_expose(key, name)
    }

    /// Stops exposing `key`; empty on success, else the refusal sentence.
    pub fn sketch_unexpose(&mut self, key: &str) -> String {
        self.session.sketch_unexpose(key)
    }

    /// Limits and name of the exposed `key`; empty on success, else the refusal sentence.
    pub fn sketch_exposed_limits(&mut self, key: &str, min: &str, max: &str, name: &str) -> String {
        self.session.sketch_exposed_limits(key, min, max, name)
    }

    /// Links the exposed values `a` and `b`; empty on success, else the refusal sentence.
    pub fn sketch_link(&mut self, a: &str, b: &str) -> String {
        self.session.sketch_link(a, b)
    }

    /// Takes the exposed `key` out of its link group; empty on success, else the refusal.
    pub fn sketch_unlink(&mut self, key: &str) -> String {
        self.session.sketch_unlink(key)
    }

    /// The open entry chip of a sketch-clone knob as JSON, empty while none is open.
    #[must_use]
    pub fn sketch_knob_entry_json(&self) -> String {
        self.session.sketch_knob_entry_json()
    }

    /// Enter in a knob's entry chip; JSON `{written, notices}` or `{error}`.
    pub fn commit_sketch_knob_entry(&mut self, text: &str) -> String {
        self.session.commit_sketch_knob_entry(text)
    }

    /// Escape or a blur in a knob's entry chip: nothing is written.
    pub fn cancel_sketch_knob_entry(&mut self) {
        self.session.cancel_sketch_knob_entry();
    }

    /// Whether a sketch-clone knob is held (the Parameters row follows each move).
    #[must_use]
    pub fn sketch_knob_dragging(&self) -> bool {
        self.session.sketch_knob_dragging()
    }

    /// The readout chip's glyph during a sketch-clone knob drag: `link`, `unlink` or empty.
    #[must_use]
    pub fn sketch_knob_chip_glyph(&self) -> String {
        self.session.sketch_knob_chip_glyph().to_owned()
    }
}
