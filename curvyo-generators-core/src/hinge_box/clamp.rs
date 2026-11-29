//! The hinge box's dependent bounds, applied in the order they depend on each other (spec `0167`
//! criteria 8, 10, 11; ADR 0106 decisions 4 and 5). The Pin hinge never reads a Band-only row,
//! so a hidden value stays as the maker left it (criterion 3).

use curvyo_document_core::Length;
use curvyo_extension_core::ParamValue;

use super::band::back_leaf;
use super::{Hinge, Sizes};
use crate::fields::joints::{self, FingerFit};
use crate::fields::{hollow, material, seat, slits};
use crate::slit_bend::SlitKind;
use crate::values::Values;

/// The thickness range of both hinges (**Proposal**, spec criterion 11).
const THICKNESS: (f64, f64) = (1.5, 6.0);
/// The Pin's Opening angle range (ADR 0106 decision 4).
const PIN_ANGLE: (f64, f64) = (110.0, 150.0);

fn mm(value: f64) -> ParamValue {
    ParamValue::Length(Length::from_mm(value))
}

/// The least Band radius and the most for the outer depth `depth`: at least 2 t and two slit
/// columns of the least spacing, at most what leaves the free leaf 4 t.
fn radius_bounds(v: &Values<'_>, (t, joint, angle): (f64, f64, f64), depth: f64) -> (f64, f64) {
    let kerf = v.mm("kerf");
    let width = v.own("slit_width").unwrap_or(kerf + 0.3).max(kerf + 0.2);
    let kind = match v.choice("slit_pattern").as_str() {
        "wave" => SlitKind::Wave,
        "offset" => SlitKind::Offset,
        _ => SlitKind::Straight,
    };
    let least = slits::least_spacing(kind, width);
    let low = (2.0 * t).max(2.0 * least / angle - t / 2.0);
    let high = (depth - back_leaf(t, joint) - 4.0 * t) / angle - t / 2.0;
    (low, high)
}

/// The Band's radius after its bounds: the depth is raised when no radius fits, a typed one is
/// clamped with its notice, an automatic one (3 t) follows quietly. Returns the radius and its
/// upper bound.
fn band_radius(v: &mut Values<'_>, (t, joint, angle): (f64, f64, f64)) -> (f64, f64) {
    let (low, high) = radius_bounds(v, (t, joint, angle), v.mm("inner_depth") + 2.0 * t);
    if high < low {
        let need = back_leaf(t, joint) + 4.0 * t + angle * (low + t / 2.0) - 2.0 * t;
        v.limit_mm("inner_depth", need, f64::MAX);
    }
    let (low, high) = radius_bounds(v, (t, joint, angle), v.mm("inner_depth") + 2.0 * t);
    let high = high.max(low);
    let radius = match v.own("hinge_radius") {
        Some(_) => {
            v.limit_mm("hinge_radius", low, high);
            v.mm("hinge_radius")
        }
        None => (3.0 * t).clamp(low, high),
    };
    (radius, high)
}

/// Every measure after the clamps, the finger fit and the bounds the sliders show.
pub(crate) fn clamp(v: &mut Values<'_>, hinge: Hinge) -> (Sizes, FingerFit) {
    let smallest = v
        .mm("inner_width")
        .min(v.mm("inner_depth"))
        .min(v.mm("inner_height"));
    v.limit_mm("thickness", THICKNESS.0, THICKNESS.1.min(0.5 * smallest));
    let joint = joints::clamp_fingers(v, smallest);
    let t = v.mm("thickness");
    let mut limits = Vec::new();
    let mut radius = None;
    match hinge {
        Hinge::Pin => {
            v.limit_degrees("hinge_angle", PIN_ANGLE.0, PIN_ANGLE.1);
            // The bearing's glue lobe keeps a thickness of side wall below it.
            v.limit_mm("inner_height", 16.0 * t / 3.0, f64::MAX);
        }
        Hinge::Band => {
            let angle = v.degrees("hinge_angle").to_radians();
            let (r, high) = band_radius(v, (t, joint, angle));
            radius = Some(r);
            limits.push(("hinge_radius", mm(high)));
        }
    }
    let (width, depth, height) = (
        v.mm("inner_width"),
        v.mm("inner_depth"),
        v.mm("inner_height"),
    );
    let ring = v.switch("lid_seat").then(|| {
        let limit = seat::ring_limit(width.min(depth), t);
        if v.own("ring_thickness").is_some() {
            v.limit_mm("ring_thickness", 0.1, limit);
        }
        material::used(v, "ring_thickness", t).min(limit)
    });
    if v.switch("finger_hollow") {
        // Clear of the front wall's corner fingers; at most half the height deep.
        let widest = (width - 2.0 * t).max(5.0);
        let deepest = hollow::limit(v, widest, |half| (height / 2.0).max(half));
        limits.extend(hollow::limits(widest, deepest));
    }
    let fit = joints::fit_fingers(v, [width, depth, height], joint);
    let sizes = Sizes {
        hinge,
        width,
        depth,
        height,
        thickness: t,
        joint,
        clearance: v.mm("clearance"),
        kerf: v.mm("kerf"),
        angle: v.degrees("hinge_angle").to_radians(),
        radius,
        ring,
        hollow: hollow::read(v, true),
        finger: fit.finger.clone(),
        limits,
    };
    (sizes, fit)
}
