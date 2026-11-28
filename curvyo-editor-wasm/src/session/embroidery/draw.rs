//! What an embroidery page draws over its items (`specs/0160-embroidery` criteria 12, 13,
//! `ux-notes.md` 6.1): the stitch list as the Toolpath view up to the play position, in thread
//! colours over a casing. The page itself is a plain rectangle, the machine's work area
//! (customer revision 2026-11-28).

use curvyo_document_core::{Point, Vec2, ViewTransform};
use curvyo_embroidery_core::{Stitch, StitchKind, ThreadColour};
use curvyo_render_core::{
    DrawList, RgbaColor, ToolpathLook, ToolpathSegment, ToolpathStroke, Vertex, build_toolpath,
    thick_line,
};

use super::super::Session;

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

/// A stitch's line width in device px at `px_per_mm` screen px per mm: 1, and 2 from 400 % zoom
/// (UX 6.1).
fn stitch_device_px(px_per_mm: f64) -> f64 {
    if px_per_mm + ZOOM_EPS >= BOLD_ZOOM * curvyo_ui_core::PX_PER_MM_AT_100 {
        2.0
    } else {
        1.0
    }
}

fn push_disc(list: &mut DrawList, centre: Point, radius: f64, color: RgbaColor) {
    const STEPS: u32 = 12;
    for k in 0..STEPS {
        let a = |k: u32| f64::from(k) * std::f64::consts::TAU / f64::from(STEPS);
        let p = |a: f64| centre.translated(Vec2::new(radius * a.cos(), radius * a.sin()));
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
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// The thread casing: white or ink, whichever contrasts more with `thread` (UX E1).
fn casing(thread: RgbaColor) -> RgbaColor {
    let l = luminance(thread);
    let on_white = 1.05 / (l + 0.05);
    let on_ink = (l + 0.05) / (luminance(INK) + 0.05);
    if on_white >= on_ink { WHITE } else { INK }
}

fn rgba(thread: ThreadColour) -> RgbaColor {
    let (r, g, b) = thread.channels();
    RgbaColor::opaque(r, g, b)
}

impl Session {
    /// The Toolpath view of the active embroidery page (criteria 12, 13): the stitches up to the
    /// play position in their thread colours over the casing, 1 device px (2 from 400 %) with a
    /// needle dot on a stitch of 12 screen px or more, jumps dashed, trims as an ink mark
    /// on a white disc and colour changes as a disc of the new thread; nothing after the head
    /// (UX E9). `None` while it is not pressed.
    pub(in crate::session) fn embroidery_toolpath(&self, view: ViewTransform) -> Option<DrawList> {
        let page = self.active_embroidery()?;
        if !self.toolpath_view_pressed(page.id) {
            return None;
        }
        let plan = self.embroidery_job(&page).plan;
        let centre = page.centre();
        let head = self
            .manufacturing
            .embroidery
            .play
            .unwrap_or(plan.stitches.len())
            .min(plan.stitches.len());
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
            casings: DrawList::default(),
            lines: DrawList::default(),
            marks: DrawList::default(),
            travel: ToolpathLook::default(),
        };
        for (index, stitch) in plan.stitches[..head].iter().enumerate() {
            let to = Point::new(centre.x + stitch.at.x.mm(), centre.y - stitch.at.y.mm());
            let next = (stitch.kind == StitchKind::ColourChange)
                .then(|| threads[index..].iter().flatten().next().copied())
                .flatten();
            painter.paint(index, stitch, to, threads[index], next);
        }
        let mut list = build_toolpath(&painter.travel, None, view);
        list.extend(painter.casings);
        list.extend(painter.lines);
        list.extend(painter.marks);
        Some(list)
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
    casings: DrawList,
    lines: DrawList,
    marks: DrawList,
    travel: ToolpathLook,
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
                    .extend(thick_line(from, to, self.line + 2.0 * px, casing));
                self.lines
                    .extend(thick_line(from, to, self.line, self.thread));
                if from.vector_to(to).length() >= self.dot_from {
                    push_disc(&mut self.lines, to, px, self.thread);
                }
            }
            StitchKind::Jump => self.travel.segments.push(ToolpathSegment {
                index,
                from,
                to,
                stroke: ToolpathStroke::Travel,
                line: 0,
                spacing_mm: 0.0,
            }),
            StitchKind::Trim => {
                let r = MARK_PX * px;
                push_disc(&mut self.marks, to, r, WHITE);
                let d = 0.5 * r;
                for (a, b) in [(-d, -d), (-d, d)] {
                    let (p, q) = (Vec2::new(a, b), Vec2::new(-a, -b));
                    self.marks.extend(thick_line(
                        to.translated(p),
                        to.translated(q),
                        1.5 * px,
                        INK,
                    ));
                }
            }
            StitchKind::ColourChange => {
                let next = next.unwrap_or(INK);
                push_disc(&mut self.marks, to, MARK_PX * px, casing(next));
                push_disc(&mut self.marks, to, (MARK_PX - 1.5) * px, next);
            }
            StitchKind::End => {}
        }
        self.from = to;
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
            casings: DrawList::default(),
            lines: DrawList::default(),
            marks: DrawList::default(),
            travel: ToolpathLook::default(),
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
        assert!(painter.lines.triangles.iter().all(|v| v.color == red));
        assert!(
            (half_width(&painter.lines) - 0.1).abs() < 1e-9,
            "the line is 0.2 mm"
        );
        assert!(
            (half_width(&painter.casings) - 0.2).abs() < 1e-9,
            "the casing is 0.2 + 2 x 0.1 mm"
        );
    }

    #[test]
    fn a_long_stitch_shows_its_needle_point_and_a_short_one_does_not() {
        let plain = painted(100.0).lines.triangles.len();
        let dotted = painted(5.0).lines.triangles.len();
        assert_eq!(dotted - plain, 36, "a 12-step disc at the needle point");
    }

    #[test]
    fn the_casing_is_whichever_of_white_and_ink_contrasts_more() {
        assert_eq!(casing(RgbaColor::opaque(0xFF, 0xFF, 0xFF)), INK);
        assert_eq!(casing(RgbaColor::opaque(0, 0, 0)), WHITE);
        assert_eq!(casing(RgbaColor::opaque(0x80, 0x80, 0x80)), WHITE);
    }
}
