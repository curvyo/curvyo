//! Handwriting to text on the `wasm-bindgen` surface (`specs/0158-pen-display` slice 6, ADR 0095
//! W11). A further `impl WasmSession` block, every method a pass-through to `Session`.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;
use crate::wasm_ocr_pool::OcrCropsJs;

/// A reading job for the pool: its id and its crops as `ocr_crops` gives them.
#[wasm_bindgen]
#[derive(Debug, Clone, Default)]
pub struct HandwritingJobJs {
    /// The job's id, for `handwriting_result`.
    pub id: u32,
    /// The crops, one per written line, top to bottom.
    #[wasm_bindgen(getter_with_clone)]
    pub crops: OcrCropsJs,
}

#[wasm_bindgen]
impl WasmSession {
    /// Whether the Handwriting mode is on.
    #[must_use]
    pub fn pencil_write(&self) -> bool {
        self.session.pencil_write()
    }

    /// Whether pen samples and canvas pointers go to the Pencil (the Pencil tool, or the Text
    /// tool in the Handwriting mode outside text edit mode).
    #[must_use]
    pub fn pencil_feeds(&self) -> bool {
        self.session.pencil_feeds()
    }

    /// Whether a press at canvas-relative CSS pixel `(x, y)` lands beside the text a
    /// conversion put in edit mode: the caller ends the edit and gives the same press to the
    /// Pencil (`0158` slice 6 criterion 11).
    pub fn handwriting_press_ends_edit(&self, x: f64, y: f64) -> bool {
        let point = self.session.screen_to_document(x, y);
        self.session.handwriting_press_ends_edit(point)
    }

    /// Turns the Handwriting mode on or off (off releases the ink).
    pub fn set_pencil_write(&mut self, on: bool) {
        self.session.set_pencil_write(on);
    }

    /// Whether a conversion starts text edit mode on its text (the main window).
    pub fn set_handwriting_edits(&mut self, edits: bool) {
        self.session.set_handwriting_edits(edits);
    }

    /// The Pause in seconds (0 is Off).
    #[must_use]
    pub fn handwriting_pause(&self) -> f64 {
        self.session.handwriting_pause()
    }

    /// Sets the Pause in seconds (0 to 5 in 0.5 steps); false for not a number.
    pub fn set_handwriting_pause(&mut self, seconds: f64) -> bool {
        self.session.set_handwriting_pause_if_changed(seconds)
    }

    /// Converts the waiting ink now (Convert, Enter); whether a job started.
    pub fn handwriting_convert(&mut self) -> bool {
        self.session.handwriting_convert()
    }

    /// Whether ink waits or a job runs: keep calling `pen_frame` every frame.
    #[must_use]
    pub fn handwriting_waiting(&self) -> bool {
        self.session.handwriting_waiting()
    }

    /// Whether ink waits (Convert is enabled).
    #[must_use]
    pub fn handwriting_has_ink(&self) -> bool {
        self.session.handwriting_has_ink()
    }

    /// Whether a reading job runs (the busy cue).
    #[must_use]
    pub fn handwriting_busy(&self) -> bool {
        self.session.handwriting_busy()
    }

    /// The countdown ring's fill (0 to 1), or `undefined` while it does not show.
    #[must_use]
    pub fn handwriting_ring(&self) -> Option<f64> {
        self.session.handwriting_ring()
    }

    /// The line guides in document mm: per line baseline start, baseline end, cap line start,
    /// cap line end, as eight numbers.
    #[must_use]
    pub fn handwriting_guides(&self) -> Vec<f64> {
        self.session
            .handwriting_guides()
            .iter()
            .flat_map(|g| g.iter().flat_map(|p| [p.x, p.y]))
            .collect()
    }

    /// The waiting ink's node ids then the reading job's, as JSON `{"waiting": [..], "reading":
    /// [..]}` of node ids.
    #[must_use]
    pub fn handwriting_ink(&self) -> String {
        let (waiting, reading) = self.session.handwriting_ink();
        serde_json::json!({ "waiting": waiting, "reading": reading }).to_string()
    }

    /// The running job's crops, once; `undefined` when there is none to hand out.
    pub fn handwriting_job(&mut self) -> Option<HandwritingJobJs> {
        self.session
            .handwriting_job()
            .map(|(id, lines, samples)| HandwritingJobJs {
                id,
                crops: OcrCropsJs { lines, samples },
            })
    }

    /// The pool's reads of job `id` (a JSON array as `ocr_read_crops` returns it); whether a
    /// text was written.
    pub fn handwriting_result(&mut self, id: u32, reads: &str) -> bool {
        self.session.handwriting_result(id, reads)
    }

    /// The pool could not start or read job `id`.
    pub fn handwriting_failed(&mut self, id: u32) {
        self.session.handwriting_failed(id);
    }

    /// The notice to show, once: `{"text", "assertive"}` JSON, or `undefined`.
    pub fn take_handwriting_notice(&mut self) -> Option<String> {
        self.session
            .take_handwriting_notice_quiet()
            .map(|(text, assertive)| {
                serde_json::json!({ "text": text, "assertive": assertive }).to_string()
            })
    }
}
