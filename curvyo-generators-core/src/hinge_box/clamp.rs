//! The hinge box's dependent bounds, applied in the order they depend on each other (spec `0167`
//! criteria 8, 10, 11, 22, 28, 38; ADR 0106 decisions 4 and 5, Amendment 2 decisions 4 and 6,
//! Amendment 3 decision 4). The Pin and In wall hinges never read a Band-only row, so a hidden
//! value stays as the maker left it (criterion 3). Every size is read and raised under the key the
//! hinge frame maps it to.

use curvyo_document_core::Length;
use curvyo_extension_core::ParamValue;

use super::band::back_leaf;
use super::catch;
use super::pivot::Pivot;
use super::pivot::{RUNNING_GAP, least_hole};
use super::side::Side;
use super::{Hinge, Sizes};
use crate::fields::joints::{self, FingerFit};
use crate::fields::{hollow, material, slits};
use crate::fingers::Split;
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

/// The Band's radius after its bounds: the frame's depth (stored under `depth_key`) is raised
/// when no radius fits, a typed one is clamped with its notice, an automatic one (3 t) follows
/// quietly. Returns the radius and its upper bound.
fn band_radius(
    v: &mut Values<'_>,
    (t, joint, angle): (f64, f64, f64),
    depth_key: &'static str,
) -> (f64, f64) {
    let (low, high) = radius_bounds(v, (t, joint, angle), v.mm(depth_key) + 2.0 * t);
    if high < low {
        let need = back_leaf(t, joint) + 4.0 * t + angle * (low + t / 2.0) - 2.0 * t;
        v.limit_mm(depth_key, need, f64::MAX);
    }
    let (low, high) = radius_bounds(v, (t, joint, angle), v.mm(depth_key) + 2.0 * t);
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

/// Raises the catch wall's inner size (stored under `key`) so two catches keep 2 t from the
/// corner fingers, each other and the hollow; the catch stays on.
fn catch_room(v: &mut Values<'_>, t: f64, key: &'static str) {
    let least = catch::least_wall(t, v.switch("finger_hollow")) - 2.0 * t;
    v.limit_mm(key, least, f64::MAX);
}

/// Clamps the hollow on a catch wall `width` inside: clear of its corner fingers and, with the
/// catch, 2 t from both catches; at most half the `height` deep. Returns its two limits.
fn hollow_limits(
    v: &mut Values<'_>,
    (width, height, t): (f64, f64, f64),
    catch: Option<f64>,
) -> [(&'static str, ParamValue); 2] {
    let mut widest = (width - 2.0 * t).max(5.0);
    if let Some(inset) = catch {
        widest = widest.min(catch::widest_hollow(t, width + 2.0 * t, inset));
    }
    let deepest = hollow::limit(v, widest, |half| (height / 2.0).max(half));
    hollow::limits(widest, deepest)
}

/// The finger fit over the three inner sizes and, In wall, the hinge-side vertical run below the
/// ears of radius `ear` (a fourth span, ADR 0106 Amendment 3 decision 4) with its pieces.
fn fit(
    v: &mut Values<'_>,
    [width, depth, height]: [f64; 3],
    joint: f64,
    ear: Option<f64>,
) -> (FingerFit, Option<Split>) {
    let (fitted, finger, run) = if let Some(outer) = ear {
        let spans = [width, depth, height, height - outer];
        let (fitted, [across, along, up, run]) = joints::fit_finger_spans(v, spans, joint);
        (fitted, (across, along, up), Some(run))
    } else {
        let spans = [width, depth, height];
        let (fitted, [across, along, up]) = joints::fit_finger_spans(v, spans, joint);
        (fitted, (across, along, up), None)
    };
    (FingerFit { fitted, finger }, run)
}

/// The lid seat frame's material thickness (`None` while the seat is off) and its width: the
/// thickness follows the wall's (at most twice it), the width, how far the frame reaches in from
/// the walls, is its own row; the tabs depend on neither. The widest width goes to `limits`.
fn frame(
    v: &mut Values<'_>,
    t: f64,
    smallest_inner: f64,
    limits: &mut Vec<(&'static str, ParamValue)>,
) -> (Option<f64>, f64) {
    let widest = ((smallest_inner - 2.0 * t) / 2.0).max(t);
    let mut ring_width = (2.0 * t).min(widest);
    let ring = v.switch("lid_seat").then(|| {
        if v.own("ring_thickness").is_some() {
            v.limit_mm("ring_thickness", 0.1, 2.0 * t);
        }
        if v.own("ring_width").is_some() {
            v.limit_mm("ring_width", t, widest);
            ring_width = v.mm("ring_width");
        }
        limits.push(("ring_width", mm(widest)));
        material::used(v, "ring_thickness", t)
    });
    (ring, ring_width)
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
    let side = Side::read(v);
    let (width_key, depth_key) = side.keys();
    let catch = v.switch("catch");
    if catch {
        catch_room(v, t, width_key);
    }
    let mut limits = Vec::new();
    let mut radius = None;
    let mut hole = least_hole(t);
    match hinge {
        Hinge::Pin | Hinge::Wall => {
            // In wall has no stop (Frage 484 A): its Opening angle row is hidden and unused.
            if hinge == Hinge::Pin {
                v.limit_degrees("hinge_angle", PIN_ANGLE.0, PIN_ANGLE.1);
            }
            // The bearing's glue lobe keeps a thickness of side wall below it; the ear keeps
            // the same least height (ADR 0106 Amendment 3 decision 4).
            v.limit_mm("inner_height", 16.0 * t / 3.0, f64::MAX);
            // The ear's ring stays 2 t under the wall's top and the lid's cut-out inside half
            // the depth, so a bigger hole is bounded by both.
            let ring = if hinge == Hinge::Wall {
                t
            } else {
                4.0 * t / 3.0 - RUNNING_GAP
            };
            let room = (v.mm("inner_height") - 2.0 * t).min(v.mm(depth_key) / 2.0);
            let most = (2.0 * (room - ring)).max(hole);
            if v.own("hinge_hole").is_some() {
                v.limit_mm("hinge_hole", hole, most);
                hole = v.mm("hinge_hole");
            }
            limits.push(("hinge_hole", mm(most)));
        }
        Hinge::Band => {
            let angle = v.degrees("hinge_angle") * (core::f64::consts::PI / 180.0);
            let (r, high) = band_radius(v, (t, joint, angle), depth_key);
            radius = Some(r);
            limits.push(("hinge_radius", mm(high)));
        }
    }
    let (width, depth, height) = (v.mm(width_key), v.mm(depth_key), v.mm("inner_height"));
    let (ring, ring_width) = frame(v, t, width.min(depth), &mut limits);
    // Each catch's distance from its wall end: typed values stay between the least and what the
    // wall's length and hollow leave; automatic is 6 t.
    let hollow_on = v.switch("finger_hollow");
    let length = width + 2.0 * t;
    let catch_inset = catch::inset(t, length, hollow_on, v.own("catch_inset"));
    if catch {
        if v.own("catch_inset").is_some() {
            v.limit_mm(
                "catch_inset",
                catch::least_inset(t),
                catch::most_inset(t, length, hollow_on),
            );
        }
        limits.push(("catch_inset", mm(catch::most_inset(t, length, hollow_on))));
    }
    if hollow_on {
        limits.extend(hollow_limits(
            v,
            (width, height, t),
            catch.then_some(catch_inset),
        ));
    }
    let angle = v.degrees("hinge_angle") * (core::f64::consts::PI / 180.0);
    let ear = (hinge == Hinge::Wall).then(|| Pivot::for_hinge(hinge, t, angle, hole).outer);
    let (fit, hinge_run) = fit(v, [width, depth, height], joint, ear);
    let sizes = Sizes {
        hinge,
        side,
        catch,
        catch_inset,
        width,
        depth,
        height,
        thickness: t,
        joint,
        clearance: v.mm("clearance"),
        kerf: v.mm("kerf"),
        angle,
        hole,
        radius,
        ring,
        ring_width,
        hollow: hollow::read(v, true),
        finger: fit.finger.clone(),
        hinge_run,
        limits,
    };
    (sizes, fit)
}
