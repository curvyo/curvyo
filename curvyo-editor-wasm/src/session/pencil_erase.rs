//! The Pencil's eraser (`specs/0158-pen-display` slice 1 criterion 12, slice 3 criteria 25 to 33):
//! what the eraser end touches, the hover box or Segment band, and the one step "Erase" its lift
//! writes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use curvyo_document_core::{DocumentVersion, Length, NodeId, PieceFill, Point};
use curvyo_geometry_core::{OldWidths, SpliceSpan, WidthPoint, WidthProfile, profile_splice};
use curvyo_ui_core::{EraseTarget, Removal};

use super::Session;
use super::pencil::ERASE_LABEL;

/// The notice after a Segment erase touched something it cannot cut (criterion 30).
pub(super) const SEGMENT_NOTICE: &str =
    "Segment erase works on paths and shapes. Use Object to erase other things.";

/// Segment erase in the session: the prepared targets of this document version, the touched
/// points of the erase in progress, and the bands to draw.
/// The prepared erase targets of one document version (`None`: Segment cannot cut it).
type TargetCache = Option<(DocumentVersion, HashMap<NodeId, Option<Arc<EraseTarget>>>)>;

#[derive(Debug, Default)]
pub(super) struct SegmentState {
    cache: RefCell<TargetCache>,
    touched: Vec<(NodeId, Vec<bool>)>,
    pub(super) bands: Vec<Vec<Point>>,
    notice_shown: bool,
}

impl Session {
    /// The visible, unlocked objects whose line comes within the 8 px hit rule of `0014` of
    /// `line`, in z-order (criterion 12).
    pub(super) fn erase_hits_along(&self, line: &[Point]) -> Vec<NodeId> {
        curvyo_ui_core::hit_test_objects_along(
            &self.pickable_objects(),
            line,
            self.object_tolerance(),
        )
    }

    /// Forgets what the eraser touched.
    pub(super) fn erase_clear(&mut self) {
        self.pencil.erase_hits.clear();
        self.pencil.erase.touched.clear();
        self.pencil.erase.bands.clear();
    }

    /// The prepared target `id`, once per document version; `None` when Segment cannot cut it
    /// (a group member counts as a group, a generated object is never cut; criterion 30).
    fn segment_target(&self, id: NodeId) -> Option<Arc<EraseTarget>> {
        let version = self.document.version();
        let mut cache = self.pencil.erase.cache.borrow_mut();
        if cache.as_ref().is_none_or(|(v, _)| *v != version) {
            *cache = Some((version, HashMap::new()));
        }
        let (_, targets) = cache.as_mut()?;
        targets
            .entry(id)
            .or_insert_with(|| {
                // A generated object's parameters are its shape (`0141`): never cut.
                if self.units().group_of(id).is_some() || self.document.is_generated(id) {
                    return None;
                }
                curvyo_ui_core::erase_target(&self.drawn_objects(), id).map(Arc::new)
            })
            .clone()
    }

    /// The eraser hovering at `point`: Object marks the topmost hit with its hover box, Segment
    /// draws the band of the piece that would go (criteria 12, 31).
    pub(super) fn erase_hover(&mut self, eraser: bool, point: Point) {
        self.erase_clear();
        if !eraser {
            return;
        }
        let top = self.erase_hits_along(&[point]).into_iter().last();
        if !self.pencil.options.erase_segment {
            self.pencil.erase_hits = top.into_iter().collect();
            return;
        }
        if let Some(id) = top {
            self.erase_contact_segment(id, &[point]);
            self.pencil.erase.bands = self.segment_bands();
            self.pencil.erase.touched.clear();
        }
    }

    /// The eraser in contact along `line` (its newest stretch): the hit set grows.
    pub(super) fn erase_contact(&mut self, line: &[Point]) {
        for id in self.erase_hits_along(line) {
            if !self.pencil.erase_hits.contains(&id) {
                self.pencil.erase_hits.push(id);
            }
            if self.pencil.options.erase_segment {
                self.erase_contact_segment(id, line);
            }
        }
        if self.pencil.options.erase_segment {
            self.pencil.erase.bands = self.segment_bands();
        }
    }

    fn erase_contact_segment(&mut self, id: NodeId, line: &[Point]) {
        let Some(target) = self.segment_target(id) else {
            return;
        };
        let reach = self.object_tolerance().as_mm();
        let touched = &mut self.pencil.erase.touched;
        let slot = touched
            .iter()
            .position(|(t, _)| *t == id)
            .unwrap_or_else(|| {
                touched.push((id, Vec::new()));
                touched.len() - 1
            });
        target.touch(line, reach, &mut touched[slot].1);
    }

    /// The bands of every touched piece (criterion 31): a whole removal shows the whole line.
    fn segment_bands(&self) -> Vec<Vec<Point>> {
        let mut bands = Vec::new();
        for (id, touched) in &self.pencil.erase.touched {
            let Some(target) = self.segment_target(*id) else {
                continue;
            };
            match target.removal(touched) {
                Removal::None => {}
                Removal::Whole => bands.push(target.outline_points()),
                Removal::Pieces { removed, .. } => bands.extend(removed),
            }
        }
        bands
    }

    /// The eraser lifted after `path`: Object deletes every hit, Segment cuts them (one step
    /// "Erase" either way; nothing hit writes nothing).
    pub(super) fn erase_lift(&mut self, path: &[Point]) {
        let hits = self.erase_hits_along(path);
        self.erase_clear();
        if self.pencil.options.erase_segment {
            self.segment_erase(&hits, path);
        } else {
            self.erase_objects(&hits);
        }
    }

    /// Deletes `hits` in one step "Erase"; they leave the selection, the rest stays. Nothing hit
    /// writes nothing.
    fn erase_objects(&mut self, hits: &[NodeId]) {
        if hits.is_empty() {
            return;
        }
        self.recording_unguarded(|this| {
            let deleted = this
                .document
                .batch(ERASE_LABEL, |doc| doc.delete_objects(hits).is_ok());
            if deleted {
                this.deselect(hits);
            }
        });
    }

    fn deselect(&mut self, gone: &[NodeId]) {
        let kept: Vec<NodeId> = self
            .selection
            .ids()
            .iter()
            .copied()
            .filter(|id| !gone.contains(id))
            .collect();
        self.selection.set(&kept);
    }

    /// Every `(operation, object)` pair where one of `objects` is an own member of an operation
    /// that takes members (no test grid row).
    fn operation_memberships(&self, objects: &[NodeId]) -> Vec<(NodeId, NodeId)> {
        let mut pairs = Vec::new();
        for manufacturing in self.document.manufacturings() {
            let Ok(operations) = self.document.operations(manufacturing.id) else {
                continue;
            };
            for operation in operations.iter().filter(|o| !o.grid) {
                for &object in objects {
                    if operation.members.iter().any(|m| m.as_slice() == [object]) {
                        pairs.push((operation.id, object));
                    }
                }
            }
        }
        pairs
    }

    /// Segment erase of `hits` along `path` (criteria 26 to 30): every touched path or shape is
    /// cut at its nearest crossings around the touches and those pieces go; the rest stays as
    /// open pieces in its place with its style, Fill None and its widths. Others are left alone
    /// and the notice shows once.
    fn segment_erase(&mut self, hits: &[NodeId], path: &[Point]) {
        let reach = self.object_tolerance().as_mm();
        let mut removed: Vec<NodeId> = Vec::new();
        let mut pieces = Vec::new();
        let mut profiles: Vec<Option<Vec<(f64, f64)>>> = Vec::new();
        let mut refused = false;
        for &id in hits {
            let Some(target) = self.segment_target(id) else {
                refused = true;
                continue;
            };
            let mut touched = Vec::new();
            target.touch(path, reach, &mut touched);
            match target.removal(&touched) {
                Removal::None => {}
                Removal::Whole => removed.push(id),
                Removal::Pieces { kept, .. } => {
                    removed.push(id);
                    let source = self.document.path(id);
                    for piece in target.pieces(&kept, &mut self.minter) {
                        profiles.push(
                            source
                                .as_ref()
                                .and_then(|p| piece_profile(p, &target, piece.arc)),
                        );
                        pieces.push((id, vec![(piece.anchors, false)]));
                    }
                }
            }
        }
        if refused && !self.pencil.erase.notice_shown {
            self.pencil.erase.notice_shown = true;
            *self.unsupported_width_notice.borrow_mut() = Some(SEGMENT_NOTICE.to_owned());
        }
        if removed.is_empty() {
            return;
        }
        let memberships = self.operation_memberships(&removed);
        self.recording_unguarded(|this| {
            let written = this.document.batch(ERASE_LABEL, |doc| {
                let created = doc
                    .replace_with_pieces(&removed, &pieces, PieceFill::None, ERASE_LABEL)
                    .ok()?;
                let widths: Vec<_> = created
                    .iter()
                    .zip(&profiles)
                    .filter_map(|(&id, profile)| {
                        let points = profile.as_ref()?;
                        Some((
                            id,
                            points
                                .iter()
                                .map(|&(at, m)| (this.minter.mint(), at, m))
                                .collect(),
                        ))
                    })
                    .collect();
                if !widths.is_empty() {
                    doc.set_width_profiles(&widths).ok()?;
                }
                // Each piece keeps P's operations (ADR 0095 amendment S8); P's own keys go with
                // P in the same step, and undo brings them back.
                for (operation, source) in &memberships {
                    let targets: Vec<Vec<NodeId>> = created
                        .iter()
                        .zip(&pieces)
                        .filter(|(_, (from, _))| from == source)
                        .map(|(&piece, _)| vec![piece])
                        .collect();
                    if !targets.is_empty() {
                        doc.set_operation_members(*operation, &targets, true).ok()?;
                    }
                }
                Some(())
            });
            if written.is_some() {
                this.deselect(&removed);
            }
        });
    }
}

/// A piece's widths: the old profile on the piece's arc range, re-expressed on its own arc
/// (criterion 28); `None` for a path without a profile.
fn piece_profile(
    path: &curvyo_document_core::PathSnapshot,
    target: &EraseTarget,
    (from, to): (f64, f64),
) -> Option<Vec<(f64, f64)>> {
    if path.width_points.is_empty() {
        return None;
    }
    let points = path
        .width_points
        .iter()
        .enumerate()
        .filter_map(|(i, w)| WidthPoint::new(i as u128, w.position, w.multiplier, path.closed))
        .collect();
    let profile = WidthProfile::new(points, path.closed)?;
    let old = OldWidths {
        profile: Some(&profile),
        length: Length::from_mm(target.length()),
        stroke_width: path.style.stroke.width,
    };
    let span = SpliceSpan::Kept {
        from: Length::from_mm(from),
        to: Length::from_mm(to),
    };
    Some(profile_splice(&old, &[span], false))
}
