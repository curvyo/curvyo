//! A profile reference point as Start with the controller's work offset
//! (`specs/0140-laser-positioning` criterion 12, `adrs.md` P3): the job's start is the machine
//! position minus the last reported work offset; with none reported the offset is taken as 0 and
//! the pick says so. The goldens are `start_stored_point_profile_wco.gcode`,
//! `start_stored_point_profile_wco_unknown.gcode` and `start_stored_point_profile_wco_unknown.notice.txt`;
//! `CURVYO_UPDATE_GOLDEN=1` rewrites them.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write;
use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_laser_core::OriginCorner;
use curvyo_laser_core::job::{
    JobInput, PagePoints, PlanCache, PointLink, PointList, PointUm, Start, StartPoint, build_job,
    profile_link, resolve_start_point, work_offset_notice,
};
use curvyo_laser_core::operations::OperationKind::Cut;
use curvyo_library_core::{MachineMm, ReferencePoint, ReferencePoints};
use job_fixtures::{Page, leaf, line, own, plain, rect};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/output/grbl")
}

/// A line and a rectangle on a bottom-left machine, as the stored point goldens use.
fn page() -> Page {
    let mut page = Page::new().corner(OriginCorner::BottomLeft);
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

/// The profile's list: "Fence" at machine (155, 105) mm.
fn profile() -> ReferencePoints {
    ReferencePoints::read(vec![ReferencePoint {
        name: "Fence".to_owned(),
        x: MachineMm(155.0),
        y: MachineMm(105.0),
        z: None,
    }])
    .unwrap()
}

/// The job file of Start = the profile point "Fence" under the work offset `wco`.
fn job_text(wco: PointUm) -> (String, StartPoint) {
    let list = profile();
    let link = profile_link(&list, 0).unwrap();
    let point = resolve_start_point(&link, &PagePoints::default(), &list, wco);
    let mut input: JobInput = page().input;
    input.start = Start::StoredPoint;
    input.start_point = point;
    let built = build_job(&input, &[], &mut PlanCache::default());
    let text = String::from_utf8(write(input.machine.values.output_format, &built.job)).unwrap();
    (text, point)
}

fn golden(name: &str, text: &str) {
    let path = dir().join(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let stored = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing golden {name}"));
    assert_eq!(text, stored, "{name} differs from its golden");
}

#[test]
fn c12_a_profile_point_with_a_known_work_offset_starts_at_machine_minus_offset() {
    let (text, point) = job_text(PointUm::new(5_000, 5_000));
    assert_eq!(point, StartPoint::At(PointUm::new(150_000, 100_000)));
    // The same job as a page point at the converted position: the offset only moves the start.
    let mut as_page = page();
    as_page.input.start = Start::StoredPoint;
    as_page.input.start_point = StartPoint::At(PointUm::new(150_000, 100_000));
    let built = build_job(&as_page.input, &[], &mut PlanCache::default());
    let expected = write(as_page.input.machine.values.output_format, &built.job);
    assert_eq!(text.as_bytes(), expected.as_slice());
    assert!(!text.contains("G10") && !text.contains("G92") && !text.contains("G54"));
    golden("start_stored_point_profile_wco.gcode", &text);
}

#[test]
fn c12_an_unknown_work_offset_is_taken_as_zero_and_the_pick_says_so() {
    let (text, point) = job_text(PointUm::default());
    assert_eq!(point, StartPoint::At(PointUm::new(155_000, 105_000)));
    golden("start_stored_point_profile_wco_unknown.gcode", &text);
    let link: PointLink = profile_link(&profile(), 0).unwrap();
    let notice = work_offset_notice(link.list, false).expect("a profile point without an offset");
    golden(
        "start_stored_point_profile_wco_unknown.notice.txt",
        &format!("{notice}\n"),
    );
    assert_eq!(
        work_offset_notice(link.list, true),
        None,
        "a known offset says nothing"
    );
    assert_eq!(
        work_offset_notice(PointList::Page, false),
        None,
        "a page point is used as it is"
    );
    let (known, _) = job_text(PointUm::new(5_000, 5_000));
    assert_ne!(known, text, "the offset changes the file");
}
