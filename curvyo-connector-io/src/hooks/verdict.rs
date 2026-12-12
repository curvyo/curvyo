//! The ownership rule of a hook and the folders on its path, as a pure function (ADR gy9m R2;
//! criterion 46): `sshd`'s `StrictModes` for executables.

/// What a file system entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
    /// Anything else (a device, a socket, a pipe).
    Other,
}

/// The facts of one entry (a symlink's target, never the link).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFacts {
    /// The owner.
    pub uid: u32,
    /// The permission bits.
    pub mode: u32,
    /// The kind.
    pub kind: FileKind,
}

/// Why a configured add-on cannot run: its cause as `Addons` carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unusable {
    /// No hook of that name in the folders.
    Missing,
    /// The hook or a folder on its path belongs to someone else.
    NotRootOwned,
    /// The hook or a folder on its path is group- or world-writable.
    Writable,
    /// The hook is no regular file with its owner's execute bit.
    NotExecutable,
}

impl Unusable {
    /// The cause word (`missing`, `not-root-owned`, `writable`, `not-executable`).
    #[must_use]
    pub const fn cause(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::NotRootOwned => "not-root-owned",
            Self::Writable => "writable",
            Self::NotExecutable => "not-executable",
        }
    }
}

/// Whether an entry of `facts` may stand on a hook's path, owned by one of `owners`; `hook` asks
/// for a regular file with its owner's execute bit, else a directory.
///
/// # Errors
/// The first rule it breaks: owner, then write bits, then kind.
pub fn verdict(facts: FileFacts, owners: &[u32], hook: bool) -> Result<(), Unusable> {
    if !owners.contains(&facts.uid) {
        return Err(Unusable::NotRootOwned);
    }
    if facts.mode & 0o022 != 0 {
        return Err(Unusable::Writable);
    }
    let kind_ok = if hook {
        facts.kind == FileKind::File && facts.mode & 0o100 != 0
    } else {
        facts.kind == FileKind::Dir
    };
    if kind_ok {
        Ok(())
    } else {
        Err(Unusable::NotExecutable)
    }
}
