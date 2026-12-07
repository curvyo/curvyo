//! The walk over a `.lbrn2` document: the byte and parse checks, the root, the top-level layers
//! and shapes, the work area, and the first fault with its line (criteria 1 and 13).

use std::collections::BTreeMap;

use curvyo_document_core::Length;
use roxmltree::{Document, Node, ParsingOptions};

use super::layers::read_layer;
use super::shapes::read_shapes;
use super::{
    LbrnError, LbrnFault, LbrnProject, MAX_COORDINATE_MM, MAX_FILE_BYTES, MAX_XML_NODES, Skipped,
};

/// The reading of one document: the parsed XML and the skip counts so far.
pub(super) struct Reader<'a, 'input> {
    pub(super) doc: &'a Document<'input>,
    pub(super) skipped: BTreeMap<Skipped, u32>,
}

impl Reader<'_, '_> {
    /// The fault `fault` at the line of `node`.
    pub(super) fn fault(&self, node: Node<'_, '_>, fault: LbrnFault) -> LbrnError {
        LbrnError::Damaged {
            line: self.doc.text_pos_at(node.range().start).row,
            fault,
        }
    }

    /// Counts one skipped element of kind `kind`.
    pub(super) fn skip(&mut self, kind: Skipped) {
        *self.skipped.entry(kind).or_insert(0) += 1;
    }
}

/// [`super::read_lbrn2`].
pub(super) fn read(bytes: &[u8]) -> Result<LbrnProject, LbrnError> {
    let damaged = |line, fault| LbrnError::Damaged { line, fault };
    if bytes.len() > MAX_FILE_BYTES {
        return Err(damaged(1, LbrnFault::TooLarge));
    }
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(body).map_err(|_| damaged(1, LbrnFault::InvalidXml))?;
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_XML_NODES,
        entity_resolver: None,
    };
    let doc = Document::parse_with_options(text, options).map_err(|e| parse_fault(text, &e))?;
    let root = doc.root_element();
    if root.tag_name().name() != "LightBurnProject" {
        return Err(LbrnError::NotLightBurn);
    }
    let mut reader = Reader {
        doc: &doc,
        skipped: BTreeMap::new(),
    };
    let mut layers = Vec::new();
    let mut work_area = None;
    let mut top = Vec::new();
    for child in root.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "CutSetting" | "CutSetting_Img" => layers.extend(read_layer(child)),
            "Shape" => top.push(child),
            "WorkArea" => work_area = read_work_area(child),
            // `Thumbnail`, `UIPrefs`, `Notes`, `VariableText` and the like (`plan.md` R10).
            _ => {}
        }
    }
    let shapes = read_shapes(&mut reader, &top, 1, 0)?;
    Ok(LbrnProject {
        work_area,
        shapes,
        layers,
        skipped: reader.skipped.into_iter().collect(),
    })
}

/// The parse error `error` of `text` as a fault with its line: a file that stops early points at
/// its last line.
fn parse_fault(text: &str, error: &roxmltree::Error) -> LbrnError {
    let last_line = || u32::try_from(text.lines().count().max(1)).unwrap_or(u32::MAX);
    let (line, fault) = match error {
        roxmltree::Error::UnexpectedEndOfStream | roxmltree::Error::UnclosedRootNode => {
            (last_line(), LbrnFault::EndsEarly)
        }
        roxmltree::Error::NodesLimitReached
        | roxmltree::Error::AttributesLimitReached
        | roxmltree::Error::NamespacesLimitReached => (1, LbrnFault::TooLarge),
        other => (other.pos().row, LbrnFault::InvalidXml),
    };
    LbrnError::Damaged { line, fault }
}

/// `<WorkArea W=".." H=".."/>` (`plan.md` R6); `None` when a side is missing or not positive.
fn read_work_area(node: Node<'_, '_>) -> Option<[Length; 2]> {
    let side = |name| {
        number(node.attribute(name)?)
            .filter(|v| *v > 0.0)
            .map(Length::from_mm)
    };
    Some([side("W")?, side("H")?])
}

/// A finite number within [`MAX_COORDINATE_MM`].
pub(super) fn number(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() <= MAX_COORDINATE_MM)
}

/// The first child element of `node` named `name`.
pub(super) fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}
