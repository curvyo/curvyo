//! Tester round 3, bkdk slice 5 (S5-C2 restated, S5-C4, S5-C7, S5-C8): the crate writes no
//! product name of its own (the caller words the `CutcutGo` header line and the VP3 producer), the
//! number rule lives in one place, and the helper types stay crate-private. Whole-output
//! comparisons: a file written with another caller word equals the golden with exactly that word
//! replaced.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::{Path, PathBuf};

use machine_formats_core::embroidery::{
    Format, Stitch, StitchJob, StitchKind, StitchPoint, ThreadColour,
};
use machine_formats_core::plotter::{
    Carriage, Clamp, Cutcutgo, Force, Kind, Mm, Origin, Passes, PlotterJob, PlotterMachine,
    PlotterOperation, PlotterPath, PointUm, Size, Speed, SpeedLevel, write_cutcutgo,
    write_design_space, write_dxf, write_gpgl, write_hpgl,
};
use machine_formats_core::units::{Length, MmPerMin};

fn crate_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}

fn golden(name: &str) -> String {
    std::fs::read_to_string(crate_dir().join("tests/fixtures/plotter").join(name)).unwrap()
}

fn pt(x: i64, y: i64) -> PointUm {
    PointUm { x, y }
}

fn machine() -> PlotterMachine {
    PlotterMachine {
        name: "Machine".to_owned(),
        origin: Origin::TopLeft,
        gpgl_step_um: Length(50),
        cutcutgo: Cutcutgo {
            tool_up_um: Length(0),
            tool_down_um: Length(-10_000),
            z_feed: MmPerMin(10),
            left_margin_um: Length(40_000),
            through_um: Length(500),
        },
    }
}

fn op(name: &str, kind: Kind, clamp: Clamp, through: bool, pts: Vec<PointUm>) -> PlotterOperation {
    PlotterOperation {
        name: name.to_owned(),
        kind,
        speed: Speed(25),
        level: SpeedLevel(7),
        force: Force(32),
        passes: Passes(if kind == Kind::Draw { 1 } else { 2 }),
        cut_through: through,
        tool: None,
        material: None,
        depth: through.then(|| "Cut through".to_owned()),
        carriage: Carriage::One,
        clamp,
        paths: if pts.is_empty() {
            Vec::new()
        } else {
            vec![PlotterPath { pieces: vec![pts] }]
        },
    }
}

/// The job of the `CutcutGo` golden `cutcutgo_draw_and_cut_through.nc`, retyped here, with `title`.
fn cutcutgo_job(title: &str) -> PlotterJob {
    PlotterJob {
        title: title.to_owned(),
        size: Size {
            width: Mm(100.0),
            height: Mm(50.0),
        },
        operations: vec![
            op(
                "Draw 1",
                Kind::Draw,
                Clamp::A,
                false,
                vec![pt(40_000, 40_000), pt(60_000, 80_000)],
            ),
            op(
                "Cut 1",
                Kind::Cut,
                Clamp::B,
                true,
                vec![pt(1_234, 5_678), pt(2_000, 5_678)],
            ),
            op("Empty", Kind::Cut, Clamp::B, false, Vec::new()),
        ],
    }
}

/// S5-C2 (restated, ADR C31 decision 8): the whole header line is the caller's. With the title
/// "Zorp plot 7" the file is the golden with its first line replaced and nothing else.
#[test]
fn s5_c2_the_cutcutgo_header_line_is_the_callers_whole_title() {
    let expected = golden("cutcutgo_draw_and_cut_through.nc");
    let (first, rest) = expected.split_once('\n').unwrap();
    assert_eq!(first, "(Curvyo CutcutGo job: page)");
    let same = write_cutcutgo(&cutcutgo_job("Curvyo CutcutGo job: page"), &machine());
    assert_eq!(same, expected, "today's caller word gives the golden");
    let other = write_cutcutgo(&cutcutgo_job("Zorp plot 7"), &machine());
    assert_eq!(other, format!("(Zorp plot 7)\n{rest}"));
    assert!(!other.to_lowercase().contains("curvyo"));
}

/// S5-C2: a title the machine would act on is made harmless on the header line (GRBL reads `(`,
/// `)`, `;`, `%`, `!`, `?`, `~`), and a line break cannot start a second G-code line.
#[test]
fn s5_c2_a_hostile_title_stays_one_comment_line() {
    let expected = golden("cutcutgo_draw_and_cut_through.nc");
    let (_, rest) = expected.split_once('\n').unwrap();
    for title in [
        "a (b) ; %!?~ c",
        "x\nG1 X999 Y999\nM3",
        "x\r\nM3",
        "caf\u{e9}",
    ] {
        let out = write_cutcutgo(&cutcutgo_job(title), &machine());
        let (first, tail) = out.split_once('\n').unwrap();
        assert!(first.starts_with('(') && first.ends_with(')'), "{title:?}");
        assert!(!first[1..first.len() - 1].contains(['(', ')', ';', '%', '!', '?', '~']));
        assert_eq!(tail, rest, "{title:?}: only the header line changes");
    }
}

/// An over-long title is cut to a line the machine's link accepts, the rest stays equal.
#[test]
fn s5_c2_a_long_title_is_cut_to_the_line_limit() {
    let expected = golden("cutcutgo_draw_and_cut_through.nc");
    let (_, rest) = expected.split_once('\n').unwrap();
    let out = write_cutcutgo(&cutcutgo_job(&"w".repeat(5_000)), &machine());
    let (first, tail) = out.split_once('\n').unwrap();
    assert!(
        first.len() <= 80,
        "GRBL's line is 80 bytes: {}",
        first.len()
    );
    assert_eq!(tail, rest);
}

/// S5-C2: no plotter writer puts a product name of its own into a file: every writer run on a job
/// whose every caller word is "Zorp" gives text without "curvyo" in any case.
#[test]
fn s5_c2_no_plotter_writer_names_the_product() {
    let mut job = cutcutgo_job("Zorp");
    for o in &mut job.operations {
        o.tool = Some("Zorp tool".to_owned());
        o.material = Some("Zorp material".to_owned());
        o.depth = Some("Zorp depth".to_owned());
        o.name = format!("Zorp {}", o.name);
    }
    let mut m = machine();
    m.name = "Zorp machine".to_owned();
    for (what, text) in [
        ("hpgl", write_hpgl(&job, &m)),
        ("gpgl", write_gpgl(&job, &m)),
        ("cutcutgo", write_cutcutgo(&job, &m)),
        ("dxf", write_dxf(&job)),
        ("design space", write_design_space(&job)),
    ] {
        assert!(!text.is_empty(), "{what}");
        assert!(!text.to_lowercase().contains("curvyo"), "{what}: {text}");
    }
}

fn stitches() -> Vec<Stitch> {
    let at = |x, y, kind| Stitch {
        at: StitchPoint::new(x, y),
        kind,
    };
    vec![
        at(0, 0, StitchKind::Normal),
        at(50, 0, StitchKind::Normal),
        at(50, 50, StitchKind::Normal),
        at(50, 50, StitchKind::ColourChange),
        at(0, 50, StitchKind::Normal),
        at(0, 50, StitchKind::End),
    ]
}

fn write_with(format: Format, producer: &str) -> Vec<u8> {
    let threads = [
        ThreadColour::rgb(0xC8, 0x10, 0x2E),
        ThreadColour::rgb(0x1F, 0x4E, 0x9C),
    ];
    let names = ["Red".to_owned(), "Blue".to_owned()];
    let stitches = stitches();
    format
        .write(&StitchJob {
            producer,
            label: "label",
            stitches: &stitches,
            threads: &threads,
            names: &names,
        })
        .unwrap()
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn utf16(s: &str, big_endian: bool) -> Vec<u8> {
    s.encode_utf16()
        .flat_map(|u| {
            if big_endian {
                u.to_be_bytes()
            } else {
                u.to_le_bytes()
            }
        })
        .collect()
}

/// S5-C8 (restated, ADR C31 decision 8): the producer text is the caller's and reaches only VP3;
/// the six other formats are byte-equal for any producer, and no format carries the product name
/// of its own.
#[test]
fn s5_c8_the_producer_is_the_callers_and_only_vp3_carries_it() {
    for format in [
        Format::Dst,
        Format::Jef,
        Format::Exp,
        Format::Pes,
        Format::Xxx,
        Format::U01,
    ] {
        assert_eq!(
            write_with(format, "Zorp"),
            write_with(format, "Curvyo"),
            "{format:?}"
        );
    }
    let zorp = write_with(Format::Vp3, "Zorp");
    let curvyo = write_with(Format::Vp3, "Curvyo");
    assert_ne!(zorp, curvyo);
    assert!(
        contains(&zorp, b"Zorp") || contains(&zorp, &utf16("Zorp", true)),
        "the caller's producer is in the VP3 header"
    );
    for format in [
        Format::Dst,
        Format::Jef,
        Format::Exp,
        Format::Pes,
        Format::Vp3,
        Format::Xxx,
        Format::U01,
    ] {
        let bytes = write_with(format, "Zorp");
        for needle in [
            b"Curvyo".to_vec(),
            b"curvyo".to_vec(),
            utf16("Curvyo", true),
            utf16("Curvyo", false),
        ] {
            assert!(!contains(&bytes, &needle), "{format:?} names the product");
        }
    }
}

/// S5-C8: a VP3 with another producer still reads back to the same stitches and threads, and an
/// empty producer writes a file that reads too (no panic, no truncation).
#[test]
fn s5_c8_vp3_reads_back_for_any_producer() {
    let reference = Format::Vp3.read(&write_with(Format::Vp3, "Curvyo"));
    assert!(!reference.truncated);
    for producer in [
        "Zorp",
        "",
        "Sewing machine software with a long producer text",
    ] {
        let read = Format::Vp3.read(&write_with(Format::Vp3, producer));
        assert!(!read.truncated, "{producer:?}");
        assert_eq!(read.stitches, reference.stitches, "{producer:?}");
        assert_eq!(
            read.blocks().len(),
            reference.blocks().len(),
            "{producer:?}"
        );
    }
}

fn src(path: &str) -> String {
    std::fs::read_to_string(crate_dir().join(path)).unwrap()
}

fn all_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        if p.is_dir() {
            all_rs(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

/// S5-C4 (restated, ADR C31 decision 6): `micrometres` and `mm_of_um` are defined once, in the
/// formats crate's `units.rs`, and nowhere in the cutter, CNC or embroidery crates.
#[test]
fn s5_c4_the_micrometre_rule_is_defined_once() {
    let repo = crate_dir().parent().unwrap().to_owned();
    let mut files = Vec::new();
    for dir in [
        "machine-formats-core",
        "curvyo-cutter-core",
        "curvyo-cnc-core",
        "curvyo-embroidery-core",
    ] {
        all_rs(&repo.join(dir).join("src"), &mut files);
    }
    let mut found = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for line in text.lines() {
            for name in ["fn micrometres(", "fn mm_of_um("] {
                if line.contains(name) && !line.trim_start().starts_with("//") {
                    found.push(format!(
                        "{}: {name}",
                        f.strip_prefix(&repo).unwrap().display()
                    ));
                }
            }
        }
    }
    found.sort();
    assert_eq!(
        found,
        [
            "machine-formats-core/src/units.rs: fn micrometres(",
            "machine-formats-core/src/units.rs: fn mm_of_um(",
        ],
        "{found:#?}"
    );
}

/// S5-C2 (restated, ADR C31 decision 4 and the architect's fourth finding): the writers' unit
/// helpers are not public API of the crate that is cut.
#[test]
fn s5_c2_the_plotter_unit_helpers_are_crate_private() {
    let mut files = Vec::new();
    all_rs(&crate_dir().join("src"), &mut files);
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for line in text.lines() {
            let t = line.trim_start();
            for name in ["PlotterUnit", "plotter_units", "units_of"] {
                let public = (t.starts_with("pub ") || t.starts_with("pub use"))
                    && t.contains(name)
                    && !t.starts_with("pub(crate)");
                assert!(!public, "{}: {t}", f.display());
            }
        }
    }
    assert!(!src("src/plotter/mod.rs").contains("PlotterUnit"));
    assert!(!src("src/lib.rs").contains("PlotterUnit"));
}
