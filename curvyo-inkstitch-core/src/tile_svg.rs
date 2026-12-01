// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces what `lib/tiles.py` reads through inkex (`load_svg`,
// `viewport_width`, `viewport_height`, `get_path`, `apply_transforms`, `to_superpath`) with own
// code; see `NOTICE.md`.

//! A meander tile's SVG as `lib/tiles.py` reads it: the viewport, the first `class="para"`
//! element's first three points, and the two ends of every `path` subpath, with the element's
//! and its ancestors' `translate` and `matrix` transforms applied (`adrs.md` EM21).

use kurbo::{Affine, Point};

/// What a tile's SVG holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct TileSvg {
    /// The viewport's width and height in user units.
    pub(crate) viewport: (f64, f64),
    /// The first three points of the parallelogram element, if any.
    pub(crate) para: Option<[Point; 3]>,
    /// The first and last point of every `path` subpath.
    pub(crate) lines: Vec<(Point, Point)>,
}

/// The value of attribute `name` in the tag text `tag`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        let after_trim = after.trim_start();
        if before.is_some_and(char::is_whitespace) && after_trim.starts_with('=') {
            let value = after_trim[1..].trim_start();
            let quote = value.chars().next()?;
            let end = value[1..].find(quote)?;
            return Some(&value[1..=end]);
        }
        rest = after;
    }
    None
}

/// The numbers in `text` (separated by spaces, commas or signs).
fn numbers(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, out: &mut Vec<f64>| {
        if let Ok(v) = current.parse() {
            out.push(v);
        }
        current.clear();
    };
    for c in text.chars() {
        let exponent = current.ends_with(['e', 'E']);
        if c.is_ascii_digit()
            || c == '.'
            || c == 'e'
            || c == 'E'
            || ((c == '-' || c == '+') && exponent)
        {
            if c == '.' && current.contains('.') && !current.contains(['e', 'E']) {
                flush(&mut current, &mut out);
            }
            current.push(c);
        } else if c == '-' || c == '+' {
            flush(&mut current, &mut out);
            current.push(c);
        } else {
            flush(&mut current, &mut out);
        }
    }
    flush(&mut current, &mut out);
    out
}

/// A length attribute in user units (px): a number with `mm` or no unit.
fn length(text: &str) -> Option<f64> {
    let text = text.trim();
    let (value, scale) = text
        .strip_suffix("mm")
        .map_or((text.trim_end_matches("px"), 1.0), |v| (v, 96.0 / 25.4));
    value.trim().parse::<f64>().ok().map(|v| v * scale)
}

/// The transform attribute `text` (`translate`, `matrix`).
#[allow(clippy::many_single_char_names)] // the SVG matrix's own names
fn transform(text: &str) -> Affine {
    let mut out = Affine::IDENTITY;
    for part in text.split(')') {
        let Some((name, args)) = part.split_once('(') else {
            continue;
        };
        let v = numbers(args);
        let t = match (name.trim(), v.as_slice()) {
            ("translate", [x]) => Affine::translate((*x, 0.0)),
            ("translate", [x, y, ..]) => Affine::translate((*x, *y)),
            ("matrix", [a, b, c, d, e, f, ..]) => Affine::new([*a, *b, *c, *d, *e, *f]),
            _ => Affine::IDENTITY,
        };
        out *= t;
    }
    out
}

/// The subpaths of the path data `d` as their point lists (M, L, H, V, Z, absolute and
/// relative; a closed subpath ends on its start, as inkex's superpath does).
fn subpaths(d: &str) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = Vec::new();
    let mut at = Point::ORIGIN;
    let mut start = Point::ORIGIN;
    let mut command = 'M';
    let mut tokens: Vec<(char, Vec<f64>)> = Vec::new();
    let mut text = String::new();
    for c in d.chars() {
        if "MmLlHhVvZz".contains(c) {
            if !text.trim().is_empty() || !tokens.is_empty() || command != 'M' {
                tokens.push((command, numbers(&text)));
            }
            command = c;
            text.clear();
        } else {
            text.push(c);
        }
    }
    tokens.push((command, numbers(&text)));
    for (command, args) in tokens {
        let relative = command.is_ascii_lowercase();
        let base = |at: Point| {
            if relative {
                at.to_vec2()
            } else {
                kurbo::Vec2::ZERO
            }
        };
        match command.to_ascii_uppercase() {
            'M' => {
                for (k, pair) in args.as_chunks::<2>().0.iter().enumerate() {
                    at = Point::new(pair[0], pair[1]) + base(at);
                    if k == 0 {
                        start = at;
                        out.push(vec![at]);
                    } else if let Some(sub) = out.last_mut() {
                        sub.push(at);
                    }
                }
            }
            'L' => {
                for pair in args.as_chunks::<2>().0 {
                    at = Point::new(pair[0], pair[1]) + base(at);
                    if let Some(sub) = out.last_mut() {
                        sub.push(at);
                    }
                }
            }
            'H' => {
                for &x in &args {
                    at = Point::new(if relative { at.x + x } else { x }, at.y);
                    if let Some(sub) = out.last_mut() {
                        sub.push(at);
                    }
                }
            }
            'V' => {
                for &y in &args {
                    at = Point::new(at.x, if relative { at.y + y } else { y });
                    if let Some(sub) = out.last_mut() {
                        sub.push(at);
                    }
                }
            }
            'Z' => {
                if let Some(sub) = out.last_mut() {
                    sub.push(start);
                }
                at = start;
            }
            _ => {}
        }
    }
    out
}

/// The tile SVG `svg` as `lib/tiles.py` reads it.
pub(crate) fn read_tile_svg(svg: &str) -> TileSvg {
    let mut out = TileSvg::default();
    let mut transforms: Vec<Affine> = vec![Affine::IDENTITY];
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        let tag = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        if tag.starts_with('/') {
            if tag.starts_with("/g") || tag.starts_with("/svg") {
                transforms.pop();
            }
            continue;
        }
        if tag.starts_with('!') || tag.starts_with('?') {
            continue;
        }
        let name = tag.split_whitespace().next().unwrap_or_default();
        let closed = tag.ends_with('/');
        let own = transforms.last().copied().unwrap_or_default()
            * attribute(tag, "transform").map_or(Affine::IDENTITY, transform);
        match name {
            "svg" => {
                let view = attribute(tag, "viewBox").map(numbers).unwrap_or_default();
                out.viewport = if let [_, _, w, h] = view.as_slice() {
                    (*w, *h)
                } else {
                    (
                        attribute(tag, "width").and_then(length).unwrap_or(0.0),
                        attribute(tag, "height").and_then(length).unwrap_or(0.0),
                    )
                };
            }
            "path" | "polygon" => {
                let points: Vec<Vec<Point>> = if name == "path" {
                    subpaths(attribute(tag, "d").unwrap_or_default())
                } else {
                    let v = numbers(attribute(tag, "points").unwrap_or_default());
                    vec![
                        v.as_chunks::<2>()
                            .0
                            .iter()
                            .map(|p| Point::new(p[0], p[1]))
                            .collect(),
                    ]
                };
                let points: Vec<Vec<Point>> = points
                    .into_iter()
                    .map(|sub| sub.into_iter().map(|p| own * p).collect())
                    .collect();
                if out.para.is_none()
                    && attribute(tag, "class") == Some("para")
                    && let Some([a, b, c, ..]) = points.first().map(Vec::as_slice)
                {
                    out.para = Some([*a, *b, *c]);
                }
                if name == "path" {
                    for sub in points {
                        if let (Some(&a), Some(&b)) = (sub.first(), sub.last()) {
                            out.lines.push((a, b));
                        }
                    }
                }
            }
            _ => {}
        }
        if (name == "g" || name == "svg") && !closed {
            transforms.push(own);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_data_and_transforms_read_as_inkex_reads_them() {
        let svg = r#"<svg width="6mm" height="6mm" viewBox="0 0 22.677165 22.677165"><g transform="translate(-1,2)"><path d="m 1,1 h 2 v 3" /><path class="para" d="M 0,0 H 4 V 5 H 0 Z"/></g></svg>"#;
        let tile = read_tile_svg(svg);
        assert_eq!(tile.viewport, (22.677_165, 22.677_165));
        assert_eq!(tile.lines[0], (Point::new(0.0, 3.0), Point::new(2.0, 6.0)));
        assert_eq!(
            tile.lines[1],
            (Point::new(-1.0, 2.0), Point::new(-1.0, 2.0))
        );
        assert_eq!(
            tile.para,
            Some([
                Point::new(-1.0, 2.0),
                Point::new(3.0, 2.0),
                Point::new(3.0, 7.0)
            ])
        );
    }
}
