//! The stitch font converter against the fixture catalogue (`specs/0160-embroidery` criteria 171
//! to 174, 177 and 180, `adrs.md` EM63 to EM70): the test font converted byte for byte as its
//! goldens, the off-list fixtures left out with their rows, the check, and the outline font's
//! parity with the drawn stitch font.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use curvyo_document_core::{Point, Tolerance, Vec2};
use curvyo_geometry_core::{BooleanOp, Outline, boolean};
use curvyo_stitchfonts_ctl::check::check;
use curvyo_stitchfonts_ctl::convert::{INDEX, TABLE, UpstreamFolder, convert};
use curvyo_stitchfonts_ctl::review::{Review, read_review};
use curvyo_text_core::{FaceStore, LayoutOptions, Mm, font_info, layout};
use kurbo::{BezPath, PathEl};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalogue")
}

fn test_font_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test")
}

fn files_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_type().unwrap().is_file())
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(e.path()).unwrap())
        })
        .collect();
    out.sort();
    out
}

/// The three upstream folders: the slice 14 test font, read in place, and the two off-list ones.
fn upstream() -> Vec<UpstreamFolder> {
    let commits = std::fs::read_to_string(fixtures().join("commits.tsv")).unwrap();
    let commit = |id: &str| {
        let line = commits
            .lines()
            .find(|l| l.starts_with(&format!("{id}\t")))
            .unwrap();
        let parts: Vec<&str> = line.split('\t').collect();
        (parts[1].to_owned(), parts[2].parse().unwrap())
    };
    let folder = |id: &str, dir: PathBuf| {
        let (commit, time) = commit(id);
        UpstreamFolder {
            id: id.to_owned(),
            files: files_in(&dir),
            commit,
            time,
        }
    };
    vec![
        folder("curvyo_stitch_test", test_font_dir()),
        folder("nc_font", fixtures().join("upstream/nc_font")),
        folder("no_licence", fixtures().join("upstream/no_licence")),
    ]
}

fn review() -> Review {
    read_review(&std::fs::read_to_string(fixtures().join("review/underlying.toml")).unwrap())
        .unwrap()
}

fn converted() -> BTreeMap<String, Vec<u8>> {
    convert(&upstream(), &review(), "fixture")
}

fn expected_files(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let e = e.unwrap();
        let name = format!("{prefix}{}", e.file_name().to_string_lossy());
        if e.file_type().unwrap().is_dir() {
            expected_files(&e.path(), &format!("{name}/"), out);
        } else {
            out.insert(name, std::fs::read(e.path()).unwrap());
        }
    }
}

/// Criteria 171 and 180: the conversion's output equals the goldens byte for byte, and two runs
/// are byte-identical. `CURVYO_UPDATE_GOLDEN=1` rewrites `expected/`; review the diff.
#[test]
#[cfg_attr(
    windows,
    ignore = "a stitch file's hash differs: the platform's sin and cos (Frage jaa6)"
)]
fn c171_c180_the_fixture_catalogue_matches_its_goldens_twice() {
    let out = converted();
    assert_eq!(out, converted());
    let dir = fixtures().join("expected");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let _ = std::fs::remove_dir_all(&dir);
        for (path, bytes) in &out {
            let target = dir.join(path);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(target, bytes).unwrap();
        }
    }
    let mut expected = BTreeMap::new();
    expected_files(&dir, "", &mut expected);
    assert_eq!(
        out.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &out {
        let (got, want) = (
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(&expected[path]),
        );
        let differing = got
            .lines()
            .zip(want.lines())
            .find(|(got, want)| got != want);
        assert!(
            &expected[path] == bytes,
            "{path} differs from its golden, first at {differing:?}"
        );
    }
}

/// Criteria 171 (b) and 178: the stitch zip is the very zip a maker's drop of the folder gives
/// (slice 14's `stitch_folder_zip`), and it reads as the slice 14 fixture zip does. (The
/// fixture's deflate bytes came from a build with another `flate2` back end; the files are
/// equal.)
#[test]
fn c171_the_stitch_zip_is_the_dropped_folders_zip() {
    let out = converted();
    let zip = &out["fonts/curvyo_stitch_test/curvyo_stitch_test.stitch.zip"];
    let dropped =
        curvyo_text_core::stitch_folder_zip("curvyo_stitch_test", &files_in(&test_font_dir()))
            .unwrap();
    assert!(
        zip == &dropped,
        "the stitch zip differs from a dropped folder's"
    );
    let e14 = std::fs::read(test_font_dir().with_extension("zip")).unwrap();
    assert_eq!(
        curvyo_text_core::stitch_font_info(zip),
        curvyo_text_core::stitch_font_info(&e14)
    );
    assert_eq!(
        curvyo_text_core::stitch_font_tables(zip),
        curvyo_text_core::stitch_font_tables(&e14)
    );
}

/// Criterion 173: the non-commercial and the unlicensed fixture give no output, only their rows
/// with the reason; the test font is in.
#[test]
fn c173_off_list_folders_have_only_their_rows() {
    let out = converted();
    assert!(
        out.keys()
            .all(|p| !p.starts_with("fonts/nc_font") && !p.starts_with("fonts/no_licence"))
    );
    let table = String::from_utf8(out[TABLE].clone()).unwrap();
    assert!(
        table.contains("| curvyo_stitch_test | Public Domain | none | yes | - | 0 |"),
        "{table}"
    );
    assert!(
        table.contains(
            "| nc_font | CC-BY-NC-SA 4.0 | none | no | licence not on the list (CC-BY-NC-SA 4.0) |"
        ),
        "{table}"
    );
    assert!(
        table.contains("| no_licence | SIL OFL 1.1 | - | no | no licence file |"),
        "{table}"
    );
}

/// Criterion 173: the check passes on the output and fails on a font whose licence id is not
/// on ADR 0099's list.
#[test]
fn c173_the_check_fails_on_an_id_off_the_list() {
    let mut out = converted();
    let folders: Vec<String> = upstream().into_iter().map(|f| f.id).collect();
    assert_eq!(check(&out, &review(), Some(&folders)), Vec::<String>::new());
    let index = String::from_utf8(out[INDEX].clone()).unwrap();
    let bad = index.replace("\"LicenseRef-public-domain\"", "\"CC-BY-NC-SA-4.0\"");
    assert_ne!(bad, index);
    out.insert(INDEX.to_owned(), bad.into_bytes());
    let problems = check(&out, &review(), Some(&folders));
    assert!(
        problems.iter().any(|p| p.contains("is not on the list")),
        "{problems:?}"
    );
}

/// The page-space region a set of closed paths paints, as polygons (mm).
fn region(paths: &[BezPath]) -> Vec<Vec<Point>> {
    let zero = Vec2 { x: 0.0, y: 0.0 };
    let mut polygons: Vec<Vec<(Point, Vec2, Vec2)>> = Vec::new();
    for path in paths {
        kurbo::flatten(path.iter(), 0.001, |el| match el {
            PathEl::MoveTo(p) => polygons.push(vec![(Point { x: p.x, y: p.y }, zero, zero)]),
            PathEl::LineTo(p) => {
                polygons
                    .last_mut()
                    .unwrap()
                    .push((Point { x: p.x, y: p.y }, zero, zero));
            }
            _ => {}
        });
    }
    polygons.retain(|p| p.len() >= 3);
    let outlines: Vec<Outline<'_>> = polygons.iter().map(|p| Outline::new(p, true)).collect();
    boolean(BooleanOp::Union, &[&outlines], Tolerance::from_mm(0.005))
        .unwrap()
        .into_outlines()
}

/// Points along the polygons' edges, at most `step` apart.
fn samples(polygons: &[Vec<Point>], step: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for poly in polygons {
        for (k, a) in poly.iter().enumerate() {
            let b = poly[(k + 1) % poly.len()];
            let n = (((b.x - a.x).hypot(b.y - a.y) / step).ceil() as usize).max(1);
            for i in 0..n {
                let t = i as f64 / n as f64;
                out.push((a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
            }
        }
    }
    out
}

/// The one-sided distance: the farthest point of `a` from `b`'s points.
fn farthest(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    a.iter()
        .map(|p| {
            b.iter()
                .map(|q| (p.0 - q.0).hypot(p.1 - q.1))
                .fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max)
}

/// Criterion 172: "HOLI" set in the `.ttf` and drawn by criterion 162 differ by at most 0.1 mm
/// on every glyph outline at 20 mm cap height; the `.ttf` loads without a missing glyph and its
/// info shows the licence, the credit and the converter's marker.
#[test]
fn c172_the_outline_font_draws_as_the_stitch_font_within_a_tenth() {
    let out = converted();
    let ttf = out["fonts/curvyo_stitch_test/curvyo_stitch_test.ttf"].clone();
    let mut store = FaceStore::new();
    let outline_key = store.add(ttf, 0).unwrap();
    let stitch_key = store
        .add(
            std::fs::read(test_font_dir().with_extension("zip")).unwrap(),
            0,
        )
        .unwrap();
    let (outline, stitch) = (
        store.get(&outline_key).unwrap(),
        store.get(&stitch_key).unwrap(),
    );
    assert_eq!(outline.missing_chars("HOLI holi"), Vec::<char>::new());
    let info = font_info(outline);
    assert_eq!(info.licence.as_deref(), Some("Public domain"));
    assert_eq!(
        info.copyright.as_deref(),
        Some("Curvyo Stitch Test by the Curvyo test suite")
    );
    assert_eq!(info.fs_type, Some(0));
    assert!(info.curvyo_stitch_outline);
    let set = |face| {
        layout(face, "HOLI", Mm(20.0), &LayoutOptions::default())
            .unwrap()
            .glyph_paths(face)
    };
    let (drawn, sewn) = (set(outline), set(stitch));
    assert_eq!(drawn.len(), 4);
    assert_eq!(sewn.len(), 4);
    for (k, (a, b)) in drawn.iter().zip(&sewn).enumerate() {
        let (a, b) = (
            samples(&region(std::slice::from_ref(a)), 0.02),
            samples(&region(std::slice::from_ref(b)), 0.02),
        );
        let distance = farthest(&a, &b).max(farthest(&b, &a));
        assert!(distance <= 0.1, "glyph {k}: {distance} mm");
    }
}

/// Criterion 177: the stitch preview is a 1200 x 300 grey picture with thread on white, and the
/// specimen is an SVG of whole font units.
#[test]
fn c177_the_previews_are_a_grey_png_and_an_svg() {
    let out = converted();
    let png = &out["fonts/curvyo_stitch_test/stitches.png"];
    let decoder = png::Decoder::new(std::io::Cursor::new(png.as_slice()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((frame.width, frame.height), (1200, 300));
    assert_eq!(frame.color_type, png::ColorType::Grayscale);
    assert!(pixels.contains(&0x20));
    assert_eq!(pixels[0], 255);
    let svg = String::from_utf8(out["fonts/curvyo_stitch_test/specimen.svg"].clone()).unwrap();
    assert!(
        svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\""),
        "{svg}"
    );
    let d = svg.split(" d=\"").nth(1).unwrap();
    assert!(!d.contains('.') && d.contains('M'), "{svg}");
}
