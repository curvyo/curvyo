//! What the Toolpath view draws of the workholding (`specs/3q0n` S15-C5, `ux-notes.md` 17.2):
//! each fixture's keep-out as a dashed outline grown by the tool radius and 2 mm, and the moves
//! of the written job that enter one in red. The marks are drawn over the toolpath; the toolpath
//! itself is never changed by them.

use curvyo_cnc_core::{CncJob, Crossing, PathLeg, grow_polygon, toolpath_legs};
use curvyo_document_core::Point;
use curvyo_render_core::{DrawList, RgbaColor, thick_line};

use super::CncPage;
use crate::session::Session;

/// `--destructive`, the red of a move that enters a keep-out.
const DESTRUCTIVE: RgbaColor = RgbaColor::opaque(0xC6, 0x28, 0x28);
/// `--toolbar-icon`, the ink of a keep-out's outline.
const INK: RgbaColor = RgbaColor::opaque(0x3A, 0x3A, 0x3F);
/// The dash of a keep-out's outline and the gap after it, in screen px (3 on 2).
const DASH_PX: (f64, f64) = (3.0, 2.0);

/// A dashed line from `a` to `b`: `dash` mm on, `gap` mm off.
fn dashed(list: &mut DrawList, a: Point, b: Point, (dash, gap): (f64, f64), width: f64) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = libm::hypot(dx, dy);
    if len < 1e-9 || dash <= 0.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let mut at = 0.0;
    while at < len {
        let end = (at + dash).min(len);
        let p = |t: f64| Point::new(a.x + ux * t, a.y + uy * t);
        list.extend(thick_line(p(at), p(end), width, INK));
        at = end + gap;
    }
}

impl Session {
    /// The workholding's marks of the active CNC page's Toolpath view, appended to `list`; `px`
    /// is one screen pixel in mm.
    pub(in crate::session) fn cnc_workholding_overlay(
        &self,
        page: &CncPage,
        job: &CncJob,
        list: &mut DrawList,
        px: f64,
    ) {
        let Some(wh) = self.cnc_workholding(page, job) else {
            return;
        };
        let (height, origin) = (page.page.size.height.as_mm(), page.page.origin);
        let at = |p: [f64; 2]| Point::new(origin.x + p[0], origin.y + height - p[1]);
        let side = wh.clearance.side.get();
        for keep in &wh.keep {
            let outline = grow_polygon(&keep.footprint, side);
            for i in 0..outline.len() {
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                dashed(list, at(a), at(b), (DASH_PX.0 * px, DASH_PX.1 * px), px);
            }
        }
        if !wh.checked {
            return;
        }
        let (written, found) = wh.crossings(job, page.copy.values.safe_height.as_mm());
        let legs = toolpath_legs(&written);
        for Crossing { leg, .. } in &found {
            let Some(PathLeg { from, to, .. }) = legs.get(*leg) else {
                continue;
            };
            let (a, b) = (at([from.x(), from.y()]), at([to.x(), to.y()]));
            list.extend(thick_line(a, b, 1.5 * px, DESTRUCTIVE));
        }
    }
}
