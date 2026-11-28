//! The Pencil's session glue (`specs/0158-pen-display` slice 1, slice 3 criteria 1 to 12; ADR
//! 0095 decision 3 and amendment S1 to S3, S9): routes the frame's pen samples to the Pencil tool,
//! keeps its settings and draws the stroke in progress. What a lift writes is in
//! `pencil_commit.rs` and `pencil_erase.rs`.

use std::cell::RefCell;

use curvyo_document_core::{Length, NodeId, Point, ViewTransform};
use curvyo_render_core::{DrawList, PencilChunkDraw};
use curvyo_ui_core::{
    PenEnd, PenSample, PencilOutcome, PencilSettings, PressureCurve, WidthSource,
};

use super::{Session, Tool, Workbench};

/// The commit label of a Pencil stroke ("Pencil stroke" in the history).
pub(super) const PENCIL_STROKE_LABEL: &str = "pencil_stroke";
/// The commit label of an eraser lift ("Erase" in the history).
pub(super) const ERASE_LABEL: &str = "erase";
/// The notice of the first pressure stroke in a shared project (criterion 23).
pub(super) const SHARED_PRESSURE_NOTICE: &str =
    "Pressure width is not available in a shared project yet.";
/// The rope shows while tip and pen are more than this far apart on screen (criterion 7).
const ROPE_SHOWN_PX: f64 = 2.0;
/// The longest Stabiliser rope, screen px (criterion 1).
const MAX_STABILISER_PX: f64 = 100.0;
/// The preview's points along a chunk lie this far apart on screen.
const PREVIEW_STEP_PX: f64 = 2.0;

/// The Pencil's slice 3 switches for the session, never in the document (criteria 13, 25).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct PencilOptions {
    /// "Edit selected path" turned off (criterion 13; on by default, Frage 470 A).
    pub(super) edit_off: bool,
    /// Erase: Segment instead of Object (criterion 25; Object by default).
    pub(super) erase_segment: bool,
}

/// The final chunks' triangles of the stroke in progress, for one view (ADR 0095 amendment S3).
#[derive(Debug, Default)]
pub(super) struct PreviewCache {
    key: Option<(u64, u64, bool, ViewTransform)>,
    chunks: Vec<PencilChunkDraw>,
}

/// The Pencil's state in the session.
#[derive(Debug, Default)]
pub(super) struct PencilState {
    pub(super) tool: curvyo_ui_core::PencilTool,
    pub(super) settings: PencilSettings,
    /// What the eraser end would delete or has touched: the hover box set (criterion 12).
    pub(super) erase_hits: Vec<NodeId>,
    /// Whether the last sample came from the eraser end (the eraser cursor).
    pub(super) eraser_end: bool,
    /// The pen window's Eraser button: every sample erases as the eraser end does
    /// (`specs/0158-pen-display` slice 2b criterion 2).
    pub(super) eraser_mode: bool,
    /// Whether the last finished stroke had pen pressure, `None` before the first.
    pub(super) last_had_pressure: Option<bool>,
    /// The shared-project notice was shown in this session (criterion 23).
    pub(super) shared_notice_shown: bool,
    /// The Stabiliser in screen px, 0 off (slice 3 criterion 1).
    pub(super) stabiliser_px: f64,
    /// Counts the strokes started, so the preview cache knows a new one.
    pub(super) strokes: u64,
    /// The slice 3 switches of this window.
    pub(super) options: PencilOptions,
    /// The path the Pencil itself selected after a new stroke and the selection's change count
    /// then: not an edit target while the selection is unchanged (Frage 471 A).
    pub(super) fresh: Option<(NodeId, u64)>,
    /// The first contact point of the stroke in progress (a tap selects there, criterion 35).
    pub(super) tap_at: Option<Point>,
    /// Segment erase: the prepared targets, the touched points and the hover bands.
    pub(super) erase: super::pencil_erase::SegmentState,
    /// Where the stroke in progress started on the edit target.
    pub(super) edit: Option<super::pencil_target::EditStart>,
    pub(super) preview: RefCell<PreviewCache>,
}

impl Session {
    /// Takes one frame's pen samples as flat records (ADR 0095 decision 1); outside the Pencil, or
    /// on a sketch page, they are ignored. Each finished stroke and each erase is its own step.
    pub fn pen_samples(&mut self, flat: &[f64]) {
        // The pen window ignores the pen while it waits, is held or reloads (criteria 13, 18).
        if self.tool != Tool::Pencil || self.link_blocks_input() {
            return;
        }
        if self.workbench() == Workbench::Sketch {
            let pressed = PenSample::decode_flat(flat)
                .iter()
                .any(|s| s.phase == curvyo_ui_core::PenPhase::Contact);
            if pressed && !self.pencil.tool.in_contact() {
                self.link_refuses_sketch_press();
            }
            return;
        }
        for mut sample in PenSample::decode_flat(flat) {
            // The Eraser button takes slice 1's eraser-end path, nothing of its own.
            if self.pencil.eraser_mode {
                sample.end = PenEnd::Eraser;
            }
            self.pencil_sample(&sample);
        }
        // The live fit takes the frame's tips once (ADR 0095 amendment S2).
        if let Some(stroke) = self.pencil.tool.stroke_mut() {
            stroke.refresh();
        }
    }

    /// The pen window's Eraser button on or off: on, the tip (and a mouse) erases as the eraser
    /// end does; off, it draws again. Ends a stroke in progress as Escape does.
    pub fn set_pencil_eraser(&mut self, on: bool) {
        if self.pencil.eraser_mode != on {
            self.pencil_reset();
            self.pencil.eraser_mode = on;
        }
    }

    /// Whether the Eraser button is on.
    #[must_use]
    pub const fn pencil_eraser(&self) -> bool {
        self.pencil.eraser_mode
    }

    fn pencil_sample(&mut self, sample: &PenSample) {
        let point = self.screen_to_document(sample.x.0, sample.y.0);
        self.pointer_position = Some(point);
        self.pencil.eraser_end = sample.end == PenEnd::Eraser;
        let mut settings = self.pencil.settings;
        // The rope in document mm at this zoom; a stroke keeps the one of its first sample.
        settings.rope = Length::from_mm(self.pencil.stabiliser_px / self.view().scale());
        match self.pencil.tool.sample(point, sample, &settings) {
            PencilOutcome::Hover(end) => self.erase_hover(end == PenEnd::Eraser, point),
            PencilOutcome::Started | PencilOutcome::EraseStarted => {
                self.pencil.strokes += 1;
                // A hidden or locked target layer starts nothing and says so (`0050` crit. 23).
                if self.refuse_drawing_into_layer() {
                    self.pencil.tool.escape();
                    self.pencil.erase_hits.clear();
                } else if sample.end == PenEnd::Eraser {
                    self.erase_contact(&[point]);
                } else {
                    self.pencil.tap_at = Some(point);
                    self.pencil_begin_edit(point);
                }
            }
            PencilOutcome::Moved => {
                self.pencil_decide_join(point);
                if let Some(path) = self.pencil.tool.eraser_path() {
                    let tail = path[path.len().saturating_sub(2)..].to_vec();
                    self.erase_contact(&tail);
                }
            }
            PencilOutcome::Finished(mut stroke) => {
                self.pencil.last_had_pressure = Some(stroke.has_pressure());
                self.pencil_decide_join(point);
                self.commit_pencil(&mut stroke);
                self.pencil.edit = None;
            }
            PencilOutcome::Erased(path) => self.erase_lift(&path),
            PencilOutcome::TooShort => {
                self.erase_clear();
                self.pencil.edit = None;
                if let Some(&first) = self.pencil.tap_at.as_ref() {
                    self.pencil_tap(first);
                }
            }
            PencilOutcome::Ignored => {
                self.erase_clear();
                self.pencil.edit = None;
            }
        }
    }

    /// Escape during a stroke or an erase: dropped, nothing written (criterion 15).
    pub(super) fn pencil_escape(&mut self) -> bool {
        self.erase_clear();
        self.pencil.edit = None;
        self.pencil.tool.escape()
    }

    /// Leaving the Pencil, or a cancelled pointer: nothing in progress stays.
    pub(super) fn pencil_reset(&mut self) {
        self.pencil.tool.reset();
        self.erase_clear();
        self.pencil.edit = None;
        self.pencil.erase_hits.clear();
        self.pencil.eraser_end = false;
    }

    /// The objects the eraser end would delete or has touched, for their hover boxes.
    pub(super) fn pencil_erase_hits(&self) -> &[NodeId] {
        &self.pencil.erase_hits
    }

    /// Whether a Pencil contact is in progress.
    pub(super) fn pencil_in_contact(&self) -> bool {
        self.pencil.tool.in_contact()
    }

    /// The cursor over the canvas with the Pencil: the eraser cursor for the eraser end.
    pub(super) fn pencil_cursor(&self) -> &'static str {
        if self.pencil.eraser_end && self.pencil.options.erase_segment {
            "pencil-eraser-segment"
        } else if self.pencil.eraser_end {
            "pencil-eraser"
        } else {
            "crosshair"
        }
    }

    /// The preview of the stroke in progress: the live fit's chunks as the hollow outline (or the
    /// centre line without pressure), the final chunks' triangles kept per view, and the rope
    /// (slice 1 criterion 10, slice 3 criteria 7, 8).
    pub(super) fn pencil_preview_list(&self, view: ViewTransform) -> DrawList {
        let (mut list, cue) = self.pencil_cue_lists(view);
        list.extend(self.pencil_stroke_list(view));
        list.extend(cue);
        for band in &self.pencil.erase.bands {
            list.extend(curvyo_render_core::build_segment_band(band, view));
        }
        list
    }

    /// The stroke in progress and its rope.
    fn pencil_stroke_list(&self, view: ViewTransform) -> DrawList {
        let Some(stroke) = self.pencil.tool.stroke() else {
            return DrawList::default();
        };
        let live = stroke.live();
        let uniform = stroke.source() == WidthSource::Uniform;
        let step = Length::from_mm(PREVIEW_STEP_PX / view.scale());
        let samples = |chunk: &curvyo_geometry_core::ChunkView<'_>| {
            let mut samples = chunk.samples(step);
            if uniform {
                for sample in &mut samples {
                    sample.1 = None;
                }
            }
            samples
        };
        let chunks = live.chunks();
        let finals = live.final_count();
        let mut cache = self.pencil.preview.borrow_mut();
        let key = Some((self.pencil.strokes, live.revision(), uniform, view));
        if cache.key != key {
            cache.key = key;
            cache.chunks.clear();
        }
        for (k, chunk) in chunks
            .iter()
            .enumerate()
            .take(finals)
            .skip(cache.chunks.len())
        {
            cache.chunks.push(curvyo_render_core::build_pencil_chunk(
                &samples(chunk),
                k == 0,
                view,
            ));
        }
        let mut fresh: Vec<PencilChunkDraw> = Vec::new();
        if let Some(open) = chunks.get(finals) {
            fresh.push(curvyo_render_core::build_pencil_chunk(
                &samples(open),
                finals == 0,
                view,
            ));
        }
        if let Some(last) = chunks.last() {
            fresh.push(curvyo_render_core::build_pencil_end_cap(
                &samples(last),
                view,
            ));
        }
        let mut list = DrawList::default();
        for draw in cache.chunks.iter().chain(&fresh) {
            list.extend(draw.casing.clone());
        }
        for draw in cache.chunks.iter().chain(&fresh) {
            list.extend(draw.line.clone());
        }
        if let Some((tip, pen)) = self.pencil_rope() {
            let apart = (tip.x - pen.x).hypot(tip.y - pen.y) * view.scale();
            if apart > ROPE_SHOWN_PX {
                list.extend(curvyo_render_core::build_pencil_rope(tip, pen, view));
            }
        }
        list
    }

    /// The Stabiliser's tip and the pen's position while a stroke runs and they differ (criterion
    /// 7), in document mm.
    #[must_use]
    pub fn pencil_rope(&self) -> Option<(Point, Point)> {
        self.pencil.tool.stroke()?.rope()
    }

    /// Whether "Edit selected path" is on (criterion 13).
    #[must_use]
    pub const fn pencil_edit_selected(&self) -> bool {
        !self.pencil.options.edit_off
    }

    /// Turns "Edit selected path" on or off; from the next stroke.
    pub fn set_pencil_edit_selected(&mut self, on: bool) {
        self.pencil.options.edit_off = !on;
    }

    /// Whether Erase is Segment (criterion 25; Object by default).
    #[must_use]
    pub const fn pencil_erase_segment(&self) -> bool {
        self.pencil.options.erase_segment
    }

    /// Erase: Segment (`true`) or Object; ends an erase in progress as Escape does.
    pub fn set_pencil_erase_segment(&mut self, segment: bool) {
        if self.pencil.options.erase_segment != segment {
            self.pencil_reset();
            self.pencil.options.erase_segment = segment;
        }
    }

    /// The Stabiliser in screen px (0 off).
    #[must_use]
    pub const fn pencil_stabiliser(&self) -> f64 {
        self.pencil.stabiliser_px
    }

    /// Sets the Stabiliser in screen px, 0 to 100 (clamped); from the next stroke. Not a number
    /// is refused.
    pub fn set_pencil_stabiliser(&mut self, px: f64) -> bool {
        if !px.is_finite() {
            return false;
        }
        self.pencil.stabiliser_px = px.clamp(0.0, MAX_STABILISER_PX);
        true
    }

    /// The Pencil's settings.
    #[must_use]
    pub const fn pencil_settings(&self) -> PencilSettings {
        self.pencil.settings
    }

    /// Sets Smoothing as the fit accuracy (Smoothing percent / 100 mm, criterion 9); from the
    /// next stroke. A negative or not-a-number value is refused.
    pub fn set_pencil_smoothing(&mut self, accuracy: Length) -> bool {
        let mm = accuracy.as_mm();
        if !mm.is_finite() || mm < 0.0 {
            return false;
        }
        self.pencil.settings.smoothing = accuracy;
        true
    }

    /// Turns "Simulate pressure" on or off.
    pub fn set_pencil_simulate(&mut self, on: bool) {
        self.pencil.settings.simulate = on;
    }

    /// Sets Min (Max is raised to it if below).
    pub fn set_pencil_min(&mut self, width: Length) {
        self.pencil.settings.widths.set_min(width);
    }

    /// Sets Max (raised to Min if below it).
    pub fn set_pencil_max(&mut self, width: Length) {
        self.pencil.settings.widths.set_max(width);
    }

    /// Sets the pressure curve.
    pub fn set_pencil_curve(&mut self, curve: PressureCurve) {
        self.pencil.settings.curve = curve;
    }

    /// Whether the last finished stroke had pen pressure, `None` before the first.
    #[must_use]
    pub const fn pencil_last_had_pressure(&self) -> Option<bool> {
        self.pencil.last_had_pressure
    }
}
