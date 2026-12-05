//! Independent tester tests for `specs/0067-clipping` at the editor session: slice 2 (the SVG
//! export of a clipped picture and of a clipped vector, criteria 21 and 30) and slice 3 (the
//! SVG clip-path import, criteria 36, 39, 40, the round trip and the byte-stable export). Written
//! from `specification.md` before the implementation was read; only the public session seams were
//! looked up.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::doc_markdown,
    missing_docs
)]

use std::path::PathBuf;
use std::sync::Arc;

use curvyo_document_core::{
    Affine, Document, EllipseFrame, Length, NewImage, NodeId, NodeKind, NodeRead, Point,
    RectBounds, pack, unpack,
};
use curvyo_editor_wasm::{Session, SvgExportResult};
use curvyo_ui_core::SvgExportOptions;

const PICTURE: &[u8] =
    include_bytes!("../../curvyo-image-core/tests/fixtures/images/png_phys_300dpi.png");

/// Criterion 36: four elements with a `clip-path`, one per kind the criterion names (g, path,
/// rect, ellipse), each with a clipPath of shapes.
const CLIP_CASES: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200mm" height="100mm" viewBox="0 0 200 100">
<defs>
<clipPath id="cg"><circle cx="30" cy="30" r="20"/></clipPath>
<clipPath id="cp"><path d="M 60 10 L 90 10 L 90 40 L 60 40 Z"/></clipPath>
<clipPath id="cr"><rect x="110" y="10" width="40" height="30"/></clipPath>
<clipPath id="ci"><ellipse cx="170" cy="25" rx="15" ry="10"/></clipPath>
</defs>
<g clip-path="url(#cg)"><rect x="0" y="0" width="60" height="60"/><rect x="10" y="10" width="10" height="10"/></g>
<path clip-path="url(#cp)" d="M 50 0 L 100 0 L 100 50 L 50 50 Z"/>
<rect clip-path="url(#cr)" x="100" y="0" width="60" height="50"/>
<ellipse clip-path="url(#ci)" cx="170" cy="25" rx="30" ry="20"/>
</svg>"#;

/// Criterion 39: six clip-paths that are ignored without a message (text child, use child, a clip
/// of its own, a missing id, an empty clipPath, a child with display:none), each on a rect.
const IGNORED_CASES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200mm" height="60mm" viewBox="0 0 200 60">
<defs>
<rect id="r1" x="0" y="0" width="5" height="5"/>
<clipPath id="ctext"><text x="0" y="20">A</text></clipPath>
<clipPath id="cuse"><use href="#r1"/></clipPath>
<clipPath id="cnest" clip-path="url(#cinner)"><rect x="0" y="0" width="20" height="20"/></clipPath>
<clipPath id="cinner"><rect x="0" y="0" width="20" height="20"/></clipPath>
<clipPath id="cempty"></clipPath>
<clipPath id="chidden"><rect x="0" y="0" width="20" height="20" style="display:none"/></clipPath>
</defs>
<rect clip-path="url(#ctext)" x="0" y="0" width="30" height="30"/>
<rect clip-path="url(#cuse)" x="32" y="0" width="30" height="30"/>
<rect clip-path="url(#cnest)" x="64" y="0" width="30" height="30"/>
<rect clip-path="url(#cmissing)" x="96" y="0" width="30" height="30"/>
<rect clip-path="url(#cempty)" x="128" y="0" width="30" height="30"/>
<rect clip-path="url(#chidden)" x="160" y="0" width="30" height="30"/>
</svg>"##;

/// Criterion 40: a clip-path on the root and on an Inkscape layer is ignored.
const LAYER_CASE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="100mm" height="60mm" viewBox="0 0 100 60" clip-path="url(#c)">
<defs><clipPath id="c"><circle cx="30" cy="30" r="20"/></clipPath></defs>
<g inkscape:groupmode="layer" inkscape:label="Layer 1" clip-path="url(#c)"><rect x="0" y="0" width="60" height="60"/></g>
</svg>"#;

fn svg_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/0067")
}

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

/// Loads the faces an open or an import asks for, as the host does.
fn load_fonts(s: &mut Session) {
    let wanted = s.wanted_font_files();
    for file in &wanted {
        let bytes = std::fs::read(fonts_dir().join(file)).unwrap();
        assert!(s.add_font_file(file, &bytes), "{file} loads");
    }
}

/// Opens a file (SVG or .curvyo) and answers the host's waiting until the open is done.
fn open(bytes: &[u8], name: &str) -> Session {
    let mut s = Session::open_file(32, bytes, name).expect("the file opens");
    s.resize_viewport(1200.0, 800.0);
    for _ in 0..8 {
        if !s.open_svg_waiting() {
            return s;
        }
        load_fonts(&mut s);
        s.continue_open_svg(false);
    }
    panic!("the open never stopped waiting");
}

fn doc_of(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).expect("the session output reopens")
}

fn nodes(d: &Document) -> Vec<NodeRead> {
    d.read_nodes()
}

fn kids(d: &Document, parent: NodeId) -> Vec<NodeRead> {
    nodes(d)
        .into_iter()
        .filter(|n| n.parent == Some(parent))
        .collect()
}

fn is_group_kind(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Group)
}

fn export(s: &Session) -> String {
    let options = SvgExportOptions {
        text_as_paths: false,
        strokes_as_paths: false,
        selection_only: false,
        active_page_only: false,
    };
    match s.export_svg(options) {
        SvgExportResult::Written { text, .. } => text,
        _ => panic!("the drawing exports as a file"),
    }
}

/// The same SVG text with every `clip-path="..."` attribute removed.
fn strip_clip_paths(svg: &str) -> String {
    let mut out = String::new();
    let mut rest = svg;
    while let Some(at) = rest.find(" clip-path=\"") {
        out.push_str(&rest[..at]);
        let after = &rest[at + " clip-path=\"".len()..];
        let end = after.find('"').expect("attribute closes");
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------------------------------------
// Criterion 36: each clip-path case opens as a clip group; a <g> is the clip group itself.
// ---------------------------------------------------------------------------------------------

#[test]
fn c36_each_clip_path_case_opens_as_a_clip_group() {
    let s = open(CLIP_CASES.as_bytes(), "clip_cases.svg");
    let d = doc_of(&s);
    assert_eq!(
        d.clip_groups().len(),
        4,
        "g, path, rect and ellipse each become one clip group"
    );
    for (group, clip) in d.clip_groups() {
        assert_eq!(d.clip_of(group), Some(clip));
        assert!(
            kids(&d, group).iter().any(|k| k.id == clip),
            "the clip is a child of its group"
        );
    }
}

#[test]
fn c36_a_g_clip_group_has_no_extra_group_inside() {
    let s = open(CLIP_CASES.as_bytes(), "clip_cases.svg");
    let d = doc_of(&s);
    let (group, clip) = d
        .clip_groups()
        .into_iter()
        .find(|(g, _)| kids(&d, *g).len() == 3)
        .expect("the g became a clip group with its two rects and the clip as children");
    let children = kids(&d, group);
    assert!(
        children.iter().all(|k| !is_group_kind(&k.kind)),
        "no child of the clip group is a group (an export and an import give the same structure)"
    );
    assert!(children.iter().any(|k| k.id == clip));
}

#[test]
fn c36_an_image_with_a_clip_path_becomes_a_clip_group_with_the_picture() {
    let s = open(
        &std::fs::read(svg_dir().join("image_clip.svg")).unwrap(),
        "image_clip.svg",
    );
    let d = doc_of(&s);
    assert_eq!(
        d.clip_groups().len(),
        1,
        "the clipped image is one clip group"
    );
    let (group, clip) = d.clip_groups()[0];
    let content: Vec<NodeRead> = kids(&d, group)
        .into_iter()
        .filter(|k| k.id != clip)
        .collect();
    assert_eq!(content.len(), 1, "the picture is the one content object");
    assert!(
        format!("{:?}", content[0].kind).contains("Image"),
        "the content is the picture, not a vector ({:?})",
        content[0].kind
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 39: ignored clip paths import the object unclipped, with the rest unchanged.
// ---------------------------------------------------------------------------------------------

#[test]
fn c39_six_ignored_clip_paths_import_six_unclipped_objects() {
    let clipped = open(IGNORED_CASES.as_bytes(), "ignored.svg");
    let plain = open(strip_clip_paths(IGNORED_CASES).as_bytes(), "plain.svg");
    let dc = doc_of(&clipped);
    let dp = doc_of(&plain);
    assert!(
        dc.clip_groups().is_empty(),
        "no ignored case becomes a clip group"
    );
    assert_eq!(
        nodes(&dc).len(),
        nodes(&dp).len(),
        "the six objects come in as they come in without the clip-path"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 40: a clip-path on a layer or on the root is ignored.
// ---------------------------------------------------------------------------------------------

#[test]
fn c40_a_clip_path_on_a_layer_or_the_root_is_ignored() {
    let s = open(LAYER_CASE.as_bytes(), "layer.svg");
    let d = doc_of(&s);
    assert!(
        d.clip_groups().is_empty(),
        "a layer cannot be a clip group and the root clip-path is ignored"
    );
    let leaves = nodes(&d).iter().filter(|n| !is_group_kind(&n.kind)).count();
    assert!(leaves >= 1, "the rectangle in the layer still imports");
}

// ---------------------------------------------------------------------------------------------
// Round trip and byte-stable export.
// ---------------------------------------------------------------------------------------------

#[test]
fn export_then_import_gives_the_clipped_geometry_of_a_vector_clip() {
    // Frage 527 A: a clipped vector is written as its clipped geometry, not with a clip-path, so
    // the file holds no clip any more; the shapes it holds export again byte for byte. (The clip
    // of a picture round-trips: `curvyo-ui-core` `svg_clip_import`.)
    let first = open(CLIP_CASES.as_bytes(), "clip_cases.svg");
    let text = export(&first);
    assert!(!text.contains("clip-path"), "{text}");
    let second = open(text.as_bytes(), "clip_cases_export.svg");
    assert!(
        doc_of(&second).clip_groups().is_empty(),
        "the geometry carries no clip"
    );
    assert_eq!(export(&second), text, "the clipped geometry is stable");
}

#[test]
fn repeated_export_is_byte_stable() {
    let s = open(CLIP_CASES.as_bytes(), "clip_cases.svg");
    assert_eq!(
        export(&s),
        export(&s),
        "two exports of the same drawing are equal"
    );
}

// ---------------------------------------------------------------------------------------------
// Slice 2 export: a clipped vector and a clipped picture are written with clipPath (21, 30).
// ---------------------------------------------------------------------------------------------

/// A project with one picture clipped by a circle, packed as a .curvyo file.
fn clipped_picture_file() -> Vec<u8> {
    let d = Document::new(7);
    let picture = d
        .add_images(&[NewImage {
            bytes: Arc::from(PICTURE.to_vec()),
            placement: Affine::IDENTITY,
            name: "picture".to_owned(),
        }])
        .expect("the picture is added")[0];
    let top = d.create_ellipse(EllipseFrame {
        center: Point::new(50.0, 30.0),
        rx: Length::from_mm(20.0),
        ry: Length::from_mm(20.0),
    });
    d.set_clip(&[picture, top]).expect("the picture is clipped");
    pack(&d, "0.1.0").expect("pack")
}

#[test]
fn c30_svg_export_of_a_clipped_picture_writes_image_in_a_clipped_group() {
    let s = open(&clipped_picture_file(), "clip_picture.curvyo");
    let text = export(&s);
    assert_eq!(text.matches("<clipPath").count(), 1, "one clipPath");
    assert_eq!(
        text.matches("<image").count(),
        1,
        "the picture is one <image>"
    );
    let clip_at = text
        .find("clip-path=\"url(#")
        .expect("a clip-path reference");
    let image_at = text.find("<image").unwrap();
    assert!(
        clip_at < image_at,
        "the image sits inside the group that carries the clip-path"
    );
}

#[test]
fn c21_svg_export_of_a_clipped_vector_writes_its_clipped_geometry() {
    let d = Document::new(7);
    let under = d.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(100.0),
        height: Length::from_mm(50.0),
    });
    let top = d.create_ellipse(EllipseFrame {
        center: Point::new(50.0, 25.0),
        rx: Length::from_mm(20.0),
        ry: Length::from_mm(20.0),
    });
    d.set_clip(&[under, top]).expect("clip");
    let s = open(&pack(&d, "0.1.0").unwrap(), "clip_vector.curvyo");
    let text = export(&s);
    // Frage 527 A: a vector is written as its clipped geometry, so its stroke follows the cut.
    assert_eq!(text.matches("<clipPath").count(), 0, "no clipPath");
    assert!(!text.contains("clip-path"), "no group carries a clip-path");
    assert!(
        !text.contains("<rect") && text.matches("<path").count() == 1,
        "the content is one path of the clipped outline, not the whole rectangle"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 42: a use of a clipped path stays a copy that carries its clip.
// ---------------------------------------------------------------------------------------------

const USE_CASE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="200mm" height="100mm" viewBox="0 0 200 100">
<defs>
<clipPath id="c"><circle cx="30" cy="30" r="20"/></clipPath>
<rect id="r" clip-path="url(#c)" x="0" y="0" width="60" height="60"/>
</defs>
<use href="#r" x="70" y="0"/>
</svg>"##;

#[test]
fn c42_a_use_of_a_clipped_path_is_a_copy_with_its_clip() {
    let s = open(USE_CASE.as_bytes(), "use_case.svg");
    let d = doc_of(&s);
    assert_eq!(
        d.clip_groups().len(),
        1,
        "the use is one copy that carries the clip of the original"
    );
    let (group, clip) = d.clip_groups()[0];
    assert_eq!(d.clip_of(group), Some(clip));
}
