//! `specs/0161-cnc-output` slice 7 (criteria 85 to 88 and 91, `adrs.md` CN33 to CN37): the G-code
//! of grblHAL, Mach3, Mach4 and `LinuxCNC`, arcs as `G2` and `G3` in every dialect, the re-cut GRBL
//! goldens against their flattened ones, and the goldens of each dialect read back by the
//! test-only reader. `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::many_single_char_names)]

#[path = "support/one_tool.rs"]
mod one_tool;

use curvyo_cnc_core::{
    CncJob, Depth, GcodeHeader, ItemOutline, JobOperation, MAX_LINE, OpKind, OperationSettings,
    OutputFormat, Peck, Side, Tool, ToolChange, build_job, build_job_flat, builtin_tool,
    write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};
use one_tool::gcode_read::{self, Read, Seg, farthest, points, read};

const K: f64 = 0.552_284_749_830_793_4;
const H: f64 = 150.0;
const TOL: f64 = 0.01;

/// The dialects of slice 7 with their golden names: every dialect but GRBL, which slice 6 covers.
fn dialects() -> impl Iterator<Item = (OutputFormat, &'static str)> {
    OutputFormat::ALL
        .into_iter()
        .filter(|f| *f != OutputFormat::Grbl)
        .map(|f| (f, f.key()))
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = K * r;
    let a = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            a(cx + r, cy, Vec2::new(0.0, k)),
            a(cx, cy + r, Vec2::new(-k, 0.0)),
            a(cx - r, cy, Vec2::new(0.0, -k)),
            a(cx, cy - r, Vec2::new(k, 0.0)),
        ],
        closed: true,
    }
}

/// A `w` x `h` rectangle at `(x, y)` with corners of radius `r` drawn as Béziers.
fn rounded_rect(x: f64, y: f64, w: f64, h: f64, r: f64) -> ItemOutline {
    let k = K * r;
    let p = |x: f64, y: f64, i: Vec2, o: Vec2| (Point::new(x, y), i, o);
    let z = Vec2::ZERO;
    ItemOutline {
        anchors: vec![
            p(x + r, y, Vec2::new(-k, 0.0), z),
            p(x + w - r, y, z, Vec2::new(k, 0.0)),
            p(x + w, y + r, Vec2::new(0.0, -k), z),
            p(x + w, y + h - r, z, Vec2::new(0.0, k)),
            p(x + w - r, y + h, Vec2::new(k, 0.0), z),
            p(x + r, y + h, z, Vec2::new(-k, 0.0)),
            p(x, y + h - r, Vec2::new(0.0, k), z),
            p(x, y + r, z, Vec2::new(0.0, -k)),
        ],
        closed: true,
    }
}

fn op(kind: OpKind, tool: Tool, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 60.0);
    settings.tool.clone_from(&tool.id);
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn profile(side: Side, depth: f64, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let mut o = op(OpKind::Profile, Tool::default_with_id("default"), items);
    o.settings.side = side;
    o.settings.depth = Depth::new(depth).unwrap();
    o
}

/// The two parts of criterion 9: two 40 x 30 mm rectangles with a 12 mm hole each.
fn two_parts() -> Vec<JobOperation> {
    vec![profile(
        Side::Outside,
        3.0,
        vec![
            vec![rect(20.0, 20.0, 40.0, 30.0), circle(40.0, 35.0, 6.0)],
            vec![rect(90.0, 20.0, 40.0, 30.0), circle(110.0, 35.0, 6.0)],
        ],
    )]
}

/// Criterion 87's example: three holes, Depth 6 mm, Peck 2 mm.
fn drill_peck() -> Vec<JobOperation> {
    let mut o = op(
        OpKind::Drill,
        builtin_tool("builtin-drill-3").unwrap(),
        [30.0, 60.0, 90.0]
            .iter()
            .map(|&x| vec![circle(x, 40.0, 1.5)])
            .collect(),
    );
    o.settings.depth = Depth::new(6.0).unwrap();
    o.settings.peck = Peck::new(2.0).unwrap();
    vec![o]
}

/// Criterion 71's example: a Drill with Drill 3 mm, then a Profile Outside with Flat 3.175 mm.
fn tool_change() -> Vec<JobOperation> {
    let holes = (0..3)
        .map(|i| vec![circle(100.0 + 15.0 * f64::from(i), 40.0, 1.5)])
        .collect();
    vec![
        op(
            OpKind::Drill,
            builtin_tool("builtin-drill-3").unwrap(),
            holes,
        ),
        op(
            OpKind::Profile,
            builtin_tool("builtin-flat-3-175").unwrap(),
            vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        ),
    ]
}

fn scenarios() -> [(&'static str, Vec<JobOperation>); 3] {
    [
        ("two_parts", two_parts()),
        ("drill_peck", drill_peck()),
        ("tool_change", tool_change()),
    ]
}

/// The job of `ops` and its G-code in `format` (safe height 5 mm, change values default).
fn write(ops: &[JobOperation], format: OutputFormat) -> (CncJob, String) {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(H), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Slice 7",
        tool: &ops[0].tool,
        safe,
        change: &change,
    };
    let text = write_gcode(&job, &header, format, job.runs[0].tool.rpm);
    (job, text)
}

/// Criterion 13's line rule, the same in every dialect.
fn assert_lines(name: &str, text: &str) {
    for line in text.lines() {
        assert!(line.len() <= MAX_LINE, "{name}: {line}");
        let code = line.split('(').next().unwrap();
        assert!(!code.contains(['?', '!', '~', '%', ';']), "{name}: {line}");
        for word in code.split_whitespace() {
            assert!(!word.contains('e'), "{word}");
            if let Some((_, decimals)) = word.split_once('.') {
                assert!(decimals.len() <= 3, "{name}: {word}");
            }
        }
    }
}

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(want == text, "{name} differs from its golden");
    assert_lines(name, text);
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn c84_c91_each_dialect_writes_its_three_goldens_byte_identical() {
    for (format, key) in dialects() {
        for (scenario, ops) in scenarios() {
            let (_, text) = write(&ops, format);
            assert!(
                write(&ops, format).1 == text,
                "two exports are byte-identical"
            );
            golden(
                &format!("cnc_{key}_{scenario}.{}", format.extension()),
                &text,
            );
        }
    }
}

#[test]
fn c85_each_dialect_starts_with_its_preamble_and_ends_as_criterion_12() {
    let want: [(OutputFormat, &[&str]); 5] = [
        (OutputFormat::Grbl, &["G21 G90 G17 G94", "M3 S12000"]),
        (
            OutputFormat::GrblHal,
            &["G21 G90 G17 G94", "G40 G49 G80", "T1 M6", "M3 S12000"],
        ),
        (
            OutputFormat::Mach3,
            &[
                "G21 G90 G17 G94",
                "G40 G49 G80",
                "G91.1",
                "G64",
                "T1 M6",
                "G43 H1",
                "M3 S12000",
            ],
        ),
        (
            OutputFormat::Mach4,
            &[
                "G21 G90 G17 G94",
                "G40 G49 G80",
                "G91.1",
                "G64",
                "T1 M6",
                "G43 H1",
                "M3 S12000",
            ],
        ),
        (
            OutputFormat::LinuxCnc,
            &[
                "G21 G90 G17 G94",
                "G40 G49 G80",
                "G64 P0.01",
                "T1 M6",
                "G43",
                "M3 S12000",
            ],
        ),
    ];
    for (format, start) in want {
        let (_, text) = write(&two_parts(), format);
        let code: Vec<&str> = text.lines().filter(|l| !l.starts_with('(')).collect();
        assert_eq!(&code[..start.len()], start, "{format:?}");
        assert_eq!(
            &code[code.len() - 3..],
            ["M5", "G0 Z5", "M30"],
            "{format:?}"
        );
        let note = text.contains("(Dwell P in seconds: Mach3's default setting)");
        assert_eq!(note, format == OutputFormat::Mach3, "{format:?}");
    }
}

/// Every code each dialect writes, from its documentation (`plan.md`, slice 7).
fn documented(format: OutputFormat) -> &'static [&'static str] {
    match format {
        OutputFormat::Grbl => &[
            "G0", "G1", "G2", "G3", "G4", "G10", "G17", "G21", "G38.2", "G90", "G91", "G94", "M0",
            "M3", "M5", "M30", "X", "Y", "Z", "I", "J", "F", "S", "P", "L",
        ],
        OutputFormat::GrblHal => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G49", "G80", "G81", "G83", "G90",
            "G94", "G98", "M3", "M5", "M6", "M30", "T", "X", "Y", "Z", "I", "J", "F", "S", "P",
            "R", "Q",
        ],
        OutputFormat::Mach3 | OutputFormat::Mach4 => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G43", "G49", "G64", "G80", "G81",
            "G83", "G90", "G91.1", "G94", "G98", "M3", "M5", "M6", "M30", "T", "H", "X", "Y", "Z",
            "I", "J", "F", "S", "P", "R", "Q",
        ],
        OutputFormat::LinuxCnc => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G43", "G49", "G64", "G80", "G81",
            "G83", "G90", "G94", "G98", "M3", "M5", "M6", "M30", "T", "X", "Y", "Z", "I", "J", "F",
            "S", "P", "R", "Q",
        ],
    }
}

#[test]
fn c85_every_word_written_is_in_the_dialects_documented_list() {
    let probe = {
        let mut c = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(60.0));
        c.probe = true;
        c
    };
    for format in OutputFormat::ALL {
        for (_, ops) in scenarios() {
            let safe = Length::from_mm(5.0);
            let job = build_job(&ops, Length::from_mm(H), safe);
            let header = GcodeHeader {
                page: "Words",
                tool: &ops[0].tool,
                safe,
                change: &probe,
            };
            let text = write_gcode(&job, &header, format, job.runs[0].tool.rpm);
            for word in read(&text).words {
                assert!(
                    documented(format).contains(&word.as_str()),
                    "{format:?} writes {word}"
                );
            }
        }
    }
}

#[test]
fn c86_a_tool_change_is_t_m6_with_the_offset_spindle_and_dwell() {
    let want: [(OutputFormat, Option<&str>, &str); 4] = [
        (OutputFormat::GrblHal, None, "G4 P3"),
        (OutputFormat::Mach3, Some("G43 H2"), "G4 P3.0"),
        (OutputFormat::Mach4, Some("G43 H2"), "G4 P3.0"),
        (OutputFormat::LinuxCnc, Some("G43"), "G4 P3"),
    ];
    for (format, offset, dwell) in want {
        let (_, text) = write(&tool_change(), format);
        let lines: Vec<&str> = text.lines().collect();
        let at = lines.iter().position(|l| *l == "T2 M6").unwrap();
        // The Drill's cycle left the head at safe height, so the rapid writes no line.
        assert_eq!(&lines[at - 2..at], ["G0 Z5", "M5"], "{format:?}");
        let mut next = at + 1;
        if let Some(offset) = offset {
            assert_eq!(lines[next], offset, "{format:?}");
            next += 1;
        }
        assert_eq!(
            &lines[next..next + 3],
            ["M3 S12000", dwell, "G0 Z5"],
            "{format:?}"
        );
        assert!(!text.contains("M0") && !text.contains("G38"), "{format:?}");
        let r = read(&text);
        let numbers: Vec<u32> = r.changes.iter().map(|c| c.0).collect();
        assert_eq!(numbers, [1, 2], "{format:?}");
    }
}

#[test]
fn c87_three_holes_are_one_g83_line_two_xy_lines_and_g80() {
    for (format, _) in dialects() {
        let (_, text) = write(&drill_peck(), format);
        let lines: Vec<&str> = text.lines().collect();
        let at = lines.iter().position(|l| l.starts_with("G98 G83")).unwrap();
        assert_eq!(lines[at], "G98 G83 X30 Y110 Z-6 R0.5 Q2 F300", "{format:?}");
        assert_eq!(
            &lines[at + 1..at + 5],
            ["X60 Y110", "X90 Y110", "G80", "G0 Z5"],
            "{format:?}"
        );
        assert_eq!(text.matches("G83").count(), 1);
    }
    let mut once = drill_peck();
    once[0].settings.peck = Peck::new(0.0).unwrap();
    let (_, text) = write(&once, OutputFormat::LinuxCnc);
    assert!(
        text.contains("\nG98 G81 X30 Y110 Z-6 R0.5 F300\n"),
        "{text}"
    );
    let (_, grbl) = write(&drill_peck(), OutputFormat::Grbl);
    assert!(!grbl.contains("G8"), "GRBL keeps the plain moves");
}

/// The arc lines of each pass of `text`'s single loop: the counts of `G1` and `G2`/`G3` lines
/// between each plunge and the retract after it.
fn per_pass(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut pass = None;
    for line in text.lines() {
        if line.starts_with("G1 Z-") {
            pass = Some((0, 0));
        } else if line.starts_with("G0 Z") {
            out.extend(pass.take());
        } else if let Some((lines, arcs)) = pass.as_mut() {
            if line.starts_with("G1") {
                *lines += 1;
            } else if line.starts_with("G2") || line.starts_with("G3") {
                *arcs += 1;
            }
        }
    }
    out
}

#[test]
fn c88_a_circle_is_two_arc_lines_per_pass_and_a_rectangle_four_arcs() {
    let circle_job = [profile(
        Side::Inside,
        3.0,
        vec![vec![circle(50.0, 50.0, 10.0)]],
    )];
    let rect_job = [profile(
        Side::Outside,
        3.0,
        vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
    )];
    for format in OutputFormat::ALL {
        let (_, text) = write(&circle_job, format);
        assert_eq!(per_pass(&text), [(0, 2); 3], "{format:?}");
        // The loop is entered on its last corner: that corner's first chord stays a `G1`
        // (`plan.md` slice 7, Deviations).
        let (_, text) = write(&rect_job, format);
        assert_eq!(per_pass(&text), [(5, 4); 3], "{format:?}");
    }
    let mut lifted = rect_job[0].clone();
    lifted.settings.tab_count = curvyo_cnc_core::TabCount::new(4).unwrap();
    let (job, _) = write(&[lifted], OutputFormat::Grbl);
    let mut from = job.moves[0].to;
    for m in &job.moves {
        if m.arc.is_some() {
            assert_eq!(m.to.z(), from.z(), "an arc never changes Z");
        }
        from = m.to;
    }
}

#[test]
fn c88_the_arcs_golden_holds_a_circle_a_rounded_rectangle_and_pocket_rings() {
    let mut pocket = op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        vec![vec![circle(120.0, 40.0, 15.0)]],
    );
    pocket.settings.depth = Depth::new(2.0).unwrap();
    let ops = [
        profile(Side::Inside, 2.0, vec![vec![circle(30.0, 40.0, 12.0)]]),
        profile(
            Side::Outside,
            2.0,
            vec![vec![rounded_rect(55.0, 20.0, 40.0, 40.0, 8.0)]],
        ),
        pocket,
    ];
    let (job, text) = one_tool::one_tool_gcode("Arcs", &ops, H);
    golden("cnc_grbl_arcs.nc", &text);
    assert!(text.matches("\nG2 ").count() + text.matches("\nG3 ").count() >= 20);
    let r = read(&text);
    let (d, p) = farthest(&points(&r.segs, 0.002), &one_tool::ends(&job.moves));
    assert!(d <= TOL, "{d} at {p:?}");
}

#[test]
fn c88_every_re_cut_grbl_golden_lies_within_0_01_mm_of_its_flattened_one() {
    let dir = format!("{}/tests/fixtures/flattened", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 13);
    for name in names {
        let old = read(&fixture(&format!("flattened/{name}")));
        let new = read(&fixture(&name));
        // Chords far finer than the reader's 0.002 mm, so they do not eat into the tolerance.
        let old_path = points(&old.segs, 0.000_2);
        let new_path = points(&new.segs, 0.000_2);
        let ends = |r: &Read| -> Vec<[f64; 3]> { r.segs.iter().map(|s| s.0.to()).collect() };
        let (d, p) = farthest(&ends(&old), &new_path);
        assert!(
            d <= TOL,
            "{name}: an old move end {d} mm off the new path at {p:?}"
        );
        let (d, p) = farthest(&ends(&new), &old_path);
        assert!(
            d <= TOL,
            "{name}: a new move end {d} mm off the old path at {p:?}"
        );
    }
}

/// The job's move ends outside its Drills, with arcs cut into chords.
fn job_path(job: &CncJob, drills: bool) -> Vec<[f64; 3]> {
    let moves: Vec<_> = one_tool::chords(&job.moves)
        .into_iter()
        .filter(|m| drills || job.drills[m.operation].is_none())
        .collect();
    one_tool::ends(&moves)
}

#[test]
fn c91_the_reader_reads_every_dialects_goldens_as_the_jobs_moves() {
    for (format, key) in dialects() {
        for (scenario, ops) in scenarios() {
            let name = format!("cnc_{key}_{scenario}.{}", format.extension());
            let (job, _) = write(&ops, format);
            let flat = build_job_flat(&ops, Length::from_mm(H), Length::from_mm(5.0));
            one_tool::assert_fit_keeps_the_path(&job.moves, &flat.moves, &name);
            let r = read(&fixture(&name));
            let read_path = points(&r.segs, 0.002);
            let milled: Vec<(Seg, bool)> = r.segs.iter().copied().filter(|s| !s.1).collect();
            let (d, p) = farthest(&points(&milled, 0.002), &job_path(&job, true));
            assert!(d <= TOL, "{name}: a read point {d} mm off the job at {p:?}");
            let (d, p) = farthest(&job_path(&job, false), &read_path);
            assert!(
                d <= TOL,
                "{name}: a job point {d} mm off the read path at {p:?}"
            );
            // A drill by its plunge points and depth; each peck at most the Peck deep.
            for (o, cycle) in job.drills.iter().enumerate() {
                let Some(cycle) = cycle else { continue };
                let plunges: Vec<[f64; 2]> = job
                    .moves
                    .iter()
                    .filter(|m| m.operation == o && m.to.z() == -cycle.depth.get())
                    .map(|m| [m.to.x(), m.to.y()])
                    .collect();
                let holes: Vec<[f64; 2]> = r.holes.iter().map(|h| h.at).collect();
                assert_eq!(holes, plunges, "{name}");
                for hole in &r.holes {
                    assert_eq!(*hole.pecks.last().unwrap(), -cycle.depth.get(), "{name}");
                    let mut top = 0.5;
                    for &p in &hole.pecks {
                        assert!(top - p <= cycle.peck.get() + 1e-9, "{name}: {p}");
                        top = p;
                    }
                }
            }
        }
    }
}

#[test]
fn c91_the_reader_expands_g83_as_the_linuxcnc_reference() {
    let text = "G0 Z5\nG98 G83 X1 Y2 Z-6 R0.5 Q2 F300\nX4 Y2\nG80\n";
    let r = read(text);
    assert_eq!(r.holes.len(), 2);
    assert_eq!(r.holes[0].pecks, [-1.5, -3.5, -5.5, -6.0]);
    assert_eq!(r.segs.last().unwrap().0.to(), [4.0, 2.0, 5.0]);
    let _ = gcode_read::distance_to([0.0; 3], &[[0.0; 3]]);
}
