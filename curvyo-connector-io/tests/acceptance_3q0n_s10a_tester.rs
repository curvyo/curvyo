//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 10a (`LinuxCNC` settings source)
//! for `curvyo-connector-io`, written from the criteria and ADR rgmg before the implementation's
//! tests were read: the file write with real temp directories (S10a-C5), the connector's rules
//! over the wire (C6, C7, C9), the recorded bytes of a `linuxcncrsh` double (C9) and the config
//! (C1, C12). A corrupted machine INI means a machine that does not start or moves wrong.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value,
    clippy::type_complexity,
    clippy::manual_contains,
    clippy::redundant_closure_for_method_calls,
    dead_code
)]

mod common;

use std::collections::BTreeSet;
use std::io;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{WAIT, service as svc_mod};
use curvyo_connector_core::ini::{FileHash, IniDoc};
use curvyo_connector_core::{
    ConnectorConfig, ControllerConfig, ErrorCode, Message, Role, SettingKey, SettingWrite,
    SettingsSource, WriteOutcome, WriteValue,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::config_file;
use curvyo_connector_io::settings_file::{FileError, FileSystem, IniStore, RealFs, hash_of};
use curvyo_connector_io::token::Token;

const SAMPLE: &str = "# machine\r\n[TRAJ]\r\nCOORDINATES = X Y Z\r\nMAX_LINEAR_VELOCITY = 50\r\n\r\n[JOINT_0]\r\nMAX_VELOCITY = 30.0   \r\nMAX_ACCELERATION=200\r\nMIN_LIMIT = -1\r\nMAX_LIMIT = 300\r\nSCALE = 400\r\n; end\r\n[AXIS_X]\r\nMAX_VELOCITY = 30\r\n";

fn key(section: &str, name: &str) -> SettingKey {
    SettingKey::of_ini(section, name)
}

fn row(section: &str, name: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(section, name),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

fn listing(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

struct Tmp {
    dir: tempfile::TempDir,
    ini: PathBuf,
    backups: PathBuf,
}

fn tmp_with(bytes: &[u8]) -> Tmp {
    let dir = tempfile::tempdir().unwrap();
    let conf = dir.path().join("conf");
    std::fs::create_dir(&conf).unwrap();
    let ini = conf.join("mill.ini");
    std::fs::write(&ini, bytes).unwrap();
    let backups = dir.path().join("state").join("backups").join("mill");
    Tmp { dir, ini, backups }
}

fn store(t: &Tmp) -> IniStore {
    IniStore::new(Box::new(RealFs), t.ini.clone(), t.backups.clone())
}

fn conf_listing(t: &Tmp) -> BTreeSet<String> {
    listing(t.ini.parent().unwrap())
}

// ---------------------------------------------------------------------------------------------
// The write protocol with real files (S10a-C5)
// ---------------------------------------------------------------------------------------------

#[test]
fn s10a_c05_a_write_changes_only_the_value_keeps_a_byte_identical_backup_and_leaves_no_temp() {
    let t = tmp_with(SAMPLE.as_bytes());
    std::fs::set_permissions(&t.ini, std::fs::Permissions::from_mode(0o640)).unwrap();
    let before = std::fs::metadata(&t.ini).unwrap();
    let s = store(&t);
    let read = s.read().unwrap();
    assert_eq!(read.text, SAMPLE);
    let w = s
        .write(
            &[row("JOINT_0", "MAX_VELOCITY", "35.5")],
            Some(&read.hash),
            "20261215T101530Z",
        )
        .unwrap();
    let after_text = std::fs::read_to_string(&t.ini).unwrap();
    assert_eq!(
        after_text,
        SAMPLE.replace("MAX_VELOCITY = 30.0   ", "MAX_VELOCITY = 35.5   ")
    );
    // exactly one line differs (the JOINT_0 one), not AXIS_X's
    assert!(after_text.contains("[AXIS_X]\r\nMAX_VELOCITY = 30\r\n"));
    let backup = w.backup.expect("a backup path");
    assert_eq!(backup.parent().unwrap(), t.backups);
    assert_eq!(
        backup.file_name().unwrap().to_string_lossy(),
        "mill.ini.20261215T101530Z.bak"
    );
    assert_eq!(std::fs::read(&backup).unwrap(), SAMPLE.as_bytes());
    assert_eq!(w.file.text, after_text);
    assert_eq!(w.file.hash, hash_of(after_text.as_bytes()));
    assert_eq!(conf_listing(&t), BTreeSet::from(["mill.ini".to_owned()]));
    let after = std::fs::metadata(&t.ini).unwrap();
    assert_eq!(after.permissions().mode() & 0o7777, 0o640, "mode bits kept");
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
    // taken: key, old, new
    assert_eq!(w.taken.len(), 1);
    assert_eq!(w.taken[0].1.as_str(), "30.0");
    assert_eq!(w.taken[0].2.as_str(), "35.5");
}

#[test]
fn s10a_c05_mode_bits_of_other_modes_are_kept_too() {
    for mode in [0o600, 0o644, 0o664, 0o444, 0o755] {
        let t = tmp_with(SAMPLE.as_bytes());
        std::fs::set_permissions(&t.ini, std::fs::Permissions::from_mode(mode)).unwrap();
        let s = store(&t);
        s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
            .unwrap();
        assert_eq!(
            std::fs::metadata(&t.ini).unwrap().permissions().mode() & 0o7777,
            mode,
            "{mode:o}"
        );
    }
}

#[test]
fn s10a_c05_the_same_value_writes_no_file_and_no_backup() {
    let t = tmp_with(SAMPLE.as_bytes());
    let s = store(&t);
    let read = s.read().unwrap();
    let ino = std::fs::metadata(&t.ini).unwrap().ino();
    let mtime = std::fs::metadata(&t.ini).unwrap().modified().unwrap();
    for same in ["30.0", "30", "30.00"] {
        let w = s
            .write(
                &[row("JOINT_0", "MAX_VELOCITY", same)],
                Some(&read.hash),
                "S",
            )
            .unwrap();
        assert!(w.backup.is_none(), "{same}");
        assert!(w.taken.is_empty(), "{same}");
        assert!(
            w.results
                .iter()
                .all(|r| matches!(r.outcome, WriteOutcome::Unchanged)),
            "{same}: {:?}",
            w.results
        );
    }
    assert!(!t.backups.exists(), "no backup folder content");
    assert_eq!(std::fs::read(&t.ini).unwrap(), SAMPLE.as_bytes());
    let m = std::fs::metadata(&t.ini).unwrap();
    assert_eq!(
        (m.ino(), m.modified().unwrap()),
        (ino, mtime),
        "file untouched"
    );
}

#[test]
fn s10a_c05_a_file_changed_since_the_read_is_refused_and_nothing_is_written() {
    let t = tmp_with(SAMPLE.as_bytes());
    let s = store(&t);
    let read = s.read().unwrap();
    // (1) edited in place by someone else
    let edited = SAMPLE.replace("SCALE = 400", "SCALE = 401");
    std::fs::write(&t.ini, &edited).unwrap();
    let err = s
        .write(
            &[row("AXIS_X", "MAX_VELOCITY", "31")],
            Some(&read.hash),
            "S",
        )
        .unwrap_err();
    assert!(matches!(err, FileError::Changed(_)), "{err:?}");
    assert_eq!(std::fs::read_to_string(&t.ini).unwrap(), edited);
    assert!(
        !t.backups.exists() || listing(&t.backups).is_empty(),
        "no backup claims success"
    );
    assert_eq!(conf_listing(&t), BTreeSet::from(["mill.ini".to_owned()]));
    // (2) replaced by another inode with other content
    let ino = std::fs::metadata(&t.ini).unwrap().ino();
    let other = t.ini.with_file_name("other.tmp");
    std::fs::write(&other, "[AXIS_X]\nMAX_VELOCITY = 99\n").unwrap();
    std::fs::rename(&other, &t.ini).unwrap();
    assert_ne!(std::fs::metadata(&t.ini).unwrap().ino(), ino);
    let err = s
        .write(
            &[row("AXIS_X", "MAX_VELOCITY", "31")],
            Some(&read.hash),
            "S",
        )
        .unwrap_err();
    assert!(matches!(err, FileError::Changed(_)), "{err:?}");
    assert_eq!(
        std::fs::read_to_string(&t.ini).unwrap(),
        "[AXIS_X]\nMAX_VELOCITY = 99\n"
    );
    assert!(!t.backups.exists() || listing(&t.backups).is_empty());
    // (3) the words say what happened
    assert!(err.to_string().contains("changed"), "{err}");
    // (4) a stale base is also refused when the new bytes only differ by a trailing newline
    let t2 = tmp_with(b"[AXIS_X]\nMAX_VELOCITY = 1");
    let s2 = store(&t2);
    let r2 = s2.read().unwrap();
    std::fs::write(&t2.ini, b"[AXIS_X]\nMAX_VELOCITY = 1\n").unwrap();
    assert!(matches!(
        s2.write(&[row("AXIS_X", "MAX_VELOCITY", "2")], Some(&r2.hash), "S"),
        Err(FileError::Changed(_))
    ));
}

#[test]
fn s10a_c05_a_wrong_but_well_formed_hash_is_refused() {
    let t = tmp_with(SAMPLE.as_bytes());
    let s = store(&t);
    let bogus = FileHash::new(&"0".repeat(64)).unwrap();
    assert!(matches!(
        s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], Some(&bogus), "S"),
        Err(FileError::Changed(_))
    ));
    assert_eq!(std::fs::read(&t.ini).unwrap(), SAMPLE.as_bytes());
}

#[test]
fn s10a_c05_two_writes_in_one_second_keep_both_backups_and_never_overwrite_one() {
    let t = tmp_with(SAMPLE.as_bytes());
    let s = store(&t);
    let first = s
        .write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "T")
        .unwrap();
    let second = s
        .write(&[row("AXIS_X", "MAX_VELOCITY", "32")], None, "T")
        .unwrap();
    let (a, b) = (first.backup.unwrap(), second.backup.unwrap());
    assert_ne!(a, b);
    assert_eq!(std::fs::read(&a).unwrap(), SAMPLE.as_bytes());
    assert_eq!(
        std::fs::read_to_string(&b).unwrap(),
        SAMPLE.replace(
            "[AXIS_X]\r\nMAX_VELOCITY = 30",
            "[AXIS_X]\r\nMAX_VELOCITY = 31"
        )
    );
}

#[test]
fn s10a_c05_paths_that_are_no_plain_file_are_refused_with_words_and_nothing_changes() {
    let t = tmp_with(SAMPLE.as_bytes());
    let conf = t.ini.parent().unwrap().to_owned();
    let victim_before = std::fs::read(&t.ini).unwrap();
    // a symbolic link: the rename would replace it
    let link = conf.join("link.ini");
    std::os::unix::fs::symlink(&t.ini, &link).unwrap();
    let s = IniStore::new(Box::new(RealFs), link.clone(), t.backups.clone());
    let err = s
        .write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
        .unwrap_err();
    assert!(matches!(err, FileError::Symlink(_)), "{err:?}");
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(std::fs::read(&t.ini).unwrap(), victim_before);
    // a dangling link
    let dangling = conf.join("dangling.ini");
    std::os::unix::fs::symlink(conf.join("nowhere.ini"), &dangling).unwrap();
    let s = IniStore::new(Box::new(RealFs), dangling, t.backups.clone());
    assert!(
        s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
            .is_err()
    );
    // a directory
    let s = IniStore::new(Box::new(RealFs), conf.clone(), t.backups.clone());
    let err = s.read().unwrap_err();
    assert!(matches!(err, FileError::Read(..)), "{err:?}");
    assert!(
        s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
            .is_err()
    );
    // a missing file, a relative path, a path with ..
    for p in [
        conf.join("missing.ini"),
        PathBuf::from("relative.ini"),
        conf.join("..").join("conf").join("mill.ini.nonexistent"),
    ] {
        let s = IniStore::new(Box::new(RealFs), p.clone(), t.backups.clone());
        let err = s
            .write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
            .unwrap_err();
        assert!(!err.to_string().is_empty(), "{p:?}");
    }
    assert_eq!(std::fs::read(&t.ini).unwrap(), victim_before);
    assert!(!t.backups.exists() || listing(&t.backups).is_empty());
    // not text (non-UTF-8 byte in a comment): refused as not text, byte for byte untouched
    let raw: Vec<u8> = b"# caf\xe9 comment\n[AXIS_X]\nMAX_VELOCITY = 30\n".to_vec();
    let t2 = tmp_with(&raw);
    let s2 = store(&t2);
    let err = s2
        .write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
        .unwrap_err();
    assert!(matches!(err, FileError::NotText(_)), "{err:?}");
    assert_eq!(std::fs::read(&t2.ini).unwrap(), raw);
    assert_eq!(conf_listing(&t2), BTreeSet::from(["mill.ini".to_owned()]));
}

#[test]
fn s10a_c05_a_file_over_256_kib_is_refused_not_cut() {
    let big = format!(
        "[AXIS_X]\nMAX_VELOCITY = 30\n# {}\n",
        "x".repeat(300 * 1024)
    );
    let t = tmp_with(big.as_bytes());
    let s = store(&t);
    assert!(matches!(s.read(), Err(FileError::TooLarge(..))));
    assert!(
        s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
            .is_err()
    );
    assert_eq!(std::fs::read(&t.ini).unwrap(), big.as_bytes());
}

#[test]
fn s10a_c05_a_read_only_folder_fails_in_words_and_leaves_the_original() {
    if rustix_is_root() {
        return;
    }
    let t = tmp_with(SAMPLE.as_bytes());
    let conf = t.ini.parent().unwrap().to_owned();
    std::fs::set_permissions(&conf, std::fs::Permissions::from_mode(0o555)).unwrap();
    let s = store(&t);
    let err = s
        .write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
        .unwrap_err();
    std::fs::set_permissions(&conf, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(err, FileError::Replace(..)), "{err:?}");
    assert!(err.to_string().contains("as it was"), "{err}");
    assert_eq!(std::fs::read(&t.ini).unwrap(), SAMPLE.as_bytes());
    assert_eq!(conf_listing(&t), BTreeSet::from(["mill.ini".to_owned()]));
    // A read-only INI file (mode 0444) in a writable folder is replaced by rename; the mode stays.
    std::fs::set_permissions(&t.ini, std::fs::Permissions::from_mode(0o444)).unwrap();
    let w = s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S2");
    assert!(w.is_ok(), "{w:?}");
    assert_eq!(
        std::fs::metadata(&t.ini).unwrap().permissions().mode() & 0o777,
        0o444
    );
}

fn rustix_is_root() -> bool {
    std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

#[test]
fn s10a_c05_a_stale_temp_file_or_a_temp_symlink_never_leads_a_write_elsewhere() {
    let t = tmp_with(SAMPLE.as_bytes());
    let conf = t.ini.parent().unwrap().to_owned();
    let victim = t.dir.path().join("victim.txt");
    std::fs::write(&victim, "precious").unwrap();
    let tmp_name = conf.join("mill.ini.curvyo-tmp");
    std::os::unix::fs::symlink(&victim, &tmp_name).unwrap();
    let s = store(&t);
    s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
        .unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    assert_eq!(conf_listing(&t), BTreeSet::from(["mill.ini".to_owned()]));
    // a stale temp file from a crashed write
    std::fs::write(&tmp_name, "half a file").unwrap();
    s.write(&[row("AXIS_X", "MAX_VELOCITY", "32")], None, "S2")
        .unwrap();
    assert_eq!(conf_listing(&t), BTreeSet::from(["mill.ini".to_owned()]));
    assert!(
        std::fs::read_to_string(&t.ini)
            .unwrap()
            .contains("MAX_VELOCITY = 32")
    );
}

// --- the file system failing at every step -----------------------------------------------------

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

struct Flaky {
    real: RealFs,
    fail: &'static str,
    log: Log,
}

fn is_bak(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "bak")
}
fn is_tmp(p: &Path) -> bool {
    p.to_string_lossy().ends_with(".curvyo-tmp")
}

impl Flaky {
    fn note(&self, op: &str) {
        self.log.0.lock().unwrap().push(op.to_owned());
    }
    fn hit(&self, op: &str) -> io::Result<()> {
        self.note(op);
        if self.fail == op {
            Err(io::Error::from_raw_os_error(28)) // ENOSPC
        } else {
            Ok(())
        }
    }
}

impl FileSystem for Flaky {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if is_bak(path) {
            self.hit("read_backup")?;
            let mut bytes = self.real.read(path)?;
            if self.fail == "corrupt_backup" {
                self.note("corrupt_backup");
                if let Some(b) = bytes.first_mut() {
                    *b ^= 0x01;
                }
            }
            if self.fail == "short_backup" {
                self.note("short_backup");
                bytes.pop();
            }
            Ok(bytes)
        } else {
            self.note("read");
            self.real.read(path)
        }
    }
    fn is_symlink(&self, path: &Path) -> io::Result<bool> {
        self.real.is_symlink(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.hit("create_dir_all")?;
        self.real.create_dir_all(path)
    }
    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let op = if is_bak(path) {
            "write_backup"
        } else {
            "write_temp"
        };
        self.note(op);
        if self.fail == op {
            return Err(io::Error::from_raw_os_error(28));
        }
        if self.fail == "partial_backup" && is_bak(path) {
            std::fs::write(path, &bytes[..bytes.len() / 2])?;
            return Err(io::Error::from_raw_os_error(28));
        }
        if self.fail == "partial_temp" && is_tmp(path) {
            std::fs::write(path, &bytes[..bytes.len() / 2])?;
            return Err(io::Error::from_raw_os_error(28));
        }
        self.real.write_new(path, bytes)
    }
    fn copy_mode(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.hit("copy_mode")?;
        self.real.copy_mode(from, to)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.hit("rename")?;
        self.real.rename(from, to)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        self.hit("sync_dir")?;
        self.real.sync_dir(dir)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.note("remove");
        self.real.remove(path)
    }
}

fn flaky(t: &Tmp, fail: &'static str) -> (IniStore, Log) {
    let log = Log::default();
    let fs = Flaky {
        real: RealFs,
        fail,
        log: log.clone(),
    };
    (
        IniStore::new(Box::new(fs), t.ini.clone(), t.backups.clone()),
        log,
    )
}

#[test]
fn s10a_c05_every_failing_step_leaves_the_original_byte_for_byte_no_temp_and_no_false_backup() {
    for fail in [
        "create_dir_all",
        "write_backup",
        "read_backup",
        "corrupt_backup",
        "short_backup",
        "write_temp",
        "partial_temp",
        "copy_mode",
        "rename",
    ] {
        let t = tmp_with(SAMPLE.as_bytes());
        let (s, log) = flaky(&t, fail);
        let result = s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S");
        let err = result.unwrap_err();
        assert!(!err.to_string().trim().is_empty(), "{fail}");
        assert_eq!(
            std::fs::read(&t.ini).unwrap(),
            SAMPLE.as_bytes(),
            "{fail}: original"
        );
        assert_eq!(
            conf_listing(&t),
            BTreeSet::from(["mill.ini".to_owned()]),
            "{fail}: temp left behind"
        );
        // Every backup that exists is the original, byte for byte (a partial one is a lie).
        for name in listing(&t.backups) {
            assert_eq!(
                std::fs::read(t.backups.join(&name)).unwrap(),
                SAMPLE.as_bytes(),
                "{fail}: backup {name} is not the original"
            );
        }
        // A failure before the backup is verified never reaches the replace.
        let ops = log.0.lock().unwrap().clone();
        if matches!(
            fail,
            "create_dir_all" | "write_backup" | "read_backup" | "corrupt_backup" | "short_backup"
        ) {
            assert!(!ops.iter().any(|o| o == "write_temp"), "{fail}: {ops:?}");
            assert!(!ops.iter().any(|o| o == "rename"), "{fail}: {ops:?}");
        }
    }
}

/// FINDING: a full disk while the backup is written leaves a truncated file named like a backup
/// (`mill.ini.<stamp>.bak`) in the backup folder; restoring from it would corrupt the machine.
#[test]
fn s10a_c05_a_backup_write_that_fails_halfway_leaves_no_truncated_backup() {
    let t = tmp_with(SAMPLE.as_bytes());
    let (s, _) = flaky(&t, "partial_backup");
    assert!(
        s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
            .is_err()
    );
    assert_eq!(std::fs::read(&t.ini).unwrap(), SAMPLE.as_bytes());
    for name in listing(&t.backups) {
        assert_eq!(
            std::fs::read(t.backups.join(&name)).unwrap(),
            SAMPLE.as_bytes(),
            "backup {name} is truncated"
        );
    }
}

#[test]
fn s10a_c05_the_backup_is_read_back_and_compared_before_the_replace() {
    let t = tmp_with(SAMPLE.as_bytes());
    let (s, log) = flaky(&t, "none");
    s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S")
        .unwrap();
    let ops = log.0.lock().unwrap().clone();
    let at = |name: &str| {
        ops.iter()
            .position(|o| o == name)
            .unwrap_or_else(|| panic!("{name} in {ops:?}"))
    };
    assert!(at("write_backup") < at("read_backup"), "{ops:?}");
    assert!(at("read_backup") < at("write_temp"), "{ops:?}");
    assert!(at("write_temp") < at("rename"), "{ops:?}");
    assert!(
        at("copy_mode") < at("rename"),
        "{ops:?}: the mode is set before the swap"
    );
}

#[test]
fn s10a_c05_a_failing_directory_flush_after_the_rename_is_not_a_failed_write() {
    let t = tmp_with(SAMPLE.as_bytes());
    let (s, _) = flaky(&t, "sync_dir");
    let w = s.write(&[row("AXIS_X", "MAX_VELOCITY", "31")], None, "S");
    assert!(w.is_ok(), "{w:?}");
    assert!(
        std::fs::read_to_string(&t.ini)
            .unwrap()
            .contains("MAX_VELOCITY = 31")
    );
}

#[test]
fn s10a_c05_rows_the_file_cannot_take_refuse_the_whole_write_before_any_backup() {
    let text = "[AXIS_X]\nMAX_VELOCITY = 1\nMAX_VELOCITY = 2\nMAX_ACCELERATION = 3 \\\n 4\nMIN_LIMIT = 5\n";
    let t = tmp_with(text.as_bytes());
    let s = store(&t);
    for rows in [
        vec![row("AXIS_X", "MAX_VELOCITY", "9")],
        vec![row("AXIS_X", "MAX_ACCELERATION", "9")],
        vec![row("AXIS_X", "MAX_LIMIT", "9")],
        vec![
            row("AXIS_X", "MIN_LIMIT", "9"),
            row("AXIS_X", "MAX_VELOCITY", "9"),
        ],
    ] {
        let err = s.write(&rows, None, "S").unwrap_err();
        assert!(matches!(err, FileError::Rows(_)), "{err:?}");
        assert_eq!(std::fs::read(&t.ini).unwrap(), text.as_bytes());
    }
    assert!(!t.backups.exists() || listing(&t.backups).is_empty());
}

/// Hostile text in the file's other lines never travels into what a write shows or logs.
#[test]
fn s10a_c05_a_written_file_parses_to_the_same_rows_except_the_changed_one() {
    let t = tmp_with(SAMPLE.as_bytes());
    let s = store(&t);
    let before = IniDoc::parse(SAMPLE).rows();
    let w = s
        .write(
            &[
                row("JOINT_0", "MIN_LIMIT", "-5"),
                row("AXIS_X", "MAX_VELOCITY", "7"),
            ],
            None,
            "S",
        )
        .unwrap();
    let after = IniDoc::parse(&w.file.text).rows();
    let mut changed = Vec::new();
    for (k, v) in after.iter() {
        if before.get(k) != Some(v) {
            changed.push(k.to_string());
        }
    }
    changed.sort();
    assert_eq!(
        changed,
        ["ini:AXIS_X.MAX_VELOCITY", "ini:JOINT_0.MIN_LIMIT"]
    );
    assert_eq!(before.len(), after.len());
}

// ---------------------------------------------------------------------------------------------
// The connector over the wire: a LinuxCNC machine with an INI, a `linuxcncrsh` double that
// records every byte, an owner and a member.
// ---------------------------------------------------------------------------------------------

struct Rsh {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    replies: Arc<Mutex<Vec<(String, String)>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Rsh {
    fn start(replies: &[(&str, &str)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let replies = Arc::new(Mutex::new(
            replies
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect::<Vec<_>>(),
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, rep, s) = (
            Arc::clone(&received),
            Arc::clone(&replies),
            Arc::clone(&stop),
        );
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                let mut pending = Vec::new();
                let mut buf = [0_u8; 512];
                while !s.load(Ordering::Relaxed) {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    };
                    rec.lock().unwrap().extend_from_slice(&buf[..n]);
                    pending.extend_from_slice(&buf[..n]);
                    while let Some(at) = pending.iter().position(|b| *b == b'\n') {
                        let line: Vec<u8> = pending.drain(..=at).collect();
                        let line = String::from_utf8_lossy(&line).trim().to_owned();
                        let answer = rep
                            .lock()
                            .unwrap()
                            .iter()
                            .find(|(q, _)| *q == line)
                            .map(|(_, a)| a.clone());
                        if let Some(a) = answer
                            && stream.write_all(format!("{a}\r\n").as_bytes()).is_err()
                        {
                            break;
                        }
                    }
                }
            }
        });
        Self {
            port,
            received,
            replies,
            stop,
            thread: Some(thread),
        }
    }

    fn lines(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.received.lock().unwrap())
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect()
    }

    fn bytes(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }

    /// What the connector sent besides hello, enable and the `get` polls.
    fn others(&self) -> Vec<String> {
        self.lines()
            .into_iter()
            .filter(|l| {
                !l.starts_with("get ") && l != "hello EMC curvyo 1.0" && l != "set enable EMCTOO"
            })
            .collect()
    }
}

impl Drop for Rsh {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

struct Rig {
    svc: svc_mod::Service,
    rsh: Rsh,
    owner: Connection,
    member: Connection,
    token: Token,
    ini: PathBuf,
    conf: tempfile::TempDir,
}

fn linuxcnc_config(port: u16, ini: Option<&Path>) -> ConnectorConfig {
    let mut config = svc_mod::fake_config(20);
    config.name = "workshop-mill".into();
    config.format = 8;
    config.controller = ControllerConfig::LinuxcncRsh {
        host: "127.0.0.1".into(),
        port: u32::from(port),
        ini: ini.map(|p| p.to_string_lossy().into_owned()),
    };
    config
}

fn rig_with(text: &str, replies: &[(&str, &str)], with_ini: bool) -> Rig {
    let conf = tempfile::tempdir().unwrap();
    let ini = conf.path().join("mill.ini");
    std::fs::write(&ini, text).unwrap();
    let rsh = Rsh::start(replies);
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let cfg = linuxcnc_config(rsh.port, with_ini.then_some(ini.as_path()));
    let Message::ConfigApplied { token: Some(t) } = svc.apply(&mut first, cfg) else {
        panic!("not applied")
    };
    let token = Token::from_hex(t.expose()).unwrap();
    let mut owner = svc.login(&token);
    let (_t, member) = svc.pair(&mut owner, "Phone", Role::Member);
    Rig {
        svc,
        rsh,
        owner,
        member,
        token,
        ini,
        conf,
    }
}

/// A machine that is off and idle and has said so (the write gate needs the state reported).
fn rig() -> Rig {
    let r = rig_with(
        SAMPLE,
        &[
            ("get machine", "MACHINE OFF"),
            ("get program_status", "PROGRAM_STATUS IDLE"),
        ],
        true,
    );
    r.wait_link();
    std::thread::sleep(Duration::from_millis(400));
    r
}

fn ask(c: &mut Connection, m: &Message) -> Message {
    c.request(m, Instant::now() + WAIT).unwrap()
}

fn code(m: &Message) -> Option<ErrorCode> {
    match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    }
}

fn read_settings(c: &mut Connection) -> Message {
    let until = Instant::now() + WAIT;
    loop {
        let m = ask(c, &Message::ReadSettings);
        if matches!(m, Message::SettingsRead { .. }) || Instant::now() > until {
            return m;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn write(c: &mut Connection, rows: Vec<SettingWrite>, base: Option<FileHash>) -> Message {
    ask(
        c,
        &Message::WriteSettings {
            rows,
            reason: None,
            file_base: base,
        },
    )
}

fn hash_now(c: &mut Connection) -> FileHash {
    match read_settings(c) {
        Message::SettingsRead { file: Some(f), .. } => f.hash,
        other => panic!("{other:?}"),
    }
}

impl Rig {
    fn backups(&self) -> PathBuf {
        self.svc.dir.path().join("backups").join("workshop-mill")
    }
    fn disk(&self) -> String {
        std::fs::read_to_string(&self.ini).unwrap()
    }
    fn wait_link(&self) {
        let until = Instant::now() + WAIT;
        while !self.rsh.lines().iter().any(|l| l.starts_with("hello")) {
            assert!(Instant::now() < until, "the connector never said hello");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn s10a_c07_the_owner_reads_the_rows_from_the_ini_and_a_member_reads_them_too() {
    let mut r = rig();
    for c in [&mut r.owner, &mut r.member] {
        let Message::SettingsRead {
            table,
            source,
            file,
            cause,
            ..
        } = read_settings(c)
        else {
            panic!("no settings")
        };
        assert_eq!(source, SettingsSource::LinuxcncIni);
        assert_eq!(cause, None);
        let file = file.unwrap();
        assert_eq!(file.text, SAMPLE);
        assert_eq!(file.hash, hash_of(SAMPLE.as_bytes()));
        assert_eq!(
            table
                .get(&key("JOINT_0", "MAX_VELOCITY"))
                .map(|t| t.as_str()),
            Some("30.0")
        );
        assert_eq!(
            table.get(&key("TRAJ", "COORDINATES")).map(|t| t.as_str()),
            Some("X Y Z")
        );
    }
}

#[test]
fn s10a_c07_without_ini_there_are_no_rows_and_the_cause_in_words() {
    let mut r = rig_with(SAMPLE, &[], false);
    let Message::SettingsRead {
        table, file, cause, ..
    } = read_settings(&mut r.owner)
    else {
        panic!("no answer")
    };
    assert!(table.is_empty());
    assert!(file.is_none());
    assert_eq!(
        cause.as_deref(),
        Some("Settings need the Curvyo adapter on the LinuxCNC host")
    );
    // and a write has no file to write
    let w = write(
        &mut r.owner,
        vec![row("AXIS_X", "MAX_VELOCITY", "31")],
        None,
    );
    assert!(code(&w).is_some(), "{w:?}");
    assert_eq!(r.disk(), SAMPLE);
}

#[test]
fn s10a_c07_a_missing_or_unreadable_ini_shows_no_rows_and_the_cause() {
    let mut r = rig();
    std::fs::remove_file(&r.ini).unwrap();
    let Message::SettingsRead { table, cause, .. } = read_settings(&mut r.owner) else {
        panic!()
    };
    assert!(table.is_empty());
    assert!(cause.is_some_and(|c| c.contains("mill.ini")));
    std::fs::write(&r.ini, b"\xff\xfe\x00binary").unwrap();
    let Message::SettingsRead { table, cause, .. } = read_settings(&mut r.owner) else {
        panic!()
    };
    assert!(table.is_empty());
    assert!(cause.is_some_and(|c| !c.is_empty()));
    std::fs::write(&r.ini, b"").unwrap();
    let Message::SettingsRead { table, cause, .. } = read_settings(&mut r.owner) else {
        panic!()
    };
    assert!(table.is_empty());
    assert!(
        cause.is_some_and(|c| !c.is_empty()),
        "an empty INI says why"
    );
}

#[test]
fn s10a_c06_a_member_gets_owner_required_and_the_file_does_not_change() {
    let mut r = rig();
    read_settings(&mut r.owner);
    let h = hash_now(&mut r.member);
    let a = write(
        &mut r.member,
        vec![row("AXIS_X", "MAX_VELOCITY", "31")],
        Some(h),
    );
    assert_eq!(code(&a), Some(ErrorCode::OwnerRequired), "{a:?}");
    assert_eq!(r.disk(), SAMPLE);
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
}

#[test]
fn s10a_c06_an_owner_write_changes_one_value_logs_old_and_new_and_keeps_a_backup() {
    let mut r = rig();
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![
            row("JOINT_0", "MAX_VELOCITY", "31"),
            row("AXIS_X", "MAX_VELOCITY", "32.5"),
            row("JOINT_0", "SCALE", "400"),
        ],
        Some(h),
    );
    let Message::SettingsWritten { results, file, .. } = a else {
        panic!("{a:?}")
    };
    let outcome = |k: &SettingKey| {
        results
            .iter()
            .find(|r| &r.key == k)
            .unwrap()
            .outcome
            .clone()
    };
    assert!(matches!(
        outcome(&key("JOINT_0", "MAX_VELOCITY")),
        WriteOutcome::Written
    ));
    assert!(matches!(
        outcome(&key("AXIS_X", "MAX_VELOCITY")),
        WriteOutcome::Written
    ));
    assert!(matches!(
        outcome(&key("JOINT_0", "SCALE")),
        WriteOutcome::Unchanged
    ));
    let expected = SAMPLE
        .replace("MAX_VELOCITY = 30.0   ", "MAX_VELOCITY = 31   ")
        .replace(
            "[AXIS_X]\r\nMAX_VELOCITY = 30",
            "[AXIS_X]\r\nMAX_VELOCITY = 32.5",
        );
    assert_eq!(r.disk(), expected);
    assert_eq!(file.unwrap().text, expected);
    // The backup is byte-identical to the original.
    let baks = listing(&r.backups());
    assert_eq!(baks.len(), 1, "{baks:?}");
    let bak = r.backups().join(baks.iter().next().unwrap());
    assert!(
        bak.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("mill.ini.")
    );
    assert!(bak.to_string_lossy().ends_with(".bak"));
    assert_eq!(std::fs::read(&bak).unwrap(), SAMPLE.as_bytes());
    // admin.log: one line per changed key (two), with file, key, old, new and the backup's path.
    let log = r.svc.file("admin.log");
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("ini:")).collect();
    assert_eq!(lines.len(), 2, "{log}");
    for (k, old, new) in [
        ("ini:JOINT_0.MAX_VELOCITY", "30.0", "31"),
        ("ini:AXIS_X.MAX_VELOCITY", "30", "32.5"),
    ] {
        let line = lines
            .iter()
            .find(|l| l.contains(k))
            .unwrap_or_else(|| panic!("{k} in {log}"));
        assert!(line.contains(old) && line.contains(new), "{line}");
        assert!(line.contains("mill.ini"), "{line}");
        assert!(line.contains(".bak"), "{line}");
    }
    assert!(
        !log.contains("SCALE"),
        "an unchanged key is not logged: {log}"
    );
    // no temp left
    assert_eq!(
        listing(r.ini.parent().unwrap()),
        BTreeSet::from(["mill.ini".to_owned()])
    );
}

#[test]
fn s10a_c06_the_same_value_again_writes_nothing_no_backup_no_log_line() {
    let mut r = rig();
    let h = hash_now(&mut r.owner);
    let ino = std::fs::metadata(&r.ini).unwrap().ino();
    let a = write(
        &mut r.owner,
        vec![
            row("JOINT_0", "MAX_VELOCITY", "30.0"),
            row("AXIS_X", "MAX_VELOCITY", "30"),
        ],
        Some(h),
    );
    let Message::SettingsWritten { results, .. } = a else {
        panic!("{a:?}")
    };
    assert!(
        results
            .iter()
            .all(|r| matches!(r.outcome, WriteOutcome::Unchanged))
    );
    assert_eq!(std::fs::metadata(&r.ini).unwrap().ino(), ino);
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
    assert!(!r.svc.file("admin.log").contains("ini:"));
}

#[test]
fn s10a_c05_a_stale_file_base_is_refused_as_changed_with_the_new_text_and_nothing_is_written() {
    let mut r = rig();
    let h = hash_now(&mut r.owner);
    let edited = SAMPLE.replace("SCALE = 400", "SCALE = 500");
    std::fs::write(&r.ini, &edited).unwrap();
    let a = write(
        &mut r.owner,
        vec![row("AXIS_X", "MAX_VELOCITY", "31")],
        Some(h),
    );
    let Message::SettingsWritten { results, file, .. } = a else {
        panic!("{a:?}")
    };
    assert!(
        results
            .iter()
            .all(|r| matches!(r.outcome, WriteOutcome::Changed)),
        "{results:?}"
    );
    assert_eq!(file.unwrap().text, edited, "the new text is shown");
    assert_eq!(r.disk(), edited);
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
    assert!(!r.svc.file("admin.log").contains("ini:"));
}

#[test]
fn s10a_c05_two_clients_writing_at_once_one_wins_and_the_file_is_never_a_mix() {
    for round in 0..8 {
        let mut r = rig();
        let h = hash_now(&mut r.owner);
        let mut second = r.svc.login(&r.token);
        let barrier = std::sync::Barrier::new(2);
        let (a, b) = std::thread::scope(|s| {
            let t1 = s.spawn(|| {
                barrier.wait();
                write(
                    &mut r.owner,
                    vec![row("AXIS_X", "MAX_VELOCITY", "41")],
                    Some(h.clone()),
                )
            });
            let t2 = s.spawn(|| {
                barrier.wait();
                write(
                    &mut second,
                    vec![row("JOINT_0", "MAX_VELOCITY", "42")],
                    Some(h.clone()),
                )
            });
            (t1.join().unwrap(), t2.join().unwrap())
        });
        let done = |m: &Message| match m {
            Message::SettingsWritten { results, .. } => results
                .iter()
                .all(|r| matches!(r.outcome, WriteOutcome::Written)),
            _ => false,
        };
        let changed = |m: &Message| match m {
            Message::SettingsWritten { results, .. } => results
                .iter()
                .all(|r| matches!(r.outcome, WriteOutcome::Changed)),
            Message::Error { .. } => true,
            _ => false,
        };
        let disk = r.disk();
        let a_won = disk.contains("[AXIS_X]\r\nMAX_VELOCITY = 41");
        let b_won = disk.contains("MAX_VELOCITY = 42   ");
        assert!(
            (done(&a) && changed(&b) && a_won && !b_won)
                || (done(&b) && changed(&a) && b_won && !a_won),
            "round {round}: a={a:?} b={b:?}\n{disk}"
        );
        assert_eq!(
            listing(r.ini.parent().unwrap()),
            BTreeSet::from(["mill.ini".to_owned()])
        );
    }
}

#[test]
fn s10a_c06_a_locked_key_is_skipped_and_reported_the_others_are_written() {
    let mut r = rig();
    let h = hash_now(&mut r.owner);
    let a = ask(
        &mut r.owner,
        &Message::LockSettings {
            keys: vec![key("AXIS_X", "MAX_VELOCITY")],
            all: false,
        },
    );
    // The locks are the connector's own: set from the app they are refused, from curvyoctl only.
    if matches!(a, Message::SettingsLocks { .. }) {
        let w = write(
            &mut r.owner,
            vec![
                row("AXIS_X", "MAX_VELOCITY", "31"),
                row("JOINT_0", "MAX_VELOCITY", "32"),
            ],
            Some(h),
        );
        let Message::SettingsWritten { results, .. } = w else {
            panic!("{w:?}")
        };
        let of = |k: SettingKey| results.iter().find(|r| r.key == k).unwrap().outcome.clone();
        assert!(matches!(
            of(key("AXIS_X", "MAX_VELOCITY")),
            WriteOutcome::Locked
        ));
        assert!(matches!(
            of(key("JOINT_0", "MAX_VELOCITY")),
            WriteOutcome::Written
        ));
        assert!(r.disk().contains("[AXIS_X]\r\nMAX_VELOCITY = 30\r\n"));
        assert!(r.disk().contains("MAX_VELOCITY = 32   "));
        // all rows locked: nothing is written and no backup is made
        let h2 = hash_now(&mut r.owner);
        ask(
            &mut r.owner,
            &Message::LockSettings {
                keys: vec![key("JOINT_0", "MAX_VELOCITY")],
                all: false,
            },
        );
        let before = r.disk();
        let w = write(
            &mut r.owner,
            vec![
                row("AXIS_X", "MAX_VELOCITY", "50"),
                row("JOINT_0", "MAX_VELOCITY", "50"),
            ],
            Some(h2),
        );
        let Message::SettingsWritten { results, .. } = w else {
            panic!("{w:?}")
        };
        assert!(
            results
                .iter()
                .all(|r| matches!(r.outcome, WriteOutcome::Locked))
        );
        assert_eq!(r.disk(), before);
        assert_eq!(
            listing(&r.backups()).len(),
            1,
            "only the first write kept a backup"
        );
    } else {
        assert_eq!(code(&a), Some(ErrorCode::LockedAtConnector), "{a:?}");
    }
}

#[test]
fn s10a_c06_values_outside_the_catalogue_range_are_refused_and_nothing_is_written() {
    let mut r = rig();
    let h = hash_now(&mut r.owner);
    for (s, n, v) in [
        ("AXIS_X", "MAX_VELOCITY", "0"),
        ("AXIS_X", "MAX_VELOCITY", "-5"),
        ("AXIS_X", "MAX_VELOCITY", "1000001"),
        ("JOINT_0", "MAX_ACCELERATION", "-1"),
        ("TRAJ", "MAX_LINEAR_VELOCITY", "0"),
    ] {
        let a = write(&mut r.owner, vec![row(s, n, v)], Some(h.clone()));
        match a {
            Message::SettingsWritten { results, .. } => assert!(
                matches!(results[0].outcome, WriteOutcome::Refused { .. }),
                "{s}.{n}={v}: {results:?}"
            ),
            Message::Error { .. } => {}
            other => panic!("{other:?}"),
        }
        assert_eq!(r.disk(), SAMPLE, "{s}.{n}={v}");
    }
    assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
}

/// FINDING: S10a-C2 "only the numeric mapped keys are writable (text keys such as `KINEMATICS`
/// are read-only rows)". The hub path checks the catalogue range only, which passes any key
/// without an entry, so an owner can overwrite `COORDINATES = X Y Z` with a number.
#[test]
fn s10a_c02_a_text_key_is_refused_and_the_file_is_untouched() {
    let mut r = rig();
    let h = hash_now(&mut r.owner);
    let a = write(&mut r.owner, vec![row("TRAJ", "COORDINATES", "5")], Some(h));
    let refused = match &a {
        Message::SettingsWritten { results, .. } => {
            matches!(results[0].outcome, WriteOutcome::Refused { .. })
        }
        Message::Error { .. } => true,
        _ => false,
    };
    assert!(refused, "{a:?}");
    assert_eq!(r.disk(), SAMPLE, "TRAJ.COORDINATES was overwritten");
}

#[test]
fn s10a_c06_the_write_is_refused_while_the_machine_is_on_or_a_program_runs() {
    for (query, answer, word) in [
        ("get machine", "MACHINE ON", "off"),
        ("get program_status", "PROGRAM_STATUS RUNNING", "program"),
        ("get program_status", "PROGRAM_STATUS PAUSED", "program"),
    ] {
        let mut r = rig_with(SAMPLE, &[(query, answer)], true);
        r.wait_link();
        std::thread::sleep(Duration::from_millis(1500));
        let h = hash_now(&mut r.owner);
        let a = write(
            &mut r.owner,
            vec![row("AXIS_X", "MAX_VELOCITY", "31")],
            Some(h),
        );
        let Message::Error { code, message } = a else {
            panic!("{answer}: {a:?}")
        };
        assert_eq!(code, ErrorCode::WrongState, "{answer}");
        assert!(
            message.to_lowercase().contains(word),
            "{answer}: words say why: {message}"
        );
        assert_eq!(r.disk(), SAMPLE);
        assert!(!r.backups().exists() || listing(&r.backups()).is_empty());
    }
    // Idle and off: the write goes through.
    let mut r = rig_with(
        SAMPLE,
        &[
            ("get machine", "MACHINE OFF"),
            ("get program_status", "PROGRAM_STATUS IDLE"),
        ],
        true,
    );
    r.wait_link();
    std::thread::sleep(Duration::from_millis(1500));
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![row("AXIS_X", "MAX_VELOCITY", "31")],
        Some(h),
    );
    assert!(matches!(a, Message::SettingsWritten { .. }), "{a:?}");
    assert!(r.disk().contains("MAX_VELOCITY = 31"));
}

/// Rule (updated from the tester's observation, slice 10a rework): while the link to
/// `linuxcncrsh` is up and the machine state was never reported, a write is refused, because
/// "machine on" cannot be excluded. With the link down (`LinuxCNC` not running) it is allowed.
#[test]
fn s10a_c06_observation_a_machine_that_reported_nothing_is_not_refused() {
    let mut r = rig_with(SAMPLE, &[], true);
    r.wait_link();
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![row("AXIS_X", "MAX_VELOCITY", "31")],
        Some(h),
    );
    let Message::Error { code, message } = a else {
        panic!("{a:?}")
    };
    assert_eq!(code, ErrorCode::WrongState);
    assert!(message.contains("has not reported its state"), "{message}");
    assert_eq!(r.disk(), SAMPLE);
}

// --- motion (S10a-C9) --------------------------------------------------------------------------

fn motion_messages() -> Vec<(&'static str, Message)> {
    // `specs/bkdk` S1-C27: LinuxCNC takes jobs now; these are no longer refused by the gate.
    const TAKEN_SINCE_BKDK: [&str; 7] = [
        "SubmitJob",
        "JobChunk",
        "Start",
        "Pause",
        "Resume",
        "RestartFromLine",
        "SubmitChangePlan",
    ];
    let id = "67e55044-10b1-426f-9247-bb680e5fe0c8";
    let raw = [
        ("Jog", r#"{"type":"Jog","axis":"X","direction":"Plus","step":"1"}"#.to_owned()),
        ("JogHold", r#"{"type":"Jog","axis":"Y","direction":"Minus","step":"0.1","hold":true}"#.to_owned()),
        ("JogBy", r#"{"type":"JogBy","axis":"Z","direction":"Minus","distance":2.5,"feed":600.0}"#.to_owned()),
        ("JogKeep", r#"{"type":"JogKeep"}"#.to_owned()),
        ("JogStop", r#"{"type":"JogStop"}"#.to_owned()),
        ("MovePath", r#"{"type":"MovePath","legs":[{"z":-10.0,"feed":800.0},{"x":-200.0,"y":-80.0,"feed":4000.0}]}"#.to_owned()),
        ("GoToPoint", r#"{"type":"GoToPoint","x":12.5,"y":-40.0}"#.to_owned()),
        ("GoToPointPulse", r#"{"type":"GoToPoint","x":12.5,"y":-40.0,"pulse":{"power_permille":10,"length_ms":300}}"#.to_owned()),
        ("SetZero", r#"{"type":"SetZero","axes":"xy"}"#.to_owned()),
        ("Home", r#"{"type":"Home"}"#.to_owned()),
        ("Unlock", r#"{"type":"Unlock"}"#.to_owned()),
        ("ReadPoints", r#"{"type":"ReadPoints"}"#.to_owned()),
        ("SetPoint", r#"{"type":"SetPoint","key":"G54","how":{"do":"here","axes":{"x":true,"y":true,"z":false}}}"#.to_owned()),
        ("FireTest", r#"{"type":"FireTest","s":100,"dwell_ms":100}"#.to_owned()),
        ("Probe", r#"{"type":"Probe","axis":"Z","direction":"minus","max_travel":10.0,"feed":100.0}"#.to_owned()),
        ("SubmitJob", format!(r#"{{"type":"SubmitJob","job_id":"{id}","name":"a.gcode","kind":"Job","dialect":"gcode","mode":"spindle","bytes":16,"sha256":"{}"}}"#, "0".repeat(64))),
        ("SubmitFrame", format!(r#"{{"type":"SubmitJob","job_id":"{id}","name":"a.gcode","kind":"Frame","dialect":"gcode","mode":"spindle","bytes":16,"sha256":"{}"}}"#, "0".repeat(64))),
        ("JobChunk", format!(r#"{{"type":"JobChunk","job_id":"{id}","index":0,"text":"G21\nG0 X0 Y0\n"}}"#)),
        ("Start", format!(r#"{{"type":"Start","job_id":"{id}"}}"#)),
        ("Pause", r#"{"type":"Pause"}"#.to_owned()),
        ("Resume", r#"{"type":"Resume"}"#.to_owned()),
        ("RestartFromLine", format!(r#"{{"type":"RestartFromLine","job_id":"{id}","line":3}}"#)),
        ("SubmitChangePlan", format!(r#"{{"type":"SubmitChangePlan","job_id":"{id}","plan":{{"safe_z":-5.0,"changes":[{{"tool":2,"reference":false,"holds":[{{"line":7,"rows":["stopped","z_safe","spindle_off","motors_held","tool_in","z_is_set","release"]}}]}}]}}}}"#)),
        ("ConfirmChangeRow", r#"{"type":"ConfirmChangeRow","row":"tool_in"}"#.to_owned()),
        ("RetryChange", r#"{"type":"RetryChange"}"#.to_owned()),
    ];
    raw.into_iter()
        .filter(|(n, _)| !TAKEN_SINCE_BKDK.contains(n))
        .map(|(n, j)| {
            (
                n,
                serde_json::from_str::<Message>(&j).unwrap_or_else(|e| panic!("{n}: {e}")),
            )
        })
        .collect()
}

#[test]
fn s10a_c09_every_motion_message_is_not_for_controller_and_writes_nothing_to_the_link() {
    let mut r = rig_with(SAMPLE, &[("get machine", "MACHINE ON")], true);
    r.wait_link();
    std::thread::sleep(Duration::from_millis(300));
    let before = r.rsh.others();
    for (name, m) in motion_messages() {
        let a = ask(&mut r.owner, &m);
        assert_eq!(
            code(&a),
            Some(ErrorCode::NotForController),
            "owner {name}: {a:?}"
        );
        if let Message::Error { message, .. } = &a {
            assert!(
                message.contains("Not for LinuxCNC yet"),
                "{name}: {message}"
            );
        }
        let b = ask(&mut r.member, &m);
        assert!(
            matches!(
                code(&b),
                Some(ErrorCode::NotForController | ErrorCode::OwnerRequired)
            ),
            "member {name}: {b:?}"
        );
    }
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(
        r.rsh.others(),
        before,
        "a motion message put a byte on the link"
    );
    assert_eq!(r.disk(), SAMPLE);
}

#[test]
fn s10a_c09_stop_is_the_only_thing_sent_from_owner_and_member_and_never_the_machine_on() {
    let mut r = rig_with(
        SAMPLE,
        &[("get machine", "MACHINE ON"), ("get estop", "ESTOP ON")],
        true,
    );
    r.wait_link();
    for c in [&mut r.owner, &mut r.member] {
        // Stop's answer is a pushed Status, which `request` skips: read it.
        c.send(&Message::Stop).unwrap();
        let until = Instant::now() + WAIT;
        let a = c.recv_message(until).unwrap();
        assert!(matches!(a, Message::Status { .. }), "{a:?}");
    }
    std::thread::sleep(Duration::from_millis(1500));
    let others: Vec<String> = r
        .rsh
        .others()
        .into_iter()
        .filter(|l| l != "set verbose on")
        .collect();
    assert!(!others.is_empty(), "Stop sent nothing");
    assert!(others.iter().all(|l| l == "set abort"), "{others:?}");
    assert!(others.len() >= 2, "one per Stop: {others:?}");
    // every line on the link is hello, enable, a `get` or the abort
    let all = r.rsh.lines();
    for l in &all {
        let l = l.to_lowercase();
        assert!(
            l.starts_with("get ")
                || l == "hello emc curvyo 1.0"
                || l == "set enable emctoo"
                || l == "set verbose on"
                || l == "set abort",
            "unexpected line on the link: {l}"
        );
        // A `get` only reads (`get joint_homed` names "home" since bkdk slice 1).
        assert!(
            l.starts_with("get ")
                || (!l.contains("machine on")
                    && !l.contains("estop off")
                    && !l.contains("mdi")
                    && !l.contains("run")
                    && !l.contains("home"))
        );
        assert!(!l.contains("machine on") && !l.contains("estop off"));
    }
}

#[test]
fn s10a_c09_a_motion_storm_does_not_sneak_a_byte_out_and_settings_keep_working() {
    let mut r = rig();
    r.wait_link();
    std::thread::sleep(Duration::from_millis(300));
    let before = r.rsh.others();
    for _ in 0..5 {
        for (_, m) in motion_messages() {
            let _ = ask(&mut r.owner, &m);
        }
    }
    let h = hash_now(&mut r.owner);
    let a = write(
        &mut r.owner,
        vec![row("AXIS_X", "MAX_VELOCITY", "33")],
        Some(h),
    );
    assert!(matches!(a, Message::SettingsWritten { .. }), "{a:?}");
    assert_eq!(r.rsh.others(), before);
}

// --- config (S10a-C1, C7, C12 "format") ---------------------------------------------------------

#[test]
fn s10a_config_format_8_with_the_ini_path_round_trips_and_format_7_still_loads() {
    let text = "format = 8\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"linuxcnc-rsh\"\nport = 5007\nini = \"/home/cnc/linuxcnc/configs/mill/mill.ini\"\n";
    let config = config_file::parse(text).unwrap();
    assert_eq!(config.format, 8);
    let ControllerConfig::LinuxcncRsh { host, port, ini } = &config.controller else {
        panic!("{:?}", config.controller)
    };
    assert_eq!((host.as_str(), *port), ("127.0.0.1", 5007));
    assert_eq!(
        ini.as_deref(),
        Some("/home/cnc/linuxcnc/configs/mill/mill.ini")
    );
    assert_eq!(config.needed_format(), 8);
    let again = config_file::parse(&config_file::to_text(&config)).unwrap();
    assert_eq!(again, config);
    // a format 7 file (an old connector's own) still loads
    let seven = "format = 7\nname = \"laser\"\nowner = \"Marc\"\n\n[controller]\nkind = \"fake\"\nlines_per_second = 20\n";
    let c7 = config_file::parse(seven).unwrap();
    assert_eq!(c7.format, 7);
    // a LinuxCNC kind written as format 7 is refused or lifted, never silently kept at 7
    let low = text.replace("format = 8", "format = 7");
    if let Ok(c) = config_file::parse(&low) {
        assert!(c.format >= 8 || c.needed_format() > c.format, "{c:?}");
    }
    // no ini: the kind loads, the field is absent after a round trip
    let no_ini = "format = 8\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"linuxcnc-rsh\"\nport = 5007\n";
    let c = config_file::parse(no_ini).unwrap();
    assert!(matches!(
        c.controller,
        ControllerConfig::LinuxcncRsh { ini: None, .. }
    ));
    assert!(!config_file::to_text(&c).contains("ini"));
}

#[test]
fn s10a_config_the_ini_path_is_validated() {
    let base = |ini: &str| {
        format!(
            "format = 8\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"linuxcnc-rsh\"\nport = 5007\nini = {ini}\n"
        )
    };
    for bad in [
        "\"relative.ini\"",
        "\"./mill.ini\"",
        "\"mill/mill.ini\"",
        "\"/home/cnc/../etc/passwd\"",
        "\"/home/cnc/mill.ini/\"",
        "\"/home/cnc/mill\\n.ini\"",
        "\"/home/cnc/mill\\u0000.ini\"",
        "\"/home/cnc/mill\\r.ini\"",
        "\"\"",
        "\"~/mill.ini\"",
        "\"$HOME/mill.ini\"",
    ] {
        let parsed = config_file::parse(&base(bad));
        assert!(parsed.is_err(), "accepted ini = {bad}");
    }
    let long = format!("\"/{}\"", "a".repeat(5000));
    assert!(config_file::parse(&base(&long)).is_err());
    for good in [
        "\"/home/cnc/linuxcnc/configs/mill/mill.ini\"",
        "\"/a.ini\"",
        "'/home/cnc/with space/m.ini'",
    ] {
        assert!(config_file::parse(&base(good)).is_ok(), "{good}");
    }
    // port range
    let bad_port = base("\"/a.ini\"").replace("port = 5007", "port = 0");
    assert!(config_file::parse(&bad_port).is_err());
    let bad_port = base("\"/a.ini\"").replace("port = 5007", "port = 70000");
    assert!(config_file::parse(&bad_port).is_err());
}

#[test]
fn s10a_c01_the_export_dialect_is_not_a_controller_kind_and_the_live_kind_is_separate() {
    // A machine whose controller is the fake one, whatever its dialect, has no INI and no LinuxCNC.
    let text = "format = 1\nname = \"t\"\nowner = \"M\"\n\n[controller]\nkind = \"fake\"\nlines_per_second = 20\n";
    let c = config_file::parse(text).unwrap();
    assert!(matches!(c.controller, ControllerConfig::Fake { .. }));
    assert_eq!(c.needed_format(), 1);
    let bogus = text.replace("fake", "linuxcnc");
    assert!(
        config_file::parse(&bogus).is_err(),
        "the export dialect is no controller kind"
    );
}

#[test]
fn s10a_c06_a_lock_on_an_ini_key_needs_format_8() {
    let text = "format = 5\nname = \"mill\"\nowner = \"Marc\"\n\n[controller]\nkind = \"fake\"\nlines_per_second = 20\n\n[locks]\n\"ini:AXIS_X.MAX_VELOCITY\" = {}\n";
    if let Ok(c) = config_file::parse(text) {
        assert_eq!(c.needed_format(), 8);
    }
}
