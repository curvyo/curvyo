//! `specs/3q0n-machine-setup-and-jog` slice 3 in the CNC core (criteria S3-C1, S3-C4, S3-C6,
//! S3-C7; ADR hg07): the header and footer lines of the machine profile in every dialect's job
//! file, the record (format 16) and the page copy. `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    CncCopy, GENERIC_GRBL_ROUTER, GcodeHeader, OutputFormat, RecordError, ToolChange, build_job,
    differs, read_copy, read_record, write_copy, write_record,
};
use curvyo_document_core::Length;
use curvyo_library_core::ProgramLines;
use round_trip::write_gcode;

use crate::slice7_goldens::{golden, tool_change, two_parts};

/// The record golden (no G-code line rule applies to JSON).
fn json_golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
}

fn lines(list: &[&str]) -> Vec<String> {
    list.iter().map(|l| (*l).to_owned()).collect()
}

fn text(
    ops: &[curvyo_cnc_core::JobOperation],
    format: OutputFormat,
    program: &ProgramLines,
) -> String {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Slice 3",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program,
    };
    write_gcode(&job, &header, format, job.runs[0].tool.rpm)
}

fn typed() -> ProgramLines {
    ProgramLines {
        header: lines(&["G54", "G91 (typed, flagged, still written)"]),
        footer: lines(&["M9", "G0 X0 Y0"]),
    }
}

/// S3-C1 and S3-C4: in every dialect the header lines follow the dialect's start-up lines and
/// come before the first tool load or spindle word, the footer lines follow the spindle off and
/// the return to the safe height and come before the program end; taking them out gives today's
/// file, which is also what no lines write. One golden per dialect.
#[test]
fn s3_c01_every_dialect_writes_the_lines_as_typed_and_s3_c04_none_changes_nothing() {
    for format in OutputFormat::ALL {
        let ops = two_parts();
        let plain = text(&ops, format, &ProgramLines::default());
        let with = text(&ops, format, &typed());
        golden(
            &format!("cnc_{}_program_lines.{}", format.key(), format.extension()),
            &with,
        );
        let all: Vec<&str> = with.lines().collect();
        let at = |word: &str| all.iter().position(|l| *l == word).unwrap();
        assert_eq!(all[at("G54") + 1], "G91 (typed, flagged, still written)");
        let first_spindle = all.iter().position(|l| l.starts_with("M3 S")).unwrap();
        assert!(first_spindle > at("G54") + 1, "{format:?}");
        let off = all.iter().rposition(|l| *l == "M5").unwrap();
        assert!(all[off + 1].starts_with("G0 Z"), "{format:?}");
        assert_eq!(&all[off + 2..off + 4], &["M9", "G0 X0 Y0"], "{format:?}");
        let stripped: Vec<&str> = with
            .lines()
            .filter(|l| !typed().header.iter().chain(&typed().footer).any(|t| t == l))
            .collect();
        assert_eq!(stripped, plain.lines().collect::<Vec<_>>(), "{format:?}");
    }
}

/// S3-C6: `{tool}` and `{rpm}` are the first run's; any other text stays as typed.
#[test]
fn s3_c06_tool_and_rpm_are_filled_and_nothing_else_is() {
    let ops = tool_change();
    let program = ProgramLines {
        header: lines(&["(T{tool} at {rpm} rpm)", "M7 {feed} {Tool}"]),
        footer: lines(&["({tool}{rpm})"]),
    };
    let out = text(&ops, OutputFormat::Grbl, &program);
    let rpm = build_job(&ops, Length::from_mm(150.0), Length::from_mm(5.0)).runs[0]
        .tool
        .rpm
        .get();
    assert!(out.contains(&format!("(T1 at {rpm} rpm)\n")), "{out}");
    assert!(out.contains("M7 {feed} {Tool}\n"));
    assert!(out.contains(&format!("(1{rpm})\n")));
}

/// S3-C7: record 16 holds the lines and writes back byte for byte; a record without lines keeps
/// its older format; the keys in an older record are damage; the page copy carries the lines
/// only when there are some, differs on a change and skips an entry that is no text.
#[test]
fn s3_c07_the_lines_ride_record_16_and_the_page_copy() {
    let id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";
    let mut p = GENERIC_GRBL_ROUTER.profile();
    id.clone_into(&mut p.id);
    p.modified = 1_700_000_000_000;
    let name = format!("{id}.json");
    let write = |p: &curvyo_cnc_core::CncProfile| write_record(p, |_| serde_json::json!([]));
    let read = |t: &str| read_record(&name, t, |_| Some(Vec::new()));
    assert!(write(&p).contains("\"format_version\": 14"));
    p.values.program = typed();
    let t = write(&p);
    json_golden("cnc_record_program_lines.json", &t);
    assert!(t.contains("\"format_version\": 16"));
    assert_eq!(read(&t).unwrap(), p);
    let old = t.replace("\"format_version\": 16", "\"format_version\": 15");
    assert_eq!(read(&old), Err(RecordError::Damaged));

    let copy = CncCopy::of(&p);
    let mut map = write_copy(&copy);
    assert_eq!(map["program_header"][0], "G54");
    assert_eq!(read_copy(Some(&map)).copy, copy);
    assert!(!differs(&copy, &p));
    p.values.program.footer.clear();
    assert!(differs(&copy, &p));
    assert!(!write_copy(&CncCopy::of(&p)).contains_key("program_footer"));
    map.insert("program_footer".to_owned(), serde_json::json!(["M9", 7]));
    let read = read_copy(Some(&map));
    assert_eq!(read.copy.values.program.footer, ["M9"]);
    assert_eq!(read.damaged, 1);
}
