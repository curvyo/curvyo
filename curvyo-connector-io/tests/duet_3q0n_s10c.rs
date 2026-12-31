//! Slice 10c at the connector: a Duet as a controller kind with its settings in `config.g` on this
//! host (ADR xc9v). The hub is driven directly with a controller on a temp directory; the file
//! protocol is `settings_file.rs`'s, tested step by step with slice 10a. The Duet's own interfaces
//! (the object model `M409`, `rr_gcode`, its file API) are unverified (S10c-C6's live half and
//! S10c-C7 are `[sim #58]`: not covered: simulator not integrated); only our own parsing is
//! tested, against what a file on disk and a recording of the bytes sent can show.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::time::Instant;

use curvyo_connector_core::ini::FileHash;
use curvyo_connector_core::{
    ErrorCode, Message, Role, SettingKey, SettingWrite, SettingsSource, WriteOutcome, WriteValue,
    admit,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, DuetSettings, Hub, HubSettings, ReadStart, TcpSettings, WriteStart,
};
use curvyo_connector_io::settings_file::hash_of;

const CONFIG_G: &str = "G90\nM92 X80.00 Y80.00 Z400.00 ; steps\nM203 X6000 Y6000 Z600*12\nM208 X0 Y0 Z0 S1\nM208 X300 Y200 Z100 S0\nM98 P\"macros/tools.g\"\nM501\n";
const OVERRIDE_G: &str = "; saved\nM92 X100.000\n";
const LINK: &str = "duet.local:80";

fn key(text: &str) -> SettingKey {
    format!("duet:{text}").parse().unwrap()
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
    config: PathBuf,
    hub: Hub,
}

fn rig(config: Option<&str>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let sys = dir.path().join("sys");
    std::fs::create_dir_all(sys.join("macros")).unwrap();
    let path = sys.join("config.g");
    if let Some(text) = config {
        std::fs::write(&path, text).unwrap();
    }
    std::fs::write(sys.join("config-override.g"), OVERRIDE_G).unwrap();
    std::fs::write(sys.join("macros/tools.g"), "M203 Y1\n").unwrap();
    let identity = curvyo_connector_io::identity::load_or_create(dir.path()).unwrap();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Duet(DuetSettings {
                tcp: TcpSettings {
                    host: "duet.local".into(),
                    port: 80,
                    spindle: false,
                    timing: Timing::default(),
                },
                config_g: config.map(|_| path.clone()),
            }),
            require_local_start: false,
            connector_name: "Test router".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    Rig {
        dir,
        config: path,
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

fn base(rig: &Rig) -> FileHash {
    hash_of(&std::fs::read(&rig.config).unwrap())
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

#[test]
fn s10c_c01_a_read_shows_the_rows_of_config_g_and_changes_nothing_on_disk() {
    let rig = rig(Some(CONFIG_G));
    let Message::SettingsRead {
        table,
        file,
        source,
        cause,
        ..
    } = read(&rig)
    else {
        panic!()
    };
    assert_eq!(source, SettingsSource::DuetConfigG);
    assert!(cause.is_none());
    assert_eq!(table.get(&key("M92.X")).unwrap().as_str(), "80.00");
    assert_eq!(table.get(&key("M208.X")).unwrap().as_str(), "300");
    assert_eq!(file.unwrap().text, CONFIG_G);
    assert_eq!(std::fs::read_to_string(&rig.config).unwrap(), CONFIG_G);
}

#[test]
fn s10c_c02_a_parameter_another_file_sets_is_named_and_that_file_is_never_touched() {
    let rig = rig(Some(CONFIG_G));
    let Message::SettingsRead { notes, .. } = read(&rig) else {
        panic!()
    };
    // `M92 X` is set again in config-override.g (M501); `M203 Y` in macros/tools.g, but `config.g`'s
    // own `M203` line has a checksum and is a row too.
    let x = notes.iter().find(|n| n.key == key("M92.X")).unwrap();
    assert_eq!(
        x.text,
        "config-override.g sets this again (100.000). A change in config.g may not be the one that runs."
    );
    assert!(
        notes
            .iter()
            .any(|n| n.key == key("M203.Y") && n.text.starts_with("macros/tools.g"))
    );
    let sys = rig.config.parent().unwrap();
    let before = (
        std::fs::read(sys.join("config-override.g")).unwrap(),
        std::fs::read(sys.join("macros/tools.g")).unwrap(),
    );
    let m = read(&rig);
    let Message::SettingsRead { file, .. } = m else {
        panic!()
    };
    let answer = write(&rig, vec![row("M92.X", "90")], Some(file.unwrap().hash));
    assert_eq!(results(&answer)[0].1, WriteOutcome::Written);
    assert_eq!(
        before,
        (
            std::fs::read(sys.join("config-override.g")).unwrap(),
            std::fs::read(sys.join("macros/tools.g")).unwrap()
        )
    );
    // Only config.g and the backups folder are new or changed in the state and sys folders.
    let mut names: Vec<String> = std::fs::read_dir(sys)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["config-override.g", "config.g", "macros"]);
}

#[test]
fn s10c_c03_confirm_keeps_a_verified_backup_then_replaces_config_g_and_only_config_g() {
    let rig = rig(Some(CONFIG_G));
    read(&rig);
    let answer = write(
        &rig,
        vec![row("M92.X", "90"), row("M208S1.Z", "-5")],
        Some(base(&rig)),
    );
    assert_eq!(
        results(&answer)
            .iter()
            .filter(|r| r.1 == WriteOutcome::Written)
            .count(),
        2
    );
    let now = std::fs::read_to_string(&rig.config).unwrap();
    assert_eq!(
        now,
        CONFIG_G
            .replace("M92 X80.00", "M92 X90")
            .replace("M208 X0 Y0 Z0 S1", "M208 X0 Y0 Z-5 S1")
    );
    let backups: Vec<_> = std::fs::read_dir(curvyo_connector_io::machine_dir::path_of(
        rig.dir.path(),
        "backups",
    ))
    .unwrap()
    .map(|e| e.unwrap().path())
    .collect();
    assert_eq!(backups.len(), 1);
    assert!(
        backups[0]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("config.g.")
    );
    assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), CONFIG_G);
    // No temporary file is left behind.
    assert!(!rig.config.with_extension("g.curvyo-tmp").exists());
}

#[test]
fn s10c_c03_a_changed_file_a_missing_base_and_a_failed_backup_write_nothing() {
    let rig = rig(Some(CONFIG_G));
    let stale = base(&rig);
    std::fs::write(&rig.config, CONFIG_G.replace("6000", "7000")).unwrap();
    let answer = write(&rig, vec![row("M92.X", "90")], Some(stale));
    assert_eq!(results(&answer)[0].1, WriteOutcome::Changed);
    assert!(
        std::fs::read_to_string(&rig.config)
            .unwrap()
            .contains("X7000")
    );
    let answer = write(&rig, vec![row("M92.X", "90")], None);
    assert!(matches!(answer, Message::Error { .. }), "{answer:?}");
    // `backups` is a file: no backup, no write.
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(rig.dir.path(), "backups"),
        "in the way",
    )
    .unwrap();
    let before = std::fs::read(&rig.config).unwrap();
    let answer = write(&rig, vec![row("M92.X", "90")], Some(base(&rig)));
    let Message::Error { message, .. } = answer else {
        panic!("{answer:?}")
    };
    assert!(
        message.starts_with("No backup, so nothing was written"),
        "{message}"
    );
    assert_eq!(std::fs::read(&rig.config).unwrap(), before);
}

#[test]
fn s10c_c05_a_held_row_a_range_the_owner_rule_and_the_log() {
    let rig = rig(Some(CONFIG_G));
    // The checksum line is held: the whole write is refused in words, nothing changes.
    let answer = write(&rig, vec![row("M203.X", "100")], Some(base(&rig)));
    assert!(
        matches!(&answer, Message::Error { message, .. } if message.contains("checksum")),
        "{answer:?}"
    );
    let answer = write(
        &rig,
        vec![row("M92.X", "0"), row("M92.Y", "81"), row("M906.X", "5")],
        Some(base(&rig)),
    );
    let got = results(&answer);
    assert!(matches!(&got[0].1, WriteOutcome::Refused { text } if text.starts_with("More than 0")));
    assert_eq!(got[1].1, WriteOutcome::Written);
    assert!(
        matches!(&got[2].1, WriteOutcome::Refused { .. }),
        "an unmapped code: {got:?}"
    );
    let log = std::fs::read_to_string(rig.dir.path().join("admin.log")).unwrap();
    let line = log.lines().find(|l| l.contains("setting-written")).unwrap();
    assert!(
        line.contains("duet:M92.Y")
            && line.contains("80.00 -> 81")
            && line.contains("config.g")
            && line.contains(
                &std::path::Path::new("backups")
                    .join("config.g.")
                    .to_string_lossy()
                    .into_owned()
            ),
        "{line}"
    );
    let write_message = Message::WriteSettings {
        rows: vec![row("M92.X", "1")],
        reason: None,
        file_base: None,
    };
    assert_eq!(
        admit(
            curvyo_connector_core::Mode::Configured,
            Some(Role::Member),
            &write_message
        ),
        Err(ErrorCode::OwnerRequired)
    );
}

#[test]
fn s10c_c05_without_config_g_there_are_no_rows_and_the_cause_says_where_it_must_be() {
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
        "Settings need config.g on the connector's host"
    );
    let answer = write(&rig, vec![row("M92.X", "1")], Some(hash_of(b"")));
    assert!(
        matches!(
            answer,
            Message::Error {
                code: ErrorCode::NotAvailable,
                ..
            }
        ),
        "{answer:?}"
    );
}

#[test]
fn s10c_c08_only_stop_is_sent_and_every_motion_is_refused_with_no_byte() {
    let rig = rig(Some(CONFIG_G));
    rig.hub.attach_linked(LINK, Instant::now());
    let now = Instant::now();
    for message in [Message::Home, Message::JogKeep, Message::ReadPoints] {
        let answer = rig.hub.stop_only_answer(&message, now).unwrap();
        assert!(
            matches!(&answer, Message::Error { code: ErrorCode::NotForController, message } if message == "Not for Duet yet"),
            "{answer:?}"
        );
    }
    // The link's own poll opens a session (S3j-C10); no motion message adds a request to it.
    let first = String::from_utf8(rig.hub.exchange(&[], now).write).unwrap();
    assert!(first.starts_with("GET /rr_connect?password=reprap HTTP/1.1\r\nHost: duet.local\r\n"));
    assert!(matches!(
        rig.hub.stop_only_answer(&Message::Stop, now),
        Some(Message::Status { .. })
    ));
    // The Stop rides the session stream (S3j-C12, `3q0n` S10c-C8 as changed by `bkdk` slice 3):
    // `M112` with the session key, and no `Connection: close`.
    let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 24\r\n\r\n{\"err\":0,\"sessionKey\":7}";
    let sent = String::from_utf8(rig.hub.exchange(answer, now).write).unwrap();
    assert!(
        sent.contains(
            "GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: duet.local\r\nX-Session-Key: 7\r\n\r\n"
        ) && !sent.contains("Connection: close"),
        "{sent}"
    );
    // A lost link writes nothing and the settings still read.
    rig.hub.lose(LINK, "gone".into(), now);
    assert_eq!(rig.hub.exchange(&[], now).write, Vec::<u8>::new());
    assert!(matches!(read(&rig), Message::SettingsRead { .. }));
}

#[test]
fn s10c_c08_the_fixture_config_reads_and_the_kind_is_its_own() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    let text = std::fs::read_to_string(dir.join("connector_duet_http.toml")).unwrap();
    let config = curvyo_connector_io::config_file::parse(&text).unwrap();
    assert_eq!(config.machines[0].controller.kind(), "duet-http");
    assert!(matches!(
        curvyo_connector_io::controllers::controller_for(
            &config.machines[0].controller,
            Timing::default()
        ),
        ControllerChoice::Duet(_)
    ));
}

/// A file system whose read of the target after the rename returns other bytes.
struct Lying {
    renamed: std::sync::atomic::AtomicBool,
}

impl curvyo_connector_io::settings_file::FileSystem for Lying {
    fn read(&self, path: &std::path::Path) -> std::io::Result<Vec<u8>> {
        let bytes = std::fs::read(path)?;
        if self.renamed.load(std::sync::atomic::Ordering::SeqCst)
            && path.file_name().is_some_and(|n| n == "config.g")
        {
            return Ok(b"M92 X1\n".to_vec());
        }
        Ok(bytes)
    }
    fn is_symlink(&self, p: &std::path::Path) -> std::io::Result<bool> {
        Ok(std::fs::symlink_metadata(p)?.file_type().is_symlink())
    }
    fn create_dir_all(&self, p: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(p)
    }
    fn write_new(&self, p: &std::path::Path, b: &[u8]) -> std::io::Result<()> {
        std::fs::write(p, b)
    }
    fn copy_mode(&self, _: &std::path::Path, _: &std::path::Path) -> std::io::Result<()> {
        Ok(())
    }
    fn rename(&self, a: &std::path::Path, b: &std::path::Path) -> std::io::Result<()> {
        self.renamed
            .store(true, std::sync::atomic::Ordering::SeqCst);
        std::fs::rename(a, b)
    }
    fn sync_dir(&self, _: &std::path::Path) -> std::io::Result<()> {
        Ok(())
    }
    fn remove(&self, p: &std::path::Path) -> std::io::Result<()> {
        match std::fs::remove_file(p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[test]
fn s10c_c04_a_file_that_reads_back_different_is_a_failure_with_the_backups_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.g");
    std::fs::write(&path, CONFIG_G).unwrap();
    let store = curvyo_connector_io::settings_file::IniStore::for_source(
        SettingsSource::DuetConfigG,
        Box::new(Lying {
            renamed: std::sync::atomic::AtomicBool::new(false),
        }),
        path.clone(),
        curvyo_connector_io::machine_dir::path_of(dir.path(), "backups"),
    );
    let base = hash_of(CONFIG_G.as_bytes());
    let err = store
        .write(&[row("M92.X", "90")], Some(&base), "20261215T100000Z")
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(
            "config.g was replaced, but it reads back different from what was sent. The original is in the backup {}",
            curvyo_connector_io::machine_dir::path_of(dir.path(), "backups")
                .join("config.g.20261215T100000Z.bak")
                .display()
        )
    );
    let backup = dir.path().join("backups/config.g.20261215T100000Z.bak");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), CONFIG_G);
}
