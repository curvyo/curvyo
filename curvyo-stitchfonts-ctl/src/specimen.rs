//! The specimen picture of a catalogue font (`specs/0160-embroidery` criterion 177, `adrs.md`
//! EM67): its name and a sample line set from the written `.ttf` through the text engine, as SVG
//! path data in whole font units.

use std::fmt::Write as _;

use curvyo_text_core::{Face, LayoutOptions, Mm, layout};
use kurbo::{BezPath, PathEl, Point, Shape};

/// The sample line before it is cut to the characters the font has.
const SAMPLE: &str = "AaBbCc 0123";

/// `text` without the characters `face` has no glyph for (spaces kept, runs of spaces folded).
fn present(face: &Face, text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|&c| c == ' ' || face.glyph_for(c) != 0)
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The two lines the pictures show: the font's name and the sample, each cut to the characters
/// the font has; a sample left empty becomes the font's first characters (Proposal).
#[must_use]
pub fn sample_lines(face: &Face, name: &str, chars: &[char]) -> (String, String) {
    let sample = present(face, SAMPLE);
    let sample = if sample.is_empty() {
        chars
            .iter()
            .filter(|c| !c.is_whitespace())
            .take(12)
            .collect()
    } else {
        sample
    };
    (present(face, name), sample)
}

fn number(out: &mut String, v: f64) {
    // Whole font units; -0 prints as 0.
    let r = v.round() + 0.0;
    let _ = write!(out, "{r}");
}

fn point(out: &mut String, p: Point) {
    number(out, p.x);
    out.push(' ');
    number(out, p.y);
}

/// `paths` as SVG path data in whole units.
fn path_data(paths: &[BezPath]) -> String {
    let mut d = String::new();
    for el in paths.iter().flat_map(BezPath::elements) {
        if !d.is_empty() {
            d.push(' ');
        }
        match *el {
            PathEl::MoveTo(p) => {
                d.push('M');
                point(&mut d, p);
            }
            PathEl::LineTo(p) => {
                d.push('L');
                point(&mut d, p);
            }
            PathEl::QuadTo(a, p) => {
                d.push('Q');
                point(&mut d, a);
                d.push(' ');
                point(&mut d, p);
            }
            PathEl::CurveTo(a, b, p) => {
                d.push('C');
                point(&mut d, a);
                d.push(' ');
                point(&mut d, b);
                d.push(' ');
                point(&mut d, p);
            }
            PathEl::ClosePath => d.push('Z'),
        }
    }
    d
}

/// The specimen of the outline font `face` (`units_per_em` units) showing `lines`: one path,
/// `viewBox` in font units, no fill colour.
#[must_use]
pub fn specimen_svg(face: &Face, units_per_em: u16, lines: &(String, String)) -> String {
    let text = format!("{}\n{}", lines.0, lines.1);
    // One mm of text space is one font unit.
    let size = Mm(face.metrics().cap_height * f64::from(units_per_em));
    let paths = layout(face, text.trim(), size, &LayoutOptions::default())
        .map(|laid| laid.glyph_paths(face))
        .unwrap_or_default();
    let bbox = paths
        .iter()
        .map(Shape::bounding_box)
        .reduce(|a, b| a.union(b))
        .unwrap_or_default();
    let mut view = String::new();
    for v in [bbox.x0.floor(), bbox.y0.floor()] {
        number(&mut view, v);
        view.push(' ');
    }
    number(&mut view, (bbox.x1.ceil() - bbox.x0.floor()).max(1.0));
    view.push(' ');
    number(&mut view, (bbox.y1.ceil() - bbox.y0.floor()).max(1.0));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{view}\"><path d=\"{}\"/></svg>\n",
        path_data(&paths)
    )
}
