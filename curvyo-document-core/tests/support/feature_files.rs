//! A feature golden as a build that does not know the feature reads it (ADR dqvc): the manifest's
//! entry raised to a version this build does not know, so the open applies the entry's level.

use std::io::{Cursor, Read, Write};

use serde_json::Value;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// The manifest's `features` map of the file `bytes` (`null` when it lists none).
pub fn features_of(bytes: &[u8]) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["features"].clone()
}

/// `bytes` with the entry of `feature` one version above the one this build writes.
#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
pub fn as_older_build_sees_it(bytes: &[u8], feature: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        if name == "manifest.json" {
            let mut manifest: Value = serde_json::from_slice(&content).unwrap();
            let entry = &mut manifest["features"][feature];
            entry["v"] = Value::from(entry["v"].as_u64().unwrap() + 1);
            content = serde_json::to_vec(&manifest).unwrap();
        }
        out.start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        out.write_all(&content).unwrap();
    }
    out.finish().unwrap().into_inner()
}
