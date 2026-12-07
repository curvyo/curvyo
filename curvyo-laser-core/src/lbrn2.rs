//! The reader of `LightBurn` `.lbrn2` project files (`specs/0179-lbrn2-import`, `adrs.md`
//! decisions 1 to 3): untrusted XML read into shapes, layers and skip counts in file millimetres.
//! A pure function of the bytes; every reading of the format is listed in the story's `plan.md`
//! (R1 to R15) as a Proposal to check against a real file.

#[path = "lbrn2_layers.rs"]
mod layers;
#[path = "lbrn2_palette.rs"]
mod palette;
#[path = "lbrn2_paths.rs"]
mod paths;
#[path = "lbrn2_report.rs"]
mod report;
#[path = "lbrn2_shapes.rs"]
mod shapes;
#[path = "lbrn2_xml.rs"]
mod xml;

use curvyo_document_core::{Affine, Length};
use thiserror::Error;

pub use layers::{LayerNotes, LayerOperation, LbrnLayer, LbrnMode, layer_operation};
pub use palette::layer_colour;
pub use report::{
    clamped_line, font_kept_as_paths_line, font_lines, font_used_line, min_power_dropped_line,
    offset_fill_line, skipped_line, work_area_line,
};
pub use shapes::{LbrnContour, LbrnSegment, LbrnShape, LbrnText, LbrnTextAlign};

/// The largest file read (50 MiB), the value of `curvyo_svg_core::limits::MAX_FILE_BYTES`.
pub const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;

/// The most XML nodes built, the value of `curvyo_svg_core::limits::MAX_XML_NODES`.
pub const MAX_XML_NODES: u32 = 4_000_000;

/// The largest coordinate in millimetres, the value of
/// `curvyo_svg_core::limits::MAX_COORDINATE_MM`.
pub const MAX_COORDINATE_MM: f64 = 1e7;

/// The deepest element nesting read, the value of the SVG guard's `MAX_DEPTH`.
pub const MAX_XML_DEPTH: usize = 256;

/// The most groups on one chain: the document's [`curvyo_document_core::MAX_GROUP_DEPTH`] minus
/// the import's own layer; deeper groups merge into their parent (`plan.md` R11).
pub const MAX_GROUP_LEVELS: usize = curvyo_document_core::MAX_GROUP_DEPTH - 1;

/// The margin around the shapes of a file without a work area (criterion 2).
pub const PAGE_MARGIN_MM: f64 = 10.0;

/// A `LightBurn` project as read.
#[derive(Debug, Clone, PartialEq)]
pub struct LbrnProject {
    /// The work area width and height, when the file states it.
    pub work_area: Option<[Length; 2]>,
    /// The shapes in file order (z-order, bottom first).
    pub shapes: Vec<LbrnShape>,
    /// The layers the file defines, in file order.
    pub layers: Vec<LbrnLayer>,
    /// The kinds skipped and their counts, in the report's order (criterion 12).
    pub skipped: Vec<(Skipped, u32)>,
}

/// A kind of element Curvyo has no equivalent for (criterion 12), in the report's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Skipped {
    /// A shape's tabs.
    TabSet,
    /// A virtual array.
    Array,
    /// A barcode.
    Barcode,
    /// A bitmap (slice 3 imports it).
    Image,
    /// A layer of mode Image: it makes no operation before slice 3.
    ImageLayer,
    /// Any other element inside the drawing.
    UnknownElement,
}

impl Skipped {
    /// The words for `count` of the kind: "1 array", "3 arrays".
    #[must_use]
    pub fn words(self, count: u32) -> String {
        let (one, many) = match self {
            Self::TabSet => ("tab set", "tab sets"),
            Self::Array => ("array", "arrays"),
            Self::Barcode => ("barcode", "barcodes"),
            Self::Image => ("image", "images"),
            Self::ImageLayer => ("Image layer", "Image layers"),
            Self::UnknownElement => ("unknown element", "unknown elements"),
        };
        format!("{count} {}", if count == 1 { one } else { many })
    }
}

/// Why a file gives no project (criteria 1 and 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LbrnError {
    /// The root element is not `LightBurnProject`.
    #[error("not a LightBurn project")]
    NotLightBurn,
    /// The first fault and the XML line it is on.
    #[error("damaged at line {line}: {fault}")]
    Damaged {
        /// The line, from 1.
        line: u32,
        /// The fault.
        fault: LbrnFault,
    },
}

/// The first fault of a damaged file, worded for "job.lbrn2 is damaged at line 214: `fault`."
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LbrnFault {
    /// Not XML (or not UTF-8).
    #[error("the XML is not valid")]
    InvalidXml,
    /// The XML stops before the root closes.
    #[error("the file ends too early")]
    EndsEarly,
    /// More than [`MAX_FILE_BYTES`] or [`MAX_XML_NODES`].
    #[error("the file is too large")]
    TooLarge,
    /// Elements nested deeper than [`MAX_XML_DEPTH`].
    #[error("the file is nested too deep")]
    TooDeep,
    /// A required field is absent or unreadable.
    #[error("{} has no {}", .shape.article(), .field.word())]
    Missing {
        /// The shape.
        shape: ShapeName,
        /// The field.
        field: FieldName,
    },
    /// A transform holds something other than six finite numbers within range.
    #[error("a transform is not a number")]
    NotANumber,
}

/// The shapes a fault names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeName {
    /// `Rect`.
    Rectangle,
    /// `Ellipse`.
    Ellipse,
    /// `Path`.
    Path,
    /// `Text`.
    Text,
    /// `Group`.
    Group,
}

impl ShapeName {
    fn article(self) -> &'static str {
        match self {
            Self::Rectangle => "a rectangle",
            Self::Ellipse => "an ellipse",
            Self::Path => "a path",
            Self::Text => "a text",
            Self::Group => "a group",
        }
    }
}

/// The fields a fault names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldName {
    /// `W`.
    Width,
    /// `H` of a rectangle or text.
    Height,
    /// `Rx`, `Ry`.
    Radius,
    /// `VertList`, `PrimList`.
    Points,
    /// `XForm`.
    Transform,
    /// `CutIndex`.
    Layer,
    /// `Str`.
    Text,
}

impl FieldName {
    fn word(self) -> &'static str {
        match self {
            Self::Width => "width",
            Self::Height => "height",
            Self::Radius => "radius",
            Self::Points => "points",
            Self::Transform => "transform",
            Self::Layer => "layer",
            Self::Text => "text",
        }
    }
}

/// Reads the `.lbrn2` `bytes` (criteria 1 and 13): nothing is fetched or resolved.
///
/// # Errors
/// [`LbrnError::NotLightBurn`] for XML with another root; [`LbrnError::Damaged`] with the first
/// fault and its line for anything that cannot be read whole.
pub fn read_lbrn2(bytes: &[u8]) -> Result<LbrnProject, LbrnError> {
    xml::read(bytes)
}

/// The page size of `project` (criterion 2, `plan.md` R5): its work area, else the shapes' right
/// and top edges (at least the origin) plus [`PAGE_MARGIN_MM`]; each side within the machine
/// work-area limits.
#[must_use]
pub fn page_size(project: &LbrnProject) -> [Length; 2] {
    let [w, h] = project.work_area.map_or_else(
        || {
            let (right, top) = shapes::extent(&project.shapes);
            [
                right.max(0.0) + PAGE_MARGIN_MM,
                top.max(0.0) + PAGE_MARGIN_MM,
            ]
        },
        |[w, h]| [w.as_mm(), h.as_mm()],
    );
    let side = |v: f64| {
        Length::from_mm(v.clamp(
            crate::machine_profile::MIN_WORK_MM,
            crate::machine_profile::MAX_WORK_MM,
        ))
    };
    [side(w), side(h)]
}

/// The map from file millimetres (y up) to the page's millimetres (y down, origin top left) for a
/// page of [`page_size`] (`plan.md` R5): the file's origin at the page's bottom left.
#[must_use]
pub fn file_to_page(project: &LbrnProject) -> Affine {
    let [_, height] = page_size(project);
    Affine::new(1.0, 0.0, 0.0, -1.0, 0.0, height.as_mm())
}
