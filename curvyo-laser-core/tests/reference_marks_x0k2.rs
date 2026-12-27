//! Criteria 35 and 36 of `specs/x0k2-continue-job` (slice 7): the laser job makes two reference
//! crosses first; without them the job is byte for byte what it was; the places, the operation
//! that burns them, and the line span and centres the writer reports for the job map.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the goldens; review the diff.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::{write, write_with_marks};
use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_laser_core::OriginCorner;
use curvyo_laser_core::job::{
    FrameShape, JobInput, MoveKind, PlanCache, PointUm, ReferenceMarks, Start, Timeline,
    build_frame_job, build_job, frame_outline,
};
use curvyo_laser_core::operations::OperationKind::Cut;
use job_fixtures::{Page, leaf, line, own, plain};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reference_marks")
}

/// The page of the `cut_line` golden: one cut line from (20, 280) to (120, 280) mm.
fn cut_line_page() -> Page {
    let mut page = Page::new();
    page.operation(
        Cut,
        "Cut 1",
        own(Cut, 50.0, 600, 1),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 280.0),
            Point::new(120.0, 280.0),
        )])],
    );
    page
}

fn text(input: &JobInput) -> String {
    let built = build_job(input, &[], &mut PlanCache::default());
    String::from_utf8(write(input.machine.values.output_format, &built.job)).unwrap()
}

fn golden(name: &str, text: &str) {
    let path = dir().join(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(dir()).unwrap();
        std::fs::write(&path, text).unwrap();
    }
    let stored = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing golden {name}"));
    assert_eq!(text, stored, "{name} differs from its golden");
}

fn with_marks(mut page: Page) -> JobInput {
    page.input.reference_marks = ReferenceMarks::On;
    page.input
}

/// C35: the marks off write the job of before, byte for byte (the `cut_line` golden of
/// `specs/0029`).
#[test]
fn c35_with_the_marks_off_the_job_is_byte_for_byte_as_before() {
    let off = text(&cut_line_page().input);
    let before = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/output/grbl/cut_line.gcode"),
    )
    .unwrap();
    assert_eq!(off, before);
}

/// C36: with the marks on the job begins after its preamble with two crosses, mark 1 then mark 2,
/// then the job as before (golden). The lower-left mark lies 5 mm beyond the corner on each axis.
#[test]
fn c36_the_job_begins_with_two_crosses_and_goes_on_as_before() {
    let on = text(&with_marks(cut_line_page()));
    golden("cut_line_reference_marks.gcode", &on);
    let off = text(&cut_line_page().input);
    let (head, body) = on.split_once("M4 S0\n").unwrap();
    assert_eq!(head, off.split_once("M4 S0\n").unwrap().0, "the preamble");
    let lines: Vec<&str> = body.lines().collect();
    // Page (15, 285) is the lower-left mark: on a bottom-left bed its Y is 300 - 285.
    assert_eq!(lines[0], "G0 X12.000 Y15.000");
    assert_eq!(lines[1], "G1 X18.000 Y15.000 F600 S500");
    assert_eq!(lines[2], "G0 X15.000 Y18.000");
    assert_eq!(lines[3], "G1 X15.000 Y12.000");
    assert_eq!(lines[4], "G0 X122.000 Y25.000");
    assert_eq!(lines[6], "G0 X125.000 Y28.000");
    assert!(
        off.split_once("M4 S0\n")
            .unwrap()
            .1
            .starts_with("G0 X20.000 Y20.000"),
        "the job as before follows the marks: {off}"
    );
    assert!(lines[8..].starts_with(&["G0 X20.000 Y20.000"]), "{lines:?}");
}

/// C36: the same with M3 (laser mode off), the laser switches off before each travel.
#[test]
fn c36_the_marks_come_with_m3_as_well() {
    let mut page = cut_line_page();
    page.values().laser_mode = false;
    let on = text(&with_marks(page));
    golden("cut_line_reference_marks_m3.gcode", &on);
    assert!(
        on.contains("M3 S500\nG1 X18.000 Y15.000 F600\nM5\nG0 X15.000 Y18.000"),
        "{on}"
    );
}

/// C36: the writer reports the lines of the crosses (first to last, counted from 1) and the centres
/// in the file's own mm: the midpoints of the arms in the text.
#[test]
fn c36_the_writer_reports_the_span_and_the_centres_of_the_crosses() {
    let input = with_marks(cut_line_page());
    let built = build_job(&input, &[], &mut PlanCache::default());
    let written = write_with_marks(input.machine.values.output_format, &built.job, None);
    let span = written.marks.unwrap();
    let text = String::from_utf8(written.bytes).unwrap();
    let all: Vec<&str> = text.lines().collect();
    let [first, last] = span.lines;
    let cross = &all[(first - 1) as usize..last as usize];
    assert_eq!(
        cross.len(),
        8,
        "four arms of a travel and a burn: {cross:?}"
    );
    assert!(cross[0].starts_with("G0 X12.000 Y15.000"), "{cross:?}");
    assert_eq!(all[last as usize], "G0 X20.000 Y20.000", "the job follows");
    assert_eq!(centres_mm(span), [[15.0, 15.0], [125.0, 25.0]]);
    let off = write_with_marks(
        input.machine.values.output_format,
        &build_job(&cut_line_page().input, &[], &mut PlanCache::default()).job,
        None,
    );
    assert!(off.marks.is_none());
}

/// C36: the lower-left corner is the smallest X and the largest page Y on every origin corner; the
/// centres are reported in the file's frame.
#[test]
fn c36_the_centres_follow_the_origin_corner_of_the_machine() {
    for (corner, expected) in [
        (OriginCorner::BottomLeft, [[15.0, 15.0], [125.0, 25.0]]),
        (OriginCorner::TopLeft, [[15.0, 285.0], [125.0, 275.0]]),
        (OriginCorner::BottomRight, [[385.0, 15.0], [275.0, 25.0]]),
        (OriginCorner::TopRight, [[385.0, 285.0], [275.0, 275.0]]),
    ] {
        let input = with_marks(cut_line_page().corner(corner));
        let built = build_job(&input, &[], &mut PlanCache::default());
        let written = write_with_marks(input.machine.values.output_format, &built.job, None);
        assert_eq!(centres_mm(written.marks.unwrap()), expected, "{corner:?}");
    }
}

/// C36: the crosses burn with the operation of the least power per speed; the first on a tie.
#[test]
fn c36_the_least_energy_operation_burns_the_crosses() {
    let mut page = cut_line_page();
    page.operation(
        Cut,
        "Cut 2",
        own(Cut, 20.0, 600, 1),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 250.0),
            Point::new(60.0, 250.0),
        )])],
    );
    page.operation(
        Cut,
        "Cut 3",
        own(Cut, 80.0, 600, 1),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 240.0),
            Point::new(60.0, 240.0),
        )])],
    );
    let input = with_marks(page);
    let built = build_job(&input, &[], &mut PlanCache::default());
    let marks: Vec<_> = built
        .job
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Mark)
        .collect();
    assert_eq!(marks.len(), 4);
    assert!(marks.iter().all(|m| m.block == 1), "Cut 2 has 20 %");
    let text = String::from_utf8(write(input.machine.values.output_format, &built.job)).unwrap();
    assert!(text.contains("G1 X18.000 Y15.000 F600 S200"), "{text}");
    // A tie goes to the first operation in run order.
    let mut tie = cut_line_page();
    tie.operation(
        Cut,
        "Cut 2",
        own(Cut, 50.0, 600, 1),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 250.0),
            Point::new(60.0, 250.0),
        )])],
    );
    let built = build_job(&with_marks(tie), &[], &mut PlanCache::default());
    assert!(
        built
            .job
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Mark)
            .all(|m| m.block == 0)
    );
}

/// C35, C38: Start Head position makes no marks, and a page without work makes none.
#[test]
fn c38_head_position_and_an_empty_page_make_no_marks() {
    let head = with_marks(cut_line_page().start(Start::HeadPosition));
    let built = build_job(&head, &[], &mut PlanCache::default());
    assert!(built.job.marks.is_none());
    assert!(built.job.moves.iter().all(|m| m.kind != MoveKind::Mark));
    let empty = with_marks(Page::new());
    assert!(
        build_job(&empty, &[], &mut PlanCache::default())
            .job
            .marks
            .is_none()
    );
}

/// C36: marks stay inside the bed by half a cross, however near the work is to the edge, and a
/// job at the edge is not moved by them.
#[test]
fn c36_marks_stay_inside_the_bed() {
    let mut page = Page::new();
    page.operation(
        Cut,
        "Cut 1",
        own(Cut, 50.0, 600, 1),
        plain(),
        vec![leaf(vec![line(
            Point::new(1.0, 299.0),
            Point::new(399.0, 1.0),
        )])],
    );
    let built = build_job(&with_marks(page), &[], &mut PlanCache::default());
    let [a, b] = built.job.marks.unwrap();
    assert_eq!(a, PointUm::new(3_000, 297_000));
    assert_eq!(b, PointUm::new(397_000, 3_000));
}

/// C36: a moved pair is burned where the operator put it (kept inside the bed, 10 mm apart); a
/// pair that cannot be 10 mm apart makes no marks.
#[test]
fn c36_a_moved_pair_is_burned_where_it_lies() {
    let at = [PointUm::new(60_000, 40_000), PointUm::new(200_000, 150_000)];
    let mut input = cut_line_page().input;
    input.reference_marks = ReferenceMarks::Moved(at);
    let built = build_job(&input, &[], &mut PlanCache::default());
    assert_eq!(built.job.marks, Some(at));
    input.reference_marks =
        ReferenceMarks::Moved([PointUm::new(60_000, 40_000), PointUm::new(64_000, 43_000)]);
    assert!(
        build_job(&input, &[], &mut PlanCache::default())
            .job
            .marks
            .is_none()
    );
}

/// C36: Frame traces the job's box with the marks, and the time counts them.
#[test]
fn c36_frame_and_time_include_the_marks() {
    let off = cut_line_page().input;
    let on = with_marks(cut_line_page());
    let frame = |input: &JobInput| {
        let built = build_frame_job(input, &[], &mut PlanCache::default());
        let ring = frame_outline(&built.job, FrameShape::Rectangle).unwrap();
        let (xs, ys): (Vec<i64>, Vec<i64>) = ring.iter().map(|p| (p.x, p.y)).unzip();
        (
            (
                xs.iter().min().copied().unwrap(),
                ys.iter().min().copied().unwrap(),
            ),
            (
                xs.iter().max().copied().unwrap(),
                ys.iter().max().copied().unwrap(),
            ),
        )
    };
    assert_eq!(frame(&off), ((20_000, 20_000), (120_000, 20_000)));
    assert_eq!(frame(&on), ((12_000, 12_000), (128_000, 28_000)));
    let time = |input: &JobInput| {
        Timeline::of(&build_job(input, &[], &mut PlanCache::default()).job).total_s()
    };
    assert!(time(&on) > time(&off));
}

/// C36: with User origin the work stands where it stood; the marks do not move it.
#[test]
fn c36_the_marks_do_not_move_the_work_with_user_origin() {
    let mut off = cut_line_page().start(Start::UserOrigin);
    off.input.user_origin = Some(PointUm::new(100_000, 100_000));
    let mut on = off.input.clone();
    on.reference_marks = ReferenceMarks::On;
    let (off, on) = (
        build_job(&off.input, &[], &mut PlanCache::default()),
        build_job(&on, &[], &mut PlanCache::default()),
    );
    assert_eq!(off.job.shift, on.job.shift);
    assert_eq!(off.job.home, on.job.home);
    assert!(on.job.marks.is_some());
}

/// The centres of a marks' span as bare millimetres.
fn centres_mm(span: machine_formats_core::laser::MarkSpan) -> [[f64; 2]; 2] {
    span.centres.map(|c| c.map(|m| m.0))
}
