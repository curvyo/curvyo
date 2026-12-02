//! The glyph index of an Ink/Stitch glyph SVG: each `GlyphLayer-<name>` group's byte range found
//! by a scan of the text, without parsing it, with the root's namespaces, units and the
//! `baseline` guide; one glyph parsed from its range on demand.

use std::fmt::Write as _;
use std::ops::Range;

use curvyo_svg_core::xml_guard::{self, DoctypeRule, GuardLimits};
use roxmltree::Document;

use super::glyph::{StitchGlyph, read_glyph};
use crate::limits::{MAX_FACE_BYTES, MAX_SVG_GLYPHS, MAX_SVG_NODES};

/// The label prefix of a glyph layer.
const LAYER: &str = "GlyphLayer-";

/// The guard's limits for the pieces parsed: the root tag, the named view, one glyph.
pub(super) const PIECE_LIMITS: GuardLimits = GuardLimits {
    max_bytes: MAX_FACE_BYTES,
    max_nodes: MAX_SVG_NODES,
    max_elements: None,
    doctype: DoctypeRule::NoInternalSubset,
};

/// The scanned SVG.
#[derive(Debug)]
pub(super) struct GlyphIndex {
    svg: String,
    /// `<svg ...>` with the root's namespace declarations: opens each parsed piece.
    open: String,
    mm_per_unit: f64,
    baseline: f64,
    layers: Vec<(String, Range<usize>)>,
}

/// A length attribute in millimetres (no unit and `px` are CSS pixels).
fn length_mm(text: &str) -> Option<f64> {
    let text = text.trim();
    let split = text
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(text.len());
    let value: f64 = text[..split].trim().parse().ok()?;
    let unit = match &text[split..] {
        "" | "px" => 25.4 / 96.0,
        "mm" => 1.0,
        "cm" => 10.0,
        "in" => 25.4,
        "pt" => 25.4 / 72.0,
        "pc" => 25.4 / 6.0,
        _ => return None,
    };
    Some(value * unit).filter(|mm| mm.is_finite() && *mm > 0.0)
}

fn view_box(text: &str) -> Option<[f64; 4]> {
    let numbers: Vec<f64> = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let box_: [f64; 4] = numbers.try_into().ok()?;
    (box_[2] > 0.0 && box_[3] > 0.0 && box_.iter().all(|n| n.is_finite())).then_some(box_)
}

/// Decodes the five XML entities and numeric references of an attribute value.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The end (exclusive) of the element whose start tag ends at `tag_end` (its `>`), counting
/// nested `<g>` groups; `None` when it is not closed.
fn group_end(svg: &str, tag_end: usize) -> Option<usize> {
    if svg[..tag_end].ends_with('/') {
        return Some(tag_end + 1);
    }
    let mut depth = 1_usize;
    let mut at = tag_end + 1;
    while let Some(found) = svg[at..].find('<') {
        let here = at + found;
        let tail = &svg[here..];
        if tail.starts_with("<!--") {
            at = here + tail.find("-->")? + 3;
        } else if tail.starts_with("</g>") || tail.starts_with("</g ") {
            depth -= 1;
            let close = here + tail.find('>')? + 1;
            if depth == 0 {
                return Some(close);
            }
            at = close;
        } else if tail.starts_with("<g")
            && tail[2..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')
        {
            let end = here + tail.find('>')?;
            if !svg[..end].ends_with('/') {
                depth += 1;
            }
            at = end + 1;
        } else {
            at = here + 1;
        }
    }
    None
}

/// The glyph layers of `svg`: each name with its group's byte range.
fn scan_layers(svg: &str) -> Option<Vec<(String, Range<usize>)>> {
    let mut layers = Vec::new();
    let mut from = 0;
    while let Some(found) = svg[from..].find(LAYER) {
        let at = from + found;
        from = at + LAYER.len();
        let before = &svg[..at];
        let quote = before.chars().last()?;
        if !(quote == '"' || quote == '\'') || !before[..before.len() - 1].ends_with("label=") {
            continue;
        }
        let start = before.rfind('<')?;
        let tag = &svg[start..at];
        if !tag.starts_with("<g") || tag.contains('>') || !tag[2..].starts_with(char::is_whitespace)
        {
            continue;
        }
        let name_end = from + svg[from..].find(quote)?;
        let name = unescape(&svg[from..name_end]);
        let tag_end = name_end + svg[name_end..].find('>')?;
        let end = group_end(svg, tag_end)?;
        if layers.len() >= MAX_SVG_GLYPHS {
            return None;
        }
        layers.push((name, start..end));
        from = end;
    }
    Some(layers)
}

/// Parses `piece` opened by `open` and closed by `</svg>`.
fn with_piece<T>(
    open: &str,
    piece: &str,
    read: impl FnOnce(&Document<'_>) -> Option<T>,
) -> Option<T> {
    let text = format!("{open}{piece}</svg>");
    let checked = xml_guard::check(text.as_bytes(), PIECE_LIMITS).ok()?;
    let doc = checked.parse().ok()?;
    read(&doc)
}

/// The root's start tag (made empty), its namespaces as an opening tag, and its units.
fn root_info(svg: &str) -> Option<(String, f64, f64)> {
    let start = svg.find("<svg")?;
    let end = start + svg[start..].find('>')?;
    let tag = svg[start..end].trim_end_matches('/');
    let empty = format!("{tag}/>");
    let checked = xml_guard::check(empty.as_bytes(), PIECE_LIMITS).ok()?;
    let doc = checked.parse().ok()?;
    let root = doc.root_element();
    let mut open = String::from("<svg");
    for ns in root.namespaces() {
        let uri = ns.uri().replace('&', "&amp;").replace('"', "&quot;");
        match ns.name() {
            Some(name) if name != "xml" => {
                let _ = write!(open, " xmlns:{name}=\"{uri}\"");
            }
            None => {
                let _ = write!(open, " xmlns=\"{uri}\"");
            }
            Some(_) => {}
        }
    }
    open.push('>');
    let box_ = root.attribute("viewBox").and_then(view_box);
    let width = root.attribute("width").and_then(length_mm);
    let mm_per_unit = match (box_, width) {
        (Some(b), Some(w)) => w / b[2],
        _ => 25.4 / 96.0,
    };
    let height = box_.map(|b| b[1] + b[3]).or_else(|| {
        root.attribute("height")
            .and_then(length_mm)
            .map(|mm| mm / (25.4 / 96.0))
    });
    Some((open, mm_per_unit, height.unwrap_or(0.0)))
}

/// The `baseline` guide's y in user units (Inkscape states guides from the page bottom, y up);
/// 0 when there is none, as upstream.
fn baseline(svg: &str, open: &str, height: f64) -> f64 {
    let Some(start) = svg.find("<sodipodi:namedview") else {
        return 0.0;
    };
    let Some(tag_end) = svg[start..].find('>').map(|e| start + e) else {
        return 0.0;
    };
    let end = if svg[..tag_end].ends_with('/') {
        tag_end + 1
    } else {
        match svg[start..].find("</sodipodi:namedview>") {
            Some(close) => start + close + "</sodipodi:namedview>".len(),
            None => return 0.0,
        }
    };
    with_piece(open, &svg[start..end], |doc| {
        let guide = doc.descendants().find(|n| {
            n.tag_name().name() == "guide"
                && n.attributes()
                    .any(|a| a.name() == "label" && a.value() == "baseline")
        })?;
        let position = guide.attribute("position")?;
        let y: f64 = position.split(',').nth(1)?.trim().parse().ok()?;
        y.is_finite().then_some(height - y)
    })
    .unwrap_or(0.0)
}

impl GlyphIndex {
    /// Scans `svg`; `None` when its root cannot be read.
    pub(super) fn scan(svg: String) -> Option<Self> {
        let (open, mm_per_unit, height) = root_info(&svg)?;
        let baseline = baseline(&svg, &open, height);
        let layers = scan_layers(&svg)?;
        Some(Self {
            svg,
            open,
            mm_per_unit,
            baseline,
            layers,
        })
    }

    pub(super) fn len(&self) -> usize {
        self.layers.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.layers.iter().map(|(name, _)| name.as_str())
    }

    pub(super) const fn mm_per_unit(&self) -> f64 {
        self.mm_per_unit
    }

    /// Layer `at` parsed, in em units of `units_per_em`.
    pub(super) fn parse_glyph(&self, at: usize, units_per_em: f64) -> Option<StitchGlyph> {
        let (_, range) = self.layers.get(at)?;
        with_piece(&self.open, &self.svg[range.clone()], |doc| {
            read_glyph(doc, self.baseline, units_per_em)
        })
    }
}
