//! Each embroidery kind's runs of one item (`specs/0160-embroidery` criteria 7 to 9, 35 to 37, 47, 48,
//! 56 to 61, 70 to 73, 82 to 86, `adrs.md` EM13, EM14, EM19 to EM22): the needle points in page mm before ties and placing, and whether the
//! kind is tied.

use curvyo_document_core::Tolerance;
use curvyo_geometry_core::flatten_outline;
use curvyo_inkstitch_core::{
    Mm, RUNNING_TOLERANCE, Stripe, Tartan, TravelEnds, bean_stitch, circular_fill,
    circular_fill_travel, contour_fill, cross_stitch, fill_underlay, fill_underlay_travel,
    guided_copy_rows, guided_fallback, guided_fallback_travel, guided_fill, guided_fill_travel,
    meander_fill, meander_tiles, repeat_passes, running_stitch, satin_column, satin_zigzag,
    tartan_fill, tatami_fill, tatami_fill_rows, tatami_fill_rows_travel, tatami_fill_travel,
    tatami_row_count,
};

use crate::e_stitch::e_stitch;
use crate::fill_area::{Ring, centroid, fill_rings};
use crate::fill_ends::{FillTargets, toward};
use crate::fill_pattern::apply_fill_pattern;
use crate::gradient::gradient_rows;
use crate::guide_lines::is_guide;
use crate::guided_rows::parallel_rows;
use crate::manual_stitch::manual_stitch;
use crate::op_patterns::SettStripe;
use crate::operation::OpKind;
use crate::operation_settings::EmbroiderySettings;
use crate::pattern_input::PatternInput;
use crate::pattern_stitch::pattern_stitch;
use crate::plan::{FLATTEN_MM, ItemOutline, NARROW_SATIN_MM, PlanItem};
use crate::ripple::ripple;
use crate::satin_rails::column_of;
use crate::zigzag_stitch::zigzag_stitch;

/// One item's runs in its operation.
#[derive(Debug, Default)]
pub(crate) struct KindRuns {
    /// The runs in page mm, without ties.
    pub(crate) runs: Vec<Vec<kurbo::Point>>,
    /// Each run takes a tie-in and a tie-off (every kind but Manual, `adrs.md` EM13).
    pub(crate) tied: bool,
    /// The item was a satin too narrow to sew as one.
    pub(crate) narrow: bool,
    /// Why the item sews nothing in its kind, if it does not.
    pub(crate) left_out: Option<LeftOut>,
    /// A Ripple's fewest copies placed over its lines (criterion 48).
    pub(crate) placed: Option<usize>,
    /// Each run's own thread, parallel to `runs`; empty when every run takes the operation's
    /// (a Tartan's stripes, criterion 151).
    pub(crate) colours: Vec<crate::operation::ThreadColour>,
    /// A letter was wider than the Satin column's Max width (criterion 159).
    pub(crate) too_wide: bool,
    /// Per run, whether a trim goes before it (`Some(true)`), never (`Some(false)`), or as Trim
    /// over says (`None`, and every run when empty): a Lettering's Trim (criterion 188).
    pub(crate) joins: Vec<Option<bool>>,
}

/// Why an item sews nothing in its operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LeftOut {
    /// A fill item had no closed area.
    NoArea,
    /// A Satin column item gave no two rails (criterion 56).
    NoRails,
    /// A Lettering item is no text (criterion 187).
    NotText,
}

/// The outline flattened in page mm; a closed one ends on its start.
pub(crate) fn polyline(outline: &ItemOutline) -> Vec<kurbo::Point> {
    let mut points: Vec<kurbo::Point> = flatten_outline(
        &outline.anchors,
        outline.closed,
        Tolerance::from_mm(FLATTEN_MM),
    )
    .into_iter()
    .map(|p| kurbo::Point::new(p.x, p.y))
    .collect();
    if outline.closed && points.len() > 1 && points.first() != points.last() {
        points.push(points[0]);
    }
    points
}

/// The runs of `item` in an operation of `kind` with the numbers `s`.
#[cfg(test)]
pub(crate) fn item_runs(kind: OpKind, s: EmbroiderySettings, item: &PlanItem) -> KindRuns {
    item_runs_toward(
        kind,
        s,
        item,
        FillTargets::default(),
        &PatternInput::default(),
    )
}

/// The runs of `item` as [`item_runs`], a fill turned toward `targets` (criterion 108).
pub(crate) fn item_runs_toward(
    kind: OpKind,
    s: EmbroiderySettings,
    item: &PlanItem,
    targets: FillTargets,
    pattern: &PatternInput,
) -> KindRuns {
    let lines = || item.outlines.iter().map(polyline).filter(|l| l.len() >= 2);
    let tied = |runs| KindRuns {
        runs,
        tied: true,
        ..KindRuns::default()
    };
    match kind {
        OpKind::Running => {
            let runs = lines()
                .map(|l| {
                    repeat_passes(
                        &running_stitch(&l, s.stitch_length(), RUNNING_TOLERANCE),
                        s.repeats(),
                    )
                })
                .collect();
            tied(runs)
        }
        OpKind::Bean => tied(
            lines()
                .map(|l| {
                    bean_stitch(
                        &running_stitch(&l, s.stitch_length(), RUNNING_TOLERANCE),
                        s.bean_repeats(),
                    )
                })
                .collect(),
        ),
        OpKind::Manual => KindRuns {
            runs: item
                .outlines
                .iter()
                .map(manual_stitch)
                .filter(|l| !l.is_empty())
                .collect(),
            ..KindRuns::default()
        },
        OpKind::Zigzag => tied(
            lines()
                .map(|l| zigzag_stitch(&l, s.width(), s.spacing()))
                .collect(),
        ),
        OpKind::EStitch => tied(
            lines()
                .map(|l| e_stitch(&l, s.e_stitch_spacing(), s.e_stitch_width(), s.side()))
                .collect(),
        ),
        OpKind::Ripple => ripple_runs(s, item),
        OpKind::PatternStitch => tied(
            lines()
                .map(|l| pattern_stitch(&l, pattern.motif.as_deref(), s))
                .collect(),
        ),
        OpKind::CrossStitch => area_runs(item, |rings| {
            let ends = TravelEnds {
                start: targets.start,
                end: None,
            };
            let origin = pattern.grid_origin;
            (
                cross_stitch(rings, &s.cross_stitch(origin), ends),
                Vec::new(),
            )
        }),
        OpKind::Tartan => area_runs(item, |rings| tartan_runs(rings, s, &pattern.sett, targets)),
        OpKind::SatinColumn => match column_of(item, s.zigzag_spacing().get()) {
            Some(column) => tied(vec![satin_column(&column, &s.satin_column())]),
            None => KindRuns {
                left_out: Some(LeftOut::NoRails),
                ..KindRuns::default()
            },
        },
        OpKind::Satin if item.stroke_width.get() < NARROW_SATIN_MM => {
            let length = EmbroiderySettings::default().stitch_length();
            let runs = lines()
                .map(|l| running_stitch(&l, length, RUNNING_TOLERANCE))
                .collect();
            KindRuns {
                narrow: true,
                ..tied(runs)
            }
        }
        OpKind::Satin => tied(
            lines()
                .map(|l| satin_zigzag(&l, item.stroke_width, s.zigzag_spacing()))
                .collect(),
        ),
        // A guide line of a Guided operation steers and sews nothing (criterion 82).
        OpKind::Guided if is_guide(item) => KindRuns::default(),
        OpKind::Lettering => crate::lettering_outline::lettering_runs(s, item, targets),
        OpKind::Tatami
        | OpKind::Contour
        | OpKind::Guided
        | OpKind::Meander
        | OpKind::Circular
        | OpKind::Gradient => fill_runs(kind, s, item, targets, pattern),
    }
}

/// The runs of an area kind of `item` with their threads, or the item left out without an area.
fn area_runs(
    item: &PlanItem,
    sew: impl FnOnce(&[Ring]) -> (Vec<Vec<kurbo::Point>>, Vec<crate::operation::ThreadColour>),
) -> KindRuns {
    let rings = fill_rings(item, 0.0);
    if rings.is_empty() {
        return KindRuns {
            left_out: Some(LeftOut::NoArea),
            ..KindRuns::default()
        };
    }
    let (runs, colours) = sew(&rings);
    KindRuns {
        runs,
        colours,
        tied: true,
        ..KindRuns::default()
    }
}

/// A Tartan's runs of `rings`, each with its stripe's thread (criterion 151).
fn tartan_runs(
    rings: &[Ring],
    s: EmbroiderySettings,
    sett: &[SettStripe],
    targets: FillTargets,
) -> (Vec<Vec<kurbo::Point>>, Vec<crate::operation::ThreadColour>) {
    let mut threads: Vec<crate::operation::ThreadColour> = Vec::new();
    let stripes = sett
        .iter()
        .map(|stripe| {
            let colour = threads
                .iter()
                .position(|&t| t == stripe.thread)
                .unwrap_or_else(|| {
                    threads.push(stripe.thread);
                    threads.len() - 1
                });
            Stripe {
                colour,
                width: Mm::saturating(stripe.width_mm),
            }
        })
        .collect();
    let t = Tartan {
        sett: stripes,
        symmetric: s.symmetric(),
        angle: s.angle(),
        row_spacing: s.tartan_row_spacing(),
        stitch_length: s.tartan_stitch_length(),
    };
    let ends = TravelEnds {
        start: targets.start,
        end: None,
    };
    tartan_fill(rings, &t, ends)
        .into_iter()
        .map(|r| (r.run, threads[r.colour]))
        .unzip()
}

/// The running join from an underlay's end to the top's start (upstream's 2.5 mm running join,
/// Proposal: a straight line; the travel graph is slice 9).
const JOIN_MM: f64 = 2.5;

/// A fill's runs of `item`: the underlay first, if on, its last section joined to the top's
/// first by a running stitch in one run (criterion 73), then the top in the area grown by Expand
/// (criteria 70 to 72). With Travel on, a Tatami, Guided, Circular or Gradient fill and its
/// underlay are planned with travel from Start to End, and the top starts where the underlay
/// ended (criteria 108, 110; `adrs.md` EM41).
fn fill_runs(
    kind: OpKind,
    s: EmbroiderySettings,
    item: &PlanItem,
    targets: FillTargets,
    pattern: &PatternInput,
) -> KindRuns {
    let base = fill_rings(item, 0.0);
    if base.is_empty() {
        return KindRuns {
            left_out: Some(LeftOut::NoArea),
            ..KindRuns::default()
        };
    }
    let expand = s.expand().get();
    let top_rings: Vec<Ring> = if expand == 0.0 {
        base.clone()
    } else {
        fill_rings(item, expand)
    };
    let travels = targets.travel
        && matches!(
            kind,
            OpKind::Tatami | OpKind::Guided | OpKind::Circular | OpKind::Gradient
        );
    let fill_degrees = match kind {
        OpKind::Tatami | OpKind::Meander => i32::from(s.angle_degrees()),
        _ => 0,
    };
    // Criterion 86: a Gradient has no underlay.
    let underlay = s
        .fill_underlay(fill_degrees)
        .filter(|_| kind != OpKind::Gradient);
    let under = underlay.map(|underlay| {
        let inset = s.underlay_inset().get();
        let under_rings = if inset == 0.0 {
            base
        } else {
            fill_rings(item, -inset)
        };
        if travels {
            let ends = TravelEnds {
                start: targets.start,
                end: None,
            };
            fill_underlay_travel(&under_rings, &underlay, s.staggers(), ends)
        } else {
            let runs = fill_underlay(&under_rings, &underlay, s.staggers());
            if targets.start.is_some() {
                toward(runs, targets.start, None, None)
            } else {
                runs
            }
        }
    });
    let top = if travels {
        // The top starts where the underlay ended, as upstream's `do_underlay` hands on.
        let start = under
            .as_ref()
            .and_then(|u| u.last().and_then(|r| r.last()).copied())
            .or(targets.start);
        let ends = TravelEnds {
            start,
            end: targets.end,
        };
        travel_top(kind, s, item, &top_rings, ends)
    } else {
        let top = top_runs(kind, s, item, &top_rings);
        if targets.is_automatic() {
            top
        } else {
            // With an underlay the top only aims at End; the underlay begins at Start.
            let start = if under.is_some() { None } else { targets.start };
            toward(
                top,
                start,
                targets.end,
                row_axis(kind, i32::from(s.angle_degrees())),
            )
        }
    };
    // Criterion 149: the pattern is applied to the top's rows before ties (`adrs.md` EM49).
    let top = match &pattern.fill {
        Some(fill) => apply_fill_pattern(top, &top_rings, fill, s.max_stitch().get()),
        None => top,
    };
    let Some(mut runs) = under else {
        return KindRuns {
            runs: top,
            tied: true,
            ..KindRuns::default()
        };
    };
    let mut top = top.into_iter();
    match (runs.last_mut(), top.next()) {
        (Some(last), Some(first)) => {
            if let (Some(&from), Some(&to)) = (last.last(), first.first()) {
                let join = running_stitch(&[from, to], Mm::saturating(JOIN_MM), RUNNING_TOLERANCE);
                last.extend(join.into_iter().skip(1));
            }
            last.extend(first.into_iter().skip(1));
        }
        (None, Some(first)) => runs.push(first),
        _ => {}
    }
    runs.extend(top);
    KindRuns {
        runs,
        tied: true,
        ..KindRuns::default()
    }
}

/// A fill's top runs with Travel off.
fn top_runs(
    kind: OpKind,
    s: EmbroiderySettings,
    item: &PlanItem,
    top_rings: &[Ring],
) -> Vec<Vec<kurbo::Point>> {
    match kind {
        OpKind::Contour => contour_fill(top_rings, &s.contour()),
        OpKind::Guided => guided_runs(s, item, top_rings, None),
        OpKind::Meander => {
            let tiles = meander_tiles();
            let tile = &tiles[s.pattern().min(tiles.len() - 1)];
            meander_fill(top_rings, tile, &s.meander())
        }
        OpKind::Circular => circular_fill(
            top_rings,
            circular_centre_of(item, top_rings),
            &s.circular(),
        ),
        OpKind::Gradient => {
            let (from, to) = s.from_to();
            let sewn = gradient_rows(tatami_row_count(top_rings, &s.tatami()), from, to);
            let keep = |j: usize| sewn.get(j).copied().unwrap_or(false);
            tatami_fill_rows(top_rings, &s.tatami(), &keep)
        }
        _ => tatami_fill(top_rings, &s.tatami()),
    }
}

/// A Tatami, Guided, Circular or Gradient fill's top runs with Travel on, from `ends.start` to
/// `ends.end` (criterion 110).
fn travel_top(
    kind: OpKind,
    s: EmbroiderySettings,
    item: &PlanItem,
    top_rings: &[Ring],
    ends: TravelEnds,
) -> Vec<Vec<kurbo::Point>> {
    match kind {
        OpKind::Guided => guided_runs(s, item, top_rings, Some(ends)),
        OpKind::Circular => circular_fill_travel(
            top_rings,
            circular_centre_of(item, top_rings),
            &s.circular(),
            ends,
        ),
        OpKind::Gradient => {
            let (from, to) = s.from_to();
            let sewn = gradient_rows(tatami_row_count(top_rings, &s.tatami()), from, to);
            let keep = |j: usize| sewn.get(j).copied().unwrap_or(false);
            tatami_fill_rows_travel(top_rings, &s.tatami(), &keep, ends)
        }
        _ => tatami_fill_travel(top_rings, &s.tatami(), ends),
    }
}

/// A Circular fill's centre: the item's own, else the area's centroid (criterion 84).
fn circular_centre_of(item: &PlanItem, rings: &[Ring]) -> kurbo::Point {
    item.centre
        .map_or_else(|| centroid(rings), |c| kurbo::Point::new(c.x, c.y))
}

/// The direction of a row fill's rows at `degrees` (Tatami and Gradient), `None` for the fills
/// whose rows are not straight; the sign does not matter.
fn row_axis(kind: OpKind, degrees: i32) -> Option<kurbo::Vec2> {
    matches!(kind, OpKind::Tatami | OpKind::Gradient).then(|| {
        let a = f64::from(degrees) * (std::f64::consts::PI / 180.0);
        kurbo::Vec2::new(libm::cos(a), libm::sin(a))
    })
}

/// A Guided area's top runs: rows along its guide (copies or parallel offsets), a tatami at angle
/// 0 without one (criterion 82); joined by travel from and to `travel`'s ends when set.
fn guided_runs(
    s: EmbroiderySettings,
    item: &PlanItem,
    rings: &[Ring],
    travel: Option<TravelEnds>,
) -> Vec<Vec<kurbo::Point>> {
    let guide = item.guide.as_ref().map(polyline).filter(|g| g.len() >= 2);
    let Some(guide) = guide else {
        return match travel {
            Some(ends) => guided_fallback_travel(rings, &s.guided(), ends),
            None => guided_fallback(rings, &s.guided()),
        };
    };
    let rows = if s.guided_copy() {
        guided_copy_rows(rings, &guide, s.row_spacing())
    } else {
        parallel_rows(rings, &guide, s.row_spacing())
    };
    match travel {
        Some(ends) => guided_fill_travel(rings, &rows, &s.guided(), ends),
        None => guided_fill(rings, &rows, &s.guided()),
    }
}

/// A Ripple's runs of `item`: one per line, tied, with the fewest copies placed (criterion 48).
fn ripple_runs(s: EmbroiderySettings, item: &PlanItem) -> KindRuns {
    let ripples: Vec<_> = item
        .outlines
        .iter()
        .map(|o| (o, polyline(o)))
        .filter(|(_, l)| l.len() >= 2)
        .map(|(o, l)| ripple(o, &l, s))
        .collect();
    KindRuns {
        placed: ripples.iter().map(|r| r.placed).min(),
        runs: ripples.into_iter().map(|r| r.run).collect(),
        tied: true,
        ..KindRuns::default()
    }
}

#[cfg(test)]
#[path = "fill_tests.rs"]
mod fill_tests;

#[cfg(test)]
#[path = "fill2_tests.rs"]
mod fill2_tests;
