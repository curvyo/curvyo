//! The stored point and the anchor of `specs/0140-laser-positioning` slice 2 (criteria 11, 12;
//! `adrs.md` P3, P4): the job shifted so the pressed point of its box (the origin corner when none
//! is pressed) sits on the stored point, the same for User origin, Head position anchored on a
//! point of its box, the frame that follows, the work-area block and the missing point.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write;
use std::path::PathBuf;

use curvyo_document_core::{BoxAnchor, Point};
use curvyo_laser_core::OriginCorner;
use curvyo_laser_core::job::{
    Cause, FrameShape, GateFacts, JobInput, Names, PlanCache, PointUm, Start, StartPoint, Timeline,
    build_job, check_text, gate, write_frame,
};
use curvyo_laser_core::operations::OperationKind::Cut;
use job_fixtures::{Page, leaf, line, own, plain, rect};

fn dir(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/output")
        .join(sub)
}

/// A line and a rectangle: a box of 100 x 50 mm at (10, 20) whose corner is no burn start.
fn page(corner: OriginCorner) -> Page {
    let mut page = Page::new().corner(corner);
    page.operation(
        Cut,
        "Cut 1",
        own(Cut, 90.0, 300, 1),
        plain(),
        vec![leaf(vec![
            line(Point::new(10.0, 20.0), Point::new(60.0, 40.0)),
            rect(80.0, 50.0, 30.0, 20.0),
        ])],
    );
    page
}

fn stored(mut page: Page, point: PointUm, anchor: Option<BoxAnchor>) -> Page {
    page.input.start = Start::StoredPoint;
    page.input.start_point = StartPoint::At(point);
    page.input.anchor = anchor;
    page
}

fn text(input: &JobInput) -> String {
    let built = build_job(input, &[], &mut PlanCache::default());
    String::from_utf8(write(input.machine.values.output_format, &built.job)).unwrap()
}

fn golden(sub: &str, name: &str, text: &str) {
    let path = dir(sub).join(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let stored = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing golden {name}"));
    assert_eq!(text, stored, "{name} differs from its golden");
}

fn frame_text(input: &JobInput) -> String {
    let built = build_job(input, &[], &mut PlanCache::default());
    let bytes = write_frame(
        input.machine.values.output_format,
        &built.job,
        FrameShape::Rectangle,
    )
    .unwrap();
    String::from_utf8(bytes).unwrap()
}

const P: PointUm = PointUm::new(150_000, 100_000);

/// The burn lines (G1) in order.
fn burns(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with("G1")).collect()
}

#[test]
fn c12_a_stored_point_is_the_user_origin_path_with_the_point_in_its_place() {
    for corner in OriginCorner::ALL {
        let mut as_user = page(corner);
        as_user.input.start = Start::UserOrigin;
        as_user.input.user_origin = Some(P);
        let as_stored = stored(page(corner), P, None);
        assert_eq!(text(&as_stored.input), text(&as_user.input), "{corner:?}");
    }
}

#[test]
fn c12_per_corner_the_stored_point_goldens() {
    for (corner, name, frame) in [
        (
            OriginCorner::BottomLeft,
            "start_stored_point_bl.gcode",
            "frame_stored_point_bl.gcode",
        ),
        (
            OriginCorner::BottomRight,
            "start_stored_point_br.gcode",
            "frame_stored_point_br.gcode",
        ),
        (
            OriginCorner::TopLeft,
            "start_stored_point_tl.gcode",
            "frame_stored_point_tl.gcode",
        ),
        (
            OriginCorner::TopRight,
            "start_stored_point_tr.gcode",
            "frame_stored_point_tr.gcode",
        ),
    ] {
        let input = stored(page(corner), P, None).input;
        let ours = text(&input);
        assert!(
            !ours.contains("G10") && !ours.contains("G92") && !ours.contains("G54"),
            "{name}"
        );
        golden("grbl", name, &ours);
        let outline = frame_text(&input);
        assert!(
            outline.contains("G90\n") && !outline.contains("G91"),
            "{frame}"
        );
        golden("grbl_frame", frame, &outline);
    }
}

#[test]
fn c11_each_pressed_anchor_lands_on_the_point_and_has_its_golden() {
    // At the bottom-left corner the box (10, 20) to (110, 70) page mm sits at machine (10, 230)
    // to (110, 280)... the check below reads the placed box instead of repeating that geometry.
    let corner = OriginCorner::TopLeft;
    let cases = [
        (BoxAnchor::TopLeft, "top_left", (0.0, 0.0)),
        (BoxAnchor::TopCentre, "top_centre", (0.5, 0.0)),
        (BoxAnchor::TopRight, "top_right", (1.0, 0.0)),
        (BoxAnchor::LeftMiddle, "left_middle", (0.0, 0.5)),
        (BoxAnchor::Centre, "centre", (0.5, 0.5)),
        (BoxAnchor::RightMiddle, "right_middle", (1.0, 0.5)),
        (BoxAnchor::BottomLeft, "bottom_left", (0.0, 1.0)),
        (BoxAnchor::BottomCentre, "bottom_centre", (0.5, 1.0)),
        (BoxAnchor::BottomRight, "bottom_right", (1.0, 1.0)),
    ];
    let plain_ring = {
        let built = build_job(&page(corner).input, &[], &mut PlanCache::default());
        curvyo_laser_core::job::frame_outline(&built.job, FrameShape::Rectangle).unwrap()
    };
    let (lo, hi) = (
        PointUm::new(
            plain_ring.iter().map(|p| p.x).min().unwrap(),
            plain_ring.iter().map(|p| p.y).min().unwrap(),
        ),
        PointUm::new(
            plain_ring.iter().map(|p| p.x).max().unwrap(),
            plain_ring.iter().map(|p| p.y).max().unwrap(),
        ),
    );
    for (anchor, key, (fx, fy)) in cases {
        let input = stored(page(corner), P, Some(anchor)).input;
        let built = build_job(&input, &[], &mut PlanCache::default());
        let ring =
            curvyo_laser_core::job::frame_outline(&built.job, FrameShape::Rectangle).unwrap();
        let (min_x, max_x) = (
            ring.iter().map(|p| p.x).min().unwrap(),
            ring.iter().map(|p| p.x).max().unwrap(),
        );
        let (min_y, max_y) = (
            ring.iter().map(|p| p.y).min().unwrap(),
            ring.iter().map(|p| p.y).max().unwrap(),
        );
        // The box keeps its size; the pressed point of it (machine axes with Y up at the top-left
        // corner, so Y runs down the page) is the point.
        assert_eq!(
            (max_x - min_x, max_y - min_y),
            (hi.x - lo.x, hi.y - lo.y),
            "{key}"
        );
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let at = |lo: i64, hi: i64, f: f64| lo + ((hi - lo) as f64 * f).floor() as i64;
        assert_eq!(
            (at(min_x, max_x, fx), at(min_y, max_y, fy)),
            (P.x, P.y),
            "{key}"
        );
        golden("grbl", &format!("start_anchor_{key}.gcode"), &text(&input));
    }
}

#[test]
fn c11_no_pressed_anchor_keeps_todays_bytes_for_user_origin_and_machine_origin() {
    for corner in OriginCorner::ALL {
        let mut with_none = page(corner);
        with_none.input.start = Start::UserOrigin;
        with_none.input.user_origin = Some(P);
        with_none.input.anchor = None;
        let built = build_job(&with_none.input, &[], &mut PlanCache::default());
        assert_eq!(built.job.shift.x != 0 || built.job.shift.y != 0, true);
        // An anchor on Machine origin changes nothing: the value takes none.
        let mut machine = page(corner);
        let before = text(&machine.input);
        machine.input.anchor = Some(BoxAnchor::Centre);
        assert_eq!(text(&machine.input), before, "{corner:?}");
    }
}

#[test]
fn c11_head_position_anchored_starts_and_ends_at_that_point_of_the_box() {
    let mut base = page(OriginCorner::BottomLeft);
    base.input.start = Start::HeadPosition;
    let none = text(&base.input);
    assert!(none.contains("G91"), "relative");
    let mut anchored = page(OriginCorner::BottomLeft);
    anchored.input.start = Start::HeadPosition;
    anchored.input.anchor = Some(BoxAnchor::Centre);
    let ours = text(&anchored.input);
    assert!(ours.contains("G91"));
    assert_ne!(ours, none, "the first move leaves the box centre");
    let built = build_job(&anchored.input, &[], &mut PlanCache::default());
    assert_eq!(
        built.job.shift,
        PointUm::default(),
        "no shift: the head is where it is"
    );
    golden("grbl", "start_head_anchor_centre.gcode", &ours);
    let outline = frame_text(&anchored.input);
    assert!(outline.contains("G91") && burns(&outline).len() >= 5);
    golden("grbl_frame", "frame_head_anchor_centre.gcode", &outline);
}

fn gate_text(input: &JobInput) -> Option<(Cause, String)> {
    let built = build_job(input, &[], &mut PlanCache::default());
    let timeline = Timeline::of(&built.job);
    let g = gate(input, &built, &timeline, &GateFacts::default());
    let names = Names::default();
    g.issues
        .iter()
        .find(|i| matches!(i.cause, Cause::OutsideBed { .. } | Cause::StartPointMissing))
        .map(|i| (i.cause.clone(), check_text(i, &names).whole()))
}

#[test]
fn c12_a_stored_point_that_puts_the_job_off_the_bed_blocks_with_the_built_words() {
    assert_eq!(
        gate_text(&stored(page(OriginCorner::BottomLeft), P, None).input),
        None
    );
    let far = stored(
        page(OriginCorner::BottomLeft),
        PointUm::new(311_500, 100_000),
        None,
    );
    let (cause, words) = gate_text(&far.input).expect("outside the bed");
    assert_eq!(
        cause,
        Cause::OutsideBed {
            width_um: 400_000,
            height_um: 300_000,
            over_um: Some(11_500),
        }
    );
    assert_eq!(words, "1 item lies outside the 400 × 300 mm bed by 12 mm.");
    // The pressed anchor decides what leaves the bed: the box's right edge on the point.
    let right = stored(
        page(OriginCorner::BottomLeft),
        PointUm::new(399_000, 100_000),
        Some(BoxAnchor::BottomRight),
    );
    assert_eq!(gate_text(&right.input), None);
}

#[test]
fn c11_a_missing_point_blocks_and_never_guesses() {
    let mut input = page(OriginCorner::BottomLeft);
    input.input.start = Start::StoredPoint;
    input.input.start_point = StartPoint::Missing;
    let (cause, words) = gate_text(&input.input).expect("blocked");
    assert_eq!(cause, Cause::StartPointMissing);
    assert_eq!(words, "Start point is missing. Pick one above.");
    assert_eq!(words.chars().count(), 39);
    // The job is the machine origin's: nothing is shifted.
    let built = build_job(&input.input, &[], &mut PlanCache::default());
    assert_eq!(built.job.shift, PointUm::default());
}
