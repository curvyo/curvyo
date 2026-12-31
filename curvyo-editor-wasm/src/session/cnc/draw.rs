//! What a CNC page draws over its items (`specs/0161-cnc-output` criteria 11 and 43, `ux-notes.md`
//! 7, 18.4): the Toolpath view of the job's moves (rings, links, retracts and pecks) with the tool
//! band (round at every corner), an arrowhead at each path start (`0161` criterion 31), plunge
//! dots and the head at the play position. The page is the machine's work area; its fixtures are
//! the laser's.

use curvyo_cnc_core::{MoveKind, WorkPoint, work_to_page};
use curvyo_document_core::{Point, Vec2, ViewTransform};
use curvyo_render_core::{
    DrawList, RgbaColor, ToolpathArrow, ToolpathHead, ToolpathLook, ToolpathSegment,
    ToolpathStroke, Vertex, thick_line, toolpath_marks,
};

use super::super::Session;
use super::super::output::held_toolpath::{HeldKey, HeldLayer, HeldParts, point_bits};
use super::arcs::{ARC_TOLERANCE_MM, chords, point_along};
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
    let p = |a: f64| centre.translated(Vec2::new(radius * libm::cos(a), radius * libm::sin(a)));
    for k in 0..STEPS {
        for position in [centre, p(a(k)), p(a(k + 1))] {
            list.triangles.push(Vertex { position, color });
        }
    }
}

/// The band's round join at `at` between a move along `d_in` and one along `d_out` (unit
/// vectors): the arc piece on the turn's outer side that two straight band pieces leave open, so
/// the band has no wedge gap at a convex corner (`0161` slice 2, lead's point).
fn push_join(
    list: &mut DrawList,
    at: Point,
    (d_in, d_out): (Vec2, Vec2),
    r: f64,
    color: RgbaColor,
) {
    let cross = d_in.x * d_out.y - d_in.y * d_out.x;
    let dot = d_in.x * d_out.x + d_in.y * d_out.y;
    let turn = libm::atan2(cross, dot);
    if turn.abs() < 1e-6 {
        return;
    }
    // The outer side: right of the direction for a left turn, left for a right turn.
    let side = -turn.signum();
    let normal = |d: Vec2| Vec2::new(-d.y * side, d.x * side);
    let a0 = libm::atan2(normal(d_in).y, normal(d_in).x);
    let steps = (turn.abs() / (std::f64::consts::PI / 18.0)).ceil().max(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: at most 18 steps, a turn is within pi
    let n = steps as u32;
    let p = |k: u32| {
        let a = a0 + turn * f64::from(k) / f64::from(n);
        at.translated(Vec2::new(r * libm::cos(a), r * libm::sin(a)))
    };
    for k in 0..n {
        for position in [at, p(k), p(k + 1)] {
            list.triangles.push(Vertex { position, color });
        }
    }
}

/// The head at `t` seconds of `job`: the first move not done and how far along it the head is,
/// 0 to 1 of its time (its length: a move runs at one feed).
pub(in crate::session) fn head_fraction(job: &CncJobView, t: f64) -> Option<(usize, f64)> {
    let index = job.move_end.iter().position(|&end| end > t)?;
    let start = if index == 0 {
        0.0
    } else {
        job.move_end[index - 1]
    };
    let end = job.move_end[index];
    let f = if end > start {
        ((t - start) / (end - start)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Some((index, f))
}

/// The head at `t` seconds of `job`: the first move not done and where along it the head is.
pub(in crate::session) fn head_at(job: &CncJobView, t: f64) -> Option<(usize, WorkPoint)> {
    let moves = &job.job.moves;
    let (index, f) = head_fraction(job, t)?;
    let from = if index == 0 {
        WorkPoint::mm(0.0, 0.0, 0.0)
    } else {
        moves[index - 1].to
    };
    Some((index, point_along(from, &moves[index], f)))
}

/// The tool band of the Toolpath view, one pass at a time: a straight piece per cutting move and
/// a round join at each corner, a closed loop's last move joined to its first.
struct BandPainter {
    /// The tool radius in mm.
    r: f64,
    band: DrawList,
    /// The direction of the last cutting move of this pass, `None` at a pass start.
    last: Option<Vec2>,
    /// Where the last cutting move of this pass ended.
    end: Option<Point>,
    /// Where the pass started and its first direction.
    first: Option<(Point, Vec2)>,
}

impl BandPainter {
    /// Paints the cutting move `from` to `to`; its direction when it starts a pass (where the
    /// arrowhead goes).
    fn cut(&mut self, from: Point, to: Point) -> Option<Vec2> {
        self.band
            .extend(thick_line(from, to, 2.0 * self.r, TOOL_BAND));
        let d = from.vector_to(to);
        if d.length() <= 1e-9 {
            return None;
        }
        let d = d.normalized_to(1.0);
        self.end = Some(to);
        let start = if let Some(d_in) = self.last {
            push_join(&mut self.band, from, (d_in, d), self.r, TOOL_BAND);
            None
        } else {
            self.first = Some((from, d));
            Some(d)
        };
        self.last = Some(d);
        start
    }

    /// Ends the pass: its last move joined to its first when it ends where it started (a
    /// closed loop; not an open groove or a Pocket's rings linked at depth).
    fn close(&mut self) {
        let end = self.end.take();
        if let (Some(d_in), Some((start, d_out))) = (self.last.take(), self.first.take())
            && end.is_some_and(|e| e.vector_to(start).length() <= 1e-6)
        {
            push_join(&mut self.band, start, (d_in, d_out), self.r, TOOL_BAND);
        }
    }
}

/// The XY length in mm of the cutting moves from the start of `moves` to the next other move.
fn pass_length(moves: &[curvyo_cnc_core::Move]) -> f64 {
    let mut length = 0.0;
    let mut from: Option<WorkPoint> = None;
    for m in moves.iter().take_while(|m| m.kind == MoveKind::Cut) {
        if let Some(f) = from {
            // A pass is at one Z, so its length is its XY length.
            length += m.length_from(f);
        }
        from = Some(m.to);
    }
    length
}

/// The cutting moves of a deeper pass that retrace its loop's first pass in XY: the Toolpath view
/// looks from above, so it draws the first pass only, as its band and arrowheads already were.
#[derive(Default)]
struct Retrace {
    /// The current loop's first-pass moves.
    first: Vec<(Point, Point)>,
    /// The pass of the last cutting move.
    pass: u32,
    /// The first-pass move the current pass retraces next.
    cursor: usize,
    /// Whether the last move was a first-pass cut.
    in_first: bool,
}

impl Retrace {
    /// Whether the move `m` from `from` to `to` retraces the first pass and is not drawn.
    fn skips(&mut self, m: &curvyo_cnc_core::Move, from: Point, to: Point) -> bool {
        let first = m.kind == MoveKind::Cut && m.pass == 1;
        if first && !self.in_first {
            self.first.clear();
        }
        self.in_first = first;
        if m.kind != MoveKind::Cut {
            return false;
        }
        if m.pass != self.pass {
            self.pass = m.pass;
            self.cursor = 0;
        }
        if first {
            self.first.push((from, to));
            return false;
        }
        if self.first.get(self.cursor) == Some(&(from, to)) {
            self.cursor += 1;
            return true;
        }
        false
    }
}

impl Session {
    /// The Toolpath view of the active CNC page (criterion 11) appended to `list`: the tool
    /// centre path in the cut look over the tool band (first pass), rapids dashed, a plunge dot
    /// at each pass start, a ring at each operation's first cut, the head at the play position
    /// with everything after it pale. The moves are held per job and view scale
    /// (`held_toolpath.rs`). Whether it is pressed.
    pub(in crate::session) fn cnc_toolpath_into(
        &self,
        view: ViewTransform,
        list: &mut DrawList,
    ) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if !self.toolpath_view_pressed(page.id) {
            return false;
        }
        let job = self.held_cnc_job(&page);
        let height = page.page.size.height.as_mm();
        let origin = page.page.origin;
        // Criterion 106: the height map under the toolpath, without the tool bands (UX N48).
        let material = self.cnc_material_on(&page);
        if material {
            let size = (page.page.size.width.as_mm(), height);
            let device = self.view().scale() * self.device_pixel_ratio.max(f64::MIN_POSITIVE);
            self.with_cnc_map(&job, |map, map_job, source| {
                self.manufacturing.cnc.material.tiles.append(
                    map,
                    source,
                    map_job.deepest(),
                    (origin, size, device),
                    list,
                );
            });
        }
        let at = |w: WorkPoint| {
            let p = work_to_page(w, height);
            Point::new(origin.x + p.x, origin.y + p.y)
        };
        let diameter = job
            .list_index
            .first()
            .and_then(|&l| page.operations.get(l))
            .map_or(page.tools[0].diameter.get(), |op| {
                page.tool(&page.settings_of(op).0.tool).diameter.get()
            });
        let head = self
            .manufacturing
            .cnc
            .play
            .and_then(|t| head_at(&job, t))
            .map(|(index, w)| ToolpathHead { index, at: at(w) });
        let own = (
            point_bits(origin),
            height.to_bits(),
            diameter.to_bits(),
            material,
        );
        let key = HeldKey::new(page.id, &job.job, view, head.is_some(), own);
        let kept = self.held_toolpath(key, &job.job, || {
            let r = if material { None } else { Some(diameter / 2.0) };
            cnc_held(&job, &at, r, view, head.is_some())
        });
        kept.append_to(head.map(|h| h.index), list);
        self.cnc_workholding_overlay(&page, &job.job, list, 1.0 / view.scale());
        let Some(head) = head else {
            return true;
        };
        list.extend(kept.head_piece(head, view));
        let (r, px) = (diameter / 2.0, 1.0 / view.scale());
        if r / px >= 8.0 {
            const STEPS: u32 = 32;
            for k in 0..STEPS {
                let a = |k: u32| f64::from(k) * std::f64::consts::TAU / f64::from(STEPS);
                let p = |a: f64| {
                    head.at
                        .translated(Vec2::new(r * libm::cos(a), r * libm::sin(a)))
                };
                list.extend(thick_line(p(a(k)), p(a(k + 1)), px, INK));
            }
        }
        true
    }

    /// The Toolpath view of the active CNC page as its own list, `None` while it is not pressed.
    #[cfg(test)]
    pub(in crate::session) fn cnc_toolpath(&self, view: ViewTransform) -> Option<DrawList> {
        let mut list = DrawList::default();
        self.cnc_toolpath_into(view, &mut list).then_some(list)
    }
}

/// The Toolpath view's pieces as they are drawn: the look, the band, the retraced passes left
/// out, the plunge dots and the operation whose ring was placed last.
struct Drawing {
    look: ToolpathLook,
    painter: BandPainter,
    retrace: Retrace,
    dots: DrawList,
    /// Where a plunge dot is drawn: a deeper pass plunges where its first one did, and one dot
    /// there looks the same as ten (UX N7, passes share one drawn path).
    dotted: std::collections::HashSet<(u64, u64)>,
    ring_op: Option<usize>,
    /// One screen pixel in mm.
    px: f64,
}

impl Drawing {
    /// Draws the piece `m` of move `index` of `moves` from `from` to `to` (page mm).
    fn piece(
        &mut self,
        (index, m): (usize, &curvyo_cnc_core::Move),
        from: Point,
        to: Point,
        moves: &[curvyo_cnc_core::Move],
    ) {
        if self.retrace.skips(m, from, to) {
            return;
        }
        if m.kind != MoveKind::Cut {
            self.painter.close();
        }
        let stroke = match m.kind {
            MoveKind::Rapid => ToolpathStroke::Travel,
            MoveKind::Plunge => {
                if self.dotted.insert(point_bits(to)) {
                    push_disc(&mut self.dots, to, DOT_PX * self.px, INK);
                }
                if self.ring_op != Some(m.operation) {
                    self.look.rings.push(to);
                    self.ring_op = Some(m.operation);
                }
                ToolpathStroke::Cut
            }
            // A ramp leg or helix half turn: a cut stroke, no dot (the pass's plunge has it).
            MoveKind::Ramp => ToolpathStroke::Cut,
            // The spot of a reference mark is cut like a plunge, one dot at its place.
            MoveKind::Mark => {
                if self.dotted.insert(point_bits(to)) {
                    push_disc(&mut self.dots, to, DOT_PX * self.px, INK);
                }
                ToolpathStroke::Cut
            }
            MoveKind::Cut => {
                if m.pass == 1
                    && let Some(d) = self.painter.cut(from, to)
                {
                    self.look.arrows.push(ToolpathArrow {
                        index,
                        at: from,
                        direction: d,
                        length_mm: pass_length(&moves[index..]),
                        stroke: ToolpathStroke::Cut,
                    });
                }
                ToolpathStroke::Cut
            }
        };
        if from.vector_to(to).length() > 1e-9 {
            self.look.segments.push(ToolpathSegment {
                index,
                from,
                to,
                stroke,
                line: 0,
                spacing_mm: 0.0,
            });
        }
    }
}

/// The held layers of `job`'s Toolpath view with a tool of radius `r`: the band (none without
/// a radius), the pale moves when `faded`, the moves, the arrowheads and rings, the plunge dots.
fn cnc_held(
    job: &CncJobView,
    at: &dyn Fn(WorkPoint) -> Point,
    r: Option<f64>,
    view: ViewTransform,
    faded: bool,
) -> HeldParts {
    let mut d = Drawing {
        look: ToolpathLook::default(),
        painter: BandPainter {
            r: r.unwrap_or(0.0),
            band: DrawList::default(),
            last: None,
            end: None,
            first: None,
        },
        retrace: Retrace::default(),
        dots: DrawList::default(),
        dotted: std::collections::HashSet::new(),
        ring_op: None,
        px: 1.0 / view.scale(),
    };
    let moves = &job.job.moves;
    let mut work = WorkPoint::mm(0.0, 0.0, 0.0);
    let mut from = at(work);
    for (index, m) in moves.iter().enumerate() {
        // An arc is drawn as the chords the machine runs (criterion 90), each a piece of the move.
        for point in chords(work, m, ARC_TOLERANCE_MM) {
            let to = at(point);
            d.piece(
                (index, &curvyo_cnc_core::Move { to: point, ..*m }),
                from,
                to,
                moves,
            );
            from = to;
        }
        work = m.to;
    }
    d.painter.close();
    let band = if r.is_some() {
        d.painter.band
    } else {
        DrawList::default()
    };
    let mut layers = vec![HeldLayer::whole(band)];
    if faded {
        layers.push(HeldLayer::segments(&d.look.segments, view, true));
    }
    layers.push(HeldLayer::segments(&d.look.segments, view, false));
    layers.push(HeldLayer::whole(toolpath_marks(&d.look, view)));
    layers.push(HeldLayer::whole(d.dots));
    (layers, d.look.segments, Vec::new())
}
