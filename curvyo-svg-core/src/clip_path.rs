//! SVG clip paths (`specs/0067-clipping` slice 3, criteria 36 to 41; ADR 0109 §9): the
//! `clip-path="url(#id)"` of a drawn element or group resolved to the outlines of its
//! `<clipPath>`'s children in millimetres, every transform and `objectBoundingBox` applied by the
//! SVG rules. A clip that cannot be placed exactly is ignored without a message (criterion 39).

use kurbo::{Affine, BezPath, Rect, Shape};
use roxmltree::Node;

use crate::drawing::{SvgClip, SvgNode};
use crate::reader::Reader;
use crate::shapes::{ShapeError, attr, leaf_kind};

/// The shapes a `<clipPath>` may hold; `line` draws no area and is passed over.
const SHAPES: [&str; 6] = ["path", "rect", "circle", "ellipse", "polygon", "polyline"];

/// The id `value` names with `url(#id)`; `None` for anything else (another file, a bare name).
fn local_url(value: &str) -> Option<&str> {
    let inner = value.trim().strip_prefix("url(")?.strip_suffix(')')?.trim();
    let inner = inner.trim_matches(|c| c == '"' || c == '\'');
    inner.strip_prefix('#').filter(|id| !id.is_empty())
}

/// The `clip-path` value of `node`, from its attribute or its `style`.
fn clip_path_value<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    attr(node, "clip-path").or_else(|| {
        attr(node, "style")?.split(';').find_map(|declaration| {
            let (name, value) = declaration.split_once(':')?;
            (name.trim() == "clip-path").then(|| value.trim())
        })
    })
}

/// Whether `child` is hidden by `display:none` (attribute or `style`).
fn display_none(child: Node<'_, '_>) -> bool {
    attr(child, "display").map(str::trim) == Some("none")
        || attr(child, "style").is_some_and(|style| {
            style.split(';').any(|d| {
                d.split_once(':')
                    .is_some_and(|(n, v)| n.trim() == "display" && v.trim() == "none")
            })
        })
}

/// The `clip-rule` `node` declares, attribute or `style`.
fn rule_of<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    attr(node, "clip-rule").map(str::trim).or_else(|| {
        attr(node, "style")?.split(';').find_map(|d| {
            let (n, v) = d.split_once(':')?;
            (n.trim() == "clip-rule").then(|| v.trim())
        })
    })
}

fn even_odd(child: Node<'_, '_>, clip: Node<'_, '_>) -> bool {
    rule_of(child).or_else(|| rule_of(clip)) == Some("evenodd")
}

fn transform_of(node: Node<'_, '_>) -> Option<Affine> {
    match attr(node, "transform") {
        None => Some(Affine::IDENTITY),
        Some(text) => text
            .parse::<svgtypes::Transform>()
            .ok()
            .map(|t| Affine::new([t.a, t.b, t.c, t.d, t.e, t.f])),
    }
}

/// Calls `add` with every outline (millimetres) under `node` that has a box here.
fn walk(node: &SvgNode, add: &mut dyn FnMut(BezPath)) {
    match node {
        SvgNode::Group { children, .. } => {
            for child in children {
                walk(child, add);
            }
        }
        SvgNode::Leaf { leaf, .. } => {
            if let Some(path) = leaf.kind.outline_mm() {
                add(path);
            }
        }
        // A picture's size may be its pixels' (read later), and a text's box needs its
        // layout: neither measures here, so their `objectBoundingBox` clip is ignored.
        SvgNode::Image { .. } | SvgNode::Text { .. } => {}
    }
}

/// The box of `node` (its outlines in millimetres) in the user space `matrix` maps to
/// millimetres: what `objectBoundingBox` measures.
fn user_box(node: &SvgNode, matrix: Affine) -> Option<Rect> {
    let inverse = matrix.inverse();
    let mut found: Option<Rect> = None;
    let mut add = |path: BezPath| {
        let user = inverse * path;
        let b = user.bounding_box();
        found = Some(found.map_or(b, |f| f.union(b)));
    };
    walk(node, &mut add);
    found.filter(|b| b.width() > 0.0 && b.height() > 0.0)
}

impl Reader<'_, '_, '_> {
    /// The clip of `node`, read as `read` with `matrix` (its user space to millimetres); `None`
    /// when it has none or the clip is ignored (criterion 39).
    pub(crate) fn clip_of(
        &mut self,
        node: Node<'_, '_>,
        read: &SvgNode,
        matrix: Affine,
        units: &crate::units::Units,
    ) -> Option<SvgClip> {
        let id = local_url(clip_path_value(node)?)?;
        let clip = *self.ids.get(id)?;
        if !self.is(clip, "clipPath") || clip_path_value(clip).is_some() {
            return None;
        }
        let mut space = matrix * transform_of(clip)?;
        if attr(clip, "clipPathUnits").map(str::trim) == Some("objectBoundingBox") {
            let b = user_box(read, matrix)?;
            space *= Affine::new([b.width(), 0.0, 0.0, b.height(), b.x0, b.y0]);
        }
        let mut children = Vec::new();
        for child in clip.children().filter(Node::is_element) {
            let name = child.tag_name().name();
            if name == "line" {
                continue;
            }
            if !self.is_svg(child) || !SHAPES.contains(&name) || display_none(child) {
                return None;
            }
            if clip_path_value(child).is_some() {
                return None;
            }
            let child_matrix = space * transform_of(child)?;
            let kind = match leaf_kind(child, child_matrix, units, &mut self.points) {
                Ok(kind) => kind,
                Err(ShapeError::Skip) => continue,
                Err(ShapeError::Budget) => {
                    self.stopped = true;
                    return None;
                }
            };
            let mut path = kind.outline_mm()?;
            // A clip region is the fill area: every outline closed.
            let mut closed = BezPath::new();
            for el in path.elements() {
                if matches!(el, kurbo::PathEl::MoveTo(_)) && !closed.elements().is_empty() {
                    closed.close_path();
                }
                closed.push(*el);
            }
            if !closed.elements().is_empty() {
                closed.close_path();
            }
            path = closed;
            children.push((path, even_odd(child, clip)));
        }
        (!children.is_empty()).then_some(SvgClip { children })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_url_names_a_clip() {
        assert_eq!(local_url("url(#c1)"), Some("c1"));
        assert_eq!(local_url(" url( '#c1' ) "), Some("c1"));
        assert_eq!(local_url("url(other.svg#c1)"), None);
        assert_eq!(local_url("none"), None);
    }
}
