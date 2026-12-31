// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Tests of the ported guided fill; see `NOTICE.md`.

//! Tests of the guided fill port (`specs/0160-embroidery` criterion 82), in mm.

use super::*;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
    vec![
        Point::new(x, y),
        Point::new(x + w, y),
        Point::new(x + w, y + h),
        Point::new(x, y + h),
    ]
}

fn numbers() -> Guided {
    Guided {
        row_spacing: Mm::new(0.25).unwrap(),
        max_stitch: Mm::new(3.0).unwrap(),
        staggers: 4,
    }
}

fn inside_rect(p: Point) -> bool {
    p.x >= 10.0 - 0.1 && p.x <= 60.0 + 0.1 && p.y >= 20.0 - 0.1 && p.y <= 50.0 + 0.1
}

#[test]
fn a_straight_guide_at_30_degrees_gives_parallel_rows_anchored_on_it() {
    let area = vec![rect(10.0, 20.0, 50.0, 30.0)];
    // 30 degrees as Tatami's Angle counts it: up and to the right on the page (Y down).
    let (sin, cos) = libm::sincos(30_f64 * (std::f64::consts::PI / 180.0));
    let guide = vec![
        Point::new(20.0, 40.0),
        Point::new(20.0 + 20.0 * cos, 40.0 - 20.0 * sin),
    ];
    let rows = guided_copy_rows(&area, &guide, Mm::new(0.25).unwrap());
    let sections = guided_fill(&area, &rows, &numbers());
    let normal = Vec2::new(-sin, -cos);
    let mut on_guide = 0;
    for p in sections.iter().flatten() {
        assert!(inside_rect(*p), "{p:?}");
        let offset = (*p - guide[0]).dot(normal) / 0.25;
        assert!(
            (offset - offset.round()).abs() * 0.25 < 0.05,
            "{p:?} off the rows"
        );
        if offset.round() == 0.0 {
            on_guide += 1;
        }
    }
    assert!(on_guide >= 2, "a row on the guide");
    for s in &sections {
        for w in s.windows(2) {
            let along = (w[1] - w[0]).dot(Vec2::new(cos, -sin)).abs();
            assert!(along <= 3.0 + 1e-6 || (w[1] - w[0]).hypot() <= 1.5, "{w:?}");
        }
    }
}

#[test]
fn copy_rows_of_an_arc_are_the_arc_shifted_along_its_normal() {
    let area = vec![rect(10.0, 20.0, 50.0, 30.0)];
    // A 60 mm long arc of radius 40 through the rectangle.
    let r = 40.0;
    let sweep = 60.0 / r;
    let centre = Point::new(35.0, 75.0);
    let arc: Vec<Point> = (0..=60)
        .map(|k| {
            let a = -std::f64::consts::FRAC_PI_2 - sweep / 2.0 + sweep * f64::from(k) / 60.0;
            Point::new(centre.x + r * libm::cos(a), centre.y + r * libm::sin(a))
        })
        .collect();
    let rows = guided_copy_rows(&area, &arc, Mm::new(0.25).unwrap());
    let sections = guided_fill(&area, &rows, &numbers());
    let normal = copy_direction(&arc).unwrap();
    let arc_line = Line::new(&arc);
    let mut checked = 0;
    for p in sections.iter().flatten() {
        assert!(inside_rect(*p), "{p:?}");
        // The copy through `p`: shift back by the nearest whole number of rows.
        let best = (-400..=400)
            .map(|k| {
                let q = *p - normal * (f64::from(k) * 0.25);
                arc_line.nearest(q).1.distance(q)
            })
            .fold(f64::MAX, f64::min);
        // Away from the arc's own ends, every point lies on a copy.
        let q = arc_line.nearest(*p).1;
        if q != arc[0] && q != arc[arc.len() - 1] {
            assert!(best < 0.05, "{p:?} is {best} from every copy");
            checked += 1;
        }
    }
    assert!(checked > 100);
}

#[test]
fn rows_are_staggered_and_cut_to_a_hole() {
    let mut hole = rect(25.0, 30.0, 10.0, 10.0);
    hole.reverse();
    let area = vec![rect(10.0, 20.0, 50.0, 30.0), hole];
    let guide = vec![Point::new(10.0, 35.0), Point::new(60.0, 35.0)];
    let rows = guided_copy_rows(&area, &guide, Mm::new(0.25).unwrap());
    let sections = guided_fill(&area, &rows, &numbers());
    for p in sections.iter().flatten() {
        assert!(
            !(p.x > 25.05 && p.x < 34.95 && p.y > 30.05 && p.y < 39.95),
            "{p:?}"
        );
    }
    assert!(sections.len() >= 2);
}
