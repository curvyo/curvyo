#![allow(
    clippy::assert_is_empty,
    clippy::unwrap_used,
    clippy::too_many_lines,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 3 (program lines) for the laser family: the GRBL job
//! file (S3-C1, C3, C4, C6), the record (format 13 only with lines, S3-C7), the page copy and the
//! feature `laser.program_lines` (S3-C7). Written from the specification and ADR hg07 before the
//! implementation's tests were read (playbook: tester).

use curvyo_document_core::{
    Document, DocumentSize, Length, NewOutputPage, NodeId, Point, Vec2, used_features,
};
use curvyo_laser_core::job::{
    BlockInput, BlockSource, JobInput, LeafGeometry, LeafInput, LeafOutline, MachineInput,
    PlanCache, Ring, Start, build_job, write,
};
use curvyo_laser_core::operations::{KindRead, OperationKind};
use curvyo_laser_core::settings::{OperationOptions, read_settings};
use curvyo_laser_core::{
    MachineProfile, OutputFormat, ProfileCopy, ProfileValues, RecordError, differs, read_copy,
    read_record, write_copy, write_record,
};
use curvyo_library_core::{Answer, MachineShape, ProgramLines};
use serde_json::{Value, json};

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn node(n: usize) -> NodeId {
    static IDS: std::sync::OnceLock<Vec<NodeId>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        let d = Document::new(1);
        (0..8)
            .map(|i| {
                let x = f64::from(i);
                d.create_rect(curvyo_document_core::RectBounds::from_corners(
                    Point::new(x, 0.0),
                    Point::new(x + 1.0, 1.0),
                ))
            })
            .collect()
    })[n]
}

fn corner(x: f64, y: f64) -> (Point, Vec2, Vec2) {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn leaf() -> LeafInput {
    LeafInput {
        node: node(1),
        stacking: 1,
        geometry: LeafGeometry::Outlines(vec![LeafOutline {
            anchors: vec![
                corner(20.0, 20.0),
                corner(60.0, 20.0),
                corner(60.0, 50.0),
                corner(20.0, 50.0),
            ],
            closed: true,
        }]),
        cut: curvyo_laser_core::tabs::LeafTabs::default(),
        path: curvyo_laser_core::tabs::LeafPath::default(),
        stroke: curvyo_laser_core::job::LeafStroke::default(),
        clip: None,
    }
}

fn block() -> BlockInput {
    let v = json!({"main": {"power_pct": 50.0, "speed_mm_min": 3000, "passes": 1}});
    let settings = read_settings(
        Some(&v),
        OperationKind::Cut,
        curvyo_laser_core::DefaultNumbers::BUILT_IN,
    );
    BlockInput {
        id: node(2),
        ring: Ring::Operation(2),
        name: "Cut 1".to_owned(),
        kind: KindRead::Known(OperationKind::Cut),
        source: BlockSource::Operation {
            settings,
            options: Ok(OperationOptions::default()),
            margin: Length::from_mm(0.0),
            grid: None,
        },
        leaves: vec![leaf()],
        cut_out: Vec::new(),
    }
}

fn values(program: ProgramLines, max_power: u64, laser_mode: bool) -> ProfileValues {
    let mut v = ProfileValues::default();
    "Tester laser".clone_into(&mut v.name);
    v.max_power = curvyo_laser_core::PowerValue::new(max_power).unwrap();
    v.max_feed = curvyo_laser_core::FeedRate::new(6000).unwrap();
    v.laser_mode = laser_mode;
    v.program = program;
    v
}

fn input(values: ProfileValues, start: Start) -> JobInput {
    JobInput {
        name: "Laser 1".to_owned(),
        machine: MachineInput {
            profile_id: "6c1d2e3f-0000-4000-8000-000000000001".to_owned(),
            values,
            bed: DocumentSize::from_mm(400.0, 300.0),
            damaged: false,
        },
        start,
        start_damaged: false,
        user_origin: None,
        anchor: None,
        start_point: curvyo_laser_core::job::StartPoint::None,
        fixture_material: None,
        reference_marks: curvyo_laser_core::job::ReferenceMarks::default(),
        blocks: vec![block()],
    }
}

fn lines(header: &[&str], footer: &[&str]) -> ProgramLines {
    ProgramLines {
        header: header.iter().map(|s| (*s).to_owned()).collect(),
        footer: footer.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn file_of(input: &JobInput, format: OutputFormat) -> String {
    let built = build_job(input, &[], &mut PlanCache::default());
    String::from_utf8(write(format, &built.job).unwrap()).unwrap()
}

fn text(program: ProgramLines, start: Start, format: OutputFormat) -> String {
    file_of(&input(values(program, 1000, true), start), format)
}

fn rows(t: &str) -> Vec<&str> {
    t.split('\n').collect()
}

const STARTS: [Start; 4] = [
    Start::MachineOrigin,
    Start::HeadPosition,
    Start::HomeThenOrigin,
    Start::UserOrigin,
];

/// S3-C4: empty program lines write the file the writer wrote before the slice. The golden files of
/// the existing suites (`laser_output_goldens`, `job_output_goldens`) guard the bytes; here the
/// structure is pinned: a header-less, footer-less file has the dialect's start-up lines directly
/// before `M5` and ends on its last move.
#[test]
fn s3_c4_no_lines_means_the_same_file_in_every_start_and_format() {
    for format in [OutputFormat::Grbl, OutputFormat::GrblHal] {
        for start in STARTS {
            let none = text(ProgramLines::default(), start, format);
            // an explicitly empty pair is the same as the default
            let empty = text(lines(&[], &[]), start, format);
            assert_eq!(none, empty);
            let r = rows(&none);
            let g17 = r.iter().position(|l| *l == "G17").unwrap();
            assert_eq!(r[g17 + 1], "M5", "{start:?}: nothing between G17 and M5");
            assert!(none.ends_with('\n'));
            assert!(!none.contains('\r'));
        }
    }
}

/// S3-C1: header after the start-up lines and before the first laser word, footer after the last
/// move and the laser off; removing the typed lines gives exactly the no-lines file.
#[test]
fn s3_c1_header_and_footer_placement_and_nothing_else_changes() {
    let h = ["G54", "(my header)", "M8"];
    let f = ["M9", "G53 G0 X0 Y0", "(done)"];
    for format in [OutputFormat::Grbl, OutputFormat::GrblHal] {
        for start in STARTS {
            let base = text(ProgramLines::default(), start, format);
            let with = text(lines(&h, &f), start, format);
            let r = rows(&with);
            let at = r.iter().position(|l| *l == "G54").unwrap();
            // the dialect's own start-up lines come first, then our header, then M5
            assert_eq!(r[at - 1], "G17", "{start:?}");
            assert_eq!(&r[at..at + 3], h);
            assert_eq!(r[at + 3], "M5", "header is before the first laser word");
            // the footer is the end of the file, in order, after the last move and the laser off
            let n = r.len();
            assert_eq!(r[n - 1], "", "file ends with a newline");
            assert_eq!(&r[n - 4..n - 1], f, "{start:?}");
            let last_move = r[..n - 4]
                .iter()
                .rposition(|l| l.starts_with("G0 ") || l.starts_with("G1 "))
                .unwrap();
            let last_off = r[..n - 4].iter().rposition(|l| *l == "M5").unwrap();
            assert!(last_off < last_move + 3, "laser off is before the footer");
            // dropping exactly the typed lines gives today's file
            let mut stripped = r.clone();
            stripped.drain(n - 4..n - 1);
            stripped.drain(at..at + 3);
            assert_eq!(stripped.join("\n"), base, "{start:?} {format:?}");
        }
    }
}

/// A footer written on its own and a header written on its own.
#[test]
fn s3_c1_header_only_and_footer_only() {
    let base = text(
        ProgramLines::default(),
        Start::MachineOrigin,
        OutputFormat::Grbl,
    );
    let h = text(
        lines(&["G54"], &[]),
        Start::MachineOrigin,
        OutputFormat::Grbl,
    );
    assert_eq!(h.replace("G54\n", ""), base);
    let f = text(
        lines(&[], &["M9"]),
        Start::MachineOrigin,
        OutputFormat::Grbl,
    );
    assert_eq!(f.strip_suffix("M9\n").unwrap(), base);
}

/// The M3 dialect of GRBL (no laser mode) has the same placement.
#[test]
fn s3_c1_the_constant_power_mode_has_the_same_placement() {
    let i = input(
        values(lines(&["G54"], &["M9"]), 1000, false),
        Start::MachineOrigin,
    );
    let t = file_of(&i, OutputFormat::Grbl);
    let r = rows(&t);
    let at = r.iter().position(|l| *l == "G54").unwrap();
    assert_eq!(r[at - 1], "G17");
    assert_eq!(r[at + 1], "M5");
    assert_eq!(r[r.len() - 2], "M9");
    assert!(t.contains("M3 S0") && !t.contains("M4"));
}

/// S3-C6: `{s_max}` is the profile's max power; any other text is written as typed.
#[test]
fn s3_c6_s_max_is_filled_and_unknown_names_are_kept_as_typed() {
    for max in [1_u64, 255, 1000, 24_000] {
        let p = lines(
            &[
                "M3 S{s_max}",
                "( {s_max} / {s_max} )",
                "{tool}",
                "{S_MAX}",
                "{ s_max }",
                "{rpm}",
                "{nope",
            ],
            &["S{s_max} {x}"],
        );
        let t = file_of(
            &input(values(p, max, true), Start::MachineOrigin),
            OutputFormat::Grbl,
        );
        for want in [
            format!("M3 S{max}"),
            format!("( {max} / {max} )"),
            "{tool}".to_owned(),
            "{S_MAX}".to_owned(),
            "{ s_max }".to_owned(),
            "{rpm}".to_owned(),
            "{nope".to_owned(),
            format!("S{max} {{x}}"),
        ] {
            assert!(
                rows(&t).contains(&want.as_str()),
                "max {max}: {want:?} missing\n{t}"
            );
        }
        assert!(!t.contains("{s_max}"));
    }
}

/// S3-C2: whatever is typed is written as typed (permit over refuse), even the odd lines.
#[test]
fn s3_c2_flagged_lines_are_still_written_as_typed() {
    let odd = [
        "G91",
        "G20",
        "G18",
        "G19",
        "G93",
        "$110=9999",
        "$X",
        "!",
        "~",
        "?",
        "G1 X1 ; caf\u{e9}",
        "  leading and trailing  ",
        "",
        &"G".repeat(255),
        "{unknown}",
    ];
    let t = text(lines(&odd, &odd), Start::MachineOrigin, OutputFormat::Grbl);
    let r = rows(&t);
    let at = r.iter().position(|l| *l == "G91").unwrap();
    assert_eq!(
        &r[at..at + odd.len()],
        odd,
        "header, every line as typed incl. the blank one"
    );
    let n = r.len();
    assert_eq!(&r[n - 1 - odd.len()..n - 1], odd, "footer as typed");
}

/// S3-C3: one writer. Export and Send are the same function of the job; Send with the job's own
/// air lines is byte-identical to Export.
#[test]
fn s3_c3_export_and_send_write_the_same_bytes() {
    for format in [OutputFormat::Grbl, OutputFormat::GrblHal] {
        let i = input(
            values(lines(&["G54"], &["M9"]), 1000, true),
            Start::MachineOrigin,
        );
        let built = build_job(&i, &[], &mut PlanCache::default());
        let export = write(format, &built.job);
        let send =
            curvyo_laser_core::job::write_with_air(format, &built.job, built.job.air.as_ref());
        assert_eq!(export, send);
        assert!(String::from_utf8(send.unwrap()).unwrap().contains("G54\n"));
    }
}

/// ADR hg07 decision 4: the frame carries no program lines.
#[test]
fn hg07_the_frame_has_no_program_lines() {
    let i = input(
        values(lines(&["G54 (HDR)"], &["M9 (FTR)"]), 1000, true),
        Start::MachineOrigin,
    );
    let built = build_job(&i, &[], &mut PlanCache::default());
    let frame = curvyo_laser_core::job::write_frame(
        OutputFormat::Grbl,
        &built.job,
        curvyo_laser_core::job::FrameShape::Rectangle,
    )
    .unwrap();
    let frame = String::from_utf8(frame).unwrap();
    assert!(!frame.contains("HDR") && !frame.contains("FTR"), "{frame}");
}

fn profile(program: ProgramLines) -> MachineProfile {
    let mut p = MachineProfile::generic_laser();
    ID.clone_into(&mut p.id);
    p.values.program = program;
    p
}

fn name() -> String {
    format!("{ID}.json")
}

/// S3-C7: the record is format 13 only with lines; otherwise the number it had before.
#[test]
fn s3_c7_record_numbers_and_round_trip() {
    let mut shape = MachineShape::default();
    assert!(shape.set("kind", "unknown"));
    let version = |t: &str| t.lines().nth(1).unwrap().trim().to_owned();
    // no lines, no answers: 11 (an older build keeps reading it)
    let t = write_record(&profile(ProgramLines::default()));
    assert_eq!(version(&t), "\"format_version\": 11,");
    assert!(!t.contains("program_"));
    // answers only: 12
    let mut p = profile(ProgramLines::default());
    p.shape = shape;
    let t = write_record(&p);
    assert_eq!(version(&t), "\"format_version\": 12,");
    assert!(!t.contains("program_"));
    // lines (header only, footer only, both, with and without answers): 13
    for (program, keys) in [
        (lines(&["G54"], &[]), ("program_header", "program_footer")),
        (lines(&[], &["M9"]), ("program_footer", "program_header")),
        (
            lines(&["G54", ""], &["M9", "(end)"]),
            ("program_header", ""),
        ),
    ] {
        for answers in [false, true] {
            let mut p = profile(program.clone());
            if answers {
                p.shape = shape;
            }
            let t = write_record(&p);
            assert_eq!(version(&t), "\"format_version\": 13,", "{t}");
            assert!(t.contains(keys.0));
            if !keys.1.is_empty() {
                assert!(!t.contains(keys.1), "an empty list is left out: {t}");
            }
            let back = read_record(&name(), &t).unwrap();
            assert_eq!(back, p);
            assert_eq!(back.values.program, program);
            assert_eq!(write_record(&back), t, "stable");
        }
    }
    // an older reader (format 12 or 11 as its newest) reads a 13 record as newer, not as damaged
    let t = write_record(&profile(lines(&["G54"], &[])));
    assert_eq!(
        read_record(
            &name(),
            &t.replacen("\"format_version\": 13", "\"format_version\": 19", 1)
        ),
        Err(RecordError::Newer)
    );
    // the keys in an older format are damage: an older build never wrote them
    for old in [11, 12] {
        let t = t.replacen(
            "\"format_version\": 13",
            &format!("\"format_version\": {old}"),
            1,
        );
        assert_eq!(read_record(&name(), &t), Err(RecordError::Damaged), "{old}");
    }
    // no key and format 13 is still fine and writes back as 11
    let none = write_record(&profile(ProgramLines::default())).replacen(
        "\"format_version\": 11",
        "\"format_version\": 13",
        1,
    );
    let back = read_record(&name(), &none).unwrap();
    assert!(back.values.program.is_empty());
    // a list that holds a non-text is damaged
    let bad = t.replace("\"G54\"", "5");
    assert_eq!(read_record(&name(), &bad), Err(RecordError::Damaged));
    // a record over the limits reads what fits
    let big: Vec<String> = (0..70).map(|_| "y".repeat(300)).collect();
    let mut p = profile(ProgramLines::default());
    p.values.program.header = big;
    let held = read_record(&name(), &write_record(&p)).unwrap();
    assert_eq!(held.values.program.header.len(), 50);
    assert!(
        held.values
            .program
            .header
            .iter()
            .all(|l| l.chars().count() == 255)
    );
}

/// Unrelated record keys: a record with lines keeps working with the answers' own type.
#[test]
fn s3_c7_answers_survive_with_lines() {
    let mut p = profile(lines(&["G54"], &["M9"]));
    p.shape.kind = Some(Answer::Unknown);
    let back = read_record(&name(), &write_record(&p)).unwrap();
    assert_eq!(back.shape, p.shape);
}

fn stored(copy: &ProfileCopy) -> serde_json::Map<String, Value> {
    write_copy(copy)
}

/// S3-C7: the page copy carries the lines, only while there are some; it round trips; the
/// "Differs from profile" test sees a change of the lines.
#[test]
fn s3_c7_page_copy_round_trip_and_differs() {
    let none = ProfileCopy::of(&profile(ProgramLines::default()));
    let s = stored(&none);
    assert!(!s.contains_key("program_header") && !s.contains_key("program_footer"));
    let p = profile(lines(&["G54", ""], &["M9"]));
    let copy = ProfileCopy::of(&p);
    let s = stored(&copy);
    assert_eq!(s["program_header"], json!(["G54", ""]));
    assert_eq!(s["program_footer"], json!(["M9"]));
    let read = read_copy(Some(&s), None);
    assert_eq!(read.damaged_values(), 0);
    assert_eq!(read.copy.values.program, p.values.program);
    // header only
    let s = stored(&ProfileCopy::of(&profile(lines(&["G54"], &[]))));
    assert!(s.contains_key("program_header") && !s.contains_key("program_footer"));
    // a page whose lines differ from the record's is "Differs from profile"
    let page = p.work_area;
    assert!(!differs(&copy, page, &p));
    let edited = profile(lines(&["G54", ""], &["M9", "M30"]));
    assert!(differs(&copy, page, &edited));
    // damaged values: not a list, entries that are no text
    let mut s = stored(&copy);
    s.insert("program_header".into(), json!("G54"));
    let r = read_copy(Some(&s), None);
    assert!(r.copy.values.program.header.is_empty());
    assert_eq!(r.damaged_values(), 1);
    let mut s = stored(&copy);
    s.insert("program_footer".into(), json!(["M9", 5, null, "M30"]));
    let r = read_copy(Some(&s), None);
    assert_eq!(r.copy.values.program.footer, ["M9", "M30"]);
    assert_eq!(r.damaged_values(), 2);
    // a stored list over the limits reads what fits
    let mut s = stored(&copy);
    s.insert("program_header".into(), json!(vec!["z".repeat(400); 70]));
    let r = read_copy(Some(&s), None);
    assert_eq!(r.copy.values.program.header.len(), 50);
    assert_eq!(r.copy.values.program.header[0].chars().count(), 255);
    // the job of a page is written from its copy, not from the record
    let i = input(r.copy.values.clone(), Start::MachineOrigin);
    assert!(file_of(&i, OutputFormat::Grbl).contains(&"z".repeat(255)));
}

fn doc_with(copy: &ProfileCopy) -> Document {
    let d = Document::new(1);
    d.add_output_page(NewOutputPage {
        process: "curvyo.laser",
        label: "Laser",
        profile: Some(&stored(copy)),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap();
    d
}

/// S3-C7: `laser.program_lines` is listed only while a copy holds lines, as readonly v1; the
/// `cnc.program_lines` feature stays out of a laser document.
#[test]
fn s3_c7_feature_is_listed_only_while_lines_are_held() {
    let none = used_features(&doc_with(&ProfileCopy::of(&profile(
        ProgramLines::default(),
    ))));
    assert!(!none.contains_key("laser.program_lines"), "{none:?}");
    for program in [
        lines(&["G54"], &[]),
        lines(&[], &["M9"]),
        lines(&["G54"], &["M9"]),
        lines(&[""], &[]),
    ] {
        let f = used_features(&doc_with(&ProfileCopy::of(&profile(program.clone()))));
        let e = &f["laser.program_lines"];
        assert_eq!(e.v, 1);
        assert_eq!(
            serde_json::to_value(e.level).unwrap(),
            json!("readonly"),
            "{program:?}"
        );
        assert!(!f.contains_key("cnc.program_lines"));
    }
    // a built-in generic laser page (the default copy) lists nothing of it
    let d = Document::new(1);
    d.add_output_page(NewOutputPage {
        process: "curvyo.laser",
        label: "Laser",
        profile: None,
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap();
    assert!(!used_features(&d).contains_key("laser.program_lines"));
}
