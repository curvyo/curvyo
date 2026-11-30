//! The hinge box: a finger-jointed box with a lid seat frame and a flat lid that turns on a Pin
//! pivot, a slit Band across it or the Pin's pivot in the walls (ADR 0106, spec `0167`).
//!
//! Built in the hinge frame (`side.rs`): x along the hinge wall, y from its outer face to the
//! catch wall, z up; w, d, h the clear inside; one thickness t for every part.

mod band;
mod catch;
mod clamp;
mod ear;
#[cfg(test)]
mod mark_tests;
mod marks;
mod pivot;
mod schema;
mod side;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wall_tests;
mod walls;

use curvyo_document_core::{Length, Point, Vec2};
use curvyo_extension_core::{Edit, GenerateRequest, Generated, Handle, ParamValue, Warning};

use crate::fields::{size, slits};
use crate::fingers::Split;
use crate::joint_layout;
use crate::part_layout::{Piece, Placed, place_rows};
use crate::plate::{Edge, Plate};
use crate::schema::flatten;
use crate::slit_bend::SlitPattern;
use crate::values::Values;
use crate::wall_plates::Hollow;
use pivot::{Pivot, RUNNING_GAP};
use side::Side;

pub(crate) use schema::groups;

/// Which hinge the lid turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hinge {
    Pin,
    Band,
    /// The Pin's pivot turning in an ear of each cheek wall (ADR 0106 Amendment 3).
    Wall,
}

impl Hinge {
    /// The stored hinge; an absent id reads the default (In wall), an unknown id Pin (ADR 0106
    /// decision 11, Amendment 3).
    fn read(v: &Values<'_>) -> Self {
        if v.unknown_choice("hinge") {
            return Self::Pin;
        }
        match v.choice("hinge").as_str() {
            "band" => Self::Band,
            "wall" => Self::Wall,
            _ => Self::Pin,
        }
    }
}

/// The measures every part is built from, after all clamps (millimetres, the angle in radians).
pub(crate) struct Sizes {
    pub(crate) hinge: Hinge,
    /// The wall the lid hinges on; `width` and `depth` are the hinge frame's.
    pub(crate) side: Side,
    /// Whether the lid carries the two lugs of the catch.
    pub(crate) catch: bool,
    /// How far each catch's centre lies from its end of the catch wall.
    pub(crate) catch_inset: f64,
    /// Along the hinge and the catch wall.
    pub(crate) width: f64,
    /// Across the hinge and the catch wall.
    pub(crate) depth: f64,
    pub(crate) height: f64,
    pub(crate) thickness: f64,
    /// The finger width (Joint size), also the Band's side tab.
    pub(crate) joint: f64,
    pub(crate) clearance: f64,
    pub(crate) kerf: f64,
    pub(crate) angle: f64,
    /// The Pin's and In wall's axle hole diameter (at least `pivot::least_hole`).
    pub(crate) hole: f64,
    /// The Band's hinge radius; `None` for the Pin.
    pub(crate) radius: Option<f64>,
    /// The frame's thickness while the lid seat is on.
    pub(crate) ring: Option<f64>,
    /// How far the frame reaches in from the walls (its band width).
    pub(crate) ring_width: f64,
    pub(crate) hollow: Option<Hollow>,
    /// The pieces of the joint edges along the width, the depth and the height.
    pub(crate) finger: (Split, Split, Split),
    /// In wall: the pieces of the two hinge-side vertical joints below the ears; `None` else.
    pub(crate) hinge_run: Option<Split>,
    /// The largest values the dependent bounds allow now (`Generated::limits`).
    pub(crate) limits: Vec<(&'static str, ParamValue)>,
}

impl Sizes {
    /// The Pin's and In wall's pivot.
    pub(crate) fn pivot(&self) -> Pivot {
        Pivot::for_hinge(self.hinge, self.thickness, self.angle, self.hole)
    }

    pub(crate) fn outer_width(&self) -> f64 {
        self.width + 2.0 * self.thickness
    }

    pub(crate) fn outer_depth(&self) -> f64 {
        self.depth + 2.0 * self.thickness
    }
}

/// The part keys of the five plates, in numbering order (ADR 0106 decision 8).
const PLATE_KEYS: [&str; 5] = ["bottom", "front", "back", "left", "right"];

fn plate_piece(plate: &Plate, thickness: f64, role: &'static str) -> Piece {
    Piece::new(vec![plate.contour()], thickness, role)
}

/// The three size handles: width and depth on the bottom (in the page axes), height on the
/// catch wall's top edge between the hollow or the far catch and the edge's right end;
/// `corner` is the bottom's least `x` and `y` in its own coordinates.
fn handles(placed: &[Placed], s: &Sizes, half: f64, corner: (f64, f64)) -> Vec<Handle> {
    let origin = |role: &str| {
        placed
            .iter()
            .find(|p| p.role == role)
            .map_or((0.0, 0.0), |p| p.offset)
    };
    let (bottom, front) = (origin("bottom"), origin("front"));
    // The bottom's own top-left corner: the origin, or elsewhere once it is turned.
    let (left, top) = (bottom.0 + corner.0, bottom.1 + corner.1);
    let (page_w, page_d) = match s.side.keys().0 {
        "inner_width" => (s.outer_width(), s.outer_depth()),
        _ => (s.outer_depth(), s.outer_width()),
    };
    let w = s.outer_width();
    let mut far = s.hollow.map(|hollow| w / 2.0 + hollow.width / 2.0);
    if s.catch {
        far = Some(
            far.unwrap_or(0.0)
                .max(catch::far_end(s.thickness, w, s.catch_inset)),
        );
    }
    let along = far.map_or(w / 2.0, |end| f64::midpoint(end, w));
    vec![
        Handle {
            key: "inner_width",
            anchor: Point::new(left + page_w + half, top + page_d / 2.0),
            direction: Vec2::new(1.0, 0.0),
            rate: 1.0,
        },
        Handle {
            key: "inner_depth",
            anchor: Point::new(left + page_w / 2.0, top - half),
            direction: Vec2::new(0.0, -1.0),
            rate: 1.0,
        },
        Handle {
            key: "inner_height",
            anchor: Point::new(front.0 + along, front.1 - half),
            direction: Vec2::new(0.0, -1.0),
            rate: 1.0,
        },
    ]
}

/// The Band's slit values; a typed spacing keeps two columns on the band.
fn band_pattern(v: &mut Values<'_>, s: &Sizes, radius: f64) -> SlitPattern {
    let band = band::leaves(s, radius, s.outer_depth()).band;
    if v.own("slit_spacing").is_some() {
        v.limit_mm("slit_spacing", 0.0, band / 2.0);
    }
    slits::read(v, (s.thickness, s.kerf, radius), s.outer_width()).0
}

/// The notice of an unknown hinge id, which reads Pin (ADR 0106 decision 11).
fn hinge_warnings(v: &Values<'_>) -> Vec<Warning> {
    v.unknown_choice("hinge")
        .then(|| Warning {
            id: "unknown_hinge",
            pieces: Vec::new(),
            value: None,
            limit: None,
            param: None,
            subject: None,
        })
        .into_iter()
        .collect()
}

/// The lid and the Pin's bearings and discs (In wall: the discs only; none for the Band); the
/// Band's automatic slit values and radius go to `automatic`.
fn turning_parts(
    v: &mut Values<'_>,
    s: &Sizes,
    draft: bool,
    automatic: &mut Vec<(&'static str, ParamValue)>,
) -> (Piece, Vec<Piece>) {
    let t = s.thickness;
    if let (Hinge::Band, Some(radius)) = (s.hinge, s.radius) {
        let pattern = band_pattern(v, s, radius);
        automatic.extend(slits::used(v, &pattern, pattern.spacing.as_mm()));
        if v.mm("hinge_radius") == 0.0 {
            automatic.push(("hinge_radius", ParamValue::Length(Length::from_mm(radius))));
        }
        return (
            Piece::new(band::lid(s, radius, pattern, draft), t, "lid"),
            Vec::new(),
        );
    }
    let pivot = s.pivot();
    if s.hinge != Hinge::Band && v.mm("hinge_hole") == 0.0 {
        automatic.push(("hinge_hole", ParamValue::Length(Length::from_mm(s.hole))));
    }
    let wall = s.height + t;
    let mut small = Vec::new();
    if s.hinge == Hinge::Pin {
        for key in ["bearing-left", "bearing-right"] {
            small.push(Piece::new(pivot.bearing(wall, s.outer_depth()), t, key));
        }
    }
    for key in ["disc-left", "disc-right"] {
        small.push(Piece::new(pivot.disc(s.clearance), t, key));
    }
    let mut lid = if s.hinge == Hinge::Wall {
        ear::lid_plate(&pivot, s.outer_width(), s.outer_depth())
    } else {
        pivot.lid(s.outer_width(), s.outer_depth())
    };
    if s.catch {
        // The lid is a running gap in from the cheek wall's outer face.
        let runs = catch::notches(t, s.outer_width(), s.catch_inset)
            .into_iter()
            .map(|(a, b)| (a - RUNNING_GAP, b - RUNNING_GAP, catch::notch_depth(t)))
            .collect();
        lid.edges[3] = Edge::Runs(runs);
    }
    let lid = if s.hinge == Hinge::Wall {
        Piece::new(vec![ear::lid(&lid, &pivot, s.outer_depth())], t, "lid")
    } else {
        plate_piece(&lid, t, "lid")
    };
    (lid, small)
}

/// The piece of the body plate `key`: In wall, a cheek wall gets its ear and axle hole.
fn body_piece(s: &Sizes, plate: &Plate, key: &'static str) -> Piece {
    match (s.hinge, key) {
        (Hinge::Wall, "left" | "right") => Piece::new(
            ear::cheek(plate, &s.pivot(), key == "left"),
            s.thickness,
            key,
        ),
        _ => plate_piece(plate, s.thickness, key),
    }
}

/// Turns the plan parts, bottom and frame, into the page axes for every side (UX notes §13.2);
/// the walls and the lid stay as built.
fn to_page(body: &mut [Piece], side: Side) {
    let quarters = side.quarters();
    if quarters == 0 {
        return;
    }
    for piece in body
        .iter_mut()
        .filter(|p| matches!(p.role, "bottom" | "ring"))
    {
        piece.contours = piece.contours.iter().map(|c| c.turned(quarters)).collect();
    }
}

/// Generates the hinge box `request` asks for.
pub(crate) fn generate(request: &GenerateRequest<'_>) -> Generated {
    let schema = flatten(groups());
    let mut v = Values::read(&schema, &size::scaled(request, &schema));
    let draft = matches!(request.edit, Some(Edit::Draft));
    let hinge = Hinge::read(&v);
    let (s, fit) = clamp::clamp(&mut v, hinge);
    let mut automatic = Vec::new();
    let (lid, small) = turning_parts(&mut v, &s, draft, &mut automatic);
    if s.catch && v.mm("catch_inset") == 0.0 {
        automatic.push((
            "catch_inset",
            ParamValue::Length(Length::from_mm(s.catch_inset)),
        ));
    }

    let mut body: Vec<Piece> = walls::plates(&s)
        .iter()
        .zip(PLATE_KEYS)
        .map(|(plate, key)| body_piece(&s, plate, key))
        .collect();
    if let Some(ring) = s.ring {
        body.push(walls::frame(&s, ring));
        if v.mm("ring_thickness") == 0.0 {
            automatic.push(("ring_thickness", ParamValue::Length(Length::from_mm(ring))));
        }
        if v.mm("ring_width") == 0.0 {
            automatic.push((
                "ring_width",
                ParamValue::Length(Length::from_mm(s.ring_width)),
            ));
        }
    }
    to_page(&mut body, s.side);
    let rows = [
        vec![&lid],
        body.iter().collect::<Vec<_>>(),
        small.iter().collect::<Vec<_>>(),
    ];
    let placed = place_rows(&rows, s.kerf, v.mm("gap") + s.kerf);
    let corner = body[0].contours[0].bounds();
    let handles = handles(&placed, &s, s.kerf / 2.0, (corner.0, corner.1));
    automatic.extend(joint_layout::used(
        &v,
        &fit.fitted,
        ("finger_width", s.joint),
    ));
    let mut warnings = joint_layout::pattern_warnings(&v);
    warnings.extend(hinge_warnings(&v));
    warnings.extend(side::warnings(&v));
    let (params, clamps) = v.finish();
    let marks = marks::marks(&s, &placed);
    Generated {
        params,
        parts: placed.into_iter().map(|p| p.part).collect(),
        handles,
        clamps,
        automatic,
        states: Vec::new(),
        limits: s.limits.clone(),
        warnings,
        marks,
    }
}

/// The clamped measures of `params`, for the unit tests of the plates.
#[cfg(test)]
pub(crate) fn sizes_for_tests(params: &curvyo_extension_core::StoredParams) -> Sizes {
    let schema = flatten(groups());
    let mut v = Values::read(&schema, params);
    let hinge = Hinge::read(&v);
    clamp::clamp(&mut v, hinge).0
}
