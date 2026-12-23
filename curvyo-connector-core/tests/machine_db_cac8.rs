//! `specs/cac8` slice 3, the connector side of criteria 29, 30 and 32: the vendored copy is what
//! `PIN` says, the list the parser embeds is the folder, every vendored entry parses, one bad entry
//! fixture per rule fails with its file and field, and the variant expansion equals the one of the
//! release's own script.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use curvyo_connector_core::machine_db::{
    Entry, Kind, PickError, Status, Values, files, load, parse, release,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn copy() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("machine-database")
}

fn entries() -> Vec<Entry> {
    load().into_iter().map(|e| e.unwrap()).collect()
}

fn entry(id: &str) -> Entry {
    entries().into_iter().find(|e| e.id == id).unwrap()
}

/// Every file of the copy but `PIN`, by `/`-separated path.
fn copy_files() -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for item in std::fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                let name = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if name != "PIN" {
                    out.push((name, std::fs::read(&path).unwrap()));
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(&copy(), &copy(), &mut out);
    out.sort();
    out
}

#[test]
fn the_entry_list_matches_the_folder() {
    let folder = copy().join("data/machines");
    let mut on_disk: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    on_disk.sort();
    let listed: Vec<&str> = files().iter().map(|(name, _)| *name).collect();
    assert_eq!(listed, on_disk, "entries.rs lists the files of the copy");
    for (name, text) in files() {
        let vendored = std::fs::read_to_string(folder.join(name)).unwrap();
        let without_urls: String = vendored
            .split_inclusive('\n')
            .filter(|l| {
                !l.strip_prefix("url")
                    .is_some_and(|r| r.trim_start().starts_with('='))
            })
            .collect();
        assert_eq!(
            *text, without_urls,
            "{name}: the vendored text minus its url lines"
        );
    }
    assert!(
        on_disk
            .iter()
            .all(|n| Path::new(n).extension().is_some_and(|e| e == "toml"))
    );
}

#[test]
fn no_embedded_entry_carries_an_address() {
    for (name, text) in files() {
        assert!(!text.contains("http"), "{name} embeds an address");
    }
}

#[test]
fn the_pin_hash_matches_the_copy() {
    let mut digest = Sha256::new();
    for (path, data) in copy_files() {
        digest.update(format!("{path}\n{}\n", data.len()).as_bytes());
        digest.update(&data);
    }
    let mut hex = String::new();
    for byte in digest.finalize() {
        write!(hex, "{byte:02x}").unwrap();
    }
    let pin: toml::Table = std::fs::read_to_string(copy().join("PIN"))
        .unwrap()
        .parse()
        .unwrap();
    let text = |key: &str| pin[key].as_str().unwrap().to_owned();
    assert_eq!(text("sha256"), hex, "the copy was edited by hand");
    assert_eq!(text("tag"), release().tag);
    assert_eq!(text("commit"), release().commit);
    assert_eq!(text("sha256"), release().sha256);
    assert_eq!(release().commit.len(), 40);
    assert!(
        std::fs::read_to_string(copy().join("LICENSE"))
            .unwrap()
            .contains("CC0 1.0")
            || std::fs::read_to_string(copy().join("LICENSE"))
                .unwrap()
                .contains("Creative Commons")
    );
}

#[test]
fn every_vendored_entry_parses() {
    let all = load();
    assert_eq!(all.len(), 53, "the release of 2026-12-22 holds 53 entries");
    for entry in &all {
        assert!(entry.is_ok(), "{entry:?}");
    }
    let entries = entries();
    let placeholders = entries.iter().filter(|e| e.is_placeholder()).count();
    assert_eq!(placeholders, 19);
    let kinds = |kind| entries.iter().filter(|e| e.kind() == Some(kind)).count();
    assert_eq!((kinds(Kind::Laser), kinds(Kind::Cnc)), (22, 31));
    for entry in &entries {
        assert_eq!(
            entry.is_placeholder(),
            matches!(entry.status, Status::Placeholder { .. })
        );
    }
}

#[test]
fn a_bad_entry_fails_with_its_file_and_field() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/machine_db_bad");
    let mut seen = 0;
    for item in std::fs::read_dir(dir).unwrap() {
        let path = item.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let expected = text
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("# field: "))
            .unwrap_or_else(|| panic!("{}: first line is `# field: <field>`", path.display()));
        let error = parse("acme-l10.toml", &text).expect_err(&path.display().to_string());
        assert_eq!(error.file, "acme-l10.toml");
        assert_eq!(error.field, expected, "{}: {}", path.display(), error.why);
        assert_ne!(error.why, "");
        seen += 1;
    }
    assert!(seen >= 20, "one fixture per rule");
}

#[test]
fn the_smallest_good_entry_parses() {
    let text = "schema = 1\nid = \"acme-l10\"\nname = \"Acme\"\nvendor = \"Acme\"\n\
        [[sources]]\nid = \"own\"\ntitle = \"Own measurements\"\n\
        [machine]\nkind = { v = \"laser\", src = \"own\", at = \"x\" }\n\
        controller = { v = \"grbl\", src = \"own\", at = \"x\" }\n\
        work_area = { v = [400, 300.5], src = \"own\", at = \"x\" }\n";
    let entry = parse("acme-l10.toml", text).unwrap();
    assert_eq!(entry.kind(), Some(Kind::Laser));
    assert_eq!(entry.combinations().len(), 1);
    assert_eq!(entry.combinations()[0].id, "acme-l10");
}

/// A value as a number: a TOML integer and a JSON float of the same size are the same number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-9
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// The plain values of a combination as the release's script writes them: one `put` per field, so
/// the length is the field list, not logic.
#[allow(clippy::too_many_lines)]
fn plain(values: &Values) -> Value {
    let mut out = serde_json::Map::new();
    let mut put = |table: &str, key: &str, v: Option<Value>| {
        if let Some(v) = v {
            out.entry(table.to_owned())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .unwrap()
                .insert(key.to_owned(), v);
        }
    };
    let mach = &values.machine;
    put(
        "machine",
        "kind",
        mach.kind
            .as_ref()
            .map(|k| json!(if k.v == Kind::Laser { "laser" } else { "cnc" })),
    );
    put(
        "machine",
        "controller",
        mach.controller.as_ref().map(|c| json!(c.v)),
    );
    put(
        "machine",
        "work_area",
        mach.work_area.as_ref().map(|a| json!([a.v[0].0, a.v[1].0])),
    );
    put(
        "machine",
        "max_speed",
        mach.max_speed.as_ref().map(|s| json!(s.v.0)),
    );
    put(
        "machine",
        "homing",
        mach.homing.as_ref().map(|h| json!(h.v)),
    );
    let las = &values.laser;
    put(
        "laser",
        "optical_power_w",
        las.optical_power.as_ref().map(|v| json!(v.v.0)),
    );
    put(
        "laser",
        "wavelength_nm",
        las.wavelength.as_ref().map(|v| json!(v.v.0)),
    );
    put("laser", "s_max", las.s_max.as_ref().map(|v| json!(v.v.0)));
    put(
        "laser",
        "air_assist",
        las.air_assist.as_ref().map(|v| json!(v.v)),
    );
    let mill = &values.cnc;
    put(
        "cnc",
        "z_travel",
        mill.z_travel.as_ref().map(|v| json!(v.v.0)),
    );
    put(
        "cnc",
        "spindle_rpm",
        mill.spindle_rpm
            .as_ref()
            .map(|v| json!([v.v[0].0, v.v[1].0])),
    );
    put(
        "cnc",
        "table",
        mill.table.as_ref().map(|v| json!([v.v[0].0, v.v[1].0])),
    );
    let conn = &values.connection;
    put(
        "connection",
        "baud",
        conn.baud.as_ref().map(|v| json!(v.v.0)),
    );
    put(
        "connection",
        "transport",
        conn.transport.as_ref().map(|v| {
            json!(match v.v {
                curvyo_connector_core::machine_db::Transport::UsbSerial => "usb-serial",
                curvyo_connector_core::machine_db::Transport::Tcp => "tcp",
                curvyo_connector_core::machine_db::Transport::Wifi => "wifi",
            })
        }),
    );
    let tool = &values.tool_change;
    put(
        "tool_change",
        "sensor",
        tool.sensor
            .as_ref()
            .map(|v| json!([v.v[0].0, v.v[1].0, v.v[2].0])),
    );
    put(
        "tool_change",
        "scenario",
        tool.scenario.as_ref().map(|v| {
            json!(match v.v {
                curvyo_connector_core::machine_db::Scenario::Manual => "manual",
                curvyo_connector_core::machine_db::Scenario::Sensor => "sensor",
                curvyo_connector_core::machine_db::Scenario::Plate => "plate",
                curvyo_connector_core::machine_db::Scenario::Changer => "changer",
            })
        }),
    );
    for (number, value) in &values.settings {
        put("settings", &format!("${number}"), Some(json!(value.v.0)));
    }
    Value::Object(out)
}

#[test]
fn expansion_matches_the_release_script() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/machine_db/combinations.json");
    let expected: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let ours: Vec<(String, Value)> = entries()
        .iter()
        .flat_map(Entry::combinations)
        .map(|c| {
            let mut left = c.left_out.clone();
            left.sort();
            (
                c.id.clone(),
                json!({ "id": c.id, "name": c.name, "entry": c.entry, "values": plain(&c.values), "unknown": left }),
            )
        })
        .collect();
    assert_eq!(
        ours.len(),
        expected.len(),
        "one combination for each of the script's"
    );
    for ((id, ours), theirs) in ours.iter().zip(&expected) {
        // The script drops a table with no key left; so does `plain`.
        assert!(same(ours, theirs), "{id}\nours:   {ours}\ntheirs: {theirs}");
    }
}

#[test]
fn a_variant_entry_offers_one_combination_per_choice_and_names_what_is_unknown() {
    let ortur = entry("ortur-laser-master-3");
    let axes = ortur.axes();
    assert_eq!(axes.len(), 2);
    assert_eq!(axes[0].name, "module");
    assert_eq!(axes[1].name, "extension");
    assert_eq!(ortur.default_choice(), ["lu2-10a", "none"]);
    let all = ortur.combinations();
    assert_eq!(all.len(), 12);
    assert_eq!(all[0].id, "ortur-laser-master-3--lu2-10a--none");
    assert_eq!(
        all[0].name,
        "Ortur Laser Master 3 (LU2-10A, 10 W, no extension)"
    );
    // The 20 W module with the extension kit: two stated areas disagree, so there is none.
    let unsure = ortur.combination(&["lu3-20a", "y-850"]);
    assert_eq!(unsure, Err(PickError::NoWorkArea));
    let left = ortur
        .combinations()
        .into_iter()
        .find(|c| c.id.ends_with("lu3-20a--y-850"))
        .unwrap()
        .left_out;
    assert_eq!(left, ["machine.work_area"]);
    let ok = ortur.combination(&["lu2-10a", "y-850"]).unwrap();
    assert_eq!(ok.work_area().unwrap()[1].0, 850.0);
    assert_eq!(
        ortur.combination(&["lu2-10a"]),
        Err(PickError::NotOnePerAxis("lu2-10a".to_owned()))
    );
    assert!(matches!(
        ortur.combination(&["nope", "none"]),
        Err(PickError::NotOnePerAxis(_))
    ));
}

#[test]
fn an_entry_without_variants_is_its_one_combination() {
    let one = entries()
        .into_iter()
        .find(|e| e.variants.is_empty() && !e.is_placeholder())
        .unwrap();
    assert_eq!(one.axes(), Vec::new());
    let combination = one.combination(&[]).unwrap();
    assert_eq!(combination.id, one.id);
    assert_eq!(combination.name, one.name);
}
