//! What an embroidery page draws over its items (`specs/0160-embroidery` criteria 12, 13,
//! `ux-notes.md` 6.1): the stitch list as the Toolpath view up to the play position, in thread
//! colours over a casing. The page itself is a plain rectangle, the machine's work area
//! (customer revision 2026-11-28).

use curvyo_document_core::{Point, Vec2, ViewTransform};
use curvyo_embroidery_core::{Stitch, StitchKind, StitchPlan, ThreadColour};
use curvyo_render_core::{
    DrawList, RgbaColor, ToolpathArrow, ToolpathLook, ToolpathSegment, ToolpathStroke, Vertex,
    thick_line, toolpath_marks,
};

use super::super::Session;
use super::super::output::held_toolpath::{HeldKey, HeldLayer, Shows, point_bits};

/// `--toolbar-icon`, the ink.
const INK: RgbaColor = RgbaColor::opaque(0x3A, 0x3A, 0x3F);
/// `--selection-casing`, white.
const WHITE: RgbaColor = RgbaColor::opaque(0xFF, 0xFF, 0xFF);
/// The trim mark's and the colour change's disc radius in px.
const MARK_PX: f64 = 7.0;
/// The zoom from which a stitch is 2 device px wide instead of 1 (UX 6.1), and the tolerance of
/// that comparison.
const BOLD_ZOOM: f64 = 4.0;
const ZOOM_EPS: f64 = 1e-9;
/// The shortest stitch, in screen px, that shows its needle point as a dot (UX 6.1).
const DOT_STITCH_PX: f64 = 12.0;

/// A block-start arrowhead points from the block's first needle point to the first one at least
/// this far, past the tie-in's back and forth (Proposal).
const ARROW_REACH_MM: f64 = 2.0;

/// The arrowhead at every block start of `plan` on a page whose work-area centre is `centre`
/// (document mm; criterion 105, UX 23.1, the `0029` look of a path start): its first needle
/// point, pointing the way the needle goes, the block's length for the 12 px rule.
pub(super) fn block_arrows(plan: &StitchPlan, centre: Point) -> Vec<ToolpathArrow> {
    let at = |s: &Stitch| Point::new(centre.x + s.at.x.mm(), centre.y - s.at.y.mm());
    plan.blocks
        .iter()
        .filter_map(|block| {
            let points: Vec<Point> = plan.stitches[block.stitches.clone()]
                .iter()
                .filter(|s| s.kind == StitchKind::Normal)
                .map(at)
                .collect();
            let first = *points.first()?;
            let to = points
                .iter()
                .find(|p| first.vector_to(**p).length() >= ARROW_REACH_MM)
                .or(points.last())?;
            let d = first.vector_to(*to);
            (d.length() > f64::EPSILON).then(|| ToolpathArrow {
                index: block.stitches.start,
                at: first,
                direction: d.normalized_to(1.0),
                length_mm: points
                    .windows(2)
                    .map(|w| w[0].vector_to(w[1]).length())
                    .sum(),
                stroke: ToolpathStroke::Draw,
            })
        })
        .collect()
}

/// A stitch's line width in device px at `px_per_mm` screen px per mm: 1, and 2 from 400 % zoom
/// (UX 6.1).
fn stitch_device_px(px_per_mm: f64) -> f64 {
    if px_per_mm + ZOOM_EPS >= BOLD_ZOOM * curvyo_ui_core::PX_PER_MM_AT_100 {
        2.0
    } else {
        1.0
    }
}

pub(super) fn push_disc(list: &mut DrawList, centre: Point, radius: f64, color: RgbaColor) {
    const STEPS: u32 = 12;
    for k in 0..STEPS {
        let a = |k: u32| f64::from(k) * std::f64::consts::TAU / f64::from(STEPS);
        let p = |a: f64| centre.translated(Vec2::new(radius * libm::cos(a), radius * libm::sin(a)));
        for position in [centre, p(a(k)), p(a(k + 1))] {
            list.triangles.push(Vertex { position, color });
        }
    }
}

/// The relative luminance of an sRGB colour (WCAG).
fn luminance(c: RgbaColor) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            libm::pow((v + 0.055) / 1.055, 2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// The thread casing: white or ink, whichever contrasts more with `thread` (UX E1).
pub(super) fn casing(thread: RgbaColor) -> RgbaColor {
    let l = luminance(thread);
    let on_white = 1.05 / (l + 0.05);
    let on_ink = (l + 0.05) / (luminance(INK) + 0.05);
    if on_white >= on_ink { WHITE } else { INK }
}

pub(super) fn rgba(thread: ThreadColour) -> RgbaColor {
    let (r, g, b) = thread.channels();
    RgbaColor::opaque(r, g, b)
}

impl Session {
    /// The Toolpath view of the active embroidery page (criteria 12, 13): the stitches up to the
    /// play position in their thread colours over the casing, 1 device px (2 from 400 %) with a
    /// needle dot on a stitch of 12 screen px or more, jumps dashed, trims as an ink mark
    /// on a white disc and colour changes as a disc of the new thread; nothing after the head
    /// (UX E9). `None` while it is not pressed.
    pub(in crate::session) fn embroidery_toolpath_into(
        &self,
        view: ViewTransform,
        list: &mut DrawList,
    ) -> bool {
        let Some(page) = self.active_embroidery() else {
            return false;
        };
        if !self.toolpath_view_pressed(page.id) {
            return false;
        }
        let plan = self
            .embroidery_job(&page, super::job::PlanBuild::Cached)
            .plan;
        let centre = page.centre();
        let head = self
            .manufacturing
            .embroidery
            .play
            .unwrap_or(plan.stitches.len())
            .min(plan.stitches.len());
        let own = (point_bits(centre), self.device_pixel_ratio.to_bits());
        let key = HeldKey::new(page.id, &plan, view, false, own);
        let kept = self.held_toolpath(key, &plan, || {
            let mut threads = vec![None; plan.stitches.len()];
            for block in &plan.blocks {
                for slot in &mut threads[block.stitches.clone()] {
                    *slot = Some(rgba(block.thread));
                }
            }
            let px = 1.0 / (view.scale() * self.device_pixel_ratio.max(f64::MIN_POSITIVE));
            let mut painter = Painter {
                px,
                line: stitch_device_px(view.scale()) * px,
                dot_from: DOT_STITCH_PX / view.scale(),
                from: centre,
                thread: INK,
                casings: Cut::default(),
                lines: Cut::default(),
                marks: Cut::default(),
                travel: Vec::new(),
            };
            let mut arrows = block_arrows(&plan, centre).into_iter().peekable();
            for (index, stitch) in plan.stitches.iter().enumerate() {
                // Each block's arrowhead shows with its first stitch (cut at the head, E9).
                while let Some(arrow) = arrows.next_if(|a| a.index == index) {
                    let look = ToolpathLook {
                        arrows: vec![arrow],
                        ..ToolpathLook::default()
                    };
                    painter.marks.list.extend(toolpath_marks(&look, view));
                }
                let to = Point::new(centre.x + stitch.at.x.mm(), centre.y - stitch.at.y.mm());
                let next = (stitch.kind == StitchKind::ColourChange)
                    .then(|| threads[index..].iter().flatten().next().copied())
                    .flatten();
                painter.paint(index, stitch, to, threads[index], next);
            }
            let layers = vec![
                HeldLayer::segments(&painter.travel, view, false),
                painter.casings.layer(),
                painter.lines.layer(),
                painter.marks.layer(),
            ];
            (layers, Vec::new(), Vec::new())
        });
        // Nothing after the head (UX E9): the stitches before it.
        kept.append_to(Some(head), list);
        true
    }

    /// The Toolpath view of the active embroidery page as its own list, `None` while it is not
    /// pressed.
    #[cfg(test)]
    pub(in crate::session) fn embroidery_toolpath(&self, view: ViewTransform) -> Option<DrawList> {
        let mut list = DrawList::default();
        self.embroidery_toolpath_into(view, &mut list)
            .then_some(list)
    }
}

/// A layer drawn stitch by stitch with where each stitch's vertices end.
#[derive(Default)]
struct Cut {
    list: DrawList,
    ends: Vec<(usize, usize)>,
}

impl Cut {
    /// Notes where stitch `index`'s vertices end, if it drew any.
    fn end(&mut self, index: usize) {
        let end = self.list.triangles.len();
        if self.ends.last().map_or(0, |&(_, e)| e) != end {
            self.ends.push((index, end));
        }
    }

    /// The layer, cut at the head.
    fn layer(self) -> HeldLayer {
        HeldLayer::cut(self.list, self.ends, Shows::Before)
    }
}

/// Draws a stitch list stitch by stitch: casings under thread lines, marks over both.
struct Painter {
    /// One device px in mm.
    px: f64,
    /// The stitch line's width in mm; its casing adds one device px on each side.
    line: f64,
    /// The shortest stitch in mm that shows its needle point.
    dot_from: f64,
    from: Point,
    thread: RgbaColor,
    casings: Cut,
    lines: Cut,
    marks: Cut,
    travel: Vec<ToolpathSegment>,
}

impl Painter {
    /// Draws `stitch` ending at `to`, in `thread` when it belongs to a block; `next` is the next
    /// block's thread, for a colour change.
    fn paint(
        &mut self,
        index: usize,
        stitch: &Stitch,
        to: Point,
        thread: Option<RgbaColor>,
        next: Option<RgbaColor>,
    ) {
        let (from, px) = (self.from, self.px);
        match stitch.kind {
            StitchKind::Normal => {
                self.thread = thread.unwrap_or(self.thread);
                let casing = casing(self.thread);
                self.casings
                    .list
                    .extend(thick_line(from, to, self.line + 2.0 * px, casing));
                self.lines
                    .list
                    .extend(thick_line(from, to, self.line, self.thread));
                if from.vector_to(to).length() >= self.dot_from {
                    push_disc(&mut self.lines.list, to, px, self.thread);
                }
            }
            StitchKind::Jump => self.travel.push(ToolpathSegment {
                index,
                from,
                to,
                stroke: ToolpathStroke::Travel,
                line: 0,
                spacing_mm: 0.0,
            }),
            StitchKind::Trim => {
                let r = MARK_PX * px;
                push_disc(&mut self.marks.list, to, r, WHITE);
                let d = 0.5 * r;
                for (a, b) in [(-d, -d), (-d, d)] {
                    let (p, q) = (Vec2::new(a, b), Vec2::new(-a, -b));
                    self.marks.list.extend(thick_line(
                        to.translated(p),
                        to.translated(q),
                        1.5 * px,
                        INK,
                    ));
                }
            }
            StitchKind::ColourChange => {
                let next = next.unwrap_or(INK);
                push_disc(&mut self.marks.list, to, MARK_PX * px, casing(next));
                push_disc(&mut self.marks.list, to, (MARK_PX - 1.5) * px, next);
            }
            StitchKind::End => {}
        }
        self.from = to;
        self.casings.end(index);
        self.lines.end(index);
        self.marks.end(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stitch_is_one_device_px_wide_and_two_from_400_percent() {
        let at_100 = curvyo_ui_core::PX_PER_MM_AT_100;
        assert!((stitch_device_px(at_100) - 1.0).abs() < 1e-12);
        assert!((stitch_device_px(3.99 * at_100) - 1.0).abs() < 1e-12);
        assert!((stitch_device_px(4.0 * at_100) - 2.0).abs() < 1e-12);
        assert!((stitch_device_px(8.0 * at_100) - 2.0).abs() < 1e-12);
    }

    /// The vertical reach of `list`'s triangles around a horizontal stitch.
    fn half_width(list: &DrawList) -> f64 {
        list.triangles
            .iter()
            .map(|v| v.position.y.abs())
            .fold(0.0, f64::max)
    }

    fn painted(dot_from: f64) -> Painter {
        let mut painter = Painter {
            px: 0.1,
            line: 0.2,
            dot_from,
            from: Point::new(0.0, 0.0),
            thread: INK,
            casings: Cut::default(),
            lines: Cut::default(),
            marks: Cut::default(),
            travel: Vec::new(),
        };
        let red = RgbaColor::opaque(0xC8, 0x10, 0x2E);
        let stitch = Stitch {
            at: curvyo_embroidery_core::StitchPoint::new(100, 0),
            kind: StitchKind::Normal,
        };
        painter.paint(0, &stitch, Point::new(10.0, 0.0), Some(red), None);
        painter
    }

    #[test]
    fn a_stitch_is_drawn_in_its_thread_over_a_casing_one_device_px_wider_each_side() {
        let painter = painted(100.0);
        let red = RgbaColor::opaque(0xC8, 0x10, 0x2E);
        assert!(painter.lines.list.triangles.iter().all(|v| v.color == red));
        assert!(
            (half_width(&painter.lines.list) - 0.1).abs() < 1e-9,
            "the line is 0.2 mm"
        );
        assert!(
            (half_width(&painter.casings.list) - 0.2).abs() < 1e-9,
            "the casing is 0.2 + 2 x 0.1 mm"
        );
    }

    #[test]
    fn a_long_stitch_shows_its_needle_point_and_a_short_one_does_not() {
        let plain = painted(100.0).lines.list.triangles.len();
        let dotted = painted(5.0).lines.list.triangles.len();
        assert_eq!(dotted - plain, 36, "a 12-step disc at the needle point");
    }

    #[test]
    fn the_casing_is_whichever_of_white_and_ink_contrasts_more() {
        assert_eq!(casing(RgbaColor::opaque(0xFF, 0xFF, 0xFF)), INK);
        assert_eq!(casing(RgbaColor::opaque(0, 0, 0)), WHITE);
        assert_eq!(casing(RgbaColor::opaque(0x80, 0x80, 0x80)), WHITE);
    }
}
