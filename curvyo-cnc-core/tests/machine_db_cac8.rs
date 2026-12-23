//! `specs/cac8` slice 3 in the CNC core (criteria 17, 19, 30, 32, 34): every pickable combination
//! of the vendored machine database becomes a valid mill profile, the state rule of the picker and
//! the golden of an entry. `CURVYO_BLESS=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_cnc_core::{
    OutputFormat, ReadSets, WriteSets, output_format_of, pick_state, profile_from, read_record,
    write_record,
};
use std::fmt::Write as _;

use curvyo_connector_core::machine_db::{Combination, Entry, Kind, PickState, load, parse};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/machine_db/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn golden(name: &str, text: &str) {
    let path = format!(
        "{}/tests/fixtures/machine_db/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
}

fn mills() -> Vec<Entry> {
    load()
        .into_iter()
        .map(|e| e.unwrap())
        .filter(|e| e.kind() == Some(Kind::Cnc))
        .collect()
}

const WRITE: WriteSets = |_| serde_json::json!([]);
const READ: ReadSets = |_| Some(Vec::new());

/// What `combination` states that the profile does not hold: the report of what a pick leaves out.
fn not_taken(c: &Combination) -> Vec<&'static str> {
    let v = &c.values;
    let mut out = Vec::new();
    let mut note = |stated: bool, name: &'static str| {
        if stated {
            out.push(name);
        }
    };
    note(v.machine.homing.is_some(), "machine.homing");
    note(v.cnc.table.is_some(), "cnc.table");
    note(v.connection.transport.is_some(), "connection.transport");
    note(v.connection.baud.is_some(), "connection.baud");
    note(
        v.tool_change.scenario.is_some() || v.tool_change.sensor.is_some(),
        "tool_change",
    );
    out
}

#[test]
fn every_entry_loads_into_a_valid_profile() {
    let mut pickable = 0;
    let mut not_supported = Vec::new();
    let mut report = String::new();
    for entry in mills() {
        match pick_state(&entry) {
            PickState::NotSupported(key) => not_supported.push(format!("{} ({key})", entry.id)),
            PickState::NotDescribed => assert!(entry.is_placeholder()),
            PickState::Pickable => {
                pickable += 1;
                for combination in entry.combinations() {
                    let mut profile = profile_from(&combination)
                        .unwrap_or_else(|e| panic!("{}: {e}", combination.id));
                    assert!(profile.values.is_valid(), "{}", combination.id);
                    assert!(
                        profile.travel_taken.is_none(),
                        "a pick takes nothing from a controller"
                    );
                    profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
                    let text = write_record(&profile, WRITE);
                    let back =
                        read_record("0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f.json", &text, READ)
                            .unwrap();
                    assert_eq!(back.values.work_area, profile.values.work_area);
                    let gone = not_taken(&combination);
                    writeln!(
                        report,
                        "{}: {}",
                        combination.id,
                        if gone.is_empty() {
                            "-".to_owned()
                        } else {
                            gone.join(", ")
                        }
                    )
                    .unwrap();
                }
            }
        }
    }
    assert_eq!(pickable, 16, "13 GRBL and 3 grblHAL mills");
    assert_eq!(not_supported.len(), 5, "{not_supported:?}");
    golden("cnc_not_taken.txt", &report);
}

/// MS14's table, written out with no wildcard: a format added to the build breaks this match until
/// someone says whether the database can name it.
fn database_spelling(format: OutputFormat) -> Option<&'static str> {
    match format {
        OutputFormat::Grbl => Some("grbl"),
        OutputFormat::GrblHal => Some("grblhal"),
        OutputFormat::Mach3 => Some("mach3"),
        OutputFormat::Mach4 => Some("mach4"),
        OutputFormat::LinuxCnc => Some("linuxcnc"),
        OutputFormat::Masso => Some("masso"),
        OutputFormat::Smoothie => Some("smoothieware"),
        OutputFormat::GrblM3
        | OutputFormat::GrblStm
        | OutputFormat::Uccnc
        | OutputFormat::Duet
        | OutputFormat::Generic => None,
    }
}

#[test]
fn the_controller_table_never_falls_back() {
    for format in OutputFormat::ALL {
        match database_spelling(format) {
            Some(key) => assert_eq!(output_format_of(key), Some(format), "{key}"),
            None => assert_eq!(output_format_of(format.key()), None, "{format:?}"),
        }
    }
    for never in [
        "duet",
        "uccnc",
        "grblm3",
        "grblstm",
        "generic",
        "redline",
        "buildbotics",
        "carbide-motion",
        "fluidnc",
        "smoothie",
        "",
    ] {
        assert_eq!(output_format_of(never), None, "{never}");
    }
}

#[test]
fn a_mill_entry_golden() {
    let entry = parse("golden-mill.toml", &fixture("cnc_basic.toml")).unwrap();
    let mut profile = profile_from(&entry.combination(&[]).unwrap()).unwrap();
    profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
    let v = &profile.values;
    assert_eq!(
        (v.work_area.width.as_mm(), v.work_area.height.as_mm()),
        (300.0, 180.0)
    );
    assert_eq!(v.z_travel.as_mm(), 45.5);
    assert_eq!((v.spindle_min.get(), v.spindle_max.get()), (1000, 10_000));
    assert_eq!(v.max_rate[0].get(), 2000.0);
    assert_eq!(v.max_rate[1].get(), 2000.0);
    assert_eq!(v.max_rate[2].get(), 500.0, "Z keeps the default");
    assert!(v.is_valid());
    golden("cnc_basic.json", &write_record(&profile, WRITE));
}

#[test]
fn a_small_z_travel_holds_the_safe_and_change_heights_within_it() {
    let text = fixture("cnc_basic.toml").replace("{ v = 45.5,", "{ v = 3,");
    let entry = parse("golden-mill.toml", &text).unwrap();
    let profile = profile_from(&entry.combination(&[]).unwrap()).unwrap();
    let v = &profile.values;
    assert_eq!(v.z_travel.as_mm(), 3.0);
    assert!(v.safe_height.as_mm() <= 3.0);
    assert!(v.change.change_height.as_mm() <= 3.0);
    assert!(v.is_valid());
}

#[test]
fn a_value_outside_the_family_is_an_error_naming_file_and_field_never_a_clamp() {
    for (from, to, field) in [
        ("{ v = 45.5,", "{ v = 2000,", "cnc.z_travel"),
        ("[1000, 10000]", "[1000.5, 10000]", "cnc.spindle_rpm"),
        ("[300, 180]", "[5, 180]", "machine.work_area"),
        ("{ v = 2000, src", "{ v = 90000, src", "machine.max_speed"),
        ("{ v = \"grbl\"", "{ v = \"duet\"", "machine.controller"),
    ] {
        let entry = parse(
            "golden-mill.toml",
            &fixture("cnc_basic.toml").replace(from, to),
        )
        .unwrap();
        let error = profile_from(&entry.combination(&[]).unwrap()).unwrap_err();
        assert_eq!(
            (error.file.as_str(), error.field.as_str()),
            ("golden-mill.toml", field),
            "{}",
            error.why
        );
    }
}

#[test]
fn this_crate_reaches_connector_core_only_through_machine_db() {
    // connector-core also carries G-code and device texts (MS14): a family crate takes the database
    // parser from it and nothing else.
    let mut folders = vec![std::path::PathBuf::from(format!(
        "{}/src",
        env!("CARGO_MANIFEST_DIR")
    ))];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(folder).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for (at, _) in text.match_indices("curvyo_connector_core") {
                    let rest = &text[at + "curvyo_connector_core".len()..];
                    assert!(
                        rest.starts_with("::machine_db"),
                        "{} uses connector-core beyond machine_db",
                        path.display()
                    );
                }
            }
        }
    }
}

#[test]
fn another_family_combination_is_refused() {
    let other = Kind::Laser;
    let mut combination = mills().remove(0).combinations().remove(0);
    combination.kind = Some(other);
    assert_eq!(
        profile_from(&combination).unwrap_err().field,
        "machine.kind"
    );
    let foreign = load()
        .into_iter()
        .flatten()
        .find(|e| e.kind() == Some(other) && !e.is_placeholder())
        .unwrap();
    assert!(matches!(pick_state(&foreign), PickState::NotSupported(_)));
}
