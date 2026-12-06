//! Handwriting to text in the session (`specs/0158-pen-display` slice 6; ADR 0095 W1, W4, W6,
//! W7): the mode flag, the ink set's trigger, the one reading job and the step it writes.

use curvyo_document_core::{Length, NodeId, PathSnapshot, Point, TextLayoutValues};
use curvyo_ui_core::handwriting::{
    Countdown, InkSet, InkStroke, Lift, PEN_WIDTH, WrittenLine, group_lines, line_is_read,
    paddle_crop, render_line, text_origin, text_size,
};
use curvyo_ui_core::{PenEnd, PenPhase, PenSample, ScreenPx};
use kurbo::{BezPath, PathEl, Vec2};
use serde_json::Value;
use vectrace::ocr::{LINE_HEIGHT, LineCrop};

use super::{Session, Tool};

/// The commit label of a conversion ("Handwriting to text" in the history).
pub(super) const HANDWRITING_LABEL: &str = "handwriting_to_text";
/// The notice of a conversion that read no line (criterion 14).
pub(super) const UNREADABLE_NOTICE: &str =
    "Could not read the handwriting. The strokes stay as drawn.";
/// The notice of a reader that did not start (criterion 15).
pub(super) const READER_FAILED_NOTICE: &str =
    "The handwriting reader did not start. The strokes stay as drawn.";
/// The default pause, ms (criterion 1).
const DEFAULT_PAUSE_MS: f64 = 1500.0;
/// The longest pause, ms.
const MAX_PAUSE_MS: f64 = 5000.0;
/// Centre lines are flattened within this, mm (ADR 0095 W2).
const FLATTEN_MM: f64 = 0.01;

/// One reading job: the strokes it read as they were, their lines, and the crops until the host
/// takes them.
#[derive(Debug)]
struct Job {
    id: u32,
    entries: Vec<InkStroke>,
    centres: Vec<Vec<Point>>,
    lines: Vec<WrittenLine>,
    crops: Option<Vec<LineCrop>>,
}

/// The Handwriting mode of one window, never in the document.
#[derive(Debug)]
pub(super) struct WriteState {
    /// The mode is on (the Pencil writes ink).
    pub(super) on: bool,
    pause_ms: f64,
    ink: InkSet,
    job: Option<Job>,
    jobs: u32,
    last_sample_ms: Option<f64>,
    /// The strokes the last conversion took, for its undo (criterion 12).
    converted: Vec<InkStroke>,
    /// A conversion here starts text edit mode on its result (the main window, criterion 11).
    pub(super) edits: bool,
    /// Text edit mode was started by a conversion in this tool: its end returns to it.
    pub(super) resume: Option<Tool>,
    notice: Option<(&'static str, bool)>,
}

impl Default for WriteState {
    fn default() -> Self {
        Self {
            on: false,
            pause_ms: DEFAULT_PAUSE_MS,
            ink: InkSet::default(),
            job: None,
            jobs: 0,
            last_sample_ms: None,
            converted: Vec::new(),
            edits: false,
            resume: None,
            notice: None,
        }
    }
}

/// The centre lines of `strokes`.
fn ink_centres(strokes: &[InkStroke]) -> Vec<Vec<Point>> {
    strokes.iter().map(|s| centre_points(&s.snapshot)).collect()
}

/// The centre line of `path` flattened to points per subpath, in document mm.
fn centre_points(path: &PathSnapshot) -> Vec<Point> {
    let mut bez = BezPath::new();
    for sub in path.subpaths() {
        let at = |a: &curvyo_document_core::AnchorSnapshot| kurbo::Point::new(a.point.x, a.point.y);
        let Some(first) = sub.anchors.first() else {
            continue;
        };
        bez.move_to(at(first));
        for w in sub.anchors.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            bez.curve_to(
                at(a) + Vec2::new(a.handle_out.x, a.handle_out.y),
                at(b) + Vec2::new(b.handle_in.x, b.handle_in.y),
                at(b),
            );
        }
    }
    let mut out = Vec::new();
    kurbo::flatten(bez.iter(), FLATTEN_MM, |el| {
        if let PathEl::MoveTo(p) | PathEl::LineTo(p) = el {
            out.push(Point::new(p.x, p.y));
        }
    });
    out
}

impl Session {
    /// Whether the Handwriting mode is on in this window.
    #[must_use]
    pub const fn pencil_write(&self) -> bool {
        self.pencil.write.on
    }

    /// Turns the Handwriting mode on or off; off releases the ink (criterion 4). A stroke in
    /// progress ends as Escape ends it.
    pub fn set_pencil_write(&mut self, on: bool) {
        if self.pencil.write.on != on {
            self.pencil_reset();
            self.pencil.write.ink.clear();
            self.pencil.write.on = on;
        }
    }

    /// Whether a conversion here starts text edit mode on the text (the main window); the pen
    /// window leaves it selected only (criterion 11).
    pub fn set_handwriting_edits(&mut self, edits: bool) {
        self.pencil.write.edits = edits;
    }

    /// The Pause in seconds (0 is Off).
    #[must_use]
    pub fn handwriting_pause(&self) -> f64 {
        self.pencil.write.pause_ms / 1000.0
    }

    /// Sets the Pause in seconds, 0 to 5 in 0.5 steps (rounded, clamped); not a number is refused.
    pub fn set_handwriting_pause(&mut self, seconds: f64) -> bool {
        if !seconds.is_finite() {
            return false;
        }
        let steps = (seconds.clamp(0.0, MAX_PAUSE_MS / 1000.0) * 2.0).round() / 2.0;
        self.pencil.write.pause_ms = steps * 1000.0;
        true
    }

    /// Whether ink waits or a job runs: the host keeps reporting frames (ADR 0095 W6).
    #[must_use]
    pub fn handwriting_waiting(&self) -> bool {
        self.pencil.write.on
            && (!self.pencil.write.ink.is_empty() || self.pencil.write.job.is_some())
    }

    /// Whether ink waits to be converted (Convert is enabled).
    #[must_use]
    pub fn handwriting_has_ink(&self) -> bool {
        self.pencil.write.on && !self.pencil.write.ink.is_empty()
    }

    /// Whether a reading job runs (the busy cue, criterion 8).
    #[must_use]
    pub const fn handwriting_busy(&self) -> bool {
        self.pencil.write.job.is_some()
    }

    /// The ink strokes waiting, then those of the running job (drawn at half strength).
    #[must_use]
    pub fn handwriting_ink(&self) -> (Vec<NodeId>, Vec<NodeId>) {
        let write = &self.pencil.write;
        let waiting = write.ink.strokes().iter().map(|s| s.id).collect();
        let reading = write
            .job
            .as_ref()
            .map(|j| j.entries.iter().map(|s| s.id).collect())
            .unwrap_or_default();
        (waiting, reading)
    }

    /// The fill of the countdown ring (0 to 1), `None` while it does not show (criterion 4).
    #[must_use]
    pub fn handwriting_ring(&self) -> Option<f64> {
        if self.pencil_in_contact() {
            return None;
        }
        match self.handwriting_countdown() {
            Countdown::Ring(fill) => Some(fill),
            Countdown::Due | Countdown::Quiet => None,
        }
    }

    /// The line guides of the waiting ink: per line the baseline and the cap line, each from the
    /// line's left ink edge to 0.5 H past its right edge (criterion 3).
    #[must_use]
    pub fn handwriting_guides(&self) -> Vec<[Point; 4]> {
        let centres = ink_centres(self.pencil.write.ink.strokes());
        group_lines(&centres)
            .iter()
            .map(|line| guide_of(line, &centres))
            .collect()
    }

    /// Takes the notice to show: the text and whether it is assertive.
    pub fn take_handwriting_notice(&mut self) -> Option<(&'static str, bool)> {
        self.pencil.write.notice.take()
    }

    /// Escape with ink waiting and no stroke in progress: the ink is released (criterion 4).
    pub(super) fn handwriting_release(&mut self) -> bool {
        let had = self.pencil.write.on && !self.pencil.write.ink.is_empty();
        self.pencil.write.ink.clear();
        had
    }

    /// The tip's sample time of this frame (the sample clock of ADR 0095 H3).
    pub(super) fn handwriting_sample_time(&mut self, time_ms: f64) {
        if time_ms.is_finite() {
            self.pencil.write.last_sample_ms = Some(time_ms);
        }
    }

    /// A finished stroke written as the new path `id` at `lift_ms`: it joins the ink set.
    pub(super) fn handwriting_stroke(&mut self, id: NodeId, lift_ms: f64) {
        let Some(snapshot) = self.document.path(id) else {
            return;
        };
        let lift = Lift {
            sample_ms: lift_ms,
            frame_ms: self.pencil.hold.last_frame,
        };
        self.pencil.write.ink.add(InkStroke { id, snapshot }, lift);
    }

    /// Converts the waiting ink now (Convert, Enter, criterion 4); whether a job started.
    pub fn handwriting_convert(&mut self) -> bool {
        if !self.pencil.write.on || self.pencil.write.job.is_some() {
            return false;
        }
        self.drop_changed_ink();
        self.start_job()
    }

    /// Runs the trigger at the clocks' latest times: drops ink that changed and starts the job
    /// when the pause is over.
    pub(super) fn handwriting_tick(&mut self) {
        if !self.pencil.write.on || self.pencil_in_contact() {
            return;
        }
        self.drop_changed_ink();
        if self.pencil.write.job.is_none() && self.handwriting_countdown() == Countdown::Due {
            self.start_job();
        }
    }

    fn handwriting_countdown(&self) -> Countdown {
        let write = &self.pencil.write;
        write.ink.countdown(
            write.last_sample_ms,
            self.pencil.hold.last_frame,
            write.pause_ms,
        )
    }

    /// Keeps the ink strokes the document still holds as written (an erased one arms the
    /// trigger, criterion 12).
    fn drop_changed_ink(&mut self) {
        let lift = Lift {
            sample_ms: self.pencil.write.last_sample_ms.unwrap_or(0.0),
            frame_ms: self.pencil.hold.last_frame,
        };
        let document = &self.document;
        self.pencil.write.ink.retain(
            |s| document.path(s.id).is_some_and(|p| p == s.snapshot),
            lift,
        );
    }

    /// Groups and renders the ink into a job; the ink set empties (ADR 0095 W6).
    fn start_job(&mut self) -> bool {
        if self.pencil.write.ink.is_empty() {
            return false;
        }
        let entries = self.pencil.write.ink.take();
        let centres = ink_centres(&entries);
        let lines = group_lines(&centres);
        let crops: Vec<LineCrop> = lines
            .iter()
            .filter_map(|line| render_line(line, &centres, LINE_HEIGHT, PEN_WIDTH))
            .map(|grey| paddle_crop(&grey))
            .collect();
        if crops.len() != lines.len() {
            self.pencil.write.notice = Some((UNREADABLE_NOTICE, false));
            return false;
        }
        self.pencil.write.jobs += 1;
        self.pencil.write.job = Some(Job {
            id: self.pencil.write.jobs,
            entries,
            centres,
            lines,
            crops: Some(crops),
        });
        true
    }

    /// The running job's crops for the reading pool, once: its id, the crops' JSON and their
    /// samples (`ocr_pool_glue::crops_wire`).
    pub fn handwriting_job(&mut self) -> Option<(u32, String, Vec<f32>)> {
        let job = self.pencil.write.job.as_mut()?;
        let crops = job.crops.take()?;
        let (json, samples) = crate::ocr_pool_glue::crops_wire(&crops);
        Some((job.id, json, samples))
    }

    /// The pool could not read job `id` (criterion 15): the job ends, nothing is written.
    pub fn handwriting_failed(&mut self, id: u32) {
        if self.pencil.write.job.as_ref().is_some_and(|j| j.id == id) {
            self.pencil.write.job = None;
            self.pencil.write.notice = Some((READER_FAILED_NOTICE, true));
            self.handwriting_tick();
        }
    }

    /// The pool's reads of job `id` (a JSON array, one entry per line, `null` where nothing was
    /// read): writes the step when the job is current and every stroke is unchanged; whether a
    /// text was written.
    pub fn handwriting_result(&mut self, id: u32, reads: &str) -> bool {
        if self.pencil.write.job.as_ref().is_none_or(|j| j.id != id) {
            return false;
        }
        let Some(job) = self.pencil.write.job.take() else {
            return false;
        };
        let unchanged = job
            .entries
            .iter()
            .all(|s| self.document.path(s.id).is_some_and(|p| p == s.snapshot));
        let written = unchanged && self.write_reads(&job, reads);
        self.handwriting_tick();
        written
    }

    /// The read lines of `job` as one text in one step (ADR 0095 W7).
    fn write_reads(&mut self, job: &Job, reads: &str) -> bool {
        let reads: Vec<Option<String>> = serde_json::from_str::<Vec<Value>>(reads)
            .unwrap_or_default()
            .iter()
            .map(read_text)
            .collect();
        let read: Vec<(&WrittenLine, &str)> = job
            .lines
            .iter()
            .zip(&reads)
            .filter_map(|(line, text)| Some((line, text.as_deref()?)))
            .collect();
        if read.is_empty() {
            self.pencil.write.notice = Some((UNREADABLE_NOTICE, false));
            return false;
        }
        let Some(written) = self.place_text(&read, &job.centres) else {
            return false;
        };
        let gone: Vec<NodeId> = read
            .iter()
            .flat_map(|(line, _)| {
                line.strokes
                    .iter()
                    .filter(|i| !line.kept.contains(i))
                    .map(|&i| job.entries[i].id)
            })
            .collect();
        let Some(text) = self.write_text(&written, &gone) else {
            return false;
        };
        self.pencil.write.converted = job
            .entries
            .iter()
            .filter(|s| gone.contains(&s.id))
            .cloned()
            .collect();
        self.selection.select_single(text);
        if self.pencil.write.edits {
            let tool = self.tool;
            self.edit_text_at(text, None);
            self.pencil.write.resume = Some(tool);
        }
        true
    }

    /// The text's string, font, size and placement from the read lines; `None` while no face is
    /// loaded.
    fn place_text(&self, read: &[(&WrittenLine, &str)], centres: &[Vec<Point>]) -> Option<NewText> {
        let font = self.next_text_font()?;
        let face = self.face_of(&font)?;
        let string = read.iter().map(|(_, t)| *t).collect::<Vec<_>>().join("\n");
        let x_to_cap = x_to_cap(face);
        let heights: Vec<(Length, &str)> = read.iter().map(|(l, t)| (l.h, *t)).collect();
        let size = text_size(&heights, x_to_cap)?;
        let first = read[0].0;
        let left = first
            .strokes
            .iter()
            .flat_map(|&i| centres[i].iter().map(|p| p.x))
            .fold(f64::INFINITY, f64::min);
        let bearing = first_bearing(face, &string, size);
        let origin = text_origin(first, left, bearing);
        Some(NewText {
            string,
            font,
            size,
            placement: curvyo_document_core::Affine::translation(curvyo_document_core::Vec2::new(
                origin.x, origin.y,
            )),
        })
    }

    /// Deletes `gone` and creates `text` in one step "Handwriting to text", the text in the
    /// strokes' machine operations.
    fn write_text(&mut self, text: &NewText, gone: &[NodeId]) -> Option<NodeId> {
        let memberships = self.operation_memberships(gone);
        let layout = TextLayoutValues {
            align: self.text.next_align,
            ..TextLayoutValues::default()
        };
        self.recording_unguarded(|this| {
            this.document.batch(HANDWRITING_LABEL, |doc| {
                doc.delete_objects(gone).ok()?;
                let id = doc
                    .create_text_styled(
                        &text.string,
                        &text.font,
                        text.size,
                        text.placement,
                        &layout,
                        &curvyo_document_core::TextChars::default(),
                        &super::text::new_text_style(&text.font),
                    )
                    .ok()?;
                for (operation, _) in &memberships {
                    doc.set_operation_members(*operation, &[vec![id]], true)
                        .ok()?;
                }
                Some(id)
            })
        })
    }

    /// Whether a press at `point` lands beside the text a conversion put in edit mode, so that
    /// it ends the edit and writes ink (criterion 11).
    #[must_use]
    pub fn handwriting_press_ends_edit(&self, point: Point) -> bool {
        self.pencil.write.on
            && self.pencil.write.resume.is_some()
            && self.text_editing()
            && self.caret_in_edited(point).is_none()
    }

    /// A press beside the text a conversion put in edit mode that reached the Text tool's
    /// pointer route: it ends the edit and starts the ink stroke at the press point, as a
    /// pen-down through the pen samples does (criterion 11); whether it did.
    pub(super) fn handwriting_press_beside(&mut self, point: Point) -> bool {
        if !self.handwriting_press_ends_edit(point) {
            return false;
        }
        self.finish_text_edit_inner();
        if self.pencil_feeds() {
            let (x, y) = self.view().document_to_screen(point);
            let sample = PenSample {
                x: ScreenPx(x),
                y: ScreenPx(y),
                pressure: None,
                tilt: None,
                end: PenEnd::Tip,
                phase: PenPhase::Contact,
                barrel: 0,
                time_ms: self.pencil.write.last_sample_ms.unwrap_or(0.0),
            };
            self.pencil_sample(&sample);
        }
        true
    }

    /// After an undo of a conversion in the mode, its strokes are the ink set again, with the
    /// trigger disarmed; with the mode off they are selected (criterion 12).
    pub(super) fn handwriting_after_undo(&mut self, label: &str) {
        if label != HANDWRITING_LABEL {
            return;
        }
        let back: Vec<InkStroke> = self
            .pencil
            .write
            .converted
            .iter()
            .filter(|s| self.document.path(s.id).is_some_and(|p| p == s.snapshot))
            .cloned()
            .collect();
        if self.pencil.write.on {
            self.selection.clear();
            self.pencil.write.ink = InkSet::returned(back);
        } else {
            let ids: Vec<NodeId> = back.iter().map(|s| s.id).collect();
            self.selection.set(&ids);
        }
    }
}

/// The text a conversion creates.
struct NewText {
    string: String,
    font: curvyo_document_core::FontRef,
    size: Length,
    placement: curvyo_document_core::Affine,
}

/// The read text of one pool entry when it counts as read (criterion 14).
fn read_text(entry: &Value) -> Option<String> {
    let text = entry.get("text")?.as_str()?.trim().to_owned();
    let confidences: Vec<f64> = entry
        .get("confidence")?
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    // invariant: a character count, exact in f64.
    #[allow(clippy::cast_precision_loss)]
    let mean = confidences.iter().sum::<f64>() / confidences.len().max(1) as f64;
    line_is_read(&text, mean).then_some(text)
}

/// The face's x-height over its capital height, from its "x" (ADR 0095 W8); 0 when unknown.
fn x_to_cap(face: &curvyo_text_core::Face) -> f64 {
    let glyph = face.glyph_for('x');
    let cap = face.metrics().cap_height;
    if glyph == 0 || cap <= 0.0 {
        return 0.0;
    }
    face.outline(glyph).top().map_or(0.0, |top| top / cap)
}

/// The left bearing of the first glyph of `string` laid out at `size`, mm.
fn first_bearing(face: &curvyo_text_core::Face, string: &str, size: Length) -> Length {
    let options = curvyo_text_core::LayoutOptions::default();
    let bearing =
        curvyo_text_core::layout(face, string, curvyo_text_core::Mm(size.as_mm()), &options)
            .ok()
            .and_then(|laid| {
                let glyph = laid.lines.first()?.glyphs.first()?;
                let outline = face.outline(glyph.glyph);
                (!outline.path.elements().is_empty()).then(|| {
                    glyph.origin.x + kurbo::Shape::bounding_box(&outline.path).x0 * laid.mm_per_em
                })
            });
    Length::from_mm(bearing.unwrap_or(0.0))
}

/// A line's guide: its baseline and cap line from the left ink edge to 0.5 H past the right.
fn guide_of(line: &WrittenLine, centres: &[Vec<Point>]) -> [Point; 4] {
    let (cos, sin) = line.baseline.along();
    let o = line.baseline.origin;
    let h = line.h.as_mm();
    let right = line
        .strokes
        .iter()
        .flat_map(|&i| centres[i].iter())
        .map(|p| (p.x - o.x) * cos + (p.y - o.y) * sin)
        .fold(0.0, f64::max)
        + 0.5 * h;
    let at = |u: f64, up: f64| Point::new(o.x + u * cos + up * sin, o.y + u * sin - up * cos);
    [at(0.0, 0.0), at(right, 0.0), at(0.0, h), at(right, h)]
}

/// The ring stands this far right of the end of the last line's guide, screen px (UX 15.4).
const RING_OFFSET_PX: f64 = 16.0;
/// The busy cue turns once per this many ms (UX 15.5).
const BUSY_TURN_MS: f64 = 1000.0;
/// The ink of a running job is drawn at this strength (criterion 8).
const READING_STRENGTH: f64 = 0.5;

impl Session {
    /// The Handwriting mode's overlay: the waiting ink's guides, the ink of the set and of the
    /// running job, and the ring or the busy cue (UX notes 15.3 to 15.5).
    pub(super) fn handwriting_overlay(
        &self,
        view: curvyo_document_core::ViewTransform,
    ) -> curvyo_render_core::DrawList {
        let mut list = curvyo_render_core::DrawList::default();
        let write = &self.pencil.write;
        if !write.on {
            return list;
        }
        let guides = self.handwriting_guides();
        for guide in &guides {
            list.extend(curvyo_render_core::build_handwriting_guide(*guide, view));
        }
        let paths = |strokes: &[InkStroke]| -> Vec<PathSnapshot> {
            strokes
                .iter()
                .filter_map(|s| self.document.path(s.id))
                .collect()
        };
        if let Some(job) = &write.job {
            list.extend(curvyo_render_core::build_handwriting_ink(
                &paths(&job.entries),
                READING_STRENGTH,
                view,
            ));
        }
        list.extend(curvyo_render_core::build_handwriting_ink(
            &paths(write.ink.strokes()),
            1.0,
            view,
        ));
        let busy = write
            .job
            .as_ref()
            .map(|_| self.pencil.hold.last_frame.unwrap_or(0.0) / BUSY_TURN_MS);
        let ring = self.handwriting_ring();
        let place = guides.last().copied().or_else(|| {
            write
                .job
                .as_ref()
                .and_then(|j| j.lines.last().map(|l| guide_of(l, &j.centres)))
        });
        if let (Some([_, b1, _, c1]), true) = (place, ring.is_some() || busy.is_some()) {
            let centre = Point::new(
                f64::midpoint(b1.x, c1.x) + RING_OFFSET_PX / view.scale(),
                f64::midpoint(b1.y, c1.y),
            );
            list.extend(curvyo_render_core::build_handwriting_ring(
                centre,
                ring.unwrap_or(0.0),
                busy,
                view,
            ));
        }
        list
    }
}
