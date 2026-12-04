//! The font entries of the device group's library stream as the page calls them
//! (`specs/0116-library-sync` criteria 16 to 19): strings, scalars and byte arrays only (ADR
//! 0001 §5). The bytes of a font cross once per switch-on, the hash is the glue's own.

use curvyo_document_core::{AssetHash, CuttableChoice};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::wasm_devices::WasmDeviceGroup;
use crate::{FontChange, FontInput};

fn cuttable(word: &str) -> CuttableChoice {
    match word {
        "yes" => CuttableChoice::Yes,
        "no" => CuttableChoice::No,
        _ => CuttableChoice::Auto,
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn word(cuttable: CuttableChoice) -> &'static str {
    match cuttable {
        CuttableChoice::Auto => "auto",
        CuttableChoice::Yes => "yes",
        CuttableChoice::No => "no",
    }
}

#[wasm_bindgen]
impl WasmDeviceGroup {
    /// Hands over a licence or readme file of the font the next `library_font_set` switches on.
    pub fn library_font_stage_document(&mut self, name: &str, bytes: Vec<u8>) {
        self.glue.font_stage_document(name, bytes);
    }

    /// Switches a font on with its file bytes: `input` is JSON `{"file_name", "folder"?,
    /// "tags": [..], "favourite", "cuttable": "auto"|"yes"|"no", "entry_kind"?: "inkstitch"}`.
    /// Returns `{"hash"}` or, for a
    /// refusal (criterion 19), `{"notice"}` with its text; a refused font writes nothing.
    pub fn library_font_set(&mut self, input: &str, bytes: Vec<u8>) -> String {
        let Ok(value) = serde_json::from_str::<Value>(input) else {
            return json!({ "notice": "" }).to_string();
        };
        let input = FontInput {
            file_name: value["file_name"].as_str().unwrap_or_default().to_owned(),
            folder: value["folder"].as_str().map(str::to_owned),
            tags: strings(&value["tags"]),
            favourite: value["favourite"].as_bool().unwrap_or(false),
            cuttable: cuttable(value["cuttable"].as_str().unwrap_or("auto")),
            documents: Vec::new(),
        };
        // An Ink/Stitch font's zip is an entry of its own kind (`specs/0160-embroidery` EM59).
        let kind = if value["entry_kind"].as_str() == Some("inkstitch") {
            curvyo_document_core::FontEntryKind::InkStitch
        } else {
            curvyo_document_core::FontEntryKind::File
        };
        match self.glue.font_set_of_kind(input, bytes, kind) {
            Ok(hash) => json!({ "hash": hash.as_str() }),
            Err(notice) => json!({ "notice": notice }),
        }
        .to_string()
    }

    /// Switches an installed catalogue font on (`specs/0160-embroidery` EM66): `input` is the JSON of
    /// [`Self::library_font_set`] plus `"stitch_name"` and `"origin"`; `bytes` the `.ttf`,
    /// `stitch` the zip. Returns `{"hash"}` or `{"notice"}`.
    pub fn library_font_set_catalogue(
        &mut self,
        input: &str,
        bytes: Vec<u8>,
        stitch: Vec<u8>,
    ) -> String {
        let Ok(value) = serde_json::from_str::<Value>(input) else {
            return json!({ "notice": "" }).to_string();
        };
        let font = FontInput {
            file_name: value["file_name"].as_str().unwrap_or_default().to_owned(),
            folder: None,
            tags: strings(&value["tags"]),
            favourite: value["favourite"].as_bool().unwrap_or(false),
            cuttable: cuttable(value["cuttable"].as_str().unwrap_or("auto")),
            documents: Vec::new(),
        };
        let stitch_name = value["stitch_name"].as_str().unwrap_or_default().to_owned();
        let origin = value["origin"].as_str().unwrap_or_default().to_owned();
        match self
            .glue
            .font_set_catalogue(font, bytes, (stitch_name, stitch), origin)
        {
            Ok(hash) => json!({ "hash": hash.as_str() }),
            Err(notice) => json!({ "notice": notice }),
        }
        .to_string()
    }

    /// The installed catalogue fonts (entries with an origin), as JSON `[{"name", "origin",
    /// "ttf_sha256", "stitch_sha256", "stitch_name"}]`; the host's rows and the session's sewing
    /// read it.
    #[must_use]
    pub fn library_font_catalogue(&self) -> String {
        let rows: Vec<Value> = self
            .glue
            .library()
            .font_entries()
            .into_iter()
            .filter_map(|entry| {
                let details = entry.details.filter(|_| entry.sync)?;
                let (origin, stitch) = (details.origin?, details.stitch?);
                let name = details
                    .file_name
                    .rsplit_once('.')
                    .map_or(details.file_name.as_str(), |(stem, _)| stem)
                    .to_owned();
                Some(json!({
                    "name": name,
                    "origin": origin,
                    "ttf_sha256": entry.hash.as_str(),
                    "stitch_sha256": stitch.hash.as_str(),
                    "stitch_name": stitch.name,
                }))
            })
            .collect();
        serde_json::to_string(&rows).unwrap_or_default()
    }

    /// The metadata of the switched-on font `hash` changed here (JSON of `FontLibrary::sync_meta`).
    pub fn library_font_meta(&mut self, hash: &str, meta: &str) {
        let (Some(hash), Ok(value)) = (AssetHash::parse(hash), serde_json::from_str::<Value>(meta))
        else {
            return;
        };
        self.glue.font_meta(
            &hash,
            strings(&value["tags"]),
            value["favourite"].as_bool().unwrap_or(false),
            cuttable(value["cuttable"].as_str().unwrap_or("auto")),
        );
    }

    /// Switches the font `hash` off: its marker stays, its bytes leave the next snapshot.
    pub fn library_font_switch_off(&mut self, hash: &str) {
        if let Some(hash) = AssetHash::parse(hash) {
            self.glue.font_switch_off(&hash);
        }
    }

    /// The font `hash` was deleted here: its entry goes if it was on.
    pub fn library_font_remove(&mut self, hash: &str) {
        if let Some(hash) = AssetHash::parse(hash) {
            self.glue.font_remove(&hash);
        }
    }

    /// The hashes of the font files this host holds (JSON array of 64 hex digit strings).
    pub fn library_font_host_hashes(&mut self, hashes: &str) {
        let hashes: Vec<String> = serde_json::from_str(hashes).unwrap_or_default();
        self.glue
            .font_host_hashes(hashes.iter().filter_map(|h| AssetHash::parse(h)).collect());
    }

    /// The hashes of switched-on fonts whose bytes this host holds but the group does not (JSON
    /// array): the page reads those files and supplies them with `library_font_supply`.
    #[must_use]
    pub fn library_font_wants(&self) -> String {
        let wants = self.glue.font_wants();
        let wants: Vec<&str> = wants.iter().map(AssetHash::as_str).collect();
        serde_json::to_string(&wants).unwrap_or_default()
    }

    /// The bytes of the font file or licence file `hash`, as asked for by `library_font_wants`.
    pub fn library_font_supply(&mut self, hash: &str, bytes: Vec<u8>) {
        if let Some(hash) = AssetHash::parse(hash) {
            self.glue.font_supply_blob(&hash, bytes);
        }
    }

    /// The held bytes of `hash` (a font or licence file that arrived), empty when none.
    #[must_use]
    pub fn library_font_blob(&self, hash: &str) -> Vec<u8> {
        AssetHash::parse(hash)
            .map(|hash| self.glue.font_blob(&hash).to_vec())
            .unwrap_or_default()
    }

    /// The font changes for the page's fonts folder, once, as JSON `[{"hash", "kind":
    /// "add"|"meta"|"removed", "entry_kind": "file"|"inkstitch", "file_name", "folder", "tags", "favourite", "cuttable",
    /// "documents": [{"hash", "name"}]}]`; an "add" carries bytes the page reads with
    /// `library_font_blob`.
    pub fn library_font_arrivals(&mut self) -> String {
        let rows: Vec<Value> = self
            .glue
            .take_font_arrivals()
            .into_iter()
            .map(|arrival| {
                let (kind, details) = match arrival.change {
                    FontChange::Add(details) => ("add", Some(details)),
                    FontChange::Meta(details) => ("meta", Some(details)),
                    FontChange::Removed => ("removed", None),
                };
                json!({
                    "hash": arrival.hash.as_str(),
                    "kind": kind,
                    "entry_kind": details.as_ref().map_or("file", |d| match d.kind {
                        curvyo_document_core::FontEntryKind::InkStitch => "inkstitch",
                        curvyo_document_core::FontEntryKind::File
                        | curvyo_document_core::FontEntryKind::Unknown => "file",
                    }),
                    "file_name": details.as_ref().map(|d| d.file_name.clone()),
                    "folder": details.as_ref().and_then(|d| d.folder.clone()),
                    "tags": details.as_ref().map(|d| d.tags.clone()).unwrap_or_default(),
                    "favourite": details.as_ref().is_some_and(|d| d.favourite),
                    "cuttable": details.as_ref().map_or("auto", |d| word(d.cuttable)),
                    "stitch": details.as_ref().and_then(|d| d.stitch.as_ref())
                        .map(|doc| json!({"hash": doc.hash.as_str(), "name": doc.name})),
                    "origin": details.as_ref().and_then(|d| d.origin.clone()),
                    "documents": details.as_ref().map(|d| d.documents.iter()
                        .map(|doc| json!({"hash": doc.hash.as_str(), "name": doc.name}))
                        .collect::<Vec<_>>()).unwrap_or_default(),
                })
            })
            .collect();
        serde_json::to_string(&rows).unwrap_or_default()
    }
}
