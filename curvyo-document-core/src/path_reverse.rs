//! The same outline walked the other way: the node order reversed and each node's handles swapped.

use crate::path_model::NewAnchor;

/// `anchors` in the opposite order, each anchor's incoming and outgoing handle swapped: the same
/// outline walked the other way (`specs/0006-path-merge-split-and-node-types` criterion 9, the
/// rule of Join; `0034-pen-path-extension` criteria 4 and 8).
#[must_use]
pub fn reversed_anchors(anchors: &[NewAnchor]) -> Vec<NewAnchor> {
    anchors
        .iter()
        .rev()
        .map(|anchor| NewAnchor {
            handle_in: anchor.handle_out,
            handle_out: anchor.handle_in,
            ..*anchor
        })
        .collect()
}

use loro::{LoroMap, ValueOrContainer};

use crate::document::{Document, OBJECTS_TREE};
use crate::manufacturing_codec::{json_of, write_plain_map};
use crate::own_item_registers::{ENTRY_PREFIX, TABS_PREFIX};
use crate::own_tabs::PathFraction;
use crate::path_codec::{
    KEY_HANDLE_IN, KEY_HANDLE_OUT, anchor_map_at, read_closed, read_vec2, write_vec2,
};
use crate::path_model::{NodeId, PathEditError};
use crate::paths::tree_id_of;
use crate::subpath_codec::{all_anchor_lists, outline_maps};

/// What a reversal does to a stored fraction along an outline: `whole - x`, `0` stays `0`.
fn mirrored(ppb: u64) -> u64 {
    if ppb == 0 {
        0
    } else {
        u64::from(PathFraction::WHOLE) - ppb
    }
}

/// The outline number of an outline reference (`"<n>"` or `"<below>:<n>"`), `None` for a stroke
/// loop (`"s<n>"`) or anything else.
fn reference_outline(reference: &str) -> Option<u32> {
    reference.rsplit(':').next()?.parse().ok()
}

/// The register `value` with every fraction of the outlines `reversed` mirrored: own tabs
/// (`at`, re-sorted) or a closed outline's entry `start`. `None` when the register does not read
/// as a plain map of the known shape (a damaged register is kept unchanged).
fn mirrored_register(
    value: &serde_json::Value,
    tabs: bool,
    reversed: &[(u32, bool)],
) -> Option<serde_json::Value> {
    let mut map = value.as_object()?.clone();
    for (reference, entry) in &mut map {
        let Some(outline) = reference_outline(reference) else {
            continue;
        };
        let Some(&(_, closed)) = reversed.iter().find(|&&(index, _)| index == outline) else {
            continue;
        };
        if tabs {
            let list = entry.as_array_mut()?;
            for tab in list.iter_mut() {
                let at = tab.get("at")?.as_u64()?;
                tab.as_object_mut()?
                    .insert("at".to_owned(), mirrored(at).into());
            }
            list.sort_by_key(|tab| tab.get("at").and_then(serde_json::Value::as_u64));
        } else if closed {
            let object = entry.as_object_mut()?;
            if let Some(start) = object.get("start") {
                let start = start.as_u64()?;
                object.insert("start".to_owned(), mirrored(start).into());
            }
        }
    }
    Some(serde_json::Value::Object(map))
}

impl Document {
    /// Reverses the direction of the named outlines in one commit `reverse_paths`
    /// (`specs/0172-node-edit-overhaul` criteria 29 to 33): each outline's nodes run the other
    /// way with every node's incoming and outgoing handle swapped, so the drawn shape is the same.
    /// A closed outline keeps its first node first (`A B C D` becomes `A D C B`). Things that
    /// follow the direction move with it: variable-width points mirror along the path
    /// (`position` becomes `1 - position`), and the own tabs and a closed outline's entry start of
    /// the operations that target the path itself are mirrored (`whole - x`) so they stay at the
    /// same place on the part; a damaged register is kept unchanged.
    ///
    /// Everything is checked before the first write: a refusal leaves the document untouched.
    ///
    /// # Errors
    /// [`PathEditError::NoSuchPath`] for a path that is gone or not a path;
    /// [`PathEditError::NoSuchAnchor`] for an outline number the path does not have;
    /// [`PathEditError::NeedsConversion`] for a Spiro or B-spline path;
    /// [`PathEditError::Shared`] for width points in a shared document.
    ///
    /// # Panics
    /// Never: every move names two indices below the outline's length.
    pub fn reverse_outlines(&self, targets: &[(NodeId, Vec<u32>)]) -> Result<(), PathEditError> {
        for (path, outlines) in targets {
            let snapshot = self.path(*path).ok_or(PathEditError::NoSuchPath)?;
            if !snapshot.curve_kind.is_bezier() {
                return Err(PathEditError::NeedsConversion);
            }
            if outlines
                .iter()
                .any(|&outline| outline as usize >= snapshot.subpaths().count())
            {
                return Err(PathEditError::NoSuchAnchor);
            }
            if !snapshot.width_points.is_empty() && self.extended_edits_blocked() {
                return Err(PathEditError::Shared);
            }
        }
        for (path, outlines) in targets {
            let (meta, _) = self.path_parts(*path)?;
            let maps = outline_maps(&meta);
            let lists = all_anchor_lists(&meta);
            let mut done: Vec<(u32, bool)> = Vec::new();
            for &outline in outlines {
                if done.iter().any(|&(index, _)| index == outline) {
                    continue;
                }
                let closed = read_closed(&maps[outline as usize]);
                let list = &lists[outline as usize];
                let len = list.len();
                for index in 0..len {
                    let map = anchor_map_at(list, index);
                    let (handle_in, handle_out) = (
                        read_vec2(&map, KEY_HANDLE_IN),
                        read_vec2(&map, KEY_HANDLE_OUT),
                    );
                    write_vec2(&map, KEY_HANDLE_IN, handle_out);
                    write_vec2(&map, KEY_HANDLE_OUT, handle_in);
                }
                let first = usize::from(closed);
                for k in 0..len.saturating_sub(first + 1) {
                    // invariant: both indices are below `len`.
                    #[allow(clippy::unwrap_used)]
                    list.mov(len - 1, first + k).unwrap();
                }
                done.push((outline, closed));
            }
            self.mirror_width_points(&meta, *path)?;
            self.mirror_records(*path, &done);
        }
        self.commit_with_label("reverse_paths");
        Ok(())
    }

    /// Mirrors the width points of a path along its length, uncommitted.
    fn mirror_width_points(&self, meta: &LoroMap, path: NodeId) -> Result<(), PathEditError> {
        let Some(snapshot) = self.path(path) else {
            return Ok(());
        };
        if snapshot.width_points.is_empty() {
            return Ok(());
        }
        let closed = snapshot.closed;
        let points: Vec<_> = snapshot
            .width_points
            .iter()
            .map(|p| {
                let position = if p.position == 0.0 {
                    0.0
                } else {
                    1.0 - p.position
                };
                (p.id, position, p.multiplier)
            })
            .collect();
        crate::width_profile::check_replacement(self, &points, closed)?;
        crate::width_profile::replace_points(self, meta, &points);
        Ok(())
    }

    /// Mirrors the `tabs.` and `entry.` records of the operations that target `path` itself,
    /// uncommitted. Group targets, which hold references to several leaves, are not touched.
    fn mirror_records(&self, path: NodeId, reversed: &[(u32, bool)]) {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let leaf = tree_id_of(path);
        let mut writes: Vec<(LoroMap, String, serde_json::Value)> = Vec::new();
        for (op, key, target) in self.record_entries() {
            if target.as_slice() != [leaf] {
                continue;
            }
            let tabs = key.starts_with(TABS_PREFIX);
            if !tabs && !key.starts_with(ENTRY_PREFIX) {
                continue;
            }
            let Ok(meta) = tree.get_meta(op) else {
                continue;
            };
            let Some(ValueOrContainer::Value(value)) = meta.get(&key) else {
                continue;
            };
            let Some(value) = json_of(&value) else {
                continue;
            };
            if let Some(next) = mirrored_register(&value, tabs, reversed)
                && next != value
            {
                writes.push((meta, key, next));
            }
        }
        for (meta, key, value) in writes {
            if let Some(map) = value.as_object() {
                write_plain_map(&meta, &key, map);
            }
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::unwrap_used
)]
mod tests {
    use super::*;
    use crate::path_model::{AnchorId, AnchorKind, NewAnchor};
    use crate::units::{Point, Vec2};

    fn node(n: u64, x: f64, y: f64, kind: AnchorKind, out: Vec2) -> NewAnchor {
        NewAnchor {
            id: AnchorId::new(1, n),
            point: Point::new(x, y),
            handle_in: Vec2::new(-out.x * 0.5, -out.y * 0.5),
            handle_out: out,
            kind,
        }
    }

    fn ids(document: &Document, path: NodeId) -> Vec<u64> {
        document
            .path(path)
            .unwrap()
            .anchors
            .iter()
            .map(|a| a.id.as_u128() as u64)
            .collect()
    }

    /// AC 29: open A B C becomes C B A, handles swapped, kinds stay on their node.
    #[test]
    fn an_open_path_runs_the_other_way_with_swapped_handles() {
        let document = Document::new(1);
        let path = document.create_path(
            &[
                node(1, 0.0, 0.0, AnchorKind::Corner, Vec2::new(3.0, 0.0)),
                node(2, 10.0, 0.0, AnchorKind::Symmetric, Vec2::new(0.0, 2.0)),
                node(3, 10.0, 10.0, AnchorKind::Asymmetric, Vec2::new(1.0, 1.0)),
            ],
            false,
        );
        let before = document.path(path).unwrap();
        document.reverse_outlines(&[(path, vec![0])]).unwrap();
        assert_eq!(ids(&document, path), vec![3, 2, 1]);
        let after = document.path(path).unwrap();
        for anchor in &after.anchors {
            let old = before.anchor(anchor.id).unwrap();
            assert_eq!(anchor.point, old.point);
            assert_eq!(anchor.kind, old.kind);
            assert_eq!(anchor.handle_in, old.handle_out);
            assert_eq!(anchor.handle_out, old.handle_in);
        }
    }

    /// AC 30: a closed square A B C D becomes A D C B with A first and in place.
    #[test]
    fn a_closed_path_keeps_its_first_node() {
        let document = Document::new(1);
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let anchors: Vec<_> = square
            .iter()
            .zip(1..)
            .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x, y)))
            .collect();
        let path = document.create_path(&anchors, true);
        document.reverse_outlines(&[(path, vec![0])]).unwrap();
        assert_eq!(ids(&document, path), vec![1, 4, 3, 2]);
        assert_eq!(
            document.path(path).unwrap().anchors[0].point,
            Point::new(0.0, 0.0)
        );
    }

    /// AC 33: reversing twice gives the original anchors.
    #[test]
    fn reversing_twice_restores_the_anchors() {
        let document = Document::new(1);
        let path = document.create_path(
            &[
                node(1, 0.0, 0.0, AnchorKind::Corner, Vec2::new(3.0, 1.0)),
                node(2, 10.0, 0.0, AnchorKind::Symmetric, Vec2::new(0.0, 2.0)),
                node(3, 10.0, 10.0, AnchorKind::Corner, Vec2::new(1.0, 1.0)),
                node(4, 0.0, 10.0, AnchorKind::Corner, Vec2::new(1.0, 1.0)),
            ],
            true,
        );
        let before = document.path(path).unwrap();
        document.reverse_outlines(&[(path, vec![0])]).unwrap();
        document.reverse_outlines(&[(path, vec![0])]).unwrap();
        assert_eq!(document.path(path).unwrap().anchors, before.anchors);
    }

    /// AC 31: only the named outlines of a compound path reverse.
    #[test]
    fn only_the_named_outlines_of_a_compound_path_reverse() {
        let document = Document::new(1);
        let base = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 90), Point::new(900.0, 900.0)),
                NewAnchor::corner(AnchorId::new(1, 91), Point::new(901.0, 900.0)),
            ],
            false,
        );
        let square = |first: u64| {
            (
                (0..4)
                    .map(|k| {
                        NewAnchor::corner(AnchorId::new(1, first + k), Point::new(k as f64, 0.0))
                    })
                    .collect::<Vec<_>>(),
                true,
            )
        };
        let path = document
            .replace_with_path(&[base], base, &[square(10), square(20)], "combine_paths")
            .unwrap();
        document.reverse_outlines(&[(path, vec![1])]).unwrap();
        let snapshot = document.path(path).unwrap();
        let outer: Vec<u64> = snapshot
            .anchors
            .iter()
            .map(|a| a.id.as_u128() as u64)
            .collect();
        let hole: Vec<u64> = snapshot.extra_subpaths[0]
            .anchors
            .iter()
            .map(|a| a.id.as_u128() as u64)
            .collect();
        assert_eq!(outer, vec![10, 11, 12, 13]);
        assert_eq!(hole, vec![20, 23, 22, 21]);
        assert_eq!(
            document.reverse_outlines(&[(path, vec![2])]),
            Err(PathEditError::NoSuchAnchor)
        );
    }

    /// AC 32: width stops mirror along the path, widths stay.
    #[test]
    fn width_stops_mirror_and_keep_their_widths() {
        let document = Document::new(1);
        let path = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
            ],
            false,
        );
        document
            .set_width_point(path, AnchorId::new(1, 50), 0.1, 0.2)
            .unwrap();
        document
            .set_width_point(path, AnchorId::new(1, 51), 0.9, 0.8)
            .unwrap();
        document.reverse_outlines(&[(path, vec![0])]).unwrap();
        let points = document.path(path).unwrap().width_points;
        let at = |n: u64| points.iter().find(|p| p.id.as_u128() as u64 == n).unwrap();
        assert!((at(50).position - 0.9).abs() < 1e-12 && at(50).multiplier == 0.2);
        assert!((at(51).position - 0.1).abs() < 1e-12 && at(51).multiplier == 0.8);
    }

    /// AC 32: tabs and a closed outline's entry start mirror (`whole - x`), a direction stays.
    #[test]
    fn tabs_and_entry_starts_mirror_in_their_registers() {
        let tabs = serde_json::json!({"0": [{"at": 120_000_000u64}, {"at": 600_000_000u64, "width_mm": 2.0}]});
        let mirrored_tabs = mirrored_register(&tabs, true, &[(0, true)]).unwrap();
        assert_eq!(
            mirrored_tabs,
            serde_json::json!({"0": [{"at": 400_000_000u64, "width_mm": 2.0}, {"at": 880_000_000u64}]})
        );
        let entry =
            serde_json::json!({"0": {"start": 250_000_000u64}, "1": {"direction": "as_drawn"}});
        let next = mirrored_register(&entry, false, &[(0, true), (1, false)]).unwrap();
        assert_eq!(
            next,
            serde_json::json!({"0": {"start": 750_000_000u64}, "1": {"direction": "as_drawn"}})
        );
        let open = mirrored_register(&entry, false, &[(0, false)]).unwrap();
        assert_eq!(open, entry, "an open outline's entry is kept as stored");
        assert_eq!(mirrored(0), 0);
    }
}
