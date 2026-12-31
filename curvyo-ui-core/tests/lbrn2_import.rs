//! A `LightBurn` project as document content (`specs/0179-lbrn2-import` criteria 2 to 9, 11, 12,
//! 14, 19 and 24): the hand-written fixtures of `curvyo-laser-core` mapped and compared with
//! their golden documents (`CURVYO_BLESS=1` rewrites them), plus one focused test per criterion.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{DrawingNode, FontKind, Length, Shape, TextAlign, Vec2};
use curvyo_laser_core::FeedRate;
use curvyo_laser_core::lbrn2::{LbrnError, LbrnFault, read_lbrn2};
use curvyo_text_core::FaceStore;
use curvyo_ui_core::{
    FontBlock, ImportFaces, Lbrn2Import, Lbrn2Machine, ListedFace, lbrn2_faces_needed,
    lbrn2_import, lbrn2_refusal_text, shift_nodes,
};
use serde_json::{Value, json};

const VERTEX_TOLERANCE_MM: f64 = 0.01;
const MATRIX_TOLERANCE: f64 = 1e-9;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        root()
            .join("curvyo-laser-core/tests/fixtures/lbrn2")
            .join(name),
    )
    .unwrap()
}

/// The included sans, Regular and Bold, both loaded.
fn faces() -> (FaceStore, Vec<ListedFace>) {
    let mut store = FaceStore::new();
    let listed = ["Regular", "Bold"]
        .into_iter()
        .map(|style| {
            let bytes = std::fs::read(root().join(format!(
                "frontend/public/fonts/source-sans-3/SourceSans3-{style}.otf"
            )))
            .unwrap();
            ListedFace {
                block: FontBlock::Included,
                family: "Source Sans 3".to_owned(),
                style: style.to_owned(),
                host_id: format!("sans-{style}"),
                index: 0,
                key: Some(store.add(bytes, 0).unwrap()),
                kind: FontKind::Outline,
            }
        })
        .collect();
    (store, listed)
}

const MACHINE: Lbrn2Machine = Lbrn2Machine {
    max_feed: FeedRate::DEFAULT,
    work_area: [Length::from_mm(400.0), Length::from_mm(300.0)],
};

fn import_bytes(bytes: &[u8]) -> Lbrn2Import {
    let project = read_lbrn2(bytes).unwrap();
    let (store, listed) = faces();
    let substitute = listed[0].key;
    let fonts = ImportFaces {
        faces: &listed,
        store: &store,
        substitute,
    };
    lbrn2_import(&project, &fonts, MACHINE)
}

fn import(name: &str) -> Lbrn2Import {
    import_bytes(&fixture(name))
}

fn leaves(nodes: &[DrawingNode]) -> Vec<&DrawingNode> {
    nodes
        .iter()
        .flat_map(|n| match n {
            DrawingNode::Group { children, .. } => leaves(children),
            other => vec![other],
        })
        .collect()
}

fn vertices(node: &DrawingNode) -> Vec<Vec<(f64, f64)>> {
    let DrawingNode::Path { outlines, .. } = node else {
        panic!("{node:?}");
    };
    outlines
        .iter()
        .map(|o| o.anchors.iter().map(|a| (a.point.x, a.point.y)).collect())
        .collect()
}

fn assert_vertices(actual: &[Vec<(f64, f64)>], expected: &[&[(f64, f64)]]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!(a.len(), e.len(), "{actual:?}");
        for (p, q) in a.iter().zip(*e) {
            assert!(
                (p.0 - q.0).abs() <= VERTEX_TOLERANCE_MM
                    && (p.1 - q.1).abs() <= VERTEX_TOLERANCE_MM,
                "{actual:?} != {expected:?}"
            );
        }
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= MATRIX_TOLERANCE
}

/// The golden form of an import: page, content, operations and report.
fn golden_value(import: &Lbrn2Import) -> Value {
    let operations: Vec<Value> = import
        .operations
        .iter()
        .map(|o| {
            json!({
                "name": o.operation.name,
                "kind": o.operation.kind.map(curvyo_laser_core::operations::OperationKind::as_str),
                "settings": o.operation.settings.to_value(),
                "output": o.operation.output,
                "leaves": o.leaves,
            })
        })
        .collect();
    json!({
        "page": [import.page[0].as_mm(), import.page[1].as_mm()],
        "nodes": import.nodes,
        "operations": operations,
        "report": import.report,
    })
}

/// Equal JSON, numbers within 1e-6.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() <= 1e-6
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn every_fixture_matches_its_golden_document() {
    for name in [
        "rect",
        "ellipse",
        "bezier_path",
        "nested_groups",
        "mirrored",
        "text_fonts",
        "two_layers",
        "layer_modes",
        "unknown_elements",
    ] {
        let actual = golden_value(&import(&format!("{name}.lbrn2")));
        let path = root().join(format!("curvyo-ui-core/tests/fixtures/lbrn2/{name}.json"));
        if std::env::var("CURVYO_BLESS").is_ok() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
        }
        let expected: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(same(&actual, &expected), "{name}: {actual:#}");
    }
}

#[test]
fn criterion_2_the_page_is_the_work_area_and_shapes_keep_file_coordinates() {
    let import = import("rect.lbrn2");
    assert_eq!(
        import.page,
        [Length::from_mm(400.0), Length::from_mm(300.0)]
    );
    let [
        DrawingNode::Primitive {
            shape: Shape::Rect { bounds, .. },
            ..
        },
    ] = import.nodes.as_slice()
    else {
        panic!("{:?}", import.nodes);
    };
    // File (50, 30) from the bottom left is page (50, 270) from the top left.
    assert!(
        close(bounds.origin.x, 30.0) && close(bounds.origin.y, 260.0),
        "{bounds:?}"
    );
}

#[test]
fn criterion_3_rect_and_ellipse_stay_primitives_with_radius_and_turn() {
    let rect = import("rect.lbrn2");
    let [
        DrawingNode::Primitive {
            shape: Shape::Rect { corner_radii, .. },
            ..
        },
    ] = rect.nodes.as_slice()
    else {
        panic!("{:?}", rect.nodes);
    };
    assert_eq!(corner_radii.tl, Length::from_mm(3.0));
    let ellipse = import("ellipse.lbrn2");
    let [
        DrawingNode::Primitive {
            shape: Shape::Ellipse { frame, .. },
            rotation,
            ..
        },
    ] = ellipse.nodes.as_slice()
    else {
        panic!("{:?}", ellipse.nodes);
    };
    assert!(close(frame.rx.as_mm(), 15.0) && close(frame.ry.as_mm(), 10.0));
    // A turn of 30° counter-clockwise with y up is 30° the other way with y down.
    assert!(close(
        rotation.as_radians(),
        (-30f64) * (core::f64::consts::PI / 180.0)
    ));
}

#[test]
fn criterion_4_a_path_keeps_its_lines_cubics_and_contours_within_a_hundredth() {
    let import = import("bezier_path.lbrn2");
    let [path] = import.nodes.as_slice() else {
        panic!("{:?}", import.nodes);
    };
    assert_vertices(
        &vertices(path),
        &[
            &[(10.0, 90.0), (30.0, 90.0), (30.0, 70.0)],
            &[(60.0, 90.0), (70.0, 80.0), (80.0, 90.0)],
        ],
    );
    let DrawingNode::Path { outlines, .. } = path else {
        unreachable!()
    };
    assert!(outlines[0].closed && !outlines[1].closed);
    // The cubic leaves (30, 90) toward the file's (40, 20) and enters (30, 70) from (20, 60).
    let (from, to) = (outlines[0].anchors[1], outlines[0].anchors[2]);
    assert!(close(from.handle_out.x, 10.0) && close(from.handle_out.y, -10.0));
    assert!(close(to.handle_in.x, -10.0) && close(to.handle_in.y, -10.0));
}

#[test]
fn criterion_5_nested_groups_keep_order_and_the_product_of_their_matrices() {
    let import = import("nested_groups.lbrn2");
    let [
        DrawingNode::Group { children, .. },
        DrawingNode::Path { .. },
    ] = import.nodes.as_slice()
    else {
        panic!("{:?}", import.nodes);
    };
    let [DrawingNode::Group { children, .. }] = children.as_slice() else {
        panic!("{children:?}");
    };
    let [
        DrawingNode::Primitive {
            shape: Shape::Rect { bounds, .. },
            rotation,
            ..
        },
        DrawingNode::Primitive {
            shape: Shape::Ellipse { frame, .. },
            ..
        },
    ] = children.as_slice()
    else {
        panic!("{children:?}");
    };
    // The rectangle's centre (10, 0) turned and doubled is (0, 20), moved (100, 70), page y 130.
    let centre = (
        bounds.origin.x + bounds.width.as_mm() / 2.0,
        bounds.origin.y + bounds.height.as_mm() / 2.0,
    );
    assert!(
        close(centre.0, 100.0) && close(centre.1, 130.0),
        "{centre:?}"
    );
    assert!(close(bounds.width.as_mm(), 12.0) && close(bounds.height.as_mm(), 8.0));
    assert!(close(
        rotation.as_radians().abs(),
        std::f64::consts::FRAC_PI_2
    ));
    assert!(close(frame.center.x, 100.0) && close(frame.center.y, 150.0));
    assert!(close(frame.rx.as_mm(), 4.0));
}

#[test]
fn criterion_6_a_mirror_and_a_skew_are_drawn_never_dropped() {
    let import = import("mirrored.lbrn2");
    let [triangle, rect, ellipse] = import.nodes.as_slice() else {
        panic!("{:?}", import.nodes);
    };
    // Mirrored about x = 50: (10, 10), (40, 10), (10, 50) become (90, 10), (60, 10), (90, 50).
    assert_vertices(
        &vertices(triangle),
        &[&[(90.0, 90.0), (60.0, 90.0), (90.0, 50.0)]],
    );
    assert!(matches!(
        rect,
        DrawingNode::Primitive {
            shape: Shape::Rect { .. },
            ..
        }
    ));
    // The skew makes the ellipse a path through the skewed extremes.
    let outline = &vertices(ellipse)[0];
    let expected = [(110.0, 30.0), (102.5, 25.0), (90.0, 30.0), (97.5, 35.0)];
    for q in expected {
        assert!(
            outline
                .iter()
                .any(|p| (p.0 - q.0).abs() <= VERTEX_TOLERANCE_MM
                    && (p.1 - q.1).abs() <= VERTEX_TOLERANCE_MM),
            "{q:?} not in {outline:?}"
        );
    }
}

#[test]
fn criterion_7_a_text_in_an_installed_face_stays_editable() {
    let import = import("text_fonts.lbrn2");
    let DrawingNode::Text { text, .. } = &import.nodes[0] else {
        panic!("{:?}", import.nodes[0]);
    };
    assert_eq!(text.string, "Hello\nWorld");
    assert_eq!(
        (text.font.family.as_str(), text.font.style.as_str()),
        ("Source Sans 3", "Bold")
    );
    assert_eq!(text.size, Length::from_mm(10.0));
    assert_eq!(text.layout.align, TextAlign::Centre);
    let expected = [1.0, 0.0, 0.0, 1.0, 50.0, 50.0];
    let entries = text.placement.to_array();
    assert!(
        entries.iter().zip(expected).all(|(v, w)| close(*v, w)),
        "{entries:?}"
    );
}

#[test]
fn criterion_8_an_unknown_face_is_the_backup_outline_or_the_included_sans() {
    let import = import("text_fonts.lbrn2");
    assert_vertices(
        &vertices(&import.nodes[1]),
        &[&[
            (100.0, 150.0),
            (102.0, 150.0),
            (102.0, 142.0),
            (100.0, 142.0),
        ]],
    );
    let DrawingNode::Text { text, .. } = &import.nodes[2] else {
        panic!("{:?}", import.nodes[2]);
    };
    assert_eq!(
        (text.font.family.as_str(), text.font.style.as_str()),
        ("Source Sans 3", "Regular")
    );
    assert_eq!(
        import.report[..2],
        [
            "Font Unknown Rounded not found, text kept as paths.".to_owned(),
            "Font Missing Sans not found, used Source Sans 3.".to_owned(),
        ]
    );
}

#[test]
fn phase_one_asks_for_the_substitute_only_for_a_text_without_backup() {
    let project = read_lbrn2(&fixture("text_fonts.lbrn2")).unwrap();
    let (_, mut listed) = faces();
    let needs = lbrn2_faces_needed(&project, &listed);
    assert!(needs.load.is_empty() && needs.substitute);
    listed[1].key = None;
    assert_eq!(lbrn2_faces_needed(&project, &listed).load, [1]);
}

#[test]
fn criterion_9_a_leaf_takes_its_layer_colour_as_stroke_and_a_fill_layer_fills() {
    let import = import("two_layers.lbrn2");
    let styles: Vec<_> = leaves(&import.nodes)
        .into_iter()
        .map(|n| match n {
            DrawingNode::Primitive { style, .. } => style.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    let blue = curvyo_document_core::Color { r: 0, g: 0, b: 255 };
    assert!(styles[0].stroke.enabled && styles[0].stroke.color == blue);
    assert!(styles[0].fill.enabled && styles[0].fill.color == blue);
    assert!(styles[1].stroke.enabled && !styles[1].fill.enabled);
}

#[test]
fn criterion_11_shapes_outside_the_work_area_are_kept_where_they_are() {
    let xml = "<LightBurnProject><WorkArea W=\"100\" H=\"100\"/>\
        <Shape Type=\"Ellipse\" CutIndex=\"0\" Rx=\"5\" Ry=\"5\"><XForm>1 0 0 1 500 -40</XForm></Shape>\
        </LightBurnProject>";
    let import = import_bytes(xml.as_bytes());
    let [
        DrawingNode::Primitive {
            shape: Shape::Ellipse { frame, .. },
            ..
        },
    ] = import.nodes.as_slice()
    else {
        panic!("{:?}", import.nodes);
    };
    assert!(close(frame.center.x, 500.0) && close(frame.center.y, 140.0));
}

#[test]
fn criterion_12_one_line_names_the_skipped_kinds_and_counts() {
    let import = import("unknown_elements.lbrn2");
    assert_eq!(
        import.report,
        ["Skipped: 1 tab set, 1 array, 1 barcode, 2 images, 2 unknown elements."]
    );
    assert_eq!(import.leaves, 1);
}

#[test]
fn criterion_13_refusals_name_the_file_the_fault_and_the_line() {
    let damaged = LbrnError::Damaged {
        line: 214,
        fault: LbrnFault::InvalidXml,
    };
    assert_eq!(
        lbrn2_refusal_text("job.lbrn2", &damaged),
        "job.lbrn2 is damaged at line 214: the XML is not valid. Nothing was changed."
    );
    assert_eq!(
        lbrn2_refusal_text("job.lbrn2", &LbrnError::NotLightBurn),
        "job.lbrn2 is not a LightBurn project. Nothing was changed."
    );
}

#[test]
fn criterion_14_one_operation_per_used_layer_in_index_order_with_its_leaves() {
    let import = import("two_layers.lbrn2");
    let summary: Vec<(&str, &[usize])> = import
        .operations
        .iter()
        .map(|o| (o.operation.name.as_str(), o.leaves.as_slice()))
        .collect();
    assert_eq!(summary, [("C00", &[1][..]), ("C01", &[0][..])]);
}

#[test]
fn criterion_15_16_offset_fill_min_power_and_clamps_are_reported() {
    let import = import("layer_modes.lbrn2");
    assert_eq!(
        import.report,
        [
            "Offset Fill read as Fill: C04.",
            "Min power dropped on 1 layer.",
            "Speed or power limited to the machine on 1 layer.",
        ]
    );
}

#[test]
fn criterion_19_a_different_work_area_is_reported_and_a_clean_import_says_nothing() {
    assert_eq!(
        import("two_layers.lbrn2").report,
        Vec::<String>::new(),
        "the file's 400 x 300 mm is the machine's"
    );
    let report = import("nested_groups.lbrn2").report;
    assert_eq!(
        report,
        ["Work area differs: file 300 x 200 mm, machine 400 x 300 mm."]
    );
}

#[test]
fn shifting_moves_every_kind_onto_the_page() {
    let mut nodes = import("text_fonts.lbrn2").nodes;
    let before = vertices(&nodes[1]);
    shift_nodes(&mut nodes, Vec2::new(1000.0, 5.0));
    assert!(close(vertices(&nodes[1])[0][0].0, before[0][0].0 + 1000.0));
    let DrawingNode::Text { text, .. } = &nodes[0] else {
        panic!()
    };
    assert!(close(text.placement.e, 1050.0) && close(text.placement.f, 55.0));
}
