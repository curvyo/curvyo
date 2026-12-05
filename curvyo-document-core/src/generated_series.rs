//! The series register of a generated QR code (ADR 0111 decision 1): one more map on the leaf,
//! `generated_series`, opaque here except for the rules that refuse a damaged file, and the commands that write it.
//!
//! ```text
//! generated_series : ONE map, written whole by every Data or Layout edit, Load, Reload, and by a
//!                    template edit that changes `rows` or `extent`
//!   source  : "none" | "counter" | "table"
//!   table   : { asset : "<sha256 hex>", name : text }   (absent = no table loaded)
//!   label   : { text, font, size }                      (absent = no label)
//!   rows    : u32                                       derived
//!   extent  : [x0, y0, x1, y1]                          derived, frame-local mm
//!   + counter, date, size, layout read by the codes extension
//! ```
//!
//! Damage (refused at open): not a map; an unknown `source`; a `table.asset` that is not 64 lower-case
//! hex digits; `rows` not a `u32`; an `extent` that is not four finite numbers within ±1e7 with
//! `x0 <= x1` and `y0 <= y1`. Every other field reads leniently in the extension and is never rewritten on read.

use loro::{LoroMap, LoroValue};
use serde_json::{Map, Value};

use crate::assets::AssetHash;
use crate::document::{Document, OBJECTS_TREE};
use crate::generated_codec::{
    self, GeneratedRecord, frame_is_valid, is_generated_meta, json_to_loro, loro_to_json, value_of,
};
use crate::generated_commands::GeneratedError;
use crate::path_codec::leaf_exists;
use crate::path_model::NodeId;
use crate::paths::tree_id_of;
use crate::text_model::FontRef;
use crate::units::Point;

/// The register's key.
pub(crate) const KEY_SERIES: &str = "generated_series";
/// The commit label of a series setting (`QR series: Columns`), the subject names the field.
pub const CHANGE_SERIES_COMMIT_LABEL: &str = "change_series";
/// The commit label of the first load of a table.
pub const LOAD_SERIES_TABLE_COMMIT_LABEL: &str = "load_series_table";
/// The commit label of a reload of the same file.
pub const RELOAD_SERIES_TABLE_COMMIT_LABEL: &str = "reload_series_table";
/// The commit label of Convert to paths of a series.
pub const CONVERT_SERIES_COMMIT_LABEL: &str = "convert_series";
/// The commit field that names the setting a series step changed.
pub const KEY_SUBJECT_FIELD: &str = "field";

/// The series register as the document stores it.
pub type SeriesMap = Map<String, Value>;

/// What a write does to the series register.
#[derive(Debug, Clone, PartialEq)]
pub enum SeriesChange {
    /// Leave it as it is.
    Keep,
    /// Write this map whole.
    Set(SeriesMap),
    /// Remove the register.
    Remove,
}

/// The four corners of the box a series covers, in document space, clockwise from the frame-local top left.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeriesExtent(pub [Point; 4]);

/// The box rules of the module header.
fn extent_is_valid(value: &Value) -> bool {
    let Some(list) = value.as_array() else {
        return false;
    };
    let numbers: Vec<f64> = list.iter().filter_map(Value::as_f64).collect();
    numbers.len() == 4
        && list.len() == 4
        && numbers.iter().all(|n| n.is_finite() && n.abs() <= 1e7)
        && numbers[0] <= numbers[2]
        && numbers[1] <= numbers[3]
}

/// Whether `map` follows the damage rules.
#[must_use]
pub fn series_is_valid(map: &SeriesMap) -> bool {
    let source_ok = match map.get("source") {
        Some(Value::String(source)) => matches!(source.as_str(), "none" | "counter" | "table"),
        _ => false,
    };
    let table_ok = match map.get("table") {
        None => true,
        Some(Value::Object(table)) => table
            .get("asset")
            .and_then(Value::as_str)
            .is_some_and(|asset| AssetHash::parse(asset).is_some()),
        Some(_) => false,
    };
    let rows_ok = map
        .get("rows")
        .and_then(Value::as_u64)
        .is_some_and(|rows| u32::try_from(rows).is_ok());
    source_ok && table_ok && rows_ok && map.get("extent").is_some_and(extent_is_valid)
}

/// The register: `None` for a damaged one, `Some(None)` when there is none.
#[allow(clippy::option_option)]
pub(crate) fn read_series(meta: &LoroMap) -> Option<Option<SeriesMap>> {
    let Some(value) = value_of(meta, KEY_SERIES) else {
        return Some(None);
    };
    let LoroValue::Map(_) = value else {
        return None;
    };
    let Value::Object(map) = loro_to_json(&value) else {
        return None;
    };
    series_is_valid(&map).then_some(Some(map))
}

fn write_series(meta: &LoroMap, map: &SeriesMap) {
    // invariant: inserting a plain value under a known key on an attached map cannot fail.
    #[allow(clippy::unwrap_used)]
    meta.insert(KEY_SERIES, json_to_loro(&Value::Object(map.clone())))
        .unwrap();
}

/// The hash of the table a register names.
#[must_use]
pub fn series_table_hash(map: &SeriesMap) -> Option<AssetHash> {
    map.get("table")?
        .get("asset")?
        .as_str()
        .and_then(AssetHash::parse)
}

/// The face of the label of a register (`{"font": {"family", ...}}`), `None` for the included sans.
fn series_label_font(map: &SeriesMap) -> Option<FontRef> {
    let font = map.get("label")?.get("font")?.get("font")?.as_object()?;
    let text = |key: &str| font.get(key)?.as_str().map(str::to_owned);
    Some(FontRef {
        family: text("family")?,
        style: text("style")?,
        face_hash: text("face_hash")?,
        face_index: u32::try_from(font.get("face_index")?.as_u64()?).ok()?,
        kind: crate::text_model::FontKind::Outline,
    })
}

impl Document {
    /// The series register of the generated object `id`, `None` for an ordinary code or a damaged register.
    #[must_use]
    pub fn generated_series(&self, id: NodeId) -> Option<SeriesMap> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let tree_id = tree_id_of(id);
        if !leaf_exists(&tree, tree_id) {
            return None;
        }
        let meta = tree.get_meta(tree_id).ok()?;
        if !is_generated_meta(&meta) {
            return None;
        }
        read_series(&meta).flatten()
    }

    /// The hashes of the tables the series in the tree name (for the pruner, the sync and the recovery copies).
    #[must_use]
    pub fn used_table_hashes(&self) -> std::collections::HashSet<AssetHash> {
        self.object_ids()
            .into_iter()
            .filter_map(|id| self.generated_series(id))
            .filter_map(|series| series_table_hash(&series))
            .collect()
    }

    /// The faces the labels of the series in the tree use.
    pub(crate) fn series_label_fonts(&self) -> Vec<FontRef> {
        self.object_ids()
            .into_iter()
            .filter_map(|id| self.generated_series(id))
            .filter_map(|series| series_label_font(&series))
            .collect()
    }

    /// [`Document::change_generated`] with the series register in the same commit.
    ///
    /// # Errors
    /// As [`Document::change_generated`]; [`GeneratedError::Invalid`] also for a register that breaks its rules.
    ///
    /// # Panics
    /// Does not panic in practice: every write goes to a node this call just confirmed live.
    pub fn change_generated_with_series(
        &self,
        id: NodeId,
        record: &GeneratedRecord,
        frame: crate::affine::Affine,
        series: &SeriesChange,
        label: &str,
        subject: &[(&str, String)],
    ) -> Result<(), GeneratedError> {
        if matches!(series, SeriesChange::Set(map) if !series_is_valid(map)) {
            return Err(GeneratedError::Invalid);
        }
        if !crate::generated_commands::record_is_valid(record) || !frame_is_valid(frame) {
            return Err(GeneratedError::Invalid);
        }
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let tree_id = tree_id_of(id);
        if !leaf_exists(&tree, tree_id) {
            return Err(GeneratedError::NoSuchObject);
        }
        let meta = tree
            .get_meta(tree_id)
            .map_err(|_| GeneratedError::NoSuchObject)?;
        if !is_generated_meta(&meta) {
            return Err(GeneratedError::NotGenerated);
        }
        if generated_codec::read_record(&meta).as_ref() != Some(record) {
            generated_codec::write_record(&meta, record);
        }
        if generated_codec::read_frame(&meta) != Some(frame) {
            generated_codec::write_frame(&meta, frame);
        }
        match series {
            SeriesChange::Keep => {}
            SeriesChange::Set(map) => {
                if read_series(&meta).flatten().as_ref() != Some(map) {
                    write_series(&meta, map);
                }
            }
            SeriesChange::Remove => {
                if meta.get(KEY_SERIES).is_some() {
                    // invariant: deleting a key just confirmed present on an attached map cannot fail.
                    #[allow(clippy::unwrap_used)]
                    meta.delete(KEY_SERIES).unwrap();
                }
            }
        }
        self.commit_with_label_and(label, subject);
        Ok(())
    }
}
