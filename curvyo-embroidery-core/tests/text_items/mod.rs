//! Text items for the lettering tests (`specs/0160-embroidery` criteria 158 to 160, 166): a
//! string laid out by the text engine in a font shipped with the app, each glyph's contours as
//! the outlines of one letter, placed in page mm.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, dead_code)]

use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{ItemOutline, ItemSewing, Lettering, Mm, PlanItem};
use curvyo_text_core::{FaceStore, LayoutOptions, layout};
use kurbo::{BezPath, PathEl};

/// Source Sans 3 Regular, the app's included sans (OFL-1.1).
pub const SANS: &[u8] =
    include_bytes!("../../../frontend/public/fonts/source-sans-3/SourceSans3-Regular.otf");
/// EMS Readability, a single-line SVG font shipped with the app (OFL-1.1).
pub const SINGLE_LINE: &[u8] =
    include_bytes!("../../../frontend/public/fonts/ems-readability/EMSReadability.svg");

/// `path`'s contours as outlines, each moved by `at` (page mm).
/// An outline being read: its anchors and the last on-curve point.
type Open = Option<(Vec<(Point, Vec2, Vec2)>, kurbo::Point)>;

fn contours(path: &BezPath, at: (f64, f64)) -> Vec<ItemOutline> {
    let p = |q: kurbo::Point| Point::new(q.x + at.0, q.y + at.1);
    let v = |a: kurbo::Point, b: kurbo::Point| Vec2::new(a.x - b.x, a.y - b.y);
    let mut out: Vec<ItemOutline> = Vec::new();
    let mut current: Open = None;
    let finish = |current: &mut Open, out: &mut Vec<ItemOutline>, closed: bool| {
        if let Some((mut anchors, _)) = current.take() {
            if closed && anchors.len() > 1 {
                let last = anchors[anchors.len() - 1];
                if (last.0.x - anchors[0].0.x).abs() < 1e-9
                    && (last.0.y - anchors[0].0.y).abs() < 1e-9
                {
                    anchors[0].1 = last.1;
                    anchors.pop();
                }
            }
            if anchors.len() >= 2 {
                out.push(ItemOutline { anchors, closed });
            }
        }
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(q) => {
                finish(&mut current, &mut out, false);
                current = Some((vec![(p(q), Vec2::ZERO, Vec2::ZERO)], q));
            }
            PathEl::LineTo(q) => {
                if let Some((anchors, last)) = current.as_mut() {
                    anchors.push((p(q), Vec2::ZERO, Vec2::ZERO));
                    *last = q;
                }
            }
            PathEl::CurveTo(c1, c2, q) => {
                if let Some((anchors, last)) = current.as_mut() {
                    if let Some(prev) = anchors.last_mut() {
                        prev.2 = v(c1, *last);
                    }
                    anchors.push((p(q), v(c2, q), Vec2::ZERO));
                    *last = q;
                }
            }
            PathEl::QuadTo(c, q) => {
                if let Some((anchors, last)) = current.as_mut() {
                    let c1 = *last + (c - *last) * (2.0 / 3.0);
                    let c2 = q + (c - q) * (2.0 / 3.0);
                    if let Some(prev) = anchors.last_mut() {
                        prev.2 = v(c1, *last);
                    }
                    anchors.push((p(q), v(c2, q), Vec2::ZERO));
                    *last = q;
                }
            }
            PathEl::ClosePath => finish(&mut current, &mut out, true),
        }
    }
    finish(&mut current, &mut out, false);
    out
}

/// `text` in `font` with the capital H `size` mm high, its first baseline's left end at `at`
/// (page mm), with `options`: each glyph one letter in layout order.
pub fn text_item_with(
    font: &[u8],
    text: &str,
    size: f64,
    at: (f64, f64),
    options: &LayoutOptions,
) -> PlanItem {
    let mut store = FaceStore::default();
    let key = store.add(font.to_vec(), 0).unwrap();
    let face = store.get(&key).unwrap();
    let laid = layout(face, text, curvyo_text_core::Mm(size), options).unwrap();
    let mut outlines = Vec::new();
    let mut letters = Vec::new();
    for path in laid.glyph_paths(face) {
        let mine = contours(&path, at);
        letters.push(mine.len());
        outlines.extend(mine);
    }
    PlanItem {
        outlines,
        stroke_width: Mm::new(0.4).unwrap(),
        width_points: Vec::new(),
        stacking: 0,
        guide: None,
        centre: None,
        sewing: ItemSewing::default(),
        lettering: Some(Lettering {
            letters,
            single_line: face.kind() == curvyo_text_core::FaceKind::SingleLine,
        }),
    }
}

/// [`text_item_with`] with the default layout.
pub fn text_item(font: &[u8], text: &str, size: f64, at: (f64, f64)) -> PlanItem {
    text_item_with(font, text, size, at, &LayoutOptions::default())
}
