//! The stitch plan of an embroidery page (`specs/0160-embroidery` criteria 7 to 10, 12, `adrs.md`
//! EM2, EM3, EM6, EM10, EM14): each item's needle points ([`crate::item_runs`]), tied in and off, placed from
//! the work-area centre and rounded once, the items of an operation in nearest-next order, and the one
//! stitch list the Toolpath view, the summary and the DST all read.

use std::ops::Range;

use curvyo_document_core::Point;
use curvyo_document_core::own_entries::Entry;
use curvyo_geometry_core::{OrderUnit, OutlineTriple, PointUm, WidthPoint, nearest_order};
use curvyo_inkstitch_core::{Mm, tie_in, tie_off};

use crate::emit::{Emitter, split};
use crate::fill_ends::FillTargets;
use crate::item_direction::{AutoSide, directed};
use crate::item_runs::{LeftOut, item_runs_toward};
use crate::lettering::letter_runs;
use crate::operation::{OpKind, ThreadColour};
use crate::operation_settings::EmbroiderySettings;
use crate::pattern_input::PatternInput;
use crate::profile::DST_MAX_STITCH;
use crate::sewing_order::{Order, SewingOrder};
use crate::stitch::{Stitch, StitchPoint, TenthMm};
use crate::stitch_font_sew::{StitchText, stitch_text_runs};
use crate::stitch_order::sorted;

/// The flattening tolerance: a needle point on a flattened line stays within 0.01 mm of the
/// curve before rounding (as the plotter's).
pub const FLATTEN_MM: f64 = 0.0095;
/// A satin narrower than this runs as running stitch (criterion 9, Proposal).
pub const NARROW_SATIN_MM: f64 = 0.5;

/// One outline of an item in page mm, Y down.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemOutline {
    /// The anchors with their handles.
    pub anchors: Vec<OutlineTriple>,
    /// Whether it is closed.
    pub closed: bool,
}

/// One item of an operation.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanItem {
    /// Its outlines.
    pub outlines: Vec<ItemOutline>,
    /// Its stroke width: the satin's column width.
    pub stroke_width: Mm,
    /// The width profile of a single path (`specs/0110`), empty for a constant width: a Satin
    /// column's local width as a multiplier of the stroke width (criterion 56 (c)).
    pub width_points: Vec<WidthPoint>,
    /// Its stacking order, the nearest order's tie-breaker.
    pub stacking: u32,
    /// The guide line a Guided area follows, set by [`crate::assign_guides`] (criterion 82).
    pub guide: Option<ItemOutline>,
    /// A Circular item's own centre in page mm, `None` for its centroid (criterion 84).
    pub centre: Option<Point>,
    /// Its own start points, directions and fill markers in the operation (criteria 106 to 108).
    pub sewing: ItemSewing,
    /// A text item's letters (criteria 158 to 160); `None` for every other item.
    pub lettering: Option<Lettering>,
}

/// The letters of a text item (criteria 158 to 160): how many of its outlines each letter has,
/// in reading order (the text engine's cluster order, line by line), and its face's kind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lettering {
    /// Per letter, how many consecutive outlines of the item it draws; a space draws none.
    pub letters: Vec<usize>,
    /// The face draws centre lines (a single-line font), not closed areas.
    pub single_line: bool,
    /// The text's face is an Ink/Stitch font that is present: its glyphs' own elements, sewn as
    /// digitised in any operation (criterion 163); `None` for every other face.
    pub stitch: Option<StitchText>,
}

/// Where and which way one item is sewn in its operation (criteria 106 to 108); the default is
/// Automatic.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ItemSewing {
    /// Per outline, by index: its set start point and direction; missing or `None` is Automatic.
    pub entries: Vec<Option<Entry>>,
    /// A fill's Start marker in page mm.
    pub fill_start: Option<Point>,
    /// A fill's End marker in page mm.
    pub fill_end: Option<Point>,
}

/// One operation of the page, in list order.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanOperation {
    /// Its kind.
    pub kind: OpKind,
    /// Its numbers.
    pub settings: EmbroiderySettings,
    /// Its thread.
    pub thread: ThreadColour,
    /// Its items.
    pub items: Vec<PlanItem>,
    /// Its order, travel, trim and tie settings (criteria 109 to 111).
    pub sewing: SewingOrder,
    /// Its motif, sett and grid origin (criteria 147, 149 to 151).
    pub pattern: PatternInput,
}

/// One run of needle points without a jump: a line, an outline, a fill section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The operation's index.
    pub operation: usize,
    /// The item's index in its operation.
    pub item: usize,
    /// The thread.
    pub thread: ThreadColour,
    /// Its stitches in the list, from its first needle point to its tie-off's last.
    pub stitches: Range<usize>,
}

/// The plan of a page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StitchPlan {
    /// The stitch list, ending with an end record (empty when nothing is sewn).
    pub stitches: Vec<Stitch>,
    /// The blocks in sewing order.
    pub blocks: Vec<Block>,
    /// Per operation: how many of its items were too narrow for satin.
    pub narrow: Vec<usize>,
    /// Per operation: how many of its items had no closed area to fill.
    pub no_area: Vec<usize>,
    /// Per operation: how many of its items a Lettering leaves out as no text (criterion 187).
    pub not_text: Vec<usize>,
    /// Per operation: a Ripple's fewest copies placed over its items (criterion 48, Proposal).
    pub placed: Vec<Option<usize>>,
    /// Per operation: the indices of its items that gave a Satin column no two rails, in item
    /// order (criterion 56; the warn check selects them).
    pub no_rails: Vec<Vec<usize>>,
    /// Per operation: the indices of its text items with a letter wider than the Satin column's
    /// Max width, in item order (criterion 159).
    pub too_wide: Vec<Vec<usize>>,
}

/// Maps page mm (Y down) to the DST frame: from `centre`, Y up, rounded once (EM3, EM10).
fn to_stitch(centre: Point, p: kurbo::Point) -> StitchPoint {
    crate::file_frame::page_to_file(centre, Point::new(p.x, p.y))
}

/// A run placed in the DST frame, a repeat of the last point left out.
fn placed(run: &[kurbo::Point], centre: Point) -> Vec<StitchPoint> {
    let mut out: Vec<StitchPoint> = Vec::with_capacity(run.len());
    for &p in run {
        let at = to_stitch(centre, p);
        if out.last() != Some(&at) {
            out.push(at);
        }
    }
    out
}

/// A run tied in and off (criterion 10) and placed in the DST frame.
fn tied(run: &[kurbo::Point], centre: Point) -> Vec<StitchPoint> {
    let mut points = tie_in(run);
    points.extend_from_slice(run);
    points.extend(tie_off(run));
    let mut out: Vec<StitchPoint> = Vec::with_capacity(points.len());
    for p in points {
        let at = to_stitch(centre, p);
        if out.last() != Some(&at) {
            out.push(at);
        }
    }
    out
}

fn um(p: StitchPoint) -> PointUm {
    PointUm::new(i64::from(p.x.get()) * 100, i64::from(p.y.get()) * 100)
}

/// What one item sews in its operation (`adrs.md` EM11): its runs in the DST frame, each tied in
/// and off (a Manual stitch's not, criterion 36) with every step already split to the maximum
/// stitch, so the plan's Normal stitches of
/// the item are exactly these runs' points.
// Each flag is its own warn check of the Output group (criteria 9, 56, 159 and the fills').
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemStitches {
    /// The runs, each from its first needle point to its tie-off's last; none empty.
    pub runs: Vec<Vec<StitchPoint>>,
    /// The item was a satin too narrow to sew as one, run as running stitch (criterion 9).
    pub narrow: bool,
    /// The item had no closed area to fill.
    pub no_area: bool,
    /// A Ripple's fewest copies placed over its lines, the line itself included (criterion 48);
    /// `None` for the other kinds.
    pub placed: Option<usize>,
    /// The item gave a Satin column no two rails and sews nothing (criterion 56).
    pub no_rails: bool,
    /// A Guided operation's guide line in the DST frame, which steers and sews nothing
    /// (criterion 89); empty for every other item.
    pub guide_line: Vec<Vec<StitchPoint>>,
    /// Each run's own thread, parallel to `runs`; empty when every run takes the operation's
    /// (a Tartan's stripes, criterion 151).
    pub colours: Vec<ThreadColour>,
    /// A letter of a Satin column's text was wider than Max width (criterion 159).
    pub too_wide: bool,
    /// The item is no text in a Lettering and sews nothing (criterion 187).
    pub not_text: bool,
    /// Per run, whether a trim goes before it (`Some(true)`), never (`Some(false)`), or as Trim
    /// over says (`None`, and every run when empty): a Lettering's Trim (criterion 188).
    pub joins: Vec<Option<bool>>,
}

impl ItemStitches {
    /// The thread run `index` is sewn in: its own, else `thread`.
    #[must_use]
    pub fn thread_of(&self, index: usize, thread: ThreadColour) -> ThreadColour {
        self.colours.get(index).copied().unwrap_or(thread)
    }
}

/// The stitches item `item` sews in an operation of `kind` with `settings` and `pattern`, on a
/// page whose work-area centre is `centre` (page mm), no stitch longer than `max_stitch` (at most
/// the DST limit): the per-item step of [`build_plan`].
#[must_use]
pub fn item_stitches(
    (kind, settings, pattern): (OpKind, EmbroiderySettings, &PatternInput),
    sewing: SewingOrder,
    item: &PlanItem,
    centre: Point,
    max_stitch: TenthMm,
) -> ItemStitches {
    let max = max_stitch.min(DST_MAX_STITCH);
    let runs = match &item.lettering {
        // A Lettering sews its texts itself and leaves out what is no text (criterion 187).
        _ if kind == OpKind::Lettering => {
            let targets = fill_targets(kind, item, auto_side(sewing.order), sewing.travel);
            crate::lettering_outline::lettering_runs(settings, item, targets)
        }
        // Frage 511 A: an Ink/Stitch font's text sews as digitised in every operation kind.
        Some(Lettering {
            stitch: Some(text), ..
        }) => {
            let targets = fill_targets(kind, item, auto_side(sewing.order), sewing.travel);
            stitch_text_runs(text, targets.start)
        }
        Some(lettering) if !matches!(kind, OpKind::Manual | OpKind::Ripple) => {
            // The text's own Start and End: its fill markers, else its operation's side.
            let targets = fill_targets(kind, item, auto_side(sewing.order), sewing.travel);
            let targets = FillTargets {
                travel: sewing.travel,
                ..targets
            };
            letter_runs((kind, settings, pattern), item, lettering, targets)
        }
        _ => {
            let side = auto_side(sewing.order);
            let turned = directed_item(kind, item, side);
            let item = turned.as_ref().unwrap_or(item);
            let targets = fill_targets(kind, item, side, sewing.travel);
            item_runs_toward(kind, settings, item, targets, pattern)
        }
    };
    let placed = |r: &Vec<kurbo::Point>| {
        if runs.tied && sewing.ties {
            tied(r, centre)
        } else if runs.tied {
            placed(r, centre)
        } else {
            r.iter().map(|&p| to_stitch(centre, p)).collect()
        }
    };
    let kept: Vec<usize> = (0..runs.runs.len())
        .filter(|&i| !runs.runs[i].is_empty())
        .collect();
    ItemStitches {
        colours: if runs.colours.is_empty() {
            Vec::new()
        } else {
            kept.iter().map(|&i| runs.colours[i]).collect()
        },
        runs: kept
            .iter()
            .map(|&i| split_run(&placed(&runs.runs[i]), max, kind == OpKind::Manual))
            .collect(),
        narrow: runs.narrow,
        no_area: runs.left_out == Some(LeftOut::NoArea),
        placed: runs.placed,
        no_rails: runs.left_out == Some(LeftOut::NoRails),
        too_wide: runs.too_wide,
        not_text: runs.left_out == Some(LeftOut::NotText),
        joins: if runs.joins.len() == runs.runs.len() {
            kept.iter().map(|&i| runs.joins[i]).collect()
        } else {
            Vec::new()
        },
        guide_line: if kind == OpKind::Guided && crate::is_guide(item) {
            item.outlines
                .iter()
                .map(|o| {
                    let mut line: Vec<StitchPoint> = Vec::new();
                    for p in crate::item_runs::polyline(o) {
                        let at = to_stitch(centre, p);
                        if line.last() != Some(&at) {
                            line.push(at);
                        }
                    }
                    line
                })
                .filter(|l| l.len() >= 2)
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// The side an Automatic item starts on under `order` (criterion 109).
#[must_use]
pub const fn auto_side(order: Order) -> AutoSide {
    match order {
        Order::RightToLeft => AutoSide::Right,
        Order::LeftToRight => AutoSide::Left,
        Order::Nearest | Order::Drawing => AutoSide::AsDrawn,
    }
}

/// A line item with its outlines turned to their entries or `side` (criteria 106, 107, 109);
/// `None` when every outline stays as drawn or the kind is a fill. A Satin column's rails turn
/// together by its set direction only.
fn directed_item(kind: OpKind, item: &PlanItem, side: AutoSide) -> Option<PlanItem> {
    if kind.is_fill() {
        return None;
    }
    let side = if kind == OpKind::SatinColumn {
        AutoSide::AsDrawn
    } else {
        side
    };
    let entry = |i: usize| item.sewing.entries.get(i).copied().flatten();
    let turned: Vec<Option<ItemOutline>> = item
        .outlines
        .iter()
        .enumerate()
        .map(|(i, o)| directed(o, entry(i), side))
        .collect();
    if turned.iter().all(Option::is_none) {
        return None;
    }
    let mut out = item.clone();
    for (slot, t) in out.outlines.iter_mut().zip(turned) {
        if let Some(t) = t {
            *slot = t;
        }
    }
    Some(out)
}

/// A fill item's Start and End: its markers, else under `side` its rightmost and leftmost
/// points (criteria 108, 109); and its operation's Travel (criterion 110).
fn fill_targets(kind: OpKind, item: &PlanItem, side: AutoSide, travel: bool) -> FillTargets {
    if !kind.is_fill() {
        return FillTargets::default();
    }
    let points = || {
        item.outlines
            .iter()
            .flat_map(|o| o.anchors.iter().map(|a| a.0))
    };
    let furthest = |sign: f64| {
        points()
            .reduce(|a, b| if sign * (b.x - a.x) > 1e-9 { b } else { a })
            .map(|p| kurbo::Point::new(p.x, p.y))
    };
    let (auto_start, auto_end) = match side {
        AutoSide::Right => (furthest(1.0), furthest(-1.0)),
        AutoSide::Left => (furthest(-1.0), furthest(1.0)),
        AutoSide::AsDrawn => (None, None),
    };
    let marker = |p: Option<Point>| p.map(|p| kurbo::Point::new(p.x, p.y));
    let set_start = marker(item.sewing.fill_start);
    let set_end = marker(item.sewing.fill_end).filter(|_| kind.takes_end());
    FillTargets {
        start: set_start.or(auto_start),
        end: set_end.or(if kind.takes_end() { auto_end } else { None }),
        travel,
    }
}

/// `run` with each step longer than `max` split as the emitter splits it; a repeat of the
/// current point left out unless `repeats` (a Manual stitch sews every node, criterion 36).
fn split_run(run: &[StitchPoint], max: TenthMm, repeats: bool) -> Vec<StitchPoint> {
    let Some(&first) = run.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let mut at = first;
    for &to in &run[1..] {
        if to == at {
            if repeats {
                out.push(to);
            }
            continue;
        }
        for point in split(at, to, max) {
            out.push(point);
            at = point;
        }
    }
    out
}

/// One operation's stitched items in list order, as [`assemble_plan`] sews them.
#[derive(Debug, Clone, Copy)]
pub struct OperationStitches<'a> {
    /// Its thread.
    pub thread: ThreadColour,
    /// Its items: the stacking order and the item's [`item_stitches`].
    pub items: &'a [(u32, &'a ItemStitches)],
    /// Its order, trim and tie settings.
    pub sewing: SewingOrder,
}

/// The plan of `operations` (in list order) from their items' stitches: the items of each
/// operation nearest-next from where the last one ended, each run a block entered with its
/// colour change, trim and jumps, and an end.
#[must_use]
pub fn assemble_plan(operations: &[OperationStitches<'_>], trim_over: TenthMm) -> StitchPlan {
    let mut plan = StitchPlan::default();
    let mut emitter = Emitter::new(trim_over);
    let mut head = StitchPoint::ORIGIN;
    for (op_index, op) in operations.iter().enumerate() {
        plan.narrow
            .push(op.items.iter().filter(|(_, s)| s.narrow).count());
        plan.no_area
            .push(op.items.iter().filter(|(_, s)| s.no_area).count());
        plan.not_text
            .push(op.items.iter().filter(|(_, s)| s.not_text).count());
        plan.placed
            .push(op.items.iter().filter_map(|(_, s)| s.placed).min());
        plan.no_rails.push(
            op.items
                .iter()
                .enumerate()
                .filter(|(_, (_, s))| s.no_rails)
                .map(|(i, _)| i)
                .collect(),
        );
        plan.too_wide.push(
            op.items
                .iter()
                .enumerate()
                .filter(|(_, (_, s))| s.too_wide)
                .map(|(i, _)| i)
                .collect(),
        );
        let units: Vec<OrderUnit> = op
            .items
            .iter()
            .map(|&(stacking, stitches)| OrderUnit {
                starts: stitches
                    .runs
                    .first()
                    .and_then(|r| r.first())
                    .map(|&p| um(p))
                    .into_iter()
                    .collect(),
                rank: (stacking, 0),
                parent: None,
                done: stitches.runs.is_empty(),
            })
            .collect();
        for pass in thread_passes(op) {
            let takes =
                |s: &ItemStitches, k: usize| pass.is_none_or(|t| s.thread_of(k, op.thread) == t);
            let mut sew = |index: usize| -> StitchPoint {
                let mut end = head;
                let item = op.items[index].1;
                for (k, run) in item.runs.iter().enumerate() {
                    if !takes(item, k) {
                        continue;
                    }
                    let thread = item.thread_of(k, op.thread);
                    let join = item.joins.get(k).copied().flatten();
                    emitter.enter_joined(
                        run[0],
                        thread,
                        (op_index, index),
                        (op.sewing.trim_after, join),
                    );
                    let start = emitter.len() - 1;
                    emitter.sew_split(&run[1..]);
                    plan.blocks.push(Block {
                        operation: op_index,
                        item: index,
                        thread,
                        stitches: start..emitter.len(),
                    });
                    end = *run.last().unwrap_or(&end);
                }
                end
            };
            let start = um(head);
            let mut last = head;
            if let Some(order) = sorted(op.sewing.order, op.items) {
                for index in order {
                    last = sew(index);
                }
            } else {
                let units = pass_units(&units, op, &takes);
                nearest_order(&units, start, |index, _| {
                    last = sew(index);
                    Some(um(last))
                });
            }
            head = last;
        }
    }
    plan.stitches = emitter.finish();
    plan
}

/// The threads an operation is sewn in, one pass each (criterion 151): `[None]` (every run in
/// the operation's thread) unless its runs carry their own threads (a Tartan), then each thread
/// in the order it first appears, so each is one colour block.
fn thread_passes(op: &OperationStitches<'_>) -> Vec<Option<ThreadColour>> {
    if op.items.iter().all(|(_, s)| s.colours.is_empty()) {
        return vec![None];
    }
    let mut threads: Vec<ThreadColour> = Vec::new();
    for (_, s) in op.items {
        for k in 0..s.runs.len() {
            let t = s.thread_of(k, op.thread);
            if !threads.contains(&t) {
                threads.push(t);
            }
        }
    }
    threads.into_iter().map(Some).collect()
}

/// The order units of one pass: each item starting at its first run the pass `takes`, done
/// when it has none.
fn pass_units(
    units: &[OrderUnit],
    op: &OperationStitches<'_>,
    takes: &dyn Fn(&ItemStitches, usize) -> bool,
) -> Vec<OrderUnit> {
    units
        .iter()
        .enumerate()
        .map(|(i, u)| {
            let item = op.items[i].1;
            let first = (0..item.runs.len()).find(|&k| takes(item, k));
            OrderUnit {
                starts: first
                    .and_then(|k| item.runs[k].first())
                    .map(|&p| um(p))
                    .into_iter()
                    .collect(),
                done: first.is_none(),
                ..u.clone()
            }
        })
        .collect()
}

/// The plan of `operations` (in list order) on a page whose work-area centre is `centre` (page mm):
/// each item's [`item_stitches`], then [`assemble_plan`].
#[must_use]
pub fn build_plan(
    operations: &[PlanOperation],
    centre: Point,
    max_stitch: TenthMm,
    trim_over: TenthMm,
) -> StitchPlan {
    let stitched: Vec<Vec<(u32, ItemStitches)>> = operations
        .iter()
        .map(|op| {
            op.items
                .iter()
                .map(|item| {
                    let s = item_stitches(
                        (op.kind, op.settings, &op.pattern),
                        op.sewing,
                        item,
                        centre,
                        max_stitch,
                    );
                    (item.stacking, s)
                })
                .collect()
        })
        .collect();
    let refs: Vec<Vec<(u32, &ItemStitches)>> = stitched
        .iter()
        .map(|items| items.iter().map(|(k, s)| (*k, s)).collect())
        .collect();
    let ops: Vec<OperationStitches<'_>> = operations
        .iter()
        .zip(&refs)
        .map(|(op, items)| OperationStitches {
            thread: op.thread,
            items,
            sewing: op.sewing,
        })
        .collect();
    assemble_plan(&ops, trim_over)
}
