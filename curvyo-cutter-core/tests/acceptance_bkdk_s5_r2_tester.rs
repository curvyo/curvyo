//! Tester round 2, bkdk slice 5 (S5-C1, S5-C6, S5-C7, S5-C10, S5-C11): the goldens of the moved
//! writers are the files main held (a pin of length and FNV-1a taken from `main` with `git show`
//! before this test was written, so the bytes are checked by something that did not move them),
//! the wire has no new dialect word, and the plotter section of the connector guide names only
//! tests, examples and flags that exist.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::unreadable_literal,
    missing_docs
)]

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// (path, length, FNV-1a) of every plotter and embroidery golden of `main`.
const MAIN_GOLDENS: &[(&str, usize, u64)] = &[
    (
        "curvyo-cutter-core/tests/fixtures/cutter_cutcutgo_cut_draw.nc",
        510,
        0x70ce51928b147358,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_cutcutgo_perforate.nc",
        864,
        0xb0d17aa7038b7d67,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_gpgl_blade_offset.gpgl",
        210,
        0x2d0660689ba69244,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_gpgl_square.gpgl",
        82,
        0xcddca7eaed9d3a82,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_gpgl_two_carriages.gpgl",
        146,
        0xc3ce47c59f321e3b,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_gpgl_weeding.gpgl",
        1365,
        0x977a9f8b55b1e71d,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_graphtec_square.gpgl",
        117,
        0xe5146238654ee50a,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_blade_offset.plt",
        169,
        0x2e46872021a0e143,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_cut_draw.plt",
        1518,
        0xc13307650a4a2296,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_material.plt",
        146,
        0x351561684446a66c,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_score_perforate.plt",
        3052,
        0x5777cf1725a614a0,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_square.plt",
        66,
        0x76c098abb2cbf7fd,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_test_cut.plt",
        619,
        0x3aed62fa3cf4f785,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_hpgl_weeding.plt",
        1739,
        0x372b0c7c52e36a09,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_mat12_cut_draw.svg",
        2851,
        0x026764ed133a88c7,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_mat12_material.svg",
        2874,
        0xb46ac728c9b52a6f,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_mat12_score_perforate.svg",
        4799,
        0x84130cbf5070fc16,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_mat12_tools2.svg",
        3623,
        0xbe0e1e7f926da629,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_mat12_weeding.svg",
        3263,
        0x5a4de6e94804a4ee,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_mat24_cut.svg",
        3361,
        0x15e6c11d08bcc564,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_scanncut_cut_draw.dxf",
        11974,
        0x70609fec39626d2d,
    ),
    (
        "curvyo-cutter-core/tests/fixtures/cutter_scanncut_perforate.dxf",
        14206,
        0xaed93c4885fcea7d,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_bean.dst",
        692,
        0x13c714bf33811d55,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_circular.dst",
        2138,
        0x69e6bdb8483d8657,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_contour_hole.dst",
        3497,
        0x1cc72d9ff88f037e,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_contour_inner.dst",
        2690,
        0xd40aa57ad69b38d1,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_contour_spiral.dst",
        2069,
        0x6d0ac14654fb6511,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_cross_stitch.dst",
        1565,
        0x8ee08c6abb834926,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_direction.dst",
        755,
        0x345bdefaa579badc,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_estitch.dst",
        698,
        0x922402b5d740eeb1,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_fabric_knit.dst",
        5474,
        0xf3f935672af3bbbf,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_fill_pattern.dst",
        11591,
        0x3fdebde8a7d2c10f,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_fill_start_end.dst",
        7208,
        0x046b5cfe2ca88889,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_gradient_blend.dst",
        7244,
        0xaf26c79afd3646bf,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_guided_copy.dst",
        8564,
        0xb7208814e818c371,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_guided_offset.dst",
        7985,
        0xcb0aa4a53ca59de1,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_lettering_inkstitch.dst",
        2174,
        0x0c5e642bd11237da,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_lettering_satin.dst",
        3668,
        0x352b7c26404b5edd,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_lettering_single_line.dst",
        998,
        0xbbf62579c619b397,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_lettering_tatami.dst",
        4721,
        0xd45223da062841e2,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.exp",
        42,
        0x0a7167c9f45b0a3d,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.jef",
        168,
        0x3d28431c4639ae40,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.pes",
        1215,
        0x51426be7a8ac1d18,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.u01",
        313,
        0x18fee611046fa615,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.vp3",
        231,
        0x7d7675bd21d419eb,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.xxx",
        394,
        0x23d819da1658a54d,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_manual.dst",
        539,
        0x1dc634d02ca3adbd,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_meander.dst",
        1808,
        0x6ee1b40245ce29d5,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.dst",
        4364,
        0xbbd9c10dd87b871d,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.exp",
        2580,
        0x590d3c98754629f4,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.jef",
        2738,
        0x063505badff69893,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.pes",
        9072,
        0xa49a14a7f878d7e0,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.u01",
        4093,
        0x3803e205bfab37b6,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.vp3",
        2802,
        0x6267c0d81c61fee3,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.xxx",
        2932,
        0xe666352d08b4409a,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_pattern_stitch.dst",
        680,
        0xd78be5ac9aef9856,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_right_to_left.dst",
        749,
        0x77734ab2ed4a2d25,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_ripple.dst",
        1124,
        0xbd8fa6493b36a84e,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_running.dst",
        716,
        0xf267f181c01b93c3,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_satin.dst",
        1151,
        0xcfc2fcc59a70e7d1,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_rails.dst",
        1151,
        0xa214d659cce73603,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_ring.dst",
        1112,
        0xff17ec240e5d5c9e,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_underlays.dst",
        1502,
        0x1b35e9468be32237,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_width.dst",
        1151,
        0xa4fe68d934043c91,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_tartan.dst",
        15110,
        0xa5480224090c3729,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_tatami.dst",
        3425,
        0xe8b6049a1b6c91dd,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_tatami_end_rows.dst",
        5213,
        0x4b4183ca009808a3,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_tatami_underlay.dst",
        9677,
        0x98b83235fab098cb,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_travel_hole.dst",
        10925,
        0xb726f2c8c153424e,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_trims.dst",
        716,
        0x0a031f866d9dc1bf,
    ),
    (
        "curvyo-embroidery-core/tests/fixtures/embroidery_zigzag.dst",
        683,
        0x9d5fe1648ab14ba8,
    ),
];

/// S5-C1 and S5-C7: every golden of the five plotter writers and the seven embroidery formats is
/// still where it was and byte-identical to the file `main` holds, so the move regenerated none.
#[test]
fn s5_c1_c7_no_golden_of_main_changed_a_byte() {
    assert_eq!(MAIN_GOLDENS.len(), 71);
    let mut wrong = Vec::new();
    for (path, len, hash) in MAIN_GOLDENS {
        match std::fs::read(root().join(path)) {
            Ok(b) if b.len() == *len && fnv1a(&b) == *hash => {}
            Ok(b) => wrong.push(format!(
                "{path}: {} bytes, hash {:016x}",
                b.len(),
                fnv1a(&b)
            )),
            Err(e) => wrong.push(format!("{path}: {e}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// S5-C1: all five plotter writer kinds and all seven embroidery formats are represented among
/// the pinned goldens (a pin that lost a family would hide a regenerated file).
#[test]
fn s5_c1_the_pins_reach_every_writer() {
    for ext in [
        ".plt", ".gpgl", ".nc", ".dxf", ".svg", ".dst", ".exp", ".jef", ".pes", ".vp3", ".xxx",
        ".u01",
    ] {
        assert!(
            MAIN_GOLDENS.iter().any(|(p, _, _)| p.ends_with(ext)),
            "{ext}"
        );
    }
}

/// S5-C6 and S5-C10: the wire gains no dialect word: a connector's controller speaks gcode, hpgl
/// or gpgl, and rs274ngc is the only extra job format.
#[test]
fn s5_c6_the_wire_has_the_same_four_dialect_words() {
    use curvyo_connector_core::Dialect;
    let mut words: Vec<&str> = Dialect::ALL.iter().map(|d| d.word()).collect();
    words.push(Dialect::Rs274ngc.word());
    assert_eq!(words, ["gcode", "hpgl", "gpgl", "rs274ngc"]);
}

fn text(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

/// The text between the plotter section's heading and the next `## ` heading.
fn section() -> String {
    let guide = text("docs/guides/connector-without-a-machine.md");
    let at = guide
        .find("## Plotters without hardware (bkdk slice 5)")
        .expect("the section exists");
    let rest = &guide[at + 3..];
    rest.find("\n## ")
        .map_or(rest, |end| &rest[..end])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// S5-C11: the section says what has no double and what is not hardware, and names each golden
/// family of the five formats.
#[test]
fn s5_c11_the_section_states_the_limits_and_the_five_formats() {
    let s = section();
    for words in [
        "no GP-GL fake cutter",
        "no link at all",
        "Ruida, Epilog and xTool",
        "Graphtec, Silhouette, Cricut or Brother",
        "cutter_hpgl_*.plt",
        "cutter_gpgl_*.gpgl",
        "cutter_cutcutgo_*.nc",
        "cutter_scanncut_*.dxf",
        "cutter_mat*.svg",
        "hpgl_fake",
        "--record",
        "grbl_virtual",
    ] {
        assert!(s.contains(words), "the section lacks: {words}");
    }
}

/// S5-C11: every test and example the section tells the reader to run exists with that name, and
/// the fake cutter takes `--record`.
#[test]
fn s5_c11_the_commands_of_the_section_name_things_that_exist() {
    let io = |p: &str| text(&format!("curvyo-connector-io/{p}"));
    assert!(io("tests/plotter_send_0159.rs").contains("fn p100_every_hpgl_golden"));
    assert!(io("tests/plotter_send_0159.rs").contains("fn p100_every_gpgl_golden"));
    assert!(io("tests/grbl_virtual_cnc.rs").contains("fn p87_the_cutcutgo_goldens"));
    assert!(io("examples/hpgl_fake.rs").contains("\"--record\""));
    assert!(
        root()
            .join("curvyo-connector-io/examples/grbl_virtual.rs")
            .exists()
    );
    let s = section();
    for name in [
        "p100_every_hpgl_golden",
        "p87_the_cutcutgo_goldens",
        "plotter_send_0159",
        "p100_every_gpgl_golden",
    ] {
        assert!(s.contains(name), "{name}");
    }
}

/// S5-C6: the connector still has no GP-GL fake cutter (a claim the guide makes), and the HPGL
/// fake and virtual GRBL are the only plotter doubles in its examples.
#[test]
fn s5_c6_c11_there_is_no_gpgl_fake_cutter() {
    let mut names: Vec<String> = std::fs::read_dir(root().join("curvyo-connector-io/examples"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(!names.iter().any(|n| n.contains("gpgl")), "{names:?}");
}
