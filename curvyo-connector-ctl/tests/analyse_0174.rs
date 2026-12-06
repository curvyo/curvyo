//! `curvyoctl analyse` (`specs/0174` criterion 5): offline, reads a file, prints the report,
//! changes nothing.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_ctl::{Context, run_code};

fn run(args: &[&str]) -> (u8, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = Context::without_store(dir.path().to_owned(), "test");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let words: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let code = run_code(&words, &mut ctx, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

const FILE: &str =
    "M4 S0\nG0 X0 Y1 F1000\nG1 X2 S0\nG1 X6 S500\nG1 X7 S0\nG0 X6.5\nG1 X7.5 S0\nG1 X9 S500\n";

#[test]
fn analyse_prints_the_report_of_a_file_and_takes_the_options() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("job.gcode");
    std::fs::write(&path, FILE).unwrap();
    let path = path.to_str().unwrap();
    let (code, out, err) = run(&["analyse", path]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.starts_with("Curvyo job analysis\nLines not read: none\n"),
        "{out}"
    );
    assert!(
        out.contains("burning (laser on)               2 moves"),
        "{out}"
    );
    assert!(out.contains("X reversals inside lines: 2"), "{out}");
    assert!(out.contains("Estimate with acceleration 2000, 2000 mm/s2 and rapid 1000, 1000"));
    let (_, slow, _) = run(&["analyse", path, "--accel", "500,400", "--rapid", "3000"]);
    assert!(
        slow.contains("acceleration 500, 400 mm/s2 and rapid 3000, 3000"),
        "{slow}"
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        FILE,
        "nothing is changed"
    );
}

#[test]
fn analyse_refuses_a_missing_file_and_bad_options() {
    let (code, _, err) = run(&["analyse", "/no/such/file.gcode"]);
    assert_eq!(code, 1);
    assert!(
        err.starts_with("curvyoctl: cannot read /no/such/file.gcode"),
        "{err}"
    );
    let (code, _, err) = run(&["analyse", "a.gcode", "--accel", "2000"]);
    assert_eq!(code, 2);
    assert!(
        err.contains("--accel needs <x>,<y> in mm/s2, 10 to 50000 each"),
        "{err}"
    );
    let (code, _, err) = run(&["analyse"]);
    assert_eq!(
        (code, err.lines().next()),
        (2, Some("curvyoctl: analyse needs <file>"))
    );
}
