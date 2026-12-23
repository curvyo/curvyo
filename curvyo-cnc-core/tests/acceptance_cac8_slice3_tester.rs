//! Tester's acceptance tests of spec `cac8` slice 3 in the CNC core: every pickable CNC combination
//! loads into a valid profile (criteria 30 and 32), the controller table has no fallback (MS14),
//! the pick states of the vendored CNC entries (criterion 17). Written from the specification and
//! ADR cac8 MS14 and MS15 before the implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use curvyo_cnc_core::{output_format_of, pick_state, profile_from};
use curvyo_connector_core::machine_db::{Entry, PickState, parse};

fn cnc_entries() -> Vec<(String, Entry)> {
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
            .any(|l| l.trim_start().starts_with("kind") && l.contains("v = \"cnc\""))
        {
            out.push((name.clone(), parse(&name, &text).expect("parses")));
        }
    }
    out
}

#[test]
fn c17_the_cnc_family_has_16_pickable_5_unsupported_and_10_placeholders() {
    let entries = cnc_entries();
    assert_eq!(entries.len(), 31, "31 CNC entries in the copy");
    let count =
        |want: fn(&PickState) -> bool| entries.iter().filter(|(_, e)| want(&pick_state(e))).count();
    assert_eq!(count(|s| matches!(s, PickState::Pickable)), 16);
    assert_eq!(count(|s| matches!(s, PickState::NotSupported(_))), 5);
    assert_eq!(count(|s| matches!(s, PickState::NotDescribed)), 10);
}

#[test]
fn c30_c32_every_pickable_cnc_combination_loads_into_a_valid_profile() {
    let mut combos = 0;
    for (name, entry) in cnc_entries() {
        if !matches!(pick_state(&entry), PickState::Pickable) {
            continue;
        }
        for combo in entry.combinations() {
            let profile = profile_from(&combo);
            assert!(profile.is_ok(), "{name}: {:?}", profile.err());
            combos += 1;
        }
    }
    assert!(combos >= 16, "got {combos}");
}

#[test]
fn c17_cnc_controller_keys_map_with_no_fallback() {
    for key in [
        "grbl",
        "grblhal",
        "mach3",
        "mach4",
        "linuxcnc",
        "masso",
        "smoothieware",
    ] {
        assert!(
            output_format_of(key).is_some(),
            "{key} is a CNC controller the app knows"
        );
    }
    for key in [
        "duet",
        "uccnc",
        "grblm3",
        "grblstm",
        "generic",
        "redline",
        "buildbotics",
        "carbide-motion",
        "fluidnc",
        "marlin",
        "ruida",
        "ezcad",
        "",
        "unknown-controller",
    ] {
        assert!(
            output_format_of(key).is_none(),
            "{key:?} is not mapped: not supported yet, never silently GRBL"
        );
    }
}
