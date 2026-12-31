//! `specs/3q0n` slice 10c: `curvyoctl settings` on a Duet acts on `duet:` keys with the same rules
//! and the diff of `config.g` before the write. The connector's controller is `duet-http` with a
//! `config.g` in a temp directory; no Duet listens (the settings stand without it).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Computer, computer, connector};

const CONFIG_G: &str =
    "M92 X80.00 Y80.00 Z400.00 ; steps\nM203 X6000 Y6000 Z600*12\nM208 X0 Y0 Z0 S1\n";

const OUT_OF_RANGE: &str = "M92 X0 Y80.00 Z400.00\nM208 X0 Y0 Z0 S1\n";

fn rig() -> (common::Connector, Computer, std::path::PathBuf) {
    rig_with(CONFIG_G)
}

fn rig_with(text: &str) -> (common::Connector, Computer, std::path::PathBuf) {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let config = marc.home.path().join("config.g");
    std::fs::write(&config, text).unwrap();
    std::fs::write(
        &marc.config,
        format!(
            "format = 9\nname = \"router\"\nowner = \"Marc\"\n\n[controller]\nkind = \"duet-http\"\nhost = \"127.0.0.1\"\nport = 1\nconfig_g = {:?}\n",
            config.to_str().unwrap()
        ),
    )
    .unwrap();
    marc.setup(&connector);
    (connector, marc, config)
}

#[test]
fn s10c_c08_get_prints_the_rows_and_export_writes_config_g_itself() {
    let (_connector, mut marc, _config) = rig();
    let all = marc.ok(&["settings", "get"]);
    assert!(all.contains("duet:M92.X=80.00\n"), "{all}");
    assert!(all.contains("duet:M208S1.Z=0\n"), "{all}");
    assert_eq!(
        marc.ok(&["settings", "get", "duet:M92.Y"]),
        "duet:M92.Y=80.00\n"
    );
    let out = marc.home.path().join("copy.g");
    marc.ok(&["settings", "export", "-f", out.to_str().unwrap()]);
    assert_eq!(std::fs::read_to_string(out).unwrap(), CONFIG_G);
}

#[test]
fn s10c_c08_set_without_yes_prints_the_diff_and_with_yes_writes_after_a_backup() {
    let (connector, mut marc, config) = rig();
    let shown = marc.ok(&["settings", "set", "duet:M92.X=90"]);
    assert!(
        shown.contains("-M92 X80.00 Y80.00 Z400.00 ; steps\n+M92 X90 Y80.00 Z400.00 ; steps\n"),
        "{shown}"
    );
    assert!(
        shown.contains("Not written. Add --yes to write it."),
        "{shown}"
    );
    assert_eq!(std::fs::read_to_string(&config).unwrap(), CONFIG_G);
    assert!(!curvyo_connector_io::machine_dir::path_of(connector.dir.path(), "backups").exists());
    let done = marc.ok(&["settings", "set", "duet:M92.X=90", "--yes"]);
    assert!(done.contains("duet:M92.X: written"), "{done}");
    assert_eq!(
        std::fs::read_to_string(&config).unwrap(),
        CONFIG_G.replace("X80.00", "X90")
    );
    let backups: Vec<_> = std::fs::read_dir(curvyo_connector_io::machine_dir::path_of(
        connector.dir.path(),
        "backups",
    ))
    .unwrap()
    .collect();
    assert_eq!(backups.len(), 1);
    // The checksum line is held: refused in words, nothing written.
    let ran = marc.run(&["settings", "set", "duet:M203.X=100", "--yes"]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(
        format!("{}{}", ran.out, ran.err).contains("checksum"),
        "{ran:?}"
    );
    // A value outside the range is refused with the editor's words.
    let ran = marc.run(&["settings", "set", "duet:M92.X=0", "--yes"]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(ran.out.contains("refused, More than 0"), "{}", ran.out);
}

/// A value outside the catalogue's range that `config.g` already holds fails no write that keeps
/// it: `export` then `import` of the same text, and `set` of the same value, exit 0 and write
/// nothing.
#[test]
fn s10c_c08_an_unchanged_row_outside_the_range_is_never_checked() {
    let (connector, mut marc, file) = rig_with(OUT_OF_RANGE);
    let copy = marc.home.path().join("copy");
    let path = copy.to_str().unwrap();
    marc.ok(&["settings", "export", "-f", path]);
    marc.ok(&["settings", "import", "-f", path, "--yes"]);
    marc.ok(&["settings", "set", "duet:M92.X=0", "--yes"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OUT_OF_RANGE);
    assert!(!curvyo_connector_io::machine_dir::path_of(connector.dir.path(), "backups").exists());
}
