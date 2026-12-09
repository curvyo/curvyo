//! The per-family part of the library sync (`specs/0116-library-sync`, ADR 0097 §4, `0159` L2):
//! each synced record's local text, merge, local write and conflict copy, dispatched on its
//! `kind`, in `machines/` and `materials/` alike.

use curvyo_document_core::LibraryKind;
use curvyo_laser_core::library::{read_record as read_material, write_record as write_material};
use curvyo_laser_core::{
    RecordMerge, merge_machine_record, merge_material_record, read_record as read_machine,
    record_file_name, write_record as write_machine,
};
use curvyo_ui_core::library_text as texts;
use curvyo_ui_core::preset_record::merge_preset_record;

use super::Session;

impl Session {
    /// The canonical text of the machine record `id` of any family, the built-ins included.
    pub(in crate::session) fn machine_record_text(&self, id: &str) -> Option<String> {
        self.manufacturing
            .machine
            .profiles
            .find(id)
            .map(write_machine)
            .or_else(|| {
                self.manufacturing
                    .plotter
                    .find(id)
                    .map(curvyo_cutter_core::write_record)
            })
            .or_else(|| {
                self.manufacturing
                    .embroidery
                    .find(id)
                    .map(curvyo_embroidery_core::write_record)
            })
            .or_else(|| {
                self.manufacturing
                    .cnc
                    .find(id)
                    .map(crate::session::cnc::write_record)
            })
    }

    /// The canonical text of the material record `id` of any family: a laser material or a
    /// fabric.
    pub(in crate::session) fn material_record_text(&self, id: &str) -> Option<String> {
        self.materials
            .library()
            .text(id)
            .map(str::to_owned)
            .or_else(|| self.manufacturing.embroidery.fabrics.text(id))
            .or_else(|| self.manufacturing.plotter.materials.text(id))
            .or_else(|| self.manufacturing.cnc.materials.text(id))
    }

    /// The name of the material record `id` of any family, for its notice.
    pub(in crate::session) fn material_record_name(&self, id: &str) -> Option<String> {
        self.materials
            .library()
            .name_of(id)
            .map(str::to_owned)
            .or_else(|| {
                let fabric = self.manufacturing.embroidery.fabrics.find(id)?;
                Some(fabric.name.clone())
            })
            .or_else(|| {
                let material = self.manufacturing.plotter.materials.find(id)?;
                Some(material.name.clone())
            })
            .or_else(|| {
                let material = self.manufacturing.cnc.materials.find(id)?;
                Some(material.name.clone())
            })
    }

    /// The record text `text` of `materials/` becomes the local record `id` of the family its
    /// `kind` names.
    pub(in crate::session) fn restore_material_record(&mut self, id: &str, text: &str) {
        if curvyo_embroidery_core::is_fabric_record(text) {
            if let Ok(fabric) =
                curvyo_embroidery_core::read_fabric_record(&record_file_name(id), text)
            {
                self.manufacturing.embroidery.fabrics.put(fabric);
                self.refresh_fabric_links();
            }
        } else if curvyo_cutter_core::is_cutter_material_record(text) {
            if let Ok(material) =
                curvyo_cutter_core::read_material_record(&record_file_name(id), text)
            {
                self.manufacturing.plotter.materials.put(material);
            }
        } else if curvyo_cnc_core::is_cnc_material_record(text) {
            if let Ok(material) =
                curvyo_cnc_core::read_cnc_material_record(&record_file_name(id), text)
            {
                self.manufacturing.cnc.materials.put(material);
                self.refresh_cnc_material_copies();
            }
        } else {
            self.materials.library_mut().restore(id, Some(text));
        }
    }

    /// The merge of the family whose `kind` the incoming record names (ADR 0097 §4).
    pub(in crate::session) fn record_merge(
        kind: LibraryKind,
        id: &str,
        text: &str,
        local: Option<&str>,
    ) -> RecordMerge {
        match kind {
            LibraryKind::Machine if is_cutter_record(text) => {
                curvyo_cutter_core::merge_cutter_record(id, text, local)
            }
            LibraryKind::Machine if is_embroidery_record(text) => {
                curvyo_embroidery_core::merge_embroidery_record(id, text, local)
            }
            LibraryKind::Machine if is_cnc_record(text) => {
                crate::session::cnc::merge_record(id, text, local)
            }
            LibraryKind::Machine => merge_machine_record(id, text, local),
            LibraryKind::Material if curvyo_embroidery_core::is_fabric_record(text) => {
                curvyo_embroidery_core::merge_fabric_record(id, text, local)
            }
            LibraryKind::Material if curvyo_cutter_core::is_cutter_material_record(text) => {
                curvyo_cutter_core::merge_cutter_material_record(id, text, local)
            }
            LibraryKind::Material if curvyo_cnc_core::is_cnc_material_record(text) => {
                curvyo_cnc_core::merge_cnc_material_record(id, text, local)
            }
            LibraryKind::Material => merge_material_record(id, text, local),
            LibraryKind::GeneratorPreset => merge_preset_record(id, text, local),
            LibraryKind::Tool => curvyo_cnc_core::merge_tool_record(id, text, local),
            LibraryKind::Palette => {
                curvyo_ui_core::palette_store::merge_palette_record(id, text, local)
            }
        }
    }

    /// The conflict copy's record text (criterion 9): the loser renamed
    /// "<name> (from your devices)" when its text parses — everything else of the record stays
    /// as it travelled — else the loser's bytes as they are; with the name for the notice, or
    /// `None` when the text did not parse.
    pub(in crate::session) fn conflict_copy(
        kind: LibraryKind,
        id: &str,
        loser: &str,
    ) -> (String, Option<String>) {
        let file = record_file_name(id);
        match kind {
            LibraryKind::Machine => match read_machine(&file, loser) {
                Ok(mut profile) => {
                    let name = texts::conflict_copy_name(&profile.values.name);
                    profile.values.name.clone_from(&name);
                    (write_machine(&profile), Some(name))
                }
                Err(_) => match curvyo_cutter_core::read_record(&file, loser) {
                    Ok(mut profile) => {
                        let name = texts::conflict_copy_name(&profile.values.name);
                        profile.values.name.clone_from(&name);
                        (curvyo_cutter_core::write_record(&profile), Some(name))
                    }
                    Err(_) => match curvyo_embroidery_core::read_record(&file, loser) {
                        Ok(mut profile) => {
                            let name = texts::conflict_copy_name(&profile.values.name);
                            profile.values.name.clone_from(&name);
                            (curvyo_embroidery_core::write_record(&profile), Some(name))
                        }
                        Err(_) => match crate::session::cnc::read_record(&file, loser) {
                            Ok(mut profile) => {
                                let name = texts::conflict_copy_name(&profile.values.name);
                                profile.values.name.clone_from(&name);
                                (crate::session::cnc::write_record(&profile), Some(name))
                            }
                            Err(_) => (loser.to_owned(), None),
                        },
                    },
                },
            },
            LibraryKind::Material if curvyo_embroidery_core::is_fabric_record(loser) => {
                match curvyo_embroidery_core::read_fabric_record(&file, loser) {
                    Ok(mut fabric) => {
                        let name = texts::conflict_copy_name(&fabric.name);
                        fabric.name = name.chars().take(60).collect();
                        (
                            curvyo_embroidery_core::write_fabric_record(&fabric),
                            Some(name),
                        )
                    }
                    Err(_) => (loser.to_owned(), None),
                }
            }
            LibraryKind::Material if curvyo_cutter_core::is_cutter_material_record(loser) => {
                match curvyo_cutter_core::read_material_record(&file, loser) {
                    Ok(mut material) => {
                        let name = texts::conflict_copy_name(&material.name);
                        material.name = name.chars().take(60).collect();
                        (
                            curvyo_cutter_core::write_material_record(&material),
                            Some(name),
                        )
                    }
                    Err(_) => (loser.to_owned(), None),
                }
            }
            LibraryKind::Material if curvyo_cnc_core::is_cnc_material_record(loser) => {
                match curvyo_cnc_core::read_cnc_material_record(&file, loser) {
                    Ok(mut material) => {
                        let name = texts::conflict_copy_name(&material.name);
                        material.name = name.chars().take(40).collect();
                        (
                            curvyo_cnc_core::write_cnc_material_record(&material),
                            Some(name),
                        )
                    }
                    Err(_) => (loser.to_owned(), None),
                }
            }
            LibraryKind::Material => match read_material(&file, loser) {
                Ok(mut material) => {
                    let name = texts::conflict_copy_name(&material.name);
                    material.name.clone_from(&name);
                    (write_material(&material), Some(name))
                }
                Err(_) => (loser.to_owned(), None),
            },
            LibraryKind::GeneratorPreset | LibraryKind::Palette => (loser.to_owned(), None),
            LibraryKind::Tool => match curvyo_cnc_core::read_tool_record(&file, loser) {
                Ok(mut tool) => {
                    let name = texts::conflict_copy_name(&tool.tool.name());
                    tool.tool.named = Some(name.chars().take(40).collect());
                    (curvyo_cnc_core::write_tool_record(&tool), Some(name))
                }
                Err(_) => (loser.to_owned(), None),
            },
        }
    }
}

/// Whether `text` is a record of kind `cutter` (ADR 0097 §4: the merge follows the kind).
pub(in crate::session) fn is_cutter_record(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|value| value.get("kind").and_then(serde_json::Value::as_str) == Some("cutter"))
}

/// Whether `text` is a record of kind `embroidery` (ADR 0097 §4: the merge follows the kind).
pub(in crate::session) fn is_embroidery_record(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|value| {
        value.get("kind").and_then(serde_json::Value::as_str) == Some("embroidery")
    })
}

/// Whether `text` is a record of kind `cnc` (ADR 0097 §4: the merge follows the kind).
pub(in crate::session) fn is_cnc_record(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .is_ok_and(|value| value.get("kind").and_then(serde_json::Value::as_str) == Some("cnc"))
}
