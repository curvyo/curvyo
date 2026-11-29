//! The laser box: plates with finger joints, kerf compensation, an optional lid, laid out side by
//! side in one row.

pub(crate) mod plates;
mod schema;
#[cfg(test)]
mod tests;

use curvyo_document_core::{Point, Vec2};
use curvyo_extension_core::{GenerateRequest, Generated, Handle, Part};

use crate::fields::joints::{self, FingerFit};
use crate::fields::size;
use crate::joint_layout;
use crate::outline::translated;
use crate::plate::Plate;
use crate::schema::flatten;
use crate::values::Values;
use plates::{Sizes, plain};

pub(crate) use schema::groups;

/// How the lid is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lid {
    None,
    Flat,
    Fingers,
}

/// The plates in layout order: bottom, front, back, left, right and the lid when there is one.
fn plates(sizes: &Sizes, lid: Lid) -> Vec<Plate> {
    let t = sizes.thickness;
    let side = sizes.depth;
    let capped = lid == Lid::Fingers;
    let mut plates = vec![
        sizes.horizontal(),
        sizes.wall(sizes.width, &sizes.finger.0, true, capped),
        sizes.wall(sizes.width, &sizes.finger.0, true, capped),
        sizes.wall(side, &sizes.finger.1, false, capped),
        sizes.wall(side, &sizes.finger.1, false, capped),
    ];
    match lid {
        Lid::None => {}
        Lid::Flat => plates.push(plain(sizes.width, sizes.depth, t, sizes.clearance)),
        Lid::Fingers => plates.push(sizes.horizontal()),
    }
    plates
}

/// The part keys of the plates in layout order (ADR 0082 §10).
const PLATE_KEYS: [&str; 6] = ["bottom", "front", "back", "left", "right", "lid"];

/// The plates in one row, top aligned, centred on the origin, `spacing` apart: their parts and the
/// top-left corner of each.
fn layout(plates: &[Plate], spacing: f64, kerf: f64) -> (Vec<Part>, Vec<Point>) {
    let total: f64 = plates.iter().map(|p| p.width).sum::<f64>()
        + spacing * f64::from(u32::try_from(plates.len() - 1).unwrap_or(0));
    let tallest = plates.iter().map(|p| p.height).fold(0.0, f64::max);
    let (mut x, y) = (-total / 2.0, -tallest / 2.0);
    let mut parts = Vec::new();
    let mut origins = Vec::new();
    for (plate, key) in plates.iter().zip(PLATE_KEYS) {
        origins.push(Point::new(x, y));
        parts.push(Part {
            key: key.into(),
            paths: vec![translated(&plate.outline(kerf), x, y)],
            paint: None,
        });
        x += plate.width + spacing;
    }
    (parts, origins)
}

/// The three size handles on the bottom and the front plate, `half` outside the cut edge.
fn handles(plates: &[Plate], origins: &[Point], half: f64) -> Vec<Handle> {
    let (bottom, front) = (origins[0], origins[1]);
    vec![
        Handle {
            key: "inner_width",
            anchor: Point::new(
                bottom.x + plates[0].width + half,
                bottom.y + plates[0].height / 2.0,
            ),
            direction: Vec2::new(1.0, 0.0),
            rate: 1.0,
        },
        Handle {
            key: "inner_depth",
            anchor: Point::new(bottom.x + plates[0].width / 2.0, bottom.y - half),
            direction: Vec2::new(0.0, -1.0),
            rate: 1.0,
        },
        Handle {
            key: "inner_height",
            anchor: Point::new(
                front.x + plates[1].width / 2.0,
                front.y + plates[1].height + half,
            ),
            direction: Vec2::new(0.0, 1.0),
            rate: 1.0,
        },
    ]
}

/// Generates the box `request` asks for.
pub(crate) fn generate(request: &GenerateRequest<'_>) -> Generated {
    let schema = flatten(groups());
    let mut v = Values::read(&schema, &size::scaled(request, &schema));
    let (iw, id, ih) = (
        v.mm("inner_width"),
        v.mm("inner_depth"),
        v.mm("inner_height"),
    );
    let smallest = iw.min(id).min(ih);
    v.limit_mm("thickness", 0.0, 0.5 * smallest);
    let width = joints::clamp_fingers(&mut v, smallest);
    let (t, kerf, gap) = (v.mm("thickness"), v.mm("kerf"), v.mm("gap"));
    let lid = match v.choice("lid").as_str() {
        "flat" => Lid::Flat,
        "fingers" => Lid::Fingers,
        _ => Lid::None,
    };
    let FingerFit { fitted, finger } = joints::fit_fingers(&mut v, [iw, id, ih], width);
    let sizes = Sizes {
        width: iw + 2.0 * t,
        depth: id + 2.0 * t,
        wall: ih + t + if lid == Lid::Fingers { t } else { 0.0 },
        thickness: t,
        clearance: v.mm("clearance"),
        finger,
    };
    let plates = plates(&sizes, lid);

    let (parts, origins) = layout(&plates, gap + kerf, kerf);
    let handles = handles(&plates, &origins, kerf / 2.0);
    let automatic = joint_layout::used(&v, &fitted, ("finger_width", width));
    let warnings = joint_layout::pattern_warnings(&v);
    let (params, clamps) = v.finish();
    Generated {
        params,
        parts,
        handles,
        clamps,
        automatic,
        states: Vec::new(),
        limits: Vec::new(),
        warnings,
        marks: curvyo_extension_core::Marks::default(),
    }
}

#[cfg(test)]
pub(crate) fn plates_for_tests(sizes_json: &curvyo_extension_core::StoredParams) -> Vec<Plate> {
    use crate::fingers::Split;
    let schema = flatten(groups());
    let mut v = Values::read(&schema, sizes_json);
    let (iw, id, ih) = (
        v.mm("inner_width"),
        v.mm("inner_depth"),
        v.mm("inner_height"),
    );
    let t = v.mm("thickness");
    let fw = v.mm("finger_width");
    let lid = match v.choice("lid").as_str() {
        "flat" => Lid::Flat,
        "fingers" => Lid::Fingers,
        _ => Lid::None,
    };
    v.limit_mm("kerf", 0.0, t);
    plates(
        &Sizes {
            width: iw + 2.0 * t,
            depth: id + 2.0 * t,
            wall: ih + t + if lid == Lid::Fingers { t } else { 0.0 },
            thickness: t,
            clearance: v.mm("clearance"),
            finger: (
                Split::equal(iw, fw),
                Split::equal(id, fw),
                Split::equal(ih, fw),
            ),
        },
        lid,
    )
}
