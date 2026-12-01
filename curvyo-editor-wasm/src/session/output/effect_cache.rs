//! The per-item effect cache of a family page's Operations view (`specs/0159-cutting-plotter`
//! `adrs.md` OV3, OV4): one entry per operation and leaf chain, reused while its input compares
//! equal, with a separate live slot per key for a drag's not yet committed input.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::NodeId;

/// The key of an entry: the operation's node and the leaf's key chain.
pub(in crate::session) type EffectKey = (NodeId, Vec<Vec<NodeId>>);

/// One input with the effect built from it.
#[derive(Debug)]
struct Entry<I, E> {
    input: I,
    effect: Arc<E>,
}

/// The effects of one family's items, by operation and leaf.
#[derive(Debug)]
pub(in crate::session) struct EffectCache<I, E> {
    /// The effects of the committed inputs: what the job, the Toolpath view and the checks read.
    committed: HashMap<EffectKey, Entry<I, E>>,
    /// The effects of live inputs (a drag in flight): only the look reads them.
    live: HashMap<EffectKey, Entry<I, E>>,
    /// How many effects were built since the last [`Self::take_regenerated`].
    regenerated: Cell<usize>,
    /// The page the entries belong to.
    page: Option<NodeId>,
}

impl<I, E> Default for EffectCache<I, E> {
    fn default() -> Self {
        Self {
            committed: HashMap::new(),
            live: HashMap::new(),
            regenerated: Cell::new(0),
            page: None,
        }
    }
}

impl<I: PartialEq, E> EffectCache<I, E> {
    /// The committed effect of `key` for `input`: the held one while its input is equal, a live
    /// slot of the same input promoted (a drag's release), else built and counted.
    pub(in crate::session) fn committed(
        &mut self,
        key: &EffectKey,
        input: I,
        build: impl FnOnce(&I) -> E,
    ) -> Arc<E> {
        if let Some(entry) = self.committed.get(key)
            && entry.input == input
        {
            return Arc::clone(&entry.effect);
        }
        let entry = match self.live.remove(key) {
            Some(slot) if slot.input == input => slot,
            _ => {
                self.regenerated.set(self.regenerated.get() + 1);
                let effect = Arc::new(build(&input));
                Entry { input, effect }
            }
        };
        let effect = Arc::clone(&entry.effect);
        self.committed.insert(key.clone(), entry);
        effect
    }

    /// The effect of `key` for the live `input`: the committed one while it is equal, the live
    /// slot while it is equal, else built into the live slot and counted. The committed entry is
    /// left as it is.
    pub(in crate::session) fn live(
        &mut self,
        key: &EffectKey,
        input: I,
        build: impl FnOnce(&I) -> E,
    ) -> Arc<E> {
        if let Some(entry) = self.committed.get(key)
            && entry.input == input
        {
            return Arc::clone(&entry.effect);
        }
        if let Some(entry) = self.live.get(key)
            && entry.input == input
        {
            return Arc::clone(&entry.effect);
        }
        self.regenerated.set(self.regenerated.get() + 1);
        let effect = Arc::new(build(&input));
        self.live.insert(
            key.clone(),
            Entry {
                input,
                effect: Arc::clone(&effect),
            },
        );
        effect
    }

    /// The committed input of `key`, if held.
    pub(in crate::session) fn committed_input(&self, key: &EffectKey) -> Option<&I> {
        self.committed.get(key).map(|entry| &entry.input)
    }

    /// Drops the committed entries whose key is not in `seen`; with `live_seen`, also the live
    /// slots not in it (a check without live items leaves them for the look).
    pub(in crate::session) fn retain(
        &mut self,
        seen: &HashSet<EffectKey>,
        live_seen: Option<&HashSet<EffectKey>>,
    ) {
        self.committed.retain(|key, _| seen.contains(key));
        if let Some(live_seen) = live_seen {
            self.live.retain(|key, _| live_seen.contains(key));
        }
    }

    /// Holds the entries of page `page` only: a page switch empties the cache.
    pub(in crate::session) fn for_page(&mut self, page: NodeId) {
        if self.page != Some(page) {
            self.committed.clear();
            self.live.clear();
            self.page = Some(page);
        }
    }

    /// How many effects were built since the last call, and starts counting again.
    pub(in crate::session) fn take_regenerated(&self) -> usize {
        self.regenerated.replace(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u64) -> EffectKey {
        let d = curvyo_document_core::Document::new(n);
        let id = d.create_rect(curvyo_document_core::RectBounds::from_corners(
            curvyo_document_core::Point::new(0.0, 0.0),
            curvyo_document_core::Point::new(1.0, 1.0),
        ));
        (id, vec![vec![id]])
    }

    #[test]
    fn an_equal_input_is_reused_and_a_changed_one_rebuilt() {
        let mut cache: EffectCache<u32, u32> = EffectCache::default();
        let k = key(1);
        assert_eq!(*cache.committed(&k, 2, |i| i * 10), 20);
        assert_eq!(*cache.committed(&k, 2, |_| unreachable!()), 20);
        assert_eq!(cache.take_regenerated(), 1);
        assert_eq!(*cache.committed(&k, 3, |i| i * 10), 30);
        assert_eq!(cache.take_regenerated(), 1);
    }

    #[test]
    fn a_live_input_leaves_the_committed_entry_and_is_promoted_on_release() {
        let mut cache: EffectCache<u32, u32> = EffectCache::default();
        let k = key(2);
        cache.committed(&k, 2, |i| i * 10);
        assert_eq!(*cache.live(&k, 5, |i| i * 10), 50);
        assert_eq!(
            *cache.committed(&k, 2, |_| unreachable!()),
            20,
            "committed kept"
        );
        assert_eq!(
            *cache.live(&k, 5, |_| unreachable!()),
            50,
            "live slot reused"
        );
        assert_eq!(cache.take_regenerated(), 2);
        assert_eq!(*cache.committed(&k, 5, |_| unreachable!()), 50, "promoted");
        assert_eq!(cache.take_regenerated(), 0);
    }

    #[test]
    fn retain_drops_the_pairs_that_are_gone() {
        let mut cache: EffectCache<u32, u32> = EffectCache::default();
        let (a, b) = (key(3), key(4));
        cache.committed(&a, 1, |i| *i);
        cache.committed(&b, 1, |i| *i);
        cache.retain(&HashSet::from([a.clone()]), None);
        assert!(cache.committed_input(&a).is_some());
        assert!(cache.committed_input(&b).is_none());
    }
}
