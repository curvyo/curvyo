//! The `.lbrn2` reader against the hand-written fixtures (`specs/0179-lbrn2-import` criteria 1,
//! 4, 5, 9, 10, 12 to 16, 18, 24 and 25): shapes, matrices within 1e-9, vertices within 0.01 mm,
//! layers and their operations, skip counts, the faults with their lines, hostile input.

#![allow(clippy::unwrap_used)]

use curvyo_document_core::{Affine, Length, Point};
use curvyo_laser_core::FeedRate;
use curvyo_laser_core::lbrn2::{
    FieldName, LbrnContour, LbrnError, LbrnFault, LbrnMode, LbrnProject, LbrnSegment, LbrnShape,
    ShapeName, Skipped, file_to_page, layer_colour, layer_operation, page_size, read_lbrn2,
};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{Interval, Passes, PowerPercent, ScanAngle};

const MATRIX_TOLERANCE: f64 = 1e-9;
const VERTEX_TOLERANCE_MM: f64 = 0.01;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/lbrn2/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn read(name: &str) -> LbrnProject {
    read_lbrn2(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn assert_matrix(actual: Affine, expected: [f64; 6]) {
    for (a, e) in actual.to_array().into_iter().zip(expected) {
        assert!(
            (a - e).abs() <= MATRIX_TOLERANCE,
            "{actual:?} != {expected:?}"
        );
    }
}

fn assert_point(actual: Point, expected: (f64, f64)) {
    assert!(
        (actual.x - expected.0).abs() <= VERTEX_TOLERANCE_MM
            && (actual.y - expected.1).abs() <= VERTEX_TOLERANCE_MM,
        "{actual:?} != {expected:?}"
    );
}

#[test]
fn a_rect_reads_with_its_size_corner_radius_matrix_and_layer() {
    let project = read("rect.lbrn2");
    assert_eq!(
        project.work_area,
        Some([Length::from_mm(400.0), Length::from_mm(300.0)])
    );
    let [
        LbrnShape::Rect {
            matrix,
            layer,
            width,
            height,
            radius,
        },
    ] = project.shapes.as_slice()
    else {
        panic!("{:?}", project.shapes);
    };
    assert_matrix(*matrix, [1.0, 0.0, 0.0, 1.0, 50.0, 30.0]);
    assert_eq!(
        (*layer, *width, *height, *radius),
        (
            0,
            Length::from_mm(40.0),
            Length::from_mm(20.0),
            Length::from_mm(3.0)
        )
    );
}

#[test]
fn an_ellipse_reads_with_its_radii_and_turned_matrix() {
    let project = read("ellipse.lbrn2");
    let [LbrnShape::Ellipse { matrix, rx, ry, .. }] = project.shapes.as_slice() else {
        panic!("{:?}", project.shapes);
    };
    let (sin, cos) = libm::sincos(30f64 * (core::f64::consts::PI / 180.0));
    assert_matrix(*matrix, [cos, sin, -sin, cos, 100.0, 100.0]);
    assert_eq!((*rx, *ry), (Length::from_mm(15.0), Length::from_mm(10.0)));
}

#[test]
fn a_path_reads_lines_and_cubics_into_a_closed_and_an_open_contour() {
    let project = read("bezier_path.lbrn2");
    let [LbrnShape::Path { contours, .. }] = project.shapes.as_slice() else {
        panic!("{:?}", project.shapes);
    };
    let p = Point::new;
    assert_eq!(
        contours,
        &[
            LbrnContour {
                start: p(0.0, 0.0),
                segments: vec![
                    LbrnSegment::Line(p(20.0, 0.0)),
                    LbrnSegment::Cubic(p(30.0, 10.0), p(10.0, 30.0), p(20.0, 20.0)),
                    LbrnSegment::Line(p(0.0, 0.0)),
                ],
                closed: true,
            },
            LbrnContour {
                start: p(50.0, 0.0),
                segments: vec![
                    LbrnSegment::Line(p(60.0, 10.0)),
                    LbrnSegment::Line(p(70.0, 0.0))
                ],
                closed: false,
            },
        ]
    );
}

#[test]
fn file_to_page_flips_y_about_the_work_area() {
    let project = read("bezier_path.lbrn2");
    let map = file_to_page(&project);
    assert_point(map.apply_point(Point::new(10.0, 10.0)), (10.0, 90.0));
    assert_point(map.apply_point(Point::new(30.0, 30.0)), (30.0, 70.0));
}

#[test]
fn without_a_work_area_the_page_is_the_shapes_extent_plus_ten_mm() {
    let project = read("layer_modes.lbrn2");
    // The rightmost rectangle ends at x 65, the rectangles' top at y 25.
    assert_eq!(
        page_size(&project),
        [Length::from_mm(75.0), Length::from_mm(35.0)]
    );
}

#[test]
fn nested_groups_keep_their_nesting_order_and_matrices() {
    let project = read("nested_groups.lbrn2");
    let [
        LbrnShape::Group { matrix, children },
        LbrnShape::Path { .. },
    ] = project.shapes.as_slice()
    else {
        panic!("{:?}", project.shapes);
    };
    assert_matrix(*matrix, [1.0, 0.0, 0.0, 1.0, 100.0, 50.0]);
    let [LbrnShape::Group { matrix, children }] = children.as_slice() else {
        panic!("{children:?}");
    };
    assert_matrix(*matrix, [0.0, 2.0, -2.0, 0.0, 0.0, 0.0]);
    assert!(matches!(
        children.as_slice(),
        [
            LbrnShape::Rect { layer: 0, .. },
            LbrnShape::Ellipse { layer: 1, .. }
        ]
    ));
}

#[test]
fn a_mirror_and_a_skew_are_kept_in_the_matrix() {
    let project = read("mirrored.lbrn2");
    let matrices: Vec<[f64; 6]> = project
        .shapes
        .iter()
        .map(|s| match s {
            LbrnShape::Path { matrix, .. }
            | LbrnShape::Rect { matrix, .. }
            | LbrnShape::Ellipse { matrix, .. } => matrix.to_array(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        matrices,
        [
            [-1.0, 0.0, 0.0, 1.0, 100.0, 0.0],
            [0.0, 1.0, 1.0, 0.0, 150.0, 50.0],
            [1.0, 0.0, 0.5, 1.0, 100.0, 70.0]
        ]
    );
}

#[test]
fn texts_read_family_weight_height_lines_alignment_and_backup() {
    let project = read("text_fonts.lbrn2");
    let texts: Vec<_> = project
        .shapes
        .iter()
        .map(|s| match s {
            LbrnShape::Text { text, .. } => text.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(texts[0].family, "Source Sans 3");
    assert_eq!(texts[0].weight, 700);
    assert_eq!(texts[0].string, "Hello\nWorld");
    assert_eq!(texts[0].height, Length::from_mm(10.0));
    assert_eq!(
        texts[0].align,
        curvyo_laser_core::lbrn2::LbrnTextAlign::Centre
    );
    assert_eq!(texts[0].backup, []);
    assert_eq!(
        (texts[1].family.as_str(), texts[1].weight),
        ("Unknown Rounded", 400)
    );
    assert_eq!(texts[1].backup.len(), 1);
    assert!(texts[1].backup[0].closed);
    assert_eq!(texts[2].backup, []);
}

#[test]
fn layers_read_mode_speed_power_passes_interval_and_angle() {
    let project = read("two_layers.lbrn2");
    let fill = &project.layers[0];
    assert_eq!((fill.index, fill.mode), (1, LbrnMode::Fill));
    assert_eq!(
        (fill.speed_mm_s, fill.max_power, fill.passes),
        (50.0, 30.0, 1)
    );
    assert_eq!(fill.interval, Some(Length::from_mm(0.1)));
    assert_eq!(fill.angle_deg, 45.0);
    let line = &project.layers[1];
    assert_eq!((line.index, line.mode), (0, LbrnMode::Line));
    assert_eq!(
        (line.speed_mm_s, line.max_power, line.passes),
        (20.0, 80.0, 2)
    );
}

#[test]
fn a_line_layer_is_cut_with_its_numbers_in_mm_per_minute() {
    let project = read("two_layers.lbrn2");
    let op = layer_operation(&project.layers[1], FeedRate::DEFAULT);
    assert_eq!(op.kind, Some(OperationKind::Cut));
    assert_eq!(op.name, "C00");
    assert_eq!(op.settings.main.speed, FeedRate::new(1200).unwrap());
    assert_eq!(
        op.settings.main.power,
        PowerPercent::from_percent(80.0).unwrap()
    );
    assert_eq!(op.settings.main.passes, Passes::new(2).unwrap());
    assert!(op.settings.material.is_none());
    assert!(op.output);
}

#[test]
fn a_fill_layer_is_engrave_with_its_interval_and_angle() {
    let project = read("two_layers.lbrn2");
    let op = layer_operation(&project.layers[0], FeedRate::new(30_000).unwrap());
    assert_eq!(op.kind, Some(OperationKind::Engrave));
    assert_eq!(op.settings.main.speed, FeedRate::new(3_000).unwrap());
    assert_eq!(op.settings.interval, Interval::from_mm(0.1));
    assert_eq!(
        op.options.scan_angle,
        ScanAngle::from_degrees(45.0).unwrap()
    );
    assert!(op.options.bidirectional);
    assert_eq!(op.notes, curvyo_laser_core::lbrn2::LayerNotes::default());
}

#[test]
fn a_layer_named_score_is_score() {
    let project = read("layer_modes.lbrn2");
    let op = layer_operation(&project.layers[0], FeedRate::DEFAULT);
    assert_eq!(
        (op.kind, op.name.as_str()),
        (Some(OperationKind::Score), "Score lines")
    );
}

#[test]
fn an_offset_fill_with_output_off_is_engrave_off_with_its_notes() {
    let project = read("layer_modes.lbrn2");
    let op = layer_operation(&project.layers[1], FeedRate::DEFAULT);
    assert_eq!(
        (op.kind, op.name.as_str()),
        (Some(OperationKind::Engrave), "C04")
    );
    assert!(!op.output);
    assert!(op.notes.offset_fill && op.notes.min_power_dropped);
    // 135° hatches the same lines as -45°.
    assert_eq!(
        op.options.scan_angle,
        ScanAngle::from_degrees(-45.0).unwrap()
    );
}

#[test]
fn speed_power_and_passes_beyond_the_machine_are_clamped_and_noted() {
    let project = read("layer_modes.lbrn2");
    let op = layer_operation(&project.layers[2], FeedRate::DEFAULT);
    assert_eq!(op.settings.main.speed, FeedRate::DEFAULT);
    assert_eq!(
        op.settings.main.power,
        PowerPercent::from_percent(100.0).unwrap()
    );
    assert_eq!(op.settings.main.passes, Passes::new(20).unwrap());
    assert!(op.notes.clamped);
}

#[test]
fn layer_colours_follow_the_palette() {
    assert_eq!(
        layer_colour(0),
        curvyo_document_core::Color { r: 0, g: 0, b: 0 }
    );
    assert_eq!(
        layer_colour(1),
        curvyo_document_core::Color { r: 0, g: 0, b: 255 }
    );
    assert_eq!(
        layer_colour(2),
        curvyo_document_core::Color { r: 255, g: 0, b: 0 }
    );
}

#[test]
fn unknown_and_unsupported_elements_are_skipped_and_counted() {
    let project = read("unknown_elements.lbrn2");
    assert_eq!(
        project.skipped,
        [
            (Skipped::TabSet, 1),
            (Skipped::Array, 1),
            (Skipped::Barcode, 1),
            (Skipped::Image, 2),
            (Skipped::UnknownElement, 2),
        ]
    );
    let [LbrnShape::Group { children, .. }] = project.shapes.as_slice() else {
        panic!("{:?}", project.shapes);
    };
    assert!(matches!(children.as_slice(), [LbrnShape::Rect { .. }]));
}

#[test]
fn another_root_is_not_a_lightburn_project() {
    assert_eq!(
        read_lbrn2(&fixture("not_lightburn.lbrn2")),
        Err(LbrnError::NotLightBurn)
    );
}

fn damaged(name: &str) -> (u32, String) {
    match read_lbrn2(&fixture(name)) {
        Err(LbrnError::Damaged { line, fault }) => (line, fault.to_string()),
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn invalid_xml_names_its_line() {
    assert_eq!(
        damaged("damaged_invalid_xml.lbrn2"),
        (3, "the XML is not valid".to_owned())
    );
}

#[test]
fn a_truncated_file_ends_too_early_on_its_last_line() {
    assert_eq!(
        damaged("damaged_truncated.lbrn2"),
        (6, "the file ends too early".to_owned())
    );
}

#[test]
fn a_missing_field_names_shape_field_and_line() {
    assert_eq!(
        damaged("damaged_missing_field.lbrn2"),
        (6, "a rectangle has no width".to_owned())
    );
    assert_eq!(
        LbrnFault::Missing {
            shape: ShapeName::Ellipse,
            field: FieldName::Radius
        }
        .to_string(),
        "an ellipse has no radius"
    );
}

#[test]
fn a_matrix_of_nan_is_not_a_number() {
    assert_eq!(
        damaged("damaged_nan_matrix.lbrn2"),
        (7, "a transform is not a number".to_owned())
    );
}

/// `levels` groups, each holding the next, the last holding one rectangle.
fn nested(levels: usize) -> String {
    let mut xml = String::from("<LightBurnProject>");
    for _ in 0..levels {
        xml.push_str("<Shape Type=\"Group\"><XForm>1 0 0 1 1 0</XForm><Children>");
    }
    xml.push_str(
        "<Shape Type=\"Rect\" CutIndex=\"0\" W=\"1\" H=\"1\"><XForm>1 0 0 1 0 0</XForm></Shape>",
    );
    for _ in 0..levels {
        xml.push_str("</Children></Shape>");
    }
    xml.push_str("</LightBurnProject>");
    xml
}

fn group_depth(shapes: &[LbrnShape]) -> usize {
    shapes
        .iter()
        .map(|s| match s {
            LbrnShape::Group { children, .. } => 1 + group_depth(children),
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn groups_past_the_document_depth_merge_into_their_parent_keeping_the_matrix() {
    let project = read_lbrn2(nested(40).as_bytes()).unwrap();
    assert_eq!(group_depth(&project.shapes), 31);
    // Every group moves by 1 mm; the rectangle ends 40 mm along x.
    let mut shapes = &project.shapes;
    let mut total = Affine::IDENTITY;
    while let [LbrnShape::Group { matrix, children }] = shapes.as_slice() {
        total = total.compose(*matrix);
        shapes = children;
    }
    let [LbrnShape::Rect { matrix, .. }] = shapes.as_slice() else {
        panic!("{shapes:?}");
    };
    assert_matrix(total.compose(*matrix), [1.0, 0.0, 0.0, 1.0, 40.0, 0.0]);
}

#[test]
fn a_hostile_nesting_is_refused_without_overflowing_the_stack() {
    let result = read_lbrn2(nested(10_000).as_bytes());
    assert!(
        matches!(
            result,
            Err(LbrnError::Damaged {
                fault: LbrnFault::TooDeep,
                ..
            })
        ),
        "{result:?}"
    );
}

#[test]
fn huge_counts_neither_panic_nor_allocate() {
    let xml = "<LightBurnProject><CutSetting type=\"Cut\"><index Value=\"0\"/>\
        <numPasses Value=\"1e6\"/><speed Value=\"-5\"/></CutSetting>\
        <Shape Type=\"Path\" CutIndex=\"0\"><XForm>1 0 0 1 0 0</XForm>\
        <VertList>V0 0V1 1</VertList><PrimList>L0 18446744073709551615</PrimList></Shape>\
        </LightBurnProject>";
    assert!(matches!(
        read_lbrn2(xml.as_bytes()),
        Err(LbrnError::Damaged {
            fault: LbrnFault::Missing {
                shape: ShapeName::Path,
                field: FieldName::Points
            },
            ..
        })
    ));
    let ok = xml.replace("18446744073709551615", "1");
    let project = read_lbrn2(ok.as_bytes()).unwrap();
    let op = layer_operation(&project.layers[0], FeedRate::DEFAULT);
    assert_eq!(op.settings.main.passes, Passes::new(20).unwrap());
    assert_eq!(op.settings.main.speed, FeedRate::new(1).unwrap());
    assert!(op.notes.clamped);
    let too_large = vec![b' '; curvyo_laser_core::lbrn2::MAX_FILE_BYTES + 1];
    assert!(matches!(
        read_lbrn2(&too_large),
        Err(LbrnError::Damaged {
            fault: LbrnFault::TooLarge,
            ..
        })
    ));
}
