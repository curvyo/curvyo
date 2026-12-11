//! A CNC item's cut (`specs/0161-cnc-output` criteria 24 to 29, 42 and 55, `adrs.md` CN12, CN13,
//! CN20): what a Profile (with its tabs), Pocket, Drill or V-carve makes of it, cached per
//! operation and item with the area its tool cuts at Z 0 (a Profile's band broken over its tabs,
//! a Pocket's cleared area, a Drill's disc, a V-carve's carved area), drawn in the Operations
//! view.

use std::cell::RefCell;
use std::sync::Arc;

use curvyo_cnc_core::{
    AngleDeg, ClearPlan, Depth, ItemLoops, ItemOutline, OpKind, OwnMillTabs, ProfileTabs, Side,
    TabCount, TabWidth, TipMm, Tool, ToolDiameter, ToolKind, band_of_pieces, band_rings,
    band_rings_of_width, clear_band, cut_pieces, drill_point, item_loops, place_tabs, pocket_band,
    pocket_item, profile_loops, vcarve,
};
use curvyo_document_core::{ObjectSnapshot, OperationSnapshot, Point, Vec2, ViewTransform};
use curvyo_laser_core::job::LeafGeometry;
use curvyo_render_core::{DrawList, OP_CUT, OP_INK, RgbaColor, fill_rings, push_thick_line};

use super::super::Session;
use super::super::operations::family_effects::{Checked, Family, PlacedEffect, translation};
use super::super::operations::held_ops::{HeldOp, ItemSpan, OpKey, OpLists};
use super::super::operations::held_overlay::Patches;
use super::super::operations::index::IndexedLeaf;
use super::super::output::effect_cache::EffectCache;
use super::CncPage;
use super::cut_helpers::{disc, offset_rings, tab_bars};
use super::cut_plan::cut_plan;
use super::flat_effect as flat;

/// What an operation's cut of an item is made from (CN12, CN20): the kind, a Profile's side and
/// tabs with the item's own tabs, the tool's kind, diameter, angle and tip, a Pocket's
/// step-over, a V-carve's Max depth and a ball end mill's or V-bit's depth; not a flat tool's
/// depth, step-down, peck, feeds, direction or the tab height.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct CutInput {
    /// The outlines in page mm.
    outlines: Vec<ItemOutline>,
    /// The numbers the cut is made from.
    numbers: CutNumbers,
    /// A Profile's item's own tabs (the operation's placement elsewhere).
    own: OwnMillTabs,
    /// A multi-pass Pocket's units with what moves no path held fixed (`pass_job::cut_units`);
    /// empty otherwise.
    units: Vec<(curvyo_cnc_core::OperationSettings, Tool)>,
}

/// The numbers of an operation its cuts are made from; another kind's fields stay at their
/// defaults, so they never tell two inputs apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::session) struct CutNumbers {
    /// The kind.
    kind: OpKind,
    /// A Profile's side.
    side: Side,
    /// The tool's kind.
    tool: ToolKind,
    /// The tool's diameter in mm.
    diameter: f64,
    /// A V-bit's angle and tip.
    angle: AngleDeg,
    tip: TipMm,
    /// A V-carve's Max depth, a ball end mill's or V-bit's depth; 0 otherwise, in mm.
    depth: f64,
    /// A Pocket's clearing, step-over, Offset and Leave (criteria 136 to 147, CN53).
    clear: Option<ClearPlan>,
    /// A Profile's tab count, width and Skip inner shapes.
    tabs: Option<(TabCount, TabWidth, bool)>,
    /// The numbers Face, Bore, Chamfer and Dogbone slot cut from (`flat_effect`).
    flat: Option<super::flat_effect::FlatCut>,
}

impl CutNumbers {
    /// The tool the numbers name.
    fn tool(&self) -> Tool {
        let mut tool = Tool::new_of(self.tool, "");
        if let Some(d) = ToolDiameter::new(self.diameter) {
            tool.diameter = d;
        }
        tool.angle = self.angle;
        tool.tip = self.tip;
        tool
    }
}

/// An operation's cut of one item in page mm.
#[derive(Debug)]
pub(in crate::session) struct CutEffect {
    /// The tool-centre paths, rings or point, as the job reads them.
    pub(in crate::session) loops: ItemLoops,
    /// A multi-pass Pocket's loops per unit, as the job reads them (criterion 152).
    pub(in crate::session) unit_loops: Vec<ItemLoops>,
    /// The rings bounding the area cut (even-odd), in page mm.
    pub(in crate::session) band: Vec<Vec<Point>>,
    /// A Pocket's offset area's outline when its Offset is not 0, in page mm.
    pub(in crate::session) offset_outline: Vec<Vec<Point>>,
    /// The tool's radius in mm (a Plunge's holes are drawn as rings of it).
    radius: f64,
    /// A Profile's tabs placed per outline (for "Placed: 3 per path").
    pub(in crate::session) placed: Vec<usize>,
    /// A Profile's tab bars: the middle, the path's direction there and the band's width.
    bars: Vec<(Point, Vec2, f64)>,
    /// The item's contours, flattened, each with whether it is closed.
    pub(in crate::session) outlines: Vec<(Vec<Point>, bool)>,
    /// Its layers as last drawn.
    drawn: std::sync::Mutex<Drawn>,
}

/// The cache of the CNC page's cuts.
pub(in crate::session) type CutCache = RefCell<EffectCache<CutInput, CutEffect>>;

/// `--tool-band`: `--cut` at 20 %, with real alpha (UX 17.2).
const TOOL_BAND: RgbaColor = OP_CUT.with_alpha(51);
/// `--selection-casing`, white.
const CASING: RgbaColor = RgbaColor::opaque(0xFF, 0xFF, 0xFF);
/// A Drill cross's arm, in screen px each side of the point (UX 18.3, N23).
const CROSS_ARM_PX: f64 = 4.0;
/// The shortest tab bar, in screen px (UX 19.2).
const TAB_BAR_MIN_PX: f64 = 8.0;

/// The loops an operation's cut makes of one item and, for a Profile, how many tabs were placed
/// per outline.
fn loops_of(input: &CutInput, tool: &Tool) -> (ItemLoops, Vec<usize>) {
    let n = input.numbers;
    let radius = n.diameter / 2.0;
    let mut placed = Vec::new();
    let loops = match n.kind {
        OpKind::Profile if matches!(input.own, OwnMillTabs::Damaged) => {
            ItemLoops::Loops(Vec::new())
        }
        OpKind::Profile => {
            let mut loops = profile_loops(&input.outlines, n.side, radius);
            if let (ItemLoops::Loops(l), Some((count, width, skip_inner))) = (&mut loops, n.tabs)
                && (count.get() > 0 || matches!(input.own, OwnMillTabs::Own(_)))
            {
                let tabs = ProfileTabs {
                    count,
                    width,
                    skip_inner,
                };
                placed = place_tabs(&input.outlines, l, &tabs, &input.own, n.diameter);
            }
            loops
        }
        OpKind::Pocket => n.clear.map_or(ItemLoops::TooNarrow, |plan| {
            pocket_item(&input.outlines, &plan)
        }),
        OpKind::Drill => drill_point(&input.outlines, n.diameter),
        OpKind::VCarve | OpKind::Chamfer if n.tool != ToolKind::VBit => {
            ItemLoops::Loops(Vec::new())
        }
        OpKind::VCarve => Depth::new(n.depth).map_or(ItemLoops::TooNarrow, |max| {
            vcarve(&input.outlines, tool, max)
        }),
        OpKind::Face | OpKind::Bore | OpKind::Chamfer | OpKind::Dogbone => flat::loops(
            n.kind,
            n.flat,
            &input.outlines,
            (radius, n.side, n.tip.get()),
        )
        .unwrap_or(ItemLoops::Gone),
    };
    (loops, placed)
}

fn build(input: &CutInput) -> CutEffect {
    let n = input.numbers;
    let radius = n.diameter / 2.0;
    let tool = n.tool();
    let (loops, placed) = loops_of(input, &tool);
    let unit_loops: Vec<ItemLoops> = input
        .units
        .iter()
        .map(|(s, t)| item_loops(&input.outlines, s, t, &OwnMillTabs::Operation))
        .collect();
    // A ball end mill and a V-bit cut narrower at Z 0 than their diameter (criterion 55).
    let width = if matches!(n.tool, ToolKind::Ball | ToolKind::VBit) {
        tool.cut_width_at(n.depth)
    } else {
        n.diameter
    };
    let mut bars = Vec::new();
    let band = match &loops {
        ItemLoops::Loops(_) if n.kind == OpKind::Chamfer => {
            flat::band(&loops, radius, width).unwrap_or_default()
        }
        ItemLoops::Raster(_) | ItemLoops::Bore(_) | ItemLoops::Slot(_) => {
            flat::band(&loops, radius, width).unwrap_or_default()
        }
        ItemLoops::Loops(l) if l.iter().any(|l| !l.lifts.is_empty()) => {
            for l in l {
                bars.extend(tab_bars(l, width));
            }
            let pieces: Vec<(Vec<Point>, bool)> = l.iter().flat_map(cut_pieces).collect();
            band_of_pieces(&pieces, width)
        }
        ItemLoops::Loops(_) => band_rings_of_width(&input.outlines, n.side, radius, width),
        ItemLoops::Rings(rings) => pocket_band(rings, radius),
        ItemLoops::Point(p) => vec![disc(p.at, radius)],
        ItemLoops::Carve(c) => band_rings(&input.outlines, Side::Inside, c.r_cap),
        // Holes alone clear their discs; with a finish the whole region (criterion 141).
        ItemLoops::Cleared(c) if c.paths.is_empty() => {
            c.holes.iter().map(|&h| disc(h, radius)).collect()
        }
        ItemLoops::Cleared(c) => clear_band(&c.clear, radius),
        ItemLoops::OpenPath | ItemLoops::TooNarrow | ItemLoops::Gone | ItemLoops::Skipped(_) => {
            Vec::new()
        }
    };
    // A multi-pass Pocket draws the band of the unit that clears the most (Proposal).
    let band = widest(band, &unit_loops, &input.units);
    // The offset area's outline beside the item's own (criterion 149).
    let offset_outline = match n.clear {
        Some(plan) if plan.offset.abs() > 1e-9 && loops != ItemLoops::OpenPath => {
            offset_rings(&input.outlines, plan.offset)
        }
        _ => Vec::new(),
    };
    let outlines = if loops == ItemLoops::OpenPath {
        Vec::new()
    } else {
        let tolerance =
            curvyo_document_core::Tolerance::from_mm(curvyo_cnc_core::FLATTEN_TOLERANCE_MM);
        input
            .outlines
            .iter()
            .map(|o| {
                let mut points =
                    curvyo_geometry_core::flatten_outline(&o.anchors, o.closed, tolerance);
                if o.closed && points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                (points, o.closed)
            })
            .collect()
    };
    CutEffect {
        loops,
        unit_loops,
        band,
        offset_outline,
        radius,
        placed,
        bars,
        outlines,
        drawn: std::sync::Mutex::new(Drawn::default()),
    }
}

/// The band of whichever of `band` and the bands of `unit_loops` (cut with `units`' tools)
/// covers the largest area.
fn widest(
    band: Vec<Vec<Point>>,
    unit_loops: &[ItemLoops],
    units: &[(curvyo_cnc_core::OperationSettings, Tool)],
) -> Vec<Vec<Point>> {
    let area = |rings: &[Vec<Point>]| -> f64 {
        rings
            .iter()
            .map(|r| curvyo_geometry_core::signed_area_mm2(r))
            .sum::<f64>()
            .abs()
    };
    let mut best = (area(&band), band);
    for (loops, (_, tool)) in unit_loops.iter().zip(units) {
        let rings = match loops {
            ItemLoops::Rings(r) => pocket_band(r, tool.radius_mm()),
            ItemLoops::Cleared(c) => clear_band(&c.clear, tool.radius_mm()),
            _ => continue,
        };
        let a = area(&rings);
        if a > best.0 {
            best = (a, rings);
        }
    }
    best.1
}

fn shift(from: &CutInput, to: &CutInput) -> Option<Vec2> {
    if from.numbers != to.numbers || from.own != to.own || from.units != to.units {
        return None;
    }
    translation(
        from.outlines
            .iter()
            .map(|o| (o.anchors.as_slice(), o.closed)),
        to.outlines.iter().map(|o| (o.anchors.as_slice(), o.closed)),
    )
}

impl Session {
    /// The cut input of a leaf with `geometry` in an operation of `numbers` with the item's own
    /// tabs `own`; `None` for a leaf with no outline.
    fn cut_input(
        numbers: CutNumbers,
        geometry: &LeafGeometry,
        own: OwnMillTabs,
        units: &[(curvyo_cnc_core::OperationSettings, Tool)],
    ) -> Option<CutInput> {
        let outlines = super::job::outlines_of(geometry);
        if outlines.is_empty() {
            return None;
        }
        Some(CutInput {
            outlines,
            numbers,
            own,
            units: units.to_vec(),
        })
    }

    /// The cuts of `page`'s operations from the CNC cache; `live` is the frame's artwork when it
    /// differs from the drawing read (`0159` `adrs.md` OV4).
    pub(in crate::session) fn cnc_effects(
        &self,
        page: &CncPage,
        live: Option<&[ObjectSnapshot]>,
    ) -> Option<Checked<CutEffect>> {
        let manufacturing = self.document.manufacturing(page.id)?;
        // Each operation's numbers, read once per check, not once per item.
        let numbers: std::collections::HashMap<_, _> = page
            .operations
            .iter()
            .filter(|op| CncPage::kind_of(op).is_some())
            .map(|op| {
                let s = page.settings_of(op).0;
                let tool = page.tool(&s.tool);
                let profile = s.kind == OpKind::Profile;
                let sided = profile || s.kind == OpKind::Chamfer;
                let shaped = matches!(tool.kind, ToolKind::Ball | ToolKind::VBit);
                let numbers = CutNumbers {
                    kind: s.kind,
                    side: if sided { s.side } else { Side::Outside },
                    tool: tool.kind,
                    diameter: tool.diameter.get(),
                    angle: tool.angle,
                    tip: tool.tip,
                    depth: if shaped || s.kind == OpKind::VCarve {
                        s.depth.get()
                    } else {
                        0.0
                    },
                    clear: (s.kind == OpKind::Pocket).then(|| cut_plan(&s, tool)),
                    tabs: profile.then_some((s.tab_count, s.tab_width, s.tab_skip_inner)),
                    flat: flat::flat_cut(&s, tool),
                };
                let tabs = if profile {
                    self.document.operation_tabs(op.id).unwrap_or_default()
                } else {
                    std::collections::BTreeMap::new()
                };
                let units = super::pass_job::cut_units(&page.units_of(&s));
                (op.id, (numbers, op.members.clone(), tabs, units))
            })
            .collect();
        let input = |op: &OperationSnapshot,
                     leaf: &IndexedLeaf,
                     geometry: &LeafGeometry,
                     _object: Option<&ObjectSnapshot>| {
            let (numbers, members, tabs, units) = numbers.get(&op.id)?;
            let own = if tabs.is_empty() {
                OwnMillTabs::Operation
            } else {
                super::tabs::own_tabs_of(leaf, members, tabs, geometry)
            };
            Self::cut_input(*numbers, geometry, own, units)
        };
        let ambient = |op: &OperationSnapshot| {
            let (numbers, _, _, _) = numbers.get(&op.id)?;
            let work_area = numbers.kind == OpKind::Face
                && op.members.is_empty()
                && page.settings_of(op).0.flat.area == curvyo_cnc_core::Area::WorkArea;
            work_area.then(|| CutInput {
                outlines: curvyo_cnc_core::work_area_item(page.page.size),
                numbers: *numbers,
                own: OwnMillTabs::Operation,
                units: Vec::new(),
            })
        };
        let family = Family {
            cache: &self.manufacturing.effects.cnc,
            input: &input,
            ambient: &ambient,
            build: &build,
            shift: &shift,
        };
        Some(self.check_effects(&manufacturing, &page.operations, live, &family))
    }

    /// How many CNC cuts were built since the last call (`adrs.md` CN12).
    #[doc(hidden)]
    #[must_use]
    pub fn cnc_regenerations_for_tests(&self) -> usize {
        self.manufacturing.effects.cnc.borrow().take_regenerated()
    }
}

/// The points of the polyline `ring` (closed or open) a line drawn at `px` mm per device pixel
/// needs: a point is passed over while every point it skips lies within a quarter pixel of the
/// chord (greedy, first and, for an open line, last point kept).
fn drawn_points(ring: &[Point], px: f64, closed: bool) -> Vec<Point> {
    let tol = 0.25 * px;
    let n = ring.len();
    let mut out = Vec::with_capacity(n);
    let Some(&first) = ring.first() else {
        return out;
    };
    out.push(first);
    let (mut anchor, mut start) = (first, 0);
    let last = if closed { n } else { n - 1 };
    for end in 1..=last {
        let b = ring[end % n];
        let chord = anchor.vector_to(b);
        let length = chord.length();
        let off = |p: Point| {
            let v = anchor.vector_to(p);
            if length <= f64::EPSILON {
                v.length()
            } else {
                (v.x * chord.y - v.y * chord.x).abs() / length
            }
        };
        if ring[start + 1..end].iter().any(|&p| off(p) > tol) {
            anchor = ring[end - 1];
            start = end - 1;
            out.push(anchor);
        }
    }
    if !closed && n > 1 {
        out.push(ring[n - 1]);
    }
    out
}

/// Appends the polyline `ring` moved by `at`, `width` wide in `color`, closed or open.
fn push_ring(
    list: &mut DrawList,
    (ring, closed): (&[Point], bool),
    at: Vec2,
    width: f64,
    color: RgbaColor,
) {
    let n = ring.len();
    let segments = if closed { n } else { n.saturating_sub(1) };
    for k in 0..segments {
        let (a, b) = (ring[k].translated(at), ring[(k + 1) % n].translated(at));
        push_thick_line(list, a, b, width, color);
    }
}

/// One item's drawn layers for one view: the area cut, the casings, the ink outlines and the
/// `--cut` tool lines, in document space.
#[derive(Debug, Default)]
struct Drawn {
    /// The view and the place they were drawn for: the px sizes and the offset's bits.
    key: (u64, u64, u64, u64),
    layers: [Vec<curvyo_render_core::Vertex>; 4],
}

/// The `--cut` tool lines of `cut` (UX 17.1, 18.3): a Profile's paths, a Pocket's rings and the
/// links it cuts at depth, a Drill's cross of arms `arm` mm.
fn tool_lines(cut: &CutEffect, arm: f64, radius: f64) -> Vec<(Vec<Point>, bool)> {
    if let Some(lines) = flat::lines(&cut.loops) {
        return lines;
    }
    match &cut.loops {
        ItemLoops::Loops(loops) => loops.iter().flat_map(cut_pieces).collect(),
        ItemLoops::Rings(p) => {
            let mut lines: Vec<(Vec<Point>, bool)> =
                p.rings.iter().map(|r| (r.points.clone(), true)).collect();
            for (pair, &cut) in p.rings.windows(2).zip(&p.links) {
                if cut {
                    lines.push((vec![pair[0].points[0], pair[1].points[0]], false));
                }
            }
            lines
        }
        ItemLoops::Point(p) => {
            let (x, y) = (p.at.x, p.at.y);
            vec![
                (vec![Point::new(x - arm, y), Point::new(x + arm, y)], false),
                (vec![Point::new(x, y - arm), Point::new(x, y + arm)], false),
            ]
        }
        ItemLoops::Carve(c) => c
            .paths
            .iter()
            .map(|p| (p.points.iter().map(|q| q.at).collect(), p.closed))
            .collect(),
        // A Plunge's holes as rings of the tool (UX 28.3), the paths as drawn lines.
        ItemLoops::Cleared(c) => c
            .paths
            .iter()
            .map(|p| (p.points.clone(), false))
            .chain(c.holes.iter().map(|&h| (disc(h, radius), true)))
            .collect(),
        ItemLoops::OpenPath
        | ItemLoops::TooNarrow
        | ItemLoops::Gone
        | ItemLoops::Skipped(_)
        | ItemLoops::Raster(_)
        | ItemLoops::Bore(_)
        | ItemLoops::Slot(_) => Vec::new(),
    }
}

/// The layers of `cut` at `at` (document offset) with lines of `px` mm and `css` mm per screen
/// px; the area is filled from its rings thinned as a drawn line is, the display tolerance of
/// the laser look (`DISPLAY_TOLERANCE_PX`).
fn drawn_layers(cut: &CutEffect, at: Vec2, (px, css): (f64, f64)) -> Drawn {
    let (mut casings, mut outlines, mut centres) = (
        DrawList::default(),
        DrawList::default(),
        DrawList::default(),
    );
    for (ring, closed) in &cut.outlines {
        let ring = drawn_points(ring, px, *closed);
        push_ring(&mut casings, (&ring, *closed), at, 3.0 * px, CASING);
        push_ring(&mut outlines, (&ring, *closed), at, px, OP_INK);
    }
    // The offset area's outline: 1 device px in the operation colour, no casing (UX 29.2).
    for ring in &cut.offset_outline {
        let ring = drawn_points(ring, px, true);
        push_ring(&mut centres, (&ring, true), at, px, OP_CUT);
    }
    for (line, closed) in tool_lines(cut, CROSS_ARM_PX * css, cut.radius) {
        let line = drawn_points(&line, px, closed);
        push_ring(&mut casings, (&line, closed), at, 3.0 * px, CASING);
        push_ring(&mut centres, (&line, closed), at, px, OP_CUT);
    }
    // A tab's bar across the band: 1.5 px ink over a 1 px white casing, at least 8 screen px.
    for &(middle, along, width) in &cut.bars {
        let half = (width.max(TAB_BAR_MIN_PX * css)) / 2.0;
        let length = along.length().max(f64::MIN_POSITIVE);
        let across = Vec2::new(-along.y / length * half, along.x / length * half);
        let (a, b) = (
            middle.translated(at).translated(across),
            middle
                .translated(at)
                .translated(Vec2::new(-across.x, -across.y)),
        );
        push_thick_line(&mut casings, a, b, 3.5 * px, CASING);
        push_thick_line(&mut outlines, a, b, 1.5 * px, OP_INK);
    }
    let rings: Vec<Vec<Point>> = cut
        .band
        .iter()
        .map(|ring| {
            drawn_points(ring, px, true)
                .into_iter()
                .map(|p| p.translated(at))
                .collect()
        })
        .collect();
    let band = fill_rings(&rings, TOOL_BAND).triangles;
    Drawn {
        key: (px.to_bits(), css.to_bits(), at.x.to_bits(), at.y.to_bits()),
        layers: [
            band,
            casings.triangles,
            outlines.triangles,
            centres.triangles,
        ],
    }
}

/// The list of one operation's `placed` cuts at `origin` with lines of `px` mm and `css` mm per
/// screen px: its areas, then the casings, the ink outlines and the `--cut` tool lines. An item's layers are kept
/// with its cut while the view and its place hold, so the list copies them instead of drawing
/// them again.
fn drawn_op(
    key: OpKey,
    placed: &[&PlacedEffect<CutEffect>],
    origin: Point,
    (px, css): (f64, f64),
) -> HeldOp<CutEffect> {
    let mut held = Vec::with_capacity(placed.len());
    for p in placed {
        let at = Vec2::new(origin.x + p.shift.x, origin.y + p.shift.y);
        let drawn_key = (px.to_bits(), css.to_bits(), at.x.to_bits(), at.y.to_bits());
        let mut drawn = p
            .effect
            .drawn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if drawn.key != drawn_key || drawn.layers.iter().all(Vec::is_empty) {
            *drawn = drawn_layers(&p.effect, at, (px, css));
        }
        held.push(drawn);
    }
    let mut list = DrawList::default();
    let total = held
        .iter()
        .flat_map(|d| d.layers.iter().map(Vec::len))
        .sum();
    list.triangles.reserve(total);
    let mut spans: Vec<ItemSpan<CutEffect>> = placed
        .iter()
        .map(|p| ItemSpan {
            effect: Arc::clone(&p.effect),
            ranges: Vec::with_capacity(4),
        })
        .collect();
    for layer in 0..4 {
        for (span, drawn) in spans.iter_mut().zip(&held) {
            let start = list.triangles.len();
            list.triangles.extend_from_slice(&drawn.layers[layer]);
            span.ranges.push(start..list.triangles.len());
        }
    }
    drop(held);
    HeldOp::new(key, list, spans)
}

/// The Operations view of `checked` on `page` (criteria 24 to 28, UX 17.1) in `view` at its
/// device pixel ratio: per running Profile in list order the list [`drawn_op`] draws, each line
/// 1 device px; a too-narrow item only its outline (UX 17.3); `skip` leaves out a hidden leaf. A
/// Profile `held` drew with the same cuts is kept, on a `live` frame a moved item carried and an
/// edited one drawn afresh in ranges of it (lead decision 2026-11-29): the lists, and per list the
/// ranges patched.
pub(in crate::session) fn effect_lists(
    page: &CncPage,
    checked: &Checked<CutEffect>,
    (view, device_px_ratio): (ViewTransform, f64),
    skip: &dyn Fn(usize) -> bool,
    (held, live): (&[HeldOp<CutEffect>], bool),
) -> (Vec<HeldOp<CutEffect>>, Patches) {
    let px = 1.0 / (view.scale() * device_px_ratio.max(f64::MIN_POSITIVE));
    let css = 1.0 / view.scale();
    let origin = page.page.origin;
    let mut lists = OpLists::keeping(held, live);
    for (op, effects) in page.operations.iter().zip(&checked.ops) {
        if !(CncPage::kind_of(op).is_some() && op.show && op.output) {
            continue;
        }
        let placed: Vec<_> = effects.iter().filter(|p| !skip(p.leaf)).collect();
        let key = (
            op.id,
            0,
            px.to_bits(),
            origin.x.to_bits(),
            origin.y.to_bits(),
        );
        let item = |p: &PlacedEffect<CutEffect>| {
            let at = Vec2::new(origin.x + p.shift.x, origin.y + p.shift.y);
            Vec::from(drawn_layers(&p.effect, at, (px, css)).layers)
        };
        lists.push(key, &placed, &item, || {
            drawn_op(key, &placed, origin, (px, css))
        });
    }
    lists.finish()
}
