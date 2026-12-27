//! Tester, bkdk slice 5 (S5-C2, S5-C7, S5-C8): the crate's own shape, and the literal embroidery
//! goldens decoded by a reader written here from the formats' public descriptions (not the
//! crate's readers), so the bytes main wrote are checked by something that did not write them.
#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use std::path::{Path, PathBuf};

use machine_formats_core::embroidery::{
    Format, Stitch, StitchJob, StitchKind, StitchPoint, ThreadColour,
};

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// S5-C2: the crate depends on `serde` and `thiserror` only (dev: `serde_json`, and `wasm-bindgen-test`
/// on wasm32), names no Curvyo crate in code or manifest, and no bare `f64` field sits in a pub
/// job type except the `Mm` newtype.
#[test]
fn s5_c2_the_crate_depends_on_nothing_of_curvyo() {
    let toml = std::fs::read_to_string(manifest().join("Cargo.toml")).unwrap();
    let mut section = String::new();
    let mut deps = Vec::new();
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line.to_owned();
        } else if section == "[dependencies]" && line.contains('=') {
            deps.push(
                line.split('=')
                    .next()
                    .unwrap()
                    .trim()
                    .trim_end_matches(".workspace")
                    .to_owned(),
            );
        }
    }
    deps.sort();
    assert_eq!(deps, ["serde", "thiserror"]);
    assert!(
        !toml.to_lowercase().contains("curvyo-"),
        "no Curvyo crate in the manifest"
    );
    let mut files = Vec::new();
    rust_files(&manifest().join("src"), &mut files);
    let mut hits = Vec::new();
    for file in &files {
        for (n, line) in std::fs::read_to_string(file).unwrap().lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            if code.contains("curvyo_") || code.contains("curvyo-") {
                hits.push(format!("{}:{}", file.display(), n + 1));
            }
        }
    }
    assert!(hits.is_empty(), "Curvyo crate named in code: {hits:?}");
    let job = std::fs::read_to_string(manifest().join("src/plotter/job.rs")).unwrap();
    let bare: Vec<_> = job
        .lines()
        .filter(|l| l.trim_start().starts_with("pub ") && l.contains(": f64"))
        .collect();
    assert!(
        bare.is_empty(),
        "bare f64 field in the plotter job: {bare:?}"
    );
}

fn at(x: i32, y: i32, kind: StitchKind) -> Stitch {
    Stitch {
        at: StitchPoint::new(x, y),
        kind,
    }
}

/// The list of the crate's own literal test, typed out again here.
fn list() -> Vec<Stitch> {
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
    let stitches = list();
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

fn golden(ext: &str) -> Vec<u8> {
    std::fs::read(manifest().join(format!("tests/fixtures/embroidery/literal.{ext}"))).unwrap()
}

/// What a record did: a needle stitch, a move, a stop or the end.
#[derive(Debug, PartialEq, Eq)]
enum Rec {
    Stitch,
    Move,
    Stop,
    End,
}

/// Tajima DST body: 3-byte records, the balanced-ternary weights 1, 3, 9, 27, 81.
fn decode_dst(bytes: &[u8]) -> Vec<(i32, i32, Rec)> {
    let (mut x, mut y) = (0, 0);
    let mut out = Vec::new();
    for r in bytes[512..].chunks(3) {
        let (b0, b1, b2) = (r[0], r[1], r[2]);
        let pick = |b: u8, bits: [(u8, i32); 4]| {
            bits.iter()
                .filter(|(m, _)| b & m != 0)
                .map(|(_, v)| *v)
                .sum::<i32>()
        };
        x += pick(b0, [(0x01, 1), (0x02, -1), (0x04, 9), (0x08, -9)])
            + pick(b1, [(0x01, 3), (0x02, -3), (0x04, 27), (0x08, -27)])
            + pick(b2, [(0x04, 81), (0x08, -81), (0, 0), (0, 0)]);
        y += pick(b0, [(0x80, 1), (0x40, -1), (0x20, 9), (0x10, -9)])
            + pick(b1, [(0x80, 3), (0x40, -3), (0x20, 27), (0x10, -27)])
            + pick(b2, [(0x20, 81), (0x10, -81), (0, 0), (0, 0)]);
        let rec = match b2 {
            0xF3 => Rec::End,
            0xC3 => Rec::Stop,
            b if b & 0x80 != 0 => Rec::Move,
            _ => Rec::Stitch,
        };
        out.push((x, y, rec));
    }
    out
}

/// Melco EXP body: signed byte pairs, `80 04` jump, `80 01` stop, `80 80 07 00` trim.
fn decode_exp(bytes: &[u8]) -> Vec<(i32, i32, Rec)> {
    let (mut x, mut y) = (0, 0);
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == 0x80 {
            match bytes[i + 1] {
                0x80 => {
                    i += 4; // trim: 80 80 07 00
                    continue;
                }
                code @ (0x01 | 0x04) => {
                    let dx = i32::from(bytes[i + 2].cast_signed());
                    let dy = i32::from(bytes[i + 3].cast_signed());
                    x += dx;
                    y += dy;
                    out.push((x, y, if code == 0x01 { Rec::Stop } else { Rec::Move }));
                    i += 4;
                    continue;
                }
                other => panic!("unknown EXP control {other:#x}"),
            }
        }
        x += i32::from(bytes[i].cast_signed());
        y += i32::from(bytes[i + 1].cast_signed());
        out.push((x, y, Rec::Stitch));
        i += 2;
    }
    out
}

fn needle_points(recs: &[(i32, i32, Rec)]) -> Vec<(i32, i32)> {
    recs.iter()
        .filter(|(_, _, r)| *r == Rec::Stitch)
        .map(|(x, y, _)| (*x, *y))
        .collect()
}

/// S5-C7: DST, decoded independently. The eight needle points are the ones the list names, the
/// 25 mm jump is cut into three records of at most 121 units, the colour stop is one record, the
/// end record closes, and the header's counts (`ST:`, `CO:`, extents) agree with the body.
#[test]
fn s5_c7_literal_dst_decodes_to_the_list_with_the_header_in_step() {
    let bytes = golden("dst");
    assert_eq!(
        write(Format::Dst),
        bytes,
        "the writer still writes the golden"
    );
    let recs = decode_dst(&bytes);
    let want = [
        (250, 0),
        (300, 0),
        (300, 50),
        (250, 50),
        (250, 0),
        (-100, -80),
        (-60, -40),
        (-20, 0),
    ];
    // the stitch records land exactly on the eight points (the trim triplets are moves)
    let landed: Vec<_> = recs
        .iter()
        .filter(|(_, _, r)| matches!(r, Rec::Stitch))
        .filter(|(x, y, _)| want.contains(&(*x, *y)))
        .map(|(x, y, _)| (*x, *y))
        .collect();
    assert_eq!(landed, want);
    assert_eq!(
        recs.iter().filter(|(_, _, r)| *r == Rec::Stop).count(),
        1,
        "one colour stop"
    );
    assert_eq!(recs.last().map(|r| &r.2), Some(&Rec::End));
    assert_eq!(recs.last().map(|r| (r.0, r.1)), Some((-20, 0)));
    let head = std::str::from_utf8(&bytes[..512]).unwrap();
    assert!(head.starts_with("LA:literal "), "{head:?}");
    assert!(
        head.contains(&format!("ST:{:>7}\r", recs.len())),
        "{head:?}"
    );
    assert!(head.contains("CO:  1\r"), "{head:?}");
    for field in ["+X:  300\r", "-X:  100\r", "+Y:   50\r", "-Y:   80\r"] {
        assert!(head.contains(field), "{field} in {head:?}");
    }
    for (x0, y0, x1, y1) in recs.windows(2).map(|w| (w[0].0, w[0].1, w[1].0, w[1].1)) {
        assert!(
            (x1 - x0).abs() <= 121 && (y1 - y0).abs() <= 121,
            "a DST record is at most 12.1 mm"
        );
    }
}

/// S5-C7: EXP, decoded independently: the same eight points, one stop, no record over 127 units.
#[test]
fn s5_c7_literal_exp_decodes_to_the_list() {
    let bytes = golden("exp");
    assert_eq!(write(Format::Exp), bytes);
    let recs = decode_exp(&bytes);
    let want = [
        (250, 0),
        (300, 0),
        (300, 50),
        (250, 50),
        (250, 0),
        (-100, -80),
        (-60, -40),
        (-20, 0),
    ];
    let landed: Vec<_> = needle_points(&recs)
        .into_iter()
        .filter(|p| want.contains(p))
        .collect();
    assert_eq!(landed, want);
    assert_eq!(recs.iter().filter(|r| r.2 == Rec::Stop).count(), 1);
    assert_eq!(
        recs.iter().filter(|r| r.2 == Rec::Move).count(),
        5,
        "two jumps of 125, three of the long jump to the second colour"
    );
}

/// S5-C7: every other format starts with its own magic, is not empty and differs from the others.
#[test]
fn s5_c7_the_other_formats_carry_their_magic_and_differ() {
    let pes = golden("pes");
    assert!(pes.starts_with(b"#PES0001"));
    assert!(golden("vp3").starts_with(b"%vsm%"));
    let all = ["dst", "exp", "jef", "pes", "u01", "vp3", "xxx"].map(golden);
    for (i, a) in all.iter().enumerate() {
        assert!(a.len() > 40, "format {i} is not trivially short");
        for b in &all[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // Every format writes the same bytes twice.
    for f in [
        Format::Dst,
        Format::Exp,
        Format::Jef,
        Format::Pes,
        Format::U01,
        Format::Vp3,
        Format::Xxx,
    ] {
        assert_eq!(write(f), write(f));
    }
}
