//! The CNC page's side of the reference marks: the job with its spots, then the row's view
//! (`specs/x0k2-continue-job` criterion 39, adrs X14; UX notes 18.2 to 18.4).

use std::cell::RefCell;
use std::sync::Arc;

use curvyo_cnc_core::{
    CncJob, FeedMmMin, JobOperation, NoMarks, REFERENCE_MARKS_FIELD, Site, WorkPoint,
    cutting_bounds, page_um_of, with_marks,
};
use curvyo_document_core::{
    Length, MOVE_REFERENCE_MARK_COMMIT_LABEL, REFERENCE_MARKS_OFF_COMMIT_LABEL,
    REFERENCE_MARKS_ON_COMMIT_LABEL,
};
use serde::Serialize;
use serde_json::json;

use super::super::Session;
use super::super::output::reference_marks_canvas::MarksOnCanvas;

/// A spot is never drawn smaller than this radius, in screen px: 8 px across (ux-notes 18.3).
const LEAST_DISC_RADIUS_PX: f64 = 4.0;
use super::CncPage;
use super::job::CncBuild;
use super::job_run::CncRun;

/// The last marked run: the run it was made from, the spots and the feed, and the result.
type Held = Option<(Arc<CncJob>, [WorkPoint; 2], FeedMmMin, Arc<CncRun>)>;

/// The marked run kept between two views while the job and the places hold.
#[derive(Debug, Default)]
pub(in crate::session) struct MarkedRun(RefCell<Held>);

/// What a page's marks came to: the switch, why none were made, where they are.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::session) struct MarksFacts {
    /// Whether the page's dialect carries marks at all (a dialect with Send).
    pub(in crate::session) carried: bool,
    /// The switch.
    pub(in crate::session) on: bool,
    /// Why the job makes none while the switch is on.
    pub(in crate::session) reason: Option<NoMarks>,
    /// The spots' centres in work mm when the job makes them.
    pub(in crate::session) centres: Option<[WorkPoint; 2]>,
}

/// The Reference marks row of the CNC page's Output group.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CncMarksView {
    /// Whether the switch is on.
    pub on: bool,
    /// Why the job makes no marks while the switch is on; the row stays on and enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    /// The two centres in page mm (page origin top-left) when the job makes marks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[[f64; 2]; 2]>,
}

impl Session {
    /// `run` with the reference spots of the page, when it makes them; the facts say why not.
    /// Export gets the moves only: it reads no time.
    pub(super) fn cnc_marked(
        &self,
        page: &CncPage,
        run: Arc<CncRun>,
        operations: &[JobOperation],
        source: CncBuild,
    ) -> (Arc<CncRun>, MarksFacts) {
        let carried = page.copy.values.output_format.can_send();
        let off = MarksFacts {
            carried,
            on: carried && page.reference_marks.on(),
            ..MarksFacts::default()
        };
        let Some(first) = run.job.runs.first().filter(|_| off.on) else {
            return (run, off);
        };
        let keep = self.cnc_keep_outs(page);
        let page_size = page.page.size;
        let site = Site {
            kind: first.tool.kind,
            radius: Length::from_mm(first.tool.radius_mm()),
            widest_radius: Length::from_mm(
                run.job
                    .runs
                    .iter()
                    .map(|r| r.tool.radius_mm())
                    .fold(0.0, f64::max),
            ),
            bounds: cutting_bounds(&run.job),
            region: page.stock.as_ref().map(|s| &s.region),
            keep_outs: &keep,
            page: (page_size.width, page_size.height),
        };
        let centres = match site.marks(page.reference_marks) {
            Ok(centres) => centres,
            Err(reason) => return (run, MarksFacts { reason, ..off }),
        };
        let plunge = operations
            .get(first.operation)
            .map_or(first.tool.plunge, |op| {
                op.settings.plunge.unwrap_or(op.tool.plunge)
            });
        let facts = MarksFacts {
            centres: Some(centres),
            ..off
        };
        let cache = &self.manufacturing.cnc.marked.0;
        if let Some((job, at, feed, held)) = cache.borrow().as_ref()
            && Arc::ptr_eq(job, &run.job)
            && *at == centres
            && *feed == plunge
            && (source == CncBuild::Export) == held.move_end.is_empty()
        {
            return (Arc::clone(held), facts);
        }
        let safe = page.copy.values.safe_height;
        let marked = with_marks(&run.job, centres, safe, plunge);
        if marked.marks.is_none() {
            // The job never rises to safe height by a rapid: no spot starts from a head that is down.
            return (run, off);
        }
        let made = Arc::new(match source {
            CncBuild::Cached => self.cnc_run(marked, page),
            CncBuild::Export => CncRun {
                job: Arc::new(marked),
                total: curvyo_connector_core::virtual_grbl::Seconds::default(),
                move_end: Arc::from([]),
                facts: Arc::default(),
            },
        });
        *cache.borrow_mut() = Some((Arc::clone(&run.job), centres, plunge, Arc::clone(&made)));
        (made, facts)
    }

    /// The switch of the active CNC page: on writes `{"on": true}` (both marks at their default
    /// places), off removes the register; one step "Reference marks on" or "Reference marks off".
    /// `false` when nothing changes or the dialect carries none.
    pub(in crate::session) fn set_cnc_reference_marks(&mut self, on: bool) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if !page.copy.values.output_format.can_send() || on == page.reference_marks.on() {
            return false;
        }
        let (value, label) = if on {
            (Some(json!({ "on": true })), REFERENCE_MARKS_ON_COMMIT_LABEL)
        } else {
            (None, REFERENCE_MARKS_OFF_COMMIT_LABEL)
        };
        self.recording_unguarded(|this| {
            this.document
                .set_process_register(page.id, REFERENCE_MARKS_FIELD, value.as_ref(), label)
                .unwrap_or(false)
        })
    }

    /// Drags mark `index` (0 or 1) to the page point `(x_mm, y_mm)` (page origin top-left): both
    /// places are stored, one step "Move reference mark". `false` without marks.
    pub(in crate::session) fn move_cnc_reference_mark(
        &mut self,
        index: u32,
        x_mm: f64,
        y_mm: f64,
    ) -> bool {
        let (Some(page), Ok(index), true) = (
            self.active_cnc(),
            usize::try_from(index),
            x_mm.is_finite() && y_mm.is_finite() && index < 2,
        ) else {
            return false;
        };
        let height = page.page.size.height.as_mm();
        let Some((centres, moved)) = self.cnc_mark_drop(&page, index, (x_mm, y_mm)) else {
            return false;
        };
        if moved == centres {
            return false;
        }
        let value = json!({
            "on": true,
            "at_um": moved.map(|c| {
                let p = page_um_of(c, height);
                [p.x, p.y]
            }),
        });
        self.recording_unguarded(|this| {
            this.document
                .set_process_register(
                    page.id,
                    REFERENCE_MARKS_FIELD,
                    Some(&value),
                    MOVE_REFERENCE_MARK_COMMIT_LABEL,
                )
                .unwrap_or(false)
        })
    }

    /// The marks as they are and as a drag of mark `index` to the page point `to` puts them.
    pub(in crate::session) fn cnc_mark_drop(
        &self,
        page: &CncPage,
        index: usize,
        to: (f64, f64),
    ) -> Option<([WorkPoint; 2], [WorkPoint; 2])> {
        let job = self.cnc_job(page, CncBuild::Cached);
        let centres = job.marks.centres?;
        let first = job.job.runs.first()?;
        let keep = self.cnc_keep_outs(page);
        let page_size = page.page.size;
        let site = Site {
            kind: first.tool.kind,
            radius: Length::from_mm(first.tool.radius_mm()),
            widest_radius: Length::from_mm(first.tool.radius_mm()),
            bounds: None,
            region: page.stock.as_ref().map(|s| &s.region),
            keep_outs: &keep,
            page: (page_size.width, page_size.height),
        };
        let to = WorkPoint::mm(to.0, page_size.height.as_mm() - to.1, 0.0);
        Some((centres, site.moved(centres, index, to)))
    }

    /// The spots of the active CNC page in canvas px, mark `held` standing where a pointer at
    /// `(x, y)` would drop it; `None` in the Toolpath view (they are moves there) or without marks.
    pub(in crate::session) fn cnc_reference_marks_canvas(
        &self,
        held: Option<(usize, f64, f64)>,
    ) -> Option<MarksOnCanvas> {
        let page = self.active_cnc().filter(|_| !self.toolpath_view_on())?;
        let job = self.cnc_job(&page, CncBuild::Cached);
        let mut centres = job.marks.centres?;
        let height = page.page.size.height.as_mm();
        if let Some((index, x, y)) = held.filter(|h| h.0 < 2) {
            let to = self.page_point_of_screen(x, y)?;
            centres = self
                .cnc_mark_drop(&page, index, (to.to_mm().x, to.to_mm().y))?
                .1;
        }
        let view = self.view();
        let screen = |p: WorkPoint| {
            let at = view.document_to_screen(curvyo_document_core::Point::new(
                page.page.origin.x + p.x(),
                page.page.origin.y + height - p.y(),
            ));
            [at.0, at.1]
        };
        let width = job
            .job
            .runs
            .first()?
            .tool
            .cut_width_at(curvyo_cnc_core::SPOT_DEPTH_MM);
        let radius = (width / 2.0 * view.scale()).max(LEAST_DISC_RADIUS_PX);
        Some(MarksOnCanvas {
            cut: true,
            half: radius,
            marks: centres.map(screen),
            disc: Some(radius),
        })
    }

    /// The Reference marks row of the active CNC page; `None` where the dialect carries none.
    pub(in crate::session) fn cnc_marks_view(
        page: &CncPage,
        facts: &MarksFacts,
    ) -> Option<CncMarksView> {
        let height = page.page.size.height.as_mm();
        facts.carried.then(|| CncMarksView {
            on: facts.on,
            reason: facts.reason.map(NoMarks::text),
            at: facts.centres.map(|c| {
                c.map(|p| {
                    let um = page_um_of(p, height);
                    let mm = um.to_mm();
                    [mm.x, mm.y]
                })
            }),
        })
    }
}
