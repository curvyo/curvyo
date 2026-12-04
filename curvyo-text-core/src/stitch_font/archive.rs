//! The zip of an Ink/Stitch font folder, read from (`font.json`, the left-to-right glyph SVG, a
//! licence file's text; the folder at the top or one level down) or written for a dropped one.

use std::io::{Cursor, Read, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use super::StitchFontError;
use crate::limits::{MAX_ARCHIVE_ENTRIES, MAX_FACE_BYTES};

/// The largest `font.json` read.
const MAX_META_BYTES: u64 = 4 * 1024 * 1024;
/// The largest licence file read; a longer one counts as present without its text.
const MAX_LICENCE_BYTES: u64 = 256 * 1024;

/// The left-to-right variant's file names: upstream's current and its legacy arrow name.
const LTR_NAMES: [&str; 2] = ["ltr.svg", "\u{2192}.svg"];

/// The read files of the folder.
pub(super) struct Folder {
    pub font_json: Vec<u8>,
    pub svg: String,
    /// The licence file's presence and its text (lossy UTF-8, without a byte order mark;
    /// empty when it is longer than [`MAX_LICENCE_BYTES`]).
    pub licence_file: Option<String>,
}

/// The folder (`""` or `"<name>/"`) holding the shallowest `font.json`, and its entry index.
fn font_json_entry(names: &[String]) -> Option<(String, usize)> {
    names
        .iter()
        .enumerate()
        .filter_map(|(at, name)| {
            let folder = name.strip_suffix("font.json")?;
            let depth = folder.matches('/').count();
            let plain = folder.is_empty() || (folder.ends_with('/') && depth == 1);
            (plain && !folder.starts_with('/')).then(|| (folder.to_owned(), at))
        })
        .min_by_key(|(folder, _)| folder.len())
}

/// Whether `base` names a licence file: `LICENSE`, `LICENCE` or `COPYING`, any case, with or
/// without an extension.
fn is_licence_name(base: &str) -> bool {
    let upper = base.to_ascii_uppercase();
    ["LICENSE", "LICENCE", "COPYING"]
        .iter()
        .any(|stem| upper == *stem || upper.starts_with(&format!("{stem}.")))
}

fn read_entry(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    at: usize,
    limit: u64,
) -> Result<Vec<u8>, StitchFontError> {
    let file = zip.by_index(at).map_err(|_| StitchFontError::Damaged)?;
    if file.size() > limit {
        return Err(StitchFontError::Damaged);
    }
    let mut out = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut out)
        .map_err(|_| StitchFontError::Damaged)?;
    if out.len() as u64 > limit {
        return Err(StitchFontError::Damaged);
    }
    Ok(out)
}

/// Reads the font folder zipped in `bytes`.
pub(super) fn read_folder(bytes: &[u8]) -> Result<Folder, StitchFontError> {
    if !super::looks_like_zip(bytes) || bytes.len() > MAX_FACE_BYTES {
        return Err(StitchFontError::NotStitchFont);
    }
    let mut zip =
        ZipArchive::new(Cursor::new(bytes)).map_err(|_| StitchFontError::NotStitchFont)?;
    if zip.len() > MAX_ARCHIVE_ENTRIES {
        return Err(StitchFontError::NotStitchFont);
    }
    let names: Vec<String> = (0..zip.len())
        .map(|at| {
            zip.by_index_raw(at)
                .ok()
                .and_then(|f| f.name().ok().map(std::borrow::Cow::into_owned))
                .unwrap_or_default()
        })
        .collect();
    let (folder, json_at) = font_json_entry(&names).ok_or(StitchFontError::NotStitchFont)?;
    let prefix = folder.as_str();
    let in_folder = |name: &'_ String| -> Option<String> {
        name.strip_prefix(prefix)
            .filter(|rest| !rest.contains('/'))
            .map(str::to_owned)
    };
    // The first licence file by name, when the folder has several.
    let licence_at = names
        .iter()
        .enumerate()
        .filter(|(_, name)| in_folder(name).is_some_and(|base| is_licence_name(&base)))
        .min_by(|a, b| a.1.cmp(b.1))
        .map(|(at, _)| at);
    let svg_at = LTR_NAMES
        .iter()
        .find_map(|wanted| {
            names
                .iter()
                .position(|n| in_folder(n).as_deref() == Some(*wanted))
        })
        .ok_or(StitchFontError::Damaged)?;
    let font_json = read_entry(&mut zip, json_at, MAX_META_BYTES)?;
    let svg = read_entry(&mut zip, svg_at, MAX_FACE_BYTES as u64)?;
    let svg = String::from_utf8(svg).map_err(|_| StitchFontError::Damaged)?;
    let licence_file = licence_at.map(|at| {
        let text = read_entry(&mut zip, at, MAX_LICENCE_BYTES).unwrap_or_default();
        let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
        String::from_utf8_lossy(text).into_owned()
    });
    Ok(Folder {
        font_json,
        svg,
        licence_file,
    })
}

/// The zip of a dropped folder `folder` holding `files` (`(name, bytes)`, names relative to the
/// folder): the entries sorted by name under `<folder>/`, deflated, with a fixed timestamp, so
/// the same folder gives the same bytes and hash on every device. `None` for a name that is not
/// a plain relative path.
#[must_use]
pub fn stitch_folder_zip(folder: &str, files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let plain = |name: &str| {
        !name.is_empty()
            && !name.starts_with('/')
            && !name.contains('\\')
            && name
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..")
    };
    if !plain(folder) || folder.contains('/') || files.iter().any(|(name, _)| !plain(name)) {
        return None;
    }
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in sorted {
        writer
            .start_file(format!("{folder}/{name}"), options)
            .ok()?;
        writer.write_all(bytes).ok()?;
    }
    writer.finish().ok().map(std::io::Cursor::into_inner)
}
