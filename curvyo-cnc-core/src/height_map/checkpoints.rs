//! Copies of the height map's tiles taken along a build, so a scrub restores the nearest one
//! and sweeps forward (`specs/0161-cnc-output` criteria 109, 115, `adrs.md` CN45).

use super::grid::{CellZ, TILE_CELLS};
use super::map::HeightMap;

/// Cell visits between two checkpoints at first.
pub const CHECKPOINT_VISITS: usize = 500_000;
/// The most the copies hold, in bytes; past it every other checkpoint is dropped.
pub const COPIES_CAP_BYTES: usize = 128 << 20;

const TILE_BYTES: usize = TILE_CELLS * std::mem::size_of::<CellZ>();

/// The checkpoints of one build.
#[derive(Debug, Clone)]
pub(crate) struct Checkpoints {
    /// Per checkpoint, the segments swept before it; the first is the uncut start.
    pub(crate) at: Vec<usize>,
    /// Per tile, its copies as `(checkpoint, cells)`, ascending: the tile as it was at that
    /// checkpoint and every later one up to its next copy.
    copies: Vec<Vec<(usize, Box<[CellZ]>)>>,
    /// Per tile, its stamp at the last checkpoint.
    stamps: Vec<u64>,
    /// Visits since the last checkpoint and between two.
    since: usize,
    spacing: usize,
    bytes: usize,
    cap: usize,
}

impl Checkpoints {
    /// The start of a build of `map` with copies capped at `cap` bytes.
    pub(crate) fn new(map: &HeightMap, cap: usize) -> Self {
        Self {
            at: vec![0],
            copies: vec![Vec::new(); map.tiles.len()],
            stamps: map.tiles.iter().map(|t| t.changed).collect(),
            since: 0,
            spacing: CHECKPOINT_VISITS,
            bytes: 0,
            cap,
        }
    }

    /// Counts `visits` of the segment just swept; a checkpoint after `swept` segments when the
    /// spacing is reached.
    pub(crate) fn count(&mut self, map: &mut HeightMap, visits: usize, swept: usize) {
        self.since += visits;
        if self.since >= self.spacing {
            self.take(map, swept);
        }
    }

    /// Copies every tile changed since the last checkpoint, then starts a new stamp: a tile
    /// changed again before the next checkpoint differs from its stamp there and is copied again.
    fn take(&mut self, map: &mut HeightMap, swept: usize) {
        self.since = 0;
        let k = self.at.len();
        self.at.push(swept);
        for (t, tile) in map.tiles.iter().enumerate() {
            if tile.changed != self.stamps[t] {
                self.stamps[t] = tile.changed;
                self.copies[t].push((k, tile.z.clone()));
                self.bytes += TILE_BYTES;
            }
        }
        map.next_stamp();
        if self.bytes > self.cap {
            self.thin();
        }
    }

    /// Drops every other checkpoint but the last and doubles the spacing.
    fn thin(&mut self) {
        let last = self.at.len() - 1;
        let kept = |k: usize| k.is_multiple_of(2) || k == last;
        let mut index = vec![usize::MAX; self.at.len()];
        let mut n = 0;
        for (k, slot) in index.iter_mut().enumerate() {
            if kept(k) {
                *slot = n;
                n += 1;
            }
        }
        for list in &mut self.copies {
            let old = std::mem::take(list);
            let mut held: Vec<(usize, Box<[CellZ]>)> = Vec::with_capacity(old.len());
            for (j, (k, cells)) in old.iter().enumerate() {
                let next_copy = old.get(j + 1).map(|(k2, _)| *k2);
                // A dropped checkpoint's copy is the tile at the next one, unless that one has
                // its own copy.
                let to = if kept(*k) { *k } else { k + 1 };
                if !kept(*k) && next_copy == Some(k + 1) {
                    continue;
                }
                held.push((index[to], cells.clone()));
            }
            *list = held;
        }
        self.at = self
            .at
            .iter()
            .enumerate()
            .filter(|(k, _)| kept(*k))
            .map(|(_, &s)| s)
            .collect();
        self.bytes = self.copies.iter().map(Vec::len).sum::<usize>() * TILE_BYTES;
        self.spacing *= 2;
    }

    /// Sets `map` to the latest checkpoint at or before segment `segment`; the segments swept
    /// before it.
    pub(crate) fn restore(&self, map: &mut HeightMap, segment: usize) -> usize {
        let k = self.at.partition_point(|&s| s <= segment).max(1) - 1;
        map.next_stamp();
        let stamp = map.stamp;
        let grid = map.grid();
        for (index, (tile, list)) in map.tiles.iter_mut().zip(&self.copies).enumerate() {
            let j = list.partition_point(|(c, _)| *c <= k);
            // A tile that reads the same keeps its stamp, so a drawing keeps it too.
            match j.checked_sub(1).map(|j| &list[j].1) {
                Some(cells) if *tile.z == **cells => continue,
                Some(cells) => tile.z.copy_from_slice(cells),
                None if tile.is_fresh(&grid, index) => continue,
                None => tile.reset(&grid, index),
            }
            tile.changed = stamp;
        }
        self.at[k]
    }
}
