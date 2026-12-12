//! Install, a hash mismatch, Update, "No longer in the catalogue" and Offline against the fixture
//! catalogue of the converter, served by a fake transport (`specs/0160-embroidery` criteria 176,
//! 179, 180; EM70). No network.

#![allow(clippy::unwrap_used)]

use std::sync::Mutex;

use curvyo_library_core::{Millis, Request, SourceKind, Sources, sha256_hex};
use curvyo_storage_io::HttpError;
use curvyo_ui_core::library_online::FontInstall;

use super::*;
use curvyo_storage_io::{FontFile, fetch_font_file};

const BASE: &str = "https://example.org/fonts/";
const PATH: &str = "fonts/curvyo_stitch_test";

fn expected(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../curvyo-stitchfonts-ctl/tests/fixtures/catalogue/expected/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

/// The fixture catalogue served by URL; a file can be replaced to model a changed upstream.
struct Served {
    files: Mutex<HashMap<String, Vec<u8>>>,
    asked: Mutex<Vec<String>>,
}

impl Served {
    fn fixture() -> Self {
        let id = "curvyo_stitch_test";
        let mut files = HashMap::new();
        files.insert(
            format!("{BASE}curvyo-catalogue.json"),
            expected("curvyo-catalogue.json"),
        );
        for name in [format!("{id}.ttf"), format!("{id}.stitch.zip")] {
            files.insert(
                format!("{BASE}{PATH}/{name}"),
                expected(&format!("{PATH}/{name}")),
            );
        }
        Self {
            files: Mutex::new(files),
            asked: Mutex::default(),
        }
    }

    fn put(&self, url: &str, bytes: Vec<u8>) {
        self.files.lock().unwrap().insert(url.to_owned(), bytes);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl Transport for Served {
    fn get(&self, request: &Request, max_bytes: usize) -> Result<Vec<u8>, HttpError> {
        self.asked.lock().unwrap().push(request.url().to_owned());
        let bytes = self
            .files
            .lock()
            .unwrap()
            .get(request.url())
            .cloned()
            .ok_or(HttpError::Connection)?;
        if bytes.len() > max_bytes {
            return Err(HttpError::TooLarge);
        }
        Ok(bytes)
    }
}

fn source() -> (Sources, SourceEntry) {
    let mut sources = Sources::default();
    sources
        .add(SourceKind::Git, BASE, "Curvyo stitch fonts", Millis(1))
        .unwrap();
    let entry = sources.entries()[0].clone();
    (sources, entry)
}

fn installed_with(catalogue: &Catalogue) -> InstalledFont {
    let font = &catalogue.fonts[0];
    InstalledFont {
        name: font.name.clone(),
        origin: format!("{BASE}#{}", font.path),
        ttf_sha256: font.ttf_sha256.clone(),
        stitch_sha256: font.stitch_sha256.clone(),
        ttf_file: String::new(),
        stitch_file: String::new(),
        source: String::new(),
    }
}

fn state_of(state: &OnlineState, entry: &SourceEntry) -> HashMap<String, FontInstall> {
    let catalogue = state.with(&entry.key(), |held| held.catalogue.clone());
    state.font_states(entry, catalogue.as_ref())
}

/// Criterion 176: Install fetches both files, checks them and returns them; nothing is fetched
/// before (the index only) and the tile then reads Installed.
#[test]
fn c176_install_fetches_and_checks_both_files() {
    let served = Served::fixture();
    let state = OnlineState::default();
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    assert_eq!(served.asked().len(), 1, "the index only");
    assert!(state_of(&state, &entry).is_empty());
    let fetched = state.fetch_font(&served, &entry, PATH).unwrap();
    assert_eq!(
        fetched.ttf,
        expected(&format!("{PATH}/curvyo_stitch_test.ttf"))
    );
    assert_eq!(fetched.stitch_name, "curvyo_stitch_test.stitch.zip");
    assert_eq!(fetched.origin, format!("{BASE}#{PATH}"));
    let catalogue = state.with(&entry.key(), |h| h.catalogue.clone()).unwrap();
    state.set_installed(vec![installed_with(&catalogue)]);
    assert_eq!(state_of(&state, &entry)[PATH], FontInstall::Installed);
}

/// Criterion 176 / `0138` criterion 8: a file that differs from the index is refused and the row
/// says so; nothing is returned.
#[test]
fn c176_a_hash_mismatch_adds_nothing() {
    let served = Served::fixture();
    let state = OnlineState::default();
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    let mut bad = expected(&format!("{PATH}/curvyo_stitch_test.stitch.zip"));
    let last = bad.len() - 1;
    bad[last] ^= 1;
    served.put(&format!("{BASE}{PATH}/curvyo_stitch_test.stitch.zip"), bad);
    assert_eq!(
        state.fetch_font(&served, &entry, PATH).unwrap_err(),
        Failure::Mismatch
    );
    assert_eq!(
        state_of(&state, &entry)[PATH],
        FontInstall::Failed {
            failure: Failure::Mismatch,
            update: false
        }
    );
}

/// Criterion 179: after Refresh an installed font whose index hash differs shows Update; Update
/// fetches and checks as Install; a font missing from the index is "gone".
#[test]
fn c179_update_and_no_longer_in_the_catalogue() {
    let served = Served::fixture();
    let state = OnlineState::default();
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    let catalogue = state.with(&entry.key(), |h| h.catalogue.clone()).unwrap();
    // Installed with an older .ttf: the index now names other hashes.
    let mut older = installed_with(&catalogue);
    older.ttf_sha256 = sha256_hex(b"older");
    state.set_installed(vec![older]);
    assert_eq!(
        state_of(&state, &entry)[PATH],
        FontInstall::Update { licence_was: None }
    );
    assert!(state.fetch_font(&served, &entry, PATH).is_ok());
    // A font of this source that the index does not list.
    state.set_installed(vec![InstalledFont {
        name: "Old One".into(),
        origin: format!("{BASE}#fonts/old_one"),
        ttf_sha256: sha256_hex(b"a"),
        stitch_sha256: sha256_hex(b"b"),
        ttf_file: String::new(),
        stitch_file: String::new(),
        source: String::new(),
    }]);
    assert_eq!(
        state_of(&state, &entry)["fonts/old_one"],
        FontInstall::Gone("Old One".into())
    );
    // An installed font of another source is none of this source's business.
    state.set_installed(vec![InstalledFont {
        origin: "https://elsewhere.example/#fonts/x".into(),
        ..installed_with(&catalogue)
    }]);
    assert!(state_of(&state, &entry).is_empty());
}

/// Criterion 176: offline, Install fails with Offline and the row keeps its button.
#[test]
fn c176_offline_install_fails_quietly() {
    let served = Served::fixture();
    let state = OnlineState::default();
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    served.files.lock().unwrap().clear();
    assert_eq!(
        state.fetch_font(&served, &entry, PATH).unwrap_err(),
        Failure::Offline
    );
    assert_eq!(
        state_of(&state, &entry)[PATH],
        FontInstall::Failed {
            failure: Failure::Offline,
            update: false
        }
    );
    // A later success clears the failure.
    let back = Served::fixture();
    assert!(state.fetch_font(&back, &entry, PATH).is_ok());
    assert!(state_of(&state, &entry).is_empty());
}

/// Frage 514 A: the installed record lives host-side in `catalogue-fonts.json` and works without
/// a paired device: a new session reads it, Remove (the `.ttf` gone) drops it, and a paired
/// device's list is kept beside it.
#[test]
fn c176_the_installed_record_is_host_side_and_needs_no_group() {
    let served = Served::fixture();
    let dir = tempfile::tempdir().unwrap();
    let (file, fonts) = (
        dir.path().join("catalogue-fonts.json"),
        dir.path().join("fonts"),
    );
    std::fs::create_dir_all(&fonts).unwrap();
    std::fs::write(fonts.join("curvyo_stitch_test.ttf"), b"x").unwrap();
    let state = OnlineState::default();
    state.use_record(file.clone(), fonts.clone());
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    let catalogue = state.with(&entry.key(), |h| h.catalogue.clone()).unwrap();
    state.add_installed(InstalledFont {
        ttf_file: "curvyo_stitch_test.ttf".into(),
        stitch_file: "curvyo_stitch_test.stitch.zip".into(),
        source: "Curvyo stitch fonts".into(),
        ..installed_with(&catalogue)
    });
    assert_eq!(state_of(&state, &entry)[PATH], FontInstall::Installed);
    // A new session reads the file.
    let again = OnlineState::default();
    again.use_record(file.clone(), fonts.clone());
    again.fetch_list(&served, &entry);
    assert_eq!(state_of(&again, &entry)[PATH], FontInstall::Installed);
    // A device group says the same font: one record, the host's files kept.
    again.set_installed(vec![installed_with(&catalogue)]);
    assert_eq!(again.installed_now().len(), 1);
    assert_eq!(again.installed_now()[0].ttf_file, "curvyo_stitch_test.ttf");
    // Remove in the Fonts tab deletes the `.ttf`: the row is Install again.
    std::fs::remove_file(fonts.join("curvyo_stitch_test.ttf")).unwrap();
    assert!(again.installed_now().is_empty());
}

/// Criterion 177: the specimen and the stitch preview are fetched on demand, checked by their
/// hashes and held for the session; a file that differs yields nothing.
#[test]
fn c177_the_pictures_are_checked_and_fetched_once() {
    let served = Served::fixture();
    let (_, entry) = source();
    for name in ["specimen.svg", "stitches.png"] {
        served.put(
            &format!("{BASE}{PATH}/{name}"),
            expected(&format!("{PATH}/{name}")),
        );
    }
    let state = OnlineState::default();
    state.fetch_list(&served, &entry);
    let before = served.asked().len();
    let svg = state
        .font_picture(&served, &entry, PATH, FontFile::Specimen)
        .unwrap();
    assert_eq!(*svg, expected(&format!("{PATH}/specimen.svg")));
    assert!(
        state
            .font_picture(&served, &entry, PATH, FontFile::Specimen)
            .is_some()
    );
    assert_eq!(served.asked().len(), before + 1, "once");
    served.put(&format!("{BASE}{PATH}/stitches.png"), b"other".to_vec());
    assert!(
        state
            .font_picture(&served, &entry, PATH, FontFile::StitchPreview)
            .is_none()
    );
}

/// Criterion 183: a picture that failed (offline, a busy host) is asked again by the next tile
/// or place; only a picture that came is held, so no tile stays without its specimen.
#[test]
fn c183_a_failed_picture_is_asked_again() {
    let served = Served::fixture();
    let (_, entry) = source();
    let url = format!("{BASE}{PATH}/specimen.svg");
    served.put(&url, b"not the specimen".to_vec());
    let state = OnlineState::default();
    state.fetch_list(&served, &entry);
    assert!(
        state
            .font_picture(&served, &entry, PATH, FontFile::Specimen)
            .is_none()
    );
    served.put(&url, expected(&format!("{PATH}/specimen.svg")));
    assert!(
        state
            .font_picture(&served, &entry, PATH, FontFile::Specimen)
            .is_some(),
        "the failure was not kept"
    );
}

/// The calling thread's CPU time (Linux: `schedstat`; elsewhere wall time, measured from the first
/// call), so a busy runner does not fail the budget tests (`CLAUDE.md` §5).
fn thread_cpu() -> std::time::Duration {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        .map_or_else(
            || {
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                START.get_or_init(std::time::Instant::now).elapsed()
            },
            std::time::Duration::from_nanos,
        )
}

/// A catalogue of `count` fonts whose `.ttf` and zip are `ttf_len` and `zip_len` bytes, served.
fn big_catalogue(count: usize, ttf_len: usize, zip_len: usize) -> (Served, Vec<String>) {
    let served = Served::fixture();
    let (ttf, zip) = (vec![7_u8; ttf_len], vec![9_u8; zip_len]);
    let mut fonts = Vec::new();
    let mut paths = Vec::new();
    for n in 0..count {
        let path = format!("fonts/f{n}");
        let hex = sha256_hex(b"picture");
        fonts.push(format!(
            r#"{{"path":"{path}","name":"F{n}","licence":{{"spdx":"OFL-1.1","name":"OFL 1.1","url":""}},
"glyphs":90,"scale_percent":[75,150],"ttf_size":{ttf_len},"ttf_sha256":"{}","stitch_size":{zip_len},
"stitch_sha256":"{}","specimen_sha256":"{hex}","stitch_preview_sha256":"{hex}"}}"#,
            sha256_hex(&ttf),
            sha256_hex(&zip)
        ));
        served.put(&format!("{BASE}{path}/f{n}.ttf"), ttf.clone());
        served.put(&format!("{BASE}{path}/f{n}.stitch.zip"), zip.clone());
        paths.push(path);
    }
    let index = format!(
        r#"{{"catalogue_format":1,"name":"Big","templates":[],"fonts":[{}]}}"#,
        fonts.join(",")
    );
    served.put(&format!("{BASE}curvyo-catalogue.json"), index.into_bytes());
    (served, paths)
}

/// Criterion 182: Install (both files fetched, hashed and checked, the record written) costs the
/// host under 300 ms of thread CPU time for two 8 MiB files, far above a real font's size.
#[test]
fn c182_install_stays_within_300_ms_of_cpu_time() {
    let (served, paths) = big_catalogue(1, 8 << 20, 8 << 20);
    let state = OnlineState::default();
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    assert_eq!(
        state.with(&entry.key(), |h| h
            .catalogue
            .as_ref()
            .map(|c| c.fonts.len())),
        Some(1)
    );
    let start = thread_cpu();
    let fetched = state.fetch_font(&served, &entry, &paths[0]).unwrap();
    state.add_installed(InstalledFont {
        name: fetched.name,
        origin: fetched.origin,
        ttf_sha256: sha256_hex(&fetched.ttf),
        stitch_sha256: sha256_hex(&fetched.stitch),
        ttf_file: fetched.ttf_name,
        stitch_file: fetched.stitch_name,
        source: String::new(),
    });
    let spent = thread_cpu().saturating_sub(start);
    assert!(spent.as_millis() < 300, "{spent:?}");
}

/// Criterion 182: the host's part of 40 visible `.ttf` (fetched and hash-checked, 450 KB each)
/// stays under 100 ms of thread CPU time.
#[test]
fn c182_forty_ttf_files_are_checked_within_100_ms_of_cpu_time() {
    let (served, _) = big_catalogue(40, 450_000, 1);
    let state = OnlineState::default();
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    let fonts = state
        .with(&entry.key(), |h| h.catalogue.clone())
        .unwrap()
        .fonts;
    let start = thread_cpu();
    for font in &fonts {
        fetch_font_file(&served, BASE, font, FontFile::Ttf).unwrap();
    }
    let spent = thread_cpu().saturating_sub(start);
    assert!(spent.as_millis() < 100, "{spent:?}");
}

/// Frage 515 A: an Update that changes a font's licence names the installed one ("Licence was
/// X"), read from the installed `.ttf`; an Update under the same licence names none.
#[test]
fn f515_an_update_that_changes_the_licence_names_the_old_one() {
    let served = Served::fixture();
    let dir = tempfile::tempdir().unwrap();
    let (file, fonts) = (
        dir.path().join("catalogue-fonts.json"),
        dir.path().join("fonts"),
    );
    std::fs::create_dir_all(&fonts).unwrap();
    let ttf = expected(&format!("{PATH}/curvyo_stitch_test.ttf"));
    std::fs::write(fonts.join("curvyo_stitch_test.ttf"), &ttf).unwrap();
    let state = OnlineState::default();
    state.use_record(file, fonts);
    let (_, entry) = source();
    state.fetch_list(&served, &entry);
    let catalogue = state.with(&entry.key(), |h| h.catalogue.clone()).unwrap();
    state.add_installed(InstalledFont {
        ttf_file: "curvyo_stitch_test.ttf".into(),
        ttf_sha256: sha256_hex(b"older"),
        ..installed_with(&catalogue)
    });
    assert_eq!(
        state_of(&state, &entry)[PATH],
        FontInstall::Update { licence_was: None },
        "the same licence"
    );
    let mut index: serde_json::Value =
        serde_json::from_slice(&expected("curvyo-catalogue.json")).unwrap();
    index["fonts"][0]["licence"] = serde_json::json!({
        "spdx": "OFL-1.1",
        "name": "SIL Open Font License 1.1",
        "url": "https://openfontlicense.org"
    });
    served.put(
        &format!("{BASE}curvyo-catalogue.json"),
        serde_json::to_vec(&index).unwrap(),
    );
    state.fetch_list(&served, &entry);
    assert_eq!(
        state_of(&state, &entry)[PATH],
        FontInstall::Update {
            licence_was: Some("Public domain".into())
        }
    );
}
