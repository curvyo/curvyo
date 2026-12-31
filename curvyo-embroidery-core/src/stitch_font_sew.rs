//! A text in an Ink/Stitch font sewn as the font's digitiser made it (`specs/0160-embroidery`
//! criterion 163, Frage 511 A, `adrs.md` EM56): each glyph element's own parameters mapped to
//! Curvyo's satin column, tatami fill and running stitch, the elements in the font's own order,
//! the letters in reading order; the operation gives only the thread, the place in the job, the
//! ties and Trim after.

use std::collections::BTreeMap;

use curvyo_inkstitch_core::lettering::{FillParams, ObjectCommand, Params, RunParams, SatinParams};
use curvyo_inkstitch_core::{
    Angle, CentreWalk, ContourUnderlay, FillUnderlay, Mm, Offset, RUNNING_TOLERANCE, SatinColumn,
    SatinColumnSettings, Subpath, Tatami, TravelEnds, ZigzagUnderlay, bean_stitch,
    fill_underlay_travel, repeat_passes, running_stitch, satin_column, tatami_fill_travel,
};
use kurbo::{BezPath, PathEl, Point};

use crate::plan::FLATTEN_MM;

use crate::item_runs::KindRuns;

/// How one element sews.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StitchPart {
    /// A satin column between two rails (and rungs).
    Satin,
    /// A tatami fill of its closed paths.
    Fill,
    /// A running stitch along each path.
    Run,
}

/// One path of an element in page mm: flattened, with its nodes (on-curve points).
#[derive(Debug, Clone, PartialEq)]
pub struct StitchPath {
    /// The flattened points; a closed path ends on its start.
    pub line: Vec<Point>,
    /// The nodes in order.
    pub nodes: Vec<Point>,
    /// Whether the path is closed.
    pub closed: bool,
}

/// One element of a glyph, placed on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchElement {
    /// How it sews.
    pub part: StitchPart,
    /// Its paths.
    pub paths: Vec<StitchPath>,
    /// Its `inkstitch:*` parameters as written.
    pub params: BTreeMap<String, String>,
    /// Its object commands by name with their page positions.
    pub commands: Vec<(String, Point)>,
}

impl StitchElement {
    fn command(&self, wanted: ObjectCommand) -> Option<Point> {
        self.commands
            .iter()
            .find(|(name, _)| ObjectCommand::from_name(name) == Some(wanted))
            .map(|(_, at)| *at)
    }
}

/// `path`'s subpaths (page mm) flattened within [`FLATTEN_MM`], each with its on-curve nodes:
/// a glyph element's paths as [`StitchElement`] takes them.
#[must_use]
pub fn stitch_paths(path: &BezPath) -> Vec<StitchPath> {
    let mut out: Vec<StitchPath> = Vec::new();
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(q) => out.push(StitchPath {
                line: Vec::new(),
                nodes: vec![q],
                closed: false,
            }),
            PathEl::ClosePath => {
                if let Some(last) = out.last_mut() {
                    last.closed = true;
                    if let Some(&first) = last.nodes.first() {
                        last.nodes.push(first);
                    }
                }
            }
            other => {
                if let (Some(last), Some(end)) = (out.last_mut(), other.end_point()) {
                    last.nodes.push(end);
                }
            }
        }
    }
    let mut lines: Vec<Vec<Point>> = Vec::new();
    curvyo_geometry_core::flatten_path(path.iter(), FLATTEN_MM, |el| match el {
        PathEl::MoveTo(q) => lines.push(vec![q]),
        PathEl::LineTo(q) => {
            if let Some(line) = lines.last_mut() {
                line.push(q);
            }
        }
        PathEl::ClosePath => {
            if let Some(line) = lines.last_mut()
                && let Some(&first) = line.first()
            {
                line.push(first);
            }
        }
        _ => {}
    });
    for (path, line) in out.iter_mut().zip(lines) {
        path.line = line;
    }
    out
}

/// The glyphs of a text in an Ink/Stitch font, one element list per letter in reading order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StitchText {
    /// Per letter, its elements in the font's order.
    pub letters: Vec<Vec<StitchElement>>,
}

fn pairs(paths: &[StitchPath]) -> Vec<(Vec<Point>, Vec<Point>)> {
    paths
        .iter()
        .map(|p| (p.line.clone(), p.nodes.clone()))
        .collect()
}

/// The satin's needle points, its rails turned so it starts at the end nearer `from`.
fn satin_run(element: &StitchElement, from: Option<Point>) -> Vec<Point> {
    let mut paths = pairs(&element.paths);
    let first = paths
        .iter()
        .find_map(|(line, _)| line.first().zip(line.last()));
    let start = element.command(ObjectCommand::StartingPoint).or(from);
    if let (Some((&head, &tail)), Some(start)) = (first, start)
        && tail.distance(start) < head.distance(start)
    {
        for (line, nodes) in &mut paths {
            line.reverse();
            nodes.reverse();
        }
    }
    let subpaths: Vec<Subpath<'_>> = paths
        .iter()
        .map(|(line, nodes)| Subpath { line, nodes })
        .collect();
    let Some(column) = SatinColumn::from_subpaths(&subpaths) else {
        return Vec::new();
    };
    let p = SatinParams::read(Params(&element.params));
    let mm = Mm::saturating;
    let offset = |v: f64| Offset::new(v).unwrap_or_default();
    let settings = SatinColumnSettings {
        zigzag_spacing: mm(p.zigzag_spacing_mm),
        pull_compensation: offset(p.pull_compensation_mm),
        short_stitch_inset: p.short_stitch_inset,
        short_stitch_distance: mm(p.short_stitch_distance_mm),
        centre_walk: p.centre_walk.map(|(length, repeats)| CentreWalk {
            stitch_length: mm(length),
            repeats: u8::try_from(repeats.clamp(1, 9)).unwrap_or(1),
        }),
        contour: p.contour.map(|(length, inset)| ContourUnderlay {
            stitch_length: mm(length),
            inset: offset(inset),
        }),
        zigzag: p.zigzag.map(|(spacing, inset)| ZigzagUnderlay {
            spacing: mm(spacing),
            inset: offset(inset),
        }),
    };
    satin_column(&column, &settings)
}

/// The fill's sections from its start marker (else `from`) to its end marker, its underlay first.
fn fill_runs(element: &StitchElement, from: Option<Point>) -> Vec<Vec<Point>> {
    let rings: Vec<Vec<Point>> = element
        .paths
        .iter()
        .filter(|p| p.line.len() >= 3)
        .map(|p| p.line.clone())
        .collect();
    let p = FillParams::read(Params(&element.params));
    let angle = |deg: f64| Angle::from_degrees(deg).unwrap_or_default();
    let staggers = u8::try_from(p.staggers.clamp(1, 255)).unwrap_or(4);
    let ends = TravelEnds {
        start: element.command(ObjectCommand::StartingPoint).or(from),
        end: element.command(ObjectCommand::EndingPoint),
    };
    let mut out = Vec::new();
    if let Some((deg, spacing, longest)) = p.underlay {
        let underlay = FillUnderlay {
            angle: angle(deg),
            row_spacing: Mm::saturating(spacing),
            max_stitch: Mm::saturating(longest),
        };
        out.extend(fill_underlay_travel(
            &rings,
            &underlay,
            staggers,
            TravelEnds { end: None, ..ends },
        ));
    }
    let tatami = Tatami {
        angle: angle(p.angle_deg),
        row_spacing: Mm::saturating(p.row_spacing_mm),
        end_row_spacing: None,
        max_stitch: Mm::saturating(p.max_stitch_length_mm),
        staggers,
    };
    let start = out
        .last()
        .and_then(|run| run.last().copied())
        .or(ends.start);
    out.extend(tatami_fill_travel(
        &rings,
        &tatami,
        TravelEnds { start, ..ends },
    ));
    out
}

/// Each path's running stitch, entered at its end nearer the start marker (else `from`).
fn run_runs(element: &StitchElement, from: Option<Point>) -> Vec<Vec<Point>> {
    let p = RunParams::read(Params(&element.params));
    let mut at = element.command(ObjectCommand::StartingPoint).or(from);
    let mut out = Vec::new();
    for path in &element.paths {
        let mut line = path.line.clone();
        if let (Some(&head), Some(&tail), Some(start)) = (line.first(), line.last(), at)
            && !path.closed
            && tail.distance(start) < head.distance(start)
        {
            line.reverse();
        }
        let stitches = running_stitch(&line, Mm::saturating(p.stitch_length_mm), RUNNING_TOLERANCE);
        let repeats = u8::try_from(p.repeats.clamp(1, 255)).unwrap_or(1);
        let mut run = repeat_passes(&stitches, repeats);
        if p.bean_repeats > 0 {
            run = bean_stitch(
                &run,
                u8::try_from(p.bean_repeats.clamp(1, 255)).unwrap_or(1),
            );
        }
        at = run.last().copied().or(at);
        out.push(run);
    }
    out
}

/// The runs of `text`: letter after letter, element after element, each element entered from
/// where the last one ended unless the font marks its start (criterion 163; the routing of
/// criterion 158 is the reading order). `start` is the text's own Start, if any.
pub(crate) fn stitch_text_runs(text: &StitchText, start: Option<Point>) -> KindRuns {
    let mut out = KindRuns {
        tied: true,
        ..KindRuns::default()
    };
    let mut at = start;
    for element in text.letters.iter().flatten() {
        let runs = match element.part {
            StitchPart::Satin => vec![satin_run(element, at)],
            StitchPart::Fill => fill_runs(element, at),
            StitchPart::Run => run_runs(element, at),
        };
        for run in runs.into_iter().filter(|r| r.len() >= 2) {
            at = run.last().copied();
            out.runs.push(run);
        }
    }
    out
}
