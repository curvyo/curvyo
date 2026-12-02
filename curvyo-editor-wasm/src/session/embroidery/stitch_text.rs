//! A text in an Ink/Stitch font handed to the stitch plan (`specs/0160-embroidery` criterion 163,
//! Frage 505 A): each laid-out glyph's elements placed on the page through the text engine's
//! glyph frames, flattened, with their parameters and commands.

use curvyo_document_core::TextSnapshot;
use curvyo_embroidery_core::{FLATTEN_MM, StitchElement, StitchPart, StitchPath, StitchText};
use curvyo_text_core::{Face, FaceKind, StitchElementKind};
use kurbo::{Affine, BezPath, PathEl, Point};

/// `path`'s subpaths flattened within [`FLATTEN_MM`], each with its on-curve nodes.
fn stitch_paths(path: &BezPath) -> Vec<StitchPath> {
    let mut out: Vec<StitchPath> = Vec::new();
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(q) => out.push(StitchPath {
                line: Vec::new(),
                nodes: vec![q],
                closed: false,
            }),
            PathEl::ClosePath => {
                if let Some(last) = out.last_mut() {
                    last.closed = true;
                    if let Some(&first) = last.nodes.first() {
                        last.nodes.push(first);
                    }
                }
            }
            other => {
                if let (Some(last), Some(end)) = (out.last_mut(), other.end_point()) {
                    last.nodes.push(end);
                }
            }
        }
    }
    let mut lines: Vec<Vec<Point>> = Vec::new();
    kurbo::flatten(path.iter(), FLATTEN_MM, |el| match el {
        PathEl::MoveTo(q) => lines.push(vec![q]),
        PathEl::LineTo(q) => {
            if let Some(line) = lines.last_mut() {
                line.push(q);
            }
        }
        PathEl::ClosePath => {
            if let Some(line) = lines.last_mut()
                && let Some(&first) = line.first()
            {
                line.push(first);
            }
        }
        _ => {}
    });
    for (path, line) in out.iter_mut().zip(lines) {
        path.line = line;
    }
    out
}

/// The glyph elements of `text` laid out in `face`, placed on the page; `None` unless the face
/// is an Ink/Stitch font and the text is straight (a text on a path sews its shapes by the
/// operation's kind, Proposal).
pub(super) fn stitch_text(text: &TextSnapshot, face: &Face) -> Option<StitchText> {
    if face.kind() != FaceKind::Stitch || text.on_path.is_some() {
        return None;
    }
    let laid = curvyo_ui_core::text_layout(text, face)?;
    let placement = Affine::new(text.placement.to_array());
    let letters = laid
        .glyph_frames()
        .into_iter()
        .filter_map(|(glyph, frame)| {
            let glyph = face.stitch_glyph(glyph)?;
            let map = placement * frame;
            Some(
                glyph
                    .elements
                    .iter()
                    .map(|element| StitchElement {
                        part: match element.kind {
                            StitchElementKind::Satin => StitchPart::Satin,
                            StitchElementKind::Fill => StitchPart::Fill,
                            StitchElementKind::Run => StitchPart::Run,
                        },
                        paths: stitch_paths(&(map * element.path.clone())),
                        params: element.params.clone(),
                        commands: element
                            .commands
                            .iter()
                            .map(|c| (c.name.clone(), map * c.at))
                            .collect(),
                    })
                    .collect(),
            )
        })
        .collect();
    Some(StitchText { letters })
}
