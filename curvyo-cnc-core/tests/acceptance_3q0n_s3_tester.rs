#![allow(
    clippy::assert_is_empty,
    clippy::unwrap_used,
    clippy::too_many_lines,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 3 (program lines) for the CNC family: the G-code of every
//! dialect (S3-C1, C4, C6), the record (format 16 only with lines, S3-C7), the page copy and the
//! feature `cnc.program_lines`. Written from the specification and ADR hg07 before the
//! implementation's tests were read (playbook: tester).

use curvyo_cnc_core::{
    CncCopy, CncJob, CncProfile, GENERIC_GRBL_ROUTER, GcodeHeader, JobOperation, OutputFormat,
    RECORD_FORMAT_VERSION, RecordError, ToolChange, build_job, differs, read_copy, read_record,
    write_copy, write_gcode, write_record,
};
use curvyo_document_core::{Document, DocumentSize, Length, NewOutputPage, used_features};
use curvyo_library_core::{MachineShape, ProgramLines};
use serde_json::{Value, json};

use crate::slice7_goldens::{fixture, scenarios};

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn lines(header: &[&str], footer: &[&str]) -> ProgramLines {
    ProgramLines {
        header: header.iter().map(|s| (*s).to_owned()).collect(),
        footer: footer.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn write_with(
    ops: &[JobOperation],
    format: OutputFormat,
    program: &ProgramLines,
) -> (CncJob, String) {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Slice 7",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program,
    };
    let text = write_gcode(&job, &header, format, job.runs[0].tool.rpm);
    (job, text)
}

/// The line starts a move or a spindle or tool word of the file.
fn is_active(line: &str) -> bool {
    let code = line.trim_start();
    let word = |p: &str| {
        code.strip_prefix(p)
            .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_ascii_digit()))
    };
    ["G0", "G1", "G2", "G3", "M3", "M4", "M6", "G81", "G83"]
        .iter()
        .any(|p| word(p))
        || code.starts_with('T') && code[1..].starts_with(|c: char| c.is_ascii_digit())
}

fn golden_name(format: OutputFormat, scenario: &str) -> String {
    format!("cnc_{}_{scenario}.{}", format.key(), format.extension())
}

/// S3-C4: with no lines every dialect writes exactly today's golden, for every scenario (an empty
/// pair is the same as the default).
#[test]
fn s3_c4_no_lines_is_byte_identical_to_the_goldens_in_every_dialect() {
    let mut checked = 0;
    for format in OutputFormat::ALL {
        for (scenario, ops) in scenarios() {
            let (_, text) = write_with(&ops, format, &ProgramLines::default());
            // GRBL's own goldens are cut from other pages (`grbl_goldens`, `slice3_goldens`,
            // `slice6_goldens`, run in the gate with no lines); the seven others of slice 7 and
            // the generic one are the scenarios of this file.
            if format != OutputFormat::Grbl {
                let want = fixture(&golden_name(format, scenario));
                assert!(
                    text == want,
                    "{} differs from its golden with no program lines",
                    golden_name(format, scenario)
                );
            }
            let (_, same) = write_with(&ops, format, &lines(&[], &[]));
            assert!(same == text, "an empty pair is the default");
            checked += 1;
        }
    }
    assert_eq!(checked, OutputFormat::ALL.len() * 3);
}

/// S3-C1: header after the start-up lines and before the first tool or spindle word or move,
/// footer after the last move and the spindle off and before the end word; the typed lines are
/// the only change.
#[test]
fn s3_c1_placement_in_every_dialect_and_scenario() {
    let h = ["M101", "M102 P1", "(hdr note)"];
    let f = ["M201", "M202 P2", "(ftr note)"];
    let prog = lines(&h, &f);
    for format in OutputFormat::ALL {
        for (scenario, ops) in scenarios() {
            let tag = golden_name(format, scenario);
            let (_, base) = write_with(&ops, format, &ProgramLines::default());
            let (_, with) = write_with(&ops, format, &prog);
            let b: Vec<&str> = base.split('\n').collect();
            let w: Vec<&str> = with.split('\n').collect();
            assert_eq!(
                w.len(),
                b.len() + 6,
                "{tag}: only the six typed lines are added"
            );
            let at = w.iter().position(|l| *l == "M101").unwrap();
            assert_eq!(&w[at..at + 3], h, "{tag}: header contiguous, in order");
            let ft = w.iter().position(|l| *l == "M201").unwrap();
            assert_eq!(&w[ft..ft + 3], f, "{tag}: footer contiguous, in order");
            assert!(at < ft, "{tag}");
            // removing them gives the plain file back
            let mut stripped = w.clone();
            stripped.drain(ft..ft + 3);
            stripped.drain(at..at + 3);
            assert_eq!(stripped, b, "{tag}: nothing else changes");
            // header: after the dialect's own start-up lines, before the first active word
            let before = &b[..at];
            assert!(
                before.iter().any(|l| l.starts_with("G21")),
                "{tag}: the units line comes before the header: {before:?}"
            );
            assert!(
                !before.iter().any(|l| is_active(l)),
                "{tag}: no move, tool or spindle word before the header: {before:?}"
            );
            assert!(
                b[at..].iter().any(|l| is_active(l)),
                "{tag}: the first active word is after the header"
            );
            // footer: after the last move and the spindle off
            let ft_b = ft - 3; // index in the plain file
            let before = &b[..ft_b];
            assert!(
                before.iter().rposition(|l| l.starts_with("M5")).is_some(),
                "{tag}: spindle off before the footer"
            );
            let last_move = before.iter().rposition(|l| is_active(l)).unwrap();
            let last_off = before.iter().rposition(|l| l.starts_with("M5")).unwrap();
            assert!(
                last_off + 3 > last_move,
                "{tag}: nothing but the retract between M5 and the footer"
            );
            assert!(
                !b[ft_b..]
                    .iter()
                    .any(|l| is_active(l) || l.starts_with("M5")),
                "{tag}: only the end words after the footer: {:?}",
                &b[ft_b..]
            );
            assert!(b[ft_b..].len() <= 4, "{tag}: {:?}", &b[ft_b..]);
        }
    }
}

/// S3-C6: `{tool}` is the first run's T number and `{rpm}` the spindle speed that starts the
/// job, in both lists; other names stay as typed (no template language).
#[test]
fn s3_c6_tool_and_rpm_are_filled_everything_else_stays() {
    let prog = lines(
        &[
            "(T{tool} S{rpm})",
            "M101 P{tool} Q{rpm}",
            "{s_max}",
            "{TOOL}",
            "{ rpm }",
            "{x}",
            "{tool",
        ],
        &["M201 P{tool}{tool}", "(again {rpm})", "{unknown}"],
    );
    for format in OutputFormat::ALL {
        for (scenario, ops) in scenarios() {
            let tag = golden_name(format, scenario);
            let (job, with) = write_with(&ops, format, &prog);
            let first = job.runs[0].number;
            let rpm = job.runs[0].tool.rpm.get();
            let r: Vec<&str> = with.split('\n').collect();
            for want in [
                format!("(T{first} S{rpm})"),
                format!("M101 P{first} Q{rpm}"),
                "{s_max}".to_owned(),
                "{TOOL}".to_owned(),
                "{ rpm }".to_owned(),
                "{x}".to_owned(),
                "{tool".to_owned(),
                format!("M201 P{first}{first}"),
                format!("(again {rpm})"),
                "{unknown}".to_owned(),
            ] {
                assert!(r.contains(&want.as_str()), "{tag}: {want:?} missing");
            }
            assert!(!with.contains("{tool}") && !with.contains("{rpm}"), "{tag}");
        }
    }
}

/// The `{rpm}` of the header is the speed of the job's first spindle word.
#[test]
fn s3_c6_rpm_is_the_speed_the_job_starts_with() {
    for format in OutputFormat::ALL {
        for (scenario, ops) in scenarios() {
            let (job, with) = write_with(&ops, format, &lines(&["(R{rpm})"], &[]));
            let rpm = job.runs[0].tool.rpm.get();
            assert!(with.contains(&format!("(R{rpm})")));
            let first_spindle = with
                .lines()
                .find(|l| l.contains("M3") && l.contains(" S"))
                .unwrap_or_else(|| panic!("{format:?} {scenario}: no spindle word"));
            assert!(
                first_spindle.contains(&format!("S{rpm}")),
                "{format:?} {scenario}: {first_spindle} vs {rpm}"
            );
        }
    }
}

/// S3-C2: lines that are flagged are written as typed in every dialect, including a `$` setting
/// and the real-time characters (the connector, not the writer, refuses those at Send).
#[test]
fn s3_c2_odd_lines_are_written_as_typed_in_every_dialect() {
    let odd = [
        "G91",
        "G20",
        "G18",
        "G19",
        "G93",
        "$110=9999",
        "!",
        "~",
        "?",
        "G1 X1 ; caf\u{e9}",
        "  padded  ",
        "",
        "{unknown}",
    ];
    let prog = lines(&odd, &odd);
    for format in OutputFormat::ALL {
        let (_, t) = write_with(&scenarios()[0].1, format, &prog);
        let r: Vec<&str> = t.split('\n').collect();
        let at = r.iter().position(|l| *l == "G91").unwrap();
        assert_eq!(&r[at..at + odd.len()], odd, "{format:?}: header as typed");
        let n = r.len();
        let ft = r.iter().rposition(|l| *l == "G91").unwrap();
        assert!(ft > at + odd.len(), "{format:?}");
        assert_eq!(&r[ft..ft + odd.len()], odd, "{format:?}: footer as typed");
        assert!(ft + odd.len() <= n);
        assert!(!t.contains('\r'));
    }
}

/// S3-C1/C2: 50 lines of 255 characters are written whole, nothing cut by the writer.
#[test]
fn s3_c2_a_full_field_is_written_whole() {
    let long = "G".repeat(255);
    let header: Vec<String> = (0..50).map(|_| long.clone()).collect();
    let prog = ProgramLines {
        header,
        footer: Vec::new(),
    };
    let (_, t) = write_with(&scenarios()[0].1, OutputFormat::Grbl, &prog);
    assert_eq!(t.lines().filter(|l| *l == long).count(), 50);
}

fn profile(program: ProgramLines) -> CncProfile {
    let mut p = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut p.id);
    p.modified = 1_700_000_000_000;
    "My router".clone_into(&mut p.values.name);
    p.values.program = program;
    p
}

fn name() -> String {
    format!("{ID}.json")
}

fn text(p: &CncProfile) -> String {
    write_record(p, |_| json!([]))
}

fn read(t: &str) -> Result<CncProfile, RecordError> {
    read_record(&name(), t, |_| Some(Vec::new()))
}

fn version(t: &str) -> u64 {
    let v: Value = serde_json::from_str(t).unwrap();
    v["format_version"].as_u64().unwrap()
}

/// S3-C7: the record is format 16 only with lines, otherwise 15 (answers) or 14; it round trips.
#[test]
fn s3_c7_record_numbers_and_round_trip() {
    assert_eq!(RECORD_FORMAT_VERSION, 20);
    let mut shape = MachineShape::default();
    assert!(shape.set("kind", "unknown"));
    let t = text(&profile(ProgramLines::default()));
    assert_eq!(version(&t), 14);
    assert!(!t.contains("program_"));
    let mut p = profile(ProgramLines::default());
    p.shape = shape;
    let t = text(&p);
    assert_eq!(version(&t), 15);
    assert!(!t.contains("program_"));
    for (program, keys) in [
        (lines(&["G54"], &[]), ("program_header", "program_footer")),
        (lines(&[], &["M5"]), ("program_footer", "program_header")),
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
            let t = text(&p);
            assert_eq!(version(&t), 16, "{t}");
            assert!(t.contains(keys.0));
            if !keys.1.is_empty() {
                assert!(!t.contains(keys.1), "an empty list is left out");
            }
            let back = read(&t).unwrap();
            assert_eq!(back, p);
            assert_eq!(back.values.program, program);
            assert_eq!(text(&back), t);
        }
    }
    let t = text(&profile(lines(&["G54"], &["M9"])));
    assert_eq!(
        read(&t.replacen("\"format_version\": 16", "\"format_version\": 21", 1)),
        Err(RecordError::Newer)
    );
    for old in [14, 15] {
        let o = t.replacen(
            "\"format_version\": 16",
            &format!("\"format_version\": {old}"),
            1,
        );
        assert_eq!(read(&o), Err(RecordError::Damaged), "{old}");
    }
    let bad = t.replace("\"G54\"", "7");
    assert_eq!(read(&bad), Err(RecordError::Damaged));
    let big: Vec<String> = (0..70).map(|_| "y".repeat(300)).collect();
    let mut p = profile(ProgramLines::default());
    p.values.program.footer = big;
    let held = read(&text(&p)).unwrap();
    assert_eq!(held.values.program.footer.len(), 50);
    assert!(
        held.values
            .program
            .footer
            .iter()
            .all(|l| l.chars().count() == 255)
    );
    // a record in format 16 without either key is fine and is written as 14
    let none = text(&profile(ProgramLines::default())).replacen(
        "\"format_version\": 14",
        "\"format_version\": 16",
        1,
    );
    assert!(read(&none).unwrap().values.program.is_empty());
}

/// S3-C7: the page copy.
#[test]
fn s3_c7_page_copy_round_trip_differs_and_damage() {
    let none = CncCopy::of(&profile(ProgramLines::default()));
    let s = write_copy(&none);
    assert!(!s.contains_key("program_header") && !s.contains_key("program_footer"));
    let p = profile(lines(&["G54", ""], &["M9"]));
    let copy = CncCopy::of(&p);
    let s = write_copy(&copy);
    assert_eq!(s["program_header"], json!(["G54", ""]));
    assert_eq!(s["program_footer"], json!(["M9"]));
    let r = read_copy(Some(&s));
    assert_eq!(r.damaged, 0);
    assert_eq!(r.copy.values.program, p.values.program);
    let s = write_copy(&CncCopy::of(&profile(lines(&[], &["M9"]))));
    assert!(s.contains_key("program_footer") && !s.contains_key("program_header"));
    assert!(!differs(&copy, &p));
    assert!(differs(&copy, &profile(lines(&["G54"], &["M9"]))));
    let mut s = write_copy(&copy);
    s.insert("program_header".into(), json!("G54"));
    let r = read_copy(Some(&s));
    assert!(r.copy.values.program.header.is_empty());
    assert_eq!(r.damaged, 1);
    let mut s = write_copy(&copy);
    s.insert("program_footer".into(), json!(["M9", 5, null, "M30"]));
    let r = read_copy(Some(&s));
    assert_eq!(r.copy.values.program.footer, ["M9", "M30"]);
    assert_eq!(r.damaged, 2);
    let mut s = write_copy(&copy);
    s.insert("program_header".into(), json!(vec!["z".repeat(400); 70]));
    let r = read_copy(Some(&s));
    assert_eq!(r.copy.values.program.header.len(), 50);
    assert_eq!(r.copy.values.program.header[0].chars().count(), 255);
    // a stored copy without the keys is the empty program
    let r = read_copy(Some(&write_copy(&none)));
    assert!(r.copy.values.program.is_empty());
    assert_eq!(r.damaged, 0);
    assert!(read_copy(None).copy.values.program.is_empty());
}

fn doc_with(copy: &CncCopy) -> Document {
    let d = Document::new(1);
    d.add_output_page(NewOutputPage {
        process: "curvyo.cnc",
        label: "CNC",
        profile: Some(&write_copy(copy)),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap();
    d
}

/// S3-C7: `cnc.program_lines` is listed only while a copy holds lines.
#[test]
fn s3_c7_feature_is_listed_only_while_lines_are_held() {
    let none = used_features(&doc_with(&CncCopy::of(&profile(ProgramLines::default()))));
    assert!(!none.contains_key("cnc.program_lines"), "{none:?}");
    for program in [
        lines(&["G54"], &[]),
        lines(&[], &["M9"]),
        lines(&["G54"], &["M9"]),
        lines(&[""], &[]),
    ] {
        let f = used_features(&doc_with(&CncCopy::of(&profile(program.clone()))));
        let e = &f["cnc.program_lines"];
        assert_eq!(e.v, 1);
        assert_eq!(
            serde_json::to_value(e.level).unwrap(),
            json!("readonly"),
            "{program:?}"
        );
        assert!(!f.contains_key("laser.program_lines"));
    }
}
