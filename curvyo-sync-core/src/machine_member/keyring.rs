//! The connector's own replay of its machine room's keyring across connections (`specs/yccg-cloud`
//! adrs.md §d.2.5, §d.2.7): stored, served or handed-over entries, checked against a rollback.
//! A pinned keyring takes no genesis but the one `link.json` names (review S2, 2026-12-24), and
//! keeps at most [`SERVED_CAP`] entries the replay has not accepted (review S4).

use std::collections::BTreeSet;

use curvyo_crypto_core::keyring::{Entry, EntryHash, Keyring, Payload, Role};
use curvyo_crypto_core::{Identity, MemberId};

/// The most served entries the replay has not accepted (refused, or waiting for a parent) that
/// the connector keeps across a settle; past it the oldest go (a hostile cloud's flood).
pub const SERVED_CAP: usize = 4_096;

/// Why entries an app handed over were not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LearnError {
    /// An entry does not decode.
    #[error("an entry does not decode")]
    Malformed,
    /// An entry is not accepted by the replay: a bad signature, an author without the right, or
    /// a parent the connector does not hold.
    #[error("an entry is not valid in this room")]
    Invalid,
}

/// What an extension of the keyring brought.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extension {
    /// The new accepted entries, E3-encoded, in causal order: appended to `keyring.bin` before
    /// they take effect.
    pub persist: Vec<Vec<u8>>,
    /// The members the new entries removed (or that lost their place otherwise).
    pub removed: Vec<MemberId>,
}

/// The connector's keyring of its machine room.
#[derive(Default)]
pub struct MemberKeyring {
    entries: Vec<Entry>,
    hashes: BTreeSet<EntryHash>,
    /// The entries `keyring.bin` holds: every one of them must be among what the relay serves.
    stored: BTreeSet<EntryHash>,
    keyring: Option<Keyring>,
    /// The hash of the one genesis this keyring takes (`link.json`'s `genesis`).
    pin: Option<EntryHash>,
}

impl MemberKeyring {
    /// This keyring, taking no genesis but `genesis` from now on (one already held with another
    /// hash is dropped).
    #[must_use]
    pub fn pinned(mut self, genesis: EntryHash) -> Self {
        self.pin = Some(genesis);
        let foreign: Vec<EntryHash> = self
            .entries
            .iter()
            .filter(|e| e.parents.is_empty())
            .filter_map(|e| e.try_hash().ok())
            .filter(|h| *h != genesis)
            .collect();
        self.entries
            .retain(|e| e.try_hash().is_ok_and(|h| !foreign.contains(&h)));
        for hash in &foreign {
            self.hashes.remove(hash);
            self.stored.remove(hash);
        }
        self.replay();
        self
    }

    /// Replays what arrived without taking it into effect (the root check at the end of the
    /// served keyring).
    pub(super) fn refresh(&mut self) {
        self.replay();
    }

    /// Whether `entry` is a genesis this keyring does not take.
    fn is_foreign_root(&self, entry: &Entry, hash: EntryHash) -> bool {
        entry.parents.is_empty() && self.pin.is_some_and(|pin| pin != hash)
    }

    /// Whether the pinned genesis is the replay's root (always, for a keyring without a pin and
    /// a replay).
    #[must_use]
    pub fn root_is_pinned(&self) -> bool {
        match self.pin {
            None => true,
            Some(pin) => self.genesis().is_some_and(|(hash, _)| hash == pin),
        }
    }

    /// The keyring as `keyring.bin` holds it (entries in their stored order).
    #[must_use]
    pub fn from_stored(entries: Vec<Entry>) -> Self {
        let mut ring = Self::default();
        for entry in entries {
            if let Ok(hash) = entry.try_hash() {
                ring.stored.insert(hash);
                ring.add(entry, hash);
            }
        }
        ring.replay();
        ring
    }

    fn add(&mut self, entry: Entry, hash: EntryHash) -> bool {
        if !self.hashes.insert(hash) {
            return false;
        }
        self.entries.push(entry);
        true
    }

    fn replay(&mut self) {
        self.keyring = Keyring::replay(&self.entries).ok();
    }

    /// The replayed keyring, once a genesis is known.
    #[must_use]
    pub fn keyring(&self) -> Option<&Keyring> {
        self.keyring.as_ref()
    }

    /// The hashes of every entry `keyring.bin` holds.
    #[must_use]
    pub fn stored(&self) -> &BTreeSet<EntryHash> {
        &self.stored
    }

    /// The accepted heads, ascending.
    #[must_use]
    pub fn heads(&self) -> Vec<EntryHash> {
        let mut heads = self
            .keyring
            .as_ref()
            .map(Keyring::heads)
            .unwrap_or_default();
        heads.sort();
        heads
    }

    /// Whether every entry of `heads` is an accepted entry here: an app whose heads the connector
    /// holds is not ahead of it.
    #[must_use]
    pub fn holds(&self, heads: &[EntryHash]) -> bool {
        heads
            .iter()
            .all(|h| self.keyring.as_ref().is_some_and(|k| k.is_accepted(h)))
    }

    /// The current participant `member` and its role.
    #[must_use]
    pub fn participant(&self, member: &MemberId) -> Option<(Identity, Role)> {
        self.keyring
            .as_ref()?
            .participants()
            .into_iter()
            .find(|p| p.identity.member == *member)
            .map(|p| (p.identity, p.role))
    }

    /// The hash of the genesis entry and its author, once one is known.
    #[must_use]
    pub fn genesis(&self) -> Option<(EntryHash, MemberId)> {
        let keyring = self.keyring.as_ref()?;
        keyring
            .accepted_entries()
            .into_iter()
            .find(|e| matches!(e.payload, Payload::Genesis { .. }))
            .and_then(|e| Some((e.try_hash().ok()?, e.author)))
    }

    /// One entry the relay served; nothing is persisted or applied before [`Self::settle`].
    pub(super) fn served(&mut self, entry: Entry) -> Option<EntryHash> {
        let hash = entry.try_hash().ok()?;
        if self.is_foreign_root(&entry, hash) {
            return None;
        }
        self.add(entry, hash);
        Some(hash)
    }

    /// Drops served entries the replay did not accept beyond [`SERVED_CAP`], oldest first;
    /// stored and accepted entries stay.
    fn cap_unaccepted(&mut self) {
        let Some(keyring) = self.keyring.as_ref() else {
            return;
        };
        let unaccepted: Vec<EntryHash> = self
            .entries
            .iter()
            .filter_map(|e| e.try_hash().ok())
            .filter(|h| !keyring.is_accepted(h) && !self.stored.contains(h))
            .collect();
        let excess = unaccepted.len().saturating_sub(SERVED_CAP);
        if excess == 0 {
            return;
        }
        let drop: BTreeSet<EntryHash> = unaccepted.into_iter().take(excess).collect();
        self.entries
            .retain(|e| e.try_hash().is_ok_and(|h| !drop.contains(&h)));
        for hash in &drop {
            self.hashes.remove(hash);
        }
    }

    /// Whether `served` holds every entry `keyring.bin` holds; otherwise the cloud served an
    /// older keyring (criterion 75).
    #[must_use]
    pub fn extends_stored(&self, served: &BTreeSet<EntryHash>) -> bool {
        self.stored.is_subset(served)
    }

    /// Replays what arrived and returns the accepted entries `keyring.bin` lacks and the members
    /// who were participants before and are not now.
    pub(super) fn settle(&mut self, before: &BTreeSet<MemberId>) -> Extension {
        self.replay();
        self.cap_unaccepted();
        let mut extension = Extension::default();
        if let Some(keyring) = &self.keyring {
            for entry in keyring.accepted_entries() {
                let Ok(hash) = entry.try_hash() else {
                    continue;
                };
                if self.stored.insert(hash)
                    && let Ok(bytes) = entry.encode()
                {
                    extension.persist.push(bytes);
                }
            }
        }
        let now = self.members();
        extension.removed = before.difference(&now).copied().collect();
        extension
    }

    /// The current participants' member ids.
    #[must_use]
    pub fn members(&self) -> BTreeSet<MemberId> {
        self.keyring
            .as_ref()
            .map(|k| {
                k.participants()
                    .into_iter()
                    .map(|p| p.identity.member)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Entries an app handed over (`KeyringEntries`), E3-encoded: taken only when every one
    /// decodes and is accepted by the replay with what the connector holds.
    ///
    /// # Errors
    /// [`LearnError`]; nothing is taken then.
    pub fn learn(&mut self, encoded: &[Vec<u8>]) -> Result<Extension, LearnError> {
        let mut fresh = Vec::new();
        for bytes in encoded {
            let entry = Entry::decode(bytes).map_err(|_| LearnError::Malformed)?;
            let hash = entry.try_hash().map_err(|_| LearnError::Malformed)?;
            if self.is_foreign_root(&entry, hash) {
                return Err(LearnError::Invalid);
            }
            if !self.hashes.contains(&hash) && !fresh.iter().any(|(h, _)| *h == hash) {
                fresh.push((hash, entry));
            }
        }
        let mut trial = self.entries.clone();
        trial.extend(fresh.iter().map(|(_, e)| e.clone()));
        let keyring = Keyring::replay(&trial).map_err(|_| LearnError::Invalid)?;
        if fresh.iter().any(|(h, _)| !keyring.is_accepted(h)) {
            return Err(LearnError::Invalid);
        }
        let before = self.members();
        for (hash, entry) in fresh {
            self.add(entry, hash);
        }
        Ok(self.settle(&before))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_crypto_core::keyring::RecipientWrap;
    use curvyo_crypto_core::{DocumentId, EpochKey, IdentityKeys, wrap_epoch_key};

    fn keys(n: u8) -> IdentityKeys {
        IdentityKeys::from_entropy(&[n; 64])
    }

    fn genesis(owner: &IdentityKeys) -> Entry {
        let me = owner.identity();
        let document = DocumentId([0xc0; 16]);
        Entry::sign(
            Vec::new(),
            owner,
            Payload::Genesis {
                document_id: document,
                admins: vec![me],
                epoch0_wraps: vec![RecipientWrap {
                    member: me.member,
                    wrap: wrap_epoch_key(&EpochKey::from_bytes([4; 32]), 0, document, &me, [5; 32])
                        .unwrap(),
                }],
            },
        )
        .unwrap()
    }

    /// Review S4 (2026-12-24): served entries the replay does not accept (here: each waits for a
    /// parent nobody has) are capped at `SERVED_CAP` at a settle; the accepted ring stays whole.
    #[test]
    fn s4_unaccepted_served_entries_are_capped_at_a_settle() {
        let owner = keys(1);
        let root = genesis(&owner);
        let mut ring = MemberKeyring::default().pinned(root.try_hash().unwrap());
        ring.served(root.clone());
        let before = ring.members();
        let _ = ring.settle(&before);
        let flood = SERVED_CAP + 50;
        for n in 0..flood {
            let mut parent = [0x77; 32];
            parent[..8].copy_from_slice(&(n as u64).to_le_bytes());
            let orphan = Entry::sign(
                vec![EntryHash(parent)],
                &owner,
                Payload::RemoveMember {
                    member: keys(2).identity().member,
                },
            )
            .unwrap();
            ring.served(orphan);
        }
        assert_eq!(ring.entries.len(), flood + 1);
        let before = ring.members();
        let _ = ring.settle(&before);
        assert_eq!(
            ring.entries.len(),
            SERVED_CAP + 1,
            "the genesis and the cap"
        );
        assert!(ring.root_is_pinned());
        assert_eq!(ring.members(), before);
    }

    /// Review S2 (2026-12-24): a served genesis other than the pinned one is dropped.
    #[test]
    fn s2_a_foreign_root_is_not_served() {
        let root = genesis(&keys(1));
        let mut ring = MemberKeyring::default().pinned(root.try_hash().unwrap());
        assert_eq!(ring.served(genesis(&keys(9))), None);
        assert!(ring.served(root).is_some());
        ring.refresh();
        assert!(ring.root_is_pinned());
    }
}
