//! `specs/0177` criteria 2, 29, 49, 53, 54, MM6: the app edits the file of a connector that does
//! not run as the running one would.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::Path;

use common::service::fake_config;
use curvyo_connector_core::{
    ConfigEdit, ConnectorConfig, ConnectorMachine, ErrorCode, LockEntry, MachineFields, MachineId,
    log_chain::entries,
};
use curvyo_connector_io::config_file::{self, CONFIG_FILE};
use curvyo_connector_io::local_setup::{Edited, LocalSetupError, edit_config, update_config};
use curvyo_connector_io::ports::Devices;
use curvyo_connector_io::state_dir::{self, StateDirError};

fn named(name: &str) -> ConnectorMachine {
    ConnectorMachine {
        name: name.into(),
        ..fake_config(20).machines.remove(0)
    }
}

/// A directory with two machines, Laser and Router, that ran once.
fn stopped() -> (tempfile::TempDir, ConnectorConfig) {
    let dir = tempfile::tempdir().unwrap();
    let mut config = fake_config(20);
    config.machines = vec![named("Laser"), named("Router")];
    config_file::store(dir.path(), &config).unwrap();
    let add = [ConfigEdit::Add {
        machine: named("Spare"),
    }];
    let made = edit(dir.path(), &add).unwrap();
    let id = made.machines[2].id.unwrap();
    let config = edit(dir.path(), &[ConfigEdit::Remove { id }]).unwrap();
    std::fs::remove_file(dir.path().join("admin.log")).unwrap();
    (dir, config)
}

fn edit(dir: &Path, edits: &[ConfigEdit]) -> Result<ConnectorConfig, LocalSetupError> {
    edited(dir, edits).map(|done| done.config)
}

fn edited(dir: &Path, edits: &[ConfigEdit]) -> Result<Edited, LocalSetupError> {
    edit_config(dir, &Devices::default(), "marc-laptop", |_| edits.to_vec())
}

#[track_caller]
fn refused(dir: &Path, edits: &[ConfigEdit]) -> (ErrorCode, String) {
    let before = std::fs::read(dir.join(CONFIG_FILE)).unwrap();
    let answer = edit(dir, edits);
    let Err(LocalSetupError::Refused { code, text }) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(std::fs::read(dir.join(CONFIG_FILE)).unwrap(), before);
    (code, text)
}

/// `client`, event, name and detail of each line of `admin.log`.
fn told(dir: &Path) -> Vec<[String; 4]> {
    entries(&std::fs::read_to_string(dir.join("admin.log")).unwrap_or_default())
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            [f[2], f[1], f[3], f[4]].map(str::to_owned)
        })
        .collect()
}

#[test]
fn c53_a_stopped_connectors_list_is_edited_in_its_file_with_one_line_each() {
    let (dir, config) = stopped();
    let ids: Vec<MachineId> = config.machines.iter().map(|m| m.id.unwrap()).collect();
    let rename = ConfigEdit::Rename {
        id: ids[1],
        from: "Router".into(),
        to: "Mill".into(),
    };
    edit(dir.path(), &[rename]).unwrap();
    let mut machine = named("Plotter");
    machine.id = Some(ids[0]);
    let made = edit(dir.path(), &[ConfigEdit::Add { machine }]).unwrap();
    let new = made.machines[2].id.unwrap();
    assert!(!ids.contains(&new), "the id is this computer's to give");
    let after = edit(dir.path(), &[ConfigEdit::Remove { id: ids[1] }]).unwrap();

    assert_eq!(config_file::load(dir.path()).unwrap(), Some(after.clone()));
    assert_eq!(after.machines[0], config.machines[0]);
    let line = |event: &str, name: &str, detail: String| {
        ["marc-laptop", event, name, &detail].map(str::to_owned)
    };
    assert_eq!(
        told(dir.path()),
        [
            line(
                "machine-renamed",
                "Mill",
                format!("{} was Router local file", ids[1])
            ),
            line("machine-added", "Plotter", format!("{new} local file")),
            line("machine-removed", "Mill", format!("{} local file", ids[1])),
        ]
    );
    let folder = |of: &str| dir.path().join(of).join(ids[1].to_string()).exists();
    assert!(folder("removed") && !folder("machines"));
}

#[test]
fn c29_54_what_the_running_connector_refuses_the_file_refuses_too() {
    let (dir, mut config) = stopped();
    let (laser, router) = (config.machines[0].clone(), config.machines[1].clone());
    let (id_a, id_b) = (laser.id.unwrap(), router.id.unwrap());

    let jobs = dir.path().join(format!("machines/{id_b}/jobs"));
    std::fs::create_dir_all(&jobs).unwrap();
    let list = include_str!("fixtures/jobs/list_interrupted.json");
    std::fs::write(jobs.join("list.json"), list).unwrap();
    let (code, text) = refused(dir.path(), &[ConfigEdit::Remove { id: id_b }]);
    assert_eq!(code, ErrorCode::WrongState);
    assert_eq!(text, "Router: Jobs are waiting on this machine.");

    let from = MachineFields {
        require_home: true,
        ..MachineFields::of(&laser)
    };
    let to = from.clone();
    let set = ConfigEdit::Set { id: id_a, from, to };
    assert_eq!(refused(dir.path(), &[set]).0, ErrorCode::ConfigChanged);

    config.machines[0].fixed = true;
    config_file::store(dir.path(), &config).unwrap();
    let (code, text) = refused(dir.path(), &[ConfigEdit::Remove { id: id_a }]);
    assert_eq!(code, ErrorCode::InvalidConfig);
    assert!(text.contains("fixed to this machine at the connector"));
    assert_eq!(told(dir.path()), Vec::<[String; 4]>::new());
}

/// The file is written, so the removal goes on to its end and only the log is told as missing.
#[test]
fn c53_a_log_that_cannot_be_written_does_not_stop_a_removal_half_way() {
    let (dir, config) = stopped();
    let id = config.machines[1].id.unwrap();
    std::fs::create_dir(dir.path().join("admin.log")).unwrap();
    let done = edited(dir.path(), &[ConfigEdit::Remove { id }]).unwrap();
    assert!(done.log_failure.is_some());
    assert_eq!(done.config.machines.len(), 1);
    assert_eq!(config_file::load(dir.path()).unwrap(), Some(done.config));
    let folder = |of: &str| dir.path().join(of).join(id.to_string()).exists();
    assert!(folder("removed") && !folder("machines"));
}

/// The running connector refuses an app both, so its file does too.
#[test]
fn c54_a_machine_added_to_the_file_comes_without_a_mark_or_a_lock() {
    let (dir, _) = stopped();
    let mut fixed = named("Mill");
    fixed.fixed = true;
    let add = [ConfigEdit::Add { machine: fixed }];
    assert_eq!(refused(dir.path(), &add).0, ErrorCode::LockedAtConnector);
    let mut locked = named("Mill");
    locked
        .locks
        .insert("$110".parse().unwrap(), LockEntry::default());
    let add = [ConfigEdit::Add { machine: locked }];
    assert_eq!(refused(dir.path(), &add).0, ErrorCode::LockedAtConnector);
}

#[test]
fn c2_49_no_change_keeps_the_bytes_and_a_held_lock_refuses() {
    let (dir, config) = stopped();
    let file = dir.path().join(CONFIG_FILE);
    let text = format!("# kept\n{}", std::fs::read_to_string(&file).unwrap());
    std::fs::write(&file, &text).unwrap();
    let laser = &config.machines[0];
    let (from, to) = (MachineFields::of(laser), MachineFields::of(laser));
    let id = laser.id.unwrap();
    let left_by_a_crash = dir.path().join("running.json");
    std::fs::write(&left_by_a_crash, "{}").unwrap();
    edit(dir.path(), &[ConfigEdit::Set { id, from, to }]).unwrap();
    assert!(!left_by_a_crash.exists());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    assert_eq!(told(dir.path()), Vec::<[String; 4]>::new());

    let mut one = config.clone();
    one.machines.truncate(1);
    config_file::store(dir.path(), &one).unwrap();
    let text = format!("# kept\n{}", std::fs::read_to_string(&file).unwrap());
    std::fs::write(&file, &text).unwrap();
    update_config(dir.path(), Option::unwrap).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);

    let _held = state_dir::lock(dir.path()).unwrap();
    let refused = edit(dir.path(), &[ConfigEdit::Remove { id }]);
    assert!(
        matches!(
            refused,
            Err(LocalSetupError::State(StateDirError::Locked(_)))
        ),
        "{refused:?}"
    );
}
