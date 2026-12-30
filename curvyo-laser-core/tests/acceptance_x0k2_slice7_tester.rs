//! Independent acceptance tests for `specs/x0k2-continue-job` slice 7 on the laser writer
//! (criteria 35, 36, 38; `adrs.md` X14; `ux-notes.md` 18.3), written from `specification.md`
//! before reading the slice's implementation. Black box: a laser job is built with the reference
//! marks on or off, written as GRBL text, and the text is compared with the same job without marks.
//! Positions are read back from the text's own words (X and Y of the burn moves).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names
)]

use curvyo_document_core::{DocumentSize, Length, NodeId, Point, Vec2};
use curvyo_laser_core::DefaultNumbers;
use curvyo_laser_core::OriginCorner;
use curvyo_laser_core::OutputFormat;
use curvyo_laser_core::ProfileValues;
use curvyo_laser_core::job::{
    BlockInput, BlockSource, JobInput, LeafGeometry, LeafInput, LeafOutline, MachineInput,
    PlanCache, ReferenceMarks, Ring, Start, build_job, write,
};
use curvyo_laser_core::operations::{KindRead, OperationKind};
use curvyo_laser_core::settings::{OperationOptions, read_settings};
use serde_json::json;

fn node(n: u64) -> NodeId {
    static IDS: std::sync::OnceLock<Vec<NodeId>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        let d = curvyo_document_core::Document::new(1);
        (0..50_u32)
            .map(|i| {
                let x = f64::from(i);
                d.create_rect(curvyo_document_core::RectBounds::from_corners(
                    Point::new(x, 0.0),
                    Point::new(x + 1.0, 1.0),
                ))
            })
            .collect()
    })[usize::try_from(n).unwrap()]
}

fn corner(x: f64, y: f64) -> (Point, Vec2, Vec2) {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> LeafOutline {
    LeafOutline {
        anchors: vec![
            corner(x, y),
            corner(x + w, y),
            corner(x + w, y + h),
            corner(x, y + h),
        ],
        closed: true,
    }
}

fn leaf(n: u64, outlines: Vec<LeafOutline>) -> LeafInput {
    LeafInput {
        node: node(n),
        stacking: u32::try_from(n).unwrap(),
        geometry: LeafGeometry::Outlines(outlines),
        cut: curvyo_laser_core::tabs::LeafTabs::default(),
        path: curvyo_laser_core::tabs::LeafPath::default(),
        stroke: curvyo_laser_core::job::LeafStroke::default(),
        clip: None,
    }
}

/// A cut operation with one main pass at `power` percent and `speed` mm/min.
fn cut(power: f64, speed: u64) -> BlockSource {
    let v = json!({"main": {"power_pct": power, "speed_mm_min": speed, "passes": 1}});
    let settings = read_settings(Some(&v), OperationKind::Cut, DefaultNumbers::BUILT_IN);
    BlockSource::Operation {
        settings,
        options: Ok(OperationOptions::default()),
        margin: Length::from_mm(0.0),
        grid: None,
    }
}

fn block(id: u64, name: &str, source: BlockSource, leaves: Vec<LeafInput>) -> BlockInput {
    BlockInput {
        id: node(id),
        ring: Ring::Operation(u32::try_from(id).unwrap()),
        name: name.to_owned(),
        kind: KindRead::Known(OperationKind::Cut),
        source,
        leaves,
        cut_out: Vec::new(),
    }
}

#[allow(clippy::field_reassign_with_default)]
fn machine() -> MachineInput {
    let mut values = ProfileValues::default();
    values.name = String::from("Tester laser");
    values.origin = OriginCorner::BottomLeft;
    values.max_feed = curvyo_laser_core::FeedRate::new(6000).unwrap();
    values.max_power = curvyo_laser_core::PowerValue::new(1000).unwrap();
    values.laser_mode = true;
    MachineInput {
        profile_id: "6c1d2e3f-0000-4000-8000-000000000007".to_owned(),
        values,
        bed: DocumentSize::from_mm(400.0, 300.0),
        damaged: false,
    }
}

/// Two operations: a slow strong one (80 %, 500 mm/min: most energy per length) and a fast weak
/// one (20 %, 3000 mm/min: least energy per length), a 50 x 40 mm and a 30 x 20 mm rectangle.
fn two_operations(marks: ReferenceMarks, start: Start) -> JobInput {
    JobInput {
        name: "Laser 7".to_owned(),
        machine: machine(),
        start,
        start_damaged: false,
        user_origin: None,
        anchor: None,
        start_point: curvyo_laser_core::job::StartPoint::None,
        fixture_material: None,
        reference_marks: marks,
        blocks: vec![
            block(
                1,
                "Slow",
                cut(80.0, 500),
                vec![leaf(1, vec![rect(100.0, 100.0, 50.0, 40.0)])],
            ),
            block(
                2,
                "Fast",
                cut(20.0, 3000),
                vec![leaf(2, vec![rect(200.0, 120.0, 30.0, 20.0)])],
            ),
        ],
    }
}

fn grbl(input: &JobInput) -> String {
    let built = build_job(input, &[], &mut PlanCache::default());
    String::from_utf8(write(OutputFormat::Grbl, &built.job).unwrap()).unwrap()
}

/// The text with the two operations' burn moves only (no marks) and the marks text separately:
/// `(preamble, marks, operations)` where `preamble + marks + operations == text`.
fn split(on: &str, off: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let on: Vec<String> = on.lines().map(str::to_owned).collect();
    let off: Vec<String> = off.lines().map(str::to_owned).collect();
    // The longest common suffix is the operations (and the job's end) of both texts.
    let mut suffix = 0;
    while suffix < on.len().min(off.len())
        && on[on.len() - 1 - suffix] == off[off.len() - 1 - suffix]
    {
        suffix += 1;
    }
    // The preamble is the longest common prefix that the marks do not change.
    let mut prefix = 0;
    while prefix < off.len() - suffix && on[prefix] == off[prefix] {
        prefix += 1;
    }
    let marks = on[prefix..on.len() - suffix].to_vec();
    (
        on[..prefix].to_vec(),
        marks,
        on[on.len() - suffix..].to_vec(),
    )
}

/// The X and Y values of one line's words (`G1 X1.5 Y-2 F500` gives (Some(1.5), Some(-2.0))).
fn xy(line: &str) -> (Option<f64>, Option<f64>) {
    let mut x = None;
    let mut y = None;
    for word in line.split_whitespace() {
        if let Some(v) = word.strip_prefix('X') {
            x = v.parse().ok();
        } else if let Some(v) = word.strip_prefix('Y') {
            y = v.parse().ok();
        }
    }
    (x, y)
}

/// The first word of a line (its command), so that `G17` is not `G1`.
fn command(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

/// The X and Y extremes of the burn moves (G1) in `lines`, and with `travel` also of the rapid
/// moves (G0): a cross's arm starts at a rapid, so its reach is in those words.
fn burn_bounds_with(lines: &[String], travel: bool) -> (f64, f64, f64, f64) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for line in lines.iter().filter(|l| {
        let c = command(l);
        c == "G1" || (travel && c == "G0")
    }) {
        let (x, y) = xy(line);
        if let Some(x) = x {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
        }
        if let Some(y) = y {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    (min_x, min_y, max_x, max_y)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.01
}

/// Criterion 35: a page with marks on writes the job with them; the same job with marks off is
/// the job as before. The marks are two crosses, four burn moves, between the preamble and the
/// operations.
#[test]
fn c35_marks_on_add_two_crosses_between_the_preamble_and_the_operations() {
    let on = grbl(&two_operations(ReferenceMarks::On, Start::MachineOrigin));
    let off = grbl(&two_operations(ReferenceMarks::Off, Start::MachineOrigin));
    assert_ne!(on, off, "marks on must change the text");
    let (preamble, marks, operations) = split(&on, &off);
    assert!(!preamble.is_empty(), "a preamble is written");
    assert!(
        marks.len() >= 4,
        "the marks are written: {marks:?}\nfull:\n{on}"
    );
    let burns = marks.iter().filter(|l| command(l) == "G1").count();
    assert_eq!(burns, 4, "two crosses of two 6 mm lines each: {marks:?}");
    // The operations part is exactly the job without marks: nothing of it changed.
    let off_lines: Vec<&str> = off.lines().collect();
    let operations_of_off = &off_lines[off_lines.len() - operations.len()..];
    assert_eq!(
        operations.iter().map(String::as_str).collect::<Vec<_>>(),
        operations_of_off,
        "the job after the marks is the job as before"
    );
}

/// Criterion 36: the marks run at the speed and power of the operation with the least energy
/// (the fast weak one: 3000 mm/min, 20 %), never of the strong one (500 mm/min, 80 %).
#[test]
fn c36_marks_burn_with_the_least_energy_operation() {
    let on = grbl(&two_operations(ReferenceMarks::On, Start::MachineOrigin));
    let off = grbl(&two_operations(ReferenceMarks::Off, Start::MachineOrigin));
    let (_, marks, _) = split(&on, &off);
    let text = marks.join("\n");
    assert!(text.contains("F3000"), "marks at the fast speed:\n{text}");
    assert!(
        !text.contains("F500"),
        "no mark at the strong speed:\n{text}"
    );
    assert!(text.contains("S200"), "marks at 20 % power:\n{text}");
    assert!(!text.contains("S800"), "no mark at 80 % power:\n{text}");
}

/// Criterion 36: without a moved position the crosses lie 5 mm beyond the lower-left and the
/// upper-right corner of what the job burns, each cross 6 mm across (3 mm to each side).
#[test]
fn c36_default_crosses_lie_five_mm_beyond_the_opposite_corners() {
    let on = grbl(&two_operations(ReferenceMarks::On, Start::MachineOrigin));
    let off = grbl(&two_operations(ReferenceMarks::Off, Start::MachineOrigin));
    let (_, marks, _) = split(&on, &off);
    let (ox0, oy0, ox1, oy1) =
        burn_bounds_with(&off.lines().map(str::to_owned).collect::<Vec<_>>(), false);
    let (mx0, my0, mx1, my1) = burn_bounds_with(&marks, true);
    // The crosses reach 3 mm either side of their centres, the centres sit 5 mm beyond the corners.
    assert!(near(mx0, ox0 - 5.0 - 3.0), "left reach {mx0} vs job {ox0}");
    assert!(
        near(my0, oy0 - 5.0 - 3.0),
        "bottom reach {my0} vs job {oy0}"
    );
    assert!(near(mx1, ox1 + 5.0 + 3.0), "right reach {mx1} vs job {ox1}");
    assert!(near(my1, oy1 + 5.0 + 3.0), "top reach {my1} vs job {oy1}");
}

/// Criterion 36: the marks stay inside the bed (400 x 300 mm), and a job with nothing to burn
/// has no marks at all (`ux-notes.md` 18.3: marks come from the job's bounds).
#[test]
fn c36_marks_stay_inside_the_bed_and_an_empty_job_gets_none() {
    let on = grbl(&two_operations(ReferenceMarks::On, Start::MachineOrigin));
    let off = grbl(&two_operations(ReferenceMarks::Off, Start::MachineOrigin));
    let (_, marks, _) = split(&on, &off);
    let (x0, y0, x1, y1) = burn_bounds_with(&marks, true);
    assert!(
        x0 >= 0.0 && y0 >= 0.0,
        "inside the bed's lower-left: {x0} {y0}"
    );
    assert!(
        x1 <= 400.0 && y1 <= 300.0,
        "inside the bed's upper-right: {x1} {y1}"
    );

    let empty = JobInput {
        blocks: Vec::new(),
        ..two_operations(ReferenceMarks::On, Start::MachineOrigin)
    };
    let text = grbl(&empty);
    assert!(
        !text.lines().any(|l| command(l) == "G1"),
        "nothing burns, so no marks: {text}"
    );
}

/// Criterion 38 (and `ux-notes.md` 18.2): a page whose Start is Head position makes no marks,
/// so its text is the text of the same page with marks off.
#[test]
fn c38_head_position_start_makes_no_marks() {
    let on = grbl(&two_operations(ReferenceMarks::On, Start::HeadPosition));
    let off = grbl(&two_operations(ReferenceMarks::Off, Start::HeadPosition));
    assert_eq!(on, off, "no marks with Start = Head position");
}

/// Criterion 36: the marks are output of the job, so the job built with marks is longer and
/// still writes the same operation lines (a determinism check across two builds).
#[test]
fn c36_the_job_with_marks_is_deterministic() {
    let a = grbl(&two_operations(ReferenceMarks::On, Start::MachineOrigin));
    let b = grbl(&two_operations(ReferenceMarks::On, Start::MachineOrigin));
    assert_eq!(a, b);
}
