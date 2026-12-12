//! A text in an Ink/Stitch font handed to the stitch plan (`specs/0160-embroidery` criterion 163,
//! Frage 511 A): each laid-out glyph's elements placed on the page through the text engine's
//! glyph frames, flattened, with their parameters and commands.

use curvyo_document_core::TextSnapshot;
use curvyo_embroidery_core::{StitchElement, StitchPart, StitchText, stitch_paths};
use curvyo_text_core::{Face, FaceKind, StitchElementKind};
use kurbo::Affine;

/// The glyph elements of `text` laid out in `face`, placed on the page; `None` unless the face
/// is an Ink/Stitch font and the text is straight (`to_page` maps the document to the page, as the
/// outline geometry of the other items is mapped) (a text on a path sews its shapes by the
/// operation's kind, Proposal).
pub(super) fn stitch_text(text: &TextSnapshot, face: &Face, to_page: Affine) -> Option<StitchText> {
    if face.kind() != FaceKind::Stitch || text.on_path.is_some() {
        return None;
    }
    let laid = curvyo_ui_core::text_layout(text, face)?;
    let placement = to_page * Affine::new(text.placement.to_array());
    let letters = laid
        .glyph_frames()
        .into_iter()
        .map(|(glyph, frame)| {
            // A glyph without stitches (a space) is an empty letter: a Lettering's word gap
            // (`0160` criterion 188).
            let Some(glyph) = face.stitch_glyph(glyph) else {
                return Vec::new();
            };
            let map = placement * frame;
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
                .collect()
        })
        .collect();
    Some(StitchText { letters })
}
