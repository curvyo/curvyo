//! A document moved through placements exports byte for byte what the same moves written into
//! every anchor export (`specs/0176-performance-interaction` criterion 7, ADR s5nn Decision 2):
//! SVG, the G-code of a laser page and the DXF of a `ScanNCut` plotter page.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Document, NewAnchor, NewOperation, NodeId, Page, Point, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{Session, SvgExportResult};
use curvyo_ui_core::SvgExportOptions;

const LASER: &str = "curvyo.laser";
const PLOTTER: &str = "curvyo.cutter";

/// The page of the manufacturing of `process`, and that manufacturing.
fn output_page(d: &Document, process: &str) -> (Page, NodeId) {
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == process)
        .unwrap();
    (m.page.unwrap(), m.id)
}

/// A ring of 12 smooth-ish nodes and a two-outline compound path at `page`, both in a Cut.
fn paths_on(d: &Document, page: &Page, m: NodeId, first: u64) -> Vec<NodeId> {
    let o = page.origin;
    let ring: Vec<_> = (0..12_u64)
        .map(|n| {
            let angle = std::f64::consts::TAU * n as f64 / 12.0;
            NewAnchor {
                handle_out: Vec2::new(-libm::sin(angle), libm::cos(angle)),
                handle_in: Vec2::new(libm::sin(angle), -libm::cos(angle)),
                ..NewAnchor::corner(
                    AnchorId::new(1, first + n),
                    Point::new(
                        o.x + 30.0 + 10.0 * libm::cos(angle),
                        o.y + 30.0 + 10.0 * libm::sin(angle),
                    ),
                )
            }
        })
        .collect();
    let a = d.create_path(&ring, true);
    let square = |k: u64, x: f64| -> (Vec<NewAnchor>, bool) {
        let corners = [(0.0, 0.0), (8.0, 0.0), (8.0, 8.0), (0.0, 8.0)];
        let anchors = corners
            .iter()
            .zip(0..)
            .map(|(&(dx, dy), j)| {
                NewAnchor::corner(
                    AnchorId::new(1, k + j),
                    Point::new(o.x + x + dx, o.y + 60.0 + dy),
                )
            })
            .collect();
        (anchors, true)
    };
    let b0 = d.create_path(&square(first + 20, 20.0).0, true);
    let b1 = d.create_path(&square(first + 30, 40.0).0, true);
    let b = d
        .replace_with_path(
            &[b0, b1],
            b0,
            &[square(first + 40, 20.0), square(first + 50, 40.0)],
            "combine_paths",
        )
        .unwrap();
    let kind = NewOperation {
        kind: "cut",
        name: "Cut",
        settings: None,
    };
    d.add_operation(m, &kind, 0, &[vec![a], vec![b]]).unwrap();
    vec![a, b]
}

/// A drawing with a laser page and a `ScanNCut` page, each holding a ring and a compound path.
fn project() -> Vec<u8> {
    let mut s = Session::open(1, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.add_page_of_kind(LASER, None).unwrap();
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(curvyo_cutter_core::BROTHER_SCANNCUT_SDX.id));
    let d = unpack(1, &s.pack("0.1.0").unwrap()).unwrap();
    let (laser, lm) = output_page(&d, LASER);
    let (plotter, pm) = output_page(&d, PLOTTER);
    paths_on(&d, &laser, lm, 1000);
    paths_on(&d, &plotter, pm, 2000);
    pack(&d, "0.1.0").unwrap()
}

/// Every export of `bytes` after two moves of every path by dyadic offsets, written through the
/// placement (`place`) or into every anchor.
fn exports(bytes: &[u8], place: bool) -> Vec<Vec<u8>> {
    let d = unpack(1, bytes).unwrap();
    let ids: Vec<NodeId> = d
        .object_ids()
        .into_iter()
        .filter(|&id| d.path(id).is_some())
        .collect();
    for offset in [Vec2::new(1.5, -0.25), Vec2::new(-0.75, 2.0)] {
        if place {
            d.translate_objects(&ids, offset).unwrap();
        } else {
            let moves: Vec<_> = ids
                .iter()
                .flat_map(|&id| {
                    d.path(id)
                        .unwrap()
                        .all_anchors()
                        .map(|a| (id, a.id, a.point.translated(offset)))
                        .collect::<Vec<_>>()
                })
                .collect();
            d.move_anchors(&moves).unwrap();
        }
    }
    let (laser, _) = output_page(&d, LASER);
    let (plotter, _) = output_page(&d, PLOTTER);
    let mut s = Session::open(3, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    let mut out = Vec::new();
    for page in [&laser, &plotter] {
        assert!(s.activate_page(&page.id));
        out.push(s.export_job("Untitled.curvyo").unwrap().bytes);
    }
    let SvgExportResult::Written { text, .. } = s.export_svg(SvgExportOptions::default()) else {
        panic!("the SVG is written");
    };
    out.push(text.into_bytes());
    out
}

#[test]
fn svg_gcode_and_dxf_are_byte_equal_whichever_way_the_move_was_stored() {
    let bytes = project();
    let placed = exports(&bytes, true);
    let anchored = exports(&bytes, false);
    assert!(
        String::from_utf8_lossy(&placed[1]).contains("ENTITIES"),
        "a DXF"
    );
    for (name, (p, a)) in ["G-code", "DXF", "SVG"]
        .iter()
        .zip(placed.iter().zip(&anchored))
    {
        assert!(!p.is_empty(), "{name} is written");
        assert!(p == a, "{name} is byte-equal");
    }
}
