//! Thin host bridge of embroidery pages (`specs/0160-embroidery` slices 1 and 8, ADR 0098): the
//! Add page machine list, the Fabrics tab's commands, the page's Fabric pick and the import of
//! embroidery files (slice 12).

use wasm_bindgen::prelude::*;

use crate::session::EmbroideryImportOutcome;
use crate::wasm_api::WasmSession;

/// The first 16 bytes of `random`, zero-padded: the caller passes `crypto.getRandomValues`.
fn sixteen(random: &[u8]) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    for (slot, byte) in bytes.iter_mut().zip(random) {
        *slot = *byte;
    }
    bytes
}

/// `Ok(_)` as empty text, an error as its message.
fn message<T>(result: Result<T, String>) -> String {
    result.err().unwrap_or_default()
}

#[wasm_bindgen]
impl WasmSession {
    /// Import of an embroidery file (criteria 134 to 139): `"imported:<paths>"` with its groups
    /// selected, `"nothing:<notice>"` when nothing could be imported, `"error:<sentence>"` for a
    /// name without an embroidery extension. Only `"imported"` changed anything.
    pub fn import_embroidery(&mut self, bytes: &[u8], file_name: &str) -> String {
        match self.session.import_embroidery(bytes, file_name) {
            Ok(EmbroideryImportOutcome::Imported { paths, .. }) => format!("imported:{paths}"),
            Ok(EmbroideryImportOutcome::Nothing(notice)) => format!("nothing:{notice}"),
            Err(message) => format!("error:{message}"),
        }
    }

    /// Trim over of the active embroidery page (`specs/0160` criterion 111): empty, or the field
    /// message.
    pub fn set_embroidery_trim_over(&mut self, text: &str) -> String {
        message(self.session.set_embroidery_trim_over(text))
    }

    /// The machine list of Add page with Embroidery.
    pub fn embroidery_profiles_json(&self) -> String {
        self.session.embroidery_profiles_json()
    }

    /// The Fabrics tab's rows.
    pub fn fabrics_view_json(&self) -> String {
        self.session.fabrics_view_json()
    }

    /// New fabric: the new id, or `invalid:<message>` for a name that does not read.
    pub fn add_fabric(&mut self, name: &str, random: &[u8]) -> String {
        match self.session.add_fabric(name, sixteen(random)) {
            Ok(id) => id,
            Err(message) => format!("invalid:{message}"),
        }
    }

    /// Duplicate: the copy's id, empty when nothing changed.
    pub fn duplicate_fabric(&mut self, id: &str, random: &[u8]) -> String {
        self.session
            .duplicate_fabric(id, sixteen(random))
            .unwrap_or_default()
    }

    /// Rename: empty, or the name message.
    pub fn rename_fabric(&mut self, id: &str, name: &str) -> String {
        message(self.session.rename_fabric(id, name))
    }

    /// A value of an own fabric: empty, or the field message.
    pub fn edit_fabric(&mut self, id: &str, key: &str, text: &str) -> String {
        message(self.session.edit_fabric(id, key, text))
    }

    /// Delete (the second press of the armed trash).
    pub fn delete_fabric(&mut self, id: &str) -> bool {
        self.session.delete_fabric(id)
    }

    /// Moves the own fabric `id` to `index` of the own fabrics (Up, Down, drag); whether it moved.
    pub fn move_fabric(&mut self, id: &str, index: u32) -> bool {
        self.session.move_fabric(id, index as usize)
    }

    /// The Fabric pick of the active embroidery page: an id, or empty for No fabric.
    pub fn use_fabric(&mut self, id: &str) -> bool {
        self.session.use_fabric(id)
    }

    /// Save to library of the page's missing fabric.
    pub fn save_fabric_to_library(&mut self) -> bool {
        self.session.save_fabric_to_library()
    }
}
