//! `specs/cac8` slice 3 in the laser core (criteria 17, 19, 30, 32, 34): every pickable combination
//! of the vendored machine database becomes a valid laser profile, the state rule of the picker, and
//! the goldens of a plain entry and an entry with variants. `CURVYO_BLESS=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::fmt::Write as _;

use curvyo_connector_core::machine_db::{Combination, Entry, Kind, PickState, load, parse};
use curvyo_laser_core::{OutputFormat, output_format_of, pick_state, profile_from, write_record};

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

fn lasers() -> Vec<Entry> {
    load()
        .into_iter()
        .map(|e| e.unwrap())
        .filter(|e| e.kind() == Some(Kind::Laser))
        .collect()
}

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
    note(v.laser.optical_power.is_some(), "laser.optical_power_w");
    note(v.laser.wavelength.is_some(), "laser.wavelength_nm");
    note(v.connection.transport.is_some(), "connection.transport");
    note(v.connection.baud.is_some(), "connection.baud");
    note(
        v.tool_change.scenario.is_some() || v.tool_change.sensor.is_some(),
        "tool_change",
    );
    note(
        v.machine
            .max_speed
            .as_ref()
            .is_some_and(|s| s.v.0.fract() != 0.0),
        "machine.max_speed (rounded)",
    );
    out
}

#[test]
fn every_entry_loads_into_a_valid_profile() {
    let mut pickable = 0;
    let mut combinations = 0;
    let mut report = String::new();
    for entry in lasers() {
        if pick_state(&entry) != PickState::Pickable {
            continue;
        }
        pickable += 1;
        for combination in entry.combinations() {
            if combination.work_area().is_none() {
                continue;
            }
            let mut profile =
                profile_from(&combination).unwrap_or_else(|e| panic!("{}: {e}", combination.id));
            profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
            assert!(curvyo_laser_core::is_valid_work_side(
                profile.work_area.width.as_mm()
            ));
            assert!(curvyo_laser_core::is_valid_work_side(
                profile.work_area.height.as_mm()
            ));
            assert!((1..=60).contains(&profile.values.name.chars().count()));
            assert!(profile.values.defaults.speed.get() <= profile.values.max_feed.get());
            assert!(profile.values.rapid_x.is_none() && profile.values.rapid_y.is_none());
            // The record it would be stored as reads back.
            let text = write_record(&profile);
            let file = curvyo_laser_core::record_file_name(&profile.id);
            let back = curvyo_laser_core::read_record(&file, &text).unwrap();
            assert_eq!(back.values.name, profile.values.name, "{}", combination.id);
            assert_eq!(back.work_area, profile.work_area);
            combinations += 1;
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
    assert_eq!(pickable, 13, "laser entries of a supported controller");
    assert_eq!(
        combinations, 21,
        "12 plain entries and 9 of the 12 combinations of the variant entry have a work area"
    );
    golden("laser_not_taken.txt", &report);
}

#[test]
fn the_state_rule_names_a_placeholder_an_unknown_controller_and_a_pickable_entry() {
    let placeholders = lasers().into_iter().filter(Entry::is_placeholder).count();
    assert_eq!(placeholders, 9);
    for entry in lasers() {
        match pick_state(&entry) {
            PickState::NotDescribed => assert!(entry.is_placeholder()),
            PickState::NotSupported(key) => {
                assert!(!entry.is_placeholder());
                assert!(output_format_of(&key).is_none(), "{key}");
            }
            PickState::Pickable => assert!(
                output_format_of(entry.values.machine.controller.as_ref().unwrap().v.as_str())
                    .is_some()
            ),
        }
    }
    assert_eq!(output_format_of("grbl"), Some(OutputFormat::Grbl));
    assert_eq!(output_format_of("grblhal"), Some(OutputFormat::GrblHal));
    // Since bkdk slice 4 each of these three is its own format, never GRBL (S4-C9).
    assert_eq!(output_format_of("fluidnc"), Some(OutputFormat::FluidNc));
    assert_eq!(output_format_of("marlin"), Some(OutputFormat::Marlin));
    assert_eq!(
        output_format_of("smoothieware"),
        Some(OutputFormat::Smoothie)
    );
    for never in ["ruida", "ezcad", "mach3", "GRBL", ""] {
        assert_eq!(
            output_format_of(never),
            None,
            "{never} is never silently GRBL"
        );
    }
}

#[test]
fn a_plain_entry_golden() {
    let entry = parse("golden-laser.toml", &fixture("laser_basic.toml")).unwrap();
    let mut profile = profile_from(&entry.combination(&[]).unwrap()).unwrap();
    profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
    assert_eq!(profile.work_area.width.as_mm(), 410.0);
    assert_eq!(profile.values.max_feed.get(), 12_000);
    assert_eq!(profile.values.max_power.get(), 1_000);
    assert!(profile.values.air_assist);
    assert!(
        profile.values.rapid_x.is_none(),
        "Rapid stays unset: a pick is not entered by hand"
    );
    golden("laser_basic.json", &write_record(&profile));
}

#[test]
fn an_entry_with_variants_golden_and_the_choice_fills_the_machine() {
    let entry = parse("golden-variants.toml", &fixture("laser_variants.toml")).unwrap();
    let mut seen = String::new();
    for ids in [["m10", "none"], ["m20", "none"], ["m10", "long"]] {
        let mut profile = profile_from(&entry.combination(&ids).unwrap()).unwrap();
        profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
        writeln!(
            seen,
            "{}x{} {}",
            profile.work_area.width.as_mm(),
            profile.work_area.height.as_mm(),
            profile.values.name,
        )
        .unwrap();
    }
    // The 20 W module and the long bed state different areas: unknown, so not pickable.
    assert!(entry.combination(&["m20", "long"]).is_err());
    assert!(
        profile_from(
            &entry
                .combinations()
                .into_iter()
                .find(|c| c.id.ends_with("m20--long"))
                .unwrap()
        )
        .is_err()
    );
    let mut profile = profile_from(&entry.combination(&["m20", "none"]).unwrap()).unwrap();
    profile.id = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f".to_owned();
    assert_eq!(profile.work_area.height.as_mm(), 380.0);
    assert_eq!(profile.values.output_format, OutputFormat::GrblHal);
    assert_eq!(profile.values.max_feed.get(), 500);
    assert_eq!(
        profile.values.defaults.speed.get(),
        500,
        "the default speed never lies above the max feed"
    );
    golden("laser_variants.json", &write_record(&profile));
    golden("laser_variants_names.txt", &seen);
}

#[test]
fn a_value_outside_the_family_is_an_error_naming_file_and_field_never_a_clamp() {
    let text = fixture("laser_basic.toml").replace(
        "{ v = 12000, src = \"manual\", at = \"p. 3\" }",
        "{ v = 200000, src = \"manual\", at = \"p. 3\" }",
    );
    let entry = parse("golden-laser.toml", &text).unwrap();
    let error = profile_from(&entry.combination(&[]).unwrap()).unwrap_err();
    assert_eq!(
        (error.file.as_str(), error.field.as_str()),
        ("golden-laser.toml", "machine.max_speed")
    );
    let text = fixture("laser_basic.toml").replace(
        "controller = { v = \"grbl\"",
        "controller = { v = \"ruida\"",
    );
    let entry = parse("golden-laser.toml", &text).unwrap();
    let error = profile_from(&entry.combination(&[]).unwrap()).unwrap_err();
    assert_eq!(error.field, "machine.controller");
}

#[test]
fn a_long_combination_name_is_cut_to_sixty_characters() {
    let long = "Ü".repeat(70);
    let text = fixture("laser_basic.toml").replace("Golden Laser 10 W", &long);
    let entry = parse("golden-laser.toml", &text).unwrap();
    let profile = profile_from(&entry.combination(&[]).unwrap()).unwrap();
    assert_eq!(profile.values.name.chars().count(), 60);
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
    let other = Kind::Cnc;
    let mut combination = lasers().remove(0).combinations().remove(0);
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
