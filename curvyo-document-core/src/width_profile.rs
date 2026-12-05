//! Independently mergeable width points attached to a path.

use loro::LoroMap;

use crate::{AnchorId, Document, NodeId, PathEditError};

pub(crate) const PREFIX: &str = "width_point.";
/// Persistent mark that CRDT history has contained extended path data.
pub(crate) const HISTORY_MARK: &str = "extended_path_history";

pub(crate) fn history_marker_written(doc: &loro::LoroDoc, since: &loro::VersionVector) -> bool {
    let root = loro::ContainerID::new_root(crate::document::ROOT_MAP, loro::ContainerType::Map);
    // A range that cannot be read may hold the marker.
    let Ok(updates) = doc.export_json_updates(since, &doc.oplog_vv()) else {
        return true;
    };
    updates
        .changes.iter().flat_map(|change| &change.ops).any(|op| {
            op.container == root && matches!(&op.content, loro::JsonOpContent::Map(loro::JsonMapOp::Insert { key, .. }) if key == HISTORY_MARK)
        })
}

/// A width point's stable identity, normalised position and width multiplier.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WidthPoint {
    /// Stable identity minted by the editing peer.
    pub id: AnchorId,
    /// Fraction of the centre-line arc length.
    pub position: f64,
    /// Multiplier of the resolved base stroke width.
    pub multiplier: f64,
}

/// A refused width-point edit.
#[derive(Debug, thiserror::Error)]
pub enum WidthPointError {
    /// The target path no longer exists.
    #[error(transparent)]
    Path(#[from] PathEditError),
    /// The position or multiplier is outside its allowed range.
    #[error("width point position or multiplier is invalid")]
    Invalid,
    /// Shared documents cannot yet safely exchange these points with older peers.
    #[error("width profiles are not available in shared documents yet")]
    Shared,
    /// Profiles currently apply only to a path with a single outline.
    #[error("width profiles require a single-outline path")]
    Compound,
}

fn key(id: AnchorId) -> String {
    format!("{PREFIX}{}", id.to_hex())
}

pub(crate) fn write(meta: &LoroMap, points: &[WidthPoint]) {
    for point in points {
        // invariant: inserting a plain value into an attached map cannot fail.
        #[allow(clippy::unwrap_used)]
        meta.insert(&key(point.id), vec![point.position, point.multiplier])
            .unwrap();
    }
}

pub(crate) fn clear(meta: &LoroMap) {
    let keys: Vec<String> = meta
        .keys()
        .filter(|key| key.starts_with(PREFIX))
        .map(|key| key.to_string())
        .collect();
    for key in keys {
        // invariant: deleting a key from an attached map cannot fail.
        #[allow(clippy::unwrap_used)]
        meta.delete(&key).unwrap();
    }
}

/// A complete profile as `(id, position, multiplier)` triples that a command writes in place of a
/// path's width points (`specs/0158-pen-display` slice 3, ADR 0095 amendment S4).
pub(crate) type ProfilePoints = [(AnchorId, f64, f64)];

/// Checks a complete replacement profile before a command's first write: refused in a shared
/// document when not empty, and every point in range for an open or `closed` path.
pub(crate) fn check_replacement(
    doc: &Document,
    points: &ProfilePoints,
    closed: bool,
) -> Result<(), PathEditError> {
    if !points.is_empty() && doc.extended_edits_blocked() {
        return Err(PathEditError::Shared);
    }
    if points.iter().all(|&(_, at, m)| valid(at, m, closed)) {
        Ok(())
    } else {
        Err(PathEditError::InvalidWidthProfile)
    }
}

/// Replaces the path's width points by `points` (checked by [`check_replacement`]), writing the
/// history marker for a non-empty profile as `set_width_profiles` does; no commit.
pub(crate) fn replace_points(doc: &Document, meta: &LoroMap, points: &ProfilePoints) {
    clear(meta);
    if points.is_empty() {
        return;
    }
    let root = doc.loro().get_map(crate::document::ROOT_MAP);
    if root.get(HISTORY_MARK).is_none() {
        // invariant: writing a plain value to an attached root map cannot fail.
        #[allow(clippy::unwrap_used)]
        root.insert(HISTORY_MARK, true).unwrap();
    }
    for &(id, position, multiplier) in points {
        // invariant: inserting a plain value into an attached map cannot fail.
        #[allow(clippy::unwrap_used)]
        meta.insert(&key(id), vec![position, multiplier]).unwrap();
    }
}

fn valid(position: f64, multiplier: f64, closed: bool) -> bool {
    position.is_finite()
        && position >= 0.0
        && (position < 1.0 || (!closed && position <= 1.0))
        && multiplier.is_finite()
        && multiplier >= 0.0
}

/// The root's extended-history marker: `None` when there is none, else whether it is well formed.
pub(crate) fn history_marker(loro: &loro::LoroDoc) -> Option<bool> {
    let value = loro.get_map(crate::document::ROOT_MAP).get(HISTORY_MARK)?;
    Some(matches!(
        value.get_deep_value(),
        loro::LoroValue::Bool(true)
    ))
}

/// Whether an object's metadata holds width points or an editable curve kind, which a document
/// without the history marker must not.
pub(crate) fn has_extended_meta(meta: &LoroMap) -> bool {
    meta.keys().any(|name| name.starts_with(PREFIX)) || crate::curve_kind::has_extended(meta)
}

pub(crate) fn read(meta: &LoroMap, closed: bool) -> Option<Vec<WidthPoint>> {
    let mut points = Vec::new();
    for name in meta.keys().filter(|name| name.starts_with(PREFIX)) {
        let id = AnchorId::from_hex(name.strip_prefix(PREFIX)?)?;
        if name.as_str() != key(id) {
            return None;
        }
        let (position, multiplier) = crate::path_codec::read_xy(meta, &name)?;
        if !valid(position, multiplier, closed) {
            return None;
        }
        points.push(WidthPoint {
            id,
            position: if position == 0.0 { 0.0 } else { position },
            multiplier,
        });
    }
    points.sort_by(|a, b| {
        a.position
            .total_cmp(&b.position)
            .then(a.id.as_u128().cmp(&b.id.as_u128()))
    });
    Some(points)
}

/// One path's width points for [`Document::set_width_profiles`]: the path and its points as
/// `(id, position, multiplier)`.
pub type PathWidthPoints = (NodeId, Vec<(AnchorId, f64, f64)>);

impl Document {
    /// Removes the width points currently observed on a path in one undoable change.
    ///
    /// # Errors
    /// Returns an error if the path does not exist or belongs to a shared document.
    ///
    /// # Panics
    /// Does not panic in practice: deleting keys from an attached map cannot fail.
    pub fn reset_width_profile(&self, path: NodeId) -> Result<(), WidthPointError> {
        if self.extended_edits_blocked() {
            return Err(WidthPointError::Shared);
        }
        let (meta, _) = self.path_parts(path)?;
        let keys: Vec<_> = meta
            .keys()
            .filter(|name| name.starts_with(PREFIX))
            .collect();
        if !keys.is_empty() {
            for key in keys {
                // invariant: deleting a key from an attached map cannot fail.
                #[allow(clippy::unwrap_used)]
                meta.delete(&key).unwrap();
            }
            self.commit_with_label("reset_width_profile");
        }
        Ok(())
    }

    /// Whether the document's history carries path data older peers cannot interpret.
    #[must_use]
    pub fn has_extended_path_history(&self) -> bool {
        let doc = self.loro();
        if doc
            .get_map(crate::document::ROOT_MAP)
            .get(HISTORY_MARK)
            .is_some()
            || self.object_ids().into_iter().any(|id| {
                self.path_parts(id).is_ok_and(|(meta, _)| {
                    meta.keys().any(|name| name.starts_with(PREFIX))
                        || crate::curve_kind::has_extended(&meta)
                })
            })
        {
            return true;
        }
        history_marker_written(doc, &loro::VersionVector::default())
    }

    /// Removes one width point, if present, in one commit.
    ///
    /// # Errors
    /// Returns an error if the path does not exist.
    ///
    /// # Panics
    /// Does not panic in practice: deleting a key from an attached map cannot fail.
    pub fn remove_width_point(&self, path: NodeId, id: AnchorId) -> Result<(), WidthPointError> {
        if self.extended_edits_blocked() {
            return Err(WidthPointError::Shared);
        }
        let (meta, _) = self.path_parts(path)?;
        let name = key(id);
        if meta.get(&name).is_some() {
            // invariant: deleting a key from an attached map cannot fail.
            #[allow(clippy::unwrap_used)]
            meta.delete(&name).unwrap();
            self.commit_with_label("remove_width_point");
        }
        Ok(())
    }

    /// Reads the path's independently mergeable width points.
    ///
    /// # Errors
    /// Returns an error for a missing path or invalid stored data.
    pub fn width_points(&self, path: NodeId) -> Result<Vec<WidthPoint>, WidthPointError> {
        let (meta, _) = self.path_parts(path)?;
        read(&meta, crate::path_codec::read_closed(&meta)).ok_or(WidthPointError::Invalid)
    }

    /// Adds or updates one width point in a single commit.
    ///
    /// # Errors
    /// Returns an error for a missing path or invalid values.
    ///
    /// # Panics
    /// Does not panic in practice: writing a value to an attached map cannot fail.
    pub fn set_width_point(
        &self,
        path: NodeId,
        id: AnchorId,
        position: f64,
        multiplier: f64,
    ) -> Result<(), WidthPointError> {
        if self.extended_edits_blocked() {
            return Err(WidthPointError::Shared);
        }
        let (meta, _) = self.path_parts(path)?;
        if self.path(path).is_none_or(|path| path.is_compound()) {
            return Err(WidthPointError::Compound);
        }
        if !valid(position, multiplier, crate::path_codec::read_closed(&meta)) {
            return Err(WidthPointError::Invalid);
        }
        let root = self.loro().get_map(crate::document::ROOT_MAP);
        if root.get(HISTORY_MARK).is_none() {
            // invariant: writing a plain value to an attached root map cannot fail.
            #[allow(clippy::unwrap_used)]
            root.insert(HISTORY_MARK, true).unwrap();
        }
        // invariant: inserting a plain value into an attached map cannot fail.
        #[allow(clippy::unwrap_used)]
        meta.insert(&key(id), vec![position, multiplier]).unwrap();
        self.commit_with_label("set_width_point");
        Ok(())
    }

    /// Writes the width points of many paths in one commit: per path its points as
    /// `(id, position, multiplier)`. Every path and value is checked before anything is written,
    /// so an error writes nothing (`specs/0117-centre-lines`, a result of thousands of paths).
    ///
    /// # Errors
    /// Returns an error for a missing or compound path or an invalid value.
    ///
    /// # Panics
    /// Does not panic in practice: writing a value to an attached map cannot fail.
    pub fn set_width_profiles(&self, profiles: &[PathWidthPoints]) -> Result<(), WidthPointError> {
        if self.extended_edits_blocked() {
            return Err(WidthPointError::Shared);
        }
        let mut metas = Vec::with_capacity(profiles.len());
        for (path, points) in profiles {
            let (meta, _) = self.path_parts(*path)?;
            if self.path(*path).is_none_or(|path| path.is_compound()) {
                return Err(WidthPointError::Compound);
            }
            let closed = crate::path_codec::read_closed(&meta);
            if !points.iter().all(|&(_, at, m)| valid(at, m, closed)) {
                return Err(WidthPointError::Invalid);
            }
            metas.push(meta);
        }
        if profiles.iter().all(|(_, points)| points.is_empty()) {
            return Ok(());
        }
        let root = self.loro().get_map(crate::document::ROOT_MAP);
        if root.get(HISTORY_MARK).is_none() {
            // invariant: writing a plain value to an attached root map cannot fail.
            #[allow(clippy::unwrap_used)]
            root.insert(HISTORY_MARK, true).unwrap();
        }
        for (meta, (_, points)) in metas.iter().zip(profiles) {
            for &(id, position, multiplier) in points {
                // invariant: inserting a plain value into an attached map cannot fail.
                #[allow(clippy::unwrap_used)]
                meta.insert(&key(id), vec![position, multiplier]).unwrap();
            }
        }
        self.commit_with_label("set_width_point");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewAnchor, Point};

    #[test]
    fn many_profiles_are_written_in_one_call() {
        let document = Document::new(17);
        let make = |n: u64| {
            document.create_path(
                &[
                    NewAnchor::corner(AnchorId::new(17, n), Point::new(0.0, 0.0)),
                    NewAnchor::corner(AnchorId::new(17, n + 1), Point::new(10.0, 0.0)),
                ],
                false,
            )
        };
        let (a, b) = (make(1), make(3));
        let profiles = vec![
            (
                a,
                vec![
                    (AnchorId::new(17, 10), 0.0, 0.5),
                    (AnchorId::new(17, 11), 1.0, 1.0),
                ],
            ),
            (b, vec![(AnchorId::new(17, 12), 0.5, 0.25)]),
        ];
        document.set_width_profiles(&profiles).unwrap();
        assert_eq!(document.width_points(a).unwrap().len(), 2);
        assert_eq!(document.width_points(b).unwrap().len(), 1);
        let bad = vec![(a, vec![(AnchorId::new(17, 13), 2.0, 1.0)])];
        assert!(matches!(
            document.set_width_profiles(&bad),
            Err(WidthPointError::Invalid)
        ));
        assert_eq!(document.width_points(a).unwrap().len(), 2);
    }

    #[test]
    fn ordinary_wiped_history_remains_shareable() {
        let mut document = Document::new(17);
        let _ = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(17, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(17, 2), Point::new(10.0, 0.0)),
            ],
            false,
        );
        document.wipe_history().unwrap();
        assert!(!document.has_extended_path_history());
    }

    #[test]
    fn deleted_marker_and_deleted_path_remain_unsafe_to_share() {
        let document = Document::new(17);
        let controls = [
            NewAnchor::corner(AnchorId::new(17, 1), Point::new(0.0, 0.0)),
            NewAnchor::corner(AnchorId::new(17, 2), Point::new(10.0, 0.0)),
        ];
        let path = document
            .create_editable_curve(&controls, false, crate::CurveKind::BSpline)
            .unwrap();
        document.delete_objects(&[path]).unwrap();
        document
            .loro()
            .get_map(crate::document::ROOT_MAP)
            .delete(HISTORY_MARK)
            .unwrap();
        document.loro().commit();
        assert!(document.has_extended_path_history());
    }

    #[test]
    fn missing_history_marker_refuses_live_profile_on_open() {
        let document = Document::new(1);
        let path = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
            ],
            false,
        );
        document
            .set_width_point(path, AnchorId::new(1, 3), 0.5, 2.0)
            .unwrap();
        document
            .loro()
            .get_map(crate::document::ROOT_MAP)
            .delete(HISTORY_MARK)
            .unwrap();
        document.loro().commit();
        let bytes = document.export_loro_snapshot().unwrap();
        assert!(Document::from_loro_snapshot(2, &bytes).is_err());
    }
}
