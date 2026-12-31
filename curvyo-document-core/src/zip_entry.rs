//! The entry options every archive Curvyo writes uses, so that an entry is the same bytes on every system.

use std::io::{Cursor, Seek, Write};

use zip::result::ZipResult;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipWriter};

/// The zip level of a Deflated entry: the one `zip` picks without a level, named so a bump that changes
/// its default cannot change a saved file (ADR vtqk decision 15 (b)).
const DEFLATE_LEVEL: i64 = 6;

/// The options of one entry: fixed host (`Unix`, `zip` writes `Dos` on Windows), mode `rw-r--r--`, the
/// earliest time `zip` knows (1980-01-01, no clock) and, for Deflated, the level.
fn options(method: CompressionMethod) -> SimpleFileOptions {
    let options = SimpleFileOptions::default()
        .compression_method(method)
        .system(System::Unix)
        .last_modified_time(DateTime::DEFAULT)
        .unix_permissions(0o644);
    if method == CompressionMethod::Deflated {
        options.compression_level(Some(DEFLATE_LEVEL))
    } else {
        options
    }
}

/// Starts the entry `name` of an archive Curvyo writes (a project container, a library member, a recovery
/// copy, a font folder).
///
/// # Errors
/// The `zip` error when the entry cannot be started.
pub fn start_entry<W: Write + Seek>(
    writer: &mut ZipWriter<W>,
    name: impl ToString,
    method: CompressionMethod,
) -> ZipResult<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "vtqk: the one place an entry is started, with fixed options"
    )]
    writer.start_file(name, options(method))
}

/// The zip of a dropped folder `folder` holding `files` (`(name, bytes)`, names relative to the
/// folder): the entries sorted by name under `<folder>/`, deflated through [`start_entry`], with a fixed timestamp, so
/// the same folder gives the same bytes and hash on every device. `None` for a name that is not
/// a plain relative path.
#[must_use]
pub fn folder_zip(folder: &str, files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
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
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in sorted {
        start_entry(
            &mut writer,
            format!("{folder}/{name}"),
            CompressionMethod::Deflated,
        )
        .ok()?;
        writer.write_all(bytes).ok()?;
    }
    writer.finish().ok().map(Cursor::into_inner)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test asserts by panicking")]

    use super::*;

    fn written(start: impl Fn(&mut ZipWriter<Cursor<Vec<u8>>>, &str)) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in [("a.json", &b"{\"a\":1}"[..]), ("b/c.txt", &[7u8; 900][..])] {
            start(&mut writer, name);
            writer.write_all(body).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    #[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
    fn a_container_entry_is_the_bytes_the_default_options_gave_before_the_helper() {
        for method in [CompressionMethod::Deflated, CompressionMethod::Stored] {
            let old = written(|writer, name| {
                let old = SimpleFileOptions::default()
                    .compression_method(method)
                    .system(System::Unix);
                writer.start_file(name, old).unwrap();
            });
            let new = written(|writer, name| start_entry(writer, name, method).unwrap());
            assert_eq!(old, new, "{method:?}");
        }
    }

    #[test]
    #[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
    fn a_font_folder_entry_is_the_bytes_the_stitch_archive_had_before_the_helper() {
        let old = written(|writer, name| {
            let old = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .last_modified_time(DateTime::default())
                .unix_permissions(0o644)
                .system(System::Unix);
            writer.start_file(name, old).unwrap();
        });
        let new = written(|writer, name| {
            start_entry(writer, name, CompressionMethod::Deflated).unwrap();
        });
        assert_eq!(old, new);
    }

    #[test]
    fn a_folder_zip_sorts_its_entries_names_unix_and_refuses_a_path_that_leaves_the_folder() {
        let files = vec![
            ("b.svg".to_owned(), b"<svg/>".to_vec()),
            ("a.json".to_owned(), b"{}".to_vec()),
        ];
        let bytes = folder_zip("demo", &files).unwrap();
        let hosts: Vec<u8> = bytes
            .windows(4)
            .enumerate()
            .filter(|(_, w)| *w == b"PK\x01\x02")
            .map(|(at, _)| bytes[at + 5])
            .collect();
        assert_eq!(hosts, vec![3, 3]);
        let archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let names: Vec<String> = archive
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        assert_eq!(names, vec!["demo/a.json", "demo/b.svg"]);
        let reversed: Vec<_> = files.iter().rev().cloned().collect();
        assert_eq!(folder_zip("demo", &reversed), folder_zip("demo", &files));
        assert_eq!(folder_zip("../x", &files), None);
        assert_eq!(folder_zip("a/b", &files), None);
        assert_eq!(folder_zip("x", &[("../a".to_owned(), Vec::new())]), None);
    }

    #[test]
    fn every_entry_names_unix_the_earliest_time_and_a_plain_mode() {
        let bytes = written(|writer, name| {
            start_entry(writer, name, CompressionMethod::Deflated).unwrap();
        });
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        for at in 0..archive.len() {
            let file = archive.by_index(at).unwrap();
            assert_eq!(file.last_modified(), Some(DateTime::DEFAULT));
            assert_eq!(file.unix_mode(), Some(0o100_644));
        }
    }
}
