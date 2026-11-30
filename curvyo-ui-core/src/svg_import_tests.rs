//! `svg_import` against `specs/0024-svg-import-export` criterion 3: an import is centred on the
//! point and not scaled.
#![allow(clippy::unwrap_used)]

use super::*;
use curvyo_document_core::{RectBounds, Shape};

fn read(text: &str) -> SvgDrawing {
    curvyo_svg_core::read_svg(text.as_bytes()).unwrap()
}

#[test]
fn ac3_the_import_is_centred_on_the_point_and_not_scaled() {
    let drawing = read(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="400mm" height="400mm" viewBox="0 0 400 400">
        <rect x="200" y="200" width="40" height="20"/><circle cx="300" cy="210" r="10"/></svg>"#,
    );
    let store = curvyo_text_core::FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let import = svg_import(
        &drawing,
        SvgPlacement::CentredOn(Point::new(50.0, 40.0)),
        &fonts,
        u64::MAX,
    );
    let DrawingNode::Primitive {
        shape: Shape::Rect { bounds, .. },
        ..
    } = &import.nodes[0]
    else {
        panic!()
    };
    assert_eq!(bounds.width.as_mm(), 40.0);
    let DrawingNode::Primitive {
        shape: Shape::Ellipse { frame, .. },
        ..
    } = &import.nodes[1]
    else {
        panic!()
    };
    let left = bounds.origin.x;
    let right = frame.center.x + frame.rx.as_mm();
    assert!((f64::midpoint(left, right) - 50.0).abs() < 1e-9);
    assert!((frame.center.x - bounds.origin.x - 100.0).abs() < 1e-9);
    let RectBounds { origin, .. } = *bounds;
    assert!((origin.y + 10.0 - 40.0).abs() < 1e-9);
}
