//! The clip path of an imported element as a clip group (`specs/0067-clipping` criteria 36 to
//! 38, ADR 0109 §9).

use curvyo_document_core::{DrawingNode, DrawingRegisters};

use crate::svg_import_style::rewind_even_odd;

/// Makes the node just written (the last of `out`) a clip group of `clip`: a group gets the
/// clip as its last child, any other node is wrapped in a new group with it (`specs/0067`
/// criteria 36 to 38, ADR 0109 §9). Each child is rewound with its outer outlines positive,
/// so an `evenodd` child reads as its even-odd area and overlapping children as their union.
pub(crate) fn clip_last(
    matrix: kurbo::Affine,
    clip: &curvyo_svg_core::SvgClip,
    out: &mut Vec<DrawingNode>,
) {
    let mut outlines = Vec::new();
    for (path, _even_odd) in &clip.children {
        let mut child = crate::svg_import_shapes::outlines(&(matrix * path.clone()), None);
        rewind_even_odd(&mut child);
        outlines.extend(child);
    }
    if outlines.is_empty() {
        return;
    }
    let clip_node = DrawingNode::Path {
        registers: DrawingRegisters::default(),
        outlines,
        style: curvyo_document_core::Style::default(),
    };
    let Some(last) = out.pop() else {
        return;
    };
    out.push(match last {
        DrawingNode::Group {
            registers,
            layer: false,
            mut children,
            ..
        } => {
            children.push(clip_node);
            DrawingNode::Group {
                registers,
                layer: false,
                clip: true,
                children,
            }
        }
        layer @ DrawingNode::Group { .. } => layer,
        other => DrawingNode::Group {
            registers: DrawingRegisters::default(),
            layer: false,
            clip: true,
            children: vec![other, clip_node],
        },
    });
}
