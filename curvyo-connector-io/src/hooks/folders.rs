//! Where hooks are read from (ADR gy9m R2; criterion 46): `/etc/curvyo-connector/hooks/` first,
//! then `/usr/lib/curvyo-connector/hooks/`, or only `--hooks-dir`, never inside the state
//! directory; each hook and the folders on its path pass [`verdict`](super::verdict).

use std::path::{Path, PathBuf};

use super::verdict::{FileFacts, Unusable};

/// The default folders, in lookup order: the maker's own hooks override shipped ones.
pub const DEFAULT_FOLDERS: [&str; 2] = [
    "/etc/curvyo-connector/hooks",
    "/usr/lib/curvyo-connector/hooks",
];

/// Why `--hooks-dir` was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HooksDirError {
    /// The folder does not exist or cannot be resolved.
    #[error("the hooks folder {0} does not exist")]
    Missing(String),
    /// The folder is the state directory or lies inside it.
    #[error("the hooks folder {0} lies in the state directory")]
    InStateDir(String),
}

/// The folders hooks are read from and the owners they may have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookFolders {
    dirs: Vec<PathBuf>,
    /// The owners allowed besides root: the state directory's owner under `--hooks-dir`.
    own: Option<u32>,
}

impl HookFolders {
    /// The two default folders; only root may own hooks there.
    #[must_use]
    pub fn system() -> Self {
        Self {
            dirs: DEFAULT_FOLDERS.iter().map(PathBuf::from).collect(),
            own: None,
        }
    }

    /// Only `dir` (`--hooks-dir`): root or the owner of `state_dir` (the connector's own user)
    /// may own hooks there.
    ///
    /// # Errors
    /// `dir` is missing, or is `state_dir` or inside it.
    pub fn only(dir: &Path, state_dir: &Path) -> Result<Self, HooksDirError> {
        let shown = dir.display().to_string();
        let canonical = dir
            .canonicalize()
            .map_err(|_| HooksDirError::Missing(shown.clone()))?;
        if let Ok(state) = state_dir.canonicalize()
            && canonical.starts_with(&state)
        {
            return Err(HooksDirError::InStateDir(shown));
        }
        Ok(Self {
            dirs: vec![canonical],
            own: owner_of(state_dir),
        })
    }

    /// The owners a hook may have here.
    fn owners(&self) -> Vec<u32> {
        let mut owners = vec![0];
        owners.extend(self.own);
        owners
    }

    /// The canonical path of the hook `name`, checked.
    ///
    /// # Errors
    /// Why it cannot run.
    pub fn resolve(&self, name: &str) -> Result<PathBuf, Unusable> {
        // Defence in depth (R1): a name that is a path never leaves the hook folders, even if a
        // caller skipped the configuration check.
        if !curvyo_connector_core::addon::is_hook_name(name) {
            return Err(Unusable::Missing);
        }
        let found = self
            .dirs
            .iter()
            .map(|dir| (dir, dir.join(name)))
            .find(|(_, path)| path.symlink_metadata().is_ok());
        let Some((dir, path)) = found else {
            return Err(Unusable::Missing);
        };
        let target = path.canonicalize().map_err(|_| Unusable::Missing)?;
        let owners = self.owners();
        check(dir, &owners, false)?;
        match target.parent() {
            // A link into a subfolder: every folder between the target and the hook folder.
            Some(parent) if parent.starts_with(dir) => {
                for folder in parent.ancestors().take_while(|p| *p != dir.as_path()) {
                    check(folder, &owners, false)?;
                }
            }
            Some(parent) => check(parent, &owners, false)?,
            None => {}
        }
        check(&target, &owners, true)?;
        Ok(target)
    }
}

/// The verdict of the entry at `path`.
fn check(path: &Path, owners: &[u32], hook: bool) -> Result<(), Unusable> {
    let facts = facts_of(path).ok_or(Unusable::Missing)?;
    super::verdict::verdict(facts, owners, hook)
}

#[cfg(unix)]
fn facts_of(path: &Path) -> Option<FileFacts> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    let kind = if meta.is_file() {
        super::verdict::FileKind::File
    } else if meta.is_dir() {
        super::verdict::FileKind::Dir
    } else {
        super::verdict::FileKind::Other
    };
    Some(FileFacts {
        uid: meta.uid(),
        mode: meta.mode() & 0o7777,
        kind,
    })
}

/// Elsewhere no hook runs: every hook reads as missing.
#[cfg(not(unix))]
fn facts_of(_: &Path) -> Option<FileFacts> {
    None
}

#[cfg(unix)]
fn owner_of(path: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).ok().map(|m| m.uid())
}

#[cfg(not(unix))]
fn owner_of(_: &Path) -> Option<u32> {
    None
}
