//! The sewing marks of the selected items on an embroidery page (`specs/0160-embroidery`
//! criteria 105, 107, 108; `ux-notes.md` 23.1, 23.3, 23.4): which start dots, chevrons and start
//! and end markers show where, as their look draws them.

use curvyo_document_core::own_centres::OwnCentre;
use curvyo_document_core::{NodeId, Point, Vec2};
use curvyo_embroidery_core::{
    AutoSide, OpKind, StitchKind, auto_side, closed_start, outline_points,
};
use curvyo_render_core::{DrawList, RgbaColor, Vertex, thick_line};

use super::super::Session;
use super::super::operations::path_marks::{ACCENT, RING_PX, chevron, start_triangle};
use super::EmbroideryPage;
use super::centres::in_box;
use super::draw::push_disc;
use super::item_sewing::{Marker, Selected};
use super::job::{EmbroideryJob, PlanBuild};
use super::marker_drag::MarkerDrag;
use super::marks_geometry::{block_chevrons, heading, nearest_on, point_at};

/// Beyond this many selected items no mark shows (the handle limit of `0139`).
const MAX_ITEMS: usize = 50;
/// A path or area smaller than this on screen shows no marker (UX 23.1, 23.4).
const MIN_PX: f64 = 48.0;
/// The End square's side (UX 23.4, E43).
const SQUARE_PX: f64 = 9.0;
/// The start dot's radius and its white casing (UX 23.1).
const DOT_PX: f64 = 3.0;
const DOT_CASING_PX: f64 = 1.5;
/// The Start triangle's tip points to the first needle point this far on, along the first row.
const FIRST_ROW_MM: f64 = 2.0;
/// `--toolbar-icon`, the ink.
const INK: RgbaColor = RgbaColor::opaque(0x3A, 0x3A, 0x3F);

/// Which marker of which item in which operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Which {
    /// The start of the item's closed outline at this index.
    Outline(usize),
    /// A fill's Start or End.
    Fill(Marker),
}

/// A marker's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct MarkerRef {
    pub(super) op: NodeId,
    pub(super) key: String,
    pub(super) which: Which,
}

/// A marker's form: the Start triangle or the End square (E43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum MarkerShape {
    Triangle,
    Square,
}

/// What a marker moves along: a closed line's ring (document mm, ending on its first point) or a
/// fill's area (its rings in document mm).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum MarkerPath {
    Ring {
        ring: Vec<Point>,
        nodes: Vec<f64>,
        total: f64,
        reversed: bool,
    },
    Area {
        rings: Vec<Vec<Point>>,
    },
}

/// One marker drawn now.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct SewingMarker {
    pub(in crate::session) at: MarkerRef,
    /// Where it sits, document mm.
    pub(in crate::session) point: Point,
    /// The triangle's tip direction, unit length.
    pub(in crate::session) direction: (f64, f64),
    pub(in crate::session) shape: MarkerShape,
    /// Whether it is set (not Automatic).
    pub(in crate::session) set: bool,
    pub(super) path: MarkerPath,
}

/// The sewing marks of the selected items, document mm.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::session) struct SewingMarks {
    /// A start dot at each line block's first needle point.
    pub(in crate::session) dots: Vec<Point>,
    /// Chevrons along each line block, unit directions.
    pub(in crate::session) chevrons: Vec<(Point, Vec2)>,
    pub(in crate::session) markers: Vec<SewingMarker>,
}

pub(super) fn document(origin: Point, p: Point) -> Point {
    Point::new(origin.x + p.x, origin.y + p.y)
}

/// The needle points (document mm) of each block of the item `node` in plan operation `plan_op`.
fn item_blocks(
    job: &EmbroideryJob,
    plan_op: usize,
    node: NodeId,
    centre: Point,
) -> Vec<Vec<Point>> {
    job.plan
        .blocks
        .iter()
        .filter(|b| {
            b.operation == plan_op
                && job.nodes[plan_op].get(b.item).copied().flatten() == Some(node)
        })
        .map(|b| {
            job.plan.stitches[b.stitches.clone()]
                .iter()
                .filter(|s| s.kind == StitchKind::Normal)
                .map(|s| Point::new(centre.x + s.at.x.mm(), centre.y - s.at.y.mm()))
                .collect()
        })
        .collect()
}

/// A fill item's Start and, where its kind takes one, End markers (UX 23.4): set ones in its box,
/// Automatic ones at its first and last needle point; none on an area under 48 screen px.
fn fill_markers(
    item: &Selected,
    op: NodeId,
    kind: OpKind,
    blocks: &[Vec<Point>],
    origin: Point,
    scale: f64,
) -> Vec<SewingMarker> {
    let Some((lo, hi)) = item.bounds else {
        return Vec::new();
    };
    if (hi.x - lo.x).max(hi.y - lo.y) * scale < MIN_PX {
        return Vec::new();
    }
    let rings: Vec<Vec<Point>> = item
        .item
        .outlines
        .iter()
        .map(|o| {
            outline_points(o)
                .into_iter()
                .map(|p| document(origin, p))
                .collect()
        })
        .collect();
    let box_point = |c: OwnCentre| document(origin, in_box(c, (lo, hi)));
    let direction = blocks
        .first()
        .map_or((1.0, 0.0), |b| heading(b, 0, FIRST_ROW_MM));
    let mut out = Vec::new();
    let mut push = |marker: Marker, set: Option<Point>, auto: Option<Point>| {
        if let Some(point) = set.or(auto) {
            out.push(SewingMarker {
                at: MarkerRef {
                    op,
                    key: item.key.clone(),
                    which: Which::Fill(marker),
                },
                point,
                direction,
                shape: match marker {
                    Marker::Start => MarkerShape::Triangle,
                    Marker::End => MarkerShape::Square,
                },
                set: set.is_some(),
                path: MarkerPath::Area {
                    rings: rings.clone(),
                },
            });
        }
    };
    let first = blocks.first().and_then(|b| b.first().copied());
    push(Marker::Start, item.ends.start.map(box_point), first);
    if kind.takes_end() {
        let last = blocks.last().and_then(|b| b.last().copied());
        push(Marker::End, item.ends.end.map(box_point), last);
    }
    out
}

/// The start markers of a line item's closed outlines (UX 23.3), where `side` puts an Automatic
/// one; none on a path under 48 screen px.
fn ring_markers(
    item: &Selected,
    op: NodeId,
    side: AutoSide,
    origin: Point,
    scale: f64,
) -> Vec<SewingMarker> {
    let mut out = Vec::new();
    for (i, outline) in item.item.outlines.iter().enumerate() {
        let entry = item.entries.get(&i.to_string());
        let Some(start) = closed_start(outline, entry, side) else {
            continue;
        };
        let ring: Vec<Point> = start.ring.iter().map(|&p| document(origin, p)).collect();
        let total: f64 = ring.windows(2).map(|w| w[0].vector_to(w[1]).length()).sum();
        if total * scale < MIN_PX {
            continue;
        }
        let nodes = outline
            .anchors
            .iter()
            .map(|a| nearest_on(&ring, document(origin, a.0)).0)
            .collect();
        let (point, (dx, dy)) = point_at(&ring, start.arc);
        out.push(SewingMarker {
            at: MarkerRef {
                op,
                key: item.key.clone(),
                which: Which::Outline(i),
            },
            point,
            direction: if start.reversed { (-dx, -dy) } else { (dx, dy) },
            shape: MarkerShape::Triangle,
            set: entry.and_then(|e| e.start).is_some(),
            path: MarkerPath::Ring {
                ring,
                nodes,
                total,
                reversed: start.reversed,
            },
        });
    }
    out
}

impl Session {
    /// The marks of the selected items of the active embroidery page: none in the Toolpath view,
    /// during a transform drag or beyond 50 items.
    pub(in crate::session) fn sewing_marks(&self) -> SewingMarks {
        let mut marks = SewingMarks::default();
        if self.selection.ids().is_empty()
            || self.toolpath_view_on()
            || self.select.drag_in_flight()
        {
            return marks;
        }
        let Some(page) = self.active_embroidery() else {
            return marks;
        };
        let scale = self.view().scale();
        let selected: Vec<_> = page
            .operations
            .iter()
            .filter_map(|op| Some((op, EmbroideryPage::kind_of(op)?)))
            .map(|(op, kind)| (op, kind, self.selected_in(&page, op)))
            .filter(|(_, _, items)| !items.is_empty())
            .collect();
        let count: usize = selected.iter().map(|(_, _, items)| items.len()).sum();
        if count == 0 || count > MAX_ITEMS || scale <= 0.0 {
            return marks;
        }
        let job = self.embroidery_job(&page, PlanBuild::Cached);
        let origin = page.page.origin;
        for (op, kind, items) in selected {
            let side = auto_side(EmbroideryPage::sewing_of(op).0.order);
            let plan_op = job
                .list_index
                .iter()
                .position(|&l| page.operations.get(l).is_some_and(|o| o.id == op.id));
            for item in items {
                let blocks = plan_op
                    .map(|o| item_blocks(&job, o, item.node, page.centre()))
                    .unwrap_or_default();
                if kind.is_fill() {
                    let markers = fill_markers(&item, op.id, kind, &blocks, origin, scale);
                    marks.markers.extend(markers);
                    continue;
                }
                // A closed line shows its start marker at the entry, no dot under it (UX 23.1).
                let rings = if kind == OpKind::SatinColumn {
                    Vec::new()
                } else {
                    ring_markers(&item, op.id, side, origin, scale)
                };
                let closed =
                    item.item.outlines.iter().all(|o| o.closed) && kind != OpKind::SatinColumn;
                marks.markers.extend(rings);
                for block in &blocks {
                    if !closed && let Some(&first) = block.first() {
                        marks.dots.push(first);
                    }
                    marks.chevrons.extend(block_chevrons(block, scale));
                }
            }
        }
        marks
    }

    /// The sewing marks over the drawing (UX 23.1, 23.3, 23.4): the start dots and chevrons in
    /// the Operations view, the markers solid when set, held or current.
    pub(in crate::session) fn sewing_marks_draw_list(&self) -> DrawList {
        let mut list = DrawList::default();
        let scale = self.view().scale();
        if scale <= 0.0 || self.active_embroidery().is_none() {
            return list;
        }
        let marks = self.sewing_marks();
        if self.operations_view_on() {
            for &dot in &marks.dots {
                push_disc(
                    &mut list,
                    dot,
                    (DOT_PX + DOT_CASING_PX) / scale,
                    RgbaColor::WHITE,
                );
                push_disc(&mut list, dot, DOT_PX / scale, INK);
            }
            for &(at, d) in &marks.chevrons {
                chevron(&mut list, at, (d.x, d.y), scale);
            }
        }
        let state = &self.manufacturing.embroidery.markers;
        for marker in &marks.markers {
            let held = state.drag.as_ref().filter(|d| d.marker.at == marker.at);
            let (point, direction) = held.map_or((marker.point, marker.direction), MarkerDrag::now);
            let solid = marker.set || held.is_some() || state.current.as_ref() == Some(&marker.at);
            match marker.shape {
                MarkerShape::Triangle => start_triangle(&mut list, point, direction, scale, solid),
                MarkerShape::Square => push_square(&mut list, point, scale, solid),
            }
        }
        list
    }
}

/// The End square at `at`: solid `--accent`, or white with an accent ring.
fn push_square(list: &mut DrawList, at: Point, scale: f64, solid: bool) {
    let h = SQUARE_PX / 2.0 / scale;
    let corners = [
        Point::new(at.x - h, at.y - h),
        Point::new(at.x + h, at.y - h),
        Point::new(at.x + h, at.y + h),
        Point::new(at.x - h, at.y + h),
    ];
    let fill = if solid { ACCENT } else { RgbaColor::WHITE };
    for k in [0, 1, 2, 0, 2, 3] {
        list.triangles.push(Vertex {
            position: corners[k],
            color: fill,
        });
    }
    if !solid {
        for k in 0..4 {
            list.extend(thick_line(
                corners[k],
                corners[(k + 1) % 4],
                RING_PX / scale,
                ACCENT,
            ));
        }
    }
}
