//! The JEF, EXP, PES, VP3, XXX and U01 golden files of `specs/0160-embroidery` criteria 119 to
//! 123 and 128 to 131 (`tests/fixtures/embroidery_*.{jef,exp,pes,vp3,xxx,u01}`): criterion 19's
//! two-colour design and a 40 mm travel on the EU7 page, written, read back by the test readers
//! of `tests/readers/` and compared.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the files natively; review the diff. The goldens are embedded
//! with `include_bytes!`, so the same comparison runs in Node (`adrs.md` EM35):
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-embroidery-core --test format_goldens
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    missing_docs
)]

mod readers;

use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ItemOutline, Mm, OpKind, OutputFormat, PlanItem,
    PlanOperation, StitchKind, StitchPlan, StitchesPerMin, TRIM_ABOVE, ThreadColour, block_names,
    block_threads, build_plan, extents, jef_colours, pec_colours, summarise, write_job,
};
use readers::Read;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const CENTRE: Point = Point { x: 95.0, y: 145.0 };
const RED: &str = "#C8102E";
const BLUE: &str = "#1F4E9C";

fn line(points: &[(f64, f64)], closed: bool) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    line(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
}

fn op(kind: OpKind, thread: &str, items: Vec<(ItemOutline, f64)>) -> PlanOperation {
    PlanOperation {
        kind,
        settings: EmbroiderySettings::default(),
        thread: ThreadColour::parse(thread).unwrap(),
        items: items
            .into_iter()
            .enumerate()
            .map(|(i, (outline, stroke))| PlanItem {
                outlines: vec![outline],
                stroke_width: Mm::new(stroke).unwrap(),
                width_points: Vec::new(),
                stacking: u32::try_from(i).unwrap(),
                guide: None,
                centre: None,
                sewing: curvyo_embroidery_core::ItemSewing::default(),
            })
            .collect(),
        sewing: curvyo_embroidery_core::SewingOrder::default(),
    }
}

/// Criterion 19's design (as `dst_goldens.rs`): a running outline with the centre cross and a
/// tatami fill, both red, and a blue satin line.
fn mvp_two_colours() -> Vec<PlanOperation> {
    vec![
        op(
            OpKind::Running,
            RED,
            vec![
                (rect(65.0, 115.0, 60.0, 60.0), 0.3),
                (line(&[(90.0, 145.0), (100.0, 145.0)], false), 0.3),
                (line(&[(95.0, 140.0), (95.0, 150.0)], false), 0.3),
            ],
        ),
        op(
            OpKind::Tatami,
            RED,
            vec![(rect(75.0, 120.0, 40.0, 15.0), 0.3)],
        ),
        op(
            OpKind::Satin,
            BLUE,
            vec![(line(&[(75.0, 165.0), (115.0, 165.0)], false), 3.0)],
        ),
    ]
}

/// Criterion 119: a running line 40 mm right of the work-area centre, so the first travel is
/// 40 mm long.
fn long_jump() -> Vec<PlanOperation> {
    vec![op(
        OpKind::Running,
        RED,
        vec![(line(&[(135.0, 145.0), (145.0, 145.0)], false), 0.3)],
    )]
}

fn plan(design: fn() -> Vec<PlanOperation>) -> StitchPlan {
    build_plan(&design(), CENTRE, DST_MAX_STITCH, TRIM_ABOVE)
}

type Reader = fn(&[u8]) -> Read;

type Golden = (&'static str, &'static [u8], fn() -> Vec<PlanOperation>);

const GOLDENS: [Golden; 12] = [
    (
        "embroidery_mvp_two_colours.jef",
        include_bytes!("fixtures/embroidery_mvp_two_colours.jef"),
        mvp_two_colours,
    ),
    (
        "embroidery_mvp_two_colours.exp",
        include_bytes!("fixtures/embroidery_mvp_two_colours.exp"),
        mvp_two_colours,
    ),
    (
        "embroidery_mvp_two_colours.pes",
        include_bytes!("fixtures/embroidery_mvp_two_colours.pes"),
        mvp_two_colours,
    ),
    (
        "embroidery_long_jump.jef",
        include_bytes!("fixtures/embroidery_long_jump.jef"),
        long_jump,
    ),
    (
        "embroidery_long_jump.exp",
        include_bytes!("fixtures/embroidery_long_jump.exp"),
        long_jump,
    ),
    (
        "embroidery_long_jump.pes",
        include_bytes!("fixtures/embroidery_long_jump.pes"),
        long_jump,
    ),
    (
        "embroidery_mvp_two_colours.vp3",
        include_bytes!("fixtures/embroidery_mvp_two_colours.vp3"),
        mvp_two_colours,
    ),
    (
        "embroidery_mvp_two_colours.xxx",
        include_bytes!("fixtures/embroidery_mvp_two_colours.xxx"),
        mvp_two_colours,
    ),
    (
        "embroidery_mvp_two_colours.u01",
        include_bytes!("fixtures/embroidery_mvp_two_colours.u01"),
        mvp_two_colours,
    ),
    (
        "embroidery_long_jump.vp3",
        include_bytes!("fixtures/embroidery_long_jump.vp3"),
        long_jump,
    ),
    (
        "embroidery_long_jump.xxx",
        include_bytes!("fixtures/embroidery_long_jump.xxx"),
        long_jump,
    ),
    (
        "embroidery_long_jump.u01",
        include_bytes!("fixtures/embroidery_long_jump.u01"),
        long_jump,
    ),
];

/// The operation names of the designs, one per plan operation (VP3's thread names).
fn names() -> Vec<String> {
    ["Running 1", "Tatami 1", "Satin 1"]
        .map(str::to_owned)
        .to_vec()
}

/// The format, label and reader of a golden's name.
fn format_of(name: &str) -> (OutputFormat, &str, Reader) {
    let (stem, ext) = name.rsplit_once('.').unwrap();
    let label = stem.trim_start_matches("embroidery_");
    match ext {
        "jef" => (OutputFormat::Jef, label, readers::jef_read::read_jef),
        "exp" => (OutputFormat::Exp, label, readers::exp_read::read_exp),
        "vp3" => (OutputFormat::Vp3, label, readers::vp3_read::read_vp3),
        "xxx" => (OutputFormat::Xxx, label, readers::xxx_read::read_xxx),
        "u01" => (OutputFormat::U01, label, readers::u01_read::read_u01),
        _ => (OutputFormat::Pes, label, readers::pec_read::read_pes),
    }
}

fn written(name: &str, design: fn() -> Vec<PlanOperation>) -> Vec<u8> {
    let (format, label, _) = format_of(name);
    write_job(format, label, &plan(design), &names()).unwrap()
}

#[test]
fn criterion_119_to_131_the_designs_write_their_golden_files() {
    for (name, golden, design) in GOLDENS {
        let bytes = written(name, design);
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name);
            std::fs::write(path, &bytes).unwrap();
            continue;
        }
        assert_eq!(bytes, golden, "{name}");
    }
}

#[test]
fn criterion_119_two_writes_are_byte_identical() {
    for (name, _, design) in GOLDENS {
        assert_eq!(written(name, design), written(name, design), "{name}");
    }
}

fn needles(stitches: &[curvyo_embroidery_core::Stitch]) -> Vec<(i32, i32)> {
    stitches
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .map(|s| (s.at.x.get(), s.at.y.get()))
        .collect()
}

#[test]
fn criterion_123_131_the_goldens_read_back_to_the_stitch_list_its_counts_and_extents() {
    let speed = StitchesPerMin::new(600).unwrap();
    for (name, golden, design) in GOLDENS {
        let (format, _, reader) = format_of(name);
        let plan = plan(design);
        let read = reader(golden);
        let (got, want) = (needles(&read.stitches), needles(&plan.stitches));
        assert_eq!(got.len(), want.len(), "{name}");
        // Criterion 131: within 0.1 mm (VP3 rounds a block's start from its centre).
        for (g, w) in got.iter().zip(&want) {
            assert!(
                (g.0 - w.0).abs() <= 1 && (g.1 - w.1).abs() <= 1,
                "{name}: {g:?} {w:?}"
            );
        }
        if format != OutputFormat::Vp3 {
            assert_eq!(got, want, "{name}");
        }
        let (ours, theirs) = (
            summarise(&plan.stitches, speed),
            summarise(&read.stitches, speed),
        );
        // VP3 writes the end as a trim, as pyembroidery does (the machine does not trim itself).
        let end_trim = usize::from(format == OutputFormat::Vp3);
        assert_eq!(
            (ours.stitches, ours.trims + end_trim, ours.colours),
            (theirs.stitches, theirs.trims, theirs.colours),
            "{name}: stitches, trims, colours"
        );
        let threads = block_threads(&plan);
        match format {
            OutputFormat::Jef => {
                assert_eq!(read.extents, Some(extents(&plan.stitches)), "{name}");
                assert_eq!(read.colours, jef_colours(&threads), "{name}");
            }
            OutputFormat::Pes => {
                let points = needles(&plan.stitches);
                let span = |f: fn(&(i32, i32)) -> i32| {
                    points.iter().map(f).max().unwrap() - points.iter().map(f).min().unwrap()
                };
                assert_eq!(read.size, Some((span(|p| p.0), span(|p| p.1))), "{name}");
                assert_eq!(read.colours, pec_colours(&threads), "{name}");
                assert_eq!(read.icons.len(), threads.len() + 1, "{name}");
            }
            // Criteria 129, 130: VP3 and XXX give the RGB colours back exactly; VP3 the names.
            OutputFormat::Vp3 | OutputFormat::Xxx => {
                let rgb: Vec<_> = threads.iter().map(|t| t.channels()).collect();
                assert_eq!(read.rgb, rgb, "{name}");
                if format == OutputFormat::Vp3 {
                    assert_eq!(read.names, block_names(&plan, &names()), "{name}");
                }
            }
            // Criterion 130: U01 writes no colours; a colour change is the next needle.
            OutputFormat::U01 => {
                let needles: Vec<u8> = (1..=threads.len() as u8).collect();
                assert_eq!(read.colours, needles, "{name}");
            }
            _ => {}
        }
    }
}

#[test]
fn criterion_119_a_40_mm_travel_is_four_jef_jumps() {
    let read = readers::jef_read::read_jef(GOLDENS[3].1);
    let first = read
        .stitches
        .iter()
        .position(|s| s.kind == StitchKind::Normal)
        .unwrap();
    assert_eq!(first, 4, "40 / 12.7 rounded up");
    assert!(
        read.stitches[..first]
            .iter()
            .all(|s| s.kind == StitchKind::Jump)
    );
    assert_eq!(read.stitches[3].at.x.get(), 400);
}

#[test]
fn criterion_120_122_the_colours_and_the_hoop_of_the_two_colour_design() {
    let jef = readers::jef_read::read_jef(GOLDENS[0].1);
    let pes = readers::pec_read::read_pes(GOLDENS[2].1);
    // #C8102E and #1F4E9C, the nearest by CIE76 (checked against an independent Python CIELAB):
    // Janome Cardinal Red 42 and Blue 12, PEC Carmine 48 and Blue 2.
    assert_eq!(jef.colours, [42, 12]);
    assert_eq!(pes.colours, [48, 2]);
    assert_eq!(
        jef.hoop,
        Some(0),
        "60 mm square round the centre: 110 x 110"
    );
    assert_eq!(pes.label.as_deref(), Some("mvp_two_colours "));
}

/// Criterion 129: the VP3 header says "Curvyo" and no date or version; criterion 130: the XXX
/// colour table holds the threads and U01 none.
#[test]
fn criterion_129_130_the_producer_text_and_the_colour_tables() {
    let vp3 = GOLDENS[6].1;
    let producer: Vec<u8> = "Curvyo".encode_utf16().flat_map(u16::to_be_bytes).collect();
    assert_eq!(&vp3[8..20], producer.as_slice());
    assert_eq!(
        vp3.windows(producer.len())
            .filter(|w| *w == producer)
            .count(),
        2,
        "the header and the design block"
    );
    let names = block_names(&plan(mvp_two_colours), &names());
    assert_eq!(names, ["Running 1", "Satin 1"]);
    let xxx = readers::xxx_read::read_xxx(GOLDENS[7].1);
    assert_eq!(xxx.rgb, [(0xC8, 0x10, 0x2E), (0x1F, 0x4E, 0x9C)]);
    let u01 = GOLDENS[8].1;
    assert!(
        !u01.windows(3).any(|w| w == [0xC8, 0x10, 0x2E]),
        "no colours"
    );
}

/// Criterion 128 with 119: a 40 mm travel is four U01 jumps and four XXX jumps (12.7 and 12.4 mm
/// per record, as pyembroidery splits them).
#[test]
fn criterion_128_a_40_mm_travel_is_split_at_each_format_limit() {
    let u01 = readers::u01_read::read_u01(GOLDENS[11].1);
    let xxx = readers::xxx_read::read_xxx(GOLDENS[10].1);
    for (read, jumps) in [(u01, 4), (xxx, 4)] {
        let first = read
            .stitches
            .iter()
            .position(|s| s.kind == StitchKind::Normal)
            .unwrap();
        assert_eq!(first, jumps);
        assert_eq!(read.stitches[first - 1].at.x.get(), 400);
    }
}
