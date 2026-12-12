//! The catalogue stitch fonts of the online state (`specs/0160-embroidery` criteria 175, 176,
//! 179, EM66): what the font library holds of them, and Install and Update, which fetch both
//! files and check them against the index before anything is kept.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use curvyo_library_core::{Catalogue, Failure, FontCatalogueEntry, SourceEntry};
use curvyo_storage_io::{FontFile, Transport, fetch_font_file};
use curvyo_ui_core::library_online::FontInstall;

use crate::online_state::OnlineState;

/// One catalogue font the font library holds, as the page says it: its `origin` register
/// (`<catalogue address>#<font path>`) and the hashes of its two files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct InstalledFont {
    pub(crate) name: String,
    pub(crate) origin: String,
    pub(crate) ttf_sha256: String,
    pub(crate) stitch_sha256: String,
    /// The `.ttf` as kept in the fonts folder; empty for a record that only the library list
    /// (a paired device) knows.
    #[serde(default)]
    pub(crate) ttf_file: String,
    /// The zip as kept in `stitch-fonts/`; empty as `ttf_file`.
    #[serde(default)]
    pub(crate) stitch_file: String,
    /// The name of the source it came from ("Curvyo stitch fonts"), for Info's Source row.
    #[serde(default)]
    pub(crate) source: String,
}

impl InstalledFont {
    /// The catalogue address and the font's path in it.
    fn place(&self) -> Option<(&str, &str)> {
        self.origin.split_once('#')
    }
}

/// The host record of the installed catalogue fonts, `catalogue-fonts.json` beside
/// `font-library.toml` (ADR 0100 EM66 note, Frage 514 A): it works without a paired device.
fn read_record(file: &Path) -> Vec<InstalledFont> {
    curvyo_storage_io::read_optional(file)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_record(file: &Path, fonts: &[InstalledFont]) {
    if let Ok(text) = serde_json::to_vec_pretty(fonts) {
        let _ = curvyo_storage_io::ensure_parent_dir(file)
            .and_then(|()| curvyo_storage_io::write_atomic(file, &text));
    }
}

/// The checked files of one catalogue font, ready to be kept.
#[derive(Debug, Serialize)]
pub(crate) struct FetchedFont {
    pub(crate) name: String,
    /// `<id>.ttf` and its bytes.
    pub(crate) ttf_name: String,
    #[serde(skip)]
    pub(crate) ttf: Vec<u8>,
    /// `<id>.stitch.zip` and its bytes.
    pub(crate) stitch_name: String,
    #[serde(skip)]
    pub(crate) stitch: Vec<u8>,
    /// `<catalogue address>#<font path>`, the library's `origin` register.
    pub(crate) origin: String,
}

impl OnlineState {
    /// The page's list of the catalogue fonts its library list holds (a paired device):
    /// kept beside the host's own record, which stays the truth for the files it kept.
    pub(crate) fn set_installed(&self, fonts: Vec<InstalledFont>) {
        let mut held = self
            .installed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let kept: Vec<InstalledFont> = held
            .iter()
            .filter(|f| !f.ttf_file.is_empty() && !fonts.iter().any(|n| n.origin == f.origin))
            .cloned()
            .collect();
        let copied = fonts.into_iter().map(|mut font| {
            if let Some(own) = held.iter().find(|f| f.origin == font.origin) {
                font.ttf_file.clone_from(&own.ttf_file);
                font.stitch_file.clone_from(&own.stitch_file);
                font.source.clone_from(&own.source);
            }
            font
        });
        *held = copied.chain(kept).collect();
        self.persist(&held);
    }

    /// Install or Update kept `font`: it replaces the record of its origin (`catalogue-fonts.json`).
    pub(crate) fn add_installed(&self, font: InstalledFont) {
        let mut held = self
            .installed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        held.retain(|f| f.origin != font.origin);
        held.push(font);
        self.persist(&held);
    }

    /// Where the host record lives (`catalogue-fonts.json`) and the fonts folder whose `.ttf`
    /// files it is checked against; reads the record. Called once at start.
    pub(crate) fn use_record(&self, file: PathBuf, fonts_dir: PathBuf) {
        let read = read_record(&file);
        *self
            .installed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = read;
        *self
            .record
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((file, fonts_dir));
    }

    /// The installed fonts whose `.ttf` the host still keeps (Remove in the Fonts tab deletes it).
    pub(crate) fn installed_now(&self) -> Vec<InstalledFont> {
        let held = self
            .installed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let record = self
            .record
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        held.iter()
            .filter(|f| {
                f.ttf_file.is_empty()
                    || record
                        .as_ref()
                        .is_none_or(|(_, dir)| dir.join(&f.ttf_file).is_file())
            })
            .cloned()
            .collect()
    }

    fn persist(&self, fonts: &[InstalledFont]) {
        let record = self
            .record
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((file, _)) = record.as_ref() {
            write_record(file, fonts);
        }
    }

    /// The licence the installed `.ttf` of `font` states (Frage 515 A), `None` without the file.
    fn installed_licence(&self, font: &InstalledFont) -> Option<String> {
        let dir = self
            .record
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|(_, dir)| dir.clone())?;
        if font.ttf_file.is_empty() {
            return None;
        }
        let bytes = std::fs::read(dir.join(&font.ttf_file)).ok()?;
        let mut store = curvyo_text_core::FaceStore::new();
        let key = store.add(bytes, 0).ok()?;
        curvyo_text_core::font_info(store.get(&key)?).licence
    }

    /// What the library says of each font of `entry`'s index, by font path (`FontInstall`).
    pub(crate) fn font_states(
        &self,
        entry: &SourceEntry,
        catalogue: Option<&Catalogue>,
    ) -> HashMap<String, FontInstall> {
        let mut states = HashMap::new();
        let Some(catalogue) = catalogue else {
            return states;
        };
        for font in &self.installed_now() {
            let Some((address, path)) = font.place().filter(|(a, _)| *a == entry.address) else {
                continue;
            };
            let _ = address;
            let state = match catalogue.fonts.iter().find(|f| f.path == path) {
                Some(listed)
                    if listed.ttf_sha256 == font.ttf_sha256
                        && listed.stitch_sha256 == font.stitch_sha256 =>
                {
                    FontInstall::Installed
                }
                Some(listed) => FontInstall::Update {
                    licence_was: curvyo_ui_core::library_online::licence_was(
                        self.installed_licence(font).as_deref(),
                        listed.licence.as_ref(),
                    ),
                },
                None => FontInstall::Gone(font.name.clone()),
            };
            states.insert(path.to_owned(), state);
        }
        let failures = self
            .font_failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for ((key, path), failure) in failures.iter() {
            if *key == entry.key() {
                let update = states.contains_key(path);
                states.insert(
                    path.clone(),
                    FontInstall::Failed {
                        failure: *failure,
                        update,
                    },
                );
            }
        }
        states
    }

    /// The specimen SVG or the stitch preview PNG of the font at `path`, checked by its hash;
    /// once per session.
    pub(crate) fn font_picture(
        &self,
        transport: &dyn Transport,
        entry: &SourceEntry,
        path: &str,
        file: FontFile,
    ) -> Option<std::sync::Arc<Vec<u8>>> {
        let key = entry.key();
        let slot = (path.to_owned(), file as u8);
        if let Some(Some(done)) = self.with(&key, |held| held.font_pictures.get(&slot).cloned()) {
            return Some(done);
        }
        let listed: FontCatalogueEntry = self.with(&key, |held| {
            held.catalogue
                .as_ref()
                .and_then(|c| c.fonts.iter().find(|f| f.path == path).cloned())
        })?;
        let bytes = self
            .sent(transport, entry, |t| {
                fetch_font_file(t, &entry.address, &listed, file)
            })
            .ok()
            .map(std::sync::Arc::new);
        // Only a picture that came is kept: a failure (offline, a busy host) is asked again by the
        // next tile or place, so a tile never stays without its specimen for the session.
        if bytes.is_some() {
            self.with(&key, |held| {
                held.font_pictures.insert(slot, bytes.clone());
            });
        }
        bytes
    }

    /// Install or Update: fetches the `.ttf` and the stitch zip of the font at `path`, checks both
    /// against the index (`0138` criterion 8) and returns them; nothing is kept here. A failure
    /// is remembered for the row and leaves everything as it was.
    pub(crate) fn fetch_font(
        &self,
        transport: &dyn Transport,
        entry: &SourceEntry,
        path: &str,
    ) -> Result<FetchedFont, Failure> {
        let key = entry.key();
        let listed: FontCatalogueEntry = self
            .with(&key, |held| {
                held.catalogue
                    .as_ref()
                    .and_then(|c| c.fonts.iter().find(|f| f.path == path).cloned())
            })
            .ok_or(Failure::Invalid)?;
        let fetched = self.sent(transport, entry, |t| {
            let ttf = fetch_font_file(t, &entry.address, &listed, FontFile::Ttf)?;
            let stitch = fetch_font_file(t, &entry.address, &listed, FontFile::Stitch)?;
            Ok((ttf, stitch))
        });
        let mut failures = self
            .font_failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match fetched {
            Ok((ttf, stitch)) => {
                failures.remove(&(key, path.to_owned()));
                Ok(FetchedFont {
                    name: listed.name.clone(),
                    ttf_name: format!("{}.ttf", listed.id()),
                    ttf,
                    stitch_name: format!("{}.stitch.zip", listed.id()),
                    stitch,
                    origin: format!("{}#{path}", entry.address),
                })
            }
            Err(failure) => {
                failures.insert((key, path.to_owned()), failure);
                Err(failure)
            }
        }
    }
}

#[cfg(test)]
#[path = "online_fonts_tests.rs"]
mod tests;
