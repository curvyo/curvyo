//! One parsed Ink/Stitch glyph: its embroidery elements in the layer's order, each with its
//! geometry, its `inkstitch:*` parameters and the commands attached to it (start and end
//! markers), the way upstream's elements read them from the SVG (`specs/0160-embroidery` EM56).

use std::collections::BTreeMap;

use curvyo_svg_core::path_data::{ArcSplit, PathLimits, parse_path_data};
use kurbo::{Affine, BezPath, Point, Shape};
use roxmltree::{Document, Node};

use super::transform::parse_transform;
use crate::limits::{MAX_GLYPH_POINTS, MAX_SVG_COORDINATE};

/// The Ink/Stitch attribute namespace.
const INKSTITCH_NS: &str = "http://inkstitch.org/namespace";
/// The Inkscape namespace (connector ends).
const INKSCAPE_NS: &str = "http://www.inkscape.org/namespaces/inkscape";
/// The `XLink` namespace (`xlink:href`).
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";
/// The prefix of a command symbol's id.
const COMMAND_PREFIX: &str = "#inkstitch_";
/// Arcs within this many design units of the exact curve.
const ARC_TOLERANCE: f64 = 0.01;

/// What an element sews as (upstream: a satin column, a fill, a stroke's running stitch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StitchElementKind {
    /// `inkstitch:satin_column` on a stroked path: rails and rungs.
    Satin,
    /// A filled path.
    Fill,
    /// A stroked path.
    Run,
}

/// A command symbol attached to an element: its name after `inkstitch_` (`starting_point`,
/// `ending_point`, `trim`, ...) and where the symbol sits, in em units.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchCommand {
    /// The command's name.
    pub name: String,
    /// The symbol's position.
    pub at: Point,
}

/// One element of a glyph.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchElement {
    /// How it sews.
    pub kind: StitchElementKind,
    /// Its geometry in em units, y down, the origin on the baseline.
    pub path: BezPath,
    /// Its `inkstitch:*` attributes by local name, values as written.
    pub params: BTreeMap<String, String>,
    /// The commands attached to it.
    pub commands: Vec<StitchCommand>,
}

/// A glyph's elements in the font's own order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StitchGlyph {
    /// The elements; a filled and stroked path gives its fill, then its stroke.
    pub elements: Vec<StitchElement>,
    /// The right edge of its drawing in em units (the advance when the font states none).
    pub right_edge: f64,
}

/// What the walk collects before commands are attached.
#[derive(Default)]
struct Walk {
    elements: Vec<(Option<String>, StitchElement)>,
    symbols: BTreeMap<String, StitchCommand>,
    connectors: Vec<(String, String)>,
    points: usize,
}

/// A presentation property from `style`, else the attribute.
fn style_value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    let from_style = node.attribute("style").and_then(|style| {
        style.split(';').find_map(|decl| {
            let (key, value) = decl.split_once(':')?;
            (key.trim() == name).then(|| value.trim())
        })
    });
    from_style.or_else(|| node.attribute(name)).map(str::trim)
}

fn is_true(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "yes" | "y" | "true" | "t" | "1"
        )
    })
}

fn id_ref(value: Option<&str>) -> Option<String> {
    value.and_then(|v| v.strip_prefix('#')).map(str::to_owned)
}

impl Walk {
    fn path(&mut self, node: Node<'_, '_>, map: Affine) {
        let start = id_ref(node.attribute((INKSCAPE_NS, "connection-start")));
        let end = id_ref(node.attribute((INKSCAPE_NS, "connection-end")));
        if let (Some(start), Some(end)) = (&start, &end) {
            self.connectors.push((start.clone(), end.clone()));
            return;
        }
        let Some(d) = node.attribute("d") else {
            return;
        };
        let limits = PathLimits {
            max_coordinate: MAX_SVG_COORDINATE,
            max_points: MAX_GLYPH_POINTS.saturating_sub(self.points),
            arcs: ArcSplit::Tolerance(ARC_TOLERANCE),
        };
        let Ok(path) = parse_path_data(d, limits) else {
            return;
        };
        self.points += path.elements().len();
        let path = map * path;
        let params: BTreeMap<String, String> = node
            .attributes()
            .filter(|a| a.namespace() == Some(INKSTITCH_NS))
            .map(|a| (a.name().to_owned(), a.value().to_owned()))
            .collect();
        let fill = style_value(node, "fill").unwrap_or("black");
        let filled = fill != "none" && style_value(node, "fill-opacity") != Some("0");
        let stroked = style_value(node, "stroke").is_some_and(|s| s != "none");
        let id = node.attribute("id").map(str::to_owned);
        let mut push = |kind| {
            self.elements.push((
                id.clone(),
                StitchElement {
                    kind,
                    path: path.clone(),
                    params: params.clone(),
                    commands: Vec::new(),
                },
            ));
        };
        if filled {
            push(StitchElementKind::Fill);
        }
        if stroked {
            push(if is_true(params.get("satin_column").map(String::as_str)) {
                StitchElementKind::Satin
            } else {
                StitchElementKind::Run
            });
        }
    }

    fn symbol(&mut self, node: Node<'_, '_>, map: Affine) {
        let href = node
            .attribute((XLINK_NS, "href"))
            .or_else(|| node.attribute("href"));
        let (Some(name), Some(id)) = (
            href.and_then(|h| h.strip_prefix(COMMAND_PREFIX)),
            node.attribute("id"),
        ) else {
            return;
        };
        let number = |key: &str| {
            node.attribute(key)
                .and_then(|v| v.trim().parse::<f64>().ok())
                .unwrap_or(0.0)
        };
        let at = map * Point::new(number("x"), number("y"));
        self.symbols.insert(
            id.to_owned(),
            StitchCommand {
                name: name.to_owned(),
                at,
            },
        );
    }

    fn visit(&mut self, node: Node<'_, '_>, parent: Affine) {
        let own = node
            .attribute("transform")
            .and_then(parse_transform)
            .unwrap_or(Affine::IDENTITY);
        let map = parent * own;
        match node.tag_name().name() {
            "g" => node
                .children()
                .filter(Node::is_element)
                .for_each(|child| self.visit(child, map)),
            "path" => self.path(node, map),
            "use" => self.symbol(node, map),
            _ => {}
        }
    }
}

/// Reads the glyph layer that is the first element of `doc`'s root, the baseline at `baseline`
/// (user units), scaled by `1 / units_per_em`.
pub(super) fn read_glyph(
    doc: &Document<'_>,
    baseline: f64,
    units_per_em: f64,
) -> Option<StitchGlyph> {
    let layer = doc.root_element().children().find(Node::is_element)?;
    let to_em = Affine::scale(1.0 / units_per_em) * Affine::translate((0.0, -baseline));
    let mut walk = Walk::default();
    walk.visit(layer, to_em);
    for (start, end) in std::mem::take(&mut walk.connectors) {
        let (symbol, target) = if walk.symbols.contains_key(&start) {
            (start, end)
        } else {
            (end, start)
        };
        let Some(command) = walk.symbols.get(&symbol) else {
            continue;
        };
        for (id, element) in &mut walk.elements {
            if id.as_deref() == Some(target.as_str()) {
                element.commands.push(command.clone());
            }
        }
    }
    let elements: Vec<StitchElement> = walk
        .elements
        .into_iter()
        .map(|(_, element)| element)
        .filter(|e| !e.commands.iter().any(|c| c.name == "ignore_object"))
        .collect();
    let right_edge = elements
        .iter()
        .map(|e| e.path.bounding_box().x1)
        .fold(0.0_f64, f64::max);
    Some(StitchGlyph {
        elements,
        right_edge,
    })
}
