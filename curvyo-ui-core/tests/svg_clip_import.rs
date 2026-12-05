//! SVG clip paths on import (`specs/0067-clipping` slice 3, criteria 36 to 42): a clipped element
//! becomes a clip group (a clipped `<g>` the clip group itself), its visible region equal to
//! what a browser shows; what cannot be placed is ignored without a message; and an export of
//! clip groups reads back as the same structure (criterion 21, ADR 0109 §9).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Document, DrawingNode, EllipseFrame, Point};
use curvyo_text_core::FaceStore;
use curvyo_ui_core::{ExportScope, ImportFaces, SvgExportOptions, SvgPlacement, svg_export};

fn import(bytes: &[u8]) -> Vec<DrawingNode> {
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let drawing = curvyo_ui_core::read_svg_drawing(bytes).unwrap();
    curvyo_ui_core::svg_import(&drawing, SvgPlacement::File, &fonts, u64::MAX).nodes
}

/// Every group with the clip register, top-level and nested, with its child count.
fn clip_groups(nodes: &[DrawingNode], out: &mut Vec<usize>) {
    for node in nodes {
        if let DrawingNode::Group { clip, children, .. } = node {
            if *clip {
                out.push(children.len());
            }
            clip_groups(children, out);
        }
    }
}

#[test]
fn criteria_36_to_41_the_fixture_gives_four_clip_groups_and_ignores_the_rest() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svg/clip_paths.svg"),
    )
    .unwrap();
    let nodes = import(&bytes);
    let mut found = Vec::new();
    clip_groups(&nodes, &mut found);
    // The clipped <g> is the clip group itself: its two rectangles and the clip, no extra group.
    assert_eq!(found, vec![3, 2, 2, 2], "{nodes:#?}");
}

#[test]
fn criterion_21_an_exported_clip_group_reads_back_as_the_same_structure() {
    let d = Document::new(1);
    // Pictures: a shape is written as its clipped geometry, with no clip-path (Frage 527).
    let png = curvyo_image_core::encode_png(&curvyo_image_core::WorkingImage {
        width: 2,
        height: 2,
        pixels: vec![0; 16],
        original_size: (2, 2),
        truncated: false,
        animated: false,
    })
    .unwrap();
    let ids = d
        .add_images(&[
            curvyo_document_core::NewImage {
                bytes: std::sync::Arc::from(png.clone()),
                placement: curvyo_document_core::Affine::new(100.0, 0.0, 0.0, 50.0, 10.0, 10.0),
                name: "a.png".to_owned(),
            },
            curvyo_document_core::NewImage {
                bytes: std::sync::Arc::from(png),
                placement: curvyo_document_core::Affine::new(10.0, 0.0, 0.0, 10.0, 20.0, 20.0),
                name: "b.png".to_owned(),
            },
        ])
        .unwrap();
    let (a, b) = (ids[0], ids[1]);
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(40.0, 15.0),
        Point::new(80.0, 55.0),
    ));
    d.set_clip(&[a, b, circle]).unwrap();
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let laid = d.read_objects();
    let text = curvyo_svg_core::write_svg(
        &svg_export(
            &d,
            &laid,
            &fonts,
            &ExportScope {
                selection: &[],
                active_page: 0,
            },
            SvgExportOptions::default(),
        )
        .unwrap()
        .svg,
    );
    let nodes = import(text.as_bytes());
    let mut found = Vec::new();
    clip_groups(&nodes, &mut found);
    assert_eq!(
        found,
        vec![3],
        "two pictures and the clip:\n{text}\n{nodes:#?}"
    );
}
