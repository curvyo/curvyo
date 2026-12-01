//! The plotter job's assembly (`specs/0159-cutting-plotter` criteria 9, 14, 33 to 35,
//! `adrs.md` PL5, PL13): the items' knife-tip paths of each operation ordered by `path_order`, then
//! run through the knife path of the operation's options.

use curvyo_geometry_core::{OrderPath, PointUm, order_paths};

use crate::job::{CutterJob, ItemPath, JobOperation, OperationRun, RunPath, item_paths};
use crate::knife_path::knife_path;
use crate::operation::{CutterSettings, OpKind};
use crate::operation_options::PathOptions;

/// One operation with its items' paths, as [`order_job`] orders them.
#[derive(Debug, Clone, Copy)]
pub struct PathOperation<'a> {
    /// The operation's name.
    pub name: &'a str,
    /// Its kind.
    pub kind: OpKind,
    /// Its numbers.
    pub settings: CutterSettings,
    /// Its path options.
    pub options: PathOptions,
    /// Its items: the stacking order and the item's [`item_paths`].
    pub items: &'a [(u32, &'a [ItemPath])],
    /// The linked material's Design Space text (criterion 60).
    pub material: Option<&'a str>,
}

/// The job of `operations` (in run order) from their items' paths: ordered inner first then
/// nearest from where the last operation ended, each path through the knife path of its
/// operation's options (criteria 34, 35), repeated per pass when it runs.
#[must_use]
pub fn order_job(operations: &[PathOperation<'_>]) -> CutterJob {
    let mut head = PointUm::new(0, 0);
    let mut out = Vec::new();
    for operation in operations {
        let items: Vec<&ItemPath> = operation
            .items
            .iter()
            .flat_map(|&(_, paths)| paths.iter())
            .collect();
        let paths: Vec<OrderPath> = operation
            .items
            .iter()
            .flat_map(|&(stacking, paths)| {
                paths
                    .iter()
                    .enumerate()
                    .map(move |(index, path)| OrderPath {
                        points: path.points.clone(),
                        closed: path.closed,
                        rank: (stacking, u32::try_from(index).unwrap_or(u32::MAX)),
                    })
            })
            .collect();
        let (runs, exit) = order_paths(&paths, head);
        let knife = operation.options.knife_of(operation.kind);
        let paths: Vec<RunPath> = runs
            .into_iter()
            .map(|run| {
                let pieces = match items[run.index] {
                    path if path.dashes.is_empty() => vec![run.points],
                    path => dashes_from(path, &run.points),
                };
                RunPath {
                    pieces: pieces
                        .iter()
                        .map(|piece| knife_path(piece, knife))
                        .collect(),
                }
            })
            .collect();
        head = paths
            .last()
            .and_then(|p| p.pieces.last())
            .and_then(|piece| piece.last())
            .copied()
            .unwrap_or(exit);
        out.push(OperationRun {
            name: operation.name.to_owned(),
            kind: operation.kind,
            settings: operation.settings,
            options: operation.options,
            paths,
            material: operation.material.map(str::to_owned),
        });
    }
    CutterJob { operations: out }
}

/// The dashes of `path` in the order of its run `run` (as `order_paths` entered it): a closed path
/// from the dash whose start is nearest the entry, an open one reversed when it runs from its
/// end. The dashes stay where criterion 33 puts them.
fn dashes_from(path: &ItemPath, run: &[PointUm]) -> Vec<Vec<PointUm>> {
    let mut out = path.dashes.clone();
    let Some(&entry) = run.first() else {
        return out;
    };
    if path.closed {
        let first = out
            .iter()
            .enumerate()
            .min_by_key(|(_, dash)| {
                dash.first()
                    .map_or(i128::MAX, |p| p.distance_squared(entry))
            })
            .map_or(0, |(index, _)| index);
        out.rotate_left(first);
    } else if path.points.first() != Some(&entry) {
        out.reverse();
        for dash in &mut out {
            dash.reverse();
        }
    }
    out
}

/// The job of `operations` (in run order): each item's [`item_paths`], then [`order_job`].
#[must_use]
pub fn build_job(operations: &[JobOperation]) -> CutterJob {
    let paths: Vec<Vec<(u32, Vec<ItemPath>)>> = operations
        .iter()
        .map(|op| {
            op.items
                .iter()
                .map(|item| (item.stacking, item_paths(item, op.options.dashes(op.kind))))
                .collect()
        })
        .collect();
    let refs: Vec<Vec<(u32, &[ItemPath])>> = paths
        .iter()
        .map(|items| items.iter().map(|(s, p)| (*s, p.as_slice())).collect())
        .collect();
    let ops: Vec<PathOperation<'_>> = operations
        .iter()
        .zip(&refs)
        .map(|(op, items)| PathOperation {
            name: &op.name,
            kind: op.kind,
            settings: op.settings,
            options: op.options,
            items,
            material: op.material.as_deref(),
        })
        .collect();
    order_job(&ops)
}
