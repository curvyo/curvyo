//! The list of recently opened or saved documents, `recent-documents.toml` in the app data
//! directory (`specs/39n4-recent-documents`): its text, its order and which of its files still
//! exist. It is never sent anywhere and never synced.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file's name in the app data directory, beside `recent-workspaces.toml`.
pub const RECENT_DOCUMENTS_FILE: &str = "recent-documents.toml";
/// The `format` this build writes and the newest it reads.
pub const RECENT_DOCUMENTS_FORMAT: u32 = 1;
/// The most documents the list keeps.
pub const MAX_RECENT_DOCUMENTS: usize = 10;

/// Why the text was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecentDocumentsError {
    /// The file was written by a newer build; it is never written over.
    #[error("the recent documents file was made by a newer Curvyo")]
    Newer,
    /// The text is not a recents file; the next write replaces it **(Proposal)**: it holds no
    /// work, only shortcuts.
    #[error("the recent documents file is damaged")]
    Damaged,
}

/// One row of the list as the File tab shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentDocument {
    /// The file's name.
    pub name: String,
    /// The folder the file lies in.
    pub folder: PathBuf,
    /// The file's full path.
    pub path: PathBuf,
    /// Whether the file exists now; a missing one is shown "Not found".
    pub found: bool,
}

/// The recent documents, most recent first, at most [`MAX_RECENT_DOCUMENTS`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentDocuments {
    paths: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecentsToml {
    format: u32,
    paths: Vec<String>,
}

#[derive(Deserialize)]
struct RecentsVersion {
    format: u32,
}

impl RecentDocuments {
    /// The list in `text`.
    ///
    /// # Errors
    /// [`RecentDocumentsError::Newer`] or [`RecentDocumentsError::Damaged`].
    pub fn parse(text: &str) -> Result<Self, RecentDocumentsError> {
        let version: RecentsVersion =
            toml::from_str(text).map_err(|_| RecentDocumentsError::Damaged)?;
        if version.format > RECENT_DOCUMENTS_FORMAT {
            return Err(RecentDocumentsError::Newer);
        }
        let file: RecentsToml = toml::from_str(text).map_err(|_| RecentDocumentsError::Damaged)?;
        let mut list = Self::default();
        for path in file.paths.iter().rev() {
            list.put_first(PathBuf::from(path));
        }
        Ok(list)
    }

    /// The text of the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let file = RecentsToml {
            format: RECENT_DOCUMENTS_FORMAT,
            paths: self
                .paths
                .iter()
                .filter_map(|path| path.to_str().map(str::to_string))
                .collect(),
        };
        // invariant: a struct of an integer and strings always serialises.
        toml::to_string(&file).unwrap_or_default()
    }

    /// Puts the document at `path` first. Two spellings of one file (a `..`, a link) are one
    /// entry: the path is made canonical when the file exists. The oldest entry past the limit is
    /// dropped. A path that is not UTF-8 text is not kept **(Proposal)**: the file is TOML text.
    pub fn opened(&mut self, path: &Path) {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.put_first(canonical);
    }

    fn put_first(&mut self, path: PathBuf) {
        if path.to_str().is_none() {
            return;
        }
        self.paths.retain(|kept| kept != &path);
        self.paths.insert(0, path);
        self.paths.truncate(MAX_RECENT_DOCUMENTS);
    }

    /// Removes the entry at `index`; no file is touched. An index past the end changes nothing.
    pub fn remove(&mut self, index: usize) {
        if index < self.paths.len() {
            self.paths.remove(index);
        }
    }

    /// Empties the list; no file is touched.
    pub fn clear(&mut self) {
        self.paths.clear();
    }

    /// The path at `index`, the one a row opens.
    #[must_use]
    pub fn path(&self, index: usize) -> Option<&Path> {
        self.paths.get(index).map(PathBuf::as_path)
    }

    /// The rows, most recent first, each checked for existence now.
    #[must_use]
    pub fn rows(&self) -> Vec<RecentDocument> {
        self.paths
            .iter()
            .map(|path| RecentDocument {
                name: path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                ),
                folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
                path: path.clone(),
                found: path.is_file(),
            })
            .collect()
    }
}
