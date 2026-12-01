//! What a plotter page draws over its items (`specs/0159-cutting-plotter` criteria 10, 27): the
//! job's moves as the Toolpath view, Draw moves solid ink, each run ring with its row's digit. The
//! page itself is a plain rectangle, the machine's work area (customer revision 2026-11-28).

use std::sync::Arc;

use curvyo_cutter_core::{MoveKind, OpKind};
use curvyo_document_core::{Point, ViewTransform};
use curvyo_render_core::{
    DrawList, ToolpathArrow, ToolpathHead, ToolpathLook, ToolpathSegment, ToolpathStroke,
    toolpath_marks,
};

use super::super::Session;
use super::super::output::held_toolpath::{HeldKey, HeldLayer, HeldToolpath, point_bits};
use super::PlotterPage;
use super::job::PlotterJob;

impl Session {
    /// The Toolpath view of the active plotter page (criteria 10, 39, 52) appended to `list`:
    /// Cut and Perforate moves red, Draw moves ink, Score moves dotted ink, the slice 4 kinds in
    /// their Operations view looks, travel dashed, no lifts, an arrowhead at each path start, the
    /// head at the play position. The moves are held per job and view scale (`held_toolpath.rs`).
    /// Whether it is pressed.
    pub(in crate::session) fn plotter_toolpath_into(
        &self,
        view: ViewTransform,
        list: &mut DrawList,
    ) -> bool {
        let Some(page) = self.active_plotter() else {
            return false;
        };
        if !self.toolpath_view_pressed(page.id) {
            return false;
        }
        let built = self.plotter_job(&page, super::job::JobBuild::Cached);
        let head = self.plotter_head(&page, &built);
        let kept = self.plotter_held(&page, &built, view, head.is_some());
        kept.append_to(head.map(|h| h.index), list);
        if let Some(head) = head {
            list.extend(kept.head_piece(head, view));
        }
        true
    }

    /// The Toolpath view of the active plotter page as its own list, `None` while it is not
    /// pressed.
    #[cfg(test)]
    pub(in crate::session) fn plotter_toolpath(&self, view: ViewTransform) -> Option<DrawList> {
        let mut list = DrawList::default();
        self.plotter_toolpath_into(view, &mut list).then_some(list)
    }

    /// The Toolpath view's run rings of the active plotter page with their operation's digit, its
    /// row number in the list (criterion 27, `0029` UX notes 4); empty while it is not pressed.
    pub(in crate::session) fn plotter_ring_labels(&self) -> Vec<(Point, u32)> {
        let Some(page) = self.active_plotter() else {
            return Vec::new();
        };
        if !self.toolpath_view_pressed(page.id) {
            return Vec::new();
        }
        let built = self.plotter_job(&page, super::job::JobBuild::Cached);
        let faded = self.plotter_head(&page, &built).is_some();
        self.plotter_held(&page, &built, self.view(), faded)
            .labels
            .clone()
    }

    /// The head at the play position of `built` on `page`, `None` without one; the frame and the
    /// ring labels read the same held view by it.
    fn plotter_head(&self, page: &PlotterPage, built: &PlotterJob) -> Option<ToolpathHead> {
        let origin = page.page.origin;
        let value = self.manufacturing.plotter.play?;
        let (index, p) = built.job.head_at(super::view_json::axis(page), value)?;
        let mm = p.to_mm();
        Some(ToolpathHead {
            index,
            at: Point::new(origin.x + mm.x, origin.y + mm.y),
        })
    }

    /// The held Toolpath view of `built` on `page` in `view`, with the pale look when `faded`.
    fn plotter_held(
        &self,
        page: &PlotterPage,
        built: &PlotterJob,
        view: ViewTransform,
        faded: bool,
    ) -> Arc<HeldToolpath> {
        let own = (&built.list_index, point_bits(page.page.origin));
        let key = HeldKey::new(page.id, &built.job, view, faded, own);
        self.held_toolpath(key, &built.job, || {
            let (look, digits) = plotter_look_of(page, built);
            let mut layers = Vec::new();
            if faded {
                layers.push(HeldLayer::segments(&look.segments, view, true));
            }
            layers.push(HeldLayer::segments(&look.segments, view, false));
            layers.push(HeldLayer::whole(toolpath_marks(&look, view)));
            let labels = look.rings.into_iter().zip(digits).collect();
            (layers, look.segments, labels)
        })
    }

    /// The Toolpath look of `page`.
    #[cfg(test)]
    pub(in crate::session) fn plotter_look(&self, page: &PlotterPage) -> ToolpathLook {
        plotter_look_of(page, &self.plotter_job(page, super::job::JobBuild::Cached)).0
    }
}

/// The Toolpath look of `built` on `page` and each run ring's digit.
fn plotter_look_of(page: &PlotterPage, built: &PlotterJob) -> (ToolpathLook, Vec<u32>) {
    let mut digits = Vec::new();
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
            // A lift between the dashes of one path lies on it: not drawn (criterion 39).
            MoveKind::Lift { .. } => continue,
            MoveKind::Travel => {
                path_open = false;
                ToolpathStroke::Travel
            }
            MoveKind::Work { op } => match built.job.operations[op].kind {
                OpKind::Cut | OpKind::Perforate => ToolpathStroke::Cut,
                OpKind::Score => ToolpathStroke::Score,
                OpKind::Draw => ToolpathStroke::Draw,
                OpKind::Wavy => ToolpathStroke::Wavy,
                OpKind::Deboss => ToolpathStroke::Deboss,
                OpKind::EngraveLine => ToolpathStroke::EngraveLine,
                OpKind::Foil => ToolpathStroke::Foil,
            },
        };
        let (from, to) = (at(m.from), at(m.to));
        if let MoveKind::Work { op } = m.kind {
            if last_op != Some(op) {
                look.rings.push(from);
                let list = built.list_index.get(op).copied().unwrap_or(op);
                digits.push(u32::try_from(list + 1).unwrap_or(u32::MAX));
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
    (look, digits)
}
