//! The plan cache key of one block (ADR 0064 §9): FNV-1a 64 over the bits of everything its plan
//! reads, written out so no dependency and no randomly keyed hasher is involved.

use std::hash::{Hash, Hasher};

use crate::job_input::{BlockInput, BlockSource, LeafGeometry, LeafOutline, PointUm};
use crate::job_motion::Motion;
use crate::job_numbers::BlockNumbers;
use crate::job_raster_plan::RasterSettings;
use crate::operation_options::hatches;
use crate::operation_settings::Role;

/// FNV-1a 64 as a [`Hasher`], so derived `Hash` impls (node ids) feed it.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// The key of the plan of `block` with `numbers`: kind, interval, the hatch options, the Image
/// settings, the cut path settings and path options and every leaf's tabs, own path options and entries
/// (`specs/0139` adrs L10), every leaf's Burns and stroke loops (`specs/0166` B9), the Cut-out margin and every leaf's node, stacking order, coordinates, asset and
/// gradient. For the Engrave kinds also Optimise and the Passes of both sets (they are in the
/// plan, `specs/0174` J9, J10), and with Optimise ON the feeds, the Overscanning and `motion`.
/// Power and the Z offset never change a plan and are left out.
#[must_use]
pub fn plan_fingerprint(block: &BlockInput, numbers: &BlockNumbers, motion: &Motion) -> u64 {
    let mut fnv = Fnv(0xcbf2_9ce4_8422_2325);
    if hatches(numbers.kind) {
        engrave_hash(numbers, motion, &mut fnv);
    }
    numbers.kind.hash(&mut fnv);
    numbers.interval.hash(&mut fnv);
    numbers.picture_interval.hash(&mut fnv);
    numbers.options.crosshatch.hash(&mut fnv);
    numbers.options.bidirectional.hash(&mut fnv);
    numbers.options.scan_angle.hash(&mut fnv);
    numbers.options.image.hash(&mut fnv);
    numbers.options.cut.hash(&mut fnv);
    numbers.options.path.hash(&mut fnv);
    if let BlockSource::Operation { margin, .. } = &block.source {
        margin.as_mm().to_bits().hash(&mut fnv);
    }
    block.leaves.len().hash(&mut fnv);
    for leaf in &block.leaves {
        leaf.node.hash(&mut fnv);
        leaf.stacking.hash(&mut fnv);
        geometry_hash(&leaf.geometry, &mut fnv);
        leaf.cut.hash(&mut fnv);
        leaf.path.hash(&mut fnv);
        leaf.stroke.burn.hash(&mut fnv);
        leaf.stroke.damaged.hash(&mut fnv);
        match &leaf.stroke.outlines {
            Some(outlines) => outlines_hash(outlines, &mut fnv),
            None => usize::MAX.hash(&mut fnv),
        }
    }
    block.cut_out.len().hash(&mut fnv);
    for item in &block.cut_out {
        item.item.hash(&mut fnv);
        item.stacking.hash(&mut fnv);
        item.cut.hash(&mut fnv);
        item.path.hash(&mut fnv);
        item.leaves.len().hash(&mut fnv);
        for leaf in &item.leaves {
            outlines_hash(leaf, &mut fnv);
        }
    }
    fnv.finish()
}

/// What only the plan of an Engrave kind reads.
fn engrave_hash(numbers: &BlockNumbers, motion: &Motion, fnv: &mut Fnv) {
    let options = &numbers.options;
    options.optimise.hash(fnv);
    for role in [Role::Main, Role::Outline] {
        numbers.of(role).passes.hash(fnv);
        if options.optimise {
            numbers.of(role).feed.get().hash(fnv);
        }
    }
    if options.optimise {
        options.overscan.hash(fnv);
        let limits = &motion.limits;
        for value in [
            limits.accel_x.get(),
            limits.accel_y.get(),
            limits.rapid_x.get(),
            limits.rapid_y.get(),
        ] {
            value.hash(fnv);
        }
        motion.laser_mode.hash(fnv);
    }
}

/// The key of the sweeps of one raster item: its rings, its geometry (frame, asset and
/// adjustments, or gradient), the dot settings and the Interval its preset is derived at.
pub(crate) fn raster_fingerprint(
    rings: &[Vec<PointUm>],
    geometry: &LeafGeometry,
    settings: RasterSettings,
    picture_interval: crate::material::Interval,
) -> u64 {
    let mut fnv = Fnv(0xcbf2_9ce4_8422_2325);
    picture_interval.hash(&mut fnv);
    rings.hash(&mut fnv);
    geometry_hash(geometry, &mut fnv);
    settings.image.hash(&mut fnv);
    settings.interval_um.hash(&mut fnv);
    settings.angle_deg.to_bits().hash(&mut fnv);
    settings.bidirectional.hash(&mut fnv);
    fnv.finish()
}

fn geometry_hash(geometry: &LeafGeometry, fnv: &mut Fnv) {
    match geometry {
        LeafGeometry::Outlines(outlines) => {
            0_u8.hash(fnv);
            outlines_hash(outlines, fnv);
        }
        LeafGeometry::Image {
            frame,
            asset,
            pixels,
            adjust,
        } => {
            1_u8.hash(fnv);
            for corner in frame {
                corner.x.to_bits().hash(fnv);
                corner.y.to_bits().hash(fnv);
            }
            asset.hash(fnv);
            pixels.as_ref().map(|p| (p.width, p.height)).hash(fnv);
            adjust.hash(fnv);
        }
        LeafGeometry::Gradient { outlines, gradient } => {
            2_u8.hash(fnv);
            outlines_hash(outlines, fnv);
            let map = gradient.to_gradient();
            for value in [map.a, map.b, map.c, map.d, map.e, map.f] {
                value.to_bits().hash(fnv);
            }
            gradient.is_radial().hash(fnv);
            for stop in gradient.stops().as_slice() {
                (stop.colour.r, stop.colour.g, stop.colour.b, stop.alpha).hash(fnv);
                stop.offset.get().to_bits().hash(fnv);
            }
        }
    }
}

fn outlines_hash(outlines: &[LeafOutline], fnv: &mut Fnv) {
    outlines.len().hash(fnv);
    for outline in outlines {
        outline.closed.hash(fnv);
        outline.anchors.len().hash(fnv);
        for (point, handle_in, handle_out) in &outline.anchors {
            for value in [
                point.x,
                point.y,
                handle_in.x,
                handle_in.y,
                handle_out.x,
                handle_out.y,
            ] {
                value.to_bits().hash(fnv);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_matches_its_reference_value() {
        // FNV-1a 64 of "a" is 0xaf63dc4c8601ec8c.
        let mut fnv = Fnv(0xcbf2_9ce4_8422_2325);
        fnv.write(b"a");
        assert_eq!(fnv.finish(), 0xaf63_dc4c_8601_ec8c);
    }
}
