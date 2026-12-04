//! The core half of `specs/0160-embroidery` criterion 140: every writer golden of slices 1 and 3
//! to 11 read by its product reader, cut into runs, sewn as one Manual operation per colour block
//! in drawing order on the EU7 page and written in its own format is byte-identical to the golden.
//! The session test (`session/embroidery/import_tests.rs`) runs the same through the document.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ImportFormat, ItemOutline, ItemSewing, Mm, OpKind, Order,
    OutputFormat, PlanItem, PlanOperation, SewingOrder, StitchKind, TRIM_ABOVE, TenthMm,
    build_plan, file_to_page, read, write_job,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const CENTRE: Point = Point { x: 95.0, y: 145.0 };

/// Every writer golden.
const GOLDENS: &[(&str, &[u8])] = &[
    (
        "embroidery_bean.dst",
        include_bytes!("fixtures/embroidery_bean.dst"),
    ),
    (
        "embroidery_circular.dst",
        include_bytes!("fixtures/embroidery_circular.dst"),
    ),
    (
        "embroidery_contour_hole.dst",
        include_bytes!("fixtures/embroidery_contour_hole.dst"),
    ),
    (
        "embroidery_contour_inner.dst",
        include_bytes!("fixtures/embroidery_contour_inner.dst"),
    ),
    (
        "embroidery_contour_spiral.dst",
        include_bytes!("fixtures/embroidery_contour_spiral.dst"),
    ),
    (
        "embroidery_direction.dst",
        include_bytes!("fixtures/embroidery_direction.dst"),
    ),
    (
        "embroidery_estitch.dst",
        include_bytes!("fixtures/embroidery_estitch.dst"),
    ),
    (
        "embroidery_fabric_knit.dst",
        include_bytes!("fixtures/embroidery_fabric_knit.dst"),
    ),
    (
        "embroidery_fill_start_end.dst",
        include_bytes!("fixtures/embroidery_fill_start_end.dst"),
    ),
    (
        "embroidery_gradient_blend.dst",
        include_bytes!("fixtures/embroidery_gradient_blend.dst"),
    ),
    (
        "embroidery_guided_copy.dst",
        include_bytes!("fixtures/embroidery_guided_copy.dst"),
    ),
    (
        "embroidery_guided_offset.dst",
        include_bytes!("fixtures/embroidery_guided_offset.dst"),
    ),
    (
        "embroidery_long_jump.exp",
        include_bytes!("fixtures/embroidery_long_jump.exp"),
    ),
    (
        "embroidery_long_jump.jef",
        include_bytes!("fixtures/embroidery_long_jump.jef"),
    ),
    (
        "embroidery_long_jump.pes",
        include_bytes!("fixtures/embroidery_long_jump.pes"),
    ),
    (
        "embroidery_long_jump.u01",
        include_bytes!("fixtures/embroidery_long_jump.u01"),
    ),
    (
        "embroidery_long_jump.vp3",
        include_bytes!("fixtures/embroidery_long_jump.vp3"),
    ),
    (
        "embroidery_long_jump.xxx",
        include_bytes!("fixtures/embroidery_long_jump.xxx"),
    ),
    (
        "embroidery_manual.dst",
        include_bytes!("fixtures/embroidery_manual.dst"),
    ),
    (
        "embroidery_meander.dst",
        include_bytes!("fixtures/embroidery_meander.dst"),
    ),
    (
        "embroidery_mvp_two_colours.dst",
        include_bytes!("fixtures/embroidery_mvp_two_colours.dst"),
    ),
    (
        "embroidery_mvp_two_colours.exp",
        include_bytes!("fixtures/embroidery_mvp_two_colours.exp"),
    ),
    (
        "embroidery_mvp_two_colours.jef",
        include_bytes!("fixtures/embroidery_mvp_two_colours.jef"),
    ),
    (
        "embroidery_mvp_two_colours.pes",
        include_bytes!("fixtures/embroidery_mvp_two_colours.pes"),
    ),
    (
        "embroidery_mvp_two_colours.u01",
        include_bytes!("fixtures/embroidery_mvp_two_colours.u01"),
    ),
    (
        "embroidery_mvp_two_colours.vp3",
        include_bytes!("fixtures/embroidery_mvp_two_colours.vp3"),
    ),
    (
        "embroidery_mvp_two_colours.xxx",
        include_bytes!("fixtures/embroidery_mvp_two_colours.xxx"),
    ),
    (
        "embroidery_right_to_left.dst",
        include_bytes!("fixtures/embroidery_right_to_left.dst"),
    ),
    (
        "embroidery_ripple.dst",
        include_bytes!("fixtures/embroidery_ripple.dst"),
    ),
    (
        "embroidery_running.dst",
        include_bytes!("fixtures/embroidery_running.dst"),
    ),
    (
        "embroidery_satin_column_rails.dst",
        include_bytes!("fixtures/embroidery_satin_column_rails.dst"),
    ),
    (
        "embroidery_satin_column_ring.dst",
        include_bytes!("fixtures/embroidery_satin_column_ring.dst"),
    ),
    (
        "embroidery_satin_column_underlays.dst",
        include_bytes!("fixtures/embroidery_satin_column_underlays.dst"),
    ),
    (
        "embroidery_satin_column_width.dst",
        include_bytes!("fixtures/embroidery_satin_column_width.dst"),
    ),
    (
        "embroidery_satin.dst",
        include_bytes!("fixtures/embroidery_satin.dst"),
    ),
    (
        "embroidery_tatami.dst",
        include_bytes!("fixtures/embroidery_tatami.dst"),
    ),
    (
        "embroidery_tatami_end_rows.dst",
        include_bytes!("fixtures/embroidery_tatami_end_rows.dst"),
    ),
    (
        "embroidery_tatami_underlay.dst",
        include_bytes!("fixtures/embroidery_tatami_underlay.dst"),
    ),
    (
        "embroidery_travel_hole.dst",
        include_bytes!("fixtures/embroidery_travel_hole.dst"),
    ),
    (
        "embroidery_trims.dst",
        include_bytes!("fixtures/embroidery_trims.dst"),
    ),
    (
        "embroidery_zigzag.dst",
        include_bytes!("fixtures/embroidery_zigzag.dst"),
    ),
];

fn output_of(format: ImportFormat) -> OutputFormat {
    match format {
        ImportFormat::Dst => OutputFormat::Dst,
        ImportFormat::Jef => OutputFormat::Jef,
        ImportFormat::Exp => OutputFormat::Exp,
        ImportFormat::Pes => OutputFormat::Pes,
        ImportFormat::Vp3 => OutputFormat::Vp3,
        ImportFormat::Xxx => OutputFormat::Xxx,
        ImportFormat::U01 => OutputFormat::U01,
    }
}

/// The Trim over a golden was sewn with (`dst_goldens.rs`).
fn trim_over(name: &str) -> TenthMm {
    if name == "embroidery_trims.dst" {
        TenthMm::new(100)
    } else {
        TRIM_ABOVE
    }
}

/// `bytes` imported as criterion 136 makes it and written again in its own format.
pub fn reexported(name: &str, bytes: &[u8]) -> Vec<u8> {
    let format = ImportFormat::of_file_name(name).unwrap();
    let file = read(format, bytes);
    let mut stacking = 0;
    let mut names = Vec::new();
    let operations: Vec<PlanOperation> = file
        .blocks()
        .into_iter()
        .map(|block| {
            names.push(
                file.threads
                    .get(block.index)
                    .and_then(|t| t.name.clone())
                    .unwrap_or_default(),
            );
            let items = block
                .runs
                .iter()
                .map(|run| {
                    stacking += 1;
                    PlanItem {
                        outlines: vec![ItemOutline {
                            anchors: run
                                .iter()
                                .map(|&at| (file_to_page(CENTRE, at), Vec2::ZERO, Vec2::ZERO))
                                .collect(),
                            closed: false,
                        }],
                        stroke_width: Mm::new(0.3).unwrap(),
                        width_points: Vec::new(),
                        stacking,
                        guide: None,
                        centre: None,
                        sewing: ItemSewing::default(),
                        lettering: None,
                    }
                })
                .collect();
            PlanOperation {
                kind: OpKind::Manual,
                settings: EmbroiderySettings::default(),
                thread: file.block_colour(block.index),
                items,
                sewing: SewingOrder {
                    order: Order::Drawing,
                    ..SewingOrder::default()
                },
                pattern: curvyo_embroidery_core::PatternInput::default(),
            }
        })
        .collect();
    let plan = build_plan(&operations, CENTRE, DST_MAX_STITCH, trim_over(name));
    let label = name
        .trim_start_matches("embroidery_")
        .rsplit_once('.')
        .unwrap()
        .0;
    write_job(output_of(format), label, &plan, &names).unwrap()
}

/// The needle points and the colour changes of a stitch file, in order.
fn needles_and_changes(name: &str, bytes: &[u8]) -> Vec<(i32, i32, bool)> {
    let file = read(ImportFormat::of_file_name(name).unwrap(), bytes);
    file.stitches
        .iter()
        .filter(|s| matches!(s.kind, StitchKind::Normal | StitchKind::ColourChange))
        .map(|s| {
            (
                s.at.x.get(),
                s.at.y.get(),
                s.kind == StitchKind::ColourChange,
            )
        })
        .collect()
}

/// The golden sewn with Trim after Always and Never in one colour: its trims follow the rule
/// after an import (criterion 140's Proposal), so only its needle points and colour changes come
/// back (the finding of `plan.md` E12).
const OWN_TRIMS: &str = "embroidery_trims.dst";

#[test]
fn criterion_140_every_golden_reads_and_writes_back_byte_identical() {
    let mut differ = Vec::new();
    for &(name, golden) in GOLDENS {
        let again = reexported(name, golden);
        assert_eq!(
            needles_and_changes(name, &again),
            needles_and_changes(name, golden),
            "{name}"
        );
        if name != OWN_TRIMS && again != golden {
            differ.push(name);
        }
    }
    assert!(differ.is_empty(), "{differ:?}");
}

/// Criterion 139: a file cut anywhere reads what came before the cut, never more, without a
/// panic; a file of another format (but EXP, which has no header) or none gives no needle point.
#[test]
fn criterion_139_a_cut_file_reads_its_start_and_another_file_reads_nothing() {
    for &(name, golden) in GOLDENS {
        let format = ImportFormat::of_file_name(name).unwrap();
        let whole = read(format, golden);
        assert!(!whole.truncated && !whole.is_empty(), "{name}");
        let count = |r: &curvyo_embroidery_core::EmbroideryRead| {
            r.stitches
                .iter()
                .filter(|s| s.kind == StitchKind::Normal)
                .count()
        };
        for cut in (0..golden.len()).step_by(golden.len() / 97 + 1) {
            let part = read(format, &golden[..cut]);
            assert!(count(&part) <= count(&whole), "{name} cut at {cut}");
        }
    }
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="4" height="4"/></svg>"#;
    for format in ImportFormat::ALL {
        assert!(read(format, &[]).is_empty(), "{format:?}");
        // EXP has no header: any bytes read as stitches, as pyembroidery reads them.
        let other = read(format, svg);
        assert!(
            other.is_empty() || format == ImportFormat::Exp,
            "{format:?}"
        );
    }
}

/// A third-party file: its name and bytes, pyembroidery's counts and extents.
type ThirdParty = (&'static str, &'static [u8], [usize; 4], [i32; 4]);

/// Criterion 141: files Curvyo did not write, made by pyembroidery at `c16d1b46` from its own
/// test patterns (`test/pattern_for_tests.py`: `get_shift_pattern` in every format,
/// `get_fractal_pattern` as DST and PES version 6; MIT, `fixtures/embroidery_import/README.md`),
/// with the needle points, jumps, trims and colour changes pyembroidery reads from each and its
/// needle points' extents in tenths, Y up (min X, max X, min Y, max Y).
const THIRD_PARTY: &[ThirdParty] = &[
    (
        "pyembroidery_fractal.dst",
        include_bytes!("fixtures/embroidery_import/pyembroidery_fractal.dst"),
        [125, 10, 2, 3],
        [-40, 1110, -139, 987],
    ),
    (
        "pyembroidery_fractal.pes",
        include_bytes!("fixtures/embroidery_import/pyembroidery_fractal.pes"),
        [125, 5, 4, 2],
        [-40, 1110, -139, 987],
    ),
    (
        "pyembroidery_shift.dst",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.dst"),
        [80, 0, 0, 15],
        [-257, 106, -231, 131],
    ),
    (
        "pyembroidery_shift.exp",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.exp"),
        [80, 15, 0, 15],
        [-257, 106, -231, 131],
    ),
    (
        "pyembroidery_shift.jef",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.jef"),
        [80, 15, 0, 15],
        [-257, 106, -231, 131],
    ),
    (
        "pyembroidery_shift.pes",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.pes"),
        [80, 15, 15, 15],
        [-257, 106, -231, 131],
    ),
    (
        "pyembroidery_shift.u01",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.u01"),
        [80, 0, 0, 15],
        [-257, 106, -232, 131],
    ),
    (
        "pyembroidery_shift.vp3",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.vp3"),
        [80, 12, 1, 15],
        [-255, 105, -230, 130],
    ),
    (
        "pyembroidery_shift.xxx",
        include_bytes!("fixtures/embroidery_import/pyembroidery_shift.xxx"),
        [80, 0, 0, 15],
        [-257, 106, -231, 131],
    ),
];

#[test]
fn criterion_141_third_party_files_read_with_pyembroidery_s_counts_and_extents() {
    for &(name, bytes, counts, extents) in THIRD_PARTY {
        let file = read(ImportFormat::of_file_name(name).unwrap(), bytes);
        assert!(!file.truncated, "{name}");
        let count = |kind| file.stitches.iter().filter(|s| s.kind == kind).count();
        assert_eq!(
            [
                count(StitchKind::Normal),
                count(StitchKind::Jump),
                count(StitchKind::Trim),
                count(StitchKind::ColourChange)
            ],
            counts,
            "{name}: needle points, jumps, trims, colour changes"
        );
        let points: Vec<(i32, i32)> = file
            .stitches
            .iter()
            .filter(|s| s.kind == StitchKind::Normal)
            .map(|s| (s.at.x.get(), s.at.y.get()))
            .collect();
        let got = [
            points.iter().map(|p| p.0).min().unwrap(),
            points.iter().map(|p| p.0).max().unwrap(),
            points.iter().map(|p| p.1).min().unwrap(),
            points.iter().map(|p| p.1).max().unwrap(),
        ];
        for (g, w) in got.iter().zip(extents) {
            assert!((g - w).abs() <= 1, "{name}: extents {got:?} {extents:?}");
        }
    }
}
