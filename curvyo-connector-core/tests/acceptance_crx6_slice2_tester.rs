//! Independent tester cases for `specs/crx6-connector-three-ways` slice 2, criteria 11, 16 and 17
//! below the wire: the pure rule `identity_change`, and the format of a file with and without the
//! mark.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::{ConnectorConfig, FIXED_REASON, identity_change};

fn config(json: &str) -> ConnectorConfig {
    serde_json::from_str(json).unwrap()
}

fn serial() -> ConnectorConfig {
    config(
        r#"{"format":10,"name":"Mill 1","fixed":true,"owner":"Marc","listen":"0.0.0.0:7447","controller":{"kind":"grbl-serial","port":"/dev/ttyUSB0","baud":250000,"spindle":true,"homing_timeout_s":300}}"#,
    )
}

fn tcp() -> ConnectorConfig {
    config(
        r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-tcp","host":"10.0.0.5","port":23}}"#,
    )
}

fn hpgl() -> ConnectorConfig {
    config(
        r#"{"format":10,"name":"Cutter","fixed":true,"controller":{"kind":"hpgl-serial","port":"/dev/ttyUSB1","baud":9600}}"#,
    )
}

/// Criterion 17 (and 11): every frozen field is named, every editable row is not.
#[test]
fn acceptance_crx6_slice2_tester_c17_identity_change_table() {
    let frozen: Vec<(&str, ConnectorConfig, ConnectorConfig, &str)> = vec![
        (
            "name",
            serial(),
            ConnectorConfig {
                name: "Other".into(),
                ..serial()
            },
            "name",
        ),
        (
            "serial port",
            serial(),
            config(
                r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-serial","port":"/dev/ttyUSB9","baud":250000,"spindle":true,"homing_timeout_s":300}}"#,
            ),
            "port",
        ),
        (
            "baud",
            serial(),
            config(
                r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-serial","port":"/dev/ttyUSB0","baud":115200,"spindle":true,"homing_timeout_s":300}}"#,
            ),
            "baud",
        ),
        (
            "laser or mill",
            serial(),
            config(
                r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-serial","port":"/dev/ttyUSB0","baud":250000,"homing_timeout_s":300}}"#,
            ),
            "spindle",
        ),
        ("controller kind", serial(), tcp(), "kind"),
        (
            "hpgl baud",
            hpgl(),
            config(
                r#"{"format":10,"name":"Cutter","fixed":true,"controller":{"kind":"hpgl-serial","port":"/dev/ttyUSB1","baud":19200}}"#,
            ),
            "baud",
        ),
        (
            "tcp host",
            tcp(),
            config(
                r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-tcp","host":"10.0.0.6","port":23}}"#,
            ),
            "host",
        ),
        (
            "tcp port",
            tcp(),
            config(
                r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-tcp","host":"10.0.0.5","port":24}}"#,
            ),
            "port",
        ),
    ];
    for (what, old, new, word) in frozen {
        let field = identity_change(&old, &new).unwrap_or_else(|| panic!("{what} not frozen"));
        assert!(field.contains(word), "{what}: {field}");
    }
    assert_eq!(FIXED_REASON, "fixed to this machine at the connector");

    // The editable rows never count.
    let old = serial();
    let mut rows = Vec::new();
    for edit in 0..7 {
        let mut new = old.clone();
        match edit {
            0 => new.require_home = !old.require_home,
            1 => new.log_level = curvyo_connector_core::LogLevel::Debug,
            2 => new.advertise = !old.advertise,
            3 => new.owner = Some("Someone".into()),
            4 => new.listen = None,
            5 => {
                new = config(
                    r#"{"format":10,"name":"Mill 1","fixed":true,"controller":{"kind":"grbl-serial","port":"/dev/ttyUSB0","baud":250000,"spindle":true,"homing_timeout_s":900}}"#,
                );
            }
            _ => new = old.clone(),
        }
        rows.push(identity_change(&old, &new));
    }
    assert_eq!(rows, vec![None; 7], "editable rows are not identity");
    assert_eq!(identity_change(&old, &old), None);
}

/// Criteria 16 and 17: a file without the mark keeps its format (1 to 9 load unchanged and need
/// no 10); the mark needs 10; a newer format is refused as written by a newer version.
#[test]
fn acceptance_crx6_slice2_tester_c16_formats() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let loaded = config(&text);
        loaded.validate().unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if loaded.fixed {
            assert_eq!(loaded.needed_format(), 10, "{name}");
        } else {
            seen += 1;
            assert!(loaded.needed_format() <= 9, "{name}");
            assert_eq!(
                loaded.clone().with_needed_format().format,
                loaded.format.max(loaded.needed_format()),
                "{name}"
            );
            assert!(!text.contains("fixed"), "{name}");
            assert!(
                !serde_json::to_string(&loaded).unwrap().contains("fixed"),
                "{name}"
            );
        }
    }
    assert!(seen >= 5);
    let mut newer = serial();
    newer.format = 11;
    let err = newer.validate().unwrap_err().to_string();
    assert!(err.contains("newer version"), "{err}");
    // The mark in a file that claims an old format still validates here (the writer lifts the
    // format), but its needed format is 10 so an older connector refuses it.
    let mut claim = serial();
    claim.format = 1;
    assert_eq!(claim.needed_format(), 10);
}
