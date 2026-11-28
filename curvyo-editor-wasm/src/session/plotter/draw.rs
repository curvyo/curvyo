//! What a plotter page draws over its items (`specs/0159-cutting-plotter` criterion 10): the
//! job's moves as the Toolpath view. The page itself is a plain rectangle, the machine's work
//! area (customer revision 2026-11-28).

use curvyo_cutter_core::{MoveKind, OpKind};
use curvyo_document_core::{Point, ViewTransform};
use curvyo_render_core::{
    DrawList, ToolpathArrow, ToolpathHead, ToolpathLook, ToolpathSegment, ToolpathStroke,
    build_toolpath,
};

use super::super::Session;
use super::PlotterPage;

impl Session {
    /// The Toolpath view of the active plotter page (criterion 10): Cut moves red, Draw moves
    /// ink, travel dashed, an arrowhead at each path start, the head at the play position; `None`
    /// while it is not pressed.
    pub(in crate::session) fn plotter_toolpath(&self, view: ViewTransform) -> Option<DrawList> {
        let page = self.active_plotter()?;
        if !self.toolpath_view_pressed(page.id) {
            return None;
        }
        let look = self.plotter_look(&page);
        let origin = page.page.origin;
        let head = self.manufacturing.plotter.play.and_then(|value| {
            let built = self.plotter_job(&page, false);
            let (index, p) = built.job.head_at(super::view_json::axis(&page), value)?;
            let mm = p.to_mm();
            Some(ToolpathHead {
                index,
                at: Point::new(origin.x + mm.x, origin.y + mm.y),
            })
        });
        Some(build_toolpath(&look, head, view))
    }

    pub(in crate::session) fn plotter_look(&self, page: &PlotterPage) -> ToolpathLook {
        let built = self.plotter_job(page, false);
        let origin = page.page.origin;
        let at = |p: curvyo_geometry_core::PointUm| {
            let mm = p.to_mm();
            Point::new(origin.x + mm.x, origin.y + mm.y)
        };
        let mut look = ToolpathLook::default();
        let mut last_op = None;
        let mut path_open = false;
        for (index, m) in built.job.moves().into_iter().enumerate() {
            let stroke = match m.kind {
                MoveKind::Travel => {
                    path_open = false;
                    ToolpathStroke::Travel
                }
                MoveKind::Work { op } => match built.job.operations[op].kind {
                    OpKind::Cut => ToolpathStroke::Cut,
                    OpKind::Draw => ToolpathStroke::Score,
                },
            };
            let (from, to) = (at(m.from), at(m.to));
            if let MoveKind::Work { op } = m.kind {
                if last_op != Some(op) {
                    look.rings.push(from);
                    last_op = Some(op);
                    path_open = false;
                }
                if !path_open {
                    let d = from.vector_to(to);
                    if d.length() > f64::EPSILON {
                        look.arrows.push(ToolpathArrow {
                            index,
                            at: from,
                            direction: d.normalized_to(1.0),
                            length_mm: d.length(),
                            stroke,
                        });
                    }
                    path_open = true;
                }
            }
            look.segments.push(ToolpathSegment {
                index,
                from,
                to,
                stroke,
                line: 0,
                spacing_mm: 0.0,
            });
        }
        look
    }
}
