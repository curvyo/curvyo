//! Slice 10a at the connector: `LinuxCNC` as a controller kind with its settings in an INI file
//! (ADR rgmg). The hub is driven directly with a controller on a temp directory; the file system
//! failing step by step is a double of the `FileSystem` trait. The live interface of
//! `linuxcncrsh` is unverified (S10a-C11 and the live half of C8 are `[sim #57]`: not covered:
//! simulator not integrated); here only our own parsing against recorded replies is tested.
#![allow(clippy::unwrap_used)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use curvyo_connector_core::facts::Fact;
use curvyo_connector_core::ini::{FileHash, IniDoc};
use curvyo_connector_core::{
    ClientKind, ErrorCode, Message, Peer, Role, SettingKey, SettingWrite, WriteOutcome, WriteValue,
    admit,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubSettings, LinuxcncSettings, Origin, ReadStart, TcpSettings,
    WriteStart,
};
use curvyo_connector_io::linuxcnc::status::Facts;
use curvyo_connector_io::settings_file::{FileSystem, IniStore, RealFs, hash_of};

const INI: &str = "# mill\n[TRAJ]\nMAX_LINEAR_VELOCITY = 50\nLINEAR_UNITS = mm\n\n[AXIS_X]\nMAX_VELOCITY = 30\nMIN_LIMIT = -1\n\n[HAL]\nHALFILE = a.hal\nHALFILE = b.hal\n";

fn key(text: &str) -> SettingKey {
    text.parse().unwrap()
}

fn row(k: &str, v: &str) -> SettingWrite {
    SettingWrite {
        key: key(k),
        value: WriteValue::new(v).unwrap(),
        base: None,
    }
}

struct Rig {
    dir: tempfile::TempDir,
    ini: PathBuf,
    hub: Hub,
}

fn rig(ini: Option<&str>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mill.ini");
    if let Some(text) = ini {
        std::fs::write(&path, text).unwrap();
    }
    let identity = curvyo_connector_io::identity::load_or_create(dir.path()).unwrap();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Linuxcnc(LinuxcncSettings {
                tcp: TcpSettings {
                    host: "127.0.0.1".into(),
                    port: 5007,
                    spindle: true,
                    timing: Timing::default(),
                },
                ini: ini.map(|_| path.clone()),
            }),
            require_local_start: false,
            connector_name: "Test mill".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    Rig {
        dir,
        ini: path,
        hub,
    }
}

fn read(rig: &Rig) -> Message {
    match rig.hub.read_settings(Instant::now()) {
        ReadStart::Answer(m) => *m,
        ReadStart::Wait(rx) => rx.try_recv().unwrap(),
    }
}

fn write(rig: &Rig, rows: Vec<SettingWrite>, base: Option<FileHash>) -> Message {
    match rig
        .hub
        .write_settings(rows, None, base, "Laptop", Instant::now())
    {
        WriteStart::Answer(m) => *m,
        WriteStart::Wait(rx) => rx.try_recv().unwrap(),
    }
}

fn hash_of_file(path: &Path) -> FileHash {
    hash_of(&std::fs::read(path).unwrap())
}

fn results(m: &Message) -> Vec<(String, WriteOutcome)> {
    let Message::SettingsWritten { results, .. } = m else {
        panic!("{m:?}");
    };
    results
        .iter()
        .map(|r| (r.key.to_string(), r.outcome.clone()))
        .collect()
}

fn admin_lines(rig: &Rig) -> Vec<String> {
    std::fs::read_to_string(rig.dir.path().join("admin.log"))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("setting"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn s10a_c01_the_live_kind_is_its_own_value_and_the_export_dialect_has_no_connection() {
    use curvyo_connector_core::ControllerConfig;
    assert!(ControllerConfig::KINDS.contains(&"linuxcnc-rsh"));
    let kind = ControllerConfig::LinuxcncRsh {
        host: "127.0.0.1".into(),
        port: 5007,
        ini: None,
    };
    assert_eq!(kind.kind(), "linuxcnc-rsh");
    // The export dialect of t049 stays an export dialect: its kind name is no connector kind.
    assert!(!ControllerConfig::KINDS.contains(&"linuxcnc"));
}

#[test]
fn s10a_c04_a_read_shows_the_rows_and_the_file_and_changes_nothing_on_disk() {
    let rig = rig(Some(INI));
    let before = std::fs::read(&rig.ini).unwrap();
    let Message::SettingsRead {
        table,
        file,
        source,
        cause,
        ..
    } = read(&rig)
    else {
        panic!("not a read")
    };
    assert_eq!(source, curvyo_connector_core::SettingsSource::LinuxcncIni);
    assert!(cause.is_none());
    let file = file.unwrap();
    assert_eq!(file.text, INI);
    assert_eq!(file.hash, hash_of(&before));
    assert_eq!(
        table.get(&key("ini:AXIS_X.MAX_VELOCITY")).unwrap().as_str(),
        "30"
    );
    // Zero bytes to the host until Confirm: the file is as it was, there is no backup.
    assert_eq!(std::fs::read(&rig.ini).unwrap(), before);
    assert!(!curvyo_connector_io::machine_dir::path_of(rig.dir.path(), "backups").exists());
    assert_eq!(admin_lines(&rig), Vec::<String>::new());
}

#[test]
fn s10a_c05_confirm_keeps_a_verified_backup_then_replaces_the_file_atomically() {
    let rig = rig(Some(INI));
    let base = hash_of_file(&rig.ini);
    let answer = write(&rig, vec![row("ini:AXIS_X.MAX_VELOCITY", "35")], Some(base));
    assert_eq!(
        results(&answer),
        [("ini:AXIS_X.MAX_VELOCITY".to_owned(), WriteOutcome::Written)]
    );
    let now = std::fs::read_to_string(&rig.ini).unwrap();
    assert_eq!(now, INI.replace("MAX_VELOCITY = 30", "MAX_VELOCITY = 35"));
    let backups: Vec<_> = std::fs::read_dir(curvyo_connector_io::machine_dir::path_of(
        rig.dir.path(),
        "backups",
    ))
    .unwrap()
    .map(|e| e.unwrap().path())
    .collect();
    assert_eq!(backups.len(), 1);
    let name = backups[0]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        name.starts_with("mill.ini.") && name.ends_with("Z.bak"),
        "{name}"
    );
    assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), INI);
    // No temporary file is left beside the INI.
    assert!(!rig.dir.path().join("mill.ini.curvyo-tmp").exists());
    let Message::SettingsWritten { file, table, .. } = answer else {
        panic!()
    };
    assert_eq!(file.unwrap().text, now);
    assert_eq!(
        table.get(&key("ini:AXIS_X.MAX_VELOCITY")).unwrap().as_str(),
        "35"
    );
}

#[test]
fn s10a_c05_a_file_changed_since_the_read_is_refused_and_nothing_is_written() {
    let rig = rig(Some(INI));
    let base = hash_of_file(&rig.ini);
    let other = INI.replace("MIN_LIMIT = -1", "MIN_LIMIT = -2");
    std::fs::write(&rig.ini, &other).unwrap();
    let answer = write(&rig, vec![row("ini:AXIS_X.MAX_VELOCITY", "35")], Some(base));
    assert_eq!(
        results(&answer),
        [("ini:AXIS_X.MAX_VELOCITY".to_owned(), WriteOutcome::Changed)]
    );
    let Message::SettingsWritten { file, .. } = answer else {
        panic!()
    };
    assert_eq!(file.unwrap().text, other, "the new text is shown");
    assert_eq!(std::fs::read_to_string(&rig.ini).unwrap(), other);
    assert!(!curvyo_connector_io::machine_dir::path_of(rig.dir.path(), "backups").exists());
}

/// A file system that fails one named step, or reads a backup back wrong.
#[derive(Clone)]
struct Failing {
    fail: &'static str,
    log: Arc<Mutex<Vec<String>>>,
}

impl Failing {
    fn step(&self, name: &str) -> io::Result<()> {
        self.log.lock().unwrap().push(name.to_owned());
        if self.fail == name {
            Err(io::Error::other(format!("{name} failed")))
        } else {
            Ok(())
        }
    }
}

impl FileSystem for Failing {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let is_backup = path.extension().is_some_and(|e| e == "bak");
        self.step(if is_backup { "read_backup" } else { "read" })?;
        let mut bytes = RealFs.read(path)?;
        if is_backup && self.fail == "corrupt_backup" {
            bytes.push(b'x');
        }
        Ok(bytes)
    }
    fn is_symlink(&self, path: &Path) -> io::Result<bool> {
        RealFs.is_symlink(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.step("create_dir")?;
        RealFs.create_dir_all(path)
    }
    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let is_backup = path.extension().is_some_and(|e| e == "bak");
        self.step(if is_backup {
            "write_backup"
        } else {
            "write_temp"
        })?;
        RealFs.write_new(path, bytes)
    }
    fn copy_mode(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.step("copy_mode")?;
        RealFs.copy_mode(from, to)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.step("rename")?;
        RealFs.rename(from, to)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        RealFs.sync_dir(dir)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        RealFs.remove(path)
    }
}

#[test]
fn s10a_c05_a_failure_at_any_step_leaves_the_original_untouched() {
    for step in [
        "read",
        "create_dir",
        "write_backup",
        "read_backup",
        "corrupt_backup",
        "write_temp",
        "copy_mode",
        "rename",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let ini = dir.path().join("mill.ini");
        std::fs::write(&ini, INI).unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let store = IniStore::new(
            Box::new(Failing {
                fail: step,
                log: Arc::clone(&log),
            }),
            ini.clone(),
            curvyo_connector_io::machine_dir::path_of(dir.path(), "backups"),
        );
        let result = store.write(
            &[row("ini:AXIS_X.MAX_VELOCITY", "35")],
            None,
            "20261215T100000Z",
        );
        assert!(result.is_err(), "{step}");
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), INI, "{step}");
        let log = log.lock().unwrap().clone();
        let before_backup = matches!(step, "read" | "create_dir" | "write_backup");
        if before_backup {
            assert!(!log.contains(&"write_temp".to_owned()), "{step}: {log:?}");
        }
        if matches!(step, "read_backup" | "corrupt_backup") {
            // No backup, no write: the temporary file was never made.
            assert!(!log.contains(&"write_temp".to_owned()), "{step}: {log:?}");
        }
        if step != "rename" && step != "copy_mode" && step != "write_temp" {
            assert!(!log.contains(&"rename".to_owned()), "{step}: {log:?}");
        }
        assert!(
            !dir.path().join("mill.ini.curvyo-tmp").exists(),
            "{step}: temp left"
        );
    }
}

#[cfg(unix)] // the test makes its link with the Unix call
#[test]
fn s10a_c05_a_symbolic_link_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real.ini");
    std::fs::write(&real, INI).unwrap();
    let link = dir.path().join("mill.ini");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let store = IniStore::new(
        Box::new(RealFs),
        link.clone(),
        curvyo_connector_io::machine_dir::path_of(dir.path(), "backups"),
    );
    assert!(store.read().is_ok(), "reading through a link is harmless");
    let err = store
        .write(&[row("ini:AXIS_X.MAX_VELOCITY", "35")], None, "t")
        .unwrap_err();
    assert!(err.to_string().contains("symbolic link"));
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(std::fs::read_to_string(&real).unwrap(), INI);
}

#[test]
fn s10a_c06_a_locked_key_a_range_and_the_machine_state_refuse_the_row_and_a_write_is_logged() {
    let rig = rig(Some(INI));
    read(&rig);
    // A lock per INI key, by an owner with curvyoctl on the host.
    let ctl = Peer::new("curvyoctl@test", Role::Owner);
    let origin = Origin {
        kind: ClientKind::Ctl,
        local: true,
    };
    let answer = rig
        .hub
        .lock_settings(vec![key("ini:AXIS_X.MIN_LIMIT")], false, &ctl, origin);
    assert!(
        matches!(answer, Message::SettingsLocks { .. }),
        "{answer:?}"
    );
    let answer = write(
        &rig,
        vec![
            row("ini:AXIS_X.MIN_LIMIT", "-5"),
            row("ini:AXIS_X.MAX_VELOCITY", "0"),
            row("ini:TRAJ.MAX_LINEAR_VELOCITY", "60"),
        ],
        Some(hash_of_file(&rig.ini)),
    );
    let got = results(&answer);
    assert_eq!(got[0].1, WriteOutcome::Locked);
    assert!(matches!(&got[1].1, WriteOutcome::Refused { text } if text.starts_with("More than 0")));
    assert_eq!(got[2].1, WriteOutcome::Written);
    let text = std::fs::read_to_string(&rig.ini).unwrap();
    assert!(text.contains("MAX_LINEAR_VELOCITY = 60") && text.contains("MIN_LIMIT = -1"));
    // One admin.log line per key taken: file, key, old, new and the backup's path.
    let lines = admin_lines(&rig);
    let taken: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains("setting-written"))
        .collect();
    assert_eq!(taken.len(), 1, "{lines:?}");
    let l = taken[0];
    assert!(l.contains("ini:TRAJ.MAX_LINEAR_VELOCITY") && l.contains("50 -> 60"));
    assert!(
        l.contains("mill.ini")
            && l.contains(
                &std::path::Path::new("backups")
                    .join("mill.ini.")
                    .to_string_lossy()
                    .into_owned()
            ),
        "{l}"
    );
}

#[test]
fn s10a_c06_a_running_program_or_a_machine_that_is_on_refuses_the_write_before_any_file_step() {
    for (reply, why) in [
        ("MACHINE ON\r\n", "Switch LinuxCNC off first"),
        ("PROGRAM_STATUS RUNNING\r\n", "A program is running"),
    ] {
        let rig = rig(Some(INI));
        rig.hub.exchange(reply.as_bytes(), Instant::now());
        let answer = write(
            &rig,
            vec![row("ini:AXIS_X.MAX_VELOCITY", "35")],
            Some(hash_of_file(&rig.ini)),
        );
        let Message::Error { code, message } = answer else {
            panic!("{answer:?}")
        };
        assert_eq!(code, ErrorCode::WrongState);
        assert!(message.contains(why), "{message}");
        assert_eq!(std::fs::read_to_string(&rig.ini).unwrap(), INI);
        assert!(!curvyo_connector_io::machine_dir::path_of(rig.dir.path(), "backups").exists());
    }
}

#[test]
fn s10a_c06_only_an_owner_writes_and_a_key_unknown_to_the_catalogue_is_not_written() {
    let write_message = Message::WriteSettings {
        rows: vec![row("ini:AXIS_X.MAX_VELOCITY", "35")],
        reason: None,
        file_base: None,
    };
    let mode = curvyo_connector_core::Mode::Configured;
    assert_eq!(
        admit(mode, Some(Role::Member), &write_message),
        Err(ErrorCode::OwnerRequired)
    );
    assert!(admit(mode, Some(Role::Owner), &write_message).is_ok());
    // A text key (no numeric mapping) and a repeated key are refused by the file store.
    let rig = rig(Some(INI));
    let base = hash_of_file(&rig.ini);
    let answer = write(&rig, vec![row("ini:HAL.HALFILE", "1")], Some(base));
    assert!(
        matches!(results(&answer)[0].1, WriteOutcome::Refused { .. }),
        "{answer:?}"
    );
    assert_eq!(std::fs::read_to_string(&rig.ini).unwrap(), INI);
}

#[test]
fn s10a_c07_without_an_ini_there_are_no_rows_and_the_cause_names_the_adapter() {
    let rig = rig(None);
    let Message::SettingsRead {
        table, cause, file, ..
    } = read(&rig)
    else {
        panic!()
    };
    assert!(table.is_empty() && file.is_none());
    assert_eq!(
        cause.unwrap(),
        "Settings need the Curvyo adapter on the LinuxCNC host"
    );
    // An empty or unreadable file shows no rows and the cause.
    let rig = self::rig(Some(""));
    let Message::SettingsRead { table, cause, .. } = read(&rig) else {
        panic!()
    };
    assert!(table.is_empty());
    assert!(cause.unwrap().contains("mill.ini has no settings"));
    std::fs::remove_file(&rig.ini).unwrap();
    let Message::SettingsRead { cause, .. } = read(&rig) else {
        panic!()
    };
    assert!(cause.unwrap().starts_with("mill.ini could not be read"));
}

#[test]
fn s10a_c08_a_fact_is_shown_only_from_a_report() {
    let mut facts = Facts::default();
    for fact in [
        Fact::Stopped,
        Fact::Position,
        Fact::ToolInSpindle,
        Fact::ProbePin,
        Fact::DoorOrEstop,
    ] {
        assert!(!facts.reported(fact), "{fact:?} before any reply");
    }
    for line in [
        "ESTOP OFF",
        "PROGRAM_STATUS IDLE",
        "ABS_ACT_POS 1.5 2 0",
        "TOOL 3",
        "PROBE_TRIPPED OFF",
        "nonsense",
        "ABS_ACT_POS x y",
    ] {
        facts.take(line);
    }
    for fact in [
        Fact::Stopped,
        Fact::Position,
        Fact::ToolInSpindle,
        Fact::ProbePin,
        Fact::DoorOrEstop,
    ] {
        assert!(facts.reported(fact), "{fact:?}");
    }
    assert_eq!(facts.position, Some(vec![1.5, 2.0, 0.0]));
    // What the controller does not report is never shown, whatever is sent.
    facts.take("MOTORS ON");
    facts.take("BRAKE OFF");
    assert!(!facts.reported(Fact::MotorsEnergised) && !facts.reported(Fact::Brake));
    assert!(!facts.reported(Fact::Spindle));
}

#[test]
fn s10a_c09_stop_works_for_everyone_and_every_other_motion_is_refused_with_no_byte() {
    let rig = rig(Some(INI));
    let settings = LinuxcncSettings {
        tcp: TcpSettings {
            host: "127.0.0.1".into(),
            port: 5007,
            spindle: true,
            timing: Timing::default(),
        },
        ini: None,
    };
    rig.hub.attach_linuxcnc(&settings);
    let hello = rig.hub.exchange(&[], Instant::now()).write;
    let text = String::from_utf8(hello).unwrap();
    assert!(
        text.starts_with("hello EMC curvyo 1.0\r\nset enable EMCTOO\r\nset verbose on\r\n"),
        "{text}"
    );
    let now = Instant::now();
    let refused: Vec<Message> = vec![
        Message::Home,
        Message::JogStop,
        Message::JogKeep,
        Message::ReadPoints,
        Message::Unlock,
        Message::FireTest {
            s: 10,
            dwell_ms: 100,
        },
        Message::Probe {
            axis: curvyo_connector_core::JogAxis::Z,
            direction: curvyo_connector_core::ProbeSign::Minus,
            max_travel: curvyo_connector_core::Millimetres(10.0),
            feed: curvyo_connector_core::Feed(50.0),
        },
        Message::MovePath { legs: vec![] },
    ];
    for message in refused {
        let answer = rig.hub.stop_only_answer(&message, now).unwrap();
        assert!(
            matches!(&answer, Message::Error { code: ErrorCode::NotForController, message } if message == "Not for LinuxCNC yet"),
            "{message:?} -> {answer:?}"
        );
    }
    // Stop is answered with the status, and its one byte line is the abort.
    for _owner_or_member in 0..2 {
        let answer = rig.hub.stop_only_answer(&Message::Stop, now).unwrap();
        assert!(matches!(answer, Message::Status { .. }), "{answer:?}");
    }
    // Settings messages are not this gate's.
    assert!(
        rig.hub
            .stop_only_answer(&Message::ReadSettings, now)
            .is_none()
    );
    // Everything the connector sent in this test: polls, abort, and never a switch-on.
    let mut sent = String::new();
    for i in 0..3 {
        sent.push_str(
            &String::from_utf8(
                rig.hub
                    .exchange(&[], now + std::time::Duration::from_secs(2 * i))
                    .write,
            )
            .unwrap(),
        );
    }
    assert!(sent.contains("set abort\r\n"), "{sent}");
    for line in sent.lines() {
        let line = line.trim();
        assert!(
            line.is_empty()
                || line.starts_with("get ")
                || line == "set abort"
                || line == "set verbose on",
            "unexpected line {line:?}"
        );
    }
    assert!(!sent.contains("machine on") && !sent.contains("estop off"));
    // A lost link writes nothing (no GRBL reset byte) and the settings still read.
    rig.hub.lose("127.0.0.1:5007", "gone".into(), now);
    assert_eq!(rig.hub.exchange(&[], now).write, Vec::<u8>::new());
    assert!(matches!(read(&rig), Message::SettingsRead { .. }));
}

#[test]
fn s10a_c12_the_fixture_config_reads_and_the_rows_of_the_sample_are_five() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/config/connector_linuxcnc_rsh.toml"
    ))
    .unwrap();
    let config = curvyo_connector_io::config_file::parse(&text).unwrap();
    assert_eq!(config.format, 8);
    // Two TRAJ and two AXIS_X rows and the first HALFILE (a repeated key is one read-only row).
    assert_eq!(IniDoc::parse(INI).rows().len(), 5);
    // The project file's `format_version` is frozen: slice 10a touches the connector's own
    // configuration format only (checked by the format golden of the project crate, unchanged).
}

#[test]
fn s10a_c06_a_file_write_without_a_file_base_is_refused() {
    let rig = rig(Some(INI));
    let answer = write(&rig, vec![row("ini:AXIS_X.MAX_VELOCITY", "35")], None);
    let Message::Error { code, message } = answer else {
        panic!("{answer:?}")
    };
    assert_eq!(code, ErrorCode::WrongState);
    assert!(message.contains("not read"), "{message}");
    assert_eq!(std::fs::read_to_string(&rig.ini).unwrap(), INI);
}

#[test]
fn s10a_c02_a_value_with_text_after_it_is_a_read_only_row_and_the_line_stays() {
    let text = "[AXIS_X]\nMAX_VELOCITY = 5 # fast\nMIN_LIMIT = -1\n";
    let rig = rig(Some(text));
    let base = hash_of_file(&rig.ini);
    let answer = write(&rig, vec![row("ini:AXIS_X.MAX_VELOCITY", "6")], Some(base));
    assert!(matches!(
        results(&answer)[0].1,
        WriteOutcome::Refused { .. }
    ));
    assert_eq!(std::fs::read_to_string(&rig.ini).unwrap(), text);
    assert!(!curvyo_connector_io::machine_dir::path_of(rig.dir.path(), "backups").exists());
}

#[test]
fn s10a_c02_a_byte_order_mark_is_kept_and_the_first_section_keeps_its_rows() {
    let text = "\u{feff}[AXIS_X]\nMAX_VELOCITY = 30\n";
    let rig = rig(Some(text));
    let Message::SettingsRead { table, .. } = read(&rig) else {
        panic!()
    };
    assert_eq!(
        table.get(&key("ini:AXIS_X.MAX_VELOCITY")).unwrap().as_str(),
        "30"
    );
    let base = hash_of_file(&rig.ini);
    write(&rig, vec![row("ini:AXIS_X.MAX_VELOCITY", "31")], Some(base));
    assert_eq!(
        std::fs::read(&rig.ini).unwrap(),
        "\u{feff}[AXIS_X]\nMAX_VELOCITY = 31\n".as_bytes()
    );
}
