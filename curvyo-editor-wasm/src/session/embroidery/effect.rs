//! An embroidery item's stitches (`specs/0160-embroidery` criteria 24 to 31, `adrs.md` EM11): the
//! needle points the stitch builder makes of it in its operation, cached per operation and item,
//! and their Operations view look, each stitch in the thread colour over the thread casing.

use std::cell::RefCell;

use curvyo_document_core::{NodeId, ObjectSnapshot, OperationSnapshot, Point, Vec2, ViewTransform};
use curvyo_embroidery_core::{
    EmbroiderySettings, ItemStitches, Mm, OpKind, PlanItem, TenthMm, item_stitches,
};
use curvyo_laser_core::job::LeafGeometry;
use curvyo_render_core::{DrawList, RgbaColor, push_thick_line};

use super::super::Session;
use super::super::object_cache::DocumentRead;
use super::super::operations::family_effects::{Checked, Family, translation};
use super::super::operations::index::IndexedLeaf;
use super::super::output::effect_cache::EffectCache;
use super::EmbroideryPage;

/// What an item's stitches are made from (`adrs.md` EM11): not its thread, name, Show, Output or
/// list position.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct StitchInput {
    /// The outlines in page mm and the stroke width (its stacking is 0).
    item: PlanItem,
    /// The operation's kind.
    kind: OpKind,
    /// The operation's numbers.
    settings: EmbroiderySettings,
    /// The work-area centre in page mm, the frame the 0.1 mm rounding counts from.
    centre: Point,
    /// The machine's longest stitch.
    max_stitch: TenthMm,
    /// The operation's order settings: Order, Travel and Ties shape the item's stitches
    /// (`adrs.md` EM43).
    sewing: curvyo_embroidery_core::SewingOrder,
    /// The operation's motif, sett and grid origin (`specs/0160` criteria 147, 149 to 151).
    pattern: curvyo_embroidery_core::PatternInput,
}

/// The cache of the embroidery page's stitches.
pub(in crate::session) type StitchCache = RefCell<EffectCache<StitchInput, ItemStitches>>;

/// A stitch's width on the page in mm (UX 17.1): the thread, never thinner than a device pixel.
const THREAD_MM: f64 = 0.4;

/// The width profile of a path `object` (`specs/0110`), empty for any other object or a
/// constant width: a Satin column's local width (`specs/0160` criterion 56 (c), EM26).
pub(super) fn width_points_of(object: &ObjectSnapshot) -> Vec<curvyo_geometry_core::WidthPoint> {
    let ObjectSnapshot::Path(path) = object else {
        return Vec::new();
    };
    path.width_points
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            curvyo_geometry_core::WidthPoint::new(i as u128, w.position, w.multiplier, path.closed)
        })
        .collect()
}

/// The stroke width of `object` in mm, 0 with its stroke off (the satin's column width).
fn stroke_mm(object: &ObjectSnapshot) -> f64 {
    let stroke = &object.style().stroke;
    if stroke.enabled {
        stroke.width.as_mm()
    } else {
        0.0
    }
}

fn build(input: &StitchInput) -> ItemStitches {
    item_stitches(
        (input.kind, input.settings, &input.pattern),
        input.sewing,
        &input.item,
        input.centre,
        input.max_stitch,
    )
}

fn shift(from: &StitchInput, to: &StitchInput) -> Option<Vec2> {
    // A Guided area's rows hang on its guide, which need not move with it.
    // A Cross stitch's grid stays at the page origin, so its crosses do not move with the area.
    let same = from.kind == to.kind
        && from.kind != OpKind::CrossStitch
        && from.pattern == to.pattern
        && from.settings == to.settings
        && from.centre == to.centre
        && from.max_stitch == to.max_stitch
        && from.sewing == to.sewing
        && from.item.sewing.entries == to.item.sewing.entries
        && from.item.stroke_width == to.item.stroke_width
        && from.item.width_points == to.item.width_points
        && from.item.guide.is_none()
        && to.item.guide.is_none()
        && from.item.centre.is_some() == to.item.centre.is_some();
    if !same {
        return None;
    }
    let by = translation(
        from.item
            .outlines
            .iter()
            .map(|o| (o.anchors.as_slice(), o.closed)),
        to.item
            .outlines
            .iter()
            .map(|o| (o.anchors.as_slice(), o.closed)),
    )?;
    // An own centre and the fill markers move with their item (criteria 84, 108); a dragged
    // one regenerates.
    let pairs = [
        (from.item.centre, to.item.centre),
        (from.item.sewing.fill_start, to.item.sewing.fill_start),
        (from.item.sewing.fill_end, to.item.sewing.fill_end),
    ];
    for pair in pairs {
        match pair {
            (Some(a), Some(b)) => {
                let moved = a.vector_to(b);
                if (moved.x - by.x).abs() > 1e-9 || (moved.y - by.y).abs() > 1e-9 {
                    return None;
                }
            }
            (None, None) => {}
            _ => return None,
        }
    }
    Some(by)
}

impl Session {
    /// The stitch input of a leaf in `op` on `page`, `None` for an unknown kind or a leaf with no
    /// outline (an image), and for a live `object` that is a variable stroke's drawn outline: the
    /// frame draws a path with a width profile as its filled outline, which is no centre line to
    /// sew, so such an item keeps its committed stitches (`specs/0160` criterion 64). The leaf's
    /// committed node comes from the drawing `read`, not out of the document again (`0160`
    /// criterion 45: a path of 10,000 nodes).
    fn stitch_input(
        &self,
        page: &EmbroideryPage,
        op: &OperationSnapshot,
        (leaf, geometry, object): (&IndexedLeaf, &LeafGeometry, Option<&ObjectSnapshot>),
        (guides, centres, records, read): (
            &super::guides::Guides,
            &super::centres::CentreRecords,
            &super::sewing::SewingRecords,
            &DocumentRead,
        ),
        pattern: Option<&super::patterns::OpPattern>,
    ) -> Option<StitchInput> {
        let kind = EmbroideryPage::kind_of(op)?;
        // `adrs.md` EM52: the motif item is never sewn by its own operation.
        let pattern = pattern.cloned().unwrap_or_default();
        if pattern.motif.is_some() && super::super::output::select_id(leaf) == pattern.motif {
            return None;
        }
        let outlines = super::job::outlines_of(geometry);
        if outlines.is_empty() {
            return None;
        }
        let node = super::super::output::select_id(leaf).and_then(|id: NodeId| read.clones.get(id));
        let committed = || node.map_or_else(Vec::new, width_points_of);
        let width_points = match object {
            None => committed(),
            Some(live) => {
                let own = width_points_of(live);
                if own.is_empty() && !committed().is_empty() {
                    return None;
                }
                own
            }
        };
        let width = object.or(node).map_or(0.0, stroke_mm);
        let lettering = self.lettering_of(object.or(node), outlines.len());
        let mut item = PlanItem {
            outlines,
            stroke_width: Mm::saturating(width),
            width_points,
            stacking: 0,
            guide: Self::guide_of(guides, op.id, leaf),
            centre: None,
            sewing: curvyo_embroidery_core::ItemSewing::default(),
            lettering,
        };
        item.centre = self.own_centre_of(centres, op, leaf, &item).0;
        item.sewing = super::sewing::item_sewing(records, op, leaf, &item).0;
        if let Some(key) = super::centres::target_key(op, leaf) {
            self.live_marker_sewing(op.id, &key, page.page.origin, &mut item.sewing);
        }
        Some(StitchInput {
            item,
            sewing: EmbroideryPage::sewing_of(op).0,
            kind,
            settings: page.effective(kind, op).0,
            centre: page.page_centre(),
            max_stitch: page.copy.values.max_stitch,
            pattern: pattern.input,
        })
    }

    /// The stitches of `page`'s operations from the embroidery cache; `live` is the frame's
    /// artwork when it differs from the drawing read (`adrs.md` OV4).
    pub(in crate::session) fn embroidery_effects(
        &self,
        page: &EmbroideryPage,
        live: Option<&[ObjectSnapshot]>,
    ) -> Option<Checked<ItemStitches>> {
        let manufacturing = self.document.manufacturing(page.id)?;
        let guides = self.embroidery_guides(page);
        let centres = self.centre_records(page);
        let records = self.sewing_records(page);
        let read = self.document_read();
        let patterns: std::collections::HashMap<NodeId, super::patterns::OpPattern> = page
            .operations
            .iter()
            .map(|op| op.id)
            .zip(self.embroidery_patterns(page, &manufacturing))
            .collect();
        let input = |op: &OperationSnapshot,
                     leaf: &IndexedLeaf,
                     geometry: &LeafGeometry,
                     object: Option<&ObjectSnapshot>| {
            self.stitch_input(
                page,
                op,
                (leaf, geometry, object),
                (&guides, &centres, &records, &read),
                patterns.get(&op.id),
            )
        };
        let family = Family {
            cache: &self.manufacturing.effects.embroidery,
            input: &input,
            ambient: &|_| None,
            build: &build,
            shift: &shift,
        };
        Some(self.check_effects(&manufacturing, &page.operations, live, &family))
    }

    /// How many items' stitches were built since the last call (`adrs.md` EM11).
    #[doc(hidden)]
    #[must_use]
    pub fn stitch_regenerations_for_tests(&self) -> usize {
        self.manufacturing
            .effects
            .embroidery
            .borrow()
            .take_regenerated()
    }
}

/// The Operations view stitches of `checked` on `page` (criteria 24, 25): per running operation
/// in list order and per item, the casings of its stitches, then the stitches in the thread,
/// `max(0.4 mm, 1 device px)` wide, a Manual item's needle points as dots after them; `skip`
/// leaves out a hidden leaf.
pub(in crate::session) fn effect_list(
    page: &EmbroideryPage,
    checked: &Checked<ItemStitches>,
    view: ViewTransform,
    device_px_ratio: f64,
    skip: &dyn Fn(usize) -> bool,
) -> DrawList {
    let px = 1.0 / (view.scale() * device_px_ratio.max(f64::MIN_POSITIVE));
    let width = THREAD_MM.max(px);
    let centre = page.centre();
    let mut list = DrawList::default();
    let mut guides: Vec<(Vec<Point>, RgbaColor, RgbaColor)> = Vec::new();
    for (op, effects) in page.operations.iter().zip(&checked.ops) {
        let Some(kind) = EmbroideryPage::kind_of(op).filter(|_| op.show && op.output) else {
            continue;
        };
        let thread = super::draw::rgba(EmbroideryPage::settings_of(kind, op).1);
        let casing = super::draw::casing(thread);
        for placed in effects.iter().filter(|p| !skip(p.leaf)) {
            let at = |p: curvyo_embroidery_core::StitchPoint| {
                Point::new(
                    centre.x + p.x.mm() + placed.shift.x,
                    centre.y - p.y.mm() + placed.shift.y,
                )
            };
            let mut lines = DrawList::default();
            // `specs/0160` criterion 151: a Tartan's runs carry their own threads.
            let own = EmbroideryPage::settings_of(kind, op).1;
            for (k, run) in placed.effect.runs.iter().enumerate() {
                let (thread, casing) = if placed.effect.colours.is_empty() {
                    (thread, casing)
                } else {
                    let t = super::draw::rgba(placed.effect.thread_of(k, own));
                    (t, super::draw::casing(t))
                };
                for pair in run.windows(2) {
                    let (a, b) = (at(pair[0]), at(pair[1]));
                    push_thick_line(&mut list, a, b, width + 2.0 * px, casing);
                    push_thick_line(&mut lines, a, b, width, thread);
                }
            }
            list.extend(lines);
            for line in &placed.effect.guide_line {
                let points: Vec<Point> = line.iter().map(|&p| at(p)).collect();
                guides.push((points, thread, casing));
            }
            if kind == OpKind::Manual {
                needle_dots(
                    &mut list,
                    placed.effect.runs.iter().flatten().map(|&p| at(p)),
                    px,
                    (thread, casing),
                );
            }
        }
    }
    // UX 21.8: the guide lines after every stitch, dashed 8 on 4 screen px, 1 device px in the
    // thread over a 3 device px casing.
    let dash = |points: &[Point]| dashes(points, 8.0 / view.scale(), 4.0 / view.scale());
    for (points, thread, casing) in &guides {
        let pieces = dash(points);
        for &(a, b) in &pieces {
            push_thick_line(&mut list, a, b, 3.0 * px, *casing);
        }
        for &(a, b) in &pieces {
            push_thick_line(&mut list, a, b, px, *thread);
        }
    }
    list
}

/// The dashes of the polyline `points`, `on` long with `off` between them, from its start; a
/// dash that turns a corner is split there.
pub(super) fn dashes(points: &[Point], on: f64, off: f64) -> Vec<(Point, Point)> {
    let mut out = Vec::new();
    if on <= 0.0 || off <= 0.0 {
        return out;
    }
    // Where in the on-off period the walk is.
    let mut phase = 0.0;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = a.vector_to(b).length();
        let at = |t: f64| {
            Point::new(
                a.x + (b.x - a.x) * t / length,
                a.y + (b.y - a.y) * t / length,
            )
        };
        let mut t = 0.0;
        while t < length {
            let in_dash = phase < on;
            let left = if in_dash {
                on - phase
            } else {
                on + off - phase
            };
            let step = left.min(length - t);
            if in_dash {
                out.push((at(t), at(t + step)));
            }
            t += step;
            phase = (phase + step) % (on + off);
        }
    }
    out
}

/// Manual's needle points (criterion 40, UX 18.3): a 2 device px square in the thread at each
/// point over a 1 device px casing, all after the item's stitches.
fn needle_dots(
    list: &mut DrawList,
    points: impl Iterator<Item = Point> + Clone,
    px: f64,
    (thread, casing): (RgbaColor, RgbaColor),
) {
    let square = |list: &mut DrawList, p: Point, half: f64, color: RgbaColor| {
        let (a, b) = (
            Point::new(p.x - half, p.y - half),
            Point::new(p.x + half, p.y + half),
        );
        push_thick_line(
            list,
            Point::new(a.x, p.y),
            Point::new(b.x, p.y),
            b.y - a.y,
            color,
        );
    };
    for p in points.clone() {
        square(list, p, 2.0 * px, casing);
    }
    for p in points {
        square(list, p, px, thread);
    }
}
