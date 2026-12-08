//! The maker's CNC materials inside a session (`specs/hhhm-cnc-materials` criteria 11, 12,
//! `adrs.md` CM1, CM8): the records of kind `cnc` in `materials/`, the damaged and newer ones
//! listed, never another family's.

use curvyo_cnc_core::{
    CncMaterial, MaterialError, read_cnc_material_record, starter, starters,
    write_cnc_material_record,
};
use curvyo_library_core::record_id;

/// A CNC material record that did not read: listed once, never offered in a pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct SkippedCnc {
    /// The record id.
    pub(in crate::session) id: String,
    /// The reason line: the damage, or "Needs a newer Curvyo".
    pub(in crate::session) reason: String,
}

/// The maker's CNC materials as read, and the ones skipped.
#[derive(Debug, Default)]
pub(in crate::session) struct CncMaterialLibrary {
    /// The materials that read, in file order.
    pub(in crate::session) own: Vec<CncMaterial>,
    /// The damaged and newer records.
    pub(in crate::session) skipped: Vec<SkippedCnc>,
}

impl CncMaterialLibrary {
    /// Reads every CNC material of the host's `(file name, text)` pairs of `materials/`; another
    /// family's record is skipped silently.
    pub(in crate::session) fn load(files: &[(String, String)]) -> Self {
        let mut records: Vec<&(String, String)> = files
            .iter()
            .filter(|(name, _)| record_id(name).is_some())
            .collect();
        records.sort_by(|a, b| a.0.cmp(&b.0));
        let mut library = Self::default();
        for (name, text) in records {
            match read_cnc_material_record(name, text) {
                Ok(material) => library.own.push(material),
                Err(MaterialError::OtherFamily) => {}
                Err(error) => library.skipped.push(SkippedCnc {
                    id: record_id(name).unwrap_or_default().to_owned(),
                    reason: error.to_string(),
                }),
            }
        }
        library
    }

    /// The material `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&CncMaterial> {
        self.own.iter().find(|m| m.id == id)
    }

    /// The material `id`, the maker's or else a starter (live first, `adrs.md` CM5): what a page
    /// runs on, what a pick and Duplicate take. Edits and sync use [`Self::find`] only, so a
    /// starter is read-only and never written.
    pub(in crate::session) fn find_or_starter(&self, id: &str) -> Option<CncMaterial> {
        self.find(id).cloned().or_else(|| starter(id))
    }

    /// The starters in their fixed order (`adrs.md` CM7); never part of [`Self::own`].
    pub(in crate::session) fn starters() -> Vec<CncMaterial> {
        starters()
    }

    /// The materials by name without case, then id: the list's order.
    pub(in crate::session) fn sorted(&self) -> Vec<&CncMaterial> {
        let mut own: Vec<&CncMaterial> = self.own.iter().collect();
        own.sort_by_cached_key(|m| (m.name.to_lowercase(), m.id.clone()));
        own
    }

    /// Adds or replaces the material of its id; a skipped record of that id goes.
    pub(in crate::session) fn put(&mut self, material: CncMaterial) {
        self.skipped.retain(|s| s.id != material.id);
        match self.own.iter_mut().find(|m| m.id == material.id) {
            Some(slot) => *slot = material,
            None => self.own.push(material),
        }
    }

    /// Takes the material `id` out (a skipped record too); whether it was there.
    pub(in crate::session) fn remove(&mut self, id: &str) -> bool {
        let before = self.own.len() + self.skipped.len();
        self.own.retain(|m| m.id != id);
        self.skipped.retain(|s| s.id != id);
        before != self.own.len() + self.skipped.len()
    }

    /// Whether a file in `materials/` holds the CNC material `id`, read or skipped.
    pub(in crate::session) fn on_file(&self, id: &str) -> bool {
        self.find(id).is_some() || self.skipped.iter().any(|s| s.id == id)
    }

    /// The record text of the material `id`.
    pub(in crate::session) fn text(&self, id: &str) -> Option<String> {
        self.find(id).map(write_cnc_material_record)
    }

    /// The ids and texts of every material.
    pub(in crate::session) fn texts(&self) -> Vec<(String, String)> {
        self.own
            .iter()
            .map(|m| (m.id.clone(), write_cnc_material_record(m)))
            .collect()
    }
}
