//! Converts a path's stored anchor points between its local frame and the page through its placement.
//!
//! A path may hold one atomic placement register (stored key `spiro_transform`, the key of
//! ADR 0053 kept so no file needs a migration), the map from its local anchor coordinates to the
//! document (ADR s5nn Decision 1). A Spiro path keeps a full affine there and its snapshot stays
//! local; on a Bézier or B-spline path it is a pure translation, and its snapshot is flattened
//! into page coordinates at decode. [`LocalPoint`] is the only type the anchor `point` register
//! is read and written as, so a missed conversion is a compile error, not a silent offset.

use loro::{LoroMap, LoroValue};

use crate::units::{Point, Vec2};
use crate::{Affine, CurveKind, CurveKindError, Document, NodeId};

pub(crate) const KEY: &str = "spiro_transform";

/// How far each entry of the linear part of a Bézier or B-spline placement may be from the
/// identity's; anything further is damage (ADR s5nn Decision 1).
pub(crate) const PLACEMENT_LINEAR_TOLERANCE: f64 = 1e-12;

/// A point in millimetres in the local frame of one path: what an anchor's `point` register holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LocalPoint(Point);

impl LocalPoint {
    /// The vector from `self` to `other`, the same in the local frame and on the page.
    pub(crate) fn vector_to(self, other: Self) -> Vec2 {
        self.0.vector_to(other.0)
    }

    /// `self` moved by `offset`, the same vector in the local frame as on the page.
    pub(crate) fn translated(self, offset: Vec2) -> Self {
        Self(self.0.translated(offset))
    }
}

/// How the anchor points of one path convert between its registers and its snapshot: the
/// translation of a Bézier or B-spline placement, the identity for a Spiro path (whose snapshot
/// keeps local controls and the full affine, ADR 0053) and for a path without a placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PathPlacement {
    offset: Vec2,
}

impl PathPlacement {
    /// No placement: local coordinates are page coordinates.
    pub(crate) const IDENTITY: Self = Self { offset: Vec2::ZERO };

    /// The conversion of the path whose meta map is `meta`.
    pub(crate) fn of(meta: &LoroMap) -> Self {
        if crate::curve_kind::read(meta) == Some(CurveKind::Spiro) {
            return Self::IDENTITY;
        }
        read(meta)
            .flatten()
            .map_or(Self::IDENTITY, |placement| Self {
                offset: Vec2::new(placement.e, placement.f),
            })
    }

    /// `point` of the snapshot as its register stores it.
    pub(crate) fn to_local(self, point: Point) -> LocalPoint {
        LocalPoint(Point::new(point.x - self.offset.x, point.y - self.offset.y))
    }

    /// The stored `point` as the snapshot shows it.
    pub(crate) fn to_page(self, point: LocalPoint) -> Point {
        point.0.translated(self.offset)
    }
}

/// Reads an anchor map's `point` register; a missing or malformed value reads as the origin.
pub(crate) fn read_point(map: &LoroMap) -> LocalPoint {
    LocalPoint(
        crate::path_codec::read_xy(map, crate::path_codec::KEY_POINT)
            .map_or(Point::new(0.0, 0.0), |(x, y)| Point::new(x, y)),
    )
}

/// Writes an anchor map's `point` register.
pub(crate) fn write_point(map: &LoroMap, point: LocalPoint) {
    // invariant: inserting a plain value under a known key on an attached map cannot fail.
    #[allow(clippy::unwrap_used)]
    map.insert(crate::path_codec::KEY_POINT, vec![point.0.x, point.0.y])
        .unwrap();
}

/// The placement register of a path: `Some(None)` when absent (the identity), `None` when damaged:
/// not six finite numbers or not invertible, or, on a Bézier or B-spline path, an entry beyond
/// [`crate::affine::MATRIX_ENTRY_LIMIT`] or a linear part that is not the identity within
/// [`PLACEMENT_LINEAR_TOLERANCE`].
#[allow(clippy::option_option)] // Distinguish absent identity from malformed data.
pub(crate) fn read(meta: &LoroMap) -> Option<Option<Affine>> {
    let Some(value) = meta.get(KEY) else {
        return Some(None);
    };
    let LoroValue::List(values) = value.get_deep_value() else {
        return None;
    };
    if values.len() != 6 {
        return None;
    }
    let mut entries = [0.0; 6];
    for (entry, value) in entries.iter_mut().zip(values.iter()) {
        *entry = crate::path_codec::as_f64(value)?;
    }
    let matrix = Affine::try_from(entries).ok()?;
    // A Spiro placement keeps the rule of ADR 0053, which files of formats 42 to 104 were saved
    // under.
    if crate::curve_kind::read(meta)? == CurveKind::Spiro {
        return Some(Some(matrix));
    }
    let translation = Affine::translation(Vec2::new(matrix.e, matrix.f));
    (matrix.is_within_limit() && matrix.approx_eq(translation, PLACEMENT_LINEAR_TOLERANCE))
        .then_some(Some(matrix))
}

pub(crate) fn write(meta: &LoroMap, matrix: Affine) {
    let values: Vec<_> = matrix
        .to_array()
        .into_iter()
        .map(LoroValue::Double)
        .collect();
    // invariant: the attached path metadata accepts a plain list value.
    #[allow(clippy::unwrap_used)]
    meta.insert(KEY, LoroValue::from(values)).unwrap();
}

impl Document {
    /// The anchor conversion of the path `path`.
    ///
    /// # Errors
    /// [`crate::PathEditError::NoSuchPath`] if `path` is not a live path.
    pub(crate) fn placement_of(&self, path: NodeId) -> Result<PathPlacement, crate::PathEditError> {
        Ok(PathPlacement::of(&self.path_parts(path)?.0))
    }

    /// Raises the root `format_version` to this build's in a reserved commit before an edit that
    /// writes data an older build cannot read (a placement, ADR s5nn Decision 6); nothing is
    /// written when it is already there. Runs before the edit's own writes.
    pub(crate) fn ensure_current_format(&self) {
        self.commit_migration(|document| {
            let root = document.loro().get_map(crate::document::ROOT_MAP);
            let current = root
                .get(crate::document::KEY_FORMAT_VERSION)
                .map(|value| value.get_deep_value());
            if !matches!(current, Some(LoroValue::I64(value)) if value >= i64::from(crate::CURRENT_FORMAT_VERSION))
            {
                // invariant: the attached root map accepts an integer format version.
                #[allow(clippy::unwrap_used)]
                root.insert(
                    crate::document::KEY_FORMAT_VERSION,
                    crate::CURRENT_FORMAT_VERSION,
                )
                .unwrap();
            }
        });
    }

    /// Replaces a Spiro path's local-to-document placement in one history step.
    ///
    /// # Errors
    /// Rejects shared documents, missing paths, non-Spiro paths and invalid placements.
    pub fn set_spiro_transform(&self, id: NodeId, matrix: Affine) -> Result<(), CurveKindError> {
        if self.extended_edits_blocked() {
            return Err(CurveKindError::Shared);
        }
        let (meta, _) = self.path_parts(id)?;
        if crate::curve_kind::read(&meta) != Some(CurveKind::Spiro)
            || !matrix.is_finite()
            || matrix.inverse_representable().is_none()
        {
            return Err(CurveKindError::NeedsConversion);
        }
        self.ensure_current_format();
        write(&meta, matrix);
        self.commit_with_label("set_spiro_transform");
        Ok(())
    }
}

#[cfg(test)]
#[path = "path_placement_tests.rs"]
mod tests;
