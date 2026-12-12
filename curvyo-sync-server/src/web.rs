//! Which file of the web app directory a request path names (ADR 1zr0 decision 3): the path
//! decoded and kept inside the directory, symbolic links included, with its content type and
//! cache rule.

use std::io;
use std::path::{Path, PathBuf};

/// The file the frontend build writes with the version it belongs to.
pub(crate) const VERSION_FILE: &str = "version.txt";
/// The page a bare `/` without a WebSocket upgrade serves.
pub(crate) const INDEX: &str = "index.html";
/// The cache rule of a file whose name carries the build's content hash (`assets/`).
pub(crate) const CACHE_HASHED: &str = "public, max-age=31536000, immutable";
/// The cache rule of every other file: asked again on each load.
pub(crate) const CACHE_OTHER: &str = "no-cache";
/// The directory the frontend build puts its hashed files into.
const HASHED_DIRECTORY: &str = "assets";
/// The fewest characters of a build hash in a file name (`index-BVbJ_G1j.js`).
const HASH_CHARS_MIN: usize = 8;

/// The served file types (ADR 1zr0 decision 3, and the fonts, word lists and models the editor
/// loads); any other extension is not served.
const CONTENT_TYPES: &[(&str, &str)] = &[
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("wasm", "application/wasm"),
    ("css", "text/css; charset=utf-8"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("woff2", "font/woff2"),
    ("json", "application/json"),
    ("ico", "image/x-icon"),
    ("webmanifest", "application/manifest+json"),
    ("otf", "font/otf"),
    ("ttf", "font/ttf"),
    ("txt", "text/plain; charset=utf-8"),
    ("bin", "application/octet-stream"),
    ("gz", "application/gzip"),
    ("onnx", "application/octet-stream"),
];

/// What the server found in its web directory at start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// The web app of the server's own version.
    Ready,
    /// No directory, or no readable `version.txt` in it.
    Missing,
    /// A `version.txt` naming another version.
    OtherVersion,
}

/// The web app directory as the server serves it.
#[derive(Debug, Clone)]
pub(crate) struct WebApp {
    /// The directory with every link resolved; `None` when nothing is served.
    root: Option<PathBuf>,
}

/// A file to serve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WebFile {
    /// Its path with every link resolved, inside the web directory.
    pub path: PathBuf,
    pub content_type: &'static str,
    pub cache_control: &'static str,
}

/// What a request path is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Resolved {
    File(WebFile),
    /// The web app is missing or of another version: the one static notice.
    Notice,
    NotFound,
}

impl WebApp {
    /// Reads `dir/version.txt` once and serves `dir` when it names `version`.
    pub(crate) fn open(dir: &Path, version: &str) -> (Self, Found) {
        let none = |found| (Self { root: None }, found);
        let Ok(text) = std::fs::read_to_string(dir.join(VERSION_FILE)) else {
            return none(Found::Missing);
        };
        if text.trim() != version {
            return none(Found::OtherVersion);
        }
        match dir.canonicalize() {
            Ok(root) => (Self { root: Some(root) }, Found::Ready),
            Err(_) => none(Found::Missing),
        }
    }

    /// The file `request_path` (the URL path, still percent-encoded) names. Reads the file
    /// system (links are resolved), so callers run it off the async threads.
    pub(crate) fn resolve(&self, request_path: &str) -> Resolved {
        let Some(root) = &self.root else {
            return Resolved::Notice;
        };
        let Some(segments) = segments(request_path) else {
            return Resolved::NotFound;
        };
        let relative: PathBuf = if segments.is_empty() {
            PathBuf::from(INDEX)
        } else {
            segments.iter().collect()
        };
        let Some(content_type) = content_type(&relative) else {
            return Resolved::NotFound;
        };
        match inside(root, &relative) {
            Ok(Some(path)) => Resolved::File(WebFile {
                path,
                content_type,
                cache_control: cache_control(&relative),
            }),
            Ok(None) | Err(_) => Resolved::NotFound,
        }
    }
}

/// The decoded segments of a URL path; `None` for anything that could leave the directory or
/// name a hidden file: `..`, `.`, an empty segment, an encoded `/` or `\`, a NUL, a segment
/// starting with `.`, or bytes that are not UTF-8.
fn segments(request_path: &str) -> Option<Vec<String>> {
    let path = request_path.strip_prefix('/')?;
    if path.is_empty() {
        return Some(Vec::new());
    }
    path.split('/')
        .map(|raw| {
            let segment = percent_decode(raw)?;
            let bad = segment.is_empty()
                || segment.starts_with('.')
                || segment.contains(['/', '\\', '\0', ':']);
            (!bad).then_some(segment)
        })
        .collect()
}

/// `%XX` decoded; `None` for a broken escape or bytes that are not UTF-8.
fn percent_decode(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            // Exactly two hex digits: `from_str_radix` alone would take a sign (`%+1`).
            let hex = raw.get(i + 1..i + 3)?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `root/relative` with its links resolved when it is a regular file that stays inside `root`;
/// `None` for a directory (there is no listing) or a link that leads out.
fn inside(root: &Path, relative: &Path) -> io::Result<Option<PathBuf>> {
    let path = root.join(relative).canonicalize()?;
    if !path.starts_with(root) {
        return Ok(None);
    }
    Ok(path.metadata()?.is_file().then_some(path))
}

fn content_type(relative: &Path) -> Option<&'static str> {
    let extension = relative.extension()?.to_str()?.to_ascii_lowercase();
    CONTENT_TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, content_type)| *content_type)
}

/// `immutable` for a file in `assets/` whose name ends in `-<hash>`, `no-cache` otherwise.
fn cache_control(relative: &Path) -> &'static str {
    let mut parts = relative.components();
    let in_assets = parts
        .next()
        .is_some_and(|first| first.as_os_str() == HASHED_DIRECTORY);
    let hashed = relative
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.rsplit_once('-'))
        .is_some_and(|(_, hash)| {
            hash.len() >= HASH_CHARS_MIN
                && hash.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        });
    if in_assets && hashed {
        CACHE_HASHED
    } else {
        CACHE_OTHER
    }
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
