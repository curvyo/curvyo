//! Independent tester tests for `specs/0180-dash-corners` slice 2 (export), criteria 15 to 18 as
//! amended on 2026-12-14. Written from the specification before the implementation was read; only
//! the public names of the export, the importer and the style model were looked up.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    missing_docs
)]

use std::sync::Arc;

use curvyo_document_core::{
    AnchorId, Angle, CornerRadii, DashPattern, Document, DocumentSize, DrawingNode, DrawingPage,
    DrawingPageFrame, DrawingRegisters, Length, NodeId, Point, RectBounds, Shape, Style,
};
use curvyo_text_core::FaceStore;
use curvyo_ui_core::{
    ExportScope, ImportFaces, SvgExportOptions, SvgExportOutcome, SvgPlacement, svg_export,
    svg_import,
};

/// A 60 x 40 mm rounded rectangle, radius 8 mm, stroked 1 mm wide with the pattern `6 4`
/// (1 mm width, so the pattern in mm and in width multiples are the same numbers).
fn fitted_rounded_rect(dash_fit: bool) -> DrawingNode {
    let mut style = Style::default();
    style.stroke.enabled = true;
    style.stroke.width = Length::from_mm(1.0);
    style.stroke.dash = DashPattern::new(vec![6.0, 4.0]).unwrap();
    style.stroke.dash_fit = dash_fit;
    style.fill.enabled = false;
    DrawingNode::Primitive {
        registers: DrawingRegisters {
            name: Some("rr".to_owned()),
            ..DrawingRegisters::default()
        },
        shape: Shape::Rect {
            bounds: RectBounds {
                origin: Point::new(10.0, 10.0),
                width: Length::from_mm(60.0),
                height: Length::from_mm(40.0),
            },
            corner_radii: CornerRadii::uniform(Length::from_mm(8.0)),
        },
        rotation: Angle::from_radians(0.0),
        style,
    }
}

fn layer(name: &str, children: Vec<DrawingNode>) -> DrawingNode {
    DrawingNode::Group {
        registers: DrawingRegisters {
            name: Some(name.to_owned()),
            ..DrawingRegisters::default()
        },
        layer: true,
        clip: false,
        children,
    }
}

fn document(nodes: &[DrawingNode]) -> Document {
    let ids: Vec<AnchorId> = (0..DrawingNode::anchor_count(nodes) as u64)
        .map(|n| AnchorId::new(9, n))
        .collect();
    let page = DrawingPage {
        size: DocumentSize::from_mm(210.0, 297.0),
        display_unit: None,
        background: None,
        pages: Vec::<DrawingPageFrame>::new(),
    };
    Document::from_drawing(3, &page, nodes, &ids, &[] as &[Arc<[u8]>]).unwrap()
}

fn export(document: &Document, options: SvgExportOptions) -> (SvgExportOutcome, String) {
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let laid = document.read_objects();
    let selection: &[NodeId] = &[];
    let outcome = svg_export(
        document,
        &laid,
        &fonts,
        &ExportScope {
            selection,
            active_page: 0,
        },
        options,
    )
    .unwrap();
    let text = curvyo_svg_core::write_svg(&outcome.svg);
    (outcome, text)
}

fn import(text: &[u8]) -> Vec<DrawingNode> {
    let drawing = curvyo_svg_core::read_svg(text).unwrap();
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    svg_import(&drawing, SvgPlacement::File, &fonts, u64::MAX).nodes
}

/// Every element of the written text (the text between `<` and the next `>`).
fn elements(text: &str) -> Vec<&str> {
    text.split('<').skip(1).collect()
}

/// The styles of every imported node, depth first.
fn styles(nodes: &[DrawingNode], out: &mut Vec<Style>) {
    for node in nodes {
        match node {
            DrawingNode::Group { children, .. } => styles(children, out),
            DrawingNode::Primitive { style, .. } | DrawingNode::Path { style, .. } => {
                out.push(style.clone());
            }
            _ => {}
        }
    }
}

fn dashed_styles(nodes: &[DrawingNode]) -> Vec<Style> {
    let mut all = Vec::new();
    styles(nodes, &mut all);
    all.into_iter()
        .filter(|s| s.stroke.enabled && !s.stroke.dash.is_solid())
        .collect()
}

/// Parses the numbers of the `stroke-dasharray` of an element (commas or spaces).
fn dasharray(element: &str) -> Option<Vec<f64>> {
    let at = element.find("stroke-dasharray=\"")?;
    let rest = &element[at + "stroke-dasharray=\"".len()..];
    let value = &rest[..rest.find('"')?];
    Some(
        value
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<f64>().unwrap())
            .collect(),
    )
}

fn assert_close_list(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() < 1e-9, "{actual:?} vs {expected:?}");
    }
}

// ---------------------------------------------------------------------------
// Criterion 15: the plain dasharray and the Curvyo attribute, or closed dash shapes
// ---------------------------------------------------------------------------

/// Criterion 15 (Frage 565 A, default): a fitted dashed rounded rectangle, with Strokes as paths
/// OFF, is written with the maker's plain dasharray and `curvyo:dash-fit="1"`.
#[test]
fn c15_fitted_dash_writes_plain_dasharray_and_attribute() {
    let doc = document(&[layer("Cut", vec![fitted_rounded_rect(true)])]);
    let (_, text) = export(&doc, SvgExportOptions::default());
    let carrying: Vec<&str> = elements(&text)
        .into_iter()
        .filter(|e| e.contains("curvyo:dash-fit=\"1\""))
        .collect();
    assert_eq!(
        carrying.len(),
        1,
        "one element carries the attribute: {text}"
    );
    let dashes = dasharray(carrying[0]).unwrap_or_else(|| panic!("no dasharray: {text}"));
    assert_close_list(&dashes, &[6.0, 4.0]);
}

/// Criterion 15: a stroke with the switch OFF writes no attribute (and still its plain pattern).
#[test]
fn c15_switch_off_writes_no_attribute() {
    let doc = document(&[layer("Cut", vec![fitted_rounded_rect(false)])]);
    let (_, text) = export(&doc, SvgExportOptions::default());
    assert!(!text.contains("curvyo:dash-fit"), "{text}");
}

/// Criterion 15: a solid stroke with the switch ON writes no attribute.
#[test]
fn c15_solid_stroke_writes_no_attribute() {
    let mut node = fitted_rounded_rect(true);
    if let DrawingNode::Primitive { style, .. } = &mut node {
        style.stroke.dash = DashPattern::solid();
    }
    let doc = document(&[layer("Cut", vec![node])]);
    let (_, text) = export(&doc, SvgExportOptions::default());
    assert!(!text.contains("curvyo:dash-fit"), "{text}");
    assert!(!text.contains("stroke-dasharray"), "{text}");
}

/// Criterion 15 (Strokes as paths ON): the dashes are closed filled shapes, many of them, and
/// the output has neither a dasharray nor the attribute.
#[test]
fn c15_strokes_as_paths_writes_closed_dash_shapes_and_no_attribute() {
    let doc = document(&[layer("Cut", vec![fitted_rounded_rect(true)])]);
    let options = SvgExportOptions {
        strokes_as_paths: true,
        ..SvgExportOptions::default()
    };
    let (_, text) = export(&doc, options);
    assert!(!text.contains("stroke-dasharray"), "{text}");
    assert!(!text.contains("curvyo:dash-fit"), "{text}");
    // Perimeter of 60 x 40 with radius 8 is about 186 mm; a 10 mm period gives about 18 dashes.
    let closed_shapes = text.matches('Z').count() + text.matches('z').count();
    assert!(
        closed_shapes >= 10,
        "dash shapes are closed and many: {closed_shapes} in {text}"
    );
}

/// Criterion 15: a fill part of a split object never carries the attribute. The object has a
/// fill and a fitted dashed stroke; every element that carries the attribute also carries a
/// stroke-dasharray, and no element with the attribute is a fill-only element.
#[test]
fn c15_fill_part_never_carries_the_attribute() {
    let mut node = fitted_rounded_rect(true);
    if let DrawingNode::Primitive { style, .. } = &mut node {
        style.fill.enabled = true;
    }
    let doc = document(&[layer("Cut", vec![node])]);
    for strokes_as_paths in [false, true] {
        let options = SvgExportOptions {
            strokes_as_paths,
            ..SvgExportOptions::default()
        };
        let (_, text) = export(&doc, options);
        for element in elements(&text) {
            if element.contains("curvyo:dash-fit") {
                assert!(
                    element.contains("stroke-dasharray"),
                    "fill part carries the attribute: {element}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Criterion 16: read back
// ---------------------------------------------------------------------------

/// Criterion 16: a Curvyo-written file reads the fitted stroke back with the switch ON.
#[test]
fn c16_round_trip_reads_fit_on() {
    let doc = document(&[layer("Cut", vec![fitted_rounded_rect(true)])]);
    let (_, text) = export(&doc, SvgExportOptions::default());
    assert!(text.contains("curvyo:format=\"1\""), "{text}");
    let back = import(text.as_bytes());
    let dashed = dashed_styles(&back);
    assert!(!dashed.is_empty(), "the dashed stroke comes back: {text}");
    assert!(
        dashed.iter().all(|s| s.stroke.dash_fit),
        "fit is ON again for the stroke"
    );
}

/// Criterion 16: a foreign SVG with only `stroke-dasharray` reads with the switch OFF.
#[test]
fn c16_foreign_svg_with_dasharray_reads_fit_off() {
    let text = r#"<svg xmlns="http://www.w3.org/2000/svg" width="210mm" height="297mm" viewBox="0 0 210 297"><rect x="10" y="10" width="60" height="40" rx="8" fill="none" stroke="black" stroke-width="1" stroke-dasharray="6 4"/></svg>"#;
    let back = import(text.as_bytes());
    let dashed = dashed_styles(&back);
    assert!(!dashed.is_empty(), "the foreign dash is read");
    assert!(dashed.iter().all(|s| !s.stroke.dash_fit), "fit is OFF");
}

/// Criterion 16: the attribute is read only when the root says `curvyo:format="1"`. A foreign
/// root (no `curvyo:format`) with the attribute `1` reads OFF.
#[test]
fn c16_attribute_without_curvyo_root_reads_fit_off() {
    let text = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:curvyo="urn:curvyo" width="210mm" height="297mm" viewBox="0 0 210 297"><rect x="10" y="10" width="60" height="40" fill="none" stroke="black" stroke-width="1" stroke-dasharray="6 4" curvyo:dash-fit="1"/></svg>"#;
    let back = import(text.as_bytes());
    let dashed = dashed_styles(&back);
    assert_ne!(dashed.len(), 0, "the stroke is read");
    assert!(dashed.iter().all(|s| !s.stroke.dash_fit));
}

/// Criterion 16 (agreement rule): with the root `curvyo:format="1"`, an attribute that is missing,
/// `0`, `true` or any value other than `1` reads OFF.
#[test]
fn c16_missing_or_other_attribute_values_read_fit_off() {
    for attr in ["", " curvyo:dash-fit=\"0\"", " curvyo:dash-fit=\"true\""] {
        let text = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:curvyo="urn:curvyo" curvyo:format="1" width="210mm" height="297mm" viewBox="0 0 210 297"><rect x="10" y="10" width="60" height="40" fill="none" stroke="black" stroke-width="1" stroke-dasharray="6 4"{attr}/></svg>"#
        );
        let back = import(text.as_bytes());
        let dashed = dashed_styles(&back);
        assert!(!dashed.is_empty(), "{attr}");
        assert!(dashed.iter().all(|s| !s.stroke.dash_fit), "{attr}: fit OFF");
    }
}

/// Criterion 16 (agreement rule): an attribute `1` on an element with no stroke or no
/// dasharray does nothing: no dashed stroke comes out of it, and no style is dash-fit-dashed.
#[test]
fn c16_attribute_on_element_without_stroke_or_dasharray_does_nothing() {
    let no_stroke = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:curvyo="urn:curvyo" curvyo:format="1" width="210mm" height="297mm" viewBox="0 0 210 297"><rect x="10" y="10" width="60" height="40" fill="black" stroke-dasharray="6 4" curvyo:dash-fit="1"/></svg>"#;
    let back = import(no_stroke.as_bytes());
    assert!(
        dashed_styles(&back).is_empty(),
        "no stroke: the attribute does nothing"
    );

    let no_dasharray = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:curvyo="urn:curvyo" curvyo:format="1" width="210mm" height="297mm" viewBox="0 0 210 297"><rect x="10" y="10" width="60" height="40" fill="none" stroke="black" stroke-width="1" curvyo:dash-fit="1"/></svg>"#;
    let back = import(no_dasharray.as_bytes());
    let mut all = Vec::new();
    styles(&back, &mut all);
    assert!(
        all.iter().all(|s| s.stroke.dash.is_solid()),
        "no dasharray: the stroke stays solid"
    );
}

// ---------------------------------------------------------------------------
// Criterion 17: Frage 565 B and C are not built; the default A is the only behaviour.
// ---------------------------------------------------------------------------
// Not testable here: criterion 17 describes the other answers only, and with the default A
// nothing is built for it. Criterion 15 (plain dasharray with the attribute) is the A behaviour.

// ---------------------------------------------------------------------------
// Criterion 18: the style key, written only as false
// ---------------------------------------------------------------------------

/// Criterion 18: the stroke style writes `dash_fit` only when OFF; ON is absent from the JSON.
#[test]
fn c18_dash_fit_is_written_only_when_off() {
    let mut stroke = fitted_rounded_rect(true);
    let on_json = match &stroke {
        DrawingNode::Primitive { style, .. } => serde_json::to_string(&style.stroke).unwrap(),
        _ => unreachable!(),
    };
    assert!(!on_json.contains("dash_fit"), "{on_json}");

    if let DrawingNode::Primitive { style, .. } = &mut stroke {
        style.stroke.dash_fit = false;
    }
    let off_json = match &stroke {
        DrawingNode::Primitive { style, .. } => serde_json::to_string(&style.stroke).unwrap(),
        _ => unreachable!(),
    };
    assert!(off_json.contains("\"dash_fit\":false"), "{off_json}");
}

/// Criterion 18: an older stroke (no `dash_fit` key) reads ON; a damaged value reads ON.
#[test]
fn c18_absent_or_damaged_dash_fit_reads_on() {
    let on_json = match fitted_rounded_rect(true) {
        DrawingNode::Primitive { style, .. } => serde_json::to_value(&style.stroke).unwrap(),
        _ => unreachable!(),
    };
    let mut obj = on_json.as_object().unwrap().clone();
    obj.remove("dash_fit");
    let older: curvyo_document_core::Stroke =
        serde_json::from_value(serde_json::Value::Object(obj.clone())).unwrap();
    assert!(older.dash_fit, "absent key reads ON");

    obj.insert("dash_fit".to_owned(), serde_json::json!("garbage"));
    let damaged: Result<curvyo_document_core::Stroke, _> =
        serde_json::from_value(serde_json::Value::Object(obj));
    match damaged {
        Ok(stroke) => assert!(stroke.dash_fit, "a damaged value reads ON"),
        Err(error) => panic!("a damaged dash_fit value must not fail the stroke: {error}"),
    }
}
