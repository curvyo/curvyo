//! The Burns rows of an unfolded row of every kind but Image (`specs/0166-stroke-burn` criteria 4, 5;
//! `ux-notes.md` 2, 3, 10): the operation's strip with its default marks and the item part's pill
//! and strip, each press one step.

use curvyo_document_core::{
    EDIT_OPERATION_SETTINGS_COMMIT_LABEL, NodeId, OPERATIONS_BURN_COMMIT_LABEL,
    OWN_BURN_COMMIT_LABEL,
};
use curvyo_laser_core::operations::{KindRead, OperationKind};
use curvyo_laser_core::settings::{Burn, OptionEdit, burn_of, read_options, takes_burn};
use serde::Serialize;

use super::super::Session;

/// The Burns strip of an unfolded row (UX 2.2 to 2.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BurnRowView {
    /// The picked value, `None` while unset.
    pub value: Option<&'static str>,
    /// The values the operation's items get by the built-in default (the Default look), in strip
    /// order: Path alone without items.
    pub defaults: Vec<&'static str>,
}

/// The Burns rows of the item part (UX 3.2), shown while a selected item with a stroke runs in
/// the operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemBurnView {
    /// Own pressed (`true`), Operation's (`false`), mixed (`None`).
    pub own: Option<bool>,
    /// The own value of every selected item when they agree (pressed).
    pub value: Option<&'static str>,
    /// The values the selected items burn by, in strip order (the Default look when not pressed).
    pub values: Vec<&'static str>,
}

/// `burns` in strip order, each once.
fn in_order(burns: impl Iterator<Item = Burn>) -> Vec<&'static str> {
    let mut seen: Vec<Burn> = burns.collect();
    seen.sort_unstable();
    seen.dedup();
    seen.into_iter().map(Burn::as_str).collect()
}

impl Session {
    /// The operation `id`'s kind and Burns when its kind takes Burns and its options read.
    fn operation_burn(&self, id: NodeId) -> Option<(OperationKind, Option<Burn>)> {
        let active = self.active_operations()?;
        let op = active
            .operations
            .iter()
            .find(|op| op.id == id && !op.grid)?;
        let kind = KindRead::of(op.kind.as_deref())
            .known()
            .filter(|&k| takes_burn(k))?;
        let options = read_options(op.options.as_ref(), kind).ok()?;
        Some((kind, options.burn))
    }

    /// The Burns strip of operation `id`'s unfolded row; `None` on a kind without it.
    pub(in crate::session) fn burn_row_view(&self, id: NodeId) -> Option<BurnRowView> {
        let (_, value) = self.operation_burn(id)?;
        let leaves = self.burn_leaves(id);
        let defaults = if leaves.is_empty() {
            vec![Burn::Path.as_str()]
        } else {
            in_order(leaves.iter().map(|leaf| leaf.built_in))
        };
        Some(BurnRowView {
            value: value.map(Burn::as_str),
            defaults,
        })
    }

    /// The selected items with a stroke that operation `id` runs: their key, own value and the
    /// value they burn by.
    fn selected_burns(&self, id: NodeId) -> Vec<(String, Option<Burn>, Burn)> {
        let Some((_, operation)) = self.operation_burn(id) else {
            return Vec::new();
        };
        let selected = self.selection.ids();
        let mut out: Vec<(String, Option<Burn>, Burn)> = Vec::new();
        for leaf in self.burn_leaves(id) {
            if !leaf.stroked || !leaf.nodes.iter().any(|node| selected.contains(node)) {
                continue;
            }
            if out.iter().any(|(key, _, _)| *key == leaf.key) {
                continue;
            }
            let own = leaf.own.and_then(Result::ok);
            out.push((leaf.key, own, burn_of(own, operation, leaf.built_in)));
        }
        out
    }

    /// The Burns rows of the item part of operation `id`; `None` when no selected item with a
    /// stroke runs in it (UX 3.1, Proposal B4).
    pub(in crate::session) fn item_burn_view(&self, id: NodeId) -> Option<ItemBurnView> {
        let items = self.selected_burns(id);
        if items.is_empty() {
            return None;
        }
        let owned = items.iter().filter(|(_, own, _)| own.is_some()).count();
        let own = match owned {
            0 => Some(false),
            n if n == items.len() => Some(true),
            _ => None,
        };
        let values = in_order(items.iter().map(|(_, _, burn)| *burn));
        let first = items[0].1;
        let value = (own == Some(true) && items.iter().all(|(_, o, _)| *o == first))
            .then(|| first.map(Burn::as_str))
            .flatten();
        Some(ItemBurnView { own, value, values })
    }

    /// Picks `value` (`path`, `stroke`, `both`) on operation `id`'s strip, or returns it to unset
    /// with `""` (Automatic burn): one step "Edit settings" (criterion 4). Whether it wrote.
    pub fn set_operation_burn(&mut self, id: NodeId, value: &str) -> bool {
        self.operations.notice = None;
        let burn = match value {
            "" => None,
            text => match Burn::parse(text) {
                Some(burn) => Some(burn),
                None => return false,
            },
        };
        self.write_option_edit(id, OptionEdit::Burn(burn))
    }

    /// The item part's pill of operation `id`: Own copies each selected item's current value
    /// ("Own burn"), Operation's drops the own values ("Back to the operation's"). Whether it
    /// wrote.
    pub fn set_selection_burn_own(&mut self, id: NodeId, own: bool) -> bool {
        let writes: Vec<(String, Option<&'static str>)> = self
            .selected_burns(id)
            .into_iter()
            .filter(|(_, stored, _)| stored.is_some() != own)
            .map(|(key, _, burn)| (key, own.then_some(burn.as_str())))
            .collect();
        let label = if own {
            OWN_BURN_COMMIT_LABEL
        } else {
            OPERATIONS_BURN_COMMIT_LABEL
        };
        self.write_burns(id, &writes, label)
    }

    /// A press on the item part's strip of operation `id`: every selected item gets `value` as
    /// its own; one step "Own burn" while they followed the operation, "Edit settings" while they
    /// were own (UX 10). Whether it wrote.
    pub fn set_selection_burn(&mut self, id: NodeId, value: &str) -> bool {
        let Some(burn) = Burn::parse(value) else {
            return false;
        };
        let items = self.selected_burns(id);
        let all_own = !items.is_empty() && items.iter().all(|(_, own, _)| own.is_some());
        let writes: Vec<(String, Option<&'static str>)> = items
            .into_iter()
            .filter(|(_, own, _)| *own != Some(burn))
            .map(|(key, _, _)| (key, Some(burn.as_str())))
            .collect();
        let label = if all_own {
            EDIT_OPERATION_SETTINGS_COMMIT_LABEL
        } else {
            OWN_BURN_COMMIT_LABEL
        };
        self.write_burns(id, &writes, label)
    }

    fn write_burns(&mut self, id: NodeId, writes: &[(String, Option<&str>)], label: &str) -> bool {
        if writes.is_empty() {
            return false;
        }
        self.recording_unguarded(|this| {
            this.document
                .write_operation_burns(id, writes, label)
                .unwrap_or(false)
        })
    }
}
