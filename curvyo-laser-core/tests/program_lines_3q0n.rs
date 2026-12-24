//! `specs/3q0n-machine-setup-and-jog` slice 3 in the laser core (criteria S3-C1, S3-C2, S3-C4,
//! S3-C6, S3-C7; ADR hg07): the header and footer lines of the machine profile in the GRBL job
//! file, the record (format 13) and the page copy. `CURVYO_UPDATE_GOLDEN=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write;
use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_laser_core::job::{PlanCache, build_job};
use curvyo_laser_core::operations::OperationKind::Cut;
use curvyo_laser_core::{
    ProfileCopy, RecordError, read_copy, read_record, record_file_name, write_copy, write_record,
};
use curvyo_library_core::ProgramLines;
use job_fixtures::{Page, leaf, line, plain, settings};
use serde_json::json;

const DIODE: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn path(dir: &str, name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "tests/fixtures", dir, name]
        .iter()
        .collect()
}

fn golden(dir: &str, name: &str, text: &str) {
    let path = path(dir, name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
}

fn lines(list: &[&str]) -> Vec<String> {
    list.iter().map(|l| (*l).to_owned()).collect()
}

fn page_with(program: ProgramLines) -> Page {
    let mut page = Page::new();
    page.operation(
        Cut,
        "Cut 1",
        settings(
            Cut,
            json!({"main": {"power_pct": 50.0, "speed_mm_min": 600, "passes": 1}}),
        ),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 20.0),
            Point::new(120.0, 20.0),
        )])],
    );
    page.values().program = program;
    page
}

fn text_of(page: &Page) -> String {
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    String::from_utf8(write(page.input.machine.values.output_format, &built.job)).unwrap()
}

/// S3-C1: header lines after the modal lines and before the first laser word and move, footer
/// lines after the last move, exactly as typed, one per row (a flagged line too, S3-C2).
#[test]
fn s3_c01_header_and_footer_lines_are_written_as_typed() {
    let program = ProgramLines {
        header: lines(&["G54", "M8 ; air on", "G91 (typed, flagged, still written)"]),
        footer: lines(&["M9", "G0 X0 Y0"]),
    };
    let text = text_of(&page_with(program));
    golden("output/program_lines", "laser_header_footer.gcode", &text);
    let all: Vec<&str> = text.lines().collect();
    let at = |word: &str| all.iter().position(|l| *l == word).unwrap();
    assert_eq!(
        &all[at("G17") + 1..at("G17") + 4],
        &["G54", "M8 ; air on", "G91 (typed, flagged, still written)"]
    );
    assert_eq!(all[at("G17") + 4], "M5");
    assert!(at("M4 S0") > at("G54"));
    assert!(all.iter().position(|l| l.starts_with("G1 ")).unwrap() > at("G54"));
    assert_eq!(&all[all.len() - 2..], &["M9", "G0 X0 Y0"]);
}

/// S3-C4: with no lines the file is today's file; taking the lines out of a file that has them
/// gives the file without.
#[test]
fn s3_c04_without_lines_the_file_is_unchanged() {
    let plain_text = text_of(&page_with(ProgramLines::default()));
    let program = ProgramLines {
        header: lines(&["G54"]),
        footer: lines(&["M9"]),
    };
    let with = text_of(&page_with(program));
    let stripped: Vec<&str> = with.lines().filter(|l| *l != "G54" && *l != "M9").collect();
    assert_eq!(stripped, plain_text.lines().collect::<Vec<_>>());
    assert!(plain_text.starts_with("; Curvyo job:"));
}

/// S3-C6: `{s_max}` is the machine's S maximum; any other text, `{feed}` included, stays.
#[test]
fn s3_c06_s_max_is_filled_and_nothing_else_is() {
    let program = ProgramLines {
        header: lines(&["; max S{s_max}", "M3 S{feed} {s_max}{s_max}"]),
        footer: lines(&["{S_MAX} {tool}"]),
    };
    let mut page = page_with(program);
    let max = page.values().max_power.get();
    let text = text_of(&page);
    assert!(text.contains(&format!("; max S{max}\n")), "{text}");
    assert!(text.contains(&format!("M3 S{{feed}} {max}{max}\n")));
    assert!(text.ends_with("{S_MAX} {tool}\n"));
}

/// S3-C7: record 13 holds the lines and writes back byte for byte; a record without lines keeps
/// its older format; the keys in an older record are damage; the page copy carries the lines
/// only when there are some, differs on a change and skips an entry that is no text.
#[test]
fn s3_c07_the_lines_ride_record_13_and_the_page_copy() {
    let name = record_file_name(DIODE);
    let base =
        std::fs::read_to_string(path("machine_profiles", "format11_spot_air_pump.json")).unwrap();
    let mut profile = read_record(&name, &base).unwrap();
    assert_eq!(
        write_record(&profile),
        base,
        "no lines: format 11 as before"
    );
    profile.values.program = ProgramLines {
        header: lines(&["G54", "M8"]),
        footer: lines(&["M9"]),
    };
    let text = write_record(&profile);
    golden("machine_profiles", "format13_program_lines.json", &text);
    assert!(text.contains("\"format_version\": 13"));
    assert_eq!(read_record(&name, &text).unwrap(), profile);
    let twelve = text.replacen("\"format_version\": 13", "\"format_version\": 12", 1);
    assert_eq!(read_record(&name, &twelve), Err(RecordError::Damaged));

    let copy = ProfileCopy::of(&profile);
    let mut map = write_copy(&copy);
    assert_eq!(map["program_header"], json!(["G54", "M8"]));
    assert_eq!(read_copy(Some(&map), None).copy, copy);
    let size = profile.work_area;
    assert!(!curvyo_laser_core::differs(&copy, size, &profile));
    profile.values.program.footer.clear();
    assert!(curvyo_laser_core::differs(&copy, size, &profile));
    let stored = write_copy(&ProfileCopy::of(&profile));
    assert!(!stored.contains_key("program_footer"));
    map.insert("program_footer".to_owned(), json!(["M9", 7]));
    let read = read_copy(Some(&map), None);
    assert_eq!(read.copy.values.program.footer, ["M9"]);
    assert_eq!(read.program_damaged, 1);
}
