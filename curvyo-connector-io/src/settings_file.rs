//! The write of a settings file (ADR rgmg decision 5, shared by every whole-file source, `LinuxCNC`'s
//! INI and a Duet's `config.g`): the file is
//! re-read and its hash compared, the changed values are spliced by core's `apply`, a backup is
//! written, read back and compared, and only then a temporary file in the file's own directory
//! replaces the original with an atomic rename. A failure at any step leaves the original as it
//! was. The file system is a trait so the tests can fail every step.
//!
//! Path rules (**Proposal**, the ADR names none): the one file is the configured path, taken as
//! it is (config validation refuses a relative path and a `..` part); a write refuses when that
//! path is a symbolic link, because the rename would replace the link with a regular file; the
//! backup folder and the temporary file are Curvyo's own names beside the file.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use curvyo_connector_core::ini::{FileHash, IniDoc, MAX_INI_BYTES, RowFate, SettingsFile, fate};
use curvyo_connector_core::{
    SettingResult, SettingText, SettingWrite, SettingsSource, SettingsTable, WriteOutcome,
    apply_for, parse_for, same,
};
use sha2::{Digest, Sha256};

use crate::hex::encode as hex_encode;

/// The file operations a write needs; each is `std::fs`'s own result.
#[allow(clippy::missing_errors_doc)]
pub trait FileSystem: Send {
    /// The bytes of a file.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// Whether `path` is a symbolic link (not following it).
    fn is_symlink(&self, path: &Path) -> io::Result<bool>;
    /// The folder and its parents.
    fn create_dir_all(&self, path: &Path) -> io::Result<()>;
    /// A new file with these bytes, flushed to disk; fails when the file exists.
    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    /// `to` gets the permissions of `from`.
    fn copy_mode(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// `to` is replaced by `from` in one step.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// The folder's entry is flushed to disk.
    fn sync_dir(&self, dir: &Path) -> io::Result<()>;
    /// The file is gone (a missing file is no error).
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// The real file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealFs;

impl FileSystem for RealFs {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn is_symlink(&self, path: &Path) -> io::Result<bool> {
        Ok(std::fs::symlink_metadata(path)?.file_type().is_symlink())
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir_all(path)
    }

    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn copy_mode(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::set_permissions(to, std::fs::metadata(from)?.permissions())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::File::open(dir)?.sync_all()
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// Why a file could not be read or written; the text is what the panel shows.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// The file could not be read.
    #[error("{0} could not be read: {1}.")]
    Read(String, String),
    /// More than 256 KiB.
    #[error("{0} is larger than {1} KiB.")]
    TooLarge(String, usize),
    /// Not UTF-8 text.
    #[error("{0} is not text.")]
    NotText(String),
    /// The configured path is a symbolic link.
    #[error("{0} is a symbolic link; Curvyo does not replace links. Configure the file itself.")]
    Symlink(String),
    /// The file changed on disk since it was read; nothing was written.
    #[error("{0} changed since it was read.")]
    Changed(String),
    /// A row cannot go into the file (not there, twice, over several lines).
    #[error("{0}")]
    Rows(String),
    /// The backup could not be kept or did not read back the same; nothing was written.
    #[error("No backup, so nothing was written: {0}.")]
    Backup(String),
    /// A Duet's `config.g` was replaced but read back different from what was sent (S10c-C4);
    /// the backup at the path named is the file as it was.
    #[error(
        "{0} was replaced, but it reads back different from what was sent. The original is in the backup {1}"
    )]
    ReadBack(String, String),
    /// The new file could not be put in place; the original is as it was.
    #[error("{0} was not written and is as it was: {1}.")]
    Replace(String, String),
}

/// What a write came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// One result per requested row.
    pub results: Vec<SettingResult>,
    /// The rows taken: key, old text, new text.
    pub taken: Vec<(curvyo_connector_core::SettingKey, SettingText, SettingText)>,
    /// The backup's path, when a file was written.
    pub backup: Option<PathBuf>,
    /// The file after the write (or as it is when nothing was written).
    pub file: SettingsFile,
    /// The file was replaced but did not read back as sent ([`FileError::ReadBack`]).
    pub read_back: Option<FileError>,
}

/// The SHA-256 of `bytes` as a [`FileHash`].
#[must_use]
pub fn hash_of(bytes: &[u8]) -> FileHash {
    let digest = Sha256::digest(bytes);
    // invariant: 32 bytes are 64 lower-case hex digits.
    FileHash::new(&hex_encode(&digest)).unwrap_or_else(|| unreachable!("sha-256 is 64 hex digits"))
}

/// One settings file, its backup folder and the file system behind them.
pub struct IniStore {
    fs: Box<dyn FileSystem>,
    path: PathBuf,
    backups: PathBuf,
    source: SettingsSource,
}

impl IniStore {
    /// The store of the INI file `path`, with backups in `backups`.
    #[must_use]
    pub fn new(fs: Box<dyn FileSystem>, path: PathBuf, backups: PathBuf) -> Self {
        Self::for_source(SettingsSource::LinuxcncIni, fs, path, backups)
    }

    /// The store of the file `path` in the syntax of `source`, with backups in `backups`.
    #[must_use]
    pub fn for_source(
        source: SettingsSource,
        fs: Box<dyn FileSystem>,
        path: PathBuf,
        backups: PathBuf,
    ) -> Self {
        Self {
            fs,
            path,
            backups,
            source,
        }
    }

    /// Which syntax the file is in.
    #[must_use]
    pub fn source(&self) -> SettingsSource {
        self.source
    }

    /// The text of the file `name` beside this one, when it is a plain relative name that stays
    /// in the folder (or below it), is not this file, passes no symbolic link and reads as text;
    /// `None` otherwise. For the files a `config.g` includes (S10c-C2): Curvyo never writes
    /// them.
    ///
    /// **Proposal**: every link is refused, also one that points back into the folder (where it
    /// points is not read); the name is compared with this file's without regard to case, as
    /// the FAT card of a Duet does.
    #[must_use]
    pub fn read_beside(&self, name: &str) -> Option<String> {
        let relative = std::path::Path::new(name);
        let plain = relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !plain || name.is_empty() || name.chars().any(char::is_control) {
            return None;
        }
        if name.eq_ignore_ascii_case(&self.name()) {
            return None;
        }
        let dir = self.path.parent()?;
        let mut path = dir.to_path_buf();
        for part in relative.components() {
            path.push(part);
            if self.fs.is_symlink(&path).unwrap_or(false) {
                return None;
            }
        }
        let bytes = self.fs.read(&path).ok()?;
        (bytes.len() <= MAX_INI_BYTES)
            .then(|| String::from_utf8(bytes).ok())
            .flatten()
    }

    fn name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    fn load(&self) -> Result<(Vec<u8>, String), FileError> {
        let name = self.name();
        let bytes = self
            .fs
            .read(&self.path)
            .map_err(|e| FileError::Read(name.clone(), e.to_string()))?;
        if bytes.len() > MAX_INI_BYTES {
            return Err(FileError::TooLarge(name, MAX_INI_BYTES / 1024));
        }
        let text = String::from_utf8(bytes.clone()).map_err(|_| FileError::NotText(name))?;
        Ok((bytes, text))
    }

    /// The file as it is now.
    ///
    /// # Errors
    /// [`FileError`] when it cannot be read, is too large or is no text.
    pub fn read(&self) -> Result<SettingsFile, FileError> {
        let (bytes, text) = self.load()?;
        Ok(SettingsFile {
            path: self.path.to_string_lossy().into_owned(),
            text,
            hash: hash_of(&bytes),
        })
    }

    /// Writes `rows` into the file; `base` is the hash the sender read, `stamp` names the backup.
    ///
    /// # Errors
    /// [`FileError`]; the original file is untouched by every failure before the rename and
    /// after it (a later failure is not an error), except [`FileError::ReadBack`], after which
    /// the new file stays in place and the backup holds the original.
    pub fn write(
        &self,
        rows: &[SettingWrite],
        base: Option<&FileHash>,
        stamp: &str,
    ) -> Result<Written, FileError> {
        let mut written = self.write_through(rows, base, stamp)?;
        match written.read_back.take() {
            Some(e) => Err(e),
            None => Ok(written),
        }
    }

    /// [`write`](Self::write), but a file that was replaced and then read back different is
    /// still a `Written` (with `read_back` set), so what changed on disk can be logged.
    ///
    /// # Errors
    /// [`FileError`] as [`write`](Self::write), except [`FileError::ReadBack`].
    pub fn write_through(
        &self,
        rows: &[SettingWrite],
        base: Option<&FileHash>,
        stamp: &str,
    ) -> Result<Written, FileError> {
        let name = self.name();
        if self.fs.is_symlink(&self.path).unwrap_or(false) {
            return Err(FileError::Symlink(name));
        }
        let (bytes, text) = self.load()?;
        let hash = hash_of(&bytes);
        if base.is_some_and(|b| *b != hash) {
            return Err(FileError::Changed(name));
        }
        let doc = parse_for(self.source, &text);
        let now = doc.rows();
        let (results, open) = judge(&doc, &now, rows);
        if open.is_empty() {
            let file = SettingsFile {
                path: self.path.to_string_lossy().into_owned(),
                text,
                hash,
            };
            return Ok(Written {
                results,
                taken: Vec::new(),
                backup: None,
                file,
                read_back: None,
            });
        }
        let new_text =
            apply_for(self.source, &text, &open).map_err(|e| FileError::Rows(e.to_string()))?;
        let backup = self.keep_backup(&bytes, stamp)?;
        self.replace(new_text.as_bytes())?;
        // S10c-C4: a Duet's file is read back and compared with what was sent.
        let read_back = (self.source == SettingsSource::DuetConfigG
            && !self
                .fs
                .read(&self.path)
                .is_ok_and(|back| hash_of(&back) == hash_of(new_text.as_bytes())))
        .then(|| FileError::ReadBack(name, backup.to_string_lossy().into_owned()));
        let file = SettingsFile {
            path: self.path.to_string_lossy().into_owned(),
            hash: hash_of(new_text.as_bytes()),
            text: new_text,
        };
        let taken = open
            .iter()
            .map(|row| {
                let old = now
                    .get(&row.key)
                    .cloned()
                    .unwrap_or_else(|| row.value.as_text());
                (row.key.clone(), old, row.value.as_text())
            })
            .collect();
        Ok(Written {
            results,
            taken,
            backup: Some(backup),
            file,
            read_back,
        })
    }

    /// Writes the original's bytes to the backup folder and reads them back (size and hash).
    fn keep_backup(&self, original: &[u8], stamp: &str) -> Result<PathBuf, FileError> {
        keep_backup(
            self.fs.as_ref(),
            &self.backups,
            &self.name(),
            original,
            stamp,
        )
    }

    /// The temporary file beside the original, flushed, then the rename.
    fn replace(&self, bytes: &[u8]) -> Result<(), FileError> {
        let name = self.name();
        let fail = |e: &dyn std::fmt::Display| FileError::Replace(name.clone(), e.to_string());
        let dir = self.path.parent().unwrap_or_else(|| Path::new("."));
        let temp = dir.join(format!("{name}.curvyo-tmp"));
        self.fs.remove(&temp).map_err(|e| fail(&e))?;
        let put = self
            .fs
            .write_new(&temp, bytes)
            .and_then(|()| self.fs.copy_mode(&self.path, &temp))
            .and_then(|()| self.fs.rename(&temp, &self.path));
        if let Err(e) = put {
            let _ = self.fs.remove(&temp);
            return Err(fail(&e));
        }
        // The rename happened: a failed flush of the folder is not a failed write.
        let _ = self.fs.sync_dir(dir);
        Ok(())
    }
}

/// Writes `original` to `<backups>/<name>.<stamp>.bak`, reads it back and compares size and hash
/// (ADR rgmg decision 5, shared by every file source); a failed or unequal backup is removed.
///
/// # Errors
/// [`FileError::Backup`] when it cannot be kept or did not read back the same.
pub fn keep_backup(
    fs: &dyn FileSystem,
    backups: &Path,
    name: &str,
    original: &[u8],
    stamp: &str,
) -> Result<PathBuf, FileError> {
    let fail = |e: &dyn std::fmt::Display| FileError::Backup(e.to_string());
    fs.create_dir_all(backups).map_err(|e| fail(&e))?;
    let mut last = None;
    for n in 0..10 {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!("-{n}")
        };
        let path = backups.join(format!("{name}.{stamp}{suffix}.bak"));
        match fs.write_new(&path, original) {
            Ok(()) => {
                let back = fs.read(&path).inspect_err(|_| {
                    let _ = fs.remove(&path);
                });
                let back = back.map_err(|e| fail(&e))?;
                if back.len() != original.len() || hash_of(&back) != hash_of(original) {
                    let _ = fs.remove(&path);
                    return Err(fail(&"the backup did not read back the same"));
                }
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => {
                // A write that failed halfway leaves a file named like a backup: never keep it.
                let _ = fs.remove(&path);
                return Err(fail(&e));
            }
        }
    }
    Err(fail(&last.map_or_else(
        || "no free backup name".to_owned(),
        |e| e.to_string(),
    )))
}

/// Per row: what the file already holds decides `Unchanged` and `Changed` (the row's `base`);
/// the rest are the rows to splice.
pub(crate) fn judge(
    doc: &IniDoc,
    now: &SettingsTable,
    rows: &[SettingWrite],
) -> (Vec<SettingResult>, Vec<SettingWrite>) {
    let mut results = Vec::new();
    let mut open = Vec::new();
    for row in rows {
        let current = now.get(&row.key);
        let outcome = match (fate(doc, row), current, &row.base) {
            (RowFate::Refused(text), _, _) => WriteOutcome::Refused { text },
            (_, Some(c), Some(b)) if !same(c, b) => WriteOutcome::Changed,
            (RowFate::Unchanged, _, _) => WriteOutcome::Unchanged,
            _ => {
                open.push(row.clone());
                WriteOutcome::Written
            }
        };
        results.push(SettingResult {
            key: row.key.clone(),
            outcome,
        });
    }
    (results, open)
}
