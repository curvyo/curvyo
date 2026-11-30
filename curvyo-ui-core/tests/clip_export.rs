//! SVG export of clip groups (`specs/0067-clipping` criterion 21, ADR 0109 §8): a clip group is a
//! `<g clip-path>` around its content, unclipped and in its place, with one `<clipPath>` of the
//! clip's outline in `<defs>`; the clip is not written as an object; a nested clip group is a
//! nested `<g clip-path>`. Golden `fixtures/export_clip_group.svg`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Document, EllipseFrame, Length, NodeId, Point, RectBounds};
use curvyo_svg_core::write_svg;
use curvyo_text_core::FaceStore;
use curvyo_ui_core::{ExportScope, ImportFaces, SvgExportOptions, svg_export};

fn svg(d: &Document) -> String {
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let laid = d.read_objects();
    let outcome = svg_export(
        d,
        &laid,
        &fonts,
        &ExportScope {
            selection: &[],
            active_page: 0,
        },
        SvgExportOptions::default(),
    )
    .unwrap();
    write_svg(&outcome.svg)
}

#[allow(clippy::many_single_char_names)]
fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn document() -> Document {
    let d = Document::new(1);
    let content = rect(&d, 10.0, 10.0, 100.0, 50.0);
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(40.0, 15.0),
        Point::new(80.0, 55.0),
    ));
    let inner = d.set_clip(&[content, circle]).unwrap();
    let square = rect(&d, 50.0, 0.0, 30.0, 70.0);
    d.set_clip(&[inner, square]).unwrap();
    d
}

#[test]
fn a_clip_group_is_a_group_with_a_clip_path_and_one_clip_path_element_each() {
    let text = svg(&document());
    assert_eq!(text.matches("<clipPath").count(), 2, "{text}");
    assert_eq!(text.matches("clip-path=\"url(#clip").count(), 2, "{text}");
    assert_eq!(
        text.matches("<rect").count(),
        1,
        "the content as it is, the square clip not written:\n{text}"
    );
    assert!(
        !text.contains("<ellipse") && !text.contains("<circle"),
        "{text}"
    );
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/export_clip_group.svg");
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(&golden, &text).unwrap();
    }
    assert_eq!(text, std::fs::read_to_string(golden).unwrap());
}

/// Slice 2, criterion 30: a picture in a clip group is written as `<image>` inside the group with
/// the `clip-path`.
#[test]
fn a_clipped_picture_is_an_image_inside_the_clipped_group() {
    let d = Document::new(1);
    let png = curvyo_image_core::encode_png(&curvyo_image_core::WorkingImage {
        width: 2,
        height: 2,
        pixels: vec![0; 16],
        original_size: (2, 2),
        truncated: false,
        animated: false,
    })
    .unwrap();
    let picture = d
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(png),
            placement: curvyo_document_core::Affine::new(40.0, 0.0, 0.0, 20.0, 10.0, 10.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(15.0, 10.0),
        Point::new(35.0, 30.0),
    ));
    d.set_clip(&[picture, circle]).unwrap();
    let text = svg(&d);
    let group = text
        .find("clip-path=\"url(#clip-")
        .expect("a clipped group");
    let image = text.find("<image").expect("the picture");
    assert!(
        image > group,
        "the image is inside the clipped group:\n{text}"
    );
    assert_eq!(text.matches("<clipPath").count(), 1);
}
