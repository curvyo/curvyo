//! `specs/0177` criterion 4: core's codec is the only place that reads a `Message` from wire text,
//! so no caller can drop the machine a frame names.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_other_crate_deserializes_a_message() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("curvyo-")
            && name != "curvyo-connector-core"
            && path.join("src").is_dir()
        {
            sources(&path.join("src"), &mut files);
        }
    }
    assert!(files.len() > 100, "the sources were not found");
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        for call in [
            "from_str::<Message>",
            "from_slice::<Message>",
            "from_value::<Message>",
            ": Message = serde_json::",
        ] {
            assert!(!text.contains(call), "{}: {call}", path.display());
        }
    }
}
