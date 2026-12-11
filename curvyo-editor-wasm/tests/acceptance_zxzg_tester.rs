//! `specs/zxzg-machine-maintenance` criterion 14 and `specs/bjx3-safety-notices` criterion 8:
//! the project file carries neither maintenance tasks, counters and the last-seen state nor the
//! safety tick or any safety text. Both live on the device (the connector's state directory, the
//! webview's local storage), never in a `.curvyo` file. Read by unpacking every entry of a saved
//! laser, CNC and embroidery project and searching it for the names of those records.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::io::Read;

use curvyo_editor_wasm::Session;

const NEVER: &[&str] = &[
    "service_task",
    "service-task",
    "maintenance",
    "interval_tenths",
    "counted_s",
    "last_seen",
    "last seen",
    "safety",
    "curvyo.safety-notices",
    "Show before starting",
    "Don't show this again",
];

fn entries(bytes: &[u8]) -> Vec<(String, String)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut raw = Vec::new();
            f.read_to_end(&mut raw).unwrap();
            (
                f.name().unwrap().to_string(),
                String::from_utf8_lossy(&raw).to_lowercase(),
            )
        })
        .collect()
}

#[test]
fn zxzg_14_bjx3_8_a_saved_project_holds_no_maintenance_or_safety_state() {
    let mut s = Session::new(1_700_001);
    for kind in [
        "curvyo.laser",
        "curvyo.cnc",
        "curvyo.embroidery",
        "curvyo.cutter",
    ] {
        s.add_page_of_kind(kind, None).unwrap();
    }
    let bytes = s.pack("0.1.0").unwrap();
    let files = entries(&bytes);
    assert_ne!(files.len(), 0);
    for (name, text) in &files {
        for word in NEVER {
            assert!(
                !text.contains(&word.to_lowercase()),
                "{name} names {word:?}"
            );
        }
    }
}
