//! `specs/3q0n` slice 10a, S10a-C10: `curvyoctl settings` on a `LinuxCNC` machine acts on INI keys
//! with the same rules and the diff before the write. The connector's controller is
//! `linuxcnc-rsh` with an INI file in a temp directory; no `linuxcncrsh` listens (the settings
//! stand without it).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{Computer, computer, connector};

const OUT_OF_RANGE: &str = "[AXIS_X]\nMAX_VELOCITY = 0\nMIN_LIMIT = -1\n";

const INI: &str = "[TRAJ]\nMAX_LINEAR_VELOCITY = 50\nCOORDINATES = X Y\n\n[AXIS_X]\nMAX_VELOCITY = 30\nMIN_LIMIT = -1\n";

fn rig() -> (common::Connector, Computer, std::path::PathBuf) {
    rig_with(INI)
}

fn rig_with(text: &str) -> (common::Connector, Computer, std::path::PathBuf) {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let ini = marc.home.path().join("mill.ini");
    std::fs::write(&ini, text).unwrap();
    std::fs::write(
        &marc.config,
        format!(
            "format = 8\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"linuxcnc-rsh\"\nport = 1\nini = {:?}\n",
            ini.to_str().unwrap()
        ),
    )
    .unwrap();
    marc.setup(&connector);
    (connector, marc, ini)
}

#[test]
fn s10a_c10_get_prints_the_ini_rows_and_export_writes_the_ini_text() {
    let (_connector, mut marc, _ini) = rig();
    assert_eq!(
        marc.ok(&["settings", "get"]),
        "ini:AXIS_X.MAX_VELOCITY=30\nini:AXIS_X.MIN_LIMIT=-1\nini:TRAJ.COORDINATES=X Y\nini:TRAJ.MAX_LINEAR_VELOCITY=50\n"
    );
    assert_eq!(
        marc.ok(&["settings", "get", "ini:AXIS_X.MAX_VELOCITY"]),
        "ini:AXIS_X.MAX_VELOCITY=30\n"
    );
    let out = marc.home.path().join("copy.ini");
    marc.ok(&["settings", "export", "-f", out.to_str().unwrap()]);
    assert_eq!(std::fs::read_to_string(out).unwrap(), INI);
}

#[test]
fn s10a_c10_set_without_yes_only_prints_the_diff_and_with_yes_writes_after_a_backup() {
    let (connector, mut marc, ini) = rig();
    let shown = marc.ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=35"]);
    assert!(
        shown.contains("-MAX_VELOCITY = 30\n+MAX_VELOCITY = 35\n"),
        "{shown}"
    );
    assert!(
        shown.contains("Not written. Add --yes to write it."),
        "{shown}"
    );
    assert_eq!(std::fs::read_to_string(&ini).unwrap(), INI);
    assert!(!curvyo_connector_io::machine_dir::path_of(connector.dir.path(), "backups").exists());
    let done = marc.ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=35", "--yes"]);
    assert!(done.contains("ini:AXIS_X.MAX_VELOCITY: written"), "{done}");
    assert_eq!(
        std::fs::read_to_string(&ini).unwrap(),
        INI.replace("MAX_VELOCITY = 30", "MAX_VELOCITY = 35")
    );
    let backups: Vec<_> = std::fs::read_dir(curvyo_connector_io::machine_dir::path_of(
        connector.dir.path(),
        "backups",
    ))
    .unwrap()
    .collect();
    assert_eq!(backups.len(), 1);
    let log = std::fs::read_to_string(connector.dir.path().join("admin.log")).unwrap();
    assert!(
        log.contains("ini:AXIS_X.MAX_VELOCITY") && log.contains("30 -> 35"),
        "{log}"
    );
    // A value outside the range is refused with the editor's words, nothing is written.
    let ran = marc.run(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=0", "--yes"]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(ran.out.contains("refused, More than 0"), "{}", ran.out);
}

#[test]
fn s10a_c10_import_and_diff_take_an_ini_and_change_only_the_keys_it_shares() {
    let (_connector, mut marc, ini) = rig();
    let wanted = marc.home.path().join("wanted.ini");
    std::fs::write(
        &wanted,
        "[AXIS_X]\nMAX_VELOCITY = 40\nOTHER = 1\n[TRAJ]\nCOORDINATES = X Y Z\n",
    )
    .unwrap();
    let path = wanted.to_str().unwrap();
    let shown = marc.ok(&["settings", "diff", "-f", path]);
    assert!(shown.contains("+MAX_VELOCITY = 40"), "{shown}");
    assert!(
        shown.contains("ini:TRAJ.COORDINATES: not changed"),
        "{shown}"
    );
    assert_eq!(
        std::fs::read_to_string(&ini).unwrap(),
        INI,
        "diff writes nothing"
    );
    let printed = marc.ok(&["settings", "import", "-f", path]);
    assert!(printed.contains("Not written"), "{printed}");
    assert_eq!(std::fs::read_to_string(&ini).unwrap(), INI);
    let ran = marc.run(&["settings", "import", "-f", path, "--yes"]);
    assert_eq!(
        ran.code, 1,
        "a skipped text key is not every setting written? {ran:?}"
    );
}

/// A value outside the catalogue's range that the INI already holds fails no write that keeps
/// it: `export` then `import` of the same text, and `set` of the same value, exit 0 and write
/// nothing.
#[test]
fn s10a_c10_an_unchanged_row_outside_the_range_is_never_checked() {
    let (connector, mut marc, file) = rig_with(OUT_OF_RANGE);
    let copy = marc.home.path().join("copy");
    let path = copy.to_str().unwrap();
    marc.ok(&["settings", "export", "-f", path]);
    marc.ok(&["settings", "import", "-f", path, "--yes"]);
    marc.ok(&["settings", "set", "ini:AXIS_X.MAX_VELOCITY=0", "--yes"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OUT_OF_RANGE);
    assert!(!curvyo_connector_io::machine_dir::path_of(connector.dir.path(), "backups").exists());
}
