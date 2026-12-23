//! Places the Continue job's reference markers on the active page
//! (`specs/x0k2-continue-job` adrs X11 note, ux-notes 6): one or two registration marks at work
//! positions the connector sent, with the labels the host draws as text. View only: never
//! artwork, never hit, never exported.

use curvyo_document_core::Point;
use curvyo_render_core::{DrawList, job_reference_marker};
use serde::Serialize;

use super::super::Session;

/// How far right of and above the marker's centre a label's lower-left corner lies, in screen px
/// (ux-notes 6: it clears the entry ring and its casing).
const LABEL_OFFSET_PX: f64 = 10.0;

/// One marker: where it stands in document mm and whether its confirm is the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Marker {
    at: Point,
    next: bool,
}

/// The markers of the flow, none while no reference step is open.
#[derive(Debug, Default)]
pub(in crate::session) struct Markers(Vec<Marker>);

/// The text beside a marker, a screen anchor in CSS px that the host draws (the
/// `print_and_cut_labels` pattern).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobReferenceLabel {
    /// "Reference point" for one marker, "Reference 1" and "Reference 2" for two.
    pub text: String,
    /// The lower-left corner of the text, screen CSS px.
    pub x: f64,
    /// The lower-left corner of the text, screen CSS px.
    pub y: f64,
    /// Whether its confirm is the next one: the host draws it in the accent.
    pub next: bool,
}

impl Session {
    /// Shows a marker at each work position of `work_xy` (at most two), `next` the index whose
    /// confirm is waited for; whether every one was placed. A page that cannot place a point
    /// (another machine, Start is Head position) shows none.
    pub fn set_job_reference_markers(&mut self, work_xy: &[[f64; 2]], next: Option<usize>) -> bool {
        let placed: Option<Vec<Marker>> = work_xy
            .iter()
            .take(2)
            .enumerate()
            .map(|(i, [x, y])| {
                self.job_point_place(*x, *y).map(|at| Marker {
                    at,
                    next: next == Some(i),
                })
            })
            .collect();
        match placed {
            Some(markers) if !markers.is_empty() => {
                self.output.job_reference_markers = Markers(markers);
                true
            }
            _ => {
                self.output.job_reference_markers.0.clear();
                false
            }
        }
    }

    /// The markers leave. Whether any was shown.
    pub fn clear_job_reference_markers(&mut self) -> bool {
        let shown = !self.output.job_reference_markers.0.is_empty();
        self.output.job_reference_markers.0.clear();
        shown
    }

    /// The labels of the shown markers in screen CSS px.
    #[must_use]
    pub fn job_reference_marker_labels(&self) -> Vec<JobReferenceLabel> {
        let markers = &self.output.job_reference_markers.0;
        let view = self.view();
        markers
            .iter()
            .enumerate()
            .map(|(i, marker)| {
                let (x, y) = view.document_to_screen(marker.at);
                JobReferenceLabel {
                    text: if markers.len() == 1 {
                        "Reference point".to_owned()
                    } else {
                        format!("Reference {}", i + 1)
                    },
                    x: x + LABEL_OFFSET_PX,
                    y: y - LABEL_OFFSET_PX,
                    next: marker.next,
                }
            })
            .collect()
    }

    /// The markers' draw list in `view`, `None` while none shows.
    pub(in crate::session) fn job_reference_marker_overlay(
        &self,
        view: curvyo_document_core::ViewTransform,
    ) -> Option<DrawList> {
        let mut list: Option<DrawList> = None;
        for marker in &self.output.job_reference_markers.0 {
            let drawn = job_reference_marker(marker.at, view, marker.next);
            match list.as_mut() {
                Some(list) => list.extend(drawn),
                None => list = Some(drawn),
            }
        }
        list
    }
}
