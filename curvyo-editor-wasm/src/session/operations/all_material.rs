//! The Material for all operations pick of a laser page (`specs/0150` criteria 30 to 34): the
//! write over every operation that can take the material, and the value the pick shows.

use curvyo_document_core::NodeId;
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{PickKind, SettingsRead, StoredSettings, main_set, use_material};
use curvyo_laser_core::{new_interval, set_watts};
use serde::Serialize;

use super::super::Session;
use super::settings::plain;
use super::settings_view::{DisabledPickView, PickView};
use crate::session::materials::SetKindView;

/// What the pick of the Operations tab's head shows (`ux-notes.md` section 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllMaterialView {
    /// The material every operation points to, or the page's default while there is no
    /// operation; `None` for Own numbers and Mixed.
    pub id: Option<String>,
    /// Its name, `None` for Own numbers and Mixed.
    pub name: Option<String>,
    /// The operations differ: Mixed.
    pub mixed: bool,
    /// The materials no operation of the page can take, with the words that replace the symbols.
    pub disabled: Vec<DisabledPickView>,
}

impl Session {
    /// Picks `material` (`None`: Own numbers) for every operation of the active laser page that
    /// can take it, and makes it the page's default material (`specs/0150` criteria 31, 32, 34),
    /// in one step. An operation whose kind has no set in the material is left as it is, without
    /// a notice. Whether anything was written.
    pub fn use_material_on_all(&mut self, material: Option<&str>) -> bool {
        self.operations.notice = None;
        let Some(manufacturing) = self.active_manufacturing().map(|m| m.id) else {
            return false;
        };
        let ids = self.all_operation_ids();
        let found = match material {
            Some(id) => match self.materials.library().find(id).cloned() {
                Some(found) => Some(found),
                None => return false,
            },
            None => None,
        };
        let writes = match &found {
            Some(found) => self.material_writes(&ids, found).0,
            None => self.own_number_writes(&ids),
        };
        let default = found.as_ref().map(|found| found.id.as_str());
        self.write_operations(&writes, |document| {
            document
                .use_material_for_all(manufacturing, default, &writes)
                .unwrap_or(false)
        })
    }

    /// The settings a new operation of `kind` is added with (`specs/0150` criteria 4, 34): the
    /// page's default material when the library has it with a set for the kind, else the copy's
    /// default numbers.
    pub(super) fn new_operation_settings(
        &self,
        kind: OperationKind,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        let own = StoredSettings::own(kind, self.active_defaults().settings(), None);
        let profile = self.active_profile_id().unwrap_or_default();
        let linked = self
            .active_manufacturing()
            .and_then(|m| curvyo_laser_core::job::read_default_material(&m))
            .and_then(|id| self.materials.library().find(&id).cloned())
            .and_then(|found| {
                let stored =
                    use_material(&found, &profile, kind, &SettingsRead::Stored(own.clone()))
                        .ok()?;
                Some((stored, set_watts(&found, &profile, kind, PickKind::Best)))
            });
        let (mut stored, set_w) = linked.unwrap_or((own, None));
        // A new operation remembers the watts it is set for (Proposal) and takes its interval
        // from the head's spot unless the material set has one (`specs/qg91-machine-heads`
        // criteria 15, 27); nothing reads the spot again later (criterion 28).
        if kind.has_interval() {
            stored.interval = new_interval(stored.interval, self.active_spot());
        }
        plain(&self.stamped(stored, set_w))
    }

    /// The operations of the active laser page.
    fn all_operation_ids(&self) -> Vec<NodeId> {
        self.active_operations()
            .map(|active| active.operations.iter().map(|op| op.id).collect())
            .unwrap_or_default()
    }

    /// The pick's display (criterion 33), derived over the operations that read; `None` outside a
    /// laser page. Operations with damaged settings, unknown kinds and test grid rows are left out.
    pub(super) fn all_material_view(&self, pick: &[PickView]) -> Option<AllMaterialView> {
        let manufacturing = self.active_manufacturing()?;
        let targets: Vec<_> = self
            .all_operation_ids()
            .into_iter()
            .filter_map(|id| self.settings_target(id))
            .filter(|target| matches!(target.read, SettingsRead::Stored(_)))
            .collect();
        let named = |id: &str| {
            pick.iter()
                .find(|material| material.id == id)
                .map(|material| material.name.clone())
        };
        let links: Vec<Option<(String, String)>> = targets
            .iter()
            .map(|target| match &target.read {
                SettingsRead::Stored(stored) => stored
                    .material
                    .as_ref()
                    .map(|link| (link.id.clone(), link.name.clone())),
                SettingsRead::Damaged(_) => None,
            })
            .collect();
        let (id, name, mixed) = match links.split_first() {
            None => {
                let default = curvyo_laser_core::job::read_default_material(&manufacturing)
                    .and_then(|id| named(&id).map(|name| (id, name)));
                (
                    default.as_ref().map(|d| d.0.clone()),
                    default.map(|d| d.1),
                    false,
                )
            }
            Some((first, rest))
                if rest
                    .iter()
                    .all(|link| link.as_ref().map(|l| &l.0) == first.as_ref().map(|l| &l.0)) =>
            {
                match first {
                    Some((id, stored)) => (
                        Some(id.clone()),
                        Some(named(id).unwrap_or_else(|| stored.clone())),
                        false,
                    ),
                    None => (None, None, false),
                }
            }
            Some(_) => (None, None, true),
        };
        let needs: Vec<_> = targets.iter().map(|target| main_set(target.kind)).collect();
        let reason = match needs.split_first() {
            Some((first, rest)) if rest.iter().all(|kind| kind == first) => {
                format!("No {} set", first.label())
            }
            _ => "No matching set".to_owned(),
        };
        let disabled = if needs.is_empty() {
            Vec::new()
        } else {
            pick.iter()
                .filter(|material| {
                    needs
                        .iter()
                        .all(|&kind| !material.kinds.contains(&SetKindView::from(kind)))
                })
                .map(|material| DisabledPickView {
                    id: material.id.clone(),
                    reason: reason.clone(),
                })
                .collect()
        };
        Some(AllMaterialView {
            id,
            name,
            mixed,
            disabled,
        })
    }
}
