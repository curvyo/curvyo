//! Appending hash-chained lines to the connector's logs on disk (`specs/yccg-cloud` criterion
//! 81, ADR m3wr decision 6); the line format and its check are `curvyo_connector_core::log_chain`.
//!
//! The head of each file is kept in one process-wide table with the file length it belongs to, so
//! every writer of a file in this process (the hub, the announcer) continues one chain; a file that
//! changed length behind the table's back (another process, a reset) is read again. The head moves
//! only after a successful write (J11).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use curvyo_connector_core::log_chain::{CHAIN_ID_BYTES, LogHead, head_of, header};
use ring::rand::{SecureRandom as _, SystemRandom};

use crate::job_log::append_private;

struct Known {
    head: LogHead,
    len: u64,
}

static HEADS: Mutex<BTreeMap<PathBuf, Known>> = Mutex::new(BTreeMap::new());

fn file_len(path: &Path) -> std::io::Result<u64> {
    match std::fs::metadata(path) {
        Ok(meta) => Ok(meta.len()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e),
    }
}

fn read_head(path: &Path) -> std::io::Result<Option<LogHead>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(head_of(&String::from_utf8_lossy(&bytes))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// The head of the log at `path` as the table or the file says; `None` before its first chained
/// line.
///
/// # Errors
/// The I/O error of reading the file.
pub fn head(path: &Path) -> std::io::Result<Option<LogHead>> {
    let heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    let len = file_len(path)?;
    if let Some(known) = heads.get(path).filter(|k| k.len == len) {
        return Ok(Some(known.head.clone()));
    }
    read_head(path)
}

/// Appends `entry` as the next chained line of the log at `path` (`0600` at creation); the first
/// line of a log without a header is preceded by one with 16 fresh random bytes.
///
/// # Errors
/// The I/O error, or no random bytes for the header; the head stays where it was.
pub fn append(path: &Path, entry: &str) -> std::io::Result<()> {
    let mut heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    let len = file_len(path)?;
    let known = heads
        .get(path)
        .filter(|k| k.len == len)
        .map(|k| k.head.clone());
    let current = match known {
        Some(head) => head,
        None => {
            if let Some(head) = read_head(path)? {
                head
            } else {
                let mut id = [0u8; CHAIN_ID_BYTES];
                SystemRandom::new()
                    .fill(&mut id)
                    .map_err(|_| std::io::Error::other("no random bytes for the log header"))?;
                let line = header(id);
                append_private(path, &line)?;
                LogHead::of_header(&line)
            }
        }
    };
    let (line, next) = current.next(entry);
    append_private(path, &line)?;
    let len = file_len(path)?;
    heads.insert(path.to_owned(), Known { head: next, len });
    Ok(())
}

/// The raw lines of a chained log for `GetLogSince { n }`: with `n = 0` the header and the lines
/// after it, else line `n` and those after it; at most `max` lines. None before chaining.
///
/// # Errors
/// The I/O error of reading the file.
pub fn since(path: &Path, n: u64, max: usize) -> std::io::Result<Vec<String>> {
    let text = match std::fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut lines = text.lines();
    if !lines.any(curvyo_connector_core::log_chain::is_header) {
        return Ok(Vec::new());
    }
    let header = text
        .lines()
        .find(|l| curvyo_connector_core::log_chain::is_header(l))
        .map(str::to_owned);
    let mut out: Vec<String> = Vec::new();
    if n == 0 {
        out.extend(header);
    }
    for line in lines {
        let number = curvyo_connector_core::log_chain::split(line).map(|(_, k, _)| k);
        if out.len() >= max {
            break;
        }
        if n == 0 || number.is_some_and(|k| k >= n) || !out.is_empty() {
            out.push(line.to_owned());
        }
    }
    out.truncate(max);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_core::log_chain::{entries, verify};

    #[test]
    fn two_writers_continue_one_chain_and_an_outside_change_is_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("admin.log");
        std::fs::write(&path, "old line\n").unwrap();
        assert_eq!(head(&path).unwrap(), None);
        append(&path, "one").unwrap();
        append(&path, "two").unwrap();
        // Another process appends one line behind the table's back.
        let text = std::fs::read_to_string(&path).unwrap();
        let theirs = head_of(&text).unwrap().next("three").0;
        std::fs::write(&path, format!("{text}{theirs}\n")).unwrap();
        append(&path, "four").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let report = verify(&text);
        assert!(report.intact(), "{text}");
        assert_eq!((report.lines, report.before_chaining), (6, 1));
        assert_eq!(entries(&text), "old line\none\ntwo\nthree\nfour\n");
        assert_eq!(head(&path).unwrap().unwrap().n, 4);
        let page = since(&path, 2, 2).unwrap();
        assert_eq!(page.len(), 2);
        assert!(page[0].starts_with("two n=2 "), "{page:?}");
        let first = since(&path, 0, 1000).unwrap();
        assert_eq!(first.len(), 5);
        assert!(curvyo_connector_core::log_chain::is_header(&first[0]));
    }

    #[test]
    fn a_failed_write_leaves_the_head_where_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jobs.log");
        append(&path, "one").unwrap();
        let before = head(&path).unwrap();
        // A directory in the file's place: the write fails.
        let blocked = dir.path().join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        assert!(append(&blocked, "x").is_err());
        assert_eq!(head(&path).unwrap(), before);
        append(&path, "two").unwrap();
        assert!(verify(&std::fs::read_to_string(&path).unwrap()).intact());
    }
}
