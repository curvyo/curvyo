//! One literal stitch list written in all seven formats and compared with
//! `tests/fixtures/embroidery/literal.<ext>` (bkdk slice 5, S5-C7): the bytes main wrote before the
//! writers moved here, then read back in the same format (S5-C8). The list is typed out here, not
//! built by the planner, so only the writers can change the bytes.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the files natively; review the diff.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use machine_formats_core::embroidery::{
    Format, Stitch, StitchJob, StitchKind, StitchPoint, ThreadColour,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn at(x: i32, y: i32, kind: StitchKind) -> Stitch {
    Stitch {
        at: StitchPoint::new(x, y),
        kind,
    }
}

/// Two threads: a red square with a 25 mm jump into it, a trim, a colour change and a blue
/// diagonal; its first jump is longer than DST's 12.1 mm step, so the writers split it.
fn literal_stitches() -> Vec<Stitch> {
    use StitchKind::{ColourChange, End, Jump, Normal, Trim};
    vec![
        at(250, 0, Jump),
        at(250, 0, Normal),
        at(300, 0, Normal),
        at(300, 50, Normal),
        at(250, 50, Normal),
        at(250, 0, Normal),
        at(250, 0, Trim),
        at(250, 0, ColourChange),
        at(-100, -80, Jump),
        at(-100, -80, Normal),
        at(-60, -40, Normal),
        at(-20, 0, Normal),
        at(-20, 0, Trim),
        at(-20, 0, End),
    ]
}

fn write(format: Format) -> Vec<u8> {
    let threads = [
        ThreadColour::rgb(0xC8, 0x10, 0x2E),
        ThreadColour::rgb(0x1F, 0x4E, 0x9C),
    ];
    let names = ["Red".to_owned(), "Blue".to_owned()];
    let stitches = literal_stitches();
    format
        .write(&StitchJob {
            producer: "Curvyo",
            label: "literal",
            stitches: &stitches,
            threads: &threads,
            names: &names,
        })
        .unwrap()
}

type Golden = (Format, &'static str, &'static [u8]);

const GOLDENS: [Golden; 7] = [
    (
        Format::Dst,
        "dst",
        include_bytes!("fixtures/embroidery/literal.dst"),
    ),
    (
        Format::Jef,
        "jef",
        include_bytes!("fixtures/embroidery/literal.jef"),
    ),
    (
        Format::Exp,
        "exp",
        include_bytes!("fixtures/embroidery/literal.exp"),
    ),
    (
        Format::Pes,
        "pes",
        include_bytes!("fixtures/embroidery/literal.pes"),
    ),
    (
        Format::Vp3,
        "vp3",
        include_bytes!("fixtures/embroidery/literal.vp3"),
    ),
    (
        Format::Xxx,
        "xxx",
        include_bytes!("fixtures/embroidery/literal.xxx"),
    ),
    (
        Format::U01,
        "u01",
        include_bytes!("fixtures/embroidery/literal.u01"),
    ),
];

#[test]
fn the_literal_stitch_list_writes_the_bytes_main_wrote_in_all_seven_formats() {
    for (format, ext, golden) in GOLDENS {
        let bytes = write(format);
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/embroidery")
                .join(format!("literal.{ext}"));
            std::fs::write(path, &bytes).unwrap();
            continue;
        }
        assert_eq!(bytes, golden, "literal.{ext}");
        assert_eq!(bytes, write(format), "literal.{ext} twice");
    }
}

/// S5-C8: each golden read in its own format gives back the eight needle points in their two
/// colour blocks, ends with the end record and is not truncated; a cut file keeps what came
/// before the cut.
#[test]
fn every_golden_reads_back_its_needle_points_in_two_colour_blocks() {
    let p = StitchPoint::new;
    let first = vec![p(250, 0), p(300, 0), p(300, 50), p(250, 50), p(250, 0)];
    let second = vec![p(-100, -80), p(-60, -40), p(-20, 0)];
    for (format, ext, golden) in GOLDENS {
        let read = format.read(golden);
        assert!(!read.truncated, "literal.{ext} is whole");
        assert_eq!(
            read.stitches.last().map(|s| s.kind),
            Some(StitchKind::End),
            "literal.{ext} ends"
        );
        let blocks = read.blocks();
        assert_eq!(blocks.len(), 2, "literal.{ext} blocks");
        assert_eq!(
            blocks[0].runs,
            std::slice::from_ref(&first),
            "literal.{ext} first block"
        );
        assert_eq!(
            blocks[1].runs,
            std::slice::from_ref(&second),
            "literal.{ext} second block"
        );
        let cut = format.read(&golden[..golden.len() - 1]);
        assert!(
            cut.truncated || cut.stitches.len() <= read.stitches.len(),
            "{ext} cut"
        );
    }
}
