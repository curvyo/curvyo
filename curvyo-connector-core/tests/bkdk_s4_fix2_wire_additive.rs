//! S4-C15 (fix round 2): the formats the slice must leave alone, `connector.toml` at 11 and the machine config at 2, and
//! the three new dialect keys as plain values of the existing list. No message and no field is added by this slice.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::CONFIG_FORMAT;
use curvyo_connector_core::canonical::{Family, dialect_keys};

#[test]
fn the_connector_config_stays_at_format_11() {
    assert_eq!(CONFIG_FORMAT, 11);
}

#[test]
fn the_machine_config_stays_at_format_2() {
    assert_eq!(machine_formats_core::gcode::FORMAT_NEWEST, 2);
}

#[test]
fn the_new_keys_are_values_of_the_existing_list() {
    assert!(
        dialect_keys(Family::Smoothie)
            .iter()
            .any(|k| k == "laser-smoothie")
    );
    assert!(
        !dialect_keys(Family::Grbl)
            .iter()
            .any(|k| k == "laser-marlin")
    );
    assert!(
        !dialect_keys(Family::Smoothie)
            .iter()
            .any(|k| k == "laser-marlin")
    );
}
