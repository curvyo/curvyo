//! Guard of the connector's controller kinds (ADR g7d3, `docs/guides/adding-a-machine-type.md`
//! axis E1): every kind of `ControllerConfig` has a config fixture that reads and validates, and
//! only `controllers.rs` maps a kind to its controller.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::Path;

use curvyo_connector_core::ControllerConfig;
use curvyo_connector_io::config_file::parse;

/// The fixture stem of a kind: its key with `_` for `-`; the older names are shorter.
fn stem(kind: &str) -> String {
    match kind {
        "grbl-serial" => "grbl".to_owned(),
        other => other.replace('-', "_"),
    }
}

#[test]
fn g_e_every_controller_kind_has_a_config_fixture() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    for (i, kind) in ControllerConfig::KINDS.iter().enumerate() {
        assert_eq!(
            ControllerConfig::KINDS
                .iter()
                .filter(|k| *k == kind)
                .count(),
            1,
            "{kind} is listed twice (position {i})"
        );
        let file = dir.join(format!("connector_{}.toml", stem(kind)));
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|_| panic!("{kind} has no fixture {}", file.display()));
        let config = parse(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert_eq!(
            config.machines[0].controller.kind(),
            *kind,
            "{}",
            file.display()
        );
    }
}

#[test]
fn g_e_only_controllers_rs_maps_a_kind_to_its_controller() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![src.clone()];
    let mut found = Vec::new();
    while let Some(dir) = files.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("controllers.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let production = text.split("#[cfg(test)]").next().unwrap_or("");
            for line in production
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
            {
                if ["GrblSerial", "GrblTcp", "HpglSerial", "GpglUsb"]
                    .iter()
                    .any(|k| line.contains(k))
                {
                    found.push(format!("{}: {line}", path.display()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a kind is named outside controllers.rs: {found:#?}"
    );
}
