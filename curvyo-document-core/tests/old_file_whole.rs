//! A file saved by an earlier build opens and saves again with its stored numbers untouched
//! (spec `s3ax`, criteria 10 and 11; Frage 01zw A): every committed fixture that opens is saved
//! unchanged and compared with the original member by member. Only the members and the ways of
//! differing that the spec's table lists are accepted; any other difference fails the test.

#![allow(clippy::unwrap_used, reason = "a test asserts by panicking")]

use std::collections::BTreeMap;
use std::io::Read;

use sha2::{Digest, Sha256};

use curvyo_document_core::{
    CURRENT_LORO_SNAPSHOT_VERSION, FeatureEntry, asset_extension, pack, unpack, used_features,
};

/// Fixtures below `format_version` 37 whose `document.loro` changes on open: the page-kinds
/// migration of ADR 0042 section 9 (`page_kind_migration.rs`) rewrites the snapshot of these
/// ten and of no other of the committed fixtures. Found by running.
const MIGRATED_ON_OPEN: [&str; 10] = [
    "laser_workbench_v35.curvyo",
    "laser_workbench_v36.curvyo",
    "machine_profile_damaged_v36.curvyo",
    "machine_profile_v36.curvyo",
    "manufacturing_unknown_process_v35.curvyo",
    "page_kinds_migration_v36.curvyo",
    "sketch_dimension_label_v28.curvyo",
    "sketch_dimension_label_v29.curvyo",
    "sketch_page_owner_v28.curvyo",
    "sketch_page_owner_v29.curvyo",
];

/// The first format that has page kinds; an older file is migrated on open.
const PAGE_KINDS_FORMAT: u64 = 37;

/// The manifest keys a save writes from the saving build or from the content (the table row).
const MANIFEST_STAMPS: [&str; 5] = [
    "format_version",
    "app_version",
    "written_by",
    "features",
    "loro_snapshot_version",
];

type Members = BTreeMap<String, Vec<u8>>;

fn members(zip: &[u8]) -> Members {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut out = Members::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        if file.is_dir() {
            continue;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        out.insert(file.name().unwrap().into_owned(), bytes);
    }
    out
}

/// A JSON tree whose numbers keep their text, so "the same number" means the same bytes.
#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn skip_space(&mut self) {
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        self.skip_space();
        if self.bytes.get(self.at) == Some(&byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> String {
        assert!(self.take(b'"'));
        let start = self.at;
        while self.bytes[self.at] != b'"' {
            self.at += if self.bytes[self.at] == b'\\' { 2 } else { 1 };
        }
        let text = String::from_utf8(self.bytes[start..self.at].to_vec()).unwrap();
        self.at += 1;
        text
    }

    fn value(&mut self) -> Json {
        self.skip_space();
        match self.bytes[self.at] {
            b'{' => {
                self.at += 1;
                let mut fields = Vec::new();
                if !self.take(b'}') {
                    loop {
                        self.skip_space();
                        let key = self.string();
                        assert!(self.take(b':'));
                        fields.push((key, self.value()));
                        if !self.take(b',') {
                            assert!(self.take(b'}'));
                            break;
                        }
                    }
                }
                Json::Object(fields)
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                if !self.take(b']') {
                    loop {
                        items.push(self.value());
                        if !self.take(b',') {
                            assert!(self.take(b']'));
                            break;
                        }
                    }
                }
                Json::Array(items)
            }
            b'"' => Json::String(self.string()),
            b't' => {
                self.at += 4;
                Json::Bool(true)
            }
            b'f' => {
                self.at += 5;
                Json::Bool(false)
            }
            b'n' => {
                self.at += 4;
                Json::Null
            }
            _ => {
                let start = self.at;
                while self
                    .bytes
                    .get(self.at)
                    .is_some_and(|b| b"+-.eE0123456789".contains(b))
                {
                    self.at += 1;
                }
                Json::Number(String::from_utf8(self.bytes[start..self.at].to_vec()).unwrap())
            }
        }
    }
}

fn parse(bytes: &[u8]) -> Json {
    Parser { bytes, at: 0 }.value()
}

fn field<'a>(json: &'a Json, key: &str) -> Option<&'a Json> {
    match json {
        Json::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

fn feature_map(manifest: &Json) -> BTreeMap<String, FeatureEntry> {
    let Some(Json::Object(entries)) = field(manifest, "features") else {
        return BTreeMap::new();
    };
    entries
        .iter()
        .map(|(name, entry)| {
            let number = |key: &str| match field(entry, key) {
                Some(Json::Number(n)) => n.parse::<u32>().unwrap(),
                _ => 0,
            };
            let level = match field(entry, "level") {
                Some(Json::String(s)) if s == "required" => "\"required\"",
                Some(Json::String(s)) if s == "readonly" => "\"readonly\"",
                _ => "\"optional\"",
            };
            let since = match field(entry, "since") {
                Some(Json::String(s)) => s.clone(),
                _ => String::new(),
            };
            let json = format!(
                "{{\"v\":{},\"level\":{level},\"since\":\"{since}\"}}",
                number("v")
            );
            (name.clone(), serde_json::from_str(&json).unwrap())
        })
        .collect()
}

/// The page ids of a `library.json` with each page's text, in order.
fn library_pages(bytes: &[u8]) -> Vec<(String, Json)> {
    let json = parse(bytes);
    let Some(Json::Array(pages)) = field(&json, "pages") else {
        panic!("library.json without pages");
    };
    pages
        .iter()
        .map(|page| {
            let Some(Json::String(id)) = field(page, "id") else {
                panic!("a page without id");
            };
            let Json::Object(fields) = page else {
                panic!("a page that is no object");
            };
            let rest = fields
                .iter()
                .filter(|(k, _)| k != "id")
                .map(|(k, v)| (k.clone(), json_clone(v)))
                .collect();
            (id.clone(), Json::Object(rest))
        })
        .collect()
}

fn json_clone(json: &Json) -> Json {
    match json {
        Json::Null => Json::Null,
        Json::Bool(b) => Json::Bool(*b),
        Json::Number(n) => Json::Number(n.clone()),
        Json::String(s) => Json::String(s.clone()),
        Json::Array(a) => Json::Array(a.iter().map(json_clone).collect()),
        Json::Object(o) => {
            Json::Object(o.iter().map(|(k, v)| (k.clone(), json_clone(v))).collect())
        }
    }
}

/// Splits `assets/<hash>.<ext>` into hash and extension; `None` for other names.
fn asset_name(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_prefix("assets/")?;
    if rest.starts_with("derived/") {
        return None;
    }
    rest.split_once('.')
}

#[derive(Default)]
struct Tally {
    opened: usize,
    loro_changed: Vec<String>,
    below_37: usize,
    document_json_differs: usize,
    library_old: usize,
    library_added: usize,
    library_removed: usize,
    features_added: usize,
    features_dropped: usize,
    asset_renamed: Vec<String>,
    derived_dropped: Vec<String>,
    legacy_share_dropped: usize,
    unknown_members: usize,
}

/// Compares one fixture's old and new container; every violation goes to `bad` with the
/// fixture, the member and the first differing value.
#[allow(
    clippy::too_many_lines,
    reason = "one member after the other, as the spec's table"
)]
fn compare(name: &str, old_zip: &[u8], bad: &mut Vec<String>, tally: &mut Tally) {
    let document = unpack(1, old_zip).unwrap();
    let referenced = document.referenced_derived_assets();
    let new_zip = pack(&document, "0.1.0").unwrap();
    let (old, new) = (members(old_zip), members(&new_zip));
    let mut fail = |member: &str, why: String| bad.push(format!("{name} {member}: {why}"));

    let old_manifest = parse(&old["manifest.json"]);
    let new_manifest = parse(&new["manifest.json"]);
    let old_format: u64 = match field(&old_manifest, "format_version") {
        Some(Json::Number(n)) => n.parse().unwrap(),
        _ => panic!("{name}: no format_version"),
    };

    // (a) document.loro
    if old_format < PAGE_KINDS_FORMAT {
        tally.below_37 += 1;
    }
    if old["document.loro"] != new["document.loro"] {
        tally.loro_changed.push(name.to_owned());
        if old_format >= PAGE_KINDS_FORMAT {
            fail(
                "document.loro",
                format!("format {old_format} is not migrated, but the bytes differ"),
            );
        }
        // The new file is at the current format: opening and saving it again changes nothing,
        // so the difference came from the open-time migration and from nothing else.
        let again = members(&pack(&unpack(1, &new_zip).unwrap(), "0.1.0").unwrap());
        if again["document.loro"] != new["document.loro"] {
            fail("document.loro", "a second save changes it again".to_owned());
        }
    }

    // manifest.json: stamps may differ, every other field is byte for byte.
    let (Json::Object(old_fields), Json::Object(new_fields)) = (&old_manifest, &new_manifest)
    else {
        panic!("{name}: manifest is no object");
    };
    for (key, value) in old_fields {
        if MANIFEST_STAMPS.contains(&key.as_str()) {
            continue;
        }
        if field(&new_manifest, key) != Some(value) {
            fail(
                "manifest.json",
                format!("field {key} did not come back byte for byte"),
            );
        }
    }
    for (key, _) in new_fields {
        if !MANIFEST_STAMPS.contains(&key.as_str()) && field(&old_manifest, key).is_none() {
            fail("manifest.json", format!("field {key} is new"));
        }
    }
    if field(&new_manifest, "loro_snapshot_version")
        != Some(&Json::Number(CURRENT_LORO_SNAPSHOT_VERSION.to_string()))
    {
        fail(
            "manifest.json",
            "loro_snapshot_version is not the constant".to_owned(),
        );
    }
    // (c3) features: entries this build cannot judge come back, every other entry is the
    // registry's for content the document has.
    let (old_features, new_features) = (feature_map(&old_manifest), feature_map(&new_manifest));
    let reopened = unpack(1, &new_zip).unwrap();
    let used = used_features(&reopened);
    for (feature, entry) in &new_features {
        let kept_unknown = old_features.get(feature) == Some(entry) && !used.contains_key(feature);
        if !kept_unknown && used.get(feature) != Some(entry) {
            fail(
                "manifest.json",
                format!("feature {feature} is neither used by the content nor kept"),
            );
        }
    }
    for feature in used.keys() {
        if !new_features.contains_key(feature) {
            fail(
                "manifest.json",
                format!("feature {feature} is used but not written"),
            );
        }
    }
    tally.features_added += new_features
        .keys()
        .filter(|f| !old_features.contains_key(*f))
        .count();
    tally.features_dropped += old_features
        .keys()
        .filter(|f| !new_features.contains_key(*f))
        .count();
    for feature in old_features
        .keys()
        .filter(|f| !new_features.contains_key(*f))
    {
        if old_format >= PAGE_KINDS_FORMAT || !MIGRATED_ON_OPEN.contains(&name) {
            fail(
                "manifest.json",
                format!("feature {feature} of the old file is gone"),
            );
        }
    }

    // document.json: the current export of the opened document, not compared with the old member
    // (spec criterion 11). A second open and save changes no member.
    if new["document.json"] != document.export_json().unwrap() {
        fail(
            "document.json",
            "is not a fresh export of the opened document".to_owned(),
        );
    }
    if old["document.json"] != new["document.json"] {
        tally.document_json_differs += 1;
    }
    let again = members(&pack(&reopened, "0.1.0").unwrap());
    if again != new {
        let first = new
            .keys()
            .chain(again.keys())
            .find(|k| new.get(*k) != again.get(*k));
        fail(
            "second save",
            format!("differs from the first in {first:?}"),
        );
    }

    // (b) library.json: only added or removed pages.
    if let Some(old_library) = old.get("library.json") {
        tally.library_old += 1;
        let new_pages = library_pages(&new["library.json"]);
        let old_pages = library_pages(old_library);
        for (id, rest) in &old_pages {
            match new_pages.iter().find(|(other, _)| other == id) {
                Some((_, other)) if other == rest => {}
                Some((_, other)) => {
                    fail(
                        "library.json",
                        format!("page {id}: {rest:?} became {other:?}"),
                    );
                }
                None => tally.library_removed += 1,
            }
        }
        tally.library_added += new_pages
            .iter()
            .filter(|(id, _)| !old_pages.iter().any(|(other, _)| other == id))
            .count();
    }

    // (b) legacy share members: not written by a save.
    for legacy in ["share.json", "keyring.log", "share.ended.json"] {
        if old.contains_key(legacy) && !new.contains_key(legacy) {
            tally.legacy_share_dropped += 1;
        }
        if let (Some(a), Some(b)) = (old.get(legacy), new.get(legacy))
            && a != b
        {
            fail(legacy, "kept but changed".to_owned());
        }
    }

    // Assets: bytes identical, the name follows the content.
    let by_hash = |m: &Members| -> BTreeMap<String, (String, Vec<u8>)> {
        m.iter()
            .filter_map(|(n, b)| asset_name(n).map(|(h, _)| (h.to_owned(), (n.clone(), b.clone()))))
            .collect()
    };
    let (old_assets, new_assets) = (by_hash(&old), by_hash(&new));
    for (hash, (old_name, bytes)) in &old_assets {
        let Some((new_name, new_bytes)) = new_assets.get(hash) else {
            fail(old_name, "asset is gone".to_owned());
            continue;
        };
        if bytes != new_bytes {
            fail(old_name, "asset bytes differ".to_owned());
        }
        let expected = format!("assets/{hash}.{}", asset_extension(bytes));
        if *new_name != expected {
            fail(
                new_name,
                format!("named {new_name}, content says {expected}"),
            );
        }
        if new_name != old_name {
            tally
                .asset_renamed
                .push(format!("{name} {old_name} -> {new_name}"));
        }
    }
    for (hash, (new_name, _)) in &new_assets {
        if !old_assets.contains_key(hash) {
            fail(new_name, "asset is new".to_owned());
        }
    }

    // Derived results: kept, or dropped when nothing the opened tree holds refers to them.
    let derived = |m: &Members| -> Vec<String> {
        m.keys()
            .filter(|n| n.starts_with("assets/derived/"))
            .cloned()
            .collect()
    };
    for member in derived(&old) {
        match new.get(&member) {
            Some(bytes) if *bytes == old[&member] => {}
            Some(_) => fail(&member, "derived bytes differ".to_owned()),
            None => {
                let hash = member
                    .trim_start_matches("assets/derived/")
                    .trim_end_matches(".png");
                let referenced = referenced.iter().any(|h| h.as_str() == hash);
                let digest =
                    Sha256::digest(&old[&member])
                        .iter()
                        .fold(String::new(), |mut hex, byte| {
                            use std::fmt::Write;
                            write!(hex, "{byte:02x}").unwrap();
                            hex
                        });
                // ADR 0077 section 1: bytes that do not hash to the name are a missing result.
                if digest == hash {
                    fail(
                        &member,
                        "dropped, but its bytes hash to its name".to_owned(),
                    );
                }
                tally.derived_dropped.push(format!(
                    "{name} {member} referenced by the opened tree: {referenced}, bytes match name: {}",
                    digest == hash
                ));
            }
        }
    }
    for member in derived(&new) {
        if !old.contains_key(&member) {
            fail(&member, "derived member is new".to_owned());
        }
    }

    // Every other member is unknown to this build: byte for byte.
    for (member, bytes) in &old {
        let known = [
            "manifest.json",
            "document.loro",
            "document.json",
            "library.json",
        ]
        .contains(&member.as_str())
            || ["share.json", "keyring.log", "share.ended.json"].contains(&member.as_str())
            || member.starts_with("assets/");
        if known {
            continue;
        }
        tally.unknown_members += 1;
        if new.get(member) != Some(bytes) {
            fail(
                member,
                "unknown member did not come back byte for byte".to_owned(),
            );
        }
    }
    // And nothing appears that the table does not list.
    for member in new.keys() {
        let listed = [
            "manifest.json",
            "document.loro",
            "document.json",
            "library.json",
        ]
        .contains(&member.as_str())
            || member.starts_with("assets/")
            || old.contains_key(member);
        if !listed {
            fail(member, "member is new and not in the table".to_owned());
        }
    }
}

#[test]
fn a_committed_old_file_opened_and_saved_differs_only_where_the_spec_says() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let (mut bad, mut tally) = (Vec::new(), Tally::default());
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_none_or(|extension| extension != "curvyo")
        {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        if unpack(1, &bytes).is_err() {
            continue;
        }
        tally.opened += 1;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        compare(&name, &bytes, &mut bad, &mut tally);
    }
    assert_eq!(tally.opened, 177, "fixtures that open");
    // Criterion 11 (a): exactly the ten files below format 37 are migrated, the other 167 are
    // byte-identical.
    tally.loro_changed.sort();
    assert_eq!(tally.loro_changed, MIGRATED_ON_OPEN);
    assert!(
        tally.below_37 >= MIGRATED_ON_OPEN.len(),
        "{} below 37",
        tally.below_37
    );
    eprintln!(
        "document.json differs from the old member in {}; library.json old {} (+{} -{}); \
         features +{} -{}; legacy share members dropped {}; unknown members {}; renamed {:?}; \
         derived dropped {:?}",
        tally.document_json_differs,
        tally.library_old,
        tally.library_added,
        tally.library_removed,
        tally.features_added,
        tally.features_dropped,
        tally.legacy_share_dropped,
        tally.unknown_members,
        tally.asset_renamed,
        tally.derived_dropped,
    );
    assert!(
        bad.is_empty(),
        "differences the table does not explain:\n{}",
        bad.join("\n")
    );
}

/// Open point of criterion 11: the rotation numbers of `fixture_sets_damaged_v47` fixture 6 are
/// stored in `document.loro`, the export only prints them; the old `document.json` is stale.
#[test]
fn the_matrix_numbers_of_the_damaged_v47_fixture_are_stored_in_its_snapshot() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fixture_sets_damaged_v47.curvyo");
    let old = members(&std::fs::read(path).unwrap());
    let loro = loro::LoroDoc::new();
    loro.import(&old["document.loro"]).unwrap();
    let stored = format!("{:?}", loro.get_deep_value());
    for number in [
        "0.8775825618903728",
        "0.479425538604203",
        "-0.479425538604203",
    ] {
        assert!(
            stored.contains(number),
            "{number} is not stored in document.loro"
        );
    }
    let old_json = String::from_utf8(old["document.json"].clone()).unwrap();
    assert!(
        !old_json.contains("0.8775825618903728"),
        "the old export is stale"
    );
}
