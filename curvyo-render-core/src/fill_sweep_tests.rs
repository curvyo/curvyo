//! The sweep a fill picks draws the same coverage as lyon's default vertical sweep: the same
//! points inside, nothing covered twice (an alpha below one stays even), for wide rows, tall
//! stacks, overlapping rings of a script word and rings with holes.

use lyon::path::Path;
use lyon::tessellation::Orientation;

use super::*;

/// A closed ring of `n` points on an ellipse, counter-clockwise unless `clockwise`.
fn ellipse(
    builder: &mut lyon::path::path::Builder,
    centre: (f32, f32),
    radii: (f32, f32),
    clockwise: bool,
) {
    let points = 24;
    let sign = if clockwise { -1.0 } else { 1.0 };
    for step in 0..points {
        #[allow(clippy::cast_precision_loss)]
        let angle = sign * std::f32::consts::TAU * step as f32 / points as f32;
        let at = lyon::math::point(
            centre.0 + radii.0 * libm::cosf(angle),
            centre.1 + radii.1 * libm::sinf(angle),
        );
        if step == 0 {
            builder.begin(at);
        } else {
            builder.line_to(at);
        }
    }
    builder.end(true);
}

/// Glyph-like rings: `rows` lines of `columns` letters, each an outer ring with a hole; with
/// `joined`, every letter overlaps its neighbours like a script face.
fn text_like(rows: usize, columns: usize, joined: bool) -> Path {
    let mut builder = Path::builder();
    for row in 0..rows {
        for column in 0..columns {
            #[allow(clippy::cast_precision_loss)]
            let c = (column as f32 * 3.0, row as f32 * 5.0);
            let r = if joined { (2.4, 2.0) } else { (1.2, 2.0) };
            ellipse(&mut builder, c, r, false);
            ellipse(&mut builder, c, (r.0 * 0.4, r.1 * 0.4), true);
        }
    }
    builder.build()
}

fn bounds(path: &Path) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in path.iter().flat_map(|event| [event.from(), event.to()]) {
        b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
    }
    b
}

/// How many triangles of `list` hold `(x, y)` strictly inside.
fn cover(list: &DrawList, at: Point) -> usize {
    let side = |from: Point, to: Point| {
        (to.x - from.x) * (at.y - from.y) - (to.y - from.y) * (at.x - from.x)
    };
    list.triangles
        .chunks(3)
        .filter(|corners| {
            let [first, second, third] = [0, 1, 2].map(|k| corners[k].position);
            let sides = [side(first, second), side(second, third), side(third, first)];
            sides.iter().all(|v| *v > 0.0) || sides.iter().all(|v| *v < 0.0)
        })
        .count()
}

/// Every sample point of a grid over the path is covered as often (zero or once) by the picked
/// sweep as by the vertical one.
fn assert_same_coverage(path: &Path) {
    let color = RgbaColor::opaque(0, 0, 0).with_alpha(128);
    let picked = fill(path, color, 0.01);
    let vertical = fill_swept(path, color, 0.01, Orientation::Vertical);
    let (left, top, right, bottom) = bounds(path);
    let (mut x, mut inside) = (f64::from(left) - 0.5, 0);
    while x < f64::from(right) + 0.5 {
        let mut y = f64::from(top) - 0.5;
        while y < f64::from(bottom) + 0.5 {
            let at = Point::new(x, y);
            let (swept, reference) = (cover(&picked, at), cover(&vertical, at));
            assert!(swept <= 1 && reference <= 1, "covered twice at {at:?}");
            assert_eq!(swept, reference, "coverage at {at:?}");
            inside += swept;
            y += 0.373_205;
        }
        x += 0.341_421;
    }
    assert!(inside > 0, "the grid samples the fill");
}

#[test]
fn a_wide_row_of_letters_with_holes() {
    assert_same_coverage(&text_like(1, 40, false));
}

#[test]
fn a_wide_row_of_joined_script_letters() {
    assert_same_coverage(&text_like(1, 40, true));
}

#[test]
fn a_tall_stack_of_lines() {
    assert_same_coverage(&text_like(12, 3, true));
}

#[test]
fn a_block_of_lines() {
    assert_same_coverage(&text_like(4, 8, true));
}

#[test]
fn a_wide_path_sweeps_across_and_a_tall_one_down() {
    assert_eq!(sweep_for(&text_like(1, 40, true)), Orientation::Horizontal);
    assert_eq!(sweep_for(&text_like(12, 3, true)), Orientation::Vertical);
}
