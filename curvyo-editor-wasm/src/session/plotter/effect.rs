//! A plotter item's effect (`specs/0159-cutting-plotter` criteria 23 to 27, 38, `adrs.md` PL12,
//! S4): the knife-tip paths the job builder makes of its outlines and Perforate's lengths, cached
//! per operation and item, and their Operations view look over the casing.

use std::cell::RefCell;
use std::sync::Arc;

use curvyo_cutter_core::{DashLengths, ItemOutline, ItemPath, JobItem, OpKind, item_paths};
use curvyo_document_core::{ObjectSnapshot, OperationSnapshot, Point, Vec2, ViewTransform};
use curvyo_laser_core::job::LeafGeometry;
use curvyo_render_core::{
    DrawList, ENGRAVE_PATTERN_PX, OP_CUT, OP_INK, RgbaColor, Vertex, WAVY_WAVE_PX,
    push_pattern_line, push_thick_line, push_wave_line,
};

use super::super::Session;
use super::super::operations::family_effects::{Checked, Family, PlacedEffect};
use super::super::operations::held_ops::{HeldOp, ItemSpan, OpKey, OpLists};
use super::super::operations::held_overlay::Patches;
use super::super::operations::index::IndexedLeaf;
use super::super::output::effect_cache::EffectCache;
use super::PlotterPage;

/// The cache of the plotter's effects: an item's outlines in page mm, its paths in µm.
pub(in crate::session) type PlotterCache = RefCell<EffectCache<PathInput, Vec<ItemPath>>>;

/// What shapes an item's knife-tip paths: its outlines and Perforate's lengths, nothing else
/// (`adrs.md` S4).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct PathInput {
    /// The outlines in page mm.
    outlines: Vec<ItemOutline>,
    /// Perforate's dash and gap; `None` for a path cut whole.
    dash: Option<DashLengths>,
}

/// `--selection-casing`, white.
const CASING: RgbaColor = RgbaColor::opaque(0xFF, 0xFF, 0xFF);
/// The Draw and Score line's width in device px (UX C17, 19.3).
const DRAW_PX: f64 = 1.5;
/// Score's dots: on and off along the line in device px, a dot every 3 px (UX 19.3).
const SCORE_DOT_PX: (f64, f64) = (1.5, 1.5);
/// Deboss's solid ink line in device px (UX 20.3).
const DEBOSS_PX: f64 = 3.0;
/// Foil's ribbon in device px: a 4 px ink line with a 2 px white line over it (UX 20.3).
const FOIL_PX: (f64, f64) = (4.0, 2.0);

/// The input of a leaf in operation `op`, `None` for an operation of an unknown kind or a leaf
/// without outlines (the job runs neither).
fn input(
    op: &OperationSnapshot,
    _leaf: &IndexedLeaf,
    geometry: &LeafGeometry,
    _object: Option<&ObjectSnapshot>,
) -> Option<PathInput> {
    let kind = PlotterPage::look_kind_of(op)?;
    let outlines = super::job::outlines_of(geometry);
    let dash = PlotterPage::options_of(kind, op).0.dashes(kind);
    (!outlines.is_empty()).then_some(PathInput { outlines, dash })
}

fn build(input: &PathInput) -> Vec<ItemPath> {
    item_paths(
        &JobItem {
            outlines: input.outlines.clone(),
            stacking: 0,
            design: 0,
        },
        input.dash,
    )
}

fn shift(from: &PathInput, to: &PathInput) -> Option<Vec2> {
    if from.dash != to.dash {
        return None;
    }
    super::super::operations::family_effects::translation(
        from.outlines
            .iter()
            .map(|o| (o.anchors.as_slice(), o.closed)),
        to.outlines.iter().map(|o| (o.anchors.as_slice(), o.closed)),
    )
}

impl Session {
    /// The effects of `page`'s operations from the plotter's cache; `live` is the frame's
    /// artwork when it differs from the drawing read (`adrs.md` OV4).
    pub(in crate::session) fn plotter_effects(
        &self,
        page: &PlotterPage,
        live: Option<&[ObjectSnapshot]>,
    ) -> Option<Checked<Vec<ItemPath>>> {
        let manufacturing = self.document.manufacturing(page.id)?;
        let family = Family {
            cache: &self.manufacturing.effects.plotter,
            input: &input,
            ambient: &|_| None,
            build: &build,
            shift: &shift,
        };
        Some(self.check_effects(&manufacturing, &page.operations, live, &family))
    }

    /// How many plotter effects were built since the last call (`adrs.md` OV7).
    #[doc(hidden)]
    #[must_use]
    pub fn plotter_regenerations_for_tests(&self) -> usize {
        self.manufacturing
            .effects
            .plotter
            .borrow()
            .take_regenerated()
    }
}

/// The Operations view lines of `checked` on `page` (criteria 23, 25, 38) in `view` at its device
/// pixel ratio: per running operation in list order its casings, then its lines, a Cut 1 device
/// px `--cut`, a Perforate the same per dash with the gaps empty, a Draw 1.5 px ink, a Score
/// 1.5 px ink dots, a Wavy a red wave, a Deboss 3 px ink, an Engrave ink dash-dot, a Foil a
/// hollow ribbon (criterion 52, UX 20.3); `skip` leaves out a hidden leaf. An operation `held` drew with the same items
/// is kept, on a `live` frame a moved item carried and an edited one drawn afresh in ranges of it
/// (lead decision 2026-11-29): the lists, and per list the ranges patched.
pub(in crate::session) fn effect_lists(
    page: &PlotterPage,
    checked: &Checked<Vec<ItemPath>>,
    (view, device_px_ratio): (ViewTransform, f64),
    skip: &dyn Fn(usize) -> bool,
    (held, live): (&[HeldOp<Vec<ItemPath>>], bool),
) -> (Vec<HeldOp<Vec<ItemPath>>>, Patches) {
    let px = 1.0 / (view.scale() * device_px_ratio.max(f64::MIN_POSITIVE));
    let origin = page.page.origin;
    let mut lists = OpLists::keeping(held, live);
    let mut designs: Option<Vec<u32>> = None;
    for (op, effects) in page.operations.iter().zip(&checked.ops) {
        let Some(kind) = PlotterPage::look_kind_of(op).filter(|_| op.show && op.output) else {
            continue;
        };
        let placed: Vec<_> = effects.iter().filter(|p| !skip(p.leaf)).collect();
        let look = kind as u64;
        let key = (
            op.id,
            look,
            px.to_bits(),
            origin.x.to_bits(),
            origin.y.to_bits(),
        );
        let pen = Pen::of(kind, origin, px);
        let item = |p: &PlacedEffect<Vec<ItemPath>>| Vec::from(pen.item(p));
        lists.push(key, &placed, &item, || drawn_op(key, pen, &placed));
        let weeding = PlotterPage::options_of(kind, op).0.weeding;
        if kind.has_weeding() && weeding.is_on() {
            let designs = designs.get_or_insert_with(|| super::job::design_keys(&checked.leaves));
            let weeds = weed_effect(&placed, designs, weeding);
            if !weeds.is_empty() {
                let shown = PlacedEffect {
                    leaf: 0,
                    effect: Arc::new(weeds),
                    shift: Vec2::ZERO,
                };
                lists.push_drawn(drawn_op(
                    (op.id, WEEDING_LOOK, key.2, key.3, key.4),
                    pen,
                    &[&shown],
                ));
            }
        }
    }
    lists.finish()
}

/// The look bits of an operation's weeding list, apart from its parts' kinds.
const WEEDING_LOOK: u64 = 1 << 32;

/// The weeding paths of an operation's `placed` items as the job builds them (`0159` criteria
/// 107, 109, UX 26.2), each item moved by its drag's shift, so they follow the edit in its frame.
fn weed_effect(
    placed: &[&PlacedEffect<Vec<ItemPath>>],
    designs: &[u32],
    weeding: curvyo_cutter_core::Weeding,
) -> Vec<ItemPath> {
    let shifted: Vec<std::borrow::Cow<'_, [ItemPath]>> = placed
        .iter()
        .map(|p| {
            if p.shift == Vec2::ZERO {
                std::borrow::Cow::Borrowed(p.effect.as_slice())
            } else {
                let by = curvyo_geometry_core::PointUm::of_mm(Point::new(p.shift.x, p.shift.y));
                std::borrow::Cow::Owned(
                    p.effect
                        .iter()
                        .map(|path| ItemPath {
                            points: path
                                .points
                                .iter()
                                .map(|q| curvyo_geometry_core::PointUm::new(q.x + by.x, q.y + by.y))
                                .collect(),
                            closed: path.closed,
                            dashes: Vec::new(),
                        })
                        .collect(),
                )
            }
        })
        .collect();
    let items: Vec<(u32, &[ItemPath])> = placed
        .iter()
        .zip(&shifted)
        .map(|(p, paths)| {
            (
                designs.get(p.leaf).copied().unwrap_or(u32::MAX),
                paths.as_ref(),
            )
        })
        .collect();
    let weed = curvyo_cutter_core::weed_paths(&items, weeding);
    let open = weed.lines.into_iter().map(|points| (points, false));
    let closed = weed.boxes.into_iter().map(|points| (points, true));
    open.chain(closed)
        .map(|(points, closed)| ItemPath {
            points,
            closed,
            dashes: Vec::new(),
        })
        .collect()
}

/// The shape of a kind's line beyond its width and colour (UX 19.3, 20.3).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// A solid line.
    Solid,
    /// Score's dots `(on, off)` in mm.
    Dots(f64, f64),
    /// Engrave's dash-dot, in mm.
    DashDot([f64; 4]),
    /// Wavy's wave `(amplitude, wavelength)` in mm, centred on the line.
    Wave(f64, f64),
    /// Foil's hollow ribbon: a white line of this width over the ink.
    Hollow(f64),
}

/// How an operation of one kind draws its paths: the line width, colour and shape, and the px
/// size and the page origin.
#[derive(Debug, Clone, Copy)]
struct Pen {
    width: f64,
    color: RgbaColor,
    shape: Shape,
    px: f64,
    origin: Point,
}

impl Pen {
    fn of(kind: OpKind, origin: Point, px: f64) -> Self {
        let (width, color, shape) = match kind {
            OpKind::Cut | OpKind::Perforate => (px, OP_CUT, Shape::Solid),
            OpKind::Wavy => (
                px,
                OP_CUT,
                Shape::Wave(WAVY_WAVE_PX.0 * px, WAVY_WAVE_PX.1 * px),
            ),
            OpKind::Draw => (DRAW_PX * px, OP_INK, Shape::Solid),
            OpKind::Score => (
                DRAW_PX * px,
                OP_INK,
                Shape::Dots(SCORE_DOT_PX.0 * px, SCORE_DOT_PX.1 * px),
            ),
            OpKind::Deboss => (DEBOSS_PX * px, OP_INK, Shape::Solid),
            OpKind::EngraveLine => (
                DRAW_PX * px,
                OP_INK,
                Shape::DashDot(ENGRAVE_PATTERN_PX.map(|p| p * px)),
            ),
            OpKind::Foil => (FOIL_PX.0 * px, OP_INK, Shape::Hollow(FOIL_PX.1 * px)),
        };
        Self {
            width,
            color,
            shape,
            px,
            origin,
        }
    }

    /// The casings and the lines of one item's `placed` paths; a Foil ribbon's white lines come
    /// after all its ink, so no join covers them.
    fn item(self, placed: &PlacedEffect<Vec<ItemPath>>) -> [Vec<Vertex>; 2] {
        let (mut casings, mut lines) = (DrawList::default(), DrawList::default());
        let mut inner = DrawList::default();
        let at = |p: curvyo_geometry_core::PointUm| {
            let mm = p.to_mm();
            Point::new(
                self.origin.x + mm.x + placed.shift.x,
                self.origin.y + mm.y + placed.shift.y,
            )
        };
        for path in placed.effect.iter() {
            let mut pieces: Vec<Vec<Point>> = Vec::new();
            if path.dashes.is_empty() {
                let mut points: Vec<Point> = path.points.iter().map(|&p| at(p)).collect();
                if path.closed {
                    points.push(points[0]);
                }
                pieces.push(points);
            } else {
                pieces.extend(
                    path.dashes
                        .iter()
                        .map(|d| d.iter().map(|&p| at(p)).collect()),
                );
            }
            for piece in &pieces {
                let mut phase = 0.0;
                for (a, b) in piece.windows(2).map(|w| (w[0], w[1])) {
                    phase = self.segment((&mut casings, &mut lines, &mut inner), (a, b), phase);
                }
            }
        }
        lines.triangles.append(&mut inner.triangles);
        [casings.triangles, lines.triangles]
    }

    /// Draws `a` to `b` in the kind's shape over its casing, continuing the pattern at `phase`
    /// along a piece; returns the phase at `b`.
    fn segment(
        self,
        (casings, lines, inner): (&mut DrawList, &mut DrawList, &mut DrawList),
        (a, b): (Point, Point),
        phase: f64,
    ) -> f64 {
        let cased = self.width + 2.0 * self.px;
        match self.shape {
            Shape::Dots(on, off) => dotted(
                lines,
                casings,
                (a, b),
                phase,
                (on, off),
                (self.width, self.px),
            ),
            Shape::DashDot(pattern) => {
                push_pattern_line(casings, (a, b), cased, CASING, &pattern, phase);
                push_pattern_line(lines, (a, b), self.width, self.color, &pattern, phase)
            }
            Shape::Wave(amplitude, wavelength) => {
                let wave = (amplitude, wavelength);
                push_wave_line(casings, (a, b), cased, CASING, wave, phase);
                push_wave_line(lines, (a, b), self.width, self.color, wave, phase)
            }
            Shape::Solid | Shape::Hollow(_) => {
                push_thick_line(casings, a, b, cased, CASING);
                push_thick_line(lines, a, b, self.width, self.color);
                if let Shape::Hollow(white) = self.shape {
                    push_thick_line(inner, a, b, white, CASING);
                }
                phase
            }
        }
    }
}

/// The list of one operation's `placed` paths drawn with `pen`: its casings, then its lines.
fn drawn_op(
    key: OpKey,
    pen: Pen,
    placed: &[&PlacedEffect<Vec<ItemPath>>],
) -> HeldOp<Vec<ItemPath>> {
    let layers: Vec<[Vec<Vertex>; 2]> = placed.iter().map(|p| pen.item(p)).collect();
    let mut list = DrawList::default();
    let mut ranges: Vec<Vec<std::ops::Range<usize>>> = vec![Vec::with_capacity(2); placed.len()];
    for layer in 0..2 {
        for (item, spans) in layers.iter().zip(&mut ranges) {
            let start = list.triangles.len();
            list.triangles.extend_from_slice(&item[layer]);
            spans.push(start..list.triangles.len());
        }
    }
    let spans = placed
        .iter()
        .zip(ranges)
        .map(|(p, ranges)| ItemSpan {
            effect: Arc::clone(&p.effect),
            ranges,
        })
        .collect();
    HeldOp::new(key, list, spans)
}

/// Draws `a` to `b` as Score's ink dots `(on, off)` long, each over its casing, continuing the
/// dot pattern at `phase` along a piece; returns the phase at `b`.
fn dotted(
    lines: &mut DrawList,
    casings: &mut DrawList,
    (a, b): (Point, Point),
    phase: f64,
    (on, off): (f64, f64),
    (width, px): (f64, f64),
) -> f64 {
    let length = a.vector_to(b).length();
    let period = on + off;
    if !length.is_finite() || length <= 0.0 || period <= 0.0 {
        return phase;
    }
    let step = a.vector_to(b).scaled(1.0 / length);
    let mut at = -phase;
    while at < length {
        let (start, end) = (at.max(0.0), (at + on).min(length));
        if end > start {
            let (p, q) = (
                a.translated(step.scaled(start)),
                a.translated(step.scaled(end)),
            );
            push_thick_line(casings, p, q, width + 2.0 * px, CASING);
            push_thick_line(lines, p, q, width, OP_INK);
        }
        at += period;
    }
    (phase + length) % period
}
