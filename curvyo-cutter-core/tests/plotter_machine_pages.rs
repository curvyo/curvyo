//! `specs/bkdk-canonical-machine-interface` S5-C3 and S5-C5: the whole page export of every
//! built-in plotter machine, through the builder's conversion and the formats crate's writer its
//! output format names, is pinned byte for byte (FNV-1a of the file). The pins were taken in
//! slice 5 after the pinned goldens of `main` (`acceptance_bkdk_s5_r2_tester.rs`) matched, so a
//! later change of a writer, the conversion or a built-in's numbers shows here per machine.

#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_cutter_core::{
    BUILTINS, CutterSettings, Depth, ItemOutline, JobItem, JobOperation, OpKind, OutputFormat,
    PathOptions, build_job, plotter_job, plotter_machine,
};
use curvyo_document_core::{Point, Vec2};
use machine_formats_core::plotter as out;

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A 50 mm square at the page's origin, Cut with the machine's default settings.
fn page_job(values: &curvyo_cutter_core::CutterValues) -> curvyo_cutter_core::CutterJob {
    page_job_at(values, Depth::Kiss)
}

fn page_job_at(
    values: &curvyo_cutter_core::CutterValues,
    depth: Depth,
) -> curvyo_cutter_core::CutterJob {
    let mut options = PathOptions::default();
    options.depth.depth = depth;
    let p = |x, y| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO);
    build_job(&[JobOperation {
        name: "Cut 1".to_owned(),
        kind: OpKind::Cut,
        settings: CutterSettings::defaults(values),
        options,
        items: vec![JobItem {
            outlines: vec![ItemOutline {
                anchors: vec![p(0.0, 0.0), p(50.0, 0.0), p(50.0, 50.0), p(0.0, 50.0)],
                closed: true,
            }],
            stacking: 0,
            design: 0,
        }],
        material: None,
    }])
}

#[test]
fn every_builtin_machine_exports_its_whole_page_as_pinned() {
    let mut got = Vec::new();
    for builtin in BUILTINS {
        let values = builtin.profile().values;
        let job = plotter_job(&page_job(&values), &values, values.page_size(), "page");
        let machine = plotter_machine(&values);
        let text = match values.output_format {
            OutputFormat::DesignSpaceSvg => out::write_design_space(&job),
            OutputFormat::Hpgl => out::write_hpgl(&job, &machine),
            OutputFormat::Gpgl => out::write_gpgl(&job, &machine),
            OutputFormat::Dxf => out::write_dxf(&job),
            OutputFormat::CutcutGo => out::write_cutcutgo(&job, &machine),
        };
        got.push((builtin.id, text.len(), fnv1a(text.as_bytes())));
    }
    assert_eq!(got, PINS, "{got:#x?}");
}

const PINS: &[(&str, usize, u64)] = &[
    ("cricut-maker-3", 417, 0xafd1_197c_b5f9_ad03),
    ("generic-hpgl-cutter", 77, 0x370c_e26f_15e9_4615),
    ("silhouette-cameo-4", 82, 0xcddc_a7ea_ed9d_3a82),
    ("silhouette-cameo-5", 82, 0xddf1_2fdf_42a1_fd82),
    ("silhouette-portrait-3", 82, 0x9bc0_07f6_6109_bbab),
    ("graphtec-ce6000-60-plus", 79, 0x2972_0fbf_d0eb_ff05),
    ("brother-scanncut-sdx", 850, 0x68e2_7273_74b7_6c1f),
    ("cricut-maker-cutcutgo", 178, 0xabb8_d8a9_e0f0_a031),
];

/// The depth word of a Cut through is the panel's label, worded here and not in the writer: the
/// Design Space label carries it, and a job that does not go through carries none.
#[test]
fn the_depth_word_is_the_panels_label() {
    let values = curvyo_cutter_core::CRICUT_MAKER_3.profile().values;
    let size = values.page_size();
    let through = plotter_job(&page_job_at(&values, Depth::Through), &values, size, "page");
    assert_eq!(
        through.operations[0].depth.as_deref(),
        Some(Depth::Through.label())
    );
    let kiss = plotter_job(&page_job(&values), &values, size, "page");
    assert_eq!(kiss.operations[0].depth, None);
}
