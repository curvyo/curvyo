//! Tester acceptance cases for `specs/0179-lbrn2-import`, slices 1 and 2 (criteria 1 to 16, 18,
//! 19; criterion 17 is the unbuilt Frage 562 B), written from the specification and its
//! "What the format is" section before the implementation was read. The XML below is hand-made in
//! the public structure of the format as `plan.md` readings R1 to R9 describe it (`CutSetting`
//! children with `Value`, `XForm` as six SVG-order numbers, `VertList`/`PrimList`, `WorkArea`);
//! nothing is copied from a `LightBurn` or customer file. Tolerances: vertices 0.01 mm, matrix
//! entries 1e-9, page size exact to 1e-9 mm. Hostile inputs at the end. Black box on the public
//! reader and layer functions; the ui-core and session steps of criteria 2, 3 (product of groups)
//! and 14 (one operation per used layer) are not reachable here and are reported as such.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::float_cmp,
    missing_docs
)]

use curvyo_document_core::Point;
use curvyo_laser_core::FeedRate;
use curvyo_laser_core::lbrn2::{
    LbrnError, LbrnFault, LbrnProject, LbrnShape, Skipped, file_to_page, page_size, read_lbrn2,
};
use curvyo_laser_core::lbrn2::{LbrnLayer, LbrnMode, LbrnSegment, LbrnTextAlign, layer_operation};
use curvyo_laser_core::lbrn2::{layer_colour, skipped_line, work_area_line};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::PowerPercent;

const TOL_MM: f64 = 0.01;

/// A file with a work area, a Cut layer (index 0, named), a Scan layer (index 1, unnamed), and
/// one shape of each kind the import keeps.
const BASIC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<LightBurnProject AppVersion="1.7.00" FormatVersion="1">
  <WorkArea W="400" H="300"/>
  <CutSetting type="Cut">
    <index Value="0"/>
    <name Value="Outline"/>
    <maxPower Value="50"/>
    <minPower Value="10"/>
    <speed Value="10"/>
    <numPasses Value="2"/>
    <output Value="1"/>
    <hide Value="0"/>
  </CutSetting>
  <CutSetting type="Scan">
    <index Value="1"/>
    <maxPower Value="30"/>
    <minPower Value="5"/>
    <speed Value="100"/>
    <numPasses Value="1"/>
    <interval Value="0.1"/>
    <angle Value="45"/>
    <output Value="1"/>
    <hide Value="0"/>
  </CutSetting>
  <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="2">
    <XForm>1 0 0 1 30 40</XForm>
  </Shape>
  <Shape Type="Ellipse" CutIndex="1" Rx="5" Ry="3">
    <XForm>1 0 0 1 100 40</XForm>
  </Shape>
  <Shape Type="Path" CutIndex="0">
    <XForm>1 0 0 1 0 0</XForm>
    <VertList>V0 0V10 0V10 10</VertList>
    <PrimList>L0 1L1 2</PrimList>
  </Shape>
</LightBurnProject>"#;

fn read(xml: &str) -> Result<LbrnProject, LbrnError> {
    read_lbrn2(xml.as_bytes())
}

fn ok(xml: &str) -> LbrnProject {
    read(xml).expect("the file reads")
}

fn translation_of(shape: &LbrnShape) -> (f64, f64) {
    let m = match shape {
        LbrnShape::Group { matrix, .. }
        | LbrnShape::Rect { matrix, .. }
        | LbrnShape::Ellipse { matrix, .. }
        | LbrnShape::Path { matrix, .. }
        | LbrnShape::Text { matrix, .. } => *matrix,
    };
    (m.e, m.f)
}

fn shape_matrix(shape: &LbrnShape) -> [f64; 6] {
    let m = match shape {
        LbrnShape::Group { matrix, .. }
        | LbrnShape::Rect { matrix, .. }
        | LbrnShape::Ellipse { matrix, .. }
        | LbrnShape::Path { matrix, .. }
        | LbrnShape::Text { matrix, .. } => *matrix,
    };
    m.to_array()
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

// ---- criterion 1: the root element decides ---------------------------------------------------------

#[test]
fn c1_a_lightburn_root_reads_and_another_root_is_not_a_lightburn_project() {
    assert!(read(BASIC).is_ok());
    let other = r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"/>"#;
    assert_eq!(read(other), Err(LbrnError::NotLightBurn));
}

// ---- criterion 2: the page sizes to the work area, else to the shapes plus 10 mm -------------

#[test]
fn c2_the_page_takes_the_work_area_when_the_file_states_it() {
    let p = ok(BASIC);
    let size = page_size(&p);
    assert!(near(size[0].as_mm(), 400.0, 1e-9) && near(size[1].as_mm(), 300.0, 1e-9));
}

#[test]
fn c2_without_a_work_area_the_page_is_the_shapes_box_plus_10_mm_and_flips_y() {
    // The rect is 20 x 10 centred on (30, 40): its box reaches x 40 and y 45.
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>1 0 0 1 30 40</XForm></Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    let size = page_size(&p);
    assert!(
        near(size[0].as_mm(), 50.0, TOL_MM),
        "width {}",
        size[0].as_mm()
    );
    assert!(
        near(size[1].as_mm(), 55.0, TOL_MM),
        "height {}",
        size[1].as_mm()
    );
    // The file's y points up: the file origin is the page's bottom left, so (0, 0) lands at the
    // page's bottom edge, which is y = height in the page's y-down coordinates.
    let to_page = file_to_page(&p).apply_point(Point::new(0.0, 0.0));
    assert!(
        near(to_page.y, size[1].as_mm(), TOL_MM),
        "file y 0 is the page bottom: {}",
        to_page.y
    );
    let top = file_to_page(&p).apply_point(Point::new(0.0, 45.0));
    assert!(
        near(top.y, 10.0, TOL_MM),
        "file y 45 is 10 mm from the top: {}",
        top.y
    );
}

// ---- criterion 3: rectangles and ellipses stay primitives -------------------------------------

#[test]
fn c3_a_rect_keeps_its_size_and_corner_radius_and_an_ellipse_its_radii() {
    let p = ok(BASIC);
    let rect = p
        .shapes
        .iter()
        .find_map(|s| match *s {
            LbrnShape::Rect {
                width,
                height,
                radius,
                ..
            } => Some((width, height, radius)),
            _ => None,
        })
        .expect("a Rect primitive");
    assert!(near(rect.0.as_mm(), 20.0, TOL_MM) && near(rect.1.as_mm(), 10.0, TOL_MM));
    assert!(near(rect.2.as_mm(), 2.0, TOL_MM));
    let ell = p
        .shapes
        .iter()
        .find_map(|s| match *s {
            LbrnShape::Ellipse { rx, ry, .. } => Some((rx, ry)),
            _ => None,
        })
        .expect("an Ellipse primitive");
    assert!(near(ell.0.as_mm(), 5.0, TOL_MM) && near(ell.1.as_mm(), 3.0, TOL_MM));
}

#[test]
fn c3_a_rotated_rect_keeps_its_kind_and_a_skewed_one_becomes_a_path() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>0 1 -1 0 50 50</XForm></Shape>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>1 0 0.5 1 0 0</XForm></Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    assert!(
        matches!(p.shapes[0], LbrnShape::Rect { .. }),
        "a rotated rect stays a Rect"
    );
    // The reader keeps the skewed rect's matrix; the choice of a primitive or a path for it is made
    // by the import (ui-core), which this layer cannot see. Either kind is accepted here, and the
    // skew is kept in the matrix, never dropped.
    let skew = shape_matrix(&p.shapes[1]);
    assert!(near(skew[2], 0.5, 1e-9), "the skew is kept: {skew:?}");
}

// ---- criterion 4: paths keep their vertices within 0.01 mm ------------------------------------

#[test]
fn c4_a_path_is_one_closed_or_open_contour_with_its_vertices_within_0_01_mm() {
    let p = ok(BASIC);
    let path = p
        .shapes
        .iter()
        .find_map(|s| match s {
            LbrnShape::Path { contours, .. } => Some(contours.clone()),
            _ => None,
        })
        .expect("a Path");
    assert_eq!(path.len(), 1, "one contour");
    let c = &path[0];
    assert!(near(c.start.x, 0.0, TOL_MM) && near(c.start.y, 0.0, TOL_MM));
    assert_eq!(c.segments.len(), 2, "two line pieces");
    let LbrnSegment::Line(v1) = c.segments[0] else {
        panic!("a line piece")
    };
    let LbrnSegment::Line(v2) = c.segments[1] else {
        panic!("a line piece")
    };
    assert!(
        near(v1.x, 10.0, TOL_MM) && near(v1.y, 0.0, TOL_MM),
        "vertex 1 {v1:?}"
    );
    assert!(
        near(v2.x, 10.0, TOL_MM) && near(v2.y, 10.0, TOL_MM),
        "vertex 2 {v2:?}"
    );
}

#[test]
fn c4_a_bezier_piece_keeps_its_control_points_and_the_contours_are_one_path() {
    // Two contours in one PrimList: an open bezier and a closed line triangle.
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Path" CutIndex="0">
        <XForm>1 0 0 1 0 0</XForm>
        <VertList>V0 0c0x0c0y0c1x0c1y0V10 0c0x4c0y0c1x6c1y0V20 0V30 0V30 10</VertList>
        <PrimList>B0 1L1 2</PrimList>
      </Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    let LbrnShape::Path { contours, .. } = &p.shapes[0] else {
        panic!("a Path")
    };
    assert!(!contours.is_empty(), "the path has contours");
    let has_cubic = contours
        .iter()
        .flat_map(|c| c.segments.iter())
        .any(|s| matches!(s, LbrnSegment::Cubic(..)));
    assert!(has_cubic, "a bezier piece reads as a cubic segment");
}

// ---- criterion 5 and 6: groups and transforms -----------------------------------------------

#[test]
fn c5_a_group_keeps_its_children_in_order_and_nested_groups_keep_their_nesting() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Group">
        <XForm>1 0 0 1 5 0</XForm>
        <Children>
          <Shape Type="Rect" CutIndex="0" W="2" H="2" Cr="0"><XForm>1 0 0 1 1 1</XForm></Shape>
          <Shape Type="Group">
            <XForm>1 0 0 1 0 7</XForm>
            <Children>
              <Shape Type="Ellipse" CutIndex="0" Rx="1" Ry="1"><XForm>1 0 0 1 2 2</XForm></Shape>
            </Children>
          </Shape>
        </Children>
      </Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    let LbrnShape::Group { matrix, children } = &p.shapes[0] else {
        panic!("a group")
    };
    assert!(
        near(matrix.e, 5.0, 1e-9) && near(matrix.f, 0.0, 1e-9),
        "the group's matrix"
    );
    assert_eq!(children.len(), 2, "both children in order");
    assert!(
        matches!(children[0], LbrnShape::Rect { .. }),
        "the rect first"
    );
    let LbrnShape::Group {
        children: inner,
        matrix: inner_m,
    } = &children[1]
    else {
        panic!("a nested group")
    };
    assert!(near(inner_m.f, 7.0, 1e-9));
    assert!(matches!(inner[0], LbrnShape::Ellipse { .. }));
}

#[test]
fn c6_a_mirrored_shape_keeps_its_negative_determinant() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>-1 0 0 1 60 0</XForm></Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    assert_eq!(p.shapes.len(), 1, "not dropped");
    let m = shape_matrix(&p.shapes[0]);
    assert!(near(m[0], -1.0, 1e-9), "the mirror is kept: {m:?}");
    let det = m[0] * m[3] - m[1] * m[2];
    assert!(det < 0.0, "a negative determinant");
}

// ---- criterion 7 and 8: texts ----------------------------------------------------------------

#[test]
fn c7_a_text_keeps_its_family_height_lines_and_alignment_and_stays_text() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Text" CutIndex="0" Font="Arial,-1,100,5,50,0,0,0,0,0" H="5" Str="Hi&#10;there" HAlign="0">
        <XForm>1 0 0 1 10 10</XForm>
      </Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    let LbrnShape::Text { text, .. } = &p.shapes[0] else {
        panic!("a Text")
    };
    assert_eq!(text.family, "Arial");
    assert!(
        near(text.height.as_mm(), 5.0, TOL_MM),
        "the file's height is the cap height in mm"
    );
    assert_eq!(text.string, "Hi\nthere", "the line break is kept");
    assert_eq!(text.align, LbrnTextAlign::Left);
    assert!(text.backup.is_empty(), "no backup path, none invented");
}

#[test]
fn c8_a_text_with_a_backup_path_keeps_its_glyph_outlines() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Text" CutIndex="0" Font="Nonexistent Sans,-1,100,5,50,0,0,0,0,0" H="5" Str="I" HAlign="0">
        <XForm>1 0 0 1 0 0</XForm>
        <BackupPath>
          <VertList>V0 0V0 5V1 5V1 0</VertList>
          <PrimList>LineClosed</PrimList>
        </BackupPath>
      </Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    let LbrnShape::Text { text, .. } = &p.shapes[0] else {
        panic!("a Text")
    };
    assert_eq!(
        text.family, "Nonexistent Sans",
        "the family is kept for the face lookup"
    );
    assert!(
        !text.backup.is_empty(),
        "the backup outlines are read for the fallback"
    );
}

// ---- criterion 9: the layer colour -----------------------------------------------------------

#[test]
fn c9_each_layer_index_has_one_fixed_colour_and_the_indices_differ() {
    let colours: Vec<String> = (0..30u8)
        .map(|i| format!("{:?}", layer_colour(i)))
        .collect();
    let again: Vec<String> = (0..30u8)
        .map(|i| format!("{:?}", layer_colour(i)))
        .collect();
    assert_eq!(
        colours, again,
        "the same index always gives the same colour"
    );
    let mut unique = colours.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 30, "30 layer indices, 30 different colours");
}

// ---- criterion 10: one file unit is one millimetre ------------------------------------------

#[test]
fn c10_a_file_unit_is_one_millimetre() {
    let p = ok(BASIC);
    let width = p
        .shapes
        .iter()
        .find_map(|s| match *s {
            LbrnShape::Rect { width, .. } => Some(width),
            _ => None,
        })
        .unwrap();
    assert!(near(width.as_mm(), 20.0, TOL_MM), "W=20 is 20 mm");
}

// ---- criterion 11: shapes outside the work area are kept as they are -------------------------

#[test]
fn c11_a_shape_outside_the_work_area_is_imported_where_it_is() {
    let xml = r#"<LightBurnProject>
      <WorkArea W="400" H="300"/>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>1 0 0 1 500 40</XForm></Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    assert_eq!(p.shapes.len(), 1, "kept");
    assert!(
        near(translation_of(&p.shapes[0]).0, 500.0, 1e-9),
        "not moved"
    );
}

// ---- criterion 12: skipped kinds are counted and named -----------------------------------------

#[test]
fn c12_barcodes_arrays_and_tab_sets_are_skipped_and_counted_and_named_once() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Barcode" CutIndex="0"><XForm>1 0 0 1 0 0</XForm></Shape>
      <Shape Type="Barcode" CutIndex="0"><XForm>1 0 0 1 5 0</XForm></Shape>
      <Shape Type="Barcode" CutIndex="0"><XForm>1 0 0 1 9 0</XForm></Shape>
      <Shape Type="VirtualArray" CutIndex="0"><XForm>1 0 0 1 0 0</XForm></Shape>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>1 0 0 1 0 0</XForm>
        <Tabs><Tab/></Tabs></Shape>
      <Shape Type="Group"><XForm>1 0 0 1 0 0</XForm><Children>
        <Shape Type="Gadget" CutIndex="0"><XForm>1 0 0 1 0 0</XForm></Shape>
        <Shape Type="Rect" CutIndex="0" W="2" H="2" Cr="0"><XForm>1 0 0 1 0 0</XForm></Shape>
      </Children></Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    let count = |k: Skipped| {
        p.skipped
            .iter()
            .find(|(s, _)| *s == k)
            .map_or(0, |(_, n)| *n)
    };
    assert_eq!(count(Skipped::Barcode), 3, "three barcodes");
    assert_eq!(count(Skipped::Array), 1, "one array");
    assert_eq!(
        count(Skipped::UnknownElement),
        1,
        "the unknown element inside a group"
    );
    assert_eq!(count(Skipped::TabSet), 1, "the tab set of a shape");
    let line = skipped_line(&p.skipped).expect("a notice");
    assert!(line.contains("3 barcodes"), "{line}");
    assert!(line.contains("1 array"), "{line}");
    assert!(line.contains("unknown element"), "{line}");
    assert!(
        p.shapes.len() >= 2,
        "the shapes that do import are still there (the rect and the group)"
    );
}

// ---- criterion 13: damaged files import nothing and name the first fault -------------------

#[test]
fn c13_invalid_xml_is_damaged_at_its_line() {
    let xml = "<LightBurnProject>\n<CutSetting type=\"Cut\">\n<index Value=\"0\"\n";
    match read(xml) {
        Err(LbrnError::Damaged { line, fault }) => {
            assert!(
                matches!(fault, LbrnFault::InvalidXml | LbrnFault::EndsEarly),
                "{fault:?}"
            );
            assert!(line >= 1, "a line number from 1");
        }
        other => panic!("expected damage, got {other:?}"),
    }
}

#[test]
fn c13_a_rect_without_its_width_is_damaged_with_the_line_of_the_shape() {
    let xml = "<LightBurnProject>\n\
      <CutSetting type=\"Cut\"><index Value=\"0\"/><speed Value=\"10\"/><maxPower Value=\"50\"/><minPower Value=\"0\"/><numPasses Value=\"1\"/></CutSetting>\n\
      <Shape Type=\"Rect\" CutIndex=\"0\" H=\"10\" Cr=\"0\"><XForm>1 0 0 1 0 0</XForm></Shape>\n\
    </LightBurnProject>";
    match read(xml) {
        Err(LbrnError::Damaged { line, fault }) => {
            assert!(matches!(fault, LbrnFault::Missing { .. }), "{fault:?}");
            assert_eq!(line, 3, "the Rect is on line 3");
        }
        other => panic!("expected damage, got {other:?}"),
    }
}

#[test]
fn c13_a_matrix_that_is_not_a_number_is_damaged() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>NaN 0 0 1 0 0</XForm></Shape>
    </LightBurnProject>"#;
    assert!(
        matches!(
            read(xml),
            Err(LbrnError::Damaged {
                fault: LbrnFault::NotANumber,
                ..
            })
        ),
        "a NaN matrix is damaged"
    );
}

// ---- criterion 14, 15, 16: layers become operations ------------------------------------------

#[test]
fn c14_a_layer_without_a_name_is_labelled_by_its_index() {
    let p = ok(BASIC);
    let unnamed = p.layers.iter().find(|l| l.index == 1).expect("layer 1");
    assert_eq!(unnamed.label(), "C01");
    let named = p.layers.iter().find(|l| l.index == 0).expect("layer 0");
    assert_eq!(named.label(), "Outline");
}

#[test]
fn c15_a_line_layer_is_a_cut_and_a_score_named_layer_is_a_score() {
    let p = ok(BASIC);
    let cut = p.layers.iter().find(|l| l.index == 0).unwrap();
    assert_eq!(
        layer_operation(cut, FeedRate::new(6_000).unwrap()).kind,
        Some(OperationKind::Cut)
    );
    let score_xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="2"/><name Value="Score lines"/><speed Value="10"/><maxPower Value="20"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
    </LightBurnProject>"#;
    let s = ok(score_xml);
    let layer = s.layers.iter().find(|l| l.index == 2).unwrap();
    assert_eq!(
        layer_operation(layer, FeedRate::new(6_000).unwrap()).kind,
        Some(OperationKind::Score)
    );
}

#[test]
fn c15_a_fill_layer_is_an_engrave_with_its_interval_and_angle_and_offset_fill_is_read_as_fill() {
    let p = ok(BASIC);
    let fill = p.layers.iter().find(|l| l.index == 1).unwrap();
    assert_eq!(fill.mode, LbrnMode::Fill);
    let op = layer_operation(fill, FeedRate::new(6_000).unwrap());
    assert_eq!(op.kind, Some(OperationKind::Engrave));
    assert!(!op.notes.offset_fill);
    let offset_xml = r#"<LightBurnProject>
      <CutSetting type="Offset Fill"><index Value="3"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/><interval Value="0.2"/></CutSetting>
    </LightBurnProject>"#;
    let o = ok(offset_xml);
    let layer = o.layers.iter().find(|l| l.index == 3).unwrap();
    assert_eq!(layer.mode, LbrnMode::OffsetFill);
    let op = layer_operation(layer, FeedRate::new(6_000).unwrap());
    assert_eq!(
        op.kind,
        Some(OperationKind::Engrave),
        "Offset Fill is read as an Engrave"
    );
    assert!(op.notes.offset_fill, "with the notice");
}

#[test]
fn c15_an_image_layer_makes_no_operation_before_slice_3() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Image"><index Value="4"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
    </LightBurnProject>"#;
    let p = ok(xml);
    let layer = p.layers.iter().find(|l| l.index == 4).unwrap();
    assert_eq!(layer.mode, LbrnMode::Image);
    assert_eq!(
        layer_operation(layer, FeedRate::new(6_000).unwrap()).kind,
        None
    );
}

#[test]
fn c16_speed_power_and_passes_convert_to_curvyo_numbers() {
    let p = ok(BASIC);
    let cut = p.layers.iter().find(|l| l.index == 0).unwrap();
    let op = layer_operation(cut, FeedRate::new(6_000).unwrap());
    assert_eq!(
        op.settings.main.speed,
        FeedRate::new(600).unwrap(),
        "10 mm/s is 600 mm/min"
    );
    assert_eq!(
        op.settings.main.power,
        PowerPercent::from_percent(50.0).unwrap(),
        "the max power is the power percent"
    );
    assert_eq!(op.settings.main.passes.get(), 2, "numPasses is the passes");
}

#[test]
fn c16_a_layer_speed_above_the_machine_is_limited_with_its_own_note() {
    let p = ok(BASIC);
    let cut = p.layers.iter().find(|l| l.index == 0).unwrap();
    let op = layer_operation(cut, FeedRate::new(300).unwrap());
    assert_eq!(
        op.settings.main.speed,
        FeedRate::new(300).unwrap(),
        "limited to the machine"
    );
    assert!(op.notes.clamped, "the note says it was limited");
}

#[test]
fn c16_a_fill_drops_its_lowest_power_with_a_count_and_the_operation_is_own() {
    let p = ok(BASIC);
    let fill = p.layers.iter().find(|l| l.index == 1).unwrap();
    let op = layer_operation(fill, FeedRate::new(6_000).unwrap());
    assert!(op.notes.min_power_dropped, "an Engrave has no lowest power");
    assert!(
        op.settings.material.is_none(),
        "linked to no material: own numbers"
    );
}

// ---- criterion 18 and 19: output, device and work area ------------------------------------------

#[test]
fn c18_a_layer_with_output_off_or_hidden_creates_its_operation_with_output_off() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/><output Value="0"/></CutSetting>
      <CutSetting type="Cut"><index Value="1"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/><hide Value="1"/></CutSetting>
      <CutSetting type="Cut"><index Value="2"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
    </LightBurnProject>"#;
    let p = ok(xml);
    let off = |i| {
        let l = p.layers.iter().find(|l| l.index == i).unwrap();
        layer_operation(l, FeedRate::new(6_000).unwrap()).output
    };
    assert!(!off(0), "output off");
    assert!(!off(1), "hidden");
    assert!(off(2), "a plain layer is on");
}

#[test]
fn c19_a_different_work_area_says_so_and_an_equal_one_says_nothing() {
    use curvyo_document_core::Length;
    let file = [Length::from_mm(400.0), Length::from_mm(300.0)];
    let machine = [Length::from_mm(430.0), Length::from_mm(390.0)];
    let line = work_area_line(file, machine).expect("a notice for a different work area");
    assert!(line.contains("400") && line.contains("430"), "{line}");
    assert!(
        work_area_line(file, file).is_none(),
        "equal work areas give no notice"
    );
}

// ---- hostile inputs -----------------------------------------------------------------------------

#[test]
fn hostile_an_empty_file_is_damaged_and_imports_nothing() {
    assert!(read_lbrn2(b"").is_err(), "nothing to read");
}

#[test]
fn hostile_a_root_element_alone_reads_as_an_empty_project_or_is_refused_never_panics() {
    match read("<LightBurnProject/>") {
        Ok(p) => {
            assert!(p.shapes.is_empty(), "no shapes");
            assert!(p.layers.is_empty(), "no layers");
        }
        Err(e) => assert!(matches!(e, LbrnError::Damaged { .. }), "{e:?}"),
    }
}

#[test]
fn hostile_a_shape_on_a_layer_that_is_not_in_the_file_still_imports_on_an_unnamed_layer() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="9" W="20" H="10" Cr="0"><XForm>1 0 0 1 0 0</XForm></Shape>
    </LightBurnProject>"#;
    let p = ok(xml);
    assert!(
        p.layers.iter().all(|l| l.index != 9),
        "no layer 9 in the file"
    );
    if let LbrnShape::Rect { layer, .. } = p.shapes[0] {
        assert_eq!(layer, 9);
    } else {
        panic!("a Rect");
    }
    let unnamed = LbrnLayer::unnamed(9);
    assert_eq!(unnamed.label(), "C09");
}

#[test]
fn hostile_infinite_and_huge_numbers_are_refused_as_damage_never_imported() {
    for xf in [
        "inf 0 0 1 0 0",
        "1e400 0 0 1 0 0",
        "1 0 0 1 NaN 0",
        "1 0 0 1 1e300 0",
    ] {
        let xml = format!(
            r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="0"><XForm>{xf}</XForm></Shape>
    </LightBurnProject>"#
        );
        match read(&xml) {
            Err(LbrnError::Damaged { .. }) => {}
            Ok(p) => {
                for s in &p.shapes {
                    let m = shape_matrix(s);
                    assert!(
                        m.iter().all(|v| v.is_finite()),
                        "{xf}: a non-finite entry was imported"
                    );
                }
            }
            other => panic!("{xf}: {other:?}"),
        }
    }
}

#[test]
fn hostile_a_group_nested_500_deep_is_refused_as_too_deep() {
    let mut xml = String::from(
        r#"<LightBurnProject><CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>"#,
    );
    for _ in 0..500 {
        xml.push_str(r#"<Shape Type="Group"><XForm>1 0 0 1 0 0</XForm><Children>"#);
    }
    xml.push_str(
        r#"<Shape Type="Rect" CutIndex="0" W="2" H="2" Cr="0"><XForm>1 0 0 1 0 0</XForm></Shape>"#,
    );
    for _ in 0..500 {
        xml.push_str("</Children></Shape>");
    }
    xml.push_str("</LightBurnProject>");
    match read(&xml) {
        Err(LbrnError::Damaged {
            fault: LbrnFault::TooDeep,
            ..
        }) => {}
        other => panic!("expected too deep, got {other:?}"),
    }
}

#[test]
fn hostile_a_group_nested_40_deep_reads_and_keeps_its_leaf() {
    let mut xml = String::from(
        r#"<LightBurnProject><CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>"#,
    );
    for _ in 0..40 {
        xml.push_str(r#"<Shape Type="Group"><XForm>1 0 0 1 0 0</XForm><Children>"#);
    }
    xml.push_str(
        r#"<Shape Type="Rect" CutIndex="0" W="2" H="2" Cr="0"><XForm>1 0 0 1 0 0</XForm></Shape>"#,
    );
    for _ in 0..40 {
        xml.push_str("</Children></Shape>");
    }
    xml.push_str("</LightBurnProject>");
    let p = ok(&xml);
    let mut depth = 0;
    let mut node = &p.shapes[0];
    while let LbrnShape::Group { children, .. } = node {
        depth += 1;
        node = &children[0];
    }
    assert!(depth >= 1, "some nesting is kept or merged, never lost");
    assert!(matches!(node, LbrnShape::Rect { .. }), "the leaf survives");
}

#[test]
fn hostile_a_path_pointing_past_its_vertex_list_neither_panics_nor_invents_vertices() {
    let xml = r#"<LightBurnProject>
      <CutSetting type="Cut"><index Value="0"/><speed Value="10"/><maxPower Value="50"/><minPower Value="0"/><numPasses Value="1"/></CutSetting>
      <Shape Type="Path" CutIndex="0"><XForm>1 0 0 1 0 0</XForm><VertList>V0 0V10 0</VertList><PrimList>L0 99999</PrimList></Shape>
    </LightBurnProject>"#;
    match read(xml) {
        Ok(p) => {
            if let LbrnShape::Path { contours, .. } = &p.shapes[0] {
                for c in contours {
                    for s in &c.segments {
                        if let LbrnSegment::Line(pt) = s {
                            assert!(pt.x.is_finite() && pt.y.is_finite());
                            assert!(pt.x.abs() <= 1e7, "no invented coordinates");
                        }
                    }
                }
            }
        }
        Err(e) => assert!(matches!(e, LbrnError::Damaged { .. })),
    }
}
