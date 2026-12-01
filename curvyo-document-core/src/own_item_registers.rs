//! The per-item registers an operation keeps (`specs/0139` adrs L3, L4; `specs/0166` adrs B3;
//! `specs/0160` adrs E7): their families and prefixes, keyed by the item's membership key text, and
//! their removal with that membership.

use loro::{LoroTree, TreeID};

use crate::document::{Document, OBJECTS_TREE};
use crate::manufacturing_codec::manufacturing_nodes;
use crate::operation::{delete_key, operation_nodes};
use crate::operation_codec::{MEMBER_PREFIX, decode_path, member_key_of, path_is_live};
use crate::path_model::NodeId;

/// The prefix of an item's own tabs in one operation, `tabs.<key>` with `<key>` the text after
/// `member.` of the item's membership key.
pub(crate) const TABS_PREFIX: &str = "tabs.";

/// The prefix of an item's own path options in one operation (`specs/0139` criterion 21).
pub(crate) const PATH_OWN_PREFIX: &str = "path_own.";
/// The prefix of an item's start points and directions in one operation (criteria 19, 20).
pub(crate) const ENTRY_PREFIX: &str = "entry.";

/// The prefix of an item's own Burns in one operation (`specs/0166` criterion 5), a plain text.
pub(crate) const BURN_PREFIX: &str = "burn.";

/// The prefix of an item's own Circular centre in one operation (`specs/0160` criterion 84).
pub(crate) const CENTRE_PREFIX: &str = "centres.";

/// The prefix of an item's fill Start and End markers in one operation (`specs/0160` criterion
/// 108).
pub(crate) const FILL_ENDS_PREFIX: &str = "fill_ends.";

/// The prefix of a test cut's cell index of an item (`specs/0159` criterion 61, `adrs.md` PL22).
pub(crate) const CELL_PREFIX: &str = "cells.";

/// The record prefixes that live and die with a membership key.
const RECORD_PREFIXES: [&str; 7] = [
    TABS_PREFIX,
    PATH_OWN_PREFIX,
    ENTRY_PREFIX,
    BURN_PREFIX,
    CENTRE_PREFIX,
    FILL_ENDS_PREFIX,
    CELL_PREFIX,
];

/// One record write: its family, the item's membership key text and the value (`None` removes).
pub type RecordWrite = (
    ItemRecord,
    String,
    Option<serde_json::Map<String, serde_json::Value>>,
);

/// One family of item records on an operation node (`specs/0139` adrs L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemRecord {
    /// `tabs.<key>`: own tabs.
    Tabs,
    /// `path_own.<key>`: own lead-in, lead-out and overcut.
    PathOwn,
    /// `entry.<key>`: start points and directions.
    Entry,
    /// `burn.<key>`: an own Burns, one plain text (`specs/0166` B3); written with
    /// [`Document::write_operation_burns`].
    Burn,
    /// `centres.<key>`: an own Circular centre `{ u, v }` (`specs/0160` criterion 84).
    Centre,
    /// `fill_ends.<key>`: a fill's Start and End markers `{ start?, end? }` (`specs/0160`
    /// criterion 108).
    FillEnds,
    /// `cells.<key>`: the cell `{ cell }` an item is in a plotter test cut (`specs/0159`
    /// criterion 61).
    Cell,
}

impl ItemRecord {
    pub(crate) const fn prefix(self) -> &'static str {
        match self {
            Self::Tabs => TABS_PREFIX,
            Self::PathOwn => PATH_OWN_PREFIX,
            Self::Entry => ENTRY_PREFIX,
            Self::Burn => BURN_PREFIX,
            Self::Centre => CENTRE_PREFIX,
            Self::FillEnds => FILL_ENDS_PREFIX,
            Self::Cell => CELL_PREFIX,
        }
    }
}

/// The membership key text of the target `path` (what follows `member.`), the `<key>` of its
/// records in an operation.
#[must_use]
pub fn member_key_text(path: &[NodeId]) -> String {
    member_key_of(path)
        .strip_prefix(MEMBER_PREFIX)
        .unwrap_or_default()
        .to_owned()
}

impl Document {
    /// Every item record of every operation whose key reads, with its operation and path.
    pub(crate) fn record_entries(&self) -> Vec<(TreeID, String, Vec<TreeID>)> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let mut out = Vec::new();
        for manufacturing in manufacturing_nodes(&tree) {
            for op in operation_nodes(&tree, manufacturing) {
                let Ok(meta) = tree.get_meta(op) else {
                    continue;
                };
                meta.for_each(|key, _| {
                    let path = RECORD_PREFIXES
                        .iter()
                        .find_map(|prefix| key.strip_prefix(prefix))
                        .and_then(decode_path);
                    if let Some(path) = path {
                        out.push((op, key.to_owned(), path));
                    }
                });
            }
        }
        out
    }
}

/// Removes, uncommitted, the records of operation `op` that belong to the membership key text
/// `key` (an unassign, ADR 0046 §3 amended by `specs/0139` L4).
pub(crate) fn delete_records_of(tree: &LoroTree, op: TreeID, key: &str) {
    for prefix in RECORD_PREFIXES {
        delete_key(tree, op, &format!("{prefix}{key}"));
    }
}

/// Removes, uncommitted, every record of `entries` whose path is no longer live.
pub(crate) fn sweep_dead_records(tree: &LoroTree, entries: Vec<(TreeID, String, Vec<TreeID>)>) {
    for (op, key, path) in entries {
        if !path_is_live(tree, &path) {
            delete_key(tree, op, &key);
        }
    }
}
