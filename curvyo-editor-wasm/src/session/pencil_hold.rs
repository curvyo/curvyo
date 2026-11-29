//! Hold-to-snap in the session (`specs/0158-pen-display` slice 5 criteria 15 to 19; ADR 0095
//! amendment H3, UX notes 14.3): the Hold setting, the stroke's `HoldWatch` fed by samples and
//! by the host's frame clock, the one recogniser run per stillness, and the preview it shows.

use std::time::Duration;

use curvyo_document_core::{Length, Point, ViewTransform};
use curvyo_geometry_core::{DrawnShape, recognise_timed_stroke};
use curvyo_render_core::DrawList;
use curvyo_ui_core::{
    BuiltShape, HOLD_RADIUS_PX, HoldStep, HoldWatch, PencilStroke, StrokeStart, build_shape,
};

use super::Session;

/// The Hold time at start: 0.5 s (criterion 15).
const DEFAULT_HOLD: Duration = Duration::from_millis(500);
/// The longest Hold time, seconds (criterion 15).
const MAX_HOLD_SECONDS: f64 = 2.0;
/// Hold is set in steps of 0.1 s (criterion 15).
const HOLD_STEPS_PER_SECOND: f64 = 10.0;
/// The raw stroke's preview strength while a shape preview or a scribble shows (UX notes 14.3).
pub(super) const DIMMED_STROKE: f64 = 0.35;

/// The hold of this window: its setting and the stroke in progress's watch.
#[derive(Debug, Clone)]
pub(super) struct HoldState {
    /// The Hold time; zero is off.
    time: Duration,
    watch: Option<HoldWatch>,
    /// What the recogniser said for the current stillness.
    checked: Option<DrawnShape>,
    /// The shape the stroke becomes at the lift while the preview shows.
    pub(super) preview: Option<DrawnShape>,
    /// The last frame time the host reported: the frame that delivers a stroke's first sample.
    pub(super) last_frame: Option<f64>,
}

impl Default for HoldState {
    fn default() -> Self {
        Self {
            time: DEFAULT_HOLD,
            watch: None,
            checked: None,
            preview: None,
            last_frame: None,
        }
    }
}

impl HoldState {
    /// Forgets the stroke's hold (a lift, Escape, a reset).
    pub(super) fn clear(&mut self) {
        self.watch = None;
        self.checked = None;
        self.preview = None;
    }
}

impl Session {
    /// The Hold time in seconds (criterion 15).
    #[must_use]
    pub fn pencil_hold(&self) -> f64 {
        self.pencil.hold.time.as_secs_f64()
    }

    /// Sets the Hold time in seconds, rounded to 0.1 and clamped to 0 to 2; from the next stroke.
    /// Not a number is refused.
    pub fn set_pencil_hold(&mut self, seconds: f64) -> bool {
        if !seconds.is_finite() {
            return false;
        }
        let tenths = (seconds.clamp(0.0, MAX_HOLD_SECONDS) * HOLD_STEPS_PER_SECOND).round();
        self.pencil.hold.time = Duration::from_secs_f64(tenths / HOLD_STEPS_PER_SECOND);
        true
    }

    /// The host's animation frame at `time_ms`, called before the frame's samples while the pen
    /// is down or samples arrive: it advances the hold's frame clock only (criterion 18).
    pub fn pen_frame(&mut self, time_ms: f64) {
        if !time_ms.is_finite() {
            return;
        }
        self.pencil.hold.last_frame = Some(time_ms);
        if let Some(watch) = self.pencil.hold.watch.as_mut() {
            let step = watch.frame(time_ms);
            self.hold_step(step);
        }
        self.handwriting_tick();
    }

    /// The kind of the shape preview that shows (`line`, `circle`, ...), `None` without one.
    #[must_use]
    pub fn pencil_shape_kind(&self) -> Option<&'static str> {
        self.pencil.hold.preview.map(|shape| shape.kind_name())
    }

    /// A stroke started: its watch with r at this zoom and the Hold time of now.
    pub(super) fn hold_start(&mut self) {
        let radius = Length::from_mm(HOLD_RADIUS_PX / self.view().scale());
        self.pencil.hold.clear();
        let mut watch = HoldWatch::new(radius, self.pencil.hold.time);
        if let Some(frame) = self.pencil.hold.last_frame {
            let _ = watch.frame(frame);
        }
        self.pencil.hold.watch = Some(watch);
    }

    /// A sample of the stroke in progress at `time_ms`: the tip as it is now.
    pub(super) fn hold_sample(&mut self, time_ms: f64) {
        let Some(tip) = self
            .pencil
            .tool
            .stroke()
            .and_then(curvyo_ui_core::PencilStroke::tip)
        else {
            return;
        };
        if let Some(watch) = self.pencil.hold.watch.as_mut() {
            let step = watch.tip(tip, time_ms);
            self.hold_step(step);
        }
    }

    fn hold_step(&mut self, step: HoldStep) {
        match step {
            HoldStep::None => {}
            HoldStep::Check => {
                let shape = self.hold_recognise();
                self.pencil.hold.checked = shape;
                let next = self
                    .pencil
                    .hold
                    .watch
                    .as_mut()
                    .map_or(HoldStep::None, |w| w.checked(shape.is_some()));
                if next == HoldStep::Show {
                    self.pencil.hold.preview = shape;
                }
            }
            HoldStep::Show => self.pencil.hold.preview = self.pencil.hold.checked,
            HoldStep::Cancel => {
                self.pencil.hold.preview = None;
                self.pencil.hold.checked = None;
            }
        }
    }

    /// The recogniser on the stroke so far, for a Round stroke that does not continue the edit
    /// target (criteria 9, 16).
    fn hold_recognise(&self) -> Option<DrawnShape> {
        let stroke = self.pencil.tool.stroke()?;
        let continues = self
            .pencil
            .edit
            .as_ref()
            .is_some_and(|edit| matches!(edit.start, StrokeStart::Continue { .. }));
        if continues || stroke.settings().brush.is_outline() {
            return None;
        }
        let (tips, times) = self.shape_tips(stroke);
        recognise_timed_stroke(&tips, &times)
    }

    /// The tips the recogniser takes from `stroke` and their pen samples' own times: without the
    /// dwell at its end, the resting pen's jitter collapsed to where the stillness began
    /// (criteria 16, 20).
    pub(super) fn shape_tips(&self, stroke: &PencilStroke) -> (Vec<Point>, Vec<f64>) {
        let (tips, mut times) = (stroke.recognition_tips(), stroke.recognition_times());
        let tips = match self.pencil.hold.watch.as_ref() {
            Some(watch) => watch.without_dwell(&tips),
            None => tips,
        };
        // The dwell is cut from the end, so the times keep the same first tips.
        times.truncate(tips.len());
        (tips, times)
    }

    /// The dwell ring and the shape preview over the dimmed stroke (UX notes 14.3); `stroke` is the
    /// stroke's own preview.
    pub(super) fn hold_lists(&self, mut stroke: DrawList, view: ViewTransform) -> DrawList {
        let hold = &self.pencil.hold;
        let scribble = &self.pencil.scribble;
        if scribble.qualifies && !scribble.hits.is_empty() {
            curvyo_render_core::dim_draw_list(&mut stroke, DIMMED_STROKE);
            return stroke;
        }
        let Some(shape) = hold.preview else {
            let ring = hold
                .watch
                .as_ref()
                .and_then(|w| w.ring_share().zip(w.anchor()));
            if let Some((share, at)) = ring {
                stroke.extend(curvyo_render_core::build_hold_ring(at, share, view));
            }
            return stroke;
        };
        curvyo_render_core::dim_draw_list(&mut stroke, DIMMED_STROKE);
        match build_shape(&shape) {
            Some(BuiltShape::Primitive { shape, rotation }) => {
                stroke.extend(curvyo_render_core::build_shape_live_preview(
                    &shape, rotation, view,
                ));
            }
            Some(BuiltShape::Line { from, to }) => {
                let cue = curvyo_render_core::PencilCue {
                    connectors: vec![(from, to)],
                    ..curvyo_render_core::PencilCue::default()
                };
                stroke.extend(curvyo_render_core::build_pencil_cue(&cue, view));
            }
            None => {}
        }
        stroke
    }
}
