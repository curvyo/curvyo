// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Tests of the ported meander fill; see `NOTICE.md`.

//! Tests of the meander fill port (`specs/0160-embroidery` criterion 83), in mm.

use super::*;
use crate::tiles::meander_tiles;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
    vec![
        Point::new(x, y),
        Point::new(x + w, y),
        Point::new(x + w, y + h),
        Point::new(x, y + h),
    ]
}

fn numbers(seed: u32) -> Meander {
    Meander {
        scale: 1.0,
        angle: Angle::default(),
        stitch_length: Mm::new(2.5).unwrap(),
        seed,
    }
}

/// Whether the segments `a`-`b` and `c`-`d` cross at a point inside both.
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (r, s) = (b - a, d - c);
    let denom = r.cross(s);
    if denom.abs() < 1e-12 {
        return false;
    }
    let t = (c - a).cross(s) / denom;
    let u = (c - a).cross(r) / denom;
    t > 1e-9 && t < 1.0 - 1e-9 && u > 1e-9 && u < 1.0 - 1e-9
}

#[test]
fn a_rectangle_is_one_continuous_line_inside_it_that_never_crosses_itself() {
    for tile in meander_tiles() {
        let area = vec![rect(10.0, 20.0, 60.0, 40.0)];
        let runs = meander_fill(&area, &tile, &numbers(0));
        assert_eq!(runs.len(), 1, "{}: one block", tile.id);
        let run = &runs[0];
        for p in run {
            assert!(
                p.x >= 9.9 && p.x <= 70.1 && p.y >= 19.9 && p.y <= 60.1,
                "{p:?}"
            );
        }
        for w in run.windows(2) {
            assert!(w[0].distance(w[1]) <= 2.5 + 1e-9, "{w:?}");
        }
        for i in 0..run.len() - 1 {
            for j in i + 2..run.len() - 1 {
                assert!(
                    !cross(run[i], run[i + 1], run[j], run[j + 1]),
                    "{}: {i} {j}",
                    tile.id
                );
            }
        }
        // Every point of the area on a 0.5 mm grid lies within one tile cell of a stitch, on the
        // default tile; diamond-square's walk can leave larger holes (`plan.md`, deviations).
        if tile.id != "hexagon" {
            continue;
        }
        let cell = tile.cell_px(1.0) / PX_PER_MM;
        let mut worst: f64 = 0.0;
        let mut y = 20.25;
        while y < 60.0 {
            let mut x = 10.25;
            while x < 70.0 {
                let p = Point::new(x, y);
                worst = worst.max(run.iter().map(|q| q.distance(p)).fold(f64::MAX, f64::min));
                x += 0.5;
            }
            y += 0.5;
        }
        assert!(worst <= cell, "{}: {worst} > {cell}", tile.id);
    }
}

#[test]
fn the_same_seed_repeats_the_path_and_another_seed_changes_it() {
    let tile = &meander_tiles()[0];
    let area = vec![rect(10.0, 20.0, 60.0, 40.0)];
    let a = meander_fill(&area, tile, &numbers(0));
    assert_eq!(a, meander_fill(&area, tile, &numbers(0)));
    assert_ne!(a, meander_fill(&area, tile, &numbers(1)));
}
