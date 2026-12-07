//! The texts of a `LightBurn` import (`specs/0179-lbrn2-import` criteria 7 and 8, `adrs.md`
//! decision 4): the SVG import's two-phase face matching; a face found makes an editable text,
//! none makes the file's backup outline a path, no backup takes the included sans with a notice.

use curvyo_document_core::{
    DrawingNode, DrawingRegisters, DrawingText, FontRef, Length, MAX_TEXT_CHARS,
    SINGULAR_DETERMINANT, Style, TextAlign, TextChars, TextLayoutValues, clamp_text_size,
};
use curvyo_laser_core::lbrn2::{LbrnProject, LbrnShape, LbrnText, LbrnTextAlign};
use curvyo_svg_core::{
    Baseline, BaselineShift, FlowAlign, FontFamily, LeafStyle, LineHeight, SvgOrientation,
    SvgWritingMode, TextAnchor, TextStyle,
};
use kurbo::Affine;

use crate::font_match::ListedFace;
use crate::lbrn2_import::{bez_path, matrix_fits, path_node};
use crate::svg_font_match::{FaceMemo, SvgFace};
use crate::svg_import_faces::{SvgFaceNeeds, substitute_face};
use crate::svg_import_shapes::{LeafGeometry, leaf_geometry};
use crate::svg_text_layout::ImportFaces;

/// Phase one: the listed faces the texts of `project` ask for that are not loaded yet, and
/// whether a text without a backup outline needs the substitute face.
#[must_use]
pub fn lbrn2_faces_needed(project: &LbrnProject, faces: &[ListedFace]) -> SvgFaceNeeds {
    let mut needs = SvgFaceNeeds::default();
    let memo = FaceMemo::new(faces);
    visit_texts(
        &project.shapes,
        &mut |text| match memo.face(&text_style(text)) {
            SvgFace::Listed(at) if faces[at].key.is_none() => {
                if !needs.load.contains(&at) {
                    needs.load.push(at);
                }
            }
            SvgFace::Listed(_) => {}
            SvgFace::Missing { .. } => needs.substitute |= text.backup.is_empty(),
        },
    );
    needs
}

fn visit_texts(shapes: &[LbrnShape], f: &mut impl FnMut(&LbrnText)) {
    for shape in shapes {
        match shape {
            LbrnShape::Group { children, .. } => visit_texts(children, f),
            LbrnShape::Text { text, .. } => f(text),
            _ => {}
        }
    }
}

/// The style the face matching reads of a text: its family, weight and slant.
fn text_style(text: &LbrnText) -> TextStyle {
    TextStyle {
        families: vec![FontFamily::Named(text.family.clone())],
        weight: text.weight,
        italic: text.italic,
        stretch: curvyo_text_core::NORMAL_WIDTH,
        font_size: text.height.as_mm(),
        letter_spacing: 0.0,
        word_spacing: 0.0,
        anchor: TextAnchor::Start,
        writing_mode: SvgWritingMode::Horizontal,
        orientation: SvgOrientation::Auto,
        line_height: LineHeight::Normal,
        baseline: Baseline::Alphabetic,
        baseline_shift: BaselineShift::None,
        flow_align: FlowAlign::Start,
        paint: LeafStyle {
            fill: None,
            fill_gradient: None,
            even_odd: false,
            stroke: None,
            stroke_width_mm: None,
            dash: Vec::new(),
            cap: None,
            join: None,
        },
    }
}

/// The node of `text` under `matrix` (its own millimetres, y up, to the page) in `style`, and the
/// missing family with the face used instead (`None`: kept as paths) when its face is not found.
pub(crate) fn text_node(
    text: &LbrnText,
    matrix: Affine,
    style: Style,
    fonts: &ImportFaces<'_>,
    memo: &FaceMemo<'_>,
) -> (Option<DrawingNode>, Option<(String, Option<String>)>) {
    if !matrix_fits(matrix) {
        return (None, None);
    }
    let found = match memo.face(&text_style(text)) {
        SvgFace::Listed(at) => listed_font(&fonts.faces[at]),
        SvgFace::Missing { .. } => None,
    };
    if let Some(font) = found {
        return (editable(text, matrix, font, style), None);
    }
    let family = text.family.clone();
    if !text.backup.is_empty() {
        let kind = curvyo_svg_core::LeafKind::Path {
            path: bez_path(&text.backup),
            node_types: None,
        };
        let node = match leaf_geometry(&kind, matrix) {
            Some(LeafGeometry::Path(outlines)) => Some(path_node(outlines, style)),
            _ => None,
        };
        return (node, Some((family, None)));
    }
    let substitute = substitute_face(fonts.faces).map(|at| &fonts.faces[at]);
    match substitute.and_then(|listed| Some((listed.family.clone(), listed_font(listed)?))) {
        Some((used, font)) => (
            editable(text, matrix, font, style),
            Some((family, Some(used))),
        ),
        None => (None, None),
    }
}

/// The reference of a loaded listed face; `None` while its bytes are not loaded.
fn listed_font(listed: &ListedFace) -> Option<FontRef> {
    let key = listed.key?;
    Some(FontRef {
        family: listed.family.clone(),
        style: listed.style.clone(),
        face_hash: key.hash.to_hex(),
        face_index: key.index,
        kind: listed.kind,
    })
}

/// An editable text (criterion 7): the file's height as Size (the cap height, `plan.md` R9), its
/// lines and alignment, its first baseline on the origin.
fn editable(text: &LbrnText, matrix: Affine, font: FontRef, style: Style) -> Option<DrawingNode> {
    // Text space is y down; the file's is y up.
    let placement = matrix * Affine::scale_non_uniform(1.0, -1.0);
    let placement = curvyo_document_core::Affine::from_array(placement.as_coeffs());
    if !placement.is_within_limit() || placement.determinant().abs() <= SINGULAR_DETERMINANT {
        return None;
    }
    let layout = TextLayoutValues {
        align: match text.align {
            LbrnTextAlign::Left => TextAlign::Left,
            LbrnTextAlign::Centre => TextAlign::Centre,
            LbrnTextAlign::Right => TextAlign::Right,
        },
        ..TextLayoutValues::DEFAULT
    };
    Some(DrawingNode::Text {
        registers: DrawingRegisters::default(),
        text: DrawingText {
            string: text.string.chars().take(MAX_TEXT_CHARS).collect(),
            font,
            size: clamp_text_size(Length::from_mm(text.height.as_mm())),
            layout,
            chars: TextChars::default(),
            placement,
            style,
        },
    })
}
