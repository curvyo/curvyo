//! Independent acceptance tests of `specs/0174` criteria 1 to 5: `curvyoctl analyse <file>`.
//! Black box: the file is written to a temporary folder, the command runs through `run_code`,
//! and every expected number is computed by hand from the G-code below.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_ctl::{Context, run_code};

fn analyse(path: &std::path::Path) -> (u8, String, String) {
    let state = tempfile::tempdir().unwrap();
    let mut ctx = Context::without_store(state.path().to_owned(), "tester");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let words = vec!["analyse".to_owned(), path.to_str().unwrap().to_owned()];
    let code = run_code(&words, &mut ctx, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn write(dir: &tempfile::TempDir, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// (M4 S0 in front: laser mode on, S > 0 burns.)
/// Six G0/G1 moves, three burning (S500), three not burning (S0 or G0):
///   G0 X0 Y0                       travel 0.0 mm
///   G1 X0.3 Y0 F20000 S500         burn   0.3 mm   (bin 0.1 to 0.5)
///   G1 X2.3 Y0 F20000 S0           travel 2.0 mm
///   G0 X4.3 Y0                     travel 2.0 mm
///   G1 X6.3 Y0 F22000 S500         burn   2.0 mm   (bin 1 to 5)
///   G1 X6.3 Y2.3 F20000 S500       burn   2.3 mm   (bin 1 to 5)
/// Burn 4.6 mm, travel 4.0 mm, total 8.6 mm: burn 53.5 %, travel 46.5 %.
/// Histogram of burning moves: 33.3 % in 0.1 to 0.5, 66.7 % in 1 to 5, the rest 0.0 %.
const MIXED: &str = "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X0.3 Y0 F20000 S500\nG1 X2.3 Y0 F20000 S0\n\
G0 X4.3 Y0\nG1 X6.3 Y0 F22000 S500\nG1 X6.3 Y2.3 F20000 S500\n";

/// Four scan lines, each one burning move between two G0 hops, at Y 0, 0.1, 0.2 and 0.3.
/// The third line goes from Y 0.2 to Y 0.22: Y delta 0.02 mm, the only line above 0.005 mm.
/// The other lines agree on the 0.1 mm pitch.
const SCAN: &str = "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X5 Y0 S500 F20000\nG0 X5 Y0.1\n\
G1 X0 Y0.1 S500 F20000\nG0 X0 Y0.2\nG1 X5 Y0.22 S500 F20000\nG0 X5 Y0.3\n\
G1 X0 Y0.3 S500 F20000\n";

/// Criteria 1, 2 and 4: counts, lengths, the burn/travel split, the histogram and the feeds.
#[test]
fn counts_lengths_split_histogram_and_feeds_of_a_mixed_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "mixed.gcode", MIXED);
    let (code, out, err) = analyse(&path);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let has = |needle: &str| lines.iter().any(|l| l.contains(needle));
    // Criterion 1: six moves, three burning, three not burning; 4.6 and 4.0 mm; 53.5 and 46.5 %.
    assert!(
        has("6") && has("moves"),
        "moves line with 6 missing:\n{out}"
    );
    assert!(has("4.6"), "burn length 4.6 mm missing:\n{out}");
    assert!(has("4.0"), "travel length 4.0 mm missing:\n{out}");
    assert!(has("53.5"), "burn share 53.5 % missing:\n{out}");
    assert!(has("46.5"), "travel share 46.5 % missing:\n{out}");
    // Criterion 2: the shares of burning moves per bin.
    assert!(has("33.3"), "bin 0.1 to 0.5 share 33.3 % missing:\n{out}");
    assert!(has("66.7"), "bin 1 to 5 share 66.7 % missing:\n{out}");
    // Criterion 4: the feed words with the extremes 20000 and 22000.
    assert!(has("22000"), "feed 22000 missing:\n{out}");
    assert!(has("20000"), "feed 20000 missing:\n{out}");
}

/// Criterion 3: per scan line the Y at start and end and the largest Y delta; one line above
/// 0.005 mm and the pitch 0.1 mm.
#[test]
fn scan_lines_report_their_y_delta_and_the_common_pitch() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "scan.gcode", SCAN);
    let (code, out, err) = analyse(&path);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.contains("0.22"),
        "end Y 0.22 of the drifting line missing:\n{out}"
    );
    assert!(out.contains("0.02"), "Y delta 0.02 missing:\n{out}");
    assert!(out.contains("0.1"), "pitch 0.1 missing:\n{out}");
    // The number of lines above 0.005 mm is 1; that count is printed on a line of its own.
    let counted = out
        .lines()
        .any(|l| l.contains("0.005") && l.split(|c: char| !c.is_ascii_digit()).any(|w| w == "1"));
    assert!(counted, "count of 1 line above 0.005 mm missing:\n{out}");
}

/// Criterion 5: a documented command that reads a file, prints text, and changes nothing: the
/// file and its folder keep their content.
#[test]
fn analyse_prints_text_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "job.gcode", MIXED);
    let before: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let (code, out, err) = analyse(&path);
    assert_eq!(code, 0);
    assert_eq!(err, "");
    assert!(!out.trim().is_empty(), "the report is printed");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), MIXED);
    let mut after: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    after.sort();
    let mut before = before;
    before.sort();
    assert_eq!(before, after, "no file is created next to the input");
}

/// Criterion 5: the command is documented (its name appears in the docs or the spec).
#[test]
fn the_command_is_documented() {
    let root = env!("CARGO_MANIFEST_DIR");
    let spec = std::fs::read_to_string(format!(
        "{root}/../specs/0174-laser-job-quality/specification.md"
    ))
    .unwrap();
    let adr = std::fs::read_to_string(format!(
        "{root}/../docs/adr/0011-workspace-and-crate-layout.md"
    ))
    .unwrap();
    assert!(spec.contains("curvyoctl analyse"));
    assert!(adr.contains("curvyoctl analyse"));
}

/// Local sanity check on the customer's real file, only when `CURVYO_CUSTOMER_GCODE` names it.
/// The file is never committed. Expected: 116,014 G0/G1 moves, 29,374 burning, 57,756 S0 leads,
/// 28,884 G0 (the spec says 116,014 moves; the lead's counts, not asserted when absent).
#[test]
fn customer_file_counts_when_the_local_path_is_given() {
    let Ok(path) = std::env::var("CURVYO_CUSTOMER_GCODE") else {
        return;
    };
    let (code, out, err) = analyse(std::path::Path::new(&path));
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("116014") || out.contains("116,014"), "{out}");
    assert!(out.contains("29374") || out.contains("29,374"), "{out}");
    assert!(out.contains("28884") || out.contains("28,884"), "{out}");
}
