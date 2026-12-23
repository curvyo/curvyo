use curvyo_document_core::Length;
use serde_json::json;

use super::*;
use crate::job_moves::MoveKind::{Cut, Mark, Rapid};
use crate::tool_runs::ToolRun;
use crate::tools::Tool;

fn stock(w: f64, h: f64) -> StockRegion {
    StockRegion::from_rings(vec![vec![
        Point::new(0.0, 0.0),
        Point::new(w, 0.0),
        Point::new(w, h),
        Point::new(0.0, h),
    ]])
    .expect("a rectangle is a region")
}

fn bounds() -> (WorkPoint, WorkPoint) {
    (
        WorkPoint::mm(50.0, 30.0, 0.0),
        WorkPoint::mm(100.0, 60.0, 0.0),
    )
}

fn site<'a>(region: Option<&'a StockRegion>, keep: &'a [KeepOut]) -> Site<'a> {
    Site {
        kind: ToolKind::Flat,
        radius: Length::from_mm(3.0),
        bounds: Some(bounds()),
        region,
        keep_outs: keep,
        page: (Length::from_mm(300.0), Length::from_mm(200.0)),
        widest_radius: Length::from_mm(3.0),
    }
}

fn xy(p: WorkPoint) -> [f64; 2] {
    [p.x(), p.y()]
}

#[test]
fn the_register_reads_off_on_and_moved_and_counts_a_damaged_value() {
    let read = |v: serde_json::Value| ReferenceMarks::read(Some(&v));
    assert_eq!(ReferenceMarks::read(None), (ReferenceMarks::Off, false));
    assert_eq!(read(json!({"on": true})), (ReferenceMarks::On, false));
    assert_eq!(read(json!({"on": false})), (ReferenceMarks::Off, false));
    assert_eq!(
        read(json!({"on": true, "at_um": [[1_000, 2_000], [30_000, 40_000]]})),
        (
            ReferenceMarks::Moved([PointUm::new(1_000, 2_000), PointUm::new(30_000, 40_000)]),
            false
        )
    );
    for bad in [
        json!(true),
        json!({"on": 1}),
        json!({"on": true, "at_um": [[1, 2]]}),
        json!({"on": true, "at_um": [[1, 2], ["x", 4]]}),
    ] {
        assert_eq!(read(bad.clone()), (ReferenceMarks::Off, true), "{bad}");
    }
}

#[test]
fn a_pointed_or_flat_tool_marks_and_a_ball_nose_does_not() {
    assert!(can_mark(ToolKind::VBit));
    assert!(can_mark(ToolKind::Drill));
    assert!(can_mark(ToolKind::Flat));
    assert!(!can_mark(ToolKind::Ball));
}

#[test]
fn the_default_marks_lie_beyond_the_toolpath_box_by_the_radius_and_two_millimetres() {
    let board = stock(300.0, 200.0);
    let pair = site(Some(&board), &[])
        .marks(ReferenceMarks::On)
        .expect("room");
    assert_eq!(xy(pair[0]), [45.0, 25.0]);
    assert_eq!(xy(pair[1]), [105.0, 65.0]);
}

#[test]
fn a_page_without_stock_makes_no_default_marks_and_says_so() {
    assert_eq!(
        site(None, &[]).marks(ReferenceMarks::On),
        Err(Some(NoMarks::NoStock))
    );
}

#[test]
fn a_ball_nose_first_says_so_before_anything_else() {
    let mut s = site(None, &[]);
    s.kind = ToolKind::Ball;
    assert_eq!(s.marks(ReferenceMarks::On), Err(Some(NoMarks::BallNose)));
    let board = stock(300.0, 200.0);
    s.region = Some(&board);
    assert_eq!(s.marks(ReferenceMarks::On), Err(Some(NoMarks::BallNose)));
}

#[test]
fn no_room_when_a_corner_leaves_the_stock_or_meets_a_keep_out() {
    // The lower-left spot would sit at x 45, but the stock starts at 46 and the tool is 3 mm wide.
    let board = StockRegion::from_rings(vec![vec![
        Point::new(46.0, 0.0),
        Point::new(300.0, 0.0),
        Point::new(300.0, 200.0),
        Point::new(46.0, 200.0),
    ]])
    .expect("region");
    assert_eq!(
        site(Some(&board), &[]).marks(ReferenceMarks::On),
        Err(Some(NoMarks::NoRoom))
    );
    let clamp = KeepOut {
        id: "c".into(),
        name: "Clamp".into(),
        footprint: vec![[40.0, 20.0], [44.0, 20.0], [44.0, 28.0], [40.0, 28.0]],
        top: crate::keep_out::Top::Unknown,
    };
    let board = stock(300.0, 200.0);
    let keep = [clamp];
    assert_eq!(
        site(Some(&board), &keep).marks(ReferenceMarks::On),
        Err(Some(NoMarks::NoRoom)),
        "a clamp within the radius plus 2 mm of a spot"
    );
}

#[test]
fn a_job_that_cuts_nothing_says_nothing() {
    let mut s = site(None, &[]);
    s.bounds = None;
    assert_eq!(s.marks(ReferenceMarks::On), Err(None));
    assert_eq!(site(None, &[]).marks(ReferenceMarks::Off), Err(None));
}

#[test]
fn a_moved_pair_is_cut_without_a_stock_and_kept_inside_the_page_and_apart() {
    let um = |x: f64, y: f64| PointUm::of_mm(Point::new(x, y));
    // Page Y is 200 high: page (10, 190) is work (10, 10).
    let pair = site(None, &[])
        .marks(ReferenceMarks::Moved([um(10.0, 190.0), um(250.0, 20.0)]))
        .expect("a moved pair");
    assert_eq!(xy(pair[0]), [10.0, 10.0]);
    assert_eq!(xy(pair[1]), [250.0, 180.0]);
    let off = site(None, &[])
        .marks(ReferenceMarks::Moved([um(-5.0, 190.0), um(500.0, 20.0)]))
        .expect("clamped into the page");
    assert_eq!(xy(off[0]), [0.0, 10.0]);
    assert_eq!(xy(off[1]), [300.0, 180.0]);
    assert_eq!(
        site(None, &[]).marks(ReferenceMarks::Moved([um(10.0, 190.0), um(15.0, 190.0)])),
        Err(Some(NoMarks::NoRoom)),
        "5 mm apart is one point"
    );
}

#[test]
fn a_dragged_mark_stops_ten_millimetres_from_the_other() {
    let s = site(None, &[]);
    let centres = [
        WorkPoint::mm(10.0, 10.0, 0.0),
        WorkPoint::mm(100.0, 10.0, 0.0),
    ];
    let moved = s.moved(centres, 1, WorkPoint::mm(12.0, 10.0, 0.0));
    assert!((apart(moved[0], moved[1]) - MIN_APART_MM - STOP_MARGIN_MM).abs() < 1e-9);
    assert_eq!(moved[0], centres[0], "the other mark stays");
    let far = s.moved(centres, 0, WorkPoint::mm(-40.0, 10.0, 0.0));
    assert_eq!(xy(far[0]), [0.0, 10.0], "kept inside the page");
}

fn job_with_two_runs() -> CncJob {
    let run = |operation, first_move| ToolRun {
        number: 1,
        tool: Tool::new_of(ToolKind::Flat, "flat"),
        operation,
        first_move,
    };
    let at = |kind, x, z, feed| Move {
        kind,
        to: WorkPoint::mm(x, 0.0, z),
        feed,
        operation: 1,
        pass: 1,
        arc: None,
    };
    CncJob {
        moves: vec![
            at(MoveKind::Rapid, 0.0, 5.0, None),
            at(MoveKind::Rapid, 10.0, 5.0, None),
            at(
                MoveKind::Cut,
                20.0,
                -1.0,
                Some(FeedMmMin::new(500.0).unwrap()),
            ),
        ],
        runs: vec![run(1, 0), run(2, 2)],
        ..CncJob::default()
    }
}

#[test]
fn the_spots_are_the_first_moves_after_the_start_and_belong_to_the_first_run() {
    let job = job_with_two_runs();
    let centres = [WorkPoint::mm(1.0, 2.0, 0.0), WorkPoint::mm(30.0, 40.0, 0.0)];
    let plunge = FeedMmMin::new(120.0).unwrap();
    let marked = with_marks(&job, centres, Length::from_mm(5.0), plunge);
    let kinds: Vec<MoveKind> = marked.moves.iter().map(|m| m.kind).collect();
    assert_eq!(
        kinds,
        [Rapid, Rapid, Mark, Rapid, Rapid, Mark, Rapid, Rapid, Cut]
    );
    assert_eq!(
        marked.marks,
        Some(JobMarks {
            first: 1,
            last: 6,
            centres
        })
    );
    let plunge_move = marked.moves[2];
    assert_eq!(plunge_move.to.z(), -SPOT_DEPTH_MM);
    assert_eq!(plunge_move.feed, Some(plunge));
    assert!(
        marked.moves[1..7]
            .iter()
            .all(|m| m.operation == 1 && m.pass == 0)
    );
    assert_eq!(marked.runs[0].first_move, 0);
    assert_eq!(
        marked.runs[1].first_move, 8,
        "the later run moves on by six"
    );
    assert_eq!(job.moves.len(), 3, "the input job is untouched");
    assert_eq!(job.marks, None);
}

#[test]
fn the_spots_go_after_the_first_rapid_at_safe_height_and_never_into_a_job_that_stays_low() {
    let at = |kind, z| Move {
        kind,
        to: WorkPoint::mm(0.0, 0.0, z),
        feed: None,
        operation: 1,
        pass: 1,
        arc: None,
    };
    let job = |moves: Vec<Move>| CncJob {
        moves,
        ..CncJob::default()
    };
    let centres = [WorkPoint::mm(1.0, 2.0, 0.0), WorkPoint::mm(30.0, 40.0, 0.0)];
    let plunge = FeedMmMin::new(120.0).unwrap();
    let safe = Length::from_mm(5.0);
    // The head starts low (a rapid to Z 1, a cut), then rises: the spots wait for the rise.
    let low_first = job(vec![
        at(MoveKind::Rapid, 1.0),
        at(MoveKind::Cut, -1.0),
        at(MoveKind::Rapid, 5.0),
        at(MoveKind::Rapid, 5.0),
    ]);
    let marked = with_marks(&low_first, centres, safe, plunge);
    assert_eq!(marked.marks.map(|m| (m.first, m.last)), Some((3, 8)));
    assert_eq!(marked.moves[2].kind, MoveKind::Rapid);
    assert_eq!(marked.moves[3].kind, MoveKind::Rapid);
    assert_eq!(marked.moves.len(), 10);
    // Never at safe height: nothing is added.
    let low = job(vec![at(MoveKind::Rapid, 1.0), at(MoveKind::Cut, -1.0)]);
    let unchanged = with_marks(&low, centres, safe, plunge);
    assert_eq!(unchanged.moves.len(), 2);
    assert_eq!(unchanged.marks, None);
    assert_eq!(
        with_marks(&CncJob::default(), centres, safe, plunge).marks,
        None
    );
}

#[test]
fn the_cutting_box_leaves_out_rapids_and_spots() {
    let job = job_with_two_runs();
    let marked = with_marks(
        &job,
        [
            WorkPoint::mm(-9.0, 2.0, 0.0),
            WorkPoint::mm(90.0, 40.0, 0.0),
        ],
        Length::from_mm(5.0),
        FeedMmMin::new(100.0).unwrap(),
    );
    let (lo, hi) = cutting_bounds(&marked).expect("one cut");
    assert_eq!((xy(lo), xy(hi)), ([20.0, 0.0], [20.0, 0.0]));
}

#[test]
fn a_stock_that_reaches_past_the_page_gives_no_marks_where_the_spot_would_leave_the_page() {
    // The page is 300 x 200 mm; the stock overhangs it, and the upper-right spot would lie at
    // x 100 + 3 + 2 = 105 here, but a work area that ends before it takes it away.
    let board = stock(500.0, 500.0);
    let mut narrow = site(Some(&board), &[]);
    narrow.page = (Length::from_mm(104.0), Length::from_mm(200.0));
    assert_eq!(narrow.marks(ReferenceMarks::On), Err(Some(NoMarks::NoRoom)));
    assert!(site(Some(&board), &[]).marks(ReferenceMarks::On).is_ok());
}

#[test]
fn the_cutting_box_holds_the_bulge_of_a_fitted_arc_and_a_closed_circle() {
    use crate::job_moves::ArcTo;
    let cut = |to: [f64; 2], arc: Option<ArcTo>| Move {
        kind: Cut,
        to: WorkPoint::mm(to[0], to[1], -1.0),
        feed: Some(FeedMmMin::new(500.0).unwrap()),
        operation: 1,
        pass: 1,
        arc,
    };
    let rapid = |to: [f64; 2]| Move {
        kind: Rapid,
        to: WorkPoint::mm(to[0], to[1], 5.0),
        feed: None,
        operation: 1,
        pass: 0,
        arc: None,
    };
    // A circle of radius 10 about (50, 50), cut as one closed counter-clockwise arc from (60, 50).
    let centre = WorkPoint::mm(50.0, 50.0, 0.0);
    let circle = CncJob {
        moves: vec![
            rapid([60.0, 50.0]),
            cut(
                [60.0, 50.0],
                Some(ArcTo {
                    centre,
                    clockwise: false,
                }),
            ),
        ],
        ..CncJob::default()
    };
    let (lo, hi) = cutting_bounds(&circle).expect("one cut");
    assert_eq!((xy(lo), xy(hi)), ([40.0, 40.0], [60.0, 60.0]));
    // A half circle from (60, 50) to (40, 50) bulges to Y 60, past both ends.
    let half = CncJob {
        moves: vec![
            rapid([60.0, 50.0]),
            cut(
                [40.0, 50.0],
                Some(ArcTo {
                    centre,
                    clockwise: false,
                }),
            ),
        ],
        ..CncJob::default()
    };
    let (lo, hi) = cutting_bounds(&half).expect("one cut");
    assert_eq!((xy(lo), xy(hi)), ([40.0, 50.0], [60.0, 60.0]));
}

#[test]
fn a_later_wider_tool_pushes_the_default_marks_out_by_its_radius() {
    let board = stock(300.0, 200.0);
    let mut wide = site(Some(&board), &[]);
    wide.widest_radius = Length::from_mm(6.0);
    let pair = wide.marks(ReferenceMarks::On).expect("room");
    assert_eq!(xy(pair[0]), [50.0 - 8.0, 30.0 - 8.0]);
    assert_eq!(xy(pair[1]), [100.0 + 8.0, 60.0 + 8.0]);
}
