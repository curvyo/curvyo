//! Tester's acceptance tests of spec `cac8` slice 3 in the laser core: every pickable laser
//! combination loads into a valid profile (criteria 30 and 32), the controller table has no fallback
//! (MS14, criterion 17's "not supported yet"), the pick states of the vendored laser entries
//! (criterion 17). Written from the specification and ADR cac8 MS14 and MS15 before the implementation
//! was read.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use curvyo_connector_core::machine_db::{Entry, PickState, parse};
use curvyo_laser_core::{OutputFormat, output_format_of, pick_state, profile_from};

/// The laser entries of the vendored copy, parsed.
fn laser_entries() -> Vec<(String, Entry)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-connector-core/machine-database/data/machines");
    let mut out = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    files.sort_by_key(std::fs::DirEntry::file_name);
    for f in files {
        let name = f.file_name().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(f.path()).unwrap();
        if text
            .lines()
            .any(|l| l.trim_start().starts_with("kind") && l.contains("v = \"laser\""))
        {
            out.push((name.clone(), parse(&name, &text).expect("parses")));
        }
    }
    out
}

fn is_pickable(state: &PickState) -> bool {
    matches!(state, PickState::Pickable)
}

#[test]
fn c17_the_laser_family_has_13_pickable_entries_and_9_placeholders() {
    let entries = laser_entries();
    assert_eq!(entries.len(), 22, "22 laser entries in the copy");
    let pickable = entries
        .iter()
        .filter(|(_, e)| is_pickable(&pick_state(e)))
        .count();
    assert_eq!(pickable, 13, "13 pickable laser entries");
    let placeholders = entries
        .iter()
        .filter(|(_, e)| matches!(pick_state(e), PickState::NotDescribed))
        .count();
    assert_eq!(
        placeholders, 9,
        "9 laser placeholders are known, not yet described"
    );
}

#[test]
fn c30_c32_every_pickable_laser_combination_with_a_work_area_loads_into_a_valid_profile() {
    // Criterion 30 leaves out a combination without a work area (a variant overlay can remove it).
    let mut loaded = 0;
    let mut left_out = 0;
    for (name, entry) in laser_entries() {
        if !is_pickable(&pick_state(&entry)) {
            continue;
        }
        for combo in entry.combinations() {
            match profile_from(&combo) {
                Ok(_) => loaded += 1,
                Err(e) if e.field == "machine.work_area" => left_out += 1,
                Err(e) => panic!("{name}: profile_from failed: {e:?}"),
            }
        }
    }
    assert!(
        loaded >= 13,
        "every pickable combination with a work area loaded, got {loaded}"
    );
    assert!(
        left_out <= 8,
        "only combinations without a work area are left out, got {left_out}"
    );
}

#[test]
fn c32_the_preselected_combination_of_every_pickable_laser_entry_is_a_valid_profile() {
    for (name, entry) in laser_entries() {
        if !is_pickable(&pick_state(&entry)) {
            continue;
        }
        let first: Vec<String> = entry
            .axes()
            .iter()
            .map(|a| a.choices[0].id.clone())
            .collect();
        let refs: Vec<&str> = first.iter().map(String::as_str).collect();
        let combo = entry
            .combination(&refs)
            .expect("the preselected choice is valid");
        assert!(
            profile_from(&combo).is_ok(),
            "{name}: the preselected combination must have a work area: {:?}",
            profile_from(&combo).err()
        );
    }
}

#[test]
fn c17_controller_keys_map_to_the_laser_output_formats_with_no_fallback() {
    assert!(
        output_format_of("grbl").is_some(),
        "grbl is a laser controller"
    );
    assert!(
        output_format_of("grblhal").is_some(),
        "grblhal is a laser controller"
    );
    // bkdk slice 4 (S4-C9): `fluidnc`, `marlin` and `smoothieware` are their own formats now, never GRBL.
    for (key, format) in [
        ("fluidnc", OutputFormat::FluidNc),
        ("marlin", OutputFormat::Marlin),
        ("smoothieware", OutputFormat::Smoothie),
    ] {
        assert_eq!(output_format_of(key), Some(format), "{key}");
        assert_ne!(output_format_of(key), Some(OutputFormat::Grbl), "{key}");
    }
    for key in [
        "redline",
        "buildbotics",
        "carbide-motion",
        "ruida",
        "ezcad",
        "mach3",
        "mach4",
        "linuxcnc",
        "masso",
        "duet",
        "uccnc",
        "grblm3",
        "grblstm",
        "generic",
        "",
        "unknown-controller",
    ] {
        assert!(
            output_format_of(key).is_none(),
            "{key:?} is not a laser controller the app knows (no fallback to GRBL)"
        );
    }
}

#[test]
fn c17_an_unsupported_laser_key_is_not_pickable() {
    let text = "schema = 1\nid = \"acme-r1\"\nname = \"Acme R1\"\nvendor = \"Acme\"\n\n[[sources]]\nid = \"manual\"\ntitle = \"Acme\"\nurl = \"https://example.com/m.pdf\"\n\n[machine]\nkind = { v = \"laser\", src = \"manual\", at = \"p. 1\" }\ncontroller = { v = \"ruida\", src = \"manual\", at = \"p. 1\" }\nwork_area = { v = [400, 400], src = \"manual\", at = \"p. 1\" }\n";
    let entry = parse("acme-r1.toml", text).unwrap();
    assert!(
        !is_pickable(&pick_state(&entry)),
        "ruida on a laser is not supported yet"
    );
}
