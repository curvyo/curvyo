//! The fabric of an embroidery page (`specs/0160-embroidery` criteria 97 to 100, 103, `adrs.md`
//! EM24): the stored link resolved against the library, the pick, the settings operations sew
//! with, and the values last seen following the library.

use curvyo_document_core::{ManufacturingSnapshot, NodeId, OperationSnapshot};
use curvyo_embroidery_core::{
    EmbroiderySettings, FABRIC_BUILTINS, FABRIC_REGISTER, Fabric, FabricValues, OpKind, PROCESS_ID,
    PageFabric, ThreadColour, apply_fabric, read_overrides,
};
use serde_json::Value;

use super::super::Session;
use super::EmbroideryPage;

/// The step of a pick (criterion 97).
const USE_FABRIC_LABEL: &str = "use_fabric";
/// Its History name.
const USE_FABRIC: &str = "Use fabric";

/// A page's fabric: its stored link and the library's fabric of that id when there is one.
#[derive(Debug, Clone)]
pub(in crate::session) struct ActiveFabric {
    /// The link as stored, values last seen included.
    pub(in crate::session) link: PageFabric,
    /// How many of the stored values were damaged.
    pub(in crate::session) damaged: usize,
    /// The library's fabric; `None` when it is missing (criterion 100).
    pub(in crate::session) live: Option<Fabric>,
}

impl ActiveFabric {
    /// The values operations sew with: the library's (live), else the ones last seen.
    pub(in crate::session) fn values(&self) -> FabricValues {
        self.live.as_ref().map_or(self.link.values, |f| f.values)
    }

    /// The link as it reads now: the library's name and values when the fabric is there.
    pub(in crate::session) fn current(&self) -> PageFabric {
        self.live.as_ref().map_or_else(
            || self.link.clone(),
            |f| PageFabric::new(&f.id, &f.name, f.modified, f.values),
        )
    }
}

/// The stored link of the page `manufacturing`.
fn stored_link(manufacturing: &ManufacturingSnapshot) -> Option<(PageFabric, usize)> {
    manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.{FABRIC_REGISTER}"))
        .and_then(PageFabric::read)
}

impl EmbroideryPage {
    /// The settings and thread operation `op` of `kind` sews with: its own, with the page
    /// fabric's values for every field it did not type (criterion 98).
    pub(in crate::session) fn effective(
        &self,
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> (EmbroiderySettings, ThreadColour, usize) {
        let (own, thread, damaged) = Self::settings_of(kind, op);
        let Some(fabric) = &self.fabric else {
            return (own, thread, damaged);
        };
        let overrides = Self::overrides_of(kind, op);
        let values = fabric.values();
        (
            apply_fabric(kind, own, &overrides, Some(&values)),
            thread,
            damaged,
        )
    }

    /// The fields operation `op` of `kind` typed while a fabric applied.
    pub(in crate::session) fn overrides_of(
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> Vec<curvyo_embroidery_core::Field> {
        op.settings
            .as_ref()
            .and_then(Value::as_object)
            .map(|stored| read_overrides(kind, stored))
            .unwrap_or_default()
    }
}

impl Session {
    /// The fabric of the page `manufacturing`, resolved against the library.
    pub(in crate::session) fn active_fabric(
        &self,
        manufacturing: &ManufacturingSnapshot,
    ) -> Option<ActiveFabric> {
        let (link, damaged) = stored_link(manufacturing)?;
        let live = self.fabric(&link.id);
        Some(ActiveFabric {
            link,
            damaged,
            live,
        })
    }

    /// Every fabric the pick lists: the built-ins in their order, then the maker's (criterion 97;
    /// damaged ones are not listed).
    pub(in crate::session) fn pickable_fabrics(&self) -> Vec<Fabric> {
        FABRIC_BUILTINS
            .iter()
            .map(curvyo_embroidery_core::BuiltinFabric::fabric)
            .chain(self.ordered_fabrics().into_iter().cloned())
            .collect()
    }

    /// The Fabric pick of the active embroidery page (criterion 97): `id`, or `""` for No
    /// fabric, one step "Use fabric". Operations keep their own fields and overrides. Whether
    /// anything changed.
    pub fn use_fabric(&mut self, id: &str) -> bool {
        let Some(page) = self.active_embroidery() else {
            return false;
        };
        let value = if id.is_empty() {
            None
        } else {
            let Some(fabric) = self.fabric(id) else {
                return false;
            };
            Some(
                PageFabric::new(&fabric.id, &fabric.name, fabric.modified, fabric.values)
                    .to_value(),
            )
        };
        self.recording_named(USE_FABRIC.to_owned(), |this| {
            this.document
                .set_process_register(page.id, FABRIC_REGISTER, value.as_ref(), USE_FABRIC_LABEL)
                .unwrap_or(false)
        })
    }

    /// The values last seen of every page whose fabric the library holds follow it (ADR 0054 §3,
    /// `adrs.md` EM24), at a fabric edit and at a save: one reserved commit, no step.
    pub(in crate::session) fn refresh_fabric_links(&mut self) {
        let writes: Vec<(NodeId, &str, Value)> = self
            .document
            .manufacturings()
            .iter()
            .filter(|m| m.process == PROCESS_ID)
            .filter_map(|m| {
                let active = self.active_fabric(m)?;
                active.live.as_ref()?;
                let current = active.current();
                (current != active.link).then(|| (m.id, FABRIC_REGISTER, current.to_value()))
            })
            .collect();
        if !writes.is_empty() {
            let _ = self.document.refresh_process_registers(&writes);
        }
    }
}
