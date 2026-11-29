//! The outlines of the outline brushes (criteria 2, 6, 8).

use curvyo_document_core::{Angle, Length, Point};
use curvyo_geometry_core::{StrokeSample, fit_stroke, signed_area_mm2};

use super::*;

/// A straight stroke 100 mm along x, sampled every mm at width `w`.
fn straight(w: f64) -> FittedStroke {
    let samples: Vec<StrokeSample> = (0..=100)
        .map(|i| StrokeSample {
            point: Point::new(f64::from(i), 0.0),
            width: Length::from_mm(w),
        })
        .collect();
    let mut fitted = fit_stroke(&samples, Length::from_mm(0.4), None).unwrap();
    fitted.width = Length::from_mm(w);
    fitted
}

fn area(outlines: &[(Vec<NewAnchor>, bool)]) -> f64 {
    // Lines and arcs only matter here: the polygon of the nodes is enough for lines; arcs are
    // flattened by their handles' midpoints, which is good to 1 % on a half circle.
    outlines
        .iter()
        .map(|(anchors, _)| {
            let mut points = Vec::new();
            for (i, a) in anchors.iter().enumerate() {
                let b = &anchors[(i + 1) % anchors.len()];
                for s in 0..16 {
                    let t = f64::from(s) / 16.0;
                    let u = 1.0 - t;
                    let (p0, p3) = (a.point, b.point);
                    let p1 = Point::new(p0.x + a.handle_out.x, p0.y + a.handle_out.y);
                    let p2 = Point::new(p3.x + b.handle_in.x, p3.y + b.handle_in.y);
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    points.push(Point::new(
                        w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                        w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
                    ));
                }
            }
            signed_area_mm2(&points)
        })
        .sum::<f64>()
        .abs()
}

#[test]
fn calligraphy_writes_the_swept_nib_as_one_closed_outline() {
    let mut minter = AnchorIdMinter::new(7);
    let outlines = brush_outlines(
        &straight(2.0),
        Brush::Calligraphy,
        Angle::from_radians(std::f64::consts::FRAC_PI_2),
        &mut minter,
    )
    .unwrap();
    assert_eq!(outlines.len(), 1);
    assert!(outlines[0].1);
    // A vertical nib 2 mm by 0.3 mm swept 100 mm along x: 100.3 mm by 2 mm.
    assert!(
        (area(&outlines) - 200.6).abs() < 0.05,
        "{}",
        area(&outlines)
    );
}

#[test]
fn marker_writes_the_round_stroke_area() {
    let mut minter = AnchorIdMinter::new(7);
    let outlines = brush_outlines(
        &straight(2.0),
        Brush::Marker,
        Angle::from_radians(0.0),
        &mut minter,
    )
    .unwrap();
    assert_eq!(outlines.len(), 1);
    let expected = 200.0 + std::f64::consts::PI;
    assert!(
        (area(&outlines) - expected).abs() < 0.05,
        "{}",
        area(&outlines)
    );
    let ids: std::collections::HashSet<_> = outlines[0].0.iter().map(|a| a.id).collect();
    assert_eq!(ids.len(), outlines[0].0.len());
}

#[test]
fn round_is_no_outline_brush() {
    let mut minter = AnchorIdMinter::new(7);
    assert_eq!(
        brush_outlines(
            &straight(1.0),
            Brush::Round,
            Angle::from_radians(0.0),
            &mut minter
        ),
        Err(BrushOutlineError::NotAnOutlineBrush)
    );
}

#[test]
fn codes_round_trip() {
    for brush in [Brush::Round, Brush::Calligraphy, Brush::Marker] {
        assert_eq!(Brush::from_code(brush.code()), Some(brush));
    }
    for profile in [
        DrawProfile::Pressure,
        DrawProfile::Preset(WidthPreset::Uniform),
        DrawProfile::Preset(WidthPreset::TaperBoth),
    ] {
        assert_eq!(DrawProfile::from_code(profile.code()), Some(profile));
    }
    assert_eq!(Brush::from_code("felt"), None);
    assert_eq!(Brush::default(), Brush::Round);
    assert_eq!(DrawProfile::default(), DrawProfile::Pressure);
}
