//! What a CNC page draws over its items (`specs/0161-cnc-output` criterion 11, `ux-notes.md` 7):
//! the Toolpath view of the job's moves with the tool band, plunge dots and the head at the play
//! position. The page is the machine's work area; its fixtures are the laser's.

use curvyo_cnc_core::{MoveKind, WorkPoint, work_to_page};
use curvyo_document_core::{Point, Vec2, ViewTransform};
use curvyo_render_core::{
    DrawList, RgbaColor, ToolpathHead, ToolpathLook, ToolpathSegment, ToolpathStroke, Vertex,
    build_toolpath, thick_line,
};

use super::super::Session;
use super::job::CncJobView;

/// `--toolbar-icon`, the ink.
const INK: RgbaColor = RgbaColor::opaque(0x3A, 0x3A, 0x3F);
/// `--tool-band`: `--cut` at 20 % over the canvas (UX 2).
const TOOL_BAND: RgbaColor = RgbaColor::opaque(0xE2, 0xBD, 0xC5);
/// The plunge dot's radius in px (UX 2).
const DOT_PX: f64 = 2.5;

fn push_disc(list: &mut DrawList, centre: Point, radius: f64, color: RgbaColor) {
    const STEPS: u32 = 12;
    let a = |k: u32| f64::from(k) * std::f64::consts::TAU / f64::from(STEPS);
    let p = |a: f64| centre.translated(Vec2::new(radius * a.cos(), radius * a.sin()));
    for k in 0..STEPS {
        for position in [centre, p(a(k)), p(a(k + 1))] {
            list.triangles.push(Vertex { position, color });
        }
    }
}

/// The head at `t` seconds of `job`: the first move not done and where along it the head is.
pub(in crate::session) fn head_at(job: &CncJobView, t: f64) -> Option<(usize, WorkPoint)> {
    let moves = &job.job.moves;
    let index = job.move_end.iter().position(|&end| end > t)?;
    let start = if index == 0 {
        0.0
    } else {
        job.move_end[index - 1]
    };
    let end = job.move_end[index];
    let from = if index == 0 {
        WorkPoint::mm(0.0, 0.0, 0.0)
    } else {
        moves[index - 1].to
    };
    let to = moves[index].to;
    let f = if end > start {
        ((t - start) / (end - start)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let lerp = |a: f64, b: f64| a + (b - a) * f;
    Some((
        index,
        WorkPoint::mm(
            lerp(from.x(), to.x()),
            lerp(from.y(), to.y()),
            lerp(from.z(), to.z()),
        ),
    ))
}

impl Session {
    /// The Toolpath view of the active CNC page (criterion 11): the tool centre path in the cut
    /// look over the tool band (first pass), rapids dashed, a plunge dot at each pass start, a
    /// ring at each operation's first cut, the head at the play position with everything after it
    /// pale. `None` while it is not pressed.
    pub(in crate::session) fn cnc_toolpath(&self, view: ViewTransform) -> Option<DrawList> {
        let page = self.active_cnc()?;
        if !self.toolpath_view_pressed(page.id) {
            return None;
        }
        let job = self.cnc_job(&page);
        let height = page.page.size.height.as_mm();
        let origin = page.page.origin;
        let at = |w: WorkPoint| {
            let p = work_to_page(w, height);
            Point::new(origin.x + p.x, origin.y + p.y)
        };
        let px = 1.0 / view.scale();
        let diameter = job
            .list_index
            .first()
            .and_then(|&l| page.operations.get(l))
            .map_or(page.tools[0].diameter.get(), |op| {
                page.tool(&page.settings_of(op).0.tool).diameter.get()
            });
        let mut band = DrawList::default();
        let mut dots = DrawList::default();
        let mut look = ToolpathLook::default();
        let mut from = at(WorkPoint::mm(0.0, 0.0, 0.0));
        let mut ring_op = None;
        for (index, m) in job.job.moves.iter().enumerate() {
            let to = at(m.to);
            let stroke = match m.kind {
                MoveKind::Rapid => ToolpathStroke::Travel,
                MoveKind::Plunge => {
                    push_disc(&mut dots, to, DOT_PX * px, INK);
                    if ring_op != Some(m.operation) {
                        look.rings.push(to);
                        ring_op = Some(m.operation);
                    }
                    ToolpathStroke::Cut
                }
                MoveKind::Cut => {
                    if m.pass == 1 {
                        band.extend(thick_line(from, to, diameter, TOOL_BAND));
                    }
                    ToolpathStroke::Cut
                }
            };
            if from.vector_to(to).length() > 1e-9 {
                look.segments.push(ToolpathSegment {
                    index,
                    from,
                    to,
                    stroke,
                    line: 0,
                    spacing_mm: 0.0,
                });
            }
            from = to;
        }
        let head = self
            .manufacturing
            .cnc
            .play
            .and_then(|t| head_at(&job, t))
            .map(|(index, w)| ToolpathHead { index, at: at(w) });
        let mut list = band;
        list.extend(build_toolpath(&look, head, view));
        list.extend(dots);
        if let Some(head) = head {
            let r = diameter / 2.0;
            if r / px >= 8.0 {
                const STEPS: u32 = 32;
                for k in 0..STEPS {
                    let a = |k: u32| f64::from(k) * std::f64::consts::TAU / f64::from(STEPS);
                    let p = |a: f64| head.at.translated(Vec2::new(r * a.cos(), r * a.sin()));
                    list.extend(thick_line(p(a(k)), p(a(k + 1)), px, INK));
                }
            }
        }
        Some(list)
    }
}
