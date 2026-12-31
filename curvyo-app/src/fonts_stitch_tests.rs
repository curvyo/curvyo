//! The desktop's Ink/Stitch font store at the host seam (`specs/0160-embroidery` criterion 161,
//! EM59): Add font, the listing, the bytes behind an id after a restart, Remove.

use super::*;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../curvyo-text-core/tests/fixtures/stitch_font")
}

fn fixture() -> Vec<u8> {
    std::fs::read(fixture_dir().join("curvyo_stitch_test.zip")).unwrap()
}

/// The fixture's folder zipped with a non-commercial licence in its `font.json` and no licence
/// file.
fn non_commercial() -> Vec<u8> {
    let dir = fixture_dir().join("curvyo_stitch_test");
    let files: Vec<(String, Vec<u8>)> = ["font.json", "ltr.svg"]
        .iter()
        .map(|name| {
            let bytes = std::fs::read(dir.join(name)).unwrap();
            let bytes = if *name == "font.json" {
                String::from_utf8(bytes)
                    .unwrap()
                    .replace("\"Public Domain\"", "\"CC BY-NC 4.0\"")
                    .into_bytes()
            } else {
                bytes
            };
            ((*name).to_owned(), bytes)
        })
        .collect();
    curvyo_document_core::zip_entry::folder_zip("Abril", &files).unwrap()
}

/// Criterion 161: a picked zip is read and kept whole, listed as one stitch face whose bytes
/// are the zip's (the hash the sync reports), listed again after a restart, and removed; a
/// non-commercial font without a licence file is kept too (Frage 512 B).
#[test]
fn c161_a_picked_inkstitch_zip_is_kept_listed_and_removed() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("fonts");
    let stitch_dir = data.path().join(curvyo_storage_io::STITCH_FONTS_FOLDER);
    let chosen = data.path().join("picked");
    std::fs::create_dir_all(&chosen).unwrap();
    let zip = chosen.join("curvyo_stitch_test.zip");
    std::fs::write(&zip, fixture()).unwrap();
    let other = chosen.join("Abril.zip");
    std::fs::write(&other, non_commercial()).unwrap();

    let report = serde_json::to_value(add_paths(&dir, &stitch_dir, vec![zip, other])).unwrap();
    assert_eq!(report["archives"], serde_json::json!([]));
    assert_eq!(
        report["stitch"],
        serde_json::json!([
            {"name": "curvyo_stitch_test.zip", "outcome": "added"},
            {"name": "Abril.zip", "outcome": "added"},
        ])
    );

    // A restart: a fresh id table lists the kept zip again and hands its bytes.
    let files = FontFiles::default();
    let list = serde_json::to_value(folder_list(&files, &dir, &stitch_dir)).unwrap();
    let mut faces = list["faces"].as_array().unwrap().clone();
    assert_eq!(faces.len(), 2);
    faces.retain(|face| face["file"] == "curvyo_stitch_test.zip");
    assert_eq!(faces[0]["family"], "Curvyo Stitch Test");
    assert_eq!(faces[0]["kind"], "stitch");
    assert_eq!(faces[0]["file"], "curvyo_stitch_test.zip");
    let id = faces[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        std::fs::read(files.path_of(&id).unwrap()).unwrap(),
        fixture()
    );

    let removed = remove_listed(
        &files,
        &dir,
        &stitch_dir,
        vec![FaceToRemove { id, index: 0 }],
        false,
    );
    assert_eq!(removed.removed, ["curvyo_stitch_test.zip"]);
    assert_eq!(removed.kept, Vec::<String>::new());
    let list = serde_json::to_value(folder_list(&files, &dir, &stitch_dir)).unwrap();
    let left: Vec<&serde_json::Value> = list["faces"].as_array().unwrap().iter().collect();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["file"], "Abril.zip");
}
