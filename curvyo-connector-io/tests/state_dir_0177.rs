//! `specs/0177` MM3, MM10: the state folder of a connector before the machine list moves into
//! `machines/<id>/` once, and the id found there stays.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use curvyo_connector_io::config_file;
use curvyo_connector_io::machine_dir::{self, Kept, MACHINE_FILE, MachineDir};
use curvyo_connector_io::state_dir;

const MOVED: [&str; 6] = [
    "jobs/list.json",
    "jobs.log",
    "service.json",
    "machine-config.json",
    "tool-table.json",
    "backups/Mill/config-20261220T100000Z",
];

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/state_v11")
}

/// One start: the file is read and the machine's folder claimed.
fn start(dir: &Path) -> (MachineDir, bool) {
    let Some(mut config) = config_file::load(dir).unwrap() else {
        return (machine_dir::claim(dir).unwrap(), false);
    };
    let (mut folders, unwritten) = machine_dir::claim_all(dir, &mut config).unwrap();
    assert_eq!(folders.len(), 1);
    (folders.remove(0), unwritten)
}

#[test]
fn old_state_moves_and_id_is_stable() {
    let state = tempfile::tempdir().unwrap();
    copy(&fixture(), state.path());
    let (first, unwritten) = start(state.path());
    assert!(!unwritten, "an old file is not rewritten");
    for name in MOVED {
        assert!(!state.path().join(name).exists(), "{name}");
        assert_eq!(
            std::fs::read(first.path.join(name)).unwrap(),
            std::fs::read(fixture().join(name)).unwrap(),
            "{name}"
        );
    }
    let said = first.file().unwrap();
    assert_eq!((said.name.as_str(), said.kind.as_str()), ("Mill", "fake"));
    assert_eq!(
        std::fs::read(state.path().join("connector.toml")).unwrap(),
        std::fs::read(fixture().join("connector.toml")).unwrap()
    );
    assert_eq!(start(state.path()).0, first);
}

#[test]
fn a_list_entry_without_an_id_gets_one_that_is_written() {
    let state = tempfile::tempdir().unwrap();
    let text = "format = 12\nname = \"a\"\n\n[[machines]]\nname = \"Mill\"\n\n[machines.controller]\nkind = \"fake\"\n";
    std::fs::write(state.path().join("connector.toml"), text).unwrap();
    let mut config = config_file::load(state.path()).unwrap().unwrap();
    let (folders, unwritten) = machine_dir::claim_all(state.path(), &mut config).unwrap();
    let folder = folders[0].clone();
    assert!(unwritten);
    assert_eq!(config.machines[0].id, Some(folder.id));
    // Not written yet: the folder of that name is found again.
    assert_eq!(start(state.path()).0, folder);
}

#[test]
fn a_reset_keeps_the_records_and_hands_them_on() {
    let state = tempfile::tempdir().unwrap();
    copy(&fixture(), state.path());
    let (old, _) = start(state.path());
    state_dir::reset(state.path()).unwrap();
    let mut left: Vec<String> = std::fs::read_dir(&old.path)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(
        left,
        ["machine-config.json", MACHINE_FILE, "tool-table.json"]
    );
    assert_eq!(old.file().unwrap().kept, Some(Kept::Sole));
    let (new, _) = start(state.path());
    assert_ne!(new.id, old.id);
    assert!(!old.path.exists());
    assert!(new.path.join("machine-config.json").exists());
    assert!(new.path.join("tool-table.json").exists());
}

/// A start in maintenance mode took the records; the local setup after it writes no id.
#[test]
fn records_taken_before_the_setup_stay_with_the_machine() {
    let state = tempfile::tempdir().unwrap();
    copy(&fixture(), state.path());
    start(state.path());
    state_dir::reset(state.path()).unwrap();
    let (waiting, _) = start(state.path());
    let text = "format = 12\nname = \"a\"\n\n[[machines]]\nname = \"Router\"\n\n[machines.controller]\nkind = \"fake\"\n";
    std::fs::write(state.path().join("connector.toml"), text).unwrap();
    let (set_up, _) = start(state.path());
    assert_eq!(set_up, waiting);
    assert!(set_up.path.join("tool-table.json").exists());
}
